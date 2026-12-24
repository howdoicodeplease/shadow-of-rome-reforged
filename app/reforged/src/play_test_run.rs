//! The game side of the play test (`crate::play_test`): with
//! `SOR_PLAY_TEST=OUT` the real game plays `OUT/script.txt` route by route,
//! pressing the controller itself (title, New Game, menus, camera turns,
//! Endless Arena), loading snapshots, warping through real loading screens
//! and switching F1 rows, while it watches every picture it can:
//!
//! - black or one-colour pictures, one-frame flashes, flicker (a part of
//!   the picture going up and down frame after frame),
//! - large black surfaces after a load or cutscene that light up later
//!   (and the picture changing a lot while nothing moves: pop-in); a bug
//!   report (` key) is saved the moment a surface goes black,
//! - lighting that is different after the camera turned away and back,
//! - ray tracing on vs off: colour saturation and dark regions,
//! - progress that stops (`until` that never comes true), mode overlays
//!   left on the title,
//! - frames per second and 1% lows in timed windows with no read-backs.
//!
//! Results go to `OUT/progress.txt` ("begin R", "check R KIND detail",
//! "perf R ...", "end R STATUS"), pictures to `OUT/shots/`. A route that
//! already has an end line is skipped, so after a crash the parent starts
//! the game again at the next route. A route that starts with `boot` needs
//! a freshly started game: the child quits and the parent restarts it.

use std::collections::{HashMap, VecDeque};
use std::io::Write as _;
use std::path::PathBuf;
use std::time::Instant;

use winit::event_loop::ActiveEventLoop;

use super::Game;
use crate::input::btn;
use crate::play_test::{Cmd, Cond, Route};
use sor_machine::RunState;

/// Grid the picture is measured in (cells of about 120 x 120 at 4K).
const GX: usize = 32;
const GY: usize = 18;
/// Seconds of pictures watched after every load or cutscene.
const AFTER_LOAD_SECS: f64 = 12.0;
/// Bug reports a route may save.
const MAX_REPORTS: u32 = 3;

/// One picture's numbers.
#[derive(Clone)]
struct Frame {
    at: f64,
    /// Game frame it was read at.
    tick: u64,
    src: &'static str,
    mean: f32,
    std: f32,
    black: f32,
    /// Mean colour saturation (max - min of R, G, B), 0..255.
    chroma: f32,
    grid: Vec<f32>,
    small: (u32, u32, Vec<u8>),
}

fn measure(w: u32, h: u32, px: &[u8], at: f64, src: &'static str) -> Option<Frame> {
    let (wu, hu) = (w as usize, h as usize);
    if wu < 64 || hu < 36 || px.len() < wu * hu * 4 {
        return None;
    }
    // Every 4th pixel each way (also the saved quarter-size picture).
    let (sw, sh) = (wu / 4, hu / 4);
    let mut small = vec![0u8; sw * sh * 4];
    let mut grid = vec![0f32; GX * GY];
    let mut gn = vec![0u32; GX * GY];
    let (mut sum, mut sq, mut black, mut chroma) = (0f64, 0f64, 0f64, 0f64);
    for y in 0..sh {
        let gy = (y * GY / sh).min(GY - 1);
        for x in 0..sw {
            let i = ((y * 4 + 2) * wu + x * 4 + 2) * 4;
            let (r, g, b) = (px[i], px[i + 1], px[i + 2]);
            let o = (y * sw + x) * 4;
            small[o] = r;
            small[o + 1] = g;
            small[o + 2] = b;
            small[o + 3] = 255;
            let l = (f64::from(r) + f64::from(g) + f64::from(b)) / 3.0;
            sum += l;
            sq += l * l;
            if l < 4.0 {
                black += 1.0;
            }
            chroma += f64::from(r.max(g).max(b) - r.min(g).min(b));
            let c = gy * GX + (x * GX / sw).min(GX - 1);
            grid[c] += l as f32;
            gn[c] += 1;
        }
    }
    for (g, n) in grid.iter_mut().zip(&gn) {
        *g /= (*n).max(1) as f32;
    }
    let n = (sw * sh) as f64;
    let mean = sum / n;
    Some(Frame {
        at,
        tick: 0,
        src,
        mean: mean as f32,
        std: (sq / n - mean * mean).max(0.0).sqrt() as f32,
        black: (black / n) as f32,
        chroma: (chroma / n) as f32,
        grid,
        small: (sw as u32, sh as u32, small),
    })
}

/// Pictures side by side (half size), for findings over several frames.
fn strip(seq: &[&Frame]) -> Frame {
    let last = seq[seq.len() - 1];
    let (w, h) = (last.small.0 as usize / 2, last.small.1 as usize / 2);
    let n = seq.len();
    let mut px = vec![0u8; w * n * h * 4];
    for (k, f) in seq.iter().enumerate() {
        let (sw, sh, sp) = (&f.small.0, &f.small.1, &f.small.2);
        if *sw as usize / 2 != w || *sh as usize / 2 != h {
            continue;
        }
        for y in 0..h {
            for x in 0..w {
                let i = ((y * 2) * *sw as usize + x * 2) * 4;
                let o = (y * w * n + k * w + x) * 4;
                px[o..o + 4].copy_from_slice(&sp[i..i + 4]);
            }
        }
    }
    Frame { small: ((w * n) as u32, h as u32, px), ..last.clone() }
}

/// Share of the lower two thirds of the picture that is black (cells).
fn dark_low(f: &Frame) -> (f32, Vec<usize>) {
    let cells: Vec<usize> = (GY / 3 * GX..GY * GX).filter(|&c| f.grid[c] < 5.0).collect();
    (cells.len() as f32 / (GY * GX - GY / 3 * GX) as f32, cells)
}

/// The game as the script sees it this moment.
#[derive(Debug, Clone, Default)]
pub(super) struct Now {
    pub ready: bool,
    pub in_area: bool,
    pub covered: bool,
    pub fading: bool,
    pub movie: bool,
    pub area: u16,
    pub scene: i16,
    pub title: bool,
    pub press: bool,
    pub menu: Option<(String, i32, i32, i32)>,
    pub pause: bool,
    pub modes_open: bool,
    pub in_run: bool,
    pub wave: u32,
    pub coop_view: &'static str,
    /// Team Fights: a round is over (rounds won so far, red and blue).
    pub team_over: Option<[u8; 2]>,
    pub title_line: Option<bool>,
    pub loading: f32,
    pub settings_open: bool,
    /// A PC card covers the picture (starting a game, Octavianus recap,
    /// travel map).
    pub card: bool,
}

impl Now {
    /// Playing an area with nothing over it.
    fn playing(&self) -> bool {
        self.in_area && !self.covered && !self.fading && !self.movie && self.loading <= 0.0 && !self.pause && !self.settings_open && !self.card
    }

    fn text(&self) -> String {
        format!(
            "area 0x{:x} scene {} in_area {} covered {} fading {} movie {} title {} press_start {} pause {} menu {:?} loading card {:.2} card {} modes screen {} mode run {} wave {} overlay {}",
            self.area, self.scene, self.in_area, self.covered, self.fading, self.movie, self.title, self.press, self.pause, self.menu, self.loading, self.card, self.modes_open, self.in_run, self.wave, self.coop_view
        )
    }
}

/// What the current command is doing.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Waiting for the game to boot.
    Boot,
    /// Starting the next command.
    Next,
    /// A command that takes time is running.
    Run,
    /// Everything is done: quit soon.
    Done,
}

/// The pad buttons and sticks the script holds.
#[derive(Debug, Clone, Copy, Default)]
struct Hold {
    buttons: u16,
    sticks: Option<[u8; 4]>,
}

/// One flicker / flash / black finding, said once a second at most.
#[derive(Default)]
struct Limiter {
    last: HashMap<&'static str, f64>,
}

impl Limiter {
    fn ok(&mut self, kind: &'static str, at: f64) -> bool {
        match self.last.get(kind) {
            Some(t) if at - t < 1.0 => false,
            _ => {
                self.last.insert(kind, at);
                true
            }
        }
    }
}

/// Watching after a load or cutscene ended.
struct AfterLoad {
    since: f64,
    what: String,
    first: Option<Frame>,
    dark: Option<(Frame, Vec<usize>)>,
    reported: bool,
    /// Pictures checked since (slow machines take seconds per picture
    /// right after a load).
    pics: u32,
}

pub(super) struct Child {
    out: PathBuf,
    game_dir: PathBuf,
    routes: Vec<Route>,
    done: Vec<bool>,
    route: usize,
    cmd: usize,
    phase: Phase,
    /// The process has started no route yet (a `boot` route may run).
    fresh: bool,
    since: Instant,
    route_start: Instant,
    started: Instant,
    /// Pad the script holds; tap presses count down in game frames.
    hold: Hold,
    /// Buttons to tap, and game frames each is held (then let go as long).
    taps: VecDeque<(u16, u32)>,
    tap_frame: u32,
    mash: Option<(u16, f64, f64)>,
    last_gen: u64,
    /// When the last new picture came, and the game frame then.
    last_new: Instant,
    last_new_tick: u64,
    /// Recent steady pictures (flicker and flash checks).
    recent: VecDeque<Frame>,
    limiter: Limiter,
    after: Option<AfterLoad>,
    was_playing: bool,
    reports: u32,
    fails: u32,
    notes: u32,
    captures: HashMap<String, Frame>,
    /// Rows changed by `set`, with their value before (for `restore`).
    changed: Vec<(String, String)>,
    rows: Vec<crate::settings_menu::TestRow>,
    /// Running command state.
    sweep_ref: Option<Frame>,
    perf: Option<Perf>,
    alive_at: Instant,
    menu_steps: u32,
    menu_prev: i32,
    debug: Option<sor_machine::debug::Handle>,
    hunt: bool,
    fall: bool,
    /// Enemies' life total at the last hunt step, and hunt steps since it
    /// last changed (a line-up waiting for Cross takes no hits).
    hunt_life: i64,
    hunt_still: u32,
    shot_n: u32,
    /// No checks before this game frame (a snapshot just loaded: its
    /// first pictures are the load itself, not something a player sees
    /// in the game's own flow).
    grace_tick: u64,
    grace_pics: u32,
    /// A finding that wants the picture of this moment (stuck).
    pending: Option<(String, String)>,
}

struct Perf {
    label: String,
    shown: Vec<f32>,
    last: Option<Instant>,
    ticks0: u64,
    gpu: Vec<f32>,
    serial: u64,
    fps_overlay: Vec<f32>,
}

impl Child {
    pub(super) fn from_env() -> Option<Child> {
        let out = PathBuf::from(std::env::var_os("SOR_PLAY_TEST")?);
        let game_dir = std::env::var_os("SOR_PLAY_TEST_HOME").map(PathBuf::from).unwrap_or_else(crate::display::game_folder);
        let text = match std::fs::read_to_string(out.join("script.txt")) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("play test: script: {e}");
                return None;
            }
        };
        let routes = match crate::play_test::parse_script(&text) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("play test: script: {e}");
                return None;
            }
        };
        let mut done = vec![false; routes.len()];
        for (r, d) in done.iter_mut().enumerate() {
            *d = crate::play_test::route_skipped(&out, r);
        }
        if let Ok(t) = std::fs::read_to_string(out.join("progress.txt")) {
            for l in t.lines() {
                let f: Vec<&str> = l.splitn(4, '\t').collect();
                if let ["end", n, ..] = f.as_slice() {
                    if let Some(d) = n.parse::<usize>().ok().and_then(|n| done.get_mut(n)) {
                        *d = true;
                    }
                }
            }
        }
        println!("play test: {} routes, {} done", routes.len(), done.iter().filter(|&&d| d).count());
        let now = Instant::now();
        Some(Child {
            out,
            game_dir,
            route: done.iter().position(|d| !d).unwrap_or(routes.len()),
            routes,
            done,
            cmd: 0,
            phase: Phase::Boot,
            fresh: true,
            since: now,
            route_start: now,
            started: now,
            hold: Hold::default(),
            taps: VecDeque::new(),
            tap_frame: 0,
            mash: None,
            last_gen: 0,
            last_new: Instant::now(),
            last_new_tick: 0,
            recent: VecDeque::new(),
            limiter: Limiter::default(),
            after: None,
            was_playing: false,
            reports: 0,
            fails: 0,
            notes: 0,
            captures: HashMap::new(),
            changed: Vec::new(),
            rows: crate::settings_menu::test_rows(),
            sweep_ref: None,
            perf: None,
            alive_at: now,
            menu_steps: 0,
            menu_prev: -99,
            debug: None,
            hunt: false,
            fall: false,
            hunt_life: -1,
            hunt_still: 0,
            shot_n: 0,
            grace_tick: 0,
            grace_pics: 0,
            pending: None,
        })
    }

    fn log(&self, line: &str) {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.out.join("progress.txt")) {
            let _ = writeln!(f, "{line}");
            let _ = f.flush();
        }
        println!("play test: {}", line.replace('\t', " "));
    }

    fn t(&self) -> f64 {
        self.route_start.elapsed().as_secs_f64()
    }

    /// A finding. `fail`: counts against the route.
    fn check(&mut self, fail: bool, kind: &str, detail: &str, pic: Option<&Frame>) {
        let name = pic.map(|f| self.save(f, kind)).unwrap_or_default();
        if fail {
            self.fails += 1;
        } else {
            self.notes += 1;
        }
        let r = self.route;
        self.log(&format!("check\t{r}\t{}{kind}\t{:.1} s: {detail}{}", if fail { "" } else { "note " }, self.t(), if name.is_empty() { String::new() } else { format!(" [{name}]") }));
    }

    /// Saves a picture (quarter size) for the report; returns its name.
    fn save(&mut self, f: &Frame, what: &str) -> String {
        let clean: String = what.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
        let name = format!("{:02}-{:03}-{}.png", self.route, self.shot_n, clean.trim_matches('-'));
        self.shot_n += 1;
        let dir = self.out.join("shots");
        let _ = std::fs::create_dir_all(&dir);
        let (w, h, px) = &f.small;
        let _ = crate::bugreport::write_png(&dir.join(&name), *w, *h, px);
        name
    }

    /// The controller this frame: the script's buttons and sticks over
    /// the player's (who should not touch it during the test). A tap is
    /// held 8 game frames, then let go for 8 (4 was too short for the
    /// game's pause).
    pub(super) fn pad(&mut self, pad: &mut sor_platform::pad::PadInput) {
        let mut b = self.hold.buttons;
        if let Some(&(bits, down)) = self.taps.front() {
            if self.tap_frame < down {
                b |= bits;
            }
            self.tap_frame += 1;
            if self.tap_frame >= 2 * down {
                self.taps.pop_front();
                self.tap_frame = 0;
            }
        }
        pad.buttons |= b;
        if let Some(s) = self.hold.sticks {
            pad.sticks = s;
        }
        pad.connected = true;
    }

    /// What [`Self::pad`] will add at the next tick, for a picture drawn
    /// before it (delta time). Uses nothing up.
    pub(super) fn peek(&self, pad: &mut sor_platform::pad::PadInput) {
        pad.buttons |= self.hold.buttons;
        if let Some(&(bits, _)) = self.taps.front().filter(|t| self.tap_frame < t.1) {
            pad.buttons |= bits;
        }
        if let Some(s) = self.hold.sticks {
            pad.sticks = s;
        }
        pad.connected = true;
    }

    fn tap(&mut self, bits: u16, n: u32) {
        for _ in 0..n.max(1) {
            self.taps.push_back((bits, 8));
        }
    }

    /// A quick tap (3 frames down, 3 up), for mashed attacks: the game
    /// attacks on each new press.
    fn quick_tap(&mut self, bits: u16) {
        self.taps.push_back((bits, 3));
    }

    fn taps_busy(&self) -> bool {
        !self.taps.is_empty()
    }
}

/// Stick value from -1..1 (0x80 centre).
fn stick(v: f32) -> u8 {
    (128.0 + v.clamp(-1.0, 1.0) * 127.0).round().clamp(0.0, 255.0) as u8
}

impl Game {
    /// The state the script looks at.
    fn play_test_now(&mut self) -> Now {
        let tick = self.ticks;
        let mut n = Now { ready: self.gpu.is_some() && self.boot.state == RunState::Running, ..Default::default() };
        n.title = self.menus.title_up(tick);
        n.pause = self.menus.pause_active(tick);
        n.press = self.title.as_ref().is_some_and(|t| t.press_up);
        n.loading = self.loading_alpha;
        n.settings_open = self.settings.open;
        n.card = self.start_card.active() || self.recap.active() || self.travel_hold;
        if let Some(cm) = self.coop_menu.as_ref() {
            let (open, run, wave, view) = cm.test_state();
            n.modes_open = open;
            n.in_run = run;
            n.wave = wave;
            n.coop_view = view;
            n.title_line = cm.test_title_line();
            n.team_over = cm.test_team_over();
        } else {
            n.coop_view = "none";
        }
        if let Some(m) = self.boot.machine() {
            let t = sor_machine::transition::travel(m);
            n.in_area = t.in_area;
            n.covered = t.covered;
            n.fading = t.fading || t.darkening;
            n.movie = t.movie;
            let i = sor_machine::debug::info(m);
            n.area = i.area;
            n.scene = i.scene;
            n.menu = self.menus.test_cursor(m, tick);
        }
        n
    }

    pub(super) fn play_test_step(&mut self, el: &ActiveEventLoop) {
        if self.play_test.is_none() {
            return;
        }
        // Never the first-start settings page over the test.
        self.display.modern.first_run = false;
        let now = self.play_test_now();
        self.play_test_alive(&now);
        self.play_test_watch(&now);
        let Some(t) = self.play_test.as_mut() else { return };
        // The online lobby holds the game still: a press that opened it is
        // never read to its end.
        if self.online.as_ref().is_some_and(|o| matches!(o.phase, crate::online::Phase::Lobby)) {
            t.taps.clear();
        }
        // Mashing a button while waiting.
        if let Some((bits, every, next)) = t.mash {
            let at = t.t();
            if at >= next && !t.taps_busy() {
                if bits & (btn::START | btn::SELECT) != 0 {
                    t.tap(bits, 1);
                } else {
                    t.quick_tap(bits);
                }
                t.mash = Some((bits, every, at + every));
            }
        }
        if self.play_test.as_ref().is_some_and(|t| t.hunt) {
            self.play_test_hunt();
        }
        if self.play_test.as_ref().is_some_and(|t| t.fall) {
            self.play_test_fall();
        }
        let Some(t) = self.play_test.as_mut() else { return };
        match t.phase {
            Phase::Boot if now.ready && t.since.elapsed().as_secs_f64() >= 3.0 => {
                println!("play test: game up after {:.0} s", t.started.elapsed().as_secs_f64());
                t.phase = Phase::Next;
                self.play_test_begin_route(el);
            }
            Phase::Next => self.play_test_next(el, &now),
            Phase::Run => {
                self.play_test_run(&now);
                self.play_test_pending();
            }
            Phase::Done if t.since.elapsed().as_secs_f64() >= 2.0 => el.exit(),
            _ => {}
        }
    }

    /// Tells the parent the game still runs (its hang watchdog).
    fn play_test_alive(&mut self, now: &Now) {
        let Some(t) = self.play_test.as_mut() else { return };
        if t.alive_at.elapsed().as_secs_f64() < 2.0 {
            return;
        }
        t.alive_at = Instant::now();
        let what = t.routes.get(t.route).map(|r| format!("route {} {} cmd {} | {}", t.route, r.name, t.cmd, now.text())).unwrap_or_default();
        let _ = std::fs::write(t.out.join("alive.txt"), format!("{} {}\n", self.ticks, what));
    }

    fn play_test_begin_route(&mut self, el: &ActiveEventLoop) {
        let Some(t) = self.play_test.as_mut() else { return };
        while t.route < t.done.len() && t.done[t.route] {
            t.route += 1;
        }
        if t.route >= t.routes.len() {
            println!("play test: every route done");
            t.phase = Phase::Done;
            t.since = Instant::now();
            return;
        }
        let r = t.route;
        if t.routes[r].boot && !t.fresh {
            // Needs a freshly started game: the parent starts it again.
            println!("play test: route {} needs a fresh start: quitting for a restart", t.routes[r].name);
            el.exit();
            t.phase = Phase::Done;
            return;
        }
        t.fresh = false;
        t.cmd = 0;
        t.fails = 0;
        t.notes = 0;
        t.reports = 0;
        t.shot_n = 0;
        t.route_start = Instant::now();
        t.recent.clear();
        t.after = None;
        t.hold = Hold::default();
        t.taps.clear();
        t.mash = None;
        t.hunt = false;
        t.fall = false;
        t.log(&format!("begin\t{r}"));
        t.log(&format!("info\t{r}\troute {}", t.routes[r].name));
        t.phase = Phase::Next;
        t.since = Instant::now();
    }

    fn play_test_end_route(&mut self, el: &ActiveEventLoop, status: Option<&str>) {
        if let (Some(h), Some(t)) = (self.play_test.as_ref().and_then(|t| t.debug.clone()), self.play_test.as_ref()) {
            let _ = t;
            if let Ok(mut c) = h.lock() {
                c.god = false;
                c.one_hit = false;
            }
        }
        let Some(t) = self.play_test.as_mut() else { return };
        let r = t.route;
        let st = status.map(str::to_string).unwrap_or_else(|| if t.fails > 0 { "FAIL".into() } else if t.notes > 0 { "note".into() } else { "ok".into() });
        t.log(&format!("end\t{r}\t{st}\t{} problems, {} notes, {:.0} s", t.fails, t.notes, t.t()));
        t.done[r] = true;
        t.route += 1;
        t.hold = Hold::default();
        t.mash = None;
        t.hunt = false;
        t.fall = false;
        t.perf = None;
        t.sweep_ref = None;
        self.play_test_begin_route(el);
    }

    /// Starts the next command of the route.
    fn play_test_next(&mut self, el: &ActiveEventLoop, now: &Now) {
        let Some(t) = self.play_test.as_mut() else { return };
        let r = t.route;
        let Some(route) = t.routes.get(r) else { return };
        let Some(cmd) = route.cmds.get(t.cmd).cloned() else {
            return self.play_test_end_route(el, None);
        };
        t.log(&format!("info\t{r}\t{:.1} s: {}", t.t(), cmd.show()));
        t.since = Instant::now();
        t.phase = Phase::Run;
        t.menu_steps = 0;
        t.menu_prev = -99;
        match &cmd {
            Cmd::Boot | Cmd::Note(_) => t.phase = Phase::Next,
            Cmd::Snap(p) => {
                let path = if p.is_absolute() { p.clone() } else { t.game_dir.join(p) };
                let err = self.load_snapshot(&path).err();
                let t = self.play_test.as_mut().expect("checked");
                if let Some(e) = err {
                    t.check(true, "SNAPSHOT", &format!("did not load: {e}"), None);
                    return self.play_test_end_route(el, Some("FAIL"));
                }
                // A load: watched like one.
                // The picture before the snapshot can stay up a while
                // (seen: the last route's dark cell 0.1 s after a town load).
                t.grace_tick = self.ticks + 45;
                t.grace_pics = 10;
                t.after = None;
                t.was_playing = false;
                t.recent.clear();
                t.phase = Phase::Next;
            }
            Cmd::Set(k, v) => self.play_test_set(k, v),
            Cmd::Setup(name) => self.play_test_setup(name),
            Cmd::Restore => {
                let back = std::mem::take(&mut t.changed);
                for (k, v) in back.into_iter().rev() {
                    self.play_test_set(&k, &v);
                }
                if let Some(t) = self.play_test.as_mut() {
                    t.changed.clear();
                }
            }
            Cmd::Press(b, n) => t.tap(*b, *n),
            Cmd::Hold(b, _) => t.hold.buttons = *b,
            Cmd::Look(x, y, _) => t.hold.sticks = Some([stick(*x), stick(*y), 0x80, 0x80]),
            Cmd::Walk(x, y, _) => t.hold.sticks = Some([0x80, 0x80, stick(*x), stick(*y)]),
            Cmd::Until(_, _, mash, _) => {
                if let Some((bits, every)) = mash {
                    let at = t.t();
                    t.mash = Some((*bits, *every, at + every.min(1.0)));
                }
            }
            Cmd::Sweep(_) => {
                t.sweep_ref = t.recent.back().cloned();
            }
            Cmd::Perf(_, label) => {
                t.perf = Some(Perf { label: label.clone(), shown: Vec::new(), last: None, ticks0: self.ticks, gpu: Vec::new(), serial: 0, fps_overlay: Vec::new() });
            }
            Cmd::Cheat(which, on) => {
                let h = match t.debug.clone() {
                    Some(h) => Some(h),
                    None => self.boot.machine().map(sor_machine::debug::install),
                };
                let t = self.play_test.as_mut().expect("checked");
                t.debug = h.clone();
                if let Some(h) = h {
                    if let Ok(mut c) = h.lock() {
                        match which.as_str() {
                            "god" => c.god = *on,
                            _ => c.one_hit = *on,
                        }
                    }
                }
                t.phase = Phase::Next;
            }
            Cmd::Hunt(on) => {
                t.hunt = *on;
                t.phase = Phase::Next;
            }
            Cmd::Fall(on) => {
                t.fall = *on;
                t.phase = Phase::Next;
            }
            Cmd::Lose(mode, reason) => {
                if let Some(m) = self.boot.machine() {
                    sor_machine::transition::lose(m, *mode, *reason);
                }
                t.phase = Phase::Next;
            }
            Cmd::Die => {
                if let Some(m) = self.boot.machine() {
                    sor_machine::coop::fall_now(m);
                }
                t.phase = Phase::Next;
            }
            Cmd::Warp(area, door) => {
                let area = area.unwrap_or(now.area);
                let ok = self.boot.machine().is_some_and(|m| sor_machine::debug::warp(m, sor_machine::debug::Place { area, door: *door, scene: None, kind: None, area_type: None, player: None }));
                let t = self.play_test.as_mut().expect("checked");
                if !ok {
                    t.check(true, "WARP", &format!("could not warp to area 0x{area:x} door {door} ({})", now.text()), None);
                }
                t.phase = Phase::Next;
            }
            Cmd::Capture(name) => {
                // Taken from the next steady picture (see play_test_run).
                let _ = name;
            }
            Cmd::Compare(a, b) => {
                let (fa, fb) = (t.captures.get(a).cloned(), t.captures.get(b).cloned());
                match (fa, fb) {
                    (Some(fa), Some(fb)) => compare(t, &fa, &fb, a, b),
                    _ => t.check(true, "COMPARE", &format!("missing capture {a} or {b}"), None),
                }
                t.phase = Phase::Next;
            }
            Cmd::ExpectClear => {
                let mut left = Vec::new();
                if now.loading > 0.0 {
                    left.push(format!("loading card ({:.2})", now.loading));
                }
                if !matches!(now.coop_view, "none" | "title words") {
                    left.push(format!("mode overlay: {}", now.coop_view));
                }
                if (now.title || now.press) && now.in_run {
                    left.push("a mode run still on at the title".into());
                }
                if self.settings.open {
                    left.push("F1 menu open".into());
                }
                if self.recap.active() {
                    left.push("recap card".into());
                }
                if self.start_card.active() {
                    left.push("start card".into());
                }
                let t = self.play_test.as_mut().expect("checked");
                if !left.is_empty() {
                    let pic = t.recent.back().cloned();
                    t.check(true, "OVERLAY LEFT", &format!("{} ({})", left.join(", "), now.text()), pic.as_ref());
                }
                t.phase = Phase::Next;
            }
            Cmd::MenuFirst | Cmd::MenuLast | Cmd::TitleLine | Cmd::Maker(_) | Cmd::Mode(_) | Cmd::Alone | Cmd::Friend(..) | Cmd::Wait(_) | Cmd::Watch(_) | Cmd::Maybe(..) => {}
        }
        if let Some(t) = self.play_test.as_mut() {
            if t.phase == Phase::Next {
                t.cmd += 1;
            }
        }
    }

    fn play_test_set(&mut self, key: &str, value: &str) {
        use crate::settings_test::{Act, State};
        let Some(t) = self.play_test.as_mut() else { return };
        let rows = std::mem::take(&mut t.rows);
        let before = rows.iter().find(|r| r.key == key).map(|row| {
            let mut st = State { menu: &mut self.settings, display: &mut self.display, controls: &mut self.controls, pad: &mut self.gamepads.opts };
            st.value(row)
        });
        let (fx, problems) = {
            let mut st = State { menu: &mut self.settings, display: &mut self.display, controls: &mut self.controls, pad: &mut self.gamepads.opts };
            st.apply(&rows, &[], &[Act::Set(key.to_string(), value.to_string())])
        };
        let t = self.play_test.as_mut().expect("checked");
        t.rows = rows;
        match before {
            None => t.check(true, "SET", &format!("no F1 row {key}"), None),
            Some(b) => {
                if !t.changed.iter().any(|(k, _)| k == key) {
                    t.changed.push((key.to_string(), b));
                }
            }
        }
        for p in problems.iter().filter(|p| !p.starts_with("info:")) {
            t.check(false, "SET", &format!("{key} = {value}: {p}"), None);
        }
        self.play_test_apply_fx(fx);
        if let Some(t) = self.play_test.as_mut() {
            t.phase = Phase::Next;
        }
    }

    fn play_test_setup(&mut self, name: &str) {
        use crate::settings_test::{Act, State};
        let Some(t) = self.play_test.as_mut() else { return };
        let rows = std::mem::take(&mut t.rows);
        let (fx, problems) = {
            let mut st = State { menu: &mut self.settings, display: &mut self.display, controls: &mut self.controls, pad: &mut self.gamepads.opts };
            st.apply(&rows, &[], &[Act::Setup(name.to_string())])
        };
        let t = self.play_test.as_mut().expect("checked");
        t.rows = rows;
        for p in problems.iter().filter(|p| !p.starts_with("info:")) {
            t.check(false, "SETUP", &format!("{name}: {p}"), None);
        }
        self.play_test_apply_fx(fx);
        if let Some(t) = self.play_test.as_mut() {
            t.phase = Phase::Next;
        }
    }

    /// Hands changed settings to the game, as closing the F1 menu does.
    fn play_test_apply_fx(&mut self, mut fx: crate::settings_menu::Effects) {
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
    }

    /// A command that takes time: done yet?
    fn play_test_run(&mut self, now: &Now) {
        let tick = self.ticks;
        let Some(t) = self.play_test.as_mut() else { return };
        let r = t.route;
        let Some(cmd) = t.routes[r].cmds.get(t.cmd).cloned() else { return };
        let waited = t.since.elapsed().as_secs_f64();
        let mut finished = false;
        let mut begin_online = false;
        match &cmd {
            Cmd::Press(..) => finished = !t.taps_busy(),
            Cmd::Hold(_, s) | Cmd::Look(_, _, s) | Cmd::Walk(_, _, s) => {
                if waited >= *s {
                    t.hold = Hold::default();
                    finished = true;
                }
            }
            Cmd::Wait(s) | Cmd::Watch(s) => finished = waited >= *s,
            Cmd::Until(c, arg, _, secs) | Cmd::Maybe(c, arg, secs) => {
                if cond_true(c, *arg, now, t) {
                    t.mash = None;
                    t.log(&format!("info\t{r}\t{:.1} s: {} after {:.1} s", t.t(), c.show(*arg), waited));
                    finished = true;
                } else if waited >= *secs {
                    t.mash = None;
                    if matches!(cmd, Cmd::Until(..)) {
                        t.pending = Some(("STUCK".into(), format!("{} not reached in {:.0} s ({})", c.show(*arg), secs, now.text())));
                        // The rest of the route depends on it.
                        t.cmd = t.routes[r].cmds.len();
                        t.phase = Phase::Next;
                        return;
                    }
                    t.log(&format!("info\t{r}\t{:.1} s: {} did not come (optional)", t.t(), c.show(*arg)));
                    finished = true;
                }
            }
            Cmd::Sweep(s) => {
                // Right for the first half, back left for the second.
                let half = *s / 2.0;
                let x = if waited < half { 0.8 } else { -0.8 };
                t.hold.sticks = Some([stick(x), 0x80, 0x80, 0x80]);
                if waited >= *s {
                    t.hold = Hold::default();
                }
                // A second still after the turn, then compare.
                if waited >= *s + 1.5 {
                    let a = t.sweep_ref.take();
                    let b = t.recent.back().cloned();
                    if let (Some(a), Some(b)) = (a, b) {
                        let dm = b.mean - a.mean;
                        let dc = b.chroma - a.chroma;
                        let rel = dm.abs() / a.mean.max(8.0);
                        if rel > 0.15 && dm.abs() > 6.0 {
                            let pa = t.save(&a, "sweep-before");
                            let detail = format!("picture brightness {:.1} before turning, {:.1} after turning away and back ({:+.0}%), saturation {:.1} -> {:.1}; before: {pa}", a.mean, b.mean, dm / a.mean.max(1.0) * 100.0, a.chroma, b.chroma);
                            t.check(true, "LIGHT CHANGES WITH CAMERA", &detail, Some(&b));
                        } else {
                            t.log(&format!("info\t{r}\t{:.1} s: camera sweep: brightness {:.1} -> {:.1}, saturation {:.1} ({dc:+.1})", t.t(), a.mean, b.mean, a.chroma));
                        }
                    } else {
                        t.check(false, "SWEEP", "no steady picture before or after the camera turn to compare", None);
                    }
                    finished = true;
                }
            }
            Cmd::Perf(s, _) => {
                if let Some(p) = t.perf.as_mut() {
                    if self.timing.stats.serial != p.serial {
                        p.serial = self.timing.stats.serial;
                        if let Some(g) = self.timing.stats.gpu_ms {
                            p.gpu.push(g);
                        }
                        p.fps_overlay.push(self.timing.stats.fps);
                    }
                }
                if waited >= *s {
                    let p = t.perf.take();
                    if let Some(p) = p {
                        let secs = waited.max(0.001);
                        let fps = p.shown.len() as f64 / secs;
                        let low = crate::timing::one_percent_low(p.shown.iter().copied());
                        let low01 = low_share(&p.shown, 1000);
                        let game = (tick - p.ticks0) as f64 / secs;
                        let game_iv: Vec<f32> = self.timing.recent(((tick - p.ticks0) as usize).max(1)).collect();
                        let glow = crate::timing::one_percent_low(game_iv.iter().copied());
                        let glow01 = low_share(&game_iv, 1000);
                        let gpu = if p.gpu.is_empty() { "n/a".to_string() } else { format!("{:.2}", p.gpu.iter().sum::<f32>() / p.gpu.len() as f32) };
                        let worst = p.shown.iter().copied().fold(0f32, f32::max);
                        let api = std::env::var("SOR_PLAY_TEST_API").unwrap_or_default();
                        let api = match self.gpu.as_ref() {
                            Some(g) => format!("{api} {}x{} {}", g.config.width, g.config.height, self.display.mode.name()),
                            None => api,
                        };
                        t.log(&format!(
                            "perf\t{r}\t{}\t{api}\tarea 0x{:x}\tfps {fps:.1}\t1% low {low:.1}\t0.1% low {low01:.1}\tpass {}\tgame frames/s {game:.1}\tgame 1% low {glow:.1}\tgame 0.1% low {glow01:.1}\tGPU ms {gpu}\tworst frame {worst:.1} ms\t{:.0} s",
                            p.label,
                            now.area,
                            if low > 60.0 && low01 > 60.0 { "yes" } else { "NO" },
                            secs
                        ));
                        if !now.in_area {
                            t.check(false, "PERF", &format!("{}: not in an area while timing ({})", p.label, now.text()), None);
                        }
                    }
                    finished = true;
                }
            }
            Cmd::Capture(name) => {
                // The first steady picture from now.
                if let Some(f) = t.recent.back().filter(|f| f.at >= t.t() - waited).cloned() {
                    let pic = t.save(&f, name);
                    t.log(&format!("info\t{r}\t{:.1} s: capture {name}: brightness {:.1} saturation {:.1} black {:.3} [{pic}]", t.t(), f.mean, f.chroma, f.black));
                    t.captures.insert(name.clone(), f);
                    finished = true;
                } else if waited > 20.0 {
                    t.check(true, "CAPTURE", &format!("no steady picture for {name} in 20 s ({})", now.text()), None);
                    finished = true;
                }
            }
            Cmd::MenuFirst | Cmd::MenuLast => {
                // Up / Down until the cursor is on the first / last row,
                // then confirm.
                if t.taps_busy() {
                    return;
                }
                let Some((_, cur, first, last)) = now.menu.clone() else {
                    if waited > 10.0 {
                        t.check(true, "MENU", &format!("no menu up to pick from ({})", now.text()), None);
                        finished = true;
                    }
                    return finish(t, finished);
                };
                let want = if matches!(cmd, Cmd::MenuFirst) { first } else { last };
                if cur == want {
                    t.tap(btn::CROSS, 1);
                    t.log(&format!("info\t{r}\t{:.1} s: menu row {cur} of {first}..{last} confirmed", t.t()));
                    finished = true;
                } else if t.menu_steps > 16 {
                    t.check(true, "MENU", &format!("cursor never reached row {want} ({:?})", now.menu), None);
                    finished = true;
                } else {
                    t.menu_steps += 1;
                    t.tap(if cur > want { btn::UP } else { btn::DOWN }, 1);
                }
            }
            Cmd::Maker(what) => {
                if self.maker.test_click(what) {
                    finished = true;
                } else if waited > 240.0 {
                    t.check(true, "STUCK", &format!("arena maker: no {what:?} ({})", now.text()), None);
                    finished = true;
                }
            }
            Cmd::Alone => {
                if self.coop_menu.as_mut().is_some_and(|c| c.test_seats_n(1)) {
                    finished = true;
                } else if waited > 30.0 {
                    t.check(true, "STUCK", &format!("no seats screen ({})", now.text()), None);
                    finished = true;
                }
            }
            Cmd::Mode(name) => {
                if t.taps_busy() {
                    return;
                }
                if self.coop_menu.as_mut().is_some_and(|c| c.test_select(name)) {
                    t.tap(btn::CROSS, 1);
                    finished = true;
                } else if waited > 15.0 {
                    t.check(true, "MENU", &format!("More Modes has no line {name:?} ({})", now.text()), None);
                    finished = true;
                }
            }
            Cmd::Friend(online, mode) => {
                let begun = if *online {
                    begin_online = self.online.as_ref().is_some_and(|o| o.host && matches!(o.phase, crate::online::Phase::Lobby) && o.seated() >= crate::online_test::players_wanted());
                    if let (true, Some(m), Some(o)) = (begin_online, *mode, self.online.as_mut()) {
                        o.set_mode(m);
                    }
                    begin_online
                } else {
                    self.coop_menu.as_mut().is_some_and(|c| c.test_seats())
                };
                if begun {
                    finished = true;
                } else if waited > 240.0 {
                    t.check(true, "STUCK", &format!("no second player ({})", now.text()), None);
                    finished = true;
                }
            }
            Cmd::TitleLine => {
                if t.taps_busy() {
                    return;
                }
                match now.title_line {
                    Some(true) => {
                        t.tap(btn::CROSS, 1);
                        finished = true;
                    }
                    Some(false) if t.menu_steps <= 16 => {
                        t.menu_steps += 1;
                        t.tap(btn::DOWN, 1);
                    }
                    _ if waited > 15.0 || t.menu_steps > 16 => {
                        t.check(true, "MENU", &format!("title's More Modes line not reached ({})", now.text()), None);
                        finished = true;
                    }
                    _ => {}
                }
            }
            _ => finished = true,
        }
        finish(t, finished);
        if begin_online {
            self.lobby_act(crate::online_lobby::Act::Begin);
        }
    }

    /// The picture on screen now, measured.
    fn play_test_grab(&mut self) -> Option<Frame> {
        let tex = self.picture.clone()?;
        let src = self.picture_src;
        let gpu = self.gpu.as_mut()?;
        let (w, h, px) = gpu.rt.call(move |r| r.read_rgba(&tex))?;
        let at = self.play_test.as_ref()?.t();
        measure(w, h, &px, at, src)
    }

    /// A finding waiting for this moment's picture.
    fn play_test_pending(&mut self) {
        let Some((kind, detail)) = self.play_test.as_mut().and_then(|t| t.pending.take()) else { return };
        let f = self.play_test_grab();
        if let Some(t) = self.play_test.as_mut() {
            t.check(true, &kind, &detail, f.as_ref());
        }
        // A stuck game is worth a bug report (snapshot + graphics).
        self.bug_report();
    }

    /// Every new picture: checks (unless timing).
    fn play_test_watch(&mut self, now: &Now) {
        let gen = self.picture_gen;
        let ticks = self.ticks;
        // The game itself stopped: loading a snapshot does not bring it
        // back, so the next route needs a fresh start.
        let crash = match &self.boot.state {
            RunState::Running => None,
            s => Some(format!("{s:?}")),
        };
        let Some(t) = self.play_test.as_mut() else { return };
        if let Some(c) = crash {
            t.check(true, "GAME CRASHED", &format!("{:.1} s: {}", t.t(), c.replace('\n', " ")), None);
            eprintln!("play test: the game crashed, quitting so the next route starts fresh");
            std::process::exit(3);
        }
        let Some(t) = self.play_test.as_mut() else { return };
        if gen == t.last_gen {
            // The game runs on but no picture comes (a render thread that
            // died, a lost device): fail the route and let the parent
            // start the game again for the next one.
            // Paused, in a menu or on a card the picture may be held on
            // purpose: count only play.
            if !now.playing() {
                t.last_new = Instant::now();
                t.last_new_tick = ticks;
                return;
            }
            let still = t.last_new.elapsed().as_secs_f32();
            // SOR_PLAY_TEST_SLOW=1: a software renderer, seconds a picture.
            let limit = if std::env::var_os("SOR_PLAY_TEST_SLOW").is_some() { 90.0 } else { 6.0 };
            if t.last_gen != 0 && still > limit && ticks.saturating_sub(t.last_new_tick) > 120 {
                let d = format!("{:.1} s: no new picture for {still:.1} s while the game ran {} frames", t.t(), ticks - t.last_new_tick);
                t.check(true, "PICTURE STOPPED", &d, None);
                eprintln!("play test: picture stopped, quitting so the next route starts fresh");
                std::process::exit(3);
            }
            return;
        }
        t.last_gen = gen;
        t.last_new = Instant::now();
        t.last_new_tick = ticks;
        if let Some(p) = t.perf.as_mut() {
            let n = Instant::now();
            if let Some(l) = p.last.replace(n) {
                p.shown.push((n - l).as_secs_f32() * 1000.0);
            }
            return;
        }
        if t.phase != Phase::Run && t.phase != Phase::Next {
            return;
        }
        if t.grace_pics > 0 {
            t.grace_pics -= 1;
        }
        let playing = now.playing() && ticks >= t.grace_tick && t.grace_pics == 0;
        // A load or cutscene just ended: watch the next seconds.
        if playing && !t.was_playing {
            let what = format!("area 0x{:x} scene {}", now.area, now.scene);
            t.after = Some(AfterLoad { since: t.t(), what, first: None, dark: None, reported: false, pics: 0 });
            t.recent.clear();
        }
        t.was_playing = playing;
        let watching = t.after.is_some()
            || t.routes.get(t.route).and_then(|r| r.cmds.get(t.cmd)).is_some_and(|c| matches!(c, Cmd::Watch(_) | Cmd::Sweep(_) | Cmd::Capture(_)));
        if !watching || !playing {
            if !playing {
                t.recent.clear();
            }
            return;
        }
        let Some(tex) = self.picture.clone() else { return };
        let src = self.picture_src;
        let Some(gpu) = self.gpu.as_mut() else { return };
        let Some((w, h, px)) = gpu.rt.call(move |r| r.read_rgba(&tex)) else { return };
        let Some(t) = self.play_test.as_mut() else { return };
        let Some(mut f) = measure(w, h, &px, t.t(), src) else { return };
        f.tick = ticks;
        drop(px);
        let mut want_report: Option<String> = None;
        let at = f.at;
        // Black / one colour.
        let just_in = t.after.as_ref().map(|a| at - a.since);
        let early = t.after.as_ref().is_some_and(|a| a.pics < 4 || at - a.since < 2.5);
        if let Some(a) = t.after.as_mut() {
            a.pics += 1;
        }
        if f.mean < 3.0 && f.black > 0.97 && t.limiter.ok("black", at) {
            if early {
                // The first pictures after a load: the game may still be
                // fading in from black (counted, said once).
                t.check(false, "BLACK FIRST PICTURE", &format!("whole picture black {:.2} s after the load ended ({} picture)", just_in.unwrap_or(0.0), f.src), Some(&f));
            } else {
                t.check(true, "BLACK PICTURE", &format!("whole picture black while playing ({} picture, {})", f.src, now.text()), Some(&f));
                want_report = Some("black picture".into());
            }
        } else if f.mean >= 3.0 && f.std < 1.5 && t.limiter.ok("flat", at) {
            t.check(true, "FLAT PICTURE", &format!("one colour (brightness {:.1}, {} picture)", f.mean, f.src), Some(&f));
        }
        // One-frame flash: a jump that comes straight back.
        if t.recent.len() >= 2 {
            let a = &t.recent[t.recent.len() - 2];
            let b = &t.recent[t.recent.len() - 1];
            if (b.mean - a.mean).abs() > 25.0 && (f.mean - a.mean).abs() < 8.0 && t.limiter.ok("flash", at) {
                let b = b.clone();
                let d = format!("brightness {:.0} -> {:.0} -> {:.0} ({} picture {:.0} in between)", a.mean, b.mean, f.mean, b.src, b.mean);
                t.check(true, "FLASH", &d, Some(&b));
                want_report.get_or_insert("flash".into());
            }
        }
        // Flicker: a cell going up and down 4 times running.
        if t.recent.len() >= 5 {
            let n = t.recent.len();
            let seq: Vec<&Frame> = t.recent.iter().skip(n - 5).chain(std::iter::once(&f)).collect();
            // Only pictures a game frame or two apart: further apart (a
            // slow machine) a walking leg or a swung arm goes up and down
            // too.
            let close = seq.windows(2).all(|w| w[1].tick.saturating_sub(w[0].tick) <= 2);
            let mut cells = 0;
            let mut at_cell = Vec::new();
            for c in 0..GX * GY {
                let d: Vec<f32> = seq.windows(2).map(|w| w[1].grid[c] - w[0].grid[c]).collect();
                if d.iter().all(|x| x.abs() > 18.0) && d.windows(2).all(|w| w[0].signum() != w[1].signum()) {
                    cells += 1;
                    if at_cell.len() < 4 {
                        at_cell.push(format!("{:.0}%,{:.0}%", (c % GX) as f32 * 100.0 / GX as f32, (c / GX) as f32 * 100.0 / GY as f32));
                    }
                }
            }
            // A turning camera or a moving scene changes most of the
            // picture each frame; a cell's texture then goes up and down
            // as it slides past (seen in town at 60 fps). Not flicker.
            let moving = seq.windows(2).any(|w| {
                let n = (0..GX * GY).filter(|&c| (w[1].grid[c] - w[0].grid[c]).abs() > 18.0).count();
                n as f32 > 0.2 * (GX * GY) as f32
            });
            if cells > 0 && close && !moving && t.limiter.ok("flicker", at) {
                let srcs: Vec<&str> = seq.iter().map(|f| f.src).collect();
                let d = format!("{cells} parts of the picture flicker (up/down every picture, pictures {}; at x,y {})", srcs.join(","), at_cell.join(" "));
                let strip = strip(&seq);
                t.check(true, "FLICKER", &d, Some(&strip));
                want_report.get_or_insert("flicker".into());
            }
        }
        // A surface that was lit going black (while watching).
        if let Some(prev) = t.recent.front() {
            let (_, now_dark) = dark_low(&f);
            let went: usize = now_dark.iter().filter(|&&c| prev.grid[c] > 25.0).count();
            if went as f32 / (GY * GX) as f32 > 0.08 && f.mean > 15.0 && t.limiter.ok("went-black", at) {
                t.check(true, "SURFACE WENT BLACK", &format!("{:.0}% of the picture went black within {:.1} s", went as f32 * 100.0 / (GY * GX) as f32, f.at - prev.at), Some(&f));
                want_report.get_or_insert("surface went black".into());
            }
        }
        // After a load: black low surfaces that light up later, pop-in.
        let mut after_done = false;
        if let Some(a) = t.after.as_mut() {
            // The first picture that is not black (fade-in) to compare with.
            if a.first.is_none() && f.mean >= 3.0 {
                a.first = Some(f.clone());
            }
            let (share, cells) = dark_low(&f);
            if share > 0.15 && f.mean > 12.0 && a.dark.is_none() {
                a.dark = Some((f.clone(), cells));
                if !a.reported {
                    a.reported = true;
                    want_report.get_or_insert(format!("black surface after load ({})", a.what));
                }
            }
            if f.at - a.since >= AFTER_LOAD_SECS {
                after_done = true;
            }
        }
        if after_done {
            let a = t.after.take().expect("after");
            if let Some((df, cells)) = &a.dark {
                let lit = cells.iter().filter(|&&c| f.grid[c] > 15.0).count();
                let share = cells.len() as f32 / (GX * GY) as f32;
                if lit * 2 >= cells.len() {
                    let pa = t.save(df, "black-after-load");
                    let d = format!("{:.0}% of the picture black {:.1} s after the load of {}, lit by {:.1} s (black picture: {pa}, later one attached)", share * 100.0, df.at - a.since, a.what, f.at - a.since);
                    t.check(true, "BLACK SURFACE AFTER LOAD", &d, Some(&f));
                } else {
                    t.check(false, "DARK AREA", &format!("{:.0}% of the lower picture stays black after the load of {} (may be the place itself)", share * 100.0, a.what), Some(df));
                }
            }
            if let Some(first) = &a.first {
                let changed = (0..GX * GY).filter(|&c| (f.grid[c] - first.grid[c]).abs() > 35.0).count();
                let share = changed as f32 / (GX * GY) as f32;
                if share > 0.12 {
                    let pa = t.save(first, "after-load-first");
                    t.check(false, "PICTURE CHANGED AFTER LOAD", &format!("{:.0}% of the picture changed a lot in the {AFTER_LOAD_SECS:.0} s after the load of {} (pop-in, or the camera moved; first: {pa})", share * 100.0, a.what), Some(&f));
                }
            }
        }
        t.recent.push_back(f);
        while t.recent.len() > 8 {
            t.recent.pop_front();
        }
        if let Some(why) = want_report {
            if t.reports < MAX_REPORTS {
                t.reports += 1;
                let r = t.route;
                t.log(&format!("info\t{r}\t{at:.1} s: bug report saved ({why})"));
                self.bug_report();
            }
        }
    }

    /// `fall on`: every player is kept at 1 life, so the next hit is the
    /// last.
    fn play_test_fall(&mut self) {
        let Some(m) = self.boot.machine() else { return };
        for s in 0..4 {
            let at = sor_machine::coop::PLAYER_SLOTS + 4 * s;
            let p = (0..4).fold(0u32, |v, i| v | (m.ram.rd(at + i) as u32) << (8 * i));
            let life = p.wrapping_add(0x382);
            if p != 0 && i16::from_le_bytes([m.ram.rd(life), m.ram.rd(life + 1)]) > 1 {
                m.ram.wr(life, 1);
                m.ram.wr(life + 1, 0);
            }
        }
    }

    /// `hunt on`: every 40 frames the first player standing is put next to a standing
    /// enemy, so mashed attacks clear the waves.
    fn play_test_hunt(&mut self) {
        if self.ticks % 40 != 0 {
            return;
        }
        let Some(m) = self.boot.machine() else { return };
        let rd = |m: &mut sor_machine::Machine, a: u32| (0..4).fold(0u32, |v, i| v | (m.ram.rd(a + i) as u32) << (8 * i));
        // The first player still standing.
        let slots: Vec<u32> = (0..4).map(|s| rd(m, sor_machine::coop::PLAYER_SLOTS + 4 * s)).collect();
        let p1 = slots.iter().copied().find(|&p| p != 0 && i16::from_le_bytes([m.ram.rd(p + 0x382), m.ram.rd(p + 0x383)]) > 0).unwrap_or(slots[0]);
        let live: Vec<_> = sor_machine::enemies::works_in(m, sor_machine::enemies::NPC_LIST)
            .into_iter()
            .chain(sor_machine::enemies::works_in(m, sor_machine::enemies::EM_LIST))
            .filter(|w| w.4 > 0 && w.2 & 8 == 0)
            .collect();
        let life: i64 = live.iter().map(|w| i64::from(w.4)).sum();
        let target = live.first().copied();
        let all: Vec<String> = sor_machine::enemies::works_in(m, sor_machine::enemies::NPC_LIST)
            .into_iter()
            .chain(sor_machine::enemies::works_in(m, sor_machine::enemies::EM_LIST))
            .map(|w| {
                let f = |m: &mut sor_machine::Machine, a: u32| f32::from_bits((0..4).fold(0u32, |v, i| v | (m.ram.rd(a + i) as u32) << (8 * i)));
                let (x, z) = (f(m, w.0 + 0x90), f(m, w.0 + 0x98));
                format!("{:x}:f{:02x}/g{}/hp{}@({x:.0},{z:.0})", w.0, w.2, w.3, w.4)
            })
            .collect();
        let wave = self.coop_menu.as_ref().map_or(0, |c| c.test_state().2);
        let ticks = self.ticks;
        if let Some(t) = self.play_test.as_mut() {
            if ticks % 200 == 0 {
                let r = t.route;
                t.log(&format!("info\t{r}\t{:.1} s: hunt: wave {wave} enemies {}", t.t(), all.join(" ")));
            }
            // No one hurt for ~10 s: the fighters may still stand in their
            // opening line-up, which waits for Cross (and takes no hits).
            if life == t.hunt_life {
                t.hunt_still += 1;
            } else {
                t.hunt_still = 0;
                t.hunt_life = life;
            }
            if t.hunt_still >= 5 && !live.is_empty() {
                t.hunt_still = 0;
                t.tap(btn::CROSS, 2);
            }
        }
        let Some(m) = self.boot.machine() else { return };
        if let (true, Some(t)) = (p1 != 0, target) {
            for base in [0x90u32, 0xa0, 0x390] {
                for i in 0..12u32 {
                    let b = m.ram.rd(t.0 + 0x90 + i);
                    m.ram.wr(p1 + base + i, b);
                }
                let x = f32::from_bits(rd(m, p1 + base)) + 50.0;
                for (i, b) in x.to_bits().to_le_bytes().into_iter().enumerate() {
                    m.ram.wr(p1 + base + i as u32, b);
                }
            }
        }
    }
}

/// Frames a second over the slowest 1/`per` of frame times (ms): the
/// mean of that slowest share (at least one frame) as a rate. 1000 =
/// the 0.1% low.
fn low_share(ms: &[f32], per: usize) -> f32 {
    if ms.is_empty() {
        return 0.0;
    }
    let mut v = ms.to_vec();
    v.sort_by(|a, b| b.total_cmp(a));
    let n = (v.len() / per).max(1);
    let mean = v[..n].iter().sum::<f32>() / n as f32;
    if mean > 0.0 { 1000.0 / mean } else { 0.0 }
}

fn finish(t: &mut Child, finished: bool) {
    if finished {
        t.cmd += 1;
        t.phase = Phase::Next;
    }
}

fn cond_true(c: &Cond, arg: Option<u32>, n: &Now, t: &Child) -> bool {
    let _ = t;
    match c {
        Cond::Title => n.title,
        Cond::PressStart => n.press,
        Cond::TitleOrPress => n.title || n.press,
        Cond::Playing => n.playing(),
        Cond::Loading => n.covered || n.loading > 0.0 || !n.in_area,
        Cond::Movie => n.movie,
        Cond::Area => arg.is_some_and(|a| u32::from(n.area) == a) && n.playing(),
        Cond::Wave => arg.is_some_and(|w| n.in_run && n.wave >= w),
        Cond::RunOver => !n.in_run,
        Cond::ModesOpen => n.modes_open,
        Cond::WeeklyPage => n.coop_view == "weekly page",
        Cond::WeeklyCard => n.coop_view == "weekly card",
        Cond::TrialPick => n.coop_view == "trial pick card",
        Cond::TrialOver => n.coop_view == "trial over card",
        Cond::RushCard => n.coop_view == "boss rush card",
        Cond::Assign => n.coop_view == "assign screen",
        Cond::TeamOver => n.team_over.is_some(),
        Cond::Pause => n.pause,
        Cond::Menu => n.menu.is_some(),
        Cond::Choice => n.menu.as_ref().is_some_and(|m| m.0.contains("Choice")),
    }
}

/// Ray tracing on vs off (or any two captures of the same moment).
fn compare(t: &mut Child, a: &Frame, b: &Frame, na: &str, nb: &str) {
    let sat = b.chroma / a.chroma.max(1.0);
    let bright = b.mean / a.mean.max(1.0);
    // Regions much darker in one than the other (black characters...).
    let mut darker_b = 0;
    let mut darker_a = 0;
    for c in 0..GX * GY {
        let (x, y) = (a.grid[c], b.grid[c]);
        if x > 30.0 && y < x * 0.35 {
            darker_b += 1;
        }
        if y > 30.0 && x < y * 0.35 {
            darker_a += 1;
        }
    }
    let share = |n: usize| n as f32 * 100.0 / (GX * GY) as f32;
    let d = format!(
        "{nb} vs {na}: saturation {:.1} vs {:.1} (x{sat:.2}), brightness {:.1} vs {:.1} (x{bright:.2}), much darker in {nb}: {:.1}%, much darker in {na}: {:.1}%",
        b.chroma,
        a.chroma,
        b.mean,
        a.mean,
        share(darker_b),
        share(darker_a)
    );
    let mut bad = Vec::new();
    if sat > 1.35 {
        bad.push(format!("{nb} oversaturated"));
    }
    if sat < 0.6 {
        bad.push(format!("{nb} washed out"));
    }
    if share(darker_b) > 3.0 {
        bad.push(format!("dark regions in {nb}"));
    }
    if share(darker_a) > 3.0 {
        bad.push(format!("dark regions in {na}"));
    }
    if bright > 1.6 || bright < 0.6 {
        bad.push("very different brightness".into());
    }
    if bad.is_empty() {
        let r = t.route;
        t.log(&format!("info\t{r}\t{:.1} s: compare {d}", t.t()));
    } else {
        t.check(true, "LOOKS DIFFERENT", &format!("{}: {d}", bad.join(", ")), Some(b));
    }
}
