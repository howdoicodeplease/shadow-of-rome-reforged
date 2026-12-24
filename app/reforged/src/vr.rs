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

/// Finds the headset for VR mode `mode` (0 off, 1 on, 2 auto). `Err`
/// says why VR is off this run. Auto only looks when a VR runtime is
/// already running (asking OpenXR would start SteamVR), and plays flat
/// without a word when there is no headset.
pub fn prepare(mode: u8) -> Option<Result<sor_vr::XrSetup, String>> {
    let forced = std::env::var("SOR_VR").is_ok_and(|v| v == "1");
    let mode = if forced { 1 } else { mode };
    match mode {
        1 => {}
        2 => match sor_vr::runtime_running() {
            Some(rt) => println!("reforged: VR auto: {rt} is running, looking for a headset"),
            None => {
                println!("reforged: VR auto: no VR runtime running, playing flat");
                return None;
            }
        },
        _ => return None,
    }
    let r = sor_vr::XrSetup::new();
    match &r {
        Ok(s) => println!("reforged: VR: {} on {:?} (eye tracking: {})", s.system_name, s.runtime, s.eye_gaze),
        Err(e) => println!("reforged: VR off this run: {e}"),
    }
    if mode == 2 && r.is_err() {
        return None;
    }
    Some(r)
}

/// While playing flat with VR on Auto: looks every few seconds for a VR
/// runtime starting, so the game can say a restart puts it in VR.
pub struct VrWatch {
    found: Arc<Mutex<Option<&'static str>>>,
    stop: Arc<AtomicBool>,
}

impl VrWatch {
    pub fn start() -> VrWatch {
        let found = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let (f, st) = (found.clone(), stop.clone());
        let _ = std::thread::Builder::new().name("sor-vr-watch".into()).spawn(move || {
            while !st.load(Ordering::Relaxed) {
                for _ in 0..50 {
                    std::thread::sleep(Duration::from_millis(100));
                    if st.load(Ordering::Relaxed) {
                        return;
                    }
                }
                if let Some(rt) = sor_vr::runtime_running() {
                    if let Ok(mut g) = f.lock() {
                        *g = Some(rt);
                    }
                    return;
                }
            }
        });
        VrWatch { found, stop }
    }

    /// A VR runtime started (once).
    pub fn take(&self) -> Option<&'static str> {
        self.found.lock().ok()?.take()
    }
}

impl Drop for VrWatch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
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
    /// Foveated rendering: 0 off, 1 eye-tracked, 2 fixed.
    fovea: AtomicU32,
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
        settings: &crate::modern::Modern,
    ) -> Result<VrRunner, String> {
        let ctx = device.raw_vk().ok_or("VR needs the Vulkan device")?.clone();
        let name = setup.system_name.clone();
        let session = sor_vr::Session::new(setup, ctx)?;
        println!("reforged: VR session on {name}: eyes {:?}", session.eye_chains());
        let live = Arc::new(Live::default());
        store(&live, settings);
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

    /// The F1 VR rows, live.
    pub fn set_view(&self, settings: &crate::modern::Modern) {
        store(&self.live, settings);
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

    /// [`Self::take_pad`] for a picture between two ticks: nothing is used
    /// up.
    pub fn peek_pad(&self) -> crate::vr_hands::VrPad {
        self.live.pad.lock().map(|p| *p).unwrap_or_default()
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

fn store(live: &Live, m: &crate::modern::Modern) {
    live.units_bits.store(m.vr_units_per_metre().to_bits(), Ordering::Relaxed);
    live.follow_pitch.store(m.vr_pitch, Ordering::Relaxed);
    live.gestures.store(m.vr_gestures, Ordering::Relaxed);
    live.snap_bits.store(m.vr_snap_degrees().to_bits(), Ordering::Relaxed);
    live.fovea.store(m.vr_fovea as u32, Ordering::Relaxed);
}

/// The sharp inset: a third of the field each way (about a ninth of
/// it), the whole field at 55% of the eye images' resolution.
const FOVEA_SIZE: f32 = 0.38;
const FOVEA_OUTER: f32 = 0.55;

fn eye(e: &sor_vr::Eye) -> VrEye {
    VrEye { orientation: e.orientation, position: e.position, fov: e.fov }
}

/// The headset's hands for the physical sword and props: grip poses in the
/// play space, grip squeeze, and the world scale.
fn physical_input(h: &sor_vr::Hands, units_per_metre: f32) -> sor_machine::vr_physical::Input {
    use sor_machine::vr_physical::Pose;
    let pose = |hand: &sor_vr::Hand| match (hand.active, hand.position, hand.orientation) {
        (true, Some(pos), Some(rot)) => Some(Pose { pos, rot }),
        _ => None,
    };
    sor_machine::vr_physical::Input {
        head: h.head.map(|(pos, rot)| Pose { pos, rot }),
        hands: [pose(&h.left), pose(&h.right)],
        grip: [h.left.grip, h.right.grip],
        units_per_metre,
    }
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
    // Physical sword and grab-and-throw (F1 Extras): hands go to the game's
    // hit and prop hooks; new hits and grabs buzz the controllers.
    let phys = sor_machine::vr_physical::global();
    let (mut seen_hits, mut seen_grabs) = (phys.hits(), phys.grabs());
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
                phys.feed(None);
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
        let units = f32::from_bits(live.units_bits.load(Ordering::Relaxed));
        let physical = phys.sword() || phys.props() || phys.hands_only();
        phys.feed(physical.then(|| physical_input(&hands, units)));
        let holding = [phys.holding(0), phys.holding(1)];
        let mut buzz = match live.pad.lock() {
            Ok(mut p) => gestures.step(
                &hands,
                dt,
                live.gestures.load(Ordering::Relaxed),
                f32::from_bits(live.snap_bits.load(Ordering::Relaxed)),
                parried,
                phys.sword() && hands.right.active,
                holding,
                &mut p,
            ),
            Err(_) => Vec::new(),
        };
        let (hits, grabs) = (phys.hits(), phys.grabs());
        if hits != seen_hits {
            buzz.push((1, 0.8, 0.07));
        }
        if grabs != seen_grabs {
            for (hand, held) in holding.iter().enumerate() {
                if *held {
                    buzz.push((hand, 0.35, 0.04));
                }
            }
        }
        (seen_hits, seen_grabs) = (hits, grabs);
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
                        fovea: match live.fovea.load(Ordering::Relaxed) {
                            1 => Some(sor_render::VrFovea { centre: hands.gaze.unwrap_or([0.0, 0.0]), size: FOVEA_SIZE, outer: FOVEA_OUTER }),
                            2 => Some(sor_render::VrFovea { centre: [0.0, 0.0], size: FOVEA_SIZE, outer: FOVEA_OUTER }),
                            _ => None,
                        },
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
    phys.feed(None);
    if let Ok(mut p) = live.pad.lock() {
        *p = Default::default();
    }
}
