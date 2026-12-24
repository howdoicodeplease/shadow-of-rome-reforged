//! Guest memory as the boot runtime holds it: 32 MB of main RAM, the 16 KB
//! scratchpad, and the frame regions translated code keeps its
//! address-taken locals in (outside main RAM, one region per guest thread).

use sor_platform::GuestMem;

pub const RAM_SIZE: usize = 32 * 1024 * 1024;
pub const SPR_BASE: u32 = 0x7000_0000;
pub const SPR_SIZE: usize = 16 * 1024;
/// Frame regions live here: above main RAM's 32 MB, below the hardware.
pub const FRAMES_BASE: u32 = 0x0200_0000;
pub const FRAMES_END: u32 = 0x1000_0000;
/// Bytes of frame region per guest thread.
pub const FRAME_REGION: u32 = 0x0040_0000;
/// 4 KB pages of main RAM.
pub const RAM_PAGES: usize = RAM_SIZE >> 12;
/// 4 KB pages in the frame-region range.
const FRAME_PAGES: usize = ((FRAMES_END - FRAMES_BASE) >> 12) as usize;

/// Frame-region pages, created on first write. A flat page table: the
/// translated code keeps its address-taken locals here, so these are some
/// of the hottest accesses in the game (a hash lookup per byte cost about
/// a third of a gameplay tick).
struct FramePages {
    pages: Vec<Option<Box<[u8; 4096]>>>,
    /// A read met a page of a guest thread's region that is not there
    /// (it read as zeros): on a machine beside the game, which is not
    /// given those pages, that answer cannot be trusted.
    missed: std::sync::atomic::AtomicBool,
    /// The guest thread whose pages it is given: one that is not there is
    /// not there in the game either.
    given: u32,
    /// While a trial runs ([`Ram::undo_begin`]): each page it wrote, as it
    /// was before (`None`: not there), and which those are.
    before: Option<Vec<(u32, Option<Box<[u8; 4096]>>)>>,
    kept: Vec<u64>,
}

impl FramePages {
    fn new() -> Self {
        FramePages { pages: (0..FRAME_PAGES).map(|_| None).collect(), missed: Default::default(), given: 0, before: None, kept: vec![0; (FRAME_PAGES as usize).div_ceil(64)] }
    }
    #[inline]
    fn index(a: u32) -> usize {
        ((a - FRAMES_BASE) >> 12) as usize
    }
    #[inline]
    fn get(&self, a: u32) -> Option<&[u8; 4096]> {
        let p = self.pages[Self::index(a)].as_deref();
        if p.is_none() {
            self.miss(a);
        }
        p
    }
    #[cold]
    #[inline(never)]
    fn miss(&self, a: u32) {
        let tid = (a - FRAMES_BASE) / FRAME_REGION;
        if tid != 0 && tid != self.given {
            self.missed.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
    #[inline]
    fn get_mut(&mut self, a: u32) -> &mut [u8; 4096] {
        let i = Self::index(a);
        if self.before.is_some() {
            self.keep(i);
        }
        self.pages[i].get_or_insert_with(|| Box::new([0; 4096]))
    }

    /// Keeps page `i` as it was before a trial's first write to it.
    #[inline(never)]
    fn keep(&mut self, i: usize) {
        if self.kept[i >> 6] >> (i & 63) & 1 == 0 {
            self.kept[i >> 6] |= 1 << (i & 63);
            if let Some(b) = self.before.as_mut() {
                b.push((i as u32, self.pages[i].clone()));
            }
        }
    }

    /// Puts back the pages a trial wrote.
    fn undo(&mut self) {
        for (i, p) in self.before.take().unwrap_or_default() {
            let i = i as usize;
            self.kept[i >> 6] &= !(1 << (i & 63));
            self.pages[i] = p;
        }
    }
}

/// Where a guest address lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    Ram(u32),
    Spr(u32),
    Frame(u32),
    Hw(u32),
    Unmapped,
}

#[inline]
pub fn classify(addr: u32) -> Region {
    let a = if addr >= 0x8000_0000 && addr < 0xc000_0000 {
        addr & 0x1fff_ffff
    } else {
        addr
    };
    match a {
        0..=0x01ff_ffff => Region::Ram(a),
        0x2000_0000..=0x21ff_ffff | 0x3000_0000..=0x31ff_ffff => Region::Ram(a & 0x01ff_ffff),
        FRAMES_BASE..=0x0fff_ffff => Region::Frame(a),
        0x7000_0000..=0x7000_3fff => Region::Spr(a - SPR_BASE),
        0x1000_0000..=0x1000_ffff | 0x1200_0000..=0x1200_1fff => Region::Hw(a),
        _ => Region::Unmapped,
    }
}

/// Whether `addr..addr + n` lies in the frame regions.
#[inline]
pub fn in_frames(addr: u32, n: u32) -> bool {
    addr >= FRAMES_BASE && addr < FRAMES_END && n <= FRAMES_END - addr
}

/// RAM, scratchpad and frames.
pub struct Ram {
    pub main: Vec<u8>,
    pub spr: Vec<u8>,
    frames: FramePages,
    /// Accesses that hit no memory (address, was_write), first few only.
    pub faults: Vec<(u32, bool)>,
    pub fault_count: u64,
    /// Main-RAM pages written since the last [`Ram::take_dirty`] (one bit
    /// per 4 KB page): fast rewind copies only these. Every write path
    /// into `main` must mark (code outside this file that writes `main`
    /// directly calls [`Ram::mark`]).
    pub dirty: Box<[u64; RAM_PAGES / 64]>,
    /// What each of the two readers of the marks still has to see: pages
    /// the other one took ([`Ram::take_dirty`], [`Ram::take_side_dirty`]).
    owed: Box<[u64; RAM_PAGES / 64]>,
    side_owed: Box<[u64; RAM_PAGES / 64]>,
    /// While a trial runs ([`crate::live`]): what each write replaced.
    undo: Option<Box<Undo>>,
    /// The last trial's log, for its memory.
    undo_spare: Option<Box<Undo>>,
}

/// The bytes main RAM held before each write, in order.
#[derive(Default)]
pub struct Undo {
    /// (offset, length up to 8, what was there).
    small: Vec<(u32, u32, u64)>,
}

impl Default for Ram {
    fn default() -> Self {
        Self::new()
    }
}

impl Ram {
    pub fn new() -> Self {
        Ram {
            main: vec![0; RAM_SIZE],
            spr: vec![0; SPR_SIZE],
            frames: FramePages::new(),
            faults: Vec::new(),
            fault_count: 0,
            dirty: Box::new([u64::MAX; RAM_PAGES / 64]),
            owed: Box::new([0; RAM_PAGES / 64]),
            side_owed: Box::new([0; RAM_PAGES / 64]),
            undo: None,
            undo_spare: None,
        }
    }

    /// Frame-region pages that were ever touched, by page address
    /// (snapshots), in address order.
    pub fn frame_pages(&self) -> Vec<(u32, &[u8; 4096])> {
        // Keyed by page number (address >> 12), as before.
        let base = FRAMES_BASE >> 12;
        self.frames
            .pages
            .iter()
            .enumerate()
            .filter_map(|(i, p)| p.as_deref().map(|p| (base + i as u32, p)))
            .collect()
    }

    /// One guest thread's frame pages, by page number: what a trial that
    /// runs where that thread does can meet of the game's own locals.
    pub fn thread_frames(&self, tid: u32) -> impl Iterator<Item = (u32, &[u8; 4096])> {
        let n = FRAME_REGION >> 12;
        let first = tid * n;
        let pages = &self.frames.pages[first as usize..(first + n) as usize];
        pages.iter().zip((FRAMES_BASE >> 12) + first..).filter_map(|(p, i)| p.as_deref().map(|p| (i, p)))
    }

    /// On a machine beside the game: guest thread `tid`'s frame pages come
    /// with every packet.
    pub fn given_frames(&mut self, tid: u32) {
        self.frames.given = tid;
    }

    /// Replaces every frame-region page (snapshot load).
    pub fn set_frame_pages(&mut self, pages: Vec<(u32, Box<[u8; 4096]>)>) {
        self.frames = FramePages::new();
        let base = FRAMES_BASE >> 12;
        for (n, p) in pages {
            if let Some(slot) = n.checked_sub(base).and_then(|i| self.frames.pages.get_mut(i as usize)) {
                *slot = Some(p);
            }
        }
    }

    /// Marks main-RAM bytes `a..a + n` (physical offsets) as written.
    #[inline]
    pub fn mark(&mut self, a: usize, n: usize) {
        let first = a >> 12;
        let last = (a + n.max(1) - 1).min(RAM_SIZE - 1) >> 12;
        if first == last {
            self.dirty[first >> 6] |= 1 << (first & 63);
            return;
        }
        for p in first..=last {
            self.dirty[p >> 6] |= 1 << (p & 63);
        }
    }

    /// Before main-RAM bytes `a..a + n` are written: marks them, and logs
    /// what they hold while a trial runs.
    #[inline(always)]
    pub fn touch(&mut self, a: usize, n: usize) {
        self.mark(a, n);
        if self.undo.is_some() {
            self.log_undo(a, n);
        }
    }

    #[inline(never)]
    fn log_undo(&mut self, a: usize, n: usize) {
        let Some(u) = self.undo.as_mut() else { return };
        for (i, b) in self.main[a..(a + n).min(RAM_SIZE)].chunks(8).enumerate() {
            let mut v = [0u8; 8];
            v[..b.len()].copy_from_slice(b);
            u.small.push(((a + i * 8) as u32, b.len() as u32, u64::from_le_bytes(v)));
        }
    }

    /// From here every write to main RAM and the frame regions is logged
    /// until [`Ram::undo_all`].
    pub fn undo_begin(&mut self) {
        let mut u = self.undo_spare.take().unwrap_or_default();
        u.small.clear();
        self.undo = Some(u);
        self.frames.before = Some(Vec::new());
    }

    /// Puts back what every write since [`Ram::undo_begin`] replaced,
    /// newest first; how many there were.
    pub fn undo_all(&mut self) -> usize {
        let Some(u) = self.undo.take() else { return 0 };
        self.frames.undo();
        for &(a, n, v) in u.small.iter().rev() {
            let (a, n) = (a as usize, n as usize);
            self.main[a..a + n].copy_from_slice(&v.to_le_bytes()[..n]);
        }
        let writes = u.small.len();
        self.undo_spare = Some(u);
        writes
    }

    /// Marks all of main RAM as written (a whole-RAM load).
    pub fn mark_all(&mut self) {
        self.dirty.fill(u64::MAX);
    }

    /// The written main-RAM pages since the last call, by page number;
    /// clears the marks.
    pub fn take_dirty(&mut self, out: &mut Vec<u32>) {
        take_marks(&mut self.dirty[..], &mut self.owed[..], &mut self.side_owed[..], out);
    }

    /// [`Ram::take_dirty`] for the machines beside the game
    /// ([`crate::live_cost`]): neither call takes marks from the other.
    pub fn take_side_dirty(&mut self, out: &mut Vec<u32>) {
        take_marks(&mut self.dirty[..], &mut self.side_owed[..], &mut self.owed[..], out);
    }

    /// The next [`Ram::take_side_dirty`] gives every page.
    pub fn side_all(&mut self) {
        self.side_owed.fill(u64::MAX);
    }

    /// The guest threads' frame-region pages in use, for a machine beside
    /// the game.
    pub fn copy_frame_pages(&self) -> Vec<(u32, Box<[u8; 4096]>)> {
        let own = (FRAMES_BASE + FRAME_REGION) >> 12;
        self.frame_pages().into_iter().filter(|p| p.0 >= own).map(|(n, d)| (n, Box::new(*d))).collect()
    }

    /// Whether a read met a guest thread's frame page that is not there
    /// since the last call.
    pub fn take_frame_miss(&mut self) -> bool {
        std::mem::take(self.frames.missed.get_mut())
    }

    /// Writes frame-region pages from [`Ram::copy_frame_pages`].
    pub fn put_frame_pages(&mut self, pages: &[(u32, Box<[u8; 4096]>)]) {
        for (n, d) in pages {
            self.frames.get_mut(n << 12).copy_from_slice(&d[..]);
        }
    }

    fn fault(&mut self, addr: u32, write: bool) {
        self.fault_count += 1;
        if self.faults.len() < 64 {
            self.faults.push((addr, write));
        }
    }

    /// Reads a byte from memory (hardware addresses read as 0 here: the
    /// runtime routes them to the platform before they reach this).
    pub fn rd(&mut self, addr: u32) -> u8 {
        match classify(addr) {
            Region::Ram(a) => self.main[a as usize],
            Region::Spr(a) => self.spr[a as usize],
            Region::Frame(a) => self.frames.get(a).map_or(0, |p| p[(a & 0xfff) as usize]),
            Region::Hw(_) | Region::Unmapped => {
                self.fault(addr, false);
                0
            }
        }
    }

    pub fn wr(&mut self, addr: u32, v: u8) {
        match classify(addr) {
            Region::Ram(a) => {
                self.touch(a as usize, 1);
                self.main[a as usize] = v;
            }
            Region::Spr(a) => self.spr[a as usize] = v,
            Region::Frame(a) => self.frames.get_mut(a)[(a & 0xfff) as usize] = v,
            Region::Hw(_) | Region::Unmapped => self.fault(addr, true),
        }
    }

    /// Frame-region read that stays inside one page: the translated code's
    /// address-taken locals (`None`: not a frame address, or it crosses a
    /// page). Same bytes as [`Ram::read_n`].
    #[inline(always)]
    pub fn frame_read<const N: usize>(&self, addr: u32) -> Option<[u8; N]> {
        if addr.wrapping_sub(FRAMES_BASE) >= FRAMES_END - FRAMES_BASE {
            return None;
        }
        let o = (addr & 0xfff) as usize;
        if o + N > 4096 {
            return None;
        }
        let mut b = [0u8; N];
        if let Some(p) = self.frames.get(addr) {
            b.copy_from_slice(&p[o..o + N]);
        }
        Some(b)
    }

    /// Frame-region write inside one page (see [`Ram::frame_read`]); false
    /// when it is not one.
    #[inline(always)]
    pub fn frame_write<const N: usize>(&mut self, addr: u32, b: [u8; N]) -> bool {
        if addr.wrapping_sub(FRAMES_BASE) >= FRAMES_END - FRAMES_BASE {
            return false;
        }
        let o = (addr & 0xfff) as usize;
        if o + N > 4096 {
            return false;
        }
        self.frames.get_mut(addr)[o..o + N].copy_from_slice(&b);
        true
    }

    /// Whether `addr..addr + n` is main RAM by its first address, or lies in
    /// one frame page: where [`Ram::plain_read`] and [`Ram::plain_write`]
    /// work.
    #[inline(always)]
    pub fn is_plain(&self, addr: u32, n: usize) -> bool {
        addr as usize + n <= RAM_SIZE || (in_frames(addr, n as u32) && (addr & 0xfff) as usize + n <= 4096)
    }

    /// The bytes at a plain place (see [`Ram::is_plain`]).
    #[inline(always)]
    pub fn plain_read<const N: usize>(&self, addr: u32) -> Option<[u8; N]> {
        let a = addr as usize;
        match self.main.get(a..a + N) {
            Some(b) => b.try_into().ok(),
            None => self.frame_read(addr),
        }
    }

    /// Stores at a plain place; false (nothing stored) when it is not one.
    #[inline(always)]
    pub fn plain_write<const N: usize>(&mut self, addr: u32, b: &[u8; N]) -> bool {
        let a = addr as usize;
        if a + N <= RAM_SIZE {
            // Logged for a trial before it is written over.
            self.touch(a, N);
            self.main[a..a + N].copy_from_slice(b);
            return true;
        }
        self.frame_write(addr, *b)
    }

    /// Frame-region write of any length (see [`in_frames`]).
    pub fn frame_write_all(&mut self, addr: u32, bytes: &[u8]) {
        let (mut a, mut b) = (addr, bytes);
        while !b.is_empty() {
            let o = (a & 0xfff) as usize;
            let n = b.len().min(4096 - o);
            self.frames.get_mut(a)[o..o + n].copy_from_slice(&b[..n]);
            a += n as u32;
            b = &b[n..];
        }
    }

    /// Frame-region read of any length (see [`in_frames`]).
    pub fn frame_read_all(&self, addr: u32, out: &mut [u8]) {
        let (mut a, mut b) = (addr, out);
        while !b.is_empty() {
            let o = (a & 0xfff) as usize;
            let n = b.len().min(4096 - o);
            let (now, rest) = b.split_at_mut(n);
            match self.frames.get(a) {
                Some(p) => now.copy_from_slice(&p[o..o + n]),
                None => now.fill(0),
            }
            a += n as u32;
            b = rest;
        }
    }

    /// Fast path for aligned accesses inside main RAM.
    #[inline]
    pub fn read_n<const N: usize>(&mut self, addr: u32) -> [u8; N] {
        let mut b = [0u8; N];
        match classify(addr) {
            Region::Ram(a) if a as usize + N <= RAM_SIZE => {
                b.copy_from_slice(&self.main[a as usize..a as usize + N]);
                return b;
            }
            Region::Frame(a) if (a & 0xfff) as usize + N <= 4096 => {
                let o = (a & 0xfff) as usize;
                if let Some(p) = self.frames.get(a) {
                    b.copy_from_slice(&p[o..o + N]);
                }
                return b;
            }
            // Scratchpad: the game builds its packets here (one byte at a
            // time through `rd` cost ~6% of a gameplay tick).
            Region::Spr(a) if a as usize + N <= SPR_SIZE => {
                b.copy_from_slice(&self.spr[a as usize..a as usize + N]);
                return b;
            }
            _ => {}
        }
        for (i, x) in b.iter_mut().enumerate() {
            *x = self.rd(addr.wrapping_add(i as u32));
        }
        b
    }

    #[inline]
    pub fn write_n<const N: usize>(&mut self, addr: u32, b: [u8; N]) {
        match classify(addr) {
            Region::Ram(a) if a as usize + N <= RAM_SIZE => {
                let a = a as usize;
                self.touch(a, N);
                self.main[a..a + N].copy_from_slice(&b);
                return;
            }
            Region::Frame(a) if (a & 0xfff) as usize + N <= 4096 => {
                let o = (a & 0xfff) as usize;
                self.frames.get_mut(a)[o..o + N].copy_from_slice(&b);
                return;
            }
            Region::Spr(a) if a as usize + N <= SPR_SIZE => {
                self.spr[a as usize..a as usize + N].copy_from_slice(&b);
                return;
            }
            _ => {}
        }
        for (i, x) in b.iter().enumerate() {
            self.wr(addr.wrapping_add(i as u32), *x);
        }
    }
}

/// Pages marked in `dirty` or owed to this reader, by number; both are
/// cleared, and what `dirty` held is owed to the other reader.
fn take_marks(dirty: &mut [u64], mine: &mut [u64], other: &mut [u64], out: &mut Vec<u32>) {
    out.clear();
    for (i, ((d, m), o)) in dirty.iter_mut().zip(mine).zip(other).enumerate() {
        let new = std::mem::take(d);
        *o |= new;
        let mut b = std::mem::take(m) | new;
        while b != 0 {
            out.push((i as u32) << 6 | b.trailing_zeros());
            b &= b - 1;
        }
    }
}

impl GuestMem for Ram {
    fn read_u8(&mut self, addr: u32) -> u8 {
        self.rd(addr)
    }
    fn write_u8(&mut self, addr: u32, v: u8) {
        self.wr(addr, v)
    }
    // Packet capture reads every DMA tag through these.
    fn read_u32(&mut self, addr: u32) -> u32 {
        u32::from_le_bytes(self.read_n::<4>(addr))
    }
    fn read_u64(&mut self, addr: u32) -> u64 {
        u64::from_le_bytes(self.read_n::<8>(addr))
    }
    fn read_qw(&mut self, addr: u32) -> [u64; 2] {
        let v = u128::from_le_bytes(self.read_n::<16>(addr));
        [v as u64, (v >> 64) as u64]
    }
    fn append_bytes(&mut self, addr: u32, n: usize, out: &mut Vec<u8>) {
        match classify(addr) {
            Region::Ram(a) if a as usize + n <= RAM_SIZE => out.extend_from_slice(&self.main[a as usize..a as usize + n]),
            Region::Spr(a) if a as usize + n <= SPR_SIZE => out.extend_from_slice(&self.spr[a as usize..a as usize + n]),
            _ => {
                let start = out.len();
                out.resize(start + n, 0);
                self.read_bytes(addr, &mut out[start..]);
            }
        }
    }
    fn read_bytes(&mut self, addr: u32, out: &mut [u8]) {
        match classify(addr) {
            Region::Ram(a) if a as usize + out.len() <= RAM_SIZE => {
                let a = a as usize;
                out.copy_from_slice(&self.main[a..a + out.len()]);
                return;
            }
            // Scratchpad DMA (packets copied out to main RAM).
            Region::Spr(a) if a as usize + out.len() <= SPR_SIZE => {
                let a = a as usize;
                out.copy_from_slice(&self.spr[a..a + out.len()]);
                return;
            }
            _ => {}
        }
        for (i, b) in out.iter_mut().enumerate() {
            *b = self.rd(addr.wrapping_add(i as u32));
        }
    }
    fn write_bytes(&mut self, addr: u32, data: &[u8]) {
        match classify(addr) {
            Region::Ram(a) if a as usize + data.len() <= RAM_SIZE => {
                let a = a as usize;
                self.touch(a, data.len());
                self.main[a..a + data.len()].copy_from_slice(data);
                return;
            }
            Region::Spr(a) if a as usize + data.len() <= SPR_SIZE => {
                let a = a as usize;
                self.spr[a..a + data.len()].copy_from_slice(data);
                return;
            }
            _ => {}
        }
        for (i, b) in data.iter().enumerate() {
            self.wr(addr.wrapping_add(i as u32), *b);
        }
    }
}

/// Loads an ELF's `PT_LOAD` segments into RAM; returns the entry point.
pub fn load_elf(ram: &mut Ram, elf: &[u8]) -> Result<u32, String> {
    let u16_at = |o: usize| u16::from_le_bytes([elf[o], elf[o + 1]]);
    let u32_at = |o: usize| u32::from_le_bytes([elf[o], elf[o + 1], elf[o + 2], elf[o + 3]]);
    if elf.len() < 52 || &elf[..4] != b"\x7fELF" || elf[4] != 1 || elf[5] != 1 {
        return Err("not a 32-bit little-endian ELF".into());
    }
    let entry = u32_at(24);
    let phoff = u32_at(28) as usize;
    let phentsize = u16_at(42) as usize;
    let phnum = u16_at(44) as usize;
    for i in 0..phnum {
        let ph = phoff + i * phentsize;
        if ph + 32 > elf.len() {
            return Err("program header past end of file".into());
        }
        if u32_at(ph) != 1 {
            continue;
        }
        let off = u32_at(ph + 4) as usize;
        let vaddr = u32_at(ph + 8);
        let filesz = u32_at(ph + 16) as usize;
        let memsz = u32_at(ph + 20);
        let data = elf
            .get(off..off + filesz)
            .ok_or("segment past end of file")?;
        ram.write_bytes(vaddr, data);
        // The rest of memsz (bss) is already zero in a fresh machine.
        let _ = memsz;
    }
    Ok(entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The plain paths read and write what the general ones do, and say no
    /// where they cannot.
    #[test]
    fn plain_accesses_match_the_general_ones() {
        let places = [
            (0x1000, true),
            (RAM_SIZE as u32 - 64, true),
            (RAM_SIZE as u32 - 63, false),
            (FRAMES_BASE + 0x0fc0, true),
            (FRAMES_BASE + 0x0fc4, false),
            (FRAMES_BASE + 0x7010, true),
            (0x2000_1000, false),
            (SPR_BASE, false),
            (u32::MAX - 8, false),
        ];
        let data: [u8; 64] = std::array::from_fn(|i| i as u8 + 1);
        for (at, plain) in places {
            let (mut a, mut b) = (Ram::new(), Ram::new());
            a.take_dirty(&mut Vec::new());
            b.take_dirty(&mut Vec::new());
            assert_eq!(a.is_plain(at, 64), plain, "{at:#x}");
            assert_eq!(a.plain_read::<64>(at), plain.then_some([0; 64]), "{at:#x}");
            assert_eq!(a.plain_write(at, &data), plain, "{at:#x}");
            if !plain {
                assert_eq!(a.main, b.main);
                continue;
            }
            b.write_n(at, data);
            assert_eq!(a.main, b.main);
            assert_eq!(a.frame_pages(), b.frame_pages());
            assert_eq!(a.dirty, b.dirty);
            assert_eq!(a.plain_read::<64>(at), Some(b.read_n::<64>(at)));
        }
    }
    /// The quick stores are taken back after a trial like all others.
    #[test]
    fn plain_writes_are_undone() {
        let mut r = Ram::new();
        let at = 0x0030_0ff8;
        assert!(r.plain_write(at, &[1u8; 16]));
        r.undo_begin();
        assert!(r.plain_write(at, &[2u8; 16]));
        assert!(r.plain_write(at - 32, &[3u8; 64]));
        r.undo_all();
        assert_eq!(r.plain_read::<16>(at), Some([1u8; 16]));
        assert_eq!(r.plain_read::<16>(at - 32), Some([0u8; 16]));
    }
}
