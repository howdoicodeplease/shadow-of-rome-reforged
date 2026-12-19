//! DLSS frame generation in the game window (F1 > Display > "Frame
//! generation", `display.ini` `frame_generation`): NVIDIA Streamline on the
//! Vulkan device, fixed 2x-4x.
//!
//! Streamline is loaded before the device is opened (the device comes from
//! `sl.interposer.dll`, which hooks the swapchain's present). Each real game
//! picture is presented once, with its depth, motion vectors, HUD-less
//! picture, HUD layer and camera tagged (the renderer leaves them in
//! [`sor_render::FgSlot`]); every present then shows that picture plus the
//! generated ones. While a PC menu, the title or a movie is up (no 3D), the
//! tags are cleared and frames go out as they are.
//!
//! Known limits: the app's own overlays drawn on the swapchain (F7
//! performance overlay, lock-on marker, co-op bar) are not in the HUD tag,
//! so generated frames lack them (they flicker at high multipliers).

use sor_framegen::Mode;
use sor_render::FgSlot;

pub(crate) struct FrameGen {
    #[cfg(all(windows, feature = "dlssg"))]
    sl: sor_framegen::Streamline,
    #[cfg_attr(not(all(windows, feature = "dlssg")), allow(dead_code))]
    mode: Mode,
    slot: Option<FgSlot>,
    /// The picture last presented with tags (a Vulkan image handle).
    last: u64,
    /// Back buffer size frame generation was set up for.
    size: (u32, u32),
    /// Device ready and the mode set.
    pub active: bool,
}

/// Why frame generation is off this run, for the log and the toast.
pub(crate) type Why = String;

impl FrameGen {
    /// Before the GPU device is opened: loads Streamline from the exe's
    /// folder when `mode` is on and this build has frame generation.
    pub fn load(mode: Mode) -> Result<Option<FrameGen>, Why> {
        if !mode.on() {
            return Ok(None);
        }
        if !sor_framegen::BUILT {
            return Err(
                "frame generation is not in this build (needs the Streamline SDK when building)"
                    .into(),
            );
        }
        Self::load_built(mode).map(Some)
    }

    #[cfg(all(windows, feature = "dlssg"))]
    fn load_built(mode: Mode) -> Result<FrameGen, Why> {
        let dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .ok_or("no exe folder")?;
        let sl = sor_framegen::Streamline::load(&dir, sor_framegen::Api::Vulkan)?;
        // Vulkan: fixed multipliers up to 4x only (NVIDIA's limit).
        let mode = match mode {
            Mode::Times(n) => Mode::Times(n.min(4)),
            _ => Mode::Times(4),
        };
        Ok(FrameGen {
            sl,
            mode,
            slot: None,
            last: 0,
            size: (0, 0),
            active: false,
        })
    }

    #[cfg(not(all(windows, feature = "dlssg")))]
    fn load_built(_mode: Mode) -> Result<FrameGen, Why> {
        Err("frame generation is not in this build".into())
    }

    /// The Vulkan loader to open the device with (`sor_gpu::Options::loader`).
    pub fn loader(&self) -> Option<std::path::PathBuf> {
        #[cfg(all(windows, feature = "dlssg"))]
        return Some(self.sl.loader());
        #[cfg(not(all(windows, feature = "dlssg")))]
        None
    }

    /// After the device and swapchain exist: DLSS-G and Reflex on.
    pub fn device_ready(&mut self, slot: FgSlot, size: (u32, u32)) -> Result<(), Why> {
        self.slot = Some(slot);
        #[cfg(all(windows, feature = "dlssg"))]
        {
            self.sl.device_ready()?;
            self.sl.set_mode(self.mode, size, 0.0)?;
            if let Some(s) = self.sl.state() {
                println!(
                    "reforged: frame generation {} (status {}, up to {} generated, min size {})",
                    self.mode.name(),
                    s.status,
                    s.max_generated,
                    s.min_size
                );
                // Status bits before the first frame (Reflex not seen
                // yet and the like) say nothing yet; the per-frame state
                // is logged by Streamline (streamline-log\).
                if s.status != 0 {
                    crate::bootlog::mark(&format!(
                        "frame generation status {} before the first frame",
                        s.status
                    ));
                }
            }
            self.size = size;
            self.active = true;
            Ok(())
        }
        #[cfg(not(all(windows, feature = "dlssg")))]
        {
            let _ = size;
            Err("frame generation is not in this build".into())
        }
    }

    /// Frame generation could not start, but the GPU device was opened
    /// through Streamline's loader: Streamline stays loaded for the rest of
    /// the run (shutting it down under a live device breaks presenting).
    pub fn keep_loaded(self) {
        std::mem::forget(self);
    }

    /// Frame generation off before the swapchain is resized or
    /// reconfigured, back on (at the new size) after.
    pub fn pause(&mut self) {
        #[cfg(all(windows, feature = "dlssg"))]
        if self.active {
            let _ = self.sl.set_mode(Mode::Off, self.size, 0.0);
        }
    }

    pub fn resume(&mut self, size: (u32, u32)) {
        self.size = size;
        self.last = 0;
        #[cfg(all(windows, feature = "dlssg"))]
        if self.active {
            if let Err(e) = self.sl.set_mode(self.mode, size, 0.0) {
                println!("reforged: frame generation: {e}");
            }
        }
    }

    /// Whether this redraw should present: only once per real game picture
    /// while frame generation runs (each present shows the generated
    /// frames too), always while it holds back (`plain`: menus, title,
    /// pictures without 3D).
    pub fn wants_present(&self, picture: Option<u64>, plain: bool) -> bool {
        if !self.active || plain {
            return true;
        }
        match picture {
            Some(p) => p != self.last,
            None => true,
        }
    }

    /// Before the frame's commands: a new Streamline frame (Reflex waits
    /// here), then the frame's tags and camera. `picture` = the Vulkan
    /// image about to be shown; `plain` clears the tags (no generation).
    pub fn begin(&mut self, picture: Option<u64>, plain: bool) {
        if !self.active {
            return;
        }
        #[cfg(all(windows, feature = "dlssg"))]
        {
            use sor_framegen::{Camera, Input, Inputs};
            if let Err(e) = self.sl.new_frame() {
                println!("reforged: frame generation: {e}");
                return;
            }
            let frame = self
                .slot
                .as_ref()
                .and_then(|s| s.lock().unwrap_or_else(|e| e.into_inner()).clone());
            // The renderer's inputs go with this picture only.
            let frame = frame.filter(|f| {
                !plain && Some(f.picture) == picture && f.depth.is_some() && f.motion.is_some()
            });
            let Some(f) = frame else {
                let _ = self.sl.tag(&Inputs::default());
                return;
            };
            if let Some(p) = picture {
                self.last = p;
            }
            // Every sor-gpu image stays in VK_IMAGE_LAYOUT_GENERAL.
            const GENERAL: u32 = 1;
            let input = |i: &sor_render::FgImage| Input {
                resource: i.image as usize as *mut std::ffi::c_void,
                view: i.view as usize as *mut std::ffi::c_void,
                state: GENERAL,
                width: i.size.0,
                height: i.size.1,
                format: i.format as u32,
                usage: i.usage,
                rect: i.rect,
            };
            let inputs = Inputs {
                depth: f.depth.as_ref().map(input),
                motion: f.motion.as_ref().map(input),
                hudless: f.hudless.as_ref().map(input),
                ui: f.ui.as_ref().map(input),
                backbuffer_rect: Some(f.picture_rect),
            };
            if let Err(e) = self.sl.tag(&inputs) {
                println!("reforged: frame generation: {e}");
            }
            let cam = Camera {
                view_to_clip: f.view_to_clip,
                clip_to_view: f.clip_to_view,
                clip_to_prev_clip: f.clip_to_prev_clip,
                prev_clip_to_clip: f.prev_clip_to_clip,
                jitter: f.jitter,
                mvec_scale: f.mv_scale,
                pos: [0.0; 3],
                up: [0.0, 1.0, 0.0],
                right: [1.0, 0.0, 0.0],
                fwd: [0.0, 0.0, 1.0],
                near: 1.0,
                far: 65535.0,
                fov: 1.0,
                aspect: f.aspect,
                // The GS keeps larger Z nearer.
                depth_inverted: true,
                reset: f.reset,
            };
            if let Err(e) = self.sl.set_constants(&cam) {
                println!("reforged: frame generation: {e}");
            }
        }
        #[cfg(not(all(windows, feature = "dlssg")))]
        let _ = (picture, plain);
    }

    /// Reflex/PCL latency markers around the frame's submit and present.
    pub fn mark(&self, m: Mark) {
        #[cfg(all(windows, feature = "dlssg"))]
        if self.active {
            use sor_framegen::Marker as M;
            self.sl.marker(match m {
                Mark::SubmitStart => M::RenderSubmitStart,
                Mark::SubmitEnd => M::RenderSubmitEnd,
                Mark::PresentStart => M::PresentStart,
                Mark::PresentEnd => M::PresentEnd,
            });
        }
        #[cfg(not(all(windows, feature = "dlssg")))]
        let _ = m;
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Mark {
    SubmitStart,
    SubmitEnd,
    PresentStart,
    PresentEnd,
}
