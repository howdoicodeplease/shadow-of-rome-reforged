//! When to ask the render thread for in-between frames.
//!
//! The game draws at 60 Hz. With in-between frames on, each new game frame
//! is shown at once, exactly as without them, and kept: until the next game
//! frame is due, the render thread draws it again with the camera and the
//! characters' joints placed between the frame shown (alpha 0) and the one
//! the game shows next (alpha 1), at the alpha of the moment the picture
//! will be shown. The game itself shows the previous frame, so this adds
//! no delay, and every in-between picture is one more frame on screen:
//! 60 game frames plus however many in-betweens fit.
//!
//! (Before Dec 17 2026 the game frame was held back and replaced by an
//! in-between picture, so the frame rate could never pass 60 when only one
//! fitted, which it never did with ray tracing at 4K.)

use std::time::{Duration, Instant};

/// One game frame.
pub const TICK: Duration = Duration::from_nanos(16_666_667);

/// What to ask the render thread for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Want {
    /// The newest game frame drawn again at this alpha.
    Replay(u64, f32),
}

#[derive(Default)]
pub struct Inbetween {
    /// Game pictures come in so far; replies for an older one are dropped.
    gen: u64,
    /// When the newest game picture came in.
    real_at: Option<Instant>,
    /// The newest game picture can be drawn again.
    replayable: bool,
    /// When the request in flight was made (None: none in flight).
    asked_at: Option<Instant>,
    /// When the last picture (game or in-between) was shown.
    shown_at: Option<Instant>,
    /// How long a replay takes, smoothed (its render-thread time).
    cost: Option<Duration>,
    /// Counts since start, for bug reports (`line`).
    pub stats: Stats,
}

/// Counts of what happened, for bug reports.
#[derive(Default, Clone, Copy, Debug)]
pub struct Stats {
    pub real: u64,
    pub replayable: u64,
    pub asked: u64,
    pub shown: u64,
    pub stale: u64,
}

/// Leave at least this much of a game frame free: an in-between picture
/// ready later than this would show just before the next game frame.
const MARGIN: Duration = Duration::from_millis(1);

impl Inbetween {
    /// A game picture came in and is shown now; `replayable` when the
    /// render thread kept it for in-between frames.
    pub fn real(&mut self, now: Instant, replayable: bool) {
        self.stats.real += 1;
        if replayable {
            self.stats.replayable += 1;
        }
        self.gen += 1;
        self.real_at = Some(now);
        self.shown_at = Some(now);
        self.replayable = replayable;
        // An answer still on its way belongs to the frame before.
        self.asked_at = None;
    }

    /// A request made with `gen` came back: whether to show its picture.
    /// `took`: how long the replay ran on the render thread.
    pub fn done(&mut self, gen: u64, took: Duration, now: Instant) -> bool {
        // At most two game frames: one very slow replay (a hitch, a load)
        // must not stop in-between frames for long.
        let took = took.min(TICK * 2);
        self.cost = Some(match self.cost {
            Some(c) => (c * 3 + took) / 4,
            None => took,
        });
        if gen != self.gen {
            self.stats.stale += 1;
            return false;
        }
        self.asked_at = None;
        self.shown_at = Some(now);
        self.stats.shown += 1;
        true
    }

    /// One line for bug reports.
    pub fn line(&self) -> String {
        let s = self.stats;
        format!(
            "in-between frames: game frames {} (replayable {}), asked {}, shown {}, late {}, cost {}",
            s.real,
            s.replayable,
            s.asked,
            s.shown,
            s.stale,
            self.cost.map_or("n/a".into(), |c| format!("{:.1} ms", c.as_secs_f32() * 1000.0))
        )
    }

    /// What to ask for next. `show` is false when in-between frames are not
    /// wanted now (menu open, paused, turned off). `idle`: the render
    /// thread has nothing queued. `gap`: the shortest time between two
    /// pictures (from the frame rate cap; zero for none).
    ///
    /// One request at a time, only when the render thread is idle, and
    /// only when its picture can be ready before the next game frame is
    /// due (so the game's own frames never wait on it). Its alpha is the
    /// time it will be shown at; with a cap it is asked for so that it
    /// shows no sooner than `gap` after the picture before.
    pub fn want(&mut self, show: bool, idle: bool, gap: Duration, now: Instant) -> Option<Want> {
        if !show || !self.replayable || self.asked_at.is_some() || !idle {
            return None;
        }
        let real_at = self.real_at?;
        let since = now.saturating_duration_since(real_at);
        let cost = self.cost.unwrap_or(Duration::from_millis(4));
        let shown = self.shown_at.map_or(Duration::ZERO, |t| t.saturating_duration_since(real_at));
        let earliest = shown + gap;
        let ready = since + cost;
        if ready < earliest {
            // Too soon for the cap: ask later.
            return None;
        }
        if ready + MARGIN > TICK {
            return None;
        }
        self.asked_at = Some(now);
        self.stats.asked += 1;
        let alpha = (ready.as_secs_f32() / TICK.as_secs_f32()).clamp(0.0, 1.0);
        Some(Want::Replay(self.gen, alpha))
    }
}

/// The shortest time between two pictures for a frame rate cap (0 = none).
pub fn cap_gap(fps_cap: u32) -> Duration {
    if fps_cap == 0 {
        Duration::ZERO
    } else {
        Duration::from_nanos(1_000_000_000 / u64::from(fps_cap))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn alpha(w: Option<Want>) -> f32 {
        match w {
            Some(Want::Replay(_, a)) => a,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn frames_that_cannot_be_replayed_need_nothing() {
        let mut b = Inbetween::default();
        let t = Instant::now();
        assert_eq!(b.want(true, true, ms(0), t), None);
        b.real(t, false);
        assert_eq!(b.want(true, true, ms(0), t + ms(8)), None);
    }

    #[test]
    fn in_betweens_add_to_the_game_frame() {
        // Replays of 4 ms with no cap: three fit after the game frame
        // (ready at 4, 8, 12 ms; 16 + margin would not), so 4 pictures a
        // game frame = 240 a second.
        let mut b = Inbetween::default();
        let t = Instant::now();
        b.real(t, true);
        let mut now = t;
        let mut alphas = Vec::new();
        while let Some(w) = b.want(true, true, ms(0), now) {
            alphas.push(alpha(Some(w)));
            now += ms(4);
            assert!(b.done(b.gen, ms(4), now));
        }
        assert_eq!(alphas.len(), 3, "{alphas:?}");
        assert!((alphas[0] - 0.24).abs() < 0.01);
        assert!(alphas.windows(2).all(|w| w[1] > w[0]));
        assert_eq!(b.stats.shown, 3);
    }

    #[test]
    fn one_at_a_time_and_only_when_idle() {
        let mut b = Inbetween::default();
        let t = Instant::now();
        b.real(t, true);
        assert_eq!(b.want(true, false, ms(0), t), None);
        assert!(b.want(true, true, ms(0), t).is_some());
        assert_eq!(b.want(true, true, ms(0), t + ms(1)), None);
    }

    #[test]
    fn slow_replays_still_give_one() {
        // Ray tracing at 4K: about 8.6 ms each -> one fits (120 fps).
        let mut b = Inbetween::default();
        let t = Instant::now();
        b.real(t, true);
        assert!(b.want(true, true, ms(0), t).is_some());
        assert!(b.done(b.gen, Duration::from_micros(8600), t + Duration::from_micros(8600)));
        // cost is now 8.6: 8.6 + 8.6 > 15.7.
        assert_eq!(b.want(true, true, ms(0), t + Duration::from_micros(8600)), None);
        b.real(t + ms(17), true);
        let a = alpha(b.want(true, true, ms(0), t + ms(17)));
        assert!((a - 0.516).abs() < 0.01, "{a}");
    }

    #[test]
    fn the_cap_spaces_pictures() {
        // Cap 120: one in-between, shown about 8.3 ms after the game frame.
        let mut b = Inbetween::default();
        let t = Instant::now();
        let gap = cap_gap(120);
        b.real(t, true);
        // cost 4 ms by default: at 1 ms it would show at 5 ms, too soon.
        assert_eq!(b.want(true, true, gap, t + ms(1)), None);
        let a = alpha(b.want(true, true, gap, t + ms(5)));
        assert!((a - 0.54).abs() < 0.01, "{a}");
        assert!(b.done(b.gen, ms(4), t + ms(9)));
        // The next would show at >= 17.3 ms: past the next game frame.
        assert_eq!(b.want(true, true, gap, t + ms(14)), None);
        assert_eq!(cap_gap(0), Duration::ZERO);
    }

    #[test]
    fn not_wanted_asks_nothing() {
        let mut b = Inbetween::default();
        let t = Instant::now();
        b.real(t, true);
        assert_eq!(b.want(false, true, ms(0), t + ms(1)), None);
    }

    #[test]
    fn stale_replies_are_dropped() {
        let mut b = Inbetween::default();
        let t = Instant::now();
        b.real(t, true);
        let g = b.gen;
        assert!(b.want(true, true, ms(0), t).is_some());
        b.real(t + ms(3), true);
        assert!(!b.done(g, ms(5), t + ms(5)));
        assert_eq!(b.stats.stale, 1);
        assert!(b.want(true, true, ms(0), t + ms(5)).is_some());
        // A late answer teaches the cost: 17 ms never fits.
        let mut c = Inbetween::default();
        c.real(t, true);
        let g = c.gen;
        assert!(c.want(true, true, ms(0), t).is_some());
        c.real(t + ms(16), true);
        assert!(!c.done(g, ms(17), t + ms(17)));
        assert_eq!(c.want(true, true, ms(0), t + ms(17)), None);
    }
}
