//! Experimental delta time: lets one game tick stand for more than one
//! original frame, so the game keeps its real speed when the PC draws fewer
//! than 60 frames a second instead of running in slow motion.
//!
//! The game itself has no notion of elapsed time: every task sleeps whole
//! VBlanks, and hit stop, combos, invincibility, AI, fades and messages
//! count integer frames. Only character animation is stepped by a rate,
//! `SPLINE_MOTION_WORK::Frame_add` (8.8 fixed point, 0x100 = one frame a
//! tick), and movement that follows the animation (root motion) comes out
//! of the same step. So this scales exactly that: around each
//! `classMOTION_SPLINE::move_sub` call the step is multiplied by the tick's
//! scale, and put back afterwards. `move_sub` already walks every sequence
//! event between the old and new frame, so a bigger step skips none.
//!
//! What is NOT scaled (still one original frame per tick): integer frame
//! timers (hit stop, combo and hit windows, invincibility, AI decisions,
//! fades, message timers), velocity-based movement (falls, knock-back,
//! thrown objects), camera easing, effects and particles. With a scale
//! above 1 those run slower than the animation; that is the accepted
//! trade-off of this mode.
//!
//! At a scale of exactly 1 the hook changes nothing, so the game is
//! bit-exact with the hook installed: the host only sets another scale on
//! ticks that stand for more than one frame.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use crate::hooks::{Call, CallHook, HookCx};

/// `classMOTION_SPLINE::move_sub(this, pSmw, pLmat_top, oya_pos)`.
pub const MOVE_SUB: u32 = 0x0024_0510;
/// `SPLINE_MOTION_WORK::Frame_add`.
const FRAME_ADD: u32 = 0x2f8;

/// The scale for the next tick, shared between the host and the hook.
///
/// Scales of 1 and above are applied in whole steps: a tick moves the
/// animation 1, 2 or 3 of the game's own steps, and the fraction left over
/// is carried into the next tick (so 1.5 plays as 1, 2, 1, 2, ...). The
/// game only ever samples its animations at whole steps from the start
/// frame; sampled in between, some tracks (guards' arms in the arena)
/// come out wrong for a tick and the arms flail. Whole steps keep every
/// pose one the original game shows, at the same overall speed.
#[derive(Clone, Debug)]
pub struct Scale(Arc<AtomicU32>, Arc<AtomicU32>);

impl Default for Scale {
    fn default() -> Self {
        Scale(Arc::new(AtomicU32::new(1.0f32.to_bits())), Arc::new(AtomicU32::new(0.0f32.to_bits())))
    }
}

impl Scale {
    /// Sets the scale for the ticks that follow (1.0 = original).
    pub fn set(&self, s: f32) {
        let s = if s.is_finite() { s.clamp(0.0, MAX_SCALE) } else { 1.0 };
        let carry = f32::from_bits(self.1.load(Ordering::Relaxed));
        let (eff, carry) = whole_steps(s, carry);
        self.1.store(carry.to_bits(), Ordering::Relaxed);
        self.0.store(eff.to_bits(), Ordering::Relaxed);
    }
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}

/// The whole number of steps a tick of scale `s` plays, given the fraction
/// `carry` left from earlier ticks, and the fraction left after it. Below 1
/// (only a host's slow motion) the scale is used as it is.
pub fn whole_steps(s: f32, carry: f32) -> (f32, f32) {
    if s < 1.0 {
        return (s, 0.0);
    }
    let want = s + carry;
    let n = want.floor().clamp(1.0, MAX_SCALE);
    (n, (want - n).clamp(0.0, 0.999))
}

/// The most one tick may stand for (20 frames a second).
pub const MAX_SCALE: f32 = 3.0;

/// The animation step scaled by `s`, rounded to the nearest 1/256 frame.
pub fn scaled_step(add: i32, s: f32) -> i32 {
    if add == 0 || s == 1.0 {
        return add;
    }
    (f64::from(add) * f64::from(s)).round() as i32
}

struct DeltaHooks {
    scale: Scale,
    /// Open `move_sub` calls: (work, original step, scaled step).
    open: Vec<(u32, i32, i32)>,
}

impl CallHook for DeltaHooks {
    fn name(&self) -> &str {
        "delta-time"
    }
    fn addrs(&self) -> Vec<u32> {
        vec![MOVE_SUB]
    }
    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let s = self.scale.get();
        let smw = call.int.get(1).copied().unwrap_or(0) as u32;
        if s == 1.0 || smw == 0 {
            self.open.push((0, 0, 0));
            return;
        }
        let g = cx.guest();
        let add = g.read_u32(smw.wrapping_add(FRAME_ADD)) as i32;
        let scaled = scaled_step(add, s);
        if scaled != add {
            g.write_u32(smw.wrapping_add(FRAME_ADD), scaled as u32);
        }
        self.open.push((smw, add, scaled));
    }
    fn after(&mut self, cx: &mut HookCx<'_>, _call: &mut Call) {
        let Some((smw, add, scaled)) = self.open.pop() else { return };
        if smw == 0 || add == scaled {
            return;
        }
        // Put the game's own step back, unless the call changed it (it
        // zeroes it when a one-shot motion ends).
        let g = cx.guest();
        if g.read_u32(smw.wrapping_add(FRAME_ADD)) as i32 == scaled {
            g.write_u32(smw.wrapping_add(FRAME_ADD), add as u32);
        }
    }
}

/// Installs the delta-time hook in `m`; the host drives it through `scale`.
pub fn install(m: &mut crate::Machine, scale: Scale) {
    let set = m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(DeltaHooks { scale, open: Vec::new() }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_scaling() {
        assert_eq!(scaled_step(0x100, 1.0), 0x100);
        assert_eq!(scaled_step(0x100, 1.5), 0x180);
        assert_eq!(scaled_step(0x80, 2.0), 0x100);
        assert_eq!(scaled_step(-0x100, 2.0), -0x200);
        assert_eq!(scaled_step(0, 3.0), 0);
    }

    #[test]
    fn fractional_scales_play_whole_steps() {
        let s = Scale::default();
        let mut got = Vec::new();
        for _ in 0..4 {
            s.set(1.5);
            got.push(s.get());
        }
        assert_eq!(got, [1.0, 2.0, 1.0, 2.0]);
        let mut total = 0.0;
        for _ in 0..8 {
            s.set(1.25);
            total += s.get();
        }
        assert_eq!(total, 10.0);
        s.set(1.0);
        assert_eq!(s.get(), 1.0);
        s.set(2.0);
        assert_eq!(s.get(), 2.0);
    }

    #[test]
    fn scale_is_clamped() {
        let s = Scale::default();
        assert_eq!(s.get(), 1.0);
        s.set(9.0);
        assert_eq!(s.get(), MAX_SCALE);
        s.set(f32::NAN);
        assert_eq!(s.get(), 1.0);
    }
}
