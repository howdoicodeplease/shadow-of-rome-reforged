//! Arena Maker (title > More Modes): make an arena, try it at once, keep
//! it as a file, play files other people made.
//!
//! Two screens of its own, 16:9, for mouse and controller alike:
//!
//! * the list: every `arenas\*.arena` beside the settings files, to play
//!   (alone or together), edit, copy or delete, and the places to start a
//!   new one in;
//! * the editor: the place seen from above (`sor_machine::arena_ground`),
//!   what it can hold on the left, what is chosen on the right, the waves
//!   below. The game runs underneath, in the place itself, with the wave
//!   being edited standing about: "Look around" walks the player among
//!   them, "Try it" fights the arena and comes back.
//!
//! The controller moves a pointer (left stick, or the D-pad from one thing
//! to the next), so everything the mouse can do it can do too.
//!
//! The fight itself is the game side's work: `sor_machine::arena_maker`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use sor_machine::arena_catalog::{self as cat, Tables};
use sor_machine::arena_file::{self as file, Arena, Fighter, Item, Side, Sky, Spot, Wave, What, When, Win};
use sor_machine::arena_ground::{self, Ground};
use sor_machine::arena_maker::{self as maker, Loaded, MakerHandle, Phase, PLACES};
use sor_machine::Machine;
use sor_platform::pad::PadInput;

use crate::coop_menu::{shadowed, CoopMenu, DevIn, DIM, GOLD, LIT, NOTE, OFF};
use crate::input::btn;
use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

/// Canvases the screens are drawn on, each repainted only when it changes:
/// top bar (or a whole screen), left, right, waves, map.
pub const LAYERS: usize = 6;
const TOP: usize = 0;
const LEFT: usize = 1;
const RIGHT: usize = 2;
const WAVES: usize = 3;
const MAP: usize = 4;
/// The controller's pointer.
const POINT: usize = 5;

// Sizes at 1080 lines.
const TOP_H: f32 = 84.0;
const SIDE_L: f32 = 340.0;
const SIDE_R: f32 = 380.0;
const WAVE_H: f32 = 104.0;
const ROW: f32 = 40.0;

const PANEL: Rgba = [0.05, 0.037, 0.024, 0.96];
const BOX: Rgba = [0.12, 0.09, 0.06, 0.9];
const HOVER: Rgba = [0.30, 0.22, 0.11, 0.95];
const ON: Rgba = [0.42, 0.30, 0.12, 0.98];
const RED: Rgba = rgb(0xc8402c, 1.0);
const BLUE: Rgba = rgb(0x4a8fd0, 1.0);
const PURPLE: Rgba = rgb(0xa060c0, 1.0);

/// Held this long, Select goes back to the map.
const HOLD: Duration = Duration::from_millis(500);
/// The won card of a try-out stays this long.
const WON_TICKS: u32 = 240;
const UNDO: usize = 100;

const LIVES: [u16; 10] = [25, 50, 75, 100, 125, 150, 200, 300, 500, 1000];
const SURVIVE: [u16; 10] = [30, 60, 90, 120, 180, 240, 300, 450, 600, 900];
const AFTER: [u16; 9] = [5, 10, 15, 20, 30, 45, 60, 90, 120];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Screen {
    #[default]
    Closed,
    List,
    /// Where to make a new one.
    Places,
    /// The place is loading.
    Loading,
    Edit,
    /// Walking among the standing figures.
    Look,
    /// A try-out from the editor.
    Try,
    /// Playing an arena from the list.
    Play,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Tab {
    Fighters,
    Weapons,
    Things,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Sel {
    Fighter(usize),
    Item(usize),
    Start,
}

/// What a click on the map puts there.
#[derive(Debug, Clone, PartialEq)]
enum Brush {
    Fighter(Fighter),
    What(What),
    Start,
}

/// A line of the right-hand panel whose value steps left and right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Prop {
    Look,
    Right,
    Left,
    Armour(u8),
    Side,
    Life,
    Champion,
    Turn,
    Content,
    Refill,
    Sky,
    Win,
    Seconds,
    When,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Act {
    None,
    // The list.
    Pick(usize),
    New,
    Play,
    Together,
    Online,
    Open,
    Copy,
    Delete,
    Folder,
    Close,
    Place(usize),
    // The editor.
    Tab(Tab),
    Brush(usize),
    Wave(usize),
    AddWave,
    CopyWave,
    DropWave,
    Step(Prop),
    CopySel,
    DropSel,
    Name,
    Author,
    Done,
    Try,
    LookAt,
    Undo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Button,
    /// The one to press.
    Main,
    /// `< value >`
    Row,
    /// A list line: name left, value right.
    Line,
    /// Words only.
    Text,
    Head,
}

/// One thing on a screen, in 1080-line units.
#[derive(Debug, Clone)]
struct W {
    r: [f32; 4],
    act: Act,
    kind: Kind,
    name: String,
    value: String,
    on: bool,
    layer: usize,
}

impl W {
    fn new(layer: usize, r: [f32; 4], kind: Kind, act: Act, name: impl Into<String>) -> W {
        W { r, act, kind, name: name.into(), value: String::new(), on: false, layer }
    }
    fn value(mut self, v: impl Into<String>) -> W {
        self.value = v.into();
        self
    }
    fn on(mut self, on: bool) -> W {
        self.on = on;
        self
    }
    fn has(&self, p: (f32, f32)) -> bool {
        p.0 >= self.r[0] && p.1 >= self.r[1] && p.0 < self.r[0] + self.r[2] && p.1 < self.r[1] + self.r[3]
    }
}

#[derive(Debug, Clone)]
struct Saved {
    path: PathBuf,
    arena: Result<Arena, String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    /// Moving what is chosen: pointer minus its spot, map units.
    Move([f32; 2]),
    /// Turning it by its handle.
    Turn,
    /// Moving the map: where the pointer was.
    Pan((f32, f32)),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct MapView {
    /// World x, z in the middle of the map.
    mid: [f32; 2],
    /// Pixels (1080-line units) a game unit.
    zoom: f32,
    /// The place is taller than wide: shown lying down.
    lying: bool,
}

pub struct Editor {
    fonts: Fonts,
    dir: PathBuf,
    screen: Screen,
    list: Vec<Saved>,
    pick: usize,
    scroll: usize,
    sure: bool,
    arena: Arena,
    path: Option<PathBuf>,
    undo: Vec<Arena>,
    wave: usize,
    tab: Tab,
    palette: Vec<(Brush, String)>,
    pal_scroll: usize,
    brush: Option<usize>,
    sel: Option<Sel>,
    drag: Option<Drag>,
    view: MapView,
    ground: Arc<Ground>,
    /// Where the players walk in, and what of the ground they can get to.
    door: [f32; 2],
    joined: (Option<[f32; 2]>, Vec<bool>),
    tables: Option<Arc<Tables>>,
    loaded: Loaded,
    /// The game has not been given the newest arena yet.
    stale: bool,
    since_sent: u32,
    typing: Option<(Act, String)>,
    note: Option<(String, u32)>,
    /// Window size, and the pointer in 1080-line units.
    size: (u32, u32),
    pointer: (f32, f32),
    /// The controller moved the pointer last: it is drawn.
    by_pad: bool,
    pressed: Vec<(Click, bool)>,
    wheel: f32,
    keys: Vec<Key>,
    prev: u16,
    hold: Option<Instant>,
    ticks: u32,
    won: u32,
    status: (Phase, u32, u32, Option<u32>, u32),
    /// Asked of the co-op menu: start with the assign screen.
    waiting_assign: bool,
    seated: bool,
    /// The arena picked for an online game.
    pub for_online: Option<Arena>,
    online: bool,
    painted: [u64; LAYERS],
    pub shown: [bool; LAYERS],
    /// On the way from the title to the place: the game's old title shows
    /// under this for a moment, so a dark page with the name covers it.
    pub cover: bool,
    /// Left the title, not there yet.
    pub way: bool,
    /// The place is up.
    pub there: bool,
    /// The place is being played: not Game Over, a load or the title.
    pub playing: bool,
    base: Option<(u64, Canvas)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    Undo,
    Drop,
    Copy,
    TurnLeft,
    TurnRight,
    Back,
    Flip,
    Nudge(i8, i8),
}

/// What the title side has to do after a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Took {
    /// The game gets the input.
    Nothing,
    /// The editor had it.
    All,
}

impl Editor {
    pub fn new(dir: PathBuf) -> Editor {
        Editor {
            fonts: Fonts::new(),
            dir,
            screen: Screen::Closed,
            list: Vec::new(),
            pick: 0,
            scroll: 0,
            sure: false,
            arena: Arena::default(),
            path: None,
            undo: Vec::new(),
            wave: 0,
            tab: Tab::Fighters,
            palette: Vec::new(),
            pal_scroll: 0,
            brush: None,
            sel: None,
            drag: None,
            view: MapView { mid: [0.0; 2], zoom: 0.25, lying: false },
            ground: Arc::default(),
            door: [0.0; 2],
            joined: (None, Vec::new()),
            tables: None,
            loaded: Loaded::default(),
            stale: false,
            since_sent: 0,
            typing: None,
            note: None,
            size: (1920, 1080),
            pointer: (960.0, 540.0),
            by_pad: false,
            pressed: Vec::new(),
            wheel: 0.0,
            keys: Vec::new(),
            prev: 0,
            hold: None,
            ticks: 0,
            won: 0,
            status: Default::default(),
            waiting_assign: false,
            seated: false,
            for_online: None,
            online: false,
            painted: [0; LAYERS],
            shown: [false; LAYERS],
            cover: false,
            playing: true,
            way: false,
            there: true,
            base: None,
        }
    }

    /// A screen with a pointer is up: the game gets no keys, no mouse.
    pub fn up(&self) -> bool {
        matches!(self.screen, Screen::List | Screen::Places | Screen::Edit) && !self.waiting_assign
    }

    /// The place is up with an arena being made in it or tried.
    pub fn in_place(&self) -> bool {
        matches!(self.screen, Screen::Loading | Screen::Edit | Screen::Look | Screen::Try | Screen::Play)
    }

    /// The weather of the arena being played or made (the editor's map
    /// hides the sky anyway).
    pub fn sky(&self) -> Sky {
        self.arena.sky
    }

    pub fn loading(&self) -> bool {
        self.screen == Screen::Loading
    }

    /// Walking about in the place, by the player's own hands.
    pub fn walking(&self) -> bool {
        matches!(self.screen, Screen::Look | Screen::Try)
    }

    /// The controller moved the pointer last.
    pub fn by_pad(&self) -> bool {
        self.by_pad
    }

    /// The play test: clicks what begins with `what`, or "at X Z" on the
    /// map. False: not there (yet).
    pub fn test_click(&mut self, what: &str) -> bool {
        if !self.up() || !self.pressed.is_empty() {
            return false;
        }
        let map = what.strip_prefix("at ").and_then(|p| p.split_once(' ')).and_then(|(x, z)| Some((x.parse().ok()?, z.trim().parse().ok()?)));
        self.pointer = match map {
            Some((x, z)) if self.screen == Screen::Edit => self.to_screen(x, z),
            Some(_) => return false,
            None => {
                let ws = self.layout();
                let Some(w) = ws.iter().find(|w| w.act != Act::None && w.name.starts_with(what)) else { return false };
                (w.r[0] + w.r[2] * 0.8, w.r[1] + w.r[3] * 0.5)
            }
        };
        self.pressed.extend([(Click::Left, true), (Click::Left, false)]);
        true
    }

    /// The title could not be kept: the game's own way out is left.
    pub fn no_way_back(&mut self) {
        self.screen = Screen::Look;
        self.say("Saved. Pause and quit to go back to the title.");
    }

    fn say(&mut self, s: impl Into<String>) {
        self.note = Some((s.into(), 240));
    }

    // --- Input from the window ------------------------------------------

    fn unit(&self) -> f32 {
        self.size.1.max(1) as f32 / 1080.0
    }

    /// The window's width in 1080-line units.
    fn width(&self) -> f32 {
        self.size.0 as f32 / self.unit()
    }

    pub fn pointer(&mut self, x: f32, y: f32) {
        let s = self.unit();
        self.pointer = (x / s, y / s);
        self.by_pad = false;
    }

    pub fn mouse(&mut self, b: winit::event::MouseButton, down: bool) {
        let c = match b {
            winit::event::MouseButton::Left => Click::Left,
            winit::event::MouseButton::Right => Click::Right,
            winit::event::MouseButton::Middle => Click::Middle,
            _ => return,
        };
        self.by_pad = false;
        self.pressed.push((c, down));
    }

    pub fn wheel(&mut self, y: f32) {
        self.wheel += y;
    }

    /// A key while a screen is up. All of them are the editor's.
    pub fn key(&mut self, code: winit::keyboard::KeyCode, typed: Option<&str>, ctrl: bool, repeat: bool) {
        use winit::keyboard::KeyCode as K;
        if let Some((what, t)) = self.typing.as_mut() {
            match code {
                K::Enter | K::NumpadEnter if !repeat => self.end_typing(true),
                K::Escape if !repeat => self.end_typing(false),
                K::Backspace => drop(t.pop()),
                _ if !ctrl => {
                    let _ = what;
                    for ch in typed.unwrap_or("").chars() {
                        if (ch.is_ascii_graphic() || ch == ' ') && t.chars().count() < file::MAX_NAME {
                            t.push(ch);
                        }
                    }
                }
                _ => {}
            }
            return;
        }
        let k = match code {
            K::KeyZ if ctrl => Key::Undo,
            K::KeyD if ctrl => Key::Copy,
            K::Delete | K::Backspace => Key::Drop,
            K::KeyQ => Key::TurnLeft,
            K::KeyE => Key::TurnRight,
            K::Escape if !repeat => Key::Back,
            K::Tab if !repeat => Key::Flip,
            K::ArrowUp => Key::Nudge(0, -1),
            K::ArrowDown => Key::Nudge(0, 1),
            K::ArrowLeft => Key::Nudge(-1, 0),
            K::ArrowRight => Key::Nudge(1, 0),
            _ => return,
        };
        self.keys.push(k);
    }

    /// Tab while walking about or trying: back to the map. True: it was
    /// the editor's.
    pub fn play_key(&mut self, code: winit::keyboard::KeyCode, repeat: bool) -> bool {
        if code == winit::keyboard::KeyCode::Tab && matches!(self.screen, Screen::Look | Screen::Try) {
            if !repeat {
                self.keys.push(Key::Flip);
            }
            return true;
        }
        false
    }

    /// An arena file dropped on the window: kept with the others.
    pub fn dropped(&mut self, p: &Path) -> Option<String> {
        if p.extension().is_none_or(|e| !e.eq_ignore_ascii_case(file::EXT)) {
            return None;
        }
        let r = read(p).and_then(|a| {
            let to = self.free_path(&a.name, None);
            write(&to, &a).map(|()| (a.name, to)).map_err(|e| e.to_string())
        });
        Some(match r {
            Ok((name, to)) => {
                self.refresh(Some(&to));
                format!("Arena \"{name}\" added: More Modes > Arena Maker")
            }
            Err(e) => format!("That arena could not be read: {e}"),
        })
    }

    // --- Files ------------------------------------------------------------

    fn refresh(&mut self, on: Option<&Path>) {
        let mut v: Vec<PathBuf> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(file::EXT)))
            .collect();
        v.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
        v.truncate(1000);
        let keep = on.map(Path::to_path_buf).or_else(|| self.list.get(self.pick).map(|s| s.path.clone()));
        self.list = v.into_iter().map(|path| Saved { arena: read(&path), path }).collect();
        self.pick = keep.and_then(|k| self.list.iter().position(|s| s.path == k)).unwrap_or(self.pick.min(self.list.len().saturating_sub(1)));
        self.sure = false;
    }

    /// A file for an arena called `name` that no other arena has (`own`:
    /// the one it has now).
    fn free_path(&self, name: &str, own: Option<&Path>) -> PathBuf {
        let stem = file::file_stem(name);
        for n in 1.. {
            let s = if n == 1 { stem.clone() } else { format!("{stem} {n}") };
            let p = self.dir.join(format!("{s}.{}", file::EXT));
            if own == Some(p.as_path()) || !p.exists() {
                return p;
            }
        }
        unreachable!("a free number")
    }

    /// Keeps the arena being edited (an empty one is not worth a file).
    fn save(&mut self) {
        if self.path.is_none() && self.arena.fighters() == 0 && self.arena.items.is_empty() {
            return;
        }
        let to = self.free_path(&self.arena.name, self.path.as_deref());
        match write(&to, &self.arena) {
            Ok(()) => {
                if let Some(old) = self.path.take().filter(|o| *o != to) {
                    // Renamed: its own old file goes.
                    if let Err(e) = std::fs::remove_file(&old) {
                        eprintln!("reforged: {}: {e}", old.display());
                    }
                }
                println!("reforged: arena saved: {}", to.display());
                self.path = Some(to);
            }
            Err(e) => self.say(format!("Could not save: {e}")),
        }
    }

    // --- Making -------------------------------------------------------------

    /// About to change the arena: the way back is kept.
    fn change(&mut self) {
        if self.undo.last() != Some(&self.arena) {
            self.undo.push(self.arena.clone());
            if self.undo.len() > UNDO {
                self.undo.remove(0);
            }
        }
        self.stale = true;
    }

    fn undo(&mut self) {
        while let Some(a) = self.undo.pop() {
            if a != self.arena {
                self.arena = a;
                self.wave = self.wave.min(self.arena.waves.len() - 1);
                self.sel = None;
                self.stale = true;
                return;
            }
        }
        self.say("Nothing to undo");
    }

    fn spot_of(&self, s: Sel) -> Option<Spot> {
        match s {
            Sel::Fighter(i) => self.arena.waves.get(self.wave)?.fighters.get(i).map(|f| f.spot),
            Sel::Item(i) => self.arena.items.get(i).map(|x| x.spot),
            Sel::Start => self.arena.start,
        }
    }

    fn spot_mut(&mut self, s: Sel) -> Option<&mut Spot> {
        match s {
            Sel::Fighter(i) => self.arena.waves.get_mut(self.wave)?.fighters.get_mut(i).map(|f| &mut f.spot),
            Sel::Item(i) => self.arena.items.get_mut(i).map(|x| &mut x.spot),
            Sel::Start => self.arena.start.as_mut(),
        }
    }

    /// Puts the brush (or a copy of something) at a point of the map.
    fn put(&mut self, b: Brush, x: f32, z: f32) {
        let Some(at) = self.ground.near(x, z, 60.0) else { return self.say("Nobody can stand there") };
        if matches!(b, Brush::Fighter(_)) && !self.reached(at) {
            self.say("Closed off from the players: good for a bow, but a blade will never get out");
        }
        // Facing the players.
        let turn = self.facing(at);
        self.change();
        match b {
            Brush::Fighter(mut f) => {
                let w = &mut self.arena.waves[self.wave];
                if w.fighters.len() >= file::MAX_FIGHTERS {
                    self.undo.pop();
                    return self.say(format!("A wave holds {} fighters", file::MAX_FIGHTERS));
                }
                f.spot = Spot { at, turn };
                w.fighters.push(f);
                self.sel = Some(Sel::Fighter(w.fighters.len() - 1));
            }
            Brush::What(what) => {
                if self.arena.items.len() >= file::MAX_ITEMS {
                    self.undo.pop();
                    return self.say(format!("An arena holds {} things", file::MAX_ITEMS));
                }
                self.arena.items.push(Item { what, spot: Spot { at, turn: 0 }, refill: false });
                self.sel = Some(Sel::Item(self.arena.items.len() - 1));
            }
            Brush::Start => {
                // Facing the middle of the place.
                let g = &self.ground;
                let half = |n: usize| n as f32 * Ground::CELL / 2.0;
                let turn = turn_to(g.x0 + half(g.w) - at[0], g.z0 + half(g.h) - at[2]);
                self.arena.start = Some(Spot { at, turn });
                self.sel = Some(Sel::Start);
                self.brush = None;
            }
        }
    }

    /// Works out again what the players can get to when their start moved.
    fn rejoin(&mut self) {
        let from = self.arena.start.map_or(self.door, |s| [s.at[0], s.at[2]]);
        if self.joined.0 != Some(from) {
            let on = self.ground.joined(from[0], from[1]);
            if on != self.joined.1 {
                self.base = None;
            }
            self.joined = (Some(from), on);
        }
    }

    /// The players can walk to that spot from where they start.
    fn reached(&self, at: [f32; 3]) -> bool {
        let g = &self.ground;
        let (i, j) = (((at[0] - g.x0) / Ground::CELL) as usize, ((at[2] - g.z0) / Ground::CELL) as usize);
        self.joined.1.get(j * g.w + i).copied().unwrap_or(true)
    }

    fn facing(&self, at: [f32; 3]) -> i16 {
        let c = self.arena.start.map_or(self.door, |s| [s.at[0], s.at[2]]);
        turn_to(c[0] - at[0], c[1] - at[2])
    }

    fn drop_sel(&mut self) {
        let Some(s) = self.sel.take() else { return };
        if self.spot_of(s).is_none() {
            return;
        }
        self.change();
        match s {
            Sel::Fighter(i) => drop(self.arena.waves[self.wave].fighters.remove(i)),
            Sel::Item(i) => drop(self.arena.items.remove(i)),
            Sel::Start => self.arena.start = None,
        }
    }

    fn copy_sel(&mut self) {
        let Some((s, p)) = self.sel.and_then(|s| Some((s, self.spot_of(s)?))) else { return };
        let b = match s {
            Sel::Fighter(i) => Brush::Fighter(self.arena.waves[self.wave].fighters[i].clone()),
            Sel::Item(i) => Brush::What(self.arena.items[i].what),
            Sel::Start => return,
        };
        let n = (self.arena.fighters() + self.arena.items.len()) as f32 * 1.3;
        self.put(b, p.at[0] + 90.0 * n.cos(), p.at[2] + 90.0 * n.sin());
        if let (Some(s), true) = (self.sel, self.sel != Some(s)) {
            if let Some(q) = self.spot_mut(s) {
                q.turn = p.turn;
            }
        }
    }

    fn turn_sel(&mut self, by: i16) {
        let Some(s) = self.sel.filter(|&s| self.spot_of(s).is_some()) else { return };
        self.change();
        if let Some(p) = self.spot_mut(s) {
            p.turn = wrap(p.turn as i32 + by as i32);
        }
    }

    fn go_wave(&mut self, w: usize) {
        self.wave = w.min(self.arena.waves.len() - 1);
        if matches!(self.sel, Some(Sel::Fighter(_))) {
            self.sel = None;
        }
        self.stale = true;
    }

    /// The choices a line of the panel steps through, and where it stands.
    fn step(&mut self, p: Prop, d: i32) {
        self.change();
        let t = self.tables.clone().unwrap_or_default();
        let l = self.loaded.clone();
        let wave = self.wave;
        if let (Prop::Look | Prop::Right | Prop::Left | Prop::Armour(_) | Prop::Side | Prop::Life | Prop::Champion, Some(Sel::Fighter(i))) = (p, self.sel) {
            let Some(f) = self.arena.waves[wave].fighters.get_mut(i) else { return };
            match p {
                Prop::Look => {
                    let v = looks(&t, f.body);
                    f.look = next(&v, &f.look, d);
                }
                Prop::Right => {
                    f.right = next(&hands(&l, false), &f.right, d);
                }
                Prop::Left => f.left = next(&hands(&l, true), &f.left, d),
                Prop::Armour(k) => f.armour[k as usize] = next(&armour(&l, k as usize, f.body), &f.armour[k as usize], d),
                Prop::Side => {
                    f.side = next(&Side::ALL, &f.side, d);
                }
                Prop::Life => f.life = near_step(&LIVES, f.life, d),
                _ => f.champion = !f.champion,
            }
            return;
        }
        match (p, self.sel) {
            (Prop::Turn, Some(s)) => {
                if let Some(q) = self.spot_mut(s) {
                    // To the next eighth.
                    let e = 256;
                    q.turn = wrap((q.turn as i32 + d * e / 2 + if d > 0 { e / 2 } else { 0 }).div_euclid(e) * e + if d > 0 { 0 } else { 0 });
                }
            }
            (Prop::Content, Some(Sel::Item(i))) => {
                let x = &mut self.arena.items[i];
                x.what = match x.what {
                    What::Weapon(w) => What::Weapon(next(&things(&l), &w, d)),
                    What::Crate(w) => What::Crate(next(&things(&l), &w, d)),
                    o => o,
                };
            }
            (Prop::Refill, Some(Sel::Item(i))) => self.arena.items[i].refill = !self.arena.items[i].refill,
            (Prop::Sky, _) => self.arena.sky = next(&Sky::ALL, &self.arena.sky, d),
            (Prop::Win, _) => {
                let k = match self.arena.win {
                    Win::All => 0,
                    Win::Survive(_) => 1,
                    Win::Champion => 2,
                };
                self.arena.win = [Win::All, Win::Survive(120), Win::Champion][(k + 3 + d) as usize % 3];
            }
            (Prop::Seconds, _) => {
                if let Win::Survive(s) = self.arena.win {
                    self.arena.win = Win::Survive(near_step(&SURVIVE, s, d));
                }
            }
            (Prop::When, _) => {
                let w = &mut self.arena.waves[wave].when;
                let v: Vec<When> = std::iter::once(When::Clear).chain(AFTER.map(When::After)).collect();
                *w = match *w {
                    When::After(s) if !AFTER.contains(&s) => When::After(near_step(&AFTER, s, d)),
                    x => next(&v, &x, d),
                };
            }
            _ => {}
        }
    }

    fn end_typing(&mut self, keep: bool) {
        let Some((what, t)) = self.typing.take() else { return };
        let t = file::clean(&t);
        if !keep || (what == Act::Name && t.is_empty()) {
            return;
        }
        self.change();
        if what == Act::Name {
            self.arena.name = t;
        } else {
            self.arena.author = t;
        }
    }

    // --- Moving between screens --------------------------------------------

    /// More Modes > Arena Maker.
    pub fn open(&mut self) {
        self.screen = Screen::List;
        self.waiting_assign = false;
        self.for_online = None;
        self.scroll = 0;
        self.prev = 0xffff;
        self.pressed.clear();
        self.keys.clear();
        self.refresh(None);
        println!("reforged: arena maker opened ({} arenas)", self.list.len());
    }

    /// The title is back (or another mode started): everything put away,
    /// what was being made kept.
    pub fn close(&mut self, h: &MakerHandle) {
        if matches!(self.screen, Screen::Edit | Screen::Look | Screen::Try) {
            self.save();
        }
        if self.screen != Screen::Closed {
            println!("reforged: arena maker closed");
        }
        self.screen = Screen::Closed;
        self.waiting_assign = false;
        maker::lock(h).stop();
    }

    /// Online, host: the picked arena starts as a new game.
    pub fn start_online(&mut self, cm: &mut CoopMenu, h: &MakerHandle) {
        let Some(a) = self.for_online.take() else { return };
        {
            let mut s = maker::lock(h);
            s.set(a.clone(), None);
            s.again = true;
        }
        self.arena = a;
        self.won = 0;
        self.screen = Screen::Play;
        cm.start_maker(self.arena.place, self.arena.scene, true);
    }

    /// Online: back in the lobby. The host's arena stays the picked one.
    pub fn online_over(&mut self, h: &MakerHandle, host: bool) {
        if self.screen == Screen::Play && host {
            self.for_online = Some(self.arena.clone());
        }
        self.screen = Screen::Closed;
        self.online = false;
        maker::lock(h).stop();
    }

    /// Online, every PC: what the shared game says about the arena in it.
    pub fn online_frame(&mut self, h: &MakerHandle, cm: &mut CoopMenu) {
        let s = maker::lock(h);
        let on = s.arena.is_some();
        self.status = (s.phase, s.wave, s.foes, s.time_left(), s.clock / maker::TICKS);
        if let Some(a) = s.arena.as_ref() {
            if self.arena != **a {
                self.arena = (**a).clone();
            }
            self.screen = Screen::Play;
        } else if self.screen == Screen::Play {
            self.screen = Screen::Closed;
        }
        self.online = on;
        cm.maker_shared(on);
    }

    /// The editor for an arena, once its place is up.
    fn edit(&mut self, a: Arena, path: Option<PathBuf>, cm: &mut CoopMenu, h: &MakerHandle) {
        self.arena = a;
        self.path = path;
        self.undo.clear();
        self.wave = 0;
        self.sel = None;
        self.brush = None;
        self.typing = None;
        self.tables = None;
        self.ground = Arc::default();
        maker::lock(h).set(self.arena.clone(), Some(0));
        self.screen = Screen::Loading;
        self.seated = false;
        cm.start_maker(self.arena.place, self.arena.scene, false);
    }

    /// Plays an arena from the list, alone or (after the assign screen)
    /// together.
    fn play(&mut self, a: Arena, together: bool, cm: &mut CoopMenu, h: &MakerHandle) {
        if let Some(p) = a.problem() {
            return self.say(p);
        }
        maker::lock(h).set(a.clone(), None);
        self.arena = a;
        self.won = 0;
        self.screen = Screen::Play;
        cm.start_maker(self.arena.place, self.arena.scene, together);
    }

    fn act(&mut self, act: Act, left_half: bool, cm: &mut CoopMenu, h: &MakerHandle, devices: &[DevIn]) {
        if act != Act::Delete {
            self.sure = false;
        }
        let picked = self.list.get(self.pick).cloned();
        match act {
            Act::None => {}
            Act::Pick(i) => self.pick = i,
            Act::New => self.screen = Screen::Places,
            Act::Close if self.screen == Screen::Places => self.screen = Screen::List,
            Act::Close => {
                self.screen = Screen::Closed;
                cm.leave_maker();
            }
            Act::Place(i) => {
                let p = PLACES[i];
                let a = Arena { place: p.area, scene: p.scene, name: self.new_name(), ..Default::default() };
                self.edit(a, None, cm, h);
            }
            Act::Play | Act::Together | Act::Online | Act::Open | Act::Copy => {
                let Some(s) = picked else { return };
                let a = match &s.arena {
                    Ok(a) => a.clone(),
                    Err(e) => return self.say(format!("This file cannot be read: {e}")),
                };
                if maker::place(&a).is_none() {
                    return self.say("This arena is in a place this version of the game does not offer");
                }
                match act {
                    Act::Play => self.play(a, false, cm, h),
                    Act::Together => match a.problem() {
                        Some(p) => self.say(p),
                        None => {
                            self.waiting_assign = true;
                            cm.assign_maker(devices);
                        }
                    },
                    Act::Online => match a.problem() {
                        Some(p) => self.say(p),
                        None => {
                            self.for_online = Some(a);
                            self.screen = Screen::Closed;
                            cm.host_maker();
                        }
                    },
                    Act::Open => self.edit(a, Some(s.path), cm, h),
                    _ => {
                        let mut a = a;
                        a.name = file::clean(&format!("{} copy", a.name.chars().take(file::MAX_NAME - 5).collect::<String>()));
                        let to = self.free_path(&a.name, None);
                        match write(&to, &a) {
                            Ok(()) => self.refresh(Some(&to)),
                            Err(e) => self.say(format!("Could not copy: {e}")),
                        }
                    }
                }
            }
            Act::Delete => {
                let Some(s) = picked else { return };
                if !std::mem::replace(&mut self.sure, true) {
                    return;
                }
                if let Err(e) = std::fs::remove_file(&s.path) {
                    self.say(format!("Could not delete: {e}"));
                }
                self.refresh(None);
            }
            Act::Folder => {
                let r = std::fs::create_dir_all(&self.dir).and_then(|_| crate::settings_menu::open_folder(&self.dir));
                if let Err(e) = r {
                    self.say(format!("Could not open the folder: {e}"));
                }
            }
            Act::Tab(t) => {
                self.tab = t;
                self.brush = None;
                self.pal_scroll = 0;
                self.fill_palette();
            }
            Act::Brush(i) => {
                self.brush = if self.brush == Some(i) { None } else { Some(i) };
                self.sel = None;
            }
            Act::Wave(i) => self.go_wave(i),
            Act::AddWave | Act::CopyWave => {
                if self.arena.waves.len() >= file::MAX_WAVES {
                    return self.say(format!("An arena has {} waves at most", file::MAX_WAVES));
                }
                self.change();
                let w = if act == Act::AddWave { Wave::default() } else { self.arena.waves[self.wave].clone() };
                let at = if act == Act::AddWave { self.arena.waves.len() } else { self.wave + 1 };
                self.arena.waves.insert(at, w);
                self.go_wave(at);
            }
            Act::DropWave => {
                self.change();
                if self.arena.waves.len() == 1 {
                    self.arena.waves[0] = Wave::default();
                } else {
                    self.arena.waves.remove(self.wave);
                }
                self.go_wave(self.wave);
            }
            Act::Step(p) => self.step(p, if left_half { -1 } else { 1 }),
            Act::CopySel => self.copy_sel(),
            Act::DropSel => self.drop_sel(),
            Act::Name => self.typing = Some((act, self.arena.name.clone())),
            Act::Author => self.typing = Some((act, self.arena.author.clone())),
            Act::Undo => self.undo(),
            Act::Done => {
                self.save();
                // Back on the title the list comes up again.
                self.screen = Screen::Loading;
                self.path = None;
                cm.end_maker = true;
            }
            Act::LookAt => {
                self.send(h);
                self.brush = None;
                self.hold = None;
                self.screen = Screen::Look;
            }
            Act::Try => {
                if let Some(p) = self.arena.problem() {
                    return self.say(p);
                }
                self.save();
                self.hold = None;
                self.won = 0;
                self.screen = Screen::Try;
                maker::lock(h).set(self.arena.clone(), None);
                self.seated = true;
            }
        }
    }

    fn new_name(&self) -> String {
        (1..)
            .map(|n| if n == 1 { "My arena".to_string() } else { format!("My arena {n}") })
            .find(|n| !self.list.iter().any(|s| s.arena.as_ref().is_ok_and(|a| a.name.eq_ignore_ascii_case(n))))
            .expect("a free name")
    }

    fn send(&mut self, h: &MakerHandle) {
        let mut s = maker::lock(h);
        s.set(self.arena.clone(), Some(self.wave));
        self.stale = false;
        self.since_sent = 0;
    }

    /// What the place can hold, for the palette's page.
    fn fill_palette(&mut self) {
        self.palette = match &self.tables {
            Some(t) => palette(t, &self.loaded, self.tab),
            None => Vec::new(),
        };
    }

    /// The assign screen was left without a game, or began one.
    fn after_assign(&mut self, cm: &mut CoopMenu, h: &MakerHandle) {
        if cm.maker_begin {
            cm.maker_begin = false;
            self.waiting_assign = false;
            if let Some(Ok(a)) = self.list.get(self.pick).map(|s| s.arena.clone()) {
                self.play(a, true, cm, h);
            }
        } else if !cm.assigning() {
            self.waiting_assign = false;
            self.prev = 0xffff;
        }
    }

    /// Before a tick. `pad`: player 1's input, changed when the editor
    /// needs the game to see something else.
    pub fn before_frame(&mut self, m: &mut Machine, h: &MakerHandle, cm: &mut CoopMenu, pad: &mut PadInput, devices: &[DevIn]) -> Took {
        self.ticks = self.ticks.wrapping_add(1);
        if let Some((_, t)) = self.note.as_mut() {
            *t -= 1;
            if *t == 0 {
                self.note = None;
            }
        }
        if self.waiting_assign {
            self.after_assign(cm, h);
            self.clear_input(pad.buttons);
            return Took::Nothing;
        }
        // Back on the title from the place (Done, pause menu, game over).
        if self.in_place() && cm.maker_over() {
            self.close(h);
            cm.end_maker = false;
            if cm.at_title {
                cm.reopen_maker();
                self.open();
            }
            return Took::Nothing;
        }
        self.online = false;
        if self.screen == Screen::Play && !cm.end_maker && maker::lock(h).arena.is_none() {
            // A friend's arena, and the friend is gone.
            self.screen = Screen::Closed;
            cm.maker_shared(false);
            return Took::Nothing;
        }
        {
            let s = maker::lock(h);
            self.status = (s.phase, s.wave, s.foes, s.time_left(), s.clock / maker::TICKS);
            if self.screen == Screen::Loading && s.staged() && !cm.end_maker {
                self.tables = s.tables.clone();
                self.loaded = s.loaded.clone();
                drop(s);
                self.enter(m);
            }
        }
        let new = pad.buttons & !self.prev;
        match self.screen {
            Screen::Closed => return Took::Nothing,
            Screen::Loading | Screen::Play => {
                self.prev = pad.buttons;
                self.keys.clear();
                self.pressed.clear();
                if self.screen == Screen::Loading {
                    // The game's own start screens go by first.
                    if maker::lock(h).tables.is_some() {
                        pad.buttons = self.wake(m, h);
                    }
                    pad.sticks = [0x80; 4];
                } else if self.status.0 == Phase::Won {
                    self.won += 1;
                    if self.won > 60 && new & btn::SELECT != 0 && maker::go_to(m, self.arena.place, self.arena.scene) {
                        self.won = 0;
                    }
                    if self.won > 60 && new & btn::START != 0 {
                        cm.end_maker = true;
                    }
                    pad.buttons &= !(btn::START | btn::SELECT);
                } else {
                    self.won = 0;
                }
                return Took::Nothing;
            }
            Screen::Look | Screen::Try => {
                self.prev = pad.buttons;
                self.pressed.clear();
                self.hold = (pad.buttons & btn::SELECT != 0).then(|| self.hold.unwrap_or_else(Instant::now));
                let mut back = self.hold.is_some_and(|t| t.elapsed() >= HOLD) || self.keys.drain(..).any(|k| k == Key::Flip);
                // On Game Over the game takes no move: its Continue first.
                back &= self.playing;
                pad.buttons &= !btn::SELECT;
                if self.seated && self.screen == Screen::Try {
                    // The place starts over with the fight in it.
                    self.seated = !maker::go_to(m, self.arena.place, self.arena.scene);
                }
                if self.screen == Screen::Try && self.status.0 == Phase::Won && !self.seated {
                    self.won += 1;
                    back |= self.won > WON_TICKS;
                } else {
                    self.won = 0;
                }
                if back {
                    if self.screen == Screen::Try {
                        maker::lock(h).set(self.arena.clone(), Some(self.wave));
                        // The place again, as it was before the fight.
                        if !maker::go_to(m, self.arena.place, self.arena.scene) {
                            return Took::Nothing;
                        }
                        maker::lock(h).unstage();
                        self.screen = Screen::Loading;
                    } else {
                        self.screen = Screen::Edit;
                    }
                    self.prev = 0xffff;
                    self.hold = None;
                }
                return Took::Nothing;
            }
            _ => {}
        }
        self.frame(pad, new, cm, h, devices);
        self.since_sent += 1;
        if self.screen == Screen::Edit && self.stale && self.since_sent > 20 && self.drag.is_none() {
            self.send(h);
            if !self.undo.is_empty() {
                // Changed: kept at once, whatever happens to the game.
                self.save();
            }
        }
        // Nothing the pointer does reaches the game.
        pad.buttons = if self.screen == Screen::Edit { self.wake(m, h) } else { 0 };
        pad.sticks = [0x80; 4];
        Took::All
    }

    /// The line-up before a fight waits for Cross: pressed for the player,
    /// so the place is ready to walk about in.
    fn wake(&self, m: &mut Machine, h: &MakerHandle) -> u16 {
        let there = maker::lock(h).tables.is_some();
        if there && self.ticks % 16 < 4 && maker::lining_up(m) { btn::CROSS } else { 0 }
    }

    fn clear_input(&mut self, buttons: u16) {
        self.prev = buttons;
        self.pressed.clear();
        self.keys.clear();
        self.wheel = 0.0;
    }

    /// The place is up: its map, what it holds.
    fn enter(&mut self, m: &mut Machine) {
        self.screen = Screen::Edit;
        self.prev = 0xffff;
        self.pressed.clear();
        self.keys.clear();
        if self.ground.is_empty() {
            let ram = &m.ram.main[..];
            let from = arena_ground::seeds(ram);
            self.set_ground(Ground::build(&sor_machine::minimap::level(ram), &from), &from);
        }
        self.fill_palette();
    }

    /// `from`: good spots, the players' own first.
    fn set_ground(&mut self, g: Ground, from: &[[f32; 3]]) {
        self.door = from.first().map_or([0.0; 2], |p| [p[0], p[2]]);
        self.joined = (None, Vec::new());
        self.view.lying = g.h > g.w;
        self.view.mid = [g.x0 + g.w as f32 * Ground::CELL / 2.0, g.z0 + g.h as f32 * Ground::CELL / 2.0];
        self.ground = Arc::new(g);
        self.view.zoom = self.fit();
        self.base = None;
        self.rejoin();
        self.focus();
    }

    /// The map on what the players can reach: some places are mostly
    /// closed off.
    fn focus(&mut self) {
        let g = self.ground.clone();
        let mut b = [usize::MAX, usize::MAX, 0, 0];
        for k in (0..g.w * g.h).filter(|&k| self.joined.1.get(k) == Some(&true)) {
            let (i, j) = (k % g.w, k / g.w);
            b = [b[0].min(i), b[1].min(j), b[2].max(i + 1), b[3].max(j + 1)];
        }
        if b[0] >= b[2] {
            return;
        }
        let at = |k: f32, o: f32| o + k * Ground::CELL;
        self.view.mid = [at((b[0] + b[2]) as f32 / 2.0, g.x0), at((b[1] + b[3]) as f32 / 2.0, g.z0)];
        self.view.zoom = self.fit_to(b[2] - b[0], b[3] - b[1]).max(self.fit());
    }

    // --- A frame of the editor's own screens ------------------------------

    fn frame(&mut self, pad: &PadInput, new: u16, cm: &mut CoopMenu, h: &MakerHandle, devices: &[DevIn]) {
        let gone = self.prev & !pad.buttons;
        self.prev = pad.buttons;
        let stick = |v: u8| {
            let x = (v as f32 - 128.0) / 127.0;
            if x.abs() < 0.2 { 0.0 } else { (x.abs() - 0.2) / 0.8 * x.signum() }
        };
        // Right stick x, y, left stick x, y.
        let s = pad.sticks.map(stick);
        if self.typing.is_some() {
            // A controller ends the typing.
            if new & (btn::CROSS | btn::START) != 0 {
                self.end_typing(true);
            } else if new & (btn::CIRCLE | btn::TRIANGLE) != 0 {
                self.end_typing(false);
            }
            self.keys.clear();
        }
        if s[2] != 0.0 || s[3] != 0.0 {
            let k = |v: f32| v * v.abs() * 16.0 + v * 3.0;
            self.pointer = (self.pointer.0 + k(s[2]), self.pointer.1 + k(s[3]));
            self.by_pad = true;
        }
        self.pointer = (self.pointer.0.clamp(0.0, self.width() - 1.0), self.pointer.1.clamp(0.0, 1079.0));
        let ws = self.layout();
        let over = ws.iter().rev().find(|w| w.act != Act::None && w.has(self.pointer)).cloned();
        let on_map = self.screen == Screen::Edit && over.is_none() && inside(self.map_rect(), self.pointer);
        // The D-pad: from one thing to the next, or a value's step.
        for (b, d) in [(btn::UP, (0, -1)), (btn::DOWN, (0, 1)), (btn::LEFT, (-1, 0)), (btn::RIGHT, (1, 0))] {
            if new & b == 0 {
                continue;
            }
            self.by_pad = true;
            match &over {
                Some(W { act: Act::Step(p), kind: Kind::Row, .. }) if d.1 == 0 => self.step(*p, d.0),
                _ => self.hop(&ws, d),
            }
        }
        // Presses: the mouse's, and Cross as the left button.
        let mut clicks: Vec<(Click, bool)> = std::mem::take(&mut self.pressed);
        if new & btn::CROSS != 0 {
            self.by_pad = true;
            clicks.push((Click::Left, true));
        }
        if gone & btn::CROSS != 0 {
            clicks.push((Click::Left, false));
        }
        if new & btn::CIRCLE != 0 {
            clicks.push((Click::Right, true));
        }
        for c in clicks {
            match c {
                (Click::Left, true) => {
                    if self.typing.is_some() {
                        self.end_typing(true);
                    }
                    match &over {
                        Some(w) => {
                            let half = w.kind == Kind::Row && self.pointer.0 < w.r[0] + w.r[2] * 0.62;
                            let act = w.act;
                            self.act(act, half, cm, h, devices);
                        }
                        None if on_map => self.press_map(),
                        None => {}
                    }
                }
                (Click::Left, false) => self.release(),
                (Click::Middle, true) if on_map => self.drag = Some(Drag::Pan(self.pointer)),
                (Click::Middle, false) => self.drag = None,
                (Click::Right, true) => self.back(cm, h, devices),
                _ => {}
            }
        }
        for k in std::mem::take(&mut self.keys) {
            match k {
                Key::Back => self.back(cm, h, devices),
                _ if self.screen != Screen::Edit => {}
                Key::Undo => self.undo(),
                Key::Drop => self.drop_sel(),
                Key::Copy => self.copy_sel(),
                Key::TurnLeft => self.turn_sel(128),
                Key::TurnRight => self.turn_sel(-128),
                Key::Flip => self.act(Act::LookAt, false, cm, h, devices),
                Key::Nudge(x, y) => self.nudge(x as f32 * 10.0, y as f32 * 10.0),
            }
        }
        if self.wheel != 0.0 {
            let y = std::mem::take(&mut self.wheel);
            self.roll(y, on_map, over.as_ref());
        }
        if self.screen != Screen::Edit {
            return;
        }
        if new & btn::SQUARE != 0 {
            self.drop_sel();
        }
        if new & btn::TRIANGLE != 0 {
            self.copy_sel();
        }
        if new & btn::SELECT != 0 {
            self.undo();
        }
        if new & btn::R1 != 0 {
            self.go_wave((self.wave + 1) % self.arena.waves.len());
        }
        if new & btn::L1 != 0 {
            self.go_wave((self.wave + self.arena.waves.len() - 1) % self.arena.waves.len());
        }
        if new & btn::R3 != 0 {
            self.act(Act::LookAt, false, cm, h, devices);
        }
        if new & btn::START != 0 {
            self.act(Act::Try, false, cm, h, devices);
        }
        let z = (pad.buttons & btn::R2 != 0) as i32 - (pad.buttons & btn::L2 != 0) as i32;
        if z != 0 {
            self.zoom(1.0 + 0.03 * z as f32, self.pointer);
        }
        // The right stick points what is chosen, or moves the map.
        if s[0].hypot(s[1]) > 0.5 && self.drag.is_none() {
            match self.sel.filter(|&k| self.spot_of(k).is_some()) {
                Some(k) => {
                    let d = self.dir_of(s[0], s[1]);
                    let t = turn_to(d[0], d[1]);
                    if self.spot_of(k).is_some_and(|p| p.turn != t) {
                        self.change();
                        self.spot_mut(k).expect("a spot").turn = t;
                    }
                }
                None => self.pan(-s[0] * 14.0, -s[1] * 14.0),
            }
        }
        self.drag_on();
    }

    /// Circle, Esc, right click: one step out.
    fn back(&mut self, cm: &mut CoopMenu, h: &MakerHandle, devices: &[DevIn]) {
        if self.typing.is_some() {
            return self.end_typing(false);
        }
        match self.screen {
            Screen::Edit if self.brush.is_some() => self.brush = None,
            Screen::Edit if self.sel.is_some() => self.sel = None,
            Screen::Edit => self.say("Save and leave: the button at the top left"),
            _ => self.act(Act::Close, false, cm, h, devices),
        }
    }

    /// The nearest thing in a direction from the pointer.
    fn hop(&mut self, ws: &[W], d: (i32, i32)) {
        let p = self.pointer;
        let mut spots: Vec<(f32, f32)> =
            ws.iter().filter(|w| w.act != Act::None && !w.has(p)).map(|w| (w.r[0] + w.r[2] * 0.5, w.r[1] + w.r[3] * 0.5)).collect();
        if self.screen == Screen::Edit {
            let r = self.map_rect();
            spots.extend(self.marks().iter().map(|m| self.to_screen(m.1.at[0], m.1.at[2])).filter(|&q| inside(r, q)));
            if !inside(r, p) {
                spots.push((r[0] + r[2] / 2.0, r[1] + r[3] / 2.0));
            }
        }
        let best = spots
            .into_iter()
            .filter_map(|q| {
                let (x, y) = (q.0 - p.0, q.1 - p.1);
                let (along, off) = if d.0 != 0 { (x * d.0 as f32, y.abs()) } else { (y * d.1 as f32, x.abs()) };
                (along > 6.0).then_some((along + off * 2.5, q))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, q)) = best {
            self.pointer = q;
        }
    }

    fn roll(&mut self, y: f32, on_map: bool, over: Option<&W>) {
        let up = |n: usize, y: f32, top: usize| if y > 0.0 { n.saturating_sub(2) } else { (n + 2).min(top) };
        match self.screen {
            Screen::List => self.scroll = up(self.scroll, y, self.list.len().saturating_sub(self.list_rows())),
            Screen::Edit if on_map => self.zoom(1.15f32.powf(y.clamp(-4.0, 4.0)), self.pointer),
            Screen::Edit => match over {
                Some(W { act: Act::Step(p), .. }) => self.step(*p, if y > 0.0 { 1 } else { -1 }),
                _ if self.pointer.0 < SIDE_L => self.pal_scroll = up(self.pal_scroll, y, self.palette.len().saturating_sub(self.pal_rows())),
                _ => {}
            },
            _ => {}
        }
    }

    // --- The map --------------------------------------------------------------

    fn map_rect(&self) -> [f32; 4] {
        [SIDE_L, TOP_H, (self.width() - SIDE_L - SIDE_R).max(100.0), 1080.0 - TOP_H - WAVE_H]
    }

    fn fit(&self) -> f32 {
        self.fit_to(self.ground.w, self.ground.h)
    }

    /// The zoom that shows so many cells.
    fn fit_to(&self, w: usize, h: usize) -> f32 {
        let r = self.map_rect();
        let (w, h) = (w.max(1) as f32 * Ground::CELL, h.max(1) as f32 * Ground::CELL);
        let (w, h) = if self.view.lying { (h, w) } else { (w, h) };
        ((r[2] - 60.0) / w).min((r[3] - 110.0) / h)
    }

    /// World x, z to the screen. Seen from above; a place taller than wide
    /// lies on its side (turned, never mirrored).
    fn to_screen(&self, x: f32, z: f32) -> (f32, f32) {
        let r = self.map_rect();
        let (dx, dz) = ((x - self.view.mid[0]) * self.view.zoom, (z - self.view.mid[1]) * self.view.zoom);
        let (u, v) = if self.view.lying { (-dz, dx) } else { (dx, dz) };
        (r[0] + r[2] / 2.0 + u, r[1] + r[3] / 2.0 + v)
    }

    fn to_world(&self, p: (f32, f32)) -> [f32; 2] {
        let r = self.map_rect();
        let d = self.dir_of(p.0 - r[0] - r[2] / 2.0, p.1 - r[1] - r[3] / 2.0);
        [self.view.mid[0] + d[0] / self.view.zoom, self.view.mid[1] + d[1] / self.view.zoom]
    }

    /// A direction on the screen as world x, z.
    fn dir_of(&self, u: f32, v: f32) -> [f32; 2] {
        if self.view.lying { [v, -u] } else { [u, v] }
    }

    fn pan(&mut self, u: f32, v: f32) {
        let d = self.dir_of(u, v);
        let g = &self.ground;
        let lim = |v: f32, lo: f32, n: usize| v.clamp(lo, lo + n as f32 * Ground::CELL);
        self.view.mid = [lim(self.view.mid[0] - d[0] / self.view.zoom, g.x0, g.w), lim(self.view.mid[1] - d[1] / self.view.zoom, g.z0, g.h)];
    }

    fn zoom(&mut self, by: f32, at: (f32, f32)) {
        let before = self.to_world(at);
        let fit = self.fit();
        self.view.zoom = (self.view.zoom * by).clamp(fit, fit.max(1.6));
        let after = self.to_world(at);
        self.view.mid = [self.view.mid[0] + before[0] - after[0], self.view.mid[1] + before[1] - after[1]];
        self.pan(0.0, 0.0);
        if self.view.zoom <= fit * 1.001 {
            let g = &self.ground;
            self.view.mid = [g.x0 + g.w as f32 * Ground::CELL / 2.0, g.z0 + g.h as f32 * Ground::CELL / 2.0];
        }
    }

    /// What stands on the map now, the last drawn on top.
    fn marks(&self) -> Vec<(Sel, Spot)> {
        let mut v: Vec<(Sel, Spot)> = self.arena.start.map(|s| (Sel::Start, s)).into_iter().collect();
        v.extend(self.arena.items.iter().enumerate().map(|(i, x)| (Sel::Item(i), x.spot)));
        v.extend(self.arena.waves.get(self.wave).into_iter().flat_map(|w| w.fighters.iter().enumerate().map(|(i, f)| (Sel::Fighter(i), f.spot))));
        v
    }

    fn mark_size(&self) -> f32 {
        (34.0 * self.view.zoom).max(12.0)
    }

    fn mark_at(&self, p: (f32, f32)) -> Option<Sel> {
        let r = self.mark_size() + 3.0;
        self.marks()
            .into_iter()
            .map(|(s, q)| {
                let q = self.to_screen(q.at[0], q.at[2]);
                (s, (q.0 - p.0).hypot(q.1 - p.1))
            })
            .filter(|(_, d)| *d <= r)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|m| m.0)
    }

    /// The turning handle of what is chosen.
    fn handle(&self) -> Option<(f32, f32)> {
        let q = self.spot_of(self.sel?)?;
        let c = self.to_screen(q.at[0], q.at[2]);
        let a = self.angle(q.turn);
        let r = self.mark_size() + 20.0;
        Some((c.0 + a.cos() * r, c.1 + a.sin() * r))
    }

    /// The way a turn points on the screen, radians from the right.
    fn angle(&self, turn: i16) -> f32 {
        let a = turn as f32 * std::f32::consts::TAU / 4096.0;
        let (x, z) = (a.sin(), a.cos());
        let (u, v) = if self.view.lying { (-z, x) } else { (x, z) };
        v.atan2(u)
    }

    fn press_map(&mut self) {
        let p = self.pointer;
        if self.handle().is_some_and(|q| (q.0 - p.0).hypot(q.1 - p.1) < 12.0) {
            self.change();
            self.drag = Some(Drag::Turn);
            return;
        }
        if let Some(s) = self.mark_at(p) {
            self.sel = Some(s);
            self.brush = None;
            let (q, w) = (self.spot_of(s).expect("a mark"), self.to_world(p));
            self.change();
            self.drag = Some(Drag::Move([w[0] - q.at[0], w[1] - q.at[2]]));
            return;
        }
        let w = self.to_world(p);
        match self.brush.and_then(|b| self.palette.get(b)).map(|b| b.0.clone()) {
            Some(b) => self.put(b, w[0], w[1]),
            None => {
                self.sel = None;
                self.drag = Some(Drag::Pan(p));
            }
        }
    }

    fn drag_on(&mut self) {
        let p = self.pointer;
        match self.drag {
            Some(Drag::Pan(from)) => {
                self.pan(p.0 - from.0, p.1 - from.1);
                self.drag = Some(Drag::Pan(p));
            }
            Some(Drag::Move(off)) => {
                let w = self.to_world(p);
                let at = self.ground.near(w[0] - off[0], w[1] - off[1], 400.0);
                if let (Some(at), Some(s)) = (at, self.sel) {
                    if let Some(q) = self.spot_mut(s) {
                        q.at = at;
                    }
                }
            }
            Some(Drag::Turn) => {
                let Some((s, q)) = self.sel.and_then(|s| Some((s, self.spot_of(s)?))) else { return };
                let c = self.to_screen(q.at[0], q.at[2]);
                let d = self.dir_of(p.0 - c.0, p.1 - c.1);
                if d[0].hypot(d[1]) > 4.0 {
                    self.spot_mut(s).expect("a spot").turn = turn_to(d[0], d[1]);
                }
            }
            None => {}
        }
    }

    fn release(&mut self) {
        self.drag_on();
        if self.drag.take().is_some() && self.undo.last() == Some(&self.arena) {
            // Only touched, not moved.
            self.undo.pop();
        }
    }

    fn nudge(&mut self, u: f32, v: f32) {
        let Some((s, q)) = self.sel.and_then(|s| Some((s, self.spot_of(s)?))) else { return self.pan(-u * 4.0, -v * 4.0) };
        let d = self.dir_of(u, v);
        if let Some(at) = self.ground.near(q.at[0] + d[0], q.at[2] + d[1], 30.0) {
            self.change();
            self.spot_mut(s).expect("a spot").at = at;
        }
    }

    // --- Layout -----------------------------------------------------------------

    fn list_rows(&self) -> usize {
        13
    }

    fn pal_rows(&self) -> usize {
        ((1080.0 - TOP_H - WAVE_H - 130.0) / ROW) as usize
    }

    fn layout(&self) -> Vec<W> {
        match self.screen {
            Screen::List => self.lay_list(),
            Screen::Places => self.lay_places(),
            Screen::Edit => self.lay_edit(),
            _ => Vec::new(),
        }
    }

    fn lay_list(&self) -> Vec<W> {
        let mut v = Vec::new();
        let x = (self.width() - 1500.0) / 2.0;
        let n = self.list_rows();
        for (k, (i, s)) in self.list.iter().enumerate().skip(self.scroll).take(n).enumerate() {
            let (name, val) = match &s.arena {
                Ok(a) => (a.name.clone(), maker::place(a).map_or("Unknown place", |p| p.name).to_string()),
                Err(_) => (s.path.file_stem().map(|n| n.to_string_lossy().chars().filter(|c| c.is_ascii()).take(40).collect()).unwrap_or_default(), "Cannot be read".to_string()),
            };
            v.push(W::new(TOP, [x, 236.0 + 52.0 * k as f32, 860.0, 48.0], Kind::Line, Act::Pick(i), name).value(val).on(i == self.pick));
        }
        let rx = x + 920.0;
        if let Some(s) = self.list.get(self.pick) {
            let ok = s.arena.as_ref().is_ok_and(|a| maker::place(a).is_some());
            let mut y = 560.0;
            if ok {
                for (act, t, k) in [(Act::Play, "Play", Kind::Main), (Act::Together, "Play together on this PC", Kind::Button), (Act::Online, "Play online with friends", Kind::Button), (Act::Open, "Edit", Kind::Button), (Act::Copy, "Make a copy", Kind::Button)] {
                    v.push(W::new(TOP, [rx, y, 580.0, 50.0], k, act, t));
                    y += 56.0;
                }
            }
            v.push(W::new(TOP, [rx, y, 580.0, 50.0], Kind::Button, Act::Delete, if self.sure { "Delete it for good? Press again" } else { "Delete" }));
        }
        v.push(W::new(TOP, [x, 950.0, 420.0, 56.0], Kind::Main, Act::New, "Make a new arena"));
        v.push(W::new(TOP, [x + 440.0, 950.0, 420.0, 56.0], Kind::Button, Act::Folder, "Open the arenas folder"));
        v.push(W::new(TOP, [rx, 950.0, 580.0, 56.0], Kind::Button, Act::Close, "Back"));
        v
    }

    fn lay_places(&self) -> Vec<W> {
        let x = (self.width() - 1200.0) / 2.0;
        let mut v: Vec<W> = PLACES
            .iter()
            .enumerate()
            .map(|(i, p)| W::new(TOP, [x, 260.0 + 104.0 * i as f32, 1200.0, 94.0], Kind::Line, Act::Place(i), p.name).value(p.about))
            .collect();
        v.push(W::new(TOP, [x + 400.0, 950.0, 400.0, 56.0], Kind::Button, Act::Close, "Back"));
        v
    }

    fn lay_edit(&self) -> Vec<W> {
        let w = self.width();
        let mut v = Vec::new();
        // Top.
        v.push(W::new(TOP, [16.0, 18.0, 210.0, 48.0], Kind::Button, Act::Done, "Save and leave"));
        v.push(W::new(TOP, [236.0, 18.0, 92.0, 48.0], Kind::Button, Act::Undo, "Undo"));
        let name = match &self.typing {
            Some((Act::Name, t)) => format!("{t}|"),
            _ => self.arena.name.clone(),
        };
        v.push(W::new(TOP, [w / 2.0 - 340.0, 14.0, 680.0, 56.0], Kind::Head, Act::Name, name).on(matches!(self.typing, Some((Act::Name, _)))));
        v.push(W::new(TOP, [w - 396.0, 18.0, 180.0, 48.0], Kind::Button, Act::LookAt, "Look around"));
        v.push(W::new(TOP, [w - 206.0, 18.0, 190.0, 48.0], Kind::Main, Act::Try, "Try it"));
        // Left: what the place can hold.
        for (i, (t, n)) in [(Tab::Fighters, "Fighters"), (Tab::Weapons, "Weapons"), (Tab::Things, "Things")].into_iter().enumerate() {
            v.push(W::new(LEFT, [12.0 + 106.0 * i as f32, TOP_H + 12.0, 102.0, 42.0], Kind::Button, Act::Tab(t), n).on(self.tab == t));
        }
        for (k, (i, (_, n))) in self.palette.iter().enumerate().skip(self.pal_scroll).take(self.pal_rows()).enumerate() {
            v.push(W::new(LEFT, [12.0, TOP_H + 68.0 + ROW * k as f32, SIDE_L - 24.0, ROW - 3.0], Kind::Line, Act::Brush(i), n.clone()).on(self.brush == Some(i)));
        }
        // Right: what is chosen, or the arena.
        let (x, rw) = (w - SIDE_R + 14.0, SIDE_R - 28.0);
        let mut y = TOP_H + 14.0;
        let mut put = |kind: Kind, act: Act, name: &str, value: String, on: bool| {
            let h = if kind == Kind::Text { 30.0 } else { ROW };
            v.push(W::new(RIGHT, [x, y, rw, h - 4.0], kind, act, name).value(value).on(on));
            y += h + if kind == Kind::Head { 6.0 } else { 0.0 };
        };
        let row = Kind::Row;
        let none = String::new;
        let turn = |t: i16| format!("{} degrees", (t as i32 * 360 / 4096).rem_euclid(360));
        let sel = self.sel.filter(|&s| self.spot_of(s).is_some());
        match sel {
            Some(Sel::Fighter(i)) => {
                let f = &self.arena.waves[self.wave].fighters[i];
                put(Kind::Head, Act::None, cat::body_name(f.body).unwrap_or("Fighter"), none(), false);
                let hand = |h: Option<u8>| h.map_or("Nothing".into(), |i| cat::weapon_name(i).unwrap_or("As made").to_string());
                put(row, Act::Step(Prop::Look), "Look", look_word(f.body, f.look), false);
                put(row, Act::Step(Prop::Right), "Right hand", hand(f.right), false);
                put(row, Act::Step(Prop::Left), "Left hand", hand(f.left), false);
                for (k, n) in cat::ARMOUR_SLOTS.iter().enumerate() {
                    if armour(&self.loaded, k, f.body).len() > 1 || f.armour[k].is_some() {
                        let a = f.armour[k].map_or("None", |id| cat::ARMOUR[k].iter().find(|a| a.0 == id).map_or("As made", |a| a.1));
                        put(row, Act::Step(Prop::Armour(k as u8)), n, a.into(), false);
                    }
                }
                put(row, Act::Step(Prop::Side), "Side", f.side.name().into(), false);
                put(row, Act::Step(Prop::Life), "Strength", format!("{}%", f.life), false);
                put(row, Act::Step(Prop::Champion), "Champion", yes(f.champion), false);
                put(row, Act::Step(Prop::Turn), "Facing", turn(f.spot.turn), false);
                put(Kind::Button, Act::CopySel, "Copy", none(), false);
                put(Kind::Button, Act::DropSel, "Remove", none(), false);
            }
            Some(Sel::Item(i)) => {
                let it = &self.arena.items[i];
                put(Kind::Head, Act::None, what_name(&it.what).0, none(), false);
                if let What::Weapon(id) | What::Crate(id) = it.what {
                    let n = if matches!(it.what, What::Crate(_)) { "Holds" } else { "Which" };
                    put(row, Act::Step(Prop::Content), n, cat::weapon_name(id).unwrap_or("As made").into(), false);
                    put(row, Act::Step(Prop::Refill), "Back each wave", yes(it.refill), false);
                }
                put(row, Act::Step(Prop::Turn), "Facing", turn(it.spot.turn), false);
                put(Kind::Button, Act::CopySel, "Copy", none(), false);
                put(Kind::Button, Act::DropSel, "Remove", none(), false);
            }
            Some(Sel::Start) => {
                put(Kind::Head, Act::None, "Players start here", none(), false);
                put(row, Act::Step(Prop::Turn), "Facing", turn(self.arena.start.map_or(0, |s| s.turn)), false);
                put(Kind::Button, Act::DropSel, "Use the usual start", none(), false);
            }
            None => {
                let a = &self.arena;
                put(Kind::Head, Act::None, "This arena", none(), false);
                put(Kind::Text, Act::None, maker::place(a).map_or("", |p| p.name), none(), false);
                let author = match &self.typing {
                    Some((Act::Author, t)) => format!("{t}|"),
                    _ if a.author.is_empty() => "Type a name".into(),
                    _ => a.author.clone(),
                };
                put(Kind::Line, Act::Author, "Made by", author, matches!(self.typing, Some((Act::Author, _))));
                put(row, Act::Step(Prop::Sky), "Weather", a.sky.name().into(), false);
                let (win, secs) = match a.win {
                    Win::All => ("Beat every wave", None),
                    Win::Survive(s) => ("Stay alive", Some(s)),
                    Win::Champion => ("Beat the champion", None),
                };
                put(row, Act::Step(Prop::Win), "To win", win.into(), false);
                if let Some(s) = secs {
                    put(row, Act::Step(Prop::Seconds), "For", clock(s as u32), false);
                }
                let wv = &a.waves[self.wave];
                put(Kind::Head, Act::None, &format!("Wave {}", self.wave + 1), none(), false);
                put(Kind::Text, Act::None, &format!("{} of {} fighters", wv.fighters.len(), file::MAX_FIGHTERS), none(), false);
                let shut = wv.fighters.iter().filter(|f| f.side != Side::Ally && !self.reached(f.spot.at)).count();
                if shut > 0 {
                    put(Kind::Text, Act::None, &format!("{shut} on grey ground: out of reach"), none(), false);
                }
                if self.wave > 0 {
                    let t = match wv.when {
                        When::Clear => "Last wave beaten".to_string(),
                        When::After(s) => format!("{s} s after it"),
                    };
                    put(row, Act::Step(Prop::When), "Comes when", t, false);
                }
                put(Kind::Button, Act::CopyWave, "Copy this wave", none(), false);
                put(Kind::Button, Act::DropWave, if a.waves.len() == 1 { "Empty this wave" } else { "Remove this wave" }, none(), false);
            }
        }
        // Below: the waves.
        let y = 1080.0 - WAVE_H + 34.0;
        let n = self.arena.waves.len();
        let bw = ((w - 32.0 - 170.0) / n as f32).min(150.0);
        for (i, wv) in self.arena.waves.iter().enumerate() {
            let t = if bw > 110.0 { format!("Wave {}", i + 1) } else { format!("{}", i + 1) };
            v.push(W::new(WAVES, [16.0 + bw * i as f32, y, bw - 6.0, 54.0], Kind::Button, Act::Wave(i), t).value(wv.fighters.len().to_string()).on(i == self.wave));
        }
        v.push(W::new(WAVES, [16.0 + bw * n as f32, y, 150.0, 54.0], Kind::Button, Act::AddWave, "Add a wave"));
        v
    }

    // --- Drawing ----------------------------------------------------------------

    /// The canvases that changed: (layer, canvas, x, y) in window pixels.
    pub fn paint(&mut self, w: u32, h: u32) -> Vec<(usize, Canvas, u32, u32)> {
        use std::hash::{Hash, Hasher};
        if self.size != (w, h) {
            self.size = (w, h);
            self.base = None;
            if !self.ground.is_empty() {
                self.view.zoom = self.view.zoom.max(self.fit());
            }
        }
        let s = self.unit();
        let mut out = Vec::new();
        let ws = self.layout();
        let over = if self.up() && self.drag.is_none() { ws.iter().rposition(|w| w.act != Act::None && w.has(self.pointer)) } else { None };
        let edit = self.screen == Screen::Edit;
        let full = [0.0, 0.0, self.width(), 1080.0];
        let cover = self.cover && self.in_place() && !edit;
        let card = self.card().filter(|_| !cover && self.playing && (self.there || self.online));
        let rects: [Option<[f32; 4]>; LAYERS] = if self.waiting_assign {
            [None; LAYERS]
        } else if edit {
            let r = [
                [0.0, 0.0, full[2], TOP_H],
                [0.0, TOP_H, SIDE_L, 1080.0 - TOP_H - WAVE_H],
                [full[2] - SIDE_R, TOP_H, SIDE_R, 1080.0 - TOP_H - WAVE_H],
                [0.0, 1080.0 - WAVE_H, full[2], WAVE_H],
                self.map_rect(),
            ];
            [Some(r[0]), Some(r[1]), Some(r[2]), Some(r[3]), Some(r[4]), None]
        } else if cover || matches!(self.screen, Screen::List | Screen::Places) {
            [Some(full), None, None, None, None, None]
        } else if card.is_some() {
            [Some([(full[2] - 900.0) / 2.0, 20.0, 900.0, 150.0]), None, None, None, None, None]
        } else {
            [None; LAYERS]
        };
        for l in 0..LAYERS {
            if l == POINT {
                self.shown[l] = self.up() && self.by_pad;
                if self.shown[l] && self.painted[l] != h as u64 {
                    self.painted[l] = h as u64;
                    let n = (34.0 * s).ceil() as u32;
                    let mut c = Canvas::new(n, n);
                    draw_pointer(&mut c, s);
                    out.push((l, c, 0, 0));
                }
                continue;
            }
            self.shown[l] = rects[l].is_some();
            let Some(r) = rects[l] else {
                self.painted[l] = 0;
                continue;
            };
            let mut hs = std::collections::hash_map::DefaultHasher::new();
            (w, h, l, self.screen).hash(&mut hs);
            for (i, x) in ws.iter().enumerate().filter(|(_, x)| x.layer == l) {
                (&x.name, &x.value, x.on, over == Some(i), x.r.map(f32::to_bits)).hash(&mut hs);
            }
            match l {
                TOP => {
                    (&card, cover, self.pick, self.scroll, self.sure, self.list.len()).hash(&mut hs);
                    if !edit {
                        self.note.as_ref().map(|n| &n.0).hash(&mut hs);
                    }
                }
                LEFT => (self.pal_scroll, self.palette.len()).hash(&mut hs),
                WAVES => {
                    self.note.as_ref().map(|n| &n.0).hash(&mut hs);
                    self.help().hash(&mut hs);
                }
                MAP => {
                    format!("{:?}{:?}{:?}{:?}{:?}", self.view, self.sel, self.arena, self.wave, self.mark_hover()).hash(&mut hs);
                    if self.brush.is_some() {
                        // The brush follows the pointer.
                        (self.pointer.0 as i32, self.pointer.1 as i32, self.brush).hash(&mut hs);
                    }
                }
                _ => {}
            }
            let key = hs.finish() | 1;
            if self.painted[l] == key {
                continue;
            }
            self.painted[l] = key;
            let (px, py) = ((r[0] * s).round() as u32, (r[1] * s).round() as u32);
            let (pw, ph) = ((((r[0] + r[2]) * s).round() as u32).min(w).saturating_sub(px).max(1), (((r[1] + r[3]) * s).round() as u32).min(h).saturating_sub(py).max(1));
            let mut c = if l == MAP { self.paint_map(pw, ph, s) } else { Canvas::new(pw, ph) };
            let o = (r[0], r[1]);
            match (l, &card) {
                (TOP, Some(k)) => self.paint_card(&mut c, s, k),
                (TOP, None) if cover => {
                    // The name stays where the card has it later, clear of
                    // the loading screen's text.
                    let mid = c.w as f32 / 2.0;
                    c.fill_with(|_, _| [0.0, 0.0, 0.0, 1.0]);
                    let place = maker::place(&self.arena).map_or("", |p| p.name);
                    let name = if self.arena.name.is_empty() { place } else { &self.arena.name };
                    shadowed(&mut c, &self.fonts, Face::Cinzel, 42.0 * s, mid, 78.0 * s, name, GOLD);
                    if name != place {
                        shadowed(&mut c, &self.fonts, Face::Belleza, 27.0 * s, mid, 128.0 * s, place, NOTE);
                    }
                }
                (MAP, _) => {}
                _ => self.paint_back(&mut c, s, l),
            }
            for (i, x) in ws.iter().enumerate().filter(|(_, x)| x.layer == l) {
                self.paint_w(&mut c, s, o, x, over == Some(i));
            }
            out.push((l, c, px, py));
        }
        out
    }

    /// Where the controller's pointer goes, window pixels.
    pub fn pointer_px(&self) -> (u32, u32) {
        let s = self.unit();
        ((self.pointer.0 * s) as u32, (self.pointer.1 * s) as u32)
    }

    fn mark_hover(&self) -> Option<Sel> {
        if inside(self.map_rect(), self.pointer) && self.drag.is_none() { self.mark_at(self.pointer) } else { None }
    }

    fn help(&self) -> &'static str {
        match (self.by_pad, self.brush.is_some(), self.sel.is_some()) {
            (false, true, _) => "Click the map to place it, as often as you like. Right click when done.",
            (true, true, _) => "Cross places it, as often as you like. Circle when done.",
            (false, _, true) => "Drag to move, drag the gold dot (or Q, E) to turn. Delete removes, Ctrl+D copies, Ctrl+Z undoes.",
            (true, _, true) => "Hold Cross to move, right stick turns. Square removes, Triangle copies, Select undoes.",
            (false, ..) => "Pick something on the left, then click the map. Wheel zooms, drag moves the map, Tab looks around. Grey ground: the players cannot get there.",
            (true, ..) => "Pick something on the left, then the map. L2 and R2 zoom, L1 and R1 change wave, Start tries it.",
        }
    }

    /// The small card over the game: (heading, line under it).
    fn card(&self) -> Option<(String, String)> {
        let (phase, wave, foes, left, secs) = self.status;
        match self.screen {
            Screen::Look => Some((format!("Wave {}", self.wave + 1), "Walk around. Tab, or hold Select: back to the map".into())),
            Screen::Try | Screen::Play => {
                let trying = self.screen == Screen::Try;
                if trying && self.seated {
                    return None;
                }
                if phase == Phase::Won {
                    let sub = if trying { "Back to the map in a moment".to_string() } else if self.online { "Once more in a moment. F1 to leave.".into() } else { "Select: fight again. Start: back to the arenas.".into() };
                    let _ = secs;
                    return Some(("Arena won".into(), sub));
                }
                if phase == Phase::Opening {
                    let by = if self.arena.author.is_empty() { String::new() } else { format!("by {}. ", self.arena.author) };
                    return Some((self.arena.name.clone(), by + "Cross / A or Space begins"));
                }
                let n = self.arena.waves.len() as u32;
                let head = match left {
                    Some(t) => format!("Stay alive: {}", clock(t)),
                    None => format!("Wave {} of {n}", wave.clamp(1, n)),
                };
                let mut sub = format!("{foes} {} standing", if foes == 1 { "enemy" } else { "enemies" });
                if trying {
                    sub += ". Tab, or hold Select: back to the map";
                }
                Some((head, sub))
            }
            _ => None,
        }
    }

    fn paint_card(&self, c: &mut Canvas, s: f32, k: &(String, String)) {
        let (w, h) = (c.w as f32, c.h as f32);
        c.rect_with(0.0, 0.0, w, h, |x, _| {
            let t = ((x - 0.5) * 2.0).abs().min(1.0);
            [0.035, 0.025, 0.015, 0.6 * (1.0 - t * t)]
        });
        shadowed(c, &self.fonts, Face::Cinzel, 42.0 * s, w / 2.0, 58.0 * s, &k.0, GOLD);
        shadowed(c, &self.fonts, Face::Belleza, 27.0 * s, w / 2.0, 108.0 * s, &k.1, NOTE);
    }

    fn paint_back(&self, c: &mut Canvas, s: f32, l: usize) {
        let (w, h) = (c.w as f32, c.h as f32);
        let f = &self.fonts;
        let line = [GOLD[0], GOLD[1], GOLD[2], 0.45];
        let t = (1.5 * s).max(1.0);
        match (self.screen, l) {
            (Screen::Edit, TOP) => {
                c.rect(0.0, 0.0, w, h, PANEL);
                c.rect(0.0, h - t, w, t, line);
            }
            (Screen::Edit, WAVES) => {
                c.rect(0.0, 0.0, w, h, PANEL);
                c.rect(0.0, 0.0, w, t, line);
                match &self.note {
                    Some((n, _)) => c.text_centred(f, Face::Belleza, 24.0 * s, w / 2.0, 25.0 * s, n, GOLD),
                    None => c.text_centred(f, Face::Belleza, 22.0 * s, w / 2.0, 25.0 * s, self.help(), DIM),
                }
            }
            (Screen::Edit, _) => {
                c.rect(0.0, 0.0, w, h, PANEL);
                let x = if l == LEFT { w - t } else { 0.0 };
                c.rect(x, 0.0, t, h, line);
                if l == LEFT && self.palette.len() > self.pal_rows() {
                    bar(c, [w - 9.0 * s, 68.0 * s, 4.0 * s, self.pal_rows() as f32 * ROW * s], self.pal_scroll, self.pal_rows(), self.palette.len());
                }
            }
            _ => {
                c.fill_with(|x, _| {
                    let t = ((x - 0.5) * 2.0).abs().min(1.0);
                    [0.035, 0.025, 0.015, 0.99 - 0.12 * t * t]
                });
                let head = if self.screen == Screen::Places { "Where will it be?" } else { "Arena Maker" };
                shadowed(c, f, Face::Cinzel, 68.0 * s, w / 2.0, 130.0 * s, head, GOLD);
                c.line((w / 2.0 - 260.0 * s, 158.0 * s), (w / 2.0 + 260.0 * s, 158.0 * s), t, line);
                let sub = if self.screen == Screen::Places { "Each place brings its own fighters, weapons and things to smash." } else { "Build your own fight, try it at once, share the file." };
                shadowed(c, f, Face::Belleza, 27.0 * s, w / 2.0, 200.0 * s, sub, NOTE);
                if self.screen == Screen::List {
                    self.paint_about(c, s);
                }
                if let Some((n, _)) = &self.note {
                    shadowed(c, f, Face::Belleza, 27.0 * s, w / 2.0, 1046.0 * s, n, GOLD);
                }
            }
        }
    }

    /// The list screen's right side: what the chosen arena holds.
    fn paint_about(&self, c: &mut Canvas, s: f32) {
        let f = &self.fonts;
        let x = (self.width() - 1500.0) / 2.0;
        if self.list.len() > self.list_rows() {
            bar(c, [(x + 868.0) * s, 236.0 * s, 5.0 * s, self.list_rows() as f32 * 52.0 * s], self.scroll, self.list_rows(), self.list.len());
        }
        let Some(p) = self.list.get(self.pick) else {
            c.text_centred(f, Face::Belleza, 32.0 * s, (x + 430.0) * s, 480.0 * s, "No arenas yet. Make the first one!", DIM);
            c.text_centred(f, Face::Belleza, 25.0 * s, (x + 430.0) * s, 522.0 * s, "Got a file from a friend? Drop it on this window.", OFF);
            return;
        };
        let rx = x + 920.0;
        c.rrect(rx * s, 236.0 * s, 580.0 * s, 300.0 * s, 8.0 * s, BOX);
        let mut y = 286.0;
        let mut say = |t: &str, size: f32, face: Face, col: Rgba| {
            c.text(f, face, size * s, (rx + 26.0) * s, y * s, t, col);
            y += 40.0;
        };
        match &p.arena {
            Err(e) => {
                say("This file cannot be read", 32.0, Face::Belleza, GOLD);
                say(e, 24.0, Face::Belleza, NOTE);
            }
            Ok(a) => {
                say(&a.name, 32.0, Face::Cinzel, GOLD);
                if !a.author.is_empty() {
                    say(&format!("Made by {}", a.author), 26.0, Face::Belleza, NOTE);
                }
                say(maker::place(a).map_or("A place this version does not offer", |p| p.name), 26.0, Face::Belleza, NOTE);
                let n = a.waves.len();
                let foes = a.waves.iter().flat_map(|w| &w.fighters).filter(|f| f.side != Side::Ally).count();
                let allies = a.fighters() - foes;
                let mut t = format!("{n} {}, {foes} {}", if n == 1 { "wave" } else { "waves" }, if foes == 1 { "enemy" } else { "enemies" });
                if allies > 0 {
                    t += &format!(", {allies} {}", if allies == 1 { "ally" } else { "allies" });
                }
                say(&t, 26.0, Face::Belleza, NOTE);
                let win = match a.win {
                    Win::All => "Beat every wave to win".to_string(),
                    Win::Survive(s) => format!("Stay alive for {}", clock(s as u32)),
                    Win::Champion => "Beat the champion to win".into(),
                };
                say(&win, 26.0, Face::Belleza, NOTE);
                if a.sky != Sky::Clear {
                    say(a.sky.name(), 26.0, Face::Belleza, NOTE);
                }
            }
        }
    }

    fn paint_w(&self, c: &mut Canvas, s: f32, o: (f32, f32), w: &W, hot: bool) {
        let f = &self.fonts;
        let [x, y, ww, hh] = [(w.r[0] - o.0) * s, (w.r[1] - o.1) * s, w.r[2] * s, w.r[3] * s];
        let base = y + hh * 0.5 + 8.0 * s;
        let col = if hot || w.on { LIT } else { DIM };
        let edge = [GOLD[0], GOLD[1], GOLD[2], if hot { 0.9 } else { 0.35 }];
        let fit = |face: Face, size: f32, t: &str, room: f32| {
            let m = Canvas::measure(f, face, size, t);
            if m > room { size * room / m } else { size }
        };
        match w.kind {
            Kind::Head => {
                if w.act != Act::None {
                    c.rrect(x, y, ww, hh, 8.0 * s, if w.on { ON } else if hot { HOVER } else { [0.0; 4] });
                    let z = fit(Face::Cinzel, 34.0 * s, &w.name, ww - 30.0 * s);
                    shadowed(c, f, Face::Cinzel, z, x + ww / 2.0, y + hh * 0.5 + 12.0 * s, &w.name, GOLD);
                } else {
                    let z = fit(Face::Cinzel, 25.0 * s, &w.name, ww);
                    c.text(f, Face::Cinzel, z, x + 4.0 * s, base + 2.0 * s, &w.name, GOLD);
                }
            }
            Kind::Text => drop(c.text(f, Face::Belleza, 22.0 * s, x + 4.0 * s, base - 1.0 * s, &w.name, NOTE)),
            Kind::Button | Kind::Main => {
                let fill = if hot { HOVER } else if w.on { ON } else if w.kind == Kind::Main { [0.27, 0.19, 0.07, 0.95] } else { BOX };
                c.rrect(x, y, ww, hh, 7.0 * s, fill);
                c.rrect_line(x, y, ww, hh, 7.0 * s, (1.5 * s).max(1.0), if w.kind == Kind::Main && !hot { [GOLD[0], GOLD[1], GOLD[2], 0.7] } else { edge });
                let col = if w.kind == Kind::Main { GOLD } else { col };
                if w.value.is_empty() {
                    let z = fit(Face::Belleza, 25.0 * s, &w.name, ww - 12.0 * s);
                    c.text_centred(f, Face::Belleza, z, x + ww / 2.0, base, &w.name, col);
                } else {
                    // A wave: its number over how many fight in it.
                    c.text_centred(f, Face::Belleza, 22.0 * s, x + ww / 2.0, y + 23.0 * s, &w.name, col);
                    let n: usize = w.value.parse().unwrap_or(0);
                    let step = (8.0 * s).min((ww - 10.0 * s) / n.max(1) as f32);
                    for i in 0..n {
                        c.ellipse(x + ww / 2.0 + (i as f32 - (n as f32 - 1.0) / 2.0) * step, y + 39.0 * s, 2.8 * s, 2.8 * s, RED);
                    }
                }
            }
            Kind::Line => {
                let tall = w.r[3] > 80.0;
                if hot || w.on || self.screen != Screen::Edit {
                    c.rrect(x, y, ww, hh, 6.0 * s, if hot { HOVER } else if w.on { ON } else { BOX });
                }
                if tall {
                    c.text(f, Face::Cinzel, 30.0 * s, x + 24.0 * s, y + 42.0 * s, &w.name, if hot { LIT } else { GOLD });
                    c.text(f, Face::Belleza, 25.0 * s, x + 24.0 * s, y + 75.0 * s, &w.value, NOTE);
                } else if w.value.is_empty() {
                    let z = fit(Face::Belleza, 25.0 * s, &w.name, ww - 20.0 * s);
                    c.text(f, Face::Belleza, z, x + 12.0 * s, base, &w.name, col);
                } else {
                    c.text(f, Face::Belleza, fit(Face::Belleza, 25.0 * s, &w.name, ww * 0.6), x + 12.0 * s, base, &w.name, col);
                    c.text_right(f, Face::Belleza, fit(Face::Belleza, 23.0 * s, &w.value, ww * 0.5), x + ww - 12.0 * s, base, &w.value, if self.screen == Screen::Edit { LIT } else { NOTE });
                }
            }
            Kind::Row => {
                if hot {
                    c.rrect(x, y, ww, hh, 6.0 * s, HOVER);
                }
                c.text(f, Face::Belleza, 23.0 * s, x + 8.0 * s, base, &w.name, if hot { LIT } else { DIM });
                let (l, r) = (x + ww * 0.42, x + ww - 14.0 * s);
                let my = y + hh / 2.0;
                let a = 6.0 * s;
                let g = if hot { GOLD } else { [GOLD[0], GOLD[1], GOLD[2], 0.5] };
                c.triangle((l, my), (l + a, my - a), (l + a, my + a), g);
                c.triangle((r, my), (r - a, my - a), (r - a, my + a), g);
                let z = fit(Face::Belleza, 23.0 * s, &w.value, r - l - 24.0 * s);
                c.text_centred(f, Face::Belleza, z, (l + r) / 2.0, base, &w.value, LIT);
            }
        }
    }

    /// The place from above. Kept until the view changes: marks are drawn
    /// on a copy.
    fn paint_map(&mut self, w: u32, h: u32, s: f32) -> Canvas {
        use std::hash::{Hash, Hasher};
        let mut hs = std::collections::hash_map::DefaultHasher::new();
        (w, h, format!("{:?}", self.view)).hash(&mut hs);
        let key = hs.finish();
        self.rejoin();
        if self.base.as_ref().is_none_or(|b| b.0 != key) {
            self.base = Some((key, self.paint_ground(w, h)));
        }
        let mut c = self.base.as_ref().expect("map").1.copy();
        let r = self.map_rect();
        let at = |p: (f32, f32)| ((p.0 - r[0]) * s, (p.1 - r[1]) * s);
        let f = &self.fonts;
        let size = self.mark_size() * s;
        // The other waves, faintly.
        for (i, wv) in self.arena.waves.iter().enumerate().filter(|(i, _)| *i != self.wave) {
            for x in &wv.fighters {
                let p = at(self.to_screen(x.spot.at[0], x.spot.at[2]));
                c.ellipse_line(p.0, p.1, size * 0.6, size * 0.6, (1.5 * s).max(1.0), [0.1, 0.05, 0.02, 0.45]);
                c.text_centred(f, Face::Belleza, size * 0.9, p.0, p.1 + size * 0.3, &(i + 1).to_string(), [0.1, 0.05, 0.02, 0.5]);
            }
        }
        let hover = self.mark_hover();
        for (m, q) in self.marks() {
            let p = at(self.to_screen(q.at[0], q.at[2]));
            if p.0 < -40.0 || p.1 < -40.0 || p.0 > w as f32 + 40.0 || p.1 > h as f32 + 40.0 {
                continue;
            }
            let chosen = self.sel == Some(m);
            self.mark(&mut c, s, p, size, m, self.angle(q.turn), chosen, hover == Some(m));
        }
        if let Some(q) = self.handle() {
            let p = at(q);
            c.ellipse(p.0, p.1, 7.0 * s, 7.0 * s, [0.0, 0.0, 0.0, 0.8]);
            c.ellipse(p.0, p.1, 5.0 * s, 5.0 * s, GOLD);
        }
        // The brush under the pointer.
        if let Some((_, n)) = self.brush.and_then(|b| self.palette.get(b)) {
            if inside(r, self.pointer) && hover.is_none() {
                let p = at(self.pointer);
                let wd = self.to_world(self.pointer);
                let ok = self.ground.near(wd[0], wd[1], 60.0).is_some();
                c.ellipse_line(p.0, p.1, size, size, (2.0 * s).max(1.0), if ok { GOLD } else { RED });
                if !ok {
                    c.line((p.0 - size * 0.7, p.1 - size * 0.7), (p.0 + size * 0.7, p.1 + size * 0.7), 2.0 * s, RED);
                }
                shadowed(&mut c, f, Face::Belleza, 22.0 * s, p.0, p.1 + size + 24.0 * s, n, LIT);
            }
        }
        c
    }

    #[allow(clippy::too_many_arguments)]
    fn mark(&self, c: &mut Canvas, s: f32, p: (f32, f32), size: f32, m: Sel, a: f32, chosen: bool, hover: bool) {
        let f = &self.fonts;
        let dark = [0.05, 0.03, 0.02, 0.95];
        let ring = if chosen { GOLD } else if hover { LIT } else { dark };
        let t = if chosen || hover { 3.0 * s } else { 2.0 * s };
        let label;
        match m {
            Sel::Fighter(i) => {
                let x = &self.arena.waves[self.wave].fighters[i];
                let col = [RED, BLUE, PURPLE][x.side as usize];
                // The nose: which way they face.
                let tip = (p.0 + a.cos() * size * 1.55, p.1 + a.sin() * size * 1.55);
                let wing = |d: f32| (p.0 + (a + d).cos() * size * 0.98, p.1 + (a + d).sin() * size * 0.98);
                c.triangle(tip, wing(0.6), wing(-0.6), ring);
                c.ellipse(p.0, p.1, size + t, size + t, ring);
                c.ellipse(p.0, p.1, size, size, col);
                if x.champion {
                    c.ellipse_line(p.0, p.1, size * 0.86, size * 0.86, 2.5 * s, GOLD);
                }
                let n = cat::body_name(x.body).unwrap_or("?");
                c.text_centred(f, Face::Cinzel, size * 1.1, p.0, p.1 + size * 0.38, &n[..1], LIT);
                label = match x.right.and_then(cat::weapon_name) {
                    Some(w) => format!("{n}, {w}"),
                    None => n.to_string(),
                };
            }
            Sel::Item(i) => {
                let x = &self.arena.items[i];
                let z = size * 0.8;
                match x.what {
                    What::Weapon(id) => {
                        gem(c, p, z + t * 1.4, ring);
                        gem(c, p, z, if cat::is_food(id) { rgb(0x5f9a4a, 1.0) } else { rgb(0xd9d2c4, 1.0) });
                    }
                    What::Crate(_) => {
                        c.rect(p.0 - z - t, p.1 - z - t, 2.0 * (z + t), 2.0 * (z + t), ring);
                        c.rect(p.0 - z, p.1 - z, 2.0 * z, 2.0 * z, rgb(0x9a6b35, 1.0));
                        c.line((p.0 - z, p.1 - z), (p.0 + z, p.1 + z), 2.0 * s, dark);
                        c.line((p.0 - z, p.1 + z), (p.0 + z, p.1 - z), 2.0 * s, dark);
                    }
                    What::Object(_) => {
                        c.rrect(p.0 - z - t, p.1 - z - t, 2.0 * (z + t), 2.0 * (z + t), 4.0 * s, ring);
                        c.rrect(p.0 - z, p.1 - z, 2.0 * z, 2.0 * z, 4.0 * s, rgb(0x6f6a62, 1.0));
                        c.line(p, (p.0 + a.cos() * z * 1.6, p.1 + a.sin() * z * 1.6), 3.0 * s, LIT);
                    }
                }
                label = what_name(&x.what).1;
            }
            Sel::Start => {
                let tip = (p.0 + a.cos() * size * 1.7, p.1 + a.sin() * size * 1.7);
                let wing = |d: f32| (p.0 + (a + d).cos() * size, p.1 + (a + d).sin() * size);
                c.triangle(tip, wing(0.6), wing(-0.6), GOLD);
                c.ellipse(p.0, p.1, size + t, size + t, if chosen || hover { LIT } else { dark });
                c.ellipse(p.0, p.1, size, size, rgb(0x2f2418, 1.0));
                c.ellipse_line(p.0, p.1, size * 0.85, size * 0.85, 2.5 * s, GOLD);
                c.text_centred(f, Face::Cinzel, size * 1.1, p.0, p.1 + size * 0.38, "P", GOLD);
                label = "Players start here".into();
            }
        }
        if chosen || hover || (self.view.zoom > 0.6 && self.brush.is_none()) {
            shadowed(c, f, Face::Belleza, 22.0 * s, p.0, p.1 - size - 14.0 * s, &label, LIT);
        }
    }

    fn paint_ground(&self, w: u32, h: u32) -> Canvas {
        let mut c = Canvas::new(w, h);
        let r = self.map_rect();
        let g = &self.ground;
        let (lo, hi) = (0..g.h).flat_map(|j| (0..g.w).filter_map(move |i| g.cell(i, j))).fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
        let span = (hi - lo).max(400.0);
        let cell = |p: [f32; 2]| ((p[0] - g.x0) / Ground::CELL - 0.5, (p[1] - g.z0) / Ground::CELL - 0.5);
        let get = |i: i32, j: i32| if i < 0 || j < 0 { None } else { g.cell(i as usize, j as usize) };
        c.fill_with(|x, y| {
            let p = self.to_world((x * r[2] + r[0], y * r[3] + r[1]));
            let (u, v) = cell(p);
            let (i, j) = (u.floor(), v.floor());
            let (fu, fv) = (u - i, v - j);
            let (i, j) = (i as i32, j as i32);
            // How much of the four cells around is floor, and how high.
            let (mut a, mut y, mut n) = (0.0, 0.0, 0.0);
            for (di, dj, k) in [(0, 0, (1.0 - fu) * (1.0 - fv)), (1, 0, fu * (1.0 - fv)), (0, 1, (1.0 - fu) * fv), (1, 1, fu * fv)] {
                if let Some(q) = get(i + di, j + dj) {
                    a += k;
                    y += q * k;
                    n += k;
                }
            }
            let out = [0.045, 0.033, 0.022, 0.985];
            // Close to the edge of the floor: a dark rim, then a pale one.
            if a < 0.5 {
                let e = (a / 0.5).clamp(0.0, 1.0);
                return [out[0] + 0.10 * e, out[1] + 0.07 * e, out[2] + 0.04 * e, 0.985];
            }
            let y = y / n;
            // Slopes catch the light.
            let slope = match (get(i - 1, j), get(i + 1, j), get(i, j - 1), get(i, j + 1)) {
                (Some(a), Some(b), Some(c), Some(d)) => ((a - b) + (c - d)).clamp(-60.0, 60.0) / 60.0 * 0.12,
                _ => 0.0,
            };
            let t = (y - lo) / span;
            let grain = noise(p[0] / 9.0, p[1] / 9.0) * 0.035 + noise(p[0] / 120.0, p[1] / 120.0) * 0.05;
            let k = (0.78 + 0.30 * t + slope + grain - 0.04) * (0.72 + 0.28 * ((a - 0.5) * 2.0).min(1.0));
            // Closed off from the players: cold stone.
            if !self.reached([p[0], 0.0, p[1]]) {
                return [0.40 * k, 0.41 * k, 0.43 * k, 0.985];
            }
            [0.70 * k, 0.56 * k, 0.37 * k, 0.985]
        });
        c
    }
}

// --- Small things ------------------------------------------------------------

fn read(p: &Path) -> Result<Arena, String> {
    let n = std::fs::metadata(p).map_err(|e| e.to_string())?.len();
    if n > file::MAX_FILE as u64 {
        return Err("the file is too big".into());
    }
    let b = std::fs::read(p).map_err(|e| e.to_string())?;
    Arena::parse(&String::from_utf8_lossy(&b))
}

/// Written beside, then moved over: a crash never leaves half a file.
fn write(p: &Path, a: &Arena) -> std::io::Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    let t = p.with_extension("tmp");
    std::fs::write(&t, a.print())?;
    std::fs::rename(&t, p)
}

fn inside(r: [f32; 4], p: (f32, f32)) -> bool {
    p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3]
}

fn wrap(t: i32) -> i16 {
    ((t + 2048).rem_euclid(4096) - 2048) as i16
}

/// The turn that faces along world x, z.
fn turn_to(x: f32, z: f32) -> i16 {
    wrap((x.atan2(z) * 4096.0 / std::f32::consts::TAU).round() as i32)
}

fn yes(b: bool) -> String {
    if b { "Yes" } else { "No" }.into()
}

fn clock(s: u32) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

/// The choice after `x` (`d` = 1) or before it, round and round.
fn next<T: Clone + PartialEq>(v: &[T], x: &T, d: i32) -> T {
    match v.iter().position(|y| y == x) {
        Some(i) => v[(i as i32 + d).rem_euclid(v.len() as i32) as usize].clone(),
        None => v.first().unwrap_or(x).clone(),
    }
}

/// The next number of a rising list, stopping at its ends.
fn near_step(v: &[u16], x: u16, d: i32) -> u16 {
    if d > 0 { v.iter().copied().find(|y| *y > x) } else { v.iter().rev().copied().find(|y| *y < x) }.unwrap_or(x)
}

/// The looks a body has in the place.
fn looks(t: &Tables, body: u8) -> Vec<u8> {
    let mut v: Vec<u8> = t.fighters.iter().filter(|e| e.bytes[1] == 2 && e.bytes[2] == body).map(|e| e.bytes[3]).filter(|l| *l < 4).collect();
    v.sort_unstable();
    v.dedup();
    v
}

fn look_word(body: u8, look: u8) -> String {
    let n = cat::fighter_name(body, look).unwrap_or("As made");
    let n = n.split_once(", ").map_or(n, |x| x.1);
    let mut c = n.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

fn hands(l: &Loaded, left: bool) -> Vec<Option<u8>> {
    let ok = |id: &u8| cat::weapon_name(*id).is_some() && !cat::is_food(*id) && *id != 9 && (left == cat::is_shield(*id) || (left && matches!(id, 0 | 1 | 2 | 6 | 184)));
    std::iter::once(None).chain(l.weapons.iter().filter(|i| ok(i)).map(|i| Some(*i))).collect()
}

fn armour(l: &Loaded, slot: usize, body: u8) -> Vec<Option<u8>> {
    std::iter::once(None).chain(cat::ARMOUR[slot].iter().filter(|a| a.2 == (body == 0) && l.weapons.contains(&a.0)).map(|a| Some(a.0))).collect()
}

/// Weapons and food that can lie about.
fn things(l: &Loaded) -> Vec<u8> {
    l.weapons.iter().copied().filter(|i| cat::weapon_name(*i).is_some()).collect()
}

fn what_name(w: &What) -> (&'static str, String) {
    let n = |id: u8| cat::weapon_name(id).unwrap_or("Something");
    match w {
        What::Weapon(id) if cat::is_food(*id) => ("Food", n(*id).into()),
        What::Weapon(id) => ("Weapon", n(*id).into()),
        What::Crate(id) => ("Crate", format!("Crate: {}", n(*id))),
        What::Object(b) => {
            let n = cat::object_name(b[0]).unwrap_or("Object");
            (n, n.into())
        }
    }
}

/// The place is up (its fighters and weapons can be read).
pub fn arrived(h: &MakerHandle) -> bool {
    maker::lock(h).tables.is_some()
}

fn palette(t: &Tables, l: &Loaded, tab: Tab) -> Vec<(Brush, String)> {
    let mut v = Vec::new();
    match tab {
        Tab::Fighters => {
            for &body in l.fighters.iter().filter(|b| cat::body_name(**b).is_some()) {
                for look in looks(t, body) {
                    // As the game's own files dress that one.
                    let Some(e) = t.fighters.iter().filter(|e| e.bytes[1] == 2 && e.bytes[2] == body && e.bytes[3] == look).max_by_key(|e| (e.bytes[4] != 0, e.bytes[6] > 0, std::cmp::Reverse(e.at))) else { continue };
                    let b = &e.bytes;
                    let has = |n: usize, at: usize| (b[n] > 0).then(|| b[at + 2]).filter(|i| l.weapons.contains(i));
                    let mut f = Fighter {
                        body,
                        look,
                        right: has(6, 0x20),
                        left: has(7, 0x30),
                        armour: [has(8, 0x40), has(9, 0x50), has(0xe, 0x60), has(0xa, 0x70)],
                        ..Default::default()
                    };
                    if f.right.is_none() && body != 0x0f {
                        f.right = hands(l, false).into_iter().flatten().next();
                    }
                    v.push((Brush::Fighter(f), cat::fighter_name(body, look).unwrap_or("Fighter").to_string()));
                }
            }
        }
        Tab::Weapons => {
            let mut ids = things(l);
            ids.sort_by_key(|i| (cat::is_food(*i), cat::is_shield(*i)));
            v.extend(ids.into_iter().map(|i| (Brush::What(What::Weapon(i)), cat::weapon_name(i).unwrap_or("").to_string())));
        }
        Tab::Things => {
            v.push((Brush::Start, "Players start here".into()));
            let ids = things(l);
            if t.objects.iter().any(|e| maker::CRATES.contains(&e.bytes[1]) && l.objects.contains(&e.bytes[1])) {
                let food = ids.iter().copied().find(|i| cat::is_food(*i)).or(ids.first().copied());
                v.extend(food.map(|i| (Brush::What(What::Crate(i)), "Wooden crate".to_string())));
            }
            let mut seen: Vec<u8> = Vec::new();
            for e in t.objects.iter().filter(|e| l.objects.contains(&e.bytes[1])) {
                let Some(n) = cat::object_name(e.bytes[1]) else { continue };
                if seen.contains(&e.bytes[1]) {
                    continue;
                }
                seen.push(e.bytes[1]);
                v.push((Brush::What(What::Object(e.bytes[1..8].try_into().expect("7 bytes"))), n.to_string()));
            }
        }
    }
    v
}

fn bar(c: &mut Canvas, r: [f32; 4], top: usize, rows: usize, n: usize) {
    c.rect(r[0], r[1], r[2], r[3], [1.0, 1.0, 1.0, 0.06]);
    let k = r[3] / n.max(1) as f32;
    c.rect(r[0], r[1] + k * top as f32, r[2], k * rows as f32, [GOLD[0], GOLD[1], GOLD[2], 0.6]);
}

/// A diamond in one piece.
fn gem(c: &mut Canvas, p: (f32, f32), r: f32, col: Rgba) {
    c.sdf(p.0 - r - 1.0, p.1 - r - 1.0, p.0 + r + 1.0, p.1 + r + 1.0, col, |x, y| ((x - p.0).abs() + (y - p.1).abs() - r) * std::f32::consts::FRAC_1_SQRT_2);
}

/// The controller's pointer: a small gold arrow, its tip at the corner.
fn draw_pointer(c: &mut Canvas, s: f32) {
    let k = |x: f32, y: f32| (x * s, y * s);
    c.triangle(k(0.0, 0.0), k(0.0, 30.0), k(21.0, 21.0), [0.0, 0.0, 0.0, 0.9]);
    c.triangle(k(2.5, 5.5), k(2.5, 25.0), k(16.5, 19.5), GOLD);
}

/// Smooth value noise, 0..1.
fn noise(x: f32, y: f32) -> f32 {
    let h = |i: i32, j: i32| {
        let n = (i as u32).wrapping_mul(0x27d4_eb2d) ^ (j as u32).wrapping_mul(0x1656_67b1);
        let n = (n ^ (n >> 15)).wrapping_mul(0x85eb_ca6b);
        ((n ^ (n >> 13)) & 0xffff) as f32 / 65535.0
    };
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (x - i, y - j);
    let (i, j) = (i as i32, j as i32);
    let a = h(i, j) * (1.0 - u) + h(i + 1, j) * u;
    let b = h(i, j + 1) * (1.0 - u) + h(i + 1, j + 1) * u;
    a * (1.0 - v) + b * v
}

#[cfg(test)]
mod tests {
    use super::*;
    use sor_machine::arena_catalog::Entry;

    fn entry(body: u8, look: u8, weapon: u8, style: u8) -> Entry {
        let mut bytes = vec![0u8; 0x90];
        (bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[0x22]) = (2, body, look, 1, style, 1, weapon);
        Entry { at: 0x100, bytes, file: 0, level: 0, spots: vec![] }
    }

    /// An editor over an open square of sand, as if the place were up.
    fn editor() -> Editor {
        let slab = |x0: f32, z0: f32, x1: f32, z1: f32| {
            let n = [0.0, 1.0, 0.0];
            let v = [[x0, 0.0, z0], [x1, 0.0, z0], [x1, 0.0, z1], [x0, 0.0, z1]];
            [sor_machine::minimap::Tri { v: [v[0], v[1], v[2]], n }, sor_machine::minimap::Tri { v: [v[0], v[2], v[3]], n }]
        };
        let mut e = Editor::new(std::env::temp_dir().join(format!("sor-arena-{}-{:?}", std::process::id(), std::thread::current().id())));
        e.screen = Screen::Edit;
        e.tables = Some(Arc::new(Tables { fighters: vec![entry(1, 0, 0, 9), entry(3, 0, 12, 0x20), entry(0, 2, 4, 5)], ..Default::default() }));
        e.loaded = Loaded { fighters: vec![0, 1, 3], weapons: vec![0, 4, 12, 37, 48, 54, 66], objects: vec![] };
        let from = [[1000.0, 0.0, 1000.0]];
        e.set_ground(Ground::build(&slab(0.0, 0.0, 2000.0, 3000.0), &from), &from);
        e.fill_palette();
        e
    }

    fn click(e: &mut Editor, p: (f32, f32)) {
        e.pointer = p;
        let ws = e.layout();
        match ws.iter().rev().find(|w| w.act != Act::None && w.has(p)) {
            Some(w) => match w.act {
                Act::Brush(i) => (e.brush, e.sel) = (Some(i), None),
                Act::Step(q) => e.step(q, 1),
                a => panic!("{a:?}"),
            },
            None => {
                e.press_map();
                e.release();
            }
        }
    }

    #[test]
    fn map_and_world_agree() {
        for lying in [false, true] {
            let mut e = editor();
            e.view.lying = lying;
            for q in [[100.0, 200.0], [1900.0, 2900.0], [1000.0, 1500.0]] {
                let p = e.to_screen(q[0], q[1]);
                let w = e.to_world(p);
                assert!((w[0] - q[0]).abs() < 0.1 && (w[1] - q[1]).abs() < 0.1, "{q:?} {w:?}");
            }
            // Facing: a step the way a turn faces moves the mark that way.
            for t in [0i16, 512, 1024, -2048, -700] {
                let a = t as f32 * std::f32::consts::TAU / 4096.0;
                let (p, q) = (e.to_screen(1000.0, 1500.0), e.to_screen(1000.0 + a.sin() * 100.0, 1500.0 + a.cos() * 100.0));
                let s = (q.1 - p.1).atan2(q.0 - p.0);
                assert!(((s - e.angle(t)).sin()).abs() < 1e-3 && (s - e.angle(t)).cos() > 0.9);
                assert_eq!(turn_to(a.sin(), a.cos()), t);
            }
        }
    }

    #[test]
    fn placing_moving_undoing() {
        let mut e = editor();
        assert_eq!(e.palette.len(), 3);
        let amazon = e.palette.iter().position(|p| p.1.starts_with("Amazon")).unwrap();
        e.brush = Some(amazon);
        let p = e.to_screen(500.0, 700.0);
        click(&mut e, p);
        let f = e.arena.waves[0].fighters[0].clone();
        assert_eq!((f.body, f.right), (3, Some(12)));
        assert!((f.spot.at[0] - 500.0).abs() < 1.0 && (f.spot.at[2] - 700.0).abs() < 1.0);
        // Off the sand: nothing placed, nothing to undo for it.
        let n = e.undo.len();
        e.pointer = e.to_screen(-600.0, 700.0);
        e.press_map();
        e.release();
        assert_eq!((e.arena.fighters(), e.undo.len()), (1, n));
        // Drag it.
        e.brush = None;
        e.pointer = p;
        e.press_map();
        e.pointer = e.to_screen(900.0, 1700.0);
        e.release();
        let at = e.arena.waves[0].fighters[0].spot.at;
        assert!((at[0] - 900.0).abs() < 25.0 && (at[2] - 1700.0).abs() < 25.0, "{at:?}");
        assert!(e.stale);
        e.undo();
        assert_eq!(e.arena.waves[0].fighters[0].spot, f.spot);
        // Touching without moving is not a step to undo.
        let n = e.undo.len();
        e.pointer = p;
        e.press_map();
        e.release();
        assert_eq!((e.sel, e.undo.len()), (Some(Sel::Fighter(0)), n));
        e.copy_sel();
        assert_eq!(e.arena.fighters(), 2);
        e.drop_sel();
        e.undo();
        e.undo();
        e.undo();
        assert_eq!(e.arena.fighters(), 0);
    }

    #[test]
    fn every_line_steps_round_and_stays_readable() {
        let mut e = editor();
        e.brush = Some(0);
        let p = e.to_screen(500.0, 700.0);
        click(&mut e, p);
        for sel in [Some(Sel::Fighter(0)), None] {
            e.sel = sel;
            for w in e.layout() {
                if let Act::Step(p) = w.act {
                    let before = e.arena.clone();
                    e.step(p, 1);
                    let after = e.arena.clone();
                    e.step(p, -1);
                    // A body with one look, or no such armour here, stays.
                    if after != before && !matches!(p, Prop::Turn | Prop::Right | Prop::Side) {
                        assert_eq!(e.arena, before, "{p:?}");
                    }
                }
            }
        }
        // Whatever the panel makes, the file can hold.
        for i in 0..40 {
            for p in [Prop::Look, Prop::Right, Prop::Left, Prop::Armour(0), Prop::Side, Prop::Life, Prop::Champion, Prop::Turn] {
                e.sel = Some(Sel::Fighter(0));
                e.step(p, if i % 3 == 0 { -1 } else { 1 });
            }
            for p in [Prop::Sky, Prop::Win, Prop::Seconds, Prop::When] {
                e.sel = None;
                e.step(p, 1);
            }
            assert_eq!(Arena::parse(&e.arena.print()).as_ref(), Ok(&e.arena));
        }
    }

    #[test]
    fn files_are_kept_renamed_and_brought_in() {
        let mut e = editor();
        let dir = e.dir.clone();
        let _ = std::fs::remove_dir_all(&dir);
        e.save();
        assert!(!dir.exists(), "an empty arena makes no file");
        e.brush = Some(0);
        let p = e.to_screen(500.0, 700.0);
        click(&mut e, p);
        e.arena.name = "The Pit".into();
        e.save();
        assert!(dir.join("The Pit.arena").exists());
        e.arena.name = "Blood: and/sand".into();
        e.save();
        assert!(!dir.join("The Pit.arena").exists() && dir.join("Blood_ and_sand.arena").exists());
        // A friend's file of the same name does not take its place.
        let from = dir.join("mail");
        std::fs::create_dir_all(&from).unwrap();
        std::fs::write(from.join("x.ARENA"), e.arena.print()).unwrap();
        std::fs::write(from.join("bad.arena"), "nonsense").unwrap();
        assert!(e.dropped(&from.join("x.ARENA")).unwrap().contains("added"));
        assert!(e.dropped(&from.join("bad.arena")).unwrap().contains("could not"));
        assert_eq!(e.dropped(&from.join("x.png")), None);
        e.refresh(None);
        assert_eq!(e.list.len(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_dpad_reaches_everything() {
        for screen in [Screen::List, Screen::Places, Screen::Edit] {
            let mut e = editor();
            e.brush = None;
            e.screen = screen;
            e.list = (0..5).map(|i| Saved { path: format!("{i}.arena").into(), arena: Ok(Arena { name: format!("Arena {i}"), ..Default::default() }) }).collect();
            let ws = e.layout();
            let mut seen = vec![false; ws.len()];
            let mut todo = vec![(960.0, 540.0)];
            while let Some(p) = todo.pop() {
                for d in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                    e.pointer = p;
                    e.hop(&ws, d);
                    if let Some(i) = ws.iter().rposition(|w| w.act != Act::None && w.has(e.pointer)) {
                        if !std::mem::replace(&mut seen[i], true) {
                            todo.push(e.pointer);
                        }
                    }
                }
            }
            let missed: Vec<_> = ws.iter().zip(&seen).filter(|(w, s)| w.act != Act::None && !**s).map(|(w, _)| w.name.clone()).collect();
            assert!(missed.is_empty(), "{screen:?}: {missed:?}");
        }
    }

    /// `SOR_MENU_SHOTS=dir SOR_ARENA_RAM=ram71.bin SOR_ARENA=f.arena cargo
    /// test -p reforged arena_editor_shots -- --ignored`
    #[test]
    #[ignore]
    fn arena_editor_shots() {
        let Some(dir) = std::env::var_os("SOR_MENU_SHOTS") else { return };
        let (w, h) = crate::ui::shot_size();
        let shot = |e: &mut Editor, name: &str| {
            e.painted = [0; LAYERS];
            let mut all = Canvas::new(w, h);
            all.rect(0.0, 0.0, w as f32, h as f32, [0.25, 0.22, 0.2, 1.0]);
            let mut px: Vec<u8> = all.bytes();
            let t = std::time::Instant::now();
            let all = e.paint(w, h);
            println!("{name}: painted in {:?}", t.elapsed());
            let t = std::time::Instant::now();
            let n: usize = all.iter().map(|a| a.1.bytes().len()).sum();
            println!("{name}: {} MB of bytes in {:?}", n >> 20, t.elapsed());
            for (l, c, x, y) in all {
                let (x, y) = if l == POINT { e.pointer_px() } else { (x, y) };
                let b = c.bytes();
                for j in 0..c.h.min(h - y) {
                    for i in 0..c.w.min(w - x) {
                        let (s, d) = (((j * c.w + i) * 4) as usize, (((y + j) * w + x + i) * 4) as usize);
                        let a = b[s + 3] as u32;
                        for k in 0..3 {
                            px[d + k] = (b[s + k] as u32 + px[d + k] as u32 * (255 - a) / 255).min(255) as u8;
                        }
                    }
                }
            }
            let file = std::fs::File::create(std::path::Path::new(&dir).join(name)).unwrap();
            let mut p = png::Encoder::new(std::io::BufWriter::new(file), w, h);
            p.set_color(png::ColorType::Rgba);
            p.set_depth(png::BitDepth::Eight);
            p.write_header().unwrap().write_image_data(&px).unwrap();
        };
        let mut e = editor();
        e.size = (w, h);
        let ram = std::fs::read(std::env::var("SOR_ARENA_RAM").expect("SOR_ARENA_RAM")).unwrap();
        let (t, l) = maker::from_ram(&ram);
        (e.tables, e.loaded) = (Some(Arc::new(t)), l);
        let from = arena_ground::seeds(&ram);
        e.set_ground(Ground::build(&sor_machine::minimap::level(&ram), &from), &from);
        e.fill_palette();
        if let Ok(f) = std::env::var("SOR_ARENA") {
            e.arena = read(Path::new(&f)).unwrap();
        }
        e.pointer = (20.0, 500.0);
        shot(&mut e, "editor.png");
        e.sel = Some(Sel::Fighter(0));
        e.pointer = (e.width() - 200.0, 262.0);
        shot(&mut e, "editor-fighter.png");
        e.by_pad = true;
        e.sel = None;
        e.act_tab(Tab::Things);
        e.brush = Some(1);
        let r = e.map_rect();
        e.pointer = (r[0] + r[2] * 0.42, r[1] + r[3] * 0.4);
        e.zoom(2.2, e.pointer);
        shot(&mut e, "editor-zoom.png");
        e.screen = Screen::Places;
        e.pointer = (960.0, 420.0);
        shot(&mut e, "places.png");
        e.screen = Screen::List;
        let other = Arena { name: "Snow and Steel".into(), author: "Marcus".into(), place: 0x107, sky: Sky::Snow, win: Win::Survive(180), ..e.arena.clone() };
        e.list = vec![
            Saved { path: "a.arena".into(), arena: Ok(e.arena.clone()) },
            Saved { path: "b.arena".into(), arena: Ok(other) },
            Saved { path: "broken.arena".into(), arena: Err("line 4: unknown weather".into()) },
        ];
        e.pick = 1;
        shot(&mut e, "list.png");
        e.screen = Screen::Try;
        e.status = (Phase::Fight, 2, 3, None, 40);
        shot(&mut e, "try.png");
    }

    impl Editor {
        fn act_tab(&mut self, t: Tab) {
            self.tab = t;
            self.fill_palette();
        }
    }
}
