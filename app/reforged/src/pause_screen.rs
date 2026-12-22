//! The pause menu drawn on the PC side: a torn parchment page in the style
//! of the PC settings, with the game's own rows (Continue, Memo, Stats,
//! Profile, Salvo List, Options, Restart in arenas, Quit Game).
//!
//! The game side is `sor_machine::pause_screen`: the pause task runs as
//! ever, its list is kept off screen and what it would draw is read here,
//! so every row does what it always did and the screens behind them are
//! the game's.
//!
//! Off (F1 > Advanced > "Pause menu" = Original, display.ini
//! `pause = original`) = the game's menu untouched.

use sor_machine::pause_screen::{self as game, PauseScreenHandle, View};
use sor_machine::Machine;

use crate::settings_menu::{torn_page, BAR, GOLD, INK, RED};
use crate::ui::{rgb, Canvas, Face, Fonts};

// The page, in 1/1080ths of the window height. The game's question box
// ("Are you sure you want to quit the game?") starts at 0.745 of the
// picture: the longest list ends above it.
const TOP: f32 = 128.0;
const WIDTH: f32 = 620.0;
const HEAD: f32 = 128.0;
const FOOT: f32 = 46.0;
const STEP: f32 = 56.0;
const BAR_H: f32 = 48.0;
/// The rows' bars, in from the page's sides (past the Greek-key bands).
const SIDE: f32 = 88.0;
/// How far up the page starts as it slides in.
const SLIDE: f32 = 26.0;
/// Ticks the page stays after the game last drew its list.
const LINGER: u64 = 2;

/// Where the rows are, as shares of a rectangle (for the pointer).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rows {
    /// The first row's middle and the step to the next.
    pub y0: f32,
    pub step: f32,
    /// The bars' left and right ends.
    pub x0: f32,
    pub x1: f32,
}

pub struct PauseScreen {
    handle: PauseScreenHandle,
    fonts: Fonts,
    last_frames: u64,
    seen_tick: u64,
    view: Option<View>,
    painted: Option<(u32, u32, View)>,
}

fn scale(h: u32) -> f32 {
    h as f32 / 1080.0
}

fn page_height(rows: usize) -> f32 {
    HEAD + STEP * rows as f32 + FOOT
}

/// The rows of a `w` x `h` window, as shares of `rect` (x, y, w, h).
fn rows_in(w: u32, h: u32, rect: [f32; 4]) -> Rows {
    let s = scale(h);
    let left = (w as f32 - WIDTH * s) / 2.0;
    let [rx, ry, rw, rh] = rect;
    let (rw, rh) = (rw.max(1.0), rh.max(1.0));
    Rows {
        y0: ((TOP + HEAD + STEP / 2.0) * s - ry) / rh,
        step: STEP * s / rh,
        x0: (left + SIDE * s - rx) / rw,
        x1: (left + (WIDTH - SIDE) * s - rx) / rw,
    }
}

impl PauseScreen {
    pub fn new(m: &mut Machine) -> PauseScreen {
        PauseScreen {
            handle: game::install(m),
            fonts: Fonts::new(),
            last_frames: 0,
            seen_tick: 0,
            view: None,
            painted: None,
        }
    }

    pub fn set_enabled(&mut self, on: bool) {
        game::lock(&self.handle).enabled = on;
    }

    /// After a game frame: what the game's list was.
    pub fn update(&mut self, tick: u64) {
        let s = game::lock(&self.handle);
        if s.frames != self.last_frames {
            self.last_frames = s.frames;
            self.seen_tick = tick;
            self.view = Some(s.view.clone());
        } else if tick.saturating_sub(self.seen_tick) > LINGER {
            self.view = None;
        }
    }

    pub fn shown(&self) -> bool {
        self.view.is_some()
    }

    /// The page's opacity: it fades in as the game slides its list in.
    pub fn alpha(&self) -> f32 {
        1.0 - self.slid()
    }

    /// 1 as the menu opens, 0 once it is in place.
    fn slid(&self) -> f32 {
        self.view.as_ref().map_or(0.0, |v| f32::from(v.slide) / f32::from(game::SLIDE_STEPS))
    }

    /// The rows for the pointer, as shares of `rect` (the menu rectangle
    /// the pointer is measured in), while the page is up.
    pub fn rows(&self, w: u32, h: u32, rect: [f32; 4]) -> Option<Rows> {
        self.shown().then(|| rows_in(w, h, rect))
    }

    /// The page's place in the window.
    pub fn place(&self, w: u32, h: u32) -> (u32, u32) {
        let s = scale(h);
        let x = (w as f32 - WIDTH * s) / 2.0;
        let y = (TOP - SLIDE * self.slid().powi(2)) * s;
        (x.max(0.0) as u32, y.max(0.0) as u32)
    }

    /// The page, when the window, the rows or the lit row changed.
    pub fn paint(&mut self, w: u32, h: u32) -> Option<Canvas> {
        let v = self.view.as_ref()?;
        // Its slide only moves it (`place`) and fades it (`alpha`).
        let key = (w, h, View { slide: 0, ..v.clone() });
        if self.painted.as_ref() == Some(&key) {
            return None;
        }
        let c = paint(&self.fonts, h, v);
        self.painted = Some(key);
        Some(c)
    }
}

fn paint(f: &Fonts, h: u32, v: &View) -> Canvas {
    let s = scale(h);
    let r = |x: f32| x * s;
    let ph = page_height(v.rows.len());
    let mut c = Canvas::new(r(WIDTH).ceil().max(1.0) as u32, r(ph).ceil().max(1.0) as u32);
    torn_page(&mut c, WIDTH, ph, s, 34.0);
    let mid = r(WIDTH / 2.0);
    // Engraved title: a light edge under dark letters, as on the settings.
    c.text_centred(f, Face::Cinzel, r(50.0), mid + 1.2 * s, r(88.0) + 1.2 * s, "PAUSED", [0.86, 0.79, 0.68, 0.45]);
    c.text_centred(f, Face::Cinzel, r(50.0), mid, r(88.0), "PAUSED", rgb(0x31241a, 1.0));
    c.rect(r(SIDE + 40.0), r(107.0), r(WIDTH - 2.0 * (SIDE + 40.0)), r(1.5), [INK[0], INK[1], INK[2], 0.45]);
    c.diamond(mid, r(107.7), r(5.0), [INK[0], INK[1], INK[2], 0.8]);
    for (i, &id) in v.rows.iter().enumerate() {
        let y = HEAD + STEP * i as f32 + (STEP - BAR_H) / 2.0;
        let lit = i == usize::from(v.sel);
        c.rect(r(SIDE), r(y), r(WIDTH - 2.0 * SIDE), r(BAR_H), if lit { RED } else { BAR });
        if lit {
            for x in [SIDE + 20.0, WIDTH - SIDE - 20.0] {
                c.diamond(r(x), r(y + BAR_H / 2.0), r(5.0), INK);
            }
        }
        let name = game::row_name(id).unwrap_or("").to_uppercase();
        c.text_centred(f, Face::Belleza, r(30.0), mid, r(y + 34.0), &name, if lit { INK } else { GOLD });
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARENA: [u8; 8] = [0, 4, 8, 7, 5, 2, 3, 1];

    #[test]
    fn longest_list_stays_above_the_question_box() {
        assert!((TOP + page_height(ARENA.len())) / 1080.0 < 0.74);
    }

    #[test]
    fn pointer_rows_sit_on_the_painted_bars() {
        let rect = [240.0, 0.0, 1440.0, 1080.0];
        let r = rows_in(1920, 1080, rect);
        let y = |i: f32| (r.y0 + r.step * i) * rect[3] + rect[1];
        assert!((y(0.0) - (TOP + HEAD + STEP / 2.0)).abs() < 0.01);
        assert!((y(7.0) - y(6.0) - STEP).abs() < 0.01);
        let x = |v: f32| v * rect[2] + rect[0];
        assert!((x(r.x0) + x(r.x1) - 1920.0).abs() < 0.01);
        assert!((x(r.x1) - x(r.x0) - (WIDTH - 2.0 * SIDE)).abs() < 0.01);
    }

    /// Pictures of the page over a dark or given background:
    /// SOR_PAUSE_SHOTS=DIR [SOR_PAUSE_BACK=PNG].
    #[test]
    fn pause_shots() {
        let Some(dir) = std::env::var_os("SOR_PAUSE_SHOTS").map(std::path::PathBuf::from) else { return };
        std::fs::create_dir_all(&dir).unwrap();
        let f = Fonts::new();
        let story = [0, 4, 8, 7, 5, 2, 1];
        for (name, h, rows, sel) in [("story", 1080, &story[..], 0), ("arena", 1080, &ARENA[..], 4), ("small", 600, &ARENA[..], 7), ("4k", 2160, &story[..], 2)] {
            let t = std::time::Instant::now();
            let c = paint(&f, h, &View { rows: rows.to_vec(), sel, slide: 0 });
            println!("{name}: {}x{} in {:?}", c.w, c.h, t.elapsed());
            let file = std::fs::File::create(dir.join(format!("pause-{name}.png"))).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(file), c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&c.straight()).unwrap();
        }
    }
}
