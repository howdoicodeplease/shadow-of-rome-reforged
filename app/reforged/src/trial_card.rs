//! Gladiator's Trial (title > More Modes / Co-op): the ability pick card
//! between waves, the run's banner and its end.
//!
//! The game side is `sor_machine::trial`: it holds the next wave back
//! while the card is up and changes the game for each pick. This file only
//! draws the card (16:9, full window) and turns each player's buttons into
//! choices: Left / Right pick a card, Down goes to Reroll, Cross / Space /
//! Enter takes it. In co-op every seated player picks with their own
//! controller at the same time; player 1 can also use the mouse.
//!
//! Online every PC shows everyone's row but only takes its own player's
//! buttons, and never picks here: it sends the pick with that player's
//! input ([`Picker::online`]) and every PC's game makes it on the same
//! frame.

use sor_machine::trial::{self, ask, Ability, TrialHandle, TrialState};

use crate::coop_menu::{colour_rgba, shadowed, DevIn, DIM, GOLD, LIT, NOTE, OFF};
use crate::gamepad::Assign;
use crate::input::btn;
use crate::ui::{Canvas, Face, Fonts, Rgba};

/// Best wave and how many runs, kept in `trial.ini` beside the settings.
pub fn read_best(path: &std::path::Path) -> u32 {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| {
            t.lines().find_map(|l| {
                let (k, v) = l.split_once('=')?;
                (k.trim() == "best_wave").then(|| v.trim().parse().ok()).flatten()
            })
        })
        .unwrap_or(0)
}

pub fn write_best(path: &std::path::Path, best: u32) {
    let text = format!("# Gladiator's Trial (title > More Modes / Co-op): most waves cleared in one run\nbest_wave = {best}\n");
    if let Err(e) = std::fs::write(path, text) {
        eprintln!("reforged: {}: {e}", path.display());
    }
}

/// A picture shrunk to each half size (premultiplied, square).
type Mips = Vec<(u32, Vec<[f32; 4]>)>;

/// Side of one icon in `assets/trial/icons.png` (`tools/trial-icons`): one
/// per ability in `Ability::ALL` order, then the reroll's.
const ICON: usize = 256;
const REROLL_ICON: usize = trial::COUNT;

fn icons() -> &'static [Mips] {
    static ICONS: std::sync::OnceLock<Vec<Mips>> = std::sync::OnceLock::new();
    ICONS.get_or_init(|| {
        let bytes: &[u8] = include_bytes!("../assets/trial/icons.png");
        let mut rd = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().expect("trial icons");
        let mut px = vec![0u8; rd.output_buffer_size().expect("trial icons")];
        let w = rd.next_frame(&mut px).expect("trial icons").width as usize;
        (0..w / ICON)
            .map(|i| {
                let at = |x: usize, y: usize| {
                    let o = (y * w + i * ICON + x) * 4;
                    let a = px[o + 3] as f32 / 255.0;
                    [px[o] as f32 / 255.0 * a, px[o + 1] as f32 / 255.0 * a, px[o + 2] as f32 / 255.0 * a, a]
                };
                let mut out: Mips = vec![(ICON as u32, (0..ICON * ICON).map(|k| at(k % ICON, k / ICON)).collect())];
                while let Some((s, top)) = out.last().filter(|(s, _)| *s > 16) {
                    let (s, h) = (*s as usize, *s as usize / 2);
                    let half = (0..h * h)
                        .map(|k| {
                            let o = k / h * 2 * s + k % h * 2;
                            std::array::from_fn(|c| (top[o][c] + top[o + 1][c] + top[o + s][c] + top[o + s + 1][c]) / 4.0)
                        })
                        .collect();
                    out.push((h as u32, half));
                }
                out
            })
            .collect()
    })
}

/// Icon `i` centred on (cx, cy), `size` wide; `light` 1 = as drawn.
fn icon(c: &mut Canvas, i: usize, cx: f32, cy: f32, size: f32, light: f32) {
    let Some(m) = icons().get(i) else { return };
    // The smallest size that is not blown up.
    let Some((s, px)) = m.iter().rev().find(|(s, _)| *s as f32 >= size).or(m.first()) else { return };
    let k = *s as f32;
    c.image_part(px, *s, *s, [0.0, 0.0, k, k], [cx - size / 2.0, cy - size / 2.0, size, size], [light, light, light, 1.0]);
}

/// Level marks centred on `cx`: `level` of `max` filled.
fn pips(c: &mut Canvas, cx: f32, cy: f32, r: f32, level: u8, max: u8, on: Rgba) {
    for i in 0..max {
        let x = cx + (i as f32 - (max as f32 - 1.0) / 2.0) * r * 3.2;
        c.diamond(x, cy, r * 1.35, [0.02, 0.015, 0.01, 0.9]);
        c.diamond(x, cy, r, if i < level { on } else { [OFF[0], OFF[1], OFF[2], 0.35] });
    }
}

/// What a line of button help shows.
enum Hint {
    /// A key with a word on it.
    Key(&'static str),
    /// A key with an arrow, turned by quarter turns from right.
    Arrow(u8),
    /// The controller's Cross.
    Cross,
    Text(&'static str),
}

/// The button help, centred on `cx` with its text line at `y`.
fn hints(c: &mut Canvas, f: &Fonts, size: f32, cx: f32, y: f32, parts: &[Hint]) {
    let cap = size * 1.35;
    let small = size * 0.78;
    let wide = |p: &Hint| match p {
        Hint::Key(t) => (Canvas::measure(f, Face::Belleza, small, t) + size * 0.8).max(cap) + size * 0.25,
        Hint::Arrow(_) | Hint::Cross => cap + size * 0.25,
        Hint::Text(t) => Canvas::measure(f, Face::Belleza, size, t) + size * 1.3,
    };
    let mid = y - size * 0.33;
    let mut x = cx - (parts.iter().map(wide).sum::<f32>() - size * 1.3) / 2.0;
    let edge = [NOTE[0], NOTE[1], NOTE[2], 0.75];
    let t = (size * 0.07).max(1.0);
    for p in parts {
        let w = wide(p);
        let kw = w - size * 0.25;
        let m = x + kw / 2.0;
        match p {
            Hint::Text(s) => {
                c.text(f, Face::Belleza, size, x + size * 0.15, y, s, NOTE);
            }
            Hint::Cross => {
                c.ellipse(m, mid, cap / 2.0, cap / 2.0, [0.1, 0.08, 0.06, 0.95]);
                c.ellipse_line(m, mid, cap / 2.0, cap / 2.0, t, edge);
                let k = cap * 0.19;
                let blue = [0.55, 0.72, 1.0, 1.0];
                c.line((m - k, mid - k), (m + k, mid + k), t * 1.8, blue);
                c.line((m - k, mid + k), (m + k, mid - k), t * 1.8, blue);
            }
            Hint::Key(_) | Hint::Arrow(_) => {
                c.rrect(x, mid - cap / 2.0, kw, cap, cap * 0.2, [0.1, 0.08, 0.06, 0.95]);
                c.rrect_line(x, mid - cap / 2.0, kw, cap, cap * 0.2, t, edge);
                match p {
                    Hint::Key(s) => c.text_centred(f, Face::Belleza, small, m, mid + small * 0.33, s, LIT),
                    Hint::Arrow(q) => {
                        let k = cap * 0.22;
                        let turn = |a: f32, b: f32| match q % 4 {
                            0 => (m + a, mid + b),
                            1 => (m - b, mid + a),
                            2 => (m - a, mid - b),
                            _ => (m + b, mid - a),
                        };
                        c.triangle(turn(k, 0.0), turn(-k * 0.7, -k), turn(-k * 0.7, k), LIT);
                    }
                    _ => {}
                }
            }
        }
        x += w;
    }
}

/// One card as drawn.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CardView {
    pub ability: Ability,
    pub name: &'static str,
    /// Level after taking it (1 = new).
    pub level: u8,
    pub max: u8,
    pub blurb: String,
    pub rare: bool,
}

/// One player's row.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RowView {
    pub player: u8,
    /// Online: the player's name (else "P1" ..).
    pub name: Option<String>,
    /// Online: this PC's own player.
    pub me: bool,
    pub colour: u8,
    pub cards: Vec<CardView>,
    /// 0..2 a card, 3 the reroll button.
    pub cursor: u8,
    pub chosen: Option<u8>,
    pub rerolls: u8,
    /// What they hold already, and its level.
    pub owned: Vec<(Ability, u8)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CardScreen {
    /// Waves cleared.
    pub wave: u32,
    pub rare: bool,
    pub rows: Vec<RowView>,
}

/// The card's own input state (cursors and last buttons per player).
#[derive(Default)]
pub struct Picker {
    cursor: [u8; 4],
    prev: [u16; 4],
    open: bool,
    /// Online: what this player asked for on the card that is up (sent
    /// again every frame until it closes).
    want: u16,
}

/// Cursor moves of the buttons `new`, `cards` on offer; true: taken.
fn steer(c: &mut u8, new: u16, cards: u8, rerolls: u8) -> bool {
    if new & btn::LEFT != 0 && *c < 3 {
        *c = (*c + cards - 1) % cards;
    }
    if new & btn::RIGHT != 0 && *c < 3 {
        *c = (*c + 1) % cards;
    }
    if new & btn::DOWN != 0 && rerolls > 0 {
        *c = 3;
    }
    if new & btn::UP != 0 && *c == 3 {
        *c = 0;
    }
    new & (btn::CROSS | btn::START) != 0
}

/// Cards on offer in a row.
fn cards_of(o: &[u8; 3]) -> u8 {
    o.iter().filter(|&&a| a != 0xff).count().max(1) as u8
}

impl Picker {
    /// Once a frame while the Trial runs. `p1`: player 1's merged buttons
    /// (keyboard and pad); `devices` and `seats`: every device's buttons and
    /// who sits where (None: one player, `p1` only). `pointer`: the mouse
    /// in the window (0..1) and whether it moved / clicked. Returns true
    /// while the card is up (player 1's buttons go to the card, not the
    /// game).
    pub fn frame(&mut self, h: &TrialHandle, p1: u16, devices: &[DevIn], seats: Option<&Assign>, pointer: Option<(f32, f32)>, moved: bool, clicked: bool) -> bool {
        let mut s = trial::lock(h);
        if !s.on || !s.picking {
            self.open = false;
            return false;
        }
        let n = s.players.clamp(1, 4) as usize;
        let buttons = |k: usize| -> u16 {
            let dev = seats.and_then(|a| a[k]);
            match dev {
                Some(d) => devices.iter().find(|x| x.dev == d).map_or(if k == 0 { p1 } else { 0 }, |x| x.buttons),
                None if k == 0 => p1,
                None => 0,
            }
        };
        if !self.open {
            // Fresh card: cursors on the first card; buttons already held
            // (the last swing) do not count as presses.
            self.open = true;
            self.cursor = [0; 4];
            for k in 0..4 {
                self.prev[k] = buttons(k);
            }
            return true;
        }
        for k in 0..n {
            let b = buttons(k);
            let new = b & !self.prev[k];
            self.prev[k] = b;
            if s.chosen[k].is_some() || s.offers[k][0] == 0xff {
                continue;
            }
            let cards = cards_of(&s.offers[k]);
            let c = &mut self.cursor[k];
            let mut take = steer(c, new, cards, s.rerolls[k]);
            if k == 0 {
                if let Some(i) = pointer.and_then(|p| hit(p, 0, n)) {
                    if moved || clicked {
                        *c = i;
                    }
                    take |= clicked;
                }
            }
            if take {
                let c = *c;
                if c == 3 {
                    s.reroll(k);
                    self.cursor[k] = 0;
                } else {
                    s.choose(k, c);
                }
            }
        }
        true
    }

    /// Online, once a tick: this PC's player is `me`, `buttons` theirs.
    /// Returns what to send with their input (`trial::ask`; 0: no card, and
    /// the buttons go to the game).
    pub fn online(&mut self, h: &TrialHandle, me: usize, buttons: u16, pointer: Option<(f32, f32)>, moved: bool, clicked: bool) -> u16 {
        let s = trial::lock(h);
        if !s.on || !s.picking || me >= 4 {
            self.open = false;
            self.want = 0;
            return 0;
        }
        if !self.open {
            self.open = true;
            self.cursor = [0; 4];
            self.prev[me] = buttons;
            self.want = 0;
        }
        let new = buttons & !self.prev[me];
        self.prev[me] = buttons;
        let n = s.players.clamp(1, 4) as usize;
        // After a reroll went through, its new cards can be picked from.
        if ask::unpack(self.want).is_some_and(|(_, cmd, _, left)| cmd == ask::REROLL && left != s.rerolls[me]) {
            self.want = 0;
        }
        if self.want == 0 && s.chosen[me].is_none() && s.offers[me][0] != 0xff {
            let cards = cards_of(&s.offers[me]);
            let c = &mut self.cursor[me];
            let mut take = steer(c, new, cards, s.rerolls[me]);
            if let Some(i) = pointer.and_then(|p| hit(p, me, n)).filter(|&i| i == 3 || i < cards) {
                if moved || clicked {
                    *c = i;
                }
                take |= clicked;
            }
            if take && *c < 3 {
                self.want = ask::pack(*c, ask::TAKE + *c, s.picks, s.rerolls[me]);
            } else if take && s.rerolls[me] > 0 {
                self.want = ask::pack(3, ask::REROLL, s.picks, s.rerolls[me]);
                *c = 0;
            }
        }
        if self.want != 0 {
            self.want
        } else {
            ask::pack(self.cursor[me], ask::LOOK, s.picks, s.rerolls[me])
        }
    }

    /// What the card shows now (None: no card). `online`: this PC's player
    /// and everyone's names.
    pub fn view(&self, s: &TrialState, colours: &[u8; 4], online: Option<(usize, &[Option<String>; 4])>) -> Option<CardScreen> {
        if !s.on || !s.picking {
            return None;
        }
        let n = s.players.clamp(1, 4) as usize;
        let rows = (0..n)
            .map(|k| RowView {
                player: k as u8,
                name: online.and_then(|(_, n)| n[k].clone()),
                me: online.is_some_and(|(me, _)| me == k),
                colour: colours[k],
                cards: s.offers[k]
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &a)| Some((i, Ability::from_u8(a)?)))
                    .map(|(i, a)| {
                        // The level the card gives; once taken, the player
                        // has it already.
                        let given = u8::from(s.chosen[k] == Some(i as u8));
                        let level = (s.level(k, a) + 1 - given).clamp(1, a.max_level());
                        CardView { ability: a, name: a.name(), level, max: a.max_level(), blurb: a.blurb(level), rare: a.rare() }
                    })
                    .collect(),
                cursor: if online.is_some_and(|(me, _)| me != k) { s.cursors[k] } else { self.cursor[k] },
                chosen: s.chosen[k],
                rerolls: s.rerolls[k],
                owned: Ability::ALL.iter().filter(|&&a| s.level(k, a) > 0).map(|&a| (a, s.level(k, a))).collect(),
            })
            .collect();
        Some(CardScreen { wave: s.wave, rare: s.rare, rows })
    }
}

/// Where one row's pieces go, in window pixels.
struct Geo {
    /// Left of the first card, the row's top, card size and gap.
    x0: f32,
    y: f32,
    card_w: f32,
    card_h: f32,
    gap: f32,
    /// The reroll button: top, height, width (centred).
    by: f32,
    bh: f32,
    bw: f32,
    /// The column's centre.
    cx: f32,
}

/// Row `r` of `n`: three cards in a centred 16:9 column (pillarboxed on
/// ultrawide), the reroll button under them. One player gets bigger cards
/// in the middle of the screen; more players share the height.
fn geo(n: usize, r: usize, w: f32, h: f32) -> Geo {
    let col = (h * 16.0 / 9.0).min(w);
    let left = (w - col) / 2.0;
    let cx = left + col / 2.0;
    let card_w = col * 0.24;
    let gap = card_w * 0.08;
    let x0 = left + (col - (3.0 * card_w + 2.0 * gap)) / 2.0;
    if n <= 1 {
        let card_h = card_w * 0.98;
        let bh = h * 0.06;
        let y = h * 0.18;
        return Geo { x0, y, card_w, card_h, gap, by: y + card_h + h * 0.03, bh, bw: card_w * 0.8, cx };
    }
    let top = h * 0.19;
    let row_h = (h * 0.74) / n as f32;
    let card_h = row_h * 0.7;
    let bh = (row_h * 0.17).max(h * 0.028);
    let y = top + r as f32 * row_h;
    Geo { x0, y, card_w, card_h, gap, by: y + card_h + row_h * 0.04, bh, bw: card_w * 0.7, cx }
}

/// The card under the pointer in row `r` of `n` (the row the mouse is
/// for), or 3 for the reroll button.
fn hit(p: (f32, f32), r: usize, n: usize) -> Option<u8> {
    let (w, h) = (16.0, 9.0);
    let g = geo(n, r, w, h);
    let (x, y) = (p.0 * w, p.1 * h);
    if y >= g.y && y <= g.y + g.card_h {
        for i in 0..3 {
            let cx = g.x0 + i as f32 * (g.card_w + g.gap);
            if x >= cx && x <= cx + g.card_w {
                return Some(i);
            }
        }
    }
    if y >= g.by && y <= g.by + g.bh && (x - g.cx).abs() < g.bw * 0.5 {
        return Some(3);
    }
    None
}

/// Wraps `t` into lines no wider than `w`.
fn wrap(f: &Fonts, face: Face, size: f32, t: &str, w: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in t.split_whitespace() {
        let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if Canvas::measure(f, face, size, &next) > w && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        } else {
            cur = next;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// The whole card, window sized.
pub fn paint(f: &Fonts, w: u32, h: u32, v: &CardScreen) -> Canvas {
    let mut c = Canvas::new(w, h);
    let (wf, hf) = (w as f32, h as f32);
    c.rect_with(0.0, 0.0, wf, hf, |x, _| {
        let t = ((x - 0.5) / 0.5).abs().min(1.0);
        [0.035, 0.025, 0.015, 0.82 - 0.1 * t * t]
    });
    let n = v.rows.len().max(1);
    let cx = geo(n, 0, wf, hf).cx;
    let head = if v.wave == 0 { "The arena is clear".to_string() } else { format!("Wave {} cleared", v.wave) };
    shadowed(&mut c, f, Face::Cinzel, hf * 0.055, cx, hf * 0.08, &head, GOLD);
    let sub = if v.rare { "A rare gift from the crowd: choose one" } else { "Choose an ability" };
    shadowed(&mut c, f, Face::Belleza, hf * 0.03, cx, hf * 0.135, sub, NOTE);
    let t = (hf * 0.0028).max(1.0);
    for (r, row) in v.rows.iter().enumerate() {
        let g = geo(n, r, wf, hf);
        let (ry, card_w, card_h) = (g.y, g.card_w, g.card_h);
        let pc = colour_rgba(row.colour);
        if n > 1 {
            // Player label left of the row, in their colour.
            let label = row.name.clone().unwrap_or_else(|| format!("P{}", row.player + 1));
            let room = g.x0 - (cx - (hf * 16.0 / 9.0).min(wf) / 2.0) - card_w * 0.12;
            let full = (hf * 0.032).min(card_h * 0.3);
            let mut s = full;
            while s > full * 0.45 && Canvas::measure(f, Face::Cinzel, s, &label) > room {
                s *= 0.92;
            }
            c.text_right(f, Face::Cinzel, s, g.x0 - card_w * 0.08, ry + card_h * 0.55, &label, [pc[0], pc[1], pc[2], 1.0]);
            if row.me {
                c.text_right(f, Face::Belleza, full * 0.62, g.x0 - card_w * 0.08, ry + card_h * 0.55 + full * 0.85, "You", NOTE);
            }
            // What they hold already, small, under the name.
            let s = (card_h * 0.17).min(hf * 0.034);
            let per = ((room / (s * 1.12)) as usize).clamp(1, 7);
            let y0 = ry + card_h * 0.55 + full * if v.rows.iter().any(|r| r.me) { 1.15 } else { 0.4 } + s * 0.5;
            for (i, (a, lv)) in row.owned.iter().enumerate() {
                let (x, y) = (g.x0 - card_w * 0.08 - s * (0.5 + 1.12 * (i % per) as f32), y0 + s * 1.38 * (i / per) as f32);
                icon(&mut c, *a as usize, x, y, s, 1.0);
                if a.max_level() > 1 {
                    pips(&mut c, x, y + s * 0.56, s * 0.075, *lv, a.max_level(), GOLD);
                }
            }
        }
        let size_name = if n == 1 { hf * 0.036 } else { (card_h * 0.17).min(hf * 0.03) };
        let size_blurb = if n == 1 { hf * 0.025 } else { (card_h * 0.12).min(hf * 0.022) };
        // One player: the icon over the name, level line and blurb. More
        // players: low cards, the icon on the left.
        let (name_y, lv_y, pip_y, blurb_y) = if n == 1 { (0.52, 0.605, 0.655, 0.76) } else { (0.24, 0.42, 0.5, 0.67) };
        let icon_s = if n == 1 { card_h * 0.36 } else { (card_h * 0.62).min(card_w * 0.27) };
        let (text_x, text_w) = if n == 1 { (card_w * 0.5, card_w) } else { ((card_w + icon_s + card_w * 0.03) / 2.0, card_w - icon_s - card_w * 0.03) };
        for (i, card) in row.cards.iter().enumerate() {
            let x = g.x0 + i as f32 * (card_w + g.gap);
            let lit = row.chosen.is_none() && row.cursor == i as u8;
            let taken = row.chosen == Some(i as u8);
            let dim = row.chosen.is_some() && !taken;
            let bg = if taken {
                [0.26, 0.19, 0.08, 0.95]
            } else if lit {
                [0.2, 0.15, 0.08, 0.92]
            } else {
                [0.08, 0.06, 0.04, if dim { 0.55 } else { 0.85 }]
            };
            c.rrect(x, ry, card_w, card_h, card_w * 0.04, bg);
            let ec = if taken || lit {
                GOLD
            } else if card.rare {
                [0.75, 0.45, 0.95, 0.8]
            } else {
                [OFF[0], OFF[1], OFF[2], 0.6]
            };
            c.rrect_line(x, ry, card_w, card_h, card_w * 0.04, if lit || taken { t * 2.0 } else { t }, ec);
            let (ix, iy) = if n == 1 { (x + card_w / 2.0, ry + card_h * 0.235) } else { (x + card_w * 0.045 + icon_s / 2.0, ry + card_h * 0.5) };
            if lit || taken {
                // A glow behind the card's icon.
                for k in 1..=6 {
                    let r = icon_s * (0.5 + 0.02 * k as f32);
                    c.ellipse(ix, iy, r, r, [GOLD[0], GOLD[1], GOLD[2], 0.07]);
                }
            }
            icon(&mut c, card.ability as usize, ix, iy, icon_s * if lit || taken { 1.06 } else { 1.0 }, if dim { 0.4 } else { 1.0 });
            let mid = x + text_x;
            let tc = if dim { DIM } else { LIT };
            let mut s = size_name;
            while s > size_name * 0.6 && Canvas::measure(f, Face::Cinzel, s, card.name) > text_w * 0.9 {
                s *= 0.92;
            }
            shadowed(&mut c, f, Face::Cinzel, s, mid, ry + card_h * name_y, card.name, if taken || lit { GOLD } else { tc });
            let lv = if card.level <= 1 { "New".to_string() } else { format!("Level {} of {}", card.level, card.max) };
            let lv = if taken { format!("Taken  -  {lv}") } else if card.rare { format!("Rare  -  {lv}") } else { lv };
            let lc = if taken { GOLD } else if card.rare { [0.85, 0.6, 1.0, 1.0] } else { NOTE };
            shadowed(&mut c, f, Face::Belleza, size_blurb, mid, ry + card_h * lv_y, &lv, lc);
            // Smaller letters if the text needs more lines than there are.
            let space = card_h * (0.97 - blurb_y);
            let mut sb = size_blurb;
            let mut lines = wrap(f, Face::Belleza, sb, &card.blurb, text_w * 0.88);
            while lines.len() as f32 * sb * 1.25 > space && sb > size_blurb * 0.6 {
                sb *= 0.94;
                lines = wrap(f, Face::Belleza, sb, &card.blurb, text_w * 0.88);
            }
            if card.max > 1 {
                pips(&mut c, mid, ry + card_h * pip_y, size_blurb * 0.2, card.level, card.max, if dim { DIM } else { GOLD });
            }
            for (j, l) in lines.iter().enumerate() {
                shadowed(&mut c, f, Face::Belleza, sb, mid, ry + card_h * blurb_y + j as f32 * sb * 1.25, l, tc);
            }
        }
        // Reroll button, or what the player waits for.
        let (by, bh, bw) = (g.by, g.bh, g.bw);
        let bs = (bh * 0.5).min(size_blurb);
        if row.chosen.is_none() {
            let on = row.cursor == 3;
            let label = if row.rerolls > 0 { "Reroll (once a run)" } else { "No reroll left" };
            c.rrect(cx - bw / 2.0, by, bw, bh, bh * 0.3, if on { [0.2, 0.15, 0.08, 0.92] } else { [0.08, 0.06, 0.04, 0.7] });
            if on {
                c.rrect_line(cx - bw / 2.0, by, bw, bh, bh * 0.3, t * 2.0, GOLD);
            }
            let (is, lw) = (bh * 0.72, Canvas::measure(f, Face::Belleza, bs, label));
            icon(&mut c, REROLL_ICON, cx - lw / 2.0 - bs * 0.3, by + bh * 0.5, is, if row.rerolls == 0 { 0.4 } else { 1.0 });
            shadowed(&mut c, f, Face::Belleza, bs, cx + is / 2.0, by + bh * 0.5 + bs * 0.35, label, if row.rerolls == 0 { OFF } else if on { GOLD } else { LIT });
        } else if v.rows.iter().any(|r| r.chosen.is_none()) {
            shadowed(&mut c, f, Face::Belleza, bs, cx, by + bh * 0.5 + bs * 0.35, "Waiting for the others", DIM);
        }
        // One player: what they hold already, under the button.
        if n == 1 && !row.owned.is_empty() {
            let y = by + bh + hf * 0.045;
            shadowed(&mut c, f, Face::Belleza, hf * 0.024, cx, y, "Yours so far", [GOLD[0], GOLD[1], GOLD[2], 0.8]);
            let k = row.owned.len() as f32;
            let step = (hf * 0.115).min((hf * 16.0 / 9.0).min(wf) * 0.92 / k);
            let s = (hf * 0.062).min(step * 0.8);
            for (i, (a, lv)) in row.owned.iter().enumerate() {
                let (x, y) = (cx + (i as f32 - (k - 1.0) / 2.0) * step, y + hf * 0.018 + s * 0.5);
                icon(&mut c, *a as usize, x, y, s, 1.0);
                if a.max_level() > 1 {
                    pips(&mut c, x, y + s * 0.62, s * 0.065, *lv, a.max_level(), GOLD);
                }
                let mut ns = hf * 0.018;
                while ns > hf * 0.01 && Canvas::measure(f, Face::Belleza, ns, a.name()) > step * 0.95 {
                    ns *= 0.94;
                }
                shadowed(&mut c, f, Face::Belleza, ns, x, y + s * 0.62 + hf * 0.026, a.name(), NOTE);
            }
        }
    }
    use Hint::{Arrow, Cross, Key, Text};
    hints(&mut c, f, hf * 0.024, cx, hf * 0.965, &[Arrow(2), Arrow(0), Text("Choose"), Arrow(1), Text("Reroll"), Cross, Key("Space"), Text("Take")]);
    c
}

/// The run's banner text under the wave banner: best wave and, once
/// everyone is down, the result.
pub fn over_text(wave: u32, best: u32) -> (String, String) {
    let w = if wave == 1 { "wave" } else { "waves" };
    let head = format!("Trial over: {wave} {w} cleared");
    let sub = if wave >= best && wave > 0 { "A new best!".to_string() } else { format!("Best: {best}") };
    (head, sub)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A card offers the next level; once taken it shows the level the
    /// player has now.
    #[test]
    fn a_taken_card_shows_the_level_it_gave() {
        let mut s = TrialState::default();
        (s.on, s.picking, s.players) = (true, true, 1);
        s.offers[0] = [Ability::Bloodthirst as u8, Ability::Vitality as u8, 0xff];
        let level = |s: &TrialState| Picker::default().view(s, &[0; 4], None).unwrap().rows[0].cards[0].level;
        assert_eq!(level(&s), 1);
        s.levels[0][Ability::Bloodthirst as usize] = 1;
        assert_eq!(level(&s), 2);
        s.chosen[0] = Some(0);
        assert_eq!(level(&s), 1);
    }

    /// The mouse finds each card and the reroll button where they are drawn,
    /// in every row.
    #[test]
    fn mouse_finds_what_is_drawn() {
        for n in 1..=4 {
            for r in 0..n {
                let g = geo(n, r, 1920.0, 1080.0);
                for i in 0..3u8 {
                    let x = g.x0 + i as f32 * (g.card_w + g.gap) + g.card_w / 2.0;
                    assert_eq!(hit((x / 1920.0, (g.y + g.card_h / 2.0) / 1080.0), r, n), Some(i), "{n} players, row {r}");
                }
                assert_eq!(hit((g.cx / 1920.0, (g.by + g.bh / 2.0) / 1080.0), r, n), Some(3), "{n} players, row {r}");
            }
        }
    }

    #[test]
    fn every_ability_has_its_own_icon() {
        let all = icons();
        assert_eq!(all.len(), trial::COUNT + 1);
        for (i, a) in all.iter().enumerate() {
            assert_eq!(a[0].0 as usize, ICON);
            assert!(a[0].1.iter().filter(|p| p[3] > 0.9).count() > ICON * ICON / 2, "icon {i} is empty");
            assert!(all[..i].iter().all(|b| b[0].1 != a[0].1), "icon {i} is drawn twice");
        }
    }

    #[test]
    fn players_pick_with_their_own_buttons() {
        let h: TrialHandle = std::sync::Arc::new(std::sync::Mutex::new(TrialState::default()));
        {
            let mut s = trial::lock(&h);
            s.start(9);
            s.players = 2;
            // Open the card as the game would (via a cleared wave): use the
            // public test path.
            s.picking = true;
            s.offers = [[0, 3, 4], [5, 6, 7], [0xff; 3], [0xff; 3]];
        }
        let pad = |d| DevIn { dev: d, name: String::new(), buttons: 0 };
        use crate::gamepad::Device;
        let seats: Assign = [Some(Device::Keyboard), None, None, None];
        let mut p = Picker::default();
        let mut devs = vec![pad(Device::Keyboard)];
        assert!(p.frame(&h, 0, &devs, Some(&seats), None, false, false));
        devs[0].buttons = btn::RIGHT;
        p.frame(&h, 0, &devs, Some(&seats), None, false, false);
        devs[0].buttons = 0;
        p.frame(&h, 0, &devs, Some(&seats), None, false, false);
        devs[0].buttons = btn::CROSS;
        p.frame(&h, 0, &devs, Some(&seats), None, false, false);
        let s = trial::lock(&h);
        assert_eq!(s.chosen[0], Some(1));
        assert_eq!(s.chosen[1], None, "player 2 has no device here");
    }

    #[test]
    fn online_picks_go_through_the_game() {
        let h: TrialHandle = std::sync::Arc::new(std::sync::Mutex::new(TrialState::default()));
        {
            let mut s = trial::lock(&h);
            s.start(9);
            s.players = 2;
            s.picking = true;
            s.offers = [[0, 3, 4], [5, 6, 7], [0xff; 3], [0xff; 3]];
        }
        let mut p = Picker::default();
        // Player 2's PC. A button held as the card opens is no pick.
        let mut tick = |b: u16| p.online(&h, 1, b, None, false, false);
        assert_eq!(ask::unpack(tick(btn::CROSS)).unwrap().1, ask::LOOK);
        tick(0);
        assert_eq!(ask::unpack(tick(btn::RIGHT)).unwrap().0, 1);
        tick(0);
        let v = tick(btn::CROSS);
        assert_eq!(ask::unpack(v).unwrap().1, ask::TAKE + 1);
        // Nothing is picked on this PC alone; it goes on asking.
        assert_eq!(trial::lock(&h).chosen[1], None);
        assert_eq!(tick(0), v);
        assert_eq!(tick(btn::LEFT), v);
        trial::lock(&h).asked(1, v);
        assert_eq!(trial::lock(&h).chosen[1], Some(1));
        assert_eq!(tick(0), v, "asked until the card closes");
        trial::lock(&h).picking = false;
        assert_eq!(tick(0), 0);
    }

    #[test]
    fn online_reroll_then_pick() {
        let h: TrialHandle = std::sync::Arc::new(std::sync::Mutex::new(TrialState::default()));
        {
            let mut s = trial::lock(&h);
            s.start(9);
            s.players = 1;
            s.picking = true;
            s.offers[0] = [0, 3, 4];
        }
        let mut p = Picker::default();
        let mut tick = |b: u16| {
            let v = p.online(&h, 0, b, None, false, false);
            trial::lock(&h).asked(0, v);
            v
        };
        tick(0);
        tick(btn::DOWN);
        tick(0);
        tick(btn::CROSS);
        let s = trial::lock(&h).clone();
        assert_eq!((s.rerolls[0], s.chosen[0]), (0, None));
        tick(0);
        tick(btn::CROSS);
        assert_eq!(trial::lock(&h).chosen[0], Some(0));
    }

    #[test]
    #[ignore]
    fn card_shots() {
        // SOR_MENU_SHOTS=dir: writes the card at 16:9 and 21:9.
        let Some(dir) = std::env::var_os("SOR_MENU_SHOTS") else { return };
        let f = Fonts::new();
        // The longest descriptions, which must fit too.
        let mut long: Vec<(Ability, u8)> = Ability::ALL.iter().flat_map(|&a| (1..=a.max_level()).map(move |l| (a, l))).collect();
        long.sort_by_key(|(a, l)| std::cmp::Reverse(a.blurb(*l).len()));
        long.dedup_by_key(|x| x.0);
        let mk = |n: usize| CardScreen {
            wave: 4,
            rare: true,
            rows: (0..n)
                .map(|k| RowView {
                    player: k as u8,
                    name: None,
                    me: false,
                    colour: k as u8 + 1,
                    cards: long[k * 3..k * 3 + 3]
                        .iter()
                        .map(|&(a, l)| CardView { ability: a, name: a.name(), level: l, max: a.max_level(), blurb: a.blurb(l), rare: a.rare() })
                        .collect(),
                    cursor: (k % 4) as u8,
                    chosen: (k == 1).then_some(2),
                    rerolls: 1,
                    owned: if k == 0 { Ability::ALL.iter().map(|&a| (a, 2.min(a.max_level()))).collect() } else { vec![(Ability::HeavyHand, 2), (Ability::IronSkin, 1), (Ability::Quiver, 1)] },
                })
                .collect(),
        };
        for (n, w, h, online) in [(1usize, 1920u32, 1080u32, false), (2, 1920, 1080, false), (4, 1920, 1080, false), (1, 2560, 1080, false), (2, 1920, 1080, true), (4, 1920, 1080, true), (4, 2560, 1080, true), (1, 1280, 800, false), (2, 1280, 800, true), (4, 1280, 800, true)] {
            let mut v = mk(n);
            if online {
                for (k, r) in v.rows.iter_mut().enumerate() {
                    r.name = Some(["Maximus", "A Rather Long Name", "Bo", "Livia"][k].into());
                    r.me = k == 1;
                }
            }
            let c = paint(&f, w, h, &v);
            let p = std::path::Path::new(&dir).join(format!("trial-card-{n}p{}-{w}x{h}.png", if online { "-online" } else { "" }));
            let file = std::fs::File::create(&p).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(file), c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&c.bytes()).unwrap();
        }
    }
}
