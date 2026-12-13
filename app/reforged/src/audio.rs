//! The PC's audio device: plays what the game's sound modules (`sor-audio`)
//! mix, 48 kHz stereo, through the system's default output with `cpal`.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use sor_audio::{AudioOut, Player, RATE};

/// Keeps the output stream open; sound stops when dropped.
pub struct AudioDevice {
    _stream: cpal::Stream,
}

/// Opens the default output device and starts pulling from `out`.
/// `None` (with a message) when there is no usable device: the game then
/// runs silent.
pub fn start(out: AudioOut) -> Option<AudioDevice> {
    let host = cpal::default_host();
    let Some(device) = host.default_output_device() else {
        eprintln!("reforged: no audio output device; running without sound");
        return None;
    };
    let supported = match device.default_output_config() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("reforged: audio device: {e}; running without sound");
            return None;
        }
    };
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.config();
    let stream = match format {
        cpal::SampleFormat::F32 => build::<f32>(&device, config.clone(), out),
        cpal::SampleFormat::I16 => build::<i16>(&device, config.clone(), out),
        cpal::SampleFormat::I32 => build::<i32>(&device, config.clone(), out),
        cpal::SampleFormat::U16 => build::<u16>(&device, config.clone(), out),
        other => {
            eprintln!("reforged: audio sample format {other} not supported; running without sound");
            return None;
        }
    };
    let stream = match stream {
        Ok(s) => s,
        Err(e) => {
            eprintln!("reforged: audio stream: {e}; running without sound");
            return None;
        }
    };
    if let Err(e) = stream.play() {
        eprintln!("reforged: audio start: {e}; running without sound");
        return None;
    }
    println!(
        "reforged: audio {} Hz, {} channels ({format})",
        config.sample_rate, config.channels
    );
    Some(AudioDevice { _stream: stream })
}

fn build<T>(device: &cpal::Device, config: cpal::StreamConfig, out: AudioOut) -> Result<cpal::Stream, cpal::Error>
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
        |e| eprintln!("reforged: audio: {e}"),
        None,
    )
}

/// Linear-interpolating rate converter from the game's 48 kHz to the
/// device rate (exact pass-through when they match). The source is a
/// [`Player`], which keeps the sound smooth when the game runs slow.
struct Resampler {
    player: Player,
    step: f64,
    pos: f64,
    prev: [f32; 2],
    cur: [f32; 2],
}

impl Resampler {
    fn new(out: AudioOut, from: u32, to: u32) -> Self {
        Resampler {
            player: Player::new(out),
            step: f64::from(from) / f64::from(to.max(1)),
            pos: 0.0,
            prev: [0.0; 2],
            cur: [0.0; 2],
        }
    }

    fn source(&mut self) -> [f32; 2] {
        self.player.next_frame()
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
