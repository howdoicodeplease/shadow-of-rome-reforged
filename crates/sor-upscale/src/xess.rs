//! Intel XeSS Super Resolution on our Vulkan device. XeSS runs on Intel Arc
//! (XMX) and, through its DP4a path, on other GPUs (NVIDIA, AMD incl. the
//! Steam Deck).
//!
//! `libxess.dll` (Intel licence, redistributable; github.com/intel/xess
//! `bin/`) is loaded at run time from next to the exe or a `xess-sdk`
//! folder. Its Vulkan path needs instance and device extensions and device
//! features, asked for while the device is made: see
//! [`instance_extensions`], [`device_extensions`] and [`device_features`].
//! The C declarations follow `xess.h` / `xess_vk.h` (SDK 3.0), checked by
//! the layout tests at the end.

use std::ffi::{c_char, c_void, CStr};
use std::sync::OnceLock;

use ash::vk;

use crate::vendor::{self, Frame, VkImage};

type Handle = *mut c_void;
type XResult = i32;
const SUCCESS: XResult = 0;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct V2 {
    x: u32,
    y: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Version {
    major: u16,
    minor: u16,
    patch: u16,
    reserved: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ImageViewInfo {
    view: vk::ImageView,
    image: vk::Image,
    range: vk::ImageSubresourceRange,
    format: vk::Format,
    width: u32,
    height: u32,
}

#[repr(C)]
#[derive(Default)]
struct ExecuteParams {
    color: ImageViewInfo,
    velocity: ImageViewInfo,
    depth: ImageViewInfo,
    exposure_scale: ImageViewInfo,
    responsive_mask: ImageViewInfo,
    output: ImageViewInfo,
    jitter_x: f32,
    jitter_y: f32,
    exposure: f32,
    reset: u32,
    input_width: u32,
    input_height: u32,
    color_base: V2,
    velocity_base: V2,
    depth_base: V2,
    mask_base: V2,
    reserved0: V2,
    output_base: V2,
}

#[repr(C)]
#[derive(Default)]
struct InitParams {
    output: V2,
    quality: u32,
    flags: u32,
    creation_node_mask: u32,
    visible_node_mask: u32,
    temp_buffer_heap: vk::DeviceMemory,
    buffer_heap_offset: u64,
    temp_texture_heap: vk::DeviceMemory,
    texture_heap_offset: u64,
    pipeline_cache: vk::PipelineCache,
}

/// `xess_d3d12_execute_params_t`.
#[repr(C)]
struct DxExecuteParams {
    color: *mut c_void,
    velocity: *mut c_void,
    depth: *mut c_void,
    exposure_scale: *mut c_void,
    responsive_mask: *mut c_void,
    output: *mut c_void,
    jitter_x: f32,
    jitter_y: f32,
    exposure: f32,
    reset: u32,
    input_width: u32,
    input_height: u32,
    color_base: V2,
    velocity_base: V2,
    depth_base: V2,
    mask_base: V2,
    reserved0: V2,
    output_base: V2,
    descriptor_heap: *mut c_void,
    descriptor_heap_offset: u32,
}

// xess_init_flags_t
const INVERTED_DEPTH: u32 = 1 << 1;
const LDR_INPUT_COLOR: u32 = 1 << 6;

// xess_quality_settings_t
const Q_ULTRA_PERFORMANCE: u32 = 100;
const Q_PERFORMANCE: u32 = 101;
const Q_BALANCED: u32 = 102;
const Q_QUALITY: u32 = 103;
const Q_AA: u32 = 106;

type GetInstanceExtFn = unsafe extern "C" fn(count: *mut u32, names: *mut *const *const c_char, min_api: *mut u32) -> XResult;
type GetDeviceExtFn = unsafe extern "C" fn(vk::Instance, vk::PhysicalDevice, count: *mut u32, names: *mut *const *const c_char) -> XResult;
type GetDeviceFeaturesFn = unsafe extern "C" fn(vk::Instance, vk::PhysicalDevice, features: *mut *mut c_void) -> XResult;
type CreateFn = unsafe extern "C" fn(vk::Instance, vk::PhysicalDevice, vk::Device, *mut Handle) -> XResult;
type InitFn = unsafe extern "C" fn(Handle, *const InitParams) -> XResult;
type ExecuteFn = unsafe extern "C" fn(Handle, vk::CommandBuffer, *const ExecuteParams) -> XResult;
type DestroyFn = unsafe extern "C" fn(Handle) -> XResult;
type SetScaleFn = unsafe extern "C" fn(Handle, f32, f32) -> XResult;
type GetVersionFn = unsafe extern "C" fn(*mut Version) -> XResult;
type DxCreateFn = unsafe extern "C" fn(*mut c_void, *mut Handle) -> XResult;
type DxExecuteFn = unsafe extern "C" fn(Handle, *mut c_void, *const DxExecuteParams) -> XResult;

/// The Direct3D 12 entry points (`xess_d3d12.h`;
/// `xess_d3d12_init_params_t` has [`InitParams`]' layout, with null heaps
/// and pipeline library).
struct DxFns {
    create: DxCreateFn,
    init: InitFn,
    execute: DxExecuteFn,
}

struct Lib {
    _lib: libloading::Library,
    instance_ext: GetInstanceExtFn,
    device_ext: GetDeviceExtFn,
    device_features: GetDeviceFeaturesFn,
    create: CreateFn,
    init: InitFn,
    execute: ExecuteFn,
    destroy: DestroyFn,
    set_jitter_scale: SetScaleFn,
    set_velocity_scale: SetScaleFn,
    version: String,
    dx: Option<DxFns>,
}

const DLL: &str = "libxess.dll";

fn lib() -> Result<&'static Lib, String> {
    static LIB: OnceLock<Result<Lib, String>> = OnceLock::new();
    LIB.get_or_init(|| {
        if !cfg!(windows) {
            return Err("XeSS is Windows-only (Steam Deck runs the Windows build under Proton)".into());
        }
        if std::env::var("SOR_XESS").is_ok_and(|v| v == "0") {
            return Err("turned off by SOR_XESS=0".into());
        }
        let dirs = vendor::search_dirs("SOR_XESS_DLLS", "xess-sdk");
        let path = vendor::find(&dirs, DLL).ok_or_else(|| format!("{DLL} not found next to the game or in xess-sdk\\"))?;
        // SAFETY: Intel's signed library; the symbols have the C
        // signatures of xess.h / xess_vk.h.
        unsafe {
            let lib = libloading::Library::new(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            macro_rules! sym {
                ($t:ty, $n:literal) => {
                    *lib.get::<$t>(concat!($n, "\0").as_bytes()).map_err(|e| format!("{}: {e}", $n))?
                };
            }
            let get_version: GetVersionFn = sym!(GetVersionFn, "xessGetVersion");
            let mut v = Version::default();
            let version = if get_version(&mut v) == SUCCESS { format!("{}.{}.{}", v.major, v.minor, v.patch) } else { "?".into() };
            Ok(Lib {
                instance_ext: sym!(GetInstanceExtFn, "xessVKGetRequiredInstanceExtensions"),
                device_ext: sym!(GetDeviceExtFn, "xessVKGetRequiredDeviceExtensions"),
                device_features: sym!(GetDeviceFeaturesFn, "xessVKGetRequiredDeviceFeatures"),
                create: sym!(CreateFn, "xessVKCreateContext"),
                init: sym!(InitFn, "xessVKInit"),
                execute: sym!(ExecuteFn, "xessVKExecute"),
                destroy: sym!(DestroyFn, "xessDestroyContext"),
                set_jitter_scale: sym!(SetScaleFn, "xessSetJitterScale"),
                set_velocity_scale: sym!(SetScaleFn, "xessSetVelocityScale"),
                version,
                dx: (|| -> Result<DxFns, String> {
                    Ok(DxFns {
                        create: sym!(DxCreateFn, "xessD3D12CreateContext"),
                        init: sym!(InitFn, "xessD3D12Init"),
                        execute: sym!(DxExecuteFn, "xessD3D12Execute"),
                    })
                })()
                .ok(),
                _lib: lib,
            })
        }
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// Whether `libxess.dll` is where the game can load it.
pub fn available() -> bool {
    lib().is_ok()
}

/// The library's version, e.g. "3.0.0".
pub fn version() -> Option<&'static str> {
    lib().ok().map(|l| l.version.as_str())
}

fn names(ptr: *const *const c_char, count: u32) -> Vec<&'static CStr> {
    if ptr.is_null() {
        return Vec::new();
    }
    // SAFETY: XeSS returns `count` NUL-terminated names it keeps for the
    // process's life (xess_vk.h: "owned by XeSS-SR and must not be freed").
    unsafe { std::slice::from_raw_parts(ptr, count as usize).iter().filter(|p| !p.is_null()).map(|p| CStr::from_ptr(*p)).collect() }
}

/// Instance extensions XeSS needs (empty without the library).
pub fn instance_extensions() -> Vec<&'static CStr> {
    let Ok(lib) = lib() else { return Vec::new() };
    let (mut count, mut ptr, mut api) = (0u32, std::ptr::null(), 0u32);
    // SAFETY: out-pointers to locals.
    if unsafe { (lib.instance_ext)(&mut count, &mut ptr, &mut api) } != SUCCESS {
        return Vec::new();
    }
    names(ptr, count)
}

/// Device extensions XeSS needs on `pd` (empty when it can't run there).
pub fn device_extensions(instance: &ash::Instance, pd: vk::PhysicalDevice) -> Vec<&'static CStr> {
    let Ok(lib) = lib() else { return Vec::new() };
    let (mut count, mut ptr) = (0u32, std::ptr::null());
    // SAFETY: valid instance and physical device; out-pointers to locals.
    if unsafe { (lib.device_ext)(instance.handle(), pd, &mut count, &mut ptr) } != SUCCESS {
        return Vec::new();
    }
    names(ptr, count)
}

/// Turns on the device features XeSS needs in the `VkPhysicalDeviceFeatures2`
/// chain at `features` (XeSS sets fields in the structures there and
/// appends ones it owns). Nothing without the library.
///
/// # Safety
/// `features` points at a valid `VkPhysicalDeviceFeatures2` chain that
/// lives until the device is made.
pub unsafe fn device_features(instance: &ash::Instance, pd: vk::PhysicalDevice, features: *mut c_void) {
    let Ok(lib) = lib() else { return };
    let mut p = features;
    // SAFETY: the caller's contract.
    let r = unsafe { (lib.device_features)(instance.handle(), pd, &mut p) };
    if r != SUCCESS {
        eprintln!("XeSS: device features not available (code {r})");
    }
}

fn quality(ratio: f32) -> u32 {
    match ratio {
        r if r > 0.95 => Q_AA,
        r if r > 0.62 => Q_QUALITY,
        r if r > 0.54 => Q_BALANCED,
        r if r > 0.4 => Q_PERFORMANCE,
        _ => Q_ULTRA_PERFORMANCE,
    }
}

fn info(i: &VkImage) -> ImageViewInfo {
    ImageViewInfo { view: i.view, image: i.image, range: i.range(), format: i.format, width: i.width, height: i.height }
}

/// One XeSS context: render size, output size.
pub struct Xess {
    device: gpu::Device,
    ctx: Handle,
    size: ([u32; 2], [u32; 2]),
    dx12: bool,
}

// SAFETY: the context is used from one thread at a time (the renderer's).
unsafe impl Send for Xess {}

impl Xess {
    /// Makes XeSS from `render` to `out` pixels (Vulkan or Direct3D 12).
    pub fn new(device: &gpu::Device, render: [u32; 2], out: [u32; 2]) -> Result<Self, String> {
        let lib = lib()?;
        let dx12 = device.raw_vk().is_none();
        let mut ctx: Handle = std::ptr::null_mut();
        let r = if let Some(vkc) = device.raw_vk() {
            // SAFETY: this device's handles.
            unsafe { (lib.create)(vkc.instance.handle(), vkc.physical, vkc.device.handle(), &mut ctx) }
        } else {
            let dx = lib.dx.as_ref().ok_or("this libxess.dll has no Direct3D 12 entry points")?;
            let dev = dx_device(device)?;
            // SAFETY: this device's ID3D12Device, alive while `device` is.
            unsafe { (dx.create)(dev, &mut ctx) }
        };
        if r != SUCCESS || ctx.is_null() {
            return Err(format!("XeSS context not made (code {r}; the device may lack its extensions)"));
        }
        let me = Xess { device: device.clone(), ctx, size: (render, out), dx12 };
        let ratio = (render[0] as f32 / out[0].max(1) as f32).max(render[1] as f32 / out[1].max(1) as f32);
        let init = InitParams {
            output: V2 { x: out[0], y: out[1] },
            quality: quality(ratio),
            flags: INVERTED_DEPTH | LDR_INPUT_COLOR,
            creation_node_mask: 1,
            visible_node_mask: 1,
            ..Default::default()
        };
        let init_fn = match (dx12, lib.dx.as_ref()) {
            (true, Some(dx)) => dx.init,
            _ => lib.init,
        };
        // SAFETY: live context; XeSS builds its pipelines here (blocking).
        let r = unsafe { init_fn(me.ctx, &init) };
        if r != SUCCESS {
            return Err(format!("XeSS init failed (code {r})"));
        }
        Ok(me)
    }

    pub fn size(&self) -> ([u32; 2], [u32; 2]) {
        self.size
    }

    /// Records XeSS for `f` into `enc`.
    pub fn evaluate(&mut self, enc: &mut gpu::CommandEncoder, f: &Frame) -> Result<(), String> {
        #[cfg(windows)]
        if self.dx12 {
            return self.evaluate_dx12(enc, f);
        }
        let lib = lib()?;
        vendor::keep(enc, &[f.color, f.depth, f.motion, f.output]);
        let ins = [VkImage::of(f.color), VkImage::of(f.depth), VkImage::of(f.motion)];
        let out = VkImage::of(f.output);
        let render = [f.render[0].min(self.size.0[0]), f.render[1].min(self.size.0[1])];
        let base = V2 { x: f.base[0], y: f.base[1] };
        let p = ExecuteParams {
            color: info(&ins[0]),
            depth: info(&ins[1]),
            velocity: info(&ins[2]),
            output: info(&out),
            jitter_x: f.jitter[0],
            jitter_y: f.jitter[1],
            exposure: 1.0,
            reset: f.reset as u32,
            input_width: render[0],
            input_height: render[1],
            color_base: base,
            velocity_base: base,
            depth_base: base,
            ..Default::default()
        };
        // SAFETY: live context; plain setters.
        unsafe {
            (lib.set_jitter_scale)(self.ctx, 1.0, 1.0);
            (lib.set_velocity_scale)(self.ctx, f.mv_scale[0], f.mv_scale[1]);
        }
        let ctx = self.ctx;
        let mut r = SUCCESS;
        enc.record_vk(|vkc, cb| {
            vendor::layouts(vkc, cb, &ins, vk::ImageLayout::GENERAL, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
            // SAFETY: the images live until the command buffer has run
            // (kept above); inputs in SHADER_READ_ONLY_OPTIMAL, output in
            // GENERAL, as XeSS requires; it records compute work only.
            r = unsafe { (lib.execute)(ctx, cb, &p) };
            vendor::layouts(vkc, cb, &ins, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, vk::ImageLayout::GENERAL);
        });
        if r != SUCCESS {
            return Err(format!("XeSS execute failed (code {r})"));
        }
        Ok(())
    }
}

#[cfg(windows)]
fn dx_device(device: &gpu::Device) -> Result<*mut c_void, String> {
    use rhi_dx12::windows::core::Interface;
    Ok(device.raw_dx12().ok_or("XeSS needs Vulkan or Direct3D 12")?.device.as_raw())
}

#[cfg(not(windows))]
fn dx_device(_: &gpu::Device) -> Result<*mut c_void, String> {
    Err("XeSS needs the Vulkan API".into())
}

#[cfg(windows)]
impl Xess {
    fn evaluate_dx12(&mut self, enc: &mut gpu::CommandEncoder, f: &Frame) -> Result<(), String> {
        use rhi_dx12::windows::core::Interface;
        let lib = lib()?;
        let dx = lib.dx.as_ref().ok_or("this libxess.dll has no Direct3D 12 entry points")?;
        vendor::keep(enc, &[f.color, f.depth, f.motion, f.output]);
        let ins = [vendor::dx::raw(f.color)?, vendor::dx::raw(f.depth)?, vendor::dx::raw(f.motion)?];
        let out = vendor::dx::raw(f.output)?;
        let render = [f.render[0].min(self.size.0[0]), f.render[1].min(self.size.0[1])];
        let base = V2 { x: f.base[0], y: f.base[1] };
        let p = DxExecuteParams {
            color: ins[0].as_raw(),
            velocity: ins[2].as_raw(),
            depth: ins[1].as_raw(),
            exposure_scale: std::ptr::null_mut(),
            responsive_mask: std::ptr::null_mut(),
            output: out.as_raw(),
            jitter_x: f.jitter[0],
            jitter_y: f.jitter[1],
            exposure: 1.0,
            reset: f.reset as u32,
            input_width: render[0],
            input_height: render[1],
            color_base: base,
            velocity_base: base,
            depth_base: base,
            mask_base: V2::default(),
            reserved0: V2::default(),
            output_base: V2::default(),
            descriptor_heap: std::ptr::null_mut(),
            descriptor_heap_offset: 0,
        };
        // SAFETY: live context; plain setters.
        unsafe {
            (lib.set_jitter_scale)(self.ctx, 1.0, 1.0);
            (lib.set_velocity_scale)(self.ctx, f.mv_scale[0], f.mv_scale[1]);
        }
        let ctx = self.ctx;
        let mut r = SUCCESS;
        vendor::dx::around(enc, &ins, &out, |list| {
            // SAFETY: the resources live until the list has run (kept
            // above), inputs readable and output writable (`around`); XeSS
            // records compute work into `list`.
            r = unsafe { (dx.execute)(ctx, list, &p) };
        });
        if r != SUCCESS {
            return Err(format!("XeSS execute failed (code {r})"));
        }
        Ok(())
    }
}

impl Drop for Xess {
    fn drop(&mut self) {
        let Ok(lib) = lib() else { return };
        if let Some(vkc) = self.device.raw_vk() {
            // SAFETY: the device is idle, so the context is not in use.
            unsafe {
                let _ = vkc.device.device_wait_idle();
                (lib.destroy)(self.ctx);
            }
            return;
        }
        #[cfg(windows)]
        if let Some(dx) = self.device.raw_dx12() {
            let _ = dx.wait_idle();
            // SAFETY: the queue is idle, so the context is not in use.
            unsafe { (lib.destroy)(self.ctx) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn layouts_match_the_headers() {
        assert_eq!(size_of::<ImageViewInfo>(), 48);
        assert_eq!(offset_of!(ExecuteParams, jitter_x), 288);
        assert_eq!(offset_of!(ExecuteParams, input_width), 304);
        assert_eq!(offset_of!(ExecuteParams, color_base), 312);
        assert_eq!(offset_of!(ExecuteParams, output_base), 352);
        assert_eq!(size_of::<ExecuteParams>(), 360);
        assert_eq!(offset_of!(InitParams, temp_buffer_heap), 24);
        assert_eq!(size_of::<InitParams>(), 64);
        assert_eq!(offset_of!(DxExecuteParams, jitter_x), 48);
        assert_eq!(offset_of!(DxExecuteParams, color_base), 72);
        assert_eq!(offset_of!(DxExecuteParams, descriptor_heap), 120);
        assert_eq!(size_of::<DxExecuteParams>(), 136);
    }

    #[test]
    fn qualities() {
        assert_eq!(quality(1.0), Q_AA);
        assert_eq!(quality(1.0 / 1.5), Q_QUALITY);
        assert_eq!(quality(1.0 / 1.72), Q_BALANCED);
        assert_eq!(quality(0.5), Q_PERFORMANCE);
        assert_eq!(quality(1.0 / 3.0), Q_ULTRA_PERFORMANCE);
    }
}
