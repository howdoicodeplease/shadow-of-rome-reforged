//! `sor-boot --live RATE[:full]`: asks for the pictures a screen of RATE
//! pictures a second (or `uneven`) would show between the game's steps, and
//! checks them:
//! - a trial leaves main memory, the scratchpad and the pads as they were;
//! - where a trial says everything is heading is where the next real step
//!   ends (the input is the same here).
//!
//! `SOR_LIVE_SWITCH=1`: the input a real step gets arrives in the middle of
//! the 60th before it (`=late`: only with the step). `SHOWN` lines: how far
//! a joint goes from one picture to the next, eased and not, in the steps
//! around a change of input.
//!
//! `SOR_LIVE_PATH=FILE` writes the player's place per picture.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::Duration;

use sor_machine::live::{Poses, Scope};
use sor_machine::live_pose::Ease;
use sor_machine::Boot;
use sor_platform::pad::PadInput;

#[path = "live_fx_check.rs"]
mod fx_check;

pub struct Live {
    rate: Option<f64>,
    first: Scope,
    /// The time of the next picture, in 60ths.
    next: f64,
    seed: u32,
    gap_seed: u32,
    /// Where the last trial of each scope says the next step ends.
    said: Vec<(Scope, Poses)>,
    checks: u64,
    not_undone: u64,
    /// Per scope: trials, their time, undo time, writes.
    cost: BTreeMap<&'static str, (u64, u64, u64, u64)>,
    /// Per scope: steps compared, models compared, models off, worst.
    off: BTreeMap<&'static str, (u64, u64, u64, f32, u64)>,
    missed: BTreeMap<(&'static str, u32), (u64, f32)>,
    skipped: BTreeMap<u32, u32>,
    real: (u64, u64),
    failed: u64,
    who: BTreeMap<u32, [u32; 3]>,
    path: String,
    /// Split views: steps, off, the worst.
    split: (u64, u64, f32),
    switch: Option<bool>,
    pad: PadInput,
    ease: Ease,
    /// The last picture eased and not, and the last change of input.
    last: Option<(Poses, Poses)>,
    changed: u64,
    changes: u64,
    shown: BTreeMap<&'static str, Vec<f32>>,
    show_us: (u64, u64),
    cuts: BTreeMap<u32, u64>,
    fx: fx_check::Check,
}

/// Per model in both: how far its furthest joint moved.
fn moved(a: &Poses, b: &Poses) -> impl Iterator<Item = f32> {
    let v: Vec<f32> = a
        .models
        .iter()
        .filter_map(|(k, p)| {
            let q = b.models.get(k).filter(|q| q.len() == p.len())?;
            Some(p.iter().zip(q).map(|(p, q)| (0..3).map(|c| (p[3][c] - q[3][c]).powi(2)).sum::<f32>().sqrt()).fold(0.0, f32::max))
        })
        .collect();
    v.into_iter()
}

fn name(s: Scope) -> &'static str {
    match s {
        Scope::Full => "full",
        Scope::Wide => "wide",
        Scope::Near => "near",
    }
}

fn hash(b: &[u8]) -> u64 {
    b.chunks_exact(8).fold(0xcbf2_9ce4_8422_2325, |h, c| (h ^ u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(0x100_0000_01b3))
}

fn worst(a: &[[[f32; 4]; 4]], b: &[[[f32; 4]; 4]]) -> f32 {
    if a.len() != b.len() {
        return f32::INFINITY;
    }
    a.iter().flatten().flatten().zip(b.iter().flatten().flatten()).map(|(x, y)| if x.to_bits() == y.to_bits() { 0.0 } else { (x - y).abs().max(f32::MIN_POSITIVE) }).fold(0.0, f32::max)
}

impl Live {
    /// Split screen: every player's place as the last trial had it, against
    /// the step's.
    pub fn views(&mut self, st: &mut sor_machine::coop::State) {
        let said = std::mem::take(&mut st.live_views);
        if said.is_empty() {
            return;
        }
        self.split.0 += 1;
        let d = match sor_machine::coop::views_ahead(&st.views, &said) {
            Some(_) => st.views.iter().zip(&said).flat_map(|(n, t)| (0..3).map(|i| (n.1[i] - t.1[i]).abs())).fold(0.0f32, f32::max),
            None => f32::INFINITY,
        };
        if d > 0.0 {
            self.split.1 += 1;
            self.split.2 = self.split.2.max(d);
        }
    }

    pub fn new(spec: &str) -> Live {
        let (r, s) = spec.split_once(':').unwrap_or((spec, "wide"));
        Live {
            rate: r.parse().ok(),
            first: if s == "full" { Scope::Full } else { Scope::Wide },
            next: f64::NAN,
            seed: 1,
            gap_seed: 7,
            said: Vec::new(),
            checks: 0,
            not_undone: 0,
            cost: BTreeMap::new(),
            off: BTreeMap::new(),
            missed: BTreeMap::new(),
            skipped: BTreeMap::new(),
            real: (0, 0),
            failed: 0,
            who: BTreeMap::new(),
            path: String::new(),
            split: (0, 0, 0.0),
            switch: std::env::var("SOR_LIVE_SWITCH").ok().map(|v| v == "late"),
            pad: PadInput::default(),
            ease: Ease::default(),
            last: None,
            changed: u64::MAX,
            changes: 0,
            shown: BTreeMap::new(),
            show_us: (0, 0),
            cuts: BTreeMap::new(),
            fx: Default::default(),
        }
    }

    fn gap(&mut self) -> f64 {
        match self.rate {
            Some(r) => 60.0 / r,
            None => {
                self.seed = self.seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                0.12 + f64::from(self.seed >> 16 & 0x7fff) / 32768.0 * 1.3
            }
        }
    }

    /// The pictures between the last step and the one about to run.
    pub fn before(&mut self, boot: &mut Boot, pad: PadInput) {
        boot.live_watch(true);
        boot.live_fx_watch(std::env::var_os("SOR_LIVE_FX").is_some());
        let n = boot.frames as f64;
        if !(self.next >= n) {
            self.next = n + self.gap();
        }
        self.said.clear();
        let mut wide: Option<Poses> = None;
        let old = std::mem::replace(&mut self.pad, pad);
        if old != pad {
            self.changed = boot.frames;
            self.changes += 1;
        }
        while self.next < n + 1.0 {
            let a = (self.next - n) as f32;
            self.next += self.gap();
            if !boot.live_ready() {
                continue;
            }
            let scope = if wide.is_none() { self.first } else { Scope::Near };
            let check = self.checks % 8 == 0;
            let was = check.then(|| boot.machine().map(|m| (hash(&m.ram.main), hash(&m.ram.spr), m.plat.pads.clone())));
            self.checks += 1;
            let mut input = if self.switch == Some(true) || (self.switch == Some(false) && a < 0.5) { old } else { pad };
            // SOR_LIVE_OTHER=1: other input than the real step gets, as when a
            // button goes down inside the 60th (then poses may differ, the
            // game may not).
            if std::env::var_os("SOR_LIVE_OTHER").is_some() {
                self.gap_seed = self.gap_seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                input.buttons = 1 << (self.gap_seed >> 16 & 15) & !0x0900;
                input.sticks = std::array::from_fn(|i| (self.gap_seed >> (i * 7)) as u8);
            }
            let Some((to, st)) = boot.live(scope, input) else {
                self.failed += 1;
                continue;
            };
            if check && was != Some(boot.machine().map(|m| (hash(&m.ram.main), hash(&m.ram.spr), m.plat.pads.clone()))) {
                self.not_undone += 1;
            }
            let c = self.cost.entry(name(scope)).or_default();
            *c = (c.0 + 1, c.1 + st.run_us, c.2 + st.undo_us, c.3 + st.writes as u64);
            self.who.extend(st.who);
            for (k, v) in st.skipped {
                *self.skipped.entry(k).or_default() += v;
            }
            let from = boot.drawn();
            if let (Some(f), Some(t)) = (from.fx.clone(), to.fx.clone()) {
                self.fx.said = Some((f, t));
            }
            if let Some(&pl) = to.models.keys().find(|&&k| Some(k) == boot.player_model()) {
                if let (Some(f), Some(t)) = (from.models.get(&pl), to.models.get(&pl)) {
                    let at = |i: usize| f[1][3][i] + (t[1][3][i] - f[1][3][i]) * a;
                    let _ = writeln!(self.path, "{:.4},{},{:.4},{:.4},{:.4}", n + f64::from(a), name(scope), at(0), at(1), at(2));
                }
            }
            let all = match &wide {
                Some(w) => w.clone().with_near(&to),
                None => to.clone(),
            };
            self.show(boot.frames, &from, &all, a);
            self.said.retain(|s| s.0 != scope);
            if input == pad {
                self.said.push((scope, to));
            }
            wide = Some(all);
        }
    }

    fn show(&mut self, n: u64, from: &Poses, to: &Poses, a: f32) {
        let t = Duration::from_micros(self.show_us.1);
        let t0 = std::time::Instant::now();
        let eased = self.ease.picture(n, from, to, a);
        self.show_us = (self.show_us.0 + 1, (t + t0.elapsed()).as_micros() as u64);
        for k in from.rigs.cuts(&to.rigs) {
            *self.cuts.entry(k).or_default() += 1;
        }
        let plain = Ease::default().picture(n, from, to, a);
        if let Some((e, p)) = &self.last {
            let near = self.changed != u64::MAX && n <= self.changed + 1;
            for (k, a, b) in [("eased", e, &eased), ("plain", p, &plain)] {
                let k = match (k, near) {
                    ("eased", true) => "eased, input changed",
                    ("plain", true) => "plain, input changed",
                    ("eased", false) => "eased, steady",
                    _ => "plain, steady",
                };
                self.shown.entry(k).or_default().extend(moved(a, b).filter(|d| *d > 0.05));
            }
        }
        self.last = Some((eased, plain));
    }

    /// The real step ran: does it end where the trials said?
    pub fn after(&mut self, boot: &mut Boot, took: Duration) {
        self.real = (self.real.0 + 1, self.real.1 + took.as_micros() as u64);
        if !boot.live_ready() {
            self.said.clear();
            self.fx.said = None;
        }
        if let Some((f, t)) = self.fx.said.take() {
            if let Some(now) = boot.drawn().fx {
                self.fx.step(boot.frames, &f, &t, &now);
            }
        }
        let boot_frames = boot.frames;
        let boot_player = boot.player_model();
        for (scope, to) in std::mem::take(&mut self.said) {
            let now = boot.drawn();
            let o = self.off.entry(name(scope)).or_default();
            o.0 += 1;
            for (k, j) in &to.models {
                o.1 += 1;
                let d = now.models.get(k).map_or(f32::INFINITY, |b| worst(j, b));
                if d > 0.0 {
                    o.2 += 1;
                    if d.is_finite() {
                        o.3 = o.3.max(d);
                    }
                    if std::env::var_os("SOR_LIVE_SAY").is_some() {
                        let r = &boot.machine().unwrap().ram.main;
                        let (w, at) = (*k as usize - 0x50, |j: &[[[f32; 4]; 4]]| j.first().map(|m| m[3]));
                        println!("SAY {} {} model {k:#x} off {d} parent {:x?} trial {:?} real {:?}", boot_frames, name(scope), &r[w + 0x384..w + 0x388], at(j), now.models.get(k).and_then(|b| at(b)));
                    }
                    let m = self.missed.entry((name(scope), *k)).or_default();
                    *m = (m.0 + 1, m.1.max(d));
                }
            }
            if worst(&[to.ws, to.wc], &[now.ws, now.wc]) > 0.0 {
                o.4 += 1;
                // How far the player's place moves on the screen (of 512).
                if std::env::var_os("SOR_LIVE_SAY").is_some() {
                    if let Some(p) = boot_player.and_then(|k| now.models.get(&k)).and_then(|j| j.first()).map(|m| m[3]) {
                        let at = |m: &sor_native::items::Mat4| {
                            let v: [f32; 4] = std::array::from_fn(|c| (0..3).map(|r| p[r] * m[r][c]).sum::<f32>() + m[3][c]);
                            [v[0] / v[3], v[1] / v[3]]
                        };
                        let (a, b) = (at(&to.ws), at(&now.ws));
                        println!("CAM {} {boot_frames} {:.3}", name(scope), (a[0] - b[0]).hypot(a[1] - b[1]));
                    }
                }
            }
        }
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.fx.print();
        println!("LIVE real steps {}, {:.2} ms each", self.real.0, self.real.1 as f64 / 1000.0 / self.real.0.max(1) as f64);
        println!("SHOWN {} pictures, {:.3} ms each; input changes {}", self.show_us.0, self.show_us.1 as f64 / 1000.0 / self.show_us.0.max(1) as f64, self.changes);
        for (k, v) in &mut self.shown {
            v.sort_by(f32::total_cmp);
            let q = |x: f64| v.get(((v.len().max(1) - 1) as f64 * x) as usize).copied().unwrap_or(0.0);
            println!("SHOWN {k:22} {:6} moves: p50 {:.2} p99 {:.2} p99.9 {:.2} max {:.2}", v.len(), q(0.5), q(0.99), q(0.999), q(1.0));
        }
        println!("SHOWN held across a cut (model x pictures): {:x?}", self.cuts);
        for (k, c) in &self.cost {
            let n = c.0.max(1) as f64;
            println!("LIVE {k}: {} trials, {:.2} ms to run, {:.2} ms to undo, {:.0} writes each", c.0, c.1 as f64 / 1000.0 / n, c.2 as f64 / 1000.0 / n, c.3 as f64 / n);
        }
        println!("LIVE undo: {} checked, {} NOT put back; {} trials failed", self.checks.div_ceil(8), self.not_undone, self.failed);
        for (k, o) in &self.off {
            println!("LIVE {k} against the real step: {} steps, {} models, {} differ (worst {:.4}), camera differs in {}", o.0, o.1, o.2, o.3, o.4);
        }
        if self.split.0 > 0 {
            println!("LIVE split views against the real step: {} steps, {} differ (worst {:.4})", self.split.0, self.split.1, self.split.2);
        }
        let mut v: Vec<_> = self.missed.iter().collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1 .0));
        for ((s, k), (n, d)) in v.into_iter().take(16) {
            println!("LIVE   {s} model {k:#x}: {n} times, worst {d:.4}, drawn by {}", self.who.get(k).map(|w| w.map(sor_machine::describe).join(" < ")).unwrap_or_default());
        }
        for (k, n) in &self.skipped {
            println!("LIVE not called: {} x{n}", sor_machine::describe(*k));
        }
        if let Some(p) = std::env::var_os("SOR_LIVE_PATH") {
            let _ = std::fs::write(p, &self.path);
        }
    }
}
