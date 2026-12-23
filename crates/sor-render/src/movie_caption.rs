//! Captions that are part of a movie's picture, drawn as text instead.
//!
//! One movie, `IMAGE1/0001` (the wolf in the forest before the first camp),
//! has two captions painted into its 512x160 fields: grey letters eight
//! lines tall with a black rim. Blown up they are blocky, and the HD pack's
//! upscaler turns them into scribble. The other movies have none.
//!
//! While a caption shows, the painted letters are filled in from the picture
//! around them ([`clean`]) and the same words are drawn from the game's PC
//! font at the resolution of the frame ([`Art`]), at the same place and with
//! the same fades. Movies "PS2 way" keeps the picture as it is on the disc.
//!
//! Places are in field pixels (512x160), times in pictures (29.97 a second)
//! counted from 0; the second field of a picture is half a picture later.

use ab_glyph::{point, Font, FontRef, Glyph, PxScale, ScaleFont};

static FONT_TTF: &[u8] = include_bytes!("../assets/fonts/Belleza-Regular.ttf");

const FIELD_W: f32 = 512.0;
const FIELD_H: f32 = 160.0;
/// How wide a field pixel is, against its height, on the screen: the field
/// covers 512 x 160 of a 512 x 224 picture shown at 4:3.
const PIXEL_ASPECT: f32 = (4.0 / 3.0) * (224.0 / 512.0);
/// Letter size (the font's em) in field lines.
const EM: f32 = 11.5;
/// Text colour, 0..1: near white, a little warm.
pub(crate) const INK: [f32; 3] = [0.90, 0.88, 0.83];

struct Line {
    text: &'static str,
    /// Centre and baseline.
    x: f32,
    y: f32,
}

/// `at` rising from 0 to 1 over `up` and falling over `down`.
struct Fade {
    up: [f32; 2],
    down: [f32; 2],
}

impl Fade {
    fn at(&self, t: f32) -> f32 {
        let ramp = |r: [f32; 2]| ((t - r[0]) / (r[1] - r[0])).clamp(0.0, 1.0);
        ramp(self.up).min(1.0 - ramp(self.down))
    }
}

pub(crate) struct Caption {
    movie: (u8, u16),
    lines: &'static [Line],
    text: Fade,
    /// The painted lines with their rims: x0, y0, x1, y1 (exclusive).
    painted: &'static [[usize; 4]],
    /// When they are filled in: every picture with a trace of them, eased
    /// in and out over pictures that have none.
    fill: Fade,
}

static CAPTIONS: [Caption; 2] = [
    Caption {
        movie: (1, 1),
        lines: &[Line { text: "A Few Days Earlier", x: 254.5, y: 88.5 }],
        text: Fade { up: [62.0, 72.0], down: [137.0, 148.0] },
        painted: &[[158, 78, 352, 91], [223, 91, 278, 94]],
        fill: Fade { up: [40.0, 48.0], down: [152.0, 158.0] },
    },
    Caption {
        movie: (1, 1),
        lines: &[
            Line { text: "Northeastern section of the Roman Province.", x: 252.5, y: 88.5 },
            Line { text: "Close to the Germanian borderlands.", x: 252.5, y: 102.5 },
        ],
        text: Fade { up: [161.0, 173.0], down: [281.0, 292.0] },
        painted: &[[21, 78, 485, 91], [64, 91, 442, 104]],
        fill: Fade { up: [154.0, 160.0], down: [294.0, 300.0] },
    },
];

/// The caption shown in field `n` (`2 x picture + half`) and how strongly.
pub(crate) fn showing(movie: (u8, u16), n: u32) -> Option<(usize, f32)> {
    let t = n as f32 / 2.0;
    CAPTIONS.iter().enumerate().filter(|(_, c)| c.movie == movie).map(|(i, c)| (i, c.text.at(t))).find(|c| c.1 > 0.0)
}

/// Luma and chroma planes of one field, at any size.
pub(crate) struct Planes {
    pub size: [u32; 2],
    pub chroma: [u32; 2],
    pub y: Vec<u8>,
    pub cb: Vec<u8>,
    pub cr: Vec<u8>,
}

/// Field `n` without its painted captions; `None` when it has none.
pub(crate) fn clean(movie: (u8, u16), n: u32, size: [u32; 2], chroma: [u32; 2], planes: [&[u8]; 3]) -> Option<Planes> {
    let t = n as f32 / 2.0;
    let todo: Vec<(&Caption, f32)> =
        CAPTIONS.iter().filter(|c| c.movie == movie).map(|c| (c, c.fill.at(t))).filter(|c| c.1 > 0.0).collect();
    let len = |s: [u32; 2]| (s[0] * s[1]) as usize;
    if todo.is_empty() || planes[0].len() < len(size) || planes[1].len() < len(chroma) || planes[2].len() < len(chroma) {
        return None;
    }
    let mut p = Planes {
        size,
        chroma,
        y: planes[0][..len(size)].to_vec(),
        cb: planes[1][..len(chroma)].to_vec(),
        cr: planes[2][..len(chroma)].to_vec(),
    };
    for (c, k) in todo {
        std::thread::scope(|s| {
            s.spawn(|| fill(&mut p.cb, chroma, c.painted, k));
            s.spawn(|| fill(&mut p.cr, chroma, c.painted, k));
            fill(&mut p.y, size, c.painted, k);
        });
    }
    Some(p)
}

/// Replaces the boxes of one plane by a smooth surface through the picture
/// around them, by the fraction `k`. The surface is solved on the field's
/// own 512x160 grid whatever the plane's size, so it costs the same for an
/// HD frame.
fn fill(plane: &mut [u8], size: [u32; 2], boxes: &[[usize; 4]], k: f32) {
    let (w, h) = (size[0] as usize, size[1] as usize);
    // The boxes' surroundings, two cells wide.
    let edge = |i: usize, max: bool| boxes.iter().map(|b| b[i]).reduce(|a, b| if max { a.max(b) } else { a.min(b) }).unwrap_or(0);
    let (gx, gy) = (edge(0, false).saturating_sub(2), edge(1, false).saturating_sub(2));
    let (gw, gh) = ((edge(2, true) + 2).min(FIELD_W as usize) - gx, (edge(3, true) + 2).min(FIELD_H as usize) - gy);
    let mut hole = vec![false; gw * gh];
    for b in boxes {
        for y in b[1]..b[3] {
            hole[(y - gy) * gw + b[0] - gx..(y - gy) * gw + b[2] - gx].fill(true);
        }
    }
    let (sx, sy) = (w as f32 / FIELD_W, h as f32 / FIELD_H);
    // A cell's mean over the plane's pixels in it.
    let span = |c: usize, s: f32, max: usize| {
        let a = ((c as f32 * s) as usize).min(max - 1);
        (a, (((c + 1) as f32 * s) as usize).clamp(a + 1, max))
    };
    let mut v = vec![0f32; gw * gh];
    for y in 0..gh {
        let (y0, y1) = span(gy + y, sy, h);
        for x in 0..gw {
            if hole[y * gw + x] {
                continue;
            }
            let (x0, x1) = span(gx + x, sx, w);
            let sum: u32 = (y0..y1).map(|r| plane[r * w + x0..r * w + x1].iter().map(|&p| u32::from(p)).sum::<u32>()).sum();
            v[y * gw + x] = sum as f32 / ((y1 - y0) * (x1 - x0)) as f32;
        }
    }
    // Start from a straight line between the cells above and below each gap
    // (the boxes are far wider than tall), then relax to the smooth surface.
    for x in 0..gw {
        let mut y = 0;
        while y < gh {
            if !hole[y * gw + x] {
                y += 1;
                continue;
            }
            let a = y - 1;
            let b = (y..gh).find(|&r| !hole[r * gw + x]).unwrap_or(gh - 1);
            let (va, vb) = (v[a * gw + x], v[b * gw + x]);
            for r in y..b {
                v[r * gw + x] = va + (vb - va) * (r - a) as f32 / (b - a) as f32;
            }
            y = b;
        }
    }
    // A field pixel's neighbours above and below are further away.
    let (across, down) = (1.0 / (PIXEL_ASPECT * PIXEL_ASPECT), 1.0);
    for _ in 0..12 {
        for y in 1..gh - 1 {
            for x in 1..gw - 1 {
                let i = y * gw + x;
                if hole[i] {
                    let m = ((v[i - 1] + v[i + 1]) * across + (v[i - gw] + v[i + gw]) * down) / (2.0 * (across + down));
                    v[i] += (m - v[i]) * 1.4;
                }
            }
        }
    }
    // Back into the plane, the edge of the boxes soft over one cell. Rows
    // of the grid are widened to the plane's columns first, then mixed.
    let (x0, x1) = ((gx as f32 * sx) as usize, (((gx + gw) as f32 * sx) as usize).min(w));
    let (y0, y1) = ((gy as f32 * sy) as usize, (((gy + gh) as f32 * sy) as usize).min(h));
    let cell = |p: usize, s: f32, g: usize, n: usize| {
        let f = ((p as f32 + 0.5) / s - 0.5 - g as f32).clamp(0.0, (n - 1) as f32);
        let i = (f as usize).min(n - 2);
        (i, f - i as f32)
    };
    let columns: Vec<(usize, f32)> = (x0..x1).map(|x| cell(x, sx, gx, gw)).collect();
    // (value, how much of the box) for each of the plane's columns.
    let widen = |row: usize| -> Vec<(f32, f32)> {
        let (v, m) = (&v[row * gw..(row + 1) * gw], &hole[row * gw..(row + 1) * gw]);
        let one = |b: bool| if b { 1.0 } else { 0.0 };
        columns.iter().map(|&(i, f)| (v[i] + (v[i + 1] - v[i]) * f, one(m[i]) + (one(m[i + 1]) - one(m[i])) * f)).collect()
    };
    let mut at = usize::MAX;
    let (mut above, mut below) = (Vec::new(), Vec::new());
    for y in y0..y1 {
        let (cy, fy) = cell(y, sy, gy, gh);
        if cy != at {
            above = if at.wrapping_add(1) == cy { std::mem::take(&mut below) } else { widen(cy) };
            below = widen(cy + 1);
            at = cy;
        }
        for ((o, a), b) in plane[y * w + x0..y * w + x1].iter_mut().zip(&above).zip(&below) {
            // Full strength wherever the letters can be: the soft edge lies
            // outside the boxes.
            let s = ((a.1 + (b.1 - a.1) * fy) * 2.0).min(1.0) * k;
            let v = a.0 + (b.0 - a.0) * fy;
            let was = f32::from(*o);
            *o = (was + (v - was) * s + 0.5) as u8;
        }
    }
}

/// A caption drawn for a movie rectangle of one size.
pub(crate) struct Art {
    pub caption: usize,
    /// The movie rectangle it was drawn for, in pixels.
    pub movie: [u32; 2],
    /// Where it goes in the movie, 0..1: x0, y0, x1, y1.
    pub uv: [f32; 4],
    pub size: [u32; 2],
    /// Coverage of the letters, and of the dark halo behind them.
    pub ink: Vec<u8>,
    pub halo: Vec<u8>,
}

/// Draws caption `caption` for a movie shown `movie` pixels large.
pub(crate) fn draw(caption: usize, movie: [u32; 2]) -> Option<Art> {
    let font = FontRef::try_from_slice(FONT_TTF).ok()?;
    let lines = CAPTIONS.get(caption)?.lines;
    let (kx, ky) = (movie[0] as f32 / FIELD_W, movie[1] as f32 / FIELD_H);
    // Letters keep their shape on the screen, not in the frame's pixels.
    let scale = PxScale { x: EM * kx / PIXEL_ASPECT, y: EM * ky };
    let f = font.as_scaled(scale);
    let mut glyphs: Vec<Glyph> = Vec::new();
    let mut half = 0f32;
    for l in lines {
        let start = glyphs.len();
        let (mut x, mut last) = (0.0, None);
        for c in l.text.chars() {
            let id = f.glyph_id(c);
            x += last.map_or(0.0, |p| f.kern(p, id));
            glyphs.push(id.with_scale_and_position(scale, point(x, l.y * ky)));
            x += f.h_advance(id);
            last = Some(id);
        }
        for g in &mut glyphs[start..] {
            g.position.x += l.x * kx - x / 2.0;
        }
        half = half.max(x / 2.0);
    }
    let (rx, ry) = ((scale.x * 0.05).max(1.0), (scale.y * 0.05).max(1.0));
    let (mx, my) = (rx * 8.0, ry * 8.0);
    let (first, last) = (lines.first()?, lines.last()?);
    let x0 = (first.x * kx - half - mx).max(0.0).floor();
    let y0 = (first.y * ky - f.ascent() - my).max(0.0).floor();
    let x1 = (first.x * kx + half + mx).min(movie[0] as f32).ceil();
    let y1 = (last.y * ky - f.descent() + my).min(movie[1] as f32).ceil();
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let mut ink = vec![0u8; w * h];
    for g in glyphs {
        let Some(o) = font.outline_glyph(g) else { continue };
        let b = o.px_bounds();
        o.draw(|gx, gy, c| {
            let (x, y) = (b.min.x - x0 + gx as f32, b.min.y - y0 + gy as f32);
            if x >= 0.0 && y >= 0.0 && (x as usize) < w && (y as usize) < h {
                let p = &mut ink[y as usize * w + x as usize];
                *p = p.saturating_add((c * 255.0 + 0.5) as u8);
            }
        });
    }
    let mut halo = ink.clone();
    for _ in 0..3 {
        blur(&mut halo, w, h, rx as usize, ry as usize);
    }
    for p in &mut halo {
        *p = (u32::from(*p) * 5 / 2).min(215) as u8;
    }
    let (mw, mh) = (movie[0] as f32, movie[1] as f32);
    Some(Art { caption, movie, uv: [x0 / mw, y0 / mh, x1 / mw, y1 / mh], size: [w as u32, h as u32], ink, halo })
}

/// Box blur, `rx` and `ry` pixels to each side.
fn blur(p: &mut [u8], w: usize, h: usize, rx: usize, ry: usize) {
    let mut line = Vec::new();
    let mut run = |p: &mut [u8], start: usize, step: usize, n: usize, r: usize| {
        line.clear();
        line.extend((0..n).map(|i| p[start + i * step]));
        let at = |i: usize| line.get(i).map_or(0, |&v| u32::from(v));
        let mut sum: u32 = (0..r).map(at).sum();
        for i in 0..n {
            sum += at(i + r);
            p[start + i * step] = (sum / (2 * r as u32 + 1)) as u8;
            if i >= r {
                sum -= at(i - r);
            }
        }
    };
    for y in 0..h {
        run(p, y * w, 1, w, rx);
    }
    for x in 0..w {
        run(p, x, w, h, ry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOVIE: (u8, u16) = (1, 1);

    #[test]
    fn captions_show_when_the_painted_ones_do() {
        let at = |picture: u32| showing(MOVIE, picture * 2);
        assert!(at(30).is_none());
        assert_eq!(at(100), Some((0, 1.0)));
        assert!(at(155).is_none());
        assert_eq!(at(230), Some((1, 1.0)));
        assert!(at(293).is_none());
        assert!(showing((1, 0), 200).is_none());
        // The painted letters are gone in every picture new ones show in.
        for n in 0..700 {
            if let Some((i, _)) = showing(MOVIE, n) {
                assert_eq!(CAPTIONS[i].fill.at(n as f32 / 2.0), 1.0, "field {n}");
            }
        }
    }

    /// Letters painted on a slope of grey vanish, at the disc's size and the
    /// HD pack's, and nothing outside the boxes changes.
    #[test]
    fn painted_letters_are_filled_in() {
        for s in [[512usize, 160usize], [1536, 960]] {
            let grey = |x: usize, y: usize| (40 + x * 60 / s[0] + y * 80 / s[1]) as u8;
            let (kx, ky) = (s[0] / 512, s[1] / 160);
            let mut y = Vec::new();
            for r in 0..s[1] {
                for c in 0..s[0] {
                    let (fx, fy) = (c / kx, r / ky);
                    let letter = CAPTIONS[1].painted.iter().any(|b| fx > b[0] && fx + 1 < b[2] && fy > b[1] && fy + 1 < b[3]);
                    y.push(if letter { if fx % 3 == 0 { 90 } else { 3 } } else { grey(c, r) });
                }
            }
            let c = vec![128u8; s[0] * s[1] / 4];
            let size = [s[0] as u32, s[1] as u32];
            let half = [size[0] / 2, size[1] / 2];
            assert!(clean(MOVIE, 700, size, half, [&y, &c, &c]).is_none());
            let p = clean(MOVIE, 460, size, half, [&y, &c, &c]).unwrap();
            for r in 0..s[1] {
                for x in 0..s[0] {
                    let (got, want) = (p.y[r * s[0] + x], grey(x, r));
                    assert!(got.abs_diff(want) <= 4, "{s:?} {x},{r}: {got}, not {want}");
                }
            }
            assert!(p.cb == c && p.cr == c);
        }
    }

    #[test]
    fn captions_fit_the_picture() {
        for movie in [[512, 160], [1920, 1028], [4096, 1280]] {
            for i in 0..CAPTIONS.len() {
                let a = draw(i, movie).unwrap();
                // Inside what a 16:9 screen shows of the movie (it crops the
                // sides by about 5%).
                assert!(a.uv[0] > 0.05 && a.uv[2] < 0.95 && a.uv[3] < 0.75, "{:?}", a.uv);
                assert!(a.ink.iter().any(|&v| v > 200));
                assert!(a.halo.iter().any(|&v| v > 100));
                // Nothing cut off at the edges.
                let w = a.size[0] as usize;
                assert!(a.ink[..w].iter().chain(&a.ink[a.ink.len() - w..]).all(|&v| v == 0));
            }
        }
    }
}
