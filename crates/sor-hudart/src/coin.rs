//! The HUD's coin (beside "x 4"), drawn in code: the game's is a 21-texel
//! picture of a worn bronze coin with a head on it. The design is kept
//! (bronze disc, raised rim lit from the top right, a head facing left
//! with silver worn through on its high spots); it is modelled here as a
//! relief and lit, so it stays sharp at any resolution.

use tiny_skia::{FillRule, LineCap, Mask, PathBuilder, Stroke, Transform};

use crate::blur::blur;

/// The coin's centre and half size in the sheet's texels, measured on the
/// game's picture.
const CENTRE: [f32; 2] = [44.2, 220.6];
const HALF: [f32; 2] = [10.0, 10.75];
/// The sheet rectangle the game's coin fills (nothing else is in it).
pub const RECT: [u32; 4] = [33, 208, 56, 232];

/// The head's outline from the hairline round (unit coin, facing left).
const HEAD: &[(f32, f32)] = &[
    (-0.20, -0.45), (-0.27, -0.34), (-0.30, -0.22), (-0.31, -0.15), (-0.34, -0.08), (-0.43, 0.04), (-0.41, 0.075), (-0.34, 0.08),
    (-0.365, 0.12), (-0.375, 0.145), (-0.33, 0.165), (-0.365, 0.195), (-0.355, 0.225), (-0.325, 0.25), (-0.345, 0.31), (-0.31, 0.37),
    (-0.23, 0.385), (-0.10, 0.345), (-0.05, 0.39), (-0.06, 0.50), (-0.15, 0.63), (-0.06, 0.685), (0.12, 0.665), (0.28, 0.70),
    (0.38, 0.66), (0.31, 0.52), (0.29, 0.38), (0.34, 0.24), (0.41, 0.08), (0.43, -0.12), (0.37, -0.32), (0.22, -0.48),
    (0.02, -0.55), (-0.13, -0.52),
];
/// The hair above the wreath and at the nape.
const HAIR: &[(f32, f32)] = &[
    (-0.24, -0.38), (-0.12, -0.36), (0.02, -0.28), (0.07, -0.14), (0.06, -0.02), (0.16, 0.00), (0.19, 0.14), (0.24, 0.27),
    (0.34, 0.24), (0.41, 0.08), (0.43, -0.12), (0.37, -0.32), (0.22, -0.48), (0.02, -0.55), (-0.13, -0.52), (-0.21, -0.45),
];

/// A smooth closed (or open) curve through `p` (Catmull-Rom).
fn curve(p: &[(f32, f32)], closed: bool) -> Option<tiny_skia::Path> {
    let n = p.len() as isize;
    let at = |i: isize| if closed { p[i.rem_euclid(n) as usize] } else { p[i.clamp(0, n - 1) as usize] };
    let mut b = PathBuilder::new();
    b.move_to(p[0].0, p[0].1);
    for i in 0..if closed { n } else { n - 1 } {
        let (a, q, r, s) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        b.cubic_to(q.0 + (r.0 - a.0) / 6.0, q.1 + (r.1 - a.1) / 6.0, r.0 - (s.0 - q.0) / 6.0, r.1 - (s.1 - q.1) / 6.0, r.0, r.1);
    }
    if closed {
        b.close();
    }
    b.finish()
}

/// The relief being built: heights in pixels of a square whose middle is
/// the coin's.
struct Relief {
    n: u32,
    /// Pixels per unit (the coin's radius).
    r: f32,
    h: Vec<f32>,
}

impl Relief {
    fn cover(&self, path: &tiny_skia::Path, stroke: Option<f32>) -> Vec<f32> {
        let mid = self.n as f32 / 2.0;
        let ts = Transform::from_row(self.r, 0.0, 0.0, self.r, mid, mid);
        let Some(mut m) = Mask::new(self.n, self.n) else { return vec![0.0; self.h.len()] };
        let outline = stroke.and_then(|w| path.stroke(&Stroke { width: w, line_cap: LineCap::Round, ..Default::default() }, self.r));
        m.fill_path(outline.as_ref().unwrap_or(path), FillRule::Winding, true, ts);
        m.data().iter().map(|&v| f32::from(v) / 255.0).collect()
    }

    /// Raises (or, below 0, cuts) a shape by `up`, its edge rounded over
    /// `soft` (both in units of the coin's radius).
    fn raise(&mut self, path: Option<tiny_skia::Path>, stroke: Option<f32>, up: f32, soft: f32) {
        let Some(path) = path else { return };
        let mut c = self.cover(&path, stroke);
        blur(&mut c, self.n as usize, soft * self.r);
        for (h, c) in self.h.iter_mut().zip(c) {
            *h += c * up * self.r;
        }
    }
}

/// The coin lit, as straight RGBA in 0..1, `n` pixels square with radius
/// `r` pixels.
fn render(n: u32, r: f32) -> Vec<[f32; 4]> {
    let mut m = Relief { n, r, h: vec![0.0; (n * n) as usize] };
    let circle = |x: f32, y: f32, r: f32| PathBuilder::from_circle(x, y, r);
    // The flan, a little uneven like a struck coin, and its rim.
    let edge: Vec<(f32, f32)> = (0..24)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 24.0;
            let k = 0.985 + 0.012 * (3.0 * a + 0.7).sin() + 0.008 * (7.0 * a).cos();
            (a.cos() * k, a.sin() * k)
        })
        .collect();
    let flan = m.cover(&curve(&edge, true).unwrap_or_else(|| PathBuilder::from_circle(0.0, 0.0, 0.98).expect("circle")), None);
    m.raise(curve(&edge, true), None, 0.10, 0.035);
    m.raise(circle(0.01, -0.01, 0.915), Some(0.085), 0.085, 0.022);
    // Beads inside the rim.
    for i in 0..40 {
        let a = i as f32 * std::f32::consts::TAU / 40.0;
        m.raise(circle(a.cos() * 0.785, a.sin() * 0.785, 0.026), None, 0.035, 0.009);
    }
    // The head: a broad swell under a crisp edge.
    m.raise(curve(HEAD, true), None, 0.075, 0.016);
    m.raise(curve(HEAD, true), None, 0.16, 0.085);
    // Cheek, jaw, brow, nose, lips, chin.
    m.raise(circle(-0.12, 0.10, 0.13), None, 0.07, 0.06);
    m.raise(curve(&[(-0.24, 0.33), (-0.08, 0.28), (0.06, 0.14)], false), Some(0.06), 0.03, 0.03);
    m.raise(curve(&[(-0.30, -0.16), (-0.22, -0.18), (-0.13, -0.14)], false), Some(0.04), 0.045, 0.014);
    m.raise(curve(&[(-0.32, -0.08), (-0.38, 0.03)], false), Some(0.05), 0.03, 0.018);
    m.raise(curve(&[(-0.36, 0.135), (-0.29, 0.14)], false), Some(0.025), 0.02, 0.008);
    m.raise(curve(&[(-0.34, 0.205), (-0.28, 0.20)], false), Some(0.025), 0.02, 0.008);
    m.raise(curve(&[(-0.36, 0.17), (-0.25, 0.165)], false), Some(0.016), -0.03, 0.006);
    // The eye: socket, lids, ball.
    m.raise(circle(-0.215, -0.09, 0.055), None, -0.06, 0.022);
    m.raise(circle(-0.225, -0.085, 0.026), None, 0.05, 0.008);
    m.raise(curve(&[(-0.275, -0.09), (-0.22, -0.125), (-0.15, -0.08)], false), Some(0.016), 0.03, 0.006);
    // The ear.
    m.raise(curve(&[(0.08, 0.10), (0.05, 0.02), (0.10, -0.03), (0.15, 0.02), (0.11, 0.10), (0.08, 0.13)], false), Some(0.028), 0.05, 0.009);
    // The hair, in locks from the crown.
    m.raise(curve(HAIR, true), None, 0.045, 0.02);
    for i in 0..13 {
        let t = i as f32 / 12.0;
        let a = -2.75 + t * 3.15;
        let (c, s) = (a.cos(), a.sin());
        let (x, y) = (0.10, -0.16);
        let k = if i % 2 == 0 { 1.0 } else { 0.94 };
        m.raise(
            curve(&[(x + c * 0.10, y + s * 0.10), (x + c * 0.20 - s * 0.03, y + s * 0.21 + c * 0.03), (x + c * 0.31 * k, y + s * 0.36 * k)], false),
            Some(0.022),
            -0.045,
            0.010,
        );
    }
    for (x, y) in [(0.24, 0.10), (0.30, 0.16), (0.27, 0.22), (0.33, 0.05)] {
        m.raise(circle(x, y, 0.028), None, 0.035, 0.012);
    }
    // The wreath: a band of leaves from the brow to the nape, and its tie.
    let (from, over, to) = ((-0.24, -0.30), (0.06, -0.30), (0.33, 0.02));
    for i in 0..9 {
        let t = i as f32 / 8.0;
        let u = 1.0 - t;
        let p = (u * u * from.0 + 2.0 * u * t * over.0 + t * t * to.0, u * u * from.1 + 2.0 * u * t * over.1 + t * t * to.1);
        let d = (2.0 * u * (over.0 - from.0) + 2.0 * t * (to.0 - over.0), 2.0 * u * (over.1 - from.1) + 2.0 * t * (to.1 - over.1));
        let l = d.0.hypot(d.1).max(1e-3);
        let (dx, dy) = (d.0 / l, d.1 / l);
        for side in [-1.0f32, 1.0] {
            let tip = (p.0 - dx * 0.075 + dy * side * 0.06, p.1 - dy * 0.075 - dx * side * 0.06);
            m.raise(curve(&[(p.0, p.1), tip], false), Some(0.036), 0.055, 0.009);
        }
    }
    m.raise(curve(&[(0.34, 0.05), (0.42, 0.16), (0.40, 0.30)], false), Some(0.024), 0.05, 0.010);
    m.raise(curve(&[(0.34, 0.05), (0.47, 0.10), (0.51, 0.22)], false), Some(0.022), 0.045, 0.010);
    // Neck muscle and the drapery at the bust.
    m.raise(curve(&[(0.16, 0.24), (0.08, 0.42), (-0.03, 0.58)], false), Some(0.05), 0.035, 0.025);
    m.raise(curve(&[(-0.08, 0.58), (0.10, 0.60), (0.31, 0.57)], false), Some(0.022), -0.03, 0.010);

    // Wear and pits: two sizes of noise.
    let noise = |x: f32, y: f32, seed: u32| -> f32 {
        let hash = |x: i32, y: i32| {
            let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ seed;
            h ^= h >> 15;
            h = h.wrapping_mul(0x2c1b_3c6d);
            h ^= h >> 12;
            (h & 0xffff) as f32 / 65535.0 - 0.5
        };
        let (ix, iy) = (x.floor(), y.floor());
        let (tx, ty) = (x - ix, y - iy);
        let (tx, ty) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
        let (i, j) = (ix as i32, iy as i32);
        let a = hash(i, j) + (hash(i + 1, j) - hash(i, j)) * tx;
        let b = hash(i, j + 1) + (hash(i + 1, j + 1) - hash(i, j + 1)) * tx;
        a + (b - a) * ty
    };
    let w = n as usize;
    let mid = n as f32 / 2.0;
    for (i, h) in m.h.iter_mut().enumerate() {
        let (x, y) = (((i % w) as f32 - mid) / r, ((i / w) as f32 - mid) / r);
        *h += (noise(x * 9.0, y * 9.0, 7) * 0.016 + noise(x * 26.0, y * 26.0, 3) * 0.006) * r;
    }
    // High and low spots against their surroundings: silver worn through
    // on the high ones, dirt in the low ones.
    let mut around = m.h.clone();
    blur(&mut around, w, 0.07 * r);

    let light = {
        let l = [0.52f32, -0.62, 0.62];
        let k = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        l.map(|v| v / k)
    };
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0));
    let mut out = vec![[0.0; 4]; w * w];
    for y in 1..w - 1 {
        for x in 1..w - 1 {
            let i = y * w + x;
            let a = flan[i];
            if a <= 0.0 {
                continue;
            }
            let (dx, dy) = ((m.h[i + 1] - m.h[i - 1]) * 0.5, (m.h[i + w] - m.h[i - w]) * 0.5);
            let k = 1.0 / (dx * dx + dy * dy + 1.0).sqrt();
            let nrm = [-dx * k, -dy * k, k];
            let d = (nrm[0] * light[0] + nrm[1] * light[1] + nrm[2] * light[2]).max(0.0);
            // Halfway between the light and the eye.
            let hz = (2.0 * (1.0 + light[2])).sqrt();
            let s = ((nrm[0] * light[0] + nrm[1] * light[1] + nrm[2] * (light[2] + 1.0)) / hz).max(0.0);
            let up = (m.h[i] - around[i]) / r;
            let (ux, uy) = ((x as f32 - mid) / r, (y as f32 - mid) / r);
            let stain = noise(ux * 4.0, uy * 4.0, 11);
            let bronze = mix([0.40, 0.31, 0.215], [0.33, 0.31, 0.27], 0.5 + stain * 1.6);
            let silver = [0.74, 0.725, 0.68];
            // The rim is worn less than the head.
            let rim = ((ux.hypot(uy) - 0.82) / 0.04).clamp(0.0, 1.0);
            let worn = ((up - 0.004) / 0.030).clamp(0.0, 1.0) * (0.75 - 0.45 * rim);
            let base = mix(bronze, silver, worn);
            let dirt = 1.0 - (-up / 0.032).clamp(0.0, 1.0) * 0.62;
            let lit = (0.16 + 1.02 * d) * dirt;
            let shine = s.powi(26) * (0.10 + 0.55 * worn) * dirt;
            let c = [0, 1, 2].map(|j| (base[j] * lit + shine * [1.0, 0.98, 0.93][j]).clamp(0.0, 1.0));
            // A thin dark edge, as the game's pictures have.
            let e = ((ux * ux + uy * uy).sqrt() - 0.93) / 0.05;
            let c = mix(c, [0.07, 0.055, 0.04], e.clamp(0.0, 1.0) * 0.75);
            out[i] = [c[0], c[1], c[2], a];
        }
    }
    out
}

/// Draws the coin over the game's in the sheet's copy (`n` wide, `scale`
/// pixels a texel).
pub fn paint(out: &mut [u32], n: u32, scale: u32) {
    // Twice as large, then averaged down.
    const OVER: u32 = 2;
    let s = (scale * OVER) as f32;
    let r = HALF[1] * s;
    let size = (2.0 * r) as u32 + 16;
    let pic = render(size, r);
    let squash = HALF[1] / HALF[0];
    let mid = size as f32 / 2.0;
    let at = |x: f32, y: f32| -> [f32; 4] {
        let (fx, fy) = (x.floor(), y.floor());
        let (tx, ty) = (x - fx, y - fy);
        let px = |dx: i64, dy: i64| -> [f32; 4] {
            let (x, y) = (fx as i64 + dx, fy as i64 + dy);
            if x < 0 || y < 0 || x >= i64::from(size) || y >= i64::from(size) {
                return [0.0; 4];
            }
            let p = pic[(y * i64::from(size) + x) as usize];
            [p[0] * p[3], p[1] * p[3], p[2] * p[3], p[3]]
        };
        let (a, b, c, d) = (px(0, 0), px(1, 0), px(0, 1), px(1, 1));
        [0, 1, 2, 3].map(|i| (a[i] * (1.0 - tx) + b[i] * tx) * (1.0 - ty) + (c[i] * (1.0 - tx) + d[i] * tx) * ty)
    };
    for y in RECT[1] * scale..RECT[3] * scale {
        for x in RECT[0] * scale..RECT[2] * scale {
            let mut acc = [0f32; 4];
            for j in 0..OVER {
                for i in 0..OVER {
                    let tx = (x as f32 + (i as f32 + 0.5) / OVER as f32) / scale as f32;
                    let ty = (y as f32 + (j as f32 + 0.5) / OVER as f32) / scale as f32;
                    let p = at((tx - CENTRE[0]) * s * squash + mid - 0.5, (ty - CENTRE[1]) * s + mid - 0.5);
                    for (a, p) in acc.iter_mut().zip(p) {
                        *a += p / (OVER * OVER) as f32;
                    }
                }
            }
            out[(y * n + x) as usize] = crate::blur::pack(acc);
        }
    }
}
