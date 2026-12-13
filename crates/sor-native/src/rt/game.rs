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

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};

use super::{
    invert, mul, pixel_from_world, world_from_pixel, AlbedoImage, RtFrameInput, RtInstance, RtLight, RtLightKind, RtMesh, RtQuality, RtScene, RtSettings,
    RtVertex, RtView, MASK_ALL, MASK_SHADOW, PREPASS_NORMAL_FORMAT,
};
use crate::items::{Blend, Mat4, MeshKey, ModelDraw, ModelMesh, ModelProgram, ModelSet, StageMesh, StageSet, TexRef};
use crate::pbr::{flags, MaterialTable, PbrId, PbrMaterial};
use crate::reference;

/// How strongly each traced term changes the picture. `SOR_RT_TUNE` can
/// override them for tuning: `sun=0.6,ao=0.85,...`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuning {
    /// Share of a level pixel's baked light that is the key light (what its
    /// shadow takes away).
    pub sun_share: f32,
    pub ao: f32,
    pub gi: f32,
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
        if let Ok(s) = std::env::var("SOR_RT_TUNE") {
            for kv in s.split(',') {
                let Some((k, v)) = kv.split_once('=') else { continue };
                let Ok(v) = v.trim().parse::<f32>() else { continue };
                match k.trim() {
                    "sun" => t.sun_share = v,
                    "ao" => t.ao = v,
                    "gi" => t.gi = v,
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

/// The frame buffer the scene was drawn into, as the renderer holds it.
pub struct RtTarget<'a> {
    pub color: &'a wgpu::Texture,
    /// The game's depth buffer (`Depth32Float`), needs `COPY_SRC`.
    pub depth: &'a wgpu::Texture,
    /// Size of the frame buffer in GS pixels.
    pub gs_size: [f32; 2],
    /// `ZBUF.PSM` of the depth buffer.
    pub zpsm: u8,
}

/// Counters for the stats line and the tests.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GameRtStats {
    pub frames: u64,
    pub model_draws: u32,
    pub stage_draws: u32,
    pub triangles: u64,
    pub instances: u32,
    pub blas_builds: u32,
    pub lights: u32,
    pub materials: u32,
    /// CPU time of the last frame's work here, ms.
    pub cpu_ms: f32,
}

/// GPU time of each phase (`SOR_RT_GPU_TIMES=1`, needs timestamp queries
/// inside encoders): build, prepass, trace + denoise, copies, composite.
pub const PHASES: [&str; 8] = ["build", "prepass", "trace", "temporal", "atrous", "resolve", "copy", "composite"];
const NPH: usize = PHASES.len();

struct GpuTimes {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: [wgpu::Buffer; 3],
    ready: [std::sync::Arc<std::sync::atomic::AtomicU8>; 3],
    slot: usize,
    period_ns: f32,
    /// Sums (ms) and count since the last report.
    sum: [f64; NPH],
    n: u32,
}

impl GpuTimes {
    const N: u32 = NPH as u32 + 1;

    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        let need = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        if !device.features().contains(need) {
            return None;
        }
        let size = Self::N as u64 * 8;
        let set = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("rt times"),
            ty: wgpu::QueryType::Timestamp,
            count: Self::N,
        });
        let resolve = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rt times resolve"),
            size,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let read = std::array::from_fn(|_| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("rt times read"),
                size,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        Some(GpuTimes {
            set,
            resolve,
            read,
            ready: std::array::from_fn(|_| Default::default()),
            slot: 0,
            period_ns: queue.get_timestamp_period(),
            sum: [0.0; NPH],
            n: 0,
        })
    }

    /// Collects finished read-backs (0 idle, 1 mapping, 2 mapped).
    fn collect(&mut self, device: &wgpu::Device) {
        let _ = device.poll(wgpu::PollType::Poll);
        for i in 0..3 {
            if self.ready[i].load(std::sync::atomic::Ordering::Acquire) != 2 {
                continue;
            }
            if let Ok(data) = self.read[i].slice(..).get_mapped_range() {
                let t: Vec<u64> = data.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap_or([0; 8]))).collect();
                for k in 0..NPH {
                    self.sum[k] += t[k + 1].saturating_sub(t[k]) as f64 * self.period_ns as f64 / 1e6;
                }
                self.n += 1;
            }
            self.read[i].unmap();
            self.ready[i].store(0, std::sync::atomic::Ordering::Release);
        }
    }

    /// After the last timestamp: resolve into a free read-back buffer.
    fn finish(&mut self, enc: &mut wgpu::CommandEncoder) -> Option<usize> {
        let i = (0..3)
            .map(|k| (self.slot + k) % 3)
            .find(|&k| self.ready[k].load(std::sync::atomic::Ordering::Acquire) == 0)?;
        enc.resolve_query_set(&self.set, 0..Self::N, &self.resolve, 0);
        enc.copy_buffer_to_buffer(&self.resolve, 0, &self.read[i], 0, Self::N as u64 * 8);
        self.slot = (i + 1) % 3;
        Some(i)
    }

    /// Call after the encoder was submitted.
    fn map(&mut self, i: usize) {
        let flag = self.ready[i].clone();
        flag.store(1, std::sync::atomic::Ordering::Release);
        self.read[i].slice(..).map_async(wgpu::MapMode::Read, move |r| {
            flag.store(if r.is_ok() { 2 } else { 0 }, std::sync::atomic::Ordering::Release);
        });
    }

    /// Average ms per phase since the last call.
    fn take(&mut self) -> Option<[f32; NPH]> {
        if self.n == 0 {
            return None;
        }
        let out = std::array::from_fn(|k| (self.sum[k] / self.n as f64) as f32);
        self.sum = [0.0; NPH];
        self.n = 0;
        Some(out)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PreVertex {
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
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
    /// 2 roughness, 4 metal, 8 ao), 0, 0.
    maps: [f32; 4],
    _pad: [f32; 40],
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

/// Side of each map layer; pack maps are resampled to it.
const MAP_SIZE: u32 = 256;
/// Most map slots (two array layers each: normal, then roughness/metal/ao).
/// `SOR_RT_MAP_SLOTS` lowers it (tests of slot reuse).
fn map_slots() -> u32 {
    std::env::var("SOR_RT_MAP_SLOTS").ok().and_then(|v| v.parse().ok()).unwrap_or(120u32).clamp(1, 120)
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
    texture: wgpu::Texture,
    bg: wgpu::BindGroup,
    cap: u32,
    full_warned: bool,
}

const PRE_DRAW_STRIDE: u64 = std::mem::size_of::<PreDraw>() as u64;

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
}

const KIND_MODEL: f32 = 0.5;
const KIND_LEVEL: f32 = 1.0;
/// Material keys: a texture is a different material on a level part
/// (prelit) and on a shiny character part.
const KEY_LEVEL: u64 = 0x9e37_79b9_7f4a_7c15;
const KEY_SHINY: u64 = 0xc2b2_ae3d_27d4_eb4f;

/// A level mesh split by texture group, in its own space.
struct StageGeo {
    groups: Vec<StageGroup>,
    vbuf: wgpu::Buffer,
}

struct StageGroup {
    /// Range of the group's prepass vertices in `StageGeo::vbuf`.
    first: u32,
    count: u32,
    /// Static mesh key in the scene (0 = nothing to trace).
    key: u64,
    /// Bounds in the mesh's own space (sky domes are skipped).
    lo: [f32; 3],
    hi: [f32; 3],
}

/// A model mesh's triangle list (cached per mesh).
struct ModelGeo {
    mesh: ModelMesh,
    tris: Vec<[u32; 3]>,
}

/// A texture as the tracer needs it: a small albedo copy and what the
/// texture says about its material.
struct TexInfo {
    w: u32,
    h: u32,
    rgba: Vec<u8>,
    roughness: f32,
    /// Lowest texel alpha (PS2 scale, 0x80 = 1.0): a part whose alpha test
    /// every texel passes is traced as opaque (no any-hit work).
    min_alpha: u8,
}

enum Collected {
    Models(ModelSet),
    Stage(StageSet),
}

struct Targets {
    size: [u32; 2],
    _depth: wgpu::Texture,
    depth_view: wgpu::TextureView,
    _normal: wgpu::Texture,
    normal_view: wgpu::TextureView,
    _info: wgpu::Texture,
    info_view: wgpu::TextureView,
    color_copy: wgpu::Texture,
    color_copy_view: wgpu::TextureView,
    game_depth: wgpu::Texture,
    game_depth_view: wgpu::TextureView,
}

pub struct GameRt {
    device: wgpu::Device,
    queue: wgpu::Queue,
    scene: RtScene,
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
    models: HashMap<MeshKey, ModelGeo>,
    stage_src: HashMap<MeshKey, StageMesh>,
    stages: HashMap<MeshKey, StageGeo>,
    items: Vec<Collected>,
    targets: Option<Targets>,
    color_format: wgpu::TextureFormat,
    pre_pipeline: wgpu::RenderPipeline,
    pre_frame_buf: wgpu::Buffer,
    pre_frame_bg: wgpu::BindGroup,
    pre_draw_buf: wgpu::Buffer,
    pre_draw_bg: wgpu::BindGroup,
    map_layout: wgpu::BindGroupLayout,
    map_sampler: wgpu::Sampler,
    maps: MapStore,
    pre_draw_layout: wgpu::BindGroupLayout,
    model_vbuf: wgpu::Buffer,
    model_ibuf: wgpu::Buffer,
    comp_pipeline: wgpu::RenderPipeline,
    comp_buf: wgpu::Buffer,
    prev_pixel_from_world: Option<Mat4>,
    /// Mesh generation the static scene was built for (area loads bump it).
    generation: Option<u32>,
    reset_history: bool,
    pub stats: GameRtStats,
    times: Option<GpuTimes>,
    /// Read-back buffer the last frame's timestamps went to, mapped after
    /// its submit ([`GameRt::submitted`]).
    times_pending: Option<usize>,
}

fn texture(device: &wgpu::Device, label: &str, size: [u32; 2], format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> (wgpu::Texture, wgpu::TextureView) {
    let t = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size[0].max(1),
            height: size[1].max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let v = t.create_view(&Default::default());
    (t, v)
}

fn buffer(device: &wgpu::Device, label: &str, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size.max(16),
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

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
fn screen_matrix(ws: &Mat4, offset: [f32; 2]) -> Mat4 {
    let mut m = *ws;
    for col in &mut m {
        col[0] -= offset[0] * col[3];
        col[1] -= offset[1] * col[3];
    }
    m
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

impl GameRt {
    /// Whether ray tracing can run on this device.
    pub fn supported(device: &wgpu::Device) -> bool {
        RtScene::supported(device)
    }

    /// `color_format` is the format of the frame buffers it composites into.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, color_format: wgpu::TextureFormat) -> Self {
        let source = format!("{}\n{}", include_str!("../backend/pbr.wgsl"), include_str!("../backend/rt_game.wgsl"));
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rt game"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let uniform = |binding, dynamic| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: None,
            },
            count: None,
        };
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rt pre frame"),
            entries: &[uniform(0, false)],
        });
        let pre_draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rt pre draw"),
            entries: &[uniform(0, true)],
        });
        let map_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rt pre maps"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let map_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("rt pre maps"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let maps = MapStore::new(device, &map_layout, &map_sampler, 1);
        let pre_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rt pre"),
            bind_group_layouts: &[Some(&frame_layout), Some(&pre_draw_layout), Some(&map_layout)],
            immediate_size: 0,
        });
        let pre_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rt prepass"),
            layout: Some(&pre_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_pre"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<PreVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                // The GS keeps the larger Z.
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_pre"),
                compilation_options: Default::default(),
                targets: &[
                    Some(wgpu::ColorTargetState {
                        format: PREPASS_NORMAL_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                    Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                ],
            }),
            multiview_mask: None,
            cache: None,
        });
        let pre_frame_buf = buffer(device, "rt pre frame", std::mem::size_of::<PreFrame>() as u64, wgpu::BufferUsages::UNIFORM);
        let pre_frame_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rt pre frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: pre_frame_buf.as_entire_binding(),
            }],
        });
        let pre_draw_buf = buffer(device, "rt pre draws", PRE_DRAW_STRIDE * 256, wgpu::BufferUsages::UNIFORM);
        let pre_draw_bg = Self::draw_bg(device, &pre_draw_layout, &pre_draw_buf);

        let comp_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rt composite"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_full"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_comp"),
                compilation_options: Default::default(),
                // The target's alpha is the game's (post effects read it).
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let comp_buf = buffer(device, "rt composite", std::mem::size_of::<Comp>() as u64, wgpu::BufferUsages::UNIFORM);
        let debug_view = match std::env::var("SOR_RT_VIEW").as_deref() {
            Ok("vis") | Ok("shadows") => 1,
            Ok("ao") => 2,
            Ok("gi") => 3,
            Ok("refl") => 4,
            Ok("normal") => 5,
            Ok("material") => 6,
            Ok("keep") => 7,
            Ok("match") => 8,
            _ => 0,
        };
        GameRt {
            device: device.clone(),
            queue: queue.clone(),
            scene: RtScene::new(device, queue),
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
            stage_src: HashMap::new(),
            stages: HashMap::new(),
            items: Vec::new(),
            targets: None,
            color_format,
            pre_pipeline,
            pre_frame_buf,
            pre_frame_bg,
            pre_draw_buf,
            pre_draw_bg,
            map_layout,
            map_sampler,
            maps,
            pre_draw_layout,
            model_vbuf: buffer(device, "rt pre model verts", 1 << 16, wgpu::BufferUsages::VERTEX),
            model_ibuf: buffer(device, "rt pre model indices", 1 << 16, wgpu::BufferUsages::INDEX),
            comp_pipeline,
            comp_buf,
            prev_pixel_from_world: None,
            generation: None,
            reset_history: true,
            stats: GameRtStats::default(),
            times: if std::env::var("SOR_RT_GPU_TIMES").is_ok_and(|v| v == "1") {
                GpuTimes::new(device, queue)
            } else {
                None
            },
            times_pending: None,
        }
    }

    fn draw_bg(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, buf: &wgpu::Buffer) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rt pre draw"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: buf,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<PreDraw>() as u64),
                }),
            }],
        })
    }

    fn settings(&self) -> RtSettings {
        let t = &self.tuning;
        let base = RtSettings::preset(self.quality);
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

    /// After the encoder `render` recorded into was submitted: starts the
    /// read-back of its GPU timestamps.
    pub fn submitted(&mut self) {
        if let (Some(t), Some(i)) = (self.times.as_mut(), self.times_pending.take()) {
            t.map(i);
        }
    }

    /// Average GPU ms per phase ([`PHASES`]) since the last call, with
    /// `SOR_RT_GPU_TIMES=1`.
    pub fn gpu_times(&mut self) -> Option<[f32; NPH]> {
        let t = self.times.as_mut()?;
        t.collect(&self.device);
        t.take()
    }

    /// Full style: levels and props cast shadows, no brightness floor,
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
                floor: 0.0,
                gi: (b.gi * 2.0).min(1.0),
                character_shadows: 1.0,
                sun_share: b.sun_share.max(0.75),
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

    /// Sets the preset. Off drops the per-view targets and history.
    pub fn set_quality(&mut self, q: RtQuality) {
        if q == self.quality {
            return;
        }
        self.quality = q;
        if q == RtQuality::Off {
            self.view = None;
            self.targets = None;
            self.items.clear();
        } else {
            let s = self.settings();
            if let Some(v) = self.view.as_mut() {
                v.set_settings(s);
            }
        }
        self.reset_history = true;
    }

    pub fn enabled(&self) -> bool {
        self.quality != RtQuality::Off
    }

    /// A model mesh the renderer received (each once).
    pub fn add_model_mesh(&mut self, key: MeshKey, mesh: &ModelMesh) {
        let tris = reference::strip_indices_continuous(mesh);
        self.models.insert(key, ModelGeo { mesh: mesh.clone(), tris });
    }

    /// A level mesh the renderer received (each once).
    pub fn add_stage_mesh(&mut self, key: MeshKey, mesh: &StageMesh) {
        self.stage_src.insert(key, mesh.clone());
        self.stages.remove(&key);
    }

    /// A texture a native draw used, by its content id (each once).
    pub fn add_texture(&mut self, id: u64, w: u32, h: u32, rgba: &[u8]) {
        if self.textures.contains_key(&id) || rgba.len() < (w * h * 4) as usize {
            return;
        }
        let (sw, sh, small) = small_copy(w, h, rgba, 64);
        let roughness = guess_roughness(&small);
        let min_alpha = rgba[..(w * h * 4) as usize].chunks_exact(4).map(|c| c[3]).min().unwrap_or(0);
        self.textures.insert(
            id,
            TexInfo {
                w: sw,
                h: sh,
                rgba: small,
                roughness,
                min_alpha,
            },
        );
    }

    pub fn has_texture(&self, id: u64) -> bool {
        self.textures.contains_key(&id)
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
        self.maps.frame = self.stats.frames + 1;
        let Ok(info) = self.maps.add(&self.device, &self.queue, &self.map_layout, &self.map_sampler, maps) else { return };
        if info.is_some() && std::env::var_os("SOR_RENDER_STATS").is_some() {
            let kinds: Vec<&str> = maps.iter().map(|m| m.kind).collect();
            eprintln!("ray tracing: texture {id:016x} uses pack maps {}", kinds.join(", "));
        }
        self.maps.by_id.insert(id, info);
        self.maps.own(id);
    }

    /// Texture `variant` (a copy the renderer made of `original`, e.g. the
    /// parallax one) uses `original`'s pack maps.
    pub fn alias_texture_maps(&mut self, variant: u64, original: u64) {
        if let Some(&info) = self.maps.by_id.get(&original) {
            self.maps.by_id.insert(variant, info);
            self.maps.own(variant);
        }
    }

    /// Collects a drawn item (only while enabled). Cameras must already
    /// carry the renderer's view changes and `XYOFFSET`.
    pub fn add_models(&mut self, set: &ModelSet) {
        if self.enabled() {
            self.items.push(Collected::Models(set.clone()));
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
    fn material(&mut self, tex: Option<u64>, level: bool, shiny: bool) -> (PbrId, f32, f32) {
        let Some(id) = tex else { return (PbrId(0), 0.8, 0.0) };
        let key = id ^ if level { KEY_LEVEL } else { 0 } ^ if shiny { KEY_SHINY } else { 0 };
        let info = self.textures.get(&id);
        let mut m = PbrMaterial {
            roughness: info.map_or(0.8, |t| t.roughness),
            ..PbrMaterial::default()
        };
        // A texture pack's maps: their averages for the traced hits (the
        // prepass reads them per pixel).
        if let Some(Some(mi)) = self.maps.by_id.get(&id) {
            if mi.bits & 2 != 0 {
                m.roughness = mi.roughness;
            }
            if mi.bits & 4 != 0 {
                m.metallic = mi.metallic;
            }
        }
        if shiny {
            m.roughness = m.roughness.min(0.3);
            m.metallic = 0.85;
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
        self.scene.set_material(pid, &m, albedo);
        self.scene_materials.insert(key, pid);
        (pid, m.roughness, m.metallic)
    }

    fn ensure_targets(&mut self, size: [u32; 2]) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let d = &self.device;
        use wgpu::TextureUsages as U;
        let (depth, depth_view) = texture(
            d,
            "rt pre depth",
            size,
            wgpu::TextureFormat::Depth32Float,
            U::RENDER_ATTACHMENT | U::TEXTURE_BINDING,
        );
        let (normal, normal_view) = texture(d, "rt pre normal", size, PREPASS_NORMAL_FORMAT, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING);
        let (info, info_view) = texture(
            d,
            "rt pre info",
            size,
            wgpu::TextureFormat::Rgba8Unorm,
            U::RENDER_ATTACHMENT | U::TEXTURE_BINDING,
        );
        let (color_copy, color_copy_view) = texture(d, "rt scene colour", size, self.color_format, U::COPY_DST | U::TEXTURE_BINDING);
        let (game_depth, game_depth_view) = texture(d, "rt game depth", size, wgpu::TextureFormat::Depth32Float, U::COPY_DST | U::TEXTURE_BINDING);
        self.targets = Some(Targets {
            size,
            _depth: depth,
            depth_view,
            _normal: normal,
            normal_view,
            _info: info,
            info_view,
            color_copy,
            color_copy_view,
            game_depth,
            game_depth_view,
        });
        match self.view.as_mut() {
            Some(v) => v.resize(size),
            None => self.view = Some(RtView::new(&self.device, &self.queue, size, self.settings())),
        }
        self.reset_history = true;
    }

    /// Splits a level mesh by texture group and uploads its prepass copy;
    /// the static meshes go to the scene.
    fn stage_geo(&mut self, key: MeshKey) -> bool {
        if self.stages.contains_key(&key) {
            return true;
        }
        let Some(mesh) = self.stage_src.get(&key) else { return false };
        let strip = reference::stage_strip(mesh);
        let mut pre: Vec<PreVertex> = Vec::new();
        let mut groups = Vec::with_capacity(mesh.groups.len());
        for g in 0..mesh.groups.len() as u32 {
            let first = pre.len() as u32;
            let mut verts: Vec<RtVertex> = Vec::new();
            let mut lo = [f32::MAX; 3];
            let mut hi = [f32::MIN; 3];
            for &(_, i) in strip.iter().filter(|(gg, _)| *gg == g) {
                let vs = [&mesh.vertices[i as usize - 2], &mesh.vertices[i as usize - 1], &mesh.vertices[i as usize]];
                let n = normalize(cross(sub(vs[1].pos, vs[0].pos), sub(vs[2].pos, vs[0].pos)));
                for v in vs {
                    let uv = [v.uv[0] as f32 / 4096.0, v.uv[1] as f32 / 4096.0];
                    // Baked light: 0x80 = 1.0 on the PS2.
                    let c = |x: u8| ((x as u32 * 2).min(255)) as u8;
                    verts.push(RtVertex::new(v.pos, n, uv, [c(v.rgbf[0]), c(v.rgbf[1]), c(v.rgbf[2]), 255]));
                    pre.push(PreVertex { pos: v.pos, normal: n, uv });
                    for k in 0..3 {
                        lo[k] = lo[k].min(v.pos[k]);
                        hi[k] = hi[k].max(v.pos[k]);
                    }
                }
            }
            let count = pre.len() as u32 - first;
            let skey = if count >= 3 { hash64(&[mesh_word(key), g as u64, 0x5747]) } else { 0 };
            if skey != 0 {
                let indices: Vec<u32> = (0..verts.len() as u32).collect();
                if std::env::var("SOR_RT_DEBUG").as_deref() == Ok("2") {
                    eprintln!("rt debug2: level {:#x} group {g}: {}", mesh_word(key), tri_report(&|i| verts[i as usize].pos, &indices, 2000.0));
                }
                self.scene.add_static(
                    skey,
                    &RtMesh {
                        vertices: &verts,
                        indices: &indices,
                        opaque: true,
                    },
                );
            }
            groups.push(StageGroup {
                first,
                count,
                key: skey,
                lo,
                hi,
            });
        }
        let vbuf = buffer(
            &self.device,
            "rt pre level",
            (pre.len().max(1) * std::mem::size_of::<PreVertex>()) as u64,
            wgpu::BufferUsages::VERTEX,
        );
        if !pre.is_empty() {
            self.queue.write_buffer(&vbuf, 0, bytemuck::cast_slice(&pre));
        }
        self.stages.insert(key, StageGeo { groups, vbuf });
        true
    }

    /// Runs this frame's ray tracing over the collected items and
    /// composites it into `target`. Returns false (and draws nothing) when
    /// there was nothing to trace.
    pub fn render(&mut self, enc: &mut wgpu::CommandEncoder, target: &RtTarget) -> bool {
        let items = std::mem::take(&mut self.items);
        if !self.enabled() || items.is_empty() {
            return false;
        }
        let t0 = std::time::Instant::now();
        let ext = target.color.size();
        let size = [ext.width, ext.height];
        if target.depth.size() != ext {
            return false;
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
            _ => return false,
        };
        let screen = screen_matrix(&camera.ws, camera.offset);
        let texels = [size[0] as f32 / target.gs_size[0].max(1.0), size[1] as f32 / target.gs_size[1].max(1.0)];
        let dscale = reference::depth_scale(target.zpsm);
        let pfw = pixel_from_world(&screen, texels, dscale);
        let Some(wfp) = world_from_pixel(&screen, texels, dscale) else { return false };
        let Some(screen_inv) = invert(&screen) else { return false };
        let eye = eye_of(&screen).unwrap_or([0.0; 3]);

        // Lights: the characters' three directional lights and ambient.
        let mut lights: Vec<RtLight> = Vec::new();
        let mut ambient = [0.5f32; 3];
        let lit = first_model.filter(|d| !matches!(d.program, ModelProgram::Unlit | ModelProgram::LightMap | ModelProgram::LightMapClipped));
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
        // Brightest light first: it gets the level's shadow.
        lights.sort_by(|a, b| {
            let s = |l: &RtLight| l.color[0] + l.color[1] + l.color[2];
            s(b).total_cmp(&s(a))
        });

        // Area loads give meshes a new generation: the static scene starts
        // again.
        let gen = items.iter().find_map(|c| match c {
            Collected::Stage(s) => s.draws.first().map(|d| d.mesh.generation),
            Collected::Models(s) => s.draws.first().map(|d| d.mesh.generation),
        });
        if gen.is_some() && gen != self.generation {
            if self.generation.is_some() {
                self.scene.clear();
                self.stages.clear();
                self.reset_history = true;
            }
            self.generation = gen;
        }

        self.ensure_targets(size);

        // Geometry: scene instances and prepass draws.
        let identity: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let mut draws: Vec<PreDraw> = Vec::new();
        // (draw slot, stage mesh, group) and (draw slot, first index, count).
        let mut stage_calls: Vec<(u32, MeshKey, usize)> = Vec::new();
        let mut model_calls: Vec<(u32, u32, u32)> = Vec::new();
        let mut model_verts: Vec<PreVertex> = Vec::new();
        let mut model_idx: Vec<u32> = Vec::new();
        let mut st = GameRtStats {
            frames: self.stats.frames + 1,
            lights: lights.len() as u32,
            ..Default::default()
        };
        self.maps.frame = st.frames;
        let debug2 = std::env::var("SOR_RT_DEBUG").as_deref() == Ok("2");
        for c in &items {
            match c {
                Collected::Models(set) => {
                    // Only skinned models (characters, animals) cast shadow
                    // rays: rigid props (gates, doors, ceilings drawn as
                    // models) would black out characters indoors, as the
                    // game's character light ignores them.
                    let casts = self.tuning.prop_shadows || set.draws.iter().any(|d| d.joints.len() > 1);
                    let model_mask = if casts { MASK_ALL } else { MASK_ALL & !MASK_SHADOW };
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
                        let opaque_blend = matches!(d.material.blend, Blend::Opaque);
                        let Some(geo) = self.models.get(&d.mesh) else { continue };
                        if geo.tris.is_empty() {
                            continue;
                        }
                        let (rv, pv) = skin_model(d, geo);
                        if std::env::var_os("SOR_RT_DEBUG").is_some() && st.model_draws == 0 {
                            let mut lo = [f32::MAX; 3];
                            let mut hi = [f32::MIN; 3];
                            for v in &rv {
                                for k in 0..3 {
                                    lo[k] = lo[k].min(v.pos[k]);
                                    hi[k] = hi[k].max(v.pos[k]);
                                }
                            }
                            eprintln!("rt debug: first model part {:?}..{:?}, eye {:?}, lights {:?}", lo, hi, eye, lights);
                        }
                        let indices: Vec<u32> = geo.tris.iter().flatten().copied().collect();
                        if debug2 && st.frames % 60 == 1 {
                            eprintln!("rt debug2: model {:#x} part {}: {}", mesh_word(d.mesh), d.part.part, tri_report(&|i| rv[i as usize].pos, &indices, 150.0));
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
                        if opaque_blend {
                            let key = hash64(&[d.part.instance as u64, d.part.part as u64, mesh_word(d.mesh), 0x4d4f]);
                            self.scene.set_dynamic(
                                key,
                                &RtMesh {
                                    vertices: &rv,
                                    indices: &indices,
                                    opaque: self.tuning.force_opaque || cutout_free,
                                },
                            );
                            self.scene.add_instance(RtInstance {
                                mask: model_mask,
                                ..RtInstance::new(key, pid)
                            });
                        }
                        if opaque_blend && d.program != ModelProgram::Unlit {
                            let base = model_verts.len() as u32;
                            let first = model_idx.len() as u32;
                            model_verts.extend_from_slice(&pv);
                            model_idx.extend(indices.iter().map(|i| i + base));
                            model_calls.push((draws.len() as u32, first, indices.len() as u32));
                            draws.push(PreDraw {
                                model: identity,
                                params: [rough, metal, KIND_MODEL, is_shiny as u32 as f32],
                                maps: self.maps.params(tex),
                                _pad: [0.0; 40],
                            });
                        }
                        st.model_draws += 1;
                        st.triangles += ntris;
                    }
                }
                Collected::Stage(set) => {
                    for d in &set.draws {
                        if !self.stage_geo(d.mesh) {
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
                        let ngroups = self.stages[&d.mesh].groups.len();
                        let eye_local = invert(&model).map(|inv| {
                            let e = xform(&inv, [eye[0], eye[1], eye[2], 1.0]);
                            [e[0] / e[3], e[1] / e[3], e[2] / e[3]]
                        });
                        for g in 0..ngroups.min(d.groups.len()) {
                            let grp = &self.stages[&d.mesh].groups[g];
                            let (skey, count) = (grp.key, grp.count);
                            let m = d.groups[g];
                            if skey == 0 || count == 0 {
                                continue;
                            }
                            // A sky dome: big, and around the eye in all
                            // three directions (a floor or wall is not).
                            let inside = eye_local.is_some_and(|e| (0..3).all(|k| e[k] > grp.lo[k] && e[k] < grp.hi[k]));
                            let span = (0..3).map(|k| grp.hi[k] - grp.lo[k]).fold(f32::MAX, f32::min);
                            if std::env::var_os("SOR_RT_DEBUG").is_some() && st.frames % 60 == 1 {
                                eprintln!(
                                    "rt debug: level {:#x} group {g}: {:?}..{:?} eye {:?} inside {inside}",
                                    d.mesh.addr, grp.lo, grp.hi, eye_local
                                );
                            }
                            if inside && span > self.tuning.sky_span {
                                continue;
                            }
                            let tex = match m.texture {
                                Some(TexRef::Native(id)) => Some(id),
                                // Not drawn by the GS this frame.
                                _ => continue,
                            };
                            if !matches!(m.blend, Blend::Opaque) || m.alpha_fail {
                                continue;
                            }
                            let (pid, rough, metal) = self.material(tex, true, false);
                            let mask = if self.tuning.level_shadows { MASK_ALL } else { MASK_ALL & !MASK_SHADOW };
                            self.scene.add_instance(RtInstance {
                                transform,
                                mask,
                                ..RtInstance::new(skey, pid)
                            });
                            stage_calls.push((draws.len() as u32, d.mesh, g));
                            draws.push(PreDraw {
                                model,
                                params: [rough, metal, KIND_LEVEL, 0.0],
                                maps: self.maps.params(tex),
                                _pad: [0.0; 40],
                            });
                            st.triangles += count as u64 / 3;
                        }
                        st.stage_draws += 1;
                    }
                }
            }
        }
        if draws.is_empty() {
            return false;
        }

        // Uploads.
        self.queue.write_buffer(
            &self.pre_frame_buf,
            0,
            bytemuck::bytes_of(&PreFrame {
                pixel_from_world: pfw,
                size: [size[0] as f32, size[1] as f32, 0.0, 0.0],
                eye: [eye[0], eye[1], eye[2], 1.0],
                key_light: match lights.first().map(|l| l.kind) {
                    Some(RtLightKind::Directional { to_light, .. }) => [to_light[0], to_light[1], to_light[2], 1.0],
                    _ => [0.0; 4],
                },
            }),
        );
        let need = draws.len() as u64 * PRE_DRAW_STRIDE;
        if need > self.pre_draw_buf.size() {
            self.pre_draw_buf = buffer(&self.device, "rt pre draws", need.next_power_of_two(), wgpu::BufferUsages::UNIFORM);
            self.pre_draw_bg = Self::draw_bg(&self.device, &self.pre_draw_layout, &self.pre_draw_buf);
        }
        self.queue.write_buffer(&self.pre_draw_buf, 0, bytemuck::cast_slice(&draws));
        if !model_verts.is_empty() {
            let vb = (model_verts.len() * std::mem::size_of::<PreVertex>()) as u64;
            if vb > self.model_vbuf.size() {
                self.model_vbuf = buffer(&self.device, "rt pre model verts", vb.next_power_of_two(), wgpu::BufferUsages::VERTEX);
            }
            let ib = (model_idx.len() * 4) as u64;
            if ib > self.model_ibuf.size() {
                self.model_ibuf = buffer(&self.device, "rt pre model indices", ib.next_power_of_two(), wgpu::BufferUsages::INDEX);
            }
            self.queue.write_buffer(&self.model_vbuf, 0, bytemuck::cast_slice(&model_verts));
            self.queue.write_buffer(&self.model_ibuf, 0, bytemuck::cast_slice(&model_idx));
        }

        if let Some(t) = self.times.as_mut() {
            t.collect(&self.device);
            enc.write_timestamp(&t.set, 0);
        }
        // 1. Acceleration structures.
        self.scene.build(enc);
        if let Some(t) = self.times.as_ref() {
            enc.write_timestamp(&t.set, 1);
        }
        let sst = self.scene.stats();
        st.instances = sst.instances;
        st.blas_builds = sst.blas_builds;
        st.materials = self.materials.len() as u32;

        let tg = self.targets.as_ref().expect("made above");
        // 2. Prepass.
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rt prepass"),
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment {
                        view: &tg.normal_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.0,
                                g: 0.0,
                                b: 1.0,
                                a: 0.0,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &tg.info_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &tg.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pre_pipeline);
            pass.set_bind_group(0, &self.pre_frame_bg, &[]);
            pass.set_bind_group(2, &self.maps.bg, &[]);
            for &(slot, key, g) in &stage_calls {
                let geo = &self.stages[&key];
                let grp = &geo.groups[g];
                pass.set_bind_group(1, &self.pre_draw_bg, &[(slot as u64 * PRE_DRAW_STRIDE) as u32]);
                pass.set_vertex_buffer(0, geo.vbuf.slice(..));
                pass.draw(grp.first..grp.first + grp.count, 0..1);
            }
            if !model_calls.is_empty() {
                pass.set_vertex_buffer(0, self.model_vbuf.slice(..));
                pass.set_index_buffer(self.model_ibuf.slice(..), wgpu::IndexFormat::Uint32);
                for &(slot, first, count) in &model_calls {
                    pass.set_bind_group(1, &self.pre_draw_bg, &[(slot as u64 * PRE_DRAW_STRIDE) as u32]);
                    pass.draw_indexed(first..first + count, 0, 0..1);
                }
            }
        }

        if let Some(t) = self.times.as_ref() {
            enc.write_timestamp(&t.set, 2);
        }
        // 3. Trace and denoise.
        let reset = std::mem::take(&mut self.reset_history);
        let prev = self.prev_pixel_from_world.unwrap_or(pfw);
        let view = self.view.as_mut().expect("made with the targets");
        view.render_stamped(
            enc,
            &self.scene,
            &RtFrameInput {
                depth: &tg.depth_view,
                normal_rough: &tg.normal_view,
                motion: None,
                world_from_pixel: wfp,
                prev_pixel_from_world: prev,
                camera_position: eye,
                depth_clear: 0.0,
                motion_scale: 1.0,
                lights: &lights,
                ambient,
                reset_history: reset,
            },
            self.times.as_ref().map(|t| (&t.set, 3)),
        );
        self.prev_pixel_from_world = Some(pfw);

        if let Some(t) = self.times.as_ref() {
            enc.write_timestamp(&t.set, 6);
        }
        // 4. Composite onto the game's picture.
        let copy = |enc: &mut wgpu::CommandEncoder, src: &wgpu::Texture, dst: &wgpu::Texture| {
            enc.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: src,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyTextureInfo {
                    texture: dst,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                ext,
            );
        };
        copy(enc, target.color, &tg.color_copy);
        copy(enc, target.depth, &tg.game_depth);
        if let Some(t) = self.times.as_ref() {
            enc.write_timestamp(&t.set, 7);
        }
        let s = view.settings();
        let mut flags = 0u32;
        for (on, bit) in [(s.shadows, 1u32), (s.ao, 2), (s.gi, 4), (s.reflections, 8)] {
            if on {
                flags |= bit;
            }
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
            ambient: [ambient[0], ambient[1], ambient[2], 0.0],
            light_dir,
            light_col,
            tune0: [tu.sun_share, tu.ao, tu.gi, tu.highlights],
            tune1: [tu.reflections, tu.metal_darken, tu.character_shadows, tu.floor],
        };
        self.queue.write_buffer(&self.comp_buf, 0, bytemuck::bytes_of(&comp));
        let out = view.outputs();
        let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rt composite"),
            layout: &self.comp_pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.comp_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&tg.color_copy_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&tg.game_depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&tg.depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&tg.normal_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&tg.info_view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(out.visibility),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(out.irradiance),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(out.reflection),
                },
            ],
        });
        let color_view = target.color.create_view(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rt composite"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.comp_pipeline);
            pass.set_bind_group(0, &bg, &[]);
            pass.draw(0..3, 0..1);
        }
        if let Some(t) = self.times.as_mut() {
            enc.write_timestamp(&t.set, 8);
            self.times_pending = t.finish(enc);
        }
        st.cpu_ms = t0.elapsed().as_secs_f32() * 1000.0;
        self.stats = st;
        true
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
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, cap: u32) -> Self {
        let (texture, bg) = Self::make(device, layout, sampler, cap);
        MapStore { by_id: HashMap::new(), layers: Vec::new(), owners: Vec::new(), last_used: Vec::new(), frame: 0, texture, bg, cap, full_warned: false }
    }

    fn make(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, cap: u32) -> (wgpu::Texture, wgpu::BindGroup) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rt pack maps"),
            size: wgpu::Extent3d { width: MAP_SIZE, height: MAP_SIZE, depth_or_array_layers: cap * 2 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rt pack maps"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        });
        (texture, bg)
    }

    fn upload(&self, queue: &wgpu::Queue, layer: u32, data: &[u8]) {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: 0, y: 0, z: layer },
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(MAP_SIZE * 4), rows_per_image: Some(MAP_SIZE) },
            wgpu::Extent3d { width: MAP_SIZE, height: MAP_SIZE, depth_or_array_layers: 1 },
        );
    }

    /// Resamples `maps` into a slot: Ok(None) when there is nothing usable,
    /// Err(()) when every slot is in use this frame (try again later).
    fn add(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, maps: &[PackMap]) -> Result<Option<MapInfo>, ()> {
        let find = |k: &str| maps.iter().find(|m| m.kind == k && m.width > 0 && m.height > 0 && m.texels.len() >= (m.width * m.height) as usize);
        let (normal, rough, metal, ao) = (find("normal"), find("roughness"), find("metal"), find("ao"));
        let bits = normal.is_some() as u32 | (rough.is_some() as u32) << 1 | (metal.is_some() as u32) << 2 | (ao.is_some() as u32) << 3;
        if bits == 0 {
            return Ok(None);
        }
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
                return Err(());
            }
            slot = k as u32;
            for id in std::mem::take(&mut self.owners[k]) {
                self.by_id.remove(&id);
            }
        }
        let n = (MAP_SIZE * MAP_SIZE) as usize;
        // Red channel at a resampled texel (nearest; maps are smooth).
        let at = |m: &PackMap, i: usize| -> u32 {
            let (x, y) = ((i as u32 % MAP_SIZE) as u64, (i as u32 / MAP_SIZE) as u64);
            let sx = (x * m.width as u64 / MAP_SIZE as u64) as u32;
            let sy = (y * m.height as u64 / MAP_SIZE as u64) as u32;
            m.texels[(sy * m.width + sx) as usize]
        };
        let mut a = vec![0u8; n * 4];
        let mut b = vec![0u8; n * 4];
        let (mut rs, mut ms) = (0u64, 0u64);
        for i in 0..n {
            let nt = normal.map_or(0x00ff_8080, |m| at(m, i));
            a[i * 4..i * 4 + 4].copy_from_slice(&[nt as u8, (nt >> 8) as u8, (nt >> 16) as u8, 255]);
            let r = rough.map_or(204, |m| at(m, i) as u8);
            let me = metal.map_or(0, |m| at(m, i) as u8);
            let o = ao.map_or(255, |m| at(m, i) as u8);
            rs += r as u64;
            ms += me as u64;
            b[i * 4..i * 4 + 4].copy_from_slice(&[r, me, o, 255]);
        }
        if !reuse && slot >= self.cap {
            let cap = (self.cap * 2).max(8).min(max);
            let (t, bg) = Self::make(device, layout, sampler, cap);
            self.texture = t;
            self.bg = bg;
            self.cap = cap;
            for (k, [la, lb]) in self.layers.iter().enumerate() {
                self.upload(queue, k as u32 * 2, la);
                self.upload(queue, k as u32 * 2 + 1, lb);
            }
        }
        self.upload(queue, slot * 2, &a);
        self.upload(queue, slot * 2 + 1, &b);
        if reuse {
            self.layers[slot as usize] = [a, b];
            self.last_used[slot as usize] = self.frame;
        } else {
            self.layers.push([a, b]);
            self.owners.push(Vec::new());
            self.last_used.push(self.frame);
        }
        Ok(Some(MapInfo { slot, bits, roughness: rs as f32 / (n as f32 * 255.0), metallic: ms as f32 / (n as f32 * 255.0) }))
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
    fn params(&mut self, tex: Option<u64>) -> [f32; 4] {
        match tex.and_then(|t| self.by_id.get(&t).copied().flatten()) {
            Some(mi) => {
                self.last_used[mi.slot as usize] = self.frame;
                [mi.slot as f32, mi.bits as f32, 0.0, 0.0]
            }
            None => [-1.0, 0.0, 0.0, 0.0],
        }
    }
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
        });
    }
    (rv, pv)
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn screen_matrix_takes_the_offset_off() {
        let ws: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [2048.0, 2048.0, 0.0, 1.0]];
        let s = screen_matrix(&ws, [1728.0, 1824.0]);
        assert_eq!(s[3][0], 320.0);
        assert_eq!(s[3][1], 224.0);
    }
}
