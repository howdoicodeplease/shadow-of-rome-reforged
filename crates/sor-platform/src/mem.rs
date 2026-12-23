//! The guest memory the platform reads arguments from and writes results to.
//!
//! The platform never holds host pointers into the game. It is handed a
//! [`GuestMem`] for the duration of one call and works on 32-bit guest
//! addresses, little-endian, exactly as the Sony libraries did. The runtime
//! adapts the sim's own `Guest` to this trait; tests use [`PagedMem`].

/// Byte-addressed guest memory as the platform sees it.
pub trait GuestMem {
    fn read_u8(&mut self, addr: u32) -> u8;
    fn write_u8(&mut self, addr: u32, v: u8);

    fn read_u16(&mut self, addr: u32) -> u16 {
        u16::from_le_bytes([self.read_u8(addr), self.read_u8(addr.wrapping_add(1))])
    }
    fn read_u32(&mut self, addr: u32) -> u32 {
        let mut b = [0; 4];
        self.read_bytes(addr, &mut b);
        u32::from_le_bytes(b)
    }
    fn read_u64(&mut self, addr: u32) -> u64 {
        let mut b = [0; 8];
        self.read_bytes(addr, &mut b);
        u64::from_le_bytes(b)
    }
    /// Two words in a row (a DMA tag).
    fn read_qw(&mut self, addr: u32) -> [u64; 2] {
        [self.read_u64(addr), self.read_u64(addr.wrapping_add(8))]
    }
    fn write_u16(&mut self, addr: u32, v: u16) {
        self.write_bytes(addr, &v.to_le_bytes());
    }
    fn write_u32(&mut self, addr: u32, v: u32) {
        self.write_bytes(addr, &v.to_le_bytes());
    }
    fn write_u64(&mut self, addr: u32, v: u64) {
        self.write_bytes(addr, &v.to_le_bytes());
    }
    fn read_bytes(&mut self, addr: u32, out: &mut [u8]) {
        for (i, b) in out.iter_mut().enumerate() {
            *b = self.read_u8(addr.wrapping_add(i as u32));
        }
    }
    /// Adds the `n` bytes at `addr` to `out`.
    fn append_bytes(&mut self, addr: u32, n: usize, out: &mut Vec<u8>) {
        let start = out.len();
        out.resize(start + n, 0);
        self.read_bytes(addr, &mut out[start..]);
    }
    fn write_bytes(&mut self, addr: u32, data: &[u8]) {
        for (i, b) in data.iter().enumerate() {
            self.write_u8(addr.wrapping_add(i as u32), *b);
        }
    }
}

/// Longest C string the platform will read before giving up (paths, format
/// strings). The game's longest literal is well under this.
pub const MAX_CSTR: usize = 4096;

/// Reads a NUL-terminated byte string (without the NUL).
pub fn read_cstr(m: &mut dyn GuestMem, addr: u32) -> Vec<u8> {
    let mut out = Vec::new();
    for i in 0..MAX_CSTR as u32 {
        let b = m.read_u8(addr.wrapping_add(i));
        if b == 0 {
            break;
        }
        out.push(b);
    }
    out
}

/// Writes `s` and a terminating NUL.
pub fn write_cstr(m: &mut dyn GuestMem, addr: u32, s: &[u8]) {
    m.write_bytes(addr, s);
    m.write_u8(addr.wrapping_add(s.len() as u32), 0);
}

/// Kernel segment (`kseg0`/`kseg1`) and uncached mirrors of main RAM map to
/// the same physical byte. Returns the physical address for RAM, otherwise
/// the address unchanged.
pub fn physical(addr: u32) -> u32 {
    match addr {
        0x8000_0000..=0x81ff_ffff | 0xa000_0000..=0xa1ff_ffff => addr & 0x01ff_ffff,
        0x2000_0000..=0x21ff_ffff | 0x3000_0000..=0x31ff_ffff => addr & 0x01ff_ffff,
        _ => addr,
    }
}

/// A sparse 4 GB memory for tests and tools: 4 KB pages created on write,
/// zero where never written.
#[derive(Default, Clone)]
pub struct PagedMem {
    pages: std::collections::BTreeMap<u32, Box<[u8; 4096]>>,
}

impl PagedMem {
    pub fn new() -> Self {
        Self::default()
    }

    /// The pages ever written, by page number (address >> 12).
    pub fn pages(&self) -> impl Iterator<Item = (u32, &[u8; 4096])> {
        self.pages.iter().map(|(&n, p)| (n, &**p))
    }

    /// Puts a whole page (`data` is 4096 bytes), as writing every byte of
    /// it would (snapshot loads).
    pub fn set_page(&mut self, n: u32, data: &[u8]) {
        let p = self.pages.entry(n).or_insert_with(|| Box::new([0; 4096]));
        p.copy_from_slice(&data[..4096]);
    }
}

impl GuestMem for PagedMem {
    fn read_u8(&mut self, addr: u32) -> u8 {
        self.pages
            .get(&(addr >> 12))
            .map_or(0, |p| p[(addr & 0xfff) as usize])
    }
    fn write_u8(&mut self, addr: u32, v: u8) {
        self.pages
            .entry(addr >> 12)
            .or_insert_with(|| Box::new([0; 4096]))[(addr & 0xfff) as usize] = v;
    }
    // A page at a time: a page lookup per byte made copying an area's sound
    // banks a third of its slowest load tick.
    fn read_bytes(&mut self, mut addr: u32, mut out: &mut [u8]) {
        while !out.is_empty() {
            let at = (addr & 0xfff) as usize;
            let n = out.len().min(4096 - at);
            let (now, rest) = out.split_at_mut(n);
            match self.pages.get(&(addr >> 12)) {
                Some(p) => now.copy_from_slice(&p[at..at + n]),
                None => now.fill(0),
            }
            addr = addr.wrapping_add(n as u32);
            out = rest;
        }
    }
    fn write_bytes(&mut self, mut addr: u32, mut data: &[u8]) {
        while !data.is_empty() {
            let at = (addr & 0xfff) as usize;
            let (now, rest) = data.split_at(data.len().min(4096 - at));
            self.pages.entry(addr >> 12).or_insert_with(|| Box::new([0; 4096]))[at..at + now.len()].copy_from_slice(now);
            addr = addr.wrapping_add(now.len() as u32);
            data = rest;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn little_endian_round_trip() {
        let mut m = PagedMem::new();
        m.write_u32(0x1ffe, 0x1234_5678);
        assert_eq!(m.read_u8(0x1ffe), 0x78);
        assert_eq!(m.read_u16(0x2000), 0x1234);
        m.write_u64(0x10, 0x0102_0304_0506_0708);
        assert_eq!(m.read_u32(0x14), 0x0102_0304);
    }

    #[test]
    fn runs_of_bytes_cross_pages() {
        let mut m = PagedMem::new();
        let data: Vec<u8> = (0..9000).map(|i| (i % 251) as u8).collect();
        for start in [0x1ffe, 0x3000, 0xffff_f800] {
            m.write_bytes(start, &data);
            assert!((0..9000).all(|i| m.read_u8(start.wrapping_add(i)) == data[i as usize]));
            let mut back = vec![1; 9000];
            m.read_bytes(start, &mut back);
            assert_eq!(back, data);
        }
        // Reading makes no pages, and gives zeros.
        let n = m.pages().count();
        let mut none = [1; 6000];
        m.read_bytes(0x10_0000, &mut none);
        assert_eq!((none, m.pages().count()), ([0; 6000], n));
        m.write_bytes(0x20_0000, &[]);
        assert_eq!(m.pages().count(), n);
    }

    #[test]
    fn cstr() {
        let mut m = PagedMem::new();
        write_cstr(&mut m, 0x100, b"cdrom0:\\X.BIN;1");
        assert_eq!(read_cstr(&mut m, 0x100), b"cdrom0:\\X.BIN;1");
        assert_eq!(m.read_u8(0x10f), 0);
    }

    #[test]
    fn mirrors() {
        assert_eq!(physical(0x8012_3450), 0x12_3450);
        assert_eq!(physical(0x2012_3450), 0x12_3450);
        assert_eq!(physical(0x1000_a000), 0x1000_a000);
    }
}
