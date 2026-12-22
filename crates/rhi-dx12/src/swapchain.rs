//! A window swapchain for D3D12: flip model, tear-free or immediate.
//!
//! The game's platform is Windows, so the handle is the `HWND` as an
//! `isize` (winit's raw handle). The swapchain is made on the context's
//! direct queue, so present is ordered after the frame's `ExecuteCommandLists`
//! without extra fences.
//!
//! Each back buffer is wrapped in an [`Image`] with an RTV; use
//! [`Swapchain::image`] / [`Image::rtv`] to render into the current one.
//!
//! Frame generation (NVIDIA Streamline, `sor-framegen`) has to sit between
//! the game and DXGI: [`Swapchain::new_with`] takes a hook that swaps a copy
//! of the factory for Streamline's proxy before the swapchain is made, so
//! `Present`, `GetBuffer`, `ResizeBuffers` and `GetCurrentBackBufferIndex`
//! below go through Streamline. This crate knows nothing else about it.

use crate::resource::{Image, ImageUsage};
use crate::{Context, Error, Result};
use std::sync::Arc;
use windows::core::Interface;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, WAIT_OBJECT_0};
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

/// What the current frame renders into.
#[derive(Clone, Copy, Debug)]
pub struct Acquired {
    pub image: u32,
}

/// Turns a native `IDXGIFactory*` (passed as a pointer to the interface
/// pointer, which it owns one reference to) into a proxy in place; false =
/// left native.
pub type UpgradeFactory<'a> = &'a mut dyn FnMut(*mut *mut core::ffi::c_void) -> bool;

/// HDR output of the swapchain ([`Swapchain::set_hdr`]).
///
/// - `Hdr10`: `R10G10B10A2_UNORM` in `RGB_FULL_G2084_NONE_P2020`: the app
///   writes PQ code values in BT.2020. Works with DLSS frame generation.
/// - `ScRgb`: `R16G16B16A16_FLOAT` in `RGB_FULL_G10_NONE_P709`: linear
///   BT.709, 1.0 = 80 nits. Not usable with DLSS frame generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Hdr {
    #[default]
    Off,
    Hdr10,
    ScRgb,
}

impl Hdr {
    fn format(self) -> (DXGI_FORMAT, DXGI_COLOR_SPACE_TYPE) {
        match self {
            Hdr::Off => (DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709),
            Hdr::Hdr10 => (DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020),
            Hdr::ScRgb => (DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709),
        }
    }
}

/// HDR10 mastering metadata, in nits ([`Swapchain::set_hdr_metadata`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HdrMetadata {
    pub max_luminance: f32,
    pub min_luminance: f32,
    /// Brightest pixel the content holds (MaxCLL).
    pub max_content_light: f32,
    /// Brightest frame average the content holds (MaxFALL).
    pub max_frame_average: f32,
}

/// What the display the window is on can show ([`Swapchain::display`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayHdr {
    /// Windows has HDR switched on for this display.
    pub hdr_on: bool,
    pub max_luminance: f32,
    pub min_luminance: f32,
    pub max_full_frame_luminance: f32,
}

/// Whether the system can show torn frames (VSync off really off).
fn tearing_supported(factory: &IDXGIFactory6) -> bool {
    let mut allow = windows::core::BOOL(0);
    // SAFETY: the out pointer is a live BOOL of the size given.
    unsafe {
        factory.CheckFeatureSupport(
            DXGI_FEATURE_PRESENT_ALLOW_TEARING,
            &mut allow as *mut _ as *mut core::ffi::c_void,
            std::mem::size_of::<windows::core::BOOL>() as u32,
        )
    }
    .is_ok()
        && allow.as_bool()
}

/// Present pacing (`SOR_PRESENT_PACE`, on by default): the swapchain gets
/// a frame-latency waitable object (latency 1 with VSync off, 3 = DXGI's
/// default with VSync on) and 3 buffers with VSync off, and
/// [`Swapchain::ready`] says whether a present now would wait on the GPU
/// (the window's present shares the one direct queue with the frame's ray
/// tracing: it blocked the main thread 5-17 ms, Dec 22). Never with
/// Streamline (frame generation). `SOR_PRESENT_PACE=0`: 2 buffers, no
/// waitable (the old way).
pub fn present_pace() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_PRESENT_PACE").map_or(true, |v| v.trim() != "0"))
}

/// Back buffers: 3 when paced with VSync off (tearing flip model), else 2.
fn buffers(paced: bool, vsync: bool) -> u32 {
    if paced && !vsync {
        3
    } else {
        2
    }
}

/// A flip-model swapchain and its back buffers.
pub struct Swapchain {
    ctx: Arc<Context>,
    swapchain: IDXGISwapChain4,
    pub format: DXGI_FORMAT,
    pub extent: (u32, u32),
    pub vsync: bool,
    images: Vec<Image>,
    /// The system allows tearing (made with ALLOW_TEARING).
    tearing: bool,
    /// Made from Streamline's proxy factory ([`Swapchain::new_with`]).
    pub upgraded: bool,
    /// HDR in use (`Off` when the display or system cannot).
    pub hdr: Hdr,
    /// The frame-latency waitable object (`present_pace`), as an integer
    /// so the swapchain stays `Send`.
    waitable: Option<isize>,
    /// The waitable was taken for the next present (`ready`).
    slot: bool,
}

impl Swapchain {
    /// `hwnd` is the window handle as `isize`; `vsync` picks `Present(1, 0)`
    /// and no tearing, or `Present(0, ALLOW_TEARING)` with tearing enabled.
    pub fn new(ctx: &Arc<Context>, hwnd: isize, width: u32, height: u32, vsync: bool) -> Result<Self> {
        Self::new_with(ctx, hwnd, width, height, vsync, None)
    }

    /// [`Swapchain::new`], with the factory first passed through `upgrade`
    /// (frame generation; see the module docs).
    pub fn new_with(
        ctx: &Arc<Context>,
        hwnd: isize,
        width: u32,
        height: u32,
        vsync: bool,
        upgrade: Option<UpgradeFactory<'_>>,
    ) -> Result<Self> {
        let factory = ctx
            .factory
            .clone()
            .ok_or_else(|| Error::NoDevice("swapchain: the Context was not made by rhi-dx12".into()))?;
        let tearing = tearing_supported(&factory);
        // Streamline wraps a factory of its own making from ours; the
        // context keeps the native one.
        let mut upgraded = false;
        let factory: IDXGIFactory6 = match upgrade {
            Some(up) => {
                let mut raw = factory.into_raw();
                upgraded = up(&mut raw);
                // SAFETY: `raw` is the reference we gave away (a clone of the
                // context's), or the proxy that took it over: we own one.
                unsafe { IDXGIFactory6::from_raw(raw) }
            }
            None => factory,
        };
        let format = DXGI_FORMAT_B8G8R8A8_UNORM;
        let paced = present_pace() && !upgraded;
        let mut flags = if tearing { DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING.0 as u32 } else { 0 };
        if paced {
            flags |= DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32;
        }
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: width.max(1),
            Height: height.max(1),
            Format: format,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: buffers(paced, vsync),
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            // Always made with tearing allowed when the system has it, so
            // VSync can be switched without a new swapchain.
            // Paced: also the frame-latency waitable object.
            Flags: flags,
        };
        // SAFETY: the queue and HWND are live; the description is complete.
        let sc = unsafe {
            factory.CreateSwapChainForHwnd(&ctx.queue, HWND(hwnd as *mut core::ffi::c_void), &desc, None, None)
        }
        .map_err(|e| Error::NoDevice(format!("CreateSwapChainForHwnd: {e}")))?;
        let sc: IDXGISwapChain4 = sc.cast().map_err(|e| Error::NoDevice(format!("swapchain 4: {e}")))?;
        let waitable = if paced {
            // SAFETY: plain calls on the live swapchain, made with the
            // waitable flag; the handle is ours to close (Drop).
            unsafe {
                let _ = sc.SetMaximumFrameLatency(frame_latency(vsync));
                let h = sc.GetFrameLatencyWaitableObject();
                (!h.is_invalid() && !h.0.is_null()).then_some(h.0 as isize)
            }
        } else {
            None
        };
        let mut s = Swapchain {
            ctx: ctx.clone(),
            swapchain: sc,
            format,
            extent: (width.max(1), height.max(1)),
            vsync,
            images: Vec::new(),
            tearing,
            upgraded,
            hdr: Hdr::Off,
            waitable,
            slot: false,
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
                ImageUsage::COLOR_TARGET | ImageUsage::SAMPLED | ImageUsage::COPY_DST,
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

    /// Whether a present now would not wait (`present_pace`, VSync off):
    /// false while the frame-latency slot is still taken by the last
    /// present (the GPU has not shown it yet), so the caller can skip this
    /// redraw instead of blocking in `Present`. Once true it stays true
    /// until the next [`Swapchain::present`] (the slot is taken here).
    /// Always true without pacing or with VSync on.
    pub fn ready(&mut self) -> bool {
        let Some(h) = self.waitable else { return true };
        if self.vsync || self.slot {
            return true;
        }
        // SAFETY: the swapchain's live waitable handle; a zero timeout
        // only polls it.
        let got = unsafe { WaitForSingleObject(HANDLE(h as *mut core::ffi::c_void), 0) } == WAIT_OBJECT_0;
        self.slot = got;
        got
    }

    /// Presents the current buffer after the frame's commands were submitted.
    pub fn present(&mut self, _a: Acquired) -> Result<()> {
        self.slot = false;
        let sync = if self.vsync { 1 } else { 0 };
        let flags = if self.vsync || !self.tearing { DXGI_PRESENT(0) } else { DXGI_PRESENT_ALLOW_TEARING };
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
        // Must match the flags the swapchain was made with.
        let flags = self.flags();
        // Paced: 3 buffers with VSync off, 2 with it on (as before); not
        // paced, zero keeps the existing count.
        let count = if self.waitable.is_some() { buffers(true, vsync) } else { 0 };
        // SAFETY: the GPU is idle; DXGI_FORMAT_UNKNOWN keeps the format.
        unsafe {
            self.swapchain
                .ResizeBuffers(count, width.max(1), height.max(1), DXGI_FORMAT_UNKNOWN, flags)
        }
        .map_err(|e| Error::NoDevice(format!("ResizeBuffers: {e}")))?;
        if self.waitable.is_some() {
            // SAFETY: plain call on the live swapchain (made with the
            // waitable flag).
            let _ = unsafe { self.swapchain.SetMaximumFrameLatency(frame_latency(vsync)) };
        }
        self.slot = false;
        self.extent = (width.max(1), height.max(1));
        self.vsync = vsync;
        self.make_images()
    }

    /// Switches HDR output on or off: new back-buffer format and colour
    /// space (waits for the GPU). Returns what is in use after: `Off` when
    /// the display cannot show the colour space (HDR off in Windows, or an
    /// SDR display). With frame generation, turn it off around this call
    /// as for a resize, and ask for `Hdr10` (it does not take scRGB).
    pub fn set_hdr(&mut self, hdr: Hdr) -> Result<Hdr> {
        if hdr == self.hdr {
            return Ok(hdr);
        }
        self.ctx.wait_idle()?;
        self.images.clear();
        let flags = self.flags();
        let apply = |s: &IDXGISwapChain4, h: Hdr, extent: (u32, u32)| -> bool {
            let (format, space) = h.format();
            // SAFETY: the GPU is idle and no back buffer is referenced.
            if unsafe { s.ResizeBuffers(0, extent.0, extent.1, format, flags) }.is_err() {
                return false;
            }
            // SAFETY: plain queries/sets on the live swapchain.
            let ok = unsafe { s.CheckColorSpaceSupport(space) }
                .is_ok_and(|f| f & DXGI_SWAP_CHAIN_COLOR_SPACE_SUPPORT_FLAG_PRESENT.0 as u32 != 0);
            ok && unsafe { s.SetColorSpace1(space) }.is_ok()
        };
        let got = if apply(&self.swapchain, hdr, self.extent) {
            hdr
        } else {
            // Back to SDR; that must work.
            if !apply(&self.swapchain, Hdr::Off, self.extent) {
                return Err(Error::NoDevice("swapchain: could not return to SDR after HDR failed".into()));
            }
            Hdr::Off
        };
        self.hdr = got;
        self.format = got.format().0;
        self.make_images()?;
        Ok(got)
    }

    /// Tells the display the content's range (HDR10 metadata, BT.2020
    /// primaries, D65). False when the swapchain is SDR or DXGI refused.
    pub fn set_hdr_metadata(&self, m: HdrMetadata) -> bool {
        if self.hdr == Hdr::Off {
            return false;
        }
        let xy = |x: f32, y: f32| [(x * 50_000.0).round() as u16, (y * 50_000.0).round() as u16];
        let md = DXGI_HDR_METADATA_HDR10 {
            RedPrimary: xy(0.708, 0.292),
            GreenPrimary: xy(0.170, 0.797),
            BluePrimary: xy(0.131, 0.046),
            WhitePoint: xy(0.3127, 0.3290),
            MaxMasteringLuminance: m.max_luminance.max(0.0).round() as u32,
            // In 0.0001-nit units.
            MinMasteringLuminance: (m.min_luminance.max(0.0) * 10_000.0).round() as u32,
            MaxContentLightLevel: m.max_content_light.clamp(0.0, 65_535.0) as u16,
            MaxFrameAverageLightLevel: m.max_frame_average.clamp(0.0, 65_535.0) as u16,
        };
        // SAFETY: the bytes of `md` (plain data) live through the call.
        let bytes = unsafe {
            std::slice::from_raw_parts(&md as *const DXGI_HDR_METADATA_HDR10 as *const u8, std::mem::size_of::<DXGI_HDR_METADATA_HDR10>())
        };
        // SAFETY: plain call on the live swapchain.
        unsafe { self.swapchain.SetHDRMetaData(DXGI_HDR_METADATA_TYPE_HDR10, Some(bytes)) }.is_ok()
    }

    /// The display the window is on: whether Windows runs it in HDR and
    /// its brightness range (`None` when DXGI cannot say).
    pub fn display(&self) -> Option<DisplayHdr> {
        // SAFETY: plain queries on live objects.
        let out = unsafe { self.swapchain.GetContainingOutput() }.ok()?;
        let out6: IDXGIOutput6 = out.cast().ok()?;
        let d = unsafe { out6.GetDesc1() }.ok()?;
        Some(DisplayHdr {
            hdr_on: d.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020,
            max_luminance: d.MaxLuminance,
            min_luminance: d.MinLuminance,
            max_full_frame_luminance: d.MaxFullFrameLuminance,
        })
    }

    /// The flags the swapchain was made with (ResizeBuffers must repeat
    /// them).
    fn flags(&self) -> DXGI_SWAP_CHAIN_FLAG {
        let mut f = if self.tearing { DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING.0 } else { 0 };
        if self.waitable.is_some() {
            f |= DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0;
        }
        DXGI_SWAP_CHAIN_FLAG(f)
    }

    /// The swapchain (Streamline's proxy when [`Swapchain::upgraded`]).
    pub fn raw(&self) -> &IDXGISwapChain4 {
        &self.swapchain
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
        if let Some(h) = self.waitable.take() {
            // SAFETY: our handle from GetFrameLatencyWaitableObject, closed
            // once.
            let _ = unsafe { CloseHandle(HANDLE(h as *mut core::ffi::c_void)) };
        }
    }
}

/// Frames the swap chain may have queued (DXGI's maximum frame latency):
/// 3 with VSync on; with it off `SOR_DX12_FRAME_LATENCY` (default 2, the
/// old value 1). With 1, a game frame could not be presented until the GPU
/// had finished the one before, so a frame whose render-thread work ended
/// ~17 ms after the last present waited ~8 ms more for the GPU (arena with
/// path tracing and DLSS, run20 picture log: 287 of 605 pictures 20-50 ms
/// apart waited there, then the next came ~7 ms later: 25/8 ms judder).
fn frame_latency(vsync: bool) -> u32 {
    if vsync {
        return 3;
    }
    static N: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("SOR_DX12_FRAME_LATENCY").ok().and_then(|v| v.trim().parse().ok()).filter(|n| (1..=3).contains(n)).unwrap_or(2))
}
