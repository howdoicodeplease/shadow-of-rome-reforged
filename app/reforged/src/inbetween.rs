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
//! Free timing (`Display::free_frames`, the default since Dec 18 2026):
//! like a PC game, frames are not fitted between the game's. The game
//! frame is still shown at once; after it, every frame is drawn for its
//! own moment (`now` + what a frame takes), one after another as fast as
//! the render thread and the GPU allow, and shown as it comes back.
//! Nothing waits for "room" and nothing is dropped because it would not
//! fit before the next game frame: a slow frame only makes the next game
//! frame a little later (it waits for at most one in-between). See
//! `want_free`.
//!
//! Spacing (`set_space`, on unless `SOR_BETWEEN_SPACE=0`, Dec 22 2026):
//! free timing drew each in-between for `now` + its cost and showed it as
//! it came back, so with one in-between a game frame it came 1-3 ms after
//! the game picture and then nothing for 14 ms (library, cell, street with
//! ray tracing: 120 a second that looked like 60). Now the number per game
//! frame is planned (`free_plan`, steady like `plan`) and the k-th is
//! drawn ahead for its even slot, the game picture's moment + k/(n+1) of a
//! tick, and held until then.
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
    /// The newest game frame drawn again at this alpha, to be shown at
    /// the instant given (drawn ahead, held until then).
    Replay(u64, f32, Instant),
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
    /// GPU time of a game frame and of an in-between frame (ms, smoothed;
    /// `sor_render::gpu_frame_ms`).
    gpu: [Option<f32>; 2],
    /// Free timing (`want_free`) on.
    free: bool,
    /// Free timing: when the newest request was made.
    last_ask: Option<Instant>,
    /// Free timing: an in-between starts only when it fits before the
    /// next game frame (`set_budget`; None = no such check, the old way).
    budget: Option<Duration>,
    /// The game frame (`gen`) last counted as having no time (counted once
    /// a game frame).
    no_time_gen: u64,
    /// Free timing: the guard (`set_guard`, `SOR_BETWEEN_GUARD`): an
    /// in-between starts only when the next game picture can still come on
    /// time after it (`guard_fits`), and not while paused by the feedback.
    guard: bool,
    /// Feedback: no in-betweens until then (too many game pictures came
    /// late after one).
    guard_until: Option<Instant>,
    /// The game frame (`gen`) whose in-betweens were last asked for, and
    /// the one last counted as refused by the guard.
    asked_gen: u64,
    guard_gen: u64,
    /// Feedback: whether the game picture after each of the last game
    /// frames with in-betweens came late (newest in bit 0), and how many
    /// of those bits are filled.
    late_bits: u32,
    late_n: u32,
    /// Free timing spacing (`set_space`): in-betweens planned per game
    /// frame, asked for the newest one so far, and game frames in a row
    /// that had room for more.
    space: bool,
    free_plan: Option<u32>,
    free_asked: u32,
    free_roomy: u32,
    /// Game frames since the number last changed, the number that did not hold
    /// (0 = none) and how many game frames with room its next try waits for,
    /// and the last 16 game frames' misses (a bit each).
    free_held: u32,
    free_bad: u32,
    free_wait: u32,
    free_miss: u16,
    /// Retry (`set_retry`): the game frame (`gen`) whose in-betweens the
    /// measured costs last refused, how many game frames in a row they did,
    /// how many must before the costs are measured again (0 = the first
    /// time, `RETRY_FIRST`), and game frames in a row with in-betweens.
    retry: bool,
    refused_gen: u64,
    refused: u32,
    retry_after: u32,
    /// Retries in a row that did not help, and a game frame's GPU time (ms)
    /// at the last one.
    retry_fails: u32,
    retry_gpu: f32,
    ran: u32,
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
    /// Free timing with a budget: game frames whose in-betweens did not
    /// start, as one would have made the next game frame late.
    pub skip_no_time: u64,
    /// The guard: game frames whose in-betweens it refused, and pauses the
    /// feedback took.
    pub skip_guard: u64,
    pub guard_pauses: u64,
    /// Times the costs of an in-between were measured again.
    pub retries: u64,
}

/// The guard's feedback: a game picture after a game frame with
/// in-betweens counts as late past this many ticks since the one before.
const GUARD_LATE: f32 = 1.25;
/// The feedback pauses in-betweens when more than one in this many of the
/// last `GUARD_WINDOW` game frames with in-betweens had a late picture
/// after them (and at least `GUARD_MIN` were seen).
const GUARD_SHARE: u32 = 4;
const GUARD_WINDOW: u32 = 32;
const GUARD_MIN: u32 = 8;
/// How long the feedback pauses in-betweens.
const GUARD_PAUSE: Duration = Duration::from_secs(2);

/// What an in-between costs is only measured while some are drawn. A high
/// value (a load's first ones, their shaders and textures cold) refused all
/// that followed, so nothing lowered it: 60 fps until the next load where
/// 120 fit (area changes on the PC, Dec 22). After this many game frames in
/// a row without one for that reason, the costs are measured again; each
/// time that does not help doubles the wait, up to `RETRY_MOST`.
const RETRY_FIRST: u32 = 30;
const RETRY_MOST: u32 = 960;
/// In-betweens this many game frames in a row: the next wait is short again.
const RETRY_RAN: u32 = 120;
/// Measured again this often without in-betweens staying: they do not fit
/// here, and each try costs late pictures (the path traced arena on the PC,
/// Dec 23: 26 of 47 late ones fell in five short tries). The next try waits
/// until a game frame costs the GPU this share of what it did, or
/// `RETRY_SETTLED` game frames (a minute).
const RETRY_FAILS: u32 = 4;
const RETRY_LIGHTER: f32 = 0.9;
const RETRY_SETTLED: u32 = 3600;
/// Only worth it while an in-between that costs the GPU no more than a game
/// frame (it draws the same scene) comes within this share of a tick.
const RETRY_GPU: f32 = 1.1;

/// Leave at least this much of a game frame free: the render thread must
/// be idle again before the next game frame is handed over, or that frame
/// (and every picture after it) comes late.
const MARGIN: Duration = Duration::from_millis(1);
/// The same for the GPU: a game frame plus its in-between frames must take
/// less GPU time than a game frame lasts, by this much.
const GPU_MARGIN_MS: f32 = 0.4;
/// Most in-between pictures per game frame (540 fps; `SOR_BETWEEN_MOST=4`:
/// 300 fps, the old way). They are drawn ahead and held, but never more than
/// `MOST_AHEAD` before their moment: each finished one that waits is a
/// picture's worth of video memory (sor-render keeps 8).
const MAX_PLAN: u32 = 8;
const MOST_AHEAD: u32 = 4;
/// Game frames in a row with room for more before more are drawn (fewer
/// are drawn at once): the number shown per game frame stays steady, as an
/// uneven one (60 then 120 then 60) looks like shaking.
const RAISE_AFTER: u32 = 60;
/// Free timing (`plan_free`): one more after this many game frames with room.
/// A number lost again before it held for `RAISE_AFTER` waits twice as long
/// for its next try, up to `RAISE_MOST` (the old wait); the numbers below it
/// do not. So a hiccup costs a moment (it was a second for every picture lost:
/// 7 to 1 took 6 s to come back), and one that does not fit is not tried over
/// and over.
const RAISE_FIRST: u32 = 8;
const RAISE_MOST: u32 = 60;
/// From this many a game frame on (240 fps), a game frame that got one fewer
/// than planned leaves the number as it is: one gap of 8 ms is less to see
/// than another spacing from there on. More than `MISSES` of the last 16
/// game frames, and the number goes down.
const MISS_FROM: u32 = 3;
const MISSES: u32 = 3;

/// `MAX_PLAN`, or the lower number set in `SOR_BETWEEN_MOST`.
fn max_plan() -> u32 {
    static MOST: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *MOST.get_or_init(|| std::env::var("SOR_BETWEEN_MOST").ok().and_then(|v| v.trim().parse().ok()).map_or(MAX_PLAN, |n: u32| n.clamp(1, MAX_PLAN)))
}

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
        self.count_refused();
        if self.guard {
            self.guard_feedback(now);
        }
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
        self.plan_free(fit, replayable);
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

    /// As a game picture comes in: whether the game frame before had
    /// in-betweens, or the measured costs refused them; refused often enough,
    /// forgets those costs (`RETRY_FIRST`).
    fn count_refused(&mut self) {
        if self.gen == 0 {
            return;
        }
        if self.asked_gen == self.gen {
            self.refused = 0;
            self.ran += 1;
            if self.ran >= RETRY_RAN {
                self.retry_after = RETRY_FIRST;
                self.retry_fails = 0;
            }
            return;
        }
        if self.refused_gen != self.gen {
            return;
        }
        self.ran = 0;
        self.refused += 1;
        let game = self.gpu[0].unwrap_or(0.0);
        let after = if self.retry_fails < RETRY_FAILS {
            self.retry_after.max(RETRY_FIRST)
        } else if game < self.retry_gpu * RETRY_LIGHTER {
            RETRY_FIRST
        } else {
            RETRY_SETTLED
        };
        if self.retry && self.refused >= after && self.could_fit() {
            self.refused = 0;
            self.retry_fails += 1;
            self.retry_gpu = game;
            self.retry_after = (after * 2).min(RETRY_MOST);
            self.cost = None;
            self.gpu[1] = None;
            self.stats.retries += 1;
            sor_render::forget_between_gpu_ms();
        }
    }

    /// Whether one in-between would fit if it cost no more than a game
    /// frame does now (`RETRY_GPU`).
    fn could_fit(&self) -> bool {
        let t = TICK.as_secs_f32() * 1000.0;
        let lat = self.latency.unwrap_or(TICK).as_secs_f32() * 1000.0;
        let slack = self.budget.unwrap_or(Duration::ZERO).as_secs_f32() * 1000.0;
        let work = match self.gpu {
            [Some(g), Some(b)] => g.min(b),
            [Some(g), None] => g,
            _ => 4.0,
        };
        lat + work + GPU_MARGIN_MS <= t + slack && self.gpu[0].unwrap_or(0.0) + work <= t * RETRY_GPU
    }

    /// Measures the costs again when they refuse every in-between
    /// (`SOR_BETWEEN_RETRY=0` = off, the old way).
    pub fn set_retry(&mut self, on: bool) {
        self.retry = on;
    }

    /// Free timing spacing: the number per game frame for the next one. A
    /// game frame that got fewer than planned lowers it at once (from
    /// `MISS_FROM` on, one fewer now and then does not); one more after
    /// `RAISE_FIRST` game frames in a row with room (`fit`), later when the
    /// last raise did not hold, so the spacing stays steady.
    fn plan_free(&mut self, fit: u32, replayable: bool) {
        let got = std::mem::take(&mut self.free_asked);
        if !replayable {
            return;
        }
        let Some(p) = self.free_plan else {
            self.free_plan = Some(fit.max(1));
            return;
        };
        self.free_held = self.free_held.saturating_add(1);
        self.free_miss = self.free_miss << 1 | u16::from(got < p);
        if self.free_held >= RAISE_AFTER && p >= self.free_bad {
            self.free_bad = 0;
            self.free_wait = RAISE_FIRST;
        }
        let one_missed = p >= MISS_FROM && got + 1 == p && self.free_miss.count_ones() <= MISSES;
        if got < p && !one_missed {
            // (None at all: something else held them up, not the number.)
            if got > 0 && self.free_held < RAISE_AFTER {
                self.free_bad = p;
                self.free_wait = (self.free_wait.max(RAISE_FIRST) * 2).min(RAISE_MOST);
            }
            self.free_plan = Some(got.max(1));
        } else if fit > p {
            self.free_roomy += 1;
            let wait = if self.free_bad > 0 && p + 1 >= self.free_bad { self.free_wait } else { RAISE_FIRST };
            if self.free_roomy < wait {
                return;
            }
            self.free_plan = Some(p + 1);
        } else {
            self.free_roomy = 0;
            return;
        }
        self.free_roomy = 0;
        self.free_held = 0;
        self.free_miss = 0;
    }

    /// Free timing: space the in-betweens evenly in the game frame (see the
    /// module notes; `SOR_BETWEEN_SPACE=0` = off, the old way).
    pub fn set_space(&mut self, on: bool) {
        self.space = on;
    }

    /// Free timing on or off (`want_free`; off: `want`).
    pub fn set_free(&mut self, on: bool) {
        self.free = on;
    }

    /// The game pictures come in so far: a request's `gen`.
    /// A replay's smoothed cost on the render thread, ms (4 until measured).
    pub fn cost_ms(&self) -> f32 {
        self.cost.map_or(4.0, |c| c.as_secs_f32() * 1000.0)
    }

    pub fn gen(&self) -> u64 {
        self.gen
    }

    /// Free timing: the moment the newest game picture (alpha 0) is shown:
    /// when it was handed over plus how long game pictures take.
    fn anchor(&self) -> Option<Instant> {
        Some(self.submitted? + self.latency.unwrap_or(TICK))
    }

    /// Free timing: what to ask for next. As soon as the render thread is
    /// idle, the next frame, drawn for the moment it will be done
    /// (`now` + a replay's cost) and shown as it comes back; only the GPU
    /// (game frames and in-betweens must not take more GPU time than the
    /// game's 60 a second leave, or the GPU falls further behind every
    /// frame) and the frame rate cap space them out.
    pub fn want_free(&mut self, show: bool, idle: bool, now: Instant, fps_cap: u32) -> Option<Want> {
        if !show || !self.replayable || self.asked_at.is_some() || !idle {
            return None;
        }
        let anchor = self.anchor()?;
        let cost = self.cost.unwrap_or(Duration::from_millis(4));
        if let Some(last) = self.last_ask {
            if now < last + self.free_interval(fps_cap) {
                return None;
            }
        }
        if let Some(slack) = self.budget {
            if !self.fits(now, cost, slack) {
                self.refused_gen = self.gen;
                if self.no_time_gen != self.gen {
                    self.no_time_gen = self.gen;
                    self.stats.skip_no_time += 1;
                }
                return None;
            }
        }
        let paused = self.guard_until.is_some_and(|u| now < u);
        if self.guard && (paused || !self.guard_fits(cost)) {
            if !paused {
                self.refused_gen = self.gen;
            }
            if self.guard_gen != self.gen {
                self.guard_gen = self.gen;
                self.stats.skip_guard += 1;
            }
            return None;
        }
        let mut at = now + cost;
        if self.space {
            // The next even slot of this game frame, drawn ahead and held.
            let n = self.free_plan.unwrap_or(1).max(1);
            let k = self.free_asked + 1;
            if k > n {
                return None;
            }
            let slot = TICK / (n + 1);
            at = at.max(anchor + slot * k);
            if at > now + cost + slot * MOST_AHEAD {
                return None;
            }
        }
        let alpha = at.saturating_duration_since(anchor).as_secs_f32() / TICK.as_secs_f32();
        // Within half a replay of the next game frame's moment its own
        // picture comes instead.
        if at < anchor || alpha >= 1.0 - 0.5 * cost.as_secs_f32() / TICK.as_secs_f32() {
            return None;
        }
        self.asked_at = Some(now);
        self.last_ask = Some(now);
        self.asked_gen = self.gen;
        self.free_asked += 1;
        self.stats.asked += 1;
        Some(Want::Replay(self.gen, alpha.clamp(0.0, 1.0), at))
    }

    /// The guard: whether the next game picture still comes on time after
    /// one more in-between. A game picture takes `latency` from hand-over
    /// to screen; an in-between's work (its GPU time, or its render thread
    /// time when that is unknown or longer) lands in front of the next one.
    /// In the arena with path tracing at 4K (game frame drawn in ~16 ms,
    /// in-between ~6 ms) none fit: each made the next game picture ~8 ms
    /// late and the one after ~8 ms early, 25 / 9 ms judder with no extra
    /// pictures (run18, Dec 22). In town (drawn in ~8 ms) they still run.
    ///
    /// The same slack as the budget (`set_budget`, 3 ms) is allowed: with
    /// the pictures shown during the game's step (show-in-sim-v1) the
    /// burning street (drawn in 10.3 ms, in-betweens 7 ms) runs them
    /// without late game pictures; the feedback catches the rest.
    fn guard_fits(&self, cost: Duration) -> bool {
        let lat = self.latency.unwrap_or(TICK).as_secs_f32() * 1000.0;
        let gpu = self.gpu[1].filter(|b| *b > 0.0).unwrap_or(0.0);
        let work = gpu.max(cost.as_secs_f32() * 1000.0);
        let slack = self.budget.unwrap_or(Duration::ZERO).as_secs_f32() * 1000.0;
        lat + work + GPU_MARGIN_MS <= TICK.as_secs_f32() * 1000.0 + slack
    }

    /// The guard's feedback, as game picture `now` comes in: when the game
    /// frame before had in-betweens, notes whether this picture came late;
    /// with too many late ones, pauses in-betweens for `GUARD_PAUSE`.
    fn guard_feedback(&mut self, now: Instant) {
        let Some(prev) = self.real_at else { return };
        if self.gen == 0 || self.asked_gen != self.gen {
            return;
        }
        let late = now.saturating_duration_since(prev) > TICK.mul_f32(GUARD_LATE);
        let mask = (1u32 << GUARD_WINDOW.min(31)) - 1;
        self.late_bits = ((self.late_bits << 1) | late as u32) & mask;
        self.late_n = (self.late_n + 1).min(GUARD_WINDOW.min(31));
        if self.late_n >= GUARD_MIN && self.late_bits.count_ones() * GUARD_SHARE > self.late_n {
            self.guard_until = Some(now + GUARD_PAUSE);
            self.late_bits = 0;
            self.late_n = 0;
            self.stats.guard_pauses += 1;
        }
    }

    /// Free timing: the guard on or off (`guard_fits`, feedback).
    pub fn set_guard(&mut self, on: bool) {
        self.guard = on;
    }

    /// Free timing with a budget (`SOR_BETWEEN_BUDGET`): an in-between is
    /// started only when it does not hold up the next game frame: on the
    /// render thread it is done (`now` + its smoothed cost + `MARGIN`)
    /// by the next game frame's hand-over (the newest one's + a tick) plus
    /// `slack`, and on the GPU a game frame and one in-between take less
    /// than a tick. With ray tracing at 4K in the arena (game frame 10 ms of
    /// GPU, in-between 10 ms, render thread busy 16 ms a game frame) none
    /// fit: each one only made the next game frame late. With spare GPU
    /// and a fast render thread they run as before.
    fn fits(&self, now: Instant, cost: Duration, slack: Duration) -> bool {
        let Some(submitted) = self.submitted else { return true };
        let by_cpu = now + cost + MARGIN <= submitted + TICK + slack;
        let by_gpu = match self.gpu {
            [Some(g), Some(b)] if b > 0.0 => {
                g + b + self.gpu_margin() <= TICK.as_secs_f32() * 1000.0
            }
            _ => true,
        };
        by_cpu && by_gpu
    }

    /// Free timing: an in-between must fit before the next game frame,
    /// with `slack` of lateness allowed (None: no check, the old way).
    pub fn set_budget(&mut self, slack: Option<Duration>) {
        self.budget = slack;
    }

    /// The GPU time to leave free: running in-betweens may use the margin up,
    /// so a cost near the limit does not switch them on and off.
    fn gpu_margin(&self) -> f32 {
        if self.retry && self.ran > 0 { 0.0 } else { GPU_MARGIN_MS }
    }

    /// Free timing: least time between two requests. The GPU has a game
    /// frame (`gpu[0]` ms) every TICK; in-betweens (`gpu[1]` ms each) get
    /// what is left of it.
    fn free_interval(&self, fps_cap: u32) -> Duration {
        let t = TICK.as_secs_f32() * 1000.0;
        let by_gpu = match self.gpu {
            [Some(g), Some(b)] if b > 0.0 => {
                let left = t - self.gpu_margin() - g;
                if left <= 0.0 {
                    TICK
                } else {
                    Duration::from_secs_f32((b * t / left).min(t) / 1000.0)
                }
            }
            _ => Duration::ZERO,
        };
        let by_cap = if fps_cap == 0 { Duration::ZERO } else { Duration::from_secs_f64(1.0 / f64::from(fps_cap)) };
        by_gpu.max(by_cap)
    }

    /// The GPU time of a game frame and of an in-between frame (ms), when
    /// measured: the number per game frame is also limited by the GPU.
    pub fn set_gpu(&mut self, ms: [Option<f32>; 2]) {
        self.gpu = ms;
    }

    /// How many in-between pictures fit in a game frame now. They are drawn
    /// one after another as soon as the game picture is in (each held until
    /// its moment), so the render thread needs `n * cost` before the next
    /// game frame is handed over, and the GPU `game + n * in-between` per
    /// game frame; no more than the cap allows.
    fn fit(&self, fps_cap: u32) -> u32 {
        let most = max_plan();
        let cost = self.cost.unwrap_or(Duration::from_millis(4)).as_secs_f64().max(1e-4);
        let lat = self.latency.unwrap_or(TICK).as_secs_f64();
        let t = TICK.as_secs_f64();
        let budget = t - lat - MARGIN.as_secs_f64();
        let by_cpu = if budget <= 0.0 { 0 } else { (budget / cost).floor() as u32 };
        let by_gpu = match self.gpu {
            [Some(g), Some(b)] if b > 0.0 => ((t as f32 * 1000.0 - GPU_MARGIN_MS - g) / b).floor().max(0.0) as u32,
            _ => most,
        };
        let by_cap = if fps_cap == 0 { most } else { (fps_cap / 60).saturating_sub(1) };
        by_cpu.min(by_gpu).min(by_cap).min(most)
    }

    /// A request made with `gen` came back: whether to show its picture.
    /// `took`: how long the replay ran on the render thread.
    pub fn done(&mut self, gen: u64, took: Duration, _now: Instant) -> bool {
        self.cost = Some(ema(self.cost, took.min(TICK * 2)));
        if self.free {
            // Shown in order of the moment drawn, whichever game frame it
            // belongs to (the caller drops one older than what is shown).
            if gen == self.gen {
                self.asked_at = None;
            }
            self.stats.shown += 1;
            return true;
        }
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
        let gpu = |g: Option<f32>| g.map_or("n/a".into(), |g| format!("{g:.1} ms"));
        format!(
            "in-between frames ({}): game frames {} (replayable {}), {} per game frame now, asked {}, shown {}, late {}, skipped {} (render thread busy {}, still drawing {}, too late {}), game frames without in-betweens (no time) {}, refused by the guard {}, guard pauses {}, costs measured again {}, cost {}, game frame drawn in {}, GPU game {} in-between {}",
            if self.free { "free timing" } else { "fit timing" },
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
            s.skip_no_time,
            s.skip_guard,
            s.guard_pauses,
            s.retries,
            ms(self.cost),
            ms(self.latency),
            gpu(self.gpu[0]),
            gpu(self.gpu[1]),
        )
    }

    /// What to ask for next. `show` is false when in-between frames are not
    /// wanted now (menu open, paused, turned off). `idle`: the render
    /// thread has nothing queued.
    ///
    /// The planned number of in-between pictures per game frame are spaced
    /// evenly between two game pictures (alpha 1/(n+1), 2/(n+1), ...) in
    /// time. They are asked for one at a time as soon as the render thread
    /// is idle (drawn ahead, shown at their moment), and only while they
    /// finish before the next game frame is handed over.
    pub fn want(&mut self, show: bool, idle: bool, now: Instant) -> Option<Want> {
        if show && self.replayable && self.plan == 0 {
            self.refused_gen = self.gen;
        }
        if !show || !self.replayable || self.asked_at.is_some() || self.done >= self.plan {
            return None;
        }
        let (real_at, submitted) = (self.real_at?, self.submitted?);
        let cost = self.cost.unwrap_or(Duration::from_millis(4));
        if !idle {
            if now + cost + MARGIN > submitted + TICK {
                self.busy_seen = true;
            }
            return None;
        }
        if now + cost + MARGIN > submitted + TICK {
            // It would hold up the next game frame.
            self.stats.skipped += u64::from(self.plan - self.done);
            self.stats.skip_late += u64::from(self.plan - self.done);
            self.done = self.plan;
            return None;
        }
        let slot = self.done + 1;
        let alpha = slot as f32 / (self.plan + 1) as f32;
        self.asked_at = Some(now);
        self.asked_gen = self.gen;
        self.stats.asked += 1;
        Some(Want::Replay(self.gen, alpha, real_at + TICK.mul_f32(alpha)))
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
                    Some(Want::Replay(g, a, _)) => {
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

    /// Free timing: game frames handed over every TICK (or once a running
    /// replay is done), the render thread busy `lat` with each, replays
    /// taking `cost`. Returns (moment shown, game frame + alpha) of every
    /// picture.
    fn run_free(frames: u32, lat: Duration, cost: Duration, gpu: [Option<f32>; 2]) -> Vec<(Instant, f64)> {
        run_free_budget(frames, lat, cost, gpu, None).0
    }

    /// `run_free` with a budget (`set_budget`); also the scheduler.
    fn run_free_budget(frames: u32, lat: Duration, cost: Duration, gpu: [Option<f32>; 2], budget: Option<Duration>) -> (Vec<(Instant, f64)>, Inbetween) {
        run_free_with(Inbetween::default(), frames, lat, cost, gpu, budget)
    }

    fn run_free_with(mut b: Inbetween, frames: u32, lat: Duration, cost: Duration, gpu: [Option<f32>; 2], budget: Option<Duration>) -> (Vec<(Instant, f64)>, Inbetween) {
        b.set_free(true);
        b.set_gpu(gpu);
        b.set_budget(budget);
        let t0 = Instant::now();
        let mut shown = Vec::new();
        let mut now = t0;
        let mut busy_until = t0;
        let mut next_tick = 0u32;
        let end = t0 + TICK * frames;
        while now < end {
            if now >= t0 + TICK * next_tick && now >= busy_until {
                // The game frame waits for a running replay.
                let sub = now;
                busy_until = now + lat;
                now = busy_until;
                b.real(now, true, sub, 0);
                shown.push((now, b.gen() as f64));
                next_tick += 1;
                continue;
            }
            match b.want_free(true, now >= busy_until, now, 0) {
                Some(Want::Replay(g, a, _)) => {
                    now += cost;
                    busy_until = now;
                    assert!(b.done(g, cost, now));
                    shown.push((now, g as f64 + f64::from(a)));
                }
                None => now += Duration::from_micros(100),
            }
        }
        (shown, b)
    }

    /// One main loop, as in the game: every TICK the game runs for `sim`
    /// (the loop waits for it), then its picture is handed over and drawn
    /// in `lat`; replays take `cost`. `show_in_sim`: finished pictures are
    /// taken and in-betweens asked for during `sim` too. Returns the
    /// moments pictures were shown, in ms, and the scheduler.
    fn run_loop(frames: u32, sim: Duration, lat: Duration, cost: Duration, show_in_sim: bool) -> (Vec<f32>, Inbetween) {
        let mut b = Inbetween::default();
        b.set_free(true);
        b.set_budget(Some(ms(3)));
        let t0 = Instant::now();
        let step = Duration::from_micros(100);
        let (mut shown, mut now, mut next_tick) = (Vec::new(), t0, t0);
        // Jobs of the render thread, in order: done at, and a game frame's
        // hand-over or an in-between's `gen`.
        let mut jobs: std::collections::VecDeque<(Instant, Result<Instant, u64>)> = Default::default();
        let mut sim_end: Option<Instant> = None;
        while now < t0 + TICK * frames {
            if sim_end.is_none() && now >= next_tick {
                sim_end = Some(now + sim);
                next_tick += TICK;
            }
            if sim_end.is_some_and(|e| now >= e) {
                sim_end = None;
                let from = jobs.back().map_or(now, |j| j.0.max(now));
                jobs.push_back((from + lat, Ok(now)));
            }
            if sim_end.is_none() || show_in_sim {
                while jobs.front().is_some_and(|j| j.0 <= now) {
                    match jobs.pop_front().expect("job").1 {
                        Ok(submitted) => b.real(now, true, submitted, 0),
                        Err(gen) => assert!(b.done(gen, cost, now)),
                    }
                    shown.push((now - t0).as_secs_f32() * 1000.0);
                }
                if let Some(Want::Replay(g, _, _)) = b.want_free(true, jobs.is_empty(), now, 0) {
                    jobs.push_back((now + cost, Err(g)));
                }
            }
            now += step;
        }
        (shown, b)
    }

    #[test]
    fn pictures_shown_during_the_game_leave_room_for_in_betweens() {
        // Burning street, Dec 22: the game 7.7 ms, its picture 10.3 ms,
        // replays 7 ms. Together over a tick: the picture always came while
        // the loop waited for the game, and no in-between ever started.
        let (sim, lat, cost) = (Duration::from_micros(7700), Duration::from_micros(10300), ms(7));
        let (old, b) = run_loop(200, sim, lat, cost, false);
        assert_eq!(b.stats.shown, 0);
        assert!((old.len() as i32 - 200).abs() <= 3, "{}", old.len());
        let (new, b) = run_loop(200, sim, lat, cost, true);
        assert!(b.stats.shown > 130, "{}", b.stats.shown);
        let worst = |v: &[f32]| v[20..].windows(2).map(|w| w[1] - w[0]).fold(0.0f32, f32::max);
        assert!(worst(&old) > 16.0 && worst(&new) < 16.0, "{} {}", worst(&old), worst(&new));
        // Town: the two fit in a tick; nothing gets worse.
        let (sim, lat, cost) = (Duration::from_micros(4800), Duration::from_micros(7300), Duration::from_micros(6800));
        let (old, _) = run_loop(200, sim, lat, cost, false);
        let (new, _) = run_loop(200, sim, lat, cost, true);
        assert!(new.len() + 3 >= old.len(), "{} {}", new.len(), old.len());
        assert!(worst(&new) <= worst(&old) + 0.5, "{} {}", worst(&new), worst(&old));
    }

    #[test]
    fn budget_skips_in_betweens_that_would_make_the_next_game_frame_late() {
        // Arena, ray tracing at 4K: 16 ms game frame on the render thread,
        // 10 ms in-betweens, 10 + 10 ms of GPU: none fit, none start.
        let (shown, b) = run_free_budget(120, ms(16), ms(10), [Some(10.0), Some(10.0)], Some(ms(3)));
        assert_eq!(shown.iter().filter(|(_, k)| k.fract() != 0.0).count(), 0);
        assert!(b.stats.skip_no_time > 100, "{}", b.stats.skip_no_time);
        // Without the budget they ran (and held up the game frames).
        let (shown, _) = run_free_budget(120, ms(16), ms(10), [Some(10.0), Some(10.0)], None);
        assert!(shown.iter().any(|(_, k)| k.fract() != 0.0));
        // Spare GPU and a fast render thread: as many as before.
        let with = run_free_budget(120, ms(3), ms(2), [Some(4.0), Some(2.0)], Some(ms(3))).0.len();
        let without = run_free_budget(120, ms(3), ms(2), [Some(4.0), Some(2.0)], None).0.len();
        assert!(with + 120 >= without, "{with} vs {without}");
    }

    /// `run_free_budget` with the guard on.
    fn run_free_guard(frames: u32, lat: Duration, cost: Duration, gpu: [Option<f32>; 2]) -> (Vec<(Instant, f64)>, Inbetween) {
        let mut b = Inbetween::default();
        b.set_guard(true);
        run_free_with(b, frames, lat, cost, gpu, Some(ms(3)))
    }

    #[test]
    fn guard_skips_in_betweens_when_the_next_game_picture_would_come_late() {
        // Arena-like: game picture 12 ms after hand-over, in-between 4 ms
        // on the render thread and 8 ms of GPU, game frame 8 ms of GPU.
        // The budget lets them through (render thread done in time, 16 ms
        // of GPU a tick); the guard does not (12 + 8 ms is past a tick
        // and its slack). (run18's arena: drawn in 15.8, ~6 ms of GPU.)
        let gpu = [Some(8.0), Some(8.0)];
        let (shown, _) = run_free_budget(120, ms(12), ms(4), gpu, Some(ms(3)));
        let mut b = Inbetween::default();
        b.set_budget(Some(ms(3)));
        b.latency = Some(Duration::from_micros(15_800));
        b.set_gpu(gpu);
        assert!(!b.guard_fits(ms(4)), "15.8 + 6 ms is past a tick and the slack");
        // Burning street with show-in-sim (drawn in 10.3 ms, 7 ms
        // in-betweens): within the slack, they run.
        b.latency = Some(Duration::from_micros(10_300));
        b.set_gpu([None, None]);
        assert!(b.guard_fits(ms(7)));
        let before = shown.iter().filter(|(_, k)| k.fract() != 0.0).count();
        let (shown, g) = run_free_guard(120, ms(12), ms(4), gpu);
        let after = shown.iter().filter(|(_, k)| k.fract() != 0.0).count();
        assert!(before > 0, "the budget alone let some through");
        assert_eq!(after, 0, "the guard lets none through");
        assert!(g.stats.skip_guard > 100, "{}", g.stats.skip_guard);
        // Town: drawn in 8 ms, in-between 3 ms of GPU: they still run.
        let (shown, g) = run_free_guard(120, ms(5), ms(3), [Some(4.0), Some(3.0)]);
        assert!(shown.iter().filter(|(_, k)| k.fract() != 0.0).count() > 60, "{:?}", g.stats);
    }

    #[test]
    fn guard_pauses_when_game_pictures_keep_coming_late() {
        let mut b = Inbetween::default();
        b.set_free(true);
        b.set_guard(true);
        b.set_gpu([Some(4.0), Some(2.0)]);
        let t0 = Instant::now();
        let mut at = t0;
        let mut asked = 0;
        // Each game frame with an in-between is followed by a picture 8 ms
        // late (estimates said it fits, the GPU says otherwise).
        for f in 0..40u32 {
            let late = if b.asked_gen == b.gen && b.gen > 0 { ms(8) } else { Duration::ZERO };
            at += TICK + late;
            b.real(at, true, at - ms(3), 0);
            if let Some(Want::Replay(g, _, _)) = b.want_free(true, true, at + ms(4), 0) {
                asked += 1;
                assert!(b.done(g, ms(2), at + ms(6)));
            }
            let _ = f;
        }
        assert!(b.stats.guard_pauses >= 1, "{:?}", b.stats);
        assert!(asked < 40, "paused: {asked}");
        assert!(b.stats.skip_guard > 0);
        // After the pause they come back.
        let later = at + GUARD_PAUSE + ms(20);
        b.real(later, true, later - ms(3), 0);
        assert!(b.want_free(true, true, later + ms(4), 0).is_some());
    }

    #[test]
    fn free_timing_draws_as_many_as_the_render_thread_allows() {
        // 3 ms game frame, 2 ms replay: about (16.7 - 3) / 2 = 6 more a
        // game frame, in order, each nearer its moment than a game frame.
        let shown = run_free(120, ms(3), ms(2), [None, None]);
        let last: Vec<_> = shown.iter().filter(|(_, k)| *k >= 60.0 && *k < 110.0).collect();
        let per = last.len() as f64 / 50.0;
        assert!(per >= 5.0, "{per} frames per game frame");
        for w in shown.windows(2) {
            assert!(w[1].1 >= w[0].1, "went back: {w:?}");
        }
    }

    /// Every number planned, game frame by game frame, when each frame gets
    /// what `got` says of it.
    fn plans(b: &mut Inbetween, frames: u32, got: impl Fn(u32, u32) -> u32) -> Vec<u32> {
        (0..frames)
            .map(|i| {
                let p = b.free_plan.unwrap_or(0);
                b.free_asked = got(i, p);
                b.plan_free(8, true);
                b.free_plan.expect("planned")
            })
            .collect()
    }

    #[test]
    fn one_hiccup_does_not_cost_seconds_of_pictures() {
        let mut b = Inbetween { free_plan: Some(8), ..Default::default() };
        plans(&mut b, 100, |_, p| p);
        let p = plans(&mut b, 80, |i, p| if i == 5 { 2 } else { p });
        assert_eq!(p[5], 2);
        // Back within a second, one by one.
        assert_eq!(p[5 + 6 * RAISE_FIRST as usize], 8, "{p:?}");
    }

    #[test]
    fn a_number_that_keeps_failing_comes_back_slowly() {
        let mut b = Inbetween { free_plan: Some(8), ..Default::default() };
        plans(&mut b, 100, |_, p| p);
        // From here on only four a game frame are ever drawn.
        let p = plans(&mut b, 1200, |_, p| p.min(4));
        let high = p[300..].iter().filter(|p| **p > 4).count();
        assert!(high <= 60, "{high} of 900 planned too many: {p:?}");
    }

    #[test]
    fn a_single_miss_leaves_a_high_number_alone() {
        let mut b = Inbetween { free_plan: Some(6), ..Default::default() };
        let p = plans(&mut b, 20, |i, p| if i == 0 { p - 1 } else { p.min(6) });
        assert_eq!(p[0], 6);
        // Two a game frame: a miss halves the rate, so it goes at once.
        let mut b = Inbetween { free_plan: Some(2), ..Default::default() };
        assert_eq!(plans(&mut b, 1, |_, p| p - 1), [1]);
    }

    #[test]
    fn eight_a_game_frame_are_never_drawn_far_ahead() {
        let mut b = Inbetween { free_plan: Some(8), ..Default::default() };
        b.set_free(true);
        b.set_space(true);
        let t0 = Instant::now();
        b.latency = Some(ms(1));
        b.cost = Some(Duration::from_micros(300));
        b.real(t0 + ms(1), true, t0, 0);
        b.free_plan = Some(8);
        let (mut now, mut n) = (t0 + ms(1), 0);
        while now < t0 + TICK {
            if let Some(Want::Replay(g, _, at)) = b.want_free(true, true, now, 0) {
                assert!(at <= now + Duration::from_micros(300) + TICK / 9 * MOST_AHEAD);
                now += Duration::from_micros(300);
                b.done(g, Duration::from_micros(300), now);
                n += 1;
            }
            now += Duration::from_micros(100);
        }
        assert_eq!(n, 8);
    }

    /// Free timing with spacing: like `run_free_with`, but each picture is
    /// shown at the moment it was drawn for (held until then), as the game
    /// does. Returns the moments shown.
    fn run_free_spaced(frames: u32, lat: Duration, cost: Duration, space: bool) -> Vec<Instant> {
        let mut b = Inbetween::default();
        b.set_free(true);
        b.set_space(space);
        let t0 = Instant::now();
        let mut shown = Vec::new();
        let mut now = t0;
        let mut busy_until = t0;
        let mut next_tick = 0u32;
        let end = t0 + TICK * frames;
        while now < end {
            if now >= t0 + TICK * next_tick && now >= busy_until {
                let sub = now;
                busy_until = now + lat;
                now = busy_until;
                b.real(now, true, sub, 0);
                shown.push(now);
                next_tick += 1;
                continue;
            }
            match b.want_free(true, now >= busy_until, now, 0) {
                Some(Want::Replay(g, _, at)) => {
                    let done = now + cost;
                    busy_until = done;
                    assert!(b.done(g, cost, done));
                    shown.push(at.max(done));
                }
                None => now += Duration::from_micros(100),
            }
        }
        shown.sort();
        shown
    }

    /// Library with ray tracing (game frame drawn in ~11 ms, replays ~2 ms):
    /// without spacing each in-between came right behind its game picture
    /// (2 ms, then 15); spaced, the pictures come evenly.
    #[test]
    fn spaced_in_betweens_come_evenly() {
        let gaps = |s: &[Instant]| -> Vec<f32> { s.windows(2).map(|w| (w[1] - w[0]).as_secs_f32() * 1000.0).collect() };
        let old = gaps(&run_free_spaced(240, ms(11), ms(2), false)[200..]);
        assert!(old.iter().any(|g| *g < 3.0), "the old way bunched: {old:?}");
        let new = gaps(&run_free_spaced(240, ms(11), ms(2), true)[200..]);
        let (lo, hi) = new.iter().fold((f32::MAX, 0.0f32), |(l, h), g| (l.min(*g), h.max(*g)));
        assert!(hi - lo < 1.0 && lo > 4.0, "spaced gaps {lo:.2}..{hi:.2} ms: {new:?}");
    }

    /// One fits (game frame drawn in 13 ms): it goes to mid-tick.
    #[test]
    fn one_in_between_goes_to_mid_tick() {
        let s = run_free_spaced(240, ms(13), ms(2), true);
        let gaps: Vec<f32> = s[200..].windows(2).map(|w| (w[1] - w[0]).as_secs_f32() * 1000.0).collect();
        assert!(gaps.iter().all(|g| (g - TICK.as_secs_f32() * 500.0).abs() < 0.6), "{gaps:?}");
    }

    #[test]
    fn free_timing_never_waits_for_a_fit() {
        // 12 ms game frame, 7 ms replay: the fit way draws none; free
        // timing still draws some (the game frame waits for them).
        let shown = run_free(120, ms(12), ms(7), [None, None]);
        let replays = shown.iter().filter(|(_, k)| k.fract() != 0.0).count();
        assert!(replays > 30, "{replays}");
    }

    #[test]
    fn free_timing_leaves_the_gpu_its_game_frames() {
        let mut b = Inbetween::default();
        b.set_gpu([Some(8.0), Some(4.0)]);
        // 16.67 - 0.4 - 8 = 8.27 ms left a game frame: one 4 ms replay
        // every ~8 ms.
        let i = b.free_interval(0).as_secs_f32() * 1000.0;
        assert!((7.5..8.5).contains(&i), "{i}");
        b.set_gpu([Some(17.0), Some(4.0)]);
        assert_eq!(b.free_interval(0), TICK);
        b.set_gpu([None, None]);
        assert_eq!(b.free_interval(240), Duration::from_secs_f64(1.0 / 240.0));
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
    fn the_gpu_limits_the_number() {
        let mut b = Inbetween::default();
        let t = Instant::now();
        b.cost = Some(ms(1));
        b.latency = Some(ms(2));
        // 8.5 ms game frame + 8 ms in-betweens on the GPU: none fit.
        b.set_gpu([Some(8.5), Some(8.0)]);
        assert_eq!(b.fit(0), 0);
        // 4 + 3 ms: four (16 ms).
        b.set_gpu([Some(4.0), Some(3.0)]);
        assert_eq!(b.fit(0), 4);
        let _ = t;
    }

    #[test]
    fn drawn_ahead_and_shown_at_their_moment() {
        let mut b = Inbetween::default();
        let t = Instant::now();
        b.plan = 3;
        b.cost = Some(ms(1));
        b.latency = Some(ms(2));
        b.real(t + ms(2), true, t, 0);
        b.plan = 3;
        let Some(Want::Replay(g, a, at)) = b.want(true, true, t + ms(2)) else { panic!() };
        assert_eq!(a, 0.25);
        assert_eq!(at, t + ms(2) + TICK.mul_f32(0.25));
        assert!(b.done(g, ms(1), t + ms(3)));
        // The next one is asked at once, not at its moment.
        assert!(matches!(b.want(true, true, t + ms(3)), Some(Want::Replay(_, a2, _)) if a2 == 0.5));
    }

    /// The game frame 8 ms of GPU, in-betweens really 7, but measured at
    /// 17.5 in a load. Returns the game frames (of `frames`) that had one.
    fn run_stale(retry: bool, frames: u32, game: f32, real: f32) -> (Vec<u32>, Inbetween) {
        let mut b = Inbetween::default();
        b.set_free(true);
        b.set_guard(true);
        b.set_space(true);
        b.set_retry(retry);
        b.set_budget(Some(ms(3)));
        let mut measured = Some(17.5);
        let t0 = Instant::now();
        let mut with = Vec::new();
        for f in 0..frames {
            let sub = t0 + TICK * f;
            b.set_gpu([Some(game), measured]);
            b.real(sub + ms(9), true, sub, 0);
            measured = b.gpu[1];
            if let Some(Want::Replay(g, _, _)) = b.want_free(true, true, sub + ms(9), 0) {
                with.push(f);
                assert!(b.done(g, ms(2), sub + ms(11)));
                measured = Some(measured.map_or(real, |o| (o * 3.0 + real) / 4.0));
            }
        }
        (with, b)
    }

    #[test]
    fn a_cost_measured_in_a_load_does_not_stop_in_betweens_for_good() {
        // Dec 22, area 042: none in 8 s, until the next load.
        let (old, _) = run_stale(false, 600, 8.0, 7.0);
        assert!(old.is_empty(), "{old:?}");
        let (new, b) = run_stale(true, 600, 8.0, 7.0);
        assert!(new[0] <= RETRY_FIRST + 1, "back within half a second: {}", new[0]);
        assert_eq!(new.len() as u32, 600 - new[0], "and they stay");
        assert_eq!(b.stats.retries, 1);
    }

    #[test]
    fn in_betweens_that_do_not_fit_are_tried_ever_less_often() {
        // 9 + 8.5 ms never fits: a few tries, further and further apart.
        let (tried, b) = run_stale(true, 3600, 9.0, 8.5);
        assert!(b.stats.retries >= 3 && b.stats.retries <= 7, "{}", b.stats.retries);
        assert!(tried.len() <= 14, "{tried:?}");
        // A game frame that alone leaves too little: never tried (the arena
        // with path tracing, 10.5 ms).
        let (tried, b) = run_stale(true, 3600, 10.5, 6.5);
        assert_eq!((tried.len(), b.stats.retries), (0, 0));
    }

    #[test]
    fn tries_stop_where_in_betweens_do_not_fit_and_return_when_it_gets_lighter() {
        // The path traced arena: 9 + 8.5 ms, a minute.
        let (tried, mut b) = run_stale(true, 3600, 9.0, 8.5);
        assert_eq!(b.stats.retries, u64::from(RETRY_FAILS));
        assert!(tried.iter().all(|f| *f < 600), "{tried:?}");
        // The camera turns away from the crowd: 7 + 6.5 ms fits.
        let (t0, mut measured, mut with) = (b.submitted.unwrap(), b.gpu[1], 0);
        for f in 1..=300 {
            let sub = t0 + TICK * f;
            b.set_gpu([Some(7.0), measured]);
            b.real(sub + ms(9), true, sub, 0);
            measured = b.gpu[1];
            if let Some(Want::Replay(g, _, _)) = b.want_free(true, true, sub + ms(9), 0) {
                with += 1;
                assert!(b.done(g, ms(2), sub + ms(11)));
                measured = Some(measured.map_or(6.5, |o| (o * 3.0 + 6.5) / 4.0));
            }
        }
        assert!(with >= 300 - RETRY_FIRST - 1, "{with}");
    }

    #[test]
    fn a_cost_near_the_limit_does_not_flicker() {
        // 8.4 + 7.9: past the margin, within the tick.
        let (new, b) = run_stale(true, 600, 8.4, 7.9);
        assert_eq!(b.stats.retries, 1);
        assert_eq!(new.len() as u32, 600 - new[0]);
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
