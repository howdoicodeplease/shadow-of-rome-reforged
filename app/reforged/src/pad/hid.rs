//! Sony pads over raw HID (see [`super::sony`] for the protocol): one
//! background thread finds DualSense / DualShock 4 pads, reads their
//! reports as they come (about 250 a second) and writes rumble, trigger
//! and lightbar changes.
//!
//! The game thread sees the latest state of each pad and the motion
//! samples since it last looked.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::sony::{self, Calib, Input, Model, Output};

/// One motion sample: gyro (degrees a second), raw accelerometer, seconds
/// since the previous sample.
#[derive(Debug, Clone, Copy)]
pub struct Motion {
    pub dps: [f32; 3],
    pub accel: [i16; 3],
    pub dt: f32,
}

/// One pad, as the game thread sees it.
#[derive(Debug, Clone)]
pub struct Pad {
    /// Stays the same while the pad is connected.
    pub id: u64,
    pub model: Model,
    pub bluetooth: bool,
    pub input: Input,
    /// Reports seen (changes when the pad is alive).
    pub reports: u64,
    /// Input changed since the game last cleared it (for "last used").
    pub used: bool,
    motion: Vec<Motion>,
    output: Output,
    dirty: bool,
}

#[derive(Default)]
struct Shared {
    pads: Vec<Pad>,
}

pub struct SonyPads {
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl SonyPads {
    /// Starts the background thread. `None` if HID is not available.
    pub fn start() -> Option<SonyPads> {
        let shared: Arc<Mutex<Shared>> = Arc::default();
        let stop = Arc::new(AtomicBool::new(false));
        let (s2, st2) = (shared.clone(), stop.clone());
        let thread = std::thread::Builder::new()
            .name("sony-hid".into())
            .spawn(move || run(s2, st2))
            .ok()?;
        Some(SonyPads { shared, stop, thread: Some(thread) })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The connected pads now.
    pub fn pads(&self) -> Vec<Pad> {
        self.lock().pads.clone()
    }

    pub fn pad(&self, id: u64) -> Option<Pad> {
        self.lock().pads.iter().find(|p| p.id == id).cloned()
    }

    /// Ids of pads used since the last call (the latest last).
    pub fn take_used(&self) -> Vec<u64> {
        let mut s = self.lock();
        let mut v = Vec::new();
        for p in &mut s.pads {
            if std::mem::take(&mut p.used) {
                v.push(p.id);
            }
        }
        v
    }

    /// Motion samples from pad `id` since the last call.
    pub fn take_motion(&self, id: u64) -> Vec<Motion> {
        let mut s = self.lock();
        s.pads.iter_mut().find(|p| p.id == id).map(|p| std::mem::take(&mut p.motion)).unwrap_or_default()
    }

    /// What pad `id` should do now; written to it when it changes.
    pub fn set_output(&self, id: u64, o: Output) {
        let mut s = self.lock();
        if let Some(p) = s.pads.iter_mut().find(|p| p.id == id) {
            if p.output != o {
                p.output = o;
                p.dirty = true;
            }
        }
    }

    /// Quiets every pad other than `id` (only the pad in use rumbles).
    pub fn quiet_others(&self, id: Option<u64>) {
        let mut s = self.lock();
        for p in s.pads.iter_mut().filter(|p| Some(p.id) != id) {
            let o = Output { lightbar: p.output.lightbar, player_leds: p.output.player_leds, ..Output::default() };
            if p.output != o {
                p.output = o;
                p.dirty = true;
            }
        }
    }
}

impl Drop for SonyPads {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// An open device on the HID thread.
struct Dev {
    id: u64,
    path: std::ffi::CString,
    dev: hidapi::HidDevice,
    model: Model,
    bt: bool,
    calib: Calib,
    vib_v2: bool,
    seq: u8,
    last: Option<Instant>,
    errors: u32,
}

fn run(shared: Arc<Mutex<Shared>>, stop: Arc<AtomicBool>) {
    let mut api = match hidapi::HidApi::new() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("reforged: HID unavailable ({e}); DualSense / DualShock 4 extras are off");
            return;
        }
    };
    let mut devs: Vec<Dev> = Vec::new();
    let mut next_id = 1u64;
    let mut scan_at = Instant::now();
    let mut buf = [0u8; 128];
    while !stop.load(Ordering::Relaxed) {
        if Instant::now() >= scan_at {
            scan_at = Instant::now() + Duration::from_secs(2);
            crate::bg_work::timed("controller scan", || scan(&mut api, &mut devs, &mut next_id, &shared));
        }
        if devs.is_empty() {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        let wait = (4 / devs.len() as i32).max(1);
        let mut gone = Vec::new();
        for (k, d) in devs.iter_mut().enumerate() {
            // Drain what has arrived (the first read waits a little).
            let mut first = true;
            loop {
                match d.dev.read_timeout(&mut buf, if first { wait } else { 0 }) {
                    Ok(0) => break,
                    Ok(n) => {
                        d.errors = 0;
                        on_report(d, &buf[..n], &shared);
                    }
                    Err(_) => {
                        d.errors += 1;
                        if d.errors > 20 {
                            gone.push(k);
                        }
                        break;
                    }
                }
                first = false;
            }
            write_if_dirty(d, &shared);
        }
        for k in gone.into_iter().rev() {
            let d = devs.remove(k);
            println!("reforged: {} disconnected", d.model.name());
            shared.lock().unwrap_or_else(|e| e.into_inner()).pads.retain(|p| p.id != d.id);
        }
    }
    // Leave the pads quiet: no rumble, triggers free, lightbar off.
    for d in &mut devs {
        let r = sony::output(d.model, d.bt, d.seq, d.vib_v2, &Output::default());
        let _ = d.dev.write(&r);
    }
}

fn scan(api: &mut hidapi::HidApi, devs: &mut Vec<Dev>, next_id: &mut u64, shared: &Arc<Mutex<Shared>>) {
    if api.reset_devices().is_err() || api.add_devices(sony::VENDOR, 0).is_err() {
        return;
    }
    let found: Vec<hidapi::DeviceInfo> = api.device_list().cloned().collect();
    for info in found {
        let Some(model) = Model::from_product(info.product_id()) else { continue };
        // The pad's game-controller collection only (Windows lists others).
        if info.usage_page() != 0 && (info.usage_page(), info.usage()) != (0x01, 0x05) {
            continue;
        }
        if devs.iter().any(|d| d.path.as_c_str() == info.path()) {
            continue;
        }
        let Ok(dev) = info.open_device(api) else { continue };
        let bt = matches!(info.bus_type(), hidapi::BusType::Bluetooth);
        let mut d = Dev {
            id: *next_id,
            path: info.path().to_owned(),
            dev,
            model,
            bt,
            calib: Calib::default(),
            vib_v2: false,
            seq: 0,
            last: None,
            errors: 0,
        };
        *next_id += 1;
        // Calibration. On Bluetooth, reading it also switches the pad to
        // its full reports (with motion).
        let (id, ds4_usb) = if model.is_dualsense() || bt { (0x05u8, false) } else { (0x02, true) };
        let mut f = [0u8; 64];
        f[0] = id;
        match d.dev.get_feature_report(&mut f) {
            Ok(n) => d.calib = Calib::parse(&f[..n], ds4_usb).unwrap_or_default(),
            Err(e) => eprintln!("reforged: {}: no calibration ({e}), using defaults", model.name()),
        }
        if model.is_dualsense() {
            let mut f = [0u8; 64];
            f[0] = 0x20;
            if let Ok(n) = d.dev.get_feature_report(&mut f) {
                d.vib_v2 = sony::vibration_v2(&f[..n]);
            }
        }
        println!(
            "reforged: {} on {} (gyro, rumble{})",
            model.name(),
            if bt { "Bluetooth" } else { "USB" },
            if model.is_dualsense() { ", adaptive triggers" } else { "" }
        );
        shared.lock().unwrap_or_else(|e| e.into_inner()).pads.push(Pad {
            id: d.id,
            model,
            bluetooth: bt,
            input: Input::default(),
            reports: 0,
            used: false,
            motion: Vec::new(),
            output: Output::default(),
            // Sent once at the start, so a Bluetooth DualShock 4 switches
            // to full reports too.
            dirty: true,
        });
        devs.push(d);
    }
}

fn on_report(d: &mut Dev, r: &[u8], shared: &Arc<Mutex<Shared>>) {
    // A Bluetooth pad seen in full-report form is Bluetooth whatever the
    // bus type said.
    if matches!(r[0], 0x31 | 0x11) {
        d.bt = true;
    }
    let Some(input) = sony::parse(d.model, r) else { return };
    let now = Instant::now();
    let dt = d.last.map_or(0.004, |t| now.duration_since(t).as_secs_f32());
    d.last = Some(now);
    let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
    let Some(p) = s.pads.iter_mut().find(|p| p.id == d.id) else { return };
    p.bluetooth = d.bt;
    if changed(&p.input, &input) {
        p.used = true;
    }
    p.input = input;
    p.reports += 1;
    if input.motion && p.motion.len() < 256 {
        p.motion.push(Motion { dps: d.calib.apply(input.gyro), accel: input.accel, dt });
    }
}

/// A real use of the pad (not sensor noise): a button or a firm push.
fn changed(a: &Input, b: &Input) -> bool {
    let far = |x: (f32, f32)| x.0.abs() > 0.5 || x.1.abs() > 0.5;
    a.buttons != b.buttons
        || (far(b.left) && !far(a.left))
        || (far(b.right) && !far(a.right))
        || (b.l2 > 0.5) != (a.l2 > 0.5)
        || (b.r2 > 0.5) != (a.r2 > 0.5)
}

fn write_if_dirty(d: &mut Dev, shared: &Arc<Mutex<Shared>>) {
    let out = {
        let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
        let Some(p) = s.pads.iter_mut().find(|p| p.id == d.id) else { return };
        if !std::mem::take(&mut p.dirty) {
            return;
        }
        p.output
    };
    d.seq = (d.seq + 1) & 0x0f;
    let r = sony::output(d.model, d.bt, d.seq, d.vib_v2, &out);
    if let Err(e) = d.dev.write(&r) {
        d.errors += 1;
        if d.errors == 1 {
            eprintln!("reforged: {}: output failed: {e}", d.model.name());
        }
    }
}
