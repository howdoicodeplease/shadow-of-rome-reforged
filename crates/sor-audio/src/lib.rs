//! PC-native sound for Shadow of Rome.
//!
//! The game drives its sound through modules on the PS2's IOP: the Capcom
//! sound driver (`SNDDRVHD.IRX`, effects and banks) and the CMS stream
//! player (`CMS_IOP.IRX`, music, voice and movie sound). Nothing here
//! emulates the IOP. [`SoundIop`] answers the same SIF RPC calls those
//! modules answered, with host implementations of what each call meant,
//! and mixes the result to 48 kHz stereo once per sim tick. The host's
//! audio device takes the frames from an [`AudioOut`].
//!
//! The sim stays deterministic: everything the game can observe (RPC
//! replies, stream status) moves only with RPC calls and sim ticks, never
//! with the audio device.

#![forbid(unsafe_code)]

pub mod adpcm;
mod beside;
pub mod cms;
pub mod mix;
pub mod reverb;
pub mod rtmusic;
pub mod out;
pub mod snddrv;
pub mod spatial;
pub mod spu;
pub mod stretch;
pub mod wav;

pub use out::{AudioOut, RATE};
pub use stretch::Player;

use std::sync::{Arc, Mutex};

use sor_platform::sif::IopServices;
use sor_platform::PagedMem;

/// The three servers of the Capcom sound driver `CpEEInit_RpcClient` binds.
pub const SND_SERVERS: [u32; 3] = [0x7777_7777, 0x7777_7778, 0x7777_7780];

/// The IOP sound modules, on the host.
pub struct SoundIop {
    /// RPC calls answered (all servers).
    pub calls: u64,
    pub cms: cms::Cms,
    /// The sound driver, away on the mixing thread between a tick's vblank
    /// and the game's next sound call.
    snd: beside::Beside<snddrv::SndDrv>,
    /// Mix on a thread of its own (`SOR_MIX_BESIDE=0`: in place).
    beside: bool,
    out: AudioOut,
    /// Sim ticks per second (60, or 50 in the game's PAL mode).
    tick_hz: u32,
    /// Fractional frames carried between ticks.
    carry: u32,
    wav: Option<Arc<Mutex<wav::WavWriter>>>,
}

impl std::fmt::Debug for SoundIop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SoundIop").field("calls", &self.calls).finish_non_exhaustive()
    }
}

impl Default for SoundIop {
    fn default() -> Self {
        Self::new(AudioOut::new())
    }
}

impl SoundIop {
    /// Sound going to `out`. If `SOR_AUDIO_WAV` names a file, everything
    /// mixed is also written there as a WAV file (for headless checks).
    pub fn new(out: AudioOut) -> Self {
        spatial::init_from_env();
        reverb::init_from_env();
        let wav = std::env::var_os("SOR_AUDIO_WAV").and_then(|p| match wav::WavWriter::create(&p) {
            Ok(w) => Some(Arc::new(Mutex::new(w))),
            Err(e) => {
                eprintln!("[audio] cannot write {}: {e}", std::path::Path::new(&p).display());
                None
            }
        });
        SoundIop {
            calls: 0,
            cms: cms::Cms::new(),
            snd: beside::Beside::new(snddrv::SndDrv::new()),
            beside: std::env::var("SOR_MIX_BESIDE").map_or(true, |v| v.trim() != "0"),
            out,
            tick_hz: 60,
            carry: 0,
            wav,
        }
    }

    /// Sets the sim tick rate (60 or 50 Hz).
    pub fn set_tick_hz(&mut self, hz: u32) {
        self.tick_hz = hz.max(1);
    }

    /// The queue the host device reads.
    pub fn output(&self) -> AudioOut {
        self.out.clone()
    }

    /// Frames to mix this tick: 48000 / tick rate, carrying the remainder.
    fn frames_this_tick(&mut self) -> usize {
        let total = RATE + self.carry;
        let n = total / self.tick_hz;
        self.carry = total % self.tick_hz;
        n as usize
    }

    /// Hands the positions the sim recorded to the sound driver. This is a
    /// host-only side channel: nothing here touches RPC replies or game RAM.
    fn drain_sources(&mut self) {
        let records = spatial::take_records();
        if !records.is_empty() {
            let mut snd = self.snd.get();
            for r in records {
                snd.set_source(r);
            }
        }
    }
}

const SNAP_TAG: u32 = u32::from_le_bytes(*b"SND1");

impl IopServices for SoundIop {
    fn save_state(&self, w: &mut sor_platform::Writer) {
        w.section(SNAP_TAG);
        w.u64(self.calls);
        w.u32(self.tick_hz);
        w.u32(self.carry);
        self.cms.save(w);
        self.snd.get().save(w);
    }

    /// Decodes everything before changing anything.
    fn load_state(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        r.section(SNAP_TAG)?;
        let calls = r.u64()?;
        let tick_hz = r.u32()?;
        let carry = r.u32()?;
        let cms = cms::Cms::load(r)?;
        let snd = snddrv::SndDrv::load(r)?;
        self.calls = calls;
        self.tick_hz = tick_hz.max(1);
        self.carry = carry;
        self.cms = cms;
        self.snd.set(snd);
        spatial::discard_records();
        Ok(())
    }

    fn rpc(&mut self, rpc_id: u32, fno: u32, send: &[u8], recv: &mut [u8], ram: &mut PagedMem) {
        self.calls += 1;
        // Positions recorded during this tick reach the driver before the
        // play command built after them.
        self.drain_sources();
        if rpc_id == cms::SERVER {
            self.cms.rpc(fno, send, recv, ram);
            return;
        }
        if SND_SERVERS.contains(&rpc_id) {
            self.snd.get().rpc(rpc_id, fno, send, recv, ram);
        }
    }

    fn vblank(&mut self, ram: &mut PagedMem) {
        // Last tick's mix is in the output queue before this one looks at it.
        drop(self.snd.get());
        self.drain_sources();
        let n = self.frames_this_tick();
        let mut mix = vec![[0i32; 2]; n];
        let mut voices = vec![[0i32; 2]; n];
        // Real-time music: follow the game's music streams first, so the
        // ones played on the device clock stay out of this tick's mix.
        let descs = rtmusic::take_descs();
        let cms = &self.cms;
        // Tick sound between the mix and the speakers: the mix's own
        // queue, then (with a device) the output queue and the player's
        // buffer.
        let ahead = if std::env::var_os("SOR_RTMUSIC_INLINE").is_some() { 0 } else { self.out.queued() + Player::TARGET };
        rtmusic::sync(&descs, |i| cms.stream_info(i), cms.master_volume(), |i| {
            cms.played(i).map(|p| (p, (cms.queued() + ahead) as u32))
        }, n as u32);
        self.cms.render_parts(ram, &mut mix, Some(&mut voices));
        // Core 1's reverb depth: what the game last set, else the game's
        // own area table (after a snapshot load, before it sets it again).
        let depth = reverb::forced_depth().map(|d| [d, d]).or(self.snd.get().effect_depth).unwrap_or_else(|| {
            let (a, b) = reverb::area();
            let d = reverb::area_depth(a, b);
            [d, d]
        });
        // The reverb's stream input: on the PS2 all of core 1's PCM input
        // (music too); the modern mix keeps music dry.
        let streams = match reverb::mode() {
            _ if depth == [0, 0] => Vec::new(),
            reverb::Mode::Ps2 => mix.clone(),
            reverb::Mode::Modern => voices,
            reverb::Mode::Off => Vec::new(),
        };
        let crowd_on = mix::crowd_tick();
        let live = mix::speaker_live();
        // Headless check of the real-time music (`SOR_RTMUSIC_INLINE=1`):
        // play it into this tick's frames, as if the device ran in step.
        let inline = std::env::var_os("SOR_RTMUSIC_INLINE").is_some();
        let (out, wav) = (self.out.clone(), self.wav.clone());
        let mut work = move |snd: &mut snddrv::SndDrv| {
            snd.crowd_on = crowd_on;
            let mut pad = if live { vec![[0i32; 2]; n] } else { Vec::new() };
            snd.render(&mut mix, &mut pad, depth, &streams);
            finish(&mix, &pad, inline, &out, wav.as_deref());
        };
        if self.beside && !inline {
            self.snd.start(work);
        } else {
            work(&mut self.snd.get());
        }
    }
}

/// The mixed tick to the speakers (and the controller's, and the WAV file).
fn finish(mix: &[[i32; 2]], pad: &[[i32; 2]], inline: bool, out: &AudioOut, wav: Option<&Mutex<wav::WavWriter>>) {
    let clamp = |v: i32| v.clamp(-32768, 32767) as i16;
    if !pad.is_empty() {
        let pf: Vec<[i16; 2]> = pad.iter().map(|f| f.map(clamp)).collect();
        mix::speaker_out().push(&pf);
    }
    // Player volumes (host only: the game never sees the mix).
    let master = mix::master();
    let mut frames: Vec<[i16; 2]> = mix.iter().map(|f| f.map(|v| clamp(mix::scale(v, master)))).collect();
    if inline {
        let mut rt = vec![[0f32; 2]; frames.len()];
        rtmusic::render(&mut rt);
        let add = |a: i16, b: f32| clamp(i32::from(a) + (b * 32768.0) as i32);
        for (f, r) in frames.iter_mut().zip(&rt) {
            *f = [add(f[0], r[0]), add(f[1], r[1])];
        }
    }
    if let Some(w) = wav {
        w.lock().unwrap_or_else(|e| e.into_inner()).write(&frames);
    }
    out.push(&frames);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_make_48k() {
        let mut s = SoundIop::default();
        let n: usize = (0..60).map(|_| s.frames_this_tick()).sum();
        assert_eq!(n, 48_000);
        s.set_tick_hz(50);
        let n: usize = (0..50).map(|_| s.frames_this_tick()).sum();
        assert_eq!(n, 48_000);
    }
}
