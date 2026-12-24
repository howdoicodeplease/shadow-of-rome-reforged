//! Temporal anti-aliasing (TAA) on the native 3D, and the hooks the
//! vendor upscalers share with it (jitter, motion vectors, history,
//! camera cuts; see `sor_native::upscale`).
//!
//! How a frame goes, with anti-aliasing on:
//!
//! 1. **Jitter.** Each real frame moves every native model and level part
//!    by a sub-pixel offset (Halton 2,3, `sor_native::upscale::jitter`),
//!    so over a few frames each pixel sees several points of its area.
//! 2. **Motion vectors.** Native models and levels are drawn through the
//!    wgpu backend with a motion attachment per frame buffer: last frame's
//!    position minus this one's, in GS pixels, per part (`PartKey`
//!    history, skinned joints included). Pixels no native 3D covers keep
//!    zero motion. (The Vulkan/D3D12 recorders have no motion attachment
//!    yet, so with anti-aliasing on these items go through wgpu, which
//!    draws them identically: `tests/match_wgpu.rs`.)
//! 3. **Resolve at the display copy.** The game shows the previous frame:
//!    each frame starts with a copy of the frame buffer into the displayed
//!    buffer (`Item::Frame` Copy). That copy reads the finished scene with
//!    its motion, so the resolve runs there: the frame buffer, blended with
//!    the history moved by the motion vectors (Catmull-Rom), the history
//!    clipped to the current neighbourhood's colour box (YCoCg variance
//!    clipping) so moving things and particles do not ghost. The display
//!    copy then copies the resolved picture.
//! 4. **The HUD stays crisp.** Anti-aliasing turns the UI layer on
//!    (`ui_layer`): the HUD, menus and text are drawn into their own layer,
//!    never jittered or blended with history, and laid over the picture
//!    when presenting.
//! 5. **Camera cuts** (more than 45 degrees of turn or a jump in one frame,
//!    or a level with none of last frame's parts) drop the history.
//!
//! In-between frames (`replay`) resolve against the last real frame's
//! history without replacing it, with the real frame's jitter.

use sor_fast::HashMap;

use sor_native::items::{Mat4, PartKey};

use crate::{Renderer, TARGET_FORMAT};

/// The anti-aliasing / upscaling choice (F1 > Display > Anti-aliasing).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AntiAliasing {
    /// The PS2's picture: no jitter, no history.
    #[default]
    Off,
    /// Built-in TAA (WGSL, any GPU).
    Taa,
    /// NVIDIA DLSS (DLAA at Native quality, Super Resolution below it),
    /// when built with the `dlss` feature on an NVIDIA GPU under Vulkan;
    /// otherwise FSR 1.
    Dlss,
    /// AMD FSR through AMD's SDK (`sor_upscale::ffx`): FSR 4 where the GPU
    /// and driver have it, FSR 3.1 on any other GPU (Steam Deck, NVIDIA,
    /// Intel). Native AA at Native quality. Without the SDK's libraries:
    /// FSR 1.
    Fsr,
    /// Intel XeSS (`sor_upscale::xess`; Arc, and other GPUs through its
    /// DP4a path). Without `libxess.dll`: FSR 1.
    Xess,
    /// The built-in AMD FSR 1 (EASU upscale + sharpening, WGSL, any GPU and
    /// any OS) after TAA at the render resolution; at Native quality the
    /// same as TAA.
    Fsr1,
}

/// Render resolution for the upscalers (F1 > Display > Upscaling).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpscaleQuality {
    /// The output resolution (DLSS: DLAA).
    Native,
    /// 67% per axis.
    #[default]
    Quality,
    /// 58%.
    Balanced,
    /// 50%.
    Performance,
    /// 33%.
    UltraPerformance,
}

impl UpscaleQuality {
    pub const ALL: [UpscaleQuality; 5] = [
        UpscaleQuality::Native,
        UpscaleQuality::Quality,
        UpscaleQuality::Balanced,
        UpscaleQuality::Performance,
        UpscaleQuality::UltraPerformance,
    ];

    /// Render size per axis as a share of the output's.
    pub fn ratio(self) -> f32 {
        match self {
            UpscaleQuality::Native => 1.0,
            UpscaleQuality::Quality => 1.0 / 1.5,
            UpscaleQuality::Balanced => 1.0 / 1.72,
            UpscaleQuality::Performance => 0.5,
            UpscaleQuality::UltraPerformance => 1.0 / 3.0,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            UpscaleQuality::Native => "native",
            UpscaleQuality::Quality => "quality",
            UpscaleQuality::Balanced => "balanced",
            UpscaleQuality::Performance => "performance",
            UpscaleQuality::UltraPerformance => "ultra",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "native" | "dlaa" | "100" => Some(UpscaleQuality::Native),
            "quality" | "67" => Some(UpscaleQuality::Quality),
            "balanced" | "58" => Some(UpscaleQuality::Balanced),
            "performance" | "50" => Some(UpscaleQuality::Performance),
            "ultra" | "ultra_performance" | "ultraperformance" | "33" => Some(UpscaleQuality::UltraPerformance),
            _ => None,
        }
    }

    /// NGX `PerfQualityValue`.
    pub(crate) fn ngx(self) -> i32 {
        match self {
            UpscaleQuality::Performance => 0,
            UpscaleQuality::Balanced => 1,
            UpscaleQuality::Quality => 2,
            UpscaleQuality::UltraPerformance => 3,
            UpscaleQuality::Native => 5,
        }
    }
}

impl AntiAliasing {
    pub const ALL: [AntiAliasing; 6] =
        [AntiAliasing::Off, AntiAliasing::Taa, AntiAliasing::Dlss, AntiAliasing::Fsr, AntiAliasing::Xess, AntiAliasing::Fsr1];

    pub fn name(self) -> &'static str {
        match self {
            AntiAliasing::Off => "off",
            AntiAliasing::Taa => "taa",
            AntiAliasing::Dlss => "dlss",
            AntiAliasing::Fsr => "fsr",
            AntiAliasing::Xess => "xess",
            AntiAliasing::Fsr1 => "fsr1",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "0" | "none" => Some(AntiAliasing::Off),
            "taa" | "on" | "1" => Some(AntiAliasing::Taa),
            "dlss" | "dlaa" => Some(AntiAliasing::Dlss),
            "fsr" | "fsr4" | "fsr3" => Some(AntiAliasing::Fsr),
            "xess" => Some(AntiAliasing::Xess),
            "fsr1" => Some(AntiAliasing::Fsr1),
            _ => None,
        }
    }
}

/// Whether this build has DLSS (Cargo feature `dlss`).
pub fn dlss_built() -> bool {
    cfg!(feature = "dlss")
}

const MOTION_FORMAT: gpu::TextureFormat = sor_native::backend::MOTION_FORMAT;

/// Motion-vector value of texels no native 3D drew (motion blur without
/// anti-aliasing; `blur.wgsl` reads anything past half of it as none).
pub(crate) const MOTION_NONE: f32 = 60000.0;

/// A frame buffer's motion vectors (same size as its texture).
struct Motion {
    _tex: gpu::Texture,
    view: gpu::TextureView,
    size: (u32, u32),
    /// Renderer frame and replay count it was last cleared at (each
    /// in-between frame of a tick clears it again).
    cleared: (u64, u64),
    /// Real frame (`Taa::ticks`) native 3D last wrote it.
    drawn: u64,
    /// The depth buffer drawn with it (DLSS reads it).
    zkey: u32,
}

/// Game frames a spare DLSS feature is kept for since the last change of size.
const SPARE_KEEP: u64 = 3600;

/// The resolved pictures: two in turn (read last, write next), and a
/// scratch one for in-between frames (which must not replace history).
struct History {
    _texs: [gpu::Texture; 3],
    views: [gpu::TextureView; 3],
    size: (u32, u32),
    /// Index of the last committed picture (0 or 1).
    cur: usize,
    valid: bool,
}

#[derive(Default)]
pub(crate) struct Taa {
    pub mode: AntiAliasing,
    /// Motion vectors by (frame buffer, in-between frame): in-between
    /// frames write their own, so a real frame's survive them for its
    /// display copy (which runs after them: the game shows the previous
    /// frame).
    motion: HashMap<(u32, bool), Motion>,
    history: Option<History>,
    pipe: Option<(gpu::RenderPipeline, gpu::BindGroupLayout, gpu::Sampler)>,
    sharpen_pipe: Option<gpu::RenderPipeline>,
    /// Holds the picture at 1 before an upscaler reads it
    /// ([`Renderer::upscaler_range`]).
    range_pipe: Option<gpu::RenderPipeline>,
    /// Display values to linear light and back, around DLSS in HDR mode
    /// ([`Renderer::light_copy`]), with the picture each one draws.
    light: [Option<(gpu::RenderPipeline, gpu::Texture, gpu::TextureView)>; 2],
    /// The sharpened picture the display copy reads.
    shown: Option<(gpu::Texture, gpu::TextureView)>,
    shown_idle: crate::upscale::Idle,
    /// `ticks` when `dlss` and `dlss_spare` last changed places.
    dlss_swapped: u64,
    /// Real frames jittered so far (picks the Halton phase).
    index: u64,
    /// Renderer frame whose jitter/cut was decided, and its jitter (render
    /// pixels).
    pub(crate) started: Option<u64>,
    jitter_px: [f32; 2],
    /// Level and model parts' screen matrices last real frame (cut check).
    prev_ws: HashMap<PartKey, Mat4>,
    cur_ws: HashMap<PartKey, Mat4>,
    /// The next resolve starts over (a cut, a size change, a mode change).
    pub(crate) reset: bool,
    /// Whether the UI layer was on before anti-aliasing turned it on.
    ui_before: bool,
    /// Vendor upscalers (`sor-upscale`): NGX for this device, the DLSS
    /// feature / FSR / XeSS context for the current size, their output, and
    /// why the chosen one can't run (then TAA / FSR 1 is used).
    dlss_sdk: Option<std::sync::Arc<std::sync::Mutex<sor_upscale::Sdk>>>,
    pub(crate) dlss: Option<sor_upscale::Dlss>,
    /// The DLSS feature used before `dlss` (another render/output size),
    /// kept so a tick that flips size (a fallback tick resolving the
    /// PS2-shaped buffer) and back does not remake it each time: making
    /// one stalls for up to seconds. `SOR_DLSS_SIZES=1`: one feature only.
    pub(crate) dlss_spare: Option<sor_upscale::Dlss>,
    /// DLSS sizes waiting to last a few game frames before a feature is
    /// made for them (`sor_native_rhi::settle`; TAA meanwhile).
    dlss_settle: sor_native_rhi::settle::Settle<([u32; 2], [u32; 2], i32)>,
    pub(crate) fsr: Option<sor_upscale::ffx::Fsr>,
    pub(crate) xess: Option<sor_upscale::xess::Xess>,
    dlss_out: Option<(gpu::Texture, gpu::TextureView)>,
    /// The picture Ray Reconstruction upscaled (`Renderer::rr_up_resolve`).
    pub(crate) rr_out: Option<(gpu::Texture, gpu::TextureView)>,
    /// It took the last picture, not the upscaler.
    pub(crate) by_rr: bool,
    pub dlss_error: Option<String>,
    pub dlss_frames: u64,
    /// Upscaler resolution and its result for the present
    /// (`crate::upscale`).
    pub quality: UpscaleQuality,
    /// Sharpening after the resolve, 0 (none) to 1 (F1 > Display >
    /// Sharpening); `SOR_TAA_SHARPEN` overrides it.
    pub sharpen: f32,
    pub(crate) up: crate::upscale::UpState,
    /// Renderer frame of the last resolve with 3D (menus go native).
    pub last_3d: u64,
    /// Real frames run (motion buffers count as recent by these, not by
    /// renderer frames, which in-between frames add to).
    pub(crate) ticks: u64,
    /// Time of pictures in game ticks: a real frame's display copy shows
    /// tick `real_copies`, an in-between frame `real_copies + alpha`.
    /// Motion vectors are one tick long; the resolve scales them by the
    /// time since the picture DLSS saw last (`t_dlss`) or since the TAA
    /// history (`t_hist`).
    real_copies: u64,
    t_dlss: Option<f64>,
    t_hist: Option<f64>,
    /// The real picture's depth, saved before an in-between frame draws
    /// over the one PC depth buffer (`taa_save_real_depth`): the real
    /// picture is resolved at its display copy, after the in-between was
    /// drawn, and DLSS/FSR/XeSS read depth (the in-between's depth was half
    /// a tick off the picture: edges several pixels apart while turning).
    real_z: Option<(gpu::Texture, gpu::TextureView, u32)>,
    real_z_saved: bool,
    /// In an in-between frame: whether its 3D has been drawn yet (its
    /// first display copy shows the restored real picture and is not
    /// anti-aliased again).
    pub(crate) replay_drawn: bool,
    /// For SOR_RENDER_STATS: resolves, resets, cuts.
    pub resolves: u64,
    pub resets: u64,
    pub cuts: u64,
}


/// Turn of more than 45 degrees, or a move of more than this many world
/// units (~cm), in one frame is a cut.
const CUT_MOVE: f32 = 800.0;

/// Whether the camera cut between two screen matrices of the same part.
pub(crate) fn is_cut(prev: &Mat4, cur: &Mat4) -> bool {
    use sor_native::interp::{inverse, mul};
    let Some(inv) = inverse(cur) else { return true };
    let m = mul(prev, &inv);
    // Rows of the 3x3 part, normalised (a zoom changes their length).
    let row = |r: usize| {
        let v = [m[r][0], m[r][1], m[r][2]];
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if l > 1e-6 { [v[0] / l, v[1] / l, v[2] / l] } else { [0.0; 3] }
    };
    let trace = row(0)[0] + row(1)[1] + row(2)[2];
    if !trace.is_finite() || trace < 1.0 + 2.0 * 45f32.to_radians().cos() {
        return true;
    }
    // How far the eye moved. The translation of `m` is not that: `m` turns
    // about the frame's origin, so a camera orbiting the player far from
    // the world's origin "moved" by distance x angle, and a quick turn in
    // the arena (10 degrees a frame) counted as a cut every frame, which
    // threw away the anti-aliasing history (DLSS/TAA reset each frame:
    // a soft, swimming picture while turning). SOR_TAA_CUT=old = that.
    if !cut_old() {
        if let (Some(a), Some(b)) = (eye(prev), eye(cur)) {
            let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            return (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() > CUT_MOVE;
        }
    }
    let w = if m[3][3].abs() > 1e-6 { m[3][3] } else { 1.0 };
    let t = [m[3][0] / w, m[3][1] / w, m[3][2] / w];
    (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt() > CUT_MOVE
}

fn cut_old() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_TAA_CUT").is_ok_and(|v| v.trim() == "old"))
}

/// The eye of a perspective screen matrix (row vectors): the one point
/// whose x, y and w all come out 0. `None` without perspective.
fn eye(ws: &Mat4) -> Option<[f32; 3]> {
    // p . col_c + row3_c = 0 for c in x, y, w: A^T p = b.
    let cols = [0usize, 1, 3];
    let a: [[f64; 3]; 3] = std::array::from_fn(|j| std::array::from_fn(|i| f64::from(ws[i][cols[j]])));
    let b: [f64; 3] = std::array::from_fn(|j| -f64::from(ws[3][cols[j]]));
    let det = |m: &[[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let d = det(&a);
    // Scale-aware singularity test (no perspective: the w column is constant).
    let norm: f64 = a.iter().flatten().map(|x| x.abs()).fold(0.0, f64::max);
    if !d.is_finite() || d.abs() <= 1e-9 * norm.powi(3) {
        return None;
    }
    let p: [f64; 3] = std::array::from_fn(|k| {
        let mut m = a;
        for (r, row) in m.iter_mut().enumerate() {
            row[k] = b[r];
        }
        det(&m) / d
    });
    p.iter().all(|x| x.is_finite()).then(|| p.map(|x| x as f32))
}

const SHADER: &str = r#"
struct U {
    // xy: GS pixels -> texels (motion scale); zw: 1 / size.
    k: vec4<f32>,
    // x: weight of the new frame; y: 1 = no history (reset).
    w: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var cur: texture_2d<f32>;
@group(0) @binding(2) var mv: texture_2d<f32>;
@group(0) @binding(3) var hist: texture_2d<f32>;
@group(0) @binding(4) var smp: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}

fn ycocg(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        0.25 * c.r + 0.5 * c.g + 0.25 * c.b,
        0.5 * c.r - 0.5 * c.b,
        -0.25 * c.r + 0.5 * c.g - 0.25 * c.b);
}

fn rgb(y: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(y.x + y.y - y.z, y.x + y.z, y.x - y.y - y.z);
}

fn load(t: texture_2d<f32>, p: vec2<i32>) -> vec4<f32> {
    let d = vec2<i32>(textureDimensions(t)) - 1;
    return textureLoad(t, clamp(p, vec2<i32>(0), d), 0);
}

// History at `uv`, Catmull-Rom with 5 bilinear taps (keeps it sharp).
fn history(uv: vec2<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(hist));
    let p = uv * size;
    let c = floor(p - 0.5) + 0.5;
    let f = p - c;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let o12 = w2 / w12;
    let t0 = (c - 1.0) / size;
    let t3 = (c + 2.0) / size;
    let t12 = (c + o12) / size;
    var s = vec3<f32>(0.0);
    s += textureSampleLevel(hist, smp, vec2<f32>(t12.x, t0.y), 0.0).rgb * w12.x * w0.y;
    s += textureSampleLevel(hist, smp, vec2<f32>(t0.x, t12.y), 0.0).rgb * w0.x * w12.y;
    s += textureSampleLevel(hist, smp, vec2<f32>(t12.x, t12.y), 0.0).rgb * w12.x * w12.y;
    s += textureSampleLevel(hist, smp, vec2<f32>(t3.x, t12.y), 0.0).rgb * w3.x * w12.y;
    s += textureSampleLevel(hist, smp, vec2<f32>(t12.x, t3.y), 0.0).rgb * w12.x * w3.y;
    let n = w12.x * w0.y + w0.x * w12.y + w12.x * w12.y + w3.x * w12.y + w12.x * w3.y;
    return max(s / n, vec3<f32>(0.0));
}

// Clips `h` towards the box centre until it is inside the box.
fn clip_box(h: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>) -> vec3<f32> {
    let c = 0.5 * (hi + lo);
    let e = 0.5 * (hi - lo) + 1e-5;
    let v = h - c;
    let a = abs(v / e);
    let m = max(a.x, max(a.y, a.z));
    if (m > 1.0) {
        return c + v / m;
    }
    return h;
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(pos.xy));
    let c = load(cur, p);
    if (u.w.y > 0.5) {
        return c;
    }
    // Neighbourhood colour box (YCoCg mean +- 1.25 sigma, within min/max)
    // and the longest motion around (keeps edges of moving things).
    var m1 = vec3<f32>(0.0);
    var m2 = vec3<f32>(0.0);
    var lo = vec3<f32>(1e9);
    var hi = vec3<f32>(-1e9);
    var v = vec2<f32>(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let q = p + vec2<i32>(x, y);
            let s = ycocg(load(cur, q).rgb);
            m1 += s;
            m2 += s * s;
            lo = min(lo, s);
            hi = max(hi, s);
            let m = load(mv, q).xy;
            if (dot(m, m) > dot(v, v)) {
                v = m;
            }
        }
    }
    let mean = m1 / 9.0;
    let sigma = sqrt(max(m2 / 9.0 - mean * mean, vec3<f32>(0.0)));
    let blo = max(lo, mean - 1.25 * sigma);
    let bhi = min(hi, mean + 1.25 * sigma);
    // Motion is last frame minus this one, in GS pixels.
    let back = pos.xy + v * u.k.xy;
    let uv = back * u.k.zw;
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) {
        return c;
    }
    let h = rgb(clip_box(ycocg(history(uv)), blo, bhi));
    // Fast motion trusts the new frame more (less smear).
    let speed = length(v * u.k.xy);
    let a = clamp(u.w.x + speed * 0.01, u.w.x, 0.5);
    // Luma weights: bright edges do not flicker.
    let wc = a / (1.0 + ycocg(c.rgb).x);
    let wh = (1.0 - a) / (1.0 + ycocg(h).x);
    let o = (c.rgb * wc + h * wh) / (wc + wh);
    return vec4<f32>(o, c.a);
}
"#;

/// Weight of the new frame in the blend (0.1: about ten frames of history).
const NEW_WEIGHT: f32 = 0.1;

/// Sharpening after the resolve (contrast-adaptive, after AMD's CAS):
/// gives back the detail the jitter and history blend soften. 0 = none,
/// 1 = most. `SOR_TAA_SHARPEN` overrides it.
const SHARPEN: f32 = 0.5;

const SHARPEN_SHADER: &str = r#"
struct U {
    // x: sharpness 0..1, y: 1 = what is above white is kept (DLSS in HDR mode).
    k: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var src: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}

fn load(p: vec2<i32>) -> vec4<f32> {
    let d = vec2<i32>(textureDimensions(src)) - 1;
    return textureLoad(src, clamp(p, vec2<i32>(0), d), 0);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(pos.xy));
    let e4 = load(p);
    let e = clamp(e4.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let b = clamp(load(p + vec2<i32>(0, -1)).rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let d = clamp(load(p + vec2<i32>(-1, 0)).rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let f = clamp(load(p + vec2<i32>(1, 0)).rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let h = clamp(load(p + vec2<i32>(0, 1)).rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let mn = min(e, min(min(b, d), min(f, h)));
    let mx = max(e, max(max(b, d), max(f, h)));
    // Less sharpening where the contrast is already high (no halos).
    let amp = sqrt(clamp(min(mn, 1.0 - mx) / max(mx, vec3<f32>(1e-4)), vec3<f32>(0.0), vec3<f32>(1.0)));
    let peak = -1.0 / mix(8.0, 5.0, clamp(u.k.x, 0.0, 1.0));
    let w = amp * peak;
    let o = (e + (b + d + f + h) * w) / (1.0 + 4.0 * w);
    return vec4<f32>(clamp(o, vec3<f32>(0.0), vec3<f32>(1.0)) + max(e4.rgb - 1.0, vec3<f32>(0.0)) * u.k.y, e4.a);
}
"#;

/// Drawn with a `Min` blend: every channel of the picture at most 1.
const RANGE_SHADER: &str = r#"
@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}
@fragment
fn fs() -> @location(0) vec4<f32> {
    return vec4<f32>(1.0);
}
"#;

/// The picture as linear light (`fs_light`) or display values again
/// (`fs_display`), with the same gamma as the tone mapping.
const LIGHT_SHADER: &str = r#"
@group(0) @binding(0) var src: texture_2d<f32>;
@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}
@fragment
fn fs_light(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = textureLoad(src, vec2<i32>(pos.xy), 0);
    return vec4<f32>(pow(max(c.rgb, vec3<f32>(0.0)), vec3<f32>(2.2)), c.a);
}
@fragment
fn fs_display(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = textureLoad(src, vec2<i32>(pos.xy), 0);
    return vec4<f32>(pow(max(c.rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)), c.a);
}
"#;

/// What an upscaler is given where flames add up to more than white
/// (`SOR_UPSCALE_RANGE`).
#[derive(Clone, Copy, PartialEq)]
enum Range {
    /// `0`: the picture as it is.
    Raw,
    /// The picture held at white ([`Renderer::upscaler_range`]).
    Held,
    /// `hdr`: DLSS in its HDR mode, on linear light, so nothing is cut off.
    /// FSR and XeSS get the held picture.
    Hdr,
}

fn range() -> Range {
    static R: std::sync::OnceLock<Range> = std::sync::OnceLock::new();
    *R.get_or_init(|| match std::env::var("SOR_UPSCALE_RANGE").as_deref().map(str::trim) {
        Ok("0") => Range::Raw,
        Ok("hdr") => Range::Hdr,
        _ => Range::Held,
    })
}

impl Taa {
    /// A motion target and the key of the depth buffer drawn with it
    /// (frame generation, `framegen`).
    pub(crate) fn motion_target(&self, mkey: (u32, bool)) -> Option<(gpu::TextureView, u32)> {
        self.motion.get(&mkey).map(|m| (m.view.clone(), m.zkey))
    }

    /// This real frame's sub-pixel jitter (render pixels).
    pub(crate) fn jitter(&self) -> [f32; 2] {
        self.jitter_px
    }

    pub(crate) fn new() -> Self {
        Taa { sharpen: SHARPEN, ..Default::default() }
    }


    pub fn active(&self) -> bool {
        self.mode != AntiAliasing::Off
    }

    fn pipeline(&mut self, device: &gpu::Device) -> &(gpu::RenderPipeline, gpu::BindGroupLayout, gpu::Sampler) {
        self.pipe.get_or_insert_with(|| {
            let module = device.create_shader_module(gpu::ShaderModuleDescriptor {
                label: Some("taa"),
                source: gpu::ShaderSource::Wgsl(SHADER.into()),
            });
            let tex = |binding: u32, filterable: bool| gpu::BindGroupLayoutEntry {
                binding,
                visibility: gpu::ShaderStages::FRAGMENT,
                ty: gpu::BindingType::Texture {
                    sample_type: gpu::TextureSampleType::Float { filterable },
                    view_dimension: gpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            };
            let layout = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
                label: Some("taa"),
                entries: &[
                    gpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: gpu::ShaderStages::FRAGMENT,
                        ty: gpu::BindingType::Buffer {
                            ty: gpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    tex(1, false),
                    tex(2, false),
                    tex(3, true),
                    gpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: gpu::ShaderStages::FRAGMENT,
                        ty: gpu::BindingType::Sampler(gpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
            let pl = device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
                label: Some("taa"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });
            let pipe = device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
                label: Some("taa"),
                layout: Some(&pl),
                vertex: gpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(gpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    targets: &[Some(gpu::ColorTargetState {
                        format: TARGET_FORMAT,
                        blend: None,
                        write_mask: gpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: gpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: gpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });
            let smp = device.create_sampler(&gpu::SamplerDescriptor {
                label: Some("taa history"),
                mag_filter: gpu::FilterMode::Linear,
                min_filter: gpu::FilterMode::Linear,
                address_mode_u: gpu::AddressMode::ClampToEdge,
                address_mode_v: gpu::AddressMode::ClampToEdge,
                ..Default::default()
            });
            (pipe, layout, smp)
        })
    }

    /// Frees what stood unused for a while, every `IDLE_DROP_EVERY` frames:
    /// the sharpened picture, motion vectors of buffers no longer drawn, and
    /// under a load's warm-up (freeing it waits for the graphics card) the
    /// DLSS feature of a size the last area never showed.
    pub(crate) fn drop_idle(&mut self) {
        if self.shown_idle.over() {
            self.shown = None;
        }
        let tick = self.ticks;
        self.motion.retain(|_, m| m.drawn + 600 >= tick);
        if self.dlss_spare.is_some() && self.dlss_swapped + SPARE_KEEP < tick && sor_native::warm::warming() {
            self.dlss_spare = None;
        }
    }

    /// Drops everything kept (mode change, device loss).
    pub fn clear(&mut self) {
        self.motion.clear();
        self.history = None;
        self.prev_ws.clear();
        self.cur_ws.clear();
        self.started = None;
        self.reset = true;
        self.dlss = None;
        self.dlss_spare = None;
        self.fsr = None;
        self.xess = None;
        self.dlss_out = None;
        self.dlss_error = None;
        self.shown = None;
        self.t_dlss = None;
        self.t_hist = None;
        self.up = Default::default();
    }

    /// Whether the 3D is drawn below the output resolution and upscaled.
    pub fn upscaling(&self) -> bool {
        matches!(self.mode, AntiAliasing::Dlss | AntiAliasing::Fsr | AntiAliasing::Xess | AntiAliasing::Fsr1) && self.quality != UpscaleQuality::Native
    }

    /// Whether a vendor upscaler (DLSS, FSR 4/3.1, XeSS) resolves the
    /// frames: it keeps its own history, so every drawn frame (in-between
    /// ones too) is a new sample.
    pub fn vendor(&self) -> bool {
        matches!(self.mode, AntiAliasing::Dlss | AntiAliasing::Fsr | AntiAliasing::Xess) && self.dlss_error.is_none()
    }
}

impl Renderer {
    /// Picks anti-aliasing (F1 > Display > Anti-aliasing). Any mode but
    /// off turns the UI layer on (the HUD must not be jittered or blended
    /// with history).
    pub fn set_anti_aliasing(&mut self, mode: AntiAliasing) {
        if self.taa.mode == mode {
            return;
        }
        let was_ui = self.ui_layer();
        if mode != AntiAliasing::Off {
            if !self.taa.active() {
                self.taa.ui_before = was_ui;
            }
            self.set_ui_layer(true);
        } else if self.taa.active() {
            let back = self.taa.ui_before || sor_fast::env::var("SOR_UI_LAYER").is_ok_and(|v| v != "0") || self.photo_wants_ui();
            self.set_ui_layer(back);
        }
        self.taa.mode = mode;
        self.taa.clear();
        // No jitter until the next frame decides it; motion history over.
        self.scene.backend_begin_frame([0.0; 2], true);
    }

    /// Jitter phases: more when upscaling (8 x the pixel-count ratio).
    fn taa_phases(&self) -> u32 {
        let q = self.settings.render_ratio.clamp(0.2, 1.0);
        sor_native::upscale::phase_count((1000.0 * q) as u32, 1000)
    }

    /// Before an in-between frame: what it must leave as it was for the
    /// next real frame's display copy (the real frame's jitter).
    pub(crate) fn taa_replay_begin(&mut self) -> [f32; 2] {
        self.taa.replay_drawn = false;
        self.taa.jitter_px
    }

    /// After an in-between frame (see `taa_replay_begin`).
    pub(crate) fn taa_replay_end(&mut self, jitter: [f32; 2]) {
        self.taa.jitter_px = jitter;
        self.taa.replay_drawn = false;
    }

    /// Swaps the motion vectors of frame buffers `a` and `b` (real or
    /// in-between frame), with `pc_copy_swap` (the PC picture's display copy
    /// resolves the picture in the back buffer's place).
    pub(crate) fn taa_motion_keys(&self) -> Vec<((u32, bool), u64, u64)> {
        self.taa.motion.iter().map(|(k, m)| (*k, m.drawn, self.taa.ticks)).collect()
    }

    pub(crate) fn taa_motion_swap(&mut self, a: u32, b: u32, replay: bool) {
        let x = self.taa.motion.remove(&(a, replay));
        let y = self.taa.motion.remove(&(b, replay));
        if let Some(x) = x {
            self.taa.motion.insert((b, replay), x);
        }
        if let Some(y) = y {
            self.taa.motion.insert((a, replay), y);
        }
    }

    pub(crate) fn replay_alpha(&self) -> Option<f32> {
        self.replay.alpha
    }

    /// Sharpening after anti-aliasing, 0 (off) to 1 (F1 > Display >
    /// Sharpening).
    pub fn set_sharpening(&mut self, amount: f32) {
        self.taa.sharpen = amount.clamp(0.0, 1.0);
    }

    pub fn sharpening(&self) -> f32 {
        self.taa.sharpen
    }

    fn taa_sharpness(&self) -> f32 {
        sor_fast::env::var("SOR_TAA_SHARPEN").ok().and_then(|v| v.parse().ok()).unwrap_or(self.taa.sharpen)
    }

    pub fn anti_aliasing(&self) -> AntiAliasing {
        self.taa.mode
    }

    /// Whether native models and levels must be drawn through the
    /// backend that writes motion vectors: anti-aliasing, or motion blur
    /// (`photo`), which blurs each texel along its own motion.
    pub(crate) fn taa_wgpu(&self) -> bool {
        self.taa.active() || self.atmos.blur() > 0
    }

    /// Motion vectors frame buffer `key` got from native 3D in the frame
    /// being drawn (real or in-between), for motion blur. Texels no native
    /// model or level covered hold [`MOTION_NONE`] when anti-aliasing is
    /// off (zero when it is on: the upscalers read the same texture).
    pub(crate) fn motion_now(&self, key: u32) -> Option<gpu::TextureView> {
        let m = self.taa.motion.get(&(key, self.replay_alpha().is_some()))?;
        (m.cleared == (self.frame, self.replay.replays)).then(|| m.view.clone())
    }

    /// Called with each native model/level item's parts before it is
    /// drawn. The first in a frame decides the frame's jitter and whether
    /// the camera cut; returns (jitter in GS pixels, cut) when it is the
    /// first.
    pub(crate) fn taa_frame_parts(&mut self, parts: &[(PartKey, Mat4)]) -> Option<([f32; 2], bool)> {
        if !self.taa_wgpu() {
            return None;
        }
        // Motion blur alone: motion history and camera cuts, no jitter.
        let jitter_on = self.taa.active();
        let replay = self.replay_alpha().is_some();
        if replay {
            self.taa.replay_drawn = true;
        }
        let first = self.taa.started != Some(self.frame);
        if first {
            self.taa.started = Some(self.frame);
        }
        let [sx, sy] = self.settings.scale;
        let gs = |j: [f32; 2]| [j[0] / sx.max(1e-3), j[1] / sy.max(1e-3)];
        let dlss = self.taa.vendor();
        if replay && !dlss {
            // Same jitter as the real frame; history is not touched.
            return first.then(|| (gs(self.taa.jitter_px), false));
        }
        if replay && dlss_replay_same_jitter() {
            // SOR_DLSS_REPLAY_JITTER=same: in-between frames reuse the real
            // frame's jitter (a check).
            if first {
                dlss_log(|| format!("parts frame {} replay {:?} same jitter {:?}", self.frame, self.replay_alpha(), self.taa.jitter_px));
            }
            return first.then(|| (gs(self.taa.jitter_px), false));
        }
        if replay {
            // DLSS keeps its own history, so every drawn frame (in-between
            // ones too) is a new sample with the next jitter.
            if !first {
                return None;
            }
            self.taa.index += 1;
            let j = sor_native::upscale::jitter(self.taa.index, self.taa_phases());
            self.taa.jitter_px = j;
            dlss_log(|| format!("parts frame {} replay {:?} jitter {j:?}", self.frame, self.replay_alpha()));
            return Some((gs(j), false));
        }
        if !first {
            for (k, ws) in parts {
                self.taa.cur_ws.insert(*k, *ws);
            }
            return None;
        }
        // A new real frame: last frame's matrices move on.
        self.taa.prev_ws = std::mem::take(&mut self.taa.cur_ws);
        for (k, ws) in parts {
            self.taa.cur_ws.insert(*k, *ws);
        }
        let mut matched = false;
        let mut cut = false;
        for (k, ws) in parts {
            if let Some(p) = self.taa.prev_ws.get(k) {
                matched = true;
                cut = is_cut(p, ws);
                break;
            }
        }
        let cut = cut || !matched;
        if cut {
            self.taa.cuts += 1;
            self.taa.reset = true;
            self.atmos.cut_at = Some(self.frame);
        }
        if !jitter_on {
            self.taa.jitter_px = [0.0; 2];
            return Some(([0.0; 2], cut));
        }
        self.taa.index += 1;
        let j = sor_native::upscale::jitter(self.taa.index, self.taa_phases());
        self.taa.jitter_px = j;
        dlss_log(|| format!("parts frame {} real jitter {j:?} cut {cut}", self.frame));
        Some((gs(j), cut))
    }


    /// The motion-vector attachment for frame buffer `key` (made, or
    /// cleared at its first use in a frame).
    pub(crate) fn taa_motion(&mut self, enc: &mut gpu::CommandEncoder, key: u32, zkey: u32) -> Option<&gpu::TextureView> {
        if !self.taa_wgpu() {
            return None;
        }
        let stamp = (self.frame, self.replay.replays);
        // Motion blur alone marks texels no native 3D covers, so they move
        // with the camera instead of standing still.
        let clear = if self.taa.active() {
            gpu::Color::TRANSPARENT
        } else {
            gpu::Color { r: MOTION_NONE as f64, g: MOTION_NONE as f64, b: 0.0, a: 0.0 }
        };
        let t = self.targets.get(&key)?;
        let size = (t.tex.width(), t.tex.height());
        let tick = self.taa.ticks;
        let mkey = (key, self.replay_alpha().is_some());
        let fresh = self.taa.motion.get(&mkey).is_none_or(|m| m.size != size);
        if fresh {
            let tex = self.device.create_texture(&gpu::TextureDescriptor {
                label: Some("motion vectors"),
                size: gpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format: MOTION_FORMAT,
                // Copied aside and back around in-between frames.
                usage: gpu::TextureUsages::RENDER_ATTACHMENT
                    | gpu::TextureUsages::TEXTURE_BINDING
                    | gpu::TextureUsages::COPY_SRC
                    | gpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = tex.create_view(&Default::default());
            self.taa.motion.insert(mkey, Motion { _tex: tex, view, size, cleared: (u64::MAX, u64::MAX), drawn: 0, zkey });
        }
        let m = self.taa.motion.get_mut(&mkey).expect("just made");
        if m.cleared != stamp {
            m.cleared = stamp;
            let _ = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                label: Some("motion clear"),
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view: &m.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations { load: gpu::LoadOp::Clear(clear), store: gpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }
        m.drawn = tick;
        m.zkey = zkey;
        Some(&m.view)
    }

    /// Frame buffer `key`'s motion-vector texture of the frame being drawn
    /// (after [`Self::taa_motion`]), for the native backend's targets.
    pub(crate) fn taa_motion_texture(&self, key: u32) -> Option<(gpu::Texture, gpu::TextureView)> {
        let m = self.taa.motion.get(&(key, self.replay_alpha().is_some()))?;
        Some((m._tex.clone(), m.view.clone()))
    }

    /// The display copy's source, anti-aliased: resolves frame buffer
    /// `src` with its motion and the history, and returns the resolved
    /// picture (same size as `src`'s texture). `None` (copy as it is) when
    /// off, or when no native 3D was drawn into `src` lately (menus,
    /// movies; the history starts over after them).
    ///
    /// With an upscaler (`crate::upscale`) and the display copy's `region`
    /// given, the output-size picture is kept for `present`; the copy then
    /// gets the TAA picture at the render scale (FSR) or `None` (DLSS).
    pub(crate) fn taa_resolve(&mut self, enc: &mut gpu::CommandEncoder, src: u32, region: Option<crate::upscale::CopyRegion>) -> Option<gpu::TextureView> {
        let _prof = crate::prof::time(crate::prof::Part::Taa);
        if !self.taa.active() {
            return None;
        }
        let frame = self.frame;
        let (size, k) = {
            let t = self.targets.get(&src)?;
            let size = (t.tex.width(), t.tex.height());
            (size, [t.tex.width() as f32 / t.width.max(1) as f32, t.tex.height() as f32 / t.height.max(1) as f32])
        };
        let replay = self.replay_alpha().is_some();
        // While pictures placed by the game run ahead are on show the game
        // frames' own, one or two ticks older, are not: they stay out of
        // the history.
        let unseen = !replay && self.replay.unseen;
        if unseen || replay && !self.taa.replay_drawn {
            // An in-between frame's first display copy: the frame buffer
            // holds the real picture again (restored), which was resolved
            // already; resolving it again would feed the history a picture
            // from the past. Its copy is drawn over before it is shown.
            if self.taa.vendor() {
                return if region.and_then(|g| self.upscale_plan(size, k, g)).is_some() {
                    None
                } else {
                    self.taa.dlss_out.as_ref().filter(|(t, _)| (t.width(), t.height()) == size).map(|(_, v)| v.clone())
                };
            }
            return self.taa.history.as_ref().filter(|h| h.valid && h.size == size).map(|h| h.views[h.cur].clone());
        }
        let mkey = (src, replay);
        let recent = self.taa.motion.get(&mkey).is_some_and(|m| m.size == size && m.drawn + 2 >= self.taa.ticks);
        dlss_log(|| format!("resolve frame {frame} src {src:#x} replay {:?} drawn {} recent {recent} size {size:?}", self.replay_alpha(), self.taa.replay_drawn));
        if !recent {
            if sor_fast::env::var_os("SOR_PC_DEBUG").is_some() {
                eprintln!("taa: frame {frame} src {src:#x} replay {replay} not recent: size {size:?} motion {:?}", self.taa.motion.get(&mkey).map(|m| (m.size, m.drawn, self.taa.ticks)));
            }
            self.taa.reset = true;
            self.taa.up.result = None;
            return None;
        }
        self.taa.last_3d = frame;
        let plan = region.and_then(|g| self.upscale_plan(size, k, g));
        dlss_log(|| format!("plan frame {frame} region {region:?} k {k:?} plan {:?}", plan.as_ref().map(|p| (p.base, p.render, p.out, p.origin, p.k))));
        // Frame generation reads this frame's motion and depth over the
        // shown rectangle (texels).
        if self.fg.on {
            let rect = match (&plan, region) {
                (Some(p), _) => [p.base[0], p.base[1], p.render[0], p.render[1]],
                (None, Some(g)) => {
                    let w = g.rect[2].saturating_sub(g.rect[0]) as f32;
                    let h = g.rect[3].saturating_sub(g.rect[1]) as f32;
                    [
                        (g.src[0] as f32 * k[0]) as u32,
                        (g.src[1] as f32 * k[1]) as u32,
                        (w * k[0]) as u32,
                        (h * k[1]) as u32,
                    ]
                }
                (None, None) => [0, 0, size.0, size.1],
            };
            self.fg_note_motion(mkey, rect, k);
        }
        if plan.is_none() {
            self.taa.up.result = None;
        }
        // When this picture is (`Taa::real_copies`).
        let now = match self.replay_alpha() {
            Some(a) => self.replay.heading.as_ref().and_then(|h| h.moment).unwrap_or(self.taa.real_copies as f64 + f64::from(a)),
            None => {
                self.taa.real_copies += 1;
                self.taa.real_copies as f64
            }
        };
        if let Some(p) = &plan {
            self.taa.up.last = Some((size, *p, frame));
            // Path traced, still noisy: Ray Reconstruction upscales too.
            let later = crate::upscale::one_show() && !self.lens_waits();
            let linear = later && crate::native_gs::fs_hook_available(&self.scene) && !std::env::var("SOR_RR_DIRECT").is_ok_and(|v| v == "0");
            if let Some(v) = self.rr_up_resolve(enc, src, mkey.1, p, k, now, linear) {
                let sharpen = self.taa_sharpness();
                let v = if sharpen > 0.0 && !later { self.taa_sharpen(enc, &v, (p.out[0], p.out[1]), sharpen) } else { v };
                let v = self.lens_late(enc, src, v, p.base, p.render, p.out);
                self.upscale_store(p, v.texture().clone(), v, if later { sharpen } else { 0.0 }, linear);
                return None;
            }
        }
        self.taa.reset |= std::mem::replace(&mut self.taa.by_rr, false);
        if self.taa.vendor() && !self.dlss_settling(size, plan.as_ref()) {
            match self.dlss_resolve(enc, mkey, size, k, plan.as_ref(), now) {
                Ok(v) => {
                    // DLSS keeps its own history: the sharpened picture is
                    // only shown. FSR sharpens inside (RCAS).
                    let sharpen = if self.taa.mode == AntiAliasing::Fsr { 0.0 } else { self.taa_sharpness() };
                    let out_size = plan.as_ref().map_or(size, |p| (p.out[0], p.out[1]));
                    // An upscaled picture is sharpened while it is shown,
                    // unless the lens blur goes over it first.
                    let later = plan.is_some() && crate::upscale::one_show() && !self.lens_waits();
                    let v = if sharpen > 0.0 && !later { self.taa_sharpen(enc, &v, out_size, sharpen) } else { v };
                    let (base, render) = plan.as_ref().map_or(([0, 0], [size.0, size.1]), |p| (p.base, p.render));
                    let v = self.lens_late(enc, src, v, base, render, [out_size.0, out_size.1]);
                    if let Some(p) = &plan {
                        self.upscale_store(p, v.texture().clone(), v, if later { sharpen } else { 0.0 }, false);
                        return None;
                    }
                    return Some(v);
                }
                Err(e) => {
                    let name = match self.taa.mode {
                        AntiAliasing::Fsr => "FSR",
                        AntiAliasing::Xess => "XeSS",
                        _ => "DLSS",
                    };
                    eprintln!("anti-aliasing: {name} off ({e}); using {}", if self.taa.upscaling() { "FSR 1" } else { "TAA" });
                    self.taa.dlss_error = Some(e);
                    self.taa.dlss = None;
                    self.taa.dlss_spare = None;
                    self.taa.fsr = None;
                    self.taa.xess = None;
                    self.taa.reset = true;
                }
            }
        }
        let device = self.device.clone();
        if self.taa.history.as_ref().is_none_or(|h| h.size != size) {
            let make = |i: usize| {
                let tex = device.create_texture(&gpu::TextureDescriptor {
                    label: Some(["taa history 0", "taa history 1", "taa in-between"][i]),
                    size: gpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: gpu::TextureDimension::D2,
                    format: TARGET_FORMAT,
                    usage: gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                });
                let view = tex.create_view(&Default::default());
                (tex, view)
            };
            let [a, b, c] = [make(0), make(1), make(2)];
            self.taa.history = Some(History {
                _texs: [a.0, b.0, c.0],
                views: [a.1, b.1, c.1],
                size,
                cur: 0,
                valid: false,
            });
        }
        let reset = self.taa.reset || !self.taa.history.as_ref().is_some_and(|h| h.valid);
        let (read, write) = {
            let h = self.taa.history.as_ref().expect("made above");
            (h.cur, if replay { 2 } else { 1 - h.cur })
        };
        // Motion is one tick long; the history is `now - t_hist` ticks old.
        let f = match self.taa.t_hist {
            Some(t) if !reset => (now - t).clamp(0.0, 3.0) as f32,
            _ => 1.0,
        };
        let mut u = [0f32; 8];
        u[0] = k[0] * f;
        u[1] = k[1] * f;
        u[2] = 1.0 / size.0 as f32;
        u[3] = 1.0 / size.1 as f32;
        u[4] = sor_fast::env::var("SOR_TAA_WEIGHT").ok().and_then(|v| v.parse().ok()).unwrap_or(NEW_WEIGHT);
        if sor_fast::env::var_os("SOR_TAA_NOMV").is_some() {
            u[0] = 0.0;
            u[1] = 0.0;
        }
        u[5] = if reset { 1.0 } else { 0.0 };
        let ubuf = gpu::util::DeviceExt::create_buffer_init(
            &device,
            &gpu::util::BufferInitDescriptor { label: Some("taa"), contents: bytemuck::cast_slice(&u), usage: gpu::BufferUsages::UNIFORM },
        );
        let cur_view = self.targets[&src].tex.create_view(&Default::default());
        let (pipe, layout, smp) = {
            let p = self.taa.pipeline(&device);
            (p.0.clone(), p.1.clone(), p.2.clone())
        };
        let h = self.taa.history.as_ref().expect("made above");
        let mv = &self.taa.motion[&mkey].view;
        let bind = device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("taa"),
            layout: &layout,
            entries: &[
                gpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(&cur_view) },
                gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::TextureView(mv) },
                gpu::BindGroupEntry { binding: 3, resource: gpu::BindingResource::TextureView(&h.views[read]) },
                gpu::BindGroupEntry { binding: 4, resource: gpu::BindingResource::Sampler(&smp) },
            ],
        });
        {
            let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                label: Some("taa resolve"),
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view: &h.views[write],
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations { load: gpu::LoadOp::Clear(gpu::Color::TRANSPARENT), store: gpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&pipe);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        let mut out = h.views[write].clone();
        let sharpen = self.taa_sharpness();
        if let Some(p) = &plan {
            // FSR 1: EASU up to the output size, then sharpening there.
            let hi = self.fsr_easu(enc, &out, p);
            let later = crate::upscale::one_show() && !self.lens_waits();
            let hi = if sharpen > 0.0 && !later { self.taa_sharpen(enc, &hi, (p.out[0], p.out[1]), sharpen) } else { hi };
            let hi = self.lens_late(enc, src, hi, p.base, p.render, p.out);
            self.upscale_store(p, hi.texture().clone(), hi, if later { sharpen } else { 0.0 }, false);
        } else {
            if sharpen > 0.0 {
                out = self.taa_sharpen(enc, &out, size, sharpen);
            }
            out = self.lens_late(enc, src, out, [0, 0], [size.0, size.1], [size.0, size.1]);
        }
        self.taa.resolves += 1;
        if reset {
            self.taa.resets += 1;
        }
        if self.taa.resolves % 60 == 0 && sor_fast::env::var_os("SOR_RENDER_STATS").is_some() {
            eprintln!(
                "anti-aliasing {}: {} resolves, {} history resets, {} camera cuts, jitter {:?} px, size {}x{}",
                self.taa.mode.name(),
                self.taa.resolves,
                self.taa.resets,
                self.taa.cuts,
                self.taa.jitter_px,
                size.0,
                size.1
            );
        }
        if !replay {
            let h = self.taa.history.as_mut().expect("made above");
            h.cur = write;
            h.valid = true;
            self.taa.reset = false;
            self.taa.t_hist = Some(now);
        }
        self.work[0] += 1;
        Some(out)
    }
}

impl Renderer {
    /// Contrast-adaptive sharpening of the resolved picture into the one
    /// the display copy reads (the history keeps the unsharpened one).
    pub(crate) fn taa_sharpen(&mut self, enc: &mut gpu::CommandEncoder, src: &gpu::TextureView, size: (u32, u32), amount: f32) -> gpu::TextureView {
        let device = self.device.clone();
        let pipe = self
            .taa
            .sharpen_pipe
            .get_or_insert_with(|| {
                let module = device.create_shader_module(gpu::ShaderModuleDescriptor {
                    label: Some("taa sharpen"),
                    source: gpu::ShaderSource::Wgsl(SHARPEN_SHADER.into()),
                });
                device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
                    label: Some("taa sharpen"),
                    layout: None,
                    vertex: gpu::VertexState { module: &module, entry_point: Some("vs"), buffers: &[], compilation_options: Default::default() },
                    fragment: Some(gpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs"),
                        targets: &[Some(gpu::ColorTargetState { format: TARGET_FORMAT, blend: None, write_mask: gpu::ColorWrites::ALL })],
                        compilation_options: Default::default(),
                    }),
                    primitive: gpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: gpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                })
            })
            .clone();
        self.taa.shown_idle.used();
        if self.taa.shown.as_ref().is_none_or(|(t, _)| t.width() != size.0 || t.height() != size.1) {
            let tex = device.create_texture(&gpu::TextureDescriptor {
                label: Some("taa shown"),
                size: gpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format: TARGET_FORMAT,
                usage: gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = tex.create_view(&Default::default());
            self.taa.shown = Some((tex, view));
        }
        let keep = self.taa.mode == AntiAliasing::Dlss && range() == Range::Hdr;
        let u = [amount, keep as u32 as f32, 0.0, 0.0];
        let ubuf = gpu::util::DeviceExt::create_buffer_init(
            &device,
            &gpu::util::BufferInitDescriptor { label: Some("taa sharpen"), contents: bytemuck::cast_slice(&u), usage: gpu::BufferUsages::UNIFORM },
        );
        let bind = device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("taa sharpen"),
            layout: &pipe.get_bind_group_layout(0),
            entries: &[
                gpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(src) },
            ],
        });
        let view = self.taa.shown.as_ref().expect("made above").1.clone();
        {
            let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                label: Some("taa sharpen"),
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations { load: gpu::LoadOp::Clear(gpu::Color::TRANSPARENT), store: gpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&pipe);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        self.work[0] += 1;
        view
    }

    /// Holds picture `src` at 1 (white) for the upscalers. They are made for
    /// a normal-range picture, 0 to 1, but flames add up in the float target
    /// to 2.5; out of range input is the likely cause of the squares DLSS
    /// drew in a fire on Antonius' ship (seen on a PC, Dec 22 2026). With
    /// sharpening on nothing shown changes, since it stops at 1 too; without
    /// it, tone mapping has less of a highlight to work with.
    fn upscaler_range(&mut self, enc: &mut gpu::CommandEncoder, src: u32) {
        let Some(t) = self.targets.get(&src) else { return };
        let view = t.tex.create_view(&Default::default());
        let device = &self.device;
        let pipe = self.taa.range_pipe.get_or_insert_with(|| {
            let module = device.create_shader_module(gpu::ShaderModuleDescriptor {
                label: Some("upscaler range"),
                source: gpu::ShaderSource::Wgsl(RANGE_SHADER.into()),
            });
            let min = gpu::BlendComponent { src_factor: gpu::BlendFactor::One, dst_factor: gpu::BlendFactor::One, operation: gpu::BlendOperation::Min };
            device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
                label: Some("upscaler range"),
                layout: None,
                vertex: gpu::VertexState { module: &module, entry_point: Some("vs"), buffers: &[], compilation_options: Default::default() },
                fragment: Some(gpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    targets: &[Some(gpu::ColorTargetState { format: TARGET_FORMAT, blend: Some(gpu::BlendState { color: min, alpha: min }), write_mask: gpu::ColorWrites::COLOR })],
                    compilation_options: Default::default(),
                }),
                primitive: gpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: gpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        });
        let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("upscaler range"),
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipe);
        pass.draw(0..3, 0..1);
    }

    /// Picture `src` as linear light (`back` false) or display values again
    /// (`back` true), in a picture of its own of the same size.
    fn light_copy(&mut self, enc: &mut gpu::CommandEncoder, src: &gpu::TextureView, back: bool) -> gpu::TextureView {
        let device = &self.device;
        let (w, h) = (src.texture().width(), src.texture().height());
        let label = if back { "dlss light to display" } else { "dlss display to light" };
        let slot = &mut self.taa.light[back as usize];
        if slot.as_ref().is_none_or(|(_, t, _)| t.width() != w || t.height() != h) {
            let pipe = slot.take().map(|s| s.0).unwrap_or_else(|| {
                let module = device.create_shader_module(gpu::ShaderModuleDescriptor {
                    label: Some(label),
                    source: gpu::ShaderSource::Wgsl(LIGHT_SHADER.into()),
                });
                device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: None,
                    vertex: gpu::VertexState { module: &module, entry_point: Some("vs"), buffers: &[], compilation_options: Default::default() },
                    fragment: Some(gpu::FragmentState {
                        module: &module,
                        entry_point: Some(if back { "fs_display" } else { "fs_light" }),
                        targets: &[Some(gpu::ColorTargetState { format: TARGET_FORMAT, blend: None, write_mask: gpu::ColorWrites::ALL })],
                        compilation_options: Default::default(),
                    }),
                    primitive: gpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: gpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                })
            });
            let tex = device.create_texture(&gpu::TextureDescriptor {
                label: Some(label),
                size: gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format: TARGET_FORMAT,
                usage: gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = tex.create_view(&Default::default());
            *slot = Some((pipe, tex, view));
        }
        let (pipe, _, view) = slot.as_ref().expect("made above");
        let bind = device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some(label),
            layout: &pipe.get_bind_group_layout(0),
            entries: &[gpu::BindGroupEntry { binding: 0, resource: gpu::BindingResource::TextureView(src) }],
        });
        let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: gpu::Operations { load: gpu::LoadOp::Clear(gpu::Color::TRANSPARENT), store: gpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..3, 0..1);
        view.clone()
    }

    /// Ticks since the picture the upscaler saw last (motion is one tick
    /// long), for a picture of time `now`; starts the history over after a
    /// gap.
    pub(crate) fn upscaler_step(&mut self, now: f64) -> f32 {
        let f = match self.taa.t_dlss {
            Some(t) if !self.taa.reset && now >= t - 1e-6 && now - t <= 3.0 => (now - t) as f32,
            _ => {
                self.taa.reset = true;
                1.0
            }
        };
        self.taa.t_dlss = Some(now);
        f.max(1e-4)
    }

    /// NGX for DLSS started ahead of the first DLSS frame (`prewarm`).
    /// Returns whether it was started now; a failure is left for the
    /// first frame to find and report as before.
    pub(crate) fn dlss_prewarm(&mut self) -> bool {
        if self.taa.mode != AntiAliasing::Dlss || !sor_upscale::DLSS_BUILT || self.taa.dlss_sdk.is_some() || self.taa.dlss_error.is_some() {
            return false;
        }
        match sor_upscale::Sdk::new(&self.device) {
            Ok(s) => {
                self.taa.dlss_sdk = Some(s);
                true
            }
            Err(_) => false,
        }
    }

    /// Whether this frame's DLSS size has no feature yet and has not lasted
    /// `settle::stable_frames` game frames: then TAA resolves it (the first
    /// full-resolution frame after a load used to get a feature of its own,
    /// made and thrown away a frame later). The feature made once it has
    /// settled starts with its history reset.
    fn dlss_settling(&mut self, size: (u32, u32), plan: Option<&crate::upscale::Plan>) -> bool {
        use sor_native::warm;
        if self.taa.mode != AntiAliasing::Dlss || !sor_upscale::DLSS_BUILT {
            warm::set_pending(warm::DLSS, false);
            return false;
        }
        let want = match plan {
            Some(p) => (p.render, p.out, self.taa.quality.ngx()),
            None => ([size.0, size.1], [size.0, size.1], crate::UpscaleQuality::Native.ngx()),
        };
        let have = |d: &Option<sor_upscale::Dlss>| d.as_ref().is_some_and(|d| d.size() == want);
        if have(&self.taa.dlss) || (dlss_sizes() >= 2 && have(&self.taa.dlss_spare)) {
            warm::set_pending(warm::DLSS, false);
            return false;
        }
        // Under a load warm-up the held frame is drawn again and again at
        // this size (`sor_native::warm`): it has lasted; make it now.
        let transient = self.size_is_transient();
        if !transient && (warm::warming() || self.taa.dlss_settle.ready(want, self.taa.ticks, sor_native_rhi::settle::stable_frames())) {
            self.taa.dlss_settle.made(want);
            warm::set_pending(warm::DLSS, false);
            return false;
        }
        // A transient size gets no feature: nothing for a warm-up to wait for.
        warm::set_pending(warm::DLSS, !transient);
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 8 {
            eprintln!("anti-aliasing: DLSS waits for {}x{} -> {}x{} to last (frame {}, TAA meanwhile)", want.0[0], want.0[1], want.1[0], want.1[1], self.frame);
        }
        self.taa.reset = true;
        true
    }

    /// DLSS (DLAA) in place of the TAA resolve: same inputs plus the depth
    /// buffer. Its command buffer goes after everything recorded so far
    /// (`scene.queued`), and `enc` starts afresh.
    fn dlss_resolve(
        &mut self,
        enc: &mut gpu::CommandEncoder,
        mkey: (u32, bool),
        size: (u32, u32),
        k: [f32; 2],
        plan: Option<&crate::upscale::Plan>,
        now: f64,
    ) -> Result<gpu::TextureView, String> {
        let src = mkey.0;
        let mode = self.taa.mode;
        let hdr = mode == AntiAliasing::Dlss && range() == Range::Hdr;
        if !hdr && range() != Range::Raw {
            self.upscaler_range(enc, src);
        }
        // SOR_DLSS_FAKE=1 (builds without DLSS, DLAA only): DLSS's input
        // picture is shown as it is, with the log of what DLSS would be
        // told; for checking the inputs in the cloud.
        if mode == AntiAliasing::Dlss && !sor_upscale::DLSS_BUILT && plan.is_none() && sor_fast::env::var_os("SOR_DLSS_FAKE").is_some() {
            let f = match self.taa.t_dlss {
                Some(t) if !self.taa.reset && now >= t - 1e-6 && now - t <= 3.0 => (now - t) as f32,
                _ => 1.0,
            };
            self.taa.t_dlss = Some(now);
            dlss_log(|| format!("dlss(fake) frame {} src {src:#x} replay {:?} now {now:.3} f {f:.3} jitter {:?} reset {}", self.frame, self.replay_alpha(), self.taa.jitter_px, self.taa.reset));
            self.taa.reset = false;
            let _ = k;
            let v = self.targets[&src].tex.create_view(&Default::default());
            if hdr {
                let light = self.light_copy(enc, &v, false);
                return Ok(self.light_copy(enc, &light, true));
            }
            return Ok(v);
        }
        if mode == AntiAliasing::Dlss && !sor_upscale::DLSS_BUILT {
            return Err("this build has no DLSS".into());
        }
        if mode == AntiAliasing::Dlss && self.taa.dlss_sdk.is_none() {
            self.taa.dlss_sdk = Some(sor_upscale::Sdk::new(&self.device)?);
        }
        // DLAA: the whole buffer at its own size; upscaling: the copied
        // rectangle up to the output size.
        let (base, render, out, quality) = match plan {
            Some(p) => (p.base, p.render, p.out, self.taa.quality),
            None => ([0, 0], [size.0, size.1], [size.0, size.1], crate::UpscaleQuality::Native),
        };
        let want = (render, out, quality.ngx());
        match mode {
            AntiAliasing::Fsr => {
                if self.taa.fsr.as_ref().is_none_or(|d| d.size() != (render, out)) {
                    self.taa.fsr = None;
                    let f = sor_upscale::ffx::Fsr::new(&self.device, render, out)?;
                    eprintln!("anti-aliasing: AMD FSR {} on ({}x{} -> {}x{})", f.version(), render[0], render[1], out[0], out[1]);
                    self.taa.fsr = Some(f);
                    self.taa.reset = true;
                }
            }
            AntiAliasing::Xess => {
                if self.taa.xess.as_ref().is_none_or(|d| d.size() != (render, out)) {
                    self.taa.xess = None;
                    let x = sor_upscale::xess::Xess::new(&self.device, render, out)?;
                    eprintln!(
                        "anti-aliasing: Intel XeSS {} on ({}x{} -> {}x{})",
                        sor_upscale::xess::version().unwrap_or("?"),
                        render[0],
                        render[1],
                        out[0],
                        out[1]
                    );
                    self.taa.xess = Some(x);
                    self.taa.reset = true;
                }
            }
            _ => {
                if self.taa.dlss.as_ref().is_none_or(|d| d.size() != want) {
                    self.taa.dlss_swapped = self.taa.ticks;
                    // Two sizes kept (the one used before stays as the
                    // spare): a switch to the spare only resets its history,
                    // since the frames it saw last are not the previous one.
                    let two = dlss_sizes() >= 2;
                    if two && self.taa.dlss_spare.as_ref().is_some_and(|d| d.size() == want) {
                        std::mem::swap(&mut self.taa.dlss, &mut self.taa.dlss_spare);
                    } else {
                        // Making a feature costs tens of ms to seconds:
                        // logged (the first few), so a size that keeps
                        // changing shows.
                        static MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                        let n = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                        if n <= 12 {
                            eprintln!("anti-aliasing: DLSS feature {n} made: render {}x{} -> {}x{} (frame {}, buffer {}x{})", render[0], render[1], out[0], out[1], self.frame, size.0, size.1);
                        }
                        // The oldest goes; the current one becomes the spare.
                        let old = self.taa.dlss.take();
                        self.taa.dlss_spare = if two { old } else { None };
                        let sdk = self.taa.dlss_sdk.as_ref().expect("made above");
                        let t0 = std::time::Instant::now();
                        let made = sor_upscale::Dlss::new(sdk, &self.queue, render, out, quality.ngx(), hdr);
                        eprintln!("dlss: made {}x{} -> {}x{} in {:.1} ms", render[0], render[1], out[0], out[1], t0.elapsed().as_secs_f64() * 1000.0);
                        self.taa.dlss = Some(made?);
                    }
                    self.taa.reset = true;
                }
            }
        }
        let size = (out[0], out[1]);
        if self.taa.dlss_out.as_ref().is_none_or(|(t, _)| t.width() != size.0 || t.height() != size.1) {
            let tex = self.device.create_texture(&gpu::TextureDescriptor {
                label: Some("dlss output"),
                size: gpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format: TARGET_FORMAT,
                usage: gpu::TextureUsages::STORAGE_BINDING | gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = tex.create_view(&Default::default());
            self.taa.dlss_out = Some((tex, view));
        }
        // Motion is one tick long: scaled to the time since the picture
        // DLSS saw last (in-between frames are fractions of a tick; a
        // picture shown again after its alpha-1 in-between is no time).
        let f = self.upscaler_step(now);
        dlss_log(|| format!("dlss frame {} src {src:#x} replay {:?} now {now:.3} f {f:.3} jitter {:?} reset {} cuts {} mv_scale {:?} base {base:?} zkey {:#x} render {render:?} out {out:?}", self.frame, self.replay_alpha(), self.taa.jitter_px, self.taa.reset, self.taa.cuts, [k[0] * f, k[1] * f], self.taa.motion[&mkey].zkey));
        let mut color = self.targets[&src].tex.create_view(&Default::default());
        if hdr {
            color = self.light_copy(enc, &color, false);
        }
        let m = &self.taa.motion[&mkey];
        let depth = self.depths.get(&m.zkey).ok_or("no depth buffer for the frame")?;
        let depth = &self.taa_depth_view(mkey).unwrap_or_else(|| depth.view.clone());
        // Used once: the next real picture draws its own depth (a tick that
        // does not clear its picture would otherwise get this one again).
        if !mkey.1 {
            self.taa.real_z_saved = false;
        }
        // The picture moved by +jitter, and DLSS takes that same offset:
        // measured on an RTX 5080 (Dec 17 2026), the other sign left DLAA
        // a quarter to half a pixel off and much softer.
        // SOR_DLSS_JITTER=- flips it, for checking.
        // FSR and XeSS take the same convention (offset of the picture in
        // pixels, y down); SOR_FSR_JITTER / SOR_XESS_JITTER flip theirs.
        let flip_env = match mode {
            AntiAliasing::Fsr => "SOR_FSR_JITTER",
            AntiAliasing::Xess => "SOR_XESS_JITTER",
            _ => "SOR_DLSS_JITTER",
        };
        let sign = if sor_fast::env::var(flip_env).is_ok_and(|v| v == "-") { -1.0 } else { 1.0 };
        let j = self.taa.jitter_px;
        if mode != AntiAliasing::Dlss {
            let frame = sor_upscale::Frame {
                color: &color,
                depth,
                motion: &m.view,
                output: &self.taa.dlss_out.as_ref().expect("made above").1,
                jitter: [j[0] * sign, j[1] * sign],
                mv_scale: [k[0] * f, k[1] * f],
                base,
                render,
                reset: self.taa.reset,
                // Motion is `f` game ticks (60 a second) long.
                frame_ms: f * 1000.0 / 60.0,
                fov_y: sor_fast::env::var("SOR_UPSCALE_FOV").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(60.0).to_radians(),
            };
            let sharp = self.taa_sharpness();
            if mode == AntiAliasing::Fsr {
                self.taa.fsr.as_mut().expect("made above").evaluate(enc, &frame, sharp)?;
            } else {
                self.taa.xess.as_mut().expect("made above").evaluate(enc, &frame)?;
            }
            self.taa.reset = false;
            self.taa.dlss_frames += 1;
            self.work[0] += 1;
            return Ok(self.taa.dlss_out.as_ref().expect("made above").1.clone());
        }
        let inputs = sor_upscale::Inputs {
            color: &color,
            depth,
            motion: &m.view,
            output: &self.taa.dlss_out.as_ref().expect("made above").1,
            jitter: [j[0] * sign, j[1] * sign],
            mv_scale: [k[0] * f, k[1] * f],
            base,
            render,
            reset: self.taa.reset,
        };
        let cb = self.taa.dlss.as_mut().expect("made above").evaluate(enc, &inputs)?;
        let done = std::mem::replace(enc, self.device.create_command_encoder(&Default::default()));
        self.scene.queued.push(done.finish());
        self.scene.queued.push(cb);
        self.taa.reset = false;
        self.taa.dlss_frames += 1;
        self.work[0] += 1;
        let v = self.taa.dlss_out.as_ref().expect("made above").1.clone();
        Ok(if hdr { self.light_copy(enc, &v, true) } else { v })
    }
}

impl Renderer {
    /// Saves the PC depth buffer (the real picture's) before an in-between
    /// frame draws over it. `SOR_DLSS_REAL_DEPTH=0`: off (the old way).
    pub(crate) fn taa_save_real_depth(&mut self, enc: &mut gpu::CommandEncoder, zkey: u32) {
        static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *OFF.get_or_init(|| std::env::var("SOR_DLSS_REAL_DEPTH").is_ok_and(|v| v == "0")) || !self.taa.vendor() {
            self.taa.real_z_saved = false;
            return;
        }
        let Some(d) = self.depths.get(&zkey) else { return };
        let (w, h) = (d._tex.width(), d._tex.height());
        if self.taa.real_z.as_ref().is_none_or(|(t, _, k)| t.width() != w || t.height() != h || *k != zkey) {
            let tex = self.device.create_texture(&gpu::TextureDescriptor {
                label: Some("real picture depth"),
                size: gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format: d._tex.format(),
                usage: gpu::TextureUsages::COPY_DST | gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = tex.create_view(&Default::default());
            self.taa.real_z = Some((tex, view, zkey));
        }
        let (t, ..) = self.taa.real_z.as_ref().expect("made above");
        enc.copy_texture_to_texture(d._tex.as_image_copy(), t.as_image_copy(), gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        self.taa.real_z_saved = true;
    }

    /// A real tick starts drawing its picture: the PC depth is its own again.
    pub(crate) fn taa_real_depth_drawn(&mut self) {
        self.taa.real_z_saved = false;
    }

    /// The depth view to give the upscaler for `mkey`, when not the motion's own.
    fn taa_depth_view(&self, mkey: (u32, bool)) -> Option<gpu::TextureView> {
        if mkey.1 || !self.taa.real_z_saved {
            return None;
        }
        let (_, v, k) = self.taa.real_z.as_ref()?;
        (self.taa.motion.get(&mkey)?.zkey == *k).then(|| v.clone())
    }
}

/// How many DLSS features (render/output sizes) are kept: 2, or 1 with`
/// `SOR_DLSS_SIZES=1` (the old single feature, remade on every size change).
fn dlss_sizes() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| if std::env::var("SOR_DLSS_SIZES").is_ok_and(|v| v.trim() == "1") { 1 } else { 2 })
}

/// `SOR_DLSS_LOG=N`: the first N lines of what DLSS/TAA are given
/// (jitter per drawn frame, each resolve), on stderr.
fn dlss_log(f: impl FnOnce() -> String) {
    static LEFT: std::sync::OnceLock<std::sync::atomic::AtomicI64> = std::sync::OnceLock::new();
    let left = LEFT.get_or_init(|| std::sync::atomic::AtomicI64::new(std::env::var("SOR_DLSS_LOG").ok().and_then(|v| v.parse().ok()).unwrap_or(0)));
    if left.load(std::sync::atomic::Ordering::Relaxed) > 0 && left.fetch_sub(1, std::sync::atomic::Ordering::Relaxed) > 0 {
        eprintln!("dlss-log {}", f());
    }
}

/// `SOR_DLSS_REPLAY_JITTER=same`: in-between frames keep the real frame's
/// jitter instead of a new one (a check).
fn dlss_replay_same_jitter() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_DLSS_REPLAY_JITTER").is_ok_and(|v| v.trim() == "same"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ident() -> Mat4 {
        [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]
    }

    fn turn(deg: f32) -> Mat4 {
        let (s, c) = deg.to_radians().sin_cos();
        [[c, 0.0, -s, 0.0], [0.0, 1.0, 0.0, 0.0], [s, 0.0, c, 0.0], [0.0, 0.0, 0.0, 1.0]]
    }

    #[test]
    fn small_moves_are_not_cuts() {
        assert!(!is_cut(&ident(), &ident()));
        assert!(!is_cut(&ident(), &turn(10.0)));
        let mut m = ident();
        m[3] = [50.0, 0.0, 20.0, 1.0];
        assert!(!is_cut(&ident(), &m));
        // A zoom (rows scaled) is not a cut either.
        let mut z = ident();
        z[0][0] = 1.3;
        z[1][1] = 1.3;
        assert!(!is_cut(&ident(), &z));
    }

    #[test]
    fn big_turns_and_jumps_are_cuts() {
        assert!(is_cut(&ident(), &turn(60.0)));
        assert!(is_cut(&ident(), &turn(180.0)));
        let mut m = ident();
        m[3] = [3000.0, 0.0, 0.0, 1.0];
        assert!(is_cut(&ident(), &m));
    }

    #[test]
    fn an_orbit_far_from_the_origin_is_not_a_cut() {
        // Camera 300 units from a player 5000 units from the world's
        // origin, turning 10 degrees about the player in one frame.
        let proj: Mat4 = [[300.0, 0.0, 0.0, 0.0], [0.0, 300.0, 0.0, 0.0], [2048.0, 2048.0, 1.0, 1.0], [0.0, 0.0, -1.0, 0.0]];
        let view = |deg: f32| {
            let v = sor_native::interp::View {
                pos: [5000.0 + 300.0 * deg.to_radians().sin(), 100.0, 5000.0 - 300.0 * deg.to_radians().cos()],
                target: [5000.0, 50.0, 5000.0],
                up: [0.0, 1.0, 0.0],
            };
            sor_native::interp::mul(&sor_native::interp::look_at(&v).unwrap(), &proj)
        };
        assert!(!is_cut(&view(0.0), &view(10.0)));
        assert!(!is_cut(&view(0.0), &view(40.0)));
        assert!(is_cut(&view(0.0), &view(90.0)), "a big turn still is");
        let e = eye(&view(0.0)).unwrap();
        assert!((e[0] - 5000.0).abs() < 0.5 && (e[1] - 100.0).abs() < 0.5 && (e[2] - 4700.0).abs() < 0.5, "{e:?}");
    }

    #[test]
    fn modes_parse() {
        for m in AntiAliasing::ALL {
            assert_eq!(AntiAliasing::parse(m.name()), Some(m));
        }
        assert_eq!(AntiAliasing::parse("XeSS"), Some(AntiAliasing::Xess));
        assert_eq!(AntiAliasing::parse("fsr4"), Some(AntiAliasing::Fsr));
        assert_eq!(AntiAliasing::parse("DLAA"), Some(AntiAliasing::Dlss));
        assert_eq!(AntiAliasing::parse("x"), None);
    }
}
