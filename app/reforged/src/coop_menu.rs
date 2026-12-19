//! Co-op from the title: the "Co-op" line under the game's own menu, the
//! co-op screen it opens, and the wave banner of Survive Together.
//!
//! The game side is in `sor_machine::coop_title` (the line in the game's
//! list, the confirm it swallows, New Game picked for a mode) and
//! `sor_machine::coop_modes` (the waves). A mode starts as a new game:
//! Story Together from the story's start, Survive Together in the first
//! arena (the debug tools' start point, `sor_machine::debug`). Player 2
//! sits down with Start on a second controller, as with the F1 option.
//! Back on the title, the mode ends.
//!
//! Everything is drawn here (16:9, PC fonts); the game's title keeps its
//! own look. Off (F1 > Controller > "Co-op on the title menu") = the
//! game's title untouched.

use sor_machine::coop_look::{self, LookHandle};
use sor_machine::coop_modes::{self, Mode, ModeHandle};
use sor_machine::coop_stats::{self, StatsHandle};
use sor_machine::coop_title::{self, Line, TitleHandle};
use sor_machine::Machine;
use sor_platform::pad::PadInput;

use crate::gamepad::{Assign, Device};
use crate::input::btn;
use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

/// One device as the assign screen sees it this frame.
#[derive(Debug, Clone)]
pub struct DevIn {
    pub dev: Device,
    pub name: String,
    /// PS2 buttons by position (Cross = bottom face button / Space).
    pub buttons: u16,
}

/// The assign screen: who plays with what.
struct AssignScreen {
    item: Item,
    /// Seats in order, no gaps: (device, name, colour in `COLOURS`).
    seats: Vec<(Device, String, u8)>,
    prev: Vec<(Device, u16)>,
}

impl AssignScreen {
    fn need(&self) -> usize {
        if self.item == Item::Versus {
            2
        } else {
            1
        }
    }

    fn view(&self) -> AssignView {
        let mut names: [Option<String>; 4] = Default::default();
        let mut colours = [0u8; 4];
        for (k, (_, n, c)) in self.seats.iter().enumerate().take(4) {
            names[k] = Some(n.clone());
            colours[k] = *c;
        }
        AssignView { item: self.item, names, colours, ready: self.seats.len() >= self.need() }
    }
}

/// What the assign screen shows.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AssignView {
    pub item: Item,
    pub names: [Option<String>; 4],
    /// Each seat's armour colour (`COLOURS` index).
    pub colours: [u8; 4],
    pub ready: bool,
}

/// Armour colours a player can pick (name, RGB). 0 = the game's own.
pub const COLOURS: [(&str, u32); 9] = [
    ("Original", 0),
    ("Blue", 0x2a6cff),
    ("Red", 0xe03030),
    ("Green", 0x30c040),
    ("Gold", 0xe8c020),
    ("Purple", 0x9a48e8),
    ("Cyan", 0x30d0d8),
    ("White", 0xe8e4dc),
    ("Black", 0x383838),
];

/// The colour a new seat gets: the first (after Original) nobody has.
fn free_colour(seats: &[(Device, String, u8)]) -> u8 {
    (1..COLOURS.len() as u8).find(|c| !seats.iter().any(|s| s.2 == *c)).unwrap_or(1)
}

/// RGB 0..1 of a colour index (None = the game's own).
pub fn colour_rgb(i: u8) -> Option<[f32; 3]> {
    let x = COLOURS.get(i as usize).map_or(0, |c| c.1);
    (i != 0 && x != 0).then(|| [(x >> 16 & 255) as f32 / 255.0, (x >> 8 & 255) as f32 / 255.0, (x & 255) as f32 / 255.0])
}

/// A colour for text and cards (Original = the menu's gold).
pub fn colour_rgba(i: u8) -> Rgba {
    match colour_rgb(i) {
        Some(c) => [c[0], c[1], c[2], 1.0],
        None => GOLD,
    }
}

/// What the screen does with one frame of a device's buttons. Pure, for
/// tests: (seats after, begin, back).
fn assign_step(seats: &mut Vec<(Device, String, u8)>, d: &DevIn, new: u16, need: usize) -> (bool, bool) {
    let at = seats.iter().position(|(x, _, _)| *x == d.dev);
    match at {
        None => {
            if new & (btn::CROSS | btn::START) != 0 && seats.len() < 4 {
                let c = free_colour(seats);
                seats.push((d.dev, d.name.clone(), c));
            } else if new & (btn::CIRCLE | btn::TRIANGLE) != 0 && seats.is_empty() {
                return (false, true);
            }
        }
        Some(k) => {
            if new & btn::START != 0 && seats.len() >= need {
                return (true, false);
            }
            if new & (btn::CIRCLE | btn::TRIANGLE) != 0 {
                seats.remove(k);
            } else if new & btn::LEFT != 0 && k > 0 {
                seats.swap(k, k - 1);
            } else if new & btn::RIGHT != 0 && k + 1 < seats.len() {
                seats.swap(k, k + 1);
            } else if new & (btn::UP | btn::DOWN) != 0 {
                // Up / Down: the next armour colour.
                let n = COLOURS.len() as u8;
                let c = &mut seats[k].2;
                *c = if new & btn::DOWN != 0 { (*c + 1) % n } else { (*c + n - 1) % n };
            }
        }
    }
    (false, false)
}

/// The first arena (Story: "First Battle"), where Survive Together runs.
pub const WAVES_AREA: u16 = 0x071;

pub(crate) const LIT: Rgba = rgb(0xf6f1e7, 1.0);
pub(crate) const DIM: Rgba = rgb(0xd6ccbb, 0.8);
pub(crate) const OFF: Rgba = rgb(0x9a9080, 0.55);
pub(crate) const NOTE: Rgba = rgb(0xe9dcc2, 0.92);
pub(crate) const GOLD: Rgba = rgb(0xe8c873, 1.0);
pub(crate) const SHADOW: Rgba = [0.0, 0.0, 0.0, 0.6];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Item {
    Story,
    Survive,
    Versus,
    HostOnline,
    JoinOnline,
    Back,
}

impl Item {
    pub const ALL: [Item; 6] = [Item::Story, Item::Survive, Item::Versus, Item::HostOnline, Item::JoinOnline, Item::Back];

    pub fn name(self) -> &'static str {
        match self {
            Item::Story => "Story Together",
            Item::Survive => "Survive Together",
            Item::Versus => "Fight Each Other",
            Item::HostOnline => "Host an Online Game",
            Item::JoinOnline => "Join an Online Game",
            Item::Back => "Back",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Item::Story => "The whole story with a friend. Player 2 can drop in at any time.",
            Item::Survive => "Endless arena waves, one more gladiator each time. Stand by a fallen friend to revive them.",
            Item::Versus => "2 to 4 players in an empty arena, last one standing takes the round. First to 3 rounds wins.",
            Item::HostOnline => "Up to 4 players over the internet: open a lobby, friends join, you pick the mode.",
            Item::JoinOnline => "Join a friend's lobby: type the address they see when hosting.",
            Item::Back => "Back to the title menu.",
        }
    }

    fn ready(self) -> bool {
        true
    }
}

/// What the screen shows this frame.
#[derive(Debug, Clone, PartialEq)]
enum View {
    None,
    /// The "Co-op" word over the game's list.
    Word(Line),
    /// The co-op screen: (cursor, player 2 seated).
    Screen(usize, bool),
    /// Survive Together's banner: the wave being fought.
    Banner(u32),
    /// Fight Each Other's scoreboard.
    Versus(Score),
    /// Who plays with what.
    Assign(AssignView),
    /// A level's end: kills per player.
    Results(Results),
}

/// The kills card after a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Results {
    pub kills: [u32; 4],
    pub total: [u32; 4],
    pub players: u8,
    pub colours: [u8; 4],
}

/// How long the kills card stays (ticks).
pub const RESULTS_TICKS: u32 = 8 * 60;

/// The co-op extras' F1 switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extras {
    /// The kills card after each level.
    pub kills: bool,
    /// Players' armour colours.
    pub colours: bool,
    /// Names over the players.
    pub tags: bool,
}

impl Default for Extras {
    fn default() -> Extras {
        Extras { kills: true, colours: true, tags: true }
    }
}

/// Fight Each Other as the screen shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Score {
    pub score: [u8; 4],
    /// Players in the fight.
    pub fighters: u8,
    pub round: u32,
    /// Last round: Some(Some(p)) player p won, Some(None) both fell.
    pub result: Option<Option<u8>>,
    pub match_winner: Option<u8>,
    /// Both players are in.
    pub ready: bool,
}

pub struct CoopMenu {
    pub title: TitleHandle,
    pub modes: ModeHandle,
    debug: sor_machine::debug::Handle,
    fonts: Fonts,
    /// The screen is open (the game gets no buttons).
    pub open: bool,
    cursor: usize,
    prev: u16,
    /// A mode was started and the game has left the title since.
    in_run: bool,
    /// A mode is armed: player 2 may sit down even with the F1 option off.
    pub session: bool,
    view: View,
    painted: Option<(u32, u32, [i32; 4], u32)>,
    pub shown: bool,
    assign: Option<AssignScreen>,
    /// The assign screen's choice for the mode just started (the host
    /// takes it: player n's device).
    pub chosen: Option<Assign>,
    pub stats: StatsHandle,
    pub look: LookHandle,
    /// The players' names (their device) and colours for this run.
    pub names: [Option<String>; 4],
    pub colours: [u8; 4],
    pub extras: Extras,
    /// The kills card: what it shows and ticks left.
    results: Option<(Results, u32)>,
    results_seq: u32,
    /// The title's main menu was up at the last frame.
    pub at_title: bool,
    /// Online: the tags show the players' names.
    pub online_names: bool,
    /// The co-op screen's online entries: the player picked one (the game
    /// takes it).
    pub online_pick: Option<Item>,
}

impl CoopMenu {
    /// Installs the game-side hooks (inert until enabled / a mode starts).
    pub fn new(m: &mut Machine, enabled: bool) -> CoopMenu {
        let title = coop_title::install(m);
        title.lock().unwrap_or_else(|e| e.into_inner()).enabled = enabled;
        let modes = coop_modes::install(m);
        let debug = sor_machine::debug::install(m);
        let stats = coop_stats::install(m);
        let look = coop_look::install(m);
        coop_look::lock(&look).parts = coop_look::AGRIPPA_ARMOUR;
        CoopMenu {
            stats,
            look,
            names: Default::default(),
            colours: [0; 4],
            extras: Extras::default(),
            results: None,
            results_seq: 0,
            at_title: false,
            online_names: false,
            online_pick: None,
            title,
            modes,
            debug,
            fonts: Fonts::new(),
            open: false,
            cursor: 0,
            prev: 0,
            in_run: false,
            session: false,
            view: View::None,
            painted: None,
            shown: false,
            assign: None,
            chosen: None,
        }
    }

    pub fn set_enabled(&mut self, on: bool) {
        self.title.lock().unwrap_or_else(|e| e.into_inner()).enabled = on;
        if !on {
            self.open = false;
        }
    }

    pub fn mode(&self) -> Mode {
        self.modes.lock().unwrap_or_else(|e| e.into_inner()).mode
    }

    /// Before a tick. `pad`: the merged player-1 input (keyboard and pad);
    /// `pointer`: the mouse in the window, 0..1 of the window. Returns true
    /// while the screen takes the input (the game gets none).
    /// `devices`: every controller and the keyboard with their buttons this
    /// frame (for the assign screen).
    pub fn before_frame(&mut self, pad: &PadInput, pointer: Option<(f32, f32)>, moved: bool, clicked: bool, p2_seated: bool, devices: &[DevIn]) -> bool {
        let (chosen, line, at_main) = {
            let mut t = self.title.lock().unwrap_or_else(|e| e.into_inner());
            (std::mem::take(&mut t.chosen), t.line, std::mem::take(&mut t.at_main))
        };
        self.at_title = at_main;
        // A run is over once the title's menu is back.
        if at_main && self.in_run {
            self.in_run = false;
            self.session = false;
            self.chosen = None;
            self.names = Default::default();
            self.online_names = false;
            self.results = None;
            coop_stats::lock(&self.stats).reset();
            self.modes.lock().unwrap_or_else(|e| e.into_inner()).reset();
            self.debug.lock().unwrap_or_else(|e| e.into_inner()).start = None;
            println!("reforged: co-op mode over (back on the title)");
        }
        if !at_main && self.session && !self.in_run {
            self.in_run = true;
        }
        if chosen {
            self.open = true;
            self.cursor = 0;
            self.prev = pad.buttons;
            println!("reforged: co-op menu opened");
        }
        if self.open && !at_main {
            self.open = false;
        }
        let mut take = false;
        if self.open && self.assign.is_some() {
            take = true;
            self.prev = pad.buttons;
            let a = self.assign.as_mut().expect("assign");
            let need = a.need();
            let (mut begin, mut back) = (false, false);
            for d in devices {
                let old = a.prev.iter().find(|(x, _)| *x == d.dev).map_or(d.buttons, |p| p.1);
                let new = d.buttons & !old;
                let (b, k) = assign_step(&mut a.seats, d, new, need);
                begin |= b;
                back |= k;
            }
            a.prev = devices.iter().map(|d| (d.dev, d.buttons)).collect();
            // A controller unplugged leaves its seat.
            a.seats.retain(|(x, _, _)| devices.iter().any(|d| d.dev == *x));
            if back {
                self.assign = None;
                println!("reforged: co-op assign screen closed");
            } else if begin {
                let a = self.assign.take().expect("assign");
                let mut chosen: Assign = [None; 4];
                self.names = Default::default();
                for (k, (d, n, c)) in a.seats.iter().enumerate().take(4) {
                    chosen[k] = Some(*d);
                    self.names[k] = Some(n.clone());
                    self.colours[k] = *c;
                    println!("reforged: co-op player {} = {n} ({})", k + 1, COLOURS[*c as usize % COLOURS.len()].0);
                }
                self.chosen = Some(chosen);
                self.start(a.item);
            }
        } else if self.open {
            take = true;
            let new = pad.buttons & !self.prev;
            self.prev = pad.buttons;
            let n = Item::ALL.len();
            if new & btn::UP != 0 {
                self.cursor = (self.cursor + n - 1) % n;
            }
            if new & btn::DOWN != 0 {
                self.cursor = (self.cursor + 1) % n;
            }
            let mut confirm = new & (btn::CROSS | btn::START) != 0;
            if let Some(i) = pointer.and_then(hit) {
                if moved || clicked {
                    self.cursor = i;
                }
                confirm |= clicked;
            }
            if new & (btn::CIRCLE | btn::TRIANGLE) != 0 {
                self.close();
            } else if confirm {
                self.pick(Item::ALL[self.cursor], devices);
            }
        }
        self.title.lock().unwrap_or_else(|e| e.into_inner()).hold = self.open;
        self.extras_frame();
        self.view = if let Some(a) = self.assign.as_ref().filter(|_| self.open) {
            View::Assign(a.view())
        } else if self.open {
            View::Screen(self.cursor, p2_seated)
        } else if let Some(l) = line.filter(|_| at_main) {
            View::Word(l)
        } else if let Some((r, _)) = self.results.filter(|_| self.in_run) {
            View::Results(r)
        } else if self.in_run && self.mode() == Mode::Waves {
            View::Banner(self.modes.lock().unwrap_or_else(|e| e.into_inner()).wave + 1)
        } else if self.in_run && self.mode() == Mode::Versus {
            let m = self.modes.lock().unwrap_or_else(|e| e.into_inner());
            View::Versus(Score { score: m.score, fighters: m.fighters, round: m.round, result: m.round_result, match_winner: m.match_winner, ready: m.fighters >= 2 && m.round > 0 })
        } else {
            View::None
        };
        take
    }

    fn close(&mut self) {
        self.open = false;
        self.assign = None;
        println!("reforged: co-op menu closed");
    }

    fn pick(&mut self, item: Item, devices: &[DevIn]) {
        if !item.ready() {
            return;
        }
        if item == Item::Back {
            return self.close();
        }
        if matches!(item, Item::HostOnline | Item::JoinOnline) {
            self.online_pick = Some(item);
            self.close();
            return;
        }
        // Who plays with what. The device that picked (its confirm still
        // held) sits down as player 1.
        let mut seats = Vec::new();
        if let Some(d) = devices.iter().find(|d| d.buttons & (btn::CROSS | btn::START) != 0) {
            seats.push((d.dev, d.name.clone(), 1));
        }
        let prev = devices.iter().map(|d| (d.dev, d.buttons)).collect();
        self.assign = Some(AssignScreen { item, seats, prev });
        println!("reforged: co-op assign screen for {}", item.name());
    }

    fn start(&mut self, item: Item) {
        match item {
            Item::Back | Item::HostOnline | Item::JoinOnline => return self.close(),
            Item::Story => {
                self.modes.lock().unwrap_or_else(|e| e.into_inner()).mode = Mode::Off;
            }
            Item::Survive => {
                self.modes.lock().unwrap_or_else(|e| e.into_inner()).mode = Mode::Waves;
                self.debug.lock().unwrap_or_else(|e| e.into_inner()).start =
                    Some(sor_machine::debug::Place { area: WAVES_AREA, ..Default::default() });
            }
            Item::Versus => {
                self.modes.lock().unwrap_or_else(|e| e.into_inner()).mode = Mode::Versus;
                self.debug.lock().unwrap_or_else(|e| e.into_inner()).start =
                    Some(sor_machine::debug::Place { area: WAVES_AREA, ..Default::default() });
            }
        }
        self.session = true;
        self.open = false;
        self.title.lock().unwrap_or_else(|e| e.into_inner()).pick_new_game = true;
        println!("reforged: co-op {} starts", item.name());
    }

    /// Once a frame: kills counting, the kills card, armour colours.
    fn extras_frame(&mut self) {
        let players = self.names.iter().filter(|n| n.is_some()).count().max(1) as u8;
        let (seq, last, total) = {
            let mut st = coop_stats::lock(&self.stats);
            st.enabled = self.in_run;
            (st.last_seq, st.last, st.total)
        };
        if seq != self.results_seq {
            self.results_seq = seq;
            if self.extras.kills && self.in_run && self.mode() != Mode::Versus {
                if let Some(kills) = last {
                    self.results = Some((Results { kills, total, players, colours: self.colours }, RESULTS_TICKS));
                }
            }
        }
        if let Some((_, t)) = self.results.as_mut() {
            *t = t.saturating_sub(1);
        }
        if self.results.is_some_and(|(_, t)| t == 0) || !self.extras.kills {
            self.results = None;
        }
        let mut lk = coop_look::lock(&self.look);
        for k in 0..4 {
            lk.colour[k] = if self.in_run && self.extras.colours && self.names[k].is_some() { colour_rgb(self.colours[k]) } else { None };
        }
    }

    /// Name tags this frame: (player 0..3, name, colour), while a run is
    /// on with two or more players and the option is on.
    pub fn tags(&self) -> Vec<(usize, String, Rgba)> {
        let n = self.names.iter().filter(|n| n.is_some()).count();
        if !self.in_run || !self.extras.tags || n < 2 {
            return Vec::new();
        }
        (0..4)
            .filter(|&k| self.names[k].is_some())
            .map(|k| {
                let tag = match (&self.names[k], self.online_names) {
                    (Some(n), true) => n.clone(),
                    _ => format!("P{}", k + 1),
                };
                (k, tag, colour_rgba(self.colours[k]))
            })
            .collect()
    }

    /// A mode run (started from here or online) is on.
    pub fn running(&self) -> bool {
        self.in_run
    }

    /// The debug start a mode armed has been used up (or none was armed).
    pub fn start_settled(&self) -> bool {
        self.debug.lock().unwrap_or_else(|e| e.into_inner()).settled()
    }

    /// Online, host: starts lobby mode `mode` (0 Story, 1 Survive, 2
    /// Fight Each Other) as a new game on this PC; the players' names and
    /// colours come from the lobby.
    pub fn start_online(&mut self, mode: u8, names: &[String], colours: &[u8]) {
        self.online_seats(names, colours);
        self.title.lock().unwrap_or_else(|e| e.into_inner()).enabled = true;
        let item = match mode {
            1 => Item::Survive,
            2 => Item::Versus,
            _ => Item::Story,
        };
        self.chosen = None;
        self.start(item);
    }

    /// Online: the players' names and colours (tags, armour, kills card),
    /// and a co-op run on (it ends back on the title).
    pub fn online_seats(&mut self, names: &[String], colours: &[u8]) {
        self.names = Default::default();
        for k in 0..4 {
            self.names[k] = names.get(k).cloned();
            self.colours[k] = colours.get(k).copied().unwrap_or(0);
        }
        self.online_names = true;
        self.session = true;
    }

    pub fn word_shown(&self) -> bool {
        matches!(self.view, View::Word(_))
    }

    /// A new canvas when the view changed: (canvas, x, y). `menu`: the
    /// game's 4:3 menu area in window pixels.
    pub fn paint(&mut self, w: u32, h: u32, menu: [f32; 4]) -> Option<(Canvas, u32, u32)> {
        let tag = match &self.view {
            View::None => 0,
            View::Word(l) => 1 + l.index as u32 * 2 + l.lit as u32,
            View::Screen(c, s) => 100 + *c as u32 * 2 + *s as u32,
            View::Banner(n) => 1000 + n,
            View::Versus(v) => {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                v.hash(&mut h);
                0x8000_0000 | (h.finish() as u32 & 0x3fff_ffff)
            }
            View::Assign(a) => {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                a.hash(&mut h);
                0x4000_0000 | (h.finish() as u32 & 0x3fff_ffff)
            }
            View::Results(r) => {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                r.hash(&mut h);
                0x2000_0000 | (h.finish() as u32 & 0x1fff_ffff)
            }
        };
        let key = (w, h, menu.map(|v| v as i32), tag);
        self.shown = self.view != View::None;
        if self.painted == Some(key) {
            return None;
        }
        self.painted = Some(key);
        Some(match &self.view {
            View::None => (Canvas::new(1, 1), 0, 0),
            View::Word(l) => paint_word(&self.fonts, menu, *l),
            View::Screen(c, s) => (paint_screen(&self.fonts, w, h, *c, *s), 0, 0),
            View::Banner(n) => paint_banner(&self.fonts, w, h, *n),
            View::Versus(v) => paint_versus(&self.fonts, w, h, *v),
            View::Assign(a) => (paint_assign(&self.fonts, w, h, a), 0, 0),
            View::Results(r) => paint_results(&self.fonts, w, h, *r),
        })
    }
}

// The co-op screen's layout, as shares of the window height (lines) and
// width (the column).
const HEAD_Y: f32 = 0.30;
const LIST_Y: f32 = 0.42;
const STEP: f32 = 0.062;

/// The item under a pointer at `p` (0..1 of the window).
fn hit(p: (f32, f32)) -> Option<usize> {
    if !(0.3..=0.7).contains(&p.0) {
        return None;
    }
    let i = ((p.1 - LIST_Y) / STEP).round();
    (i >= 0.0 && (i as usize) < Item::ALL.len() && (p.1 - (LIST_Y + i * STEP)).abs() < STEP * 0.45).then_some(i as usize)
}

pub(crate) fn shadowed(c: &mut Canvas, f: &Fonts, face: Face, size: f32, cx: f32, y: f32, t: &str, col: Rgba) {
    let o = (size * 0.06).max(1.0);
    c.text_centred(f, face, size, cx + o, y + o, t, SHADOW);
    c.text_centred(f, face, size, cx, y, t, col);
}

fn paint_screen(f: &Fonts, w: u32, h: u32, cursor: usize, p2: bool) -> Canvas {
    let mut c = Canvas::new(w, h);
    let (wf, hf) = (w as f32, h as f32);
    // Darken the title behind, most in the middle column.
    c.rect_with(0.0, 0.0, wf, hf, |x, _| {
        let t = ((x - wf * 0.5) / (wf * 0.5)).abs().min(1.0);
        [0.035, 0.025, 0.015, 0.93 - 0.08 * t * t]
    });
    let cx = wf / 2.0;
    shadowed(&mut c, f, Face::Cinzel, hf * 0.075, cx, hf * HEAD_Y, "Co-op", GOLD);
    let rule = hf * HEAD_Y + hf * 0.03;
    c.line((cx - hf * 0.22, rule), (cx + hf * 0.22, rule), (hf * 0.002).max(1.0), [GOLD[0], GOLD[1], GOLD[2], 0.6]);
    for (i, item) in Item::ALL.iter().enumerate() {
        let lit = i == cursor;
        let y = hf * (LIST_Y + STEP * i as f32) + hf * 0.015;
        let size = hf * if lit { 0.046 } else { 0.04 };
        let col = if !item.ready() { OFF } else if lit { LIT } else { DIM };
        if lit {
            let tw = Canvas::measure(f, Face::Cinzel, size, item.name());
            let ry = y - size * 0.33;
            for s in [-1.0f32, 1.0] {
                let a = cx + s * (tw / 2.0 + hf * 0.02);
                let b = a + s * hf * 0.06;
                c.line((a.min(b), ry), (a.max(b), ry), (hf * 0.0025).max(1.0), [GOLD[0], GOLD[1], GOLD[2], 0.8]);
            }
        }
        shadowed(&mut c, f, Face::Cinzel, size, cx, y, item.name(), col);
    }
    let note_y = hf * (LIST_Y + STEP * Item::ALL.len() as f32) + hf * 0.02;
    shadowed(&mut c, f, Face::Belleza, hf * 0.03, cx, note_y, Item::ALL[cursor].blurb(), NOTE);
    let p2_text = if p2 { "Player 2 is ready" } else { "Next: choose who plays with which controller or the keyboard" };
    shadowed(&mut c, f, Face::Belleza, hf * 0.028, cx, hf * 0.9, p2_text, if p2 { GOLD } else { DIM });
    c
}

/// The "Co-op" word where the game would draw line `l` of its list (the
/// game's lines sit at 159 + 10.25 i of 255 rows of its menu picture).
fn paint_word(f: &Fonts, menu: [f32; 4], l: Line) -> (Canvas, u32, u32) {
    let [mx, my, mw, mh] = menu;
    let size = mh * 0.046;
    let cw = (mw * 0.5).max(1.0);
    let ch = (size * 1.6).max(1.0);
    let centre = my + mh * (159.0 + 9.35 * l.index as f32) / 255.0;
    let x = mx + (mw - cw) / 2.0;
    let y = centre - ch / 2.0;
    let mut c = Canvas::new(cw.ceil() as u32, ch.ceil() as u32);
    let col = if l.lit { rgb(0xf2ecdc, 1.0) } else { rgb(0xf2ecdc, 0.5) };
    shadowed(&mut c, f, Face::Cinzel, size, cw / 2.0, ch / 2.0 + size * 0.35, "Co-op", col);
    (c, x.max(0.0) as u32, y.max(0.0) as u32)
}

/// Survive Together's banner, top middle: the wave being fought.
fn paint_banner(f: &Fonts, w: u32, h: u32, wave: u32) -> (Canvas, u32, u32) {
    let hf = h as f32;
    let cw = (hf * 0.5).max(1.0);
    let ch = (hf * 0.07).max(1.0);
    let mut c = Canvas::new(cw.ceil() as u32, ch.ceil() as u32);
    shadowed(&mut c, f, Face::Cinzel, ch * 0.55, cw / 2.0, ch * 0.7, &format!("Wave {wave}"), GOLD);
    let x = (w as f32 - cw) / 2.0;
    (c, x.max(0.0) as u32, (hf * 0.03) as u32)
}

/// The assign screen: four seats; each controller (or the keyboard) sits
/// down with Cross / A (Space), moves with Left / Right, leaves with
/// Circle / B (Esc); Start (Enter) begins.
fn paint_assign(f: &Fonts, w: u32, h: u32, a: &AssignView) -> Canvas {
    let mut c = Canvas::new(w, h);
    let (wf, hf) = (w as f32, h as f32);
    c.rect_with(0.0, 0.0, wf, hf, |x, _| {
        let t = ((x - wf * 0.5) / (wf * 0.5)).abs().min(1.0);
        [0.035, 0.025, 0.015, 0.94 - 0.06 * t * t]
    });
    let cx = wf / 2.0;
    shadowed(&mut c, f, Face::Cinzel, hf * 0.06, cx, hf * 0.2, a.item.name(), GOLD);
    shadowed(&mut c, f, Face::Belleza, hf * 0.032, cx, hf * 0.26, "Choose who plays with what", NOTE);
    // Four cards side by side (16:9: they fit the width at any aspect).
    let cw = (wf * 0.8 / 4.0).min(hf * 0.42);
    let gap = cw * 0.08;
    let total = 4.0 * cw + 3.0 * gap;
    let ch = hf * 0.36;
    let top = hf * 0.34;
    for k in 0..4 {
        let x = cx - total / 2.0 + k as f32 * (cw + gap);
        let name = a.names[k].as_deref();
        let edge = if name.is_some() { [GOLD[0], GOLD[1], GOLD[2], 0.9] } else { [OFF[0], OFF[1], OFF[2], 0.5] };
        c.rect(x, top, cw, ch, if name.is_some() { [0.16, 0.12, 0.07, 0.85] } else { [0.06, 0.05, 0.04, 0.7] });
        let t = (hf * 0.003).max(1.0);
        c.line((x, top), (x + cw, top), t, edge);
        c.line((x, top + ch), (x + cw, top + ch), t, edge);
        c.line((x, top), (x, top + ch), t, edge);
        c.line((x + cw, top), (x + cw, top + ch), t, edge);
        let mid = x + cw / 2.0;
        shadowed(&mut c, f, Face::Cinzel, hf * 0.042, mid, top + ch * 0.2, &format!("Player {}", k + 1), if name.is_some() { LIT } else { DIM });
        match name {
            Some(n) => {
                let mut size = hf * 0.032;
                while size > hf * 0.016 && Canvas::measure(f, Face::Belleza, size, n) > cw * 0.9 {
                    size *= 0.9;
                }
                shadowed(&mut c, f, Face::Belleza, size, mid, top + ch * 0.45, n, GOLD);
                let ci = a.colours[k];
                let col = colour_rgba(ci);
                let sw = cw * 0.5;
                c.rect(mid - sw / 2.0, top + ch * 0.56, sw, ch * 0.05, [col[0], col[1], col[2], 0.95]);
                shadowed(&mut c, f, Face::Belleza, hf * 0.026, mid, top + ch * 0.7, COLOURS[ci as usize % COLOURS.len()].0, LIT);
                shadowed(&mut c, f, Face::Belleza, hf * 0.019, mid, top + ch * 0.82, "Up / Down: colour   Left / Right: move", DIM);
                shadowed(&mut c, f, Face::Belleza, hf * 0.019, mid, top + ch * 0.91, "Circle / Esc: leave", DIM);
            }
            None => {
                shadowed(&mut c, f, Face::Belleza, hf * 0.026, mid, top + ch * 0.52, "Press Cross / A", NOTE);
                shadowed(&mut c, f, Face::Belleza, hf * 0.026, mid, top + ch * 0.62, "or Space to join", NOTE);
            }
        }
    }
    let need = if a.item == Item::Versus { 2 } else { 1 };
    let (text, col) = if a.ready {
        ("Press Start / Enter to begin".to_string(), GOLD)
    } else {
        (format!("Needs {need} players"), DIM)
    };
    shadowed(&mut c, f, Face::Cinzel, hf * 0.038, cx, hf * 0.8, &text, col);
    shadowed(&mut c, f, Face::Belleza, hf * 0.026, cx, hf * 0.87, "Circle / B or Esc with nobody seated: back", DIM);
    c
}

/// The kills card after a level: each player's kills this level (and the
/// run's total), top middle.
fn paint_results(f: &Fonts, w: u32, h: u32, r: Results) -> (Canvas, u32, u32) {
    let (wf, hf) = (w as f32, h as f32);
    let n = r.players.clamp(1, 4) as usize;
    let col_w = hf * 0.24;
    let cw = (col_w * n as f32 + hf * 0.1).max(hf * 0.6).min(wf).max(1.0);
    let ch = (hf * 0.26).max(1.0);
    let mut c = Canvas::new(cw.ceil() as u32, ch.ceil() as u32);
    c.rect(0.0, 0.0, cw, ch, [0.03, 0.02, 0.01, 0.72]);
    let t = (hf * 0.003).max(1.0);
    let edge = [GOLD[0], GOLD[1], GOLD[2], 0.8];
    c.line((0.0, t / 2.0), (cw, t / 2.0), t, edge);
    c.line((0.0, ch - t / 2.0), (cw, ch - t / 2.0), t, edge);
    let cx = cw / 2.0;
    shadowed(&mut c, f, Face::Cinzel, hf * 0.045, cx, ch * 0.2, "Level complete", GOLD);
    let best = r.kills.iter().take(n).copied().max().unwrap_or(0);
    for k in 0..n {
        let x = cx + (k as f32 - (n as f32 - 1.0) / 2.0) * col_w;
        let col = colour_rgba(r.colours[k]);
        shadowed(&mut c, f, Face::Cinzel, hf * 0.032, x, ch * 0.42, &format!("Player {}", k + 1), [col[0], col[1], col[2], 1.0]);
        let kc = if best > 0 && r.kills[k] == best { GOLD } else { LIT };
        let word = if r.kills[k] == 1 { "kill" } else { "kills" };
        shadowed(&mut c, f, Face::Cinzel, hf * 0.05, x, ch * 0.68, &format!("{} {word}", r.kills[k]), kc);
        shadowed(&mut c, f, Face::Belleza, hf * 0.024, x, ch * 0.87, &format!("{} in all", r.total[k]), DIM);
    }
    let x = (wf - cw) / 2.0;
    (c, x.max(0.0) as u32, (hf * 0.12) as u32)
}

/// Fight Each Other: the score top middle; a round's or the match's result
/// across the middle while the next round waits.
fn paint_versus(f: &Fonts, w: u32, h: u32, v: Score) -> (Canvas, u32, u32) {
    let (wf, hf) = (w as f32, h as f32);
    let cw = (hf * 1.3).min(wf).max(1.0);
    let ch = (hf * 0.62).max(1.0);
    let mut c = Canvas::new(cw.ceil() as u32, ch.ceil() as u32);
    let cx = cw / 2.0;
    let top = hf * 0.07;
    if v.ready {
        let size = hf * 0.05;
        let n = v.fighters.clamp(2, 4) as usize;
        if n == 2 {
            shadowed(&mut c, f, Face::Cinzel, size, cx, top, &format!("{}  \u{2013}  {}", v.score[0], v.score[1]), GOLD);
            let gap = hf * 0.16;
            shadowed(&mut c, f, Face::Cinzel, size * 0.6, cx - gap, top - size * 0.1, "Player 1", LIT);
            shadowed(&mut c, f, Face::Cinzel, size * 0.6, cx + gap, top - size * 0.1, "Player 2", LIT);
        } else {
            // Free-for-all: each player's rounds side by side.
            let step = hf * 0.2;
            for k in 0..n {
                let x = cx + (k as f32 - (n as f32 - 1.0) / 2.0) * step;
                shadowed(&mut c, f, Face::Cinzel, size * 0.5, x, top - size * 0.2, &format!("P{}", k + 1), LIT);
                shadowed(&mut c, f, Face::Cinzel, size, x, top + size * 0.75, &v.score[k].to_string(), GOLD);
            }
        }
        let ry = if n == 2 { top + size * 0.8 } else { top + size * 1.55 };
        shadowed(&mut c, f, Face::Belleza, size * 0.5, cx, ry, &format!("Round {}", v.round.max(1)), NOTE);
    } else {
        shadowed(&mut c, f, Face::Belleza, hf * 0.03, cx, top, "Waiting for a second player", NOTE);
    }
    let big = match (v.match_winner, v.result) {
        (Some(p), _) => Some(format!("Player {} wins the match!", p + 1)),
        (None, Some(Some(p))) => Some(format!("Player {} wins the round", p + 1)),
        (None, Some(None)) => Some("Nobody left standing: no point".to_string()),
        _ => None,
    };
    if let Some(t) = big {
        let size = hf * if v.match_winner.is_some() { 0.085 } else { 0.065 };
        shadowed(&mut c, f, Face::Cinzel, size, cx, ch * 0.62, &t, GOLD);
    }
    let x = (wf - cw) / 2.0;
    (c, x.max(0.0) as u32, (hf * 0.02) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assign_seats_join_move_leave_begin() {
        let kb = DevIn { dev: Device::Keyboard, name: "Keyboard".into(), buttons: 0 };
        let mut seats = Vec::new();
        assert_eq!(assign_step(&mut seats, &kb, btn::CROSS, 2), (false, false));
        assert_eq!(seats.len(), 1);
        // One player is not enough for Fight Each Other.
        assert_eq!(assign_step(&mut seats, &kb, btn::START, 2), (false, false));
        let pad = DevIn { dev: Device::Pad(crate::gamepad::Active::Sony(7)), name: "DualSense".into(), buttons: 0 };
        assign_step(&mut seats, &pad, btn::CROSS, 2);
        assert_eq!(seats[1].0, pad.dev);
        assert_eq!(seats[1].2, 2, "second seat gets the next free colour");
        assign_step(&mut seats, &pad, btn::DOWN, 2);
        assert_eq!(seats[1].2, 3);
        assign_step(&mut seats, &pad, btn::LEFT, 2);
        assert_eq!(seats[0].0, pad.dev);
        assert_eq!(seats[0].2, 3, "the colour moves with the seat");
        assert_eq!(assign_step(&mut seats, &kb, btn::START, 2), (true, false));
        assign_step(&mut seats, &pad, btn::CIRCLE, 2);
        assign_step(&mut seats, &kb, btn::CIRCLE, 2);
        assert!(seats.is_empty());
        assert_eq!(assign_step(&mut seats, &kb, btn::CIRCLE, 2), (false, true));
    }

    #[test]
    fn pointer_hits_each_line() {
        for i in 0..Item::ALL.len() {
            assert_eq!(hit((0.5, LIST_Y + STEP * i as f32)), Some(i));
        }
        assert_eq!(hit((0.1, LIST_Y)), None);
        assert_eq!(hit((0.5, LIST_Y - STEP)), None);
    }

    /// `SOR_MENU_SHOTS=dir cargo test -p reforged coop_menu_shots -- --ignored`
    #[test]
    #[ignore]
    fn coop_menu_shots() {
        let Some(dir) = std::env::var_os("SOR_MENU_SHOTS") else { return };
        let f = Fonts::new();
        let (sw, sh) = crate::ui::shot_size();
        let save = |c: &Canvas, name: &str| {
            let file = std::fs::File::create(std::path::Path::new(&dir).join(name)).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(file), c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&c.bytes()).unwrap();
        };
        save(&paint_screen(&f, sw, sh, 1, false), "coop-screen.png");
        save(&paint_screen(&f, sw, sh, 0, true), "coop-screen-p2.png");
        save(&paint_word(&f, [(sw as f32 - sh as f32 * 4.0 / 3.0) / 2.0, 0.0, sh as f32 * 4.0 / 3.0, sh as f32], Line { index: 4, count: 5, lit: true }).0, "coop-word.png");
        save(&paint_banner(&f, sw, sh, 3).0, "coop-banner.png");
        let v = Score { score: [2, 1, 0, 0], fighters: 2, round: 4, result: Some(Some(0)), match_winner: None, ready: true };
        save(&paint_versus(&f, sw, sh, v).0, "versus-round.png");
        save(&paint_versus(&f, sw, sh, Score { score: [3, 1, 0, 0], match_winner: Some(0), ..v }).0, "versus-match.png");
        save(&paint_versus(&f, sw, sh, Score { result: None, ..v }).0, "versus-score.png");
        save(&paint_versus(&f, sw, sh, Score { score: [1, 2, 0, 1], fighters: 4, result: Some(Some(1)), ..v }).0, "versus-4.png");
        let names = [Some("Keyboard".to_string()), Some("DualSense".to_string()), Some("Xbox Wireless Controller".to_string()), None];
        save(&paint_assign(&f, sw, sh, &AssignView { item: Item::Versus, names, colours: [1, 2, 4, 0], ready: true }), "coop-assign.png");
        let r = Results { kills: [7, 4, 9, 0], total: [21, 15, 19, 0], players: 3, colours: [1, 2, 3, 0] };
        save(&paint_results(&f, sw, sh, r).0, "coop-results.png");
        save(&paint_results(&f, sw, sh, Results { players: 2, ..r }).0, "coop-results-2.png");
    }
}
