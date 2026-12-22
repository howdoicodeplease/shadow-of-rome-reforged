//! The game's textures, loaded once from the game's own texture files.
//!
//! On the PS2 the game keeps its textures in main RAM as OIM files (a
//! header, one picture header per picture, one palette header per palette
//! group, then the pixels and palettes) and copies them into the GS's 4 MB
//! of video memory with `classVRAM::alloc` (0x12f1d0). Textures that do not
//! fit for good are copied again every frame (`classVRAM`'s reload frames).
//! The GS path follows those copies: every frame it parses the uploads,
//! keeps them, and decodes textures from wherever they landed.
//!
//! This table is the PC way: when the game registers an OIM file, the hook
//! in `sor-machine` (`vram_tex.rs`) copies each picture and palette out of
//! RAM once and files it under the `TEX0` the game will draw it with. A
//! native item looks its texture up here by that `TEX0` and gets the
//! decoded texels and the same content id the GS path computed (a
//! texture's id is the hash of its decoded texels, so texture packs,
//! remastered sets and material maps keep working). Nothing here knows
//! about GS memory: pixels and palettes are plain rows as the files hold
//! them.
//!
//! The table is a value: every change makes a new [`Table`] (an `Arc`), and
//! each native frame carries the table as it was when that frame was
//! captured, so the renderer, a frame or two behind the game, always sees
//! the textures that frame drew with.
//!
//! Off (`texture_source` in display.ini / F1 > Display > Texture source,
//! env `SOR_TEX_TABLE=0`): no frame carries a table and every texture comes
//! from the GS path as before.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

/// Pixel formats (`TEX0.PSM`) the table decodes.
pub mod psm {
    pub const CT32: u8 = 0x00;
    pub const CT24: u8 = 0x01;
    pub const CT16: u8 = 0x02;
    pub const CT16S: u8 = 0x0a;
    pub const T8: u8 = 0x13;
    pub const T4: u8 = 0x14;
    pub const T8H: u8 = 0x1b;
    pub const T4HL: u8 = 0x24;
    pub const T4HH: u8 = 0x2c;

    /// Bits per pixel as the game's files (and the GS's image transfers)
    /// pack them; `None` for formats the table does not take.
    pub fn bits(p: u8) -> Option<u32> {
        match p {
            CT32 => Some(32),
            CT24 => Some(24),
            CT16 | CT16S => Some(16),
            T8 | T8H => Some(8),
            T4 | T4HL | T4HH => Some(4),
            _ => None,
        }
    }

    pub fn palettized(p: u8) -> bool {
        matches!(p, T8 | T8H | T4 | T4HL | T4HH)
    }

    pub fn eight(p: u8) -> bool {
        matches!(p, T8 | T8H)
    }
}

/// `TEX0` bits that decide which texels a draw samples: TBP0, TBW, PSM, TW,
/// TH (bits 0-33) and CBP, CPSM, CSM, CSA (bits 37-60). The same key the GS
/// path's `NativeCtx::texture` matches with.
pub const KEY: u64 = 0x0000_0003_ffff_ffff | (0x00ff_ffffu64 << 37);

/// A decoded texture: RGBA8 texels (R in the low byte, alpha raw, 0x80 =
/// opaque on the GS) and its content id.
pub type Texture = crate::crowd::Texture;

/// The content id of decoded texels: the same hash the GS path gives the
/// same texels (`sor_gs::tex::content_hash`), so texture packs and caches
/// keyed by it see no difference.
pub fn content_hash(width: u32, height: u32, texels: &[u32]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ (u64::from(width) << 32 | u64::from(height));
    for pair in texels.chunks(2) {
        let v = u64::from(pair[0]) | u64::from(*pair.get(1).unwrap_or(&0)) << 32;
        h = (h ^ v).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
    }
    h
}

/// `TEXA` (the alpha 16- and 24-bit colours get).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Texa(pub u64);

impl Texa {
    fn ta0(self) -> u32 {
        (self.0 & 0xff) as u32
    }
    fn aem(self) -> bool {
        self.0 >> 15 & 1 != 0
    }
    fn ta1(self) -> u32 {
        (self.0 >> 32 & 0xff) as u32
    }
}

fn expand16(v: u32, texa: Texa) -> u32 {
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

fn expand24(v: u32, texa: Texa) -> u32 {
    let a = if texa.aem() && (v & 0x00ff_ffff) == 0 { 0 } else { texa.ta0() };
    (v & 0x00ff_ffff) | (a << 24)
}

/// One picture as the game's file holds it: `width * height` pixels in
/// rows, packed at the format's size (4-bit pixels low nibble first).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    pub psm: u8,
    pub width: u32,
    pub height: u32,
    pub data: Arc<[u8]>,
}

impl Pixels {
    /// Bytes `width * height` pixels of format `psm` take.
    pub fn bytes(psm: u8, width: u32, height: u32) -> Option<usize> {
        let bits = psm::bits(psm)?;
        Some(((u64::from(width) * u64::from(height) * u64::from(bits)).div_ceil(8)) as usize)
    }

    /// The raw stored value of pixel (x, y).
    fn raw(&self, x: u32, y: u32) -> u32 {
        let i = (y * self.width + x) as usize;
        let d = &self.data;
        match psm::bits(self.psm) {
            Some(32) => u32::from_le_bytes([d[i * 4], d[i * 4 + 1], d[i * 4 + 2], d[i * 4 + 3]]),
            Some(24) => u32::from(d[i * 3]) | u32::from(d[i * 3 + 1]) << 8 | u32::from(d[i * 3 + 2]) << 16,
            Some(16) => u32::from(u16::from_le_bytes([d[i * 2], d[i * 2 + 1]])),
            Some(8) => u32::from(d[i]),
            Some(4) => u32::from(d[i / 2] >> ((i & 1) * 4) & 0xf),
            _ => 0,
        }
    }
}

/// A palette: 16 or 256 CT32 colours in index order.
pub type Palette = Arc<[u32]>;

/// What a `TEX0` key shows.
#[derive(Debug)]
pub struct Entry {
    pub pixels: Arc<Pixels>,
    pub palette: Option<Palette>,
    /// The VRAM frame (`FRAME_INFO::Id`) the texture was loaded into: its
    /// entries go when the game frees or resets that frame.
    pub frame: u8,
    /// The game's `TEX_INFO` for the picture (guest address).
    pub tex_info: u32,
    /// Which of the picture's palettes (`classTEX_HANDLE::get_tex0`'s
    /// `clut_no`).
    pub clut_no: u32,
    /// Decoded, by `TEXA` (only 16- and 24-bit pictures depend on it;
    /// others are always filed under `Texa(0)`).
    decoded: Mutex<HashMap<Texa, Arc<Texture>>>,
}

impl Entry {
    pub fn new(pixels: Arc<Pixels>, palette: Option<Palette>, frame: u8, tex_info: u32, clut_no: u32) -> Entry {
        Entry { pixels, palette, frame, tex_info, clut_no, decoded: Mutex::new(HashMap::new()) }
    }

    /// Whether the texels depend on `TEXA`.
    pub fn uses_texa(&self) -> bool {
        matches!(self.pixels.psm, psm::CT24 | psm::CT16 | psm::CT16S)
    }

    /// The texels as a draw with `texa` samples them, decoded the first
    /// time.
    pub fn texture(&self, texa: Texa) -> Arc<Texture> {
        let k = if self.uses_texa() { texa } else { Texa(0) };
        let mut d = self.decoded.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(t) = d.get(&k) {
            return t.clone();
        }
        let t = Arc::new(decode(&self.pixels, self.palette.as_deref(), k));
        d.insert(k, t.clone());
        t
    }
}

/// Decodes a picture to RGBA8 (as the GS samples it: palette colours as
/// stored, 16/24-bit colours expanded with `texa`).
pub fn decode(p: &Pixels, palette: Option<&[u32]>, texa: Texa) -> Texture {
    let (w, h) = (p.width, p.height);
    let mut texels = vec![0u32; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let raw = p.raw(x, y);
            texels[(y * w + x) as usize] = match p.psm {
                psm::CT32 => raw,
                psm::CT24 => expand24(raw, texa),
                psm::CT16 | psm::CT16S => expand16(raw, texa),
                _ => palette.and_then(|c| c.get(raw as usize).copied()).unwrap_or(0),
            };
        }
    }
    let id = content_hash(w, h, &texels);
    Texture { id, width: w, height: h, texels }
}

fn compose(px: &Arc<Pixels>, pal: Option<&[u32]>, texa: Texa) -> Arc<Texture> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    pal.hash(&mut h);
    if matches!(px.psm, psm::CT24 | psm::CT16 | psm::CT16S) || pal.is_some() {
        texa.hash(&mut h);
    }
    let key = (Arc::as_ptr(px) as usize, h.finish());
    let mut c = composed().lock().unwrap_or_else(|e| e.into_inner());
    // The entry holds its pixels, so the address names them while cached.
    if let Some((p, t)) = c.get(&key) {
        if Arc::ptr_eq(p, px) {
            return t.clone();
        }
    }
    if c.len() > 1024 {
        c.clear();
    }
    let t = Arc::new(decode(px, pal, texa));
    c.insert(key, (px.clone(), t.clone()));
    t
}

/// The textures the game has loaded, by the `TEX0` it draws them with.
#[derive(Debug, Default)]
pub struct Table {
    /// Bumped on every change (frames compare tables by it).
    pub version: u64,
    entries: HashMap<u64, Arc<Entry>>,
    /// `(TEX_INFO address, clut_no)` -> key, for readers that know the
    /// game's texture records rather than a `TEX0`.
    by_info: HashMap<(u32, u32), u64>,
    /// Pictures by the `TEX0` fields that say which pixels a draw samples
    /// ([`PIXEL_KEY`]), the last one filed there.
    pictures: HashMap<u64, Arc<Pixels>>,
    /// Palette rectangles by the palette slot (`CBP`) they were sent to.
    palettes: HashMap<u16, PaletteSend>,
}

/// `TEX0` bits that say which pixels a draw samples: TBP0, TBW, PSM, TW, TH.
pub const PIXEL_KEY: u64 = 0x3_ffff_ffff;

/// A palette rectangle the game sent to a palette slot, as sent: raw values
/// in rectangle rows (CT32 colours, or CT16 colours in the low 16 bits).
/// 256-colour CT32 palettes are 16x16, 16-colour ones 8x2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteSend {
    pub ct16: bool,
    pub width: u32,
    pub height: u32,
    pub data: Arc<[u32]>,
}

impl PaletteSend {
    fn at(&self, x: u32, y: u32) -> Option<u32> {
        (x < self.width && y < self.height).then(|| self.data[(y * self.width + x) as usize])
    }
}

/// The GS palette buffer a draw list's palette loads fill (`TEX0`/`TEX2`
/// `CLD`, `CSM`, `CSA`, `CPSM`), built from the table's palette sends
/// instead of GS memory. Step it with every `TEX0`/`TEX2` a list sets, in
/// order, then ask [`Table::lookup_with`].
#[derive(Debug, Clone)]
pub struct Clut {
    buf: [u16; 512],
    /// Which 16-entry rows hold colours the table knew.
    known: [bool; 32],
    cbp0: u16,
    cbp1: u16,
}

impl Default for Clut {
    fn default() -> Clut {
        Clut { buf: [0; 512], known: [false; 32], cbp0: 0, cbp1: 0 }
    }
}

mod tf {
    pub fn psm(t: u64) -> u8 {
        (t >> 20 & 0x3f) as u8
    }
    pub fn cbp(t: u64) -> u16 {
        (t >> 37 & 0x3fff) as u16
    }
    pub fn cpsm(t: u64) -> u8 {
        (t >> 51 & 0xf) as u8
    }
    pub fn csm(t: u64) -> u8 {
        (t >> 55 & 1) as u8
    }
    pub fn csa(t: u64) -> u32 {
        (t >> 56 & 0x1f) as u32
    }
    pub fn cld(t: u64) -> u8 {
        (t >> 61 & 7) as u8
    }
}

/// CT32 or CT24 palette colours (else 16-bit).
fn clut32(cpsm: u8) -> bool {
    cpsm == psm::CT32 || cpsm == 1
}

impl Clut {
    /// A `TEX0`/`TEX2` write: loads the palette buffer when `CLD` says so,
    /// as the GS does.
    pub fn set_tex0(&mut self, table: &Table, t: u64) {
        let p = tf::psm(t);
        if !psm::palettized(p) {
            return;
        }
        let cbp = tf::cbp(t);
        let load = match tf::cld(t) {
            1 => true,
            2 => {
                self.cbp0 = cbp;
                true
            }
            3 => {
                self.cbp1 = cbp;
                true
            }
            4 => {
                let l = self.cbp0 != cbp;
                self.cbp0 = cbp;
                l
            }
            5 => {
                let l = self.cbp1 != cbp;
                self.cbp1 = cbp;
                l
            }
            _ => false,
        };
        if !load {
            return;
        }
        let eight = psm::eight(p);
        let n = if eight { 256u32 } else { 16 };
        let c32 = clut32(tf::cpsm(t));
        let send = table.palettes.get(&cbp).filter(|s| s.ct16 != c32);
        // CSM2 (a row of TEXCLUT) is not followed: those rows are unknown.
        let csm1 = tf::csm(t) == 0;
        for i in 0..n {
            let (x, y) = if eight {
                let j = (i & 0xe7) | ((i & 0x08) << 1) | ((i & 0x10) >> 1);
                (j % 16, j / 16)
            } else {
                (i % 8, i / 8)
            };
            let v = if csm1 { send.and_then(|s| s.at(x, y)) } else { None };
            let slot = |k: usize| k / 16;
            if c32 {
                let off = if eight { 0 } else { (tf::csa(t) & 15) * 16 };
                let k = ((off + i) & 255) as usize;
                self.buf[k] = v.unwrap_or(0) as u16;
                self.buf[k + 256] = (v.unwrap_or(0) >> 16) as u16;
                self.known[slot(k)] = v.is_some();
                self.known[slot(k + 256)] = v.is_some();
            } else {
                let k = ((tf::csa(t) * 16 + i) & 511) as usize;
                self.buf[k] = v.unwrap_or(0) as u16;
                self.known[slot(k)] = v.is_some();
            }
        }
    }

    /// The palette (RGBA8, index order) a draw with `TEX0` `t` samples, or
    /// `None` when part of it never came from a send the table saw.
    pub fn palette(&self, t: u64, texa: Texa) -> Option<Vec<u32>> {
        let eight = psm::eight(tf::psm(t));
        let n = if eight { 256 } else { 16 };
        let c32 = clut32(tf::cpsm(t));
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let v = if c32 {
                let off = if eight { 0 } else { (tf::csa(t) as usize & 15) * 16 };
                let k = (off + i) & 255;
                if !self.known[k / 16] || !self.known[(k + 256) / 16] {
                    return None;
                }
                u32::from(self.buf[k]) | u32::from(self.buf[k + 256]) << 16
            } else {
                let k = (tf::csa(t) as usize * 16 + i) & 511;
                if !self.known[k / 16] {
                    return None;
                }
                expand16(u32::from(self.buf[k]), texa)
            };
            out.push(v);
        }
        Some(out)
    }
}

/// Textures decoded with a palette other than their entry's own, by
/// (pixels, palette, `TEXA`).
#[allow(clippy::type_complexity)]
fn composed() -> &'static Mutex<HashMap<(usize, u64), (Arc<Pixels>, Arc<Texture>)>> {
    static C: OnceLock<Mutex<HashMap<(usize, u64), (Arc<Pixels>, Arc<Texture>)>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

impl PartialEq for Table {
    fn eq(&self, o: &Table) -> bool {
        self.version == o.version
    }
}

impl Table {
    /// The texture a draw with this `TEX0` samples, if the table has it.
    pub fn get(&self, tex0: u64) -> Option<&Arc<Entry>> {
        self.entries.get(&(tex0 & KEY))
    }

    /// The texture of the game's `TEX_INFO` record at `tex_info` with
    /// palette `clut_no` (as `classTEX_HANDLE::get_tex0` picks it).
    pub fn by_tex_info(&self, tex_info: u32, clut_no: u32) -> Option<&Arc<Entry>> {
        self.entries.get(self.by_info.get(&(tex_info, clut_no))?)
    }

    /// The decoded texture and its content id for a draw with `tex0` and
    /// `texa`.
    pub fn lookup(&self, tex0: u64, texa: u64) -> Option<Arc<Texture>> {
        Some(self.get(tex0)?.texture(Texa(texa)))
    }

    /// The palettized texture filed under `tex0`, in the colours `pal`
    /// (index order) instead of its entry's own: for 2D lists, which may
    /// draw with a palette an earlier `TEX0` loaded.
    pub fn lookup_pal(&self, tex0: u64, texa: u64, pal: &[u32]) -> Option<Arc<Texture>> {
        let p = tf::psm(tex0);
        if !psm::palettized(p) {
            return None;
        }
        let pal = pal.get(..if psm::eight(p) { 256 } else { 16 })?;
        let e = self.get(tex0)?;
        if e.palette.as_deref() == Some(pal) {
            return Some(e.texture(Texa(texa)));
        }
        Some(compose(&e.pixels, Some(pal), Texa(texa)))
    }

    /// The texture a draw samples given the palette buffer as `clut`
    /// holds it (2D lists that load palettes with `CLD`/`CSA`/`CT16`).
    /// Pixels come from the entry filed under `tex0`, or else the last
    /// picture filed with the same pixel fields.
    pub fn lookup_with(&self, tex0: u64, texa: u64, clut: &Clut) -> Option<Arc<Texture>> {
        let texa = Texa(texa);
        let entry = self.get(tex0);
        if !psm::palettized(tf::psm(tex0)) {
            return match entry {
                Some(e) => Some(e.texture(texa)),
                None => {
                    let px = self.pictures.get(&(tex0 & PIXEL_KEY))?;
                    Some(compose(px, None, texa))
                }
            };
        }
        let pal = clut.palette(tex0, texa)?;
        if let Some(e) = entry {
            if e.palette.as_deref() == Some(&pal[..]) {
                return Some(e.texture(texa));
            }
        }
        let px = entry.map(|e| &e.pixels).or_else(|| self.pictures.get(&(tex0 & PIXEL_KEY)))?;
        Some(compose(px, Some(&pal), texa))
    }

    /// The palette rectangle last sent to slot `cbp`.
    pub fn palette_send(&self, cbp: u16) -> Option<&PaletteSend> {
        self.palettes.get(&cbp)
    }

    /// Records a palette send (later sends to the slot replace it).
    pub fn send_palette(&mut self, cbp: u16, send: PaletteSend) {
        self.palettes.insert(cbp, send);
    }

    /// Replaces the pixels of every texture filed with these pixel fields
    /// (a picture sent again over the same place), keeping their palettes.
    pub fn replace_pixels(&mut self, pixel_key: u64, px: Arc<Pixels>) -> usize {
        let keys: Vec<u64> = self.entries.keys().copied().filter(|k| k & PIXEL_KEY == pixel_key).collect();
        for &k in &keys {
            let e = &self.entries[&k];
            let n = Entry::new(px.clone(), e.palette.clone(), e.frame, e.tex_info, e.clut_no);
            self.entries.insert(k, Arc::new(n));
        }
        self.pictures.insert(pixel_key, px);
        keys.len()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> impl Iterator<Item = (u64, &Arc<Entry>)> {
        self.entries.iter().map(|(k, e)| (*k, e))
    }

    /// Files `e` under `tex0`, replacing what was there.
    pub fn insert(&mut self, tex0: u64, e: Entry) {
        let key = tex0 & KEY;
        self.by_info.insert((e.tex_info, e.clut_no), key);
        self.pictures.insert(key & PIXEL_KEY, e.pixels.clone());
        self.entries.insert(key, Arc::new(e));
    }

    /// Drops every texture loaded into VRAM frame `frame`.
    pub fn drop_frame(&mut self, frame: u8) -> usize {
        let before = self.entries.len();
        self.entries.retain(|_, e| e.frame != frame);
        let entries = &self.entries;
        self.by_info.retain(|_, k| entries.contains_key(k));
        self.pictures.retain(|pk, px| entries.iter().any(|(k, e)| k & PIXEL_KEY == *pk && Arc::ptr_eq(&e.pixels, px)));
        before - self.entries.len()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.by_info.clear();
        self.pictures.clear();
        self.palettes.clear();
    }
}

static ENABLED: AtomicBool = AtomicBool::new(true);
static ENV: OnceLock<bool> = OnceLock::new();
static VERSION: AtomicU64 = AtomicU64::new(1);

fn current_cell() -> &'static Mutex<Arc<Table>> {
    static C: OnceLock<Mutex<Arc<Table>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(Arc::new(Table::default())))
}

/// Whether native items take their textures from the table (F1 > Display >
/// Texture source; `SOR_TEX_TABLE=0` forces it off).
pub fn enabled() -> bool {
    *ENV.get_or_init(|| std::env::var("SOR_TEX_TABLE").map_or(true, |v| v != "0")) && ENABLED.load(Relaxed)
}

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Relaxed);
}

/// The table as it is now.
pub fn current() -> Arc<Table> {
    current_cell().lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Changes the table: `f` edits a copy, which becomes the current table
/// (frames captured earlier keep the old one).
pub fn update(f: impl FnOnce(&mut Table)) {
    let mut cur = current_cell().lock().unwrap_or_else(|e| e.into_inner());
    let mut t = Table {
        version: VERSION.fetch_add(1, Relaxed) + 1,
        entries: cur.entries.clone(),
        by_info: cur.by_info.clone(),
        pictures: cur.pictures.clone(),
        palettes: cur.palettes.clone(),
    };
    f(&mut t);
    *cur = Arc::new(t);
}

/// Counters (`SOR_TEX_TABLE_LOG=1` prints them; checks fill the last two).
#[derive(Debug, Default, Clone, Copy)]
pub struct Stats {
    /// Texture files the game registered, pictures filed, files skipped
    /// (a layout the table does not read yet).
    pub files: u64,
    pub pictures: u64,
    pub skipped: u64,
    /// Native texture lookups served by the table / left to the GS path.
    pub hits: u64,
    pub misses: u64,
    /// Checked lookups whose texels differ from the GS path's.
    pub checked: u64,
    pub differ: u64,
    /// Effect animation frames sent into a filed texture / into none.
    pub anim: u64,
    pub anim_missing: u64,
    /// Filed textures whose palette slot was sent new colours.
    pub repaints: u64,
}

static STATS: Mutex<Stats> = Mutex::new(Stats { files: 0, pictures: 0, skipped: 0, hits: 0, misses: 0, checked: 0, differ: 0, anim: 0, anim_missing: 0, repaints: 0 });

pub fn stats() -> Stats {
    *STATS.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn count(f: impl FnOnce(&mut Stats)) {
    f(&mut STATS.lock().unwrap_or_else(|e| e.into_inner()));
}

/// `SOR_TEX_TABLE_CHECK=1`: also decode every table texture the GS way and
/// count differences.
pub fn checking() -> bool {
    static C: OnceLock<bool> = OnceLock::new();
    *C.get_or_init(|| std::env::var_os("SOR_TEX_TABLE_CHECK").is_some())
}

/// `SOR_TEX_TABLE_LOG=1`: what the hook files, and misses.
pub fn logging() -> bool {
    static C: OnceLock<bool> = OnceLock::new();
    *C.get_or_init(|| std::env::var_os("SOR_TEX_TABLE_LOG").is_some())
}

#[cfg(test)]
mod tests {
    #[test]
    fn clut_buffer_follows_cld_and_csa() {
        // A 4-bit picture whose 2x1 pixels use indices 1 and 2.
        let px = Arc::new(Pixels { psm: psm::T4, width: 2, height: 1, data: vec![0x21].into() });
        let pal_a: Vec<u32> = (0..16).map(|i| 0x8000_0000 | i).collect();
        let pal_b: Vec<u32> = (0..16).map(|i| 0x8000_0100 | i).collect();
        let mut t = Table::default();
        let send = |p: &Vec<u32>| PaletteSend { ct16: false, width: 8, height: 2, data: p.clone().into() };
        t.send_palette(0x1d00, send(&pal_a));
        t.send_palette(0x1d01, send(&pal_b));
        // TEX0: TBP0 0x100, TBW 1, PSM T4, TW 1, TH 0, CBP, CPSM CT32, CSM1.
        let tex0 = |cbp: u64, csa: u64, cld: u64| 0x100 | 1 << 14 | u64::from(psm::T4) << 20 | 1 << 26 | cbp << 37 | csa << 56 | cld << 61;
        t.insert(tex0(0x1d00, 0, 0), Entry::new(px, Some(pal_a.clone().into()), 0, 0, 0));
        let mut clut = Clut::default();
        // Nothing loaded yet: unknown.
        assert!(t.lookup_with(tex0(0x1d00, 0, 0), 0, &clut).is_none());
        clut.set_tex0(&t, tex0(0x1d00, 0, 1));
        let a = t.lookup_with(tex0(0x1d00, 0, 0), 0, &clut).expect("loaded");
        assert_eq!(a.texels, vec![pal_a[1], pal_a[2]]);
        // CLD 0 with another CBP keeps the loaded colours (as the GS does).
        let kept = t.lookup_with(tex0(0x1d01, 0, 0), 0, &clut).expect("buffer kept");
        assert_eq!(kept.texels, vec![pal_a[1], pal_a[2]]);
        // Palette B loaded at CSA 1: a draw at CSA 1 sees it, CSA 0 still A.
        clut.set_tex0(&t, tex0(0x1d01, 1, 1));
        let b = t.lookup_with(tex0(0x1d01, 1, 0), 0, &clut).expect("csa 1");
        assert_eq!(b.texels, vec![pal_b[1], pal_b[2]]);
        let a2 = t.lookup_with(tex0(0x1d00, 0, 0), 0, &clut).expect("csa 0");
        assert_eq!(a2.id, a.id);
        // CLD 4 reloads only when CBP changes from CBP0.
        clut.set_tex0(&t, tex0(0x1d01, 0, 4));
        assert_eq!(t.lookup_with(tex0(0x1d01, 0, 0), 0, &clut).expect("b").texels, vec![pal_b[1], pal_b[2]]);
    }

    use super::*;

    fn px(psm: u8, w: u32, h: u32, data: Vec<u8>) -> Arc<Pixels> {
        Arc::new(Pixels { psm, width: w, height: h, data: data.into() })
    }

    #[test]
    fn four_bit_pixels_low_nibble_first() {
        let p = px(psm::T4, 4, 1, vec![0x21, 0x43]);
        let pal: Vec<u32> = (0..16).map(|i| 0x8000_0000 | i).collect();
        let t = decode(&p, Some(&pal), Texa(0));
        assert_eq!(t.texels, vec![0x8000_0001, 0x8000_0002, 0x8000_0003, 0x8000_0004]);
    }

    #[test]
    fn sixteen_bit_alpha_follows_texa() {
        let p = px(psm::CT16, 2, 1, vec![0x1f, 0x80, 0x00, 0x00]);
        let texa = Texa(0x30 | 0x40 << 32 | 1 << 15);
        let t = decode(&p, None, texa);
        assert_eq!(t.texels[0], 0xf8 | 0x40 << 24);
        assert_eq!(t.texels[1], 0, "AEM: black is clear");
    }

    #[test]
    fn id_is_the_gs_paths_content_hash() {
        // Same formula as sor_gs::tex::content_hash (checked there too).
        let t = decode(&px(psm::CT32, 1, 1, vec![1, 2, 3, 4]), None, Texa(0));
        assert_eq!(t.id, content_hash(1, 1, &[0x0403_0201]));
    }

    #[test]
    fn frames_keep_the_table_they_were_made_with() {
        update(|t| t.clear());
        let before = current();
        update(|t| t.insert(0x1234, Entry::new(px(psm::CT32, 1, 1, vec![0; 4]), None, 3, 0x100, 0)));
        let after = current();
        assert!(before.get(0x1234).is_none());
        assert!(after.get(0x1234).is_some());
        assert!(after.by_tex_info(0x100, 0).is_some());
        update(|t| {
            t.drop_frame(3);
        });
        assert!(current().get(0x1234).is_none());
        assert!(after.get(0x1234).is_some());
    }
}
