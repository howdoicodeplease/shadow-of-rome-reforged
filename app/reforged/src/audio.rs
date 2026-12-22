//! The PC's audio device: plays what the game's sound modules (`sor-audio`)
//! mix, 48 kHz stereo, with `cpal`.
//!
//! Which device: `audio.ini` `device =`
//! * `auto` (default): the system's default output, except that a game
//!   controller (a DualSense or DualShock 4 adds its speaker / headset jack
//!   as a sound device when plugged in, and Windows often makes it the
//!   default) is skipped for the next device. When the system default
//!   changes to another real device, the sound follows it.
//! * `system`: always the system default, controllers included.
//! * any other text: the output device with that name; until it is
//!   connected, `auto` is used.
//!
//! The stream lives on its own thread, which reopens it when the choice
//! changes, when the device goes away and when the default moves.
//!
//! Volumes (`master`, `music`, `effects`, `voice`, `movies`, 0-100) are
//! applied in the host mix (`sor_audio::mix`): the game never sees them.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use sor_audio::mix::{self, Bus, Speaker};
use sor_audio::spatial::{self, Mode};
use sor_audio::{AudioOut, Player, RATE};

/// The volume buses in menu order, with their ini keys and labels.
pub const BUSES: [(Bus, &str, &str); 5] = [
    (Bus::Master, "master", "Master volume"),
    (Bus::Music, "music", "Music"),
    (Bus::Sfx, "effects", "Sound effects"),
    (Bus::Voice, "voice", "Voices and ambience"),
    (Bus::Movie, "movies", "Movies"),
];

/// What `audio.ini` holds.
#[derive(Debug, Clone)]
pub struct AudioOptions {
    /// "auto", "system" or a device name.
    pub device: String,
    /// Per bus, 0..1, in [`BUSES`] order.
    pub volume: [f32; 5],
    /// The arena crowd on the controller's speaker (DualSense on USB).
    pub speaker: Speaker,
    /// Its volume, 0..1.
    pub speaker_volume: f32,
    /// How positional effects are heard (off, binaural HRTF, speakers).
    pub spatial: Mode,
    /// Smooth sound: sound effects and speech resampled with a cubic
    /// filter (on) or the straight-line blend used so far (off).
    pub smooth: bool,
    /// Reverb: modern (default), the PS2's own, or off (dry).
    pub reverb: sor_audio::reverb::Mode,
    /// Music timing: real time on the sound device (default) or the game's
    /// ticks, as on the PS2 (`sor_audio::rtmusic`).
    pub rt_music: bool,
    /// Output devices seen last (names), for the menu. Not saved.
    pub devices: Vec<String>,
    /// The device playing now. Not saved.
    pub playing: String,
    path: Option<PathBuf>,
}

impl Default for AudioOptions {
    fn default() -> Self {
        AudioOptions {
            device: "auto".into(),
            volume: [1.0; 5],
            speaker: Speaker::Off,
            speaker_volume: 0.8,
            spatial: Mode::Off,
            smooth: true,
            reverb: sor_audio::reverb::Mode::Modern,
            rt_music: true,
            devices: Vec::new(),
            playing: String::new(),
            path: None,
        }
    }
}

const FILE: &str = "audio.ini";

impl AudioOptions {
    fn load(dir: &Path) -> AudioOptions {
        let path = dir.join(FILE);
        let mut o = AudioOptions { path: Some(path.clone()), ..Default::default() };
        if let Ok(t) = std::fs::read_to_string(&path) {
            o.parse(&t);
        }
        if let Ok(v) = std::env::var("SOR_AUDIO3D") {
            o.spatial = Mode::parse(&v);
        }
        o
    }

    fn parse(&mut self, text: &str) {
        for line in text.lines() {
            let line = line.split(['#', ';']).next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
            if k == "pad_speaker" {
                self.speaker = match v.to_ascii_lowercase().as_str() {
                    "pad" | "controller" => Speaker::Pad,
                    "both" => Speaker::Both,
                    _ => Speaker::Off,
                };
                continue;
            }
            if k == "pad_speaker_volume" {
                if let Ok(x) = v.parse::<f32>() {
                    if x.is_finite() {
                        self.speaker_volume = (x / 100.0).clamp(0.0, 1.0);
                    }
                }
                continue;
            }
            if k == "audio_3d" {
                self.spatial = Mode::parse(v);
                continue;
            }
            if k == "reverb" {
                self.reverb = match v.to_ascii_lowercase().as_str() {
                    "off" | "dry" | "0" => sor_audio::reverb::Mode::Off,
                    "ps2" | "original" => sor_audio::reverb::Mode::Ps2,
                    _ => sor_audio::reverb::Mode::Modern,
                };
                continue;
            }
            if k == "music_timing" {
                self.rt_music = !matches!(v.to_ascii_lowercase().as_str(), "game" | "ps2" | "tick" | "off");
                continue;
            }
            if k == "smooth_sound" {
                self.smooth = !matches!(v.to_ascii_lowercase().as_str(), "off" | "false" | "0");
                continue;
            }
            if k == "device" {
                self.device = if v.is_empty() { "auto".into() } else { v.to_string() };
                continue;
            }
            if let Some(i) = BUSES.iter().position(|b| b.1 == k) {
                if let Ok(x) = v.parse::<f32>() {
                    if x.is_finite() {
                        self.volume[i] = (x / 100.0).clamp(0.0, 1.0);
                    }
                }
            }
        }
    }

    fn to_file(&self) -> String {
        let mut s = String::from(
            "# Shadow of Rome PC audio settings (also in F1 > Audio).\n\
             # device = auto (system default, but never a game controller's speaker),\n\
             #          system (always the system default) or a device's name.\n",
        );
        s += &format!("device = {}\n", self.device);
        s += "# Volumes, 0-100.\n";
        for (i, b) in BUSES.iter().enumerate() {
            s += &format!("{} = {}\n", b.1, (self.volume[i] * 100.0).round() as u32);
        }
        s += "# The arena crowd on a DualSense's speaker (USB only): off, pad (only there) or both.\n";
        s += &format!("pad_speaker = {}\n", match self.speaker {
            Speaker::Off => "off",
            Speaker::Pad => "pad",
            Speaker::Both => "both",
        });
        s += &format!("pad_speaker_volume = {}\n", (self.speaker_volume * 100.0).round() as u32);
        s += "# Positional effects: off (original stereo), hrtf (headphones) or speakers.\n";
        s += &format!("audio_3d = {}\n", self.spatial.key());
        s += "# Smooth sound: on resamples effects and speech with a cubic filter; off = the plain blend.\n";
        s += &format!("smooth_sound = {}\n", if self.smooth { "on" } else { "off" });
        s += "# Reverb in the places the game has it: modern (smooth stereo room, effects included),\n\
              # ps2 (the PS2 sound chip's own reverb, as the console played it) or off (dry).\n";
        s += &format!("reverb = {}\n", reverb_key(self.reverb));
        s += "# Music timing: realtime (played on the sound device's clock, never stretched or stopped\n\
              # by slow frames or loading) or game (made once per game frame, as on the PS2).\n";
        s += &format!("music_timing = {}\n", if self.rt_music { "realtime" } else { "game" });
        s
    }

    pub fn save(&self) {
        if let Some(p) = &self.path {
            if let Err(e) = std::fs::write(p, self.to_file()) {
                eprintln!("reforged: could not save {}: {e}", p.display());
            }
        }
    }

    /// Hands the volumes to the mixer.
    pub fn apply_volumes(&self) {
        for (i, b) in BUSES.iter().enumerate() {
            mix::set_gain(b.0, self.volume[i]);
        }
        mix::set_speaker(self.speaker, self.speaker_volume);
        spatial::set_mode(self.spatial);
        sor_audio::spu::set_smooth(self.smooth);
        sor_audio::reverb::set_mode(self.reverb);
        sor_audio::rtmusic::set_enabled(self.rt_music);
        if self.spatial == Mode::Hrtf {
            // Build the HRIR sphere now (a menu change), not on the first
            // sound in the game.
            spatial::warm();
        }
    }

    /// Steps the reverb choice (modern, PS2, off).
    pub fn step_reverb(&mut self, dir: i32) {
        use sor_audio::reverb::Mode as R;
        let all = [R::Modern, R::Ps2, R::Off];
        let i = all.iter().position(|&m| m == self.reverb).unwrap_or(0) as i32;
        self.reverb = all[(i + if dir < 0 { -1 } else { 1 }).rem_euclid(all.len() as i32) as usize];
        self.apply_volumes();
    }

    /// Steps the 3D audio choice (off, HRTF, speakers).
    pub fn step_spatial(&mut self, dir: i32) {
        let all = Mode::ALL;
        let i = all.iter().position(|&m| m == self.spatial).unwrap_or(0) as i32;
        self.spatial = all[(i + if dir < 0 { -1 } else { 1 }).rem_euclid(all.len() as i32) as usize];
        self.apply_volumes();
    }

    /// Steps the controller speaker choice.
    pub fn step_speaker(&mut self, dir: i32) {
        let all = Speaker::ALL;
        let i = all.iter().position(|&s| s == self.speaker).unwrap_or(0) as i32;
        self.speaker = all[(i + if dir < 0 { -1 } else { 1 }).rem_euclid(all.len() as i32) as usize];
        self.apply_volumes();
    }

    /// The device choices for the menu: Automatic, System default, then
    /// every device seen (and the saved one, if it is not connected now).
    pub fn choices(&self) -> Vec<String> {
        let mut v = vec!["auto".to_string(), "system".to_string()];
        for d in &self.devices {
            if !v.contains(d) {
                v.push(d.clone());
            }
        }
        if !v.contains(&self.device) {
            v.push(self.device.clone());
        }
        v
    }

    /// Picks the next (+1) or previous (-1) device and asks the audio
    /// thread to switch.
    pub fn step_device(&mut self, dir: i32) {
        let c = self.choices();
        let i = c.iter().position(|d| *d == self.device).unwrap_or(0) as i32;
        let j = (i + if dir < 0 { -1 } else { 1 }).rem_euclid(c.len() as i32) as usize;
        self.device = c[j].clone();
        REOPEN.store(true, Ordering::Relaxed);
    }
}

/// How the controller speaker choice reads in the menu.
pub fn speaker_label(s: Speaker) -> &'static str {
    match s {
        Speaker::Off => "Off",
        Speaker::Pad => "Crowd on controller",
        Speaker::Both => "Crowd on both",
    }
}

/// How the 3D audio choice reads in the menu.
pub fn spatial_label(m: Mode) -> &'static str {
    match m {
        Mode::Off => "Off (original stereo)",
        Mode::Hrtf => "HRTF (headphones)",
        Mode::Speakers => "Speakers (stereo pan)",
    }
}

/// How a device choice reads in the menu.
pub fn device_label(d: &str) -> String {
    match d {
        "auto" => "Automatic".into(),
        "system" => "System default".into(),
        other => other.to_string(),
    }
}

static OPTIONS: OnceLock<Mutex<AudioOptions>> = OnceLock::new();
/// The device choice changed: reopen.
static REOPEN: AtomicBool = AtomicBool::new(false);

/// The audio settings (loaded by [`start`]; defaults before that).
pub fn options() -> MutexGuard<'static, AudioOptions> {
    OPTIONS
        .get_or_init(|| Mutex::new(AudioOptions::default()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Keeps the audio thread running; sound stops when dropped.
pub struct AudioDevice {
    stop: Arc<AtomicBool>,
}

impl Drop for AudioDevice {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Loads `audio.ini` from the working folder and starts the audio thread,
/// which pulls from `out`. With no usable device the game runs silent
/// (and keeps looking, so plugging one in brings sound).
pub fn start(out: AudioOut) -> Option<AudioDevice> {
    let dir = std::env::current_dir().unwrap_or_default();
    {
        let loaded = AudioOptions::load(&dir);
        loaded.apply_volumes();
        *options() = loaded;
    }
    let stop = Arc::new(AtomicBool::new(false));
    let s2 = stop.clone();
    std::thread::Builder::new()
        .name("audio-device".into())
        .spawn(move || run(out, &s2))
        .ok()?;
    Some(AudioDevice { stop })
}

/// A game controller's own sound device (speaker / headset jack).
pub fn is_controller(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("dualsense") || n.contains("wireless controller") || n.contains("dualshock") || n.contains("controller")
}

fn name_of(d: &cpal::Device) -> String {
    d.description().map(|n| n.name().to_string()).unwrap_or_default()
}

/// The device the setting names now, by name.
fn pick(host: &cpal::Host, choice: &str) -> Option<cpal::Device> {
    let default = host.default_output_device();
    if choice == "system" {
        return default;
    }
    let all: Vec<cpal::Device> = host.output_devices().map(|i| i.collect()).unwrap_or_default();
    if choice != "auto" {
        if let Some(d) = all.iter().find(|d| name_of(d) == choice) {
            return Some(d.clone());
        }
    }
    match default {
        Some(d) if !is_controller(&name_of(&d)) => Some(d),
        d => all.into_iter().find(|x| !is_controller(&name_of(x))).or(d),
    }
}

fn run(out: AudioOut, stop: &AtomicBool) {
    let host = cpal::default_host();
    let failed = Arc::new(AtomicBool::new(false));
    let mut current: Option<(String, cpal::Stream)> = None;
    let mut last_check = Instant::now() - Duration::from_secs(10);
    let mut said_none = false;
    while !stop.load(Ordering::Relaxed) {
        let reopen = REOPEN.swap(false, Ordering::Relaxed) || failed.swap(false, Ordering::Relaxed);
        if reopen || current.is_none() || last_check.elapsed() >= Duration::from_secs(2) {
            last_check = Instant::now();
            // Device list for the menu.
            let names: Vec<String> = crate::bg_work::timed("sound device list", || {
                host.output_devices().map(|i| i.map(|d| name_of(&d)).filter(|n| !n.is_empty()).collect()).unwrap_or_default()
            });
            let choice = {
                let mut o = options();
                o.devices = names;
                o.device.clone()
            };
            let want = crate::bg_work::timed("sound device pick", || pick(&host, &choice));
            let want_name = want.as_ref().map(name_of);
            let same = matches!((&current, &want_name), (Some((a, _)), Some(b)) if a == b);
            if reopen || !same {
                current = None; // close the old stream first
                match want {
                    Some(dev) => match open(&dev, out.clone(), failed.clone()) {
                        Ok(s) => {
                            let n = name_of(&dev);
                            println!("reforged: audio on \"{n}\" ({})", device_label(&choice));
                            options().playing = n.clone();
                            current = Some((n, s));
                            said_none = false;
                        }
                        Err(e) => {
                            eprintln!("reforged: audio device \"{}\": {e}", name_of(&dev));
                            options().playing.clear();
                        }
                    },
                    None => {
                        if !said_none {
                            eprintln!("reforged: no audio output device; running without sound");
                            said_none = true;
                        }
                        options().playing.clear();
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn open(device: &cpal::Device, out: AudioOut, failed: Arc<AtomicBool>) -> Result<cpal::Stream, String> {
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.config();
    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(device, config.clone(), out, failed),
        cpal::SampleFormat::I16 => build::<i16>(device, config.clone(), out, failed),
        cpal::SampleFormat::I32 => build::<i32>(device, config.clone(), out, failed),
        cpal::SampleFormat::U16 => build::<u16>(device, config.clone(), out, failed),
        other => return Err(format!("sample format {other} not supported")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    println!("reforged: audio {} Hz, {} channels ({format})", config.sample_rate, config.channels);
    Ok(stream)
}

fn build<T>(device: &cpal::Device, config: cpal::StreamConfig, out: AudioOut, failed: Arc<AtomicBool>) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(config.channels).max(1);
    let mut rs = Resampler::new(out, RATE, config.sample_rate);
    device.build_output_stream(
        config,
        move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
            for dst in data.chunks_mut(channels) {
                let f = rs.next();
                match dst.len() {
                    1 => dst[0] = T::from_sample((f[0] + f[1]) * 0.5),
                    _ => {
                        dst[0] = T::from_sample(f[0]);
                        dst[1] = T::from_sample(f[1]);
                        for d in &mut dst[2..] {
                            *d = T::from_sample(0.0f32);
                        }
                    }
                }
            }
        },
        move |e| {
            eprintln!("reforged: audio: {e}");
            // Device gone or invalidated: the thread reopens.
            failed.store(true, Ordering::Relaxed);
        },
        None,
    )
}

/// Linear-interpolating rate converter from the game's 48 kHz to the
/// device rate (exact pass-through when they match). The source is a
/// [`Player`], which keeps the sound smooth when the game runs slow.
struct Resampler {
    player: Player,
    /// Real-time music rendered a block at a time (`sor_audio::rtmusic`).
    music: Vec<[f32; 2]>,
    music_at: usize,
    step: f64,
    pos: f64,
    prev: [f32; 2],
    cur: [f32; 2],
}

impl Resampler {
    fn new(out: AudioOut, from: u32, to: u32) -> Self {
        Resampler {
            player: Player::new(out),
            music: vec![[0.0; 2]; 256],
            music_at: 256,
            step: f64::from(from) / f64::from(to.max(1)),
            pos: 0.0,
            prev: [0.0; 2],
            cur: [0.0; 2],
        }
    }

    fn source(&mut self) -> [f32; 2] {
        if self.music_at >= self.music.len() {
            self.music.fill([0.0; 2]);
            sor_audio::rtmusic::render(&mut self.music);
            self.music_at = 0;
        }
        let m = self.music[self.music_at];
        self.music_at += 1;
        let f = self.player.next_frame();
        [f[0] + m[0], f[1] + m[1]]
    }

    /// The next output frame.
    fn next(&mut self) -> [f32; 2] {
        if self.step == 1.0 {
            return self.source();
        }
        while self.pos >= 1.0 {
            self.prev = self.cur;
            self.cur = self.source();
            self.pos -= 1.0;
        }
        let t = self.pos as f32;
        self.pos += self.step;
        [
            self.prev[0] + (self.cur[0] - self.prev[0]) * t,
            self.prev[1] + (self.cur[1] - self.prev[1]) * t,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_round_trip() {
        let mut o = AudioOptions::default();
        o.parse("device = Speakers (Realtek)\nmusic = 40\nvoice=150\n");
        assert_eq!(o.device, "Speakers (Realtek)");
        assert!((o.volume[1] - 0.4).abs() < 1e-6);
        assert_eq!(o.volume[3], 1.0);
        let mut p = AudioOptions::default();
        p.parse(&o.to_file());
        assert_eq!(p.device, o.device);
        assert_eq!(p.volume, o.volume);
        o.parse("pad_speaker = both\npad_speaker_volume = 30\n");
        let mut q = AudioOptions::default();
        q.parse(&o.to_file());
        assert_eq!(q.speaker, Speaker::Both);
        assert!((q.speaker_volume - 0.3).abs() < 1e-6);
        assert_eq!(q.spatial, Mode::Off);
        o.parse("audio_3d = hrtf\n");
        assert_eq!(o.spatial, Mode::Hrtf);
        let mut r = AudioOptions::default();
        r.parse(&o.to_file());
        assert_eq!(r.spatial, Mode::Hrtf);
    }

    #[test]
    fn controllers_are_skipped() {
        assert!(is_controller("Speakers (DualSense Wireless Controller)"));
        assert!(is_controller("Headset Earphone (Xbox Controller)"));
        assert!(!is_controller("Speakers (Realtek(R) Audio)"));
        let mut o = AudioOptions::default();
        o.devices = vec!["A".into(), "B".into()];
        o.step_device(1);
        assert_eq!(o.device, "system");
        o.step_device(-1);
        o.step_device(-1);
        assert_eq!(o.device, "B");
    }
}

pub fn reverb_key(m: sor_audio::reverb::Mode) -> &'static str {
    match m {
        sor_audio::reverb::Mode::Modern => "modern",
        sor_audio::reverb::Mode::Ps2 => "ps2",
        sor_audio::reverb::Mode::Off => "off",
    }
}

pub fn reverb_label(m: sor_audio::reverb::Mode) -> &'static str {
    match m {
        sor_audio::reverb::Mode::Modern => "Modern",
        sor_audio::reverb::Mode::Ps2 => "PS2",
        sor_audio::reverb::Mode::Off => "Off",
    }
}
