//! Even frame pacing (F1 > Display > Even frame pacing, `display.ini`
//! `even_pace`, `SOR_EVEN_PACE=0` off).
//!
//! The game's pictures are ready a few ms early or late around their tick
//! (the render thread's 10 ms of work and the GPU's after the game's step):
//! shown the moment they are ready, a picture 3 ms late followed by one 3
//! ms early made the 20-26 ms intervals behind the arena's shown 1% low of
//! 40 (run21). Here each game picture is shown at a fixed time after the
//! moment its tick was due on the game's clock: the tick's slot plus `L`,
//! where `L` follows how late pictures are ready (the 99.5% of the last
//! 2 s, plus a little), moving slowly so the cadence never jumps. A picture
//! that comes later than that is shown at once. Run21's picture log played
//! back this way: shown 1% low 40 -> 55, intervals over 20 ms 404 -> 3,
//! for 5-8 ms more latency.
//!
//! In-between frames are all or nothing: only while in the last 2 s nearly
//! every game picture could be replayed and 95% of them left room for a
//! replay within their tick (the render thread's work from hand-over to
//! done, plus a replay, plus a millisecond); then they run as before and the
//! pacing here stands aside. Otherwise none, and a steady 60. (v1 asked it of
//! every picture, measured up to the main loop's pick-up: in town that was
//! never true, and in-betweens went from 119 to 70 a second; run22 e/f.)
//!
//! Dec 23, path traced arena on the PC, in-betweens off: pacing made it worse
//! (318 pictures over 20 ms against 23 shown at once), nearly all late waiting
//! for the swap chain after their time had come. So leave it standing aside
//! there until that wait is understood; counting the GPU's time here, which
//! kept the pacing on in the arena, was tried and taken out.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// One game tick.
const TICK: Duration = Duration::from_nanos(16_666_667);
/// How far back the lateness and fit are judged.
const WINDOW: Duration = Duration::from_secs(2);
/// Pictures needed before `L` is known (until then: shown at once).
const LEARN: usize = 30;
/// The share of pictures `L` waits for, and the margin on top.
const QUANTILE: f64 = 0.995;
const MARGIN_MS: f32 = 0.5;
/// How fast `L` moves, ms per picture.
const SLEW_MS: f32 = 0.05;
/// `L` above this (3 ticks): the pictures are too uneven to pace.
const MAX_MS: f32 = 50.0;
/// Nothing arrived for this long (a menu, a load): learn afresh.
const QUIET: Duration = Duration::from_millis(500);
/// In-betweens fit: game work + a replay + this, within a tick, for this
/// share of the game pictures, and this share replayable.
const FIT_SPARE_MS: f32 = 1.0;
const FIT_QUANTILE: f64 = 0.95;
const FIT_REPLAYABLE: f64 = 0.9;
/// The in-between decision changes at most this often.
const HOLD: Duration = Duration::from_secs(2);
/// The last stretch before a picture's time is spun, not slept.
pub const SPIN: Duration = Duration::from_micros(1500);

/// The switch: `display.ini` `even_pace` (F1), `SOR_EVEN_PACE=0|1` overrides.
pub fn enabled(setting: bool) -> bool {
    static ENV: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    let env = ENV.get_or_init(|| match std::env::var("SOR_EVEN_PACE") {
        Ok(v) if v.trim() == "0" => Some(false),
        Ok(v) if v.trim() == "1" => Some(true),
        _ => None,
    });
    env.unwrap_or(setting)
}

/// A game picture waiting for its time.
pub struct Held<T> {
    pub pic: T,
    pub replayable: bool,
    pub submitted: Instant,
    pub due: Instant,
    arrived: Instant,
}

pub struct EvenPace<T> {
    /// (hand-over, the tick's slot) of game frames sent to the render thread.
    slots: VecDeque<(Instant, Instant)>,
    /// (arrival, ms ready after the slot, ms of render-thread work from
    /// hand-over to done, replayable).
    seen: VecDeque<(Instant, f32, f32, bool)>,
    /// `L`, ms after the slot (None: still learning).
    l_ms: Option<f32>,
    held: Option<Held<T>>,
    /// In-betweens fit (the pacing stands aside), and since when.
    between: bool,
    between_since: Option<Instant>,
    /// Added latency of each paced picture, ms (for the perf line).
    added: Vec<f32>,
    pub late: u32,
    pub paced: u32,
}

impl<T> Default for EvenPace<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> EvenPace<T> {
    pub fn new() -> Self {
        EvenPace {
            slots: VecDeque::new(),
            seen: VecDeque::new(),
            l_ms: None,
            held: None,
            between: false,
            between_since: None,
            added: Vec::new(),
            late: 0,
            paced: 0,
        }
    }

    /// A game frame was handed to the render thread at `submitted`; its
    /// tick was due at `slot` on the game's clock.
    pub fn handed_over(&mut self, submitted: Instant, slot: Instant) {
        if self.slots.len() >= 16 {
            self.slots.pop_front();
        }
        self.slots.push_back((submitted, slot));
    }

    /// The current `L`, ms after the tick's slot.
    pub fn latency_ms(&self) -> Option<f32> {
        self.l_ms
    }

    /// In-betweens fit in the last stretch: they run, the pacing stands aside.
    pub fn between(&self) -> bool {
        self.between
    }

    /// A game picture handed over at `submitted` is ready at `now`. Returns
    /// when it should be shown (None: at once). `replay_ms`: an in-between
    /// frame's cost on the render thread, for the all-or-nothing rule.
    pub fn arrive(&mut self, now: Instant, submitted: Instant, done: Instant, replayable: bool, replay_ms: f32) -> Option<Instant> {
        if self.seen.back().is_some_and(|s| now.duration_since(s.0) > QUIET) {
            self.seen.clear();
            self.l_ms = None;
        }
        while self.slots.front().is_some_and(|s| s.0 < submitted) {
            self.slots.pop_front();
        }
        let slot = match self.slots.front() {
            Some(&(s, slot)) if s == submitted => {
                self.slots.pop_front();
                slot
            }
            _ => return None,
        };
        let ready_ms = now.saturating_duration_since(slot).as_secs_f32() * 1000.0;
        let work_ms = done.saturating_duration_since(submitted).as_secs_f32() * 1000.0;
        self.seen.push_back((now, ready_ms, work_ms, replayable));
        while self.seen.front().is_some_and(|s| now.duration_since(s.0) > WINDOW) {
            self.seen.pop_front();
        }
        self.decide_between(now, replay_ms);
        if self.seen.len() < LEARN {
            return None;
        }
        let mut r: Vec<f32> = self.seen.iter().map(|s| s.1).collect();
        r.sort_by(f32::total_cmp);
        let want = r[((r.len() as f64 * QUANTILE) as usize).min(r.len() - 1)] + MARGIN_MS;
        let l = match self.l_ms {
            None => want,
            Some(l) => l + (want - l).clamp(-SLEW_MS, SLEW_MS),
        };
        self.l_ms = Some(l);
        if self.between || l > MAX_MS {
            return None;
        }
        let due = slot + Duration::from_secs_f32(l / 1000.0);
        if due <= now {
            self.late += 1;
            None
        } else {
            Some(due)
        }
    }

    /// All or nothing: in-betweens only while every game picture of the
    /// last 2 s left room for a replay within its tick.
    fn decide_between(&mut self, now: Instant, replay_ms: f32) {
        let n = self.seen.len();
        let fits = n >= LEARN && {
            let mut w: Vec<f32> = self.seen.iter().map(|s| s.2).collect();
            w.sort_by(f32::total_cmp);
            let q = w[((n as f64 * FIT_QUANTILE) as usize).min(n - 1)];
            let rep = self.seen.iter().filter(|s| s.3).count() as f64 / n as f64;
            q + replay_ms + FIT_SPARE_MS <= TICK.as_secs_f32() * 1000.0 && rep >= FIT_REPLAYABLE
        };
        if fits != self.between && self.between_since.is_none_or(|t| now.duration_since(t) >= HOLD) {
            self.between = fits;
            self.between_since = Some(now);
        }
    }

    /// Keeps a picture until `due`. A picture already waiting is given back
    /// (it is older; shown at once).
    pub fn hold(&mut self, now: Instant, pic: T, replayable: bool, submitted: Instant, due: Instant) -> Option<Held<T>> {
        self.held.replace(Held { pic, replayable, submitted, due, arrived: now })
    }

    /// When the waiting picture is due.
    pub fn due(&self) -> Option<Instant> {
        self.held.as_ref().map(|h| h.due)
    }

    /// The waiting picture once its time has come (spinning the last
    /// [`SPIN`] when `spin`); `force`: now, whatever its time.
    pub fn release(&mut self, force: bool, spin: bool) -> Option<Held<T>> {
        let due = self.held.as_ref()?.due;
        let now = Instant::now();
        if !force && due > now {
            if !spin || due - now > SPIN {
                return None;
            }
            while Instant::now() < due {
                std::thread::yield_now();
            }
        }
        let h = self.held.take()?;
        let added = Instant::now().saturating_duration_since(h.arrived).as_secs_f32() * 1000.0;
        if self.added.len() < 1 << 20 {
            self.added.push(added);
        }
        self.paced += 1;
        Some(h)
    }

    /// For the perf test: `L`, added latency (median, p99), pictures paced
    /// and shown late, in-betweens.
    pub fn line(&self) -> String {
        let mut a = self.added.clone();
        a.sort_by(f32::total_cmp);
        let q = |p: f64| a.get(((a.len() as f64 * p) as usize).min(a.len().saturating_sub(1))).copied().unwrap_or(0.0);
        format!(
            "even pacing: L {} after the tick's slot, added latency median {:.1} ms p99 {:.1} ms, {} pictures paced, {} later than L (shown at once), in-betweens {}",
            self.l_ms.map_or("not learnt".into(), |l| format!("{l:.1} ms")),
            q(0.5),
            q(0.99),
            self.paced,
            self.late,
            if self.between { "fit (on, pacing stands aside)" } else { "off (steady 60)" }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(x: f32) -> Duration {
        Duration::from_secs_f32(x / 1000.0)
    }

    /// Pictures ready 15-19 ms after their slot: once learnt, each is due
    /// at the same offset (19 + margin) after its slot, so the shown
    /// intervals are exactly a tick.
    #[test]
    fn jittery_pictures_are_shown_on_an_even_clock() {
        let mut p: EvenPace<u32> = EvenPace::new();
        let t0 = Instant::now();
        let mut dues = Vec::new();
        for i in 0..200u32 {
            let slot = t0 + TICK * i;
            let submitted = slot + ms(6.0);
            p.handed_over(submitted, slot);
            let ready = slot + ms(15.0 + (i * 7 % 5) as f32);
            if let Some(d) = p.arrive(ready, submitted, ready, true, 20.0) {
                dues.push((i, d));
            }
        }
        assert!(dues.len() > 150, "paced once learnt: {}", dues.len());
        let tail: Vec<_> = dues.iter().rev().take(50).collect();
        for w in tail.windows(2) {
            let (i1, d1) = *w[0];
            let (i0, d0) = *w[1];
            let gap = d1.duration_since(d0).as_secs_f64() * 1000.0;
            assert!((gap - 16.6667 * f64::from(i1 - i0)).abs() < 0.01, "gap {gap}");
        }
        let l = p.latency_ms().expect("learnt");
        assert!((19.0..20.0).contains(&l), "L {l}");
        assert!(!p.between(), "10+ ms of work and a 20 ms replay do not fit");
    }

    /// Light work and cheap replays: in-betweens fit, the pacing stands aside.
    #[test]
    fn in_betweens_that_fit_turn_the_pacing_off() {
        let mut p: EvenPace<u32> = EvenPace::new();
        let t0 = Instant::now();
        let mut paced = 0;
        for i in 0..100u32 {
            let slot = t0 + TICK * i;
            let submitted = slot + ms(4.0);
            p.handed_over(submitted, slot);
            if p.arrive(submitted + ms(6.0), submitted, submitted + ms(6.0), true, 4.0).is_some() {
                paced += 1;
            }
        }
        assert!(p.between());
        assert_eq!(paced, 0);
    }

    /// Town (run22 e/f): 7-9 ms of work, a 16 ms one now and then, 6 ms
    /// replays: in-betweens fit. The same not replayable (path tracing): no.
    #[test]
    fn town_keeps_its_in_betweens() {
        for (replayable, want) in [(true, true), (false, false)] {
            let mut p: EvenPace<u32> = EvenPace::new();
            let t0 = Instant::now();
            for i in 0..240u32 {
                let slot = t0 + TICK * i;
                let submitted = slot + ms(5.0);
                let work = if i % 50 == 49 { 16.0 } else { 7.0 + (i % 3) as f32 };
                p.handed_over(submitted, slot);
                p.arrive(submitted + ms(work + 4.0), submitted, submitted + ms(work), replayable, 6.2);
            }
            assert_eq!(p.between(), want, "replayable {replayable}");
        }
    }

    /// A held picture comes back only at its time; a newer one hands the
    /// older back at once.
    #[test]
    fn held_pictures_come_back_in_order() {
        let mut p: EvenPace<u32> = EvenPace::new();
        let now = Instant::now();
        assert!(p.hold(now, 1, true, now, now + Duration::from_secs(5)).is_none());
        assert!(p.release(false, true).is_none(), "not due, too far to spin");
        let old = p.hold(now, 2, true, now, now + Duration::from_secs(5)).expect("older handed back");
        assert_eq!(old.pic, 1);
        assert_eq!(p.release(true, false).map(|h| h.pic), Some(2));
        assert!(p.release(true, false).is_none());
    }

    /// After a quiet spell (a menu, a load) it learns afresh.
    #[test]
    fn a_quiet_spell_forgets_the_latency() {
        let mut p: EvenPace<u32> = EvenPace::new();
        let t0 = Instant::now();
        for i in 0..60u32 {
            let slot = t0 + TICK * i;
            p.handed_over(slot, slot);
            p.arrive(slot + ms(30.0), slot, slot + ms(30.0), true, 20.0);
        }
        assert!(p.latency_ms().is_some());
        let slot = t0 + Duration::from_secs(5);
        p.handed_over(slot, slot);
        assert!(p.arrive(slot + ms(10.0), slot, slot + ms(10.0), true, 20.0).is_none());
        assert!(p.latency_ms().is_none());
    }
}
