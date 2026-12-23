//! The online co-op lobby: everyone who joined a host waits here, sees who
//! is in (seats I to IV, the host marked), sets their own name and armour
//! colour (no two players share one), and the host picks the mode and
//! begins. Also the "join a game" form (the host's address).
//!
//! Drawn like the co-op screen (16:9, PC fonts, the menu's gold). The
//! network side is `crate::online`; this file only shows and reads keys.

use crate::coop_menu::{team_rgba, TeamSetup, char_name, colour_rgba, is_octavianus, shadowed, COLOURS, DIM, GEAR_NAMES, GOLD, LIT, NOTE, OFF};
use sor_machine::team_fights::TEAM_NAMES;
use crate::input::btn;
use crate::ui::{Canvas, Face, Fonts, Rgba};
use winit::keyboard::KeyCode;

/// The modes the host can pick (index = `LobbyState::mode`).
pub const MODES: [(&str, &str); 7] = [
    ("Story Together", "The whole story from the start, side by side."),
    ("Survive Together", "Endless arena waves, one more gladiator each time. Stand by a fallen friend to revive them."),
    ("Fight Each Other", "An empty arena, last one standing takes the round. First to 3 rounds wins."),
    ("Carry On Here", "Everyone joins the host's game where it is now."),
    ("A Made Arena", "The arena the host picked in the Arena Maker, fought together."),
    ("Team Fights", "Red against Blue: pick a side, computer gladiators fill the empty places. First to 3 rounds wins."),
    ("Gladiator's Trial", "Endless waves, and everyone picks a new ability after each."),
];
/// `MODES` index of "carry on with the host's game".
pub const MODE_HERE: u8 = 3;
/// `MODES` index of a made arena (Arena Maker, "Play online").
pub const MODE_ARENA: u8 = 4;
/// `MODES` index of Team Fights.
pub const MODE_TEAMS: u8 = 5;
/// `MODES` index of Gladiator's Trial.
pub const MODE_TRIAL: u8 = 6;

/// What the lobby shows this frame (made by the game from `Online`).
#[derive(Debug, Clone, PartialEq, Default, Hash)]
pub struct View {
    pub host: bool,
    /// This player's seat.
    pub me: usize,
    /// (name, colour, character, gear) by seat; seat 0 is the host.
    pub seats: [Option<(String, u8, u8, [u8; 3])>; 4],
    pub mode: u8,
    /// Team Fights: each seat's side, and the host's setup.
    pub teams: [u8; 4],
    pub setup: TeamSetup,
    /// Which modes can be picked now (the new-game ones need the title).
    pub modes: [bool; MODES.len()],
    /// The line under the seats ("Waiting for players", "Starting...").
    pub status: String,
    /// For the host: where friends join.
    pub address: String,
    /// The last chat lines (name, text).
    pub chat: Vec<(String, String)>,
    /// Chat line being typed.
    pub typing: Option<String>,
    /// The game is being made ready: nothing can be changed.
    pub starting: bool,
}

/// The join form (before connecting).
#[derive(Debug, Clone, PartialEq, Hash)]
pub struct Form {
    pub address: String,
    pub name: String,
    pub port: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Row {
    Address,
    Name,
    Colour,
    /// Team Fights (in place of Colour): the side.
    Team,
    Character,
    /// Starting gear: 0 helmet, 1 shoulder guard, 2 shield.
    Gear(u8),
    Mode,
    /// Team Fights, the host: fighters a side, the arena.
    TeamSize,
    TeamPlace,
    Begin,
    Join,
    Leave,
}

impl Row {
    fn label(self, form: bool) -> &'static str {
        match self {
            Row::Address => "Host's address",
            Row::Name => "Your name",
            Row::Colour => "Armour colour",
            Row::Team => "Team",
            Row::TeamSize => "Fighters a side",
            Row::TeamPlace => "Arena",
            Row::Character => "Character",
            Row::Gear(0) => "Helmet",
            Row::Gear(1) => "Shoulders",
            Row::Gear(_) => "Shield",
            Row::Mode => "Mode",
            Row::Begin => "Begin",
            Row::Join => "Join",
            Row::Leave if form => "Back",
            Row::Leave => "Leave the lobby",
        }
    }
}

/// What the player asked for this frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    None,
    /// Leave the lobby (or close the join form).
    Leave,
    /// Host: begin with the mode shown.
    Begin,
    Name(String),
    Colour(i32),
    /// The other side.
    Team,
    /// Host: Team Fights' setup.
    Teams(TeamSetup),
    Character(i32),
    /// Gear of a kind, a step.
    Gear(u8, i32),
    Mode(u8),
    /// The join form: connect.
    Join(Form),
}

pub struct LobbyUi {
    /// The join form is up (no connection yet).
    pub form: Option<Form>,
    cursor: Row,
    prev: u16,
    /// A text row being typed: (row, text so far).
    pub editing: Option<(Row, String)>,
    fonts: Fonts,
    painted: Option<u64>,
    /// The pointer in window pixels, and the window size last painted.
    pointer: Option<(f32, f32)>,
    size: (u32, u32),
    /// A left click waiting for the next step.
    clicked: bool,
    /// The pointer moved since the last step (it picks the row under it).
    moved: bool,
}

impl Default for LobbyUi {
    fn default() -> Self {
        LobbyUi {
            form: None,
            cursor: Row::Name,
            prev: 0,
            editing: None,
            fonts: Fonts::new(),
            painted: None,
            pointer: None,
            size: (0, 0),
            clicked: false,
            moved: false,
        }
    }
}

/// The rows, top to bottom.
pub fn rows(v: &View, form: bool) -> Vec<Row> {
    let teams = v.mode == MODE_TEAMS;
    let colour = if teams { Row::Team } else { Row::Colour };
    if form {
        vec![Row::Address, Row::Name, Row::Join, Row::Leave]
    } else if v.starting {
        vec![Row::Leave]
    } else if v.host {
        let setup: &[Row] = if teams { &[Row::TeamSize, Row::TeamPlace] } else { &[] };
        [&[Row::Name, colour, Row::Gear(0), Row::Gear(1), Row::Gear(2), Row::Mode], setup, &[Row::Begin, Row::Leave]].concat()
    } else {
        vec![Row::Name, colour, Row::Character, Row::Gear(0), Row::Gear(1), Row::Gear(2), Row::Leave]
    }
}

/// The next mode the host may pick from `from` in direction `dir`.
pub fn next_mode(modes: [bool; MODES.len()], from: u8, dir: i32) -> u8 {
    let mut m = from as i32;
    for _ in 0..MODES.len() {
        m = (m + dir).rem_euclid(MODES.len() as i32);
        if modes[m as usize] {
            return m as u8;
        }
    }
    from
}

/// Players seated.
pub fn seated(v: &View) -> usize {
    v.seats.iter().flatten().count()
}

impl LobbyUi {
    /// Opens the join form.
    pub fn open_form(&mut self, address: &str, name: &str, port: u16) {
        self.form = Some(Form { address: address.to_string(), name: name.to_string(), port });
        self.cursor = if address.trim().is_empty() { Row::Address } else { Row::Join };
        self.editing = None;
        self.painted = None;
    }

    /// The pointer moved (window pixels; None: it left the window).
    pub fn pointer(&mut self, p: Option<(f32, f32)>) {
        if p != self.pointer {
            self.moved = true;
        }
        self.pointer = p;
    }

    /// A left click (taken by the next step).
    pub fn click(&mut self) {
        self.clicked = true;
    }

    /// The row under the pointer, if any.
    fn row_at(&self, v: &View) -> Option<Row> {
        let p = self.pointer?;
        let (w, h) = self.size;
        if w == 0 || h == 0 {
            return None;
        }
        hit(w as f32, h as f32, v, self.form.is_some(), p)
    }

    /// One frame of menu buttons (every device, PS2 layout by position).
    pub fn step(&mut self, buttons: u16, v: &View) -> Act {
        let mut new = buttons & !self.prev;
        self.prev = buttons;
        let clicked = std::mem::take(&mut self.clicked);
        let moved = std::mem::take(&mut self.moved);
        let under = if clicked || moved { self.row_at(v) } else { None };
        if let Some((row, _)) = &self.editing {
            // Typing (on the keyboard): the controller's Cross / Start, or
            // a click away from the row, keeps the text; Circle drops it.
            let row = *row;
            if new & (btn::CROSS | btn::START) != 0 || (clicked && under != Some(row)) {
                return self.finish(true).unwrap_or(Act::None);
            }
            if new & (btn::CIRCLE | btn::TRIANGLE) != 0 {
                return self.finish(false).unwrap_or(Act::None);
            }
            return Act::None;
        }
        let form = self.form.is_some();
        let rows = rows(v, form);
        if !rows.contains(&self.cursor) {
            self.cursor = rows[0];
        }
        // The pointer picks the row under it; a click on it is Cross.
        if let Some(r) = under.filter(|r| rows.contains(r)) {
            self.cursor = r;
            if clicked {
                new |= btn::CROSS;
            }
        }
        let at = rows.iter().position(|r| *r == self.cursor).unwrap_or(0);
        if new & btn::UP != 0 {
            self.cursor = rows[(at + rows.len() - 1) % rows.len()];
        }
        if new & btn::DOWN != 0 {
            self.cursor = rows[(at + 1) % rows.len()];
        }
        let dir = if new & btn::LEFT != 0 {
            -1
        } else if new & btn::RIGHT != 0 {
            1
        } else {
            0
        };
        if new & (btn::CIRCLE | btn::TRIANGLE) != 0 {
            return Act::Leave;
        }
        let confirm = new & (btn::CROSS | btn::START) != 0;
        match self.cursor {
            Row::Colour if dir != 0 => Act::Colour(dir),
            Row::Colour if confirm => Act::Colour(1),
            Row::Team if dir != 0 || confirm => Act::Team,
            Row::TeamSize if dir != 0 || confirm => Act::Teams(v.setup.step_size(if dir == 0 { 1 } else { dir })),
            Row::TeamPlace if dir != 0 || confirm => Act::Teams(v.setup.step_place(if dir == 0 { 1 } else { dir })),
            Row::Character if dir != 0 => Act::Character(dir),
            Row::Character if confirm => Act::Character(1),
            Row::Gear(k) if dir != 0 => Act::Gear(k, dir),
            Row::Gear(k) if confirm => Act::Gear(k, 1),
            Row::Mode if dir != 0 || confirm => {
                let m = next_mode(v.modes, v.mode, if dir == 0 { 1 } else { dir });
                if m != v.mode {
                    Act::Mode(m)
                } else {
                    Act::None
                }
            }
            Row::Address | Row::Name if confirm => {
                let text = match (self.cursor, &self.form) {
                    (Row::Address, Some(f)) => f.address.clone(),
                    (Row::Name, Some(f)) => f.name.clone(),
                    _ => v.seats.get(v.me).and_then(|s| s.as_ref()).map(|s| s.0.clone()).unwrap_or_default(),
                };
                self.editing = Some((self.cursor, text));
                Act::None
            }
            Row::Begin if confirm => {
                if seated(v) >= 2 && v.modes[v.mode as usize % MODES.len()] {
                    Act::Begin
                } else {
                    Act::None
                }
            }
            Row::Join if confirm => match &self.form {
                Some(f) if !f.address.trim().is_empty() => Act::Join(f.clone()),
                _ => {
                    self.cursor = Row::Address;
                    Act::None
                }
            },
            Row::Leave if confirm => Act::Leave,
            _ => Act::None,
        }
    }

    /// A key while a text row is being typed: Some if taken. `typed` is
    /// what the press typed (keyboard layout and Shift applied); without
    /// it the key's own letter is used. Enter keeps the text, Esc drops it.
    pub fn key(&mut self, code: KeyCode, typed: Option<&str>, shift: bool, repeat: bool) -> Option<Act> {
        let (row, text) = self.editing.as_mut()?;
        let row = *row;
        match code {
            KeyCode::Enter | KeyCode::NumpadEnter => {
                // A held Enter (the one that started typing) never ends it.
                if repeat {
                    return Some(Act::None);
                }
                self.finish(true)
            }
            KeyCode::Escape => {
                if repeat {
                    return Some(Act::None);
                }
                self.finish(false)
            }
            KeyCode::Backspace => {
                text.pop();
                Some(Act::None)
            }
            _ => {
                let max = if row == Row::Address { 60 } else { crate::online::NAME_MAX };
                let s: String = match typed {
                    Some(t) => t.to_string(),
                    None => crate::settings_menu::key_char(code).map(|c| if shift { c.to_ascii_uppercase() } else { c }).into_iter().collect(),
                };
                for ch in s.chars() {
                    // An address has no spaces.
                    if row == Row::Address && ch.is_whitespace() {
                        continue;
                    }
                    if text.chars().count() < max {
                        text.push(ch);
                    }
                }
                Some(Act::None)
            }
        }
    }

    /// Ends typing: `keep` keeps the text.
    fn finish(&mut self, keep: bool) -> Option<Act> {
        let (row, text) = self.editing.take()?;
        // The press that ended it is not seen again as a new one.
        self.prev |= btn::CROSS | btn::START | btn::CIRCLE | btn::TRIANGLE;
        if !keep {
            return Some(Act::None);
        }
        let t = text.trim().to_string();
        match (&mut self.form, row) {
            (Some(f), Row::Address) => {
                f.address = t;
                self.cursor = Row::Join;
                Some(Act::None)
            }
            (Some(f), Row::Name) => {
                f.name = crate::online::clean_name(&t);
                Some(Act::Name(f.name.clone()))
            }
            (None, Row::Name) => Some(Act::Name(crate::online::clean_name(&t))),
            _ => Some(Act::None),
        }
    }

    /// A new full-window canvas when anything shown changed.
    pub fn paint(&mut self, w: u32, h: u32, v: &View) -> Option<Canvas> {
        use std::hash::{Hash, Hasher};
        let mut hs = std::collections::hash_map::DefaultHasher::new();
        (w, h, v, &self.form, self.cursor, &self.editing).hash(&mut hs);
        let key = hs.finish();
        if self.painted == Some(key) {
            return None;
        }
        self.painted = Some(key);
        self.size = (w, h);
        Some(paint(&self.fonts, w, h, v, self.form.as_ref(), self.cursor, self.editing.as_ref()))
    }

    /// Forces a repaint next time (the screen was hidden).
    pub fn dirty(&mut self) {
        self.painted = None;
    }
}

const NUMERALS: [&str; 4] = ["I", "II", "III", "IV"];

/// The curia behind the players: marble columns, the senators' curved
/// tiers (faint figures on them) and the front bench.
fn senate(c: &mut Canvas, wf: f32, hf: f32) {
    let cx = wf / 2.0;
    let marble = |a: f32| [0.62, 0.57, 0.49, a];
    // Columns along the back wall.
    let n = 10;
    for i in 0..n {
        let x = wf * (i as f32 + 0.5) / n as f32;
        let w = hf * 0.034;
        let (top, bot) = (hf * 0.03, hf * 0.42);
        c.rect(x - w / 2.0, top, w, bot - top, marble(0.10));
        for f in [-0.25f32, 0.0, 0.25] {
            c.line((x + f * w, top + hf * 0.02), (x + f * w, bot - hf * 0.01), (hf * 0.0015).max(1.0), [0.0, 0.0, 0.0, 0.10]);
        }
        c.rect(x - w * 0.8, top - hf * 0.006, w * 1.6, hf * 0.014, marble(0.14));
        c.rect(x - w * 0.75, bot, w * 1.5, hf * 0.012, marble(0.12));
    }
    // An architrave over them.
    c.rect(0.0, hf * 0.012, wf, hf * 0.012, marble(0.12));
    // Tiers: curved benches, the far ones higher and fainter.
    let base = hf * 0.66;
    for (i, (rx, ry)) in [(wf * 0.52, hf * 0.40), (wf * 0.45, hf * 0.32), (wf * 0.38, hf * 0.245)].iter().enumerate() {
        let a = 0.16 + 0.05 * i as f32;
        let t = hf * 0.016;
        // Drawn whole; the floor hides the lower half.
        let (rx, ry) = (*rx, *ry);
        let arc = |cy: f32, w: f32| {
            move |px: f32, py: f32| {
                if py > base {
                    return 1e9;
                }
                let (u, v) = ((px - cx) / rx, (py - cy) / ry);
                ((u.hypot(v) - 1.0) * rx.min(ry)).abs() - w / 2.0
            }
        };
        c.sdf(cx - rx - t, base - ry - t, cx + rx + t, base, marble(a), arc(base, t));
        c.sdf(cx - rx - t, base - ry, cx + rx + t, base, [0.0, 0.0, 0.0, a * 0.9], arc(base + t * 0.7, t * 0.3));
        // Senators: faint heads and shoulders along the tier.
        let count = 26 - 4 * i;
        for s in 0..count {
            let f = (s as f32 + 0.5) / count as f32;
            let th = std::f32::consts::PI * (1.0 + 0.08 + 0.84 * f);
            let p = (cx + rx * th.cos(), base + ry * th.sin() - t * 0.6);
            // Keep the middle clear above the players.
            if (p.0 - cx).abs() < wf * 0.08 && i == 2 {
                continue;
            }
            let r = hf * (0.009 + 0.002 * i as f32);
            c.ellipse(p.0, p.1 - r * 2.6, r, r * 1.15, [0.80, 0.74, 0.64, 0.10 + 0.03 * i as f32]);
            c.ellipse(p.0, p.1 - r * 0.6, r * 2.0, r * 1.2, [0.85, 0.82, 0.74, 0.08 + 0.03 * i as f32]);
        }
    }
    // The floor: the curia's patterned marble, darker.
    c.rect_with(0.0, base - hf * 0.005, wf, hf - base, |x, y| {
        let d = ((x - cx) / wf).abs();
        let check = (((x / (hf * 0.06)).floor() + (y / (hf * 0.06)).floor()) as i32 & 1) as f32;
        [0.05 + 0.012 * check, 0.04 + 0.01 * check, 0.03 + 0.008 * check, 1.0 - 0.15 * d]
    });
    // The front bench the players sit on.
    let (bx, bw) = (cx - wf * 0.44, wf * 0.88);
    let by = hf * 0.45;
    c.rect(bx, by - hf * 0.004, bw, hf * 0.014, marble(0.45));
    c.rect(bx, by + hf * 0.01, bw, hf * 0.05, [0.30, 0.27, 0.22, 0.55]);
    c.line((bx, by + hf * 0.01), (bx + bw, by + hf * 0.01), (hf * 0.002).max(1.0), [0.0, 0.0, 0.0, 0.4]);
}

/// A bronze sella curulis (the magistrate's folding chair) at a seat.
fn chair(c: &mut Canvas, x: f32, y: f32, u: f32, taken: bool) {
    let bronze = [0.72, 0.55, 0.28, if taken { 0.9 } else { 0.4 }];
    let t = (u * 0.45).max(1.0);
    c.line((x - 4.0 * u, y), (x + 4.0 * u, y + 5.0 * u), t, bronze);
    c.line((x + 4.0 * u, y), (x - 4.0 * u, y + 5.0 * u), t, bronze);
    c.line((x - 4.5 * u, y + 5.0 * u), (x - 3.0 * u, y + 5.0 * u), t, bronze);
    c.line((x + 3.0 * u, y + 5.0 * u), (x + 4.5 * u, y + 5.0 * u), t, bronze);
    c.rrect(x - 5.0 * u, y - 0.9 * u, 10.0 * u, 1.1 * u, 0.4 * u, [0.55, 0.12, 0.10, if taken { 0.95 } else { 0.4 }]);
}

/// A trapezoid: top edge `tw` wide at `ty`, bottom `bw` wide at `by`.
fn trap(c: &mut Canvas, x: f32, ty: f32, tw: f32, by: f32, bw: f32, col: Rgba) {
    let (a, b) = ((x - tw / 2.0, ty), (x + tw / 2.0, ty));
    let (d, e) = ((x - bw / 2.0, by), (x + bw / 2.0, by));
    c.triangle(a, b, e, col);
    c.triangle(a, e, d, col);
}

/// A seated gladiator in armour colour `col`, facing us (the host wears a
/// gold laurel crown).
fn figure(c: &mut Canvas, x: f32, seat: f32, u: f32, col: Rgba, host: bool, octavianus: bool, gear: [u8; 3]) {
    if octavianus {
        figure_octavianus(c, x, seat, u, col, host && gear[0] == 0);
    } else {
        figure_agrippa(c, x, seat, u, col, host && gear[0] == 0);
    }
    figure_gear(c, x, seat, u, col, host, gear);
}

/// The starting gear on a seated figure, in the player's colour over the
/// metal (as the game tints it): helmet, a shoulder guard on the left
/// shoulder, a round shield leaning on the right knee.
fn figure_gear(c: &mut Canvas, x: f32, seat: f32, u: f32, col: Rgba, host: bool, gear: [u8; 3]) {
    let metal = |base: [f32; 3], k: f32| -> Rgba {
        let l = 0.299 * base[0] + 0.587 * base[1] + 0.114 * base[2];
        let lc = (0.299 * col[0] + 0.587 * col[1] + 0.114 * col[2]).max(0.05);
        let m = |i: usize| ((base[i] + (col[i] / lc * l - base[i]) * 0.6) * k).clamp(0.0, 1.0);
        [m(0), m(1), m(2), 1.0]
    };
    let iron = [0.55, 0.56, 0.58];
    let gold = [0.85, 0.68, 0.28];
    let silver = [0.78, 0.79, 0.80];
    // Shoulder guard (viewer's right = the figure's left shoulder).
    if gear[1] > 0 {
        let b = if gear[1] == 2 { gold } else { iron };
        for i in 0..3 {
            let y = seat - 11.6 * u + i as f32 * 1.1 * u;
            c.ellipse(x + 5.0 * u, y, 2.7 * u - i as f32 * 0.2 * u, 1.2 * u, metal(b, 1.0 - 0.12 * i as f32));
        }
    }
    // Helmet: a bowl with a brim, iron with a red plume, gold, or the big
    // silver crested one.
    if gear[0] > 0 {
        let b = match gear[0] {
            2 => gold,
            3 => silver,
            _ => iron,
        };
        let hy = seat - 16.6 * u;
        c.ellipse(x, hy, 2.8 * u, 2.4 * u, metal(b, 0.95));
        c.rect(x - 3.1 * u, hy + 0.9 * u, 6.2 * u, 0.9 * u, metal(b, 0.75));
        // Cheek guards.
        for s in [-1.0f32, 1.0] {
            c.rect(x + s * 2.0 * u - 0.5 * u, hy + 1.4 * u, 1.0 * u, 2.4 * u, metal(b, 0.8));
        }
        match gear[0] {
            1 => trap(c, x, hy - 4.6 * u, 0.8 * u, hy - 2.0 * u, 2.2 * u, metal([0.75, 0.12, 0.10], 1.0)),
            3 => {
                trap(c, x, hy - 3.6 * u, 1.4 * u, hy - 1.8 * u, 2.6 * u, metal(b, 1.05));
                c.ellipse(x, hy - 3.4 * u, 3.4 * u, 1.3 * u, metal([0.75, 0.12, 0.10], 0.95));
            }
            _ => {}
        }
        if host {
            // The host's laurel sits on the helmet.
            wreath(c, x, hy + 0.2 * u, 3.2 * u, 15f32.to_radians(), (-85f32).to_radians(), false, [GOLD[0], GOLD[1], GOLD[2], 1.0]);
        }
    }
    // Round shield on the figure's right (viewer's left), rim and boss.
    if gear[2] > 0 {
        let sx = x - 6.4 * u;
        let sy = seat - 3.0 * u;
        c.ellipse(sx, sy, 4.4 * u, 4.4 * u, metal([0.72, 0.52, 0.25], 0.8));
        c.ellipse(sx, sy, 3.8 * u, 3.8 * u, metal([0.62, 0.22, 0.14], 1.0));
        c.ellipse(sx, sy, 1.1 * u, 1.1 * u, metal([0.85, 0.68, 0.28], 1.0));
    }
}

/// Agrippa seated: armour in the player's colour, a cape, short dark hair.
fn figure_agrippa(c: &mut Canvas, x: f32, seat: f32, u: f32, col: Rgba, host: bool) {
    let shade = |k: f32| [col[0] * k, col[1] * k, col[2] * k, 1.0];
    let skin = [0.74, 0.55, 0.40, 1.0];
    let skin_d = [0.60, 0.43, 0.31, 1.0];
    let tunic = [0.42, 0.13, 0.10, 1.0];
    // Cape behind.
    trap(c, x, seat - 11.5 * u, 10.0 * u, seat + 3.5 * u, 13.0 * u, shade(0.45));
    // Shins and sandals.
    for s in [-1.0f32, 1.0] {
        c.rect(x + s * 2.2 * u - 0.9 * u, seat + 1.0 * u, 1.8 * u, 4.8 * u, skin_d);
        c.rect(x + s * 2.2 * u - 1.1 * u, seat + 5.2 * u, 2.2 * u, 0.9 * u, [0.25, 0.17, 0.10, 1.0]);
        // Greaves.
        c.rect(x + s * 2.2 * u - 1.0 * u, seat + 1.8 * u, 2.0 * u, 2.4 * u, shade(0.8));
    }
    // Kilt (pteruges strips over a tunic).
    trap(c, x, seat - 4.2 * u, 6.8 * u, seat + 1.6 * u, 9.6 * u, tunic);
    for i in 0..5 {
        let sx = x + (i as f32 - 2.0) * 1.7 * u;
        c.rect(sx - 0.65 * u, seat - 3.8 * u, 1.3 * u, 4.2 * u, shade(0.7));
    }
    // Cuirass: lighter at the chest, a belt.
    trap(c, x, seat - 12.0 * u, 8.6 * u, seat - 4.0 * u, 6.6 * u, shade(0.9));
    trap(c, x, seat - 12.0 * u, 7.0 * u, seat - 8.5 * u, 6.0 * u, shade(1.05_f32.min(1.0 / col[0].max(col[1]).max(col[2]).max(0.01))));
    c.rect(x - 3.4 * u, seat - 4.6 * u, 6.8 * u, 0.9 * u, [0.80, 0.62, 0.25, 1.0]);
    // Arms resting on the knees.
    for s in [-1.0f32, 1.0] {
        c.line((x + s * 5.0 * u, seat - 10.8 * u), (x + s * 4.6 * u, seat - 3.0 * u), 1.7 * u, skin);
        c.ellipse(x + s * 4.4 * u, seat - 1.8 * u, 1.0 * u, 1.0 * u, skin);
        // Shoulder plates.
        c.ellipse(x + s * 4.8 * u, seat - 11.2 * u, 2.3 * u, 1.5 * u, shade(0.95));
        c.rect(x + s * 4.75 * u - 0.95 * u, seat - 7.2 * u, 1.9 * u, 1.2 * u, [0.55, 0.40, 0.20, 1.0]);
    }
    // Neck and head, short dark hair.
    c.rect(x - 1.0 * u, seat - 14.0 * u, 2.0 * u, 2.4 * u, skin_d);
    c.ellipse(x, seat - 15.6 * u, 2.2 * u, 2.7 * u, skin);
    trap(c, x, seat - 18.2 * u, 3.2 * u, seat - 16.2 * u, 4.6 * u, [0.12, 0.09, 0.07, 1.0]);
    if host {
        wreath(c, x, seat - 15.8 * u, 2.9 * u, 15f32.to_radians(), (-85f32).to_radians(), false, [GOLD[0], GOLD[1], GOLD[2], 1.0]);
    }
}

/// Octavianus seated: no armour, a tunic in the player's colour over a
/// cream undershirt, a rope belt, chin-length fair hair.
fn figure_octavianus(c: &mut Canvas, x: f32, seat: f32, u: f32, col: Rgba, host: bool) {
    let shade = |k: f32| [col[0] * k, col[1] * k, col[2] * k, 1.0];
    let skin = [0.80, 0.62, 0.47, 1.0];
    let skin_d = [0.66, 0.49, 0.37, 1.0];
    let cream = [0.86, 0.80, 0.66, 1.0];
    let hair = [0.86, 0.71, 0.38, 1.0];
    let hair_d = [0.66, 0.51, 0.24, 1.0];
    // Shins, sandal straps.
    for s in [-1.0f32, 1.0] {
        c.rect(x + s * 2.0 * u - 0.8 * u, seat + 1.0 * u, 1.6 * u, 4.8 * u, skin_d);
        c.rect(x + s * 2.0 * u - 1.0 * u, seat + 5.2 * u, 2.0 * u, 0.8 * u, [0.30, 0.21, 0.12, 1.0]);
        for k in 0..3 {
            c.rect(x + s * 2.0 * u - 0.85 * u, seat + 2.2 * u + k as f32 * 1.0 * u, 1.7 * u, 0.3 * u, [0.30, 0.21, 0.12, 1.0]);
        }
    }
    // Cream skirt, then the tunic over it.
    trap(c, x, seat - 3.0 * u, 7.0 * u, seat + 2.0 * u, 8.8 * u, cream);
    trap(c, x, seat - 11.6 * u, 7.6 * u, seat - 1.0 * u, 7.8 * u, shade(0.85));
    trap(c, x, seat - 11.6 * u, 6.6 * u, seat - 8.6 * u, 6.0 * u, shade(0.95));
    // Rope belt with a gold clasp; a satchel strap across.
    c.rect(x - 3.6 * u, seat - 4.8 * u, 7.2 * u, 0.6 * u, [0.70, 0.60, 0.42, 1.0]);
    c.ellipse(x, seat - 4.5 * u, 0.7 * u, 0.6 * u, [0.92, 0.75, 0.30, 1.0]);
    c.line((x - 3.4 * u, seat - 11.2 * u), (x + 3.4 * u, seat - 5.6 * u), 0.6 * u, [0.42, 0.29, 0.16, 1.0]);
    // Bare arms, short cream sleeves.
    for s in [-1.0f32, 1.0] {
        c.ellipse(x + s * 4.2 * u, seat - 10.6 * u, 1.7 * u, 1.3 * u, cream);
        c.line((x + s * 4.4 * u, seat - 9.6 * u), (x + s * 4.4 * u, seat - 3.0 * u), 1.5 * u, skin);
        c.ellipse(x + s * 4.3 * u, seat - 1.8 * u, 0.9 * u, 0.9 * u, skin);
    }
    // Neck, head, fair hair to the chin with a side fringe.
    c.rect(x - 0.9 * u, seat - 14.0 * u, 1.8 * u, 2.4 * u, skin_d);
    trap(c, x, seat - 17.6 * u, 5.0 * u, seat - 13.4 * u, 5.4 * u, hair_d);
    c.ellipse(x, seat - 15.6 * u, 2.1 * u, 2.6 * u, skin);
    trap(c, x, seat - 18.4 * u, 3.6 * u, seat - 16.4 * u, 5.0 * u, hair);
    trap(c, x - 0.8 * u, seat - 16.8 * u, 2.6 * u, seat - 15.8 * u, 1.0 * u, hair);
    if host {
        wreath(c, x, seat - 15.8 * u, 2.9 * u, 15f32.to_radians(), (-85f32).to_radians(), false, [GOLD[0], GOLD[1], GOLD[2], 1.0]);
    }
}

/// One laurel leaf: a pointed oval `len` long (half), `wid` wide (half),
/// turned `ang` radians.
fn leaf(c: &mut Canvas, cx: f32, cy: f32, len: f32, wid: f32, ang: f32, col: Rgba) {
    let (s, co) = ang.sin_cos();
    c.sdf(cx - len, cy - len, cx + len, cy + len, col, |px, py| {
        let (dx, dy) = (px - cx, py - cy);
        let u = (dx * co + dy * s) / len;
        let v = (-dx * s + dy * co) / wid;
        // Pointed ends: narrower towards the tips.
        let v = v / (1.0 - 0.35 * u * u).max(0.2);
        (u.hypot(v) - 1.0) * wid
    });
}

/// The host's gold laurel wreath around a seat's numeral: two branches
/// rising from a tie at the bottom, leaves in pairs, open at the top.
#[allow(dead_code)]
fn laurel(c: &mut Canvas, cx: f32, cy: f32, r: f32, col: Rgba) {
    wreath(c, cx, cy, r, 80f32.to_radians(), (-55f32).to_radians(), true, col);
}

/// Laurel branches on a circle `r` round (`cx`, `cy`), both sides, from
/// angle `a0` up to `a1` (radians, 0 = right, negative = up); `tie`: the
/// bow at the bottom.
fn wreath(c: &mut Canvas, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, tie: bool, col: Rgba) {
    let n = 7;
    let t = (r * 0.035).max(1.0);
    for side in [-1.0f32, 1.0] {
        let at = |a: f32| (cx + side * r * a.cos(), cy + r * a.sin());
        let mut prev = at(a0);
        for k in 0..n {
            let a = a0 + (a1 - a0) * k as f32 / (n - 1) as f32;
            let p = at(a);
            c.line(prev, p, t, col);
            prev = p;
            // Going up the branch.
            let (tx, ty) = (side * r * a.sin(), -r * a.cos());
            let dir = ty.atan2(tx);
            let size = r * (0.28 - 0.012 * k as f32);
            for (off, tilt) in [(1.0f32, 0.55f32), (-1.0, -0.55)] {
                let ang = dir + side * tilt;
                let (s, co) = ang.sin_cos();
                // The leaf's base sits on the branch.
                let lx = p.0 + co * size * 0.9 + off * 0.0;
                let ly = p.1 + s * size * 0.9;
                leaf(c, lx, ly, size, size * 0.38, ang, col);
            }
        }
        // A berry at the tip.
        let tip = at(a1 - 0.12);
        c.ellipse(tip.0, tip.1, r * 0.06, r * 0.06, col);
    }
    if !tie {
        return;
    }
    // The tie at the bottom.
    let b = (cx, cy + r * 0.98);
    c.diamond(b.0, b.1, r * 0.1, col);
    c.line((b.0 - r * 0.2, b.1 + r * 0.16), b, t * 1.4, col);
    c.line((b.0 + r * 0.2, b.1 + r * 0.16), b, t * 1.4, col);
}

fn edge(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, t: f32, col: Rgba) {
    c.line((x, y), (x + w, y), t, col);
    c.line((x, y + h), (x + w, y + h), t, col);
    c.line((x, y), (x, y + h), t, col);
    c.line((x + w, y), (x + w, y + h), t, col);
}

fn fit(f: &Fonts, face: Face, mut size: f32, text: &str, width: f32) -> f32 {
    while size > 6.0 && Canvas::measure(f, face, size, text) > width {
        size *= 0.92;
    }
    size
}

/// The row drawn at window pixel `p` (the same places `paint` and
/// `paint_form` put them), if any.
fn hit(wf: f32, hf: f32, v: &View, form: bool, p: (f32, f32)) -> Option<Row> {
    let cx = wf / 2.0;
    if form {
        if (p.0 - cx).abs() > hf * 0.46 {
            return None;
        }
        let rows = [Row::Address, Row::Name, Row::Join, Row::Leave];
        return rows.iter().enumerate().find(|(i, _)| (p.1 - (hf * (0.36 + 0.08 * *i as f32) - hf * 0.013)).abs() < hf * 0.04).map(|(_, r)| *r);
    }
    let rows = if v.starting { vec![Row::Mode, Row::Leave] } else { rows(v, false) };
    // Starting gear, bottom right.
    let gx = wf - wf * 0.025;
    let mut gy = hf * 0.62 + hf * 0.065;
    for r in rows.iter().filter(|r| matches!(r, Row::Gear(_))) {
        if p.0 <= gx && p.0 >= gx - hf * 0.35 && p.1 >= gy - hf * 0.055 && p.1 <= gy + hf * 0.013 {
            return Some(*r);
        }
        gy += hf * 0.068;
    }
    if (p.0 - cx).abs() > hf * 0.42 {
        return None;
    }
    let (row_top, step) = (hf * 0.65, row_step(&rows) * hf);
    rows.iter()
        .filter(|r| !matches!(r, Row::Gear(_)))
        .enumerate()
        .find(|(i, _)| (p.1 - (row_top + step * *i as f32 - hf * 0.011)).abs() < step * 0.5)
        .map(|(_, r)| *r)
}

/// The middle rows' step (share of the height): closer with Team Fights'.
fn row_step(rows: &[Row]) -> f32 {
    if rows.contains(&Row::TeamSize) {
        0.038
    } else {
        0.05
    }
}

fn paint(f: &Fonts, w: u32, h: u32, v: &View, form: Option<&Form>, cursor: Row, editing: Option<&(Row, String)>) -> Canvas {
    let mut c = Canvas::new(w, h);
    let (wf, hf) = (w as f32, h as f32);
    c.rect_with(0.0, 0.0, wf, hf, |x, y| {
        let t = ((x - wf * 0.5) / (wf * 0.5)).abs().min(1.0);
        let u = (y / hf - 0.5).abs() * 2.0;
        [0.04, 0.028, 0.016, 0.95 - 0.07 * t * t - 0.03 * u]
    });
    let cx = wf / 2.0;
    let gold_a = |a: f32| [GOLD[0], GOLD[1], GOLD[2], a];
    let t = (hf * 0.003).max(1.0);
    // Head: the title between two rules, a laurel-like row of diamonds.
    let title = if form.is_some() { "Join an Online Game" } else { "Online Co-op" };
    shadowed(&mut c, f, Face::Cinzel, hf * 0.07, cx, hf * 0.11, title, GOLD);
    let rule_y = hf * 0.135;
    c.line((cx - hf * 0.42, rule_y), (cx - hf * 0.03, rule_y), t * 0.8, gold_a(0.6));
    c.line((cx + hf * 0.03, rule_y), (cx + hf * 0.42, rule_y), t * 0.8, gold_a(0.6));
    c.diamond(cx, rule_y, hf * 0.009, gold_a(0.9));
    if let Some(fm) = form {
        paint_form(&mut c, f, w, h, fm, cursor, editing);
        return c;
    }
    let n = seated(v);
    let sub = if v.host { format!("Your lobby \u{2022} {n}/4 players") } else { format!("Lobby \u{2022} {n}/4 players") };
    shadowed(&mut c, f, Face::Belleza, hf * 0.032, cx, hf * 0.18, &sub, NOTE);
    // The curia: the senators' tiers behind, and on the front bench the
    // four players, each in their armour colour.
    senate(&mut c, wf, hf);
    let teams = v.mode == MODE_TEAMS;
    let seat_y = hf * 0.45;
    let step_x = (wf * 0.2).min(hf * 0.4);
    for k in 0..4 {
        let fx = cx + (k as f32 - 1.5) * step_x;
        let seat = v.seats[k].as_ref();
        let mine = seat.is_some() && k == v.me;
        let u = hf * 0.0095;
        chair(&mut c, fx, seat_y, u, seat.is_some());
        if let Some((_, col, ch, gear)) = seat {
            figure(&mut c, fx, seat_y, u, if teams { team_rgba(v.teams[k]) } else { colour_rgba(*col) }, k == 0, k > 0 && is_octavianus(*ch), *gear);
        }
        // The plaque under the seat.
        let pw = step_x * 0.86;
        let ph = hf * 0.085;
        let py = seat_y + hf * 0.075;
        let px = fx - pw / 2.0;
        c.rect(px, py, pw, ph, if seat.is_some() { [0.20, 0.17, 0.13, 0.92] } else { [0.08, 0.07, 0.06, 0.75] });
        edge(&mut c, px, py, pw, ph, t * if mine { 1.6 } else { 0.8 }, if mine { gold_a(1.0) } else if seat.is_some() { gold_a(0.5) } else { [OFF[0], OFF[1], OFF[2], 0.35] });
        match seat {
            Some((name, col, ch, _)) => {
                let line = format!("{}  {name}", NUMERALS[k]);
                let size = fit(f, Face::Cinzel, hf * 0.032, &line, pw * 0.92);
                shadowed(&mut c, f, Face::Cinzel, size, fx, py + ph * 0.42, &line, LIT);
                let who = if k == 0 { "Story's hero" } else { char_name(k, *ch) };
                let look = if teams { TEAM_NAMES[v.teams[k] as usize & 1] } else { COLOURS[*col as usize % COLOURS.len()].0 };
                let mut sub = format!("{who} \u{2022} {look}");
                if k == 0 {
                    sub = format!("Host \u{2022} {sub}");
                }
                if mine {
                    sub = format!("{sub} \u{2022} You");
                }
                let ss = fit(f, Face::Belleza, hf * 0.021, &sub, pw * 0.92);
                shadowed(&mut c, f, Face::Belleza, ss, fx, py + ph * 0.8, &sub, if k == 0 { GOLD } else { DIM });
            }
            None => {
                shadowed(&mut c, f, Face::Cinzel, hf * 0.026, fx, py + ph * 0.45, NUMERALS[k], OFF);
                shadowed(&mut c, f, Face::Belleza, hf * 0.021, fx, py + ph * 0.8, "Waiting for a player", OFF);
            }
        }
    }
    // The rows (once begun: the mode picked, shown, and Leave).
    let rows = if v.starting { vec![Row::Mode, Row::Leave] } else { rows(v, false) };
    let row_top = hf * 0.65;
    let step = hf * row_step(&rows);
    let me = v.seats.get(v.me).and_then(|s| s.as_ref());
    let centre: Vec<Row> = rows.iter().copied().filter(|r| !matches!(r, Row::Gear(_))).collect();
    // Starting gear: a panel bottom right (the centre column is full).
    if rows.iter().any(|r| matches!(r, Row::Gear(_))) {
        let gx = wf - wf * 0.025;
        let mut gy = hf * 0.62;
        c.text_right(f, Face::Cinzel, hf * 0.024, gx, gy, "Starting gear", gold_a(0.9));
        gy += hf * 0.065;
        for r in rows.iter().filter(|r| matches!(r, Row::Gear(_))) {
            let Row::Gear(k) = *r else { continue };
            let lit = *r == cursor;
            let k = k as usize % 3;
            let pick = me.map_or(0, |s| s.3[k]);
            let name = GEAR_NAMES[k][pick as usize % GEAR_NAMES[k].len()];
            let val = if lit { format!("<  {name}  >") } else { name.to_string() };
            let size = hf * if lit { 0.03 } else { 0.027 };
            c.text_right(f, Face::Cinzel, hf * 0.019, gx, gy - hf * 0.03, r.label(false), if lit { LIT } else { DIM });
            c.text_right(f, Face::Belleza, size, gx, gy, &val, if lit { GOLD } else { NOTE });
            if lit {
                let ry = gy - size * 0.33;
                let wv = Canvas::measure(f, Face::Belleza, size, &val);
                c.line((gx - wv - hf * 0.07, ry), (gx - wv - hf * 0.02, ry), t, gold_a(0.8));
            }
            gy += hf * 0.068;
        }
    }
    for (i, r) in centre.iter().enumerate() {
        let y = row_top + step * i as f32;
        let lit = *r == cursor;
        let value: Option<String> = match r {
            Row::Name => Some(match editing {
                Some((Row::Name, t)) => format!("{t}_"),
                _ => me.map(|s| s.0.clone()).unwrap_or_default(),
            }),
            Row::Colour => me.map(|s| format!("<  {}  >", COLOURS[s.1 as usize % COLOURS.len()].0)),
            Row::Team => Some(format!("<  {}  >", TEAM_NAMES[v.teams[v.me & 3] as usize & 1])),
            Row::TeamSize => Some(format!("<  {}  >", v.setup.size)),
            Row::TeamPlace => Some(format!("<  {}  >", v.setup.place_name())),
            Row::Character => me.map(|s| format!("<  {}  >", char_name(v.me, s.2))),
            Row::Mode if v.starting || !v.host => Some(MODES[v.mode as usize % MODES.len()].0.to_string()),
            Row::Mode => Some(format!("<  {}  >", MODES[v.mode as usize % MODES.len()].0)),
            _ => None,
        };
        let enabled = match r {
            Row::Begin => n >= 2 && v.modes[v.mode as usize % MODES.len()],
            _ => true,
        };
        let col = if !enabled { OFF } else if lit { LIT } else { DIM };
        let size = (hf * if lit { 0.036 } else { 0.032 }).min(step * 0.85);
        match value {
            Some(val) => {
                c.text_right(f, Face::Cinzel, size, cx - hf * 0.02, y, r.label(false), col);
                let vc = if lit { GOLD } else { NOTE };
                c.text(f, Face::Belleza, size, cx + hf * 0.02, y, &val, vc);
                if matches!(r, Row::Colour | Row::Team) {
                    if let Some(s) = me {
                        let cc = if *r == Row::Team { team_rgba(v.teams[v.me & 3]) } else { colour_rgba(s.1) };
                        c.diamond(cx + hf * 0.02 + Canvas::measure(f, Face::Belleza, size, &val) + hf * 0.025, y - size * 0.33, hf * 0.011, [cc[0], cc[1], cc[2], 1.0]);
                    }
                }
            }
            None => {
                let label = if *r == Row::Begin && n < 2 { "Begin (needs 2 players)" } else { r.label(false) };
                shadowed(&mut c, f, Face::Cinzel, size, cx, y, label, col);
            }
        }
        if lit {
            let ry = y - size * 0.33;
            let half = hf * 0.36;
            c.line((cx - half - hf * 0.06, ry), (cx - half, ry), t, gold_a(0.8));
            c.line((cx + half, ry), (cx + half + hf * 0.06, ry), t, gold_a(0.8));
        }
    }
    // The mode's blurb (everyone sees what was picked).
    let blurb_y = row_top + step * centre.len() as f32 + hf * 0.005;
    let setup = format!("{} a side in {}. ", v.setup.size, v.setup.place_name());
    let blurb = if v.host { MODES[v.mode as usize % MODES.len()].1.to_string() } else { format!("{}: {}{}", MODES[v.mode as usize % MODES.len()].0, if teams { setup.as_str() } else { "" }, MODES[v.mode as usize % MODES.len()].1) };
    let bs = fit(f, Face::Belleza, hf * 0.026, &blurb, wf * 0.7);
    shadowed(&mut c, f, Face::Belleza, bs, cx, blurb_y, &blurb, NOTE);
    // Status and where friends join.
    shadowed(&mut c, f, Face::Belleza, hf * 0.028, cx, hf * 0.948, &v.status, if v.starting { GOLD } else { DIM });
    if !v.address.is_empty() {
        let s = fit(f, Face::Belleza, hf * 0.022, &v.address, wf * 0.9);
        shadowed(&mut c, f, Face::Belleza, s, cx, hf * 0.978, &v.address, DIM);
    }
    // Chat, bottom left.
    let mut y = hf * 0.62;
    let lx = wf * 0.025;
    let cwid = (cx - hf * 0.45 - lx).max(hf * 0.2);
    if !v.chat.is_empty() || v.typing.is_some() {
        c.text(f, Face::Cinzel, hf * 0.024, lx, y, "Chat", gold_a(0.9));
        y += hf * 0.034;
    }
    for (who, line) in v.chat.iter().rev().take(6).collect::<Vec<_>>().into_iter().rev() {
        let s = format!("{who}: {line}");
        let size = fit(f, Face::Belleza, hf * 0.022, &s, cwid);
        c.text(f, Face::Belleza, size, lx, y, &s, NOTE);
        y += hf * 0.03;
    }
    match &v.typing {
        Some(t) => {
            c.text(f, Face::Belleza, hf * 0.022, lx, y, &format!("> {t}_"), GOLD);
        }
        None => {
            c.text(f, Face::Belleza, hf * 0.019, lx, hf * 0.86, "T: chat", OFF);
        }
    }
    let hint = if v.starting { ["", "Circle / Esc: leave"] } else { ["Up / Down: choose   Left / Right: change", "Cross / Enter: select   Circle / Esc: leave"] };
    let line = hint.join("   ");
    let line = line.trim_start();
    // On 16:10 and narrower the one line would run into the mode's text.
    let room = cx - Canvas::measure(f, Face::Belleza, bs, &blurb) / 2.0 - hf * 0.02 - lx;
    if v.starting || Canvas::measure(f, Face::Belleza, hf * 0.019, line) <= room {
        c.text(f, Face::Belleza, hf * 0.019, lx, hf * 0.89, line, OFF);
    } else {
        for (i, t) in hint.iter().enumerate() {
            c.text(f, Face::Belleza, hf * 0.019, lx, hf * (0.89 + 0.027 * i as f32), t, OFF);
        }
    }
    c
}

fn paint_form(c: &mut Canvas, f: &Fonts, w: u32, h: u32, fm: &Form, cursor: Row, editing: Option<&(Row, String)>) {
    let (wf, hf) = (w as f32, h as f32);
    let cx = wf / 2.0;
    let t = (hf * 0.003).max(1.0);
    shadowed(c, f, Face::Belleza, hf * 0.03, cx, hf * 0.2, "Type the address your friend sees when hosting, then Join.", NOTE);
    let rows = [Row::Address, Row::Name, Row::Join, Row::Leave];
    for (i, r) in rows.iter().enumerate() {
        let y = hf * (0.36 + 0.08 * i as f32);
        let lit = *r == cursor;
        let size = hf * if lit { 0.042 } else { 0.036 };
        let col = if lit { LIT } else { DIM };
        let value = match r {
            Row::Address => Some(match editing {
                Some((Row::Address, s)) => format!("{s}_"),
                _ if fm.address.is_empty() => "(press Cross / Enter, then type)".to_string(),
                _ => fm.address.clone(),
            }),
            Row::Name => Some(match editing {
                Some((Row::Name, s)) => format!("{s}_"),
                _ => fm.name.clone(),
            }),
            _ => None,
        };
        match value {
            Some(val) => {
                c.text_right(f, Face::Cinzel, size, cx - hf * 0.02, y, r.label(true), col);
                c.text(f, Face::Belleza, size, cx + hf * 0.02, y, &val, if lit { GOLD } else { NOTE });
            }
            None => shadowed(c, f, Face::Cinzel, size, cx, y, r.label(true), col),
        }
        if lit {
            let ry = y - size * 0.33;
            let half = hf * 0.4;
            c.line((cx - half - hf * 0.06, ry), (cx - half, ry), t, [GOLD[0], GOLD[1], GOLD[2], 0.8]);
            c.line((cx + half, ry), (cx + half + hf * 0.06, ry), t, [GOLD[0], GOLD[1], GOLD[2], 0.8]);
        }
    }
    let port = format!("Without a port, :{} is used. The host opens that port (TCP and UDP) on their router.", fm.port);
    let s = fit(f, Face::Belleza, hf * 0.024, &port, wf * 0.9);
    shadowed(c, f, Face::Belleza, s, cx, hf * 0.78, &port, DIM);
    shadowed(c, f, Face::Belleza, hf * 0.02, cx, hf * 0.9, "Up / Down: choose   Cross / Enter: select   Circle / Esc: back", OFF);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host_view() -> View {
        View {
            host: true,
            me: 0,
            seats: [Some(("Titus".into(), 1, 0, [1, 0, 0])), Some(("Marcus".into(), 2, 9, [3, 2, 1])), None, None],
            mode: 0,
            modes: [true, true, true, false, false, false, true],
            status: "Waiting for players".into(),
            ..Default::default()
        }
    }

    /// Team Fights' rows: the side in place of the colour, the host's
    /// setup; the pointer finds every row where it is drawn.
    #[test]
    fn team_rows() {
        let v = View { mode: MODE_TEAMS, modes: [true, true, true, false, false, true, true], ..host_view() };
        let r = rows(&v, false);
        assert!(r.contains(&Row::Team) && r.contains(&Row::TeamSize) && !r.contains(&Row::Colour));
        assert!(!rows(&View { host: false, me: 1, ..v.clone() }, false).contains(&Row::TeamSize));
        let centre: Vec<Row> = r.iter().copied().filter(|r| !matches!(r, Row::Gear(_))).collect();
        for (i, want) in centre.iter().enumerate() {
            let y = 1080.0 * (0.65 - 0.011 + 0.038 * i as f32);
            assert_eq!(hit(1920.0, 1080.0, &v, false, (960.0, y)), Some(*want));
        }
        let mut ui = LobbyUi::default();
        ui.step(0, &v);
        ui.step(btn::DOWN, &v);
        assert_eq!(ui.step(btn::RIGHT, &v), Act::Team);
        ui.cursor = Row::TeamSize;
        assert_eq!(ui.step(btn::LEFT, &v), Act::Teams(TeamSetup { size: 3, place: 0 }));
        ui.cursor = Row::TeamPlace;
        assert_eq!(ui.step(btn::RIGHT, &v), Act::Teams(TeamSetup { size: 4, place: 1 }));
    }

    #[test]
    fn rows_and_keys() {
        let mut ui = LobbyUi::default();
        let v = host_view();
        assert_eq!(ui.step(0, &v), Act::None);
        assert_eq!(ui.step(btn::DOWN, &v), Act::None);
        assert_eq!(ui.step(btn::DOWN | btn::RIGHT, &v), Act::Colour(1));
        ui.step(0, &v);
        ui.step(btn::DOWN, &v);
        assert_eq!(ui.step(btn::RIGHT, &v), Act::Gear(0, 1));
        ui.step(0, &v);
        ui.step(btn::DOWN, &v);
        ui.step(0, &v);
        ui.step(btn::DOWN, &v);
        assert_eq!(ui.step(btn::LEFT, &v), Act::Gear(2, -1));
        ui.step(0, &v);
        ui.step(btn::DOWN, &v);
        assert_eq!(ui.step(btn::RIGHT, &v), Act::Mode(1));
        ui.step(0, &v);
        // Mode can't be "carry on" at the title: wraps past it.
        let v3 = View { mode: 2, ..v.clone() };
        assert_eq!(ui.step(btn::RIGHT, &v3), Act::Mode(MODE_TRIAL));
        ui.step(0, &v);
        // Past the last one: round to the first.
        let v6 = View { mode: MODE_TRIAL, ..v.clone() };
        assert_eq!(ui.step(btn::RIGHT, &v6), Act::Mode(0));
        ui.step(0, &v);
        ui.step(btn::DOWN, &v);
        assert_eq!(ui.step(btn::CROSS, &v), Act::Begin);
        ui.step(0, &v);
        // One player: no begin.
        let alone = View { seats: [Some(("Titus".into(), 1, 0, [0; 3])), None, None, None], ..v.clone() };
        assert_eq!(ui.step(btn::CROSS, &alone), Act::None);
        assert_eq!(ui.step(btn::CIRCLE, &v), Act::Leave);
    }

    #[test]
    fn typing_a_name() {
        let mut ui = LobbyUi::default();
        let v = host_view();
        ui.step(btn::CROSS, &v);
        assert!(ui.editing.is_some());
        for _ in 0..5 {
            ui.key(KeyCode::Backspace, None, false, false);
        }
        ui.key(KeyCode::KeyG, None, true, false);
        ui.key(KeyCode::KeyA, None, false, false);
        ui.key(KeyCode::KeyI, None, false, false);
        ui.key(KeyCode::KeyU, None, false, false);
        ui.key(KeyCode::KeyS, None, false, false);
        assert_eq!(ui.key(KeyCode::Enter, None, false, false), Some(Act::Name("Gaius".into())));
        assert!(ui.editing.is_none());
        // The Enter still held is not a new press.
        assert_eq!(ui.step(btn::CROSS | btn::START, &v), Act::None);
    }

    #[test]
    fn typed_text_and_held_enter() {
        let mut ui = LobbyUi::default();
        ui.open_form("", "Titus", 7777);
        let v = View::default();
        // Enter opens the address row; the same Enter held (repeats) does
        // not end it.
        ui.step(btn::CROSS | btn::START, &v);
        assert!(matches!(ui.editing, Some((Row::Address, _))));
        assert_eq!(ui.key(KeyCode::Enter, None, false, true), Some(Act::None));
        assert!(ui.editing.is_some());
        // Typed text as the keyboard gave it (Shift, symbols, IPv6).
        for t in ["[", "2001:db8::1", "]", ":", "7", "7", " ", "7", "7"] {
            ui.key(KeyCode::KeyA, Some(t), false, false);
        }
        ui.key(KeyCode::Enter, None, false, false);
        assert_eq!(ui.form.as_ref().unwrap().address, "[2001:db8::1]:7777");
        assert_eq!(ui.cursor, Row::Join);
        // Name: capitals and symbols, Space types a space.
        ui.step(0, &v);
        ui.step(btn::UP, &v);
        ui.step(0, &v);
        ui.step(btn::CROSS, &v);
        assert!(matches!(ui.editing, Some((Row::Name, _))));
        for _ in 0..10 {
            ui.key(KeyCode::Backspace, None, false, false);
        }
        for t in ["M", "r", ".", " ", "X", "_", "9"] {
            ui.key(KeyCode::KeyA, Some(t), false, false);
        }
        assert_eq!(ui.key(KeyCode::Enter, None, false, false), Some(Act::Name("Mr. X_9".into())));
    }

    #[test]
    fn controller_ends_typing() {
        let mut ui = LobbyUi::default();
        let v = host_view();
        ui.step(btn::CROSS, &v);
        assert!(ui.editing.is_some());
        ui.key(KeyCode::KeyA, Some("z"), false, false);
        // Cross still held: nothing.
        assert_eq!(ui.step(btn::CROSS, &v), Act::None);
        assert!(ui.editing.is_some());
        ui.step(0, &v);
        // Circle drops the text, nothing else happens (not Leave).
        assert_eq!(ui.step(btn::CIRCLE, &v), Act::None);
        assert!(ui.editing.is_none());
        assert_eq!(ui.step(btn::CIRCLE, &v), Act::None, "held Circle is not a new Leave");
        ui.step(0, &v);
        ui.step(btn::CROSS, &v);
        ui.key(KeyCode::KeyA, Some("!"), false, false);
        ui.step(0, &v);
        assert_eq!(ui.step(btn::CROSS, &v), Act::Name("Titus!".into()));
    }

    #[test]
    fn mouse_picks_and_clicks_rows() {
        let (w, h) = (1920.0, 1080.0);
        let mut ui = LobbyUi::default();
        ui.open_form("1.2.3.4", "Titus", 7777);
        ui.size = (1920, 1080);
        let v = View::default();
        // Every form row is found at the middle of where it is drawn.
        for (i, r) in [Row::Address, Row::Name, Row::Join, Row::Leave].iter().enumerate() {
            let y = h * (0.36 + 0.08 * i as f32) - h * 0.013;
            assert_eq!(hit(w, h, &v, true, (w / 2.0 + 30.0, y)), Some(*r));
        }
        assert_eq!(hit(w, h, &v, true, (10.0, 10.0)), None);
        // Click the name row: typing starts; a click on Join keeps the text.
        ui.pointer(Some((w / 2.0, h * 0.44 - h * 0.013)));
        ui.click();
        ui.step(0, &v);
        assert!(matches!(ui.editing, Some((Row::Name, _))));
        ui.key(KeyCode::KeyA, Some("2"), false, false);
        ui.pointer(Some((w / 2.0, h * 0.52 - h * 0.013)));
        ui.click();
        assert_eq!(ui.step(0, &v), Act::Name("Titus2".into()));
        // Next click on Join joins.
        ui.click();
        assert!(matches!(ui.step(0, &v), Act::Join(_)));
        // The lobby's rows too.
        let hv = host_view();
        let centre: Vec<Row> = rows(&hv, false).into_iter().filter(|r| !matches!(r, Row::Gear(_))).collect();
        for (i, r) in centre.iter().enumerate() {
            let y = h * 0.65 + h * 0.05 * i as f32 - h * 0.011;
            assert_eq!(hit(w, h, &hv, false, (w / 2.0, y)), Some(*r));
        }
        assert_eq!(hit(w, h, &hv, false, (w - w * 0.025 - 50.0, h * 0.685 - h * 0.01)), Some(Row::Gear(0)));
    }

    /// `SOR_MENU_SHOTS=dir cargo test -p reforged lobby_shots -- --ignored`
    #[test]
    #[ignore]
    fn lobby_shots() {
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
        let mut v = host_view();
        v.address = "Friends join: your internet address, port 7777 (same house: 192.168.1.20:7777)".into();
        v.chat = vec![("Marcus".into(), "ready when you are".into()), ("Titus".into(), "one sec".into())];
        save(&paint(&f, sw, sh, &v, None, Row::Mode, None), "lobby-host.png");
        let mut t = v.clone();
        t.mode = MODE_TRIAL;
        save(&paint(&f, sw, sh, &t, None, Row::Mode, None), "lobby-host-trial.png");
        let mut c = v.clone();
        c.host = false;
        c.me = 1;
        c.mode = 1;
        c.seats[2] = Some(("Livia".into(), 4, 16, [2, 1, 1]));
        c.address = String::new();
        c.status = "The host picks the mode and begins".into();
        save(&paint(&f, sw, sh, &c, None, Row::Character, None), "lobby-friend.png");
        save(&paint(&f, sw, sh, &c, None, Row::Gear(0), None), "lobby-friend-gear.png");
        let mut s = c.clone();
        s.starting = true;
        s.status = "Starting: the host's game is on its way...".into();
        save(&paint(&f, sw, sh, &s, None, Row::Leave, None), "lobby-starting.png");
        let fm = Form { address: "86.12.34.56".into(), name: "Marcus".into(), port: 7777 };
        save(&paint(&f, sw, sh, &v, Some(&fm), Row::Join, None), "lobby-join-form.png");
        save(&paint(&f, sw, sh, &v, Some(&fm), Row::Address, Some(&(Row::Address, "86.12.3".into()))), "lobby-join-typing.png");
    }
}
