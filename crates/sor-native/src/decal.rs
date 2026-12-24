//! Blood decals the PC way (F1 > Display > World > Blood look: Realistic).
//!
//! The game keeps each splat as a flat textured quad hovering a few units
//! over the ground (`classSCR_BLOOD`, one strip run per splat; see
//! `sor-machine` `native/fx.rs`). Drawn as is, a splat is a flat square:
//! it floats over dips in the sand, sinks into bumps, hangs in the air off
//! a step and fights the ground for depth.
//!
//! Here each splat becomes a projected decal: a thin box around the quad
//! (its plane, its texture cell's extent), drawn by its back faces with no
//! depth test. The fragment shader (`backend/decal.wgsl`) reads the scene
//! depth under each pixel, turns it back into a world point and paints it
//! when that point lies inside the box and its surface faces the splat:
//! the blood lies on whatever the ground really is (steps, slopes, uneven
//! sand, the parallax-free level surface), never floats and never
//! flickers. The texture coordinates come from the quad's own mapping
//! (world point to S T, fitted to its corners), so the splat keeps the
//! game's shape, placement and size.

use crate::fx::StripDraw;
use crate::items::Mat4;

/// One corner of a decal box, as `decal.wgsl` reads it. Every corner of a
/// box carries the whole decal (the rows are the same on all of them).
#[derive(Debug, Clone, Copy, PartialEq, Default, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct DecalVertex {
    /// GS screen position (as `FxVertex::xy`).
    pub xy: [f32; 2],
    /// Seconds since the splat was first seen (wet to dry).
    pub age: f32,
    /// The splat's strength (0..1): the game's alpha.
    pub alpha: f32,
    /// World point (x, y, z, 1) to S (normalized texture coordinate).
    pub s_row: [f32; 4],
    /// World point to T.
    pub t_row: [f32; 4],
    /// World point to the signed distance from the splat's plane (world
    /// units, positive toward the eye); xyz is the plane's unit normal.
    pub h_row: [f32; 4],
    /// The splat's texture cell: S min, S max, T min, T max.
    pub rect: [f32; 4],
    /// The game's vertex colour (0x80 = 1).
    pub rgba: [u8; 4],
    pub _pad: [f32; 3],
}

/// One splat: its plane and texture mapping in world space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decal {
    /// Centre of its corners.
    pub origin: [f32; 3],
    /// Unit normal (any side; [`decal_box`] turns it to the eye).
    pub normal: [f32; 3],
    /// Two unit axes in the plane.
    pub e1: [f32; 3],
    pub e2: [f32; 3],
    /// The corners' extent along `e1`, `e2` (from `origin`).
    pub x: [f32; 2],
    pub y: [f32; 2],
    /// S and T as world rows (`s = s_row . (p, 1)`).
    pub s_row: [f32; 4],
    pub t_row: [f32; 4],
    pub rect: [f32; 4],
    pub rgba: [u8; 4],
}

impl Decal {
    /// A key that stays the same while the splat lies where it is (for its
    /// age): its centre to 2 world units and its texture cell.
    pub fn key(&self) -> (i32, i32, i32, u16, u16) {
        let q = |v: f32| (v / 2.0).round() as i32;
        let r = |v: f32| (v * 4096.0).round() as u16;
        (q(self.origin[0]), q(self.origin[1]), q(self.origin[2]), r(self.rect[0]), r(self.rect[2]))
    }
}

type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn scale(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn unit(a: V3) -> Option<V3> {
    let l = dot(a, a).sqrt();
    (l > 1e-6 && l.is_finite()).then(|| scale(a, 1.0 / l))
}

/// Corners further than this from the fitted plane (world units): the run
/// is not one flat splat, and the draw stays the game's way.
const FLAT: f32 = 1.5;

/// The splats of a blood strip: one per strip run (a run of vertices whose
/// triangles share edges; the game makes one 4-vertex run per splat).
/// `None` when a run is not a flat splat the decal can stand in for (the
/// draw is then drawn the game's way).
pub fn strip_decals(d: &StripDraw) -> Option<Vec<Decal>> {
    let v = &d.verts;
    let emits = |k: usize| k >= 2 && v[k].rgbf[3] & 2 == 0;
    let mut out = Vec::new();
    let mut k = 0;
    while k < v.len() {
        if !emits(k) {
            k += 1;
            continue;
        }
        let mut j = k;
        while j + 1 < v.len() && emits(j + 1) {
            j += 1;
        }
        let run = &v[k - 2..=j];
        out.push(run_decal(run)?);
        k = j + 1;
    }
    Some(out)
}

fn run_decal(run: &[crate::fx::StripVertex]) -> Option<Decal> {
    let n = run.len() as f32;
    let pts: Vec<V3> = run.iter().map(|v| v.pos).collect();
    let o = scale(pts.iter().fold([0.0; 3], |a, &p| add(a, p)), 1.0 / n);
    // Normal: the sum of the run's triangles' (Newell-style, sign-aligned).
    let mut nsum = [0.0f32; 3];
    for t in 0..run.len().saturating_sub(2) {
        let c = cross(sub(pts[t + 1], pts[t]), sub(pts[t + 2], pts[t]));
        let c = if dot(c, nsum) < 0.0 { scale(c, -1.0) } else { c };
        nsum = add(nsum, c);
    }
    let normal = unit(nsum)?;
    if pts.iter().any(|&p| dot(sub(p, o), normal).abs() > FLAT) {
        return None;
    }
    // Plane axes: e1 along the first edge, e2 = n x e1.
    let e1 = unit(sub(sub(pts[1], pts[0]), scale(normal, dot(sub(pts[1], pts[0]), normal))))?;
    let e2 = cross(normal, e1);
    let xy: Vec<[f32; 2]> = pts.iter().map(|&p| [dot(sub(p, o), e1), dot(sub(p, o), e2)]).collect();
    let st: Vec<[f32; 2]> = run.iter().map(|v| [v.st[0] as f32 / 4096.0, v.st[1] as f32 / 4096.0]).collect();
    // Least squares s = a + b x + c y (and t): 3x3 normal equations.
    let mut m = [[0f64; 3]; 3];
    let mut rs = [0f64; 3];
    let mut rt = [0f64; 3];
    for (p, q) in xy.iter().zip(&st) {
        let f = [1.0, p[0] as f64, p[1] as f64];
        for r in 0..3 {
            for c in 0..3 {
                m[r][c] += f[r] * f[c];
            }
            rs[r] += f[r] * q[0] as f64;
            rt[r] += f[r] * q[1] as f64;
        }
    }
    let cs = solve3(m, rs)?;
    let ct = solve3(m, rt)?;
    // World rows: s = a + b (e1 . (p - o)) + c (e2 . (p - o)).
    let row = |c: [f64; 3]| {
        let g = add(scale(e1, c[1] as f32), scale(e2, c[2] as f32));
        [g[0], g[1], g[2], c[0] as f32 - dot(g, o)]
    };
    let (s_row, t_row) = (row(cs), row(ct));
    // The fit must reproduce the corners (an affine mapping): otherwise the
    // texture would slide.
    for (p, q) in pts.iter().zip(&st) {
        let s = dot([s_row[0], s_row[1], s_row[2]], *p) + s_row[3];
        let t = dot([t_row[0], t_row[1], t_row[2]], *p) + t_row[3];
        if (s - q[0]).abs() > 0.01 || (t - q[1]).abs() > 0.01 {
            return None;
        }
    }
    let span = |f: &dyn Fn(&[f32; 2]) -> f32| {
        xy.iter().fold([f32::MAX, f32::MIN], |a, p| [a[0].min(f(p)), a[1].max(f(p))])
    };
    let (x, y) = (span(&|p| p[0]), span(&|p| p[1]));
    let rect = st.iter().fold([f32::MAX, f32::MIN, f32::MAX, f32::MIN], |a, q| [a[0].min(q[0]), a[1].max(q[0]), a[2].min(q[1]), a[3].max(q[1])]);
    let mut c = [0u32; 4];
    for v in run {
        for l in 0..3 {
            c[l] += v.rgbf[l] as u32;
        }
        c[3] += (v.rgbf[3] & !3) as u32;
    }
    let rgba = c.map(|x| (x / run.len() as u32).min(255) as u8);
    Some(Decal { origin: o, normal, e1, e2, x, y, s_row, t_row, rect, rgba })
}

fn solve3(m: [[f64; 3]; 3], r: [f64; 3]) -> Option<[f64; 3]> {
    let det = |a: [[f64; 3]; 3]| {
        a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
    };
    let d = det(m);
    if d.abs() < 1e-9 {
        return None;
    }
    let mut out = [0f64; 3];
    for c in 0..3 {
        let mut a = m;
        for row in 0..3 {
            a[row][c] = r[row];
        }
        out[c] = det(a) / d;
    }
    Some(out)
}

/// The column-major 4x4 inverse (None when singular).
pub fn invert(m: &Mat4) -> Option<Mat4> {
    let mut a = [[0f64; 8]; 4];
    for r in 0..4 {
        for c in 0..4 {
            a[r][c] = m[c][r] as f64;
        }
        a[r][4 + r] = 1.0;
    }
    for col in 0..4 {
        let piv = (col..4).max_by(|&x, &y| a[x][col].abs().total_cmp(&a[y][col].abs()))?;
        if a[piv][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, piv);
        let d = a[col][col];
        for k in 0..8 {
            a[col][k] /= d;
        }
        for r in 0..4 {
            if r != col {
                let f = a[r][col];
                if f != 0.0 {
                    for k in 0..8 {
                        a[r][k] -= f * a[col][k];
                    }
                }
            }
        }
    }
    let mut o = [[0f32; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            o[c][r] = a[r][4 + c] as f32;
        }
    }
    Some(o)
}

fn mul(m: &Mat4, p: [f32; 4]) -> [f32; 4] {
    let mut o = [0.0f32; 4];
    for (c, col) in m.iter().enumerate() {
        for l in 0..4 {
            o[l] += col[l] * p[c];
        }
    }
    o
}

/// The eye in world space for the screen matrix `ws` (GS pixels): the one
/// point whose screen x, y and w are all zero.
pub fn eye(inv_ws: &Mat4) -> Option<V3> {
    let h = mul(inv_ws, [0.0, 0.0, 1.0, 0.0]);
    (h[3].abs() > 1e-12).then(|| [h[0] / h[3], h[1] / h[3], h[2] / h[3]])
}

/// How far the box reaches from the splat's plane: toward the eye
/// (`above`) and away from it (`below`), in world units. The game lifts its
/// quads ~5 units over the ground; below reaches into dips and down a
/// step, above stays under feet and bodies lying on the blood.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    pub above: f32,
    pub below: f32,
}

impl Default for Reach {
    fn default() -> Self {
        Reach { above: 8.0, below: 26.0 }
    }
}

/// Nearest view depth kept (world units in front of the eye).
const NEAR_W: f32 = 1.0;

/// The decal's box as screen triangles (its back faces, cut at the near
/// plane), every corner carrying the decal. Nothing when the box lies
/// wholly behind the eye.
pub fn decal_box(dec: &Decal, ws: &Mat4, eye: V3, reach: Reach, age: f32, out: &mut Vec<DecalVertex>) {
    // Normal toward the eye.
    let n = if dot(sub(eye, dec.origin), dec.normal) < 0.0 { scale(dec.normal, -1.0) } else { dec.normal };
    let h_row = [n[0], n[1], n[2], -dot(n, dec.origin)];
    let base = DecalVertex {
        xy: [0.0; 2],
        age,
        alpha: (dec.rgba[3] as f32 / 128.0).min(1.0),
        s_row: dec.s_row,
        t_row: dec.t_row,
        h_row,
        rect: dec.rect,
        rgba: dec.rgba,
        _pad: [0.0; 3],
    };
    let corner = |i: usize| -> V3 {
        let x = dec.x[i & 1];
        let y = dec.y[(i >> 1) & 1];
        let h = if i & 4 != 0 { reach.above } else { -reach.below };
        add(add(add(dec.origin, scale(dec.e1, x)), scale(dec.e2, y)), scale(n, h))
    };
    let c: Vec<V3> = (0..8).map(corner).collect();
    let centre = scale(c.iter().fold([0.0; 3], |a, &p| add(a, p)), 1.0 / 8.0);
    // Faces as corner quads (any winding; facing is decided by the eye).
    const FACES: [[usize; 4]; 6] = [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]];
    for f in FACES {
        let fc = scale(f.iter().fold([0.0; 3], |a, &i| add(a, c[i])), 0.25);
        let mut fnrm = cross(sub(c[f[1]], c[f[0]]), sub(c[f[3]], c[f[0]]));
        if dot(fnrm, sub(fc, centre)) < 0.0 {
            fnrm = scale(fnrm, -1.0);
        }
        // Back face: its outward normal points away from the eye.
        if dot(fnrm, sub(eye, fc)) > 0.0 {
            continue;
        }
        let poly: Vec<[f32; 4]> = f.iter().map(|&i| mul(ws, [c[i][0], c[i][1], c[i][2], 1.0])).collect();
        let poly = clip_w(&poly);
        if poly.len() < 3 {
            continue;
        }
        let pts: Vec<DecalVertex> = poly.iter().map(|s| DecalVertex { xy: [s[0] / s[3], s[1] / s[3]], ..base }).collect();
        for i in 1..pts.len() - 1 {
            out.extend_from_slice(&[pts[0], pts[i], pts[i + 1]]);
        }
    }
}

/// The polygon (screen x, y, z, w) with the part nearer than [`NEAR_W`] cut
/// off.
fn clip_w(poly: &[[f32; 4]]) -> Vec<[f32; 4]> {
    let mut out = Vec::with_capacity(poly.len() + 2);
    for e in 0..poly.len() {
        let (p, q) = (poly[e], poly[(e + 1) % poly.len()]);
        let (dp, dq) = (p[3] - NEAR_W, q[3] - NEAR_W);
        if dp >= 0.0 {
            out.push(p);
        }
        if (dp >= 0.0) != (dq >= 0.0) {
            let t = dp / (dp - dq);
            out.push(std::array::from_fn(|l| (q[l] - p[l]) * t + p[l]));
        }
    }
    out
}

/// The most splats `decal.wgsl` takes in one draw.
pub const SPLATS: usize = 64;

/// One splat as `decal.wgsl`'s `Splat`: rows, cell, then age, strength and
/// the game's own darkness of it (its vertex colour, around 57/6/0 for
/// fresh blood: older or fainter splats keep theirs), and which of the
/// draw's two textures it uses.
pub fn splat_params(dec: &Decal, eye: V3, age: f32, tex: usize) -> [[f32; 4]; 5] {
    let n = if dot(sub(eye, dec.origin), dec.normal) < 0.0 { scale(dec.normal, -1.0) } else { dec.normal };
    let dark = (dec.rgba[0] as f32 / 57.0).clamp(0.55, 1.2);
    [dec.s_row, dec.t_row, [n[0], n[1], n[2], -dot(n, dec.origin)], dec.rect, [age, (dec.rgba[3] as f32 / 128.0).min(1.0), dark, tex as f32]]
}

/// How far a splat's box reaches from its middle.
fn size(d: &Decal, reach: Reach) -> f32 {
    let far = |r: [f32; 2]| r[0].abs().max(r[1].abs());
    (far(d.x).powi(2) + far(d.y).powi(2) + reach.above.max(reach.below).powi(2)).sqrt()
}

/// Whether two splats' boxes may touch.
fn touch(a: &Decal, b: &Decal, reach: Reach) -> bool {
    let d = sub(a.origin, b.origin);
    dot(d, d).sqrt() <= size(a, reach) + size(b, reach)
}

/// For each splat of a draw (at most [`SPLATS`]), the ones whose boxes may
/// touch its box, itself included, one bit each.
pub fn neighbours(splats: &[(Decal, usize)], reach: Reach) -> Vec<u64> {
    let mask = |a: &Decal| splats.iter().take(SPLATS).enumerate().fold(0, |m, (k, (b, _))| m | (touch(a, b, reach) as u64) << k);
    splats.iter().map(|(a, _)| mask(a)).collect()
}

/// Splits splats into draws of at most [`SPLATS`]. A pool (splats that
/// touch, one to the next) stays in one draw, since splats of different
/// draws do not run together; only a pool too big for that is cut.
pub fn batches(splats: Vec<(Decal, usize)>, reach: Reach) -> Vec<Vec<(Decal, usize)>> {
    if splats.len() <= SPLATS {
        return vec![splats];
    }
    let mut left: Vec<usize> = (0..splats.len()).collect();
    let mut draws: Vec<Vec<usize>> = Vec::new();
    while !left.is_empty() {
        let mut pool = vec![left.remove(0)];
        let mut at = 0;
        while at < pool.len() {
            let a = splats[pool[at]].0;
            left.retain(|&k| {
                let near = touch(&a, &splats[k].0, reach);
                if near {
                    pool.push(k);
                }
                !near
            });
            at += 1;
        }
        // In the order found, a cut goes between splats far apart in it.
        for part in pool.chunks(SPLATS) {
            match draws.iter_mut().find(|d| d.len() + part.len() <= SPLATS) {
                Some(d) => d.extend(part),
                None => draws.push(part.to_vec()),
            }
        }
    }
    draws
        .into_iter()
        .map(|mut d| {
            d.sort_unstable();
            d.into_iter().map(|k| splats[k]).collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx::StripVertex;
    use crate::items::{Camera, Material};

    fn sv(p: [f32; 3], st: [u16; 2], f: u8) -> StripVertex {
        StripVertex { pos: p, st, rgbf: [57, 6, 0, f] }
    }

    /// The arena's splats as the game sends them (one 4-vertex run each,
    /// 5 units over the sand).
    fn strip() -> StripDraw {
        let verts = vec![
            sv([2545.68, 4.95, -5370.22], [1152, 2816], 122),
            sv([2595.80, 4.97, -5383.60], [2176, 2816], 122),
            sv([2532.31, 5.03, -5420.34], [1152, 4096], 120),
            sv([2582.43, 5.05, -5433.72], [2176, 4096], 120),
            sv([2520.92, 4.97, -5349.87], [0, 2816], 122),
            sv([2572.40, 4.95, -5342.55], [1152, 2816], 122),
            sv([2528.23, 5.05, -5401.35], [0, 4096], 120),
            sv([2579.71, 5.03, -5394.04], [1152, 4096], 120),
        ];
        StripDraw { camera: Camera::default(), material: Material::default(), gs_alpha: None, alpha_rgb_only: None, clip: false, verts }
    }

    #[test]
    fn a_pool_stays_in_one_draw() {
        let reach = Reach { above: 8.0, below: 26.0 };
        let one = strip_decals(&strip()).expect("flat splats")[0];
        // 30 pools of 5 touching splats, far from each other, mixed up.
        let at = |k: usize| {
            let (pool, n) = (k % 30, k / 30);
            let o = one.origin;
            Decal { origin: [o[0] + pool as f32 * 1000.0 + n as f32 * 20.0, o[1], o[2]], ..one }
        };
        let all: Vec<_> = (0..150).map(|k| (at(k), k % 2)).collect();
        let draws = batches(all, reach);
        assert_eq!(draws.iter().map(Vec::len).sum::<usize>(), 150);
        assert!(draws.iter().all(|d| d.len() <= SPLATS));
        for d in &draws {
            for near in neighbours(d, reach) {
                assert_eq!(near.count_ones(), 5, "its whole pool, nothing else");
            }
        }
        // One pool of 200 has to be cut, but loses nothing.
        let big: Vec<_> = (0..200).map(|k| (Decal { origin: [k as f32 * 20.0, 0.0, 0.0], ..one }, 0)).collect();
        let draws = batches(big, reach);
        assert_eq!(draws.iter().map(Vec::len).collect::<Vec<_>>(), [64, 64, 64, 8]);
    }

    #[test]
    fn one_decal_per_splat_reproducing_its_mapping() {
        let d = strip_decals(&strip()).expect("flat splats");
        assert_eq!(d.len(), 2);
        let s = |dec: &Decal, p: V3| (dot([dec.s_row[0], dec.s_row[1], dec.s_row[2]], p) + dec.s_row[3], dot([dec.t_row[0], dec.t_row[1], dec.t_row[2]], p) + dec.t_row[3]);
        let (a, b) = s(&d[0], [2582.43, 5.05, -5433.72]);
        assert!((a - 2176.0 / 4096.0).abs() < 1e-3 && (b - 1.0).abs() < 1e-3, "{a} {b}");
        // The plane is the ground's (y up), the cell the quad's.
        assert!(d[0].normal[1].abs() > 0.99);
        assert_eq!(d[1].rect, [0.0, 1152.0 / 4096.0, 2816.0 / 4096.0, 1.0]);
        // Projected straight down onto the sand 5 units below, a point keeps
        // the quad's texture coordinate.
        let (a2, b2) = s(&d[0], [2582.43, 0.0, -5433.72]);
        assert!((a2 - a).abs() < 1e-3 && (b2 - b).abs() < 1e-3);
    }

    #[test]
    fn bent_runs_stay_the_games_way() {
        let mut s = strip();
        s.verts[3].pos[1] += 10.0;
        assert!(strip_decals(&s).is_none());
    }

    #[test]
    fn eye_of_a_perspective_screen_matrix() {
        // Camera at (10, 200, 30) looking down -z: x' = 100 (x - 10) + 2048 w,
        // w = -(z - 30).
        let ws: Mat4 = [[100.0, 0.0, 0.0, 0.0], [0.0, 100.0, 0.0, 0.0], [-2048.0, -2048.0, 0.0, -1.0], [-1000.0 + 61440.0, -20000.0 + 61440.0, 5000.0, 30.0]];
        let e = eye(&invert(&ws).unwrap()).unwrap();
        assert!((e[0] - 10.0).abs() < 1e-2 && (e[1] - 200.0).abs() < 1e-2 && (e[2] - 30.0).abs() < 1e-2, "{e:?}");
    }

    #[test]
    fn box_draws_back_faces_covering_the_splat() {
        let d = strip_decals(&strip()).unwrap();
        // Looking straight down from 300 over the first splat: the bottom
        // and the four sides are back faces (the top is the front).
        let o = d[0].origin;
        let eye = [o[0], 300.0, o[2]];
        // x' = 10 (x - ex) / w, y' = 10 (z - ez) / w with w = ey - y.
        let ws: Mat4 = [[10.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, -1.0], [0.0, 10.0, 0.0, 0.0], [-10.0 * eye[0], -10.0 * eye[2], 1.0, 300.0]];
        let mut out = Vec::new();
        decal_box(&d[0], &ws, eye, Reach::default(), 0.0, &mut out);
        assert_eq!(out.len(), 30);
        // The bottom face is further than the quad: it covers more screen
        // than the quad's own corners.
        let xs: Vec<f32> = out.iter().map(|v| v.xy[0]).collect();
        let span = xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min);
        assert!(span > 0.0);
        // The normal faces the eye.
        assert!(out[0].h_row[1] > 0.99);
    }
}
