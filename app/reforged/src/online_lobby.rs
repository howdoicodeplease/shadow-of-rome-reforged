//! The online co-op lobby: everyone who joined a host waits here, sees who
//! is in (seats I to IV, the host marked), sets their own name and armour
//! colour (no two players share one), and the host picks the mode and
//! begins. Also the "join a game" form (the host's address).
//!
//! Drawn like the co-op screen (16:9, PC fonts, the menu's gold). The
//! network side is `crate::online`; this file only shows and reads keys.

use crate::coop_menu::{colour_rgba, shadowed, COLOURS, DIM, GOLD, LIT, NOTE, OFF};
use crate::input::btn;
use crate::ui::{Canvas, Face, Fonts, Rgba};
use winit::keyboard::KeyCode;

/// The modes the host can pick (index = `LobbyState::mode`).
pub const MODES: [(&str, &str); 4] = [
    ("Story Together", "The whole story from the start, side by side."),
    ("Survive Together", "Endless arena waves, one more gladiator each time. Stand by a fallen friend to revive them."),
    ("Fight Each Other", "An empty arena, last one standing takes the round. First to 3 rounds wins."),
    ("Carry On Here", "Everyone joins the host's game where it is now."),
];
/// `MODES` index of "carry on with the host's game".
pub const MODE_HERE: u8 = 3;

/// What the lobby shows this frame (made by the game from `Online`).
#[derive(Debug, Clone, PartialEq, Default, Hash)]
pub struct View {
    pub host: bool,
    /// This player's seat.
    pub me: usize,
    /// (name, colour) by seat; seat 0 is the host.
    pub seats: [Option<(String, u8)>; 4],
    pub mode: u8,
    /// Which modes can be picked now (the new-game ones need the title).
    pub modes: [bool; 4],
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
    Mode,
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
}

impl Default for LobbyUi {
    fn default() -> Self {
        LobbyUi { form: None, cursor: Row::Name, prev: 0, editing: None, fonts: Fonts::new(), painted: None }
    }
}

/// The rows, top to bottom.
pub fn rows(v: &View, form: bool) -> Vec<Row> {
    if form {
        vec![Row::Address, Row::Name, Row::Join, Row::Leave]
    } else if v.starting {
        vec![Row::Leave]
    } else if v.host {
        vec![Row::Name, Row::Colour, Row::Mode, Row::Begin, Row::Leave]
    } else {
        vec![Row::Name, Row::Colour, Row::Leave]
    }
}

/// The next mode the host may pick from `from` in direction `dir`.
pub fn next_mode(modes: [bool; 4], from: u8, dir: i32) -> u8 {
    let mut m = from as i32;
    for _ in 0..4 {
        m = (m + dir).rem_euclid(4);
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

    /// One frame of menu buttons (every device, PS2 layout by position).
    pub fn step(&mut self, buttons: u16, v: &View) -> Act {
        let new = buttons & !self.prev;
        self.prev = buttons;
        if self.editing.is_some() {
            return Act::None;
        }
        let form = self.form.is_some();
        let rows = rows(v, form);
        if !rows.contains(&self.cursor) {
            self.cursor = rows[0];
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
                if seated(v) >= 2 && v.modes[v.mode as usize % 4] {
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

    /// A key while a text row is being typed: true if taken. Enter keeps
    /// the text, Esc drops it.
    pub fn key(&mut self, code: KeyCode, shift: bool) -> Option<Act> {
        let (row, text) = self.editing.as_mut()?;
        let row = *row;
        match code {
            KeyCode::Enter | KeyCode::NumpadEnter => {
                let t = text.trim().to_string();
                self.editing = None;
                self.prev = btn::CROSS | btn::START;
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
            KeyCode::Escape => {
                self.editing = None;
                self.prev = btn::CIRCLE;
                Some(Act::None)
            }
            KeyCode::Backspace => {
                text.pop();
                Some(Act::None)
            }
            _ => {
                let max = if row == Row::Address { 60 } else { crate::online::NAME_MAX };
                if let Some(mut ch) = crate::settings_menu::key_char(code) {
                    if shift {
                        ch = ch.to_ascii_uppercase();
                    }
                    if text.chars().count() < max {
                        text.push(ch);
                    }
                }
                Some(Act::None)
            }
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
        Some(paint(&self.fonts, w, h, v, self.form.as_ref(), self.cursor, self.editing.as_ref()))
    }

    /// Forces a repaint next time (the screen was hidden).
    pub fn dirty(&mut self) {
        self.painted = None;
    }
}

const NUMERALS: [&str; 4] = ["I", "II", "III", "IV"];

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
fn laurel(c: &mut Canvas, cx: f32, cy: f32, r: f32, col: Rgba) {
    let n = 7;
    let t = (r * 0.035).max(1.0);
    for side in [-1.0f32, 1.0] {
        let at = |a: f32| (cx + side * r * a.cos(), cy + r * a.sin());
        let a0 = 80f32.to_radians();
        let a1 = (-55f32).to_radians();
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
    // Four seats.
    let cw = (wf * 0.8 / 4.0).min(hf * 0.36);
    let gap = cw * 0.08;
    let total = 4.0 * cw + 3.0 * gap;
    let ch = hf * 0.3;
    let top = hf * 0.215;
    for k in 0..4 {
        let x = cx - total / 2.0 + k as f32 * (cw + gap);
        let mid = x + cw / 2.0;
        let seat = v.seats[k].as_ref();
        let mine = seat.is_some() && k == v.me;
        let fill = match seat {
            Some((_, col)) => {
                let cc = colour_rgba(*col);
                [0.10 + cc[0] * 0.06, 0.075 + cc[1] * 0.05, 0.045 + cc[2] * 0.05, 0.88]
            }
            None => [0.05, 0.04, 0.03, 0.7],
        };
        c.rect(x, top, cw, ch, fill);
        edge(&mut c, x, top, cw, ch, t * if mine { 1.6 } else { 1.0 }, if seat.is_some() { gold_a(if mine { 1.0 } else { 0.75 }) } else { [OFF[0], OFF[1], OFF[2], 0.45] });
        // Inner frame, as on a stone tablet.
        let i = cw * 0.04;
        edge(&mut c, x + i, top + i, cw - 2.0 * i, ch - 2.0 * i, t * 0.5, if seat.is_some() { gold_a(0.3) } else { [OFF[0], OFF[1], OFF[2], 0.2] });
        if k == 0 && seat.is_some() {
            // The host wears the laurels.
            laurel(&mut c, mid, top + ch * 0.25 - hf * 0.022, hf * 0.04, gold_a(0.95));
        }
        shadowed(&mut c, f, Face::Cinzel, hf * 0.06, mid, top + ch * 0.25, NUMERALS[k], if seat.is_some() { GOLD } else { OFF });
        shadowed(&mut c, f, Face::Belleza, hf * 0.022, mid, top + ch * 0.385, &format!("Player {} of 4", k + 1), if seat.is_some() { DIM } else { OFF });
        match seat {
            Some((name, col)) => {
                let size = fit(f, Face::Cinzel, hf * 0.036, name, cw * 0.86);
                shadowed(&mut c, f, Face::Cinzel, size, mid, top + ch * 0.52, name, LIT);
                let cc = colour_rgba(*col);
                let sw = cw * 0.46;
                c.rect(mid - sw / 2.0, top + ch * 0.6, sw, ch * 0.045, [cc[0], cc[1], cc[2], 0.95]);
                shadowed(&mut c, f, Face::Belleza, hf * 0.022, mid, top + ch * 0.73, COLOURS[*col as usize % COLOURS.len()].0, DIM);
                let tag = match (k == 0, mine) {
                    (true, true) => "Host \u{2022} You",
                    (true, false) => "Host",
                    (false, true) => "You",
                    _ => "",
                };
                if !tag.is_empty() {
                    let tw = Canvas::measure(f, Face::Cinzel, hf * 0.024, tag) + hf * 0.03;
                    let by = top + ch * 0.8;
                    c.rect(mid - tw / 2.0, by, tw, hf * 0.034, gold_a(if k == 0 { 0.85 } else { 0.25 }));
                    let tc = if k == 0 { [0.1, 0.07, 0.03, 1.0] } else { GOLD };
                    c.text_centred(f, Face::Cinzel, hf * 0.024, mid, by + hf * 0.025, tag, tc);
                }
            }
            None => {
                shadowed(&mut c, f, Face::Belleza, hf * 0.026, mid, top + ch * 0.58, "Waiting for a player", OFF);
            }
        }
    }
    // The rows (once begun: the mode picked, shown, and Leave).
    let rows = if v.starting { vec![Row::Mode, Row::Leave] } else { rows(v, false) };
    let row_top = hf * 0.6;
    let step = hf * 0.056;
    let me = v.seats.get(v.me).and_then(|s| s.as_ref());
    for (i, r) in rows.iter().enumerate() {
        let y = row_top + step * i as f32;
        let lit = *r == cursor;
        let value: Option<String> = match r {
            Row::Name => Some(match editing {
                Some((Row::Name, t)) => format!("{t}_"),
                _ => me.map(|s| s.0.clone()).unwrap_or_default(),
            }),
            Row::Colour => me.map(|s| format!("<  {}  >", COLOURS[s.1 as usize % COLOURS.len()].0)),
            Row::Mode if v.starting || !v.host => Some(MODES[v.mode as usize % 4].0.to_string()),
            Row::Mode => Some(format!("<  {}  >", MODES[v.mode as usize % 4].0)),
            _ => None,
        };
        let enabled = match r {
            Row::Begin => n >= 2 && v.modes[v.mode as usize % 4],
            _ => true,
        };
        let col = if !enabled { OFF } else if lit { LIT } else { DIM };
        let size = hf * if lit { 0.036 } else { 0.032 };
        match value {
            Some(val) => {
                c.text_right(f, Face::Cinzel, size, cx - hf * 0.02, y, r.label(false), col);
                let vc = if lit { GOLD } else { NOTE };
                c.text(f, Face::Belleza, size, cx + hf * 0.02, y, &val, vc);
                if *r == Row::Colour {
                    if let Some(s) = me {
                        let cc = colour_rgba(s.1);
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
    let blurb_y = row_top + step * rows.len() as f32 + hf * 0.005;
    let blurb = if v.host { MODES[v.mode as usize % 4].1.to_string() } else { format!("{}: {}", MODES[v.mode as usize % 4].0, MODES[v.mode as usize % 4].1) };
    let bs = fit(f, Face::Belleza, hf * 0.026, &blurb, wf * 0.7);
    shadowed(&mut c, f, Face::Belleza, bs, cx, blurb_y, &blurb, NOTE);
    // Status and where friends join.
    shadowed(&mut c, f, Face::Belleza, hf * 0.028, cx, hf * 0.93, &v.status, if v.starting { GOLD } else { DIM });
    if !v.address.is_empty() {
        let s = fit(f, Face::Belleza, hf * 0.022, &v.address, wf * 0.9);
        shadowed(&mut c, f, Face::Belleza, s, cx, hf * 0.965, &v.address, DIM);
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
    let hint = if v.starting {
        "Circle / Esc: leave"
    } else {
        "Up / Down: choose   Left / Right: change   Cross / Enter: select   Circle / Esc: leave"
    };
    c.text(f, Face::Belleza, hf * 0.019, lx, hf * 0.89, hint, OFF);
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
            seats: [Some(("Titus".into(), 1)), Some(("Marcus".into(), 2)), None, None],
            mode: 0,
            modes: [true, true, true, false],
            status: "Waiting for players".into(),
            ..Default::default()
        }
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
        assert_eq!(ui.step(btn::RIGHT, &v), Act::Mode(1));
        ui.step(0, &v);
        // Mode can't be "carry on" at the title: wraps past it.
        let v3 = View { mode: 2, ..v.clone() };
        assert_eq!(ui.step(btn::RIGHT, &v3), Act::Mode(0));
        ui.step(0, &v);
        ui.step(btn::DOWN, &v);
        assert_eq!(ui.step(btn::CROSS, &v), Act::Begin);
        ui.step(0, &v);
        // One player: no begin.
        let alone = View { seats: [Some(("Titus".into(), 1)), None, None, None], ..v.clone() };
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
            ui.key(KeyCode::Backspace, false);
        }
        ui.key(KeyCode::KeyG, true);
        ui.key(KeyCode::KeyA, false);
        ui.key(KeyCode::KeyI, false);
        ui.key(KeyCode::KeyU, false);
        ui.key(KeyCode::KeyS, false);
        assert_eq!(ui.key(KeyCode::Enter, false), Some(Act::Name("Gaius".into())));
        assert!(ui.editing.is_none());
        // The Enter still held is not a new press.
        assert_eq!(ui.step(btn::CROSS | btn::START, &v), Act::None);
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
        let mut c = v.clone();
        c.host = false;
        c.me = 1;
        c.mode = 1;
        c.seats[2] = Some(("Livia".into(), 4));
        c.address = String::new();
        c.status = "The host picks the mode and begins".into();
        save(&paint(&f, sw, sh, &c, None, Row::Colour, None), "lobby-friend.png");
        let mut s = c.clone();
        s.starting = true;
        s.status = "Starting: the host's game is on its way...".into();
        save(&paint(&f, sw, sh, &s, None, Row::Leave, None), "lobby-starting.png");
        let fm = Form { address: "86.12.34.56".into(), name: "Marcus".into(), port: 7777 };
        save(&paint(&f, sw, sh, &v, Some(&fm), Row::Join, None), "lobby-join-form.png");
        save(&paint(&f, sw, sh, &v, Some(&fm), Row::Address, Some(&(Row::Address, "86.12.3".into()))), "lobby-join-typing.png");
    }
}
