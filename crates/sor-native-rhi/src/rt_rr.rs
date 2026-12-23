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
use sor_native::rt::game::{GameRt, PtOutputs, RtTarget};
use sor_native::rt::gpu::{self as g, RtGpu};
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

impl Default for RrFrameInfo {
    fn default() -> Self {
        RrFrameInfo { reset: false, jitter: [0.0; 2], world_to_view: IDENTITY, view_to_clip: IDENTITY, frame_time_ms: 0.0 }
    }
}

/// RR's frame scalars for the path tracer's outputs of `size`.
pub fn rr_frame(size: [u32; 2], info: &RrFrameInfo) -> RrFrame {
    RrFrame {
        jitter: info.jitter,
        // Our motion is current minus previous; RR wants previous minus
        // current, both in render pixels.
        mv_scale: [-1.0, -1.0],
        render_size: size,
        reset: info.reset,
        world_to_view: info.world_to_view,
        view_to_clip: info.view_to_clip,
        frame_time_ms: info.frame_time_ms,
        pre_exposure: 1.0,
    }
}

/// RR features kept at once (one per render size in use).
const RR_SIZES: usize = 2;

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
        Ok(PtRrVk { features: Vec::new(), made: 0, sdk, _ctx: ctx.clone() })
    }

    /// Whether a feature for render size `size` exists.
    pub fn has(&self, size: [u32; 2]) -> bool {
        self.features.iter().any(|f| f.render_size() == size)
    }

    /// Records RR over `outputs` (after [`GameRt::render_pt`]) into
    /// `denoised` (Rgba16Float, storage, the outputs' size, made by `rt`),
    /// in `rt`'s open batch. Then `GameRt::composite_pt(.., Some(denoised))`.
    /// On `Err` nothing usable was recorded: use the fallback denoiser.
    pub fn denoise(&mut self, rt: &mut RtVk, outputs: &PtOutputs, denoised: g::Image, frame: &RrFrameInfo) -> Result<(), String> {
        let size = outputs.size;
        if rt.image_size(denoised) != size {
            return Err(format!("denoised image is {:?}, the path tracer renders {size:?}", rt.image_size(denoised)));
        }
        let inputs = [
            outputs.color,
            outputs.diffuse_albedo,
            outputs.specular_albedo,
            outputs.normal_roughness,
            outputs.depth,
            outputs.motion,
            outputs.specular_hit_distance,
            denoised,
        ];
        // Barrier after the path tracer's last command: its writes visible,
        // every image in GENERAL.
        let cb = rt.external_commands(&inputs);
        let mut reset = frame.reset;
        if let Some(i) = self.features.iter().position(|f| f.render_size() == size) {
            let f = self.features.remove(i);
            self.features.push(f);
        } else {
            if self.features.len() >= RR_SIZES {
                // Drop first: it waits for the device, then frees the old one.
                self.features.remove(0);
            }
            // SAFETY: `cb` is RtVk's command buffer of this device, recording
            // outside a render pass, on the context's graphics + compute
            // queue.
            let t0 = std::time::Instant::now();
            let f = unsafe { RayReconstructionVk::new(&self.sdk, cb, size, size, RrQuality::Dlaa, RrPreset::Default, PT_RR_FLAGS) };
            eprintln!("rr: made {}x{} in {:.1} ms", size[0], size[1], t0.elapsed().as_secs_f64() * 1000.0);
            let f = f?;
            self.made += 1;
            if self.made <= 8 {
                eprintln!("ray reconstruction: feature {} made at {}x{}", self.made, size[0], size[1]);
            }
            self.features.push(f);
            reset = true;
        }
        let image = |i: g::Image| {
            let (image, view, format, size) = rt.raw_image(i);
            RrImageVk { image, view, format, size }
        };
        let i = RrInputsVk {
            color: image(outputs.color),
            diffuse_albedo: image(outputs.diffuse_albedo),
            specular_albedo: image(outputs.specular_albedo),
            normals: image(outputs.normal_roughness),
            roughness: None,
            depth: image(outputs.depth),
            motion: image(outputs.motion),
            specular_hit_distance: rr_spec_hit().then(|| image(outputs.specular_hit_distance)),
            specular_motion: None,
            output: image(denoised),
            frame: rr_frame(size, &RrFrameInfo { reset, ..*frame }),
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
        Ok(PtRrDx12 { features: Vec::new(), made: 0, sdk, _ctx: ctx.clone() })
    }

    /// Whether a feature for render size `size` exists.
    pub fn has(&self, size: [u32; 2]) -> bool {
        self.features.iter().any(|f| f.render_size() == size)
    }

    /// As [`PtRrVk::denoise`], on the Direct3D 12 tracer.
    pub fn denoise(&mut self, rt: &mut RtDx12, outputs: &PtOutputs, denoised: g::Image, frame: &RrFrameInfo) -> Result<(), String> {
        let size = outputs.size;
        if rt.image_size(denoised) != size {
            return Err(format!("denoised image is {:?}, the path tracer renders {size:?}", rt.image_size(denoised)));
        }
        let reads = [outputs.color, outputs.diffuse_albedo, outputs.specular_albedo, outputs.normal_roughness, outputs.depth, outputs.motion, outputs.specular_hit_distance];
        let list = rt.external_commands(&reads, &[denoised]);
        let mut reset = frame.reset;
        if let Some(i) = self.features.iter().position(|f| f.render_size() == size) {
            let f = self.features.remove(i);
            self.features.push(f);
        } else {
            if self.features.len() >= RR_SIZES {
                let old = self.features.remove(0);
                rt.drop_when_done(Box::new(old));
            }
            // NGX records the feature's setup into the open list, ahead of
            // this frame's evaluate.
            let t0 = std::time::Instant::now();
            let f = RayReconstructionDx12::new(&self.sdk, &list, size, size, RrQuality::Dlaa, RrPreset::Default, PT_RR_FLAGS);
            eprintln!("rr: made {}x{} in {:.1} ms", size[0], size[1], t0.elapsed().as_secs_f64() * 1000.0);
            let f = f?;
            self.made += 1;
            if self.made <= 8 {
                eprintln!("ray reconstruction (Direct3D 12): feature {} made at {}x{}", self.made, size[0], size[1]);
            }
            self.features.push(f);
            reset = true;
        }
        let raw = |i: g::Image| rt.raw_image(i);
        let (color, diffuse, specular, normals, depth, motion, output) = (
            raw(outputs.color),
            raw(outputs.diffuse_albedo),
            raw(outputs.specular_albedo),
            raw(outputs.normal_roughness),
            raw(outputs.depth),
            raw(outputs.motion),
            raw(denoised),
        );
        let hit = raw(outputs.specular_hit_distance);
        let i = RrInputsDx12 {
            color: &color,
            diffuse_albedo: &diffuse,
            specular_albedo: &specular,
            normals: &normals,
            roughness: None,
            depth: &depth,
            motion: &motion,
            specular_hit_distance: rr_spec_hit().then_some(&hit),
            specular_motion: None,
            output: &output,
            frame: rr_frame(size, &RrFrameInfo { reset, ..*frame }),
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
    /// Whether a feature for render size `size` exists.
    pub fn has(&self, size: [u32; 2]) -> bool {
        match self {
            RrBe::Vk(r) => r.has(size),
            #[cfg(windows)]
            RrBe::Dx(r) => r.has(size),
        }
    }
}

/// A ray tracing backend RR runs on ([`RtVk`], and `RtDx12` on Windows).
pub trait RrHost: RtGpu {
    /// Starts NGX for RR on this backend's device.
    fn start_rr(&mut self) -> Result<RrBe, String>;
    /// Records RR over `outputs` into `denoised` (see [`PtRrVk::denoise`]).
    fn denoise(&mut self, rr: &mut RrBe, outputs: &PtOutputs, denoised: g::Image, frame: &RrFrameInfo) -> Result<(), String>;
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

    fn denoise(&mut self, rr: &mut RrBe, outputs: &PtOutputs, denoised: g::Image, frame: &RrFrameInfo) -> Result<(), String> {
        match rr {
            RrBe::Vk(r) => r.denoise(self, outputs, denoised, frame),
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

    fn denoise(&mut self, rr: &mut RrBe, outputs: &PtOutputs, denoised: g::Image, frame: &RrFrameInfo) -> Result<(), String> {
        match rr {
            RrBe::Dx(r) => r.denoise(self, outputs, denoised, frame),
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
        if !rt.render_pt(gpu, target) {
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
        let has = self.rr.as_ref().is_some_and(|r| r.has(outputs.size));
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
            info.reset |= c.reset;
            info.world_to_view = c.world_to_view;
            info.view_to_clip = c.view_to_clip;
            // The frame was traced moved by the scene's jitter; RR takes
            // it with DLSS's sign (SOR_RR_JITTER=- flips it, =0 drops it).
            info.jitter = match std::env::var("SOR_RR_JITTER").as_deref().map(str::trim) {
                Ok("0") => [0.0; 2],
                Ok("-") => [-c.jitter[0], -c.jitter[1]],
                _ => c.jitter,
            };
        }
        gpu.timer("pt_rr");
        let mut rr = self.rr.take().expect("made above");
        let r = gpu.denoise(&mut rr, &outputs, out, &info);
        self.rr = Some(rr);
        gpu.end_timer();
        match r {
            Ok(()) => Some(out),
            Err(e) => self.fail(gpu, e),
        }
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
        let f = rr_frame([64, 48], &info);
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
