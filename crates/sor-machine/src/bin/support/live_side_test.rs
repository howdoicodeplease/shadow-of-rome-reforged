//! `sor-boot --live-side RATE[:check]`: the pictures between the steps with
//! the trials on threads of their own (`sor_machine::live_cost`).
//! `SOR_SIDE_WIDE=1.4` adds the app's wide-screen hook, which trials run too.
//! - plain: what the host loop pays per 60th (copying, starting, waiting);
//! - `:pace`: on the real clock, how late each picture's places are, with
//!   the game's step 4 ms ahead of nothing (it starts when its 60th comes);
//!   `:pace-own`: the same with the trials in the game's own machine;
//! - `:check2`: as `check` with trials of two steps, whose second end is
//!   compared with the step after the next;
//! - `:check`: every answer against the same trial run in the game's own
//!   machine, bit for bit, and the copies against the game's memory.

use std::time::{Duration, Instant};

use sor_machine::live::{Poses, Scope};
use sor_machine::live_cost::LiveSide;
use sor_machine::Boot;
use sor_platform::pad::PadInput;

pub struct Side {
    rate: Option<f64>,
    check: bool,
    /// Real clock: `Some(true)` = trials beside the game.
    pace: Option<bool>,
    t0: Option<(Instant, f64)>,
    late: Vec<u64>,
    side: Option<LiveSide>,
    next: f64,
    seed: u32,
    /// Host loop: copying, waiting for wide and near answers, real steps.
    sync: Vec<u64>,
    wait: [Vec<u64>; 2],
    run: [Vec<u64>; 2],
    step: Vec<u64>,
    pages: usize,
    /// Steps per trial; second ends and the step each speaks of; how far
    /// they were off per scope: models, models off by more than 1 unit,
    /// worst, cameras, cameras different.
    steps: u32,
    ahead: Vec<(Scope, u64, Poses)>,
    off: [(u64, u64, f32, u64, u64); 2],
    /// Answers compared, different; copies compared, different.
    same: [u64; 4],
    none: u64,
}

/// Bit for bit, as `==` is not where a joint is not a number.
fn same(a: &Poses, b: &Poses) -> bool {
    a == b || format!("{a:?}") == format!("{b:?}")
}

fn line(what: &str, v: &mut [u64]) {
    if v.is_empty() {
        return;
    }
    v.sort_unstable();
    let ms = |x: u64| x as f64 / 1000.0;
    println!("SIDE {what}: {} times, {:.3} ms each, middle {:.3}, worst 1% {:.3}", v.len(), ms(v.iter().sum::<u64>()) / v.len() as f64, ms(v[v.len() / 2]), ms(v[v.len() * 99 / 100]));
}

impl Side {
    pub fn new(spec: &str) -> Side {
        let (r, s) = spec.split_once(':').unwrap_or((spec, ""));
        Side { rate: r.parse().ok(), check: s.starts_with("check"), steps: if s == "check2" { 2 } else { 1 }, ahead: vec![], off: Default::default(), pace: match s { "pace" => Some(true), "pace-own" => Some(false), _ => None }, t0: None, late: vec![], side: None, next: f64::NAN, seed: 1, sync: vec![], wait: [vec![], vec![]], run: [vec![], vec![]], step: vec![], pages: 0, same: [0; 4], none: 0 }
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
        let wide = std::env::var("SOR_SIDE_WIDE").ok().and_then(|v| v.parse().ok());
        if let (None, Some(w), Some(m)) = (&self.side, wide, boot.machine()) {
            // The app's wide view, as its hook gives it to trials too.
            let h = sor_machine::wide_cull::Handle::new();
            h.set(w, 1.0);
            sor_machine::wide_cull::install(m, h);
        }
        let mut side = self.side.take().unwrap_or_else(|| LiveSide::new(boot, || ()).expect("threads"));
        boot.live_fx_watch(true);
        let ready = side.sync(boot);
        self.sync.push(side.last_sync.us);
        self.pages += side.last_sync.pages;
        if self.check && self.sync.len() % 8 == 0 {
            self.same[2] += 1;
            self.same[3] += u64::from(!side.same_as(boot));
        }
        boot.live_watch(self.steps > 1);
        let frame = boot.frames;
        let due: Vec<_> = self.ahead.iter().filter(|a| a.1 == frame).cloned().collect();
        self.ahead.retain(|a| a.1 > frame);
        if ready && !due.is_empty() {
            let now = boot.drawn();
            for (s, _, p) in due {
                let o = &mut self.off[usize::from(s == Scope::Near)];
                for (k, j) in &p.models {
                    let d = now.models.get(k).map_or(f32::INFINITY, |b| j.iter().flatten().flatten().zip(b.iter().flatten().flatten()).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max));
                    o.0 += 1;
                    o.1 += u64::from(d > 1.0);
                    o.2 = o.2.max(if d.is_finite() { d } else { 0.0 });
                }
                o.3 += 1;
                o.4 += u64::from(p.ws != now.ws);
            }
        }
        let n = boot.frames as f64;
        if !(self.next >= n) {
            self.next = n + self.gap();
        }
        let mut first = true;
        while self.next < n + 1.0 {
            self.next += self.gap();
            if !ready {
                continue;
            }
            // The first picture of a 60th needs both answers.
            let scopes: &[Scope] = if first { &[Scope::Wide, Scope::Near] } else { &[Scope::Near] };
            first = false;
            let t = Instant::now();
            // In step with the game's own machine: near follows wide.
            let scopes = if self.check && scopes.len() > 1 { &scopes[..1] } else { scopes };
            for &s in scopes {
                side.start(s, self.steps, Box::new(move |m, _| m.plat.pads.set_input(0, pad)));
            }
            for &s in scopes.iter().rev() {
                let i = usize::from(s == Scope::Near);
                let got = side.take(s);
                if s == scopes[0] {
                    self.wait[i].push(t.elapsed().as_micros() as u64);
                }
                let Some((poses, st)) = got else {
                    self.none += 1;
                    continue;
                };
                self.run[i].push(st.run_us + st.undo_us);
                if let Some(p) = poses.get(1) {
                    self.ahead.push((s, boot.frames + 2, p.clone()));
                }
                if self.check {
                    self.same[0] += 1;
                    let own = boot.live(s, pad);
                    self.same[1] += u64::from(!own.is_some_and(|o| same(&o.0, &poses[0]) && (self.steps > 1 || o.1.skipped == st.skipped && o.1.writes == st.writes)));
                }
            }
        }
        self.side = Some(side);
    }

    pub fn paced(&self) -> bool {
        self.pace.is_some()
    }

    /// One game step with the pictures due before the next, on the clock.
    pub fn step_paced(&mut self, boot: &mut Boot, pad: PadInput) -> sor_machine::FrameOut {
        let beside = self.pace == Some(true);
        let mut side = self.side.take().unwrap_or_else(|| LiveSide::new(boot, || ()).expect("threads"));
        let n = boot.frames as f64;
        let ready = if beside { side.sync(boot) } else { boot.live_ready() };
        let (t0, n0) = *self.t0.get_or_insert((Instant::now(), n));
        let at = |x: f64| t0 + Duration::from_secs_f64((x - n0) / 60.0);
        if !(self.next >= n) {
            self.next = n + self.gap();
        }
        let until = |t: Instant| {
            while Instant::now() < t {
                std::thread::sleep(Duration::from_micros(100));
            }
        };
        let mut wide = !ready;
        // Pictures before the step's time.
        while self.next < n + 1.0 {
            let due = at(self.next);
            self.next += self.gap();
            if beside && !wide {
                wide = side.start(Scope::Wide, 2, Box::new(move |m, _| m.plat.pads.set_input(0, pad)));
            }
            until(due);
            if !ready {
                continue;
            }
            if beside {
                side.start(Scope::Near, 1, Box::new(move |m, _| m.plat.pads.set_input(0, pad)));
                self.none += u64::from(side.take(Scope::Near).is_none());
                let _ = side.try_take(Scope::Wide);
            } else {
                self.none += u64::from(boot.live(if wide { Scope::Near } else { Scope::Wide }, pad).is_none());
                wide = true;
            }
            self.late.push(due.elapsed().as_micros() as u64);
        }
        until(at(n + 1.0));
        let t = Instant::now();
        let out = if beside {
            // Pictures due while the step runs come from the machine beside.
            let (mut next, gap) = (self.next, self.rate.map_or(0.5, |r| 60.0 / r));
            let (mut late, mut none) = (vec![], 0);
            let out = boot.frame_waiting(&mut || {
                let due = at(next);
                if ready && Instant::now() >= due {
                    side.start(Scope::Near, 2, Box::new(move |m, _| m.plat.pads.set_input(0, pad)));
                    none += u64::from(side.take(Scope::Near).is_none());
                    late.push(due.elapsed().as_micros() as u64);
                    next += gap;
                }
            });
            self.next = next;
            self.late.extend(late);
            self.none += none;
            out
        } else {
            boot.frame()
        };
        self.after(t.elapsed());
        self.side = Some(side);
        out
    }

    pub fn after(&mut self, took: Duration) {
        self.step.push(took.as_micros() as u64);
    }
}

impl Drop for Side {
    fn drop(&mut self) {
        println!("SIDE pages copied per step: {:.0}", self.pages as f64 / self.sync.len().max(1) as f64);
        line("real step", &mut self.step);
        line("picture's places ready after its time", &mut self.late);
        line("copy (host loop)", &mut self.sync);
        line("first picture's wait for wide + near", &mut self.wait[0]);
        line("other pictures' wait for near", &mut self.wait[1]);
        line("wide on its thread", &mut self.run[0]);
        line("near on its thread", &mut self.run[1]);
        for (n, o) in ["wide", "near"].iter().zip(self.off) {
            if o.0 > 0 {
                println!("SIDE {n} two steps ahead: {} models, {} off by over 1 unit (worst {:.2}); camera {} times, {} differ", o.0, o.1, o.2, o.3, o.4);
            }
        }
        println!("SIDE no answer {}", self.none);
        if self.check {
            println!("SIDE answers {} compared, {} DIFFER; copies {} compared, {} DIFFER", self.same[0], self.same[1], self.same[2], self.same[3]);
        }
    }
}
