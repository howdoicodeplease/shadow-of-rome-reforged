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

use sor_machine::coop_modes::{self, Mode, ModeHandle};
use sor_machine::coop_title::{self, Line, TitleHandle};
use sor_machine::Machine;
use sor_platform::pad::PadInput;

use crate::input::btn;
use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

/// The first arena (Story: "First Battle"), where Survive Together runs.
pub const WAVES_AREA: u16 = 0x071;

const LIT: Rgba = rgb(0xf6f1e7, 1.0);
const DIM: Rgba = rgb(0xd6ccbb, 0.8);
const OFF: Rgba = rgb(0x9a9080, 0.55);
const NOTE: Rgba = rgb(0xe9dcc2, 0.92);
const GOLD: Rgba = rgb(0xe8c873, 1.0);
const SHADOW: Rgba = [0.0, 0.0, 0.0, 0.6];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Story,
    Survive,
    Versus,
    Back,
}

impl Item {
    pub const ALL: [Item; 4] = [Item::Story, Item::Survive, Item::Versus, Item::Back];

    pub fn name(self) -> &'static str {
        match self {
            Item::Story => "Story Together",
            Item::Survive => "Survive Together",
            Item::Versus => "Fight Each Other",
            Item::Back => "Back",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Item::Story => "The whole story with a friend. Player 2 can drop in at any time.",
            Item::Survive => "Endless arena waves, one more gladiator each time. Stand by a fallen friend to revive them.",
            Item::Versus => "One on one in an empty arena. First to win 3 rounds takes the match.",
            Item::Back => "Back to the title menu.",
        }
    }

    fn ready(self) -> bool {
        true
    }
}

/// What the screen shows this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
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
}

/// Fight Each Other as the screen shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Score {
    pub score: [u8; 2],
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
}

impl CoopMenu {
    /// Installs the game-side hooks (inert until enabled / a mode starts).
    pub fn new(m: &mut Machine, enabled: bool) -> CoopMenu {
        let title = coop_title::install(m);
        title.lock().unwrap_or_else(|e| e.into_inner()).enabled = enabled;
        let modes = coop_modes::install(m);
        let debug = sor_machine::debug::install(m);
        CoopMenu {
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
    pub fn before_frame(&mut self, pad: &PadInput, pointer: Option<(f32, f32)>, moved: bool, clicked: bool, p2_seated: bool) -> bool {
        let (chosen, line, at_main) = {
            let mut t = self.title.lock().unwrap_or_else(|e| e.into_inner());
            (std::mem::take(&mut t.chosen), t.line, std::mem::take(&mut t.at_main))
        };
        // A run is over once the title's menu is back.
        if at_main && self.in_run {
            self.in_run = false;
            self.session = false;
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
        if self.open {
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
                self.pick(Item::ALL[self.cursor]);
            }
        }
        self.title.lock().unwrap_or_else(|e| e.into_inner()).hold = self.open;
        self.view = if self.open {
            View::Screen(self.cursor, p2_seated)
        } else if let Some(l) = line.filter(|_| at_main) {
            View::Word(l)
        } else if self.in_run && self.mode() == Mode::Waves {
            View::Banner(self.modes.lock().unwrap_or_else(|e| e.into_inner()).wave + 1)
        } else if self.in_run && self.mode() == Mode::Versus {
            let m = self.modes.lock().unwrap_or_else(|e| e.into_inner());
            View::Versus(Score { score: m.score, round: m.round, result: m.round_result, match_winner: m.match_winner, ready: p2_seated && m.round > 0 })
        } else {
            View::None
        };
        take
    }

    fn close(&mut self) {
        self.open = false;
        println!("reforged: co-op menu closed");
    }

    fn pick(&mut self, item: Item) {
        if !item.ready() {
            return;
        }
        match item {
            Item::Back => return self.close(),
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

    /// Only the "Co-op" word on the title is up (the PC title draws its
    /// own co-op line, so this one is left out there).
    pub fn word_shown(&self) -> bool {
        matches!(self.view, View::Word(_))
    }

    /// A new canvas when the view changed: (canvas, x, y). `menu`: the
    /// game's 4:3 menu area in window pixels.
    pub fn paint(&mut self, w: u32, h: u32, menu: [f32; 4]) -> Option<(Canvas, u32, u32)> {
        let tag = match self.view {
            View::None => 0,
            View::Word(l) => 1 + l.index as u32 * 2 + l.lit as u32,
            View::Screen(c, s) => 100 + c as u32 * 2 + s as u32,
            View::Banner(n) => 1000 + n,
            View::Versus(v) => {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                v.hash(&mut h);
                0x8000_0000 | h.finish() as u32
            }
        };
        let key = (w, h, menu.map(|v| v as i32), tag);
        self.shown = self.view != View::None;
        if self.painted == Some(key) {
            return None;
        }
        self.painted = Some(key);
        Some(match self.view {
            View::None => (Canvas::new(1, 1), 0, 0),
            View::Word(l) => paint_word(&self.fonts, menu, l),
            View::Screen(c, s) => (paint_screen(&self.fonts, w, h, c, s), 0, 0),
            View::Banner(n) => paint_banner(&self.fonts, w, h, n),
            View::Versus(v) => paint_versus(&self.fonts, w, h, v),
        })
    }
}

// The co-op screen's layout, as shares of the window height (lines) and
// width (the column).
const HEAD_Y: f32 = 0.30;
const LIST_Y: f32 = 0.42;
const STEP: f32 = 0.075;

/// The item under a pointer at `p` (0..1 of the window).
fn hit(p: (f32, f32)) -> Option<usize> {
    if !(0.3..=0.7).contains(&p.0) {
        return None;
    }
    let i = ((p.1 - LIST_Y) / STEP).round();
    (i >= 0.0 && (i as usize) < Item::ALL.len() && (p.1 - (LIST_Y + i * STEP)).abs() < STEP * 0.45).then_some(i as usize)
}

fn shadowed(c: &mut Canvas, f: &Fonts, face: Face, size: f32, cx: f32, y: f32, t: &str, col: Rgba) {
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
    let p2_text = if p2 { "Player 2 is ready" } else { "Player 2: press Start on a second controller" };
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

/// Fight Each Other: the score top middle; a round's or the match's result
/// across the middle while the next round waits.
fn paint_versus(f: &Fonts, w: u32, h: u32, v: Score) -> (Canvas, u32, u32) {
    let (wf, hf) = (w as f32, h as f32);
    let cw = (hf * 1.1).min(wf).max(1.0);
    let ch = (hf * 0.62).max(1.0);
    let mut c = Canvas::new(cw.ceil() as u32, ch.ceil() as u32);
    let cx = cw / 2.0;
    let top = hf * 0.07;
    if v.ready {
        let size = hf * 0.05;
        shadowed(&mut c, f, Face::Cinzel, size, cx, top, &format!("{}  \u{2013}  {}", v.score[0], v.score[1]), GOLD);
        let gap = hf * 0.16;
        shadowed(&mut c, f, Face::Cinzel, size * 0.6, cx - gap, top - size * 0.1, "Player 1", LIT);
        shadowed(&mut c, f, Face::Cinzel, size * 0.6, cx + gap, top - size * 0.1, "Player 2", LIT);
        shadowed(&mut c, f, Face::Belleza, size * 0.5, cx, top + size * 0.8, &format!("Round {}", v.round.max(1)), NOTE);
    } else {
        shadowed(&mut c, f, Face::Belleza, hf * 0.03, cx, top, "Player 2: press Start on a second controller", NOTE);
    }
    let big = match (v.match_winner, v.result) {
        (Some(p), _) => Some(format!("Player {} wins the match!", p + 1)),
        (None, Some(Some(p))) => Some(format!("Player {} wins the round", p + 1)),
        (None, Some(None)) => Some("Both fall: no point".to_string()),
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
        let save = |c: &Canvas, name: &str| {
            let file = std::fs::File::create(std::path::Path::new(&dir).join(name)).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(file), c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&c.bytes()).unwrap();
        };
        save(&paint_screen(&f, 1920, 1080, 1, false), "coop-screen.png");
        save(&paint_screen(&f, 1920, 1080, 0, true), "coop-screen-p2.png");
        save(&paint_word(&f, [240.0, 0.0, 1440.0, 1080.0], Line { index: 4, count: 5, lit: true }).0, "coop-word.png");
        save(&paint_banner(&f, 1920, 1080, 3).0, "coop-banner.png");
        let v = Score { score: [2, 1], round: 4, result: Some(Some(0)), match_winner: None, ready: true };
        save(&paint_versus(&f, 1920, 1080, v).0, "versus-round.png");
        save(&paint_versus(&f, 1920, 1080, Score { score: [3, 1], match_winner: Some(0), ..v }).0, "versus-match.png");
        save(&paint_versus(&f, 1920, 1080, Score { result: None, ..v }).0, "versus-score.png");
    }
}
