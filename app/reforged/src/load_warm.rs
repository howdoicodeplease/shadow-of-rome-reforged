//! load-warm-v1: the first-use work after a load (an area change, which
//! snapshot and chapter loads and a new game are too) is done while the
//! game is held, instead of as stutters in the first second of play.
//!
//! Once the render thread has drawn two frames of a new area
//! (`sor_native::warm::note_area`: its level's mesh generation changed;
//! the first frame of an area can be drawn at a passing size), the game's
//! ticks stop (the clock owes nothing for the wait, as with the settings
//! menu open; the game itself is unchanged, its ticks only come later) and
//! the render thread draws the newest frame again, out of sight, until:
//!
//! - the path tracer's pipelines are made (`rt::pt::ready`; under a warm-up
//!   the render thread makes them after 1 s instead of 5),
//! - DLSS and Ray Reconstruction have their features for the frame's size
//!   (made at once under a warm-up instead of after the size has lasted),
//! - the texture packs' background readers have nothing left to read, their
//!   the helper threads have prepared every texture and detailed mesh the
//!   replays asked for, all of it turned into GPU data (no per-frame budget
//!   under a warm-up), or `PACK_WAIT` has passed,
//! - and three replays in a row after that were steady on the render thread: under a
//!   tick, or (a heavy scene) within 20% of the one before and under three
//!   ticks (first ray tracing builds, Vulkan's first-use pipelines, ...),
//!
//! at most `CAP`. Each warm-up logs one line: what it waited for and how
//! long each part took. `SOR_LOAD_WARM=0` = old (no hold).

use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use sor_native::warm;

/// The longest a warm-up holds the game.
const CAP: Duration = Duration::from_secs(6);
/// Real frames of a new area drawn before the hold starts.
const AREA_FRAMES: u64 = 2;
/// Steady replays in a row that count as warm.
const FAST_STREAK: u32 = 3;
/// A replay under this (render-thread time) is steady.
const FAST: Duration = Duration::from_micros(16_667);
/// A replay over this is never steady.
const SLOW: Duration = Duration::from_millis(50);
/// Replays that gave no picture in a row: nothing to warm with.
const NO_REPLAY: u32 = 3;
/// The longest a warm-up waits for the texture packs' reading (a big area
/// reads for many seconds: the street in run20 for over 6 s; what is not
/// read by then streams in during play as before).
const PACK_WAIT: Duration = Duration::from_millis(1500);
/// No new warm-up this soon after the last one ended.
const GAP: Duration = Duration::from_secs(2);

/// On by default; `SOR_LOAD_WARM=0` turns it off. (It was off for a while
/// after the Vulkan boss rush crash, Dec 22: hidden replays ran ~250 a
/// second with nothing waiting for the GPU; fixed by `MIN_GAP` and the GPU
/// wait after each replay, then checked in a Vulkan boss rush run: 13
/// warm-ups of at most 412 ms, no crash.)
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_LOAD_WARM").map_or(true, |v| v.trim() != "0"))
}

/// The shortest time between two warm-up replays (one per tick at most:
/// never back to back).
const MIN_GAP: Duration = Duration::from_micros(16_667);

/// Whether the replays also take what the texture helper threads finished,
/// and the warm-up waits for them. Off unless `SOR_LOAD_WARM_TEXTURES=1`:
/// on the PC (Dec 23, DX12) an area's packs take many seconds to read, so
/// three loads in four waited the whole `PACK_WAIT` (1.5 s, before 0.2 to
/// 0.5 s) and most textures still came during play.
pub(crate) fn textures() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_LOAD_WARM_TEXTURES").is_ok_and(|v| v.trim() == "1"))
}

/// What a warm-up waits for (also the log's order).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    Pipelines,
    Dlss,
    Packs,
    Replays,
}

const PARTS: [(Part, &str); 4] = [
    (Part::Pipelines, "path tracer pipelines"),
    (Part::Dlss, "DLSS / ray reconstruction feature"),
    (Part::Packs, "textures"),
    (Part::Replays, "steady replays"),
];

/// What the renderer says is still waiting (one look).
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Waiting {
    pub pipelines: bool,
    pub dlss: bool,
    pub packs: usize,
    /// Textures or detailed meshes the replays asked for are being prepared.
    pub preparing: bool,
}

impl Waiting {
    fn now() -> Waiting {
        let p = warm::pending();
        Waiting { pipelines: p & warm::PT_PIPELINES != 0, dlss: p & warm::DLSS != 0, packs: sor_mod::texpack::reading(), preparing: p & warm::PREPARING != 0 }
    }
}

#[derive(Clone, Copy, Default)]
struct PartState {
    /// It was waited for at some point.
    waited: bool,
    /// Since when (from the start) it has been done.
    done_at: Option<Duration>,
}

struct Run {
    start: Instant,
    area: Option<u32>,
    in_flight: bool,
    last_ask: Option<Instant>,
    replays: u32,
    no_picture: u32,
    fast: u32,
    worst: Duration,
    first: Option<Duration>,
    prev: Option<Duration>,
    parts: [PartState; 4],
}

pub(crate) struct LoadWarm {
    /// Area changes handled.
    seen: u64,
    last_end: Option<Instant>,
    run: Option<Run>,
    tx: Sender<Option<Duration>>,
    rx: Receiver<Option<Duration>>,
    /// The latest warm-up's log line (tests).
    pub(crate) last_line: Option<String>,
    /// Tests: the switch regardless of `SOR_LOAD_WARM`.
    force_on: Option<bool>,
    /// Tests: the switch regardless of `SOR_LOAD_WARM_TEXTURES`.
    force_textures: Option<bool>,
}

impl Default for LoadWarm {
    fn default() -> Self {
        let (tx, rx) = channel();
        LoadWarm { seen: warm::area_changes(), last_end: None, run: None, tx, rx, last_line: None, force_on: None, force_textures: None }
    }
}

impl LoadWarm {
    /// Whether a warm-up holds the game now.
    pub(crate) fn active(&self) -> bool {
        self.run.is_some()
    }

    /// Each redraw, before the game's ticks: whether they wait. `allowed`:
    /// a warm-up may start (playing, not online).
    pub(crate) fn hold(&mut self, now: Instant, allowed: bool) -> bool {
        self.step(now, allowed, warm::area_changes(), warm::area_frames(), Waiting::now())
    }

    fn step(&mut self, now: Instant, allowed: bool, changes: u64, frames: u64, w: Waiting) -> bool {
        if self.run.is_some() {
            while let Ok(r) = self.rx.try_recv() {
                self.replayed(r);
            }
            if !allowed {
                self.end(now, "stopped");
                return false;
            }
            if let Some(reason) = self.done(now, w) {
                self.end(now, reason);
                return false;
            }
            return true;
        }
        if changes == self.seen || frames < AREA_FRAMES {
            return false;
        }
        self.seen = changes;
        let enabled = self.force_on.unwrap_or_else(on);
        if !enabled || !allowed || self.last_end.is_some_and(|e| now.saturating_duration_since(e) < GAP) {
            return false;
        }
        // Replay results of an earlier warm-up are stale.
        while self.rx.try_recv().is_ok() {}
        self.run = Some(Run {
            start: now,
            area: warm::area(),
            in_flight: false,
            last_ask: None,
            replays: 0,
            no_picture: 0,
            fast: 0,
            worst: Duration::ZERO,
            first: None,
            prev: None,
            parts: Default::default(),
        });
        // Only a replay of this warm-up says so.
        warm::set_pending(warm::PREPARING, false);
        warm::set_warming(true);
        true
    }

    /// A replay for the render thread when it is idle, at most one per
    /// `MIN_GAP`: the sender for its time (None: it gave no picture). The
    /// job waits for the GPU to finish the replay before it answers, so
    /// replays never pile up on the GPU.
    pub(crate) fn want_replay(&mut self, idle: bool, now: Instant) -> Option<Sender<Option<Duration>>> {
        let r = self.run.as_mut()?;
        if r.in_flight || !idle || r.last_ask.is_some_and(|t| now.saturating_duration_since(t) < MIN_GAP) {
            return None;
        }
        r.in_flight = true;
        r.last_ask = Some(now);
        Some(self.tx.clone())
    }

    fn replayed(&mut self, took: Option<Duration>) {
        let Some(r) = self.run.as_mut() else { return };
        r.in_flight = false;
        let Some(t) = took else {
            r.no_picture += 1;
            r.fast = 0;
            return;
        };
        r.no_picture = 0;
        r.replays += 1;
        r.first.get_or_insert(t);
        r.worst = r.worst.max(t);
        let steady = t < FAST || (t < SLOW && r.prev.is_some_and(|p| t.as_secs_f64() <= p.as_secs_f64() * 1.2 + 0.001));
        r.fast = if steady { r.fast + 1 } else { 0 };
        r.prev = Some(t);
    }

    /// Why the warm-up ends now, if it does.
    fn done(&mut self, now: Instant, w: Waiting) -> Option<&'static str> {
        let wait_textures = self.force_textures.unwrap_or_else(textures);
        let r = self.run.as_mut()?;
        let at = now.saturating_duration_since(r.start);
        let textures = (w.packs == 0 && !w.preparing) || at >= PACK_WAIT;
        // What was read last is only asked for, prepared and drawn by the
        // replays after it: the steady ones count from there.
        if !textures && wait_textures {
            r.fast = 0;
        }
        let ready = [!w.pipelines, !w.dlss, textures, r.fast >= FAST_STREAK];
        for (p, ok) in r.parts.iter_mut().zip(ready) {
            if ok {
                p.done_at.get_or_insert(at);
            } else {
                p.waited = true;
                p.done_at = None;
            }
        }
        if ready.iter().all(|x| *x) {
            return Some("ready");
        }
        if r.no_picture >= NO_REPLAY {
            return Some("the frame cannot be drawn again");
        }
        (at >= CAP).then_some("the cap")
    }

    fn end(&mut self, now: Instant, reason: &str) {
        warm::set_warming(false);
        self.last_end = Some(now);
        let Some(r) = self.run.take() else { return };
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let held = now.saturating_duration_since(r.start);
        let parts: Vec<String> = PARTS
            .iter()
            .zip(r.parts)
            .filter(|((p, _), s)| s.waited || *p == Part::Replays)
            .map(|((_, name), s)| match s.done_at {
                Some(d) => format!("{name} {:.0} ms", ms(d)),
                None => format!("{name} not done"),
            })
            .collect();
        let line = format!(
            "load warm-up: area {}: held the game {:.0} ms, {} replays (first {:.1} ms, worst {:.1} ms); waited for: {}; ended by {reason}",
            r.area.map_or("?".into(), |a| format!("{a:08x}")),
            ms(held),
            r.replays,
            r.first.map_or(0.0, ms),
            ms(r.worst),
            parts.join(", "),
        );
        eprintln!("{line}");
        self.last_line = Some(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn warm() -> LoadWarm {
        LoadWarm { seen: 0, force_on: Some(true), force_textures: Some(true), ..Default::default() }
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn holds_from_the_second_frame_of_a_new_area_until_warm() {
        let mut w = warm();
        let t0 = Instant::now();
        let busy = Waiting { pipelines: true, dlss: true, packs: 5, preparing: false };
        // The first frame of the area: not yet.
        assert!(!w.step(t0, true, 1, 1, busy));
        // The second: the hold starts.
        assert!(w.step(t0, true, 1, 2, busy));
        assert!(w.active());
        // A replay is asked for only when the render thread is idle, one at a time.
        assert!(w.want_replay(false, t0).is_none());
        let tx = w.want_replay(true, t0).expect("replay");
        assert!(w.want_replay(true, t0).is_none());
        tx.send(Some(ms(80))).unwrap();
        assert!(w.step(t0 + ms(5), true, 1, 2, busy));
        // Never two within a tick, even with the render thread idle.
        assert!(w.want_replay(true, t0 + ms(10)).is_none());
        assert!(w.step(t0 + ms(100), true, 1, 2, busy));
        // Pipelines and DLSS done, packs still reading.
        let packs = Waiting { packs: 2, ..Default::default() };
        for i in 0..3 {
            w.want_replay(true, t0 + ms(150 + i * 20)).expect("replay").send(Some(ms(8))).unwrap();
            assert!(w.step(t0 + ms(200 + i * 20), true, 1, 2, packs));
        }
        // All read: the replays since then ask for the new textures, which
        // are prepared meanwhile; the steady ones count from the last.
        let preparing = Waiting { preparing: true, ..Default::default() };
        w.want_replay(true, t0 + ms(260)).expect("replay").send(Some(ms(8))).unwrap();
        assert!(w.step(t0 + ms(270), true, 1, 2, preparing));
        // Everything done: the hold ends and says what it waited for.
        for i in 0..3 {
            w.want_replay(true, t0 + ms(300 + i * 40)).expect("replay").send(Some(ms(8))).unwrap();
            let held = w.step(t0 + ms(320 + i * 40), true, 1, 2, Waiting::default());
            assert_eq!(held, i < 2, "replay {i}");
        }
        assert!(!w.active());
        let line = w.last_line.clone().expect("line");
        assert!(line.contains("held the game 400 ms"), "{line}");
        assert!(line.contains("path tracer pipelines 200 ms"), "{line}");
        assert!(line.contains("textures 320 ms"), "{line}");
        assert!(line.contains("steady replays 400 ms"), "{line}");
        assert!(line.contains("ended by ready"), "{line}");
        // The same area again: nothing.
        assert!(!w.step(t0 + ms(5000), true, 1, 9, Waiting::default()));
    }

    #[test]
    fn heavy_scenes_count_as_steady_once_replays_stop_shrinking() {
        let mut w = warm();
        let t0 = Instant::now();
        assert!(w.step(t0, true, 1, 2, Waiting::default()));
        // 4K path tracing: every replay over a tick, the first ones far over.
        for (i, took) in [90, 60, 24, 23, 24].into_iter().enumerate() {
            w.want_replay(true, t0 + ms(100 * i as u64)).expect("replay").send(Some(ms(took))).unwrap();
            let held = w.step(t0 + ms(100 * (i as u64 + 1)), true, 1, 2, Waiting::default());
            assert_eq!(held, i < 4, "replay {i}");
        }
    }

    #[test]
    fn ends_at_the_cap_and_when_nothing_can_be_replayed() {
        let mut w = warm();
        let t0 = Instant::now();
        let busy = Waiting { pipelines: true, ..Default::default() };
        assert!(w.step(t0, true, 1, 2, busy));
        assert!(w.step(t0 + ms(5900), true, 1, 2, busy));
        assert!(!w.step(t0 + CAP, true, 1, 2, busy));
        assert!(w.last_line.as_deref().is_some_and(|l| l.contains("path tracer pipelines not done") && l.contains("ended by the cap")));
        // A new area soon after: no hold (GAP); later: a hold.
        assert!(!w.step(t0 + CAP + ms(100), true, 2, 2, busy));
        assert!(w.step(t0 + CAP + ms(3000), true, 3, 2, busy));
        for k in 0..NO_REPLAY {
            w.want_replay(true, t0 + CAP + ms(3000 + 20 * u64::from(k))).expect("replay").send(None).unwrap();
            w.step(t0 + CAP + ms(3100), true, 3, 2, busy);
        }
        assert!(!w.active());
        assert!(w.last_line.as_deref().is_some_and(|l| l.contains("cannot be drawn again")));
    }

    #[test]
    fn off_or_online_never_holds() {
        let mut w = LoadWarm { seen: 0, force_on: Some(false), ..Default::default() };
        assert!(!w.step(Instant::now(), true, 1, 2, Waiting::default()));
        let mut w = warm();
        assert!(!w.step(Instant::now(), false, 1, 2, Waiting::default()));
        assert!(!w.active());
    }
}
