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

    /// Forgets every claim (a snapshot load).
    pub fn forget(&mut self) {
        *self = NativeRouting { conflicts: self.conflicts, ..Default::default() };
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

    /// Whether native items are routed in this transfer.
    pub fn active(&self, p: &DmaPacket) -> bool {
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
                    // An item that carries its own state: its data is
                    // nothing for the GS (resolved at the mark).
                    if self.free.contains(&owner) && sor_native::declared::at_mark_textures(owner.frame, owner.anchor.0).is_some() {
                        continue;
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

    /// Items whose tags the capture left out whole (empty chunks, see
    /// `sor_platform::hw::skip_owned`), with where each was: the byte
    /// offset the next captured data starts at. A run of one item's tags
    /// gives one entry.
    pub fn skipped(&self, p: &DmaPacket) -> Vec<(usize, Owner)> {
        let mut out: Vec<(usize, Owner)> = Vec::new();
        if !self.active(p) {
            return out;
        }
        // A chain's tags follow each other through memory: most are in
        // the range the one before was in. (Ranges never overlap.)
        let mut last: Option<(std::ops::Range<u32>, Owner)> = None;
        for c in p.chunks.iter().filter(|c| c.start == c.end) {
            let o = match &last {
                Some((r, o)) if r.contains(&c.tag_addr) => Some(*o),
                _ => {
                    last = self.owners.owner_range(c.tag_addr);
                    last.as_ref().map(|l| l.1)
                }
            };
            if let Some(o) = o {
                if out.last().map(|l| l.1) != Some(o) {
                    out.push((c.start, o));
                }
            }
        }
        out
    }

    /// Whether this is the first time `owner` is placed (its mark goes
    /// here).
    pub fn place(&mut self, owner: Owner) -> bool {
        self.placed.insert(owner)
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
    fn items_left_out_whole_are_found_once_per_run() {
        let mut r = NativeRouting::default();
        let o = Owner { frame: 3, anchor: Anchor(0) };
        let q = Owner { frame: 3, anchor: Anchor(1) };
        r.claim(o, vec![0x2000..0x2100]);
        r.claim(q, vec![0x3000..0x3100]);
        // Two empty chunks of o, kept data, an empty chunk of q, kept data.
        let p = packet(&[(0x2000, 0, 0), (0x2010, 0, 0), (0x1000, 0, 32), (0x3000, 32, 32), (0x1100, 32, 64)]);
        assert_eq!(r.skipped(&p), vec![(0, o), (32, q)]);
        // Offsets still find the kept chunk that starts where an empty one is.
        assert_eq!(r.vif_owner(&p, 32), None);
        assert!(r.place(o));
        assert!(!r.place(o));
    }

    #[test]
    fn a_loaded_snapshot_owns_nothing_of_the_run_before() {
        let mut r = NativeRouting::default();
        let o = Owner { frame: 3, anchor: Anchor(0) };
        r.claim(o, vec![0x2000..0x2100]);
        assert!(r.place(o));
        // The loaded memory's packet, at the old item's address.
        let p = packet(&[(0x2000, 0, 32)]);
        assert!(r.vif_owned(&p, 0));
        r.forget();
        assert!(!r.active(&p));
        assert!(!r.vif_owned(&p, 0));
        assert_eq!(r.route_gif(&p), vec![Route::Feed { range: 0..32, draws: true }]);
        assert!(r.place(o));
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

/// When VU1 may stay off (`sor_native::declared::vu1_off`): only after a
/// frame that ran it with native items routed and found that the data no
/// item owns drew nothing through VU1 (the first frame after a load still
/// draws most of the scene the PS2 way). One frame in [`Vu1Gate::CHECK`]
/// runs it again to check; a frame with VU1 output from kept data turns
/// it back on until a frame without. A transfer with more kept program
/// calls than that checked frame made runs at once, and the gate opens.
#[derive(Debug, Default)]
pub struct Vu1Gate {
    ok: bool,
    kept: u64,
    /// Kept program calls this frame, and in the last clean frame that ran.
    calls: u64,
    clean_calls: u64,
    active: bool,
    frames: u64,
}

impl Vu1Gate {
    pub const CHECK: u64 = 60;

    /// Whether VU1 is off for this frame's transfers with native items.
    pub fn off(&self) -> bool {
        sor_native::declared::vu1_off() && self.ok && self.frames % Self::CHECK != 0
    }

    /// How many more kept program calls this frame may skip.
    pub fn calls_left(&self) -> u64 {
        self.clean_calls.saturating_sub(self.calls)
    }

    /// A transfer of this frame: whether native items were routed in it,
    /// how many bytes of VU1 output its kept data made and how many
    /// program calls that data has.
    pub fn note(&mut self, active: bool, kept_vu1_bytes: usize, kept_calls: u64) {
        self.active |= active;
        self.calls += kept_calls;
        self.kept += kept_vu1_bytes as u64;
    }

    /// End of a frame.
    pub fn vsync(&mut self) {
        let ran = !self.off();
        if !self.active {
            self.ok = false;
        } else if ran {
            self.ok = self.kept == 0;
            self.clean_calls = self.calls;
        } else if self.calls > self.clean_calls {
            self.ok = false;
        }
        self.calls = 0;
        self.kept = 0;
        self.active = false;
        self.frames += 1;
    }
}

#[cfg(test)]
mod gate_tests {
    use super::Vu1Gate;

    #[test]
    fn off_only_after_a_clean_frame() {
        if !sor_native::declared::vu1_off() {
            return;
        }
        let mut g = Vu1Gate::default();
        g.vsync(); // frame 0 (a check frame): nothing routed
        assert!(!g.off());
        g.note(true, 100, 5); // routed, but kept data drew through VU1
        g.vsync();
        assert!(!g.off());
        g.note(true, 0, 2);
        g.vsync();
        assert!(g.off());
        assert_eq!(g.calls_left(), 2);
        g.note(true, 0, 2);
        assert_eq!(g.calls_left(), 0);
        g.vsync();
        assert!(g.off());
        g.note(true, 0, 3); // more kept calls than the clean frame: back on
        g.vsync();
        assert!(!g.off());
        g.note(true, 0, 3);
        g.vsync();
        assert!(g.off());
        g.note(false, 0, 0); // a frame with nothing routed: back on
        g.vsync();
        assert!(!g.off());
    }
}

/// Uploads kept off GS memory (texture store only, memory written when
/// something reads it): with native items resolved at their marks and the
/// PC texture store on. `SOR_GS_MEM_LAZY=0` writes every upload as before.
pub fn lazy_mem() -> bool {
    static E: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *E.get_or_init(|| std::env::var("SOR_GS_MEM_LAZY").map_or(true, |v| v != "0")) && sor_native::declared::at_mark() && sor_gs::store::enabled()
}
