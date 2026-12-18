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
}

pub(crate) const PARTS: usize = 16;
const NAMES: [&str; PARTS] = [
    "rhi-flush", "efx", "draw", "tex-get", "upload", "target-tex", "flush", "ensure-target",
    "clamp", "bind", "native-ui", "draw-native", "models-prep", "models-rt", "models-note", "models-encode",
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
            let v = std::env::var_os("SOR_RENDER_STATS").is_some();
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
