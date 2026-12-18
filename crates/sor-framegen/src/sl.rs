//! Streamline 2.14 C ABI, hand-written from the SDK headers (sl_struct.h,
//! sl_core_types.h, sl_consts.h, sl_dlss_g.h, sl_reflex.h, sl_pcl.h). Only
//! what frame generation uses. Every struct is `#[repr(C)]` with the header's
//! field order; layout tests at the bottom pin the sizes the x64 MSVC
//! compiler gives the C++ originals.

#![allow(dead_code)]

use std::ffi::c_void;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StructType {
    pub d1: u32,
    pub d2: u16,
    pub d3: u16,
    pub d4: [u8; 8],
}

const fn guid(d1: u32, d2: u16, d3: u16, d4: [u8; 8]) -> StructType {
    StructType { d1, d2, d3, d4 }
}

/// `sl::BaseStructure`: every versioned struct starts with it.
#[repr(C)]
pub struct Base {
    pub next: *mut Base,
    pub ty: StructType,
    pub version: usize,
}

impl Base {
    pub const fn new(ty: StructType, version: usize) -> Base {
        Base {
            next: std::ptr::null_mut(),
            ty,
            version,
        }
    }
}

pub type Result = i32;
pub const OK: Result = 0;

pub fn result_name(r: Result) -> &'static str {
    const NAMES: [&str; 40] = [
        "eOk",
        "eErrorIO",
        "eErrorDriverOutOfDate",
        "eErrorOSOutOfDate",
        "eErrorOSDisabledHWS",
        "eErrorDeviceNotCreated",
        "eErrorNoSupportedAdapterFound",
        "eErrorAdapterNotSupported",
        "eErrorNoPlugins",
        "eErrorVulkanAPI",
        "eErrorDXGIAPI",
        "eErrorD3DAPI",
        "eErrorNRDAPI",
        "eErrorNVAPI",
        "eErrorReflexAPI",
        "eErrorNGXFailed",
        "eErrorJSONParsing",
        "eErrorMissingProxy",
        "eErrorMissingResourceState",
        "eErrorInvalidIntegration",
        "eErrorMissingInputParameter",
        "eErrorNotInitialized",
        "eErrorComputeFailed",
        "eErrorInitNotCalled",
        "eErrorExceptionHandler",
        "eErrorInvalidParameter",
        "eErrorMissingConstants",
        "eErrorDuplicatedConstants",
        "eErrorMissingOrInvalidAPI",
        "eErrorCommonConstantsMissing",
        "eErrorUnsupportedInterface",
        "eErrorFeatureMissing",
        "eErrorFeatureNotSupported",
        "eErrorFeatureMissingHooks",
        "eErrorFeatureFailedToLoad",
        "eErrorFeatureWrongPriority",
        "eErrorFeatureMissingDependency",
        "eErrorFeatureManagerInvalidState",
        "eErrorInvalidState",
        "eWarnOutOfVRAM",
    ];
    NAMES.get(r as usize).copied().unwrap_or("unknown")
}

pub type Feature = u32;
pub const FEATURE_REFLEX: Feature = 3;
pub const FEATURE_PCL: Feature = 4;
pub const FEATURE_DLSS_G: Feature = 1000;

pub type BufferType = u32;
pub const BUF_DEPTH: BufferType = 0;
pub const BUF_MOTION_VECTORS: BufferType = 1;
pub const BUF_HUDLESS_COLOR: BufferType = 2;
pub const BUF_UI_COLOR_AND_ALPHA: BufferType = 23;
pub const BUF_BACKBUFFER: BufferType = 53;

/// `sl::Boolean` (a char enum).
pub const FALSE: u8 = 0;
pub const TRUE: u8 = 1;
pub const INVALID: u8 = 2;

pub const INVALID_FLOAT: f32 = f32::MAX;

// --- sl_core_types.h --------------------------------------------------------

pub const PREF_DISABLE_CL_STATE_TRACKING: u64 = 1 << 0;
pub const PREF_USE_MANUAL_HOOKING: u64 = 1 << 2;
pub const PREF_ALLOW_OTA: u64 = 1 << 3;
pub const PREF_LOAD_DOWNLOADED_PLUGINS: u64 = 1 << 6;
pub const PREF_FRAME_BASED_TAGGING: u64 = 1 << 7;

pub const RENDER_API_D3D12: u32 = 1;
pub const RENDER_API_VULKAN: u32 = 2;

pub type LogCallback = unsafe extern "C" fn(ty: u32, msg: *const std::ffi::c_char);

#[repr(C)]
pub struct Preferences {
    pub base: Base,
    pub show_console: bool,
    pub log_level: u32,
    pub paths_to_plugins: *const *const u16,
    pub num_paths_to_plugins: u32,
    pub path_to_logs_and_data: *const u16,
    pub allocate_callback: *const c_void,
    pub release_callback: *const c_void,
    pub log_message_callback: Option<LogCallback>,
    pub flags: u64,
    pub features_to_load: *const Feature,
    pub num_features_to_load: u32,
    pub application_id: u32,
    pub engine: u32,
    pub engine_version: *const std::ffi::c_char,
    pub project_id: *const std::ffi::c_char,
    pub render_api: u32,
}
pub const PREFERENCES: StructType = guid(
    0x1ca10965,
    0xbf8e,
    0x432b,
    [0x8d, 0xa1, 0x67, 0x16, 0xd8, 0x79, 0xfb, 0x14],
);

#[repr(C)]
pub struct ViewportHandle {
    pub base: Base,
    pub value: u32,
}
pub const VIEWPORT_HANDLE: StructType = guid(
    0x171b6435,
    0x9b3c,
    0x4fc8,
    [0x99, 0x94, 0xfb, 0xe5, 0x25, 0x69, 0xaa, 0xa4],
);

#[repr(C)]
pub struct AdapterInfo {
    pub base: Base,
    pub device_luid: *const u8,
    pub device_luid_size: u32,
    pub vk_physical_device: *mut c_void,
}
pub const ADAPTER_INFO: StructType = guid(
    0x0677315f,
    0xa746,
    0x4492,
    [0x9f, 0x42, 0xcb, 0x61, 0x42, 0xc9, 0xc3, 0xd4],
);

pub const RES_TEX2D: u8 = 0;

#[repr(C)]
pub struct Resource {
    pub base: Base,
    pub ty: u8,
    pub native: *mut c_void,
    pub memory: *mut c_void,
    pub view: *mut c_void,
    pub state: u32,
    pub width: u32,
    pub height: u32,
    pub native_format: u32,
    pub mip_levels: u32,
    pub array_layers: u32,
    pub gpu_virtual_address: u64,
    pub flags: u32,
    pub usage: u32,
    pub internal_flags: u16,
    pub reserved: u16,
}
pub const RESOURCE: StructType = guid(
    0x3a9d70cf,
    0x2418,
    0x4b72,
    [0x83, 0x91, 0x13, 0xf8, 0x72, 0x1c, 0x72, 0x61],
);

pub const LIFE_ONLY_VALID_NOW: u32 = 0;
pub const LIFE_VALID_UNTIL_PRESENT: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Extent {
    pub top: u32,
    pub left: u32,
    pub width: u32,
    pub height: u32,
}

#[repr(C)]
pub struct ResourceTag {
    pub base: Base,
    pub resource: *mut Resource,
    pub ty: BufferType,
    pub lifecycle: u32,
    pub extent: Extent,
}
pub const RESOURCE_TAG: StructType = guid(
    0x4c6a5aad,
    0xb445,
    0x496c,
    [0x87, 0xff, 0x1a, 0xf3, 0x84, 0x5b, 0xe6, 0x53],
);

/// `sl::FrameToken`: an opaque C++ object owned by Streamline.
pub type FrameToken = c_void;

// --- sl_consts.h ------------------------------------------------------------

pub type Float4x4 = [[f32; 4]; 4];

#[repr(C)]
pub struct Constants {
    pub base: Base,
    pub camera_view_to_clip: Float4x4,
    pub clip_to_camera_view: Float4x4,
    pub clip_to_lens_clip: Float4x4,
    pub clip_to_prev_clip: Float4x4,
    pub prev_clip_to_clip: Float4x4,
    pub jitter_offset: [f32; 2],
    pub mvec_scale: [f32; 2],
    pub camera_pinhole_offset: [f32; 2],
    pub camera_pos: [f32; 3],
    pub camera_up: [f32; 3],
    pub camera_right: [f32; 3],
    pub camera_fwd: [f32; 3],
    pub camera_near: f32,
    pub camera_far: f32,
    pub camera_fov: f32,
    pub camera_aspect_ratio: f32,
    pub motion_vectors_invalid_value: f32,
    pub depth_inverted: u8,
    pub camera_motion_included: u8,
    pub motion_vectors_3d: u8,
    pub reset: u8,
    pub orthographic_projection: u8,
    pub motion_vectors_dilated: u8,
    pub motion_vectors_jittered: u8,
    pub min_relative_linear_depth_object_separation: f32,
}
pub const CONSTANTS: StructType = guid(
    0xdcd35ad7,
    0x4e4a,
    0x4bad,
    [0xa9, 0x0c, 0xe0, 0xc4, 0x9e, 0xb2, 0x3a, 0xfe],
);

// --- sl_dlss_g.h ------------------------------------------------------------

pub const DLSSG_OFF: u32 = 0;
pub const DLSSG_ON: u32 = 1;
pub const DLSSG_DYNAMIC: u32 = 3;

pub const DLSSG_FLAG_RETAIN_RESOURCES_WHEN_OFF: u32 = 1 << 3;

#[repr(C)]
pub struct DlssgOptions {
    pub base: Base,
    pub mode: u32,
    pub num_frames_to_generate: u32,
    pub flags: u32,
    pub dynamic_res_width: u32,
    pub dynamic_res_height: u32,
    pub num_back_buffers: u32,
    pub mvec_depth_width: u32,
    pub mvec_depth_height: u32,
    pub color_width: u32,
    pub color_height: u32,
    pub color_buffer_format: u32,
    pub mvec_buffer_format: u32,
    pub depth_buffer_format: u32,
    pub hud_less_buffer_format: u32,
    pub ui_buffer_format: u32,
    pub on_error_callback: *const c_void,
    pub b_reserved15: u8,
    pub queue_parallelism_mode: u32,
    pub enable_user_interface_recomposition: u8,
    pub dynamic_target_frame_rate: f32,
}
pub const DLSSG_OPTIONS: StructType = guid(
    0xfac5f1cb,
    0x2dfd,
    0x4f36,
    [0xa1, 0xe6, 0x3a, 0x9e, 0x86, 0x52, 0x56, 0xc5],
);

#[repr(C)]
pub struct DlssgState {
    pub base: Base,
    pub estimated_vram_usage_in_bytes: u64,
    pub status: u32,
    pub min_width_or_height: u32,
    pub num_frames_actually_presented: u32,
    pub num_frames_to_generate_max: u32,
    pub b_reserved4: u8,
    pub b_is_vsync_support_available: u8,
    pub inputs_processing_completion_fence: *mut c_void,
    pub last_present_inputs_processing_completion_fence_value: u64,
    pub b_is_dynamic_mfg_supported: u8,
}
pub const DLSSG_STATE: StructType = guid(
    0xcc8ac8e1,
    0xa179,
    0x44f5,
    [0x97, 0xfa, 0xe7, 0x41, 0x12, 0xf9, 0xbc, 0x61],
);

// --- sl_reflex.h / sl_pcl.h -------------------------------------------------

pub const REFLEX_LOW_LATENCY: i32 = 1;

#[repr(C)]
pub struct ReflexOptions {
    pub base: Base,
    pub mode: i32,
    pub frame_limit_us: u32,
    pub use_markers_to_optimize: bool,
    pub virtual_key: u16,
    pub id_thread: u32,
}
pub const REFLEX_OPTIONS: StructType = guid(
    0xf03af81a,
    0x6d0b,
    0x4902,
    [0xa6, 0x51, 0xc4, 0x96, 0x5e, 0x21, 0x54, 0x34],
);

pub const PCL_SIMULATION_START: u32 = 0;
pub const PCL_SIMULATION_END: u32 = 1;
pub const PCL_RENDER_SUBMIT_START: u32 = 2;
pub const PCL_RENDER_SUBMIT_END: u32 = 3;
pub const PCL_PRESENT_START: u32 = 4;
pub const PCL_PRESENT_END: u32 = 5;

// --- functions (sl_core_api.h and the feature headers) -----------------------

pub type FnInit = unsafe extern "C" fn(pref: *const Preferences, sdk_version: u64) -> Result;
pub type FnShutdown = unsafe extern "C" fn() -> Result;
pub type FnIsFeatureSupported =
    unsafe extern "C" fn(f: Feature, info: *const AdapterInfo) -> Result;
pub type FnSetD3DDevice = unsafe extern "C" fn(device: *mut c_void) -> Result;
pub type FnUpgradeInterface = unsafe extern "C" fn(iface: *mut *mut c_void) -> Result;
pub type FnGetNativeInterface =
    unsafe extern "C" fn(proxy: *mut c_void, base: *mut *mut c_void) -> Result;
pub type FnGetFeatureFunction = unsafe extern "C" fn(
    f: Feature,
    name: *const std::ffi::c_char,
    out: *mut *mut c_void,
) -> Result;
pub type FnGetNewFrameToken =
    unsafe extern "C" fn(token: *mut *mut FrameToken, index: *const u32) -> Result;
pub type FnSetTagForFrame = unsafe extern "C" fn(
    frame: *const FrameToken,
    vp: *const ViewportHandle,
    tags: *const ResourceTag,
    n: u32,
    cmd: *mut c_void,
) -> Result;
pub type FnSetConstants = unsafe extern "C" fn(
    c: *const Constants,
    frame: *const FrameToken,
    vp: *const ViewportHandle,
) -> Result;
pub type FnDlssgSetOptions =
    unsafe extern "C" fn(vp: *const ViewportHandle, o: *const DlssgOptions) -> Result;
pub type FnDlssgGetState = unsafe extern "C" fn(
    vp: *const ViewportHandle,
    s: *mut DlssgState,
    o: *const DlssgOptions,
) -> Result;
pub type FnReflexSetOptions = unsafe extern "C" fn(o: *const ReflexOptions) -> Result;
pub type FnReflexSleep = unsafe extern "C" fn(frame: *const FrameToken) -> Result;
pub type FnPclSetMarker = unsafe extern "C" fn(marker: u32, frame: *const FrameToken) -> Result;

/// `sl::kSDKVersion` for 2.14.16 (the headers this file follows).
pub const SDK_VERSION: u64 = (2 << 48) | (14 << 32) | (16 << 16) | 0xfedc;

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    // Sizes/offsets as x64 MSVC lays out the C++ structs (by hand from the
    // headers; the base is 8 + 16 + 8 = 32 bytes).
    #[test]
    fn layouts() {
        assert_eq!(size_of::<Base>(), 32);
        assert_eq!(offset_of!(Preferences, flags), 88);
        assert_eq!(offset_of!(Preferences, render_api), 136);
        assert_eq!(offset_of!(Resource, native), 40);
        assert_eq!(offset_of!(Resource, gpu_virtual_address), 88);
        assert_eq!(size_of::<Resource>(), 112);
        assert_eq!(offset_of!(ResourceTag, extent), 48);
        assert_eq!(offset_of!(Constants, jitter_offset), 32 + 5 * 64);
        assert_eq!(
            offset_of!(Constants, depth_inverted),
            32 + 320 + 24 + 48 + 20
        );
        assert_eq!(offset_of!(DlssgOptions, on_error_callback), 32 + 15 * 4 + 4);
        assert_eq!(offset_of!(DlssgOptions, dynamic_target_frame_rate), 116);
        assert_eq!(offset_of!(DlssgState, b_is_dynamic_mfg_supported), 80);
    }
}
