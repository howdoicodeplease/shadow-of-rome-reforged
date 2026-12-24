//! Direct3D 12 backend of sor-gpu, on `rhi_dx12::gpu` (the twin of the
//! Vulkan code in lib.rs).
//!
//! - Textures rest in `DIRECT_QUEUE_COMMON` (`g::Layout::Rest`); a render
//!   pass moves the subresources it draws into to `RENDER_TARGET` /
//!   `DEPTH_STENCIL_WRITE` and back when it ends. Each pass, copy or
//!   dispatch starts with one global barrier (as on Vulkan).
//! - Bind groups are descriptor tables of the shader-visible heap, made
//!   once; dynamic-offset uniforms are root constant buffer views.
//! - Root signature of a pipeline layout: per group its table (if any)
//!   then its dynamic buffers; the sampler heap; `var<immediate>` words
//!   (b0, space254); naga's first-vertex/instance constants (b1).
//! - Copies obey D3D12's rules: texture rows 256 bytes apart at offsets
//!   that are multiples of 512 (repacked through a temporary buffer when
//!   the caller's layout is not), no copies into upload buffers.

use super::*;
use rhi_dx12::gpu as g;
use rhi_dx12::windows::Win32::Graphics::Direct3D::*;
use rhi_dx12::windows::Win32::Graphics::Direct3D12::*;
use rhi_dx12::windows::Win32::Graphics::Dxgi::Common::*;

/// `SOR_GPU_PROF_DX=1`: CPU time spent in each kind of Direct3D 12 call,
/// printed every 240 submits.
mod prof {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Instant;

    pub const NAMES: [&str; N] = [
        "create_texture", "create_buffer", "create_view", "create_sampler", "bind_group", "pipelines", "write_buffer", "write_texture",
        "render_pass", "draw", "finish", "submit", "reuse_buffer", "free_buffer", "retire", "end_pass", "drop_group",
    ];
    const N: usize = 17;
    pub const TEXTURE: usize = 0;
    pub const BUFFER: usize = 1;
    pub const VIEW: usize = 2;
    pub const SAMPLER: usize = 3;
    pub const BIND_GROUP: usize = 4;
    pub const PIPELINE: usize = 5;
    pub const WRITE_BUFFER: usize = 6;
    pub const WRITE_TEXTURE: usize = 7;
    pub const PASS: usize = 8;
    pub const DRAW: usize = 9;
    pub const FINISH: usize = 10;
    pub const SUBMIT: usize = 11;
    pub const REUSE_BUFFER: usize = 12;
    pub const FREE_BUFFER: usize = 13;
    pub const RETIRE: usize = 14;
    pub const END_PASS: usize = 15;
    pub const DROP_GROUP: usize = 16;
    static NS: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];
    static COUNT: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];
    static SUBMITS: AtomicU64 = AtomicU64::new(0);

    /// The same since the start, for `SOR_PERF_SLOW_MS` ([`totals`]).
    static ALL_NS: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];
    static ALL_COUNT: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];

    fn on() -> bool {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| std::env::var("SOR_GPU_PROF_DX").is_ok_and(|v| v == "1"))
    }

    fn timed() -> bool {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| on() || std::env::var_os("SOR_PERF_SLOW_MS").is_some())
    }

    pub fn start() -> Option<Instant> {
        timed().then(Instant::now)
    }

    /// (name, ns, calls) of each kind of device work since the start.
    pub fn totals() -> Vec<(&'static str, u64, u64)> {
        (0..N).map(|i| (NAMES[i], ALL_NS[i].load(Ordering::Relaxed), ALL_COUNT[i].load(Ordering::Relaxed))).collect()
    }

    pub fn add(i: usize, t0: Option<Instant>) {
        if let Some(t) = t0 {
            let ns = t.elapsed().as_nanos() as u64;
            NS[i].fetch_add(ns, Ordering::Relaxed);
            COUNT[i].fetch_add(1, Ordering::Relaxed);
            ALL_NS[i].fetch_add(ns, Ordering::Relaxed);
            ALL_COUNT[i].fetch_add(1, Ordering::Relaxed);
        }
    }

    /// After each submit: every 240, the totals per submit, then reset.
    pub fn submitted() {
        if !on() {
            return;
        }
        let n = SUBMITS.fetch_add(1, Ordering::Relaxed) + 1;
        if n % 240 != 0 {
            return;
        }
        let mut line = String::from("sor-gpu dx12 prof per submit (ms, calls):");
        for i in 0..NAMES.len() {
            let ns = NS[i].swap(0, Ordering::Relaxed);
            let c = COUNT[i].swap(0, Ordering::Relaxed);
            if c > 0 {
                line += &format!(" {} {:.3} ({:.0})", NAMES[i], ns as f64 / 1e6 / 240.0, c as f64 / 240.0);
            }
        }
        eprintln!("{line}");
    }
}

/// [`prof::totals`] (all zero without `SOR_PERF_SLOW_MS` or `SOR_GPU_PROF_DX`).
pub(crate) fn work_totals() -> Vec<(&'static str, u64, u64)> {
    prof::totals()
}

/// The device, for the debug layer's messages when something fails.
static DEBUG_CTX: std::sync::OnceLock<Arc<rhi_dx12::Context>> = std::sync::OnceLock::new();

fn ok<T>(r: rhi_dx12::Result<T>, what: &str) -> T {
    match r {
        Ok(v) => v,
        Err(e) => {
            // With RHI_DX12_VALIDATION=1 this prints what the debug layer saw.
            if let Some(c) = DEBUG_CTX.get() {
                let _ = c.check_validation();
            }
            panic!("sor-gpu (Direct3D 12): {what}: {e}")
        }
    }
}

// ---------------------------------------------------------------------------
// Device
// ---------------------------------------------------------------------------

struct Pending {
    cmd: Option<g::Cmd>,
    keep: Vec<Keep>,
    /// While the upload list ends in a barrier then `write_buffer` copies:
    /// the buffers they wrote.
    copies: Option<sor_fast::HashSet<usize>>,
}

struct InFlight {
    value: u64,
    cmds: Vec<g::Cmd>,
    _keep: Vec<Keep>,
}

/// The Direct3D 12 device's shared state.
pub(crate) struct Shared {
    pub ctx: Arc<rhi_dx12::Context>,
    pub queue: g::Queue,
    pending: Mutex<Pending>,
    inflight: Mutex<VecDeque<InFlight>>,
    pub maps: Mutex<Vec<(u64, MapCallback)>>,
    pub features: Features,
    pub limits: Limits,
    pub info: AdapterInfo,
    indices: g::IndexPool,
    /// Zeros to copy from (`clear_buffer`), grown when needed.
    zeros: Mutex<Option<Arc<g::Buffer>>>,
    /// Shader model 6.x minor version with DXC, None = 5.1 with FXC.
    sm6: Option<u8>,
    /// The debug layer is on: print its messages after each submit.
    validation: bool,
    /// Compiled shaders by key (see `compile`).
    shaders: Mutex<sor_fast::HashMap<u64, Vec<u8>>>,
    /// Upload memory for `write_buffer`/`write_texture`: chunks reused once
    /// nothing but the ring holds them (their submissions retired).
    ring: Mutex<Ring>,
    /// The ring's next chunk, made ahead.
    spare: crate::util::Spare<g::Buffer>,
    /// Device buffers no longer used, by (size rounded to 256, storage),
    /// handed out again by `create_buffer`.
    pool: Mutex<BufPool>,
}

/// At most this many bytes of unused buffers are kept for reuse.
const POOL_MAX: u64 = 256 << 20;

#[derive(Default)]
struct BufPool {
    free: sor_fast::HashMap<(u64, bool), Vec<g::Buffer>>,
    bytes: u64,
}

fn pool_size(size: u64) -> u64 {
    size.max(4).div_ceil(256) * 256
}

/// A dropped buffer (its GPU work has finished): kept for reuse.
pub(crate) fn recycle_buffer(s: &Arc<Shared>, b: g::Buffer, usage: BufferUsages) {
    let t0 = prof::start();
    if b.heap == g::BufferHeap::Device {
        let n = pool_size(b.size);
        let mut p = s.pool.lock().unwrap();
        if p.bytes + n <= POOL_MAX {
            p.bytes += n;
            p.free.entry((n, usage.contains(BufferUsages::STORAGE))).or_default().push(b);
            prof::add(prof::FREE_BUFFER, t0);
            return;
        }
    }
    drop(b);
    prof::add(prof::FREE_BUFFER, t0);
}

const RING_CHUNK: u64 = 16 << 20;

#[derive(Default)]
struct Ring {
    chunks: Vec<Arc<g::Buffer>>,
    /// Chunk being filled and the bytes used in it.
    cur: Option<(usize, u64)>,
}

pub(crate) fn open(opts: &Options) -> Result<Arc<Shared>, Error> {
    let ctx = rhi_dx12::Context::new(&rhi_dx12::Options { validation: opts.validation, prefer: opts.prefer.clone() })
        .map_err(|e| Error(format!("Direct3D 12: {e}")))?;
    let ctx = Arc::new(ctx);
    let _ = DEBUG_CTX.set(ctx.clone());
    if !g::supported(&ctx) {
        return Err(Error(format!("Direct3D 12: {} has no enhanced barriers (update the GPU driver)", ctx.info.name)));
    }
    // Native code on this device (sor-native-rhi) records layouts, not
    // legacy states, and hands textures back in their resting layout.
    rhi_dx12::cmd::use_layouts(true);
    let queue = g::Queue::new(&ctx).map_err(|e| Error(format!("Direct3D 12 queue: {e}")))?;
    let indices = g::IndexPool::new(&ctx, 1 << 16).map_err(|e| Error(format!("Direct3D 12 sampler indices: {e}")))?;
    let sm6 = match rhi_dx12::shader::dxc() {
        Some(_) if ctx.info.shader_model_minor > 0 => Some(ctx.info.shader_model_minor.min(7)),
        _ => None,
    };
    let info = AdapterInfo { name: ctx.info.name.clone(), vendor: ctx.info.vendor_id, backend: Backend::Dx12, driver: String::new() };
    let mut features = Features::TIMESTAMP_QUERY | Features::TIMESTAMP_QUERY_INSIDE_ENCODERS | Features::TIMESTAMP_QUERY_INSIDE_PASSES;
    if ctx.info.ray_query {
        features |= Features::EXPERIMENTAL_RAY_QUERY;
    }
    let limits = Limits { max_texture_dimension_2d: 16384, ..Default::default() };
    Ok(Arc::new(Shared {
        ctx,
        queue,
        pending: Mutex::new(Pending { cmd: None, keep: Vec::new(), copies: None }),
        inflight: Mutex::new(VecDeque::new()),
        maps: Mutex::new(Vec::new()),
        features,
        limits,
        info,
        indices,
        zeros: Mutex::new(None),
        sm6,
        validation: opts.validation,
        shaders: Mutex::new(sor_fast::HashMap::new()),
        ring: Mutex::new(Ring::default()),
        spare: Default::default(),
        pool: Mutex::new(BufPool::default()),
    }))
}

impl Shared {
    /// Records into the upload list (begun on first use).
    fn with_pending<R>(&self, f: impl FnOnce(&g::Rec, &mut Vec<Keep>) -> R) -> R {
        let mut p = self.pending.lock().unwrap();
        if p.cmd.is_none() {
            p.cmd = Some(ok(self.queue.begin(), "begin upload commands"));
        }
        let Pending { cmd, keep, copies } = &mut *p;
        // Anything else recorded ends a run of `write_buffer` copies.
        *copies = None;
        let rec = g::Rec { ctx: &self.ctx, list: &cmd.as_ref().unwrap().list };
        f(&rec, keep)
    }

    /// Frees what finished; fires buffer-map callbacks that are due.
    pub fn retire(&self) {
        let t0 = prof::start();
        self.retire_inner();
        prof::add(prof::RETIRE, t0);
    }

    fn retire_inner(&self) {
        let done = self.queue.completed();
        let mut finished = Vec::new();
        {
            let mut inf = self.inflight.lock().unwrap();
            while inf.front().is_some_and(|f| f.value <= done) {
                finished.push(inf.pop_front().unwrap());
            }
        }
        for f in &mut finished {
            self.queue.free(std::mem::take(&mut f.cmds));
        }
        drop(finished);
        fire_maps(&self.maps, done);
    }

    /// Submits the pending uploads, then `user` lists, in one execute.
    fn submit_inner(&self, user: Vec<(Option<g::Cmd>, Vec<Keep>, Vec<(ID3D12Fence, u64)>)>) -> u64 {
        // Locked until on the queue, for the reason given on Vulkan's.
        let mut p = self.pending.lock().unwrap();
        let (pending, mut keep) = (p.cmd.take(), std::mem::take(&mut p.keep));
        p.copies = None;
        let mut cmds = Vec::with_capacity(user.len() + 1);
        let mut signals = Vec::new();
        if let Some(c) = pending {
            ok(self.queue.end(&c), "end upload commands");
            cmds.push(c);
        }
        for (c, k, s) in user {
            if let Some(c) = c {
                cmds.push(c);
            }
            keep.extend(k);
            // One signal per fence, of its last value: each is a queue
            // operation of its own.
            for (f, v) in s {
                match signals.iter_mut().find(|(g, _): &&mut (ID3D12Fence, u64)| *g == f) {
                    Some(x) => x.1 = x.1.max(v),
                    None => signals.push((f, v)),
                }
            }
        }
        if cmds.is_empty() && signals.is_empty() {
            return self.queue.last_submitted();
        }
        let refs: Vec<&g::Cmd> = cmds.iter().collect();
        let value = ok(self.queue.submit(&refs, &signals), "submit");
        if self.validation {
            let _ = self.ctx.check_validation();
        }
        self.inflight.lock().unwrap().push_back(InFlight { value, cmds, _keep: keep });
        drop(p);
        self.retire();
        if value % 1000 == 0 && sor_fast::env::var("SOR_DX12_STATS").is_ok_and(|v| v == "1") {
            let ring = self.ring.lock().unwrap().chunks.len();
            let (pool_n, pool_b) = { let p = self.pool.lock().unwrap(); (p.free.values().map(Vec::len).sum::<usize>(), p.bytes >> 20) };
            let inflight = self.inflight.lock().unwrap().len();
            eprintln!("dx12 gpu stats submit {value}: ring chunks {ring} (16 MB each), pool {pool_n} buffers {pool_b} MiB, in flight {inflight}, done {}", self.queue.completed());
        }
        value
    }

    /// Copies `data` into upload memory: (buffer, offset, a multiple of 512).
    fn stage(&self, data: &[u8]) -> (Arc<g::Buffer>, u64) {
        let (b, at) = self.reserve(data.len() as u64);
        b.write(at, data);
        (b, at)
    }

    /// `n` bytes of upload memory for the caller to fill: (buffer, offset,
    /// a multiple of 512). The ring is only locked to hand them out, not
    /// while they are written: a big picture uploaded by the main thread
    /// held up the render thread's many small uploads. The buffer returned
    /// keeps its chunk from being handed out again.
    fn reserve(&self, n: u64) -> (Arc<g::Buffer>, u64) {
        let n = n.max(1);
        if n > RING_CHUNK / 2 {
            let b = ok(g::Buffer::new(&self.ctx, n, g::BufferHeap::Upload, false, "staging"), "staging buffer");
            return (Arc::new(b), 0);
        }
        let mut ring = self.ring.lock().unwrap();
        let fits = |at: u64| at.next_multiple_of(g::PLACE_ALIGN) + n <= RING_CHUNK;
        let (i, at) = match ring.cur {
            Some((i, at)) if fits(at) => (i, at.next_multiple_of(g::PLACE_ALIGN)),
            _ => {
                let i = match crate::util::free_chunk(&ring.chunks, ring.cur.map(|c| c.0)) {
                    Some(f) => f,
                    None => {
                        let t0 = std::time::Instant::now();
                        let ahead = self.spare.take();
                        let was = ahead.is_some();
                        let b = ahead.unwrap_or_else(|| ok(g::Buffer::new(&self.ctx, RING_CHUNK, g::BufferHeap::Upload, false, "staging ring"), "staging ring"));
                        crate::util::note_chunk(was, t0);
                        ring.chunks.push(Arc::new(b));
                        ring.chunks.len() - 1
                    }
                };
                (i, 0)
            }
        };
        ring.cur = Some((i, at + n));
        // Half full and nothing to go on with: the next one is made now.
        if at + n > RING_CHUNK / 2 && !ring.chunks.iter().enumerate().any(|(k, c)| k != i && Arc::strong_count(c) == 1) {
            let ctx = self.ctx.clone();
            self.spare.want(move || {
                let b = g::Buffer::upload_apart(&ctx, RING_CHUNK, "staging ring (ahead)").ok()?;
                crate::util::pages(RING_CHUNK).for_each(|at| {
                    b.write(at, &[0]);
                });
                Some(b)
            });
        }
        (ring.chunks[i].clone(), at)
    }

    fn zeros(&self, size: u64) -> Arc<g::Buffer> {
        let mut z = self.zeros.lock().unwrap();
        if let Some(b) = z.as_ref().filter(|b| b.size >= size) {
            return b.clone();
        }
        let n = size.next_power_of_two().max(1 << 16);
        let b = ok(g::Buffer::new(&self.ctx, n, g::BufferHeap::Upload, false, "zeros"), "zero buffer");
        b.write(0, &vec![0u8; n as usize]);
        let b = Arc::new(b);
        *z = Some(b.clone());
        b
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        let last = self.queue.last_submitted();
        self.queue.wait(last, u64::MAX);
        let mut inf = self.inflight.lock().unwrap();
        for f in inf.drain(..) {
            self.queue.free(f.cmds);
        }
        if let Some(c) = self.pending.lock().unwrap().cmd.take() {
            let _ = self.queue.end(&c);
            self.queue.free(vec![c]);
        }
    }
}

pub(crate) fn submit(s: &Arc<Shared>, cbs: Vec<CommandBuffer>) -> u64 {
    let t0 = prof::start();
    let user = cbs
        .into_iter()
        .map(|c| match c.imp {
            CbImp::Dx(cb) => {
                let mut keep = c.keep;
                keep.extend(cb.extra);
                (cb.cmd, keep, cb.signals)
            }
            CbImp::Vk { .. } => panic!("sor-gpu: Vulkan commands on a Direct3D 12 queue"),
        })
        .collect();
    let v = s.submit_inner(user);
    prof::add(prof::SUBMIT, t0);
    prof::submitted();
    v
}

// ---------------------------------------------------------------------------
// Formats and states
// ---------------------------------------------------------------------------

pub(crate) fn dx_format(f: TextureFormat) -> DXGI_FORMAT {
    use TextureFormat::*;
    match f {
        R8Unorm => DXGI_FORMAT_R8_UNORM,
        Rg8Unorm => DXGI_FORMAT_R8G8_UNORM,
        R16Float => DXGI_FORMAT_R16_FLOAT,
        Rg16Float => DXGI_FORMAT_R16G16_FLOAT,
        R32Float => DXGI_FORMAT_R32_FLOAT,
        Rg32Float => DXGI_FORMAT_R32G32_FLOAT,
        R32Uint => DXGI_FORMAT_R32_UINT,
        Rgba8Unorm => DXGI_FORMAT_R8G8B8A8_UNORM,
        Rgba8UnormSrgb => DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
        Bgra8Unorm => DXGI_FORMAT_B8G8R8A8_UNORM,
        Bgra8UnormSrgb => DXGI_FORMAT_B8G8R8A8_UNORM_SRGB,
        Rgb10a2Unorm => DXGI_FORMAT_R10G10B10A2_UNORM,
        Rg11b10Ufloat => DXGI_FORMAT_R11G11B10_FLOAT,
        Rgba16Float => DXGI_FORMAT_R16G16B16A16_FLOAT,
        Rgba16Unorm => DXGI_FORMAT_R16G16B16A16_UNORM,
        Rgba32Float => DXGI_FORMAT_R32G32B32A32_FLOAT,
        Rgba32Uint => DXGI_FORMAT_R32G32B32A32_UINT,
        Depth16Unorm => DXGI_FORMAT_D16_UNORM,
        // As on Vulkan (D32_SFLOAT), so depth tests give the same answers.
        Depth24Plus | Depth32Float => DXGI_FORMAT_D32_FLOAT,
    }
}

fn from_dx_format(f: DXGI_FORMAT) -> TextureFormat {
    match f {
        DXGI_FORMAT_B8G8R8A8_UNORM_SRGB => TextureFormat::Bgra8UnormSrgb,
        DXGI_FORMAT_R8G8B8A8_UNORM => TextureFormat::Rgba8Unorm,
        DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => TextureFormat::Rgba8UnormSrgb,
        DXGI_FORMAT_R10G10B10A2_UNORM => TextureFormat::Rgb10a2Unorm,
        DXGI_FORMAT_R16G16B16A16_FLOAT => TextureFormat::Rgba16Float,
        _ => TextureFormat::Bgra8Unorm,
    }
}

fn vertex_format(f: VertexFormat) -> DXGI_FORMAT {
    use VertexFormat::*;
    match f {
        Uint8x2 => DXGI_FORMAT_R8G8_UINT,
        Uint8x4 => DXGI_FORMAT_R8G8B8A8_UINT,
        Unorm8x2 => DXGI_FORMAT_R8G8_UNORM,
        Unorm8x4 => DXGI_FORMAT_R8G8B8A8_UNORM,
        Uint16x2 => DXGI_FORMAT_R16G16_UINT,
        Uint16x4 => DXGI_FORMAT_R16G16B16A16_UINT,
        Unorm16x2 => DXGI_FORMAT_R16G16_UNORM,
        Unorm16x4 => DXGI_FORMAT_R16G16B16A16_UNORM,
        Float16x2 => DXGI_FORMAT_R16G16_FLOAT,
        Float16x4 => DXGI_FORMAT_R16G16B16A16_FLOAT,
        Float32 => DXGI_FORMAT_R32_FLOAT,
        Float32x2 => DXGI_FORMAT_R32G32_FLOAT,
        Float32x3 => DXGI_FORMAT_R32G32B32_FLOAT,
        Float32x4 => DXGI_FORMAT_R32G32B32A32_FLOAT,
        Uint32 => DXGI_FORMAT_R32_UINT,
        Uint32x2 => DXGI_FORMAT_R32G32_UINT,
        Uint32x3 => DXGI_FORMAT_R32G32B32_UINT,
        Uint32x4 => DXGI_FORMAT_R32G32B32A32_UINT,
        Sint32 => DXGI_FORMAT_R32_SINT,
        Sint32x2 => DXGI_FORMAT_R32G32_SINT,
        Sint32x3 => DXGI_FORMAT_R32G32B32_SINT,
        Sint32x4 => DXGI_FORMAT_R32G32B32A32_SINT,
    }
}

fn compare(c: CompareFunction) -> D3D12_COMPARISON_FUNC {
    match c {
        CompareFunction::Never => D3D12_COMPARISON_FUNC_NEVER,
        CompareFunction::Less => D3D12_COMPARISON_FUNC_LESS,
        CompareFunction::Equal => D3D12_COMPARISON_FUNC_EQUAL,
        CompareFunction::LessEqual => D3D12_COMPARISON_FUNC_LESS_EQUAL,
        CompareFunction::Greater => D3D12_COMPARISON_FUNC_GREATER,
        CompareFunction::NotEqual => D3D12_COMPARISON_FUNC_NOT_EQUAL,
        CompareFunction::GreaterEqual => D3D12_COMPARISON_FUNC_GREATER_EQUAL,
        CompareFunction::Always => D3D12_COMPARISON_FUNC_ALWAYS,
    }
}

fn blend_factor(f: BlendFactor, alpha: bool) -> D3D12_BLEND {
    use BlendFactor::*;
    // In the alpha slot D3D12 wants the *_ALPHA spelling of colour factors.
    match f {
        Zero => D3D12_BLEND_ZERO,
        One => D3D12_BLEND_ONE,
        Src if alpha => D3D12_BLEND_SRC_ALPHA,
        Src => D3D12_BLEND_SRC_COLOR,
        OneMinusSrc if alpha => D3D12_BLEND_INV_SRC_ALPHA,
        OneMinusSrc => D3D12_BLEND_INV_SRC_COLOR,
        SrcAlpha => D3D12_BLEND_SRC_ALPHA,
        OneMinusSrcAlpha => D3D12_BLEND_INV_SRC_ALPHA,
        Dst if alpha => D3D12_BLEND_DEST_ALPHA,
        Dst => D3D12_BLEND_DEST_COLOR,
        OneMinusDst if alpha => D3D12_BLEND_INV_DEST_ALPHA,
        OneMinusDst => D3D12_BLEND_INV_DEST_COLOR,
        DstAlpha => D3D12_BLEND_DEST_ALPHA,
        OneMinusDstAlpha => D3D12_BLEND_INV_DEST_ALPHA,
        SrcAlphaSaturated => D3D12_BLEND_SRC_ALPHA_SAT,
        Constant if alpha => D3D12_BLEND_ALPHA_FACTOR,
        Constant => D3D12_BLEND_BLEND_FACTOR,
        OneMinusConstant if alpha => D3D12_BLEND_INV_ALPHA_FACTOR,
        OneMinusConstant => D3D12_BLEND_INV_BLEND_FACTOR,
        Src1 if alpha => D3D12_BLEND_SRC1_ALPHA,
        Src1 => D3D12_BLEND_SRC1_COLOR,
        OneMinusSrc1 if alpha => D3D12_BLEND_INV_SRC1_ALPHA,
        OneMinusSrc1 => D3D12_BLEND_INV_SRC1_COLOR,
        Src1Alpha => D3D12_BLEND_SRC1_ALPHA,
        OneMinusSrc1Alpha => D3D12_BLEND_INV_SRC1_ALPHA,
    }
}

fn blend_op(o: BlendOperation) -> D3D12_BLEND_OP {
    match o {
        BlendOperation::Add => D3D12_BLEND_OP_ADD,
        BlendOperation::Subtract => D3D12_BLEND_OP_SUBTRACT,
        BlendOperation::ReverseSubtract => D3D12_BLEND_OP_REV_SUBTRACT,
        BlendOperation::Min => D3D12_BLEND_OP_MIN,
        BlendOperation::Max => D3D12_BLEND_OP_MAX,
    }
}

fn blend(b: Option<BlendState>, mask: ColorWrites) -> D3D12_RENDER_TARGET_BLEND_DESC {
    let mut d = D3D12_RENDER_TARGET_BLEND_DESC {
        BlendEnable: false.into(),
        LogicOpEnable: false.into(),
        SrcBlend: D3D12_BLEND_ONE,
        DestBlend: D3D12_BLEND_ZERO,
        BlendOp: D3D12_BLEND_OP_ADD,
        SrcBlendAlpha: D3D12_BLEND_ONE,
        DestBlendAlpha: D3D12_BLEND_ZERO,
        BlendOpAlpha: D3D12_BLEND_OP_ADD,
        LogicOp: D3D12_LOGIC_OP_NOOP,
        RenderTargetWriteMask: mask.bits() as u8,
    };
    if let Some(b) = b {
        // Min/max ignore the factors (D3D12 wants them ONE as well).
        let fix = |c: BlendComponent, alpha: bool| match c.operation {
            BlendOperation::Min | BlendOperation::Max => (D3D12_BLEND_ONE, D3D12_BLEND_ONE),
            _ => (blend_factor(c.src_factor, alpha), blend_factor(c.dst_factor, alpha)),
        };
        let (cs, cd) = fix(b.color, false);
        let (as_, ad) = fix(b.alpha, true);
        d.BlendEnable = true.into();
        d.SrcBlend = cs;
        d.DestBlend = cd;
        d.BlendOp = blend_op(b.color.operation);
        d.SrcBlendAlpha = as_;
        d.DestBlendAlpha = ad;
        d.BlendOpAlpha = blend_op(b.alpha.operation);
    }
    d
}

// ---------------------------------------------------------------------------
// Resources
// ---------------------------------------------------------------------------

pub(crate) fn create_texture(s: &Arc<Shared>, desc: &TextureDescriptor) -> g::Texture {
    let t0 = prof::start();
    let usage = g::TexUsage {
        sampled: desc.usage.contains(TextureUsages::TEXTURE_BINDING),
        storage: desc.usage.contains(TextureUsages::STORAGE_BINDING),
        render: desc.usage.contains(TextureUsages::RENDER_ATTACHMENT),
    };
    let t = ok(
        g::Texture::new(
            &s.ctx,
            desc.size.width.max(1),
            desc.size.height.max(1),
            desc.size.depth_or_array_layers.max(1),
            desc.mip_level_count.max(1),
            dx_format(desc.format),
            usage,
            desc.label.unwrap_or("texture"),
        ),
        "create texture",
    );
    let raw = t.raw.clone();
    // Render and depth targets count as initialised only after a discard
    // into their drawing layout (debug layer: NOT_ZEROED resources).
    let first = if !usage.render {
        g::Layout::Rest
    } else if desc.format.is_depth_stencil_format() {
        g::Layout::DepthWrite
    } else {
        g::Layout::RenderTarget
    };
    s.with_pending(|r, _| {
        r.layouts(&[(&raw, None, g::Layout::Undefined, first)]);
        if first != g::Layout::Rest {
            r.layouts(&[(&raw, None, first, g::Layout::Rest)]);
        }
    });
    prof::add(prof::TEXTURE, t0);
    t
}

pub(crate) fn create_buffer(s: &Arc<Shared>, desc: &BufferDescriptor) -> g::Buffer {
    // Mapped writes are not used by the game; MAP_READ buffers are copy
    // destinations the CPU reads (readback heap).
    let heap = if desc.usage.contains(BufferUsages::MAP_READ) { g::BufferHeap::Readback } else { g::BufferHeap::Device };
    let storage = desc.usage.contains(BufferUsages::STORAGE);
    let t0 = prof::start();
    if heap == g::BufferHeap::Device {
        let n = pool_size(desc.size);
        let mut p = s.pool.lock().unwrap();
        if let Some(mut b) = p.free.get_mut(&(n, storage)).and_then(|v| v.pop()) {
            p.bytes -= n;
            b.size = desc.size;
            prof::add(prof::REUSE_BUFFER, t0);
            return b;
        }
    }
    let b = ok(g::Buffer::new(&s.ctx, desc.size, heap, storage, desc.label.unwrap_or("buffer")), "create buffer");
    prof::add(prof::BUFFER, t0);
    b
}

pub(crate) fn create_sampler(s: &Arc<Shared>, desc: &SamplerDescriptor) -> g::Sampler {
    let am = |a: AddressMode| match a {
        AddressMode::ClampToEdge => D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressMode::Repeat => D3D12_TEXTURE_ADDRESS_MODE_WRAP,
        AddressMode::MirrorRepeat => D3D12_TEXTURE_ADDRESS_MODE_MIRROR,
        AddressMode::ClampToBorder => D3D12_TEXTURE_ADDRESS_MODE_BORDER,
    };
    let lin = |m: FilterMode| m == FilterMode::Linear;
    let (mi, ma, mp) = (lin(desc.min_filter), lin(desc.mag_filter), desc.mipmap_filter == MipmapFilterMode::Linear);
    let reduction = if desc.compare.is_some() { D3D12_FILTER_REDUCTION_TYPE_COMPARISON } else { D3D12_FILTER_REDUCTION_TYPE_STANDARD };
    let filter = if desc.anisotropy_clamp > 1 {
        D3D12_FILTER((D3D12_FILTER_ANISOTROPIC.0 & !0x180) | (reduction.0 << 7))
    } else {
        let t = |l: bool| if l { 1 } else { 0 };
        // D3D12_ENCODE_BASIC_FILTER(min, mag, mip, reduction).
        D3D12_FILTER((t(mi) << 4) | (t(ma) << 2) | t(mp) | (reduction.0 << 7))
    };
    let border = match desc.border_color {
        Some(SamplerBorderColor::OpaqueBlack) => [0.0, 0.0, 0.0, 1.0],
        Some(SamplerBorderColor::OpaqueWhite) => [1.0; 4],
        _ => [0.0; 4],
    };
    let d = D3D12_SAMPLER_DESC {
        Filter: filter,
        AddressU: am(desc.address_mode_u),
        AddressV: am(desc.address_mode_v),
        AddressW: am(desc.address_mode_w),
        MipLODBias: 0.0,
        MaxAnisotropy: desc.anisotropy_clamp.max(1) as u32,
        ComparisonFunc: desc.compare.map_or(D3D12_COMPARISON_FUNC_NEVER, compare),
        BorderColor: border,
        MinLOD: desc.lod_min_clamp,
        MaxLOD: desc.lod_max_clamp,
    };
    let t0 = prof::start();
    let x = ok(g::Sampler::new(&s.ctx, &d), "create sampler");
    prof::add(prof::SAMPLER, t0);
    x
}

pub(crate) fn create_view(s: &Arc<Shared>, tex: &g::Texture, format: TextureFormat, desc: &TextureViewDescriptor, mips: u32, layers: u32) -> g::View {
    let array = matches!(desc.dimension, Some(TextureViewDimension::D2Array) | Some(TextureViewDimension::Cube) | Some(TextureViewDimension::CubeArray));
    let t0 = prof::start();
    let v = g::View::new(&s.ctx, tex, dx_format(format), desc.base_mip_level, mips, desc.base_array_layer, layers, array);
    prof::add(prof::VIEW, t0);
    v
}

pub(crate) fn query_set(s: &Arc<Shared>, count: u32) -> g::Queries {
    ok(g::Queries::timestamps(&s.ctx, count), "create query set")
}

/// Rows `pitch` apart (a multiple of 256) of `width_bytes` each.
fn pitch_of(width_bytes: u32) -> u32 {
    width_bytes.div_ceil(g::ROW_ALIGN) * g::ROW_ALIGN
}

pub(crate) fn write_buffer(s: &Arc<Shared>, buffer: &Buffer, offset: BufferAddress, data: &[u8]) {
    let buf = dx_buf(buffer);
    let t0 = prof::start();
    let (staging, at) = s.stage(data);
    let dst = buf.raw.clone();
    let mut p = s.pending.lock().unwrap();
    if p.cmd.is_none() {
        p.cmd = Some(ok(s.queue.begin(), "begin upload commands"));
    }
    let Pending { cmd, keep, copies } = &mut *p;
    let r = g::Rec { ctx: &s.ctx, list: &cmd.as_ref().unwrap().list };
    // One barrier before a run of uploads into different buffers (not one
    // per upload): again only when a buffer of the run is written twice.
    let key = rhi_dx12::windows::core::Interface::as_raw(&dst) as usize;
    if !copies.as_mut().is_some_and(|set| set.insert(key)) {
        r.barrier();
        *copies = Some(sor_fast::HashSet::from([key]));
    }
    r.copy_buffer(&staging.raw, at, &dst, offset, data.len() as u64);
    keep.push(staging);
    keep.push(buffer.inner.clone());
    drop(p);
    prof::add(prof::WRITE_BUFFER, t0);
}

pub(crate) fn write_texture(s: &Arc<Shared>, dst: TexelCopyTextureInfo, data: &[u8], layout: TexelCopyBufferLayout, size: Extent3d) {
    let t0 = prof::start();
    let t = &dst.texture.inner;
    let TexImp::Dx { tex, .. } = &t.imp else { panic!("sor-gpu: texture of another device") };
    let bpp = t.format.block_copy_size(None).unwrap_or(4);
    let bpr = layout.bytes_per_row.unwrap_or(size.width * bpp) as usize;
    let rows = layout.rows_per_image.unwrap_or(size.height) as usize;
    let layers = size.depth_or_array_layers.max(1);
    let row = (size.width * bpp) as usize;
    let pitch = pitch_of(row as u32) as usize;
    let slice = (pitch * size.height as usize).div_ceil(g::PLACE_ALIGN as usize) * g::PLACE_ALIGN as usize;
    // Straight into upload memory, row by row (no copy of the picture in
    // between).
    let (staging, at) = s.reserve((slice * layers as usize) as u64);
    for layer in 0..layers as usize {
        for y in 0..size.height as usize {
            let from = layout.offset as usize + layer * bpr * rows + y * bpr;
            let to = at + (layer * slice + y * pitch) as u64;
            let n = row.min(data.len().saturating_sub(from));
            if n > 0 {
                staging.write(to, &data[from..from + n]);
            }
            if n < row {
                // Rows the caller has no data for are black.
                staging.write(to + n as u64, &vec![0u8; row - n]);
            }
        }
    }
    let raw = tex.raw.clone();
    let format = tex.format;
    let subs: Vec<u32> = (0..layers).map(|l| tex.sub(dst.mip_level, dst.origin.z + l)).collect();
    s.with_pending(|r, keep| {
        r.barrier();
        for (l, sub) in subs.iter().enumerate() {
            r.buffer_to_texture(&staging.raw, at + (l * slice) as u64, pitch as u32, format, &raw, *sub, [dst.origin.x, dst.origin.y], [size.width, size.height]);
        }
        keep.push(staging);
        keep.push(dst.texture.inner.clone());
    });
    prof::add(prof::WRITE_TEXTURE, t0);
}

// ---------------------------------------------------------------------------
// Layouts, root signatures, pipelines
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Cbv,
    SrvBuf,
    UavBuf,
    SrvTex,
    UavTex,
}

/// A bind group layout: its table slots and its dynamic buffers.
pub(crate) struct SetLayout {
    /// (binding, kind) in table order.
    table: Vec<(u32, Slot)>,
    /// Sampler bindings; when any, the table's last slot is the group's
    /// sampler index buffer, `sampler_len` entries (max binding + 1).
    samplers: Vec<u32>,
    sampler_len: u32,
    /// (binding, root view kind: 0 = CBV, 1 = SRV, 2 = UAV).
    dynamic: Vec<(u32, u8)>,
}

impl SetLayout {
    fn table_len(&self) -> u32 {
        self.table.len() as u32 + u32::from(!self.samplers.is_empty())
    }
}

pub(crate) fn set_layout(_s: &Arc<Shared>, entries: &[BindGroupLayoutEntry]) -> SetLayout {
    let mut sorted = entries.to_vec();
    sorted.sort_by_key(|e| e.binding);
    let mut l = SetLayout { table: Vec::new(), samplers: Vec::new(), sampler_len: 0, dynamic: Vec::new() };
    for e in &sorted {
        match e.ty {
            BindingType::Buffer { ty, has_dynamic_offset: true, .. } => l.dynamic.push((
                e.binding,
                match ty {
                    BufferBindingType::Uniform => 0,
                    BufferBindingType::Storage { read_only: true } => 1,
                    BufferBindingType::Storage { read_only: false } => 2,
                },
            )),
            BindingType::Buffer { ty: BufferBindingType::Uniform, .. } => l.table.push((e.binding, Slot::Cbv)),
            BindingType::Buffer { ty: BufferBindingType::Storage { read_only: true }, .. } => l.table.push((e.binding, Slot::SrvBuf)),
            BindingType::Buffer { .. } => l.table.push((e.binding, Slot::UavBuf)),
            BindingType::Texture { .. } => l.table.push((e.binding, Slot::SrvTex)),
            BindingType::StorageTexture { access: StorageTextureAccess::ReadOnly, .. } => l.table.push((e.binding, Slot::SrvTex)),
            BindingType::StorageTexture { .. } => l.table.push((e.binding, Slot::UavTex)),
            BindingType::Sampler(_) => {
                l.samplers.push(e.binding);
                l.sampler_len = l.sampler_len.max(e.binding + 1);
            }
        }
    }
    l
}

/// Where each group's bindings sit in a root signature.
#[derive(Clone, Default)]
struct GroupSlots {
    table: Option<u32>,
    /// Root parameter of each dynamic buffer, in the layout's order.
    dynamic: Vec<(u32, u8)>,
}

/// A pipeline layout's root signature.
pub(crate) struct Root {
    raw: ID3D12RootSignature,
    groups: Vec<GroupSlots>,
    sampler_param: Option<u32>,
    _immediates: Option<u32>,
    special: u32,
}


pub(crate) fn root(s: &Arc<Shared>, groups: &[Option<BindGroupLayout>], push: u32) -> Root {
    let mut params = Vec::new();
    let mut slots = Vec::new();
    let mut any_sampler = false;
    for (gi, gl) in groups.iter().enumerate() {
        let mut gs = GroupSlots::default();
        if let Some(gl) = gl {
            let SetLayoutImp::Dx(l) = &gl.inner.imp else { panic!("sor-gpu: bind group layout of another device") };
            let space = gi as u32;
            if l.table_len() > 0 {
                let mut ranges: Vec<g::Range> = l
                    .table
                    .iter()
                    .enumerate()
                    .map(|(i, (b, k))| g::Range {
                        ty: match k {
                            Slot::Cbv => D3D12_DESCRIPTOR_RANGE_TYPE_CBV,
                            Slot::SrvBuf | Slot::SrvTex => D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
                            Slot::UavBuf | Slot::UavTex => D3D12_DESCRIPTOR_RANGE_TYPE_UAV,
                        },
                        count: 1,
                        register: *b,
                        space,
                        offset: i as u32,
                    })
                    .collect();
                if !l.samplers.is_empty() {
                    any_sampler = true;
                    ranges.push(g::Range {
                        ty: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
                        count: 1,
                        register: gi as u32,
                        space: rhi_dx12::shader::SAMPLER_INDEX_SPACE as u32,
                        offset: l.table.len() as u32,
                    });
                }
                gs.table = Some(params.len() as u32);
                params.push(g::RootParam::Table(ranges));
            }
            for (b, kind) in &l.dynamic {
                gs.dynamic.push((params.len() as u32, *kind));
                params.push(match kind {
                    0 => g::RootParam::Cbv { register: *b, space },
                    1 => g::RootParam::Srv { register: *b, space },
                    _ => g::RootParam::Uav { register: *b, space },
                });
            }
        }
        slots.push(gs);
    }
    let sampler_param = any_sampler.then(|| {
        params.push(g::RootParam::SamplerHeap);
        params.len() as u32 - 1
    });
    let immediates = (push > 0).then(|| {
        params.push(g::RootParam::Constants { register: 0, words: push.div_ceil(4) });
        params.len() as u32 - 1
    });
    params.push(g::RootParam::Constants { register: 1, words: 3 });
    let special = params.len() as u32 - 1;
    let raw = ok(g::root_signature(&s.ctx, &params, true), "create pipeline layout");
    Root { raw, groups: slots, sampler_param, _immediates: immediates, special }
}

/// A pipeline state.
pub(crate) struct Pso {
    raw: ID3D12PipelineState,
    topology: D3D_PRIMITIVE_TOPOLOGY,
    /// Vertex buffer stride per slot.
    strides: Vec<u32>,
}


fn compile(s: &Shared, p: &shader::Parsed, stage: ShaderStages, entry: &str, label: &str) -> Vec<u8> {
    let (src, name) = match shader::hlsl(p, stage, entry, s.sm6) {
        Ok(v) => v,
        Err(e) => panic!("sor-gpu: {label}: HLSL for {entry}: {e}"),
    };
    let profile = if stage.contains(ShaderStages::VERTEX) {
        "vs"
    } else if stage.contains(ShaderStages::FRAGMENT) {
        "ps"
    } else {
        "cs"
    };
    let target = match s.sm6 {
        Some(m) if rhi_dx12::shader::dxc().is_some() => format!("{profile}_6_{m}"),
        _ => format!("{profile}_5_1"),
    };
    let key = {
        // FNV-1a over everything the bytecode depends on.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in src.bytes().chain(name.bytes()).chain(target.bytes()).chain(*b"sor-gpu dx12 v1") {
            h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
        h
    };
    if let Some(code) = s.shaders.lock().unwrap().get(&key) {
        return code.clone();
    }
    let file = shader_cache_dir().map(|d| d.join(format!("{key:016x}.bin")));
    if let Some(code) = file.as_ref().and_then(|f| std::fs::read(f).ok()).filter(|c| !c.is_empty()) {
        s.shaders.lock().unwrap().insert(key, code.clone());
        return code;
    }
    let r = if target.ends_with("_5_1") {
        rhi_dx12::shader::fxc_compile_like_wgpu(&src, &name, &target)
    } else {
        rhi_dx12::shader::dxc().unwrap().compile_like_wgpu(&src, &name, &target)
    };
    let code = ok(r, label);
    if let Some(f) = &file {
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        // Written whole under a temporary name, then renamed: a reader never
        // sees half a file.
        let tmp = f.with_extension(format!("tmp{}", std::process::id()));
        if std::fs::write(&tmp, &code).is_ok() {
            let _ = std::fs::rename(&tmp, f);
        }
    }
    s.shaders.lock().unwrap().insert(key, code.clone());
    code
}

/// Compiled Direct3D 12 shaders are kept in `shader-cache\dx12` beside
/// the exe (`SOR_SHADER_CACHE` = another folder, or `off`).
fn shader_cache_dir() -> Option<std::path::PathBuf> {
    static DIR: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| match std::env::var("SOR_SHADER_CACHE") {
        Ok(v) if v.eq_ignore_ascii_case("off") => None,
        Ok(v) if !v.is_empty() => Some(std::path::PathBuf::from(v).join("dx12")),
        _ => std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("shader-cache").join("dx12"))),
    })
    .clone()
}

fn dx_root(layout: &PipelineLayoutInner) -> &Root {
    match &layout.imp {
        LayoutImp::Dx(r) => r,
        LayoutImp::Vk(_) => panic!("sor-gpu: pipeline layout of another device"),
    }
}

pub(crate) fn render_pipeline(s: &Arc<Shared>, desc: &RenderPipelineDescriptor, layout: &PipelineLayoutInner, vs_entry: &str, fs: Option<(&FragmentState, &str)>) -> Pso {
    let t0 = prof::start();
    let label = desc.label.unwrap_or("render pipeline");
    let vs = compile(s, &desc.vertex.module.inner, ShaderStages::VERTEX, vs_entry, label);
    let ps = fs.as_ref().map(|(f, e)| compile(s, &f.module.inner, ShaderStages::FRAGMENT, e, label));
    let mut attrs = Vec::new();
    let mut strides = Vec::new();
    for (slot, b) in desc.vertex.buffers.iter().enumerate() {
        strides.push(b.as_ref().map_or(0, |b| b.array_stride as u32));
        let Some(b) = b else { continue };
        for a in b.attributes {
            attrs.push(g::Attribute {
                location: a.shader_location,
                format: vertex_format(a.format),
                slot: slot as u32,
                offset: a.offset as u32,
                per_instance: b.step_mode == VertexStepMode::Instance,
            });
        }
    }
    let mut targets = Vec::new();
    if let Some((f, _)) = &fs {
        for t in f.targets {
            match t {
                Some(t) => targets.push((dx_format(t.format), blend(t.blend, t.write_mask))),
                None => targets.push((DXGI_FORMAT_UNKNOWN, blend(None, ColorWrites::empty()))),
            }
        }
    }
    let p = &desc.primitive;
    let (depth_format, depth) = match &desc.depth_stencil {
        Some(d) => (
            dx_format(d.format),
            D3D12_DEPTH_STENCIL_DESC {
                DepthEnable: true.into(),
                DepthWriteMask: if d.depth_write_enabled.unwrap_or(false) { D3D12_DEPTH_WRITE_MASK_ALL } else { D3D12_DEPTH_WRITE_MASK_ZERO },
                DepthFunc: compare(d.depth_compare.unwrap_or(CompareFunction::Always)),
                ..Default::default()
            },
        ),
        None => (DXGI_FORMAT_UNKNOWN, D3D12_DEPTH_STENCIL_DESC { DepthEnable: false.into(), ..Default::default() }),
    };
    let bias = desc.depth_stencil.as_ref().map(|d| d.bias).unwrap_or(DepthBiasState { constant: 0, slope_scale: 0.0, clamp: 0.0 });
    let raster = D3D12_RASTERIZER_DESC {
        FillMode: if p.polygon_mode == PolygonMode::Line { D3D12_FILL_MODE_WIREFRAME } else { D3D12_FILL_MODE_SOLID },
        CullMode: match p.cull_mode {
            None => D3D12_CULL_MODE_NONE,
            Some(Face::Front) => D3D12_CULL_MODE_FRONT,
            Some(Face::Back) => D3D12_CULL_MODE_BACK,
        },
        FrontCounterClockwise: (p.front_face == FrontFace::Ccw).into(),
        DepthBias: bias.constant,
        DepthBiasClamp: bias.clamp,
        SlopeScaledDepthBias: bias.slope_scale,
        DepthClipEnable: (!p.unclipped_depth).into(),
        MultisampleEnable: false.into(),
        AntialiasedLineEnable: false.into(),
        ForcedSampleCount: 0,
        ConservativeRaster: D3D12_CONSERVATIVE_RASTERIZATION_MODE_OFF,
    };
    let (ty, strip, list_topology) = match p.topology {
        PrimitiveTopology::PointList => (D3D12_PRIMITIVE_TOPOLOGY_TYPE_POINT, false, D3D_PRIMITIVE_TOPOLOGY_POINTLIST),
        PrimitiveTopology::LineList => (D3D12_PRIMITIVE_TOPOLOGY_TYPE_LINE, false, D3D_PRIMITIVE_TOPOLOGY_LINELIST),
        PrimitiveTopology::LineStrip => (D3D12_PRIMITIVE_TOPOLOGY_TYPE_LINE, true, D3D_PRIMITIVE_TOPOLOGY_LINESTRIP),
        PrimitiveTopology::TriangleList => (D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE, false, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST),
        PrimitiveTopology::TriangleStrip => (D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE, true, D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP),
    };
    let strip_cut = match (strip, p.strip_index_format) {
        (true, Some(IndexFormat::Uint16)) => D3D12_INDEX_BUFFER_STRIP_CUT_VALUE_0xFFFF,
        (true, Some(IndexFormat::Uint32)) => D3D12_INDEX_BUFFER_STRIP_CUT_VALUE_0xFFFFFFFF,
        _ => D3D12_INDEX_BUFFER_STRIP_CUT_VALUE_DISABLED,
    };
    let root = dx_root(layout);
    let info = g::GraphicsPso {
        root: &root.raw,
        vs: &vs,
        ps: ps.as_deref(),
        attributes: &attrs,
        topology: ty,
        targets: &targets,
        depth_format,
        depth,
        raster,
        strip_cut,
    };
    let raw = ok(g::graphics_pso(&s.ctx, &info), label);
    prof::add(prof::PIPELINE, t0);
    Pso { raw, topology: list_topology, strides }
}

pub(crate) fn compute_pipeline(s: &Arc<Shared>, desc: &ComputePipelineDescriptor, layout: &PipelineLayoutInner, entry: &str) -> Pso {
    let label = desc.label.unwrap_or("compute pipeline");
    let cs = compile(s, &desc.module.inner, ShaderStages::COMPUTE, entry, label);
    let raw = ok(g::compute_pso(&s.ctx, &dx_root(layout).raw, &cs), label);
    Pso { raw, topology: D3D_PRIMITIVE_TOPOLOGY_UNDEFINED, strides: Vec::new() }
}

// ---------------------------------------------------------------------------
// Bind groups
// ---------------------------------------------------------------------------

/// A bind group: its table, sampler index range and dynamic buffers' base
/// addresses.
pub(crate) struct Group {
    shared: Arc<Shared>,
    table: Option<g::Table>,
    indices: Option<(u32, u32)>,
    /// Base GPU address of each dynamic buffer, in the layout's order.
    dynamic: Vec<u64>,
}

impl Drop for Group {
    fn drop(&mut self) {
        let t0 = prof::start();
        if let Some((start, n)) = self.indices {
            self.shared.indices.free(start, n);
        }
        drop(self.table.take());
        prof::add(prof::DROP_GROUP, t0);
    }
}

pub(crate) fn bind_group(s: &Arc<Shared>, desc: &BindGroupDescriptor) -> BindGroup {
    let t0 = prof::start();
    let SetLayoutImp::Dx(l) = &desc.layout.inner.imp else { panic!("sor-gpu: bind group layout of another device") };
    let mut keep: Vec<Keep> = vec![desc.layout.inner.clone()];
    let table = (l.table_len() > 0).then(|| ok(g::Table::new(&s.ctx, l.table_len()), "bind group table"));
    let mut sampler_values = vec![0u32; l.sampler_len as usize];
    let mut dynamic = vec![0u64; l.dynamic.len()];
    for e in desc.entries {
        match &e.resource {
            BindingResource::Buffer(b) => {
                let buf = dx_buf(b.buffer);
                let size = b.size.map_or(b.buffer.inner.size - b.offset, |s| s.get());
                keep.push(b.buffer.inner.clone());
                if let Some(i) = l.dynamic.iter().position(|d| d.0 == e.binding) {
                    dynamic[i] = buf.address() + b.offset;
                    continue;
                }
                let Some(at) = l.table.iter().position(|t| t.0 == e.binding) else { continue };
                let t = table.as_ref().unwrap();
                match l.table[at].1 {
                    Slot::Cbv => t.cbv(at as u32, buf.address() + b.offset, size),
                    Slot::UavBuf => t.uav_raw(at as u32, &buf.raw, b.offset, size),
                    _ => t.srv_raw(at as u32, &buf.raw, b.offset, size),
                }
            }
            BindingResource::Sampler(smp) => {
                let SamplerImp::Dx(x) = &*smp.inner else { panic!("sor-gpu: sampler of another device") };
                if let Some(v) = sampler_values.get_mut(e.binding as usize) {
                    *v = x.index;
                }
                keep.push(smp.inner.clone());
            }
            BindingResource::TextureView(v) => {
                let ViewImp::Dx(view) = &v.inner.imp else { panic!("sor-gpu: texture view of another device") };
                keep.push(v.inner.clone());
                let Some(at) = l.table.iter().position(|t| t.0 == e.binding) else { continue };
                let slot = match l.table[at].1 {
                    Slot::UavTex => view.uav(),
                    _ => view.srv(),
                };
                let slot = slot.unwrap_or_else(|| panic!("sor-gpu: no view descriptor for binding {}", e.binding));
                table.as_ref().unwrap().copy_staging(at as u32, slot);
            }
        }
    }
    let mut indices = None;
    if !l.samplers.is_empty() {
        let start = ok(s.indices.alloc(&sampler_values), "sampler indices");
        indices = Some((start, l.sampler_len));
        table.as_ref().unwrap().srv_u32s(l.table.len() as u32, &s.indices.buf.raw, start, l.sampler_len);
    }
    let group = Group { shared: s.clone(), table, indices, dynamic };
    prof::add(prof::BIND_GROUP, t0);
    BindGroup { inner: Arc::new(BindGroupInner { imp: GroupImp::Dx(group), _keep: keep }) }
}

// ---------------------------------------------------------------------------
// Command recording
// ---------------------------------------------------------------------------

/// A command encoder's Direct3D 12 state.
pub(crate) struct Enc {
    shared: Arc<Shared>,
    cmd: Option<g::Cmd>,
    pub signals: Vec<(ID3D12Fence, u64)>,
    /// Temporary buffers the commands use (repacks, zeros).
    extra: Vec<Keep>,
}

/// Recorded Direct3D 12 commands.
pub(crate) struct Cb {
    cmd: Option<g::Cmd>,
    signals: Vec<(ID3D12Fence, u64)>,
    extra: Vec<Keep>,
}

fn dx_tex(t: &Texture) -> &g::Texture {
    match &t.inner.imp {
        TexImp::Dx { tex, .. } => tex,
        TexImp::Vk { .. } => panic!("sor-gpu: texture of another device"),
    }
}

fn dx_buf(b: &Buffer) -> &g::Buffer {
    match &b.inner.imp {
        BufImp::Dx { buf, .. } => buf.as_ref().expect("sor-gpu: buffer being dropped"),
        BufImp::Vk { .. } => panic!("sor-gpu: buffer of another device"),
    }
}

impl Enc {
    pub fn new(shared: Arc<Shared>) -> Self {
        Enc { shared, cmd: None, signals: Vec::new(), extra: Vec::new() }
    }

    fn list(&mut self) -> g::List {
        if self.cmd.is_none() {
            self.cmd = Some(ok(self.shared.queue.begin(), "begin commands"));
        }
        self.cmd.as_ref().unwrap().list.clone()
    }

    pub fn record(&mut self, f: impl FnOnce(&rhi_dx12::Context, &g::Cmd)) {
        self.list();
        let ctx = self.shared.ctx.clone();
        let cmd = self.cmd.as_ref().unwrap();
        let r = g::Rec { ctx: &ctx, list: &cmd.list };
        r.barrier();
        f(&ctx, cmd);
        // The SDK may have set heaps of its own: set ours again.
        let r = g::Rec { ctx: &ctx, list: &cmd.list };
        r.barrier();
        r.heaps();
    }

    pub fn begin_render_pass(&mut self, desc: &RenderPassDescriptor<'_>, keep: &Arc<Mutex<Vec<Keep>>>) -> Pass {
        let t0 = prof::start();
        let list = self.list();
        let ctx = self.shared.ctx.clone();
        let r = g::Rec { ctx: &ctx, list: &list };
        r.barrier();
        let mut moves: Vec<(ID3D12Resource, [u32; 3], g::Layout)> = Vec::new();
        let mut targets = Vec::new();
        let mut extent = (1, 1);
        for a in desc.color_attachments.iter().flatten() {
            let ViewImp::Dx(v) = &a.view.inner.imp else { panic!("sor-gpu: texture view of another device") };
            extent = (a.view.inner.extent.width, a.view.inner.extent.height);
            keep.lock().unwrap().push(a.view.inner.clone());
            moves.push((v.resource().clone(), [v.base_mip, v.base_layer, 1], g::Layout::RenderTarget));
            targets.push(g::Target {
                rtv: v.rtv().expect("sor-gpu: colour attachment without a render target view"),
                clear: match a.ops.load {
                    LoadOp::Clear(c) => Some([c.r as f32, c.g as f32, c.b as f32, c.a as f32]),
                    LoadOp::Load => None,
                },
            });
        }
        let depth = desc.depth_stencil_attachment.as_ref().map(|d| {
            let ViewImp::Dx(v) = &d.view.inner.imp else { panic!("sor-gpu: texture view of another device") };
            if targets.is_empty() {
                extent = (d.view.inner.extent.width, d.view.inner.extent.height);
            }
            keep.lock().unwrap().push(d.view.inner.clone());
            moves.push((v.resource().clone(), [v.base_mip, v.base_layer, 1], g::Layout::DepthWrite));
            let ops = d.depth_ops.unwrap_or_default();
            (
                v.dsv().expect("sor-gpu: depth attachment without a depth view"),
                match ops.load {
                    LoadOp::Clear(z) => Some(z),
                    LoadOp::Load => None,
                },
            )
        });
        let to: Vec<(&ID3D12Resource, Option<[u32; 3]>, g::Layout, g::Layout)> = moves.iter().map(|(res, sub, l)| (res, Some(*sub), g::Layout::Rest, *l)).collect();
        r.layouts(&to);
        let end_ts = timestamps(&r, desc.timestamp_writes.as_ref(), keep);
        r.targets(&targets, depth, extent);
        r.blend_factor([0.0; 4]);
        prof::add(prof::PASS, t0);
        Pass::new(ctx, list, false, moves, end_ts)
    }

    pub fn begin_compute_pass(&mut self, desc: &ComputePassDescriptor<'_>, keep: &Arc<Mutex<Vec<Keep>>>) -> Pass {
        let list = self.list();
        let ctx = self.shared.ctx.clone();
        let r = g::Rec { ctx: &ctx, list: &list };
        r.barrier();
        let end_ts = timestamps(&r, desc.timestamp_writes.as_ref(), keep);
        Pass::new(ctx, list, true, Vec::new(), end_ts)
    }

    fn rec_with(&mut self, f: impl FnOnce(&g::Rec)) {
        let list = self.list();
        let r = g::Rec { ctx: &self.shared.ctx, list: &list };
        r.barrier();
        f(&r);
    }

    pub fn copy_texture_to_texture(&mut self, src: TexelCopyTextureInfo, dst: TexelCopyTextureInfo, size: Extent3d) {
        let (s, d) = (dx_tex(src.texture), dx_tex(dst.texture));
        self.rec_with(|r| {
            for layer in 0..size.depth_or_array_layers.max(1) {
                r.copy_texture(
                    &s.raw,
                    s.sub(src.mip_level, src.origin.z + layer),
                    [src.origin.x, src.origin.y],
                    &d.raw,
                    d.sub(dst.mip_level, dst.origin.z + layer),
                    [dst.origin.x, dst.origin.y],
                    [size.width, size.height],
                );
            }
        });
    }

    pub fn copy_texture_to_buffer(&mut self, src: TexelCopyTextureInfo, dst: TexelCopyBufferInfo, size: Extent3d) {
        let s = dx_tex(src.texture);
        let b = dx_buf(dst.buffer);
        let bpp = src.texture.inner.format.block_copy_size(None).unwrap_or(4);
        let row = size.width * bpp;
        let bpr = dst.layout.bytes_per_row.unwrap_or(row);
        let rows = dst.layout.rows_per_image.unwrap_or(size.height);
        let layers = size.depth_or_array_layers.max(1);
        let direct = bpr % g::ROW_ALIGN == 0 && (0..layers).all(|l| (dst.layout.offset + (l as u64) * (bpr as u64) * (rows as u64)) % g::PLACE_ALIGN == 0);
        if direct {
            self.rec_with(|r| {
                for l in 0..layers {
                    let off = dst.layout.offset + (l as u64) * (bpr as u64) * (rows as u64);
                    r.texture_to_buffer(&s.raw, s.sub(src.mip_level, src.origin.z + l), [src.origin.x, src.origin.y], [size.width, size.height], s.format, &b.raw, off, bpr);
                }
            });
            return;
        }
        // Through a pitched temporary buffer, then row by row.
        let pitch = pitch_of(row);
        let slice = ((pitch * size.height) as u64).div_ceil(g::PLACE_ALIGN) * g::PLACE_ALIGN;
        let tmp = Arc::new(ok(g::Buffer::new(&self.shared.ctx, slice * layers as u64, g::BufferHeap::Device, false, "copy repack"), "repack buffer"));
        self.rec_with(|r| {
            for l in 0..layers {
                r.texture_to_buffer(&s.raw, s.sub(src.mip_level, src.origin.z + l), [src.origin.x, src.origin.y], [size.width, size.height], s.format, &tmp.raw, slice * l as u64, pitch);
            }
            r.barrier();
            for l in 0..layers as u64 {
                for y in 0..size.height as u64 {
                    let to = dst.layout.offset + l * (bpr as u64) * (rows as u64) + y * bpr as u64;
                    r.copy_buffer(&tmp.raw, slice * l + y * pitch as u64, &b.raw, to, row as u64);
                }
            }
        });
        self.keep_tmp(tmp);
    }

    pub fn copy_buffer_to_texture(&mut self, src: TexelCopyBufferInfo, dst: TexelCopyTextureInfo, size: Extent3d) {
        let d = dx_tex(dst.texture);
        let b = dx_buf(src.buffer);
        let bpp = dst.texture.inner.format.block_copy_size(None).unwrap_or(4);
        let row = size.width * bpp;
        let bpr = src.layout.bytes_per_row.unwrap_or(row);
        let rows = src.layout.rows_per_image.unwrap_or(size.height);
        let layers = size.depth_or_array_layers.max(1);
        let direct = bpr % g::ROW_ALIGN == 0 && (0..layers).all(|l| (src.layout.offset + (l as u64) * (bpr as u64) * (rows as u64)) % g::PLACE_ALIGN == 0);
        if direct {
            self.rec_with(|r| {
                for l in 0..layers {
                    let off = src.layout.offset + (l as u64) * (bpr as u64) * (rows as u64);
                    r.buffer_to_texture(&b.raw, off, bpr, d.format, &d.raw, d.sub(dst.mip_level, dst.origin.z + l), [dst.origin.x, dst.origin.y], [size.width, size.height]);
                }
            });
            return;
        }
        let pitch = pitch_of(row);
        let slice = ((pitch * size.height) as u64).div_ceil(g::PLACE_ALIGN) * g::PLACE_ALIGN;
        let tmp = Arc::new(ok(g::Buffer::new(&self.shared.ctx, slice * layers as u64, g::BufferHeap::Device, false, "copy repack"), "repack buffer"));
        self.rec_with(|r| {
            for l in 0..layers as u64 {
                for y in 0..size.height as u64 {
                    let from = src.layout.offset + l * (bpr as u64) * (rows as u64) + y * bpr as u64;
                    r.copy_buffer(&b.raw, from, &tmp.raw, slice * l + y * pitch as u64, row as u64);
                }
            }
            r.barrier();
            for l in 0..layers {
                r.buffer_to_texture(&tmp.raw, slice * l as u64, pitch, d.format, &d.raw, d.sub(dst.mip_level, dst.origin.z + l), [dst.origin.x, dst.origin.y], [size.width, size.height]);
            }
        });
        self.keep_tmp(tmp);
    }

    fn keep_tmp(&mut self, tmp: Arc<g::Buffer>) {
        self.extra.push(tmp);
    }

    pub fn copy_buffer_to_buffer(&mut self, src: &Buffer, src_offset: BufferAddress, dst: &Buffer, dst_offset: BufferAddress, size: u64) {
        let (s, d) = (dx_buf(src), dx_buf(dst));
        self.rec_with(|r| r.copy_buffer(&s.raw, src_offset, &d.raw, dst_offset, size));
    }

    pub fn clear_buffer(&mut self, buffer: &Buffer, offset: BufferAddress, size: u64) {
        if size == 0 {
            return;
        }
        let z = self.shared.zeros(size);
        let d = dx_buf(buffer);
        self.rec_with(|r| r.copy_buffer(&z.raw, 0, &d.raw, offset, size));
        self.extra.push(z);
    }

    pub fn timestamp(&mut self, q: &g::Queries, index: u32) {
        let list = self.list();
        g::Rec { ctx: &self.shared.ctx, list: &list }.timestamp(q, index);
    }

    pub fn resolve(&mut self, q: &g::Queries, range: std::ops::Range<u32>, dst: &Buffer, offset: BufferAddress) {
        let d = dx_buf(dst);
        self.rec_with(|r| r.resolve(q, range.start, range.end - range.start, &d.raw, offset));
    }

    pub fn finish(&mut self) -> Cb {
        let t0 = prof::start();
        let cmd = self.cmd.take();
        if let Some(c) = &cmd {
            ok(self.shared.queue.end(c), "end commands");
        }
        prof::add(prof::FINISH, t0);
        Cb { cmd, signals: std::mem::take(&mut self.signals), extra: std::mem::take(&mut self.extra) }
    }
}

impl Drop for Enc {
    fn drop(&mut self) {
        if let Some(c) = self.cmd.take() {
            // Never submitted: close and recycle it.
            let _ = self.shared.queue.end(&c);
            self.shared.queue.free(vec![c]);
        }
    }
}

fn timestamps(r: &g::Rec, t: Option<&RenderPassTimestampWrites>, keep: &Arc<Mutex<Vec<Keep>>>) -> Option<(Arc<QueryImp>, u32)> {
    let t = t?;
    keep.lock().unwrap().push(t.query_set.inner.clone());
    let QueryImp::Dx(q) = &*t.query_set.inner else { panic!("sor-gpu: query set of another device") };
    if let Some(i) = t.beginning_of_pass_write_index {
        r.timestamp(q, i);
    }
    t.end_of_pass_write_index.map(|i| (t.query_set.inner.clone(), i))
}

/// A render or compute pass being recorded.
pub(crate) struct Pass {
    ctx: Arc<rhi_dx12::Context>,
    list: g::List,
    compute: bool,
    /// Attachments to move back to the rest layout at the end.
    moves: Vec<(ID3D12Resource, [u32; 3], g::Layout)>,
    end_ts: Option<(Arc<QueryImp>, u32)>,
    pipe: Option<Arc<PipelineInner>>,
    root_dirty: bool,
    groups: Vec<Option<(Arc<BindGroupInner>, Vec<u32>)>>,
    groups_dirty: bool,
    vbs: Vec<Option<(u64, u64)>>,
    vbs_dirty: bool,
}


impl Pass {
    fn new(ctx: Arc<rhi_dx12::Context>, list: g::List, compute: bool, moves: Vec<(ID3D12Resource, [u32; 3], g::Layout)>, end_ts: Option<(Arc<QueryImp>, u32)>) -> Self {
        Pass { ctx, list, compute, moves, end_ts, pipe: None, root_dirty: false, groups: Vec::new(), groups_dirty: false, vbs: Vec::new(), vbs_dirty: false }
    }

    pub fn rec(&self) -> g::Rec<'_> {
        g::Rec { ctx: &self.ctx, list: &self.list }
    }

    pub fn set_pipeline(&mut self, p: &Arc<PipelineInner>) {
        let PipeImp::Dx(pso) = &p.imp else { panic!("sor-gpu: pipeline of another device") };
        let root = dx_root(&p.layout);
        let same_root = self.pipe.as_ref().is_some_and(|q| Arc::ptr_eq(&q.layout, &p.layout));
        self.rec().pipeline(&pso.raw, &root.raw, self.compute, pso.topology, root.sampler_param);
        if !same_root {
            // A new root signature drops every root binding.
            self.groups_dirty = true;
        }
        // Strides come with the pipeline.
        self.vbs_dirty = true;
        self.pipe = Some(p.clone());
        self.root_dirty = false;
    }

    pub fn set_bind_group(&mut self, index: u32, bg: Option<&BindGroup>, offsets: &[DynamicOffset]) {
        let i = index as usize;
        if self.groups.len() <= i {
            self.groups.resize(i + 1, None);
        }
        self.groups[i] = bg.map(|b| (b.inner.clone(), offsets.to_vec()));
        self.groups_dirty = true;
    }

    pub fn set_vertex_buffer(&mut self, slot: u32, slice: BufferSlice<'_>) {
        let i = slot as usize;
        if self.vbs.len() <= i {
            self.vbs.resize(i + 1, None);
        }
        let b = dx_buf(slice.buffer);
        self.vbs[i] = Some((b.address() + slice.start, slice.end - slice.start));
        self.vbs_dirty = true;
    }

    pub fn set_index_buffer(&mut self, slice: BufferSlice<'_>, format: IndexFormat) {
        let b = dx_buf(slice.buffer);
        self.rec().index_buffer(b.address() + slice.start, slice.end - slice.start, format == IndexFormat::Uint32);
    }

    /// Binds what was set since the last draw/dispatch.
    pub fn flush(&mut self) {
        let Some(p) = self.pipe.clone() else { return };
        let root = dx_root(&p.layout);
        let r = g::Rec { ctx: &self.ctx, list: &self.list };
        if self.groups_dirty {
            self.groups_dirty = false;
            for (i, slot) in root.groups.iter().enumerate() {
                let Some(Some((bg, offsets))) = self.groups.get(i) else { continue };
                let GroupImp::Dx(grp) = &bg.imp else { panic!("sor-gpu: bind group of another device") };
                if let (Some(param), Some(t)) = (slot.table, grp.table.as_ref()) {
                    r.table(self.compute, param, t.gpu());
                }
                for (k, (param, kind)) in slot.dynamic.iter().enumerate() {
                    let base = grp.dynamic.get(k).copied().unwrap_or(0);
                    let off = offsets.get(k).copied().unwrap_or(0) as u64;
                    r.root_view(self.compute, *param, *kind, base + off);
                }
            }
        }
        if self.vbs_dirty && !self.compute {
            self.vbs_dirty = false;
            let PipeImp::Dx(pso) = &p.imp else { unreachable!() };
            for (slot, vb) in self.vbs.iter().enumerate() {
                if let Some((address, size)) = vb {
                    r.vertex_buffer(slot as u32, *address, *size, pso.strides.get(slot).copied().unwrap_or(0));
                }
            }
        }
    }

    fn special(&self, first_vertex: i32, first_instance: u32) {
        let Some(p) = &self.pipe else { return };
        let root = dx_root(&p.layout);
        self.rec().constants(self.compute, root.special, &[first_vertex as u32, first_instance, 0]);
    }

    pub fn draw(&mut self, vertices: std::ops::Range<u32>, instances: std::ops::Range<u32>) {
        let t0 = prof::start();
        self.flush();
        self.special(vertices.start as i32, instances.start);
        self.rec().draw(vertices.end - vertices.start, instances.end - instances.start, vertices.start, instances.start);
        prof::add(prof::DRAW, t0);
    }

    pub fn draw_indexed(&mut self, indices: std::ops::Range<u32>, base_vertex: i32, instances: std::ops::Range<u32>) {
        let t0 = prof::start();
        self.flush();
        self.special(base_vertex, instances.start);
        self.rec().draw_indexed(indices.end - indices.start, instances.end - instances.start, indices.start, base_vertex, instances.start);
        prof::add(prof::DRAW, t0);
    }

    pub fn dispatch(&mut self, x: u32, y: u32, z: u32) {
        self.flush();
        let r = self.rec();
        r.dispatch(x, y, z);
        // Later dispatches in the pass may read what this one wrote.
        r.barrier();
    }

    pub fn end(self) {
        let t0 = prof::start();
        self.end_inner();
        prof::add(prof::END_PASS, t0);
    }

    fn end_inner(self) {
        let r = g::Rec { ctx: &self.ctx, list: &self.list };
        if !self.compute {
            let back: Vec<(&ID3D12Resource, Option<[u32; 3]>, g::Layout, g::Layout)> = self.moves.iter().map(|(res, sub, l)| (res, Some(*sub), *l, g::Layout::Rest)).collect();
            r.layouts(&back);
        }
        if let Some((q, i)) = &self.end_ts {
            if let QueryImp::Dx(q) = &**q {
                r.timestamp(q, *i);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Window surfaces
// ---------------------------------------------------------------------------

/// A window's flip-model swapchain.
pub(crate) struct Surface {
    shared: Arc<Shared>,
    hwnd: isize,
    swapchain: Mutex<Option<rhi_dx12::swapchain::Swapchain>>,
    /// What the queue waits for before a paced present (`present`), and the
    /// last value asked for.
    pace: Mutex<Option<(g::Gate, u64)>>,
}

impl Surface {
    pub fn new(shared: Arc<Shared>, window: WindowHandle) -> Result<Self, Error> {
        let hwnd = window.hwnd().ok_or_else(|| Error("Direct3D 12 presents to Win32 windows only".into()))?;
        Ok(Surface { shared, hwnd, swapchain: Mutex::new(None), pace: Mutex::new(None) })
    }

    pub fn configure(&self, config: &SurfaceConfiguration) {
        let vsync = matches!(config.present_mode, PresentMode::AutoVsync | PresentMode::Fifo | PresentMode::FifoRelaxed);
        let mut sc = self.swapchain.lock().unwrap();
        let s = &self.shared;
        s.queue.wait(s.queue.last_submitted(), u64::MAX);
        s.retire();
        match sc.as_mut() {
            Some(c) => ok(c.resize(config.width.max(1), config.height.max(1), vsync), "resize swapchain"),
            None => *sc = Some(ok(rhi_dx12::swapchain::Swapchain::new(&s.ctx, self.hwnd, config.width.max(1), config.height.max(1), vsync), "create swapchain")),
        }
    }

    pub fn format(&self) -> Option<TextureFormat> {
        self.swapchain.lock().unwrap().as_ref().map(|c| from_dx_format(c.format))
    }

    /// Whether presenting now would not wait (`Swapchain::ready`).
    pub fn ready(&self) -> bool {
        self.swapchain.lock().unwrap().as_mut().is_none_or(|c| c.ready())
    }

    pub fn current(this: &Arc<Self>) -> CurrentSurfaceTexture {
        let mut guard = this.swapchain.lock().unwrap();
        let Some(sc) = guard.as_mut() else { return CurrentSurfaceTexture::Lost };
        let a = sc.acquire();
        let img = sc.image(a);
        let raw = img.raw.clone();
        let format = from_dx_format(sc.format);
        let (w, h) = sc.extent;
        let dxgi = sc.format;
        drop(guard);
        let s = &this.shared;
        // The buffer waits in COMMON (present); sor-gpu wants it at rest.
        s.with_pending(|r, _| r.layouts(&[(&raw, None, g::Layout::Common, g::Layout::Rest)]));
        let tex = g::Texture::wrap(raw, dxgi, w, h);
        let texture = Texture {
            inner: Arc::new(TextureInner {
                size: Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                format,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_DST | TextureUsages::COPY_SRC,
                mips: 1,
                dimension: TextureDimension::D2,
                imp: TexImp::Dx { tex, shared: s.clone() },
            }),
        };
        CurrentSurfaceTexture::Success(SurfaceTexture { texture, imp: SurfTexImp::Dx { surface: this.clone(), acquired: a } })
    }

    /// Presents; `due`: behind a queue wait until then (`crate::pace`).
    /// Returns the submission the picture is finished with.
    pub fn present(&self, texture: &Texture, a: rhi_dx12::swapchain::Acquired, due: Option<std::time::Instant>) -> u64 {
        let s = &self.shared;
        let raw = dx_tex(texture).raw.clone();
        s.with_pending(|r, keep| {
            r.barrier();
            r.layouts(&[(&raw, None, g::Layout::Rest, g::Layout::Common)]);
            keep.push(texture.inner.clone());
        });
        let at = s.submit_inner(Vec::new());
        if let Some(due) = due {
            self.wait_until(due);
        }
        let mut guard = self.swapchain.lock().unwrap();
        if let Some(sc) = guard.as_mut() {
            if let Err(e) = s.queue.present(sc, a) {
                eprintln!("sor-gpu: Direct3D 12 present: {e}");
            }
        }
        at
    }

    /// Everything given to the queue from here on waits until `due`.
    fn wait_until(&self, due: std::time::Instant) {
        let mut pace = self.pace.lock().unwrap();
        if pace.is_none() {
            *pace = g::Gate::new(&self.shared.ctx).ok().map(|f| (f, 0));
        }
        let Some((gate, last)) = pace.as_mut() else { return };
        let value = *last + 1;
        if self.shared.queue.wait_for(gate, value).is_err() {
            return;
        }
        *last = value;
        let gate = gate.clone();
        // (Values only go up: the pacing thread runs these in order.)
        crate::pace::at(due, Box::new(move || gate.open(value)));
    }
}
