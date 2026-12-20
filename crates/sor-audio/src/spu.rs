//! SPU2 voices on the host: ADPCM sample playback from a model of sound
//! RAM, with pitch, the ADSR envelope and loop points, as the hardware
//! defines them. Output is plain 48 kHz stereo (no reverb).

use crate::adpcm::{Adpcm, BLOCK, FLAG_END, FLAG_REPEAT, FLAG_START, SAMPLES};

/// Bytes of SPU2 sound RAM.
pub const RAM: usize = 2 << 20;
/// Voices on both cores (0-23 core 0, 24-47 core 1).
pub const VOICES: usize = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Phase {
    #[default]
    Off,
    Attack,
    Decay,
    Sustain,
    Release,
}

/// Smooth sound (PC setting, audio.ini `smooth_sound`): voices are
/// resampled to 48 kHz with a 4-point cubic instead of the straight-line
/// blend. Host sound only; the game is unaffected.
static SMOOTH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_smooth(on: bool) {
    SMOOTH.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn smooth() -> bool {
    SMOOTH.load(std::sync::atomic::Ordering::Relaxed)
}

/// One voice's registers and playback state.
#[derive(Debug, Clone, Default)]
pub struct Voice {
    /// VOLL/VOLR (fixed volume, 0x3fff = full).
    pub vol: [i16; 2],
    /// PITCH (0x1000 = 48 kHz).
    pub pitch: u16,
    pub adsr1: u16,
    pub adsr2: u16,
    /// SSA and LSA, byte addresses in sound RAM.
    pub ssa: u32,
    pub lsa: u32,
    /// VMIXL/VMIXR: the voice reaches the dry output.
    pub dry: [bool; 2],
    /// VMIXEL/VMIXER: the voice feeds its core's reverb. Host only (not in
    /// snapshots): after a load it is off until the voice is keyed again.
    pub wet: [bool; 2],
    // Playback.
    nax: u32,
    dec: Adpcm,
    block: [i16; SAMPLES],
    /// Position in the current block, 12-bit fraction.
    pos: u32,
    prev: i16,
    /// The two samples before `prev` (end of the block before last), for
    /// the smooth filter. Not in snapshots: after a load they start at 0.
    prev2: [i16; 2],
    phase: Phase,
    env: i32,
    env_wait: u32,
    lsa_set: bool,
}

impl Voice {
    /// True while the voice sounds (keyed on and not yet silent).
    pub fn active(&self) -> bool {
        self.phase != Phase::Off
    }

    /// ENVX: the envelope level.
    pub fn envx(&self) -> u16 {
        self.env as u16
    }

    pub fn key_on(&mut self, ram: &[u8]) {
        self.nax = self.ssa & !(BLOCK as u32 - 1);
        if !self.lsa_set {
            self.lsa = self.nax;
        }
        self.lsa_set = false;
        self.dec = Adpcm::new();
        self.pos = 0;
        self.prev = 0;
        self.prev2 = [0; 2];
        self.phase = Phase::Attack;
        self.env = 0;
        self.env_wait = 0;
        self.load_block(ram);
    }

    pub fn key_off(&mut self) {
        if self.phase != Phase::Off {
            self.phase = Phase::Release;
            self.env_wait = 0;
        }
    }

    /// Decodes the block at NAX and moves NAX on, following loop flags.
    fn load_block(&mut self, ram: &[u8]) {
        let a = (self.nax as usize) % RAM;
        let b = &ram[a..a + BLOCK];
        let flags = b[1];
        if flags & FLAG_START != 0 {
            self.lsa = self.nax;
        }
        self.dec.block(b, &mut self.block);
        if flags & FLAG_END != 0 {
            self.nax = self.lsa;
            if flags & FLAG_REPEAT == 0 {
                // End without repeat: the voice falls silent after this
                // block (the hardware sets ENDX and mutes it).
                self.phase_after_block_end();
            }
        } else {
            self.nax = (self.nax + BLOCK as u32) % RAM as u32;
        }
    }

    fn phase_after_block_end(&mut self) {
        // Mark for release to zero at once once this block has played.
        self.env_wait = u32::MAX;
    }

    /// One output sample (before volume), or None when the voice is off.
    fn sample(&mut self, ram: &[u8]) -> Option<i32> {
        if self.phase == Phase::Off {
            return None;
        }
        let idx = (self.pos >> 12) as usize;
        let frac = (self.pos & 0xfff) as i32;
        let cur = i32::from(self.block[idx.min(SAMPLES - 1)]);
        let before = if idx == 0 { i32::from(self.prev) } else { i32::from(self.block[idx - 1]) };
        let s = if smooth() {
            // 4-point Hermite (Catmull-Rom) between `before` and `cur`:
            // a cleaner curve than the straight line, with far less of the
            // grainy aliasing low-rate samples get at 48 kHz.
            let at = |k: isize| -> i32 {
                let j = idx as isize + k;
                if j >= 0 {
                    i32::from(self.block[(j as usize).min(SAMPLES - 1)])
                } else if j == -1 {
                    i32::from(self.prev)
                } else {
                    i32::from(self.prev2[((j + 3) as usize).min(1)])
                }
            };
            let (p0, p1, p2, p3) = (at(-2), before, cur, at(1));
            let t = frac as f32 / 4096.0;
            let (a, b, c) = (
                (-p0 + 3 * p1 - 3 * p2 + p3) as f32 * 0.5,
                (2 * p0 - 5 * p1 + 4 * p2 - p3) as f32 * 0.5,
                (p2 - p0) as f32 * 0.5,
            );
            (((a * t + b) * t + c) * t + p1 as f32).round().clamp(-32768.0, 32767.0) as i32
        } else {
            before + (((cur - before) * frac) >> 12)
        };
        let env = self.envelope();
        let out = (s * env) >> 15;
        self.pos += u32::from(self.pitch.min(0x3fff));
        while (self.pos >> 12) as usize >= SAMPLES {
            self.pos -= (SAMPLES as u32) << 12;
            self.prev2 = [self.block[SAMPLES - 3], self.block[SAMPLES - 2]];
            self.prev = self.block[SAMPLES - 1];
            if self.env_wait == u32::MAX {
                self.phase = Phase::Off;
                self.env = 0;
                return Some(out);
            }
            self.load_block(ram);
        }
        Some(out)
    }

    /// Renders the voice as a mono source for the 3D bus. `gain` already
    /// includes the game's volume (the average of its left and right
    /// levels), so the spatialiser only has to place it. A voice that ends
    /// mid-block leaves silence, which lets the spatialiser's convolution
    /// tail ring out naturally.
    pub fn render_mono(&mut self, ram: &[u8], out: &mut [f32], gain: f32) {
        for o in out.iter_mut() {
            *o = self.sample(ram).map_or(0.0, |s| s as f32 * gain);
        }
    }

    /// Advances the ADSR envelope one sample; returns the level.
    fn envelope(&mut self) -> i32 {
        let (exp, dec, shift, step, target): (bool, bool, u32, i32, Option<i32>) = match self.phase {
            Phase::Off => return 0,
            Phase::Attack => (
                self.adsr1 & 0x8000 != 0,
                false,
                u32::from((self.adsr1 >> 10) & 0x1f),
                7 - i32::from((self.adsr1 >> 8) & 3),
                None,
            ),
            Phase::Decay => (true, true, u32::from((self.adsr1 >> 4) & 0xf), -8, None),
            Phase::Sustain => {
                let dec = self.adsr2 & 0x4000 != 0;
                let st = i32::from((self.adsr2 >> 6) & 3);
                (
                    self.adsr2 & 0x8000 != 0,
                    dec,
                    u32::from((self.adsr2 >> 8) & 0x1f),
                    if dec { -8 + st } else { 7 - st },
                    None,
                )
            }
            Phase::Release => (self.adsr2 & 0x20 != 0, true, u32::from(self.adsr2 & 0x1f), -8, Some(0)),
        };
        let _ = target;
        if self.env_wait != u32::MAX {
            if self.env_wait > 0 {
                self.env_wait -= 1;
            } else {
                let mut cycles: u32 = 1 << shift.saturating_sub(11);
                let mut st = step << 11u32.saturating_sub(shift);
                if exp && !dec && self.env > 0x6000 {
                    cycles *= 4;
                }
                if exp && dec {
                    st = st * self.env / 0x8000;
                }
                self.env = (self.env + st).clamp(0, 0x7fff);
                self.env_wait = cycles - 1;
                match self.phase {
                    Phase::Attack if self.env >= 0x7fff => {
                        self.phase = Phase::Decay;
                        self.env_wait = 0;
                    }
                    Phase::Decay => {
                        let sustain = (i32::from(self.adsr1 & 0xf) + 1) * 0x800;
                        if self.env <= sustain {
                            self.phase = Phase::Sustain;
                            self.env_wait = 0;
                        }
                    }
                    Phase::Release if self.env == 0 => self.phase = Phase::Off,
                    _ => {}
                }
            }
        }
        self.env
    }
}

/// Sound RAM and the 48 voices.
#[derive(Clone)]
pub struct Spu {
    pub ram: Vec<u8>,
    pub voices: Vec<Voice>,
}

impl std::fmt::Debug for Spu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Spu").finish_non_exhaustive()
    }
}

impl Default for Spu {
    fn default() -> Self {
        Spu {
            ram: vec![0; RAM],
            voices: vec![Voice::default(); VOICES],
        }
    }
}

impl Spu {
    /// Copies `data` into sound RAM at `addr` (wrapping like the hardware).
    pub fn write(&mut self, addr: u32, data: &[u8]) {
        for (k, &b) in data.iter().enumerate() {
            self.ram[(addr as usize + k) % RAM] = b;
        }
    }

    pub fn key_on(&mut self, v: usize) {
        if let Some(voice) = self.voices.get_mut(v) {
            voice.key_on(&self.ram);
        }
    }

    pub fn key_off(&mut self, v: usize) {
        if let Some(voice) = self.voices.get_mut(v) {
            voice.key_off();
        }
    }

    /// Mixes all voices into `out`.
    pub fn render(&mut self, out: &mut [[i32; 2]]) {
        self.render_split(out, &mut [], &[false; VOICES], None, None, false);
    }

    /// Mixes voices into `out`, except those marked in `side`, which go to
    /// `side_out` (as long as it is; every voice advances the same either
    /// way, so the voices' state does not depend on the split). Voices that
    /// have a 3D position (`spatial.has`) go to the spatial bus instead.
    /// Voices of core 1 (24-47; any voice with `all_cores`) with their
    /// reverb sends on also add to `wet` (when given), at their own volume:
    /// the reverb's input.
    pub fn render_split(
        &mut self,
        out: &mut [[i32; 2]],
        side_out: &mut [[i32; 2]],
        side: &[bool; VOICES],
        spatial: Option<&mut crate::spatial::Spatialiser>,
        wet: Option<&mut [[i32; 2]]>,
        all_cores: bool,
    ) {
        let ram = &self.ram;
        let mut spatial = spatial;
        let mut wet = wet;
        for (i, v) in self.voices.iter_mut().enumerate().filter(|(_, v)| v.active()) {
            let to_side = side[i] && side_out.len() >= out.len();
            let send = (all_cores || i >= VOICES / 2) && (v.wet[0] || v.wet[1]);
            if !to_side && spatial.as_ref().is_some_and(|s| s.has(i)) {
                // The game's own volume still sets loudness; the pan is
                // replaced by the 3D direction, so use the louder channel
                // (the other one is only the pan's loss).
                let gain = i32::from(v.vol[0].max(v.vol[1])) as f32 / 16384.0;
                let s = spatial.as_mut().expect("checked");
                s.render_voice_from(i, v, ram, gain);
                if send {
                    if let Some(w) = wet.as_deref_mut() {
                        // The room hears the voice from no direction.
                        for (o, m) in w.iter_mut().zip(s.last_mono()) {
                            let x = (*m * 0.707) as i32;
                            o[0] += x;
                            o[1] += x;
                        }
                    }
                }
                continue;
            }
            let out: &mut [[i32; 2]] = if to_side { &mut *side_out } else { &mut *out };
            let vl = i32::from(v.vol[0]);
            let vr = i32::from(v.vol[1]);
            let mut w = if send { wet.as_deref_mut() } else { None };
            for (k, o) in out.iter_mut().enumerate() {
                let Some(s) = v.sample(ram) else { break };
                if v.dry[0] {
                    o[0] += (s * vl) >> 14;
                }
                if v.dry[1] {
                    o[1] += (s * vr) >> 14;
                }
                if let Some(w) = w.as_deref_mut().and_then(|w| w.get_mut(k)) {
                    if v.wet[0] {
                        w[0] += (s * vl) >> 14;
                    }
                    if v.wet[1] {
                        w[1] += (s * vr) >> 14;
                    }
                }
            }
        }
    }
}

// ---- snapshot saves ----

impl Phase {
    fn code(self) -> u8 {
        match self {
            Phase::Off => 0,
            Phase::Attack => 1,
            Phase::Decay => 2,
            Phase::Sustain => 3,
            Phase::Release => 4,
        }
    }
    fn from_code(c: u8) -> Result<Self, sor_platform::SnapError> {
        Ok(match c {
            0 => Phase::Off,
            1 => Phase::Attack,
            2 => Phase::Decay,
            3 => Phase::Sustain,
            4 => Phase::Release,
            _ => return Err(sor_platform::SnapError::Invalid("voice phase")),
        })
    }
}

impl Voice {
    fn save(&self, w: &mut sor_platform::Writer) {
        for v in self.vol {
            w.u16(v as u16);
        }
        w.u16(self.pitch);
        w.u16(self.adsr1);
        w.u16(self.adsr2);
        w.u32(self.ssa);
        w.u32(self.lsa);
        w.bool(self.dry[0]);
        w.bool(self.dry[1]);
        w.u32(self.nax);
        self.dec.save(w);
        for s in self.block {
            w.u16(s as u16);
        }
        w.u32(self.pos);
        w.u16(self.prev as u16);
        w.u8(self.phase.code());
        w.i32(self.env);
        w.u32(self.env_wait);
        w.bool(self.lsa_set);
    }
    fn load(r: &mut sor_platform::Reader<'_>) -> Result<Self, sor_platform::SnapError> {
        let mut v = Voice::default();
        v.vol = [r.u16()? as i16, r.u16()? as i16];
        v.pitch = r.u16()?;
        v.adsr1 = r.u16()?;
        v.adsr2 = r.u16()?;
        v.ssa = r.u32()?;
        v.lsa = r.u32()?;
        v.dry = [r.bool()?, r.bool()?];
        v.nax = r.u32()?;
        v.dec = Adpcm::load(r)?;
        for s in &mut v.block {
            *s = r.u16()? as i16;
        }
        v.pos = r.u32()?;
        v.prev = r.u16()? as i16;
        v.phase = Phase::from_code(r.u8()?)?;
        v.env = r.i32()?;
        v.env_wait = r.u32()?;
        v.lsa_set = r.bool()?;
        Ok(v)
    }
}

impl Spu {
    pub(crate) fn save(&self, w: &mut sor_platform::Writer) {
        w.bytes(&self.ram);
        w.len(self.voices.len());
        for v in &self.voices {
            v.save(w);
        }
    }
    pub(crate) fn load(r: &mut sor_platform::Reader<'_>) -> Result<Self, sor_platform::SnapError> {
        let ram = r.bytes()?;
        if ram.len() != RAM {
            return Err(sor_platform::SnapError::Invalid("sound RAM size"));
        }
        let n = r.len(VOICES)?;
        let mut voices = Vec::with_capacity(n);
        for _ in 0..n {
            voices.push(Voice::load(r)?);
        }
        if voices.len() != VOICES {
            return Err(sor_platform::SnapError::Invalid("voice count"));
        }
        Ok(Spu { ram, voices })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A looping tone: one block of a constant level with loop flags.
    fn tone(spu: &mut Spu, at: u32) {
        let mut b = [0x11u8; 16]; // nibbles of 1
        b[0] = 0x00; // filter 0, shift 0: 4096
        b[1] = FLAG_START | FLAG_END | FLAG_REPEAT;
        spu.write(at, &b);
    }

    #[test]
    fn envelope_attacks_and_sustains() {
        let mut spu = Spu::default();
        tone(&mut spu, 0x1000);
        let v = &mut spu.voices[0];
        v.ssa = 0x1000;
        v.pitch = 0x1000;
        v.vol = [0x3fff, 0x3fff];
        v.dry = [true, true];
        v.adsr1 = 0x000f; // fastest attack, sustain level max
        v.adsr2 = 0x0000;
        spu.key_on(0);
        let mut out = vec![[0i32; 2]; 4800];
        spu.render(&mut out);
        assert!(spu.voices[0].active());
        let last = out[4799][0];
        assert!(last > 3000, "{last}");
        spu.key_off(0);
        let mut out = vec![[0i32; 2]; 48000];
        spu.render(&mut out);
        assert!(!spu.voices[0].active());
    }

    #[test]
    fn end_without_repeat_stops() {
        let mut spu = Spu::default();
        let mut b = [0u8; 16];
        b[1] = FLAG_END;
        spu.write(0x2000, &b);
        let v = &mut spu.voices[1];
        v.ssa = 0x2000;
        v.pitch = 0x1000;
        v.adsr1 = 0x000f;
        spu.key_on(1);
        let mut out = vec![[0i32; 2]; 100];
        spu.render(&mut out);
        assert!(!spu.voices[1].active());
    }

    /// With no spatialiser the split path is the original integer mix, bit
    /// for bit (the path 3D audio off takes).
    #[test]
    fn split_without_spatial_is_the_plain_mix() {
        let mut a = Spu::default();
        tone(&mut a, 0x1000);
        let v = &mut a.voices[0];
        v.ssa = 0x1000;
        v.pitch = 0x1000;
        v.vol = [0x2fff, 0x1fff];
        v.dry = [true, true];
        v.adsr1 = 0x000f;
        a.key_on(0);
        let mut b = a.clone();
        let mut plain = vec![[0i32; 2]; 800];
        let mut split = vec![[0i32; 2]; 800];
        a.render(&mut plain);
        b.render_split(&mut split, &mut [], &[false; VOICES], None, None, false);
        assert_eq!(plain, split);
    }
}
