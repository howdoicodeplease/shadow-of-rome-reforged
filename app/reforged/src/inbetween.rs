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
    /// When the newest game picture came in, and when its drawing was
    /// handed to the render thread (the next one follows about a game
    /// frame after that).
    real_at: Option<Instant>,
    submitted: Option<Instant>,
    /// The newest game picture can be drawn again.
    replayable: bool,
    /// When the request in flight was made (None: none in flight).
    asked_at: Option<Instant>,
    /// In-between pictures of the newest game frame shown so far.
    done: u32,
    /// In-between pictures per game frame now (`plan`), and game frames in
    /// a row that had room for more.
    plan: u32,
    roomy: u32,
    /// How long a replay takes and how long a game frame takes from hand-
    /// over to picture, smoothed.
    cost: Option<Duration>,
    latency: Option<Duration>,
    /// This game frame: a picture was due while the render thread was busy.
    busy_seen: bool,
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
    pub skipped: u64,
    /// Why pictures were skipped: the render thread was busy when one was
    /// due, a request was still running when the next game frame came,
    /// or it could no longer finish before the next game frame.
    pub skip_busy: u64,
    pub skip_running: u64,
    pub skip_late: u64,
}

/// Leave at least this much of a game frame free: the render thread must
/// be idle again before the next game frame is handed over, or that frame
/// (and every picture after it) comes late.
const MARGIN: Duration = Duration::from_millis(1);
/// Most in-between pictures per game frame (480 fps).
const MAX_PLAN: u32 = 7;
/// Game frames in a row with room for more before more are drawn (fewer
/// are drawn at once): the number shown per game frame stays steady, as an
/// uneven one (60 then 120 then 60) looks like shaking.
const RAISE_AFTER: u32 = 60;

fn ema(old: Option<Duration>, new: Duration) -> Duration {
    match old {
        Some(c) => (c * 7 + new) / 8,
        None => new,
    }
}

impl Inbetween {
    /// A game picture came in and is shown now; `replayable` when the
    /// render thread kept it for in-between frames; `submitted`: when its
    /// drawing was handed over; `fps_cap` the frame rate cap (0 = none).
    pub fn real(&mut self, now: Instant, replayable: bool, submitted: Instant, fps_cap: u32) {
        self.stats.real += 1;
        if replayable {
            self.stats.replayable += 1;
        }
        if self.replayable && self.done < self.plan {
            let n = u64::from(self.plan - self.done);
            self.stats.skipped += n;
            if self.asked_at.is_some() {
                self.stats.skip_running += n;
            } else if self.busy_seen {
                self.stats.skip_busy += n;
            }
        }
        self.busy_seen = false;
        // At most two game frames: one hitch (a load) must not stop
        // in-between frames for long.
        self.latency = Some(ema(self.latency, now.saturating_duration_since(submitted).min(TICK * 2)));
        self.gen += 1;
        self.real_at = Some(now);
        self.submitted = Some(submitted);
        self.replayable = replayable;
        self.done = 0;
        // An answer still on its way belongs to the frame before.
        self.asked_at = None;
        let fit = self.fit(fps_cap);
        if fit < self.plan {
            self.plan = fit;
            self.roomy = 0;
        } else if fit > self.plan {
            self.roomy += 1;
            if self.roomy >= RAISE_AFTER || self.plan == 0 && self.roomy >= RAISE_AFTER / 2 {
                self.plan += 1;
                self.roomy = 0;
            }
        } else {
            self.roomy = 0;
        }
    }

    /// How many in-between pictures fit in a game frame now: each one
    /// shown at an even step between two game pictures, all finished
    /// before the next game frame is handed over, and no more than the
    /// cap allows.
    fn fit(&self, fps_cap: u32) -> u32 {
        let cost = self.cost.unwrap_or(Duration::from_millis(4)).as_secs_f64();
        let lat = self.latency.unwrap_or(TICK).as_secs_f64();
        let t = TICK.as_secs_f64();
        let budget = t - lat - MARGIN.as_secs_f64();
        let by_cap = if fps_cap == 0 { MAX_PLAN } else { (fps_cap / 60).saturating_sub(1).min(MAX_PLAN) };
        (0..=by_cap.min(MAX_PLAN))
            .rev()
            .find(|&n| {
                let n = f64::from(n);
                // The n-th starts no sooner than its slot minus its cost and
                // after the one before it.
                let last_end = (1..=n as u32)
                    .fold(0.0f64, |end, i| (f64::from(i) * t / (n + 1.0)).max(end + cost));
                n == 0.0 || last_end <= budget
            })
            .unwrap_or(0)
    }

    /// A request made with `gen` came back: whether to show its picture.
    /// `took`: how long the replay ran on the render thread.
    pub fn done(&mut self, gen: u64, took: Duration, _now: Instant) -> bool {
        self.cost = Some(ema(self.cost, took.min(TICK * 2)));
        if gen != self.gen {
            self.stats.stale += 1;
            return false;
        }
        self.asked_at = None;
        self.done += 1;
        self.stats.shown += 1;
        true
    }

    /// One line for bug reports.
    pub fn line(&self) -> String {
        let s = self.stats;
        let ms = |d: Option<Duration>| d.map_or("n/a".into(), |c| format!("{:.1} ms", c.as_secs_f32() * 1000.0));
        format!(
            "in-between frames: game frames {} (replayable {}), {} per game frame now, asked {}, shown {}, late {}, skipped {} (render thread busy {}, still drawing {}, too late {}), cost {}, game frame drawn in {}",
            s.real,
            s.replayable,
            self.plan,
            s.asked,
            s.shown,
            s.stale,
            s.skipped,
            s.skip_busy,
            s.skip_running,
            s.skip_late,
            ms(self.cost),
            ms(self.latency),
        )
    }

    /// What to ask for next. `show` is false when in-between frames are not
    /// wanted now (menu open, paused, turned off). `idle`: the render
    /// thread has nothing queued.
    ///
    /// The planned number of in-between pictures per game frame are spaced
    /// evenly between two game pictures (alpha 1/(n+1), 2/(n+1), ...):
    /// each is asked for its cost ahead of its moment, one at a time, only
    /// when the render thread is idle and only when it is finished before
    /// the next game frame is handed over.
    pub fn want(&mut self, show: bool, idle: bool, now: Instant) -> Option<Want> {
        if !show || !self.replayable || self.asked_at.is_some() || self.done >= self.plan {
            return None;
        }
        if !idle {
            // Note when a picture was due (its ask time passed) while busy.
            if let (Some(real_at), Some(cost)) = (self.real_at, Some(self.cost.unwrap_or(Duration::from_millis(4)))) {
                let alpha = (self.done + 1) as f32 / (self.plan + 1) as f32;
                if now + cost >= real_at + TICK.mul_f32(alpha) {
                    self.busy_seen = true;
                }
            }
            return None;
        }
        let (real_at, submitted) = (self.real_at?, self.submitted?);
        let cost = self.cost.unwrap_or(Duration::from_millis(4));
        let slot = self.done + 1;
        let alpha = slot as f32 / (self.plan + 1) as f32;
        let at = real_at + TICK.mul_f32(alpha);
        if now + cost < at {
            // Too early: it would show before its moment.
            return None;
        }
        if now + cost + MARGIN > submitted + TICK {
            // It would hold up the next game frame.
            self.stats.skipped += u64::from(self.plan - self.done);
            self.stats.skip_late += u64::from(self.plan - self.done);
            self.done = self.plan;
            return None;
        }
        self.asked_at = Some(now);
        self.stats.asked += 1;
        Some(Want::Replay(self.gen, alpha))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// Runs `frames` game frames: each handed over at k*TICK, its picture
    /// in `lat` later, replays taking `cost`. Returns the alphas shown in
    /// the last frame and the stats.
    fn run(frames: u32, lat: Duration, cost: Duration, cap: u32) -> (Vec<f32>, Inbetween) {
        let mut b = Inbetween::default();
        let t0 = Instant::now();
        let mut last = Vec::new();
        for f in 0..frames {
            let sub = t0 + TICK * f;
            let arrive = sub + lat;
            b.real(arrive, true, sub, cap);
            last.clear();
            let mut now = arrive;
            let end = sub + TICK;
            while now < end {
                match b.want(true, true, now) {
                    Some(Want::Replay(g, a)) => {
                        now += cost;
                        assert!(now <= end, "replay ran into the next game frame");
                        assert!(b.done(g, cost, now));
                        last.push(a);
                    }
                    None => now += Duration::from_micros(250),
                }
            }
        }
        (last, b)
    }

    #[test]
    fn frames_that_cannot_be_replayed_need_nothing() {
        let mut b = Inbetween::default();
        let t = Instant::now();
        b.real(t, false, t, 0);
        assert_eq!(b.want(true, true, t + ms(8)), None);
    }

    #[test]
    fn cheap_replays_give_a_steady_number_evenly_spaced() {
        // Game frame drawn in 3 ms, replays 2 ms: several fit.
        let (alphas, b) = run(200, ms(3), ms(2), 0);
        let n = alphas.len();
        assert!(n >= 3, "{alphas:?}");
        for (i, a) in alphas.iter().enumerate() {
            assert!((a - (i + 1) as f32 / (n + 1) as f32).abs() < 1e-5);
        }
        assert_eq!(b.plan as usize, n);
    }

    #[test]
    fn slow_frames_get_none_rather_than_late_frames() {
        // Game frame 12 ms on the render thread, replay 7 ms: none fit
        // (12 + 7 > 16.7), so 60 steady, never a late game frame.
        let (alphas, b) = run(200, ms(12), ms(7), 0);
        assert!(alphas.is_empty());
        assert_eq!(b.plan, 0);
    }

    #[test]
    fn ray_tracing_case_gives_one() {
        // 5 ms frame, 6 ms replay: one at alpha 0.5 (120 fps).
        let (alphas, _) = run(200, ms(5), ms(6), 0);
        assert_eq!(alphas, vec![0.5]);
    }

    #[test]
    fn the_cap_limits_the_number() {
        let (alphas, _) = run(200, ms(2), ms(1), 144);
        assert_eq!(alphas.len(), 1);
        let (alphas, _) = run(200, ms(2), ms(1), 60);
        assert!(alphas.is_empty());
    }

    #[test]
    fn fewer_at_once_more_only_after_a_while() {
        let mut b = Inbetween::default();
        let t = Instant::now();
        b.plan = 3;
        b.cost = Some(ms(2));
        b.latency = Some(ms(14));
        b.real(t + ms(14), true, t, 0);
        assert_eq!(b.plan, 0);
        b.latency = Some(ms(2));
        for i in 1..RAISE_AFTER / 2 {
            b.real(t + TICK * i + ms(2), true, t + TICK * i, 0);
            assert_eq!(b.plan, 0, "{i}");
        }
        b.real(t + TICK * 40 + ms(2), true, t + TICK * 40, 0);
        assert_eq!(b.plan, 1);
    }

    #[test]
    fn not_wanted_asks_nothing() {
        let mut b = Inbetween::default();
        let t = Instant::now();
        b.plan = 1;
        b.real(t, true, t, 0);
        assert_eq!(b.want(false, true, t + ms(8)), None);
    }

    #[test]
    fn stale_replies_are_dropped() {
        let mut b = Inbetween::default();
        let t = Instant::now();
        b.plan = 1;
        b.cost = Some(ms(2));
        b.latency = Some(ms(2));
        b.real(t, true, t, 0);
        b.plan = 1;
        let g = b.gen;
        assert!(b.want(true, true, t + ms(7)).is_some());
        b.real(t + ms(16), true, t + ms(14), 0);
        assert!(!b.done(g, ms(2), t + ms(17)));
        assert_eq!(b.stats.stale, 1);
    }
}
