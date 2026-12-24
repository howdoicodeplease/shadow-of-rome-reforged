//! The frame-rate comparison (`sor-boot --rate R`): plays a recorded input
//! as a PC showing R pictures a second would, and logs what each picture
//! shows, so that two things can be checked for the "Game step" option:
//!
//! - **the game is the same at any rate**: the hash after every real step
//!   (`--hash-log`) equals the run without pictures in between;
//! - **the pictures move evenly**: no jump when a real step lands and no
//!   step back on the way ([`Report`]).
//!
//! What a picture shows comes from a trial step. [`Method::Whole`] runs the
//! whole game ahead and goes back with the fast rewind: slow, but the full
//! truth to hold a cheaper trial against.

use crate::live::Scope;
use crate::live_camera::{self, Cam, Turn};
use crate::rewind::Rewind;
use crate::Boot;
use sor_platform::pad::PadInput;

/// How the in-between pictures get where the game is going.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// The whole next step, undone by a rewind.
    Whole,
    /// `live.rs`: a wide trial for the first picture of each step, near
    /// ones for the others, as the game does it.
    Live,
}

/// When pictures are drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rate {
    /// Evenly, this many a second.
    Even(f64),
    /// Anything from 1/8 of a step to 1.5 steps apart, the same each run.
    Uneven,
}

impl Rate {
    pub fn parse(v: &str) -> Option<Rate> {
        if v == "uneven" {
            return Some(Rate::Uneven);
        }
        v.parse().ok().filter(|r| (1.0..=2000.0).contains(r)).map(Rate::Even)
    }
}

/// Picture times, in steps from the start.
pub struct Schedule {
    rate: Rate,
    next: f64,
    count: u64,
    rng: u64,
}

impl Schedule {
    pub fn new(rate: Rate) -> Schedule {
        let mut s = Schedule { rate, next: 0.0, count: 0, rng: 0x2545_f491_4f6c_dd1d };
        s.advance();
        s
    }

    fn advance(&mut self) {
        self.count += 1;
        match self.rate {
            // From the count, so that nothing adds up.
            Rate::Even(r) => self.next = self.count as f64 * 60.0 / r,
            Rate::Uneven => {
                self.rng ^= self.rng << 13;
                self.rng ^= self.rng >> 7;
                self.rng ^= self.rng << 17;
                self.next += 0.125 + 1.375 * (self.rng >> 32) as f64 / u32::MAX as f64;
            }
        }
    }

    /// The pictures between step `n` and the one after: their shares,
    /// 0 < a < 1. (A picture on a whole step shows the step itself.)
    pub fn between(&mut self, n: u64) -> Vec<f32> {
        const EDGE: f64 = 1e-6;
        let mut v = Vec::new();
        while self.next < (n + 1) as f64 - EDGE {
            let a = self.next - n as f64;
            if a > EDGE {
                v.push(a as f32);
            }
            self.advance();
        }
        v
    }
}

/// Recorded input: what is held from which moment on. One change per line,
/// `TIME BUTTONS [RX RY LX LY]`: the time in steps from the start of the
/// run (a fraction is between two steps), the rest in hex as the game's pad
/// has it (sticks 80 = centre); `#` starts a remark.
#[derive(Debug, Clone, Default)]
pub struct Pads(Vec<(f64, PadInput)>);

impl Pads {
    pub fn parse(text: &str) -> Result<Pads, String> {
        let mut v: Vec<(f64, PadInput)> = Vec::new();
        for (i, l) in text.lines().enumerate() {
            let l = l.split('#').next().unwrap_or("").trim();
            if l.is_empty() {
                continue;
            }
            let bad = |what: &str| format!("line {}: {what}", i + 1);
            let mut w = l.split_whitespace();
            let t: f64 = w.next().and_then(|t| t.parse().ok()).ok_or_else(|| bad("time"))?;
            let mut p = PadInput { buttons: w.next().and_then(|b| u16::from_str_radix(b, 16).ok()).ok_or_else(|| bad("buttons"))?, ..Default::default() };
            for (k, x) in w.enumerate() {
                *p.sticks.get_mut(k).ok_or_else(|| bad("too many numbers"))? = u8::from_str_radix(x, 16).map_err(|_| bad("stick"))?;
            }
            if v.last().is_some_and(|l| l.0 >= t) {
                return Err(bad("times must go up"));
            }
            v.push((t, p));
        }
        Ok(Pads(v))
    }

    /// What is held at `t`.
    fn held(&self, t: f64) -> PadInput {
        self.0.iter().rev().find(|x| x.0 <= t).map_or(PadInput::default(), |x| x.1)
    }

    /// What the game gets at `t`, after the step at `after`: what is held,
    /// and every button tapped since (as `reforged`'s `live_input` does).
    fn since(&self, after: f64, t: f64) -> PadInput {
        let mut p = self.held(t);
        let before = self.held(after).buttons;
        p.buttons |= self.0.iter().filter(|x| x.0 > after && x.0 <= t).fold(0, |b, x| b | x.1.buttons) & !before;
        p
    }

    /// Step `n`'s input.
    pub fn step(&self, n: u64) -> PadInput {
        self.since(n as f64 - 1.0, n as f64)
    }

    /// The input for a picture the share `a` after step `n`.
    pub fn at(&self, n: u64, a: f32) -> PadInput {
        self.since(n as f64, n as f64 + a as f64)
    }
}

/// What is followed from picture to picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    pub cam: Option<Cam>,
    pub player: Option<[f32; 3]>,
}

/// The game as it stands.
pub fn seen(boot: &mut Boot) -> Seen {
    let Some(m) = boot.machine() else { return Seen { cam: None, player: None } };
    let mut word = |a: u32| (0..4).fold(0u32, |v, i| v | (m.ram.rd(a + i) as u32) << (8 * i));
    let w = word(crate::coop::PLAYER_SLOTS);
    let player = (w != 0).then(|| [0u32, 4, 8].map(|o| f32::from_bits(word(w + 0x90 + o))));
    Seen { cam: live_camera::read(m), player }
}

/// One picture: its time in steps, and what it shows.
#[derive(Debug, Clone, Copy)]
pub struct Shot {
    pub t: f64,
    pub cam: Option<Cam>,
    pub player: Option<[f32; 3]>,
    /// On a whole step.
    pub real: bool,
}

/// Moves further than this in one step are a cut (warps, spawns).
const PLAYER_CUT: f32 = 150.0;

fn lerp(a: [f32; 3], b: [f32; 3], s: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * s)
}
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] - b[i])
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn len(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}

pub struct RateTest {
    schedule: Schedule,
    pub method: Method,
    rw: Rewind,
    pub shots: Vec<Shot>,
    pub trials: u64,
    pub us: u64,
    /// Steps where no trial could run (the rewind says why).
    pub skipped: u64,
    pub why: String,
    /// Furthest a trial with the real step's own input ended from it:
    /// camera, player, and at which step.
    pub off: (f32, f32, u64),
    /// Every such step that ended elsewhere: step, camera, player.
    pub missed: Vec<(u64, f32, f32)>,
    last: Option<(u64, Seen)>,
    /// The orbit camera's steady turn: a picture has seen its share of the
    /// mouse's part so far; the stick's is a speed.
    pub mouse: Option<crate::OrbitIn>,
    /// Trials get made-up buttons too: a write that is not undone then
    /// shows in the hashes.
    pub noise: bool,
}

impl RateTest {
    pub fn new(rate: Rate, method: Method) -> RateTest {
        RateTest {
            schedule: Schedule::new(rate),
            method,
            rw: Rewind::new(1),
            shots: Vec::new(),
            trials: 0,
            us: 0,
            skipped: 0,
            why: String::new(),
            off: (0.0, 0.0, 0),
            missed: Vec::new(),
            last: None,
            mouse: None,
            noise: false,
        }
    }

    /// The game as it stands, for this method.
    fn here(&self, boot: &mut Boot) -> Seen {
        match self.method {
            Method::Whole => seen(boot),
            Method::Live => {
                boot.live_watch(true);
                let p = boot.drawn();
                Self::of(boot, &p)
            }
        }
    }

    fn of(boot: &mut Boot, p: &crate::live::Poses) -> Seen {
        let player = boot.player_model().and_then(|k| p.models.get(&k)).and_then(|j| j.get(1)).map(|m| [m[3][0], m[3][1], m[3][2]]);
        Seen { cam: p.cam, player }
    }

    /// Where the game is one step on with this pad.
    fn ahead(&mut self, boot: &mut Boot, first: bool, a: f32, pad: PadInput) -> Result<(Seen, Turn), String> {
        let mouse = self.mouse;
        let set = &mut |m: &mut crate::Machine| {
            m.plat.pads.set_input(0, pad);
            if let Some(o) = mouse {
                m.orbit = Some(crate::OrbitIn { yaw: o.yaw * a, pitch: o.pitch * a, ..o });
            }
        };
        match self.method {
            Method::Live => {
                let scope = if first { Scope::Wide } else { Scope::Near };
                if !boot.live_ready() {
                    return Err("not in play".into());
                }
                let (to, _) = boot.live_with(scope, set).ok_or("the trial failed")?;
                Ok((Self::of(boot, &to), to.turn))
            }
            Method::Whole => {
                let key = boot.frames;
                let mut given = (None, None);
                if let Some(m) = boot.machine() {
                    set(m);
                    given = (m.orbit, m.cam_mouse);
                }
                boot.frame();
                let to = seen(boot);
                let turn = match (boot.machine(), to.cam) {
                    (Some(m), Some(c)) => live_camera::turn(m, given.0, given.1, &c),
                    _ => Turn::default(),
                };
                self.rw.load(boot, key)?;
                // SOR_RATE_FAULT=ADDR: a trial that leaves one byte behind,
                // to see that the comparison finds it.
                if let Some(a) = std::env::var("SOR_RATE_FAULT").ok().and_then(|v| u32::from_str_radix(&v, 16).ok()) {
                    if let Some(m) = boot.machine() {
                        let b = m.ram.rd(a);
                        m.ram.wr(a, b ^ 1);
                    }
                }
                Ok((to, turn))
            }
        }
    }

    /// After real step `n` (counted from the start of the run): draws the
    /// pictures up to the next one, with the input as it is at each share.
    pub fn step(&mut self, boot: &mut Boot, n: u64, input: &dyn Fn(f32) -> PadInput) {
        let from = self.here(boot);
        self.shots.push(Shot { t: n as f64, cam: from.cam, player: from.player, real: true });
        // How far the last trial with this step's own input was from it.
        if let Some((k, to)) = self.last.take().filter(|l| l.0 == n) {
            let gap = |a: Option<[f32; 3]>, b: Option<[f32; 3]>| a.zip(b).map_or(0.0, |(a, b)| len(sub(a, b)));
            let c = gap(to.cam.map(|c| c.pos), from.cam.map(|c| c.pos));
            let p = gap(to.player, from.player);
            if c + p > STILL {
                self.missed.push((k, c, p));
            }
            if c + p > self.off.0 + self.off.1 {
                self.off = (c, p, k);
            }
        }
        let shares = self.schedule.between(n);
        if shares.is_empty() {
            return;
        }
        let started = std::time::Instant::now();
        if self.method == Method::Whole {
            if let Err(e) = self.rw.save(boot) {
                self.skipped += 1;
                self.why = e;
                return;
            }
        }
        for (k, a) in shares.into_iter().enumerate() {
            if self.noise {
                let x = (n ^ self.trials << 20).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40;
                let pad = PadInput { buttons: x as u16 & 0x00f0, sticks: [0x80, 0x80, (x >> 8) as u8, (x >> 16) as u8], ..Default::default() };
                if let Err(e) = self.ahead(boot, false, a, pad) {
                    self.why = e;
                }
            }
            match self.ahead(boot, k == 0, a, input(a)) {
                Ok((to, turn)) => {
                    self.trials += 1;
                    self.last = (input(a) == input(1.0) && self.mouse.is_none_or(|o| o.yaw == 0.0 && o.pitch == 0.0)).then_some((n + 1, to));
                    let cam = match (from.cam, to.cam) {
                        (Some(f), Some(t)) => Some(live_camera::at(&f, &t, turn, a)),
                        (f, _) => f,
                    };
                    let player = match (from.player, to.player) {
                        (Some(f), Some(t)) if len(sub(f, t)) < PLAYER_CUT => Some(lerp(f, t, a)),
                        (f, _) => f,
                    };
                    self.shots.push(Shot { t: n as f64 + a as f64, cam, player, real: false });
                }
                Err(e) => {
                    self.skipped += 1;
                    self.why = e;
                }
            }
        }
        self.us += started.elapsed().as_micros() as u64;
    }

    /// One line per picture: time, real or not, camera, player.
    pub fn log(&self) -> String {
        let p = |v: Option<[f32; 3]>| v.map_or("- - -".into(), |v| format!("{:.4} {:.4} {:.4}", v[0], v[1], v[2]));
        let mut s = String::from("t\treal\tkind\tcam\ttarget\tplayer\n");
        for x in &self.shots {
            s += &format!(
                "{:.4}\t{}\t{}\t{}\t{}\t{}\n",
                x.t,
                x.real as u8,
                x.cam.map_or("-".into(), |c| format!("{:?}", c.kind)),
                p(x.cam.map(|c| c.pos)),
                p(x.cam.map(|c| c.target)),
                p(x.player)
            );
        }
        s
    }

    pub fn report(&self) -> String {
        // Steps with a camera cut in them are left out of the camera's paths.
        let real: Vec<&Shot> = self.shots.iter().filter(|s| s.real).collect();
        let cuts: Vec<f64> = real.windows(2).filter(|w| matches!((w[0].cam, w[1].cam), (Some(a), Some(b)) if live_camera::cut(&a, &b, Turn::default()))).map(|w| w[0].t).collect();
        let track = |name: &str, get: &dyn Fn(&Shot) -> Option<[f32; 3]>, cut: f32| {
            let get = |s: &Shot| get(s).filter(|_| s.real || !name.starts_with("camera") || !cuts.contains(&s.t.floor()));
            let v: Vec<(f64, bool, [f32; 3])> = self.shots.iter().filter_map(|s| get(s).map(|p| (s.t, s.real, p))).collect();
            format!("{name}: {}\n", Evenness::of(&v, cut))
        };
        let n = self.trials.max(1);
        let mut s = format!(
            "RATE {} pictures ({} between steps), {:.2} ms each, {} not possible{}\n",
            self.shots.len(),
            self.trials,
            self.us as f64 / n as f64 / 1000.0,
            self.skipped,
            if self.why.is_empty() { String::new() } else { format!(" ({})", self.why) }
        );
        s += &format!("trial against the real step with the same input: camera {:.4}, player {:.4} off at step {}, {} steps off\n", self.off.0, self.off.1, self.off.2, self.missed.len());
        for (k, c, p) in self.missed.iter().take(12) {
            s += &format!("  step {k}: camera {c:.2}, player {p:.2} off\n");
        }
        if !cuts.is_empty() {
            s += &format!("camera cuts in steps {cuts:?}\n");
        }
        s += &track("camera place", &|x| x.cam.map(|c| c.pos), live_camera::CUT_MOVE);
        s += &track("camera target", &|x| x.cam.map(|c| c.target), live_camera::CUT_MOVE);
        s += &track("player", &|x| x.player, PLAYER_CUT);
        s
    }
}

/// How evenly something moves over the pictures, against the straight way
/// between the real steps on either side.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Evenness {
    /// Pictures between steps, and how many of them were in motion.
    pub between: usize,
    pub moving: usize,
    /// Off the straight way: worst distance and its time; and how many were
    /// off by more than half of what the step moved.
    pub worst: f32,
    pub at: f64,
    pub far: usize,
    /// Pictures that went back while both steps around it went on.
    pub back: usize,
    pub back_at: f64,
    /// Cuts (left out of the above).
    pub cuts: usize,
    /// Pictures across a cut that already left the step before.
    pub early: usize,
}

/// Smaller moves than this (game units) are not seen.
const STILL: f32 = 0.05;

impl Evenness {
    pub fn of(v: &[(f64, bool, [f32; 3])], cut: f32) -> Evenness {
        let mut e = Evenness::default();
        let real: Vec<usize> = (0..v.len()).filter(|&i| v[i].1).collect();
        for w in real.windows(2) {
            let (i, j) = (w[0], w[1]);
            if v[j].0 - v[i].0 > 1.5 {
                continue;
            }
            let (from, to) = (v[i].2, v[j].2);
            let way = sub(to, from);
            let shots = &v[i + 1..j];
            if len(way) > cut {
                e.cuts += 1;
                e.early += shots.iter().filter(|s| len(sub(s.2, from)) > STILL).count();
                continue;
            }
            e.between += shots.len();
            if len(way) > STILL {
                e.moving += shots.len();
            }
            for (k, s) in shots.iter().enumerate() {
                let off = len(sub(s.2, lerp(from, to, (s.0 - v[i].0) as f32)));
                if off > e.worst {
                    (e.worst, e.at) = (off, s.0);
                }
                if off > STILL && off > 0.5 * len(way) {
                    e.far += 1;
                }
                // The move into this picture and out of it, along the way.
                let prev = v[i + k].2;
                let next = v[i + k + 2].2;
                if len(way) > STILL && [sub(s.2, prev), sub(next, s.2)].iter().any(|d| dot(*d, way) / len(way) < -STILL) {
                    e.back += 1;
                    e.back_at = s.0;
                }
            }
        }
        e
    }
}

impl std::fmt::Display for Evenness {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} between ({} moving), worst {:.2} off the straight way at {:.2}, {} far off, {} going back{}, {} cuts, {} early",
            self.between,
            self.moving,
            self.worst,
            self.at,
            self.far,
            self.back,
            if self.back > 0 { format!(" (last {:.2})", self.back_at) } else { String::new() },
            self.cuts,
            self.early
        )
    }
}

/// Where two copies of main RAM differ: runs of bytes, at most `most`.
pub fn differences(a: &[u8], b: &[u8], most: usize) -> Vec<(u32, u32)> {
    let mut v: Vec<(u32, u32)> = Vec::new();
    for (p, (x, y)) in a.chunks(4096).zip(b.chunks(4096)).enumerate() {
        if x == y {
            continue;
        }
        for i in (0..x.len()).filter(|&i| x[i] != y[i]) {
            let at = (p * 4096 + i) as u32;
            if let Some(l) = v.last_mut().filter(|l| at - (l.0 + l.1) < 4) {
                l.1 = at + 1 - l.0;
            } else if v.len() == most {
                return v;
            } else {
                v.push((at, 1));
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(rate: Rate, steps: u64) -> Vec<f64> {
        let mut s = Schedule::new(rate);
        (0..steps).flat_map(|n| s.between(n).into_iter().map(move |a| n as f64 + a as f64)).collect()
    }

    #[test]
    fn pictures_come_at_the_rate() {
        assert!(all(Rate::Even(60.0), 100).is_empty());
        assert!(all(Rate::Even(30.0), 100).is_empty());
        // One between every two steps, always half way, without drift.
        let v = all(Rate::Even(120.0), 100_000);
        assert_eq!(v.len(), 100_000);
        assert!((v[99_999].fract() - 0.5).abs() < 1e-4);
        assert_eq!(all(Rate::Even(240.0), 100).len(), 300);
        // 144: 2.4 a step, of which one in 12 pictures is on a step.
        assert_eq!(all(Rate::Even(144.0), 1000).len(), 2200);
        let u = all(Rate::Uneven, 1000);
        assert_eq!(u, all(Rate::Uneven, 1000));
        assert!(u.windows(2).all(|w| w[1] > w[0]));
    }

    fn path(f: impl Fn(f64) -> f32) -> Vec<(f64, bool, [f32; 3])> {
        (0..40).map(|i| (i as f64 / 4.0, i % 4 == 0, [f(i as f64 / 4.0), 0.0, 0.0])).collect()
    }

    #[test]
    fn faults_are_seen() {
        let good = Evenness::of(&path(|t| t as f32 * 4.0), 100.0);
        assert_eq!((good.back, good.far, good.moving), (0, 0, 27));
        assert!(good.worst < 1e-3);
        // A picture that shows the step before again: a step back.
        let stale = Evenness::of(&path(|t| if t == 2.75 { 8.0 } else { t as f32 * 4.0 }), 100.0);
        assert_eq!(stale.at, 2.75);
        assert!(stale.back > 0 && stale.far == 1);
        // Pictures that run ahead and snap back on the step.
        let ahead = Evenness::of(&path(|t| (t as f32 + 1.5 * t.fract() as f32) * 4.0), 100.0);
        assert!(ahead.back > 0);
        // A cut: nothing may leave the step before it.
        let cut = Evenness::of(&path(|t| if t < 3.0 { 0.0 } else { 500.0 }), 100.0);
        assert_eq!((cut.cuts, cut.early), (1, 0));
        let slide = Evenness::of(&path(|t| if t < 2.5 { 0.0 } else { 500.0 }), 100.0);
        assert_eq!((slide.cuts, slide.early), (1, 2));
    }

    #[test]
    fn recorded_input() {
        let p = Pads::parse("0 0\n3 4000 80 80 00 80 # run\n5.25 4020 80 80 00 80\n5.5 4000\n").unwrap();
        assert_eq!(p.step(2).buttons, 0);
        assert_eq!((p.step(3).buttons, p.step(3).sticks), (0x4000, [0x80, 0x80, 0, 0x80]));
        // The short tap shows from its moment on and reaches step 6 alone.
        assert_eq!([p.at(5, 0.1), p.at(5, 0.3), p.at(5, 0.9), p.step(6), p.step(7)].map(|p| p.buttons), [0x4000, 0x4020, 0x4020, 0x4020, 0x4000]);
        assert!(Pads::parse("2 0\n1 0").is_err() && Pads::parse("1 zz").is_err());
    }

    #[test]
    fn differences_are_grouped() {
        let a = vec![0u8; 8192];
        let mut b = a.clone();
        b[10..14].fill(1);
        b[5000] = 1;
        assert_eq!(differences(&a, &b, 9), vec![(10, 4), (5000, 1)]);
        assert_eq!(differences(&a, &b, 1).len(), 1);
    }
}
