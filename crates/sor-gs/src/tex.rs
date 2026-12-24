//! Texture decoding from local memory to RGBA8.

use crate::mem::LocalMemory;
use crate::regs::{psm, Tex0, Texa};

/// A decoded texture. Alpha is kept raw (0..=255, 0x80 = opaque on the GS).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture {
    /// Unique for this content: backends cache GPU copies by it.
    pub id: u64,
    pub width: u32,
    pub height: u32,
    /// `width * height` RGBA8 texels, row-major, as `u32` little-endian
    /// (R in the low byte).
    pub texels: Vec<u32>,
    pub tex0: Tex0,
}

/// A texture as a draw sees it, decoded on first use.
///
/// Backends that sample a GPU frame buffer at the texture's address never
/// need the texels (the post-process chain reads its buffers like this
/// a dozen times a frame), so the CPU decode waits for [`TexRef::get`].
/// The GS decodes it itself before any upload changes the pages it covers,
/// so `get` always sees the memory the draw saw.
pub struct TexRef {
    pub tex0: Tex0,
    pub width: u32,
    pub height: u32,
    texa: Texa,
    palette: Option<Box<[u32; 256]>>,
    /// Pages the texture reads (empty when it comes from the store: the
    /// store's copy never changes, so nothing needs settling).
    pub(crate) pages: Vec<usize>,
    /// The texture store's uploads holding every texel (see
    /// [`crate::store`]); `None`: decoded from local memory.
    src: Option<crate::store::Source>,
    /// Reads pages the game has drawn into (a render target).
    pub target: bool,
    /// The GS's `lazy` list epoch this is on (see `Gs::detach_textures`).
    pub(crate) listed: std::sync::atomic::AtomicU64,
    cell: std::sync::OnceLock<std::sync::Arc<Texture>>,
}

impl TexRef {
    pub(crate) fn new(tex0: Tex0, texa: Texa, palette: Option<[u32; 256]>, pages: Vec<usize>, src: Option<crate::store::Source>) -> Self {
        Self {
            tex0,
            width: tex0.width(),
            height: tex0.height(),
            texa,
            palette: palette.map(Box::new),
            pages: if src.is_some() { Vec::new() } else { pages },
            src,
            target: false,
            listed: std::sync::atomic::AtomicU64::new(u64::MAX),
            cell: std::sync::OnceLock::new(),
        }
    }

    /// A texture that is already decoded (tests and tools).
    pub fn decoded(t: Texture) -> Self {
        let cell = std::sync::OnceLock::new();
        let _ = cell.set(std::sync::Arc::new(t.clone()));
        Self {
            tex0: t.tex0,
            width: t.width,
            height: t.height,
            texa: Texa(0),
            palette: None,
            pages: Vec::new(),
            src: None,
            target: false,
            listed: std::sync::atomic::AtomicU64::new(u64::MAX),
            cell,
        }
    }

    /// The texels, decoding them from `mem` (the GS's memory as it is now)
    /// the first time.
    pub fn get(&self, mem: &LocalMemory) -> &Texture {
        self.cell.get_or_init(|| {
            if let Some(src) = &self.src {
                return self.get_stored(src);
            }
            crate::store::count_decode(false, false);
            if self.target {
                crate::store::count_target();
                static TRACE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                if std::env::var_os("SOR_TARGET_DECODE_TRACE").is_some() && TRACE.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 6 {
                    eprintln!("target texture decoded from GS memory: tbp0 {:#x} psm {:#x}\n{}", self.tex0.tbp0(), self.tex0.psm(), std::backtrace::Backtrace::force_capture());
                }
            }
            if crate::store::logging() && !self.target && crate::store::stats().fallback - crate::store::stats().targets <= 200 {
                eprintln!("tex-store: from GS memory: tbp0 {:#x} tbw {} psm {:#x} {}x{} cbp {:#x}", self.tex0.tbp0(), self.tex0.tbw(), self.tex0.psm(), self.width, self.height, self.tex0.cbp());
            }
            // The game uploads the same texels again every frame (GS memory
            // is small): a texture whose memory bytes were decoded before
            // is taken from the cache instead of decoded again.
            let key = (self.width * self.height >= DECODE_CACHE_MIN_TEXELS).then(|| self.raw_key(mem));
            if let Some(t) = key.and_then(decode_cache_get) {
                return t;
            }
            let mut t = decode(mem, self.tex0, self.texa, self.palette.as_deref(), 0);
            t.id = content_hash(&t);
            let t = std::sync::Arc::new(t);
            if let Some(k) = key {
                decode_cache_put(k, &t);
            }
            t
        })
    }

    /// The texels from the texture store's copy (never local memory).
    fn get_stored(&self, src: &crate::store::Source) -> std::sync::Arc<Texture> {
        crate::store::count_decode(true, src.uploads.iter().any(|u| u.imported));
        let key = (self.width * self.height >= DECODE_CACHE_MIN_TEXELS).then(|| self.store_key(src));
        if let Some(t) = key.and_then(decode_cache_get) {
            return t;
        }
        let mut t = decode_with(|x, y| src.read(x, y), self.tex0, self.texa, self.palette.as_deref());
        t.id = content_hash(&t);
        let t = std::sync::Arc::new(t);
        if let Some(k) = key {
            decode_cache_put(k, &t);
        }
        t
    }

    /// Decoded from the store: decodes the texture from `mem` too and
    /// counts it if they differ (`SOR_TEX_STORE_CHECK=1`; `mem` must be
    /// the memory as the draw sees it).
    pub(crate) fn check_against(&self, mem: &LocalMemory) {
        let Some(src) = &self.src else { return };
        let a = decode_with(|x, y| src.read(x, y), self.tex0, self.texa, self.palette.as_deref());
        let b = decode(mem, self.tex0, self.texa, self.palette.as_deref(), 0);
        if a.texels != b.texels {
            crate::store::count_check_diff();
            if crate::store::check_diffs_logged() {
                let n = a.texels.iter().zip(&b.texels).filter(|(x, y)| x != y).count();
                eprintln!("tex-store: differs from GS memory: {:?} {}x{} ({n} texels) from {:?}", self.tex0, self.width, self.height,
                    src.uploads.iter().map(|u| (u.dbp, u.dbw, u.psm, u.x0, u.y0, u.w, u.h, u.imported)).collect::<Vec<_>>());
            }
        }
    }

    /// Cache key of a stored texture: its uploads (by serial), TEX0, TEXA
    /// and the palette. Distinct from [`TexRef::raw_key`]'s by its seed.
    fn store_key(&self, src: &crate::store::Source) -> (u64, u64) {
        let mut a: u64 = 0x2545_f491_4f6c_dd1d ^ self.tex0.0;
        let mut b: u64 = 0x5851_f42d_4c95_7f2d ^ self.texa.0;
        let mut mix = |w: u64| {
            a = (a ^ w).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(31);
            b = (b.rotate_left(17) ^ w).wrapping_mul(0xff51_afd7_ed55_8ccd);
        };
        if let Some(p) = &self.palette {
            for c in p.chunks(2) {
                mix(u64::from(c[0]) | u64::from(c[1]) << 32);
            }
        }
        for u in &src.uploads {
            mix(u.serial);
        }
        (a, b)
    }

    /// Comes from the texture store.
    pub fn stored(&self) -> bool {
        self.src.is_some()
    }

    /// Everything the decode reads: TEX0, TEXA, the palette and the bytes
    /// of every page the texture covers (through each page's remembered
    /// content hash, [`LocalMemory::page_hash`]).
    fn raw_key(&self, mem: &LocalMemory) -> (u64, u64) {
        let mut a: u64 = 0x9e37_79b9_7f4a_7c15 ^ self.tex0.0;
        let mut b: u64 = 0xc2b2_ae3d_27d4_eb4f ^ self.texa.0;
        let mut mix = |w: u64| {
            a = (a ^ w).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(31);
            b = (b.rotate_left(17) ^ w).wrapping_mul(0xff51_afd7_ed55_8ccd);
        };
        if let Some(p) = &self.palette {
            for c in p.chunks(2) {
                mix(u64::from(c[0]) | u64::from(c[1]) << 32);
            }
        }
        for &page in &self.pages {
            let (pa, pb) = mem.page_hash(page);
            mix(page as u64);
            mix(pa);
            mix(pb);
        }
        (a, b)
    }

    pub fn is_decoded(&self) -> bool {
        self.cell.get().is_some()
    }
}

impl std::fmt::Debug for TexRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TexRef")
            .field("tex0", &self.tex0)
            .field("decoded", &self.is_decoded())
            .finish()
    }
}

impl PartialEq for TexRef {
    fn eq(&self, o: &Self) -> bool {
        std::ptr::eq(self, o) || (self.tex0 == o.tex0 && self.cell.get() == o.cell.get() && self.is_decoded())
    }
}

/// Textures smaller than this are decoded every time (hashing their pages
/// costs about as much).
const DECODE_CACHE_MIN_TEXELS: u32 = 64 * 64;
/// Decoded bytes the cache keeps in each of its two generations.
const DECODE_CACHE_BYTES: usize = 192 << 20;

/// Dropped textures freed with each one added: a full generation is a
/// couple of hundred megabytes, and handing all of it back to Windows at
/// once held every thread of the game up for 10-20 ms.
const DECODE_CACHE_FREES: usize = 4;

/// Decoded textures by [`TexRef::raw_key`], shared by every GS model and
/// renderer thread. Two generations: entries used since the newer one was
/// started stay, the rest go when it fills up, a few at a time.
#[derive(Default)]
struct DecodeCache {
    new: std::collections::HashMap<(u64, u64), std::sync::Arc<Texture>>,
    old: std::collections::HashMap<(u64, u64), std::sync::Arc<Texture>>,
    new_bytes: usize,
    /// Dropped textures not freed yet.
    dying: Vec<std::sync::Arc<Texture>>,
}

impl DecodeCache {
    fn get(&mut self, k: (u64, u64)) -> Option<std::sync::Arc<Texture>> {
        if let Some(t) = self.new.get(&k) {
            return Some(t.clone());
        }
        let t = self.old.remove(&k)?;
        self.new_bytes += t.texels.len() * 4;
        self.new.insert(k, t.clone());
        Some(t)
    }

    /// Adds `t`, starting a new generation of at most `max` bytes when the
    /// last is full; returns the dropped textures to free now.
    fn put(&mut self, k: (u64, u64), t: &std::sync::Arc<Texture>, max: usize) -> Vec<std::sync::Arc<Texture>> {
        if self.new_bytes > max {
            if log_turnover() {
                println!("{}", self.turnover_line());
            }
            let old = std::mem::replace(&mut self.old, std::mem::take(&mut self.new));
            self.dying.extend(old.into_values());
            self.new_bytes = 0;
        }
        self.new_bytes += t.texels.len() * 4;
        self.new.insert(k, t.clone());
        self.dying.split_off(self.dying.len().saturating_sub(DECODE_CACHE_FREES))
    }

    /// What filled the generation that is full now (`SOR_PERF_SLOW_MS`):
    /// the places in GS memory with the most decoded bytes.
    fn turnover_line(&self) -> String {
        let mut by: std::collections::HashMap<(u32, u32, u32), usize> = Default::default();
        for t in self.new.values() {
            *by.entry((t.tex0.tbp0(), t.width, t.height)).or_default() += 1;
        }
        let mut by: Vec<_> = by.into_iter().collect();
        by.sort_by_key(|((_, w, h), n)| std::cmp::Reverse(*w as usize * *h as usize * n));
        let mb = |t: &std::collections::HashMap<(u64, u64), std::sync::Arc<Texture>>| t.values().map(|t| t.texels.len() * 4).sum::<usize>() >> 20;
        let mut line = format!("decoded textures: {} ({} MB) fill the cache, {} ({} MB) dropped; most:", self.new.len(), mb(&self.new), self.old.len(), mb(&self.old));
        for ((tbp, w, h), n) in by.iter().take(4) {
            line += &format!(" {tbp:#x} {w}x{h} x{n};");
        }
        line
    }
}

fn log_turnover() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SOR_PERF_SLOW_MS").is_some() && std::env::var_os("SOR_SLOW_KEEP").is_none())
}

static DECODE_CACHE: std::sync::Mutex<Option<DecodeCache>> = std::sync::Mutex::new(None);

fn decode_cache_get(k: (u64, u64)) -> Option<std::sync::Arc<Texture>> {
    DECODE_CACHE.lock().ok()?.as_mut()?.get(k)
}

fn decode_cache_put(k: (u64, u64), t: &std::sync::Arc<Texture>) {
    let Ok(mut g) = DECODE_CACHE.lock() else { return };
    let freed = g.get_or_insert_with(DecodeCache::default).put(k, t, DECODE_CACHE_BYTES);
    // Freed without the lock, so other threads' lookups don't wait.
    drop(g);
    drop(freed);
}

/// Version of the texture id scheme below. Texture packs, model swaps,
/// look mods and the extractor name files by these ids, and published mods
/// (Nexus etc.) depend on them; a mod's `mod.toml` may say
/// `texture_ids = 1`. See docs/MODDING.md, "Texture ids are frozen".
pub const TEXTURE_ID_VERSION: u32 = 1;

/// Texture ids: a hash of size and texels (RGBA8 as drawn, palette
/// applied), so identical re-uploads share one GPU copy.
///
/// FROZEN (scheme [`TEXTURE_ID_VERSION`] = 1): every texture pack is named
/// by these ids, so changing this function, even for speed, breaks every
/// published mod. `tests::texture_ids_are_frozen` pins it. A new scheme
/// needs a new function, `TEXTURE_ID_VERSION + 1` and a way for old packs to
/// keep loading.
pub fn content_hash(t: &Texture) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ (u64::from(t.width) << 32 | u64::from(t.height));
    for pair in t.texels.chunks(2) {
        let v = u64::from(pair[0]) | u64::from(*pair.get(1).unwrap_or(&0)) << 32;
        h = (h ^ v).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
    }
    h
}

/// Expands a 16-bit RGBA5551 value using `TEXA`.
pub fn expand16(v: u32, texa: Texa) -> u32 {
    let r = (v & 0x1f) << 3;
    let g = ((v >> 5) & 0x1f) << 3;
    let b = ((v >> 10) & 0x1f) << 3;
    let a = if v & 0x8000 != 0 {
        texa.ta1()
    } else if texa.aem() && (v & 0x7fff) == 0 {
        0
    } else {
        texa.ta0()
    };
    r | (g << 8) | (b << 16) | (a << 24)
}

/// Expands a 24-bit colour using `TEXA`.
pub fn expand24(v: u32, texa: Texa) -> u32 {
    let rgb = v & 0x00ff_ffff;
    let a = if texa.aem() && rgb == 0 {
        0
    } else {
        texa.ta0()
    };
    rgb | (a << 24)
}

/// Converts a raw frame-buffer pixel of format `p` to RGBA8 (raw alpha).
pub fn fb_to_rgba(p: u8, v: u32) -> u32 {
    match p {
        psm::CT32 => v,
        psm::CT24 => (v & 0x00ff_ffff) | 0x8000_0000,
        psm::CT16 | psm::CT16S => expand16(v, Texa(0x80u64 << 32)),
        _ => v,
    }
}

/// Decodes a texture. `clut` is the palette in raw CLUT-buffer values
/// (32-bit for `CPSM = CT32`, 16-bit otherwise), required for palettized
/// formats.
pub fn decode(
    mem: &LocalMemory,
    tex0: Tex0,
    texa: Texa,
    clut: Option<&[u32; 256]>,
    id: u64,
) -> Texture {
    let (bp, bw, p) = (tex0.tbp0(), tex0.tbw().max(1), tex0.psm());
    let mut t = decode_with(|x, y| mem.read_pixel(p, bp, bw, x % 2048, y % 2048), tex0, texa, clut);
    t.id = id;
    t
}

/// [`decode`] with each texel's raw stored value from `read(x, y)` (as
/// `LocalMemory::read_pixel` gives it in the texture's format).
pub fn decode_with(read: impl Fn(u32, u32) -> u32, tex0: Tex0, texa: Texa, clut: Option<&[u32; 256]>) -> Texture {
    let w = tex0.width();
    let h = tex0.height();
    let p = tex0.psm();
    let id = 0;
    let mut texels = vec![0u32; (w * h) as usize];
    let pal: [u32; 256] = if let Some(c) = clut {
        let mut out = [0u32; 256];
        for (o, &v) in out.iter_mut().zip(c.iter()) {
            *o = if tex0.cpsm() == psm::CT32 {
                v
            } else {
                expand16(v, texa)
            };
        }
        out
    } else {
        [0; 256]
    };
    for y in 0..h {
        for x in 0..w {
            let raw = read(x, y);
            let c = match p {
                psm::CT32 => raw,
                psm::CT24 => expand24(raw, texa),
                psm::CT16 | psm::CT16S => expand16(raw, texa),
                psm::T8 | psm::T8H => pal[(raw & 0xff) as usize],
                psm::T4 | psm::T4HL | psm::T4HH => pal[(raw & 0xf) as usize],
                psm::Z32 => raw,
                psm::Z24 => raw | 0x8000_0000,
                psm::Z16 | psm::Z16S => expand16(raw, texa),
                _ => raw,
            };
            texels[(y * w + x) as usize] = c;
        }
    }
    Texture {
        id,
        width: w,
        height: h,
        texels,
        tex0,
    }
}

/// A replacement for a decoded texture (a mod's texture pack), any size.
/// It is drawn in place of the original over the same texture
/// coordinates, so a copy `k` times larger in each direction adds detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    /// Cache id for the GPU copy: distinct from the original's id, except
    /// for a maps-only replacement (the original's own texels).
    pub id: u64,
    pub width: u32,
    pub height: u32,
    /// RGBA8 texels as in [`Texture::texels`] (alpha in the GS range,
    /// 0x80 = opaque).
    pub texels: Vec<u32>,
    /// Material maps from the pack, for renderers that use them (the native
    /// renderer's PBR and parallax): found next to the colour file as
    /// `<id>_normal.png`, `_roughness`, `_metal`, `_ao`, `_height`. The GS
    /// path draws colour only.
    pub maps: Vec<MaterialMap>,
}

/// One material map of a [`Replacement`], RGBA8 as stored in the PNG
/// (no alpha conversion).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialMap {
    /// `normal`, `roughness`, `metal`, `ao`, `height`, `albedo` (delit
    /// colour) or `sss` (subsurface amount).
    pub kind: &'static str,
    pub width: u32,
    pub height: u32,
    /// Empty when the map is kept in `grey` ([`Self::compact`]).
    pub texels: Vec<u32>,
    /// The red channel alone.
    pub grey: Vec<u8>,
}

impl MaterialMap {
    pub fn new(kind: &'static str, width: u32, height: u32, texels: Vec<u32>) -> Self {
        MaterialMap { kind, width, height, texels, grey: Vec::new() }
    }

    /// Keeps a byte a texel instead of four for the kinds whose readers
    /// take the red channel only (all but `normal`).
    pub fn compact(&mut self) {
        if self.kind != "normal" && self.grey.is_empty() {
            self.grey = std::mem::take(&mut self.texels).into_iter().map(|t| t as u8).collect();
        }
    }

    /// The texels for a reader: of a compacted map the red channel in every
    /// colour, opaque.
    pub fn rgba(&self) -> std::borrow::Cow<'_, [u32]> {
        if self.grey.is_empty() {
            std::borrow::Cow::Borrowed(&self.texels)
        } else {
            std::borrow::Cow::Owned(self.grey.iter().map(|&g| u32::from_le_bytes([g, g, g, 255])).collect())
        }
    }

    /// Bytes it holds.
    pub fn bytes(&self) -> usize {
        self.texels.len() * 4 + self.grey.len()
    }
}

impl Replacement {
    /// Bytes its pictures hold.
    pub fn bytes(&self) -> usize {
        self.texels.len() * 4 + self.maps.iter().map(MaterialMap::bytes).sum::<usize>()
    }
}

/// Looks up replacements for textures by their content id
/// ([`Texture::id`]). Implemented by the mod loader; used by the GS
/// renderer now and by the native renderer's texture cache later, so both
/// draw the same packs.
pub trait TextureReplacer: Send {
    /// The replacement for `t`, if any. Called for every textured draw,
    /// so it must be cheap when there is none (one map lookup).
    fn replace(&mut self, t: &Texture) -> Option<std::sync::Arc<Replacement>>;

    /// [`Self::replace`] for a menu or HUD picture: it is kept for good
    /// ([`Self::trim`] leaves it), so that a menu opened again shows it at
    /// once.
    fn replace_ui(&mut self, t: &Texture) -> Option<std::sync::Arc<Replacement>> {
        self.replace(t)
    }

    /// Another area is on screen: what is asked for from now on is its.
    fn new_area(&mut self) {}

    /// Lets go of replacements the current area has not asked for, but for
    /// some worth keeping (asked for last, or by an area that may be next).
    fn trim(&mut self) {}

    /// Bytes held, for the memory log: (this area's and menu pictures,
    /// others, read ahead).
    fn held(&mut self) -> [usize; 3] {
        [0; 3]
    }

    /// Gets the replacements of `ts` ready ahead of their `replace` calls
    /// (all at once, in parallel: a level's or model's textures arrive
    /// together). Only a speed-up: `replace` gives the same either way.
    fn prefetch(&mut self, _ts: &[&Texture]) {}

    /// Reads the replacements of `ts` (most wanted first) quietly in the
    /// background, for areas the game may go to next; the list replaces the
    /// one before it. Only a speed-up, and never in the way of `prefetch`
    /// or `replace`.
    fn prefetch_ahead(&mut self, _ts: Vec<Texture>) {}

    /// Whether `replace` gave None for texture `id` only because its
    /// replacement is still being read in the background: ask again
    /// later, and keep nothing worked out from the missing replacement.
    fn pending(&mut self, _id: u64) -> bool {
        false
    }

    /// A character look's colour for `t` as drawn on that look's own mesh
    /// (the look that gave the mesh with content hash `mesh_hash`): only
    /// that mesh wears it, so another model sharing the texture keeps the
    /// game's (or a pack's) colour. None: the look has no colour for it.
    fn look_replace(&mut self, _t: &Texture, _mesh_hash: u64) -> Option<std::sync::Arc<Replacement>> {
        None
    }

    /// A detailed model mesh (a `sor_native::hdmesh` file) for the native
    /// group mesh with this content hash, if a mod has one.
    fn hd_mesh(&mut self, _hash: u64) -> Option<Vec<u8>> {
        None
    }

    /// Whether any mod has detailed meshes (the renderer skips hashing
    /// meshes when none does).
    fn has_hd_meshes(&self) -> bool {
        false
    }

    /// A character look's mesh (a mod made for a look, such as the female
    /// Octavianus) for this group mesh, from the looks turned on in
    /// `looks` (bits, see `sor_mod::texpack::LOOKS`). Drawn in place of
    /// both the game's and the detailed mesh.
    fn look_mesh(&mut self, _hash: u64, _looks: u32) -> Option<Vec<u8>> {
        None
    }

    /// Whether some look has a mesh for this group mesh (the renderer keeps
    /// such meshes so a look can be switched on later).
    fn has_look_mesh(&self, _hash: u64) -> bool {
        false
    }

    /// The files [`Self::hd_mesh`] and [`Self::look_mesh`] would read for
    /// the group mesh with this content hash (one map lookup, no file
    /// access), so the renderer can read them on a worker thread. None:
    /// not supported here (the renderer then reads through `hd_mesh` and
    /// `look_mesh` itself).
    fn hd_files(&self, _hash: u64, _looks: u32) -> Option<HdFiles> {
        None
    }
}

/// See [`TextureReplacer::hd_files`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HdFiles {
    /// The detailed mesh's file, if a mod has one.
    pub hd: Option<std::path::PathBuf>,
    /// Whether some look has a mesh for it ([`TextureReplacer::has_look_mesh`]).
    pub has_look: bool,
    /// The look's mesh file for the looks turned on, if any.
    pub look: Option<std::path::PathBuf>,
}

/// One piece of a full-screen picture (see [`WideArt`]): a draw's texture,
/// the screen rectangle it covers and the texel rectangle it reads.
#[derive(Debug, Clone, PartialEq)]
pub struct ArtStrip {
    /// [`Texture::id`] (the texture-pack id).
    pub id: u64,
    pub tex_w: u32,
    pub tex_h: u32,
    /// Screen box `x0, y0, x1, y1` in frame-buffer pixels.
    pub rect: [f32; 4],
    /// Texel box `u0, v0, u1, v1` it reads.
    pub uv: [f32; 4],
}

/// A full-screen picture the game draws at 4:3 (title, menus, briefings):
/// the screen size and its pieces in drawing order.
#[derive(Debug, Clone, PartialEq)]
pub struct ArtScreen {
    pub width: u32,
    pub height: u32,
    pub strips: Vec<ArtStrip>,
}

impl ArtScreen {
    /// Stable id of the picture: its textures and where they go.
    pub fn key(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ (u64::from(self.width) << 32 | u64::from(self.height));
        let mut mix = |v: u64| h = (h ^ v).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
        for s in &self.strips {
            mix(s.id);
            for r in s.rect.iter().chain(&s.uv) {
                mix(r.round() as i64 as u64);
            }
        }
        h
    }
}

/// Wide versions of full-screen 4:3 pictures (see `sor_mod::wideart`).
pub trait WideArt: Send {
    /// One replacement per strip of `screen` (`textures` in the same
    /// order), made from a picture of `aspect` (width / height) if there is
    /// one. Called every frame such a picture shows, so it must be cheap
    /// after the first call for a screen.
    fn pieces(&mut self, screen: &ArtScreen, textures: &[&Texture], aspect: f32) -> Option<Vec<std::sync::Arc<Replacement>>>;
}

#[cfg(test)]
mod texture_id_tests {
    use super::*;

    fn tex(width: u32, height: u32, texels: Vec<u32>) -> Texture {
        Texture { id: 0, width, height, texels, tex0: Tex0(0) }
    }

    /// A full generation is freed a few textures at a time, never at once,
    /// and what is still used stays.
    #[test]
    fn a_full_decode_cache_is_freed_a_little_at_a_time() {
        let mut c = DecodeCache::default();
        let mut made = Vec::new();
        let kept = std::sync::Arc::new(tex(64, 64, vec![7; 64 * 64]));
        c.put((0, 0), &kept, 1 << 20);
        // 64 KB each: a generation is full after 17.
        for i in 1..=200u64 {
            let t = std::sync::Arc::new(tex(128, 128, vec![i as u32; 128 * 128]));
            made.push(std::sync::Arc::downgrade(&t));
            let before = made.iter().filter(|w| w.strong_count() > 0).count();
            let freed = c.put((i, 0), &t, 1 << 20);
            assert!(freed.len() <= DECODE_CACHE_FREES);
            drop((freed, t));
            let after = made.iter().filter(|w| w.strong_count() > 0).count();
            assert!(before - after <= DECODE_CACHE_FREES);
            assert!(c.get((0, 0)).is_some());
            assert!(c.get((i, 0)).is_some());
        }
        // Two generations and what is still to free, not everything.
        assert!(made.iter().filter(|w| w.strong_count() > 0).count() <= 3 * 17);
    }

    /// Published texture packs are named by `content_hash`: these values
    /// must never change (see [`TEXTURE_ID_VERSION`]).
    #[test]
    fn texture_ids_are_frozen() {
        let grad: Vec<u32> = (0..64u32).map(|i| i.wrapping_mul(0x0101_0101) ^ 0xff00_0000).collect();
        let cases = [
            (tex(1, 1, vec![0xff00_00ff]), GOLD[0]),
            (tex(8, 8, grad.clone()), GOLD[1]),
            (tex(16, 4, grad), GOLD[2]),
            (tex(3, 1, vec![1, 2, 3]), GOLD[3]),
        ];
        for (i, (t, want)) in cases.iter().enumerate() {
            assert_eq!(content_hash(t), *want, "case {i}: texture id scheme changed");
        }
        assert_eq!(TEXTURE_ID_VERSION, 1);
    }

    const GOLD: [u64; 4] = [0x54af_209e_edbf_9f4c, 0x4c84_5ff4_9f33_3e8d, 0x4589_f8df_bbcc_b9ca, 0xed2c_90d7_060e_4a62];
}
