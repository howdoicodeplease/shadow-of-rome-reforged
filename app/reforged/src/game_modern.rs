//! The game side of the extras (`crate::modern`, F1 > Extras): photo
//! mode, screenshots, what happens in the background, and the settings
//! that act by themselves (screen shake, colour filter). A child module of
//! `game` so it can reach the game's fields; `game.rs` only calls in at a
//! few points (redraw, keys, mouse, focus).

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Instant;

use winit::keyboard::KeyCode;

use super::Game;
use crate::input::{btn, Input};
use crate::modern::{Action, LOOKS, LOOK_VALUES};
use sor_render::access::{self, Mat4};

/// Game units a second the free camera moves at (Shift: 4x).
const MOVE_SPEED: f32 = 260.0;
/// Radians per mouse count.
const LOOK_PER_COUNT: f32 = 0.0022;
/// Radians a second at full stick.
const STICK_TURN: f32 = 1.8;
/// How far the free camera may go from where the game put it.
const MAX_DIST: f32 = 4000.0;

pub(super) struct State {
    pub shake: sor_machine::comfort::Handle,
    /// The window has the keyboard.
    pub focused: bool,
    pub photo: Option<Photo>,
    /// Keys held (photo mode's movement).
    held: HashSet<KeyCode>,
    /// Folder screenshots and photos go to.
    shots: PathBuf,
    /// Background mute last pushed to the mixer.
    muted: bool,
    pics_tx: Sender<Option<gpu::Texture>>,
    pics: Receiver<Option<gpu::Texture>>,
    /// A photo-mode picture is being drawn.
    drawing: bool,
    last: Option<Instant>,
    /// Lifetime stats: the hooks' counts and the kept totals.
    stats: sor_machine::stats::Handle,
    book: crate::achievements::Book,
    book_saved: Option<Instant>,
    pub bench: Option<Bench>,
    /// Chapter checkpoints: when to take one.
    pub watch: ChapterWatch,
    /// A checkpoint to take for this chapter, until this tick.
    ch_due: Option<(u8, u64)>,
    /// A checkpoint is being written.
    ch_writing: Option<Receiver<()>>,
    /// Memory for the next checkpoint, made on another thread.
    ch_room: Option<Receiver<Vec<u8>>>,
    /// The last checkpoint's picture, still to take.
    pub ch_pic: Option<ChapterPic>,
    /// Tick the chapter was last looked at.
    ch_check: u64,
    /// The chapter list was read from the folder.
    ch_listed: bool,
    /// Which difficulties each chapter is open on (`unlocks.ini`).
    unlocks: crate::chapter_unlocks::Unlocks,
}

/// Decides when a chapter checkpoint is due, from the chapter the game is
/// in (`Global.Save_name_id`) and its play time, read while playing.
/// A checkpoint is taken when the chapter changes in continuous play, and
/// at the start of a new game; not when a save is loaded mid-chapter.
#[derive(Debug, Default)]
pub(super) struct ChapterWatch {
    /// Chapter and play time last seen.
    last: Option<(u8, u32)>,
    /// The chapter that has its checkpoint (or that was loaded into).
    done: Option<u8>,
    /// A game was started or loaded since the boot or the title.
    playing: bool,
}

/// Play time (game frames) a new game may have and still count as its start.
const NEW_GAME_FRAMES: u32 = 60 * 60;
/// Largest play-time step between two looks that still counts as the same
/// run (a load jumps further).
const SAME_RUN_FRAMES: u32 = 60 * 120;

impl ChapterWatch {
    /// The game jumped (a snapshot or save was loaded): the next look
    /// decides afresh.
    pub fn jumped(&mut self) {
        self.last = None;
    }

    /// Whether a game is on. The game sets its first area, chapter and play
    /// time already while it boots, so these alone kept a "chapter 1" of the
    /// boot or the title menu (over the real one). Nothing counts until the
    /// game's own task runs (`game`), and the title's menu ends the run. So
    /// does quitting to the title, before its menu is up: the task is over
    /// and the play time (`time`) starts again, with chapter 1 set (its
    /// opening movie unlocked chapter 1 on Normal).
    pub fn on(&mut self, title: bool, game: bool, time: u32) -> bool {
        if title {
            self.playing = false;
            self.jumped();
        } else if game {
            self.playing = true;
        } else if let Some((_, t)) = self.last.as_mut() {
            if time < *t {
                self.playing = false;
                self.jumped();
            } else {
                // Outside the areas in the same run: its time goes on.
                *t = time;
            }
        }
        self.playing
    }

    /// One look while playing; the chapter to checkpoint now, if any.
    pub fn see(&mut self, chapter: u8, time: u32) -> Option<u8> {
        let same_run = self.last.is_some_and(|(_, t)| time >= t && time - t <= SAME_RUN_FRAMES);
        if !same_run {
            self.done = if time < NEW_GAME_FRAMES { None } else { Some(chapter) };
        }
        self.last = Some((chapter, time));
        if self.done == Some(chapter) {
            return None;
        }
        self.done = Some(chapter);
        Some(chapter)
    }
}

/// A chapter checkpoint's picture: taken from what the screen shows once
/// that is no longer black (a chapter begins under a fade or a loading
/// screen), without the game waiting for the graphics card.
pub(super) struct ChapterPic {
    chapter: u8,
    /// The checkpoint's file.
    file: PathBuf,
    /// The next look, and when to stop looking.
    next: u64,
    until: u64,
    step: PicStep,
}

pub(super) enum PicStep {
    /// Nothing asked for.
    Wait,
    /// Copied on the graphics card; read back at this tick.
    Copied(Receiver<sor_render::Readback>, u64),
    /// Being read back.
    Read(Receiver<(u32, u32, Vec<u8>)>),
}

/// Ticks from the checkpoint to the first look. Right after a load the
/// picture on screen can still be the one from before it (the title's map).
const PIC_AFTER: u64 = 120;
/// Ticks between looks for a picture that is not black.
const PIC_EVERY: u64 = 30;
/// How long to look.
const PIC_FOR: u64 = 60 * 60;
/// Ticks between copying a picture on the graphics card and reading it.
const PIC_READ: u64 = 6;

/// Nothing on the picture (RGBA8): under one pixel in fifty is lit. A
/// fade's first dark steps and a lone loading mark count as nothing.
fn black(px: &[u8]) -> bool {
    let lit = px.chunks_exact(4).filter(|p| p[..3].iter().any(|&c| c > 24)).count();
    lit * 50 < px.len() / 4
}

/// A chapter checkpoint's file.
pub(crate) fn chapter_file(dir: &std::path::Path, chapter: u8) -> PathBuf {
    dir.join(format!("chapter{chapter:02}.sorsnap"))
}

/// The chapters with a checkpoint in `dir`, with their names.
pub(crate) fn chapter_list(dir: &std::path::Path) -> Vec<(u8, String)> {
    let mut v: Vec<(u8, String)> = (0..sor_machine::debug::CHAPTER_MSG.len() as u8)
        .filter(|&c| chapter_file(dir, c).exists())
        .map(|c| {
            let name = std::fs::read_to_string(chapter_file(dir, c).with_extension("txt")).unwrap_or_default();
            let name = name.trim();
            let label = if name.is_empty() { format!("Chapter {}", c + 1) } else { format!("{}. {name}", c + 1) };
            (c, label)
        })
        .collect();
    v.sort_by_key(|e| e.0);
    v
}

/// A benchmark run: 30 s of the quick save with no input.
pub(super) struct Bench {
    start: Instant,
    /// Milliseconds between shown frames.
    frames: Vec<f32>,
    last: Option<Instant>,
    /// The game as it was before, put back afterwards.
    restore: Vec<u8>,
    ticks0: u64,
}

/// How long the benchmark runs.
const BENCH_SECS: f32 = 30.0;

/// Average fps and the 1% low (fps of the slowest 1% of frames) from
/// frame times in ms.
pub(crate) fn bench_result(frames: &[f32]) -> Option<(f32, f32)> {
    if frames.len() < 10 {
        return None;
    }
    let total: f32 = frames.iter().sum();
    let avg = frames.len() as f32 * 1000.0 / total.max(1e-3);
    let mut v = frames.to_vec();
    v.sort_by(|a, b| b.total_cmp(a));
    let n = (v.len() / 100).max(1);
    let worst: f32 = v[..n].iter().sum::<f32>() / n as f32;
    Some((avg, 1000.0 / worst.max(1e-3)))
}

pub(super) struct Photo {
    /// The game's camera (eye, forward, right, world up) once known.
    base: Option<access::FreeCamera>,
    /// Offset of the eye from the game's, in the world.
    pos: [f32; 3],
    yaw: f32,
    pitch: f32,
    look: usize,
    hud_hidden: bool,
    /// Mouse counts since the last frame.
    mouse: (f64, f64),
    speed: f32,
    /// The free camera works (the frame could be redrawn).
    free: Option<bool>,
    /// Pad buttons last frame (for presses).
    pad_prev: u16,
    /// Frames since the photo mode opened.
    frames: u32,
    /// Take the picture once this frame is shown.
    shoot: bool,
}

impl State {
    pub fn new(
        machine: Option<&mut sor_machine::Machine>,
        display: &crate::display::Display,
    ) -> State {
        let shake = sor_machine::comfort::Handle::default();
        let stats = sor_machine::stats::Handle::default();
        display.modern.apply(&shake);
        if let Some(m) = machine {
            sor_machine::comfort::install(m, shake.clone());
            sor_machine::subtitles::install(m, sor_machine::subtitles::global().clone());
            sor_machine::stats::install(m, stats.clone());
        }
        let (pics_tx, pics) = channel();
        State {
            shake,
            focused: true,
            photo: None,
            held: HashSet::new(),
            shots: crate::display::game_folder().join("screenshots"),
            muted: false,
            pics_tx,
            pics,
            drawing: false,
            last: None,
            stats,
            book: crate::achievements::Book::load(&std::env::current_dir().unwrap_or_default()),
            book_saved: None,
            bench: None,
            watch: ChapterWatch::default(),
            unlocks: Default::default(),
            ch_due: None,
            ch_writing: None,
            ch_room: None,
            ch_pic: None,
            ch_check: 0,
            ch_listed: false,
        }
    }
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Photo {
    fn new(look: usize, hud_hidden: bool) -> Photo {
        Photo {
            base: None,
            pos: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            look,
            hud_hidden,
            mouse: (0.0, 0.0),
            speed: 1.0,
            free: None,
            pad_prev: 0,
            frames: 0,
            shoot: false,
        }
    }

    fn inverse_move(&self) -> Mat4 {
        match &self.base {
            Some(b) => b.inverse_move(self.pos, self.yaw, self.pitch),
            None => identity(),
        }
    }
}

pub(crate) fn identity() -> Mat4 {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

impl Game {
    /// Called first in every redraw: pushes the extras' settings, runs a
    /// pressed menu button and photo mode. True: the game holds still
    /// this frame (photo mode, or paused in the background).
    pub(super) fn modern_frame(&mut self, now: Instant) -> bool {
        let dt = self
            .modern
            .last
            .map_or(0.0, |t| (now - t).as_secs_f32())
            .min(0.1);
        self.modern.last = Some(now);
        self.display.modern.apply(&self.modern.shake);
        if let Some(a) = self.display.modern.take_action() {
            self.modern_action(a);
        }
        // First start: once a game menu (the title) is up, the settings
        // open on the graphics presets.
        if self.display.modern.first_run && self.ticks > 300 && !self.settings.open && self.online.is_none() && self.menus.active(self.ticks) {
            self.display.modern.first_run = false;
            self.display.modern.save();
            self.open_settings(false, 0);
            self.settings.first_run();
        }
        self.stats_frame(now, dt);
        self.bench_frame(now);
        self.chapters_frame();
        let bg = !self.modern.focused;
        let mute = (bg && self.display.modern.background >= 1) || self.modern.photo.is_some();
        if mute != self.modern.muted {
            self.modern.muted = mute;
            sor_audio::mix::set_background_mute(mute);
        }
        // Hudless mode and the crosshair: only while playing (menus,
        // the settings and photo mode keep their own picture).
        let playing = self.boot.state == sor_machine::RunState::Running
            && !self.settings.open
            && self.modern.photo.is_none()
            && !self.menus.active(self.ticks);
        let x = &self.display.modern;
        if self.modern.photo.is_none() {
            access::set_hide_hud(playing && x.hudless);
        }
        let style = if playing { x.crosshair } else { 0 };
        access::set_crosshair(style, x.crosshair_colour, x.crosshair_size);
        if self.modern.photo.is_some() {
            self.photo_frame(dt);
            return true;
        }
        bg && self.display.modern.background == 2
            && self.boot.state == sor_machine::RunState::Running
    }

    /// Takes the hooks' counts into the lifetime totals, adds play time,
    /// and announces achievements.
    fn stats_frame(&mut self, now: Instant, dt: f32) {
        let c = self.modern.stats.take();
        let running = self.boot.state == sor_machine::RunState::Running && !self.settings.open && self.modern.photo.is_none() && self.modern.focused;
        let hard = c.missions > 0
            && self.boot.machine().and_then(|m| sor_machine::difficulty::current(m)).is_some_and(|l| {
                use sor_machine::difficulty::Level as L;
                matches!(l, L::Nightmare | L::Insane | L::ShadowOfRome)
            });
        let mut got = self.modern.book.add(|t| {
            t.kills += c.kills;
            t.birds += c.birds;
            t.salvos += c.salvos;
            t.damage_taken += c.damage_taken;
            t.damage_dealt += c.damage_dealt;
            t.food += c.food;
            t.missions += c.missions;
            t.game_overs += c.game_overs;
            if hard {
                t.hard_missions += c.missions;
            }
        });
        if running {
            got.extend(self.modern.book.play(dt as f64));
        }
        for a in got {
            println!("reforged: achievement earned: {}", a.name);
            if self.display.modern.popups {
                self.say(format!("Achievement: {} ({})", a.name, a.what));
            }
        }
        if self.modern.book_saved.is_none_or(|t| (now - t).as_secs() >= 20) {
            self.modern.book_saved = Some(now);
            self.modern.book.save();
        }
    }

    fn bench_start(&mut self) {
        let quick = crate::snapshots::quick(&self.snap_dir);
        if !quick.exists() {
            self.say("The benchmark plays your quick save: press F5 in a fight first");
            return;
        }
        let restore = match self.snapshot_bytes() {
            Ok(b) => b,
            Err(e) => {
                self.say(format!("Can't start the benchmark right now: {e}"));
                return;
            }
        };
        if let Err(e) = self.load_snapshot(&quick) {
            self.say(format!("Could not load the quick save: {e}"));
            return;
        }
        self.modern.bench = Some(Bench { start: Instant::now(), frames: Vec::new(), last: None, restore, ticks0: self.ticks });
        self.say("Benchmark: 30 seconds, hands off...");
    }

    fn bench_frame(&mut self, now: Instant) {
        let Some(b) = self.modern.bench.as_mut() else { return };
        // No input reaches the game while it runs (the same run each time).
        self.hold_pad = true;
        if let Some(l) = b.last {
            b.frames.push((now - l).as_secs_f32() * 1000.0);
        }
        b.last = Some(now);
        if (now - b.start).as_secs_f32() < BENCH_SECS {
            return;
        }
        let b = self.modern.bench.take().expect("bench");
        let ticks = self.ticks - b.ticks0;
        let line = match bench_result(&b.frames) {
            Some((avg, low)) => format!("{avg:.0} fps average, {low:.0} fps 1% low ({} frames, {ticks} game ticks)", b.frames.len()),
            None => "too few frames".into(),
        };
        let d = &self.display;
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |x| x.as_secs());
        let entry = format!(
            "{secs}: {line}; preset {}, renderer {}, ray tracing {}, AA {:?}, fps cap {}, vsync {}\n",
            crate::gfx_preset::label(d),
            if d.pc_frame { "pc" } else { "original" },
            d.ray_tracing,
            d.anti_aliasing,
            d.fps_cap,
            d.vsync.name(),
        );
        let path = crate::display::game_folder().join("benchmarks.txt");
        use std::io::Write as _;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = f.write_all(entry.as_bytes());
        }
        println!("reforged: benchmark: {line}");
        self.display.modern.bench_last = line.clone();
        // Back to where the game was.
        let tmp = self.snap_dir.join("benchmark-restore.sorsnap");
        let back = std::fs::write(&tmp, &b.restore).map_err(|e| e.to_string()).and_then(|_| self.load_snapshot(&tmp));
        let _ = std::fs::remove_file(&tmp);
        match back {
            Ok(()) => self.say(format!("Benchmark: {line}")),
            Err(e) => self.say(format!("Benchmark: {line} (could not go back: {e})")),
        }
    }

    fn chapter_dir(&self) -> PathBuf {
        self.snap_dir.join("chapters")
    }

    /// Chapter checkpoints: looks at the chapter twice a second and keeps
    /// a snapshot (out of menus) when a new one begins.
    fn chapters_frame(&mut self) {
        if !self.modern.ch_listed {
            self.modern.ch_listed = true;
            self.modern.unlocks = crate::chapter_unlocks::Unlocks::load(&self.chapter_dir());
            self.chapters_relist();
        }
        if let Some(rx) = &self.modern.ch_writing {
            if rx.try_recv().is_ok() {
                self.modern.ch_writing = None;
                self.chapters_relist();
            }
        }
        self.chapter_pic_frame();
        // The title's More Modes screen: its chapter list, and a pick.
        if let Some(cm) = self.coop_menu.as_mut() {
            if cm.open {
                let e = self.modern.unlocks.entries(&self.display.modern.chapters);
                if cm.chapters != e {
                    cm.chapters = e;
                }
            }
        }
        if let Some((c, level)) = self.coop_menu.as_mut().and_then(|cm| cm.chapter_pick.take()) {
            if let Some(i) = self.display.modern.chapters.iter().position(|e| e.0 == c) {
                self.chapter_play(i, level);
            }
        }
        // (A Boss Rush jumps through the story, the weekly challenge is no
        // part of it: no chapter is reached.)
        let rush = self.coop_menu.as_ref().is_some_and(|c| c.rush.on() || c.weekly.on());
        if !self.display.modern.chapter_save || rush {
            self.modern.ch_due = None;
            return;
        }
        if self.boot.state != sor_machine::RunState::Running || self.ticks < self.modern.ch_check + 30 {
            return;
        }
        self.modern.ch_check = self.ticks;
        // A made arena is no part of the story.
        let playing = !self.settings.open
            && !self.maker.in_place()
            && self.modern.photo.is_none()
            && self.modern.bench.is_none()
            && !self.menus.active(self.ticks);
        let Some(m) = self.boot.machine() else { return };
        let i = sor_machine::debug::info(m);
        let (chapter, area, time) = (i.chapter, i.area, i.game_time as u32);
        let busy = m.pc_save.busy();
        let t = sor_machine::transition::travel(m);
        let game = sor_machine::transition::game_on(m);
        if !self.modern.watch.on(self.menus.title_up(self.ticks), game, time) {
            self.modern.ch_due = None;
            return;
        }
        if !game {
            return;
        }
        if area != 0 && usize::from(chapter) < sor_machine::debug::CHAPTER_MSG.len() {
            if let Some(c) = self.modern.watch.see(chapter, time) {
                self.modern.ch_due = Some((c, self.ticks + 60 * 300));
                let (tx, rx) = channel();
                std::thread::spawn(move || {
                    let _ = tx.send(sor_machine::snap::snapshot_room());
                });
                self.modern.ch_room = Some(rx);
                // Reached in play: open for this difficulty and every
                // easier one.
                if let Some(level) = sor_machine::difficulty::current(m) {
                    let r = crate::chapter_unlocks::rank(level, &self.display.difficulty.custom);
                    if self.modern.unlocks.reach(c, r) {
                        self.modern.unlocks.save(&self.chapter_dir());
                        println!("reforged: chapter {} unlocked up to {}", c + 1, level.name());
                        self.chapters_relist();
                    }
                }
            }
        }
        let Some((c, deadline)) = self.modern.ch_due else { return };
        if !playing {
            return;
        }
        if c != chapter {
            // Moved on before a checkpoint could be taken.
            self.modern.ch_due = None;
            return;
        }
        // Not from the black between areas or a movie: the area itself.
        if !t.in_area || t.covered || t.movie {
            return;
        }
        if busy || self.snap_writing.is_some() || self.modern.ch_writing.is_some() {
            return;
        }
        // Its memory is ready by the next look.
        let room = match self.modern.ch_room.take().map(|rx| (rx.try_recv(), rx)) {
            Some((Ok(room), _)) => room,
            Some((Err(std::sync::mpsc::TryRecvError::Empty), rx)) => {
                self.modern.ch_room = Some(rx);
                return;
            }
            _ => Vec::new(),
        };
        match self.boot.snapshot_into(room) {
            Ok(game) => {
                self.modern.ch_due = None;
                let Some(fe) = self.fe.save_state_later() else { return };
                let name = self.boot.machine().and_then(|m| sor_machine::debug::chapter_name(m, c)).unwrap_or_default();
                let frame = self.boot.frames;
                let dir = self.chapter_dir();
                self.modern.ch_pic = Some(ChapterPic {
                    chapter: c,
                    file: chapter_file(&dir, c),
                    next: self.ticks + PIC_AFTER,
                    until: self.ticks + PIC_FOR,
                    step: PicStep::Wait,
                });
                let (tx, rx) = channel();
                std::thread::spawn(move || {
                    let Ok(fe) = fe.recv() else { return };
                    let path = chapter_file(&dir, c);
                    let _ = std::fs::create_dir_all(&dir);
                    let bytes = crate::snapshots::encode(&game, &fe, frame);
                    match crate::snapshots::write(&path, &bytes) {
                        Ok(()) => {
                            let _ = std::fs::write(path.with_extension("txt"), name.trim());
                            println!("reforged: chapter {} checkpoint kept ({})", c + 1, name.trim());
                        }
                        Err(e) => eprintln!("reforged: chapter checkpoint {}: {e}", path.display()),
                    }
                    let _ = tx.send(());
                });
                self.modern.ch_writing = Some(rx);
            }
            Err(_) if self.ticks >= deadline => self.modern.ch_due = None,
            Err(_) => {}
        }
    }

    /// Takes the last checkpoint's picture, a step at a time.
    fn chapter_pic_frame(&mut self) {
        let Some(mut p) = self.modern.ch_pic.take() else { return };
        if self.ticks >= p.until {
            return println!("reforged: chapter {} checkpoint has no picture (the screen stayed black)", p.chapter + 1);
        }
        let clear = !self.settings.open
            && self.modern.photo.is_none()
            && !self.menus.active(self.ticks)
            && !self.loading_was
            && self.loading_alpha == 0.0
            && !self.travel_menu.showing();
        p.step = match p.step {
            PicStep::Wait if self.ticks >= p.next && clear => match (self.gpu.as_mut(), self.picture.clone()) {
                (Some(gpu), Some(tex)) => {
                    let (tx, rx) = channel();
                    gpu.rt.run(move |r| {
                        let _ = tx.send(r.start_read(&tex));
                    });
                    PicStep::Copied(rx, self.ticks + PIC_READ)
                }
                _ => PicStep::Wait,
            },
            PicStep::Copied(rx, at) if self.ticks >= at => match (rx.try_recv(), self.gpu.as_mut()) {
                (Ok(b), Some(gpu)) => {
                    let (tx, out) = channel();
                    gpu.rt.run(move |r| {
                        // About four samples each way per thumbnail pixel.
                        let step = (b.width() / (crate::save_browser::THUMB_W * 4)).max(1);
                        let _ = tx.send(r.finish_read(b, step));
                    });
                    PicStep::Read(out)
                }
                (Err(std::sync::mpsc::TryRecvError::Empty), _) => PicStep::Copied(rx, at),
                _ => return,
            },
            PicStep::Read(rx) => match rx.try_recv() {
                Ok((w, h, px)) => {
                    if !black(&px) {
                        std::thread::spawn(move || {
                            if let Some(t) = crate::save_browser::Thumb::from_frame(w, h, &px) {
                                crate::save_browser::SaveBrowser::snapshot_thumb(&p.file, &t);
                            }
                        });
                        return;
                    }
                    p.next = self.ticks + PIC_EVERY;
                    PicStep::Wait
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => PicStep::Read(rx),
                Err(_) => return,
            },
            same => same,
        };
        self.modern.ch_pic = Some(p);
    }

    /// The chapter list and each chapter's open difficulties, again.
    fn chapters_relist(&mut self) {
        let list = chapter_list(&self.chapter_dir());
        self.display.modern.chapter_levels = self.modern.unlocks.entries(&list).into_iter().map(|e| e.levels).collect();
        self.display.modern.chapters = list;
    }

    /// Plays a chapter from its checkpoint, on `level` (None: the
    /// checkpoint's own). Only difficulties the chapter is open on.
    fn chapter_play(&mut self, i: usize, level: Option<sor_machine::difficulty::Level>) {
        let Some((c, label)) = self.display.modern.chapters.get(i).cloned() else { return };
        let open = crate::chapter_unlocks::allowed(self.modern.unlocks.best(c));
        if !open.contains(&level) {
            let name = crate::chapter_unlocks::level_label(level);
            return self.say(format!("Chapter {label} is not open on {name} yet: reach it on {name} or harder"));
        }
        let path = chapter_file(&self.chapter_dir(), c);
        match self.load_snapshot(&path) {
            Ok(()) => {
                let custom = self.display.difficulty.custom;
                let dir = self.chapter_dir();
                let mut on = String::new();
                if let Some(m) = self.boot.machine() {
                    // A replay is a new run: its next save takes a new file
                    // instead of the playthrough the checkpoint came from.
                    m.pc_save.file = None;
                    match level {
                        Some(l) => crate::chapter_unlocks::set_level(m, l, &custom),
                        None => {
                            // An old checkpoint: what it holds is what the
                            // chapter was reached on.
                            if let Some(l) = sor_machine::difficulty::current(m) {
                                if self.modern.unlocks.reach(c, crate::chapter_unlocks::rank(l, &custom)) {
                                    self.modern.unlocks.save(&dir);
                                }
                            }
                        }
                    }
                    if let Some(l) = sor_machine::difficulty::current(m) {
                        on = format!(" on {}", l.name());
                    }
                }
                if let Some(cm) = self.coop_menu.as_mut() {
                    cm.close_for_chapter();
                }
                self.chapters_relist();
                self.say(format!("Playing chapter {label}{on}. Its next save goes to a new save file"));
            }
            Err(e) => self.say(format!("Could not start the chapter: {e}")),
        }
    }

    fn modern_action(&mut self, a: Action) {
        match a {
            Action::Photo => {
                if self.settings.open {
                    let fx = self.settings.close_now();
                    self.apply_settings(fx);
                }
                self.photo_open();
            }
            Action::OpenShots => {
                let _ = std::fs::create_dir_all(&self.modern.shots);
                let _ = crate::settings_menu::open_folder(&self.modern.shots);
            }
            Action::VrRecenter => {
                if let Some(v) = self.vr.as_ref() {
                    v.recenter();
                    let line = v.line();
                    self.say(&format!("VR: view recentred ({line})"));
                } else {
                    self.say("VR is not running (turn it on in F1 > Extras and restart)");
                }
            }
            Action::Benchmark => {
                if self.settings.open {
                    let fx = self.settings.close_now();
                    self.apply_settings(fx);
                }
                self.bench_start();
            }
            Action::Chapter(i, level) => {
                if self.settings.open {
                    let fx = self.settings.close_now();
                    self.apply_settings(fx);
                }
                self.chapter_play(i, level);
            }
            Action::Stats => self.say("Coming in a later update"),
        }
    }

    /// Focus gained or lost.
    pub(super) fn modern_focus(&mut self, focused: bool) {
        // The settings test keeps playing whatever window has the focus
        // (its own steps switch "pause in the background").
        self.modern.focused = focused || self.settings_test.is_some() || self.play_test.is_some();
        if !focused {
            self.modern.held.clear();
        }
    }

    /// Mouse motion; true when photo mode took it.
    pub(super) fn modern_mouse(&mut self, dx: f64, dy: f64) -> bool {
        match self.modern.photo.as_mut() {
            Some(p) => {
                p.mouse.0 += dx;
                p.mouse.1 += dy;
                true
            }
            None => false,
        }
    }

    /// A key; true when the extras took it.
    pub(super) fn modern_key(&mut self, code: KeyCode, pressed: bool, repeat: bool) -> bool {
        if self.modern.photo.is_some() {
            if pressed {
                self.modern.held.insert(code);
            } else {
                self.modern.held.remove(&code);
            }
            if !pressed || repeat {
                return true;
            }
            let p = self.modern.photo.as_mut().expect("photo");
            match code {
                KeyCode::Escape | KeyCode::KeyP => self.photo_close(),
                KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::PrintScreen | KeyCode::Space => {
                    p.shoot = true
                }
                KeyCode::KeyH => {
                    p.hud_hidden = !p.hud_hidden;
                    access::set_hide_hud(p.hud_hidden);
                }
                KeyCode::KeyR => {
                    p.pos = [0.0; 3];
                    p.yaw = 0.0;
                    p.pitch = 0.0;
                }
                KeyCode::Digit1
                | KeyCode::Digit2
                | KeyCode::Digit3
                | KeyCode::Digit4
                | KeyCode::Digit5 => {
                    let i = match code {
                        KeyCode::Digit1 => 0,
                        KeyCode::Digit2 => 1,
                        KeyCode::Digit3 => 2,
                        KeyCode::Digit4 => 3,
                        _ => 4,
                    };
                    p.look = i;
                    access::set_photo_look(LOOK_VALUES[i]);
                    let name = LOOKS[i];
                    self.say(format!("Look: {name}"));
                }
                _ => {}
            }
            return true;
        }
        if !pressed || repeat {
            return false;
        }
        match code {
            KeyCode::PrintScreen if self.display.modern.screenshot_key => {
                self.screenshot("screenshot");
                true
            }
            KeyCode::KeyP
                if !self.controls.is_bound(Input::Key(KeyCode::KeyP))
                    && !self.menus.active(self.ticks) =>
            {
                self.photo_open();
                true
            }
            _ => false,
        }
    }

    fn photo_open(&mut self) {
        if self.boot.state != sor_machine::RunState::Running || self.gpu.is_none() {
            return;
        }
        let m = &self.display.modern;
        let p = Photo::new(m.photo_look as usize, m.photo_hud_hidden);
        access::clear_camera();
        access::set_photo_camera(Some(identity()));
        access::set_photo_look(LOOK_VALUES[p.look.min(4)]);
        access::set_hide_hud(p.hud_hidden);
        self.modern.photo = Some(p);
        self.modern.held.clear();
        self.set_capture(true);
        self.say("Photo mode: mouse / right stick look, WASD / left stick move, Q E up down, Shift fast, 1-5 looks, H HUD, Enter photo, Esc back");
    }

    fn photo_close(&mut self) {
        self.modern.photo = None;
        access::set_photo_camera(None);
        access::clear_camera();
        access::set_hide_hud(false);
        access::set_photo_look(LOOK_VALUES[0]);
        self.modern.held.clear();
        self.hold_pad = true;
        // Draw the game's own camera again.
        self.photo_redraw();
    }

    /// Asks the render thread for the frozen frame again, drawn from the
    /// photo camera.
    fn photo_redraw(&mut self) {
        let Some(gpu) = self.gpu.as_mut() else { return };
        if self.modern.drawing || gpu.rt.pending() > 0 {
            return;
        }
        let tx = self.modern.pics_tx.clone();
        self.modern.drawing = true;
        gpu.rt.run(move |r| {
            let _ = tx.send(r.replay(1.0));
        });
    }

    fn photo_frame(&mut self, dt: f32) {
        // Pictures drawn.
        while let Ok(p) = self.modern.pics.try_recv() {
            self.modern.drawing = false;
            let ok = p.is_some();
            if let Some(t) = p {
                self.picture = Some(t);
            }
            let mut warn = false;
            let shoot = match self.modern.photo.as_mut() {
                Some(ph) => {
                    if ph.free.is_none() {
                        ph.free = Some(ok);
                        warn = !ok;
                    }
                    std::mem::take(&mut ph.shoot)
                }
                None => false,
            };
            if warn {
                self.say("This scene cannot be redrawn: the picture stays as the game drew it (a free camera needs F1 > Display > 3D renderer: PC)");
            }
            if shoot {
                self.screenshot("photo");
                for a in self.modern.book.add(|t| t.photos += 1) {
                    if self.display.modern.popups {
                        self.say(format!("Achievement: {} ({})", a.name, a.what));
                    }
                }
            }
        }
        let Some(p) = self.modern.photo.as_mut() else {
            return;
        };
        p.frames += 1;
        if p.base.is_none() {
            p.base = access::frozen_camera().and_then(|w| access::FreeCamera::from_screen(&w));
        }
        // Controller.
        self.gamepads.poll();
        let pad = self.gamepads.state().unwrap_or_default();
        let pressed = pad.buttons & !p.pad_prev;
        p.pad_prev = pad.buttons;
        let held = &self.modern.held;
        let k = |c: KeyCode| held.contains(&c) as i32 as f32;
        let fast = if held.contains(&KeyCode::ShiftLeft)
            || held.contains(&KeyCode::ShiftRight)
            || pad.buttons & btn::R1 != 0
        {
            4.0
        } else {
            1.0
        };
        let slow = if held.contains(&KeyCode::ControlLeft) || pad.buttons & btn::L1 != 0 {
            0.25
        } else {
            1.0
        };
        // Look.
        let (mx, my) = std::mem::take(&mut p.mouse);
        p.yaw -= mx as f32 * LOOK_PER_COUNT + pad.right.0 * STICK_TURN * dt;
        p.pitch -= my as f32 * LOOK_PER_COUNT + pad.right.1 * STICK_TURN * dt;
        p.pitch = p.pitch.clamp(-1.45, 1.45);
        // Move, in the camera's frame.
        if let Some(b) = p.base {
            let (fwd, rgt) = b.axes(p.yaw, p.pitch);
            let up = b.up;
            let along = k(KeyCode::KeyW) - k(KeyCode::KeyS) - pad.left.1;
            let side = k(KeyCode::KeyD) - k(KeyCode::KeyA) + pad.left.0;
            let rise = k(KeyCode::KeyE) - k(KeyCode::KeyQ)
                + (pad.buttons & btn::R2 != 0) as i32 as f32
                - (pad.buttons & btn::L2 != 0) as i32 as f32;
            let v = MOVE_SPEED * fast * slow * p.speed * dt;
            let d = add(
                add(scale(fwd, along * v), scale(rgt, side * v)),
                scale(up, rise * v),
            );
            let n = add(p.pos, d);
            if dot(n, n).sqrt() <= MAX_DIST {
                p.pos = n;
            }
        }
        if pressed & btn::CROSS != 0 {
            p.shoot = true;
        }
        if pressed & btn::TRIANGLE != 0 {
            p.hud_hidden = !p.hud_hidden;
            access::set_hide_hud(p.hud_hidden);
        }
        if pressed & btn::SQUARE != 0 {
            p.look = (p.look + 1) % LOOKS.len();
            access::set_photo_look(LOOK_VALUES[p.look]);
        }
        let close = pressed & (btn::CIRCLE | btn::START) != 0;
        access::set_photo_camera(Some(p.inverse_move()));
        if close {
            self.photo_close();
            return;
        }
        self.photo_redraw();
    }

    /// Saves the shown picture as `<kind>-<time>.png` in the screenshots
    /// folder (on the render thread's answer; quick).
    pub(super) fn screenshot(&mut self, kind: &str) {
        let (Some(gpu), Some(tex)) = (self.gpu.as_mut(), self.picture.clone()) else {
            return;
        };
        let Some((w, h, px)) = gpu.rt.call(move |r| r.read_rgba(&tex)) else {
            self.say("No picture to save yet");
            return;
        };
        let dir = self.modern.shots.clone();
        let _ = std::fs::create_dir_all(&dir);
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let mut name = format!("{kind}-{secs}.png");
        let mut n = 2;
        while dir.join(&name).exists() {
            name = format!("{kind}-{secs}-{n}.png");
            n += 1;
        }
        let path = dir.join(&name);
        match crate::bugreport::write_png(&path, w, h, &px) {
            Ok(()) => self.say(format!("Saved screenshots\\{name}")),
            Err(e) => self.say(format!("Could not save the picture: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tx(m: &Mat4, v: [f32; 3]) -> [f32; 3] {
        let r: [f32; 4] =
            std::array::from_fn(|i| m[0][i] * v[0] + m[1][i] * v[1] + m[2][i] * v[2] + m[3][i]);
        [r[0] / r[3], r[1] / r[3], r[2] / r[3]]
    }

    fn cam() -> access::FreeCamera {
        access::FreeCamera {
            eye: [1.0, 2.0, 3.0],
            forward: [0.0, 0.0, 1.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, -1.0, 0.0],
        }
    }

    #[test]
    fn no_move_is_identity() {
        let m = cam().inverse_move([0.0; 3], 0.0, 0.0);
        let v = tx(&m, [5.0, 6.0, 7.0]);
        assert!(
            (v[0] - 5.0).abs() < 1e-4 && (v[1] - 6.0).abs() < 1e-4 && (v[2] - 7.0).abs() < 1e-4
        );
    }

    #[test]
    fn moved_eye_lands_on_the_old_eye() {
        let c = cam();
        let m = c.inverse_move([10.0, 0.0, 5.0], 0.7, 0.2);
        let e = tx(&m, [11.0, 2.0, 8.0]);
        assert!(
            (e[0] - 1.0).abs() < 1e-4 && (e[1] - 2.0).abs() < 1e-4 && (e[2] - 3.0).abs() < 1e-4,
            "{e:?}"
        );
    }

    #[test]
    fn axes_pick_the_up_side() {
        let ws: Mat4 = [
            [100.0, 0.0, 0.0, 0.0],
            [0.0, 100.0, 0.0, 0.0],
            [320.0, 240.0, 1.0, 1.0],
            [3200.0, 2400.0, 10.0, 10.0],
        ];
        let c = access::FreeCamera::from_screen(&ws).unwrap();
        assert_eq!(c.up, [0.0, -1.0, 0.0]);
        assert!((c.forward[2] - 1.0).abs() < 1e-5 && (c.right[0] - 1.0).abs() < 1e-5);
    }
}

#[cfg(test)]
mod bench_tests {
    #[test]
    fn average_and_low() {
        let mut f = vec![10.0f32; 99];
        f.push(50.0);
        let (avg, low) = super::bench_result(&f).unwrap();
        assert!((avg - 100.0 / 1.04).abs() < 0.5, "{avg}");
        assert!((low - 20.0).abs() < 0.01, "{low}");
    }
}

#[cfg(test)]
mod chapter_tests {
    use super::ChapterWatch;

    #[test]
    fn a_black_picture_is_told_from_a_dark_one() {
        let dark = |lit: usize| (0..1000).flat_map(|i| if i < lit { [40, 20, 8, 255] } else { [3, 3, 3, 255] }).collect::<Vec<u8>>();
        assert!(super::black(&dark(0)));
        assert!(super::black(&dark(19)));
        assert!(!super::black(&dark(20)));
    }

    #[test]
    fn no_checkpoint_before_a_game_is_played() {
        let mut w = ChapterWatch::default();
        // Boot (area and chapter 1 are set already), then the title menu
        // and its difficulty screen.
        assert!(!w.on(false, false, 45));
        assert!(!w.on(true, false, 75));
        assert!(!w.on(false, false, 107));
        // New Game: its loading, the opening movie, the first area.
        assert!(w.on(false, true, 24));
        assert_eq!(w.see(0, 24), Some(0));
        assert!(w.on(false, true, 3_470));
        assert_eq!(w.see(0, 3_470), None);
        // Something long outside the game's task: still the same run.
        assert!(w.on(false, false, 3_500));
        assert!(w.on(false, false, 10_000));
        assert!(w.on(false, true, 16_000));
        assert_eq!(w.see(1, 16_000), Some(1));
        // Quit to the title: chapter 1 is set before its menu is up.
        assert!(!w.on(false, false, 20));
        assert!(!w.on(false, false, 50));
        assert!(!w.on(true, false, 80));
        // A new game: chapter 1 again.
        assert!(w.on(false, true, 24));
        assert_eq!(w.see(0, 24), Some(0));
        // A save picked at the title, mid-chapter: none.
        assert!(!w.on(true, false, 60));
        assert!(w.on(false, true, 90_000));
        assert_eq!(w.see(4, 90_000), None);
    }

    #[test]
    fn checkpoints_on_new_game_and_chapter_change_only() {
        let mut w = ChapterWatch::default();
        // New game: chapter 0 at its start.
        assert_eq!(w.see(0, 30), Some(0));
        assert_eq!(w.see(0, 60), None);
        // Next chapter in the same run.
        assert_eq!(w.see(1, 400), Some(1));
        assert_eq!(w.see(1, 430), None);
        // A save loaded mid-chapter: no checkpoint for it...
        w.jumped();
        assert_eq!(w.see(5, 90_000), None);
        assert_eq!(w.see(5, 90_030), None);
        // ...but the next chapter gets one.
        assert_eq!(w.see(6, 90_200), Some(6));
        // A load noticed only by the play-time jump.
        assert_eq!(w.see(9, 200_000), None);
        assert_eq!(w.see(3, 9_000), None);
    }
}
