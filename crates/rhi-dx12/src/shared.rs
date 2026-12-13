//! One D3D12 device shared with wgpu.
//!
//! While systems move off the GS path, the GS-path renderer (`sor-render`,
//! wgpu) and the native D3D12 backend draw into the same frame. wgpu opens
//! the device as usual (D3D12 has no extensions to turn on at creation,
//! unlike Vulkan), and [`Context`] takes references to the same
//! `ID3D12Device` and direct queue. COM reference counting keeps both alive
//! for as long as either side needs them.
//!
//! Rules for callers (the same as `rhi-vk`'s):
//! - Submit from the render thread: the queue is shared, and work runs in
//!   submission order across wgpu's and ours.
//! - A wgpu texture is handed over in the state wgpu last left it in. End
//!   wgpu's use of it with a render pass (it is then `RENDER_TARGET`),
//!   submit, record ours starting from [`crate::cmd::Use::COLOR_TARGET`],
//!   and leave it in the same state.

use crate::{Context, Error, Result};
use std::sync::Arc;
use windows::core::Interface;
use windows::Win32::Graphics::Direct3D12::{ID3D12InfoQueue, ID3D12Resource};
use windows::Win32::Graphics::Dxgi::IDXGIAdapter1;
use wgpu::hal::api::Dx12;

/// wgpu's device and queue, and our context on the same `ID3D12Device`.
pub struct Shared {
    /// First, so it is dropped before wgpu's device (fields drop in order).
    pub ctx: Arc<Context>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// Opens `adapter` (a D3D12 one) for wgpu with `desc`, and wraps the same
/// device and queue as a [`Context`].
pub fn open_shared(adapter: &wgpu::Adapter, desc: &wgpu::DeviceDescriptor) -> Result<Shared> {
    let raw_adapter: Option<IDXGIAdapter1> = {
        // SAFETY: read-only access to the hal adapter's DXGI adapter.
        let hal = unsafe { adapter.as_hal::<Dx12>() }.ok_or_else(|| Error::NoDevice("not a D3D12 adapter".into()))?;
        hal.raw_adapter().cast().ok()
    };
    let (device, queue) = pollster_block(adapter.request_device(desc)).map_err(|e| Error::NoDevice(e.to_string()))?;
    let (raw_device, raw_queue) = {
        // SAFETY: read-only access to the hal device; we take our own COM
        // references (clone = AddRef).
        let hal = unsafe { device.as_hal::<Dx12>() }.ok_or_else(|| Error::NoDevice("no hal device".into()))?;
        (hal.raw_device().clone(), hal.raw_queue().clone())
    };
    let mut ctx = Context::wrap(raw_device, raw_queue, raw_adapter)?;
    // Shaders as wgpu compiles them (`RHI_DX12_OWN_COMPILER=1`: this
    // crate's own choice, DXC from the SDK at -O3).
    ctx.like_wgpu = std::env::var_os("RHI_DX12_OWN_COMPILER").is_none();
    // RHI_DX12_VALIDATION=1: keep the debug layer's messages for
    // `Context::check_validation` (the layer itself is wgpu's to turn on,
    // with `wgpu::InstanceFlags::VALIDATION` on its instance).
    if std::env::var_os("RHI_DX12_VALIDATION").is_some() {
        ctx.info_queue = ctx.device.cast::<ID3D12InfoQueue>().ok();
        if let Some(q) = &ctx.info_queue {
            // SAFETY: plain setting on a live queue; keep every message.
            unsafe {
                let _ = q.SetMessageCountLimit(u64::MAX);
            }
        }
    }
    let info = adapter.get_info();
    ctx.info.name = info.name.clone();
    ctx.info.vendor_id = info.vendor;
    if let Some(a) = &ctx.adapter {
        // SAFETY: plain query.
        if let Ok(d) = unsafe { a.GetDesc1() } {
            ctx.info.video_memory = d.DedicatedVideoMemory as u64;
        }
    }
    Ok(Shared { ctx: Arc::new(ctx), device, queue })
}

/// The `ID3D12Resource` behind a wgpu texture made on a shared device.
pub fn raw_texture(texture: &wgpu::Texture) -> Option<ID3D12Resource> {
    // SAFETY: read-only access; we take our own reference.
    unsafe { texture.as_hal::<Dx12>().map(|t| t.raw_resource().clone()) }
}

/// Minimal block_on, so the crate needs no executor (wgpu's device request
/// on D3D12 completes immediately).
fn pollster_block<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context as TaskCtx, Poll, RawWaker, RawWakerVTable, Waker};
    fn noop(_: *const ()) {}
    fn clone(p: *const ()) -> RawWaker {
        RawWaker::new(p, &VTABLE)
    }
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    // SAFETY: a waker that does nothing; the vtable functions ignore the pointer.
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
    let mut cx = TaskCtx::from_waker(&waker);
    let mut f = std::pin::pin!(f);
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}
