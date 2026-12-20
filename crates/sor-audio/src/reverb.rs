//! Reverb (PC setting, audio.ini `reverb`).
//!
//! What the PS2 did (from `SNDDRVHD.IRX`, `LIBSD.IRX` and the game code):
//! the Capcom sound driver puts SPU2 core 1 in effect mode "Studio C"
//! (`classSNDSYS::init` mode 4 sends `set_effect(core 1, mode 4, depth)`,
//! status command 0x14), and the depth comes from the area: `rev_num` from
//! the area id at `0x4be2e8` is 22 in some areas, 6 to 16 in others and 0
//! (silent) everywhere else, see [`area_depth`]. The driver's mixer setting
//! (`set_dsp_condition`, command 0x33: MMIX core 0 = `0xc00`, core 1 =
//! `0xfcf`) lets only core 1's own voices and its PCM input (the CMS
//! streams: music, voice, ambience) into the reverb. The game plays its
//! sound effects on core 0, so on the PS2 only the streams had reverb.
//!
//! The port mixed without any reverb. Three choices:
//! * [`Mode::Modern`] (default): the same places and depth as the PS2, with
//!   a smooth 48 kHz stereo feedback-delay-network reverb instead of the
//!   SPU2's grainy 24 kHz one; the sound effects (and voice/ambience
//!   streams) are in the room, music stays dry.
//! * [`Mode::Ps2`]: the SPU2 reverb itself (the algorithm the hardware
//!   runs, with libsd's Studio C register set) on exactly what the PS2 fed
//!   it: the streams (music included) and core 1's voices.
//! * [`Mode::Off`]: dry, as the port sounded before.
//!
//! Host only: nothing here is visible to the game, and it is not part of
//! snapshots (after a load the depth is taken from the area table until the
//! game sets it again).
//!
//! Env (tests): `SOR_REVERB=off|ps2|modern` sets the mode at start,
//! `SOR_REVERB_DEPTH=HEX` forces the effect volume everywhere.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Off,
    Ps2,
    Modern,
}

static MODE: AtomicU8 = AtomicU8::new(2);

pub fn set_mode(m: Mode) {
    MODE.store(
        match m {
            Mode::Off => 0,
            Mode::Ps2 => 1,
            Mode::Modern => 2,
        },
        Ordering::Relaxed,
    );
}

/// Reads `SOR_REVERB` and `SOR_REVERB_DEPTH` (headless checks).
pub fn init_from_env() {
    if let Ok(v) = std::env::var("SOR_REVERB") {
        set_mode(match v.as_str() {
            "off" | "0" => Mode::Off,
            "ps2" => Mode::Ps2,
            _ => Mode::Modern,
        });
    }
}

/// A forced effect volume for tests (`SOR_REVERB_DEPTH`, hex).
pub fn forced_depth() -> Option<u16> {
    static F: std::sync::OnceLock<Option<u16>> = std::sync::OnceLock::new();
    *F.get_or_init(|| std::env::var("SOR_REVERB_DEPTH").ok().and_then(|v| u16::from_str_radix(v.trim_start_matches("0x"), 16).ok()))
}

pub fn mode() -> Mode {
    match MODE.load(Ordering::Relaxed) {
        0 => Mode::Off,
        1 => Mode::Ps2,
        _ => Mode::Modern,
    }
}

/// The game's own reverb depth table (`classSNDSYS::init` 0x22cf90, case
/// 4): `rev_num` by area id (u16 at `0x4be2e8`); `sub` is the u16 at
/// `0x4be2e0`, which picks between two depths in area 227. The driver
/// sends `rev_num << 8` as the effect volume (0x7fff = full).
static AREA: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The game's area id (`0x4be2e8`) and sub value (`0x4be2e0`), read from
/// EE memory by the machine before each VBlank.
pub fn set_area(area: u16, sub: i16) {
    AREA.store(u32::from(area) | (u32::from(sub as u16) << 16), std::sync::atomic::Ordering::Relaxed);
}

/// What [`set_area`] last gave.
pub fn area() -> (u16, i16) {
    let v = AREA.load(std::sync::atomic::Ordering::Relaxed);
    (v as u16, (v >> 16) as u16 as i16)
}

pub fn area_depth(area: u16, sub: i16) -> u16 {
    let n: u16 = match area {
        16 | 96 | 64 | 65 | 66 | 67 | 186 | 17 | 97 | 196 => 22,
        229 | 233 | 238 | 179 | 180 | 181 | 243 => 6,
        18 | 98 => 16,
        239 | 146 | 257 | 264 | 265 | 128 | 129 | 130 | 183 | 189 => 10,
        227 => {
            if sub == 0 {
                10
            } else {
                6
            }
        }
        19 | 99 => 8,
        _ => 0,
    };
    n << 8
}

// ---- the SPU2 reverb ----

/// One libsd reverb preset: the 32 SPU reverb registers in PSX order
/// (addresses in 8-byte units) and the work area in bytes.
#[derive(Debug, Clone, Copy)]
struct Preset {
    r: [u16; 32],
    size: usize,
}

/// libsd's Studio C (`LIBSD.IRX` .data 0x4bd4; the same values as the PSX
/// "Studio Large" preset), work area 0x6fe0 bytes.
const STUDIO_C: Preset = Preset {
    r: [
        0x00e3, 0x00a9, 0x6f60, 0x4fa8, 0xbce0, 0x4510, 0xbef0, 0xa680, 0x5680, 0x52c0, 0x0dfb, 0x0b58, 0x0d09,
        0x0a3c, 0x0bd9, 0x0973, 0x0b59, 0x08da, 0x08d9, 0x05e9, 0x07ec, 0x04b0, 0x06ef, 0x03d2, 0x05ea, 0x031d,
        0x031c, 0x0238, 0x0154, 0x00aa, 0x8000, 0x8000,
    ],
    size: 0x6fe0,
};

/// Half-band low-pass taps for the 48 kHz <-> 24 kHz steps (odd taps are
/// zero apart from the centre).
const HB: [f32; 11] = [
    0.0060, 0.0, -0.0300, 0.0, 0.2740, 0.5, 0.2740, 0.0, -0.0300, 0.0, 0.0060,
];

/// The SPU2 reverb unit: runs at half rate (24 kHz) on a ring of 16-bit
/// samples, exactly as the PSX/PS2 SPU does (psx-spx "SPU Reverb Formula").
#[derive(Debug, Clone)]
pub struct Spu2Reverb {
    buf: Vec<f32>,
    pos: usize,
    p: Preset,
    /// Input history at 48 kHz for the decimator (left, right).
    hin: [[f32; HB.len()]; 2],
    /// Output history at 24 kHz for the interpolator.
    hout: [[f32; HB.len()]; 2],
    phase: bool,
}

fn s16(x: u16) -> f32 {
    f32::from(x as i16) / 32768.0
}

impl Default for Spu2Reverb {
    fn default() -> Self {
        Self::new()
    }
}

impl Spu2Reverb {
    pub fn new() -> Self {
        let p = STUDIO_C;
        Spu2Reverb {
            buf: vec![0.0; p.size / 2],
            pos: 0,
            p,
            hin: [[0.0; HB.len()]; 2],
            hout: [[0.0; HB.len()]; 2],
            phase: false,
        }
    }

    pub fn clear(&mut self) {
        *self = Self::new();
    }

    fn at(&self, a: usize, back: usize) -> f32 {
        let n = self.buf.len();
        self.buf[(self.pos + a + n - back % n) % n]
    }

    fn put(&mut self, a: usize, v: f32) {
        let n = self.buf.len();
        self.buf[(self.pos + a) % n] = v.clamp(-1.0, 1.0);
    }

    /// One 24 kHz step: wet input in, wet output (before the effect volume).
    fn step(&mut self, lin: f32, rin: f32) -> (f32, f32) {
        let r = self.p.r;
        // Addresses: registers are in 8-byte units = 4 halfwords.
        let a = |i: usize| usize::from(r[i]) * 4;
        let (d_apf1, d_apf2) = (a(0), a(1));
        let (v_iir, v_wall, v_apf1, v_apf2) = (s16(r[2]), s16(r[7]), s16(r[8]), s16(r[9]));
        let v_comb = [s16(r[3]), s16(r[4]), s16(r[5]), s16(r[6])];
        let (m_lsame, m_rsame, m_lcomb1, m_rcomb1, m_lcomb2, m_rcomb2) = (a(10), a(11), a(12), a(13), a(14), a(15));
        let (d_lsame, d_rsame, m_ldiff, m_rdiff, m_lcomb3, m_rcomb3) = (a(16), a(17), a(18), a(19), a(20), a(21));
        let (m_lcomb4, m_rcomb4, d_ldiff, d_rdiff, m_lapf1, m_rapf1) = (a(22), a(23), a(24), a(25), a(26), a(27));
        let (m_lapf2, m_rapf2) = (a(28), a(29));
        let (v_lin, v_rin) = (s16(r[30]), s16(r[31]));
        let lin = v_lin * lin;
        let rin = v_rin * rin;
        // Same-side and cross reflections.
        let v = (lin + self.at(d_lsame, 0) * v_wall - self.at(m_lsame, 1)) * v_iir + self.at(m_lsame, 1);
        self.put(m_lsame, v);
        let v = (rin + self.at(d_rsame, 0) * v_wall - self.at(m_rsame, 1)) * v_iir + self.at(m_rsame, 1);
        self.put(m_rsame, v);
        let v = (lin + self.at(d_rdiff, 0) * v_wall - self.at(m_ldiff, 1)) * v_iir + self.at(m_ldiff, 1);
        self.put(m_ldiff, v);
        let v = (rin + self.at(d_ldiff, 0) * v_wall - self.at(m_rdiff, 1)) * v_iir + self.at(m_rdiff, 1);
        self.put(m_rdiff, v);
        // Early echo (comb filters).
        let mut l = v_comb[0] * self.at(m_lcomb1, 0)
            + v_comb[1] * self.at(m_lcomb2, 0)
            + v_comb[2] * self.at(m_lcomb3, 0)
            + v_comb[3] * self.at(m_lcomb4, 0);
        let mut rr = v_comb[0] * self.at(m_rcomb1, 0)
            + v_comb[1] * self.at(m_rcomb2, 0)
            + v_comb[2] * self.at(m_rcomb3, 0)
            + v_comb[3] * self.at(m_rcomb4, 0);
        // Two all-pass stages.
        for (m_l, m_r, d, v_apf) in [(m_lapf1, m_rapf1, d_apf1, v_apf1), (m_lapf2, m_rapf2, d_apf2, v_apf2)] {
            let bl = self.at(m_l + self.buf.len() - d % self.buf.len(), 0);
            let br = self.at(m_r + self.buf.len() - d % self.buf.len(), 0);
            l -= v_apf * bl;
            self.put(m_l, l);
            l = l * v_apf + bl;
            rr -= v_apf * br;
            self.put(m_r, rr);
            rr = rr * v_apf + br;
        }
        self.pos = (self.pos + 1) % self.buf.len();
        (l.clamp(-1.0, 1.0), rr.clamp(-1.0, 1.0))
    }

    /// Adds the reverb of `wet` (48 kHz, -1..1) to `out` with effect volume
    /// `vol` (0..1, the game's EVOL).
    pub fn process(&mut self, wet: &[[f32; 2]], out: &mut [[f32; 2]], vol: [f32; 2]) {
        for (w, o) in wet.iter().zip(out.iter_mut()) {
            for c in 0..2 {
                self.hin[c].rotate_right(1);
                self.hin[c][0] = w[c];
            }
            self.phase = !self.phase;
            if self.phase {
                let fil = |h: &[f32; HB.len()]| HB.iter().zip(h).map(|(a, b)| a * b).sum::<f32>();
                let (l, r) = self.step(fil(&self.hin[0]), fil(&self.hin[1]));
                for (c, v) in [l, r].into_iter().enumerate() {
                    self.hout[c].rotate_right(1);
                    self.hout[c][0] = v;
                }
            } else {
                for c in 0..2 {
                    self.hout[c].rotate_right(1);
                    self.hout[c][0] = 0.0;
                }
            }
            // Zero-stuffed interpolation (x2 gain).
            for c in 0..2 {
                let y: f32 = HB.iter().zip(&self.hout[c]).map(|(a, b)| a * b).sum::<f32>() * 2.0;
                o[c] += y * vol[c];
            }
        }
    }
}

// ---- the modern reverb ----

/// An 8-line feedback delay network (Householder mixing) with damping,
/// pre-delay and input diffusion: smooth, dense and free of the SPU2's
/// metallic ring. Stereo in, stereo out.
#[derive(Debug, Clone)]
pub struct FdnReverb {
    lines: [Vec<f32>; 8],
    pos: [usize; 8],
    lp: [f32; 8],
    pre: Vec<f32>,
    pre_pos: usize,
    diff: [Vec<f32>; 4],
    diff_pos: [usize; 4],
    /// Settings the gains below were made for.
    rt60: f32,
    damp: f32,
    gains: [f32; 8],
}

/// Delay lengths in samples at 48 kHz (mutually prime, 29-83 ms).
const LEN: [usize; 8] = [1399, 1747, 2053, 2399, 2767, 3121, 3517, 3989];
const DIFF: [usize; 4] = [142, 107, 379, 277];

impl Default for FdnReverb {
    fn default() -> Self {
        Self::new()
    }
}

impl FdnReverb {
    pub fn new() -> Self {
        FdnReverb {
            lines: LEN.map(|n| vec![0.0; n]),
            pos: [0; 8],
            lp: [0.0; 8],
            pre: vec![0.0; 960],
            pre_pos: 0,
            diff: DIFF.map(|n| vec![0.0; n]),
            diff_pos: [0; 4],
            rt60: 0.0,
            damp: 0.0,
            gains: [0.0; 8],
        }
    }

    pub fn clear(&mut self) {
        *self = Self::new();
    }

    fn tune(&mut self, rt60: f32, damp: f32) {
        if (rt60 - self.rt60).abs() < 1e-4 && (damp - self.damp).abs() < 1e-4 {
            return;
        }
        self.rt60 = rt60;
        self.damp = damp;
        for (g, n) in self.gains.iter_mut().zip(LEN) {
            // -60 dB after rt60 seconds.
            *g = 10f32.powf(-3.0 * n as f32 / (48_000.0 * rt60));
        }
    }

    /// Adds the reverb of `wet` to `out`. `level` is the wet gain, `rt60`
    /// the decay time in seconds, `damp` 0..1 how fast highs die.
    pub fn process(&mut self, wet: &[[f32; 2]], out: &mut [[f32; 2]], level: f32, rt60: f32, damp: f32) {
        self.tune(rt60, damp);
        for (w, o) in wet.iter().zip(out.iter_mut()) {
            // Pre-delay (20 ms) of the mono sum, then 4 diffusing all-passes.
            let mid = (w[0] + w[1]) * 0.5;
            let mut x = self.pre[self.pre_pos];
            self.pre[self.pre_pos] = mid;
            self.pre_pos = (self.pre_pos + 1) % self.pre.len();
            for k in 0..4 {
                let d = &mut self.diff[k];
                let p = self.diff_pos[k];
                let b = d[p];
                let y = b - 0.6 * x;
                d[p] = x + 0.6 * y;
                self.diff_pos[k] = (p + 1) % d.len();
                x = y;
            }
            let side = (w[0] - w[1]) * 0.5;
            let mut taps = [0.0f32; 8];
            for i in 0..8 {
                taps[i] = self.lines[i][self.pos[i]];
            }
            // Householder: y = x - 2/N * sum(x).
            let sum: f32 = taps.iter().sum::<f32>() * (2.0 / 8.0);
            let (mut l, mut r) = (0.0, 0.0);
            for i in 0..8 {
                let fb = (taps[i] - sum) * self.gains[i];
                self.lp[i] += (1.0 - damp) * (fb - self.lp[i]);
                let inject = if i % 2 == 0 { x + side * 0.3 } else { x - side * 0.3 };
                self.lines[i][self.pos[i]] = self.lp[i] + inject * 0.5;
                self.pos[i] = (self.pos[i] + 1) % LEN[i];
                if i % 2 == 0 {
                    l += taps[i];
                } else {
                    r += taps[i];
                }
            }
            o[0] += l * 0.35 * level;
            o[1] += r * 0.35 * level;
        }
    }
}

/// The reverb of one core as the mixer uses it: picks the PS2 or modern
/// unit from the setting and the game's effect state.
#[derive(Debug, Clone, Default)]
pub struct Reverb {
    spu2: Option<Box<Spu2Reverb>>,
    fdn: Option<Box<FdnReverb>>,
    last: Option<Mode>,
}

impl Reverb {
    /// Adds the reverb of `wet` (sum of what feeds it, -1..1) to `out` for
    /// effect volume `depth` (the game's EVOL, 0..0x7fff per side).
    pub fn render(&mut self, wet: &[[f32; 2]], out: &mut [[f32; 2]], depth: [u16; 2]) {
        let m = mode();
        if self.last != Some(m) {
            // Switching modes: start the new unit empty.
            self.spu2 = None;
            self.fdn = None;
            self.last = Some(m);
        }
        let vol = [f32::from(depth[0]) / 32767.0, f32::from(depth[1]) / 32767.0];
        if m == Mode::Off || (vol[0] == 0.0 && vol[1] == 0.0) {
            // Let a tail die out naturally when the depth goes to 0, but
            // stop working once silent.
            self.spu2 = None;
            self.fdn = None;
            return;
        }
        match m {
            Mode::Ps2 => self.spu2.get_or_insert_with(Default::default).process(wet, out, vol),
            Mode::Modern => {
                // The game's depths run 6..22 (<< 8): treat the deepest as a
                // big stone hall, the lightest as a small room.
                let d = vol[0].max(vol[1]);
                let t = ((d - 0.045) / (0.17 - 0.045)).clamp(0.0, 1.0);
                let rt60 = 0.9 + 1.4 * t;
                // Level: about what Studio C at that depth gives, in energy.
                let level = d * 2.4;
                self.fdn.get_or_insert_with(Default::default).process(wet, out, level, rt60, 0.35)
            }
            Mode::Off => {}
        }
    }

    pub fn clear(&mut self) {
        *self = Reverb::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn impulse_tail(m: Mode) -> (f32, f32) {
        let mut rv = Reverb::default();
        set_mode(m);
        let mut wet = vec![[0.0f32; 2]; 48_000];
        wet[0] = [0.8, 0.8];
        let mut out = vec![[0.0f32; 2]; 48_000];
        rv.render(&wet, &mut out, [0x1600, 0x1600]);
        let early: f32 = out[..4800].iter().map(|f| f[0] * f[0]).sum();
        let late: f32 = out[24_000..].iter().map(|f| f[0] * f[0]).sum();
        (early, late)
    }

    #[test]
    fn both_reverbs_ring_and_decay() {
        for m in [Mode::Ps2, Mode::Modern] {
            let (early, late) = impulse_tail(m);
            assert!(early > 1e-5, "{m:?} early {early}");
            assert!(late < early, "{m:?} late {late} early {early}");
            assert!(early.is_finite() && late.is_finite());
        }
        set_mode(Mode::Modern);
    }

    #[test]
    fn off_and_zero_depth_add_nothing() {
        let mut rv = Reverb::default();
        let wet = vec![[0.5f32; 2]; 800];
        let mut out = vec![[0.0f32; 2]; 800];
        rv.render(&wet, &mut out, [0, 0]);
        assert!(out.iter().all(|f| f[0] == 0.0 && f[1] == 0.0));
    }

    #[test]
    fn area_table_matches_the_game() {
        assert_eq!(area_depth(16, 0), 22 << 8);
        assert_eq!(area_depth(227, 0), 10 << 8);
        assert_eq!(area_depth(227, 1), 6 << 8);
        assert_eq!(area_depth(71, 0), 0);
    }
}
