//! Even frame pacing (F1 > Display > Even frame pacing, `display.ini`
//! `even_pace`, `SOR_EVEN_PACE=0|1`).
//!
//! Every picture belongs to a moment on the game's clock: a game frame to
//! the slot its tick was due at, an in-between frame to the point between
//! two slots it was drawn for. How long after that moment the graphics card
//! is done with it differs by a few ms from picture to picture, so shown
//! the moment they are done, pictures come 13 to 21 ms apart although the
//! game ticks evenly. Here each is shown `L` after its moment, where `L`
//! follows how late the pictures of the last 2 s were done (`QUANTILE`),
//! moving slowly so that the rhythm never jumps. A picture done later than
//! that is shown as soon as it is done.
//!
//! "Done" is the moment the GPU finished the picture
//! (`gpu::Queue::when_done`), and the wait is the GPU's
//! (`gpu::SurfaceTexture::present_at`). Up to Dec 23 2026 both were the
//! processor's: a picture counted as ready when the render thread had
//! handed its work over, some 9 ms before the card was done with it, so it
//! was held to a time long before it could be shown and the unevenness went
//! to the screen as it was, plus a main loop that stood waiting for the
//! swap chain. (That is why pacing looked worse than none in the path
//! traced arena.)
//!
//! Played back on six recordings from the PC of Dec 24 (steady 60 with path
//! tracing: arena fights, library, town): pictures more than 20 ms after
//! the one before 1,655 -> 189 of 29,000, for about 4 ms more delay.
//!
//! Where pictures come closer than `CLOSEST` anyway (several in-betweens a
//! tick) it stands aside.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How far back lateness is judged.
const WINDOW: Duration = Duration::from_secs(2);
/// Pictures needed before `L` is known (until then: shown at once).
const LEARN: usize = 30;
/// The share of pictures `L` waits for, and the margin on top. (More makes
/// every picture later for ever fewer late ones, and lets `L` wander.)
const QUANTILE: f64 = 0.95;
const MARGIN_MS: f32 = 0.3;
/// How fast `L` moves, ms per picture.
const SLEW_MS: f32 = 0.05;
/// Room left between two pictures besides the card's work.
const SPARE_MS: f32 = 0.5;
/// `L` above this (3 ticks): the pictures are too uneven to pace.
const MAX_MS: f32 = 50.0;
/// Nothing shown for this long (a menu, a load): learn afresh.
const QUIET: Duration = Duration::from_millis(500);
/// Pictures whose moments are closer than this need no pacing.
const CLOSEST: Duration = Duration::from_millis(7);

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

#[derive(Default)]
pub struct EvenPace {
    /// (hand-over, the tick's slot) of game frames sent to the render thread.
    slots: VecDeque<(Instant, Instant)>,
    /// The slot of the newest game picture taken.
    slot: Option<Instant>,
    /// (when done, ms after its moment, its moment).
    seen: VecDeque<(Instant, f32, Instant)>,
    /// `L`, ms after the moment (None: still learning).
    l_ms: Option<f32>,
    /// Wait of each paced picture after it was done, ms (for the perf line).
    added: Vec<f32>,
    late: u32,
}

impl EvenPace {
    /// A game frame was handed to the render thread at `submitted`; its
    /// tick was due at `slot` on the game's clock.
    pub fn handed_over(&mut self, submitted: Instant, slot: Instant) {
        if self.slots.len() >= 16 {
            self.slots.pop_front();
        }
        self.slots.push_back((submitted, slot));
    }

    /// The moment of the game picture handed over at `submitted`, which is
    /// now the newest one.
    pub fn game(&mut self, submitted: Instant) -> Option<Instant> {
        while self.slots.front().is_some_and(|s| s.0 < submitted) {
            self.slots.pop_front();
        }
        self.slot = self.slots.front().filter(|s| s.0 == submitted).map(|s| s.1);
        self.slot
    }

    /// The moment of an in-between frame `after` the newest game picture.
    pub fn between(&self, after: Duration) -> Option<Instant> {
        self.slot.map(|s| s + after)
    }

    /// When the picture of `moment` is to be shown (None: at once).
    /// `gpu_ms`: what a game picture and an in-between take the card, where
    /// known. The card starts the next picture once this one is shown, so
    /// where that one takes longer than the time between two, this one goes
    /// a little early: held to its time, each would push the next one back
    /// and `L` with it, on and on.
    pub fn due(&self, moment: Instant, gpu_ms: [Option<f32>; 2]) -> Option<Instant> {
        let l = self.l_ms.filter(|l| *l <= MAX_MS)?;
        let (first, last) = (self.seen.front()?.2, self.seen.back()?.2);
        let apart = last.saturating_duration_since(first) / (self.seen.len() as u32 - 1).max(1);
        if apart < CLOSEST {
            return None;
        }
        let next = gpu_ms.into_iter().flatten().fold(0.0, f32::max);
        let early = (next + SPARE_MS - apart.as_secs_f32() * 1000.0).max(0.0);
        Some(moment + Duration::from_secs_f32((l - early).max(0.0) / 1000.0))
    }

    /// The GPU was done with the picture of `moment` at `done`; `due`: when
    /// it was to be shown.
    pub fn done(&mut self, moment: Instant, done: Instant, due: Option<Instant>) {
        if let Some(due) = due {
            if done > due {
                self.late += 1;
            }
            if self.added.len() < 1 << 20 {
                self.added.push(due.saturating_duration_since(done).as_secs_f32() * 1000.0);
            }
        }
        if self.seen.back().is_some_and(|s| done.saturating_duration_since(s.0) > QUIET) {
            self.seen.clear();
            self.l_ms = None;
        }
        self.seen.push_back((done, done.saturating_duration_since(moment).as_secs_f32() * 1000.0, moment));
        while self.seen.front().is_some_and(|s| done.saturating_duration_since(s.0) > WINDOW) {
            self.seen.pop_front();
        }
        if self.seen.len() < LEARN {
            return;
        }
        let mut r: Vec<f32> = self.seen.iter().map(|s| s.1).collect();
        let k = ((r.len() as f64 * QUANTILE) as usize).min(r.len() - 1);
        let want = *r.select_nth_unstable_by(k, f32::total_cmp).1 + MARGIN_MS;
        self.l_ms = Some(match self.l_ms {
            None => want,
            Some(l) => l + (want - l).clamp(-SLEW_MS, SLEW_MS),
        });
    }

    /// For the perf test: `L`, how long pictures waited for their time
    /// (median, p99), how many were paced and how many came later than that.
    pub fn line(&self) -> String {
        let mut a = self.added.clone();
        a.sort_by(f32::total_cmp);
        let q = |p: f64| a.get(((a.len() as f64 * p) as usize).min(a.len().saturating_sub(1))).copied().unwrap_or(0.0);
        format!(
            "even pacing: pictures shown {} after their moment on the game's clock, waited median {:.1} ms p99 {:.1} ms, {} paced, {} of them done too late",
            self.l_ms.map_or("(not learnt)".into(), |l| format!("{l:.1} ms")),
            q(0.5),
            q(0.99),
            self.added.len(),
            self.late,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK: Duration = Duration::from_nanos(16_666_667);

    fn ms(x: f32) -> Duration {
        Duration::from_secs_f32(x / 1000.0)
    }

    /// Pictures `gap` apart, done 15-19 ms after their moment: when each is
    /// shown, once learnt.
    fn run(p: &mut EvenPace, gap: Duration, n: u32) -> Vec<Option<Instant>> {
        let t0 = Instant::now();
        (0..n)
            .map(|i| {
                let moment = t0 + gap * i;
                let due = p.due(moment, [None; 2]);
                p.done(moment, moment + ms(15.0 + (i * 7 % 5) as f32), due);
                due
            })
            .collect()
    }

    #[test]
    fn uneven_pictures_are_shown_on_an_even_clock() {
        for gap in [TICK, TICK / 2] {
            let mut p = EvenPace::default();
            let due = run(&mut p, gap, 300);
            assert!(due[..LEARN].iter().all(Option::is_none), "learns first");
            let due: Vec<Instant> = due[LEARN + 1..].iter().map(|d| d.expect("paced")).collect();
            for w in due.windows(2) {
                let off = w[1].duration_since(w[0]).as_secs_f32() * 1000.0 - gap.as_secs_f32() * 1000.0;
                assert!(off.abs() <= SLEW_MS + 0.01, "{off}");
            }
            assert!((19.0..19.5).contains(&p.l_ms.expect("learnt")), "{:?}", p.l_ms);
            assert_eq!(p.late, 0);
        }
    }

    /// 9 and 6.5 ms of work by turns, 8.33 ms apart, on a card that starts a
    /// picture only when the one before is shown: `L` stays put.
    #[test]
    fn work_longer_than_the_gap_does_not_run_away() {
        let mut p = EvenPace::default();
        let t0 = Instant::now();
        let mut free = t0;
        for i in 0..2000u32 {
            let (moment, work) = (t0 + TICK / 2 * i, if i % 2 == 0 { 9.0 } else { 6.5 });
            let done = free.max(moment + ms(6.0)) + ms(work);
            let due = p.due(moment, [Some(9.0), Some(6.5)]);
            free = due.map_or(done, |d| d.max(done));
            p.done(moment, done, due);
        }
        assert!(p.l_ms.expect("learnt") < 18.0, "{:?}", p.l_ms);
    }

    #[test]
    fn stands_aside_where_pictures_come_close_together() {
        let mut p = EvenPace::default();
        assert!(run(&mut p, TICK / 3, 300).iter().all(Option::is_none));
    }

    /// One very late picture (a hitch) does not move the rhythm.
    #[test]
    fn a_hitch_leaves_the_rhythm_alone() {
        let mut p = EvenPace::default();
        run(&mut p, TICK, 200);
        let (l, t) = (p.l_ms.expect("learnt"), Instant::now() + TICK * 200);
        p.done(t, t + ms(90.0), None);
        assert!((p.l_ms.expect("learnt") - l).abs() <= SLEW_MS);
    }

    #[test]
    fn a_pause_starts_afresh() {
        let mut p = EvenPace::default();
        run(&mut p, TICK, 100);
        let t = Instant::now() + Duration::from_secs(10);
        p.done(t, t + ms(5.0), None);
        assert_eq!(p.due(t + TICK, [None; 2]), None);
    }

    /// In-betweens belong between the slot of their game frame and the next.
    #[test]
    fn moments_follow_the_ticks_slots() {
        let mut p = EvenPace::default();
        let t = Instant::now();
        p.handed_over(t + ms(5.0), t);
        p.handed_over(t + ms(22.0), t + TICK);
        assert_eq!(p.game(t + ms(22.0)), Some(t + TICK));
        assert_eq!(p.between(TICK / 2), Some(t + TICK + TICK / 2));
        assert_eq!(p.game(t + ms(40.0)), None);
        assert_eq!(p.between(TICK / 2), None);
    }
}
