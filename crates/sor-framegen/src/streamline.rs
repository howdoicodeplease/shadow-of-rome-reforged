//! Loading Streamline and driving DLSS-G for one viewport (the game window).
//!
//! Order the game must keep (Streamline's manual-hooking guide):
//! 1. [`Streamline::load`] before the swap chain exists.
//! 2. [`Streamline::set_d3d_device`] with the native device.
//! 3. Make the swap chain from a factory passed through
//!    [`Streamline::upgrade`] (`rhi_dx12::swapchain::Options::upgrade_factory`).
//! 4. Each real frame: [`Streamline::new_frame`], markers
//!    (simulation/render-submit/present), [`Streamline::set_constants`],
//!    [`Streamline::tag`], then the swap chain's `Present`.
//! 5. Frame generation off ([`Mode::Off`]) before resizing the window.
//!
//! On Vulkan ([`Api::Vulkan`]) steps 2-3 are instead: open the Vulkan
//! instance and device through [`Streamline::loader`] (its
//! `vkGetInstanceProcAddr` adds the extensions and queues it needs and hooks
//! the swapchain), then [`Streamline::device_ready`].

use crate::sl::{self, Base};
use crate::Mode;
use std::ffi::{c_void, CStr};
use std::path::Path;

/// The graphics API Streamline is initialised for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Api {
    /// Manual hooking: the game passes the device and upgrades the DXGI
    /// factory (fixed 2x-6x and dynamic).
    D3D12,
    /// Vulkan loaded through `sl.interposer.dll` (fixed 2x-4x).
    Vulkan,
}

/// One input picture: a D3D12 resource or a Vulkan image, its state and
/// size.
#[derive(Clone, Copy)]
pub struct Input {
    /// `ID3D12Resource*` or `VkImage`.
    pub resource: *mut c_void,
    /// Vulkan: the `VkImageView` (null on D3D12).
    pub view: *mut c_void,
    /// D3D12_RESOURCE_STATES, or the VkImageLayout, it is in while
    /// Streamline reads it.
    pub state: u32,
    pub width: u32,
    pub height: u32,
    /// DXGI_FORMAT or VkFormat.
    pub format: u32,
    /// Vulkan: the VkImageUsageFlags it was made with (0 on D3D12).
    pub usage: u32,
    /// The part of it that holds the picture (empty = all).
    pub rect: [u32; 4],
}

/// What [`Streamline::tag`] takes each real frame. `None` = not valid this
/// frame (menus, movies, loading): frame generation then holds back.
#[derive(Clone, Copy, Default)]
pub struct Inputs {
    pub depth: Option<Input>,
    pub motion: Option<Input>,
    pub hudless: Option<Input>,
    pub ui: Option<Input>,
    /// Where the picture sits in the back buffer (x, y, w, h), when not
    /// all of it.
    pub backbuffer_rect: Option<[u32; 4]>,
}

/// The camera, as Streamline wants it (row-major, row vectors: `p * M`).
#[derive(Clone, Copy)]
pub struct Camera {
    pub view_to_clip: sl::Float4x4,
    pub clip_to_view: sl::Float4x4,
    pub clip_to_prev_clip: sl::Float4x4,
    pub prev_clip_to_clip: sl::Float4x4,
    pub jitter: [f32; 2],
    /// Motion vector units -> [-1, 1] screen fraction.
    pub mvec_scale: [f32; 2],
    pub pos: [f32; 3],
    pub up: [f32; 3],
    pub right: [f32; 3],
    pub fwd: [f32; 3],
    pub near: f32,
    pub far: f32,
    pub fov: f32,
    pub aspect: f32,
    pub depth_inverted: bool,
    /// History is meaningless (camera cut, level change).
    pub reset: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    /// `DLSSGStatus` bits (0 = fine).
    pub status: u32,
    pub min_size: u32,
    pub presented: u32,
    pub max_generated: u32,
    pub dynamic_supported: bool,
    pub vsync_supported: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Marker {
    SimulationStart,
    SimulationEnd,
    RenderSubmitStart,
    RenderSubmitEnd,
    PresentStart,
    PresentEnd,
}

/// A loaded, initialised Streamline (one per process).
pub struct Streamline {
    _lib: libloading::Library,
    shutdown: sl::FnShutdown,
    is_supported: sl::FnIsFeatureSupported,
    set_d3d_device: sl::FnSetD3DDevice,
    upgrade: sl::FnUpgradeInterface,
    get_feature_function: sl::FnGetFeatureFunction,
    new_frame_token: sl::FnGetNewFrameToken,
    set_tag: sl::FnSetTagForFrame,
    set_constants: sl::FnSetConstants,
    // Feature functions: only after the device is set.
    dlssg_set: Option<sl::FnDlssgSetOptions>,
    dlssg_state: Option<sl::FnDlssgGetState>,
    reflex_set: Option<sl::FnReflexSetOptions>,
    reflex_sleep: Option<sl::FnReflexSleep>,
    pcl_marker: Option<sl::FnPclSetMarker>,
    frame: *mut sl::FrameToken,
    index: u32,
    api: Api,
    /// The folder the DLLs were loaded from.
    dir: std::path::PathBuf,
    mode: Mode,
    /// Picture sizes of the last options sent.
    sizes: (u32, u32, u32, u32),
}

// SAFETY: Streamline's API is thread-safe for these calls; the game calls
// it from the render thread only.
unsafe impl Send for Streamline {}

fn check(what: &str, r: sl::Result) -> Result<(), String> {
    if r == sl::OK {
        Ok(())
    } else {
        Err(format!("Streamline {what}: {} ({r})", sl::result_name(r)))
    }
}

unsafe extern "C" fn log(ty: u32, msg: *const std::ffi::c_char) {
    if msg.is_null() {
        return;
    }
    // SAFETY: Streamline passes a NUL-terminated string valid for the call.
    let m = unsafe { CStr::from_ptr(msg) }.to_string_lossy();
    let kind = ["info", "warn", "error"]
        .get(ty as usize)
        .copied()
        .unwrap_or("?");
    // Info is very chatty; keep warnings and errors.
    if ty >= 1 {
        eprintln!("streamline {kind}: {}", m.trim_end());
    }
}

fn viewport() -> sl::ViewportHandle {
    sl::ViewportHandle {
        base: Base::new(sl::VIEWPORT_HANDLE, 1),
        value: 0,
    }
}

macro_rules! sym {
    ($lib:expr, $ty:ty, $name:literal) => {{
        // SAFETY: the symbol is a Streamline export with this C signature
        // (sl_core_api.h); the Library outlives the copied pointer
        // (`_lib` field).
        let s: libloading::Symbol<$ty> = unsafe { $lib.get(concat!($name, "\0").as_bytes()) }
            .map_err(|e| format!("sl.interposer.dll has no {}: {e}", $name))?;
        *s
    }};
}

impl Streamline {
    /// Loads `dir\sl.interposer.dll` (plugins are found next to it) and
    /// initialises it with DLSS-G, Reflex and PCL: D3D12 with manual
    /// hooking, or Vulkan through its proxies. Call before the GPU device
    /// (and, on Vulkan, the instance) is made.
    pub fn load(dir: &Path, api: Api) -> Result<Streamline, String> {
        let path = dir.join("sl.interposer.dll");
        if !path.exists() {
            return Err(format!(
                "{} not found (copy the Streamline SDK's bin\\x64 DLLs next to the exe)",
                path.display()
            ));
        }
        // SAFETY: loading NVIDIA's signed DLL; its DllMain does no more than
        // set up its own state.
        let lib = unsafe { libloading::Library::new(&path) }
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let init = sym!(lib, sl::FnInit, "slInit");
        let s = Streamline {
            shutdown: sym!(lib, sl::FnShutdown, "slShutdown"),
            is_supported: sym!(lib, sl::FnIsFeatureSupported, "slIsFeatureSupported"),
            set_d3d_device: sym!(lib, sl::FnSetD3DDevice, "slSetD3DDevice"),
            upgrade: sym!(lib, sl::FnUpgradeInterface, "slUpgradeInterface"),
            get_feature_function: sym!(lib, sl::FnGetFeatureFunction, "slGetFeatureFunction"),
            new_frame_token: sym!(lib, sl::FnGetNewFrameToken, "slGetNewFrameToken"),
            set_tag: sym!(lib, sl::FnSetTagForFrame, "slSetTagForFrame"),
            set_constants: sym!(lib, sl::FnSetConstants, "slSetConstants"),
            _lib: lib,
            dlssg_set: None,
            dlssg_state: None,
            reflex_set: None,
            reflex_sleep: None,
            pcl_marker: None,
            frame: std::ptr::null_mut(),
            index: 0,
            api,
            dir: dir.to_path_buf(),
            mode: Mode::Off,
            sizes: (0, 0, 0, 0),
        };
        let wide: Vec<u16> = dir
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain([0])
            .collect();
        let paths = [wide.as_ptr()];
        // Streamline's own log (sl.log): streamline-log\ next to the exe.
        let logs = dir.join("streamline-log");
        let _ = std::fs::create_dir_all(&logs);
        let logs_wide: Vec<u16> = logs
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain([0])
            .collect();
        let features = [sl::FEATURE_DLSS_G, sl::FEATURE_REFLEX, sl::FEATURE_PCL];
        let pref = sl::Preferences {
            base: Base::new(sl::PREFERENCES, 1),
            show_console: std::env::var_os("SOR_SL_CONSOLE").is_some(),
            log_level: if std::env::var_os("SOR_SL_VERBOSE").is_some() {
                2
            } else {
                1
            },
            paths_to_plugins: paths.as_ptr(),
            num_paths_to_plugins: 1,
            path_to_logs_and_data: logs_wide.as_ptr(),
            allocate_callback: std::ptr::null(),
            release_callback: std::ptr::null(),
            log_message_callback: Some(log),
            flags: sl::PREF_DISABLE_CL_STATE_TRACKING
                | sl::PREF_FRAME_BASED_TAGGING
                | if api == Api::D3D12 {
                    sl::PREF_USE_MANUAL_HOOKING
                } else {
                    0
                },
            features_to_load: features.as_ptr(),
            num_features_to_load: features.len() as u32,
            application_id: 0,
            engine: 0,
            engine_version: std::ptr::null(),
            project_id: c"sor-reforged".as_ptr(),
            render_api: if api == Api::D3D12 {
                sl::RENDER_API_D3D12
            } else {
                sl::RENDER_API_VULKAN
            },
        };
        // SAFETY: `pref` and everything it points to live across the call.
        check("slInit", unsafe { init(&pref, sl::SDK_VERSION) })?;
        Ok(s)
    }

    /// Tells Streamline the native D3D12 device, then fetches the feature
    /// functions (they exist only after this).
    ///
    /// # Safety
    /// `device` must be a live `ID3D12Device*`.
    pub unsafe fn set_d3d_device(&mut self, device: *mut c_void) -> Result<(), String> {
        // SAFETY: a live ID3D12Device*.
        check("slSetD3DDevice", unsafe { (self.set_d3d_device)(device) })?;
        self.fetch_features()
    }

    /// The library to load Vulkan from (`rhi_vk::Options::loader`).
    pub fn loader(&self) -> std::path::PathBuf {
        self.dir.join("sl.interposer.dll")
    }

    pub fn api(&self) -> Api {
        self.api
    }

    /// Vulkan: after the device was made through the interposer, fetches the
    /// feature functions and turns Reflex on.
    pub fn device_ready(&mut self) -> Result<(), String> {
        self.fetch_features()
    }

    fn fetch_features(&mut self) -> Result<(), String> {
        self.dlssg_set = self.feature(sl::FEATURE_DLSS_G, c"slDLSSGSetOptions");
        self.dlssg_state = self.feature(sl::FEATURE_DLSS_G, c"slDLSSGGetState");
        self.reflex_set = self.feature(sl::FEATURE_REFLEX, c"slReflexSetOptions");
        self.reflex_sleep = self.feature(sl::FEATURE_REFLEX, c"slReflexSleep");
        self.pcl_marker = self.feature(sl::FEATURE_PCL, c"slPCLSetMarker");
        if self.dlssg_set.is_none() || self.dlssg_state.is_none() {
            return Err("Streamline: DLSS-G plugin not loaded (sl.dlss_g.dll and nvngx_dlssg.dll next to the exe?)".into());
        }
        if let Some(f) = self.reflex_set {
            // Frame generation needs Reflex on.
            let o = sl::ReflexOptions {
                base: Base::new(sl::REFLEX_OPTIONS, 1),
                mode: sl::REFLEX_LOW_LATENCY,
                frame_limit_us: 0,
                use_markers_to_optimize: false,
                virtual_key: 0,
                id_thread: 0,
            };
            // SAFETY: `o` lives across the call.
            check("slReflexSetOptions", unsafe { f(&o) })?;
        }
        Ok(())
    }

    fn feature<F: Copy>(&self, f: sl::Feature, name: &CStr) -> Option<F> {
        let mut p: *mut c_void = std::ptr::null_mut();
        // SAFETY: plain query; `p` is a live out pointer.
        let r = unsafe { (self.get_feature_function)(f, name.as_ptr(), &mut p) };
        if r != sl::OK || p.is_null() {
            eprintln!(
                "streamline: {} unavailable: {}",
                name.to_string_lossy(),
                sl::result_name(r)
            );
            return None;
        }
        assert_eq!(std::mem::size_of::<F>(), std::mem::size_of::<*mut c_void>());
        // SAFETY: `F` is the function pointer type declared for `name` in
        // sl.rs (same size as a pointer, checked above).
        Some(unsafe { std::mem::transmute_copy::<*mut c_void, F>(&p) })
    }

    /// Whether DLSS-G runs on the adapter with this LUID (8 bytes).
    pub fn supported(&self, luid: &[u8; 8]) -> Result<(), String> {
        let info = sl::AdapterInfo {
            base: Base::new(sl::ADAPTER_INFO, 1),
            device_luid: luid.as_ptr(),
            device_luid_size: 8,
            vk_physical_device: std::ptr::null_mut(),
        };
        // SAFETY: `info` and the LUID live across the call.
        check("DLSS-G support", unsafe {
            (self.is_supported)(sl::FEATURE_DLSS_G, &info)
        })
    }

    /// Swaps a native DXGI factory (or device) for Streamline's proxy, in
    /// place. False (and the pointer unchanged) if it refused.
    ///
    /// # Safety
    /// `iface` must point at a live COM interface pointer we own one
    /// reference to.
    pub unsafe fn upgrade(&self, iface: *mut *mut c_void) -> bool {
        // SAFETY: `iface` points at a live COM interface pointer; on
        // success Streamline replaces it with a proxy that holds the
        // reference.
        let r = unsafe { (self.upgrade)(iface) };
        if r != sl::OK {
            eprintln!("streamline: slUpgradeInterface: {}", sl::result_name(r));
        }
        r == sl::OK
    }

    /// Starts a real frame (all markers, tags and constants until the next
    /// call belong to it). Waits in Reflex's sleep first when on.
    pub fn new_frame(&mut self) -> Result<(), String> {
        self.index = self.index.wrapping_add(1);
        let mut t: *mut sl::FrameToken = std::ptr::null_mut();
        // SAFETY: live out pointer and index.
        check("slGetNewFrameToken", unsafe {
            (self.new_frame_token)(&mut t, &self.index)
        })?;
        self.frame = t;
        if let (Some(sleep), true) = (self.reflex_sleep, self.mode.on()) {
            // SAFETY: a token Streamline just gave us.
            let _ = unsafe { sleep(t) };
        }
        Ok(())
    }

    pub fn marker(&self, m: Marker) {
        let (Some(f), false) = (self.pcl_marker, self.frame.is_null()) else {
            return;
        };
        let id = match m {
            Marker::SimulationStart => sl::PCL_SIMULATION_START,
            Marker::SimulationEnd => sl::PCL_SIMULATION_END,
            Marker::RenderSubmitStart => sl::PCL_RENDER_SUBMIT_START,
            Marker::RenderSubmitEnd => sl::PCL_RENDER_SUBMIT_END,
            Marker::PresentStart => sl::PCL_PRESENT_START,
            Marker::PresentEnd => sl::PCL_PRESENT_END,
        };
        // SAFETY: live token from `new_frame`.
        let _ = unsafe { f(id, self.frame) };
    }

    /// The camera for this frame (once per frame).
    pub fn set_constants(&self, c: &Camera) -> Result<(), String> {
        if self.frame.is_null() {
            return Err("Streamline: set_constants before new_frame".into());
        }
        let b = |v: bool| if v { sl::TRUE } else { sl::FALSE };
        let k = sl::Constants {
            base: Base::new(sl::CONSTANTS, 2),
            camera_view_to_clip: c.view_to_clip,
            clip_to_camera_view: c.clip_to_view,
            clip_to_lens_clip: IDENTITY,
            clip_to_prev_clip: c.clip_to_prev_clip,
            prev_clip_to_clip: c.prev_clip_to_clip,
            jitter_offset: c.jitter,
            mvec_scale: c.mvec_scale,
            camera_pinhole_offset: [0.0, 0.0],
            camera_pos: c.pos,
            camera_up: c.up,
            camera_right: c.right,
            camera_fwd: c.fwd,
            camera_near: c.near,
            camera_far: c.far,
            camera_fov: c.fov,
            camera_aspect_ratio: c.aspect,
            motion_vectors_invalid_value: sl::INVALID_FLOAT,
            depth_inverted: b(c.depth_inverted),
            camera_motion_included: sl::TRUE,
            motion_vectors_3d: sl::FALSE,
            reset: b(c.reset),
            orthographic_projection: sl::FALSE,
            motion_vectors_dilated: sl::FALSE,
            motion_vectors_jittered: sl::FALSE,
            min_relative_linear_depth_object_separation: 40.0,
        };
        let vp = viewport();
        // SAFETY: all pointers live across the call.
        check("slSetConstants", unsafe {
            (self.set_constants)(&k, self.frame, &vp)
        })
    }

    /// Tags this frame's inputs (valid until the swap chain's Present).
    pub fn tag(&mut self, inputs: &Inputs) -> Result<(), String> {
        if self.frame.is_null() {
            return Err("Streamline: tag before new_frame".into());
        }
        let list = [
            (sl::BUF_DEPTH, inputs.depth),
            (sl::BUF_MOTION_VECTORS, inputs.motion),
            (sl::BUF_HUDLESS_COLOR, inputs.hudless),
            (sl::BUF_UI_COLOR_AND_ALPHA, inputs.ui),
        ];
        let mut res: Vec<sl::Resource> = list
            .iter()
            .map(|(_, i)| sl::Resource {
                base: Base::new(sl::RESOURCE, 1),
                ty: sl::RES_TEX2D,
                native: i.map_or(std::ptr::null_mut(), |i| i.resource),
                memory: std::ptr::null_mut(),
                view: i.map_or(std::ptr::null_mut(), |i| i.view),
                state: i.map_or(u32::MAX, |i| i.state),
                width: i.map_or(0, |i| i.width),
                height: i.map_or(0, |i| i.height),
                native_format: i.map_or(0, |i| i.format),
                mip_levels: 1,
                array_layers: 1,
                gpu_virtual_address: 0,
                flags: 0,
                usage: i.map_or(0, |i| i.usage),
                internal_flags: 0,
                reserved: 0,
            })
            .collect();
        let rect = |r: [u32; 4]| sl::Extent {
            left: r[0],
            top: r[1],
            width: r[2],
            height: r[3],
        };
        let mut tags: Vec<sl::ResourceTag> = list
            .iter()
            .zip(res.iter_mut())
            .map(|((ty, i), r)| sl::ResourceTag {
                base: Base::new(sl::RESOURCE_TAG, 1),
                // A null resource clears the tag (input invalid this frame).
                resource: if i.is_some() {
                    r as *mut sl::Resource
                } else {
                    std::ptr::null_mut()
                },
                ty: *ty,
                lifecycle: sl::LIFE_VALID_UNTIL_PRESENT,
                extent: i.map_or(sl::Extent::default(), |i| rect(i.rect)),
            })
            .collect();
        // The back buffer itself is Streamline's (null resource); the tag
        // only says which part of it the picture covers.
        if let Some(r) = inputs.backbuffer_rect {
            tags.push(sl::ResourceTag {
                base: Base::new(sl::RESOURCE_TAG, 1),
                resource: std::ptr::null_mut(),
                ty: sl::BUF_BACKBUFFER,
                lifecycle: sl::LIFE_VALID_UNTIL_PRESENT,
                extent: rect(r),
            });
        }
        let vp = viewport();
        // SAFETY: `tags` and the resources they point at live across the
        // call; Streamline copies them (lifecycle ValidUntilPresent keeps a
        // reference to the GPU resources, not to these structs).
        check("slSetTagForFrame", unsafe {
            (self.set_tag)(
                self.frame,
                &vp,
                tags.as_ptr(),
                tags.len() as u32,
                std::ptr::null_mut(),
            )
        })
    }

    /// Frame generation on/off/how many. `size` = back buffer size;
    /// `target_fps` for dynamic (0 = the monitor's refresh rate).
    pub fn set_mode(
        &mut self,
        mode: Mode,
        size: (u32, u32),
        target_fps: f32,
    ) -> Result<(), String> {
        let Some(f) = self.dlssg_set else {
            return Err("Streamline: DLSS-G not ready".into());
        };
        let o = sl::DlssgOptions {
            base: Base::new(sl::DLSSG_OPTIONS, 5),
            mode: match mode {
                Mode::Off => sl::DLSSG_OFF,
                Mode::Times(_) => sl::DLSSG_ON,
                Mode::Dynamic => sl::DLSSG_DYNAMIC,
            },
            num_frames_to_generate: mode.generated().max(1),
            flags: 0,
            dynamic_res_width: 0,
            dynamic_res_height: 0,
            num_back_buffers: 3,
            mvec_depth_width: size.0,
            mvec_depth_height: size.1,
            color_width: size.0,
            color_height: size.1,
            color_buffer_format: 0,
            mvec_buffer_format: 0,
            depth_buffer_format: 0,
            hud_less_buffer_format: 0,
            ui_buffer_format: 0,
            on_error_callback: std::ptr::null(),
            b_reserved15: sl::INVALID,
            queue_parallelism_mode: 0,
            enable_user_interface_recomposition: sl::FALSE,
            dynamic_target_frame_rate: target_fps,
        };
        let vp = viewport();
        // SAFETY: `o` lives across the call.
        check("slDLSSGSetOptions", unsafe { f(&vp, &o) })?;
        self.mode = mode;
        self.sizes = (size.0, size.1, size.0, size.1);
        Ok(())
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn state(&self) -> Option<State> {
        let f = self.dlssg_state?;
        let mut s = sl::DlssgState {
            base: Base::new(sl::DLSSG_STATE, 4),
            estimated_vram_usage_in_bytes: 0,
            status: 0,
            min_width_or_height: 0,
            num_frames_actually_presented: 0,
            num_frames_to_generate_max: 0,
            b_reserved4: 0,
            b_is_vsync_support_available: 0,
            inputs_processing_completion_fence: std::ptr::null_mut(),
            last_present_inputs_processing_completion_fence_value: 0,
            b_is_dynamic_mfg_supported: 0,
        };
        let vp = viewport();
        // SAFETY: live out struct; no options (cheapest query).
        if unsafe { f(&vp, &mut s, std::ptr::null()) } != sl::OK {
            return None;
        }
        Some(State {
            status: s.status,
            min_size: s.min_width_or_height,
            presented: s.num_frames_actually_presented,
            max_generated: s.num_frames_to_generate_max,
            dynamic_supported: s.b_is_dynamic_mfg_supported == sl::TRUE,
            vsync_supported: s.b_is_vsync_support_available == sl::TRUE,
        })
    }
}

impl Drop for Streamline {
    fn drop(&mut self) {
        // SAFETY: called once, before the library unloads (fields drop
        // after this).
        let _ = unsafe { (self.shutdown)() };
    }
}

const IDENTITY: sl::Float4x4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];
