//! The PC texture store: textures and palettes kept as the game sent them.
//!
//! The game hands the GS its textures as host→local image transfers
//! (`BITBLTBUF`/`TRXPOS`/`TRXREG`, then IMAGE data): plain rows of pixels in
//! the texture's own format. The store keeps each finished upload as that
//! linear PC-side copy ([`Upload`]), so a texture is read from the rows the
//! game sent instead of from the GS's swizzled page/block layout in
//! [`LocalMemory`](crate::mem::LocalMemory).
//!
//! A texture (or palette) is served from the store when uploads in the same
//! format, at the same base and buffer width, cover every texel it reads,
//! and nothing has written their memory since. Each upload remembers the
//! write generations of the pages it covers; any other write to those pages
//! (a different upload over them, a local→local copy, a whole-memory load)
//! retires it. Two uploads in one format and buffer that fill disjoint
//! rectangles of a shared page both stay.
//!
//! Memory loaded whole (a snapshot or a GS dump) arrived without uploads:
//! a texture that reads only pages unchanged since such a load is imported
//! once into the store from that image ([`Store::import`]) and served from
//! the store afterwards.
//!
//! Anything else falls back to decoding from local memory (counted in
//! [`stats`]). `SOR_TEX_STORE=0` or [`set_enabled`]`(false)` (F1 > Display >
//! Texture source > PS2 memory) turns the store off: every texture is
//! decoded from local memory as before. `SOR_TEX_STORE_CHECK=1` decodes
//! every stored texture both ways and counts differences.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;

use crate::mem::{page_size, LocalMemory, PAGES};
use crate::regs::psm;

/// One finished host→local upload: its destination and the pixel stream.
#[derive(Debug)]
pub struct Upload {
    pub dbp: u32,
    pub dbw: u32,
    pub psm: u8,
    pub x0: u32,
    pub y0: u32,
    pub w: u32,
    pub h: u32,
    /// The pixels in transfer order (row-major from (x0, y0)), packed at
    /// the format's transfer size (4, 8, 16, 24 or 32 bits, low bits
    /// first).
    pub data: Arc<[u8]>,
    /// Unique for these pixels at this place (an identical upload again
    /// keeps it): decoded textures are cached by it.
    pub serial: u64,
    /// Pages it covers, with their write generation once it was written.
    pages: Vec<(usize, u32)>,
    /// Imported from a whole-memory load rather than uploaded.
    pub imported: bool,
}

static SERIAL: AtomicU64 = AtomicU64::new(1);

fn next_serial() -> u64 {
    SERIAL.fetch_add(1, Relaxed)
}

impl Upload {
    fn contains(&self, x: u32, y: u32) -> bool {
        x >= self.x0 && y >= self.y0 && x - self.x0 < self.w && y - self.y0 < self.h
    }

    fn covers(&self, x: u32, y: u32, w: u32, h: u32) -> bool {
        x >= self.x0 && y >= self.y0 && x + w <= self.x0 + self.w && y + h <= self.y0 + self.h
    }

    /// The raw value `LocalMemory::read_pixel` gives for the pixel at
    /// (x, y), which must be inside the upload.
    #[inline]
    pub fn read(&self, x: u32, y: u32) -> u32 {
        let i = u64::from(y - self.y0) * u64::from(self.w) + u64::from(x - self.x0);
        let d = &self.data;
        match psm::transfer_bpp(self.psm) {
            32 => {
                let o = i as usize * 4;
                u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
            }
            24 => {
                let o = i as usize * 3;
                u32::from(d[o]) | u32::from(d[o + 1]) << 8 | u32::from(d[o + 2]) << 16
            }
            16 => {
                let o = i as usize * 2;
                u32::from(u16::from_le_bytes([d[o], d[o + 1]]))
            }
            8 => u32::from(d[i as usize]),
            _ => u32::from(d[(i >> 1) as usize] >> ((i & 1) * 4)) & 0xf,
        }
    }

    fn valid(&self, mem: &LocalMemory) -> bool {
        self.pages.iter().all(|&(p, g)| mem.page_gen(p) == g)
    }
}

/// Where a texture's texels come from: the uploads covering it, newest
/// first (a texel is read from the first that holds it).
#[derive(Debug, Clone)]
pub struct Source {
    pub uploads: Vec<Arc<Upload>>,
}

impl Source {
    /// Raw value at (x, y), as `LocalMemory::read_pixel` would give it.
    #[inline]
    pub fn read(&self, x: u32, y: u32) -> u32 {
        if let [u] = self.uploads.as_slice() {
            return u.read(x, y);
        }
        for u in &self.uploads {
            if u.contains(x, y) {
                return u.read(x, y);
            }
        }
        0
    }
}

/// Uploads on a page another upload writes stay when none of their 256-byte
/// blocks was written (`SOR_TEX_STORE_BLOCKS=0`: the whole page goes, as
/// before, and palettes beside a re-sent one are read from GS memory).
fn block_level() -> bool {
    static B: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *B.get_or_init(|| std::env::var("SOR_TEX_STORE_BLOCKS").map_or(true, |v| v.trim() != "0"))
}

/// Formats whose stored value is exactly what a read in the same format
/// returns (no depth formats: their block order differs).
fn storable(p: u8) -> bool {
    matches!(p, psm::CT32 | psm::CT24 | psm::CT16 | psm::CT16S | psm::T8 | psm::T4 | psm::T8H | psm::T4HL | psm::T4HH)
}

/// The store of one GS model.
#[derive(Debug, Default, Clone)]
pub struct Store {
    /// Uploads by (base, format), newest last.
    by_base: HashMap<(u32, u8), Vec<Arc<Upload>>>,
    /// Bytes held.
    bytes: usize,
    /// Upload being received: destination and the bytes so far.
    pending: Option<(Pending, Vec<u8>)>,
    /// Write generation every page had right after the last whole-memory
    /// load (snapshot, dump), if any.
    loaded_gen: Option<u32>,
    /// After a load: per page, the generation it had when every change
    /// since the load was a kept upload (one of `written`'s blocks).
    clean: Vec<u32>,
    /// After a load: 256-byte blocks kept uploads wrote since.
    written: Vec<bool>,
    /// What was uploaded lately, to know it again.
    recent: Recent,
}

/// Where an upload goes: base, width, format, rectangle.
type Place = (u32, u32, u8, [u32; 4]);

/// The last few different contents uploaded to each place, with their
/// serials. The game takes turns with one piece of GS memory (two textures
/// at the same address, or a texture and the palettes over it) every frame:
/// each comes back with the serial it had, so its decode stays cached
/// instead of being made again, and kept, sixty times a second.
#[derive(Debug, Default, Clone)]
struct Recent {
    by_place: HashMap<Place, Vec<Known>>,
    bytes: usize,
    /// Counts uploads, for `Known::used`.
    now: u64,
}

#[derive(Debug, Clone)]
struct Known {
    serial: u64,
    data: Arc<[u8]>,
    used: u64,
}

/// Contents remembered for one place.
const RECENT_EACH: usize = 8;
/// Bytes remembered in all.
const RECENT_BYTES: usize = 32 << 20;
/// Past that, what was not uploaded within this many uploads goes.
const RECENT_AGE: u64 = 4096;

impl Recent {
    /// Gives `up` the serial (and the bytes) of the same upload made
    /// before, or remembers it.
    fn know(&mut self, up: &mut Upload) {
        self.now += 1;
        let now = self.now;
        let list = self.by_place.entry((up.dbp, up.dbw, up.psm, [up.x0, up.y0, up.w, up.h])).or_default();
        if let Some(k) = list.iter_mut().find(|k| k.data == up.data) {
            k.used = now;
            up.serial = k.serial;
            up.data = k.data.clone();
            return;
        }
        if list.len() >= RECENT_EACH {
            if let Some(i) = (0..list.len()).min_by_key(|&i| list[i].used) {
                self.bytes -= list.swap_remove(i).data.len();
            }
        }
        self.bytes += up.data.len();
        list.push(Known { serial: up.serial, data: up.data.clone(), used: now });
        if self.bytes > RECENT_BYTES {
            self.by_place.retain(|_, l| {
                l.retain(|k| k.used + RECENT_AGE > now);
                !l.is_empty()
            });
            self.bytes = self.by_place.values().flatten().map(|k| k.data.len()).sum();
            if self.bytes > RECENT_BYTES {
                self.by_place.clear();
                self.bytes = 0;
            }
        }
    }
}

#[derive(Debug, Clone)]
struct Pending {
    dbp: u32,
    dbw: u32,
    psm: u8,
    x0: u32,
    y0: u32,
    w: u32,
    h: u32,
    need: usize,
    /// Its pages' generations before it (after a load only).
    gens_before: Vec<(usize, u32)>,
}

/// Bytes the store may hold; past it the oldest half of every list goes
/// (the game re-uploads what it draws with each frame or area).
const STORE_BYTES: usize = 64 << 20;

static ENABLED: AtomicBool = AtomicBool::new(true);
static ENV_READ: std::sync::Once = std::sync::Once::new();
static CHECK: AtomicBool = AtomicBool::new(false);
static LOG: AtomicBool = AtomicBool::new(false);

/// `SOR_TEX_STORE_LOG=1`: counters every 300 frames and the first textures
/// decoded from local memory.
pub(crate) fn logging() -> bool {
    read_env();
    LOG.load(Relaxed)
}

/// Store on or off (F1 > Display > Texture source). `SOR_TEX_STORE=0|1`
/// in the environment wins.
pub fn set_enabled(on: bool) {
    read_env();
    if std::env::var("SOR_TEX_STORE").ok().filter(|v| !v.trim().is_empty()).is_none() {
        ENABLED.store(on, Relaxed);
    }
}

pub fn enabled() -> bool {
    read_env();
    ENABLED.load(Relaxed)
}

pub(crate) fn checking() -> bool {
    read_env();
    CHECK.load(Relaxed)
}

fn read_env() {
    ENV_READ.call_once(|| {
        if let Ok(v) = std::env::var("SOR_TEX_STORE") {
            let v = v.trim();
            if !v.is_empty() {
                ENABLED.store(!matches!(v, "0" | "off" | "false" | "no"), Relaxed);
            }
        }
        CHECK.store(std::env::var("SOR_TEX_STORE_CHECK").is_ok_and(|v| v.trim() == "1"), Relaxed);
        LOG.store(std::env::var("SOR_TEX_STORE_LOG").is_ok_and(|v| v.trim() == "1"), Relaxed);
    });
}

/// Counters since start (all GS models together).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    /// Textures decoded from the store.
    pub stored: u64,
    /// Of those, read (partly) from memory imported after a whole load.
    pub imported: u64,
    /// Textures decoded from local memory instead.
    pub fallback: u64,
    /// Of those, frame buffers the game draws into and samples (render
    /// targets: a GPU renderer samples its own copy, not these texels).
    pub targets: u64,
    /// Palettes (CLUT loads) read from the store / from memory.
    pub clut_stored: u64,
    pub clut_fallback: u64,
    /// `SOR_TEX_STORE_CHECK=1`: stored decodes that differed from local
    /// memory (must stay 0).
    pub check_diffs: u64,
    /// Uploads kept.
    pub uploads: u64,
}

static STORED: AtomicU64 = AtomicU64::new(0);
static IMPORTED: AtomicU64 = AtomicU64::new(0);
static FALLBACK: AtomicU64 = AtomicU64::new(0);
static TARGETS: AtomicU64 = AtomicU64::new(0);
static CLUT_STORED: AtomicU64 = AtomicU64::new(0);
static CLUT_FALLBACK: AtomicU64 = AtomicU64::new(0);
static CHECK_DIFFS: AtomicU64 = AtomicU64::new(0);
static UPLOADS: AtomicU64 = AtomicU64::new(0);

pub fn stats() -> Stats {
    Stats {
        stored: STORED.load(Relaxed),
        imported: IMPORTED.load(Relaxed),
        fallback: FALLBACK.load(Relaxed),
        targets: TARGETS.load(Relaxed),
        clut_stored: CLUT_STORED.load(Relaxed),
        clut_fallback: CLUT_FALLBACK.load(Relaxed),
        check_diffs: CHECK_DIFFS.load(Relaxed),
        uploads: UPLOADS.load(Relaxed),
    }
}

pub(crate) fn count_target() {
    TARGETS.fetch_add(1, Relaxed);
}

pub(crate) fn count_decode(from_store: bool, imported: bool) {
    if from_store {
        STORED.fetch_add(1, Relaxed);
        if imported {
            IMPORTED.fetch_add(1, Relaxed);
        }
    } else {
        FALLBACK.fetch_add(1, Relaxed);
    }
}

/// The first few check differences are printed.
pub(crate) fn check_diffs_logged() -> bool {
    CHECK_DIFFS.load(Relaxed) <= 20
}

pub(crate) fn count_clut(from_store: bool) {
    if from_store { &CLUT_STORED } else { &CLUT_FALLBACK }.fetch_add(1, Relaxed);
}

pub(crate) fn count_check_diff() {
    CHECK_DIFFS.fetch_add(1, Relaxed);
}

impl Store {
    /// A host→local transfer starts.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn begin(&mut self, dbp: u32, dbw: u32, p: u8, x0: u32, y0: u32, w: u32, h: u32, mem: &LocalMemory) {
        self.pending = None;
        if !storable(p) || w == 0 || h == 0 || x0 + w > 2048 || y0 + h > 2048 {
            return;
        }
        // A row past the buffer's width lands on later pages and can
        // overwrite pixels of the same upload: not a plain image.
        if x0 + w > dbw.max(1) * 64 {
            return;
        }
        let bits = u64::from(w) * u64::from(h) * u64::from(psm::transfer_bpp(p));
        let need = bits.div_ceil(8) as usize;
        self.drop_stale(p, dbp, dbw, x0, y0, w, h, mem);
        let gens_before = if self.loaded_gen.is_some() {
            LocalMemory::pages_covered(p, dbp, dbw.max(1), x0, y0, w, h).into_iter().map(|pg| (pg, mem.page_gen(pg))).collect()
        } else {
            Vec::new()
        };
        self.pending = Some((Pending { dbp, dbw, psm: p, x0, y0, w, h, need, gens_before }, Vec::with_capacity(need)));
    }

    /// The transfer in progress will not be whole (restored mid-way).
    pub(crate) fn cancel(&mut self) {
        self.pending = None;
    }

    /// Image data for the transfer in progress.
    pub(crate) fn data(&mut self, d: &[u8]) {
        if let Some((p, buf)) = self.pending.as_mut() {
            let take = (p.need - buf.len()).min(d.len());
            buf.extend_from_slice(&d[..take]);
        }
    }

    /// The transfer finished and memory holds its data.
    pub(crate) fn end(&mut self, mem: &LocalMemory) {
        let Some((p, buf)) = self.pending.take() else { return };
        if buf.len() < p.need {
            return;
        }
        // After a load: the pages stay importable outside its blocks.
        if self.loaded_gen.is_some() && !self.clean.is_empty() {
            let n = self.written.len();
            for b in crate::mem::blocks_covered(p.psm, p.dbp, p.dbw.max(1), p.x0, p.y0, p.w, p.h) {
                self.written[b as usize % n] = true;
            }
            for &(pg, g) in &p.gens_before {
                if self.clean[pg % PAGES] == g {
                    self.clean[pg % PAGES] = mem.page_gen(pg);
                }
            }
        }
        let pages: Vec<(usize, u32)> = LocalMemory::pages_covered(p.psm, p.dbp, p.dbw.max(1), p.x0, p.y0, p.w, p.h)
            .into_iter()
            .map(|pg| (pg, mem.page_gen(pg)))
            .collect();
        let up = Upload {
            dbp: p.dbp,
            dbw: p.dbw,
            psm: p.psm,
            x0: p.x0,
            y0: p.y0,
            w: p.w,
            h: p.h,
            data: buf.into(),
            serial: next_serial(),
            pages,
            imported: false,
        };
        self.insert(up, mem);
        UPLOADS.fetch_add(1, Relaxed);
    }

    /// Before an upload writes over (`p`, `bp`, `bw`, rect): uploads there
    /// that something else has already written over go now (the new write
    /// would hide that their pages changed).
    #[allow(clippy::too_many_arguments)]
    fn drop_stale(&mut self, p: u8, bp: u32, bw: u32, x: u32, y: u32, w: u32, h: u32, mem: &LocalMemory) {
        let mut hit = vec![false; PAGES];
        for pg in LocalMemory::pages_covered(p, bp, bw.max(1), x, y, w, h) {
            hit[pg % PAGES] = true;
        }
        let mut freed = 0;
        for list in self.by_base.values_mut() {
            list.retain(|u| {
                let keep = !u.pages.iter().any(|&(pg, _)| hit[pg % PAGES]) || u.valid(mem);
                if !keep {
                    freed += u.data.len();
                }
                keep
            });
        }
        self.by_base.retain(|_, l| !l.is_empty());
        self.bytes -= freed.min(self.bytes);
    }

    /// A whole-memory load (snapshot, dump): every upload goes; textures
    /// are imported from the loaded image when first used.
    pub(crate) fn memory_loaded(&mut self, mem: &LocalMemory) {
        self.by_base.clear();
        self.bytes = 0;
        self.pending = None;
        self.loaded_gen = Some(mem.page_gen(0));
        self.clean = if block_level() { (0..PAGES).map(|p| mem.page_gen(p)).collect() } else { Vec::new() };
        self.written = if block_level() { vec![false; 16384] } else { Vec::new() };
    }

    fn insert(&mut self, up: Upload, mem: &LocalMemory) {
        let mut hit = vec![false; PAGES];
        for &(p, _) in &up.pages {
            hit[p % PAGES] = true;
        }
        let key = (up.dbp, up.psm);
        let mut up = up;
        // The same pixels to the same place again (the game re-uploads its
        // textures every frame): keep the serial, so decodes stay cached.
        self.recent.know(&mut up);
        let mut freed = 0;
        // The 256-byte blocks the new upload wrote (worked out when an
        // older upload shares one of its pages).
        let mut new_blocks: Option<Vec<u32>> = None;
        let block_level = block_level();
        for (&k, list) in self.by_base.iter_mut() {
            list.retain_mut(|u| {
                if !u.pages.iter().any(|&(p, _)| hit[p % PAGES]) {
                    return true;
                }
                // Same buffer and format: the new data replaced exactly the
                // pixels the two share, and lookups read the newer first; one
                // it covers whole is gone.
                let same = k == key && u.dbw == up.dbw;
                let hidden = up.x0 <= u.x0 && up.y0 <= u.y0 && u.x0 + u.w <= up.x0 + up.w && u.y0 + u.h <= up.y0 + up.h;
                // Another buffer on a shared page (a palette next to the
                // one a screen effect re-sends every frame): untouched when
                // no block of it was written.
                let apart = !same
                    && block_level
                    && {
                        let nb = new_blocks.get_or_insert_with(|| {
                            crate::mem::blocks_covered(up.psm, up.dbp, up.dbw.max(1), up.x0, up.y0, up.w, up.h)
                        });
                        crate::mem::blocks_covered(u.psm, u.dbp, u.dbw.max(1), u.x0, u.y0, u.w, u.h)
                            .iter()
                            .all(|b| nb.binary_search(b).is_err())
                    };
                // Its own other pages must still be as it left them.
                if ((same && !hidden) || apart) && u.pages.iter().all(|&(p, g)| hit[p % PAGES] || mem.page_gen(p) == g) {
                    let mut v = (**u).clone_meta();
                    for e in &mut v.pages {
                        e.1 = mem.page_gen(e.0);
                    }
                    *u = Arc::new(v);
                    true
                } else {
                    freed += u.data.len();
                    false
                }
            });
        }
        self.by_base.retain(|_, l| !l.is_empty());
        self.bytes -= freed.min(self.bytes);
        self.bytes += up.data.len();
        self.by_base.entry(key).or_default().push(Arc::new(up));
        if self.bytes > STORE_BYTES {
            self.bytes = 0;
            for l in self.by_base.values_mut() {
                let drop = l.len() / 2;
                l.drain(..drop);
                self.bytes += l.iter().map(|u| u.data.len()).sum::<usize>();
            }
            self.by_base.retain(|_, l| !l.is_empty());
        }
    }

    /// The uploads that hold every texel of the `w`×`h` image at (0, 0) of
    /// buffer (`bp`, `bw`, `p`), if nothing has written over them.
    /// `None`: read local memory instead.
    pub fn find(&mut self, p: u8, bp: u32, bw: u32, x: u32, y: u32, w: u32, h: u32, mem: &LocalMemory) -> Option<Source> {
        if !enabled() || !storable(p) {
            return None;
        }
        let bw = bw.max(1);
        let (pw, ph) = page_size(p);
        // Within the first page a pixel's address doesn't depend on the
        // buffer width (palettes are read with width 1).
        let first_page = x + w <= pw && y + h <= ph;
        if let Some(list) = self.by_base.get_mut(&(bp, p)) {
            list.retain(|u| u.valid(mem));
            let usable = |u: &&Arc<Upload>| u.dbw.max(1) == bw || (first_page && u.x0 + u.w <= pw && u.y0 + u.h <= ph);
            // Newest first, down to the first that holds all of it (most
            // textures are one upload).
            let mut parts: Vec<Arc<Upload>> = Vec::new();
            for u in list.iter().rev().filter(usable) {
                if x < u.x0 + u.w && u.x0 < x + w && y < u.y0 + u.h && u.y0 < y + h {
                    parts.push(u.clone());
                    if u.covers(x, y, w, h) {
                        break;
                    }
                }
            }
            if !parts.is_empty() && covered(&parts, x, y, w, h) {
                return Some(Source { uploads: parts });
            }
        }
        self.import(p, bp, bw, x, y, w, h, mem)
    }

    /// After a whole-memory load: a texture whose pages are all unchanged
    /// since is copied out of that image once and kept like an upload.
    fn import(&mut self, p: u8, bp: u32, bw: u32, x: u32, y: u32, w: u32, h: u32, mem: &LocalMemory) -> Option<Source> {
        let g = self.loaded_gen?;
        if x + w > bw * 64 || x + w > 2048 || y + h > 2048 {
            return None;
        }
        let pages = LocalMemory::pages_covered(p, bp, bw, x, y, w, h);
        if !pages.iter().all(|&pg| mem.page_gen(pg) == g) {
            // Pages that only kept uploads changed since: fine when none
            // of them wrote this texture's blocks.
            let clean = !self.clean.is_empty()
                && pages.iter().all(|&pg| mem.page_gen(pg) == self.clean[pg % PAGES])
                && crate::mem::blocks_covered(p, bp, bw, x, y, w, h).iter().all(|&b| !self.written[b as usize % self.written.len()]);
            if !clean {
                return None;
            }
        }
        let bpp = psm::transfer_bpp(p);
        let mut data = vec![0u8; (u64::from(w) * u64::from(h) * u64::from(bpp)).div_ceil(8) as usize];
        let mut i = 0usize;
        for yy in y..y + h {
            for xx in x..x + w {
                let v = mem.read_pixel(p, bp, bw, xx, yy);
                match bpp {
                    32 => data[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes()),
                    24 => data[i * 3..i * 3 + 3].copy_from_slice(&v.to_le_bytes()[..3]),
                    16 => data[i * 2..i * 2 + 2].copy_from_slice(&(v as u16).to_le_bytes()),
                    8 => data[i] = v as u8,
                    _ => data[i >> 1] |= ((v & 0xf) as u8) << ((i & 1) * 4),
                }
                i += 1;
            }
        }
        let up = Arc::new(Upload {
            dbp: bp,
            dbw: bw,
            psm: p,
            x0: x,
            y0: y,
            w,
            h,
            data: data.into(),
            serial: next_serial(),
            pages: pages.into_iter().map(|pg| (pg, mem.page_gen(pg))).collect(),
            imported: true,
        });
        self.bytes += up.data.len();
        self.by_base.entry((bp, p)).or_default().insert(0, up.clone());
        Some(Source { uploads: vec![up] })
    }

    /// Uploads held (tests, stats).
    pub fn len(&self) -> usize {
        self.by_base.values().map(Vec::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Upload {
    /// A copy sharing nothing but the same fields (pages are re-stamped by
    /// the caller).
    fn clone_meta(&self) -> Upload {
        Upload {
            dbp: self.dbp,
            dbw: self.dbw,
            psm: self.psm,
            x0: self.x0,
            y0: self.y0,
            w: self.w,
            h: self.h,
            data: self.data.clone(),
            serial: self.serial,
            pages: self.pages.clone(),
            imported: self.imported,
        }
    }
}

/// Every pixel of the rectangle is in one of `parts`.
fn covered(parts: &[Arc<Upload>], x: u32, y: u32, w: u32, h: u32) -> bool {
    // Rows split at every part edge; each band is checked at its first row.
    let mut ys: Vec<u32> = vec![y, y + h];
    for u in parts {
        for v in [u.y0, u.y0 + u.h] {
            if v > y && v < y + h {
                ys.push(v);
            }
        }
    }
    ys.sort_unstable();
    ys.dedup();
    for band in ys.windows(2) {
        let yy = band[0];
        let mut spans: Vec<(u32, u32)> = parts
            .iter()
            .filter(|u| yy >= u.y0 && yy < u.y0 + u.h)
            .map(|u| (u.x0, u.x0 + u.w))
            .collect();
        spans.sort_unstable();
        let mut reach = x;
        for (a, b) in spans {
            if a > reach {
                break;
            }
            reach = reach.max(b);
        }
        if reach < x + w {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gs::Gs;
    use crate::regs::*;

    fn rng(seed: &mut u64) -> u8 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed as u8
    }

    #[allow(clippy::too_many_arguments)]
    fn upload(gs: &mut Gs, p: u8, bp: u32, bw: u32, x: u32, y: u32, w: u32, h: u32, seed: u64) {
        gs.write_reg(BITBLTBUF, u64::from(bp) << 32 | u64::from(bw) << 48 | u64::from(p) << 56);
        gs.write_reg(TRXPOS, u64::from(x) << 32 | u64::from(y) << 48);
        gs.write_reg(TRXREG, u64::from(w) | u64::from(h) << 32);
        gs.write_reg(TRXDIR, 0);
        let bytes = (u64::from(w) * u64::from(h) * u64::from(psm::transfer_bpp(p))).div_ceil(8) as usize;
        let mut s = seed | 1;
        let data: Vec<u8> = (0..bytes.next_multiple_of(16)).map(|_| rng(&mut s)).collect();
        // In two pieces, as the game's packets split them.
        let half = (bytes / 2) & !15;
        gs.image_data(&data[..half]);
        gs.image_data(&data[half..]);
    }

    fn same_as_memory(gs: &mut Gs, p: u8, bp: u32, bw: u32, w: u32, h: u32) -> bool {
        let mem = gs.mem.clone();
        let Some(src) = gs.store.find(p, bp, bw, 0, 0, w, h, &mem) else { return false };
        for y in 0..h {
            for x in 0..w {
                assert_eq!(src.read(x, y), mem.read_pixel(p, bp, bw, x, y), "psm {p:#x} at {x},{y}");
            }
        }
        true
    }

    const FORMATS: [u8; 9] = [psm::CT32, psm::CT24, psm::CT16, psm::CT16S, psm::T8, psm::T4, psm::T8H, psm::T4HL, psm::T4HH];

    #[test]
    fn every_format_reads_like_local_memory() {
        for (i, &p) in FORMATS.iter().enumerate() {
            let mut gs = Gs::new();
            // Unaligned base, a buffer wider than the texture.
            upload(&mut gs, p, 0x1230, 4, 0, 0, 128, 96, i as u64 + 7);
            assert!(same_as_memory(&mut gs, p, 0x1230, 4, 128, 96), "psm {p:#x}");
            // A smaller texture at the same place.
            assert!(same_as_memory(&mut gs, p, 0x1230, 4, 32, 16));
            // Not covered: wider than the upload, or another width.
            assert!(gs.store.find(p, 0x1230, 4, 0, 0, 256, 96, &gs.mem.clone()).is_none());
            if !matches!(p, psm::T4) {
                // (A T4 page is 128x128: inside it the width doesn't matter.)
                assert!(gs.store.find(p, 0x1230, 2, 0, 0, 128, 96, &gs.mem.clone()).is_none(), "psm {p:#x}");
            }
        }
    }

    #[test]
    fn pieces_make_one_texture_and_newer_wins() {
        let mut gs = Gs::new();
        upload(&mut gs, psm::T8, 0x400, 2, 0, 0, 128, 32, 1);
        upload(&mut gs, psm::T8, 0x400, 2, 0, 32, 128, 32, 2);
        assert!(same_as_memory(&mut gs, psm::T8, 0x400, 2, 128, 64));
        // Overlapping rewrite of the middle rows.
        upload(&mut gs, psm::T8, 0x400, 2, 0, 16, 128, 32, 3);
        assert!(same_as_memory(&mut gs, psm::T8, 0x400, 2, 128, 64));
    }

    #[test]
    fn other_writes_retire_uploads() {
        let mut gs = Gs::new();
        upload(&mut gs, psm::CT32, 0x800, 1, 0, 0, 64, 32, 1);
        assert!(same_as_memory(&mut gs, psm::CT32, 0x800, 1, 64, 32));
        // Another format over the same page (high bits only).
        upload(&mut gs, psm::T8H, 0x800, 1, 0, 0, 8, 8, 2);
        assert!(gs.store.find(psm::CT32, 0x800, 1, 0, 0, 64, 32, &gs.mem.clone()).is_none());
        assert!(same_as_memory(&mut gs, psm::T8H, 0x800, 1, 8, 8));
        // A local copy onto it.
        upload(&mut gs, psm::CT32, 0x800, 1, 0, 0, 64, 32, 3);
        upload(&mut gs, psm::CT32, 0x1000, 1, 0, 0, 64, 32, 4);
        gs.write_reg(BITBLTBUF, 0x1000 | 1 << 16 | 0x800u64 << 32 | 1 << 48);
        gs.write_reg(TRXPOS, 0);
        gs.write_reg(TRXREG, 8 | 8 << 32);
        gs.write_reg(TRXDIR, 2);
        assert!(gs.store.find(psm::CT32, 0x800, 1, 0, 0, 64, 32, &gs.mem.clone()).is_none());
        assert!(same_as_memory(&mut gs, psm::CT32, 0x1000, 1, 64, 32));
    }

    #[test]
    fn disjoint_uploads_on_one_page_both_stay() {
        let mut gs = Gs::new();
        upload(&mut gs, psm::CT32, 0, 1, 0, 0, 32, 32, 1);
        upload(&mut gs, psm::CT32, 0, 1, 32, 0, 32, 32, 2);
        assert!(same_as_memory(&mut gs, psm::CT32, 0, 1, 32, 32));
        assert!(same_as_memory(&mut gs, psm::CT32, 0, 1, 64, 32));
    }

    #[test]
    fn palettes_beside_a_resent_one_stay() {
        // Two 16x16 CT32 palettes in one page (blocks 0x1ee4 and 0x1efc):
        // re-sending the second keeps the first.
        let mut gs = Gs::new();
        upload(&mut gs, psm::CT32, 0x1ee4, 1, 0, 0, 16, 16, 1);
        upload(&mut gs, psm::CT32, 0x1efc, 1, 0, 0, 16, 16, 2);
        upload(&mut gs, psm::CT32, 0x1efc, 1, 0, 0, 16, 16, 3);
        assert!(gs.store.find(psm::CT32, 0x1ee4, 1, 0, 0, 16, 16, &gs.mem.clone()).is_some());
        assert!(same_as_memory(&mut gs, psm::CT32, 0x1ee4, 1, 16, 16));
        // One written over in part goes.
        upload(&mut gs, psm::CT32, 0x1ee4, 1, 0, 0, 8, 8, 4);
        upload(&mut gs, psm::T8, 0x1ee4, 1, 0, 0, 16, 16, 5);
        assert!(gs.store.find(psm::CT32, 0x1ee4, 1, 0, 0, 16, 16, &gs.mem.clone()).is_none());
    }

    /// Two textures taking turns at one address, and one under palettes
    /// written over it every frame, keep their serials: decoded once.
    #[test]
    fn textures_taking_turns_keep_their_serials() {
        let mut gs = Gs::new();
        let serial = |gs: &mut Gs, w: u32, h: u32| gs.store.find(psm::T8, 0xf00, 4, 0, 0, w, h, &gs.mem.clone()).unwrap().uploads[0].serial;
        let mut seen = Vec::new();
        for _ in 0..3 {
            for seed in [11, 22] {
                upload(&mut gs, psm::T8, 0xf00, 4, 0, 0, 256, 256, seed);
                assert!(same_as_memory(&mut gs, psm::T8, 0xf00, 4, 256, 256));
                seen.push(serial(&mut gs, 256, 256));
                upload(&mut gs, psm::CT32, 0xf00, 1, 0, 0, 64, 32, seed + 5);
            }
        }
        assert_ne!(seen[0], seen[1]);
        assert_eq!(seen[2..4], seen[..2]);
        assert_eq!(seen[4..], seen[..2]);
        // The same bytes at another place are another upload.
        upload(&mut gs, psm::T8, 0xf00, 4, 0, 0, 256, 128, 11);
        assert!(!seen.contains(&serial(&mut gs, 256, 128)));
    }

    /// What is remembered stays bounded.
    #[test]
    fn remembered_uploads_are_bounded() {
        let mut r = Recent::default();
        let up = |dbp: u32, fill: u32| Upload {
            serial: next_serial(), dbp, dbw: 4, psm: psm::T8, x0: 0, y0: 0, w: 256, h: 256,
            data: fill.to_le_bytes().repeat(1 << 14).into(), pages: Vec::new(), imported: false,
        };
        for i in 0..3000u32 {
            r.know(&mut up(i % 100, i));
            assert!(r.bytes <= RECENT_BYTES);
            assert_eq!(r.bytes, r.by_place.values().flatten().map(|k| k.data.len()).sum::<usize>());
            assert!(r.by_place.values().all(|l| l.len() <= RECENT_EACH));
        }
    }

    #[test]
    fn identical_reupload_keeps_its_serial() {
        let mut gs = Gs::new();
        upload(&mut gs, psm::CT32, 0x40, 1, 0, 0, 64, 32, 9);
        let a = gs.store.find(psm::CT32, 0x40, 1, 0, 0, 64, 32, &gs.mem.clone()).unwrap().uploads[0].serial;
        upload(&mut gs, psm::CT32, 0x40, 1, 0, 0, 64, 32, 9);
        let b = gs.store.find(psm::CT32, 0x40, 1, 0, 0, 64, 32, &gs.mem.clone()).unwrap().uploads[0].serial;
        assert_eq!(a, b);
        upload(&mut gs, psm::CT32, 0x40, 1, 0, 0, 64, 32, 10);
        let c = gs.store.find(psm::CT32, 0x40, 1, 0, 0, 64, 32, &gs.mem.clone()).unwrap().uploads[0].serial;
        assert_ne!(a, c);
    }

    #[test]
    fn snapshot_load_imports_once() {
        let mut gs = Gs::new();
        upload(&mut gs, psm::T4, 0x2000, 2, 0, 0, 128, 128, 5);
        let saved = gs.save_state();
        let mut g2 = Gs::load_state(&saved).unwrap();
        assert!(g2.store.is_empty());
        assert!(same_as_memory(&mut g2, psm::T4, 0x2000, 2, 128, 128));
        assert_eq!(g2.store.len(), 1);
        // Written over since the load: no import.
        upload(&mut g2, psm::CT32, 0x2000, 1, 0, 0, 16, 16, 6);
        assert!(g2.store.find(psm::T4, 0x2000, 2, 0, 0, 128, 128, &g2.mem.clone()).is_none());
    }

    #[test]
    fn palettes_load_the_same() {
        // 8-bit CSM1 (swapped order), 4-bit CSM1 with CSA, 16-bit CSM2.
        let cases: [(u8, u8, u64, u64); 3] = [
            (psm::T8, psm::CT32, 0, 0),
            (psm::T4, psm::CT32, 0, 3),
            (psm::T8, psm::CT16, 1, 0),
        ];
        for (tp, cp, csm, csa) in cases {
            let mut a = Gs::new();
            let (w, h) = if csm == 1 { (256, 1) } else if tp == psm::T8 { (16, 16) } else { (8, 2) };
            let up = if csm == 1 { psm::CT16 } else { cp };
            upload(&mut a, up, 0x3000, 4, 0, 0, w, h, 11);
            a.write_reg(TEXCLUT, 4);
            let tex0 = u64::from(tp) << 20 | 0x3000u64 << 37 | u64::from(cp) << 51 | csm << 55 | csa << 56 | 1u64 << 61;
            let mut b = Gs::new();
            b.mem = a.mem.clone();
            b.write_reg(TEXCLUT, 4);
            a.write_reg(TEX0_1, tex0);
            assert!(!a.store.is_empty());
            b.write_reg(TEX0_1, tex0);
            assert_eq!(a.clut, b.clut, "psm {tp:#x} cpsm {cp:#x} csm {csm}");
            assert!(a.clut.iter().any(|&v| v != 0));
        }
    }
}
