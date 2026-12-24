//! NVIDIA DLSS Super Resolution (here at 1:1, DLAA) on our Vulkan backend
//! (sor-gpu / rhi-vk), through NGX. Structure after `dlss_wgpu` (bevyengine,
//! MIT/Apache-2.0), with the NGX declarations written out (`ngx.rs`).

use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::{Arc, Mutex};

use ash::vk;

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
fn sr_instance_extensions() -> Vec<&'static CStr> {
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

/// The Vulkan device extensions DLSS needs on `pd` that it has (rhi-vk
/// asks while it makes the device: `Options::extra_device_extensions`).
/// Empty when not supported or not an NVIDIA GPU.
fn sr_device_extensions(instance: &ash::Instance, pd: vk::PhysicalDevice) -> Vec<&'static CStr> {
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

/// NGX for one device (made once; shut down when the last user goes).
pub struct Sdk {
    params: *mut ngx::Parameter,
    device: gpu::Device,
    _disc: Box<Discovery>,
}

// SAFETY: NGX parameter blocks may be used from any thread as long as
// calls are not concurrent; every use goes through `Mutex<Sdk>`.
unsafe impl Send for Sdk {}

impl Sdk {
    /// Starts NGX on `device` (Vulkan or Direct3D 12) and checks that DLSS
    /// can run.
    pub fn new(device: &gpu::Device) -> Result<Arc<Mutex<Sdk>>, String> {
        let disc = Discovery::new();
        #[cfg(windows)]
        if let Some(ctx) = device.raw_dx12() {
            use windows::core::Interface;
            let dev = ctx.device.as_raw();
            let mut params = std::ptr::null_mut();
            // SAFETY: the live D3D12 device; strings live in `disc`.
            unsafe {
                check(
                    ngx::NVSDK_NGX_D3D12_Init_with_ProjectID(
                        disc.project.as_ptr(),
                        ngx::ENGINE_TYPE_CUSTOM,
                        disc.engine.as_ptr(),
                        disc.data_path.as_ptr(),
                        dev,
                        &*disc.common,
                        ngx::VERSION_API,
                    ),
                    "NGX init (D3D12)",
                )?;
                check(ngx::NVSDK_NGX_D3D12_GetCapabilityParameters(&mut params), "NGX parameters")?;
                let mut ok = 0i32;
                let r = ngx::NVSDK_NGX_Parameter_GetI(params, name::SUPER_SAMPLING_AVAILABLE.as_ptr().cast(), &mut ok);
                if r != ngx::SUCCESS || ok == 0 {
                    ngx::NVSDK_NGX_D3D12_DestroyParameters(params);
                    ngx::NVSDK_NGX_D3D12_Shutdown1(dev);
                    return Err("DLSS is not available on this GPU or driver".into());
                }
            }
            set_i(params, name::FREE_MEM_ON_RELEASE, crate::free_on_release() as i32);
            return Ok(Arc::new(Mutex::new(Sdk { params, device: device.clone(), _disc: disc })));
        }
        let ctx = device.raw_vk().ok_or("DLSS needs Vulkan or Direct3D 12")?.clone();
        let mut params = std::ptr::null_mut();
        // SAFETY: handles are this device's; strings live in `disc`.
        unsafe {
            check(
                ngx::NVSDK_NGX_VULKAN_Init_with_ProjectID(
                    disc.project.as_ptr(),
                    ngx::ENGINE_TYPE_CUSTOM,
                    disc.engine.as_ptr(),
                    disc.data_path.as_ptr(),
                    ctx.instance.handle(),
                    ctx.physical,
                    ctx.device.handle(),
                    ctx.entry.static_fn().get_instance_proc_addr,
                    ctx.instance.fp_v1_0().get_device_proc_addr,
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
                ngx::NVSDK_NGX_VULKAN_Shutdown1(ctx.device.handle());
                return Err("DLSS is not available on this GPU or driver".into());
            }
        }
        set_i(params, name::FREE_MEM_ON_RELEASE, crate::free_on_release() as i32);
        Ok(Arc::new(Mutex::new(Sdk { params, device: device.clone(), _disc: disc })))
    }
}

impl Drop for Sdk {
    fn drop(&mut self) {
        #[cfg(windows)]
        if let Some(ctx) = self.device.raw_dx12() {
            use windows::core::Interface;
            let _ = self.device.poll(gpu::PollType::wait_indefinitely());
            // SAFETY: the device is idle before NGX lets go of it.
            unsafe {
                ngx::NVSDK_NGX_D3D12_DestroyParameters(self.params);
                ngx::NVSDK_NGX_D3D12_Shutdown1(ctx.device.as_raw());
            }
            return;
        }
        // SAFETY: the device is idle before NGX lets go of it.
        unsafe {
            if let Some(ctx) = self.device.raw_vk() {
                let _ = ctx.wait_idle();
                ngx::NVSDK_NGX_VULKAN_DestroyParameters(self.params);
                ngx::NVSDK_NGX_VULKAN_Shutdown1(ctx.device.handle());
            }
        }
    }
}

/// The textures of one DLSS evaluation.
pub struct Inputs<'a> {
    pub color: &'a gpu::TextureView,
    /// Depth, larger = nearer (the GS convention): the feature is made
    /// with `DepthInverted`.
    pub depth: &'a gpu::TextureView,
    /// Last frame minus this one; `mv_scale` turns them into pixels.
    pub motion: &'a gpu::TextureView,
    /// Made with `STORAGE_BINDING`.
    pub output: &'a gpu::TextureView,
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

fn resource(view: &gpu::TextureView) -> Option<ngx::ResourceVk> {
    let tex = view.texture();
    let iv = view.raw_vk();
    let img = tex.raw_vk();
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
            format: tex.raw_vk_format(),
            width: tex.width(),
            height: tex.height(),
        },
        ty: ngx::RESOURCE_VK_TYPE_IMAGEVIEW,
        read_write: tex.usage().contains(gpu::TextureUsages::STORAGE_BINDING),
    })
}

/// `NVSDK_NGX_DLSS_Hint_Render_Preset` values (SDK 310.x).
const PRESET_K: u32 = 11;
const PRESET_L: u32 = 12;
const PRESET_M: u32 = 13;

/// A preset by letter (J-M) or number (`SOR_DLSS_PRESET`).
fn preset_value(v: &str) -> Option<u32> {
    let v = v.trim().to_ascii_uppercase();
    match v.as_str() {
        "J" => Some(10),
        "K" => Some(PRESET_K),
        "L" => Some(PRESET_L),
        "M" => Some(PRESET_M),
        "DEFAULT" => Some(0),
        n => n.parse().ok(),
    }
}

impl Dlss {
    /// Makes DLSS from `render` to `out` pixels at NGX quality `quality`
    /// (`PerfQualityValue`: 0 performance, 1 balanced, 2 quality, 3 ultra
    /// performance, 5 DLAA with render = out). `hdr`: the picture is linear
    /// light and may go above 1; otherwise display values, 0 to 1.
    pub fn new(sdk: &Arc<Mutex<Sdk>>, queue: &gpu::Queue, render: [u32; 2], out: [u32; 2], quality: i32, hdr: bool) -> Result<Self, String> {
        let s = sdk.lock().map_err(|_| "NGX lock")?;
        let p = s.params;
        set_ui(p, name::CREATION_NODE_MASK, 1);
        set_ui(p, name::VISIBILITY_NODE_MASK, 1);
        set_ui(p, name::WIDTH, render[0]);
        set_ui(p, name::HEIGHT, render[1]);
        set_ui(p, name::OUT_WIDTH, out[0]);
        set_ui(p, name::OUT_HEIGHT, out[1]);
        set_i(p, name::PERF_QUALITY_VALUE, quality);
        let hdr = if hdr { ngx::DLSS_FLAG_IS_HDR } else { 0 };
        set_i(p, name::DLSS_FEATURE_CREATE_FLAGS, ngx::DLSS_FLAG_DEPTH_INVERTED | ngx::DLSS_FLAG_AUTO_EXPOSURE | hdr);
        // The transformer model (preset K: least ghosting and smearing) for
        // DLAA and the quality modes, NVIDIA's own picks (M, L) for the
        // performance ones. SOR_DLSS_PRESET=J..M (or 0, the driver's
        // default) overrides all of them, for comparisons.
        let forced = std::env::var("SOR_DLSS_PRESET").ok().and_then(|v| preset_value(&v));
        for (n, v) in [
            (name::PRESET_DLAA, PRESET_K),
            (name::PRESET_QUALITY, PRESET_K),
            (name::PRESET_BALANCED, PRESET_K),
            (name::PRESET_ULTRA_QUALITY, PRESET_K),
            (name::PRESET_PERFORMANCE, PRESET_M),
            (name::PRESET_ULTRA_PERFORMANCE, PRESET_L),
        ] {
            set_ui(p, n, forced.unwrap_or(v));
        }
        set_i(p, name::DLSS_ENABLE_OUTPUT_SUBRECTS, 0);
        let mut enc = s.device.create_command_encoder(&gpu::CommandEncoderDescriptor { label: Some("dlss create") });
        let mut handle = std::ptr::null_mut();
        let mut r = ngx::FAIL | 2;
        #[cfg(windows)]
        if enc.backend() == gpu::Backend::Dx12 {
            enc.record_dx12(|ctx, cmd| {
                use windows::core::Interface;
                // SAFETY: NGX records its setup into our open list, which
                // is submitted right after.
                r = unsafe { ngx::NVSDK_NGX_D3D12_CreateFeature(cmd.list.as_raw(), ngx::FEATURE_SUPER_SAMPLING, p, &mut handle) };
                // NGX may set heaps of its own.
                rhi_dx12::gpu::Rec { ctx, list: &cmd.list }.heaps();
            });
            queue.submit([enc.finish()]);
            check(r, "DLSS create")?;
            drop(s);
            return Ok(Dlss { sdk: sdk.clone(), handle, size: (render, out, quality) });
        }
        enc.record_vk(|ctx, cb| {
            // SAFETY: NGX records its setup into our open command buffer,
            // which is submitted right after.
            r = unsafe { ngx::NVSDK_NGX_VULKAN_CreateFeature1(ctx.device.handle(), cb, ngx::FEATURE_SUPER_SAMPLING, p, &mut handle) };
        });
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
    pub fn evaluate(&mut self, enc: &mut gpu::CommandEncoder, i: &Inputs) -> Result<gpu::CommandBuffer, String> {
        #[cfg(windows)]
        if enc.backend() == gpu::Backend::Dx12 {
            return self.evaluate_dx12(i);
        }
        let s = self.sdk.lock().map_err(|_| "NGX lock")?;
        let (mut color, mut depth, mut motion, mut output) = match (resource(i.color), resource(i.depth), resource(i.motion), resource(i.output)) {
            (Some(a), Some(b), Some(c), Some(d)) => (a, b, c, d),
            _ => return Err("DLSS inputs are not Vulkan textures".into()),
        };
        let p = s.params;
        let ptr = |r: &mut ngx::ResourceVk| r as *mut ngx::ResourceVk as *mut c_void;
        set_ptr(p, name::COLOR, ptr(&mut color));
        set_ptr(p, name::OUTPUT, ptr(&mut output));
        set_ptr(p, name::DEPTH, ptr(&mut depth));
        set_ptr(p, name::MOTION_VECTORS, ptr(&mut motion));
        self.common_params(p, i);
        let mut denc = s.device.create_command_encoder(&gpu::CommandEncoderDescriptor { label: Some("dlss") });
        // The images stay alive until this command buffer has run.
        for v in [i.color, i.depth, i.motion, i.output] {
            denc.keep_alive(v.keep_alive());
        }
        let mut r = ngx::FAIL | 2;
        let handle = self.handle;
        denc.record_vk(|_, cb| {
            // SAFETY: the resources above live until the command buffer has
            // run (kept above); NGX copies the parameters while recording;
            // all images are in GENERAL layout (sor-gpu).
            r = unsafe { ngx::NVSDK_NGX_VULKAN_EvaluateFeature_C(cb, handle, p, std::ptr::null()) };
        });
        check(r, "DLSS evaluate")?;
        Ok(denc.finish())
    }
}

#[cfg(windows)]
impl Dlss {
    /// [`Dlss::evaluate`] on Direct3D 12: the textures rest in
    /// DIRECT_QUEUE_COMMON, which allows NGX's reads and its storage write;
    /// sor-gpu puts global barriers around the recording.
    fn evaluate_dx12(&mut self, i: &Inputs) -> Result<gpu::CommandBuffer, String> {
        use windows::core::Interface;
        let s = self.sdk.lock().map_err(|_| "NGX lock")?;
        let raw = |v: &gpu::TextureView| v.texture().raw_dx12();
        let (Some(color), Some(depth), Some(motion), Some(output)) = (raw(i.color), raw(i.depth), raw(i.motion), raw(i.output)) else {
            return Err("DLSS inputs are not Direct3D 12 textures".into());
        };
        let p = s.params;
        let set_res = |n: &[u8], r: &rhi_dx12::windows::Win32::Graphics::Direct3D12::ID3D12Resource| {
            // SAFETY: `n` is NUL-terminated; the resource lives until the
            // list has run (kept below).
            unsafe { ngx::NVSDK_NGX_Parameter_SetD3d12Resource(p, n.as_ptr() as *const c_char, r.as_raw()) }
        };
        set_res(name::COLOR, &color);
        set_res(name::OUTPUT, &output);
        set_res(name::DEPTH, &depth);
        set_res(name::MOTION_VECTORS, &motion);
        self.common_params(p, i);
        let mut denc = s.device.create_command_encoder(&gpu::CommandEncoderDescriptor { label: Some("dlss") });
        for v in [i.color, i.depth, i.motion, i.output] {
            denc.keep_alive(v.keep_alive());
        }
        let mut r = ngx::FAIL | 2;
        let handle = self.handle;
        denc.record_dx12(|ctx, cmd| {
            // SAFETY: the resources live until the list has run (kept
            // above); NGX copies the parameters while recording.
            r = unsafe { ngx::NVSDK_NGX_D3D12_EvaluateFeature_C(cmd.list.as_raw(), handle, p, std::ptr::null()) };
            // NGX sets heaps and root signatures of its own.
            rhi_dx12::gpu::Rec { ctx, list: &cmd.list }.heaps();
        });
        check(r, "DLSS evaluate")?;
        Ok(denc.finish())
    }
}

impl Dlss {
    /// The evaluation parameters both APIs share (all but the textures).
    fn common_params(&self, p: *mut ngx::Parameter, i: &Inputs) {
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
    }
}

impl Drop for Dlss {
    fn drop(&mut self) {
        if let Ok(s) = self.sdk.lock() {
            // SAFETY: the device is idle, so the feature is not in use.
            unsafe {
                if let Some(ctx) = s.device.raw_vk() {
                    let _ = ctx.wait_idle();
                    ngx::NVSDK_NGX_VULKAN_ReleaseFeature(self.handle);
                    return;
                }
                #[cfg(windows)]
                if s.device.raw_dx12().is_some() {
                    let _ = s.device.poll(gpu::PollType::wait_indefinitely());
                    ngx::NVSDK_NGX_D3D12_ReleaseFeature(self.handle);
                }
            }
        }
    }
}

/// Adds `more` to `out`, skipping names already there (the strings are
/// leaked: a handful, once per device creation).
fn merge(out: &mut Vec<&'static CStr>, more: Vec<std::ffi::CString>) {
    for e in more {
        if !out.iter().any(|o| *o == e.as_c_str()) {
            out.push(Box::leak(e.into_boxed_c_str()));
        }
    }
}

/// Instance extensions NGX needs: DLSS Super Resolution's and Ray
/// Reconstruction's together (RR errors are ignored: SR still works).
pub fn instance_extensions() -> Vec<&'static CStr> {
    let mut out = sr_instance_extensions();
    merge(&mut out, crate::rr::rr_instance_extensions().unwrap_or_default());
    out
}

/// Device extensions NGX needs on `pd`: Super Resolution's and Ray
/// Reconstruction's, deduplicated. RR's list is left out when the device
/// lacks any of it (RR then reports itself unavailable).
pub fn device_extensions(instance: &ash::Instance, pd: vk::PhysicalDevice) -> Vec<&'static CStr> {
    let mut out = sr_device_extensions(instance, pd);
    // SAFETY: `pd` is a physical device of `instance` (the caller's
    // contract, as for the SR query above).
    merge(&mut out, unsafe { crate::rr::rr_device_extensions(instance, pd) }.unwrap_or_default());
    out
}
