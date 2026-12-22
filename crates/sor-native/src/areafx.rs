//! What the game set its depth of field, focus blur and mist to this frame
//! (`classSCREFC` effects 3, 4 and 19), for the renderer's modern versions
//! of them (`sor-render` `depth_fx.rs`). The areas were tuned by hand: where
//! the blur starts, how far away it is full, what colour the mist has. The
//! modern effects keep those choices and none of the PS2's passes, so the
//! values are read whether the game's own version is drawn or not.
//!
//! Noted where the game applies each effect (`sor-machine`), handed over
//! with the frame ([`crate::NativeFrame::area_fx`]).

use std::sync::Mutex;

/// Blur by distance. Distances are world units along the view.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Dof {
    /// Sharp up to here.
    pub start: f32,
    /// Fully blurred from here.
    pub end: f32,
    /// 0..1: how much of the sharp picture the full blur replaces.
    pub strength: f32,
}

/// Focus on one distance: blurred farther than it. (The game also blurs
/// nearer than it.)
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Focus {
    /// The distance in focus.
    pub dist: f32,
    /// Farther than `dist` by: blur starts, blur is full.
    pub far: [f32; 2],
    pub strength: f32,
}

/// Drifting mist.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Mist {
    /// Colour of its thin and its thick parts (display values, 0..1).
    pub thin: [f32; 3],
    pub thick: [f32; 3],
    /// How much of the picture it covers on average, 0..1.
    pub cover: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AreaFx {
    pub dof: Option<Dof>,
    pub focus: Option<Focus>,
    pub mist: Option<Mist>,
}

struct Noted {
    fx: AreaFx,
    /// Mist slots already counted this frame (an area lays two or three
    /// over each other).
    mists: Vec<u32>,
}

static NOW: Mutex<Noted> = Mutex::new(Noted { fx: AreaFx { dof: None, focus: None, mist: None }, mists: Vec::new() });

fn now() -> std::sync::MutexGuard<'static, Noted> {
    NOW.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn note_dof(d: Dof) {
    now().fx.dof = Some(d);
}

pub fn note_focus(f: Focus) {
    now().fx.focus = Some(f);
}

/// `slot`: the effect's work, so noting one twice counts it once.
pub fn note_mist(slot: u32, m: Mist) {
    let mut n = now();
    if n.mists.contains(&slot) {
        return;
    }
    n.mists.push(slot);
    n.fx.mist = Some(match n.fx.mist {
        None => m,
        Some(o) => {
            let cover = o.cover + m.cover;
            let k = if cover > 0.0 { m.cover / cover } else { 0.0 };
            let mix = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k);
            Mist { thin: mix(o.thin, m.thin), thick: mix(o.thick, m.thick), cover }
        }
    });
}

/// This frame's notes; starts the next frame's.
pub fn take() -> AreaFx {
    let mut n = now();
    n.mists.clear();
    std::mem::take(&mut n.fx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mists_add_up_once_each() {
        take();
        let m = |c, cover| Mist { thin: [c; 3], thick: [c; 3], cover };
        note_mist(1, m(0.0, 0.1));
        note_mist(2, m(1.0, 0.3));
        note_mist(2, m(1.0, 0.3));
        let got = take().mist.unwrap();
        assert!((got.cover - 0.4).abs() < 1e-6 && (got.thin[0] - 0.75).abs() < 1e-6, "{got:?}");
        assert_eq!(take(), AreaFx::default());
    }
}
