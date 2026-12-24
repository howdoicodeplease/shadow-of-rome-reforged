//! DLSS Ray Reconstruction as the path tracer's denoiser, on the Vulkan
//! ray tracing backend ([`RtVk`]).
//!
//! [`PtRrVk`] owns NGX on the renderer's device (`sor_upscale::RrSdkVk`) and
//! one RR feature at the path tracer's render size (DLAA: denoise and
//! anti-alias, no upscaling; remade when the size changes). [`PtRrVk::denoise`]
//! records RR into RtVk's open batch, between [`GameRt::render_pt`] and
//! [`GameRt::composite_pt`]: RtVk barriers before NGX reads the path tracer's
//! outputs ([`RtVk::external_commands`]) and again before its own next
//! command, and every image stays in `GENERAL` (NGX accepts that layout for
//! inputs and wants it for the output).
//!
//! [`PtDenoiser`] is the frame logic the renderer runs (and the tests): path
//! trace, then RR when it is wanted and works, else the path tracer's own
//! denoiser (`composite_pt(None)`), with one log line saying why.
//!
//! Inputs as RR gets them (`docs/native/RAY_RECONSTRUCTION.md`): the noisy
//! colour (linear HDR), diffuse and specular albedo, world normals with
//! roughness in alpha, the prepass's hardware depth (larger is nearer, 0
//! where nothing was drawn: `depth_inverted`), and motion in render pixels,
//! current minus previous (`mv_scale` -1 makes it RR's previous minus
//! current). The jitter is the scene's (`PtCamera::jitter`); the matrices
//! have none.
//!
//! On Direct3D 12, [`PtRrDx12`] does the same through NGX's D3D12 API
//! (`RtDx12` moves the images to the states NGX wants around it).
//!
//! Without the `dlss` feature every RR constructor fails, so
//! [`PtRrVk::new`] returns `Err` and [`PtDenoiser`] falls back.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use rhi_vk::Context;
use sor_native::rt::game::{GameRt, PtCamera, PtOutputs, RtTarget};
use sor_native::rt::gpu::{self as g, RtGpu};
use sor_native::rt::rr_up::{RrUp, RrUpInputs};
use sor_upscale::{RayReconstructionVk, RrFlags, RrFrame, RrImageVk, RrInputsVk, RrPreset, RrQuality, RrSdkVk, RrVkDevice};

use crate::rt_vk::RtVk;
#[cfg(windows)]
use crate::rt_dx12::RtDx12;
#[cfg(windows)]
use sor_upscale::{RayReconstructionDx12, RrInputsDx12, RrSdkDx12};

const IDENTITY: [f32; 16] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];

/// How our path tracer's outputs are encoded for RR (see the module docs).
pub const PT_RR_FLAGS: RrFlags = RrFlags {
    hdr: true,
    mv_low_res: true,
    mv_jittered: false,
    depth_inverted: true,
    roughness_in_normals_alpha: true,
    hw_depth: true,
};

/// Per-frame values of one RR evaluation that the path tracer's images do
/// not carry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RrFrameInfo {
    /// Drop RR's history (camera cut, first frame, RR just turned on).
    pub reset: bool,
    /// The projection's jitter this frame, render pixels ([0, 0]: none).
    pub jitter: [f32; 2],
    /// Column-vector matrices stored column-major (`GameRt::pt_camera`);
    /// identity when unknown (RR only needs them with specular hit
    /// distance, which we do not give yet).
    pub world_to_view: [f32; 16],
    pub view_to_clip: [f32; 16],
    /// Time since the last frame, ms (0: unknown).
    pub frame_time_ms: f32,
}

impl RrFrameInfo {
    fn camera(&mut self, c: &PtCamera) {
        self.reset |= c.reset;
        self.world_to_view = c.world_to_view;
        self.view_to_clip = c.view_to_clip;
        // The frame was traced moved by the scene's jitter; RR takes it
        // with DLSS's sign (SOR_RR_JITTER=- flips it, =0 drops it).
        self.jitter = match sor_fast::env::var("SOR_RR_JITTER").as_deref().map(str::trim) {
            Ok("0") => [0.0; 2],
            Ok("-") => [-c.jitter[0], -c.jitter[1]],
            _ => c.jitter,
        };
    }
}

impl Default for RrFrameInfo {
    fn default() -> Self {
        RrFrameInfo { reset: false, jitter: [0.0; 2], world_to_view: IDENTITY, view_to_clip: IDENTITY, frame_time_ms: 0.0 }
    }
}

/// RR's frame scalars for a picture of `size` whose motion is scaled by
/// `mv_scale`.
pub fn rr_frame(size: [u32; 2], mv_scale: [f32; 2], info: &RrFrameInfo) -> RrFrame {
    RrFrame {
        jitter: info.jitter,
        mv_scale,
        render_size: size,
        reset: info.reset,
        world_to_view: info.world_to_view,
        view_to_clip: info.view_to_clip,
        frame_time_ms: info.frame_time_ms,
        pre_exposure: 1.0,
    }
}

/// One Ray Reconstruction evaluation: inputs whose top-left `render` pixels
/// are the picture, `result` of `output` pixels.
#[derive(Clone, Copy)]
pub struct RrJob {
    pub color: g::Image,
    pub diffuse_albedo: g::Image,
    pub specular_albedo: g::Image,
    /// Roughness in alpha.
    pub normal_roughness: g::Image,
    pub depth: g::Image,
    pub motion: g::Image,
    /// Motion texels to render pixels, previous minus current.
    pub mv_scale: [f32; 2],
    pub specular_hit_distance: Option<g::Image>,
    pub color_before: Option<g::Image>,
    pub result: g::Image,
    pub render: [u32; 2],
    pub output: [u32; 2],
    pub quality: RrQuality,
}

impl RrJob {
    /// The path tracer's outputs denoised at their own size.
    fn denoise(o: &PtOutputs, result: g::Image) -> Self {
        RrJob {
            color: o.color,
            diffuse_albedo: o.diffuse_albedo,
            specular_albedo: o.specular_albedo,
            normal_roughness: o.normal_roughness,
            depth: o.depth,
            motion: o.motion,
            // Our motion is current minus previous; RR wants previous minus
            // current, both in render pixels.
            mv_scale: [-1.0, -1.0],
            specular_hit_distance: rr_spec_hit().then_some(o.specular_hit_distance),
            color_before: None,
            result,
            render: o.size,
            output: o.size,
            quality: RrQuality::Dlaa,
        }
    }

    fn reads(&self) -> Vec<g::Image> {
        let mut v = vec![self.color, self.diffuse_albedo, self.specular_albedo, self.normal_roughness, self.depth, self.motion];
        v.extend(self.specular_hit_distance);
        v.extend(self.color_before);
        v
    }
}

/// RR features kept at once (one per render and output size in use).
const RR_SIZES: usize = 2;

/// Whether the feature of the size used before may go: unused for a minute
/// of pictures, and a load is on screen (freeing it waits for the graphics
/// card, and so would making it again if the new area wanted it).
fn spare_over(kept: usize, calls: u64, switched: u64) -> bool {
    kept > 1 && switched + 3600 < calls && sor_native::warm::warming()
}

/// NGX on the renderer's device and one RR feature at the path tracer's
/// size.
pub struct PtRrVk {
    /// Keeps the device alive until NGX is shut down (field order: the
    /// feature and the SDK drop first, each waiting for the device).
    /// Features by render size, newest last (at most [`RR_SIZES`]): the
    /// game can alternate between targets of two sizes, and making a
    /// feature costs hundreds of ms, so one is kept per size.
    features: Vec<RayReconstructionVk>,
    /// Features made so far (logged).
    made: u32,
    /// Pictures cleaned so far, and at the last change of size.
    calls: u64,
    switched: u64,
    sdk: RrSdkVk,
    _ctx: Arc<Context>,
}

impl PtRrVk {
    /// Starts NGX for RR on `ctx`'s device. `Err` (with the reason) when
    /// this build has no DLSS, the device was made without RR's Vulkan
    /// extensions, or the GPU / driver cannot run RR.
    pub fn new(ctx: &Arc<Context>) -> Result<Self, String> {
        if !sor_upscale::RR_BUILT {
            return Err("this build has no DLSS (Cargo feature dlss)".into());
        }
        // RR's contract: instance and device made with its extensions.
        let inst = sor_upscale::rr_instance_extensions()?;
        if let Some(e) = inst.iter().find(|e| !ctx.instance_extensions.contains(&e.as_c_str())) {
            return Err(format!("the Vulkan instance was made without {} (DLSS-RR needs it)", e.to_string_lossy()));
        }
        // SAFETY: the context's physical device belongs to its instance.
        let dev = unsafe { sor_upscale::rr_device_extensions(&ctx.instance, ctx.physical) }?;
        if let Some(e) = dev.iter().find(|e| !ctx.device_extensions.contains(&e.as_c_str())) {
            return Err(format!("the Vulkan device was made without {} (DLSS-RR needs it)", e.to_string_lossy()));
        }
        let handles = RrVkDevice {
            instance: ctx.instance.handle(),
            physical_device: ctx.physical,
            device: ctx.device.handle(),
            get_instance_proc_addr: ctx.entry.static_fn().get_instance_proc_addr,
            get_device_proc_addr: ctx.instance.fp_v1_0().get_device_proc_addr,
        };
        let app_data: PathBuf = std::env::temp_dir().join("sor-ngx");
        // SAFETY: the handles are the context's own, which belong together;
        // the extensions were checked above; `_ctx` keeps the device alive
        // until the SDK (dropped first) is gone.
        let sdk = unsafe { RrSdkVk::new(&handles, sor_upscale::DEFAULT_PROJECT_ID, &app_data) }?;
        Ok(PtRrVk { features: Vec::new(), made: 0, calls: 0, switched: 0, sdk, _ctx: ctx.clone() })
    }

    /// Whether a feature from `render` to `output` pixels exists.
    pub fn has(&self, render: [u32; 2], output: [u32; 2]) -> bool {
        self.features.iter().any(|f| f.render_size() == render && f.output_size() == output)
    }

    /// Records RR over `job` (images made or imported by `rt`; the result
    /// Rgba16Float, storage) in `rt`'s open batch.
    /// On `Err` nothing usable was recorded: use the fallback denoiser.
    pub fn denoise(&mut self, rt: &mut RtVk, job: &RrJob, frame: &RrFrameInfo) -> Result<(), String> {
        let (size, out) = (job.render, job.output);
        if rt.image_size(job.result) != out {
            return Err(format!("the result image is {:?}, not {out:?}", rt.image_size(job.result)));
        }
        let mut inputs = job.reads();
        inputs.push(job.result);
        // Barrier after the path tracer's last command: its writes visible,
        // every image in GENERAL.
        let cb = rt.external_commands(&inputs);
        let mut reset = frame.reset;
        self.calls += 1;
        if let Some(i) = self.features.iter().position(|f| f.render_size() == size && f.output_size() == out) {
            if i + 1 < self.features.len() {
                self.switched = self.calls;
            }
            let f = self.features.remove(i);
            self.features.push(f);
        } else {
            self.switched = self.calls;
            if self.features.len() >= RR_SIZES {
                // Drop first: it waits for the device, then frees the old one.
                self.features.remove(0);
            }
            // SAFETY: `cb` is RtVk's command buffer of this device, recording
            // outside a render pass, on the context's graphics + compute
            // queue.
            let t0 = std::time::Instant::now();
            let f = unsafe { RayReconstructionVk::new(&self.sdk, cb, size, out, job.quality, rr_preset(), PT_RR_FLAGS) };
            eprintln!("rr: made {}x{} -> {}x{} in {:.1} ms", size[0], size[1], out[0], out[1], t0.elapsed().as_secs_f64() * 1000.0);
            let f = f?;
            self.made += 1;
            if self.made <= 8 {
                eprintln!("ray reconstruction: feature {} made at {}x{} -> {}x{}", self.made, size[0], size[1], out[0], out[1]);
            }
            self.features.push(f);
            reset = true;
        }
        if spare_over(self.features.len(), self.calls, self.switched) {
            self.features.remove(0);
        }
        let image = |i: g::Image| {
            let (image, view, format, size) = rt.raw_image(i);
            RrImageVk { image, view, format, size }
        };
        let i = RrInputsVk {
            color: image(job.color),
            diffuse_albedo: image(job.diffuse_albedo),
            specular_albedo: image(job.specular_albedo),
            normals: image(job.normal_roughness),
            roughness: None,
            depth: image(job.depth),
            motion: image(job.motion),
            specular_hit_distance: job.specular_hit_distance.map(image),
            specular_motion: None,
            color_before_transparency: job.color_before.map(image),
            output: image(job.result),
            frame: rr_frame(size, job.mv_scale, &RrFrameInfo { reset, ..*frame }),
        };
        let f = self.features.last_mut().expect("made above");
        // SAFETY: `cb` is recording (RtVk's open batch, after the barrier
        // above); the images are RtVk's, of this device, made sampled +
        // storage, in GENERAL, of the feature's size; RtVk frees images only
        // once the batch's timeline value is reached, so they outlive `cb`.
        // RtVk binds its own state for each of its commands afterwards.
        unsafe { f.evaluate(cb, &i) }
    }
}

/// NGX on the Direct3D 12 tracer's device and one RR feature per render
/// size (see [`PtRrVk`]). [`PtRrDx12::denoise`] records into RtDx12's open
/// list: RtDx12 moves the inputs to NON_PIXEL_SHADER_RESOURCE and the output
/// to UNORDERED_ACCESS first ([`RtDx12::external_commands`]); NGX sets its
/// own heaps and root signature, which RtDx12 sets again for its next
/// command. Features dropped while frames may still use them go to
/// RtDx12's garbage (freed once the GPU is past them).
#[cfg(windows)]
pub struct PtRrDx12 {
    features: Vec<RayReconstructionDx12>,
    made: u32,
    calls: u64,
    switched: u64,
    sdk: RrSdkDx12,
    _ctx: Arc<rhi_dx12::Context>,
}

#[cfg(windows)]
impl PtRrDx12 {
    /// Starts NGX for RR on `ctx`'s device. `Err` (with the reason) when
    /// this build has no DLSS or the GPU / driver cannot run RR.
    pub fn new(ctx: &Arc<rhi_dx12::Context>) -> Result<Self, String> {
        if !sor_upscale::RR_BUILT {
            return Err("this build has no DLSS (Cargo feature dlss)".into());
        }
        let app_data: PathBuf = std::env::temp_dir().join("sor-ngx");
        let sdk = RrSdkDx12::new(&ctx.device, sor_upscale::DEFAULT_PROJECT_ID, &app_data)?;
        Ok(PtRrDx12 { features: Vec::new(), made: 0, calls: 0, switched: 0, sdk, _ctx: ctx.clone() })
    }

    /// Whether a feature from `render` to `output` pixels exists.
    pub fn has(&self, render: [u32; 2], output: [u32; 2]) -> bool {
        self.features.iter().any(|f| f.render_size() == render && f.output_size() == output)
    }

    /// As [`PtRrVk::denoise`], on the Direct3D 12 tracer.
    pub fn denoise(&mut self, rt: &mut RtDx12, job: &RrJob, frame: &RrFrameInfo) -> Result<(), String> {
        let (size, out) = (job.render, job.output);
        if rt.image_size(job.result) != out {
            return Err(format!("the result image is {:?}, not {out:?}", rt.image_size(job.result)));
        }
        let list = rt.external_commands(&job.reads(), &[job.result]);
        let mut reset = frame.reset;
        self.calls += 1;
        if let Some(i) = self.features.iter().position(|f| f.render_size() == size && f.output_size() == out) {
            if i + 1 < self.features.len() {
                self.switched = self.calls;
            }
            let f = self.features.remove(i);
            self.features.push(f);
        } else {
            self.switched = self.calls;
            if self.features.len() >= RR_SIZES {
                let old = self.features.remove(0);
                rt.drop_when_done(Box::new(old));
            }
            // NGX records the feature's setup into the open list, ahead of
            // this frame's evaluate.
            let t0 = std::time::Instant::now();
            let f = RayReconstructionDx12::new(&self.sdk, &list, size, out, job.quality, rr_preset(), PT_RR_FLAGS);
            eprintln!("rr: made {}x{} -> {}x{} in {:.1} ms", size[0], size[1], out[0], out[1], t0.elapsed().as_secs_f64() * 1000.0);
            let f = f?;
            self.made += 1;
            if self.made <= 8 {
                eprintln!("ray reconstruction (Direct3D 12): feature {} made at {}x{} -> {}x{}", self.made, size[0], size[1], out[0], out[1]);
            }
            self.features.push(f);
            reset = true;
        }
        if spare_over(self.features.len(), self.calls, self.switched) {
            let old = self.features.remove(0);
            rt.drop_when_done(Box::new(old));
        }
        let raw = |i: g::Image| rt.raw_image(i);
        let (color, diffuse, specular, normals, depth, motion, output) = (
            raw(job.color),
            raw(job.diffuse_albedo),
            raw(job.specular_albedo),
            raw(job.normal_roughness),
            raw(job.depth),
            raw(job.motion),
            raw(job.result),
        );
        let hit = job.specular_hit_distance.map(raw);
        let before = job.color_before.map(raw);
        let i = RrInputsDx12 {
            color: &color,
            diffuse_albedo: &diffuse,
            specular_albedo: &specular,
            normals: &normals,
            roughness: None,
            depth: &depth,
            motion: &motion,
            specular_hit_distance: hit.as_ref(),
            specular_motion: None,
            color_before_transparency: before.as_ref(),
            output: &output,
            frame: rr_frame(size, job.mv_scale, &RrFrameInfo { reset, ..*frame }),
        };
        let f = self.features.last_mut().expect("made above");
        // The images are RtDx12's, freed only once the frame's fence value
        // is reached, so they outlive the list; they are in the states RR
        // wants (barriers above).
        f.evaluate(&list, &i)
    }
}

/// RR on one ray tracing backend.
pub enum RrBe {
    Vk(PtRrVk),
    #[cfg(windows)]
    Dx(PtRrDx12),
}

impl RrBe {
    /// Whether a feature from `render` to `output` pixels exists.
    pub fn has(&self, render: [u32; 2], output: [u32; 2]) -> bool {
        match self {
            RrBe::Vk(r) => r.has(render, output),
            #[cfg(windows)]
            RrBe::Dx(r) => r.has(render, output),
        }
    }
}

/// A ray tracing backend RR runs on ([`RtVk`], and `RtDx12` on Windows).
pub trait RrHost: RtGpu {
    /// Starts NGX for RR on this backend's device.
    fn start_rr(&mut self) -> Result<RrBe, String>;
    /// Records `job` (see [`PtRrVk::denoise`]).
    fn denoise(&mut self, rr: &mut RrBe, job: &RrJob, frame: &RrFrameInfo) -> Result<(), String>;
    /// Lets go of RR once the GPU no longer uses it.
    fn drop_rr(&mut self, rr: RrBe) {
        // Vulkan: RR's drop waits for the device itself.
        drop(rr);
    }
}

impl RrHost for RtVk {
    fn start_rr(&mut self) -> Result<RrBe, String> {
        PtRrVk::new(self.context()).map(RrBe::Vk)
    }

    fn denoise(&mut self, rr: &mut RrBe, job: &RrJob, frame: &RrFrameInfo) -> Result<(), String> {
        match rr {
            RrBe::Vk(r) => r.denoise(self, job, frame),
            #[cfg(windows)]
            RrBe::Dx(_) => Err("Direct3D 12 RR on the Vulkan tracer".into()),
        }
    }
}

#[cfg(windows)]
impl RrHost for RtDx12 {
    fn start_rr(&mut self) -> Result<RrBe, String> {
        PtRrDx12::new(self.context()).map(RrBe::Dx)
    }

    fn denoise(&mut self, rr: &mut RrBe, job: &RrJob, frame: &RrFrameInfo) -> Result<(), String> {
        match rr {
            RrBe::Dx(r) => r.denoise(self, job, frame),
            RrBe::Vk(_) => Err("Vulkan RR on the Direct3D 12 tracer".into()),
        }
    }

    fn drop_rr(&mut self, rr: RrBe) {
        // D3D12 features and NGX may only go once the GPU has run every list
        // with an evaluate: after the frame being recorded.
        self.drop_when_done(Box::new(rr));
    }
}

/// The renderer's path-traced frame with RR as the denoiser when it works
/// (see the module docs). Holds RR (made on the first frame that wants it),
/// the denoised image, and why RR is unavailable once it failed (so it is
/// not retried every frame).
#[derive(Default)]
pub struct PtDenoiser {
    rr: Option<RrBe>,
    unavailable: Option<String>,
    out: Option<g::Image>,
    last: Option<Instant>,
    /// RR denoised the previous frame (if not, its history is stale).
    was_active: bool,
    /// The game frame being traced (`note_tick`), and the render sizes
    /// that wait to be wanted on a few frames before a feature is made
    /// for them (`crate::settle`); None = no ticks known, made at once.
    tick: Option<u64>,
    settle: crate::settle::Settle<[u32; 2]>,
    /// The frame being traced is drawn at a size the renderer is about to
    /// leave (`hold_new_sizes`): no new feature for it.
    hold: bool,
    /// RR as the upscaler (`SOR_RR_UP`).
    up: RrUp,
    up_last: Option<Instant>,
}

/// `SOR_RR_UP=1`: Ray Reconstruction cleans and upscales the finished
/// picture in one go, in DLSS Super Resolution's place
/// (`sor_native::rt::rr_up`). Off by default: RR at the render size, then
/// Super Resolution.
pub fn rr_up_wanted() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RR_UP").is_ok_and(|v| v.trim() == "1"))
}

/// `SOR_RR_FAKE=1`: with `SOR_RR_UP=1`, a plain average over the pictures
/// takes RR's place, so the way runs on any GPU (tests).
pub fn rr_fake() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RR_FAKE").is_ok_and(|v| v.trim() == "1"))
}

/// What the display copy knows for [`PtDenoiser::up_resolve`].
#[derive(Clone, Copy, Debug)]
pub struct UpResolve {
    /// The picture is an in-between one.
    pub between: bool,
    /// RR writes into the shown picture itself: linear light, for the host
    /// to turn into display values.
    pub linear: bool,
    pub render: [u32; 2],
    pub output: [u32; 2],
    pub quality: RrQuality,
    /// Motion texels to render pixels, previous minus current.
    pub mv_scale: [f32; 2],
    pub reset: bool,
}

impl PtDenoiser {
    pub fn new() -> Self {
        Self::default()
    }

    /// Why RR is not used, once it failed (stays failed).
    pub fn unavailable(&self) -> Option<&str> {
        self.unavailable.as_deref()
    }

    /// The game frame (real frames only) the next `render` traces.
    pub fn note_tick(&mut self, tick: u64) {
        self.tick = Some(tick);
    }

    /// The next `render` is at a size that lasts this frame only (the
    /// renderer changes its render scale right after it, e.g. the full-size
    /// first 3D frame after a load): it gets the path tracer's own denoiser
    /// unless a feature for that size already exists.
    pub fn hold_new_sizes(&mut self, on: bool) {
        self.hold = on;
    }

    /// Whether RR denoised the last frame.
    pub fn active(&self) -> bool {
        self.was_active
    }

    /// Path traces `rt`'s collected items into `target` (inside a batch
    /// of `gpu`): [`GameRt::render_pt`], RR when `want_rr` and it works,
    /// [`GameRt::composite_pt`]. Returns whether anything was traced.
    pub fn render<G: RrHost>(&mut self, gpu: &mut G, rt: &mut GameRt, target: &RtTarget, want_rr: bool) -> bool {
        let now = Instant::now();
        let frame_time_ms = self.last.map_or(0.0, |t| now.duration_since(t).as_secs_f32() * 1000.0);
        self.last = Some(now);
        // While RR cleans the picture: plain random samples (`render_plain`).
        let plain = want_rr && self.unavailable.is_none();
        if !render_plain(gpu, rt, target, plain) {
            return false;
        }
        let denoised = if want_rr { self.rr(gpu, rt, frame_time_ms) } else { None };
        self.was_active = denoised.is_some();
        rt.composite_pt(gpu, target, denoised)
    }

    fn rr<G: RrHost>(&mut self, gpu: &mut G, rt: &GameRt, frame_time_ms: f32) -> Option<g::Image> {
        if self.unavailable.is_some() {
            return None;
        }
        let outputs = rt.pt_outputs()?;
        if self.rr.is_none() {
            match gpu.start_rr() {
                Ok(r) => self.rr = Some(r),
                Err(e) => return self.fail(gpu, e),
            }
        }
        // A size only seen on one frame (the full-resolution first frame
        // after a load) gets the path tracer's own denoiser, not a feature
        // of its own (crate::settle).
        let has = self.rr.as_ref().is_some_and(|r| r.has(outputs.size, outputs.size));
        if !has {
            if self.hold {
                return None;
            }
            // Under a load warm-up the held frame is drawn again and again
            // at this size (sor_native::warm): it has lasted; make it now.
            if let Some(t) = self.tick.filter(|_| !sor_native::warm::warming()) {
                if !self.settle.ready(outputs.size, t, crate::settle::stable_frames()) {
                    return None;
                }
            }
            self.settle.made(outputs.size);
        }
        let out = match self.out.filter(|&i| gpu.image_size(i) == outputs.size) {
            Some(i) => i,
            None => {
                if let Some(old) = self.out.take() {
                    gpu.destroy_image(old);
                }
                let i = gpu.create_image(&g::ImageDesc {
                    label: "pt rr output",
                    width: outputs.size[0],
                    height: outputs.size[1],
                    layers: 1,
                    format: g::Format::Rgba16Float,
                    usage: g::ImageUsage { sampled: true, storage: true, target: false },
                });
                self.out = Some(i);
                i
            }
        };
        let mut info = RrFrameInfo { reset: !self.was_active, frame_time_ms, ..Default::default() };
        if let Some(c) = rt.pt_camera() {
            info.camera(&c);
        }
        gpu.timer("pt_rr");
        let mut rr = self.rr.take().expect("made above");
        let r = gpu.denoise(&mut rr, &RrJob::denoise(&outputs, out), &info);
        self.rr = Some(rr);
        gpu.end_timer();
        match r {
            Ok(()) => Some(out),
            Err(e) => self.fail(gpu, e),
        }
    }

    /// Whether RR (or its stand-in) can run the one-pass way.
    pub fn up_possible(&self) -> bool {
        rr_up_wanted() && (rr_fake() || (sor_upscale::RR_BUILT && self.unavailable.is_none()))
    }

    /// As [`Self::render`], for RR at the display copy: the picture is left
    /// noisy and must go through [`Self::up_resolve`].
    pub fn up_render<G: RrHost>(&mut self, gpu: &mut G, rt: &mut GameRt, target: &RtTarget) -> bool {
        let ran = render_plain(gpu, rt, target, true);
        if !ran {
            return false;
        }
        self.was_active = false;
        rt.composite_pt_noisy(gpu, target, &mut self.up)
    }

    /// Whether [`Self::up_render`]'s last picture of this kind still waits.
    pub fn up_waits(&self, between: bool, render: [u32; 2]) -> bool {
        self.up.waits(between, render)
    }

    /// The finished `picture` cleaned and upscaled into `shown` (output
    /// size), and back into `picture`. `motion` is as large as `picture`.
    /// On `Err` RR stays off from now on and `shown` holds nothing.
    pub fn up_resolve<G: RrHost>(&mut self, gpu: &mut G, picture: g::Image, motion: g::Image, shown: g::Image, r: &UpResolve) -> Result<(), String> {
        let i = self.up.colour(gpu, r.between, picture, r.render, r.output, r.linear.then_some(shown)).ok_or("no traced picture waits")?;
        let now = Instant::now();
        let mut info = RrFrameInfo { reset: r.reset, ..Default::default() };
        info.frame_time_ms = self.up_last.replace(now).map_or(0.0, |t| now.duration_since(t).as_secs_f32() * 1000.0);
        if let Some(c) = &i.camera {
            info.camera(c);
        }
        gpu.timer("pt_rr");
        let done = if rr_fake() {
            self.up.stand_in(gpu, &i, motion, r.mv_scale, info.reset);
            Ok(())
        } else {
            self.up_evaluate(gpu, &i, motion, r, &info)
        };
        gpu.end_timer();
        if let Err(e) = done {
            self.fail(gpu, e.clone());
            return Err(e);
        }
        gpu.timer("pt_rr_show");
        self.up.finish(gpu, &i, (!r.linear).then_some(shown), picture);
        gpu.end_timer();
        Ok(())
    }

    fn up_evaluate<G: RrHost>(&mut self, gpu: &mut G, i: &RrUpInputs, motion: g::Image, r: &UpResolve, info: &RrFrameInfo) -> Result<(), String> {
        let mut rr = match self.rr.take() {
            Some(r) => r,
            None => gpu.start_rr()?,
        };
        let job = RrJob {
            color: i.color,
            diffuse_albedo: i.diffuse_albedo,
            specular_albedo: i.specular_albedo,
            normal_roughness: i.normal_roughness,
            depth: i.depth,
            motion,
            mv_scale: r.mv_scale,
            specular_hit_distance: None,
            color_before: rr_before().then_some(i.color_before),
            result: i.result,
            render: i.render,
            output: i.output,
            quality: r.quality,
        };
        let done = gpu.denoise(&mut rr, &job, info);
        self.rr = Some(rr);
        done
    }

    fn fail<G: RrHost>(&mut self, gpu: &mut G, why: String) -> Option<g::Image> {
        eprintln!("ray reconstruction: off, the path tracer's own denoiser runs instead: {why}");
        self.unavailable = Some(why);
        if let Some(rr) = self.rr.take() {
            gpu.drop_rr(rr);
        }
        None
    }

    /// Starts NGX for RR ahead of the first frame that wants it (a
    /// loading screen): that frame then only makes its feature. Nothing
    /// is drawn. Returns whether RR was started now.
    pub fn start<G: RrHost>(&mut self, gpu: &mut G) -> bool {
        if self.rr.is_some() || self.unavailable.is_some() {
            return false;
        }
        match gpu.start_rr() {
            Ok(r) => {
                self.rr = Some(r);
                true
            }
            Err(e) => {
                self.fail(gpu, e);
                false
            }
        }
    }

    /// Frees the denoised image and RR.
    pub fn destroy<G: RrHost>(&mut self, gpu: &mut G) {
        self.up.destroy(gpu);
        if let Some(i) = self.out.take() {
            gpu.destroy_image(i);
        }
        if let Some(rr) = self.rr.take() {
            gpu.drop_rr(rr);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_negates_motion_and_passes_the_camera() {
        let info = RrFrameInfo { reset: true, frame_time_ms: 16.0, ..Default::default() };
        let f = rr_frame([64, 48], [-1.0, -1.0], &info);
        assert_eq!(f.mv_scale, [-1.0, -1.0]);
        assert_eq!(f.render_size, [64, 48]);
        assert!(f.reset);
        assert_eq!((f.jitter, f.pre_exposure, f.frame_time_ms), ([0.0, 0.0], 1.0, 16.0));
        assert_eq!(f.world_to_view, IDENTITY);
    }

    #[test]
    fn flags_describe_our_outputs() {
        // HDR colour, render-size unjittered motion, reversed hardware depth,
        // roughness in the normals' alpha.
        let f = PT_RR_FLAGS;
        assert!(f.hdr && f.mv_low_res && !f.mv_jittered && f.depth_inverted && f.roughness_in_normals_alpha && f.hw_depth);
        assert_eq!(f.create_flags(), 1 | 2 | 8);
    }

    #[cfg(not(feature = "dlss"))]
    #[test]
    fn without_dlss_rr_does_not_start() {
        let Ok(ctx) = Context::new(&rhi_vk::Options::default()) else { return };
        let e = PtRrVk::new(&Arc::new(ctx)).err().expect("no DLSS in this build");
        assert!(e.contains("dlss"), "{e}");
    }
}

/// Whether Ray Reconstruction gets the specular hit distance (so it moves
/// reflections with what they show, not with the shiny surface).
/// `SOR_RR_SPEC_HIT=0`: not given (the old way).
fn rr_spec_hit() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| !std::env::var("SOR_RR_SPEC_HIT").is_ok_and(|v| v == "0"))
}

/// `SOR_RR_BEFORE=0`: the one-pass way doesn't show RR the picture without
/// its smoke, sparks and fog.
fn rr_before() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RR_BEFORE").map_or(true, |v| v.trim() != "0"))
}

/// [`GameRt::render_pt`]; `plain`: with independent random samples in place
/// of the screen-space dither ("Blue-noise sampling"). The dither is one
/// slanted pattern across the whole screen, and Ray Reconstruction keeps it
/// as part of the picture: slanted ripples on walls lit by a wide light, dots
/// in soft shadows (its guide, 3.5, asks for uncorrelated samples).
/// SOR_RR_DITHER=1 keeps the dither.
fn render_plain<G: RrHost>(gpu: &mut G, rt: &mut GameRt, target: &RtTarget, plain: bool) -> bool {
    let blue = rt.pt_settings.blue_noise;
    rt.pt_settings.blue_noise = blue && !(plain && !rr_dither());
    let ran = rt.render_pt(gpu, target);
    rt.pt_settings.blue_noise = blue;
    ran
}

/// `SOR_RR_DITHER=1`: Ray Reconstruction keeps the path tracer's dither (to
/// compare).
fn rr_dither() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RR_DITHER").is_ok_and(|v| v.trim() == "1"))
}

/// `SOR_RR_PRESET=d|e|f`: which of Ray Reconstruction's models runs (NVIDIA's
/// guide 3.13: D and E are the lighter ones). Default: NVIDIA's own pick.
fn rr_preset() -> RrPreset {
    static P: std::sync::OnceLock<RrPreset> = std::sync::OnceLock::new();
    *P.get_or_init(|| match std::env::var("SOR_RR_PRESET").unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "d" => RrPreset::D,
        "e" => RrPreset::E,
        "f" => RrPreset::F,
        _ => RrPreset::Default,
    })
}
