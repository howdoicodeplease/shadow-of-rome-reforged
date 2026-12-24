//! Where the time of a frame goes: printed to the log every few seconds
//! (the guest run, the PS2 graphics emulation (VIF/VU1/GS), the renderer,
//! and the window's acquire and present; meant for "it runs slowly"
//! reports), and gathered for the performance overlay ([`PerfStats`]).

use std::time::{Duration, Instant};

/// Parts of a frame that are timed.
#[derive(Clone, Copy)]
pub enum Part {
    /// `Boot::frame`: the game itself up to the next VBlank.
    Sim,
    /// `Frontend` apply_writes, submit and vsync (VIF, VU1, GS).
    Frontend,
    /// `Renderer::execute`.
    Execute,
    /// `Renderer::present` (the display read-out).
    Present,
    /// `get_current_texture` (waits on the swap chain).
    Acquire,
    /// Blit, queue submit and the window's present.
    Show,
    /// VU1 worker busy time (off the main thread).
    Vu1,
    /// GS worker busy time (off the main thread).
    Gs,
}

const PARTS: usize = 8;
const NAMES: [&str; PARTS] = ["sim", "frontend", "execute", "present", "acquire", "show", "vu1", "gs"];
/// Parts counted per game frame and per window redraw.
const PER_TICK: [usize; 6] = [0, 1, 2, 3, 6, 7];
const PER_REDRAW: [usize; 2] = [4, 5];

/// How many game-frame intervals are kept: the 1% low reads them all,
/// the graph the newest [`GRAPH_SAMPLES`].
const HISTORY: usize = 1200;
/// Bars in the frame-time graph (see `crate::perf_overlay`).
pub const GRAPH_SAMPLES: usize = 240;

/// What the performance overlay shows, refreshed twice a second. Times are
/// milliseconds per game frame unless noted.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PerfStats {
    /// Bumped on every refresh, so the overlay repaints only then.
    pub serial: u64,
    /// Frames shown a second: new pictures, the game's and the in-between
    /// ones (the game's own rate when in-between frames are off).
    pub fps: f32,
    /// Wall time of one shown frame.
    pub frame_ms: f32,
    /// Game frames (logic ticks) a second: 60 at full speed.
    pub game_fps: f32,
    /// Average fps over the slowest 1% of the last ~20 s of frames.
    pub low1_fps: f32,
    /// The same over the slowest 0.1% (at least one frame).
    pub low01_fps: f32,
    /// Game frames in that history that came more than half a tick late
    /// (an interval over 25 ms: the 60 Hz schedule slipped).
    pub missed_ticks: u32,
    /// 1% and 0.1% lows of shown frames (game and in-between pictures).
    pub shown_low1_fps: f32,
    pub shown_low01_fps: f32,
    /// The game itself (the recompiled code up to the next VBlank).
    pub sim_ms: f32,
    /// Handing the frame's graphics to the PS2 graphics workers (main thread).
    pub handoff_ms: f32,
    /// PS2 graphics emulation on its worker threads: geometry (the VU1
    /// programs) and draw setup (the GS).
    pub vu1_ms: f32,
    pub gs_ms: f32,
    /// PS2 graphics emulation actually done, per game frame: VU1 program
    /// runs and draws made by the GS model (0 when every item is native:
    /// the worker times above are then only reading the game's packets).
    pub vu1_runs: f32,
    pub gs_draws: f32,
    /// The render thread: turning draws into GPU work and the display read-out.
    pub render_ms: f32,
    /// GPU time per drawn frame (timestamp queries), when the GPU has them.
    pub gpu_ms: Option<f32>,
    /// Waiting on the swap chain plus showing the picture, per redraw.
    pub present_ms: f32,
    /// Window redraws a second.
    pub redraws: f32,
    /// Share of the triangles drawn by the native renderer (0..1), when
    /// any native system is on.
    pub native_share: Option<f32>,
}

impl PerfStats {
    /// The numbers as text lines (bug reports).
    pub fn lines(&self) -> Vec<String> {
        let opt = |v: Option<f32>| v.map_or("n/a".to_string(), |v| format!("{v:.1} ms"));
        vec![
            format!("FPS {:.1}  frame {:.1} ms  game {:.1} FPS  1% low {:.1} FPS  redraws {:.1}/s", self.fps, self.frame_ms, self.game_fps, self.low1_fps, self.redraws),
            format!(
                "lows (last ~20 s): game 1% {:.1} FPS, 0.1% {:.1} FPS, missed ticks {}; shown frames 1% {:.1} FPS, 0.1% {:.1} FPS",
                self.low1_fps, self.low01_fps, self.missed_ticks, self.shown_low1_fps, self.shown_low01_fps
            ),
            format!(
                "CPU game {:.1} ms  GPU {}  render thread {:.1} ms  present+wait {:.1} ms",
                self.sim_ms,
                opt(self.gpu_ms),
                self.render_ms,
                self.present_ms
            ),
            format!(
                "PS2 graphics: hand-off {:.1} ms, VIF1 reading {:.1} ms, GIF reading {:.1} ms (worker threads); VU1 programs run {:.1}/frame, GS model draws {:.1}/frame",
                self.handoff_ms, self.vu1_ms, self.gs_ms, self.vu1_runs, self.gs_draws
            ),
            match self.native_share {
                Some(n) => format!("native share {:.0}% of triangles", n * 100.0),
                None => "native share: off".into(),
            },
        ]
    }
}

pub struct Timing {
    sums: [Duration; PARTS],
    ticks: u32,
    redraws: u32,
    since: Instant,
    /// The same counts over the last half second, for the overlay.
    live: Live,
    /// Game-frame intervals in ms, oldest first.
    intervals: std::collections::VecDeque<f32>,
    last_tick: Option<Instant>,
    /// Last totals given to `add_ps2_work`.
    ps2_totals: Option<(u64, u64)>,
    /// The overlay's numbers.
    pub stats: PerfStats,
    /// Shown-frame intervals in ms, oldest first.
    shown_intervals: std::collections::VecDeque<f32>,
    last_shown: Option<Instant>,
    /// Every interval since a perf test's snapshot loaded (`SOR_PERF_TEST`).
    pub record: Option<Record>,
    /// Each part's time since the last game frame, for `SOR_PERF_SLOW_MS`.
    tick_parts: [Duration; PARTS],
    /// `SOR_PERF_SLOW_MS=N`: a game frame further than N ms from the one
    /// before prints where that time went (harness only; unset: nothing).
    slow_ms: Option<f32>,
    /// The slow frames' lines, for a bug report (see `slow_keep`).
    pub slow: crate::slow_keep::Kept,
    /// The slow line also names the slowest render frame and the game's
    /// HLE calls since the frame before (off in unit tests).
    slow_extras: bool,
    /// What the player was doing and what held the game since the last game
    /// frame, for the slow line.
    pub doing: Doing,
    /// The slow frame before, for the time between two.
    last_slow: Option<Instant>,
}

/// What goes on around a game frame ([`Timing::doing`]).
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Doing {
    /// The camera is turned (mouse, stick or gyro).
    pub turning: bool,
    /// The left stick (or its keys) is pushed.
    pub walking: bool,
    /// A load warm-up held the game (`crate::load_warm`).
    pub warm_up: bool,
}

impl Doing {
    fn words(self) -> String {
        let l: Vec<&str> = [(self.turning, "turning"), (self.walking, "walking"), (self.warm_up, "held for a load warm-up")].into_iter().filter(|(on, _)| *on).map(|(_, w)| w).collect();
        l.join(", ")
    }
}

/// Every game-frame and shown-frame interval of a perf test, with the
/// frames the test's own saves (screenshots, bug reports) stalled marked.
#[derive(Default)]
pub struct Record {
    start: Option<Instant>,
    /// (seconds since the start, interval ms, during a harness save).
    pub ticks: Vec<(f64, f32, bool)>,
    pub shown: Vec<(f64, f32, bool)>,
    /// Spans the harness's own saves took (plus 50 ms for the render
    /// thread to catch up).
    harness: Vec<(Instant, Instant)>,
}

/// A game frame later than this is a missed tick (half a 60 Hz tick late).
const LATE_MS: f32 = 25.0;
/// The load window also lasts until no shown picture is further than this
/// from the one before (three ticks): after a load the game frames settle
/// first, the pictures ~0.2 s later (first ray tracing builds, DLSS made,
/// texture pack uploads: 52-78 ms pictures at 0.66-0.8 s in run18's arena
/// with DLSS, which were that run's shown 0.1% low). Slow play (native 4K
/// path tracing, 35-45 ms pictures) and in-between judder stay in play;
/// at most `SHOWN_SETTLE` more game frames are waited for.
const SHOWN_LATE_MS: f32 = 50.0;
const SHOWN_SETTLE: usize = 120;

impl Record {
    pub fn new() -> Self {
        Record { start: Some(Instant::now()), ..Default::default() }
    }

    /// A harness save ran from `from` to `to`: frames overlapping it are
    /// left out of the play figures.
    pub fn harness(&mut self, from: Instant, to: Instant) {
        let to = to + Duration::from_millis(50);
        self.harness.push((from, to));
        let Some(start) = self.start else { return };
        for list in [&mut self.ticks, &mut self.shown] {
            for e in list.iter_mut().rev().take(8) {
                let end = start + Duration::from_secs_f64(e.0);
                let begin = end.checked_sub(Duration::from_secs_f64(f64::from(e.1) / 1000.0)).unwrap_or(end);
                if begin < to && end > from {
                    e.2 = true;
                }
            }
        }
    }

    fn push(&mut self, shown: bool, now: Instant, ms: f32) {
        let Some(start) = self.start else { return };
        let begin = now.checked_sub(Duration::from_secs_f64(f64::from(ms) / 1000.0)).unwrap_or(now);
        let h = self.harness.iter().any(|&(a, b)| begin < b && now > a);
        let e = (now.saturating_duration_since(start).as_secs_f64(), ms, h);
        if shown {
            self.shown.push(e);
        } else {
            self.ticks.push(e);
        }
    }

    /// The play figures: the load window (until the first second of
    /// steady 60 Hz game frames with no shown picture over two ticks
    /// apart), then the lows over the rest with the harness frames left
    /// out; then the load window's own figures and the lows of everything
    /// (load included) for comparison.
    pub fn summary(&self) -> Vec<String> {
        let start_of = |e: &(f64, f32, bool)| e.0 - f64::from(e.1) / 1000.0;
        let steady = |si: usize| -> bool {
            let w = &self.ticks[si..si + 60];
            if !w.iter().all(|e| e.1 <= LATE_MS) {
                return false;
            }
            let (a, b) = (start_of(&w[0]), w[59].0);
            self.shown.iter().filter(|e| e.0 > a && e.0 <= b && !e.2).all(|e| e.1 <= SHOWN_LATE_MS)
        };
        let Some(gi) = self.ticks.windows(60).position(|w| w.iter().all(|e| e.1 <= LATE_MS)) else {
            return vec![format!("load: never steady at 60 ({} game frames recorded)", self.ticks.len())];
        };
        let si = (gi..(gi + SHOWN_SETTLE).min(self.ticks.len().saturating_sub(59))).find(|&si| steady(si)).unwrap_or(gi);
        // The steady second starts where its first interval began.
        let from = start_of(&self.ticks[si]);
        let play = |v: &[(f64, f32, bool)]| -> (Vec<f32>, usize) {
            let mut out = Vec::new();
            let mut left = 0;
            for e in v.iter().filter(|e| e.0 > from) {
                if e.2 {
                    left += 1;
                } else {
                    out.push(e.1);
                }
            }
            (out, left)
        };
        let (t, th) = play(&self.ticks);
        let (s, sh) = play(&self.shown);
        let missed = t.iter().filter(|&&ms| ms > LATE_MS).count();
        let worst = |v: &[f32]| v.iter().copied().fold(0.0f32, f32::max);
        let load = |v: &[(f64, f32, bool)]| -> Vec<f32> { v.iter().filter(|e| e.0 <= from && !e.2).map(|e| e.1).collect() };
        let all = |v: &[(f64, f32, bool)]| -> Vec<f32> { v.iter().filter(|e| !e.2).map(|e| e.1).collect() };
        let (lt, ls) = (load(&self.ticks), load(&self.shown));
        let (at, als) = (all(&self.ticks), all(&self.shown));
        let over = |v: &[f32], ms: f32| v.iter().filter(|&&x| x > ms).count();
        vec![
            format!(
                "load: {:.0} ms until steady 60 (the first second with every game frame under {LATE_MS} ms and every shown picture under {SHOWN_LATE_MS} ms)",
                from.max(0.0) * 1000.0
            ),
            format!(
                "play ({:.0} s, {} game frames, {} shown, {} + {} harness frames left out): game 1% low {:.1} FPS, 0.1% low {:.1} FPS, worst {:.1} ms, missed ticks {}; shown 1% low {:.1} FPS, 0.1% low {:.1} FPS, worst {:.1} ms; shown 0.01% low {:.1} FPS, over 16.7 ms {}, over 20 ms {}",
                self.ticks.last().map_or(0.0, |e| e.0) - from,
                t.len(),
                s.len(),
                th,
                sh,
                low_fps(t.iter().copied(), 0.01),
                low_fps(t.iter().copied(), 0.001),
                worst(&t),
                missed,
                low_fps(s.iter().copied(), 0.01),
                low_fps(s.iter().copied(), 0.001),
                worst(&s),
                low_fps(s.iter().copied(), 0.0001),
                over(&s, 16.7),
                over(&s, 20.0)
            ),
            format!(
                "load window ({:.0} ms): {} game frames, worst {:.1} ms, {} over {LATE_MS} ms; {} shown, worst {:.1} ms, {} over {SHOWN_LATE_MS} ms",
                from.max(0.0) * 1000.0,
                lt.len(),
                worst(&lt),
                over(&lt, LATE_MS),
                ls.len(),
                worst(&ls),
                over(&ls, SHOWN_LATE_MS)
            ),
            format!(
                "all-in (load window included, harness frames left out): game 1% low {:.1} FPS, 0.1% low {:.1} FPS, worst {:.1} ms; shown 1% low {:.1} FPS, 0.1% low {:.1} FPS, worst {:.1} ms",
                low_fps(at.iter().copied(), 0.01),
                low_fps(at.iter().copied(), 0.001),
                worst(&at),
                low_fps(als.iter().copied(), 0.01),
                low_fps(als.iter().copied(), 0.001),
                worst(&als)
            ),
        ]
    }

    /// Every interval as CSV: kind (game/shown), seconds since the load,
    /// ms, harness (1 = a harness save stalled it).
    pub fn csv(&self) -> String {
        let mut out = String::from("kind,t_s,ms,harness\n");
        for (kind, v) in [("game", &self.ticks), ("shown", &self.shown)] {
            for e in v.iter() {
                out += &format!("{kind},{:.4},{:.3},{}\n", e.0, e.1, u8::from(e.2));
            }
        }
        out
    }
}

struct Live {
    sums: [Duration; PARTS],
    ticks: u32,
    /// New pictures shown (game frames and in-between frames).
    shown: u32,
    redraws: u32,
    since: Instant,
    gpu: Duration,
    gpu_frames: u32,
    native_tris: u64,
    ps2_tris: u64,
    native_on: bool,
    vu1_runs: u64,
    gs_draws: u64,
}

impl Live {
    fn new() -> Self {
        Live {
            sums: [Duration::ZERO; PARTS],
            ticks: 0,
            shown: 0,
            redraws: 0,
            since: Instant::now(),
            gpu: Duration::ZERO,
            gpu_frames: 0,
            native_tris: 0,
            ps2_tris: 0,
            vu1_runs: 0,
            gs_draws: 0,
            native_on: false,
        }
    }
}

impl Timing {
    pub fn new() -> Self {
        Timing {
            sums: [Duration::ZERO; PARTS],
            ticks: 0,
            redraws: 0,
            since: Instant::now(),
            live: Live::new(),
            intervals: std::collections::VecDeque::with_capacity(HISTORY),
            last_tick: None,
            ps2_totals: None,
            stats: PerfStats::default(),
            shown_intervals: std::collections::VecDeque::with_capacity(HISTORY),
            last_shown: None,
            record: None,
            tick_parts: [Duration::ZERO; PARTS],
            slow_ms: std::env::var("SOR_PERF_SLOW_MS").ok().and_then(|v| v.trim().parse().ok()),
            slow_extras: true,
            doing: Doing::default(),
            last_slow: None,
            slow: Default::default(),
        }
    }

    /// Runs `f`, adding its time to `part`.
    pub fn time<T>(&mut self, part: Part, f: impl FnOnce() -> T) -> T {
        let t = Instant::now();
        let r = f();
        let d = t.elapsed();
        self.sums[part as usize] += d;
        self.live.sums[part as usize] += d;
        self.tick_parts[part as usize] += d;
        r
    }

    /// Adds time measured elsewhere (a worker thread) to `part`.
    pub fn add(&mut self, part: Part, d: Duration) {
        self.sums[part as usize] += d;
        self.live.sums[part as usize] += d;
        self.tick_parts[part as usize] += d;
    }

    /// The game step's time in this tick so far.
    pub fn sim_total(&self) -> Duration {
        self.tick_parts[Part::Sim as usize]
    }

    /// GPU time of drawn frames (see `crate::gpu_timer`).
    pub fn add_gpu(&mut self, frames: &[Duration]) {
        for d in frames {
            self.live.gpu += *d;
            self.live.gpu_frames += 1;
        }
    }

    /// Triangles one frame drew natively and through the PS2 path.
    /// The front end's running totals of VU1 program runs and GS model
    /// draws (`sor_gfx::Stats`); counts what changed since the last call.
    pub fn add_ps2_work(&mut self, vu1_runs: u64, gs_draws: u64) {
        let (v, g) = self.ps2_totals.replace((vu1_runs, gs_draws)).unwrap_or((vu1_runs, gs_draws));
        // (Totals restart after a snapshot load.)
        self.live.vu1_runs += vu1_runs.saturating_sub(v);
        self.live.gs_draws += gs_draws.saturating_sub(g);
    }

    pub fn add_triangles(&mut self, native: u64, ps2: u64, native_on: bool) {
        self.live.native_tris += native;
        self.live.ps2_tris += ps2;
        self.live.native_on |= native_on;
    }

    /// The `SOR_PERF_SLOW_MS` line for a game frame `ms` after the one
    /// before (None: not slow or not asked for); starts the next frame's sums.
    fn slow_line(&mut self, ms: f32, now: Instant) -> Option<String> {
        let doing = std::mem::take(&mut self.doing);
        let parts = std::mem::replace(&mut self.tick_parts, [Duration::ZERO; PARTS]);
        let limit = self.slow_ms?;
        // Taken every frame, so a slow one names only its own.
        let rt = if self.slow_extras { sor_native::rt::take_slow_frame() } else { None };
        let (render, hle, jobs, add, sim) = if self.slow_extras {
            (
                sor_render::slowest_render_frame(),
                sor_platform::hle_stats::take(),
                sor_render::thread::take_slow_jobs(),
                sor_render::slowest_add_native(),
                sor_machine::slow_parts::take(),
            )
        } else {
            (None, String::new(), String::new(), None, String::new())
        };
        if ms <= limit {
            return None;
        }
        let t = self.record.as_ref().and_then(|r| r.start).map(|s| s.elapsed().as_secs_f64());
        let mut line = format!("perf slow tick: {ms:.1} ms");
        if let Some(t) = t {
            line += &format!(" at {t:.2} s");
        }
        // A steady time between spikes points at work on a timer.
        if let Some(l) = self.last_slow.replace(now) {
            line += &format!(" ({:.2} s after the one before)", now.saturating_duration_since(l).as_secs_f64());
        }
        if doing != Doing::default() {
            line += &format!(" [{}]", doing.words());
        }
        let mut sum = Duration::ZERO;
        for (i, name) in NAMES.iter().enumerate() {
            if !parts[i].is_zero() {
                line += &format!(" {name} {:.1}", parts[i].as_secs_f64() * 1000.0);
                sum += parts[i];
            }
        }
        line += &format!(" other {:.1}", (f64::from(ms) - sum.as_secs_f64() * 1000.0).max(0.0));
        if let Some(r) = render {
            line += &format!(" | {r}");
        }
        if !hle.is_empty() {
            line += &format!(" | game asked:{hle}");
        }
        if !jobs.is_empty() {
            line += &format!(" | render jobs:{jobs}");
        }
        if !sim.is_empty() {
            line += &format!(" | sim parts:{sim} (the rest of sim: game code, guest threads)");
        }
        if let Some(a) = add {
            line += &format!(" | {a}");
        }
        if let Some(r) = rt {
            line += &format!(" | {r}");
        }
        Some(line)
    }

    pub fn tick(&mut self) {
        self.ticks += 1;
        self.live.ticks += 1;
        let now = Instant::now();
        if let Some(t) = self.last_tick.replace(now) {
            // Over a second between frames is the game standing still (a
            // menu, the window dragged), not a slow frame.
            if now - t > Duration::from_secs(1) {
                return;
            }
            if self.intervals.len() == HISTORY {
                self.intervals.pop_front();
            }
            let ms = (now - t).as_secs_f32() * 1000.0;
            if let Some(line) = self.slow_line(ms, now) {
                if !crate::slow_keep::quiet() {
                    println!("{line}");
                }
                self.slow.push(now, line);
            }
            self.intervals.push_back(ms);
            if let Some(r) = self.record.as_mut() {
                r.push(false, now, ms);
            }
        }
    }

    /// The newest `n` game-frame intervals in ms, oldest first.
    pub fn recent(&self, n: usize) -> impl Iterator<Item = f32> + '_ {
        self.intervals.iter().skip(self.intervals.len().saturating_sub(n)).copied()
    }

    /// Counts a new picture (a game frame's or an in-between one).
    pub fn shown(&mut self) {
        self.live.shown += 1;
    }

    /// A new picture came on screen at `now`: when the GPU had finished it,
    /// not when it was handed over or its present returned (those come 25
    /// and 8 ms apart by turns where the pictures are 16.7 apart).
    pub fn shown_at(&mut self, now: Instant) {
        // (Even pacing's times may be a little ahead of the clock.)
        let now = self.last_shown.map_or(now, |t| t.max(now));
        if let Some(t) = self.last_shown.replace(now) {
            if now - t > Duration::from_secs(1) {
                return;
            }
            if self.shown_intervals.len() == HISTORY {
                self.shown_intervals.pop_front();
            }
            let ms = (now - t).as_secs_f32() * 1000.0;
            self.shown_intervals.push_back(ms);
            if let Some(r) = self.record.as_mut() {
                r.push(true, now, ms);
            }
        }
    }

    /// Counts a window redraw and prints the averages every 10 seconds.
    pub fn redraw(&mut self) {
        self.redraws += 1;
        self.live.redraws += 1;
        self.refresh_stats();
        let elapsed = self.since.elapsed();
        if elapsed < Duration::from_secs(10) {
            return;
        }
        let secs = elapsed.as_secs_f64();
        let per = |i: usize, n: u32| self.sums[i].as_secs_f64() * 1000.0 / f64::from(n.max(1));
        let mut line = format!(
            "reforged: timing over {secs:.0}s: {:.1} game frames/s, {:.1} redraws/s; ms per game frame:",
            f64::from(self.ticks) / secs,
            f64::from(self.redraws) / secs
        );
        for i in PER_TICK {
            line += &format!(" {} {:.2}", NAMES[i], per(i, self.ticks));
        }
        line += "; ms per redraw:";
        for i in PER_REDRAW {
            line += &format!(" {} {:.2}", NAMES[i], per(i, self.redraws));
        }
        println!("{line}");
        self.sums = [Duration::ZERO; PARTS];
        self.ticks = 0;
        self.redraws = 0;
        self.since = Instant::now();
    }

    /// Recomputes the overlay's numbers every half second.
    fn refresh_stats(&mut self) {
        let l = &self.live;
        let elapsed = l.since.elapsed();
        if elapsed < Duration::from_millis(500) {
            return;
        }
        let secs = elapsed.as_secs_f64();
        let ms = |d: Duration, n: u32| (d.as_secs_f64() * 1000.0 / f64::from(n.max(1))) as f32;
        let s = &l.sums;
        let total_tris = l.native_tris + l.ps2_tris;
        self.stats = PerfStats {
            serial: self.stats.serial + 1,
            fps: (f64::from(l.shown.max(l.ticks)) / secs) as f32,
            frame_ms: match l.shown.max(l.ticks) {
                0 => (secs * 1000.0) as f32,
                n => (secs * 1000.0 / f64::from(n)) as f32,
            },
            game_fps: (f64::from(l.ticks) / secs) as f32,
            low1_fps: one_percent_low(self.intervals.iter().copied()),
            low01_fps: low_fps(self.intervals.iter().copied(), 0.001),
            missed_ticks: self.intervals.iter().filter(|&&ms| ms > LATE_MS).count() as u32,
            shown_low1_fps: low_fps(self.shown_intervals.iter().copied(), 0.01),
            shown_low01_fps: low_fps(self.shown_intervals.iter().copied(), 0.001),
            sim_ms: ms(s[Part::Sim as usize], l.ticks),
            handoff_ms: ms(s[Part::Frontend as usize], l.ticks),
            vu1_ms: ms(s[Part::Vu1 as usize], l.ticks),
            gs_ms: ms(s[Part::Gs as usize], l.ticks),
            vu1_runs: (l.vu1_runs as f64 / f64::from(l.ticks.max(1))) as f32,
            gs_draws: (l.gs_draws as f64 / f64::from(l.ticks.max(1))) as f32,
            render_ms: ms(s[Part::Execute as usize] + s[Part::Present as usize], l.ticks),
            gpu_ms: (l.gpu_frames > 0).then(|| ms(l.gpu, l.gpu_frames)),
            present_ms: ms(s[Part::Acquire as usize] + s[Part::Show as usize], l.redraws),
            redraws: (f64::from(l.redraws) / secs) as f32,
            native_share: (l.native_on && total_tris > 0).then(|| l.native_tris as f32 / total_tris as f32),
        };
        self.live = Live::new();
    }
}

/// Frames a second over the slowest 1% of `intervals` (ms): the mean of
/// that slowest 1% (at least one frame) turned into a rate.
pub fn one_percent_low(intervals: impl Iterator<Item = f32>) -> f32 {
    low_fps(intervals, 0.01)
}

/// Frames a second over the slowest `share` of `intervals` (ms; 0.01 =
/// the 1% low, 0.001 = the 0.1% low; at least one frame).
pub fn low_fps(intervals: impl Iterator<Item = f32>, share: f64) -> f32 {
    let mut v: Vec<f32> = intervals.collect();
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| b.total_cmp(a));
    let n = ((v.len() as f64 * share) as usize).max(1);
    let mean = v[..n].iter().sum::<f32>() / n as f32;
    if mean > 0.0 { 1000.0 / mean } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SOR_PERF_SLOW_MS: a slow frame names its parts; a quick one or no
    /// limit prints nothing, and each frame starts its sums afresh.
    #[test]
    fn slow_tick_line_names_the_parts() {
        let t0 = Instant::now();
        let mut t = Timing::new();
        t.slow_ms = None;
        t.slow_extras = false;
        t.add(Part::Sim, Duration::from_millis(30));
        assert_eq!(t.slow_line(40.0, t0), None);
        t.slow_ms = Some(25.0);
        t.add(Part::Execute, Duration::from_millis(5));
        assert_eq!(t.slow_line(20.0, t0), None);
        t.add(Part::Sim, Duration::from_millis(30));
        t.add(Part::Execute, Duration::from_millis(4));
        t.doing = Doing { turning: true, walking: true, warm_up: false };
        let l = t.slow_line(40.0, t0).expect("slow");
        assert_eq!(l, "perf slow tick: 40.0 ms [turning, walking] sim 30.0 execute 4.0 other 6.0");
        let later = t0 + Duration::from_millis(2100);
        assert_eq!(t.slow_line(40.0, later).expect("slow"), "perf slow tick: 40.0 ms (2.10 s after the one before) other 40.0");
    }

    #[test]
    fn one_percent_low_takes_the_slowest_frames() {
        // 990 frames at 16.7 ms and 10 at 50 ms: the slowest 1% is the 10.
        let v = std::iter::repeat_n(16.7, 990).chain(std::iter::repeat_n(50.0, 10));
        assert!((one_percent_low(v) - 20.0).abs() < 0.01);
        assert_eq!(one_percent_low(std::iter::empty()), 0.0);
        // Fewer than 100 frames: the single slowest.
        assert!((one_percent_low([10.0, 20.0].into_iter()) - 50.0).abs() < 0.01);
    }

    /// The play figures start after the load freeze and leave out the
    /// harness's own saves.
    #[test]
    fn record_summary_skips_the_load_and_harness_frames() {
        let mut r = Record { start: Some(Instant::now()), ..Default::default() };
        let mut t = 0.0f64;
        let mut add = |r: &mut Record, ms: f32, h: bool| {
            t += f64::from(ms) / 1000.0;
            r.ticks.push((t, ms, h));
        };
        // Load: a 900 ms freeze and some slow frames.
        for ms in [900.0, 40.0, 16.7, 50.0] {
            add(&mut r, ms, false);
        }
        for _ in 0..2000 {
            add(&mut r, 16.7, false);
        }
        add(&mut r, 180.0, true); // a harness save
        for _ in 0..997 {
            add(&mut r, 16.7, false);
        }
        add(&mut r, 30.0, false); // one real hitch in play
        let s = r.summary();
        assert!(s[0].starts_with("load: 1007 ms"), "{}", s[0]);
        assert!(s[1].contains("2998 game frames") && s[1].contains("1 + 0 harness"), "{}", s[1]);
        assert!(s[1].contains("worst 30.0 ms") && s[1].contains("missed ticks 1"), "{}", s[1]);
        // 0.1% of 2998 = the 2 slowest: (30 + 16.7) / 2 ms.
        assert!(s[1].contains("0.1% low 42.8 FPS"), "{}", s[1]);
        assert_eq!(r.csv().lines().count(), 1 + 3003);
        assert!(s[2].starts_with("load window (1007 ms): 4 game frames, worst 900.0 ms, 3 over"), "{}", s[2]);
        assert!(s[3].contains("worst 900.0 ms"), "{}", s[3]);
        // 0.1% of 1000 frames is the single slowest.
        assert!((low_fps(std::iter::repeat_n(16.0, 999).chain([40.0]), 0.001) - 25.0).abs() < 0.01);
    }

    /// The load window lasts until the pictures settle too: game frames
    /// steady while the first pictures after a load still stall.
    #[test]
    fn load_window_waits_for_the_pictures() {
        let mut r = Record { start: Some(Instant::now()), ..Default::default() };
        let (mut t, mut st) = (0.0f64, 0.0f64);
        for i in 0..1200 {
            let ms = if i == 0 { 300.0 } else { 16.7 };
            t += f64::from(ms) / 1000.0;
            r.ticks.push((t, ms, false));
        }
        // Pictures: 70 ms stalls for the first 0.6 s of steady game frames,
        // then a 25 ms in-between pair now and then in play.
        let mut i = 0;
        while st < t {
            let ms = if st < 0.9 && i % 6 == 5 { 70.0 } else if i % 40 == 39 { 25.0 } else { 16.7 };
            st += f64::from(ms) / 1000.0;
            r.shown.push((st, ms, false));
            i += 1;
        }
        let s = r.summary();
        let load: f64 = s[0].trim_start_matches("load: ").split(' ').next().unwrap().parse().unwrap();
        assert!(load >= 850.0, "{}", s[0]);
        assert!(s[1].contains("shown 1% low") && s[1].contains("worst 25.0 ms;") && s[1].ends_with("over 20 ms 29"), "{}", s[1]);
        assert!(s[2].contains("worst 70.0 ms"), "{}", s[2]);
        assert!(s[3].contains("worst 300.0 ms"), "{}", s[3]);
    }

    #[test]
    fn history_is_bounded() {
        let mut t = Timing::new();
        for _ in 0..HISTORY + 50 {
            t.tick();
        }
        assert_eq!(t.intervals.len(), HISTORY);
        assert_eq!(t.recent(GRAPH_SAMPLES).count(), GRAPH_SAMPLES);
    }
}
