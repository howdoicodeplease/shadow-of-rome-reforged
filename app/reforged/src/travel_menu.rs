//! The travel menu: the game's area travel map as a 16:9 pop-up list
//! (F1 > Game > Travel map, `sor_machine::travel`).
//!
//! When the game would show its 4:3 map of Rome for a free choice, the
//! area's last picture stays on screen, dimmed, with this card over it:
//! the places the map offers, the one the player just left marked "You
//! are here". Confirm travels; Back, Start (pause) or Esc stays where the
//! player is. The game waits while the card is up, as under the settings
//! menu. Painted on the same software canvas as the PC menus.

use std::time::{Duration, Instant};

use sor_machine::travel::{Answer, Request};

use crate::gamepad::MenuPad;
use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

const INK: Rgba = rgb(0xf3e7cd, 1.0);
const SOFT: Rgba = rgb(0xd8ccb6, 0.92);
const NOTE: Rgba = rgb(0xb49d7e, 1.0);
const GOLD: Rgba = rgb(0xe0b25c, 1.0);
const RULE: Rgba = rgb(0xb49d7e, 0.7);
const SHADOW: Rgba = [0.0, 0.0, 0.0, 0.75];

/// How long the card ignores confirm and back once shown, so a button
/// still down from play does not answer it.
const ARM: Duration = Duration::from_millis(350);
/// Held up / down: first repeat, then every.
const REPEAT_FIRST: Duration = Duration::from_millis(380);
const REPEAT: Duration = Duration::from_millis(120);

pub struct TravelMenu {
    fonts: Fonts,
    req: Option<Request>,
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
    answer: Option<Answer>,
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

    pub fn active(&self) -> bool {
        self.req.is_some()
    }

    pub fn open(&mut self, req: Request) {
        let names: Vec<&str> = req.places.iter().map(|p| p.name.as_str()).collect();
        println!("reforged: travel menu: {}", names.join(", "));
        self.cursor = req.cursor.min(req.places.len().saturating_sub(1));
        self.req = Some(req);
        self.opened = Instant::now();
        self.dirty = true;
        self.pad_held = true;
        self.pad_dir = 0;
        self.pad_next = None;
        self.answer = None;
    }

    /// The player's answer, once given (the card is closed by then).
    pub fn take_answer(&mut self) -> Option<Answer> {
        self.answer.take()
    }

    fn armed(&self) -> bool {
        self.opened.elapsed() >= ARM
    }

    /// Moves the cursor (wraps round, like the map's).
    pub fn step(&mut self, by: i32) {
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
        println!("reforged: travel menu: {what}");
        self.answer = Some(a);
        self.req = None;
        self.dirty = true;
    }

    /// Confirm: travel to the place under the cursor (the place being left
    /// counts as staying).
    pub fn confirm(&mut self) -> bool {
        if !self.armed() || self.req.is_none() {
            return false;
        }
        let here = self.req.as_ref().and_then(Request::stay) == Some(self.cursor);
        self.close(if here { Answer::Stay } else { Answer::Go(self.cursor) });
        true
    }

    /// Back / Start / Esc: stay where the player is.
    pub fn back(&mut self) -> bool {
        if !self.armed() || self.req.is_none() {
            return false;
        }
        self.close(Answer::Stay);
        true
    }

    /// One frame of controller input. Returns true when the card closed.
    pub fn pad(&mut self, mp: &MenuPad, modern: bool) -> bool {
        let (ok, back) = pad_buttons(mp, modern);
        let fresh = !self.pad_held;
        self.pad_held = ok || back;
        let dir = if mp.up { -1 } else if mp.down { 1 } else { 0 };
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
        self.dirty || self.painted != Some((w, h))
    }

    /// Paints the card for a `w` x `h` window: the canvas and its top-left
    /// corner. The card is 16:9, at most 62% of the window's height.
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
        let (travel, stay) = hints;
        c.text(f, Face::Belleza, fs, cw * 0.07, ch * 0.93, stay, NOTE);
        c.text_right(f, Face::Belleza, fs, cw * 0.93, ch * 0.93, travel, NOTE);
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
        assert_eq!(m.take_answer(), Some(Answer::Go(1)));
        assert!(!m.active());
        m.open(req());
        armed(&mut m);
        m.step(2);
        assert!(m.back());
        assert_eq!(m.take_answer(), Some(Answer::Stay));
        // Confirming the place being left is staying too.
        m.open(req());
        armed(&mut m);
        assert!(m.confirm());
        assert_eq!(m.take_answer(), Some(Answer::Stay));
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
        assert_eq!(m.take_answer(), Some(Answer::Stay));
    }

    #[test]
    fn card_is_16_9_and_fits() {
        let mut m = TravelMenu::new();
        m.open(req());
        for (w, h) in [(1280, 720), (3440, 1440), (1280, 1024), (800, 450)] {
            let (c, x, y) = m.paint(w, h, ("Enter: travel", "Esc: stay here")).expect("painted");
            assert!((c.w as f32 / c.h as f32 - 16.0 / 9.0).abs() < 0.02);
            assert!(x + c.w <= w && y + c.h <= h, "{w}x{h}");
        }
    }

    /// `SOR_TRAVEL_SHOT=out.png [SOR_TRAVEL_BACKDROP=frame.png]`: the
    /// card over a dimmed picture at 1920x1080, as the game shows it.
    #[test]
    #[ignore]
    fn shot() {
        let Ok(out) = std::env::var("SOR_TRAVEL_SHOT") else { return };
        let (w, h) = (1920u32, 1080u32);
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
        m.open(req());
        m.step(1);
        let (c, x0, y0) = m.paint(w, h, ("Cross: travel", "Circle / Start: stay here")).unwrap();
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
