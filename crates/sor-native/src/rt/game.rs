//! Ray tracing and PBR in the game's own frame.
//!
//! The renderer hands this module what it drew natively this frame
//! (characters and objects as [`ModelSet`]s, level geometry as
//! [`StageSet`]s, with the camera and lights the game gave them) and the
//! texture each draw used. After the last of them [`GameRt::render`]:
//!
//! 1. builds the acceleration structures: level parts are static meshes in
//!    their own space, placed by an instance transform; characters are
//!    skinned on the CPU into world space and rebuilt each frame;
//! 2. draws a thin prepass (depth, world normal, roughness and metal, and
//!    whether the pixel is a character or level geometry) from the same
//!    triangles;
//! 3. runs the tracer ([`RtView`]): shadows, ambient occlusion, bounce
//!    light and reflections, denoised;
//! 4. composites the result onto the game's picture (`rt_game.wgsl`):
//!    blocked light is taken away, occlusion darkens the ambient share,
//!    bounce light tints it, PBR highlights and reflections are added.
//!
//! Render-only. The game's colours stay as they are wherever the prepass
//! and the game's depth disagree (effects, see-through parts, anything
//! still drawn by the GS path), and with [`RtQuality::Off`] nothing here
//! runs.
//!
//! PBR materials: each texture gets a [`PbrMaterial`] (roughness, metal)
//! from what the texture looks like, and the parts the game itself draws
//! with its specular light map (model[12]/[13]) are treated as polished
//! metal. A texture pack's authored maps can replace these later through
//! the same [`MaterialTable`] key.

use sor_fast::HashMap;

use bytemuck::{Pod, Zeroable};

use super::gpu::{
    uniform, Attachment, Bind, Buffer, BufferUsage, ColorTarget, Compare, DepthAttachment, DepthState, Draw, Format, Image, ImageDesc, ImageUsage, Pipeline,
    RasterDesc, Res, RtGpu, Sampler, TargetWrite, VertexAttr, VertexFormat,
};
use super::layers;
use super::{
    invert, mul, pixel_from_world, world_from_pixel, AlbedoImage, RtFrameInput, RtInstance, RtLight, RtLightKind, RtMesh, RtQuality, RtScene, RtSettings,
    RtVertex, RtView, ScreenTrace, MASK_ALL, MASK_SHADOW, PREPASS_NORMAL_FORMAT,
};
use super::pt::{self as ptm, PtFrameInput, PtSettings, PtView};
use crate::items::{Blend, Mat4, MeshKey, ModelDraw, ModelMesh, ModelProgram, ModelSet, StageLights, StageMesh, StageProgram, StageSet, TexRef};
use crate::pbr::{flags, MaterialTable, PbrId, PbrMaterial};
use crate::reference;

#[path = "dynlights.rs"]
pub mod dynlights;
#[path = "level_dump.rs"]
mod dump;

/// How strongly each traced term changes the picture. `SOR_RT_TUNE` can
/// override them for tuning: `sun=0.6,ao=0.85,...`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuning {
    /// Share of a level pixel's baked light that is the key light (what its
    /// shadow takes away).
    pub sun_share: f32,
    pub ao: f32,
    pub gi: f32,
    /// How much of the bounce light's own colour tints the picture (0:
    /// brightness only). The game's colours already carry the scene's
    /// colour bleeding: a full tint (0.5, the old value) pushed the sand's
    /// orange into everything (saturation +20% in the arena).
    /// `SOR_RT_TUNE=gitint=0.5` = old.
    pub gi_tint: f32,
    pub highlights: f32,
    pub reflections: f32,
    /// How much a metal's diffuse colour gives way to its reflection.
    pub metal_darken: f32,
    /// Strength of shadows on characters (they are already lit by the
    /// game's lights, which know nothing of occluders).
    pub character_shadows: f32,
    /// Ray start offset from the surface, world units (the game's depth
    /// buffer is 24-bit, so positions read back from it are only that
    /// exact).
    pub bias: f32,
    /// Ambient occlusion reach, world units.
    pub ao_radius: f32,
    /// A level part around the eye whose smallest extent is over this
    /// (world units) is a sky dome: not traced.
    pub sky_span: f32,
    /// Level geometry casts shadows from the characters' key light. Off by
    /// default: the levels' own light is baked with the artists' shadows,
    /// and the characters' light does not come from the level's sun, so
    /// level-on-level shadows fight the picture. Characters still shadow
    /// the level and each other; the level still occludes ambient light
    /// and shows in reflections.
    pub level_shadows: bool,
    /// Rigid (unskinned) models cast shadow rays too (`propshadow=1`).
    pub prop_shadows: bool,
    /// Brightness floor scale: 1 keeps at least ~40% of the game's own
    /// shading on blocked pixels, 0 lets them go black (`floor=`).
    pub floor: f32,
    /// Experiments (`SOR_RT_TUNE`): denoise=0, maxdist=N (longest ray),
    /// opaque=1 (treat every model as opaque: no alpha-test candidates),
    /// half=0|1 (force trace resolution), lights=N (shadowed lights).
    pub denoise: Option<bool>,
    pub max_distance: Option<f32>,
    pub force_opaque: bool,
    pub half_res: Option<bool>,
    pub shadow_lights: Option<u32>,
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning {
            sun_share: 0.55,
            ao: 0.8,
            gi: 0.35,
            gi_tint: 0.1,
            highlights: 0.6,
            reflections: 0.8,
            metal_darken: 0.35,
            character_shadows: 0.8,
            bias: 2.0,
            ao_radius: 60.0,
            sky_span: 8000.0,
            level_shadows: false,
            prop_shadows: false,
            floor: 1.0,
            denoise: None,
            max_distance: None,
            force_opaque: false,
            half_res: None,
            shadow_lights: None,
        }
    }
}

impl Tuning {
    /// The defaults with `SOR_RT_TUNE` applied.
    pub fn from_env() -> Self {
        let mut t = Tuning::default();
        if let Ok(s) = sor_fast::env::var("SOR_RT_TUNE") {
            for kv in s.split(',') {
                let Some((k, v)) = kv.split_once('=') else { continue };
                let Ok(v) = v.trim().parse::<f32>() else { continue };
                match k.trim() {
                    "sun" => t.sun_share = v,
                    "ao" => t.ao = v,
                    "gi" => t.gi = v,
                    "gitint" => t.gi_tint = v,
                    "spec" => t.highlights = v,
                    "refl" => t.reflections = v,
                    "metal" => t.metal_darken = v,
                    "char" => t.character_shadows = v,
                    "bias" => t.bias = v,
                    "aorad" => t.ao_radius = v,
                    "sky" => t.sky_span = v,
                    "levelshadow" => t.level_shadows = v != 0.0,
                    "propshadow" => t.prop_shadows = v != 0.0,
                    "floor" => t.floor = v,
                    "denoise" => t.denoise = Some(v != 0.0),
                    "maxdist" => t.max_distance = Some(v),
                    "opaque" => t.force_opaque = v != 0.0,
                    "half" => t.half_res = Some(v != 0.0),
                    "lights" => t.shadow_lights = Some(v as u32),
                    _ => {}
                }
            }
        }
        t
    }
}

/// The frame buffer the scene was drawn into, as the renderer holds it:
/// images the host imported into the [`RtGpu`] backend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtTarget {
    /// The game's colour target (format: the `color_format` given to
    /// [`GameRt::new`]). The composite draws into it.
    pub color: Image,
    /// The game's depth buffer (`Depth32Float`), same size as `color`.
    pub depth: Image,
    /// Size of the frame buffer in GS pixels.
    pub gs_size: [f32; 2],
    /// `ZBUF.PSM` of the depth buffer.
    pub zpsm: u8,
    /// Texel rows of `color` that are on screen, from the top; 0 = all.
    /// The path tracer traces only these: the PC picture is taller than
    /// the screen (a 512-line guard band), and at 4K the full height made
    /// its images several GB (out of GPU memory, device lost).
    pub rows: u32,
}

/// The raster pass already shades with a material pack's normal and AO
/// maps (F1 Material shading, `Renderer::set_materials`): the composite
/// then leaves bump shading and pack AO out (doubled, they made walls look
/// gritty: every dark speck a deep pit). `SOR_RT_BUMP=1`: always apply.
static RASTER_MATERIALS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_raster_materials(on: bool) {
    RASTER_MATERIALS.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn raster_materials() -> bool {
    RASTER_MATERIALS.load(std::sync::atomic::Ordering::Relaxed) && !sor_fast::env::var("SOR_RT_BUMP").is_ok_and(|v| v == "1")
}

/// Counters for the stats line and the tests.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GameRtStats {
    pub frames: u64,
    pub model_draws: u32,
    /// People left out: not in the picture, not in the rays (`bounds`).
    pub unseen: u32,
    pub stage_draws: u32,
    pub triangles: u64,
    pub instances: u32,
    /// Level meshes among them traced as one joined piece.
    pub joined: u32,
    /// People traced as one piece each.
    pub whole: u32,
    /// How many of the ways to time are on ([`super::pt`]'s `Ways`).
    pub ways: u32,
    pub blas_builds: u32,
    pub blas_updates: u32,
    pub lights: u32,
    pub materials: u32,
    /// CPU time of the last frame's work here, ms.
    pub cpu_ms: f32,
}

/// GPU time of each phase (`SOR_RT_GPU_TIMES=1`, and the backend's timers
/// on): build, prepass, trace + denoise, copies, composite. These are the
/// [`RtGpu::timer`] names [`GameRt::render`] (and [`RtView::render`]) use.
///
/// Path tracing ([`GameRt::set_path_tracing`]) uses "build", "prepass" and
/// "copy" too, then "pt_di" (direct light), "pt_gi" (bounce light),
/// "pt_gi_reuse" (its spatial reuse), "pt_sharc" (radiance cache
/// resolve), "pt_spec" (specular and the noisy colour), "pt_denoise" (the fallback
/// denoiser, or taking the host's denoised image) and "pt_composite". The
/// host times DLSS Ray Reconstruction as "pt_rr" (`sor_native_rhi::rt_rr`).
pub const PHASES: [&str; 18] = [
    "build",
    "prepass",
    "trace",
    "temporal",
    "atrous",
    "resolve",
    "copy",
    "composite",
    "pt_di",
    "pt_gi",
    "pt_spec",
    "pt_denoise",
    "pt_composite",
    "pt_rr",
    "volume",
    "dynamic",
    "pt_gi_reuse",
    "pt_sharc",
];
const NPH: usize = PHASES.len();

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PreVertex {
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    /// The light the game draws here (level: its stored light; characters:
    /// their own, halved), for areas lit by real lights ([`super::relight`]).
    color: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PreFrame {
    pixel_from_world: Mat4,
    size: [f32; 4],
    eye: [f32; 4],
    /// Direction to the key light (xyz), w = 1 when there is one: shades
    /// normal-mapped bumps.
    key_light: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PreDraw {
    model: Mat4,
    params: [f32; 4],
    /// Texture-pack maps: map slot (-1 none), which maps (bits: 1 normal,
    /// 2 roughness, 4 metal, 8 ao), 1 when the texture clamps to its edge
    /// (else it repeats), the side it is drawn from ([`stage_side`],
    /// [`model_side`]; 0 = both).
    maps: [f32; 4],
    _pad: [f32; 40],
}

/// The path tracer's prepass vertex: [`PreVertex`] plus last frame's
/// position (same space as `pos`) and the vertex colour (level geometry's
/// baked light, RGBA8 with 255 = the PS2's 0x80).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PtVertex {
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    prev: [f32; 3],
    color: [u8; 4],
}

const PT_VERTEX_SIZE: u64 = std::mem::size_of::<PtVertex>() as u64;

/// `PtPreFrame` in `pt_game.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PtPreFrame {
    pixel_from_world: Mat4,
    prev_pixel_from_world: Mat4,
    size: [f32; 4],
    eye: [f32; 4],
    key_light: [f32; 4],
    room_lo: [f32; 4],
    room_hi: [f32; 4],
}

/// `PtComp` in `pt_game.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PtComp {
    misc: [f32; 4],
    /// xy: where in the denoised picture this pixel's colour is, relative
    /// to the pixel (texels): minus the jitter when the denoiser gave back
    /// an unjittered picture (Ray Reconstruction), else 0.
    shift: [f32; 4],
}

/// Indices that draw `triangles` from the last to the first. Their last 3n
/// draw the first n that way.
fn backward_indices(triangles: u32) -> Vec<u32> {
    (0..triangles).rev().flat_map(|t| [t * 3, t * 3 + 1, t * 3 + 2]).collect()
}

/// How far the game's depth may be from the prepass's (relative, absolute).
const PT_MATCH: [f32; 2] = [2e-3, 4e-6];
/// `pt_debug` of [`GameRt::composite_pt_noisy`]'s composite.
const PT_VIEW_NOISY: u32 = 100;

const PT_PRE_FRAME_SIZE: u64 = std::mem::size_of::<PtPreFrame>() as u64;
const PT_COMP_SIZE: u64 = std::mem::size_of::<PtComp>() as u64;

/// What [`GameRt::render_pt`] leaves for DLSS Ray Reconstruction, render
/// resolution (the size of the game's colour target). Formats:
///
/// | field | format | holds |
/// |---|---|---|
/// | `color` | Rgba16Float | noisy linear HDR radiance (exposure not applied) |
/// | `diffuse_albedo` | Rgba16Float | linear, base * (1 - metal) |
/// | `specular_albedo` | Rgba16Float | linear, split-sum env BRDF of F0 |
/// | `normal_roughness` | Rgba16Float | world normal xyz, perceptual roughness a |
/// | `depth` | Depth32Float | hardware depth, GS convention: larger is nearer, 0 = nothing drawn (reversed-Z style) |
/// | `linear_depth` | R32Float | view depth (the camera's w, world units), 0 = nothing drawn |
/// | `motion` | Rg16Float | current minus previous position, render pixels (DLSS wants previous minus current: scale by -1) |
///
/// The camera is not jittered here; a host that jitters the game's camera
/// passes its jitter to RR itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PtOutputs {
    pub size: [u32; 2],
    pub color: Image,
    pub diffuse_albedo: Image,
    pub specular_albedo: Image,
    pub normal_roughness: Image,
    pub depth: Image,
    pub linear_depth: Image,
    pub motion: Image,
    /// World distance to what each pixel's reflection shows (`R32Float`).
    pub specular_hit_distance: Image,
}

/// The camera of a path-traced frame ([`GameRt::pt_camera`]), as DLSS Ray
/// Reconstruction takes it: column-vector matrices stored column-major
/// (what the RR guide calls "row major, left multiplication"), no jitter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PtCamera {
    /// World to view: x right, y up, z forward (distance in front of the
    /// eye), world units.
    pub world_to_view: [f32; 16],
    /// View to clip: x and y in -w..w (y up), z/w the game's hardware
    /// depth (larger is nearer), w the view z times a constant.
    pub view_to_clip: [f32; 16],
    /// The frame dropped history (first frame, camera cut, mode change).
    pub reset: bool,
    /// The sub-pixel jitter the frame was traced with (render pixels, +x
    /// right, +y down; [`GameRt::set_jitter`]); the matrices above have
    /// none.
    pub jitter: [f32; 2],
}

/// Splits a perspective `pixel_from_world` (world to `(x w, y w, depth w,
/// w)`, pixels of a `size` frame, y down) into a rigid world-to-view matrix
/// and the view-to-clip rest, so `ndc_from_pixel * pixel_from_world =
/// view_to_clip * world_to_view` exactly. The view axes come from the
/// matrix's rows (Gram-Schmidt: forward from the w row, up from the y row,
/// right from the x row), the eye from its null space ([`eye_of`]).
pub fn view_and_projection(pixel_from_world: &Mat4, size: [u32; 2]) -> Option<([f32; 16], [f32; 16])> {
    let m = pixel_from_world;
    let row = |r: usize| [m[0][r] as f64, m[1][r] as f64, m[2][r] as f64];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let unit = |a: [f64; 3]| {
        let l = dot(a, a).sqrt();
        (l > 1e-12 && l.is_finite()).then(|| a.map(|x| x / l))
    };
    let reject = |a: [f64; 3], n: [f64; 3]| {
        let d = dot(a, n);
        [a[0] - d * n[0], a[1] - d * n[1], a[2] - d * n[2]]
    };
    let f = unit(row(3))?;
    // Pixel y grows downward: the y row's direction points down.
    let down = unit(reject(row(1), f))?;
    let up = down.map(|x| -x);
    let right = unit(reject(reject(row(0), f), up))?;
    let eye = eye_of(m)?.map(|x| x as f64);
    let t = |a: [f64; 3]| -dot(a, eye) as f32;
    let (r, u) = (right.map(|x| x as f32), up.map(|x| x as f32));
    let fw = f.map(|x| x as f32);
    let view: Mat4 = [[r[0], u[0], fw[0], 0.0], [r[1], u[1], fw[1], 0.0], [r[2], u[2], fw[2], 0.0], [t(right), t(up), t(f), 1.0]];
    let (w, h) = (size[0].max(1) as f32, size[1].max(1) as f32);
    let ndc_from_pixel: Mat4 = [[2.0 / w, 0.0, 0.0, 0.0], [0.0, -2.0 / h, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [-1.0, 1.0, 0.0, 1.0]];
    let proj = super::mul(&super::mul(&ndc_from_pixel, m), &super::invert(&view)?);
    let flat = |a: &Mat4| -> [f32; 16] { std::array::from_fn(|i| a[i / 4][i % 4]) };
    Some((flat(&view), flat(&proj)))
}

/// A material map from a texture pack (`<id>_normal.png` and so on), RGBA8
/// texels with red in the low byte, as the PNG stores it.
pub struct PackMap<'a> {
    /// `normal`, `roughness`, `metal`, `ao` (others are ignored).
    pub kind: &'a str,
    pub width: u32,
    pub height: u32,
    pub texels: &'a [u32],
}

/// Side of each layer of the prepass's texture arrays (colours, and the pack
/// maps resampled to it): 512, the size the material maps are made at. At 256
/// people were coarse up close under path tracing. `SOR_RT_TEX_SIDE` (tests,
/// little video memory): 256 takes a quarter of the memory.
fn layer_side() -> u32 {
    static V: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_RT_TEX_SIDE").ok().and_then(|v| v.trim().parse().ok()).filter(|v| [128, 256, 512, 1024].contains(v)).unwrap_or(512))
}

/// Mip levels of a layer (512 down to 32): without them small, far or slanted
/// surfaces read single texels, which crawled as the camera moved. No smaller:
/// a character's texture is a patchwork, whose pieces would run together.
const LAYER_MIPS: u32 = 5;

/// A layer (`side * side` RGBA texels) with its smaller levels after it, each
/// 2 x 2 texels averaged. `strands`: the alpha is a hair direction (255 none),
/// which must not be averaged with the texels that have none.
fn with_mips(mut chain: Vec<u8>, side: u32, strands: bool) -> Vec<u8> {
    let (mut n, mut from) = (side as usize, 0);
    chain.reserve(n * n * 4 / 2);
    for _ in 1..LAYER_MIPS {
        let to = chain.len();
        chain.resize(to + (n / 2) * (n / 2) * 4, 0);
        let (above, below) = chain.split_at_mut(to);
        for (rows, out) in above[from..].chunks_exact(n * 8).zip(below.chunks_exact_mut(n / 2 * 4)) {
            half_row(rows, n, out, strands);
        }
        from = to;
        n /= 2;
    }
    chain
}

/// One row of the next mip from two rows of `n` texels.
fn half_row(rows: &[u8], n: usize, out: &mut [u8], strands: bool) {
    let (a, b) = rows.split_at(n * 4);
    for ((a, b), t) in a.chunks_exact(8).zip(b.chunks_exact(8)).zip(out.chunks_exact_mut(4)) {
        for c in 0..4 {
            t[c] = ((a[c] as u16 + a[c + 4] as u16 + b[c] as u16 + b[c + 4] as u16 + 2) / 4) as u8;
        }
        if strands {
            // One of the directions there are, if half have one.
            let mut d = [a[3], a[7], b[3], b[7]];
            d.sort_unstable();
            t[3] = if d[1] < 255 { d[0] } else { 255 };
        }
    }
}

/// Writes a [`with_mips`] chain to layer `layer` of `image`.
fn write_chain(gpu: &mut dyn RtGpu, image: Image, layer: u32, side: u32, chain: &[u8]) {
    let mut at = 0;
    for mip in 0..LAYER_MIPS {
        let n = (side >> mip) as usize;
        gpu.write_image_mip(image, layer, mip, &chain[at..at + n * n * 4]);
        at += n * n * 4;
    }
}

/// `w * h` texels stretched to a layer: smoothly, as the game's own bilinear
/// sampling shows them (repeated texels made blocks and chequers of small
/// textures).
fn stretch(w: usize, h: usize, src: &[u8], side: u32) -> Vec<u8> {
    let n = side as usize;
    if (w, h) == (n, n) {
        return src.to_vec();
    }
    // Source texels either side of a layer texel's centre, and the second's
    // share out of 256.
    let steps = |len: usize| -> Vec<(usize, usize, u32)> {
        (0..n)
            .map(|i| {
                let p = (((2 * i + 1) * len * 128) / n) as i64 - 128;
                let k = p.max(0) as usize;
                let a = (k >> 8).min(len - 1);
                (a, (a + 1).min(len - 1), (k & 255) as u32)
            })
            .collect()
    };
    let (xs, ys) = (steps(w), steps(h));
    let row = |y: usize, out: &mut Vec<u16>| {
        let (r, _) = src[y * w * 4..(y + 1) * w * 4].as_chunks::<4>();
        out.resize(n * 4, 0);
        for (o, &(a, b, f)) in out.as_chunks_mut::<4>().0.iter_mut().zip(&xs) {
            // 255 * 256 at most.
            let (p, q, f) = (r[a], r[b], f as u16);
            *o = std::array::from_fn(|c| p[c] as u16 * (256 - f) + q[c] as u16 * f);
        }
    };
    let mut out = vec![0u8; n * n * 4];
    let mut rows = [(usize::MAX, Vec::new()), (usize::MAX, Vec::new())];
    for (&(a, b, f), out) in ys.iter().zip(out.chunks_exact_mut(n * 4)) {
        for (k, y) in [a, b].into_iter().enumerate() {
            if rows[k].0 != y {
                if k == 0 && rows[1].0 == y {
                    rows.swap(0, 1);
                } else {
                    rows[k].0 = y;
                    row(y, &mut rows[k].1);
                }
            }
        }
        let (f, g) = (f as u16, 256 - f as u16);
        for ((o, &p), &q) in out.iter_mut().zip(&rows[0].1).zip(&rows[1].1) {
            // `(p * g + q * f + (1 << 15)) >> 16` in 16 bits (`p`, `q` are
            // at most 255 * 256), twice as quick.
            let high = (p >> 8) * g + (q >> 8) * f;
            let low = (p & 255) * g + (q & 255) * f;
            *o = ((high + (low >> 8) + 128) >> 8) as u8;
        }
    }
    out
}

/// Most map slots (two array layers each: normal, then roughness/metal/ao).
/// `SOR_RT_MAP_SLOTS` lowers it (tests of slot reuse).
fn map_slots() -> u32 {
    sor_fast::env::var("SOR_RT_MAP_SLOTS").ok().and_then(|v| v.parse().ok()).unwrap_or(120u32).clamp(1, 120)
}

#[derive(Clone, Copy, Debug)]
struct MapInfo {
    slot: u32,
    bits: u32,
    roughness: f32,
    metallic: f32,
}

/// The texture-pack maps the prepass reads, one texture array.
struct MapStore {
    by_id: HashMap<u64, Option<MapInfo>>,
    /// CPU copies of every slot's two layers (re-uploaded when the array grows).
    layers: Vec<[Vec<u8>; 2]>,
    /// Texture ids (with aliases) using each slot, and the frame it was last
    /// drawn: when all slots are taken, the least recently drawn is reused
    /// (its textures are looked up again if they come back).
    owners: Vec<Vec<u64>>,
    last_used: Vec<u64>,
    frame: u64,
    /// The array on the GPU: the slots above that are drawn have places in it.
    gpu: layers::Slots,
    full_warned: bool,
}

const PRE_DRAW_STRIDE: u64 = std::mem::size_of::<PreDraw>() as u64;
const PRE_FRAME_SIZE: u64 = std::mem::size_of::<PreFrame>() as u64;
const PRE_VERTEX_SIZE: u64 = std::mem::size_of::<PreVertex>() as u64;
const COMP_SIZE: u64 = std::mem::size_of::<Comp>() as u64;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Comp {
    world_from_pixel: Mat4,
    eye: [f32; 4],
    misc: [f32; 4],
    ambient: [f32; 4],
    light_dir: [[f32; 4]; 3],
    light_col: [[f32; 4]; 3],
    tune0: [f32; 4],
    tune1: [f32; 4],
    room_lo: [f32; 4],
    room_hi: [f32; 4],
    /// xy: where the denoised layers hold a pixel's value, from the pixel
    /// (texels): minus the jitter ([`layers_rejitter`]).
    shift: [f32; 4],
}

const KIND_MODEL: f32 = 0.5;
const KIND_LEVEL: f32 = 1.0;
/// How much of a crude body's own normal stays beside the up one
/// ([`people`]).
const FIGURE_SHAPE: f32 = 0.8;
/// Material keys: a texture is a different material on a level part
/// (prelit) and on a shiny character part.
const KEY_LEVEL: u64 = 0x9e37_79b9_7f4a_7c15;
const KEY_SHINY: u64 = 0xc2b2_ae3d_27d4_eb4f;

/// A level mesh split by texture group, in its own space.
struct StageGeo {
    groups: Vec<StageGroup>,
    /// The prepass vertices, kept only for a level dump ([`dump`]).
    kept: Vec<PreVertex>,
    vbuf: Buffer,
    /// The path tracer's prepass vertices ([`PtVertex`], same order), made
    /// the first time path tracing draws the mesh.
    pt_vbuf: Option<Buffer>,
}

/// A relief mesh ([`crate::relief`]) made ready for ray tracing on any
/// thread ([`prepare_relief`]).
pub struct PreparedStage {
    groups: Vec<PreparedGroup>,
    pre: Vec<PreVertex>,
}

struct PreparedGroup {
    first: u32,
    count: u32,
    /// [`StageGroup::shaded`].
    shaded: u32,
    verts: Vec<RtVertex>,
    indices: Vec<u32>,
    lo: [f32; 3],
    hi: [f32; 3],
}

impl PreparedStage {
    /// Bytes it holds on the CPU.
    pub fn bytes(&self) -> usize {
        self.pre.len() * PRE_VERTEX_SIZE as usize + self.groups.iter().map(|g| g.verts.len() * std::mem::size_of::<RtVertex>() + g.indices.len() * 4).sum::<usize>()
    }
}

/// What [`GameRt::stage_geo`] makes of a level mesh, with the normals given
/// per vertex and corners shared between triangles.
///
/// `normals`: what the picture is shaded with (0: only rays see it, it can
/// lie in the very plane of another wall), `flat`: what a ray that hits the
/// mesh sees (its flat face, as for every level mesh).
pub fn prepare_relief(mesh: &StageMesh, normals: &[[f32; 3]], flat: &[[f32; 3]]) -> PreparedStage {
    let mut pre: Vec<PreVertex> = Vec::new();
    let mut groups: Vec<PreparedGroup> = Vec::with_capacity(mesh.groups.len());
    let strip = reference::stage_strip(mesh);
    let mut at = 0;
    for g in 0..mesh.groups.len() as u32 {
        let mut p = PreparedGroup { first: pre.len() as u32, count: 0, shaded: 0, verts: Vec::new(), indices: Vec::new(), lo: [f32::MAX; 3], hi: [f32::MIN; 3] };
        let mut seen: HashMap<([u32; 3], [u16; 2], [u32; 3]), u32> = HashMap::new();
        let start = at;
        while at < strip.len() && strip[at].0 == g {
            at += 1;
        }
        // Evenly lit bright faces at the end, as `stage_tris` puts them.
        let (flat_lit, mut order): (Vec<usize>, Vec<usize>) =
            strip[start..at].iter().map(|s| s.1 as usize).partition(|&i| evenly_lit([2, 1, 0].map(|k| &mesh.vertices[i - k])));
        let seen_too = |i: &usize| normals[*i] != [0.0; 3];
        p.shaded = 3 * order.iter().filter(|i| seen_too(i)).count() as u32;
        order.extend(flat_lit);
        for i in order {
            // Twice as long: `relief_normal` in the prepass shaders. Where
            // nothing leans, the normal turns to the eye as on every level
            // mesh (bowls and awnings are two sheets back to back).
            let long = if (i - 2..=i).any(|k| normals[k] != flat[k]) { 2.0 } else { 1.0 };
            for k in [i - 2, i - 1, i] {
                let (v, n) = (&mesh.vertices[k], flat[k]);
                let lean = normals[k].map(|x| x * long);
                let uv = [v.uv[0] as f32 / 4096.0, v.uv[1] as f32 / 4096.0];
                if seen_too(&i) {
                    pre.push(PreVertex { pos: v.pos, normal: lean, uv, color: [v.rgbf[0], v.rgbf[1], v.rgbf[2], 255] });
                }
                let next = p.verts.len() as u32;
                let id = *seen.entry((v.pos.map(f32::to_bits), v.uv, n.map(f32::to_bits))).or_insert(next);
                if id == next {
                    let c = |x: u8| ((x as u32 * 2).min(255)) as u8;
                    p.verts.push(RtVertex::new(v.pos, n, uv, [c(v.rgbf[0]), c(v.rgbf[1]), c(v.rgbf[2]), 255]));
                    for a in 0..3 {
                        p.lo[a] = p.lo[a].min(v.pos[a]);
                        p.hi[a] = p.hi[a].max(v.pos[a]);
                    }
                }
                p.indices.push(id);
            }
        }
        p.count = pre.len() as u32 - p.first;
        groups.push(p);
    }
    PreparedStage { groups, pre }
}

struct StageGroup {
    /// Range of the group's prepass vertices in `StageGeo::vbuf`.
    first: u32,
    count: u32,
    /// How many of them are not evenly lit bright faces ([`stage_tris`]).
    shaded: u32,
    /// Static mesh key in the scene (0 = nothing to trace).
    key: u64,
    /// Bounds in the mesh's own space (sky domes are skipped).
    lo: [f32; 3],
    hi: [f32; 3],
}

/// See [`GameRt::covered`].
pub type Covered = std::sync::Arc<sor_fast::HashSet<(crate::items::PartKey, MeshKey, u32)>>;

/// One prepass draw of a level group, or of its last vertices from `skip` on.
#[derive(Clone, Copy)]
struct StageCall {
    draw: u32,
    mesh: MeshKey,
    group: usize,
    skip: u32,
    count: u32,
    /// A sheet laid on a wall (path tracing): drawn over it like a model's
    /// blended parts.
    laid: bool,
}

/// How thick a flat sheet laid on a wall can be (game units): the ones
/// seen are 4 to 9, as a wall leans or steps.
const LAID_SHEET: f32 = 12.0;

/// The least stored light of a window pane (0x80 = 1.0).
const PANE_LIGHT: u8 = 100;

/// Stored light without its hue (`relight::AreaLight::paint`).
fn brightness(c: [u8; 4]) -> [u8; 4] {
    let m = c[0].max(c[1]).max(c[2]);
    [m, m, m, c[3]]
}

/// Whether a triangle's stored light is bright, and the same all over or on
/// one single texel (a sky painted in its corners).
fn evenly_lit(t: [&crate::items::StageVertex; 3]) -> bool {
    let light = |v: &crate::items::StageVertex| [v.rgbf[0], v.rgbf[1], v.rgbf[2]];
    let same = t.iter().all(|v| light(v) == light(t[0])) || t.iter().all(|v| v.uv == t[0].uv);
    same && t.iter().all(|v| v.rgbf[1] >= PANE_LIGHT)
}

/// The triangles of group `g`, those lit brightly and evenly at the end, and
/// how many those are: a window pane has no shading, the wall round it has.
fn stage_tris<'a>(mesh: &'a StageMesh, strip: &[(u32, u32)], g: u32) -> (Vec<[&'a crate::items::StageVertex; 3]>, usize) {
    let tris = strip.iter().filter(|(gg, _)| *gg == g).map(|&(_, i)| [2, 1, 0].map(|k| &mesh.vertices[i as usize - k]));
    let (flat, mut all): (Vec<_>, Vec<_>) = tris.partition(|t| evenly_lit(*t));
    let n = flat.len();
    all.extend(flat);
    (all, n)
}

/// A model mesh made ready for the tracer, on any thread
/// ([`prepare_model_mesh`]); every key with the same mesh shares it.
#[derive(Clone)]
pub struct PreparedModel(std::sync::Arc<ModelGeo>);

/// The work of [`GameRt::add_model_mesh`] for a detailed model's mesh read
/// from a file. Under one key it never changes, so its corners are shared as
/// the crowds' are (three of four are copies).
pub fn prepare_model_mesh(mesh: &ModelMesh) -> PreparedModel {
    let tris = reference::strip_indices_continuous(mesh);
    let indices: Vec<u32> = tris.iter().flatten().copied().collect();
    let tight = (crate::weld::on() && super::skin::share_corners_on()).then(|| super::skin::shared_corners(&mesh.vertices, &indices));
    PreparedModel(std::sync::Arc::new(ModelGeo { mesh: mesh.clone(), tris, shape: omm_shape(mesh, &indices), indices, reach: Default::default(), tight }))
}

/// A model mesh's triangle list (cached per mesh).
struct ModelGeo {
    mesh: ModelMesh,
    tris: Vec<[u32; 3]>,
    /// How far its vertices reach from their joints (`bounds`), made when
    /// first asked for.
    reach: std::sync::OnceLock<super::bounds::Reach>,
    /// The crowds' and the detailed meshes: each corner once and the
    /// triangles over those
    /// ([`super::skin::shared_corners`]), what the GPU skins.
    tight: Option<(Vec<crate::items::ModelVertex>, Vec<u32>)>,
    /// `tris` flattened (every draw of the mesh hands these over).
    indices: Vec<u32>,
    /// [`omm_shape`] of the mesh, for `micromap_for`.
    shape: u64,
}

// One copy (`SOR_RT_ONE_COPY`): a skinned draw's vertices and its mesh's
// indices go to the GPU from where they were made, not through the
// scene's arena.
impl super::scene::SharedIndices for ModelGeo {
    fn rt_indices(&self) -> &[u32] {
        &self.indices
    }
}

impl super::skin::SkinMesh for ModelGeo {
    fn vertices(&self) -> &[crate::items::ModelVertex] {
        self.tight.as_ref().map_or(&self.mesh.vertices, |t| &t.0)
    }

    fn indices(&self) -> &[u32] {
        self.tight.as_ref().map_or(&self.indices, |t| &t.1)
    }
}

impl super::scene::SharedVertices for Skinned {
    fn rt_vertices(&self) -> &[RtVertex] {
        &self.0
    }
}

/// Skinned meshes handed to the scene without its CPU copy, and the
/// per-frame maps of skinned positions kept across frames instead of
/// made new (`SOR_RT_ONE_COPY=0`: the copy and new maps, as before).
fn one_copy_on() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_RT_ONE_COPY").map_or(true, |v| v.trim() != "0"))
}

/// A texture as the tracer needs it: a small albedo copy and what the
/// texture says about its material.
struct TexInfo {
    w: u32,
    h: u32,
    rgba: Vec<u8>,
    /// The path tracer's copy: at most 256 texels a side (PS2 textures are
    /// rarely bigger), and the mean colour, linear (when it has no layer).
    full_w: u32,
    full_h: u32,
    full: Vec<u8>,
    mean: [f32; 3],
    /// `mean` without the see-through texels (a gate's holes are black).
    solid: [f32; 3],
    roughness: f32,
    /// Lowest texel alpha (PS2 scale, 0x80 = 1.0): a part whose alpha test
    /// every texel passes is traced as opaque (no any-hit work).
    min_alpha: u8,
    /// Solid but for holes and thin edges (planks, grates, foliage), not a
    /// haze or a thin layer: a blended draw of it is a surface.
    dense: bool,
    /// `full` holds the PS2's alpha doubled (every texel was <= 0x80).
    ps2_alpha: bool,
    /// Share of texels the game's specular light-map pass shows at full
    /// strength: character textures keep a mask in alpha (white on gear,
    /// a grey copy on skin and cloth).
    gear: f32,
    /// Its albedo layer, when a worker made it ([`PreparedTexture::make_layer`]);
    /// taken when the layer is sent, dropped when it is not needed soon.
    layer: Option<Vec<u8>>,
    /// The visit it was last asked for in ([`GameRt::set_visit`]).
    seen: std::sync::atomic::AtomicU64,
}

/// Texture copies let go ([`GameRt::forget_textures`]), to be freed on any
/// thread.
pub struct OldTextures(#[allow(dead_code)] Vec<TexInfo>);

impl TexInfo {
    /// `full` stretched to an albedo layer, with its smaller levels.
    fn albedo_layer(&self) -> Vec<u8> {
        let side = layer_side();
        with_mips(stretch(self.full_w.max(1) as usize, self.full_h.max(1) as usize, &self.full, side), side, false)
    }
}

impl TexInfo {
    /// What shows of it is nearly solid on the whole.
    fn mostly_solid(&self) -> bool {
        let (sum, there) = alpha_there(&self.rgba);
        there > 0 && sum >= there * DENSE_ALPHA
    }
}

enum Collected {
    Models(ModelSet),
    Stage(StageSet),
    /// A water surface path: prepass only (smooth, so it takes
    /// reflections), never an occluder.
    Water(crate::water::WaterSet),
}

/// Water's roughness in the prepass: smooth enough for a sharp reflection
/// (the denoiser and the GGX lobe soften it a little).
const WATER_ROUGHNESS: f32 = 0.04;

struct Targets {
    size: [u32; 2],
    /// Prepass depth, normal and roughness, and kind / material info.
    depth: Image,
    normal: Image,
    info: Image,
    /// Copies of the game's colour and depth: the composite samples them
    /// while it draws into the colour target.
    color_copy: Image,
    game_depth: Image,
    /// The light the game drew with, where real lights replace it
    /// ([`super::relight`]); made when first needed.
    light: Option<Image>,
}

impl Targets {
    fn images(&self) -> impl Iterator<Item = Image> {
        [self.depth, self.normal, self.info, self.color_copy, self.game_depth].into_iter().chain(self.light)
    }
}

/// GPU objects to free at the next [`GameRt::render`] (or
/// [`GameRt::destroy`]): dropped by calls that take no GPU.
#[derive(Default)]
struct Trash {
    buffers: Vec<Buffer>,
    images: Vec<Image>,
    views: Vec<RtView>,
    pt_views: Vec<PtView>,
}

impl Trash {
    fn empty(&mut self, gpu: &mut dyn RtGpu) {
        for b in self.buffers.drain(..) {
            gpu.destroy_buffer(b);
        }
        for i in self.images.drain(..) {
            gpu.destroy_image(i);
        }
        for v in self.views.drain(..) {
            v.destroy(gpu);
        }
        for v in self.pt_views.drain(..) {
            v.destroy(gpu);
        }
    }
}

pub struct GameRt {
    scene: RtScene,
    /// The last traced frame's camera and key light, for
    /// [`Self::volume_shadow`].
    vol: Option<VolFrame>,
    vol_pipeline: Option<Pipeline>,
    vol_buf: Option<Buffer>,
    /// Wet ground level (0 dry, 1 damp, 2 puddles, 3 rain; see
    /// [`Self::set_wetness`]) and which way world y is up (+1 / -1, kept
    /// from the last camera that showed it).
    wet: u8,
    /// Strand hair under path tracing ([`Self::set_strand_hair`]).
    strand_hair: bool,
    up: f32,
    view: Option<RtView>,
    quality: RtQuality,
    pub tuning: Tuning,
    /// The tuning before the style ([`Self::set_full`]).
    base_tuning: Tuning,
    full: bool,
    debug_view: u32,
    materials: MaterialTable,
    /// Material keys already handed to the scene.
    scene_materials: HashMap<u64, PbrId>,
    textures: HashMap<u64, TexInfo>,
    models: HashMap<MeshKey, std::sync::Arc<ModelGeo>>,
    /// Skinned vertices of last frame's model draws by their inputs
    /// (`skin_key`): a draw whose mesh, joints and light are unchanged is
    /// not skinned again (`SOR_RT_DRAW_CACHE`). A mesh's entries go when it
    /// is sent again or forgotten; only the frame's own draws are kept.
    skin_cache: HashMap<u64, (std::sync::Arc<Skinned>, u64, MeshKey)>,
    /// Skinning on the GPU ([`super::skin`]): the model meshes kept there
    /// and the frame's draws.
    gskin: super::skin::GpuSkin,
    gskin_on: bool,
    /// Frames skinned (`skin_cache` ages).
    skin_frame: u64,
    stage_src: HashMap<MeshKey, StageMesh>,
    /// Textures that are natural ground ([`crate::seams::GROUNDS`] row), by
    /// the id they are drawn with; empty while its joins are left alone.
    pub grounds: HashMap<u64, u8>,
    /// The game's texture behind a copy the renderer draws in its place (a
    /// pack's colour, a parallax variant): [`Self::stands_for`].
    originals: HashMap<u64, u64>,
    /// Painted skies (game ids) the modern sky is drawn for: never traced,
    /// whatever the size of their dome.
    skies: sor_fast::HashSet<u64>,
    /// Relief meshes, instead of `stage_src` ([`Self::add_relief_mesh`]).
    relief_src: HashMap<MeshKey, std::sync::Arc<PreparedStage>>,
    /// Relief meshes to build in the next traced frame, before one draws
    /// them.
    relief_new: Vec<MeshKey>,
    stages: HashMap<MeshKey, StageGeo>,
    items: Vec<Collected>,
    targets: Option<Targets>,
    color_format: Format,
    pre_pipeline: Pipeline,
    /// The prepass that also keeps the game's light ([`Targets::light`]).
    pre_lit_pipeline: Option<Pipeline>,
    /// The real lights of the area on screen, when it has them.
    relight: Option<super::relight::AreaLight>,
    pre_frame_buf: Buffer,
    pre_draw_buf: Buffer,
    map_sampler: Sampler,
    maps: MapStore,
    model_vbuf: Buffer,
    model_ibuf: Buffer,
    comp_pipeline: Pipeline,
    comp_buf: Buffer,
    /// Last traced frame's camera, without its jitter.
    prev_pixel_from_world: Option<Mat4>,
    /// This frame's sub-pixel jitter (target texels, +x right, +y down):
    /// the raster scene's, which the prepass and path tracer follow so the
    /// traced picture lines up with the jittered one ([`Self::set_jitter`]).
    jitter: [f32; 2],
    /// The area the static scene was built for ([`Self::set_area`], else
    /// the first mesh's generation).
    generation: Option<u64>,
    /// See [`Self::set_area`].
    area: Option<u64>,
    /// See [`Self::set_visit`].
    visit: u64,
    reset_history: bool,
    /// The preset changed: the view takes the new settings at the next
    /// render.
    settings_changed: bool,
    trash: Trash,
    pub stats: GameRtStats,
    /// `SOR_RT_GPU_TIMES=1`: [`GameRt::gpu_times`] reports.
    times: bool,
    /// Path tracing ([`Self::set_path_tracing`]).
    path_tracing: bool,
    /// The path tracer's knobs (`SOR_RT_TUNE` overrides at start); changes
    /// reach the view at the next render.
    pub pt_settings: PtSettings,
    /// The solid draws whose surface the last path traced picture took over
    /// whole (level: with the group; models: group 0). The game's sky,
    /// glowing panes and whatever is not traced are not in it.
    pub covered: Covered,
    pt: Option<PtState>,
    /// The game's textures at full size for the path tracer's prepass.
    albedo: layers::Slots,
    /// Textures that came with their layer made, and the frame they came.
    brought: Vec<(u64, u64)>,
    /// Last frame's skinned world positions per (draw key, occurrence).
    prev_skinned: HashMap<(u64, u32), std::sync::Arc<Skinned>>,
    /// The frame's skinned-position maps, kept (emptied) for the next
    /// frame so they keep their room (`SOR_RT_ONE_COPY`).
    skinned_spare: (HashMap<u64, u32>, HashMap<(u64, u32), std::sync::Arc<Skinned>>),
    /// This frame is an in-between frame drawn at this alpha between the
    /// last two game frames (`set_between`; None: a game frame).
    between: Option<f32>,
    /// The in-between frame's joints are its own (`set_placed`), not the
    /// lerp of the last two game frames'.
    placed: bool,
    /// This in-between frame traces new bounced light, as a game frame does
    /// (`set_light_due`).
    light_due: bool,
    /// The last two game frames' skinned draws (older first) by (draw
    /// key, occurrence among the skinned draws): an in-between frame
    /// lerps them instead of skinning (`SOR_RT_BETWEEN_REUSE`).
    game_sk: [HashMap<(u64, u32), std::sync::Arc<Skinned>>; 2],
    /// Detailed crowd stand-ins (F1 "Crowd in ray tracing"): bank poses by
    /// id, this frame's people by (instance, j), and each (mesh, pose)'s
    /// geometry in person space, made once.
    crowd_poses: HashMap<u64, crate::items::Joints>,
    crowd_people: HashMap<(u32, u32), (u64, Mat4)>,
    crowd_bank: HashMap<(u64, u64), std::sync::Arc<BankGeo>>,
    /// Opacity micromaps of cut-out meshes, by (shape, texture, indices);
    /// `None` = baked, nothing to gain. Dropped at area loads.
    omm: HashMap<(u64, u64, u64), Option<super::gpu::Micromap>>,
    bank_pool: BankPool,
    /// `SOR_RT_VIEW` for the path tracer's composite.
    pt_debug: u32,
    /// Dynamic lights (fires, moon; [`dynlights`]).
    dynl: dynlights::DynLights,
    /// Reflections and ambient occlusion on their own
    /// ([`Self::set_effects`]): [`EFFECT_AUTO`] .. [`EFFECT_RAYS`].
    refl_mode: u8,
    ao_mode: u8,
    /// The backend traces rays ([`RtGpu::ray_tracing`]).
    can_trace: bool,
}

/// [`GameRt::set_effects`] values. Auto follows the preset (reflections on
/// High and Ultra, ambient occlusion from Medium up).
pub const EFFECT_AUTO: u8 = 0;
/// Off, whatever the preset.
pub const EFFECT_OFF: u8 = 1;
/// Screen-space: stepped through the depth buffer, no rays (any GPU).
/// Traced instead when the tracer runs rays anyway (a preset or the other
/// effect asks for rays).
pub const EFFECT_SCREEN: u8 = 2;
/// Ray-traced; screen-space on a GPU that can't trace.
pub const EFFECT_RAYS: u8 = 3;

/// The path tracer's GPU objects (made at its first frame).
struct PtState {
    view: PtView,
    pre_pipeline: Pipeline,
    /// An alpha-blended part's solid texels, then the thin ones' colour.
    solid_pipeline: Pipeline,
    blend_pipeline: Pipeline,
    level_depth: Pipeline,
    level_pipeline: Pipeline,
    /// [`backward_indices`] and how many.
    backward: (Buffer, u32),
    comp_pipeline: Pipeline,
    pre_frame_buf: Buffer,
    comp_buf: Buffer,
    model_vbuf: Buffer,
    /// Prepass targets beyond [`Targets`]: albedo, baked light, motion.
    albedo: Image,
    bake: Image,
    motion: Image,
    size: [u32; 2],
    /// [`GameRt::render_pt`] recorded a frame [`GameRt::composite_pt`] has
    /// not shown yet.
    pending: bool,
    /// The last [`GameRt::render_pt`] frame's camera (world to render
    /// pixel and depth) and whether it dropped history.
    pixel_from_world: Mat4,
    /// Its jitter (texels).
    jitter: [f32; 2],
    reset: bool,
}

/// One prepass draw of a model part, or of water: `count` indices from
/// `first`.
#[derive(Clone, Copy)]
struct ModelCall {
    draw: u32,
    /// Vertices and indices are the GPU skinning's, the part's own from this
    /// vertex on; `None`: in the frame's own buffers.
    skinned: Option<u32>,
    first: u32,
    count: u32,
    /// Alpha-blended (hair, fringes): the path tracer's prepass blends its
    /// colour over what is behind it.
    blend: bool,
}

/// This frame's camera, lights and prepass draws ([`GameRt::collect`]).
struct Frame {
    lap: std::time::Instant,
    t0: std::time::Instant,
    size: [u32; 2],
    /// Pixel from world with this frame's jitter (what the prepass draws).
    pfw: Mat4,
    /// The same without the jitter (motion history, Ray Reconstruction's
    /// camera).
    pfw_raw: Mat4,
    wfp: Mat4,
    eye: [f32; 3],
    lights: Vec<RtLight>,
    ambient: [f32; 3],
    draws: Vec<PreDraw>,
    stage_calls: Vec<StageCall>,
    model_calls: Vec<ModelCall>,
    /// The model draws are skinned on the GPU ([`super::skin`]).
    gpu_skin: bool,
    /// Crowd people: (draw slot, first vertex, first index, count) in the
    /// bank pool.
    bank_calls: Vec<(u32, u32, u32, u32)>,
    model_verts: Vec<PreVertex>,
    model_idx: Vec<u32>,
    st: GameRtStats,
    pt_model_verts: Vec<PtVertex>,
    point_lights: Vec<RtLight>,
    /// All of a relit area's lights, for the path tracer (`lights`: those
    /// around the player); empty: use `lights`.
    every_light: Vec<RtLight>,
}

/// `SOR_RT_BLEND_CUT=0`: alpha-blended model parts stay out of the rays
/// and the prepass (before Dec 21: path tracing showed what lay under hair).
fn opaque_blend_old() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_RT_BLEND_CUT").is_ok_and(|v| v == "0"))
}

/// `PreDraw`'s figure shape (`pad[11]`) of a draw that is no figure but has
/// blended edges: the prepass keeps how much of each pixel it covers.
const SOFT_EDGE: f32 = 2.0;

/// The sum of the alpha of the texels that show at all, and how many do.
fn alpha_there(small: &[u8]) -> (u32, u32) {
    small.chunks_exact(4).filter(|p| p[3] >= 0x10).fold((0u32, 0u32), |a, p| (a.0 + p[3] as u32, a.1 + 1))
}

/// `TexInfo::dense`: least mean alpha of the texels that show at all.
const DENSE_ALPHA: u32 = 217;

/// `SOR_RT_SOFT_HAIR=0`: alpha-blended model parts have hard edges under
/// path tracing (before Dec 23).
fn soft_hair_on() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_RT_SOFT_HAIR").map_or(true, |v| v != "0"))
}

/// Alpha-tested draws cut in the prepass and level groups traced as
/// cut-out (`SOR_RT_CUTOUT=0`: off, everything solid as before).
fn cutout_prepass_on() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_RT_CUTOUT").map_or(true, |v| v != "0"))
}

/// Most albedo layers (`SOR_RT_ALBEDO_SLOTS`, default 192).
fn albedo_slots() -> u32 {
    sor_fast::env::var("SOR_RT_ALBEDO_SLOTS").ok().and_then(|v| v.parse().ok()).unwrap_or(192u32).clamp(1, 1024)
}

fn texture(gpu: &mut dyn RtGpu, label: &str, size: [u32; 2], format: Format, target: bool) -> Image {
    gpu.create_image(&ImageDesc {
        label,
        width: size[0].max(1),
        height: size[1].max(1),
        layers: 1,
        format,
        usage: ImageUsage { sampled: true, storage: false, target },
    })
}

fn buffer(gpu: &mut dyn RtGpu, label: &str, size: u64, usage: BufferUsage) -> Buffer {
    gpu.create_buffer(label, size.max(16), usage)
}

/// One crowd mesh in one bank pose, person space (shared by everyone in
/// that pose: one BLAS, one set of prepass vertices per frame).
struct BankGeo {
    rv: Vec<RtVertex>,
    pv: Vec<PreVertex>,
    indices: Vec<u32>,
}

/// Frames between relights of a bank pose's prepass vertices (the game's
/// light on them; the crowd's lights barely move).
const BANK_RELIGHT: u64 = 16;
/// The pool starts again past this many vertices (a long session can pass
/// through many poses). It only starts again between frames (never while a
/// frame's draws point into it), and a frame that alone needs more raises
/// the cap ([`BankPool::begin_frame`]).
const BANK_POOL_MAX: usize = 3_000_000;

/// Where a bank pose sits in [`BankPool`].
#[derive(Clone, Copy)]
struct BankSlot {
    pre: Option<u32>,
    pt: Option<u32>,
    first_index: u32,
    count: u32,
    lit: u64,
}

/// The crowd's bank poses on the GPU for the prepass, kept across frames:
/// each pose's vertices are uploaded once (the path tracer's relit now and
/// then), so a frame adds only one draw per person, no vertex copies.
#[derive(Default)]
struct BankPool {
    slots: HashMap<(u64, u64), BankSlot>,
    pre: Vec<PreVertex>,
    pt: Vec<PtVertex>,
    idx: Vec<u32>,
    pre_buf: Option<Buffer>,
    pt_buf: Option<Buffer>,
    idx_buf: Option<Buffer>,
    pre_dirty: Vec<(usize, usize)>,
    pt_dirty: Vec<(usize, usize)>,
    idx_dirty: Vec<(usize, usize)>,
    /// Vertices added since the frame began.
    added: usize,
    /// Current cap (0 means [`BANK_POOL_MAX`]).
    cap: usize,
}

impl BankPool {
    /// Starts a frame: raises the cap if the last frame alone needed more,
    /// and starts the pool again if it is past the cap. Only here, so no
    /// draw of a frame ever points at a pose the same frame cleared.
    fn begin_frame(&mut self) {
        let mut cap = self.cap.max(BANK_POOL_MAX);
        if self.added * 2 > cap {
            cap = self.added * 2;
        }
        self.cap = cap;
        self.added = 0;
        if self.pre.len() + self.pt.len() > cap {
            self.slots.clear();
            self.pre.clear();
            self.pt.clear();
            self.idx.clear();
            self.pre_dirty.clear();
            self.pt_dirty.clear();
            self.idx_dirty.clear();
        }
    }

    /// Whether `bk` needs vertices (new, or due a relight) this frame.
    fn wants(&self, bk: (u64, u64), pt: bool, frame: u64) -> bool {
        match self.slots.get(&bk) {
            None => true,
            Some(s) if pt => s.pt.is_none() || frame >= s.lit + BANK_RELIGHT || frame < s.lit,
            Some(s) => s.pre.is_none(),
        }
    }

    /// Places (or relights) `bk`: (first vertex, first index, index count).
    fn place(&mut self, bk: (u64, u64), geo: &BankGeo, pt: bool, frame: u64, lit: &[[u8; 4]]) -> (u32, u32, u32) {
        let s = match self.slots.get(&bk) {
            Some(&s) => s,
            None => {
                let first_index = self.idx.len();
                self.idx.extend_from_slice(&geo.indices);
                self.idx_dirty.push((first_index, self.idx.len()));
                // Stagger the relights.
                let s = BankSlot { pre: None, pt: None, first_index: first_index as u32, count: geo.indices.len() as u32, lit: frame.saturating_sub((bk.0 ^ bk.1) % BANK_RELIGHT) };
                self.slots.insert(bk, s);
                s
            }
        };
        let mut s = s;
        let at = if pt {
            let pt_verts = geo.pv.iter().enumerate().map(|(i, v)| PtVertex { pos: v.pos, normal: v.normal, uv: v.uv, prev: v.pos, color: lit.get(i).copied().unwrap_or([255; 4]) });
            let at = match s.pt {
                Some(at) => {
                    let a = at as usize;
                    for (d, v) in self.pt[a..a + geo.pv.len()].iter_mut().zip(pt_verts) {
                        *d = v;
                    }
                    at
                }
                None => {
                    let at = self.pt.len() as u32;
                    self.pt.extend(pt_verts);
                    self.added += geo.pv.len();
                    s.pt = Some(at);
                    at
                }
            };
            self.pt_dirty.push((at as usize, at as usize + geo.pv.len()));
            if s.lit + BANK_RELIGHT <= frame || frame < s.lit {
                s.lit = frame;
            }
            at
        } else {
            match s.pre {
                Some(at) => at,
                None => {
                    let at = self.pre.len() as u32;
                    self.pre.extend_from_slice(&geo.pv);
                    self.added += geo.pv.len();
                    self.pre_dirty.push((at as usize, self.pre.len()));
                    s.pre = Some(at);
                    at
                }
            }
        };
        self.slots.insert(bk, s);
        (at, s.first_index, s.count)
    }

    /// Where `bk` already is (no change).
    fn at(&self, bk: (u64, u64), pt: bool) -> Option<(u32, u32, u32)> {
        let s = self.slots.get(&bk)?;
        Some((if pt { s.pt? } else { s.pre? }, s.first_index, s.count))
    }

    /// Uploads what changed: (vertex buffer, index buffer) for the prepass.
    fn sync(&mut self, gpu: &mut dyn RtGpu, pt: bool) -> Option<(Buffer, Buffer)> {
        fn up<T: Pod>(gpu: &mut dyn RtGpu, data: &[T], buf: &mut Option<Buffer>, dirty: &mut Vec<(usize, usize)>, label: &'static str, usage: BufferUsage) {
            let stride = std::mem::size_of::<T>() as u64;
            let need = (data.len().max(1) as u64) * stride;
            if buf.is_none_or(|b| gpu.buffer_size(b) < need) {
                if let Some(old) = buf.take() {
                    gpu.destroy_buffer(old);
                }
                let b = gpu.create_buffer(label, need.next_power_of_two().max(1 << 16), usage);
                if !data.is_empty() {
                    gpu.write_buffer(b, 0, bytemuck::cast_slice(data));
                }
                *buf = Some(b);
                dirty.clear();
                return;
            }
            let b = buf.expect("made");
            dirty.sort_unstable();
            let mut merged: Vec<(usize, usize)> = Vec::new();
            for &(a, e) in dirty.iter() {
                match merged.last_mut() {
                    Some(m) if a <= m.1 => m.1 = m.1.max(e),
                    _ => merged.push((a, e)),
                }
            }
            for (a, e) in merged {
                gpu.write_buffer(b, a as u64 * stride, bytemuck::cast_slice(&data[a..e]));
            }
            dirty.clear();
        }
        if self.slots.is_empty() {
            return None;
        }
        up(gpu, &self.idx, &mut self.idx_buf, &mut self.idx_dirty, "rt crowd indices", BufferUsage::INDEX);
        if pt {
            up(gpu, &self.pt, &mut self.pt_buf, &mut self.pt_dirty, "pt crowd verts", BufferUsage::VERTEX);
            Some((self.pt_buf?, self.idx_buf?))
        } else {
            up(gpu, &self.pre, &mut self.pre_buf, &mut self.pre_dirty, "rt crowd verts", BufferUsage::VERTEX);
            Some((self.pre_buf?, self.idx_buf?))
        }
    }

    fn destroy(&mut self, gpu: &mut dyn RtGpu) {
        for b in [self.pre_buf.take(), self.pt_buf.take(), self.idx_buf.take()].into_iter().flatten() {
            gpu.destroy_buffer(b);
        }
        *self = BankPool::default();
    }
}

/// F1 > Display > "Crowd in ray tracing": the detailed crowd's people in
/// the rays as their exact pose, rebuilt every frame (full), as shared
/// canned poses placed by a transform (instanced), or not at all (off;
/// the picture's crowd is unchanged, only its shadows and bounce light
/// go). `SOR_CROWD_RT` = full|instanced|off overrides.
pub const CROWD_RT_FULL: u8 = 0;
pub const CROWD_RT_INSTANCED: u8 = 1;
pub const CROWD_RT_OFF: u8 = 2;
static CROWD_RT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(CROWD_RT_INSTANCED);

pub fn set_crowd_rt(mode: u8) {
    CROWD_RT.store(mode.min(CROWD_RT_OFF), std::sync::atomic::Ordering::Relaxed);
}

pub fn crowd_rt() -> u8 {
    match sor_fast::env::var("SOR_CROWD_RT").as_deref() {
        Ok("full") | Ok("0") => CROWD_RT_FULL,
        Ok("instanced") | Ok("1") => CROWD_RT_INSTANCED,
        Ok("off") | Ok("2") => CROWD_RT_OFF,
        _ => CROWD_RT.load(std::sync::atomic::Ordering::Relaxed),
    }
}

/// The mesh generation of the arena's 3D spectators (sor-machine's
/// `native/crowd.rs`).
const SPECTATOR_GEN: u32 = 0xc20d_c20d;

fn hash64(parts: &[u64]) -> u64 {
    // FNV-1a over the words; keys only need to be distinct.
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for p in parts {
        for b in p.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h.max(1)
}

/// `SOR_RT_OMM_SHAPE=0`: micromaps kept by mesh key, the way before.
fn omm_by_shape() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RT_OMM_SHAPE").as_deref() != Ok("0"))
}

/// All of a mesh a micromap is baked from, besides the texture: the texture
/// coordinates and the indices, not the positions.
fn omm_shape(mesh: &ModelMesh, indices: &[u32]) -> u64 {
    let step = |h: u64, w: u64| (h ^ w).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
    let h = mesh.vertices.iter().fold(mesh.vertices.len() as u64, |h, v| step(h, v.uv[0] as u16 as u64 | (v.uv[1] as u16 as u64) << 16));
    indices.iter().fold(h, |h, &i| step(h, i as u64)).max(1)
}

fn mesh_word(k: MeshKey) -> u64 {
    (k.addr as u64) | ((k.generation as u64) << 32)
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn normalize(a: [f32; 3]) -> [f32; 3] {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    if l > 1e-12 {
        [a[0] / l, a[1] / l, a[2] / l]
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn xform(m: &Mat4, v: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|r| m[0][r] * v[0] + m[1][r] * v[1] + m[2][r] * v[2] + m[3][r] * v[3])
}

/// The screen matrix a draw's pixels come from: `Ws` with `XYOFFSET` taken
/// off (frame-buffer pixels, raw Z, before the divide).
/// Which way a level mesh's prepass normals point from the side the game
/// draws it from (1 or -1), 0 when it draws both sides (`pre_far_side` in
/// `pbr.wgsl`). The normals are turned by the strip's parity ([`front`]);
/// the rest is whether the camera mirrors.
fn stage_side(program: StageProgram, ws: &Mat4) -> f32 {
    if !reference::stage_back_face(program) || reference::stage_mirror(program) {
        return 0.0;
    }
    // The picture's x, y and w of a direction in the mesh's space.
    let r = |k: usize| [ws[0][k], ws[1][k], ws[2][k]];
    let (x, y, w) = (r(0), r(1), r(3));
    let c = cross(x, y);
    (c[0] * w[0] + c[1] * w[1] + c[2] * w[2]).signum()
}

/// A level triangle's normal, turned by the parity of the vertex that closes
/// it: the game's back-face test, but for the camera ([`stage_side`]).
fn front(n: [f32; 3], closing: &crate::items::StageVertex) -> [f32; 3] {
    if closing.rgbf[3] & 1 != 0 { n } else { n.map(|x| -x) }
}

/// [`stage_side`] for models, told by their own normals.
fn model_side(program: ModelProgram) -> f32 {
    if matches!(program, ModelProgram::BackFace | ModelProgram::Clipped { back_face: true }) { 2.0 } else { 0.0 }
}

/// `maps` with the side the draw is seen from.
fn sided(mut maps: [f32; 4], side: f32) -> [f32; 4] {
    maps[3] = side;
    maps
}

fn screen_matrix(ws: &Mat4, offset: [f32; 2]) -> Mat4 {
    let mut m = *ws;
    for col in &mut m {
        col[0] -= offset[0] * col[3];
        col[1] -= offset[1] * col[3];
    }
    m
}

/// `m` (to `(x w, y w, z w, w)`) with its picture moved by `d` in x and y
/// (its own pixel units).
fn jitter_matrix(m: &Mat4, d: [f32; 2]) -> Mat4 {
    let mut m = *m;
    if d != [0.0; 2] {
        for col in &mut m {
            col[0] += d[0] * col[3];
            col[1] += d[1] * col[3];
        }
    }
    m
}

/// `SOR_RT_JITTER=0`: the prepass and path tracer ignore the scene's
/// jitter (as before Dec 21 2026).
fn rt_jitter_on() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_RT_JITTER").map_or(true, |v| v.trim() != "0"))
}

/// `SOR_RR_REJITTER=0`: Ray Reconstruction's picture composited as it
/// comes (unjittered), as before Dec 21 2026.
fn rr_rejitter() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| rt_jitter_on() && std::env::var("SOR_RR_REJITTER").map_or(true, |v| v.trim() != "0"))
}

/// Whether the denoised shadows, occlusion and bounce light go on the
/// picture moved by its jitter. `SOR_RT_REJITTER=0`: not, as before Dec 22
/// 2026; `SOR_RT_REJITTER=ab:SECONDS`: off and on by the clock (on in odd
/// stretches of Unix time / SECONDS), to compare both in one run.
pub fn layers_rejitter() -> bool {
    static V: std::sync::OnceLock<Result<bool, u64>> = std::sync::OnceLock::new();
    let v = V.get_or_init(|| {
        let v = std::env::var("SOR_RT_REJITTER").unwrap_or_default();
        match v.trim().strip_prefix("ab:").and_then(|s| s.parse::<u64>().ok()).filter(|&s| s > 0) {
            Some(s) if rt_jitter_on() => Err(s),
            _ => Ok(rt_jitter_on() && v.trim() != "0"),
        }
    });
    match v {
        Ok(on) => *on,
        Err(s) => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) / s % 2 == 1,
    }
}

/// The eye of a perspective screen matrix: the point it sends to x = y =
/// w = 0. `None` for a degenerate matrix.
pub fn eye_of(ws: &Mat4) -> Option<[f32; 3]> {
    // Rows x, y, w: a · p + d = 0, solved in f64 by Cramer's rule.
    let row = |r: usize| [ws[0][r] as f64, ws[1][r] as f64, ws[2][r] as f64, ws[3][r] as f64];
    let (a, b, c) = (row(0), row(1), row(3));
    let det3 = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let m = [[a[0], a[1], a[2]], [b[0], b[1], b[2]], [c[0], c[1], c[2]]];
    let d = det3(m);
    if d.abs() < 1e-30 || !d.is_finite() {
        return None;
    }
    let rhs = [-a[3], -b[3], -c[3]];
    let mut out = [0.0f32; 3];
    for (k, o) in out.iter_mut().enumerate() {
        let mut mk = m;
        for r in 0..3 {
            mk[r][k] = rhs[r];
        }
        *o = (det3(mk) / d) as f32;
    }
    Some(out)
}

/// `SOR_RT_SHADE=old`: Full style's shade as before Dec 21 (sun share 0.75,
/// characters in shade lose all of the game's light).
fn shade_old() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_RT_SHADE").is_ok_and(|v| v == "old"))
}

/// `SOR_RT_SHINY=old`: every part with the game's specular pass traced as
/// 85% metal (before Dec 21).
fn shiny_old() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_RT_SHINY").is_ok_and(|v| v == "old"))
}

/// What a texture says about its material, from its colours: low
/// saturation, bright and even surfaces (polished stone, metal plates)
/// read smoother than busy, saturated ones (cloth, sand, foliage).
pub fn guess_roughness(rgba: &[u8]) -> f32 {
    let n = (rgba.len() / 4).max(1) as f32;
    let (mut sl, mut sl2, mut ss) = (0.0f32, 0.0f32, 0.0f32);
    for p in rgba.chunks_exact(4) {
        let (r, g, b) = (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
        let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let mx = r.max(g).max(b);
        let mn = r.min(g).min(b);
        sl += l;
        sl2 += l * l;
        ss += if mx > 1e-3 { (mx - mn) / mx } else { 0.0 };
    }
    let mean = sl / n;
    let sd = (sl2 / n - mean * mean).max(0.0).sqrt();
    let sat = ss / n;
    // 0.85 for the typical PS2 surface, down to about 0.35 for a bright,
    // grey, even texture.
    let smooth = (1.0 - sat / 0.25).clamp(0.0, 1.0) * (1.0 - sd / 0.18).clamp(0.0, 1.0) * ((mean - 0.25) / 0.35).clamp(0.0, 1.0);
    0.85 - 0.5 * smooth
}

/// A box-filtered copy at most `max` texels on a side, alpha in 0..=255
/// (PS2 textures keep 0x80 = opaque).
fn small_copy(w: u32, h: u32, rgba: &[u8], max: u32) -> (u32, u32, Vec<u8>) {
    let ps2_alpha = rgba.chunks_exact(4).all(|p| p[3] <= 0x80);
    let (ow, oh) = (w.clamp(1, max), h.clamp(1, max));
    let (w, h) = (w.max(1) as usize, h.max(1) as usize);
    // The texels, white and opaque past the end of a short one.
    let mut whole = std::borrow::Cow::Borrowed(rgba);
    if whole.len() < w * h * 4 {
        whole.to_mut().resize(w * h * 4, 255);
    }
    let double = |t: &mut [u8]| {
        if ps2_alpha {
            t.chunks_exact_mut(4).for_each(|t| t[3] = t[3].saturating_mul(2));
        }
    };
    if (ow as usize, oh as usize) == (w, h) {
        let mut out = whole[..w * h * 4].to_vec();
        double(&mut out);
        return (ow, oh, out);
    }
    let (px, _) = whole.as_chunks::<4>();
    let mut out = vec![0u8; (ow * oh * 4) as usize];
    let span = |i: usize, from: usize, to: usize| {
        let a = i * from / to;
        (a, ((i + 1) * from).div_ceil(to).min(from).max(a + 1))
    };
    for (y, out) in out.chunks_exact_mut(ow as usize * 4).enumerate() {
        let (y0, y1) = span(y, h, oh as usize);
        for (x, o) in out.chunks_exact_mut(4).enumerate() {
            let (x0, x1) = span(x, w, ow as usize);
            let mut s = [0u32; 4];
            for sy in y0..y1 {
                for p in &px[sy * w + x0..sy * w + x1] {
                    s = std::array::from_fn(|c| s[c] + p[c] as u32);
                }
            }
            let k = ((y1 - y0) * (x1 - x0)) as u32;
            for (o, s) in o.iter_mut().zip(s) {
                *o = (s / k) as u8;
            }
        }
    }
    double(&mut out);
    (ow, oh, out)
}

/// What [`GameRt::add_texture`] keeps of a texture, made on any thread
/// ([`prepare_texture`]) and handed in with [`GameRt::add_prepared_texture`].
pub struct PreparedTexture(TexInfo);

/// The tracer's copies and material guesses for a texture (the work of
/// [`GameRt::add_texture`], with no access to the tracer). None: `rgba` is
/// shorter than `w * h` texels.
pub fn prepare_texture(w: u32, h: u32, rgba: &[u8]) -> Option<PreparedTexture> {
    if rgba.len() < (w * h * 4) as usize {
        return None;
    }
    let (sw, sh, small) = small_copy(w, h, rgba, 64);
    let roughness = guess_roughness(&small);
    let (full_w, full_h, full) = small_copy(w, h, rgba, layer_side());
    let n = (small.len() / 4).max(1) as f32;
    let mean = std::array::from_fn(|c| (small.chunks_exact(4).map(|p| p[c] as f32 / 255.0).sum::<f32>() / n).powf(2.2));
    let seen: Vec<&[u8]> = small.chunks_exact(4).filter(|p| p[3] >= 0x40).collect();
    let solid = if seen.is_empty() { mean } else { std::array::from_fn(|c| (seen.iter().map(|p| p[c] as f32 / 255.0).sum::<f32>() / seen.len() as f32).powf(2.2)) };
    let (sum, there) = alpha_there(&small);
    // Or a cut-out shape whose outline is soft (leaves, grass, thin bars:
    // most of what shows of them is near an edge). Water has no outline;
    // painted shadows and stains have no solid middle.
    let firm = small.chunks_exact(4).filter(|p| p[3] >= 0x80).count() as u32;
    let texels = small.len() as u32 / 4;
    let cut_out = (texels - there) * 10 >= texels && firm * 10 >= there * 6;
    let dense = there > 0 && (sum >= there * DENSE_ALPHA || cut_out);
    let px = &rgba[..(w * h * 4) as usize];
    let min_alpha = px.chunks_exact(4).map(|c| c[3]).min().unwrap_or(0);
    let ps2_alpha = px.chunks_exact(4).all(|c| c[3] <= 0x80);
    let full_a = if ps2_alpha { 0x78 } else { 0xf0 };
    let gear = px.chunks_exact(4).filter(|c| c[3] >= full_a).count() as f32 / (w * h).max(1) as f32;
    Some(PreparedTexture(TexInfo { w: sw, h: sh, rgba: small, full_w, full_h, full, mean, solid, roughness, min_alpha, dense, ps2_alpha, gear, layer: None, seen: Default::default() }))
}

impl PreparedTexture {
    /// Makes its albedo layer here too (`only_cut`: only when it has
    /// see-through texels, as the hybrid tracer needs).
    pub fn make_layer(&mut self, only_cut: bool) {
        if !only_cut || self.0.min_alpha < 0x78 {
            self.0.layer = Some(self.0.albedo_layer());
        }
    }
}

/// A texture's pack maps resampled into the two layers the prepass reads
/// ([`prepare_maps`], any thread; [`GameRt::add_prepared_maps`] puts them
/// in a slot).
pub struct PreparedMaps {
    layers: [Vec<u8>; 2],
    bits: u32,
    roughness: f32,
    metallic: f32,
    kinds: Vec<String>,
}

/// Resamples `maps` (normal, roughness, metal, AO, subsurface) to the
/// prepass's layer size. None: nothing usable.
pub fn prepare_maps(maps: &[PackMap]) -> Option<PreparedMaps> {
    let find = |k: &str| maps.iter().find(|m| m.kind == k && m.width > 0 && m.height > 0 && m.texels.len() >= (m.width * m.height) as usize);
    let (normal, rough, metal, ao, sss) = (find("normal"), find("roughness"), find("metal"), find("ao"), find("sss"));
    let bits = normal.is_some() as u32 | (rough.is_some() as u32) << 1 | (metal.is_some() as u32) << 2 | (ao.is_some() as u32) << 3 | (sss.is_some() as u32) << 4;
    if bits == 0 {
        return None;
    }
    let side = layer_side();
    let n = (side * side) as usize;
    // Red channel at a resampled texel (nearest; maps are smooth).
    let at = |m: &PackMap, i: usize| -> u32 {
        let (x, y) = ((i as u32 % side) as u64, (i as u32 / side) as u64);
        let sx = (x * m.width as u64 / side as u64) as u32;
        let sy = (y * m.height as u64 / side as u64) as u32;
        m.texels[(sy * m.width + sx) as usize]
    };
    let mut a = vec![0u8; n * 4];
    let mut b = vec![0u8; n * 4];
    let (mut rs, mut ms) = (0u64, 0u64);
    for i in 0..n {
        let nt = normal.map_or(0x00ff_8080, |m| at(m, i));
        // Alpha: which way hair runs, 255 where there is none.
        let strand = normal.map_or(255, |_| (nt >> 24) as u8);
        a[i * 4..i * 4 + 4].copy_from_slice(&[nt as u8, (nt >> 8) as u8, (nt >> 16) as u8, strand]);
        let r = rough.map_or(204, |m| at(m, i) as u8);
        let me = metal.map_or(0, |m| at(m, i) as u8);
        let o = ao.map_or(255, |m| at(m, i) as u8);
        // Skin (subsurface scattering amount) in alpha.
        let sc = sss.map_or(0, |m| at(m, i) as u8);
        rs += r as u64;
        ms += me as u64;
        b[i * 4..i * 4 + 4].copy_from_slice(&[r, me, o, sc]);
    }
    Some(PreparedMaps {
        layers: [with_mips(a, side, true), with_mips(b, side, false)],
        bits,
        roughness: rs as f32 / (n as f32 * 255.0),
        metallic: ms as f32 / (n as f32 * 255.0),
        kinds: maps.iter().map(|m| m.kind.to_string()).collect(),
    })
}

/// The hybrid prepass and composite shaders' source.
fn game_source() -> String {
    format!("{}\n{}", include_str!("../backend/pbr.wgsl"), include_str!("../backend/rt_game.wgsl"))
}

/// The volumetric shadow shader's source.
fn volume_source() -> String {
    format!(
        "enable wgpu_ray_query;\n{}\n{}\n{}\n{}",
        include_str!("../backend/pbr.wgsl"),
        include_str!("../backend/rt_common.wgsl"),
        include_str!("../backend/rt_trace.wgsl"),
        include_str!("../backend/rt_volume.wgsl")
    )
}

impl GameRt {
    /// Whether ray tracing can run on this backend.
    pub fn supported(gpu: &dyn RtGpu) -> bool {
        gpu.ray_tracing()
    }

    /// `color_format` is the format of the frame buffers it composites into.
    pub fn new(gpu: &mut dyn RtGpu, color_format: Format) -> Self {
        let source = game_source();
        let map_sampler = gpu.create_sampler(true, true);
        let pre_pipeline = gpu.raster_pipeline(&RasterDesc {
            label: "rt prepass",
            wgsl: &source,
            vs: "vs_pre",
            fs: "fs_pre",
            vertex_stride: PRE_VERTEX_SIZE as u32,
            attributes: &[
                VertexAttr { location: 0, format: VertexFormat::Float32x3, offset: 0 },
                VertexAttr { location: 1, format: VertexFormat::Float32x3, offset: 12 },
                VertexAttr { location: 2, format: VertexFormat::Float32x2, offset: 24 },
                VertexAttr { location: 3, format: VertexFormat::Unorm8x4, offset: 32 },
            ],
            targets: &[ColorTarget { format: PREPASS_NORMAL_FORMAT, write_alpha: true }, ColorTarget { format: Format::Rgba8Unorm, write_alpha: true }],
            // The GS keeps the larger Z.
            depth: Some(DepthState { format: Format::Depth32Float, compare: Compare::Greater, write: true }),
        });
        let pre_frame_buf = buffer(gpu, "rt pre frame", PRE_FRAME_SIZE, BufferUsage::UNIFORM);
        let pre_draw_buf = buffer(gpu, "rt pre draws", PRE_DRAW_STRIDE * 256, BufferUsage::UNIFORM);
        let comp_pipeline = gpu.raster_pipeline(&RasterDesc {
            label: "rt composite",
            wgsl: &source,
            vs: "vs_full",
            fs: "fs_comp",
            vertex_stride: 0,
            attributes: &[],
            // The target's alpha is the game's (post effects read it).
            targets: &[ColorTarget { format: color_format, write_alpha: false }],
            depth: None,
        });
        let comp_buf = buffer(gpu, "rt composite", COMP_SIZE, BufferUsage::UNIFORM);
        let debug_view = match sor_fast::env::var("SOR_RT_VIEW").as_deref() {
            Ok("vis") | Ok("shadows") => 1,
            Ok("ao") => 2,
            Ok("gi") => 3,
            Ok("refl") => 4,
            Ok("normal") => 5,
            Ok("material") => 6,
            Ok("keep") => 7,
            Ok("match") => 8,
            Ok("dyn") => 9,
            Ok("bare") => 10,
            Ok("stored") => 11,
            _ => 0,
        };
        GameRt {
            vol: None,
            wet: 0,
            strand_hair: false,
            up: 1.0,
            vol_pipeline: None,
            vol_buf: None,
            scene: RtScene::new(),
            view: None,
            quality: RtQuality::Off,
            tuning: Tuning::from_env(),
            base_tuning: Tuning::from_env(),
            full: false,
            debug_view,
            materials: MaterialTable::new(),
            scene_materials: HashMap::new(),
            textures: HashMap::new(),
            models: HashMap::new(),
            skin_cache: HashMap::new(),
            gskin: Default::default(),
            gskin_on: super::skin::on(),
            skin_frame: 0,
            stage_src: HashMap::new(),
            grounds: HashMap::new(),
            originals: HashMap::new(),
            skies: Default::default(),
            relief_src: HashMap::new(),
            relief_new: Vec::new(),
            stages: HashMap::new(),
            items: Vec::new(),
            targets: None,
            color_format,
            pre_pipeline,
            pre_lit_pipeline: None,
            relight: None,
            pre_frame_buf,
            pre_draw_buf,
            map_sampler,
            maps: MapStore::new(),
            model_vbuf: buffer(gpu, "rt pre model verts", 1 << 16, BufferUsage::VERTEX),
            model_ibuf: buffer(gpu, "rt pre model indices", 1 << 16, BufferUsage::INDEX),
            comp_pipeline,
            comp_buf,
            prev_pixel_from_world: None,
            jitter: [0.0; 2],
            generation: None,
            area: None,
            visit: 0,
            reset_history: true,
            settings_changed: false,
            trash: Trash::default(),
            stats: GameRtStats::default(),
            times: sor_fast::env::var("SOR_RT_GPU_TIMES").is_ok_and(|v| v == "1"),
            path_tracing: sor_fast::env::var("SOR_RT_PT").is_ok_and(|v| v == "1"),
            covered: Default::default(),
            pt_settings: PtSettings::from_env(PtSettings::default()),
            pt: None,
            albedo: layers::Slots::new("pt albedo layers", 1, albedo_slots()),
            brought: Vec::new(),
            prev_skinned: HashMap::new(),
            skinned_spare: (HashMap::new(), HashMap::new()),
            between: None,
            placed: false,
            light_due: false,
            game_sk: [HashMap::new(), HashMap::new()],
            crowd_poses: HashMap::new(),
            crowd_people: HashMap::new(),
            crowd_bank: HashMap::new(),
            omm: HashMap::new(),
            bank_pool: BankPool::default(),
            pt_debug: match sor_fast::env::var("SOR_RT_VIEW").as_deref() {
                Ok("pt_noisy") => 1,
                Ok("pt_albedo") => 2,
                Ok("pt_normal") => 3,
                Ok("pt_motion") => 4,
                Ok("pt_match") => 5,
                _ => 0,
            },
            dynl: dynlights::DynLights::default(),
            refl_mode: EFFECT_AUTO,
            ao_mode: EFFECT_AUTO,
            can_trace: gpu.ray_tracing(),
        }
    }

    /// Frees every GPU object (before the backend goes away). Pipelines
    /// and samplers live as long as the backend.
    pub fn destroy(&mut self, gpu: &mut dyn RtGpu) {
        self.trash.empty(gpu);
        self.dyn_destroy(gpu);
        self.scene.destroy(gpu);
        self.gskin.destroy(gpu);
        self.bank_pool.destroy(gpu);
        if let Some(b) = self.vol_buf.take() {
            gpu.destroy_buffer(b);
        }
        if let Some(v) = self.view.take() {
            v.destroy(gpu);
        }
        if let Some(t) = self.targets.take() {
            for i in t.images() {
                gpu.destroy_image(i);
            }
        }
        for (_, g) in self.stages.drain() {
            gpu.destroy_buffer(g.vbuf);
            if let Some(b) = g.pt_vbuf {
                gpu.destroy_buffer(b);
            }
        }
        self.maps.gpu.destroy(gpu);
        if let Some(p) = self.pt.take() {
            p.view.destroy(gpu);
            for b in [p.pre_frame_buf, p.comp_buf, p.model_vbuf] {
                gpu.destroy_buffer(b);
            }
            for i in [p.albedo, p.bake, p.motion] {
                gpu.destroy_image(i);
            }
        }
        self.albedo.destroy(gpu);
        for b in [self.pre_frame_buf, self.pre_draw_buf, self.model_vbuf, self.model_ibuf, self.comp_buf] {
            gpu.destroy_buffer(b);
        }
    }

    fn settings(&self) -> RtSettings {
        let t = &self.tuning;
        let mut base = RtSettings::preset(self.quality);
        let pick = |mode: u8, preset: bool| match mode {
            EFFECT_AUTO => preset,
            EFFECT_OFF => false,
            _ => true,
        };
        base.reflections = pick(self.refl_mode, base.reflections);
        base.ao = pick(self.ao_mode, base.ao);
        if !self.uses_rays() {
            // Screen-space: no shadow or bounce rays, half resolution
            // (the denoiser fills in; full-resolution marching at 4K costs
            // more than it shows).
            base.shadows = false;
            base.gi = false;
            base.half_res = true;
        } else if self.quality == RtQuality::Off {
            base.half_res = true;
        }
        if self.relight.is_some() {
            // Real lights: the sun's shadow and the bounce light are the
            // picture, whatever the preset leaves out.
            return RtSettings {
                shadows: true,
                shadow_lights: 1,
                gi: true,
                bias: t.bias,
                ao_radius: t.ao_radius,
                denoise: t.denoise.unwrap_or(true),
                max_distance: base.max_distance.max(8000.0),
                half_res: t.half_res.unwrap_or(self.quality != RtQuality::Ultra),
                ..base
            };
        }
        RtSettings {
            bias: t.bias,
            ao_radius: t.ao_radius,
            denoise: t.denoise.unwrap_or(base.denoise),
            max_distance: t.max_distance.unwrap_or(base.max_distance),
            // The key-light-only preset traces at half resolution too: at 4K
            // its full-resolution trace and denoise cost more than Medium.
            half_res: t.half_res.unwrap_or(base.half_res || self.quality == RtQuality::Shadows),
            shadow_lights: t.shadow_lights.unwrap_or(base.shadow_lights),
            ..base
        }
    }

    /// The real lights of the area on screen ([`super::relight`]), while
    /// rays are traced.
    fn room_now(&self) -> Option<super::relight::AreaLight> {
        if !self.can_trace || !(self.path_tracing || self.uses_rays()) {
            return None;
        }
        super::relight::find(self.dynl.lights().area)
    }

    /// Whether level pieces and rigid props stop the sun. The faithful
    /// style leaves them out where the level keeps the game's stored light,
    /// which has their shadows in it. Under real lights that light is gone,
    /// and without them the sun shines through every wall and roof.
    fn all_cast(&self) -> (bool, bool) {
        let real = self.relight.is_some();
        (self.tuning.level_shadows || real, self.tuning.prop_shadows || real)
    }

    /// Average GPU ms per phase ([`PHASES`], 0 for a phase that did not
    /// run) since the last call, with `SOR_RT_GPU_TIMES=1` and the backend's
    /// timers on. Takes the backend's times ([`RtGpu::take_times`]), so
    /// phases other code timed on the same backend are dropped.
    pub fn gpu_times(&mut self, gpu: &mut dyn RtGpu) -> Option<[f32; NPH]> {
        if !self.times {
            return None;
        }
        let mut out = [0.0f32; NPH];
        let mut any = false;
        for (name, ms) in gpu.take_times()? {
            if let Some(k) = PHASES.iter().position(|&p| p == name) {
                out[k] = ms;
                any = true;
            }
        }
        any.then_some(out)
    }

    /// Full style: levels and props cast shadows, a lower brightness floor,
    /// stronger bounce light and character shadows. Off: the faithful
    /// defaults (with `SOR_RT_TUNE`).
    pub fn set_full(&mut self, full: bool) {
        if full == self.full {
            return;
        }
        self.full = full;
        let b = self.base_tuning;
        self.tuning = if full {
            Tuning {
                level_shadows: true,
                prop_shadows: true,
                // A small floor: a room the sun can't reach still has its
                // bounce light (never pitch black).
                floor: 0.75,
                gi: (b.gi * 2.0).min(1.0),
                character_shadows: 1.0,
                // The sun's share of the level's light, which its shadow
                // takes: 0.4 gives the arena's shade the brightness path
                // tracing finds there (shade / sunlit 0.54 against 0.53);
                // 0.75 left shade at a fifth, dark and oversaturated after
                // tone mapping (`SOR_RT_SHADE=old`; `SOR_RT_FULL_SUN=x`).
                sun_share: match sor_fast::env::var("SOR_RT_FULL_SUN").ok().and_then(|v| v.parse().ok()) {
                    Some(v) => v,
                    None if shade_old() => b.sun_share.max(0.75),
                    None => 0.4,
                },
                ..b
            }
        } else {
            b
        };
        self.reset_history = true;
    }

    pub fn quality(&self) -> RtQuality {
        self.quality
    }

    /// This frame's sub-pixel jitter (target texels, +x right, +y down),
    /// the one the raster scene was drawn with; zero when nothing jitters.
    /// The prepass draws with it (so depths match the picture's and the
    /// composite lines up), and the path tracer hands it to Ray
    /// Reconstruction. Motion stays jitter-free.
    /// The frame about to be collected is an in-between frame at `alpha`
    /// (the newest game frame's draws with joints lerped from the game
    /// frame before), or a game frame (None).
    pub fn set_between(&mut self, alpha: Option<f32>) {
        self.between = alpha;
    }

    /// An in-between frame placed by the game run ahead
    /// (`sor_render::Heading`): its joints lie on no line between the last
    /// two game frames, so its draws are skinned.
    pub fn set_placed(&mut self, placed: bool) {
        self.placed = placed;
    }

    /// In-between frames keep the bounced light the game frame before them
    /// traced. When that one went untraced, one of them has to trace it.
    pub fn set_light_due(&mut self, due: bool) {
        self.light_due = due;
    }

    /// Forgets the last two game frames' skinned draws: a game frame went
    /// untraced (a hidden one, `sor_render` unseen-light), so the next
    /// in-betweens skin their draws instead of blending stale ones.
    pub fn forget_game_skins(&mut self) {
        self.game_sk = Default::default();
    }

    /// The area this frame shows, as a count of area loads
    /// (`warm::LevelSeen::changes`): another one starts the static scene and
    /// the picture's history again. None: the first mesh's generation
    /// tells, as before (tools that never set it).
    pub fn set_area(&mut self, area: Option<u64>) {
        self.area = area;
    }

    pub fn set_jitter(&mut self, jitter: [f32; 2]) {
        self.jitter = if rt_jitter_on() && jitter.iter().all(|v| v.is_finite()) { jitter } else { [0.0; 2] };
    }

    /// Last frame's camera for the motion vectors, moved by THIS frame's
    /// jitter: the motion `pfw - prev` then holds no jitter.
    fn prev_jittered(&self, pfw_raw: Mat4) -> Mat4 {
        jitter_matrix(&self.prev_pixel_from_world.unwrap_or(pfw_raw), self.jitter)
    }

    /// Wet ground for the prepass (the host's world effects setting): 0
    /// dry, 1 damp, 2 puddles, 3 rain. Up-facing level surfaces get
    /// smoother (roughness toward 0.05) and, for the path tracer, darker
    /// albedo (x0.55), by the same puddle noise as the host's ground pass
    /// (`rt_wetness` in pbr.wgsl, twin of sor-render `wetness_at`).
    pub fn set_wetness(&mut self, level: u8) {
        self.wet = level.min(3);
    }

    /// Strand hair (F1 > Display > Strand hair) under path tracing: hair
    /// texels get single strands and their broken highlight.
    pub fn set_strand_hair(&mut self, on: bool) {
        self.strand_hair = on;
    }

    /// Sets the preset. Off drops the per-view targets and history (their
    /// GPU objects are freed at the next [`Self::render`] or
    /// [`Self::destroy`]); another preset reaches the view at the next
    /// render.
    pub fn set_quality(&mut self, q: RtQuality) {
        if q == self.quality {
            return;
        }
        self.quality = q;
        self.effects_changed();
    }

    /// Reflections and ambient occlusion on their own, over the preset
    /// (F1 "Reflections", "Ambient occlusion"): [`EFFECT_AUTO`] follows the
    /// preset, [`EFFECT_OFF`], [`EFFECT_SCREEN`] (no rays) or
    /// [`EFFECT_RAYS`]. Either one asked for runs the tracer even with the
    /// preset Off: the prepass, then rays when this backend traces and a
    /// preset or an effect set to ray-traced wants them, else the
    /// screen-space tracer (`rt_screen.wgsl`).
    pub fn set_effects(&mut self, reflections: u8, ao: u8) {
        let (r, a) = (reflections.min(EFFECT_RAYS), ao.min(EFFECT_RAYS));
        if (r, a) == (self.refl_mode, self.ao_mode) {
            return;
        }
        self.refl_mode = r;
        self.ao_mode = a;
        self.effects_changed();
    }

    /// The effects as set: (reflections, ambient occlusion).
    pub fn effects(&self) -> (u8, u8) {
        (self.refl_mode, self.ao_mode)
    }

    /// Whether this backend traces rays at all.
    pub fn can_trace(&self) -> bool {
        self.can_trace
    }

    /// Never cast rays, as on a GPU without ray tracing (`SOR_RT_DEVICE=0`):
    /// shadows, bounce light and path tracing stay off, reflections and
    /// ambient occlusion go screen-space.
    pub fn disable_rays(&mut self) {
        if self.can_trace {
            self.can_trace = false;
            self.effects_changed();
        }
    }

    /// Whether the hybrid tracer casts rays (else it steps through the
    /// depth buffer, `rt_screen.wgsl`).
    pub fn uses_rays(&self) -> bool {
        self.can_trace
            && (self.quality != RtQuality::Off || self.refl_mode == EFFECT_RAYS || self.ao_mode == EFFECT_RAYS)
    }

    fn effects_changed(&mut self) {
        if !self.enabled() {
            self.trash.views.extend(self.view.take());
            if let Some(t) = self.targets.take() {
                self.trash.images.extend(t.images());
            }
            self.items.clear();
            self.settings_changed = false;
        } else {
            self.settings_changed = true;
        }
        self.reset_history = true;
    }

    /// Ray tracing runs: a preset other than Off, path tracing (when this
    /// backend traces), or reflections / ambient occlusion asked for on
    /// their own.
    pub fn enabled(&self) -> bool {
        (self.can_trace && (self.quality != RtQuality::Off || self.path_tracing))
            || self.refl_mode >= EFFECT_SCREEN
            || self.ao_mode >= EFFECT_SCREEN
    }

    pub fn path_tracing(&self) -> bool {
        self.path_tracing
    }

    /// Path-traced lighting instead of the hybrid relighting (`SOR_RT_PT=1`
    /// at start). Works with any preset, Off included; the knobs are
    /// [`Self::pt_settings`]. The other mode's per-view objects are freed at
    /// the next render, and history restarts.
    pub fn set_path_tracing(&mut self, on: bool) {
        if on == self.path_tracing {
            return;
        }
        self.path_tracing = on;
        if on {
            self.trash.views.extend(self.view.take());
        } else if let Some(p) = self.pt.take() {
            self.trash.pt_views.push(p.view);
            self.trash.buffers.extend([p.pre_frame_buf, p.comp_buf, p.model_vbuf]);
            self.trash.images.extend([p.albedo, p.bake, p.motion]);
        }
        if let Some(t) = self.targets.take() {
            self.trash.images.extend(t.images());
        }
        if !self.enabled() {
            self.items.clear();
        }
        self.settings_changed = false;
        self.reset_history = true;
    }

    /// The detailed crowd's bank poses from a native frame (call for every
    /// frame received: each pose is sent once).
    pub fn note_crowd_poses(&mut self, c: &crate::crowd::RtCrowd) {
        for (id, joints) in &c.poses {
            self.crowd_poses.entry(*id).or_insert_with(|| joints.clone().into());
        }
    }

    /// This frame's crowd people (the newest native frame's).
    pub fn set_crowd_people(&mut self, c: &crate::crowd::RtCrowd) {
        self.crowd_people.clear();
        self.crowd_people.extend(c.people.iter().map(|p| ((p.instance, p.j), (p.pose, p.place))));
    }

    /// A model mesh the renderer received (each once).
    pub fn add_model_mesh(&mut self, key: MeshKey, mesh: &ModelMesh) {
        let crowd = key.generation == SPECTATOR_GEN || crate::street::is_street(key);
        // The crowds' meshes come again now and then, the same (for replays).
        if crowd && super::skin::share_corners_on() && self.models.get(&key).is_some_and(|g| g.mesh == *mesh) {
            return;
        }
        let tris = reference::strip_indices_continuous(mesh);
        let indices: Vec<u32> = tris.iter().flatten().copied().collect();
        // (Only the crowds, and detailed models in `prepare_model_mesh`:
        // cloth comes anew every tick, and its count of different corners
        // could change under the motion vectors.)
        let tight = (crowd && super::skin::share_corners_on()).then(|| super::skin::shared_corners(&mesh.vertices, &indices));
        self.models.insert(key, std::sync::Arc::new(ModelGeo { mesh: mesh.clone(), tris, shape: omm_shape(mesh, &indices), indices, reach: Default::default(), tight }));
        // The key's vertices may have changed: its skinned draws go.
        self.skin_cache.retain(|_, e| e.2 != key);
    }

    /// [`Self::add_model_mesh`] with the work done beforehand. False: a
    /// crowd's mesh, which is prepared another way.
    pub fn add_prepared_model(&mut self, key: MeshKey, p: PreparedModel) -> bool {
        if key.generation == SPECTATOR_GEN || crate::street::is_street(key) {
            return false;
        }
        self.models.insert(key, p.0);
        self.skin_cache.retain(|_, e| e.2 != key);
        true
    }

    /// Skins on the GPU, or on the CPU (`SOR_RT_GPU_SKIN` sets the start).
    pub fn set_gpu_skin(&mut self, on: bool) {
        self.gskin_on = on;
    }

    /// Whether the tracer's models are skinned on the GPU.
    pub fn gpu_skin(&self) -> bool {
        self.gskin_on && self.gskin.works()
    }

    /// Makes the GPU skinning fail to set up, as a driver might (tests).
    #[doc(hidden)]
    pub fn break_gpu_skin(&mut self, gpu: &mut dyn RtGpu) {
        self.gskin.ready_with(gpu, "not a shader");
    }

    /// Drops these meshes (model or level): `NativeFrame::forget`.
    pub fn forget_meshes(&mut self, keys: &[MeshKey]) {
        if !keys.is_empty() {
            self.skin_cache.retain(|_, e| !keys.contains(&e.2));
        }
        for k in keys {
            self.models.remove(k);
            self.stage_src.remove(k);
            self.relief_src.remove(k);
            if let Some(old) = self.stages.remove(k) {
                self.trash.buffers.push(old.vbuf);
                self.trash.buffers.extend(old.pt_vbuf);
            }
        }
    }

    /// A level mesh the renderer received (each once).
    pub fn add_stage_mesh(&mut self, key: MeshKey, mesh: &StageMesh) {
        self.stage_src.insert(key, mesh.clone());
        if let Some(old) = self.stages.remove(&key) {
            self.trash.buffers.push(old.vbuf);
            self.trash.buffers.extend(old.pt_vbuf);
        }
    }

    /// A level mesh with relief ([`prepare_relief`]): its acceleration
    /// structure is built in the next traced frame, so that the frame that
    /// first draws it does not wait for all of them.
    pub fn add_relief_mesh(&mut self, key: MeshKey, p: std::sync::Arc<PreparedStage>) {
        self.relief_src.insert(key, p);
        self.relief_new.push(key);
        if let Some(old) = self.stages.remove(&key) {
            self.trash.buffers.push(old.vbuf);
            self.trash.buffers.extend(old.pt_vbuf);
        }
    }

    /// A texture a native draw used, by its content id (each once).
    pub fn add_texture(&mut self, id: u64, w: u32, h: u32, rgba: &[u8]) {
        if self.textures.contains_key(&id) {
            return;
        }
        if let Some(p) = prepare_texture(w, h, rgba) {
            self.add_prepared_texture(id, p);
        }
    }

    /// [`Self::add_texture`] with the work done beforehand
    /// ([`prepare_texture`], on any thread).
    pub fn add_prepared_texture(&mut self, id: u64, mut p: PreparedTexture) {
        // A burning candle on a flat card is its own light: lit like a leaf it
        // came out black.
        if crate::candles::holder(id) == Some(true) {
            p.0.dense = p.0.mostly_solid();
        }
        if p.0.layer.is_some() {
            self.brought.push((id, self.stats.frames));
        }
        self.textures.entry(id).or_insert(p.0);
        self.saw(id);
    }

    pub fn has_texture(&self, id: u64) -> bool {
        self.saw(id)
    }

    /// Texture `id` is asked for in this visit; false: it is not here.
    fn saw(&self, id: u64) -> bool {
        let t = self.textures.get(&id);
        if let Some(t) = t {
            t.seen.store(self.visit, std::sync::atomic::Ordering::Relaxed);
        }
        t.is_some()
    }

    /// Another area (a count of changes) is on screen from now on.
    pub fn set_visit(&mut self, visit: u64) {
        self.visit = visit;
    }

    /// Takes out the copies of textures not asked for since
    /// [`Self::set_visit`] and not `kept`; one that is drawn again is added
    /// again.
    pub fn forget_textures(&mut self, kept: impl Fn(u64) -> bool) -> OldTextures {
        let visit = self.visit;
        let old: Vec<u64> = self.textures.iter().filter(|(id, t)| t.seen.load(std::sync::atomic::Ordering::Relaxed) < visit && !kept(**id)).map(|(id, _)| *id).collect();
        OldTextures(old.iter().filter_map(|id| self.textures.remove(id)).collect())
    }

    /// Bytes of the textures' copies and of the pack maps' (for the memory
    /// log).
    pub fn texture_memory(&self) -> [usize; 2] {
        let one = |t: &TexInfo| t.rgba.len() + t.full.len() + t.layer.as_ref().map_or(0, Vec::len);
        [self.textures.values().map(one).sum(), self.maps.layers.iter().flatten().map(Vec::len).sum()]
    }

    /// True when texture `id`'s pack maps have not been looked for yet
    /// (and ray tracing is on): call [`Self::add_texture_maps`] once.
    pub fn wants_maps(&self, id: u64) -> bool {
        self.enabled() && !self.maps.by_id.contains_key(&id)
    }

    /// A texture pack's material maps for texture `id` (empty: none). The
    /// prepass then takes normals, roughness, metalness and ambient
    /// occlusion per pixel from them.
    pub fn add_texture_maps(&mut self, id: u64, maps: &[PackMap]) {
        if self.maps.by_id.contains_key(&id) {
            return;
        }
        let _ = self.add_prepared_maps(id, prepare_maps(maps));
    }

    /// [`Self::add_texture_maps`] with the resampling done beforehand
    /// ([`prepare_maps`], on any thread). Err gives the maps back when
    /// every slot is in use this frame (try again in a later frame).
    pub fn add_prepared_maps(&mut self, id: u64, p: Option<PreparedMaps>) -> Result<(), PreparedMaps> {
        if self.maps.by_id.contains_key(&id) {
            return Ok(());
        }
        self.maps.frame = self.stats.frames + 1;
        let info = match p {
            None => None,
            Some(p) => {
                let kinds = p.kinds.clone();
                let info = self.maps.place(p)?;
                if sor_fast::env::var_os("SOR_RENDER_STATS").is_some() {
                    eprintln!("ray tracing: texture {id:016x} uses pack maps {}", kinds.join(", "));
                }
                Some(info)
            }
        };
        self.maps.by_id.insert(id, info);
        self.maps.own(id);
        Ok(())
    }

    /// Texture `variant` is drawn where the game draws `original` (which may
    /// be such a copy itself). It has an id of its own; the game's id is what
    /// pack maps and the lists of people, windows and the like go by.
    pub fn stands_for(&mut self, variant: u64, original: u64) {
        let game = self.game_id(original);
        self.saw(variant);
        if game != variant {
            self.originals.insert(variant, game);
        }
    }

    /// `variant` is the modern sky drawn for the painted one `original`.
    pub fn stands_for_sky(&mut self, variant: u64, original: u64) {
        self.stands_for(variant, original);
        self.skies.insert(self.game_id(original));
    }

    /// The painted skies are drawn again.
    pub fn forget_skies(&mut self) {
        self.skies.clear();
    }

    /// The game's own id of a drawn texture.
    fn game_id(&self, tex: u64) -> u64 {
        self.originals.get(&tex).copied().unwrap_or(tex)
    }

    /// Collects a drawn item (only while enabled). Cameras must already
    /// carry the renderer's view changes and `XYOFFSET`.
    pub fn add_models(&mut self, set: &ModelSet) {
        if self.enabled() {
            self.items.push(Collected::Models(set.clone()));
        }
    }

    /// A water surface drawn this frame (after the view changes the
    /// renderer gave its camera): it joins the prepass so it shows traced
    /// or screen-space reflections, but casts nothing. Type 4 surfaces
    /// (the game's own planar reflection) and the path tracer skip it.
    pub fn add_water(&mut self, set: &crate::water::WaterSet) {
        if self.enabled() && set.draw.kind != 4 && !set.draw.verts.is_empty() {
            self.items.push(Collected::Water(set.clone()));
        }
    }

    pub fn add_stage(&mut self, set: &StageSet) {
        if self.enabled() {
            self.items.push(Collected::Stage(set.clone()));
        }
    }

    /// Whether anything was collected since the last render.
    pub fn has_items(&self) -> bool {
        !self.items.is_empty()
    }

    /// Drops this frame's items without drawing (a frame that never
    /// reached its main scene).
    pub fn discard(&mut self) {
        self.items.clear();
    }

    /// The scene material for a texture on a kind of surface.
    /// The opacity micromap of a cut-out mesh (baked once per mesh and
    /// texture from the tracer's albedo layer), when the setting is on and
    /// the device has them.
    fn micromap_for(&mut self, gpu: &mut dyn RtGpu, mesh: u64, shape: u64, tex: Option<u64>, verts: &dyn Fn() -> Vec<RtVertex>, indices: &[u32]) -> Option<super::gpu::Micromap> {
        omm_count(0);
        OMM_STATS[3].store(if gpu.micromaps() { 1 } else { 2 }, std::sync::atomic::Ordering::Relaxed);
        if !super::omm::opacity_micromaps_on() || !gpu.micromaps() {
            return None;
        }
        let tex = tex?;
        let t = self.textures.get(&tex)?;
        // Cloth in motion has a new mesh key every tick: keyed by mesh, its
        // micromaps were baked, built and kept again every tick (60 or more
        // a second until the next area, Vulkan only). What a micromap holds
        // depends only on the texture and on where the triangles lie in it
        // (`shape`, made once per mesh).
        let shape = if omm_by_shape() { shape } else { mesh };
        let key = (shape, hash64(&[tex, t.w as u64, t.h as u64]), indices.len() as u64);
        if let Some(m) = self.omm.get(&key) {
            if m.is_some() {
                omm_count(1);
            }
            return *m;
        }
        static SWAP: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let swap = *SWAP.get_or_init(|| std::env::var("SOR_RT_OMM_SWAP").as_deref() == Ok("1"));
        let at = std::time::Instant::now();
        let m = super::omm::bake_texture(&AlbedoImage { width: t.w, height: t.h, rgba: &t.rgba }, &verts(), indices, swap).and_then(|b| gpu.create_micromap(&b.as_data()));
        step_since("micromaps", at);
        self.omm.insert(key, m);
        if m.is_some() {
            omm_count(1);
            omm_count(2);
        }
        m
    }

    fn material(&mut self, tex: Option<u64>, level: bool, shiny: bool) -> (PbrId, f32, f32) {
        let _t = PartTimer::start(4);
        let Some(id) = tex else { return (PbrId(0), 0.8, 0.0) };
        let key = id ^ if level { KEY_LEVEL } else { 0 } ^ if shiny { KEY_SHINY } else { 0 };
        let info = self.textures.get(&id);
        let mut m = PbrMaterial {
            roughness: info.map_or(0.8, |t| t.roughness),
            ..PbrMaterial::default()
        };
        // A texture pack's maps: their averages for the traced hits (the
        // prepass reads them per pixel).
        let maps = self.maps.by_id.get(&self.game_id(id)).copied().flatten();
        if let Some(mi) = maps {
            if mi.bits & 2 != 0 {
                m.roughness = mi.roughness;
            }
            if mi.bits & 4 != 0 {
                m.metallic = mi.metallic;
            }
        }
        if shiny {
            // Parts the game draws again with its specular light map. The
            // pass is masked by the texture's alpha, so the whole part is
            // no mirror: a pack's metal map says where the metal is; with
            // none, the masked share of the texture. (Every shiny part
            // was 85% metal, roughness 0.3: cloth and skin were tinted
            // mirrors in traced reflections. SOR_RT_SHINY=old brings that
            // back.)
            let has_metal_map = maps.is_some_and(|mi| mi.bits & 4 != 0);
            if shiny_old() {
                m.roughness = m.roughness.min(0.3);
                m.metallic = 0.85;
            } else if !has_metal_map {
                let gear = info.map_or(1.0, |t| t.gear);
                m.roughness = m.roughness.min(0.3 + 0.4 * (1.0 - gear));
                m.metallic = 0.85 * gear;
            }
        }
        if level {
            m.flags |= flags::PRELIT;
        }
        if let Some(&pid) = self.scene_materials.get(&key) {
            return (pid, m.roughness, m.metallic);
        }
        let pid = self.materials.insert(key, m);
        let albedo = info.map(|t| AlbedoImage {
            width: t.w,
            height: t.h,
            rgba: &t.rgba,
        });
        let at = std::time::Instant::now();
        self.scene.set_material(pid, &m, albedo);
        step_since("materials", at);
        self.scene_materials.insert(key, pid);
        (pid, m.roughness, m.metallic)
    }

    /// Starts preparing the shaders the first traced frame will ask for on
    /// the backend's worker thread (call when the settings are applied, as
    /// `pt::warm`): made on that frame, they were part of the freeze after
    /// a load. Cheap to call again.
    pub fn warm(&self, gpu: &mut dyn RtGpu) {
        use super::gpu::WarmEntry::{Compute, Raster};
        if !self.enabled() {
            return;
        }
        let mut jobs = Vec::new();
        if self.gskin_on {
            jobs.push((super::skin::SHADER.to_string(), vec![Compute("main")]));
        }
        if !(self.path_tracing && self.can_trace) {
            use super::view::sources;
            jobs.push(if self.uses_rays() { (sources::trace(), vec![Compute("main")]) } else { (sources::screen(), vec![Compute("main")]) });
            jobs.push((sources::temporal(), vec![Compute("main")]));
            jobs.push((sources::atrous(), vec![Compute("main")]));
            jobs.push((sources::resolve(), vec![Compute("main")]));
            jobs.push((game_source(), vec![Raster("vs_pre_lit", "fs_pre_lit")]));
            if self.uses_rays() {
                let dynamic = if dynlights::dyn_shadows_full() { vec![Compute("dyn_lights")] } else { vec![Compute("dyn_resolve"), Compute("dyn_half")] };
                jobs.push((dynlights::source(), dynamic));
            }
        }
        if self.can_trace {
            jobs.push((volume_source(), vec![Compute("volume")]));
        }
        gpu.warm_pipelines(jobs);
    }

    /// The prepass pipeline and target that keep the game's light, for an
    /// area lit by real lights.
    fn lit_prepass(&mut self, gpu: &mut dyn RtGpu, size: [u32; 2]) {
        self.pre_lit_pipeline.get_or_insert_with(|| {
            let source = game_source();
            gpu.raster_pipeline(&RasterDesc {
                label: "rt prepass with light",
                wgsl: &source,
                vs: "vs_pre_lit",
                fs: "fs_pre_lit",
                vertex_stride: PRE_VERTEX_SIZE as u32,
                attributes: &[
                    VertexAttr { location: 0, format: VertexFormat::Float32x3, offset: 0 },
                    VertexAttr { location: 1, format: VertexFormat::Float32x3, offset: 12 },
                    VertexAttr { location: 2, format: VertexFormat::Float32x2, offset: 24 },
                    VertexAttr { location: 3, format: VertexFormat::Unorm8x4, offset: 32 },
                ],
                targets: &[
                    ColorTarget { format: PREPASS_NORMAL_FORMAT, write_alpha: true },
                    ColorTarget { format: Format::Rgba8Unorm, write_alpha: true },
                    ColorTarget { format: Format::Rgba8Unorm, write_alpha: true },
                ],
                depth: Some(DepthState { format: Format::Depth32Float, compare: Compare::Greater, write: true }),
            })
        });
        if let Some(t) = self.targets.as_mut() {
            if t.light.is_none() {
                t.light = Some(texture(gpu, "rt pre game light", size, Format::Rgba8Unorm, true));
            }
        }
    }

    fn ensure_targets(&mut self, gpu: &mut dyn RtGpu, size: [u32; 2]) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        if let Some(old) = self.targets.take() {
            for i in old.images() {
                gpu.destroy_image(i);
            }
        }
        let depth = texture(gpu, "rt pre depth", size, Format::Depth32Float, true);
        let normal = texture(gpu, "rt pre normal", size, PREPASS_NORMAL_FORMAT, true);
        let info = texture(gpu, "rt pre info", size, Format::Rgba8Unorm, true);
        let color_copy = texture(gpu, "rt scene colour", size, self.color_format, false);
        let game_depth = texture(gpu, "rt game depth", size, Format::Depth32Float, false);
        self.targets = Some(Targets { size, depth, normal, info, color_copy, game_depth, light: None });
        match self.view.as_mut() {
            Some(v) => v.resize(gpu, size),
            // The path tracer has its own view (`PtState`).
            None if self.path_tracing => {}
            None => self.view = Some(RtView::new(gpu, size, self.settings())),
        }
        self.reset_history = true;
    }

    /// Splits a level mesh by texture group and uploads its prepass copy;
    /// the static meshes go to the scene.
    fn stage_geo(&mut self, gpu: &mut dyn RtGpu, key: MeshKey) -> bool {
        if self.stages.contains_key(&key) {
            return true;
        }
        if let Some(p) = self.relief_src.get(&key).cloned() {
            self.relief_geo(gpu, key, &p);
            return true;
        }
        let Some(mesh) = self.stage_src.get(&key) else { return false };
        let strip = reference::stage_strip(mesh);
        let paint = self.relight.is_some_and(|a| a.paint);
        // Drawn in the prepass only, never traced.
        let overlay = crate::seams::is_overlay(key);
        let mut pre: Vec<PreVertex> = Vec::new();
        let mut groups = Vec::with_capacity(mesh.groups.len());
        for g in 0..mesh.groups.len() as u32 {
            let first = pre.len() as u32;
            let mut verts: Vec<RtVertex> = Vec::new();
            let mut lo = [f32::MAX; 3];
            let mut hi = [f32::MIN; 3];
            let (tris, flat) = stage_tris(mesh, &strip, g);
            for vs in tris {
                let n = normalize(cross(sub(vs[1].pos, vs[0].pos), sub(vs[2].pos, vs[0].pos)));
                let turned = front(n, vs[2]);
                for v in vs {
                    let uv = [v.uv[0] as f32 / 4096.0, v.uv[1] as f32 / 4096.0];
                    // Baked light: 0x80 = 1.0 on the PS2.
                    let c = |x: u8| ((x as u32 * 2).min(255)) as u8;
                    verts.push(RtVertex::new(v.pos, n, uv, [c(v.rgbf[0]), c(v.rgbf[1]), c(v.rgbf[2]), 255]));
                    let mut light = [v.rgbf[0], v.rgbf[1], v.rgbf[2], if overlay { crate::seams::weight_alpha(v.rgbf[3]) } else { 255 }];
                    if paint {
                        // Only its brightness is light.
                        light = brightness(light);
                    }
                    pre.push(PreVertex { pos: v.pos, normal: turned, uv, color: light });
                    for k in 0..3 {
                        lo[k] = lo[k].min(v.pos[k]);
                        hi[k] = hi[k].max(v.pos[k]);
                    }
                }
            }
            let count = pre.len() as u32 - first;
            let skey = if count >= 3 { hash64(&[mesh_word(key), g as u64, 0x5747]) } else { 0 };
            if skey != 0 && !overlay {
                let indices: Vec<u32> = (0..verts.len() as u32).collect();
                if sor_fast::env::var("SOR_RT_DEBUG").as_deref() == Ok("2") {
                    eprintln!("rt debug2: level {:#x} group {g}: {}", mesh_word(key), tri_report(&|i| verts[i as usize].pos, &indices, 2000.0));
                }
                self.scene.add_static(
                    skey,
                    &RtMesh {
                        vertices: &verts,
                        indices: &indices,
                        opaque: true,
                        micromap: None,
                    },
                );
            }
            groups.push(StageGroup {
                first,
                count,
                shaded: count - 3 * flat as u32,
                key: skey,
                lo,
                hi,
            });
        }
        let vbuf = buffer(gpu, "rt pre level", pre.len().max(1) as u64 * PRE_VERTEX_SIZE, BufferUsage::VERTEX);
        if !pre.is_empty() {
            gpu.write_buffer(vbuf, 0, bytemuck::cast_slice(&pre));
        }
        self.stages.insert(key, StageGeo { groups, kept: if dump::wanted() { pre } else { Vec::new() }, vbuf, pt_vbuf: None });
        true
    }

    /// [`Self::stage_geo`] for a relief mesh.
    fn relief_geo(&mut self, gpu: &mut dyn RtGpu, key: MeshKey, p: &PreparedStage) {
        let mut groups = Vec::with_capacity(p.groups.len());
        for (g, m) in p.groups.iter().enumerate() {
            let count = m.indices.len() as u32;
            let skey = if count >= 3 { hash64(&[mesh_word(key), g as u64, 0x5747]) } else { 0 };
            if skey != 0 {
                self.scene.add_static(skey, &RtMesh { vertices: &m.verts, indices: &m.indices, opaque: true, micromap: None });
            }
            groups.push(StageGroup { first: m.first, count: m.count, shaded: m.shaded, key: skey, lo: m.lo, hi: m.hi });
        }
        let vbuf = buffer(gpu, "rt pre level", p.pre.len().max(1) as u64 * PRE_VERTEX_SIZE, BufferUsage::VERTEX);
        if self.relight.is_some_and(|a| a.paint) {
            // Only its brightness is light, as in `stage_geo`.
            let pre: Vec<PreVertex> = p.pre.iter().map(|v| PreVertex { color: brightness(v.color), ..*v }).collect();
            gpu.write_buffer(vbuf, 0, bytemuck::cast_slice(&pre));
        } else if !p.pre.is_empty() {
            gpu.write_buffer(vbuf, 0, bytemuck::cast_slice(&p.pre));
        }
        self.stages.insert(key, StageGeo { groups, kept: if dump::wanted() { p.pre.clone() } else { Vec::new() }, vbuf, pt_vbuf: None });
    }

    /// This frame's camera, lights, scene instances and prepass draws from
    /// the collected items (shared by both lighting modes; `pt` adds what
    /// the path tracer needs).
    fn collect(&mut self, gpu: &mut dyn RtGpu, target: &RtTarget, items: &[Collected], pt: bool) -> Option<Frame> {
        // The crowd pose pool may start again only here, before any of this
        // frame's draws point into it.
        self.bank_pool.begin_frame();
        let t0 = std::time::Instant::now();
        let size = gpu.image_size(target.color);
        if gpu.image_size(target.depth) != size {
            return None;
        }
        // The world: the scene camera of the characters (their joints are
        // object to world), else the first level part's.
        let first_model = items.iter().find_map(|c| match c {
            Collected::Models(s) => s.draws.iter().find(|d| !matches!(d.program, ModelProgram::Effect(_))),
            _ => None,
        });
        let first_stage = items.iter().find_map(|c| match c {
            Collected::Stage(s) => s.draws.first(),
            _ => None,
        });
        let camera = match (first_model, first_stage) {
            (Some(d), _) => d.camera,
            (None, Some(d)) => d.camera,
            _ => return None,
        };
        let screen = screen_matrix(&camera.ws, camera.offset);
        let texels = [size[0] as f32 / target.gs_size[0].max(1.0), size[1] as f32 / target.gs_size[1].max(1.0)];
        // Path tracing: only the rows on screen (same pixel mapping, the
        // composite leaves the rest alone).
        let size = if pt && target.rows > 0 { [size[0], size[1].min(target.rows)] } else { size };
        let dscale = reference::depth_scale(target.zpsm);
        // The picture is drawn half a target pixel over (`set_pixel_shift`).
        // The prepass has to see the same surface: half a pixel off, walls
        // and planks seen edge-on missed the depth match and kept the old
        // light, as bright dashes along their edges.
        let screen_px = jitter_matrix(&screen, [0.5 / texels[0].max(1e-6), 0.5 / texels[1].max(1e-6)]);
        let pfw_raw = pixel_from_world(&screen_px, texels, dscale);
        // The raster scene was drawn moved by the jitter (texels): the
        // prepass follows, so depths and edges match the picture's.
        let jit = [self.jitter[0] / texels[0].max(1e-6), self.jitter[1] / texels[1].max(1e-6)];
        let screen_j = jitter_matrix(&screen_px, jit);
        let pfw = pixel_from_world(&screen_j, texels, dscale);
        let wfp = world_from_pixel(&screen_j, texels, dscale)?;
        let screen_inv = invert(&screen)?;
        let eye = eye_of(&screen).unwrap_or([0.0; 3]);
        // Up: a point ahead of the eye and one 100 units higher along +y;
        // if the higher one is higher on screen (GS y grows down), +y is up.
        let wrow = [screen[0][3], screen[1][3], screen[2][3]];
        let wl = (wrow[0] * wrow[0] + wrow[1] * wrow[1] + wrow[2] * wrow[2]).sqrt();
        if wl > 1e-12 {
            let p: [f32; 3] = std::array::from_fn(|k| eye[k] + wrow[k] / wl * 1000.0);
            let a = xform(&screen, [p[0], p[1], p[2], 1.0]);
            let b = xform(&screen, [p[0], p[1] + 100.0, p[2], 1.0]);
            if a[3] > 1e-6 && b[3] > 1e-6 {
                let dy = b[1] / b[3] - a[1] / a[3];
                if dy.abs() > 1e-3 {
                    self.up = if dy < 0.0 { 1.0 } else { -1.0 };
                }
            }
        }

        // Lights: the characters' three directional lights and ambient.
        let mut lights: Vec<RtLight> = Vec::new();
        let mut ambient = [0.5f32; 3];
        let is_lit = |d: &&ModelDraw| d.part.part & crate::items::MODEL_UNSEEN == 0 && !matches!(d.program, ModelProgram::Effect(_) | ModelProgram::Unlit | ModelProgram::LightMap | ModelProgram::LightMapClipped);
        let lit = if old_light_pick() {
            first_model.filter(|d| is_lit(d))
        } else {
            // The game lights each character with its own three lights. The
            // first model drawn changes as characters spawn, die and turn
            // (in the Endless arena every few seconds), and an unlit first
            // model (a shiny weapon) gave no lights at all: the whole
            // level's light jumped. Keep the model chosen before while it
            // is drawn, else take the first lit one.
            let mut first = None;
            let mut kept = None;
            for c in items.iter() {
                if let Collected::Models(s) = c {
                    for d in s.draws.iter().filter(is_lit) {
                        first.get_or_insert(d);
                        if Some(d.part.instance) == self.dynl.light_model {
                            kept = Some(d);
                            break;
                        }
                    }
                }
                if kept.is_some() {
                    break;
                }
            }
            // The chosen model left the view (the camera turned): its
            // last lights stay for a while, so turning the camera doesn't
            // swap the level's light for another character's.
            let held = kept.is_none()
                && self.dynl.last_lights.is_some()
                && self.dynl.light_seen.is_some_and(|t| t.elapsed() < dynlights::light_hold());
            if held { None } else { kept.or(first) }
        };
        if !old_light_pick() {
            if let Some(d) = lit {
                self.dynl.light_model = Some(d.part.instance);
                self.dynl.light_seen = Some(std::time::Instant::now());
            }
        }
        if let Some(d) = lit {
            let (lv, lc) = (&d.lights.lv, &d.lights.lc);
            for i in 0..3 {
                let l = [lv[0][i], lv[1][i], lv[2][i]];
                let len = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
                let col = [lc[i][0] / 128.0 * len, lc[i][1] / 128.0 * len, lc[i][2] / 128.0 * len];
                if len < 1e-6 || col.iter().all(|&c| c <= 1e-3) {
                    continue;
                }
                lights.push(RtLight {
                    kind: RtLightKind::Directional {
                        to_light: [l[0] / len, l[1] / len, l[2] / len],
                        angular_radius: 0.03,
                    },
                    color: col,
                });
            }
            let k = lv[3][3].max(0.0);
            ambient = [lc[3][0] / 128.0 * k, lc[3][1] / 128.0 * k, lc[3][2] / 128.0 * k];
        }
        if !old_light_pick() {
            match (lit, &self.dynl.last_lights) {
                // No lit model this frame: last frame's light stays.
                (None, Some((l, a))) => {
                    lights = l.clone();
                    ambient = *a;
                }
                (Some(_), _) => self.dynl.last_lights = Some((lights.clone(), ambient)),
                _ => {}
            }
        }
        // The level's own sun and sky lights when the game's light list is
        // read: fixed in the world, whoever is on screen. (Characters still
        // give the ambient.)
        let world = if old_light_pick() { None } else { self.world_lights() };
        let from_world = world.is_some();
        if let Some(w) = world {
            lights = w;
        }
        // Character lights hold still while the character walks (F1
        // "Stable lighting").
        self.stable_lights(&mut lights);
        if !old_light_pick() {
            self.stable_ambient(&mut ambient);
        }
        // Brightest light first: it gets the level's shadow.
        lights.sort_by(|a, b| {
            let s = |l: &RtLight| l.color[0] + l.color[1] + l.color[2];
            s(b).total_cmp(&s(a))
        });
        // An area with real lights: only those (and its fires).
        let room = self.room_now();
        let which = |a: super::relight::AreaLight| (a.area, a.sun, a.lamps.as_ptr());
        if room.map(which) != self.relight.map(which) {
            self.settings_changed = true;
            self.reset_history = true;
        }
        self.relight = room;
        super::relight::set_active(room.is_some() || dump::wanted());
        super::relight::set_night(super::relight::new_sources() && room.is_some_and(|a| a.moonlit()));
        if let Some(a) = room {
            lights = self.room_lights(&a, eye);
            ambient = a.ambient;
        }
        if sor_fast::env::var("SOR_RT_LIGHT_LOG").is_ok_and(|v| v == "1") {
            let l: Vec<String> = lights
                .iter()
                .map(|l| match l.kind {
                    RtLightKind::Directional { to_light, .. } => format!("dir [{:.2} {:.2} {:.2}] col [{:.2} {:.2} {:.2}]", to_light[0], to_light[1], to_light[2], l.color[0], l.color[1], l.color[2]),
                    RtLightKind::Point { position, range, .. } => format!("point [{:.0} {:.0} {:.0}] range {:.0} col [{:.2} {:.2} {:.2}]", position[0], position[1], position[2], range, l.color[0], l.color[1], l.color[2]),
                    RtLightKind::Window { position, radius, .. } => format!("window [{:.0} {:.0} {:.0}] radius {radius:.0} col [{:.2} {:.2} {:.2}]", position[0], position[1], position[2], l.color[0], l.color[1], l.color[2]),
                })
                .collect();
            eprintln!("rt lights: world {from_world} model {:?} ambient [{:.2} {:.2} {:.2}] {}", lit.map(|d| d.part), ambient[0], ambient[1], ambient[2], l.join(" | "));
        }

        // An area load: the static scene starts again.
        let gen = self.area.or_else(|| items.iter().find_map(|c| match c {
            Collected::Stage(s) => s.draws.first().map(|d| u64::from(d.mesh.generation)),
            Collected::Models(s) => s.draws.first().map(|d| u64::from(d.mesh.generation)),
            Collected::Water(_) => None,
        }));
        if gen.is_some() && gen != self.generation {
            self.maps.gpu.new_area(self.stats.frames + 1);
            self.albedo.new_area(self.stats.frames + 1);
            if self.generation.is_some() {
                eprintln!("ray tracing: another area, the scene and its history start again");
                self.scene.clear();
                for (_, m) in self.omm.drain() {
                    if let Some(m) = m {
                        gpu.destroy_micromap(m);
                    }
                }
                for (_, g) in self.stages.drain() {
                    gpu.destroy_buffer(g.vbuf);
                    if let Some(b) = g.pt_vbuf {
                        gpu.destroy_buffer(b);
                    }
                }
                self.reset_history = true;
                self.reset_light_pick();
            }
            self.generation = gen;
        }
        for k in std::mem::take(&mut self.relief_new) {
            self.stage_geo(gpu, k);
        }

        if std::mem::take(&mut self.settings_changed) {
            let s = self.settings();
            if let Some(v) = self.view.as_mut() {
                v.set_settings(gpu, s);
            }
        }
        let at = std::time::Instant::now();
        self.ensure_targets(gpu, size);
        step_since("targets", at);

        // Geometry: scene instances and prepass draws.
        let identity: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let mut draws: Vec<PreDraw> = Vec::new();
        // (draw slot, stage mesh, group) and (draw slot, first index, count).
        let mut stage_calls: Vec<StageCall> = Vec::new();
        let mut model_calls: Vec<ModelCall> = Vec::new();
        let mut model_verts: Vec<PreVertex> = Vec::new();
        let mut model_idx: Vec<u32> = Vec::new();
        let mut st = GameRtStats {
            frames: self.stats.frames + 1,
            lights: lights.len() as u32,
            ..Default::default()
        };
        self.maps.frame = st.frames;
        self.maps.gpu.begin_frame(st.frames);
        self.albedo.begin_frame(st.frames);
        // Environment reads are slow on Windows (a lock and a system
        // call each): once per frame, not per draw.
        let debug = sor_fast::env::var_os("SOR_RT_DEBUG").is_some();
        let debug2 = sor_fast::env::var("SOR_RT_DEBUG").as_deref() == Ok("2");
        let fill_on = game_fill_on();
        // (The debug lines read the vertices.)
        let gpu_skin = self.gskin_on && !debug && self.gskin.ready(gpu);
        if gpu_skin {
            self.gskin.begin();
        }
        // Path tracing: prepass vertices with last frame's positions, the
        // stage point lights, and this frame's skinned positions for the
        // next frame's motion vectors (by draw key and occurrence).
        let mut pt_model_verts: Vec<PtVertex> = Vec::new();
        let mut point_lights: Vec<RtLight> = Vec::new();
        let one_copy = one_copy_on();
        let (mut skinned_seen, mut skinned_now): (HashMap<u64, u32>, HashMap<(u64, u32), std::sync::Arc<Skinned>>) = if one_copy {
            let (mut a, mut b) = std::mem::take(&mut self.skinned_spare);
            a.clear();
            b.clear();
            (a, b)
        } else {
            (HashMap::new(), HashMap::new())
        };
        // Prepass vertices of the model draws (and water), made after the
        // loop in this order; `idx_total` counts their indices meanwhile.
        let mut vjobs: Vec<VJob> = Vec::new();
        let mut idx_total: u32 = 0;
        // Skinning (and the game's vertex light for the path tracer) is
        // most of the CPU cost with hundreds of model parts (the detailed
        // crowd): done up front on several threads, used in order below.
        // With real lights the hybrid picture has the same light divided out.
        let room = self.relight;
        let (level_casts, props_cast) = self.all_cast();
        let fill = (pt && fill_on) || room.is_some();
        let mut lap = t0;
        cpu_part(0, &mut lap);
        // Crowd people traced as shared bank poses (not skinned here).
        let crowd_mode = crowd_rt();
        // The arena's 3D spectators, under the level's real lights like
        // everyone in it: in the prepass, not in the rays.
        let spectators = crowd_mode == CROWD_RT_FULL || (room.is_some() && gpu_skin && super::relight::new_sources());
        let people = std::mem::take(&mut self.crowd_people);
        let poses = std::mem::take(&mut self.crowd_poses);
        let crowd_hint = |d: &ModelDraw| -> Option<(u64, Mat4)> {
            if crowd_mode == CROWD_RT_FULL {
                return None;
            }
            let &(pose, place) = people.get(&(d.part.instance, d.part.part >> 8))?;
            poses.get(&pose).filter(|j| j.len() == d.joints.len())?;
            Some((pose, place))
        };
        // People outside the picture who are not in the rays are left out.
        let edges = (gpu_skin && super::bounds::on()).then(|| super::bounds::Edges::of(&pfw, size));
        let mut bank_calls: Vec<(u32, u32, u32, u32)> = Vec::new();
        let mut covered = sor_fast::HashSet::with_capacity(self.covered.len());
        let mut skinned = if gpu_skin {
            Vec::new()
        } else {
            let jobs: Vec<(&ModelDraw, &std::sync::Arc<ModelGeo>)> = items
                .iter()
                .filter_map(|c| match c {
                    Collected::Models(set) => Some(set.draws.iter()),
                    _ => None,
                })
                .flatten()
                .filter(|d| !(matches!(d.program, ModelProgram::LightMap | ModelProgram::LightMapClipped | ModelProgram::Effect(_)) || d.material.alpha_fail))
                // Detailed crowd spectators (mesh generation 0xc20d_c20d):
                // only with "Crowd in ray tracing" Full (crowd thread).
                .filter(|d| spectators || d.mesh.generation != SPECTATOR_GEN)
                .filter_map(|d| self.models.get(&d.mesh).filter(|g| !g.tris.is_empty()).map(|g| (d, g)))
                .collect();
            // Draws skinned last frame with the same inputs come from the
            // cache (`SOR_RT_DRAW_CACHE`); the rest are skinned below.
            let cache_on = draw_cache_on();
            // An in-between frame reads the cache but leaves it as the game
            // frame left it (`SOR_RT_BETWEEN_KEEP`): its lerped draws would
            // only push out the game frame's, which the next game frame
            // mostly draws again (each in-between made it skin every part).
            let keep = self.between.is_some() && between_keep_on();
            if !keep {
                self.skin_frame += 1;
            }
            let now_f = self.skin_frame;
            let empty: std::sync::Arc<Skinned> = std::sync::Arc::new(Default::default());
            let mut out: Vec<Option<std::sync::Arc<Skinned>>> = Vec::with_capacity(jobs.len());
            let mut slots: Vec<(usize, u64, MeshKey)> = Vec::new();
            let mut todo: Vec<(&ModelDraw, &std::sync::Arc<ModelGeo>)> = Vec::new();
            // In-betweens: skinning is linear in the joints and the replay
            // lerps the joints, so a draw's skinned vertices are the lerp of
            // the last two game frames' (`lerp_skinned`).
            let reuse = between_reuse_on();
            let between = self.between.filter(|_| reuse && !self.placed);
            let mut occ_seen: HashMap<u64, u32> = HashMap::new();
            let mut game_now: HashMap<(u64, u32), std::sync::Arc<Skinned>> = HashMap::new();
            let mut gk_of: Vec<Option<(u64, u32)>> = Vec::new();
            let mut lerps: Vec<(usize, std::sync::Arc<Skinned>, std::sync::Arc<Skinned>)> = Vec::new();
            for &(d, g) in &jobs {
                if crowd_hint(d).is_some() {
                    out.push(Some(std::sync::Arc::clone(&empty)));
                    gk_of.push(None);
                    continue;
                }
                let gk = if reuse {
                    let key = hash64(&[d.part.instance as u64, d.part.seen().part as u64, mesh_word(d.mesh), 0x4d4f]);
                    let seen = occ_seen.entry(key).or_insert(0);
                    let occ = *seen;
                    *seen += 1;
                    Some((key, occ))
                } else {
                    None
                };
                gk_of.push(gk);
                if let (Some(_), Some(gk)) = (between, gk) {
                    let n = g.mesh.vertices.len();
                    if let (Some(s0), Some(s1)) = (self.game_sk[0].get(&gk), self.game_sk[1].get(&gk)) {
                        if s0.0.len() == n && s1.0.len() == n && s0.1.len() == n && s1.1.len() == n {
                            lerps.push((out.len(), std::sync::Arc::clone(s0), std::sync::Arc::clone(s1)));
                            out.push(None);
                            continue;
                        }
                    }
                }
                let k = if cache_on { skin_key(d, fill) } else { 0 };
                if cache_on {
                    if let Some(e) = self.skin_cache.get_mut(&k) {
                        if !keep {
                            e.1 = now_f;
                        }
                        out.push(Some(std::sync::Arc::clone(&e.0)));
                        continue;
                    }
                }
                slots.push((out.len(), k, d.mesh));
                out.push(None);
                todo.push((d, g));
            }
            let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 8);
            let work = |(d, g): &(&ModelDraw, &std::sync::Arc<ModelGeo>)| skin_all(d, g, fill);
            let done: Vec<Skinned> = if threads == 1 || todo.len() < 32 {
                todo.iter().map(work).collect()
            } else if crate::pool::on() {
                // On the persistent workers (no thread starts a frame):
                // each job owns its draw and shares the mesh.
                let owned: Vec<(ModelDraw, std::sync::Arc<ModelGeo>)> = todo.iter().map(|(d, g)| ((*d).clone(), std::sync::Arc::clone(g))).collect();
                crate::pool::global().try_map(owned, threads, move |(d, g)| skin_all(&d, &g, fill)).expect("rt skinning pool")
            } else {
                let chunk = todo.len().div_ceil(threads);
                std::thread::scope(|sc| {
                    let hs: Vec<_> = todo.chunks(chunk).map(|c| sc.spawn(move || c.iter().map(work).collect::<Vec<_>>())).collect();
                    hs.into_iter().flat_map(|h| h.join().expect("rt skinning thread")).collect()
                })
            };
            for ((i, k, mesh), s) in slots.into_iter().zip(done) {
                let s = std::sync::Arc::new(s);
                if cache_on && !keep {
                    self.skin_cache.insert(k, (std::sync::Arc::clone(&s), now_f, mesh));
                }
                out[i] = Some(s);
            }
            if let Some(a) = between {
                let lerped: Vec<Skinned> = if threads == 1 || lerps.len() < 32 {
                    lerps.iter().map(|(_, s0, s1)| lerp_skinned(s0, s1, a)).collect()
                } else if crate::pool::on() {
                    let owned: Vec<(std::sync::Arc<Skinned>, std::sync::Arc<Skinned>)> = lerps.iter().map(|(_, s0, s1)| (std::sync::Arc::clone(s0), std::sync::Arc::clone(s1))).collect();
                    crate::pool::global().try_map(owned, threads, move |(s0, s1)| lerp_skinned(&s0, &s1, a)).expect("rt in-between pool")
                } else {
                    let chunk = lerps.len().div_ceil(threads);
                    std::thread::scope(|sc| {
                        let hs: Vec<_> = lerps.chunks(chunk).map(|c| sc.spawn(move || c.iter().map(|(_, s0, s1)| lerp_skinned(s0, s1, a)).collect::<Vec<_>>())).collect();
                        hs.into_iter().flat_map(|h| h.join().expect("rt in-between thread")).collect()
                    })
                };
                for ((i, _, _), s) in lerps.iter().zip(lerped) {
                    out[*i] = Some(std::sync::Arc::new(s));
                }
            } else if reuse && self.between.is_none() {
                // A game frame: its skinned draws for the in-betweens after it.
                for (gk, s) in gk_of.iter().zip(&out) {
                    if let (Some(gk), Some(s)) = (gk, s) {
                        game_now.insert(*gk, std::sync::Arc::clone(s));
                    }
                }
                let older = std::mem::replace(&mut self.game_sk[1], game_now);
                self.game_sk[0] = older;
            }
            drop(jobs);
            // Only this frame's draws are kept (an in-between keeps the
            // game frame's).
            if !keep {
                self.skin_cache.retain(|_, e| e.1 == now_f);
            }
            out
        }
        .into_iter()
        .map(|s: Option<std::sync::Arc<Skinned>>| s.expect("skinned above"));
        if gpu_skin && !self.game_sk[1].is_empty() {
            // Left from CPU skinning (the debug lines went off).
            self.game_sk = Default::default();
            self.skin_cache.clear();
        }
        cpu_part(1, &mut lap);
        let no_skin: std::sync::Arc<Skinned> = Default::default();
        let mut dumped = dump::due(self.dynl.lights().area).then(dump::Level::default);
        // SOR_RENDER_STATS: the loop's time by kind of item (models, level,
        // water), each kind's from its start to the next item's.
        let mut part_at: Option<(usize, std::time::Instant)> = None;
        for c in items {
            draw_part_flush(&mut part_at);
            if stats_on() {
                part_at = Some((match c {
                    Collected::Models(_) => 0,
                    Collected::Stage(_) => 1,
                    _ => 2,
                }, std::time::Instant::now()));
            }
            match c {
                Collected::Models(set) => {
                    // Only skinned models (characters, animals) cast shadow
                    // rays: rigid props (gates, doors, ceilings drawn as
                    // models) would black out characters indoors, as the
                    // game's character light ignores them.
                    let casts = props_cast || set.draws.iter().any(|d| d.joints.len() > 1);
                    // The path tracer shadows with everything.
                    let model_mask = if casts || pt { MASK_ALL } else { MASK_ALL & !MASK_SHADOW };
                    let thing = set.draws.iter().all(|d| d.joints.len() <= super::people::THING_JOINTS);
                    // Parts the game draws with its specular light map.
                    let shiny: Vec<MeshKey> = set
                        .draws
                        .iter()
                        .filter(|d| matches!(d.program, ModelProgram::LightMap | ModelProgram::LightMapClipped))
                        .map(|d| d.mesh)
                        .collect();
                    for d in &set.draws {
                        if matches!(d.program, ModelProgram::LightMap | ModelProgram::LightMapClipped | ModelProgram::Effect(_)) || d.material.alpha_fail {
                            continue;
                        }
                        // Out of the picture: traced only. They come in one
                        // set, so each says for itself whether it casts.
                        let unseen = d.part.part & crate::items::MODEL_UNSEEN != 0;
                        let model_mask = if !unseen || pt || props_cast || d.joints.len() > 1 { model_mask } else { MASK_ALL & !MASK_SHADOW };
                        // As the skinning jobs above: spectators only with
                        // the crowd in ray tracing Full.
                        if !spectators && d.mesh.generation == SPECTATOR_GEN {
                            continue;
                        }
                        // Alpha-blended parts with an alpha test (hair, fringes)
                        // go into the rays and the prepass as cut-outs: left
                        // out, path tracing shaded what lay under them (the
                        // scalp showed through the hair as a skin patch).
                        let blend_cut = !opaque_blend_old() && cutout_prepass_on() && matches!(d.material.blend, Blend::Alpha) && d.material.alpha_ref.is_some() && d.material.tcc && crowd_hint(d).is_none();
                        let opaque_blend = matches!(d.material.blend, Blend::Opaque) || blend_cut;
                        // Shared (the vertex jobs below keep it).
                        let Some(geo) = self.models.get(&d.mesh).map(std::sync::Arc::clone) else { continue };
                        if geo.tris.is_empty() {
                            continue;
                        }
                        let geo = &geo;
                        let sk = if gpu_skin { std::sync::Arc::clone(&no_skin) } else { skinned.next().expect("skinned above, same order") };
                        let (rv, pv): (&[RtVertex], &[PreVertex]) = (&sk.0, &sk.1);
                        if let Some((pose, place)) = crowd_hint(d) {
                            if !opaque_blend {
                                continue;
                            }
                            let bk = (mesh_word(d.mesh), pose);
                            if !self.crowd_bank.contains_key(&bk) {
                                let mut bd = d.clone();
                                bd.joints = poses[&pose].clone();
                                let (brv, bpv) = skin_model(&bd, geo);
                                let indices = geo.tris.iter().flatten().copied().collect();
                                self.crowd_bank.insert(bk, std::sync::Arc::new(BankGeo { rv: brv, pv: bpv, indices }));
                            }
                            let bank = self.crowd_bank[&bk].clone();
                            let ntris = geo.tris.len() as u64;
                            // The game's light on the first person in this
                            // pose (all face the arena under the same lights)
                            // when the pool wants its vertices this frame.
                            let lit = (d.program != ModelProgram::Unlit && self.bank_pool.wants(bk, pt, st.frames)).then(|| {
                                if pt && fill_on {
                                    let mut ld = d.clone();
                                    ld.joints = poses[&pose].iter().map(|j| crate::crowd::mul(&place, j)).collect();
                                    game_light(&ld, geo)
                                } else {
                                    Vec::new()
                                }
                            });
                            let tex = match d.material.texture {
                                Some(TexRef::Native(id)) => Some(id),
                                _ => None,
                            };
                            let is_shiny = shiny.contains(&d.mesh);
                            let (pid, rough, metal) = self.material(tex, false, is_shiny);
                            let cutout_free = match d.material.alpha_ref {
                                None => true,
                                Some(r) => !d.material.tcc || tex.and_then(|id| self.textures.get(&id)).is_some_and(|t| t.min_alpha >= r),
                            };
                            let transform: [f32; 12] = std::array::from_fn(|i| place[i % 4][i / 4]);
                            if crowd_mode == CROWD_RT_INSTANCED {
                                let opaque = self.tuning.force_opaque || cutout_free;
                                let micromap = if opaque { None } else { self.micromap_for(gpu, bk.0, geo.shape, tex, &|| bank.rv.clone(), &bank.indices) };
                                // Static: a new key when the micromap
                                // setting changes.
                                let key = hash64(&[bk.0, bk.1, 0xba4c, micromap.is_some() as u64]);
                                self.scene.add_static(
                                    key,
                                    &RtMesh {
                                        vertices: &bank.rv,
                                        indices: &bank.indices,
                                        opaque,
                                        micromap,
                                    },
                                );
                                self.scene.add_instance(RtInstance {
                                    transform,
                                    mask: model_mask,
                                    ..RtInstance::new(key, pid)
                                });
                            }
                            if d.program != ModelProgram::Unlit {
                                // Prepass: the pose's vertices kept on the GPU
                                // (relit now and then), each person a draw
                                // with its own place.
                                let frame = st.frames;
                                let at = if let Some(lit) = &lit {
                                    self.bank_pool.place(bk, &bank, pt, frame, lit)
                                } else {
                                    self.bank_pool.at(bk, pt).expect("placed")
                                };
                                bank_calls.push((draws.len() as u32, at.0, at.1, at.2));
                                if pt {
                                    covered.insert((d.part, d.mesh, 0));
                                }
                                let mut pad = [0.0; 40];
                                if pt {
                                    pad = self.pt_pad(tex, false);
                                    pad[1] = if fill_on { 0.5 } else { 0.0 };
                                }
                                self.cut_pad(&d.material, tex, &mut pad);
                                draws.push(PreDraw {
                                    model: place,
                                    params: [rough, metal, KIND_MODEL, is_shiny as u32 as f32],
                                    maps: sided(self.maps.params(tex.map(|t| self.game_id(t)), d.material.repeat), model_side(d.program)),
                                    _pad: pad,
                                });
                            }
                            st.model_draws += 1;
                            st.triangles += ntris;
                            continue;
                        }
                        if debug && st.model_draws == 0 {
                            let mut lo = [f32::MAX; 3];
                            let mut hi = [f32::MIN; 3];
                            for v in rv.iter() {
                                for k in 0..3 {
                                    lo[k] = lo[k].min(v.pos[k]);
                                    hi[k] = hi[k].max(v.pos[k]);
                                }
                            }
                            eprintln!("rt debug: first model part {:?}..{:?}, eye {:?}, lights {:?}", lo, hi, eye, lights);
                        }
                        let indices: &[u32] = &geo.indices;
                        if debug2 && st.frames % 60 == 1 {
                            eprintln!("rt debug2: model {:#x} part {}: {}", mesh_word(d.mesh), d.part.part, tri_report(&|i| rv[i as usize].pos, indices, 150.0));
                        }
                        let ntris = geo.tris.len() as u64;
                        let tex = match d.material.texture {
                            Some(TexRef::Native(id)) => Some(id),
                            _ => None,
                        };
                        let is_shiny = shiny.contains(&d.mesh);
                        let (pid, rough, metal) = self.material(tex, false, is_shiny);
                        // Alpha-tested parts cost an any-hit texture
                        // look-up per candidate; most never cut anything.
                        let cutout_free = match d.material.alpha_ref {
                            None => true,
                            Some(r) => !d.material.tcc || tex.and_then(|id| self.textures.get(&id)).is_some_and(|t| t.min_alpha >= r),
                        };
                        // Path tracing: the draw and which of its kind this
                        // is, for last frame's positions.
                        let motion = (pt && opaque_blend && (gpu_skin || d.program != ModelProgram::Unlit)).then(|| {
                            let key = hash64(&[d.part.instance as u64, d.part.seen().part as u64, mesh_word(d.mesh), 0x4d4f]);
                            let seen = skinned_seen.entry(key).or_insert(0);
                            let occ = *seen;
                            *seen += 1;
                            (key, occ)
                        });
                        // Hundreds of street people: lit like everyone, but
                        // not in the rays (as the flat ones they replace).
                        let bystander = crate::street::is_street(d.mesh) || (d.mesh.generation == SPECTATOR_GEN && crowd_mode != CROWD_RT_FULL);
                        // Not in the picture and not in the rays: no work.
                        if let Some(edges) = &edges {
                            if bystander && d.program != ModelProgram::World && geo.reach.get_or_init(|| super::bounds::Reach::of(&geo.mesh.vertices)).outside(&d.joints, edges) {
                                st.unseen += 1;
                                continue;
                            }
                        }
                        let placed = (gpu_skin && opaque_blend).then(|| {
                            let mesh: std::sync::Arc<dyn super::skin::SkinMesh> = std::sync::Arc::<ModelGeo>::clone(geo);
                            self.gskin.draw(d, &mesh, fill, motion, !bystander)
                        });
                        if opaque_blend && !bystander {
                            let key = hash64(&[d.part.instance as u64, d.part.seen().part as u64, mesh_word(d.mesh), 0x4d4f]);
                            let opaque = self.tuning.force_opaque || cutout_free;
                            let micromap = if opaque { None } else { self.micromap_for(gpu, hash64(&[mesh_word(d.mesh), d.part.seen().part as u64]), geo.shape, tex, &|| skin_model(d, geo).0, indices) };
                            let _t = PartTimer::start(5);
                            if let Some(p) = placed {
                                self.scene.set_dynamic_placed(key, d.part.instance as u64, &p, opaque, micromap);
                            } else if one_copy {
                                let sv: std::sync::Arc<dyn super::scene::SharedVertices> = std::sync::Arc::<Skinned>::clone(&sk);
                                let si: std::sync::Arc<dyn super::scene::SharedIndices> = std::sync::Arc::<ModelGeo>::clone(geo);
                                self.scene.set_dynamic_shared(key, sv, si, opaque, micromap);
                            } else {
                                self.scene.set_dynamic(
                                    key,
                                    &RtMesh {
                                        vertices: rv,
                                        indices,
                                        opaque,
                                        micromap,
                                    },
                                );
                            }
                            self.scene.add_instance(RtInstance {
                                mask: model_mask,
                                ..RtInstance::new(key, pid)
                            });
                        }
                        if opaque_blend && !unseen && d.program != ModelProgram::Unlit {
                            // The vertices are made after the loop (on the
                            // pool, `vjobs`); their indices land here.
                            let mut first = idx_total;
                            if let Some(p) = placed {
                                first = p.first_index;
                            } else {
                                idx_total += indices.len() as u32;
                            }
                            let mut pad = [0.0; 40];
                            if placed.is_some() {
                                // Written by the skinning dispatch.
                            } else if pt {
                                let (key, occ) = motion.expect("a path traced draw");
                                // Last frame's skinned positions when the
                                // same draw had the same vertex count, else
                                // the current ones (camera motion only).
                                let prev = self.prev_skinned.get(&(key, occ)).filter(|p| p.1.len() == pv.len()).map(std::sync::Arc::clone);
                                // The game's own light on each vertex (its
                                // character lights), the fill that keeps
                                // characters lit like the PS2 indoors.
                                vjobs.push(VJob::Pt { sk: std::sync::Arc::clone(&sk), geo: std::sync::Arc::clone(geo), prev, key: (key, occ) });
                            } else {
                                vjobs.push(VJob::Pre { sk: std::sync::Arc::clone(&sk), geo: std::sync::Arc::clone(geo) });
                            }
                            if pt {
                                pad = self.pt_pad(tex, false);
                                pad[1] = if fill_on { 0.5 } else { 0.0 };
                            }
                            // (Without a texture layer it has no alpha to blend by.)
                            let blend = pt && blend_cut && pad[0] >= 0.0 && soft_hair_on();
                            model_calls.push(ModelCall { draw: draws.len() as u32, skinned: placed.map(|p| p.first_vertex), first, count: indices.len() as u32, blend });
                            if pt && !blend {
                                covered.insert((d.part, d.mesh, 0));
                            }
                            self.cut_pad(&d.material, tex, &mut pad);
                            // A gate, a door: under real lights as light as
                            // the walls around it, not as people.
                            let mut kind = KIND_MODEL;
                            if let (Some(_), true, Some(t)) = (room, thing, tex.and_then(|id| self.textures.get(&id))) {
                                let lift = super::people::thing_lift(t.solid);
                                pad[10] = -lift;
                                kind = super::people::Figure { lift, body: true }.kind();
                            }
                            draws.push(PreDraw {
                                model: identity,
                                params: [rough, metal, kind, is_shiny as u32 as f32],
                                maps: sided(self.maps.params(tex.map(|t| self.game_id(t)), d.material.repeat), model_side(d.program)),
                                _pad: pad,
                            });
                        }
                        st.model_draws += 1;
                        st.triangles += ntris;
                    }
                }
                Collected::Water(set) => {
                    // Prepass only (hybrid): world-space triangles, flat
                    // normals, no acceleration structure.
                    if pt {
                        continue;
                    }
                    let d = &set.draw;
                    let model = mul(&screen_inv, &screen_matrix(&d.camera.ws, d.camera.offset));
                    let mut local = Vec::new();
                    d.surface_triangles(&mut local);
                    if local.is_empty() {
                        continue;
                    }
                    let mut wverts: Vec<PreVertex> = Vec::with_capacity(local.len());
                    let first = idx_total;
                    for t in local.chunks_exact(3) {
                        let w: [[f32; 3]; 3] = std::array::from_fn(|i| {
                            let h = xform(&model, [t[i][0], t[i][1], t[i][2], 1.0]);
                            let q = if h[3].abs() > 1e-12 { 1.0 / h[3] } else { 1.0 };
                            [h[0] * q, h[1] * q, h[2] * q]
                        });
                        let e1 = [w[1][0] - w[0][0], w[1][1] - w[0][1], w[1][2] - w[0][2]];
                        let e2 = [w[2][0] - w[0][0], w[2][1] - w[0][1], w[2][2] - w[0][2]];
                        let n = crate::pbr::normalize([e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]]);
                        for p in w {
                            wverts.push(PreVertex { pos: p, normal: n, uv: [0.0; 2], color: [128; 4] });
                        }
                    }
                    let n = wverts.len() as u32;
                    idx_total += n;
                    // In order with the model draws' vertices (`vjobs`).
                    vjobs.push(VJob::Ready { verts: wverts, idx: (0..n).collect() });
                    model_calls.push(ModelCall { draw: draws.len() as u32, skinned: None, first, count: n, blend: false });
                    draws.push(PreDraw {
                        model: identity,
                        params: [WATER_ROUGHNESS, 0.0, KIND_LEVEL, 0.5],
                        maps: [-1.0, 0.0, 0.0, 0.0],
                        _pad: [0.0; 40],
                    });
                    st.triangles += n as u64 / 3;
                }
                Collected::Stage(set) => {
                    for d in &set.draws {
                        let at = std::time::Instant::now();
                        let made = self.stage_geo(gpu, d.mesh);
                        step_since("level-meshes", at);
                        if !made {
                            continue;
                        }
                        // Object to world: the scene camera's inverse after
                        // this part's screen matrix.
                        let part_screen = screen_matrix(&d.camera.ws, d.camera.offset);
                        let model = mul(&screen_inv, &part_screen);
                        let transform = [
                            model[0][0],
                            model[1][0],
                            model[2][0],
                            model[3][0],
                            model[0][1],
                            model[1][1],
                            model[2][1],
                            model[3][1],
                            model[0][2],
                            model[1][2],
                            model[2][2],
                            model[3][2],
                        ];
                        if pt && room.is_none() && matches!(d.program, StageProgram::Lit | StageProgram::LitBackFace) {
                            stage_point_lights(&d.lights, &model, &mut point_lights);
                        }
                        // (Relief sheets stand apart, each with its own back.)
                        let side = if self.relief_src.contains_key(&d.mesh) { 0.0 } else { stage_side(d.program, &d.camera.ws) };
                        let ngroups = self.stages[&d.mesh].groups.len();
                        let eye_local = invert(&model).map(|inv| {
                            let e = xform(&inv, [eye[0], eye[1], eye[2], 1.0]);
                            [e[0] / e[3], e[1] / e[3], e[2] / e[3]]
                        });
                        for g in 0..ngroups.min(d.groups.len()) {
                            let grp = &self.stages[&d.mesh].groups[g];
                            let (skey, count, shaded) = (grp.key, grp.count, grp.shaded);
                            let m = d.groups[g];
                            if skey == 0 || count == 0 {
                                continue;
                            }
                            if crate::seams::is_overlay(d.mesh) {
                                let Some(TexRef::Native(id)) = m.texture else { continue };
                                let mut pad = if pt { self.pt_pad(Some(id), true) } else { [0.0; 40] };
                                if !self.ground_pad(id, true, &mut pad) {
                                    continue;
                                }
                                let (_, rough, metal) = self.material(Some(id), true, false);
                                stage_calls.push(StageCall { draw: draws.len() as u32, mesh: d.mesh, group: g, skip: 0, count, laid: false });
                                draws.push(PreDraw { model, params: [rough, metal, KIND_LEVEL, 0.0], maps: sided(self.maps.params(Some(self.game_id(id)), true), side), _pad: pad });
                                continue;
                            }
                            // A sky dome: big, and around the eye in all
                            // three directions (a floor or wall is not).
                            let inside = eye_local.is_some_and(|e| (0..3).all(|k| e[k] > grp.lo[k] && e[k] < grp.hi[k]));
                            let span = (0..3).map(|k| grp.hi[k] - grp.lo[k]).fold(f32::MAX, f32::min);
                            if debug && st.frames % 60 == 1 {
                                eprintln!(
                                    "rt debug: level {:#x} group {g}: {:?}..{:?} eye {:?} inside {inside}",
                                    d.mesh.addr, grp.lo, grp.hi, eye_local
                                );
                            }
                            let sky = inside && span > self.tuning.sky_span;
                            if let Some(l) = &mut dumped {
                                let t = match d.groups[g].texture {
                                    Some(TexRef::Native(id)) => self.textures.get(&id).map(|t| (id, t)),
                                    _ => None,
                                };
                                let geo = &self.stages[&d.mesh];
                                let grp = &geo.groups[g];
                                l.group(d, g, sky, t.map(|(id, t)| (id, t.w, t.h, &t.rgba[..])), &geo.kept[grp.first as usize..(grp.first + grp.count) as usize], &transform);
                            }
                            if sky {
                                continue;
                            }
                            // Out of the picture: traced only.
                            let unseen = d.part.part & crate::items::STAGE_UNSEEN != 0;
                            let tex = match m.texture {
                                Some(TexRef::Native(id)) => Some(id),
                                _ if unseen => None,
                                // Not drawn by the GS this frame.
                                _ => continue,
                            };
                            // Planks, bars and foliage the game draws twice
                            // (this pass blends their edges and writes the
                            // depth of the rest): surfaces like the others.
                            // Left out, they kept the game's light beside
                            // ray traced walls and let light through.
                            let edges = matches!(m.blend, Blend::Alpha)
                                && m.alpha_ref.is_some()
                                && m.tcc
                                && !opaque_blend_old()
                                && cutout_prepass_on()
                                && tex.and_then(|id| self.textures.get(&id)).is_some_and(|t| t.dense);
                            // Peeling plaster, moss and dirt: a flat sheet with
                            // holes laid on a wall. Path tracing takes its colour
                            // over the wall's (left out, it kept the game's
                            // light, in ragged patches); rays only see the wall.
                            let laid = pt
                                && !edges
                                && !unseen
                                && matches!(m.blend, Blend::Alpha)
                                && m.tcc
                                && !opaque_blend_old()
                                && cutout_prepass_on()
                                && span <= LAID_SHEET
                                && m.alpha_ref.is_some_and(|r| tex.and_then(|id| self.textures.get(&id)).is_some_and(|t| t.min_alpha < r));
                            if !(matches!(m.blend, Blend::Opaque) || edges || laid) || m.alpha_fail {
                                continue;
                            }
                            let (pid, rough, metal) = self.material(tex, true, false);
                            let mask = if level_casts || pt { MASK_ALL } else { MASK_ALL & !MASK_SHADOW };
                            let mut pad = if pt { self.pt_pad(tex, true) } else { [0.0; 40] };
                            if let Some(id) = tex.filter(|_| m.repeat && !unseen) {
                                self.ground_pad(id, false, &mut pad);
                            }
                            // Alpha-tested groups (foliage): see-through
                            // texels neither block rays nor fill the prepass.
                            let cutout = self.cut_pad(&m, tex, &mut pad) && !self.tuning.force_opaque;
                            if edges && cutout {
                                pad[9] = 0.5;
                                pad[11] = SOFT_EDGE;
                            }
                            // People that are part of the level, under real
                            // lights ([`people`]).
                            let game_tex = tex.map(|t| self.game_id(t));
                            if game_tex.is_some_and(|t| self.skies.contains(&t) || room.is_some_and(|a| a.backdrop.contains(&t))) {
                                continue;
                            }
                            let figure = room.and(game_tex).and_then(super::people::figure);
                            // A flat card would only shade itself and the
                            // row behind it: rays pass it by.
                            if !laid && !matches!(figure, Some(f) if !f.body) {
                                let mut transform = transform;
                                if let (Some(a), Some(t)) = (room, game_tex) {
                                    transform[7] -= super::relight::sunk(a.area, t);
                                }
                                self.scene.add_instance(RtInstance {
                                    transform,
                                    mask,
                                    cutout,
                                    ..RtInstance::new(skey, pid)
                                });
                                st.triangles += count as u64 / 3;
                            }
                            if unseen {
                                continue;
                            }
                            // Its own light (a bright window pane, or only
                            // the panes in a texture with other things):
                            // drawn, but the game's picture stays.
                            let has = |l: &[u64]| game_tex.is_some_and(|t| l.contains(&t));
                            let shaded = match room {
                                Some(a) if has(a.glow) => 0,
                                Some(a) if has(a.panes) => shaded,
                                _ => count,
                            };
                            let kind = match figure {
                                Some(f) => {
                                    pad[10] = f.lift;
                                    pad[11] = if f.body { FIGURE_SHAPE } else { 0.0 };
                                    f.kind()
                                }
                                None => KIND_LEVEL,
                            };
                            if pt && shaded == count && !laid {
                                covered.insert((d.part, d.mesh, g as u32));
                            }
                            for (skip, count, glows) in [(0, shaded, 0.0), (shaded, count - shaded, 1.0)] {
                                if count == 0 {
                                    continue;
                                }
                                stage_calls.push(StageCall { draw: draws.len() as u32, mesh: d.mesh, group: g, skip, count, laid });
                                draws.push(PreDraw {
                                    model,
                                    params: [rough, metal, kind, glows],
                                    maps: sided(self.maps.params(tex.map(|t| self.game_id(t)), m.repeat), side),
                                    _pad: pad,
                                });
                            }
                        }
                        st.stage_draws += 1;
                    }
                }
            }
        }
        draw_part_flush(&mut part_at);
        self.covered = std::sync::Arc::new(covered);
        if let Some(l) = dumped {
            l.write(self.dynl.lights(), eye);
        }
        let vertex_at = stats_on().then(std::time::Instant::now);
        // The prepass vertices: built on the pool (`SOR_RT_PAR_DRAWS`),
        // joined in draw order, so the buffers are the same either way.
        let at = std::time::Instant::now();
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 8);
        if fused_on() {
            // Every job's place in the frame's buffers first, then each
            // job writes its vertices and rebased indices straight there
            // (no per-draw buffers, no copy after).
            fill_vjobs(&vjobs, threads, &mut model_verts, &mut pt_model_verts, &mut model_idx, &mut skinned_now);
            vjobs.clear();
        }
        let built: Vec<VOut> = if vjobs.is_empty() {
            Vec::new()
        } else if par_draws_on() && crate::pool::on() && threads > 1 && vjobs.len() >= 16 {
            crate::pool::global().try_map(vjobs, threads, run_vjob).expect("rt prepass vertex pool")
        } else {
            vjobs.into_iter().map(run_vjob).collect()
        };
        for o in built {
            let base = match &o.verts {
                VVerts::Pre(v) => {
                    let b = model_verts.len() as u32;
                    model_verts.extend_from_slice(v);
                    b
                }
                VVerts::Pt(v) => {
                    let b = pt_model_verts.len() as u32;
                    pt_model_verts.extend_from_slice(v);
                    b
                }
            };
            let idx: &[u32] = match &o.idx {
                VIdx::Mesh(g) => &g.indices,
                VIdx::Own(v) => v,
            };
            model_idx.extend(idx.iter().map(|i| i + base));
            if let Some((k, p)) = o.now {
                skinned_now.insert(k, p);
            }
        }
        debug_assert_eq!(model_idx.len() as u32, idx_total);
        step_since("prepass-vertices", at);
        if pt {
            let mut old = std::mem::replace(&mut self.prev_skinned, skinned_now);
            if one_copy {
                // Emptied now, so last frame's positions are let go here
                // as before.
                old.clear();
                skinned_seen.clear();
                self.skinned_spare = (skinned_seen, old);
            }
        } else if one_copy {
            skinned_seen.clear();
            skinned_now.clear();
            self.skinned_spare = (skinned_seen, skinned_now);
        }
        self.crowd_people = people;
        self.crowd_poses = poses;
        if draws.is_empty() {
            // Nothing will be built from this frame's instances and dynamic
            // meshes: they must not wait for the next frame's buffers.
            self.scene.skip();
            return None;
        }
        if let Some(t) = vertex_at {
            draw_part_add(3, t);
        }
        cpu_part(2, &mut lap);
        Some(Frame {
            lap,
            t0,
            size,
            pfw,
            pfw_raw,
            wfp,
            eye,
            lights,
            ambient,
            draws,
            stage_calls,
            model_calls,
            gpu_skin,
            bank_calls,
            model_verts,
            model_idx,
            st,
            pt_model_verts,
            point_lights,
            every_light: std::mem::take(&mut self.dynl.every),
        })
    }

    /// Records this frame's ray tracing over the collected items and the
    /// composite into `target`. Returns false (and records nothing) when
    /// there was nothing to trace. Also frees what [`Self::set_quality`]
    /// and [`Self::add_stage_mesh`] dropped. With GPU timers on, the phases
    /// are [`PHASES`].
    ///
    /// With path tracing on ([`Self::set_path_tracing`]) this is
    /// [`Self::render_pt`] then [`Self::composite_pt`] with the fallback
    /// denoiser.
    pub fn render(&mut self, gpu: &mut dyn RtGpu, target: &RtTarget) -> bool {
        if self.path_tracing && self.can_trace {
            return self.render_pt(gpu, target) && self.composite_pt(gpu, target, None);
        }
        self.trash.empty(gpu);
        let items = std::mem::take(&mut self.items);
        if !self.enabled() || items.is_empty() {
            return false;
        }
        let Some(Frame { mut lap, t0, size, pfw, pfw_raw, wfp, eye, lights, ambient, draws, stage_calls, model_calls, gpu_skin, bank_calls, model_verts, model_idx, mut st, .. }) = self.collect(gpu, target, &items, false) else {
            return false;
        };
        let rays = self.uses_rays();
        // Sun shafts trace the scene: only when it is built.
        self.vol = if rays { VolFrame::new(wfp, eye, &lights, size, self.relight) } else { None };

        // Uploads.
        gpu.write_buffer(
            self.pre_frame_buf,
            0,
            bytemuck::bytes_of(&PreFrame {
                pixel_from_world: pfw,
                size: [size[0] as f32, size[1] as f32, self.wet as f32, self.up],
                eye: [eye[0], eye[1], eye[2], 1.0],
                key_light: match lights.first().map(|l| l.kind) {
                    Some(RtLightKind::Directional { to_light, .. }) => [to_light[0], to_light[1], to_light[2], 1.0],
                    _ => [0.0; 4],
                },
            }),
        );
        let need = draws.len() as u64 * PRE_DRAW_STRIDE;
        if need > gpu.buffer_size(self.pre_draw_buf) {
            gpu.destroy_buffer(self.pre_draw_buf);
            self.pre_draw_buf = buffer(gpu, "rt pre draws", need.next_power_of_two(), BufferUsage::UNIFORM);
        }
        gpu.write_buffer(self.pre_draw_buf, 0, bytemuck::cast_slice(&draws));
        if !model_verts.is_empty() {
            let vb = model_verts.len() as u64 * PRE_VERTEX_SIZE;
            if vb > gpu.buffer_size(self.model_vbuf) {
                gpu.destroy_buffer(self.model_vbuf);
                self.model_vbuf = buffer(gpu, "rt pre model verts", vb.next_power_of_two(), BufferUsage::VERTEX);
            }
            let ib = (model_idx.len() * 4) as u64;
            if ib > gpu.buffer_size(self.model_ibuf) {
                gpu.destroy_buffer(self.model_ibuf);
                self.model_ibuf = buffer(gpu, "rt pre model indices", ib.next_power_of_two(), BufferUsage::INDEX);
            }
            gpu.write_buffer(self.model_vbuf, 0, bytemuck::cast_slice(&model_verts));
            gpu.write_buffer(self.model_ibuf, 0, bytemuck::cast_slice(&model_idx));
        }
        let at = std::time::Instant::now();
        let map_image = self.maps.sync(gpu);
        step_since("pack-maps", at);
        let at = std::time::Instant::now();
        // Cut-out draws' alpha (`cut_pad`).
        let albedo_image = self.sync_albedo(gpu);
        step_since("albedo", at);
        let bank_bufs = if bank_calls.is_empty() { None } else { self.bank_pool.sync(gpu, false) };

        // 1. Acceleration structures (the screen-space tracer needs none).
        gpu.timer("build");
        if gpu_skin {
            self.gskin.run(gpu, false);
            self.scene.set_dynamic_buffers(self.gskin.traced(), self.gskin.indices());
        }
        if rays {
            cpu_part(4, &mut lap);
            self.scene.build(gpu);
            cpu_part(3, &mut lap);
        } else {
            self.scene.skip();
        }
        let sst = self.scene.stats();
        st.instances = sst.instances;
        st.joined = sst.joined;
        st.whole = sst.whole;
        st.blas_builds = sst.blas_builds;
        st.blas_updates = sst.blas_updates;
        st.materials = self.materials.len() as u32;

        if self.relight.is_some() {
            self.lit_prepass(gpu, size);
        }
        let tg = self.targets.as_ref().expect("made above");
        // 2. Prepass.
        gpu.timer("prepass");
        let at = std::time::Instant::now();
        {
            let frame = Bind::new(0, 0, uniform(self.pre_frame_buf, PRE_FRAME_SIZE));
            let maps = Bind::new(2, 0, Res::Texture(map_image));
            let sampler = Bind::new(2, 1, Res::Sampler(self.map_sampler));
            let albedo = Bind::new(2, 2, Res::Texture(albedo_image));
            let per_draw = |slot: u32| Bind::new(1, 0, Res::Uniform { buffer: self.pre_draw_buf, offset: slot as u64 * PRE_DRAW_STRIDE, size: PRE_DRAW_STRIDE });
            let binds: Vec<[Bind; 5]> = stage_calls
                .iter()
                .map(|c| c.draw)
                .chain(model_calls.iter().map(|c| c.draw))
                .chain(bank_calls.iter().map(|c| c.0))
                .map(|slot| [frame, per_draw(slot), maps, sampler, albedo])
                .collect();
            let mut calls: Vec<Draw> = Vec::with_capacity(binds.len());
            for (k, &StageCall { mesh: key, group: g, skip, count, .. }) in stage_calls.iter().enumerate() {
                let geo = &self.stages[&key];
                let grp = &geo.groups[g];
                calls.push(Draw { binds: &binds[k], vertices: Some((geo.vbuf, (grp.first + skip) as u64 * PRE_VERTEX_SIZE)), indices: None, count });
            }
            for (k, &ModelCall { skinned, first, count, .. }) in model_calls.iter().enumerate() {
                let (vertices, ibuf) = match skinned {
                    Some(v) => ((self.gskin.prepass(), v as u64 * PRE_VERTEX_SIZE), self.gskin.indices()),
                    None => ((self.model_vbuf, 0), self.model_ibuf),
                };
                calls.push(Draw {
                    binds: &binds[stage_calls.len() + k],
                    vertices: Some(vertices),
                    indices: Some((ibuf, first as u64 * 4)),
                    count,
                });
            }
            if let Some((vb, ib)) = bank_bufs {
                for (k, &(_, fv, fi, count)) in bank_calls.iter().enumerate() {
                    calls.push(Draw {
                        binds: &binds[stage_calls.len() + model_calls.len() + k],
                        vertices: Some((vb, fv as u64 * PRE_VERTEX_SIZE)),
                        indices: Some((ib, fi as u64 * 4)),
                        count,
                    });
                }
            }
            let mut outs = vec![Attachment { image: tg.normal, clear: Some([0.0, 0.0, 1.0, 0.0]) }, Attachment { image: tg.info, clear: Some([0.0; 4]) }];
            let mut pipeline = self.pre_pipeline;
            if let (Some(_), Some(p), Some(light)) = (self.relight, self.pre_lit_pipeline, tg.light) {
                pipeline = p;
                outs.push(Attachment { image: light, clear: Some([0.5, 0.5, 0.5, 1.0]) });
            }
            gpu.render(
                pipeline,
                &outs,
                Some(DepthAttachment { image: tg.depth, clear: Some(0.0) }),
                &calls,
            );
        }

        step_since("prepass", at);
        let at = std::time::Instant::now();
        // 3. Trace and denoise ("trace", "temporal", "atrous", "resolve").
        let reset = std::mem::take(&mut self.reset_history);
        let prev = self.prev_jittered(pfw_raw);
        if !rays {
            // The screen-space tracer reads the picture as drawn so far.
            gpu.copy_image(target.color, tg.color_copy);
        }
        let view = self.view.as_mut().expect("made with the targets");
        let input = RtFrameInput {
                depth: tg.depth,
                normal_rough: tg.normal,
                motion: None,
                world_from_pixel: wfp,
                prev_pixel_from_world: prev,
                camera_position: eye,
                depth_clear: 0.0,
                motion_scale: 1.0,
                lights: &lights,
                ambient,
                room: self.relight,
                reset_history: reset,
        };
        if rays {
            view.render(gpu, &self.scene, &input);
        } else {
            view.render_screen(gpu, &input, &ScreenTrace { color: tg.color_copy, pixel_from_world: pfw });
        }
        self.prev_pixel_from_world = Some(pfw_raw);

        // 3b. Dynamic lights (fires, moon): their own shadow rays (none
        // without rays: mode 0 hands the composite nothing).
        let (dyn_image, dyn_buf) = if rays {
            self.dyn_trace(gpu, wfp, eye, size, &lights)
        } else {
            let mode = std::mem::take(&mut self.dynl.mode);
            let r = self.dyn_trace(gpu, wfp, eye, size, &lights);
            self.dynl.mode = mode;
            r
        };
        let tg = self.targets.as_ref().expect("made above");
        let view = self.view.as_mut().expect("made with the targets");

        step_since("trace", at);
        // 4. Composite onto the game's picture.
        gpu.timer("copy");
        gpu.copy_image(target.color, tg.color_copy);
        gpu.copy_image(target.depth, tg.game_depth);
        gpu.timer("composite");
        let s = view.settings();
        let mut flags = 0u32;
        for (on, bit) in [(s.shadows, 1u32), (s.ao, 2), (s.gi, 4), (s.reflections, 8)] {
            if on {
                flags |= bit;
            }
        }
        // Skin as skin (F1 Skin scattering on, `SOR_RT_SKIN=0` off): where
        // a material pack marks skin (`_sss`), the composite's highlights
        // and reflections treat it as a rough dielectric, never as metal.
        if crate::rt::pt::skin_sss() > 0 && !sor_fast::env::var("SOR_RT_SKIN").is_ok_and(|v| v == "0") {
            flags |= 16;
        }
        if raster_materials() {
            flags |= 32;
        }
        // Skin scattering (F1 Skin scattering On / Strong; `SOR_RT_SSS=0`
        // off): soft warm shadow edges on skin a material pack marks.
        if flags & 16 != 0 && !sor_fast::env::var("SOR_RT_SSS").is_ok_and(|v| v == "0") {
            flags |= 128;
            if crate::rt::pt::skin_sss() >= 2 {
                flags |= 256;
            }
        }
        // `SOR_RT_GI_TINT=old`: bounce light as a ratio per colour channel
        // (washed rooms purple; now luminance plus a mild tint).
        if sor_fast::env::var("SOR_RT_GI_TINT").is_ok_and(|v| v == "old") {
            flags |= 64;
        }
        // Full style: characters in shade keep the sky's share (flag 512).
        if self.full && !shade_old() {
            flags |= 512;
        }
        let mut light_dir = [[0.0f32; 4]; 3];
        let mut light_col = [[0.0f32; 4]; 3];
        for (i, l) in lights.iter().take(3).enumerate() {
            if let RtLightKind::Directional { to_light, .. } = l.kind {
                light_dir[i] = [to_light[0], to_light[1], to_light[2], 0.0];
            }
            light_col[i] = [l.color[0], l.color[1], l.color[2], 0.0];
        }
        let tu = self.tuning;
        let comp = Comp {
            world_from_pixel: wfp,
            eye: [eye[0], eye[1], eye[2], self.debug_view as f32],
            // Z24 steps are 6e-8 of the range; the prepass does not truncate
            // positions to 12.4 as the GS does, so allow a little.
            misc: [2e-3, 4e-6, lights.len().min(3) as f32, flags as f32],
            ambient: [ambient[0], ambient[1], ambient[2], tu.gi_tint],
            light_dir,
            light_col,
            tune0: [tu.sun_share, tu.ao, tu.gi, tu.highlights],
            tune1: [tu.reflections, tu.metal_darken, tu.character_shadows, tu.floor],
            room_lo: self.relight.map_or([0.0; 4], |r| [r.lo[0], r.lo[1], r.lo[2], r.characters]),
            room_hi: self.relight.map_or([0.0; 4], |r| [r.hi[0], r.hi[1], r.hi[2], r.gain()]),
            shift: if layers_rejitter() { [-self.jitter[0], -self.jitter[1], 0.0, 0.0] } else { [0.0; 4] },
        };
        gpu.write_buffer(self.comp_buf, 0, bytemuck::bytes_of(&comp));
        let out = view.outputs();
        let t = |binding: u32, image: Image| Bind::new(0, binding, Res::Texture(image));
        let binds = [
            Bind::new(0, 0, uniform(self.comp_buf, COMP_SIZE)),
            t(1, tg.color_copy),
            t(2, tg.game_depth),
            t(3, tg.depth),
            t(4, tg.normal),
            t(5, tg.info),
            t(6, out.visibility),
            t(7, out.irradiance),
            t(8, out.reflection),
            t(9, dyn_image),
            Bind::new(0, 10, uniform(dyn_buf, dynlights::DYN_COMP_SIZE)),
            t(11, tg.light.unwrap_or(tg.info)),
        ];
        gpu.render(
            self.comp_pipeline,
            &[Attachment { image: target.color, clear: None }],
            None,
            &[Draw { binds: &binds, vertices: None, indices: None, count: 3 }],
        );
        gpu.end_timer();
        cpu_part(4, &mut lap);
        cpu_parts_frame();
        steps_frame(t0);
        st.cpu_ms = t0.elapsed().as_secs_f32() * 1000.0;
        self.stats = st;
        true
    }
}

// ------------------------------------------------------------ path tracing

impl GameRt {
    /// `PreDraw._pad` for the path tracer: albedo layer and level flag,
    /// then the linear fallback colour (the hybrid prepass never reads
    /// them).
    fn pt_pad(&mut self, tex: Option<u64>, level: bool) -> [f32; 40] {
        let mut pad = [0.0f32; 40];
        pad[0] = self.albedo_slot(tex);
        pad[1] = if level { 1.0 } else { 0.0 };
        let mean = tex.and_then(|id| self.textures.get(&id)).map_or([0.5f32.powf(2.2); 3], |t| t.mean);
        pad[4..8].copy_from_slice(&[mean[0], mean[1], mean[2], 1.0]);
        pad
    }

    /// A draw's alpha test as the prepass applies it (pad[8..10]): its
    /// albedo layer and the cut-off in that layer's alpha, so see-through
    /// texels of foliage, tassels and grates leave the prepass empty (the
    /// composite then leaves the picture behind them alone). None when the
    /// draw has no alpha test or every texel passes it.
    fn cut_pad(&mut self, m: &crate::items::Material, tex: Option<u64>, pad: &mut [f32; 40]) -> bool {
        if !cutout_prepass_on() {
            return false;
        }
        let Some(r) = m.alpha_ref else { return false };
        let Some(t) = tex.and_then(|id| self.textures.get(&id)) else { return false };
        if !m.tcc || t.min_alpha >= r {
            return false;
        }
        let cut = if t.ps2_alpha { (2.0 * r as f32 - 1.0).max(0.5) / 255.0 } else { (r as f32 - 0.5).max(0.5) / 255.0 };
        let slot = self.albedo_slot(tex);
        if slot < 0.0 {
            return false;
        }
        pad[8] = slot;
        pad[9] = cut;
        true
    }

    /// A natural ground texture (`pad[12..16]`, `seam` in the prepass
    /// shaders). False: it is none, or has no layer to look its height up.
    fn ground_pad(&mut self, id: u64, overlay: bool, pad: &mut [f32; 40]) -> bool {
        let Some(&row) = self.grounds.get(&id) else { return false };
        let g = &crate::seams::GROUNDS[row as usize];
        let slot = self.albedo_slot(Some(id));
        if slot < 0.0 {
            return false;
        }
        pad[12..16].copy_from_slice(&[g.seam(overlay), g.mean, g.spread, slot]);
        true
    }

    /// The albedo layer of texture `tex` (-1: none, the draw uses its mean
    /// colour), marking it used this frame.
    fn albedo_slot(&mut self, tex: Option<u64>) -> f32 {
        let Some(id) = tex.filter(|id| self.textures.contains_key(id)) else { return -1.0 };
        self.albedo.slot(id).map_or(-1.0, |s| s as f32)
    }

    /// Brings the albedo array up to date and returns it.
    fn sync_albedo(&mut self, gpu: &mut dyn RtGpu) -> Image {
        let side = layer_side();
        let (image, mut todo) = self.albedo.sync(gpu, side, LAYER_MIPS);
        // Those a worker made are only sent.
        todo.retain(|&(slot, id)| {
            let Some(chain) = self.textures.get_mut(&id).and_then(|t| t.layer.take()) else { return true };
            write_chain(gpu, image, slot, side, &chain);
            false
        });
        let now = self.stats.frames;
        self.brought.retain(|&(id, at)| {
            let keep = now < at + 120;
            if let (false, Some(t)) = (keep, self.textures.get_mut(&id)) {
                t.layer = None;
            }
            keep
        });
        let todo: Vec<(u32, &TexInfo)> = todo.into_iter().filter_map(|(slot, id)| Some((slot, self.textures.get(&id)?))).collect();
        // After a load there are many at once: made side by side, a few at a
        // time (each is over a megabyte).
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8);
        let make = &|t: &TexInfo| t.albedo_layer();
        for some in todo.chunks(threads) {
            let made: Vec<Vec<u8>> = if let [(_, t)] = some {
                vec![make(t)]
            } else {
                std::thread::scope(|sc| {
                    let hs: Vec<_> = some.iter().map(|(_, t)| sc.spawn(move || make(t))).collect();
                    hs.into_iter().map(|h| h.join().expect("a texture layer")).collect()
                })
            };
            for (&(slot, _), chain) in some.iter().zip(&made) {
                write_chain(gpu, image, slot, side, chain);
            }
        }
        image
    }

    /// The path tracer's prepass vertices of a level mesh (same order as
    /// `stage_geo`'s).
    fn pt_stage_vbuf(&mut self, gpu: &mut dyn RtGpu, key: MeshKey) -> Option<Buffer> {
        if let Some(b) = self.stages.get(&key)?.pt_vbuf {
            return Some(b);
        }
        let mut out: Vec<PtVertex> = Vec::new();
        let overlay = crate::seams::is_overlay(key);
        let empty = StageMesh::default();
        let mesh = if let Some(p) = self.relief_src.get(&key) {
            let c = |x: u8| ((x as u32 * 2).min(255)) as u8;
            out.extend(p.pre.iter().map(|v| PtVertex { pos: v.pos, normal: v.normal, uv: v.uv, prev: v.pos, color: [c(v.color[0]), c(v.color[1]), c(v.color[2]), 255] }));
            &empty
        } else {
            self.stage_src.get(&key)?
        };
        let strip = reference::stage_strip(mesh);
        for g in 0..mesh.groups.len() as u32 {
            for vs in stage_tris(mesh, &strip, g).0 {
                let n = front(normalize(cross(sub(vs[1].pos, vs[0].pos), sub(vs[2].pos, vs[0].pos))), vs[2]);
                for v in vs {
                    let c = |x: u8| ((x as u32 * 2).min(255)) as u8;
                    out.push(PtVertex {
                        pos: v.pos,
                        normal: n,
                        uv: [v.uv[0] as f32 / 4096.0, v.uv[1] as f32 / 4096.0],
                        prev: v.pos,
                        color: [c(v.rgbf[0]), c(v.rgbf[1]), c(v.rgbf[2]), if overlay { crate::seams::weight_alpha(v.rgbf[3]) } else { 255 }],
                    });
                }
            }
        }
        let vbuf = buffer(gpu, "pt pre level", out.len().max(1) as u64 * PT_VERTEX_SIZE, BufferUsage::VERTEX);
        if !out.is_empty() {
            gpu.write_buffer(vbuf, 0, bytemuck::cast_slice(&out));
        }
        self.stages.get_mut(&key)?.pt_vbuf = Some(vbuf);
        Some(vbuf)
    }

    /// The path tracer's pipelines, buffers, prepass targets and view for
    /// render size `size`.
    fn ensure_pt(&mut self, gpu: &mut dyn RtGpu, size: [u32; 2]) {
        let settings = self.pt_settings;
        let make_images = |gpu: &mut dyn RtGpu| {
            (
                // Linear colour: float, as 8 bits linear band dark colours.
                texture(gpu, "pt pre albedo", size, Format::Rgba16Float, true),
                texture(gpu, "pt pre baked light", size, Format::Rgba8Unorm, true),
                texture(gpu, "pt pre motion", size, Format::Rg16Float, true),
            )
        };
        match self.pt.as_mut() {
            Some(p) => {
                if p.size != size {
                    for i in [p.albedo, p.bake, p.motion] {
                        gpu.destroy_image(i);
                    }
                    (p.albedo, p.bake, p.motion) = make_images(gpu);
                    p.size = size;
                    p.view.resize(gpu, size);
                }
                p.view.set_settings(settings);
            }
            None => {
                let source = ptm::sources::game();
                let pre = RasterDesc {
                    label: "pt prepass",
                    wgsl: &source,
                    vs: "vs_pt",
                    fs: "fs_pt",
                    vertex_stride: PT_VERTEX_SIZE as u32,
                    attributes: &[
                        VertexAttr { location: 0, format: VertexFormat::Float32x3, offset: 0 },
                        VertexAttr { location: 1, format: VertexFormat::Float32x3, offset: 12 },
                        VertexAttr { location: 2, format: VertexFormat::Float32x2, offset: 24 },
                        VertexAttr { location: 3, format: VertexFormat::Float32x3, offset: 32 },
                        VertexAttr { location: 4, format: VertexFormat::Unorm8x4, offset: 44 },
                    ],
                    targets: &[
                        ColorTarget { format: PREPASS_NORMAL_FORMAT, write_alpha: true },
                        ColorTarget { format: Format::Rgba8Unorm, write_alpha: true },
                        ColorTarget { format: Format::Rgba16Float, write_alpha: true },
                        ColorTarget { format: Format::Rgba8Unorm, write_alpha: true },
                        ColorTarget { format: Format::Rg16Float, write_alpha: true },
                    ],
                    // The GS keeps the larger Z.
                    depth: Some(DepthState { format: Format::Depth32Float, compare: Compare::Greater, write: true }),
                };
                let pre_pipeline = gpu.raster_pipeline(&pre);
                // Blended parts lie on each other: of two at one depth the
                // later is on top, as the game draws them.
                let at = |write| Some(DepthState { format: Format::Depth32Float, compare: Compare::GreaterEqual, write });
                let (all, keep) = (TargetWrite::All, TargetWrite::Keep);
                let blend_pipeline =
                    gpu.raster_pipeline_writes(&RasterDesc { label: "pt prepass blend", fs: "fs_pt_blend", depth: at(false), ..pre }, &[keep, keep, TargetWrite::Blend, keep, keep]);
                let solid_pipeline =
                    gpu.raster_pipeline_writes(&RasterDesc { label: "pt prepass solid", fs: "fs_pt_solid", depth: at(true), ..pre }, &[all, all, TargetWrite::Blend, all, all]);
                // The level: its depth first, then its surfaces where that is
                // theirs (`fs_pt_depth`).
                let exact = |compare, write| Some(DepthState { format: Format::Depth32Float, compare, write });
                let level_depth = gpu.raster_pipeline_writes(&RasterDesc { label: "pt prepass level depth", fs: "fs_pt_depth", depth: exact(Compare::Greater, true), ..pre }, &[keep; 5]);
                let level_pipeline = gpu.raster_pipeline(&RasterDesc { label: "pt prepass level", depth: exact(Compare::Equal, false), ..pre });
                let comp_pipeline = gpu.raster_pipeline(&RasterDesc {
                    label: "pt composite",
                    wgsl: &source,
                    vs: "vs_pt_full",
                    fs: "fs_pt_comp",
                    vertex_stride: 0,
                    attributes: &[],
                    targets: &[ColorTarget { format: self.color_format, write_alpha: false }],
                    depth: None,
                });
                let (albedo, bake, motion) = make_images(gpu);
                self.pt = Some(PtState {
                    view: PtView::new(gpu, size, settings),
                    pre_pipeline,
                    blend_pipeline,
                    solid_pipeline,
                    level_depth,
                    level_pipeline,
                    backward: (buffer(gpu, "pt backward indices", 4, BufferUsage::INDEX), 0),
                    comp_pipeline,
                    pre_frame_buf: buffer(gpu, "pt pre frame", PT_PRE_FRAME_SIZE, BufferUsage::UNIFORM),
                    comp_buf: buffer(gpu, "pt composite", PT_COMP_SIZE, BufferUsage::UNIFORM),
                    model_vbuf: buffer(gpu, "pt pre model verts", 1 << 16, BufferUsage::VERTEX),
                    albedo,
                    bake,
                    motion,
                    size,
                    pending: false,
                    pixel_from_world: [[0.0; 4]; 4],
                    jitter: [0.0; 2],
                    reset: true,
                });
            }
        }
    }

    /// Path tracing, step one: records the scene build, the prepass and the
    /// path tracer up to its noisy outputs ([`Self::pt_outputs`]), for the
    /// host to denoise (DLSS Ray Reconstruction) before
    /// [`Self::composite_pt`]. Returns false (and records nothing) when
    /// there was nothing to trace or path tracing is off. Timer phases:
    /// "build", "prepass", "pt_di", "pt_gi", "pt_spec".
    pub fn render_pt(&mut self, gpu: &mut dyn RtGpu, target: &RtTarget) -> bool {
        self.trash.empty(gpu);
        if let Some(p) = self.pt.as_mut() {
            p.pending = false;
        }
        let items = std::mem::take(&mut self.items);
        if !self.path_tracing || items.is_empty() {
            return false;
        }
        // Its pipelines are made once, and only when the worker has their
        // shaders: until then this frame is not path traced (`pt::async_on`).
        if self.pt.is_none() && ptm::async_on() && !ptm::ready(gpu) {
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| eprintln!("pt: shaders not ready yet; frames are drawn without path tracing until they are"));
            return false;
        }
        let Some(f) = self.collect(gpu, target, &items, true) else { return false };
        let Frame { mut lap, t0, size, pfw, pfw_raw, wfp, eye, lights, ambient, draws, stage_calls, model_calls, gpu_skin, bank_calls, model_idx, mut st, pt_model_verts, point_lights, every_light, .. } = f;
        // Fires flicker in the path tracer too (F1 "Fire flicker").
        let mut point_lights = point_lights;
        self.pt_fire_lights(&mut point_lights);
        self.vol = VolFrame::new(wfp, eye, &lights, size, self.relight);
        let at = std::time::Instant::now();
        self.ensure_pt(gpu, size);
        step_since("pt-setup", at);
        let prev = self.prev_jittered(pfw_raw);

        // Uploads.
        let mut stage_vbufs = Vec::with_capacity(stage_calls.len());
        for &StageCall { mesh: key, .. } in &stage_calls {
            stage_vbufs.push(self.pt_stage_vbuf(gpu, key));
        }
        let key_light = match lights.first().map(|l| l.kind) {
            Some(RtLightKind::Directional { to_light, .. }) => [to_light[0], to_light[1], to_light[2], 1.0],
            _ => [0.0; 4],
        };
        let need = draws.len() as u64 * PRE_DRAW_STRIDE;
        if need > gpu.buffer_size(self.pre_draw_buf) {
            gpu.destroy_buffer(self.pre_draw_buf);
            self.pre_draw_buf = buffer(gpu, "rt pre draws", need.next_power_of_two(), BufferUsage::UNIFORM);
        }
        gpu.write_buffer(self.pre_draw_buf, 0, bytemuck::cast_slice(&draws));
        if !pt_model_verts.is_empty() {
            let ib = (model_idx.len() * 4) as u64;
            if ib > gpu.buffer_size(self.model_ibuf) {
                gpu.destroy_buffer(self.model_ibuf);
                self.model_ibuf = buffer(gpu, "rt pre model indices", ib.next_power_of_two(), BufferUsage::INDEX);
            }
            gpu.write_buffer(self.model_ibuf, 0, bytemuck::cast_slice(&model_idx));
        }
        let at = std::time::Instant::now();
        let map_image = self.maps.sync(gpu);
        step_since("pack-maps", at);
        let at = std::time::Instant::now();
        let albedo_image = self.sync_albedo(gpu);
        step_since("albedo", at);
        let bank_bufs = if bank_calls.is_empty() { None } else { self.bank_pool.sync(gpu, true) };
        {
            let (room_lo, room_hi) = self.relight.map_or(([0.0; 4], [0.0; 4]), |r| ([r.lo[0], r.lo[1], r.lo[2], r.characters], [r.hi[0], r.hi[1], r.hi[2], r.paint as u32 as f32]));
            let p = self.pt.as_mut().expect("made above");
            gpu.write_buffer(
                p.pre_frame_buf,
                0,
                bytemuck::bytes_of(&PtPreFrame {
                    pixel_from_world: pfw,
                    prev_pixel_from_world: prev,
                    size: [size[0] as f32, size[1] as f32, self.wet as f32, self.up],
                    eye: [eye[0], eye[1], eye[2], self.strand_hair as u32 as f32],
                    key_light,
                    room_lo,
                    room_hi,
                }),
            );
            if !pt_model_verts.is_empty() {
                let vb = pt_model_verts.len() as u64 * PT_VERTEX_SIZE;
                if vb > gpu.buffer_size(p.model_vbuf) {
                    gpu.destroy_buffer(p.model_vbuf);
                    p.model_vbuf = buffer(gpu, "pt pre model verts", vb.next_power_of_two(), BufferUsage::VERTEX);
                }
                gpu.write_buffer(p.model_vbuf, 0, bytemuck::cast_slice(&pt_model_verts));
            }
        }

        {
            let most = stage_calls.iter().map(|c| c.count).max().unwrap_or(0);
            let p = self.pt.as_mut().expect("made above");
            if most > p.backward.1 {
                let n = most.div_ceil(3).next_power_of_two();
                gpu.destroy_buffer(p.backward.0);
                p.backward = (buffer(gpu, "pt backward indices", n as u64 * 12, BufferUsage::INDEX), n * 3);
                gpu.write_buffer(p.backward.0, 0, bytemuck::cast_slice(&backward_indices(n)));
            }
        }

        // 1. Acceleration structures.
        gpu.timer("build");
        if gpu_skin {
            self.gskin.run(gpu, true);
            self.scene.set_dynamic_buffers(self.gskin.traced(), self.gskin.indices());
        }
        cpu_part(4, &mut lap);
        self.scene.build(gpu);
        cpu_part(3, &mut lap);
        let sst = self.scene.stats();
        st.instances = sst.instances;
        st.joined = sst.joined;
        st.whole = sst.whole;
        st.blas_builds = sst.blas_builds;
        st.blas_updates = sst.blas_updates;
        st.materials = self.materials.len() as u32;

        let tg = self.targets.as_ref().expect("made by collect");
        let p = self.pt.as_mut().expect("made above");
        st.ways = p.view.ways().count();
        // 2. Prepass, with the path tracer's extra targets.
        gpu.timer("prepass");
        {
            let frame = Bind::new(0, 0, uniform(p.pre_frame_buf, PT_PRE_FRAME_SIZE));
            let maps = Bind::new(2, 0, Res::Texture(map_image));
            let sampler = Bind::new(2, 1, Res::Sampler(self.map_sampler));
            let albedo = Bind::new(2, 2, Res::Texture(albedo_image));
            let pre_draw_buf = self.pre_draw_buf;
            let per_draw = |slot: u32| Bind::new(1, 0, Res::Uniform { buffer: pre_draw_buf, offset: slot as u64 * PRE_DRAW_STRIDE, size: PRE_DRAW_STRIDE });
            let binds: Vec<[Bind; 5]> = stage_calls
                .iter()
                .map(|c| c.draw)
                .chain(model_calls.iter().map(|c| c.draw))
                .chain(bank_calls.iter().map(|c| c.0))
                .map(|slot| [frame, per_draw(slot), maps, sampler, albedo])
                .collect();
            let mut calls: Vec<Draw> = Vec::with_capacity(binds.len());
            let mut level: Vec<Draw> = Vec::with_capacity(stage_calls.len());
            // Blended parts go last, in the game's order.
            let mut soft: Vec<Draw> = Vec::new();
            for (k, &StageCall { mesh: key, group: g, skip, count, laid, .. }) in stage_calls.iter().enumerate() {
                let Some(vbuf) = stage_vbufs[k] else { continue };
                let grp = &self.stages[&key].groups[g];
                let to = if laid { &mut soft } else { &mut level };
                to.push(Draw { binds: &binds[k], vertices: Some((vbuf, (grp.first + skip) as u64 * PT_VERTEX_SIZE)), indices: None, count });
            }
            for (k, &ModelCall { skinned, first, count, blend, .. }) in model_calls.iter().enumerate() {
                let (vertices, ibuf) = match skinned {
                    Some(v) => ((self.gskin.prepass(), v as u64 * PT_VERTEX_SIZE), self.gskin.indices()),
                    None => ((p.model_vbuf, 0), self.model_ibuf),
                };
                let to = if blend { &mut soft } else { &mut calls };
                to.push(Draw {
                    binds: &binds[stage_calls.len() + k],
                    vertices: Some(vertices),
                    indices: Some((ibuf, first as u64 * 4)),
                    count,
                });
            }
            if let Some((vb, ib)) = bank_bufs {
                for (k, &(_, fv, fi, count)) in bank_calls.iter().enumerate() {
                    calls.push(Draw {
                        binds: &binds[stage_calls.len() + model_calls.len() + k],
                        vertices: Some((vb, fv as u64 * PT_VERTEX_SIZE)),
                        indices: Some((ib, fi as u64 * 4)),
                        count,
                    });
                }
            }
            // The level's depth, everyone in front of it, then the level's
            // surfaces: the last triangle to the first, as of two at one
            // depth the first is the one seen (`backward_indices`).
            // `SOR_PT_LEVEL_ONCE=0`: all in one go, as before.
            let backward: Vec<Draw> = level
                .iter()
                .rev()
                .map(|d| Draw { indices: Some((p.backward.0, (p.backward.1 - d.count) as u64 * 4)), ..d.clone() })
                .collect();
            let mut steps: Vec<(Pipeline, &[Draw])> = if p.view.ways().level_once {
                vec![(p.level_depth, &level), (p.pre_pipeline, &calls), (p.level_pipeline, &backward)]
            } else {
                vec![(p.pre_pipeline, &level), (p.pre_pipeline, &calls)]
            };
            for d in soft.chunks(1) {
                steps.push((p.solid_pipeline, d));
                steps.push((p.blend_pipeline, d));
            }
            gpu.render_steps(
                &[
                    Attachment { image: tg.normal, clear: Some([0.0, 0.0, 1.0, 0.0]) },
                    Attachment { image: tg.info, clear: Some([0.0; 4]) },
                    Attachment { image: p.albedo, clear: Some([0.0; 4]) },
                    Attachment { image: p.bake, clear: Some([0.0; 4]) },
                    Attachment { image: p.motion, clear: Some([0.0; 4]) },
                ],
                Some(DepthAttachment { image: tg.depth, clear: Some(0.0) }),
                &steps,
            );
        }

        // 3. Path tracing ("pt_di", "pt_gi", "pt_spec"). Every light, in
        // linear colour: the characters' directional lights and the stage's
        // point lights.
        // An area's real lights: all of them, not those around the player
        // (`light_grid` lists which reach where).
        let all_lights = self.relight.is_some() && !every_light.is_empty();
        let lights = if all_lights { every_light } else { lights };
        let mut all: Vec<RtLight> = lights.iter().chain(point_lights.iter()).copied().collect();
        // (Real lights are linear already.)
        let given = if self.relight.is_some() { lights.len() } else { 0 };
        for l in all.iter_mut().skip(given) {
            l.color = ptm::linear(l.color);
        }
        let ps = self.pt_settings;
        let sky = ptm::linear(ps.sky_color.unwrap_or(ambient)).map(|c| c * ps.sky_intensity);
        st.lights = all.len() as u32;
        let reset = std::mem::take(&mut self.reset_history);
        let at = std::time::Instant::now();
        p.view.render(
            gpu,
            &self.scene,
            &PtFrameInput {
                depth: tg.depth,
                normal_rough: tg.normal,
                albedo: p.albedo,
                bake: p.bake,
                motion: p.motion,
                world_from_pixel: wfp,
                pixel_from_world: pfw,
                prev_pixel_from_world: prev,
                camera_position: eye,
                depth_clear: 0.0,
                lights: &all,
                all_lights,
                sky,
                room: self.relight,
                reset_history: reset,
                between: self.between.is_some() && !self.light_due,
            },
        );
        step_since("pt-trace", at);
        p.pending = true;
        p.pixel_from_world = pfw_raw;
        p.jitter = self.jitter;
        p.reset = reset;
        self.prev_pixel_from_world = Some(pfw_raw);
        cpu_part(4, &mut lap);
        cpu_parts_frame();
        steps_frame(t0);
        st.cpu_ms = t0.elapsed().as_secs_f32() * 1000.0;
        self.stats = st;
        true
    }

    /// The path tracer's outputs for DLSS Ray Reconstruction, valid after
    /// [`Self::render_pt`] (see [`PtOutputs`] for the formats).
    pub fn pt_outputs(&self) -> Option<PtOutputs> {
        let (p, tg) = (self.pt.as_ref()?, self.targets.as_ref()?);
        let o = p.view.outputs();
        Some(PtOutputs {
            size: p.size,
            color: o.color,
            diffuse_albedo: o.diffuse_albedo,
            specular_albedo: o.specular_albedo,
            normal_roughness: o.normal_roughness,
            depth: tg.depth,
            linear_depth: o.linear_depth,
            motion: p.motion,
            specular_hit_distance: o.specular_hit_distance,
        })
    }

    /// The camera of the last [`Self::render_pt`] frame, for DLSS Ray
    /// Reconstruction (see [`PtCamera`]). `None` before the first frame or
    /// when the game's screen matrix has no perspective decomposition.
    /// Sun visibility along view rays for volumetric fog and light shafts:
    /// writes into `out` (an `R32Float` storage image of any size, usually
    /// half the frame's) the fraction of each view ray, from the eye to the
    /// frame's depth (or the max ray distance where nothing was drawn),
    /// that the key light reaches: `steps` points jittered by `frame`, one
    /// shadow ray each against every instance (levels and characters).
    /// Call after [`Self::render`] / [`Self::composite_pt`] in the same
    /// frame; returns false (records nothing) when nothing was traced this
    /// frame or the key light isn't directional. Timer phase "volume".
    pub fn volume_shadow(&mut self, gpu: &mut dyn RtGpu, out: Image, steps: u32, frame: u32) -> bool {
        let Some(v) = self.vol.take() else { return false };
        let Some(sun) = v.sun else { return false };
        let Some(tg) = self.targets.as_ref() else { return false };
        if tg.size != v.size {
            return false;
        }
        let pipeline = *self.vol_pipeline.get_or_insert_with(|| {
            gpu.compute_pipeline("rt volume", &volume_source(), "volume")
        });
        let size = std::mem::size_of::<GpuVolFrame>() as u64;
        let buf = *self.vol_buf.get_or_insert_with(|| gpu.create_buffer("rt volume frame", size, BufferUsage::UNIFORM));
        let mut f = GpuVolFrame::zeroed();
        f.world_from_pixel = v.wfp;
        f.camera = [v.eye[0], v.eye[1], v.eye[2], 0.0];
        f.size = [v.size[0] as f32, v.size[1] as f32, v.size[0] as f32, v.size[1] as f32];
        f.p0 = [0.0, self.settings().max_distance, 0.0, self.tuning.bias];
        f.counts = [frame, 1, 0, steps.clamp(1, 64)];
        f.lights[0] = [sun[0], sun[1], sun[2], 0.0, 1.0, 1.0, 1.0, 0.0];
        f.room = v.room.map_or(super::relight::GpuRoom::zeroed(), |r| r.gpu());
        gpu.write_buffer(buf, 0, bytemuck::bytes_of(&f));
        let [w, h] = gpu.image_size(out);
        let mut binds = vec![
            Bind::new(0, 0, uniform(buf, size)),
            Bind::new(0, 20, Res::Texture(tg.depth)),
            Bind::new(0, 21, Res::StorageImage(out)),
        ];
        binds.extend(self.scene.binds(1));
        gpu.timer("volume");
        gpu.dispatch(pipeline, &binds, [w.div_ceil(8), h.div_ceil(8), 1]);
        gpu.end_timer();
        self.vol = Some(v);
        true
    }

    pub fn pt_camera(&self) -> Option<PtCamera> {
        let p = self.pt.as_ref()?;
        let (world_to_view, view_to_clip) = view_and_projection(&p.pixel_from_world, p.size)?;
        Some(PtCamera { world_to_view, view_to_clip, reset: p.reset, jitter: p.jitter })
    }

    /// Path tracing, step two, for Ray Reconstruction at the end of the
    /// frame ([`super::rr_up`]) in place of [`Self::composite_pt`]: the
    /// colour goes onto the game's picture still noisy, and `up` takes the
    /// guides. The noisy colour lights the next frame's further bounces.
    pub fn composite_pt_noisy(&mut self, gpu: &mut dyn RtGpu, target: &RtTarget, up: &mut super::rr_up::RrUp) -> bool {
        let Some(o) = self.pt_outputs() else { return false };
        let camera = self.pt_camera();
        let (debug, jitter) = (std::mem::replace(&mut self.pt_debug, PT_VIEW_NOISY), self.pt.as_mut().map(|p| std::mem::take(&mut p.jitter)));
        let done = self.composite_pt(gpu, target, Some(o.color));
        self.pt_debug = debug;
        if let (Some(p), Some(j)) = (self.pt.as_mut(), jitter) {
            p.jitter = j;
        }
        let Some(tg) = self.targets.as_ref().filter(|_| done) else { return false };
        gpu.timer("pt_composite");
        up.capture(gpu, self.between.is_some(), target.color, tg.game_depth, tg.depth, PT_MATCH, &o, camera);
        gpu.end_timer();
        true
    }

    /// The path tracer's own buffers (demodulated illumination, the final
    /// colour), for tools and tests.
    pub fn pt_view_outputs(&self) -> Option<ptm::PtViewOutputs> {
        Some(self.pt.as_ref()?.view.outputs())
    }

    /// Path tracing, step two: denoises (with `denoised`: takes the host's
    /// denoised colour, `Rgba16Float` at render resolution, linear HDR like
    /// [`PtOutputs::color`]; without: the fallback denoiser) and composites
    /// onto the game's picture where the prepass matches the game's depth
    /// (the hybrid composite's rule); elsewhere, and in alpha, the game's
    /// picture stays. The colour is exposed ([`PtSettings::exposure`]), put
    /// through a tone curve that is the identity up to 0.8 and rolls off
    /// toward 1 above, then encoded with the 2.2 power the inputs were
    /// decoded with, so a surface lit as the PS2 lit it keeps the game's
    /// colour. Returns false when no [`Self::render_pt`] frame is pending.
    /// Timer phases: "pt_denoise", "copy", "pt_composite".
    pub fn composite_pt(&mut self, gpu: &mut dyn RtGpu, target: &RtTarget, denoised: Option<Image>) -> bool {
        let Some(p) = self.pt.as_mut().filter(|p| p.pending) else { return false };
        let Some(tg) = self.targets.as_ref() else { return false };
        p.pending = false;
        // Ray Reconstruction takes the jitter and gives back a picture with
        // none, like DLSS; the frame it lands in was drawn jittered (and
        // DLSS Super Resolution undoes that jitter after), so it is put
        // back. Without that, the path-traced picture shook by the jitter
        // under the upscaler: blur and a picture moving while still.
        let shift = if denoised.is_some() && rr_rejitter() { [-p.jitter[0], -p.jitter[1], 0.0, 0.0] } else { [0.0; 4] };
        match denoised {
            Some(image) => p.view.accept_denoised(gpu, image),
            None => p.view.denoise(gpu),
        }
        gpu.timer("copy");
        gpu.copy_image(target.depth, tg.game_depth);
        gpu.timer("pt_composite");
        let o = p.view.outputs();
        let (image, mode) = match self.pt_debug {
            1 => (o.color, 0.0),
            2 => (o.diffuse_albedo, 1.0),
            3 => (o.normal_roughness, 2.0),
            4 => (p.motion, 3.0),
            5 => (o.final_color, 4.0),
            PT_VIEW_NOISY => (o.final_color, 5.0),
            _ => (o.final_color, 0.0),
        };
        let comp = PtComp { misc: [PT_MATCH[0], PT_MATCH[1], self.pt_settings.exposure * self.relight.map_or(1.0, |r| r.gain()), mode], shift };
        gpu.write_buffer(p.comp_buf, 0, bytemuck::bytes_of(&comp));
        let t = |binding: u32, image: Image| Bind::new(0, binding, Res::Texture(image));
        let binds = [Bind::new(0, 0, uniform(p.comp_buf, PT_COMP_SIZE)), t(1, tg.game_depth), t(2, tg.depth), t(3, image)];
        gpu.render(
            p.comp_pipeline,
            &[Attachment { image: target.color, clear: None }],
            None,
            &[Draw { binds: &binds, vertices: None, indices: None, count: 3 }],
        );
        gpu.end_timer();
        true
    }
}

/// The point lights of a lit stage part (stage[2]/[3]: `lc[j]` colour of
/// light j, `lv` columns 0..2 its object-space x, y, z, column 3 the
/// falloff `k^2`), placed in the world by `model`, skipping duplicates
/// (parts of one level share their lights).
fn stage_point_lights(sl: &StageLights, model: &Mat4, out: &mut Vec<RtLight>) {
    let scale = (model[0][0] * model[0][0] + model[0][1] * model[0][1] + model[0][2] * model[0][2]).sqrt().max(1e-6);
    for j in 0..4 {
        let color = [sl.lc[j][0], sl.lc[j][1], sl.lc[j][2]];
        let k2 = sl.lv[3][j];
        if color.iter().all(|&c| c <= 1e-4) || !(k2 > 0.0 && k2.is_finite()) {
            continue;
        }
        let h = xform(model, [sl.lv[0][j], sl.lv[1][j], sl.lv[2][j], 1.0]);
        if h[3].abs() < 1e-12 {
            continue;
        }
        let position = [h[0] / h[3], h[1] / h[3], h[2] / h[3]];
        if !position.iter().all(|c| c.is_finite()) {
            continue;
        }
        let range = scale / k2.sqrt();
        let dup = out.iter().any(|l| match l.kind {
            RtLightKind::Point { position: q, .. } => l.color == color && (0..3).all(|k| (q[k] - position[k]).abs() < 1e-2),
            _ => false,
        });
        if !dup {
            out.push(RtLight { kind: RtLightKind::Point { position, range, radius: 0.0 }, color });
        }
    }
}

/// A model draw skinned into world space: tracer vertices and prepass
/// vertices.
/// Debug (SOR_RT_DEBUG=2): bounding box, longest triangle edge and count
/// of triangles with an edge over `long`, for spotting BVH-hostile meshes.
fn tri_report(pos: &dyn Fn(u32) -> [f32; 3], indices: &[u32], long: f32) -> String {
    let mut lo = [f32::MAX; 3];
    let mut hi = [f32::MIN; 3];
    let (mut max_edge, mut n_long, mut degenerate, mut bad) = (0.0f32, 0, 0, 0);
    for t in indices.chunks_exact(3) {
        let p = [pos(t[0]), pos(t[1]), pos(t[2])];
        let mut e = 0.0f32;
        for k in 0..3 {
            let (a, b) = (p[k], p[(k + 1) % 3]);
            let d = sub(a, b);
            e = e.max((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
            for j in 0..3 {
                if !a[j].is_finite() {
                    bad += 1;
                }
                lo[j] = lo[j].min(a[j]);
                hi[j] = hi[j].max(a[j]);
            }
        }
        let c = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        if c[0] * c[0] + c[1] * c[1] + c[2] * c[2] < 1e-8 {
            degenerate += 1;
        }
        max_edge = max_edge.max(e);
        if e > long {
            n_long += 1;
        }
    }
    format!("{} tris, box {:?}..{:?}, max edge {max_edge:.0}, {n_long} over {long}, {degenerate} degenerate, {bad} non-finite", indices.len() / 3, lo, hi)
}

impl MapStore {
    fn new() -> Self {
        MapStore {
            by_id: HashMap::new(),
            layers: Vec::new(),
            owners: Vec::new(),
            last_used: Vec::new(),
            frame: 0,
            gpu: layers::Slots::new("rt pack maps", 2, map_slots()),
            full_warned: false,
        }
    }

    /// Brings the GPU array up to date and returns it.
    fn sync(&mut self, gpu: &mut dyn RtGpu) -> Image {
        let side = layer_side();
        let (image, todo) = self.gpu.sync(gpu, side, LAYER_MIPS);
        for (slot, held) in todo {
            let [a, b] = &self.layers[held as usize];
            write_chain(gpu, image, slot * 2, side, a);
            write_chain(gpu, image, slot * 2 + 1, side, b);
        }
        image
    }

    /// Puts resampled maps into a slot; Err gives them back when every
    /// slot is in use this frame (try again later).
    fn place(&mut self, p: PreparedMaps) -> Result<MapInfo, PreparedMaps> {
        let mut slot = self.layers.len() as u32;
        let max = map_slots();
        let reuse = slot >= max;
        if reuse {
            // The least recently drawn slot, if not drawn this frame.
            let (k, &last) = self.last_used.iter().enumerate().min_by_key(|(_, &f)| f).expect("slots exist");
            if last >= self.frame {
                if !self.full_warned {
                    eprintln!("ray tracing: more than {max} textures with pack maps in one frame; the rest use their colour only");
                    self.full_warned = true;
                }
                return Err(p);
            }
            slot = k as u32;
            for id in std::mem::take(&mut self.owners[k]) {
                self.by_id.remove(&id);
            }
        }
        let PreparedMaps { layers: [a, b], bits, roughness, metallic, .. } = p;
        if reuse {
            self.layers[slot as usize] = [a, b];
            self.gpu.changed(slot as u64);
            self.last_used[slot as usize] = self.frame;
        } else {
            self.layers.push([a, b]);
            self.owners.push(Vec::new());
            self.last_used.push(self.frame);
        }
        Ok(MapInfo { slot, bits, roughness, metallic })
    }

    /// Records `id` as a user of its slot (for reuse).
    fn own(&mut self, id: u64) {
        if let Some(Some(mi)) = self.by_id.get(&id) {
            let owners = &mut self.owners[mi.slot as usize];
            if !owners.contains(&id) {
                owners.push(id);
            }
        }
    }

    /// `PreDraw.maps` for a draw with texture `tex` (marks its slot used).
    fn params(&mut self, tex: Option<u64>, repeat: bool) -> [f32; 4] {
        let clamp = !repeat as u32 as f32;
        match tex.and_then(|t| self.by_id.get(&t).copied().flatten()) {
            Some(mi) => {
                self.last_used[mi.slot as usize] = self.frame;
                match self.gpu.slot(mi.slot as u64) {
                    Some(at) => [at as f32, mi.bits as f32, clamp, 0.0],
                    None => [-1.0, 0.0, clamp, 0.0],
                }
            }
            None => [-1.0, 0.0, clamp, 0.0],
        }
    }
}

/// Whether path tracing lights characters with a share of the game's own
/// character light (`SOR_PT_CHAR_FILL=0` turns it off, for comparisons).
fn game_fill_on() -> bool {
    !sor_fast::env::var("SOR_PT_CHAR_FILL").is_ok_and(|v| v.trim() == "0")
}

/// The game's vertex light per vertex of a model draw, as the PS2 lights
/// it (three directional lights and ambient, `reference::vertex`), in the
/// game's bytes (128 = the texture as it is, up to 255 = twice as bright;
/// the shader doubles it).
fn game_light(d: &ModelDraw, geo: &ModelGeo) -> Vec<[u8; 4]> {
    let mul = |m: &Mat4, v: [f32; 4]| -> [f32; 4] { std::array::from_fn(|r| (0..4).map(|c| m[c][r] * v[c]).sum()) };
    let (lv, lc) = (&d.lights.lv, &d.lights.lc);
    let unlit = matches!(d.program, ModelProgram::Unlit);
    geo.mesh
        .vertices
        .iter()
        .map(|v| {
            let rgb: [f32; 3] = if unlit {
                [lc[3][0], lc[3][1], lc[3][2]]
            } else {
                let m = reference::skin(d, v);
                let nw = mul(&m, [v.normal[0], v.normal[1], v.normal[2], 0.0]);
                let dl = mul(lv, [nw[0], nw[1], nw[2], 1.0]).map(|x| x.max(0.0));
                std::array::from_fn(|c| lc[3][c] * dl[3] + lc[0][c] * dl[0] + lc[1][c] * dl[1] + lc[2][c] * dl[2])
            };
            let b = |x: f32| if x.is_finite() { x.clamp(0.0, 255.0) as u8 } else { 0 };
            [b(rgb[0]), b(rgb[1]), b(rgb[2]), 255]
        })
        .collect()
}

/// CPU time by part of a ray-traced frame (SOR_RENDER_STATS: printed every
/// 60 frames): setup, skinning, per-draw loop, scene build, the rest.
static CPU_PARTS: std::sync::Mutex<([f64; 5], u32)> = std::sync::Mutex::new(([0.0; 5], 0));

thread_local! {
    /// The frame's CPU steps by name (`SOR_PERF_SLOW_MS`): ms and calls.
    static STEPS: std::cell::RefCell<Vec<(&'static str, f64, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// `SOR_PERF_SLOW_MS`: a ray-traced frame that takes this long on the CPU
/// prints its steps.
fn slow_ms() -> Option<f64> {
    static MS: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    *MS.get_or_init(|| std::env::var("SOR_PERF_SLOW_MS").ok().and_then(|v| v.parse().ok()))
}

/// Adds the time since `t` to a step of the slow-frame line.
pub(crate) fn step_since(name: &'static str, t: std::time::Instant) {
    if slow_ms().is_none() {
        return;
    }
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    STEPS.with_borrow_mut(|v| match v.iter_mut().find(|e| e.0 == name) {
        Some(e) => {
            e.1 += ms;
            e.2 += 1;
        }
        None => v.push((name, ms, 1)),
    });
}

/// The slowest ray-traced frame since [`take_slow_frame`] (ms, its line).
static SLOWEST_FRAME: std::sync::Mutex<Option<(f64, String)>> = std::sync::Mutex::new(None);
/// Ray tracing CPU work named in a kept slow frame.
const SLOW_KEEP_MS: f64 = 6.0;

/// The slowest slow ray-traced frame's line since the last call.
pub fn take_slow_frame() -> Option<String> {
    SLOWEST_FRAME.lock().unwrap_or_else(|e| e.into_inner()).take().map(|(_, l)| l)
}

/// Ends the frame's steps: printed when the frame was slow. Steps can lie
/// inside each other (materials and micromaps inside draws).
fn steps_frame(t0: std::time::Instant) {
    let Some(limit) = slow_ms() else { return };
    let total = t0.elapsed().as_secs_f64() * 1000.0;
    STEPS.with_borrow_mut(|v| {
        let quiet = crate::slow_quiet();
        if total >= if quiet { SLOW_KEEP_MS } else { limit } {
            v.sort_by(|a, b| b.1.total_cmp(&a.1));
            let l: Vec<String> = v.iter().filter(|e| e.1 >= 0.5).map(|e| format!("{} {:.1} (x{})", e.0, e.1, e.2)).collect();
            let line = format!("ray tracing slow frame: {total:.1} ms cpu: {}", l.join(" "));
            if !quiet {
                eprintln!("{line}");
            }
            let mut s = SLOWEST_FRAME.lock().unwrap_or_else(|e| e.into_inner());
            if s.as_ref().is_none_or(|(ms, _)| total > *ms) {
                *s = Some((total, line));
            }
        }
        v.clear();
    });
}

fn cpu_part(i: usize, since: &mut std::time::Instant) {
    step_since(["setup", "skinning", "draws", "build", "rest"][i], *since);
    let now = std::time::Instant::now();
    if let Ok(mut p) = CPU_PARTS.lock() {
        p.0[i] += now.duration_since(*since).as_secs_f64() * 1000.0;
    }
    *since = now;
}

/// Opacity micromap counters for SOR_RENDER_STATS: cut-out draws, those
/// with a micromap, micromaps built, device support (1 yes, 2 no).
static OMM_STATS: [std::sync::atomic::AtomicU32; 4] = [const { std::sync::atomic::AtomicU32::new(0) }; 4];

fn omm_count(i: usize) {
    OMM_STATS[i].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// `SOR_RENDER_STATS`, read once.
fn stats_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| sor_fast::env::var_os("SOR_RENDER_STATS").is_some())
}

/// The per-draw loop's time (SOR_RENDER_STATS, printed with the CPU
/// parts): model items, level items, water and the rest, the prepass
/// vertex jobs, and inside those material look-ups and the scene's
/// dynamic meshes + instances.
static DRAW_PARTS: std::sync::Mutex<[f64; 6]> = std::sync::Mutex::new([0.0; 6]);

fn draw_part_add(i: usize, since: std::time::Instant) {
    let ms = since.elapsed().as_secs_f64() * 1000.0;
    if let Ok(mut p) = DRAW_PARTS.lock() {
        p[i] += ms;
    }
}

fn draw_part_flush(at: &mut Option<(usize, std::time::Instant)>) {
    if let Some((i, t)) = at.take() {
        draw_part_add(i, t);
    }
}

/// Adds the time until it is dropped to a `DRAW_PARTS` entry (nothing
/// without SOR_RENDER_STATS).
struct PartTimer(usize, Option<std::time::Instant>);

impl PartTimer {
    fn start(i: usize) -> PartTimer {
        PartTimer(i, stats_on().then(std::time::Instant::now))
    }
}

impl Drop for PartTimer {
    fn drop(&mut self) {
        if let Some(t) = self.1 {
            draw_part_add(self.0, t);
        }
    }
}

fn cpu_parts_frame() {
    let Ok(mut p) = CPU_PARTS.lock() else { return };
    p.1 += 1;
    if p.1 >= 60 {
        if sor_fast::env::var_os("SOR_RENDER_STATS").is_some() {
            let n = p.1 as f64;
            if let Ok(mut d) = DRAW_PARTS.lock() {
                eprintln!(
                    "ray tracing draws ms/frame: models {:.2} level {:.2} water/other {:.2} prepass vertices {:.2} (inside: materials {:.2}, dynamic meshes + instances {:.2})",
                    d[0] / n,
                    d[1] / n,
                    d[2] / n,
                    d[3] / n,
                    d[4] / n,
                    d[5] / n
                );
                *d = [0.0; 6];
            }
            eprintln!(
                "ray tracing cpu ms/frame: setup {:.2} skinning {:.2} draws {:.2} build {:.2} rest {:.2}",
                p.0[0] / n,
                p.0[1] / n,
                p.0[2] / n,
                p.0[3] / n,
                p.0[4] / n
            );
            use std::sync::atomic::Ordering::Relaxed;
            let dev = match OMM_STATS[3].load(Relaxed) {
                1 => "yes",
                2 => "no",
                _ => "not asked",
            };
            eprintln!(
                "ray tracing opacity micromaps: setting {}, device {dev}, cut-out draws {:.1}/frame, with micromap {:.1}/frame, built {}",
                if super::omm::opacity_micromaps_on() { "on" } else { "off" },
                OMM_STATS[0].swap(0, Relaxed) as f64 / n,
                OMM_STATS[1].swap(0, Relaxed) as f64 / n,
                OMM_STATS[2].load(Relaxed)
            );
        }
        *p = ([0.0; 5], 0);
    }
}

/// A model draw's skinned vertices: ray tracing, prepass, and the game's
/// light on each (empty without the path tracer's fill).
type Skinned = (Vec<RtVertex>, Vec<PreVertex>, Vec<[u8; 4]>);

/// One draw's prepass vertices to make (after the per-draw loop, on the
/// pool): a skinned model part for the hybrid prepass or the path tracer
/// (with last frame's positions), or water already made.
enum VJob {
    Pre { sk: std::sync::Arc<Skinned>, geo: std::sync::Arc<ModelGeo> },
    Pt { sk: std::sync::Arc<Skinned>, geo: std::sync::Arc<ModelGeo>, prev: Option<std::sync::Arc<Skinned>>, key: (u64, u32) },
    Ready { verts: Vec<PreVertex>, idx: Vec<u32> },
}

/// A [`VOut`]'s indices: its mesh's, or its own (water).
enum VIdx {
    Mesh(std::sync::Arc<ModelGeo>),
    Own(Vec<u32>),
}

enum VVerts {
    Pre(Vec<PreVertex>),
    Pt(Vec<PtVertex>),
}

/// A [`VJob`]'s vertices, its indices (from 0) and, for the path tracer,
/// this frame's positions for next frame's motion vectors.
struct VOut {
    verts: VVerts,
    idx: VIdx,
    now: Option<((u64, u32), std::sync::Arc<Skinned>)>,
}

/// Makes a [`VJob`]'s vertices, as the per-draw loop made them inline.
fn run_vjob(j: VJob) -> VOut {
    match j {
        VJob::Pre { sk, geo } => {
            let (pv, lit) = (&sk.1, &sk.2);
            let verts = pv.iter().enumerate().map(|(i, v)| PreVertex { color: lit.get(i).copied().unwrap_or([128; 4]), ..*v }).collect();
            VOut { verts: VVerts::Pre(verts), idx: VIdx::Mesh(geo), now: None }
        }
        VJob::Pt { sk, geo, prev, key } => {
            let (pv, lit) = (&sk.1, &sk.2);
            let prev = prev.as_deref();
            let verts = pv
                .iter()
                .enumerate()
                .map(|(i, v)| PtVertex {
                    pos: v.pos,
                    normal: v.normal,
                    uv: v.uv,
                    prev: prev.map_or(v.pos, |p| p.1[i].pos),
                    color: lit.get(i).copied().unwrap_or([255; 4]),
                })
                .collect();
            // This frame's positions for the next: the skinned vertices
            // themselves (shared, not copied).
            let now = std::sync::Arc::clone(&sk);
            VOut { verts: VVerts::Pt(verts), idx: VIdx::Mesh(geo), now: Some((key, now)) }
        }
        VJob::Ready { verts, idx } => VOut { verts: VVerts::Pre(verts), idx: VIdx::Own(idx), now: None },
    }
}

/// `SOR_RT_FUSED`, on by default: the prepass vertices and indices are
/// written by their jobs straight into the frame's buffers (`fill_vjobs`).
/// `=0`: each job makes its own, then they are copied in (`run_vjob`).
fn fused_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RT_FUSED").map_or(true, |v| v.trim() != "0"))
}

impl VJob {
    /// Vertices, indices, and whether they are path tracer vertices.
    fn sizes(&self) -> (usize, usize, bool) {
        match self {
            VJob::Pre { sk, geo } => (sk.1.len(), geo.indices.len(), false),
            VJob::Pt { sk, geo, .. } => (sk.1.len(), geo.indices.len(), true),
            VJob::Ready { verts, idx } => (verts.len(), idx.len(), false),
        }
    }
}

/// Where a job writes its vertices.
enum VSlot<'a> {
    Pre(&'a mut [PreVertex]),
    Pt(&'a mut [PtVertex]),
}

/// One job's writes: its vertices and its indices (`base` added), the same
/// values `run_vjob` and the merge make. Gives this frame's positions for
/// the path tracer's next frame.
fn fill_vjob(j: &VJob, out: VSlot<'_>, idx: &mut [u32], base: u32) -> Option<((u64, u32), std::sync::Arc<Skinned>)> {
    let src: &[u32] = match j {
        VJob::Pre { geo, .. } | VJob::Pt { geo, .. } => &geo.indices,
        VJob::Ready { idx, .. } => idx,
    };
    for (o, i) in idx.iter_mut().zip(src) {
        *o = i + base;
    }
    match (j, out) {
        (VJob::Pre { sk, .. }, VSlot::Pre(out)) => {
            let (pv, lit) = (&sk.1, &sk.2);
            for (i, (o, v)) in out.iter_mut().zip(pv).enumerate() {
                *o = PreVertex { color: lit.get(i).copied().unwrap_or([128; 4]), ..*v };
            }
            None
        }
        (VJob::Pt { sk, prev, key, .. }, VSlot::Pt(out)) => {
            let (pv, lit) = (&sk.1, &sk.2);
            let prev = prev.as_deref();
            for (i, (o, v)) in out.iter_mut().zip(pv).enumerate() {
                *o = PtVertex {
                    pos: v.pos,
                    normal: v.normal,
                    uv: v.uv,
                    prev: prev.map_or(v.pos, |p| p.1[i].pos),
                    color: lit.get(i).copied().unwrap_or([255; 4]),
                };
            }
            Some((*key, std::sync::Arc::clone(sk)))
        }
        (VJob::Ready { verts, .. }, VSlot::Pre(out)) => {
            out.copy_from_slice(verts);
            None
        }
        _ => unreachable!("slot kind follows VJob::sizes"),
    }
}

/// The frame's prepass vertices and indices of `jobs`, in job order (the
/// layout the merge after `run_vjob` makes), written in place: with more
/// than one thread and enough jobs, contiguous runs of jobs of about the
/// same vertex count on scoped threads, each into its own part of the
/// buffers.
fn fill_vjobs(
    jobs: &[VJob],
    threads: usize,
    pre: &mut Vec<PreVertex>,
    ptv: &mut Vec<PtVertex>,
    idx: &mut Vec<u32>,
    now: &mut HashMap<(u64, u32), std::sync::Arc<Skinned>>,
) {
    let sizes: Vec<(usize, usize, bool)> = jobs.iter().map(VJob::sizes).collect();
    let (mut np, mut nt, mut ni) = (pre.len(), ptv.len(), idx.len());
    let (p0, t0, i0) = (np, nt, ni);
    for &(v, i, is_pt) in &sizes {
        if is_pt {
            nt += v;
        } else {
            np += v;
        }
        ni += i;
    }
    pre.resize(np, PreVertex::zeroed());
    ptv.resize(nt, PtVertex::zeroed());
    idx.resize(ni, 0);
    // Each job's slices, carved in order.
    let (mut rp, mut rt, mut ri) = (&mut pre[p0..], &mut ptv[t0..], &mut idx[i0..]);
    let (mut bp, mut bt) = (p0 as u32, t0 as u32);
    let mut work: Vec<(&VJob, VSlot<'_>, &mut [u32], u32)> = Vec::with_capacity(jobs.len());
    for (j, &(v, i, is_pt)) in jobs.iter().zip(&sizes) {
        let (slot, base) = if is_pt {
            let (a, b) = std::mem::take(&mut rt).split_at_mut(v);
            rt = b;
            bt += v as u32;
            (VSlot::Pt(a), bt - v as u32)
        } else {
            let (a, b) = std::mem::take(&mut rp).split_at_mut(v);
            rp = b;
            bp += v as u32;
            (VSlot::Pre(a), bp - v as u32)
        };
        let (a, b) = std::mem::take(&mut ri).split_at_mut(i);
        ri = b;
        work.push((j, slot, a, base));
    }
    let total: usize = sizes.iter().map(|s| s.0).sum();
    fn run(w: Vec<(&VJob, VSlot<'_>, &mut [u32], u32)>) -> Vec<((u64, u32), std::sync::Arc<Skinned>)> {
        w.into_iter().filter_map(|(j, s, i, b)| fill_vjob(j, s, i, b)).collect()
    }
    let outs: Vec<Vec<((u64, u32), std::sync::Arc<Skinned>)>> = if threads > 1 && jobs.len() >= 16 && par_draws_on() {
        // Contiguous groups of about total / threads vertices.
        let share = total.div_ceil(threads).max(1);
        let mut groups: Vec<Vec<(&VJob, VSlot<'_>, &mut [u32], u32)>> = vec![Vec::new()];
        let mut acc = 0;
        for w in work {
            let v = w.0.sizes().0;
            if acc >= share && groups.len() < threads {
                groups.push(Vec::new());
                acc = 0;
            }
            acc += v;
            groups.last_mut().expect("one group").push(w);
        }
        std::thread::scope(|s| {
            let hs: Vec<_> = groups.into_iter().map(|g| s.spawn(move || run(g))).collect();
            hs.into_iter().map(|h| h.join().expect("rt prepass vertex thread")).collect()
        })
    } else {
        vec![run(work)]
    };
    for (k, p) in outs.into_iter().flatten() {
        now.insert(k, p);
    }
}

/// `SOR_RT_PAR_DRAWS`, on by default: the prepass vertices of the frame's
/// model draws are made on the pool. `=0`: one after another on the render
/// thread (same buffers).
fn par_draws_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RT_PAR_DRAWS").map_or(true, |v| v.trim() != "0"))
}

/// Skins one draw (and lights it when `fill`).
fn skin_all(d: &ModelDraw, g: &ModelGeo, fill: bool) -> Skinned {
    let (rv, pv) = skin_model(d, g);
    (rv, pv, if fill { game_light(d, g) } else { Vec::new() })
}

/// `SOR_RT_BETWEEN_REUSE`, on by default: an in-between frame's skinned
/// draws are lerped from the last two game frames' (`lerp_skinned`)
/// instead of skinned again. `=0`: skinned (the old way).
fn between_reuse_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RT_BETWEEN_REUSE").map_or(true, |v| v.trim() != "0"))
}

/// One draw's skinned vertices at `a` between two game frames' (same
/// mesh, same order). Skinning is linear in the joint matrices and the
/// replay lerps the joints, so positions are those of skinning with the
/// lerped joints (to rounding); normals are lerped and normalized (skinning
/// normalizes each frame's, so these differ a little); the game light is
/// lerped. At `a` = 1 the newest game frame's vertices, exactly.
fn lerp_skinned(s0: &Skinned, s1: &Skinned, a: f32) -> Skinned {
    if a >= 1.0 {
        return s1.clone();
    }
    let b = 1.0 - a;
    let l3 = |p: [f32; 3], q: [f32; 3]| [p[0] * b + q[0] * a, p[1] * b + q[1] * a, p[2] * b + q[2] * a];
    let rv = s0.0.iter().zip(&s1.0).map(|(x, y)| RtVertex { pos: l3(x.pos, y.pos), normal: normalize(l3(x.normal, y.normal)), ..*y }).collect();
    let pv = s0.1.iter().zip(&s1.1).map(|(x, y)| PreVertex { pos: l3(x.pos, y.pos), normal: normalize(l3(x.normal, y.normal)), ..*y }).collect();
    let lit = if s0.2.len() == s1.2.len() {
        s0.2.iter().zip(&s1.2).map(|(x, y)| std::array::from_fn(|i| (f32::from(x[i]) * b + f32::from(y[i]) * a).round().clamp(0.0, 255.0) as u8)).collect()
    } else {
        s1.2.clone()
    };
    (rv, pv, lit)
}

/// `SOR_RT_BETWEEN_KEEP`, on by default: an in-between frame uses the skin
/// cache but neither adds to it nor drops the game frame's entries. `=0`:
/// as a game frame (the old way).
fn between_keep_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RT_BETWEEN_KEEP").map_or(true, |v| v.trim() != "0"))
}

/// `SOR_RT_DRAW_CACHE`, on by default: a model draw whose inputs match one
/// of last frame's reuses its skinned vertices (`skin_key`). `=0`: every
/// draw is skinned every frame (the old way).
fn draw_cache_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RT_DRAW_CACHE").map_or(true, |v| v.trim() != "0"))
}

/// Everything `skin_all` reads from a draw: mesh, part, every joint, the
/// program's two cases (World skips the joints, Unlit lights flat) and,
/// with `fill`, the lights. Same key, same vertices (the mesh's own
/// vertices: the cache drops a mesh's entries when it is sent again).
fn skin_key(d: &ModelDraw, fill: bool) -> u64 {
    // splitmix64 over the words.
    let mix = |h: u64, w: u64| {
        let mut z = (h ^ w).wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };
    let mut h = mix(0x534b_494e, mesh_word(d.mesh));
    h = mix(h, ((d.part.instance as u64) << 32) | d.part.seen().part as u64);
    let flags = (d.program == ModelProgram::World) as u64 | ((d.program == ModelProgram::Unlit) as u64) << 1 | (fill as u64) << 2;
    h = mix(h, flags | (d.joints.len() as u64) << 8);
    for m in &d.joints {
        for c in m {
            h = mix(h, (c[0].to_bits() as u64) | (c[1].to_bits() as u64) << 32);
            h = mix(h, (c[2].to_bits() as u64) | (c[3].to_bits() as u64) << 32);
        }
    }
    if fill {
        for m in [&d.lights.lv, &d.lights.lc] {
            for c in m {
                h = mix(h, (c[0].to_bits() as u64) | (c[1].to_bits() as u64) << 32);
                h = mix(h, (c[2].to_bits() as u64) | (c[3].to_bits() as u64) << 32);
            }
        }
    }
    h
}

fn skin_model(d: &ModelDraw, geo: &ModelGeo) -> (Vec<RtVertex>, Vec<PreVertex>) {
    let mut rv = Vec::with_capacity(geo.mesh.vertices.len());
    let mut pv = Vec::with_capacity(geo.mesh.vertices.len());
    for v in &geo.mesh.vertices {
        let m = reference::skin(d, v);
        let p = xform(&m, [v.pos[0], v.pos[1], v.pos[2], 1.0]);
        let n = normalize({
            let n = xform(&m, [v.normal[0], v.normal[1], v.normal[2], 0.0]);
            [n[0], n[1], n[2]]
        });
        let uv = [v.uv[0] as f32 / 4096.0, v.uv[1] as f32 / 4096.0];
        rv.push(RtVertex::new([p[0], p[1], p[2]], n, uv, [255, 255, 255, 255]));
        pv.push(PreVertex {
            pos: [p[0], p[1], p[2]],
            normal: n,
            uv,
            color: [128; 4],
        });
    }
    (rv, pv)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_between_vertices_are_the_lerp_of_two_game_frames() {
        let rv = |p: [f32; 3], n: [f32; 3]| RtVertex { pos: p, color: [9, 8, 7, 6], normal: n, _pad0: 0, uv: [0.25, 0.5], _pad1: [0.0; 2] };
        let pv = |p: [f32; 3], n: [f32; 3]| PreVertex { pos: p, normal: n, uv: [0.25, 0.5], color: [1, 2, 3, 4] };
        let s0: Skinned = (vec![rv([0.0, 0.0, 0.0], [1.0, 0.0, 0.0])], vec![pv([0.0, 0.0, 0.0], [1.0, 0.0, 0.0])], vec![[0, 100, 200, 255]]);
        let s1: Skinned = (vec![rv([10.0, -4.0, 2.0], [0.0, 1.0, 0.0])], vec![pv([10.0, -4.0, 2.0], [0.0, 1.0, 0.0])], vec![[100, 100, 0, 255]]);
        let h = lerp_skinned(&s0, &s1, 0.5);
        assert_eq!(h.0[0].pos, [5.0, -2.0, 1.0]);
        assert_eq!(h.1[0].pos, [5.0, -2.0, 1.0]);
        let n = h.0[0].normal;
        assert!((n[0] - n[1]).abs() < 1e-6 && ((n[0] * n[0] + n[1] * n[1]) - 1.0).abs() < 1e-5, "{n:?}");
        assert_eq!((h.0[0].color, h.0[0].uv, h.1[0].color), ([9, 8, 7, 6], [0.25, 0.5], [1, 2, 3, 4]));
        assert_eq!(h.2[0], [50, 100, 100, 255]);
        // At 1: the newest game frame's vertices, bit for bit.
        let one = lerp_skinned(&s0, &s1, 1.0);
        assert_eq!(one.0, s1.0);
        assert_eq!(bytemuck::bytes_of(&one.1[0]), bytemuck::bytes_of(&s1.1[0]));
    }

    /// Cloth in motion: new positions under a new key every tick, the same
    /// texture coordinates and strips. Its micromap must be found again.
    #[test]
    fn a_moved_mesh_keeps_its_micromap_shape() {
        let v = |x: f32, u: u16| crate::items::ModelVertex { pos: [x, 1.0, 2.0], mat_a: 0, normal: [0.0, 1.0, 0.0], mat_b: 0, uv: [u, 7], h: 0 };
        let mesh = |x: f32, u: u16| ModelMesh { vertices: vec![v(x, 0), v(x + 1.0, u), v(x, 9), v(x + 1.0, 12)], batches: vec![4], ..Default::default() };
        let shape = |m: &ModelMesh| omm_shape(m, &reference::strip_indices_continuous(m).into_iter().flatten().collect::<Vec<_>>());
        assert_eq!(shape(&mesh(0.0, 5)), shape(&mesh(30.0, 5)));
        assert_ne!(shape(&mesh(0.0, 5)), shape(&mesh(0.0, 6)));
        assert_ne!(omm_shape(&mesh(0.0, 5), &[0, 1, 2]), omm_shape(&mesh(0.0, 5), &[0, 2, 1]));
    }

    #[test]
    fn crowd_pool_starts_again_only_between_frames() {
        let geo = BankGeo { rv: Vec::new(), pv: vec![PreVertex { pos: [0.0; 3], normal: [0.0, 1.0, 0.0], uv: [0.0; 2], color: [128; 4] }; 400_000], indices: vec![0; 1200] };
        let mut pool = BankPool::default();
        for frame in 0..3u64 {
            pool.begin_frame();
            let placed: Vec<((u64, u64), (u32, u32, u32))> = (0..12u64)
                .map(|k| {
                    let key = (frame * 100 + k, 1);
                    (key, pool.place(key, &geo, false, frame, &[]))
                })
                .collect();
            for (key, at) in placed {
                assert_eq!(pool.at(key, false), Some(at), "frame {frame} key {key:?}");
                assert!(at.0 as usize + 400_000 <= pool.pre.len(), "frame {frame} vertices {at:?}");
                assert!((at.1 + at.2) as usize <= pool.idx.len(), "frame {frame} indices {at:?}");
            }
        }
        assert!(pool.cap >= 9_600_000, "cap {}", pool.cap);
    }

    #[test]
    fn jitter_moves_the_picture_not_the_motion() {
        let m: Mat4 = [[320.0, 0.0, 0.0, 0.0], [0.0, -224.0, 0.0, 0.0], [2048.0, 2048.0, 1.0e6, 1.0], [10.0, 20.0, -3.0e7, 5.0]];
        let j = [0.25, -0.375];
        let mj = jitter_matrix(&m, j);
        let w = [3.0, -7.0, 40.0, 1.0];
        let (a, b) = (xform(&m, w), xform(&mj, w));
        assert!((b[0] / b[3] - a[0] / a[3] - j[0]).abs() < 1e-3);
        assert!((b[1] / b[3] - a[1] / a[3] - j[1]).abs() < 1e-3);
        assert_eq!(a[2], b[2]);
        // Same camera, two jitters: the motion (cur - prev, both moved by
        // the current jitter) is zero.
        let prev = jitter_matrix(&m, j);
        let (c, p) = (xform(&mj, w), xform(&prev, w));
        assert!((c[0] / c[3] - p[0] / p[3]).abs() < 1e-4 && (c[1] / c[3] - p[1] / p[3]).abs() < 1e-4);
        assert_eq!(jitter_matrix(&m, [0.0; 2]), m);
    }

    #[test]
    fn pt_camera_splits_the_pixel_matrix() {
        let size = [64, 48];
        let cam = crate::rt::reference::PinholeCamera::look_at([3.0, 4.0, -20.0], [10.0, 1.0, 30.0], 55.0, size);
        let pfw = cam.pixel_from_world();
        let (v, p) = view_and_projection(&pfw, size).expect("perspective");
        let un = |a: &[f32; 16]| -> Mat4 { std::array::from_fn(|c| std::array::from_fn(|r| a[c * 4 + r])) };
        let (v, p) = (un(&v), un(&p));
        // Rigid: orthonormal axes; forward toward the target; eye at the origin.
        for i in 0..3 {
            for j in 0..3 {
                let d: f32 = (0..3).map(|k| v[k][i] * v[k][j]).sum();
                assert!((d - if i == j { 1.0 } else { 0.0 }).abs() < 1e-4, "axes {i} {j}: {d}");
            }
        }
        let e = super::super::transform(&v, [3.0, 4.0, -20.0, 1.0]);
        assert!(e[..3].iter().all(|c| c.abs() < 1e-3), "{e:?}");
        let t = super::super::transform(&v, [10.0, 1.0, 30.0, 1.0]);
        assert!(t[2] > 0.0 && t[0].abs() < 1e-3 && t[1].abs() < 1e-3, "{t:?}");
        // A point above the line of sight is up in view space.
        assert!(super::super::transform(&v, [10.0, 9.0, 30.0, 1.0])[1] > 0.0);
        // view_to_clip * world_to_view = NDC from pixels: same pixel back.
        for w in [[0.0f32, 0.0, 10.0, 1.0], [12.0, 5.0, 40.0, 1.0], [-3.0, 2.0, 5.0, 1.0]] {
            let px = super::super::transform(&pfw, w);
            let c = super::super::transform(&p, super::super::transform(&v, w));
            let (x, y) = ((c[0] / c[3] + 1.0) * 0.5 * 64.0, (1.0 - c[1] / c[3]) * 0.5 * 48.0);
            assert!((x - px[0] / px[3]).abs() < 1e-2 && (y - px[1] / px[3]).abs() < 1e-2, "{c:?} vs {px:?}");
            assert!((c[2] / c[3] - px[2] / px[3]).abs() < 1e-4);
        }
    }

    #[test]
    fn eye_is_where_the_screen_matrix_has_no_w() {
        // Camera at (10, 20, 30) looking down -z: w = -(z - 30).
        let ws: Mat4 = [
            [100.0, 0.0, 0.0, 0.0],
            [0.0, 100.0, 0.0, 0.0],
            [2048.0, 2048.0, 1.0, -1.0],
            [-1000.0 - 2048.0 * 30.0, -2000.0 - 2048.0 * 30.0, 5.0, 30.0],
        ];
        let e = eye_of(&ws).unwrap();
        for (a, b) in e.iter().zip([10.0, 20.0, 30.0]) {
            assert!((a - b).abs() < 1e-3, "{e:?}");
        }
    }

    #[test]
    fn grey_even_textures_read_smoother() {
        let grey: Vec<u8> = (0..64).flat_map(|_| [180, 180, 178, 128]).collect();
        let sand: Vec<u8> = (0..64).flat_map(|i| if i % 2 == 0 { [200, 150, 60, 128] } else { [90, 60, 20, 128] }).collect();
        assert!(guess_roughness(&grey) < 0.5, "{}", guess_roughness(&grey));
        assert!(guess_roughness(&sand) > 0.8, "{}", guess_roughness(&sand));
    }

    #[test]
    fn small_copy_keeps_ps2_alpha_opaque() {
        let px: Vec<u8> = (0..16 * 16).flat_map(|_| [10, 20, 30, 0x80]).collect();
        let (w, h, out) = small_copy(16, 16, &px, 8);
        assert_eq!((w, h), (8, 8));
        assert!(out.chunks_exact(4).all(|p| p == [10, 20, 30, 255]));
    }

    /// The prepass drops the triangles the game's own back-face test drops.
    #[test]
    fn the_far_side_is_the_games_back_face() {
        let v = |pos: [f32; 3], f: u8| crate::items::StageVertex { pos, uv: [0; 2], rgbf: [128, 128, 128, f] };
        let mut seen = [0; 2];
        for flip in [1.0f32, -1.0] {
            for turn in 0..24 {
                let (sn, cs) = (turn as f32 * 0.26 + 0.1).sin_cos();
                // A camera at (30, 20, -10) looking along (sn, 0, cs).
                let eye = [30.0f32, 20.0, -10.0];
                let rows = [[cs * 500.0 * flip, 0.0, -sn * 500.0], [0.0, -500.0, 0.0], [0.0, 0.0, 1.0], [sn, 0.0, cs]];
                let rows = rows.map(|r| [r[0], r[1], r[2], -(r[0] * eye[0] + r[1] * eye[1] + r[2] * eye[2])]);
                let ws: Mat4 = std::array::from_fn(|c| std::array::from_fn(|r| rows[r][c]));
                let at = |x: f32, y: f32| [eye[0] + sn * 100.0 + cs * x + sn * y, eye[1] + y, eye[2] + cs * 100.0 - sn * x + cs * y * 0.5];
                for f in [0u8, 1] {
                    let mesh = StageMesh { vertices: vec![v(at(-10.0, -5.0), 2), v(at(12.0, -8.0), 2), v(at(3.0, 15.0), f)], groups: vec![3] };
                    let camera = crate::items::Camera { ws, ..Default::default() };
                    let d = crate::items::StageDraw {
                        part: Default::default(),
                        mesh: MeshKey { addr: 1, generation: 1 },
                        program: StageProgram::PrelitBackFace,
                        camera,
                        lights: Default::default(),
                        alpha: 0x80,
                        clip: false,
                        groups: Vec::new(),
                        target: crate::items::TargetKey { fbp: 0, fbw: 10, psm: 0, zbuf: None },
                    };
                    let p: [[f32; 3]; 3] = std::array::from_fn(|i| mesh.vertices[i].pos);
                    let n = front(cross(sub(p[1], p[0]), sub(p[2], p[0])), &mesh.vertices[2]);
                    let e = sub(eye, p[0]);
                    let far = stage_side(d.program, &ws) * (n[0] * e[0] + n[1] * e[1] + n[2] * e[2]) < 0.0;
                    assert_eq!(far, reference::stage_back_facing(&d, &mesh, 2), "flip {flip} turn {turn} f {f}");
                    seen[far as usize] += 1;
                }
            }
        }
        assert_eq!(seen, [48, 48]);
    }

    #[test]
    fn screen_matrix_takes_the_offset_off() {
        let ws: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [2048.0, 2048.0, 0.0, 1.0]];
        let s = screen_matrix(&ws, [1728.0, 1824.0]);
        assert_eq!(s[3][0], 320.0);
        assert_eq!(s[3][1], 224.0);
    }
}

/// What [`GameRt::volume_shadow`] needs from the last traced frame.
#[derive(Clone, Copy)]
struct VolFrame {
    wfp: Mat4,
    eye: [f32; 3],
    /// Direction to the key light, when it is directional.
    sun: Option<[f32; 3]>,
    size: [u32; 2],
    room: Option<super::relight::AreaLight>,
}

impl VolFrame {
    fn new(wfp: Mat4, eye: [f32; 3], lights: &[RtLight], size: [u32; 2], room: Option<super::relight::AreaLight>) -> Option<Self> {
        let sun = match lights.first().map(|l| l.kind) {
            Some(RtLightKind::Directional { to_light, .. }) => Some(to_light),
            _ => None,
        };
        Some(VolFrame { wfp, eye, sun, size, room })
    }
}

/// `RtFrame` in `rt_common.wgsl`, as the volume pass fills it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuVolFrame {
    world_from_pixel: Mat4,
    prev_pixel_from_world: Mat4,
    camera: [f32; 4],
    size: [f32; 4],
    p0: [f32; 4],
    p1: [f32; 4],
    ambient: [f32; 4],
    counts: [u32; 4],
    extra: [u32; 4],
    lights: [[f32; 8]; super::relight::FRAME_LIGHTS],
    room: super::relight::GpuRoom,
}

/// `SOR_RT_LIGHT_PICK=old`: the level's light from the first model drawn
/// each frame (none when it is unlit), as before.
fn old_light_pick() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_RT_LIGHT_PICK").is_ok_and(|v| v.trim() == "old"))
}

#[cfg(test)]
mod layer_tests {
    use super::{stretch, with_mips, LAYER_MIPS};

    #[test]
    fn small_textures_stretch_smoothly() {
        // A checker of 2 x 2: every step between neighbours is small.
        let c = |v: u8| [v, v, v, 255];
        let src: Vec<u8> = [c(0), c(200), c(200), c(0)].concat();
        let out = stretch(2, 2, &src, 64);
        assert_eq!(out.len(), 64 * 64 * 4);
        assert_eq!((out[0], out[63 * 4]), (0, 200), "the corners keep their colour");
        for y in 0..64 {
            for x in 0..63 {
                let i = (y * 64 + x) * 4;
                assert!(out[i].abs_diff(out[i + 4]) <= 8);
                assert_eq!(out[i + 3], 255);
            }
        }
        let same: Vec<u8> = (0..64u32 * 64 * 4).map(|i| (i * 7 % 251) as u8).collect();
        assert_eq!(stretch(64, 64, &same, 64), same);
        // Not square.
        assert!(stretch(5, 3, &[90; 5 * 3 * 4], 32).iter().all(|&v| v == 90));
    }

    #[test]
    fn mips_average_colours_but_not_strand_directions() {
        let side = 64u32;
        let len: usize = (0..LAYER_MIPS).map(|m| ((side >> m) * (side >> m) * 4) as usize).sum();
        let src: Vec<u8> = (0..side * side).flat_map(|i| [if i % 2 == 0 { 0 } else { 100 }, 7, 9, if i % 2 == 0 { 40 } else { 255 }]).collect();
        let m = with_mips(src.clone(), side, true);
        assert_eq!(m.len(), len);
        assert!(m[(side * side * 4) as usize..].chunks_exact(4).all(|t| t == [50, 7, 9, 40]));
        let m = with_mips(src, side, false);
        assert_eq!(m[(side * side * 4) as usize + 3], 148);
    }
}

#[cfg(test)]
mod quick_tests {
    //! The quick texel loops against the plain ones they replaced: the same
    //! bytes.
    use super::{small_copy, stretch, with_mips, LAYER_MIPS};

    fn plain_with_mips(mut chain: Vec<u8>, side: u32, strands: bool) -> Vec<u8> {
        let (mut n, mut from) = (side as usize, 0);
        chain.reserve(n * n * 4 / 2);
        for _ in 1..LAYER_MIPS {
            let to = chain.len();
            for y in 0..n / 2 {
                for x in 0..n / 2 {
                    let i = from + (y * 2 * n + x * 2) * 4;
                    let at = [i, i + 4, i + n * 4, i + n * 4 + 4];
                    let mut t: [u8; 4] = std::array::from_fn(|c| ((at.iter().map(|&k| chain[k + c] as u32).sum::<u32>() + 2) / 4) as u8);
                    if strands {
                        // One of the directions there are, if half have one.
                        let mut a = at.map(|k| chain[k + 3]);
                        a.sort_unstable();
                        t[3] = if a[1] < 255 { a[0] } else { 255 };
                    }
                    chain.extend_from_slice(&t);
                }
            }
            from = to;
            n /= 2;
        }
        chain
    }

    fn plain_stretch(w: usize, h: usize, src: &[u8], side: u32) -> Vec<u8> {
        let n = side as usize;
        if (w, h) == (n, n) {
            return src.to_vec();
        }
        // Source texels either side of a layer texel's centre, and the second's
        // share out of 256.
        let steps = |len: usize| -> Vec<(usize, usize, u32)> {
            (0..n)
                .map(|i| {
                    let p = (((2 * i + 1) * len * 128) / n) as i64 - 128;
                    let k = p.max(0) as usize;
                    let a = (k >> 8).min(len - 1);
                    (a, (a + 1).min(len - 1), (k & 255) as u32)
                })
                .collect()
        };
        let (xs, ys) = (steps(w), steps(h));
        let row = |y: usize| -> Vec<u32> {
            let r = &src[y * w * 4..(y + 1) * w * 4];
            xs.iter()
                .flat_map(|&(a, b, f)| std::array::from_fn::<u32, 4, _>(|c| r[a * 4 + c] as u32 * (256 - f) + r[b * 4 + c] as u32 * f))
                .collect()
        };
        let mut out = Vec::with_capacity(n * n * 4);
        let mut rows = [(usize::MAX, Vec::new()), (usize::MAX, Vec::new())];
        for &(a, b, f) in &ys {
            for (k, y) in [a, b].into_iter().enumerate() {
                if rows[k].0 != y {
                    if k == 0 && rows[1].0 == y {
                        rows.swap(0, 1);
                    } else {
                        rows[k] = (y, row(y));
                    }
                }
            }
            out.extend(rows[0].1.iter().zip(&rows[1].1).map(|(p, q)| ((p * (256 - f) + q * f + (1 << 15)) >> 16) as u8));
        }
        out
    }

    fn plain_small_copy(w: u32, h: u32, rgba: &[u8], max: u32) -> (u32, u32, Vec<u8>) {
        let ps2_alpha = rgba.chunks_exact(4).all(|p| p[3] <= 0x80);
        let (ow, oh) = (w.clamp(1, max), h.clamp(1, max));
        let (w, h) = (w.max(1) as usize, h.max(1) as usize);
        let mut out = vec![0u8; (ow * oh * 4) as usize];
        for y in 0..oh as usize {
            let (y0, y1) = (y * h / oh as usize, ((y + 1) * h).div_ceil(oh as usize).min(h).max(y * h / oh as usize + 1));
            for x in 0..ow as usize {
                let (x0, x1) = (x * w / ow as usize, ((x + 1) * w).div_ceil(ow as usize).min(w).max(x * w / ow as usize + 1));
                let mut s = [0u32; 4];
                for sy in y0..y1 {
                    for sx in x0..x1 {
                        let i = (sy * w + sx) * 4;
                        for (c, sum) in s.iter_mut().enumerate() {
                            *sum += rgba.get(i + c).copied().unwrap_or(255) as u32;
                        }
                    }
                }
                let k = ((y1 - y0) * (x1 - x0)).max(1) as u32;
                let o = (y * ow as usize + x) * 4;
                for c in 0..4 {
                    let mut v = s[c] / k;
                    if c == 3 && ps2_alpha {
                        v = (v * 2).min(255);
                    }
                    out[o + c] = v as u8;
                }
            }
        }
        (ow, oh, out)
    }

    fn noise(n: usize, seed: u64, top: u8) -> Vec<u8> {
        let mut x = seed | 1;
        (0..n)
            .map(|i| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let v = (x >> 24) as u8;
                if i % 4 == 3 { v.min(top) } else { v }
            })
            .collect()
    }

    #[test]
    fn same_bytes_as_the_plain_loops() {
        for (w, h) in [(1u32, 1u32), (2, 2), (1, 7), (7, 1), (5, 3), (64, 64), (256, 128), (300, 200), (33, 600)] {
            for top in [0x80u8, 255] {
                let s = noise((w * h * 4) as usize, 77 + (w * h) as u64, top);
                for max in [8, 64, 512] {
                    assert_eq!(plain_small_copy(w, h, &s, max), small_copy(w, h, &s, max), "{w}x{h} to {max}");
                }
                let short = &s[..s.len() * 2 / 3 / 4 * 4];
                assert_eq!(plain_small_copy(w, h, short, 64), small_copy(w, h, short, 64), "{w}x{h} short");
                for side in [64u32, 512] {
                    if w > side || h > side {
                        continue;
                    }
                    let a = plain_stretch(w as usize, h as usize, &s, side);
                    assert_eq!(a, stretch(w as usize, h as usize, &s, side), "{w}x{h} to {side}");
                    for strands in [false, true] {
                        assert_eq!(plain_with_mips(a.clone(), side, strands), with_mips(a.clone(), side, strands), "{w}x{h} {strands}");
                    }
                }
            }
        }
    }
}
