//! AMD FSR upscaling through the AMD FSR SDK 2.4 ("FidelityFX") API on our
//! Vulkan device. One code path for every GPU: the SDK's loader picks FSR 4
//! (machine learning; Radeon RX 9000, and RX 7000/6000 and recent Ryzen
//! graphics with the newest AMD driver) and otherwise FSR 3.1 (any GPU
//! with Vulkan 1.2: Steam Deck, NVIDIA, Intel).
//!
//! The libraries (`amd_fidelityfx_loader_vk.dll` and
//! `amd_fidelityfx_upscaler_vk.dll`, MIT licence, from
//! github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK `Kits/FidelityFX/signedbin`)
//! are loaded at run time from next to the exe or a `fsr-sdk` folder. The C
//! declarations below follow `ffx_api.h`, `ffx_api_types.h`,
//! `ffx_api_vk.h` and `ffx_upscale.h` (SDK 2.4.0), checked by the layout
//! tests at the end.

use std::ffi::{c_void, CStr};
use std::sync::OnceLock;

use ash::vk;

use crate::vendor::{self, Frame, VkImage};

type Context = *mut c_void;
type ReturnCode = u32;

#[repr(C)]
struct Header {
    ty: u64,
    next: *mut Header,
}

impl Header {
    fn new(ty: u64) -> Self {
        Header { ty, next: std::ptr::null_mut() }
    }
}

type MessageFn = Option<unsafe extern "C" fn(ty: u32, message: *const u16)>;
type CreateFn = unsafe extern "C" fn(context: *mut Context, desc: *mut Header, mem: *const c_void) -> ReturnCode;
type DestroyFn = unsafe extern "C" fn(context: *mut Context, mem: *const c_void) -> ReturnCode;
type QueryFn = unsafe extern "C" fn(context: *mut Context, desc: *mut Header) -> ReturnCode;
type DispatchFn = unsafe extern "C" fn(context: *mut Context, desc: *const Header) -> ReturnCode;

const OK: ReturnCode = 0;

const EFFECT_UPSCALE: u64 = 0x0001_0000;
const CREATE_UPSCALE: u64 = EFFECT_UPSCALE;
const DISPATCH_UPSCALE: u64 = EFFECT_UPSCALE | 0x01;
const CREATE_UPSCALE_VERSION: u64 = EFFECT_UPSCALE | 0x0b;
const BACKEND_VK: u64 = 0x0100_0000 | 0x03;
/// `FFX_API_CREATE_CONTEXT_DESC_TYPE_BACKEND_DX12` (ffx_api_dx12.h).
const BACKEND_DX12: u64 = 0x02;
const QUERY_PROVIDER_VERSION: u64 = 6;

/// `FFX_UPSCALER_VERSION` of the headers this follows (4.1.2).
const UPSCALER_VERSION: u32 = (4 << 22) | (1 << 12) | 2;

// FfxApiCreateContextUpscaleFlags
const DEPTH_INVERTED: u32 = 1 << 3;
const DEPTH_INFINITE: u32 = 1 << 4;
const NON_LINEAR_COLORSPACE: u32 = 1 << 8;
// FfxApiDispatchFsrUpscaleFlags
const NON_LINEAR_COLOR_SRGB: u32 = 1 << 1;

// FfxApiSurfaceFormat (subset)
const FMT_UNKNOWN: u32 = 0;
const FMT_RGBA32F: u32 = 3;
const FMT_RGBA16F: u32 = 4;
const FMT_RG32F: u32 = 6;
const FMT_RGBA8: u32 = 10;
const FMT_BGRA8: u32 = 14;
const FMT_RG16F: u32 = 18;
const FMT_R32F: u32 = 29;
// FfxApiResourceUsage
const USAGE_UAV: u32 = 1 << 1;
const USAGE_DEPTH: u32 = 1 << 2;
// FfxApiResourceState
const STATE_UAV: u32 = 1 << 1;
const STATE_COMPUTE_READ: u32 = 1 << 2;
const TYPE_TEXTURE2D: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Dim {
    width: u32,
    height: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct VkDeviceContext {
    device: vk::Device,
    physical: vk::PhysicalDevice,
    get_device_proc_addr: vk::PFN_vkGetDeviceProcAddr,
}

#[repr(C)]
struct CreateBackendVk {
    header: Header,
    device: VkDeviceContext,
}

/// `ffxCreateBackendDX12Desc`.
#[repr(C)]
struct CreateBackendDx12 {
    header: Header,
    device: *mut c_void,
}

#[repr(C)]
struct CreateUpscale {
    header: Header,
    flags: u32,
    max_render: Dim,
    max_upscale: Dim,
    message: MessageFn,
}

#[repr(C)]
struct CreateUpscaleVersion {
    header: Header,
    version: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ResourceDesc {
    ty: u32,
    format: u32,
    width: u32,
    height: u32,
    depth: u32,
    mip_count: u32,
    flags: u32,
    usage: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Resource {
    resource: *mut c_void,
    desc: ResourceDesc,
    state: u32,
}

impl Resource {
    fn none() -> Self {
        Resource { resource: std::ptr::null_mut(), desc: ResourceDesc::default(), state: 0 }
    }
}

#[repr(C)]
struct DispatchUpscale {
    header: Header,
    command_list: *mut c_void,
    color: Resource,
    depth: Resource,
    motion: Resource,
    exposure: Resource,
    reactive: Resource,
    transparency: Resource,
    output: Resource,
    jitter: [f32; 2],
    mv_scale: [f32; 2],
    render_size: Dim,
    upscale_size: Dim,
    enable_sharpening: bool,
    sharpness: f32,
    frame_time_delta: f32,
    pre_exposure: f32,
    reset: bool,
    camera_near: f32,
    camera_far: f32,
    camera_fov_y: f32,
    meters_per_unit: f32,
    flags: u32,
}

#[repr(C)]
struct QueryProviderVersion {
    header: Header,
    version_id: u64,
    version_name: *const std::ffi::c_char,
}

struct Lib {
    _lib: libloading::Library,
    create: CreateFn,
    destroy: DestroyFn,
    query: QueryFn,
    dispatch: DispatchFn,
}

const LOADER: &str = "amd_fidelityfx_loader_vk.dll";
const LOADER_DX12: &str = "amd_fidelityfx_loader_dx12.dll";

fn load(name: &'static str) -> Result<Lib, String> {
        if !cfg!(windows) {
            return Err("the AMD FSR SDK is Windows-only (Steam Deck runs the Windows build under Proton)".into());
        }
        let dirs = vendor::search_dirs("SOR_FSR_DLLS", "fsr-sdk");
        let path = vendor::find(&dirs, name).ok_or_else(|| format!("{name} not found next to the game or in fsr-sdk\\"))?;
        // SAFETY: AMD's signed loader library; loading runs only its
        // DllMain, and the symbols below have the C signatures of
        // ffx_api.h.
        unsafe {
            let lib = libloading::Library::new(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let create = *lib.get::<CreateFn>(b"ffxCreateContext\0").map_err(|e| e.to_string())?;
            let destroy = *lib.get::<DestroyFn>(b"ffxDestroyContext\0").map_err(|e| e.to_string())?;
            let query = *lib.get::<QueryFn>(b"ffxQuery\0").map_err(|e| e.to_string())?;
            let dispatch = *lib.get::<DispatchFn>(b"ffxDispatch\0").map_err(|e| e.to_string())?;
            Ok(Lib { _lib: lib, create, destroy, query, dispatch })
        }
}

/// The loader for Vulkan or (`dx12`) Direct3D 12.
fn lib_for(dx12: bool) -> Result<&'static Lib, String> {
    static VK: OnceLock<Result<Lib, String>> = OnceLock::new();
    static DX: OnceLock<Result<Lib, String>> = OnceLock::new();
    let (cell, name) = if dx12 { (&DX, LOADER_DX12) } else { (&VK, LOADER) };
    cell.get_or_init(|| load(name)).as_ref().map_err(Clone::clone)
}

fn lib() -> Result<&'static Lib, String> {
    lib_for(false)
}

/// Whether the FSR libraries are where the game can load them.
pub fn available() -> bool {
    lib().is_ok() || (cfg!(windows) && lib_for(true).is_ok())
}

unsafe extern "C" fn message(ty: u32, msg: *const u16) {
    if msg.is_null() {
        return;
    }
    let mut n = 0;
    // SAFETY: the SDK passes a NUL-terminated wide string.
    unsafe {
        while *msg.add(n) != 0 && n < 4096 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(msg, n));
        eprintln!("FSR {}: {s}", if ty == 0 { "error" } else { "warning" });
    }
}

fn surface_format(f: vk::Format) -> u32 {
    match f {
        vk::Format::R16G16B16A16_SFLOAT => FMT_RGBA16F,
        vk::Format::R32G32B32A32_SFLOAT => FMT_RGBA32F,
        vk::Format::R8G8B8A8_UNORM => FMT_RGBA8,
        vk::Format::B8G8R8A8_UNORM => FMT_BGRA8,
        vk::Format::R16G16_SFLOAT => FMT_RG16F,
        vk::Format::R32G32_SFLOAT => FMT_RG32F,
        vk::Format::D32_SFLOAT | vk::Format::R32_SFLOAT | vk::Format::D32_SFLOAT_S8_UINT => FMT_R32F,
        _ => FMT_UNKNOWN,
    }
}

fn resource(i: &VkImage, state: u32) -> Resource {
    let mut usage = 0;
    if i.depth {
        usage |= USAGE_DEPTH;
    }
    if i.storage {
        usage |= USAGE_UAV;
    }
    Resource {
        resource: vk::Handle::as_raw(i.image) as *mut c_void,
        desc: ResourceDesc { ty: TYPE_TEXTURE2D, format: surface_format(i.format), width: i.width, height: i.height, depth: 1, mip_count: 1, flags: 0, usage },
        state,
    }
}

/// FSR quality modes by render share of the output.
fn quality_mode(ratio: f32) -> u32 {
    match ratio {
        r if r > 0.95 => 0, // native AA
        r if r > 0.62 => 1, // quality 1.5x
        r if r > 0.54 => 2, // balanced 1.7x
        r if r > 0.4 => 3,  // performance 2x
        _ => 4,             // ultra performance 3x
    }
}

/// The input rectangle copied to the top-left of its own textures (FSR
/// reads from (0, 0); the game's frame buffers can hold the picture lower
/// down).
struct Scratch {
    color: gpu::TextureView,
    depth: gpu::TextureView,
    motion: gpu::TextureView,
}

/// One FSR context: render size, output size.
pub struct Fsr {
    device: gpu::Device,
    ctx: Context,
    size: ([u32; 2], [u32; 2]),
    version: String,
    scratch: Option<Scratch>,
    dx12: bool,
    /// Direct3D 12: the depth buffer passes through this to reach the
    /// scratch texture (depth copies only whole subresources).
    #[cfg_attr(not(windows), allow(dead_code))]
    dx_depth_buf: Option<gpu::Buffer>,
}

// SAFETY: the context is used from one thread at a time (the renderer's).
unsafe impl Send for Fsr {}

impl Fsr {
    /// Makes FSR from `render` to `out` pixels (Vulkan or Direct3D 12).
    pub fn new(device: &gpu::Device, render: [u32; 2], out: [u32; 2]) -> Result<Self, String> {
        let dx12 = device.backend() != gpu::Backend::Vulkan;
        let lib = lib_for(dx12)?;
        let mut backend_vk;
        let mut backend_dx;
        let backend: *mut Header = if let Some(vkc) = device.raw_vk() {
            backend_vk = CreateBackendVk {
                header: Header::new(BACKEND_VK),
                device: VkDeviceContext {
                    device: vkc.device.handle(),
                    physical: vkc.physical,
                    get_device_proc_addr: vkc.instance.fp_v1_0().get_device_proc_addr,
                },
            };
            &mut backend_vk.header
        } else {
            backend_dx = CreateBackendDx12 { header: Header::new(BACKEND_DX12), device: dx_device(device)? };
            &mut backend_dx.header
        };
        let mut version = CreateUpscaleVersion { header: Header::new(CREATE_UPSCALE_VERSION), version: UPSCALER_VERSION };
        let mut desc = CreateUpscale {
            header: Header::new(CREATE_UPSCALE),
            flags: DEPTH_INVERTED | DEPTH_INFINITE | NON_LINEAR_COLORSPACE,
            max_render: Dim { width: render[0], height: render[1] },
            max_upscale: Dim { width: out[0], height: out[1] },
            message: Some(message),
        };
        version.header.next = backend;
        desc.header.next = &mut version.header;
        let mut ctx: Context = std::ptr::null_mut();
        // SAFETY: the descriptions and the chain live through the call; the
        // device handles are this device's.
        let r = unsafe { (lib.create)(&mut ctx, &mut desc.header, std::ptr::null()) };
        if r != OK || ctx.is_null() {
            return Err(format!("FSR context not made (code {r})"));
        }
        let mut q = QueryProviderVersion { header: Header::new(QUERY_PROVIDER_VERSION), version_id: 0, version_name: std::ptr::null() };
        // SAFETY: valid context; the SDK writes a static string pointer.
        let version = unsafe {
            if (lib.query)(&mut ctx, &mut q.header) == OK && !q.version_name.is_null() {
                CStr::from_ptr(q.version_name).to_string_lossy().trim().to_string()
            } else {
                "?".into()
            }
        };
        Ok(Fsr { device: device.clone(), ctx, size: (render, out), version, scratch: None, dx12, dx_depth_buf: None })
    }

    /// (render size, output size) it was made for.
    pub fn size(&self) -> ([u32; 2], [u32; 2]) {
        self.size
    }

    /// The FSR version the SDK picked, e.g. "4.1.2" (machine learning) or
    /// "3.1.6".
    pub fn version(&self) -> &str {
        &self.version
    }

    fn scratch(&mut self, f: &Frame) -> &Scratch {
        let [w, h] = self.size.0;
        let fits = |v: &gpu::TextureView| v.texture().width() == w && v.texture().height() == h;
        if !self.scratch.as_ref().is_some_and(|s| fits(&s.color)) {
            let mk = |label: &str, format: gpu::TextureFormat| {
                let mut usage = gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_DST;
                if format.is_depth_stencil_format() {
                    usage |= gpu::TextureUsages::RENDER_ATTACHMENT;
                }
                self.device
                    .create_texture(&gpu::TextureDescriptor {
                        label: Some(label),
                        size: gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: gpu::TextureDimension::D2,
                        format,
                        usage,
                        view_formats: &[],
                        texture_binding_view_dimension: None,
                    })
                    .create_view(&Default::default())
            };
            // Direct3D 12 copies depth only as whole subresources: the
            // depth goes through a buffer into a plain float texture.
            let depth_format = if self.dx12 { gpu::TextureFormat::R32Float } else { f.depth.texture().format() };
            self.scratch = Some(Scratch {
                color: mk("fsr color", f.color.texture().format()),
                depth: mk("fsr depth", depth_format),
                motion: mk("fsr motion", f.motion.texture().format()),
            });
        }
        self.scratch.as_ref().expect("made above")
    }

    /// Records FSR for `f` into `enc`. `sharpness` 0-1 is FSR's own
    /// sharpening (RCAS); 0 leaves it off.
    pub fn evaluate(&mut self, enc: &mut gpu::CommandEncoder, f: &Frame, sharpness: f32) -> Result<(), String> {
        #[cfg(windows)]
        if self.dx12 {
            return self.evaluate_dx12(enc, f, sharpness);
        }
        let lib = lib()?;
        let render = [f.render[0].min(self.size.0[0]), f.render[1].min(self.size.0[1])];
        let copy = f.base != [0, 0];
        let (color, depth, motion) = if copy {
            let s = self.scratch(f);
            (s.color.clone(), s.depth.clone(), s.motion.clone())
        } else {
            (f.color.clone(), f.depth.clone(), f.motion.clone())
        };
        vendor::keep(enc, &[f.color, f.depth, f.motion, f.output, &color, &depth, &motion]);
        let src = [VkImage::of(f.color), VkImage::of(f.depth), VkImage::of(f.motion)];
        let ins = [VkImage::of(&color), VkImage::of(&depth), VkImage::of(&motion)];
        let out = VkImage::of(f.output);
        let mut d = DispatchUpscale {
            header: Header::new(DISPATCH_UPSCALE),
            command_list: std::ptr::null_mut(),
            color: resource(&ins[0], STATE_COMPUTE_READ),
            depth: resource(&ins[1], STATE_COMPUTE_READ),
            motion: resource(&ins[2], STATE_COMPUTE_READ),
            exposure: Resource::none(),
            reactive: Resource::none(),
            transparency: Resource::none(),
            output: resource(&out, STATE_UAV),
            jitter: f.jitter,
            mv_scale: f.mv_scale,
            render_size: Dim { width: render[0], height: render[1] },
            upscale_size: Dim { width: self.size.1[0], height: self.size.1[1] },
            enable_sharpening: sharpness > 0.0,
            sharpness: sharpness.clamp(0.0, 1.0),
            frame_time_delta: f.frame_ms.max(0.1),
            pre_exposure: 1.0,
            reset: f.reset,
            camera_near: std::env::var("SOR_FSR_NEAR").ok().and_then(|v| v.parse().ok()).unwrap_or(0.1),
            camera_far: f32::MAX,
            camera_fov_y: f.fov_y,
            meters_per_unit: 1.0,
            flags: NON_LINEAR_COLOR_SRGB,
        };
        let mut r = OK;
        let ctx = &mut self.ctx;
        enc.record_vk(|vkc, cb| {
            if copy {
                for (s, i) in src.iter().zip(&ins) {
                    let layers = vk::ImageSubresourceLayers { aspect_mask: s.aspect(), mip_level: 0, base_array_layer: 0, layer_count: 1 };
                    let region = vk::ImageCopy {
                        src_subresource: layers,
                        src_offset: vk::Offset3D { x: f.base[0] as i32, y: f.base[1] as i32, z: 0 },
                        dst_subresource: layers,
                        dst_offset: vk::Offset3D::default(),
                        extent: vk::Extent3D {
                            width: render[0].min(s.width - f.base[0].min(s.width)),
                            height: render[1].min(s.height - f.base[1].min(s.height)),
                            depth: 1,
                        },
                    };
                    // SAFETY: both images live (kept above), GENERAL layout,
                    // same format, the region is inside both.
                    unsafe { vkc.device.cmd_copy_image(cb, s.image, vk::ImageLayout::GENERAL, i.image, vk::ImageLayout::GENERAL, &[region]) };
                }
                vendor::full_barrier(vkc, cb);
            }
            vendor::layouts(vkc, cb, &ins, vk::ImageLayout::GENERAL, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
            d.command_list = vk::Handle::as_raw(cb) as *mut c_void;
            // SAFETY: the context is live, every resource in `d` is alive
            // until this command buffer has run, inputs are in
            // SHADER_READ_ONLY_OPTIMAL and the output in GENERAL as declared.
            r = unsafe { (lib.dispatch)(ctx, &d.header) };
            vendor::layouts(vkc, cb, &ins, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, vk::ImageLayout::GENERAL);
        });
        if r != OK {
            return Err(format!("FSR dispatch failed (code {r})"));
        }
        Ok(())
    }
}

#[cfg(windows)]
fn dx_device(device: &gpu::Device) -> Result<*mut c_void, String> {
    use rhi_dx12::windows::core::Interface;
    Ok(device.raw_dx12().ok_or("FSR needs Vulkan or Direct3D 12")?.device.as_raw())
}

#[cfg(not(windows))]
fn dx_device(_: &gpu::Device) -> Result<*mut c_void, String> {
    Err("FSR needs the Vulkan API".into())
}

#[cfg(windows)]
fn surface_format_of(f: gpu::TextureFormat) -> u32 {
    use gpu::TextureFormat as T;
    match f {
        T::Rgba16Float => FMT_RGBA16F,
        T::Rgba32Float => FMT_RGBA32F,
        T::Rgba8Unorm => FMT_RGBA8,
        T::Bgra8Unorm => FMT_BGRA8,
        T::Rg16Float => FMT_RG16F,
        T::Rg32Float => FMT_RG32F,
        T::Depth32Float | T::R32Float => FMT_R32F,
        _ => FMT_UNKNOWN,
    }
}

/// A Direct3D 12 texture as FSR sees it.
#[cfg(windows)]
fn resource_dx(view: &gpu::TextureView, raw: &rhi_dx12::windows::Win32::Graphics::Direct3D12::ID3D12Resource, state: u32) -> Resource {
    use rhi_dx12::windows::core::Interface;
    let tex = view.texture();
    let mut usage = 0;
    if tex.format().is_depth_stencil_format() {
        usage |= USAGE_DEPTH;
    }
    if tex.usage().contains(gpu::TextureUsages::STORAGE_BINDING) {
        usage |= USAGE_UAV;
    }
    Resource {
        resource: raw.as_raw(),
        desc: ResourceDesc { ty: TYPE_TEXTURE2D, format: surface_format_of(tex.format()), width: tex.width(), height: tex.height(), depth: 1, mip_count: 1, flags: 0, usage },
        state,
    }
}

#[cfg(windows)]
impl Fsr {
    fn evaluate_dx12(&mut self, enc: &mut gpu::CommandEncoder, f: &Frame, sharpness: f32) -> Result<(), String> {
        let lib = lib_for(true)?;
        let render = [f.render[0].min(self.size.0[0]), f.render[1].min(self.size.0[1])];
        let copy = f.base != [0, 0];
        let (color, depth, motion) = if copy {
            let s = self.scratch(f);
            (s.color.clone(), s.depth.clone(), s.motion.clone())
        } else {
            (f.color.clone(), f.depth.clone(), f.motion.clone())
        };
        vendor::keep(enc, &[f.color, f.depth, f.motion, f.output, &color, &depth, &motion]);
        if copy {
            self.copy_depth_dx12(enc, f, &depth, render)?;
            for (s, d) in [(f.color, &color), (f.motion, &motion)] {
                let (sw, sh) = (s.texture().width(), s.texture().height());
                let size = gpu::Extent3d {
                    width: render[0].min(sw - f.base[0].min(sw)),
                    height: render[1].min(sh - f.base[1].min(sh)),
                    depth_or_array_layers: 1,
                };
                enc.copy_texture_to_texture(
                    gpu::TexelCopyTextureInfo { texture: s.texture(), mip_level: 0, origin: gpu::Origin3d { x: f.base[0], y: f.base[1], z: 0 }, aspect: gpu::TextureAspect::All },
                    gpu::TexelCopyTextureInfo { texture: d.texture(), mip_level: 0, origin: gpu::Origin3d::ZERO, aspect: gpu::TextureAspect::All },
                    size,
                );
            }
        }
        let ins = [vendor::dx::raw(&color)?, vendor::dx::raw(&depth)?, vendor::dx::raw(&motion)?];
        let out = vendor::dx::raw(f.output)?;
        let mut d = DispatchUpscale {
            header: Header::new(DISPATCH_UPSCALE),
            command_list: std::ptr::null_mut(),
            color: resource_dx(&color, &ins[0], STATE_COMPUTE_READ),
            depth: resource_dx(&depth, &ins[1], STATE_COMPUTE_READ),
            motion: resource_dx(&motion, &ins[2], STATE_COMPUTE_READ),
            exposure: Resource::none(),
            reactive: Resource::none(),
            transparency: Resource::none(),
            output: resource_dx(f.output, &out, STATE_UAV),
            jitter: f.jitter,
            mv_scale: f.mv_scale,
            render_size: Dim { width: render[0], height: render[1] },
            upscale_size: Dim { width: self.size.1[0], height: self.size.1[1] },
            enable_sharpening: sharpness > 0.0,
            sharpness: sharpness.clamp(0.0, 1.0),
            frame_time_delta: f.frame_ms.max(0.1),
            pre_exposure: 1.0,
            reset: f.reset,
            camera_near: std::env::var("SOR_FSR_NEAR").ok().and_then(|v| v.parse().ok()).unwrap_or(0.1),
            camera_far: f32::MAX,
            camera_fov_y: f.fov_y,
            meters_per_unit: 1.0,
            flags: NON_LINEAR_COLOR_SRGB,
        };
        let mut r = OK;
        let ctx = &mut self.ctx;
        vendor::dx::around(enc, &ins, &out, |list| {
            d.command_list = list;
            // SAFETY: the context is live, every resource in `d` is alive
            // until the list has run (kept above), inputs readable and the
            // output writable in the legacy states declared (`around`).
            r = unsafe { (lib.dispatch)(ctx, &d.header) };
        });
        if r != OK {
            return Err(format!("FSR dispatch failed (code {r})"));
        }
        Ok(())
    }

    /// Copies the rendered rectangle of `f.depth` to the top-left of `dst`
    /// (R32Float) through a buffer: whole depth -> buffer, then the
    /// rectangle -> `dst`.
    fn copy_depth_dx12(&mut self, enc: &mut gpu::CommandEncoder, f: &Frame, dst: &gpu::TextureView, render: [u32; 2]) -> Result<(), String> {
        use rhi_dx12::windows::Win32::Graphics::Direct3D12::*;
        use rhi_dx12::windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32_FLOAT;
        let src = vendor::dx::raw(f.depth)?;
        let dst_raw = vendor::dx::raw(dst)?;
        let (sw, sh) = (f.depth.texture().width(), f.depth.texture().height());
        let pitch = (sw * 4).div_ceil(512) * 512;
        let need = pitch as u64 * sh as u64;
        if !self.dx_depth_buf.as_ref().is_some_and(|b| b.size() >= need) {
            self.dx_depth_buf = Some(self.device.create_buffer(&gpu::BufferDescriptor {
                label: Some("fsr depth copy"),
                size: need,
                usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }));
        }
        let buf = self.dx_depth_buf.as_ref().expect("made above");
        enc.keep_alive(buf.keep_alive());
        let braw = buf.raw_dx12().ok_or("FSR depth buffer is not Direct3D 12")?.raw.clone();
        let cw = render[0].min(sw - f.base[0].min(sw)).min(dst.texture().width());
        let ch = render[1].min(sh - f.base[1].min(sh)).min(dst.texture().height());
        let (bx, by) = (f.base[0], f.base[1]);
        let borrow = |r: &ID3D12Resource| -> std::mem::ManuallyDrop<Option<ID3D12Resource>> {
            // SAFETY: a borrowed COM pointer, never released (ManuallyDrop);
            // alive while the copy is recorded (kept by the encoder).
            std::mem::ManuallyDrop::new(Some(unsafe { std::mem::transmute_copy(r) }))
        };
        let footprint = |offset: u64, height: u32| D3D12_TEXTURE_COPY_LOCATION {
            pResource: borrow(&braw),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: offset,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: DXGI_FORMAT_R32_FLOAT, Width: sw, Height: height, Depth: 1, RowPitch: pitch },
                },
            },
        };
        let sub = |r: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
            pResource: borrow(r),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        enc.record_dx12(|ctx, cmd| {
            let whole = footprint(0, sh);
            let depth = sub(&src);
            // SAFETY: recording list; the depth texture (whole subresource
            // 0, resting layout allows copies) and the buffer (pitch-aligned
            // footprint that fits) live until the list has run.
            unsafe { cmd.list.CopyTextureRegion(&whole, 0, 0, 0, &depth, None) };
            rhi_dx12::gpu::Rec { ctx, list: &cmd.list }.barrier();
            let rows = footprint(by as u64 * pitch as u64, sh - by.min(sh));
            let to = sub(&dst_raw);
            let b = D3D12_BOX { left: bx, top: 0, front: 0, right: bx + cw, bottom: ch, back: 1 };
            // SAFETY: as above; the box lies inside the footprint (offset
            // 512-aligned: pitch is), the destination is R32Float.
            unsafe { cmd.list.CopyTextureRegion(&to, 0, 0, 0, &rows, Some(&b)) };
        });
        Ok(())
    }
}

impl Drop for Fsr {
    fn drop(&mut self) {
        if let Some(vkc) = self.device.raw_vk() {
            if let Ok(lib) = lib() {
                // SAFETY: the device is idle, so the context is not in use.
                unsafe {
                    let _ = vkc.device.device_wait_idle();
                    (lib.destroy)(&mut self.ctx, std::ptr::null());
                }
            }
            return;
        }
        #[cfg(windows)]
        if let (Ok(lib), Some(dx)) = (lib_for(true), self.device.raw_dx12()) {
            let _ = dx.wait_idle();
            // SAFETY: the queue is idle, so the context is not in use.
            unsafe { (lib.destroy)(&mut self.ctx, std::ptr::null()) };
        }
    }
}

/// The FSR quality mode for a render share (for logs and tests).
pub fn quality_for(ratio: f32) -> u32 {
    quality_mode(ratio)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn layouts_match_the_headers() {
        assert_eq!(size_of::<Header>(), 16);
        assert_eq!(size_of::<ResourceDesc>(), 32);
        assert_eq!(size_of::<Resource>(), 48);
        assert_eq!(offset_of!(Resource, state), 40);
        assert_eq!(size_of::<CreateBackendVk>(), 40);
        assert_eq!(size_of::<CreateBackendDx12>(), 24);
        assert_eq!(offset_of!(CreateBackendDx12, device), 16);
        assert_eq!(size_of::<CreateUpscale>(), 48);
        assert_eq!(offset_of!(CreateUpscale, message), 40);
        assert_eq!(offset_of!(DispatchUpscale, color), 24);
        assert_eq!(offset_of!(DispatchUpscale, output), 24 + 6 * 48);
        assert_eq!(offset_of!(DispatchUpscale, jitter), 360);
        assert_eq!(offset_of!(DispatchUpscale, enable_sharpening), 392);
        assert_eq!(offset_of!(DispatchUpscale, sharpness), 396);
        assert_eq!(offset_of!(DispatchUpscale, reset), 408);
        assert_eq!(offset_of!(DispatchUpscale, camera_near), 412);
        assert_eq!(offset_of!(DispatchUpscale, flags), 428);
        assert_eq!(size_of::<DispatchUpscale>(), 432);
        assert_eq!(size_of::<QueryProviderVersion>(), 32);
    }

    #[test]
    fn quality_modes() {
        assert_eq!(quality_for(1.0), 0);
        assert_eq!(quality_for(1.0 / 1.5), 1);
        assert_eq!(quality_for(1.0 / 1.72), 2);
        assert_eq!(quality_for(0.5), 3);
        assert_eq!(quality_for(1.0 / 3.0), 4);
    }

    #[test]
    fn ids_match_the_headers() {
        assert_eq!(DISPATCH_UPSCALE, 0x0001_0001);
        assert_eq!(CREATE_UPSCALE_VERSION, 0x0001_000b);
        assert_eq!(BACKEND_VK, 0x0100_0003);
    }
}
