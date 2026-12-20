//! 3D audio: where each effect is in the world, rendered binaurally.
//!
//! The game already decides *which* sound plays and how loud it is: on the
//! EE, `classSNDDRV::vol_calculator` (0x228750) turns a sound's world
//! position and the listener into the volume/pan pair the IOP driver sends
//! to the SPU. This module only changes how that sound is heard: a voice
//! with a position recorded for it is mixed as a mono source and placed
//! around the listener with a head-related impulse response (headphones) or
//! with a stereo pan (speakers). Everything else, and the whole path with
//! 3D audio off, is exactly the stereo mix as before.
//!
//! Nothing here can be observed by the game: positions arrive through
//! [`record`] (a host-only side channel fed by machine hooks), the mixer is
//! unchanged when the mode is [`Mode::Off`], and no audio state is added to
//! snapshots.
//!
//! The HRIR set is generated at startup from a small spherical-head model
//! (interaural time and level differences, head shadow, and an
//! elevation-dependent pinna notch). No recorded HRTF data ships with the
//! game. Each voice convolves its mono samples with the two ear filters of
//! its direction (64 taps, shared between voices) and the filters are
//! smoothed between blocks, so moving sources do not click.

use std::collections::BTreeMap;
use std::f32::consts::PI;
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::spu::VOICES;

/// How positioned sounds are heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The original stereo mix, bit for bit.
    Off = 0,
    /// Binaural (HRIR) rendering for headphones.
    Hrtf = 1,
    /// Equal-power stereo panning for speakers.
    Speakers = 2,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Off, Mode::Hrtf, Mode::Speakers];

    pub fn from_u8(v: u8) -> Mode {
        match v {
            1 => Mode::Hrtf,
            2 => Mode::Speakers,
            _ => Mode::Off,
        }
    }

    /// Parses the settings value (`off`, `hrtf`, `speakers`) and the env
    /// spellings (`0`, `1`, `on`).
    pub fn parse(s: &str) -> Mode {
        match s.trim().to_ascii_lowercase().as_str() {
            "hrtf" | "1" | "on" | "headphones" | "binaural" => Mode::Hrtf,
            "speakers" | "speaker" | "pan" => Mode::Speakers,
            _ => Mode::Off,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Hrtf => "hrtf",
            Mode::Speakers => "speakers",
        }
    }
}

static MODE: AtomicU8 = AtomicU8::new(0);

/// Sets how positioned effects are rendered. The environment variable
/// `SOR_AUDIO3D` (for headless tests) wins over settings made later.
pub fn set_mode(m: Mode) {
    if std::env::var_os("SOR_AUDIO3D").is_none() {
        MODE.store(m as u8, Ordering::Relaxed);
    }
}

pub fn mode() -> Mode {
    Mode::from_u8(MODE.load(Ordering::Relaxed))
}

/// True when the 3D path is on. With this false the mixer is the original
/// integer one and output is bit-identical.
pub fn enabled() -> bool {
    mode() != Mode::Off
}

/// Reads `SOR_AUDIO3D` once, at startup.
pub fn init_from_env() {
    if let Ok(v) = std::env::var("SOR_AUDIO3D") {
        MODE.store(Mode::parse(&v) as u8, Ordering::Relaxed);
    }
}

// ---- positions from the sim ----

/// One positional update: the voice channel the game computed a volume for,
/// and the sound direction in the listener's camera space (x right, y up,
/// z forward; normalized).
#[derive(Debug, Clone, Copy)]
pub struct Record {
    pub voice: u8,
    pub dir: [f32; 3],
    pub generation: u64,
}

/// Incremented for every `sdt_extraction` (0x227210) that runs. A voice's
/// position belongs to the request being extracted, so the driver can tell
/// a fresh position from a stale one when a voice is reused.
static GENERATION: AtomicU64 = AtomicU64::new(1);
static RECORDS: Mutex<Vec<Record>> = Mutex::new(Vec::new());

/// A new extraction pass begins (hook on `sdt_extraction`).
pub fn begin_extraction() {
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// Records where voice `voice` is now (hook on `vol_calculator`).
pub fn record(voice: usize, dir: [f32; 3]) {
    if voice >= VOICES {
        return;
    }
    if trace() {
        eprintln!(
            "[audio3d] voice {voice}: dir {:.2} {:.2} {:.2} (gen {})",
            dir[0], dir[1], dir[2], generation()
        );
    }
    let mut q = RECORDS.lock().unwrap_or_else(|e| e.into_inner());
    // The sim drains this every RPC/tick; cap it if a host is not reading.
    if q.len() >= 4 * VOICES {
        return;
    }
    q.push(Record { voice: voice as u8, dir, generation: generation() });
}

/// `SOR_SOUND3D_TRACE=1` logs every recorded position.
fn trace() -> bool {
    static TRACE: OnceLock<bool> = OnceLock::new();
    *TRACE.get_or_init(|| std::env::var_os("SOR_SOUND3D_TRACE").is_some())
}

/// Takes the records pushed since the last call. The sim thread is the only
/// producer and consumer.
pub(crate) fn take_records() -> Vec<Record> {
    std::mem::take(&mut *RECORDS.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Drops records from before a snapshot load.
pub(crate) fn discard_records() {
    RECORDS.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

// ---- VR head ----

/// The headset's head rotation while VR shows the game in both eyes:
/// OpenXR orientation (x, y, z, w; x right, y up, z back) relative to the
/// recentred heading, and whether the eyes follow the game camera's pitch.
static HEAD: Mutex<Option<([f32; 4], bool)>> = Mutex::new(None);

/// Sets (or clears, with `None`) the VR head rotation. Host-only, like the
/// records: the game never sees it.
pub fn set_head(q: Option<[f32; 4]>, follow_pitch: bool) {
    let q = q.filter(|q| q.iter().all(|v| v.is_finite()) && q.iter().map(|v| v * v).sum::<f32>() > 1e-6);
    *HEAD.lock().unwrap_or_else(|e| e.into_inner()) = q.map(|q| (q, follow_pitch));
}

/// The VR head rotation, when the headset shows the game in stereo.
pub fn head() -> Option<([f32; 4], bool)> {
    *HEAD.lock().unwrap_or_else(|e| e.into_inner())
}

/// A direction in the base camera's space (x right, y up, z forward) as
/// heard by a head turned by `q` (OpenXR orientation).
pub fn in_head(dir: [f32; 3], q: [f32; 4]) -> [f32; 3] {
    let n = q.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-12);
    // The conjugate rotates base -> head.
    let (u, w) = ([-q[0] / n, -q[1] / n, -q[2] / n], q[3] / n);
    let v = [dir[0], dir[1], -dir[2]];
    let cr = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let t = cr(u, v).map(|c| 2.0 * c);
    let ut = cr(u, t);
    let o = [v[0] + w * t[0] + ut[0], v[1] + w * t[1] + ut[1], v[2] + w * t[2] + ut[2]];
    normalize3([o[0], o[1], -o[2]])
}

// ---- mixing ----

/// A voice's placement for the block being mixed.
#[derive(Clone, Copy)]
struct Placed {
    dir: [f32; 3],
}

/// The HRIR length (about 1.3 ms at 48 kHz: enough for the interaural
/// delay and the first pinna reflections).
const HRIR_LEN: usize = 64;
/// The sphere's sample rate. The mixer runs at 48 kHz.
pub const RATE: u32 = crate::RATE;
/// How quickly the per-voice ear filters follow a moving source, per block
/// (about 50 ms at 60 Hz).
const SMOOTH: f32 = 0.25;

type Hrir = [f32; HRIR_LEN];

struct HrirPoint {
    dir: [f32; 3],
    l: Hrir,
    r: Hrir,
}

/// The generated HRIR set, shared by every voice and built once.
fn points() -> &'static [HrirPoint] {
    static POINTS: OnceLock<Vec<HrirPoint>> = OnceLock::new();
    POINTS.get_or_init(|| {
        let (verts, _) = icosphere(2);
        verts
            .into_iter()
            .map(|dir| {
                let (l, r) = point_hrir(dir);
                HrirPoint { dir, l, r }
            })
            .collect()
    })
}

/// Builds the HRIR set ahead of the first 3D sound. Safe to call repeatedly
/// and from any thread.
pub fn warm() {
    let _ = points();
}

/// The 3D bus: mono voices placed in space, summed in f32.
#[derive(Clone)]
pub struct Spatialiser {
    /// Frames per block (one sim tick: 800 at 60 Hz, 960 at 50 Hz).
    block: usize,
    /// Output of the 3D bus for this block, already summed across voices.
    bus: Vec<(f32, f32)>,
    /// Places recorded by the sound driver, by SPU voice.
    placed: [Option<Placed>; VOICES],
    /// Per voice ear filters, smoothed toward the current direction.
    filters: Vec<(Hrir, Hrir)>,
    /// Per voice mono delay line (the last `HRIR_LEN` samples).
    history: Vec<Hrir>,
    /// Next slot to write in each history.
    hpos: [usize; VOICES],
    /// The filters hold a real direction (not just zeroes).
    started: [bool; VOICES],
    /// Scratch for one voice's mono mix.
    mono: Vec<f32>,
}

impl Default for Spatialiser {
    fn default() -> Self {
        Spatialiser {
            block: 0,
            bus: Vec::new(),
            placed: [None; VOICES],
            filters: vec![([0.0; HRIR_LEN], [0.0; HRIR_LEN]); VOICES],
            history: vec![[0.0; HRIR_LEN]; VOICES],
            hpos: [0; VOICES],
            started: [false; VOICES],
            mono: Vec::new(),
        }
    }
}

impl std::fmt::Debug for Spatialiser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Spatialiser")
            .field("mode", &mode())
            .field("block", &self.block)
            .finish_non_exhaustive()
    }
}

impl Spatialiser {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts a block of `frames` samples. `sources` is the driver's
    /// per-voice table: `(direction, generation)`.
    pub fn begin(&mut self, frames: usize, sources: &[Option<([f32; 3], u64)>; VOICES]) {
        if frames != self.block {
            self.block = frames;
            self.bus = vec![(0.0, 0.0); frames];
            self.mono = vec![0.0; frames];
            for v in 0..VOICES {
                self.started[v] = false;
            }
        } else {
            self.bus.fill((0.0, 0.0));
        }
        let head = head().map(|(q, _)| q);
        for v in 0..VOICES {
            self.placed[v] = sources[v].map(|(dir, _)| Placed { dir: head.map_or(dir, |q| in_head(dir, q)) });
            if let Some(Placed { dir }) = self.placed[v] {
                self.aim(v, dir);
            } else {
                self.started[v] = false;
            }
        }
    }

    /// True when this voice has a position for the block being mixed.
    #[inline]
    pub fn has(&self, voice: usize) -> bool {
        enabled() && self.placed.get(voice).is_some_and(|p| p.is_some())
    }

    /// Moves a voice's ear filters toward `dir` (or sets them on the first
    /// block after silence).
    fn aim(&mut self, voice: usize, dir: [f32; 3]) {
        if mode() != Mode::Hrtf {
            return;
        }
        let (l, r) = mix_hrir(dir);
        let f = &mut self.filters[voice];
        if !self.started[voice] {
            *f = (l, r);
            self.history[voice] = [0.0; HRIR_LEN];
            self.hpos[voice] = 0;
            self.started[voice] = true;
        } else {
            for k in 0..HRIR_LEN {
                f.0[k] += (l[k] - f.0[k]) * SMOOTH;
                f.1[k] += (r[k] - f.1[k]) * SMOOTH;
            }
        }
    }

    /// Mixes one voice's mono samples into the 3D bus.
    pub fn render_voice(&mut self, voice: usize, mono: &[f32]) {
        let Some(Placed { dir }) = self.placed[voice] else { return };
        let n = mono.len().min(self.bus.len());
        if n == 0 {
            return;
        }
        match mode() {
            Mode::Off => {}
            Mode::Speakers => {
                // Equal-power pan, normalized so a centred source keeps
                // the game's own level.
                let x = dir[0].clamp(-1.0, 1.0);
                let theta = (x + 1.0) * (PI * 0.25);
                let (l, r) = (
                    (theta.cos() * std::f32::consts::SQRT_2).min(1.0),
                    (theta.sin() * std::f32::consts::SQRT_2).min(1.0),
                );
                for (i, s) in mono[..n].iter().enumerate() {
                    self.bus[i].0 += s * l;
                    self.bus[i].1 += s * r;
                }
            }
            Mode::Hrtf => {
                if !self.started[voice] {
                    return;
                }
                let (fl, fr) = self.filters[voice];
                let hist = &mut self.history[voice];
                let mut h = self.hpos[voice] & (HRIR_LEN - 1);
                for (i, x) in mono[..n].iter().enumerate() {
                    hist[h] = *x;
                    let mut l = 0.0;
                    let mut r = 0.0;
                    let mut j = h;
                    for k in 0..HRIR_LEN {
                        let s = hist[j];
                        l += s * fl[k];
                        r += s * fr[k];
                        j = (j + HRIR_LEN - 1) & (HRIR_LEN - 1);
                    }
                    self.bus[i].0 += l;
                    self.bus[i].1 += r;
                    h = (h + 1) & (HRIR_LEN - 1);
                }
                self.hpos[voice] = h;
            }
        }
    }

    /// The 3D bus for the block being mixed (f32, same scale as the integer
    /// mix: 32768 = full scale).
    pub fn bus(&self) -> &[(f32, f32)] {
        &self.bus
    }

    /// Renders one SPU voice as a mono source into the 3D bus. `v` advances
    /// exactly once, so the voice's state does not depend on the mode.
    pub fn render_voice_from(
        &mut self,
        voice: usize,
        v: &mut crate::spu::Voice,
        ram: &[u8],
        gain: f32,
    ) {
        if self.block == 0 {
            return;
        }
        let mut mono = std::mem::take(&mut self.mono);
        if mono.len() != self.block {
            mono.resize(self.block, 0.0);
        }
        v.render_mono(ram, &mut mono, gain);
        self.render_voice(voice, &mono);
        self.mono = mono;
    }

    /// The mono signal of the voice last rendered by
    /// [`Spatialiser::render_voice_from`] (game volume applied).
    pub fn last_mono(&self) -> &[f32] {
        &self.mono
    }

    /// Forgets per-voice convolution state (snapshot load).
    pub fn reset(&mut self) {
        *self = Spatialiser { block: self.block, ..Spatialiser::default() };
    }

    /// A new sound starts on this voice: drop the previous sound's tail and
    /// filters so they cannot bleed into it.
    pub(crate) fn reset_voice(&mut self, voice: usize) {
        if let Some(v) = self.started.get_mut(voice) {
            *v = false;
            self.history[voice] = [0.0; HRIR_LEN];
            self.hpos[voice] = 0;
        }
    }
}

/// Interpolates the ear impulse responses for `dir` from the three nearest
/// sphere points (inverse angular distance weights).
fn mix_hrir(dir: [f32; 3]) -> (Hrir, Hrir) {
    let pts = points();
    let mut best = [(0usize, -2.0f32); 3];
    for (i, p) in pts.iter().enumerate() {
        let d = dir[0] * p.dir[0] + dir[1] * p.dir[1] + dir[2] * p.dir[2];
        if d > best[2].1 {
            best[2] = (i, d);
            if best[2].1 > best[1].1 {
                best.swap(1, 2);
                if best[1].1 > best[0].1 {
                    best.swap(0, 1);
                }
            }
        }
    }
    let w = |d: f32| 1.0 / (1.0 - d.clamp(-1.0, 1.0) + 1e-4);
    let ws = [w(best[0].1), w(best[1].1), w(best[2].1)];
    let sum = ws[0] + ws[1] + ws[2];
    let (mut l, mut r) = ([0.0f32; HRIR_LEN], [0.0f32; HRIR_LEN]);
    for (b, wi) in best.iter().zip(ws) {
        let p = &pts[b.0];
        let k = wi / sum;
        for i in 0..HRIR_LEN {
            l[i] += p.l[i] * k;
            r[i] += p.r[i] * k;
        }
    }
    (l, r)
}

// ---- HRIR generation ----

/// The left and right ear impulse responses for one direction (listener
/// space: x right, y up, z forward).
fn point_hrir(dir: [f32; 3]) -> (Hrir, Hrir) {
    let mut l = ear_hrir(dir, -1.0);
    let mut r = ear_hrir(dir, 1.0);
    // Front/back: rear sources are duller in both ears.
    let rear = (-dir[2]).clamp(0.0, 1.0);
    if rear > 0.0 {
        let k = 1.0 - (-2.0 * PI * (6500.0 - 3000.0 * rear) / RATE as f32).exp();
        one_pole(&mut l, k);
        one_pole(&mut r, k);
    }
    // Elevation: a pinna notch whose frequency moves with the source's
    // height (one of the main up/down cues).
    let notch = 7000.0 - 2800.0 * dir[1].clamp(-1.0, 1.0);
    let delay = (RATE as f32 / notch).round() as usize;
    if (1..HRIR_LEN / 2).contains(&delay) {
        for h in [&mut l, &mut r] {
            for n in (delay..HRIR_LEN).rev() {
                h[n] -= 0.30 * h[n - delay];
            }
        }
    }
    normalize(&mut l);
    normalize(&mut r);
    (l, r)
}

/// One ear's response: the head's low-pass for sources on the far side,
/// delayed by the extra path around the head.
fn ear_hrir(dir: [f32; 3], ear: f32) -> Hrir {
    // Angle between the source and this ear (ear at (+/-a, 0, 0)).
    let cos_a = (dir[0] * ear).clamp(-1.0, 1.0);
    // Woodworth-style extra distance around a sphere of radius a.
    let a = 0.0875; // m
    let c = 343.0; // m/s
    let delay = (a / c) * (1.0 - cos_a) * RATE as f32;
    // Head shadow: high frequencies drop as the source moves to the far
    // side.
    let near = (1.0 + cos_a) * 0.5;
    let cutoff = 2200.0 + 15800.0 * near;
    let k = 1.0 - (-2.0 * PI * cutoff / RATE as f32).exp();
    // One-pole impulse response.
    let mut lp = [0.0f32; HRIR_LEN];
    let mut y = 0.0;
    for (n, out) in lp.iter_mut().enumerate() {
        let x = if n == 0 { 1.0 } else { 0.0 };
        y += k * (x - y);
        *out = y;
    }
    // Apply the fractional delay by linear interpolation of the tail.
    let mut h = [0.0f32; HRIR_LEN];
    let di = delay.floor() as usize;
    let frac = delay - delay.floor();
    for n in 0..HRIR_LEN {
        if n >= di {
            let i = n - di;
            h[n] = lp[i] * (1.0 - frac) + lp.get(i + 1).copied().unwrap_or(0.0) * frac;
        }
    }
    normalize(&mut h);
    h
}

fn one_pole(h: &mut Hrir, k: f32) {
    let mut y = 0.0;
    for x in h.iter_mut() {
        y += k * (*x - y);
        *x = y;
    }
}

fn normalize(h: &mut Hrir) {
    let sum: f32 = h.iter().sum();
    if sum.abs() > 1e-6 {
        for x in h.iter_mut() {
            *x /= sum;
        }
    }
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if n > 1e-9 {
        [v[0] / n, v[1] / n, v[2] / n]
    } else {
        [0.0, 0.0, 1.0]
    }
}

/// An icosphere with `subdiv` subdivisions (2 gives 162 points, 320 faces).
fn icosphere(subdiv: u32) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let t = (1.0 + 5.0f32.sqrt()) * 0.5;
    let mut verts: Vec<[f32; 3]> = vec![
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ]
    .into_iter()
    .map(normalize3)
    .collect();
    let mut faces: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..subdiv {
        let mut mid = BTreeMap::new();
        let mut out = Vec::with_capacity(faces.len() * 4);
        for f in &faces {
            let mut m = |a: u32, b: u32| -> u32 {
                let key = if a < b { (a, b) } else { (b, a) };
                if let Some(&i) = mid.get(&key) {
                    return i;
                }
                let va = verts[a as usize];
                let vb = verts[b as usize];
                let v = normalize3([
                    (va[0] + vb[0]) * 0.5,
                    (va[1] + vb[1]) * 0.5,
                    (va[2] + vb[2]) * 0.5,
                ]);
                let i = verts.len() as u32;
                verts.push(v);
                mid.insert(key, i);
                i
            };
            let (a, b, c) = (f[0], f[1], f[2]);
            let ab = m(a, b);
            let bc = m(b, c);
            let ca = m(c, a);
            out.push([a, ab, ca]);
            out.push([b, bc, ab]);
            out.push([c, ca, bc]);
            out.push([ab, bc, ca]);
        }
        faces = out;
    }
    (verts, faces)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mode is process-global; these tests change it.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn energy(h: &[f32]) -> f32 {
        h.iter().map(|s| s * s).sum()
    }

    #[test]
    fn head_turn_moves_sources() {
        let id = in_head([1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]);
        assert!((id[0] - 1.0).abs() < 1e-5);
        // Head turned 90 degrees left (OpenXR: +y rotation): what was ahead
        // is now on the right, and what was on the left is ahead.
        let h = std::f32::consts::FRAC_1_SQRT_2;
        let q = [0.0, h, 0.0, h];
        let a = in_head([0.0, 0.0, 1.0], q);
        assert!((a[0] - 1.0).abs() < 1e-5 && a[2].abs() < 1e-5, "{a:?}");
        let b = in_head([-1.0, 0.0, 0.0], q);
        assert!((b[2] - 1.0).abs() < 1e-5 && b[0].abs() < 1e-5, "{b:?}");
        // Looking up (+x rotation): ahead goes down.
        let c = in_head([0.0, 0.0, 1.0], [h, 0.0, 0.0, h]);
        assert!((c[1] + 1.0).abs() < 1e-5, "{c:?}");
    }

    #[test]
    fn right_source_is_louder_in_the_right_ear() {
        let (l, r) = point_hrir([1.0, 0.0, 0.0]);
        assert!(energy(&r) > energy(&l) * 1.2, "left {}, right {}", energy(&l), energy(&r));
        let (l, r) = point_hrir([-1.0, 0.0, 0.0]);
        assert!(energy(&l) > energy(&r) * 1.2, "left {}, right {}", energy(&l), energy(&r));
    }

    #[test]
    fn front_source_is_equal_in_both_ears() {
        let (l, r) = point_hrir([0.0, 0.0, 1.0]);
        assert_eq!(l, r);
    }

    #[test]
    fn sphere_is_well_formed() {
        let (v, f) = icosphere(2);
        assert_eq!(v.len(), 162);
        assert_eq!(f.len(), 320);
        for p in &v {
            let n = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            assert!((n - 1.0).abs() < 1e-5);
        }
        for face in &f {
            for i in face {
                assert!((*i as usize) < v.len());
            }
            assert!(face[0] != face[1] && face[1] != face[2] && face[0] != face[2]);
        }
        assert_eq!(points().len(), 162);
    }

    fn render(dir: [f32; 3], frames: usize) -> Spatialiser {
        MODE.store(Mode::Hrtf as u8, Ordering::Relaxed);
        let mut s = Spatialiser::new();
        let mut sources = [None; VOICES];
        sources[3] = Some((dir, 1));
        s.begin(frames, &sources);
        let mono: Vec<f32> = (0..frames).map(|i| if i % 32 == 0 { 0.5 } else { 0.0 }).collect();
        s.render_voice(3, &mono);
        s
    }

    #[test]
    fn hrtf_places_a_side_source() {
        let _g = TEST_LOCK.lock().unwrap();
        let s = render([1.0, 0.0, 0.0], 800);
        let l: f32 = s.bus().iter().map(|f| f.0 * f.0).sum();
        let r: f32 = s.bus().iter().map(|f| f.1 * f.1).sum();
        assert!(r > l * 1.5, "right source: left {l}, right {r}");
        let s = render([-1.0, 0.0, 0.0], 800);
        let l: f32 = s.bus().iter().map(|f| f.0 * f.0).sum();
        let r: f32 = s.bus().iter().map(|f| f.1 * f.1).sum();
        assert!(l > r * 1.5, "left source: left {l}, right {r}");
        MODE.store(Mode::Off as u8, Ordering::Relaxed);
    }

    #[test]
    fn a_centred_source_stays_centred() {
        let _g = TEST_LOCK.lock().unwrap();
        let s = render([0.0, 0.0, 1.0], 800);
        let l: f32 = s.bus().iter().map(|f| f.0 * f.0).sum();
        let r: f32 = s.bus().iter().map(|f| f.1 * f.1).sum();
        assert!((l - r).abs() < 0.05 * l.max(r), "left {l}, right {r}");
        MODE.store(Mode::Off as u8, Ordering::Relaxed);
    }

    #[test]
    fn silence_in_silence_out() {
        let _g = TEST_LOCK.lock().unwrap();
        MODE.store(Mode::Hrtf as u8, Ordering::Relaxed);
        let mut s = Spatialiser::new();
        let mut sources = [None; VOICES];
        sources[0] = Some(([0.3, 0.1, 0.9], 1));
        s.begin(64, &sources);
        s.render_voice(0, &[0.0; 64]);
        assert!(s.bus().iter().all(|(l, r)| *l == 0.0 && *r == 0.0));
        MODE.store(Mode::Off as u8, Ordering::Relaxed);
    }

    #[test]
    fn motion_is_smooth() {
        let _g = TEST_LOCK.lock().unwrap();
        MODE.store(Mode::Hrtf as u8, Ordering::Relaxed);
        let mut s = Spatialiser::new();
        for (i, x) in [-1.0f32, -0.5, 0.0, 0.5, 1.0].iter().enumerate() {
            let mut sources = [None; VOICES];
            sources[1] = Some(([*x, 0.0, 0.6], i as u64));
            s.begin(64, &sources);
            let mono = vec![0.1f32; 64];
            s.render_voice(1, &mono);
            assert!(s.bus().iter().all(|(l, r)| l.is_finite() && r.is_finite()));
        }
        MODE.store(Mode::Off as u8, Ordering::Relaxed);
    }

    /// CPU cost of a full tick with every voice in 3D (run with --release
    /// --ignored to see the number). Target: well under 1 ms per tick.
    #[test]
    #[ignore]
    fn cost_48_voices() {
        let _g = TEST_LOCK.lock().unwrap();
        MODE.store(Mode::Hrtf as u8, Ordering::Relaxed);
        let mut s = Spatialiser::new();
        let mut sources = [None; VOICES];
        for (v, src) in sources.iter_mut().enumerate() {
            *src = Some(([(v as f32 / 24.0) - 1.0, 0.1, 0.8], 1));
        }
        let mono = vec![0.1f32; 800];
        s.begin(800, &sources);
        let t = std::time::Instant::now();
        for v in 0..VOICES {
            s.render_voice(v, &mono);
        }
        let us = t.elapsed().as_secs_f64() * 1e6;
        println!("48 voices x 800 frames: {us:.0} us");
        assert!(us < 5000.0, "{us} us");
        MODE.store(Mode::Off as u8, Ordering::Relaxed);
    }
}
