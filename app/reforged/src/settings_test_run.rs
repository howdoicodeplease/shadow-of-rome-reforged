//! The game side of the automatic settings test (`crate::settings_test`):
//! with `SOR_SETTINGS_TEST=OUT` the game walks `OUT/plan.txt` one step at a
//! time. For each step it changes the settings through the F1 menu's own
//! code, hands them to the game as closing the menu does, loads the
//! snapshot (`SOR_SETTINGS_SNAP`), runs `SOR_SETTINGS_FRAMES` game frames
//! and reads the shown picture back twice. Results go to
//! `OUT/progress.txt` ("begin N" before a step, "end N STATUS detail"
//! after), pictures to `OUT/shots/NNNN.png`. A step that already has an
//! end line is skipped, so after a crash the parent starts the game again
//! at the next one.

use std::io::Write as _;
use std::path::PathBuf;
use std::time::Instant;

use winit::event_loop::ActiveEventLoop;

use super::Game;
use crate::settings_test::{Plan, State};
use sor_machine::RunState;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Waiting for the game to boot.
    Boot,
    Apply,
    /// Running to the first picture.
    First,
    /// Running to the second picture.
    Second,
    Done,
}

/// Picture numbers: mean brightness, spread, share of black pixels.
#[derive(Debug, Clone, Copy, Default)]
struct Pic {
    mean: f64,
    std: f64,
    black: f64,
    w: u32,
    h: u32,
}

pub(super) struct Child {
    out: PathBuf,
    snapshot: PathBuf,
    frames: u64,
    /// Seconds without the frames before a step counts as stuck.
    stuck: f64,
    plan: Plan,
    rows: Vec<crate::settings_menu::TestRow>,
    done: Vec<bool>,
    step: usize,
    phase: Phase,
    since: Instant,
    at_tick: u64,
    last_gen: u64,
    first: Option<Pic>,
    problems: Vec<String>,
    /// The default settings' picture (step 0), to judge black / blank.
    base: Option<Pic>,
    started: Instant,
}

impl Child {
    pub(super) fn from_env() -> Option<Child> {
        let out = PathBuf::from(std::env::var_os("SOR_SETTINGS_TEST")?);
        let snapshot = PathBuf::from(std::env::var_os("SOR_SETTINGS_SNAP")?);
        let stuck = std::env::var("SOR_SETTINGS_STUCK").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(60.0);
        let frames = std::env::var("SOR_SETTINGS_FRAMES").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(60);
        let plan = match Plan::read(&out.join("plan.txt")) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("settings test: {e}");
                return None;
            }
        };
        let mut done = vec![false; plan.steps.len()];
        let mut base = None;
        if let Ok(t) = std::fs::read_to_string(out.join("progress.txt")) {
            for l in t.lines() {
                let f: Vec<&str> = l.splitn(4, '\t').collect();
                if let ["end", n, _, rest] = f.as_slice() {
                    if let Ok(n) = n.parse::<usize>() {
                        if let Some(d) = done.get_mut(n) {
                            *d = true;
                        }
                        if n == 0 {
                            base = parse_pic(rest);
                        }
                    }
                }
            }
        }
        println!("settings test: {} steps, {} done", plan.steps.len(), done.iter().filter(|&&d| d).count());
        Some(Child {
            out,
            snapshot,
            frames,
            stuck,
            rows: crate::settings_menu::test_rows(),
            step: done.iter().position(|d| !d).unwrap_or(plan.steps.len()),
            plan,
            done,
            phase: Phase::Boot,
            since: Instant::now(),
            at_tick: 0,
            last_gen: 0,
            first: None,
            problems: Vec::new(),
            base,
            started: Instant::now(),
        })
    }

    fn log(&self, line: &str) {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.out.join("progress.txt")) {
            let _ = writeln!(f, "{line}");
            let _ = f.flush();
        }
    }
}

/// The numbers written in an end line, read back ("mean 12.3 std 4.5 black 0.10").
fn parse_pic(s: &str) -> Option<Pic> {
    let w: Vec<&str> = s.split_whitespace().collect();
    let get = |k: &str| w.iter().position(|x| *x == k).and_then(|i| w.get(i + 1)).and_then(|v| v.parse::<f64>().ok());
    Some(Pic { mean: get("mean")?, std: get("std")?, black: get("black")?, w: 0, h: 0 })
}

/// Picture numbers, and a quarter-size copy.
fn measure(w: u32, h: u32, px: &[u8]) -> (Pic, u32, u32, Vec<u8>) {
    let (wu, hu) = (w as usize, h as usize);
    if wu < 4 || hu < 4 || px.len() < wu * hu * 4 {
        return (Pic::default(), 0, 0, Vec::new());
    }
    let (sw, sh) = (wu / 4, hu / 4);
    let mut small = vec![0u8; sw * sh * 4];
    let (mut sum, mut sq, mut black) = (0f64, 0f64, 0f64);
    for y in 0..sh {
        for x in 0..sw {
            let i = ((y * 4 + 2) * wu + x * 4 + 2) * 4;
            let o = (y * sw + x) * 4;
            small[o..o + 3].copy_from_slice(&px[i..i + 3]);
            small[o + 3] = 255;
            let l = (f64::from(px[i]) + f64::from(px[i + 1]) + f64::from(px[i + 2])) / 3.0;
            sum += l;
            sq += l * l;
            if l < 4.0 {
                black += 1.0;
            }
        }
    }
    let n = (sw * sh) as f64;
    let mean = sum / n;
    let std = (sq / n - mean * mean).max(0.0).sqrt();
    (Pic { mean, std, black: black / n, w, h }, sw as u32, sh as u32, small)
}

impl Game {
    pub(super) fn settings_test_step(&mut self, el: &ActiveEventLoop) {
        let Some(t) = self.settings_test.as_ref() else { return };
        let ready = self.gpu.is_some() && self.boot.state == RunState::Running;
        let waited = t.since.elapsed().as_secs_f64();
        match t.phase {
            Phase::Boot if ready && waited >= 8.0 => {
                let t = self.settings_test.as_mut().expect("checked");
                println!("settings test: game up after {:.0} s", t.started.elapsed().as_secs_f64());
                t.phase = Phase::Apply;
            }
            Phase::Apply => self.settings_test_apply(el),
            Phase::First | Phase::Second => self.settings_test_wait(),
            Phase::Done if waited >= 1.0 => el.exit(),
            _ => {}
        }
    }

    fn settings_test_apply(&mut self, _el: &ActiveEventLoop) {
        let Some(t) = self.settings_test.as_mut() else { return };
        while t.step < t.done.len() && t.done[t.step] {
            t.step += 1;
        }
        if t.step >= t.done.len() {
            println!("settings test: every step done");
            t.phase = Phase::Done;
            t.since = Instant::now();
            return;
        }
        let i = t.step;
        let step = t.plan.steps[i].clone();
        t.log(&format!("begin\t{i}"));
        println!("settings test: begin {i} [{}] {}", step.phase, step.name);
        let rows = std::mem::take(&mut t.rows);
        let defaults = std::mem::take(&mut t.plan.defaults);
        let (mut fx, problems) = {
            let mut st = State { menu: &mut self.settings, display: &mut self.display, controls: &mut self.controls, pad: &mut self.gamepads.opts };
            st.apply(&rows, &defaults, &step.acts)
        };
        let t = self.settings_test.as_mut().expect("checked");
        t.rows = rows;
        t.plan.defaults = defaults;
        t.problems = problems;
        // Everything the menu may have changed goes to the game, as when
        // the menu closes (not the window, never changed here).
        fx.window = false;
        fx.closed = false;
        fx.online = None;
        fx.widescreen = true;
        fx.crisp = true;
        fx.hud = true;
        fx.pads = true;
        fx.difficulty = true;
        fx.effects = true;
        fx.rt = true;
        fx.present = true;
        self.apply_settings(fx);
        self.display.apply_world();
        self.display.apply_octavian();
        self.display.apply_travel();
        let snap = self.settings_test.as_ref().map(|t| t.snapshot.clone()).unwrap_or_default();
        let err = self.load_snapshot(&snap).err();
        let tick = self.ticks;
        let gen = self.picture_gen;
        let Some(t) = self.settings_test.as_mut() else { return };
        if let Some(e) = err {
            t.problems.push(format!("snapshot did not load: {e}"));
        }
        t.at_tick = tick;
        t.last_gen = gen;
        t.first = None;
        t.since = Instant::now();
        t.phase = Phase::First;
    }

    fn settings_test_wait(&mut self) {
        let Some(t) = self.settings_test.as_ref() else { return };
        let want = t.at_tick + if t.phase == Phase::First { t.frames } else { t.frames * 2 };
        let waited = t.since.elapsed().as_secs_f64();
        // A game that stops advancing: give up on this step after 60 s.
        let stuck = waited > t.stuck;
        if self.ticks < want && !stuck {
            return;
        }
        // A picture drawn since the step started.
        if self.picture_gen == t.last_gen && !stuck {
            return;
        }
        let tex = self.picture.clone();
        let i = t.step;
        let pic = match (tex, self.gpu.as_mut()) {
            (Some(tex), Some(gpu)) => gpu.rt.call(move |r| r.read_rgba(&tex)),
            _ => None,
        };
        let ticks = self.ticks;
        let src = self.picture_src;
        let Some(t) = self.settings_test.as_mut() else { return };
        let (p, sw, sh, small) = match &pic {
            Some((w, h, px)) => measure(*w, *h, px),
            None => (Pic::default(), 0, 0, Vec::new()),
        };
        if t.phase == Phase::First {
            if sw > 0 {
                let _ = std::fs::create_dir_all(t.out.join("shots"));
                let _ = crate::bugreport::write_png(&t.out.join("shots").join(format!("{i:04}.png")), sw, sh, &small);
            }
            if stuck {
                t.problems.push(format!("game stuck: {} of {} frames in {:.0} s", ticks - t.at_tick, t.frames, t.stuck));
            }
            t.first = Some(p);
            t.last_gen = self.picture_gen;
            t.since = Instant::now();
            t.phase = Phase::Second;
            return;
        }
        let first = t.first.unwrap_or_default();
        let secs = t.since.elapsed().as_secs_f64().max(0.001);
        let fps = (ticks.saturating_sub(t.at_tick + t.frames)) as f64 / secs;
        let mut status = "ok";
        let mut why: Vec<String> = Vec::new();
        if pic.is_none() || first.w == 0 {
            status = "FAIL";
            why.push("no picture".into());
        }
        if stuck {
            status = "FAIL";
            why.push(format!("game stuck: {} of {} frames in {:.0} s", ticks.saturating_sub(t.at_tick), t.frames * 2, t.stuck));
        }
        let base = if i == 0 { None } else { t.base };
        for (n, q) in [("first", first), ("second", p)] {
            if q.w == 0 {
                continue;
            }
            let base_lit = base.is_none_or(|b| b.mean > 12.0);
            let base_varied = base.is_none_or(|b| b.std > 6.0);
            if q.mean < 3.0 && q.black > 0.97 && base_lit {
                status = "FAIL";
                why.push(format!("{n} picture black (mean {:.1})", q.mean));
            } else if q.std < 1.5 && base_varied {
                status = "FAIL";
                why.push(format!("{n} picture one flat colour (mean {:.1})", q.mean));
            }
        }
        if t.problems.iter().any(|p| !p.starts_with("info:")) && status == "ok" {
            status = "note";
        }
        why.extend(t.problems.drain(..));
        let detail = format!(
            "mean {:.1} std {:.1} black {:.3} size {}x{} src {} fps {:.0}{}{}",
            p.mean,
            p.std,
            p.black,
            p.w,
            p.h,
            src,
            fps,
            if why.is_empty() { "" } else { " | " },
            why.join("; ")
        );
        t.log(&format!("end\t{i}\t{status}\t{detail}"));
        println!("settings test: end {i} {status} {detail}");
        if i == 0 {
            t.base = Some(p);
        }
        t.done[i] = true;
        t.step += 1;
        t.phase = Phase::Apply;
    }
}
