//! The engine's own GPU API: devices, textures, buffers, pipelines, passes,
//! on our Vulkan (`rhi-vk`) and Direct3D 12 (`rhi-dx12`) backends. No wgpu.
//!
//! The shape follows the wgpu API the renderer was first written against
//! (same type and method names for the parts the game uses), so a module
//! moves over by changing `wgpu::` to `sor_gpu::`. Underneath it is plain:
//!
//! - Every image lives in the `GENERAL` layout from creation on; each pass,
//!   copy or dispatch starts with one full memory barrier. No per-resource
//!   state tracking, so recording is cheap and ordering is exact.
//! - Command encoders record straight into native command buffers.
//! - `Queue::write_buffer`/`write_texture` record into an upload command
//!   buffer that runs first in the next `Queue::submit`.
//! - Every object a command buffer uses is kept alive (by `Arc`) until the
//!   GPU timeline passes that submission.
//! - WGSL goes through naga with wgpu's options (`shader.rs`).
//!
//! `raw_vk()` accessors hand the native handles to `sor-native-rhi` and the
//! DLSS/Streamline code, which record into the same command buffers.

#![forbid(unsafe_code)]

mod shader;
mod types;
pub mod util;

pub use types::*;

use rhi_vk::ash::vk;
use rhi_vk::gpu as vkg;
use std::any::Any;
use std::collections::VecDeque;
use std::marker::PhantomData;
use std::ops::{Bound, RangeBounds};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

type Keep = Arc<dyn Any + Send + Sync>;

/// Errors from opening a device or a surface.
#[derive(Debug, Clone)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<rhi_vk::Error> for Error {
    fn from(e: rhi_vk::Error) -> Self {
        Error(e.to_string())
    }
}

fn must<T>(r: rhi_vk::Result<T>, what: &str) -> T {
    match r {
        Ok(v) => v,
        Err(e) => panic!("sor-gpu: {what}: {e}"),
    }
}

// ---------------------------------------------------------------------------
// Device and queue
// ---------------------------------------------------------------------------

/// How to open a device.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Native API (only Vulkan is built so far on every OS).
    pub backend: Option<Backend>,
    /// Prefer an adapter whose name contains this (any case).
    pub prefer: Option<String>,
    /// Turn on the API's validation layer when installed.
    pub validation: bool,
    /// Load Vulkan from this library (e.g. Streamline's interposer).
    pub loader: Option<std::path::PathBuf>,
    /// Extra instance/device extensions (a window needs the surface and
    /// swapchain ones; SDKs list theirs).
    pub instance_extensions: Vec<&'static std::ffi::CStr>,
    pub device_extensions: Vec<&'static std::ffi::CStr>,
    /// Make the device able to present to this window (adds its surface
    /// and the swapchain extensions).
    pub window: Option<WindowHandle>,
    /// Device extensions an SDK needs once the GPU is known (DLSS).
    pub extra_device_extensions: Option<fn(&rhi_vk::ash::Instance, vk::PhysicalDevice) -> Vec<&'static std::ffi::CStr>>,
    /// Picks the GPU once the instance exists (OpenXR: the headset's).
    pub pick_device: Option<rhi_vk::PickDevice>,
    /// Device extensions used when the GPU has them.
    pub optional_device_extensions: Vec<&'static std::ffi::CStr>,
    /// Features and extensions the vendor upscalers use, where the GPU has
    /// them (`rhi_vk::Options::upscaler_features`).
    pub upscaler_features: bool,
    /// Edits the device's feature chain before it is made (XeSS).
    pub extra_device_features: Option<unsafe fn(&rhi_vk::ash::Instance, vk::PhysicalDevice, *mut std::ffi::c_void)>,
}

struct Pending {
    cb: Option<vk::CommandBuffer>,
    keep: Vec<Keep>,
    waits: Vec<(vk::Semaphore, vk::PipelineStageFlags2)>,
}

struct InFlight {
    value: u64,
    cbs: Vec<vk::CommandBuffer>,
    _keep: Vec<Keep>,
}

type MapCallback = Box<dyn FnOnce(Result<(), BufferAsyncError>) + Send>;

struct Shared {
    ctx: Arc<rhi_vk::Context>,
    queue: vkg::Queue,
    sets: Arc<vkg::SetAllocator>,
    pending: Mutex<Pending>,
    inflight: Mutex<VecDeque<InFlight>>,
    maps: Mutex<Vec<(u64, MapCallback)>>,
    features: Features,
    limits: Limits,
    info: AdapterInfo,
    robust_image: bool,
    timestamp_period: f32,
    empty_set: vkg::SetLayout,
}

impl Shared {
    /// Records into the upload command buffer (begun on first use).
    fn with_pending<R>(&self, f: impl FnOnce(&vkg::Rec, &mut Vec<Keep>) -> R) -> R {
        let mut p = self.pending.lock().unwrap();
        if p.cb.is_none() {
            p.cb = Some(must(self.queue.begin(), "begin upload commands"));
        }
        let cb = p.cb.unwrap();
        let rec = vkg::Rec { ctx: &self.ctx, cb };
        f(&rec, &mut p.keep)
    }

    /// Frees what finished; fires buffer-map callbacks that are due.
    fn retire(&self) {
        let done = self.queue.completed();
        let mut finished = Vec::new();
        {
            let mut inf = self.inflight.lock().unwrap();
            while inf.front().is_some_and(|f| f.value <= done) {
                finished.push(inf.pop_front().unwrap());
            }
        }
        for f in &finished {
            self.queue.free(&f.cbs);
        }
        drop(finished);
        let due: Vec<MapCallback> = {
            let mut m = self.maps.lock().unwrap();
            let mut due = Vec::new();
            let mut i = 0;
            while i < m.len() {
                if m[i].0 <= done {
                    due.push(m.swap_remove(i).1);
                } else {
                    i += 1;
                }
            }
            due
        };
        for cb in due {
            cb(Ok(()));
        }
    }

    fn submit_inner(&self, user: Vec<CommandBuffer>, signals: &[(vk::Semaphore, u64)]) -> u64 {
        // The pending uploads stay locked until this submission is on the
        // queue. Two threads submit (main thread: window; render thread:
        // frames), and either may carry the other's uploads, layout set-ups
        // and acquire waits. Unlocked, the other thread could submit work
        // that needs those uploads in between, ahead of them on the queue,
        // and draw from stale or uninitialised textures (glitches across
        // the screen).
        let mut p = self.pending.lock().unwrap();
        let (pending_cb, mut keep, waits) = (p.cb.take(), std::mem::take(&mut p.keep), std::mem::take(&mut p.waits));
        let mut cbs = Vec::with_capacity(user.len() + 1);
        let mut signals = signals.to_vec();
        if let Some(cb) = pending_cb {
            must(self.queue.end(cb), "end upload commands");
            cbs.push(cb);
        }
        for c in user {
            if let Some(cb) = c.cb {
                cbs.push(cb);
            }
            keep.extend(c.keep);
            signals.extend(c.signals);
        }
        if cbs.is_empty() && waits.is_empty() && signals.is_empty() {
            return self.queue.last_submitted();
        }
        let value = must(self.queue.submit(&cbs, &waits, &signals), "submit");
        self.inflight.lock().unwrap().push_back(InFlight { value, cbs, _keep: keep });
        // Unlocked before `retire`: buffer-map callbacks may upload.
        drop(p);
        self.retire();
        value
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        let last = self.queue.last_submitted();
        self.queue.wait(last, u64::MAX);
        let mut inf = self.inflight.lock().unwrap();
        for f in inf.drain(..) {
            self.queue.free(&f.cbs);
        }
        if let Some(cb) = self.pending.lock().unwrap().cb.take() {
            self.queue.free(&[cb]);
        }
    }
}

/// Opens a device and its queue.
pub fn open(opts: &Options) -> Result<(Device, Queue), Error> {
    if opts.backend == Some(Backend::Dx12) {
        return Err(Error("the Direct3D 12 backend of sor-gpu is not built yet".into()));
    }
    let mut ro = rhi_vk::Options {
        validation: opts.validation,
        prefer: opts.prefer.clone(),
        instance_extensions: opts.instance_extensions.clone(),
        device_extensions: opts.device_extensions.clone(),
        loader: opts.loader.clone(),
        extra_device_extensions: opts.extra_device_extensions,
        pick_device: opts.pick_device.clone(),
        optional_device_extensions: opts.optional_device_extensions.clone(),
        upscaler_features: opts.upscaler_features,
        extra_device_features: opts.extra_device_features,
    };
    if let Some(w) = opts.window {
        for e in w.instance_extensions() {
            if !ro.instance_extensions.contains(&e) {
                ro.instance_extensions.push(e);
            }
        }
        let e = rhi_vk::ash::khr::swapchain::NAME;
        if !ro.device_extensions.contains(&e) {
            ro.device_extensions.push(e);
        }
    }
    let ctx = Arc::new(rhi_vk::Context::new(&ro)?);
    from_context(ctx)
}

/// Wraps a Vulkan context someone already opened (tests, SDK set-ups).
pub fn from_context(ctx: Arc<rhi_vk::Context>) -> Result<(Device, Queue), Error> {
    let queue = vkg::Queue::new(&ctx)?;
    let sets = vkg::SetAllocator::new(&ctx);
    let empty_set = vkg::SetLayout::new(&ctx, &[])?;
    let robust_image = ctx.robust_image_access;
    let timestamp_period = vkg::timestamp_period(&ctx);
    let info = AdapterInfo {
        name: ctx.info.name.clone(),
        vendor: ctx.info.vendor_id,
        backend: Backend::Vulkan,
        driver: format!("{}", ctx.info.driver_version),
    };
    let limits = Limits { max_texture_dimension_2d: ctx.info.max_texture_2d, ..Default::default() };
    let mut features = Features::TIMESTAMP_QUERY | Features::TIMESTAMP_QUERY_INSIDE_ENCODERS | Features::TIMESTAMP_QUERY_INSIDE_PASSES;
    if ctx.info.ray_query {
        features |= Features::EXPERIMENTAL_RAY_QUERY;
    }
    let shared = Arc::new(Shared {
        ctx,
        queue,
        sets,
        pending: Mutex::new(Pending { cb: None, keep: Vec::new(), waits: Vec::new() }),
        inflight: Mutex::new(VecDeque::new()),
        maps: Mutex::new(Vec::new()),
        features,
        limits,
        info,
        robust_image,
        timestamp_period,
        empty_set,
    });
    Ok((Device { shared: shared.clone() }, Queue { shared }))
}

/// The device: makes GPU objects.
#[derive(Clone)]
pub struct Device {
    shared: Arc<Shared>,
}

/// The queue: uploads and submissions.
#[derive(Clone)]
pub struct Queue {
    shared: Arc<Shared>,
}

/// What `Queue::submit` returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SubmissionIndex(pub u64);

/// How long `Device::poll` waits.
#[derive(Clone, Copy, Debug)]
pub enum PollType<T> {
    Wait { submission_index: Option<T>, timeout: Option<std::time::Duration> },
    Poll,
}

impl<T> PollType<T> {
    pub fn wait_indefinitely() -> Self {
        PollType::Wait { submission_index: None, timeout: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PollStatus {
    QueueEmpty,
    WaitSucceeded,
    Poll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PollError;

impl std::fmt::Display for PollError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GPU wait timed out")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BufferAsyncError;

impl std::fmt::Display for BufferAsyncError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("buffer map failed")
    }
}

impl Device {
    pub fn features(&self) -> Features {
        self.shared.features
    }

    pub fn limits(&self) -> Limits {
        self.shared.limits.clone()
    }

    pub fn adapter_info(&self) -> AdapterInfo {
        self.shared.info.clone()
    }

    pub fn backend(&self) -> Backend {
        Backend::Vulkan
    }

    /// The Vulkan context under this device (for `sor-native-rhi`, DLSS).
    /// A texture over an image someone else owns and keeps alive (an
    /// OpenXR swapchain image): never destroyed here. The caller moves it
    /// to and from `GENERAL` (see `CommandEncoder::vk_layout`).
    pub fn wrap_vk_image(&self, raw: vk::Image, format: vk::Format, width: u32, height: u32, usage: TextureUsages) -> Texture {
        Texture {
            inner: Arc::new(TextureInner {
                image: None,
                swap: Some(raw),
                size: Extent3d { width, height, depth_or_array_layers: 1 },
                format: from_vk_format(format),
                usage,
                mips: 1,
                dimension: TextureDimension::D2,
                shared: self.shared.clone(),
            }),
        }
    }

    pub fn raw_vk(&self) -> Option<&Arc<rhi_vk::Context>> {
        Some(&self.shared.ctx)
    }

    pub fn poll(&self, ty: PollType<SubmissionIndex>) -> Result<PollStatus, PollError> {
        match ty {
            PollType::Poll => {
                self.shared.retire();
                Ok(PollStatus::Poll)
            }
            PollType::Wait { submission_index, timeout } => {
                let target = submission_index.map_or(self.shared.queue.last_submitted(), |s| s.0);
                let ns = timeout.map_or(u64::MAX, |t| t.as_nanos().min(u64::MAX as u128) as u64);
                let ok = self.shared.queue.wait(target, ns);
                self.shared.retire();
                if ok {
                    Ok(PollStatus::WaitSucceeded)
                } else {
                    Err(PollError)
                }
            }
        }
    }

    pub fn create_texture(&self, desc: &TextureDescriptor) -> Texture {
        let s = &self.shared;
        let format = vk_format(desc.format);
        let mut usage = vk::ImageUsageFlags::empty();
        if desc.usage.contains(TextureUsages::COPY_SRC) {
            usage |= vk::ImageUsageFlags::TRANSFER_SRC;
        }
        if desc.usage.contains(TextureUsages::COPY_DST) {
            usage |= vk::ImageUsageFlags::TRANSFER_DST;
        }
        if desc.usage.contains(TextureUsages::TEXTURE_BINDING) {
            usage |= vk::ImageUsageFlags::SAMPLED;
        }
        if desc.usage.contains(TextureUsages::STORAGE_BINDING) {
            usage |= vk::ImageUsageFlags::STORAGE;
        }
        if desc.usage.contains(TextureUsages::RENDER_ATTACHMENT) {
            usage |= if desc.format.is_depth_stencil_format() {
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
            } else {
                vk::ImageUsageFlags::COLOR_ATTACHMENT
            };
        }
        // Copies and clears work on any image here.
        usage |= vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::TRANSFER_DST;
        let extent = vk::Extent3D { width: desc.size.width.max(1), height: desc.size.height.max(1), depth: 1 };
        let image = must(
            vkg::Image::new(&s.ctx, extent, desc.mip_level_count, desc.size.depth_or_array_layers.max(1), format, usage, desc.label.unwrap_or("texture")),
            "create texture",
        );
        let aspect = image.aspect();
        let raw = image.raw;
        s.with_pending(|r, _| r.layout(raw, aspect, vk::ImageLayout::UNDEFINED, vk::ImageLayout::GENERAL));
        Texture {
            inner: Arc::new(TextureInner {
                image: Some(image),
                swap: None,
                size: desc.size,
                format: desc.format,
                usage: desc.usage,
                mips: desc.mip_level_count.max(1),
                dimension: desc.dimension,
                shared: s.clone(),
            }),
        }
    }

    pub fn create_buffer(&self, desc: &BufferDescriptor) -> Buffer {
        let s = &self.shared;
        let mut usage = vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST;
        if desc.usage.contains(BufferUsages::INDEX) {
            usage |= vk::BufferUsageFlags::INDEX_BUFFER;
        }
        if desc.usage.contains(BufferUsages::VERTEX) {
            usage |= vk::BufferUsageFlags::VERTEX_BUFFER;
        }
        if desc.usage.contains(BufferUsages::UNIFORM) {
            usage |= vk::BufferUsageFlags::UNIFORM_BUFFER;
        }
        if desc.usage.contains(BufferUsages::STORAGE) {
            usage |= vk::BufferUsageFlags::STORAGE_BUFFER;
        }
        if desc.usage.contains(BufferUsages::INDIRECT) {
            usage |= vk::BufferUsageFlags::INDIRECT_BUFFER;
        }
        let location = if desc.usage.contains(BufferUsages::MAP_READ) {
            vkg::MemoryLocation::GpuToCpu
        } else if desc.usage.contains(BufferUsages::MAP_WRITE) || desc.mapped_at_creation {
            vkg::MemoryLocation::CpuToGpu
        } else {
            vkg::MemoryLocation::GpuOnly
        };
        let buf = must(vkg::Buffer::new(&s.ctx, desc.size, usage, location, desc.label.unwrap_or("buffer")), "create buffer");
        Buffer {
            inner: Arc::new(BufferInner {
                buf,
                size: desc.size,
                usage: desc.usage,
                written: Mutex::new(None),
                shared: s.clone(),
            }),
        }
    }

    pub fn create_sampler(&self, desc: &SamplerDescriptor) -> Sampler {
        let am = |a: AddressMode| match a {
            AddressMode::ClampToEdge => vk::SamplerAddressMode::CLAMP_TO_EDGE,
            AddressMode::Repeat => vk::SamplerAddressMode::REPEAT,
            AddressMode::MirrorRepeat => vk::SamplerAddressMode::MIRRORED_REPEAT,
            AddressMode::ClampToBorder => vk::SamplerAddressMode::CLAMP_TO_BORDER,
        };
        let f = |m: FilterMode| if m == FilterMode::Linear { vk::Filter::LINEAR } else { vk::Filter::NEAREST };
        let mut ci = vk::SamplerCreateInfo::default()
            .mag_filter(f(desc.mag_filter))
            .min_filter(f(desc.min_filter))
            .mipmap_mode(if desc.mipmap_filter == MipmapFilterMode::Linear {
                vk::SamplerMipmapMode::LINEAR
            } else {
                vk::SamplerMipmapMode::NEAREST
            })
            .address_mode_u(am(desc.address_mode_u))
            .address_mode_v(am(desc.address_mode_v))
            .address_mode_w(am(desc.address_mode_w))
            .min_lod(desc.lod_min_clamp)
            .max_lod(desc.lod_max_clamp)
            .border_color(match desc.border_color {
                Some(SamplerBorderColor::OpaqueBlack) => vk::BorderColor::FLOAT_OPAQUE_BLACK,
                Some(SamplerBorderColor::OpaqueWhite) => vk::BorderColor::FLOAT_OPAQUE_WHITE,
                _ => vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
            });
        if desc.anisotropy_clamp > 1 {
            ci = ci.anisotropy_enable(true).max_anisotropy(desc.anisotropy_clamp as f32);
        }
        if let Some(c) = desc.compare {
            ci = ci.compare_enable(true).compare_op(vk_compare(c));
        }
        Sampler { inner: Arc::new(must(vkg::Sampler::new(&self.shared.ctx, &ci), "create sampler")) }
    }

    pub fn create_shader_module(&self, desc: ShaderModuleDescriptor) -> ShaderModule {
        let src = match &desc.source {
            ShaderSource::Wgsl(s) => s.as_ref(),
        };
        match shader::parse(src, desc.label) {
            Ok(p) => ShaderModule { inner: Arc::new(p) },
            Err(e) => panic!("sor-gpu: shader: {e}"),
        }
    }

    pub fn create_bind_group_layout(&self, desc: &BindGroupLayoutDescriptor) -> BindGroupLayout {
        BindGroupLayout { inner: Arc::new(make_set_layout(&self.shared, desc.entries)) }
    }

    pub fn create_pipeline_layout(&self, desc: &PipelineLayoutDescriptor) -> PipelineLayout {
        let groups: Vec<Option<BindGroupLayout>> = desc.bind_group_layouts.iter().map(|g| g.cloned()).collect();
        PipelineLayout { inner: Arc::new(make_pipeline_layout(&self.shared, groups, desc.immediate_size)) }
    }

    fn layout_for(&self, layout: Option<&PipelineLayout>, stages: &[(&shader::Parsed, ShaderStages, &str)]) -> Arc<PipelineLayoutInner> {
        match layout {
            Some(l) => l.inner.clone(),
            None => {
                let groups = shader::derive_layouts(stages)
                    .into_iter()
                    .map(|entries| Some(BindGroupLayout { inner: Arc::new(make_set_layout(&self.shared, &entries)) }))
                    .collect();
                Arc::new(make_pipeline_layout(&self.shared, groups, 0))
            }
        }
    }

    pub fn create_render_pipeline(&self, desc: &RenderPipelineDescriptor) -> RenderPipeline {
        let s = &self.shared;
        let vs_mod = &desc.vertex.module.inner;
        let vs_entry = must_s(shader::entry_name(vs_mod, ShaderStages::VERTEX, desc.vertex.entry_point));
        let fs = desc.fragment.as_ref().map(|f| {
            let e = must_s(shader::entry_name(&f.module.inner, ShaderStages::FRAGMENT, f.entry_point));
            (f, e)
        });
        let mut stages: Vec<(&shader::Parsed, ShaderStages, &str)> = vec![(vs_mod, ShaderStages::VERTEX, vs_entry.as_str())];
        if let Some((f, e)) = &fs {
            stages.push((&f.module.inner, ShaderStages::FRAGMENT, e.as_str()));
        }
        let layout = self.layout_for(desc.layout, &stages);
        let vs_words = must_s(shader::spirv(vs_mod, ShaderStages::VERTEX, &vs_entry, s.robust_image));
        let vs = must(vkg::Module::new(&s.ctx, &vs_words), "vertex shader");
        let fs_mod = fs.as_ref().map(|(f, e)| {
            let words = must_s(shader::spirv(&f.module.inner, ShaderStages::FRAGMENT, e, s.robust_image));
            must(vkg::Module::new(&s.ctx, &words), "fragment shader")
        });
        let vs_name = std::ffi::CString::new(vs_entry.clone()).unwrap();
        let fs_name = fs.as_ref().map(|(_, e)| std::ffi::CString::new(e.clone()).unwrap());
        let mut bindings = Vec::new();
        let mut attrs = Vec::new();
        for (slot, b) in desc.vertex.buffers.iter().enumerate() {
            let Some(b) = b else { continue };
            bindings.push(vk::VertexInputBindingDescription {
                binding: slot as u32,
                stride: b.array_stride as u32,
                input_rate: if b.step_mode == VertexStepMode::Instance { vk::VertexInputRate::INSTANCE } else { vk::VertexInputRate::VERTEX },
            });
            for a in b.attributes {
                attrs.push(vk::VertexInputAttributeDescription {
                    location: a.shader_location,
                    binding: slot as u32,
                    format: vk_vertex_format(a.format),
                    offset: a.offset as u32,
                });
            }
        }
        let mut color_formats = Vec::new();
        let mut blends = Vec::new();
        if let Some((f, _)) = &fs {
            for t in f.targets {
                match t {
                    Some(t) => {
                        color_formats.push(vk_format(t.format));
                        blends.push(vk_blend(t.blend, t.write_mask));
                    }
                    None => {
                        color_formats.push(vk::Format::UNDEFINED);
                        blends.push(vk::PipelineColorBlendAttachmentState::default());
                    }
                }
            }
        }
        let (depth_format, depth_test, depth_write, depth_compare, depth_bias) = match &desc.depth_stencil {
            Some(d) => {
                let cmp = d.depth_compare.unwrap_or(CompareFunction::Always);
                let bias = (d.bias.constant != 0 || d.bias.slope_scale != 0.0).then_some((d.bias.constant as f32, d.bias.clamp, d.bias.slope_scale));
                (vk_format(d.format), true, d.depth_write_enabled.unwrap_or(false), vk_compare(cmp), bias)
            }
            None => (vk::Format::UNDEFINED, false, false, vk::CompareOp::ALWAYS, None),
        };
        let p = &desc.primitive;
        let info = vkg::GraphicsInfo {
            layout: layout.layout.raw,
            vertex: (vs.raw, vs_name.as_c_str()),
            fragment: fs_mod.as_ref().zip(fs_name.as_ref()).map(|(m, n)| (m.raw, n.as_c_str())),
            vertex_bindings: &bindings,
            vertex_attributes: &attrs,
            topology: match p.topology {
                PrimitiveTopology::PointList => vk::PrimitiveTopology::POINT_LIST,
                PrimitiveTopology::LineList => vk::PrimitiveTopology::LINE_LIST,
                PrimitiveTopology::LineStrip => vk::PrimitiveTopology::LINE_STRIP,
                PrimitiveTopology::TriangleList => vk::PrimitiveTopology::TRIANGLE_LIST,
                PrimitiveTopology::TriangleStrip => vk::PrimitiveTopology::TRIANGLE_STRIP,
            },
            cull: match p.cull_mode {
                None => vk::CullModeFlags::NONE,
                Some(Face::Front) => vk::CullModeFlags::FRONT,
                Some(Face::Back) => vk::CullModeFlags::BACK,
            },
            // The flipped viewport mirrors winding, as in wgpu-hal.
            front_face: if p.front_face == FrontFace::Ccw { vk::FrontFace::COUNTER_CLOCKWISE } else { vk::FrontFace::CLOCKWISE },
            polygon: match p.polygon_mode {
                PolygonMode::Fill => vk::PolygonMode::FILL,
                PolygonMode::Line => vk::PolygonMode::LINE,
                PolygonMode::Point => vk::PolygonMode::POINT,
            },
            depth_clamp: p.unclipped_depth,
            color_formats: &color_formats,
            blends: &blends,
            depth_format,
            depth_test,
            depth_write,
            depth_compare,
            depth_bias,
        };
        let pipe = must(vkg::Pipeline::graphics(&s.ctx, &info), desc.label.unwrap_or("render pipeline"));
        RenderPipeline { inner: Arc::new(PipelineInner { pipe, layout }) }
    }

    pub fn create_compute_pipeline(&self, desc: &ComputePipelineDescriptor) -> ComputePipeline {
        let s = &self.shared;
        let m = &desc.module.inner;
        let entry = must_s(shader::entry_name(m, ShaderStages::COMPUTE, desc.entry_point));
        let layout = self.layout_for(desc.layout, &[(m, ShaderStages::COMPUTE, entry.as_str())]);
        let words = must_s(shader::spirv(m, ShaderStages::COMPUTE, &entry, s.robust_image));
        let module = must(vkg::Module::new(&s.ctx, &words), "compute shader");
        let name = std::ffi::CString::new(entry).unwrap();
        let pipe = must(vkg::Pipeline::compute(&s.ctx, layout.layout.raw, module.raw, &name), desc.label.unwrap_or("compute pipeline"));
        ComputePipeline { inner: Arc::new(PipelineInner { pipe, layout }) }
    }

    pub fn create_bind_group(&self, desc: &BindGroupDescriptor) -> BindGroup {
        let s = &self.shared;
        let l = &desc.layout.inner;
        let set = must(s.sets.alloc(l.raw.raw), "allocate bind group");
        let mut writes = Vec::with_capacity(desc.entries.len());
        let mut keep: Vec<Keep> = vec![desc.layout.inner.clone()];
        for e in desc.entries {
            let ty = l.entries.iter().find(|x| x.binding == e.binding).map(|x| x.ty);
            match &e.resource {
                BindingResource::Buffer(b) => {
                    let (dt, _) = match ty {
                        Some(BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset, .. }) => {
                            (if has_dynamic_offset { vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC } else { vk::DescriptorType::UNIFORM_BUFFER }, ())
                        }
                        Some(BindingType::Buffer { has_dynamic_offset, .. }) => {
                            (if has_dynamic_offset { vk::DescriptorType::STORAGE_BUFFER_DYNAMIC } else { vk::DescriptorType::STORAGE_BUFFER }, ())
                        }
                        _ => (vk::DescriptorType::UNIFORM_BUFFER, ()),
                    };
                    let range = b.size.map_or(b.buffer.inner.size - b.offset, |s| s.get());
                    writes.push(vkg::SetWrite::Buffer { binding: e.binding, ty: dt, buffer: b.buffer.inner.buf.raw, offset: b.offset, range });
                    keep.push(b.buffer.inner.clone());
                }
                BindingResource::Sampler(smp) => {
                    writes.push(vkg::SetWrite::Sampler { binding: e.binding, sampler: smp.inner.raw });
                    keep.push(smp.inner.clone());
                }
                BindingResource::TextureView(v) => {
                    let dt = match ty {
                        Some(BindingType::StorageTexture { .. }) => vk::DescriptorType::STORAGE_IMAGE,
                        _ => vk::DescriptorType::SAMPLED_IMAGE,
                    };
                    writes.push(vkg::SetWrite::Image { binding: e.binding, ty: dt, view: v.inner.view.raw });
                    keep.push(v.inner.clone());
                }
            }
        }
        set.write(&writes);
        BindGroup { inner: Arc::new(BindGroupInner { set, _keep: keep }) }
    }

    pub fn create_command_encoder(&self, _desc: &CommandEncoderDescriptor) -> CommandEncoder {
        CommandEncoder { shared: self.shared.clone(), cb: None, keep: Arc::new(Mutex::new(Vec::new())), signals: Vec::new() }
    }

    pub fn create_query_set(&self, desc: &QuerySetDescriptor) -> QuerySet {
        QuerySet { inner: Arc::new(must(vkg::QueryPool::timestamps(&self.shared.ctx, desc.count), "create query set")) }
    }
}

fn must_s<T>(r: Result<T, String>) -> T {
    match r {
        Ok(v) => v,
        Err(e) => panic!("sor-gpu: {e}"),
    }
}

impl Queue {
    /// The timeline semaphore that reaches `SubmissionIndex.0` when that
    /// submission is done (for native code waiting on GPU work).
    pub fn raw_vk_timeline(&self) -> vk::Semaphore {
        self.shared.queue.timeline()
    }

    pub fn submit<I: IntoIterator<Item = CommandBuffer>>(&self, cbs: I) -> SubmissionIndex {
        SubmissionIndex(self.shared.submit_inner(cbs.into_iter().collect(), &[]))
    }

    /// Nanoseconds per timestamp tick.
    pub fn get_timestamp_period(&self) -> f32 {
        self.shared.timestamp_period
    }

    pub fn write_buffer(&self, buffer: &Buffer, offset: BufferAddress, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        let s = &self.shared;
        let b = &buffer.inner;
        if b.buf.is_mapped() && !b.usage.contains(BufferUsages::MAP_READ) {
            // Host-visible: still ordered with earlier GPU reads by going
            // through a copy, like everything else.
        }
        let staging = must(
            vkg::Buffer::new(&s.ctx, data.len() as u64, vk::BufferUsageFlags::TRANSFER_SRC, vkg::MemoryLocation::CpuToGpu, "write_buffer staging"),
            "staging buffer",
        );
        staging.write(0, data);
        let staging = Arc::new(staging);
        s.with_pending(|r, keep| {
            r.barrier();
            r.copy_buffer(staging.raw, 0, b.buf.raw, offset, data.len() as u64);
            keep.push(staging.clone());
            keep.push(buffer.inner.clone());
        });
    }

    pub fn write_texture(&self, dst: TexelCopyTextureInfo, data: &[u8], layout: TexelCopyBufferLayout, size: Extent3d) {
        if data.is_empty() || size.width == 0 || size.height == 0 {
            return;
        }
        let s = &self.shared;
        let t = &dst.texture.inner;
        let bpp = t.format.block_copy_size(None).unwrap_or(4);
        let bpr = layout.bytes_per_row.unwrap_or(size.width * bpp);
        let rows = layout.rows_per_image.unwrap_or(size.height);
        let layers = size.depth_or_array_layers.max(1);
        let need = layout.offset as usize + (bpr as usize) * (rows as usize) * (layers as usize - 1) + (bpr as usize) * (size.height as usize - 1) + (size.width * bpp) as usize;
        let data = &data[..need.min(data.len())];
        let staging = must(
            vkg::Buffer::new(&s.ctx, data.len() as u64, vk::BufferUsageFlags::TRANSFER_SRC, vkg::MemoryLocation::CpuToGpu, "write_texture staging"),
            "staging buffer",
        );
        staging.write(0, data);
        let staging = Arc::new(staging);
        let image = t.raw();
        let aspect = aspect_vk(t.format, dst.aspect);
        s.with_pending(|r, keep| {
            r.barrier();
            for layer in 0..layers {
                r.copy_buffer_to_image(
                    staging.raw,
                    layout.offset + (layer as u64) * (bpr as u64) * (rows as u64),
                    bpr / bpp,
                    rows,
                    image,
                    aspect,
                    dst.mip_level,
                    [dst.origin.x, dst.origin.y, dst.origin.z + layer],
                    [size.width, size.height, 1],
                );
            }
            keep.push(staging.clone());
            keep.push(dst.texture.inner.clone());
        });
    }
}

// ---------------------------------------------------------------------------
// Resources
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct TextureDescriptor<'a> {
    pub label: Label<'a>,
    pub size: Extent3d,
    pub mip_level_count: u32,
    pub sample_count: u32,
    pub dimension: TextureDimension,
    pub format: TextureFormat,
    pub usage: TextureUsages,
    pub view_formats: &'a [TextureFormat],
    pub texture_binding_view_dimension: Option<TextureViewDimension>,
}

impl Default for TextureDescriptor<'_> {
    fn default() -> Self {
        TextureDescriptor {
            label: None,
            size: Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::empty(),
            view_formats: &[],
            texture_binding_view_dimension: None,
        }
    }
}

struct TextureInner {
    image: Option<vkg::Image>,
    /// A swapchain image (not owned).
    swap: Option<vk::Image>,
    size: Extent3d,
    format: TextureFormat,
    usage: TextureUsages,
    mips: u32,
    dimension: TextureDimension,
    shared: Arc<Shared>,
}

impl TextureInner {
    fn raw(&self) -> vk::Image {
        self.image.as_ref().map_or_else(|| self.swap.unwrap_or_default(), |i| i.raw)
    }
}

/// A texture.
#[derive(Clone)]
pub struct Texture {
    inner: Arc<TextureInner>,
}

impl std::fmt::Debug for Texture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Texture({}x{} {:?})", self.inner.size.width, self.inner.size.height, self.inner.format)
    }
}

impl PartialEq for Texture {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &o.inner)
    }
}

impl Texture {
    /// True when nothing else holds this texture: no clone, no view and no
    /// submitted work the GPU has not finished (those keep it alive).
    pub fn is_unique(&self) -> bool {
        Arc::strong_count(&self.inner) == 1
    }

    pub fn create_view(&self, desc: &TextureViewDescriptor) -> TextureView {
        let t = &self.inner;
        let format = desc.format.unwrap_or(t.format);
        let aspect = aspect_vk(format, desc.aspect);
        let mips = desc.mip_level_count.unwrap_or(t.mips - desc.base_mip_level);
        let layers = desc.array_layer_count.unwrap_or(t.size.depth_or_array_layers.max(1) - desc.base_array_layer);
        let view = must(
            vkg::View::new(&t.shared.ctx, t.raw(), vk_format(format), aspect, desc.base_mip_level, mips, desc.base_array_layer, layers),
            "create view",
        );
        let ext = t.size.mip_level_size(desc.base_mip_level, t.dimension);
        TextureView {
            inner: Arc::new(ViewInner { view, texture: self.clone(), format, extent: vk::Extent2D { width: ext.width, height: ext.height } }),
        }
    }

    pub fn width(&self) -> u32 {
        self.inner.size.width
    }
    pub fn height(&self) -> u32 {
        self.inner.size.height
    }
    pub fn size(&self) -> Extent3d {
        self.inner.size
    }
    pub fn depth_or_array_layers(&self) -> u32 {
        self.inner.size.depth_or_array_layers
    }
    pub fn format(&self) -> TextureFormat {
        self.inner.format
    }
    pub fn usage(&self) -> TextureUsages {
        self.inner.usage
    }
    pub fn mip_level_count(&self) -> u32 {
        self.inner.mips
    }
    pub fn sample_count(&self) -> u32 {
        1
    }
    pub fn dimension(&self) -> TextureDimension {
        self.inner.dimension
    }
    /// Kept for API shape; the memory goes when the last handle drops.
    pub fn destroy(&self) {}

    pub fn as_image_copy(&self) -> TexelCopyTextureInfo<'_> {
        TexelCopyTextureInfo { texture: self, mip_level: 0, origin: Origin3d::ZERO, aspect: TextureAspect::All }
    }

    /// The Vulkan image (for `sor-native-rhi`, DLSS, Streamline). It is in
    /// `GENERAL` layout between commands.
    /// The D3D12 resource when the device runs on Direct3D 12 (`None` on
    /// Vulkan; the D3D12 backend of sor-gpu is not built yet).
    #[cfg(windows)]
    pub fn raw_dx12(&self) -> Option<rhi_dx12::windows::Win32::Graphics::Direct3D12::ID3D12Resource> {
        None
    }
    pub fn raw_vk(&self) -> vk::Image {
        self.inner.raw()
    }

    /// The native format.
    pub fn raw_vk_format(&self) -> vk::Format {
        vk_format(self.inner.format)
    }

    /// The VkImageUsageFlags it was made with (as `create_texture` maps
    /// them; Streamline wants them with each tagged image).
    pub fn raw_vk_usage(&self) -> vk::ImageUsageFlags {
        let u = self.inner.usage;
        let mut f = vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::TRANSFER_DST;
        if u.contains(TextureUsages::TEXTURE_BINDING) {
            f |= vk::ImageUsageFlags::SAMPLED;
        }
        if u.contains(TextureUsages::STORAGE_BINDING) {
            f |= vk::ImageUsageFlags::STORAGE;
        }
        if u.contains(TextureUsages::RENDER_ATTACHMENT) {
            f |= if self.inner.format.is_depth_stencil_format() {
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
            } else {
                vk::ImageUsageFlags::COLOR_ATTACHMENT
            };
        }
        f
    }

    /// Keeps this texture alive while something outside sor-gpu uses it.
    pub fn keep_alive(&self) -> Arc<dyn Any + Send + Sync> {
        self.inner.clone()
    }
}

#[derive(Clone, Debug, Default)]
pub struct TextureViewDescriptor<'a> {
    pub label: Label<'a>,
    pub format: Option<TextureFormat>,
    pub dimension: Option<TextureViewDimension>,
    pub usage: Option<TextureUsages>,
    pub aspect: TextureAspect,
    pub base_mip_level: u32,
    pub mip_level_count: Option<u32>,
    pub base_array_layer: u32,
    pub array_layer_count: Option<u32>,
    pub swizzle: TextureComponentSwizzle,
}

struct ViewInner {
    view: vkg::View,
    texture: Texture,
    format: TextureFormat,
    extent: vk::Extent2D,
}

/// A view of a texture.
#[derive(Clone)]
pub struct TextureView {
    inner: Arc<ViewInner>,
}

impl std::fmt::Debug for TextureView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TextureView({:?})", self.inner.format)
    }
}

impl TextureView {
    pub fn texture(&self) -> &Texture {
        &self.inner.texture
    }
    /// The Vulkan image view.
    pub fn raw_vk(&self) -> vk::ImageView {
        self.inner.view.raw
    }
    /// Size of the viewed mip.
    pub fn extent(&self) -> (u32, u32) {
        (self.inner.extent.width, self.inner.extent.height)
    }
    pub fn format(&self) -> TextureFormat {
        self.inner.format
    }
    pub fn keep_alive(&self) -> Arc<dyn Any + Send + Sync> {
        self.inner.clone()
    }
}

#[derive(Clone, Debug, Default)]
pub struct BufferDescriptor<'a> {
    pub label: Label<'a>,
    pub size: BufferAddress,
    pub usage: BufferUsages,
    pub mapped_at_creation: bool,
}

struct BufferInner {
    buf: vkg::Buffer,
    size: u64,
    usage: BufferUsages,
    /// Bytes copied out by the last `get_mapped_range`.
    written: Mutex<Option<()>>,
    shared: Arc<Shared>,
}

/// A buffer.
#[derive(Clone)]
pub struct Buffer {
    inner: Arc<BufferInner>,
}

impl std::fmt::Debug for Buffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Buffer({})", self.inner.size)
    }
}

fn range_of(r: impl RangeBounds<BufferAddress>, size: u64) -> (u64, u64) {
    let start = match r.start_bound() {
        Bound::Included(&s) => s,
        Bound::Excluded(&s) => s + 1,
        Bound::Unbounded => 0,
    };
    let end = match r.end_bound() {
        Bound::Included(&e) => e + 1,
        Bound::Excluded(&e) => e,
        Bound::Unbounded => size,
    };
    (start, end.max(start))
}

impl Buffer {
    pub fn size(&self) -> u64 {
        self.inner.size
    }
    pub fn usage(&self) -> BufferUsages {
        self.inner.usage
    }
    pub fn slice(&self, r: impl RangeBounds<BufferAddress>) -> BufferSlice<'_> {
        let (start, end) = range_of(r, self.inner.size);
        BufferSlice { buffer: self, start, end }
    }
    /// Calls `callback` once the GPU work submitted so far is done (on the
    /// next `Device::poll` or `Queue::submit` after that).
    pub fn map_async(&self, _mode: MapMode, _r: impl RangeBounds<BufferAddress>, callback: impl FnOnce(Result<(), BufferAsyncError>) + Send + 'static) {
        let s = &self.inner.shared;
        let at = s.queue.last_submitted();
        s.maps.lock().unwrap().push((at, Box::new(callback)));
    }
    pub fn get_mapped_range(&self, r: impl RangeBounds<BufferAddress>) -> Result<BufferView, BufferAsyncError> {
        let (start, end) = range_of(r, self.inner.size);
        self.slice(start..end).get_mapped_range()
    }
    pub fn unmap(&self) {
        *self.inner.written.lock().unwrap() = None;
    }
    pub fn destroy(&self) {}
    pub fn raw_vk(&self) -> vk::Buffer {
        self.inner.buf.raw
    }
    pub fn keep_alive(&self) -> Arc<dyn Any + Send + Sync> {
        self.inner.clone()
    }
    pub fn as_entire_binding(&self) -> BindingResource<'_> {
        BindingResource::Buffer(BufferBinding { buffer: self, offset: 0, size: None })
    }
    pub fn as_entire_buffer_binding(&self) -> BufferBinding<'_> {
        BufferBinding { buffer: self, offset: 0, size: None }
    }
}

/// A range of a buffer.
#[derive(Clone, Copy)]
pub struct BufferSlice<'a> {
    buffer: &'a Buffer,
    start: u64,
    end: u64,
}

impl BufferSlice<'_> {
    pub fn map_async(&self, mode: MapMode, callback: impl FnOnce(Result<(), BufferAsyncError>) + Send + 'static) {
        self.buffer.map_async(mode, self.start..self.end, callback)
    }
    /// The bytes (a copy of the mapped memory; the GPU work must be done).
    pub fn get_mapped_range(&self) -> Result<BufferView, BufferAsyncError> {
        let mut out = vec![0u8; (self.end - self.start) as usize];
        if !self.buffer.inner.buf.read(self.start, &mut out) {
            return Err(BufferAsyncError);
        }
        Ok(BufferView { data: out })
    }
}

/// Mapped bytes.
pub struct BufferView {
    data: Vec<u8>,
}

impl std::ops::Deref for BufferView {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.data
    }
}

impl AsRef<[u8]> for BufferView {
    fn as_ref(&self) -> &[u8] {
        &self.data
    }
}

#[derive(Clone, Debug, Default)]
pub struct SamplerDescriptor<'a> {
    pub label: Label<'a>,
    pub address_mode_u: AddressMode,
    pub address_mode_v: AddressMode,
    pub address_mode_w: AddressMode,
    pub mag_filter: FilterMode,
    pub min_filter: FilterMode,
    pub mipmap_filter: MipmapFilterMode,
    pub lod_min_clamp: f32,
    pub lod_max_clamp: f32,
    pub compare: Option<CompareFunction>,
    pub anisotropy_clamp: u16,
    pub border_color: Option<SamplerBorderColor>,
}

/// A sampler.
#[derive(Clone)]
pub struct Sampler {
    inner: Arc<vkg::Sampler>,
}

impl std::fmt::Debug for Sampler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sampler")
    }
}

impl Sampler {
    pub fn raw_vk(&self) -> vk::Sampler {
        self.inner.raw
    }
}

// ---------------------------------------------------------------------------
// Shaders, layouts, pipelines, bind groups
// ---------------------------------------------------------------------------

pub enum ShaderSource<'a> {
    Wgsl(std::borrow::Cow<'a, str>),
}

pub struct ShaderModuleDescriptor<'a> {
    pub label: Label<'a>,
    pub source: ShaderSource<'a>,
}

/// A parsed WGSL module (SPIR-V is written per pipeline entry point).
#[derive(Clone)]
pub struct ShaderModule {
    inner: Arc<shader::Parsed>,
}

impl std::fmt::Debug for ShaderModule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ShaderModule")
    }
}

#[derive(Clone, Debug, Default)]
pub struct PipelineCompilationOptions<'a> {
    pub constants: &'a [(&'a str, f64)],
    pub zero_initialize_workgroup_memory: bool,
}

#[derive(Clone, Debug)]
pub struct BindGroupLayoutDescriptor<'a> {
    pub label: Label<'a>,
    pub entries: &'a [BindGroupLayoutEntry],
}

struct SetLayoutInner {
    raw: vkg::SetLayout,
    entries: Vec<BindGroupLayoutEntry>,
}

fn make_set_layout(s: &Shared, entries: &[BindGroupLayoutEntry]) -> SetLayoutInner {
    let bindings: Vec<vk::DescriptorSetLayoutBinding> = entries
        .iter()
        .map(|e| {
            let dt = match e.ty {
                BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: true, .. } => vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC,
                BindingType::Buffer { ty: BufferBindingType::Uniform, .. } => vk::DescriptorType::UNIFORM_BUFFER,
                BindingType::Buffer { has_dynamic_offset: true, .. } => vk::DescriptorType::STORAGE_BUFFER_DYNAMIC,
                BindingType::Buffer { .. } => vk::DescriptorType::STORAGE_BUFFER,
                BindingType::Sampler(_) => vk::DescriptorType::SAMPLER,
                BindingType::Texture { .. } => vk::DescriptorType::SAMPLED_IMAGE,
                BindingType::StorageTexture { .. } => vk::DescriptorType::STORAGE_IMAGE,
            };
            let mut st = vk::ShaderStageFlags::empty();
            if e.visibility.contains(ShaderStages::VERTEX) {
                st |= vk::ShaderStageFlags::VERTEX;
            }
            if e.visibility.contains(ShaderStages::FRAGMENT) {
                st |= vk::ShaderStageFlags::FRAGMENT;
            }
            if e.visibility.contains(ShaderStages::COMPUTE) {
                st |= vk::ShaderStageFlags::COMPUTE;
            }
            vk::DescriptorSetLayoutBinding::default()
                .binding(e.binding)
                .descriptor_type(dt)
                .descriptor_count(e.count.map_or(1, |c| c.get()))
                .stage_flags(st)
        })
        .collect();
    SetLayoutInner { raw: must(vkg::SetLayout::new(&s.ctx, &bindings), "create bind group layout"), entries: entries.to_vec() }
}

/// A bind group layout.
#[derive(Clone)]
pub struct BindGroupLayout {
    inner: Arc<SetLayoutInner>,
}

impl std::fmt::Debug for BindGroupLayout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BindGroupLayout")
    }
}

#[derive(Clone, Debug, Default)]
pub struct PipelineLayoutDescriptor<'a> {
    pub label: Label<'a>,
    pub bind_group_layouts: &'a [Option<&'a BindGroupLayout>],
    pub immediate_size: u32,
}

struct PipelineLayoutInner {
    layout: vkg::PipelineLayout,
    groups: Vec<Option<BindGroupLayout>>,
}

fn make_pipeline_layout(s: &Shared, groups: Vec<Option<BindGroupLayout>>, push: u32) -> PipelineLayoutInner {
    let raws: Vec<vk::DescriptorSetLayout> = groups.iter().map(|g| g.as_ref().map_or(s.empty_set.raw, |g| g.inner.raw.raw)).collect();
    PipelineLayoutInner { layout: must(vkg::PipelineLayout::new(&s.ctx, &raws, push), "create pipeline layout"), groups }
}

/// A pipeline layout.
#[derive(Clone)]
pub struct PipelineLayout {
    inner: Arc<PipelineLayoutInner>,
}

impl std::fmt::Debug for PipelineLayout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PipelineLayout")
    }
}

pub struct VertexState<'a> {
    pub module: &'a ShaderModule,
    pub entry_point: Option<&'a str>,
    pub compilation_options: PipelineCompilationOptions<'a>,
    pub buffers: &'a [Option<VertexBufferLayout<'a>>],
}

pub struct FragmentState<'a> {
    pub module: &'a ShaderModule,
    pub entry_point: Option<&'a str>,
    pub compilation_options: PipelineCompilationOptions<'a>,
    pub targets: &'a [Option<ColorTargetState>],
}

pub struct PipelineCache;

pub struct RenderPipelineDescriptor<'a> {
    pub label: Label<'a>,
    pub layout: Option<&'a PipelineLayout>,
    pub vertex: VertexState<'a>,
    pub primitive: PrimitiveState,
    pub depth_stencil: Option<DepthStencilState>,
    pub multisample: MultisampleState,
    pub fragment: Option<FragmentState<'a>>,
    pub multiview_mask: Option<std::num::NonZeroU32>,
    pub cache: Option<&'a PipelineCache>,
}

pub struct ComputePipelineDescriptor<'a> {
    pub label: Label<'a>,
    pub layout: Option<&'a PipelineLayout>,
    pub module: &'a ShaderModule,
    pub entry_point: Option<&'a str>,
    pub compilation_options: PipelineCompilationOptions<'a>,
    pub cache: Option<&'a PipelineCache>,
}

struct PipelineInner {
    pipe: vkg::Pipeline,
    layout: Arc<PipelineLayoutInner>,
}

/// A render pipeline.
#[derive(Clone)]
pub struct RenderPipeline {
    inner: Arc<PipelineInner>,
}

/// A compute pipeline.
#[derive(Clone)]
pub struct ComputePipeline {
    inner: Arc<PipelineInner>,
}

impl std::fmt::Debug for RenderPipeline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RenderPipeline")
    }
}

impl std::fmt::Debug for ComputePipeline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ComputePipeline")
    }
}

fn group_layout(l: &PipelineLayoutInner, index: u32) -> BindGroupLayout {
    match l.groups.get(index as usize) {
        Some(Some(g)) => g.clone(),
        _ => panic!("sor-gpu: pipeline has no bind group {index}"),
    }
}

impl RenderPipeline {
    pub fn get_bind_group_layout(&self, index: u32) -> BindGroupLayout {
        group_layout(&self.inner.layout, index)
    }
}

impl ComputePipeline {
    pub fn get_bind_group_layout(&self, index: u32) -> BindGroupLayout {
        group_layout(&self.inner.layout, index)
    }
}

#[derive(Clone, Debug)]
pub struct BufferBinding<'a> {
    pub buffer: &'a Buffer,
    pub offset: BufferAddress,
    pub size: Option<BufferSize>,
}

#[derive(Clone, Debug)]
pub enum BindingResource<'a> {
    Buffer(BufferBinding<'a>),
    Sampler(&'a Sampler),
    TextureView(&'a TextureView),
}

#[derive(Clone, Debug)]
pub struct BindGroupEntry<'a> {
    pub binding: u32,
    pub resource: BindingResource<'a>,
}

#[derive(Clone, Debug)]
pub struct BindGroupDescriptor<'a> {
    pub label: Label<'a>,
    pub layout: &'a BindGroupLayout,
    pub entries: &'a [BindGroupEntry<'a>],
}

struct BindGroupInner {
    set: vkg::Set,
    _keep: Vec<Keep>,
}

/// A bind group (descriptor set).
#[derive(Clone)]
pub struct BindGroup {
    inner: Arc<BindGroupInner>,
}

impl std::fmt::Debug for BindGroup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BindGroup")
    }
}

#[derive(Clone, Debug, Default)]
pub struct QuerySetDescriptor<'a> {
    pub label: Label<'a>,
    pub ty: QueryType,
    pub count: u32,
}

impl Default for QueryType {
    fn default() -> Self {
        QueryType::Timestamp
    }
}

/// Timestamp queries.
#[derive(Clone)]
pub struct QuerySet {
    inner: Arc<vkg::QueryPool>,
}

// ---------------------------------------------------------------------------
// Command recording
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct CommandEncoderDescriptor<'a> {
    pub label: Label<'a>,
}

/// Records commands into one native command buffer.
pub struct CommandEncoder {
    shared: Arc<Shared>,
    cb: Option<vk::CommandBuffer>,
    keep: Arc<Mutex<Vec<Keep>>>,
    signals: Vec<(vk::Semaphore, u64)>,
}

/// Recorded commands, ready for `Queue::submit`.
pub struct CommandBuffer {
    cb: Option<vk::CommandBuffer>,
    keep: Vec<Keep>,
    signals: Vec<(vk::Semaphore, u64)>,
}

#[derive(Clone, Debug)]
pub struct TexelCopyTextureInfo<'a> {
    pub texture: &'a Texture,
    pub mip_level: u32,
    pub origin: Origin3d,
    pub aspect: TextureAspect,
}

#[derive(Clone, Debug)]
pub struct TexelCopyBufferInfo<'a> {
    pub buffer: &'a Buffer,
    pub layout: TexelCopyBufferLayout,
}

pub struct RenderPassTimestampWrites<'a> {
    pub query_set: &'a QuerySet,
    pub beginning_of_pass_write_index: Option<u32>,
    pub end_of_pass_write_index: Option<u32>,
}

pub type ComputePassTimestampWrites<'a> = RenderPassTimestampWrites<'a>;

#[derive(Clone, Debug)]
pub struct RenderPassColorAttachment<'tex> {
    pub view: &'tex TextureView,
    pub depth_slice: Option<u32>,
    pub resolve_target: Option<&'tex TextureView>,
    pub ops: Operations<Color>,
}

#[derive(Clone, Debug)]
pub struct RenderPassDepthStencilAttachment<'tex> {
    pub view: &'tex TextureView,
    pub depth_ops: Option<Operations<f32>>,
    pub stencil_ops: Option<Operations<u32>>,
}

#[derive(Default)]
pub struct RenderPassDescriptor<'a> {
    pub label: Label<'a>,
    pub color_attachments: &'a [Option<RenderPassColorAttachment<'a>>],
    pub depth_stencil_attachment: Option<RenderPassDepthStencilAttachment<'a>>,
    pub timestamp_writes: Option<RenderPassTimestampWrites<'a>>,
    pub occlusion_query_set: Option<&'a QuerySet>,
    pub multiview_mask: Option<std::num::NonZeroU32>,
}

#[derive(Default)]
pub struct ComputePassDescriptor<'a> {
    pub label: Label<'a>,
    pub timestamp_writes: Option<ComputePassTimestampWrites<'a>>,
}

impl CommandEncoder {
    fn cb(&mut self) -> vk::CommandBuffer {
        if self.cb.is_none() {
            self.cb = Some(must(self.shared.queue.begin(), "begin commands"));
        }
        self.cb.unwrap()
    }

    fn keep(&self, k: Keep) {
        self.keep.lock().unwrap().push(k);
    }

    /// Records native commands in order with everything else, between full
    /// barriers. For `sor-native-rhi` and SDKs (DLSS, Streamline).
    pub fn record_vk(&mut self, f: impl FnOnce(&rhi_vk::Context, vk::CommandBuffer)) {
        let cb = self.cb();
        let r = vkg::Rec { ctx: &self.shared.ctx, cb };
        r.barrier();
        f(&self.shared.ctx, cb);
        r.barrier();
    }

    /// The submit that carries these commands also signals `semaphore`
    /// (a timeline semaphore to `value`; a binary one with `value` 0).
    /// Moves a texture's image between layouts (for images that are not
    /// sor-gpu's own: OpenXR swapchain images come and go in
    /// `COLOR_ATTACHMENT_OPTIMAL`, everything here uses `GENERAL`).
    pub fn vk_layout(&mut self, texture: &Texture, from: vk::ImageLayout, to: vk::ImageLayout) {
        let raw = texture.inner.raw();
        self.keep_alive(texture.inner.clone());
        self.record_vk(|ctx, cb| vkg::Rec { ctx, cb }.layout(raw, vk::ImageAspectFlags::COLOR, from, to));
    }

    pub fn signal_vk(&mut self, semaphore: vk::Semaphore, value: u64) {
        self.signals.push((semaphore, value));
    }

    /// Keeps objects alive until this encoder's commands finish.
    pub fn keep_alive(&mut self, k: Arc<dyn Any + Send + Sync>) {
        self.keep(k);
    }

    pub fn begin_render_pass<'enc>(&'enc mut self, desc: &RenderPassDescriptor<'_>) -> RenderPass<'enc> {
        let cb = self.cb();
        let shared = self.shared.clone();
        let rec = vkg::Rec { ctx: &shared.ctx, cb };
        rec.barrier();
        let mut extent = vk::Extent2D { width: 1, height: 1 };
        let mut colors = Vec::new();
        for a in desc.color_attachments.iter().flatten() {
            extent = a.view.inner.extent;
            colors.push(vkg::ColorAttachment {
                view: a.view.inner.view.raw,
                clear: match a.ops.load {
                    LoadOp::Clear(c) => Some([c.r as f32, c.g as f32, c.b as f32, c.a as f32]),
                    LoadOp::Load => None,
                },
                store: a.ops.store == StoreOp::Store,
            });
            self.keep(a.view.inner.clone());
        }
        let depth = desc.depth_stencil_attachment.as_ref().map(|d| {
            if colors.is_empty() {
                extent = d.view.inner.extent;
            }
            self.keep(d.view.inner.clone());
            let ops = d.depth_ops.unwrap_or_default();
            vkg::DepthAttachment {
                view: d.view.inner.view.raw,
                clear: match ops.load {
                    LoadOp::Clear(v) => Some(v),
                    LoadOp::Load => None,
                },
                store: ops.store == StoreOp::Store,
            }
        });
        let mut end_ts = None;
        if let Some(t) = &desc.timestamp_writes {
            let pool = t.query_set.inner.raw;
            if let Some(i) = t.beginning_of_pass_write_index {
                rec.reset_queries(pool, i, 1);
                rec.timestamp(pool, i);
            }
            if let Some(i) = t.end_of_pass_write_index {
                rec.reset_queries(pool, i, 1);
                end_ts = Some((pool, i));
            }
            self.keep(t.query_set.inner.clone());
        }
        rec.begin_rendering(&colors, depth.as_ref(), extent);
        rec.viewport(0.0, 0.0, extent.width as f32, extent.height as f32, 0.0, 1.0);
        rec.scissor(0, 0, extent.width, extent.height);
        rec.blend_constants([0.0; 4]);
        RenderPass {
            shared,
            cb,
            keep: self.keep.clone(),
            layout: None,
            end_ts,
            compute: false,
            sets: Vec::new(),
            sets_dirty: false,
            _p: PhantomData,
        }
    }

    pub fn begin_compute_pass<'enc>(&'enc mut self, desc: &ComputePassDescriptor<'_>) -> ComputePass<'enc> {
        let cb = self.cb();
        let shared = self.shared.clone();
        let rec = vkg::Rec { ctx: &shared.ctx, cb };
        rec.barrier();
        let mut end_ts = None;
        if let Some(t) = &desc.timestamp_writes {
            let pool = t.query_set.inner.raw;
            if let Some(i) = t.beginning_of_pass_write_index {
                rec.reset_queries(pool, i, 1);
                rec.timestamp(pool, i);
            }
            if let Some(i) = t.end_of_pass_write_index {
                rec.reset_queries(pool, i, 1);
                end_ts = Some((pool, i));
            }
            self.keep(t.query_set.inner.clone());
        }
        ComputePass {
            inner: RenderPass { shared, cb, keep: self.keep.clone(), layout: None, end_ts, compute: true, sets: Vec::new(), sets_dirty: false, _p: PhantomData },
        }
    }

    pub fn copy_texture_to_texture(&mut self, src: TexelCopyTextureInfo, dst: TexelCopyTextureInfo, size: Extent3d) {
        let cb = self.cb();
        let r = vkg::Rec { ctx: &self.shared.ctx, cb };
        r.barrier();
        let (s, d) = (&src.texture.inner, &dst.texture.inner);
        for layer in 0..size.depth_or_array_layers.max(1) {
            r.copy_image(
                s.raw(),
                aspect_vk(s.format, src.aspect),
                src.mip_level,
                [src.origin.x, src.origin.y, src.origin.z + layer],
                d.raw(),
                aspect_vk(d.format, dst.aspect),
                dst.mip_level,
                [dst.origin.x, dst.origin.y, dst.origin.z + layer],
                [size.width, size.height, 1],
            );
        }
        self.keep(src.texture.inner.clone());
        self.keep(dst.texture.inner.clone());
    }

    pub fn copy_texture_to_buffer(&mut self, src: TexelCopyTextureInfo, dst: TexelCopyBufferInfo, size: Extent3d) {
        let cb = self.cb();
        let r = vkg::Rec { ctx: &self.shared.ctx, cb };
        r.barrier();
        let s = &src.texture.inner;
        let bpp = s.format.block_copy_size(None).unwrap_or(4);
        let bpr = dst.layout.bytes_per_row.unwrap_or(size.width * bpp);
        let rows = dst.layout.rows_per_image.unwrap_or(size.height);
        for layer in 0..size.depth_or_array_layers.max(1) {
            r.copy_image_to_buffer(
                s.raw(),
                aspect_vk(s.format, src.aspect),
                src.mip_level,
                [src.origin.x, src.origin.y, src.origin.z + layer],
                [size.width, size.height, 1],
                dst.buffer.inner.buf.raw,
                dst.layout.offset + (layer as u64) * (bpr as u64) * (rows as u64),
                bpr / bpp,
                rows,
            );
        }
        self.keep(src.texture.inner.clone());
        self.keep(dst.buffer.inner.clone());
    }

    pub fn copy_buffer_to_texture(&mut self, src: TexelCopyBufferInfo, dst: TexelCopyTextureInfo, size: Extent3d) {
        let cb = self.cb();
        let r = vkg::Rec { ctx: &self.shared.ctx, cb };
        r.barrier();
        let d = &dst.texture.inner;
        let bpp = d.format.block_copy_size(None).unwrap_or(4);
        let bpr = src.layout.bytes_per_row.unwrap_or(size.width * bpp);
        let rows = src.layout.rows_per_image.unwrap_or(size.height);
        for layer in 0..size.depth_or_array_layers.max(1) {
            r.copy_buffer_to_image(
                src.buffer.inner.buf.raw,
                src.layout.offset + (layer as u64) * (bpr as u64) * (rows as u64),
                bpr / bpp,
                rows,
                d.raw(),
                aspect_vk(d.format, dst.aspect),
                dst.mip_level,
                [dst.origin.x, dst.origin.y, dst.origin.z + layer],
                [size.width, size.height, 1],
            );
        }
        self.keep(src.buffer.inner.clone());
        self.keep(dst.texture.inner.clone());
    }

    pub fn copy_buffer_to_buffer(&mut self, src: &Buffer, src_offset: BufferAddress, dst: &Buffer, dst_offset: BufferAddress, size: impl Into<Option<BufferAddress>>) {
        let size = size.into().unwrap_or(src.inner.size - src_offset);
        let cb = self.cb();
        let r = vkg::Rec { ctx: &self.shared.ctx, cb };
        r.barrier();
        r.copy_buffer(src.inner.buf.raw, src_offset, dst.inner.buf.raw, dst_offset, size);
        self.keep(src.inner.clone());
        self.keep(dst.inner.clone());
    }

    pub fn clear_buffer(&mut self, buffer: &Buffer, offset: BufferAddress, size: Option<BufferAddress>) {
        let size = size.unwrap_or(buffer.inner.size - offset);
        let cb = self.cb();
        let r = vkg::Rec { ctx: &self.shared.ctx, cb };
        r.barrier();
        r.fill_buffer(buffer.inner.buf.raw, offset, size, 0);
        self.keep(buffer.inner.clone());
    }

    pub fn write_timestamp(&mut self, query_set: &QuerySet, index: u32) {
        let cb = self.cb();
        let r = vkg::Rec { ctx: &self.shared.ctx, cb };
        r.reset_queries(query_set.inner.raw, index, 1);
        r.timestamp(query_set.inner.raw, index);
        self.keep(query_set.inner.clone());
    }

    pub fn resolve_query_set(&mut self, query_set: &QuerySet, range: std::ops::Range<u32>, dst: &Buffer, offset: BufferAddress) {
        let cb = self.cb();
        let r = vkg::Rec { ctx: &self.shared.ctx, cb };
        r.barrier();
        r.resolve_queries(query_set.inner.raw, range.start, range.end - range.start, dst.inner.buf.raw, offset);
        self.keep(query_set.inner.clone());
        self.keep(dst.inner.clone());
    }

    pub fn finish(mut self) -> CommandBuffer {
        let cb = self.cb.take();
        if let Some(cb) = cb {
            must(self.shared.queue.end(cb), "end commands");
        }
        let keep = std::mem::take(&mut *self.keep.lock().unwrap());
        CommandBuffer { cb, keep, signals: std::mem::take(&mut self.signals) }
    }
}

impl Drop for CommandEncoder {
    fn drop(&mut self) {
        if let Some(cb) = self.cb.take() {
            // Never submitted: end and free it.
            let _ = self.shared.queue.end(cb);
            self.shared.queue.free(&[cb]);
        }
    }
}

/// Recording inside a render pass (ends on drop).
pub struct RenderPass<'enc> {
    shared: Arc<Shared>,
    cb: vk::CommandBuffer,
    keep: Arc<Mutex<Vec<Keep>>>,
    layout: Option<vk::PipelineLayout>,
    end_ts: Option<(vk::QueryPool, u32)>,
    compute: bool,
    /// Bind groups set so far (wgpu keeps them across pipelines and allows
    /// setting them before the pipeline): bound at the next draw/dispatch.
    sets: Vec<Option<(vk::DescriptorSet, Vec<u32>)>>,
    sets_dirty: bool,
    _p: PhantomData<&'enc ()>,
}

impl RenderPass<'_> {
    fn rec(&self) -> vkg::Rec<'_> {
        vkg::Rec { ctx: &self.shared.ctx, cb: self.cb }
    }

    /// The same pass without the encoder borrow (wgpu's `forget_lifetime`).
    pub fn forget_lifetime(self) -> RenderPass<'static> {
        let this = std::mem::ManuallyDrop::new(self);
        RenderPass {
            shared: this.shared.clone(),
            cb: this.cb,
            keep: this.keep.clone(),
            layout: this.layout,
            end_ts: this.end_ts,
            compute: this.compute,
            sets: this.sets.clone(),
            sets_dirty: this.sets_dirty,
            _p: PhantomData,
        }
    }

    pub fn set_pipeline(&mut self, p: &RenderPipeline) {
        self.rec().bind_pipeline(vk::PipelineBindPoint::GRAPHICS, p.inner.pipe.raw);
        if self.layout != Some(p.inner.layout.layout.raw) {
            self.sets_dirty = true;
        }
        self.layout = Some(p.inner.layout.layout.raw);
        self.keep.lock().unwrap().push(p.inner.clone());
    }

    pub fn set_bind_group<'a>(&mut self, index: u32, bg: impl Into<Option<&'a BindGroup>>, offsets: &[DynamicOffset]) {
        let i = index as usize;
        if self.sets.len() <= i {
            self.sets.resize(i + 1, None);
        }
        let Some(bg) = bg.into() else {
            self.sets[i] = None;
            return;
        };
        self.sets[i] = Some((bg.inner.set.raw, offsets.to_vec()));
        self.sets_dirty = true;
        self.keep.lock().unwrap().push(bg.inner.clone());
    }

    /// Binds the bind groups set so far with the current pipeline's layout.
    fn flush_sets(&mut self) {
        if !self.sets_dirty {
            return;
        }
        let Some(layout) = self.layout else { return };
        self.sets_dirty = false;
        let bp = if self.compute { vk::PipelineBindPoint::COMPUTE } else { vk::PipelineBindPoint::GRAPHICS };
        let r = vkg::Rec { ctx: &self.shared.ctx, cb: self.cb };
        for (i, s) in self.sets.iter().enumerate() {
            if let Some((set, offsets)) = s {
                r.bind_set(bp, layout, i as u32, *set, offsets);
            }
        }
    }

    pub fn set_vertex_buffer(&mut self, slot: u32, slice: BufferSlice<'_>) {
        self.rec().vertex_buffer(slot, slice.buffer.inner.buf.raw, slice.start);
        self.keep.lock().unwrap().push(slice.buffer.inner.clone());
    }

    pub fn set_index_buffer(&mut self, slice: BufferSlice<'_>, format: IndexFormat) {
        self.rec().index_buffer(slice.buffer.inner.buf.raw, slice.start, format == IndexFormat::Uint32);
        self.keep.lock().unwrap().push(slice.buffer.inner.clone());
    }

    pub fn set_viewport(&mut self, x: f32, y: f32, w: f32, h: f32, min_depth: f32, max_depth: f32) {
        self.rec().viewport(x, y, w, h, min_depth, max_depth);
    }

    pub fn set_scissor_rect(&mut self, x: u32, y: u32, w: u32, h: u32) {
        self.rec().scissor(x, y, w, h);
    }

    pub fn set_blend_constant(&mut self, c: Color) {
        self.rec().blend_constants([c.r as f32, c.g as f32, c.b as f32, c.a as f32]);
    }

    pub fn draw(&mut self, vertices: std::ops::Range<u32>, instances: std::ops::Range<u32>) {
        self.flush_sets();
        self.rec().draw(vertices.end - vertices.start, instances.end - instances.start, vertices.start, instances.start);
    }

    pub fn draw_indexed(&mut self, indices: std::ops::Range<u32>, base_vertex: i32, instances: std::ops::Range<u32>) {
        self.flush_sets();
        self.rec().draw_indexed(indices.end - indices.start, instances.end - instances.start, indices.start, base_vertex, instances.start);
    }

    pub fn push_debug_group(&mut self, _label: &str) {}
    pub fn pop_debug_group(&mut self) {}
    pub fn insert_debug_marker(&mut self, _label: &str) {}
}

impl Drop for RenderPass<'_> {
    fn drop(&mut self) {
        let r = self.rec();
        if !self.compute {
            r.end_rendering();
        }
        if let Some((pool, i)) = self.end_ts {
            r.timestamp(pool, i);
        }
    }
}

/// Recording inside a compute pass (ends on drop).
pub struct ComputePass<'enc> {
    inner: RenderPass<'enc>,
}

impl ComputePass<'_> {
    pub fn set_pipeline(&mut self, p: &ComputePipeline) {
        self.inner.rec().bind_pipeline(vk::PipelineBindPoint::COMPUTE, p.inner.pipe.raw);
        if self.inner.layout != Some(p.inner.layout.layout.raw) {
            self.inner.sets_dirty = true;
        }
        self.inner.layout = Some(p.inner.layout.layout.raw);
        self.inner.keep.lock().unwrap().push(p.inner.clone());
    }

    pub fn set_bind_group<'a>(&mut self, index: u32, bg: impl Into<Option<&'a BindGroup>>, offsets: &[DynamicOffset]) {
        self.inner.set_bind_group(index, bg, offsets)
    }

    pub fn dispatch_workgroups(&mut self, x: u32, y: u32, z: u32) {
        self.inner.flush_sets();
        let r = self.inner.rec();
        r.dispatch(x, y, z);
        // Later dispatches in the pass may read what this one wrote.
        r.barrier();
    }

    pub fn forget_lifetime(self) -> ComputePass<'static> {
        ComputePass { inner: self.inner.forget_lifetime() }
    }
}

// ---------------------------------------------------------------------------
// Window surfaces
// ---------------------------------------------------------------------------

/// How a window surface is set up.
#[derive(Clone, Debug)]
pub struct SurfaceConfiguration {
    pub usage: TextureUsages,
    pub format: TextureFormat,
    pub width: u32,
    pub height: u32,
    pub present_mode: PresentMode,
    pub desired_maximum_frame_latency: u32,
    pub alpha_mode: CompositeAlphaMode,
    pub view_formats: Vec<TextureFormat>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CompositeAlphaMode {
    #[default]
    Auto,
    Opaque,
}

/// A window's swapchain.
pub struct Surface {
    inner: Arc<SurfaceInner>,
}

struct SurfaceInner {
    shared: Arc<Shared>,
    swapchain: Mutex<Option<rhi_vk::swapchain::Swapchain>>,
    window: WindowHandle,
    frame: AtomicU64,
}

/// What `Surface::get_current_texture` returns.
pub enum CurrentSurfaceTexture {
    Success(SurfaceTexture),
    Suboptimal(SurfaceTexture),
    Timeout,
    Occluded,
    Outdated,
    Lost,
}

/// One acquired swapchain image; `present` shows it.
pub struct SurfaceTexture {
    pub texture: Texture,
    surface: Arc<SurfaceInner>,
    acquired: rhi_vk::swapchain::Acquired,
}

impl Surface {
    /// A surface for a window. The swapchain is made by `configure`.
    pub fn new(device: &Device, window: WindowHandle) -> Result<Surface, Error> {
        Ok(Surface {
            inner: Arc::new(SurfaceInner {
                shared: device.shared.clone(),
                swapchain: Mutex::new(None),
                window,
                frame: AtomicU64::new(0),
            }),
        })
    }

    pub fn configure(&self, _device: &Device, config: &SurfaceConfiguration) {
        let s = &self.inner;
        let mode = match config.present_mode {
            PresentMode::Immediate | PresentMode::AutoNoVsync => rhi_vk::swapchain::PresentMode::Immediate,
            PresentMode::Mailbox => rhi_vk::swapchain::PresentMode::Mailbox,
            PresentMode::AutoVsync | PresentMode::Fifo | PresentMode::FifoRelaxed => rhi_vk::swapchain::PresentMode::Fifo,
        };
        let mut sc = s.swapchain.lock().unwrap();
        s.shared.queue.wait(s.shared.queue.last_submitted(), u64::MAX);
        match sc.as_mut() {
            Some(c) => must(c.recreate(config.width.max(1), config.height.max(1), mode), "recreate swapchain"),
            None => {
                *sc = Some(must(
                    rhi_vk::swapchain::Swapchain::new_for(&s.shared.ctx, s.window.raw(), config.width.max(1), config.height.max(1), mode),
                    "create swapchain",
                ));
            }
        }
    }

    /// The format the swapchain images have.
    pub fn format(&self) -> Option<TextureFormat> {
        let sc = self.inner.swapchain.lock().unwrap();
        sc.as_ref().map(|c| from_vk_format(c.format))
    }

    pub fn get_current_texture(&self) -> CurrentSurfaceTexture {
        let s = &self.inner;
        let mut guard = s.swapchain.lock().unwrap();
        let Some(sc) = guard.as_mut() else { return CurrentSurfaceTexture::Lost };
        let frame = s.frame.fetch_add(1, Ordering::Relaxed) as usize;
        let a = match sc.acquire(frame) {
            Ok(a) => a,
            Err(_) => return CurrentSurfaceTexture::Lost,
        };
        if a.suboptimal && a.image == 0 && sc.images.is_empty() {
            return CurrentSurfaceTexture::Outdated;
        }
        let raw = sc.image(a.image);
        let format = from_vk_format(sc.format);
        let (w, h) = (sc.extent.width, sc.extent.height);
        drop(guard);
        // The next submit waits for the image and moves it to GENERAL.
        {
            let mut p = s.shared.pending.lock().unwrap();
            p.waits.push((a.acquired, vk::PipelineStageFlags2::ALL_COMMANDS));
        }
        s.shared.with_pending(|r, _| r.layout(raw, vk::ImageAspectFlags::COLOR, vk::ImageLayout::UNDEFINED, vk::ImageLayout::GENERAL));
        let texture = Texture {
            inner: Arc::new(TextureInner {
                image: None,
                swap: Some(raw),
                size: Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                format,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_DST | TextureUsages::COPY_SRC,
                mips: 1,
                dimension: TextureDimension::D2,
                shared: s.shared.clone(),
            }),
        };
        let st = SurfaceTexture { texture, surface: s.clone(), acquired: a };
        if a.suboptimal {
            CurrentSurfaceTexture::Suboptimal(st)
        } else {
            CurrentSurfaceTexture::Success(st)
        }
    }
}

impl SurfaceTexture {
    /// Moves the image to present layout and shows it.
    pub fn present(self) {
        let s = &self.surface;
        let raw = self.texture.inner.raw();
        s.shared.with_pending(|r, keep| {
            r.barrier();
            r.layout(raw, vk::ImageAspectFlags::COLOR, vk::ImageLayout::GENERAL, vk::ImageLayout::PRESENT_SRC_KHR);
            keep.push(self.texture.inner.clone());
        });
        s.shared.submit_inner(Vec::new(), &[(self.acquired.render_done, 0)]);
        let mut guard = s.swapchain.lock().unwrap();
        if let Some(sc) = guard.as_mut() {
            let _ = s.shared.queue.present(sc, &self.acquired);
        }
    }
}

/// A native window to present to (from the windowing library's raw
/// handles; pointers as integers).
#[derive(Clone, Copy, Debug)]
pub enum WindowHandle {
    Win32 { hinstance: isize, hwnd: isize },
    Xlib { display: usize, window: u64 },
    Wayland { display: usize, surface: usize },
}

impl WindowHandle {
    fn raw(self) -> rhi_vk::swapchain::RawSurface {
        use rhi_vk::swapchain::RawSurface as R;
        match self {
            WindowHandle::Win32 { hinstance, hwnd } => R::Win32 { hinstance, hwnd },
            WindowHandle::Xlib { display, window } => R::Xlib { display: display as *mut std::ffi::c_void, window },
            WindowHandle::Wayland { display, surface } => R::Wayland { display: display as *mut std::ffi::c_void, surface: surface as *mut std::ffi::c_void },
        }
    }

    /// The instance extensions this kind of window needs (for `Options`).
    pub fn instance_extensions(self) -> Vec<&'static std::ffi::CStr> {
        rhi_vk::swapchain::surface_instance_extensions(&self.raw()).to_vec()
    }
}

// ---------------------------------------------------------------------------
// Native mappings
// ---------------------------------------------------------------------------

fn vk_format(f: TextureFormat) -> vk::Format {
    use TextureFormat::*;
    match f {
        R8Unorm => vk::Format::R8_UNORM,
        Rg8Unorm => vk::Format::R8G8_UNORM,
        R16Float => vk::Format::R16_SFLOAT,
        Rg16Float => vk::Format::R16G16_SFLOAT,
        R32Float => vk::Format::R32_SFLOAT,
        Rg32Float => vk::Format::R32G32_SFLOAT,
        R32Uint => vk::Format::R32_UINT,
        Rgba8Unorm => vk::Format::R8G8B8A8_UNORM,
        Rgba8UnormSrgb => vk::Format::R8G8B8A8_SRGB,
        Bgra8Unorm => vk::Format::B8G8R8A8_UNORM,
        Bgra8UnormSrgb => vk::Format::B8G8R8A8_SRGB,
        Rgb10a2Unorm => vk::Format::A2B10G10R10_UNORM_PACK32,
        Rg11b10Ufloat => vk::Format::B10G11R11_UFLOAT_PACK32,
        Rgba16Float => vk::Format::R16G16B16A16_SFLOAT,
        Rgba16Unorm => vk::Format::R16G16B16A16_UNORM,
        Rgba32Float => vk::Format::R32G32B32A32_SFLOAT,
        Rgba32Uint => vk::Format::R32G32B32A32_UINT,
        Depth16Unorm => vk::Format::D16_UNORM,
        Depth24Plus => vk::Format::D32_SFLOAT,
        Depth32Float => vk::Format::D32_SFLOAT,
    }
}

fn from_vk_format(f: vk::Format) -> TextureFormat {
    match f {
        vk::Format::B8G8R8A8_SRGB => TextureFormat::Bgra8UnormSrgb,
        vk::Format::R8G8B8A8_UNORM => TextureFormat::Rgba8Unorm,
        vk::Format::R8G8B8A8_SRGB => TextureFormat::Rgba8UnormSrgb,
        vk::Format::A2B10G10R10_UNORM_PACK32 => TextureFormat::Rgb10a2Unorm,
        vk::Format::R16G16B16A16_SFLOAT => TextureFormat::Rgba16Float,
        _ => TextureFormat::Bgra8Unorm,
    }
}

fn aspect_vk(f: TextureFormat, a: TextureAspect) -> vk::ImageAspectFlags {
    match a {
        TextureAspect::DepthOnly => vk::ImageAspectFlags::DEPTH,
        TextureAspect::StencilOnly => vk::ImageAspectFlags::STENCIL,
        TextureAspect::All => {
            if f.is_depth_stencil_format() {
                vk::ImageAspectFlags::DEPTH
            } else {
                vk::ImageAspectFlags::COLOR
            }
        }
    }
}

fn vk_compare(c: CompareFunction) -> vk::CompareOp {
    match c {
        CompareFunction::Never => vk::CompareOp::NEVER,
        CompareFunction::Less => vk::CompareOp::LESS,
        CompareFunction::Equal => vk::CompareOp::EQUAL,
        CompareFunction::LessEqual => vk::CompareOp::LESS_OR_EQUAL,
        CompareFunction::Greater => vk::CompareOp::GREATER,
        CompareFunction::NotEqual => vk::CompareOp::NOT_EQUAL,
        CompareFunction::GreaterEqual => vk::CompareOp::GREATER_OR_EQUAL,
        CompareFunction::Always => vk::CompareOp::ALWAYS,
    }
}

fn vk_vertex_format(f: VertexFormat) -> vk::Format {
    use VertexFormat::*;
    match f {
        Uint8x2 => vk::Format::R8G8_UINT,
        Uint8x4 => vk::Format::R8G8B8A8_UINT,
        Unorm8x2 => vk::Format::R8G8_UNORM,
        Unorm8x4 => vk::Format::R8G8B8A8_UNORM,
        Uint16x2 => vk::Format::R16G16_UINT,
        Uint16x4 => vk::Format::R16G16B16A16_UINT,
        Unorm16x2 => vk::Format::R16G16_UNORM,
        Unorm16x4 => vk::Format::R16G16B16A16_UNORM,
        Float16x2 => vk::Format::R16G16_SFLOAT,
        Float16x4 => vk::Format::R16G16B16A16_SFLOAT,
        Float32 => vk::Format::R32_SFLOAT,
        Float32x2 => vk::Format::R32G32_SFLOAT,
        Float32x3 => vk::Format::R32G32B32_SFLOAT,
        Float32x4 => vk::Format::R32G32B32A32_SFLOAT,
        Uint32 => vk::Format::R32_UINT,
        Uint32x2 => vk::Format::R32G32_UINT,
        Uint32x3 => vk::Format::R32G32B32_UINT,
        Uint32x4 => vk::Format::R32G32B32A32_UINT,
        Sint32 => vk::Format::R32_SINT,
        Sint32x2 => vk::Format::R32G32_SINT,
        Sint32x3 => vk::Format::R32G32B32_SINT,
        Sint32x4 => vk::Format::R32G32B32A32_SINT,
    }
}

fn vk_blend_factor(f: BlendFactor) -> vk::BlendFactor {
    use BlendFactor::*;
    match f {
        Zero => vk::BlendFactor::ZERO,
        One => vk::BlendFactor::ONE,
        Src => vk::BlendFactor::SRC_COLOR,
        OneMinusSrc => vk::BlendFactor::ONE_MINUS_SRC_COLOR,
        SrcAlpha => vk::BlendFactor::SRC_ALPHA,
        OneMinusSrcAlpha => vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
        Dst => vk::BlendFactor::DST_COLOR,
        OneMinusDst => vk::BlendFactor::ONE_MINUS_DST_COLOR,
        DstAlpha => vk::BlendFactor::DST_ALPHA,
        OneMinusDstAlpha => vk::BlendFactor::ONE_MINUS_DST_ALPHA,
        SrcAlphaSaturated => vk::BlendFactor::SRC_ALPHA_SATURATE,
        Constant => vk::BlendFactor::CONSTANT_COLOR,
        OneMinusConstant => vk::BlendFactor::ONE_MINUS_CONSTANT_COLOR,
        Src1 => vk::BlendFactor::SRC1_COLOR,
        OneMinusSrc1 => vk::BlendFactor::ONE_MINUS_SRC1_COLOR,
        Src1Alpha => vk::BlendFactor::SRC1_ALPHA,
        OneMinusSrc1Alpha => vk::BlendFactor::ONE_MINUS_SRC1_ALPHA,
    }
}

fn vk_blend_op(o: BlendOperation) -> vk::BlendOp {
    match o {
        BlendOperation::Add => vk::BlendOp::ADD,
        BlendOperation::Subtract => vk::BlendOp::SUBTRACT,
        BlendOperation::ReverseSubtract => vk::BlendOp::REVERSE_SUBTRACT,
        BlendOperation::Min => vk::BlendOp::MIN,
        BlendOperation::Max => vk::BlendOp::MAX,
    }
}

fn vk_blend(b: Option<BlendState>, mask: ColorWrites) -> vk::PipelineColorBlendAttachmentState {
    let mut s = vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::from_raw(mask.bits()));
    if let Some(b) = b {
        // Min/max ignore the factors (Vulkan wants them ONE).
        let fix = |c: BlendComponent| match c.operation {
            BlendOperation::Min | BlendOperation::Max => (vk::BlendFactor::ONE, vk::BlendFactor::ONE),
            _ => (vk_blend_factor(c.src_factor), vk_blend_factor(c.dst_factor)),
        };
        let (cs, cd) = fix(b.color);
        let (as_, ad) = fix(b.alpha);
        s = s
            .blend_enable(true)
            .src_color_blend_factor(cs)
            .dst_color_blend_factor(cd)
            .color_blend_op(vk_blend_op(b.color.operation))
            .src_alpha_blend_factor(as_)
            .dst_alpha_blend_factor(ad)
            .alpha_blend_op(vk_blend_op(b.alpha.operation));
    }
    s
}
