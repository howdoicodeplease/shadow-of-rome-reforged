//! Who wrote guest memory: for each 16-byte line of main RAM and of the
//! scratchpad, the guest call path (the innermost [`DEPTH`] functions) that
//! last wrote it. Lets a tool name the routine behind any DMA packet the
//! front end still sends through VU1/GS (`tools/ps2-census`).
//!
//! Off unless a tool sets [`crate::Machine::writers`] (or `SOR_WRITERS=1`
//! when the machine is made). It only watches writes; nothing the game sees
//! changes.

use std::collections::HashMap;

use crate::mem::{RAM_SIZE, SPR_SIZE};

/// Functions kept per call path, innermost first.
pub const DEPTH: usize = 4;

/// A call path, innermost function first (`0` past the outermost).
pub type Path = [u32; DEPTH];

/// Site `0`: no recorded write (loaded from disc, or before the map was on).
pub const UNKNOWN: u32 = 0;

pub struct Writers {
    ram: Vec<u32>,
    spr: Vec<u32>,
    sites: Vec<Path>,
    index: HashMap<Path, u32>,
    last: (Path, u32),
    /// The last site that wrote the scratchpad: packets built there and
    /// copied to RAM by DMA are put down to it.
    pub last_spr: u32,
    /// Lines written by DMA from the scratchpad (see [`Writers::dma`]).
    via_dma: Vec<u64>,
}

impl Default for Writers {
    fn default() -> Self {
        Self::new()
    }
}

impl Writers {
    pub fn new() -> Writers {
        Writers {
            ram: vec![UNKNOWN; RAM_SIZE / 16],
            spr: vec![UNKNOWN; SPR_SIZE / 16],
            sites: vec![[0; DEPTH]],
            index: HashMap::new(),
            last: ([u32::MAX; DEPTH], 0),
            last_spr: UNKNOWN,
            via_dma: vec![0; RAM_SIZE / 16 / 64],
        }
    }

    /// From `SOR_WRITERS` (any value but `0`).
    pub fn from_env() -> Option<Box<Writers>> {
        std::env::var("SOR_WRITERS").ok().filter(|v| v != "0").map(|_| Box::new(Writers::new()))
    }

    /// The id of a call path (made on first use).
    pub fn site_of(&mut self, path: Path) -> u32 {
        if self.last.0 == path {
            return self.last.1;
        }
        let next = self.sites.len() as u32;
        let id = *self.index.entry(path).or_insert(next);
        if id == next {
            self.sites.push(path);
        }
        self.last = (path, id);
        id
    }

    /// The call path of a site id.
    pub fn path(&self, site: u32) -> Path {
        self.sites.get(site as usize).copied().unwrap_or([0; DEPTH])
    }

    /// The site of every 16-byte line of main RAM (debug dumps).
    pub fn ram_sites(&self) -> &[u32] {
        &self.ram
    }

    /// How many sites exist (ids are `0..count`).
    pub fn count(&self) -> usize {
        self.sites.len()
    }

    /// Records a write of `len` bytes at guest address `addr` by `site`.
    pub fn note(&mut self, addr: u32, len: u32, site: u32) {
        if let Some((table, i)) = self.slot(addr) {
            let end = (i + (len.max(1) as usize - 1 + (addr as usize & 15)) / 16 + 1).min(table_len(table, self));
            match table {
                Table::Ram => {
                    self.ram[i..end].fill(site);
                    for l in i..end {
                        self.via_dma[l / 64] &= !(1u64 << (l % 64));
                    }
                }
                Table::Spr => {
                    self.spr[i..end].fill(site);
                    self.last_spr = site;
                }
            }
        }
    }

    /// Records a DMA copy into RAM (scratchpad to RAM): put down to the
    /// last site that wrote the scratchpad, or `fallback` if none did.
    pub fn dma(&mut self, addr: u32, len: u32, fallback: u32) {
        let site = if self.last_spr != UNKNOWN { self.last_spr } else { fallback };
        self.note(addr, len, site);
        if let Some((Table::Ram, i)) = self.slot(addr) {
            let end = (i + (len as usize).div_ceil(16)).min(self.ram.len());
            for l in i..end {
                self.via_dma[l / 64] |= 1u64 << (l % 64);
            }
        }
    }

    /// The site that last wrote the line holding `addr` (a RAM address,
    /// any mirror, or a scratchpad address: `0x7000_0000..` or a DMA
    /// address with bit 31 set).
    pub fn at(&self, addr: u32) -> u32 {
        match self.slot(addr) {
            Some((Table::Ram, i)) => self.ram[i],
            Some((Table::Spr, i)) => self.spr[i],
            None => UNKNOWN,
        }
    }

    /// Whether the line holding `addr` was last written by a DMA copy.
    pub fn by_dma(&self, addr: u32) -> bool {
        match self.slot(addr) {
            Some((Table::Ram, i)) => self.via_dma[i / 64] >> (i % 64) & 1 != 0,
            _ => false,
        }
    }

    fn slot(&self, addr: u32) -> Option<(Table, usize)> {
        // DMA addresses: bit 31 = scratchpad.
        if addr & 0x8000_0000 != 0 && addr < 0x8000_4000 {
            return Some((Table::Spr, (addr as usize & (SPR_SIZE - 1)) / 16));
        }
        if (0x7000_0000..0x7000_4000).contains(&addr) {
            return Some((Table::Spr, (addr as usize - 0x7000_0000) / 16));
        }
        let a = match addr {
            0..=0x01ff_ffff => addr,
            0x2000_0000..=0x21ff_ffff | 0x3000_0000..=0x31ff_ffff => addr & 0x01ff_ffff,
            0x8000_0000..=0xbfff_ffff => addr & 0x01ff_ffff,
            _ => return None,
        } as usize;
        (a < RAM_SIZE).then_some((Table::Ram, a / 16))
    }
}

#[derive(Clone, Copy)]
enum Table {
    Ram,
    Spr,
}

fn table_len(t: Table, w: &Writers) -> usize {
    match t {
        Table::Ram => w.ram.len(),
        Table::Spr => w.spr.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_name_their_site_by_line() {
        let mut w = Writers::new();
        let a = w.site_of([0x100, 0x200, 0, 0]);
        let b = w.site_of([0x300, 0x200, 0, 0]);
        assert_ne!(a, b);
        assert_eq!(w.site_of([0x100, 0x200, 0, 0]), a);
        w.note(0x1008, 16, a); // spans two lines
        assert_eq!(w.at(0x1000), a);
        assert_eq!(w.at(0x1010), a);
        assert_eq!(w.at(0x1020), UNKNOWN);
        assert_eq!(w.at(0x2000_1000), a); // uncached mirror
        w.note(0x7000_0040, 4, b);
        assert_eq!(w.at(0x8000_0040), b); // DMA scratchpad address
        w.dma(0x5000, 64, a);
        assert_eq!(w.at(0x5030), b);
        assert!(w.by_dma(0x5030));
        w.note(0x5030, 4, a);
        assert!(!w.by_dma(0x5030));
        assert_eq!(w.path(a), [0x100, 0x200, 0, 0]);
    }
}

impl crate::Ctx {
    /// The guest call path running on this host thread now.
    fn writer_path() -> Path {
        crate::STACK.with(|s| {
            let s = s.borrow();
            let mut p = [0u32; DEPTH];
            for (slot, f) in p.iter_mut().zip(s.iter().rev()) {
                *slot = f.0;
            }
            p
        })
    }

    /// A guest write of `len` bytes at `addr` (writer map on).
    pub(crate) fn note_write(&mut self, addr: u32, len: u32) {
        let path = Self::writer_path();
        if let Some(w) = self.m().writers.as_mut() {
            let site = w.site_of(path);
            w.note(addr, len, site);
        }
    }

    /// DMA writes made by the hardware register write just done (the
    /// waiting list held `before` entries before it).
    pub(crate) fn note_dma(&mut self, before: usize) {
        let path = Self::writer_path();
        let m = self.m();
        let new: Vec<(u32, u32)> = m.plat.hw.dma_writes_from(before).to_vec();
        if new.is_empty() {
            return;
        }
        if let Some(w) = m.writers.as_mut() {
            let site = w.site_of(path);
            for (a, n) in new {
                w.dma(a, n, site);
            }
        }
        // Nobody else takes them without a native capture: keep the list
        // from growing.
        if m.native.is_none() {
            m.plat.hw.take_dma_writes();
        }
    }
}
