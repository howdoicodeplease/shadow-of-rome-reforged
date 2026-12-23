//! load-warm-v1: what the main loop and the render thread share while the
//! first-use work after a load (an area change, a snapshot, a new game) is
//! done under a held picture instead of as stutters in the first second
//! of play.
//!
//! The render thread notes the area it draws (`note_area`, told apart by
//! `LevelSeen`: an area load changes the level's meshes) and
//! what first-use work is still waiting (`set_pending`). The main loop
//! (`reforged` `load_warm`) holds the game and has the newest frame drawn
//! again out of sight until nothing waits (texture-pack reading too:
//! `sor_mod::texpack::reading`); meanwhile `warming()` tells the renderer
//! to do that work at once: DLSS makes its feature without waiting for the
//! size to last, texture packs are turned into GPU data without the
//! per-frame budget, and the path tracer's pipelines are made on the render
//! thread after a short wait for the worker.
//!
//! Nothing here is read by the game: holding it only moves its ticks later.

use crate::items::MeshKey;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

static WARMING: AtomicBool = AtomicBool::new(false);
/// The newest area's level mesh generation, plus one (0 = none seen).
static AREA: AtomicU64 = AtomicU64::new(0);
static AREA_CHANGES: AtomicU64 = AtomicU64::new(0);
/// Real frames drawn of the newest area.
static AREA_FRAMES: AtomicU64 = AtomicU64::new(0);
static PENDING: AtomicU32 = AtomicU32::new(0);

/// The path tracer waits for its pipelines (`rt::pt::ready`).
pub const PT_PIPELINES: u32 = 1;
/// DLSS has no feature for the frame's size yet (TAA meanwhile).
pub const DLSS: u32 = 2;
/// The render thread's helpers still prepare textures or detailed meshes
/// for what a warm-up replay drew (`sor-render` `warm_replay_end`).
pub const PREPARING: u32 = 4;

/// Names of the pending bits, for the log.
pub const NAMES: [(u32, &str); 3] = [(PT_PIPELINES, "path tracer pipelines"), (DLSS, "DLSS feature"), (PREPARING, "texture preparing")];

/// Main loop: a warm-up runs (or ended).
pub fn set_warming(on: bool) {
    WARMING.store(on, Ordering::Release);
}

/// Whether a warm-up runs: first-use work is done at once.
pub fn warming() -> bool {
    WARMING.load(Ordering::Acquire)
}

/// Tells an area load from the camera turning, by the level meshes drawn.
///
/// A mesh's generation is a hash of that mesh alone, so "the first level
/// mesh drawn has another generation" is not a new area: it is also what
/// happens whenever turning the camera brings another part of the level to
/// the front of the list. Taken for an area load, it dropped the path
/// tracer's history (the picture went dark and brightened again over about
/// ten frames) and held the game for a load warm-up, over and over while
/// the camera turned.
///
/// A new area is a frame that keeps almost nothing of the frame before it
/// and shows almost nothing seen since the last area load.
#[derive(Default)]
pub struct LevelSeen {
    known: HashSet<MeshKey>,
    last: HashSet<MeshKey>,
    changes: u64,
    first: u32,
}

impl LevelSeen {
    /// The level meshes of one real frame, in draw order. Frames without a
    /// level (menus, movies) change nothing.
    pub fn frame(&mut self, keys: impl IntoIterator<Item = MeshKey>) {
        let mut first = None;
        let now: HashSet<MeshKey> = keys.into_iter().inspect(|k| { first.get_or_insert(k.generation); }).collect();
        let Some(first) = first else { return };
        let few = |n: usize, of: usize| n * 4 < of;
        let kept = self.last.iter().filter(|k| now.contains(k)).count();
        let seen = now.iter().filter(|k| self.known.contains(k)).count();
        let new_area = if first_mesh_way() {
            self.changes == 0 || first != self.first
        } else {
            self.last.is_empty() || (few(kept, self.last.len()) && few(seen, now.len()))
        };
        if new_area {
            self.known.clear();
            self.changes += 1;
            self.first = first;
        }
        self.known.extend(&now);
        self.last = now;
    }

    /// Area loads seen so far (0: no level drawn yet).
    pub fn changes(&self) -> u64 {
        self.changes
    }

    /// A name for the area in logs: the generation of the first mesh drawn
    /// in it.
    pub fn name(&self) -> Option<u32> {
        (self.changes > 0).then_some(self.first)
    }
}

/// `SOR_AREA_FIRST_MESH=1`: the old way (another first mesh = new area).
fn first_mesh_way() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_AREA_FIRST_MESH").is_ok_and(|v| v.trim() == "1"))
}

/// Render thread: the real (not replayed) frame being drawn shows the
/// level named `gen` ([`LevelSeen::name`]). A new one counts as an area change.
pub fn note_area(gen: u32) {
    let v = u64::from(gen) + 1;
    let old = AREA.swap(v, Ordering::AcqRel);
    if old != v {
        AREA_FRAMES.store(1, Ordering::Release);
        AREA_CHANGES.fetch_add(1, Ordering::AcqRel);
    } else {
        AREA_FRAMES.fetch_add(1, Ordering::AcqRel);
    }
}

/// Real frames drawn of the newest area so far.
pub fn area_frames() -> u64 {
    AREA_FRAMES.load(Ordering::Acquire)
}

/// Area changes the render thread has seen (the first area counts).
pub fn area_changes() -> u64 {
    AREA_CHANGES.load(Ordering::Acquire)
}

/// The newest area's mesh generation, if any.
pub fn area() -> Option<u32> {
    AREA.load(Ordering::Acquire).checked_sub(1).map(|v| v as u32)
}

/// Render thread: first-use work `bit` waits (or is done).
pub fn set_pending(bit: u32, on: bool) {
    if on {
        PENDING.fetch_or(bit, Ordering::AcqRel);
    } else {
        PENDING.fetch_and(!bit, Ordering::AcqRel);
    }
}

/// First-use work still waiting (bits above).
pub fn pending() -> u32 {
    PENDING.load(Ordering::Acquire)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(ids: std::ops::Range<u32>) -> Vec<MeshKey> {
        ids.map(|i| MeshKey { addr: i * 0x100, generation: i.wrapping_mul(0x9e37_79b9) }).collect()
    }

    #[test]
    fn turning_the_camera_is_not_a_new_area() {
        let mut s = LevelSeen::default();
        s.frame([]);
        assert_eq!((s.changes(), s.name()), (0, None));
        // A window of 20 parts slides over a level of 100, there and back:
        // another first mesh every frame.
        for i in (0..80).chain((0..80).rev()) {
            s.frame(keys(i..i + 20));
        }
        assert_eq!(s.changes(), 1);
        // A cut back to a part seen before; a frame without a level.
        s.frame(keys(70..90));
        s.frame([]);
        s.frame(keys(0..20));
        assert_eq!(s.changes(), 1);
    }

    #[test]
    fn another_level_is_a_new_area_once() {
        let mut s = LevelSeen::default();
        s.frame(keys(0..60));
        // The new level comes in bit by bit and shares two parts.
        s.frame(keys(1000..1005));
        for n in [30, 60, 90] {
            s.frame(keys(1000..1000 + n).into_iter().chain(keys(0..2)));
        }
        assert_eq!(s.changes(), 2);
        // And back.
        s.frame(keys(0..60));
        assert_eq!(s.changes(), 3);
    }

    #[test]
    fn area_changes_count_new_generations_only() {
        let n = area_changes();
        note_area(0x77);
        note_area(0x77);
        note_area(0x78);
        // Other tests may note areas too: at least these two changes.
        assert!(area_changes() >= n + 1);
        set_pending(DLSS | PT_PIPELINES, true);
        set_pending(PT_PIPELINES, false);
        assert_eq!(pending() & (DLSS | PT_PIPELINES), DLSS);
        set_pending(DLSS, false);
    }
}
