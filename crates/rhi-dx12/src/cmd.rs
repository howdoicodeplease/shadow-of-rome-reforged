//! Command recording helpers: one-shot submits, frames in flight, state
//! transitions, copies and render target setup.

use crate::context::{wait_fence, Event};
use crate::resource::{texel_size, Buffer, Extent, Image};
use crate::{Context, DxCtx, Result};
use std::mem::ManuallyDrop;
use std::sync::Arc;
use windows::core::Interface;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

/// A command list being recorded.
pub type CommandList = ID3D12GraphicsCommandList;

impl Context {
    /// Records with `f`, submits, and waits. For uploads, read-backs and
    /// tests, not for per-frame work (use [`Frames`]).
    pub fn submit_now(&self, f: impl FnOnce(&CommandList)) -> Result<()> {
        let one = self.oneshot.lock().unwrap();
        let (ca, cl) = (&one.0, &one.1);
        // SAFETY: the lock makes us the only user; the last use finished
        // (submit_now always waits).
        unsafe {
            ca.Reset().ctx("CommandAllocator::Reset")?;
            cl.Reset(ca, None).ctx("CommandList::Reset")?;
        }
        f(cl);
        // SAFETY: recorded above.
        unsafe { cl.Close() }.ctx("CommandList::Close")?;
        let list = Some(cl.cast::<ID3D12CommandList>().ctx("cast")?);
        // SAFETY: closed list on our queue.
        unsafe { self.queue.ExecuteCommandLists(&[list]) };
        let v = self.signal()?;
        wait_fence(&self.fence, &self.event, v)?;
        self.check_validation()
    }
}

/// One state of a resource, named as in `rhi-vk` so passes read the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Use {
    pub state: D3D12_RESOURCE_STATES,
}

impl Use {
    pub const UNDEFINED: Use = Use { state: D3D12_RESOURCE_STATE_COMMON };
    pub const COLOR_TARGET: Use = Use { state: D3D12_RESOURCE_STATE_RENDER_TARGET };
    pub const DEPTH_TARGET: Use = Use { state: D3D12_RESOURCE_STATE_DEPTH_WRITE };
    pub const SAMPLED: Use = Use {
        state: D3D12_RESOURCE_STATES(D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE.0 | D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE.0),
    };
    pub const STORAGE: Use = Use { state: D3D12_RESOURCE_STATE_UNORDERED_ACCESS };
    pub const COPY_SRC: Use = Use { state: D3D12_RESOURCE_STATE_COPY_SOURCE };
    pub const COPY_DST: Use = Use { state: D3D12_RESOURCE_STATE_COPY_DEST };
    pub const PRESENT: Use = Use { state: D3D12_RESOURCE_STATE_PRESENT };
}

/// On: [`transition_raw`] records enhanced barriers (layouts) instead of
/// legacy state changes. Set when the device belongs to sor-gpu's Direct3D
/// 12 backend, whose textures rest in `DIRECT_QUEUE_COMMON`
/// (`gpu::Layout::Rest`): there, every read, storage and copy state below is
/// that resting layout, so native code hands textures back as sor-gpu
/// expects them.
static LAYOUTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn use_layouts(on: bool) {
    LAYOUTS.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn layouts_on() -> bool {
    LAYOUTS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The layout standing for a legacy state in the enhanced model.
fn layout_of(u: Use, before: bool) -> crate::gpu::Layout {
    use crate::gpu::Layout;
    if u == Use::COLOR_TARGET {
        Layout::RenderTarget
    } else if u == Use::DEPTH_TARGET {
        Layout::DepthWrite
    } else if u == Use::UNDEFINED {
        // COMMON (= PRESENT = "undefined" here): contents are not kept
        // when leaving it (fresh images); entering it is the present layout.
        if before { Layout::Undefined } else { Layout::Common }
    } else {
        Layout::Rest
    }
}

fn transition_layouts(cl: &CommandList, resource: &ID3D12Resource, from: Use, to: Use) {
    if from == to && to != Use::STORAGE {
        return;
    }
    let Ok(list) = cl.cast::<crate::gpu::List>() else {
        eprintln!("rhi-dx12: no enhanced barriers on this list");
        return;
    };
    let (a, b) = (layout_of(from, true), layout_of(to, false));
    if a == b {
        // Same layout (two read/storage/copy uses): order the accesses.
        let g = [D3D12_GLOBAL_BARRIER {
            SyncBefore: D3D12_BARRIER_SYNC_ALL,
            SyncAfter: D3D12_BARRIER_SYNC_ALL,
            AccessBefore: D3D12_BARRIER_ACCESS_COMMON,
            AccessAfter: D3D12_BARRIER_ACCESS_COMMON,
        }];
        let group = [D3D12_BARRIER_GROUP { Type: D3D12_BARRIER_TYPE_GLOBAL, NumBarriers: 1, Anonymous: D3D12_BARRIER_GROUP_0 { pGlobalBarriers: g.as_ptr() } }];
        // SAFETY: recording list; the array lives through the call.
        unsafe { list.Barrier(&group) };
        return;
    }
    crate::gpu::layouts_on(&list, &[(resource, None, a, b)]);
}

/// Records a state change of every subresource of `image`.
pub fn transition(_ctx: &Context, cl: &CommandList, image: &Image, from: Use, to: Use) {
    transition_raw(cl, &image.raw, from, to);
}

/// [`transition`] for a resource we do not own (a swap chain buffer, wgpu's
/// or an SDK's). Same state on both sides of a storage use is a UAV
/// barrier; otherwise same state does nothing.
pub fn transition_raw(cl: &CommandList, resource: &ID3D12Resource, from: Use, to: Use) {
    if LAYOUTS.load(std::sync::atomic::Ordering::Relaxed) {
        return transition_layouts(cl, resource, from, to);
    }
    let barrier = if from == to {
        if to != Use::STORAGE {
            return;
        }
        D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                UAV: ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER {
                    // SAFETY: borrowed COM pointer (same layout); never released
                    // by the barrier (ManuallyDrop) and alive through the call.
                    pResource: unsafe { std::mem::transmute_copy(resource) },
                }),
            },
        }
    } else {
        D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    // SAFETY: as above.
                    pResource: unsafe { std::mem::transmute_copy(resource) },
                    Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                    StateBefore: from.state,
                    StateAfter: to.state,
                }),
            },
        }
    };
    // SAFETY: `cl` is recording; the barrier names a live resource.
    unsafe { cl.ResourceBarrier(&[barrier]) };
}

/// Bytes per row of an image's copy to or from a buffer (D3D12 wants rows
/// 256-byte aligned, so this is not always width * texel size).
pub fn row_pitch(image: &Image) -> u32 {
    (image.extent.width * texel_size(image.format)).div_ceil(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT) * D3D12_TEXTURE_DATA_PITCH_ALIGNMENT
}

/// Bytes a buffer needs to hold mip 0 of `image` at [`row_pitch`].
pub fn copy_size(image: &Image) -> u64 {
    row_pitch(image) as u64 * image.extent.height as u64
}

fn locations(image: &Image, buffer: &Buffer) -> (D3D12_TEXTURE_COPY_LOCATION, D3D12_TEXTURE_COPY_LOCATION) {
    let tex = D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: borrowed COM pointer, as in `transition_raw`.
        pResource: unsafe { std::mem::transmute_copy(&image.raw) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    let fmt = match image.format {
        DXGI_FORMAT_D32_FLOAT => DXGI_FORMAT_R32_TYPELESS,
        DXGI_FORMAT_D16_UNORM => DXGI_FORMAT_R16_TYPELESS,
        f => f,
    };
    let buf = D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: as above.
        pResource: unsafe { std::mem::transmute_copy(&buffer.raw) },
        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
            PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                Offset: 0,
                Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                    Format: fmt,
                    Width: image.extent.width,
                    Height: image.extent.height,
                    Depth: 1,
                    RowPitch: row_pitch(image),
                },
            },
        },
    };
    (tex, buf)
}

/// Copies a buffer of rows at [`row_pitch`] into mip 0 of `image` (which
/// must be in `COPY_DST`).
pub fn copy_buffer_to_image(_ctx: &Context, cl: &CommandList, src: &Buffer, image: &Image) {
    let (tex, buf) = locations(image, src);
    // SAFETY: recording; both resources live; locations describe them.
    unsafe { cl.CopyTextureRegion(&tex, 0, 0, 0, &buf, None) };
}

/// Copies mip 0 of `image` (in `COPY_SRC`) into `dst`, rows at
/// [`row_pitch`].
pub fn copy_image_to_buffer(_ctx: &Context, cl: &CommandList, image: &Image, dst: &Buffer) {
    let (tex, buf) = locations(image, dst);
    // SAFETY: as above.
    unsafe { cl.CopyTextureRegion(&buf, 0, 0, 0, &tex, None) };
}

/// Copies the shared area of `src` into `dst` (both in `COPY_SRC` /
/// `COPY_DST`; formats should match). Mip 0 only.
pub fn copy_image(_ctx: &Context, cl: &CommandList, src: &Image, dst: &Image) {
    let src_loc = D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: borrowed COM pointer, as in `transition_raw`.
        pResource: unsafe { std::mem::transmute_copy(&src.raw) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    let dst_loc = D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: as above.
        pResource: unsafe { std::mem::transmute_copy(&dst.raw) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    let region = D3D12_BOX {
        left: 0,
        top: 0,
        front: 0,
        right: src.extent.width.min(dst.extent.width) as u32,
        bottom: src.extent.height.min(dst.extent.height) as u32,
        back: 1,
    };
    // SAFETY: recording; both resources live and in the copy states.
    unsafe { cl.CopyTextureRegion(&dst_loc, 0, 0, 0, &src_loc, Some(&region)) };
}

/// Copies `size` bytes between buffers (the caller puts the writes before
/// the later reads).
pub fn copy_buffer(_ctx: &Context, cl: &CommandList, src: &Buffer, dst: &Buffer, size: u64) {
    let n = size.min(src.size).min(dst.size);
    // SAFETY: recording; both buffers live.
    unsafe { cl.CopyBufferRegion(&dst.raw, 0, &src.raw, 0, n) };
}

/// Removes the row padding of a read-back image: tightly packed rows.
pub fn unpad(image: &Image, data: &[u8]) -> Vec<u8> {
    let pitch = row_pitch(image) as usize;
    let row = (image.extent.width * texel_size(image.format)) as usize;
    (0..image.extent.height as usize).flat_map(|y| data[y * pitch..y * pitch + row].iter().copied()).collect()
}

/// What a render pass draws into.
pub struct Targets<'a> {
    /// Colour targets (render target views) and their clear colour (None
    /// keeps the contents).
    pub color: &'a [(D3D12_CPU_DESCRIPTOR_HANDLE, Option<[f32; 4]>)],
    /// Depth target and its clear depth (None keeps the contents).
    pub depth: Option<(D3D12_CPU_DESCRIPTOR_HANDLE, Option<f32>)>,
    pub extent: Extent,
}

/// Sets the targets, clears what asks for it, and sets a full viewport and
/// scissor. No flip: D3D's clip space already matches wgpu's.
pub fn begin_rendering(_ctx: &Context, cl: &CommandList, t: &Targets) {
    let rtvs: Vec<D3D12_CPU_DESCRIPTOR_HANDLE> = t.color.iter().map(|c| c.0).collect();
    let dsv = t.depth.map(|d| d.0);
    // SAFETY: recording; the views are live and their resources are in the
    // render target / depth write states (the caller transitions them).
    unsafe {
        cl.OMSetRenderTargets(rtvs.len() as u32, if rtvs.is_empty() { None } else { Some(rtvs.as_ptr()) }, false, dsv.as_ref().map(|d| d as *const _));
        for (h, clear) in t.color {
            if let Some(c) = clear {
                cl.ClearRenderTargetView(*h, c, None);
            }
        }
        if let Some((h, Some(z))) = t.depth {
            cl.ClearDepthStencilView(h, D3D12_CLEAR_FLAG_DEPTH, z, 0, None);
        }
        cl.RSSetViewports(&[D3D12_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: t.extent.width as f32,
            Height: t.extent.height as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        }]);
        cl.RSSetScissorRects(&[windows::Win32::Foundation::RECT {
            left: 0,
            top: 0,
            right: t.extent.width as i32,
            bottom: t.extent.height as i32,
        }]);
    }
}

/// Ends a pass (nothing to do in D3D12; kept so passes read as in rhi-vk).
pub fn end_rendering(_ctx: &Context, _cl: &CommandList) {}

/// Frames in flight: an allocator and list per frame, and a fence so the
/// CPU waits only when it laps the GPU.
pub struct Frames {
    ctx: Arc<Context>,
    allocators: Vec<ID3D12CommandAllocator>,
    lists: Vec<CommandList>,
    fence: ID3D12Fence,
    event: Event,
    /// Fence value each slot's last submit signals.
    done_at: Vec<u64>,
    next_value: u64,
    slot: usize,
}

// SAFETY: used from one thread at a time (`&mut self`); D3D12 objects are
// free-threaded.
unsafe impl Send for Frames {}

impl Frames {
    pub fn new(ctx: &Arc<Context>, in_flight: usize) -> Result<Self> {
        let n = in_flight.max(1);
        let mut allocators = Vec::new();
        let mut lists = Vec::new();
        for _ in 0..n {
            // SAFETY: valid device.
            let ca: ID3D12CommandAllocator = unsafe { ctx.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT) }.ctx("CreateCommandAllocator")?;
            // SAFETY: as above; lists start open, so close them.
            let cl: CommandList = unsafe { ctx.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &ca, None) }.ctx("CreateCommandList")?;
            unsafe { cl.Close() }.ctx("Close")?;
            allocators.push(ca);
            lists.push(cl);
        }
        // SAFETY: valid device.
        let fence: ID3D12Fence = unsafe { ctx.device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.ctx("CreateFence")?;
        Ok(Frames {
            ctx: ctx.clone(),
            allocators,
            lists,
            fence,
            event: Event::new()?,
            done_at: vec![0; n],
            next_value: 1,
            slot: 0,
        })
    }

    /// Waits until the next slot's previous use is done, then opens its
    /// command list.
    pub fn begin(&mut self) -> Result<&CommandList> {
        self.slot = (self.slot + 1) % self.lists.len();
        wait_fence(&self.fence, &self.event, self.done_at[self.slot])?;
        // SAFETY: the GPU is done with this slot (waited above).
        unsafe {
            self.allocators[self.slot].Reset().ctx("CommandAllocator::Reset")?;
            self.lists[self.slot].Reset(&self.allocators[self.slot], None).ctx("CommandList::Reset")?;
        }
        Ok(&self.lists[self.slot])
    }

    /// Closes and submits the frame's commands. Returns the fence value the
    /// frame finishes at.
    pub fn submit(&mut self) -> Result<u64> {
        let cl = &self.lists[self.slot];
        // SAFETY: recorded since `begin`.
        unsafe { cl.Close() }.ctx("CommandList::Close")?;
        let list = Some(cl.cast::<ID3D12CommandList>().ctx("cast")?);
        let value = self.next_value;
        self.next_value += 1;
        // SAFETY: closed list, our queue and fence.
        unsafe {
            self.ctx.queue.ExecuteCommandLists(&[list]);
            self.ctx.queue.Signal(&self.fence, value).ctx("Signal")?;
        }
        self.done_at[self.slot] = value;
        self.ctx.check_validation()?;
        Ok(value)
    }

    /// Which slot is recording (index into per-frame resources).
    pub fn slot(&self) -> usize {
        self.slot
    }

    /// The frame fence, e.g. for an SDK that waits on it.
    /// The fence value the last [`Frames::submit`] signals (0 before any).
    pub fn last_value(&self) -> u64 {
        self.next_value - 1
    }

    pub fn fence(&self) -> &ID3D12Fence {
        &self.fence
    }

    /// Waits for every submitted frame.
    pub fn wait_all(&self) -> Result<()> {
        wait_fence(&self.fence, &self.event, self.next_value - 1)
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        let _ = self.wait_all();
    }
}
