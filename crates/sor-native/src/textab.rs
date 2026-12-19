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

/// The textures the game has loaded, by the `TEX0` it draws them with.
#[derive(Debug, Default)]
pub struct Table {
    /// Bumped on every change (frames compare tables by it).
    pub version: u64,
    entries: HashMap<u64, Arc<Entry>>,
    /// `(TEX_INFO address, clut_no)` -> key, for readers that know the
    /// game's texture records rather than a `TEX0`.
    by_info: HashMap<(u32, u32), u64>,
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
        self.entries.insert(key, Arc::new(e));
    }

    /// Drops every texture loaded into VRAM frame `frame`.
    pub fn drop_frame(&mut self, frame: u8) -> usize {
        let before = self.entries.len();
        self.entries.retain(|_, e| e.frame != frame);
        let entries = &self.entries;
        self.by_info.retain(|_, k| entries.contains_key(k));
        before - self.entries.len()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.by_info.clear();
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
