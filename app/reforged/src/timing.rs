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
        }
    }

    /// Runs `f`, adding its time to `part`.
    pub fn time<T>(&mut self, part: Part, f: impl FnOnce() -> T) -> T {
        let t = Instant::now();
        let r = f();
        let d = t.elapsed();
        self.sums[part as usize] += d;
        self.live.sums[part as usize] += d;
        r
    }

    /// Adds time measured elsewhere (a worker thread) to `part`.
    pub fn add(&mut self, part: Part, d: Duration) {
        self.sums[part as usize] += d;
        self.live.sums[part as usize] += d;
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
            self.intervals.push_back((now - t).as_secs_f32() * 1000.0);
        }
    }

    /// The newest `n` game-frame intervals in ms, oldest first.
    pub fn recent(&self, n: usize) -> impl Iterator<Item = f32> + '_ {
        self.intervals.iter().skip(self.intervals.len().saturating_sub(n)).copied()
    }

    /// Counts a new picture on screen (a game frame's or an in-between one).
    pub fn shown(&mut self) {
        self.live.shown += 1;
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
    let mut v: Vec<f32> = intervals.collect();
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| b.total_cmp(a));
    let n = (v.len() / 100).max(1);
    let mean = v[..n].iter().sum::<f32>() / n as f32;
    if mean > 0.0 { 1000.0 / mean } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_percent_low_takes_the_slowest_frames() {
        // 990 frames at 16.7 ms and 10 at 50 ms: the slowest 1% is the 10.
        let v = std::iter::repeat_n(16.7, 990).chain(std::iter::repeat_n(50.0, 10));
        assert!((one_percent_low(v) - 20.0).abs() < 0.01);
        assert_eq!(one_percent_low(std::iter::empty()), 0.0);
        // Fewer than 100 frames: the single slowest.
        assert!((one_percent_low([10.0, 20.0].into_iter()) - 50.0).abs() < 0.01);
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
