//! Frame timing: uncapped rendering on real delta time, with the game logic
//! stepped at a fixed 60 Hz.
//!
//! Each frame the loop passes the measured delta time to
//! [`FixedStep::advance`]. It returns how many sim ticks to run now and the
//! interpolation factor `alpha` for rendering between the previous and the
//! current sim state. Frame rate is limited only by the GPU, the display or
//! the user's own limiter; combat timing stays frame-exact.
//!
//! Time is accumulated as integer nanoseconds scaled by the tick rate, so
//! there is no floating-point drift: one second of frames, in any split,
//! always yields exactly 60 ticks.

#![forbid(unsafe_code)]

use std::time::Duration;

const NANOS_PER_SEC: u128 = 1_000_000_000;

/// What the frame loop should do this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// Number of sim ticks to run now (0 when rendering faster than 60 Hz).
    pub ticks: u32,
    /// How far between the previous and current sim state this frame is,
    /// in `0.0..1.0`. Render-side only.
    pub alpha: f32,
    /// True when a long hitch was clamped and time was dropped.
    pub clamped: bool,
    /// How many original frames each of this frame's ticks stands for:
    /// 1.0 always, except in [`FixedStep::advance_delta`] when frames come
    /// slower than the tick rate.
    pub scale: f32,
}

/// [`FixedStep::advance_delta`] takes over once a frame lasts more than
/// this many hundredths of a tick (below 48 frames a second at 60 Hz).
/// Between that and 60 the usual catch-up ticks keep the game exact.
pub const DELTA_ENGAGE_PERCENT: u128 = 125;
/// The same, as a fraction of a tick.
pub const DELTA_ENGAGE: f32 = DELTA_ENGAGE_PERCENT as f32 / 100.0;

/// Fixed-rate accumulator.
#[derive(Clone, Debug)]
pub struct FixedStep {
    hz: u128,
    /// Accumulated time in units of 1 / (hz * 1e9) seconds.
    acc: u128,
    max_ticks_per_frame: u32,
}

impl FixedStep {
    /// `max_ticks_per_frame` bounds catch-up after a hitch (alt-tab, load),
    /// so the sim never runs a long burst of ticks in one frame.
    pub fn new(hz: u32, max_ticks_per_frame: u32) -> Self {
        assert!(hz > 0 && max_ticks_per_frame > 0);
        FixedStep {
            hz: hz as u128,
            acc: 0,
            max_ticks_per_frame,
        }
    }

    /// The game's original rate: 60 Hz, at most 4 ticks of catch-up per frame.
    pub fn original() -> Self {
        Self::new(60, 4)
    }

    /// Length of one tick.
    pub fn tick_duration(&self) -> Duration {
        Duration::from_nanos((NANOS_PER_SEC / self.hz) as u64)
    }

    /// Feed one frame's real delta time.
    pub fn advance(&mut self, dt: Duration) -> Step {
        self.acc += dt.as_nanos() * self.hz;
        let mut ticks = self.acc / NANOS_PER_SEC;
        self.acc %= NANOS_PER_SEC;
        let clamped = ticks > self.max_ticks_per_frame as u128;
        if clamped {
            ticks = self.max_ticks_per_frame as u128;
        }
        Step {
            ticks: ticks as u32,
            alpha: self.alpha(),
            clamped,
            scale: 1.0,
        }
    }

    /// Like [`FixedStep::advance`] while frames come at least as fast as
    /// [`DELTA_ENGAGE`] ticks each (identical results, bit-exact game).
    /// When a frame took longer, it runs one tick that stands for all the
    /// time owed (`scale` = ticks owed, at most `max_scale`), instead of
    /// several ticks of one frame each: the experimental delta-time mode.
    pub fn advance_delta(&mut self, dt: Duration, max_scale: f32) -> Step {
        let frame = dt.as_nanos() * self.hz;
        if frame * 100 <= NANOS_PER_SEC * DELTA_ENGAGE_PERCENT {
            return self.advance(dt);
        }
        self.acc += frame;
        let owed = self.acc as f64 / NANOS_PER_SEC as f64;
        let max = f64::from(max_scale.max(1.0));
        let scale = owed.min(max);
        self.acc = 0;
        Step { ticks: 1, alpha: 0.0, clamped: owed > max, scale: scale as f32 }
    }

    /// Current interpolation factor.
    pub fn alpha(&self) -> f32 {
        (self.acc as f64 / NANOS_PER_SEC as f64) as f32
    }
}

/// Linear interpolation for render-side values (positions, camera). Never
/// used inside the sim.
#[inline]
pub fn lerp(prev: f32, curr: f32, alpha: f32) -> f32 {
    prev + (curr - prev) * alpha
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_frames(fs: &mut FixedStep, frames: u32, dt: Duration) -> u32 {
        (0..frames).map(|_| fs.advance(dt).ticks).sum()
    }

    #[test]
    fn exactly_60_ticks_per_second_at_any_refresh_rate() {
        for fps in [30u32, 50, 60, 75, 120, 144, 165, 240, 360, 500, 1000] {
            let mut fs = FixedStep::new(60, 1000);
            // Split one second into `fps` frames with no rounding loss.
            let mut total = 0;
            let mut elapsed_ns: u64 = 0;
            for i in 1..=fps as u64 {
                let target = i * 1_000_000_000 / fps as u64;
                total += fs.advance(Duration::from_nanos(target - elapsed_ns)).ticks;
                elapsed_ns = target;
            }
            assert_eq!(total, 60, "fps {fps}");
            assert_eq!(fs.alpha(), 0.0, "fps {fps}");
        }
    }

    #[test]
    fn at_240hz_one_tick_every_four_frames() {
        let mut fs = FixedStep::new(60, 4);
        let dt = Duration::from_nanos(1_000_000_000 / 240);
        // Each frame is 4_166_666 ns, a hair under a quarter tick, so ticks
        // land on every 4th or 5th frame and never two in one frame.
        let per_frame: Vec<u32> = (0..2400).map(|_| fs.advance(dt).ticks).collect();
        assert!(per_frame.iter().all(|&t| t <= 1));
        let total: u32 = per_frame.iter().sum();
        // 10 s of frames, each truncated to whole nanoseconds: 599 or 600.
        assert!((599..=600).contains(&total), "{total}");
        let _ = run_frames(&mut fs, 1, dt);
    }

    #[test]
    fn delta_matches_fixed_when_fast() {
        let mut a = FixedStep::new(60, 4);
        let mut b = FixedStep::new(60, 4);
        for fps in [60u64, 75, 120, 144, 240] {
            let dt = Duration::from_nanos(1_000_000_000 / fps);
            for _ in 0..500 {
                assert_eq!(a.advance(dt), b.advance_delta(dt, 3.0), "fps {fps}");
            }
        }
    }

    #[test]
    fn delta_scales_slow_frames() {
        let mut fs = FixedStep::new(60, 4);
        let dt = Duration::from_nanos(1_000_000_000 / 40);
        let mut total = 0.0f64;
        for _ in 0..40 {
            let s = fs.advance_delta(dt, 3.0);
            assert_eq!(s.ticks, 1);
            assert!((s.scale - 1.5).abs() < 1e-3, "{}", s.scale);
            total += f64::from(s.scale);
        }
        // One second of game time in one second of frames.
        assert!((total - 60.0).abs() < 0.01, "{total}");
        // A long hitch is capped.
        let s = fs.advance_delta(Duration::from_millis(500), 3.0);
        assert_eq!((s.ticks, s.scale, s.clamped), (1, 3.0, true));
    }

    #[test]
    fn alpha_rises_between_ticks() {
        let mut fs = FixedStep::new(60, 4);
        let quarter = Duration::from_nanos(1_000_000_000 / 240);
        let a1 = fs.advance(quarter).alpha;
        let a2 = fs.advance(quarter).alpha;
        assert!(a1 > 0.2 && a1 < 0.3, "{a1}");
        assert!(a2 > 0.45 && a2 < 0.55, "{a2}");
    }

    #[test]
    fn hitch_is_clamped() {
        let mut fs = FixedStep::original();
        let s = fs.advance(Duration::from_secs(2));
        assert_eq!(s.ticks, 4);
        assert!(s.clamped);
        let s = fs.advance(Duration::from_millis(1));
        assert_eq!(s.ticks, 0);
    }
}
