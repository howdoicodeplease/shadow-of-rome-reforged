//! Crisp words inside the game's pictures.
//!
//! Besides its font sheets the game has words painted into pictures: the
//! pause menu's headings, the Game Over reasons, the race's "LAP" and
//! "BATTLE", the travel map's name plates, the titles on full-screen
//! pictures, and a few fonts of its own for chapter titles and results.
//! `textpic.txt` lists them: for each picture its words, and for each
//! letter the box its ink fills, measured by fitting the vector font to
//! the game's own letters. This draws those letters several times larger
//! in the same boxes:
//!
//! - the picture is enlarged (from a texture pack's or the 16:9 version
//!   when there is one);
//! - the old letters are painted out with what surrounds them;
//! - the new letters go on in the old ones' own colours, taken from the
//!   middle of their strokes, so gold stays shaded gold.
//!
//! A picture is known by its pattern of texels whatever its palette
//! ([`pattern`]); any other texture is left alone. The sprites stay the
//! game's.

use sor_fast::HashMap;
use std::sync::OnceLock;

use ab_glyph::{Font, FontRef, PxScale};

use crate::prompts::{PromptSet, PromptSwap, Slot};

use super::words::{blur, pack, rgba};
use super::{thicken, HiRes};

/// The faces (SIL OFL 1.1; licences next to the files).
static CINZEL_500: &[u8] = include_bytes!("../assets/fonts/Cinzel-Medium.ttf");
static CINZEL_700: &[u8] = include_bytes!("../assets/fonts/Cinzel-Bold.ttf");
static CINZEL_900: &[u8] = include_bytes!("../assets/fonts/Cinzel-Black.ttf");
static GROT: &[u8] = include_bytes!("../assets/fonts/Grot-Regular.ttf");
static SERIF: &[u8] = include_bytes!("../assets/fonts/CrimsonText-SemiBold.ttf");

/// The pictures and their letters (see [`parse`]).
static LIST: &str = include_str!("textpic.txt");

/// How a word stands out from what is behind it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Look {
    /// A shape in the alpha of a clear sheet.
    Ink,
    /// Light letters with a dark edge or shadow on a clear sheet.
    Sheet,
    /// Light letters on a picture.
    Light,
    /// Dark letters on a picture.
    Dark,
    /// One colour throughout, on a picture as light as the letters.
    Flat,
    /// Raised letters with a side and a shadow: a bonus game's logo.
    Logo(Relief),
}

/// How a logo's letters stand up from its picture. Lengths in texels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Relief {
    /// Where the letters' sides reach, and their colour.
    side: (f32, f32),
    side_colour: [f32; 3],
    /// Width of the soft shadow round the sides, and its strength.
    shadow: (f32, f32),
    /// Width of the sloping rim, how much its lit side lightens and its
    /// other side darkens, and where the light comes from.
    rim: f32,
    lit: f32,
    dim: f32,
    light: (f32, f32),
    /// A glow round the letters: its width (0: none) and colour. Such
    /// letters are one colour from side to side.
    glow: (f32, [f32; 3]),
}

/// Survival, The Labyrinth, Chariots of Ire, The Big Escape.
const GOLD: Relief = Relief { side: (2.0, 1.5), side_colour: [26.0, 32.0, 24.0], shadow: (3.0, 0.7), rim: 2.0, lit: 0.10, dim: 0.35, light: (-0.6, -0.8), glow: (0.0, [0.0; 3]) };
const SILVER: Relief = Relief { side: (-2.5, 3.0), side_colour: [22.0, 22.0, 24.0], shadow: (3.0, 0.7), rim: 1.6, lit: 0.75, dim: 0.3, light: (0.3, -0.95), glow: (0.0, [0.0; 3]) };
const SAND: Relief = Relief { side: (-2.0, 2.0), side_colour: [104.0, 92.0, 56.0], shadow: (1.5, 0.4), rim: 1.4, lit: 0.4, dim: 0.2, light: (0.5, -0.85), glow: (0.0, [0.0; 3]) };
const FIRE: Relief = Relief { side: (-1.5, 3.0), side_colour: [8.0, 3.0, 2.0], shadow: (0.5, 0.3), rim: 1.8, lit: 0.0, dim: 0.45, light: (0.0, 1.0), glow: (5.0, [196.0, 142.0, 92.0]) };

/// One word: a rectangle holding it and nothing else of note, and its
/// letters.
#[derive(Debug, Clone)]
struct Word {
    look: Look,
    /// Weight added to the face's strokes, in texels on each side.
    bold: f32,
    /// Width of the dark outline in texels (0: none).
    ring: f32,
    face: Face,
    area: [u32; 4],
    /// Character and ink box (left, top, right, bottom) in texels.
    glyphs: Vec<(char, [f32; 4])>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Face {
    Medium,
    Bold,
    Black,
    Serif,
    Sans,
    /// The plain face of the control pages.
    Grot,
}

/// One picture.
#[derive(Debug)]
pub(crate) struct Pic {
    /// The runtime texture id it was measured from, and its [`pattern`]
    /// (0: one palette of several that each show a part of the picture, so
    /// known by its id alone).
    id: u64,
    pattern: u64,
    size: (u32, u32),
    words: Vec<Word>,
    /// Boxes that name or show a controller button.
    pads: Vec<(Slot, [u32; 4])>,
    /// Little raised plates with a word on them.
    tags: Vec<([u32; 4], String)>,
}

/// Reads the list: `pic ID PATTERN WxH`, then its words, `word LOOK RING
/// BOLD FACE X0 Y0 X1 Y1`, each followed by its letters as `CHAR X0 Y0 X1 Y1`; `BUTTON X0 Y0
/// X1 Y1` for each controller button; and `tag X0 Y0 X1 Y1 TEXT`.
fn parse(list: &str) -> Vec<Pic> {
    let mut pics: Vec<Pic> = Vec::new();
    for line in list.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
        let mut f = line.split_ascii_whitespace();
        match f.next() {
            Some("pic") => {
                let mut hex = || u64::from_str_radix(f.next().expect("hash"), 16).expect("hash");
                let (id, pattern) = (hex(), hex());
                let (w, h) = f.next().and_then(|s| s.split_once('x')).expect("size");
                let size = (w.parse().expect("width"), h.parse().expect("height"));
                pics.push(Pic { id, pattern, size, words: Vec::new(), pads: Vec::new(), tags: Vec::new() });
            }
            Some("word") => {
                let look = match f.next() {
                    Some("ink") => Look::Ink,
                    Some("sheet") => Look::Sheet,
                    Some("light") => Look::Light,
                    Some("dark") => Look::Dark,
                    Some("flat") => Look::Flat,
                    Some("gold") => Look::Logo(GOLD),
                    Some("silver") => Look::Logo(SILVER),
                    Some("sand") => Look::Logo(SAND),
                    Some("fire") => Look::Logo(FIRE),
                    o => panic!("look {o:?}"),
                };
                let ring = f.next().and_then(|v| v.parse().ok()).expect("ring");
                let bold = f.next().and_then(|v| v.parse().ok()).expect("bold");
                let face = match f.next() {
                    Some("500") => Face::Medium,
                    Some("700") => Face::Bold,
                    Some("900") => Face::Black,
                    Some("serif") => Face::Serif,
                    Some("sans") => Face::Sans,
                    Some("grot") => Face::Grot,
                    o => panic!("face {o:?}"),
                };
                let area = std::array::from_fn(|_| f.next().and_then(|v| v.parse().ok()).expect("area"));
                let mut glyphs = Vec::new();
                while let Some(c) = f.next() {
                    let ch = c.chars().next().expect("letter");
                    glyphs.push((ch, std::array::from_fn(|_| f.next().and_then(|v| v.parse().ok()).expect("box"))));
                }
                pics.last_mut().expect("a pic line first").words.push(Word { look, ring, bold, face, area, glyphs });
            }
            Some(b) => {
                let area = std::array::from_fn(|_| f.next().and_then(|v| v.parse().ok()).expect("area"));
                let pic = pics.last_mut().expect("a pic line first");
                let slot = match b {
                    "tag" => {
                        pic.tags.push((area, f.next().expect("text").to_string()));
                        continue;
                    }
                    "l1" => Slot::L1,
                    "r1" => Slot::R1,
                    "cross" => Slot::Cross,
                    "circle" => Slot::Circle,
                    "square" => Slot::Square,
                    "triangle" => Slot::Triangle,
                    o => panic!("textpic.txt: {o}"),
                };
                pic.pads.push((slot, area));
            }
            None => {}
        }
    }
    pics
}

fn pics() -> &'static [Pic] {
    static PICS: OnceLock<Vec<Pic>> = OnceLock::new();
    PICS.get_or_init(|| parse(LIST))
}

/// A hash of which texels are alike, whatever their colours: each colour
/// counts as the number of colours seen before it. A picture keeps its
/// pattern when the game draws it with another palette. `None` for a
/// picture of more than 256 colours.
pub(crate) fn pattern(texels: &[u32]) -> Option<u64> {
    let mut seen: HashMap<u32, u8> = HashMap::new();
    let (mut last, mut n) = (None, 0u8);
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &t in texels {
        if last != Some(t) {
            let next = seen.len();
            n = match seen.get(&t) {
                Some(&n) => n,
                None => {
                    let k = u8::try_from(next).ok()?;
                    seen.insert(t, k);
                    k
                }
            };
            last = Some(t);
        }
        h = (h ^ u64::from(n)).wrapping_mul(0x0100_0000_01b3);
    }
    Some(h)
}

impl Pic {
    /// Whether its copy depends on the button icons in use.
    pub(crate) fn has_pads(&self) -> bool {
        !self.pads.is_empty()
    }
}

/// The listed picture that a `w` x `h` texture is, if any.
pub(crate) fn find(id: u64, w: u32, h: u32, texels: &[u32]) -> Option<&'static Pic> {
    let mut sized = pics().iter().filter(|p| p.size == (w, h)).peekable();
    sized.peek()?;
    if let Some(p) = pics().iter().find(|p| p.id == id && p.size == (w, h)) {
        return Some(p);
    }
    let k = pattern(texels).filter(|k| *k != 0)?;
    sized.find(|p| p.pattern == k)
}

/// Copy pixels per texel: enough for 4K, where the sheets' texels reach
/// about 5.5 pixels across, and the full-screen pictures' 5.6 by 4.8.
fn scale(size: (u32, u32)) -> u32 {
    if size.0 * size.1 > 256 * 512 { 5 } else { 8 }
}

/// An image to enlarge: a texture pack's or a 16:9 version of a picture.
pub(crate) struct Base<'a> {
    pub width: u32,
    pub height: u32,
    pub texels: &'a [u32],
    /// It shows more at the sides, at the same height (a 16:9 version),
    /// rather than the same picture.
    pub wide: bool,
}

/// A premultiplied colour (alpha 0..1, colour 0..255 times alpha).
type Px = [f32; 4];

fn premul(c: u32) -> Px {
    let [r, g, b, a] = rgba(c);
    let a = a / 128.0;
    [r * a, g * a, b * a, a]
}

fn straight(c: Px) -> u32 {
    let k = if c[3] > 1e-4 { 1.0 / c[3] } else { 0.0 };
    pack([c[0] * k, c[1] * k, c[2] * k, c[3] * 128.0])
}

fn mix(a: Px, b: Px, k: f32) -> Px {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// A texel-sized image read with bilinear filtering.
struct Img {
    w: usize,
    h: usize,
    px: Vec<Px>,
}

impl Img {
    /// At (`x`, `y`) in texels, texel centres at half.
    fn at(&self, x: f32, y: f32) -> Px {
        let (fx, fy) = ((x - 0.5).clamp(0.0, (self.w - 1) as f32), (y - 0.5).clamp(0.0, (self.h - 1) as f32));
        let (x0, y0) = (fx as usize, fy as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let p = |x: usize, y: usize| self.px[y * self.w + x];
        mix(mix(p(x0, y0), p(x1, y0), fx.fract()), mix(p(x0, y1), p(x1, y1), fx.fract()), fy.fract())
    }
}

fn font(f: Face) -> FontRef<'static> {
    let data = match f {
        Face::Medium => CINZEL_500,
        Face::Bold => CINZEL_700,
        Face::Black => CINZEL_900,
        Face::Serif => SERIF,
        Face::Grot => GROT,
        Face::Sans => super::FONT_TTF,
    };
    FontRef::try_from_slice(data).expect("bundled font")
}

/// The word's letters as coverage over its area grown by `pad` texels,
/// `s` pixels per texel.
fn letters(font: &FontRef, word: &Word, origin: (f32, f32), size: (usize, usize), s: f32) -> Vec<f32> {
    let (w, h) = size;
    let mut cov = vec![0f32; w * h];
    let r = (word.bold * s).round().max(0.0);
    for &(ch, b) in &word.glyphs {
        // The added weight stays inside the measured box.
        let k = r / s;
        let b = if b[2] - b[0] > 4.0 * k && b[3] - b[1] > 4.0 * k { [b[0] + k, b[1] + k, b[2] - k, b[3] - k] } else { b };
        let id = font.glyph_id(ch);
        let Some(probe) = font.outline_glyph(id.with_scale(PxScale::from(1000.0))) else { continue };
        // The font's exact outline box: `px_bounds` is rounded out.
        let ob = probe.px_bounds();
        let scale = PxScale { x: 1000.0 * (b[2] - b[0]) * s / ob.width(), y: 1000.0 * (b[3] - b[1]) * s / ob.height() };
        let Some(g) = font.outline_glyph(id.with_scale(scale)) else { continue };
        let g0 = g.px_bounds();
        let (px, py) = ((b[0] - origin.0) * s, (b[1] - origin.1) * s);
        let g = font.outline_glyph(id.with_scale_and_position(scale, ab_glyph::point(px - g0.min.x, py - g0.min.y))).unwrap_or(g);
        let gb = g.px_bounds();
        // The face's Q has a longer tail than the game's: the part under
        // the line is shortened to end inside the word's area.
        let line = (font.outline_glyph(id.with_scale(scale)).map_or(0.0, |g| -g.px_bounds().min.y) + py) as i64;
        let (end, room) = (gb.max.y as i64, ((word.area[3] as f32 - 1.0 - origin.1) * s) as i64);
        let tail = if ch == 'Q' && end > room && room > line { (room - line) as f32 / (end - line) as f32 } else { 1.0 };
        g.draw(|x, y, v| {
            let (x, mut y) = (gb.min.x as i64 + i64::from(x), gb.min.y as i64 + i64::from(y));
            if y > line {
                y = line + ((y - line) as f32 * tail) as i64;
            }
            if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                let c = &mut cov[y as usize * w + x as usize];
                *c = if tail < 1.0 { c.max(v.min(1.0)) } else { (*c + v).min(1.0) };
            }
        });
    }
    if r > 0.0 {
        cov = blur(&thicken(&cov, w, h, r as usize), w, h, 1);
    }
    cov
}

/// `cov` averaged over `s` x `s` blocks.
fn shrink(cov: &[f32], w: usize, h: usize, s: usize) -> Vec<f32> {
    let (lw, lh) = (w / s, h / s);
    let mut out = vec![0f32; lw * lh];
    for (y, row) in cov.chunks_exact(w).enumerate().take(lh * s) {
        for (x, v) in row.iter().enumerate().take(lw * s) {
            out[y / s * lw + x / s] += v;
        }
    }
    out.iter_mut().for_each(|v| *v /= (s * s) as f32);
    out
}

/// Fills the texels of `img` where `hole` from the ones around, ring by
/// ring from the edge in, then evens out the filled part.
fn paint_out(img: &mut Img, hole: &[bool]) {
    let (w, h) = (img.w, img.h);
    let mut known: Vec<bool> = hole.iter().map(|h| !h).collect();
    let around = |i: usize| {
        let (x, y) = ((i % w) as i64, (i / w) as i64);
        [(-1, 0, 1.0), (1, 0, 1.0), (0, -1, 1.0), (0, 1, 1.0), (-1, -1, 0.7), (1, -1, 0.7), (-1, 1, 0.7), (1, 1, 0.7f32)]
            .into_iter()
            .filter(move |(dx, dy, _)| x + dx >= 0 && y + dy >= 0 && x + dx < w as i64 && y + dy < h as i64)
            .map(move |(dx, dy, k)| ((y + dy) as usize * w + (x + dx) as usize, k))
    };
    let mean = |px: &[Px], known: &[bool], i: usize| {
        let (mut c, mut n) = ([0f32; 4], 0f32);
        for (j, k) in around(i).filter(|&(j, _)| known[j]) {
            for q in 0..4 {
                c[q] += px[j][q] * k;
            }
            n += k;
        }
        (n > 0.0).then(|| c.map(|v| v / n))
    };
    let mut left: Vec<usize> = (0..w * h).filter(|&i| hole[i]).collect();
    let filled = left.clone();
    while !left.is_empty() {
        let new: Vec<(usize, Px)> = left.iter().filter_map(|&i| Some((i, mean(&img.px, &known, i)?))).collect();
        if new.is_empty() {
            // Nothing but letters: clear.
            left.iter().for_each(|&i| img.px[i] = [0.0; 4]);
            return;
        }
        for (i, c) in new {
            img.px[i] = c;
            known[i] = true;
        }
        left.retain(|&i| !known[i]);
    }
    for _ in 0..24 {
        for &i in &filled {
            if let Some(c) = mean(&img.px, &known, i) {
                img.px[i] = c;
            }
        }
    }
}

/// The value below which the share `q` of `v` lies.
fn part_of(mut v: Vec<f32>, q: f32) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f32::total_cmp);
    v[((v.len() - 1) as f32 * q) as usize]
}

/// The colour of the letters over the word's area: the original texels
/// that are surely letter (covered by the new strokes, and of the letters'
/// lightness rather than the edge's or the background's), spread to the
/// rest. `ink`: the alpha of an ink sheet's letters.
fn fill(src: &Img, cov: &[f32], look: Look, ink: f32) -> Img {
    let (w, h) = (src.w, src.h);
    let light: Vec<f32> = src.px.iter().map(|c| if look == Look::Ink { c[3] * 255.0 } else { c[0].max(c[1]).max(c[2]) }).collect();
    let on = |q: f32| part_of(light.iter().zip(cov).filter(|(_, c)| **c > 0.5).map(|(l, _)| *l).collect(), q);
    let step = |v: f32, a: f32, b: f32| ((v - a) / (b - a)).clamp(0.0, 1.0);
    let sure: Vec<f32> = match look {
        // The middle of the strokes alone.
        Look::Logo(_) => {
            let edge = thicken(&cov.iter().map(|c| 1.0 - c).collect::<Vec<_>>(), w, h, 2);
            edge.iter().map(|e| (1.0 - e).max(0.02)).collect()
        }
        Look::Flat => cov.iter().map(|c| if *c > 0.9 { 1.0 } else { 0.01 }).collect(),
        Look::Dark => {
            let (lo, hi) = (on(0.2), part_of(light.clone(), 0.7));
            light.iter().map(|&l| 1.0 - step(l, lo + (hi - lo) * 0.2, lo + (hi - lo) * 0.5 + 1.0)).collect()
        }
        _ => {
            let hi = on(0.8);
            light.iter().map(|&l| step(l, hi * 0.5, hi * 0.85 + 1e-3)).collect()
        }
    };
    let most = cov.iter().copied().fold(0.0, f32::max).max(1e-3);
    let weight: Vec<f32> = cov.iter().zip(sure).map(|(c, t)| ((c / most - 0.3) / 0.7).clamp(0.0, 1.0) * t * t).collect();
    if look == Look::Flat {
        // One colour throughout: the middle value, as the background shows
        // between the strokes.
        let c: Px = std::array::from_fn(|q| part_of(src.px.iter().zip(cov).filter(|(_, k)| **k > 0.9 * most).map(|(p, _)| p[q]).collect(), 0.5));
        return Img { w, h, px: vec![c; w * h] };
    }
    if matches!(look, Look::Logo(r) if r.glow.0 > 0.0) {
        let mut rows: Vec<(Px, f32)> = (0..h)
            .map(|y| {
                let near = y.saturating_sub(2)..(y + 3).min(h);
                let mut c = [0f32; 4];
                let mut n = 0f32;
                for i in near.start * w..near.end * w {
                    (0..4).for_each(|q| c[q] += src.px[i][q] * weight[i].powi(2));
                    n += weight[i].powi(2);
                }
                (c.map(|v| v / n.max(1e-6)), n)
            })
            .collect();
        // Rows with hardly a letter take the nearest one that has.
        for y in (0..h.saturating_sub(1)).rev() {
            if rows[y].1 < 1.0 {
                rows[y] = rows[y + 1];
            }
        }
        for y in 1..h {
            if rows[y].1 < 1.0 {
                rows[y] = rows[y - 1];
            }
        }
        return Img { w, h, px: (0..w * h).map(|i| rows[i / w].0).collect() };
    }
    // Where no letter texel is near: their mean.
    let all = weight.iter().sum::<f32>().max(1e-6);
    let mean: Px = std::array::from_fn(|q| src.px.iter().zip(&weight).map(|(p, k)| p[q] * k).sum::<f32>() / all);
    let steps: &[(i64, f32)] = &[(2, 0.05), (4, 0.05), (10, 0.05)];
    let mut out = vec![[0f32; 4]; w * h];
    let mut have = vec![0f32; w * h];
    // Near texels first; further ones where there are none near.
    for &(r, floor) in steps {
        for i in 0..w * h {
            if have[i] >= 0.6 {
                continue;
            }
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            let (mut c, mut n) = ([0f32; 4], 0f32);
            for yy in (y - r).max(0)..=(y + r).min(h as i64 - 1) {
                for xx in (x - r).max(0)..=(x + r).min(w as i64 - 1) {
                    let d = ((xx - x).pow(2) + (yy - y).pow(2)) as f32 / (r * r) as f32;
                    let j = yy as usize * w + xx as usize;
                    let k = weight[j] * (-2.0 * d).exp();
                    for q in 0..4 {
                        c[q] += src.px[j][q] * k;
                    }
                    n += k;
                }
            }
            if n > floor && n > have[i] {
                out[i] = c.map(|v| v / n);
                have[i] = n;
            }
        }
    }
    for (o, n) in out.iter_mut().zip(&have) {
        if *n <= 0.0 {
            *o = mean;
        }
        if look == Look::Ink && o[3] > 0.0 {
            // Thin strokes never reach the ink's full alpha.
            let k = ink / o[3];
            *o = o.map(|v| v * k);
        }
    }
    Img { w, h, px: out }
}

/// A logo word's sides, shadow and sloping rim, `s` pixels per texel.
struct Raised {
    side: Vec<f32>,
    shadow: Vec<f32>,
    glow: Vec<f32>,
    /// How far the rim faces the light, -1..1 (0: level or no letter).
    slope: Vec<f32>,
}

fn raise(cov: &[f32], w: usize, h: usize, r: Relief, s: f32) -> Raised {
    let (dx, dy) = (r.side.0 * s, r.side.1 * s);
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as i64;
    let mut side = cov.to_vec();
    for n in 1..=steps {
        let k = n as f32 / steps as f32;
        let (ox, oy) = ((dx * k).round() as i64, (dy * k).round() as i64);
        for y in 0..h as i64 {
            let from = y - oy;
            if from < 0 || from >= h as i64 {
                continue;
            }
            for x in ox.max(0)..(w as i64 + ox).min(w as i64) {
                let v = cov[(from * w as i64 + x - ox) as usize];
                let o = &mut side[(y * w as i64 + x) as usize];
                *o = o.max(v);
            }
        }
    }
    let soft = |c: &[f32], r: f32| blur(&blur(c, w, h, (r * 0.5).round().max(1.0) as usize), w, h, (r * 0.5).round().max(1.0) as usize);
    let shadow = soft(&thicken(&side, w, h, (r.shadow.0 * s * 0.4) as usize), r.shadow.0 * s).into_iter().map(|v| v * r.shadow.1).collect();
    let glow = if r.glow.0 > 0.0 { soft(&thicken(&side, w, h, (r.glow.0 * s * 0.35) as usize), r.glow.0 * s * 0.8) } else { vec![0.0; w * h] };
    // The blurred letters stand as a height: its slope is the rim's.
    let high = soft(cov, r.rim * s);
    let slope = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            if cov[i] <= 0.0 || x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                return 0.0;
            }
            let (gx, gy) = (high[i + 1] - high[i - 1], high[i + w] - high[i - w]);
            // Uphill away from the light: lit.
            (-(gx * r.light.0 + gy * r.light.1) * r.rim * s * 0.9).clamp(-1.0, 1.0)
        })
        .collect();
    Raised { side, shadow, glow, slope }
}

/// A raised plate with a word on it, `s` pixels per texel, in the colours
/// of the one in `src` at `area`: a light upper edge, dark lower and right
/// ones, and the word with a shadow.
fn draw_tag(out: &mut [u32], w: usize, src: &Img, area: [u32; 4], text: &str, s: usize) {
    let [x0, y0, x1, y1] = area.map(|v| v as usize);
    let at = |x: usize, y: usize| src.px[y * src.w + x];
    let (plate, top, right, low) = (at(x0 + 1, y0 + 5), at(x0 + 6, y0), at(x1 - 1, y0 + 5), at(x0 + 6, y1));
    let low = if y1 < src.h && low[3] > 0.5 { low } else { mix(plate, right, 0.5) };
    // The stem of the N, and the shade above the word.
    let (ink, shade) = (at(x0 + 4, y0 + 6), mix(plate, [0.0, 0.0, 0.0, plate[3]], 0.45));
    let (tw, th) = ((x1 - x0) * s, (y1 - y0) * s);
    let n = text.chars().count().max(1) as f32;
    // The word: from 4 texels in, 7 high, the letters as wide as they are.
    let f = font(Face::Grot);
    let wide = |c: char| f.outline_glyph(f.glyph_id(c).with_scale(100.0)).map_or(1.0, |g| g.px_bounds().width());
    let sum: f32 = text.chars().map(wide).sum();
    let (left, room, gap) = (4.0, (x1 - x0) as f32 - 7.5, 1.0);
    let k = (room - gap * (n - 1.0)) / sum.max(1.0);
    let mut x = left;
    let glyphs = text
        .chars()
        .map(|c| {
            let b = [x, 2.3, x + wide(c) * k, 9.6];
            x = b[2] + gap;
            (c, b)
        })
        .collect();
    let word = Word { look: Look::Ink, bold: 0.35, ring: 0.0, face: Face::Grot, area: [0, 0, x1 as u32 - x0 as u32, y1 as u32 - y0 as u32], glyphs };
    let cov = letters(&f, &word, (0.0, 0.0), (tw, th), s as f32);
    for y in 0..th {
        for x in 0..tw {
            let mut c = if y < s { top } else if x + s >= tw { right } else if y + s * 2 / 3 >= th { low } else { plate };
            let from = |d: usize| if x >= d && y >= d { cov[(y - d) * tw + x - d] } else { 0.0 };
            c = mix(c, shade, from(s * 3 / 4));
            c = mix(c, ink, cov[y * tw + x]);
            out[(y0 * s + y) * w + x0 * s + x] = straight(c);
        }
    }
}

/// The alpha (0..1) of the letters among `a`: that of their strongest
/// texels.
fn full_ink(a: Vec<f32>) -> f32 {
    let top = a.iter().copied().fold(0.0, f32::max);
    part_of(a.into_iter().filter(|v| *v > top * 0.6).collect(), 0.9)
}

/// The copy of `texels` (the picture `pic`) with its words redrawn, from
/// `base` when there is a better version of the rest.
pub(crate) fn build(pic: &Pic, id: u64, texels: &[u32], base: Option<Base>, set: Option<&PromptSet>) -> HiRes {
    let s = scale(pic.size);
    let (tw, th) = pic.size;
    let rows = th;
    // A 16:9 version has the picture in its middle, at its own height.
    let (cw, side) = match &base {
        Some(b) if b.wide => {
            let w = (b.width as f32 * th as f32 / b.height as f32).round();
            (w, (w - tw as f32) / 2.0)
        }
        _ => (tw as f32, 0.0),
    };
    let (w, h) = ((cw * s as f32).round() as usize, (rows * s) as usize);
    let own = Img { w: tw as usize, h: th as usize, px: texels.iter().map(|&c| premul(c)).collect() };
    let better = base.as_ref().map(|b| Img { w: b.width as usize, h: b.height as usize, px: b.texels.iter().map(|&c| premul(c)).collect() });
    let big = better.as_ref().unwrap_or(&own);
    let (kx, ky) = (big.w as f32 / w as f32, big.h as f32 / h as f32);
    let mut out = vec![0u32; w * h];
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    std::thread::scope(|sc| {
        let band = h.div_ceil(threads);
        for (n, part) in out.chunks_mut(band * w).enumerate() {
            sc.spawn(move || {
                for (i, o) in part.iter_mut().enumerate() {
                    let (x, y) = (i % w, n * band + i / w);
                    *o = straight(big.at((x as f32 + 0.5) * kx, (y as f32 + 0.5) * ky));
                }
            });
        }
    });

    // Every word's letters are painted out before any is drawn: areas may
    // overlap.
    const PAD: u32 = 6;
    let mut clean = Img { w: own.w, h: own.h, px: own.px.clone() };
    let mut hole = vec![false; own.w * own.h];
    let mut cleared = hole.clone();
    let mut drawn = Vec::new();
    // The letters of a font sheet are words of one letter and share an ink.
    let alphas = |w: &Word| -> Vec<f32> {
        let [x0, y0, x1, y1] = w.area;
        (y0..y1.min(th)).flat_map(|y| (x0..x1.min(tw)).map(move |x| (y * tw + x) as usize)).map(|i| own.px[i][3]).collect()
    };
    let single: Vec<&Word> = pic.words.iter().filter(|w| w.look == Look::Ink && w.glyphs.len() == 1).collect();
    let sheet_ink = full_ink(single.iter().flat_map(|w| alphas(w)).collect());
    let is_font = single.len() > 20;
    let font_colour: Px = {
        let strong: Vec<Px> = own.px.iter().copied().filter(|p| is_font && p[3] >= sheet_ink * 0.9).collect();
        std::array::from_fn(|q| strong.iter().map(|p| p[q]).sum::<f32>() / strong.len().max(1) as f32)
    };
    for word in &pic.words {
        let [x0, y0, x1, y1] = word.area;
        let (x0, y0, x1, y1) = (x0.saturating_sub(PAD), y0.saturating_sub(PAD), (x1 + PAD).min(tw), (y1 + PAD).min(th));
        let (lw, lh) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let (hw, hh) = (lw * s as usize, lh * s as usize);
        let cov = letters(&font(word.face), word, (x0 as f32, y0 as f32), (hw, hh), s as f32);
        let low = shrink(&cov, hw, hh, s as usize);
        // On a clear sheet the word's whole area goes; on a picture, what
        // the letters may have touched.
        if matches!(word.look, Look::Ink | Look::Sheet) {
            for y in word.area[1]..word.area[3].min(th) {
                let row = (y * tw) as usize;
                clean.px[row + word.area[0] as usize..row + word.area[2].min(tw) as usize].fill([0.0; 4]);
                cleared[row + word.area[0] as usize..row + word.area[2].min(tw) as usize].fill(true);
            }
        }
        let reach = match word.look {
            Look::Ink | Look::Sheet => 0,
            Look::Logo(r) => (r.side.0.abs().max(r.side.1) + r.shadow.0).round() as usize + 1,
            _ => (2.0 + word.ring).round() as usize,
        };
        let grown = if reach > 0 { thicken(&low, lw, lh, reach) } else { vec![0.0; lw * lh] };
        for y in 0..lh {
            for x in 0..lw {
                if grown[y * lw + x] > 0.04 {
                    hole[(y0 as usize + y) * own.w + x0 as usize + x] = true;
                }
            }
        }
        // And what is left of the old letters where the new ones differ.
        if matches!(word.look, Look::Light | Look::Dark) && word.ring == 0.0 {
            let light = |c: Px| c[0].max(c[1]).max(c[2]) * if word.look == Look::Dark { -1.0 } else { 1.0 };
            let [ax0, ay0, ax1, ay1] = word.area.map(|v| v as usize);
            let (aw, ah) = (ax1 - ax0, ay1 - ay0);
            let l: Vec<f32> = (0..aw * ah).map(|i| light(own.px[(ay0 + i / aw) * own.w + ax0 + i % aw])).collect();
            let least = if word.look == Look::Dark { 0.4 } else { 0.28 };
            let (bg, hi) = (part_of(l.clone(), 0.35), part_of(l.clone(), 0.93));
            let old: Vec<f32> = l.iter().map(|&v| if v > bg + (hi - bg) * least { 1.0 } else { 0.0 }).collect();
            for (i, v) in thicken(&old, aw, ah, 1).into_iter().enumerate() {
                if v > 0.0 {
                    hole[(ay0 + i / aw) * own.w + ax0 + i % aw] = true;
                }
            }
        }
        let part: Vec<Px> = (0..lw * lh).map(|i| own.px[(y0 as usize + i / lw) * own.w + x0 as usize + i % lw]).collect();
        let ink = if word.glyphs.len() == 1 { sheet_ink } else { full_ink(alphas(word)) };
        let colour = if is_font {
            Img { w: 1, h: 1, px: vec![font_colour] }
        } else {
            fill(&Img { w: lw, h: lh, px: part }, &low, word.look, ink)
        };
        drawn.push((word, x0, y0, hw, hh, cov, colour));
    }
    paint_out(&mut clean, &hole);
    let gone = Img { w: own.w, h: own.h, px: hole.iter().zip(&cleared).map(|(&h, &c)| if h || c { [1.0; 4] } else { [0.0; 4] }).collect() };
    let sf = s as f32;
    for y in 0..h {
        for x in 0..tw as usize * s as usize {
            let (tx, ty) = ((x as f32 + 0.5) / sf, (y as f32 + 0.5) / sf);
            let k = gone.at(tx, ty)[0];
            if k > 0.0 {
                let xx = x + (side * sf).round() as usize;
                if xx < w {
                    let o = &mut out[y * w + xx];
                    // Fully the painted-out picture from the hole's edge in.
                    *o = straight(mix(premul(*o), clean.at(tx, ty), (k * 2.0).min(1.0)));
                }
            }
        }
    }
    for (word, x0, y0, hw, hh, cov, colour) in drawn {
        let relief = match word.look {
            Look::Logo(r) => Some(raise(&cov, hw, hh, r, sf)),
            _ => None,
        };
        let ring = (word.ring > 0.0).then(|| {
            let r = (word.ring * sf).round() as usize;
            blur(&thicken(&cov, hw, hh, r), hw, hh, (r / 4).max(1))
        });
        for y in 0..hh {
            for x in 0..hw {
                let f = cov[y * hw + x];
                let o = ring.as_ref().map_or(0.0, |r| r[y * hw + x]);
                let (shade, wall, glow) = relief.as_ref().map_or((0.0, 0.0, 0.0), |r| (r.shadow[y * hw + x], r.side[y * hw + x], r.glow[y * hw + x]));
                if f <= 0.0 && o <= 0.0 && shade <= 0.0 && wall <= 0.0 && glow <= 0.0 {
                    continue;
                }
                let (xx, yy) = (x0 as usize * s as usize + x + (side * sf).round() as usize, y0 as usize * s as usize + y);
                if xx >= w || yy >= h {
                    continue;
                }
                let p = &mut out[yy * w + xx];
                let mut c = colour.at((x as f32 + 0.5) / sf, (y as f32 + 0.5) / sf);
                let mut v = premul(*p);
                if let (Some(r), Look::Logo(l)) = (&relief, word.look) {
                    let a = v[3];
                    let [gr, gg, gb] = l.glow.1;
                    v = mix(v, [gr * a, gg * a, gb * a, a], glow * 0.75);
                    v = mix(v, [0.0, 0.0, 0.0, a], shade);
                    let [sr, sg, sb] = l.side_colour;
                    v = mix(v, [sr * a, sg * a, sb * a, a], wall);
                    let k = r.slope[y * hw + x];
                    let to = if k > 0.0 { 240.0 * a } else { 0.0 };
                    c = mix(c, [to, to, to, a], if k > 0.0 { k * l.lit } else { -k * l.dim });
                }
                if o > 0.0 {
                    // On a picture the game's edge is a soft shade.
                    let k = if word.look == Look::Flat { 0.5 } else { 1.0 };
                    v = mix(v, [0.0, 0.0, 0.0, c[3]], o * k);
                }
                *p = straight(mix(v, c, f));
            }
        }
    }
    for (area, text) in pic.tags.iter().filter(|_| side == 0.0) {
        draw_tag(&mut out, w, &own, *area, text, s as usize);
    }
    if let Some(set) = set {
        for &(slot, [x0, y0, x1, y1]) in &pic.pads {
            let (bw, bh) = (((x1 - x0) * s) as usize, ((y1 - y0) * s) as usize);
            let icon = PromptSwap::icon(set, slot, bw as u32, bh as u32);
            for (i, c) in icon.into_iter().enumerate() {
                let (x, y) = ((x0 * s) as usize + i % bw, (y0 * s) as usize + i / bw);
                let a = c[3];
                out[y * w + x] = straight([c[0] * 255.0 * a, c[1] * 255.0 * a, c[2] * 255.0 * a, a]);
            }
        }
    }
    let kind = base.as_ref().map_or(0, |b| 1 + u64::from(b.wide));
    HiRes { id: id ^ 0x7069_6374_0000_0000 ^ (kind << 8) ^ u64::from(s) ^ set.filter(|_| !pic.pads.is_empty()).map_or(0, |s| s.id().rotate_left(29)), width: w as u32, height: h as u32, texels: out, levels: Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_reads_and_its_letters_fit() {
        assert!(pics().len() > 20);
        for p in pics() {
            assert!(!p.words.is_empty() || !p.pads.is_empty(), "{:x} has nothing", p.id);
            for w in &p.words {
                let f = font(w.face);
                assert!(w.area[0] < w.area[2] && w.area[1] < w.area[3] && w.area[2] <= p.size.0 && w.area[3] <= p.size.1, "{:x} {:?}", p.id, w.area);
                for (c, b) in &w.glyphs {
                    assert!(f.outline_glyph(f.glyph_id(*c).with_scale(100.0)).is_some(), "{c}");
                    assert!(b[0] < b[2] && b[1] < b[3], "{:x} {c} {b:?}", p.id);
                }
            }
        }
    }

    #[test]
    fn a_pattern_ignores_the_palette() {
        let a = [1u32, 1, 2, 3, 1];
        assert_eq!(pattern(&a), pattern(&a.map(|v| 0x8000_0000 | v * 77)));
        assert_ne!(pattern(&a), pattern(&[1, 1, 2, 3, 2]));
        assert!(pattern(&(0..300).collect::<Vec<u32>>()).is_none());
    }

    /// Redraws exported pictures for checking by eye: SOR_TEXT_PICS = a
    /// folder of `<id>_<w>x<h>.rgba` (RGBA8, alpha to 0x80), with a 16:9
    /// version as `<id>_<w>x<h>.wide`. Writes `<name>.<w>x<h>.hires`.
    #[test]
    #[ignore]
    fn redraw_exported_pictures() {
        let dir = std::env::var("SOR_TEXT_PICS").expect("SOR_TEXT_PICS");
        let read = |p: &std::path::Path| -> Vec<u32> { std::fs::read(p).expect("file").chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect() };
        for e in std::fs::read_dir(&dir).expect("folder").flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "rgba" || e == "wide")) {
            let name = e.file_stem().unwrap().to_str().unwrap().to_string();
            let (id, size) = name.split_once('_').unwrap();
            let (w, h) = size.split_once('x').unwrap();
            let (w, h): (u32, u32) = (w.parse().unwrap(), h.parse().unwrap());
            let id = u64::from_str_radix(id, 16).unwrap();
            let texels = read(&e.with_extension("rgba"));
            let listed = pics().iter().find(|p| p.id == id).expect("listed");
            let by = if listed.pattern == 0 { id } else { 0 };
            let pic = find(by, w, h, &texels).unwrap_or_else(|| panic!("{name} is not known by its pattern"));
            assert_eq!(pic.id, id);
            let wide = (e.extension().unwrap() == "wide").then(|| read(&e));
            let t0 = std::time::Instant::now();
            let base = wide.as_ref().map(|t| Base { width: t.len() as u32 / h, height: h, texels: t, wide: true });
            let r = build(pic, id, &texels, base, std::env::var_os("SOR_TEXT_PADS").map(|_| PromptSet::playstation()).as_ref());
            println!("{name} {:.0} ms", t0.elapsed().as_secs_f32() * 1000.0);
            let raw: Vec<u8> = r.texels.iter().flat_map(|v| v.to_le_bytes()).collect();
            let kind = if wide.is_some() { "wide" } else { "own" };
            std::fs::write(std::path::Path::new(&dir).join(format!("{id:016x}.{kind}.{}x{}.hires", r.width, r.height)), raw).unwrap();
        }
    }
}
