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
    /// A picture of the held frame came back.
    shown: bool,
    /// How long a replay takes, smoothed (asked to answered).
    cost: Option<Duration>,
}

impl Inbetween {
    /// A game picture came in; `held` when it was not drawn for showing
    /// (in-between frames will show it).
    pub fn real(&mut self, now: Instant, held: bool) {
        self.gen += 1;
        self.real_at = Some(now);
        self.held = held;
        self.finished = !held;
        self.asked_at = None;
        self.shown = false;
    }

    /// A request made with `gen` came back: whether to show its picture.
    pub fn done(&mut self, gen: u64, replay: bool, now: Instant) -> bool {
        if gen != self.gen {
            return false;
        }
        if let (Some(at), true) = (self.asked_at, replay) {
            let took = now.saturating_duration_since(at);
            self.cost = Some(match self.cost {
                Some(c) => (c * 3 + took) / 4,
                None => took,
            });
        }
        self.asked_at = None;
        self.shown = true;
        true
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
        b.real(t + ms(16), true);
        assert!(!b.done(g, true, t + ms(17)));
        assert!(b.want(true, true, t + ms(17)).is_some());
    }
}
