//! NVIDIA DLSS Super Resolution (here at 1:1, DLAA) on wgpu's Vulkan
//! backend, through NGX. Structure after `dlss_wgpu` (bevyengine,
//! MIT/Apache-2.0), with the NGX declarations written out (`ngx.rs`).

use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::{Arc, Mutex};

use ash::vk;
use wgpu::hal::api::Vulkan;

use crate::ngx::{self, name, check};

/// This program's NGX project id (any fixed UUID; engine type "custom").
const PROJECT_ID: &str = "6f1d3c52-9a4e-4b7d-8c21-5e0a7b9d2f13";
const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

fn wide(s: &std::ffi::OsStr) -> Vec<ngx::WChar> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        s.encode_wide().chain([0]).collect()
    }
    #[cfg(not(windows))]
    {
        s.to_string_lossy().chars().map(|c| c as ngx::WChar).chain([0]).collect()
    }
}

/// Owned strings behind an NGX feature description (pointers into these
/// stay valid while it lives).
struct Discovery {
    project: CString,
    engine: CString,
    data_path: Vec<ngx::WChar>,
    paths: Vec<Vec<ngx::WChar>>,
    path_ptrs: Vec<*const ngx::WChar>,
    common: Box<ngx::FeatureCommonInfo>,
}

impl Discovery {
    fn new() -> Box<Self> {
        // Folders searched for nvngx_dlss.dll after the exe's own: the
        // SDK's, when built on this machine.
        let mut paths = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                paths.push(wide(dir.as_os_str()));
            }
        }
        paths.push(wide(std::ffi::OsStr::new(env!("SOR_DLSS_SDK_DLLS"))));
        let mut d = Box::new(Discovery {
            project: CString::new(PROJECT_ID).expect("no NUL"),
            engine: CString::new(ENGINE_VERSION).expect("no NUL"),
            data_path: wide(std::env::temp_dir().as_os_str()),
            paths,
            path_ptrs: Vec::new(),
            common: Box::new(ngx::FeatureCommonInfo {
                path_list: ngx::PathListInfo { path: std::ptr::null(), length: 0 },
                internal: std::ptr::null_mut(),
                logging: ngx::LoggingInfo { callback: None, minimum_level: 0, disable_other_sinks: false },
            }),
        });
        d.path_ptrs = d.paths.iter().map(|p| p.as_ptr()).collect();
        d.common.path_list = ngx::PathListInfo { path: d.path_ptrs.as_ptr(), length: d.path_ptrs.len() as u32 };
        d
    }

    fn info(&self, feature: i32) -> ngx::FeatureDiscoveryInfo {
        ngx::FeatureDiscoveryInfo {
            sdk_version: ngx::VERSION_API,
            feature_id: feature,
            identifier: ngx::ApplicationIdentifier {
                ty: ngx::IDENTIFIER_PROJECT_ID,
                v: ngx::IdentifierV {
                    project: ngx::ProjectIdDescription {
                        project_id: self.project.as_ptr(),
                        engine_type: ngx::ENGINE_TYPE_CUSTOM,
                        engine_version: self.engine.as_ptr(),
                    },
                },
            },
            application_data_path: self.data_path.as_ptr(),
            feature_info: &*self.common,
        }
    }
}

/// NGX hands out extension names it keeps for the process's life; they
/// are copied into leaked `CStr`s because wgpu's callbacks want `'static`.
fn leak_names(props: *mut vk::ExtensionProperties, count: u32) -> Vec<&'static CStr> {
    if props.is_null() || count == 0 {
        return Vec::new();
    }
    // SAFETY: NGX returned `count` properties at `props`.
    let props = unsafe { std::slice::from_raw_parts(props, count as usize) };
    props
        .iter()
        .filter_map(|p| p.extension_name_as_c_str().ok())
        .map(|c| &*Box::leak(c.to_owned().into_boxed_c_str()))
        .collect()
}

/// The Vulkan instance extensions DLSS needs (empty if NGX can't say).
pub fn instance_extensions() -> Vec<&'static CStr> {
    let d = Discovery::new();
    let info = d.info(ngx::FEATURE_SUPER_SAMPLING);
    let mut count = 0u32;
    let mut props = std::ptr::null_mut();
    // SAFETY: `info` points into `d`, alive for the call.
    let r = unsafe { ngx::NVSDK_NGX_VULKAN_GetFeatureInstanceExtensionRequirements(&info, &mut count, &mut props) };
    if r != ngx::SUCCESS {
        return Vec::new();
    }
    leak_names(props, count)
}

/// A wgpu Vulkan instance with the instance extensions DLSS needs (the
/// app makes its instance with this when DLSS is chosen). `None`: use a
/// normal instance.
pub fn create_instance(desc: &wgpu::InstanceDescriptor) -> Option<wgpu::Instance> {
    let want = instance_extensions();
    let hal_desc = wgpu::hal::InstanceDescriptor {
        name: "wgpu",
        flags: desc.flags,
        memory_budget_thresholds: desc.memory_budget_thresholds,
        backend_options: desc.backend_options.clone(),
        telemetry: None,
        display: None,
    };
    let cb = Box::new(move |args: wgpu::hal::vulkan::CreateInstanceCallbackArgs<'_, '_, '_>| {
        // SAFETY: a plain query on wgpu's loaded Vulkan entry.
        let have = unsafe { args.entry.enumerate_instance_extension_properties(None) }.unwrap_or_default();
        for e in &want {
            let supported = have.iter().any(|p| p.extension_name_as_c_str() == Ok(*e));
            if supported && !args.extensions.contains(e) {
                args.extensions.push(e);
            }
        }
    });
    // SAFETY: the callback only adds supported extensions, as the hal
    // contract asks; the instance is handed straight to wgpu.
    let raw = unsafe { wgpu::hal::vulkan::Instance::init_with_callback(&hal_desc, Some(cb)) }.ok()?;
    // SAFETY: `raw` is a freshly made Vulkan hal instance.
    Some(unsafe { wgpu::Instance::from_hal::<Vulkan>(raw) })
}

/// The Vulkan device extensions DLSS needs on `adapter` that it has
/// (pass them to the device creation). Empty when not Vulkan, not
/// supported, or not an NVIDIA GPU.
pub fn device_extensions(adapter: &wgpu::Adapter) -> Vec<&'static CStr> {
    // SAFETY: read-only use of the hal adapter's handles.
    let Some(hal) = (unsafe { adapter.as_hal::<Vulkan>() }) else { return Vec::new() };
    let instance = hal.shared_instance().raw_instance();
    let pd = hal.raw_physical_device();
    let d = Discovery::new();
    let info = d.info(ngx::FEATURE_SUPER_SAMPLING);
    let mut count = 0u32;
    let mut props = std::ptr::null_mut();
    // SAFETY: valid instance and physical device handles; `info` lives.
    let r = unsafe { ngx::NVSDK_NGX_VULKAN_GetFeatureDeviceExtensionRequirements(instance.handle(), pd, &info, &mut count, &mut props) };
    if r != ngx::SUCCESS {
        return Vec::new();
    }
    let want = leak_names(props, count);
    // SAFETY: valid physical device of this instance.
    let have = unsafe { instance.enumerate_device_extension_properties(pd) }.unwrap_or_default();
    let all = want.iter().all(|e| have.iter().any(|p| p.extension_name_as_c_str() == Ok(*e)));
    if all { want } else { Vec::new() }
}

/// NGX for one wgpu device (made once; shut down when the last user goes).
pub struct Sdk {
    params: *mut ngx::Parameter,
    device: wgpu::Device,
    _disc: Box<Discovery>,
}

// SAFETY: NGX parameter blocks may be used from any thread as long as
// calls are not concurrent; every use goes through `Mutex<Sdk>`.
unsafe impl Send for Sdk {}

impl Sdk {
    /// Starts NGX on `device` (Vulkan only) and checks that DLSS can run.
    pub fn new(device: &wgpu::Device) -> Result<Arc<Mutex<Sdk>>, String> {
        let disc = Discovery::new();
        // SAFETY: read-only use of the hal device's handles.
        let hal = unsafe { device.as_hal::<Vulkan>() }.ok_or("DLSS needs the Vulkan API")?;
        let inst = hal.shared_instance();
        let raw_instance = inst.raw_instance();
        let mut params = std::ptr::null_mut();
        // SAFETY: handles are this device's; strings live in `disc`.
        unsafe {
            check(
                ngx::NVSDK_NGX_VULKAN_Init_with_ProjectID(
                    disc.project.as_ptr(),
                    ngx::ENGINE_TYPE_CUSTOM,
                    disc.engine.as_ptr(),
                    disc.data_path.as_ptr(),
                    raw_instance.handle(),
                    hal.raw_physical_device(),
                    hal.raw_device().handle(),
                    inst.entry().static_fn().get_instance_proc_addr,
                    raw_instance.fp_v1_0().get_device_proc_addr,
                    &*disc.common,
                    ngx::VERSION_API,
                ),
                "NGX init",
            )?;
            check(ngx::NVSDK_NGX_VULKAN_GetCapabilityParameters(&mut params), "NGX parameters")?;
            let mut ok = 0i32;
            let r = ngx::NVSDK_NGX_Parameter_GetI(params, name::SUPER_SAMPLING_AVAILABLE.as_ptr().cast(), &mut ok);
            if r != ngx::SUCCESS || ok == 0 {
                ngx::NVSDK_NGX_VULKAN_DestroyParameters(params);
                ngx::NVSDK_NGX_VULKAN_Shutdown1(hal.raw_device().handle());
                return Err("DLSS is not available on this GPU or driver".into());
            }
        }
        drop(hal);
        Ok(Arc::new(Mutex::new(Sdk { params, device: device.clone(), _disc: disc })))
    }
}

impl Drop for Sdk {
    fn drop(&mut self) {
        // SAFETY: the device is idle before NGX lets go of it.
        unsafe {
            if let Some(hal) = self.device.as_hal::<Vulkan>() {
                let _ = hal.raw_device().device_wait_idle();
                ngx::NVSDK_NGX_VULKAN_DestroyParameters(self.params);
                ngx::NVSDK_NGX_VULKAN_Shutdown1(hal.raw_device().handle());
            }
        }
    }
}

/// The textures of one DLSS evaluation.
pub struct Inputs<'a> {
    pub color: &'a wgpu::TextureView,
    /// Depth, larger = nearer (the GS convention): the feature is made
    /// with `DepthInverted`.
    pub depth: &'a wgpu::TextureView,
    /// Last frame minus this one; `mv_scale` turns them into pixels.
    pub motion: &'a wgpu::TextureView,
    /// Made with `STORAGE_BINDING`.
    pub output: &'a wgpu::TextureView,
    /// This frame's sub-pixel jitter, in pixels.
    pub jitter: [f32; 2],
    pub mv_scale: [f32; 2],
    /// The rendered rectangle in `color`, `depth` and `motion`: top-left
    /// and size (the feature's render size at most).
    pub base: [u32; 2],
    pub render: [u32; 2],
    pub reset: bool,
}

/// One DLSS feature: render size, output size, quality.
pub struct Dlss {
    sdk: Arc<Mutex<Sdk>>,
    handle: *mut ngx::Handle,
    size: ([u32; 2], [u32; 2], i32),
}

// SAFETY: the handle is only used under the SDK's mutex.
unsafe impl Send for Dlss {}

fn set_ui(p: *mut ngx::Parameter, n: &[u8], v: u32) {
    // SAFETY: `n` is NUL-terminated; `p` is a live parameter block.
    unsafe { ngx::NVSDK_NGX_Parameter_SetUI(p, n.as_ptr() as *const c_char, v) }
}
fn set_i(p: *mut ngx::Parameter, n: &[u8], v: i32) {
    // SAFETY: as `set_ui`.
    unsafe { ngx::NVSDK_NGX_Parameter_SetI(p, n.as_ptr() as *const c_char, v) }
}
fn set_f(p: *mut ngx::Parameter, n: &[u8], v: f32) {
    // SAFETY: as `set_ui`.
    unsafe { ngx::NVSDK_NGX_Parameter_SetF(p, n.as_ptr() as *const c_char, v) }
}
fn set_ptr(p: *mut ngx::Parameter, n: &[u8], v: *mut c_void) {
    // SAFETY: as `set_ui`; NGX reads the pointee only during the next
    // evaluate, which happens while it lives.
    unsafe { ngx::NVSDK_NGX_Parameter_SetVoidPointer(p, n.as_ptr() as *const c_char, v) }
}

fn vk_format(f: wgpu::TextureFormat) -> vk::Format {
    use wgpu::TextureFormat as F;
    match f {
        F::Rgba16Float => vk::Format::R16G16B16A16_SFLOAT,
        F::Rg16Float => vk::Format::R16G16_SFLOAT,
        F::Rgba8Unorm => vk::Format::R8G8B8A8_UNORM,
        F::Rgba32Float => vk::Format::R32G32B32A32_SFLOAT,
        F::Rg32Float => vk::Format::R32G32_SFLOAT,
        F::Depth32Float => vk::Format::D32_SFLOAT,
        F::Depth24PlusStencil8 => vk::Format::D24_UNORM_S8_UINT,
        _ => vk::Format::UNDEFINED,
    }
}

fn resource(view: &wgpu::TextureView) -> Option<ngx::ResourceVk> {
    let tex = view.texture();
    // SAFETY: read-only use of the hal handles of live wgpu objects.
    // One hal guard at a time: wgpu's debug builds panic on a nested one.
    let iv = unsafe { view.as_hal::<Vulkan>()?.raw_handle() };
    let img = unsafe { tex.as_hal::<Vulkan>()?.raw_handle() };
    let depth = tex.format().is_depth_stencil_format();
    Some(ngx::ResourceVk {
        image_view_info: ngx::ImageViewInfoVk {
            image_view: iv,
            image: img,
            subresource_range: vk::ImageSubresourceRange {
                aspect_mask: if depth { vk::ImageAspectFlags::DEPTH } else { vk::ImageAspectFlags::COLOR },
                base_mip_level: 0,
                level_count: vk::REMAINING_MIP_LEVELS,
                base_array_layer: 0,
                layer_count: vk::REMAINING_ARRAY_LAYERS,
            },
            format: vk_format(tex.format()),
            width: tex.width(),
            height: tex.height(),
        },
        ty: ngx::RESOURCE_VK_TYPE_IMAGEVIEW,
        read_write: tex.usage().contains(wgpu::TextureUsages::STORAGE_BINDING),
    })
}

impl Dlss {
    /// Makes DLSS from `render` to `out` pixels at NGX quality `quality`
    /// (`PerfQualityValue`: 0 performance, 1 balanced, 2 quality, 3 ultra
    /// performance, 5 DLAA with render = out).
    pub fn new(sdk: &Arc<Mutex<Sdk>>, queue: &wgpu::Queue, render: [u32; 2], out: [u32; 2], quality: i32) -> Result<Self, String> {
        let s = sdk.lock().map_err(|_| "NGX lock")?;
        let p = s.params;
        set_ui(p, name::CREATION_NODE_MASK, 1);
        set_ui(p, name::VISIBILITY_NODE_MASK, 1);
        set_ui(p, name::WIDTH, render[0]);
        set_ui(p, name::HEIGHT, render[1]);
        set_ui(p, name::OUT_WIDTH, out[0]);
        set_ui(p, name::OUT_HEIGHT, out[1]);
        set_i(p, name::PERF_QUALITY_VALUE, quality);
        set_i(p, name::DLSS_FEATURE_CREATE_FLAGS, ngx::DLSS_FLAG_DEPTH_INVERTED | ngx::DLSS_FLAG_AUTO_EXPOSURE);
        set_i(p, name::DLSS_ENABLE_OUTPUT_SUBRECTS, 0);
        let mut enc = s.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("dlss create") });
        let mut handle = std::ptr::null_mut();
        // SAFETY: NGX records its setup into wgpu's open command buffer,
        // which is submitted right after.
        let r = unsafe {
            let dev = s.device.as_hal::<Vulkan>().ok_or("not Vulkan")?.raw_device().handle();
            enc.as_hal_mut::<Vulkan, _, _>(|e| match e {
                Some(e) => ngx::NVSDK_NGX_VULKAN_CreateFeature1(dev, e.raw_handle(), ngx::FEATURE_SUPER_SAMPLING, p, &mut handle),
                None => ngx::FAIL | 2,
            })
        };
        queue.submit([enc.finish()]);
        check(r, "DLSS create")?;
        drop(s);
        Ok(Dlss { sdk: sdk.clone(), handle, size: (render, out, quality) })
    }

    /// (render size, output size, quality) it was made for.
    pub fn size(&self) -> ([u32; 2], [u32; 2], i32) {
        self.size
    }

    /// Records DLSS for `i`. The inputs are moved to shader-read and the
    /// output to storage in `enc`; the returned command buffer must be
    /// submitted right after `enc`'s, in the same submit.
    pub fn evaluate(&mut self, enc: &mut wgpu::CommandEncoder, i: &Inputs) -> Result<wgpu::CommandBuffer, String> {
        let s = self.sdk.lock().map_err(|_| "NGX lock")?;
        let (mut color, mut depth, mut motion, mut output) = match (resource(i.color), resource(i.depth), resource(i.motion), resource(i.output)) {
            (Some(a), Some(b), Some(c), Some(d)) => (a, b, c, d),
            _ => return Err("DLSS inputs are not Vulkan textures".into()),
        };
        fn res(v: &wgpu::TextureView) -> wgpu::TextureTransition<&wgpu::Texture> {
            wgpu::TextureTransition { texture: v.texture(), selector: None, state: wgpu::TextureUses::RESOURCE }
        }
        enc.transition_resources(
            std::iter::empty(),
            [
                res(i.color),
                res(i.depth),
                res(i.motion),
                wgpu::TextureTransition { texture: i.output.texture(), selector: None, state: wgpu::TextureUses::STORAGE_READ_WRITE },
            ]
            .into_iter(),
        );
        let p = s.params;
        let ptr = |r: &mut ngx::ResourceVk| r as *mut ngx::ResourceVk as *mut c_void;
        set_ptr(p, name::COLOR, ptr(&mut color));
        set_ptr(p, name::OUTPUT, ptr(&mut output));
        set_ptr(p, name::DEPTH, ptr(&mut depth));
        set_ptr(p, name::MOTION_VECTORS, ptr(&mut motion));
        set_f(p, name::JITTER_OFFSET_X, i.jitter[0]);
        set_f(p, name::JITTER_OFFSET_Y, i.jitter[1]);
        set_f(p, name::SHARPNESS, 0.0);
        set_i(p, name::RESET, i.reset as i32);
        set_f(p, name::MV_SCALE_X, if i.mv_scale[0] == 0.0 { 1.0 } else { i.mv_scale[0] });
        set_f(p, name::MV_SCALE_Y, if i.mv_scale[1] == 0.0 { 1.0 } else { i.mv_scale[1] });
        set_ptr(p, name::TRANSPARENCY_MASK, std::ptr::null_mut());
        set_ptr(p, name::EXPOSURE_TEXTURE, std::ptr::null_mut());
        set_ptr(p, name::BIAS_CURRENT_COLOR_MASK, std::ptr::null_mut());
        set_ui(p, name::TONEMAPPER_TYPE, 0);
        for (n, v) in [
            (name::COLOR_SUBRECT_BASE_X, i.base[0]),
            (name::COLOR_SUBRECT_BASE_Y, i.base[1]),
            (name::DEPTH_SUBRECT_BASE_X, i.base[0]),
            (name::DEPTH_SUBRECT_BASE_Y, i.base[1]),
            (name::MV_SUBRECT_BASE_X, i.base[0]),
            (name::MV_SUBRECT_BASE_Y, i.base[1]),
            (name::OUTPUT_SUBRECT_BASE_X, 0),
            (name::OUTPUT_SUBRECT_BASE_Y, 0),
        ] {
            set_ui(p, n, v);
        }
        set_ui(p, name::RENDER_SUBRECT_WIDTH, i.render[0].min(self.size.0[0]));
        set_ui(p, name::RENDER_SUBRECT_HEIGHT, i.render[1].min(self.size.0[1]));
        set_f(p, name::PRE_EXPOSURE, 1.0);
        set_f(p, name::EXPOSURE_SCALE, 1.0);
        set_f(p, name::FRAME_TIME_DELTA, 0.0);
        let mut denc = s.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("dlss") });
        // SAFETY: the resources above live until after this call (NGX
        // copies what it needs while recording); the command buffer is
        // wgpu's open one, finished and submitted by the caller after
        // `enc`.
        let r = unsafe {
            denc.as_hal_mut::<Vulkan, _, _>(|e| match e {
                Some(e) => ngx::NVSDK_NGX_VULKAN_EvaluateFeature_C(e.raw_handle(), self.handle, p, std::ptr::null()),
                None => ngx::FAIL | 2,
            })
        };
        check(r, "DLSS evaluate")?;
        Ok(denc.finish())
    }
}

impl Drop for Dlss {
    fn drop(&mut self) {
        if let Ok(s) = self.sdk.lock() {
            // SAFETY: the device is idle, so the feature is not in use.
            unsafe {
                if let Some(hal) = s.device.as_hal::<Vulkan>() {
                    let _ = hal.raw_device().device_wait_idle();
                }
                ngx::NVSDK_NGX_VULKAN_ReleaseFeature(self.handle);
            }
        }
    }
}
