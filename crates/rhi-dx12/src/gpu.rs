//! The Direct3D 12 layer under `sor-gpu` (the twin of `rhi_vk::gpu`).
//!
//! `sor-gpu` keeps no per-resource state, as on Vulkan (where every image
//! stays in `GENERAL`): here every texture rests in
//! `D3D12_BARRIER_LAYOUT_DIRECT_QUEUE_COMMON` (enhanced barriers), which
//! allows shader reads, storage (unordered access) and copies with no
//! layout change. A render pass moves its attachments to `RENDER_TARGET` /
//! `DEPTH_STENCIL_WRITE` and back when it ends; each pass, copy or dispatch
//! starts with one global barrier. So every command list leaves its
//! textures where it found them, whatever order lists are submitted in.
//!
//! Swapchain buffers come in `COMMON` (present) and are moved to the rest
//! layout when acquired and back before present (`sor-gpu`).
//!
//! Needs enhanced barriers (`ID3D12GraphicsCommandList7`; every D3D12 GPU
//! with a current driver on Windows 10 21H2+ has them). [`supported`] says
//! whether the device has them.
//!
//! Safety: as in the rest of the crate. Every object a list uses is kept
//! alive by `sor-gpu` until the queue's fence passes that submission.

use crate::context::{wait_fence, Event};
use crate::{Context, DxCtx, Error, Result};
use gpu_allocator::d3d12::{ResourceCategory, ResourceCreateDesc, ResourceStateOrBarrierLayout, ResourceType};
use gpu_allocator::MemoryLocation;
use std::mem::ManuallyDrop;
use std::sync::{Arc, Mutex, OnceLock};
use windows::core::{Interface, PCSTR};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

/// The command list type `sor-gpu` records into.
pub type List = ID3D12GraphicsCommandList7;

/// Whether the device can run `sor-gpu`'s D3D12 backend.
pub fn supported(ctx: &Context) -> bool {
    ctx.info.enhanced_barriers
}

// ---------------------------------------------------------------------------
// Queue and command lists
// ---------------------------------------------------------------------------

/// One command list and the allocator it records into (one each, so lists
/// can be recorded on several threads at once).
pub struct Cmd {
    pub list: List,
    alloc: ID3D12CommandAllocator,
}

// SAFETY: a list is recorded by one thread at a time (sor-gpu's encoders
// own theirs); D3D12 objects may move between threads.
unsafe impl Send for Cmd {}
unsafe impl Sync for Cmd {}

/// The queue: command lists, submissions on a fence timeline.
pub struct Queue {
    ctx: Arc<Context>,
    fence: ID3D12Fence,
    /// Next fence value; held while executing + signalling (and while
    /// presenting) so values follow queue order.
    next: Mutex<u64>,
    idle: Mutex<Vec<Cmd>>,
    timestamp_period: f32,
}

// SAFETY: D3D12 queues and fences are free-threaded; the rest is locked.
unsafe impl Send for Queue {}
unsafe impl Sync for Queue {}

impl Queue {
    pub fn new(ctx: &Arc<Context>) -> Result<Self> {
        // SAFETY: valid device.
        let fence: ID3D12Fence = unsafe { ctx.device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.ctx("CreateFence")?;
        // SAFETY: plain query on the live queue.
        let freq = unsafe { ctx.queue.GetTimestampFrequency() }.unwrap_or(1_000_000_000).max(1);
        Ok(Queue { ctx: ctx.clone(), fence, next: Mutex::new(1), idle: Mutex::new(Vec::new()), timestamp_period: 1e9 / freq as f32 })
    }

    pub fn ctx(&self) -> &Arc<Context> {
        &self.ctx
    }

    /// Nanoseconds per timestamp tick.
    pub fn timestamp_period(&self) -> f32 {
        self.timestamp_period
    }

    /// A list ready to record, with the shader-visible heaps bound.
    pub fn begin(&self) -> Result<Cmd> {
        let reused = self.idle.lock().unwrap().pop();
        let cmd = match reused {
            Some(c) => {
                // SAFETY: an idle list's last submission finished (`free`
                // is called only then); nobody else holds it.
                unsafe {
                    c.alloc.Reset().ctx("CommandAllocator::Reset")?;
                    c.list.Reset(&c.alloc, None).ctx("CommandList::Reset")?;
                }
                c
            }
            None => {
                // SAFETY: valid device.
                let alloc: ID3D12CommandAllocator =
                    unsafe { self.ctx.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT) }.ctx("CreateCommandAllocator")?;
                // SAFETY: fresh allocator; the list starts open.
                let list: ID3D12GraphicsCommandList =
                    unsafe { self.ctx.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &alloc, None) }.ctx("CreateCommandList")?;
                let list: List = list.cast().ctx("ID3D12GraphicsCommandList7 (enhanced barriers)")?;
                Cmd { list, alloc }
            }
        };
        // SAFETY: recording list; the heaps live as long as the context.
        unsafe { cmd.list.SetDescriptorHeaps(&self.ctx.shader_heaps()) };
        Ok(cmd)
    }

    /// Ends recording.
    pub fn end(&self, c: &Cmd) -> Result<()> {
        // SAFETY: a list from `begin`, recorded by one thread.
        unsafe { c.list.Close() }.ctx("CommandList::Close")
    }

    /// Takes back lists whose submission finished (or that never ran).
    pub fn free(&self, cmds: Vec<Cmd>) {
        self.idle.lock().unwrap().extend(cmds);
    }

    /// Executes ended lists in order; returns the fence value they finish
    /// at. `signals`: other fences to signal after them, with their value.
    pub fn submit(&self, cmds: &[&Cmd], signals: &[(ID3D12Fence, u64)]) -> Result<u64> {
        let mut next = self.next.lock().unwrap();
        let value = *next;
        let lists: Vec<Option<ID3D12CommandList>> = cmds.iter().map(|c| c.list.cast::<ID3D12CommandList>().ok()).collect();
        // SAFETY: closed lists whose objects the caller keeps alive; the
        // queue is free-threaded, and `next` keeps execute + signal in order.
        unsafe {
            if !lists.is_empty() {
                self.ctx.queue.ExecuteCommandLists(&lists);
            }
            for (f, v) in signals {
                self.ctx.queue.Signal(f, *v).ctx("Signal")?;
            }
            self.ctx.queue.Signal(&self.fence, value).ctx("Signal")?;
        }
        *next += 1;
        Ok(value)
    }

    /// Makes the queue wait (on the GPU) for another fence.
    pub fn gpu_wait(&self, fence: &ID3D12Fence, value: u64) -> Result<()> {
        let _n = self.next.lock().unwrap();
        // SAFETY: live queue and fence.
        unsafe { self.ctx.queue.Wait(fence, value) }.ctx("Queue::Wait")
    }

    /// The fence every submission signals (its value is the submission's
    /// index).
    pub fn fence(&self) -> &ID3D12Fence {
        &self.fence
    }

    /// The last value the GPU has reached (all of them after a device
    /// loss, so nothing waits forever).
    pub fn completed(&self) -> u64 {
        // SAFETY: plain query on our fence.
        unsafe { self.fence.GetCompletedValue() }
    }

    /// The value the last submission finishes at.
    pub fn last_submitted(&self) -> u64 {
        *self.next.lock().unwrap() - 1
    }

    /// Waits until the fence reaches `value` (or the timeout passes).
    pub fn wait(&self, value: u64, timeout_ns: u64) -> bool {
        if value == 0 || self.completed() >= value {
            return true;
        }
        if timeout_ns == u64::MAX {
            let Ok(ev) = Event::new() else { return false };
            return wait_fence(&self.fence, &ev, value).is_ok();
        }
        let Ok(ev) = Event::new() else { return false };
        let ms = (timeout_ns / 1_000_000).min(u32::MAX as u64 - 1) as u32;
        // SAFETY: live fence and event.
        unsafe {
            if self.fence.SetEventOnCompletion(value, ev.0).is_err() {
                return false;
            }
            windows::Win32::System::Threading::WaitForSingleObject(ev.0, ms);
        }
        self.completed() >= value
    }

    /// Presents after everything submitted so far (in queue order).
    pub fn present(&self, sc: &mut crate::swapchain::Swapchain, a: crate::swapchain::Acquired) -> Result<()> {
        let _n = self.next.lock().unwrap();
        sc.present(a)
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        let last = self.last_submitted();
        self.wait(last, u64::MAX);
    }
}

/// A fence the CPU signals, for work that must not start before a moment
/// ([`Queue::wait_for`]).
#[derive(Clone)]
pub struct Gate(ID3D12Fence);

impl Gate {
    pub fn new(ctx: &Context) -> Result<Gate> {
        // SAFETY: plain creation on the live device.
        unsafe { ctx.device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.ctx("CreateFence").map(Gate)
    }

    /// Lets everything go that waits for `value` or less.
    pub fn open(&self, value: u64) {
        // SAFETY: our own live fence.
        let _ = unsafe { self.0.Signal(value) };
    }
}

impl Queue {
    /// Everything submitted from here on waits until the gate is opened to
    /// `value`.
    pub fn wait_for(&self, gate: &Gate, value: u64) -> Result<()> {
        self.gpu_wait(&gate.0, value)
    }
}

// ---------------------------------------------------------------------------
// Resources
// ---------------------------------------------------------------------------

/// GPU memory of a placed resource, freed on drop.
struct Memory {
    ctx: Arc<Context>,
    res: Option<gpu_allocator::d3d12::Resource>,
}

impl Drop for Memory {
    fn drop(&mut self) {
        if let Some(r) = self.res.take() {
            self.ctx.free_resource(r);
        }
    }
}

fn place(ctx: &Arc<Context>, desc: &D3D12_RESOURCE_DESC, location: MemoryLocation, state: D3D12_RESOURCE_STATES, texture: bool, rt: bool, name: &str) -> Result<(ID3D12Resource, Memory)> {
    let category = if !texture {
        ResourceCategory::Buffer
    } else if rt {
        ResourceCategory::RtvDsvTexture
    } else {
        ResourceCategory::OtherTexture
    };
    // Big resources (4K targets, ray-tracing reservoirs) get their own
    // heap, so freeing them returns the memory (see `Context::wants_committed`).
    let committed = ctx.wants_committed(desc, location);
    let props = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let kind = if committed {
        ResourceType::Committed { heap_properties: &props, heap_flags: D3D12_HEAP_FLAG_NONE }
    } else {
        ResourceType::Placed
    };
    let res = ctx
        .allocator
        .lock()
        .unwrap()
        .as_mut()
        .ok_or_else(|| Error::Alloc("allocator gone".into()))?
        .create_resource(&ResourceCreateDesc {
            name,
            memory_location: location,
            resource_category: category,
            resource_desc: desc,
            castable_formats: &[],
            clear_value: None,
            // Made in the enhanced-barrier model (buffers and textures
            // start UNDEFINED; sor-gpu moves textures to their rest layout),
            // so the debug layer does not track legacy states for them.
            initial_state_or_layout: if ctx.info.enhanced_barriers {
                ResourceStateOrBarrierLayout::BarrierLayout(D3D12_BARRIER_LAYOUT_UNDEFINED)
            } else {
                ResourceStateOrBarrierLayout::ResourceState(state)
            },
            resource_type: &kind,
        })
        .map_err(|e| Error::Alloc(format!("{name}: {e}")))?;
    let raw = res.resource().clone();
    if committed {
        ctx.raise_priority(&raw);
    }
    Ok((raw, Memory { ctx: ctx.clone(), res: Some(res) }))
}

/// Where a buffer lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferHeap {
    /// Video memory; written by copies, read and written by shaders.
    Device,
    /// Host memory the CPU writes and the GPU reads (staging, uploads).
    Upload,
    /// Host memory the GPU copies into and the CPU reads.
    Readback,
}

/// A buffer. Upload and readback buffers stay mapped.
pub struct Buffer {
    pub raw: ID3D12Resource,
    pub size: u64,
    pub heap: BufferHeap,
    ptr: *mut u8,
    _mem: Memory,
}

// SAFETY: the mapped pointer is written only by `write` (callers order it
// with the GPU) and read by `read`; D3D12 resources are free-threaded.
unsafe impl Send for Buffer {}
unsafe impl Sync for Buffer {}

impl Buffer {
    /// `storage`: shaders may write it (unordered access).
    pub fn new(ctx: &Arc<Context>, size: u64, heap: BufferHeap, storage: bool, name: &str) -> Result<Self> {
        let alloc_size = size.max(4).div_ceil(256) * 256;
        let flags = if storage && heap == BufferHeap::Device { D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS } else { D3D12_RESOURCE_FLAG_NONE };
        let (location, state) = match heap {
            BufferHeap::Device => (MemoryLocation::GpuOnly, D3D12_RESOURCE_STATE_COMMON),
            BufferHeap::Upload => (MemoryLocation::CpuToGpu, D3D12_RESOURCE_STATE_GENERIC_READ),
            BufferHeap::Readback => (MemoryLocation::GpuToCpu, D3D12_RESOURCE_STATE_COPY_DEST),
        };
        let desc = crate::resource::buffer_desc(alloc_size, flags);
        let (raw, mem) = place(ctx, &desc, location, state, false, false, name)?;
        let mut ptr = std::ptr::null_mut();
        if heap != BufferHeap::Device {
            let mut p = std::ptr::null_mut();
            // SAFETY: upload/readback resources can stay mapped for life.
            unsafe { raw.Map(0, None, Some(&mut p)) }.ctx("Map")?;
            ptr = p as *mut u8;
        }
        Ok(Buffer { raw, size, heap, ptr, _mem: mem })
    }

    /// An upload buffer with a heap of its own, made without the lock on
    /// the shared allocator: a thread can make one ahead while the others
    /// go on allocating.
    pub fn upload_apart(ctx: &Arc<Context>, size: u64, name: &'static str) -> Result<Self> {
        let d = crate::resource::buffer_desc(size.max(4).div_ceil(256) * 256, D3D12_RESOURCE_FLAG_NONE);
        let props = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_UPLOAD, ..Default::default() };
        let mut raw: Option<ID3D12Resource> = None;
        match ctx.device.cast::<ID3D12Device10>() {
            // In the enhanced-barrier model, as `place` makes them.
            Ok(d10) if ctx.info.enhanced_barriers => {
                let d1 = D3D12_RESOURCE_DESC1 {
                    Dimension: d.Dimension,
                    Alignment: d.Alignment,
                    Width: d.Width,
                    Height: d.Height,
                    DepthOrArraySize: d.DepthOrArraySize,
                    MipLevels: d.MipLevels,
                    Format: d.Format,
                    SampleDesc: d.SampleDesc,
                    Layout: d.Layout,
                    Flags: d.Flags,
                    SamplerFeedbackMipRegion: D3D12_MIP_REGION::default(),
                };
                // SAFETY: plain creation with a valid description.
                unsafe { d10.CreateCommittedResource3(&props, D3D12_HEAP_FLAG_NONE, &d1, D3D12_BARRIER_LAYOUT_UNDEFINED, None, None, None, &mut raw) }.ctx(name)?;
            }
            // SAFETY: as above.
            _ => unsafe { ctx.device.CreateCommittedResource(&props, D3D12_HEAP_FLAG_NONE, &d, D3D12_RESOURCE_STATE_GENERIC_READ, None, &mut raw) }.ctx(name)?,
        }
        let raw = raw.ok_or_else(|| Error::Alloc(format!("{name}: no resource")))?;
        let mut p = std::ptr::null_mut();
        // SAFETY: an upload resource can stay mapped for life.
        unsafe { raw.Map(0, None, Some(&mut p)) }.ctx("Map")?;
        Ok(Buffer { raw, size, heap: BufferHeap::Upload, ptr: p as *mut u8, _mem: Memory { ctx: ctx.clone(), res: None } })
    }

    pub fn is_mapped(&self) -> bool {
        !self.ptr.is_null()
    }

    /// Writes into a mapped buffer (false if it is not mapped or too small).
    pub fn write(&self, offset: u64, data: &[u8]) -> bool {
        if self.ptr.is_null() || offset + data.len() as u64 > self.size.max(4).div_ceil(256) * 256 {
            return false;
        }
        // SAFETY: mapped for the whole (rounded-up) resource; the caller
        // writes only ranges the GPU is not reading.
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), self.ptr.add(offset as usize), data.len()) };
        true
    }

    /// Reads from a mapped buffer.
    pub fn read(&self, offset: u64, out: &mut [u8]) -> bool {
        if self.ptr.is_null() || offset + out.len() as u64 > self.size.max(4).div_ceil(256) * 256 {
            return false;
        }
        // SAFETY: as in `write`; the GPU finished writing (caller waits).
        unsafe { std::ptr::copy_nonoverlapping(self.ptr.add(offset as usize), out.as_mut_ptr(), out.len()) };
        true
    }

    /// GPU virtual address.
    pub fn address(&self) -> u64 {
        // SAFETY: plain query on a live buffer.
        unsafe { self.raw.GetGPUVirtualAddress() }
    }
}

/// How a texture may be used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TexUsage {
    pub sampled: bool,
    pub storage: bool,
    pub render: bool,
}

/// (resource format, shader view format, target view format) of a format:
/// depth formats are made typeless so they can be sampled.
pub fn view_formats(f: DXGI_FORMAT) -> (DXGI_FORMAT, DXGI_FORMAT, DXGI_FORMAT) {
    match f {
        DXGI_FORMAT_D16_UNORM => (DXGI_FORMAT_R16_TYPELESS, DXGI_FORMAT_R16_UNORM, f),
        DXGI_FORMAT_D32_FLOAT => (DXGI_FORMAT_R32_TYPELESS, DXGI_FORMAT_R32_FLOAT, f),
        DXGI_FORMAT_D24_UNORM_S8_UINT => (DXGI_FORMAT_R24G8_TYPELESS, DXGI_FORMAT_R24_UNORM_X8_TYPELESS, f),
        DXGI_FORMAT_D32_FLOAT_S8X24_UINT => (DXGI_FORMAT_R32G8X24_TYPELESS, DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS, f),
        // sRGB and plain views of the same texture share a typeless format.
        DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => (DXGI_FORMAT_R8G8B8A8_TYPELESS, f, f),
        DXGI_FORMAT_B8G8R8A8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB => (DXGI_FORMAT_B8G8R8A8_TYPELESS, f, f),
        f => (f, f, f),
    }
}

/// The format copies to and from buffers name for a texture format.
pub fn copy_format(f: DXGI_FORMAT) -> DXGI_FORMAT {
    match f {
        DXGI_FORMAT_D32_FLOAT => DXGI_FORMAT_R32_FLOAT,
        DXGI_FORMAT_D16_UNORM => DXGI_FORMAT_R16_UNORM,
        f => f,
    }
}

pub fn is_depth(f: DXGI_FORMAT) -> bool {
    crate::resource::is_depth(f)
}

/// A texture (2D, with mips and array layers).
pub struct Texture {
    pub raw: ID3D12Resource,
    pub format: DXGI_FORMAT,
    pub width: u32,
    pub height: u32,
    pub layers: u32,
    pub mips: u32,
    pub usage: TexUsage,
    _mem: Option<Memory>,
}

// SAFETY: D3D12 resources are free-threaded.
unsafe impl Send for Texture {}
unsafe impl Sync for Texture {}

impl Texture {
    pub fn new(ctx: &Arc<Context>, width: u32, height: u32, layers: u32, mips: u32, format: DXGI_FORMAT, usage: TexUsage, name: &str) -> Result<Self> {
        let depth = is_depth(format);
        let mut flags = D3D12_RESOURCE_FLAG_NONE;
        if usage.render {
            flags |= if depth { D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL } else { D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET };
        }
        if usage.storage && !depth {
            flags |= D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
        }
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Alignment: 0,
            Width: width.max(1) as u64,
            Height: height.max(1),
            DepthOrArraySize: layers.max(1) as u16,
            MipLevels: mips.max(1) as u16,
            Format: view_formats(format).0,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: flags,
        };
        let (raw, mem) = place(ctx, &desc, MemoryLocation::GpuOnly, D3D12_RESOURCE_STATE_COMMON, true, usage.render, name)?;
        Ok(Texture { raw, format, width: width.max(1), height: height.max(1), layers: layers.max(1), mips: mips.max(1), usage, _mem: Some(mem) })
    }

    /// A texture someone else owns (a swapchain buffer).
    pub fn wrap(raw: ID3D12Resource, format: DXGI_FORMAT, width: u32, height: u32) -> Self {
        Texture { raw, format, width, height, layers: 1, mips: 1, usage: TexUsage { sampled: true, storage: false, render: true }, _mem: None }
    }

    /// Subresource index of (mip, layer).
    pub fn sub(&self, mip: u32, layer: u32) -> u32 {
        mip + layer * self.mips
    }
}

/// Which descriptor a view slot is.
#[derive(Clone, Copy)]
enum SlotKind {
    Staging,
    Rtv,
    Dsv,
}

/// A view of some mips and layers of a texture. Its descriptors are made
/// when first asked for.
pub struct View {
    ctx: Arc<Context>,
    raw: ID3D12Resource,
    pub format: DXGI_FORMAT,
    pub base_mip: u32,
    pub mips: u32,
    pub base_layer: u32,
    pub layers: u32,
    /// Shows the texture as an array (`texture_2d_array`).
    pub array: bool,
    srv: OnceLock<Option<u32>>,
    uav: OnceLock<Option<u32>>,
    rtv: OnceLock<Option<u32>>,
    dsv: OnceLock<Option<u32>>,
}

// SAFETY: as Texture; slots are plain indices.
unsafe impl Send for View {}
unsafe impl Sync for View {}

impl View {
    pub fn new(ctx: &Arc<Context>, tex: &Texture, format: DXGI_FORMAT, base_mip: u32, mips: u32, base_layer: u32, layers: u32, array: bool) -> Self {
        View {
            ctx: ctx.clone(),
            raw: tex.raw.clone(),
            format,
            base_mip,
            mips: mips.max(1),
            base_layer,
            layers: layers.max(1),
            array: array || layers > 1,
            srv: OnceLock::new(),
            uav: OnceLock::new(),
            rtv: OnceLock::new(),
            dsv: OnceLock::new(),
        }
    }

    /// The shader-read view (a slot of the CPU staging heap).
    pub fn srv(&self) -> Option<u32> {
        *self.srv.get_or_init(|| {
            let h = &self.ctx.heaps;
            let s = h.staging.alloc().ok()?;
            let fmt = view_formats(self.format).1;
            let d = if self.array {
                D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: fmt,
                    ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2DARRAY,
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                        Texture2DArray: D3D12_TEX2D_ARRAY_SRV {
                            MostDetailedMip: self.base_mip,
                            MipLevels: self.mips,
                            FirstArraySlice: self.base_layer,
                            ArraySize: self.layers,
                            PlaneSlice: 0,
                            ResourceMinLODClamp: 0.0,
                        },
                    },
                }
            } else {
                D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: fmt,
                    ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                        Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: self.base_mip, MipLevels: self.mips, PlaneSlice: 0, ResourceMinLODClamp: 0.0 },
                    },
                }
            };
            // SAFETY: live resource, our slot, matching description.
            unsafe { self.ctx.device.CreateShaderResourceView(&self.raw, Some(&d), h.staging.cpu(s)) };
            Some(s)
        })
    }

    /// The storage view (mip `base_mip`).
    pub fn uav(&self) -> Option<u32> {
        *self.uav.get_or_init(|| {
            let h = &self.ctx.heaps;
            let s = h.staging.alloc().ok()?;
            let d = if self.array {
                D3D12_UNORDERED_ACCESS_VIEW_DESC {
                    Format: self.format,
                    ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2DARRAY,
                    Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                        Texture2DArray: D3D12_TEX2D_ARRAY_UAV { MipSlice: self.base_mip, FirstArraySlice: self.base_layer, ArraySize: self.layers, PlaneSlice: 0 },
                    },
                }
            } else {
                D3D12_UNORDERED_ACCESS_VIEW_DESC {
                    Format: self.format,
                    ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                    Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV { MipSlice: self.base_mip, PlaneSlice: 0 } },
                }
            };
            // SAFETY: as in `srv`.
            unsafe { self.ctx.device.CreateUnorderedAccessView(&self.raw, None, Some(&d), h.staging.cpu(s)) };
            Some(s)
        })
    }

    /// The render target view (mip `base_mip`, layer `base_layer`).
    pub fn rtv(&self) -> Option<D3D12_CPU_DESCRIPTOR_HANDLE> {
        let s = (*self.rtv.get_or_init(|| {
            let h = &self.ctx.heaps;
            let s = h.rtv.alloc().ok()?;
            let d = if self.array {
                D3D12_RENDER_TARGET_VIEW_DESC {
                    Format: self.format,
                    ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2DARRAY,
                    Anonymous: D3D12_RENDER_TARGET_VIEW_DESC_0 {
                        Texture2DArray: D3D12_TEX2D_ARRAY_RTV { MipSlice: self.base_mip, FirstArraySlice: self.base_layer, ArraySize: 1, PlaneSlice: 0 },
                    },
                }
            } else {
                D3D12_RENDER_TARGET_VIEW_DESC {
                    Format: self.format,
                    ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2D,
                    Anonymous: D3D12_RENDER_TARGET_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_RTV { MipSlice: self.base_mip, PlaneSlice: 0 } },
                }
            };
            // SAFETY: as in `srv`.
            unsafe { self.ctx.device.CreateRenderTargetView(&self.raw, Some(&d), h.rtv.cpu(s)) };
            Some(s)
        }))?;
        Some(self.ctx.heaps.rtv.cpu(s))
    }

    /// The depth target view.
    pub fn dsv(&self) -> Option<D3D12_CPU_DESCRIPTOR_HANDLE> {
        let s = (*self.dsv.get_or_init(|| {
            let h = &self.ctx.heaps;
            let s = h.dsv.alloc().ok()?;
            let d = if self.array {
                D3D12_DEPTH_STENCIL_VIEW_DESC {
                    Format: view_formats(self.format).2,
                    ViewDimension: D3D12_DSV_DIMENSION_TEXTURE2DARRAY,
                    Flags: D3D12_DSV_FLAG_NONE,
                    Anonymous: D3D12_DEPTH_STENCIL_VIEW_DESC_0 {
                        Texture2DArray: D3D12_TEX2D_ARRAY_DSV { MipSlice: self.base_mip, FirstArraySlice: self.base_layer, ArraySize: 1 },
                    },
                }
            } else {
                D3D12_DEPTH_STENCIL_VIEW_DESC {
                    Format: view_formats(self.format).2,
                    ViewDimension: D3D12_DSV_DIMENSION_TEXTURE2D,
                    Flags: D3D12_DSV_FLAG_NONE,
                    Anonymous: D3D12_DEPTH_STENCIL_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_DSV { MipSlice: self.base_mip } },
                }
            };
            // SAFETY: as in `srv`.
            unsafe { self.ctx.device.CreateDepthStencilView(&self.raw, Some(&d), h.dsv.cpu(s)) };
            Some(s)
        }))?;
        Some(self.ctx.heaps.dsv.cpu(s))
    }

    /// The resource under the view.
    pub fn resource(&self) -> &ID3D12Resource {
        &self.raw
    }
}

impl Drop for View {
    fn drop(&mut self) {
        let h = &self.ctx.heaps;
        let free = |slot: &OnceLock<Option<u32>>, k: SlotKind| {
            if let Some(Some(s)) = slot.get() {
                match k {
                    SlotKind::Staging => h.staging.free(*s),
                    SlotKind::Rtv => h.rtv.free(*s),
                    SlotKind::Dsv => h.dsv.free(*s),
                }
            }
        };
        free(&self.srv, SlotKind::Staging);
        free(&self.uav, SlotKind::Staging);
        free(&self.rtv, SlotKind::Rtv);
        free(&self.dsv, SlotKind::Dsv);
    }
}

/// A sampler: one slot of the global sampler heap.
pub struct Sampler {
    ctx: Arc<Context>,
    pub index: u32,
}

impl Sampler {
    pub fn new(ctx: &Arc<Context>, desc: &D3D12_SAMPLER_DESC) -> Result<Self> {
        let index = ctx.heaps.samplers.alloc()?;
        // SAFETY: slot in our sampler heap, valid description.
        unsafe { ctx.device.CreateSampler(desc, ctx.heaps.samplers.cpu(index)) };
        Ok(Sampler { ctx: ctx.clone(), index })
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        self.ctx.heaps.samplers.free(self.index);
    }
}

// ---------------------------------------------------------------------------
// Descriptor tables (bind groups)
// ---------------------------------------------------------------------------

/// A range of the shader-visible view heap, kept until dropped (a bind
/// group's table).
pub struct Table {
    ctx: Arc<Context>,
    pub first: u32,
    pub len: u32,
}

impl Table {
    pub fn new(ctx: &Arc<Context>, len: u32) -> Result<Self> {
        let first = if len > 0 { ctx.heaps.take_views(len, crate::descriptors::ViewUse::Table)? } else { 0 };
        Ok(Table { ctx: ctx.clone(), first, len })
    }

    pub fn gpu(&self) -> D3D12_GPU_DESCRIPTOR_HANDLE {
        self.ctx.heaps.views.gpu(self.first)
    }

    fn cpu(&self, at: u32) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        assert!(at < self.len, "rhi-dx12: table slot {at} of {}", self.len);
        self.ctx.heaps.views.cpu(self.first + at)
    }

    /// Copies a view's staging descriptor into slot `at`.
    pub fn copy_staging(&self, at: u32, staging: u32) {
        // SAFETY: both slots are live and of the view heap type.
        unsafe {
            self.ctx
                .device
                .CopyDescriptorsSimple(1, self.cpu(at), self.ctx.heaps.staging.cpu(staging), D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV)
        };
    }

    /// A constant buffer view (address a multiple of 256).
    pub fn cbv(&self, at: u32, address: u64, size: u64) {
        let d = D3D12_CONSTANT_BUFFER_VIEW_DESC { BufferLocation: address, SizeInBytes: (size.max(1).div_ceil(256) * 256).min(65536) as u32 };
        // SAFETY: live slot, valid description.
        unsafe { self.ctx.device.CreateConstantBufferView(Some(&d), self.cpu(at)) };
    }

    /// A raw read-only buffer view (`ByteAddressBuffer`).
    pub fn srv_raw(&self, at: u32, buf: &ID3D12Resource, offset: u64, size: u64) {
        let d = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_R32_TYPELESS,
            ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Buffer: D3D12_BUFFER_SRV { FirstElement: offset / 4, NumElements: (size / 4).max(1) as u32, StructureByteStride: 0, Flags: D3D12_BUFFER_SRV_FLAG_RAW },
            },
        };
        // SAFETY: live buffer and slot, valid description.
        unsafe { self.ctx.device.CreateShaderResourceView(buf, Some(&d), self.cpu(at)) };
    }

    /// A raw read-write buffer view (`RWByteAddressBuffer`).
    pub fn uav_raw(&self, at: u32, buf: &ID3D12Resource, offset: u64, size: u64) {
        let d = D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: DXGI_FORMAT_R32_TYPELESS,
            ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                Buffer: D3D12_BUFFER_UAV {
                    FirstElement: offset / 4,
                    NumElements: (size / 4).max(1) as u32,
                    StructureByteStride: 0,
                    CounterOffsetInBytes: 0,
                    Flags: D3D12_BUFFER_UAV_FLAG_RAW,
                },
            },
        };
        // SAFETY: as above.
        unsafe { self.ctx.device.CreateUnorderedAccessView(buf, None, Some(&d), self.cpu(at)) };
    }

    /// A `StructuredBuffer<uint>` view of `n` entries from entry `first`
    /// (naga's sampler index buffers).
    pub fn srv_u32s(&self, at: u32, buf: &ID3D12Resource, first: u32, n: u32) {
        let d = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_UNKNOWN,
            ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Buffer: D3D12_BUFFER_SRV { FirstElement: first as u64, NumElements: n.max(1), StructureByteStride: 4, Flags: D3D12_BUFFER_SRV_FLAG_NONE },
            },
        };
        // SAFETY: as above.
        unsafe { self.ctx.device.CreateShaderResourceView(buf, Some(&d), self.cpu(at)) };
    }
}

impl Drop for Table {
    fn drop(&mut self) {
        if self.len > 0 {
            self.ctx.heaps.give_views(self.first, self.len, crate::descriptors::ViewUse::Table);
        }
    }
}

/// Entries of the shared sampler index buffer (u32 heap indices), handed
/// out in ranges that bind groups keep until dropped.
pub struct IndexPool {
    pub buf: Buffer,
    cap: u32,
    free: Mutex<Vec<(u32, u32)>>,
}

impl IndexPool {
    pub fn new(ctx: &Arc<Context>, cap: u32) -> Result<Self> {
        let buf = Buffer::new(ctx, cap as u64 * 4, BufferHeap::Upload, false, "sampler indices")?;
        Ok(IndexPool { buf, cap, free: Mutex::new(vec![(0, cap)]) })
    }

    /// A range of `n` entries holding `values`.
    pub fn alloc(&self, values: &[u32]) -> Result<u32> {
        let n = values.len() as u32;
        let start = {
            let mut f = self.free.lock().unwrap();
            let i = f.iter().position(|r| r.1 >= n).ok_or(Error::Descriptors("sampler index"))?;
            let s = f[i].0;
            f[i].0 += n;
            f[i].1 -= n;
            if f[i].1 == 0 {
                f.remove(i);
            }
            s
        };
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.buf.write(start as u64 * 4, &bytes);
        Ok(start)
    }

    pub fn free(&self, start: u32, n: u32) {
        let mut f = self.free.lock().unwrap();
        let at = f.partition_point(|r| r.0 < start);
        f.insert(at, (start, n));
        if at + 1 < f.len() && f[at].0 + f[at].1 == f[at + 1].0 {
            f[at].1 += f[at + 1].1;
            f.remove(at + 1);
        }
        if at > 0 && f[at - 1].0 + f[at - 1].1 == f[at].0 {
            f[at - 1].1 += f[at].1;
            f.remove(at);
        }
    }

    pub fn capacity(&self) -> u32 {
        self.cap
    }
}

// ---------------------------------------------------------------------------
// Root signatures and pipelines
// ---------------------------------------------------------------------------

/// A descriptor range of a table parameter.
#[derive(Clone, Copy, Debug)]
pub struct Range {
    pub ty: D3D12_DESCRIPTOR_RANGE_TYPE,
    pub count: u32,
    pub register: u32,
    pub space: u32,
    pub offset: u32,
}

/// One root parameter.
#[derive(Clone, Debug)]
pub enum RootParam {
    /// Root constants at `register, space254`: `var<immediate>` words at
    /// b0, naga's first-vertex/first-instance constants at b1.
    Constants { register: u32, words: u32 },
    /// The global sampler heap (naga's `nagaSamplerHeap` and
    /// `nagaComparisonSamplerHeap`).
    SamplerHeap,
    /// A table of the view heap.
    Table(Vec<Range>),
    /// Root constant buffer / raw read-only / raw read-write view.
    Cbv { register: u32, space: u32 },
    Srv { register: u32, space: u32 },
    Uav { register: u32, space: u32 },
}

/// A root signature.
pub fn root_signature(ctx: &Context, params: &[RootParam], graphics: bool) -> Result<ID3D12RootSignature> {
    let sampler_ranges = [0u32, 1].map(|space| D3D12_DESCRIPTOR_RANGE {
        RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SAMPLER,
        NumDescriptors: crate::shader::SAMPLER_HEAP_SIZE,
        BaseShaderRegister: 0,
        RegisterSpace: space,
        OffsetInDescriptorsFromTableStart: 0,
    });
    let tables: Vec<Vec<D3D12_DESCRIPTOR_RANGE>> = params
        .iter()
        .map(|p| match p {
            RootParam::Table(r) => r
                .iter()
                .map(|r| D3D12_DESCRIPTOR_RANGE {
                    RangeType: r.ty,
                    NumDescriptors: r.count,
                    BaseShaderRegister: r.register,
                    RegisterSpace: r.space,
                    OffsetInDescriptorsFromTableStart: r.offset,
                })
                .collect(),
            _ => Vec::new(),
        })
        .collect();
    let all = D3D12_SHADER_VISIBILITY_ALL;
    let raw: Vec<D3D12_ROOT_PARAMETER> = params
        .iter()
        .zip(&tables)
        .map(|(p, t)| match p {
            RootParam::Constants { register, words } => D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: *register, RegisterSpace: crate::shader::IMMEDIATES_SPACE as u32, Num32BitValues: *words },
                },
                ShaderVisibility: all,
            },
            RootParam::SamplerHeap => D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: 2, pDescriptorRanges: sampler_ranges.as_ptr() },
                },
                ShaderVisibility: all,
            },
            RootParam::Table(_) => D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: t.len() as u32, pDescriptorRanges: t.as_ptr() },
                },
                ShaderVisibility: all,
            },
            RootParam::Cbv { register, space } | RootParam::Srv { register, space } | RootParam::Uav { register, space } => D3D12_ROOT_PARAMETER {
                ParameterType: match p {
                    RootParam::Cbv { .. } => D3D12_ROOT_PARAMETER_TYPE_CBV,
                    RootParam::Srv { .. } => D3D12_ROOT_PARAMETER_TYPE_SRV,
                    _ => D3D12_ROOT_PARAMETER_TYPE_UAV,
                },
                Anonymous: D3D12_ROOT_PARAMETER_0 { Descriptor: D3D12_ROOT_DESCRIPTOR { ShaderRegister: *register, RegisterSpace: *space } },
                ShaderVisibility: all,
            },
        })
        .collect();
    let desc = D3D12_ROOT_SIGNATURE_DESC {
        NumParameters: raw.len() as u32,
        pParameters: if raw.is_empty() { std::ptr::null() } else { raw.as_ptr() },
        NumStaticSamplers: 0,
        pStaticSamplers: std::ptr::null(),
        Flags: if graphics { D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT } else { D3D12_ROOT_SIGNATURE_FLAG_NONE },
    };
    let mut blob = None;
    let mut err = None;
    // SAFETY: `desc` and every array it points at live through the call.
    let r = unsafe { D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, Some(&mut err)) };
    if let Err(e) = r {
        // SAFETY: the error blob holds text.
        let text = err
            .map(|b: ID3DBlob| unsafe { String::from_utf8_lossy(std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize())).into_owned() })
            .unwrap_or_default();
        return Err(Error::Dx("D3D12SerializeRootSignature", format!("{e}: {text}")));
    }
    let blob: ID3DBlob = blob.ok_or_else(|| Error::Dx("D3D12SerializeRootSignature", "no blob".into()))?;
    // SAFETY: the blob is a serialized root signature of that size.
    let bytes = unsafe { std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize()) };
    // SAFETY: as above.
    let root: ID3D12RootSignature = unsafe { ctx.device.CreateRootSignature(0, bytes) }.ctx("CreateRootSignature")?;
    crate::pso_cache::note_root(&root, bytes);
    Ok(root)
}

/// One vertex attribute.
#[derive(Clone, Copy, Debug)]
pub struct Attribute {
    pub location: u32,
    pub format: DXGI_FORMAT,
    pub slot: u32,
    pub offset: u32,
    pub per_instance: bool,
}

/// Everything a graphics pipeline state needs.
pub struct GraphicsPso<'a> {
    pub root: &'a ID3D12RootSignature,
    pub vs: &'a [u8],
    pub ps: Option<&'a [u8]>,
    pub attributes: &'a [Attribute],
    pub topology: D3D12_PRIMITIVE_TOPOLOGY_TYPE,
    /// Colour targets: format and blend state.
    pub targets: &'a [(DXGI_FORMAT, D3D12_RENDER_TARGET_BLEND_DESC)],
    pub depth_format: DXGI_FORMAT,
    pub depth: D3D12_DEPTH_STENCIL_DESC,
    pub raster: D3D12_RASTERIZER_DESC,
    pub strip_cut: D3D12_INDEX_BUFFER_STRIP_CUT_VALUE,
}

pub fn graphics_pso(ctx: &Context, d: &GraphicsPso) -> Result<ID3D12PipelineState> {
    let elements: Vec<D3D12_INPUT_ELEMENT_DESC> = d
        .attributes
        .iter()
        .map(|a| D3D12_INPUT_ELEMENT_DESC {
            // naga names vertex inputs LOC<location>.
            SemanticName: PCSTR(c"LOC".as_ptr() as *const u8),
            SemanticIndex: a.location,
            Format: a.format,
            InputSlot: a.slot,
            AlignedByteOffset: a.offset,
            InputSlotClass: if a.per_instance { D3D12_INPUT_CLASSIFICATION_PER_INSTANCE_DATA } else { D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA },
            InstanceDataStepRate: if a.per_instance { 1 } else { 0 },
        })
        .collect();
    let mut blend = D3D12_BLEND_DESC { AlphaToCoverageEnable: false.into(), IndependentBlendEnable: true.into(), ..Default::default() };
    let mut formats = [DXGI_FORMAT_UNKNOWN; 8];
    for (i, (f, b)) in d.targets.iter().enumerate().take(8) {
        blend.RenderTarget[i] = *b;
        formats[i] = *f;
    }
    let mut desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
        // SAFETY: borrowed COM pointer of the same layout; never released by
        // the struct (ManuallyDrop) and alive through the call.
        pRootSignature: unsafe { std::mem::transmute_copy(d.root) },
        VS: D3D12_SHADER_BYTECODE { pShaderBytecode: d.vs.as_ptr() as *const _, BytecodeLength: d.vs.len() },
        PS: d.ps.map(|p| D3D12_SHADER_BYTECODE { pShaderBytecode: p.as_ptr() as *const _, BytecodeLength: p.len() }).unwrap_or_default(),
        BlendState: blend,
        SampleMask: u32::MAX,
        RasterizerState: d.raster,
        DepthStencilState: d.depth,
        InputLayout: D3D12_INPUT_LAYOUT_DESC {
            pInputElementDescs: if elements.is_empty() { std::ptr::null() } else { elements.as_ptr() },
            NumElements: elements.len() as u32,
        },
        IBStripCutValue: d.strip_cut,
        PrimitiveTopologyType: d.topology,
        NumRenderTargets: d.targets.len().min(8) as u32,
        RTVFormats: formats,
        DSVFormat: d.depth_format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        ..Default::default()
    };
    // SAFETY: every struct and array above lives through the call.
    unsafe { crate::pso_cache::graphics(&ctx.device, &mut desc) }.ctx("CreateGraphicsPipelineState")
}

pub fn compute_pso(ctx: &Context, root: &ID3D12RootSignature, cs: &[u8]) -> Result<ID3D12PipelineState> {
    let mut desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
        // SAFETY: as in `graphics_pso`.
        pRootSignature: unsafe { std::mem::transmute_copy(root) },
        CS: D3D12_SHADER_BYTECODE { pShaderBytecode: cs.as_ptr() as *const _, BytecodeLength: cs.len() },
        ..Default::default()
    };
    // SAFETY: as above.
    unsafe { crate::pso_cache::compute(&ctx.device, &mut desc) }.ctx("CreateComputePipelineState")
}

/// Timestamp queries.
pub struct Queries {
    pub heap: ID3D12QueryHeap,
    pub count: u32,
}

// SAFETY: free-threaded D3D12 object.
unsafe impl Send for Queries {}
unsafe impl Sync for Queries {}

impl Queries {
    pub fn timestamps(ctx: &Context, count: u32) -> Result<Self> {
        let d = D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_TIMESTAMP, Count: count.max(1), NodeMask: 0 };
        let mut heap: Option<ID3D12QueryHeap> = None;
        // SAFETY: valid device and description.
        unsafe { ctx.device.CreateQueryHeap(&d, &mut heap) }.ctx("CreateQueryHeap")?;
        Ok(Queries { heap: heap.ok_or_else(|| Error::Dx("CreateQueryHeap", "nothing".into()))?, count })
    }
}

// ---------------------------------------------------------------------------
// Recording
// ---------------------------------------------------------------------------

/// Texture layouts `sor-gpu` uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Contents don't matter (a fresh texture).
    Undefined,
    /// Present / legacy `COMMON` (swapchain buffers between frames, and
    /// what legacy-barrier code outside sor-gpu takes).
    Common,
    /// Where every sor-gpu texture rests: reads, storage, copies.
    Rest,
    RenderTarget,
    DepthWrite,
}

impl Layout {
    fn raw(self) -> D3D12_BARRIER_LAYOUT {
        match self {
            Layout::Undefined => D3D12_BARRIER_LAYOUT_UNDEFINED,
            Layout::Common => D3D12_BARRIER_LAYOUT_COMMON,
            Layout::Rest => D3D12_BARRIER_LAYOUT_DIRECT_QUEUE_COMMON,
            Layout::RenderTarget => D3D12_BARRIER_LAYOUT_RENDER_TARGET,
            Layout::DepthWrite => D3D12_BARRIER_LAYOUT_DEPTH_STENCIL_WRITE,
        }
    }

    fn access(self) -> D3D12_BARRIER_ACCESS {
        match self {
            Layout::Undefined => D3D12_BARRIER_ACCESS_NO_ACCESS,
            // Any access the layout and the resource's flags allow (UAV
            // only on storage textures).
            Layout::Common | Layout::Rest => D3D12_BARRIER_ACCESS_COMMON,
            Layout::RenderTarget => D3D12_BARRIER_ACCESS_RENDER_TARGET,
            // WRITE covers depth reads too (READ is not allowed in this layout).
            Layout::DepthWrite => D3D12_BARRIER_ACCESS_DEPTH_STENCIL_WRITE,
        }
    }

    fn sync(self) -> D3D12_BARRIER_SYNC {
        match self {
            Layout::Undefined => D3D12_BARRIER_SYNC_NONE,
            _ => D3D12_BARRIER_SYNC_ALL,
        }
    }
}

/// A colour target of [`Rec::targets`].
pub struct Target {
    pub rtv: D3D12_CPU_DESCRIPTOR_HANDLE,
    pub clear: Option<[f32; 4]>,
}

/// Recording into one list. Every object passed must stay alive until
/// the list has finished on the GPU (sor-gpu's contract).
pub struct Rec<'a> {
    pub ctx: &'a Context,
    pub list: &'a List,
}

fn borrow<T: Interface>(r: &T) -> ManuallyDrop<Option<T>> {
    // SAFETY: a borrowed COM pointer of the same layout, never released
    // (ManuallyDrop) and alive while the call that reads it runs.
    ManuallyDrop::new(Some(unsafe { std::mem::transmute_copy(r) }))
}

impl Rec<'_> {
    /// Everything before finishes (and its writes are visible) before
    /// anything after.
    pub fn barrier(&self) {
        let g = [D3D12_GLOBAL_BARRIER {
            SyncBefore: D3D12_BARRIER_SYNC_ALL,
            SyncAfter: D3D12_BARRIER_SYNC_ALL,
            AccessBefore: D3D12_BARRIER_ACCESS_COMMON,
            AccessAfter: D3D12_BARRIER_ACCESS_COMMON,
        }];
        let group = [D3D12_BARRIER_GROUP {
            Type: D3D12_BARRIER_TYPE_GLOBAL,
            NumBarriers: 1,
            Anonymous: D3D12_BARRIER_GROUP_0 { pGlobalBarriers: g.as_ptr() },
        }];
        // SAFETY: recording list; the barrier array lives through the call.
        unsafe { self.list.Barrier(&group) };
    }

    /// Sets the shader-visible heaps again (after an SDK recorded into the
    /// list with heaps of its own).
    pub fn heaps(&self) {
        // SAFETY: recording list; the heaps live as long as the context.
        unsafe { self.list.SetDescriptorHeaps(&self.ctx.shader_heaps()) };
    }

    /// Moves textures between layouts (one barrier group): whole textures
    /// (`None`) or one subresource (`Some([mip, layer, planes])`, all planes
    /// of that mip and layer).
    pub fn layouts(&self, moves: &[(&ID3D12Resource, Option<[u32; 3]>, Layout, Layout)]) {
        layouts_on(self.list, moves)
    }
}

/// [`Rec::layouts`] on any recording list (`cmd::transition_raw` in the
/// enhanced-barrier model).
pub fn layouts_on(list: &List, moves: &[(&ID3D12Resource, Option<[u32; 3]>, Layout, Layout)]) {
    {
        if moves.is_empty() {
            return;
        }
        let range = |sub: &Option<[u32; 3]>| match sub {
            None => D3D12_BARRIER_SUBRESOURCE_RANGE { IndexOrFirstMipLevel: u32::MAX, ..Default::default() },
            Some([mip, layer, planes]) => D3D12_BARRIER_SUBRESOURCE_RANGE {
                IndexOrFirstMipLevel: *mip,
                NumMipLevels: 1,
                FirstArraySlice: *layer,
                NumArraySlices: 1,
                FirstPlane: 0,
                NumPlanes: (*planes).max(1),
            },
        };
        let bars: Vec<D3D12_TEXTURE_BARRIER> = moves
            .iter()
            .map(|(r, sub, from, to)| D3D12_TEXTURE_BARRIER {
                SyncBefore: from.sync(),
                SyncAfter: to.sync(),
                AccessBefore: from.access(),
                AccessAfter: to.access(),
                LayoutBefore: from.raw(),
                LayoutAfter: to.raw(),
                pResource: borrow(*r),
                Subresources: range(sub),
                Flags: if *from == Layout::Undefined { D3D12_TEXTURE_BARRIER_FLAG_DISCARD } else { D3D12_TEXTURE_BARRIER_FLAG_NONE },
            })
            .collect();
        let group = [D3D12_BARRIER_GROUP {
            Type: D3D12_BARRIER_TYPE_TEXTURE,
            NumBarriers: bars.len() as u32,
            Anonymous: D3D12_BARRIER_GROUP_0 { pTextureBarriers: bars.as_ptr() },
        }];
        // SAFETY: as in `barrier`; the resources are live.
        unsafe { list.Barrier(&group) };
    }
}

impl Rec<'_> {

    /// Binds render targets, clears what asks for it, full viewport and
    /// scissor of `extent`.
    pub fn targets(&self, colors: &[Target], depth: Option<(D3D12_CPU_DESCRIPTOR_HANDLE, Option<f32>)>, extent: (u32, u32)) {
        let rtvs: Vec<D3D12_CPU_DESCRIPTOR_HANDLE> = colors.iter().map(|c| c.rtv).collect();
        let dsv = depth.map(|d| d.0);
        // SAFETY: recording; the views are live, their textures in the
        // target layouts (the caller moved them).
        unsafe {
            self.list.OMSetRenderTargets(
                rtvs.len() as u32,
                if rtvs.is_empty() { None } else { Some(rtvs.as_ptr()) },
                false,
                dsv.as_ref().map(|d| d as *const _),
            );
            for c in colors {
                if let Some(v) = c.clear {
                    self.list.ClearRenderTargetView(c.rtv, &v, None);
                }
            }
            if let Some((h, Some(z))) = depth {
                self.list.ClearDepthStencilView(h, D3D12_CLEAR_FLAG_DEPTH, z, 0, None);
            }
        }
        self.viewport(0.0, 0.0, extent.0 as f32, extent.1 as f32, 0.0, 1.0);
        self.scissor(0, 0, extent.0, extent.1);
    }

    pub fn viewport(&self, x: f32, y: f32, w: f32, h: f32, min_depth: f32, max_depth: f32) {
        // SAFETY: recording list.
        unsafe { self.list.RSSetViewports(&[D3D12_VIEWPORT { TopLeftX: x, TopLeftY: y, Width: w, Height: h, MinDepth: min_depth, MaxDepth: max_depth }]) };
    }

    pub fn scissor(&self, x: u32, y: u32, w: u32, h: u32) {
        let r = windows::Win32::Foundation::RECT { left: x as i32, top: y as i32, right: (x + w) as i32, bottom: (y + h) as i32 };
        // SAFETY: recording list.
        unsafe { self.list.RSSetScissorRects(&[r]) };
    }

    pub fn blend_factor(&self, c: [f32; 4]) {
        // SAFETY: recording list.
        unsafe { self.list.OMSetBlendFactor(Some(&c)) };
    }

    /// Sets a pipeline state and its root signature (and the sampler heap
    /// table at root parameter `sampler_param`).
    pub fn pipeline(&self, pso: &ID3D12PipelineState, root: &ID3D12RootSignature, compute: bool, topology: D3D_PRIMITIVE_TOPOLOGY, sampler_param: Option<u32>) {
        // SAFETY: recording list; live objects.
        unsafe {
            self.list.SetPipelineState(pso);
            if compute {
                self.list.SetComputeRootSignature(root);
                if let Some(p) = sampler_param {
                    self.list.SetComputeRootDescriptorTable(p, self.ctx.heaps.samplers.gpu(0));
                }
            } else {
                self.list.SetGraphicsRootSignature(root);
                self.list.IASetPrimitiveTopology(topology);
                if let Some(p) = sampler_param {
                    self.list.SetGraphicsRootDescriptorTable(p, self.ctx.heaps.samplers.gpu(0));
                }
            }
        }
    }

    pub fn table(&self, compute: bool, param: u32, h: D3D12_GPU_DESCRIPTOR_HANDLE) {
        // SAFETY: recording, after `pipeline`; the table is in the bound heap.
        unsafe {
            if compute {
                self.list.SetComputeRootDescriptorTable(param, h);
            } else {
                self.list.SetGraphicsRootDescriptorTable(param, h);
            }
        }
    }

    /// A root view: 0 = constant buffer, 1 = read-only raw, 2 = read-write raw.
    pub fn root_view(&self, compute: bool, param: u32, kind: u8, address: u64) {
        // SAFETY: recording, after `pipeline`; a live buffer's address.
        unsafe {
            match (compute, kind) {
                (false, 0) => self.list.SetGraphicsRootConstantBufferView(param, address),
                (false, 1) => self.list.SetGraphicsRootShaderResourceView(param, address),
                (false, _) => self.list.SetGraphicsRootUnorderedAccessView(param, address),
                (true, 0) => self.list.SetComputeRootConstantBufferView(param, address),
                (true, 1) => self.list.SetComputeRootShaderResourceView(param, address),
                (true, _) => self.list.SetComputeRootUnorderedAccessView(param, address),
            }
        }
    }

    pub fn constants(&self, compute: bool, param: u32, words: &[u32]) {
        // SAFETY: recording, after `pipeline`; `words` lives through the call.
        unsafe {
            if compute {
                self.list.SetComputeRoot32BitConstants(param, words.len() as u32, words.as_ptr() as *const _, 0);
            } else {
                self.list.SetGraphicsRoot32BitConstants(param, words.len() as u32, words.as_ptr() as *const _, 0);
            }
        }
    }

    pub fn vertex_buffer(&self, slot: u32, address: u64, size: u64, stride: u32) {
        let v = D3D12_VERTEX_BUFFER_VIEW { BufferLocation: address, SizeInBytes: size.min(u32::MAX as u64) as u32, StrideInBytes: stride };
        // SAFETY: recording; a live buffer's range.
        unsafe { self.list.IASetVertexBuffers(slot, Some(&[v])) };
    }

    pub fn index_buffer(&self, address: u64, size: u64, u32_indices: bool) {
        let v = D3D12_INDEX_BUFFER_VIEW {
            BufferLocation: address,
            SizeInBytes: size.min(u32::MAX as u64) as u32,
            Format: if u32_indices { DXGI_FORMAT_R32_UINT } else { DXGI_FORMAT_R16_UINT },
        };
        // SAFETY: as above.
        unsafe { self.list.IASetIndexBuffer(Some(&v)) };
    }

    pub fn draw(&self, vertices: u32, instances: u32, first_vertex: u32, first_instance: u32) {
        // SAFETY: recording with a pipeline bound.
        unsafe { self.list.DrawInstanced(vertices, instances, first_vertex, first_instance) };
    }

    pub fn draw_indexed(&self, indices: u32, instances: u32, first_index: u32, base_vertex: i32, first_instance: u32) {
        // SAFETY: as above.
        unsafe { self.list.DrawIndexedInstanced(indices, instances, first_index, base_vertex, first_instance) };
    }

    pub fn dispatch(&self, x: u32, y: u32, z: u32) {
        // SAFETY: recording with a compute pipeline bound.
        unsafe { self.list.Dispatch(x, y, z) };
    }

    pub fn copy_buffer(&self, src: &ID3D12Resource, src_offset: u64, dst: &ID3D12Resource, dst_offset: u64, size: u64) {
        // SAFETY: recording; live buffers, ranges inside them.
        unsafe { self.list.CopyBufferRegion(dst, dst_offset, src, src_offset, size) };
    }

    /// Copies a box between texture subresources.
    #[allow(clippy::too_many_arguments)]
    pub fn copy_texture(&self, src: &ID3D12Resource, src_sub: u32, src_xy: [u32; 2], dst: &ID3D12Resource, dst_sub: u32, dst_xy: [u32; 2], size: [u32; 2]) {
        let s = D3D12_TEXTURE_COPY_LOCATION {
            pResource: borrow(src),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: src_sub },
        };
        let d = D3D12_TEXTURE_COPY_LOCATION {
            pResource: borrow(dst),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: dst_sub },
        };
        let b = D3D12_BOX { left: src_xy[0], top: src_xy[1], front: 0, right: src_xy[0] + size[0], bottom: src_xy[1] + size[1], back: 1 };
        // SAFETY: recording; live textures in copy-capable layouts.
        unsafe { self.list.CopyTextureRegion(&d, dst_xy[0], dst_xy[1], 0, &s, Some(&b)) };
    }

    /// Copies rows of a buffer (at `offset`, a multiple of 512; rows
    /// `row_pitch` apart, a multiple of 256) into a texture subresource.
    #[allow(clippy::too_many_arguments)]
    pub fn buffer_to_texture(&self, buf: &ID3D12Resource, offset: u64, row_pitch: u32, format: DXGI_FORMAT, dst: &ID3D12Resource, sub: u32, xy: [u32; 2], size: [u32; 2]) {
        let b = D3D12_TEXTURE_COPY_LOCATION {
            pResource: borrow(buf),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: offset,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: copy_format(format), Width: size[0], Height: size[1], Depth: 1, RowPitch: row_pitch },
                },
            },
        };
        let t = D3D12_TEXTURE_COPY_LOCATION {
            pResource: borrow(dst),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: sub },
        };
        // SAFETY: recording; live resources; the footprint fits the buffer.
        unsafe { self.list.CopyTextureRegion(&t, xy[0], xy[1], 0, &b, None) };
    }

    /// Copies a box of a texture subresource into buffer rows (as
    /// [`Rec::buffer_to_texture`]).
    #[allow(clippy::too_many_arguments)]
    pub fn texture_to_buffer(&self, src: &ID3D12Resource, sub: u32, xy: [u32; 2], size: [u32; 2], format: DXGI_FORMAT, buf: &ID3D12Resource, offset: u64, row_pitch: u32) {
        let b = D3D12_TEXTURE_COPY_LOCATION {
            pResource: borrow(buf),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: offset,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: copy_format(format), Width: size[0], Height: size[1], Depth: 1, RowPitch: row_pitch },
                },
            },
        };
        let t = D3D12_TEXTURE_COPY_LOCATION {
            pResource: borrow(src),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: sub },
        };
        let bx = D3D12_BOX { left: xy[0], top: xy[1], front: 0, right: xy[0] + size[0], bottom: xy[1] + size[1], back: 1 };
        // SAFETY: as above.
        unsafe { self.list.CopyTextureRegion(&b, 0, 0, 0, &t, Some(&bx)) };
    }

    /// Clears a colour target view's rectangle (whole view).
    pub fn clear_rt(&self, rtv: D3D12_CPU_DESCRIPTOR_HANDLE, c: [f32; 4]) {
        // SAFETY: recording; the texture is in RENDER_TARGET.
        unsafe { self.list.ClearRenderTargetView(rtv, &c, None) };
    }

    pub fn timestamp(&self, q: &Queries, index: u32) {
        // SAFETY: recording; index < count.
        unsafe { self.list.EndQuery(&q.heap, D3D12_QUERY_TYPE_TIMESTAMP, index) };
    }

    pub fn resolve(&self, q: &Queries, first: u32, count: u32, dst: &ID3D12Resource, offset: u64) {
        // SAFETY: recording; `dst` is a buffer with room (offset multiple of 8).
        unsafe { self.list.ResolveQueryData(&q.heap, D3D12_QUERY_TYPE_TIMESTAMP, first, count, dst, offset) };
    }
}

/// The topology to set on a list for a pipeline's primitive type.
pub fn topology(t: D3D12_PRIMITIVE_TOPOLOGY_TYPE, strip: bool) -> D3D_PRIMITIVE_TOPOLOGY {
    match (t, strip) {
        (D3D12_PRIMITIVE_TOPOLOGY_TYPE_POINT, _) => D3D_PRIMITIVE_TOPOLOGY_POINTLIST,
        (D3D12_PRIMITIVE_TOPOLOGY_TYPE_LINE, false) => D3D_PRIMITIVE_TOPOLOGY_LINELIST,
        (D3D12_PRIMITIVE_TOPOLOGY_TYPE_LINE, true) => D3D_PRIMITIVE_TOPOLOGY_LINESTRIP,
        (_, true) => D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP,
        _ => D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
    }
}

/// Copy footprints need rows 256 bytes apart and placements at 512.
pub const ROW_ALIGN: u32 = D3D12_TEXTURE_DATA_PITCH_ALIGNMENT;
pub const PLACE_ALIGN: u64 = D3D12_TEXTURE_DATA_PLACEMENT_ALIGNMENT as u64;
