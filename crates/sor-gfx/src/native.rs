//! Native renderer routing: which parts of the captured DMA stream belong to
//! native items (`sor-native`), and where those items go in the GS command
//! stream.
//!
//! The runtime claims guest RAM ranges for each item it built
//! ([`NativeRouting::claim`]); a transfer captured with tracking on carries
//! the DMA tag of every chunk (`DmaPacket::chunks`). Data whose tag lies in
//! a claimed range is owned: it still goes through the VU1 stage and the GS
//! model, so their state stays as the game left it, but with draws off,
//! and the item's `Command::Native` goes where its first data was.
//!
//! With no claims (the default) every packet takes exactly the path it
//! always did.

use std::collections::HashSet;
use std::ops::Range;

use sor_native::ownership::{split, Chunk, Owner, Owners, Piece};
use sor_platform::hw::DmaPacket;

#[derive(Debug, Default)]
pub struct NativeRouting {
    owners: Owners,
    placed: HashSet<Owner>,
    /// Owners whose data skips VU1 (`sor_native::declared`).
    free: HashSet<Owner>,
    /// Claims the hook table got wrong (two items, one range).
    pub conflicts: u64,
}

/// What to do with part of a packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// Feed bytes `range` of the packet; `draws` off for owned data.
    Feed { range: Range<usize>, draws: bool },
    /// Put item `owner` here.
    Mark(Owner),
}

impl NativeRouting {
    /// Claims ranges for an item (see `sor_native::ownership::Owners::add`).
    pub fn claim(&mut self, owner: Owner, ranges: Vec<Range<u32>>) {
        if owner.anchor == sor_native::ownership::RELEASE {
            self.owners.release(owner.frame, &ranges);
            return;
        }
        if sor_native::declared::enabled() && sor_native::declared::get(owner.frame, owner.anchor.0).is_some() {
            self.free.insert(owner);
        }
        if let Err(e) = self.owners.add(owner, ranges) {
            self.conflicts += 1;
            if self.conflicts <= 8 {
                eprintln!("native: {e}");
            }
        }
    }

    /// Forgets claims older than `frame` (their packets have been sent).
    pub fn retire_before(&mut self, frame: u64) {
        self.owners.retire_before(frame);
        self.placed.retain(|o| o.frame >= frame);
        self.free.retain(|o| o.frame >= frame);
    }

    /// Whether the VIFcode at byte `offset` of a VIF1 transfer belongs to an
    /// item that needs no VU1 run of its data.
    pub fn vif_free(&self, p: &DmaPacket, offset: usize) -> bool {
        if self.free.is_empty() || !self.active(p) {
            return false;
        }
        let i = p.chunks.partition_point(|c| c.start <= offset);
        let Some(c) = i.checked_sub(1).and_then(|i| p.chunks.get(i)) else {
            return false;
        };
        offset < c.end && self.owners.owner(c.tag_addr).is_some_and(|o| self.free.contains(&o))
    }

    fn active(&self, p: &DmaPacket) -> bool {
        !self.owners.is_empty() && !p.chunks.is_empty()
    }

    fn chunks(p: &DmaPacket) -> Vec<Chunk> {
        p.chunks.iter().map(|c| Chunk { tag_addr: c.tag_addr, data: c.start..c.end }).collect()
    }

    /// Routes a GIF (PATH3) transfer: kept and owned byte ranges, in order.
    pub fn route_gif(&mut self, p: &DmaPacket) -> Vec<Route> {
        if !self.active(p) {
            return vec![Route::Feed { range: 0..p.data.len(), draws: true }];
        }
        let mut out = Vec::new();
        for piece in split(&Self::chunks(p), &self.owners, &mut self.placed) {
            match piece {
                Piece::Keep(range) => out.push(Route::Feed { range, draws: true }),
                Piece::Owned { owner, data, first } => {
                    if first {
                        out.push(Route::Mark(owner));
                    }
                    out.push(Route::Feed { range: data, draws: false });
                }
            }
        }
        out
    }

    /// Whether the VIFcode at byte `offset` of a VIF1 transfer is owned
    /// (no mark bookkeeping).
    pub fn vif_owned(&self, p: &DmaPacket, offset: usize) -> bool {
        if !self.active(p) {
            return false;
        }
        let i = p.chunks.partition_point(|c| c.start <= offset);
        let Some(c) = i.checked_sub(1).and_then(|i| p.chunks.get(i)) else {
            return false;
        };
        offset < c.end && self.owners.owner(c.tag_addr).is_some()
    }

    /// The owner of the VIFcode at byte `offset` of a VIF1 transfer, and
    /// whether this is the first time that owner is seen (place its mark).
    /// `None` when the code's data is kept.
    pub fn vif_owner(&mut self, p: &DmaPacket, offset: usize) -> Option<(Owner, bool)> {
        if !self.active(p) {
            return None;
        }
        let i = p.chunks.partition_point(|c| c.start <= offset);
        let c = p.chunks.get(i.checked_sub(1)?)?;
        if offset >= c.end {
            return None;
        }
        let owner = self.owners.owner(c.tag_addr)?;
        Some((owner, self.placed.insert(owner)))
    }
}

#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;
    use sor_native::Anchor;
    use sor_platform::hw::{Channel, DmaChunk, DmaEnd};

    fn packet(chunks: &[(u32, usize, usize)]) -> DmaPacket {
        DmaPacket {
            channel: Channel::Gif,
            data: vec![0; chunks.last().map_or(0, |c| c.2)],
            end: DmaEnd::Done,
            chunks: chunks.iter().map(|&(tag_addr, start, end)| DmaChunk { tag_addr, start, end }).collect(),
        }
    }

    #[test]
    fn without_claims_everything_is_fed_as_before() {
        let mut r = NativeRouting::default();
        let p = packet(&[(0x1000, 0, 32)]);
        assert_eq!(r.route_gif(&p), vec![Route::Feed { range: 0..32, draws: true }]);
        assert_eq!(r.vif_owner(&p, 0), None);
    }

    #[test]
    fn owned_gif_data_is_marked_once_and_fed_without_draws() {
        let mut r = NativeRouting::default();
        let o = Owner { frame: 3, anchor: Anchor(0) };
        r.claim(o, vec![0x2000..0x2100]);
        let p = packet(&[(0x1000, 0, 32), (0x2000, 32, 64), (0x1100, 64, 96)]);
        assert_eq!(
            r.route_gif(&p),
            vec![
                Route::Feed { range: 0..32, draws: true },
                Route::Mark(o),
                Route::Feed { range: 32..64, draws: false },
                Route::Feed { range: 64..96, draws: true },
            ]
        );
        assert_eq!(r.vif_owner(&p, 40), Some((o, false)));
        assert_eq!(r.vif_owner(&p, 70), None);
    }
}
