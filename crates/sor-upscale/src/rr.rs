//! NVIDIA DLSS Ray Reconstruction (DLSS-RR; NGX feature
//! `RayReconstruction`, the SDK's "DLSSD" helpers) on raw Vulkan (ash) and
//! raw Direct3D 12 (windows crate) handles. No wgpu.
//!
//! DLSS-RR is one network that denoises *and* upscales (or, at 1:1, anti-
//! aliases) a noisy ray-traced frame. For RT frames it replaces both our
//! temporal + a-trous denoiser and TAA / DLSS Super Resolution: the noisy
//! path-traced colour goes in, the final HDR image at output resolution
//! comes out, before tone mapping. See `docs/native/RAY_RECONSTRUCTION.md`.
//!
//! # Runtime needs
//!
//! - An NVIDIA RTX GPU and a driver of version 580.00 or newer (the SDK
//!   guide's minimum for the current DLSS-RR, "DLSS 4.5+"). Older drivers
//!   fail [`RrSdkVk::new`] / [`RrSdkDx12::new`] with the minimum version in
//!   the message.
//! - `nvngx_dlssd.dll` (Windows) / `libnvidia-ngx-dlssd.so.310.9.16`
//!   (Linux) next to the exe. NGX also searches the SDK's `lib/*/rel`
//!   folder this crate was built against, so it works from `cargo run`
//!   on the build machine. Ship the **rel** library only; the **dev** one
//!   draws a watermark and has the debug overlay (Ctrl+Alt+F12 cycles the
//!   inputs it sees, Ctrl+Alt+F11 makes it full screen), which is what to
//!   use while checking the inputs.
//! - A writable folder for NGX's logs (the `app_data` argument).
//! - Vulkan: the instance and device must be created with the extensions
//!   from [`rr_instance_extensions`] / [`rr_device_extensions`], and NGX is
//!   initialised on the finished device ([`RrSdkVk::new`]). So the order is:
//!   instance extensions -> create instance -> pick physical device ->
//!   [`rr_requirements_vk`] (optional) -> device extensions -> create
//!   device -> `RrSdkVk::new` -> `RayReconstructionVk::new` per output size.
//! - D3D12: no extensions; `RrSdkDx12::new` on the created device.
//!
//! # Inputs (DLSS-RR Integration Guide, SDK 310.9.16, sections 3.4-3.8)
//!
//! All inputs are at render resolution, all outputs at output resolution.
//! Inputs must be readable as sampled images (Vulkan `SAMPLED` usage, in
//! `SHADER_READ_ONLY_OPTIMAL` or `GENERAL`; D3D12
//! `NON_PIXEL_SHADER_RESOURCE`), the output writable as a storage image /
//! UAV (Vulkan `STORAGE` usage in `GENERAL`; D3D12 `UNORDERED_ACCESS`).
//! NGX leaves them in those states. sRGB formats are not supported.
//!
//! - **Colour**: the *noisy* ray-traced lighting, linear HDR, any 3-channel
//!   (or 4-channel) float format. Do not pre-denoise it, and do not divide
//!   out the albedo: RR wants final radiance.
//! - **Guide buffers must be noise-free.** "Noise in the guide buffers
//!   confuses RR and results in grainy or ghosting output." Write them from
//!   the primary hit only (no stochastic choices), the same every frame for
//!   the same surface.
//! - **Diffuse albedo**: the diffuse reflectance of the material (base
//!   colour x (1 - metallic) for a metal/rough model). Sky pixels: a good
//!   default is (0.5, 0.5, 0.5); the guide calls un-cleared sky "a common
//!   integration error".
//! - **Specular albedo**: the *average specular reflectivity for this view
//!   direction*, i.e. the pre-integrated environment BRDF, not F0. The
//!   guide's appendix gives `EnvBRDFApprox2(F0, roughness^2, NdotV)`
//!   (Ray Tracing Gems ch. 32); port it into the path tracer's G-buffer
//!   pass. Sky: (0, 0, 0).
//! - **Normals**: normalised shading normals. World space when RR has to
//!   work out specular motion itself (we give no specular motion vectors at
//!   first, so: world space). RGB16F is the recommended format. Sky:
//!   (0, 0, 0).
//! - **Roughness**: linear (perceptual) roughness, a separate one-channel
//!   texture (R) or packed into the normals' alpha
//!   ([`RrFlags::roughness_in_normals_alpha`]). Sky: 0.
//! - **Depth**: the same depth the motion vectors were made from: hardware
//!   depth (0 near, 1 far, or inverted with [`RrFlags::depth_inverted`];
//!   [`RrFlags::hw_depth`]) or linear view-space depth (`hw_depth: false`).
//!   Any one-channel format, D32 included.
//! - **Motion vectors**: RG16F/RG32F, in render-resolution *pixels*,
//!   pointing from the current pixel to where it was last frame
//!   (previous minus current); [`RrFrame::mv_scale`] converts other units
//!   (for UV-space vectors pass the render size; for current-minus-previous
//!   pass negative scales). Without [`RrFlags::mv_jittered`] they must not
//!   contain the jitter.
//! - **Jitter**: this frame's sub-pixel offset applied to the projection,
//!   in render pixels, in [-0.5, 0.5], same axes as the motion vectors.
//!   Use a long Halton(2,3) sequence: RR wants "at least 32" phases (the
//!   DLSS guide's minimum is 8 x (output/render)^2).
//! - **Specular hit distance** (optional, improves reflections in motion):
//!   world-space distance from the primary surface to the specular ray's
//!   hit, one channel FP16/FP32; sky 65504. Needs the two matrices.
//! - **Matrices**: world-to-view and view-to-clip. The guide: "All matrices
//!   are Row Major Order and use left multiplication" (row vectors,
//!   `v * M`). A column-vector matrix stored column-major (glam's
//!   `Mat4::to_cols_array()`) is exactly that memory layout.
//! - **Exposure, auto-exposure and sharpening are not supported** by RR;
//!   `pre_exposure` is passed through like the SDK helper does (1.0 = off).
//! - **Sampling**: RR assumes independent samples; use good hashes / white
//!   noise, no checkerboarding, no screen-space dithering shared across
//!   pixels; randomise ReSTIR reuse.
//! - **Reset** on camera cuts and scene loads.
//! - Dynamic resolution is not supported: make a new feature when the
//!   render or output size changes.

use std::path::Path;

use ash::vk;

#[cfg(windows)]
use windows::Win32::Graphics::{
    Direct3D12::{ID3D12Device, ID3D12GraphicsCommandList, ID3D12Resource},
    Dxgi::IDXGIAdapter,
};

/// Whether this build has DLSS Ray Reconstruction (the `dlss` feature).
pub const RR_BUILT: bool = cfg!(feature = "dlss");

/// The NGX `PerfQualityValue`s DLSS-RR supports, with their scale per axis
/// (render size = output x scale, rounded by NGX; ask
/// [`RrSdkVk::optimal_render_size`] for the exact size).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RrQuality {
    /// 0.50 x.
    Performance,
    /// 0.58 x.
    Balanced,
    /// 0.66 x.
    #[default]
    Quality,
    /// 0.33 x.
    UltraPerformance,
    /// 1.0 x: no upscaling, denoise + anti-alias only.
    Dlaa,
}

impl RrQuality {
    /// `NVSDK_NGX_PerfQuality_Value`.
    pub fn ngx_value(self) -> i32 {
        match self {
            RrQuality::Performance => 0,
            RrQuality::Balanced => 1,
            RrQuality::Quality => 2,
            RrQuality::UltraPerformance => 3,
            RrQuality::Dlaa => 5,
        }
    }

    /// The nominal per-axis render scale.
    pub fn scale(self) -> f32 {
        match self {
            RrQuality::Performance => 0.5,
            RrQuality::Balanced => 0.58,
            RrQuality::Quality => 0.66,
            RrQuality::UltraPerformance => 0.33,
            RrQuality::Dlaa => 1.0,
        }
    }
}

/// `NVSDK_NGX_RayReconstruction_Hint_Render_Preset`. NVIDIA recommends
/// `Default`; D and E are the transformer models, F the newest default
/// ("RR2") model. Only the dev library lets you flip presets at run time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RrPreset {
    #[default]
    Default,
    D,
    E,
    F,
}

impl RrPreset {
    pub fn ngx_value(self) -> u32 {
        match self {
            RrPreset::Default => 0,
            RrPreset::D => 4,
            RrPreset::E => 5,
            RrPreset::F => 6,
        }
    }
}

/// How the inputs are encoded (fixed when the feature is made).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RrFlags {
    /// Colour is linear HDR (not tone-mapped). Should be true for us.
    pub hdr: bool,
    /// Motion vectors are at render resolution (true), not output.
    pub mv_low_res: bool,
    /// Motion vectors include this frame's jitter (RR subtracts it).
    pub mv_jittered: bool,
    /// Hardware depth is 1 near, 0 far (reversed Z).
    pub depth_inverted: bool,
    /// Roughness is in the normals' alpha; `roughness` input unused.
    pub roughness_in_normals_alpha: bool,
    /// Depth is hardware (post-projection) depth; false: linear view depth.
    pub hw_depth: bool,
}

impl Default for RrFlags {
    fn default() -> Self {
        RrFlags {
            hdr: true,
            mv_low_res: true,
            mv_jittered: false,
            depth_inverted: false,
            roughness_in_normals_alpha: true,
            hw_depth: false,
        }
    }
}

impl RrFlags {
    /// `NVSDK_NGX_DLSS_Feature_Flags` bits.
    pub fn create_flags(&self) -> i32 {
        let mut f = 0;
        if self.hdr {
            f |= 1 << 0;
        }
        if self.mv_low_res {
            f |= 1 << 1;
        }
        if self.mv_jittered {
            f |= 1 << 2;
        }
        if self.depth_inverted {
            f |= 1 << 3;
        }
        f
    }
}

/// What NGX recommends for one output size and quality.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RrRenderSize {
    pub optimal: [u32; 2],
    /// Dynamic-resolution bounds (equal to `optimal`: RR does not support
    /// dynamic resolution, but NGX still reports them).
    pub min: [u32; 2],
    pub max: [u32; 2],
}

/// Per-frame scalars of one evaluation (both APIs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RrFrame {
    /// Sub-pixel jitter of this frame's projection, render pixels, in
    /// [-0.5, 0.5].
    pub jitter: [f32; 2],
    /// Multiplies the motion vectors to make render pixels, previous minus
    /// current. [1, 1] when they already are; 0 is read as 1.
    pub mv_scale: [f32; 2],
    /// The rendered size inside the inputs; [0, 0] = the feature's render
    /// size. Clamped to it.
    pub render_size: [u32; 2],
    /// Drop history (camera cut, level load, first frame).
    pub reset: bool,
    /// World to view, row-vector layout (see the module docs): a
    /// column-vector matrix in column-major order.
    pub world_to_view: [f32; 16],
    /// View to clip (with no jitter), same layout.
    pub view_to_clip: [f32; 16],
    /// Time since the last frame in milliseconds (0 if unknown).
    pub frame_time_ms: f32,
    /// Scale already applied to the colour; 0 is read as 1.
    pub pre_exposure: f32,
}

impl Default for RrFrame {
    fn default() -> Self {
        const I: [f32; 16] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
        RrFrame {
            jitter: [0.0; 2],
            mv_scale: [1.0; 2],
            render_size: [0; 2],
            reset: false,
            world_to_view: I,
            view_to_clip: I,
            frame_time_ms: 0.0,
            pre_exposure: 1.0,
        }
    }
}

/// One Vulkan image as NGX sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RrImageVk {
    pub image: vk::Image,
    /// A 2D view of mip 0, layer 0 (depth aspect only for depth formats).
    pub view: vk::ImageView,
    pub format: vk::Format,
    /// The image's size in pixels.
    pub size: [u32; 2],
}

/// The images of one Vulkan evaluation. Inputs at render resolution,
/// `output` at output resolution; layouts as in the module docs.
#[derive(Clone, Copy, Debug)]
pub struct RrInputsVk {
    /// Noisy linear HDR radiance (Rgba16Float).
    pub color: RrImageVk,
    /// Noise-free diffuse albedo (Rgba8Unorm; not sRGB).
    pub diffuse_albedo: RrImageVk,
    /// Noise-free pre-integrated specular albedo (Rgba8Unorm / Rgba16Float).
    pub specular_albedo: RrImageVk,
    /// World-space normals (Rgba16Float), roughness in alpha when
    /// `RrFlags::roughness_in_normals_alpha`.
    pub normals: RrImageVk,
    /// Separate roughness (R channel) when not packed into the normals.
    pub roughness: Option<RrImageVk>,
    /// Hardware or linear depth, as the feature's `RrFlags::hw_depth`.
    pub depth: RrImageVk,
    /// Rg16Float, render pixels, previous minus current (see `mv_scale`).
    pub motion: RrImageVk,
    /// Optional: world-space distance to the specular bounce's hit (R16F /
    /// R32F; 65504 for sky). Uses the frame's matrices.
    pub specular_hit_distance: Option<RrImageVk>,
    /// Optional: motion vectors of reflected objects (Rg16Float).
    pub specular_motion: Option<RrImageVk>,
    /// Optional: `color` before anything transparent was drawn over it (the
    /// same format).
    pub color_before_transparency: Option<RrImageVk>,
    /// Denoised, upscaled result (Rgba16Float with `STORAGE` usage).
    pub output: RrImageVk,
    pub frame: RrFrame,
}

/// The raw Vulkan objects NGX is started on.
#[derive(Clone, Copy)]
pub struct RrVkDevice {
    pub instance: vk::Instance,
    pub physical_device: vk::PhysicalDevice,
    pub device: vk::Device,
    /// `ash::Entry::static_fn().get_instance_proc_addr`.
    pub get_instance_proc_addr: vk::PFN_vkGetInstanceProcAddr,
    /// `ash::Instance::fp_v1_0().get_device_proc_addr`.
    pub get_device_proc_addr: vk::PFN_vkGetDeviceProcAddr,
}

/// The resources of one D3D12 evaluation (same meaning as
/// [`RrInputsVk`]). Inputs in `NON_PIXEL_SHADER_RESOURCE`, `output` in
/// `UNORDERED_ACCESS` (made with `ALLOW_UNORDERED_ACCESS`).
#[cfg(windows)]
#[derive(Clone, Copy)]
pub struct RrInputsDx12<'a> {
    pub color: &'a ID3D12Resource,
    pub diffuse_albedo: &'a ID3D12Resource,
    pub specular_albedo: &'a ID3D12Resource,
    pub normals: &'a ID3D12Resource,
    pub roughness: Option<&'a ID3D12Resource>,
    pub depth: &'a ID3D12Resource,
    pub motion: &'a ID3D12Resource,
    pub specular_hit_distance: Option<&'a ID3D12Resource>,
    pub specular_motion: Option<&'a ID3D12Resource>,
    pub color_before_transparency: Option<&'a ID3D12Resource>,
    pub output: &'a ID3D12Resource,
    pub frame: RrFrame,
}

#[cfg(feature = "dlss")]
pub use real::*;
#[cfg(not(feature = "dlss"))]
pub use stub::*;

#[cfg(feature = "dlss")]
mod real {
    use super::*;
    use crate::ngx_rr::{self as ngx, check, name, Parameter};
    use std::ffi::{c_void, CStr, CString};
    use std::sync::{Arc, Mutex};

    const ENGINE_VERSION: &CStr = c"sor-upscale";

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

    /// Owned strings behind an NGX feature description; pointers into it
    /// stay valid while it lives (boxed, so moving it moves nothing).
    pub(super) struct Discovery {
        project: CString,
        data_path: Vec<ngx::WChar>,
        _paths: Vec<Vec<ngx::WChar>>,
        _path_ptrs: Vec<*const ngx::WChar>,
        common: ngx::FeatureCommonInfo,
    }

    impl Discovery {
        fn new(project_id: &str, app_data: &Path) -> Result<Box<Self>, String> {
            let project = CString::new(project_id).map_err(|_| "project id has a NUL")?;
            // Where nvngx_dlssd is looked for after NGX's own default (the
            // exe's folder): the exe's folder again (explicit), then the
            // SDK's rel folder this crate was built against.
            let mut paths = Vec::new();
            if let Some(dir) = std::env::current_exe().ok().as_deref().and_then(Path::parent) {
                paths.push(wide(dir.as_os_str()));
            }
            paths.push(wide(std::ffi::OsStr::new(env!("SOR_DLSS_SDK_DLLS"))));
            let path_ptrs: Vec<*const ngx::WChar> = paths.iter().map(|p| p.as_ptr()).collect();
            // NGX logging: SOR_NGX_LOG=1 (on) or 2 (verbose) writes NGX's
            // log into `app_data`.
            let level = std::env::var("SOR_NGX_LOG").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
            let _ = std::fs::create_dir_all(app_data);
            let common = ngx::FeatureCommonInfo {
                path_list: ngx::PathListInfo { path: path_ptrs.as_ptr(), length: path_ptrs.len() as u32 },
                internal: std::ptr::null_mut(),
                logging: ngx::LoggingInfo { callback: None, minimum_level: level, disable_other_sinks: false },
            };
            Ok(Box::new(Discovery {
                project,
                data_path: wide(app_data.as_os_str()),
                _paths: paths,
                _path_ptrs: path_ptrs,
                common,
            }))
        }

        fn info(&self) -> ngx::FeatureDiscoveryInfo {
            ngx::FeatureDiscoveryInfo {
                sdk_version: ngx::VERSION_API,
                feature_id: ngx::FEATURE_RAY_RECONSTRUCTION,
                identifier: ngx::ApplicationIdentifier {
                    ty: ngx::IDENTIFIER_PROJECT_ID,
                    v: ngx::IdentifierV {
                        project: ngx::ProjectIdDescription {
                            project_id: self.project.as_ptr(),
                            engine_type: ngx::ENGINE_TYPE_CUSTOM,
                            engine_version: ENGINE_VERSION.as_ptr(),
                        },
                    },
                },
                application_data_path: self.data_path.as_ptr(),
                feature_info: &self.common,
            }
        }
    }

    /// A discovery description for queries made before any device exists.
    fn query_discovery() -> Result<Box<Discovery>, String> {
        Discovery::new(DEFAULT_PROJECT_ID, &std::env::temp_dir().join("sor-ngx"))
    }

    /// The project id used for the pre-device queries (any fixed UUID).
    pub const DEFAULT_PROJECT_ID: &str = "6f1d3c52-9a4e-4b7d-8c21-5e0a7b9d2f13";

    // ---- parameter helpers (the static inline helpers, ported) ----

    fn set_ui(p: *mut Parameter, n: &CStr, v: u32) {
        // SAFETY: `n` is NUL-terminated; every caller passes a live
        // parameter block it holds the lock for.
        unsafe { ngx::NVSDK_NGX_Parameter_SetUI(p, n.as_ptr(), v) }
    }
    fn set_i(p: *mut Parameter, n: &CStr, v: i32) {
        // SAFETY: as `set_ui`.
        unsafe { ngx::NVSDK_NGX_Parameter_SetI(p, n.as_ptr(), v) }
    }
    fn set_f(p: *mut Parameter, n: &CStr, v: f32) {
        // SAFETY: as `set_ui`.
        unsafe { ngx::NVSDK_NGX_Parameter_SetF(p, n.as_ptr(), v) }
    }
    fn set_ptr(p: *mut Parameter, n: &CStr, v: *mut c_void) {
        // SAFETY: as `set_ui`; NGX only stores the pointer. Callers keep
        // the pointee alive until the evaluate call that reads it returns
        // and null the pointer afterwards.
        unsafe { ngx::NVSDK_NGX_Parameter_SetVoidPointer(p, n.as_ptr(), v) }
    }
    fn get_ui(p: *mut Parameter, n: &CStr) -> Option<u32> {
        let mut v = 0;
        // SAFETY: as `set_ui`; `v` is a valid out pointer.
        (unsafe { ngx::NVSDK_NGX_Parameter_GetUI(p, n.as_ptr(), &mut v) } == ngx::SUCCESS).then_some(v)
    }
    fn get_i(p: *mut Parameter, n: &CStr) -> Option<i32> {
        let mut v = 0;
        // SAFETY: as `get_ui`.
        (unsafe { ngx::NVSDK_NGX_Parameter_GetI(p, n.as_ptr(), &mut v) } == ngx::SUCCESS).then_some(v)
    }

    /// After init: is RR usable? (The capability parameters.)
    fn availability(p: *mut Parameter) -> Result<(), String> {
        if get_i(p, name::RR_AVAILABLE).unwrap_or(0) != 0 {
            return Ok(());
        }
        let mut why = String::from("DLSS Ray Reconstruction is not available on this GPU or driver");
        if get_i(p, name::RR_NEEDS_UPDATED_DRIVER).unwrap_or(0) != 0 {
            let major = get_ui(p, name::RR_MIN_DRIVER_MAJOR).unwrap_or(0);
            let minor = get_ui(p, name::RR_MIN_DRIVER_MINOR).unwrap_or(0);
            why = format!("DLSS Ray Reconstruction needs NVIDIA driver {major}.{minor:02} or newer");
        }
        if let Some(r) = get_i(p, name::RR_FEATURE_INIT_RESULT) {
            why.push_str(&format!(" (feature init: {})", ngx::describe(r as u32)));
        }
        Err(why)
    }

    /// `NGX_DLSSD_GET_OPTIMAL_SETTINGS`.
    fn optimal(p: *mut Parameter, output: [u32; 2], q: RrQuality) -> Result<RrRenderSize, String> {
        let mut cb: *mut c_void = std::ptr::null_mut();
        // SAFETY: live parameter block, valid out pointer.
        unsafe { ngx::NVSDK_NGX_Parameter_GetVoidPointer(p, name::RR_OPTIMAL_SETTINGS_CALLBACK.as_ptr(), &mut cb) };
        if cb.is_null() {
            return Err("DLSS-RR optimal settings: not offered (driver or nvngx_dlssd out of date)".into());
        }
        set_ui(p, name::WIDTH, output[0]);
        set_ui(p, name::HEIGHT, output[1]);
        set_i(p, name::PERF_QUALITY_VALUE, q.ngx_value());
        set_i(p, name::RTX_VALUE, 0);
        // SAFETY: NGX stores a `PFN_NVSDK_NGX_DLSS_GetOptimalSettingsCallback`
        // under this name (the helper casts it the same way); a non-null
        // data pointer and a function pointer have the same size here.
        let f: ngx::ParamCallback = unsafe { std::mem::transmute::<*mut c_void, ngx::ParamCallback>(cb) };
        // SAFETY: the callback takes the parameter block it came from.
        let r = unsafe { f(p) };
        if ngx::failed(r) {
            return Err(format!("DLSS-RR optimal settings: {}", ngx::describe(r)));
        }
        let w = get_ui(p, name::OUT_WIDTH).unwrap_or(0);
        let h = get_ui(p, name::OUT_HEIGHT).unwrap_or(0);
        if w == 0 || h == 0 {
            return Err(format!("DLSS-RR does not support {q:?} at {}x{}", output[0], output[1]));
        }
        let size = |nw, nh| [get_ui(p, nw).unwrap_or(w), get_ui(p, nh).unwrap_or(h)];
        Ok(RrRenderSize {
            optimal: [w, h],
            min: size(name::DYNAMIC_MIN_WIDTH, name::DYNAMIC_MIN_HEIGHT),
            max: size(name::DYNAMIC_MAX_WIDTH, name::DYNAMIC_MAX_HEIGHT),
        })
    }

    /// The creation parameters (`NGX_*_CREATE_DLSSD_EXT`, both APIs).
    fn set_create(p: *mut Parameter, render: [u32; 2], output: [u32; 2], q: RrQuality, preset: RrPreset, flags: RrFlags) {
        set_ui(p, name::CREATION_NODE_MASK, 1);
        set_ui(p, name::VISIBILITY_NODE_MASK, 1);
        set_ui(p, name::WIDTH, render[0]);
        set_ui(p, name::HEIGHT, render[1]);
        set_ui(p, name::OUT_WIDTH, output[0]);
        set_ui(p, name::OUT_HEIGHT, output[1]);
        set_i(p, name::PERF_QUALITY_VALUE, q.ngx_value());
        set_i(p, name::FEATURE_CREATE_FLAGS, flags.create_flags());
        set_i(p, name::ENABLE_OUTPUT_SUBRECTS, 0);
        set_i(p, name::DENOISE_MODE, ngx::DENOISE_MODE_DL_UNIFIED);
        set_ui(
            p,
            name::ROUGHNESS_MODE,
            if flags.roughness_in_normals_alpha { ngx::ROUGHNESS_MODE_PACKED } else { ngx::ROUGHNESS_MODE_UNPACKED },
        );
        set_ui(p, name::USE_HW_DEPTH, if flags.hw_depth { ngx::DEPTH_TYPE_HW } else { ngx::DEPTH_TYPE_LINEAR });
        for n in [
            name::PRESET_DLAA,
            name::PRESET_QUALITY,
            name::PRESET_BALANCED,
            name::PRESET_PERFORMANCE,
            name::PRESET_ULTRA_PERFORMANCE,
            name::PRESET_ULTRA_QUALITY,
        ] {
            set_ui(p, n, preset.ngx_value());
        }
    }

    /// The scalar evaluation parameters (`NGX_*_EVALUATE_DLSSD_EXT`).
    /// `matrices` must stay alive until the evaluate call returns.
    fn set_frame(p: *mut Parameter, f: &RrFrame, render: [u32; 2], matrices: &mut [[f32; 16]; 2]) {
        let nz = |v: f32| if v == 0.0 { 1.0 } else { v };
        set_f(p, name::JITTER_OFFSET_X, f.jitter[0]);
        set_f(p, name::JITTER_OFFSET_Y, f.jitter[1]);
        set_i(p, name::RESET, f.reset as i32);
        set_f(p, name::MV_SCALE_X, nz(f.mv_scale[0]));
        set_f(p, name::MV_SCALE_Y, nz(f.mv_scale[1]));
        set_ui(p, name::TONEMAPPER_TYPE, 0);
        set_f(p, name::FRAME_TIME_DELTA, f.frame_time_ms);
        set_f(p, name::PRE_EXPOSURE, nz(f.pre_exposure));
        set_f(p, name::EXPOSURE_SCALE, 1.0);
        set_i(p, name::INDICATOR_INVERT_X, 0);
        set_i(p, name::INDICATOR_INVERT_Y, 0);
        for n in ngx::SUBRECT_PARAMS {
            set_ui(p, n, 0);
        }
        let sub = |want: u32, max: u32| if want == 0 { max } else { want.min(max) };
        set_ui(p, name::RENDER_SUBRECT_WIDTH, sub(f.render_size[0], render[0]));
        set_ui(p, name::RENDER_SUBRECT_HEIGHT, sub(f.render_size[1], render[1]));
        set_ptr(p, name::WORLD_TO_VIEW_MATRIX, matrices[0].as_mut_ptr().cast());
        set_ptr(p, name::VIEW_TO_CLIP_MATRIX, matrices[1].as_mut_ptr().cast());
    }

    fn clear_matrices(p: *mut Parameter) {
        set_ptr(p, name::WORLD_TO_VIEW_MATRIX, std::ptr::null_mut());
        set_ptr(p, name::VIEW_TO_CLIP_MATRIX, std::ptr::null_mut());
    }

    // ------------------------------- Vulkan -------------------------------

    fn ext_names(props: *mut vk::ExtensionProperties, count: u32) -> Vec<CString> {
        if props.is_null() || count == 0 {
            return Vec::new();
        }
        // SAFETY: NGX returned `count` properties at `props` and keeps
        // them for the process's life.
        let props = unsafe { std::slice::from_raw_parts(props, count as usize) };
        props.iter().filter_map(|p| p.extension_name_as_c_str().ok()).map(CStr::to_owned).collect()
    }

    /// The Vulkan instance extensions DLSS-RR needs: add them to the
    /// instance's create info (after checking the loader has them).
    pub fn rr_instance_extensions() -> Result<Vec<CString>, String> {
        let d = query_discovery()?;
        let info = d.info();
        let mut count = 0u32;
        let mut props = std::ptr::null_mut();
        // SAFETY: `info` points into `d`, alive for the call; out pointers
        // are valid.
        let r = unsafe { ngx::NVSDK_NGX_VULKAN_GetFeatureInstanceExtensionRequirements(&info, &mut count, &mut props) };
        check(r, "DLSS-RR instance extensions")?;
        Ok(ext_names(props, count))
    }

    /// The Vulkan device extensions DLSS-RR needs on `physical_device`, all
    /// of which it has: add them to the device's create info. `Err` if NGX
    /// cannot say or the device lacks one (then RR cannot run there).
    ///
    /// # Safety
    /// `physical_device` must belong to `instance`.
    pub unsafe fn rr_device_extensions(instance: &ash::Instance, physical_device: vk::PhysicalDevice) -> Result<Vec<CString>, String> {
        let d = query_discovery()?;
        let info = d.info();
        let mut count = 0u32;
        let mut props = std::ptr::null_mut();
        // SAFETY: valid instance and physical device (caller); `info`
        // lives for the call.
        let r = unsafe {
            ngx::NVSDK_NGX_VULKAN_GetFeatureDeviceExtensionRequirements(instance.handle(), physical_device, &info, &mut count, &mut props)
        };
        check(r, "DLSS-RR device extensions")?;
        let want = ext_names(props, count);
        // SAFETY: as above.
        let have = unsafe { instance.enumerate_device_extension_properties(physical_device) }.map_err(|e| format!("device extensions: {e}"))?;
        for e in &want {
            if !have.iter().any(|p| p.extension_name_as_c_str() == Ok(e.as_c_str())) {
                return Err(format!("DLSS-RR needs device extension {}", e.to_string_lossy()));
            }
        }
        Ok(want)
    }

    fn requirement(r: ngx::NgxResult, req: &ngx::FeatureRequirement) -> Result<(), String> {
        check(r, "DLSS-RR requirements")?;
        let s = req.feature_supported;
        if s == 0 {
            return Ok(());
        }
        let mut why = Vec::new();
        if s & ngx::SUPPORT_DRIVER_VERSION_UNSUPPORTED != 0 {
            why.push("driver too old".to_string());
        }
        if s & ngx::SUPPORT_ADAPTER_UNSUPPORTED != 0 {
            why.push("GPU unsupported (needs an NVIDIA RTX GPU)".to_string());
        }
        if s & ngx::SUPPORT_OS_VERSION_BELOW_MINIMUM != 0 {
            // NUL-terminated by NGX; bounded by the array either way.
            let os = req.min_os_version.iter().take_while(|&&c| c != 0).map(|&c| c as u8 as char).collect::<String>();
            why.push(format!("OS older than {os}"));
        }
        if s & ngx::SUPPORT_CHECK_NOT_PRESENT != 0 {
            why.push("support check not present (driver too old?)".to_string());
        }
        if s & ngx::SUPPORT_NOT_IMPLEMENTED != 0 {
            why.push("not implemented on this API".to_string());
        }
        Err(format!("DLSS-RR unsupported: {}", why.join(", ")))
    }

    /// Whether DLSS-RR can run on `physical_device` (GPU, driver, OS),
    /// before a device exists.
    ///
    /// # Safety
    /// Valid instance and physical-device handles of the same instance.
    pub unsafe fn rr_requirements_vk(instance: vk::Instance, physical_device: vk::PhysicalDevice) -> Result<(), String> {
        let d = query_discovery()?;
        let info = d.info();
        // SAFETY: plain-data out struct; zero is a valid value.
        let mut req: ngx::FeatureRequirement = unsafe { std::mem::zeroed() };
        // SAFETY: valid handles (caller); `info` and `req` live for the call.
        let r = unsafe { ngx::NVSDK_NGX_VULKAN_GetFeatureRequirements(instance, physical_device, &info, &mut req) };
        requirement(r, &req)
    }

    struct VkInner {
        params: *mut Parameter,
        device: vk::Device,
        wait_idle: Option<vk::PFN_vkDeviceWaitIdle>,
        _disc: Box<Discovery>,
    }

    impl VkInner {
        fn wait_idle(&self) {
            if let Some(f) = self.wait_idle {
                // SAFETY: the device is alive (the caller drops NGX before
                // destroying it); waiting has no other requirement.
                let _ = unsafe { f(self.device) };
            }
        }
    }

    // SAFETY: the parameter block is only touched under the mutex around
    // `VkInner`; NGX allows calls from any thread when not concurrent.
    unsafe impl Send for VkInner {}

    impl Drop for VkInner {
        fn drop(&mut self) {
            self.wait_idle();
            // SAFETY: every feature holds a clone of the `Arc` around this,
            // so all are released; the device is idle.
            unsafe {
                ngx::NVSDK_NGX_VULKAN_DestroyParameters(self.params);
                ngx::NVSDK_NGX_VULKAN_Shutdown1(self.device);
            }
        }
    }

    /// NGX started for DLSS-RR on one Vulkan device. Cheap to clone; NGX is
    /// shut down when the last clone and the last feature are gone, after
    /// a `vkDeviceWaitIdle`. Drop it before destroying the device.
    #[derive(Clone)]
    pub struct RrSdkVk {
        inner: Arc<Mutex<VkInner>>,
    }

    impl RrSdkVk {
        /// Starts NGX on the device and checks DLSS-RR can run. `project_id`:
        /// any fixed UUID string identifying this program ([`DEFAULT_PROJECT_ID`]);
        /// `app_data`: a writable folder for NGX's logs.
        ///
        /// # Safety
        /// The handles are valid and belong together; the device was made
        /// with [`rr_device_extensions`] on an instance with
        /// [`rr_instance_extensions`], and outlives this (and every
        /// feature made from it).
        pub unsafe fn new(dev: &RrVkDevice, project_id: &str, app_data: &Path) -> Result<Self, String> {
            let disc = Discovery::new(project_id, app_data)?;
            // SAFETY: the device's own loader entry, asked for a core 1.0
            // command by its NUL-terminated name.
            let wait_idle = unsafe { (dev.get_device_proc_addr)(dev.device, c"vkDeviceWaitIdle".as_ptr()) }.map(|f| {
                // SAFETY: the loader returned `vkDeviceWaitIdle`, whose
                // type this is.
                unsafe { std::mem::transmute::<unsafe extern "system" fn(), vk::PFN_vkDeviceWaitIdle>(f) }
            });
            let mut params = std::ptr::null_mut();
            // SAFETY: the handles are the caller's valid device; the strings
            // and path list live in `disc`, which outlives NGX's use (it is
            // kept with the parameter block until shutdown).
            unsafe {
                check(
                    ngx::NVSDK_NGX_VULKAN_Init_with_ProjectID(
                        disc.project.as_ptr(),
                        ngx::ENGINE_TYPE_CUSTOM,
                        ENGINE_VERSION.as_ptr(),
                        disc.data_path.as_ptr(),
                        dev.instance,
                        dev.physical_device,
                        dev.device,
                        dev.get_instance_proc_addr,
                        dev.get_device_proc_addr,
                        &disc.common,
                        ngx::VERSION_API,
                    ),
                    "NGX init",
                )?;
            }
            // SAFETY: NGX is initialised; `params` is a valid out pointer.
            if let Err(e) = check(unsafe { ngx::NVSDK_NGX_VULKAN_GetCapabilityParameters(&mut params) }, "NGX parameters") {
                // SAFETY: undo the init above.
                unsafe { ngx::NVSDK_NGX_VULKAN_Shutdown1(dev.device) };
                return Err(e);
            }
            let inner = VkInner { params, device: dev.device, wait_idle, _disc: disc };
            // On failure `inner` drops: parameters destroyed, NGX shut down.
            availability(inner.params)?;
            set_i(inner.params, name::FREE_MEM_ON_RELEASE, crate::free_on_release() as i32);
            Ok(RrSdkVk { inner: Arc::new(Mutex::new(inner)) })
        }

        /// NGX's render size for `quality` at `output` (`NGX_DLSSD_GET_OPTIMAL_SETTINGS`).
        pub fn optimal_render_size(&self, output: [u32; 2], quality: RrQuality) -> Result<RrRenderSize, String> {
            let s = self.inner.lock().map_err(|_| "NGX lock poisoned")?;
            optimal(s.params, output, quality)
        }
    }

    /// One DLSS-RR feature (fixed render size, output size, quality and
    /// input encoding). Released on drop after a `vkDeviceWaitIdle`.
    pub struct RayReconstructionVk {
        sdk: RrSdkVk,
        handle: *mut ngx::Handle,
        render: [u32; 2],
        output: [u32; 2],
        quality: RrQuality,
        flags: RrFlags,
    }

    // SAFETY: the handle is only used under the SDK's mutex.
    unsafe impl Send for RayReconstructionVk {}

    fn resource_vk(i: &RrImageVk, read_write: bool) -> ngx::ResourceVk {
        let depth = matches!(
            i.format,
            vk::Format::D16_UNORM
                | vk::Format::X8_D24_UNORM_PACK32
                | vk::Format::D32_SFLOAT
                | vk::Format::D16_UNORM_S8_UINT
                | vk::Format::D24_UNORM_S8_UINT
                | vk::Format::D32_SFLOAT_S8_UINT
        );
        ngx::ResourceVk {
            resource: ngx::ResourceVkUnion {
                image_view_info: ngx::ImageViewInfoVk {
                    image_view: i.view,
                    image: i.image,
                    subresource_range: vk::ImageSubresourceRange {
                        aspect_mask: if depth { vk::ImageAspectFlags::DEPTH } else { vk::ImageAspectFlags::COLOR },
                        base_mip_level: 0,
                        level_count: 1,
                        base_array_layer: 0,
                        layer_count: 1,
                    },
                    format: i.format,
                    width: i.size[0],
                    height: i.size[1],
                },
            },
            ty: ngx::RESOURCE_VK_TYPE_IMAGEVIEW,
            read_write,
        }
    }

    impl RayReconstructionVk {
        /// Makes DLSS-RR from `render` to `output` pixels. NGX records its
        /// setup into `cb`; submit `cb` before (or as part of) the first
        /// submission that contains an [`evaluate`](Self::evaluate).
        ///
        /// # Safety
        /// `cb` is a command buffer of `sdk`'s device in the recording
        /// state, on a queue with compute support.
        pub unsafe fn new(
            sdk: &RrSdkVk,
            cb: vk::CommandBuffer,
            render: [u32; 2],
            output: [u32; 2],
            quality: RrQuality,
            preset: RrPreset,
            flags: RrFlags,
        ) -> Result<Self, String> {
            if quality == RrQuality::Dlaa && render != output {
                return Err("DLSS-RR DLAA needs render size = output size".into());
            }
            let s = sdk.inner.lock().map_err(|_| "NGX lock poisoned")?;
            set_create(s.params, render, output, quality, preset, flags);
            let mut handle = std::ptr::null_mut();
            // SAFETY: `cb` is recording on this device (caller); the
            // parameter block is live and locked; `handle` is an out pointer.
            let r = unsafe { ngx::NVSDK_NGX_VULKAN_CreateFeature1(s.device, cb, ngx::FEATURE_RAY_RECONSTRUCTION, s.params, &mut handle) };
            check(r, "DLSS-RR create")?;
            drop(s);
            Ok(RayReconstructionVk { sdk: sdk.clone(), handle, render, output, quality, flags })
        }

        pub fn render_size(&self) -> [u32; 2] {
            self.render
        }
        pub fn output_size(&self) -> [u32; 2] {
            self.output
        }
        pub fn quality(&self) -> RrQuality {
            self.quality
        }
        pub fn flags(&self) -> RrFlags {
            self.flags
        }

        /// Records DLSS-RR into `cb`. NGX binds its own compute pipelines
        /// and descriptor sets: rebind state afterwards.
        ///
        /// # Safety
        /// `cb` is recording on `sdk`'s device; the images are valid, of
        /// this device, with the usages and in the layouts of the module
        /// docs (inputs sampled, output storage in `GENERAL`), sized for
        /// this feature; they stay alive until the GPU has run `cb`.
        pub unsafe fn evaluate(&mut self, cb: vk::CommandBuffer, i: &RrInputsVk) -> Result<(), String> {
            if self.flags.roughness_in_normals_alpha == i.roughness.is_some() {
                return Err(if i.roughness.is_some() {
                    "DLSS-RR: roughness given but the feature reads it from the normals' alpha".into()
                } else {
                    "DLSS-RR: no roughness input and the feature was not made with roughness in the normals".into()
                });
            }
            let s = self.sdk.inner.lock().map_err(|_| "NGX lock poisoned")?;
            let p = s.params;
            let mut res = [
                (name::COLOR, Some(resource_vk(&i.color, false))),
                (name::OUTPUT, Some(resource_vk(&i.output, true))),
                (name::DEPTH, Some(resource_vk(&i.depth, false))),
                (name::MOTION_VECTORS, Some(resource_vk(&i.motion, false))),
                (name::DIFFUSE_ALBEDO, Some(resource_vk(&i.diffuse_albedo, false))),
                (name::SPECULAR_ALBEDO, Some(resource_vk(&i.specular_albedo, false))),
                (name::GBUFFER_NORMALS, Some(resource_vk(&i.normals, false))),
                (name::GBUFFER_ROUGHNESS, i.roughness.as_ref().map(|r| resource_vk(r, false))),
                (name::SPECULAR_HIT_DISTANCE, i.specular_hit_distance.as_ref().map(|r| resource_vk(r, false))),
                (name::GBUFFER_SPECULAR_MVEC, i.specular_motion.as_ref().map(|r| resource_vk(r, false))),
                (name::COLOR_BEFORE_TRANSPARENCY, i.color_before_transparency.as_ref().map(|r| resource_vk(r, false))),
            ];
            for n in ngx::RESOURCE_PARAMS {
                set_ptr(p, n, std::ptr::null_mut());
            }
            for (n, r) in res.iter_mut() {
                if let Some(r) = r {
                    set_ptr(p, n, (r as *mut ngx::ResourceVk).cast());
                }
            }
            let mut matrices = [i.frame.world_to_view, i.frame.view_to_clip];
            set_frame(p, &i.frame, self.render, &mut matrices);
            // SAFETY: `cb` is recording (caller); `res` and `matrices`,
            // which the parameters point at, live until after this call,
            // and NGX reads them only during it.
            let r = unsafe { ngx::NVSDK_NGX_VULKAN_EvaluateFeature_C(cb, self.handle, p, std::ptr::null()) };
            for n in ngx::RESOURCE_PARAMS {
                set_ptr(p, n, std::ptr::null_mut());
            }
            clear_matrices(p);
            check(r, "DLSS-RR evaluate")
        }
    }

    impl Drop for RayReconstructionVk {
        fn drop(&mut self) {
            if let Ok(s) = self.sdk.inner.lock() {
                s.wait_idle();
                // SAFETY: the device is idle, so no submitted evaluate still
                // uses the feature; the handle came from CreateFeature1.
                unsafe { ngx::NVSDK_NGX_VULKAN_ReleaseFeature(self.handle) };
            }
        }
    }

    // ------------------------------- D3D12 --------------------------------

    #[cfg(windows)]
    pub use dx12::*;

    #[cfg(windows)]
    mod dx12 {
        use super::*;
        use windows::core::Interface;

        /// Whether DLSS-RR can run on `adapter` (GPU, driver, OS), before a
        /// device exists.
        pub fn rr_requirements_dx12(adapter: &IDXGIAdapter) -> Result<(), String> {
            let d = query_discovery()?;
            let info = d.info();
            // SAFETY: plain-data out struct; zero is a valid value.
            let mut req: ngx::FeatureRequirement = unsafe { std::mem::zeroed() };
            // SAFETY: `adapter` is a live COM object (borrowed for the call);
            // `info` and `req` live for the call.
            let r = unsafe { ngx::NVSDK_NGX_D3D12_GetFeatureRequirements(adapter.as_raw(), &info, &mut req) };
            requirement(r, &req)
        }

        struct Dx12Inner {
            params: *mut Parameter,
            device: ID3D12Device,
            _disc: Box<Discovery>,
        }

        // SAFETY: D3D12 devices are free-threaded; the parameter block is
        // only touched under the mutex around this.
        unsafe impl Send for Dx12Inner {}

        impl Drop for Dx12Inner {
            fn drop(&mut self) {
                // SAFETY: all features (which hold the `Arc` around this) are
                // released; the caller has let the GPU finish (see `RrSdkDx12`).
                unsafe {
                    ngx::NVSDK_NGX_D3D12_DestroyParameters(self.params);
                    ngx::NVSDK_NGX_D3D12_Shutdown1(self.device.as_raw());
                }
            }
        }

        /// NGX started for DLSS-RR on one D3D12 device. Cheap to clone; NGX
        /// is shut down when the last clone and feature are gone. The GPU
        /// must have finished every command list with an RR evaluate before
        /// the last feature / clone is dropped (this side cannot wait: it
        /// has no queue).
        #[derive(Clone)]
        pub struct RrSdkDx12 {
            inner: Arc<Mutex<Dx12Inner>>,
        }

        impl RrSdkDx12 {
            /// Starts NGX on `device` and checks DLSS-RR can run (see
            /// [`RrSdkVk::new`] for the arguments).
            pub fn new(device: &ID3D12Device, project_id: &str, app_data: &Path) -> Result<Self, String> {
                let disc = Discovery::new(project_id, app_data)?;
                // SAFETY: `device` is a live device; the strings and path
                // list live in `disc`, kept until shutdown.
                unsafe {
                    check(
                        ngx::NVSDK_NGX_D3D12_Init_with_ProjectID(
                            disc.project.as_ptr(),
                            ngx::ENGINE_TYPE_CUSTOM,
                            ENGINE_VERSION.as_ptr(),
                            disc.data_path.as_ptr(),
                            device.as_raw(),
                            &disc.common,
                            ngx::VERSION_API,
                        ),
                        "NGX init",
                    )?;
                }
                let mut params = std::ptr::null_mut();
                // SAFETY: NGX is initialised; valid out pointer.
                if let Err(e) = check(unsafe { ngx::NVSDK_NGX_D3D12_GetCapabilityParameters(&mut params) }, "NGX parameters") {
                    // SAFETY: undo the init above.
                    unsafe { ngx::NVSDK_NGX_D3D12_Shutdown1(device.as_raw()) };
                    return Err(e);
                }
                let inner = Dx12Inner { params, device: device.clone(), _disc: disc };
                availability(inner.params)?;
                set_i(inner.params, name::FREE_MEM_ON_RELEASE, crate::free_on_release() as i32);
                Ok(RrSdkDx12 { inner: Arc::new(Mutex::new(inner)) })
            }

            /// NGX's render size for `quality` at `output`.
            pub fn optimal_render_size(&self, output: [u32; 2], quality: RrQuality) -> Result<RrRenderSize, String> {
                let s = self.inner.lock().map_err(|_| "NGX lock poisoned")?;
                optimal(s.params, output, quality)
            }
        }

        /// One DLSS-RR feature on D3D12 (see [`RayReconstructionVk`]).
        pub struct RayReconstructionDx12 {
            sdk: RrSdkDx12,
            handle: *mut ngx::Handle,
            render: [u32; 2],
            output: [u32; 2],
            quality: RrQuality,
            flags: RrFlags,
        }

        // SAFETY: the handle is only used under the SDK's mutex.
        unsafe impl Send for RayReconstructionDx12 {}

        fn set_res(p: *mut Parameter, n: &CStr, r: Option<&ID3D12Resource>) {
            let raw = r.map_or(std::ptr::null_mut(), |r| r.as_raw());
            // SAFETY: live parameter block (locked by the caller); NGX only
            // stores the pointer, the resource outlives the evaluate call.
            unsafe { ngx::NVSDK_NGX_Parameter_SetD3d12Resource(p, n.as_ptr(), raw) }
        }

        impl RayReconstructionDx12 {
            /// Makes DLSS-RR; NGX records its setup into `cmd` (open, of
            /// `sdk`'s device; execute it before the first evaluate's).
            pub fn new(
                sdk: &RrSdkDx12,
                cmd: &ID3D12GraphicsCommandList,
                render: [u32; 2],
                output: [u32; 2],
                quality: RrQuality,
                preset: RrPreset,
                flags: RrFlags,
            ) -> Result<Self, String> {
                if quality == RrQuality::Dlaa && render != output {
                    return Err("DLSS-RR DLAA needs render size = output size".into());
                }
                let s = sdk.inner.lock().map_err(|_| "NGX lock poisoned")?;
                set_create(s.params, render, output, quality, preset, flags);
                let mut handle = std::ptr::null_mut();
                // SAFETY: `cmd` is a live command list (NGX fails cleanly on
                // a closed one); locked live parameters; out pointer.
                let r = unsafe { ngx::NVSDK_NGX_D3D12_CreateFeature(cmd.as_raw(), ngx::FEATURE_RAY_RECONSTRUCTION, s.params, &mut handle) };
                check(r, "DLSS-RR create")?;
                drop(s);
                Ok(RayReconstructionDx12 { sdk: sdk.clone(), handle, render, output, quality, flags })
            }

            pub fn render_size(&self) -> [u32; 2] {
                self.render
            }
            pub fn output_size(&self) -> [u32; 2] {
                self.output
            }
            pub fn quality(&self) -> RrQuality {
                self.quality
            }
            pub fn flags(&self) -> RrFlags {
                self.flags
            }

            /// Records DLSS-RR into `cmd` (open). NGX sets its own root
            /// signature, pipeline and descriptor heaps: rebind afterwards.
            /// The resources must stay alive until the GPU has run `cmd`.
            pub fn evaluate(&mut self, cmd: &ID3D12GraphicsCommandList, i: &RrInputsDx12) -> Result<(), String> {
                if self.flags.roughness_in_normals_alpha == i.roughness.is_some() {
                    return Err("DLSS-RR: roughness input does not match the feature's roughness mode".into());
                }
                let s = self.sdk.inner.lock().map_err(|_| "NGX lock poisoned")?;
                let p = s.params;
                for n in ngx::RESOURCE_PARAMS {
                    set_res(p, n, None);
                }
                set_res(p, name::COLOR, Some(i.color));
                set_res(p, name::OUTPUT, Some(i.output));
                set_res(p, name::DEPTH, Some(i.depth));
                set_res(p, name::MOTION_VECTORS, Some(i.motion));
                set_res(p, name::DIFFUSE_ALBEDO, Some(i.diffuse_albedo));
                set_res(p, name::SPECULAR_ALBEDO, Some(i.specular_albedo));
                set_res(p, name::GBUFFER_NORMALS, Some(i.normals));
                set_res(p, name::GBUFFER_ROUGHNESS, i.roughness);
                set_res(p, name::SPECULAR_HIT_DISTANCE, i.specular_hit_distance);
                set_res(p, name::GBUFFER_SPECULAR_MVEC, i.specular_motion);
                set_res(p, name::COLOR_BEFORE_TRANSPARENCY, i.color_before_transparency);
                let mut matrices = [i.frame.world_to_view, i.frame.view_to_clip];
                set_frame(p, &i.frame, self.render, &mut matrices);
                // SAFETY: `cmd` is live; the resources are borrowed for the
                // call and the caller keeps them until the GPU is done;
                // `matrices` outlives the call, which is the only reader.
                let r = unsafe { ngx::NVSDK_NGX_D3D12_EvaluateFeature_C(cmd.as_raw(), self.handle, p, std::ptr::null()) };
                for n in ngx::RESOURCE_PARAMS {
                    set_res(p, n, None);
                }
                clear_matrices(p);
                check(r, "DLSS-RR evaluate")
            }
        }

        impl Drop for RayReconstructionDx12 {
            fn drop(&mut self) {
                if self.sdk.inner.lock().is_ok() {
                    // SAFETY: the caller has let the GPU finish every
                    // evaluate (documented on `RrSdkDx12`); the handle came
                    // from CreateFeature.
                    unsafe { ngx::NVSDK_NGX_D3D12_ReleaseFeature(self.handle) };
                }
            }
        }
    }
}

/// Without the `dlss` feature: same API, every constructor fails.
#[cfg(not(feature = "dlss"))]
mod stub {
    use super::*;
    use std::ffi::CString;

    const NOT_BUILT: &str = "this build has no DLSS (Cargo feature dlss)";

    /// The project id used for the pre-device queries.
    pub const DEFAULT_PROJECT_ID: &str = "6f1d3c52-9a4e-4b7d-8c21-5e0a7b9d2f13";

    pub fn rr_instance_extensions() -> Result<Vec<CString>, String> {
        Err(NOT_BUILT.into())
    }

    /// # Safety
    /// None needed here; kept `unsafe` to match the real signature.
    pub unsafe fn rr_device_extensions(_instance: &ash::Instance, _physical_device: vk::PhysicalDevice) -> Result<Vec<CString>, String> {
        Err(NOT_BUILT.into())
    }

    /// # Safety
    /// None needed here; kept `unsafe` to match the real signature.
    pub unsafe fn rr_requirements_vk(_instance: vk::Instance, _physical_device: vk::PhysicalDevice) -> Result<(), String> {
        Err(NOT_BUILT.into())
    }

    #[derive(Clone)]
    pub struct RrSdkVk(());

    impl RrSdkVk {
        /// # Safety
        /// None needed here; kept `unsafe` to match the real signature.
        pub unsafe fn new(_dev: &RrVkDevice, _project_id: &str, _app_data: &Path) -> Result<Self, String> {
            Err(NOT_BUILT.into())
        }
        pub fn optimal_render_size(&self, _output: [u32; 2], _quality: RrQuality) -> Result<RrRenderSize, String> {
            Err(NOT_BUILT.into())
        }
    }

    pub struct RayReconstructionVk(());

    impl RayReconstructionVk {
        /// # Safety
        /// None needed here; kept `unsafe` to match the real signature.
        pub unsafe fn new(
            _sdk: &RrSdkVk,
            _cb: vk::CommandBuffer,
            _render: [u32; 2],
            _output: [u32; 2],
            _quality: RrQuality,
            _preset: RrPreset,
            _flags: RrFlags,
        ) -> Result<Self, String> {
            Err(NOT_BUILT.into())
        }
        pub fn render_size(&self) -> [u32; 2] {
            [0, 0]
        }
        pub fn output_size(&self) -> [u32; 2] {
            [0, 0]
        }
        pub fn quality(&self) -> RrQuality {
            RrQuality::default()
        }
        pub fn flags(&self) -> RrFlags {
            RrFlags::default()
        }
        /// # Safety
        /// None needed here; kept `unsafe` to match the real signature.
        pub unsafe fn evaluate(&mut self, _cb: vk::CommandBuffer, _i: &RrInputsVk) -> Result<(), String> {
            Err(NOT_BUILT.into())
        }
    }

    #[cfg(windows)]
    pub use dx12::*;

    #[cfg(windows)]
    mod dx12 {
        use super::*;

        pub fn rr_requirements_dx12(_adapter: &IDXGIAdapter) -> Result<(), String> {
            Err(NOT_BUILT.into())
        }

        #[derive(Clone)]
        pub struct RrSdkDx12(());

        impl RrSdkDx12 {
            pub fn new(_device: &ID3D12Device, _project_id: &str, _app_data: &Path) -> Result<Self, String> {
                Err(NOT_BUILT.into())
            }
            pub fn optimal_render_size(&self, _output: [u32; 2], _quality: RrQuality) -> Result<RrRenderSize, String> {
                Err(NOT_BUILT.into())
            }
        }

        pub struct RayReconstructionDx12(());

        impl RayReconstructionDx12 {
            pub fn new(
                _sdk: &RrSdkDx12,
                _cmd: &ID3D12GraphicsCommandList,
                _render: [u32; 2],
                _output: [u32; 2],
                _quality: RrQuality,
                _preset: RrPreset,
                _flags: RrFlags,
            ) -> Result<Self, String> {
                Err(NOT_BUILT.into())
            }
            pub fn render_size(&self) -> [u32; 2] {
                [0, 0]
            }
            pub fn output_size(&self) -> [u32; 2] {
                [0, 0]
            }
            pub fn quality(&self) -> RrQuality {
                RrQuality::default()
            }
            pub fn flags(&self) -> RrFlags {
                RrFlags::default()
            }
            pub fn evaluate(&mut self, _cmd: &ID3D12GraphicsCommandList, _i: &RrInputsDx12) -> Result<(), String> {
                Err(NOT_BUILT.into())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_values_match_ngx() {
        assert_eq!(RrQuality::Performance.ngx_value(), 0);
        assert_eq!(RrQuality::Balanced.ngx_value(), 1);
        assert_eq!(RrQuality::Quality.ngx_value(), 2);
        assert_eq!(RrQuality::UltraPerformance.ngx_value(), 3);
        assert_eq!(RrQuality::Dlaa.ngx_value(), 5);
        assert_eq!(RrPreset::F.ngx_value(), 6);
    }

    #[test]
    fn flags() {
        let f = RrFlags { hdr: true, mv_low_res: true, mv_jittered: true, depth_inverted: true, ..Default::default() };
        assert_eq!(f.create_flags(), 0b1111);
        // Roughness / depth type are separate parameters, not flag bits.
        let g = RrFlags { roughness_in_normals_alpha: false, hw_depth: true, ..RrFlags::default() };
        assert_eq!(g.create_flags(), 0b11);
    }

    /// Links every Vulkan NGX entry point this module declares against the
    /// SDK's static library, and runs the pre-device queries (no NVIDIA
    /// driver here: they must fail cleanly, not crash).
    #[cfg(feature = "dlss")]
    #[test]
    fn links_and_fails_cleanly_without_driver() {
        use crate::ngx_rr as n;
        let fns: [usize; 19] = [
            n::NVSDK_NGX_VULKAN_Init_with_ProjectID as *const () as usize,
            n::NVSDK_NGX_VULKAN_Shutdown1 as *const () as usize,
            n::NVSDK_NGX_VULKAN_GetCapabilityParameters as *const () as usize,
            n::NVSDK_NGX_VULKAN_DestroyParameters as *const () as usize,
            n::NVSDK_NGX_VULKAN_CreateFeature1 as *const () as usize,
            n::NVSDK_NGX_VULKAN_EvaluateFeature_C as *const () as usize,
            n::NVSDK_NGX_VULKAN_ReleaseFeature as *const () as usize,
            n::NVSDK_NGX_VULKAN_GetFeatureRequirements as *const () as usize,
            n::NVSDK_NGX_VULKAN_GetFeatureInstanceExtensionRequirements as *const () as usize,
            n::NVSDK_NGX_VULKAN_GetFeatureDeviceExtensionRequirements as *const () as usize,
            n::NVSDK_NGX_Parameter_SetUI as *const () as usize,
            n::NVSDK_NGX_Parameter_SetI as *const () as usize,
            n::NVSDK_NGX_Parameter_SetF as *const () as usize,
            n::NVSDK_NGX_Parameter_SetVoidPointer as *const () as usize,
            n::NVSDK_NGX_Parameter_GetI as *const () as usize,
            n::NVSDK_NGX_Parameter_GetUI as *const () as usize,
            n::NVSDK_NGX_Parameter_GetF as *const () as usize,
            n::NVSDK_NGX_Parameter_GetULL as *const () as usize,
            n::NVSDK_NGX_Parameter_GetVoidPointer as *const () as usize,
        ];
        assert!(fns.iter().all(|&f| f != 0));
        match rr_instance_extensions() {
            Ok(e) => eprintln!("NGX instance extensions: {e:?}"),
            Err(e) => eprintln!("NGX instance extensions: {e}"),
        }
    }

    #[cfg(not(feature = "dlss"))]
    #[test]
    fn stub_reports_not_built() {
        assert!(rr_instance_extensions().is_err());
    }
}
