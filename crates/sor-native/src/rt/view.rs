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

use super::{RtLight, RtLightKind, RtScene, RtSettings};
use crate::items::Mat4;

/// Format of the prepass's normal and roughness target.
pub const PREPASS_NORMAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

const VIS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

const COMMON: &str = concat!(include_str!("../backend/pbr.wgsl"), "\n", include_str!("../backend/rt_common.wgsl"), "\n");

/// This frame's inputs for one view.
pub struct RtFrameInput<'a> {
    pub depth: &'a wgpu::TextureView,
    pub normal_rough: &'a wgpu::TextureView,
    pub motion: Option<&'a wgpu::TextureView>,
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
}

/// The textures the forward pass samples, full resolution.
pub struct RtOutputs<'a> {
    /// `rgb` = visibility of lights 0, 1, 2 (1 = lit); `a` = ambient
    /// occlusion (1 = open).
    pub visibility: &'a wgpu::TextureView,
    /// `rgb` = bounce light: multiply by albedo. Equals the ambient colour
    /// where bounce light is off.
    pub irradiance: &'a wgpu::TextureView,
    /// `rgb` = radiance along the mirror direction; `a` = hit distance, or
    /// -1 where the surface was too rough for a ray and this is the bounce
    /// light instead.
    pub reflection: &'a wgpu::TextureView,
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
    lights: [GpuLight; 4],
}

const FLAG_SHADOWS: u32 = 1;
const FLAG_AO: u32 = 2;
const FLAG_GI: u32 = 4;
const FLAG_REFLECTIONS: u32 = 8;
const FLAG_FEEDBACK: u32 = 16;
const FLAG_MOTION: u32 = 32;
const FLAG_DENOISE: u32 = 64;

struct Tex {
    #[allow(dead_code)]
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

fn tex(device: &wgpu::Device, label: &str, size: [u32; 2], format: wgpu::TextureFormat) -> Tex {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size[0].max(1), height: size[1].max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&Default::default());
    Tex { texture, view }
}

/// The set of textures one signal family needs at trace resolution.
struct Targets {
    raw_vis: Tex,
    raw_gi: Tex,
    raw_refl: Tex,
    /// Ping-pong history: `[frame parity]`.
    hist_vis: [Tex; 2],
    hist_gi: [Tex; 2],
    hist_refl: [Tex; 2],
    hist_var: [Tex; 2],
    geo: [Tex; 2],
    /// A-trous scratch: `[ping-pong]`.
    filt_vis: [Tex; 2],
    filt_gi: [Tex; 2],
    filt_refl: [Tex; 2],
    out_vis: Tex,
    out_irr: Tex,
    out_refl: Tex,
    dummy_motion: Tex,
}

impl Targets {
    fn new(device: &wgpu::Device, full: [u32; 2], trace: [u32; 2]) -> Self {
        let t = |label: &str, format| tex(device, label, trace, format);
        let pair = |label: &str, format| [tex(device, label, trace, format), tex(device, label, trace, format)];
        Targets {
            raw_vis: t("rt raw vis", VIS_FORMAT),
            raw_gi: t("rt raw gi", HDR_FORMAT),
            raw_refl: t("rt raw refl", HDR_FORMAT),
            hist_vis: pair("rt hist vis", VIS_FORMAT),
            hist_gi: pair("rt hist gi", HDR_FORMAT),
            hist_refl: pair("rt hist refl", HDR_FORMAT),
            hist_var: pair("rt hist var", HDR_FORMAT),
            geo: pair("rt geo", HDR_FORMAT),
            filt_vis: pair("rt filt vis", VIS_FORMAT),
            filt_gi: pair("rt filt gi", HDR_FORMAT),
            filt_refl: pair("rt filt refl", HDR_FORMAT),
            out_vis: tex(device, "rt visibility", full, VIS_FORMAT),
            out_irr: tex(device, "rt irradiance", full, HDR_FORMAT),
            out_refl: tex(device, "rt reflection", full, HDR_FORMAT),
            dummy_motion: tex(device, "rt no motion", [1, 1], HDR_FORMAT),
        }
    }
}

pub struct RtView {
    device: wgpu::Device,
    queue: wgpu::Queue,
    settings: RtSettings,
    size: [u32; 2],
    trace_size: [u32; 2],
    targets: Targets,
    frame_buf: wgpu::Buffer,
    iter_bufs: [wgpu::Buffer; 4],
    trace: wgpu::ComputePipeline,
    temporal: wgpu::ComputePipeline,
    atrous: wgpu::ComputePipeline,
    resolve: wgpu::ComputePipeline,
    frame_index: u32,
    /// History is empty (first frame, resize, settings change).
    fresh: bool,
}

fn pipeline(device: &wgpu::Device, label: &str, source: String) -> wgpu::ComputePipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(source.into()) });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(label),
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    })
}

fn view_entry(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) }
}

impl RtView {
    /// `size` is the scene's render resolution in texels (the prepass's
    /// size). The device must have been created with
    /// `sor_rt_token::FEATURES`.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, size: [u32; 2], settings: RtSettings) -> Self {
        use wgpu::util::DeviceExt;
        let trace_size = Self::trace_size_for(size, &settings);
        let iter_bufs = std::array::from_fn(|i| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("rt atrous step"),
                contents: bytemuck::cast_slice(&[1u32 << i, i as u32, 0, 0]),
                usage: wgpu::BufferUsages::UNIFORM,
            })
        });
        RtView {
            device: device.clone(),
            queue: queue.clone(),
            settings,
            size,
            trace_size,
            targets: Targets::new(device, size, trace_size),
            frame_buf: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("rt frame"),
                size: std::mem::size_of::<GpuFrame>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            iter_bufs,
            trace: pipeline(device, "rt trace", format!("enable wgpu_ray_query;\n{COMMON}{}", include_str!("../backend/rt_trace.wgsl"))),
            temporal: pipeline(device, "rt temporal", format!("{COMMON}{}", include_str!("../backend/rt_temporal.wgsl"))),
            atrous: pipeline(device, "rt atrous", format!("{COMMON}{}", include_str!("../backend/rt_atrous.wgsl"))),
            resolve: pipeline(device, "rt resolve", format!("{COMMON}{}", include_str!("../backend/rt_resolve.wgsl"))),
            frame_index: 0,
            fresh: true,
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
    pub fn set_settings(&mut self, settings: RtSettings) {
        let trace = Self::trace_size_for(self.size, &settings);
        if trace != self.trace_size {
            self.trace_size = trace;
            self.targets = Targets::new(&self.device, self.size, trace);
            self.fresh = true;
        }
        self.settings = settings;
    }

    /// Call when the render resolution changes.
    pub fn resize(&mut self, size: [u32; 2]) {
        if size != self.size {
            self.size = size;
            self.trace_size = Self::trace_size_for(size, &self.settings);
            self.targets = Targets::new(&self.device, size, self.trace_size);
            self.fresh = true;
        }
    }

    pub fn outputs(&self) -> RtOutputs<'_> {
        RtOutputs { visibility: &self.targets.out_vis.view, irradiance: &self.targets.out_irr.view, reflection: &self.targets.out_refl.view }
    }

    /// The output textures themselves, for read-back in tests and tools:
    /// visibility, irradiance, reflection.
    pub fn output_textures(&self) -> [&wgpu::Texture; 3] {
        [&self.targets.out_vis.texture, &self.targets.out_irr.texture, &self.targets.out_refl.texture]
    }

    /// Encodes this frame's passes. [`RtScene::build`] must have been
    /// encoded first (same encoder, or an earlier one).
    pub fn render(&mut self, encoder: &mut wgpu::CommandEncoder, scene: &RtScene, input: &RtFrameInput) {
        self.render_stamped(encoder, scene, input, None);
    }

    /// [`Self::render`], writing GPU timestamps `base`, `base + 1` and
    /// `base + 2` after the trace, the temporal pass and the a-trous runs
    /// (needs `TIMESTAMP_QUERY_INSIDE_ENCODERS`).
    pub fn render_stamped(&mut self, encoder: &mut wgpu::CommandEncoder, scene: &RtScene, input: &RtFrameInput, stamps: Option<(&wgpu::QuerySet, u32)>) {
        let stamp = |encoder: &mut wgpu::CommandEncoder, k: u32| {
            if let Some((set, base)) = stamps {
                encoder.write_timestamp(set, base + k);
            }
        };
        let s = self.settings;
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
        let mut lights = [GpuLight::zeroed(); 4];
        let count = input.lights.len().min(4);
        for (g, l) in lights.iter_mut().zip(input.lights) {
            match l.kind {
                RtLightKind::Directional { to_light, angular_radius } => {
                    g.pos_dir = [to_light[0], to_light[1], to_light[2], 0.0];
                    g.color = [l.color[0], l.color[1], l.color[2], angular_radius];
                }
                RtLightKind::Point { position, range } => {
                    g.pos_dir = [position[0], position[1], position[2], 1.0];
                    g.color = [l.color[0], l.color[1], l.color[2], 1.0 / range.max(1e-6)];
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
        };
        self.queue.write_buffer(&self.frame_buf, 0, bytemuck::bytes_of(&frame));

        let t = &self.targets;
        let cur = (self.frame_index & 1) as usize;
        let prev = cur ^ 1;
        let frame_entry = wgpu::BindGroupEntry { binding: 0, resource: self.frame_buf.as_entire_binding() };
        let groups = [self.trace_size[0].div_ceil(8), self.trace_size[1].div_ceil(8)];

        // 1. Trace.
        let trace_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rt trace"),
            layout: &self.trace.get_bind_group_layout(0),
            entries: &[
                frame_entry.clone(),
                view_entry(1, input.depth),
                view_entry(2, input.normal_rough),
                view_entry(3, &t.raw_vis.view),
                view_entry(4, &t.raw_gi.view),
                view_entry(5, &t.raw_refl.view),
                view_entry(6, &t.geo[cur].view),
                view_entry(7, &t.hist_gi[prev].view),
                view_entry(8, &t.geo[prev].view),
            ],
        });
        let scene_bg = scene.bind_group(&self.trace.get_bind_group_layout(1));
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("rt trace"), timestamp_writes: None });
            pass.set_pipeline(&self.trace);
            pass.set_bind_group(0, &trace_bg, &[]);
            pass.set_bind_group(1, &scene_bg, &[]);
            pass.dispatch_workgroups(groups[0], groups[1], 1);
        }

        stamp(encoder, 0);
        // 2 and 3. Denoise: temporal accumulation, then the a-trous runs.
        let (mut vis, mut gi, mut refl) = (&t.raw_vis.view, &t.raw_gi.view, &t.raw_refl.view);
        if !s.denoise {
            stamp(encoder, 1);
        }
        if s.denoise {
            let temporal_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("rt temporal"),
                layout: &self.temporal.get_bind_group_layout(0),
                entries: &[
                    frame_entry.clone(),
                    view_entry(1, &t.raw_vis.view),
                    view_entry(2, &t.raw_gi.view),
                    view_entry(3, &t.raw_refl.view),
                    view_entry(4, &t.geo[cur].view),
                    view_entry(5, &t.geo[prev].view),
                    view_entry(6, &t.hist_vis[prev].view),
                    view_entry(7, &t.hist_gi[prev].view),
                    view_entry(8, &t.hist_refl[prev].view),
                    view_entry(9, &t.hist_var[prev].view),
                    view_entry(10, input.motion.unwrap_or(&t.dummy_motion.view)),
                    view_entry(11, input.depth),
                    view_entry(12, &t.hist_vis[cur].view),
                    view_entry(13, &t.hist_gi[cur].view),
                    view_entry(14, &t.hist_refl[cur].view),
                    view_entry(15, &t.hist_var[cur].view),
                ],
            });
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("rt temporal"), timestamp_writes: None });
                pass.set_pipeline(&self.temporal);
                pass.set_bind_group(0, &temporal_bg, &[]);
                pass.dispatch_workgroups(groups[0], groups[1], 1);
            }
            stamp(encoder, 1);
            vis = &t.hist_vis[cur].view;
            gi = &t.hist_gi[cur].view;
            refl = &t.hist_refl[cur].view;
            // Shadows, AO and reflections stop after two runs; only bounce
            // light takes all four.
            let runs = if s.gi { self.iter_bufs.len() } else { 2 };
            for (i, step) in self.iter_bufs.iter().enumerate().take(runs) {
                let dst = i & 1;
                let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("rt atrous"),
                    layout: &self.atrous.get_bind_group_layout(0),
                    entries: &[
                        frame_entry.clone(),
                        view_entry(1, vis),
                        view_entry(2, gi),
                        view_entry(3, refl),
                        view_entry(4, &t.geo[cur].view),
                        view_entry(5, &t.hist_var[cur].view),
                        view_entry(6, &t.filt_vis[dst].view),
                        view_entry(7, &t.filt_gi[dst].view),
                        view_entry(8, &t.filt_refl[dst].view),
                        wgpu::BindGroupEntry { binding: 9, resource: step.as_entire_binding() },
                    ],
                });
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("rt atrous"), timestamp_writes: None });
                pass.set_pipeline(&self.atrous);
                pass.set_bind_group(0, &bg, &[]);
                pass.dispatch_workgroups(groups[0], groups[1], 1);
                drop(pass);
                vis = &t.filt_vis[dst].view;
                gi = &t.filt_gi[dst].view;
                refl = &t.filt_refl[dst].view;
            }
        }

        stamp(encoder, 2);
        // 4. Resolve to full resolution.
        let resolve_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rt resolve"),
            layout: &self.resolve.get_bind_group_layout(0),
            entries: &[
                frame_entry,
                view_entry(1, input.depth),
                view_entry(2, input.normal_rough),
                view_entry(3, vis),
                view_entry(4, gi),
                view_entry(5, refl),
                view_entry(6, &t.geo[cur].view),
                view_entry(7, &t.out_vis.view),
                view_entry(8, &t.out_irr.view),
                view_entry(9, &t.out_refl.view),
            ],
        });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("rt resolve"), timestamp_writes: None });
            pass.set_pipeline(&self.resolve);
            pass.set_bind_group(0, &resolve_bg, &[]);
            pass.dispatch_workgroups(self.size[0].div_ceil(8), self.size[1].div_ceil(8), 1);
        }

        self.frame_index = self.frame_index.wrapping_add(1);
        self.fresh = false;
    }
}
