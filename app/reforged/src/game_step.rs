//! F1 "Game step: Every frame" (`display.ini` `game_step = smooth`): each
//! picture shows the game at its own moment (`sor_machine::live`).
//!
//! The game's 60 steps a second run as always. For a picture at the share
//! `a` of the way from step `n` to the next, the game's own code is run
//! ahead with the newest input, noted and undone, and the render thread
//! draws the kept frame with everything placed at `n + a`
//! (`sor_render::Heading`). While these pictures come, the game frames'
//! own pictures, which show a moment one to two steps older, are not shown.
//!
//! Where it can (not in co-op, online or VR), the running ahead happens on
//! two threads of its own ([`LiveSide`]) and goes two steps far. Then the
//! next step's way is known, with the newest input, before that step has
//! run, and pictures need not lag behind the game's clock to wait for it.
//! `SOR_LIVE_SIDE=0` keeps it in the game's own machine.

use std::collections::VecDeque;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use sor_machine::live::{self, Poses, Scope};
use sor_machine::live_camera;
use sor_machine::live_cost::{LiveSide, SetInput};
use sor_native::items::Mat4;

use super::live_game::LivePads;
use super::*;

const TICK: Duration = Duration::from_nanos(16_666_667);
/// A picture may be shown this much before its moment.
const DUE_EARLY: Duration = Duration::from_micros(500);
/// Without a picture of its own for this long, the game frames' are shown.
const GIVE_UP: Duration = Duration::from_millis(250);

/// (when it is due on screen, n + a, how long it took, the picture)
type Done = (Instant, f64, Duration, Option<gpu::Texture>);

/// The input a step that runs now was given.
#[derive(Clone)]
struct Ran {
    /// The machine's count of frames before it, and what was locked on to.
    frames: u64,
    lock: Option<sor_machine::LockOut>,
    pads: sor_platform::pad::Pads,
    orbit: Option<sor_machine::OrbitIn>,
    cam_mouse: Option<sor_machine::CamMouse>,
    latched: u32,
}

impl LivePads {
    /// Gives a machine this input for a trial.
    fn put(&self, m: &mut sor_machine::Machine) {
        let p = &self.first;
        (m.orbit, m.cam_mouse, m.crowd_latched) = (p.orbit, p.cam_mouse, p.latched);
        m.plat.pads.set_input(0, p.pad);
        for (k, s) in self.seats.iter().enumerate() {
            if let Some(s) = s {
                m.plat.pads.set_player_input(k, *s);
            }
        }
    }

    /// The same held for one step more.
    fn held(self) -> LivePads {
        LivePads { first: self.then, ..self }
    }
}

/// A step's real end takes the place of what a trial saw coming: the input
/// (a friend's above all) may have changed since. Pictures still on that
/// way go on to it without a jump, and the next step's start from it.
fn settle(to: &mut Poses, end: &Poses) {
    let (turn, fx) = (to.turn, to.fx.take());
    *to = Poses { turn, fx, ..end.clone() };
}

/// From step `n` to the next, as the last trial saw it. On screen from
/// `start`, one 60th long.
struct Way {
    n: u64,
    start: Instant,
    from: Poses,
    to: Poses,
    /// Split screen: the players' places, there and back
    /// (`coop::views_ahead`). The hooks' own are another step's while the
    /// one before is on show or the next one runs.
    views: Option<Vec<(u8, [f32; 3], [f32; 3])>>,
}

pub(super) struct GameStep {
    tx: Sender<Done>,
    rx: Receiver<Done>,
    /// The step the noted trial belongs to, and where everything is heading.
    step: u64,
    to: Option<Poses>,
    /// Per game frame still in the front end, the camera its items were
    /// made with.
    cams: VecDeque<Option<(Mat4, Mat4)>>,
    /// The last steps' HUD lists with their numbers, oldest first.
    huds: VecDeque<(u64, sor_native::live_hud::Lists)>,
    /// What the last pictures showed, to ease a change of input.
    ease: sor_machine::live_pose::Ease,
    cam_ease: live_camera::Ease,
    /// When the last step was due. Not the clock's own mark: online a
    /// step may wait for a friend's input, and the picture with it.
    slot: Option<Instant>,
    waiting: bool,
    /// The last step's way, the one before, which is still on show while
    /// the step and its trial run, and one more for the motion vectors.
    ways: VecDeque<Way>,
    /// How long after a step was due the first picture of its way can be on
    /// screen: every way is shown that much later, so that the pictures
    /// never run out of it and then jump.
    lag: Duration,
    /// Finished pictures that wait for their moment.
    ready: Vec<(Instant, f64, gpu::Texture)>,
    /// When the last picture asked for is due, and its moment.
    last_at: Option<Instant>,
    /// When the next picture can be asked for, where it was too early.
    ask_at: Option<Instant>,
    asked_key: f64,
    /// The step whose way was worked out just now, with the newest input.
    fresh: Option<u64>,
    /// The trials' own machines, while they can be used, and whether they
    /// hold the last step's end.
    side: Option<LiveSide>,
    beside: bool,
    /// Whether the graphics card keeps up.
    room: Room,
    /// The wide trial of step `step` still runs beside the game.
    wide: bool,
    /// While a step runs: its input.
    ran: Option<Ran>,
    /// The near trial under way or not taken yet: the step it goes from
    /// and how many it runs.
    near: Option<(u64, u32)>,
    /// The player's model, for the log.
    me: u32,
    /// VR: where the headset's thread finds the newest trial, the hands it
    /// was run with, and how long after a step was due its trial is ready.
    vr: sor_render::VrAheadSlot,
    vr_known: bool,
    /// The newest step's frame number for the renderer
    /// (`NativeFrame::frame`), and the step it is of.
    pub(super) frame: (u64, u64),
    /// `huds` for the headset's thread.
    vr_huds: Arc<std::sync::Mutex<Vec<(u64, sor_native::live_hud::Lists)>>>,
    vr_fed: u64,
    vr_lag: Duration,
    vr_ease: Arc<std::sync::Mutex<(sor_machine::live_pose::Ease, live_camera::Ease)>>,
    /// Where the last two steps' ways lead, by step.
    vr_to: VecDeque<(u64, Arc<std::sync::Mutex<Poses>>)>,
    shown_at: Option<Instant>,
    shown_key: f64,
    cost: Duration,
    /// Since the last line: pictures, trials' time, the longest one.
    count: (u64, Duration, Duration),
    said: Option<Instant>,
}

impl Default for GameStep {
    fn default() -> Self {
        let (tx, rx) = channel();
        GameStep {
            tx,
            rx,
            step: u64::MAX,
            to: None,
            cams: VecDeque::new(),
            ease: Default::default(),
            cam_ease: Default::default(),
            slot: None,
            waiting: false,
            huds: VecDeque::new(),
            ways: VecDeque::new(),
            lag: Duration::from_millis(6),
            ready: Vec::new(),
            last_at: None,
            ask_at: None,
            asked_key: 0.0,
            fresh: None,
            side: None,
            beside: false,
            room: Room::default(),
            wide: false,
            ran: None,
            near: None,
            me: 0,
            vr: Default::default(),
            vr_known: false,
            frame: (0, 0),
            vr_huds: Default::default(),
            vr_fed: 0,
            vr_lag: Duration::from_millis(8),
            vr_ease: Default::default(),
            vr_to: VecDeque::new(),
            shown_at: None,
            shown_key: 0.0,
            cost: Duration::from_millis(4),
            count: Default::default(),
            said: None,
        }
    }
}

impl GameStep {
    /// Step `n`'s own HUD lists, for the pictures around it.
    fn hud_step(&mut self, n: u64, from: &Poses) {
        // (A step back, or a stretch without: what is there is another time.)
        if self.huds.back().is_some_and(|h| h.0 >= n || h.0 + 1 < n) {
            if self.huds.back().is_some_and(|h| h.0 == n) {
                return;
            }
            self.huds.clear();
        }
        if let Some(f) = &from.fx {
            self.huds.push_back((n, f.hud.clone()));
        }
        while self.huds.len() > 4 {
            self.huds.pop_front();
        }
    }

    /// The moment `a` after step `n` in the renderer's frame numbers.
    fn frame_at(&self, n: u64, a: f32) -> f64 {
        let (frame, step) = self.frame;
        frame as f64 + (n as f64 - step as f64) + f64::from(a)
    }

    /// The camera a game frame's items were drawn with, as the front end
    /// hands it out.
    pub(super) fn frame_cam(&mut self) -> Option<(Mat4, Mat4)> {
        self.cams.pop_front().flatten()
    }

    /// The front end started anew: `keep` frames are in it.
    pub(super) fn trim(&mut self, keep: usize) {
        while self.cams.len() > keep {
            self.cams.pop_front();
        }
    }

    /// While a step runs: the machine's count of frames before it, and what
    /// was locked on to.
    pub(super) fn running(&self) -> Option<(u64, Option<sor_machine::LockOut>)> {
        self.ran.as_ref().map(|r| (r.frames, r.lock))
    }

    /// Whether pictures of this kind are coming, so that the game frames'
    /// own are not shown.
    pub(super) fn showing(&self) -> bool {
        self.shown_at.is_some_and(|t| t.elapsed() < GIVE_UP)
    }

    /// Whether these pictures come from trials beside the game.
    pub(super) fn beside(&self) -> bool {
        self.beside && self.showing()
    }

    /// Takes in the near trial under way, waiting `most` for it. Left for
    /// the next picture when it takes longer.
    fn near_in(&mut self, most: Duration) {
        let (Some((step, steps)), Some(side)) = (self.near, self.side.as_mut()) else { return };
        if !side.done_within(Scope::Near, most) {
            return;
        }
        self.near = None;
        let Some((ends, _)) = side.take(Scope::Near).filter(|_| step == self.step) else { return };
        for w in &mut self.ways {
            let put = |p: &mut Poses, k: usize| {
                if let Some(e) = ends.get(k) {
                    *p = std::mem::take(p).with_near(e);
                }
            };
            if w.n == step {
                put(&mut w.to, 0);
            } else if w.n == step + 1 && steps == 2 {
                put(&mut w.from, 0);
                put(&mut w.to, 1);
            }
        }
    }

    /// Between redraws: when to look again.
    pub(super) fn look_at(&self) -> Option<Instant> {
        self.ask_at.filter(|t| *t > Instant::now())
    }

    /// The moment of the picture on show.
    pub(super) fn shown_moment(&self) -> Option<f64> {
        self.showing().then_some(self.shown_key)
    }
}

/// Whether the graphics card has room for these pictures. Each step costs
/// it the game's own hidden frame and at least one picture; where the two do
/// not fit in a step, the game's own pictures alone give more.
#[derive(Default)]
struct Room {
    /// No room: what a hidden frame cost against a picture, and since when.
    short: Option<(f32, Instant)>,
    /// How long the other way has looked better.
    since: Option<Instant>,
    /// How long to stay with the game's own pictures at least; longer each
    /// time it did not last.
    hold: Duration,
    back: Option<Instant>,
    /// Since when these pictures are counted, the step then, and how many
    /// have been shown.
    count: Option<(Instant, u64, u32)>,
}

impl Room {
    const SURE: Duration = Duration::from_secs(1);
    const HOLD: Duration = Duration::from_secs(3);
    /// Pictures are counted over this long.
    const COUNT: Duration = Duration::from_secs(3);

    /// Whether fewer of these pictures came lately than steps ran, so that
    /// the game's own would show more, whatever the reason. `cap`: the
    /// frame rate limit (0 none).
    fn few(&mut self, step: u64, shown: bool, showing: bool, cap: u32, now: Instant) -> bool {
        if !showing || self.short.is_some() || (cap != 0 && cap < 60) {
            self.count = None;
            return false;
        }
        let c = self.count.get_or_insert((now, step, 0));
        c.2 += u32::from(shown);
        if now.duration_since(c.0) < Self::COUNT {
            return false;
        }
        let (from, pics) = (c.1, c.2);
        self.count = Some((now, step, 0));
        f64::from(pics) < step.saturating_sub(from) as f64 * 0.93
    }

    /// `ms`: the card's time for a game frame and for a picture between
    /// steps (`sor_render::gpu_frame_ms`).
    fn look(&mut self, ms: [Option<f32>; 2], showing: bool, few: bool, now: Instant) {
        let tick = TICK.as_secs_f32() * 1000.0;
        let turn = match (self.short, ms) {
            (None, [Some(g), Some(b)]) => showing && g + b + 0.4 > tick,
            // The game frame is drawn in full now, as a picture would be.
            (Some((r, t)), [Some(g), _]) => now.duration_since(t) > self.hold && (1.0 + r) * g + 0.4 < tick * 0.9,
            _ => false,
        };
        if !turn && !few {
            self.since = None;
            return;
        }
        if !few && now.duration_since(*self.since.get_or_insert(now)) < Self::SURE {
            return;
        }
        self.since = None;
        if self.short.take().is_some() {
            self.back = Some(now);
        } else {
            let (g, b) = (ms[0].unwrap_or(1.0), ms[1].unwrap_or(1.0));
            let lasted = self.back.is_none_or(|t| now.duration_since(t) > Duration::from_secs(60));
            self.hold = if lasted { Self::HOLD } else { (self.hold * 2).min(Duration::from_secs(48)) };
            self.short = Some(((g / b.max(0.1)).min(1.0), now));
        }
        note(|| format!("room,{},{ms:?}", self.short.is_none()));
    }
}

/// `SOR_STEP_ROOM=0`: these pictures even where the card has no room.
fn room_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_STEP_ROOM").map_or(true, |v| v.trim() != "0"))
}

impl GameStep {
    /// Takes in the pictures the render thread has finished.
    fn collect(&mut self) {
        while let Ok((at, key, took, pic)) = self.rx.try_recv() {
            self.waiting = false;
            self.cost = self.cost.mul_f32(0.8) + took.mul_f32(0.2);
            self.ready.extend(pic.map(|p| (at, key, p)));
        }
    }

    /// Whether one of these pictures is to go on screen now.
    pub(super) fn picture_due(&mut self) -> bool {
        self.collect();
        let due = Instant::now() + DUE_EARLY;
        self.beside && self.showing() && self.ready.iter().any(|r| r.0 <= due)
    }
}

/// The longest a picture waits for the players and the camera with the
/// newest input. They take 0.5 to 1 ms; with other work on every core it
/// can be 10, and the picture is better on time with the input before.
const NEAR_WAIT: Duration = Duration::from_micros(2500);

/// Wakes the main loop while it sleeps until the next redraw: a look ahead
/// or a picture is ready, and the next can be asked for.
static LOOP: std::sync::OnceLock<std::sync::Mutex<winit::event_loop::EventLoopProxy<()>>> = std::sync::OnceLock::new();

pub(super) fn set_loop(p: winit::event_loop::EventLoopProxy<()>) {
    let _ = LOOP.set(std::sync::Mutex::new(p));
}

fn wake_loop() {
    if let Some(p) = LOOP.get() {
        let _ = p.lock().unwrap_or_else(|e| e.into_inner()).send_event(());
    }
}

/// `SOR_LIVE_SIDE`: 0 = trials in the game's own machine, as in co-op and
/// VR; `check` = the copies are compared with the game after every step.
fn side_env() -> &'static str {
    static V: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    V.get_or_init(|| std::env::var("SOR_LIVE_SIDE").unwrap_or_default())
}

/// Where a camera stands and its viewing direction, for the log.
fn eye(cam: &(Mat4, Mat4)) -> [[f32; 3]; 2] {
    let c = &cam.1;
    let row = |v: [f32; 3]| (0..3).map(|i| c[i][0] * v[0] + c[i][1] * v[1] + c[i][2] * v[2]).collect::<Vec<_>>();
    let t = row([-c[3][0], -c[3][1], -c[3][2]]);
    [[t[0], t[1], t[2]], [c[0][2], c[1][2], c[2][2]]]
}

/// `SOR_PICTURE_LOG=1`: `step-log.csv`, a line per step, per picture asked for (its moment, the camera, the
/// player's joints) and per picture shown, with the time in ms first.
/// `SOR_STEP_HASH=1` with it: each step's line has a hash of the game's
/// memory. That holds the main thread about 4 ms a step: not for timing runs.
pub(super) fn note(line: impl FnOnce() -> String) {
    use std::io::Write;
    static OUT: std::sync::OnceLock<Option<(Instant, std::sync::Mutex<std::fs::File>)>> = std::sync::OnceLock::new();
    if !crate::picture_log::on() {
        return;
    }
    if let Some((t, f)) = OUT.get_or_init(|| Some((Instant::now(), std::sync::Mutex::new(std::fs::File::create("step-log.csv").ok()?)))) {
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let _ = writeln!(f.lock().unwrap_or_else(|e| e.into_inner()), "{ms:.3},{}", line());
    }
}

impl super::Game {
    fn game_step_wanted(&self) -> bool {
        self.display.live_step
            && self.game_step.room.short.is_none()
            && self.display.pc_frame
            && !self.settings.open
            && !self.travel_hold
            && !self.travel.hiding()
            && self.modern.photo.is_none()
            && self.boot.state == RunState::Running
            && !self.load_warm.active()
            && self.gpu.as_ref().is_some_and(|g| g.fg.as_ref().is_none_or(|f| !f.active))
    }

    /// Before a step, online too: whether it is to note what it draws, as
    /// the pictures after it start from that. Gives the setting back.
    pub(super) fn game_step_watch(&mut self) -> bool {
        let on = self.display.live_step;
        self.boot.live_watch(on);
        self.boot.live_fx_watch(on);
        on
    }

    /// Before a step runs: whether it notes what it draws.
    pub(super) fn game_step_begin(&mut self) {
        let on = self.game_step_watch();
        let frames = self.boot.frames;
        self.game_step.ran = self.boot.machine().filter(|_| on).map(|m| Ran {
            frames,
            lock: m.lock_out,
            pads: m.plat.pads.clone(),
            orbit: m.orbit,
            cam_mouse: m.cam_mouse,
            latched: m.crowd_latched,
        });
    }

    /// After a step: its frame's items were made with the camera of the
    /// step before.
    pub(super) fn game_step_ran(&mut self) {
        let was = self.display.live_step.then(|| self.boot.camera_before()).flatten();
        self.game_step.cams.push_back(was);
        self.game_step.slot = self.tick_slot;
        self.game_step.ran = None;
        self.game_step_sync();
        if crate::picture_log::on() {
            static HASH: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            let hash = *HASH.get_or_init(|| std::env::var("SOR_STEP_HASH").is_ok_and(|v| v.trim() == "1"));
            let sum = self.boot.machine().filter(|_| hash).map_or(0, |m| sor_machine::rewind::ram_checksum(&m.ram.main));
            note(|| format!("step,{},{sum:016x}", self.ticks));
        }
    }

    /// After a step: hands the trials' own machines what it changed.
    fn game_step_sync(&mut self) {
        let can = self.display.live_step && self.vr.is_none() && self.online.is_none() && side_env() != "0" && LiveSide::fits(&self.boot);
        let s = &mut self.game_step;
        if !can {
            s.side = None;
        } else if s.side.is_none() {
            s.side = LiveSide::new(&mut self.boot, wake_loop).ok();
        }
        let beside = s.side.as_mut().is_some_and(|l| l.sync(&mut self.boot));
        if beside != s.beside {
            // The other kind of way from this step on (somebody joined or
            // left). The one on show goes on to its end, and the pictures
            // come nearer the game's clock little by little.
            let n = self.ticks;
            s.ways.retain(|w| w.n < n);
            s.to = None;
            s.step = u64::MAX;
            if !s.showing() {
                s.lag = if beside { Duration::ZERO } else { Duration::from_millis(6) };
            }
        }
        (s.beside, s.wide) = (beside, false);
        if side_env() == "check" {
            if let Some(l) = s.side.as_mut() {
                let same = l.same_as(&mut self.boot);
                note(|| format!("copy,{same}"));
            }
        }
    }

    /// Shows a finished picture and asks for the next. `false` where these
    /// pictures are not to be had: the in-between frames go on as before.
    pub(super) fn game_step_frames(&mut self, now: Instant) -> bool {
        if self.vr.is_some() {
            self.game_step_vr();
            return false;
        }
        self.game_step.collect();
        let due = now + DUE_EARLY;
        let s = &mut self.game_step;
        let had = s.count.0;
        if let Some(i) = s.ready.iter().rposition(|r| r.0 <= due) {
            let (moment, key, p) = s.ready.drain(..=i).last().expect("found");
            (s.shown_key, s.shown_at) = (key, Some(now));
            s.count.0 += 1;
            note(|| format!("shown,{key:.4}"));
            if !self.travel_hold {
                crate::picture_log::between_taken(key.floor() as u64, key.fract() as f32, Instant::now());
                self.picture = Some(p);
                self.picture_gen += 1;
                self.picture_src = "step";
                self.moment = (self.picture_gen, Some(moment));
                self.timing.shown();
            }
        }
        if room_on() && self.display.live_step {
            let (step, cap) = (self.ticks, self.frame_cap());
            let s = &mut self.game_step;
            let showing = s.showing();
            let few = s.room.few(step, s.count.0 != had, showing, cap, now);
            s.room.look(sor_render::gpu_frame_ms(), showing, few, now);
        }
        self.game_step_ask()
    }

    /// Asks for the next picture, if it is time. Also between redraws:
    /// after a step and while one runs.
    pub(super) fn game_step_ask(&mut self) -> bool {
        // The game is running its frame just now (`game_frame` shows
        // pictures meanwhile): it can't run ahead, the way it is on is
        // known.
        let running = self.game_step.ran.is_some() || self.boot.machine().is_none();
        let beside = self.game_step.beside;
        if running {
            if !self.game_step.showing() {
                return false;
            }
        } else {
            if !self.game_step_wanted() || !self.boot.live_ready() || self.game_step.slot.is_none() {
                return self.game_step_off();
            }
            // Each step's way as soon as the step is done.
            if beside {
                if self.game_step.step != self.ticks && !self.game_step_side_way() {
                    return self.game_step_off();
                }
            } else if self.game_step.ways.back().is_none_or(|w| w.n != self.ticks) && !self.game_step_way() {
                return self.game_step_off();
            }
        }
        if beside {
            self.game_step_side_wide(false);
        }
        self.game_step.ask_at = None;
        let gap = self.game_step_gap();
        let Some(gpu) = self.gpu.as_ref() else { return false };
        let s = &self.game_step;
        if s.waiting || s.ready.len() > 1 || gpu.rt.pending() > 1 {
            // One job before it is the step's own frame.
            return true;
        }
        // When it can be on screen, and the moment it shows.
        let soon = Instant::now() + s.cost.mul_f32(1.15);
        let mut at = s.last_at.map_or(soon, |t| soon.max(t + gap));
        // On a redraw's own time, or it would wait for the next one.
        let cap = self.frame_cap();
        if let Some(p) = crate::pacer::Pacer::period(cap).filter(|p| beside && gap <= *p + Duration::from_micros(50)) {
            let least = s.last_at.map_or(soon, |t| soon.max(t + p / 2));
            at = self.pacer.slot(cap, least).unwrap_or(at);
        }
        if beside && at > soon + gap {
            // Too early: it would show older input than it could.
            self.game_step.ask_at = at.checked_sub(gap + s.cost.mul_f32(1.15));
            return true;
        }
        let on = |w: &Way| at.checked_duration_since(w.start).map(|d| d.as_secs_f32() / TICK.as_secs_f32());
        let Some((i, a)) = s.ways.iter().enumerate().rev().find_map(|(i, w)| Some((i, on(w)?))) else { return true };
        let last = s.ways.len() - 1;
        if i == last && a > 1.0 {
            // Past what is known: the next step's way tells.
            return true;
        }
        let a = a.min(1.0);
        let key = s.ways[i].n as f64 + f64::from(a);
        if s.last_at.is_some() && key <= s.asked_key && s.asked_key - key < 60.0 {
            // At the end of what is known: the next step is late.
            return true;
        }
        // The newest input, where the picture is not past it.
        if beside {
            self.game_step_side_near(i, running);
        } else if !running && i == last && self.game_step.fresh != Some(self.ticks) && !self.game_step_near() {
            return self.game_step_off();
        }
        self.game_step.fresh = None;
        let s = &mut self.game_step;
        let w = &s.ways[i];
        let table = |p: &Poses| p.models.iter().map(|(&k, j)| (k, Arc::from(&j[..]))).collect();
        let heading = sor_render::Heading {
            from: table(&w.from),
            now: table(&s.ease.picture(w.n, &w.from, &w.to, a)),
            cam_from: (w.from.ws, w.from.wc),
            cam_now: live::camera_eased(&mut s.cam_ease, w.n, i.checked_sub(1).map(|b| &s.ways[b]).filter(|b| b.n + 1 == w.n).map(|b| &b.to), &w.from, &w.to, a),
            was: i.checked_sub(1).map(|b| {
                let b = &s.ways[b].from;
                sor_render::Was { joints: table(b), cam: (b.ws, b.wc), share: a }
            }),
            moment: Some(key),
        };
        self.marks.picture(key, w.n, &w.from, &w.to, a, &heading.cam_now.0);
        // What the heading does not name moves between the kept frame's last
        // two states; the kept frame is the newest step's.
        let rest = match w.n.cmp(&if beside { s.step } else { s.ways[last].n }) {
            std::cmp::Ordering::Less => 0.0,
            std::cmp::Ordering::Equal => a,
            // Its own step is not done yet.
            std::cmp::Ordering::Greater => 1.0,
        };
        let cloth = s.frame_at(w.n, a);
        // Sparks, trails, particles; the HUD and cloth go with them. Each
        // split view places them for itself.
        let fx = w.from.fx.clone().zip(w.to.fx.clone());
        let hud = fx.is_some().then(|| sor_render::LiveHud { steps: s.huds.iter().cloned().collect(), moment: w.n as f64 + a as f64, ws: heading.cam_now.0 });
        // Split screen: each view goes with its own player.
        let split = w.views.as_ref().filter(|_| self.split_on).map(|v| {
            // Placed at `a` here: `rest` is not this way's share.
            let at = |to: [f32; 3], from: [f32; 3]| std::array::from_fn(|k| from[k] + (to[k] - from[k]) * a);
            let v: Vec<_> = v.iter().map(|&(k, to, from)| (k, at(to, from), at(to, from))).collect();
            sor_render::split_views(&v)
        });
        if crate::picture_log::on() {
            let c = eye(&heading.cam_now);
            if let Some(k) = self.boot.player_model() {
                self.game_step.me = k;
            }
            let me = heading.now.get(&self.game_step.me).map(|j| j.iter().map(|m| [m[3][0], m[3][1], m[3][2]]).collect::<Vec<_>>());
            note(|| format!("asked,{key:.4},{running},{c:?},{me:?}"));
        }
        let s = &mut self.game_step;
        s.waiting = true;
        (s.last_at, s.asked_key) = (Some(at), key);
        let tx = s.tx.clone();
        if s.said.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
            if let (Some(t), true) = (s.said, s.count.0 > 0) {
                let n = s.count.0 as f64;
                println!("game step: {:.0} pictures a second at their own moment, {:.1} ms after the game's clock; working each out took {:.2} ms (longest {:.2})", n / t.elapsed().as_secs_f64(), s.lag.as_secs_f64() * 1000.0, s.count.1.as_secs_f64() * 1000.0 / n, s.count.2.as_secs_f64() * 1000.0);
            }
            (s.said, s.count) = (Some(Instant::now()), Default::default());
        }
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.rt.run(move |r| {
                let t = Instant::now();
                r.set_heading(Some(heading));
                r.set_live_fx(fx, Some(a));
                r.set_live_hud(hud);
                r.set_live_cloth(Some(cloth));
                let was = split.map(|s| r.replace_split(s));
                let p = r.replay(rest);
                if let Some(w) = was {
                    r.set_split(w);
                }
                r.set_heading(None);
                r.set_live_fx(None, None);
                r.set_live_hud(None);
                r.set_live_cloth(None);
                crate::picture_log::between_job(key.floor() as u64, key.fract() as f32, t, Instant::now());
                let _ = tx.send((at, key, t.elapsed(), p));
                wake_for_picture();
                wake_loop();
            });
        }
        true
    }

    /// These pictures are not to be had: the game frames' own come back.
    fn game_step_off(&mut self) -> bool {
        let s = &mut self.game_step;
        (s.shown_at, s.last_at) = (None, None);
        s.ready.clear();
        s.ways.clear();
        s.ease.reset();
        s.cam_ease = Default::default();
        if s.beside {
            s.step = u64::MAX;
        }
        false
    }

    /// Beside the game, after a step: its way starts where it really ended,
    /// and the next two are asked for. Only a way nobody foresaw is waited
    /// for.
    fn game_step_side_way(&mut self) -> bool {
        let (Some(slot), Some(p)) = (self.game_step.slot, self.live_pad()) else { return false };
        let from = self.boot.drawn();
        let n = self.ticks;
        let s = &mut self.game_step;
        s.hud_step(n, &from);
        let Some(side) = s.side.as_mut() else { return false };
        let then = p.held();
        s.wide = side.start(Scope::Wide, 2, Box::new(move |m, k| if k == 0 { p.put(m) } else { then.put(m) }));
        s.step = n;
        note(|| format!("lag,{n},{:.3}", s.lag.as_secs_f64() * 1000.0));
        let start = slot + s.lag;
        let foreseen = s.ways.back().is_some_and(|w| w.n == n);
        match s.ways.back_mut().filter(|w| w.n == n) {
            Some(w) => (w.start, w.from) = (start, from),
            // (Its end comes with the trial.)
            None => s.ways.push_back(Way { n, start, to: from.clone(), from, views: None }),
        }
        while s.ways.front().is_some_and(|w| w.n + 2 < n) {
            s.ways.pop_front();
        }
        foreseen || self.game_step_side_wide(true)
    }

    /// Takes in the wide trial's answer: the last step's way and the next's.
    fn game_step_side_wide(&mut self, wait: bool) -> bool {
        let s = &mut self.game_step;
        let Some(side) = s.side.as_mut().filter(|_| s.wide) else { return false };
        if !wait && side.busy(Scope::Wide) {
            return false;
        }
        let t = Instant::now();
        s.wide = false;
        let Some((ends, _)) = side.take(Scope::Wide) else { return false };
        let known = side.ready_at(Scope::Wide);
        s.count.2 = s.count.2.max(t.elapsed());
        s.count.1 += t.elapsed();
        let mut ends = ends.into_iter();
        let (Some(a), Some(b), Some(w)) = (ends.next(), ends.next(), s.ways.back_mut()) else { return false };
        w.to = a.clone();
        let mut from = a;
        // The HUD is known from whole steps only: the last one's stays.
        if let (Some(f), Some(real)) = (from.fx.as_mut(), &w.from.fx) {
            Arc::make_mut(f).hud = real.hud.clone();
        }
        let next = Way { n: w.n + 1, start: w.start + TICK, from, to: b, views: None };
        s.ways.push_back(next);
        // This must be known before the next way's pictures run out: only
        // where all of it takes longer than a 60th do they start later.
        if let (Some(slot), Some(known)) = (s.slot, known) {
            let late = (known.saturating_duration_since(slot) + s.cost.mul_f32(1.2) + DUE_EARLY).saturating_sub(TICK).min(TICK);
            s.lag = if late > s.lag { (s.lag + late) / 2 } else { s.lag.mul_f32(0.95) + late.mul_f32(0.05) };
        }
        true
    }

    /// Way `i` with the newest input, worked out beside the game. While a
    /// step runs, it goes from the input that step was given.
    fn game_step_side_near(&mut self, i: usize, running: bool) {
        let n = self.game_step.ways[i].n;
        if n < self.game_step.step {
            return;
        }
        let steps = if n > self.game_step.step { 2 } else { 1 };
        if running && steps == 1 {
            // Its input is given: nothing newer to show.
            return;
        }
        let Some(p) = self.live_pad() else { return };
        let s = &mut self.game_step;
        let t = Instant::now();
        // One that came too late for its own picture, first.
        s.near_in(Duration::ZERO);
        let Some(side) = s.side.as_mut() else { return };
        if side.busy(Scope::Near) {
            // Other work has its core: this picture goes with what is known.
            return;
        }
        let input: SetInput = match s.ran.clone().filter(|_| running) {
            Some(r) => Box::new(move |m, k| {
                if k == 0 {
                    (m.orbit, m.cam_mouse, m.crowd_latched) = (r.orbit, r.cam_mouse, r.latched);
                    m.plat.pads = r.pads.clone();
                } else {
                    p.put(m);
                }
            }),
            None => {
                let then = p.held();
                Box::new(move |m, k| if k == 0 { p.put(m) } else { then.put(m) })
            }
        };
        if !side.start(Scope::Near, steps, input) {
            return;
        }
        s.near = Some((s.step, steps));
        s.near_in(NEAR_WAIT);
        s.count.1 += t.elapsed();
        s.count.2 = s.count.2.max(t.elapsed());
    }

    /// After a step: the way to the next, and when it goes on screen.
    fn game_step_way(&mut self) -> bool {
        let (Some(slot), Some(from)) = (self.game_step.slot, self.game_step_ahead()) else { return false };
        let views = self.views_ahead();
        let s = &mut self.game_step;
        let Some(to) = s.to.clone() else { return false };
        let late = (slot.elapsed() + s.cost.mul_f32(1.2) + DUE_EARLY).min(TICK);
        // Half way up with a late one, down slowly.
        s.lag = if late > s.lag { (s.lag + late) / 2 } else { s.lag.mul_f32(0.95) + late.mul_f32(0.05) };
        if let Some(w) = s.ways.back_mut().filter(|w| w.n + 1 == self.ticks) {
            settle(&mut w.to, &from);
            for (k, to, _) in w.views.iter_mut().flatten() {
                if let Some(v) = views.iter().flatten().find(|v| v.0 == *k) {
                    *to = v.2;
                }
            }
        }
        s.ways.push_back(Way { n: self.ticks, start: slot + s.lag, from, to, views });
        while s.ways.len() > 3 {
            s.ways.pop_front();
        }
        s.fresh = Some(self.ticks);
        note(|| format!("lag,{},{:.3}", self.ticks, self.game_step.lag.as_secs_f64() * 1000.0));
        true
    }

    /// The last way with the newest input.
    fn game_step_near(&mut self) -> bool {
        if self.game_step_ahead().is_none() {
            return false;
        }
        let views = self.views_ahead();
        let s = &mut self.game_step;
        if let (Some(w), Some(to)) = (s.ways.back_mut(), s.to.as_ref()) {
            w.to = to.clone();
            w.views = views;
        }
        true
    }

    /// Where each split view's player is after the step and heading in the
    /// trial just run.
    fn views_ahead(&self) -> Option<Vec<(u8, [f32; 3], [f32; 3])>> {
        let st = self.coop.as_ref().filter(|_| self.split_on)?.lock().unwrap_or_else(|e| e.into_inner());
        sor_machine::coop::views_ahead(&st.views, &st.live_views)
    }

    /// Runs the game ahead with the newest input: everything the first time
    /// after a step, then the players and the camera again. What the step
    /// ended with; where it is heading is in `game_step.to`.
    fn game_step_ahead(&mut self) -> Option<Poses> {
        let online = self.online.is_some();
        let input = if online { None } else { self.live_pad() };
        if input.is_none() && (!online || !self.live_online()) {
            return None;
        }
        let first = self.game_step.step != self.ticks || self.game_step.to.is_none();
        let from = self.boot.drawn();
        let t = Instant::now();
        let scope = if first { Scope::Wide } else { Scope::Near };
        let got = match &input {
            Some(p) => self.boot.live_with(scope, &mut |m| p.put(m)),
            None => self.online.as_ref().and_then(|o| o.net.as_ref()).and_then(|n| n.live(&mut self.boot, scope)),
        };
        let took = t.elapsed();
        let n = self.ticks;
        let s = &mut self.game_step;
        s.hud_step(n, &from);
        let Some((to, _)) = got else {
            return None;
        };
        s.count.1 += took;
        s.count.2 = s.count.2.max(took);
        if first {
            (s.step, s.to) = (self.ticks, Some(to));
        } else {
            s.to = s.to.take().map(|t| t.with_near(&to));
        }
        Some(from)
    }

    /// The same for a headset: its thread draws each of its frames at that
    /// frame's own moment (`sor_render::VrAhead`), so it gets the way from
    /// the last step to the next, and a new one with every new hand pose.
    fn game_step_vr(&mut self) {
        if !self.game_step.vr_known {
            if let Some(gpu) = self.gpu.as_mut() {
                let slot = self.game_step.vr.clone();
                gpu.rt.run(move |r| r.set_vr_ahead(slot));
                self.game_step.vr_known = true;
            }
        }
        let first = self.game_step.step != self.ticks;
        let fed = sor_machine::vr_physical::global().fed();
        if !first && fed == self.game_step.vr_fed {
            return;
        }
        let on = self.game_step_wanted() && self.vr.as_ref().is_some_and(|v| v.running()) && self.boot.live_ready();
        let got = if on { self.game_step_ahead() } else { None };
        let me = self.boot.player_model().filter(|_| crate::picture_log::on());
        let s = &mut self.game_step;
        s.vr_fed = fed;
        s.me = me.unwrap_or(s.me);
        let (Some(from), Some(to), Some(slot)) = (got, s.to.clone(), s.slot) else {
            // As without: between the last two game frames.
            s.vr.lock().unwrap_or_else(|e| e.into_inner()).clear();
            *s.vr_ease.lock().unwrap_or_else(|e| e.into_inner()) = Default::default();
            s.vr_to.clear();
            return;
        };
        if first {
            // Each step's way is on show from when it is usually known, so
            // that the headset never runs out of it and then jumps: up at
            // once with a late one, down slowly.
            let late = slot.elapsed().min(TICK);
            s.vr_lag = if late > s.vr_lag { late } else { s.vr_lag.mul_f32(0.98) + late.mul_f32(0.02) };
        }
        let (n, me, ease) = (self.ticks, s.me, s.vr_ease.clone());
        if first {
            *s.vr_huds.lock().unwrap_or_else(|e| e.into_inner()) = s.huds.iter().cloned().collect();
        }
        let (huds, cloth) = (s.vr_huds.clone(), s.frame_at(n, 0.0));
        let table = |p: &Poses| p.models.iter().map(|(&k, j)| (k, Arc::from(&j[..]))).collect();
        s.vr_to.retain(|t| t.0 + 1 == n);
        let before = s.vr_to.back().map(|t| t.1.clone());
        if let Some(b) = before.as_ref().filter(|_| first) {
            settle(&mut b.lock().unwrap_or_else(|e| e.into_inner()), &from);
        }
        let to = Arc::new(std::sync::Mutex::new(to));
        s.vr_to.push_back((n, to.clone()));
        let mut ways = s.vr.lock().unwrap_or_else(|e| e.into_inner());
        // The step before stays until this one's turn comes.
        let start = if first { slot + s.vr_lag } else { ways.pop().map_or(slot + s.vr_lag, |w| w.start) };
        while ways.len() > 1 {
            ways.remove(0);
        }
        ways.push(sor_render::VrAhead {
            start,
            at: Box::new(move |a| {
                let to = to.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let before = before.as_ref().map(|b| b.lock().unwrap_or_else(|e| e.into_inner()).clone());
                let mut ease = ease.lock().unwrap_or_else(|e| e.into_inner());
                let now = ease.0.picture(n, &from, &to, a);
                let cam = live::camera_eased(&mut ease.1, n, before.as_ref(), &from, &to, a);
                note(|| {
                    let joints = now.models.get(&me).map(|j| j.iter().map(|m| [m[3][0], m[3][1], m[3][2]]).collect::<Vec<_>>());
                    format!("eyes,{:.4},{:?},{joints:?}", n as f64 + f64::from(a), eye(&cam))
                });
                // Each eye places the effects for itself; the panel's HUD
                // goes by the game's own camera.
                let around = from.fx.clone().zip(to.fx.clone()).map(|fx| {
                    let steps = huds.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    sor_render::Around { fx, hud: sor_render::LiveHud { steps, moment: n as f64 + f64::from(a), ws: cam.0 }, cloth: cloth + f64::from(a) }
                });
                let heading = sor_render::Heading { from: table(&from), now: table(&now), cam_from: (from.ws, from.wc), cam_now: cam, was: None, moment: None };
                (heading, around)
            }),
        });
    }

    /// Online: whether the game may be run ahead. The menus and the
    /// player's own screens wait, as in [`Self::live_pad`].
    fn live_online(&self) -> bool {
        self.online.as_ref().is_some_and(|o| o.playing())
            && !self.menus.active(self.ticks)
            && !self.maker.up()
            && !self.browser.active
            && !self.recap.active()
            && !self.travel_menu.active()
            && self.play_test.is_none()
            && !self.coop_menu.as_ref().is_some_and(|c| c.open || c.trial_picking())
    }

    /// The least time between two of these pictures: the frame rate cap,
    /// and what the GPU has left after the game frames.
    fn game_step_gap(&self) -> Duration {
        let cap = match self.display.fps_cap {
            0 => Duration::ZERO,
            c => Duration::from_secs_f64(1.0 / f64::from(c)),
        };
        let by_gpu = match sor_render::gpu_frame_ms() {
            [Some(g), Some(b)] if b > 0.0 => {
                let t = TICK.as_secs_f32() * 1000.0;
                let left = t - g - 0.4;
                if left <= b { TICK } else { Duration::from_secs_f32(b * t / left / 1000.0) }
            }
            _ => Duration::ZERO,
        };
        cap.max(by_gpu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looks 60 times a second for `secs`; says whether there is room then.
    fn run(r: &mut Room, t: &mut Instant, ms: [f32; 2], showing: bool, secs: f32) -> bool {
        for _ in 0..(secs * 60.0) as u32 {
            *t += TICK;
            r.look(ms.map(Some), showing, false, *t);
        }
        r.short.is_none()
    }

    #[test]
    fn a_card_with_no_room_shows_the_games_own_pictures() {
        let (mut r, mut t) = (Room::default(), Instant::now());
        // Room for a picture and the hidden frame, and one slow moment.
        assert!(run(&mut r, &mut t, [4.0, 8.0], true, 5.0));
        assert!(run(&mut r, &mut t, [10.0, 12.0], true, 0.5));
        assert!(run(&mut r, &mut t, [4.0, 8.0], true, 5.0));
        // None for long.
        assert!(!run(&mut r, &mut t, [10.0, 12.0], true, 2.0));
        // The game's own pictures alone: it stays.
        assert!(!run(&mut r, &mut t, [12.0, 12.0], false, 20.0));
        // A lighter place.
        assert!(run(&mut r, &mut t, [5.0, 12.0], false, 2.0));
        // With path tracing the hidden frame is nearly free.
        let mut r = Room::default();
        assert!(!run(&mut r, &mut t, [0.8, 20.0], true, 2.0));
        assert!(run(&mut r, &mut t, [10.0, 20.0], false, 6.0));
        // Off again soon after: it waits longer the next time.
        assert!(!run(&mut r, &mut t, [0.8, 20.0], true, 2.0));
        assert!(!run(&mut r, &mut t, [10.0, 20.0], false, 6.0));
        assert!(run(&mut r, &mut t, [10.0, 20.0], false, 3.0));
    }

    #[test]
    fn fewer_pictures_than_steps_are_noticed() {
        // Every `skip`th step has no picture.
        let few = |skip: u64, cap: u32| {
            let (mut r, mut t) = (Room::default(), Instant::now());
            (0..400u64).any(|n| {
                t += TICK;
                r.few(n, n % skip != 0, true, cap, t)
            })
        };
        assert!(few(6, 0) && few(6, 240));
        assert!(!few(60, 0));
        assert!(!few(2, 30), "a limit under 60");
    }
}
