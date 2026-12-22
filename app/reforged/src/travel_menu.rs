//! The travel map in the game (F1 > Game > Travel map: In game,
//! `sor_machine::travel`).
//!
//! The game's own map of Rome (its art, lit buildings and place labels,
//! read from the game data by `travel_art`) drawn over the area's last
//! picture, dimmed: no map screen, no fade. The places the map offers are
//! lit; the one under the cursor glows and shows its label, the one the
//! player is in is "You are here". Confirm travels; Back, Start (pause) or
//! Esc stays where the player is. The game waits while it is up, as under
//! the settings menu. It opens where the game would show its map (the
//! city's exits) and, with F1 > Game > Travel map in the hub, anywhere
//! outdoors in the hub (hold Select, or the travel map key).
//!
//! Without the game data (no `IMAGE0/0098.bin`) it falls back to a 16:9
//! card listing the places. Painted on the same software canvas as the PC
//! menus.

use std::time::{Duration, Instant};

use std::sync::Arc;

use sor_machine::pcboot::Language;
use sor_machine::travel::{Answer, Request};

use crate::travel_art::Art;

use crate::gamepad::MenuPad;
use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

const INK: Rgba = rgb(0xf3e7cd, 1.0);
const SOFT: Rgba = rgb(0xd8ccb6, 0.92);
const NOTE: Rgba = rgb(0xb49d7e, 1.0);
const GOLD: Rgba = rgb(0xe0b25c, 1.0);
const RULE: Rgba = rgb(0xb49d7e, 0.7);
const SHADOW: Rgba = [0.0, 0.0, 0.0, 0.75];
/// The map's lit buildings: offered places dimmed (the map's own
/// 0x60/0x80), the one under the cursor glowing.
const DIM: f32 = 0.75;
/// The glow's beat and how often the map is repainted for it.
const GLOW_PERIOD: f32 = 1.2;
const GLOW_FRAME: Duration = Duration::from_millis(50);

/// How long the card ignores confirm and back once shown, so a button
/// still down from play does not answer it.
const ARM: Duration = Duration::from_millis(350);
/// Held up / down: first repeat, then every.
const REPEAT_FIRST: Duration = Duration::from_millis(380);
const REPEAT: Duration = Duration::from_millis(120);

/// Who opened the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The game's own map step is up and waits for the answer.
    Game,
    /// The player, in the hub: staying just closes it, going leaves
    /// through `sor_machine::travel::go`.
    Hub,
    /// An exit asked for the map; shown before the game's fade out
    /// (`sor_machine::travel::exit_to_map`), answered through
    /// `sor_machine::travel::pick`.
    Early,
}

/// What the player picked, for the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Closed {
    pub answer: Answer,
    /// The area picked (`Answer::Go`).
    pub area: Option<u16>,
    /// The area the player is in, when the map lists it.
    pub here: Option<u16>,
    pub kind: Kind,
}

/// How long the map may stay up while the game travels before it goes
/// anyway.
const TRIP_MAX: Duration = Duration::from_secs(20);

pub struct TravelMenu {
    fonts: Fonts,
    req: Option<Request>,
    kind: Kind,
    /// After a pick that loads an area: what the map says meanwhile
    /// ("Travelling to ..."), when the trip began, and whether the game
    /// has left the area yet. The map stays up (and no loading card
    /// shows) until the new place is on screen.
    trip: Option<(String, Instant, bool)>,
    /// Window position of the map and its scale (layout units to pixels),
    /// for the mouse.
    geom: Option<(f32, f32, f32, f32)>,
    /// The game's map art: read on first use (`None` = not tried yet).
    art: Option<Result<Arc<Art>, String>>,
    /// The labels' language.
    pub language: Language,
    /// The map with the offered places dimly lit, for the size and the
    /// places it was painted for.
    base: Option<(u32, u32, Vec<u16>, Canvas)>,
    /// Test pictures: read the art from here instead of the game folder.
    #[cfg(test)]
    art_dir: Option<std::path::PathBuf>,
    cursor: usize,
    opened: Instant,
    dirty: bool,
    painted: Option<(u32, u32)>,
    /// Pad: buttons down last frame (an answer needs a fresh press) and the
    /// held direction's next repeat.
    pad_held: bool,
    pad_dir: i32,
    pad_next: Option<Instant>,
    /// The answer for the game, taken by the host.
    answer: Option<Closed>,
    last_paint: Instant,
}

/// The pad buttons as the menu reads them: `modern` = Cross / A confirms
/// and Circle / B goes back (controls.ini `menu_circle_goes_back`); the
/// original PAL layout confirms with Cross or Circle and goes back with
/// Triangle. Start (pause) always stays.
pub fn pad_buttons(mp: &MenuPad, modern: bool) -> (bool, bool) {
    if modern {
        (mp.confirm, mp.back || mp.close)
    } else {
        (mp.confirm || mp.back, mp.north || mp.close)
    }
}

impl TravelMenu {
    pub fn new() -> TravelMenu {
        TravelMenu {
            fonts: Fonts::new(),
            req: None,
            kind: Kind::Game,
            trip: None,
            geom: None,
            art: None,
            language: Language::English,
            base: None,
            #[cfg(test)]
            art_dir: None,
            cursor: 0,
            opened: Instant::now(),
            dirty: false,
            painted: None,
            pad_held: true,
            pad_dir: 0,
            pad_next: None,
            answer: None,
            last_paint: Instant::now(),
        }
    }

    /// Up and waiting for the player (the game waits too).
    pub fn active(&self) -> bool {
        self.req.is_some() && self.trip.is_none()
    }

    /// On screen: waiting, or showing the trip while the game loads.
    pub fn showing(&self) -> bool {
        self.req.is_some()
    }

    /// Showing a trip while the game loads the place picked.
    pub fn travelling(&self) -> bool {
        self.trip.is_some()
    }

    /// While travelling: `left` = the game is out of the area it was in,
    /// `shown` = an area is in play on screen with no fade (and the
    /// host's hidden travel is over). The map goes once the game has left
    /// and the new place shows, or after `TRIP_MAX`.
    pub fn trip_update(&mut self, left: bool, shown: bool) {
        let Some((_, since, gone)) = &mut self.trip else { return };
        *gone |= left;
        if (*gone && shown) || since.elapsed() >= TRIP_MAX {
            println!("reforged: travel map: arrived ({:.2} s)", since.elapsed().as_secs_f32());
            self.trip = None;
            self.req = None;
            self.dirty = true;
        }
    }

    /// Opens for the game's own map step.
    pub fn open(&mut self, req: Request) {
        self.open_as(req, Kind::Game);
    }

    /// Opens in the hub (`sor_machine::travel::here`).
    pub fn open_hub(&mut self, req: Request) {
        self.open_as(req, Kind::Hub);
    }

    /// Opens as an exit asks for the map (`sor_machine::travel::exit_to_map`).
    pub fn open_early(&mut self, req: Request) {
        self.open_as(req, Kind::Early);
    }

    fn open_as(&mut self, req: Request, kind: Kind) {
        let names: Vec<&str> = req.places.iter().map(|p| p.name.as_str()).collect();
        println!("reforged: travel map ({kind:?}): {}", names.join(", "));
        self.kind = kind;
        self.trip = None;
        if self.art.is_none() {
            #[cfg(test)]
            let dir = self.art_dir.clone().unwrap_or_else(crate::launcher::data_dir);
            #[cfg(not(test))]
            let dir = crate::launcher::data_dir();
            let art = crate::travel_art::load(&dir, self.language).map(Arc::new);
            if let Err(e) = &art {
                println!("reforged: travel map: no map art ({e}): showing the list");
            }
            self.art = Some(art);
        }
        self.cursor = req.cursor.min(req.places.len().saturating_sub(1));
        self.req = Some(req);
        self.opened = Instant::now();
        self.dirty = true;
        self.pad_held = true;
        self.pad_dir = 0;
        self.pad_next = None;
        self.answer = None;
    }

    /// The player's answer, once given (the map is closed by then).
    pub fn take_answer(&mut self) -> Option<Closed> {
        self.answer.take()
    }

    fn armed(&self) -> bool {
        self.opened.elapsed() >= ARM
    }

    /// Moves the cursor (wraps round, like the map's).
    pub fn step(&mut self, by: i32) {
        if !self.active() {
            return;
        }
        let Some(r) = &self.req else { return };
        let n = r.places.len() as i32;
        if n == 0 || by == 0 {
            return;
        }
        self.cursor = (self.cursor as i32 + by).rem_euclid(n) as usize;
        self.dirty = true;
    }

    fn close(&mut self, a: Answer) {
        let what = match (a, &self.req) {
            (Answer::Go(i), Some(r)) => r.places.get(i).map_or("?".into(), |p| p.name.clone()),
            _ => "stay".into(),
        };
        println!("reforged: travel map: {what}");
        let area = match (a, &self.req) {
            (Answer::Go(i), Some(r)) => r.places.get(i).map(|p| p.area),
            _ => None,
        };
        let here_place = self.req.as_ref().and_then(|r| r.stay().and_then(|i| r.places.get(i)));
        let here = here_place.map(|p| p.area);
        self.answer = Some(Closed { answer: a, area, here, kind: self.kind });
        // A pick that loads an area keeps the map up until the place is on
        // screen: going anywhere, or staying when the game has already
        // left (its map step or an exit; the place left is reloaded).
        let goes = match a {
            Answer::Go(i) => self.req.as_ref().and_then(|r| r.places.get(i)).map(|p| format!("Travelling to {}", p.name)),
            Answer::Stay if self.kind != Kind::Hub => here_place.map(|p| format!("Returning to {}", p.name)),
            Answer::Stay => None,
        };
        match goes {
            Some(t) => {
                if let (Answer::Stay, Some(i)) = (a, self.req.as_ref().and_then(Request::stay)) {
                    self.cursor = i;
                }
                self.trip = Some((t, Instant::now(), false));
            }
            None => self.req = None,
        }
        self.dirty = true;
    }

    /// The place under the pointer (window pixels), if any: a lit
    /// building, or the label shown.
    fn hit(&self, x: f32, y: f32) -> Option<usize> {
        let (ox, oy, sx, sy) = self.geom?;
        let Some(Ok(art)) = &self.art else { return None };
        let r = self.req.as_ref()?;
        let (u, v) = ((x - ox) / sx, (y - oy) / sy);
        let inside = |s: &crate::travel_art::Spr, pad: f32| u >= s.x - pad && u < s.x + s.w + pad && v >= s.y - pad && v < s.y + s.h + pad;
        if let Some(l) = r.places.get(self.cursor).and_then(|p| art.names.get(usize::from(p.name_no))) {
            if l.iter().any(|s| inside(s, 0.0)) {
                return Some(self.cursor);
            }
        }
        r.places.iter().position(|p| art.lits.get(usize::from(p.name_no)).is_some_and(|s| usize::from(p.name_no) < crate::travel_art::LIT && inside(s, 4.0)))
    }

    /// The pointer moved: the place under it is picked out.
    pub fn hover(&mut self, x: f32, y: f32) {
        if !self.active() {
            return;
        }
        if let Some(i) = self.hit(x, y).filter(|&i| i != self.cursor) {
            self.cursor = i;
            self.dirty = true;
        }
    }

    /// A left click: travels to the place under the pointer. True when
    /// the map closed or began the trip.
    pub fn click(&mut self, x: f32, y: f32) -> bool {
        if !self.active() {
            return false;
        }
        match self.hit(x, y) {
            Some(i) => {
                self.cursor = i;
                self.confirm()
            }
            None => false,
        }
    }

    /// Confirm: travel to the place under the cursor (the place being left
    /// counts as staying).
    pub fn confirm(&mut self) -> bool {
        if !self.armed() || !self.active() {
            return false;
        }
        let here = self.req.as_ref().and_then(Request::stay) == Some(self.cursor);
        self.close(if here { Answer::Stay } else { Answer::Go(self.cursor) });
        true
    }

    /// Back / Start / Esc: stay where the player is.
    pub fn back(&mut self) -> bool {
        if !self.armed() || !self.active() {
            return false;
        }
        self.close(Answer::Stay);
        true
    }

    /// One frame of controller input. Returns true when the card closed.
    pub fn pad(&mut self, mp: &MenuPad, modern: bool) -> bool {
        if !self.active() {
            return false;
        }
        let (ok, back) = pad_buttons(mp, modern);
        let fresh = !self.pad_held;
        self.pad_held = ok || back;
        let dir = if mp.up || mp.left { -1 } else if mp.down || mp.right { 1 } else { 0 };
        let now = Instant::now();
        if dir == 0 {
            self.pad_next = None;
        } else if dir != self.pad_dir {
            self.step(dir);
            self.pad_next = Some(now + REPEAT_FIRST);
        } else if self.pad_next.is_some_and(|t| now >= t) {
            self.step(dir);
            self.pad_next = Some(now + REPEAT);
        }
        self.pad_dir = dir;
        if !fresh {
            return false;
        }
        if back {
            return self.back();
        }
        if ok {
            return self.confirm();
        }
        false
    }

    pub fn needs_paint(&self, w: u32, h: u32) -> bool {
        self.dirty || self.painted != Some((w, h)) || (self.req.is_some() && self.has_art() && self.last_paint.elapsed() >= GLOW_FRAME)
    }

    fn has_art(&self) -> bool {
        matches!(self.art, Some(Ok(_)))
    }

    /// Paints the card for a `w` x `h` window: the canvas and its top-left
    /// corner. The card is 16:9, at most 62% of the window's height.
    /// `hints` = (travel, stay) button names for the footer.
    pub fn paint(&mut self, w: u32, h: u32, hints: (&str, &str)) -> Option<(Canvas, u32, u32)> {
        self.dirty = false;
        self.painted = Some((w, h));
        self.last_paint = Instant::now();
        if let Some(Ok(art)) = &self.art {
            let art = Arc::clone(art);
            return self.paint_map(&art, w, h, hints);
        }
        let r = self.req.as_ref()?;
        let (ww, wh) = (w as f32, h as f32);
        let ch = (wh * 0.62).min(ww * 0.9 * 9.0 / 16.0).max(180.0);
        let cw = ch * 16.0 / 9.0;
        let mut c = Canvas::new(cw.ceil() as u32, ch.ceil() as u32);
        let f = &self.fonts;
        c.rrect(0.0, 0.0, cw, ch, ch * 0.02, [0.07, 0.05, 0.035, 0.9]);
        c.rrect_line(ch * 0.015, ch * 0.015, cw - ch * 0.03, ch - ch * 0.03, ch * 0.015, (ch * 0.003).max(1.0), RULE);
        let shadowed = |c: &mut Canvas, face: Face, size: f32, x: f32, y: f32, t: &str, col: Rgba| {
            let o = (size * 0.06).max(1.0);
            c.text(f, face, size, x + o, y + o, t, SHADOW);
            c.text(f, face, size, x, y, t, col);
        };
        // Heading.
        c.text_centred(f, Face::Belleza, ch * 0.035, cw / 2.0, ch * 0.12, "ROME", NOTE);
        let title = "Where to?";
        let ts = ch * 0.075;
        let tw = Canvas::measure(f, Face::Cinzel, ts, title);
        shadowed(&mut c, Face::Cinzel, ts, (cw - tw) / 2.0, ch * 0.215, title, INK);
        c.line((cw * 0.32, ch * 0.255), (cw * 0.68, ch * 0.255), (ch * 0.003).max(1.0), RULE);
        // The places: rows shrink to fit between heading and footer.
        let n = r.places.len().max(1);
        let (top, bottom) = (ch * 0.30, ch * 0.84);
        let row = ((bottom - top) / n as f32).min(ch * 0.105);
        let y0 = top + ((bottom - top) - row * n as f32) / 2.0;
        let (rx, rw) = (cw * 0.2, cw * 0.6);
        let size = (row * 0.5).min(ch * 0.05);
        for (i, p) in r.places.iter().enumerate() {
            let y = y0 + row * i as f32;
            let lit = i == self.cursor;
            let (bh, by) = (row * 0.84, y + row * 0.08);
            if lit {
                c.rrect(rx, by, rw, bh, bh * 0.18, [0.55, 0.40, 0.18, 0.35]);
                c.rrect_line(rx, by, rw, bh, bh * 0.18, (ch * 0.003).max(1.0), [GOLD[0], GOLD[1], GOLD[2], 0.9]);
                c.diamond(rx + bh * 0.45, by + bh / 2.0, bh * 0.14, GOLD);
            }
            let base = by + bh / 2.0 + size * 0.36;
            shadowed(&mut c, Face::Cinzel, size, rx + bh * 0.9, base, &p.name, if lit { INK } else { SOFT });
            if p.here {
                c.text_right(f, Face::Belleza, size * 0.62, rx + rw - bh * 0.4, base - size * 0.05, "You are here", if lit { GOLD } else { NOTE });
            }
        }
        // Footer: what the buttons do.
        let fs = ch * 0.032;
        match &self.trip {
            Some((t, _, _)) => c.text_centred(f, Face::Belleza, fs, cw / 2.0, ch * 0.93, t, GOLD),
            None => {
                let (travel, stay) = hints;
                c.text(f, Face::Belleza, fs, cw * 0.07, ch * 0.93, stay, NOTE);
                c.text_right(f, Face::Belleza, fs, cw * 0.93, ch * 0.93, travel, NOTE);
            }
        }
        let x0 = ((ww - cw) / 2.0).max(0.0) as u32;
        let y0 = ((wh - ch) / 2.0).max(0.0) as u32;
        Some((c, x0, y0))
    }
}

impl TravelMenu {
    /// The game's map, 4:3 as the game draws it, as large as fits above a
    /// footer line, centred in the window (the scene shows dimmed at the
    /// sides, so the screen stays 16:9).
    fn paint_map(&mut self, art: &Art, w: u32, h: u32, hints: (&str, &str)) -> Option<(Canvas, u32, u32)> {
        use crate::travel_art::{H, LIT, W};
        let r = self.req.as_ref()?;
        let (ww, wh) = (w as f32, h as f32);
        let foot = (wh * 0.065).max(22.0);
        let ph = (wh * 0.9 - foot).min(ww * 0.94 * 3.0 / 4.0).max(120.0);
        let pw = ph * 4.0 / 3.0;
        let (sx, sy) = (pw / W, ph / H);
        let (cw, ch) = (pw.ceil() as u32, (ph + foot).ceil() as u32);
        let at = |s: &crate::travel_art::Spr| [s.x * sx, s.y * sy, s.w * sx, s.h * sy];
        let src = |s: &crate::travel_art::Spr| [s.u, s.v, s.w, s.h];
        let nos: Vec<u16> = r.places.iter().map(|p| p.name_no).collect();
        let fresh = !matches!(&self.base, Some((bw, bh, bn, _)) if (*bw, *bh) == (cw, ch) && *bn == nos);
        if fresh {
            let mut b = Canvas::new(cw, ch);
            b.image_part(&art.map.px, art.map.w, art.map.h, src(&art.bare), at(&art.bare), [1.0; 4]);
            for &no in &nos {
                if let Some(s) = art.lits.get(usize::from(no)).filter(|_| usize::from(no) < LIT) {
                    b.image_part(&art.lit.px, art.lit.w, art.lit.h, src(s), at(s), [DIM, DIM, DIM, 1.0]);
                }
            }
            self.base = Some((cw, ch, nos.clone(), b));
        }
        let mut c = self.base.as_ref()?.3.clone();
        let f = &self.fonts;
        let place = r.places.get(self.cursor)?;
        let no = usize::from(place.name_no);
        // The place under the cursor glows (the map's blink, smoothed).
        let t = self.opened.elapsed().as_secs_f32();
        let k = 0.55 + 0.45 * (0.5 + 0.5 * (t * std::f32::consts::TAU / GLOW_PERIOD).sin());
        if let Some(s) = art.lits.get(no).filter(|_| no < LIT) {
            c.image_part(&art.lit.px, art.lit.w, art.lit.h, src(s), at(s), [k * 1.3, k * 1.2, k * 1.05, k]);
        }
        let labels = art.names.get(no).filter(|l| !l.is_empty());
        match labels {
            Some(l) => {
                for s in l {
                    c.image_part(&art.labels.px, art.labels.w, art.labels.h, src(s), at(s), [1.0; 4]);
                }
            }
            None => {
                // No label of its own: its name on a plate near the bottom.
                let size = ph * 0.045;
                let tw = Canvas::measure(f, Face::Cinzel, size, &place.name);
                let (bx, by, bw, bh) = ((pw - tw) / 2.0 - size, ph * 0.84, tw + size * 2.0, size * 1.6);
                c.rrect(bx, by, bw, bh, bh * 0.2, [0.06, 0.045, 0.03, 0.85]);
                c.rrect_line(bx, by, bw, bh, bh * 0.2, (ph * 0.003).max(1.0), RULE);
                c.text_centred(f, Face::Cinzel, size, pw / 2.0, by + bh * 0.5 + size * 0.36, &place.name, INK);
            }
        }
        // "You are here" under the building of the place the player is in.
        if let Some(s) = r.places.iter().find(|p| p.here).and_then(|p| art.lits.get(usize::from(p.name_no)).filter(|_| usize::from(p.name_no) < LIT)) {
            let size = (ph * 0.03).max(11.0);
            let text = "You are here";
            let tw = Canvas::measure(f, Face::Belleza, size, text);
            let cx = (s.x + s.w / 2.0) * sx;
            let top = ((s.y + s.h) * sy + size * 0.2).min(ph - size * 2.0);
            let (bw, bh) = (tw + size * 1.2, size * 1.5);
            let bx = (cx - bw / 2.0).clamp(0.0, pw - bw);
            let pin = size * 0.35;
            c.triangle((cx - pin, top + pin), (cx + pin, top + pin), (cx, top), GOLD);
            c.rrect(bx, top + pin, bw, bh, bh * 0.25, [0.06, 0.045, 0.03, 0.88]);
            c.rrect_line(bx, top + pin, bw, bh, bh * 0.25, (ph * 0.0025).max(1.0), GOLD);
            c.text_centred(f, Face::Belleza, size, bx + bw / 2.0, top + pin + bh * 0.5 + size * 0.34, text, GOLD);
        }
        // Footer: the buttons, or the trip under way.
        let fs = (foot * 0.42).max(12.0);
        let base = ph + foot * 0.62;
        let shadowed = |c: &mut Canvas, x: f32, t: &str, col: Rgba, side: i32| {
            let o = (fs * 0.07).max(1.0);
            for (dx, cc) in [(o, SHADOW), (0.0, col)] {
                match side {
                    -1 => {
                        c.text(f, Face::Belleza, fs, x + dx, base + dx, t, cc);
                    }
                    0 => c.text_centred(f, Face::Belleza, fs, x + dx, base + dx, t, cc),
                    _ => c.text_right(f, Face::Belleza, fs, x + dx, base + dx, t, cc),
                }
            }
        };
        match &self.trip {
            Some((t, since, _)) => {
                let dots = ".".repeat(1 + (since.elapsed().as_millis() / 400 % 3) as usize);
                shadowed(&mut c, pw / 2.0, &format!("{t}{dots}"), GOLD, 0);
            }
            None => {
                let (travel, stay) = hints;
                shadowed(&mut c, pw * 0.03, stay, SOFT, -1);
                shadowed(&mut c, pw * 0.97, travel, SOFT, 1);
            }
        }
        let x0 = ((ww - cw as f32) / 2.0).max(0.0) as u32;
        let y0 = ((wh - ch as f32) / 2.0).max(0.0) as u32;
        self.geom = Some((x0 as f32, y0 as f32, sx, sy));
        Some((c, x0, y0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sor_machine::travel::Place;

    fn req() -> Request {
        let p = |area: u16, no: u16, here: bool| Place { area, name_no: no, name: sor_machine::travel::place_name(no), here };
        Request { places: vec![p(0xa2, 0, true), p(0x20, 12, false), p(0xe0, 1, false)], cursor: 0 }
    }

    fn armed(m: &mut TravelMenu) {
        m.opened = Instant::now() - ARM;
    }

    #[test]
    fn confirm_goes_and_back_stays() {
        let mut m = TravelMenu::new();
        m.open(req());
        assert!(!m.confirm(), "not armed yet");
        armed(&mut m);
        m.step(1);
        assert!(m.confirm());
        assert_eq!(m.take_answer().map(|c| (c.answer, c.area, c.here, c.kind)), Some((Answer::Go(1), Some(0x20), Some(0xa2), Kind::Game)));
        // The map stays up while the game travels, and takes no input.
        assert!(m.showing() && m.travelling() && !m.active());
        m.trip_update(false, true);
        assert!(m.showing(), "still in the area left");
        m.trip_update(true, false);
        m.trip_update(false, true);
        assert!(!m.showing());
        assert!(!m.active());
        m.open(req());
        armed(&mut m);
        m.step(2);
        assert!(m.back());
        assert_eq!(m.take_answer().map(|c| c.answer), Some(Answer::Stay));
        // Confirming the place being left is staying too.
        m.open(req());
        armed(&mut m);
        assert!(m.confirm());
        assert_eq!(m.take_answer().map(|c| c.answer), Some(Answer::Stay));
    }

    #[test]
    fn hub_stay_just_closes() {
        let mut m = TravelMenu::new();
        m.open_hub(req());
        armed(&mut m);
        assert!(m.back());
        assert_eq!(m.take_answer().map(|c| c.kind), Some(Kind::Hub));
        assert!(!m.showing(), "no trip: nothing is loaded");
        // An exit's map: staying reloads the place left, so it shows the trip.
        m.open_early(req());
        armed(&mut m);
        assert!(m.back());
        assert!(m.travelling());
    }

    #[test]
    fn cursor_wraps() {
        let mut m = TravelMenu::new();
        m.open(req());
        m.step(-1);
        assert_eq!(m.cursor, 2);
        m.step(1);
        assert_eq!(m.cursor, 0);
    }

    #[test]
    fn pad_layouts() {
        let mp = |confirm, back, north, close| MenuPad { confirm, back, north, close, ..Default::default() };
        // New: A / Cross travels, B / Circle and Start stay.
        assert_eq!(pad_buttons(&mp(true, false, false, false), true), (true, false));
        assert_eq!(pad_buttons(&mp(false, true, false, false), true), (false, true));
        // Old (PAL): Circle confirms too, Triangle goes back.
        assert_eq!(pad_buttons(&mp(false, true, false, false), false), (true, false));
        assert_eq!(pad_buttons(&mp(false, false, true, false), false), (false, true));
        assert_eq!(pad_buttons(&mp(false, false, false, true), false), (false, true));
        let mut m = TravelMenu::new();
        m.open(req());
        armed(&mut m);
        // A button held when the card opened does nothing until let go.
        assert!(!m.pad(&mp(true, false, false, false), true));
        assert!(!m.pad(&MenuPad::default(), true));
        assert!(m.pad(&mp(false, false, false, true), true));
        assert_eq!(m.take_answer().map(|c| c.answer), Some(Answer::Stay));
    }

    #[test]
    fn card_is_16_9_and_fits() {
        let mut m = TravelMenu::new();
        m.art = Some(Err("no game data".into()));
        m.open(req());
        for (w, h) in [(1280, 720), (3440, 1440), (1280, 1024), (800, 450)] {
            let (c, x, y) = m.paint(w, h, ("Enter: travel", "Esc: stay here")).expect("painted");
            assert!((c.w as f32 / c.h as f32 - 16.0 / 9.0).abs() < 0.02);
            assert!(x + c.w <= w && y + c.h <= h, "{w}x{h}");
        }
    }

    /// `SOR_GAME_DIR=<game folder>`: the game's map fits every window
    /// and reaches the edges of none.
    #[test]
    fn map_fits() {
        let Some(dir) = std::env::var_os("SOR_GAME_DIR") else { return };
        let mut m = TravelMenu::new();
        m.art_dir = Some(dir.into());
        m.open_hub(req());
        assert!(m.has_art());
        for (w, h) in [(1280, 720), (3440, 1440), (1280, 1024), (800, 450), (1920, 1080)] {
            let (c, x, y) = m.paint(w, h, ("Enter: travel", "Esc: stay here")).expect("painted");
            assert!(x + c.w <= w && y + c.h <= h, "{w}x{h}");
            assert!(c.w < w, "the scene shows at the sides: {w}x{h}");
        }
        // The mouse: Pansa's House lit building (layout 334,228 56x56).
        let _ = m.paint(1920, 1080, ("", "")).unwrap();
        let (ox, oy, sx, sy) = m.geom.unwrap();
        m.hover(ox + 362.0 * sx, oy + 256.0 * sy);
        assert_eq!(m.cursor, 1);
        m.hover(ox + 2.0, oy + 2.0);
        assert_eq!(m.cursor, 1, "nothing under the pointer: the cursor stays");
        // The glow repaints; a closed map does not.
        m.last_paint = Instant::now() - GLOW_FRAME;
        assert!(m.needs_paint(1920, 1080));
        armed(&mut m);
        m.back();
        m.dirty = false;
        assert!(!m.needs_paint(1920, 1080));
    }

    /// `SOR_TRAVEL_SHOT=out.png [SOR_TRAVEL_BACKDROP=frame.png]`: the
    /// card over a dimmed picture at 1920x1080, as the game shows it.
    #[test]
    #[ignore]
    fn shot() {
        let Ok(out) = std::env::var("SOR_TRAVEL_SHOT") else { return };
        let (w, h) = crate::ui::shot_size();
        let mut back = vec![40u8; (w * h * 4) as usize];
        if let Some(Ok(f)) = std::env::var("SOR_TRAVEL_BACKDROP").ok().map(std::fs::File::open) {
            let mut r = png::Decoder::new(std::io::BufReader::new(f)).read_info().unwrap();
            let mut buf = vec![0; r.output_buffer_size().unwrap()];
            let info = r.next_frame(&mut buf).unwrap();
            let ch = info.color_type.samples();
            for y in 0..h {
                for x in 0..w {
                    let sx = (x * info.width / w) as usize;
                    let sy = (y * info.height / h) as usize;
                    let i = (sy * info.width as usize + sx) * ch;
                    let o = ((y * w + x) * 4) as usize;
                    back[o..o + 3].copy_from_slice(&buf[i..i + 3]);
                }
            }
        }
        // The dim the game draws under the card (0.5).
        for p in back.chunks_mut(4) {
            for v in &mut p[..3] {
                *v /= 2;
            }
            p[3] = 255;
        }
        let mut m = TravelMenu::new();
        m.art_dir = std::env::var_os("SOR_GAME_DIR").map(Into::into);
        m.open(req());
        if let Ok(n) = std::env::var("SOR_TRAVEL_CURSOR") {
            m.cursor = n.parse().unwrap();
        } else {
            m.step(1);
        }
        if std::env::var_os("SOR_TRAVEL_TRIP").is_some() {
            armed(&mut m);
            m.confirm();
        }
        let t = std::time::Instant::now();
        let (c, x0, y0) = m.paint(w, h, ("Cross: travel", "Circle / Start: stay here")).unwrap();
        let first = t.elapsed();
        let t = std::time::Instant::now();
        let _ = m.paint(w, h, ("Cross: travel", "Circle / Start: stay here")).unwrap();
        println!("paint: first {first:?}, again {:?}", t.elapsed());
        let px = c.bytes();
        for y in 0..c.h {
            for x in 0..c.w {
                let s = ((y * c.w + x) * 4) as usize;
                let o = (((y + y0) * w + x + x0) * 4) as usize;
                let a = px[s + 3] as u32;
                for k in 0..3 {
                    back[o + k] = (px[s + k] as u32 + back[o + k] as u32 * (255 - a) / 255).min(255) as u8;
                }
            }
        }
        crate::bugreport::write_png(std::path::Path::new(&out), w, h, &back).unwrap();
    }
}
