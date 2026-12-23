//! The life-bar frame of the game's HUD, drawn in code at high resolution.
//!
//! The game draws its life bar from a 256x256 HUD sheet (GS page 0x1600):
//! a sword whose blade holds the bar (pommel, guard, blade, a slice the game
//! stretches to the player's maximum life, and the point), the item box
//! under it with scrolls on the left and a ring on the right, and the two
//! button bars. Its pieces sit in the sheet as they sit on screen.
//!
//! [`hires_sheet`] makes an 8x copy of the sheet: everything is the
//! original, smoothly enlarged, except the life-bar pieces ([`REDRAWN`]),
//! which are drawn again here as vector shapes (the same design, colours
//! and proportions), so they stay sharp at any resolution. The renderer
//! samples the copy in place of the sheet: the game still places every
//! piece, so the frame sits exactly where the game puts it.
//!
//! [`paint_sword`] draws the same sword on its own, any length (for the
//! other players' bars in local co-op, drawn by the PC).
//!
//! All shapes are given in sheet texels (the sheet's own coordinates).

mod blur;
pub mod coin;
mod sharpen;

pub use sharpen::sharpen;

use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Mask, Paint, PathBuilder, Pixmap, Point, Rect,
    Shader, SpreadMode, Stroke, LineCap, LineJoin, Transform,
};

/// The copy's size per sheet texel.
pub const SCALE: u32 = 8;
/// The sheet's size in texels.
pub const SHEET: u32 = 256;

/// Sheet rectangles (x0, y0, x1, y1, in texels) drawn here: the pieces the
/// game draws the life bar with (`classGAUGE::entry00_life_gauge`).
pub const REDRAWN: &[[u32; 4]] = &[
    // Pommel, guard and blade start; the blade slice; the point.
    [0, 0, 200, 24],
    // The thin rod between the two item slots.
    [8, 24, 16, 64],
    // The scroll's left edge.
    [16, 24, 24, 48],
    // The item box with its scrolls, beading and lower slot.
    [24, 24, 136, 88],
    // The ring and the scrolls round it.
    [136, 24, 160, 56],
    // The two button bars (square, cross).
    [136, 56, 232, 72],
];

/// Sheet rectangles sharpened with the item pictures on: the small
/// pictures and ticks. (The digits, words and button icons have their own redraws; the parchment
/// has no edges to sharpen.)
const PICTURES: &[[u32; 4]] = &[
    // A helmeted head, the red cross, the wreath, a column's foot.
    [240, 0, 256, 24],
    [232, 56, 256, 80],
    [0, 112, 40, 156],
    [48, 111, 72, 128],
    // The ticks.
    [128, 96, 256, 128],
];

/// Octavianus's item box (its left half; the game mirrors it), drawn here
/// with the pictures.
const SMALL_BOX: [u32; 4] = [64, 184, 128, 256];

/// FNV-1a of the sheet's texels inside [`REDRAWN`] (as the game's sheet
/// decodes them): the sheet is known by its life-bar art alone, so the
/// rest of the sheet may differ.
pub const LIFE_ART_HASH: u64 = 0x830e_5263_eba6_de2b;

/// FNV-1a of `texels` (row-major RGBA8, `SHEET` wide) inside [`REDRAWN`].
pub fn art_hash(texels: &[u32]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for r in REDRAWN {
        for y in r[1]..r[3] {
            for x in r[0]..r[2] {
                let v = texels.get((y * SHEET + x) as usize).copied().unwrap_or(0);
                for b in v.to_le_bytes() {
                    h ^= b as u64;
                    h = h.wrapping_mul(0x100_0000_01b3);
                }
            }
        }
    }
    h
}

/// Whether a `width` x `height` texture is the game's HUD sheet with the
/// life-bar art.
pub fn is_life_sheet(width: u32, height: u32, texels: &[u32]) -> bool {
    width == SHEET && height == SHEET && texels.len() == (SHEET * SHEET) as usize && art_hash(texels) == LIFE_ART_HASH
}

/// The 8x copy of the sheet (`SHEET * SCALE` square, RGBA8 as `u32`, alpha
/// in the GS range: 0x80 opaque). `base` is the sheet to enlarge for the
/// parts not drawn here (a texture pack's copy of any size, else the
/// game's own `texels`). `pictures`: its small pictures sharp too, and the
/// coin and Octavianus's item box drawn anew ([`sharpen`], [`coin`]).
pub fn hires_sheet(texels: &[u32], base: Option<(u32, u32, &[u32])>, pictures: bool) -> Vec<u32> {
    let n = SHEET * SCALE;
    let mut out = match base {
        Some((w, h, t)) if w > 0 && h > 0 && t.len() == (w * h) as usize => resample(t, w, h, n, n),
        _ => resample(texels, SHEET, SHEET, n, n),
    };
    if pictures {
        let sharp = sharpen(texels, SHEET, SHEET, base, SCALE);
        for r in PICTURES {
            for y in r[1] * SCALE..r[3] * SCALE {
                let row = (y * n + r[0] * SCALE) as usize..(y * n + r[2] * SCALE) as usize;
                out[row.clone()].copy_from_slice(&sharp[row]);
            }
        }
        coin::paint(&mut out, n, SCALE);
    }
    // Clear the redrawn pieces, then draw them.
    let redrawn = || REDRAWN.iter().chain(pictures.then_some(&SMALL_BOX));
    for r in redrawn() {
        for y in r[1] * SCALE..r[3] * SCALE {
            out[(y * n + r[0] * SCALE) as usize..(y * n + r[2] * SCALE) as usize].fill(0);
        }
    }
    let mut pm = Pixmap::new(n, n).expect("pixmap");
    let mut clip = Mask::new(n, n).expect("mask");
    let mut pb = PathBuilder::new();
    for r in redrawn() {
        pb.push_rect(Rect::from_ltrb(r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32).expect("rect"));
    }
    clip.fill_path(&pb.finish().expect("path"), FillRule::Winding, false, Transform::from_scale(SCALE as f32, SCALE as f32));
    let mut a = Art { pm: &mut pm, ts: Transform::from_scale(SCALE as f32, SCALE as f32), mask: Some(&clip) };
    a.gauge();
    if pictures {
        a.small_box();
    }
    grain(&mut pm, SCALE as f32);
    for (o, p) in out.iter_mut().zip(pm.pixels()) {
        if p.alpha() == 0 {
            continue;
        }
        // Premultiplied over the (cleared) background: straight colour.
        let c = p.demultiply();
        let a = (c.alpha() as u32 * 128 + 127) / 255;
        *o = c.red() as u32 | (c.green() as u32) << 8 | (c.blue() as u32) << 16 | a << 24;
    }
    out
}

/// A sword life bar on its own (pommel, guard, blade, point; no item
/// box), `w` x `h` pixels, the blade stretched to fit like the game
/// stretches it. `mirror` points it left (pommel on the right). Returns
/// premultiplied RGBA8 and where the fill goes: (x0, y0, x1, y1) in
/// pixels, the channel inside the blade.
pub fn paint_sword(w: u32, h: u32, mirror: bool) -> (Vec<u8>, [f32; 4]) {
    let (w, h) = (w.max(8), h.max(4));
    let mut pm = Pixmap::new(w, h).expect("pixmap");
    // Sheet rows 1.5-20.5 fill the height.
    let k = h as f32 / 19.0;
    let y = -1.5 * k;
    let hilt_w = 38.5 * k;
    let point_w = (198.6 - 172.5) * k;
    let blade_w = (w as f32 - hilt_w - point_w).max(k);
    // Hilt and point at their own shape; the blade stretched between.
    let kb = blade_w / (172.5 - 38.5);
    {
        let mut a = Art { pm: &mut pm, ts: Transform::from_row(kb, 0.0, 0.0, k, hilt_w - 38.5 * kb, y), mask: None };
        a.blade();
        a.ts = Transform::from_row(k, 0.0, 0.0, k, 0.0, y);
        a.hilt();
        a.ts = Transform::from_row(k, 0.0, 0.0, k, hilt_w + blade_w - 172.5 * k, y);
        a.point();
    }
    grain(&mut pm, k);
    let mut fill = [hilt_w + (42.0 - 38.5) * kb, y + 9.0 * k, hilt_w + blade_w, y + 16.0 * k];
    let mut px = pm.take();
    if mirror {
        for row in px.chunks_exact_mut((w * 4) as usize) {
            let n = row.len() / 4;
            for i in 0..n / 2 {
                for b in 0..4 {
                    row.swap(i * 4 + b, (n - 1 - i) * 4 + b);
                }
            }
        }
        fill = [w as f32 - fill[2], fill[1], w as f32 - fill[0], fill[3]];
    }
    (px, fill)
}

/// The width a [`paint_sword`] of height `h` needs for its hilt and point
/// (the blade comes on top).
pub fn sword_ends(h: u32) -> f32 {
    (38.5 + 198.6 - 172.5) * h as f32 / 19.0
}

// ---------------------------------------------------------------------------

type Rgba = (u8, u8, u8, u8);

const fn c(r: u8, g: u8, b: u8) -> Rgba {
    (r, g, b, 255)
}

fn col(v: Rgba) -> Color {
    Color::from_rgba8(v.0, v.1, v.2, v.3)
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    (l(a.0, b.0), l(a.1, b.1), l(a.2, b.2), l(a.3, b.3))
}

// The game's pewter, from its own texels.
const OUTLINE: Rgba = c(28, 24, 18);
const DARK: Rgba = c(52, 49, 40);
const MID: Rgba = c(86, 84, 71);
const LIGHT: Rgba = c(128, 126, 106);
const SHINE: Rgba = c(160, 158, 136);
const BAND: Rgba = c(116, 108, 94);
// The pommel and guard are a cooler silver.
const S_DARK: Rgba = c(60, 58, 52);
const S_MID: Rgba = c(118, 117, 108);
const S_LIGHT: Rgba = c(176, 176, 172);
const S_SHINE: Rgba = c(214, 214, 210);
// Insides, see-through as in the sheet (alpha 63-69 of 128).
const CHANNEL: Rgba = (0, 0, 0, 138);
const BOX_IN: Rgba = (31, 25, 18, 126);
const SLOT_IN: Rgba = (0, 0, 0, 126);

struct Art<'a, 'm> {
    pm: &'a mut Pixmap,
    ts: Transform,
    mask: Option<&'m Mask>,
}

fn grad(p0: (f32, f32), p1: (f32, f32), stops: &[(f32, Rgba)]) -> Shader<'static> {
    let s = stops.iter().map(|&(t, v)| GradientStop::new(t, col(v))).collect();
    LinearGradient::new(Point::from_xy(p0.0, p0.1), Point::from_xy(p1.0, p1.1), s, SpreadMode::Pad, Transform::identity())
        .unwrap_or(Shader::SolidColor(col(stops[0].1)))
}

fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> tiny_skia::Path {
    PathBuilder::from_rect(Rect::from_ltrb(x0, y0, x1, y1).expect("rect"))
}

fn rrect(x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> tiny_skia::Path {
    let r = r.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0);
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x0 + r, y0);
    pb.line_to(x1 - r, y0);
    pb.cubic_to(x1 - r + k, y0, x1, y0 + r - k, x1, y0 + r);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    pb.line_to(x0 + r, y1);
    pb.cubic_to(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r);
    pb.line_to(x0, y0 + r);
    pb.cubic_to(x0, y0 + r - k, x0 + r - k, y0, x0 + r, y0);
    pb.close();
    pb.finish().expect("rrect")
}

fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> tiny_skia::Path {
    PathBuilder::from_oval(Rect::from_ltrb(cx - rx, cy - ry, cx + rx, cy + ry).expect("oval")).expect("oval")
}

impl Art<'_, '_> {
    fn fill(&mut self, path: &tiny_skia::Path, shader: Shader<'static>) {
        let paint = Paint { shader, anti_alias: true, ..Default::default() };
        self.pm.fill_path(path, &paint, FillRule::Winding, self.ts, self.mask);
    }

    fn fill_c(&mut self, path: &tiny_skia::Path, v: Rgba) {
        self.fill(path, Shader::SolidColor(col(v)));
    }

    fn stroke(&mut self, path: &tiny_skia::Path, shader: Shader<'static>, width: f32) {
        let paint = Paint { shader, anti_alias: true, ..Default::default() };
        let st = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        self.pm.stroke_path(path, &paint, &st, self.ts, self.mask);
    }

    fn stroke_c(&mut self, path: &tiny_skia::Path, v: Rgba, width: f32) {
        self.stroke(path, Shader::SolidColor(col(v)), width);
    }

    /// A raised metal rod along `path`: dark outline, body, and a shine
    /// line offset towards the top left (the sheet's light comes from
    /// there).
    fn rod(&mut self, path: &tiny_skia::Path, width: f32, silver: bool) {
        let (o, d, m, l) = if silver { (OUTLINE, S_DARK, S_MID, S_SHINE) } else { (OUTLINE, c(66, 62, 51), c(112, 107, 92), c(176, 172, 150)) };
        self.stroke_c(path, o, width + 0.9);
        self.stroke_c(path, d, width);
        self.stroke_c(path, m, width * 0.62);
        if let Some(p) = path.clone().transform(Transform::from_translate(-width * 0.12, -width * 0.16)) {
            self.stroke_c(&p, mix(m, l, 0.75), width * 0.26);
        }
    }

    /// Horizontal metal bands: `rows` are colours at sheet rows starting
    /// at `y0` (one per texel row), blended smoothly into each other.
    fn bands(&mut self, x0: f32, x1: f32, y0: f32, rows: &[Rgba]) {
        let y1 = y0 + rows.len() as f32;
        let n = rows.len() as f32;
        let mut stops = Vec::new();
        for (i, &r) in rows.iter().enumerate() {
            let t0 = (i as f32 + 0.18) / n;
            let t1 = (i as f32 + 0.82) / n;
            stops.push((t0, r));
            stops.push((t1, r));
        }
        self.fill(&rect(x0, y0, x1, y1), grad((0.0, y0), (0.0, y1), &stops));
    }

    /// Vertical metal bands: `cols` are colours at sheet columns from `x0`.
    fn vbands(&mut self, y0: f32, y1: f32, x0: f32, cols: &[Rgba]) {
        let x1 = x0 + cols.len() as f32;
        let n = cols.len() as f32;
        let mut stops = Vec::new();
        for (i, &r) in cols.iter().enumerate() {
            stops.push(((i as f32 + 0.18) / n, r));
            stops.push(((i as f32 + 0.82) / n, r));
        }
        self.fill(&rect(x0, y0, x1, y1), grad((x0, 0.0), (x1, 0.0), &stops));
    }

    fn gauge(&mut self) {
        self.blade();
        self.box_frame();
        self.scrolls_left();
        self.ring();
        self.hilt();
        self.point();
        self.divider();
        self.buttons();
    }

    /// The blade holding the bar: rims above and below a see-through
    /// channel, from the guard to the point (the slice at 160-168 is
    /// stretched by the game, so it is the same in every column).
    fn blade(&mut self) {
        let (x0, x1) = (38.5, 172.5);
        // Top rim rows 5-8, channel 9-15, bottom rim 16-19 (the sheet's).
        self.bands(x0, x1, 5.0, &[c(57, 54, 44), c(89, 88, 75), c(139, 139, 117), c(74, 69, 59)]);
        self.fill_c(&rect(x0, 9.0, x1, 16.0), CHANNEL);
        // A soft shadow under the top rim inside the channel.
        self.fill(&rect(x0, 9.0, x1, 11.0), grad((0.0, 9.0), (0.0, 11.0), &[(0.0, (0, 0, 0, 120)), (1.0, (0, 0, 0, 0))]));
        self.bands(x0, x1, 16.0, &[c(47, 43, 35), c(116, 112, 96), c(72, 67, 53), c(31, 26, 20)]);
        // Fine engraved line along the top rim (the sheet's dotted row 8).
        self.fill_c(&rect(x0 + 2.0, 8.1, x1, 8.45), (40, 36, 30, 160));
        // The blade's left end: a raised lip at x 39-41.
        self.vbands(5.0, 20.0, 38.5, &[c(70, 66, 55), c(120, 118, 100), c(84, 80, 66)]);
        self.fill_c(&rect(41.5, 9.0, 42.0, 16.0), (0, 0, 0, 90));
    }

    /// The item box: a bevelled pewter frame (top band shared with the
    /// blade's underside), a see-through brown inside, the beading and the
    /// little medallion, and the lower slot.
    fn box_frame(&mut self) {
        let (l, r) = (36.5, 123.5);
        // Top: dark line under the blade, the wide light band, a dark lip.
        self.bands(l, 116.5, 19.0, &[c(31, 26, 20), c(57, 54, 44), BAND, mix(BAND, LIGHT, 0.4), BAND, c(98, 92, 80), c(42, 39, 32)]);
        // Inside.
        self.fill_c(&rect(43.5, 26.0, 116.5, 61.0), BOX_IN);
        self.fill(&rect(43.5, 26.0, 116.5, 29.0), grad((0.0, 26.0), (0.0, 29.0), &[(0.0, (0, 0, 0, 110)), (1.0, (0, 0, 0, 0))]));
        self.fill(&rect(43.5, 26.0, 46.5, 61.0), grad((43.5, 0.0), (46.5, 0.0), &[(0.0, (0, 0, 0, 90)), (1.0, (0, 0, 0, 0))]));
        // Left side, columns 37-43 (outer rod, groove, inner bevel).
        self.vbands(25.0, 64.0, l, &[c(95, 90, 76), c(120, 113, 99), c(130, 126, 114), c(105, 99, 84), c(74, 69, 59), c(85, 84, 71), c(98, 91, 78)]);
        self.fill_c(&rect(43.5, 26.0, 44.0, 61.0), c(40, 36, 29));
        // Right side, columns 116-123.
        self.vbands(25.0, 64.0, 116.5, &[c(40, 36, 29), c(80, 76, 63), c(104, 98, 84), c(72, 68, 56), c(108, 104, 88), c(128, 124, 108), c(116, 110, 96)]);
        self.fill_c(&rect(116.0, 26.0, 116.5, 61.0), c(40, 36, 29));
        let _ = r;
        // Bottom: lip, bands, then the beading.
        self.bands(l, 123.5, 61.0, &[c(42, 39, 32), c(86, 82, 70), c(104, 100, 86), c(120, 116, 100), c(96, 92, 78)]);
        self.fill_c(&rect(43.5, 61.0, 116.5, 61.6), c(30, 26, 20));
        self.beading(31.5, 130.5, 65.5);
        // The medallion at the middle of the bottom edge.
        self.fill_c(&ellipse(81.0, 66.4, 2.9, 2.6), OUTLINE);
        self.fill(&ellipse(81.0, 66.4, 2.3, 2.0), grad((79.0, 64.4), (83.0, 68.4), &[(0.0, SHINE), (0.6, MID), (1.0, DARK)]));
        self.fill_c(&ellipse(81.0, 66.6, 1.0, 0.9), c(60, 56, 46));
        self.lower_slot();
    }

    /// Egg-and-dart beading: a dark groove with raised pellets.
    fn beading(&mut self, x0: f32, x1: f32, y: f32) {
        self.bands(x0, x1, y, &[c(34, 32, 23), c(67, 61, 52), c(62, 58, 48), c(79, 75, 61), c(37, 34, 28)]);
        let mut x = x0 + 2.2;
        while x < x1 - 1.5 {
            if (x - 81.0).abs() > 3.2 {
                self.fill_c(&rrect(x - 0.9, y + 0.9, x + 0.9, y + 3.6, 0.8), (22, 20, 15, 230));
                self.fill(&rrect(x - 0.6, y + 1.0, x + 0.6, y + 3.3, 0.6), grad((x, y + 1.0), (x, y + 3.3), &[(0.0, SHINE), (1.0, MID)]));
            }
            x += 4.0;
        }
    }

    /// Octavianus's item box (see [`SMALL_BOX`]): the left half of a pair
    /// of frames under one rail, scrollwork down its side, beading and a
    /// rounded slot below. Everything that meets the mirrored half runs
    /// past the sheet's edge at 128.
    fn small_box(&mut self) {
        use std::f32::consts::FRAC_PI_2;
        let end = 130.0;
        // Behind the frame: the dark metal the scrolls sit on.
        self.fill_c(&rect(76.0, 191.0, end, 238.5), c(42, 38, 30));
        // The scrollwork, from the bottom up: a curled leaf, a volute, a
        // boss between two leaves, and the stem to the big scroll.
        self.band(&curve((77.6, 200.0), (72.6, 203.0), (77.4, 207.4), (76.4, 211.6)), 2.7, 2.2, false);
        self.band(&curve((77.6, 219.6), (73.4, 221.6), (72.6, 224.6), (74.6, 228.4)), 2.2, 2.6, false);
        self.band(&curve((77.6, 229.0), (74.2, 231.2), (73.6, 235.0), (77.2, 237.6)), 2.0, 2.0, false);
        self.rosette((75.7, 226.4), 2.5, -FRAC_PI_2, 1.4, 1.0);
        self.rosette((75.8, 234.6), 1.6, -FRAC_PI_2, 1.2, 1.0);
        self.band(&curve((77.6, 210.8), (75.6, 211.2), (73.4, 211.4), (71.2, 211.4)), 1.8, 1.2, false);
        self.band(&curve((77.6, 220.2), (75.6, 220.2), (73.4, 220.0), (71.2, 220.4)), 1.6, 1.1, false);
        self.rosette((73.4, 215.8), 2.9, -FRAC_PI_2, 1.4, -1.0);
        // The rail over both frames, wound into the big scroll.
        self.bands(72.4, end, 188.0, &[c(42, 39, 32), c(98, 94, 80), c(56, 52, 41), c(38, 35, 28)]);
        self.rosette((72.6, 194.7), 6.1, -FRAC_PI_2, 1.8, -1.0);
        // The frame: its shadow, then four bevelled sides mitred at the
        // corners.
        let (x0, y0, x1, y1) = (78.0, 192.0, 124.0, 237.0);
        let (i0, j0, i1, j1) = (85.0, 198.0, 117.0, 232.0);
        self.fill_c(&rect(x0 - 0.9, y0 - 0.6, x1 + 0.9, y1 + 0.9), c(31, 26, 20));
        let side = |p: [(f32, f32); 4]| {
            let mut pb = PathBuilder::new();
            pb.move_to(p[0].0, p[0].1);
            for q in &p[1..] {
                pb.line_to(q.0, q.1);
            }
            pb.close();
            pb.finish().expect("side")
        };
        let metal = |v: &[Rgba]| -> Vec<(f32, Rgba)> {
            let n = v.len() as f32;
            v.iter().enumerate().flat_map(|(i, &r)| [((i as f32 + 0.2) / n, r), ((i as f32 + 0.8) / n, r)]).collect()
        };
        let left = metal(&[c(118, 113, 98), c(142, 140, 120), c(104, 98, 84), c(66, 61, 49), c(92, 88, 74), c(98, 92, 78), c(40, 36, 29)]);
        let top = metal(&[c(120, 116, 100), c(124, 120, 104), c(116, 109, 95), c(112, 105, 91), c(50, 46, 35), c(31, 26, 20)]);
        let right = metal(&[c(40, 36, 29), c(79, 75, 61), c(109, 103, 88), c(66, 61, 50), c(100, 94, 80), c(138, 134, 118), c(126, 121, 105)]);
        let bottom = metal(&[c(34, 32, 23), c(60, 57, 46), c(89, 88, 75), c(100, 94, 80), c(107, 101, 86)]);
        self.fill(&side([(x0, y1), (x1, y1), (i1, j1), (i0, j1)]), grad((0.0, j1), (0.0, y1), &bottom));
        self.fill(&side([(x0, y0), (x1, y0), (i1, j0), (i0, j0)]), grad((0.0, y0), (0.0, j0), &top));
        self.fill(&side([(x0, y0), (i0, j0), (i0, j1), (x0, y1)]), grad((x0, 0.0), (i0, 0.0), &left));
        self.fill(&side([(x1, y0), (i1, j0), (i1, j1), (x1, y1)]), grad((i1, 0.0), (x1, 0.0), &right));
        self.stroke_c(&rect(x0 + 0.25, y0 + 0.25, x1 - 0.25, y1 - 0.25), (168, 164, 144, 90), 0.4);
        // Its see-through inside, shaded under the top and left sides.
        let clear = Paint { blend_mode: tiny_skia::BlendMode::Clear, anti_alias: true, ..Default::default() };
        let inside = rect(i0, j0, i1, j1);
        self.pm.fill_path(&inside, &clear, FillRule::Winding, self.ts, self.mask);
        self.fill_c(&inside, BOX_IN);
        self.fill(&rect(i0, j0, i1, j0 + 2.5), grad((0.0, j0), (0.0, j0 + 2.5), &[(0.0, (0, 0, 0, 110)), (1.0, (0, 0, 0, 0))]));
        self.fill(&rect(i0, j0, i0 + 2.5, j1), grad((i0, 0.0), (i0 + 2.5, 0.0), &[(0.0, (0, 0, 0, 90)), (1.0, (0, 0, 0, 0))]));
        // The post between the two frames.
        self.vbands(192.0, 238.0, 124.6, &[c(31, 26, 20), c(47, 43, 35), c(64, 60, 49), c(70, 66, 54), c(64, 60, 49)]);
        // The slot, open to the right, and the beading on its top edge.
        self.fill_c(&rrect(71.0, 240.4, 140.0, 255.2, 4.6), OUTLINE);
        self.fill(&rrect(71.6, 240.9, 140.0, 254.7, 4.1), grad((0.0, 240.9), (0.0, 254.7), &[(0.0, c(98, 94, 80)), (0.5, c(84, 80, 67)), (1.0, c(92, 90, 76))]));
        let slot = rrect(73.6, 242.2, 140.0, 252.8, 2.9);
        self.pm.fill_path(&slot, &clear, FillRule::Winding, self.ts, self.mask);
        self.stroke_c(&slot, (22, 20, 15, 220), 0.6);
        self.fill_c(&slot, SLOT_IN);
        self.bands(77.0, end, 237.6, &[c(31, 26, 20), c(44, 40, 32), c(44, 40, 32), c(78, 73, 60)]);
        let mut x = 82.0;
        while x < 122.0 {
            self.fill(&rrect(x - 0.8, 238.0, x + 0.8, 240.5, 0.75), grad((x, 238.0), (x, 240.5), &[(0.0, SHINE), (1.0, MID)]));
            x += 3.7;
        }
    }

    /// The slot under the box (rows 69-83): a rounded see-through bar.
    fn lower_slot(&mut self) {
        let o = rrect(29.0, 69.3, 128.6, 83.7, 3.8);
        self.fill_c(&o, OUTLINE);
        let m = rrect(29.6, 69.8, 128.0, 83.1, 3.3);
        self.fill(&m, grad((0.0, 69.8), (0.0, 83.1), &[(0.0, c(98, 94, 80)), (0.5, c(70, 66, 55)), (1.0, c(90, 88, 74))]));
        // Cut the inside out, then fill it see-through.
        let i = rrect(31.6, 71.0, 126.0, 81.6, 2.4);
        let clear = Paint { blend_mode: tiny_skia::BlendMode::Clear, anti_alias: true, ..Default::default() };
        self.pm.fill_path(&i, &clear, FillRule::Winding, self.ts, self.mask);
        self.stroke_c(&i, (22, 20, 15, 220), 0.6);
        self.fill_c(&i, SLOT_IN);
        self.fill(&rect(32.0, 71.4, 125.6, 73.4), grad((0.0, 71.4), (0.0, 73.4), &[(0.0, (0, 0, 0, 110)), (1.0, (0, 0, 0, 0))]));
        // The thin light line along its bottom edge (row 82).
        self.stroke_c(&line(33.0, 82.3, 124.5, 82.3), (110, 106, 90, 200), 0.45);
    }

    /// A volute (the sheet's rosette scrolls): a thick metal band wound
    /// from radius `r` at angle `a0` inwards `turns` times round
    /// `(cx, cy)` (`dir` 1 clockwise on screen, -1 the other way), ending
    /// in a small boss.
    #[allow(clippy::too_many_arguments)]
    fn volute(&mut self, cx: f32, cy: f32, r: f32, a0: f32, turns: f32, dir: f32, width: f32) {
        // Dark disc behind (the sheet's scrolls are solid, with dark gaps).
        let rr = r + width * 0.5;
        self.fill(&ellipse(cx, cy, rr, rr), grad((cx - rr, cy - rr), (cx + rr, cy + rr), &[(0.0, c(104, 99, 84)), (0.55, c(74, 69, 57)), (1.0, c(46, 42, 34))]));
        self.stroke_c(&ellipse(cx, cy, rr, rr), OUTLINE, 0.6);
        let n = 3;
        for k in 0..n {
            let (t0, t1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
            let w = width * 0.82 * (1.0 - 0.25 * k as f32);
            let p = spiral_part(cx, cy, r, a0, turns, dir, t0, t1 + 0.02);
            self.rod(&p, w, false);
        }
        // The boss in the middle.
        let br = (width * 0.55).max(0.7);
        self.fill_c(&ellipse(cx, cy, br + 0.35, br + 0.35), OUTLINE);
        self.fill(&ellipse(cx, cy, br, br), grad((cx - br, cy - br), (cx + br, cy + br), &[(0.0, SHINE), (0.6, MID), (1.0, DARK)]));
    }

    /// A raised scroll band along `pts`, `w0` wide at the start narrowing
    /// to `w1` at the end (a volute's eye), with a soft shadow under it and
    /// a small boss where it ends if `eye`. Drawn pass by pass so crossings
    /// and joins read as one piece of metal.
    fn band(&mut self, pts: &[(f32, f32)], w0: f32, w1: f32, eye: bool) {
        if pts.len() < 2 {
            return;
        }
        let n = 8.min(pts.len() - 1);
        let chunk = |k: usize, dx: f32, dy: f32| {
            let (i0, i1) = (k * (pts.len() - 1) / n, ((k + 1) * (pts.len() - 1) / n).min(pts.len() - 1));
            let mut pb = PathBuilder::new();
            pb.move_to(pts[i0].0 + dx, pts[i0].1 + dy);
            for p in &pts[i0 + 1..=i1] {
                pb.line_to(p.0 + dx, p.1 + dy);
            }
            pb.finish()
        };
        let w = |k: usize| w0 + (w1 - w0) * (k as f32 + 0.5) / n as f32;
        // Shadow, outline, body, then the shine towards the top left.
        for k in 0..n {
            if let Some(p) = chunk(k, 0.45, 0.6) {
                self.stroke_c(&p, (0, 0, 0, 110), w(k) + 1.2);
            }
        }
        for k in 0..n {
            if let Some(p) = chunk(k, 0.0, 0.0) {
                self.stroke_c(&p, OUTLINE, w(k) + 0.8);
            }
        }
        for k in 0..n {
            if let Some(p) = chunk(k, 0.0, 0.0) {
                self.stroke_c(&p, c(84, 80, 66), w(k));
            }
        }
        for k in 0..n {
            if let Some(p) = chunk(k, 0.0, 0.0) {
                self.stroke_c(&p, c(118, 113, 97), w(k) * 0.6);
            }
        }
        for k in 0..n {
            if let Some(p) = chunk(k, -w(k) * 0.14, -w(k) * 0.18) {
                self.stroke_c(&p, (184, 180, 158, 210), w(k) * 0.24);
            }
        }
        if eye {
            let (x, y) = pts[pts.len() - 1];
            let r = (w1 * 0.75).max(0.6);
            self.fill_c(&ellipse(x, y, r + 0.4, r + 0.4), OUTLINE);
            self.fill(&ellipse(x, y, r, r), grad((x - r, y - r), (x + r, y + r), &[(0.0, SHINE), (0.6, MID), (1.0, DARK)]));
        }
    }

    /// A volute's head: a domed disc with a spiral groove cut from its rim
    /// (where the band runs in, at angle `a0`) round `turns` times into the
    /// eye (`dir` 1 clockwise on screen, -1 the other way).
    fn rosette(&mut self, at: (f32, f32), r: f32, a0: f32, turns: f32, dir: f32) {
        let (x, y) = at;
        self.fill_c(&ellipse(x + 0.45, y + 0.6, r + 0.6, r + 0.6), (0, 0, 0, 110));
        self.fill_c(&ellipse(x, y, r + 0.4, r + 0.4), OUTLINE);
        self.fill(&ellipse(x, y, r, r), grad((x - r, y - r), (x + r, y + r), &[(0.0, c(150, 146, 126)), (0.45, c(110, 105, 90)), (1.0, c(60, 56, 46))]));
        // The groove: dark cut with a lit lip on its lower right side.
        let g = spiral_pts(at, r * 0.97, a0, turns, dir, 0.16);
        let path = |dx: f32, dy: f32| {
            let mut pb = PathBuilder::new();
            pb.move_to(g[0].0 + dx, g[0].1 + dy);
            for p in &g[1..] {
                pb.line_to(p.0 + dx, p.1 + dy);
            }
            pb.finish()
        };
        let w = (r * 0.2).max(0.45);
        if let Some(p) = path(w * 0.35, w * 0.45) {
            self.stroke_c(&p, (176, 172, 150, 170), w * 0.55);
        }
        if let Some(p) = path(0.0, 0.0) {
            self.stroke_c(&p, (30, 27, 21, 235), w);
        }
        // The eye.
        let (ex, ey) = g[g.len() - 1];
        let er = (r * 0.2).max(0.55);
        self.fill_c(&ellipse(ex, ey, er + 0.3, er + 0.3), OUTLINE);
        self.fill(&ellipse(ex, ey, er, er), grad((ex - er, ey - er), (ex + er, ey + er), &[(0.0, SHINE), (1.0, DARK)]));
    }

    /// The scrollwork down the box's left side, as one connected console
    /// like those under a column: from the guard a large volute winding
    /// one way, flowing into a smaller one winding the other way (an S),
    /// then a stem down to the slot with curled leaves stacked along it.
    fn scrolls_left(&mut self) {
        use std::f32::consts::{FRAC_PI_2, PI};
        let (c1, r1) = ((25.8, 28.0), 7.0);
        let (c2, r2) = ((31.0, 43.0), 5.2);
        // Stem: from the large volute's lower right, an S into the second
        // volute, then down to the slot.
        let s0 = (c1.0 + r1 * 0.55, c1.1 + r1 * 0.75);
        self.band(&curve(s0, (s0.0 + 3.4, s0.1 + 3.2), (c2.0 + r2 + 1.0, c2.1 - 4.0), (c2.0 + r2 - 0.2, c2.1)), 3.4, 3.0, false);
        let foot = (c2.0 + 1.4, c2.1 + r2 - 0.4);
        self.band(&curve(foot, (foot.0 + 2.6, foot.1 + 4.0), (31.2, 62.0), (33.0, 69.4)), 3.0, 2.4, false);
        // From the guard over the top of the large volute.
        self.band(&curve((34.8, 19.4), (32.0, 20.0), (29.0, 20.6), (c1.0, c1.1 - r1)), 3.0, 3.4, false);
        // Leaves along the stem, opening left, each a small volute.
        for (i, &(y, r)) in [(52.8, 2.8f32), (58.6, 2.5), (64.0, 2.1)].iter().enumerate() {
            let x = 33.6 - i as f32 * 0.5;
            let lc = (x - r * 1.1, y + r * 0.2);
            self.band(&curve((x + 0.6, y - r * 0.9), (x - 0.4, y - r * 1.5), (lc.0 + 0.4, lc.1 - r * 1.3), (lc.0, lc.1 - r)), 2.0, 2.2, false);
            self.rosette(lc, r, -FRAC_PI_2, 1.5, -1.0);
        }
        self.rosette(c2, r2, 0.0, 1.7, 1.0);
        self.rosette(c1, r1, -FRAC_PI_2, 1.8, -1.0);
        let _ = PI;
    }

    /// The ring right of the box with the scrollwork round it: the band
    /// under the blade runs over the ring and curls down its right side as
    /// an S of two volutes; under the ring a stem with leaves (mirroring
    /// the left side) runs down to the slot.
    fn ring(&mut self) {
        use std::f32::consts::PI;
        // The band under the blade, from the box to the right curl.
        self.bands(116.0, 146.0, 19.0, &[c(31, 26, 20), c(57, 54, 44), BAND, mix(BAND, LIGHT, 0.4), BAND, c(98, 92, 80), c(42, 39, 32)]);
        // Under the ring: a stem down to the slot with leaves opening right.
        self.band(&curve((128.6, 43.6), (126.0, 50.0), (129.0, 60.0), (127.2, 69.6)), 2.9, 2.3, false);
        for (i, &(y, r)) in [(51.8, 2.5f32), (57.8, 2.2), (63.4, 1.9)].iter().enumerate() {
            let x = 127.6 + i as f32 * 0.4;
            let lc = (x + r * 1.1, y + r * 0.2);
            self.band(&curve((x - 0.6, y - r * 0.9), (x + 0.4, y - r * 1.5), (lc.0 - 0.4, lc.1 - r * 1.3), (lc.0, lc.1 - r)), 1.9, 2.0, false);
            self.rosette(lc, r, -PI / 2.0, 1.5, 1.0);
        }
        // The ring.
        let o = ellipse(135.8, 33.6, 9.4, 13.0);
        self.stroke_c(&o, (0, 0, 0, 110), 3.8);
        self.stroke_c(&o, OUTLINE, 3.3);
        self.stroke(&o, grad((126.0, 20.0), (146.0, 47.0), &[(0.0, SHINE), (0.4, LIGHT), (0.75, MID), (1.0, DARK)]), 2.5);
        let hl = ellipse(135.6, 33.3, 9.5, 13.1);
        self.stroke(&hl, grad((126.0, 21.0), (140.0, 30.0), &[(0.0, (210, 208, 190, 150)), (1.0, (210, 208, 190, 0))]), 0.6);
        // Right: the band runs on into a volute curling down and in, then
        // an S into a smaller one turning the other way, hugging the ring.
        let (c1, r1) = ((151.0, 25.0), 3.9);
        let (c2, r2) = ((148.4, 35.0), 3.2);
        let s0 = (c1.0 - r1 * 0.8, c1.1 + r1 * 0.6);
        self.band(&curve(s0, (s0.0 - 1.4, s0.1 + 2.6), (c2.0 - r2 - 0.2, c2.1 - 2.6), (c2.0 - r2 + 0.2, c2.1)), 2.6, 2.4, false);
        self.band(&curve((142.0, 21.4), (146.0, 20.8), (149.0, 20.6), (c1.0, c1.1 - r1)), 2.6, 2.8, false);
        self.rosette(c2, r2, PI, 1.6, -1.0);
        self.rosette(c1, r1, -PI / 2.0, 1.7, 1.0);
    }

    /// Pommel, grip bead and guard (silver).
    fn hilt(&mut self) {
        // The finial: a fluted bulb tapering into a neck.
        let mut pb = PathBuilder::new();
        pb.move_to(9.6, 4.4);
        pb.cubic_to(5.0, 3.6, 1.0, 6.2, 1.0, 10.8);
        pb.cubic_to(1.0, 15.0, 4.5, 17.6, 8.6, 17.0);
        pb.cubic_to(11.0, 16.6, 12.5, 14.4, 14.0, 13.4);
        pb.line_to(17.0, 13.2);
        pb.line_to(17.0, 8.6);
        pb.line_to(14.2, 8.4);
        pb.cubic_to(13.0, 6.6, 11.6, 4.8, 9.6, 4.4);
        pb.close();
        let bulb = pb.finish().expect("bulb");
        self.fill_c(&bulb, OUTLINE);
        let shade = grad((0.0, 4.4), (0.0, 17.2), &[(0.0, c(96, 95, 88)), (0.25, c(150, 150, 144)), (0.5, c(98, 97, 90)), (0.85, S_DARK), (1.0, c(40, 38, 33))]);
        if let Some(inset) = bulb.clone().transform(
            Transform::from_translate(-8.6, -10.8).post_scale(0.9, 0.86).post_translate(8.7, 10.8),
        ) {
            self.fill(&inset, shade);
        }
        // Flutes: two bright lines and a dark groove.
        for (x, v, w) in [(4.6, (205, 205, 200, 150), 0.9), (7.4, (60, 58, 52, 110), 0.7)] {
            let mut pb = PathBuilder::new();
            pb.move_to(x + 0.6, 6.2);
            pb.cubic_to(x - 0.3, 9.0, x - 0.3, 12.5, x + 0.4, 15.6);
            self.stroke_c(&pb.finish().expect("flute"), v, w);
        }
        // The bead on the grip (x 16.5-21.5).
        self.fill_c(&ellipse(19.0, 10.6, 3.0, 3.2), OUTLINE);
        self.fill(&ellipse(19.0, 10.6, 2.5, 2.7), grad((17.0, 8.0), (21.0, 13.4), &[(0.0, S_SHINE), (0.4, S_LIGHT), (1.0, S_DARK)]));
        // The grip rod to the guard (rows 9-12).
        self.fill_c(&rect(21.0, 8.6, 30.6, 13.0), OUTLINE);
        self.bands(21.4, 30.6, 9.0, &[c(120, 120, 112), c(160, 160, 152), c(110, 108, 100), c(70, 68, 62)]);
        for x in [23.6, 26.0, 28.4] {
            self.fill_c(&rect(x, 9.0, x + 0.35, 13.0), (50, 48, 42, 170));
        }
        // The guard: a tall spool flared at both ends (x 30-38.6).
        let mut pb = PathBuilder::new();
        pb.move_to(29.8, 1.9);
        pb.line_to(38.8, 1.9);
        pb.cubic_to(37.0, 4.6, 36.4, 7.0, 36.4, 10.5);
        pb.cubic_to(36.4, 14.0, 37.0, 16.4, 38.8, 19.1);
        pb.line_to(29.8, 19.1);
        pb.cubic_to(31.6, 16.4, 32.2, 14.0, 32.2, 10.5);
        pb.cubic_to(32.2, 7.0, 31.6, 4.6, 29.8, 1.9);
        pb.close();
        let spool = pb.finish().expect("spool");
        self.stroke_c(&spool, OUTLINE, 0.8);
        self.fill(&spool, grad((30.0, 0.0), (38.6, 0.0), &[(0.0, c(52, 50, 45)), (0.3, c(120, 120, 114)), (0.5, c(168, 168, 162)), (0.68, c(108, 107, 100)), (1.0, c(44, 42, 37))]));
        // Rims where it flares, and a ring round its waist.
        for (y, h) in [(2.4, 1.1), (17.5, 1.1), (10.0, 1.0)] {
            self.fill(&rect(30.6, y, 38.0, y + h), grad((0.0, y), (0.0, y + h), &[(0.0, (220, 220, 214, 120)), (1.0, (30, 28, 24, 150))]));
        }
    }

    /// The blade's point: a cap with a curl (x 173-186) and the arrow head.
    fn point(&mut self) {
        // One pentagon plate: a bevelled border round a dark field with
        // a curl, its right end pointed.
        let penta = |x0: f32, y0: f32, x1: f32, xt: f32, y1: f32| {
            let mut pb = PathBuilder::new();
            pb.move_to(x0, y0);
            pb.line_to(x1, y0);
            pb.line_to(xt, (y0 + y1) / 2.0);
            pb.line_to(x1, y1);
            pb.line_to(x0, y1);
            pb.close();
            pb.finish().expect("penta")
        };
        self.fill_c(&rect(171.6, 5.0, 173.0, 20.0), OUTLINE);
        self.fill_c(&penta(172.6, 5.0, 186.6, 198.2, 20.0), OUTLINE);
        self.fill(&penta(173.2, 5.6, 186.4, 197.0, 19.4), grad((0.0, 5.6), (0.0, 19.4), &[(0.0, SHINE), (0.35, LIGHT), (0.7, MID), (1.0, c(66, 62, 51))]));
        let field = penta(175.6, 8.2, 185.4, 192.6, 16.8);
        self.fill_c(&field, OUTLINE);
        self.fill_c(&penta(176.1, 8.7, 185.2, 191.6, 16.3), c(42, 38, 31));
        // The curl inside.
        self.volute(181.6, 12.5, 2.9, -2.4, 1.45, 1.0, 1.5);
        self.fill_c(&ellipse(188.2, 12.5, 0.9, 1.0), OUTLINE);
        self.fill_c(&ellipse(188.0, 12.3, 0.55, 0.6), SHINE);
    }

    /// The thin rod between the two item slots (sheet x 9-12, rows 26-62).
    fn divider(&mut self) {
        self.fill_c(&rrect(8.9, 25.6, 12.6, 62.6, 1.4), OUTLINE);
        self.fill(&rrect(9.3, 26.0, 12.2, 62.2, 1.1), grad((9.3, 0.0), (12.2, 0.0), &[(0.0, c(60, 56, 46)), (0.45, c(130, 126, 108)), (1.0, c(52, 48, 40))]));
    }

    /// The two button bars (square, cross) at sheet rows 56-72.
    fn buttons(&mut self) {
        for (bx, cross) in [(136.0, false), (184.0, true)] {
            // The bar: metal round a narrow slot (rows 63-64) the game's
            // little gauge shows through.
            let bar = rrect(bx + 13.0, 59.4, bx + 47.6, 68.0, 3.6);
            self.fill_c(&bar, OUTLINE);
            self.fill(&rrect(bx + 13.4, 59.8, bx + 47.2, 67.6, 3.2), grad((0.0, 59.8), (0.0, 67.6), &[(0.0, c(40, 39, 34)), (0.2, c(104, 102, 90)), (0.38, c(30, 28, 24)), (0.62, c(30, 28, 24)), (0.8, c(84, 84, 76)), (1.0, c(24, 23, 20))]));
            let slot = rrect(bx + 15.2, 62.9, bx + 45.6, 65.1, 1.0);
            let clear = Paint { blend_mode: tiny_skia::BlendMode::Clear, anti_alias: true, ..Default::default() };
            self.pm.fill_path(&slot, &clear, FillRule::Winding, self.ts, self.mask);
            self.fill_c(&slot, (0, 0, 0, 30));
            // The badge.
            let (cx, cy) = (bx + 8.0, 64.0);
            self.fill_c(&ellipse(cx, cy, 7.6, 7.6), OUTLINE);
            self.fill(&ellipse(cx, cy, 7.0, 7.0), grad((cx - 5.0, cy - 6.0), (cx + 4.0, cy + 6.0), &[(0.0, c(120, 118, 112)), (0.5, c(70, 70, 72)), (1.0, c(36, 36, 40))]));
            self.fill(&ellipse(cx, cy, 5.6, 5.6), grad((cx, cy - 5.6), (cx, cy + 5.6), &[(0.0, c(58, 58, 66)), (1.0, c(30, 30, 36))]));
            if cross {
                let v = c(128, 128, 230);
                self.stroke_c(&line(cx - 2.9, cy - 2.9, cx + 2.9, cy + 2.9), v, 1.05);
                self.stroke_c(&line(cx - 2.9, cy + 2.9, cx + 2.9, cy - 2.9), v, 1.05);
            } else {
                self.stroke_c(&rect(cx - 2.8, cy - 2.8, cx + 2.8, cy + 2.8), c(222, 140, 222), 1.05);
            }
        }
    }
}

fn line(x0: f32, y0: f32, x1: f32, y1: f32) -> tiny_skia::Path {
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y0);
    pb.line_to(x1, y1);
    pb.finish().expect("line")
}

/// Cast-metal grain over everything drawn: a fine value noise (about two
/// specks per sheet texel) brightening and darkening the colour a little,
/// as the sheet's metal is mottled.
fn grain(pm: &mut Pixmap, per_texel: f32) {
    let w = pm.width();
    let f = 2.2 / per_texel.max(1.0);
    let hash = |x: i32, y: i32| -> f32 {
        let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2c1b_3c6d);
        h ^= h >> 12;
        (h & 0xffff) as f32 / 65535.0 - 0.5
    };
    for (i, p) in pm.pixels_mut().iter_mut().enumerate() {
        if p.alpha() < 200 {
            continue;
        }
        let (x, y) = ((i as u32 % w) as f32 * f, (i as u32 / w) as f32 * f);
        let (ix, iy) = (x.floor(), y.floor());
        let (tx, ty) = (x - ix, y - iy);
        let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
        let (ix, iy) = (ix as i32, iy as i32);
        let a = hash(ix, iy) + (hash(ix + 1, iy) - hash(ix, iy)) * sx;
        let b = hash(ix, iy + 1) + (hash(ix + 1, iy + 1) - hash(ix, iy + 1)) * sx;
        let n = a + (b - a) * sy;
        let k = 1.0 + n * 0.22;
        let al = p.alpha();
        let ch = |v: u8| ((v as f32 * k).round().clamp(0.0, al as f32)) as u8;
        if let Some(q) = tiny_skia::PremultipliedColorU8::from_rgba(ch(p.red()), ch(p.green()), ch(p.blue()), al) {
            *p = q;
        }
    }
}

/// Points along a cubic from `a` to `d`.
fn curve(a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32)) -> Vec<(f32, f32)> {
    (0..=16)
        .map(|i| {
            let t = i as f32 / 16.0;
            let u = 1.0 - t;
            let f = |p: f32, q: f32, r: f32, s: f32| u * u * u * p + 3.0 * u * u * t * q + 3.0 * u * t * t * r + t * t * t * s;
            (f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1))
        })
        .collect()
}

/// Points of a volute: from radius `r` at angle `a0` round `centre`,
/// `turns` times (`dir` 1 clockwise on screen, -1 the other way), the
/// radius shrinking to `end` of itself at the eye.
fn spiral_pts(centre: (f32, f32), r: f32, a0: f32, turns: f32, dir: f32, end: f32) -> Vec<(f32, f32)> {
    let steps = (turns * 48.0) as usize;
    (1..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let a = a0 + dir * turns * std::f32::consts::TAU * t;
            let rr = r * (1.0 - (1.0 - end) * t.powf(0.85));
            (centre.0 + rr * a.cos(), centre.1 + rr * a.sin())
        })
        .collect()
}

/// Part `t0..t1` (0 outer end, 1 centre) of a spiral wound `turns` times
/// from radius `r` at angle `a0` towards `(cx, cy)`.
#[allow(clippy::too_many_arguments)]
fn spiral_part(cx: f32, cy: f32, r: f32, a0: f32, turns: f32, dir: f32, t0: f32, t1: f32) -> tiny_skia::Path {
    let mut pb = PathBuilder::new();
    let steps = 48;
    for i in 0..=steps {
        let t = t0 + (t1.min(1.0) - t0) * i as f32 / steps as f32;
        let a = a0 + dir * turns * std::f32::consts::TAU * t;
        let rr = r * (1.0 - 0.82 * t);
        let (x, y) = (cx + rr * a.cos(), cy + rr * a.sin());
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.finish().expect("spiral")
}

/// Bicubic (Catmull-Rom) resize of RGBA8 texels, colour weighted by alpha.
fn resample(src: &[u32], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u32> {
    let px = |x: i64, y: i64| -> [f32; 4] {
        let x = x.clamp(0, sw as i64 - 1) as u32;
        let y = y.clamp(0, sh as i64 - 1) as u32;
        let v = src[(y * sw + x) as usize];
        let a = (v >> 24) as f32;
        [(v & 0xff) as f32 * a, (v >> 8 & 0xff) as f32 * a, (v >> 16 & 0xff) as f32 * a, a]
    };
    let w = |t: f32| -> [f32; 4] {
        let t2 = t * t;
        let t3 = t2 * t;
        [
            -0.5 * t3 + t2 - 0.5 * t,
            1.5 * t3 - 2.5 * t2 + 1.0,
            -1.5 * t3 + 2.0 * t2 + 0.5 * t,
            0.5 * t3 - 0.5 * t2,
        ]
    };
    let mut out = vec![0u32; (dw * dh) as usize];
    for y in 0..dh {
        let fy = (y as f32 + 0.5) * sh as f32 / dh as f32 - 0.5;
        let iy = fy.floor();
        let wy = w(fy - iy);
        for x in 0..dw {
            let fx = (x as f32 + 0.5) * sw as f32 / dw as f32 - 0.5;
            let ix = fx.floor();
            let wx = w(fx - ix);
            let mut acc = [0f32; 4];
            for (j, wyj) in wy.iter().enumerate() {
                for (i, wxi) in wx.iter().enumerate() {
                    let p = px(ix as i64 + i as i64 - 1, iy as i64 + j as i64 - 1);
                    let k = wxi * wyj;
                    for c in 0..4 {
                        acc[c] += p[c] * k;
                    }
                }
            }
            let a = acc[3].clamp(0.0, 255.0);
            let v = if a < 0.5 {
                0
            } else {
                let ch = |c: f32| (c / acc[3]).round().clamp(0.0, 255.0) as u32;
                ch(acc[0]) | ch(acc[1]) << 8 | ch(acc[2]) << 16 | (a.round() as u32) << 24
            };
            out[(y * dw + x) as usize] = v;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SOR_HUDART_SHEET=sheet.rgba SOR_HUDART_OUT=dir cargo test -p
    /// sor-hudart -- --ignored`: writes the 8x copy and the original
    /// enlarged, for looking at them side by side.
    #[test]
    #[ignore]
    fn shots() {
        let (Some(sheet), Some(dir)) = (std::env::var_os("SOR_HUDART_SHEET"), std::env::var_os("SOR_HUDART_OUT")) else {
            return;
        };
        let raw = std::fs::read(sheet).expect("sheet");
        let texels: Vec<u32> = raw.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        eprintln!("art hash {:#x} (known {:#x})", art_hash(&texels), LIFE_ART_HASH);
        let hi = hires_sheet(&texels, None, true);
        let bytes: Vec<u8> = hi.iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(std::path::Path::new(&dir).join("hires.rgba"), bytes).expect("write");
    }

    /// `SOR_HUDART_PICS=dir`: sharpens each `*.in` there (u32 width,
    /// height, then RGBA8, alpha 0x80 opaque; a pack's copy as `*.base`)
    /// into `*.out`, and draws the coin and the HUD sheet (`hud.sheet`).
    #[test]
    #[ignore]
    fn pictures() {
        let Some(dir) = std::env::var_os("SOR_HUDART_PICS") else { return };
        let read = |p: &std::path::Path| -> Option<(u32, u32, Vec<u32>)> {
            let v: Vec<u32> = std::fs::read(p).ok()?.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
            Some((v[0], v[1], v[2..].to_vec()))
        };
        let write = |p: &std::path::Path, v: &[u32]| std::fs::write(p, v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).expect("write");
        for f in std::fs::read_dir(&dir).expect("dir").flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "in")) {
            let (w, h, t) = read(&f).expect("picture");
            let base = read(&f.with_extension("base"));
            let start = std::time::Instant::now();
            let out = sharpen(&t, w, h, base.as_ref().map(|(w, h, t)| (*w, *h, t.as_slice())), SCALE);
            eprintln!("{f:?}: {:?}", start.elapsed());
            write(&f.with_extension("out"), &out);
        }
        if let Some((_, _, t)) = read(&std::path::Path::new(&dir).join("hud.sheet")) {
            write(&std::path::Path::new(&dir).join("hud.raw"), &hires_sheet(&t, None, true));
        }
        let mut sheet = vec![0; (SHEET * SCALE * SHEET * SCALE) as usize];
        let start = std::time::Instant::now();
        coin::paint(&mut sheet, SHEET * SCALE, SCALE);
        eprintln!("coin: {:?}", start.elapsed());
        write(&std::path::Path::new(&dir).join("coin.raw"), &sheet);
    }

    #[test]
    fn sharpening_keeps_the_picture() {
        // A brown square on nothing.
        let t: Vec<u32> = (0..32 * 32).map(|i| if (8..24).contains(&(i % 32)) && (8..24).contains(&(i / 32)) { 0x8020_4060 } else { 0 }).collect();
        let out = sharpen(&t, 32, 32, None, SCALE);
        assert_eq!(out.len(), 256 * 256);
        assert_eq!(out[128 * 256 + 128], 0x8020_4060);
        assert_eq!((out[0], out[128 * 256 + 48]), (0, 0));
        // Its edge is where it was, and only a few pixels soft.
        let row = &out[128 * 256..129 * 256];
        let half = row.iter().filter(|v| **v >> 24 >= 64).count();
        let soft = row.iter().filter(|v| (1..0x80).contains(&(**v >> 24))).count();
        assert!((125..=131).contains(&half) && soft <= 12, "{half} {soft}");
    }

    #[test]
    fn the_coin_stays_in_its_place() {
        let n = SHEET * SCALE;
        let mut out = vec![1u32; (n * n) as usize];
        coin::paint(&mut out, n, SCALE);
        let r = coin::RECT.map(|v| v * SCALE);
        let inside = |i: usize| (r[0]..r[2]).contains(&(i as u32 % n)) && (r[1]..r[3]).contains(&(i as u32 / n));
        assert!(out.iter().enumerate().all(|(i, v)| inside(i) || *v == 1));
        // Clear at its corners, solid in the middle.
        assert_eq!(out[(r[1] * n + r[0]) as usize], 0);
        assert_eq!(out[((r[1] + r[3]) / 2 * n + (r[0] + r[2]) / 2) as usize] >> 24, 0x80);
    }

    #[test]
    fn sword_fill_sits_inside_it() {
        for mirror in [false, true] {
            let (px, f) = paint_sword(600, 40, mirror);
            assert_eq!(px.len(), 600 * 40 * 4);
            assert!(f[0] > 0.0 && f[2] < 600.0 && f[0] < f[2] && f[1] > 0.0 && f[3] < 40.0, "{f:?}");
            // Something drawn at both ends.
            let a = |x: usize| (0..40).map(|y| px[(y * 600 + x) * 4 + 3] as u32).sum::<u32>();
            assert!(a(10) > 0 && a(590) > 0);
        }
    }

    #[test]
    fn redrawn_pieces_stay_inside_the_sheet() {
        for r in REDRAWN {
            assert!(r[0] < r[2] && r[1] < r[3] && r[2] <= SHEET && r[3] <= SHEET);
        }
        let t = vec![0x8040_4040u32; (SHEET * SHEET) as usize];
        let hi = hires_sheet(&t, None, false);
        assert_eq!(hi.len(), (SHEET * SCALE * SHEET * SCALE) as usize);
        // Outside the pieces: the original, enlarged.
        assert_eq!(hi[(250 * SCALE * SHEET * SCALE + 250 * SCALE) as usize], 0x8040_4040);
    }
}
