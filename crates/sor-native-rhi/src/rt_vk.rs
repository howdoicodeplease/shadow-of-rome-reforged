//! Vulkan backend of the ray tracing GPU interface ([`RtGpu`]): acceleration
//! structures (VK_KHR_acceleration_structure), inline ray queries
//! (VK_KHR_ray_query), compute and raster pipelines from WGSL. No wgpu.
//!
//! # Recording
//!
//! Commands go into a *batch*, one command buffer:
//!
//! - **Host frames.** Between [`RtVk::begin`] and [`RtVk::end`], every
//!   recording call goes into the command buffer the host passed to `begin`
//!   (already begun by the host; the host ends and submits it). `end`
//!   returns a timeline semaphore and a value: the host **must** add that
//!   pair to the signal operations of the submit that carries the command
//!   buffer, and must submit it before the next call to `begin`, `flush` or
//!   `read_image`.
//! - **Setup batches.** A recording call outside a host frame (loading,
//!   tests, tools) opens an internal command buffer, which `RtVk` submits
//!   itself on the context's queue at the next `begin`, [`RtVk::flush`] or
//!   `read_image`, signalling the same timeline. So the host must not use
//!   the queue from another thread during those calls.
//!
//! Every batch gets the next timeline value (its *serial*) when it opens,
//! and batches are submitted in serial order, so the timeline's counter says
//! which batches the GPU has finished.
//!
//! # Recycling
//!
//! Staging memory (for `write_buffer` / `write_image` / TLAS instances),
//! descriptor pools, timestamp query pools, internal command buffers, and
//! every resource passed to a `destroy_*` call are tagged with the serial of
//! the batch that is open (or, outside a batch, of the last one) and are
//! reused or freed only once the timeline counter reaches that serial
//! (checked at every batch open). Dropping `RtVk` waits for the device.
//!
//! # Synchronisation
//!
//! Kept simple: every recorded command (but a run of `write_buffer`s into
//! different buffers: one for all) is preceded by a full memory barrier
//! (all commands to all commands), which also orders it after earlier
//! submissions on the queue (host commands included). RT-owned images live
//! in `GENERAL`. Imported images (the host's targets, [`RtVk::import_image`])
//! go to `GENERAL` at their first use in a batch and back to the layout
//! given at import when the batch closes (`end`, or a setup submit), so
//! between those points the host must not use them in another layout.
//! Writes (`write_buffer`, `write_image`) are a staged copy recorded at the
//! point of call. Acceleration-structure scratch memory is one buffer,
//! reused by every build (the barriers order the builds).
//!
//! Raster passes use dynamic rendering, with the viewport flipped as in
//! `rhi_vk::cmd::begin_rendering` (the WGSL is compiled without coordinate
//! adjustment, so clip space stays wgpu's).

use std::collections::VecDeque;
use sor_fast::HashMap;
use std::ffi::{c_void, CStr};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use rhi_vk::ash::{self, vk};
use rhi_vk::pipeline::{Binding, ColorTarget as VkColorTarget, Depth, GraphicsDesc, Pipeline as VkPipeline, SetLayout, VertexBuffer};
use rhi_vk::resource::{Buffer as VkBuffer, MemoryLocation, Sampler as VkSampler};
use rhi_vk::rt::{self as vrt, AccelStruct, LayeredImage, Rt, Scratch};
use rhi_vk::shader::{Shader, Stage};
use rhi_vk::{Context, Options};
use sor_native::rt::gpu::{self as g, RtGpu};

/// Bytes per staging chunk (bigger uploads get a buffer of their own).
const STAGING_CHUNK: u64 = 4 << 20;
/// Descriptor sets per pool.
const POOL_SETS: u32 = 1024;
/// Timestamp queries per batch.
const QUERIES: u32 = 256;

fn vk_format(f: g::Format) -> vk::Format {
    match f {
        g::Format::Rgba8Unorm => vk::Format::R8G8B8A8_UNORM,
        g::Format::Bgra8Unorm => vk::Format::B8G8R8A8_UNORM,
        g::Format::Rgba16Float => vk::Format::R16G16B16A16_SFLOAT,
        g::Format::Rgba32Float => vk::Format::R32G32B32A32_SFLOAT,
        g::Format::R32Float => vk::Format::R32_SFLOAT,
        g::Format::Rg16Float => vk::Format::R16G16_SFLOAT,
        g::Format::Depth32Float => vk::Format::D32_SFLOAT,
    }
}

fn vk_vertex_format(f: g::VertexFormat) -> vk::Format {
    match f {
        g::VertexFormat::Float32x2 => vk::Format::R32G32_SFLOAT,
        g::VertexFormat::Float32x3 => vk::Format::R32G32B32_SFLOAT,
        g::VertexFormat::Float32x4 => vk::Format::R32G32B32A32_SFLOAT,
        g::VertexFormat::Unorm8x4 => vk::Format::R8G8B8A8_UNORM,
    }
}

fn vk_compare(c: g::Compare) -> vk::CompareOp {
    match c {
        g::Compare::Always => vk::CompareOp::ALWAYS,
        g::Compare::Equal => vk::CompareOp::EQUAL,
        g::Compare::Greater => vk::CompareOp::GREATER,
        g::Compare::GreaterEqual => vk::CompareOp::GREATER_OR_EQUAL,
        g::Compare::Less => vk::CompareOp::LESS,
        g::Compare::LessEqual => vk::CompareOp::LESS_OR_EQUAL,
    }
}

fn aspect_of(f: g::Format) -> vk::ImageAspectFlags {
    if f.is_depth() {
        vk::ImageAspectFlags::DEPTH
    } else {
        vk::ImageAspectFlags::COLOR
    }
}

// ---- shader reflection ----

/// One descriptor a pipeline uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Slot {
    binding: u32,
    ty: vk::DescriptorType,
    /// `texture_2d_array` / storage array: bind the all-layers view.
    array: bool,
}

/// SPIR-V per entry point and the descriptors they use, by group.
struct Compiled {
    words: Vec<Vec<u32>>,
    groups: Vec<Vec<Slot>>,
}

/// Compiles entry points of one WGSL source to SPIR-V (bindings keep their
/// WGSL group/binding as set/binding, as in `rhi_vk::shader`) and reflects
/// the bindings the entry points use.
fn compile(src: &str, entries: &[(naga::ShaderStage, &str)]) -> Result<Compiled, String> {
    // Parsed once per source (several pipelines share one).
    let parsed = crate::pipe_memo::parse(src)?;
    let (module, info) = (&parsed.module, &parsed.info);
    let guards = shader_guards() || !module.types.iter().any(|(_, t)| matches!(t.inner, naga::TypeInner::RayQuery { .. }));
    let options = naga::back::spv::Options {
        lang_version: (1, 4),
        // Clip space stays wgpu's: the viewport is flipped instead.
        flags: naga::back::spv::WriterFlags::CLAMP_FRAG_DEPTH,
        // As in `rhi_dx12::rt::entry_hlsl`: `trace` checks its rays itself.
        ray_query_initialization_tracking: guards,
        trace_ray_argument_validation: guards,
        force_loop_bounding: guards,
        ..Default::default()
    };
    let mut groups: Vec<Vec<Slot>> = Vec::new();
    let mut words = Vec::new();
    for &(stage, name) in entries {
        let index = module
            .entry_points
            .iter()
            .position(|e| e.name == name && e.stage == stage)
            .ok_or_else(|| format!("no {stage:?} entry point `{name}`"))?;
        let uses = info.get_entry_point(index);
        for (h, var) in module.global_variables.iter() {
            if uses[h].is_empty() {
                continue;
            }
            let Some(rb) = var.binding.as_ref() else { continue };
            let inner = &module.types[var.ty].inner;
            let (ty, array) = match var.space {
                naga::AddressSpace::Uniform => (vk::DescriptorType::UNIFORM_BUFFER, false),
                naga::AddressSpace::Storage { .. } => (vk::DescriptorType::STORAGE_BUFFER, false),
                naga::AddressSpace::Handle => match inner {
                    naga::TypeInner::Image { arrayed, class, .. } => match class {
                        naga::ImageClass::Storage { .. } => (vk::DescriptorType::STORAGE_IMAGE, *arrayed),
                        _ => (vk::DescriptorType::SAMPLED_IMAGE, *arrayed),
                    },
                    naga::TypeInner::Sampler { .. } => (vk::DescriptorType::SAMPLER, false),
                    naga::TypeInner::AccelerationStructure { .. } => (vk::DescriptorType::ACCELERATION_STRUCTURE_KHR, false),
                    other => return Err(format!("binding {}/{}: unsupported type {other:?}", rb.group, rb.binding)),
                },
                other => return Err(format!("binding {}/{}: unsupported space {other:?}", rb.group, rb.binding)),
            };
            let gi = rb.group as usize;
            if groups.len() <= gi {
                groups.resize(gi + 1, Vec::new());
            }
            let slot = Slot { binding: rb.binding, ty, array };
            match groups[gi].iter().find(|s| s.binding == rb.binding) {
                Some(s) if *s != slot => {
                    return Err(format!("binding {}/{} used as {:?} and {:?}", rb.group, rb.binding, s.ty, ty));
                }
                Some(_) => {}
                None => groups[gi].push(slot),
            }
        }
        let pipeline = naga::back::spv::PipelineOptions {
            shader_stage: stage,
            entry_point: name.to_string(),
        };
        words.push(naga::back::spv::write_vec(module, info, &options, Some(&pipeline)).map_err(|e| e.to_string())?);
    }
    for g in &mut groups {
        g.sort_by_key(|s| s.binding);
    }
    Ok(Compiled { words, groups })
}

/// `SOR_RT_SHADER_GUARDS=1`: naga's own checks around every ray and loop, as
/// before (for comparing).
fn shader_guards() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RT_SHADER_GUARDS").as_deref() == Ok("1"))
}

static COMPILED: crate::pipe_memo::Memo<Compiled> = crate::pipe_memo::Memo::new();

fn compiled_key(src: &str, entries: &[(naga::ShaderStage, &str)]) -> u64 {
    let mut parts: Vec<&[u8]> = vec![b"rt_vk v1", src.as_bytes()];
    for (stage, name) in entries {
        parts.push(match stage {
            naga::ShaderStage::Vertex => b"vs",
            naga::ShaderStage::Fragment => b"fs",
            _ => b"cs",
        });
        parts.push(name.as_bytes());
    }
    crate::pipe_memo::key(&parts)
}

/// [`compile`], once per process for each source and entry points (a
/// `warm_pipelines` worker may have done it already).
fn compiled(src: &str, entries: &[(naga::ShaderStage, &str)]) -> Result<Arc<Compiled>, String> {
    COMPILED.get(compiled_key(src, entries), || compile(src, entries))
}

/// The device objects of a compute pipeline.
type Built = (VkPipeline, Vec<SetLayout>);
/// Compute pipelines the warm-up threads made or are making, by
/// `compiled_key`, until `compute_pipeline` takes them.
type BuiltMemo = crate::pipe_memo::Memo<std::sync::Mutex<Option<Built>>>;

fn set_layouts(ctx: &Arc<Context>, groups: &[Vec<Slot>], stages: vk::ShaderStageFlags) -> rhi_vk::Result<Vec<SetLayout>> {
    groups
        .iter()
        .map(|slots| {
            let b: Vec<Binding> = slots.iter().map(|s| Binding { binding: s.binding, kind: s.ty, count: 1, stages }).collect();
            SetLayout::new(ctx, &b)
        })
        .collect()
}

/// The slow part is the driver compiling the shader: up to 0.5 s each the
/// first time after an update, almost nothing once its own cache has it.
fn build_compute(ctx: &Arc<Context>, wgsl: &str, entry: &str) -> Result<Built, String> {
    let c = compiled(wgsl, &[(naga::ShaderStage::Compute, entry)])?;
    let shader = Shader::from_spirv(ctx, &c.words[0], Stage::Compute, entry).map_err(|e| e.to_string())?;
    let sets = set_layouts(ctx, &c.groups, vk::ShaderStageFlags::COMPUTE).map_err(|e| e.to_string())?;
    let refs: Vec<&SetLayout> = sets.iter().collect();
    let pipe = VkPipeline::compute(ctx, &shader, &refs, 0).map_err(|e| e.to_string())?;
    Ok((pipe, sets))
}

fn warm_entries(e: crate::pipe_memo::WarmEntry) -> Vec<(naga::ShaderStage, &'static str)> {
    match e {
        crate::pipe_memo::WarmEntry::Compute(c) => vec![(naga::ShaderStage::Compute, c)],
        crate::pipe_memo::WarmEntry::Raster(v, f) => vec![(naga::ShaderStage::Vertex, v), (naga::ShaderStage::Fragment, f)],
    }
}

// ---- resources ----

struct BufRes {
    buf: VkBuffer,
    size: u64,
}

enum ImgKind {
    Owned(LayeredImage),
    Imported { raw: vk::Image, view: vk::ImageView, home: vk::ImageLayout },
}

struct ImgRes {
    kind: ImgKind,
    format: g::Format,
    size: [u32; 2],
    layers: u32,
    mips: u32,
    /// Layout at the current end of the recorded command stream.
    layout: vk::ImageLayout,
}

impl ImgRes {
    fn raw(&self) -> vk::Image {
        match &self.kind {
            ImgKind::Owned(i) => i.raw,
            ImgKind::Imported { raw, .. } => *raw,
        }
    }

    fn view(&self, array: bool) -> vk::ImageView {
        match &self.kind {
            ImgKind::Owned(i) if array => i.view_array,
            ImgKind::Owned(i) => i.view_2d,
            ImgKind::Imported { view, .. } => *view,
        }
    }

    fn range(&self) -> vk::ImageSubresourceRange {
        vk::ImageSubresourceRange {
            aspect_mask: aspect_of(self.format),
            base_mip_level: 0,
            level_count: self.mips,
            base_array_layer: 0,
            layer_count: self.layers,
        }
    }
}

struct BlasRes {
    accel: AccelStruct,
    desc: g::BlasDesc,
    flags: vk::BuildAccelerationStructureFlagsKHR,
    scratch: u64,
    /// The meshes of one made with `create_joined_blas`.
    joined: Vec<g::BlasDesc>,
}

struct TlasRes {
    accel: AccelStruct,
    instances: VkBuffer,
    max: u32,
    scratch: u64,
}

struct GroupInfo {
    layout: vk::DescriptorSetLayout,
    slots: Vec<Slot>,
}

/// What recording needs of a pipeline (shared so draws can borrow it while
/// the backend is mutated).
struct PipeInfo {
    label: String,
    raw: vk::Pipeline,
    layout: vk::PipelineLayout,
    bind_point: vk::PipelineBindPoint,
    groups: Vec<GroupInfo>,
    vertex_stride: u32,
}

struct PipeRes {
    info: Arc<PipeInfo>,
    _pipe: VkPipeline,
    _sets: Vec<SetLayout>,
}

/// Something freed once the GPU finished a batch.
#[allow(dead_code)] // held only to be dropped
enum Garbage {
    Buffer(VkBuffer),
    Image(LayeredImage),
    Accel(AccelStruct),
    Scratch(Scratch),
    Micromap(vrt::Micromap),
}

/// The open batch.
struct Rec {
    cb: vk::CommandBuffer,
    serial: u64,
    /// The host's command buffer (else ours, a setup batch).
    host: bool,
    /// Staging chunks in use; the last is current, `used` bytes into it.
    staging: Vec<VkBuffer>,
    used: u64,
    /// Descriptor pools; the last is current.
    pools: Vec<vk::DescriptorPool>,
    garbage: Vec<Garbage>,
    /// Timestamp pool and the phases written into it: (name, first query).
    queries: Option<vk::QueryPool>,
    phases: Vec<(&'static str, u32)>,
    next_query: u32,
    /// A phase is open (its end timestamp is not written yet).
    phase_open: bool,
}

/// A closed batch, waiting for the GPU.
struct Retired {
    serial: u64,
    staging: Vec<VkBuffer>,
    pools: Vec<vk::DescriptorPool>,
    cb: Option<vk::CommandBuffer>,
    garbage: Vec<Garbage>,
    queries: Option<vk::QueryPool>,
    phases: Vec<(&'static str, u32)>,
}

/// Validation messages routed through a debug messenger (standalone mode).
struct Messenger {
    loader: ash::ext::debug_utils::Instance,
    raw: vk::DebugUtilsMessengerEXT,
    errors: Box<AtomicU32>,
}

unsafe extern "system" fn on_message(
    severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    _ty: vk::DebugUtilsMessageTypeFlagsEXT,
    data: *const vk::DebugUtilsMessengerCallbackDataEXT<'_>,
    user: *mut c_void,
) -> vk::Bool32 {
    // SAFETY: Vulkan passes valid callback data for the call, and `user` is
    // the `AtomicU32` the messenger was made with (it outlives the
    // messenger).
    unsafe {
        let msg = if data.is_null() || (*data).p_message.is_null() {
            String::new()
        } else {
            CStr::from_ptr((*data).p_message).to_string_lossy().into_owned()
        };
        if severity.contains(vk::DebugUtilsMessageSeverityFlagsEXT::ERROR) {
            (*(user as *const AtomicU32)).fetch_add(1, Ordering::Relaxed);
            eprintln!("rt_vk validation error: {msg}");
        } else {
            eprintln!("rt_vk validation: {msg}");
        }
    }
    vk::FALSE
}

/// The Vulkan [`RtGpu`]. See the module docs for the host contract.
pub struct RtVk {
    ctx: Arc<Context>,
    rt: Option<Rt>,
    buffers: Vec<Option<BufRes>>,
    images: Vec<Option<ImgRes>>,
    samplers: Vec<VkSampler>,
    blases: Vec<Option<BlasRes>>,
    tlases: Vec<Option<TlasRes>>,
    pipelines: Vec<PipeRes>,
    built: Arc<BuiltMemo>,
    /// Pipelines `warm_pipelines` has handed to its threads.
    warm_asked: sor_fast::HashSet<u64>,
    scratch: Option<Scratch>,
    /// Opacity micromaps (cut-out BLASes), and their functions when the
    /// device has them.
    micromaps: Vec<Option<vrt::Micromap>>,
    omm_fn: Option<ash::ext::opacity_micromap::DeviceFn>,

    rec: Option<Rec>,
    timeline: vk::Semaphore,
    /// Serial the next batch gets.
    next_serial: u64,
    retired: VecDeque<Retired>,
    staging_free: Vec<VkBuffer>,
    /// How many of them nobody needed lately (see `collect`).
    staging_spare: Spare,
    /// While the open batch ends in a barrier then `write_buffer` copies:
    /// the buffers those wrote. A copy into another one needs no barrier
    /// of its own.
    copies: Option<sor_fast::HashSet<vk::Buffer>>,
    pools_free: Vec<vk::DescriptorPool>,
    queries_free: Vec<vk::QueryPool>,
    cmd_pool: vk::CommandPool,
    cbs_free: Vec<vk::CommandBuffer>,

    timestamps: bool,
    timestamp_ms: f32,
    /// Timers on (set by [`RtVk::set_timers`]).
    timers: bool,
    times: HashMap<&'static str, (f64, u32)>,
    time_order: Vec<&'static str>,

    messenger: Option<Messenger>,
}

/// `SOR_VK_RING=0` (as in sor-gpu): a barrier before every copy.
fn copy_runs() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_VK_RING").as_deref() != Ok("0"))
}

/// Finds out how many chunks of a free list stay unused: the fewest that
/// lay in it at any time in a while. They are freed one at a time.
#[derive(Default)]
struct Spare {
    seen: u32,
    fewest: usize,
    drop: usize,
}

impl Spare {
    /// Looks between two spare counts (about 5 s of play).
    const EVERY: u32 = 600;

    /// `free` chunks lie in the list now: whether one should go.
    fn one_too_many(&mut self, free: usize) -> bool {
        self.fewest = if self.seen == 0 { free } else { self.fewest.min(free) };
        self.seen += 1;
        if self.seen >= Self::EVERY {
            self.seen = 0;
            // One stays for a busier moment.
            self.drop = self.fewest.saturating_sub(1);
        }
        let go = self.drop > 0 && free > 0;
        if go {
            self.drop -= 1;
            // The one that goes was among the fewest.
            self.fewest = self.fewest.saturating_sub(1);
        }
        go
    }
}

impl RtVk {
    /// On the host's device. Ray tracing is on when the device was opened
    /// with ray query (`ctx.info.ray_query`).
    pub fn new(ctx: Arc<Context>) -> rhi_vk::Result<Self> {
        let rt = if ctx.info.ray_query { Some(Rt::new(&ctx)?) } else { None };
        let mut ti = vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE).initial_value(0);
        let sci = vk::SemaphoreCreateInfo::default().push_next(&mut ti);
        // SAFETY: valid device and create info.
        let timeline = unsafe { ctx.device.create_semaphore(&sci, None) }.map_err(|e| rhi_vk::Error::Vk("vkCreateSemaphore", e))?;
        let pci = vk::CommandPoolCreateInfo::default()
            .queue_family_index(ctx.queue_family)
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER);
        // SAFETY: valid device and create info.
        let cmd_pool = match unsafe { ctx.device.create_command_pool(&pci, None) } {
            Ok(p) => p,
            Err(e) => {
                // SAFETY: unused semaphore from this device.
                unsafe { ctx.device.destroy_semaphore(timeline, None) };
                return Err(rhi_vk::Error::Vk("vkCreateCommandPool", e));
            }
        };
        // SAFETY: queries on the context's physical device.
        let (props, families) = unsafe {
            (
                ctx.instance.get_physical_device_properties(ctx.physical),
                ctx.instance.get_physical_device_queue_family_properties(ctx.physical),
            )
        };
        let timestamps = props.limits.timestamp_compute_and_graphics == vk::TRUE
            && families.get(ctx.queue_family as usize).is_some_and(|f| f.timestamp_valid_bits > 0);
        Ok(RtVk {
            rt,
            buffers: Vec::new(),
            images: Vec::new(),
            samplers: Vec::new(),
            blases: Vec::new(),
            tlases: Vec::new(),
            pipelines: Vec::new(),
            built: Arc::new(BuiltMemo::new()),
            warm_asked: Default::default(),
            scratch: None,
            micromaps: Vec::new(),
            omm_fn: None,
            rec: None,
            timeline,
            next_serial: 1,
            retired: VecDeque::new(),
            staging_free: Vec::new(),
            staging_spare: Spare::default(),
            copies: None,
            pools_free: Vec::new(),
            queries_free: Vec::new(),
            cmd_pool,
            cbs_free: Vec::new(),
            timestamps,
            timestamp_ms: props.limits.timestamp_period / 1.0e6,
            timers: false,
            times: HashMap::new(),
            time_order: Vec::new(),
            messenger: None,
            ctx,
        })
    }

    /// Tests and tools: opens its own device (validation off).
    pub fn standalone() -> rhi_vk::Result<Self> {
        Self::standalone_with(&Options::default())
    }

    /// [`RtVk::standalone`] with options. With `validation`, validation
    /// messages are printed and errors counted ([`RtVk::validation_errors`]).
    pub fn standalone_with(opts: &Options) -> rhi_vk::Result<Self> {
        let ctx = Arc::new(Context::new(opts)?);
        let mut me = Self::new(ctx)?;
        if opts.validation && me.ctx.instance_extensions.contains(&ash::ext::debug_utils::NAME) {
            let loader = ash::ext::debug_utils::Instance::new(&me.ctx.entry, &me.ctx.instance);
            let errors = Box::new(AtomicU32::new(0));
            let ci = vk::DebugUtilsMessengerCreateInfoEXT::default()
                .message_severity(vk::DebugUtilsMessageSeverityFlagsEXT::WARNING | vk::DebugUtilsMessageSeverityFlagsEXT::ERROR)
                .message_type(
                    vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                        | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                        | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE,
                )
                .pfn_user_callback(Some(on_message))
                .user_data((&*errors as *const AtomicU32).cast_mut().cast());
            // SAFETY: the instance has VK_EXT_debug_utils on; the user data
            // (a boxed counter) lives until the messenger is destroyed in
            // `Drop`.
            let raw = unsafe { loader.create_debug_utils_messenger(&ci, None) }
                .map_err(|e| rhi_vk::Error::Vk("vkCreateDebugUtilsMessengerEXT", e))?;
            me.messenger = Some(Messenger { loader, raw, errors });
        }
        Ok(me)
    }

    /// The device.
    pub fn context(&self) -> &Arc<Context> {
        &self.ctx
    }

    /// Validation errors seen so far (standalone with validation; else 0).
    pub fn validation_errors(&self) -> u32 {
        self.messenger.as_ref().map_or(0, |m| m.errors.load(Ordering::Relaxed))
    }

    /// Turns GPU timers ([`RtGpu::timer`]) on or off.
    pub fn set_timers(&mut self, on: bool) {
        self.timers = on && self.timestamps;
    }

    /// Starts recording a host frame into `cb` (recording, begun by the
    /// host). Submits any pending setup batch first.
    pub fn begin(&mut self, cb: vk::CommandBuffer) {
        assert!(!self.rec.as_ref().is_some_and(|r| r.host), "rt_vk: begin inside a frame");
        self.flush();
        self.open(Some(cb));
    }

    /// Ends the host frame: imported images go back to their layouts. The
    /// host must signal the returned timeline semaphore to the returned value
    /// in the submit that carries the frame's command buffer.
    pub fn end(&mut self) -> (vk::Semaphore, u64) {
        assert!(self.rec.as_ref().is_some_and(|r| r.host), "rt_vk: end without begin");
        let serial = self.close(None);
        (self.timeline, serial)
    }

    /// Submits the pending setup batch, if any (not inside a host frame).
    /// Returns its timeline value.
    pub fn flush(&mut self) -> Option<u64> {
        let (cb, host) = self.rec.as_ref().map(|r| (r.cb, r.host))?;
        if host {
            return None;
        }
        self.close_commands();
        // SAFETY: our command buffer, recorded since `open`.
        unsafe { self.ctx.device.end_command_buffer(cb) }.expect("rt_vk: vkEndCommandBuffer");
        let serial = rec_serial(&self.rec);
        let signal = [vk::SemaphoreSubmitInfo::default()
            .semaphore(self.timeline)
            .value(serial)
            .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
        let cbs = [vk::CommandBufferSubmitInfo::default().command_buffer(cb)];
        let si = [vk::SubmitInfo2::default().command_buffer_infos(&cbs).signal_semaphore_infos(&signal)];
        // SAFETY: the host does not use the queue during this call (module
        // docs); the command buffer is ended and everything it uses is kept
        // until the timeline reaches `serial`.
        let _q = self.ctx.queue_lock.lock().unwrap();
        // SAFETY: see above; the queue is locked.
        unsafe { self.ctx.device.queue_submit2(self.ctx.queue, &si, vk::Fence::null()) }.expect("rt_vk: vkQueueSubmit2");
        drop(_q);
        Some(self.close(Some(cb)))
    }

    /// Waits until the GPU finished the batch with timeline value `serial`.
    pub fn wait(&self, serial: u64) {
        let sems = [self.timeline];
        let vals = [serial];
        let wi = vk::SemaphoreWaitInfo::default().semaphores(&sems).values(&vals);
        // SAFETY: our timeline semaphore.
        unsafe { self.ctx.device.wait_semaphores(&wi, u64::MAX) }.expect("rt_vk: vkWaitSemaphores");
    }

    /// Wraps an image the host owns (e.g. the game's colour or depth
    /// target). It is in `layout` whenever no batch is using it, and RtVk
    /// returns it there when each batch closes. `view` is a 2D view of
    /// layer 0 (all of it for depth).
    pub fn import_image(&mut self, image: vk::Image, view: vk::ImageView, format: g::Format, size: [u32; 2], layout: vk::ImageLayout) -> g::Image {
        self.images.push(Some(ImgRes {
            kind: ImgKind::Imported { raw: image, view, home: layout },
            format,
            size,
            layers: 1,
            mips: 1,
            layout,
        }));
        g::Image(self.images.len() as u32 - 1)
    }

    /// The raw image, its 2D view (layer 0; depth aspect for depth), format
    /// and size, for an SDK that records into RtVk's batch
    /// ([`RtVk::external_commands`]).
    pub fn raw_image(&self, image: g::Image) -> (vk::Image, vk::ImageView, vk::Format, [u32; 2]) {
        let res = self.image(image);
        (res.raw(), res.view(false), vk_format(res.format), res.size)
    }

    /// For commands recorded by someone else (an SDK such as NGX) into the
    /// open batch: records the barrier RtVk puts before its own commands
    /// (all earlier work finished and visible; `images` in `GENERAL`) and
    /// returns the batch's command buffer (opening a setup batch if none is
    /// open). The caller records into it right away, leaves every RtVk
    /// image in `GENERAL`, and records nothing in a render pass; RtVk's
    /// next command barriers again, so it sees the caller's writes.
    pub fn external_commands(&mut self, images: &[g::Image]) -> vk::CommandBuffer {
        self.barrier(images);
        self.cb()
    }

    /// Forgets an imported image (back in its import layout first if a batch
    /// is using it). The host still owns it; it must keep it alive until the
    /// GPU finished the batches that used it.
    pub fn release_image(&mut self, image: g::Image) {
        let Some(res) = self.images.get(image.0 as usize).and_then(|i| i.as_ref()) else { return };
        let ImgKind::Imported { home, .. } = res.kind else {
            panic!("rt_vk: release_image of an image RtVk made (use destroy_image)");
        };
        if let Some(cb) = self.rec.as_ref().map(|r| r.cb).filter(|_| res.layout != home && home != vk::ImageLayout::UNDEFINED) {
            let b = [image_barrier(res, res.layout, home)];
            let di = vk::DependencyInfo::default().image_memory_barriers(&b);
            // SAFETY: `cb` is recording outside a render pass; the image is live.
            unsafe { self.ctx.device.cmd_pipeline_barrier2(cb, &di) };
        }
        self.images[image.0 as usize] = None;
    }

    // ---- batches ----

    fn completed(&self) -> u64 {
        // SAFETY: our timeline semaphore.
        unsafe { self.ctx.device.get_semaphore_counter_value(self.timeline) }.expect("rt_vk: vkGetSemaphoreCounterValue")
    }

    /// After a failed allocation: waits (at most 2 s) for the batches
    /// already handed over, then drops what they held (destroyed buffers,
    /// images and BLAS wait there until the GPU is done with them).
    fn reclaim(&mut self) {
        if let Some(serial) = self.retired.back().map(|r| r.serial) {
            let sems = [self.timeline];
            let vals = [serial];
            let wi = vk::SemaphoreWaitInfo::default().semaphores(&sems).values(&vals);
            // SAFETY: our timeline semaphore; a timeout only means some
            // garbage stays a little longer.
            let _ = unsafe { self.ctx.device.wait_semaphores(&wi, 2_000_000_000) };
        }
        self.collect();
    }

    /// Recycles what finished batches held.
    fn collect(&mut self) {
        let done = self.completed();
        // A load fills up to 40 chunks, play needs two or three.
        if self.staging_spare.one_too_many(self.staging_free.len()) {
            self.staging_free.pop();
        }
        while self.retired.front().is_some_and(|r| r.serial <= done) {
            let r = self.retired.pop_front().unwrap();
            for p in r.pools {
                // SAFETY: the GPU finished the batch that used the pool's sets.
                unsafe { self.ctx.device.reset_descriptor_pool(p, vk::DescriptorPoolResetFlags::empty()) }.expect("rt_vk: vkResetDescriptorPool");
                self.pools_free.push(p);
            }
            for s in r.staging {
                if s.size == STAGING_CHUNK {
                    self.staging_free.push(s);
                }
            }
            if let Some(cb) = r.cb {
                self.cbs_free.push(cb);
            }
            if let Some(q) = r.queries {
                if !r.phases.is_empty() {
                    self.read_times(q, &r.phases);
                }
                self.queries_free.push(q);
            }
            drop(r.garbage);
        }
    }

    fn read_times(&mut self, pool: vk::QueryPool, phases: &[(&'static str, u32)]) {
        let n = phases.iter().map(|p| p.1 + 2).max().unwrap_or(0) as usize;
        let mut data = vec![0u64; n];
        // SAFETY: the batch that wrote these queries finished; every phase
        // wrote both its queries.
        let ok = unsafe { self.ctx.device.get_query_pool_results(pool, 0, &mut data, vk::QueryResultFlags::TYPE_64) };
        if ok.is_err() {
            return;
        }
        for &(name, q) in phases {
            let ms = data[q as usize + 1].wrapping_sub(data[q as usize]) as f64 * self.timestamp_ms as f64;
            let e = self.times.entry(name).or_insert_with(|| (0.0, 0));
            if e.1 == 0 && e.0 == 0.0 && !self.time_order.contains(&name) {
                self.time_order.push(name);
            }
            e.0 += ms;
            e.1 += 1;
        }
    }

    fn open(&mut self, host_cb: Option<vk::CommandBuffer>) {
        self.copies = None;
        self.collect();
        let serial = self.next_serial;
        self.next_serial += 1;
        let cb = match host_cb {
            Some(cb) => cb,
            None => {
                let cb = match self.cbs_free.pop() {
                    Some(cb) => cb,
                    None => {
                        let ai = vk::CommandBufferAllocateInfo::default()
                            .command_pool(self.cmd_pool)
                            .level(vk::CommandBufferLevel::PRIMARY)
                            .command_buffer_count(1);
                        // SAFETY: our pool, used from this thread only.
                        unsafe { self.ctx.device.allocate_command_buffers(&ai) }.expect("rt_vk: vkAllocateCommandBuffers")[0]
                    }
                };
                // SAFETY: the GPU finished the batch that last used `cb`
                // (it came back through `collect`), or it is new.
                unsafe {
                    self.ctx.device.reset_command_buffer(cb, vk::CommandBufferResetFlags::empty()).expect("rt_vk: vkResetCommandBuffer");
                    self.ctx
                        .device
                        .begin_command_buffer(cb, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT))
                        .expect("rt_vk: vkBeginCommandBuffer");
                }
                cb
            }
        };
        self.rec = Some(Rec {
            cb,
            serial,
            host: host_cb.is_some(),
            staging: Vec::new(),
            used: 0,
            pools: Vec::new(),
            garbage: Vec::new(),
            queries: None,
            phases: Vec::new(),
            next_query: 0,
            phase_open: false,
        });
    }

    /// The open batch's command buffer (opens a setup batch if none).
    fn cb(&mut self) -> vk::CommandBuffer {
        if self.rec.is_none() {
            self.open(None);
        }
        self.rec.as_ref().unwrap().cb
    }

    /// Last commands of a batch: ends a timer phase, sends imported images
    /// home, and makes everything visible to what follows.
    fn close_commands(&mut self) {
        self.copies = None;
        self.end_timer();
        let cb = self.rec.as_ref().unwrap().cb;
        let mut barriers = Vec::new();
        for res in self.images.iter_mut().flatten() {
            if let ImgKind::Imported { home, .. } = res.kind {
                if res.layout != home {
                    if home != vk::ImageLayout::UNDEFINED {
                        barriers.push(image_barrier(res, res.layout, home));
                    }
                    res.layout = home;
                }
            }
        }
        let mb = [full_barrier()];
        let di = vk::DependencyInfo::default().memory_barriers(&mb).image_memory_barriers(&barriers);
        // SAFETY: `cb` is recording outside a render pass; the images are live.
        unsafe { self.ctx.device.cmd_pipeline_barrier2(cb, &di) };
    }

    /// Retires the open batch. Returns its serial.
    fn close(&mut self, own_cb: Option<vk::CommandBuffer>) -> u64 {
        if self.rec.as_ref().is_some_and(|r| r.host) {
            self.close_commands();
        }
        let r = self.rec.take().unwrap();
        self.retired.push_back(Retired {
            serial: r.serial,
            staging: r.staging,
            pools: r.pools,
            cb: own_cb,
            garbage: r.garbage,
            queries: r.queries,
            phases: r.phases,
        });
        r.serial
    }

    /// Frees `g` once the GPU is past the open (or last) batch.
    fn discard(&mut self, g: Garbage) {
        match self.rec.as_mut() {
            Some(r) => r.garbage.push(g),
            None => {
                let serial = self.next_serial - 1;
                match self.retired.back_mut() {
                    Some(r) if r.serial == serial => r.garbage.push(g),
                    _ => self.retired.push_back(Retired {
                        serial,
                        staging: Vec::new(),
                        pools: Vec::new(),
                        cb: None,
                        garbage: vec![g],
                        queries: None,
                        phases: Vec::new(),
                    }),
                }
            }
        }
    }

    /// The barrier before every command: all earlier work done and visible,
    /// and `images` in `GENERAL`.
    fn barrier(&mut self, images: &[g::Image]) {
        self.copies = None;
        let cb = self.cb();
        let mut ibs = Vec::new();
        for i in images {
            let res = self.images[i.0 as usize].as_mut().expect("rt_vk: use of a destroyed image");
            if res.layout != vk::ImageLayout::GENERAL {
                ibs.push(image_barrier(res, res.layout, vk::ImageLayout::GENERAL));
                res.layout = vk::ImageLayout::GENERAL;
            }
        }
        let mb = [full_barrier()];
        let di = vk::DependencyInfo::default().memory_barriers(&mb).image_memory_barriers(&ibs);
        // SAFETY: `cb` is recording outside a render pass; the images are live.
        unsafe { self.ctx.device.cmd_pipeline_barrier2(cb, &di) };
    }

    /// Copies `data` into staging memory of the open batch. Returns the
    /// staging buffer and offset (aligned to `align`).
    fn stage(&mut self, data: &[u8], align: u64) -> (vk::Buffer, u64) {
        self.cb();
        let rec = self.rec.as_mut().unwrap();
        let len = data.len() as u64;
        let at = vrt::align_up(rec.used, align);
        let fits = rec.staging.last().is_some_and(|b| at + len <= b.size);
        let at = if fits {
            at
        } else {
            let buf = if len <= STAGING_CHUNK {
                match self.staging_free.pop() {
                    Some(b) => b,
                    None => VkBuffer::new(&self.ctx, STAGING_CHUNK, vk::BufferUsageFlags::TRANSFER_SRC, MemoryLocation::CpuToGpu, "rt staging")
                        .expect("rt_vk: staging buffer"),
                }
            } else {
                VkBuffer::new(&self.ctx, len, vk::BufferUsageFlags::TRANSFER_SRC, MemoryLocation::CpuToGpu, "rt staging (big)").expect("rt_vk: staging buffer")
            };
            rec.staging.push(buf);
            0
        };
        let buf = rec.staging.last_mut().unwrap();
        buf.write(at as usize, data);
        rec.used = at + len;
        (buf.raw, at)
    }

    fn new_pool(&self) -> vk::DescriptorPool {
        let n = POOL_SETS;
        let mut sizes = vec![
            vk::DescriptorPoolSize { ty: vk::DescriptorType::UNIFORM_BUFFER, descriptor_count: n * 4 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_BUFFER, descriptor_count: n * 8 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLED_IMAGE, descriptor_count: n * 16 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_IMAGE, descriptor_count: n * 4 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLER, descriptor_count: n * 2 },
        ];
        if self.rt.is_some() {
            sizes.push(vk::DescriptorPoolSize { ty: vk::DescriptorType::ACCELERATION_STRUCTURE_KHR, descriptor_count: n });
        }
        let ci = vk::DescriptorPoolCreateInfo::default().max_sets(n).pool_sizes(&sizes);
        // SAFETY: valid device and create info.
        unsafe { self.ctx.device.create_descriptor_pool(&ci, None) }.expect("rt_vk: vkCreateDescriptorPool")
    }

    fn alloc_set(&mut self, layout: vk::DescriptorSetLayout) -> vk::DescriptorSet {
        let l = [layout];
        if let Some(&p) = self.rec.as_ref().unwrap().pools.last() {
            match continue_alloc(&self.ctx, p, &l) {
                Ok(s) => return s,
                Err(vk::Result::ERROR_OUT_OF_POOL_MEMORY | vk::Result::ERROR_FRAGMENTED_POOL) => {}
                Err(e) => panic!("rt_vk: descriptor set: {e:?}"),
            }
        }
        let p = self.pools_free.pop().unwrap_or_else(|| self.new_pool());
        self.rec.as_mut().unwrap().pools.push(p);
        continue_alloc(&self.ctx, p, &l).unwrap_or_else(|e| panic!("rt_vk: descriptor set: {e:?}"))
    }

    /// Binds the descriptor sets `binds` give for `pipe`, skipping groups
    /// whose resources equal what `bound` says is bound already.
    fn bind_groups(&mut self, pipe: &PipeInfo, binds: &[g::Bind], bound: &mut [Option<Vec<g::Res>>]) {
        let cb = self.cb();
        for (gi, group) in pipe.groups.iter().enumerate() {
            if group.slots.is_empty() {
                continue;
            }
            let key: Vec<g::Res> = group
                .slots
                .iter()
                .map(|s| {
                    binds
                        .iter()
                        .find(|b| b.group as usize == gi && b.binding == s.binding)
                        .unwrap_or_else(|| panic!("rt_vk: {}: nothing bound at @group({gi}) @binding({})", pipe.label, s.binding))
                        .res
                })
                .collect();
            if bound[gi].as_ref() == Some(&key) {
                continue;
            }
            let set = self.alloc_set(group.layout);
            for (slot, res) in group.slots.iter().zip(&key) {
                self.write_descriptor(&pipe.label, set, *slot, *res);
            }
            // SAFETY: `cb` is recording with `pipe` bound; the set was written
            // above with live resources that are kept until the batch ends.
            unsafe { self.ctx.device.cmd_bind_descriptor_sets(cb, pipe.bind_point, pipe.layout, gi as u32, &[set], &[]) };
            bound[gi] = Some(key);
        }
    }

    fn write_descriptor(&self, label: &str, set: vk::DescriptorSet, slot: Slot, res: g::Res) {
        let w = vk::WriteDescriptorSet::default().dst_set(set).dst_binding(slot.binding).descriptor_type(slot.ty);
        let dev = &self.ctx.device;
        let mismatch = || panic!("rt_vk: {label}: binding {} is {:?}, bound {res:?}", slot.binding, slot.ty);
        match (slot.ty, res) {
            (vk::DescriptorType::UNIFORM_BUFFER, g::Res::Uniform { buffer, offset, size }) => {
                let bi = [vk::DescriptorBufferInfo { buffer: self.buffer(buffer).buf.raw, offset, range: size }];
                // SAFETY: the set and buffer are live.
                unsafe { dev.update_descriptor_sets(&[w.buffer_info(&bi)], &[]) };
            }
            (vk::DescriptorType::STORAGE_BUFFER, g::Res::Storage(buffer)) => {
                let bi = [vk::DescriptorBufferInfo { buffer: self.buffer(buffer).buf.raw, offset: 0, range: vk::WHOLE_SIZE }];
                // SAFETY: as above.
                unsafe { dev.update_descriptor_sets(&[w.buffer_info(&bi)], &[]) };
            }
            (vk::DescriptorType::SAMPLED_IMAGE, g::Res::Texture(image)) | (vk::DescriptorType::STORAGE_IMAGE, g::Res::StorageImage(image)) => {
                let ii = [vk::DescriptorImageInfo {
                    sampler: vk::Sampler::null(),
                    image_view: self.image(image).view(slot.array),
                    image_layout: vk::ImageLayout::GENERAL,
                }];
                // SAFETY: the set and view are live; the image is in GENERAL
                // (the barrier before the command put it there).
                unsafe { dev.update_descriptor_sets(&[w.image_info(&ii)], &[]) };
            }
            (vk::DescriptorType::SAMPLER, g::Res::Sampler(s)) => {
                let ii = [vk::DescriptorImageInfo {
                    sampler: self.samplers[s.0 as usize].raw,
                    image_view: vk::ImageView::null(),
                    image_layout: vk::ImageLayout::UNDEFINED,
                }];
                // SAFETY: the set and sampler are live.
                unsafe { dev.update_descriptor_sets(&[w.image_info(&ii)], &[]) };
            }
            (vk::DescriptorType::ACCELERATION_STRUCTURE_KHR, g::Res::Tlas(t)) => {
                let a = [self.tlas(t).accel.raw];
                let mut asw = vk::WriteDescriptorSetAccelerationStructureKHR::default().acceleration_structures(&a);
                let mut w = w.push_next(&mut asw);
                w.descriptor_count = 1;
                // SAFETY: the set and acceleration structure are live.
                unsafe { dev.update_descriptor_sets(&[w], &[]) };
            }
            _ => mismatch(),
        }
    }

    fn buffer(&self, b: g::Buffer) -> &BufRes {
        self.buffers.get(b.0 as usize).and_then(|b| b.as_ref()).expect("rt_vk: use of a destroyed buffer")
    }

    fn image(&self, i: g::Image) -> &ImgRes {
        self.images.get(i.0 as usize).and_then(|i| i.as_ref()).expect("rt_vk: use of a destroyed image")
    }

    fn tlas(&self, t: g::Tlas) -> &TlasRes {
        self.tlases.get(t.0 as usize).and_then(|t| t.as_ref()).expect("rt_vk: use of a destroyed TLAS")
    }

    fn rt(&self) -> &Rt {
        self.rt.as_ref().expect("rt_vk: this device has no ray tracing")
    }

    fn images_of(binds: &[g::Bind], out: &mut Vec<g::Image>) {
        for b in binds {
            match b.res {
                g::Res::Texture(i) | g::Res::StorageImage(i) => out.push(i),
                _ => {}
            }
        }
    }

    fn make_pipeline_layouts(&self, groups: &[Vec<Slot>], stages: vk::ShaderStageFlags) -> Vec<SetLayout> {
        set_layouts(&self.ctx, groups, stages).expect("rt_vk: vkCreateDescriptorSetLayout")
    }

    fn add_pipeline(&mut self, label: &str, pipe: VkPipeline, sets: Vec<SetLayout>, groups: Vec<Vec<Slot>>, vertex_stride: u32) -> g::Pipeline {
        let info = Arc::new(PipeInfo {
            label: label.to_string(),
            raw: pipe.raw,
            layout: pipe.layout,
            bind_point: pipe.bind_point,
            groups: sets
                .iter()
                .zip(groups)
                .map(|(s, slots)| GroupInfo { layout: s.raw, slots })
                .collect(),
            vertex_stride,
        });
        self.pipelines.push(PipeRes { info, _pipe: pipe, _sets: sets });
        g::Pipeline(self.pipelines.len() as u32 - 1)
    }

    fn write_timestamp(&mut self) -> Option<u32> {
        let cb = self.cb();
        let rec = self.rec.as_mut().unwrap();
        if rec.next_query >= QUERIES {
            return None;
        }
        let pool = match rec.queries {
            Some(p) => p,
            None => {
                let p = match self.queries_free.pop() {
                    Some(p) => p,
                    None => {
                        let ci = vk::QueryPoolCreateInfo::default().query_type(vk::QueryType::TIMESTAMP).query_count(QUERIES);
                        // SAFETY: valid device and create info.
                        unsafe { self.ctx.device.create_query_pool(&ci, None) }.expect("rt_vk: vkCreateQueryPool")
                    }
                };
                // SAFETY: `cb` is recording outside a render pass; the GPU is
                // done with the pool's previous batch.
                unsafe { self.ctx.device.cmd_reset_query_pool(cb, p, 0, QUERIES) };
                rec.queries = Some(p);
                p
            }
        };
        let q = rec.next_query;
        rec.next_query += 1;
        // SAFETY: `cb` is recording; the query was reset in this batch.
        unsafe { self.ctx.device.cmd_write_timestamp2(cb, vk::PipelineStageFlags2::ALL_COMMANDS, pool, q) };
        Some(q)
    }
}

fn rec_serial(rec: &Option<Rec>) -> u64 {
    rec.as_ref().unwrap().serial
}

fn continue_alloc(ctx: &Context, pool: vk::DescriptorPool, layouts: &[vk::DescriptorSetLayout]) -> Result<vk::DescriptorSet, vk::Result> {
    let ai = vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(layouts);
    // SAFETY: pool and layout are live; pools are used from this thread only.
    unsafe { ctx.device.allocate_descriptor_sets(&ai) }.map(|s| s[0])
}

fn full_barrier() -> vk::MemoryBarrier2<'static> {
    vk::MemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .src_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
}

fn image_barrier(res: &ImgRes, from: vk::ImageLayout, to: vk::ImageLayout) -> vk::ImageMemoryBarrier2<'static> {
    vk::ImageMemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .src_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
        .old_layout(from)
        .new_layout(to)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(res.raw())
        .subresource_range(res.range())
}

impl RtVk {
    /// The meshes of a joined BLAS as they are now, and their triangles.
    fn joined_geometries(&self, res: &BlasRes, parts: &[g::BlasBuild]) -> (Vec<vk::AccelerationStructureGeometryKHR<'static>>, Vec<u32>) {
        assert_eq!(res.joined.len(), parts.len(), "rt_vk: a joined BLAS is built from the meshes it was made for");
        let geometries = res
            .joined
            .iter()
            .zip(parts)
            .map(|(d, b)| {
                vrt::Triangles {
                    vertex_address: vrt::buffer_address(&self.ctx, self.buffer(b.vertices).buf.raw) + b.first_vertex as u64 * b.vertex_stride as u64,
                    vertex_stride: b.vertex_stride as u64,
                    max_vertex: d.vertex_count.saturating_sub(1),
                    index_address: vrt::buffer_address(&self.ctx, self.buffer(b.indices).buf.raw) + b.first_index as u64 * 4,
                    triangles: d.index_count / 3,
                    opaque: d.opaque,
                }
                .geometry()
            })
            .collect();
        (geometries, res.joined.iter().map(|d| d.index_count / 3).collect())
    }
}

impl RtGpu for RtVk {
    fn ray_tracing(&self) -> bool {
        self.rt.is_some()
    }

    fn backend_name(&self) -> &'static str {
        "vulkan"
    }

    fn create_buffer(&mut self, label: &str, size: u64, usage: g::BufferUsage) -> g::Buffer {
        let mut u = vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST;
        if usage.uniform {
            u |= vk::BufferUsageFlags::UNIFORM_BUFFER;
        }
        if usage.storage {
            u |= vk::BufferUsageFlags::STORAGE_BUFFER;
        }
        if usage.vertex {
            u |= vk::BufferUsageFlags::VERTEX_BUFFER;
        }
        if usage.index {
            u |= vk::BufferUsageFlags::INDEX_BUFFER;
        }
        if usage.as_input && self.rt.is_some() {
            u |= vrt::BUILD_INPUT;
        }
        let len = vrt::align_up(size.max(4), 4);
        // Video memory full (path tracing at 4K beside other programs): free
        // what finished batches still hold and try again, then fall back to
        // system memory (slower, but the game keeps drawing).
        let buf = match VkBuffer::new(&self.ctx, len, u, MemoryLocation::GpuOnly, label) {
            Ok(b) => b,
            Err(_) => {
                self.reclaim();
                VkBuffer::new(&self.ctx, len, u, MemoryLocation::GpuOnly, label)
                    .or_else(|e| {
                        eprintln!("rt_vk: video memory full ({e}): buffer {label} ({} MB) goes to system memory", len >> 20);
                        VkBuffer::new(&self.ctx, len, u, MemoryLocation::CpuToGpu, label)
                    })
                    .unwrap_or_else(|e| panic!("rt_vk: buffer {label}: {e}"))
            }
        };
        self.buffers.push(Some(BufRes { buf, size }));
        g::Buffer(self.buffers.len() as u32 - 1)
    }

    fn buffer_size(&self, buffer: g::Buffer) -> u64 {
        self.buffer(buffer).size
    }

    fn write_buffer(&mut self, buffer: g::Buffer, offset: u64, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        let dst = self.buffer(buffer).buf.raw;
        assert!(offset + data.len() as u64 <= self.buffer(buffer).buf.size, "rt_vk: write_buffer past the end");
        if !self.copies.as_mut().is_some_and(|c| c.insert(dst)) {
            self.barrier(&[]);
            self.copies = copy_runs().then(|| sor_fast::HashSet::from([dst]));
        }
        let (src, at) = self.stage(data, 4);
        let cb = self.cb();
        let region = [vk::BufferCopy { src_offset: at, dst_offset: offset, size: data.len() as u64 }];
        // SAFETY: `cb` is recording outside a render pass; both buffers are
        // live and the region is inside both.
        rhi_vk::track::check(dst, "rt write_buffer dst");
        rhi_vk::track::check(src, "rt write_buffer staging");
        unsafe { self.ctx.device.cmd_copy_buffer(cb, src, dst, &region) };
    }

    fn copy_buffer(&mut self, src: g::Buffer, dst: g::Buffer, size: u64) -> bool {
        if size == 0 {
            return true;
        }
        let (s, d) = (&self.buffer(src).buf, &self.buffer(dst).buf);
        assert!(size <= s.size && size <= d.size, "rt_vk: copy_buffer past the end");
        let (s, d) = (s.raw, d.raw);
        // The next command, a write_buffer too, starts with a barrier.
        self.barrier(&[]);
        let cb = self.cb();
        let region = [vk::BufferCopy { src_offset: 0, dst_offset: 0, size }];
        rhi_vk::track::check(s, "rt copy_buffer src");
        rhi_vk::track::check(d, "rt copy_buffer dst");
        // SAFETY: `cb` is recording outside a render pass; both buffers are
        // live, not the same one, and hold the region.
        unsafe { self.ctx.device.cmd_copy_buffer(cb, s, d, &region) };
        true
    }

    fn create_image_mips(&mut self, desc: &g::ImageDesc, mips: u32) -> g::Image {
        let mut u = vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::TRANSFER_DST;
        if desc.usage.sampled {
            u |= vk::ImageUsageFlags::SAMPLED;
        }
        if desc.usage.storage {
            u |= vk::ImageUsageFlags::STORAGE;
        }
        if desc.usage.target {
            u |= if desc.format.is_depth() { vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT } else { vk::ImageUsageFlags::COLOR_ATTACHMENT };
        }
        let make = |ctx: &_| LayeredImage::new(ctx, desc.width.max(1), desc.height.max(1), desc.layers.max(1), mips, vk_format(desc.format), u, desc.label);
        let img = match make(&self.ctx) {
            Ok(i) => i,
            Err(_) => {
                // As for buffers: free what finished batches hold, retry.
                self.reclaim();
                make(&self.ctx).unwrap_or_else(|e| panic!("rt_vk: image {}: {e}", desc.label))
            }
        };
        self.images.push(Some(ImgRes {
            kind: ImgKind::Owned(img),
            format: desc.format,
            size: [desc.width.max(1), desc.height.max(1)],
            layers: desc.layers.max(1),
            mips: mips.max(1),
            layout: vk::ImageLayout::UNDEFINED,
        }));
        g::Image(self.images.len() as u32 - 1)
    }

    fn image_size(&self, image: g::Image) -> [u32; 2] {
        self.image(image).size
    }

    fn write_image_mip(&mut self, image: g::Image, layer: u32, mip: u32, data: &[u8]) {
        let (size, format, layers, mips) = {
            let r = self.image(image);
            (r.size.map(|s| (s >> mip).max(1)), r.format, r.layers, r.mips)
        };
        assert!(mip < mips, "rt_vk: write_image mip {mip} of {mips}");
        assert!(layer < layers, "rt_vk: write_image layer {layer} of {layers}");
        assert_eq!(data.len() as u64, size[0] as u64 * size[1] as u64 * format.bytes_per_texel() as u64, "rt_vk: write_image size");
        self.barrier(&[image]);
        let (src, at) = self.stage(data, 16);
        let cb = self.cb();
        let region = [vk::BufferImageCopy::default()
            .buffer_offset(at)
            .image_subresource(vk::ImageSubresourceLayers {
                aspect_mask: aspect_of(format),
                mip_level: mip,
                base_array_layer: layer,
                layer_count: 1,
            })
            .image_extent(vk::Extent3D { width: size[0], height: size[1], depth: 1 })];
        // SAFETY: `cb` is recording outside a render pass; the image is live
        // and in GENERAL (barrier above); the staging range holds the texels.
        unsafe { self.ctx.device.cmd_copy_buffer_to_image(cb, src, self.image(image).raw(), vk::ImageLayout::GENERAL, &region) };
    }

    fn create_sampler(&mut self, linear: bool, repeat: bool) -> g::Sampler {
        self.samplers.push(VkSampler::new(&self.ctx, linear, repeat).expect("rt_vk: vkCreateSampler"));
        g::Sampler(self.samplers.len() as u32 - 1)
    }

    fn compute_pipeline(&mut self, label: &str, wgsl: &str, entry: &str) -> g::Pipeline {
        self.try_compute_pipeline(label, wgsl, entry).unwrap_or_else(|e| panic!("rt_vk: {label}: {e}"))
    }

    fn try_compute_pipeline(&mut self, label: &str, wgsl: &str, entry: &str) -> Result<g::Pipeline, String> {
        let entries = [(naga::ShaderStage::Compute, entry)];
        // A warm-up thread may have made it, or be making it (waited for).
        let k = compiled_key(wgsl, &entries);
        let made = if self.built.known(k) { self.built.get(k, || Ok(std::sync::Mutex::new(None)))?.lock().unwrap_or_else(|e| e.into_inner()).take() } else { None };
        let (pipe, sets) = match made {
            Some(b) => b,
            None => build_compute(&self.ctx, wgsl, entry)?,
        };
        let groups = compiled(wgsl, &entries)?.groups.clone();
        Ok(self.add_pipeline(label, pipe, sets, groups, 0))
    }

    fn raster_pipeline_writes(&mut self, d: &g::RasterDesc, writes: &[g::TargetWrite]) -> g::Pipeline {
        let label = d.label;
        assert_eq!(d.targets.len(), writes.len(), "rt_vk: {label}: one write per target");
        let c = compiled(d.wgsl, &[(naga::ShaderStage::Vertex, d.vs), (naga::ShaderStage::Fragment, d.fs)])
            .unwrap_or_else(|e| panic!("rt_vk: {label}: {e}"));
        let vs = Shader::from_spirv(&self.ctx, &c.words[0], Stage::Vertex, d.vs).unwrap_or_else(|e| panic!("rt_vk: {label}: {e}"));
        let fs = Shader::from_spirv(&self.ctx, &c.words[1], Stage::Fragment, d.fs).unwrap_or_else(|e| panic!("rt_vk: {label}: {e}"));
        let sets = self.make_pipeline_layouts(&c.groups, vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT);
        let refs: Vec<&SetLayout> = sets.iter().collect();
        let buffers: Vec<VertexBuffer> = if d.vertex_stride > 0 {
            vec![VertexBuffer {
                stride: d.vertex_stride,
                per_instance: false,
                attributes: d.attributes.iter().map(|a| (a.location, vk_vertex_format(a.format), a.offset)).collect(),
            }]
        } else {
            Vec::new()
        };
        let color: Vec<VkColorTarget> = d
            .targets
            .iter()
            .zip(writes)
            .map(|(t, w)| VkColorTarget {
                format: vk_format(t.format),
                blend: (*w == g::TargetWrite::Blend).then_some(rhi_vk::pipeline::Blend::ALPHA),
                write: match w {
                    g::TargetWrite::All | g::TargetWrite::Blend => vk::ColorComponentFlags::RGBA,
                    g::TargetWrite::Rgb => vk::ColorComponentFlags::R | vk::ColorComponentFlags::G | vk::ColorComponentFlags::B,
                    g::TargetWrite::Keep => vk::ColorComponentFlags::empty(),
                },
            })
            .collect();
        let desc = GraphicsDesc {
            vertex: &vs,
            fragment: Some(&fs),
            buffers: &buffers,
            topology: vk::PrimitiveTopology::TRIANGLE_LIST,
            cull: vk::CullModeFlags::NONE,
            front_ccw: true,
            color: &color,
            depth: d.depth.map(|z| Depth {
                format: vk_format(z.format),
                test: true,
                write: z.write,
                compare: vk_compare(z.compare),
            }),
            sets: &refs,
            push: 0,
        };
        let pipe = VkPipeline::graphics(&self.ctx, &desc).unwrap_or_else(|e| panic!("rt_vk: {label}: {e}"));
        self.add_pipeline(label, pipe, sets, c.groups.clone(), d.vertex_stride)
    }

    fn pipelines_ready(&mut self, jobs: &[(String, Vec<crate::pipe_memo::WarmEntry>)]) -> bool {
        let objects = sor_native::rt::pt::async_on();
        crate::pipe_memo::warm_failed()
            || jobs.iter().all(|(src, es)| {
                es.iter().all(|e| {
                    let k = compiled_key(src, &warm_entries(*e));
                    match e {
                        crate::pipe_memo::WarmEntry::Compute(_) if objects => self.built.ready(k),
                        _ => COMPILED.ready(k),
                    }
                })
            })
    }

    /// Compute pipelines are made whole on the warm-up threads, driver
    /// compile included: on the render thread, that froze the first traced
    /// frame after an update for 5 s (real game, Dec 22). `SOR_PT_ASYNC=0`:
    /// only their SPIR-V, as before.
    fn warm_pipelines(&mut self, jobs: Vec<(String, Vec<crate::pipe_memo::WarmEntry>)>) {
        use crate::pipe_memo::WarmEntry;
        let objects = sor_native::rt::pt::async_on();
        let mut todo = Vec::new();
        for (src, es) in jobs {
            let src: Arc<str> = src.into();
            for e in es {
                let k = compiled_key(&src, &warm_entries(e));
                let whole = objects && matches!(e, WarmEntry::Compute(_));
                // Asked again every frame while a caller waits.
                if self.warm_asked.insert(k) && !(if whole { self.built.known(k) } else { COMPILED.known(k) }) {
                    todo.push((src.clone(), e));
                }
            }
        }
        // The driver compiles on the calling thread: a few at once.
        let threads = if objects { todo.len().min(3) } else { 1 };
        for n in 0..threads {
            let part = todo.iter().skip(n).step_by(threads).cloned().collect();
            let (ctx, built) = (self.ctx.clone(), self.built.clone());
            crate::pipe_memo::spawn_warm("rt_vk", part, move |src, e| match e {
                WarmEntry::Compute(c) if objects => {
                    let k = compiled_key(src, &warm_entries(e));
                    let _ = built.get(k, || build_compute(&ctx, src, c).map(|b| std::sync::Mutex::new(Some(b))));
                }
                _ => {
                    let _ = compiled(src, &warm_entries(e));
                }
            });
        }
    }

    fn create_blas(&mut self, desc: &g::BlasDesc) -> g::Blas {
        let rt = self.rt();
        let flags = if desc.refit {
            vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE | vk::BuildAccelerationStructureFlagsKHR::ALLOW_UPDATE
        } else if desc.fast_build {
            vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_BUILD
        } else {
            vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE
        };
        let mut geom = vrt::Triangles {
            vertex_address: 0,
            vertex_stride: 12,
            max_vertex: desc.vertex_count.saturating_sub(1),
            index_address: 0,
            triangles: desc.index_count / 3,
            opaque: desc.opaque,
        }
        .geometry();
        let attach = desc.micromap.and_then(|m| self.micromaps.get(m.0 as usize).and_then(|m| m.as_ref())).map(|m| m.attach());
        if let Some(a) = attach.as_ref() {
            // Triangle geometry; `attach` lives through the size query.
            geom.geometry.triangles.p_next = (a as *const vk::AccelerationStructureTrianglesOpacityMicromapEXT).cast::<c_void>();
        }
        let sizes = rt.sizes(vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL, flags, &geom, desc.index_count / 3);
        let accel = rt
            .create(vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL, sizes.acceleration_structure_size, "rt blas")
            .expect("rt_vk: BLAS");
        self.blases.push(Some(BlasRes { accel, desc: *desc, flags, scratch: sizes.build_scratch_size.max(sizes.update_scratch_size), joined: Vec::new() }));
        g::Blas(self.blases.len() as u32 - 1)
    }

    fn create_joined_blas(&mut self, parts: &[g::BlasDesc]) -> g::Blas {
        let rt = self.rt();
        let mut flags = vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE;
        if parts[0].refit {
            flags |= vk::BuildAccelerationStructureFlagsKHR::ALLOW_UPDATE;
        }
        let geometries: Vec<_> = parts
            .iter()
            .map(|d| {
                vrt::Triangles { vertex_address: 0, vertex_stride: 12, max_vertex: d.vertex_count.saturating_sub(1), index_address: 0, triangles: d.index_count / 3, opaque: d.opaque }
                    .geometry()
            })
            .collect();
        let triangles: Vec<u32> = parts.iter().map(|d| d.index_count / 3).collect();
        let sizes = rt.sizes_of(vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL, flags, &geometries, &triangles);
        let accel = rt
            .create(vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL, sizes.acceleration_structure_size, "rt joined blas")
            .expect("rt_vk: BLAS");
        self.blases.push(Some(BlasRes { accel, desc: parts[0], flags, scratch: sizes.build_scratch_size.max(sizes.update_scratch_size), joined: parts.to_vec() }));
        g::Blas(self.blases.len() as u32 - 1)
    }

    fn build_joined_blas(&mut self, blas: g::Blas, parts: &[g::BlasBuild]) {
        let res = self.blases.get(blas.0 as usize).and_then(|r| r.as_ref()).expect("rt_vk: build of a destroyed BLAS");
        let (geometries, triangles) = self.joined_geometries(res, parts);
        let (dst, flags, need) = (res.accel.raw, res.flags, res.scratch.max(256));
        if !self.scratch.as_ref().is_some_and(|s| s.size >= need) {
            if let Some(old) = self.scratch.take() {
                self.discard(Garbage::Scratch(old));
            }
            self.scratch = Some(self.rt().scratch(need + need / 2, "rt scratch").expect("rt_vk: scratch"));
        }
        let scratch = self.scratch.as_ref().unwrap().address;
        self.barrier(&[]);
        let cb = self.cb();
        // The builds after it wait for it (`build_acceleration_structures`
        // starts with a barrier).
        self.rt().cmd_build_geometries(cb, flags, dst, &geometries, &triangles, scratch);
    }

    fn create_tlas(&mut self, max_instances: u32) -> g::Tlas {
        let rt = self.rt();
        let flags = vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE;
        let geom = vrt::instances_geometry(0);
        let sizes = rt.sizes(vk::AccelerationStructureTypeKHR::TOP_LEVEL, flags, &geom, max_instances);
        let accel = rt
            .create(vk::AccelerationStructureTypeKHR::TOP_LEVEL, sizes.acceleration_structure_size, "rt tlas")
            .expect("rt_vk: TLAS");
        let instances = VkBuffer::new(
            &self.ctx,
            vrt::INSTANCE_SIZE * max_instances.max(1) as u64,
            vrt::BUILD_INPUT | vk::BufferUsageFlags::TRANSFER_DST,
            MemoryLocation::GpuOnly,
            "rt tlas instances",
        )
        .expect("rt_vk: TLAS instances");
        self.tlases.push(Some(TlasRes { accel, instances, max: max_instances, scratch: sizes.build_scratch_size }));
        g::Tlas(self.tlases.len() as u32 - 1)
    }

    fn destroy_buffer(&mut self, buffer: g::Buffer) {
        if let Some(b) = self.buffers.get_mut(buffer.0 as usize).and_then(|b| b.take()) {
            self.discard(Garbage::Buffer(b.buf));
        }
    }

    fn destroy_image(&mut self, image: g::Image) {
        if let Some(i) = self.images.get_mut(image.0 as usize).and_then(|i| i.take()) {
            match i.kind {
                ImgKind::Owned(img) => self.discard(Garbage::Image(img)),
                ImgKind::Imported { .. } => panic!("rt_vk: destroy_image of an imported image (use release_image)"),
            }
        }
    }

    fn destroy_blas(&mut self, blas: g::Blas) {
        if let Some(b) = self.blases.get_mut(blas.0 as usize).and_then(|b| b.take()) {
            self.discard(Garbage::Accel(b.accel));
        }
    }

    fn destroy_tlas(&mut self, tlas: g::Tlas) {
        if let Some(t) = self.tlases.get_mut(tlas.0 as usize).and_then(|t| t.take()) {
            self.discard(Garbage::Accel(t.accel));
            self.discard(Garbage::Buffer(t.instances));
        }
    }

    fn micromaps(&self) -> bool {
        self.ctx.opacity_micromap && self.rt.is_some()
    }

    fn create_micromap(&mut self, data: &g::MicromapData) -> Option<g::Micromap> {
        if !self.micromaps() {
            return None;
        }
        if self.omm_fn.is_none() {
            self.omm_fn = self.rt().micromap_fn();
        }
        let fp = self.omm_fn.clone()?;
        let cb = self.cb();
        let input = vrt::MicromapInput { level: data.level, data: data.data, triangles: data.triangles, index: data.index };
        let (mm, temps) = match self.rt().create_micromap(&fp, cb, &input) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("rt_vk: opacity micromap: {e}");
                return None;
            }
        };
        for t in temps {
            self.discard(Garbage::Buffer(t));
        }
        self.micromaps.push(Some(mm));
        Some(g::Micromap(self.micromaps.len() as u32 - 1))
    }

    fn destroy_micromap(&mut self, micromap: g::Micromap) {
        if let Some(m) = self.micromaps.get_mut(micromap.0 as usize).and_then(|m| m.take()) {
            self.discard(Garbage::Micromap(m));
        }
    }

    fn build_acceleration_structures(&mut self, blas: &[g::BlasBuild], tlas: g::Tlas, instances: &[g::TlasInstance]) {
        let align = self.rt().scratch_align;
        // Instances, by BLAS address.
        let (tlas_max, tlas_scratch, inst_buf, tlas_raw) = {
            let t = self.tlas(tlas);
            (t.max, t.scratch, t.instances.raw, t.accel.raw)
        };
        assert!(instances.len() as u32 <= tlas_max, "rt_vk: {} instances for a TLAS of {tlas_max}", instances.len());
        let vk_instances: Vec<vk::AccelerationStructureInstanceKHR> = instances
            .iter()
            .map(|i| {
                let b = self.blases.get(i.blas.0 as usize).and_then(|b| b.as_ref()).expect("rt_vk: instance of a destroyed BLAS");
                vrt::instance(
                    i.transform,
                    i.custom_index,
                    i.mask,
                    if i.cutout { vk::GeometryInstanceFlagsKHR::FORCE_NO_OPAQUE } else { vk::GeometryInstanceFlagsKHR::empty() },
                    b.accel.address,
                )
            })
            .collect();
        // BLAS builds with scratch ranges one after another.
        let mut scratch_total = 0u64;
        let mut pending = Vec::with_capacity(blas.len());
        // Micromap links of cut-out BLASes (boxed: the geometries point at
        // them until the builds are recorded).
        let mut attaches: Vec<Box<vk::AccelerationStructureTrianglesOpacityMicromapEXT<'static>>> = Vec::new();
        for parts in blas.chunk_by(|a, b| a.blas == b.blas) {
            let b = &parts[0];
            let res = self.blases.get(b.blas.0 as usize).and_then(|r| r.as_ref()).expect("rt_vk: build of a destroyed BLAS");
            if !res.joined.is_empty() {
                let (geometries, triangles) = self.joined_geometries(res, parts);
                pending.push((res.accel.raw, res.flags, geometries, triangles, scratch_total, b.update));
                scratch_total = vrt::align_up(scratch_total + res.scratch, align);
                continue;
            }
            let vaddr = vrt::buffer_address(&self.ctx, self.buffer(b.vertices).buf.raw) + b.first_vertex as u64 * b.vertex_stride as u64;
            let iaddr = vrt::buffer_address(&self.ctx, self.buffer(b.indices).buf.raw) + b.first_index as u64 * 4;
            let mut geometry = vrt::Triangles {
                vertex_address: vaddr,
                vertex_stride: b.vertex_stride as u64,
                max_vertex: res.desc.vertex_count.saturating_sub(1),
                index_address: iaddr,
                triangles: res.desc.index_count / 3,
                opaque: res.desc.opaque,
            }
            .geometry();
            if let Some(m) = res.desc.micromap.and_then(|m| self.micromaps.get(m.0 as usize).and_then(|m| m.as_ref())) {
                let a = Box::new(m.attach());
                // Triangle geometry; the box lives until the builds below
                // are recorded.
                geometry.geometry.triangles.p_next = (&*a as *const vk::AccelerationStructureTrianglesOpacityMicromapEXT).cast::<c_void>();
                attaches.push(a);
            }
            pending.push((res.accel.raw, res.flags, vec![geometry], vec![res.desc.index_count / 3], scratch_total, b.update));
            scratch_total = vrt::align_up(scratch_total + res.scratch, align);
        }
        let need = scratch_total.max(tlas_scratch).max(256);
        if !self.scratch.as_ref().is_some_and(|s| s.size >= need) {
            if let Some(old) = self.scratch.take() {
                self.discard(Garbage::Scratch(old));
            }
            self.scratch = Some(self.rt().scratch(need + need / 2, "rt scratch").expect("rt_vk: scratch"));
        }
        let scratch = self.scratch.as_ref().unwrap().address;

        self.barrier(&[]);
        if !vk_instances.is_empty() {
            let (src, at) = self.stage(vrt::instance_bytes(&vk_instances), 16);
            let cb = self.cb();
            let region = [vk::BufferCopy { src_offset: at, dst_offset: 0, size: vrt::INSTANCE_SIZE * vk_instances.len() as u64 }];
            // SAFETY: `cb` is recording outside a render pass; both buffers
            // are live and the region fits (checked against `max` above).
            rhi_vk::track::check(inst_buf, "rt instances dst");
            unsafe { self.ctx.device.cmd_copy_buffer(cb, src, inst_buf, &region) };
        }
        let cb = self.cb();
        let builds: Vec<vrt::Build> = pending
            .into_iter()
            .map(|(dst, flags, geometries, primitives, off, update)| vrt::Build {
                ty: vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL,
                flags,
                dst,
                update,
                geometries,
                primitives,
                scratch: scratch + off,
            })
            .collect();
        self.rt().cmd_build(cb, &builds);
        drop(attaches);
        self.barrier(&[]);
        let inst_addr = vrt::buffer_address(&self.ctx, inst_buf);
        let tlas_build = [vrt::Build {
            ty: vk::AccelerationStructureTypeKHR::TOP_LEVEL,
            flags: vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE,
            dst: tlas_raw,
            update: false,
            geometries: vec![vrt::instances_geometry(inst_addr)],
            primitives: vec![vk_instances.len() as u32],
            scratch,
        }];
        self.rt().cmd_build(cb, &tlas_build);
    }

    fn dispatch(&mut self, pipeline: g::Pipeline, binds: &[g::Bind], groups: [u32; 3]) {
        self.dispatch_together(&[(pipeline, binds, groups)]);
    }

    fn dispatch_together(&mut self, all: &[(g::Pipeline, &[g::Bind], [u32; 3])]) {
        let mut images = Vec::new();
        for (_, binds, _) in all {
            Self::images_of(binds, &mut images);
        }
        self.barrier(&images);
        for &(pipeline, binds, groups) in all {
            let pipe = self.pipelines[pipeline.0 as usize].info.clone();
            assert_eq!(pipe.bind_point, vk::PipelineBindPoint::COMPUTE, "rt_vk: dispatch of raster pipeline {}", pipe.label);
            let cb = self.cb();
            // SAFETY: `cb` is recording outside a render pass; the pipeline is live.
            unsafe { self.ctx.device.cmd_bind_pipeline(cb, vk::PipelineBindPoint::COMPUTE, pipe.raw) };
            let mut bound = vec![None; pipe.groups.len()];
            self.bind_groups(&pipe, binds, &mut bound);
            // SAFETY: pipeline and every set it uses are bound.
            unsafe { self.ctx.device.cmd_dispatch(cb, groups[0], groups[1], groups[2]) };
        }
    }

    fn render_steps(&mut self, colors: &[g::Attachment], depth: Option<g::DepthAttachment>, steps: &[(g::Pipeline, &[g::Draw])]) {
        let mut images: Vec<g::Image> = colors.iter().map(|c| c.image).chain(depth.map(|d| d.image)).collect();
        for d in steps.iter().flat_map(|s| s.1) {
            Self::images_of(d.binds, &mut images);
        }
        self.barrier(&images);
        let cb = self.cb();
        let size = match colors.first() {
            Some(c) => self.image(c.image).size,
            None => self.image(depth.expect("rt_vk: render with no attachments").image).size,
        };
        let color_infos: Vec<vk::RenderingAttachmentInfo> = colors
            .iter()
            .map(|c| {
                vk::RenderingAttachmentInfo::default()
                    .image_view(self.image(c.image).view(false))
                    .image_layout(vk::ImageLayout::GENERAL)
                    .load_op(if c.clear.is_some() { vk::AttachmentLoadOp::CLEAR } else { vk::AttachmentLoadOp::LOAD })
                    .store_op(vk::AttachmentStoreOp::STORE)
                    .clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: c.clear.unwrap_or_default() } })
            })
            .collect();
        let depth_info = depth.map(|d| {
            vk::RenderingAttachmentInfo::default()
                .image_view(self.image(d.image).view(false))
                .image_layout(vk::ImageLayout::GENERAL)
                .load_op(if d.clear.is_some() { vk::AttachmentLoadOp::CLEAR } else { vk::AttachmentLoadOp::LOAD })
                .store_op(vk::AttachmentStoreOp::STORE)
                .clear_value(vk::ClearValue {
                    depth_stencil: vk::ClearDepthStencilValue { depth: d.clear.unwrap_or(0.0), stencil: 0 },
                })
        });
        let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width: size[0], height: size[1] } };
        let mut ri = vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&color_infos);
        if let Some(d) = depth_info.as_ref() {
            ri = ri.depth_attachment(d);
        }
        // SAFETY: `cb` is recording outside a render pass; the views are live
        // and in GENERAL (barrier above); the pipeline's formats match the
        // attachments (the caller's contract).
        unsafe {
            self.ctx.device.cmd_begin_rendering(cb, &ri);
            self.ctx.device.cmd_set_viewport(
                cb,
                0,
                &[vk::Viewport {
                    x: 0.0,
                    y: size[1] as f32,
                    width: size[0] as f32,
                    height: -(size[1] as f32),
                    min_depth: 0.0,
                    max_depth: 1.0,
                }],
            );
            self.ctx.device.cmd_set_scissor(cb, 0, &[area]);
            self.ctx.device.cmd_set_blend_constants(cb, &[0.0; 4]);
        }
        for &(pipeline, draws) in steps {
            let pipe = self.pipelines[pipeline.0 as usize].info.clone();
            assert_eq!(pipe.bind_point, vk::PipelineBindPoint::GRAPHICS, "rt_vk: render with compute pipeline {}", pipe.label);
            // SAFETY: `cb` is recording inside the render pass.
            unsafe { self.ctx.device.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, pipe.raw) };
            let mut bound = vec![None; pipe.groups.len()];
            for d in draws {
                self.bind_groups(&pipe, d.binds, &mut bound);
                if pipe.vertex_stride > 0 {
                    let (b, off) = d.vertices.unwrap_or_else(|| panic!("rt_vk: {}: draw without vertices", pipe.label));
                    // SAFETY: `cb` is recording inside the render pass; the buffer is live.
                    unsafe { self.ctx.device.cmd_bind_vertex_buffers(cb, 0, &[self.buffer(b).buf.raw], &[off]) };
                }
                match d.indices {
                    Some((b, off)) => {
                        // SAFETY: as above; every set and the vertex buffer are bound.
                        unsafe {
                            self.ctx.device.cmd_bind_index_buffer(cb, self.buffer(b).buf.raw, off, vk::IndexType::UINT32);
                            self.ctx.device.cmd_draw_indexed(cb, d.count, 1, 0, 0, 0);
                        }
                    }
                    // SAFETY: as above.
                    None => unsafe { self.ctx.device.cmd_draw(cb, d.count, 1, 0, 0) },
                }
            }
        }
        // SAFETY: matches the begin above.
        unsafe { self.ctx.device.cmd_end_rendering(cb) };
    }

    fn copy_image(&mut self, src: g::Image, dst: g::Image) {
        self.barrier(&[src, dst]);
        let cb = self.cb();
        let (s, d) = (self.image(src), self.image(dst));
        let layers = s.layers.min(d.layers);
        let sub = |f| vk::ImageSubresourceLayers { aspect_mask: aspect_of(f), mip_level: 0, base_array_layer: 0, layer_count: layers };
        let region = [vk::ImageCopy::default()
            .src_subresource(sub(s.format))
            .dst_subresource(sub(d.format))
            .extent(vk::Extent3D { width: s.size[0].min(d.size[0]), height: s.size[1].min(d.size[1]), depth: 1 })];
        // SAFETY: `cb` is recording outside a render pass; both images are
        // live and in GENERAL.
        unsafe { self.ctx.device.cmd_copy_image(cb, s.raw(), vk::ImageLayout::GENERAL, d.raw(), vk::ImageLayout::GENERAL, &region) };
    }

    fn copy_layers(&mut self, src: g::Image, dst: g::Image) {
        self.barrier(&[src, dst]);
        let cb = self.cb();
        let (s, d) = (self.image(src), self.image(dst));
        assert!(s.size == d.size && s.format == d.format && s.mips == d.mips && s.layers <= d.layers, "rt_vk: copy_layers between unlike images");
        let regions: Vec<vk::ImageCopy> = (0..s.mips)
            .map(|m| {
                let sub = vk::ImageSubresourceLayers { aspect_mask: aspect_of(s.format), mip_level: m, base_array_layer: 0, layer_count: s.layers };
                let [width, height] = s.size.map(|v| (v >> m).max(1));
                vk::ImageCopy::default().src_subresource(sub).dst_subresource(sub).extent(vk::Extent3D { width, height, depth: 1 })
            })
            .collect();
        // SAFETY: `cb` is recording outside a render pass; both images are
        // live, in GENERAL, and hold these levels and layers.
        unsafe { self.ctx.device.cmd_copy_image(cb, s.raw(), vk::ImageLayout::GENERAL, d.raw(), vk::ImageLayout::GENERAL, &regions) };
    }

    fn timer(&mut self, name: &'static str) {
        if !self.timers {
            return;
        }
        self.end_timer();
        if let Some(q) = self.write_timestamp() {
            let rec = self.rec.as_mut().unwrap();
            rec.phases.push((name, q));
            rec.phase_open = true;
        }
    }

    fn end_timer(&mut self) {
        if !self.rec.as_ref().is_some_and(|r| r.phase_open) {
            return;
        }
        let q = self.write_timestamp();
        let rec = self.rec.as_mut().unwrap();
        rec.phase_open = false;
        if q.is_none() {
            // Out of queries: drop the phase rather than read garbage.
            rec.phases.pop();
        }
    }

    fn take_times(&mut self) -> Option<Vec<(&'static str, f32)>> {
        if !self.timers {
            return None;
        }
        self.collect();
        let out = self
            .time_order
            .iter()
            .filter_map(|n| self.times.get(n).filter(|t| t.1 > 0).map(|t| (*n, (t.0 / t.1 as f64) as f32)))
            .collect();
        self.times.clear();
        self.time_order.clear();
        Some(out)
    }

    fn read_image(&mut self, image: g::Image) -> Option<Vec<u8>> {
        if self.rec.as_ref().is_some_and(|r| r.host) {
            return None;
        }
        let (size, format) = {
            let r = self.image(image);
            (r.size, r.format)
        };
        let bytes = size[0] as u64 * size[1] as u64 * format.bytes_per_texel() as u64;
        let readback = VkBuffer::new(&self.ctx, bytes, vk::BufferUsageFlags::TRANSFER_DST, MemoryLocation::GpuToCpu, "rt readback").ok()?;
        self.barrier(&[image]);
        let cb = self.cb();
        let region = [vk::BufferImageCopy::default()
            .image_subresource(vk::ImageSubresourceLayers { aspect_mask: aspect_of(format), mip_level: 0, base_array_layer: 0, layer_count: 1 })
            .image_extent(vk::Extent3D { width: size[0], height: size[1], depth: 1 })];
        // SAFETY: `cb` is recording outside a render pass; the image is live
        // and in GENERAL; the buffer holds the whole layer.
        unsafe { self.ctx.device.cmd_copy_image_to_buffer(cb, self.image(image).raw(), vk::ImageLayout::GENERAL, readback.raw, &region) };
        let serial = self.flush()?;
        self.wait(serial);
        self.collect();
        readback.read().map(|d| d[..bytes as usize].to_vec())
    }
}

impl Drop for RtVk {
    fn drop(&mut self) {
        if self.rec.as_ref().is_some_and(|r| !r.host) {
            self.flush();
        }
        let _ = self.ctx.wait_idle();
        let mut leftover: Vec<vk::DescriptorPool> = self.rec.take().map(|r| r.pools).unwrap_or_default();
        let mut queries: Vec<vk::QueryPool> = Vec::new();
        for r in std::mem::take(&mut self.retired) {
            leftover.extend(r.pools);
            queries.extend(r.queries);
        }
        // SAFETY: the device is idle, so nothing below is in use; each handle
        // was made from this device and is destroyed once.
        unsafe {
            for p in leftover.into_iter().chain(self.pools_free.drain(..)) {
                self.ctx.device.destroy_descriptor_pool(p, None);
            }
            for q in queries.into_iter().chain(self.queries_free.drain(..)) {
                self.ctx.device.destroy_query_pool(q, None);
            }
            self.ctx.device.destroy_command_pool(self.cmd_pool, None);
            self.ctx.device.destroy_semaphore(self.timeline, None);
            if let Some(m) = self.messenger.take() {
                m.loader.destroy_debug_utils_messenger(m.raw, None);
            }
        }
    }
}

#[cfg(test)]
mod warm_tests {
    use super::*;
    use sor_native::rt::pt::sources;

    /// The path tracer's pipelines compile through the memo (as the warm-up
    /// thread makes them), and a second ask is the same result.
    #[test]
    fn path_tracer_shaders_compile_once() {
        let t0 = std::time::Instant::now();
        for (src, entries) in [
            (sources::gi(), vec![(naga::ShaderStage::Compute, "gi_initial")]),
            (sources::gi(), vec![(naga::ShaderStage::Compute, "gi_spatial")]),
            (sources::denoise(), vec![(naga::ShaderStage::Compute, "dn_remod")]),
            (sources::game(), vec![(naga::ShaderStage::Vertex, "vs_pt"), (naga::ShaderStage::Fragment, "fs_pt"), (naga::ShaderStage::Fragment, "fs_pt_depth")]),
        ] {
            let a = compiled(&src, &entries).unwrap();
            let b = compiled(&src, &entries).unwrap();
            assert!(Arc::ptr_eq(&a, &b));
            assert_eq!(a.words.len(), entries.len());
        }
        eprintln!("4 pt pipelines' SPIR-V in {:.0} ms", t0.elapsed().as_secs_f64() * 1000.0);
    }
}

#[cfg(test)]
mod spare_tests {
    use super::Spare;

    #[test]
    fn unused_chunks_go_and_used_ones_stay() {
        let mut s = Spare::default();
        // 40 after a load, of which play takes 3 every time.
        let mut free = 40usize;
        for _ in 0..Spare::EVERY * 4 {
            if s.one_too_many(free - 3) {
                free -= 1;
            }
        }
        assert_eq!(free, 4);
    }
}
