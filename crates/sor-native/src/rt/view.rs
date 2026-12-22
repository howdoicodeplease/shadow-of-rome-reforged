//! One view's ray tracing passes and history.
//!
//! Per frame: trace (noisy, trace resolution) -> temporal accumulation ->
//! a-trous filter (four runs) -> resolve (full resolution). A flat screen
//! has one [`RtView`]; VR has one per eye, sharing the [`RtScene`].
//!
//! ## What the forward pass must provide (the thin prepass)
//!
//! - `depth`: the scene depth buffer (`Depth32Float`, sampled). It must be the
//!   depth of the triangle itself: a parallax pixel depth offset would start
//!   rays under the surface the acceleration structure holds.
//! - `normal_rough`: [`PREPASS_NORMAL_FORMAT`], `rg` = octahedral world
//!   normal (`pbr_oct_encode`), `b` = perceptual roughness, `a` = metallic.
//! - `motion` (optional): the motion-vector target the upscalers already
//!   use, previous minus current position.
//!
//! and what it gets back: [`RtOutputs`], to be combined with
//! `pbr_combine` in `pbr.wgsl`.

use bytemuck::{Pod, Zeroable};

use super::gpu::{uniform, Bind, Buffer, BufferUsage, Format, Image, ImageDesc, ImageUsage, Pipeline, Res, RtGpu};
use super::{RtLight, RtLightKind, RtScene, RtSettings};
use crate::items::Mat4;

/// Format of the prepass's normal and roughness target.
pub const PREPASS_NORMAL_FORMAT: Format = Format::Rgba16Float;

const VIS_FORMAT: Format = Format::Rgba8Unorm;
const HDR_FORMAT: Format = Format::Rgba16Float;

const COMMON: &str = concat!(include_str!("../backend/pbr.wgsl"), "\n", include_str!("../backend/rt_common.wgsl"), "\n");

/// This frame's inputs for one view.
pub struct RtFrameInput<'a> {
    pub depth: Image,
    pub normal_rough: Image,
    pub motion: Option<Image>,
    /// Full-resolution texel `(x, y, depth, 1)` to homogeneous world
    /// ([`super::world_from_pixel`]).
    pub world_from_pixel: Mat4,
    /// World to last frame's texel and depth ([`super::pixel_from_world`]
    /// of last frame's camera). Used to find history when there are no
    /// motion vectors, and to pick up last frame's bounce light at ray
    /// hits.
    pub prev_pixel_from_world: Mat4,
    pub camera_position: [f32; 3],
    /// The depth-buffer value of a pixel nothing was drawn to.
    pub depth_clear: f32,
    /// Texels per unit of the motion target (the internal resolution scale
    /// when motion is in GS pixels).
    pub motion_scale: f32,
    /// At most four; the first `RtSettings::shadow_lights` get shadow rays.
    pub lights: &'a [RtLight],
    /// Radiance of rays that leave the scene, and the bounce light assumed
    /// where nothing better is known (the game's ambient colour).
    pub ambient: [f32; 3],
    /// Drop all history (camera cut, area load).
    pub reset_history: bool,
    /// Real lights stand in for the level's stored light
    /// ([`super::relight`]): `lights` are the sun, then the rest.
    pub room: Option<super::relight::AreaLight>,
}

/// What the screen-space tracer ([`RtView::render_screen`]) reads in place
/// of the acceleration structures: the picture as drawn so far (hit colour
/// for reflections) and the camera's forward matrix (to step rays across
/// the depth buffer).
pub struct ScreenTrace {
    /// The scene colour, full resolution, sampled.
    pub color: Image,
    /// World to full-resolution texel and depth before the divide
    /// ([`super::pixel_from_world`]).
    pub pixel_from_world: Mat4,
}

/// `ScreenFrame` in `rt_screen.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuScreen {
    pixel_from_world: Mat4,
    /// Reflection march steps, refine steps, surface thickness (world
    /// units), edge fade (share of the picture).
    march: [f32; 4],
}

const SCREEN_SIZE: u64 = std::mem::size_of::<GpuScreen>() as u64;

/// The textures the forward pass samples, full resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtOutputs {
    /// `rgb` = visibility of lights 0, 1, 2 (1 = lit); `a` = ambient
    /// occlusion (1 = open).
    pub visibility: Image,
    /// `rgb` = bounce light: multiply by albedo. Equals the ambient colour
    /// where bounce light is off.
    pub irradiance: Image,
    /// `rgb` = radiance along the mirror direction; `a` = hit distance, or
    /// -1 where the surface was too rough for a ray and this is the bounce
    /// light instead.
    pub reflection: Image,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuLight {
    pos_dir: [f32; 4],
    color: [f32; 4],
}

/// `RtFrame` in `rt_common.wgsl`.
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

const FLAG_SHADOWS: u32 = 1;
const FLAG_AO: u32 = 2;
const FLAG_GI: u32 = 4;
const FLAG_REFLECTIONS: u32 = 8;
const FLAG_FEEDBACK: u32 = 16;
const FLAG_MOTION: u32 = 32;
const FLAG_DENOISE: u32 = 64;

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

/// The set of textures one signal family needs at trace resolution.
struct Targets {
    raw_vis: Image,
    raw_gi: Image,
    raw_refl: Image,
    /// Ping-pong history: `[frame parity]`.
    hist_vis: [Image; 2],
    hist_gi: [Image; 2],
    hist_refl: [Image; 2],
    hist_var: [Image; 2],
    geo: [Image; 2],
    /// A-trous scratch: `[ping-pong]`.
    filt_vis: [Image; 2],
    filt_gi: [Image; 2],
    filt_refl: [Image; 2],
    out_vis: Image,
    out_irr: Image,
    out_refl: Image,
    dummy_motion: Image,
}

impl Targets {
    fn new(gpu: &mut dyn RtGpu, full: [u32; 2], trace: [u32; 2]) -> Self {
        let mut t = |label: &str, format| tex(gpu, label, trace, format);
        let raw_vis = t("rt raw vis", VIS_FORMAT);
        let raw_gi = t("rt raw gi", HDR_FORMAT);
        let raw_refl = t("rt raw refl", HDR_FORMAT);
        let hist_vis = [t("rt hist vis", VIS_FORMAT), t("rt hist vis", VIS_FORMAT)];
        let hist_gi = [t("rt hist gi", HDR_FORMAT), t("rt hist gi", HDR_FORMAT)];
        let hist_refl = [t("rt hist refl", HDR_FORMAT), t("rt hist refl", HDR_FORMAT)];
        let hist_var = [t("rt hist var", HDR_FORMAT), t("rt hist var", HDR_FORMAT)];
        let geo = [t("rt geo", HDR_FORMAT), t("rt geo", HDR_FORMAT)];
        let filt_vis = [t("rt filt vis", VIS_FORMAT), t("rt filt vis", VIS_FORMAT)];
        let filt_gi = [t("rt filt gi", HDR_FORMAT), t("rt filt gi", HDR_FORMAT)];
        let filt_refl = [t("rt filt refl", HDR_FORMAT), t("rt filt refl", HDR_FORMAT)];
        Targets {
            raw_vis,
            raw_gi,
            raw_refl,
            hist_vis,
            hist_gi,
            hist_refl,
            hist_var,
            geo,
            filt_vis,
            filt_gi,
            filt_refl,
            out_vis: tex(gpu, "rt visibility", full, VIS_FORMAT),
            out_irr: tex(gpu, "rt irradiance", full, HDR_FORMAT),
            out_refl: tex(gpu, "rt reflection", full, HDR_FORMAT),
            dummy_motion: tex(gpu, "rt no motion", [1, 1], HDR_FORMAT),
        }
    }

    fn all(&self) -> Vec<Image> {
        let mut v = vec![self.raw_vis, self.raw_gi, self.raw_refl, self.out_vis, self.out_irr, self.out_refl, self.dummy_motion];
        for p in [&self.hist_vis, &self.hist_gi, &self.hist_refl, &self.hist_var, &self.geo, &self.filt_vis, &self.filt_gi, &self.filt_refl] {
            v.extend_from_slice(p);
        }
        v
    }

    fn destroy(&self, gpu: &mut dyn RtGpu) {
        for i in self.all() {
            gpu.destroy_image(i);
        }
    }
}

pub struct RtView {
    settings: RtSettings,
    size: [u32; 2],
    trace_size: [u32; 2],
    targets: Targets,
    frame_buf: Buffer,
    iter_bufs: [Buffer; 4],
    /// The ray-query trace pass (made at the first traced frame: it needs
    /// a backend with ray queries).
    trace: Option<Pipeline>,
    /// The screen-space trace pass and its uniform (made at the first
    /// screen-space frame; any backend).
    screen: Option<(Pipeline, Buffer)>,
    temporal: Pipeline,
    atrous: Pipeline,
    resolve: Pipeline,
    frame_index: u32,
    /// History is empty (first frame, resize, settings change).
    fresh: bool,
}

/// The view's shader sources (one text per source, so
/// [`super::game::GameRt::warm`] prepares exactly what is asked for later).
pub(super) mod sources {
    use super::COMMON;

    pub fn temporal() -> String {
        format!("{COMMON}{}", include_str!("../backend/rt_temporal.wgsl"))
    }

    pub fn atrous() -> String {
        format!("{COMMON}{}", include_str!("../backend/rt_atrous.wgsl"))
    }

    pub fn resolve() -> String {
        format!("{COMMON}{}", include_str!("../backend/rt_resolve.wgsl"))
    }

    pub fn trace() -> String {
        format!("enable wgpu_ray_query;\n{COMMON}{}", include_str!("../backend/rt_trace.wgsl"))
    }

    pub fn screen() -> String {
        format!("{COMMON}{}", include_str!("../backend/rt_screen.wgsl"))
    }
}

const FRAME_SIZE: u64 = std::mem::size_of::<GpuFrame>() as u64;

fn t(binding: u32, image: Image) -> Bind {
    Bind::new(0, binding, Res::Texture(image))
}

fn w(binding: u32, image: Image) -> Bind {
    Bind::new(0, binding, Res::StorageImage(image))
}

impl RtView {
    /// `size` is the scene's render resolution in texels (the prepass's
    /// size). [`Self::render`] needs a backend that traces rays
    /// ([`RtGpu::ray_tracing`]); [`Self::render_screen`] runs on any.
    pub fn new(gpu: &mut dyn RtGpu, size: [u32; 2], settings: RtSettings) -> Self {
        let trace_size = Self::trace_size_for(size, &settings);
        let iter_bufs = std::array::from_fn(|i| {
            let b = gpu.create_buffer("rt atrous step", 16, BufferUsage::UNIFORM);
            gpu.write_buffer(b, 0, bytemuck::cast_slice(&[1u32 << i, i as u32, 0, 0]));
            b
        });
        RtView {
            settings,
            size,
            trace_size,
            targets: Targets::new(gpu, size, trace_size),
            frame_buf: gpu.create_buffer("rt frame", FRAME_SIZE, BufferUsage::UNIFORM),
            iter_bufs,
            trace: None,
            screen: None,
            temporal: gpu.compute_pipeline("rt temporal", &sources::temporal(), "main"),
            atrous: gpu.compute_pipeline("rt atrous", &sources::atrous(), "main"),
            resolve: gpu.compute_pipeline("rt resolve", &sources::resolve(), "main"),
            frame_index: 0,
            fresh: true,
        }
    }

    /// Frees the view's GPU objects.
    pub fn destroy(&self, gpu: &mut dyn RtGpu) {
        self.targets.destroy(gpu);
        gpu.destroy_buffer(self.frame_buf);
        if let Some((_, b)) = self.screen {
            gpu.destroy_buffer(b);
        }
        for b in self.iter_bufs {
            gpu.destroy_buffer(b);
        }
    }

    fn trace_size_for(size: [u32; 2], settings: &RtSettings) -> [u32; 2] {
        if settings.half_res {
            [size[0].div_ceil(2), size[1].div_ceil(2)]
        } else {
            size
        }
    }

    pub fn settings(&self) -> &RtSettings {
        &self.settings
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// Changes the settings; history restarts when the trace resolution
    /// changes.
    pub fn set_settings(&mut self, gpu: &mut dyn RtGpu, settings: RtSettings) {
        let trace = Self::trace_size_for(self.size, &settings);
        if trace != self.trace_size {
            self.trace_size = trace;
            self.targets.destroy(gpu);
            self.targets = Targets::new(gpu, self.size, trace);
            self.fresh = true;
        }
        self.settings = settings;
    }

    /// Call when the render resolution changes.
    pub fn resize(&mut self, gpu: &mut dyn RtGpu, size: [u32; 2]) {
        if size != self.size {
            self.size = size;
            self.trace_size = Self::trace_size_for(size, &self.settings);
            self.targets.destroy(gpu);
            self.targets = Targets::new(gpu, size, self.trace_size);
            self.fresh = true;
        }
    }

    pub fn outputs(&self) -> RtOutputs {
        RtOutputs { visibility: self.targets.out_vis, irradiance: self.targets.out_irr, reflection: self.targets.out_refl }
    }

    /// Records this frame's passes. [`RtScene::build`] must have been
    /// recorded first. With GPU timers on, phases are "trace", "temporal",
    /// "atrous" and "resolve".
    pub fn render(&mut self, gpu: &mut dyn RtGpu, scene: &RtScene, input: &RtFrameInput) {
        self.run(gpu, Tracer::Rays(scene), input);
    }

    /// The same passes with the screen-space tracer instead of rays (no
    /// acceleration structures, any GPU): ambient occlusion and reflections
    /// are found by stepping through the depth buffer, reflections take
    /// their colour from `screen.color`. Shadows and bounce light need
    /// rays, so they stay off here whatever the settings say. Same phases
    /// and outputs as [`Self::render`].
    pub fn render_screen(&mut self, gpu: &mut dyn RtGpu, input: &RtFrameInput, screen: &ScreenTrace) {
        self.run(gpu, Tracer::Screen(screen), input);
    }

    fn run(&mut self, gpu: &mut dyn RtGpu, tracer: Tracer, input: &RtFrameInput) {
        let mut s = self.settings;
        if matches!(tracer, Tracer::Screen(_)) {
            s.shadows = false;
            s.gi = false;
        }
        let div = if s.half_res { 2u32 } else { 1 };
        // Half-resolution tracing visits a different pixel of each 2x2
        // block every frame, so four frames cover every pixel.
        const ORDER: [[u32; 2]; 4] = [[0, 0], [1, 1], [1, 0], [0, 1]];
        let sub = if div == 2 { ORDER[(self.frame_index % 4) as usize] } else { [0, 0] };
        let reset = input.reset_history || self.fresh;

        let mut flags = 0;
        for (on, bit) in [
            (s.shadows, FLAG_SHADOWS),
            (s.ao, FLAG_AO),
            (s.gi, FLAG_GI),
            (s.reflections, FLAG_REFLECTIONS),
            (s.multi_bounce && s.gi, FLAG_FEEDBACK),
            (input.motion.is_some(), FLAG_MOTION),
            (s.denoise, FLAG_DENOISE),
        ] {
            if on {
                flags |= bit;
            }
        }
        let mut lights = [GpuLight::zeroed(); super::relight::FRAME_LIGHTS];
        let count = input.lights.len().min(if input.room.is_some() { super::relight::FRAME_LIGHTS } else { 4 });
        for (g, l) in lights.iter_mut().zip(input.lights) {
            match l.kind {
                RtLightKind::Directional { to_light, angular_radius } => {
                    g.pos_dir = [to_light[0], to_light[1], to_light[2], 0.0];
                    g.color = [l.color[0], l.color[1], l.color[2], angular_radius];
                }
                RtLightKind::Point { position, range, .. } => {
                    g.pos_dir = [position[0], position[1], position[2], 1.0];
                    g.color = [l.color[0], l.color[1], l.color[2], 1.0 / range.max(1e-6)];
                }
                RtLightKind::Window { position, facing, radius } => {
                    let (w, yaw) = super::relight::window_words(facing, radius);
                    g.pos_dir = [position[0], position[1], position[2], w];
                    g.color = [l.color[0], l.color[1], l.color[2], yaw];
                }
            }
        }
        let frame = GpuFrame {
            world_from_pixel: input.world_from_pixel,
            prev_pixel_from_world: input.prev_pixel_from_world,
            camera: [input.camera_position[0], input.camera_position[1], input.camera_position[2], input.depth_clear],
            size: [self.size[0] as f32, self.size[1] as f32, self.trace_size[0] as f32, self.trace_size[1] as f32],
            p0: [s.ao_radius, s.max_distance, s.reflection_max_roughness, s.bias],
            p1: [input.motion_scale, s.firefly_clamp, s.prelit_gain, s.history.max(1.0)],
            ambient: [input.ambient[0], input.ambient[1], input.ambient[2], 0.0],
            counts: [self.frame_index, count as u32, flags, div],
            extra: [sub[0], sub[1], s.shadow_lights.min(3), reset as u32],
            lights,
            room: input.room.map_or(super::relight::GpuRoom::zeroed(), |r| r.gpu()),
        };
        gpu.write_buffer(self.frame_buf, 0, bytemuck::bytes_of(&frame));

        let t_ = &self.targets;
        let cur = (self.frame_index & 1) as usize;
        let prev = cur ^ 1;
        let fb = Bind::new(0, 0, uniform(self.frame_buf, FRAME_SIZE));
        let groups = [self.trace_size[0].div_ceil(8), self.trace_size[1].div_ceil(8), 1];

        // 1. Trace.
        gpu.timer("trace");
        let mut binds = vec![
            fb,
            t(1, input.depth),
            t(2, input.normal_rough),
            w(3, t_.raw_vis),
            w(4, t_.raw_gi),
            w(5, t_.raw_refl),
            w(6, t_.geo[cur]),
            t(7, t_.hist_gi[prev]),
            t(8, t_.geo[prev]),
        ];
        match tracer {
            Tracer::Rays(scene) => {
                let trace = *self.trace.get_or_insert_with(|| {
                    gpu.compute_pipeline("rt trace", &sources::trace(), "main")
                });
                binds.extend(scene.binds(1));
                gpu.dispatch(trace, &binds, groups);
            }
            Tracer::Screen(sc) => {
                let (pipeline, buf) = *self.screen.get_or_insert_with(|| {
                    let p = gpu.compute_pipeline("rt screen trace", &sources::screen(), "main");
                    (p, gpu.create_buffer("rt screen frame", SCREEN_SIZE, BufferUsage::UNIFORM))
                });
                let tune = ScreenTune::get();
                let g = GpuScreen { pixel_from_world: sc.pixel_from_world, march: [tune.steps, tune.refine, tune.thickness, tune.edge] };
                gpu.write_buffer(buf, 0, bytemuck::bytes_of(&g));
                binds.push(t(9, sc.color));
                binds.push(Bind::new(0, 10, uniform(buf, SCREEN_SIZE)));
                gpu.dispatch(pipeline, &binds, groups);
            }
        }

        // 2 and 3. Denoise: temporal accumulation, then the a-trous runs.
        let (mut vis, mut gi, mut refl) = (t_.raw_vis, t_.raw_gi, t_.raw_refl);
        if s.denoise {
            gpu.timer("temporal");
            gpu.dispatch(
                self.temporal,
                &[
                    fb,
                    t(1, t_.raw_vis),
                    t(2, t_.raw_gi),
                    t(3, t_.raw_refl),
                    t(4, t_.geo[cur]),
                    t(5, t_.geo[prev]),
                    t(6, t_.hist_vis[prev]),
                    t(7, t_.hist_gi[prev]),
                    t(8, t_.hist_refl[prev]),
                    t(9, t_.hist_var[prev]),
                    t(10, input.motion.unwrap_or(t_.dummy_motion)),
                    t(11, input.depth),
                    w(12, t_.hist_vis[cur]),
                    w(13, t_.hist_gi[cur]),
                    w(14, t_.hist_refl[cur]),
                    w(15, t_.hist_var[cur]),
                ],
                groups,
            );
            vis = t_.hist_vis[cur];
            gi = t_.hist_gi[cur];
            refl = t_.hist_refl[cur];
            // Shadows, AO and reflections stop after two runs; only bounce
            // light takes all four.
            gpu.timer("atrous");
            let runs = if s.gi { self.iter_bufs.len() } else { 2 };
            for (i, step) in self.iter_bufs.iter().enumerate().take(runs) {
                let dst = i & 1;
                gpu.dispatch(
                    self.atrous,
                    &[
                        fb,
                        t(1, vis),
                        t(2, gi),
                        t(3, refl),
                        t(4, t_.geo[cur]),
                        t(5, t_.hist_var[cur]),
                        w(6, t_.filt_vis[dst]),
                        w(7, t_.filt_gi[dst]),
                        w(8, t_.filt_refl[dst]),
                        Bind::new(0, 9, uniform(*step, 16)),
                    ],
                    groups,
                );
                vis = t_.filt_vis[dst];
                gi = t_.filt_gi[dst];
                refl = t_.filt_refl[dst];
            }
        }

        // 4. Resolve to full resolution.
        gpu.timer("resolve");
        gpu.dispatch(
            self.resolve,
            &[
                fb,
                t(1, input.depth),
                t(2, input.normal_rough),
                t(3, vis),
                t(4, gi),
                t(5, refl),
                t(6, t_.geo[cur]),
                w(7, t_.out_vis),
                w(8, t_.out_irr),
                w(9, t_.out_refl),
            ],
            [self.size[0].div_ceil(8), self.size[1].div_ceil(8), 1],
        );
        gpu.end_timer();

        self.frame_index = self.frame_index.wrapping_add(1);
        self.fresh = false;
    }
}

enum Tracer<'a> {
    Rays(&'a RtScene),
    Screen(&'a ScreenTrace),
}

/// Screen-space tracer knobs: `SOR_SSR_TUNE=steps=32,refine=5,thick=40,edge=0.08`.
#[derive(Clone, Copy)]
struct ScreenTune {
    steps: f32,
    refine: f32,
    thickness: f32,
    edge: f32,
}

impl ScreenTune {
    fn get() -> Self {
        static T: std::sync::OnceLock<ScreenTune> = std::sync::OnceLock::new();
        *T.get_or_init(|| {
            let mut t = ScreenTune { steps: 32.0, refine: 5.0, thickness: 40.0, edge: 0.08 };
            if let Ok(v) = std::env::var("SOR_SSR_TUNE") {
                for kv in v.split(',') {
                    let mut it = kv.splitn(2, '=');
                    let (Some(k), Some(x)) = (it.next(), it.next().and_then(|x| x.trim().parse::<f32>().ok())) else { continue };
                    match k.trim() {
                        "steps" => t.steps = x.clamp(4.0, 128.0),
                        "refine" => t.refine = x.clamp(0.0, 10.0),
                        "thick" => t.thickness = x.max(1.0),
                        "edge" => t.edge = x.clamp(0.0, 0.5),
                        _ => {}
                    }
                }
            }
            t
        })
    }
}
