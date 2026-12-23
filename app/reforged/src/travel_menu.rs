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
//! menus; the map itself on a worker thread, and only the parts that
//! changed (`travel_map`): the game runs on under it during a trip.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use std::sync::Arc;

use sor_machine::pcboot::Language;
use sor_machine::travel::{Answer, Request};

use crate::travel_art::Art;
use crate::travel_map::{Foot, Geom, Look, Patch, Worker};

use crate::gamepad::MenuPad;
use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

pub(crate) const INK: Rgba = rgb(0xf3e7cd, 1.0);
pub(crate) const SOFT: Rgba = rgb(0xd8ccb6, 0.92);
const NOTE: Rgba = rgb(0xb49d7e, 1.0);
pub(crate) const GOLD: Rgba = rgb(0xe0b25c, 1.0);
pub(crate) const RULE: Rgba = rgb(0xb49d7e, 0.7);
pub(crate) const SHADOW: Rgba = [0.0, 0.0, 0.0, 0.75];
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
    /// Where the map is in the window, for the mouse.
    geom: Option<Geom>,
    /// The game's map art, from the worker (`None` = not read yet).
    art: Option<Result<Arc<Art>, String>>,
    /// Paints the map (started when it first opens).
    worker: Option<Worker>,
    /// Which painting of the whole map the window shows or waits for.
    gen: u64,
    /// The whole map of `gen` is on the GPU.
    ready: bool,
    /// What the worker was last asked for, and when.
    asked: Option<(Look, Instant)>,
    /// Painted, not uploaded yet.
    patches: VecDeque<Patch>,
    /// The labels' language.
    pub language: Language,
    /// The place names redrawn sharp (`Display::crisp_text`).
    pub crisp: bool,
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
            worker: None,
            gen: 0,
            ready: false,
            asked: None,
            patches: VecDeque::new(),
            language: Language::English,
            crisp: true,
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
        if self.worker.is_none() && self.art.is_none() {
            #[cfg(test)]
            let dir = self.art_dir.clone().unwrap_or_else(crate::launcher::data_dir);
            #[cfg(not(test))]
            let dir = crate::launcher::data_dir();
            self.worker = Some(Worker::new(dir, self.language));
        }
        // A new map: nothing of the last one may show.
        self.renew();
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
        let Geom { x0, y0, sx, sy, .. } = self.geom?;
        let Some(Ok(art)) = &self.art else { return None };
        let r = self.req.as_ref()?;
        let (u, v) = ((x - x0 as f32) / sx, (y - y0 as f32) / sy);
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

    /// The list card wants painting (the map has [`Self::poll`]).
    pub fn needs_paint(&self, w: u32, h: u32) -> bool {
        !self.on_map() && (self.dirty || self.painted != Some((w, h)))
    }

    /// The game's map shows (or is being painted), not the list card.
    pub fn on_map(&self) -> bool {
        !matches!(self.art, Some(Err(_)))
    }

    /// The whole map is on the GPU and may be drawn.
    pub fn map_ready(&self) -> bool {
        self.ready
    }

    /// The map on the GPU no longer counts: painted whole again.
    fn renew(&mut self) {
        self.gen += 1;
        self.ready = false;
        self.asked = None;
        self.patches.clear();
    }

    /// Once a redraw while the map is up: takes what the worker painted,
    /// asks for what has changed since, and returns what to upload now.
    /// The whole map comes in strips, one a redraw, so no redraw waits
    /// for 18 MB; the small parts (glow, label, footer) all at once.
    pub fn poll(&mut self, w: u32, h: u32, hints: (&str, &str)) -> Vec<Patch> {
        let geom = Geom::new(w, h);
        if self.geom != Some(geom) {
            self.geom = Some(geom);
            self.renew();
        }
        let Some(worker) = self.worker.as_mut() else { return Vec::new() };
        if let Some(done) = worker.take() {
            if self.art.is_none() {
                if let Err(e) = &done.art {
                    println!("reforged: travel map: no map art ({e}): showing the list");
                }
                self.art = Some(done.art);
            }
            if done.gen == self.gen {
                self.patches.extend(done.patches);
            }
        }
        if !self.on_map() {
            self.worker = None;
            self.dirty = true;
            return Vec::new();
        }
        // The next picture: only once this one is on the GPU, and the glow
        // on its own beat.
        if self.patches.is_empty() && self.worker.as_ref().is_some_and(|w| !w.busy()) {
            let due = self.dirty || self.asked.as_ref().is_none_or(|(_, t)| t.elapsed() >= GLOW_FRAME);
            if let Some(look) = due.then(|| self.look(geom, hints)).flatten() {
                self.dirty = false;
                if self.asked.as_ref().is_none_or(|(l, _)| *l != look) {
                    if let Some(worker) = self.worker.as_mut() {
                        worker.ask(look.clone());
                    }
                }
                self.asked = Some((look, Instant::now()));
            }
        }
        let n = match self.patches.front() {
            Some(p) if p.whole => 1,
            _ => self.patches.len(),
        };
        let out: Vec<Patch> = self.patches.drain(..n).collect();
        self.ready |= out.last().is_some_and(|p| p.whole && p.last);
        out
    }

    /// What the map should show now.
    fn look(&self, geom: Geom, hints: (&str, &str)) -> Option<Look> {
        let r = self.req.as_ref()?;
        let place = r.places.get(self.cursor)?;
        // The place under the cursor glows (the map's blink, smoothed).
        let t = self.opened.elapsed().as_secs_f32();
        let glow = 0.55 + 0.45 * (0.5 + 0.5 * (t * std::f32::consts::TAU / GLOW_PERIOD).sin());
        let foot = match &self.trip {
            Some((t, since, _)) => Foot::Trip(format!("{t}{}", ".".repeat(1 + (since.elapsed().as_millis() / 400 % 3) as usize))),
            None => Foot::Hints(hints.0.into(), hints.1.into()),
        };
        Some(Look {
            gen: self.gen,
            geom,
            places: r.places.iter().map(|p| p.name_no).collect(),
            here: r.places.iter().find(|p| p.here).map(|p| p.name_no),
            cursor: (place.name_no, place.name.clone()),
            glow,
            foot,
            crisp: self.crisp,
        })
    }

    /// Paints the list card for a `w` x `h` window: the canvas and its
    /// top-left corner. The card is 16:9, at most 62% of the window's height.
    /// `hints` = (travel, stay) button names for the footer.
    pub fn paint(&mut self, w: u32, h: u32, hints: (&str, &str)) -> Option<(Canvas, u32, u32)> {
        self.dirty = false;
        self.painted = Some((w, h));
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
        for (w, h) in [(1280, 720), (3440, 1440), (1280, 1024), (800, 450), (1920, 1080)] {
            let p = whole_map(&mut m, w, h);
            assert!(m.on_map());
            let g = m.geom.unwrap();
            assert!(g.x0 + g.cw <= w && g.y0 + g.ch <= h, "{w}x{h}");
            assert!(g.cw < w, "the scene shows at the sides: {w}x{h}");
            assert_eq!(p.iter().map(|p| p.rect[3]).sum::<u32>(), g.ch, "strips cover the map");
        }
        // The mouse: Pansa's House lit building (layout 334,228 56x56).
        let g = m.geom.unwrap();
        m.hover(g.x0 as f32 + 362.0 * g.sx, g.y0 as f32 + 256.0 * g.sy);
        assert_eq!(m.cursor, 1);
        m.hover(g.x0 as f32 + 2.0, g.y0 as f32 + 2.0);
        assert_eq!(m.cursor, 1, "nothing under the pointer: the cursor stays");
        // From here on only parts of it are painted.
        let start = Instant::now();
        let mut n = 0;
        while start.elapsed() < Duration::from_millis(400) {
            for p in m.poll(1920, 1080, ("Enter: travel", "Esc: stay here")) {
                assert!(!p.whole && p.rect[2] * p.rect[3] < g.cw * g.ch / 8, "a part: {:?}", p.rect);
                n += 1;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(n >= 2, "the glow goes on: {n} parts");
        assert!(m.map_ready());
        // Opened again: not shown until it is painted anew.
        armed(&mut m);
        m.back();
        m.open_hub(req());
        assert!(!m.map_ready());
        whole_map(&mut m, 1920, 1080);
    }

    /// Polls until the whole map has come.
    fn whole_map(m: &mut TravelMenu, w: u32, h: u32) -> Vec<Patch> {
        let start = Instant::now();
        let mut out = Vec::new();
        loop {
            let p = m.poll(w, h, ("Cross: travel", "Circle / Start: stay here"));
            assert!(p.len() <= 1, "one strip a redraw");
            out.extend(p);
            if m.map_ready() {
                return out;
            }
            assert!(m.on_map() && start.elapsed().as_secs() < 30, "the map comes");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// `SOR_GAME_DIR=<game folder> [SOR_TRIP_SECONDS=20]`: a trip at 4K as
    /// the main loop runs it: a tick every 1/60 s, the map brought up to
    /// date between them. Prints the tick intervals; none may be late for
    /// the map's sake (it painted all of itself 20 times a second here
    /// once: every third tick 10 ms and more late).
    #[test]
    #[ignore]
    fn trip_ticks() {
        let Some(dir) = std::env::var_os("SOR_GAME_DIR") else { return };
        let secs: u64 = std::env::var("SOR_TRIP_SECONDS").ok().and_then(|v| v.parse().ok()).unwrap_or(20);
        let mut m = TravelMenu::new();
        m.art_dir = Some(dir.into());
        m.open_hub(req());
        whole_map(&mut m, 3840, 2160);
        m.step(1);
        armed(&mut m);
        assert!(m.confirm());
        let tick = Duration::from_nanos(16_666_667);
        let (start, mut due, mut last) = (Instant::now(), Instant::now() + tick, Instant::now());
        let (mut ticks, mut longest, mut bytes) = (Vec::new(), Duration::ZERO, 0usize);
        while start.elapsed().as_secs() < secs {
            if Instant::now() >= due {
                let now = Instant::now();
                ticks.push((now - last).as_secs_f32() * 1000.0);
                last = now;
                due += tick;
            }
            let t = Instant::now();
            for p in m.poll(3840, 2160, ("", "")) {
                bytes += p.bytes.len();
            }
            longest = longest.max(t.elapsed());
            std::thread::sleep(Duration::from_micros(300));
        }
        let late = ticks.iter().filter(|&&t| t > 25.0).count();
        println!(
            "trip at 4K: {} ticks, 1% low {:.1}, 0.1% low {:.1} fps, {late} late, worst {:.1} ms; longest map step {:.2} ms, {:.1} MB uploaded a second",
            ticks.len(),
            crate::timing::low_fps(ticks.iter().copied(), 0.01),
            crate::timing::low_fps(ticks.iter().copied(), 0.001),
            ticks.iter().copied().fold(0.0, f32::max),
            longest.as_secs_f32() * 1000.0,
            bytes as f32 / 1e6 / secs as f32
        );
        println!("first ticks, ms: {:?}", ticks.iter().skip(60).take(60).map(|t| t.round() as u32).collect::<Vec<_>>());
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
        let t = Instant::now();
        let parts = whole_map(&mut m, w, h);
        println!("whole map: {:?}", t.elapsed());
        let g = m.geom.unwrap();
        for p in parts {
            let [px, py, pw, _] = p.rect;
            for (i, c) in p.bytes.chunks(4).enumerate() {
                let (x, y) = (g.x0 + px + i as u32 % pw, g.y0 + py + i as u32 / pw);
                let o = ((y * w + x) * 4) as usize;
                for k in 0..3 {
                    back[o + k] = (c[k] as u32 + back[o + k] as u32 * (255 - c[3] as u32) / 255).min(255) as u8;
                }
            }
        }
        crate::bugreport::write_png(std::path::Path::new(&out), w, h, &back).unwrap();
    }
}
