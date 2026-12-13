//! When to ask the render thread for in-between frames.
//!
//! The game draws at 60 Hz. With in-between frames on, a new game frame is
//! drawn but not shown ("held"); the render thread then draws it again with
//! the camera and the characters' joints placed between the previous game
//! frame (alpha 0) and the new one (alpha 1), at the alpha the time since
//! it will be shown at. The game itself shows the previous frame, so this
//! adds no delay: alpha 0 is the picture the game shows now, alpha 1 the
//! one it shows next.

use std::time::{Duration, Instant};

/// One game frame.
pub const TICK: Duration = Duration::from_nanos(16_666_667);

/// What to ask the render thread for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Want {
    /// The held frame drawn again at this alpha.
    Replay(u64, f32),
    /// The held frame shown as the game would show it (cheap: no drawing).
    Present(u64),
}

#[derive(Default)]
pub struct Inbetween {
    /// Game pictures come in so far; replies for an older one are dropped.
    gen: u64,
    /// When the newest game picture came in.
    real_at: Option<Instant>,
    /// The newest game picture is held (drawn, not shown yet).
    held: bool,
    /// Its final picture was asked for (nothing more to ask).
    finished: bool,
    /// When the request in flight was made (None: none in flight).
    asked_at: Option<Instant>,
    /// When a request of the frame before was made, still unanswered.
    stale_asked: Option<Instant>,
    /// A picture of the held frame came back.
    shown: bool,
    /// An in-between frame (not the fallback) of it was shown.
    shown_replay: bool,
    /// How long a replay takes, smoothed (asked to answered).
    cost: Option<Duration>,
    /// Held game frames in a row of which no in-between frame was shown,
    /// and until when frames are not held after too many (see `hold`).
    misses: u32,
    backoff_until: Option<Instant>,
    /// Counts since start, for bug reports (`line`).
    pub stats: Stats,
}

/// Counts of what happened, for bug reports.
#[derive(Default, Clone, Copy, Debug)]
pub struct Stats {
    pub real: u64,
    pub held: u64,
    pub asked: u64,
    pub shown: u64,
    pub stale: u64,
    pub fallback: u64,
    pub backoffs: u64,
}

/// Held frames in a row with no in-between frame shown before holding
/// stops for a while (it only adds delay then).
const MISSES: u32 = 8;
const BACKOFF: Duration = Duration::from_secs(2);

impl Inbetween {
    /// A game picture came in; `held` when it was not drawn for showing
    /// (in-between frames will show it).
    pub fn real(&mut self, now: Instant, held: bool) {
        self.stats.real += 1;
        if self.held {
            // The frame before: did any in-between frame of it show?
            if self.shown_replay {
                self.misses = 0;
            } else {
                self.misses += 1;
                if self.misses >= MISSES {
                    self.misses = 0;
                    self.backoff_until = Some(now + BACKOFF);
                    self.stats.backoffs += 1;
                }
            }
        }
        if held {
            self.stats.held += 1;
        }
        self.shown_replay = false;
        self.gen += 1;
        self.real_at = Some(now);
        self.held = held;
        self.finished = !held;
        // An answer still on its way belongs to the frame before.
        self.stale_asked = self.asked_at.take();
        self.shown = false;
    }

    /// A request made with `gen` came back: whether to show its picture.
    pub fn done(&mut self, gen: u64, replay: bool, now: Instant) -> bool {
        // The cost counts late answers too (a stale one took longer than
        // the game frame: the estimate must learn that).
        if let (Some(at), true) = (self.asked_at.or(self.stale_asked), replay) {
            // At most two game frames: one very late answer (a hitch, a
            // load) must not stop in-between frames for long.
            let took = now.saturating_duration_since(at).min(TICK * 2);
            self.cost = Some(match self.cost {
                Some(c) => (c * 3 + took) / 4,
                None => took,
            });
        }
        if gen != self.gen {
            self.stale_asked = None;
            self.stats.stale += 1;
            return false;
        }
        self.asked_at = None;
        self.shown = true;
        if replay {
            self.shown_replay = true;
            self.stats.shown += 1;
        } else {
            self.stats.fallback += 1;
        }
        true
    }

    /// Whether to hold the next game frame for in-between frames (false
    /// for a while after many held frames got none).
    pub fn hold(&self, now: Instant) -> bool {
        self.backoff_until.is_none_or(|t| now >= t)
    }

    /// One line for bug reports.
    pub fn line(&self) -> String {
        let s = self.stats;
        format!(
            "in-between frames: game frames {} (held {}), asked {}, shown {}, late {}, shown without {}, paused {}x, cost {}",
            s.real,
            s.held,
            s.asked,
            s.shown,
            s.stale,
            s.fallback,
            s.backoffs,
            self.cost.map_or("n/a".into(), |c| format!("{:.1} ms", c.as_secs_f32() * 1000.0))
        )
    }

    /// What to ask for next. `show` is false when in-between frames are not
    /// wanted now (menu open, paused, turned off): the held frame is then
    /// drawn at alpha 1 at once. `idle`: the render thread has nothing
    /// queued.
    ///
    /// An in-between frame is asked for only when the render thread is idle
    /// and it can be done before the next game frame is due (so the game's
    /// own frames never wait on it); its alpha is the time it will be shown
    /// at. When none could be made for most of a game frame, the held frame
    /// is shown as the game would show it, so the picture never stops.
    pub fn want(&mut self, show: bool, idle: bool, now: Instant) -> Option<Want> {
        if !self.held || self.finished || self.asked_at.is_some() {
            return None;
        }
        let since = now.saturating_duration_since(self.real_at?);
        if !show {
            self.finished = true;
            self.asked_at = Some(now);
            return Some(Want::Replay(self.gen, 1.0));
        }
        let cost = self.cost.unwrap_or(Duration::from_millis(4));
        let ready = since + cost;
        if idle && ready + Duration::from_millis(1) <= TICK {
            self.asked_at = Some(now);
            self.stats.asked += 1;
            let alpha = (ready.as_secs_f32() / TICK.as_secs_f32()).clamp(0.0, 1.0);
            return Some(Want::Replay(self.gen, alpha));
        }
        if !self.shown && since >= TICK * 3 / 4 {
            self.finished = true;
            self.asked_at = Some(now);
            return Some(Want::Present(self.gen));
        }
        None
    }

    /// Whether the newest game picture is still held.
    #[allow(dead_code)]
    pub fn holding(&self) -> bool {
        self.held && !self.finished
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
    fn shown_frames_need_nothing() {
        let mut b = Inbetween::default();
        let t = Instant::now();
        assert_eq!(b.want(true, true, t), None);
        b.real(t, false);
        assert_eq!(b.want(true, true, t + ms(8)), None);
    }

    #[test]
    fn alphas_rise_with_time_and_cost() {
        let mut b = Inbetween::default();
        let t = Instant::now();
        b.real(t, true);
        // Default cost 4 ms: shown at 4 ms of 16.7.
        assert!((alpha(b.want(true, true, t)) - 0.24).abs() < 0.01);
        // One at a time.
        assert_eq!(b.want(true, true, t + ms(1)), None);
        // It took 6 ms.
        assert!(b.done(b.gen, true, t + ms(6)));
        // Not while the render thread is busy.
        assert_eq!(b.want(true, false, t + ms(6)), None);
        let a = alpha(b.want(true, true, t + ms(6)));
        // 6 + cost 6 (the first one measured) -> 12 ms.
        assert!((a - 0.72).abs() < 0.01, "{a}");
        b.done(b.gen, true, t + ms(10));
        // No time left before the next game frame.
        assert_eq!(b.want(true, true, t + ms(13)), None);
    }

    #[test]
    fn a_busy_render_thread_still_shows_the_frame() {
        let mut b = Inbetween::default();
        let t = Instant::now();
        b.real(t, true);
        assert_eq!(b.want(true, false, t + ms(5)), None);
        assert_eq!(b.want(true, false, t + ms(13)), Some(Want::Present(b.gen)));
        assert_eq!(b.want(true, false, t + ms(14)), None);
    }

    #[test]
    fn holding_pauses_after_frames_with_none_shown() {
        let mut b = Inbetween::default();
        let t = Instant::now();
        for i in 0..=MISSES as u64 {
            assert!(b.hold(t + ms(i * 17)));
            b.real(t + ms(i * 17), true);
        }
        assert!(!b.hold(t + ms(200)));
        assert!(b.hold(t + ms(200) + BACKOFF));
        assert_eq!(b.stats.backoffs, 1);
    }

    #[test]
    fn not_showing_draws_the_game_picture_at_once() {
        let mut b = Inbetween::default();
        let t = Instant::now();
        b.real(t, true);
        assert_eq!(alpha(b.want(false, false, t + ms(1))), 1.0);
    }

    #[test]
    fn stale_replies_are_dropped() {
        let mut b = Inbetween::default();
        let t = Instant::now();
        b.real(t, true);
        let g = b.gen;
        assert!(b.want(true, true, t).is_some());
        b.real(t + ms(3), true);
        assert!(!b.done(g, true, t + ms(5)));
        assert_eq!(b.stats.stale, 1);
        assert!(b.want(true, true, t + ms(5)).is_some());
        // A late answer teaches the cost: 17 ms never fits.
        let mut c = Inbetween::default();
        c.real(t, true);
        let g = c.gen;
        assert!(c.want(true, true, t).is_some());
        c.real(t + ms(16), true);
        assert!(!c.done(g, true, t + ms(17)));
        assert_eq!(c.want(true, true, t + ms(17)), None);
    }
}
