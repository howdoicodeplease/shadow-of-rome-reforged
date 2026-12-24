//! Crisp title-menu words.
//!
//! The title and main menus ("Press Start Button", "New Game", "Options",
//! the difficulty names and so on) are not drawn from the font sheet: each
//! word is a ready-made picture in one 256x256 PSMT8 texture, in a
//! Roman-capitals face with small capitals. This redraws every word of that
//! texture [`SCALE`] times larger from Cinzel (SIL Open Font Licence, an
//! open face in the same Trajan style), fitted to the box the original
//! word fills: same baseline, cap height and width. The sprites and their
//! texel rectangles stay the game's, so the menus are laid out exactly as
//! before.
//!
//! Each word keeps its own colours: the fill (row by row, so gradients
//! survive) and, for the outlined "Press Start Button", the dark outline,
//! measured from the original pixels. The texture is recognised by where
//! its words sit; anything else is left alone.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use sor_gs::regs::psm;
use sor_gs::tex::Texture;

use super::HiRes;

/// High-resolution texels per original texel.
pub const SCALE: u32 = 8;

/// The face (SIL OFL 1.1; licence next to the file).
static FONT_TTF: &[u8] = include_bytes!("../assets/fonts/Cinzel-Bold.ttf");

/// Small capitals' height as a share of the capitals' (measured from the
/// game's words).
const SMALL_CAPS: f32 = 0.8;

/// The word texture's layout: per line, its rows (top, one past bottom)
/// and its words as (first column, one past last column, text).
/// A line: its rows (top, one past bottom) and its words.
type Line = (u32, u32, &'static [(u32, u32, &'static str)]);

/// One past the last column of "Press Start Button" (the line's sprite;
/// "Secret" starts at 201).
const TITLE_X1: u32 = 199;

const LINES: &[Line] = &[
    (4, 29, &[(2, 53, "Press"), (60, 111, "Start"), (116, 183, "Button"), (201, 248, "Secret")]),
    (34, 52, &[(1, 33, "New"), (41, 82, "Game"), (89, 163, "Continue"), (169, 182, "A"), (186, 249, "Costume")]),
    (58, 76, &[(2, 50, "Battle"), (57, 128, "Selection"), (129, 191, "Options"), (193, 242, "Hidden")]),
    (82, 101, &[(1, 78, "Difficulty"), (81, 135, "Secrets"), (137, 158, "Of"), (161, 199, "Rome"), (210, 251, "Level")]),
    (106, 124, &[(1, 34, "Easy"), (41, 99, "Normal"), (104, 140, "Hard"), (145, 206, "Extreme"), (217, 252, "Load")]),
    (130, 148, &[(1, 47, "Select")]),
];

pub struct WordSwap {
    font: FontRef<'static>,
}

impl Default for WordSwap {
    fn default() -> Self {
        Self::new()
    }
}

pub(super) fn rgba(v: u32) -> [f32; 4] {
    [
        (v & 0xff) as f32,
        ((v >> 8) & 0xff) as f32,
        ((v >> 16) & 0xff) as f32,
        (v >> 24) as f32,
    ]
}

pub(super) fn pack(c: [f32; 4]) -> u32 {
    c.iter()
        .enumerate()
        .map(|(i, v)| (v.round().clamp(0.0, 255.0) as u32) << (8 * i))
        .fold(0, |a, b| a | b)
}

impl WordSwap {
    pub fn new() -> Self {
        WordSwap {
            font: FontRef::try_from_slice(FONT_TTF).expect("bundled font"),
        }
    }

    /// Whether `t` is the title-menu word texture (by where its ink is).
    pub(super) fn recognise(t: &Texture) -> bool {
        if t.width != 256 || t.height != 256 || !matches!(t.tex0.psm(), psm::T8 | psm::T8H) {
            return false;
        }
        let a = |x: u32, y: u32| (t.texels[(y * 256 + x) as usize] >> 24) > 8;
        LINES.iter().all(|&(y0, y1, words)| {
            // Blank rows just outside the line, ink inside each word and
            // a blank column on each side of it.
            let blank_row = |y: u32| (0..256).all(|x| !a(x, y));
            (y0 == 0 || blank_row(y0 - 1))
                && blank_row(y1)
                && words.iter().all(|&(x0, x1, _)| {
                    let blank_col = |x: u32| (y0..y1).all(|y| !a(x, y));
                    (x0..x1).any(|x| !blank_col(x))
                        && (x0 == 0 || blank_col(x0 - 1))
                        && (x1 >= 256 || blank_col(x1))
                })
        })
    }

    /// `title`: words to draw in place of "Press Start Button" (such as
    /// "Press Enter"), at the original's size and colours, centred where
    /// the original line is.
    pub fn build(&self, t: &Texture, title: Option<&str>) -> Option<HiRes> {
        if !Self::recognise(t) {
            return None;
        }
        let s = SCALE;
        let (w, h) = (t.width * s, LINES.last()?.1.next_multiple_of(8) * s);
        // Start from the original, enlarged; every word is then redrawn.
        let mut out: Vec<u32> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| t.texels[((y / s) * t.width + x / s) as usize])
            .collect();
        for (i, &(y0, y1, words)) in LINES.iter().enumerate() {
            for (k, &(x0, x1, text)) in words.iter().enumerate() {
                match title {
                    // The game draws the whole line as one sprite: the
                    // new words take its three words' place.
                    Some(new) if i == 0 && k == 0 => self.word(t, &mut out, w, (0, y0, TITLE_X1, y1), new, true),
                    Some(_) if i == 0 && k < 3 => {}
                    _ => self.word(t, &mut out, w, (x0, y0, x1, y1), text, false),
                }
            }
        }
        let tid = title.map_or(0, |n| {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            n.hash(&mut h);
            h.finish() & 0xffff_ffff_0000
        });
        Some(HiRes {
            id: t.id ^ 0x776f_7264_0000_0000 ^ s as u64 ^ tid,
            width: w,
            height: h,
            texels: out,
            levels: Default::default(),
        })
    }

    /// `natural`: keep the text's own width (squeezed only if it would not
    /// fit), centred in the original's ink; otherwise fit it to that ink.
    fn word(&self, t: &Texture, out: &mut [u32], w: u32, (x0, y0, x1, y1): (u32, u32, u32, u32), text: &str, natural: bool) {
        let s = SCALE as f32;
        let px = |x: u32, y: u32| rgba(t.texels[(y * t.width + x) as usize]);
        // Colours: the solid texels, split into the light fill and, if the
        // word has one, its dark outline.
        let max_a = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).map(|(x, y)| px(x, y)[3]).fold(0.0, f32::max);
        if max_a == 0.0 {
            return;
        }
        let lum = |c: [f32; 4]| c[0].max(c[1]).max(c[2]);
        let solid: Vec<(u32, u32, [f32; 4])> = (y0..y1)
            .flat_map(|y| (x0..x1).map(move |x| (x, y)))
            .map(|(x, y)| (x, y, px(x, y)))
            .filter(|c| c.2[3] >= max_a * 0.5)
            .collect();
        let max_l = solid.iter().map(|c| lum(c.2)).fold(0.0, f32::max);
        let fill: Vec<_> = solid.iter().filter(|c| lum(c.2) >= max_l * 0.55).collect();
        let dark: Vec<_> = solid.iter().filter(|c| lum(c.2) < max_l * 0.35).collect();
        let mean = |v: &[&(u32, u32, [f32; 4])]| {
            let mut m = [0f32; 4];
            for c in v {
                for (a, b) in m.iter_mut().zip(c.2) {
                    *a += b;
                }
            }
            m.map(|x| x / v.len().max(1) as f32)
        };
        let mut fill_all = mean(&fill);
        // Alpha is the word's full strength everywhere (the solid texels'
        // own alphas vary with antialiasing and would show as stripes).
        fill_all[3] = max_a;
        let row_fill: Vec<[f32; 4]> = (y0..y1)
            .map(|y| {
                let r: Vec<_> = fill.iter().copied().filter(|c| c.1 == y).collect();
                if r.len() >= 2 {
                    let mut m = mean(&r);
                    m[3] = max_a;
                    m
                } else {
                    fill_all
                }
            })
            .collect();
        let outlined = dark.len() * 5 > fill.len();
        let mut out_col = mean(&dark);
        if natural && outlined {
            // The reworded start line: a darker, fuller outline so it reads
            // against the busy picture behind it (the game's own was faint).
            out_col = [out_col[0] * 0.4, out_col[1] * 0.4, out_col[2] * 0.4, max_a];
        }
        // The outline is a soft dark rim about a texel wide (the game's
        // word has shading inside the letters too, so the rim cannot be
        // measured from the dark area alone).
        let r = if outlined && natural { 1.3 } else if outlined { 0.9 } else { 0.0 };

        // The fill's box: the solid ink, less the outline.
        let rows: Vec<u32> = (y0..y1).filter(|&y| (x0..x1).any(|x| px(x, y)[3] >= max_a * 0.5)).collect();
        let cols: Vec<u32> = (x0..x1).filter(|&x| (y0..y1).any(|y| px(x, y)[3] >= max_a * 0.5)).collect();
        let (Some(&top), Some(&bot), Some(&left), Some(&right)) = (rows.first(), rows.last(), cols.first(), cols.last()) else {
            return;
        };
        let top = top as f32 + r;
        let base = bot as f32 + 1.0 - r;
        let (left, right) = (left as f32 + r, right as f32 + 1.0 - r);
        let cap = (base - top) * s;
        if cap < 4.0 {
            return;
        }

        // Lay the word out at its natural width: capitals (first letter of
        // each word) at cap height, the rest as small capitals.
        let hb = self.font.glyph_id('H').with_scale(PxScale::from(1000.0));
        let hh = self.font.outline_glyph(hb).map(|g| g.px_bounds().height()).unwrap_or(700.0);
        let size = |height: f32| 1000.0 * height / hh;
        let mut glyphs = Vec::new();
        let mut x = 0f32;
        let mut prev_space = true;
        for ch in text.chars() {
            if ch == ' ' {
                x += self.font.as_scaled(PxScale::from(size(cap))).h_advance(self.font.glyph_id(' '));
                prev_space = true;
                continue;
            }
            let big = prev_space && ch.is_uppercase();
            prev_space = false;
            let sz = size(if big { cap } else { cap * SMALL_CAPS });
            let up = ch.to_uppercase().next().unwrap_or(ch);
            let id = self.font.glyph_id(up);
            glyphs.push((id, sz, x));
            x += self.font.as_scaled(PxScale::from(sz)).h_advance(id);
        }
        // Natural ink extent, then squeeze or stretch to the box.
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for &(id, sz, gx) in &glyphs {
            if let Some(g) = self.font.outline_glyph(id.with_scale_and_position(sz, ab_glyph::point(gx, 0.0))) {
                lo = lo.min(g.px_bounds().min.x);
                hi = hi.max(g.px_bounds().max.x);
            }
        }
        if hi <= lo {
            return;
        }
        let fit = (right - left) * s / (hi - lo);
        let sx = if natural { fit.min(1.0) } else { fit };
        let (bw, bh) = (w as usize, out.len() / w as usize);
        let ox = if natural { (left + right) * 0.5 * s - (lo + hi) * 0.5 * sx } else { left * s - lo * sx };
        let oy = base * s;
        let pad = (r * s).ceil() as i32 + 2;
        let (cx0, cy0) = ((left * s) as i32 - pad, (top * s) as i32 - (cap * 0.3) as i32 - pad);
        let (cw, chh) = (((right - left) * s) as i32 + 2 * pad, (cap * 1.6) as i32 + 2 * pad);
        let mut cov = vec![0f32; (cw * chh) as usize];
        for &(id, sz, gx) in &glyphs {
            let scale = PxScale { x: sz * sx, y: sz };
            let Some(g) = self.font.outline_glyph(id.with_scale_and_position(scale, ab_glyph::point(ox + gx * sx, oy))) else {
                continue;
            };
            let b = g.px_bounds();
            g.draw(|gx, gy, v| {
                let x = b.min.x as i32 + gx as i32 - cx0;
                let y = b.min.y as i32 + gy as i32 - cy0;
                if x >= 0 && y >= 0 && x < cw && y < chh {
                    let c = &mut cov[(y * cw + x) as usize];
                    *c = (*c + v).min(1.0);
                }
            });
        }
        let (cwu, chu) = (cw as usize, chh as usize);
        let ring = if outlined {
            let grown = super::thicken(&cov, cwu, chu, (r * s * 0.6).round() as usize);
            blur(&grown, cwu, chu, (r * s * 0.5).round() as usize)
        } else {
            Vec::new()
        };
        // Clear the original word, then write the new one.
        for y in y0 * SCALE..y1 * SCALE {
            for x in x0 * SCALE..x1 * SCALE {
                let o = &mut out[(y * w + x) as usize];
                *o &= 0x00ff_ffff;
            }
        }
        for y in 0..chu {
            for x in 0..cwu {
                let (tx, ty) = (cx0 + x as i32, cy0 + y as i32);
                if tx < (x0 * SCALE) as i32 || ty < (y0 * SCALE) as i32 || tx >= (x1 * SCALE) as i32 || ty >= (y1 * SCALE) as i32 {
                    continue;
                }
                let (tx, ty) = (tx as usize, ty as usize);
                if tx >= bw || ty >= bh {
                    continue;
                }
                let f = cov[y * cwu + x];
                let row = ((ty as u32 / SCALE).clamp(y0, y1 - 1) - y0) as usize;
                let fc = row_fill[row];
                let c = if outlined {
                    let o = ring[y * cwu + x].max(f);
                    if o <= 0.0 {
                        [fc[0], fc[1], fc[2], 0.0]
                    } else {
                        let k = f / o;
                        let mut c = [0f32; 4];
                        for i in 0..3 {
                            c[i] = fc[i] * k + out_col[i] * (1.0 - k);
                        }
                        c[3] = (fc[3] * f + out_col[3] * (o - f)).min(255.0);
                        c
                    }
                } else {
                    [fc[0], fc[1], fc[2], fc[3] * f]
                };
                out[ty * bw + tx] = pack(c);
            }
        }
    }
}

/// Box blur of radius `r` (horizontal then vertical), for soft outlines.
pub(super) fn blur(g: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    if r == 0 {
        return g.to_vec();
    }
    let n = (2 * r + 1) as f32;
    let mut a = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let lo = x.saturating_sub(r);
            let hi = (x + r).min(w - 1);
            a[y * w + x] = (lo..=hi).map(|k| g[y * w + k]).sum::<f32>() / n;
        }
    }
    let mut b = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let lo = y.saturating_sub(r);
            let hi = (y + r).min(h - 1);
            b[y * w + x] = (lo..=hi).map(|k| a[k * w + x]).sum::<f32>() / n;
        }
    }
    b
}
