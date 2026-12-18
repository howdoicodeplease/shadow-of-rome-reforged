//! OpenXR for the PC renderer (Vulkan; `reforged` vr.rs drives it).
//!
//! Order of things, as OpenXR's `XR_KHR_vulkan_enable` wants it:
//!
//! 1. [`XrSetup::new`]: load the OpenXR loader, make the instance, find the
//!    headset, read the Vulkan extensions the runtime needs.
//! 2. The game opens its Vulkan device with those extensions on the GPU the
//!    runtime names ([`XrSetup::pick_device`] for `rhi_vk::Options`).
//! 3. [`Session::new`] on that device: a session, a play space, one image
//!    chain per eye and one for the flat panel (HUD, or the whole picture
//!    on menus and movies).
//! 4. Per headset frame: [`Session::poll`], [`Session::begin_frame`] (waits
//!    for the headset's moment, returns where the eyes will be),
//!    [`Session::acquire`], draw, [`Session::end_frame`].
//!
//! OpenXR may use the Vulkan queue inside begin/end frame and image
//! acquire/release: those calls hold the context's `queue_lock`, as every
//! submit of ours does.

mod hands;
pub use hands::{Hand, Hands};
use std::ffi::CStr;
use std::sync::Arc;

use openxr as xr;
use rhi_vk::ash::vk::{self, Handle};

const VIEW: xr::ViewConfigurationType = xr::ViewConfigurationType::PRIMARY_STEREO;

/// Panel image size (16:9).
pub const PANEL_SIZE: (u32, u32) = (1920, 1080);

fn err(what: &str) -> impl Fn(xr::sys::Result) -> String + '_ {
    move |e| format!("OpenXR {what}: {e}")
}

/// The instance and headset, before the Vulkan device exists.
pub struct XrSetup {
    _entry: xr::Entry,
    instance: xr::Instance,
    system: xr::SystemId,
    /// The runtime (e.g. "SteamVR/OpenXR") and the headset's name.
    pub runtime: String,
    pub system_name: String,
    /// Vulkan extensions the runtime needs on the instance and the device.
    pub instance_extensions: Vec<&'static CStr>,
    pub device_extensions: Vec<&'static CStr>,
    /// Vulkan versions the runtime takes (major.minor packed as OpenXR's).
    pub vulkan_min: (u16, u16),
    /// The runtime gives the eyes' gaze (XR_EXT_eye_gaze_interaction).
    pub eye_gaze: bool,
}

/// The headset tracks the eyes (`XrSystemEyeGazeInteractionPropertiesEXT`).
fn supports_eye_gaze(instance: &xr::Instance, system: xr::SystemId) -> bool {
    // SAFETY: plain property query with the eye-gaze struct chained, both
    // zero-initialised with their types set; the instance is live.
    unsafe {
        let mut eye = xr::sys::SystemEyeGazeInteractionPropertiesEXT {
            ty: xr::sys::SystemEyeGazeInteractionPropertiesEXT::TYPE,
            ..std::mem::zeroed()
        };
        let mut p = xr::sys::SystemProperties { ty: xr::sys::SystemProperties::TYPE, ..std::mem::zeroed() };
        p.next = &mut eye as *mut _ as *mut _;
        let r = (instance.fp().get_system_properties)(instance.as_raw(), system, &mut p);
        r == xr::sys::Result::SUCCESS && eye.supports_eye_gaze_interaction.into()
    }
}

/// A VR runtime is running now (SteamVR, Oculus, Virtual Desktop, WMR
/// portal, Monado, ALVR): its name. Looked up by process, so nothing is
/// started (making an OpenXR instance would launch SteamVR).
pub fn runtime_running() -> Option<&'static str> {
    const NAMES: [(&str, &str); 7] = [
        ("vrserver", "SteamVR"),
        ("vrcompositor", "SteamVR"),
        ("ovrserver_x64", "Oculus"),
        ("virtualdesktop.streamer", "Virtual Desktop"),
        ("mixedrealityportal", "Windows Mixed Reality"),
        ("monado-service", "Monado"),
        ("alvr_dashboard", "ALVR"),
    ];
    let found = |list: &str| {
        let l = list.to_ascii_lowercase();
        NAMES.iter().find(|(p, _)| l.contains(p)).map(|(_, n)| *n)
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new("tasklist").args(["/fo", "csv", "/nh"]).creation_flags(CREATE_NO_WINDOW).output().ok()?;
        found(&String::from_utf8_lossy(&out.stdout))
    }
    #[cfg(not(windows))]
    {
        let mut all = String::new();
        for d in std::fs::read_dir("/proc").ok()?.flatten() {
            if let Ok(c) = std::fs::read_to_string(d.path().join("comm")) {
                all.push_str(&c);
            }
        }
        found(&all)
    }
}

fn load_entry() -> Result<xr::Entry, String> {
    // Next to the exe first (Windows ships openxr_loader.dll there), then
    // the system's search path.
    let names: &[&str] = if cfg!(windows) { &["openxr_loader.dll"] } else { &["libopenxr_loader.so.1", "libopenxr_loader.so"] };
    let mut tried = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        for n in names {
            for d in [dir.clone(), dir.join("vr")] {
                let p = d.join(n);
                if p.exists() {
                    // SAFETY: loads the OpenXR loader library shipped with
                    // the game; it conforms to the OpenXR specification.
                    match unsafe { xr::Entry::load_from(&p, &()) } {
                        Ok(e) => return Ok(e),
                        Err(e) => tried.push(format!("{}: {e}", p.display())),
                    }
                }
            }
        }
    }
    for n in names {
        // SAFETY: as above, the system's OpenXR loader.
        match unsafe { xr::Entry::load_from(std::path::Path::new(n), &()) } {
            Ok(e) => return Ok(e),
            Err(e) => tried.push(format!("{n}: {e}")),
        }
    }
    Err(format!("no OpenXR loader ({})", tried.join("; ")))
}

fn leak_names(list: &str) -> Vec<&'static CStr> {
    list.split_whitespace()
        .filter_map(|n| std::ffi::CString::new(n).ok())
        .map(|c| &*Box::leak(c.into_boxed_c_str()))
        .collect()
}

impl XrSetup {
    /// Loads OpenXR and finds the headset. Fails (with why) when there is
    /// no loader, no runtime, no Vulkan support or no headset connected.
    pub fn new() -> Result<XrSetup, String> {
        let entry = load_entry()?;
        let available = entry.enumerate_extensions().map_err(err("extensions"))?;
        if !available.khr_vulkan_enable {
            return Err("the OpenXR runtime has no Vulkan support (XR_KHR_vulkan_enable)".into());
        }
        let mut exts = xr::ExtensionSet::default();
        exts.khr_vulkan_enable = true;
        // Eye tracking (where the headset has it and the runtime offers
        // it): the gaze for foveated rendering.
        exts.ext_eye_gaze_interaction = available.ext_eye_gaze_interaction;
        let instance = entry
            .create_instance(
                &xr::ApplicationInfo {
                    application_name: "Shadow of Rome Reforged",
                    application_version: 1,
                    engine_name: "sor-native",
                    engine_version: 1,
                    api_version: xr::Version::new(1, 0, 0),
                },
                &exts,
                &[],
                &(),
            )
            .map_err(err("create instance"))?;
        let props = instance.properties().map_err(err("instance properties"))?;
        let system = instance
            .system(xr::FormFactor::HEAD_MOUNTED_DISPLAY)
            .map_err(|e| format!("no headset found ({e}): is it on and is SteamVR running?"))?;
        let sp = instance.system_properties(system).map_err(err("system properties"))?;
        let eye_gaze = available.ext_eye_gaze_interaction && supports_eye_gaze(&instance, system);
        // Must be asked before a session is made.
        let req = instance.graphics_requirements::<xr::Vulkan>(system).map_err(err("Vulkan requirements"))?;
        let ie = instance.vulkan_legacy_instance_extensions(system).map_err(err("Vulkan instance extensions"))?;
        let de = instance.vulkan_legacy_device_extensions(system).map_err(err("Vulkan device extensions"))?;
        Ok(XrSetup {
            _entry: entry,
            instance,
            system,
            runtime: format!("{} {}", props.runtime_name, props.runtime_version),
            system_name: sp.system_name,
            instance_extensions: leak_names(&ie),
            device_extensions: leak_names(&de),
            vulkan_min: (req.min_api_version_supported.major(), req.min_api_version_supported.minor()),
            eye_gaze,
        })
    }

    /// The GPU picker for `rhi_vk::Options::pick_device`: the GPU the
    /// runtime drives the headset with.
    pub fn pick_device(&self) -> rhi_vk::PickDevice {
        let instance = self.instance.clone();
        let system = self.system;
        rhi_vk::PickDevice(Arc::new(move |vk_instance: &rhi_vk::ash::Instance| {
            let raw = vk_instance.handle().as_raw() as usize as xr::sys::platform::VkInstance;
            // SAFETY: `raw` is the live Vulkan instance being set up, made
            // with the runtime's instance extensions (khr_vulkan_enable).
            match unsafe { instance.vulkan_graphics_device(system, raw) } {
                Ok(pd) => Some(vk::PhysicalDevice::from_raw(pd as usize as u64)),
                Err(e) => {
                    log::warn!("sor-vr: runtime named no GPU: {e}");
                    None
                }
            }
        }))
    }
}

/// One image chain.
pub struct Chain {
    handle: xr::Swapchain<xr::Vulkan>,
    images: Vec<vk::Image>,
    pub width: u32,
    pub height: u32,
    pub format: vk::Format,
}

/// One eye of a frame: pose in the play space and field of view (as
/// `sor_render::VrEye` wants them).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub orientation: [f32; 4],
    pub position: [f32; 3],
    pub fov: [f32; 4],
}

/// A headset frame in progress.
pub struct Frame {
    time: xr::Time,
    views: Vec<xr::View>,
    /// Draw this frame (false: the runtime does not show it; end it with
    /// nothing).
    pub should_render: bool,
    pub eyes: [Eye; 2],
    /// The headset's frame period.
    pub period_ns: i64,
}

/// The images of a frame, acquired (in `COLOR_ATTACHMENT_OPTIMAL`).
#[derive(Clone, Copy, Debug)]
pub struct Images {
    pub eyes: [vk::Image; 2],
    pub panel: vk::Image,
}

/// What a frame shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// Both eyes, and the HUD panel over them if `hud`.
    Stereo { hud: bool },
    /// The panel alone, as a big screen (menus, movies).
    Screen,
    Nothing,
}

/// What `poll` found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The session is not running yet (headset not worn, SteamVR loading).
    Idle,
    Running,
    /// The runtime ended the session (SteamVR closed): stop VR.
    Exit,
}

pub struct Session {
    ctx: Arc<rhi_vk::Context>,
    instance: xr::Instance,
    system: xr::SystemId,
    session: xr::Session<xr::Vulkan>,
    waiter: xr::FrameWaiter,
    stream: xr::FrameStream<xr::Vulkan>,
    /// The play space (LOCAL, recentred) and the head (VIEW).
    space: xr::Space,
    local: xr::Space,
    head: xr::Space,
    eyes: [Chain; 2],
    panel: Chain,
    blend: xr::EnvironmentBlendMode,
    events: xr::EventDataBuffer,
    running: bool,
    recenter: bool,
    acquired: bool,
    /// Motion controllers (`None` when the runtime refused the actions).
    actions: Option<hands::Actions>,
    /// Panel distance and width in metres, in HUD and screen use.
    pub hud_place: (f32, f32),
    pub screen_place: (f32, f32),
    pub state: String,
}

// The session moves once onto the VR thread and is only used there; the
// event buffer's raw pointer is what keeps it from being Send.
unsafe impl Send for Session {}

fn pick_format(offered: &[i64]) -> Option<vk::Format> {
    // sRGB first: the renderer's picture is gamma encoded, and an sRGB
    // image tells the compositor so.
    [vk::Format::R8G8B8A8_SRGB, vk::Format::B8G8R8A8_SRGB, vk::Format::R8G8B8A8_UNORM, vk::Format::B8G8R8A8_UNORM]
        .into_iter()
        .find(|f| offered.contains(&(f.as_raw() as i64)))
}

impl Session {
    /// Starts a session on `ctx` (opened with `setup`'s extensions and
    /// GPU, on its one queue).
    pub fn new(setup: XrSetup, ctx: Arc<rhi_vk::Context>) -> Result<Session, String> {
        let XrSetup { instance, system, eye_gaze, .. } = setup;
        // SAFETY: the handles are the live instance, GPU and device of
        // `ctx`, made with the runtime's extensions on the GPU it named;
        // `ctx` outlives the session (held here, dropped after it).
        let (session, waiter, stream) = unsafe {
            instance.create_session::<xr::Vulkan>(
                system,
                &xr::vulkan::SessionCreateInfo {
                    instance: ctx.instance.handle().as_raw() as usize as _,
                    physical_device: ctx.physical.as_raw() as usize as _,
                    device: ctx.device.handle().as_raw() as usize as _,
                    queue_family_index: ctx.queue_family,
                    queue_index: 0,
                },
            )
        }
        .map_err(err("create session"))?;
        let local = session.create_reference_space(xr::ReferenceSpaceType::LOCAL, xr::Posef::IDENTITY).map_err(err("play space"))?;
        let space = session.create_reference_space(xr::ReferenceSpaceType::LOCAL, xr::Posef::IDENTITY).map_err(err("play space"))?;
        let head = session.create_reference_space(xr::ReferenceSpaceType::VIEW, xr::Posef::IDENTITY).map_err(err("head space"))?;
        let views = instance.enumerate_view_configuration_views(system, VIEW).map_err(err("views"))?;
        if views.len() != 2 {
            return Err(format!("OpenXR: {} views, expected 2", views.len()));
        }
        let offered: Vec<i64> = session.enumerate_swapchain_formats().map_err(err("formats"))?.into_iter().map(|f| f as i64).collect();
        let format = pick_format(&offered).ok_or_else(|| format!("OpenXR: no 8-bit colour image format offered ({offered:?})"))?;
        let chain = |w: u32, h: u32| -> Result<Chain, String> {
            let handle = session
                .create_swapchain(&xr::SwapchainCreateInfo {
                    create_flags: xr::SwapchainCreateFlags::EMPTY,
                    usage_flags: xr::SwapchainUsageFlags::COLOR_ATTACHMENT | xr::SwapchainUsageFlags::SAMPLED,
                    format: format.as_raw() as _,
                    sample_count: 1,
                    width: w,
                    height: h,
                    face_count: 1,
                    array_size: 1,
                    mip_count: 1,
                })
                .map_err(err("image chain"))?;
            let images = handle.enumerate_images().map_err(err("chain images"))?.into_iter().map(|i| vk::Image::from_raw(i as u64)).collect();
            Ok(Chain { handle, images, width: w, height: h, format })
        };
        let size = |v: &xr::ViewConfigurationView| (v.recommended_image_rect_width.max(16), v.recommended_image_rect_height.max(16));
        let (lw, lh) = size(&views[0]);
        let (rw, rh) = size(&views[1]);
        let eyes = [chain(lw, lh)?, chain(rw, rh)?];
        let panel = chain(PANEL_SIZE.0, PANEL_SIZE.1)?;
        let blend = instance
            .enumerate_environment_blend_modes(system, VIEW)
            .map_err(err("blend modes"))?
            .first()
            .copied()
            .unwrap_or(xr::EnvironmentBlendMode::OPAQUE);
        let actions = match hands::Actions::new(&instance, &session, eye_gaze) {
            Ok(a) => Some(a),
            Err(e) => {
                log::warn!("sor-vr: no motion controllers: {e}");
                None
            }
        };
        log::info!("sor-vr: session on {:?}, eyes {lw}x{lh} / {rw}x{rh}, format {format:?}", ctx.info.name);
        Ok(Session {
            ctx,
            instance,
            system,
            session,
            waiter,
            stream,
            space,
            local,
            head,
            eyes,
            panel,
            blend,
            events: xr::EventDataBuffer::new(),
            running: false,
            recenter: true,
            acquired: false,
            actions,
            hud_place: (1.3, 1.6),
            screen_place: (2.6, 3.6),
            state: "idle".into(),
        })
    }

    /// Eye image sizes and the images' format.
    pub fn eye_chains(&self) -> [(u32, u32); 2] {
        [(self.eyes[0].width, self.eyes[0].height), (self.eyes[1].width, self.eyes[1].height)]
    }
    pub fn format(&self) -> vk::Format {
        self.panel.format
    }

    /// The headset's name, as the runtime reports it.
    pub fn system_name(&self) -> String {
        self.instance.system_properties(self.system).map(|p| p.system_name).unwrap_or_default()
    }

    /// Recentre (the play space's forward and origin become the head's
    /// now) at the next frame.
    pub fn recenter(&mut self) {
        self.recenter = true;
    }

    /// Handles the runtime's events: starts and stops the session.
    pub fn poll(&mut self) -> Status {
        loop {
            let ev = match self.instance.poll_event(&mut self.events) {
                Ok(Some(e)) => e,
                Ok(None) => break,
                Err(e) => {
                    log::warn!("sor-vr: events: {e}");
                    break;
                }
            };
            use xr::Event::*;
            match ev {
                SessionStateChanged(e) => {
                    self.state = format!("{:?}", e.state()).to_lowercase();
                    log::info!("sor-vr: session {}", self.state);
                    match e.state() {
                        xr::SessionState::READY => match self.session.begin(VIEW) {
                            Ok(_) => self.running = true,
                            Err(e) => log::warn!("sor-vr: begin session: {e}"),
                        },
                        xr::SessionState::STOPPING => {
                            let _ = self.session.end();
                            self.running = false;
                        }
                        xr::SessionState::EXITING | xr::SessionState::LOSS_PENDING => return Status::Exit,
                        _ => {}
                    }
                }
                InstanceLossPending(_) => return Status::Exit,
                _ => {}
            }
        }
        if self.running {
            Status::Running
        } else {
            Status::Idle
        }
    }

    /// Waits for the headset's next frame and begins it. `None` when the
    /// session is not running.
    pub fn begin_frame(&mut self) -> Result<Option<Frame>, String> {
        if !self.running {
            return Ok(None);
        }
        let fs = self.waiter.wait().map_err(err("wait frame"))?;
        {
            let _q = self.ctx.queue_lock.lock().unwrap_or_else(|e| e.into_inner());
            self.stream.begin().map_err(err("begin frame"))?;
        }
        if self.recenter {
            self.do_recenter(fs.predicted_display_time);
        }
        let (_, views) = self.session.locate_views(VIEW, fs.predicted_display_time, &self.space).map_err(err("locate eyes"))?;
        let eye = |v: &xr::View| Eye {
            orientation: [v.pose.orientation.x, v.pose.orientation.y, v.pose.orientation.z, v.pose.orientation.w],
            position: [v.pose.position.x, v.pose.position.y, v.pose.position.z],
            fov: [v.fov.angle_left, v.fov.angle_right, v.fov.angle_up, v.fov.angle_down],
        };
        let eyes = [eye(&views[0]), eye(&views[1])];
        Ok(Some(Frame { time: fs.predicted_display_time, views, should_render: fs.should_render, eyes, period_ns: fs.predicted_display_period.as_nanos() }))
    }

    /// The controllers and head at this frame's display time.
    pub fn hands(&self, frame: &Frame) -> Hands {
        match &self.actions {
            Some(a) => a.read(&self.session, &self.space, &self.head, frame.time).unwrap_or_else(|e| {
                log::debug!("sor-vr: {e}");
                Hands::default()
            }),
            None => Hands::default(),
        }
    }

    /// Vibrates a controller (0 left, 1 right).
    pub fn buzz(&self, hand: usize, amplitude: f32, seconds: f32) {
        if let Some(a) = &self.actions {
            a.buzz(&self.session, hand, amplitude, seconds);
        }
    }

    fn do_recenter(&mut self, t: xr::Time) {
        let Ok(loc) = self.head.locate(&self.local, t) else { return };
        let ok = xr::SpaceLocationFlags::ORIENTATION_VALID | xr::SpaceLocationFlags::POSITION_VALID;
        if !loc.location_flags.contains(ok) {
            return;
        }
        // Heading only: the floor stays level.
        let q = loc.pose.orientation;
        let yaw = (2.0 * (q.w * q.y + q.x * q.z)).atan2(1.0 - 2.0 * (q.y * q.y + q.x * q.x));
        let pose = xr::Posef {
            orientation: xr::Quaternionf { x: 0.0, y: (yaw / 2.0).sin(), z: 0.0, w: (yaw / 2.0).cos() },
            position: loc.pose.position,
        };
        match self.session.create_reference_space(xr::ReferenceSpaceType::LOCAL, pose) {
            Ok(s) => {
                self.space = s;
                self.recenter = false;
                log::info!("sor-vr: recentred (yaw {:.1} deg)", yaw.to_degrees());
            }
            Err(e) => log::warn!("sor-vr: recentre: {e}"),
        }
    }

    /// Acquires this frame's images (waits until the compositor is done
    /// with them).
    pub fn acquire(&mut self) -> Result<Images, String> {
        let mut got = [vk::Image::null(); 3];
        let [e0, e1] = &mut self.eyes;
        for (i, c) in [e0, e1, &mut self.panel].into_iter().enumerate() {
            let idx = {
                let _q = self.ctx.queue_lock.lock().unwrap_or_else(|e| e.into_inner());
                c.handle.acquire_image().map_err(err("acquire image"))?
            };
            c.handle.wait_image(xr::Duration::INFINITE).map_err(err("wait image"))?;
            got[i] = c.images[idx as usize];
        }
        self.acquired = true;
        Ok(Images { eyes: [got[0], got[1]], panel: got[2] })
    }

    /// Ends the frame (releasing its images first): the eyes as drawn, the
    /// panel as HUD or screen.
    pub fn end_frame(&mut self, frame: &Frame, show: Show) -> Result<(), String> {
        let _q = self.ctx.queue_lock.lock().unwrap_or_else(|e| e.into_inner());
        if std::mem::take(&mut self.acquired) {
            let [e0, e1] = &mut self.eyes;
            for c in [e0, e1, &mut self.panel] {
                c.handle.release_image().map_err(err("release image"))?;
            }
        }
        let show = if frame.should_render { show } else { Show::Nothing };
        let rect = |c: &Chain| xr::Rect2Di { offset: xr::Offset2Di { x: 0, y: 0 }, extent: xr::Extent2Di { width: c.width as i32, height: c.height as i32 } };
        let pviews = [
            xr::CompositionLayerProjectionView::new()
                .pose(frame.views[0].pose)
                .fov(frame.views[0].fov)
                .sub_image(xr::SwapchainSubImage::new().swapchain(&self.eyes[0].handle).image_array_index(0).image_rect(rect(&self.eyes[0]))),
            xr::CompositionLayerProjectionView::new()
                .pose(frame.views[1].pose)
                .fov(frame.views[1].fov)
                .sub_image(xr::SwapchainSubImage::new().swapchain(&self.eyes[1].handle).image_array_index(0).image_rect(rect(&self.eyes[1]))),
        ];
        let projection = xr::CompositionLayerProjection::new().space(&self.space).views(&pviews);
        let (dist, width) = if show == Show::Screen { self.screen_place } else { self.hud_place };
        let aspect = self.panel.height as f32 / self.panel.width as f32;
        let quad = xr::CompositionLayerQuad::new()
            .space(&self.space)
            .layer_flags(xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA)
            .eye_visibility(xr::EyeVisibility::BOTH)
            .sub_image(xr::SwapchainSubImage::new().swapchain(&self.panel.handle).image_array_index(0).image_rect(rect(&self.panel)))
            .pose(xr::Posef { orientation: xr::Quaternionf::IDENTITY, position: xr::Vector3f { x: 0.0, y: 0.0, z: -dist } })
            .size(xr::Extent2Df { width, height: width * aspect });
        let layers: Vec<&xr::CompositionLayerBase<xr::Vulkan>> = match show {
            Show::Stereo { hud: true } => vec![&projection, &quad],
            Show::Stereo { hud: false } => vec![&projection],
            Show::Screen => vec![&quad],
            Show::Nothing => Vec::new(),
        };
        self.stream.end(frame.time, self.blend, &layers).map_err(err("end frame"))
    }

    /// Asks the runtime to end the session (the loop then sees `Exit`).
    pub fn request_exit(&mut self) {
        let _ = self.session.request_exit();
    }
}
