//! The difficulty select with the PC levels: Story, Easy, Normal, Hard,
//! Extreme (both shown from the start), Nightmare, Insane, Shadow of Rome
//! and Custom.
//!
//! The game's own select still runs underneath (`classTITLE_TASK`, mRno2
//! 5): this draws the list instead of the game (`sor_machine::difficulty`
//! answers the game's draw of it) and keeps the game's cursor on the base
//! level of the line lit here, so the game's own confirm, cancel, sounds
//! and fades are used. Up / Down (d-pad, stick, arrows) move the line;
//! the mouse points and clicks. The levels and their hooks are in
//! `sor_machine::difficulty`; the Custom values and the on / off switch
//! are in `difficulty.ini`, edited in PC Settings > General.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sor_machine::difficulty::{self as d, Handle, Level, Tuning};
use sor_machine::Machine;

use crate::input::btn;
use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

/// `difficulty.ini` beside `display.ini`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffSettings {
    /// Offer the PC levels.
    pub extra: bool,
    pub custom: Tuning,
    path: PathBuf,
}

impl DiffSettings {
    pub fn load(dir: &Path) -> DiffSettings {
        let path = dir.join("difficulty.ini");
        let (custom, extra) = std::fs::read_to_string(&path).map(|t| Tuning::parse_ini(&t)).unwrap_or((Tuning::default(), true));
        DiffSettings { extra, custom, path }
    }

    pub fn save(&self) {
        if let Err(e) = std::fs::write(&self.path, self.custom.to_ini(self.extra)) {
            eprintln!("reforged: could not save {}: {e}", self.path.display());
        }
    }
}

// Where the list sits, as shares of the game's menu picture. The
// game's own list starts at line 175.5 of 224 under its heading; with up
// to nine lines it is moved up into the space below the logo.
const TOP: f32 = 0.535;
const HEAD_Y: f32 = 0.585;
const LIST_Y: f32 = 0.632;
/// Line step: 0.037 up to eight lines, tighter for nine so the note
/// under the list stays on the picture.
const STEP: f32 = 0.037;
fn step(lines: usize) -> f32 {
    if lines > 8 { 0.0335 } else { STEP }
}
const X0: f32 = 0.30;
const X1: f32 = 0.70;

const LIT: Rgba = rgb(0xf6f1e7, 1.0);
const DIM: Rgba = rgb(0xd6ccbb, 0.82);
const SHADOW: Rgba = [0.0, 0.0, 0.0, 0.55];
const NOTE: Rgba = rgb(0xe9dcc2, 0.92);

pub struct DiffMenu {
    pub handle: Handle,
    fonts: Fonts,
    /// The list is up (the game's select is open and the PC levels are on).
    pub active: bool,
    list: Vec<Level>,
    cursor: usize,
    /// Up / Down held last tick and the time of the next repeat.
    held: u16,
    next: Option<Instant>,
    /// Ticks left holding Cross for a click.
    confirm: u8,
    /// Needs a repaint (and the size painted last).
    dirty: bool,
    painted: Option<(u32, u32, [i32; 4])>,
}

impl DiffMenu {
    pub fn new(s: &DiffSettings) -> DiffMenu {
        let handle: Handle = Default::default();
        {
            let mut h = handle.lock().unwrap_or_else(|e| e.into_inner());
            h.extra_levels = s.extra;
            h.custom = s.custom;
        }
        DiffMenu {
            handle,
            fonts: Fonts::new(),
            active: false,
            list: Vec::new(),
            cursor: 0,
            held: 0,
            next: None,
            confirm: 0,
            dirty: true,
            painted: None,
        }
    }

    /// The settings changed in the PC menu: hands them to the hooks, and
    /// when the game in progress is Custom, gives it the new values.
    pub fn apply(&mut self, s: &DiffSettings, m: Option<&mut Machine>) {
        {
            let mut h = self.handle.lock().unwrap_or_else(|e| e.into_inner());
            h.extra_levels = s.extra;
            h.custom = s.custom;
        }
        if let Some(m) = m {
            if let Some(a) = d::read_active(m).filter(|a| a.level == Level::Custom) {
                // The base can only change at the start of a game.
                let t = Tuning { base: a.tuning.base, ..s.custom };
                d::write_active(m, Some(d::Active { level: Level::Custom, tuning: t }));
                println!("reforged: Custom difficulty updated in the game in progress");
            }
        }
        self.dirty = true;
    }

    /// Before a tick: steps the lit line with Up / Down (or the pointer)
    /// and tells the hooks which level it is. Returns buttons to add.
    pub fn before_frame(&mut self, pad: &sor_platform::pad::PadInput, pointer: Option<(f32, f32)>, moved: bool, clicked: bool) -> u16 {
        let mut add = 0;
        if self.confirm > 0 {
            self.confirm -= 1;
            add |= btn::CROSS;
        }
        let (menu, extra, chosen) = {
            let mut h = self.handle.lock().unwrap_or_else(|e| e.into_inner());
            (h.menu.clone(), h.extra_levels, h.chosen.take())
        };
        if let Some(l) = chosen {
            println!("reforged: difficulty {} chosen", l.name());
        }
        let was = self.active;
        self.active = extra && menu.is_some();
        if !self.active {
            if was {
                self.dirty = true;
                self.handle.lock().unwrap_or_else(|e| e.into_inner()).highlight = None;
            }
            self.held = 0;
            return add;
        }
        let list = d::offered(menu.as_deref().unwrap_or(&[]), true);
        if list != self.list || !was {
            // Opening: start on the line the game's cursor starts on
            // (Normal), or keep the level lit before.
            let keep = self.list.get(self.cursor).copied().filter(|_| was);
            self.cursor = keep.and_then(|k| list.iter().position(|&l| l == k)).or_else(|| list.iter().position(|&l| l == Level::Normal)).unwrap_or(0);
            self.list = list;
            self.dirty = true;
        }
        // Up / Down: d-pad or left stick, with repeat.
        let ly = pad.sticks[3] as i32 - 128;
        let mut dir_bits = pad.buttons & (btn::UP | btn::DOWN);
        if ly < -64 {
            dir_bits |= btn::UP;
        } else if ly > 64 {
            dir_bits |= btn::DOWN;
        }
        let now = Instant::now();
        let step = if dir_bits == 0 {
            self.next = None;
            0
        } else if dir_bits != self.held {
            self.next = Some(now + Duration::from_millis(380));
            if dir_bits & btn::UP != 0 { -1 } else { 1 }
        } else if self.next.is_some_and(|t| now >= t) {
            self.next = Some(now + Duration::from_millis(110));
            if dir_bits & btn::UP != 0 { -1 } else { 1 }
        } else {
            0
        };
        self.held = dir_bits;
        if step != 0 {
            let n = self.list.len() as i32;
            self.cursor = ((self.cursor as i32 + step).rem_euclid(n.max(1))) as usize;
            self.dirty = true;
        }
        // The pointer.
        if let Some(i) = pointer.and_then(|p| self.hit(p)) {
            if (moved || clicked) && i != self.cursor {
                self.cursor = i;
                self.dirty = true;
            }
            if clicked {
                self.confirm = 2;
                add |= btn::CROSS;
            }
        }
        let lit = self.list.get(self.cursor).copied();
        self.handle.lock().unwrap_or_else(|e| e.into_inner()).highlight = lit;
        add
    }

    /// The line under `p` (a point in the game's menu picture, 0..1).
    fn hit(&self, p: (f32, f32)) -> Option<usize> {
        if p.0 < X0 || p.0 > X1 {
            return None;
        }
        let st = step(self.list.len());
        let i = ((p.1 - LIST_Y) / st).round() as i32;
        (0..self.list.len() as i32).contains(&i).then_some(i as usize).filter(|&i| (p.1 - (LIST_Y + i as f32 * st)).abs() <= st * 0.55)
    }

    /// A new canvas when the list changed, placed over `pic` (the game's
    /// 4:3 menu area in window pixels): (canvas, x, y). `None`: unchanged.
    pub fn paint(&mut self, w: u32, h: u32, pic: [f32; 4]) -> Option<(Canvas, u32, u32)> {
        let key = (w, h, pic.map(|v| v as i32));
        if !self.dirty && self.painted == Some(key) {
            return None;
        }
        self.dirty = false;
        self.painted = Some(key);
        let [px, py, pw, ph] = pic;
        let x0 = px.max(0.0);
        let y0 = (py + ph * TOP).max(0.0);
        let cw = pw.max(1.0).ceil() as u32;
        let ch = (ph * (1.0 - TOP)).max(1.0).ceil() as u32;
        let mut c = Canvas::new(cw, ch);
        if !self.active {
            return Some((c, x0 as u32, y0 as u32));
        }
        let f = &self.fonts;
        let y = |share: f32| ph * (share - TOP);
        let cx = pw / 2.0;
        // A soft dark band behind the words, as the game's parchment
        // darkens there.
        let band = |c: &mut Canvas, yy: f32, hh: f32, a: f32| {
            c.rect_with(cw as f32 * 0.18, yy, cw as f32 * 0.64, hh, |x, _| {
                let t = ((x - cw as f32 * 0.5) / (cw as f32 * 0.32)).abs().min(1.0);
                [0.08, 0.05, 0.03, a * (1.0 - t * t)]
            });
        };
        let st = step(self.list.len());
        band(&mut c, y(HEAD_Y) - ph * 0.045, ph * (st * self.list.len() as f32 + LIST_Y - HEAD_Y + 0.085), 0.6);
        let shadowed = |c: &mut Canvas, face: Face, size: f32, yy: f32, t: &str, col: Rgba| {
            let o = (size * 0.06).max(1.0);
            c.text_centred(f, face, size, cx + o, yy + o, t, SHADOW);
            c.text_centred(f, face, size, cx, yy, t, col);
        };
        shadowed(&mut c, Face::Cinzel, ph * 0.042, y(HEAD_Y), "Select a Difficulty Level:", LIT);
        for (i, l) in self.list.iter().enumerate() {
            let lit = i == self.cursor;
            let yy = y(LIST_Y + st * i as f32) + ph * 0.013;
            let size = ph * if lit { 0.036 } else { 0.032 };
            if lit {
                // A thin rule each side of the lit word.
                let tw = Canvas::measure(f, Face::Cinzel, size, l.name());
                let ry = yy - size * 0.33;
                for s in [-1.0f32, 1.0] {
                    let a = cx + s * (tw / 2.0 + ph * 0.018);
                    let b = a + s * ph * 0.05;
                    c.line((a.min(b), ry), (a.max(b), ry), (ph * 0.0025).max(1.0), [LIT[0], LIT[1], LIT[2], 0.7]);
                }
            }
            shadowed(&mut c, Face::Cinzel, size, yy, l.name(), if lit { LIT } else { DIM });
        }
        if let Some(l) = self.list.get(self.cursor) {
            let yy = y(LIST_Y + st * self.list.len() as f32) + ph * 0.012;
            shadowed(&mut c, Face::Belleza, ph * 0.026, yy, l.blurb(), NOTE);
        }
        Some((c, x0 as u32, y0 as u32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(ids: &[u8]) -> DiffMenu {
        let s = DiffSettings { extra: true, custom: Tuning::default(), path: PathBuf::new() };
        let m = DiffMenu::new(&s);
        m.handle.lock().unwrap().menu = Some(ids.to_vec());
        m
    }

    #[test]
    fn steps_and_hits_lines() {
        let mut m = menu(&[d::NORMAL, d::HARD]);
        let pad = sor_platform::pad::PadInput { sticks: [0x80; 4], ..Default::default() };
        m.before_frame(&pad, None, false, false);
        assert!(m.active);
        assert_eq!(m.list.len(), 9);
        assert_eq!(m.list[m.cursor], Level::Normal);
        assert_eq!(m.handle.lock().unwrap().highlight, Some(Level::Normal));
        let down = sor_platform::pad::PadInput { buttons: btn::DOWN, sticks: [0x80; 4], ..Default::default() };
        m.before_frame(&down, None, false, false);
        assert_eq!(m.handle.lock().unwrap().highlight, Some(Level::Hard));
        // Held: no step until the repeat delay.
        m.before_frame(&down, None, false, false);
        assert_eq!(m.handle.lock().unwrap().highlight, Some(Level::Hard));
        // The pointer on the last line, clicked: lit and Cross pressed.
        let p = (0.5, LIST_Y + step(9) * 8.0);
        let b = m.before_frame(&pad, Some(p), true, true);
        assert_eq!(m.handle.lock().unwrap().highlight, Some(Level::Custom));
        assert_eq!(b & btn::CROSS, btn::CROSS);
        // Off: the game's own select, untouched.
        m.handle.lock().unwrap().extra_levels = false;
        m.before_frame(&pad, None, false, false);
        assert!(!m.active);
        assert_eq!(m.handle.lock().unwrap().highlight, None);
    }

    /// Writes the list over a captured title frame: `PREVIEW_BG=bg.png
    /// cargo test -p reforged preview -- --ignored` (raw RGBA beside it).
    #[test]
    #[ignore]
    fn preview() {
        let mut m = menu(&[d::NORMAL, d::HARD, d::EXTREME]);
        let pad = sor_platform::pad::PadInput { sticks: [0x80; 4], ..Default::default() };
        m.before_frame(&pad, None, false, false);
        for (i, l) in m.list.clone().iter().enumerate() {
            m.cursor = i;
            m.dirty = true;
            let (c, x, y) = m.paint(1920, 1080, [240.0, 0.0, 1440.0, 1080.0]).unwrap();
            let out = format!("/tmp/diff-{}-{}x{}+{}+{}.rgba", l.name(), c.w, c.h, x, y);
            std::fs::write(out, c.straight()).unwrap();
        }
    }
}
