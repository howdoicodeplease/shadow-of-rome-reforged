//! A window swapchain for D3D12: flip model, tear-free or immediate.
//!
//! The game's platform is Windows, so the handle is the `HWND` as an
//! `isize` (winit's raw handle). The swapchain is made on the context's
//! direct queue, so present is ordered after the frame's `ExecuteCommandLists`
//! without extra fences.
//!
//! Each back buffer is wrapped in an [`Image`] with an RTV; use
//! [`Swapchain::image`] / [`Image::rtv`] to render into the current one.

use crate::resource::{Image, ImageUsage};
use crate::{Context, Error, Result};
use std::sync::Arc;
use windows::core::Interface;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

/// What the current frame renders into.
#[derive(Clone, Copy, Debug)]
pub struct Acquired {
    pub image: u32,
}

/// A flip-model swapchain and its back buffers.
pub struct Swapchain {
    ctx: Arc<Context>,
    swapchain: IDXGISwapChain4,
    pub format: DXGI_FORMAT,
    pub extent: (u32, u32),
    pub vsync: bool,
    images: Vec<Image>,
}

impl Swapchain {
    /// `hwnd` is the window handle as `isize`; `vsync` picks `Present(1, 0)`
    /// and no tearing, or `Present(0, ALLOW_TEARING)` with tearing enabled.
    pub fn new(ctx: &Arc<Context>, hwnd: isize, width: u32, height: u32, vsync: bool) -> Result<Self> {
        let factory = ctx
            .factory
            .clone()
            .ok_or_else(|| Error::NoDevice("swapchain: the Context was not made by rhi-dx12".into()))?;
        let format = DXGI_FORMAT_B8G8R8A8_UNORM;
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: width.max(1),
            Height: height.max(1),
            Format: format,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            Flags: if vsync { 0 } else { DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING.0 as u32 },
        };
        // SAFETY: the queue and HWND are live; the description is complete.
        let sc = unsafe {
            factory.CreateSwapChainForHwnd(&ctx.queue, HWND(hwnd as *mut core::ffi::c_void), &desc, None, None)
        }
        .map_err(|e| Error::NoDevice(format!("CreateSwapChainForHwnd: {e}")))?;
        let sc: IDXGISwapChain4 = sc.cast().map_err(|e| Error::NoDevice(format!("swapchain 4: {e}")))?;
        let mut s = Swapchain {
            ctx: ctx.clone(),
            swapchain: sc,
            format,
            extent: (width.max(1), height.max(1)),
            vsync,
            images: Vec::new(),
        };
        s.make_images()?;
        Ok(s)
    }

    fn make_images(&mut self) -> Result<()> {
        self.images.clear();
        let count = unsafe { self.swapchain.GetDesc1() }
            .map(|d| d.BufferCount)
            .unwrap_or(2)
            .max(1);
        for i in 0..count {
            // SAFETY: index < BufferCount; the buffer belongs to the swapchain
            // (Image::from_raw does not free it).
            let raw: ID3D12Resource = unsafe { self.swapchain.GetBuffer(i) }
                .map_err(|e| Error::NoDevice(format!("GetBuffer({i}): {e}")))?;
            let img = Image::from_raw(
                &self.ctx,
                raw,
                self.format,
                self.extent.0,
                self.extent.1,
                1,
                ImageUsage::COLOR_TARGET | ImageUsage::SAMPLED,
            )?;
            self.images.push(img);
        }
        Ok(())
    }

    /// The buffer the next present will show, and the one to render into.
    pub fn acquire(&mut self) -> Acquired {
        // SAFETY: plain query on the live swapchain.
        let image = unsafe { self.swapchain.GetCurrentBackBufferIndex() };
        Acquired { image }
    }

    /// The back buffer's image (wrap in the frame's render pass).
    pub fn image(&self, a: Acquired) -> &Image {
        &self.images[a.image as usize]
    }

    /// Presents the current buffer after the frame's commands were submitted.
    pub fn present(&mut self, _a: Acquired) -> Result<()> {
        let sync = if self.vsync { 1 } else { 0 };
        let flags = if self.vsync { DXGI_PRESENT(0) } else { DXGI_PRESENT_ALLOW_TEARING };
        // SAFETY: the frame's command lists were executed before this call.
        let hr = unsafe { self.swapchain.Present(sync, flags) };
        // DXGI_STATUS_OCCLUDED (0x087A0001) is a status, not a failure.
        if hr.is_ok() || hr.0 == 0x087A_0001 {
            Ok(())
        } else if hr == DXGI_ERROR_DEVICE_REMOVED {
            Err(Error::NoDevice("device removed while presenting".into()))
        } else {
            Err(Error::NoDevice(format!("Present: {hr:?}")))
        }
    }

    /// Rebuilds the back buffers for a new size (call after the window
    /// resized; waits for the GPU).
    pub fn resize(&mut self, width: u32, height: u32, vsync: bool) -> Result<()> {
        self.ctx.wait_idle()?;
        self.images.clear();
        let flags = if vsync { DXGI_SWAP_CHAIN_FLAG(0) } else { DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING };
        // SAFETY: the GPU is idle; zero keeps the existing buffer count and
        // format.
        unsafe {
            self.swapchain
                .ResizeBuffers(0, width.max(1), height.max(1), DXGI_FORMAT_UNKNOWN, flags)
        }
        .map_err(|e| Error::NoDevice(format!("ResizeBuffers: {e}")))?;
        self.extent = (width.max(1), height.max(1));
        self.vsync = vsync;
        self.make_images()
    }

    /// Number of back buffers (the frames the app may have in flight).
    pub fn buffer_count(&self) -> usize {
        self.images.len().max(1)
    }
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        // SAFETY: the queue is idle before the buffers and swapchain go.
        let _ = self.ctx.wait_idle();
        self.images.clear();
    }
}
