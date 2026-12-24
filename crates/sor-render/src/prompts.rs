//! PC button prompts.
//!
//! The game draws its button icons from two textures (see [`ATLASES`]):
//! the message window's, for the "✕ / ○ NEXT  △ BACK" lines under menus
//! and the icons in message and tutorial text, and the HUD's. Each icon is
//! one sprite that samples its box in the texture.
//!
//! This redraws those boxes [`SCALE`] times larger with the prompt the
//! player should press now: crisp PlayStation shapes, Xbox or Nintendo
//! letters, or the key or mouse button bound on the keyboard. The host
//! says which ([`PromptSet`]); the renderer keeps one copy per set and
//! uses it only for sprites that read an icon box, so everything else in
//! those textures is drawn exactly as before.

use sor_fast::HashMap;
use std::sync::Arc;

use ab_glyph::{Font, FontRef, PxScale};
use sor_gs::regs::psm;
use sor_gs::tex::Texture;

use super::font::{HiRes, Made};

/// High-resolution texels per original texel.
pub const SCALE: u32 = 8;

/// Which of the game's buttons an icon shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Slot {
    Cross,
    Circle,
    Square,
    Triangle,
    Start,
    R2,
    L1,
    R1,
}

/// A texture holding button icons: its size, a few texels that identify
/// it, and each icon's box (x0, y0, x1, y1 in texels).
struct Atlas {
    size: (u32, u32),
    /// Texels that are solid (alpha at least 0x40) and clear (0).
    solid: &'static [(u32, u32)],
    clear: &'static [(u32, u32)],
    cells: &'static [((u32, u32, u32, u32), Slot)],
    /// Small round icons drawn into bigger art (the HUD's gauges): the
    /// centre and radius in texels. Sprites that show one use the copy.
    embedded: &'static [((f32, f32, f32), Slot)],
    /// Areas that another redraw (the HUD's crisp words and digits) owns:
    /// a draw that also shows one of these keeps the other copy.
    keep_out: &'static [(f32, f32, f32, f32)],
}

const ATLASES: &[Atlas] = &[
    // The message window texture (128x128): parchment on the left, the
    // four 24x24 icons down the right edge (Circle, Square, Triangle,
    // Cross from the top) and a START button below them.
    Atlas {
        size: (128, 128),
        solid: &[(116, 12), (116, 36), (116, 60), (116, 84), (40, 60)],
        clear: &[(104, 0), (127, 23), (104, 24), (127, 47), (104, 48), (127, 71), (104, 72), (127, 95), (100, 50)],
        cells: &[
            ((104, 0, 128, 24), Slot::Circle),
            ((104, 24, 128, 48), Slot::Square),
            ((104, 48, 128, 72), Slot::Triangle),
            ((104, 72, 128, 96), Slot::Cross),
            ((96, 100, 128, 128), Slot::Start),
        ],
        embedded: &[],
        keep_out: &[],
    },
    // The HUD texture (256x256): health bar frames, digits, and below
    // them the four face buttons (Circle, Square / Triangle, Cross), a
    // START button and an "R2".
    Atlas {
        size: (256, 256),
        solid: &[(12, 172), (36, 172), (12, 196), (36, 196), (200, 200)],
        clear: &[(24, 172), (24, 196), (12, 184), (1, 160), (47, 208)],
        cells: &[
            ((2, 160, 23, 184), Slot::Circle),
            ((26, 160, 47, 184), Slot::Square),
            ((2, 184, 23, 208), Slot::Triangle),
            ((26, 184, 47, 208), Slot::Cross),
            ((0, 208, 30, 233), Slot::Start),
            ((1, 233, 40, 256), Slot::R2),
        ],
        // The weapon gauges under the HUD's weapon frames start with a
        // small Square or Cross button.
        embedded: &[
            ((143.5, 64.0, 7.4), Slot::Square),
            ((192.5, 64.0, 7.4), Slot::Cross),
            ((145.5, 80.0, 7.4), Slot::Square),
            ((161.5, 80.0, 7.4), Slot::Cross),
        ],
        // "Salvos!" and the digits (see `hud`).
        keep_out: &[(168.0, 24.0, 256.0, 56.0), (48.0, 128.0, 128.0, 176.0)],
    },
];

static FONT_TTF: &[u8] = include_bytes!("../assets/fonts/Belleza-Regular.ttf");

/// One button picture.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Prompt {
    /// The PlayStation face shapes.
    PsCross,
    PsCircle,
    PsSquare,
    PsTriangle,
    /// A round face button with a letter (Xbox, Nintendo): the letter and
    /// its colour (RGB).
    Face(String, [u8; 3]),
    /// Any other controller button (bumpers, triggers, Menu): a dark
    /// rounded tab with its name.
    Tab(String),
    /// A keyboard key with its name.
    Key(String),
    /// A mouse with one button lit: 0 left, 1 right, 2 middle (wheel).
    Mouse(u8),
}

/// The pictures for the game's icons.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PromptSet {
    pub cross: Prompt,
    pub circle: Prompt,
    pub square: Prompt,
    pub triangle: Prompt,
    pub start: Prompt,
    pub r2: Prompt,
    pub l1: Prompt,
    pub r1: Prompt,
    /// The title screen's "Press Start Button", reworded for the device
    /// (such as "Press Enter").
    pub title: String,
}

impl PromptSet {
    /// The PS2's own buttons, drawn crisply.
    pub fn playstation() -> Self {
        PromptSet {
            cross: Prompt::PsCross,
            circle: Prompt::PsCircle,
            square: Prompt::PsSquare,
            triangle: Prompt::PsTriangle,
            start: Prompt::Tab("START".into()),
            r2: Prompt::Tab("R2".into()),
            l1: Prompt::Tab("L1".into()),
            r1: Prompt::Tab("R1".into()),
            title: "Press Start".into(),
        }
    }

    fn get(&self, s: Slot) -> &Prompt {
        match s {
            Slot::Cross => &self.cross,
            Slot::Circle => &self.circle,
            Slot::Square => &self.square,
            Slot::Triangle => &self.triangle,
            Slot::Start => &self.start,
            Slot::R2 => &self.r2,
            Slot::L1 => &self.l1,
            Slot::R1 => &self.r1,
        }
    }

    pub(crate) fn id(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.hash(&mut h);
        h.finish()
    }
}

/// Recognises the icon texture and keeps its redrawn copies.
pub struct PromptSwap {
    font: FontRef<'static>,
    /// (original id, set id) -> copy; `None` when the texture is not the
    /// icon texture.
    cache: HashMap<(u64, u64), Made<Swapped>>,
    /// The copy each icon texture was last drawn with.
    last: HashMap<u64, Arc<Swapped>>,
    not_icons: HashMap<u64, ()>,
}

impl Default for PromptSwap {
    fn default() -> Self {
        Self::new()
    }
}

fn alpha(t: &Texture, x: u32, y: u32) -> u32 {
    t.texels[(y * t.width + x) as usize] >> 24
}

/// A texture's redrawn copy and the boxes (texels) that changed: only
/// sprites reading inside one of them should use the copy.
pub struct Swapped {
    pub hires: Arc<HiRes>,
    boxes: Vec<(u32, u32, u32, u32)>,
    /// Embedded icons' boxes: a sprite that shows all of one uses the copy.
    inner: Vec<(f32, f32, f32, f32)>,
    keep_out: Vec<(f32, f32, f32, f32)>,
}

impl crate::sheets::Made2d for Swapped {
    fn finish(&self) {
        self.hires.finish();
    }
}

impl Swapped {
    /// Whether a draw whose primitives read these texel boxes (s0, t0,
    /// s1, t1) should use the copy: one of them shows an icon and none
    /// shows art another redraw owns. (The GS joins sprites with the same
    /// settings into one draw, so an icon can share a draw with other
    /// parts of its texture, such as the floating "Talk" label's line.)
    pub fn takes(&self, prims: &[[f32; 4]]) -> bool {
        let owned = |p: &[f32; 4]| {
            let (s0, s1) = (p[0].min(p[2]), p[0].max(p[2]));
            let (t0, t1) = (p[1].min(p[3]), p[1].max(p[3]));
            self.keep_out.iter().any(|&(x0, y0, x1, y1)| s0 < x1 && s1 > x0 && t0 < y1 && t1 > y0)
        };
        prims.iter().any(|p| self.covers(p[0], p[1], p[2], p[3]))
            && !prims.iter().any(|p| !self.covers(p[0], p[1], p[2], p[3]) && owned(p))
    }

    /// Whether a sprite reading texels `s0..s1` x `t0..t1` reads one icon.
    pub fn covers(&self, s0: f32, t0: f32, s1: f32, t1: f32) -> bool {
        let (s0, s1) = (s0.min(s1), s0.max(s1));
        let (t0, t1) = (t0.min(t1), t0.max(t1));
        self.boxes.iter().any(|&(x0, y0, x1, y1)| {
            // Two texels of slack: the floating labels ("Talk", "Barrel")
            // read the whole 24x24 grid square around the HUD's icons.
            s0 >= x0 as f32 - 2.0 && s1 <= x1 as f32 + 2.0 && t0 >= y0 as f32 - 2.0 && t1 <= y1 as f32 + 2.0
        }) || self.inner.iter().any(|&(x0, y0, x1, y1)| s0 <= x0 && s1 >= x1 && t0 <= y0 && t1 >= y1)
    }
}

impl PromptSwap {
    pub fn new() -> Self {
        PromptSwap {
            font: FontRef::try_from_slice(FONT_TTF).expect("bundled font"),
            cache: HashMap::new(),
            last: HashMap::new(),
            not_icons: HashMap::new(),
        }
    }

    /// Which icon texture `t` is, if any.
    fn recognise(t: &Texture) -> Option<&'static Atlas> {
        if !matches!(t.tex0.psm(), psm::T8 | psm::T8H | psm::T4 | psm::T4HL | psm::T4HH | psm::CT32 | psm::CT24 | psm::CT16) {
            return None;
        }
        ATLASES.iter().find(|a| {
            (t.width, t.height) == a.size
                && a.solid.iter().all(|&(x, y)| alpha(t, x, y) >= 0x40)
                && a.clear.iter().all(|&(x, y)| alpha(t, x, y) == 0)
        })
    }

    /// The copy of `t` with `set` drawn in, if `t` holds button icons.
    pub fn hires(&mut self, t: &Texture, set: &PromptSet) -> Option<Arc<Swapped>> {
        if self.not_icons.contains_key(&t.id) {
            return None;
        }
        let key = (t.id, set.id());
        if let Some(c) = self.cache.get_mut(&key) {
            let r = c.get();
            // Another device's icons are being drawn: the last ones stay
            // until they are made.
            return match r {
                Some(r) => {
                    self.last.insert(t.id, r.clone());
                    Some(r)
                }
                None => self.last.get(&t.id).cloned(),
            };
        }
        let Some(atlas) = Self::recognise(t) else {
            if self.not_icons.len() > 4096 {
                self.not_icons.clear();
            }
            self.not_icons.insert(t.id, ());
            return None;
        };
        if self.cache.len() > 32 {
            self.cache.clear();
            self.last.clear();
        }
        let (sheet, set) = (t.clone(), set.clone());
        let mut made = Made::start(move || Some(PromptSwap::new().build(&sheet, atlas, &set, key.1)));
        let r = made.get();
        self.cache.insert(key, made);
        r.or_else(|| self.last.get(&t.id).cloned())
    }

    fn build(&self, t: &Texture, atlas: &Atlas, set: &PromptSet, set_id: u64) -> Swapped {
        let s = SCALE;
        let (w, h) = (t.width * s, t.height * s);
        // The original, enlarged smoothly (the art around an icon shares
        // its sprite: the HUD's gauges); then the icons are redrawn.
        let mut out = super::font::upscale_bilinear(t, s);
        self.paint(&mut out, w, h, atlas, set);
        Swapped {
            hires: Arc::new(HiRes {
                id: t.id ^ 0x7072_6f6d_0000_0000 ^ set_id.rotate_left(17),
                width: w,
                height: h,
                texels: out,
                levels: Default::default(),
            }),
            boxes: atlas.cells.iter().map(|c| c.0).collect(),
            // A sprite that shows most of the disc (its edge may be cut).
            inner: atlas.embedded.iter().map(|&((cx, cy, r), _)| (cx - r * 0.5, cy - r * 0.5, cx + r * 0.5, cy + r * 0.5)).collect(),
            keep_out: atlas.keep_out.to_vec(),
        }
    }

    /// Draws `set` into `out`, a copy of the HUD sheet `t` at [`SCALE`]
    /// made by another redraw (`hud_art`), so that one copy holds the
    /// drawn frame, the crisp numbers and the icons of the device in use.
    pub fn paint_over(t: &Texture, out: &mut [u32], set: &PromptSet) {
        if let Some(atlas) = Self::recognise(t) {
            Self::new().paint(out, t.width * SCALE, t.height * SCALE, atlas, set);
        }
    }

    /// The prompt for `slot`, `w` x `h` RGBA (0..1, straight alpha).
    pub(crate) fn icon(set: &PromptSet, slot: Slot, w: u32, h: u32) -> Vec<[f32; 4]> {
        Self::new().draw_box(set.get(slot), w, h)
    }

    /// Clears each icon box of the enlarged sheet `out` and draws its prompt.
    fn paint(&self, out: &mut [u32], w: u32, h: u32, atlas: &Atlas, set: &PromptSet) {
        let s = SCALE;
        for &((x0, y0, x1, y1), slot) in atlas.cells {
            let (bw, bh) = ((x1 - x0) * s, (y1 - y0) * s);
            for y in y0 * s..y1 * s {
                for x in x0 * s..x1 * s {
                    out[(y * w + x) as usize] = 0;
                }
            }
            let img = self.draw_box(set.get(slot), bw, bh);
            blit(out, w, h, x0 * s, y0 * s, bw, &img);
        }
        for &((cx, cy, r), slot) in atlas.embedded {
            // Clear the old disc, then draw the prompt over the art.
            let n = (2.0 * r * s as f32).ceil() as u32;
            let (ox, oy) = (((cx - r) * s as f32).round() as u32, ((cy - r) * s as f32).round() as u32);
            let rr = r * s as f32;
            for y in 0..n {
                for x in 0..n {
                    let (dx, dy) = (x as f32 + 0.5 - rr, y as f32 + 0.5 - rr);
                    let (tx, ty) = (ox + x, oy + y);
                    if (dx * dx + dy * dy).sqrt() <= rr + 0.5 && tx < w && ty < h {
                        out[(ty * w + tx) as usize] = 0;
                    }
                }
            }
            let p = set.get(slot);
            let mut img = self.draw(p, n, n);
            if matches!(p, Prompt::Mouse(_)) {
                // On a gauge the mouse sits on a plain button disc.
                let disc = self.draw(&Prompt::Face(String::new(), [0, 0, 0]), n, n);
                img = disc.iter().zip(&img).map(|(&d, &m)| over(d, m)).collect();
            }
            let mut cur: Vec<[f32; 4]> = Vec::with_capacity((n * n) as usize);
            for y in 0..n {
                for x in 0..n {
                    let (tx, ty) = (ox + x, oy + y);
                    let v = if tx < w && ty < h { out[(ty * w + tx) as usize] } else { 0 };
                    let a = (v >> 24) as f32 / 128.0;
                    let ch = |k: u32| ((v >> (8 * k)) & 0xff) as f32 / 255.0;
                    let c = over([ch(0), ch(1), ch(2), a.min(1.0)], img[(y * n + x) as usize]);
                    cur.push(c);
                }
            }
            blit(out, w, h, ox, oy, n, &cur);
        }
    }

    /// A prompt in a `w` x `h` box. Round icons are drawn round in the
    /// texture's own proportions: a box taller than wide (the HUD's) holds
    /// an icon that the game shows stretched to round, so it is drawn on a
    /// square and stretched the same way.
    fn draw_box(&self, p: &Prompt, w: u32, h: u32) -> Vec<[f32; 4]> {
        let wide = matches!(p, Prompt::Key(_) | Prompt::Tab(_)) && w * 10 > h * 12;
        if w == h || wide {
            return self.draw(p, w, h);
        }
        let n = w.min(h);
        let sq = self.draw(p, n, n);
        // Stretch the square picture to the box (bilinear).
        let mut out = vec![[0f32; 4]; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let fx = ((x as f32 + 0.5) * n as f32 / w as f32 - 0.5).clamp(0.0, (n - 1) as f32);
                let fy = ((y as f32 + 0.5) * n as f32 / h as f32 - 0.5).clamp(0.0, (n - 1) as f32);
                let (ix, iy) = (fx as u32, fy as u32);
                let (ax, ay) = (fx - ix as f32, fy - iy as f32);
                let at = |x: u32, y: u32| sq[(y.min(n - 1) * n + x.min(n - 1)) as usize];
                let (c00, c10, c01, c11) = (at(ix, iy), at(ix + 1, iy), at(ix, iy + 1), at(ix + 1, iy + 1));
                let mut c = [0f32; 4];
                for k in 0..4 {
                    c[k] = (c00[k] * (1.0 - ax) + c10[k] * ax) * (1.0 - ay) + (c01[k] * (1.0 - ax) + c11[k] * ax) * ay;
                }
                out[(y * w + x) as usize] = c;
            }
        }
        out
    }

    /// One prompt picture, `w` x `h` RGBA (alpha 0..1 in f32), centred.
    fn draw(&self, p: &Prompt, w: u32, h: u32) -> Vec<[f32; 4]> {
        let mut c = Canvas::new(w, h);
        let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
        // Icons fill the cell like the game's own (a disc of about 19 of
        // its 24 texels).
        let side = w.min(h) as f32;
        let r = side * 0.40;
        let disc = |c: &mut Canvas| {
            // A dark button with a soft lighter rim, lit from the top.
            c.fill(|x, y| {
                let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r;
                let shade = 0.20 - 0.08 * ((y - cy) / r);
                (d, [shade * 0.95, shade * 0.93, shade * 0.9, 0.96])
            });
            c.stroke_circle(cx, cy, r - side * 0.012, side * 0.024, [0.62, 0.58, 0.52, 0.9]);
        };
        match p {
            Prompt::PsCross | Prompt::PsCircle | Prompt::PsSquare | Prompt::PsTriangle => {
                disc(&mut c);
                let lw = side * 0.07;
                let k = r * 0.48;
                match p {
                    Prompt::PsCross => {
                        let col = [0.52, 0.66, 0.95, 1.0];
                        c.stroke_seg((cx - k, cy - k), (cx + k, cy + k), lw, col);
                        c.stroke_seg((cx - k, cy + k), (cx + k, cy - k), lw, col);
                    }
                    Prompt::PsCircle => c.stroke_circle(cx, cy, k * 1.02, lw, [0.96, 0.42, 0.45, 1.0]),
                    Prompt::PsSquare => {
                        let col = [0.92, 0.55, 0.86, 1.0];
                        let q = k * 0.9;
                        let pts = [(cx - q, cy - q), (cx + q, cy - q), (cx + q, cy + q), (cx - q, cy + q)];
                        for i in 0..4 {
                            c.stroke_seg(pts[i], pts[(i + 1) % 4], lw, col);
                        }
                    }
                    _ => {
                        let col = [0.35, 0.85, 0.72, 1.0];
                        let q = k * 1.08;
                        let pts = [(cx, cy - q), (cx + q * 0.95, cy + q * 0.62), (cx - q * 0.95, cy + q * 0.62)];
                        for i in 0..3 {
                            c.stroke_seg(pts[i], pts[(i + 1) % 3], lw, col);
                        }
                    }
                }
            }
            Prompt::Face(letter, rgb) => {
                disc(&mut c);
                let col = [rgb[0] as f32 / 255.0, rgb[1] as f32 / 255.0, rgb[2] as f32 / 255.0, 1.0];
                self.text(&mut c, letter, cx, cy, r * 1.12, r * 1.3, col);
            }
            Prompt::Tab(text) | Prompt::Key(text) => {
                // A keycap: dark face, light rim, cream label, sized to the
                // label (at least square, at most the cell).
                let hh = side * 0.40;
                let tw = self.text_width(text, hh * 0.95);
                let hw = (tw / 2.0 + side * 0.13).clamp(hh, w as f32 / 2.0 - side * 0.03);
                let rad = side * if matches!(p, Prompt::Tab(_)) { 0.18 } else { 0.10 };
                let rr = |x: f32, y: f32| {
                    let qx = (x - cx).abs() - (hw - rad);
                    let qy = (y - cy).abs() - (hh - rad);
                    let o = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0);
                    o - rad
                };
                c.fill(|x, y| {
                    let shade = 0.16 - 0.05 * ((y - cy) / hh);
                    (rr(x, y), [shade * 1.05, shade * 0.95, shade * 0.85, 0.95])
                });
                let lw = side * 0.022;
                c.fill_over(|x, y| ((rr(x, y)).abs() - lw / 2.0, [0.66, 0.58, 0.45, 0.95]));
                let max_w = (hw * 2.0 - side * 0.16).max(side * 0.2);
                self.text(&mut c, text, cx, cy, hh * 0.95, max_w, [0.96, 0.92, 0.84, 1.0]);
            }
            Prompt::Mouse(b) => {
                // A mouse body (rounded capsule), split into two buttons,
                // with the pressed one lit gold.
                let (hw, hh) = (side * 0.27, side * 0.40);
                let body = |x: f32, y: f32| {
                    let rad = hw;
                    let qx = (x - cx).abs() - (hw - rad);
                    let qy = (y - cy).abs() - (hh - rad);
                    let o = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0);
                    o - rad
                };
                c.fill(|x, y| (body(x, y), [0.17, 0.15, 0.13, 0.96]));
                let split = cy - hh * 0.12;
                let gold = [0.95, 0.76, 0.33, 1.0];
                if *b < 2 {
                    let left = *b == 0;
                    c.fill_over(|x, y| {
                        let inside = body(x, y) + side * 0.03;
                        let half = if left { x - cx } else { cx - x };
                        (inside.max(half + side * 0.012).max(y - split), gold)
                    });
                }
                let lw = side * 0.022;
                let rim = [0.70, 0.64, 0.55, 0.95];
                c.fill_over(|x, y| (body(x, y).abs() - lw / 2.0, rim));
                c.fill_over(|x, y| (((y - split).abs() - lw / 2.0).max(body(x, y)), rim));
                c.fill_over(|x, y| (((x - cx).abs() - lw / 2.0).max(y - split).max(body(x, y)), rim));
                // The wheel: lit for the middle button.
                let wc = if *b == 2 { gold } else { [0.55, 0.5, 0.44, 1.0] };
                c.fill_over(|x, y| {
                    let (dx, dy) = (x - cx, y - (cy - hh * 0.45));
                    let qy = dy.abs() - side * 0.07;
                    let d = (dx.abs() - side * 0.04).max(qy);
                    (d, wc)
                });
            }
        }
        c.px
    }

    fn text_width(&self, text: &str, cap: f32) -> f32 {
        let hb = self.font.glyph_id('H').with_scale(PxScale::from(1000.0));
        let hh = self.font.outline_glyph(hb).map(|g| g.px_bounds().height()).unwrap_or(700.0);
        let px = 1000.0 * cap / hh;
        let sf = ab_glyph::ScaleFont::h_advance;
        let scaled = self.font.as_scaled(PxScale::from(px));
        text.chars().map(|ch| sf(&scaled, self.font.glyph_id(ch))).sum()
    }

    /// Draws `text` centred at (cx, cy) with capitals `cap` tall, squeezed
    /// to `max_w` if wider.
    fn text(&self, c: &mut Canvas, text: &str, cx: f32, cy: f32, cap: f32, max_w: f32, col: [f32; 4]) {
        let hb = self.font.glyph_id('H').with_scale(PxScale::from(1000.0));
        let hh = self.font.outline_glyph(hb).map(|g| g.px_bounds().height()).unwrap_or(700.0);
        let lower = text.chars().any(|ch| ch.is_lowercase());
        // Mixed-case labels get a slightly smaller cap so lower case reads.
        let cap = if lower {
            cap * 0.78
        } else if text.chars().count() <= 2 {
            cap * 0.8
        } else {
            cap * 0.62
        };
        let px = 1000.0 * cap / hh;
        let nat = self.text_width(text, cap);
        let sx = if nat > max_w { max_w / nat } else { 1.0 };
        let scaled = self.font.as_scaled(PxScale::from(px));
        let mut x = cx - nat * sx / 2.0;
        let base = cy + cap / 2.0;
        let (w, h) = (c.w as i32, c.h as i32);
        let mut cov = vec![0f32; (w * h) as usize];
        for ch in text.chars() {
            let id = self.font.glyph_id(ch);
            let adv = ab_glyph::ScaleFont::h_advance(&scaled, id) * sx;
            if let Some(g) = self.font.outline_glyph(id.with_scale_and_position(PxScale { x: px * sx, y: px }, ab_glyph::point(x, base))) {
                let b = g.px_bounds();
                g.draw(|gx, gy, v| {
                    let (xx, yy) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                    if xx >= 0 && yy >= 0 && xx < w && yy < h {
                        let o = &mut cov[(yy * w + xx) as usize];
                        *o = (*o + v).min(1.0);
                    }
                });
            }
            x += adv;
        }
        // A touch heavier so small labels hold up.
        let cov = super::font::thicken(&cov, w as usize, h as usize, (cap / 40.0).round() as usize);
        for (i, v) in cov.into_iter().enumerate() {
            if v > 0.0 {
                c.px[i] = over(c.px[i], [col[0], col[1], col[2], col[3] * v]);
            }
        }
    }
}

/// Source-over for straight-alpha colours.
fn over(dst: [f32; 4], src: [f32; 4]) -> [f32; 4] {
    let a = src[3] + dst[3] * (1.0 - src[3]);
    if a <= 0.0 {
        return [src[0], src[1], src[2], 0.0];
    }
    let mut o = [0f32; 4];
    for i in 0..3 {
        o[i] = (src[i] * src[3] + dst[i] * dst[3] * (1.0 - src[3])) / a;
    }
    o[3] = a;
    o
}

struct Canvas {
    w: u32,
    h: u32,
    px: Vec<[f32; 4]>,
}

impl Canvas {
    fn new(w: u32, h: u32) -> Self {
        Canvas { w, h, px: vec![[0.15, 0.13, 0.11, 0.0]; (w * h) as usize] }
    }

    /// Paints where the signed distance `f(x, y).0` is negative (one pixel
    /// of antialiasing), with colour `f(x, y).1`.
    fn fill(&mut self, f: impl Fn(f32, f32) -> (f32, [f32; 4])) {
        self.fill_over(f)
    }

    fn fill_over(&mut self, f: impl Fn(f32, f32) -> (f32, [f32; 4])) {
        for y in 0..self.h {
            for x in 0..self.w {
                let (d, c) = f(x as f32 + 0.5, y as f32 + 0.5);
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let i = (y * self.w + x) as usize;
                    self.px[i] = over(self.px[i], [c[0], c[1], c[2], c[3] * cov]);
                }
            }
        }
    }

    fn stroke_seg(&mut self, a: (f32, f32), b: (f32, f32), lw: f32, col: [f32; 4]) {
        self.fill_over(|x, y| {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            let (qx, qy) = (a.0 + t * dx - x, a.1 + t * dy - y);
            ((qx * qx + qy * qy).sqrt() - lw / 2.0, col)
        });
    }

    fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, lw: f32, col: [f32; 4]) {
        self.fill_over(|x, y| ((((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - r).abs() - lw / 2.0, col));
    }
}

/// Writes a picture into the texture (PS2 alpha: 0x80 is opaque).
fn blit(out: &mut [u32], w: u32, h: u32, x0: u32, y0: u32, iw: u32, img: &[[f32; 4]]) {
    let ih = img.len() as u32 / iw;
    for y in 0..ih {
        for x in 0..iw {
            let (tx, ty) = (x0 + x, y0 + y);
            if tx >= w || ty >= h {
                continue;
            }
            let c = img[(y * iw + x) as usize];
            let ch = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u32;
            let a = (c[3] * 128.0).round().clamp(0.0, 128.0) as u32;
            out[(ty * w + tx) as usize] = ch(c[0]) | ch(c[1]) << 8 | ch(c[2]) << 16 | a << 24;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_with_an_icon_take_the_copy() {
        let a = &ATLASES[1];
        let sw = Swapped {
            hires: Arc::new(HiRes { id: 0, width: 1, height: 1, texels: vec![0], levels: Default::default() }),
            boxes: a.cells.iter().map(|c| c.0).collect(),
            inner: Vec::new(),
            keep_out: a.keep_out.to_vec(),
        };
        // The floating label: the Circle icon and the white line together.
        assert!(sw.takes(&[[2.0, 160.0, 23.0, 184.0], [59.0, 89.0, 68.0, 95.0]]));
        // "○ Barrel" (captured): the icon's whole grid square, as triangles.
        assert!(sw.takes(&[[0.25, 160.25, 23.75, 183.75]]));
        // An icon beside the crisp digits keeps the digits' copy.
        assert!(!sw.takes(&[[2.0, 160.0, 23.0, 184.0], [48.0, 128.0, 64.0, 152.0]]));
        // No icon at all.
        assert!(!sw.takes(&[[59.0, 89.0, 68.0, 95.0]]));
    }

    #[test]
    fn every_prompt_draws_inside_its_cell() {
        let s = PromptSwap::new();
        for p in [
            Prompt::PsCross,
            Prompt::PsCircle,
            Prompt::PsSquare,
            Prompt::PsTriangle,
            Prompt::Face("A".into(), [96, 200, 90]),
            Prompt::Tab("LB".into()),
            Prompt::Key("Space".into()),
            Prompt::Key("Backspace".into()),
            Prompt::Mouse(0),
            Prompt::Mouse(1),
            Prompt::Mouse(2),
        ] {
            let n = 24 * SCALE;
            let img = s.draw(&p, n, n);
            let ink = img.iter().filter(|c| c[3] > 0.5).count();
            assert!(ink > (n * n / 8) as usize, "{p:?} draws something");
            // The cell's corners stay clear so icons do not touch.
            for &(x, y) in &[(0, 0), (n - 1, 0), (0, n - 1), (n - 1, n - 1)] {
                assert!(img[(y * n + x) as usize][3] < 0.05, "{p:?} corner clear");
            }
        }
    }
}

#[cfg(test)]
mod preview {
    use super::*;

    /// `SOR_PROMPT_PREVIEW=out.raw cargo test preview -- --ignored`:
    /// every prompt side by side (raw RGBA, 192 px cells).
    #[test]
    #[ignore]
    fn preview() {
        let Some(path) = std::env::var_os("SOR_PROMPT_PREVIEW") else { return };
        let s = PromptSwap::new();
        let ps = [
            Prompt::PsCross, Prompt::PsCircle, Prompt::PsSquare, Prompt::PsTriangle,
            Prompt::Face("A".into(), [110, 200, 90]), Prompt::Face("B".into(), [235, 90, 80]),
            Prompt::Face("X".into(), [90, 150, 240]), Prompt::Face("Y".into(), [240, 200, 70]),
            Prompt::Key("Space".into()), Prompt::Key("E".into()), Prompt::Key("Enter".into()),
            Prompt::Key("Esc".into()), Prompt::Key("L Shift".into()), Prompt::Tab("LB".into()),
            Prompt::Mouse(0), Prompt::Mouse(1), Prompt::Mouse(2), Prompt::Tab("Menu".into()),
        ];
        let n = 24 * SCALE;
        let mut out = vec![0u8; (n * n) as usize * 4 * ps.len()];
        let w = n * ps.len() as u32;
        for (k, p) in ps.iter().enumerate() {
            let img = s.draw(p, n, n);
            for y in 0..n {
                for x in 0..n {
                    let c = img[(y * n + x) as usize];
                    let o = ((y * w + k as u32 * n + x) * 4) as usize;
                    for i in 0..4 {
                        out[o + i] = (c[i] * 255.0) as u8;
                    }
                }
            }
        }
        std::fs::write(path, out).unwrap();
    }
}

#[cfg(test)]
mod atlas_preview {
    use super::*;

    /// `SOR_PROMPT_ATLAS=tex.raw:W:H:PSM SOR_PROMPT_OUT=out.raw cargo test
    /// atlas_preview -- --ignored`: an icon texture dumped as raw RGBA,
    /// redrawn with the PlayStation set (raw RGBA out, SCALE times larger).
    #[test]
    #[ignore]
    fn atlas_preview() {
        let (Some(spec), Some(out)) = (std::env::var("SOR_PROMPT_ATLAS").ok(), std::env::var_os("SOR_PROMPT_OUT")) else { return };
        let p: Vec<&str> = spec.split(':').collect();
        let (w, h, psm): (u32, u32, u64) = (p[1].parse().unwrap(), p[2].parse().unwrap(), u64::from_str_radix(p[3], 16).unwrap());
        let b = std::fs::read(p[0]).unwrap();
        let texels = b.chunks(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        let t = Texture { id: 1, width: w, height: h, texels, tex0: sor_gs::regs::Tex0(psm << 20) };
        let mut s = PromptSwap::new();
        let kb = PromptSet {
            cross: Prompt::Key("Space".into()),
            circle: Prompt::Key("E".into()),
            square: Prompt::Mouse(0),
            triangle: Prompt::Mouse(1),
            start: Prompt::Key("Esc".into()),
            r2: Prompt::Key("R".into()),
            l1: Prompt::Key("Q".into()),
            r1: Prompt::Key("Shift".into()),
            title: "Press Enter".into(),
        };
        let set = if std::env::var_os("SOR_PROMPT_KB").is_some() { kb } else { PromptSet::playstation() };
        // (Made on a worker thread.)
        let r = (0..1000)
            .find_map(|_| {
                std::thread::sleep(std::time::Duration::from_millis(5));
                s.hires(&t, &set)
            })
            .expect("recognised");
        let bytes: Vec<u8> = r.hires.texels.iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(out, bytes).unwrap();
    }
}
