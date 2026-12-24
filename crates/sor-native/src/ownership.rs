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

    #[inline]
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

/// The anchor of a claim that releases ranges instead of owning them (see
/// [`Owners::release`]): `Owner { frame, anchor: RELEASE }` releases claims
/// of frames before `frame`.
pub const RELEASE: Anchor = Anchor(u32::MAX);

/// An item in a given frame: packets built in one frame are often kicked
/// in the next (double-buffered packet memory), so ownership outlives the
/// frame that made it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Owner {
    pub frame: u64,
    pub anchor: Anchor,
}

/// Guest RAM ranges owned by items.
#[derive(Debug, Default, Clone)]
pub struct Owners {
    /// Sorted by start, non-overlapping.
    ranges: Vec<(Range<u32>, Owner)>,
}

impl Owners {
    /// Adds an item's ranges. A newer frame's claim replaces older claims
    /// it overlaps (the packet buffer was reused). Two items of the same
    /// frame claiming one range is a bug in the hook table: that claim is
    /// refused and reported.
    pub fn add(&mut self, owner: Owner, ranges: Vec<Range<u32>>) -> Result<(), String> {
        for r in ranges {
            if let Some((o, a)) = self
                .ranges
                .iter()
                .find(|(o, a)| a.frame >= owner.frame && o.start < r.end && r.start < o.end)
            {
                return Err(format!(
                    "item {} of frame {} claims {:#x}..{:#x}, already owned by item {} ({:#x}..{:#x})",
                    owner.anchor.0, owner.frame, r.start, r.end, a.anchor.0, o.start, o.end
                ));
            }
            self.ranges.retain(|(o, _)| !(o.start < r.end && r.start < o.end));
            let i = self.ranges.partition_point(|(o, _)| o.start < r.start);
            self.ranges.insert(i, (r, owner));
        }
        Ok(())
    }

    /// [`Owners::owner`] with the claimed range it is in (callers walking a
    /// chain's tags in order look the next ones up in it first).
    pub fn owner_range(&self, addr: u32) -> Option<(Range<u32>, Owner)> {
        let i = self.ranges.partition_point(|(o, _)| o.start <= addr);
        let (r, a) = self.ranges.get(i.checked_sub(1)?)?;
        r.contains(&addr).then(|| (r.clone(), *a))
    }

    pub fn owner(&self, addr: u32) -> Option<Owner> {
        let i = self.ranges.partition_point(|(o, _)| o.start <= addr);
        let (r, a) = self.ranges.get(i.checked_sub(1)?)?;
        r.contains(&addr).then_some(*a)
    }

    /// Drops claims of frames before `frame` that overlap `ranges`: an
    /// item's persistent packets (a model's or level's part chains, which
    /// the game keeps and kicks again every frame) that no item claims any
    /// more go back to the GS path at once instead of staying owned, and
    /// undrawn, until [`Owners::retire_before`] drops the old claim.
    pub fn release(&mut self, frame: u64, ranges: &[Range<u32>]) {
        self.ranges
            .retain(|(o, a)| a.frame >= frame || !ranges.iter().any(|r| o.start < r.end && r.start < o.end));
    }

    /// Drops claims made before `frame` (their packets have been sent).
    pub fn retire_before(&mut self, frame: u64) {
        self.ranges.retain(|(_, a)| a.frame >= frame);
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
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
    Owned { owner: Owner, data: Range<usize>, first: bool },
}

/// Cuts a packet into kept and owned pieces, in order, merging neighbours.
/// `emitted` remembers anchors already placed this frame, so an item whose
/// packets are spread over several chunks or transfers is placed once, at
/// its first data.
pub fn split(chunks: &[Chunk], owners: &Owners, emitted: &mut std::collections::HashSet<Owner>) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    for c in chunks {
        let piece = match owners.owner(c.tag_addr) {
            None => Piece::Keep(c.data.clone()),
            Some(owner) => Piece::Owned {
                owner,
                data: c.data.clone(),
                first: emitted.insert(owner),
            },
        };
        match (out.last_mut(), &piece) {
            (Some(Piece::Keep(a)), Piece::Keep(b)) if a.end == b.start => a.end = b.end,
            (
                Some(Piece::Owned { owner: a1, data: a, .. }),
                Piece::Owned { owner: a2, data: b, first: false },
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

    fn own(frame: u64, a: u32) -> Owner {
        Owner { frame, anchor: Anchor(a) }
    }

    #[test]
    fn release_drops_only_older_overlapping_claims() {
        let mut o = Owners::default();
        o.add(own(1, 0), vec![0x100..0x200]).unwrap();
        o.add(own(1, 1), vec![0x300..0x400]).unwrap();
        o.add(own(3, 0), vec![0x500..0x600]).unwrap();
        o.release(3, &[0x180..0x190, 0x500..0x600]);
        assert_eq!(o.owner(0x100), None);
        assert_eq!(o.owner(0x300), Some(own(1, 1)));
        assert_eq!(o.owner(0x500), Some(own(3, 0)));
    }

    #[test]
    fn owners_refuse_overlap_within_a_frame_and_supersede_older() {
        let mut o = Owners::default();
        o.add(own(1, 0), vec![0x100..0x200]).unwrap();
        o.add(own(1, 1), vec![0x200..0x300]).unwrap();
        assert!(o.add(own(1, 2), vec![0x1f0..0x210]).is_err());
        assert_eq!(o.owner(0x1ff), Some(own(1, 0)));
        assert_eq!(o.owner(0x200), Some(own(1, 1)));
        assert_eq!(o.owner(0x300), None);
        assert_eq!(o.owner(0x50), None);
        // Frame 2 reuses the first buffer.
        o.add(own(2, 0), vec![0x180..0x1c0]).unwrap();
        assert_eq!(o.owner(0x100), None);
        assert_eq!(o.owner(0x190), Some(own(2, 0)));
        o.retire_before(2);
        assert_eq!(o.owner(0x250), None);
        assert_eq!(o.owner(0x190), Some(own(2, 0)));
    }

    #[test]
    fn split_places_each_item_once_in_order() {
        let mut o = Owners::default();
        o.add(own(5, 7), vec![0x1000..0x1100]).unwrap();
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
                Piece::Owned { owner: own(5, 7), data: 32..96, first: true },
                Piece::Keep(96..128),
                Piece::Owned { owner: own(5, 7), data: 128..160, first: false },
            ]
        );
    }
}
