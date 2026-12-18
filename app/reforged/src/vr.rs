//! VR headset (F1 > Extras > VR headset; `extras.ini` `vr = on`): the game
//! in an OpenXR headset (SteamVR: Steam Frame, Index, Quest Link...) on our
//! own Vulkan device. No wgpu.
//!
//! - At start, before the GPU is opened, [`prepare`] finds the runtime and
//!   the headset and the Vulkan extensions and GPU they need (none found:
//!   the game runs flat and says why).
//! - Once the renderer runs, [`VrRunner`] starts a thread for the headset:
//!   it waits for each headset frame, asks the render thread to draw both
//!   eyes from the kept game tick (`Renderer::vr_frame`: the PC frame redrawn
//!   from each eye, 6DOF, at the headset's rate) and hands the images to
//!   the runtime, with the HUD on a panel in front of you. Menus, movies and
//!   ticks the PC frame cannot redraw are shown on a big screen instead.
//! - The game itself is unchanged and the window keeps showing it.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use sor_render::{VrEye, VrShown, VrTargets, VrView};

/// Finds the headset when VR is on. `Err` says why VR is off this run.
pub fn prepare(on: bool) -> Option<Result<sor_vr::XrSetup, String>> {
    if !on && std::env::var("SOR_VR").map_or(true, |v| v != "1") {
        return None;
    }
    let r = sor_vr::XrSetup::new();
    match &r {
        Ok(s) => println!("reforged: VR: {} on {:?}", s.system_name, s.runtime),
        Err(e) => println!("reforged: VR off this run: {e}"),
    }
    Some(r)
}

/// Settings the VR thread reads every frame.
#[derive(Default)]
struct Live {
    units_bits: AtomicU32,
    follow_pitch: AtomicBool,
    recenter: AtomicBool,
    stop: AtomicBool,
    /// The headset shows the game (session running).
    running: AtomicBool,
    /// Motion gestures on (shield up, swings, parry).
    gestures: AtomicBool,
    /// Snap-turn step in degrees (f32 bits; 0 smooth).
    snap_bits: AtomicU32,
    /// The controllers, for the game's next tick.
    pad: Mutex<crate::vr_hands::VrPad>,
}

pub struct VrRunner {
    live: Arc<Live>,
    thread: Option<JoinHandle<()>>,
    /// Last state, for the log and bug reports.
    status: Arc<Mutex<String>>,
}

impl VrRunner {
    /// Starts the headset session on the game's device and its thread.
    pub fn start(
        setup: sor_vr::XrSetup,
        device: gpu::Device,
        remote: sor_render::thread::Remote,
        units_per_metre: f32,
        follow_pitch: bool,
        gestures: bool,
        snap_deg: f32,
    ) -> Result<VrRunner, String> {
        let ctx = device.raw_vk().ok_or("VR needs the Vulkan device")?.clone();
        let name = setup.system_name.clone();
        let session = sor_vr::Session::new(setup, ctx)?;
        println!("reforged: VR session on {name}: eyes {:?}", session.eye_chains());
        let live = Arc::new(Live::default());
        live.units_bits.store(units_per_metre.to_bits(), Ordering::Relaxed);
        live.follow_pitch.store(follow_pitch, Ordering::Relaxed);
        live.gestures.store(gestures, Ordering::Relaxed);
        live.snap_bits.store(snap_deg.to_bits(), Ordering::Relaxed);
        let status = Arc::new(Mutex::new("starting".to_string()));
        let (l, st) = (live.clone(), status.clone());
        let thread = std::thread::Builder::new()
            .name("sor-vr".into())
            .spawn(move || run(session, device, remote, l, st))
            .map_err(|e| e.to_string())?;
        Ok(VrRunner { live, thread: Some(thread), status })
    }

    /// The headset is showing the game.
    pub fn running(&self) -> bool {
        self.live.running.load(Ordering::Relaxed)
    }

    pub fn recenter(&self) {
        self.live.recenter.store(true, Ordering::Relaxed);
    }

    pub fn set_view(&self, units_per_metre: f32, follow_pitch: bool, gestures: bool, snap_deg: f32) {
        self.live.snap_bits.store(snap_deg.to_bits(), Ordering::Relaxed);
        self.live.units_bits.store(units_per_metre.to_bits(), Ordering::Relaxed);
        self.live.follow_pitch.store(follow_pitch, Ordering::Relaxed);
        self.live.gestures.store(gestures, Ordering::Relaxed);
    }

    /// The controllers since the last call: held buttons and sticks, and
    /// the gesture presses and parries (taken, so each counts once).
    pub fn take_pad(&self) -> crate::vr_hands::VrPad {
        let Ok(mut p) = self.live.pad.lock() else { return Default::default() };
        let out = *p;
        p.pulses = 0;
        p.parries = 0;
        p.snap = 0.0;
        out
    }

    pub fn line(&self) -> String {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

impl Drop for VrRunner {
    fn drop(&mut self) {
        self.live.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn eye(e: &sor_vr::Eye) -> VrEye {
    VrEye { orientation: e.orientation, position: e.position, fov: e.fov }
}

fn run(mut s: sor_vr::Session, device: gpu::Device, remote: sor_render::thread::Remote, live: Arc<Live>, status: Arc<Mutex<String>>) {
    let set = |t: String| {
        if let Ok(mut g) = status.lock() {
            if *g != t {
                println!("reforged: VR {t}");
                *g = t;
            }
        }
    };
    let usage = gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::TEXTURE_BINDING;
    let [(lw, lh), (rw, rh)] = s.eye_chains();
    let fmt = s.format();
    let (mut stereo, mut screen) = (0u64, 0u64);
    let mut last_report = std::time::Instant::now();
    let mut exiting: Option<std::time::Instant> = None;
    let mut gestures = crate::vr_hands::Gestures::default();
    loop {
        if live.stop.load(Ordering::Relaxed) && exiting.is_none() {
            exiting = Some(std::time::Instant::now());
            s.request_exit();
        }
        if exiting.is_some_and(|t| t.elapsed() > Duration::from_secs(2)) {
            break;
        }
        match s.poll() {
            sor_vr::Status::Exit => {
                set("ended".into());
                break;
            }
            sor_vr::Status::Idle => {
                sor_audio::spatial::set_head(None, false);
                live.running.store(false, Ordering::Relaxed);
                set(format!("waiting for the headset ({})", s.state));
                if exiting.is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
                continue;
            }
            sor_vr::Status::Running => {}
        }
        if live.recenter.swap(false, Ordering::Relaxed) {
            s.recenter();
        }
        let frame = match s.begin_frame() {
            Ok(Some(f)) => f,
            Ok(None) => continue,
            Err(e) => {
                set(format!("error: {e}"));
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
        };
        // Controllers: buttons, sticks and gestures for the game's next
        // tick, vibration back.
        let hands = s.hands(&frame);
        let dt = (frame.period_ns as f32 * 1e-9).clamp(0.001, 0.05);
        let parried = sor_machine::parry::global().parried();
        let buzz = match live.pad.lock() {
            Ok(mut p) => gestures.step(&hands, dt, live.gestures.load(Ordering::Relaxed), f32::from_bits(live.snap_bits.load(Ordering::Relaxed)), parried, &mut p),
            Err(_) => Vec::new(),
        };
        for (hand, amp, secs) in buzz {
            s.buzz(hand, amp, secs);
        }
        let mut show = sor_vr::Show::Nothing;
        if frame.should_render {
            match s.acquire() {
                Ok(im) => {
                    let targets = VrTargets {
                        eyes: [device.wrap_vk_image(im.eyes[0], fmt, lw, lh, usage), device.wrap_vk_image(im.eyes[1], fmt, rw, rh, usage)],
                        panel: device.wrap_vk_image(im.panel, fmt, sor_vr::PANEL_SIZE.0, sor_vr::PANEL_SIZE.1, usage),
                    };
                    let view = VrView {
                        eyes: [eye(&frame.eyes[0]), eye(&frame.eyes[1])],
                        units_per_metre: f32::from_bits(live.units_bits.load(Ordering::Relaxed)),
                        follow_pitch: live.follow_pitch.load(Ordering::Relaxed),
                    };
                    // The images are drawn and submitted on the render
                    // thread, in order with the game's frames.
                    let shown = remote.call(move |r| r.vr_frame(&view, &targets));
                    show = match shown {
                        Some(VrShown::Stereo { hud }) => {
                            stereo += 1;
                            sor_vr::Show::Stereo { hud }
                        }
                        Some(VrShown::Screen) => {
                            screen += 1;
                            sor_vr::Show::Screen
                        }
                        Some(VrShown::Nothing) => sor_vr::Show::Nothing,
                        // The render thread is gone: the game is closing.
                        None => {
                            live.stop.store(true, Ordering::Relaxed);
                            sor_vr::Show::Nothing
                        }
                    };
                }
                Err(e) => set(format!("error: {e}")),
            }
        }
        // 3D audio hears from the head while the eyes show the game.
        sor_audio::spatial::set_head(
            matches!(show, sor_vr::Show::Stereo { .. }).then_some(frame.eyes[0].orientation),
            live.follow_pitch.load(Ordering::Relaxed),
        );
        if let Err(e) = s.end_frame(&frame, show) {
            set(format!("error: {e}"));
        }
        live.running.store(true, Ordering::Relaxed);
        if last_report.elapsed() >= Duration::from_secs(5) {
            let secs = last_report.elapsed().as_secs_f32();
            set(format!("running: {:.0} stereo + {:.0} screen frames/s", stereo as f32 / secs, screen as f32 / secs));
            (stereo, screen) = (0, 0);
            last_report = std::time::Instant::now();
        }
    }
    live.running.store(false, Ordering::Relaxed);
    sor_audio::spatial::set_head(None, false);
    if let Ok(mut p) = live.pad.lock() {
        *p = Default::default();
    }
}
