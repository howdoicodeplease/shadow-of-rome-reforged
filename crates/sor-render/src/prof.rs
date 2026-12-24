//! Fine render-thread timing (`SOR_RENDER_STATS=1`): inclusive time spent
//! in named parts of `execute`, printed with the render stats line. Each
//! part is timed by a guard that adds its elapsed time when dropped, so
//! nested parts overlap (a part's time includes the parts it calls).

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Instant;

/// The parts timed.
#[derive(Clone, Copy)]
pub(crate) enum Part {
    /// Native items handed to Vulkan/DX12 (`rhi_flush`: prepare + encode).
    RhiFlush,
    /// Native combat effects (`efx_draw` + `efx_flush`).
    Efx,
    /// GS-path draws (`draw`), everything included.
    Draw,
    /// Texture decode on first use (`TexRef::get`).
    TexGet,
    /// Texture upload to the GPU (`upload`).
    Upload,
    /// Frame buffer read as a texture (`target_as_texture`).
    TargetTex,
    /// Batched GS draws recorded into a pass (`flush`).
    Flush,
    /// Target lookup / creation (`ensure_target`).
    EnsureTarget,
    /// Clamp pass before a blend that reads the frame buffer.
    Clamp,
    /// Bind group creation.
    Bind,
    /// Native 2D lists expanded into draws (`expand_native_ui`).
    NativeUi,
    /// Native items queued (`draw_native`, without RhiFlush).
    DrawNative,
    /// `draw_models`: per-draw prep (clone, view, textures, pack maps).
    ModelsPrep,
    /// `draw_models`: ray tracing collect (`rt_collect_models`).
    ModelsRt,
    /// `draw_models`: photo + ground notes (footprints skin feet).
    ModelsNote,
    /// `draw_models`: encode into the scene (`scene_encode`).
    ModelsEncode,
    /// Ray tracing run (`rt_run`).
    RtRun,
    /// TAA / DLSS resolve (`taa_resolve`).
    Taa,
    /// The sky (`sky_run`).
    Sky,
    /// The frame's clears and display copy (`draw_frame_op`).
    FrameOp,
    /// Post effects (`draw_post`).
    Post,
    /// High-resolution text and button pictures made (`font`, `prompts`).
    TextArt,
}

pub(crate) const PARTS: usize = 22;
const NAMES: [&str; PARTS] = [
    "rhi-flush", "efx", "draw", "tex-get", "upload", "target-tex", "flush", "ensure-target",
    "clamp", "bind", "native-ui", "draw-native", "models-prep", "models-rt", "models-note", "models-encode",
    "rt-run", "taa", "sky", "frame-op", "post", "text-art",
];

thread_local! {
    static SUM: Cell<[u64; PARTS]> = const { Cell::new([0; PARTS]) };
    static COUNT: Cell<[u64; 4]> = const { Cell::new([0; 4]) };
}

/// Counters: 0 textures uploaded, 1 texels uploaded, 2 mip levels made
/// on the CPU, 3 spare.
pub(crate) fn count(i: usize, n: u64) {
    if on() {
        COUNT.with(|c| {
            let mut a = c.get();
            a[i] += n;
            c.set(a);
        });
    }
}

static ON: AtomicU8 = AtomicU8::new(2);

fn on() -> bool {
    match ON.load(Ordering::Relaxed) {
        0 => false,
        1 => true,
        _ => {
            let v = sor_fast::env::var_os("SOR_RENDER_STATS").is_some() || sor_fast::env::var_os("SOR_PERF_SLOW_MS").is_some();
            ON.store(v as u8, Ordering::Relaxed);
            v
        }
    }
}

/// Times its part until dropped.
pub(crate) struct Guard(Option<(Part, Instant)>);

pub(crate) fn time(p: Part) -> Guard {
    Guard(on().then(|| (p, Instant::now())))
}

impl Drop for Guard {
    fn drop(&mut self) {
        if let Some((p, t)) = self.0 {
            let ns = t.elapsed().as_nanos() as u64;
            SUM.with(|s| {
                let mut a = s.get();
                a[p as usize] += ns;
                s.set(a);
            });
        }
    }
}

/// The parts' ms per frame over `frames` frames, and resets them.
pub(crate) fn take(frames: f64) -> String {
    let a = SUM.with(|s| s.replace([0; PARTS]));
    let mut out = String::from("render parts ms/frame:");
    for (n, v) in NAMES.iter().zip(a) {
        out.push_str(&format!(" {n} {:.2}", v as f64 / 1e6 / frames));
    }
    let c = COUNT.with(|c| c.replace([0; 4]));
    out.push_str(&format!(
        "; uploads/frame {:.1} ({:.0} K texels, {:.1} CPU mip levels)",
        c[0] as f64 / frames,
        c[1] as f64 / frames / 1000.0,
        c[2] as f64 / frames
    ));
    out
}

thread_local! {
    /// Loads on the render thread: [pack items, pack ns, hd items, hd ns].
    static LOADS: Cell<[u64; 4]> = const { Cell::new([0; 4]) };
}

/// A pack (0) or detailed-model (1) load that ran on the render thread.
pub(crate) fn load(kind: usize, ns: u64) {
    if slow_on() {
        LOADS.with(|c| {
            let mut a = c.get();
            a[kind * 2] += 1;
            a[kind * 2 + 1] += ns;
            c.set(a);
        });
    }
}

static SLOW_ON: AtomicU8 = AtomicU8::new(2);

/// `SOR_PERF_SLOW_MS` set: render frames are watched (see `watch`).
fn slow_on() -> bool {
    match SLOW_ON.load(Ordering::Relaxed) {
        0 => false,
        1 => true,
        _ => {
            let v = sor_fast::env::var_os("SOR_PERF_SLOW_MS").is_some();
            SLOW_ON.store(v as u8, Ordering::Relaxed);
            v
        }
    }
}

/// The slowest watched render frame since `take_slowest` (ms, its line).
static SLOWEST: std::sync::Mutex<Option<(f64, String)>> = std::sync::Mutex::new(None);

thread_local! {
    /// Where the native drawing is: (step, since), and each step's time in
    /// this watched frame (with `SOR_PERF_SLOW_MS`).
    static STEP: Cell<Option<(&'static str, Instant)>> = const { Cell::new(None) };
    static STEPS: std::cell::RefCell<Vec<(&'static str, u64, u64)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The native drawing enters `name`: the time since the last call goes to
/// the step named then. Steps don't nest; `step("")` ends the last one.
pub(crate) fn step(name: &'static str) {
    if !slow_on() {
        return;
    }
    let now = Instant::now();
    if let Some((n, t)) = STEP.with(|s| s.replace((!name.is_empty()).then_some((name, now)))) {
        let ns = now.duration_since(t).as_nanos() as u64;
        STEPS.with(|s| {
            let mut s = s.borrow_mut();
            match s.iter_mut().find(|e| e.0 == n) {
                Some(e) => {
                    e.1 += ns;
                    e.2 += 1;
                }
                None => s.push((n, ns, 1)),
            }
        });
    }
}

/// Ends the running step when a function returns, however it does.
pub(crate) struct Steps;

impl Drop for Steps {
    fn drop(&mut self) {
        step("");
    }
}

/// Watches one `execute` until dropped: with `SOR_PERF_SLOW_MS` the frame's
/// time, the parts it spent it in and its loads are kept when it is the
/// slowest since the last `take_slowest`.
pub(crate) struct Watch(Option<(Instant, [u64; PARTS], [u64; 4], [u64; 4], Vec<(&'static str, u64, u64)>)>);

/// Device work since the start: sor-gpu's kinds and the native renderer's
/// own pipelines (DX12 only).
fn device_work() -> Vec<(&'static str, u64, u64)> {
    let mut v = gpu::dx12_work_totals();
    let (ns, n) = sor_native_rhi::dx12_pipelines_made();
    v.push(("driver_pipelines", ns, n));
    v
}

pub(crate) fn watch() -> Watch {
    if slow_on() {
        STEPS.with(|s| s.borrow_mut().clear());
    }
    Watch(slow_on().then(|| (Instant::now(), SUM.with(|s| s.get()), COUNT.with(|c| c.get()), LOADS.with(|c| c.get()), device_work())))
}

impl Drop for Watch {
    fn drop(&mut self) {
        let Some((t, s0, c0, l0, d0)) = self.0.take() else { return };
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let mut g = SLOWEST.lock().unwrap_or_else(|e| e.into_inner());
        if g.as_ref().is_some_and(|(w, _)| *w >= ms) {
            return;
        }
        let (s1, c1, l1) = (SUM.with(|s| s.get()), COUNT.with(|c| c.get()), LOADS.with(|c| c.get()));
        let mut line = format!("render frame {ms:.1} ms:");
        let mut parts: Vec<(&str, f64)> = NAMES.iter().zip(s0.iter().zip(s1)).map(|(n, (a, b))| (*n, b.saturating_sub(*a) as f64 / 1e6)).filter(|p| p.1 >= 0.5).collect();
        parts.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (n, v) in parts.iter().take(6) {
            line += &format!(" {n} {v:.1}");
        }
        let mut steps = STEPS.with(|s| s.borrow().clone());
        steps.retain(|s| s.1 >= 300_000);
        steps.sort_by(|a, b| b.1.cmp(&a.1));
        if !steps.is_empty() {
            line += "; native steps:";
            for (n, ns, c) in steps.iter().take(8) {
                line += &format!(" {n} {:.1} (x{c})", *ns as f64 / 1e6);
            }
        }
        let up = c1[0].saturating_sub(c0[0]);
        if up > 0 {
            line += &format!("; {up} uploads {} K texels", c1[1].saturating_sub(c0[1]) / 1000);
        }
        let l: Vec<u64> = (0..4).map(|i| l1[i].saturating_sub(l0[i])).collect();
        if l[0] + l[2] > 0 {
            line += &format!("; loads pack {} {:.1} ms, hd {} {:.1} ms", l[0], l[1] as f64 / 1e6, l[2], l[3] as f64 / 1e6);
        }
        let mut dev: Vec<(&str, f64, u64)> = d0
            .iter()
            .zip(device_work())
            .map(|(a, b)| (b.0, b.1.saturating_sub(a.1) as f64 / 1e6, b.2.saturating_sub(a.2)))
            .filter(|p| p.1 >= 0.5)
            .collect();
        dev.sort_by(|a, b| b.1.total_cmp(&a.1));
        if !dev.is_empty() {
            line += "; device:";
            for (n, v, c) in dev.iter().take(8) {
                line += &format!(" {n} {v:.1} (x{c})");
            }
        }
        *g = Some((ms, line));
    }
}

/// The slowest watched render frame's line since the last call.
pub fn take_slowest() -> Option<String> {
    SLOWEST.lock().unwrap_or_else(|e| e.into_inner()).take().map(|(_, l)| l)
}

/// The slowest `Renderer::add_native` since `take_add_native` (ms, its line).
static SLOW_ADD: std::sync::Mutex<Option<(f64, String)>> = std::sync::Mutex::new(None);

/// Times `Renderer::add_native`'s parts (`SOR_PERF_SLOW_MS`): model meshes,
/// level meshes, held textures, forget; with the frame's counts.
pub(crate) struct AddNative {
    t: Option<(Instant, Instant)>,
    parts: [f64; 4],
    what: String,
}

impl AddNative {
    pub(crate) fn start(f: &sor_native::NativeFrame) -> Self {
        if !on() {
            return AddNative { t: None, parts: [0.0; 4], what: String::new() };
        }
        let tex_kb: usize = f.textures.iter().map(|t| t.texels.len() * 4).sum::<usize>() / 1024;
        let what = format!(
            "frame {}: {} meshes, {} level meshes, {} textures {} KB, {} forget",
            f.frame,
            f.uploads.len(),
            f.stage_uploads.len(),
            f.textures.len(),
            tex_kb,
            f.forget.len()
        );
        let now = Instant::now();
        AddNative { t: Some((now, now)), parts: [0.0; 4], what }
    }

    pub(crate) fn lap(&mut self, i: usize) {
        if let Some((_, last)) = &mut self.t {
            let now = Instant::now();
            self.parts[i] += (now - *last).as_secs_f64() * 1000.0;
            *last = now;
        }
    }

    pub(crate) fn done(self) {
        let Some((t0, _)) = self.t else { return };
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        if ms < 2.0 {
            return;
        }
        let [m, l, t, g] = self.parts;
        let line = format!("add native {ms:.1} ms ({}): meshes {m:.1} level {l:.1} textures {t:.1} forget {g:.1}", self.what);
        let mut s = SLOW_ADD.lock().unwrap_or_else(|e| e.into_inner());
        if s.as_ref().is_none_or(|(w, _)| ms > *w) {
            *s = Some((ms, line));
        }
    }
}

pub fn take_add_native() -> Option<String> {
    SLOW_ADD.lock().unwrap_or_else(|e| e.into_inner()).take().map(|(_, l)| l)
}
