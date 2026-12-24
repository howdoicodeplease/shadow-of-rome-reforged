//! The parts of NVIDIA's NGX C API that DLSS Ray Reconstruction (NGX
//! feature `RayReconstruction`, the "DLSSD" headers) needs, written out by
//! hand from DLSS SDK 310.9.16 (`nvsdk_ngx.h`, `nvsdk_ngx_vk.h`,
//! `nvsdk_ngx_defs.h`, `nvsdk_ngx_defs_vk.h`, `nvsdk_ngx_params.h`,
//! `nvsdk_ngx_defs_dlssd.h`, `nvsdk_ngx_helpers_dlssd_vk.h`,
//! `nvsdk_ngx_helpers_dlssd_d3d.h`). No bindgen, no headers at build time.
//!
//! Self-contained on purpose: `ngx.rs` (DLSS Super Resolution) is being
//! reworked in parallel, so nothing here depends on its items. The two
//! modules declare some of the same C functions with the same signatures,
//! which Rust allows.
//!
//! Layouts follow the headers on x86-64 (Windows and Linux); the tests at
//! the bottom check sizes and offsets, and, when `DLSS_SDK` points at the
//! SDK, that every name and enum value here matches the headers.
//!
//! The static inline helpers of `nvsdk_ngx_helpers_dlssd_*.h` only set
//! parameters and call Create/Evaluate; they are ported in `rr.rs`.

#![allow(non_snake_case, dead_code)]

use ash::vk;
use std::ffi::{c_char, c_void, CStr};

/// `wchar_t`: UTF-16 on Windows, UTF-32 elsewhere.
#[cfg(windows)]
pub type WChar = u16;
#[cfg(not(windows))]
pub type WChar = i32;

/// `NVSDK_NGX_Result`.
pub type NgxResult = u32;
pub const SUCCESS: NgxResult = 0x1;
pub const FAIL: NgxResult = 0xBAD0_0000;

/// `NVSDK_NGX_Version_API` (`NVSDK_NGX_VERSION_API_MACRO`).
pub const VERSION_API: i32 = 0x15;

/// `NVSDK_NGX_Feature_RayReconstruction` (the old name in the guide is
/// `SuperSamplingDenoising`).
pub const FEATURE_RAY_RECONSTRUCTION: i32 = 13;
/// `NVSDK_NGX_ENGINE_TYPE_CUSTOM`.
pub const ENGINE_TYPE_CUSTOM: i32 = 0;
/// `NVSDK_NGX_Application_Identifier_Type_Project_Id`.
pub const IDENTIFIER_PROJECT_ID: i32 = 1;
/// `NVSDK_NGX_RESOURCE_VK_TYPE_VK_IMAGEVIEW`.
pub const RESOURCE_VK_TYPE_IMAGEVIEW: i32 = 0;

/// `NVSDK_NGX_PerfQuality_Value_*`.
pub const PERF_QUALITY_MAX_PERF: i32 = 0;
pub const PERF_QUALITY_BALANCED: i32 = 1;
pub const PERF_QUALITY_MAX_QUALITY: i32 = 2;
pub const PERF_QUALITY_ULTRA_PERFORMANCE: i32 = 3;
pub const PERF_QUALITY_ULTRA_QUALITY: i32 = 4;
pub const PERF_QUALITY_DLAA: i32 = 5;

/// `NVSDK_NGX_DLSS_Feature_Flags_*`.
pub const DLSS_FLAG_IS_HDR: i32 = 1 << 0;
pub const DLSS_FLAG_MV_LOW_RES: i32 = 1 << 1;
pub const DLSS_FLAG_MV_JITTERED: i32 = 1 << 2;
pub const DLSS_FLAG_DEPTH_INVERTED: i32 = 1 << 3;
pub const DLSS_FLAG_AUTO_EXPOSURE: i32 = 1 << 6;
pub const DLSS_FLAG_ALPHA_UPSCALING: i32 = 1 << 7;

/// `NVSDK_NGX_DLSS_Denoise_Mode_DLUnified` (the only supported mode).
pub const DENOISE_MODE_DL_UNIFIED: i32 = 1;
/// `NVSDK_NGX_DLSS_Roughness_Mode_Unpacked` / `_Packed` (normals.w).
pub const ROUGHNESS_MODE_UNPACKED: u32 = 0;
pub const ROUGHNESS_MODE_PACKED: u32 = 1;
/// `NVSDK_NGX_DLSS_Depth_Type_Linear` / `_HW`.
pub const DEPTH_TYPE_LINEAR: u32 = 0;
pub const DEPTH_TYPE_HW: u32 = 1;

/// `NVSDK_NGX_RayReconstruction_Hint_Render_Preset_*` (A-C were removed;
/// G-O "do not use").
pub const RR_PRESET_DEFAULT: u32 = 0;
pub const RR_PRESET_D: u32 = 4;
pub const RR_PRESET_E: u32 = 5;
pub const RR_PRESET_F: u32 = 6;

/// `NVSDK_NGX_Feature_Support_Result` bits (0 = supported).
pub const SUPPORT_CHECK_NOT_PRESENT: i32 = 1;
pub const SUPPORT_DRIVER_VERSION_UNSUPPORTED: i32 = 2;
pub const SUPPORT_ADAPTER_UNSUPPORTED: i32 = 4;
pub const SUPPORT_OS_VERSION_BELOW_MINIMUM: i32 = 8;
pub const SUPPORT_NOT_IMPLEMENTED: i32 = 16;

/// `NVSDK_NGX_Parameter` (opaque).
#[repr(C)]
pub struct Parameter {
    _opaque: [u8; 0],
}

/// `NVSDK_NGX_Handle` (opaque).
#[repr(C)]
pub struct Handle {
    _opaque: [u8; 0],
}

/// `NVSDK_NGX_ImageViewInfo_VK`.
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

/// `NVSDK_NGX_BufferInfo_VK`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BufferInfoVk {
    pub buffer: vk::Buffer,
    pub size_in_bytes: u32,
}

/// The anonymous union in `NVSDK_NGX_Resource_VK`.
#[repr(C)]
#[derive(Clone, Copy)]
pub union ResourceVkUnion {
    pub image_view_info: ImageViewInfoVk,
    pub buffer_info: BufferInfoVk,
}

/// `NVSDK_NGX_Resource_VK`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ResourceVk {
    pub resource: ResourceVkUnion,
    pub ty: i32,
    pub read_write: bool,
}

/// `NVSDK_NGX_PathListInfo`.
#[repr(C)]
pub struct PathListInfo {
    pub path: *const *const WChar,
    pub length: u32,
}

/// `NVSDK_NGX_AppLogCallback`: `(const char* message, level, feature)`.
pub type AppLogCallback = Option<extern "C" fn(*const c_char, i32, i32)>;

/// `NVSDK_NGX_LoggingInfo`.
#[repr(C)]
pub struct LoggingInfo {
    pub callback: AppLogCallback,
    pub minimum_level: i32,
    pub disable_other_sinks: bool,
}

/// `NVSDK_NGX_FeatureCommonInfo`.
#[repr(C)]
pub struct FeatureCommonInfo {
    pub path_list: PathListInfo,
    pub internal: *mut c_void,
    pub logging: LoggingInfo,
}

/// `NVSDK_NGX_ProjectIdDescription`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ProjectIdDescription {
    pub project_id: *const c_char,
    pub engine_type: i32,
    pub engine_version: *const c_char,
}

/// The union in `NVSDK_NGX_Application_Identifier`.
#[repr(C)]
pub union IdentifierV {
    pub project: ProjectIdDescription,
    pub application_id: u64,
}

/// `NVSDK_NGX_Application_Identifier`.
#[repr(C)]
pub struct ApplicationIdentifier {
    pub ty: i32,
    pub v: IdentifierV,
}

/// `NVSDK_NGX_FeatureDiscoveryInfo`.
#[repr(C)]
pub struct FeatureDiscoveryInfo {
    pub sdk_version: i32,
    pub feature_id: i32,
    pub identifier: ApplicationIdentifier,
    pub application_data_path: *const WChar,
    pub feature_info: *const FeatureCommonInfo,
}

/// `NVSDK_NGX_FeatureRequirement`.
#[repr(C)]
pub struct FeatureRequirement {
    /// `NVSDK_NGX_Feature_Support_Result` bits; 0 = supported.
    pub feature_supported: i32,
    /// `NV_GPU_ARCHITECTURE_ID` of the oldest GPU that can run it.
    pub min_hw_architecture: u32,
    /// Minimum OS version, NUL-terminated.
    pub min_os_version: [c_char; 255],
}

/// `PFN_NVSDK_NGX_DLSS_GetOptimalSettingsCallback` and
/// `PFN_NVSDK_NGX_DLSS_GetStatsCallback` (`NVSDK_CONV` is `__cdecl`, the
/// only C convention on x86-64).
pub type ParamCallback = unsafe extern "C" fn(*mut Parameter) -> NgxResult;

extern "C" {
    // nvsdk_ngx_vk.h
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
    pub fn NVSDK_NGX_VULKAN_GetFeatureRequirements(
        instance: vk::Instance,
        physical_device: vk::PhysicalDevice,
        info: *const FeatureDiscoveryInfo,
        out: *mut FeatureRequirement,
    ) -> NgxResult;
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

    // nvsdk_ngx_params.h
    pub fn NVSDK_NGX_Parameter_SetUI(p: *mut Parameter, name: *const c_char, v: u32);
    pub fn NVSDK_NGX_Parameter_SetI(p: *mut Parameter, name: *const c_char, v: i32);
    pub fn NVSDK_NGX_Parameter_SetF(p: *mut Parameter, name: *const c_char, v: f32);
    pub fn NVSDK_NGX_Parameter_SetVoidPointer(p: *mut Parameter, name: *const c_char, v: *mut c_void);
    pub fn NVSDK_NGX_Parameter_GetI(p: *mut Parameter, name: *const c_char, out: *mut i32) -> NgxResult;
    pub fn NVSDK_NGX_Parameter_GetUI(p: *mut Parameter, name: *const c_char, out: *mut u32) -> NgxResult;
    pub fn NVSDK_NGX_Parameter_GetF(p: *mut Parameter, name: *const c_char, out: *mut f32) -> NgxResult;
    pub fn NVSDK_NGX_Parameter_GetULL(p: *mut Parameter, name: *const c_char, out: *mut u64) -> NgxResult;
    pub fn NVSDK_NGX_Parameter_GetVoidPointer(p: *mut Parameter, name: *const c_char, out: *mut *mut c_void) -> NgxResult;
}

// The D3D12 entry points (`nvsdk_ngx.h`). COM interfaces go across as
// their raw pointers (`windows::core::Interface::as_raw`).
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
    pub fn NVSDK_NGX_D3D12_CreateFeature(
        cmd_list: *mut c_void,
        feature: i32,
        params: *mut Parameter,
        out: *mut *mut Handle,
    ) -> NgxResult;
    pub fn NVSDK_NGX_D3D12_EvaluateFeature_C(
        cmd_list: *mut c_void,
        handle: *const Handle,
        params: *const Parameter,
        callback: *const c_void,
    ) -> NgxResult;
    pub fn NVSDK_NGX_D3D12_ReleaseFeature(handle: *mut Handle) -> NgxResult;
    pub fn NVSDK_NGX_D3D12_GetFeatureRequirements(
        adapter: *mut c_void,
        info: *const FeatureDiscoveryInfo,
        out: *mut FeatureRequirement,
    ) -> NgxResult;
    pub fn NVSDK_NGX_Parameter_SetD3d12Resource(p: *mut Parameter, name: *const c_char, v: *mut c_void);
}

macro_rules! names {
    ($($id:ident = $macro:literal => $val:literal;)*) => {
        /// Parameter names (`NVSDK_NGX_Parameter_*`, `nvsdk_ngx_defs.h` and
        /// `nvsdk_ngx_defs_dlssd.h`).
        pub mod name {
            use std::ffi::CStr;
            $(
                #[doc = concat!("`", $macro, "`")]
                pub const $id: &CStr = $val;
            )*
            /// (header macro, value) of every name, for the header check.
            #[cfg(test)]
            pub const ALL: &[(&str, &CStr)] = &[$(($macro, $val)),*];
        }
    };
}

names! {
    // Capability parameters.
    RR_AVAILABLE = "NVSDK_NGX_Parameter_SuperSamplingDenoising_Available" => c"SuperSamplingDenoising.Available";
    RR_NEEDS_UPDATED_DRIVER = "NVSDK_NGX_Parameter_SuperSamplingDenoising_NeedsUpdatedDriver" => c"SuperSamplingDenoising.NeedsUpdatedDriver";
    RR_MIN_DRIVER_MAJOR = "NVSDK_NGX_Parameter_SuperSamplingDenoising_MinDriverVersionMajor" => c"SuperSamplingDenoising.MinDriverVersionMajor";
    RR_MIN_DRIVER_MINOR = "NVSDK_NGX_Parameter_SuperSamplingDenoising_MinDriverVersionMinor" => c"SuperSamplingDenoising.MinDriverVersionMinor";
    RR_FEATURE_INIT_RESULT = "NVSDK_NGX_Parameter_SuperSamplingDenoising_FeatureInitResult" => c"SuperSamplingDenoising.FeatureInitResult";
    RR_OPTIMAL_SETTINGS_CALLBACK = "NVSDK_NGX_Parameter_DLSSDOptimalSettingsCallback" => c"DLSSDOptimalSettingsCallback";
    RR_GET_STATS_CALLBACK = "NVSDK_NGX_Parameter_DLSSDGetStatsCallback" => c"DLSSDGetStatsCallback";
    SIZE_IN_BYTES = "NVSDK_NGX_Parameter_SizeInBytes" => c"SizeInBytes";
    RTX_VALUE = "NVSDK_NGX_Parameter_RTXValue" => c"RTXValue";
    SHARPNESS = "NVSDK_NGX_Parameter_Sharpness" => c"Sharpness";
    DYNAMIC_MAX_WIDTH = "NVSDK_NGX_Parameter_DLSS_Get_Dynamic_Max_Render_Width" => c"DLSS.Get.Dynamic.Max.Render.Width";
    DYNAMIC_MAX_HEIGHT = "NVSDK_NGX_Parameter_DLSS_Get_Dynamic_Max_Render_Height" => c"DLSS.Get.Dynamic.Max.Render.Height";
    DYNAMIC_MIN_WIDTH = "NVSDK_NGX_Parameter_DLSS_Get_Dynamic_Min_Render_Width" => c"DLSS.Get.Dynamic.Min.Render.Width";
    DYNAMIC_MIN_HEIGHT = "NVSDK_NGX_Parameter_DLSS_Get_Dynamic_Min_Render_Height" => c"DLSS.Get.Dynamic.Min.Render.Height";

    // Creation.
    FREE_MEM_ON_RELEASE = "NVSDK_NGX_Parameter_FreeMemOnReleaseFeature" => c"FreeMemOnReleaseFeature";
    CREATION_NODE_MASK = "NVSDK_NGX_Parameter_CreationNodeMask" => c"CreationNodeMask";
    VISIBILITY_NODE_MASK = "NVSDK_NGX_Parameter_VisibilityNodeMask" => c"VisibilityNodeMask";
    WIDTH = "NVSDK_NGX_Parameter_Width" => c"Width";
    HEIGHT = "NVSDK_NGX_Parameter_Height" => c"Height";
    OUT_WIDTH = "NVSDK_NGX_Parameter_OutWidth" => c"OutWidth";
    OUT_HEIGHT = "NVSDK_NGX_Parameter_OutHeight" => c"OutHeight";
    PERF_QUALITY_VALUE = "NVSDK_NGX_Parameter_PerfQualityValue" => c"PerfQualityValue";
    FEATURE_CREATE_FLAGS = "NVSDK_NGX_Parameter_DLSS_Feature_Create_Flags" => c"DLSS.Feature.Create.Flags";
    ENABLE_OUTPUT_SUBRECTS = "NVSDK_NGX_Parameter_DLSS_Enable_Output_Subrects" => c"DLSS.Enable.Output.Subrects";
    DENOISE_MODE = "NVSDK_NGX_Parameter_DLSS_Denoise_Mode" => c"DLSS.Denoise.Mode";
    ROUGHNESS_MODE = "NVSDK_NGX_Parameter_DLSS_Roughness_Mode" => c"DLSS.Roughness.Mode";
    USE_HW_DEPTH = "NVSDK_NGX_Parameter_Use_HW_Depth" => c"DLSS.Use.HW.Depth";
    PRESET_DLAA = "NVSDK_NGX_Parameter_RayReconstruction_Hint_Render_Preset_DLAA" => c"RayReconstruction.Hint.Render.Preset.DLAA";
    PRESET_QUALITY = "NVSDK_NGX_Parameter_RayReconstruction_Hint_Render_Preset_Quality" => c"RayReconstruction.Hint.Render.Preset.Quality";
    PRESET_BALANCED = "NVSDK_NGX_Parameter_RayReconstruction_Hint_Render_Preset_Balanced" => c"RayReconstruction.Hint.Render.Preset.Balanced";
    PRESET_PERFORMANCE = "NVSDK_NGX_Parameter_RayReconstruction_Hint_Render_Preset_Performance" => c"RayReconstruction.Hint.Render.Preset.Performance";
    PRESET_ULTRA_PERFORMANCE = "NVSDK_NGX_Parameter_RayReconstruction_Hint_Render_Preset_UltraPerformance" => c"RayReconstruction.Hint.Render.Preset.UltraPerformance";
    PRESET_ULTRA_QUALITY = "NVSDK_NGX_Parameter_RayReconstruction_Hint_Render_Preset_UltraQuality" => c"RayReconstruction.Hint.Render.Preset.UltraQuality";

    // Evaluation: the inputs.
    COLOR = "NVSDK_NGX_Parameter_Color" => c"Color";
    OUTPUT = "NVSDK_NGX_Parameter_Output" => c"Output";
    DEPTH = "NVSDK_NGX_Parameter_Depth" => c"Depth";
    MOTION_VECTORS = "NVSDK_NGX_Parameter_MotionVectors" => c"MotionVectors";
    DIFFUSE_ALBEDO = "NVSDK_NGX_Parameter_DiffuseAlbedo" => c"DLSS.Input.DiffuseAlbedo";
    SPECULAR_ALBEDO = "NVSDK_NGX_Parameter_SpecularAlbedo" => c"DLSS.Input.SpecularAlbedo";
    GBUFFER_NORMALS = "NVSDK_NGX_Parameter_GBuffer_Normals" => c"GBuffer.Normals";
    GBUFFER_ROUGHNESS = "NVSDK_NGX_Parameter_GBuffer_Roughness" => c"GBuffer.Roughness";
    GBUFFER_SPECULAR_MVEC = "NVSDK_NGX_Parameter_GBuffer_SpecularMvec" => c"GBuffer.SpecularMvec";
    SPECULAR_HIT_DISTANCE = "NVSDK_NGX_Parameter_DLSSD_SpecularHitDistance" => c"DLSSD.SpecularHitDistance";
    DIFFUSE_HIT_DISTANCE = "NVSDK_NGX_Parameter_DLSSD_DiffuseHitDistance" => c"DLSSD.DiffuseHitDistance";
    WORLD_TO_VIEW_MATRIX = "NVSDK_NGX_Parameter_DLSS_WORLD_TO_VIEW_MATRIX" => c"WorldToViewMatrix";
    VIEW_TO_CLIP_MATRIX = "NVSDK_NGX_Parameter_DLSS_VIEW_TO_CLIP_MATRIX" => c"ViewToClipMatrix";
    TRANSPARENCY_LAYER = "NVSDK_NGX_Parameter_DLSS_TransparencyLayer" => c"DLSS.TransparencyLayer";
    TRANSPARENCY_LAYER_OPACITY = "NVSDK_NGX_Parameter_DLSS_TransparencyLayerOpacity" => c"DLSS.TransparencyLayerOpacity";
    TRANSPARENCY_LAYER_MVECS = "NVSDK_NGX_Parameter_DLSS_TransparencyLayerMvecs" => c"DLSS.TransparencyLayerMvecs";
    DISOCCLUSION_MASK = "NVSDK_NGX_Parameter_DLSS_DisocclusionMask" => c"DLSS.DisocclusionMask";
    COLOR_BEFORE_TRANSPARENCY = "NVSDK_NGX_Parameter_DLSSD_ColorBeforeTransparency" => c"DLSSD.ColorBeforeTransparency";
    DEPTH_OF_FIELD_GUIDE = "NVSDK_NGX_Parameter_DLSSD_DepthOfFieldGuide" => c"DLSSD.DepthOfFieldGuide";
    SSS_GUIDE = "NVSDK_NGX_Parameter_DLSSD_ScreenSpaceSubsurfaceScatteringGuide" => c"DLSSD.ScreenSpaceSubsurfaceScatteringGuide";
    RESPONSIVITY_MASK = "NVSDK_NGX_Parameter_DLSSD_ResponsivityMask" => c"DLSSD.ResponsivityMask";
    ALPHA = "NVSDK_NGX_Parameter_DLSSD_Alpha" => c"DLSSD.Alpha";
    OUTPUT_ALPHA = "NVSDK_NGX_Parameter_DLSSD_OutputAlpha" => c"DLSSD.OutputAlpha";
    TRANSPARENCY_MASK = "NVSDK_NGX_Parameter_TransparencyMask" => c"TransparencyMask";
    EXPOSURE_TEXTURE = "NVSDK_NGX_Parameter_ExposureTexture" => c"ExposureTexture";
    BIAS_CURRENT_COLOR_MASK = "NVSDK_NGX_Parameter_DLSS_Input_Bias_Current_Color_Mask" => c"DLSS.Input.Bias.Current.Color.Mask";
    GBUFFER_EMISSIVE = "NVSDK_NGX_Parameter_GBuffer_Emissive" => c"GBuffer.Emissive";
    MOTION_VECTORS_3D = "NVSDK_NGX_Parameter_MotionVectors3D" => c"MotionVectors3D";
    IS_PARTICLE_MASK = "NVSDK_NGX_Parameter_IsParticleMask" => c"IsParticleMask";
    ANIMATED_TEXTURE_MASK = "NVSDK_NGX_Parameter_AnimatedTextureMask" => c"AnimatedTextureMask";
    DEPTH_HIGH_RES = "NVSDK_NGX_Parameter_DepthHighRes" => c"DepthHighRes";
    POSITION_VIEW_SPACE = "NVSDK_NGX_Parameter_Position_ViewSpace" => c"Position.ViewSpace";
    RAY_TRACING_HIT_DISTANCE = "NVSDK_NGX_Parameter_RayTracingHitDistance" => c"RayTracingHitDistance";

    // Evaluation: scalars.
    JITTER_OFFSET_X = "NVSDK_NGX_Parameter_Jitter_Offset_X" => c"Jitter.Offset.X";
    JITTER_OFFSET_Y = "NVSDK_NGX_Parameter_Jitter_Offset_Y" => c"Jitter.Offset.Y";
    RESET = "NVSDK_NGX_Parameter_Reset" => c"Reset";
    MV_SCALE_X = "NVSDK_NGX_Parameter_MV_Scale_X" => c"MV.Scale.X";
    MV_SCALE_Y = "NVSDK_NGX_Parameter_MV_Scale_Y" => c"MV.Scale.Y";
    TONEMAPPER_TYPE = "NVSDK_NGX_Parameter_TonemapperType" => c"TonemapperType";
    FRAME_TIME_DELTA = "NVSDK_NGX_Parameter_FrameTimeDeltaInMsec" => c"FrameTimeDeltaInMsec";
    PRE_EXPOSURE = "NVSDK_NGX_Parameter_DLSS_Pre_Exposure" => c"DLSS.Pre.Exposure";
    EXPOSURE_SCALE = "NVSDK_NGX_Parameter_DLSS_Exposure_Scale" => c"DLSS.Exposure.Scale";
    INDICATOR_INVERT_X = "NVSDK_NGX_Parameter_DLSS_Indicator_Invert_X_Axis" => c"DLSS.Indicator.Invert.X.Axis";
    INDICATOR_INVERT_Y = "NVSDK_NGX_Parameter_DLSS_Indicator_Invert_Y_Axis" => c"DLSS.Indicator.Invert.Y.Axis";
    RENDER_SUBRECT_WIDTH = "NVSDK_NGX_Parameter_DLSS_Render_Subrect_Dimensions_Width" => c"DLSS.Render.Subrect.Dimensions.Width";
    RENDER_SUBRECT_HEIGHT = "NVSDK_NGX_Parameter_DLSS_Render_Subrect_Dimensions_Height" => c"DLSS.Render.Subrect.Dimensions.Height";

    // Evaluation: sub-rectangle origins (the Vulkan helper sets these).
    COLOR_SUBRECT_X = "NVSDK_NGX_Parameter_DLSS_Input_Color_Subrect_Base_X" => c"DLSS.Input.Color.Subrect.Base.X";
    COLOR_SUBRECT_Y = "NVSDK_NGX_Parameter_DLSS_Input_Color_Subrect_Base_Y" => c"DLSS.Input.Color.Subrect.Base.Y";
    DEPTH_SUBRECT_X = "NVSDK_NGX_Parameter_DLSS_Input_Depth_Subrect_Base_X" => c"DLSS.Input.Depth.Subrect.Base.X";
    DEPTH_SUBRECT_Y = "NVSDK_NGX_Parameter_DLSS_Input_Depth_Subrect_Base_Y" => c"DLSS.Input.Depth.Subrect.Base.Y";
    MV_SUBRECT_X = "NVSDK_NGX_Parameter_DLSS_Input_MV_SubrectBase_X" => c"DLSS.Input.MV.Subrect.Base.X";
    MV_SUBRECT_Y = "NVSDK_NGX_Parameter_DLSS_Input_MV_SubrectBase_Y" => c"DLSS.Input.MV.Subrect.Base.Y";
    TRANSLUCENCY_SUBRECT_X = "NVSDK_NGX_Parameter_DLSS_Input_Translucency_SubrectBase_X" => c"DLSS.Input.Translucency.Subrect.Base.X";
    TRANSLUCENCY_SUBRECT_Y = "NVSDK_NGX_Parameter_DLSS_Input_Translucency_SubrectBase_Y" => c"DLSS.Input.Translucency.Subrect.Base.Y";
    BIAS_SUBRECT_X = "NVSDK_NGX_Parameter_DLSS_Input_Bias_Current_Color_SubrectBase_X" => c"DLSS.Input.Bias.Current.Color.Subrect.Base.X";
    BIAS_SUBRECT_Y = "NVSDK_NGX_Parameter_DLSS_Input_Bias_Current_Color_SubrectBase_Y" => c"DLSS.Input.Bias.Current.Color.Subrect.Base.Y";
    OUTPUT_SUBRECT_X = "NVSDK_NGX_Parameter_DLSS_Output_Subrect_Base_X" => c"DLSS.Output.Subrect.Base.X";
    OUTPUT_SUBRECT_Y = "NVSDK_NGX_Parameter_DLSS_Output_Subrect_Base_Y" => c"DLSS.Output.Subrect.Base.Y";
    DIFFUSE_ALBEDO_SUBRECT_X = "NVSDK_NGX_Parameter_DLSS_Input_DiffuseAlbedo_Subrect_Base_X" => c"DLSS.Input.DiffuseAlbedo.Subrect.Base.X";
    DIFFUSE_ALBEDO_SUBRECT_Y = "NVSDK_NGX_Parameter_DLSS_Input_DiffuseAlbedo_Subrect_Base_Y" => c"DLSS.Input.DiffuseAlbedo.Subrect.Base.Y";
    SPECULAR_ALBEDO_SUBRECT_X = "NVSDK_NGX_Parameter_DLSS_Input_SpecularAlbedo_Subrect_Base_X" => c"DLSS.Input.SpecularAlbedo.Subrect.Base.X";
    SPECULAR_ALBEDO_SUBRECT_Y = "NVSDK_NGX_Parameter_DLSS_Input_SpecularAlbedo_Subrect_Base_Y" => c"DLSS.Input.SpecularAlbedo.Subrect.Base.Y";
    NORMALS_SUBRECT_X = "NVSDK_NGX_Parameter_DLSS_Input_Normals_Subrect_Base_X" => c"DLSS.Input.Normals.Subrect.Base.X";
    NORMALS_SUBRECT_Y = "NVSDK_NGX_Parameter_DLSS_Input_Normals_Subrect_Base_Y" => c"DLSS.Input.Normals.Subrect.Base.Y";
    ROUGHNESS_SUBRECT_X = "NVSDK_NGX_Parameter_DLSS_Input_Roughness_Subrect_Base_X" => c"DLSS.Input.Roughness.Subrect.Base.X";
    ROUGHNESS_SUBRECT_Y = "NVSDK_NGX_Parameter_DLSS_Input_Roughness_Subrect_Base_Y" => c"DLSS.Input.Roughness.Subrect.Base.Y";
    SPECULAR_HIT_DISTANCE_SUBRECT_X = "NVSDK_NGX_Parameter_DLSSD_SpecularHitDistance_Subrect_Base_X" => c"DLSSD.SpecularHitDistance.Subrect.Base.X";
    SPECULAR_HIT_DISTANCE_SUBRECT_Y = "NVSDK_NGX_Parameter_DLSSD_SpecularHitDistance_Subrect_Base_Y" => c"DLSSD.SpecularHitDistance.Subrect.Base.Y";
}

/// Every resource parameter an RR evaluation may read (the matrices, plain
/// pointers, are set apart). All of them are written on each evaluation
/// (null when unused), so nothing from an earlier call, or from another
/// feature on the same parameter block, is left behind.
pub const RESOURCE_PARAMS: &[&CStr] = &[
    name::COLOR,
    name::OUTPUT,
    name::DEPTH,
    name::MOTION_VECTORS,
    name::DIFFUSE_ALBEDO,
    name::SPECULAR_ALBEDO,
    name::GBUFFER_NORMALS,
    name::GBUFFER_ROUGHNESS,
    name::GBUFFER_SPECULAR_MVEC,
    name::SPECULAR_HIT_DISTANCE,
    name::DIFFUSE_HIT_DISTANCE,
    name::TRANSPARENCY_LAYER,
    name::TRANSPARENCY_LAYER_OPACITY,
    name::TRANSPARENCY_LAYER_MVECS,
    name::DISOCCLUSION_MASK,
    name::COLOR_BEFORE_TRANSPARENCY,
    name::DEPTH_OF_FIELD_GUIDE,
    name::SSS_GUIDE,
    name::RESPONSIVITY_MASK,
    name::ALPHA,
    name::OUTPUT_ALPHA,
    name::TRANSPARENCY_MASK,
    name::EXPOSURE_TEXTURE,
    name::BIAS_CURRENT_COLOR_MASK,
    name::GBUFFER_EMISSIVE,
    name::MOTION_VECTORS_3D,
    name::IS_PARTICLE_MASK,
    name::ANIMATED_TEXTURE_MASK,
    name::DEPTH_HIGH_RES,
    name::POSITION_VIEW_SPACE,
    name::RAY_TRACING_HIT_DISTANCE,
];

/// Every sub-rectangle origin parameter (all set to 0: inputs start at the
/// texture's top-left corner).
pub const SUBRECT_PARAMS: &[&CStr] = &[
    name::COLOR_SUBRECT_X,
    name::COLOR_SUBRECT_Y,
    name::DEPTH_SUBRECT_X,
    name::DEPTH_SUBRECT_Y,
    name::MV_SUBRECT_X,
    name::MV_SUBRECT_Y,
    name::TRANSLUCENCY_SUBRECT_X,
    name::TRANSLUCENCY_SUBRECT_Y,
    name::BIAS_SUBRECT_X,
    name::BIAS_SUBRECT_Y,
    name::OUTPUT_SUBRECT_X,
    name::OUTPUT_SUBRECT_Y,
    name::DIFFUSE_ALBEDO_SUBRECT_X,
    name::DIFFUSE_ALBEDO_SUBRECT_Y,
    name::SPECULAR_ALBEDO_SUBRECT_X,
    name::SPECULAR_ALBEDO_SUBRECT_Y,
    name::NORMALS_SUBRECT_X,
    name::NORMALS_SUBRECT_Y,
    name::ROUGHNESS_SUBRECT_X,
    name::ROUGHNESS_SUBRECT_Y,
    name::SPECULAR_HIT_DISTANCE_SUBRECT_X,
    name::SPECULAR_HIT_DISTANCE_SUBRECT_Y,
];

/// A result as text (the header's names).
pub fn describe(r: NgxResult) -> String {
    let what = match r {
        SUCCESS => "success",
        x if x == FAIL | 1 => "feature not supported (GPU, driver or API)",
        x if x == FAIL | 2 => "platform error",
        x if x == FAIL | 3 => "feature already exists",
        x if x == FAIL | 4 => "feature not found",
        x if x == FAIL | 5 => "invalid parameter",
        x if x == FAIL | 6 => "scratch buffer too small",
        x if x == FAIL | 7 => "not initialised",
        x if x == FAIL | 8 => "unsupported input format",
        x if x == FAIL | 9 => "read/write flag missing on the output",
        x if x == FAIL | 10 => "missing input",
        x if x == FAIL | 11 => "unable to initialise the feature (is nvngx_dlssd.dll next to the exe?)",
        x if x == FAIL | 12 => "out of date (update the NVIDIA driver)",
        x if x == FAIL | 13 => "out of GPU memory",
        x if x == FAIL | 14 => "unsupported format",
        x if x == FAIL | 15 => "cannot write to the app data folder",
        x if x == FAIL | 16 => "unsupported parameter",
        x if x == FAIL | 17 => "denied",
        x if x == FAIL | 18 => "not implemented",
        _ => "error",
    };
    format!("{what} ({r:#x})")
}

/// `NVSDK_NGX_FAILED`: any value with the fail bits.
pub fn failed(r: NgxResult) -> bool {
    r & 0xFFF0_0000 == FAIL
}

pub fn check(r: NgxResult, what: &str) -> Result<(), String> {
    if r == SUCCESS {
        Ok(())
    } else {
        Err(format!("{what}: {}", describe(r)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    /// Sizes and offsets from the headers (x86-64, all pointers 8 bytes;
    /// `VkImageSubresourceRange` is five `uint32_t`).
    #[test]
    fn layouts_match_headers() {
        assert_eq!(size_of::<vk::ImageSubresourceRange>(), 20);
        assert_eq!(offset_of!(ImageViewInfoVk, image), 8);
        assert_eq!(offset_of!(ImageViewInfoVk, subresource_range), 16);
        assert_eq!(offset_of!(ImageViewInfoVk, format), 36);
        assert_eq!(offset_of!(ImageViewInfoVk, width), 40);
        assert_eq!(offset_of!(ImageViewInfoVk, height), 44);
        assert_eq!(size_of::<ImageViewInfoVk>(), 48);
        assert_eq!(size_of::<BufferInfoVk>(), 16);
        assert_eq!(size_of::<ResourceVkUnion>(), 48);
        assert_eq!(offset_of!(ResourceVk, ty), 48);
        assert_eq!(offset_of!(ResourceVk, read_write), 52);
        assert_eq!(size_of::<ResourceVk>(), 56);

        assert_eq!(size_of::<PathListInfo>(), 16);
        assert_eq!(size_of::<LoggingInfo>(), 16);
        assert_eq!(offset_of!(LoggingInfo, minimum_level), 8);
        assert_eq!(offset_of!(LoggingInfo, disable_other_sinks), 12);
        assert_eq!(offset_of!(FeatureCommonInfo, internal), 16);
        assert_eq!(offset_of!(FeatureCommonInfo, logging), 24);
        assert_eq!(size_of::<FeatureCommonInfo>(), 40);

        assert_eq!(size_of::<ProjectIdDescription>(), 24);
        assert_eq!(offset_of!(ApplicationIdentifier, v), 8);
        assert_eq!(size_of::<ApplicationIdentifier>(), 32);
        assert_eq!(offset_of!(FeatureDiscoveryInfo, identifier), 8);
        assert_eq!(offset_of!(FeatureDiscoveryInfo, application_data_path), 40);
        assert_eq!(offset_of!(FeatureDiscoveryInfo, feature_info), 48);
        assert_eq!(size_of::<FeatureDiscoveryInfo>(), 56);

        assert_eq!(offset_of!(FeatureRequirement, min_hw_architecture), 4);
        assert_eq!(offset_of!(FeatureRequirement, min_os_version), 8);
        assert_eq!(size_of::<FeatureRequirement>(), 264);

        // `wchar_t`.
        assert_eq!(size_of::<WChar>(), if cfg!(windows) { 2 } else { 4 });
        // Function pointers are nullable through `Option` at no cost.
        assert_eq!(size_of::<AppLogCallback>(), 8);
        assert_eq!(size_of::<Option<vk::PFN_vkGetInstanceProcAddr>>(), 8);
    }

    #[test]
    fn names_are_unique_and_nul_free() {
        let mut seen = std::collections::HashSet::new();
        for (m, v) in name::ALL {
            assert!(seen.insert(*m), "{m} twice");
            assert!(!v.to_bytes().is_empty());
        }
        for n in RESOURCE_PARAMS.iter().chain(SUBRECT_PARAMS) {
            assert!(name::ALL.iter().any(|(_, v)| v == n));
        }
    }

    /// The SDK's headers, when `DLSS_SDK` names its folder (otherwise the
    /// header checks are skipped).
    fn headers() -> Option<String> {
        let sdk = std::env::var_os("DLSS_SDK")?;
        let dir = std::path::Path::new(&sdk).join("include");
        let mut all = String::new();
        for e in std::fs::read_dir(dir).ok()? {
            let p = e.ok()?.path();
            if p.extension().is_some_and(|x| x == "h") {
                all.push_str(&std::fs::read_to_string(p).ok()?);
                all.push('\n');
            }
        }
        Some(all)
    }

    #[test]
    fn names_match_headers() {
        let Some(h) = headers() else {
            eprintln!("DLSS_SDK not set: header check skipped");
            return;
        };
        for (m, v) in name::ALL {
            let want = format!("\"{}\"", v.to_str().unwrap());
            let found = h.lines().any(|l| {
                let mut w = l.split_whitespace();
                w.next() == Some("#define") && w.next() == Some(m) && w.next() == Some(want.as_str())
            });
            assert!(found, "#define {m} {want} not in the headers");
        }
    }

    /// `IDENT = value` in an enum of the headers.
    fn enum_value(h: &str, ident: &str) -> Option<i64> {
        for l in h.lines() {
            let l = l.trim();
            let Some(rest) = l.strip_prefix(ident) else { continue };
            let rest = rest.trim_start();
            let Some(rest) = rest.strip_prefix('=') else { continue };
            let v = rest.trim().trim_end_matches(|c: char| c == ',' || c.is_whitespace());
            let v = v.split("//").next()?.trim().trim_end_matches(',').trim();
            return if let Some(sh) = v.strip_prefix("1 <<") {
                Some(1 << sh.trim().parse::<i64>().ok()?)
            } else if let Some(hex) = v.strip_prefix("0x") {
                i64::from_str_radix(hex, 16).ok()
            } else {
                v.parse().ok()
            };
        }
        None
    }

    #[test]
    fn enums_match_headers() {
        let Some(h) = headers() else {
            eprintln!("DLSS_SDK not set: header check skipped");
            return;
        };
        let checks: &[(&str, i64)] = &[
            ("NVSDK_NGX_Feature_RayReconstruction", FEATURE_RAY_RECONSTRUCTION as i64),
            ("NVSDK_NGX_DLSS_Denoise_Mode_DLUnified", DENOISE_MODE_DL_UNIFIED as i64),
            ("NVSDK_NGX_DLSS_Roughness_Mode_Unpacked", ROUGHNESS_MODE_UNPACKED as i64),
            ("NVSDK_NGX_DLSS_Roughness_Mode_Packed", ROUGHNESS_MODE_PACKED as i64),
            ("NVSDK_NGX_DLSS_Depth_Type_Linear", DEPTH_TYPE_LINEAR as i64),
            ("NVSDK_NGX_DLSS_Depth_Type_HW", DEPTH_TYPE_HW as i64),
            ("NVSDK_NGX_RayReconstruction_Hint_Render_Preset_Default", RR_PRESET_DEFAULT as i64),
            ("NVSDK_NGX_RayReconstruction_Hint_Render_Preset_D", RR_PRESET_D as i64),
            ("NVSDK_NGX_RayReconstruction_Hint_Render_Preset_E", RR_PRESET_E as i64),
            ("NVSDK_NGX_RayReconstruction_Hint_Render_Preset_F", RR_PRESET_F as i64),
            ("NVSDK_NGX_DLSS_Feature_Flags_IsHDR", DLSS_FLAG_IS_HDR as i64),
            ("NVSDK_NGX_DLSS_Feature_Flags_MVLowRes", DLSS_FLAG_MV_LOW_RES as i64),
            ("NVSDK_NGX_DLSS_Feature_Flags_MVJittered", DLSS_FLAG_MV_JITTERED as i64),
            ("NVSDK_NGX_DLSS_Feature_Flags_DepthInverted", DLSS_FLAG_DEPTH_INVERTED as i64),
            ("NVSDK_NGX_DLSS_Feature_Flags_AutoExposure", DLSS_FLAG_AUTO_EXPOSURE as i64),
            ("NVSDK_NGX_DLSS_Feature_Flags_AlphaUpscaling", DLSS_FLAG_ALPHA_UPSCALING as i64),
            ("NVSDK_NGX_FeatureSupportResult_CheckNotPresent", SUPPORT_CHECK_NOT_PRESENT as i64),
            ("NVSDK_NGX_FeatureSupportResult_DriverVersionUnsupported", SUPPORT_DRIVER_VERSION_UNSUPPORTED as i64),
            ("NVSDK_NGX_FeatureSupportResult_AdapterUnsupported", SUPPORT_ADAPTER_UNSUPPORTED as i64),
            ("NVSDK_NGX_FeatureSupportResult_OSVersionBelowMinimumSupported", SUPPORT_OS_VERSION_BELOW_MINIMUM as i64),
            ("NVSDK_NGX_FeatureSupportResult_NotImplemented", SUPPORT_NOT_IMPLEMENTED as i64),
            ("NVSDK_NGX_Application_Identifier_Type_Project_Id", IDENTIFIER_PROJECT_ID as i64),
            ("NVSDK_NGX_ENGINE_TYPE_CUSTOM", ENGINE_TYPE_CUSTOM as i64),
            ("NVSDK_NGX_Result_Success", SUCCESS as i64),
        ];
        for (ident, want) in checks {
            assert_eq!(enum_value(&h, ident), Some(*want), "{ident}");
        }
        // Enums without explicit values: check the order instead.
        let order = |idents: &[&str]| {
            let pos: Vec<usize> = idents.iter().map(|i| h.find(&format!("{i},")).unwrap_or_else(|| panic!("{i}"))).collect();
            assert!(pos.windows(2).all(|w| w[0] < w[1]), "{idents:?} out of order");
        };
        order(&[
            "NVSDK_NGX_PerfQuality_Value_MaxPerf",
            "NVSDK_NGX_PerfQuality_Value_Balanced",
            "NVSDK_NGX_PerfQuality_Value_MaxQuality",
            "NVSDK_NGX_PerfQuality_Value_UltraPerformance",
            "NVSDK_NGX_PerfQuality_Value_UltraQuality",
            "NVSDK_NGX_PerfQuality_Value_DLAA",
        ]);
        assert!(h.contains("#define NVSDK_NGX_VERSION_API_MACRO 0x0000015"));
        assert!(h.contains("NVSDK_NGX_RESOURCE_VK_TYPE_VK_IMAGEVIEW,\n"));
    }
}
