//! GS local memory: 4 MB, addressed through the hardware's swizzled layouts.
//!
//! Memory is split into 512 pages of 8 KB, each page into 32 blocks of
//! 256 bytes, each block into 4 columns. Each pixel format arranges pixels
//! into blocks and columns differently. The tables below are the layouts
//! from the GS User's Manual (section 8, "Pixel storage format").

use crate::regs::psm;

pub const SIZE: usize = 4 << 20;
pub const PAGES: usize = 512;
const BLOCKS: u32 = 16384;

/// Block arrangement inside a PSMCT32 / PSMT8 page (8 blocks wide, 4 high).
const BLOCK32: [[u8; 8]; 4] = [
    [0, 1, 4, 5, 16, 17, 20, 21],
    [2, 3, 6, 7, 18, 19, 22, 23],
    [8, 9, 12, 13, 24, 25, 28, 29],
    [10, 11, 14, 15, 26, 27, 30, 31],
];
/// Block arrangement inside a PSMCT16 / PSMT4 page (4 blocks wide, 8 high).
const BLOCK16: [[u8; 4]; 8] = [
    [0, 2, 8, 10],
    [1, 3, 9, 11],
    [4, 6, 12, 14],
    [5, 7, 13, 15],
    [16, 18, 24, 26],
    [17, 19, 25, 27],
    [20, 22, 28, 30],
    [21, 23, 29, 31],
];
const BLOCK16S: [[u8; 4]; 8] = [
    [0, 2, 16, 18],
    [1, 3, 17, 19],
    [8, 10, 24, 26],
    [9, 11, 25, 27],
    [4, 6, 20, 22],
    [5, 7, 21, 23],
    [12, 14, 28, 30],
    [13, 15, 29, 31],
];

/// Word offset of pixel (x, y) inside a PSMCT32 block (8x8 pixels).
const fn col32(x: u32, y: u32) -> u32 {
    // Each 8x2 column holds 16 words; inside it, pixels pair up in 2x2
    // groups ordered left to right.
    let col = y / 2;
    let yy = y % 2;
    col * 16 + (x / 2) * 4 + yy * 2 + (x % 2)
}

/// Halfword offset of pixel (x, y) inside a PSMCT16 block (16x8 pixels).
const fn col16(x: u32, y: u32) -> u32 {
    // One 16x2 column holds 32 halfwords (GS manual, PSMCT16 column).
    const T: [[u8; 16]; 2] = [
        [0, 2, 8, 10, 16, 18, 24, 26, 1, 3, 9, 11, 17, 19, 25, 27],
        [4, 6, 12, 14, 20, 22, 28, 30, 5, 7, 13, 15, 21, 23, 29, 31],
    ];
    (y / 2) * 32 + T[(y % 2) as usize][x as usize] as u32
}

/// Byte offset of pixel (x, y) inside a PSMT8 block (16x16 pixels).
const fn col8(x: u32, y: u32) -> u32 {
    const T: [[u8; 16]; 4] = [
        [0, 4, 16, 20, 32, 36, 48, 52, 2, 6, 18, 22, 34, 38, 50, 54],
        [
            8, 12, 24, 28, 40, 44, 56, 60, 10, 14, 26, 30, 42, 46, 58, 62,
        ],
        [33, 37, 49, 53, 1, 5, 17, 21, 35, 39, 51, 55, 3, 7, 19, 23],
        [
            41, 45, 57, 61, 9, 13, 25, 29, 43, 47, 59, 63, 11, 15, 27, 31,
        ],
    ];
    // Each 16x4 column holds 64 bytes; odd columns swap the two 32-byte
    // halves of the even-column pattern.
    let column = y / 4;
    let v = T[(y % 4) as usize][x as usize] as u32;
    column * 64 + if column % 2 == 1 { v ^ 32 } else { v }
}

/// Nibble offset of pixel (x, y) inside a PSMT4 block (32x16 pixels).
const fn col4(x: u32, y: u32) -> u32 {
    const T: [[u8; 32]; 4] = [
        [
            0, 8, 32, 40, 64, 72, 96, 104, 2, 10, 34, 42, 66, 74, 98, 106, 4, 12, 36, 44, 68, 76,
            100, 108, 6, 14, 38, 46, 70, 78, 102, 110,
        ],
        [
            16, 24, 48, 56, 80, 88, 112, 120, 18, 26, 50, 58, 82, 90, 114, 122, 20, 28, 52, 60, 84,
            92, 116, 124, 22, 30, 54, 62, 86, 94, 118, 126,
        ],
        [
            65, 73, 97, 105, 1, 9, 33, 41, 67, 75, 99, 107, 3, 11, 35, 43, 69, 77, 101, 109, 5, 13,
            37, 45, 71, 79, 103, 111, 7, 15, 39, 47,
        ],
        [
            81, 89, 113, 121, 17, 25, 49, 57, 83, 91, 115, 123, 19, 27, 51, 59, 85, 93, 117, 125,
            21, 29, 53, 61, 87, 95, 119, 127, 23, 31, 55, 63,
        ],
    ];
    // Each 32x4 column holds 128 nibbles; odd columns swap the halves.
    let column = y / 4;
    let v = T[(y % 4) as usize][x as usize] as u32;
    column * 128 + if column % 2 == 1 { v ^ 64 } else { v }
}

/// The 4 MB local memory plus a per-page write generation, so caches of
/// decoded textures know when to refresh.
pub struct LocalMemory {
    pub bytes: Vec<u8>,
    gen: Vec<u32>,
    counter: u32,
    /// Content hash of each page, kept until the page is written
    /// (see [`LocalMemory::page_hash`]).
    hashes: Vec<PageHash>,
    /// Per page, a version of its bytes (see [`LocalMemory::sync_from`]):
    /// a new value from `bver_next` on every byte change. Values are
    /// unique to this memory's line of copies (high bits from a global
    /// counter), so two memories with equal versions hold equal bytes.
    bver: Vec<u64>,
    bver_next: u64,
}

fn next_line() -> u64 {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) << 32
}

/// A page's remembered content hash: `ok` is cleared by every write to the
/// page (not tied to the generation counter, which wraps).
#[derive(Default)]
struct PageHash {
    ok: std::sync::atomic::AtomicBool,
    a: std::sync::atomic::AtomicU64,
    b: std::sync::atomic::AtomicU64,
}

impl PageHash {
    fn copy(&self, o: &PageHash) {
        use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
        let ok = o.ok.load(Acquire);
        self.a.store(o.a.load(Relaxed), Relaxed);
        self.b.store(o.b.load(Relaxed), Relaxed);
        self.ok.store(ok, Release);
    }
}

impl Clone for LocalMemory {
    fn clone(&self) -> Self {
        let hashes: Vec<PageHash> = (0..PAGES).map(|_| PageHash::default()).collect();
        for (h, o) in hashes.iter().zip(&self.hashes) {
            h.copy(o);
        }
        LocalMemory {
            bytes: self.bytes.clone(),
            gen: self.gen.clone(),
            counter: self.counter,
            hashes,
            bver: self.bver.clone(),
            bver_next: self.bver_next,
        }
    }
}

impl LocalMemory {
    /// Becomes a copy of `o` without allocating.
    pub fn copy_from(&mut self, o: &LocalMemory) {
        self.bytes.copy_from_slice(&o.bytes);
        self.bver.copy_from_slice(&o.bver);
        self.bver_next = o.bver_next;
        self.gen.copy_from_slice(&o.gen);
        self.counter = o.counter;
        for (h, o) in self.hashes.iter().zip(&o.hashes) {
            h.copy(o);
        }
    }

    /// Becomes a copy of `o`, copying the 4 MB of bytes only when they
    /// changed since this one last took them from `o` (the per-frame copy
    /// for the renderer: with uploads kept in the texture store, memory
    /// bytes rarely change).
    pub fn sync_from(&mut self, o: &LocalMemory) -> usize {
        const PAGE: usize = SIZE / PAGES;
        let mut copied = 0;
        for p in 0..PAGES {
            if self.bver[p] != o.bver[p] {
                self.bytes[p * PAGE..(p + 1) * PAGE].copy_from_slice(&o.bytes[p * PAGE..(p + 1) * PAGE]);
                self.bver[p] = o.bver[p];
                copied += 1;
            }
        }
        self.bver_next = o.bver_next;
        self.gen.copy_from_slice(&o.gen);
        self.counter = o.counter;
        for (h, o) in self.hashes.iter().zip(&o.hashes) {
            h.copy(o);
        }
        copied
    }

    /// A 128-bit hash of the bytes of `page`, computed once after each
    /// write to it. Texture caches key on it instead of rehashing 8 KB
    /// pages every time a texture over them is looked up.
    pub fn page_hash(&self, page: usize) -> (u64, u64) {
        use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};
        let page = page % PAGES;
        let h = &self.hashes[page];
        if h.ok.load(Acquire) {
            return (h.a.load(Relaxed), h.b.load(Relaxed));
        }
        const PAGE: usize = SIZE / PAGES;
        let at = page * PAGE;
        let mut a: u64 = 0x9e37_79b9_7f4a_7c15 ^ page as u64;
        let mut b: u64 = 0xc2b2_ae3d_27d4_eb4f;
        for c in self.bytes[at..at + PAGE].chunks_exact(8) {
            let w = u64::from_le_bytes(c.try_into().unwrap_or([0; 8]));
            a = (a ^ w).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(31);
            b = (b.rotate_left(17) ^ w).wrapping_mul(0xff51_afd7_ed55_8ccd);
        }
        h.a.store(a, Relaxed);
        h.b.store(b, Relaxed);
        h.ok.store(true, Release);
        (a, b)
    }
}

impl Default for LocalMemory {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for LocalMemory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalMemory").finish_non_exhaustive()
    }
}

impl LocalMemory {
    pub fn new() -> Self {
        LocalMemory {
            bytes: vec![0; SIZE],
            gen: vec![0; PAGES],
            counter: 0,
            hashes: (0..PAGES).map(|_| PageHash::default()).collect(),
            bver: vec![0; PAGES],
            bver_next: next_line(),
        }
    }

    pub fn from_bytes(b: &[u8]) -> Self {
        let mut m = Self::new();
        let n = b.len().min(SIZE);
        m.bytes[..n].copy_from_slice(&b[..n]);
        m.bver_next = next_line();
        m.bver.fill(m.bver_next);
        m
    }

    /// Write generation of a page (bumped on every write to it).
    /// Bumped by every write: equal values mean memory is unchanged.
    pub fn write_count(&self) -> u32 {
        self.counter
    }

    pub fn page_gen(&self, page: usize) -> u32 {
        self.gen[page % PAGES]
    }

    fn touch(&mut self, byte_addr: usize) {
        self.counter = self.counter.wrapping_add(1);
        let page = (byte_addr >> 13) % PAGES;
        self.bver_next += 1;
        self.bver[page] = self.bver_next;
        self.gen[page] = self.counter;
        *self.hashes[page].ok.get_mut() = false;
    }

    /// Marks `pages` as written (one new generation), without changing
    /// their bytes: lazy uploads, whose bytes come later.
    pub fn touch_pages(&mut self, pages: &[usize]) {
        self.counter = self.counter.wrapping_add(1);
        for &p in pages {
            let p = p % PAGES;
            self.gen[p] = self.counter;
            *self.hashes[p].ok.get_mut() = false;
        }
    }

    /// Every page's write generation.
    pub fn gens(&self) -> &[u32] {
        &self.gen
    }

    /// Puts back generations from [`LocalMemory::gens`] (after writing
    /// bytes whose change the generations already carry).
    pub fn set_gens(&mut self, gens: &[u32]) {
        self.gen.copy_from_slice(&gens[..PAGES]);
    }

    /// Marks every page as written (after loading a whole memory image).
    pub fn touch_all(&mut self) {
        self.counter = self.counter.wrapping_add(1);
        self.bver_next = next_line();
        self.bver.fill(self.bver_next);
        self.gen.fill(self.counter);
        for h in &mut self.hashes {
            *h.ok.get_mut() = false;
        }
    }

    // ---- address calculation -------------------------------------------

    /// Byte address of a 32-bit pixel. `bp` is in blocks, `bw` in 64-pixel
    /// units.
    pub fn addr32(bp: u32, bw: u32, x: u32, y: u32) -> usize {
        let page = (y / 32) * bw + x / 64;
        let block = BLOCK32[((y / 8) % 4) as usize][((x / 8) % 8) as usize] as u32;
        let b = (bp + page * 32 + block) % BLOCKS;
        (b * 256 + col32(x % 8, y % 8) * 4) as usize
    }

    /// Z32 swaps the block order (block ^ 24).
    pub fn addr32z(bp: u32, bw: u32, x: u32, y: u32) -> usize {
        let page = (y / 32) * bw + x / 64;
        let block = BLOCK32[((y / 8) % 4) as usize][((x / 8) % 8) as usize] as u32 ^ 24;
        let b = (bp + page * 32 + block) % BLOCKS;
        (b * 256 + col32(x % 8, y % 8) * 4) as usize
    }

    fn addr16_with(table: &[[u8; 4]; 8], z: bool, bp: u32, bw: u32, x: u32, y: u32) -> usize {
        let page = (y / 64) * bw + x / 64;
        let mut block = table[((y / 8) % 8) as usize][((x / 16) % 4) as usize] as u32;
        if z {
            block ^= 24;
        }
        let b = (bp + page * 32 + block) % BLOCKS;
        (b * 256 + col16(x % 16, y % 8) * 2) as usize
    }

    pub fn addr16(bp: u32, bw: u32, x: u32, y: u32) -> usize {
        Self::addr16_with(&BLOCK16, false, bp, bw, x, y)
    }
    pub fn addr16s(bp: u32, bw: u32, x: u32, y: u32) -> usize {
        Self::addr16_with(&BLOCK16S, false, bp, bw, x, y)
    }

    /// Byte address of an 8-bit pixel. `bw` is in 64-pixel units and must
    /// be even (a PSMT8 page is 128 pixels wide).
    pub fn addr8(bp: u32, bw: u32, x: u32, y: u32) -> usize {
        let pw = (bw / 2).max(1);
        let page = (y / 64) * pw + x / 128;
        let block = BLOCK32[((y / 16) % 4) as usize][((x / 16) % 8) as usize] as u32;
        let b = (bp + page * 32 + block) % BLOCKS;
        (b * 256 + col8(x % 16, y % 16)) as usize
    }

    /// Nibble address of a 4-bit pixel.
    pub fn addr4(bp: u32, bw: u32, x: u32, y: u32) -> usize {
        let pw = (bw / 2).max(1);
        let page = (y / 128) * pw + x / 128;
        let block = BLOCK16[((y / 16) % 8) as usize][((x / 32) % 4) as usize] as u32;
        let b = (bp + page * 32 + block) % BLOCKS;
        (b * 512 + col4(x % 32, y % 16)) as usize
    }

    // ---- pixel access ----------------------------------------------------

    fn r32(&self, a: usize) -> u32 {
        u32::from_le_bytes(self.bytes[a..a + 4].try_into().unwrap_or([0; 4]))
    }
    // Writes leave the page generation alone when the value is already
    // there: games re-upload unchanged textures every frame, and a bumped
    // generation would make every user decode them again.
    fn w32(&mut self, a: usize, v: u32) {
        if self.r32(a) != v {
            self.bytes[a..a + 4].copy_from_slice(&v.to_le_bytes());
            self.touch(a);
        }
    }
    fn r16(&self, a: usize) -> u16 {
        u16::from_le_bytes([self.bytes[a], self.bytes[a + 1]])
    }
    fn w16(&mut self, a: usize, v: u16) {
        if self.r16(a) != v {
            self.bytes[a..a + 2].copy_from_slice(&v.to_le_bytes());
            self.touch(a);
        }
    }

    /// Reads a pixel's raw stored value in format `psm` (for CT24 the low
    /// 24 bits, for T8H/T4HL/T4HH the index).
    pub fn read_pixel(&self, psm: u8, bp: u32, bw: u32, x: u32, y: u32) -> u32 {
        match psm {
            psm::CT32 => self.r32(Self::addr32(bp, bw, x, y)),
            psm::CT24 => self.r32(Self::addr32(bp, bw, x, y)) & 0x00ff_ffff,
            psm::Z32 => self.r32(Self::addr32z(bp, bw, x, y)),
            psm::Z24 => self.r32(Self::addr32z(bp, bw, x, y)) & 0x00ff_ffff,
            psm::CT16 => self.r16(Self::addr16(bp, bw, x, y)) as u32,
            psm::CT16S => self.r16(Self::addr16s(bp, bw, x, y)) as u32,
            psm::Z16 => self.r16(Self::addr16_with(&BLOCK16, true, bp, bw, x, y)) as u32,
            psm::Z16S => self.r16(Self::addr16_with(&BLOCK16S, true, bp, bw, x, y)) as u32,
            psm::T8 => self.bytes[Self::addr8(bp, bw, x, y)] as u32,
            psm::T4 => {
                let n = Self::addr4(bp, bw, x, y);
                ((self.bytes[n >> 1] >> ((n & 1) * 4)) & 0xf) as u32
            }
            psm::T8H => self.r32(Self::addr32(bp, bw, x, y)) >> 24,
            psm::T4HL => (self.r32(Self::addr32(bp, bw, x, y)) >> 24) & 0xf,
            psm::T4HH => self.r32(Self::addr32(bp, bw, x, y)) >> 28,
            _ => self.r32(Self::addr32(bp, bw, x, y)),
        }
    }

    /// Writes a pixel in format `psm`, touching only the bits the format
    /// owns.
    pub fn write_pixel(&mut self, psm: u8, bp: u32, bw: u32, x: u32, y: u32, v: u32) {
        match psm {
            psm::CT32 => self.w32(Self::addr32(bp, bw, x, y), v),
            psm::Z32 => self.w32(Self::addr32z(bp, bw, x, y), v),
            psm::CT24 => {
                let a = Self::addr32(bp, bw, x, y);
                let o = self.r32(a);
                self.w32(a, (o & 0xff00_0000) | (v & 0x00ff_ffff));
            }
            psm::Z24 => {
                let a = Self::addr32z(bp, bw, x, y);
                let o = self.r32(a);
                self.w32(a, (o & 0xff00_0000) | (v & 0x00ff_ffff));
            }
            psm::CT16 => self.w16(Self::addr16(bp, bw, x, y), v as u16),
            psm::CT16S => self.w16(Self::addr16s(bp, bw, x, y), v as u16),
            psm::Z16 => self.w16(Self::addr16_with(&BLOCK16, true, bp, bw, x, y), v as u16),
            psm::Z16S => self.w16(Self::addr16_with(&BLOCK16S, true, bp, bw, x, y), v as u16),
            psm::T8 => {
                let a = Self::addr8(bp, bw, x, y);
                if self.bytes[a] != v as u8 {
                    self.bytes[a] = v as u8;
                    self.touch(a);
                }
            }
            psm::T4 => {
                let n = Self::addr4(bp, bw, x, y);
                let sh = (n & 1) * 4;
                let b = &mut self.bytes[n >> 1];
                let nb = (*b & !(0xf << sh)) | (((v & 0xf) as u8) << sh);
                if *b != nb {
                    *b = nb;
                    self.touch(n >> 1);
                }
            }
            psm::T8H => {
                let a = Self::addr32(bp, bw, x, y);
                let o = self.r32(a);
                self.w32(a, (o & 0x00ff_ffff) | ((v & 0xff) << 24));
            }
            psm::T4HL => {
                let a = Self::addr32(bp, bw, x, y);
                let o = self.r32(a);
                self.w32(a, (o & !0x0f00_0000) | ((v & 0xf) << 24));
            }
            psm::T4HH => {
                let a = Self::addr32(bp, bw, x, y);
                let o = self.r32(a);
                self.w32(a, (o & !0xf000_0000) | ((v & 0xf) << 28));
            }
            _ => self.w32(Self::addr32(bp, bw, x, y), v),
        }
    }

    /// The pages a `w`×`h` rectangle at (x, y) in a buffer covers.
    pub fn pages_covered(psm: u8, bp: u32, bw: u32, x: u32, y: u32, w: u32, h: u32) -> Vec<usize> {
        let (pw, ph) = page_size(psm);
        let mut v = Vec::new();
        let x1 = x + w.max(1) - 1;
        let y1 = y + h.max(1) - 1;
        let mut yy = y - y % ph;
        while yy <= y1 {
            let mut xx = x - x % pw;
            while xx <= x1 {
                let first = byte_addr(psm, bp, bw, xx, yy) >> 13;
                v.push(first);
                // An unaligned base spills into the next page.
                if bp % 32 != 0 {
                    v.push((first + 1) % PAGES);
                }
                xx += pw;
            }
            yy += ph;
        }
        v.sort_unstable();
        v.dedup();
        v
    }
}

/// Page dimensions in pixels for a format.
pub const fn page_size(p: u8) -> (u32, u32) {
    match p {
        psm::CT16 | psm::CT16S | psm::Z16 | psm::Z16S => (64, 64),
        psm::T8 => (128, 64),
        psm::T4 => (128, 128),
        _ => (64, 32),
    }
}

/// Byte address of a pixel (for page bookkeeping).
pub fn byte_addr(p: u8, bp: u32, bw: u32, x: u32, y: u32) -> usize {
    match p {
        psm::CT16 => LocalMemory::addr16(bp, bw, x, y),
        psm::CT16S => LocalMemory::addr16s(bp, bw, x, y),
        psm::Z16 | psm::Z16S => LocalMemory::addr16(bp, bw, x, y),
        psm::T8 => LocalMemory::addr8(bp, bw, x, y),
        psm::T4 => LocalMemory::addr4(bp, bw, x, y) >> 1,
        psm::Z32 | psm::Z24 => LocalMemory::addr32z(bp, bw, x, y),
        _ => LocalMemory::addr32(bp, bw, x, y),
    }
}

/// Width and height of a 256-byte block in format `p`.
pub const fn block_size(p: u8) -> (u32, u32) {
    match p {
        psm::CT16 | psm::CT16S | psm::Z16 | psm::Z16S => (16, 8),
        psm::T8 => (16, 16),
        psm::T4 => (32, 16),
        _ => (8, 8),
    }
}

/// The 256-byte blocks (byte address / 256) a rectangle of buffer
/// (`bp`, `bw`, `p`) touches, sorted.
pub fn blocks_covered(p: u8, bp: u32, bw: u32, x: u32, y: u32, w: u32, h: u32) -> Vec<u32> {
    let (bx, by) = block_size(p);
    let mut out = Vec::new();
    if w == 0 || h == 0 {
        return out;
    }
    let mut yy = y - y % by;
    while yy < y + h {
        let mut xx = x - x % bx;
        while xx < x + w {
            out.push((byte_addr(p, bp, bw.max(1), xx % 2048, yy % 2048) >> 8) as u32);
            xx += bx;
        }
        yy += by;
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// A host→local transfer in progress (`TRXDIR = 0`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Transfer {
    pub dbp: u32,
    pub dbw: u32,
    pub dpsm: u8,
    pub x0: u32,
    pub y0: u32,
    pub w: u32,
    pub h: u32,
    /// Next pixel, relative to (x0, y0).
    pub x: u32,
    pub y: u32,
    /// Bits carried over from the previous chunk.
    pending: u64,
    pending_bits: u32,
    pub active: bool,
}

impl Transfer {
    pub fn start(dbp: u32, dbw: u32, dpsm: u8, x0: u32, y0: u32, w: u32, h: u32) -> Self {
        Transfer {
            dbp,
            dbw,
            dpsm,
            x0,
            y0,
            w,
            h,
            x: 0,
            y: 0,
            pending: 0,
            pending_bits: 0,
            active: w > 0 && h > 0,
        }
    }

    /// Feeds raw data (one or more quadwords) into local memory.
    pub fn feed(&mut self, mem: &mut LocalMemory, data: &[u8]) {
        if !self.active {
            return;
        }
        let bpp = psm::transfer_bpp(self.dpsm);
        if self.pending_bits == 0 && matches!(bpp, 4 | 8 | 16 | 32) {
            self.feed_aligned(mem, data, bpp);
            return;
        }
        for &byte in data {
            self.pending |= (byte as u64) << self.pending_bits;
            self.pending_bits += 8;
            while self.pending_bits >= bpp {
                let v = (self.pending & ((1u64 << bpp) - 1)) as u32;
                self.pending >>= bpp;
                self.pending_bits -= bpp;
                let px = (self.x0 + self.x) % 2048;
                let py = (self.y0 + self.y) % 2048;
                mem.write_pixel(self.dpsm, self.dbp, self.dbw, px, py, v);
                self.x += 1;
                if self.x >= self.w {
                    self.x = 0;
                    self.y += 1;
                    if self.y >= self.h {
                        self.active = false;
                        return;
                    }
                }
            }
        }
    }
}

impl Transfer {
    /// Nothing fed yet.
    pub fn fresh(&self) -> bool {
        self.x == 0 && self.y == 0 && self.pending_bits == 0
    }

    /// [`Transfer::feed`] for whole-byte pixel sizes with nothing carried
    /// over: the same writes, without assembling each pixel bit by bit.
    fn feed_aligned(&mut self, mem: &mut LocalMemory, data: &[u8], bpp: u32) {
        let per_byte = (8 / bpp).max(1) as usize;
        let bytes = (bpp / 8).max(1) as usize;
        let mut i = 0;
        while i + bytes <= data.len() {
            let raw = match bytes {
                4 => u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]),
                2 => u32::from(u16::from_le_bytes([data[i], data[i + 1]])),
                _ => u32::from(data[i]),
            };
            i += bytes;
            for k in 0..per_byte {
                let v = if per_byte == 2 { (raw >> (4 * k)) & 0xf } else { raw };
                let px = (self.x0 + self.x) % 2048;
                let py = (self.y0 + self.y) % 2048;
                mem.write_pixel(self.dpsm, self.dbp, self.dbw, px, py, v);
                self.x += 1;
                if self.x >= self.w {
                    self.x = 0;
                    self.y += 1;
                    if self.y >= self.h {
                        self.active = false;
                        // A 4-bit transfer ending on the low nibble leaves
                        // the high one carried, as the bitwise path does.
                        if per_byte == 2 && k == 0 {
                            self.pending = u64::from(raw >> 4);
                            self.pending_bits = 4;
                        }
                        return;
                    }
                }
            }
        }
        // Bytes left over that do not make a whole pixel.
        for &byte in &data[i..] {
            self.pending |= (byte as u64) << self.pending_bits;
            self.pending_bits += 8;
        }
    }
}

/// A local→local copy (`TRXDIR = 2`).
#[allow(clippy::too_many_arguments)]
pub fn local_copy(
    mem: &mut LocalMemory,
    spsm: u8,
    sbp: u32,
    sbw: u32,
    sx: u32,
    sy: u32,
    dpsm: u8,
    dbp: u32,
    dbw: u32,
    dx: u32,
    dy: u32,
    w: u32,
    h: u32,
    dir: u32,
) {
    // DIR picks the copy order so overlapping copies behave as on hardware.
    let ys: Vec<u32> = if dir & 2 != 0 {
        (0..h).rev().collect()
    } else {
        (0..h).collect()
    };
    let xs: Vec<u32> = if dir & 1 != 0 {
        (0..w).rev().collect()
    } else {
        (0..w).collect()
    };
    for &y in &ys {
        for &x in &xs {
            let v = mem.read_pixel(spsm, sbp, sbw, (sx + x) % 2048, (sy + y) % 2048);
            mem.write_pixel(dpsm, dbp, dbw, (dx + x) % 2048, (dy + y) % 2048, v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference PSMT8 column table (GS manual), for comparing the
    /// generator.
    const COL8: [[u8; 16]; 16] = [
        [0, 4, 16, 20, 32, 36, 48, 52, 2, 6, 18, 22, 34, 38, 50, 54],
        [
            8, 12, 24, 28, 40, 44, 56, 60, 10, 14, 26, 30, 42, 46, 58, 62,
        ],
        [33, 37, 49, 53, 1, 5, 17, 21, 35, 39, 51, 55, 3, 7, 19, 23],
        [
            41, 45, 57, 61, 9, 13, 25, 29, 43, 47, 59, 63, 11, 15, 27, 31,
        ],
        [
            96, 100, 112, 116, 64, 68, 80, 84, 98, 102, 114, 118, 66, 70, 82, 86,
        ],
        [
            104, 108, 120, 124, 72, 76, 88, 92, 106, 110, 122, 126, 74, 78, 90, 94,
        ],
        [
            65, 69, 81, 85, 97, 101, 113, 117, 67, 71, 83, 87, 99, 103, 115, 119,
        ],
        [
            73, 77, 89, 93, 105, 109, 121, 125, 75, 79, 91, 95, 107, 111, 123, 127,
        ],
        [
            128, 132, 144, 148, 160, 164, 176, 180, 130, 134, 146, 150, 162, 166, 178, 182,
        ],
        [
            136, 140, 152, 156, 168, 172, 184, 188, 138, 142, 154, 158, 170, 174, 186, 190,
        ],
        [
            161, 165, 177, 181, 129, 133, 145, 149, 163, 167, 179, 183, 131, 135, 147, 151,
        ],
        [
            169, 173, 185, 189, 137, 141, 153, 157, 171, 175, 187, 191, 139, 143, 155, 159,
        ],
        [
            224, 228, 240, 244, 192, 196, 208, 212, 226, 230, 242, 246, 194, 198, 210, 214,
        ],
        [
            232, 236, 248, 252, 200, 204, 216, 220, 234, 238, 250, 254, 202, 206, 218, 222,
        ],
        [
            193, 197, 209, 213, 225, 229, 241, 245, 195, 199, 211, 215, 227, 231, 243, 247,
        ],
        [
            201, 205, 217, 221, 233, 237, 249, 253, 203, 207, 219, 223, 235, 239, 251, 255,
        ],
    ];

    #[test]
    fn col8_matches_manual() {
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(
                    col8(x, y),
                    COL8[y as usize][x as usize] as u32,
                    "x={x} y={y}"
                );
            }
        }
    }

    #[test]
    fn col4_spot_checks() {
        // Rows 4..7 (column 1) and 8 (column 2) from the manual.
        let row4 = [
            192, 200, 224, 232, 128, 136, 160, 168, 194, 202, 226, 234, 130, 138, 162, 170,
        ];
        for (x, &v) in row4.iter().enumerate() {
            assert_eq!(col4(x as u32, 4), v);
        }
        let row6 = [
            129, 137, 161, 169, 193, 201, 225, 233, 131, 139, 163, 171, 195, 203, 227, 235,
        ];
        for (x, &v) in row6.iter().enumerate() {
            assert_eq!(col4(x as u32, 6), v);
        }
        assert_eq!(col4(0, 8), 256);
        assert_eq!(col4(31, 15), 255 + 256);
    }

    #[test]
    fn layouts_are_bijective_in_a_page() {
        // Every format must map one page's pixels onto distinct addresses
        // that fill the page exactly.
        let cases: [(u8, u32, u32, u32); 4] = [
            (psm::CT32, 64, 32, 4),
            (psm::CT16, 64, 64, 2),
            (psm::T8, 128, 64, 1),
            (psm::T4, 128, 128, 0),
        ];
        for (p, w, h, _) in cases {
            let mut seen = vec![false; 8192 * 2];
            for y in 0..h {
                for x in 0..w {
                    let a = match p {
                        psm::CT32 => LocalMemory::addr32(0, 1, x, y) / 4,
                        psm::CT16 => LocalMemory::addr16(0, 1, x, y) / 2,
                        psm::T8 => LocalMemory::addr8(0, 2, x, y),
                        _ => LocalMemory::addr4(0, 2, x, y),
                    };
                    assert!(!seen[a], "psm {p:#x} duplicate at {x},{y}");
                    seen[a] = true;
                }
            }
            assert_eq!(seen.iter().filter(|&&s| s).count() as u32, w * h);
        }
    }

    #[test]
    fn transfer_roundtrip_ct16() {
        let mut m = LocalMemory::new();
        let mut t = Transfer::start(0, 1, psm::CT16, 3, 5, 4, 2);
        let data: Vec<u8> = (0..16u8).collect();
        t.feed(&mut m, &data);
        assert!(!t.active);
        assert_eq!(m.read_pixel(psm::CT16, 0, 1, 3, 5), 0x0100);
        assert_eq!(m.read_pixel(psm::CT16, 0, 1, 6, 6), 0x0f0e);
    }
}

#[cfg(test)]
mod transfer_tests {
    use super::*;

    /// Whole-chunk uploads (the byte-aligned path) write what feeding one
    /// byte at a time (the bitwise path) does, end in the same state, and
    /// bump page generations the same way.
    #[test]
    fn aligned_transfer_matches_bitwise() {
        let mut seed = 0x9e37_79b9u32;
        let data: Vec<u8> = (0..6000)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            })
            .collect();
        for p in [psm::CT32, psm::CT16, psm::CT16S, psm::T8, psm::T4, psm::T8H, psm::T4HL, psm::T4HH, psm::Z32, psm::CT24] {
            for (x0, y0, w, h) in [(0, 0, 32, 32), (3, 5, 17, 9), (60, 2, 33, 7)] {
                let feed = |whole: bool| {
                    let mut m = LocalMemory::new();
                    let mut t = Transfer::start(64, 2, p, x0, y0, w, h);
                    if whole {
                        t.feed(&mut m, &data);
                    } else {
                        for b in &data {
                            t.feed(&mut m, std::slice::from_ref(b));
                        }
                    }
                    let gens: Vec<u32> = (0..PAGES).map(|g| m.page_gen(g)).collect();
                    (m.bytes, gens, t)
                };
                let (a, b) = (feed(true), feed(false));
                assert!(a.0 == b.0, "psm {p} {x0},{y0} {w}x{h}: memory");
                assert_eq!(a.1, b.1, "psm {p}: page generations");
                assert_eq!(a.2, b.2, "psm {p}: transfer state");
            }
        }
    }

    /// Every page a transfer writes is among `pages_covered` (uploads that
    /// repeat are skipped by checking those pages only).
    #[test]
    fn transfers_write_only_covered_pages() {
        // Colour and index formats (depth ones with an unaligned base can
        // reach the page before; uploads of those are never skipped).
        for p in [psm::CT32, psm::CT16, psm::CT16S, psm::T8, psm::T4, psm::T8H, psm::T4HL, psm::T4HH, psm::CT24] {
            for (bp, bw, x0, y0, w, h) in [(0, 2, 0, 0, 128, 128), (37, 4, 13, 70, 100, 50), (1000, 1, 5, 5, 64, 300), (8191, 2, 0, 0, 64, 64)] {
                let mut m = LocalMemory::new();
                let before: Vec<u32> = (0..PAGES).map(|g| m.page_gen(g)).collect();
                let mut t = Transfer::start(bp, bw, p, x0, y0, w, h);
                let data = vec![0xa5u8; (w * h * 4) as usize];
                t.feed(&mut m, &data);
                let covered = LocalMemory::pages_covered(p, bp, bw, x0, y0, w, h);
                for g in 0..PAGES {
                    if m.page_gen(g) != before[g] {
                        assert!(covered.contains(&g), "psm {p} bp {bp}: page {g} written, not covered");
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod page_hash_tests {
    use super::*;

    #[test]
    fn page_hash_follows_writes_and_copies() {
        let mut m = LocalMemory::new();
        let h0 = m.page_hash(3);
        assert_eq!(m.page_hash(3), h0, "remembered");
        // A pixel in page 3 (bp 3*32 blocks = page 3).
        m.write_pixel(psm::CT32, 3 * 32, 1, 0, 0, 0x1234_5678);
        let h1 = m.page_hash(3);
        assert_ne!(h1, h0, "write clears it");
        // Same bytes again: no write, same hash.
        m.write_pixel(psm::CT32, 3 * 32, 1, 0, 0, 0x1234_5678);
        assert_eq!(m.page_hash(3), h1);
        // Back to zero: equal to the fresh page's hash (content keyed).
        m.write_pixel(psm::CT32, 3 * 32, 1, 0, 0, 0);
        assert_eq!(m.page_hash(3), h0);
        let mut c = LocalMemory::new();
        m.write_pixel(psm::CT32, 3 * 32, 1, 0, 0, 7);
        c.copy_from(&m);
        assert_eq!(c.page_hash(3), m.page_hash(3));
        assert_eq!(m.clone().page_hash(3), m.page_hash(3));
        // A snapshot-style bulk load.
        c.bytes[3 * 8192] = 9;
        c.touch_all();
        assert_ne!(c.page_hash(3), m.page_hash(3));
    }
}
