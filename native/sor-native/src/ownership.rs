//! Which DMA data belongs to a native item.
//!
//! In [`Mode::Shadow`](crate::Mode::Shadow) and
//! [`Mode::Native`](crate::Mode::Native) the original packet code still runs,
//! so the frame's DMA chains still carry that system's packets. They have to
//! be found again on the way to the GS, so the native item can take their
//! place at exactly their position in the frame (draw order is what makes
//! mixed frames, part native and part GS, come out right).
//!
//! The link is the DMA tag. While a hooked function runs, the runtime keeps
//! the guest RAM ranges it writes ([`WriteRanges`]); a DMA chunk belongs to
//! the item if the tag that delivered it lies in one of those ranges. Data
//! the tag only points at (`ref` tags into model or texture files loaded long
//! before) is owned through its tag too, which is why the tag address and
//! not the data address decides.
//!
//! The DMA walker in `sor-platform::hw::run_chain` knows each tag address;
//! the integration adds them to `DmaPacket` as [`Chunk`]s. [`split`] then
//! cuts a packet into pieces the front end keeps and pieces an item owns.
//! Owned pieces are still fed to the VU1 stage and the GS model with output
//! switched off, so register and VU memory state stay as the original left
//! them for the packets that follow.

use std::ops::Range;

use crate::frame::Anchor;

/// Guest RAM written during one hooked call, as coalesced ranges.
#[derive(Debug, Default, Clone)]
pub struct WriteRanges {
    ranges: Vec<Range<u32>>,
}

impl WriteRanges {
    /// Gap below which two written ranges count as one (a packet builder
    /// skips padding words).
    const SLACK: u32 = 16;

    pub fn record(&mut self, addr: u32, len: u32) {
        let r = addr..addr.saturating_add(len);
        if let Some(last) = self.ranges.last_mut() {
            if r.start <= last.end.saturating_add(Self::SLACK) && r.end.saturating_add(Self::SLACK) >= last.start {
                last.start = last.start.min(r.start);
                last.end = last.end.max(r.end);
                return;
            }
        }
        self.ranges.push(r);
    }

    /// Sorted, non-overlapping ranges.
    pub fn finish(mut self) -> Vec<Range<u32>> {
        self.ranges.sort_by_key(|r| r.start);
        let mut out: Vec<Range<u32>> = Vec::with_capacity(self.ranges.len());
        for r in self.ranges {
            match out.last_mut() {
                Some(last) if r.start <= last.end.saturating_add(Self::SLACK) => {
                    last.end = last.end.max(r.end)
                }
                _ => out.push(r),
            }
        }
        out
    }
}

/// Guest RAM ranges owned by items, for one frame.
#[derive(Debug, Default, Clone)]
pub struct Owners {
    /// Sorted by start, non-overlapping.
    ranges: Vec<(Range<u32>, Anchor)>,
}

impl Owners {
    /// Adds an item's ranges. A range that overlaps one already owned is a
    /// bug in the hook table (two items claiming one packet); the later
    /// claim is refused and reported.
    pub fn add(&mut self, anchor: Anchor, ranges: Vec<Range<u32>>) -> Result<(), String> {
        for r in ranges {
            let i = self.ranges.partition_point(|(o, _)| o.start < r.start);
            let clash = |j: usize| -> Option<Anchor> {
                self.ranges
                    .get(j)
                    .filter(|(o, _)| o.start < r.end && r.start < o.end)
                    .map(|(_, a)| *a)
            };
            if let Some(a) = (i > 0).then(|| clash(i - 1)).flatten().or_else(|| clash(i)) {
                return Err(format!(
                    "item {} claims {:#x}..{:#x}, already owned by item {}",
                    anchor.0, r.start, r.end, a.0
                ));
            }
            self.ranges.insert(i, (r, anchor));
        }
        Ok(())
    }

    pub fn owner(&self, addr: u32) -> Option<Anchor> {
        let i = self.ranges.partition_point(|(o, _)| o.start <= addr);
        let (r, a) = self.ranges.get(i.checked_sub(1)?)?;
        r.contains(&addr).then_some(*a)
    }

    pub fn clear(&mut self) {
        self.ranges.clear();
    }
}

/// Part of a DMA packet's payload and the tag that delivered it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// Guest address of the DMA tag (`TADR` when the walker read it).
    pub tag_addr: u32,
    /// Byte range in `DmaPacket::data`.
    pub data: Range<usize>,
}

/// A run of packet bytes, kept or owned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Goes to the VU1 stage / GS model as today.
    Keep(Range<usize>),
    /// Belongs to an item. Feed with output off; `first` marks where the
    /// item's `Command::Native` goes.
    Owned { anchor: Anchor, data: Range<usize>, first: bool },
}

/// Cuts a packet into kept and owned pieces, in order, merging neighbours.
/// `emitted` remembers anchors already placed this frame, so an item whose
/// packets are spread over several chunks or transfers is placed once, at
/// its first data.
pub fn split(chunks: &[Chunk], owners: &Owners, emitted: &mut std::collections::HashSet<Anchor>) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    for c in chunks {
        let piece = match owners.owner(c.tag_addr) {
            None => Piece::Keep(c.data.clone()),
            Some(anchor) => Piece::Owned {
                anchor,
                data: c.data.clone(),
                first: emitted.insert(anchor),
            },
        };
        match (out.last_mut(), &piece) {
            (Some(Piece::Keep(a)), Piece::Keep(b)) if a.end == b.start => a.end = b.end,
            (
                Some(Piece::Owned { anchor: a1, data: a, .. }),
                Piece::Owned { anchor: a2, data: b, first: false },
            ) if a1 == a2 && a.end == b.start => a.end = b.end,
            _ => out.push(piece),
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn write_ranges_coalesce() {
        let mut w = WriteRanges::default();
        w.record(0x1000, 16);
        w.record(0x1010, 16);
        w.record(0x1028, 8); // within slack
        w.record(0x2000, 4);
        w.record(0x0ff0, 16); // before, adjacent
        assert_eq!(w.finish(), vec![0x0ff0..0x1030, 0x2000..0x2004]);
    }

    #[test]
    fn owners_refuse_overlap() {
        let mut o = Owners::default();
        o.add(Anchor(0), vec![0x100..0x200]).unwrap();
        o.add(Anchor(1), vec![0x200..0x300]).unwrap();
        assert!(o.add(Anchor(2), vec![0x1f0..0x210]).is_err());
        assert_eq!(o.owner(0x1ff), Some(Anchor(0)));
        assert_eq!(o.owner(0x200), Some(Anchor(1)));
        assert_eq!(o.owner(0x300), None);
        assert_eq!(o.owner(0x50), None);
    }

    #[test]
    fn split_places_each_item_once_in_order() {
        let mut o = Owners::default();
        o.add(Anchor(7), vec![0x1000..0x1100]).unwrap();
        let chunks = [
            Chunk { tag_addr: 0x500, data: 0..32 },
            Chunk { tag_addr: 0x1000, data: 32..64 },
            Chunk { tag_addr: 0x1010, data: 64..96 },
            Chunk { tag_addr: 0x600, data: 96..128 },
            Chunk { tag_addr: 0x1020, data: 128..160 },
        ];
        let mut seen = HashSet::new();
        let p = split(&chunks, &o, &mut seen);
        assert_eq!(
            p,
            vec![
                Piece::Keep(0..32),
                Piece::Owned { anchor: Anchor(7), data: 32..96, first: true },
                Piece::Keep(96..128),
                Piece::Owned { anchor: Anchor(7), data: 128..160, first: false },
            ]
        );
    }
}
