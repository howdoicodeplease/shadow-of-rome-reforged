//! Path-traced lighting: the opt-in replacement for the hybrid relighting
//! ([`super::RtView`]), shaped for NVIDIA DLSS Ray Reconstruction.
//!
//! Where the hybrid path keeps the PS2's baked look and only takes light
//! away or adds highlights, this computes the light itself:
//!
//! - **direct light** with ReSTIR DI (`pt_di.wgsl`): per pixel a reservoir
//!   over the whole light list (a storage buffer, any number of lights:
//!   the characters' directional lights and every stage point light),
//!   reused from last frame along the motion vectors and from a few
//!   neighbours, then one shadow ray for the chosen light against all
//!   geometry;
//! - **indirect diffuse** with ReSTIR GI (`pt_gi.wgsl`): one cosine bounce
//!   per pixel shaded with next-event estimation (a light sample and its
//!   shadow ray) times the hit's albedo, the sky on a miss, and last
//!   frame's lit picture at the hit for further bounces; reservoirs reused
//!   in time and space with the solid-angle Jacobian and a visibility ray;
//! - **indirect specular** (`pt_spec.wgsl`): a GGX ray from the visible-
//!   normal distribution for surfaces up to a roughness threshold, shaded
//!   the same way; metals use their albedo as F0;
//! - an optional **baked fill**: albedo times the PS2's baked vertex light
//!   times [`PtSettings::fill`], since the levels' real lighting lives in
//!   their vertex colours and they carry few light sources.
//!
//! Outputs ([`PtViewOutputs`], render resolution) are what DLSS RR takes:
//! the noisy HDR colour plus noise-free guides (diffuse albedo, specular
//! albedo, world normal + roughness, linear depth; the prepass supplies
//! hardware depth and motion vectors). Without RR the fallback denoiser
//! (`pt_denoise.wgsl`, SVGF-style on the demodulated signals) makes
//! [`PtView::final_image`]; with RR, hand its result to
//! [`PtView::accept_denoised`] instead (it also feeds the next frame's
//! further bounces).
//!
//! Conventions (see `pt_common.wgsl`): linear light; the game's display-
//! referred colours are decoded with a 2.2 power; a light's colour is the
//! radiance a white Lambertian surface facing it reflects.

use bytemuck::{Pod, Zeroable};

use super::light_grid::LightGrid;
use super::gpu::{uniform, Bind, Buffer, BufferUsage, Format, Image, ImageDesc, ImageUsage, Pipeline, Res, RtGpu};
use super::{RtLight, RtLightKind, RtScene};
use crate::items::Mat4;

/// The path tracer's knobs. [`PtSettings::from_env`] applies `SOR_RT_TUNE`
/// overrides (keys in brackets).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PtSettings {
    /// Diffuse and specular paths per pixel per frame, 1..=4 (`ptsamples`).
    pub samples: u32,
    /// Diffuse bounces per path, 1 or 2 (`ptbounces`). With 1, light from
    /// further away comes from last frame's picture where the bounce hit
    /// something on screen (`multi_bounce`), else from the sky with a fixed
    /// openness guess; 2 traces one more bounce there.
    pub bounces: u32,
    /// Reservoir reuse across frames and neighbours (`restir`). Off: plain
    /// per-frame RIS and Monte Carlo.
    pub restir: bool,
    /// Neighbours merged per pixel in the spatial reuse (`ptnb`).
    pub spatial_neighbours: u32,
    /// Spatial reuse radius, render pixels (`ptradius`).
    pub spatial_radius: f32,
    /// Point-light candidates per pixel per frame (`ptlights`; directional
    /// lights are always weighed). With no more point lights than this,
    /// every one is weighed exactly.
    pub max_lights_per_pixel: u32,
    /// Temporal M cap of the direct-light reservoirs, frames (`ptdihist`).
    pub di_history: f32,
    /// Temporal M cap of the bounce-light reservoirs, frames (`ptgihist`).
    pub gi_history: f32,
    /// Share of the PS2's baked vertex light added as diffuse light on level
    /// geometry, 0..=1 (`fill`).
    pub fill: f32,
    /// Exposure before the tone curve (`exposure`).
    pub exposure: f32,
    /// Sky colour (display-referred, like the game's colours); `None`: the
    /// game's ambient colour (`skyr`, `skyg`, `skyb`).
    pub sky_color: Option<[f32; 3]>,
    /// Sky radiance scale (`sky`).
    pub sky_intensity: f32,
    /// Roughest surface that gets a traced specular ray (`ptspec`).
    pub spec_max_roughness: f32,
    /// Feed last frame's picture in at bounce hits (`ptmb`).
    pub multi_bounce: bool,
    /// Run the fallback denoiser (`ptdenoise`). Off: the final image is the
    /// noisy colour.
    pub denoise: bool,
    /// Longest denoiser history, frames (`pthist`).
    pub history: f32,
    /// Brightest single bounce sample kept, luminance (`ptclamp`).
    pub firefly_clamp: f32,
    /// Longest ray, world units.
    pub max_distance: f32,
    /// Constant ray-origin offset, world units (`ptbias`; a distance-
    /// proportional part is added).
    pub bias: f32,
    /// Radiance cache (`ptsharc`; also needs [`sharc_on`], the F1 row).
    pub sharc: bool,
    /// Blue-noise sampling (`ptblue`; also needs [`blue_noise_on`]).
    pub blue_noise: bool,
    /// Reflection path reuse (`ptspecreuse`; also needs [`spec_reuse_on`]).
    pub spec_reuse: bool,
    /// Skin subsurface scattering radius scale (`ptsss`; 0 off); the
    /// F1 row ([`skin_sss`]) scales it again.
    pub skin_sss: f32,
}

impl Default for PtSettings {
    fn default() -> Self {
        PtSettings {
            samples: 1,
            bounces: 1,
            restir: true,
            spatial_neighbours: 4,
            spatial_radius: 16.0,
            max_lights_per_pixel: 8,
            di_history: 20.0,
            gi_history: 30.0,
            fill: 0.4,
            exposure: 1.0,
            sky_color: None,
            sky_intensity: 1.0,
            spec_max_roughness: 0.6,
            multi_bounce: true,
            denoise: true,
            sharc: true,
            blue_noise: true,
            spec_reuse: true,
            skin_sss: 1.0,
            history: 32.0,
            firefly_clamp: 16.0,
            max_distance: 20_000.0,
            bias: 2.0,
        }
    }
}

impl PtSettings {
    /// `base` with the `SOR_RT_TUNE` overrides of the keys above.
    pub fn from_env(base: PtSettings) -> Self {
        match sor_fast::env::var("SOR_RT_TUNE") {
            Ok(s) => base.with_tune(&s),
            Err(_) => base,
        }
    }

    /// `base` with `key=value,...` overrides (the `SOR_RT_TUNE` syntax;
    /// unknown keys are ignored).
    pub fn with_tune(mut self, s: &str) -> Self {
        for kv in s.split(',') {
            let Some((k, v)) = kv.split_once('=') else { continue };
            let Ok(v) = v.trim().parse::<f32>() else { continue };
            let sky = |t: &mut PtSettings, i: usize| {
                let mut c = t.sky_color.unwrap_or([0.5; 3]);
                c[i] = v;
                t.sky_color = Some(c);
            };
            match k.trim() {
                "ptsamples" => self.samples = (v as u32).clamp(1, 4),
                "ptbounces" => self.bounces = (v as u32).clamp(1, 2),
                "restir" => self.restir = v != 0.0,
                "ptnb" => self.spatial_neighbours = (v as u32).min(16),
                "ptradius" => self.spatial_radius = v.max(1.0),
                "ptlights" => self.max_lights_per_pixel = (v as u32).clamp(1, 64),
                "ptdihist" => self.di_history = v.max(1.0),
                "ptgihist" => self.gi_history = v.max(1.0),
                "fill" => self.fill = v.clamp(0.0, 1.0),
                "exposure" => self.exposure = v.max(0.0),
                "sky" => self.sky_intensity = v.max(0.0),
                "skyr" => sky(&mut self, 0),
                "skyg" => sky(&mut self, 1),
                "skyb" => sky(&mut self, 2),
                "ptspec" => self.spec_max_roughness = v.clamp(0.0, 1.0),
                "ptmb" => self.multi_bounce = v != 0.0,
                "ptdenoise" => self.denoise = v != 0.0,
                "ptsharc" => self.sharc = v != 0.0,
                "ptblue" => self.blue_noise = v != 0.0,
                "ptspecreuse" => self.spec_reuse = v != 0.0,
                "ptsss" => self.skin_sss = v.max(0.0),
                "pthist" => self.history = v.max(1.0),
                "ptclamp" => self.firefly_clamp = v.max(0.01),
                "ptbias" => self.bias = v.max(0.0),
                _ => {}
            }
        }
        self
    }

    /// Rays per pixel per frame at most: the direct light's shadow ray, per
    /// path the bounce ray and its hit's shadow ray (two more with a second
    /// bounce), the specular ray and its hit's shadow ray, and a
    /// visibility ray per spatial GI neighbour.
    pub fn rays_per_pixel(&self) -> f32 {
        let per_path = if self.bounces >= 2 { 4.0 } else { 2.0 };
        let spatial = if self.restir { self.spatial_neighbours as f32 } else { 0.0 };
        1.0 + self.samples as f32 * (per_path + 2.0) + spatial
    }
}

/// Display-referred colour to linear (the path tracer's decoding).
pub fn linear(c: [f32; 3]) -> [f32; 3] {
    c.map(|x| x.max(0.0).powf(2.2))
}

/// This frame's inputs for one view.
pub struct PtFrameInput<'a> {
    /// `Depth32Float`, the prepass's (the GS convention: larger is nearer,
    /// `depth_clear` where nothing was drawn).
    pub depth: Image,
    /// [`super::PREPASS_NORMAL_FORMAT`]: oct normal, roughness, metal.
    pub normal_rough: Image,
    /// `Rgba16Float` (any format the prepass draws; float keeps dark
    /// colours smooth), linear base colour.
    pub albedo: Image,
    /// `Rgba8Unorm`, baked vertex light (display-referred), a = 1 where the
    /// fill applies.
    pub bake: Image,
    /// `Rg16Float`, current minus previous position, texels.
    pub motion: Image,
    pub world_from_pixel: Mat4,
    pub pixel_from_world: Mat4,
    pub prev_pixel_from_world: Mat4,
    pub camera_position: [f32; 3],
    pub depth_clear: f32,
    /// Every light, colours linear.
    pub lights: &'a [RtLight],
    /// `lights` are all of the area's, not a pick of those around the player.
    pub all_lights: bool,
    /// Sky radiance, linear.
    pub sky: [f32; 3],
    /// The area's own real lights, when it has them ([`super::relight`]).
    pub room: Option<super::relight::AreaLight>,
    pub reset_history: bool,
    /// An in-between frame, drawn again between two game frames.
    pub between: bool,
}

/// What the path tracer leaves for DLSS Ray Reconstruction (or any other
/// denoiser), render resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PtViewOutputs {
    /// `Rgba16Float`, noisy HDR radiance, linear (exposure not applied).
    pub color: Image,
    /// `Rgba16Float`, linear: base colour * (1 - metal).
    pub diffuse_albedo: Image,
    /// `Rgba16Float`, linear: the split-sum environment BRDF of F0 (what the
    /// specular lobe reflects in total).
    pub specular_albedo: Image,
    /// `Rgba16Float`: world normal (xyz, unit), roughness (a, perceptual).
    pub normal_roughness: Image,
    /// `R32Float`: linear view depth (the camera's w), 0 where nothing was
    /// drawn.
    pub linear_depth: Image,
    /// `Rgba16Float`, demodulated diffuse illumination (`color` = diffuse
    /// albedo * this + specular albedo * `specular_illumination`).
    pub diffuse_illumination: Image,
    /// `Rgba16Float`, demodulated specular illumination.
    pub specular_illumination: Image,
    /// `R32Float`: world distance from the surface to what its reflection
    /// shows (the chosen reflection path's first hit), 0 on rough surfaces
    /// (no reflection rays) and where nothing was drawn. Ray Reconstruction
    /// moves reflections by it: without it, reflections on moving or turning
    /// shiny surfaces follow the surface and smear or crawl.
    pub specular_hit_distance: Image,
    /// `Rgba16Float`, the denoised (or accepted) colour the composite uses.
    pub final_color: Image,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuLight {
    pos_dir: [f32; 4],
    color: [f32; 4],
}

impl GpuLight {
    fn from(l: &RtLight) -> Self {
        match l.kind {
            RtLightKind::Directional { to_light, angular_radius } => GpuLight {
                pos_dir: [to_light[0], to_light[1], to_light[2], 0.0],
                color: [l.color[0], l.color[1], l.color[2], angular_radius],
            },
            RtLightKind::Point { position, range, radius } => GpuLight {
                pos_dir: [position[0], position[1], position[2], 1.0 + radius.max(0.0)],
                color: [l.color[0], l.color[1], l.color[2], 1.0 / range.max(1e-6)],
            },
            RtLightKind::Window { position, facing, radius } => {
                let (w, yaw) = super::relight::window_words(facing, radius);
                GpuLight { pos_dir: [position[0], position[1], position[2], w], color: [l.color[0], l.color[1], l.color[2], yaw] }
            }
        }
    }
}

/// `RtFrame` in `rt_common.wgsl` (the same record `RtView` fills).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuFrame {
    world_from_pixel: Mat4,
    prev_pixel_from_world: Mat4,
    camera: [f32; 4],
    size: [f32; 4],
    p0: [f32; 4],
    p1: [f32; 4],
    ambient: [f32; 4],
    counts: [u32; 4],
    extra: [u32; 4],
    lights: [GpuLight; super::relight::FRAME_LIGHTS],
    room: super::relight::GpuRoom,
}

/// `PtParams` in `pt_common.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuParams {
    pixel_from_world: Mat4,
    counts: [u32; 4],
    counts2: [u32; 4],
    reuse: [f32; 4],
    sky: [f32; 4],
    misc: [f32; 4],
    counts3: [u32; 4],
}

const FRAME_SIZE: u64 = std::mem::size_of::<GpuFrame>() as u64;
const PARAMS_SIZE: u64 = std::mem::size_of::<GpuParams>() as u64;
const LIGHT_SIZE: u64 = std::mem::size_of::<GpuLight>() as u64;

const FLAG_RESTIR: u32 = 1;
const FLAG_FEEDBACK: u32 = 2;
const FLAG_DENOISE: u32 = 4;
const FLAG_SHARC: u32 = 8;
const FLAG_BLUE: u32 = 16;
const FLAG_SPEC_REUSE: u32 = 32;
const FLAG_GI_VIS_EACH: u32 = 64;
const FLAG_GI_HALF: u32 = 128;
/// The radiance cache also keeps characters and props (`SOR_PT_SHARC_ALL=1`, before Dec 21).
const FLAG_SHARC_ALL: u32 = 256;
const FLAG_GI_HALF_PIXEL: u32 = 512;
const FLAG_SHARC_OLD: u32 = 1024;
/// GI half per frame: a kept bounce sample is checked with one shadow ray
/// and traced anew when blocked (`gi_half_check`).
const FLAG_GI_HALF_CHECK: u32 = 2048;

/// Second flag word (`counts3.w`, `pt_flag2`).
const FLAG2_DI_EXACT: u32 = 1;
const FLAG2_SHARC_LEAN: u32 = 2;
const FLAG2_GI_QUARTER: u32 = 4;
const FLAG2_GI_QUAD: u32 = 8;
/// An in-between frame that keeps last frame's bounce samples
/// (`gi_between_keep`).
const FLAG2_GI_KEEP: u32 = 16;
const FLAG2_SPEC_HALF: u32 = 32;
const FLAG2_GI_GAIN: u32 = 1024;
/// Lists of which lights reach where follow the lights ([`LightGrid`]).
const FLAG2_LIGHT_GRID: u32 = 64;
/// Last frame's light picks were not kept (`di_main`).
const FLAG2_DI_NEW: u32 = 128;
/// Bits 8-9: the turn of the frames that trace new bounce samples.
const FLAG2_GI_TURN: u32 = 8;

/// The flags that never change while the game runs, for the shaders to be
/// built without the ways not taken: (never set, always set), of either word.
/// `SOR_PT_SETTLED=0`: every way stays in, as before.
fn settled() -> [(u32, u32); 2] {
    static SET: std::sync::OnceLock<[(u32, u32); 2]> = std::sync::OnceLock::new();
    *SET.get_or_init(|| {
        if std::env::var("SOR_PT_SETTLED").as_deref() == Ok("0") {
            return [(0, 0); 2];
        }
        let mut one = (0, 0);
        for (on, bit) in [(gi_vis_each(), FLAG_GI_VIS_EACH), (sharc_all(), FLAG_SHARC_ALL), (gi_half_pixel(), FLAG_GI_HALF_PIXEL), (sharc_old(), FLAG_SHARC_OLD), (gi_half_check(), FLAG_GI_HALF_CHECK)] {
            if on {
                one.1 |= bit;
            } else {
                one.0 |= bit;
            }
        }
        let env = FLAG2_DI_EXACT | FLAG2_SHARC_LEAN | FLAG2_GI_QUAD | FLAG2_SPEC_HALF | FLAG2_GI_QUARTER;
        [one, (env & !flags2(), flags2())]
    })
}

/// How this frame is traced (for comparing; the picture is the same).
#[derive(Clone, Copy)]
pub(super) struct Ways {
    /// `SOR_PT_ONE_DI=0`: direct light always in its two passes.
    one_di: bool,
    /// `SOR_PT_TOGETHER=0`: direct light and bounce rays one after the other.
    together: bool,
    /// `SOR_PT_LEVEL_ONCE=0`: the prepass works out the level's surfaces
    /// wherever they are in front so far, not once a pixel.
    pub level_once: bool,
}

impl Ways {
    /// How many are on.
    pub fn count(self) -> u32 {
        [self.one_di, self.together, self.level_once].into_iter().map(u32::from).sum()
    }
}

/// `SOR_PT_ALTERNATE=N`: N frames of each in turn, each with one more of
/// [`Ways`] on (from none to all), to time them in one run.
fn ways(frame: u32) -> Ways {
    static SET: std::sync::OnceLock<(Ways, u32)> = std::sync::OnceLock::new();
    let (ways, turn) = *SET.get_or_init(|| {
        let on = |name: &str| std::env::var(name).as_deref() != Ok("0");
        let turn = std::env::var("SOR_PT_ALTERNATE").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        (Ways { one_di: on("SOR_PT_ONE_DI"), together: on("SOR_PT_TOGETHER"), level_once: on("SOR_PT_LEVEL_ONCE") }, turn)
    });
    match frame.checked_div(turn) {
        Some(n) => Ways { one_di: n % 4 > 0, together: n % 4 > 1, level_once: n % 4 > 2 },
        None => ways,
    }
}

/// The path tracer's cheaper methods, on by default; `NAME=0` turns one off
/// for comparison:
/// - `SOR_PT_DI_EXACT`: with every light weighed at every pixel, neighbours'
///   and last frame's light picks add nothing, so they aren't read;
/// - `SOR_PT_SHARC_LEAN`: settled radiance cache cells train on 1 in 16
///   hits instead of 1 in 4;
/// - `SOR_PT_GI_QUAD`: bounce-light neighbours one per quarter of the disc;
/// - `SOR_PT_SPEC_HALF`: with "Bounce light rays" on Half, reflections on
///   rough-ish surfaces are traced anew in half of the blocks per frame, a
///   quarter where rougher (`spec_keeps`);
/// - `SOR_PT_GI_GAIN`: a kept or borrowed bounce sample can't get much
///   brighter because this surface faces it better (`pt_gi.wgsl`).
///
/// `SOR_PT_GI_QUARTER=1` (off: about a fifth more noise) traces new bounce
/// rays in a quarter of the blocks per frame instead of half.
fn flags2() -> u32 {
    static ENV: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ENV.get_or_init(|| {
        let is = |name: &'static str, v: &str| sor_fast::env::var(name).is_ok_and(|x| x == v);
        let mut f = 0;
        for (name, bit) in [("SOR_PT_DI_EXACT", FLAG2_DI_EXACT), ("SOR_PT_SHARC_LEAN", FLAG2_SHARC_LEAN), ("SOR_PT_GI_QUAD", FLAG2_GI_QUAD), ("SOR_PT_SPEC_HALF", FLAG2_SPEC_HALF), ("SOR_PT_GI_GAIN", FLAG2_GI_GAIN)] {
            if !is(name, "0") {
                f |= bit;
            }
        }
        if is("SOR_PT_GI_QUARTER", "1") {
            f |= FLAG2_GI_QUARTER;
        }
        f
    })
}

/// `SOR_PT_LIGHT_GRID=0`: every light is weighed everywhere, to compare.
fn light_grid_on() -> bool {
    static ENV: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENV.get_or_init(|| std::env::var("SOR_PT_LIGHT_GRID").map_or(true, |v| v.trim() != "0"))
}

/// `SOR_PT_GI_BETWEEN` (on by default): in-between frames trace no new
/// bounce samples where last frame's can be kept, so they cost less and more
/// of them fit; the game frames trace as many as without in-betweens. `=0`:
/// in-between frames trace like game frames.
fn gi_between_keep() -> bool {
    static ENV: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENV.get_or_init(|| std::env::var("SOR_PT_GI_BETWEEN").map_or(true, |v| v.trim() != "0"))
}

/// F1 > Display > "Bounce light rays" (path tracing): Half per frame (on)
/// traces new bounce rays for alternate pixels each frame, the rest keep
/// their temporally reused sample. `SOR_PT_GI_HALF=0|1` overrides.
static GI_HALF: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_gi_half(on: bool) {
    GI_HALF.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn gi_half_on() -> bool {
    static ENV: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    ENV.get_or_init(|| match std::env::var("SOR_PT_GI_HALF").as_deref() {
        Ok("0") | Ok("off") => Some(false),
        Ok("1") | Ok("on") => Some(true),
        _ => None,
    })
    .unwrap_or_else(|| GI_HALF.load(std::sync::atomic::Ordering::Relaxed))
}

/// SOR_PT_GI_HALF_PATTERN=pixel: the old per-pixel checkerboard for the
/// bounce rays at half per frame (default 8x8 blocks: whole warps skip).
fn gi_half_pixel() -> bool {
    static ENV: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENV.get_or_init(|| std::env::var("SOR_PT_GI_HALF_PATTERN").is_ok_and(|v| v == "pixel"))
}

/// `SOR_PT_GI_HALF_CHECK` (on by default): with bounce light rays at half
/// per frame, the pixels keeping last frame's bounce sample check it with
/// one shadow ray and trace anew when something now blocks it (a
/// character moved in front, its shadow moved): the kept half no longer
/// shows stale bounce light in 8x8 blocks, which DLSS Ray Reconstruction
/// showed as a checkerboard where it had no history. `=0`: kept unchecked.
fn gi_half_check() -> bool {
    static ENV: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENV.get_or_init(|| std::env::var("SOR_PT_GI_HALF_CHECK").map_or(true, |v| v.trim() != "0"))
}

/// SOR_PT_GI_VIS=each: old GI spatial reuse with one shadow ray per
/// neighbour (default: one ray for the chosen sample only).
pub fn gi_vis_each() -> bool {
    static ENV: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENV.get_or_init(|| std::env::var("SOR_PT_GI_VIS").as_deref() == Ok("each"))
}

/// F1 > Display > "Skin subsurface scattering" (path tracing): 0 off, 1
/// real skin's scattering distances, 2 strong (x3, reads at game camera
/// distances). Needs the skin maps of a material pack (`_sss`).
/// `SOR_PT_SSS` = 0/1/2 overrides.
static SKIN_SSS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

pub fn set_skin_sss(mode: u8) {
    SKIN_SSS.store(mode.min(2), std::sync::atomic::Ordering::Relaxed);
}

pub fn skin_sss() -> u8 {
    static ENV: std::sync::OnceLock<Option<u8>> = std::sync::OnceLock::new();
    ENV.get_or_init(|| std::env::var("SOR_PT_SSS").ok().and_then(|v| v.trim().parse::<u8>().ok()).map(|v| v.min(2)))
        .unwrap_or_else(|| SKIN_SSS.load(std::sync::atomic::Ordering::Relaxed))
}

/// F1 > Display > "Reflection path reuse" (path tracing): glossy
/// reflections reuse last frame's reflected paths (ReSTIR, reconnection
/// shift; `pt_spec.wgsl`), for cleaner reflections from the same rays.
/// Off: each frame's reflection rays alone. `SOR_PT_SPEC_REUSE` overrides.
static SPEC_REUSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_spec_reuse(on: bool) {
    SPEC_REUSE.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn spec_reuse_on() -> bool {
    static ENV: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    ENV.get_or_init(|| match std::env::var("SOR_PT_SPEC_REUSE").as_deref() {
        Ok("0") | Ok("off") => Some(false),
        Ok("1") | Ok("on") => Some(true),
        _ => None,
    })
    .unwrap_or_else(|| SPEC_REUSE.load(std::sync::atomic::Ordering::Relaxed))
}

/// F1 > Display > "Blue-noise sampling" (path tracing): the first, most
/// visible random choices per pixel (bounce and specular directions, light
/// picks, soft-shadow jitter) spread as blue noise across the screen and
/// frames: the same light on average, noise that is finer and easier for
/// the denoisers. Off: white noise as before. `SOR_PT_BLUE` = 0/1 overrides.
static BLUE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_blue_noise(on: bool) {
    BLUE.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn blue_noise_on() -> bool {
    match sor_fast::env::var("SOR_PT_BLUE").as_deref() {
        Ok("0") | Ok("off") => false,
        Ok("1") | Ok("on") => true,
        _ => BLUE.load(std::sync::atomic::Ordering::Relaxed),
    }
}

/// Radiance cache slots (a power of two; 20 MB of buffers).
const SHARC_SLOTS: u32 = 1 << 19;
/// Most samples a cache slot keeps (its history) and frames it lives
/// without a sample.
const SHARC_HISTORY: u32 = 64;
const SHARC_MAX_AGE: u32 = 120;

/// F1 > Display > "Radiance cache" (path tracing): a world-space cache of
/// bounce light (SHaRC-style hash grid). On: light from every further
/// bounce, and trained cells stand in for most bounce paths (cheaper).
/// Off: the original one/two bounces. `SOR_PT_SHARC` = 0/1 overrides.
static SHARC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// `SOR_PT_SHARC_ALL=1`: hits on characters and props train and read the
/// radiance cache too (before Dec 21: a moving character's colour stayed
/// in the world cells it passed and smeared onto walls and pillars).
fn sharc_all() -> bool {
    sor_fast::env::var("SOR_PT_SHARC_ALL").is_ok_and(|v| v == "1")
}

/// `SOR_PT_SHARC_CAP=old`: the radiance cache's bounce keeps the full
/// albedo and its samples are capped by brightness only (before Dec 21:
/// light bouncing between cached cells grew without end in blue and red,
/// which brightness barely counts, into a purple and yellow glow on walls).
fn sharc_old() -> bool {
    sor_fast::env::var("SOR_PT_SHARC_CAP").is_ok_and(|v| v == "old")
}

pub fn set_sharc(on: bool) {
    SHARC.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn sharc_on() -> bool {
    match sor_fast::env::var("SOR_PT_SHARC").as_deref() {
        Ok("0") | Ok("off") => false,
        Ok("1") | Ok("on") => true,
        _ => SHARC.load(std::sync::atomic::Ordering::Relaxed),
    }
}

/// The shader sources (for the backends' translation tests too).
pub mod sources {
    const COMMON: &str = concat!(include_str!("../backend/pbr.wgsl"), "\n", include_str!("../backend/rt_common.wgsl"), "\n");
    const TRACE: &str = concat!(include_str!("../backend/rt_trace.wgsl"), "\n");
    const PT_COMMON: &str = concat!(include_str!("../backend/pt_common.wgsl"), "\n");
    const PT_LIGHT: &str = concat!(include_str!("../backend/pt_light.wgsl"), "\n");

    /// `SOR_RT_SHADER_DIR=folder` (to time a change without a new build):
    /// takes the traced passes from there instead, `pt_di.wgsl`,
    /// `pt_gi.wgsl` and `pt_spec.wgsl`, each with all it includes.
    fn from_dir(pass: &str) -> Option<String> {
        static DIR: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
        let file = DIR.get_or_init(|| std::env::var_os("SOR_RT_SHADER_DIR").map(Into::into)).as_ref()?.join(pass);
        match std::fs::read_to_string(&file) {
            Ok(s) => {
                eprintln!("ray tracing: shader from {}", file.display());
                Some(s)
            }
            Err(e) => {
                eprintln!("ray tracing: no shader {}, the built-in one instead: {e}", file.display());
                None
            }
        }
    }

    fn traced(file: &str, pass: &str) -> String {
        from_dir(file).unwrap_or_else(|| format!("enable wgpu_ray_query;\n{COMMON}{TRACE}{}{PT_LIGHT}{pass}", settled()))
    }

    /// `pt_common.wgsl` with the flags that never change filled in.
    fn settled() -> String {
        let [one, two] = super::settled();
        let mut s = PT_COMMON.to_string();
        for (name, bits) in [("PT_NEVER", one.0), ("PT_ALWAYS", one.1), ("PT2_NEVER", two.0), ("PT2_ALWAYS", two.1)] {
            s = s.replace(&format!("const {name}: u32 = 0u;"), &format!("const {name}: u32 = {bits}u;"));
        }
        s
    }

    /// Direct light: entries `di_main`, or `di_initial` and `di_spatial`.
    pub fn di() -> String {
        traced("pt_di.wgsl", include_str!("../backend/pt_di.wgsl"))
    }

    /// Bounce light: entries `gi_initial`, `gi_spatial`.
    pub fn gi() -> String {
        traced("pt_gi.wgsl", include_str!("../backend/pt_gi.wgsl"))
    }

    /// Specular and the noisy colour: entry `spec_main`.
    pub fn spec() -> String {
        traced("pt_spec.wgsl", include_str!("../backend/pt_spec.wgsl"))
    }

    /// Radiance cache resolve: entry `sharc_resolve`.
    pub fn sharc() -> String {
        include_str!("../backend/pt_sharc.wgsl").to_string()
    }

    /// Fallback denoiser: entries `dn_temporal`, `dn_atrous`, `dn_remod`.
    pub fn denoise() -> String {
        format!("{COMMON}{PT_COMMON}{}", include_str!("../backend/pt_denoise.wgsl"))
    }

    /// Game-frame prepass (`vs_pt`, `fs_pt`) and composite (`vs_pt_full`,
    /// `fs_pt_comp`).
    pub fn game() -> String {
        format!("{}\n{}\n{}", include_str!("../backend/pbr.wgsl"), include_str!("../backend/pt_match.wgsl"), include_str!("../backend/pt_game.wgsl"))
    }
}

/// Starts preparing the path tracer's pipelines on the backend's worker
/// thread (call when path tracing is switched on): the first traced frame
/// then only makes the device objects instead of compiling 11 large shaders
/// on the render thread (1.2-3.2 s in the real game, Dec 21). Cheap to call
/// again.
pub fn warm(gpu: &mut dyn RtGpu) {
    gpu.warm_pipelines(warm_jobs().to_vec());
}

/// The path tracer's pipelines, as [`warm`] hands them to the backend.
fn warm_jobs() -> &'static [(String, Vec<super::gpu::WarmEntry>)] {
    use super::gpu::WarmEntry::{Compute, Raster};
    static JOBS: std::sync::OnceLock<Vec<(String, Vec<super::gpu::WarmEntry>)>> = std::sync::OnceLock::new();
    JOBS.get_or_init(|| {
        vec![
            (sources::gi(), vec![Compute("gi_initial"), Compute("gi_spatial")]),
            (sources::di(), vec![Compute("di_main"), Compute("di_initial"), Compute("di_spatial")]),
            (sources::spec(), vec![Compute("spec_main")]),
            (sources::game(), vec![Raster("vs_pt", "fs_pt"), Raster("vs_pt", "fs_pt_depth"), Raster("vs_pt", "fs_pt_solid"), Raster("vs_pt", "fs_pt_blend"), Raster("vs_pt_full", "fs_pt_comp")]),
            (sources::sharc(), vec![Compute("sharc_resolve")]),
            (sources::denoise(), vec![Compute("dn_temporal"), Compute("dn_atrous"), Compute("dn_remod")]),
        ]
    })
}

/// `SOR_PT_ASYNC` (default on): the path tracer's pipelines are never made
/// on the render thread while their shaders are still being prepared: until
/// [`warm`]'s worker is done the frame is drawn without path tracing
/// (rasterised). `SOR_PT_ASYNC=0`: made when first traced, waiting for the
/// worker (the old way).
pub fn async_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    // Without the worker (`SOR_PIPE_WARM=0`) nothing would make them.
    *ON.get_or_init(|| std::env::var("SOR_PT_ASYNC").map_or(true, |v| v.trim() != "0") && std::env::var("SOR_PIPE_WARM").map_or(true, |v| v != "0"))
}

/// How long frames go without path tracing waiting for the worker before
/// the render thread makes the pipelines itself (once; path tracing never
/// stays off while it is turned on).
const WAIT_AT_MOST: std::time::Duration = std::time::Duration::from_secs(5);
/// The same under a load warm-up (crate::warm), with the picture held.
const WARM_WAIT: std::time::Duration = std::time::Duration::from_millis(1000);

/// Whether the path tracer's pipelines can be made now without waiting or
/// compiling (see [`async_on`]); starts the worker if it has not run. After
/// [`WAIT_AT_MOST`] from the first ask it says yes anyway (the old way, logged).
pub fn ready(gpu: &mut dyn RtGpu) -> bool {
    static FIRST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    use crate::warm as lw;
    if gpu.pipelines_ready(warm_jobs()) {
        *FIRST.lock().unwrap_or_else(|e| e.into_inner()) = None;
        lw::set_pending(lw::PT_PIPELINES, false);
        return true;
    }
    let first = *FIRST.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(std::time::Instant::now);
    // Under a load warm-up (`crate::warm`) the picture is held: the
    // render thread makes them after a short wait instead of 5 s of
    // frames without path tracing and a stall in play (Vulkan, run19).
    let wait = if lw::warming() { WARM_WAIT } else { WAIT_AT_MOST };
    if first.elapsed() >= wait {
        eprintln!("pt: the warm-up worker is not done after {:.1} s; making the path tracer's pipelines on the render thread", wait.as_secs_f32());
        *FIRST.lock().unwrap_or_else(|e| e.into_inner()) = None;
        lw::set_pending(lw::PT_PIPELINES, false);
        return true;
    }
    lw::set_pending(lw::PT_PIPELINES, true);
    warm(gpu);
    false
}

fn tex(gpu: &mut dyn RtGpu, label: &str, size: [u32; 2], format: Format) -> Image {
    gpu.create_image(&ImageDesc {
        label,
        width: size[0].max(1),
        height: size[1].max(1),
        layers: 1,
        format,
        usage: ImageUsage { sampled: true, storage: true, target: false },
    })
}

struct Targets {
    geo: [Image; 2],
    normal: Image,
    diff_albedo: Image,
    spec_albedo: Image,
    lin_depth: Image,
    /// Light picks: made when the two passes of direct light first run.
    di: Option<[Image; 2]>,
    gi_a: [Image; 2],
    gi_b: [Image; 2],
    gi_c: [Image; 2],
    /// Reflection reservoirs (as the GI ones).
    sp_a: [Image; 2],
    sp_b: [Image; 2],
    sp_c: [Image; 2],
    sig_d: Image,
    sig_s: Image,
    diff_illum: Image,
    gi_irr: Image,
    spec_illum: Image,
    /// Distance to the reflected surface (DLSS Ray Reconstruction).
    spec_hit: Image,
    color: Image,
    /// The own denoiser's history and filter images: made on its first
    /// use, dropped while DLSS Ray Reconstruction denoises (80 bytes per
    /// pixel, ~660 MB at 4K).
    dn: Option<DnImages>,
    final_color: Image,
}

struct DnImages {
    hist_diff: [Image; 2],
    hist_spec: [Image; 2],
    mom: [Image; 2],
    filt_diff: [Image; 2],
    filt_spec: [Image; 2],
}

impl DnImages {
    fn new(gpu: &mut dyn RtGpu, size: [u32; 2]) -> Self {
        let mut t = |label: &str| tex(gpu, label, size, Format::Rgba16Float);
        DnImages {
            hist_diff: [t("pt hist diffuse"), t("pt hist diffuse")],
            hist_spec: [t("pt hist specular"), t("pt hist specular")],
            mom: [t("pt moments"), t("pt moments")],
            filt_diff: [t("pt filter diffuse"), t("pt filter diffuse")],
            filt_spec: [t("pt filter specular"), t("pt filter specular")],
        }
    }

    fn destroy(&self, gpu: &mut dyn RtGpu) {
        for p in [&self.hist_diff, &self.hist_spec, &self.mom, &self.filt_diff, &self.filt_spec] {
            for &i in p {
                gpu.destroy_image(i);
            }
        }
    }
}

impl Targets {
    fn new(gpu: &mut dyn RtGpu, size: [u32; 2]) -> Self {
        let mut t = |label: &str, f| tex(gpu, label, size, f);
        use Format::*;
        Targets {
            geo: [t("pt geo", Rgba16Float), t("pt geo", Rgba16Float)],
            normal: t("pt normal roughness", Rgba16Float),
            // Float, not 8-bit: these are linear, and 8 bits linear leave a
            // dark texture (skin, red cloth) only a few steps, which the
            // denoiser (DLSS-RR divides by them) turns into contour bands.
            diff_albedo: t("pt diffuse albedo", Rgba16Float),
            spec_albedo: t("pt specular albedo", Rgba16Float),
            lin_depth: t("pt linear depth", R32Float),
            di: None,
            gi_a: [t("pt gi reservoirs a", Rgba32Float), t("pt gi reservoirs a", Rgba32Float)],
            gi_b: [t("pt gi reservoirs b", Rgba16Float), t("pt gi reservoirs b", Rgba16Float)],
            gi_c: [t("pt gi reservoirs c", Rgba16Float), t("pt gi reservoirs c", Rgba16Float)],
            sp_a: [t("pt spec reservoirs a", Rgba32Float), t("pt spec reservoirs a", Rgba32Float)],
            sp_b: [t("pt spec reservoirs b", Rgba16Float), t("pt spec reservoirs b", Rgba16Float)],
            sp_c: [t("pt spec reservoirs c", Rgba16Float), t("pt spec reservoirs c", Rgba16Float)],
            sig_d: t("pt direct diffuse", Rgba16Float),
            sig_s: t("pt direct specular", Rgba16Float),
            diff_illum: t("pt diffuse illumination", Rgba16Float),
            gi_irr: t("pt indirect diffuse", Rgba16Float),
            spec_illum: t("pt specular illumination", Rgba16Float),
            spec_hit: t("pt specular hit distance", R32Float),
            color: t("pt noisy colour", Rgba16Float),
            dn: None,
            final_color: t("pt final colour", Rgba16Float),
        }
    }

    fn all(&self) -> Vec<Image> {
        let mut v = vec![
            self.normal,
            self.diff_albedo,
            self.spec_albedo,
            self.lin_depth,
            self.sig_d,
            self.sig_s,
            self.diff_illum,
            self.gi_irr,
            self.spec_illum,
            self.spec_hit,
            self.color,
            self.final_color,
        ];
        for p in [&self.geo, &self.gi_a, &self.gi_b, &self.gi_c, &self.sp_a, &self.sp_b, &self.sp_c] {
            v.extend_from_slice(p);
        }
        v.extend(self.di.iter().flatten());
        v
    }

    fn destroy(&self, gpu: &mut dyn RtGpu) {
        for i in self.all() {
            gpu.destroy_image(i);
        }
        if let Some(d) = &self.dn {
            d.destroy(gpu);
        }
    }
}

/// One view's path tracing passes and history.
pub struct PtView {
    settings: PtSettings,
    size: [u32; 2],
    targets: Targets,
    frame_buf: Buffer,
    params_buf: Buffer,
    light_buf: Buffer,
    light_grid: LightGrid,
    step_bufs: [Buffer; 4],
    di_main: Pipeline,
    di_initial: Pipeline,
    di_spatial: Pipeline,
    gi_initial: Pipeline,
    gi_spatial: Pipeline,
    spec: Pipeline,
    /// Last frame kept no light picks.
    di_new: bool,
    dn_temporal: Pipeline,
    dn_atrous: Pipeline,
    dn_remod: Pipeline,
    /// Radiance cache: slot keys, per-frame sums, radiance, the resolve's
    /// parameters and pipeline; cleared before first use.
    sharc_keys: Buffer,
    sharc_acc: Buffer,
    sharc_rad: Buffer,
    sharc_params: Buffer,
    sharc_resolve: Pipeline,
    sharc_clear: bool,
    frame_index: u32,
    /// Frames that traced new bounce samples (`FLAG2_GI_TURN`): counted
    /// apart, or with an in-between after every game frame the same half of
    /// the picture would trace every time.
    gi_turn: u32,
    fresh: bool,
    /// Parity of the frame the last [`PtView::render`] recorded.
    cur: usize,
    rendered: bool,
    /// The motion vectors of the last [`PtView::render`] (the denoiser's
    /// reprojection).
    motion: Option<Image>,
    /// Frames in a row DLSS Ray Reconstruction denoised (the own
    /// denoiser's images go after a while of not being used).
    external_run: u32,
    /// The last [`PtView::render`] started its history over.
    was_reset: bool,
}

fn t(binding: u32, image: Image) -> Bind {
    Bind::new(0, binding, Res::Texture(image))
}

fn w(binding: u32, image: Image) -> Bind {
    Bind::new(0, binding, Res::StorageImage(image))
}

impl PtView {
    /// `size` is the render resolution (the prepass's size). The backend
    /// must trace rays.
    pub fn new(gpu: &mut dyn RtGpu, size: [u32; 2], settings: PtSettings) -> Self {
        // Timed: pipelines are compiled here (the first view) and buffers
        // made per size; a slow one shows as a hitch after a load.
        let t0 = std::time::Instant::now();
        let view = Self::make(gpu, size, settings);
        eprintln!("pt: pipelines made in {:.1} ms ({}x{} view)", t0.elapsed().as_secs_f64() * 1000.0, size[0], size[1]);
        view
    }

    fn make(gpu: &mut dyn RtGpu, size: [u32; 2], settings: PtSettings) -> Self {
        let step_bufs = std::array::from_fn(|i| {
            let b = gpu.create_buffer("pt atrous step", 16, BufferUsage::UNIFORM);
            gpu.write_buffer(b, 0, bytemuck::cast_slice(&[1u32 << i, 0, 0, 0]));
            b
        });
        let di = sources::di();
        let gi = sources::gi();
        let dn = sources::denoise();
        PtView {
            settings,
            size,
            targets: Targets::new(gpu, size),
            frame_buf: gpu.create_buffer("pt frame", FRAME_SIZE, BufferUsage::UNIFORM),
            params_buf: gpu.create_buffer("pt params", PARAMS_SIZE, BufferUsage::UNIFORM),
            light_grid: LightGrid::default(),
            light_buf: gpu.create_buffer("pt lights", LIGHT_SIZE * 64, BufferUsage::STORAGE),
            step_bufs,
            di_main: gpu.compute_pipeline("pt di", &di, "di_main"),
            di_new: true,
            di_initial: gpu.compute_pipeline("pt di initial", &di, "di_initial"),
            di_spatial: gpu.compute_pipeline("pt di spatial", &di, "di_spatial"),
            gi_initial: gpu.compute_pipeline("pt gi initial", &gi, "gi_initial"),
            gi_spatial: gpu.compute_pipeline("pt gi spatial", &gi, "gi_spatial"),
            spec: gpu.compute_pipeline("pt specular", &sources::spec(), "spec_main"),
            dn_temporal: gpu.compute_pipeline("pt denoise temporal", &dn, "dn_temporal"),
            dn_atrous: gpu.compute_pipeline("pt denoise atrous", &dn, "dn_atrous"),
            dn_remod: gpu.compute_pipeline("pt denoise remodulate", &dn, "dn_remod"),
            sharc_keys: gpu.create_buffer("pt sharc keys", SHARC_SLOTS as u64 * 4, BufferUsage::STORAGE),
            sharc_acc: gpu.create_buffer("pt sharc sums", SHARC_SLOTS as u64 * 20, BufferUsage::STORAGE),
            sharc_rad: gpu.create_buffer("pt sharc radiance", SHARC_SLOTS as u64 * 16, BufferUsage::STORAGE),
            sharc_params: gpu.create_buffer("pt sharc params", 16, BufferUsage::UNIFORM),
            sharc_resolve: gpu.compute_pipeline("pt sharc resolve", &sources::sharc(), "sharc_resolve"),
            sharc_clear: true,
            frame_index: 0,
            gi_turn: 0,
            fresh: true,
            cur: 0,
            rendered: false,
            motion: None,
            external_run: 0,
            was_reset: false,
        }
    }

    /// Frees the view's GPU objects (pipelines live as long as the backend).
    pub fn destroy(&self, gpu: &mut dyn RtGpu) {
        self.targets.destroy(gpu);
        for b in [self.frame_buf, self.params_buf, self.light_buf, self.sharc_keys, self.sharc_acc, self.sharc_rad, self.sharc_params] {
            gpu.destroy_buffer(b);
        }
        for b in self.step_bufs {
            gpu.destroy_buffer(b);
        }
    }

    pub fn settings(&self) -> &PtSettings {
        &self.settings
    }

    pub fn set_settings(&mut self, settings: PtSettings) {
        if settings != self.settings {
            self.settings = settings;
            self.fresh = true;
        }
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// Call when the render resolution changes.
    pub fn resize(&mut self, gpu: &mut dyn RtGpu, size: [u32; 2]) {
        if size != self.size {
            self.size = size;
            let had_dn = self.targets.dn.is_some();
            self.targets.destroy(gpu);
            self.targets = Targets::new(gpu, size);
            if had_dn {
                self.targets.dn = Some(DnImages::new(gpu, size));
            }
            self.fresh = true;
        }
    }

    pub fn outputs(&self) -> PtViewOutputs {
        let t = &self.targets;
        PtViewOutputs {
            color: t.color,
            diffuse_albedo: t.diff_albedo,
            specular_albedo: t.spec_albedo,
            normal_roughness: t.normal,
            linear_depth: t.lin_depth,
            diffuse_illumination: t.diff_illum,
            specular_illumination: t.spec_illum,
            specular_hit_distance: t.spec_hit,
            final_color: t.final_color,
        }
    }

    /// The colour the composite shows: written by [`Self::denoise`] or
    /// [`Self::accept_denoised`].
    pub fn final_image(&self) -> Image {
        self.targets.final_color
    }

    /// How the frame to come is traced.
    pub(super) fn ways(&self) -> Ways {
        ways(self.frame_index)
    }

    fn groups(&self) -> [u32; 3] {
        [self.size[0].div_ceil(8), self.size[1].div_ceil(8), 1]
    }

    /// Records this frame's lighting up to the noisy outputs
    /// ([`Self::outputs`]). [`RtScene::build`] must have been recorded
    /// first. Timer phases: "pt_di", "pt_gi", "pt_spec".
    pub fn render(&mut self, gpu: &mut dyn RtGpu, scene: &RtScene, input: &PtFrameInput) {
        let s = self.settings;
        let reset = input.reset_history || self.fresh;
        self.was_reset = reset;
        let gi_keep = input.between && s.restir && gi_between_keep();
        let cur = (self.frame_index & 1) as usize;
        let prev = cur ^ 1;

        // Lights: a storage buffer of any length (one zero record when
        // there are none: storage bindings must not be empty).
        // Directional lights first (every pixel weighs each of them every
        // frame), then point lights (sampled).
        let mut ordered: Vec<&RtLight> = input.lights.iter().filter(|l| matches!(l.kind, RtLightKind::Directional { .. })).collect();
        let dirs = ordered.len() as u32;
        ordered.extend(input.lights.iter().filter(|l| !matches!(l.kind, RtLightKind::Directional { .. })));
        let mut lights: Vec<GpuLight> = ordered.iter().copied().map(GpuLight::from).collect();
        let count = lights.len() as u32;
        if lights.is_empty() {
            lights.push(GpuLight::zeroed());
        }
        // A relit area: which of them reach where, behind them.
        let grid = input.room.filter(|_| input.all_lights && light_grid_on()).and_then(|r| self.light_grid.cells(&ordered, r.lo, r.hi));
        if let Some(cells) = grid {
            lights.extend_from_slice(bytemuck::cast_slice(cells));
        }
        let grid = if grid.is_some() { FLAG2_LIGHT_GRID } else { 0 };
        let bytes: &[u8] = bytemuck::cast_slice(&lights);
        if bytes.len() as u64 > gpu.buffer_size(self.light_buf) {
            gpu.destroy_buffer(self.light_buf);
            self.light_buf = gpu.create_buffer("pt lights", (bytes.len() as u64).next_power_of_two(), BufferUsage::STORAGE);
        }
        gpu.write_buffer(self.light_buf, 0, bytes);

        let frame = GpuFrame {
            world_from_pixel: input.world_from_pixel,
            prev_pixel_from_world: input.prev_pixel_from_world,
            camera: [input.camera_position[0], input.camera_position[1], input.camera_position[2], input.depth_clear],
            size: [self.size[0] as f32, self.size[1] as f32, self.size[0] as f32, self.size[1] as f32],
            p0: [0.0, s.max_distance, 0.0, s.bias],
            p1: [1.0, s.firefly_clamp, 1.0, s.history.max(1.0)],
            ambient: [input.sky[0], input.sky[1], input.sky[2], 0.0],
            counts: [self.frame_index, 0, 0, 1],
            extra: [0, 0, 0, reset as u32],
            lights: [GpuLight::zeroed(); super::relight::FRAME_LIGHTS],
            room: input.room.map_or(super::relight::GpuRoom::zeroed(), |r| r.gpu()),
        };
        gpu.write_buffer(self.frame_buf, 0, bytemuck::bytes_of(&frame));
        let mut flags = 0;
        let sharc = s.sharc && sharc_on();
        for (on, bit) in [(s.restir, FLAG_RESTIR), (s.multi_bounce, FLAG_FEEDBACK), (s.denoise, FLAG_DENOISE), (sharc, FLAG_SHARC), (s.blue_noise && blue_noise_on(), FLAG_BLUE), (s.restir && s.spec_reuse && spec_reuse_on(), FLAG_SPEC_REUSE), (gi_vis_each(), FLAG_GI_VIS_EACH), (s.restir && gi_half_on(), FLAG_GI_HALF), (sharc_all(), FLAG_SHARC_ALL), (gi_half_pixel(), FLAG_GI_HALF_PIXEL), (sharc_old(), FLAG_SHARC_OLD), (gi_half_check(), FLAG_GI_HALF_CHECK)] {
            if on {
                flags |= bit;
            }
        }
        // Direct light in one pass where every pixel weighs every light
        // that reaches it (`di_exact` in pt_di.wgsl).
        let most = s.max_lights_per_pixel.max(if input.room.is_some() { 16 } else { 1 });
        let Ways { one_di: one, together, .. } = self.ways();
        let sure = if input.room.is_some() { count.min(2) } else { dirs };
        let one = one && flags2() & FLAG2_DI_EXACT != 0 && (grid != 0 || count - sure <= most);
        let di_new = if std::mem::replace(&mut self.di_new, one) { FLAG2_DI_NEW } else { 0 };
        let params = GpuParams {
            pixel_from_world: input.pixel_from_world,
            counts: [count, most, s.spatial_neighbours, flags],
            counts2: [s.samples.clamp(1, 4), s.bounces.clamp(1, 2), self.frame_index, reset as u32],
            reuse: [s.di_history.max(1.0), s.gi_history.max(1.0), s.spatial_radius.max(1.0), s.spec_max_roughness],
            sky: [input.sky[0], input.sky[1], input.sky[2], if input.room.is_some() { 0.0 } else { s.fill.clamp(0.0, 1.0) }],
            misc: [s.firefly_clamp.max(0.01), s.history.max(1.0), s.exposure, s.max_distance],
            counts3: {
                let scale = s.skin_sss * [0.0, 1.0, 3.0][skin_sss() as usize];
                let keep = if gi_keep { FLAG2_GI_KEEP } else { 0 };
                [dirs, (scale > 0.0) as u32, (scale * 1000.0).round() as u32, flags2() | keep | grid | di_new | (self.gi_turn & 3) << FLAG2_GI_TURN]
            },
        };
        gpu.write_buffer(self.params_buf, 0, bytemuck::bytes_of(&params));

        if !one && self.targets.di.is_none() {
            self.targets.di = Some(std::array::from_fn(|_| tex(gpu, "pt di reservoirs", self.size, Format::Rgba32Float)));
        }
        let tg = &self.targets;
        let mut binds = vec![
            Bind::new(0, 0, uniform(self.frame_buf, FRAME_SIZE)),
            t(1, input.depth),
            t(2, input.normal_rough),
            Bind::new(0, 9, uniform(self.params_buf, PARAMS_SIZE)),
            Bind::new(0, 10, Res::Storage(self.light_buf)),
            t(11, tg.geo[prev]),
            t(12, tg.final_color),
            Bind::new(0, 27, Res::Storage(self.sharc_keys)),
            Bind::new(0, 28, Res::Storage(self.sharc_acc)),
            Bind::new(0, 29, Res::Storage(self.sharc_rad)),
        ];
        binds.extend(scene.binds(1));
        let groups = self.groups();

        // Radiance cache: last frame's samples into the radiance (or a
        // clear: first use, history dropped, cache just turned on).
        if sharc {
            gpu.timer("pt_sharc");
            let clear = self.sharc_clear || reset;
            gpu.write_buffer(self.sharc_params, 0, bytemuck::cast_slice(&[SHARC_SLOTS, SHARC_HISTORY, SHARC_MAX_AGE, clear as u32]));
            let b = [
                Bind::new(0, 0, uniform(self.sharc_params, 16)),
                Bind::new(0, 1, Res::Storage(self.sharc_keys)),
                Bind::new(0, 2, Res::Storage(self.sharc_acc)),
                Bind::new(0, 3, Res::Storage(self.sharc_rad)),
            ];
            gpu.dispatch(self.sharc_resolve, &b, [SHARC_SLOTS / 64, 1, 1]);
        }
        // Turned off: cleared when it comes back on.
        self.sharc_clear = !sharc;

        let guides = [t(13, input.albedo), w(17, tg.geo[cur]), w(18, tg.normal), w(19, tg.diff_albedo), w(20, tg.spec_albedo), w(21, tg.lin_depth)];
        let light = [t(24, input.bake), w(25, tg.sig_d), w(26, tg.sig_s)];
        let bounce = [
            t(13, input.motion),
            t(14, tg.gi_a[prev]),
            t(15, tg.gi_b[prev]),
            t(16, tg.gi_c[prev]),
            w(17, tg.gi_a[cur]),
            w(18, tg.gi_b[cur]),
            w(19, tg.gi_c[cur]),
        ];
        let bounce = [&binds[..], &bounce].concat();
        gpu.timer("pt_di");
        if one {
            let direct = [&binds[..], &guides, &light].concat();
            if together {
                // Neither reads what the other writes ("pt_di" times both).
                gpu.dispatch_together(&[(self.di_main, &direct, groups), (self.gi_initial, &bounce, groups)]);
            } else {
                gpu.dispatch(self.di_main, &direct, groups);
            }
        } else {
            let di = tg.di.expect("made above");
            let b = [&binds[..], &guides, &[t(14, input.motion), t(15, di[prev]), w(16, di[cur])]].concat();
            gpu.dispatch(self.di_initial, &b, groups);
            let b = [&binds[..], &light, &[t(13, input.albedo), t(22, di[cur]), t(23, tg.geo[cur])]].concat();
            gpu.dispatch(self.di_spatial, &b, groups);
        }
        if !(one && together) {
            gpu.timer("pt_gi");
            gpu.dispatch(self.gi_initial, &bounce, groups);
        }
        let mut b = binds.clone();
        b.extend([
            t(20, tg.gi_a[cur]),
            t(21, tg.gi_b[cur]),
            t(22, tg.gi_c[cur]),
            t(23, tg.geo[cur]),
            t(24, tg.sig_d),
            w(25, tg.diff_illum),
            w(26, tg.gi_irr),
        ]);
        gpu.timer("pt_gi_reuse");
        gpu.dispatch(self.gi_spatial, &b, groups);

        gpu.timer("pt_spec");
        let mut b = binds;
        b.extend([
            t(13, input.albedo),
            t(14, tg.sig_s),
            t(15, tg.gi_irr),
            t(16, tg.diff_illum),
            w(17, tg.spec_illum),
            w(18, tg.color),
            t(19, input.motion),
            t(20, tg.sp_a[prev]),
            t(21, tg.sp_b[prev]),
            t(22, tg.sp_c[prev]),
            w(23, tg.sp_a[cur]),
            w(24, tg.sp_b[cur]),
            w(25, tg.sp_c[cur]),
            w(26, tg.spec_hit),
        ]);
        gpu.dispatch(self.spec, &b, groups);
        gpu.end_timer();

        self.cur = cur;
        self.rendered = true;
        self.motion = Some(input.motion);
        self.frame_index = self.frame_index.wrapping_add(1);
        if !gi_keep {
            self.gi_turn = self.gi_turn.wrapping_add(1);
        }
        self.fresh = false;
    }

    /// The fallback denoiser over this frame's noisy outputs, into
    /// [`Self::final_image`] (timer phase "pt_denoise"). With
    /// [`PtSettings::denoise`] off it copies the noisy colour.
    pub fn denoise(&mut self, gpu: &mut dyn RtGpu) {
        if !self.rendered {
            return;
        }
        let tg = &self.targets;
        gpu.timer("pt_denoise");
        self.external_run = 0;
        if !self.settings.denoise {
            gpu.copy_image(tg.color, tg.final_color);
            gpu.end_timer();
            return;
        }
        if tg.dn.is_none() {
            // First use (or back from Ray Reconstruction): new history. A
            // frame that started over anyway denoises as before; otherwise
            // it shows the noisy colour and the next frame starts over.
            let dn = DnImages::new(gpu, self.size);
            self.targets.dn = Some(dn);
            if !self.was_reset {
                gpu.copy_image(self.targets.color, self.targets.final_color);
                self.fresh = true;
                gpu.end_timer();
                return;
            }
        }
        let tg = &self.targets;
        let dn = tg.dn.as_ref().expect("made above");
        let cur = self.cur;
        let prev = cur ^ 1;
        let motion = self.motion.expect("rendered");
        let groups = self.groups();
        let base = [Bind::new(0, 0, uniform(self.frame_buf, FRAME_SIZE)), Bind::new(0, 9, uniform(self.params_buf, PARAMS_SIZE))];
        let mut b = base.to_vec();
        b.extend([
            t(13, tg.diff_illum),
            t(14, tg.spec_illum),
            t(15, motion),
            t(16, tg.geo[cur]),
            t(17, tg.geo[prev]),
            t(18, dn.hist_diff[prev]),
            t(19, dn.hist_spec[prev]),
            t(20, dn.mom[prev]),
            t(21, tg.normal),
            w(22, dn.hist_diff[cur]),
            w(23, dn.hist_spec[cur]),
            w(24, dn.mom[cur]),
        ]);
        gpu.dispatch(self.dn_temporal, &b, groups);
        let (mut d, mut sp) = (dn.hist_diff[cur], dn.hist_spec[cur]);
        for (i, step) in self.step_bufs.iter().enumerate() {
            let dst = i & 1;
            let mut b = base.to_vec();
            b.extend([
                t(13, d),
                t(14, sp),
                t(16, tg.geo[cur]),
                t(26, dn.mom[cur]),
                Bind::new(0, 25, uniform(*step, 16)),
                w(22, dn.filt_diff[dst]),
                w(23, dn.filt_spec[dst]),
            ]);
            gpu.dispatch(self.dn_atrous, &b, groups);
            d = dn.filt_diff[dst];
            sp = dn.filt_spec[dst];
        }
        let mut b = base.to_vec();
        b.extend([t(13, d), t(14, sp), t(27, tg.diff_albedo), t(28, tg.spec_albedo), w(29, tg.final_color)]);
        gpu.dispatch(self.dn_remod, &b, groups);
        gpu.end_timer();
    }

    /// Takes an externally denoised colour (DLSS Ray Reconstruction's
    /// output: `Rgba16Float`, render resolution, linear HDR like
    /// [`PtViewOutputs::color`]) as this frame's final colour (timer phase
    /// "pt_denoise"). It also lights the next frame's further bounces.
    pub fn accept_denoised(&mut self, gpu: &mut dyn RtGpu, image: Image) {
        gpu.timer("pt_denoise");
        gpu.copy_image(image, self.targets.final_color);
        gpu.end_timer();
        // Ray Reconstruction kept on: free the own denoiser's images.
        self.external_run = self.external_run.saturating_add(1);
        if self.external_run == 120 {
            if let Some(d) = self.targets.dn.take() {
                d.destroy(gpu);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_match_the_shaders() {
        assert_eq!(std::mem::size_of::<GpuParams>(), 160);
        assert_eq!(std::mem::size_of::<GpuLight>(), 32);
    }

    #[test]
    fn tune_overrides_apply() {
        let s = PtSettings::default().with_tune("ptsamples=2,ptbounces=5,restir=0,fill=0.25,exposure=1.5,skyb=0.9,ptlights=4,unknown=3,sun=0.1");
        assert_eq!((s.samples, s.bounces, s.restir, s.max_lights_per_pixel), (2, 2, false, 4));
        assert_eq!((s.fill, s.exposure), (0.25, 1.5));
        assert_eq!(s.sky_color, Some([0.5, 0.5, 0.9]));
        assert!(s.rays_per_pixel() > 1.0);
        assert_eq!(linear([1.0, 0.0, 0.5])[0], 1.0);
    }
}
