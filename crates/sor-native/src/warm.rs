//! load-warm-v1: what the main loop and the render thread share while the
//! first-use work after a load (an area change, a snapshot, a new game) is
//! done under a held picture instead of as stutters in the first second
//! of play.
//!
//! The render thread notes the area it draws (`note_area`: the mesh
//! generation of the frame's level, which every area load changes) and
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

/// Render thread: the real (not replayed) frame being drawn shows the
/// level of mesh generation `gen`. A new one counts as an area change.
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
