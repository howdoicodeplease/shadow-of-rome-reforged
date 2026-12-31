//! The device, its direct queue, a fence, the allocator and the heaps.

use crate::descriptors::Heaps;
use crate::{DeviceInfo, DxCtx, Error, Options, Result};
use std::sync::Mutex;
use windows::core::Interface;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};

/// A Win32 event for fence waits.
pub(crate) struct Event(pub HANDLE);
// SAFETY: an event handle can be waited on and signalled from any thread.
unsafe impl Send for Event {}
unsafe impl Sync for Event {}

impl Event {
    pub fn new() -> Result<Self> {
        // SAFETY: plain auto-reset event, no name.
        Ok(Event(unsafe { CreateEventW(None, false, false, None) }.ctx("CreateEventW")?))
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: our handle, closed once.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Waits on the CPU until `fence` reaches `value`.
pub(crate) fn wait_fence(fence: &ID3D12Fence, event: &Event, value: u64) -> Result<()> {
    // SAFETY: live fence and event.
    unsafe {
        if fence.GetCompletedValue() >= value {
            return Ok(());
        }
        fence.SetEventOnCompletion(value, event.0).ctx("SetEventOnCompletion")?;
        WaitForSingleObject(event.0, INFINITE);
    }
    Ok(())
}

/// The adapter, device and direct queue.
pub struct Context {
    pub adapter: Option<IDXGIAdapter1>,
    /// The DXGI factory that made the adapter, kept for a swapchain (None
    /// when the device is wgpu's, [`crate::shared`]).
    pub factory: Option<IDXGIFactory6>,
    pub device: ID3D12Device,
    pub queue: ID3D12CommandQueue,
    pub info: DeviceInfo,
    pub(crate) allocator: Mutex<Option<gpu_allocator::d3d12::Allocator>>,
    pub(crate) heaps: Heaps,
    /// For [`Context::submit_now`] and [`Context::wait_idle`].
    pub(crate) fence: ID3D12Fence,
    pub(crate) fence_value: Mutex<u64>,
    pub(crate) event: Event,
    /// One-shot recording: allocator and list, reused under the lock.
    pub(crate) oneshot: Mutex<(ID3D12CommandAllocator, ID3D12GraphicsCommandList)>,
    /// The debug layer's message queue (when [`Options::validation`] is on
    /// and the layer is installed).
    pub(crate) info_queue: Option<ID3D12InfoQueue>,
    /// Compile shaders the way wgpu's D3D12 backend does on this machine
    /// (same compiler, flags and dialect), so that a device shared with
    /// wgpu draws the same pixels as wgpu would ([`crate::shared`]).
    pub(crate) like_wgpu: bool,
}

// SAFETY: D3D12 devices and queues are free-threaded; everything this crate
// records from more than one thread sits behind a Mutex.
unsafe impl Send for Context {}
unsafe impl Sync for Context {}

fn adapter_name(desc: &DXGI_ADAPTER_DESC1) -> String {
    let n = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
    String::from_utf16_lossy(&desc.Description[..n])
}

/// Resources at least this big get their own heap (committed): placed in
/// the allocator's shared heaps they leave holes that keep whole heaps
/// alive after they are freed, and a 32 MB heap holds few of them.
pub(crate) const COMMITTED_MIN: u64 = 8 << 20;

/// `SOR_DX12_COMMITTED=0`: place big resources in shared heaps (old way).
pub(crate) fn committed_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| !std::env::var("SOR_DX12_COMMITTED").is_ok_and(|v| v == "0"))
}

/// `SOR_DX12_RESIDENCY=0`: leave big resources at normal residency priority.
fn residency_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| !std::env::var("SOR_DX12_RESIDENCY").is_ok_and(|v| v == "0"))
}

/// `SOR_DX12_FREE_SYNC=1`: big resources go on the thread that drops them
/// (old way).
fn free_sync() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_DX12_FREE_SYNC").is_ok_and(|v| v == "1"))
}

/// How long the free thread holds a resource before letting go of it: the
/// owner is still dropping its own reference (`raw`, dropped after
/// [`Context::free_resource`] returns), and only the last one costs time.
const FREE_AFTER: std::time::Duration = std::time::Duration::from_millis(20);

/// Hands a reference to a big resource to the free thread. Dropped here
/// when there is no such thread.
fn free_later(raw: ID3D12Resource) {
    type Item = (std::time::Instant, ID3D12Resource);
    static TX: std::sync::OnceLock<Option<Mutex<std::sync::mpsc::Sender<Item>>>> = std::sync::OnceLock::new();
    let tx = TX.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Item>();
        std::thread::Builder::new()
            .name("sor-dx12-free".into())
            .spawn(move || {
                for (at, raw) in rx {
                    std::thread::sleep(FREE_AFTER.saturating_sub(at.elapsed()));
                    drop(raw);
                }
            })
            .ok()
            .map(|_| Mutex::new(tx))
    });
    if let Some(tx) = tx {
        let _ = tx.lock().unwrap().send((std::time::Instant::now(), raw));
    }
}

impl Context {
    /// Frees a resource and its memory; the GPU must be done with it. A big
    /// one (its own heap, `wants_committed`) is let go on a thread of its
    /// own: giving a 4K target back to Windows held the render thread for
    /// 11-20 ms, about 11 s after every load (`drop_idle_targets`).
    pub(crate) fn free_resource(&self, r: gpu_allocator::d3d12::Resource) {
        // Only committed ones: a placed one must go before its heap does.
        if r.allocation.is_none() && !free_sync() {
            free_later(r.resource().clone());
        }
        if let Some(al) = self.allocator.lock().unwrap().as_mut() {
            let _ = al.free_resource(r);
        }
    }

    /// Whether a video-memory resource of this shape gets its own heap.
    pub(crate) fn wants_committed(&self, desc: &D3D12_RESOURCE_DESC, location: gpu_allocator::MemoryLocation) -> bool {
        location == gpu_allocator::MemoryLocation::GpuOnly && committed_on() && {
            // SAFETY: plain query on a live device.
            let info = unsafe { self.device.GetResourceAllocationInfo(0, &[*desc]) };
            info.SizeInBytes >= COMMITTED_MIN
        }
    }

    /// Big committed resources (targets, ray-tracing reservoirs) are what
    /// every frame touches: when video memory is over budget, let Windows
    /// move other things (idle textures, upload memory) out first.
    pub(crate) fn raise_priority(&self, res: &ID3D12Resource) {
        if !residency_on() {
            return;
        }
        let Ok(d1) = self.device.cast::<ID3D12Device1>() else { return };
        let Ok(p) = res.cast::<ID3D12Pageable>() else { return };
        // SAFETY: one live pageable object and its priority.
        let _ = unsafe { d1.SetResidencyPriority(1, &Some(p), &D3D12_RESIDENCY_PRIORITY_HIGH) };
    }

    /// Video and upload memory held by the allocator: (bytes in live
    /// allocations, bytes of its heaps, heap count, allocation count, the
    /// biggest users by name as (name, bytes, count)), for diagnostics.
    pub fn memory_report(&self, top: usize) -> Option<(u64, u64, usize, usize, Vec<(String, u64, usize)>)> {
        let g = self.allocator.lock().unwrap();
        let r = g.as_ref()?.generate_report();
        let mut by: sor_fast::HashMap<&str, (u64, usize)> = sor_fast::HashMap::new();
        for a in &r.allocations {
            let e = by.entry(a.name.as_str()).or_default();
            e.0 += a.size;
            e.1 += 1;
        }
        let mut v: Vec<(String, u64, usize)> = by.into_iter().map(|(n, (b, c))| (n.to_string(), b, c)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1));
        v.truncate(top);
        Some((r.total_allocated_bytes, r.total_capacity_bytes, r.blocks.len(), r.allocations.len(), v))
    }

    /// Opens the best adapter: discrete (high-performance order) first,
    /// then the `prefer` name; it must run feature level 12.0.
    pub fn new(opts: &Options) -> Result<Self> {
        if opts.validation {
            let mut debug: Option<ID3D12Debug> = None;
            // SAFETY: plain query; enabling must happen before device creation.
            match unsafe { D3D12GetDebugInterface(&mut debug) } {
                Ok(()) => {
                    if let Some(d) = debug {
                        // SAFETY: as above.
                        unsafe { d.EnableDebugLayer() };
                    }
                }
                Err(e) => log::warn!("rhi-dx12: debug layer asked for but not installed: {e}"),
            }
        }
        // SAFETY: plain factory creation.
        let factory: IDXGIFactory6 = unsafe { CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)) }.ctx("CreateDXGIFactory2")?;
        let mut best: Option<(i32, IDXGIAdapter1, DXGI_ADAPTER_DESC1)> = None;
        let mut why = Vec::new();
        for i in 0.. {
            // SAFETY: enumeration until DXGI_ERROR_NOT_FOUND.
            let Ok(a) = (unsafe { factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(i, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE) }) else {
                break;
            };
            // SAFETY: query on a live adapter.
            let Ok(desc) = (unsafe { a.GetDesc1() }) else { continue };
            let name = adapter_name(&desc);
            if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 && sor_fast::env::var("RHI_DX12_WARP").is_err() {
                why.push(format!("{name}: software"));
                continue;
            }
            // SAFETY: test-only call (null output) to see if 12.0 works.
            let ok = unsafe { D3D12CreateDevice(&a, D3D_FEATURE_LEVEL_12_0, std::ptr::null_mut::<Option<ID3D12Device>>()) };
            if let Err(e) = ok {
                // S_FALSE is Ok here; a real error means no 12.0.
                why.push(format!("{name}: {e}"));
                continue;
            }
            // Earlier in high-performance order scores higher.
            let mut score = 100 - i as i32;
            if let Some(p) = &opts.prefer {
                if name.to_lowercase().contains(&p.to_lowercase()) {
                    score += 1000;
                }
            }
            if best.as_ref().map_or(true, |b| score > b.0) {
                best = Some((score, a, desc));
            }
        }
        let (_, adapter, desc) = best.ok_or_else(|| Error::NoDevice(why.join("; ")))?;
        let mut device: Option<ID3D12Device> = None;
        // SAFETY: adapter from this factory.
        unsafe { D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_12_0, &mut device) }.ctx("D3D12CreateDevice")?;
        let device = device.ok_or_else(|| Error::NoDevice("D3D12CreateDevice gave nothing".into()))?;
        let qd = D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() };
        // SAFETY: valid device and description.
        let queue: ID3D12CommandQueue = unsafe { device.CreateCommandQueue(&qd) }.ctx("CreateCommandQueue")?;
        let mut ctx = Self::wrap(device, queue, Some(adapter.clone()))?;
        ctx.factory = Some(factory);
        if opts.validation {
            ctx.info_queue = ctx.device.cast::<ID3D12InfoQueue>().ok();
            if let Some(q) = &ctx.info_queue {
                // SAFETY: plain setting on a live queue; keep every message.
                unsafe {
                    let _ = q.SetMessageCountLimit(u64::MAX);
                }
            }
        }
        ctx.info.name = adapter_name(&desc);
        ctx.info.vendor_id = desc.VendorId;
        ctx.info.video_memory = desc.DedicatedVideoMemory as u64;
        log::info!(
            "rhi-dx12: {} (SM 6.{}, DXR tier {}, mesh tier {})",
            ctx.info.name,
            ctx.info.shader_model_minor,
            ctx.info.raytracing_tier,
            ctx.info.mesh_shader_tier
        );
        Ok(ctx)
    }

    /// Wraps an existing device and queue (wgpu's, in [`crate::shared`]).
    /// The name and memory fields of `info` are left for the caller.
    pub fn wrap(device: ID3D12Device, queue: ID3D12CommandQueue, adapter: Option<IDXGIAdapter1>) -> Result<Self> {
        let info = query_info(&device);
        let allocator = gpu_allocator::d3d12::Allocator::new(&gpu_allocator::d3d12::AllocatorCreateDesc {
            // Device10 lets resources be made with an initial barrier
            // layout (enhanced barriers, sor-gpu's backend).
            device: match device.cast::<ID3D12Device10>() {
                Ok(d) if info.enhanced_barriers => gpu_allocator::d3d12::ID3D12DeviceVersion::Device10(d),
                _ => gpu_allocator::d3d12::ID3D12DeviceVersion::Device(device.clone()),
            },
            debug_settings: Default::default(),
            // 32 MB shared heaps (default 256, 64 for uploads): a heap is
            // only freed when it is empty, so what stays of an area keeps
            // every heap it is spread over (1344 MB held for 939 used in
            // the arena). `SOR_DX12_HEAP_MB` sets it, 256 is the old way.
            allocation_sizes: {
                let mb = std::env::var("SOR_DX12_HEAP_MB").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(32);
                gpu_allocator::AllocationSizes::new(mb << 20, mb.min(64) << 20)
            },
        })
        .map_err(|e| Error::Alloc(e.to_string()))?;
        let heaps = Heaps::new(&device)?;
        // SAFETY: valid device.
        let fence: ID3D12Fence = unsafe { device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.ctx("CreateFence")?;
        // SAFETY: valid device.
        let ca: ID3D12CommandAllocator = unsafe { device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT) }.ctx("CreateCommandAllocator")?;
        // SAFETY: allocator just made; the list starts open, so close it.
        let cl: ID3D12GraphicsCommandList = unsafe { device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &ca, None) }.ctx("CreateCommandList")?;
        // SAFETY: open list with nothing recorded.
        unsafe { cl.Close() }.ctx("Close")?;
        Ok(Context {
            adapter,
            factory: None,
            device,
            queue,
            info,
            allocator: Mutex::new(Some(allocator)),
            heaps,
            fence,
            fence_value: Mutex::new(0),
            event: Event::new()?,
            oneshot: Mutex::new((ca, cl)),
            info_queue: None,
            like_wgpu: false,
        })
    }

    /// Prints the debug layer's messages since the last call, and returns
    /// an error if any is an error or corruption. Does nothing without
    /// validation.
    pub fn check_validation(&self) -> Result<()> {
        let Some(q) = &self.info_queue else { return Ok(()) };
        let mut bad = Vec::new();
        // SAFETY: messages are read into buffers of the size the queue
        // reports; the queue is ours and live.
        unsafe {
            let n = q.GetNumStoredMessages();
            for i in 0..n {
                let mut len = 0usize;
                if q.GetMessage(i, None, &mut len).is_err() || len == 0 {
                    continue;
                }
                let mut buf = vec![0u64; len.div_ceil(8)];
                let m = buf.as_mut_ptr() as *mut D3D12_MESSAGE;
                if q.GetMessage(i, Some(m), &mut len).is_err() {
                    continue;
                }
                let m = &*m;
                let text = if m.pDescription.is_null() {
                    String::new()
                } else {
                    String::from_utf8_lossy(std::slice::from_raw_parts(m.pDescription, m.DescriptionByteLength.saturating_sub(1))).into_owned()
                };
                let sev = match m.Severity {
                    D3D12_MESSAGE_SEVERITY_CORRUPTION => "CORRUPTION",
                    D3D12_MESSAGE_SEVERITY_ERROR => "ERROR",
                    D3D12_MESSAGE_SEVERITY_WARNING => "WARNING",
                    D3D12_MESSAGE_SEVERITY_INFO => "INFO",
                    _ => "MESSAGE",
                };
                eprintln!("D3D12 {sev}: {text}");
                if matches!(m.Severity, D3D12_MESSAGE_SEVERITY_CORRUPTION | D3D12_MESSAGE_SEVERITY_ERROR) {
                    bad.push(text);
                }
            }
            q.ClearStoredMessages();
        }
        if bad.is_empty() {
            Ok(())
        } else {
            Err(Error::Dx("D3D12 debug layer", bad.join("; ")))
        }
    }

    /// Signals the context fence on the queue and returns the value.
    pub(crate) fn signal(&self) -> Result<u64> {
        let mut v = self.fence_value.lock().unwrap();
        *v += 1;
        // SAFETY: live queue and fence.
        unsafe { self.queue.Signal(&self.fence, *v) }.ctx("Signal")?;
        Ok(*v)
    }

    /// Waits until the GPU has finished everything submitted to the queue
    /// so far (by anyone, wgpu included on a shared device).
    pub fn wait_idle(&self) -> Result<()> {
        let v = self.signal()?;
        wait_fence(&self.fence, &self.event, v)
    }

    /// Slots of the shader-visible view heap that are free: (all of them,
    /// the most in a row).
    pub fn view_heap_room(&self) -> (u32, u32) {
        self.heaps.views.room()
    }

    /// Who holds the shader-visible view heap, in words (crash messages,
    /// `SOR_DX12_STATS`).
    pub fn view_heap_report(&self) -> String {
        let (free, row) = self.view_heap_room();
        let [pools, tables, ranges] = self.heaps.views_held();
        format!("view heap: {free} of {} slots free, {row} in a row; held by native pools {pools}, bind groups {tables}, ray tracing {ranges}", crate::descriptors::VIEWS)
    }

    /// The shader-visible heaps, for `SetDescriptorHeaps`.
    pub fn shader_heaps(&self) -> [Option<ID3D12DescriptorHeap>; 2] {
        [Some(self.heaps.views.heap.clone()), Some(self.heaps.samplers.heap.clone())]
    }

    /// `ID3D12Device5`, for DXR (None on old runtimes).
    pub fn device5(&self) -> Option<ID3D12Device5> {
        self.device.cast().ok()
    }
}

fn query_info(device: &ID3D12Device) -> DeviceInfo {
    let mut sm_minor = 0u8;
    for (m, minor) in [
        (D3D_SHADER_MODEL_6_7, 7u8),
        (D3D_SHADER_MODEL_6_6, 6),
        (D3D_SHADER_MODEL_6_5, 5),
        (D3D_SHADER_MODEL_6_4, 4),
        (D3D_SHADER_MODEL_6_3, 3),
        (D3D_SHADER_MODEL_6_2, 2),
        (D3D_SHADER_MODEL_6_1, 1),
        (D3D_SHADER_MODEL_6_0, 0),
    ] {
        let mut d = D3D12_FEATURE_DATA_SHADER_MODEL { HighestShaderModel: m };
        // SAFETY: the struct matches the feature and outlives the call.
        let r = unsafe { device.CheckFeatureSupport(D3D12_FEATURE_SHADER_MODEL, &mut d as *mut _ as *mut _, std::mem::size_of_val(&d) as u32) };
        if r.is_ok() {
            if d.HighestShaderModel.0 >= D3D_SHADER_MODEL_6_0.0 {
                sm_minor = (d.HighestShaderModel.0 - D3D_SHADER_MODEL_6_0.0) as u8;
            }
            let _ = minor;
            break;
        }
    }
    let mut o5 = D3D12_FEATURE_DATA_D3D12_OPTIONS5::default();
    // SAFETY: as above.
    let rt = unsafe { device.CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS5, &mut o5 as *mut _ as *mut _, std::mem::size_of_val(&o5) as u32) }
        .map(|_| o5.RaytracingTier.0 as u32)
        .unwrap_or(0);
    let mut o7 = D3D12_FEATURE_DATA_D3D12_OPTIONS7::default();
    // SAFETY: as above.
    let mesh = unsafe { device.CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS7, &mut o7 as *mut _ as *mut _, std::mem::size_of_val(&o7) as u32) }
        .map(|_| o7.MeshShaderTier.0 as u32)
        .unwrap_or(0);
    let mut o12 = D3D12_FEATURE_DATA_D3D12_OPTIONS12::default();
    // SAFETY: as above.
    let eb = unsafe { device.CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS12, &mut o12 as *mut _ as *mut _, std::mem::size_of_val(&o12) as u32) }
        .map(|_| o12.EnhancedBarriersSupported.as_bool())
        .unwrap_or(false);
    DeviceInfo {
        name: String::new(),
        vendor_id: 0,
        video_memory: 0,
        shader_model_minor: sm_minor,
        raytracing_tier: rt,
        ray_query: rt >= D3D12_RAYTRACING_TIER_1_1.0 as u32,
        mesh_shader_tier: mesh,
        enhanced_barriers: eb,
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        // Everything made from this context holds an Arc to it, so it is
        // gone; wait for the GPU, then free the allocator's heaps.
        let _ = self.wait_idle();
        drop(self.allocator.get_mut().unwrap().take());
    }
}
