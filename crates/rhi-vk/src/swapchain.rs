//! A window surface and swapchain, so the app can present without wgpu.
//!
//! Windows (the game's platform, and Steam Deck under Proton): the `HWND` /
//! `HINSTANCE` are plain `isize`s, exactly what winit's raw handle gives.
//! Native Linux (Steam Deck desktop/gamescope): Xlib or Wayland handles,
//! through [`Swapchain::new_for`] and [`RawSurface`]. The app passes
//! [`surface_instance_extensions`] in [`Context`]'s instance extensions and
//! `VK_KHR_swapchain` in its device extensions; this module fails with a
//! clear message if they are missing.
//!
//! Semaphores: [`Swapchain::acquire`] owns one binary semaphore per frame in
//! flight (signalled by the acquire), and [`Swapchain::present`] waits on one
//! per swapchain image (the render-finished semaphore the frame submitted
//! with). The caller submits through [`crate::cmd::Frames::submit`] with the
//! acquire as `wait` and the image's `render_done` as `signal`.

use crate::{Context, Error, Result, VkCtx};
use ash::vk;
use std::sync::Arc;

/// The window to present to, as raw handles (winit's `raw-window-handle`).
#[derive(Clone, Copy, Debug)]
pub enum RawSurface {
    /// `HINSTANCE` (0 when unknown) and `HWND`.
    Win32 { hinstance: isize, hwnd: isize },
    /// Xlib `Display*` and `Window`.
    Xlib {
        display: *mut std::ffi::c_void,
        window: u64,
    },
    /// Wayland `wl_display*` and `wl_surface*`.
    Wayland {
        display: *mut std::ffi::c_void,
        surface: *mut std::ffi::c_void,
    },
}

/// The instance extensions a [`RawSurface`] kind needs (pass them when
/// opening the [`Context`]).
pub fn surface_instance_extensions(kind: &RawSurface) -> [&'static std::ffi::CStr; 2] {
    let platform = match kind {
        RawSurface::Win32 { .. } => ash::khr::win32_surface::NAME,
        RawSurface::Xlib { .. } => ash::khr::xlib_surface::NAME,
        RawSurface::Wayland { .. } => ash::khr::wayland_surface::NAME,
    };
    [ash::khr::surface::NAME, platform]
}

/// How frames reach the screen (the game's VSync setting).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PresentMode {
    /// VSync on: waits for the display (always available).
    #[default]
    Fifo,
    /// VSync "fast": no waiting, no tearing; newest frame wins.
    Mailbox,
    /// VSync off: tearing, lowest latency.
    Immediate,
}

impl From<bool> for PresentMode {
    /// The old `vsync: bool`: true = FIFO, false = MAILBOX (else IMMEDIATE).
    fn from(vsync: bool) -> Self {
        if vsync {
            PresentMode::Fifo
        } else {
            PresentMode::Mailbox
        }
    }
}

/// HDR output of a swapchain ([`Swapchain::set_hdr`]).
///
/// - `Hdr10`: 10-bit `A2B10G10R10` (or `A2R10G10B10`) in
///   `HDR10_ST2084_EXT`: the app writes PQ code values in BT.2020.
/// - `ScRgb`: `R16G16B16A16_SFLOAT` in `EXTENDED_SRGB_LINEAR_EXT`: linear
///   BT.709, 1.0 = 80 nits. Not usable with DLSS frame generation (it takes
///   HDR10 only).
///
/// Both need `VK_EXT_swapchain_colorspace` on the instance
/// ([`HDR_INSTANCE_EXTENSIONS`]); metadata needs `VK_EXT_hdr_metadata` on
/// the device ([`HDR_DEVICE_EXTENSIONS`]). When the surface offers no such
/// format the swapchain stays SDR and [`Swapchain::hdr`] says `Off`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Hdr {
    #[default]
    Off,
    Hdr10,
    ScRgb,
}

/// Instance extensions HDR output needs (add when the driver has them).
pub const HDR_INSTANCE_EXTENSIONS: [&std::ffi::CStr; 1] = [ash::ext::swapchain_colorspace::NAME];
/// Device extensions for HDR metadata (optional: without it the display
/// guesses the content's range).
pub const HDR_DEVICE_EXTENSIONS: [&std::ffi::CStr; 1] = [ash::ext::hdr_metadata::NAME];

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

/// What [`Swapchain::acquire`] handed out.
#[derive(Clone, Copy, Debug)]
pub struct Acquired {
    /// Index into [`Swapchain::images`] / [`Swapchain::views`].
    pub image: u32,
    /// Signalled when the image is safe to render; wait on it in the submit
    /// that renders this frame.
    pub acquired: vk::Semaphore,
    /// Signal this when the frame's commands finish; [`Swapchain::present`]
    /// waits on it.
    pub render_done: vk::Semaphore,
    /// The driver says the swapchain no longer matches the window; present
    /// this frame, then call [`Swapchain::recreate`].
    pub suboptimal: bool,
}

/// What [`Swapchain::present`] reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presented {
    Ok,
    /// Recreate before the next frame.
    OutOfDate,
    Suboptimal,
}

/// A surface and its swapchain.
pub struct Swapchain {
    ctx: Arc<Context>,
    surface_fn: ash::khr::surface::Instance,
    swapchain_fn: ash::khr::swapchain::Device,
    surface: vk::SurfaceKHR,
    swapchain: vk::SwapchainKHR,
    pub format: vk::Format,
    pub color_space: vk::ColorSpaceKHR,
    pub extent: vk::Extent2D,
    pub present_mode: vk::PresentModeKHR,
    pub images: Vec<vk::Image>,
    pub views: Vec<vk::ImageView>,
    /// One per frame in flight; acquired here.
    acquire: Vec<vk::Semaphore>,
    /// One per image; signalled by the frame submit, waited on by present.
    render_done: Vec<vk::Semaphore>,
    /// Frames in flight, from the surface's minimum image count + 1.
    pub max_frames: usize,
    /// HDR asked for ([`Swapchain::set_hdr`]) and in use (`Off` when the
    /// surface could not do it).
    hdr_want: Hdr,
    pub hdr: Hdr,
}

impl Swapchain {
    /// Creates a surface for `hwnd` (and `hinstance`, 0 when unknown) and a
    /// swapchain for it. `vsync` is a [`PresentMode`] or the old bool
    /// (true = FIFO, false = MAILBOX, else IMMEDIATE).
    pub fn new(
        ctx: &Arc<Context>,
        hinstance: isize,
        hwnd: isize,
        width: u32,
        height: u32,
        vsync: impl Into<PresentMode>,
    ) -> Result<Self> {
        Self::new_for(
            ctx,
            RawSurface::Win32 { hinstance, hwnd },
            width,
            height,
            vsync,
        )
    }

    /// A surface and swapchain for any [`RawSurface`] kind. The handles must
    /// outlive the swapchain.
    pub fn new_for(
        ctx: &Arc<Context>,
        window: RawSurface,
        width: u32,
        height: u32,
        mode: impl Into<PresentMode>,
    ) -> Result<Self> {
        let need = surface_instance_extensions(&window);
        if !need
            .iter()
            .all(|e| has_extension(&ctx.instance_extensions, e))
            || !has_extension(&ctx.device_extensions, ash::khr::swapchain::NAME)
        {
            return Err(Error::NoDevice(format!(
                "swapchain: open the Context with {} and {} (instance) and VK_KHR_swapchain (device)",
                need[0].to_string_lossy(),
                need[1].to_string_lossy()
            )));
        }
        let surface_fn = ash::khr::surface::Instance::new(&ctx.entry, &ctx.instance);
        let surface = match window {
            RawSurface::Win32 { hinstance, hwnd } => {
                let f = ash::khr::win32_surface::Instance::new(&ctx.entry, &ctx.instance);
                let ci = vk::Win32SurfaceCreateInfoKHR::default()
                    .hinstance(hinstance)
                    .hwnd(hwnd);
                // SAFETY: the HWND/HINSTANCE belong to the caller and outlive
                // the surface; `ci` lives through the call.
                unsafe { f.create_win32_surface(&ci, None) }.ctx("vkCreateWin32SurfaceKHR")?
            }
            RawSurface::Xlib { display, window } => {
                let f = ash::khr::xlib_surface::Instance::new(&ctx.entry, &ctx.instance);
                let ci = vk::XlibSurfaceCreateInfoKHR::default()
                    .dpy(display.cast())
                    .window(window as vk::Window);
                // (`Window` is a C `unsigned long`: 32-bit on Windows, where
                // Xlib never runs.)
                // SAFETY: as above, for the X display and window.
                unsafe { f.create_xlib_surface(&ci, None) }.ctx("vkCreateXlibSurfaceKHR")?
            }
            RawSurface::Wayland { display, surface } => {
                let f = ash::khr::wayland_surface::Instance::new(&ctx.entry, &ctx.instance);
                let ci = vk::WaylandSurfaceCreateInfoKHR::default()
                    .display(display)
                    .surface(surface);
                // SAFETY: as above, for the Wayland display and surface.
                unsafe { f.create_wayland_surface(&ci, None) }.ctx("vkCreateWaylandSurfaceKHR")?
            }
        };
        // SAFETY: `ctx` uses one graphics+compute queue family; ask whether
        // it can present on this surface.
        let support = unsafe {
            surface_fn.get_physical_device_surface_support(ctx.physical, ctx.queue_family, surface)
        };
        match support {
            Ok(true) => {}
            Ok(false) => {
                // SAFETY: nothing uses the surface yet.
                unsafe { surface_fn.destroy_surface(surface, None) };
                return Err(Error::NoDevice(
                    "the render queue family cannot present to this window".into(),
                ));
            }
            Err(e) => {
                // SAFETY: as above.
                unsafe { surface_fn.destroy_surface(surface, None) };
                return Err(Error::Vk("vkGetPhysicalDeviceSurfaceSupportKHR", e));
            }
        }
        let swapchain_fn = ash::khr::swapchain::Device::new(&ctx.instance, &ctx.device);
        let mut s = Swapchain {
            ctx: ctx.clone(),
            surface_fn,
            swapchain_fn,
            surface,
            swapchain: vk::SwapchainKHR::null(),
            format: vk::Format::UNDEFINED,
            color_space: vk::ColorSpaceKHR::SRGB_NONLINEAR,
            extent: vk::Extent2D::default(),
            present_mode: vk::PresentModeKHR::FIFO,
            images: Vec::new(),
            views: Vec::new(),
            acquire: Vec::new(),
            render_done: Vec::new(),
            max_frames: 2,
            hdr_want: Hdr::Off,
            hdr: Hdr::Off,
        };
        if let Err(e) = s.create(width, height, mode.into()) {
            // SAFETY: nothing uses the surface; the context is still alive.
            unsafe { s.surface_fn.destroy_surface(s.surface, None) };
            return Err(e);
        }
        Ok(s)
    }

    fn create(&mut self, width: u32, height: u32, mode: PresentMode) -> Result<()> {
        // SAFETY: queries on the instance/surface made together.
        let caps = unsafe {
            self.surface_fn
                .get_physical_device_surface_capabilities(self.ctx.physical, self.surface)
        }
        .ctx("vkGetPhysicalDeviceSurfaceCapabilitiesKHR")?;
        let formats = unsafe {
            self.surface_fn
                .get_physical_device_surface_formats(self.ctx.physical, self.surface)
        }
        .ctx("vkGetPhysicalDeviceSurfaceFormatsKHR")?;
        let modes = unsafe {
            self.surface_fn
                .get_physical_device_surface_present_modes(self.ctx.physical, self.surface)
        }
        .ctx("vkGetPhysicalDeviceSurfacePresentModesKHR")?;
        let colorspace_ext = has_extension(
            &self.ctx.instance_extensions,
            ash::ext::swapchain_colorspace::NAME,
        );
        let (hdr, picked) = match pick_hdr_format(
            &formats,
            if colorspace_ext {
                self.hdr_want
            } else {
                Hdr::Off
            },
        ) {
            Some(f) => (self.hdr_want, Some(f)),
            None => (Hdr::Off, pick_format(&formats)),
        };
        let (format, color_space) =
            picked.ok_or_else(|| Error::NoDevice("the window surface offers no format".into()))?;
        let extent = if caps.current_extent.width != u32::MAX {
            caps.current_extent
        } else {
            vk::Extent2D {
                width: width
                    .clamp(caps.min_image_extent.width, caps.max_image_extent.width)
                    .max(1),
                height: height
                    .clamp(caps.min_image_extent.height, caps.max_image_extent.height)
                    .max(1),
            }
        };
        let present_mode = pick_present_mode(&modes, mode);
        if extent.width == 0 || extent.height == 0 {
            // A minimised window: no swapchain can be made for it. `acquire`
            // says out of date until the window has a size again.
            self.format = format;
            self.color_space = color_space;
            self.extent = extent;
            self.present_mode = present_mode;
            return Ok(());
        }
        let mut count = caps.min_image_count + 1;
        if caps.max_image_count != 0 {
            count = count.min(caps.max_image_count);
        }
        let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT
            | vk::ImageUsageFlags::TRANSFER_DST
            | vk::ImageUsageFlags::TRANSFER_SRC;
        let ci = vk::SwapchainCreateInfoKHR::default()
            .surface(self.surface)
            .min_image_count(count)
            .image_format(format)
            .image_color_space(color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(usage)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(caps.current_transform)
            .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
            .present_mode(present_mode)
            .clipped(true);
        // SAFETY: `ci` lives through the call; the old swapchain is null on
        // first creation and waited on before recreation.
        let swapchain =
            unsafe { self.swapchain_fn.create_swapchain(&ci, None) }.ctx("vkCreateSwapchainKHR")?;
        // SAFETY: queries on the swapchain just made.
        let images = unsafe { self.swapchain_fn.get_swapchain_images(swapchain) }
            .ctx("vkGetSwapchainImagesKHR")?;
        let mut views = Vec::with_capacity(images.len());
        for &image in &images {
            let vci = vk::ImageViewCreateInfo::default()
                .image(image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(format)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                });
            // SAFETY: view of a live swapchain image; errors clean up below.
            match unsafe { self.ctx.device.create_image_view(&vci, None) } {
                Ok(v) => views.push(v),
                Err(e) => {
                    for v in views {
                        // SAFETY: made above and unused now.
                        unsafe { self.ctx.device.destroy_image_view(v, None) };
                    }
                    // SAFETY: swapchain made above and unused now.
                    unsafe { self.swapchain_fn.destroy_swapchain(swapchain, None) };
                    return Err(Error::Vk("vkCreateImageView", e));
                }
            }
        }
        let acquire = create_semaphores(&self.ctx, (count as usize).max(1))?;
        let render_done = create_semaphores(&self.ctx, images.len())?;
        // Commit.
        if self.swapchain != vk::SwapchainKHR::null() {
            for v in self.views.drain(..) {
                // SAFETY: the GPU is idle (recreate waits) and the old
                // swapchain is destroyed right after.
                unsafe { self.ctx.device.destroy_image_view(v, None) };
            }
            // SAFETY: as above.
            unsafe { self.swapchain_fn.destroy_swapchain(self.swapchain, None) };
            destroy_semaphores(&self.ctx, &self.acquire);
            destroy_semaphores(&self.ctx, &self.render_done);
        }
        self.swapchain = swapchain;
        self.images = images;
        self.views = views;
        self.acquire = acquire;
        self.render_done = render_done;
        self.format = format;
        self.color_space = color_space;
        self.extent = extent;
        self.present_mode = present_mode;
        self.max_frames = count.max(1) as usize;
        self.hdr = hdr;
        Ok(())
    }

    /// Asks for HDR output (or SDR with `Hdr::Off`) and rebuilds the
    /// swapchain. Check [`Swapchain::hdr`] after: `Off` when the display,
    /// driver or instance (no `VK_EXT_swapchain_colorspace`) cannot.
    pub fn set_hdr(
        &mut self,
        hdr: Hdr,
        width: u32,
        height: u32,
        vsync: impl Into<PresentMode>,
    ) -> Result<()> {
        if hdr == self.hdr_want && hdr == self.hdr {
            return Ok(());
        }
        self.hdr_want = hdr;
        self.recreate(width, height, vsync)
    }

    /// Tells the display the content's range (HDR10, BT.2020 primaries,
    /// D65). False when the device lacks `VK_EXT_hdr_metadata` or the
    /// swapchain is SDR.
    pub fn set_hdr_metadata(&self, m: HdrMetadata) -> bool {
        if self.hdr == Hdr::Off
            || self.swapchain == vk::SwapchainKHR::null()
            || !has_extension(&self.ctx.device_extensions, ash::ext::hdr_metadata::NAME)
        {
            return false;
        }
        let xy = |x: f32, y: f32| vk::XYColorEXT { x, y };
        let md = vk::HdrMetadataEXT::default()
            .display_primary_red(xy(0.708, 0.292))
            .display_primary_green(xy(0.170, 0.797))
            .display_primary_blue(xy(0.131, 0.046))
            .white_point(xy(0.3127, 0.3290))
            .max_luminance(m.max_luminance)
            .min_luminance(m.min_luminance)
            .max_content_light_level(m.max_content_light)
            .max_frame_average_light_level(m.max_frame_average);
        let f = ash::ext::hdr_metadata::Device::new(&self.ctx.instance, &self.ctx.device);
        // SAFETY: the swapchain is live and made on this device; the
        // extension is enabled (checked above).
        unsafe { f.set_hdr_metadata(&[self.swapchain], &[md]) };
        true
    }

    /// Rebuilds the swapchain for a new window size (or after out-of-date).
    /// Waits until the GPU is done with the old one.
    pub fn recreate(
        &mut self,
        width: u32,
        height: u32,
        vsync: impl Into<PresentMode>,
    ) -> Result<()> {
        self.ctx.wait_idle()?;
        // The old swapchain must be gone before a new one can be made for
        // the same surface (NATIVE_WINDOW_IN_USE otherwise).
        self.destroy_swapchain();
        self.create(width, height, vsync.into())
    }

    fn destroy_swapchain(&mut self) {
        for v in self.views.drain(..) {
            // SAFETY: the GPU is idle and the old swapchain is destroyed
            // right after.
            unsafe { self.ctx.device.destroy_image_view(v, None) };
        }
        if self.swapchain != vk::SwapchainKHR::null() {
            // SAFETY: as above.
            unsafe { self.swapchain_fn.destroy_swapchain(self.swapchain, None) };
            self.swapchain = vk::SwapchainKHR::null();
        }
        destroy_semaphores(&self.ctx, &self.acquire);
        destroy_semaphores(&self.ctx, &self.render_done);
        self.acquire.clear();
        self.render_done.clear();
        self.images.clear();
    }

    /// Acquires the next image, with the semaphores the submit and present
    /// need. `frame` selects the acquire semaphore (a frame-in-flight slot).
    ///
    /// When the window changed ([`Error::out_of_date`]) there is no image and
    /// the semaphore is never signalled: commands that waited for it would
    /// wait forever. Recreate and acquire again.
    pub fn acquire(&mut self, frame: usize) -> Result<Acquired> {
        if self.images.is_empty() {
            return Err(Error::Vk("vkAcquireNextImageKHR", vk::Result::ERROR_OUT_OF_DATE_KHR));
        }
        let acquired = self.acquire[frame % self.acquire.len()];
        let r = unsafe {
            // SAFETY: valid swapchain; the semaphore is ours and not in use
            // by an earlier submit (the caller spaces frames).
            self.swapchain_fn.acquire_next_image(
                self.swapchain,
                u64::MAX,
                acquired,
                vk::Fence::null(),
            )
        };
        match r {
            Ok((image, suboptimal)) => Ok(Acquired {
                image,
                acquired,
                render_done: self.render_done[image as usize],
                suboptimal,
            }),
            Err(e) => Err(Error::Vk("vkAcquireNextImageKHR", e)),
        }
    }

    /// Presents `image` after waiting on its render-finished semaphore.
    pub fn present(&mut self, a: &Acquired) -> Result<Presented> {
        let wait = [a.render_done];
        let chains = [self.swapchain];
        let indices = [a.image];
        let pi = vk::PresentInfoKHR::default()
            .wait_semaphores(&wait)
            .swapchains(&chains)
            .image_indices(&indices);
        // SAFETY: the frame that signals `render_done` was submitted before
        // this call; the queue and swapchain are live.
        let r = {
            let _q = self.ctx.queue_lock.lock().unwrap();
            // SAFETY: as above; the queue is locked.
            unsafe { self.swapchain_fn.queue_present(self.ctx.queue, &pi) }
        };
        match r {
            Ok(false) if !a.suboptimal => Ok(Presented::Ok),
            Ok(_) => Ok(Presented::Suboptimal),
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => Ok(Presented::OutOfDate),
            Err(e) => Err(Error::Vk("vkQueuePresentKHR", e)),
        }
    }

    /// The view to render into for image `image`.
    pub fn view(&self, image: u32) -> vk::ImageView {
        self.views[image as usize]
    }

    /// The raw image (for a present pass that samples or clears it).
    pub fn image(&self, image: u32) -> vk::Image {
        self.images[image as usize]
    }
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        // SAFETY: waits for all submitted work, then tears down children
        // before the surface. The context outlives us (Arc).
        unsafe {
            let _ = self.ctx.wait_idle();
            self.destroy_swapchain();
            self.surface_fn.destroy_surface(self.surface, None);
        }
    }
}

fn has_extension(list: &[&'static std::ffi::CStr], name: &std::ffi::CStr) -> bool {
    list.contains(&name)
}

fn create_semaphores(ctx: &Arc<Context>, n: usize) -> Result<Vec<vk::Semaphore>> {
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let ci = vk::SemaphoreCreateInfo::default();
        // SAFETY: valid device and create info.
        match unsafe { ctx.device.create_semaphore(&ci, None) } {
            Ok(s) => out.push(s),
            Err(e) => {
                destroy_semaphores(ctx, &out);
                return Err(Error::Vk("vkCreateSemaphore", e));
            }
        }
    }
    Ok(out)
}

fn destroy_semaphores(ctx: &Context, list: &[vk::Semaphore]) {
    for &s in list {
        // SAFETY: made by this device, and the queue is idle when this runs.
        unsafe { ctx.device.destroy_semaphore(s, None) };
    }
}

/// The surface format for an HDR mode, if the surface offers one.
fn pick_hdr_format(
    formats: &[vk::SurfaceFormatKHR],
    hdr: Hdr,
) -> Option<(vk::Format, vk::ColorSpaceKHR)> {
    let (space, prefer): (vk::ColorSpaceKHR, &[vk::Format]) = match hdr {
        Hdr::Off => return None,
        Hdr::Hdr10 => (
            vk::ColorSpaceKHR::HDR10_ST2084_EXT,
            &[
                vk::Format::A2B10G10R10_UNORM_PACK32,
                vk::Format::A2R10G10B10_UNORM_PACK32,
            ],
        ),
        Hdr::ScRgb => (
            vk::ColorSpaceKHR::EXTENDED_SRGB_LINEAR_EXT,
            &[vk::Format::R16G16B16A16_SFLOAT],
        ),
    };
    prefer
        .iter()
        .find_map(|&p| {
            formats
                .iter()
                .find(|f| f.format == p && f.color_space == space)
        })
        .map(|f| (f.format, f.color_space))
}

/// A format the game can render into without a colour-space conversion:
/// preferred 8-bit UNORM, then any 8-bit, then the first.
fn pick_format(formats: &[vk::SurfaceFormatKHR]) -> Option<(vk::Format, vk::ColorSpaceKHR)> {
    if formats.len() == 1 && formats[0].format == vk::Format::UNDEFINED {
        return Some((
            vk::Format::B8G8R8A8_UNORM,
            vk::ColorSpaceKHR::SRGB_NONLINEAR,
        ));
    }
    let prefer = [
        vk::Format::B8G8R8A8_UNORM,
        vk::Format::R8G8B8A8_UNORM,
        vk::Format::B8G8R8A8_SRGB,
        vk::Format::R8G8B8A8_SRGB,
    ];
    for p in prefer {
        if let Some(f) = formats.iter().find(|f| f.format == p) {
            return Some((f.format, f.color_space));
        }
    }
    formats.first().map(|f| (f.format, f.color_space))
}

/// The mode asked for, then the nearest the surface offers, then FIFO
/// (always there).
fn pick_present_mode(modes: &[vk::PresentModeKHR], mode: PresentMode) -> vk::PresentModeKHR {
    use vk::PresentModeKHR as M;
    let order: &[M] = match mode {
        PresentMode::Fifo => &[],
        PresentMode::Mailbox => &[M::MAILBOX, M::IMMEDIATE],
        PresentMode::Immediate => &[M::IMMEDIATE, M::MAILBOX],
    };
    order
        .iter()
        .copied()
        .find(|m| modes.contains(m))
        .unwrap_or(M::FIFO)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ash::vk::PresentModeKHR as M;

    #[test]
    fn present_mode_falls_back() {
        let all = [M::FIFO, M::MAILBOX, M::IMMEDIATE];
        assert_eq!(
            pick_present_mode(&all, PresentMode::Immediate),
            M::IMMEDIATE
        );
        assert_eq!(pick_present_mode(&all, PresentMode::Mailbox), M::MAILBOX);
        assert_eq!(pick_present_mode(&all, PresentMode::Fifo), M::FIFO);
        assert_eq!(
            pick_present_mode(&[M::FIFO, M::MAILBOX], PresentMode::Immediate),
            M::MAILBOX
        );
        assert_eq!(
            pick_present_mode(&[M::FIFO], PresentMode::Immediate),
            M::FIFO
        );
        assert_eq!(PresentMode::from(true), PresentMode::Fifo);
    }
}
