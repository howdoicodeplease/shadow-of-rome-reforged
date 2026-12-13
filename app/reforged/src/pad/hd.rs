//! HD haptics for a DualSense on USB: its two voice-coil actuators are
//! channels 3 and 4 of the four-channel audio device the pad adds to the
//! PC, so they are played like sound. Cues (see `haptics::cue`) become
//! short waveforms, textured and panned; the game's rumble motors become
//! low tones underneath. Bluetooth has no such channel: there the pad's
//! rumble emulation is used instead.

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use super::haptics::Cue;

const RATE: u32 = 48_000;

/// The waveform generator, shared with the audio callback.
#[derive(Debug, Default)]
pub struct Synth {
    voices: Vec<Voice>,
    /// The game's motors, 0..1 (strong, weak), and their phases.
    strong: f32,
    weak: f32,
    ph_strong: f32,
    ph_weak: f32,
    noise: u32,
}

#[derive(Debug, Clone, Copy)]
struct Voice {
    cue: Cue,
    t: f32,
    ph: f32,
    ph2: f32,
    /// Smoothed noise (for `Cue::soft`).
    lp: f32,
    /// A crackle click's remaining strength.
    click: f32,
}

impl Synth {
    pub fn play(&mut self, c: Cue) {
        if self.voices.len() < 12 {
            self.voices.push(Voice { cue: c, t: 0.0, ph: 0.0, ph2: 0.0, lp: 0.0, click: 0.0 });
        }
    }

    pub fn motors(&mut self, strong: f32, weak: f32) {
        self.strong = strong.clamp(0.0, 1.0);
        self.weak = weak.clamp(0.0, 1.0);
    }

    fn noise(&mut self) -> f32 {
        // xorshift
        let mut x = self.noise.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.noise = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    /// The next (left, right) actuator sample at `rate`.
    pub fn next(&mut self, rate: f32) -> (f32, f32) {
        let dt = 1.0 / rate;
        let tau = std::f32::consts::TAU;
        // Motors: a deep tone for the large motor, a buzz for the small.
        self.ph_strong = (self.ph_strong + 45.0 * dt).fract();
        self.ph_weak = (self.ph_weak + 160.0 * dt).fract();
        let base = (self.ph_strong * tau).sin() * self.strong * 0.8 + (self.ph_weak * tau).sin() * self.weak * 0.4;
        let (mut l, mut r) = (base, base);
        let mut i = 0;
        while i < self.voices.len() {
            let n = self.noise();
            let roll = self.noise();
            let v = &mut self.voices[i];
            let c = v.cue;
            if v.t >= c.len {
                self.voices.swap_remove(i);
                continue;
            }
            // Attack, then an exponential fall.
            let env = (v.t / c.attack.max(0.0005)).min(1.0) * (-5.0 * v.t / c.len).exp();
            // Pitch glides from freq to freq * sweep over the cue.
            let f = c.freq * (1.0 + (c.sweep - 1.0) * (v.t / c.len).min(1.0));
            v.ph = (v.ph + f * dt).fract();
            // Soft noise: one-pole low-pass, made up in level.
            let k = 1.0 - c.soft.clamp(0.0, 0.98);
            v.lp += (n - v.lp) * k;
            let n = v.lp / k.sqrt();
            // Crackle: random sharp clicks that die in a couple of ms.
            if c.crackle > 0.0 && (roll * 0.5 + 0.5) < c.crackle * dt {
                v.click = 1.0;
            }
            v.click *= 0.985;
            let mut s = (v.ph * tau).sin() * (1.0 - c.grit) + n * c.grit + v.click * if v.lp >= 0.0 { 1.0 } else { -1.0 };
            if c.ring > 0.0 {
                v.ph2 = (v.ph2 + c.ring * dt).fract();
                s = s * 0.7 + (v.ph2 * tau).sin() * 0.3;
            }
            let s = s * env * c.amp;
            l += s * (1.0 - c.pan).min(1.0);
            r += s * (1.0 + c.pan).min(1.0);
            v.t += dt;
            i += 1;
        }
        (l.clamp(-1.0, 1.0), r.clamp(-1.0, 1.0))
    }
}

/// The open actuator stream; haptics stop when dropped.
pub struct HdHaptics {
    pub synth: Arc<Mutex<Synth>>,
    _stream: cpal::Stream,
}

impl Drop for HdHaptics {
    fn drop(&mut self) {
        sor_audio::mix::set_speaker_live(false);
    }
}

impl HdHaptics {
    /// Opens the DualSense's audio device, if one is connected by USB.
    pub fn open() -> Option<HdHaptics> {
        let host = cpal::default_host();
        let device = host.output_devices().ok()?.find(|d| {
            d.description().map(|n| is_dualsense(n.name())).unwrap_or(false)
        })?;
        let range = device
            .supported_output_configs()
            .ok()?
            .filter(|c| c.channels() >= 4)
            .find(|c| c.min_sample_rate() <= RATE && RATE <= c.max_sample_rate())?;
        let format = range.sample_format();
        let config: cpal::StreamConfig = range.with_sample_rate(RATE).config();
        let channels = config.channels as usize;
        let synth: Arc<Mutex<Synth>> = Arc::default();
        let s2 = synth.clone();
        // Channels 1 and 2: the pad's speaker / headset jack, fed with the
        // sounds the audio settings send there (`sor_audio::mix::Speaker`).
        let mut speaker = sor_audio::Player::new(sor_audio::mix::speaker_out());
        let err = |e| eprintln!("reforged: HD haptics: {e}");
        let stream = match format {
            cpal::SampleFormat::F32 => device.build_output_stream(
                config,
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| fill(data, channels, &s2, &mut speaker, |v| v),
                err,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_output_stream(
                config,
                move |data: &mut [i16], _: &cpal::OutputCallbackInfo| {
                    fill(data, channels, &s2, &mut speaker, |v| (v * 32767.0) as i16)
                },
                err,
                None,
            ),
            other => {
                eprintln!("reforged: HD haptics: sample format {other} not supported");
                return None;
            }
        };
        let stream = stream.map_err(|e| eprintln!("reforged: HD haptics: {e}")).ok()?;
        stream.play().ok()?;
        println!("reforged: DualSense HD haptics on");
        sor_audio::mix::set_speaker_live(true);
        Some(HdHaptics { synth, _stream: stream })
    }

    pub fn play(&self, c: Cue) {
        self.synth.lock().unwrap_or_else(|e| e.into_inner()).play(c);
    }

    pub fn motors(&self, strong: f32, weak: f32) {
        self.synth.lock().unwrap_or_else(|e| e.into_inner()).motors(strong, weak);
    }
}

fn fill<T: Copy + Default>(
    data: &mut [T],
    channels: usize,
    synth: &Mutex<Synth>,
    speaker: &mut sor_audio::Player,
    conv: impl Fn(f32) -> T,
) {
    let mut s = synth.lock().unwrap_or_else(|e| e.into_inner());
    for frame in data.chunks_mut(channels) {
        let (l, r) = s.next(RATE as f32);
        let sp = speaker.next_frame();
        for (i, d) in frame.iter_mut().enumerate() {
            // 1 and 2: speaker / headphones; 3 and 4: the actuators.
            *d = match i {
                0 => conv(sp[0]),
                1 => conv(sp[1]),
                2 => conv(l),
                3 => conv(r),
                _ => T::default(),
            };
        }
    }
}

fn is_dualsense(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("dualsense") || n.contains("wireless controller")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cues_pan_and_end() {
        let mut s = Synth::default();
        s.play(Cue { freq: 100.0, amp: 1.0, len: 0.05, pan: 1.0, ..Cue::BASE });
        let (mut l, mut r) = (0.0f32, 0.0f32);
        for _ in 0..2500 {
            let (a, b) = s.next(48_000.0);
            l = l.max(a.abs());
            r = r.max(b.abs());
        }
        assert!(r > 0.3 && l < 1e-6, "panned right: {l} {r}");
        assert!(s.voices.is_empty(), "ended after its length");
        assert_eq!(s.next(48_000.0), (0.0, 0.0));
    }

    #[test]
    fn motors_hum() {
        let mut s = Synth::default();
        s.motors(1.0, 0.0);
        let peak = (0..2000).map(|_| s.next(48_000.0).0.abs()).fold(0.0, f32::max);
        assert!(peak > 0.7);
        assert!(is_dualsense("Speakers (DualSense Wireless Controller)"));
        assert!(!is_dualsense("Realtek Speakers"));
    }
}
