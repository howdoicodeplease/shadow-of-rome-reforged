//! Crisp HUD words and numbers.
//!
//! The arena HUD's words ("Total", "Chain!", "Salvos!") and its digits are
//! pictures in two of the HUD's own textures, in the same Roman-capitals
//! style as the title menu: a light fill with a one-texel black outline,
//! the first capital larger and set lower than the rest, and old-style
//! figures. This redraws each of those letters and digits [`SCALE`] times
//! larger from Cinzel (SIL OFL; see `words`), each fitted to the box its
//! original fill occupies, with an outline of the same weight. The rest of
//! the texture (frames, bars, icons) is enlarged with bilinear filtering,
//! which matches how the GS samples the original. The sprites and their
//! texel rectangles stay the game's, so the HUD is laid out exactly as
//! before.
//!
//! A texture is recognised by the fill boxes of its letters, measured from
//! its pixels; anything else is left alone.

use ab_glyph::{Font, FontRef, PxScale};
use sor_gs::regs::psm;
use sor_gs::tex::Texture;

use super::words::{blur, pack, rgba};
use super::{thicken, HiRes, SCALE};

/// The face (SIL OFL 1.1; licence next to the file).
static FONT_TTF: &[u8] = include_bytes!("../assets/fonts/Cinzel-Bold.ttf");

/// One redrawn group: the rectangle it may draw in (the sprite's texel
/// rectangle, which holds nothing else), and its glyphs as fill boxes
/// (left, top, one past right, one past bottom) with their characters.
struct Group {
    area: (u32, u32, u32, u32),
    glyphs: &'static [(u32, u32, u32, u32, char)],
}

struct Sheet {
    width: u32,
    height: u32,
    groups: &'static [Group],
}

/// A digit: its 16x24 cell (cells run 1 to 5, then 6 to 0, from (48, 128))
/// and its fill box.
const fn digit(cell: u32, glyph: &'static [(u32, u32, u32, u32, char)]) -> Group {
    let (x, y) = (48 + 16 * (cell % 5), 128 + 24 * (cell / 5));
    Group { area: (x, y, x + 16, y + 24), glyphs: glyph }
}

/// The HUD sheet with "Salvos!" and the digits (256x256).
const SALVOS: Sheet = Sheet {
    width: 256,
    height: 256,
    groups: &[
        Group {
            area: (168, 24, 256, 56),
            glyphs: &[
                (171, 28, 183, 52, 'S'),
                (184, 32, 196, 48, 'A'),
                (198, 33, 208, 48, 'L'),
                (207, 32, 220, 48, 'V'),
                (219, 32, 233, 48, 'O'),
                (234, 32, 243, 48, 'S'),
                (247, 29, 250, 48, '!'),
            ],
        },
        digit(0, &[(53, 132, 59, 146, '1')]),
        digit(1, &[(67, 131, 77, 146, '2')]),
        digit(2, &[(84, 132, 93, 148, '3')]),
        digit(3, &[(99, 131, 110, 148, '4')]),
        digit(4, &[(115, 131, 126, 149, '5')]),
        digit(5, &[(51, 154, 60, 172, '6')]),
        digit(6, &[(67, 154, 77, 173, '7')]),
        digit(7, &[(83, 154, 92, 172, '8')]),
        digit(8, &[(98, 155, 110, 173, '9')]),
        digit(9, &[(115, 156, 126, 171, '0')]),
    ],
};

/// The HUD sheet with "Total" and "Chain!" (256x128).
const TOTAL: Sheet = Sheet {
    width: 256,
    height: 128,
    groups: &[
        Group {
            area: (200, 80, 256, 104),
            glyphs: &[
                (204, 82, 216, 102, 'T'),
                (215, 85, 226, 98, 'O'),
                (226, 86, 234, 98, 'T'),
                (234, 86, 243, 98, 'A'),
                (244, 86, 252, 98, 'L'),
            ],
        },
        Group {
            area: (192, 104, 256, 128),
            glyphs: &[
                (195, 106, 206, 126, 'C'),
                (208, 110, 218, 122, 'H'),
                (220, 110, 229, 122, 'A'),
                (231, 110, 235, 122, 'I'),
                (238, 110, 248, 122, 'N'),
                (251, 107, 254, 122, '!'),
            ],
        },
    ],
};

const SHEETS: [&Sheet; 2] = [&SALVOS, &TOTAL];

/// Outline width, in original texels (the game's is one texel, drawn hard
/// and then softened by bilinear filtering).
const RIM: f32 = 1.0;

/// Extra stroke weight, in original texels on each side (the game's
/// letters are heavier than Cinzel Bold).
const BOLD: f32 = 0.3;

/// How far the font's ink sits inside a measured fill box, in texels (the
/// box includes the fill's antialiased edge).
const INSET: f32 = 0.3;

pub struct HudSwap {
    font: FontRef<'static>,
}

impl Default for HudSwap {
    fn default() -> Self {
        Self::new()
    }
}

/// Light, solid texel: part of a letter's fill.
fn is_fill(c: u32) -> bool {
    let [r, g, b, a] = rgba(c);
    r.max(g).max(b) > 90.0 && a > 40.0
}

impl HudSwap {
    pub fn new() -> Self {
        HudSwap {
            font: FontRef::try_from_slice(FONT_TTF).expect("bundled font"),
        }
    }

    /// Which of the HUD sheets `t` is, if any: every glyph's fill reaches
    /// all four sides of its box.
    fn recognise(t: &Texture) -> Option<&'static Sheet> {
        if !matches!(t.tex0.psm(), psm::T8 | psm::T8H) {
            return None;
        }
        SHEETS.into_iter().find(|s| {
            s.width == t.width
                && s.height == t.height
                && s.groups.iter().all(|g| {
                    g.glyphs.iter().all(|&(x0, y0, x1, y1, _)| {
                        let fill = |x: u32, y: u32| is_fill(t.texels[(y * t.width + x) as usize]);
                        let row = |y: u32| (x0..x1).any(|x| fill(x, y));
                        let col = |x: u32| (y0..y1).any(|y| fill(x, y));
                        row(y0) && row(y1 - 1) && col(x0) && col(x1 - 1)
                    })
                })
        })
    }

    pub fn build(&self, t: &Texture) -> Option<HiRes> {
        let sheet = Self::recognise(t)?;
        let s = SCALE;
        let (w, h) = (t.width * s, t.height * s);
        let mut out = upscale_bilinear(t, s);
        for g in sheet.groups {
            self.group(t, &mut out, w, h, g);
        }
        Some(HiRes {
            id: t.id ^ 0x6875_6400_0000_0000 ^ s as u64,
            width: w,
            height: h,
            texels: out,
        })
    }

    fn group(&self, t: &Texture, out: &mut [u32], w: u32, _h: u32, g: &Group) {
        let s = SCALE as f32;
        let (ax0, ay0, ax1, ay1) = g.area;
        let px = |x: u32, y: u32| rgba(t.texels[(y * t.width + x) as usize]);
        let lum = |c: [f32; 4]| c[0].max(c[1]).max(c[2]);
        // Colours from the original: the fill row by row (the game's
        // letters are shaded top to bottom) and the outline.
        let cells: Vec<(u32, u32, [f32; 4])> = (ay0..ay1)
            .flat_map(|y| (ax0..ax1).map(move |x| (x, y)))
            .map(|(x, y)| (x, y, px(x, y)))
            .filter(|c| c.2[3] > 40.0)
            .collect();
        let max_l = cells.iter().map(|c| lum(c.2)).fold(0.0, f32::max);
        let max_a = cells.iter().map(|c| c.2[3]).fold(0.0, f32::max);
        if max_l <= 0.0 {
            return;
        }
        let mean = |v: &mut dyn Iterator<Item = [f32; 4]>| {
            let (mut m, mut n) = ([0f32; 4], 0usize);
            for c in v {
                for k in 0..4 {
                    m[k] += c[k];
                }
                n += 1;
            }
            (n > 0).then(|| m.map(|x| x / n as f32))
        };
        let bright = |c: &&(u32, u32, [f32; 4])| lum(c.2) >= max_l * 0.7;
        let all_fill = mean(&mut cells.iter().filter(bright).map(|c| c.2)).unwrap_or([255.0; 4]);
        // Rows are averaged over a few neighbours, so the shading stays a
        // smooth gradient.
        let row_fill: Vec<[f32; 3]> = (ay0..ay1)
            .map(|y| {
                let near = |c: &&(u32, u32, [f32; 4])| c.1 + 3 >= y && c.1 <= y + 3;
                let n = cells.iter().filter(bright).filter(near).count();
                let m = if n >= 4 { mean(&mut cells.iter().filter(bright).filter(near).map(|c| c.2)) } else { None };
                let m = m.unwrap_or(all_fill);
                [m[0], m[1], m[2]]
            })
            .collect();
        let dark = mean(&mut cells.iter().filter(|c| lum(c.2) < max_l * 0.12).map(|c| c.2)).unwrap_or([0.0; 4]);

        // Coverage of the new letters over the area, at high resolution.
        let (cw, chh) = (((ax1 - ax0) as f32 * s) as usize, ((ay1 - ay0) as f32 * s) as usize);
        let mut cov = vec![0f32; cw * chh];
        for &(x0, y0, x1, y1, ch) in g.glyphs {
            let id = self.font.glyph_id(ch);
            let Some(probe) = self.font.outline_glyph(id.with_scale(PxScale::from(1000.0))) else {
                continue;
            };
            let pb = probe.px_bounds();
            let (bx0, by0) = ((x0 as f32 + INSET - ax0 as f32) * s, (y0 as f32 + INSET - ay0 as f32) * s);
            let (bw, bh) = ((x1 - x0) as f32 - 2.0 * INSET, (y1 - y0) as f32 - 2.0 * INSET);
            let scale = PxScale {
                x: 1000.0 * bw * s / pb.width(),
                y: 1000.0 * bh * s / pb.height(),
            };
            let Some(gl) = self.font.outline_glyph(id.with_scale(scale)) else {
                continue;
            };
            let b = gl.px_bounds();
            // Place the ink box on the fill box (sub-pixel, through the
            // glyph position).
            let gl = self
                .font
                .outline_glyph(id.with_scale_and_position(scale, ab_glyph::point(bx0 - b.min.x, by0 - b.min.y)))
                .unwrap_or(gl);
            let b = gl.px_bounds();
            gl.draw(|gx, gy, v| {
                let x = b.min.x as i64 + gx as i64;
                let y = b.min.y as i64 + gy as i64;
                if x >= 0 && y >= 0 && (x as usize) < cw && (y as usize) < chh {
                    let c = &mut cov[y as usize * cw + x as usize];
                    *c = (*c + v).min(1.0);
                }
            });
        }
        let bold = (BOLD * s).round() as usize;
        if bold > 0 {
            cov = blur(&thicken(&cov, cw, chh, bold), cw, chh, 1);
        }
        let ring = blur(&thicken(&cov, cw, chh, (RIM * s).round() as usize), cw, chh, (RIM * s * 0.25).round() as usize);

        // Replace the area: transparent black, then the new letters.
        for y in 0..chh {
            for x in 0..cw {
                let (tx, ty) = (ax0 as usize * SCALE as usize + x, ay0 as usize * SCALE as usize + y);
                let f = cov[y * cw + x];
                let o = ring[y * cw + x].max(f);
                // Between row centres, blended (no bands).
                let fy = ((y as f32 + 0.5) / s - 0.5).clamp(0.0, (row_fill.len() - 1) as f32);
                let (r0, r1) = (fy.floor() as usize, (fy.ceil() as usize).min(row_fill.len() - 1));
                let fc: [f32; 3] = std::array::from_fn(|i| row_fill[r0][i] + (row_fill[r1][i] - row_fill[r0][i]) * fy.fract());
                let c = if o <= 0.0 {
                    [0.0; 4]
                } else {
                    let k = f / o;
                    let mut c = [0f32; 4];
                    for i in 0..3 {
                        c[i] = fc[i] * k + dark[i] * (1.0 - k);
                    }
                    c[3] = max_a * o;
                    c
                };
                out[ty * w as usize + tx] = pack(c);
            }
        }
    }
}

/// Enlarges `t` `s` times with bilinear filtering (texel centres, edges
/// clamped), as the GS would sample it.
fn upscale_bilinear(t: &Texture, s: u32) -> Vec<u32> {
    let (tw, th) = (t.width as usize, t.height as usize);
    let (w, h) = (tw * s as usize, th * s as usize);
    let src: Vec<[f32; 4]> = t.texels.iter().map(|&v| rgba(v)).collect();
    // Per output coordinate: the two source indices and the weight.
    let taps = |n: usize, len: usize| -> Vec<(usize, usize, f32)> {
        (0..n)
            .map(|i| {
                let u = (i as f32 + 0.5) / s as f32 - 0.5;
                let f = u.floor();
                let a = (f.max(0.0) as usize).min(len - 1);
                let b = ((f + 1.0).max(0.0) as usize).min(len - 1);
                (a, b, u - f)
            })
            .collect()
    };
    let (xs, ys) = (taps(w, tw), taps(h, th));
    let mut out = vec![0u32; w * h];
    for (y, &(y0, y1, fy)) in ys.iter().enumerate() {
        for (x, &(x0, x1, fx)) in xs.iter().enumerate() {
            let p = |xx: usize, yy: usize| src[yy * tw + xx];
            let (a, b, c, d) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
            let mut v = [0f32; 4];
            for k in 0..4 {
                let top = a[k] + (b[k] - a[k]) * fx;
                let bot = c[k] + (d[k] - c[k]) * fx;
                v[k] = top + (bot - top) * fy;
            }
            out[y * w + x] = pack(v);
        }
    }
    out
}
