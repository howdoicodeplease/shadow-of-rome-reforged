//! The engine's own GPU API: devices, textures, buffers, pipelines, passes,
//! on our Vulkan (`rhi-vk`) and Direct3D 12 (`rhi-dx12`) backends. No wgpu.
//!
//! The shape follows the wgpu API the renderer was first written against
//! (same type and method names for the parts the game uses), so a module
//! moves over by changing `wgpu::` to `sor_gpu::`. Underneath it is plain:
//!
//! - Every image lives in one layout between commands (Vulkan `GENERAL`,
//!   D3D12 `DIRECT_QUEUE_COMMON`); each pass, copy or dispatch starts with
//!   one full memory barrier, and a render pass moves its attachments to
//!   the target layout and back (D3D12). No per-resource state tracking,
//!   so recording is cheap and ordering is exact.
//! - Command encoders record straight into native command buffers / lists.
//! - `Queue::write_buffer`/`write_texture` record into an upload command
//!   buffer that runs first in the next `Queue::submit`.
//! - Every object a command buffer uses is kept alive (by `Arc`) until the
//!   GPU timeline passes that submission.
//! - WGSL goes through naga with wgpu's options (`shader.rs`): SPIR-V for
//!   Vulkan, HLSL + DXC for Direct3D 12 (`dxb.rs`).
//!
//! `raw_vk()` / `raw_dx12()` accessors hand the native handles to
//! `sor-native-rhi` and the vendor SDKs, which record into the same
//! command buffers (`record_vk` / `record_dx12`).

#![forbid(unsafe_code)]
// On Linux only the Vulkan arm of each backend enum exists.
#![cfg_attr(not(windows), allow(irrefutable_let_patterns))]

#[cfg(windows)]
mod dxb;
mod pace;
mod shader;
mod types;
pub mod util;
pub use pace::settle_done;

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
    /// Native API: Vulkan (default, every OS) or Direct3D 12 (Windows).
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
    /// While the commands end in a barrier then `write_buffer` copies: the
    /// buffers those wrote. A copy into another buffer joins them without
    /// a barrier of its own (as on Direct3D 12).
    copies: Option<sor_fast::HashSet<vk::Buffer>>,
}

/// Upload memory: chunks that stay mapped and are written front to back.
#[derive(Default)]
struct Ring {
    chunks: Vec<Arc<vkg::Buffer>>,
    /// The chunk being written and where its free part starts.
    cur: Option<(usize, u64)>,
}

/// Device buffers whose last user let go, by size and usage.
#[derive(Default)]
struct BufferPool {
    free: sor_fast::HashMap<(u64, vk::BufferUsageFlags), Vec<vkg::Buffer>>,
    bytes: u64,
}

const RING_CHUNK: u64 = 16 << 20;
const POOL_MAX: u64 = 256 << 20;

/// `SOR_VK_RING=0`: every upload and buffer gets memory of its own and
/// every `write_buffer` a barrier, the way before. That took the
/// allocator's lock (shared by the window and render threads) for each.
fn vk_ring() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_VK_RING").as_deref() != Ok("0"))
}

/// `SOR_VK_OWN_WAIT=0`: whichever submission comes after the window's image
/// is acquired waits for it, the way before. That was often the render
/// thread's game frame, not the commands that draw the window.
fn vk_own_wait() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_VK_OWN_WAIT").as_deref() != Ok("0"))
}

/// What one encoder brings to a submission.
#[derive(Default)]
struct Recorded {
    cb: Option<vk::CommandBuffer>,
    keep: Vec<Keep>,
    waits: Vec<(vk::Semaphore, vk::PipelineStageFlags2)>,
    signals: Vec<(vk::Semaphore, u64)>,
}

struct InFlight {
    value: u64,
    cbs: Vec<vk::CommandBuffer>,
    _keep: Vec<Keep>,
}

type MapCallback = Box<dyn FnOnce(Result<(), BufferAsyncError>) + Send>;

/// The Vulkan device's shared state.
struct Shared {
    ctx: Arc<rhi_vk::Context>,
    queue: vkg::Queue,
    sets: Arc<vkg::SetAllocator>,
    pending: Mutex<Pending>,
    /// Held while a submission is put together and queued.
    submitting: Mutex<()>,
    ring: Mutex<Ring>,
    /// The ring's next chunk, made ahead.
    spare: util::Spare<vkg::Buffer>,
    pool: Mutex<BufferPool>,
    inflight: Mutex<VecDeque<InFlight>>,
    maps: Mutex<Vec<(u64, MapCallback)>>,
    /// Images and views whose last owner let go (`bury`): freed with the
    /// second submission after that, not at once. Raw-handle users (native
    /// passes, upscalers, ray tracing) record them into command buffers
    /// sor-gpu cannot see; destroying them at once was
    /// VUID-vkDestroyImage-image-01000 (settings changes in the settings
    /// test). `SOR_GPU_BURY=0`: destroy at once (old).
    grave: Mutex<[Vec<Keep>; 2]>,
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
        // Anything else recorded ends a run of `write_buffer` copies.
        p.copies = None;
        let cb = self.pending_cb(&mut p);
        let rec = vkg::Rec { ctx: &self.ctx, cb };
        f(&rec, &mut p.keep)
    }

    fn pending_cb(&self, p: &mut Pending) -> vk::CommandBuffer {
        *p.cb.get_or_insert_with(|| must(self.queue.begin(), "begin upload commands"))
    }

    /// Copies `data` into upload memory: the buffer and the offset (a
    /// multiple of 256). Hold the buffer until the GPU has read it.
    fn stage(&self, data: &[u8], name: &str) -> (Arc<vkg::Buffer>, u64) {
        let n = data.len() as u64;
        let make = |size| Arc::new(must(vkg::Buffer::new(&self.ctx, size, vk::BufferUsageFlags::TRANSFER_SRC, rhi_vk::resource::upload_memory(), name), "staging buffer"));
        if n > RING_CHUNK / 2 || !vk_ring() {
            let b = make(n);
            b.write(0, data);
            return (b, 0);
        }
        let (b, at) = {
            let mut ring = self.ring.lock().unwrap();
            let next = ring.cur.map(|(i, at)| (i, at.next_multiple_of(256))).filter(|&(_, at)| at + n <= RING_CHUNK);
            let (i, at) = next.unwrap_or_else(|| {
                let free = util::free_chunk(&ring.chunks, ring.cur.map(|c| c.0));
                std::sync::atomic::fence(Ordering::Acquire);
                let i = free.unwrap_or_else(|| {
                    let t0 = std::time::Instant::now();
                    let ahead = self.spare.take();
                    let was = ahead.is_some();
                    ring.chunks.push(ahead.map_or_else(|| make(RING_CHUNK), Arc::new));
                    util::note_chunk(was, t0);
                    ring.chunks.len() - 1
                });
                (i, 0)
            });
            ring.cur = Some((i, at + n));
            // Half full and nothing to go on with: the next one is made now.
            if at + n > RING_CHUNK / 2 && !ring.chunks.iter().enumerate().any(|(k, c)| k != i && Arc::strong_count(c) == 1) {
                let ctx = self.ctx.clone();
                self.spare.want(move || {
                    let b = vkg::Buffer::new(&ctx, RING_CHUNK, vk::BufferUsageFlags::TRANSFER_SRC, vkg::MemoryLocation::CpuToGpu, "staging ring (ahead)").ok()?;
                    util::pages(RING_CHUNK).for_each(|at| {
                        b.write(at, &[0]);
                    });
                    Some(b)
                });
            }
            (ring.chunks[i].clone(), at)
        };
        // Outside the lock: the range is this call's alone, and the chunk
        // is not reused while `b` is held.
        b.write(at, data);
        (b, at)
    }

    /// Keeps `k` alive until the second submission after now is done.
    fn bury(&self, k: Keep) {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *ON.get_or_init(|| std::env::var("SOR_GPU_BURY").as_deref() != Ok("0")) {
            self.grave.lock().unwrap_or_else(|e| e.into_inner())[1].push(k);
        }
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
        fire_maps(&self.maps, done);
    }

    fn submit_inner(&self, user: Vec<Recorded>) -> u64 {
        // One submission is put together at a time. Two threads submit (main
        // thread: window; render thread: frames), and either may carry the
        // other's uploads and layout set-ups. Without this, the other thread
        // could submit work that needs those uploads in between, ahead of
        // them on the queue, and draw from stale or uninitialised textures
        // (glitches across the screen). `pending` itself is only locked while
        // it is taken, so uploads do not wait for vkQueueSubmit2.
        let order = self.submitting.lock().unwrap();
        let (pending_cb, mut keep, mut waits) = {
            let mut p = self.pending.lock().unwrap();
            p.copies = None;
            (p.cb.take(), std::mem::take(&mut p.keep), std::mem::take(&mut p.waits))
        };
        // Buried two submissions ago: freed once this one is done.
        {
            let mut g = self.grave.lock().unwrap_or_else(|e| e.into_inner());
            let newer = std::mem::take(&mut g[1]);
            keep.append(&mut g[0]);
            g[0] = newer;
        }
        let mut cbs = Vec::with_capacity(user.len() + 1);
        let mut signals = Vec::new();
        if let Some(cb) = pending_cb {
            must(self.queue.end(cb), "end upload commands");
            cbs.push(cb);
        }
        for r in user {
            cbs.extend(r.cb);
            keep.extend(r.keep);
            waits.extend(r.waits);
            signals.extend(r.signals);
        }
        if cbs.is_empty() && waits.is_empty() && signals.is_empty() {
            return self.queue.last_submitted();
        }
        let value = must(self.queue.submit(&cbs, &waits, &signals), "submit");
        self.inflight.lock().unwrap().push_back(InFlight { value, cbs, _keep: keep });
        // Unlocked before `retire`: buffer-map callbacks may upload.
        drop(order);
        self.retire();
        value
    }
}

/// Fires the buffer-map callbacks whose submission is done.
fn fire_maps(maps: &Mutex<Vec<(u64, MapCallback)>>, done: u64) {
    let due: Vec<MapCallback> = {
        let mut m = maps.lock().unwrap();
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

/// The backend a device runs on, with its shared state.
#[derive(Clone)]
enum Be {
    Vk(Arc<Shared>),
    #[cfg(windows)]
    Dx(Arc<dxb::Shared>),
}

impl Be {
    fn last_submitted(&self) -> u64 {
        match self {
            Be::Vk(s) => s.queue.last_submitted(),
            #[cfg(windows)]
            Be::Dx(s) => s.queue.last_submitted(),
        }
    }

    fn wait(&self, value: u64, timeout_ns: u64) -> bool {
        match self {
            Be::Vk(s) => s.queue.wait(value, timeout_ns),
            #[cfg(windows)]
            Be::Dx(s) => s.queue.wait(value, timeout_ns),
        }
    }

    fn retire(&self) {
        match self {
            Be::Vk(s) => s.retire(),
            #[cfg(windows)]
            Be::Dx(s) => s.retire(),
        }
    }

    fn maps(&self) -> &Mutex<Vec<(u64, MapCallback)>> {
        match self {
            Be::Vk(s) => &s.maps,
            #[cfg(windows)]
            Be::Dx(s) => &s.maps,
        }
    }
}

/// Opens a device and its queue.
pub fn open(opts: &Options) -> Result<(Device, Queue), Error> {
    if opts.backend == Some(Backend::Dx12) {
        #[cfg(windows)]
        {
            let s = dxb::open(opts)?;
            return Ok((Device { be: Be::Dx(s.clone()) }, Queue { be: Be::Dx(s) }));
        }
        #[cfg(not(windows))]
        return Err(Error("Direct3D 12 needs Windows".into()));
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
    ctx.keep_pipelines();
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
        pending: Mutex::new(Pending { cb: None, keep: Vec::new(), waits: Vec::new(), copies: None }),
        submitting: Mutex::new(()),
        ring: Mutex::default(),
        spare: Default::default(),
        pool: Mutex::default(),
        inflight: Mutex::new(VecDeque::new()),
        maps: Mutex::new(Vec::new()),
        grave: Mutex::new([Vec::new(), Vec::new()]),
        features,
        limits,
        info,
        robust_image,
        timestamp_period,
        empty_set,
    });
    Ok((Device { be: Be::Vk(shared.clone()) }, Queue { be: Be::Vk(shared) }))
}

/// The device: makes GPU objects.
#[derive(Clone)]
pub struct Device {
    be: Be,
}

/// The queue: uploads and submissions.
#[derive(Clone)]
pub struct Queue {
    be: Be,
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
    /// Vulkan: video memory held by the allocator, by name (see
    /// `rhi_vk::Context::memory_report`); None on Direct3D 12.
    pub fn memory_report(&self, top: usize) -> Option<String> {
        match &self.be {
            Be::Vk(s) => Some(s.ctx.memory_report(top)),
            #[cfg(windows)]
            Be::Dx(_) => None,
        }
    }

    pub fn features(&self) -> Features {
        match &self.be {
            Be::Vk(s) => s.features,
            #[cfg(windows)]
            Be::Dx(s) => s.features,
        }
    }

    pub fn limits(&self) -> Limits {
        match &self.be {
            Be::Vk(s) => s.limits.clone(),
            #[cfg(windows)]
            Be::Dx(s) => s.limits.clone(),
        }
    }

    pub fn adapter_info(&self) -> AdapterInfo {
        match &self.be {
            Be::Vk(s) => s.info.clone(),
            #[cfg(windows)]
            Be::Dx(s) => s.info.clone(),
        }
    }

    pub fn backend(&self) -> Backend {
        match &self.be {
            Be::Vk(_) => Backend::Vulkan,
            #[cfg(windows)]
            Be::Dx(_) => Backend::Dx12,
        }
    }

    fn vk(&self) -> &Arc<Shared> {
        match &self.be {
            Be::Vk(s) => s,
            #[cfg(windows)]
            Be::Dx(_) => panic!("sor-gpu: a Vulkan-only call on a Direct3D 12 device"),
        }
    }

    /// The Vulkan context under this device (for `sor-native-rhi`, DLSS).
    /// A texture over an image someone else owns and keeps alive (an
    /// OpenXR swapchain image): never destroyed here. The caller moves it
    /// to and from `GENERAL` (see `CommandEncoder::vk_layout`).
    pub fn wrap_vk_image(&self, raw: vk::Image, format: vk::Format, width: u32, height: u32, usage: TextureUsages) -> Texture {
        Texture {
            inner: Arc::new(TextureInner {
                size: Extent3d { width, height, depth_or_array_layers: 1 },
                format: from_vk_format(format),
                usage,
                mips: 1,
                dimension: TextureDimension::D2,
                imp: TexImp::Vk { image: None, swap: Some(raw), acquired: Mutex::new(None), shared: self.vk().clone() },
            }),
        }
    }

    /// The Vulkan context, when the device runs on Vulkan.
    pub fn raw_vk(&self) -> Option<&Arc<rhi_vk::Context>> {
        match &self.be {
            Be::Vk(s) => Some(&s.ctx),
            #[cfg(windows)]
            Be::Dx(_) => None,
        }
    }

    /// The Direct3D 12 context, when the device runs on Direct3D 12.
    #[cfg(windows)]
    pub fn raw_dx12(&self) -> Option<&Arc<rhi_dx12::Context>> {
        match &self.be {
            Be::Vk(_) => None,
            Be::Dx(s) => Some(&s.ctx),
        }
    }

    pub fn poll(&self, ty: PollType<SubmissionIndex>) -> Result<PollStatus, PollError> {
        match ty {
            PollType::Poll => {
                self.be.retire();
                Ok(PollStatus::Poll)
            }
            PollType::Wait { submission_index, timeout } => {
                let target = submission_index.map_or(self.be.last_submitted(), |s| s.0);
                let ns = timeout.map_or(u64::MAX, |t| t.as_nanos().min(u64::MAX as u128) as u64);
                let ok = self.be.wait(target, ns);
                self.be.retire();
                if ok {
                    Ok(PollStatus::WaitSucceeded)
                } else {
                    Err(PollError)
                }
            }
        }
    }

    pub fn create_texture(&self, desc: &TextureDescriptor) -> Texture {
        let imp = match &self.be {
            Be::Vk(s) => vk_create_texture(s, desc),
            #[cfg(windows)]
            Be::Dx(s) => TexImp::Dx { tex: dxb::create_texture(s, desc), shared: s.clone() },
        };
        Texture {
            inner: Arc::new(TextureInner {
                size: desc.size,
                format: desc.format,
                usage: desc.usage,
                mips: desc.mip_level_count.max(1),
                dimension: desc.dimension,
                imp,
            }),
        }
    }

    pub fn create_buffer(&self, desc: &BufferDescriptor) -> Buffer {
        let imp = match &self.be {
            Be::Vk(s) => vk_create_buffer(s, desc),
            #[cfg(windows)]
            Be::Dx(s) => BufImp::Dx { buf: Some(dxb::create_buffer(s, desc)), shared: s.clone() },
        };
        Buffer { inner: Arc::new(BufferInner { size: desc.size, usage: desc.usage, written: Mutex::new(None), imp }) }
    }

    pub fn create_sampler(&self, desc: &SamplerDescriptor) -> Sampler {
        match &self.be {
            Be::Vk(s) => Sampler { inner: Arc::new(SamplerImp::Vk(vk_create_sampler(s, desc))) },
            #[cfg(windows)]
            Be::Dx(s) => Sampler { inner: Arc::new(SamplerImp::Dx(dxb::create_sampler(s, desc))) },
        }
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
        BindGroupLayout { inner: Arc::new(make_set_layout(&self.be, desc.entries)) }
    }

    pub fn create_pipeline_layout(&self, desc: &PipelineLayoutDescriptor) -> PipelineLayout {
        let groups: Vec<Option<BindGroupLayout>> = desc.bind_group_layouts.iter().map(|g| g.cloned()).collect();
        PipelineLayout { inner: Arc::new(make_pipeline_layout(&self.be, groups, desc.immediate_size)) }
    }

    fn layout_for(&self, layout: Option<&PipelineLayout>, stages: &[(&shader::Parsed, ShaderStages, &str)]) -> Arc<PipelineLayoutInner> {
        match layout {
            Some(l) => l.inner.clone(),
            None => {
                let groups = shader::derive_layouts(stages)
                    .into_iter()
                    .map(|entries| Some(BindGroupLayout { inner: Arc::new(make_set_layout(&self.be, &entries)) }))
                    .collect();
                Arc::new(make_pipeline_layout(&self.be, groups, 0))
            }
        }
    }

    pub fn create_render_pipeline(&self, desc: &RenderPipelineDescriptor) -> RenderPipeline {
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
        hlsl_check(&stages, desc.label);
        let imp = match &self.be {
            Be::Vk(s) => PipeImp::Vk(vk_render_pipeline(s, desc, &layout, &vs_entry, fs.as_ref().map(|(f, e)| (*f, e.as_str())))),
            #[cfg(windows)]
            Be::Dx(s) => PipeImp::Dx(dxb::render_pipeline(s, desc, &layout, &vs_entry, fs.as_ref().map(|(f, e)| (*f, e.as_str())))),
        };
        RenderPipeline { inner: Arc::new(PipelineInner { imp, layout }) }
    }

    pub fn create_compute_pipeline(&self, desc: &ComputePipelineDescriptor) -> ComputePipeline {
        let m = &desc.module.inner;
        let entry = must_s(shader::entry_name(m, ShaderStages::COMPUTE, desc.entry_point));
        let layout = self.layout_for(desc.layout, &[(m, ShaderStages::COMPUTE, entry.as_str())]);
        hlsl_check(&[(m, ShaderStages::COMPUTE, entry.as_str())], desc.label);
        let imp = match &self.be {
            Be::Vk(s) => {
                let words = must_s(shader::spirv(m, ShaderStages::COMPUTE, &entry, s.robust_image));
                let module = must(vkg::Module::new(&s.ctx, &words), "compute shader");
                let name = std::ffi::CString::new(entry).unwrap();
                let LayoutImp::Vk(pl) = &layout.imp else { unreachable!("Vulkan layout on a Vulkan device") };
                PipeImp::Vk(must(vkg::Pipeline::compute(&s.ctx, pl.raw, module.raw, &name), desc.label.unwrap_or("compute pipeline")))
            }
            #[cfg(windows)]
            Be::Dx(s) => PipeImp::Dx(dxb::compute_pipeline(s, desc, &layout, &entry)),
        };
        ComputePipeline { inner: Arc::new(PipelineInner { imp, layout }) }
    }

    pub fn create_bind_group(&self, desc: &BindGroupDescriptor) -> BindGroup {
        match &self.be {
            Be::Vk(s) => vk_bind_group(s, desc),
            #[cfg(windows)]
            Be::Dx(s) => dxb::bind_group(s, desc),
        }
    }

    pub fn create_command_encoder(&self, _desc: &CommandEncoderDescriptor) -> CommandEncoder {
        let imp = match &self.be {
            Be::Vk(s) => EncImp::Vk { shared: s.clone(), cb: None, waits: Vec::new(), signals: Vec::new() },
            #[cfg(windows)]
            Be::Dx(s) => EncImp::Dx(dxb::Enc::new(s.clone())),
        };
        CommandEncoder { keep: Arc::new(Mutex::new(Vec::new())), imp }
    }

    pub fn create_query_set(&self, desc: &QuerySetDescriptor) -> QuerySet {
        match &self.be {
            Be::Vk(s) => QuerySet { inner: Arc::new(QueryImp::Vk(must(vkg::QueryPool::timestamps(&s.ctx, desc.count), "create query set"))) },
            #[cfg(windows)]
            Be::Dx(s) => QuerySet { inner: Arc::new(QueryImp::Dx(dxb::query_set(s, desc.count))) },
        }
    }
}

fn vk_create_texture(s: &Arc<Shared>, desc: &TextureDescriptor) -> TexImp {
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
    TexImp::Vk { image: Some(image), swap: None, acquired: Mutex::new(None), shared: s.clone() }
}

fn vk_create_buffer(s: &Arc<Shared>, desc: &BufferDescriptor) -> BufImp {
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
    let mut size = desc.size;
    let pooled = location == vkg::MemoryLocation::GpuOnly && vk_ring();
    if pooled {
        size = size.max(1).next_multiple_of(256);
        let mut p = s.pool.lock().unwrap();
        if let Some(buf) = p.free.get_mut(&(size, usage)).and_then(Vec::pop) {
            p.bytes -= size;
            return BufImp::Vk { buf: Some(buf), pooled: Some(usage), shared: s.clone() };
        }
    }
    let buf = must(vkg::Buffer::new(&s.ctx, size, usage, location, desc.label.unwrap_or("buffer")), "create buffer");
    BufImp::Vk { buf: Some(buf), pooled: pooled.then_some(usage), shared: s.clone() }
}

fn vk_create_sampler(s: &Arc<Shared>, desc: &SamplerDescriptor) -> vkg::Sampler {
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
    must(vkg::Sampler::new(&s.ctx, &ci), "create sampler")
}

fn vk_render_pipeline(s: &Arc<Shared>, desc: &RenderPipelineDescriptor, layout: &PipelineLayoutInner, vs_entry: &str, fs: Option<(&FragmentState, &str)>) -> vkg::Pipeline {
    let vs_mod = &desc.vertex.module.inner;
    let vs_words = must_s(shader::spirv(vs_mod, ShaderStages::VERTEX, vs_entry, s.robust_image));
    let vs = must(vkg::Module::new(&s.ctx, &vs_words), "vertex shader");
    let fs_mod = fs.as_ref().map(|(f, e)| {
        let words = must_s(shader::spirv(&f.module.inner, ShaderStages::FRAGMENT, e, s.robust_image));
        must(vkg::Module::new(&s.ctx, &words), "fragment shader")
    });
    let vs_name = std::ffi::CString::new(vs_entry).unwrap();
    let fs_name = fs.as_ref().map(|(_, e)| std::ffi::CString::new(*e).unwrap());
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
    let LayoutImp::Vk(pl) = &layout.imp else { unreachable!("Vulkan layout on a Vulkan device") };
    let info = vkg::GraphicsInfo {
        layout: pl.raw,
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
    must(vkg::Pipeline::graphics(&s.ctx, &info), desc.label.unwrap_or("render pipeline"))
}

fn vk_bind_group(s: &Arc<Shared>, desc: &BindGroupDescriptor) -> BindGroup {
    let l = &desc.layout.inner;
    let SetLayoutImp::Vk(raw_layout) = &l.imp else { panic!("sor-gpu: bind group layout of another device") };
    let set = must(s.sets.alloc(raw_layout.raw), "allocate bind group");
    let mut writes = Vec::with_capacity(desc.entries.len());
    let mut keep: Vec<Keep> = vec![desc.layout.inner.clone()];
    for e in desc.entries {
        let ty = l.entries.iter().find(|x| x.binding == e.binding).map(|x| x.ty);
        match &e.resource {
            BindingResource::Buffer(b) => {
                let dt = match ty {
                    Some(BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset, .. }) => {
                        if has_dynamic_offset {
                            vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC
                        } else {
                            vk::DescriptorType::UNIFORM_BUFFER
                        }
                    }
                    Some(BindingType::Buffer { has_dynamic_offset, .. }) => {
                        if has_dynamic_offset {
                            vk::DescriptorType::STORAGE_BUFFER_DYNAMIC
                        } else {
                            vk::DescriptorType::STORAGE_BUFFER
                        }
                    }
                    _ => vk::DescriptorType::UNIFORM_BUFFER,
                };
                let range = b.size.map_or(b.buffer.inner.size - b.offset, |s| s.get());
                writes.push(vkg::SetWrite::Buffer { binding: e.binding, ty: dt, buffer: b.buffer.raw_vk(), offset: b.offset, range });
                keep.push(b.buffer.inner.clone());
            }
            BindingResource::Sampler(smp) => {
                writes.push(vkg::SetWrite::Sampler { binding: e.binding, sampler: smp.raw_vk() });
                keep.push(smp.inner.clone());
            }
            BindingResource::TextureView(v) => {
                let dt = match ty {
                    Some(BindingType::StorageTexture { .. }) => vk::DescriptorType::STORAGE_IMAGE,
                    _ => vk::DescriptorType::SAMPLED_IMAGE,
                };
                writes.push(vkg::SetWrite::Image { binding: e.binding, ty: dt, view: v.raw_vk() });
                keep.push(v.inner.clone());
            }
        }
    }
    set.write(&writes);
    BindGroup { inner: Arc::new(BindGroupInner { imp: GroupImp::Vk(set), _keep: keep }) }
}

/// `SOR_GPU_HLSL_CHECK=1`: also translate every pipeline's shaders to
/// HLSL (as Direct3D 12 would) and report failures, on any API: finds
/// shaders the D3D12 backend can't take while running on Vulkan.
fn hlsl_check(stages: &[(&shader::Parsed, ShaderStages, &str)], label: Label) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var("SOR_GPU_HLSL_CHECK").is_ok_and(|v| v == "1")) {
        return;
    }
    for (p, st, e) in stages {
        for sm in [Some(7), None] {
            if let Err(err) = shader::hlsl(p, *st, e, sm) {
                eprintln!("sor-gpu HLSL check: {} {e} ({sm:?}): {err}", label.unwrap_or("pipeline"));
            }
        }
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
        match &self.be {
            Be::Vk(s) => s.queue.timeline(),
            #[cfg(windows)]
            Be::Dx(_) => vk::Semaphore::null(),
        }
    }

    /// The fence that reaches `SubmissionIndex.0` when that submission is
    /// done (Direct3D 12).
    #[cfg(windows)]
    pub fn raw_dx12_fence(&self) -> Option<rhi_dx12::windows::Win32::Graphics::Direct3D12::ID3D12Fence> {
        match &self.be {
            Be::Vk(_) => None,
            Be::Dx(s) => Some(s.queue.fence().clone()),
        }
    }

    pub fn submit<I: IntoIterator<Item = CommandBuffer>>(&self, cbs: I) -> SubmissionIndex {
        match &self.be {
            Be::Vk(s) => {
                let user = cbs
                    .into_iter()
                    .map(|c| match c.imp {
                        CbImp::Vk { cb, waits, signals } => Recorded { cb, keep: c.keep, waits, signals },
                        #[cfg(windows)]
                        CbImp::Dx(_) => panic!("sor-gpu: Direct3D 12 commands on a Vulkan queue"),
                    })
                    .collect();
                SubmissionIndex(s.submit_inner(user))
            }
            #[cfg(windows)]
            Be::Dx(s) => SubmissionIndex(dxb::submit(s, cbs.into_iter().collect())),
        }
    }

    /// Runs `then` (on a thread of its own) with the moment the GPU has
    /// finished submission `at`. See [`settle_done`].
    pub fn when_done(&self, at: SubmissionIndex, then: impl FnOnce(std::time::Instant) + Send + 'static) {
        pace::when_done(self.be.clone(), at.0, Box::new(then));
    }

    /// Nanoseconds per timestamp tick.
    pub fn get_timestamp_period(&self) -> f32 {
        match &self.be {
            Be::Vk(s) => s.timestamp_period,
            #[cfg(windows)]
            Be::Dx(s) => s.queue.timestamp_period(),
        }
    }

    pub fn write_buffer(&self, buffer: &Buffer, offset: BufferAddress, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        let s = match &self.be {
            Be::Vk(s) => s,
            #[cfg(windows)]
            Be::Dx(s) => return dxb::write_buffer(s, buffer, offset, data),
        };
        let BufImp::Vk { buf: Some(buf), .. } = &buffer.inner.imp else { panic!("sor-gpu: buffer of another device") };
        let (staging, at) = s.stage(data, "write_buffer staging");
        let mut p = s.pending.lock().unwrap();
        let cb = s.pending_cb(&mut p);
        let r = vkg::Rec { ctx: &s.ctx, cb };
        // One barrier for a run of copies, until a buffer comes up again.
        if !p.copies.as_mut().is_some_and(|c| c.insert(buf.raw)) {
            r.barrier();
            p.copies = vk_ring().then(|| sor_fast::HashSet::from([buf.raw]));
        }
        r.copy_buffer(staging.raw, at, buf.raw, offset, data.len() as u64);
        p.keep.push(staging);
        p.keep.push(buffer.inner.clone());
    }

    pub fn write_texture(&self, dst: TexelCopyTextureInfo, data: &[u8], layout: TexelCopyBufferLayout, size: Extent3d) {
        if data.is_empty() || size.width == 0 || size.height == 0 {
            return;
        }
        let s = match &self.be {
            Be::Vk(s) => s,
            #[cfg(windows)]
            Be::Dx(s) => return dxb::write_texture(s, dst, data, layout, size),
        };
        let t = &dst.texture.inner;
        t.acquire_in_pending();
        let bpp = t.format.block_copy_size(None).unwrap_or(4);
        let bpr = layout.bytes_per_row.unwrap_or(size.width * bpp);
        let rows = layout.rows_per_image.unwrap_or(size.height);
        let layers = size.depth_or_array_layers.max(1);
        let need = layout.offset as usize + (bpr as usize) * (rows as usize) * (layers as usize - 1) + (bpr as usize) * (size.height as usize - 1) + (size.width * bpp) as usize;
        let data = &data[..need.min(data.len())];
        let (staging, at) = s.stage(data, "write_texture staging");
        let image = t.raw();
        let aspect = aspect_vk(t.format, dst.aspect);
        s.with_pending(|r, keep| {
            r.barrier();
            for layer in 0..layers {
                r.copy_buffer_to_image(
                    staging.raw,
                    at + layout.offset + (layer as u64) * (bpr as u64) * (rows as u64),
                    bpr / bpp,
                    rows,
                    image,
                    aspect,
                    dst.mip_level,
                    [dst.origin.x, dst.origin.y, dst.origin.z + layer],
                    [size.width, size.height, 1],
                );
            }
            keep.push(staging);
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

enum TexImp {
    Vk {
        image: Option<vkg::Image>,
        /// A swapchain image (not owned).
        swap: Option<vk::Image>,
        /// A swapchain image nothing has touched since it was acquired: the
        /// semaphore the first commands that use it wait for.
        acquired: Mutex<Option<vk::Semaphore>>,
        shared: Arc<Shared>,
    },
    #[cfg(windows)]
    Dx { tex: rhi_dx12::gpu::Texture, shared: Arc<dxb::Shared> },
}

struct TextureInner {
    size: Extent3d,
    format: TextureFormat,
    usage: TextureUsages,
    mips: u32,
    dimension: TextureDimension,
    imp: TexImp,
}

impl TextureInner {
    fn raw(&self) -> vk::Image {
        match &self.imp {
            TexImp::Vk { image, swap, .. } => image.as_ref().map_or_else(|| swap.unwrap_or_default(), |i| i.raw),
            #[cfg(windows)]
            TexImp::Dx { .. } => vk::Image::null(),
        }
    }

    /// A swapchain image's acquire semaphore, for its first user.
    fn take_acquired(&self) -> Option<vk::Semaphore> {
        match &self.imp {
            TexImp::Vk { acquired, .. } => acquired.lock().unwrap_or_else(|e| e.into_inner()).take(),
            #[cfg(windows)]
            TexImp::Dx { .. } => None,
        }
    }

    /// Before a use sor-gpu does not record in an encoder: the next
    /// submission waits for the image and moves it to `GENERAL`.
    fn acquire_in_pending(&self) {
        let TexImp::Vk { shared, .. } = &self.imp else { return };
        if let Some(sem) = self.take_acquired() {
            shared.pending.lock().unwrap().waits.push((sem, vk::PipelineStageFlags2::ALL_COMMANDS));
            shared.with_pending(|r, _| r.layout(self.raw(), vk::ImageAspectFlags::COLOR, vk::ImageLayout::UNDEFINED, vk::ImageLayout::GENERAL));
        }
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
        let mips = desc.mip_level_count.unwrap_or(t.mips - desc.base_mip_level);
        let layers = desc.array_layer_count.unwrap_or(t.size.depth_or_array_layers.max(1) - desc.base_array_layer);
        let imp = match &t.imp {
            TexImp::Vk { shared, .. } => {
                let aspect = aspect_vk(format, desc.aspect);
                ViewImp::Vk(Some(must(
                    vkg::View::new(&shared.ctx, t.raw(), vk_format(format), aspect, desc.base_mip_level, mips, desc.base_array_layer, layers),
                    "create view",
                )))
            }
            #[cfg(windows)]
            TexImp::Dx { tex, shared } => ViewImp::Dx(dxb::create_view(shared, tex, format, desc, mips, layers)),
        };
        let ext = t.size.mip_level_size(desc.base_mip_level, t.dimension);
        TextureView { inner: Arc::new(ViewInner { imp, texture: self.clone(), format, extent: vk::Extent2D { width: ext.width, height: ext.height } }) }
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

    /// The D3D12 resource when the device runs on Direct3D 12 (`None` on
    /// Vulkan). It rests in `D3D12_BARRIER_LAYOUT_DIRECT_QUEUE_COMMON`
    /// between commands (see `CommandEncoder::record_dx12`).
    #[cfg(windows)]
    pub fn raw_dx12(&self) -> Option<rhi_dx12::windows::Win32::Graphics::Direct3D12::ID3D12Resource> {
        match &self.inner.imp {
            TexImp::Dx { tex, .. } => Some(tex.raw.clone()),
            TexImp::Vk { .. } => None,
        }
    }

    /// The DXGI format of the D3D12 resource's views (Direct3D 12 only).
    #[cfg(windows)]
    pub fn raw_dx12_format(&self) -> rhi_dx12::windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT {
        dxb::dx_format(self.inner.format)
    }

    /// The Vulkan image (for `sor-native-rhi`, DLSS, Streamline). It is in
    /// `GENERAL` layout between commands. Null on Direct3D 12.
    pub fn raw_vk(&self) -> vk::Image {
        self.inner.acquire_in_pending();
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

enum ViewImp {
    /// None only while dropping (buried).
    Vk(Option<vkg::View>),
    #[cfg(windows)]
    Dx(rhi_dx12::gpu::View),
}

struct ViewInner {
    imp: ViewImp,
    texture: Texture,
    format: TextureFormat,
    extent: vk::Extent2D,
}

impl Drop for ViewInner {
    fn drop(&mut self) {
        if let (ViewImp::Vk(v), TexImp::Vk { shared, .. }) = (&mut self.imp, &self.texture.inner.imp) {
            if let Some(v) = v.take() {
                shared.bury(Arc::new(v));
            }
        }
    }
}

impl Drop for TextureInner {
    fn drop(&mut self) {
        // Acquired and never drawn to: the semaphore must still be waited on
        // before the swapchain can use it again.
        let unused = self.take_acquired();
        if let TexImp::Vk { image, shared, .. } = &mut self.imp {
            if let Some(sem) = unused {
                shared.pending.lock().unwrap_or_else(|e| e.into_inner()).waits.push((sem, vk::PipelineStageFlags2::ALL_COMMANDS));
            }
            if let Some(i) = image.take() {
                shared.bury(Arc::new(i));
            }
        }
    }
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
    /// The Vulkan image view (null on Direct3D 12).
    pub fn raw_vk(&self) -> vk::ImageView {
        match &self.inner.imp {
            ViewImp::Vk(v) => v.as_ref().map_or(vk::ImageView::null(), |v| v.raw),
            #[cfg(windows)]
            ViewImp::Dx(_) => vk::ImageView::null(),
        }
    }
    /// The D3D12 view (its descriptors), on Direct3D 12.
    #[cfg(windows)]
    pub fn raw_dx12(&self) -> Option<&rhi_dx12::gpu::View> {
        match &self.inner.imp {
            ViewImp::Dx(v) => Some(v),
            ViewImp::Vk(_) => None,
        }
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

enum BufImp {
    /// `buf` is None only while dropping; `pooled`: the usage it goes back
    /// to the pool under.
    Vk { buf: Option<vkg::Buffer>, pooled: Option<vk::BufferUsageFlags>, shared: Arc<Shared> },
    #[cfg(windows)]
    /// None only while dropping (the buffer goes back to the pool).
    Dx { buf: Option<rhi_dx12::gpu::Buffer>, shared: Arc<dxb::Shared> },
}

struct BufferInner {
    size: u64,
    usage: BufferUsages,
    /// Bytes copied out by the last `get_mapped_range`.
    written: Mutex<Option<()>>,
    imp: BufImp,
}

impl Drop for BufferInner {
    fn drop(&mut self) {
        // The last holder is gone, so the GPU is done with it (submissions
        // keep their buffers until they retire): reuse it.
        if let BufImp::Vk { buf, pooled: Some(usage), shared } = &mut self.imp {
            if let Some(b) = buf.take() {
                let mut p = shared.pool.lock().unwrap_or_else(|e| e.into_inner());
                if p.bytes + b.size <= POOL_MAX {
                    p.bytes += b.size;
                    p.free.entry((b.size, *usage)).or_default().push(b);
                }
            }
        }
        #[cfg(windows)]
        if let BufImp::Dx { buf, shared } = &mut self.imp {
            if let Some(b) = buf.take() {
                dxb::recycle_buffer(shared, b, self.usage);
            }
        }
    }
}

impl BufferInner {
    fn be(&self) -> Be {
        match &self.imp {
            BufImp::Vk { shared, .. } => Be::Vk(shared.clone()),
            #[cfg(windows)]
            BufImp::Dx { shared, .. } => Be::Dx(shared.clone()),
        }
    }

    fn read(&self, offset: u64, out: &mut [u8]) -> bool {
        match &self.imp {
            BufImp::Vk { buf, .. } => buf.as_ref().is_some_and(|b| b.read(offset, out)),
            #[cfg(windows)]
            BufImp::Dx { buf, .. } => buf.as_ref().is_some_and(|b| b.read(offset, out)),
        }
    }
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
        let be = self.inner.be();
        let at = be.last_submitted();
        be.maps().lock().unwrap().push((at, Box::new(callback)));
    }
    pub fn get_mapped_range(&self, r: impl RangeBounds<BufferAddress>) -> Result<BufferView, BufferAsyncError> {
        let (start, end) = range_of(r, self.inner.size);
        self.slice(start..end).get_mapped_range()
    }
    pub fn unmap(&self) {
        *self.inner.written.lock().unwrap() = None;
    }
    pub fn destroy(&self) {}
    /// The Vulkan buffer (null on Direct3D 12).
    pub fn raw_vk(&self) -> vk::Buffer {
        match &self.inner.imp {
            BufImp::Vk { buf, .. } => buf.as_ref().map_or(vk::Buffer::null(), |b| b.raw),
            #[cfg(windows)]
            BufImp::Dx { .. } => vk::Buffer::null(),
        }
    }
    /// The D3D12 buffer, on Direct3D 12.
    #[cfg(windows)]
    pub fn raw_dx12(&self) -> Option<&rhi_dx12::gpu::Buffer> {
        match &self.inner.imp {
            BufImp::Dx { buf, .. } => buf.as_ref(),
            BufImp::Vk { .. } => None,
        }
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
        if !self.buffer.inner.read(self.start, &mut out) {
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
    inner: Arc<SamplerImp>,
}

enum SamplerImp {
    Vk(vkg::Sampler),
    #[cfg(windows)]
    Dx(rhi_dx12::gpu::Sampler),
}

impl std::fmt::Debug for Sampler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sampler")
    }
}

impl Sampler {
    /// The Vulkan sampler (null on Direct3D 12).
    pub fn raw_vk(&self) -> vk::Sampler {
        match &*self.inner {
            SamplerImp::Vk(s) => s.raw,
            #[cfg(windows)]
            SamplerImp::Dx(_) => vk::Sampler::null(),
        }
    }
    /// The sampler heap slot, on Direct3D 12.
    #[cfg(windows)]
    pub fn raw_dx12_index(&self) -> Option<u32> {
        match &*self.inner {
            SamplerImp::Dx(s) => Some(s.index),
            SamplerImp::Vk(_) => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Shaders, layouts, pipelines, bind groups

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

enum SetLayoutImp {
    Vk(vkg::SetLayout),
    #[cfg(windows)]
    Dx(dxb::SetLayout),
}

struct SetLayoutInner {
    imp: SetLayoutImp,
    entries: Vec<BindGroupLayoutEntry>,
}

fn make_set_layout(be: &Be, entries: &[BindGroupLayoutEntry]) -> SetLayoutInner {
    let s = match be {
        Be::Vk(s) => s,
        #[cfg(windows)]
        Be::Dx(s) => return SetLayoutInner { imp: SetLayoutImp::Dx(dxb::set_layout(s, entries)), entries: entries.to_vec() },
    };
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
    SetLayoutInner { imp: SetLayoutImp::Vk(must(vkg::SetLayout::new(&s.ctx, &bindings), "create bind group layout")), entries: entries.to_vec() }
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

enum LayoutImp {
    Vk(vkg::PipelineLayout),
    #[cfg(windows)]
    Dx(dxb::Root),
}

struct PipelineLayoutInner {
    imp: LayoutImp,
    groups: Vec<Option<BindGroupLayout>>,
}

fn make_pipeline_layout(be: &Be, groups: Vec<Option<BindGroupLayout>>, push: u32) -> PipelineLayoutInner {
    match be {
        Be::Vk(s) => {
            let raws: Vec<vk::DescriptorSetLayout> = groups
                .iter()
                .map(|g| match g.as_ref().map(|g| &g.inner.imp) {
                    Some(SetLayoutImp::Vk(l)) => l.raw,
                    None => s.empty_set.raw,
                    #[cfg(windows)]
                    Some(SetLayoutImp::Dx(_)) => panic!("sor-gpu: bind group layout of another device"),
                })
                .collect();
            PipelineLayoutInner { imp: LayoutImp::Vk(must(vkg::PipelineLayout::new(&s.ctx, &raws, push), "create pipeline layout")), groups }
        }
        #[cfg(windows)]
        Be::Dx(s) => PipelineLayoutInner { imp: LayoutImp::Dx(dxb::root(s, &groups, push)), groups },
    }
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

enum PipeImp {
    Vk(vkg::Pipeline),
    #[cfg(windows)]
    Dx(dxb::Pso),
}

struct PipelineInner {
    imp: PipeImp,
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

enum GroupImp {
    Vk(vkg::Set),
    #[cfg(windows)]
    Dx(dxb::Group),
}

struct BindGroupInner {
    imp: GroupImp,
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
    inner: Arc<QueryImp>,
}

enum QueryImp {
    Vk(vkg::QueryPool),
    #[cfg(windows)]
    Dx(rhi_dx12::gpu::Queries),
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
    keep: Arc<Mutex<Vec<Keep>>>,
    imp: EncImp,
}

enum EncImp {
    Vk { shared: Arc<Shared>, cb: Option<vk::CommandBuffer>, waits: Vec<(vk::Semaphore, vk::PipelineStageFlags2)>, signals: Vec<(vk::Semaphore, u64)> },
    #[cfg(windows)]
    Dx(dxb::Enc),
}

/// Recorded commands, ready for `Queue::submit`.
pub struct CommandBuffer {
    keep: Vec<Keep>,
    imp: CbImp,
}

enum CbImp {
    Vk { cb: Option<vk::CommandBuffer>, waits: Vec<(vk::Semaphore, vk::PipelineStageFlags2)>, signals: Vec<(vk::Semaphore, u64)> },
    #[cfg(windows)]
    Dx(dxb::Cb),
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
    fn vk(&mut self) -> (&Arc<Shared>, vk::CommandBuffer) {
        match &mut self.imp {
            EncImp::Vk { shared, cb, .. } => {
                if cb.is_none() {
                    *cb = Some(must(shared.queue.begin(), "begin commands"));
                }
                (shared, cb.unwrap())
            }
            #[cfg(windows)]
            EncImp::Dx(_) => panic!("sor-gpu: a Vulkan-only call on a Direct3D 12 encoder"),
        }
    }

    fn keep(&self, k: Keep) {
        self.keep.lock().unwrap().push(k);
    }

    /// Before the first use of a window's image: these commands wait for
    /// it (nothing else does) and move it to `GENERAL`.
    fn acquire(&mut self, t: &TextureInner) {
        let Some(sem) = t.take_acquired() else { return };
        let (shared, cb) = self.vk();
        vkg::Rec { ctx: &shared.ctx, cb }.layout(t.raw(), vk::ImageAspectFlags::COLOR, vk::ImageLayout::UNDEFINED, vk::ImageLayout::GENERAL);
        if let EncImp::Vk { waits, .. } = &mut self.imp {
            waits.push((sem, vk::PipelineStageFlags2::ALL_COMMANDS));
        }
    }

    /// The API these commands are recorded for.
    pub fn backend(&self) -> Backend {
        match &self.imp {
            EncImp::Vk { .. } => Backend::Vulkan,
            #[cfg(windows)]
            EncImp::Dx(_) => Backend::Dx12,
        }
    }

    /// Records native commands in order with everything else, between full
    /// barriers. For `sor-native-rhi` and SDKs (DLSS, Streamline).
    pub fn record_vk(&mut self, f: impl FnOnce(&rhi_vk::Context, vk::CommandBuffer)) {
        let (shared, cb) = self.vk();
        let r = vkg::Rec { ctx: &shared.ctx, cb };
        r.barrier();
        f(&shared.ctx, cb);
        r.barrier();
    }

    /// Records native Direct3D 12 commands in order with everything else,
    /// between global barriers. Textures are in their resting layout
    /// (`DIRECT_QUEUE_COMMON`, see `rhi_dx12::gpu::Layout::Rest`) and must be
    /// left there; the shader-visible heaps are set and must stay set.
    #[cfg(windows)]
    pub fn record_dx12(&mut self, f: impl FnOnce(&rhi_dx12::Context, &rhi_dx12::gpu::Cmd)) {
        match &mut self.imp {
            EncImp::Dx(e) => e.record(f),
            EncImp::Vk { .. } => panic!("sor-gpu: a Direct3D 12 call on a Vulkan encoder"),
        }
    }

    /// Moves a texture's image between layouts (for images that are not
    /// sor-gpu's own: OpenXR swapchain images come and go in
    /// `COLOR_ATTACHMENT_OPTIMAL`, everything here uses `GENERAL`).
    pub fn vk_layout(&mut self, texture: &Texture, from: vk::ImageLayout, to: vk::ImageLayout) {
        let raw = texture.inner.raw();
        self.keep_alive(texture.inner.clone());
        self.record_vk(|ctx, cb| vkg::Rec { ctx, cb }.layout(raw, vk::ImageAspectFlags::COLOR, from, to));
    }

    /// The submit that carries these commands also signals `semaphore`
    /// (a timeline semaphore to `value`; a binary one with `value` 0).
    pub fn signal_vk(&mut self, semaphore: vk::Semaphore, value: u64) {
        match &mut self.imp {
            EncImp::Vk { signals, .. } => signals.push((semaphore, value)),
            #[cfg(windows)]
            EncImp::Dx(_) => panic!("sor-gpu: a Vulkan-only call on a Direct3D 12 encoder"),
        }
    }

    /// The submit that carries these commands also signals `fence` to `value`.
    #[cfg(windows)]
    pub fn signal_dx12(&mut self, fence: rhi_dx12::windows::Win32::Graphics::Direct3D12::ID3D12Fence, value: u64) {
        match &mut self.imp {
            EncImp::Dx(e) => e.signals.push((fence, value)),
            EncImp::Vk { .. } => panic!("sor-gpu: a Direct3D 12 call on a Vulkan encoder"),
        }
    }

    /// Keeps objects alive until this encoder's commands finish.
    pub fn keep_alive(&mut self, k: Arc<dyn Any + Send + Sync>) {
        self.keep(k);
    }

    pub fn begin_render_pass<'enc>(&'enc mut self, desc: &RenderPassDescriptor<'_>) -> RenderPass<'enc> {
        let keep = self.keep.clone();
        #[cfg(windows)]
        if let EncImp::Dx(e) = &mut self.imp {
            let imp = PassImp::Dx(e.begin_render_pass(desc, &keep));
            return RenderPass { keep, imp: Some(imp), _p: PhantomData };
        }
        for a in desc.color_attachments.iter().flatten() {
            self.acquire(&a.view.inner.texture.inner);
            self.keep(a.view.inner.clone());
        }
        if let Some(d) = &desc.depth_stencil_attachment {
            self.keep(d.view.inner.clone());
        }
        if let Some(t) = &desc.timestamp_writes {
            self.keep(t.query_set.inner.clone());
        }
        let (shared, cb) = self.vk();
        let shared = shared.clone();
        let rec = vkg::Rec { ctx: &shared.ctx, cb };
        rec.barrier();
        let mut extent = vk::Extent2D { width: 1, height: 1 };
        let mut colors = Vec::new();
        for a in desc.color_attachments.iter().flatten() {
            extent = a.view.inner.extent;
            colors.push(vkg::ColorAttachment {
                view: a.view.raw_vk(),
                clear: match a.ops.load {
                    LoadOp::Clear(c) => Some([c.r as f32, c.g as f32, c.b as f32, c.a as f32]),
                    LoadOp::Load => None,
                },
                store: a.ops.store == StoreOp::Store,
            });
        }
        let depth = desc.depth_stencil_attachment.as_ref().map(|d| {
            if colors.is_empty() {
                extent = d.view.inner.extent;
            }
            let ops = d.depth_ops.unwrap_or_default();
            vkg::DepthAttachment {
                view: d.view.raw_vk(),
                clear: match ops.load {
                    LoadOp::Clear(v) => Some(v),
                    LoadOp::Load => None,
                },
                store: ops.store == StoreOp::Store,
            }
        });
        let end_ts = vk_pass_timestamps(&rec, desc.timestamp_writes.as_ref());
        rec.begin_rendering(&colors, depth.as_ref(), extent);
        rec.viewport(0.0, 0.0, extent.width as f32, extent.height as f32, 0.0, 1.0);
        rec.scissor(0, 0, extent.width, extent.height);
        rec.blend_constants([0.0; 4]);
        let imp = PassImp::Vk(VkPass { shared, cb, layout: None, end_ts, compute: false, sets: Vec::new(), sets_dirty: false });
        RenderPass { keep, imp: Some(imp), _p: PhantomData }
    }

    pub fn begin_compute_pass<'enc>(&'enc mut self, desc: &ComputePassDescriptor<'_>) -> ComputePass<'enc> {
        let keep = self.keep.clone();
        #[cfg(windows)]
        if let EncImp::Dx(e) = &mut self.imp {
            let imp = PassImp::Dx(e.begin_compute_pass(desc, &keep));
            return ComputePass { inner: RenderPass { keep, imp: Some(imp), _p: PhantomData } };
        }
        if let Some(t) = &desc.timestamp_writes {
            self.keep(t.query_set.inner.clone());
        }
        let (shared, cb) = self.vk();
        let shared = shared.clone();
        let rec = vkg::Rec { ctx: &shared.ctx, cb };
        rec.barrier();
        let end_ts = vk_pass_timestamps(&rec, desc.timestamp_writes.as_ref());
        let imp = PassImp::Vk(VkPass { shared, cb, layout: None, end_ts, compute: true, sets: Vec::new(), sets_dirty: false });
        ComputePass { inner: RenderPass { keep, imp: Some(imp), _p: PhantomData } }
    }

    pub fn copy_texture_to_texture(&mut self, src: TexelCopyTextureInfo, dst: TexelCopyTextureInfo, size: Extent3d) {
        self.acquire(&src.texture.inner);
        self.acquire(&dst.texture.inner);
        self.keep(src.texture.inner.clone());
        self.keep(dst.texture.inner.clone());
        #[cfg(windows)]
        if let EncImp::Dx(e) = &mut self.imp {
            return e.copy_texture_to_texture(src, dst, size);
        }
        let (shared, cb) = self.vk();
        let r = vkg::Rec { ctx: &shared.ctx, cb };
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
    }

    pub fn copy_texture_to_buffer(&mut self, src: TexelCopyTextureInfo, dst: TexelCopyBufferInfo, size: Extent3d) {
        self.acquire(&src.texture.inner);
        self.keep(src.texture.inner.clone());
        self.keep(dst.buffer.inner.clone());
        #[cfg(windows)]
        if let EncImp::Dx(e) = &mut self.imp {
            return e.copy_texture_to_buffer(src, dst, size);
        }
        let (shared, cb) = self.vk();
        let r = vkg::Rec { ctx: &shared.ctx, cb };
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
                dst.buffer.raw_vk(),
                dst.layout.offset + (layer as u64) * (bpr as u64) * (rows as u64),
                bpr / bpp,
                rows,
            );
        }
    }

    pub fn copy_buffer_to_texture(&mut self, src: TexelCopyBufferInfo, dst: TexelCopyTextureInfo, size: Extent3d) {
        self.acquire(&dst.texture.inner);
        self.keep(src.buffer.inner.clone());
        self.keep(dst.texture.inner.clone());
        #[cfg(windows)]
        if let EncImp::Dx(e) = &mut self.imp {
            return e.copy_buffer_to_texture(src, dst, size);
        }
        let (shared, cb) = self.vk();
        let r = vkg::Rec { ctx: &shared.ctx, cb };
        r.barrier();
        let d = &dst.texture.inner;
        let bpp = d.format.block_copy_size(None).unwrap_or(4);
        let bpr = src.layout.bytes_per_row.unwrap_or(size.width * bpp);
        let rows = src.layout.rows_per_image.unwrap_or(size.height);
        for layer in 0..size.depth_or_array_layers.max(1) {
            r.copy_buffer_to_image(
                src.buffer.raw_vk(),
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
    }

    pub fn copy_buffer_to_buffer(&mut self, src: &Buffer, src_offset: BufferAddress, dst: &Buffer, dst_offset: BufferAddress, size: impl Into<Option<BufferAddress>>) {
        let size = size.into().unwrap_or(src.inner.size - src_offset);
        self.keep(src.inner.clone());
        self.keep(dst.inner.clone());
        #[cfg(windows)]
        if let EncImp::Dx(e) = &mut self.imp {
            return e.copy_buffer_to_buffer(src, src_offset, dst, dst_offset, size);
        }
        let (shared, cb) = self.vk();
        let r = vkg::Rec { ctx: &shared.ctx, cb };
        r.barrier();
        r.copy_buffer(src.raw_vk(), src_offset, dst.raw_vk(), dst_offset, size);
    }

    pub fn clear_buffer(&mut self, buffer: &Buffer, offset: BufferAddress, size: Option<BufferAddress>) {
        let size = size.unwrap_or(buffer.inner.size - offset);
        self.keep(buffer.inner.clone());
        #[cfg(windows)]
        if let EncImp::Dx(e) = &mut self.imp {
            return e.clear_buffer(buffer, offset, size);
        }
        let (shared, cb) = self.vk();
        let r = vkg::Rec { ctx: &shared.ctx, cb };
        r.barrier();
        r.fill_buffer(buffer.raw_vk(), offset, size, 0);
    }

    pub fn write_timestamp(&mut self, query_set: &QuerySet, index: u32) {
        self.keep(query_set.inner.clone());
        match &*query_set.inner {
            QueryImp::Vk(pool) => {
                let (shared, cb) = self.vk();
                let r = vkg::Rec { ctx: &shared.ctx, cb };
                r.reset_queries(pool.raw, index, 1);
                r.timestamp(pool.raw, index);
            }
            #[cfg(windows)]
            QueryImp::Dx(q) => match &mut self.imp {
                EncImp::Dx(e) => e.timestamp(q, index),
                EncImp::Vk { .. } => panic!("sor-gpu: query set of another device"),
            },
        }
    }

    pub fn resolve_query_set(&mut self, query_set: &QuerySet, range: std::ops::Range<u32>, dst: &Buffer, offset: BufferAddress) {
        self.keep(query_set.inner.clone());
        self.keep(dst.inner.clone());
        match &*query_set.inner {
            QueryImp::Vk(pool) => {
                let dst = dst.raw_vk();
                let (shared, cb) = self.vk();
                let r = vkg::Rec { ctx: &shared.ctx, cb };
                r.barrier();
                r.resolve_queries(pool.raw, range.start, range.end - range.start, dst, offset);
            }
            #[cfg(windows)]
            QueryImp::Dx(q) => match &mut self.imp {
                EncImp::Dx(e) => e.resolve(q, range, dst, offset),
                EncImp::Vk { .. } => panic!("sor-gpu: query set of another device"),
            },
        }
    }

    pub fn finish(mut self) -> CommandBuffer {
        let keep = std::mem::take(&mut *self.keep.lock().unwrap());
        let imp = match &mut self.imp {
            EncImp::Vk { shared, cb, waits, signals } => {
                let cb = cb.take();
                if let Some(cb) = cb {
                    must(shared.queue.end(cb), "end commands");
                }
                CbImp::Vk { cb, waits: std::mem::take(waits), signals: std::mem::take(signals) }
            }
            #[cfg(windows)]
            EncImp::Dx(e) => CbImp::Dx(e.finish()),
        };
        CommandBuffer { keep, imp }
    }
}

impl Drop for CommandEncoder {
    fn drop(&mut self) {
        if let EncImp::Vk { shared, cb, waits, .. } = &mut self.imp {
            if !waits.is_empty() {
                shared.pending.lock().unwrap_or_else(|e| e.into_inner()).waits.append(waits);
            }
            if let Some(cb) = cb.take() {
                // Never submitted: end and free it.
                let _ = shared.queue.end(cb);
                shared.queue.free(&[cb]);
            }
        }
        // dxb::Enc frees its own list on drop.
    }
}

fn vk_pass_timestamps(rec: &vkg::Rec, t: Option<&RenderPassTimestampWrites>) -> Option<(vk::QueryPool, u32)> {
    let t = t?;
    let QueryImp::Vk(pool) = &*t.query_set.inner else { panic!("sor-gpu: query set of another device") };
    let pool = pool.raw;
    if let Some(i) = t.beginning_of_pass_write_index {
        rec.reset_queries(pool, i, 1);
        rec.timestamp(pool, i);
    }
    let i = t.end_of_pass_write_index?;
    rec.reset_queries(pool, i, 1);
    Some((pool, i))
}

/// Recording inside a render pass (ends on drop).
pub struct RenderPass<'enc> {
    keep: Arc<Mutex<Vec<Keep>>>,
    imp: Option<PassImp>,
    _p: PhantomData<&'enc ()>,
}

enum PassImp {
    Vk(VkPass),
    #[cfg(windows)]
    Dx(dxb::Pass),
}

struct VkPass {
    shared: Arc<Shared>,
    cb: vk::CommandBuffer,
    layout: Option<vk::PipelineLayout>,
    end_ts: Option<(vk::QueryPool, u32)>,
    compute: bool,
    /// Bind groups set so far (wgpu keeps them across pipelines and allows
    /// setting them before the pipeline): bound at the next draw/dispatch.
    sets: Vec<Option<(vk::DescriptorSet, Vec<u32>)>>,
    sets_dirty: bool,
}

impl VkPass {
    fn rec(&self) -> vkg::Rec<'_> {
        vkg::Rec { ctx: &self.shared.ctx, cb: self.cb }
    }

    fn set_pipeline(&mut self, bp: vk::PipelineBindPoint, p: &PipelineInner) {
        let PipeImp::Vk(pipe) = &p.imp else { panic!("sor-gpu: pipeline of another device") };
        let LayoutImp::Vk(layout) = &p.layout.imp else { unreachable!() };
        self.rec().bind_pipeline(bp, pipe.raw);
        if self.layout != Some(layout.raw) {
            self.sets_dirty = true;
        }
        self.layout = Some(layout.raw);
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
}

impl<'enc> RenderPass<'enc> {
    fn imp(&mut self) -> &mut PassImp {
        self.imp.as_mut().expect("sor-gpu: pass already ended")
    }

    /// The same pass without the encoder borrow (wgpu's `forget_lifetime`).
    pub fn forget_lifetime(mut self) -> RenderPass<'static> {
        RenderPass { keep: self.keep.clone(), imp: self.imp.take(), _p: PhantomData }
    }

    pub fn set_pipeline(&mut self, p: &RenderPipeline) {
        self.keep.lock().unwrap().push(p.inner.clone());
        match self.imp() {
            PassImp::Vk(v) => v.set_pipeline(vk::PipelineBindPoint::GRAPHICS, &p.inner),
            #[cfg(windows)]
            PassImp::Dx(d) => d.set_pipeline(&p.inner),
        }
    }

    pub fn set_bind_group<'a>(&mut self, index: u32, bg: impl Into<Option<&'a BindGroup>>, offsets: &[DynamicOffset]) {
        let bg = bg.into();
        if let Some(bg) = bg {
            self.keep.lock().unwrap().push(bg.inner.clone());
        }
        match self.imp() {
            PassImp::Vk(v) => {
                let i = index as usize;
                if v.sets.len() <= i {
                    v.sets.resize(i + 1, None);
                }
                let Some(bg) = bg else {
                    v.sets[i] = None;
                    return;
                };
                let GroupImp::Vk(set) = &bg.inner.imp else { panic!("sor-gpu: bind group of another device") };
                v.sets[i] = Some((set.raw, offsets.to_vec()));
                v.sets_dirty = true;
            }
            #[cfg(windows)]
            PassImp::Dx(d) => d.set_bind_group(index, bg, offsets),
        }
    }

    pub fn set_vertex_buffer(&mut self, slot: u32, slice: BufferSlice<'_>) {
        self.keep.lock().unwrap().push(slice.buffer.inner.clone());
        match self.imp() {
            PassImp::Vk(v) => v.rec().vertex_buffer(slot, slice.buffer.raw_vk(), slice.start),
            #[cfg(windows)]
            PassImp::Dx(d) => d.set_vertex_buffer(slot, slice),
        }
    }

    pub fn set_index_buffer(&mut self, slice: BufferSlice<'_>, format: IndexFormat) {
        self.keep.lock().unwrap().push(slice.buffer.inner.clone());
        match self.imp() {
            PassImp::Vk(v) => v.rec().index_buffer(slice.buffer.raw_vk(), slice.start, format == IndexFormat::Uint32),
            #[cfg(windows)]
            PassImp::Dx(d) => d.set_index_buffer(slice, format),
        }
    }

    pub fn set_viewport(&mut self, x: f32, y: f32, w: f32, h: f32, min_depth: f32, max_depth: f32) {
        match self.imp() {
            PassImp::Vk(v) => v.rec().viewport(x, y, w, h, min_depth, max_depth),
            #[cfg(windows)]
            PassImp::Dx(d) => d.rec().viewport(x, y, w, h, min_depth, max_depth),
        }
    }

    pub fn set_scissor_rect(&mut self, x: u32, y: u32, w: u32, h: u32) {
        match self.imp() {
            PassImp::Vk(v) => v.rec().scissor(x, y, w, h),
            #[cfg(windows)]
            PassImp::Dx(d) => d.rec().scissor(x, y, w, h),
        }
    }

    pub fn set_blend_constant(&mut self, c: Color) {
        let c = [c.r as f32, c.g as f32, c.b as f32, c.a as f32];
        match self.imp() {
            PassImp::Vk(v) => v.rec().blend_constants(c),
            #[cfg(windows)]
            PassImp::Dx(d) => d.rec().blend_factor(c),
        }
    }

    pub fn draw(&mut self, vertices: std::ops::Range<u32>, instances: std::ops::Range<u32>) {
        match self.imp() {
            PassImp::Vk(v) => {
                v.flush_sets();
                v.rec().draw(vertices.end - vertices.start, instances.end - instances.start, vertices.start, instances.start);
            }
            #[cfg(windows)]
            PassImp::Dx(d) => d.draw(vertices, instances),
        }
    }

    pub fn draw_indexed(&mut self, indices: std::ops::Range<u32>, base_vertex: i32, instances: std::ops::Range<u32>) {
        match self.imp() {
            PassImp::Vk(v) => {
                v.flush_sets();
                v.rec().draw_indexed(indices.end - indices.start, instances.end - instances.start, indices.start, base_vertex, instances.start);
            }
            #[cfg(windows)]
            PassImp::Dx(d) => d.draw_indexed(indices, base_vertex, instances),
        }
    }

    pub fn push_debug_group(&mut self, _label: &str) {}
    pub fn pop_debug_group(&mut self) {}
    pub fn insert_debug_marker(&mut self, _label: &str) {}
}

impl Drop for RenderPass<'_> {
    fn drop(&mut self) {
        match self.imp.take() {
            None => {}
            Some(PassImp::Vk(v)) => {
                let r = v.rec();
                if !v.compute {
                    r.end_rendering();
                }
                if let Some((pool, i)) = v.end_ts {
                    r.timestamp(pool, i);
                }
            }
            #[cfg(windows)]
            Some(PassImp::Dx(d)) => d.end(),
        }
    }
}

/// Recording inside a compute pass (ends on drop).
pub struct ComputePass<'enc> {
    inner: RenderPass<'enc>,
}

impl ComputePass<'_> {
    pub fn set_pipeline(&mut self, p: &ComputePipeline) {
        self.inner.keep.lock().unwrap().push(p.inner.clone());
        match self.inner.imp() {
            PassImp::Vk(v) => v.set_pipeline(vk::PipelineBindPoint::COMPUTE, &p.inner),
            #[cfg(windows)]
            PassImp::Dx(d) => d.set_pipeline(&p.inner),
        }
    }

    pub fn set_bind_group<'a>(&mut self, index: u32, bg: impl Into<Option<&'a BindGroup>>, offsets: &[DynamicOffset]) {
        self.inner.set_bind_group(index, bg, offsets)
    }

    pub fn dispatch_workgroups(&mut self, x: u32, y: u32, z: u32) {
        match self.inner.imp() {
            PassImp::Vk(v) => {
                v.flush_sets();
                let r = v.rec();
                r.dispatch(x, y, z);
                // Later dispatches in the pass may read what this one wrote.
                r.barrier();
            }
            #[cfg(windows)]
            PassImp::Dx(d) => d.dispatch(x, y, z),
        }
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
    imp: SurfImp,
}

enum SurfImp {
    Vk(Arc<SurfaceInner>),
    #[cfg(windows)]
    Dx(Arc<dxb::Surface>),
}

struct SurfaceInner {
    shared: Arc<Shared>,
    swapchain: Mutex<Option<rhi_vk::swapchain::Swapchain>>,
    window: WindowHandle,
    frame: AtomicU64,
    /// The queue value of the last present's submission (`ready`).
    presented: AtomicU64,
    /// Presents the pacing thread still has to make (`present_at`).
    later: pace::Open,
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
    imp: SurfTexImp,
}

enum SurfTexImp {
    Vk { surface: Arc<SurfaceInner>, acquired: rhi_vk::swapchain::Acquired },
    #[cfg(windows)]
    Dx { surface: Arc<dxb::Surface>, acquired: rhi_dx12::swapchain::Acquired },
}

impl Drop for Surface {
    fn drop(&mut self) {
        // The pacing thread lets go of the swapchain first.
        if let SurfImp::Vk(s) = &self.imp {
            s.later.settle();
        }
    }
}

impl Surface {
    /// A surface for a window. The swapchain is made by `configure`.
    pub fn new(device: &Device, window: WindowHandle) -> Result<Surface, Error> {
        let shared = match &device.be {
            Be::Vk(s) => s.clone(),
            #[cfg(windows)]
            Be::Dx(s) => return Ok(Surface { imp: SurfImp::Dx(Arc::new(dxb::Surface::new(s.clone(), window)?)) }),
        };
        Ok(Surface {
            imp: SurfImp::Vk(Arc::new(SurfaceInner { shared, swapchain: Mutex::new(None), window, frame: AtomicU64::new(0), presented: AtomicU64::new(0), later: Default::default() })),
        })
    }

    pub fn configure(&self, _device: &Device, config: &SurfaceConfiguration) {
        let s = match &self.imp {
            SurfImp::Vk(s) => s,
            #[cfg(windows)]
            SurfImp::Dx(s) => return s.configure(config),
        };
        let mode = match config.present_mode {
            PresentMode::Immediate | PresentMode::AutoNoVsync => rhi_vk::swapchain::PresentMode::Immediate,
            PresentMode::Mailbox => rhi_vk::swapchain::PresentMode::Mailbox,
            PresentMode::AutoVsync | PresentMode::Fifo | PresentMode::FifoRelaxed => rhi_vk::swapchain::PresentMode::Fifo,
        };
        s.later.settle();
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
        let s = match &self.imp {
            SurfImp::Vk(s) => s,
            #[cfg(windows)]
            SurfImp::Dx(s) => return s.format(),
        };
        let sc = s.swapchain.lock().unwrap();
        sc.as_ref().map(|c| from_vk_format(c.format))
    }

    /// Whether a present now would not wait on the GPU: Direct3D 12 with
    /// present pacing and VSync off polls the swapchain's frame-latency
    /// object (`rhi_dx12::swapchain::Swapchain::ready`); Vulkan: the last
    /// present's submission is done on the GPU (one present in flight, as
    /// Direct3D 12's latency 1). Without it, Vulkan with VSync off presented
    /// every redraw (~600 a second with the frame graph on, each a window
    /// pass on the queue the game frames use): town with DLSS took 15.5 ms
    /// of GPU and 16.8 ms from hand-over to picture per game frame vs 7.0 /
    /// 8.6 on Direct3D 12 (effects thread run4, Dec 22).
    /// Off by default (`vk_present_ready`): `SOR_VK_PRESENT_READY=1` opts in.
    pub fn ready(&self) -> bool {
        match &self.imp {
            // With two pictures waiting for their moment (`present_at`), a
            // third would wait here for a free image.
            SurfImp::Vk(s) if s.later.count() >= 2 => false,
            SurfImp::Vk(s) => !vk_present_ready() || s.shared.queue.completed() >= s.presented.load(Ordering::Relaxed),
            #[cfg(windows)]
            SurfImp::Dx(s) => s.ready(),
        }
    }

    pub fn get_current_texture(&self) -> CurrentSurfaceTexture {
        let s = match &self.imp {
            SurfImp::Vk(s) => s,
            #[cfg(windows)]
            SurfImp::Dx(s) => return dxb::Surface::current(s),
        };
        let mut guard = s.swapchain.lock().unwrap();
        let Some(sc) = guard.as_mut() else { return CurrentSurfaceTexture::Lost };
        let frame = s.frame.fetch_add(1, Ordering::Relaxed) as usize;
        let a = match sc.acquire(frame) {
            Ok(a) => a,
            // The window changed: nothing was acquired and the semaphore
            // will never be signalled, so no commands may wait for it.
            Err(e) if e.out_of_date() => return CurrentSurfaceTexture::Outdated,
            Err(_) => return CurrentSurfaceTexture::Lost,
        };
        let raw = sc.image(a.image);
        let format = from_vk_format(sc.format);
        let (w, h) = (sc.extent.width, sc.extent.height);
        drop(guard);
        // The commands that first use the image wait for it and move it to
        // GENERAL (`CommandEncoder::acquire`); the old way: the next submit.
        if !vk_own_wait() {
            s.shared.pending.lock().unwrap().waits.push((a.acquired, vk::PipelineStageFlags2::ALL_COMMANDS));
            s.shared.with_pending(|r, _| r.layout(raw, vk::ImageAspectFlags::COLOR, vk::ImageLayout::UNDEFINED, vk::ImageLayout::GENERAL));
        }
        let texture = Texture {
            inner: Arc::new(TextureInner {
                size: Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                format,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_DST | TextureUsages::COPY_SRC,
                mips: 1,
                dimension: TextureDimension::D2,
                imp: TexImp::Vk { image: None, swap: Some(raw), acquired: Mutex::new(vk_own_wait().then_some(a.acquired)), shared: s.shared.clone() },
            }),
        };
        let st = SurfaceTexture { texture, imp: SurfTexImp::Vk { surface: s.clone(), acquired: a } };
        if a.suboptimal {
            CurrentSurfaceTexture::Suboptimal(st)
        } else {
            CurrentSurfaceTexture::Success(st)
        }
    }
}

impl SurfaceTexture {
    /// Moves the image to present layout and shows it. Returns the
    /// submission the picture is finished with.
    pub fn present(self) -> SubmissionIndex {
        self.present_at(None)
    }

    /// `present`, but not on screen before `due` (see `pace`). Never waits
    /// for it.
    pub fn present_at(self, due: Option<std::time::Instant>) -> SubmissionIndex {
        let due = due.filter(|d| *d > std::time::Instant::now());
        let (s, acquired) = match &self.imp {
            SurfTexImp::Vk { surface, acquired } => (surface, acquired),
            #[cfg(windows)]
            SurfTexImp::Dx { surface, acquired } => return SubmissionIndex(surface.present(&self.texture, *acquired, due)),
        };
        let raw = self.texture.inner.raw();
        let signals = vec![(acquired.render_done, 0)];
        let show = |r: &vkg::Rec| {
            r.barrier();
            r.layout(raw, vk::ImageAspectFlags::COLOR, vk::ImageLayout::GENERAL, vk::ImageLayout::PRESENT_SRC_KHR);
        };
        let last = if vk_own_wait() {
            // In commands of its own: from the shared upload commands the
            // render thread could take it into a whole game frame's
            // submission, and the present then waited for that frame.
            self.texture.inner.acquire_in_pending();
            let cb = must(s.shared.queue.begin(), "begin present commands");
            show(&vkg::Rec { ctx: &s.shared.ctx, cb });
            must(s.shared.queue.end(cb), "end present commands");
            Recorded { cb: Some(cb), keep: vec![self.texture.inner.clone()], waits: Vec::new(), signals }
        } else {
            s.shared.with_pending(|r, keep| {
                show(r);
                keep.push(self.texture.inner.clone());
            });
            Recorded { signals, ..Default::default() }
        };
        let at = s.shared.submit_inner(vec![last]);
        s.presented.store(at, Ordering::Relaxed);
        let show = |s: &SurfaceInner, a: &rhi_vk::swapchain::Acquired| {
            if let Some(sc) = s.swapchain.lock().unwrap().as_mut() {
                let _ = s.shared.queue.present(sc, a);
            }
        };
        // Behind one that still waits, in order.
        if due.is_some() || s.later.count() > 0 {
            let (s, a, job) = (s.clone(), *acquired, s.later.add());
            pace::at(
                due.unwrap_or_else(std::time::Instant::now),
                Box::new(move || {
                    show(&s, &a);
                    drop(s);
                    drop(job);
                }),
            );
        } else {
            show(s, acquired);
        }
        SubmissionIndex(at)
    }
}

/// `SOR_VK_PRESENT_READY=1` (off by default since run19, Dec 22: it cut
/// Vulkan's presents by a quarter but not its GPU time per game frame or
/// "drawn in", and the pictures came less evenly): `Surface::ready` on
/// Vulkan waits for the last present's submission. Unset or `0`: always
/// ready.
fn vk_present_ready() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_VK_PRESENT_READY").is_ok_and(|v| v.trim() == "1"))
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
    /// The Win32 window, when this is one (Direct3D 12 swapchains).
    pub fn hwnd(self) -> Option<isize> {
        match self {
            WindowHandle::Win32 { hwnd, .. } => Some(hwnd),
            _ => None,
        }
    }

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

/// (name, ns, calls) of each kind of Direct3D 12 device work since the
/// start, with `SOR_PERF_SLOW_MS` set (empty off Windows).
pub fn dx12_work_totals() -> Vec<(&'static str, u64, u64)> {
    #[cfg(windows)]
    return dxb::work_totals();
    #[cfg(not(windows))]
    Vec::new()
}
