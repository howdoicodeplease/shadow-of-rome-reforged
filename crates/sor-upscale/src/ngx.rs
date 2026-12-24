//! The parts of NVIDIA's NGX C API (DLSS SDK 310.9.1, `nvsdk_ngx_*.h`)
//! this crate uses, written out by hand so building needs no headers,
//! clang or Vulkan SDK. Layouts follow the headers on x86-64; the static
//! inline helpers of `nvsdk_ngx_helpers_vk.h` are ported in `dlss.rs`.

#![allow(non_snake_case, dead_code)]

use ash::vk;
use std::ffi::{c_char, c_void};

/// `wchar_t`: UTF-16 on Windows, UTF-32 elsewhere.
#[cfg(windows)]
pub type WChar = u16;
#[cfg(not(windows))]
pub type WChar = i32;

pub type NgxResult = u32;
pub const SUCCESS: NgxResult = 0x1;
pub const FAIL: NgxResult = 0xBAD0_0000;

/// `NVSDK_NGX_Version_API`.
pub const VERSION_API: i32 = 0x15;
pub const FEATURE_SUPER_SAMPLING: i32 = 1;
pub const ENGINE_TYPE_CUSTOM: i32 = 0;
pub const IDENTIFIER_PROJECT_ID: i32 = 1;
pub const PERF_QUALITY_DLAA: i32 = 5;
pub const RESOURCE_VK_TYPE_IMAGEVIEW: i32 = 0;

pub const DLSS_FLAG_IS_HDR: i32 = 1 << 0;
pub const DLSS_FLAG_MV_LOW_RES: i32 = 1 << 1;
pub const DLSS_FLAG_MV_JITTERED: i32 = 1 << 2;
pub const DLSS_FLAG_DEPTH_INVERTED: i32 = 1 << 3;
pub const DLSS_FLAG_AUTO_EXPOSURE: i32 = 1 << 6;

#[repr(C)]
pub struct Parameter {
    _opaque: [u8; 0],
}

#[repr(C)]
pub struct Handle {
    _opaque: [u8; 0],
}

/// `NVSDK_NGX_ImageViewInfo_VK` (the larger member of the resource union,
/// so `ResourceVk` has the union's size).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ImageViewInfoVk {
    pub image_view: vk::ImageView,
    pub image: vk::Image,
    pub subresource_range: vk::ImageSubresourceRange,
    pub format: vk::Format,
    pub width: u32,
    pub height: u32,
}

/// `NVSDK_NGX_Resource_VK`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ResourceVk {
    pub image_view_info: ImageViewInfoVk,
    pub ty: i32,
    pub read_write: bool,
}

#[repr(C)]
pub struct PathListInfo {
    pub path: *const *const WChar,
    pub length: u32,
}

#[repr(C)]
pub struct LoggingInfo {
    pub callback: Option<extern "C" fn(*const c_char, i32, i32)>,
    pub minimum_level: i32,
    pub disable_other_sinks: bool,
}

#[repr(C)]
pub struct FeatureCommonInfo {
    pub path_list: PathListInfo,
    pub internal: *mut c_void,
    pub logging: LoggingInfo,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ProjectIdDescription {
    pub project_id: *const c_char,
    pub engine_type: i32,
    pub engine_version: *const c_char,
}

#[repr(C)]
pub union IdentifierV {
    pub project: ProjectIdDescription,
    pub application_id: u64,
}

#[repr(C)]
pub struct ApplicationIdentifier {
    pub ty: i32,
    pub v: IdentifierV,
}

#[repr(C)]
pub struct FeatureDiscoveryInfo {
    pub sdk_version: i32,
    pub feature_id: i32,
    pub identifier: ApplicationIdentifier,
    pub application_data_path: *const WChar,
    pub feature_info: *const FeatureCommonInfo,
}

extern "C" {
    pub fn NVSDK_NGX_VULKAN_Init_with_ProjectID(
        project_id: *const c_char,
        engine_type: i32,
        engine_version: *const c_char,
        data_path: *const WChar,
        instance: vk::Instance,
        physical_device: vk::PhysicalDevice,
        device: vk::Device,
        gipa: vk::PFN_vkGetInstanceProcAddr,
        gdpa: vk::PFN_vkGetDeviceProcAddr,
        feature_info: *const FeatureCommonInfo,
        version: i32,
    ) -> NgxResult;
    pub fn NVSDK_NGX_VULKAN_Shutdown1(device: vk::Device) -> NgxResult;
    pub fn NVSDK_NGX_VULKAN_GetCapabilityParameters(out: *mut *mut Parameter) -> NgxResult;
    pub fn NVSDK_NGX_VULKAN_DestroyParameters(p: *mut Parameter) -> NgxResult;
    pub fn NVSDK_NGX_VULKAN_CreateFeature1(
        device: vk::Device,
        cmd: vk::CommandBuffer,
        feature: i32,
        params: *mut Parameter,
        out: *mut *mut Handle,
    ) -> NgxResult;
    pub fn NVSDK_NGX_VULKAN_EvaluateFeature_C(
        cmd: vk::CommandBuffer,
        handle: *const Handle,
        params: *const Parameter,
        callback: *const c_void,
    ) -> NgxResult;
    pub fn NVSDK_NGX_VULKAN_ReleaseFeature(handle: *mut Handle) -> NgxResult;
    pub fn NVSDK_NGX_VULKAN_GetFeatureInstanceExtensionRequirements(
        info: *const FeatureDiscoveryInfo,
        count: *mut u32,
        props: *mut *mut vk::ExtensionProperties,
    ) -> NgxResult;
    pub fn NVSDK_NGX_VULKAN_GetFeatureDeviceExtensionRequirements(
        instance: vk::Instance,
        physical_device: vk::PhysicalDevice,
        info: *const FeatureDiscoveryInfo,
        count: *mut u32,
        props: *mut *mut vk::ExtensionProperties,
    ) -> NgxResult;

    pub fn NVSDK_NGX_Parameter_SetUI(p: *mut Parameter, name: *const c_char, v: u32);
    pub fn NVSDK_NGX_Parameter_SetI(p: *mut Parameter, name: *const c_char, v: i32);
    pub fn NVSDK_NGX_Parameter_SetF(p: *mut Parameter, name: *const c_char, v: f32);
    pub fn NVSDK_NGX_Parameter_SetVoidPointer(p: *mut Parameter, name: *const c_char, v: *mut c_void);
    pub fn NVSDK_NGX_Parameter_GetI(p: *mut Parameter, name: *const c_char, out: *mut i32) -> NgxResult;
}

/// Parameter names (`NVSDK_NGX_Parameter_*`), NUL-terminated.
pub mod name {
    pub const SUPER_SAMPLING_AVAILABLE: &[u8] = b"SuperSampling.Available\0";
    /// 1: a released feature's video memory goes back at once.
    pub const FREE_MEM_ON_RELEASE: &[u8] = b"FreeMemOnReleaseFeature\0";
    pub const CREATION_NODE_MASK: &[u8] = b"CreationNodeMask\0";
    pub const VISIBILITY_NODE_MASK: &[u8] = b"VisibilityNodeMask\0";
    pub const WIDTH: &[u8] = b"Width\0";
    pub const HEIGHT: &[u8] = b"Height\0";
    pub const OUT_WIDTH: &[u8] = b"OutWidth\0";
    pub const OUT_HEIGHT: &[u8] = b"OutHeight\0";
    pub const PERF_QUALITY_VALUE: &[u8] = b"PerfQualityValue\0";
    pub const DLSS_FEATURE_CREATE_FLAGS: &[u8] = b"DLSS.Feature.Create.Flags\0";
    pub const DLSS_ENABLE_OUTPUT_SUBRECTS: &[u8] = b"DLSS.Enable.Output.Subrects\0";
    pub const COLOR: &[u8] = b"Color\0";
    pub const OUTPUT: &[u8] = b"Output\0";
    pub const DEPTH: &[u8] = b"Depth\0";
    pub const MOTION_VECTORS: &[u8] = b"MotionVectors\0";
    pub const JITTER_OFFSET_X: &[u8] = b"Jitter.Offset.X\0";
    pub const JITTER_OFFSET_Y: &[u8] = b"Jitter.Offset.Y\0";
    pub const SHARPNESS: &[u8] = b"Sharpness\0";
    pub const RESET: &[u8] = b"Reset\0";
    pub const MV_SCALE_X: &[u8] = b"MV.Scale.X\0";
    pub const MV_SCALE_Y: &[u8] = b"MV.Scale.Y\0";
    pub const TRANSPARENCY_MASK: &[u8] = b"TransparencyMask\0";
    pub const EXPOSURE_TEXTURE: &[u8] = b"ExposureTexture\0";
    pub const BIAS_CURRENT_COLOR_MASK: &[u8] = b"DLSS.Input.Bias.Current.Color.Mask\0";
    pub const TONEMAPPER_TYPE: &[u8] = b"TonemapperType\0";
    pub const COLOR_SUBRECT_BASE_X: &[u8] = b"DLSS.Input.Color.Subrect.Base.X\0";
    pub const COLOR_SUBRECT_BASE_Y: &[u8] = b"DLSS.Input.Color.Subrect.Base.Y\0";
    pub const DEPTH_SUBRECT_BASE_X: &[u8] = b"DLSS.Input.Depth.Subrect.Base.X\0";
    pub const DEPTH_SUBRECT_BASE_Y: &[u8] = b"DLSS.Input.Depth.Subrect.Base.Y\0";
    pub const MV_SUBRECT_BASE_X: &[u8] = b"DLSS.Input.MV.Subrect.Base.X\0";
    pub const MV_SUBRECT_BASE_Y: &[u8] = b"DLSS.Input.MV.Subrect.Base.Y\0";
    pub const OUTPUT_SUBRECT_BASE_X: &[u8] = b"DLSS.Output.Subrect.Base.X\0";
    pub const OUTPUT_SUBRECT_BASE_Y: &[u8] = b"DLSS.Output.Subrect.Base.Y\0";
    pub const RENDER_SUBRECT_WIDTH: &[u8] = b"DLSS.Render.Subrect.Dimensions.Width\0";
    pub const RENDER_SUBRECT_HEIGHT: &[u8] = b"DLSS.Render.Subrect.Dimensions.Height\0";
    pub const PRE_EXPOSURE: &[u8] = b"DLSS.Pre.Exposure\0";
    pub const EXPOSURE_SCALE: &[u8] = b"DLSS.Exposure.Scale\0";
    pub const FRAME_TIME_DELTA: &[u8] = b"FrameTimeDeltaInMsec\0";
    pub const PRESET_DLAA: &[u8] = b"DLSS.Hint.Render.Preset.DLAA\0";
    pub const PRESET_QUALITY: &[u8] = b"DLSS.Hint.Render.Preset.Quality\0";
    pub const PRESET_BALANCED: &[u8] = b"DLSS.Hint.Render.Preset.Balanced\0";
    pub const PRESET_PERFORMANCE: &[u8] = b"DLSS.Hint.Render.Preset.Performance\0";
    pub const PRESET_ULTRA_PERFORMANCE: &[u8] = b"DLSS.Hint.Render.Preset.UltraPerformance\0";
    pub const PRESET_ULTRA_QUALITY: &[u8] = b"DLSS.Hint.Render.Preset.UltraQuality\0";
}

// The Direct3D 12 entry points (same static library; COM pointers as raw).
#[cfg(windows)]
extern "C" {
    pub fn NVSDK_NGX_D3D12_Init_with_ProjectID(
        project_id: *const c_char,
        engine_type: i32,
        engine_version: *const c_char,
        data_path: *const WChar,
        device: *mut c_void,
        feature_info: *const FeatureCommonInfo,
        version: i32,
    ) -> NgxResult;
    pub fn NVSDK_NGX_D3D12_Shutdown1(device: *mut c_void) -> NgxResult;
    pub fn NVSDK_NGX_D3D12_GetCapabilityParameters(out: *mut *mut Parameter) -> NgxResult;
    pub fn NVSDK_NGX_D3D12_DestroyParameters(p: *mut Parameter) -> NgxResult;
    pub fn NVSDK_NGX_D3D12_CreateFeature(cmd: *mut c_void, feature: i32, params: *mut Parameter, out: *mut *mut Handle) -> NgxResult;
    pub fn NVSDK_NGX_D3D12_EvaluateFeature_C(cmd: *mut c_void, handle: *const Handle, params: *const Parameter, callback: *const c_void) -> NgxResult;
    pub fn NVSDK_NGX_D3D12_ReleaseFeature(handle: *mut Handle) -> NgxResult;
    pub fn NVSDK_NGX_Parameter_SetD3d12Resource(p: *mut Parameter, name: *const c_char, v: *mut c_void);
}

/// A result as text (the header's names).
pub fn describe(r: NgxResult) -> String {
    let what = match r {
        SUCCESS => "success",
        x if x == FAIL | 1 => "feature not supported (GPU, driver or API)",
        x if x == FAIL | 2 => "platform error",
        x if x == FAIL | 3 => "feature already exists",
        x if x == FAIL | 4 => "feature not found",
        x if x == FAIL | 5 => "invalid parameter",
        x if x == FAIL | 7 => "not initialised",
        x if x == FAIL | 8 => "unsupported input format",
        x if x == FAIL | 9 => "read/write flag missing on the output",
        x if x == FAIL | 10 => "missing input",
        x if x == FAIL | 11 => "unable to initialise the feature (is nvngx_dlss.dll next to the exe?)",
        x if x == FAIL | 12 => "out of date (update the NVIDIA driver)",
        x if x == FAIL | 13 => "out of GPU memory",
        x if x == FAIL | 14 => "unsupported format",
        x if x == FAIL | 15 => "cannot write to the app data folder",
        x if x == FAIL | 17 => "denied",
        _ => "error",
    };
    format!("{what} ({r:#x})")
}

pub fn check(r: NgxResult, what: &str) -> Result<(), String> {
    if r == SUCCESS {
        Ok(())
    } else {
        Err(format!("{what}: {}", describe(r)))
    }
}
