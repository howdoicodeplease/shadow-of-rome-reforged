//! The title screen drawn on the PC side, 16:9: the title picture without
//! its logo (the logo-free backdrop in the widescreen pictures mod), a
//! sharp drawn "Shadow of Rome" with bevelled metal letters, and the menu,
//! Press Start and difficulty lines in the PC fonts, spaced so they never
//! overlap (the Co-op line included).
//!
//! The game side is `sor_machine::title_screen`: the title task runs as
//! ever, its sprites are kept off screen and what it would draw is read
//! here (screen, lines, cursor, Press Start pulse, the screen fade). The
//! game's own picture under the title is then black, so this covers the
//! whole window from the title's first frame: no 4:3 frame shows first.
//!
//! Off (F1 > Display > "Title screen" = Original, display.ini
//! `title = original`) = the game's title untouched.

use std::path::{Path, PathBuf};

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use sor_machine::title_screen::{self as game, TitleScreenHandle, View};
use sor_machine::Machine;

use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

/// The backdrop, under the mods folder.
pub const BACKDROP: &str = "widescreen-pictures/title/backdrop.png";

const LIT: Rgba = rgb(0xfbf6ea, 1.0);
const DIM: Rgba = rgb(0xd9ccb4, 0.82);
const GOLD: Rgba = rgb(0xe8c873, 1.0);
const SHADOW: Rgba = [0.0, 0.0, 0.0, 0.7];

/// Menu rows as shares of the window height: first row's middle and the
/// step (shrinks for long lists so the last row stays on the picture).
pub const MENU_Y: f32 = 0.655;
const MENU_STEP: f32 = 0.052;
const MENU_SPAN: f32 = 0.26;
/// Difficulty select: heading, then rows.
const DIFF_HEAD_Y: f32 = 0.635;
pub const DIFF_Y: f32 = 0.705;
pub const DIFF_STEP: f32 = 0.05;
/// Press Start, and the copyright line under it.
const PRESS_Y: f32 = 0.72;
const COPY_Y: f32 = 0.962;
/// The lower canvas (menu, difficulty, copyright): this share of the
/// window from the top down, middle share of the width.
const LOW_TOP: f32 = 0.58;
const LOW_W: f32 = 0.7;

pub fn menu_step(n: usize) -> f32 {
    if n <= 1 {
        MENU_STEP
    } else {
        MENU_STEP.min(MENU_SPAN / (n - 1) as f32)
    }
}

/// The words for line `i` of a title menu: the game's ids, with the
/// lines the PC adds after them (second New Game ids) as "Co-op" /
/// "Cheats" (`sor_machine::coop_title`).
fn menu_words(menu: &[u8], i: usize) -> &'static str {
    let mask = sor_machine::coop_title::EXTRA_WORDS.load(std::sync::atomic::Ordering::Relaxed);
    menu_words_with(menu, i, mask)
}

fn menu_words_with(menu: &[u8], i: usize, mask: u8) -> &'static str {
    if let Some(w) = sor_machine::coop_title::extra_word(menu, i, mask) {
        // The co-op line reads "More Modes" while solo modes are offered.
        return if w == "Co-op" { crate::coop_menu::title_word() } else { w };
    }
    game::menu_name(menu[i]).unwrap_or("")
}

fn difficulty_name(id: u8) -> &'static str {
    match id {
        0 => "Normal",
        1 => "Hard",
        2 => "Extreme",
        3 => "Easy",
        _ => "",
    }
}

/// What the PC draws this frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Show {
    None,
    Press,
    Menu { menu: Vec<u8>, sel: u8 },
    /// The difficulty select; `pc_list`: the PC difficulty list draws the
    /// rows (only the backdrop and logo here).
    Difficulty { names: Vec<u8>, sel: u8, pc_list: bool },
}

pub struct TitleScreen {
    handle: TitleScreenHandle,
    enabled: bool,
    fonts: Fonts,
    backdrop: Option<(Vec<u8>, u32, u32)>,
    backdrop_path: PathBuf,
    /// Game frames counted by the hook, and the tick they last moved.
    last_frames: u64,
    seen_tick: u64,
    pub show: Show,
    pub fade: f32,
    pub pulse: f32,
    /// Press Start's words (the PC prompt, "Press Enter" and the like).
    pub press_words: String,
    painted_back: Option<(u32, u32)>,
    painted_low: Option<(u32, u32, String)>,
    painted_press: Option<(u32, u32, String)>,
    /// The game's Press Start is up (PC or original title).
    pub press_up: bool,
    last_any: u64,
    any_tick: u64,
}

impl TitleScreen {
    pub fn new(m: &mut Machine, enabled: bool) -> TitleScreen {
        let handle = game::install(m);
        game::lock(&handle).enabled = enabled;
        let backdrop_path = crate::char_import::mods_path(BACKDROP);
        let backdrop = read_png(&backdrop_path);
        if backdrop.is_none() {
            eprintln!("reforged: title screen: no backdrop picture at {}", backdrop_path.display());
        }
        TitleScreen {
            handle,
            enabled,
            fonts: Fonts::new(),
            backdrop,
            backdrop_path,
            last_frames: 0,
            seen_tick: 0,
            show: Show::None,
            fade: 0.0,
            pulse: 1.0,
            press_words: "Press Start".into(),
            painted_back: None,
            painted_low: None,
            painted_press: None,
            press_up: false,
            last_any: 0,
            any_tick: 0,
        }
    }

    pub fn set_enabled(&mut self, on: bool) {
        self.enabled = on;
    }

    /// Each game frame, before it runs: `hold` keeps the game's own title
    /// (a message window is up over it). After the frame call `update`.
    pub fn before_frame(&mut self, hold: bool) {
        game::lock(&self.handle).enabled = self.enabled && !hold;
    }

    /// After a game frame: what the title drew. `pc_difficulty`: the PC
    /// difficulty list is up.
    pub fn update(&mut self, tick: u64, pc_difficulty: bool) {
        let (view, frames, fade, on, any) = {
            let s = game::lock(&self.handle);
            (s.view.clone(), s.frames, s.fade, s.enabled, (s.any_kind, s.any_frames))
        };
        if any.1 != self.last_any {
            self.last_any = any.1;
            self.any_tick = tick;
        }
        self.press_up = any.0 == 1 && tick.saturating_sub(self.any_tick) <= 2;
        if frames != self.last_frames {
            self.last_frames = frames;
            self.seen_tick = tick;
        }
        let live = on && tick.saturating_sub(self.seen_tick) <= 2;
        self.fade = fade;
        self.show = match view {
            Some(v) if live => show_of(&v, pc_difficulty),
            _ => Show::None,
        };
        if let Some(v) = game::lock(&self.handle).view.as_ref() {
            self.pulse = v.pulse as f32 / 128.0;
        }
        if self.show != Show::None && self.backdrop.is_none() {
            // Installed while the game runs: look again (cheap, rare).
            if self.painted_back.is_none() {
                self.backdrop = read_png(&self.backdrop_path);
            }
        }
    }

    pub fn shown(&self) -> bool {
        self.show != Show::None
    }

    /// Pointer rows for the menus' mouse: (first row's middle, step) as
    /// shares of the window height, for the list on screen.
    pub fn rows(&self) -> Option<(f32, f32)> {
        match &self.show {
            Show::Menu { menu, .. } => Some((MENU_Y, menu_step(menu.len()))),
            Show::Difficulty { pc_list: false, .. } => Some((DIFF_Y, DIFF_STEP)),
            _ => None,
        }
    }

    /// The whole-window backdrop and logo, when the window size changed.
    pub fn paint_back(&mut self, w: u32, h: u32) -> Option<Canvas> {
        if self.painted_back == Some((w, h)) {
            return None;
        }
        self.painted_back = Some((w, h));
        Some(paint_back(&self.fonts, self.backdrop.as_ref(), w, h))
    }

    /// The lower canvas (menu rows, difficulty rows or the copyright line)
    /// and its window position, when it changed.
    pub fn paint_low(&mut self, w: u32, h: u32) -> Option<(Canvas, u32, u32)> {
        let words = sor_machine::coop_title::EXTRA_WORDS.load(std::sync::atomic::Ordering::Relaxed);
        let key = (w, h, format!("{:?} {words}", self.show));
        if self.painted_low.as_ref() == Some(&key) {
            return None;
        }
        self.painted_low = Some(key);
        Some(paint_low(&self.fonts, &self.show, w, h))
    }

    /// The Press Start line (shown with the game's pulse as its opacity).
    pub fn paint_press(&mut self, w: u32, h: u32) -> Option<(Canvas, u32, u32)> {
        let key = (w, h, self.press_words.clone());
        if self.painted_press.as_ref() == Some(&key) {
            return None;
        }
        self.painted_press = Some(key);
        Some(paint_press(&self.fonts, &self.press_words, w, h))
    }

    /// Opacity of the whole title (the game's fade to black).
    pub fn alpha(&self) -> f32 {
        (1.0 - self.fade).clamp(0.0, 1.0)
    }
}

fn show_of(v: &View, pc_difficulty: bool) -> Show {
    if !v.host {
        return Show::None;
    }
    match v.kind {
        1 => Show::Press,
        2 if !v.game_lines => Show::Menu { menu: v.menu.clone(), sel: v.sel },
        3 => Show::Difficulty { names: v.menu.clone(), sel: v.sel, pc_list: pc_difficulty },
        _ => Show::None,
    }
}

fn read_png(p: &Path) -> Option<(Vec<u8>, u32, u32)> {
    let f = std::fs::File::open(p).ok()?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(f));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width, info.height);
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => buf[..(w * h * 4) as usize].to_vec(),
        png::ColorType::Rgb => buf[..(w * h * 3) as usize].chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        _ => return None,
    };
    Some((rgba, w, h))
}

/// The backdrop's rectangle: 16:9, covering the window (cropped, never
/// stretched).
fn picture_rect(w: f32, h: f32) -> [f32; 4] {
    let a = 16.0 / 9.0;
    if w / h > a {
        let ph = w / a;
        [0.0, (h - ph) / 2.0, w, ph]
    } else {
        let pw = h * a;
        [(w - pw) / 2.0, 0.0, pw, h]
    }
}

fn paint_back(fonts: &Fonts, back: Option<&(Vec<u8>, u32, u32)>, w: u32, h: u32) -> Canvas {
    let mut c = Canvas::new(w, h);
    let (wf, hf) = (w as f32, h as f32);
    let r = picture_rect(wf, hf);
    match back {
        Some((px, iw, ih)) => {
            let (iw, ih) = (*iw as usize, *ih as usize);
            let at = |x: usize, y: usize, k: usize| px[(y * iw + x) * 4 + k] as f32 / 255.0;
            c.rect_with(0.0, 0.0, wf, hf, |u, v| {
                // Window pixel -> picture share -> bilinear sample.
                let sx = ((u * wf - r[0]) / r[2] * iw as f32 - 0.5).clamp(0.0, iw as f32 - 1.0);
                let sy = ((v * hf - r[1]) / r[3] * ih as f32 - 0.5).clamp(0.0, ih as f32 - 1.0);
                let (x0, y0) = (sx as usize, sy as usize);
                let (x1, y1) = ((x0 + 1).min(iw - 1), (y0 + 1).min(ih - 1));
                let (fx, fy) = (sx - x0 as f32, sy - y0 as f32);
                let mut o = [0.0, 0.0, 0.0, 1.0];
                for (k, ok) in o.iter_mut().enumerate().take(3) {
                    let a = at(x0, y0, k) * (1.0 - fx) + at(x1, y0, k) * fx;
                    let b = at(x0, y1, k) * (1.0 - fx) + at(x1, y1, k) * fx;
                    *ok = a * (1.0 - fy) + b * fy;
                }
                o
            });
        }
        None => {
            // No picture installed: a dark parchment glow.
            c.rect_with(0.0, 0.0, wf, hf, |u, v| {
                let d = ((u - 0.5) * (u - 0.5) * 1.6 + (v - 0.45) * (v - 0.45) * 2.4).sqrt();
                let k = (1.0 - d * 1.4).clamp(0.0, 1.0);
                [0.05 + 0.25 * k, 0.04 + 0.19 * k, 0.03 + 0.12 * k, 1.0]
            });
        }
    }
    // The logo sits in the 16:9 rectangle inside the window, so it keeps
    // its size and stays whole on ultrawide screens.
    let a = 16.0 / 9.0;
    let inner = if wf / hf > a { [(wf - hf * a) / 2.0, 0.0, hf * a, hf] } else { [0.0, (hf - wf / a) / 2.0, wf, wf / a] };
    logo(&mut c, &fonts.cinzel, inner);
    c
}

/// A coverage buffer the size of the logo's box.
struct Mask {
    x0: i32,
    y0: i32,
    w: usize,
    h: usize,
    v: Vec<f32>,
}

impl Mask {
    fn add(&mut self, x: i32, y: i32, a: f32) {
        let (lx, ly) = (x - self.x0, y - self.y0);
        if lx < 0 || ly < 0 || lx as usize >= self.w || ly as usize >= self.h {
            return;
        }
        let p = &mut self.v[ly as usize * self.w + lx as usize];
        *p = (*p + a).min(1.0);
    }

    fn get(&self, x: i32, y: i32) -> f32 {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h {
            return 0.0;
        }
        self.v[y as usize * self.w + x as usize]
    }

    /// `text` with letters `track` pixels apart, baseline at `y`.
    fn text(&mut self, font: &FontRef<'static>, size: f32, x: f32, y: f32, text: &str, track: f32) {
        let sf = font.as_scaled(PxScale::from(size));
        let mut pen = x;
        for ch in text.chars() {
            let id = sf.glyph_id(ch);
            let g = id.with_scale_and_position(PxScale::from(size), ab_glyph::point(pen, y));
            if let Some(o) = font.outline_glyph(g) {
                let b = o.px_bounds();
                o.draw(|gx, gy, cov| self.add(b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32, cov));
            }
            pen += sf.h_advance(id) + track;
        }
    }

    /// Anti-aliased filled convex shape given by a signed distance.
    fn shape(&mut self, bx: [f32; 4], d: impl Fn(f32, f32) -> f32) {
        for y in bx[1].floor() as i32..=bx[3].ceil() as i32 {
            for x in bx[0].floor() as i32..=bx[2].ceil() as i32 {
                let a = (0.5 - d(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
                if a > 0.0 {
                    self.add(x, y, a);
                }
            }
        }
    }
}

fn text_width(font: &FontRef<'static>, size: f32, text: &str, track: f32) -> f32 {
    let sf = font.as_scaled(PxScale::from(size));
    let n = text.chars().count() as f32;
    text.chars().map(|c| sf.h_advance(sf.glyph_id(c))).sum::<f32>() + track * (n - 1.0).max(0.0)
}

/// Height of a capital at `size` (Cinzel's H).
fn cap_height(font: &FontRef<'static>, size: f32) -> f32 {
    let g = font.glyph_id('H').with_scale_and_position(PxScale::from(size), ab_glyph::point(0.0, 0.0));
    font.outline_glyph(g).map_or(size * 0.7, |o| -o.px_bounds().min.y)
}

/// Box blur along both axes, radius `r`, in place.
fn blur(v: &mut [f32], w: usize, h: usize, r: usize) {
    if r == 0 {
        return;
    }
    let mut tmp = vec![0.0f32; v.len()];
    let k = 1.0 / (2 * r + 1) as f32;
    for y in 0..h {
        let row = &v[y * w..(y + 1) * w];
        let mut s: f32 = (0..=r).map(|i| row[i.min(w - 1)]).sum::<f32>() + row[0] * r as f32;
        for x in 0..w {
            tmp[y * w + x] = s * k;
            let add = row[(x + r + 1).min(w - 1)];
            let sub = row[x.saturating_sub(r)];
            s += add - sub;
        }
    }
    for x in 0..w {
        let mut s: f32 = (0..=r).map(|i| tmp[i.min(h - 1) * w + x]).sum::<f32>() + tmp[x] * r as f32;
        for y in 0..h {
            v[y * w + x] = s * k;
            let add = tmp[(y + r + 1).min(h - 1) * w + x];
            let sub = tmp[y.saturating_sub(r) * w + x];
            s += add - sub;
        }
    }
}

/// "Shadow of Rome" in bevelled metal over picture rectangle `r`, where
/// the game's picture had its logo: two rules with diamonds, SHADOW, a
/// small OF beside ROME, and the trademark sign.
fn logo(c: &mut Canvas, font: &FontRef<'static>, r: [f32; 4]) {
    let [rx, ry, rw, rh] = r;
    let px = |u: f32| rx + u * rw;
    let py = |v: f32| ry + v * rh;
    // Measured on the game's picture (682 x 448, as 16:9).
    let cap = 0.108 * rh;
    let size = cap / (cap_height(font, 100.0) / 100.0);
    let shadow_w = 0.43 * rw;
    let base_track = 0.0;
    let w0 = text_width(font, size, "SHADOW", base_track);
    let track = ((shadow_w - w0) / 5.0).max(0.0);
    let size_small = size * 0.62;
    let rome_track = track * 0.9;
    let rome_w = text_width(font, size, "ROME", rome_track);
    let of_w = text_width(font, size_small, "OF", track * 0.3);
    let gap = cap * 0.16;
    let line2 = rome_w + of_w + gap;

    let margin = cap * 0.5;
    let bx = [px(0.27) - margin, py(0.17) - margin, px(0.73) + margin, py(0.6) + margin];
    let (mw, mh) = ((bx[2] - bx[0]).ceil().max(1.0) as usize, (bx[3] - bx[1]).ceil().max(1.0) as usize);
    let mut m = Mask { x0: bx[0].floor() as i32, y0: bx[1].floor() as i32, w: mw, h: mh, v: vec![0.0; mw * mh] };
    let cx = px(0.5);
    let shadow_base = py(0.358);
    let rome_base = py(0.488);
    m.text(font, size, cx - shadow_w.max(w0) / 2.0, shadow_base, "SHADOW", track);
    let l2 = cx - line2 / 2.0 + of_w * 0.1;
    m.text(font, size_small, l2, rome_base, "OF", track * 0.3);
    m.text(font, size, l2 + of_w + gap, rome_base, "ROME", rome_track);
    // Rules with a hollow diamond in the middle.
    let t = (0.0055 * rh).max(1.5);
    let dr = 0.022 * rh;
    let rule = |m: &mut Mask, y: f32, x0: f32, x1: f32| {
        let hw = t / 2.0;
        m.shape([x0, y - hw - 1.0, x1, y + hw + 1.0], |x, yy| {
            let dx = (x0 - x).max(x - x1).max(0.0);
            let dy = (yy - y).abs() - hw;
            if dx > 0.0 {
                (dx * dx + dy.max(0.0).powi(2)).sqrt()
            } else {
                dy
            }
        });
        // Diamond ring: |x|+|y| between dr-t*1.2 and dr.
        m.shape([cx - dr - 1.0, y - dr - 1.0, cx + dr + 1.0, y + dr + 1.0], |x, yy| {
            let d = ((x - cx).abs() + (yy - y).abs()) * std::f32::consts::FRAC_1_SQRT_2;
            let o = dr * std::f32::consts::FRAC_1_SQRT_2;
            (d - o).max(o - t * 1.3 - d)
        });
    };
    rule(&mut m, py(0.200), px(0.288), px(0.712));
    rule(&mut m, py(0.532), px(0.328), px(0.672));
    // The diamonds cover the rule inside them: clear it there again.
    for &y in &[py(0.200), py(0.532)] {
        let inner = dr * std::f32::consts::FRAC_1_SQRT_2 - t * 1.3;
        for yy in (y - dr) as i32..=(y + dr) as i32 {
            for xx in (cx - dr) as i32..=(cx + dr) as i32 {
                let d = ((xx as f32 + 0.5 - cx).abs() + (yy as f32 + 0.5 - y).abs()) * std::f32::consts::FRAC_1_SQRT_2;
                if d < inner - 0.5 {
                    let (lx, ly) = (xx - m.x0, yy - m.y0);
                    if lx >= 0 && ly >= 0 && (lx as usize) < m.w && (ly as usize) < m.h {
                        m.v[ly as usize * m.w + lx as usize] = 0.0;
                    }
                }
            }
        }
    }
    // Trademark, small and flat.
    let tm_size = cap * 0.42;
    m.text(font, tm_size, px(0.648), py(0.572), "TM", tm_size * 0.02);

    // Height field for the bevel; rim and drop shadow from the mask.
    let bevel = (cap * 0.05).max(1.0) as usize;
    let mut height = m.v.clone();
    blur(&mut height, mw, mh, bevel);
    blur(&mut height, mw, mh, bevel);
    let mut rim = m.v.clone();
    blur(&mut rim, mw, mh, (cap * 0.025).max(1.0) as usize);
    let mut drop = m.v.clone();
    let soft = (cap * 0.06).max(1.0) as usize;
    blur(&mut drop, mw, mh, soft);
    blur(&mut drop, mw, mh, soft);
    let off = (cap * 0.05) as i32;
    let (sh_top, ro_top) = (shadow_base - cap, rome_base - cap);
    let light = {
        let l = [-0.45f32, -0.65, 0.62];
        let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        [l[0] / n, l[1] / n, l[2] / n]
    };
    let half = {
        let hv = [light[0], light[1], light[2] + 1.0];
        let n = (hv[0] * hv[0] + hv[1] * hv[1] + hv[2] * hv[2]).sqrt();
        [hv[0] / n, hv[1] / n, hv[2] / n]
    };
    let (x0, y0) = (m.x0, m.y0);
    let at = |v: &Vec<f32>, x: i32, y: i32| -> f32 {
        if x < 0 || y < 0 || x as usize >= mw || y as usize >= mh {
            0.0
        } else {
            v[y as usize * mw + x as usize]
        }
    };
    let k = cap * 0.09;
    c.rect_with(x0 as f32, y0 as f32, mw as f32, mh as f32, |u, v| {
        let lx = ((u * mw as f32) as i32).min(mw as i32 - 1);
        let ly = ((v * mh as f32) as i32).min(mh as i32 - 1);
        let a = m.get(lx, ly);
        let shadow_a = at(&drop, lx - off, ly - off) * 0.62;
        let rim_a = (at(&rim, lx, ly) * 2.2).min(1.0) * 0.85;
        // Under the letters: shadow, then a dark rim.
        let mut col = [0.0f32, 0.0, 0.0];
        let mut alpha = shadow_a;
        let rim_c = [0.07f32, 0.06, 0.05];
        for i in 0..3 {
            col[i] = col[i] * (1.0 - rim_a) + rim_c[i] * rim_a;
        }
        alpha = rim_a + alpha * (1.0 - rim_a);
        if a > 0.0 {
            let gx = (at(&height, lx + 1, ly) - at(&height, lx - 1, ly)) * 0.5 * k;
            let gy = (at(&height, lx, ly + 1) - at(&height, lx, ly - 1)) * 0.5 * k;
            let n = {
                let v = [-gx, -gy, 1.0f32];
                let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                [v[0] / l, v[1] / l, v[2] / l]
            };
            let ndl = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]).max(0.0);
            let ndh = (n[0] * half[0] + n[1] * half[1] + n[2] * half[2]).max(0.0);
            // Brushed silver, bright at the top of each line of letters,
            // darker through the middle, a little lift at the foot.
            let y = (y0 + ly) as f32;
            let t = if y < sh_top + cap * 1.25 { (y - sh_top) / cap } else { (y - ro_top) / cap };
            let t = t.clamp(0.0, 1.0);
            let base = if t < 0.55 {
                let s = t / 0.55;
                [0.90 - 0.45 * s, 0.90 - 0.44 * s, 0.92 - 0.42 * s]
            } else {
                let s = (t - 0.55) / 0.45;
                [0.45 + 0.28 * s, 0.46 + 0.27 * s, 0.50 + 0.24 * s]
            };
            let diffuse = 0.42 + 0.78 * ndl;
            let spec = ndh.powf(28.0) * 0.55;
            let lit = [
                (base[0] * diffuse + spec).min(1.0),
                (base[1] * diffuse + spec).min(1.0),
                (base[2] * diffuse + spec * 0.98).min(1.0),
            ];
            for i in 0..3 {
                col[i] = col[i] * (1.0 - a) + lit[i] * a;
            }
            alpha = a + alpha * (1.0 - a);
        }
        if alpha <= 0.0 {
            return [0.0; 4];
        }
        // rect_with blends straight colour; col is premultiplied here.
        [col[0] / alpha, col[1] / alpha, col[2] / alpha, alpha]
    });
}

fn shadowed(c: &mut Canvas, f: &Fonts, face: Face, size: f32, cx: f32, y: f32, t: &str, col: Rgba) {
    let o = (size * 0.06).max(1.0);
    c.text_centred(f, face, size, cx + o, y + o, t, [SHADOW[0], SHADOW[1], SHADOW[2], SHADOW[3] * col[3]]);
    c.text_centred(f, face, size, cx, y, t, col);
}

/// A soft dark band behind rows, darkest in the middle.
fn band(c: &mut Canvas, y: f32, h: f32, a: f32) {
    let w = c.w as f32;
    c.rect_with(w * 0.15, y, w * 0.7, h, |u, v| {
        let tx = ((u - 0.5) / 0.5).abs().min(1.0);
        let ty = ((v - 0.5) / 0.5).abs().min(1.0);
        [0.06, 0.04, 0.02, a * (1.0 - tx * tx) * (1.0 - ty * ty * ty * ty)]
    });
}

/// One row: lit rows get thin gold rules each side.
fn row(c: &mut Canvas, f: &Fonts, hf: f32, cx: f32, y_mid: f32, words: &str, lit: bool) {
    let size = hf * if lit { 0.043 } else { 0.038 };
    let col = if lit { LIT } else { DIM };
    let base = y_mid + size * 0.36;
    if lit {
        let tw = Canvas::measure(f, Face::Cinzel, size, words);
        for s in [-1.0f32, 1.0] {
            let a = cx + s * (tw / 2.0 + hf * 0.018);
            let b = a + s * hf * 0.05;
            c.line((a.min(b), y_mid), (a.max(b), y_mid), (hf * 0.0022).max(1.0), [GOLD[0], GOLD[1], GOLD[2], 0.85]);
            c.diamond(b, y_mid, (hf * 0.005).max(1.5), GOLD);
        }
    }
    shadowed(c, f, Face::Cinzel, size, cx, base, words, col);
}

fn paint_low(f: &Fonts, show: &Show, w: u32, h: u32) -> (Canvas, u32, u32) {
    let (wf, hf) = (w as f32, h as f32);
    let cw = (wf * LOW_W).max(1.0);
    let top = hf * LOW_TOP;
    let ch = (hf - top).max(1.0);
    let x = (wf - cw) / 2.0;
    let mut c = Canvas::new(cw.ceil() as u32, ch.ceil() as u32);
    let cx = cw / 2.0;
    let y = |share: f32| hf * share - top;
    match show {
        Show::Menu { menu, sel } => {
            let step = menu_step(menu.len());
            let n = menu.len() as f32;
            band(&mut c, y(MENU_Y - step), hf * step * (n + 1.0), 0.55);
            for i in 0..menu.len() {
                row(&mut c, f, hf, cx, y(MENU_Y + step * i as f32), menu_words(menu, i), i == *sel as usize);
            }
        }
        Show::Difficulty { names, sel, pc_list: false } => {
            let n = names.len() as f32;
            band(&mut c, y(DIFF_HEAD_Y - DIFF_STEP), hf * (DIFF_Y - DIFF_HEAD_Y + DIFF_STEP * (n + 1.0)), 0.55);
            shadowed(&mut c, f, Face::Cinzel, hf * 0.04, cx, y(DIFF_HEAD_Y) + hf * 0.014, "Select a Difficulty Level", GOLD);
            for (i, &id) in names.iter().enumerate() {
                row(&mut c, f, hf, cx, y(DIFF_Y + DIFF_STEP * i as f32), difficulty_name(id), i == *sel as usize);
            }
        }
        Show::Press => {
            shadowed(
                &mut c,
                f,
                Face::Belleza,
                hf * 0.019,
                cx,
                y(COPY_Y),
                "\u{a9} CAPCOM CO., LTD. 2005   \u{a9} CAPCOM U.S.A., INC. 2005   ALL RIGHTS RESERVED.",
                rgb(0xcfc3ad, 0.8),
            );
        }
        _ => {}
    }
    (c, x.max(0.0) as u32, top.max(0.0) as u32)
}

fn paint_press(f: &Fonts, words: &str, w: u32, h: u32) -> (Canvas, u32, u32) {
    let (wf, hf) = (w as f32, h as f32);
    let cw = (wf * 0.6).max(1.0);
    let ch = (hf * 0.1).max(1.0);
    let x = (wf - cw) / 2.0;
    let top = hf * PRESS_Y - ch / 2.0;
    let mut c = Canvas::new(cw.ceil() as u32, ch.ceil() as u32);
    band(&mut c, 0.0, ch, 0.5);
    let size = hf * 0.044;
    shadowed(&mut c, f, Face::Cinzel, size, cw / 2.0, ch / 2.0 + size * 0.36, words, LIT);
    (c, x.max(0.0) as u32, top.max(0.0) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn co_op_line_is_named() {
        assert_eq!(menu_words_with(&[0, 2, 5, 3, 0], 4, 1), "Co-op");
        assert_eq!(menu_words_with(&[0, 2, 5, 3, 0], 0, 1), "New Game");
        assert_eq!(menu_words_with(&[1, 0, 2, 5, 3, 0], 1, 1), "New Game");
        assert_eq!(menu_words_with(&[0, 2, 5, 3, 0, 0], 5, 3), "Cheats");
        assert_eq!(menu_words_with(&[0, 2, 5, 3, 0], 4, 2), "Cheats");
    }

    #[test]
    fn long_lists_stay_on_the_picture() {
        for n in 1..=8 {
            assert!(MENU_Y + menu_step(n) * (n as f32 - 1.0) <= MENU_Y + MENU_SPAN + 1e-4);
        }
    }

    fn save(c: &Canvas, path: &Path) {
        let f = std::fs::File::create(path).unwrap();
        let mut e = png::Encoder::new(std::io::BufWriter::new(f), c.w, c.h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&c.straight()).unwrap();
    }

    /// Pictures of each screen at a size: SOR_TITLE_SHOTS=DIR [SOR_TITLE_BACKDROP=PNG]
    /// [SOR_TITLE_SIZE=WxH].
    #[test]
    fn title_shots() {
        let Some(dir) = std::env::var_os("SOR_TITLE_SHOTS") else { return };
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let back = std::env::var_os("SOR_TITLE_BACKDROP").and_then(|p| read_png(Path::new(&p)));
        let (w, h) = std::env::var("SOR_TITLE_SIZE")
            .ok()
            .and_then(|s| {
                let (a, b) = s.split_once('x')?;
                Some((a.parse().ok()?, b.parse().ok()?))
            })
            .unwrap_or((1920u32, 1080u32));
        let f = Fonts::new();
        let t0 = std::time::Instant::now();
        let base = paint_back(&f, back.as_ref(), w, h);
        // Both PC lines on (Co-op, Cheats).
        sor_machine::coop_title::EXTRA_WORDS.store(3, std::sync::atomic::Ordering::Relaxed);
        println!("backdrop + logo {w}x{h}: {:?}", t0.elapsed());
        let shows = [
            ("press", Show::Press),
            ("menu", Show::Menu { menu: vec![0, 2, 5, 3, 0], sel: 0 }),
            ("menu-continue", Show::Menu { menu: vec![1, 0, 2, 5, 3, 0], sel: 5 }),
            ("menu-cheats", Show::Menu { menu: vec![1, 0, 2, 5, 3, 0, 0], sel: 6 }),
            ("difficulty", Show::Difficulty { names: vec![0, 1], sel: 1, pc_list: false }),
        ];
        for (name, s) in shows {
            let mut c = Canvas::new(w, h);
            c.copy_from(&base);
            let (low, x, y) = paint_low(&f, &s, w, h);
            over(&mut c, &low, x, y);
            if s == Show::Press {
                let (p, x, y) = paint_press(&f, "Press Enter", w, h);
                over(&mut c, &p, x, y);
            }
            save(&c, &dir.join(format!("title-{name}-{w}x{h}.png")));
        }
    }

    /// `src` over `dst` at (x, y), both premultiplied.
    fn over(dst: &mut Canvas, src: &Canvas, x: u32, y: u32) {
        let s = src.straight();
        for sy in 0..src.h {
            for sx in 0..src.w {
                let i = ((sy * src.w + sx) * 4) as usize;
                let a = s[i + 3] as f32 / 255.0;
                if a > 0.0 {
                    let c = [s[i] as f32 / 255.0, s[i + 1] as f32 / 255.0, s[i + 2] as f32 / 255.0, a];
                    dst.rect((x + sx) as f32, (y + sy) as f32, 1.0, 1.0, c);
                }
            }
        }
    }
}
