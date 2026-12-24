//! GPU time per part of a frame, from timestamp queries written between
//! the renderer's steps. Each mark's time is the GPU time since the mark
//! before it in the same frame, so it names the work that just ran ("after
//! X"). Frames between ticks are summed apart.
//!
//! Always on, cheaply: one presented frame in [`EVERY`] is timed and read
//! back later through buffer mapping (never by waiting), and the last
//! table is kept for bug reports ([`gpu_profile_text`]). `SOR_GPU_PROF=1`:
//! every frame, and the table goes to stderr every 60 timed frames.
//! `SOR_GPU_LOG=FILE`: every frame, one CSV line each ([`gpu_log_epoch`]),
//! to find which frames took the GPU long and in which step.

use crate::Renderer;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Marks per timed frame.
const N: u32 = 512;
/// Timed frames that can wait for their read-back at once.
const RING: usize = 3;
/// One presented frame in this many is timed (without `SOR_GPU_PROF`).
const EVERY: u64 = 8;

/// Timed frames that can wait at once with `SOR_GPU_LOG`: none is missed when
/// the GPU falls behind.
const RING_LOG: usize = 8;

/// The step from a submit in the middle of a frame to the next work: the GPU
/// may stand idle there until the frame's rest is recorded. Listed, but not
/// part of the frame's time (in-between frames are paced by that).
pub(crate) const WAIT: &str = "waiting for the CPU";

/// The last table (see [`gpu_profile_text`]).
static TEXT: Mutex<String> = Mutex::new(String::new());

/// GPU time by step, ms per frame, for bug reports: one line for game
/// frames, one for in-between frames. Empty until enough frames were timed.
pub fn gpu_profile_text() -> String {
    TEXT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// GPU time of one frame, ms, smoothed: [game frames, in-between frames]
/// (None until one was timed). For pacing in-between frames.
static FRAME_MS: Mutex<[Option<f32>; 2]> = Mutex::new([None, None]);

/// See [`FRAME_MS`].
pub fn gpu_frame_ms() -> [Option<f32>; 2] {
    *FRAME_MS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Forgets the in-between frames' time: the next one timed counts alone.
pub fn forget_between_gpu_ms() {
    FRAME_MS.lock().unwrap_or_else(|e| e.into_inner())[1] = None;
}

static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// The moment `SOR_GPU_LOG`'s `handed` column counts from (the app's own
/// logs share it). Its first call counts.
pub fn gpu_log_epoch(t: std::time::Instant) {
    let _ = EPOCH.set(t);
}

/// `SOR_GPU_LOG`'s file, with its header line.
fn gpu_log() -> Option<std::io::BufWriter<std::fs::File>> {
    use std::io::Write;
    let mut f = std::io::BufWriter::new(std::fs::File::create(sor_fast::env::var_os("SOR_GPU_LOG")?).ok()?);
    // `handed`: the frame's last work given to the GPU (ms); `start`, `end`:
    // its first and last mark on the GPU's own clock (ms); `busy`: between
    // them, without the waits for the CPU; `steps`: ms after each `=`.
    writeln!(f, "kind,handed,start,end,busy,steps").ok()?;
    Some(f)
}

struct Slot {
    set: gpu::QuerySet,
    resolve: gpu::Buffer,
    read: gpu::Buffer,
    busy: Arc<AtomicBool>,
}

/// One timed frame waiting for its read-back.
struct Waiting {
    slot: usize,
    labels: Vec<&'static str>,
    between: bool,
    /// A hidden replay of a load warm-up: not counted.
    untimed: bool,
    /// When its last work went to the GPU.
    handed: std::time::Instant,
    ready: Arc<AtomicBool>,
}

pub(crate) struct GpuProf {
    slots: Vec<Slot>,
    /// The slot this frame's marks go to (none: frame not timed).
    cur: Option<usize>,
    labels: Vec<&'static str>,
    waiting: Vec<Waiting>,
    every: u64,
    shown: u64,
    verbose: bool,
    period: f32,
    frames: [u32; 2],
    sums: [BTreeMap<&'static str, (f64, u32)>; 2],
    totals: [f64; 2],
    log: Option<std::io::BufWriter<std::fs::File>>,
    log_lines: u32,
}

impl GpuProf {
    pub(crate) fn new(device: &gpu::Device, queue: &gpu::Queue) -> Option<GpuProf> {
        if sor_fast::env::var("SOR_GPU_PROF").is_ok_and(|v| v == "0") || !device.features().contains(gpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let verbose = sor_fast::env::var_os("SOR_GPU_PROF").is_some();
        let log = gpu_log();
        let buf = |usage, label| device.create_buffer(&gpu::BufferDescriptor { label: Some(label), size: u64::from(N) * 8, usage, mapped_at_creation: false });
        let slots = (0..if log.is_some() { RING_LOG } else { RING })
            .map(|_| Slot {
                set: device.create_query_set(&gpu::QuerySetDescriptor { label: Some("gpu prof"), ty: gpu::QueryType::Timestamp, count: N }),
                resolve: buf(gpu::BufferUsages::QUERY_RESOLVE | gpu::BufferUsages::COPY_SRC, "gpu prof resolve"),
                read: buf(gpu::BufferUsages::MAP_READ | gpu::BufferUsages::COPY_DST, "gpu prof read"),
                busy: Arc::new(AtomicBool::new(false)),
            })
            .collect();
        Some(GpuProf {
            slots,
            cur: None,
            labels: Vec::new(),
            waiting: Vec::new(),
            every: if verbose || log.is_some() { 1 } else { EVERY },
            shown: 0,
            verbose,
            period: queue.get_timestamp_period(),
            frames: [0; 2],
            sums: Default::default(),
            totals: [0.0; 2],
            log,
            log_lines: 0,
        })
    }

    /// Picks a free slot for the next frame when it is one to time.
    fn next_frame(&mut self) {
        self.labels.clear();
        self.cur = None;
        self.shown += 1;
        // Spread out, not every eighth: game frames and the pictures between
        // come in a fixed order, and one kind would never be timed.
        if self.every > 1 && self.shown.wrapping_mul(0x9e37_79b9_7f4a_7c15) >= u64::MAX / self.every {
            return;
        }
        self.cur = self.slots.iter().position(|s| !s.busy.load(Ordering::Acquire));
        if let Some(i) = self.cur {
            self.slots[i].busy.store(true, Ordering::Release);
        }
    }

    /// Adds up the frames whose read-back arrived.
    fn collect(&mut self) {
        let mut i = 0;
        while i < self.waiting.len() {
            if !self.waiting[i].ready.load(Ordering::Acquire) {
                i += 1;
                continue;
            }
            let w = self.waiting.swap_remove(i);
            let s = &self.slots[w.slot];
            let n = w.labels.len();
            let ts: Vec<u64> = match s.read.slice(..).get_mapped_range() {
                Ok(d) => d[..n * 8].chunks(8).map(|c| u64::from_le_bytes(c.try_into().unwrap_or_default())).collect(),
                Err(_) => Vec::new(),
            };
            s.read.unmap();
            s.busy.store(false, Ordering::Release);
            if w.untimed {
                continue;
            }
            let k = w.between as usize;
            let period = f64::from(self.period);
            let ms = |a: u64, b: u64| b.saturating_sub(a) as f64 * period / 1e6;
            if ts.len() == n && n >= 2 && ms(ts[0], ts[n - 1]) < 1000.0 {
                for j in 1..n {
                    let e = self.sums[k].entry(w.labels[j]).or_default();
                    e.0 += ms(ts[j - 1], ts[j]);
                    e.1 += 1;
                }
                let idle: f64 = (1..n).filter(|&j| w.labels[j] == WAIT).map(|j| ms(ts[j - 1], ts[j])).sum();
                let total = ms(ts[0], ts[n - 1]) - idle;
                self.totals[k] += total;
                if let Some(f) = self.log.as_mut() {
                    use std::io::Write;
                    let mut steps: BTreeMap<&str, f64> = BTreeMap::new();
                    for j in 1..n {
                        *steps.entry(w.labels[j]).or_default() += ms(ts[j - 1], ts[j]);
                    }
                    let steps: Vec<String> = steps.iter().filter(|(_, t)| **t >= 0.05).map(|(l, t)| format!("{l}={t:.2}")).collect();
                    let handed = EPOCH.get().map_or(0.0, |e| w.handed.saturating_duration_since(*e).as_secs_f64() * 1000.0);
                    let at = |t: u64| t as f64 * period / 1e6;
                    let _ = writeln!(f, "{},{handed:.3},{:.3},{:.3},{total:.3},{}", if w.between { "between" } else { "game" }, at(ts[0]), at(ts[n - 1]), steps.join(";"));
                    self.log_lines += 1;
                    if self.log_lines % 120 == 0 {
                        let _ = f.flush();
                    }
                }
                self.frames[k] += 1;
                let mut f = FRAME_MS.lock().unwrap_or_else(|e| e.into_inner());
                let t = total as f32;
                f[k] = Some(f[k].map_or(t, |o| (o * 3.0 + t) / 4.0));
            }
        }
        if self.frames[0] + self.frames[1] >= 60 {
            let mut lines = Vec::new();
            for k in 0..2 {
                if self.frames[k] == 0 {
                    continue;
                }
                let f = f64::from(self.frames[k]);
                let mut rows: Vec<_> = std::mem::take(&mut self.sums[k]).into_iter().collect();
                rows.sort_by(|a, b| b.1 .0.total_cmp(&a.1 .0));
                let list: Vec<String> = rows.iter().filter(|r| r.1 .0 / f >= 0.01).map(|(l, (t, c))| format!("{l} {:.2} ({:.1}x)", t / f, f64::from(*c) / f)).collect();
                lines.push(format!(
                    "GPU by step, {} frames ({} timed): {:.2} ms/frame; {}",
                    if k == 0 { "game" } else { "in-between" },
                    self.frames[k],
                    self.totals[k] / f,
                    list.join(", ")
                ));
                self.totals[k] = 0.0;
                self.frames[k] = 0;
            }
            if self.verbose {
                for l in &lines {
                    eprintln!("{l}");
                }
            }
            *TEXT.lock().unwrap_or_else(|e| e.into_inner()) = lines.join("\n");
        }
    }
}

/// [`Renderer::gmark`] where other parts of the renderer are borrowed.
pub(crate) fn mark(prof: &mut Option<GpuProf>, enc: &mut gpu::CommandEncoder, label: &'static str) {
    let Some(p) = prof.as_mut() else { return };
    let Some(slot) = p.cur else { return };
    let i = p.labels.len() as u32;
    if i < N {
        enc.write_timestamp(&p.slots[slot].set, i);
        p.labels.push(label);
    }
}

impl Renderer {
    /// After a step whose work is on the queue before the frame's rest is
    /// recorded (full-screen passes on Direct3D 12, see `fs_hook`): ends its
    /// time here, and counts what follows until the next work as [`WAIT`].
    pub(crate) fn gmark_wait(&mut self, enc: &mut gpu::CommandEncoder) {
        #[cfg(windows)]
        if self.gprof.as_ref().is_some_and(|p| p.cur.is_some()) && matches!(self.scene.rhi.as_ref(), Some(crate::native_scene::Rhi::Dx12(_))) {
            let done = std::mem::replace(enc, self.device.create_command_encoder(&Default::default()));
            self.submit_with_native(done);
            self.gmark(enc, WAIT);
        }
        #[cfg(not(windows))]
        let _ = enc;
    }

    /// A timestamp in `enc` closing the work recorded since the last mark.
    pub(crate) fn gmark(&mut self, enc: &mut gpu::CommandEncoder, label: &'static str) {
        mark(&mut self.gprof, enc, label);
    }

    /// [`gmark`] in an encoder of its own (no encoder at hand).
    pub(crate) fn gmark_now(&mut self, label: &'static str) {
        if self.gprof.as_ref().is_none_or(|p| p.cur.is_none()) {
            return;
        }
        let mut enc = self.device.create_command_encoder(&Default::default());
        self.gmark(&mut enc, label);
        self.queue.submit([enc.finish()]);
    }

    /// What a command is, for marks.
    pub(crate) fn gprof_label(&self, c: &sor_gs::Command) -> &'static str {
        use sor_gs::Command;
        match c {
            Command::Draw(_) => "gs draw",
            Command::MemWrite { .. } => "mem write",
            Command::MemRead(_) => "mem read",
            Command::VSync { .. } => "frame end",
            Command::Native { frame, anchor, .. } => match self.native.get(frame).and_then(|f| f.entries.get(*anchor as usize)).map(|e| &e.item) {
                Some(sor_native::Item::Models(_)) => "models",
                Some(sor_native::Item::Model(_)) => "model",
                Some(sor_native::Item::Stage(_)) => "stage",
                Some(sor_native::Item::Sprites(_)) => "sprites",
                Some(sor_native::Item::Movie(_)) => "movie",
                Some(sor_native::Item::Post(_)) => "post",
                Some(sor_native::Item::Water(_)) => "water",
                Some(sor_native::Item::Ui(_) | sor_native::Item::Hud(_)) => "ui",
                Some(sor_native::Item::Fx(_)) => "fx",
                Some(sor_native::Item::Shadows(_)) => "shadows",
                Some(sor_native::Item::Frame(_)) => "frame op",
                None => "native (missing)",
            },
        }
    }

    /// After a presented frame: asks for its marks back (when it was
    /// timed), adds up the frames whose marks arrived, and picks whether
    /// the next frame is timed.
    pub(crate) fn gprof_end(&mut self, between: bool) {
        let untimed = between && self.untimed_replay;
        let Some(p) = self.gprof.as_mut() else { return };
        if let Some(slot) = p.cur.take() {
            let labels = std::mem::take(&mut p.labels);
            let n = labels.len() as u32;
            if n >= 2 {
                let s = &p.slots[slot];
                let mut enc = self.device.create_command_encoder(&Default::default());
                enc.resolve_query_set(&s.set, 0..n, &s.resolve, 0);
                enc.copy_buffer_to_buffer(&s.resolve, 0, &s.read, 0, u64::from(n) * 8);
                self.queue.submit([enc.finish()]);
                let ready = Arc::new(AtomicBool::new(false));
                let r = Arc::clone(&ready);
                s.read.map_async(gpu::MapMode::Read, .., move |_| r.store(true, Ordering::Release));
                p.waiting.push(Waiting { slot, labels, between, untimed, handed: std::time::Instant::now(), ready });
            } else {
                p.slots[slot].busy.store(false, Ordering::Release);
            }
        }
        let _ = self.device.poll(gpu::PollType::Poll);
        let p = self.gprof.as_mut().expect("checked");
        p.collect();
        p.next_frame();
    }
}
