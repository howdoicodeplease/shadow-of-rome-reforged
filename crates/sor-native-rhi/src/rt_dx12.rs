//! The ray tracing passes' GPU interface ([`RtGpu`]) on Direct3D 12:
//! DXR 1.1 inline ray queries, recorded with `rhi-dx12`. No wgpu.
//!
//! # Recording
//!
//! [`RtDx12`] records into a command list it is given:
//! - **Host mode** ([`RtDx12::new`]): the host opens its own list, calls
//!   [`RtDx12::begin`], makes the [`RtGpu`] recording calls, calls
//!   [`RtDx12::end`], executes the list on `ctx.queue` and then calls
//!   [`RtDx12::submitted`]. Host colour and depth targets come in with
//!   [`RtDx12::import_image`]; they are used in whatever state the backend
//!   needs and returned to the state given at import by [`RtDx12::end`].
//!   `read_image` answers `None` here.
//! - **Standalone** ([`RtDx12::standalone`], tests and tools): its own
//!   context, allocator and list. Recording calls open the list as needed;
//!   [`RtGpu::read_image`] (or [`RtDx12::flush`]) submits, waits, and reads
//!   back.
//!
//! Every recording call works out the states its resources need (a
//! uniform is `VERTEX_AND_CONSTANT_BUFFER`, a sampled image or read-only
//! storage buffer `NON_PIXEL | PIXEL_SHADER_RESOURCE`, a storage image or
//! read-write buffer `UNORDERED_ACCESS`, attachments `RENDER_TARGET` /
//! `DEPTH_WRITE` or `DEPTH_READ`, copies `COPY_SOURCE` / `COPY_DEST`) and
//! records the transitions from each resource's tracked state (UAV
//! barriers between uses that both write). Buffers decay to `COMMON` at
//! every `ExecuteCommandLists` boundary (D3D12's rule for buffers), so their
//! tracked state is reset at each [`RtDx12::begin`]; images keep theirs.
//! Acceleration structures stay in `RAYTRACING_ACCELERATION_STRUCTURE`;
//! builds are ordered with UAV barriers (before the BLAS builds, between
//! BLAS and TLAS, after the TLAS).
//!
//! `write_buffer` / `write_image` copy the bytes into an upload ring at the
//! call and record a GPU copy at that point of the list, so they land
//! between the commands recorded before and after them. In host mode
//! outside `begin`..`end` (e.g. at load), the copy is recorded at the start
//! of the next `begin`, which is still before any later command.
//!
//! # Bindings
//!
//! Pipelines reflect their layout from the WGSL (only what the entry points
//! use; `rhi_dx12::rt::reflect`). Each `@group` is one descriptor table in
//! the context's shader-visible view heap, one descriptor per binding in
//! binding order (registers `b`, space `g`: naga's defaults), plus, for a
//! group with samplers, the SRV of a small index buffer naga's HLSL reads
//! the sampler's slot in the global sampler heap from (`t{g}, space255`).
//! Tables are written per dispatch / draw into a per-frame ring of view
//! ranges; a TLAS is an acceleration structure SRV in its group's table.
//!
//! # Fences and recycling
//!
//! The backend has its own fence on `ctx.queue`. Frame `n` (one
//! `begin`..`end`, or one standalone submission) gets fence value `n`:
//! [`RtDx12::end`] returns it, and [`RtDx12::submitted`] signals it on the
//! queue after the host executed the list. Everything the frame used that
//! may be reused or freed is kept with that value: the upload ring chunks
//! (staged writes, instance records, sampler index buffers), the view
//! ranges its tables were written to, timer queries, and every resource
//! destroyed (`destroy_*`, `release_image`) since the previous `end`
//! (a resource destroyed between frames goes with the next frame, which is
//! at least as late as its last use). [`RtDx12::begin`] polls the fence and
//! recycles every frame the GPU has finished (chunks and ranges back to
//! pools, destroyed resources dropped); nothing waits on the CPU there. If
//! the host forgets `submitted`, the next `begin` signals for it (right as
//! long as the list was executed before that `begin`). Dropping `RtDx12`
//! waits for the last signalled value, so drop it only after the host's
//! last list using it was executed.

use std::any::Any;
use std::collections::VecDeque;
use std::sync::Arc;

use rhi_dx12::resource::{MemoryLocation, Sampler as DxSampler};
use rhi_dx12::rt::{self as dxr, BindKind, GroupLayout, InstanceDesc, RawResource, ViewRange};
use rhi_dx12::shader::Stage;
use rhi_dx12::windows::core::{Interface, PCSTR};
use rhi_dx12::windows::Win32::Foundation::{HANDLE, RECT};
use rhi_dx12::windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use rhi_dx12::windows::Win32::Graphics::Direct3D12::*;
use rhi_dx12::windows::Win32::Graphics::Dxgi::Common::*;
use rhi_dx12::{Context, Options};
use sor_native::rt::gpu::*;

/// A compute pipeline's root signature and pipeline state from its prepared
/// shader. D3D12 devices are free-threaded: the warm-up thread calls this too
/// (`pipe_memo::dx::warm`).
pub(crate) fn compute_pso(ctx: &Context, p: &crate::pipe_memo::dx::Prepared) -> Result<(ID3D12PipelineState, dxr::RootLayout), String> {
    let rl = dxr::root_signature(ctx, &p.groups, false).map_err(|e| e.to_string())?;
    let cs = &p.code[0];
    let mut desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
        pRootSignature: std::mem::ManuallyDrop::new(Some(rl.root.clone())),
        CS: D3D12_SHADER_BYTECODE { pShaderBytecode: cs.as_ptr() as *const _, BytecodeLength: cs.len() },
        ..Default::default()
    };
    // SAFETY: `desc` and the bytecode live through the call; the device is
    // free-threaded (ID3D12Device methods may be called from any thread).
    let pso: rhi_dx12::windows::core::Result<ID3D12PipelineState> = unsafe { rhi_dx12::pso_cache::compute(&ctx.device, &mut desc) };
    // The description held one reference to the root signature.
    drop(std::mem::ManuallyDrop::into_inner(desc.pRootSignature));
    let pso = pso.map_err(|e| format!("CreateComputePipelineState: {e}"))?;
    Ok((pso, rl))
}

/// Bytes per upload ring chunk (larger writes get a buffer of their own).
const UPLOAD_CHUNK: u64 = 4 << 20;
/// Descriptors per view ring chunk.
const VIEW_CHUNK: u32 = 4096;
/// Timestamp queries per frame.
const TIMER_QUERIES: u32 = 256;
const RTV_SLOTS: u32 = 512;
const DSV_SLOTS: u32 = 128;

const SHADER_READ: D3D12_RESOURCE_STATES =
    D3D12_RESOURCE_STATES(D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE.0 | D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE.0);
const WRITE_STATES: i32 = D3D12_RESOURCE_STATE_RENDER_TARGET.0
    | D3D12_RESOURCE_STATE_UNORDERED_ACCESS.0
    | D3D12_RESOURCE_STATE_DEPTH_WRITE.0
    | D3D12_RESOURCE_STATE_COPY_DEST.0
    | D3D12_RESOURCE_STATE_STREAM_OUT.0
    | D3D12_RESOURCE_STATE_RESOLVE_DEST.0;

fn is_write(s: D3D12_RESOURCE_STATES) -> bool {
    s.0 & WRITE_STATES != 0
}

/// Handles to slots, reused after removal.
struct Slab<T> {
    items: Vec<Option<T>>,
    free: Vec<u32>,
}

impl<T> Slab<T> {
    fn new() -> Self {
        Slab { items: Vec::new(), free: Vec::new() }
    }

    fn insert(&mut self, t: T) -> u32 {
        if let Some(i) = self.free.pop() {
            self.items[i as usize] = Some(t);
            return i;
        }
        self.items.push(Some(t));
        self.items.len() as u32 - 1
    }

    fn get(&self, i: u32) -> &T {
        self.items.get(i as usize).and_then(Option::as_ref).unwrap_or_else(|| panic!("rt_dx12: stale or foreign handle {i}"))
    }

    fn get_mut(&mut self, i: u32) -> &mut T {
        self.items.get_mut(i as usize).and_then(Option::as_mut).unwrap_or_else(|| panic!("rt_dx12: stale or foreign handle {i}"))
    }

    fn try_get(&self, i: u32) -> Option<&T> {
        self.items.get(i as usize).and_then(Option::as_ref)
    }

    fn remove(&mut self, i: u32) -> T {
        let t = self.items.get_mut(i as usize).and_then(Option::take).unwrap_or_else(|| panic!("rt_dx12: stale or foreign handle {i}"));
        self.free.push(i);
        t
    }

    fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.items.iter_mut().flatten()
    }
}

/// A CPU-only heap of render target or depth views (one per image).
struct CpuHeap {
    /// Kept alive: the handles below point into it.
    _heap: ID3D12DescriptorHeap,
    start: usize,
    inc: u32,
    cap: u32,
    next: u32,
    free: Vec<u32>,
}

impl CpuHeap {
    fn new(device: &ID3D12Device, kind: D3D12_DESCRIPTOR_HEAP_TYPE, cap: u32) -> rhi_dx12::Result<Self> {
        let desc = D3D12_DESCRIPTOR_HEAP_DESC { Type: kind, NumDescriptors: cap, Flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE, NodeMask: 0 };
        // SAFETY: valid device and description.
        let heap: ID3D12DescriptorHeap =
            unsafe { device.CreateDescriptorHeap(&desc) }.map_err(|e| rhi_dx12::Error::Dx("CreateDescriptorHeap", e.to_string()))?;
        // SAFETY: plain queries on live objects.
        let (start, inc) = unsafe { (heap.GetCPUDescriptorHandleForHeapStart().ptr, device.GetDescriptorHandleIncrementSize(kind)) };
        Ok(CpuHeap { _heap: heap, start, inc, cap, next: 0, free: Vec::new() })
    }

    fn alloc(&mut self) -> u32 {
        if let Some(i) = self.free.pop() {
            return i;
        }
        assert!(self.next < self.cap, "rt_dx12: out of render target / depth views");
        self.next += 1;
        self.next - 1
    }

    fn cpu(&self, i: u32) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        D3D12_CPU_DESCRIPTOR_HANDLE { ptr: self.start + (i * self.inc) as usize }
    }
}

struct Buf {
    res: RawResource,
    size: u64,
    state: D3D12_RESOURCE_STATES,
}

struct Img {
    raw: ID3D12Resource,
    /// Our memory (None for an imported image).
    owned: Option<RawResource>,
    format: Format,
    size: [u32; 2],
    layers: u32,
    mips: u32,
    state: D3D12_RESOURCE_STATES,
    /// Imported: the state the host keeps it in between frames.
    home: Option<D3D12_RESOURCE_STATES>,
    srv: Option<DXGI_FORMAT>,
    uav: Option<DXGI_FORMAT>,
    rtv: Option<u32>,
    dsv: Option<u32>,
    /// Format of its rows in a buffer (copies, read-back).
    copy: DXGI_FORMAT,
}

fn blas_flags(d: &BlasDesc) -> D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAGS {
    if d.refit {
        dxr::refit_flags()
    } else {
        dxr::build_flags(d.fast_build)
    }
}

/// Of a BLAS over several meshes.
fn joined_flags(parts: &[BlasDesc]) -> D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAGS {
    if parts[0].refit {
        dxr::refit_flags()
    } else {
        dxr::build_flags(false)
    }
}

struct BlasRec {
    buf: RawResource,
    scratch: RawResource,
    desc: BlasDesc,
    /// The meshes of one made with `create_joined_blas`.
    joined: Vec<BlasDesc>,
}

struct TlasRec {
    buf: RawResource,
    scratch: RawResource,
    max: u32,
}

struct Pipe {
    label: String,
    pso: ID3D12PipelineState,
    root: ID3D12RootSignature,
    compute: bool,
    sampler_param: Option<u32>,
    /// Each group's table layout and root parameter.
    groups: Vec<(GroupLayout, u32)>,
    vertex_stride: u32,
    depth: Option<DepthState>,
}

/// `SOR_GPU_LOG=FILE` with `SOR_RT_GPU_TIMES=1`: `FILE.rt.csv`, one line
/// per traced frame (the number of lines, the file).
fn rt_log() -> Option<&'static std::sync::Mutex<(u32, std::io::BufWriter<std::fs::File>)>> {
    static F: std::sync::OnceLock<Option<std::sync::Mutex<(u32, std::io::BufWriter<std::fs::File>)>>> = std::sync::OnceLock::new();
    F.get_or_init(|| {
        use std::io::Write;
        let path = format!("{}.rt.csv", std::env::var("SOR_GPU_LOG").ok()?);
        let mut f = std::io::BufWriter::new(std::fs::File::create(path).ok()?);
        writeln!(f, "start,steps").ok()?;
        Some(std::sync::Mutex::new((0, f)))
    })
    .as_ref()
}

/// GPU timestamps of one frame.
struct Timers {
    heap: ID3D12QueryHeap,
    readback: RawResource,
    /// (name, start query, end query)
    phases: Vec<(&'static str, u32, u32)>,
    open: Option<(&'static str, u32)>,
    next: u32,
}

/// What a frame holds until the GPU is done with it.
#[derive(Default)]
struct FrameRes {
    uploads: Vec<RawResource>,
    views: Vec<ViewRange>,
    garbage: Vec<Box<dyn Any>>,
    rtv: Vec<u32>,
    dsv: Vec<u32>,
    timers: Option<Timers>,
}

enum Pending {
    Buffer { dst: u32, offset: u64, src: ID3D12Resource, src_offset: u64, size: u64 },
    Image { dst: u32, layer: u32, mip: u32, src: ID3D12Resource, src_offset: u64, pitch: u32 },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Key {
    Buf(u32),
    Img(u32),
}

/// Required states of one command's resources.
#[derive(Default)]
struct Needs(Vec<(Key, D3D12_RESOURCE_STATES)>);

impl Needs {
    fn add(&mut self, key: Key, state: D3D12_RESOURCE_STATES) {
        if let Some(e) = self.0.iter_mut().find(|e| e.0 == key) {
            if e.1 == state {
                return;
            }
            assert!(
                !is_write(e.1) && !is_write(state),
                "rt_dx12: a resource is written and used another way in one command ({:?} and {:?})",
                e.1,
                state
            );
            e.1 |= state;
            return;
        }
        self.0.push((key, state));
    }
}

struct Standalone {
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
}

/// [`RtGpu`] on Direct3D 12. See the module docs.
pub struct RtDx12 {
    ctx: Arc<Context>,
    dxr: Option<ID3D12Device5>,
    buffers: Slab<Buf>,
    images: Slab<Img>,
    samplers: Vec<DxSampler>,
    pipes: Vec<Pipe>,
    blases: Slab<BlasRec>,
    tlases: Slab<TlasRec>,
    rtv: CpuHeap,
    dsv: CpuHeap,
    view_inc: u32,

    list: Option<ID3D12GraphicsCommandList>,
    list4: Option<ID3D12GraphicsCommandList4>,
    standalone: Option<Standalone>,
    pending: Vec<Pending>,

    fence: ID3D12Fence,
    /// The value the next ended frame gets.
    next_value: u64,
    /// Last value signalled on the queue.
    signalled: u64,
    cur: FrameRes,
    /// Ended, not yet signalled.
    ended: Option<(u64, FrameRes)>,
    in_flight: VecDeque<(u64, FrameRes)>,
    up: Option<(RawResource, u64)>,
    up_pool: Vec<RawResource>,
    views: Option<(ViewRange, u32)>,
    views_pool: Vec<ViewRange>,
    /// Rows of `copy_image` between images of different sizes.
    copy_scratch: Option<RawResource>,

    timers_on: bool,
    timer_pool: Vec<(ID3D12QueryHeap, RawResource)>,
    timestamp_hz: f64,
    times: Vec<(&'static str, f64, u32)>,
}

// SAFETY: D3D12 objects are free-threaded; the command list is only used
// through &mut self, and mapped upload memory only through &mut self.
unsafe impl Send for RtDx12 {}

fn dxgi(f: Format) -> DXGI_FORMAT {
    match f {
        Format::Rgba8Unorm => DXGI_FORMAT_R8G8B8A8_UNORM,
        Format::Bgra8Unorm => DXGI_FORMAT_B8G8R8A8_UNORM,
        Format::Rgba16Float => DXGI_FORMAT_R16G16B16A16_FLOAT,
        Format::Rgba32Float => DXGI_FORMAT_R32G32B32A32_FLOAT,
        Format::R32Float => DXGI_FORMAT_R32_FLOAT,
        Format::Rg16Float => DXGI_FORMAT_R16G16_FLOAT,
        Format::Depth32Float => DXGI_FORMAT_D32_FLOAT,
    }
}

fn vertex_format(f: VertexFormat) -> DXGI_FORMAT {
    match f {
        VertexFormat::Float32x2 => DXGI_FORMAT_R32G32_FLOAT,
        VertexFormat::Float32x3 => DXGI_FORMAT_R32G32B32_FLOAT,
        VertexFormat::Float32x4 => DXGI_FORMAT_R32G32B32A32_FLOAT,
        VertexFormat::Unorm8x4 => DXGI_FORMAT_R8G8B8A8_UNORM,
    }
}

fn compare(c: Compare) -> D3D12_COMPARISON_FUNC {
    match c {
        Compare::Always => D3D12_COMPARISON_FUNC_ALWAYS,
        Compare::Equal => D3D12_COMPARISON_FUNC_EQUAL,
        Compare::Greater => D3D12_COMPARISON_FUNC_GREATER,
        Compare::GreaterEqual => D3D12_COMPARISON_FUNC_GREATER_EQUAL,
        Compare::Less => D3D12_COMPARISON_FUNC_LESS,
        Compare::LessEqual => D3D12_COMPARISON_FUNC_LESS_EQUAL,
    }
}

fn row_pitch(width: u32, format: Format) -> u32 {
    (width * format.bytes_per_texel()).next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT)
}

fn transition(raw: &ID3D12Resource, from: D3D12_RESOURCE_STATES, to: D3D12_RESOURCE_STATES) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                pResource: dxr::borrowed(raw),
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: from,
                StateAfter: to,
            }),
        },
    }
}

fn uav_barrier(raw: &ID3D12Resource) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 { UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER { pResource: dxr::borrowed(raw) }) },
    }
}

fn footprint(raw: &ID3D12Resource, offset: u64, format: DXGI_FORMAT, size: [u32; 2], pitch: u32) -> D3D12_TEXTURE_COPY_LOCATION {
    D3D12_TEXTURE_COPY_LOCATION {
        pResource: dxr::borrowed(raw),
        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
            PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                Offset: offset,
                Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: format, Width: size[0], Height: size[1], Depth: 1, RowPitch: pitch },
            },
        },
    }
}

fn subresource(raw: &ID3D12Resource, index: u32) -> D3D12_TEXTURE_COPY_LOCATION {
    D3D12_TEXTURE_COPY_LOCATION {
        pResource: dxr::borrowed(raw),
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: index },
    }
}

impl RtDx12 {
    /// Host mode on `ctx` (see the module docs). Ray tracing is on when the
    /// device runs DXR 1.1.
    pub fn new(ctx: Arc<Context>) -> rhi_dx12::Result<Self> {
        let dxr = dxr::dxr_device(&ctx);
        let rtv = CpuHeap::new(&ctx.device, D3D12_DESCRIPTOR_HEAP_TYPE_RTV, RTV_SLOTS)?;
        let dsv = CpuHeap::new(&ctx.device, D3D12_DESCRIPTOR_HEAP_TYPE_DSV, DSV_SLOTS)?;
        // SAFETY: plain queries and creation on a live device and queue.
        let (view_inc, fence, hz) = unsafe {
            (
                ctx.device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV),
                ctx.device.CreateFence::<ID3D12Fence>(0, D3D12_FENCE_FLAG_NONE).map_err(|e| rhi_dx12::Error::Dx("CreateFence", e.to_string()))?,
                ctx.queue.GetTimestampFrequency().unwrap_or(0),
            )
        };
        Ok(RtDx12 {
            ctx,
            dxr,
            buffers: Slab::new(),
            images: Slab::new(),
            samplers: Vec::new(),
            pipes: Vec::new(),
            blases: Slab::new(),
            tlases: Slab::new(),
            rtv,
            dsv,
            view_inc,
            list: None,
            list4: None,
            standalone: None,
            pending: Vec::new(),
            fence,
            next_value: 1,
            signalled: 0,
            cur: FrameRes::default(),
            ended: None,
            in_flight: VecDeque::new(),
            up: None,
            up_pool: Vec::new(),
            views: None,
            views_pool: Vec::new(),
            copy_scratch: None,
            timers_on: false,
            timer_pool: Vec::new(),
            timestamp_hz: hz as f64,
            times: Vec::new(),
        })
    }

    /// Standalone mode: its own device (`RHI_DX12_VALIDATION` turns the
    /// debug layer on; `RHI_DX12_ADAPTER` prefers an adapter by name), and
    /// its own command list.
    pub fn standalone() -> rhi_dx12::Result<Self> {
        let ctx = Arc::new(Context::new(&Options {
            validation: sor_fast::env::var_os("RHI_DX12_VALIDATION").is_some(),
            prefer: std::env::var("RHI_DX12_ADAPTER").ok(),
        })?);
        let mut s = Self::new(ctx)?;
        // SAFETY: valid device; the new list starts open, so close it.
        let (allocator, list) = unsafe {
            let a: ID3D12CommandAllocator = s
                .ctx
                .device
                .CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)
                .map_err(|e| rhi_dx12::Error::Dx("CreateCommandAllocator", e.to_string()))?;
            let l: ID3D12GraphicsCommandList = s
                .ctx
                .device
                .CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &a, None)
                .map_err(|e| rhi_dx12::Error::Dx("CreateCommandList", e.to_string()))?;
            l.Close().map_err(|e| rhi_dx12::Error::Dx("Close", e.to_string()))?;
            (a, l)
        };
        s.standalone = Some(Standalone { allocator, list });
        Ok(s)
    }

    pub fn context(&self) -> &Arc<Context> {
        &self.ctx
    }

    /// GPU timers on or off ([`RtGpu::timer`]; [`RtGpu::take_times`]
    /// answers only while on).
    pub fn set_timers(&mut self, on: bool) {
        self.timers_on = on && self.timestamp_hz > 0.0;
        self.times.clear();
    }

    /// Starts recording a frame into `list`, which the host has open (and
    /// executes on `ctx.queue` after [`RtDx12::end`]). Recycles what
    /// finished frames held.
    pub fn begin(&mut self, list: &ID3D12GraphicsCommandList) {
        assert!(self.list.is_none(), "rt_dx12: begin without end");
        if self.ended.is_some() {
            // The host did not call `submitted`: its list was executed
            // before this begin (the contract), so signal now.
            let _ = self.submitted();
        }
        self.retire(false);
        self.list4 = list.cast::<ID3D12GraphicsCommandList4>().ok();
        self.list = Some(list.clone());
        // Buffers decay to COMMON when the previous list finished.
        for b in self.buffers.iter_mut() {
            b.state = D3D12_RESOURCE_STATE_COMMON;
        }
        if self.timers_on {
            self.cur.timers = self.new_timers();
        }
        for p in std::mem::take(&mut self.pending) {
            match p {
                Pending::Buffer { dst, offset, src, src_offset, size } => {
                    if self.buffers.try_get(dst).is_some() {
                        self.copy_to_buffer(dst, offset, &src, src_offset, size);
                    }
                }
                Pending::Image { dst, layer, mip, src, src_offset, pitch } => {
                    if self.images.try_get(dst).is_some() {
                        self.copy_to_image(dst, layer, mip, &src, src_offset, pitch);
                    }
                }
            }
        }
    }

    /// Ends the frame: returns imported images to their host states and
    /// resolves timers. Returns the fence value the frame completes at
    /// (signalled by [`RtDx12::submitted`]).
    pub fn end(&mut self) -> u64 {
        let list = self.list.clone().expect("rt_dx12: end without begin");
        let mut bs = Vec::new();
        for img in self.images.iter_mut() {
            if let Some(home) = img.home {
                if img.state != home {
                    bs.push(transition(&img.raw, img.state, home));
                    img.state = home;
                }
            }
        }
        if let Some(t) = &mut self.cur.timers {
            if let Some((name, start)) = t.open.take() {
                // SAFETY: recording list, live heap, index in range.
                unsafe { list.EndQuery(&t.heap, D3D12_QUERY_TYPE_TIMESTAMP, t.next) };
                t.phases.push((name, start, t.next));
                t.next += 1;
            }
            if t.next > 0 {
                // SAFETY: recording list; queries 0..next were written this
                // frame; the read-back buffer holds TIMER_QUERIES u64s.
                unsafe { list.ResolveQueryData(&t.heap, D3D12_QUERY_TYPE_TIMESTAMP, 0, t.next, &t.readback.raw, 0) };
            }
        }
        if !bs.is_empty() {
            // SAFETY: recording list; the barriers name live resources.
            unsafe { list.ResourceBarrier(&bs) };
        }
        if let Some((c, _)) = self.up.take() {
            self.cur.uploads.push(c);
        }
        // The views' range stays open: the next frame writes on behind this
        // one's tables, and it is recycled with the frame that fills it (the
        // fence passes that one last). A range a frame held a whole one of
        // for a few hundred tables' views.
        let value = self.next_value;
        self.next_value += 1;
        self.ended = Some((value, std::mem::take(&mut self.cur)));
        self.list = None;
        self.list4 = None;
        value
    }

    /// Call after executing the ended frame's list on `ctx.queue`: signals
    /// the frame's fence value there.
    pub fn submitted(&mut self) -> rhi_dx12::Result<()> {
        let Some((value, res)) = self.ended.take() else { return Ok(()) };
        // SAFETY: live queue and fence.
        unsafe { self.ctx.queue.Signal(&self.fence, value) }.map_err(|e| rhi_dx12::Error::Dx("Signal", e.to_string()))?;
        self.signalled = value;
        self.in_flight.push_back((value, res));
        Ok(())
    }

    /// Instead of [`RtDx12::submitted`], when the host's own submit signals
    /// [`RtDx12::fence`] to the value [`RtDx12::end`] returned after the
    /// list (sor-gpu: `CommandEncoder::signal_dx12`). Call right after `end`.
    pub fn host_signals(&mut self) {
        let Some((value, res)) = self.ended.take() else { return };
        self.signalled = value;
        self.in_flight.push_back((value, res));
    }

    /// The backend's fence (frame `n` completes at value `n`).
    pub fn fence(&self) -> &ID3D12Fence {
        &self.fence
    }

    /// Wraps a host texture (colour or depth target, `size` big) for use
    /// in recording calls. Between frames it is in `state`; recording calls
    /// move it as needed and [`RtDx12::end`] puts it back. Views follow the
    /// resource's flags (a depth texture is sampled only if it is
    /// `R32_TYPELESS`).
    pub fn import_image(&mut self, resource: &ID3D12Resource, format: Format, size: [u32; 2], state: D3D12_RESOURCE_STATES) -> Image {
        // SAFETY: plain query on a live resource.
        let desc = unsafe { resource.GetDesc() };
        let can_srv = (desc.Flags & D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE).0 == 0;
        let (srv, uav, copy) = if format.is_depth() {
            (
                (can_srv && desc.Format == DXGI_FORMAT_R32_TYPELESS).then_some(DXGI_FORMAT_R32_FLOAT),
                None,
                DXGI_FORMAT_R32_TYPELESS,
            )
        } else {
            let f = dxgi(format);
            (can_srv.then_some(f), ((desc.Flags & D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS).0 != 0).then_some(f), f)
        };
        let mut img = Img {
            raw: resource.clone(),
            owned: None,
            format,
            size,
            layers: desc.DepthOrArraySize as u32,
            // Only the first level is used (as before mips were known here).
            mips: 1,
            state,
            home: Some(state),
            srv,
            uav,
            rtv: None,
            dsv: None,
            copy,
        };
        self.make_target_views(&mut img, desc.Flags);
        Image(self.images.insert(img))
    }

    /// For an outside library (DLSS Ray Reconstruction) recording into the
    /// open list between our commands: barriers after our last command move
    /// `reads` to NON_PIXEL_SHADER_RESOURCE and `writes` to
    /// UNORDERED_ACCESS; returns the list. The caller records right away
    /// and leaves the images in those states; our next command barriers
    /// from them and sets its own heaps, pipeline and root signature.
    pub fn external_commands(&mut self, reads: &[Image], writes: &[Image]) -> ID3D12GraphicsCommandList {
        let list = self.must_record("external_commands");
        let mut needs = Needs::default();
        for r in reads {
            needs.add(Key::Img(r.0), D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
        }
        for w in writes {
            needs.add(Key::Img(w.0), D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        }
        self.barriers(&list, &needs);
        list
    }

    /// The D3D12 resource of an image (ours or imported).
    pub fn raw_image(&self, image: Image) -> ID3D12Resource {
        self.images.get(image.0).raw.clone()
    }

    /// Keeps `thing` alive until the GPU has finished the frame being
    /// recorded (or the last ended one), then drops it.
    pub fn drop_when_done(&mut self, thing: Box<dyn Any>) {
        self.cur.garbage.push(thing);
    }

    /// Forgets an imported image (its views go once the GPU is done).
    pub fn release_image(&mut self, image: Image) {
        self.destroy_image(image);
    }

    /// Standalone: submits everything recorded so far and waits for it.
    /// Returns the debug layer's errors, if any.
    pub fn flush(&mut self) -> rhi_dx12::Result<()> {
        let Some(sa) = &self.standalone else { return Ok(()) };
        if self.list.is_none() {
            return Ok(());
        }
        let list = sa.list.clone();
        self.end();
        // SAFETY: the list was recorded since `open_standalone`.
        unsafe { list.Close() }.map_err(|e| rhi_dx12::Error::Dx("Close", e.to_string()))?;
        let cl: ID3D12CommandList = list.cast().map_err(|e| rhi_dx12::Error::Dx("cast", e.to_string()))?;
        // SAFETY: closed list on our queue.
        unsafe { self.ctx.queue.ExecuteCommandLists(&[Some(cl)]) };
        self.submitted()?;
        self.wait(self.signalled)?;
        self.retire(false);
        self.ctx.check_validation()
    }

    fn wait(&self, value: u64) -> rhi_dx12::Result<()> {
        // SAFETY: live fence; a null event makes the call block until the
        // value is reached.
        unsafe {
            if self.fence.GetCompletedValue() < value {
                self.fence.SetEventOnCompletion(value, HANDLE::default()).map_err(|e| rhi_dx12::Error::Dx("SetEventOnCompletion", e.to_string()))?;
            }
        }
        Ok(())
    }

    /// Frees what finished frames held (all of them with `all`, after a wait).
    fn retire(&mut self, all: bool) {
        // SAFETY: plain query on a live fence.
        let done = if all { u64::MAX } else { unsafe { self.fence.GetCompletedValue() } };
        while self.in_flight.front().is_some_and(|f| f.0 <= done) {
            let (_, mut res) = self.in_flight.pop_front().unwrap();
            if let Some(t) = res.timers.take() {
                self.read_timers(&t);
                self.timer_pool.push((t.heap, t.readback));
            }
            self.up_pool.append(&mut res.uploads);
            self.views_pool.append(&mut res.views);
            self.rtv.free.append(&mut res.rtv);
            self.dsv.free.append(&mut res.dsv);
            drop(res.garbage);
        }
    }

    /// Makes sure a list is recording: opens the standalone list if needed.
    /// False in host mode outside begin..end.
    fn recording(&mut self) -> bool {
        if self.list.is_some() {
            return true;
        }
        let Some(sa) = &self.standalone else { return false };
        let list = sa.list.clone();
        // SAFETY: the standalone list's last submission was waited for
        // (`flush` always waits), so the allocator is free to reset.
        unsafe {
            sa.allocator.Reset().expect("rt_dx12: CommandAllocator::Reset");
            list.Reset(&sa.allocator, None).expect("rt_dx12: CommandList::Reset");
        }
        self.begin(&list);
        true
    }

    fn must_record(&mut self, what: &str) -> ID3D12GraphicsCommandList {
        assert!(self.recording(), "rt_dx12: {what} outside begin..end");
        self.list.clone().unwrap()
    }

    // ------------------------------------------------------------ rings

    /// Copies `size` bytes (written by `fill`) into upload memory aligned to
    /// `align`; returns the resource, offset and GPU address.
    fn stage(&mut self, size: u64, align: u64, fill: impl FnOnce(&mut [u8])) -> (ID3D12Resource, u64, u64) {
        let size = size.max(4);
        if size > UPLOAD_CHUNK {
            let mut r = RawResource::buffer(&self.ctx, size, MemoryLocation::CpuToGpu, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_GENERIC_READ, "rt upload")
                .expect("rt_dx12: upload memory");
            fill(&mut r.mapped().unwrap()[..size as usize]);
            let out = (r.raw.clone(), 0, r.address());
            self.cur.garbage.push(Box::new(r));
            return out;
        }
        let fits = self.up.as_ref().is_some_and(|(_, at)| at.next_multiple_of(align) + size <= UPLOAD_CHUNK);
        if !fits {
            if let Some((c, _)) = self.up.take() {
                self.cur.uploads.push(c);
            }
            let c = match self.up_pool.pop() {
                Some(c) => c,
                None => RawResource::buffer(&self.ctx, UPLOAD_CHUNK, MemoryLocation::CpuToGpu, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_GENERIC_READ, "rt upload ring")
                    .expect("rt_dx12: upload memory"),
            };
            self.up = Some((c, 0));
        }
        let (c, at) = self.up.as_mut().unwrap();
        let off = at.next_multiple_of(align);
        fill(&mut c.mapped().unwrap()[off as usize..(off + size) as usize]);
        *at = off + size;
        (c.raw.clone(), off, c.address() + off)
    }

    /// A new range for at least `n` views: [`VIEW_CHUNK`] of them, or what
    /// the heap still has in a row.
    fn new_views(&self, n: u32) -> ViewRange {
        let mut len = VIEW_CHUNK;
        loop {
            match ViewRange::new(&self.ctx, len) {
                Ok(v) => return v,
                Err(_) if len / 2 >= n => len /= 2,
                Err(_) if len > n => len = n,
                Err(e) => {
                    let held: usize = self.in_flight.iter().map(|f| f.1.views.len()).sum();
                    panic!("rt_dx12: {n} shader-visible descriptors: {e} ({}; {} traced frames in flight hold {held} ranges, this one {})", self.ctx.view_heap_report(), self.in_flight.len(), self.cur.views.len());
                }
            }
        }
    }

    /// `n` contiguous shader-visible descriptors for this frame.
    fn table(&mut self, n: u32) -> (D3D12_CPU_DESCRIPTOR_HANDLE, D3D12_GPU_DESCRIPTOR_HANDLE) {
        assert!(n <= VIEW_CHUNK, "rt_dx12: a group with more than {VIEW_CHUNK} bindings");
        if !self.views.as_ref().is_some_and(|(v, used)| used + n <= v.len) {
            if let Some((v, _)) = self.views.take() {
                self.cur.views.push(v);
            }
            let v = match self.views_pool.iter().position(|v| v.len >= n) {
                Some(i) => self.views_pool.swap_remove(i),
                None => self.new_views(n),
            };
            self.views = Some((v, 0));
        }
        let (v, used) = self.views.as_mut().unwrap();
        let at = *used;
        *used += n;
        (v.cpu(at), v.gpu(at))
    }

    fn slot(&self, base: D3D12_CPU_DESCRIPTOR_HANDLE, i: u32) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        D3D12_CPU_DESCRIPTOR_HANDLE { ptr: base.ptr + (i * self.view_inc) as usize }
    }

    // ------------------------------------------------------------ states

    fn barriers(&mut self, list: &ID3D12GraphicsCommandList, needs: &Needs) {
        let mut bs = Vec::new();
        for &(key, want) in &needs.0 {
            let (raw, state) = match key {
                Key::Buf(i) => {
                    let b = self.buffers.get_mut(i);
                    (&b.res.raw, &mut b.state)
                }
                Key::Img(i) => {
                    let m = self.images.get_mut(i);
                    (&m.raw, &mut m.state)
                }
            };
            if *state == want {
                if want == D3D12_RESOURCE_STATE_UNORDERED_ACCESS {
                    bs.push(uav_barrier(raw));
                }
                continue;
            }
            if state.0 != 0 && !is_write(*state) && !is_write(want) && (state.0 & want.0) == want.0 {
                // Already in a read state that covers this one.
                continue;
            }
            bs.push(transition(raw, *state, want));
            *state = want;
        }
        if !bs.is_empty() {
            // SAFETY: recording list; the barriers name live resources.
            unsafe { list.ResourceBarrier(&bs) };
        }
    }

    fn copy_to_buffer(&mut self, dst: u32, offset: u64, src: &ID3D12Resource, src_offset: u64, size: u64) {
        let list = self.list.clone().unwrap();
        let mut n = Needs::default();
        n.add(Key::Buf(dst), D3D12_RESOURCE_STATE_COPY_DEST);
        self.barriers(&list, &n);
        // SAFETY: recording list; both buffers live and big enough.
        unsafe { list.CopyBufferRegion(&self.buffers.get(dst).res.raw, offset, src, src_offset, size) };
    }

    fn copy_to_image(&mut self, dst: u32, layer: u32, mip: u32, src: &ID3D12Resource, src_offset: u64, pitch: u32) {
        let list = self.list.clone().unwrap();
        let mut n = Needs::default();
        n.add(Key::Img(dst), D3D12_RESOURCE_STATE_COPY_DEST);
        self.barriers(&list, &n);
        let img = self.images.get(dst);
        // Subresources run through a layer's mips, then to the next layer.
        let d = subresource(&img.raw, layer * img.mips + mip);
        let s = footprint(src, src_offset, img.copy, img.size.map(|s| (s >> mip).max(1)), pitch);
        // SAFETY: recording list; both resources live; the footprint is
        // 512-aligned with a 256-aligned pitch and covers the layer.
        unsafe { list.CopyTextureRegion(&d, 0, 0, 0, &s, None) };
    }

    // ------------------------------------------------------------ binding

    fn bind_needs(&self, pipe: &Pipe, binds: &[Bind], needs: &mut Needs) {
        for b in binds {
            let Some(entry) = pipe.groups.iter().find(|g| g.0.group == b.group).and_then(|g| g.0.entry(b.binding)) else {
                // Not used by the shader (like wgpu, extra binds are fine).
                continue;
            };
            let state = match (entry.kind, b.res) {
                (BindKind::Uniform, Res::Uniform { buffer, .. }) => Some((Key::Buf(buffer.0), D3D12_RESOURCE_STATE_VERTEX_AND_CONSTANT_BUFFER)),
                (BindKind::StorageRead, Res::Storage(buffer)) => Some((Key::Buf(buffer.0), SHADER_READ)),
                (BindKind::StorageReadWrite, Res::Storage(buffer)) => Some((Key::Buf(buffer.0), D3D12_RESOURCE_STATE_UNORDERED_ACCESS)),
                (BindKind::Texture { .. }, Res::Texture(image)) => Some((Key::Img(image.0), SHADER_READ)),
                (BindKind::StorageTexture { .. }, Res::StorageImage(image)) => Some((Key::Img(image.0), D3D12_RESOURCE_STATE_UNORDERED_ACCESS)),
                (BindKind::Sampler { .. }, Res::Sampler(_)) | (BindKind::AccelerationStructure, Res::Tlas(_)) => None,
                (k, r) => panic!("rt_dx12: {}: @group({}) @binding({}) is {k:?} in the shader, bound to {r:?}", pipe.label, b.group, b.binding),
            };
            if let Some((k, s)) = state {
                needs.add(k, s);
            }
        }
    }

    /// Writes the pipeline's tables for `binds`; returns (root parameter,
    /// table) pairs.
    fn write_tables(&mut self, pipe: usize, binds: &[Bind]) -> Vec<(u32, D3D12_GPU_DESCRIPTOR_HANDLE)> {
        // Borrowed out of the pipeline while the tables are written (no
        // per-call clone of the layouts); put back below.
        let groups = std::mem::take(&mut self.pipes[pipe].groups);
        let label = std::mem::take(&mut self.pipes[pipe].label);
        let out = groups.iter().map(|(g, param)| (*param, self.write_group(&label, g, binds))).collect();
        self.pipes[pipe].groups = groups;
        self.pipes[pipe].label = label;
        out
    }

    /// Writes one group's table for `binds` (its views, and the sampler
    /// ids buffer in its last slot); returns the table.
    fn write_group(&mut self, label: &str, g: &GroupLayout, binds: &[Bind]) -> D3D12_GPU_DESCRIPTOR_HANDLE {
        let (cpu, gpu) = self.table(g.table_len);
        let mut sampler_ids = [0u32; 64];
        let mut sampler_vec = Vec::new();
        let ids: &mut [u32] = if g.sampler_slots as usize <= sampler_ids.len() {
            &mut sampler_ids[..g.sampler_slots as usize]
        } else {
            sampler_vec.resize(g.sampler_slots as usize, 0);
            &mut sampler_vec
        };
        for e in &g.entries {
            let b = binds
                .iter()
                .find(|b| b.group == g.group && b.binding == e.binding)
                .unwrap_or_else(|| panic!("rt_dx12: {label}: nothing bound at @group({}) @binding({})", g.group, e.binding));
            if let Res::Sampler(s) = b.res {
                ids[e.binding as usize] = self.samplers[s.0 as usize].index;
                continue;
            }
            self.write_view(label, e.kind, b.res, self.slot(cpu, e.offset));
        }
        if g.sampler_slots > 0 {
            let n = ids.len() * 4;
            let ids: &[u32] = ids;
            let (res, off, _) = self.stage(n as u64, 256, |m| {
                for (i, v) in ids.iter().enumerate() {
                    m[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
                }
            });
            let d = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_UNKNOWN,
                ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Buffer: D3D12_BUFFER_SRV {
                        FirstElement: off / 4,
                        NumElements: g.sampler_slots,
                        StructureByteStride: 4,
                        Flags: D3D12_BUFFER_SRV_FLAG_NONE,
                    },
                },
            };
            // SAFETY: live upload buffer (kept with this frame), slot in
            // this frame's table.
            unsafe { self.ctx.device.CreateShaderResourceView(&res, Some(&d), self.slot(cpu, g.table_len - 1)) };
        }
        gpu
    }

    fn write_view(&self, label: &str, kind: BindKind, res: Res, dst: D3D12_CPU_DESCRIPTOR_HANDLE) {
        let dev = &self.ctx.device;
        match (kind, res) {
            (BindKind::Uniform, Res::Uniform { buffer, offset, size }) => {
                let b = self.buffers.get(buffer.0);
                assert!(offset % 256 == 0, "rt_dx12: {label}: uniform offset {offset} is not 256-aligned");
                let size = size.next_multiple_of(256).min(b.res.size - offset);
                let d = D3D12_CONSTANT_BUFFER_VIEW_DESC { BufferLocation: b.res.address() + offset, SizeInBytes: size as u32 };
                // SAFETY: live buffer; the view stays inside it.
                unsafe { dev.CreateConstantBufferView(Some(&d), dst) };
            }
            (BindKind::StorageRead, Res::Storage(buffer)) => {
                let b = self.buffers.get(buffer.0);
                let d = D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: DXGI_FORMAT_R32_TYPELESS,
                    ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                        Buffer: D3D12_BUFFER_SRV {
                            FirstElement: 0,
                            NumElements: (b.size.div_ceil(4)) as u32,
                            StructureByteStride: 0,
                            Flags: D3D12_BUFFER_SRV_FLAG_RAW,
                        },
                    },
                };
                // SAFETY: live buffer; raw view inside it.
                unsafe { dev.CreateShaderResourceView(&b.res.raw, Some(&d), dst) };
            }
            (BindKind::StorageReadWrite, Res::Storage(buffer)) => {
                let b = self.buffers.get(buffer.0);
                let d = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                    Format: DXGI_FORMAT_R32_TYPELESS,
                    ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
                    Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                        Buffer: D3D12_BUFFER_UAV {
                            FirstElement: 0,
                            NumElements: (b.size.div_ceil(4)) as u32,
                            StructureByteStride: 0,
                            CounterOffsetInBytes: 0,
                            Flags: D3D12_BUFFER_UAV_FLAG_RAW,
                        },
                    },
                };
                // SAFETY: live buffer made with unordered access (storage).
                unsafe { dev.CreateUnorderedAccessView(&b.res.raw, None, Some(&d), dst) };
            }
            (BindKind::Texture { array, .. }, Res::Texture(image)) => {
                let m = self.images.get(image.0);
                let format = m.srv.unwrap_or_else(|| panic!("rt_dx12: {label}: image {} is not sampled", image.0));
                let d = D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: format,
                    ViewDimension: if array { D3D12_SRV_DIMENSION_TEXTURE2DARRAY } else { D3D12_SRV_DIMENSION_TEXTURE2D },
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: if array {
                        D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                            Texture2DArray: D3D12_TEX2D_ARRAY_SRV {
                                MostDetailedMip: 0,
                                MipLevels: m.mips,
                                FirstArraySlice: 0,
                                ArraySize: m.layers,
                                PlaneSlice: 0,
                                ResourceMinLODClamp: 0.0,
                            },
                        }
                    } else {
                        D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                            Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: 0, MipLevels: m.mips, PlaneSlice: 0, ResourceMinLODClamp: 0.0 },
                        }
                    },
                };
                // SAFETY: live image; the view matches its format and layers.
                unsafe { dev.CreateShaderResourceView(&m.raw, Some(&d), dst) };
            }
            (BindKind::StorageTexture { array }, Res::StorageImage(image)) => {
                let m = self.images.get(image.0);
                let format = m.uav.unwrap_or_else(|| panic!("rt_dx12: {label}: image {} is not a storage image", image.0));
                let d = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                    Format: format,
                    ViewDimension: if array { D3D12_UAV_DIMENSION_TEXTURE2DARRAY } else { D3D12_UAV_DIMENSION_TEXTURE2D },
                    Anonymous: if array {
                        D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                            Texture2DArray: D3D12_TEX2D_ARRAY_UAV { MipSlice: 0, FirstArraySlice: 0, ArraySize: m.layers, PlaneSlice: 0 },
                        }
                    } else {
                        D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 } }
                    },
                };
                // SAFETY: live image made with unordered access.
                unsafe { dev.CreateUnorderedAccessView(&m.raw, None, Some(&d), dst) };
            }
            (BindKind::AccelerationStructure, Res::Tlas(t)) => {
                dxr::tlas_srv(dev, self.tlases.get(t.0).buf.address(), dst);
            }
            (k, r) => panic!("rt_dx12: {label}: a {k:?} binding bound to {r:?}"),
        }
    }

    /// Binds heaps, pipeline, root signature, sampler heap and tables.
    fn bind_pipeline(&self, list: &ID3D12GraphicsCommandList, pipe: usize, tables: &[(u32, D3D12_GPU_DESCRIPTOR_HANDLE)]) {
        let p = &self.pipes[pipe];
        // SAFETY: recording list; heaps, pipeline, root signature and the
        // tables (in the bound heap) are live.
        unsafe {
            list.SetDescriptorHeaps(&self.ctx.shader_heaps());
            list.SetPipelineState(&p.pso);
            if p.compute {
                list.SetComputeRootSignature(&p.root);
                if let Some(s) = p.sampler_param {
                    list.SetComputeRootDescriptorTable(s, dxr::sampler_heap_start(&self.ctx));
                }
                for &(param, t) in tables {
                    list.SetComputeRootDescriptorTable(param, t);
                }
            } else {
                list.SetGraphicsRootSignature(&p.root);
                list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                if let Some(s) = p.sampler_param {
                    list.SetGraphicsRootDescriptorTable(s, dxr::sampler_heap_start(&self.ctx));
                }
                for &(param, t) in tables {
                    list.SetGraphicsRootDescriptorTable(param, t);
                }
            }
        }
    }

    fn make_target_views(&mut self, img: &mut Img, flags: D3D12_RESOURCE_FLAGS) {
        if (flags & D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET).0 != 0 && !img.format.is_depth() {
            let s = self.rtv.alloc();
            let d = D3D12_RENDER_TARGET_VIEW_DESC {
                Format: dxgi(img.format),
                ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2D,
                Anonymous: D3D12_RENDER_TARGET_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_RTV { MipSlice: 0, PlaneSlice: 0 } },
            };
            // SAFETY: live resource, slot in our RTV heap, matching format.
            unsafe { self.ctx.device.CreateRenderTargetView(&img.raw, Some(&d), self.rtv.cpu(s)) };
            img.rtv = Some(s);
        }
        if (flags & D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL).0 != 0 && img.format.is_depth() {
            let s = self.dsv.alloc();
            let d = D3D12_DEPTH_STENCIL_VIEW_DESC {
                Format: DXGI_FORMAT_D32_FLOAT,
                ViewDimension: D3D12_DSV_DIMENSION_TEXTURE2D,
                Flags: D3D12_DSV_FLAG_NONE,
                Anonymous: D3D12_DEPTH_STENCIL_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_DSV { MipSlice: 0 } },
            };
            // SAFETY: live resource, slot in our DSV heap; D32 on a D32 or
            // R32_TYPELESS resource.
            unsafe { self.ctx.device.CreateDepthStencilView(&img.raw, Some(&d), self.dsv.cpu(s)) };
            img.dsv = Some(s);
        }
    }

    fn dxr(&self) -> &ID3D12Device5 {
        self.dxr.as_ref().expect("rt_dx12: ray tracing used on a device without DXR 1.1 (check ray_tracing())")
    }

    // ------------------------------------------------------------ timers

    fn new_timers(&mut self) -> Option<Timers> {
        let (heap, readback) = match self.timer_pool.pop() {
            Some(t) => t,
            None => {
                let d = D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: TIMER_QUERIES, NodeMask: 0 };
                let mut heap: Option<ID3D12QueryHeap> = None;
                // SAFETY: valid device and description.
                unsafe { self.ctx.device.CreateQueryHeap(&d, &mut heap) }.ok()?;
                let rb = RawResource::buffer(
                    &self.ctx,
                    TIMER_QUERIES as u64 * 8,
                    MemoryLocation::GpuToCpu,
                    D3D12_RESOURCE_FLAG_NONE,
                    D3D12_RESOURCE_STATE_COPY_DEST,
                    "rt timers",
                )
                .ok()?;
                (heap?, rb)
            }
        };
        Some(Timers { heap, readback, phases: Vec::new(), open: None, next: 0 })
    }

    fn read_timers(&mut self, t: &Timers) {
        let Some(data) = t.readback.read() else { return };
        let tick = |i: u32| u64::from_le_bytes(data[i as usize * 8..i as usize * 8 + 8].try_into().unwrap());
        if let Some(f) = rt_log() {
            // `SOR_GPU_LOG`: this frame's start on the GPU's clock (ms, as in
            // sor-render's gpu log) and its phases.
            use std::io::Write;
            let ms = |t: u64| t as f64 * 1000.0 / self.timestamp_hz;
            if let Some(&(_, first, _)) = t.phases.first() {
                let steps: Vec<String> = t.phases.iter().map(|&(n, a, b)| format!("{n}={:.2}", ms(tick(b).saturating_sub(tick(a))))).collect();
                let mut f = f.lock().unwrap_or_else(|e| e.into_inner());
                let _ = writeln!(f.1, "{:.3},{}", ms(tick(first)), steps.join(";"));
                f.0 += 1;
                if f.0 % 120 == 0 {
                    let _ = f.1.flush();
                }
            }
        }
        for &(name, a, b) in &t.phases {
            let ms = tick(b).saturating_sub(tick(a)) as f64 * 1000.0 / self.timestamp_hz;
            match self.times.iter_mut().find(|e| e.0 == name) {
                Some(e) => {
                    e.1 += ms;
                    e.2 += 1;
                }
                None => self.times.push((name, ms, 1)),
            }
        }
    }

    fn query(&mut self) -> Option<(ID3D12GraphicsCommandList, u32)> {
        let list = self.list.clone()?;
        let t = self.cur.timers.as_mut()?;
        if t.next >= TIMER_QUERIES {
            return None;
        }
        // SAFETY: recording list, live heap, index in range.
        unsafe { list.EndQuery(&t.heap, D3D12_QUERY_TYPE_TIMESTAMP, t.next) };
        t.next += 1;
        Some((list, t.next - 1))
    }

    fn close_phase(&mut self) {
        let Some(open) = self.cur.timers.as_mut().and_then(|t| t.open.take()) else { return };
        if let Some((_, end)) = self.query() {
            self.cur.timers.as_mut().unwrap().phases.push((open.0, open.1, end));
        }
    }
}

impl Drop for RtDx12 {
    fn drop(&mut self) {
        if self.list.is_some() && self.standalone.is_some() {
            let _ = self.flush();
        }
        let _ = self.submitted();
        let _ = self.wait(self.signalled);
        self.retire(true);
    }
}

impl RtGpu for RtDx12 {
    fn ray_tracing(&self) -> bool {
        self.dxr.is_some()
    }

    fn backend_name(&self) -> &'static str {
        "d3d12"
    }

    fn create_buffer(&mut self, label: &str, size: u64, usage: BufferUsage) -> Buffer {
        let flags = if usage.storage { D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS } else { D3D12_RESOURCE_FLAG_NONE };
        let res = RawResource::buffer(&self.ctx, size, MemoryLocation::GpuOnly, flags, D3D12_RESOURCE_STATE_COMMON, label)
            .unwrap_or_else(|e| panic!("rt_dx12: buffer {label}: {e}"));
        Buffer(self.buffers.insert(Buf { res, size, state: D3D12_RESOURCE_STATE_COMMON }))
    }

    fn buffer_size(&self, buffer: Buffer) -> u64 {
        self.buffers.get(buffer.0).size
    }

    fn write_buffer(&mut self, buffer: Buffer, offset: u64, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        let size = self.buffers.get(buffer.0).size;
        assert!(offset + data.len() as u64 <= size, "rt_dx12: write past the end of a buffer");
        let (src, src_offset, _) = self.stage(data.len() as u64, 16, |m| m[..data.len()].copy_from_slice(data));
        if self.recording() {
            self.copy_to_buffer(buffer.0, offset, &src, src_offset, data.len() as u64);
        } else {
            self.pending.push(Pending::Buffer { dst: buffer.0, offset, src, src_offset, size: data.len() as u64 });
        }
    }

    fn copy_buffer(&mut self, src: Buffer, dst: Buffer, size: u64) -> bool {
        if !self.recording() {
            return false;
        }
        if size == 0 {
            return true;
        }
        assert!(size <= self.buffers.get(src.0).size && size <= self.buffers.get(dst.0).size, "rt_dx12: copy past the end of a buffer");
        let list = self.list.clone().unwrap();
        let mut n = Needs::default();
        n.add(Key::Buf(src.0), D3D12_RESOURCE_STATE_COPY_SOURCE);
        n.add(Key::Buf(dst.0), D3D12_RESOURCE_STATE_COPY_DEST);
        self.barriers(&list, &n);
        // SAFETY: recording list; both buffers live and big enough.
        unsafe { list.CopyBufferRegion(&self.buffers.get(dst.0).res.raw, 0, &self.buffers.get(src.0).res.raw, 0, size) };
        true
    }

    fn create_image_mips(&mut self, desc: &ImageDesc, mips: u32) -> Image {
        let u = desc.usage;
        let depth = desc.format.is_depth();
        assert!(!(depth && u.storage), "rt_dx12: {}: depth images cannot be storage images", desc.label);
        let mut flags = D3D12_RESOURCE_FLAG_NONE;
        if u.target {
            flags |= if depth { D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL } else { D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET };
        }
        if u.storage {
            flags |= D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
        }
        // Depth is R32_TYPELESS (D32 depth view, R32_FLOAT shader view), so
        // it can be both a target and sampled.
        let res_format = if depth { DXGI_FORMAT_R32_TYPELESS } else { dxgi(desc.format) };
        let rd = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Alignment: 0,
            Width: desc.width as u64,
            Height: desc.height,
            DepthOrArraySize: desc.layers.max(1) as u16,
            MipLevels: mips.max(1) as u16,
            Format: res_format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: flags,
        };
        let res = RawResource::texture(&self.ctx, &rd, D3D12_RESOURCE_STATE_COMMON, desc.label).unwrap_or_else(|e| panic!("rt_dx12: image {}: {e}", desc.label));
        let f = dxgi(desc.format);
        let mut img = Img {
            raw: res.raw.clone(),
            owned: Some(res),
            format: desc.format,
            size: [desc.width, desc.height],
            layers: desc.layers.max(1),
            mips: mips.max(1),
            state: D3D12_RESOURCE_STATE_COMMON,
            home: None,
            srv: if depth { Some(DXGI_FORMAT_R32_FLOAT) } else { Some(f) },
            uav: u.storage.then_some(f),
            rtv: None,
            dsv: None,
            copy: if depth { DXGI_FORMAT_R32_TYPELESS } else { f },
        };
        self.make_target_views(&mut img, flags);
        Image(self.images.insert(img))
    }

    fn image_size(&self, image: Image) -> [u32; 2] {
        self.images.get(image.0).size
    }

    fn write_image_mip(&mut self, image: Image, layer: u32, mip: u32, data: &[u8]) {
        let (size, format, layers, mips) = {
            let m = self.images.get(image.0);
            (m.size.map(|s| (s >> mip).max(1)), m.format, m.layers, m.mips)
        };
        assert!(mip < mips, "rt_dx12: write_image mip {mip} of {mips}");
        assert!(layer < layers, "rt_dx12: write_image layer {layer} of {layers}");
        let row = (size[0] * format.bytes_per_texel()) as usize;
        assert_eq!(data.len(), row * size[1] as usize, "rt_dx12: write_image wants one whole layer");
        let pitch = row_pitch(size[0], format);
        let total = pitch as u64 * size[1] as u64;
        let (src, src_offset, _) = self.stage(total, D3D12_TEXTURE_DATA_PLACEMENT_ALIGNMENT as u64, |m| {
            for (y, r) in data.chunks_exact(row).enumerate() {
                let at = y * pitch as usize;
                m[at..at + row].copy_from_slice(r);
            }
        });
        if self.recording() {
            self.copy_to_image(image.0, layer, mip, &src, src_offset, pitch);
        } else {
            self.pending.push(Pending::Image { dst: image.0, layer, mip, src, src_offset, pitch });
        }
    }

    fn create_sampler(&mut self, linear: bool, repeat: bool) -> Sampler {
        let a = if repeat { D3D12_TEXTURE_ADDRESS_MODE_WRAP } else { D3D12_TEXTURE_ADDRESS_MODE_CLAMP };
        let desc = D3D12_SAMPLER_DESC {
            // As the Vulkan side's sampler: smooth between mips, sharp at a
            // grazing angle.
            Filter: if linear { D3D12_FILTER_ANISOTROPIC } else { D3D12_FILTER_MIN_MAG_MIP_POINT },
            AddressU: a,
            AddressV: a,
            AddressW: a,
            MipLODBias: 0.0,
            MaxAnisotropy: if linear { 16 } else { 1 },
            ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
            BorderColor: [0.0; 4],
            MinLOD: 0.0,
            MaxLOD: f32::MAX,
        };
        let s = DxSampler::from_desc(&self.ctx, &desc).expect("rt_dx12: sampler heap full");
        self.samplers.push(s);
        Sampler(self.samplers.len() as u32 - 1)
    }

    fn compute_pipeline(&mut self, label: &str, wgsl: &str, entry: &str) -> Pipeline {
        self.try_compute_pipeline(label, wgsl, entry).unwrap_or_else(|e| panic!("rt_dx12: {label}: {e}"))
    }

    fn try_compute_pipeline(&mut self, label: &str, wgsl: &str, entry: &str) -> Result<Pipeline, String> {
        // Parsing, reflection and DXIL: memoised, maybe done already by the
        // warm-up thread, and kept on disk (crate::pipe_memo).
        let minor = self.ctx.info.shader_model_minor;
        let p = crate::pipe_memo::dx::prepare(wgsl, &[(Stage::Compute, entry)], minor).map_err(|e| e.to_string())?;
        let groups = p.groups.clone();
        // The worker may have made the device objects too.
        let (pso, rl) = match crate::pipe_memo::dx::take_built(wgsl, entry, minor) {
            Some(b) => b,
            None => compute_pso(&self.ctx, &p).map_err(|e| e.to_string())?,
        };
        Ok(self.add_pipe(label, pso, rl, groups, true, 0, None))
    }

    fn raster_pipeline_writes(&mut self, d: &RasterDesc, writes: &[TargetWrite]) -> Pipeline {
        let label = d.label;
        assert_eq!(d.targets.len(), writes.len(), "rt_dx12: {label}: one write per target");
        let p = crate::pipe_memo::dx::prepare(d.wgsl, &[(Stage::Vertex, d.vs), (Stage::Fragment, d.fs)], self.ctx.info.shader_model_minor)
            .unwrap_or_else(|e| panic!("rt_dx12: {label}: {e}"));
        let groups = p.groups.clone();
        let rl = dxr::root_signature(&self.ctx, &groups, true).unwrap_or_else(|e| panic!("rt_dx12: {label}: {e}"));
        let (vs, fs) = (&p.code[0], &p.code[1]);
        let elements: Vec<D3D12_INPUT_ELEMENT_DESC> = if d.vertex_stride == 0 {
            Vec::new()
        } else {
            d.attributes
                .iter()
                .map(|a| D3D12_INPUT_ELEMENT_DESC {
                    // naga names vertex inputs LOC<location>.
                    SemanticName: PCSTR(c"LOC".as_ptr() as *const u8),
                    SemanticIndex: a.location,
                    Format: vertex_format(a.format),
                    InputSlot: 0,
                    AlignedByteOffset: a.offset,
                    InputSlotClass: D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA,
                    InstanceDataStepRate: 0,
                })
                .collect()
        };
        let mut blend = D3D12_BLEND_DESC { AlphaToCoverageEnable: false.into(), IndependentBlendEnable: true.into(), ..Default::default() };
        let mut rtv_formats = [DXGI_FORMAT_UNKNOWN; 8];
        assert!(d.targets.len() <= 8, "rt_dx12: {label}: more than 8 colour targets");
        for (i, (t, w)) in d.targets.iter().zip(writes).enumerate() {
            let rt = &mut blend.RenderTarget[i];
            let over = *w == TargetWrite::Blend;
            rt.BlendEnable = over.into();
            rt.LogicOp = D3D12_LOGIC_OP_NOOP;
            (rt.SrcBlend, rt.DestBlend) = if over { (D3D12_BLEND_SRC_ALPHA, D3D12_BLEND_INV_SRC_ALPHA) } else { (D3D12_BLEND_ONE, D3D12_BLEND_ZERO) };
            rt.BlendOp = D3D12_BLEND_OP_ADD;
            rt.SrcBlendAlpha = D3D12_BLEND_ONE;
            rt.DestBlendAlpha = if over { D3D12_BLEND_INV_SRC_ALPHA } else { D3D12_BLEND_ZERO };
            rt.BlendOpAlpha = D3D12_BLEND_OP_ADD;
            rt.RenderTargetWriteMask = match w {
                TargetWrite::All | TargetWrite::Blend => D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
                TargetWrite::Rgb => (D3D12_COLOR_WRITE_ENABLE_RED.0 | D3D12_COLOR_WRITE_ENABLE_GREEN.0 | D3D12_COLOR_WRITE_ENABLE_BLUE.0) as u8,
                TargetWrite::Keep => 0,
            };
            rtv_formats[i] = dxgi(t.format);
        }
        let raster = D3D12_RASTERIZER_DESC {
            FillMode: D3D12_FILL_MODE_SOLID,
            CullMode: D3D12_CULL_MODE_NONE,
            FrontCounterClockwise: true.into(),
            DepthBias: 0,
            DepthBiasClamp: 0.0,
            SlopeScaledDepthBias: 0.0,
            DepthClipEnable: true.into(),
            MultisampleEnable: false.into(),
            AntialiasedLineEnable: false.into(),
            ForcedSampleCount: 0,
            ConservativeRaster: D3D12_CONSERVATIVE_RASTERIZATION_MODE_OFF,
        };
        let depth = match d.depth {
            Some(z) => {
                assert!(z.format.is_depth(), "rt_dx12: {label}: depth format {:?}", z.format);
                D3D12_DEPTH_STENCIL_DESC {
                    DepthEnable: true.into(),
                    DepthWriteMask: if z.write { D3D12_DEPTH_WRITE_MASK_ALL } else { D3D12_DEPTH_WRITE_MASK_ZERO },
                    DepthFunc: compare(z.compare),
                    ..Default::default()
                }
            }
            None => D3D12_DEPTH_STENCIL_DESC::default(),
        };
        let mut desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::ManuallyDrop::new(Some(rl.root.clone())),
            VS: D3D12_SHADER_BYTECODE { pShaderBytecode: vs.as_ptr() as *const _, BytecodeLength: vs.len() },
            PS: D3D12_SHADER_BYTECODE { pShaderBytecode: fs.as_ptr() as *const _, BytecodeLength: fs.len() },
            BlendState: blend,
            SampleMask: u32::MAX,
            RasterizerState: raster,
            DepthStencilState: depth,
            InputLayout: D3D12_INPUT_LAYOUT_DESC {
                pInputElementDescs: if elements.is_empty() { std::ptr::null() } else { elements.as_ptr() },
                NumElements: elements.len() as u32,
            },
            PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
            NumRenderTargets: d.targets.len() as u32,
            RTVFormats: rtv_formats,
            DSVFormat: if d.depth.is_some() { DXGI_FORMAT_D32_FLOAT } else { DXGI_FORMAT_UNKNOWN },
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        // SAFETY: every struct, array and bytecode above lives through the call.
        let pso: rhi_dx12::windows::core::Result<ID3D12PipelineState> = unsafe { rhi_dx12::pso_cache::graphics(&self.ctx.device, &mut desc) };
        drop(std::mem::ManuallyDrop::into_inner(desc.pRootSignature));
        let pso = pso.unwrap_or_else(|e| panic!("rt_dx12: {label}: CreateGraphicsPipelineState: {e}"));
        self.add_pipe(label, pso, rl, groups, false, d.vertex_stride, d.depth)
    }

    fn warm_pipelines(&mut self, jobs: Vec<(String, Vec<crate::pipe_memo::WarmEntry>)>) {
        crate::pipe_memo::dx::warm(jobs, self.ctx.info.shader_model_minor, Arc::clone(&self.ctx));
    }

    fn pipelines_ready(&mut self, jobs: &[(String, Vec<crate::pipe_memo::WarmEntry>)]) -> bool {
        crate::pipe_memo::dx::ready(jobs, self.ctx.info.shader_model_minor)
    }

    fn create_blas(&mut self, desc: &BlasDesc) -> Blas {
        let geometry = dxr::triangles(0, 12, desc.vertex_count, 0, desc.index_count, desc.opaque);
        let inputs = dxr::blas_inputs(&geometry, blas_flags(desc));
        let info = dxr::prebuild(self.dxr(), &inputs);
        let buf = dxr::as_buffer(&self.ctx, info.ResultDataMaxSizeInBytes, "rt blas").expect("rt_dx12: BLAS memory");
        let scratch = dxr::scratch_buffer(&self.ctx, info.ScratchDataSizeInBytes.max(info.UpdateScratchDataSizeInBytes), "rt blas scratch").expect("rt_dx12: BLAS scratch memory");
        Blas(self.blases.insert(BlasRec { buf, scratch, desc: *desc, joined: Vec::new() }))
    }

    fn create_joined_blas(&mut self, parts: &[BlasDesc]) -> Blas {
        let geometries: Vec<_> = parts.iter().map(|d| dxr::triangles(0, 12, d.vertex_count, 0, d.index_count, d.opaque)).collect();
        let inputs = dxr::blas_inputs_of(&geometries, joined_flags(parts));
        let info = dxr::prebuild(self.dxr(), &inputs);
        let buf = dxr::as_buffer(&self.ctx, info.ResultDataMaxSizeInBytes, "rt joined blas").expect("rt_dx12: BLAS memory");
        let scratch = dxr::scratch_buffer(&self.ctx, info.ScratchDataSizeInBytes.max(info.UpdateScratchDataSizeInBytes), "rt joined blas scratch").expect("rt_dx12: BLAS scratch memory");
        Blas(self.blases.insert(BlasRec { buf, scratch, desc: parts[0], joined: parts.to_vec() }))
    }

    fn build_joined_blas(&mut self, blas: Blas, parts: &[BlasBuild]) {
        let list = self.must_record("build_joined_blas");
        let list4 = self.list4.clone().expect("rt_dx12: the command list is not an ID3D12GraphicsCommandList4 (no DXR)");
        let mut needs = Needs::default();
        for b in parts {
            needs.add(Key::Buf(b.vertices.0), SHADER_READ);
            needs.add(Key::Buf(b.indices.0), SHADER_READ);
        }
        self.barriers(&list, &needs);
        // The TLAS build after it waits for it (`build_acceleration_structures`
        // starts with a barrier).
        self.record_blas(&list4, blas, parts);
    }

    fn create_tlas(&mut self, max_instances: u32) -> Tlas {
        let inputs = dxr::tlas_inputs(0, max_instances.max(1), dxr::build_flags(false));
        let info = dxr::prebuild(self.dxr(), &inputs);
        let buf = dxr::as_buffer(&self.ctx, info.ResultDataMaxSizeInBytes, "rt tlas").expect("rt_dx12: TLAS memory");
        let scratch = dxr::scratch_buffer(&self.ctx, info.ScratchDataSizeInBytes, "rt tlas scratch").expect("rt_dx12: TLAS scratch memory");
        Tlas(self.tlases.insert(TlasRec { buf, scratch, max: max_instances }))
    }

    fn destroy_buffer(&mut self, buffer: Buffer) {
        let b = self.buffers.remove(buffer.0);
        self.cur.garbage.push(Box::new(b.res));
    }

    fn destroy_image(&mut self, image: Image) {
        // An imported image goes back to its host state first.
        if let Some(home) = self.images.get(image.0).home {
            let state = self.images.get(image.0).state;
            if state != home {
                let list = self.list.clone().expect("rt_dx12: an imported image left its state outside a frame");
                let b = transition(&self.images.get(image.0).raw, state, home);
                // SAFETY: recording list, live resource.
                unsafe { list.ResourceBarrier(&[b]) };
            }
        }
        let img = self.images.remove(image.0);
        self.cur.rtv.extend(img.rtv);
        self.cur.dsv.extend(img.dsv);
        self.cur.garbage.push(Box::new(img.raw));
        if let Some(o) = img.owned {
            self.cur.garbage.push(Box::new(o));
        }
    }

    fn destroy_blas(&mut self, blas: Blas) {
        let b = self.blases.remove(blas.0);
        self.cur.garbage.push(Box::new(b.buf));
        self.cur.garbage.push(Box::new(b.scratch));
    }

    fn destroy_tlas(&mut self, tlas: Tlas) {
        let t = self.tlases.remove(tlas.0);
        self.cur.garbage.push(Box::new(t.buf));
        self.cur.garbage.push(Box::new(t.scratch));
    }

    fn build_acceleration_structures(&mut self, blas: &[BlasBuild], tlas: Tlas, instances: &[TlasInstance]) {
        let list = self.must_record("build_acceleration_structures");
        let list4 = self.list4.clone().expect("rt_dx12: the command list is not an ID3D12GraphicsCommandList4 (no DXR)");
        let max = self.tlases.get(tlas.0).max;
        assert!(instances.len() as u32 <= max, "rt_dx12: {} instances in a TLAS made for {max}", instances.len());
        let mut needs = Needs::default();
        for b in blas {
            needs.add(Key::Buf(b.vertices.0), SHADER_READ);
            needs.add(Key::Buf(b.indices.0), SHADER_READ);
        }
        self.barriers(&list, &needs);
        // Earlier ray queries and builds that read or wrote these
        // structures finish first.
        dxr::uav_barrier(&list, None);
        for parts in blas.chunk_by(|a, b| a.blas == b.blas) {
            self.record_blas(&list4, parts[0].blas, parts);
        }
        if !blas.is_empty() {
            dxr::uav_barrier(&list, None);
        }
        let descs: Vec<InstanceDesc> = instances
            .iter()
            .map(|i| {
                let mut d = InstanceDesc::new(i.transform, i.custom_index, i.mask, self.blases.get(i.blas.0).buf.address());
                if i.cutout {
                    // D3D12_RAYTRACING_INSTANCE_FLAG_FORCE_NON_OPAQUE.
                    d.hit_group_flags |= 0x8 << 24;
                }
                d
            })
            .collect();
        let bytes = InstanceDesc::bytes(&descs);
        let (_, _, va) = self.stage(bytes.len() as u64, D3D12_RAYTRACING_INSTANCE_DESCS_BYTE_ALIGNMENT as u64, |m| m[..bytes.len()].copy_from_slice(bytes));
        let t = self.tlases.get(tlas.0);
        let inputs = dxr::tlas_inputs(if descs.is_empty() { 0 } else { va }, descs.len() as u32, dxr::build_flags(false));
        dxr::build(&list4, &inputs, t.buf.address(), t.scratch.address());
        dxr::uav_barrier(&list, None);
    }

    fn dispatch(&mut self, pipeline: Pipeline, binds: &[Bind], groups: [u32; 3]) {
        self.dispatch_together(&[(pipeline, binds, groups)]);
    }

    fn dispatch_together(&mut self, all: &[(Pipeline, &[Bind], [u32; 3])]) {
        let list = self.must_record("dispatch");
        // Every barrier first: none between them, so none waits for another.
        let mut needs = Needs::default();
        for &(pipeline, binds, _) in all {
            let pipe = &self.pipes[pipeline.0 as usize];
            assert!(pipe.compute, "rt_dx12: {} is not a compute pipeline", pipe.label);
            self.bind_needs(pipe, binds, &mut needs);
        }
        self.barriers(&list, &needs);
        for &(pipeline, binds, groups) in all {
            let pi = pipeline.0 as usize;
            let tables = self.write_tables(pi, binds);
            self.bind_pipeline(&list, pi, &tables);
            // SAFETY: recording list with a compute pipeline and its tables bound.
            unsafe { list.Dispatch(groups[0], groups[1], groups[2]) };
        }
    }

    fn render_steps(&mut self, colors: &[Attachment], depth: Option<DepthAttachment>, steps: &[(Pipeline, &[Draw])]) {
        let list = self.must_record("render");
        let Some(&(first, _)) = steps.first() else { return };
        let label = self.pipes[first.0 as usize].label.clone();
        let mut needs = Needs::default();
        for c in colors {
            needs.add(Key::Img(c.image.0), D3D12_RESOURCE_STATE_RENDER_TARGET);
        }
        // Depth is writable when any step writes it; a step that only tests
        // it may do so in that state too.
        let (mut tests, mut writes) = (false, false);
        for &(pipeline, draws) in steps {
            let p = &self.pipes[pipeline.0 as usize];
            assert!(!p.compute, "rt_dx12: {} is not a raster pipeline", p.label);
            tests |= p.depth.is_some();
            writes |= p.depth.is_some_and(|z| z.write);
            for d in draws {
                self.bind_needs(p, d.binds, &mut needs);
                if let (true, Some((b, _))) = (p.vertex_stride > 0, d.vertices) {
                    needs.add(Key::Buf(b.0), D3D12_RESOURCE_STATE_VERTEX_AND_CONSTANT_BUFFER);
                }
                if let Some((b, _)) = d.indices {
                    needs.add(Key::Buf(b.0), D3D12_RESOURCE_STATE_INDEX_BUFFER);
                }
            }
        }
        let depth = match (tests, depth) {
            (true, Some(d)) => {
                needs.add(Key::Img(d.image.0), if writes { D3D12_RESOURCE_STATE_DEPTH_WRITE } else { D3D12_RESOURCE_STATE_DEPTH_READ });
                Some(d)
            }
            (true, None) => panic!("rt_dx12: {label} tests depth but the pass has no depth attachment"),
            (false, _) => None,
        };
        self.barriers(&list, &needs);

        let rtvs: Vec<D3D12_CPU_DESCRIPTOR_HANDLE> = colors
            .iter()
            .map(|c| self.rtv.cpu(self.images.get(c.image.0).rtv.unwrap_or_else(|| panic!("rt_dx12: {label}: image {} is not a colour target", c.image.0))))
            .collect();
        let dsv = depth.map(|d| self.dsv.cpu(self.images.get(d.image.0).dsv.unwrap_or_else(|| panic!("rt_dx12: {label}: image {} is not a depth target", d.image.0))));
        let size = match (colors.first(), depth) {
            (Some(c), _) => self.images.get(c.image.0).size,
            (None, Some(d)) => self.images.get(d.image.0).size,
            (None, None) => panic!("rt_dx12: {label}: a render pass with no attachments"),
        };
        // SAFETY: recording list; the views are live and their images are
        // in the target states (barriers above).
        unsafe {
            list.OMSetRenderTargets(rtvs.len() as u32, if rtvs.is_empty() { None } else { Some(rtvs.as_ptr()) }, false, dsv.as_ref().map(|d| d as *const _));
            for (c, h) in colors.iter().zip(&rtvs) {
                if let Some(v) = c.clear {
                    list.ClearRenderTargetView(*h, &v, None);
                }
            }
            if let (Some(d), Some(h)) = (depth, dsv) {
                if let Some(z) = d.clear {
                    list.ClearDepthStencilView(h, D3D12_CLEAR_FLAG_DEPTH, z, 0, None);
                }
            }
            list.RSSetViewports(&[D3D12_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: size[0] as f32, Height: size[1] as f32, MinDepth: 0.0, MaxDepth: 1.0 }]);
            list.RSSetScissorRects(&[RECT { left: 0, top: 0, right: size[0] as i32, bottom: size[1] as i32 }]);
        }
        for &(pipeline, draws) in steps {
            let pi = pipeline.0 as usize;
            let (label, stride) = (self.pipes[pi].label.clone(), self.pipes[pi].vertex_stride);
            // Pipeline, heaps and root signature once; per draw only the groups
            // whose binds changed get a new table (most draws of a pass share
            // all but their per-object group). SOR_RT_DX12_TABLES=draw: every
            // group every draw (the old way).
            self.bind_pipeline(&list, pi, &[]);
            let groups = std::mem::take(&mut self.pipes[pi].groups);
            let mut last: Vec<Option<(usize, D3D12_GPU_DESCRIPTOR_HANDLE)>> = vec![None; groups.len()];
            let every = tables_every_draw();
            for (di, d) in draws.iter().enumerate() {
                for (gi, (g, param)) in groups.iter().enumerate() {
                    let same = !every
                        && last[gi].is_some_and(|(pd, _)| {
                            let mine = d.binds.iter().filter(|b| b.group == g.group);
                            let theirs = draws[pd].binds.iter().filter(|b| b.group == g.group);
                            mine.eq(theirs)
                        });
                    if same {
                        continue;
                    }
                    let t = self.write_group(&label, g, d.binds);
                    // SAFETY: recording list with this pipeline's root
                    // signature bound; the table is in the bound heap.
                    unsafe { list.SetGraphicsRootDescriptorTable(*param, t) };
                    last[gi] = Some((di, t));
                }
                // SAFETY: recording list with the raster pipeline, its tables
                // and targets bound; buffers live and in their states.
                unsafe {
                    if let (true, Some((b, off))) = (stride > 0, d.vertices) {
                        let buf = self.buffers.get(b.0);
                        list.IASetVertexBuffers(
                            0,
                            Some(&[D3D12_VERTEX_BUFFER_VIEW { BufferLocation: buf.res.address() + off, SizeInBytes: (buf.size - off) as u32, StrideInBytes: stride }]),
                        );
                    }
                    match d.indices {
                        Some((b, off)) => {
                            let buf = self.buffers.get(b.0);
                            list.IASetIndexBuffer(Some(&D3D12_INDEX_BUFFER_VIEW {
                                BufferLocation: buf.res.address() + off,
                                SizeInBytes: (buf.size - off) as u32,
                                Format: DXGI_FORMAT_R32_UINT,
                            }));
                            list.DrawIndexedInstanced(d.count, 1, 0, 0, 0);
                        }
                        None => list.DrawInstanced(d.count, 1, 0, 0),
                    }
                }
            }
            self.pipes[pi].groups = groups;
        }
    }

    fn copy_layers(&mut self, src: Image, dst: Image) {
        let list = self.must_record("copy_layers");
        let mut needs = Needs::default();
        needs.add(Key::Img(src.0), D3D12_RESOURCE_STATE_COPY_SOURCE);
        needs.add(Key::Img(dst.0), D3D12_RESOURCE_STATE_COPY_DEST);
        self.barriers(&list, &needs);
        let (s, d) = (self.images.get(src.0), self.images.get(dst.0));
        assert!(s.size == d.size && s.format == d.format && s.mips == d.mips && s.layers <= d.layers, "rt_dx12: copy_layers between unlike images");
        // Subresources run through a layer's mips, then to the next layer,
        // so with equal mips the numbers are the same in both.
        for i in 0..s.layers * s.mips {
            // SAFETY: recording list; both images are live, in the copy
            // states, and hold this subresource at the same size.
            unsafe { list.CopyTextureRegion(&subresource(&d.raw, i), 0, 0, 0, &subresource(&s.raw, i), None) };
        }
    }

    fn copy_image(&mut self, src: Image, dst: Image) {
        let list = self.must_record("copy_image");
        let (same, depth, ssize, dsize, layers, sfmt, dfmt, bpt) = {
            let (s, d) = (self.images.get(src.0), self.images.get(dst.0));
            assert!(s.format == d.format, "rt_dx12: copy_image between formats");
            (s.size == d.size && s.layers == d.layers, s.format.is_depth(), s.size, d.size, s.layers.min(d.layers), s.copy, d.copy, s.format.bytes_per_texel())
        };
        let mut needs = Needs::default();
        needs.add(Key::Img(src.0), D3D12_RESOURCE_STATE_COPY_SOURCE);
        needs.add(Key::Img(dst.0), D3D12_RESOURCE_STATE_COPY_DEST);
        self.barriers(&list, &needs);
        let (sraw, draw) = (self.images.get(src.0).raw.clone(), self.images.get(dst.0).raw.clone());
        if same {
            // SAFETY: recording list; same-sized images in the copy states.
            unsafe { list.CopyResource(&draw, &sraw) };
            return;
        }
        // Different sizes: the overlap (top-left), as Vulkan's copy does.
        let w = ssize[0].min(dsize[0]);
        let h = ssize[1].min(dsize[1]);
        if !depth {
            for l in 0..layers {
                let b = D3D12_BOX { left: 0, top: 0, front: 0, right: w, bottom: h, back: 1 };
                // SAFETY: recording list; images in the copy states, box
                // inside both.
                unsafe { list.CopyTextureRegion(&subresource(&draw, l), 0, 0, 0, &subresource(&sraw, l), Some(&b)) };
            }
            return;
        }
        // Depth: D3D12 copies only whole depth subresources, so through a
        // buffer: all of the source's rows in, the destination's rows out
        // (rows past the source's are left as they were in the buffer).
        let pitch = ((ssize[0].max(dsize[0]) * bpt) as u64).next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT as u64);
        let slice = (pitch * ssize[1].max(dsize[1]) as u64).next_multiple_of(D3D12_TEXTURE_DATA_PLACEMENT_ALIGNMENT as u64);
        let need = slice * layers as u64;
        if self.copy_scratch.as_ref().is_none_or(|b| b.size < need) {
            // The old buffer may still be in use: freed when this frame
            // retires (not `uploads`, which are reused as mapped upload chunks).
            if let Some(old) = self.copy_scratch.take() {
                self.cur.garbage.push(Box::new(old));
            }
            match RawResource::buffer(&self.ctx, need, MemoryLocation::GpuOnly, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COMMON, "rt copy_image rows") {
                Ok(b) => self.copy_scratch = Some(b),
                Err(e) => {
                    eprintln!("rt_dx12: copy_image rows: {e}");
                    return;
                }
            }
        }
        let buf = self.copy_scratch.as_ref().unwrap().raw.clone();
        // SAFETY: recording list; images in the copy states, the buffer
        // (COMMON, promoted to COPY_DEST by the first copy) holds `need`
        // bytes; the barriers name live resources.
        unsafe {
            for l in 0..layers {
                list.CopyTextureRegion(&footprint(&buf, l as u64 * slice, sfmt, ssize, pitch as u32), 0, 0, 0, &subresource(&sraw, l), None);
            }
            list.ResourceBarrier(&[transition(&buf, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
            for l in 0..layers {
                list.CopyTextureRegion(&subresource(&draw, l), 0, 0, 0, &footprint(&buf, l as u64 * slice, dfmt, dsize, pitch as u32), None);
            }
            list.ResourceBarrier(&[transition(&buf, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_COMMON)]);
        }
    }

    fn timer(&mut self, name: &'static str) {
        if !self.timers_on || self.list.is_none() {
            return;
        }
        self.close_phase();
        if let Some((_, start)) = self.query() {
            self.cur.timers.as_mut().unwrap().open = Some((name, start));
        }
    }

    fn end_timer(&mut self) {
        if self.timers_on && self.list.is_some() {
            self.close_phase();
        }
    }

    fn take_times(&mut self) -> Option<Vec<(&'static str, f32)>> {
        if !self.timers_on {
            return None;
        }
        let out = self.times.iter().map(|&(n, sum, k)| (n, (sum / k.max(1) as f64) as f32)).collect();
        self.times.clear();
        Some(out)
    }

    fn read_image(&mut self, image: Image) -> Option<Vec<u8>> {
        self.standalone.as_ref()?;
        let list = self.must_record("read_image");
        let mut needs = Needs::default();
        needs.add(Key::Img(image.0), D3D12_RESOURCE_STATE_COPY_SOURCE);
        self.barriers(&list, &needs);
        let (size, format, copy) = {
            let m = self.images.get(image.0);
            (m.size, m.format, m.copy)
        };
        let pitch = row_pitch(size[0], format);
        let rb = RawResource::buffer(
            &self.ctx,
            pitch as u64 * size[1] as u64,
            MemoryLocation::GpuToCpu,
            D3D12_RESOURCE_FLAG_NONE,
            D3D12_RESOURCE_STATE_COPY_DEST,
            "rt read-back",
        )
        .expect("rt_dx12: read-back memory");
        let d = footprint(&rb.raw, 0, copy, size, pitch);
        let s = subresource(&self.images.get(image.0).raw, 0);
        // SAFETY: recording list; the image is in COPY_SOURCE, the buffer
        // in COPY_DEST and big enough for layer 0 at `pitch`.
        unsafe { list.CopyTextureRegion(&d, 0, 0, 0, &s, None) };
        if let Err(e) = self.flush() {
            panic!("rt_dx12: {e}");
        }
        let data = rb.read()?;
        let row = (size[0] * format.bytes_per_texel()) as usize;
        Some((0..size[1] as usize).flat_map(|y| data[y * pitch as usize..y * pitch as usize + row].iter().copied()).collect())
    }
}

impl RtDx12 {
    /// Records the build or update of one BLAS: `parts` are its meshes, one
    /// unless it was made with `create_joined_blas`.
    fn record_blas(&self, list4: &ID3D12GraphicsCommandList4, blas: Blas, parts: &[BlasBuild]) {
        let rec = self.blases.get(blas.0);
        let (descs, flags) = if rec.joined.is_empty() { (std::slice::from_ref(&rec.desc), blas_flags(&rec.desc)) } else { (&rec.joined[..], joined_flags(&rec.joined)) };
        assert_eq!(descs.len(), parts.len(), "rt_dx12: a joined BLAS is built from the meshes it was made for");
        let geometries: Vec<_> = descs
            .iter()
            .zip(parts)
            .map(|(d, b)| {
                let v = self.buffers.get(b.vertices.0).res.address() + b.first_vertex as u64 * b.vertex_stride as u64;
                let i = self.buffers.get(b.indices.0).res.address() + b.first_index as u64 * 4;
                dxr::triangles(v, b.vertex_stride as u64, d.vertex_count, i, d.index_count, d.opaque)
            })
            .collect();
        let inputs = dxr::blas_inputs_of(&geometries, flags);
        let record = if parts[0].update { dxr::update } else { dxr::build };
        record(list4, &inputs, rec.buf.address(), rec.scratch.address());
    }

    #[allow(clippy::too_many_arguments)]
    fn add_pipe(
        &mut self,
        label: &str,
        pso: ID3D12PipelineState,
        rl: dxr::RootLayout,
        groups: Vec<GroupLayout>,
        compute: bool,
        vertex_stride: u32,
        depth: Option<DepthState>,
    ) -> Pipeline {
        let groups = groups
            .into_iter()
            .map(|g| {
                let param = rl.group_params.iter().find(|p| p.0 == g.group).expect("rt_dx12: a group without a table").1;
                (g, param)
            })
            .collect();
        self.pipes.push(Pipe {
            label: label.to_string(),
            pso,
            root: rl.root,
            compute,
            sampler_param: rl.sampler_param,
            groups,
            vertex_stride,
            depth,
        });
        Pipeline(self.pipes.len() as u32 - 1)
    }
}

/// `SOR_RT_DX12_TABLES=draw`: raster passes write every group's table for
/// every draw (the old way; same pictures, more CPU).
fn tables_every_draw() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RT_DX12_TABLES").is_ok_and(|v| v == "draw"))
}
