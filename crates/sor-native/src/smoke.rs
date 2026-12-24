//! Fire smoke the PC way (F1 > Display > World > Smoke look: Realistic).
//!
//! The game draws a fire's smoke as a pile of flat squares with one small
//! painted puff on each, facing the camera and tinted orange to black: they
//! cut hard lines where they meet walls and the ground, and nothing lights
//! them.
//!
//! Here every puff is a ball of smoke at the game's own place and size. The
//! fragment shader (`backend/smoke.wgsl`) follows the view ray through the
//! ball, stops at the scene depth (so smoke thins out softly against walls
//! and around characters), takes its density from a 3D noise that churns as
//! the puff rises, and lights it: the fire from below, the sun or moon, and
//! the area's ambient light, with the smoke shading itself.
//!
//! Render side only: where the smoke is, how much and how fast it fades
//! stay the game's.

use crate::items::{Camera, Mat4, Material};

/// The texture id of the noise atlas (no game texture: ids of those are
/// content hashes).
pub const NOISE_ID: u64 = 0x5347_4b4f_5f4e_4f49;
/// Side of the tiling noise volume, and of a slice with its one-texel rim.
pub const NOISE_N: usize = 64;
const TILE: usize = NOISE_N + 2;
/// Slices per row and column of the atlas.
const GRID: usize = 8;
/// The atlas is square, this many texels a side.
pub const ATLAS: usize = TILE * GRID;

/// One ball of smoke, world space.
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Puff {
    pub pos: [f32; 3],
    pub radius: f32,
    /// Offset into the noise: the puff's own shape.
    pub seed: [f32; 3],
    /// The game's opacity, 0..1.
    pub alpha: f32,
    /// The game's colour (1 = 0x80): from flame orange to near black.
    pub color: [f32; 3],
}

/// How much of a puff's colour is flame (as `smoke.wgsl`'s `heat`). The
/// game draws fire smoke and dust with the same puffs: a fire's are orange
/// (green 0.57 of red) until they cool to grey, dust is sand (0.86 and up).
pub fn heat(c: [f32; 3]) -> f32 {
    ((0.84 - c[1] / c[0].max(1e-3)) / 0.22).clamp(0.0, 1.0)
}

/// One puff of the sand that blows through the arenas, as the game keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct SandPuff {
    /// Its address in the game: the same while it lives.
    pub id: u32,
    pub pos: [f32; 3],
    /// Where its source is.
    pub from: [f32; 3],
    /// Half the side of the game's square (world units).
    pub half: f32,
    pub rgba: [u8; 4],
}

/// The arenas' drifting sand by its colour: a faint film (alpha 34 of 128
/// at most) of 133, 119, 95 and darker shades of it. Kicked up dust is
/// redder and denser, foam and smoke are grey.
pub fn is_sand(rgba: [u8; 4]) -> bool {
    let [r, g, b, a] = rgba.map(u32::from);
    r > 0 && a <= 40 && r >= g && 100 * g >= 85 * r && 100 * b >= 65 * r && 100 * b <= 80 * r
}

/// The game's radius (`SandPuff::half`) to the ball's (measured: what the
/// game draws of a puff, put back into the world).
const SAND_BALL: f32 = 2.95;
/// How fast the sand drifts (world units a second).
const SAND_WIND: f32 = 110.0;
/// From one gust to the next along the wind (world units).
const GUST: f32 = 420.0;

/// How strongly the wind blows (0 lull, 1 gust) `far` world units down the
/// wind from the source `from`, at `time` seconds. The gusts travel with
/// the sand, so one leaves the source, crosses the arena and is gone; each
/// source has its own.
pub fn gust(from: [f32; 3], far: f32, time: f32) -> f32 {
    let own = (from[0] * 0.37 + from[2] * 0.73).rem_euclid(1000.0) as i32;
    let x = (time * SAND_WIND - far) / GUST;
    let at = |x: f32, s: u32| {
        let (i, t) = (x.floor(), x - x.floor());
        let t = t * t * (3.0 - 2.0 * t);
        let v = |i: f32| hash(i as i32, own, 0, s)[0];
        v(i) + (v(i + 1.0) - v(i)) * t
    };
    let v = at(x, 21) * 0.7 + at(x * 2.3 + 5.0, 22) * 0.3;
    let v = ((v - 0.25) / 0.5).clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

/// The arena's drifting sand as balls of dust: the game's own puffs, where
/// they are and as big and dense as they are, `back` ticks before the last
/// one (`vel`: how far each went in it). Gusts thicken them and lift them
/// a little, lulls leave a thin haze. (Thinner than the game's numbers:
/// all of a cloud shows now, balls hold more than flat squares, and people
/// fight in it.)
pub fn sand_puffs(sand: &[SandPuff], vel: &[[f32; 3]], back: f32, time: f32, up: f32) -> Vec<Puff> {
    sand.iter()
        .zip(vel)
        .map(|(s, v)| {
            let (dx, dz) = (s.pos[0] - s.from[0], s.pos[2] - s.from[2]);
            let far = (dx * dx + dz * dz).sqrt();
            let g = gust(s.from, far, time);
            let radius = s.half * SAND_BALL * (0.9 + 0.15 * g);
            let mut pos: [f32; 3] = std::array::from_fn(|k| s.pos[k] - v[k] * back);
            // The faint tops of a gust, not its middle, reach over heads.
            pos[1] += up * radius * 0.12 * g;
            let h = hash(s.id as i32, (s.id >> 16) as i32, 7, 23);
            // Its slow roll down the wind shows in the noise.
            let seed = std::array::from_fn(|k| (h[k] - [dx, 0.0, dz][k] * 0.0004).rem_euclid(1.0));
            let alpha = (s.rgba[3] as f32 / 128.0 * (0.3 + 0.6 * g)).min(1.0);
            Puff { pos, radius, seed, alpha, color: std::array::from_fn(|k| s.rgba[k] as f32 / 128.0 * 0.9) }
        })
        .collect()
}

/// The smoke of one fire this frame.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SmokeDraw {
    pub camera: Camera,
    pub material: Material,
    pub puffs: Vec<Puff>,
    /// Where the flames are, and their size (world units).
    pub fire: [f32; 3],
    pub fire_size: f32,
    /// The fire's brightness now (its flicker, around 1; 0: no flames).
    pub fire_light: f32,
    /// Seconds: the smoke churns with it.
    pub time: f32,
    /// Direction to the sun or moon and its colour (black: none).
    pub sun_dir: [f32; 3],
    pub sun: [f32; 3],
    pub ambient: [f32; 3],
    /// World up, +1 or -1 along y.
    pub up: f32,
    /// What is left of a ball with the eye in it. 0 for smoke: a screen
    /// full of it hides the game. Thin sand stays, or it would come and go
    /// as the camera circles the player.
    #[serde(default)]
    pub inside: f32,
}

type V3 = [f32; 3];

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt().max(1e-9);
    a.map(|v| v / l)
}

/// The view with the eye at the origin: `ws` for eye-relative points, its
/// inverse, and the eye. In f64, so smoke far from the world's origin
/// (areas reach 40000 units) does not shake.
pub fn eye_view(ws: &Mat4) -> Option<(Mat4, Mat4, V3)> {
    let m: [[f64; 4]; 4] = std::array::from_fn(|c| std::array::from_fn(|r| ws[c][r] as f64));
    // The eye: x, y and w are 0 there.
    let row = |r: usize| [m[0][r], m[1][r], m[2][r]];
    let (a, b, c) = (row(0), row(1), row(3));
    let rhs = [-m[3][0], -m[3][1], -m[3][3]];
    let det = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| {
        a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
    };
    let d = det(a, b, c);
    if d == 0.0 || !d.is_finite() {
        return None;
    }
    let mut eye = [0f64; 3];
    for (k, e) in eye.iter_mut().enumerate() {
        let (mut a, mut b, mut c) = (a, b, c);
        (a[k], b[k], c[k]) = (rhs[0], rhs[1], rhs[2]);
        *e = det(a, b, c) / d;
    }
    let mut rel = m;
    for r in 0..4 {
        rel[3][r] = m[0][r] * eye[0] + m[1][r] * eye[1] + m[2][r] * eye[2] + m[3][r];
    }
    let inv = invert(&rel)?;
    let f = |m: &[[f64; 4]; 4]| -> Mat4 { std::array::from_fn(|c| std::array::from_fn(|r| m[c][r] as f32)) };
    Some((f(&rel), f(&inv), eye.map(|v| v as f32)))
}

/// Gauss-Jordan with row pivoting (columns are `m[c]`).
fn invert(m: &[[f64; 4]; 4]) -> Option<[[f64; 4]; 4]> {
    let mut a = [[0f64; 8]; 4];
    for (r, row) in a.iter_mut().enumerate() {
        for c in 0..4 {
            row[c] = m[c][r];
        }
        row[4 + r] = 1.0;
        let big = row[..4].iter().fold(0f64, |x, v| x.max(v.abs()));
        if big == 0.0 {
            return None;
        }
        row.iter_mut().for_each(|v| *v /= big);
    }
    for c in 0..4 {
        let p = (c..4).max_by(|&x, &y| a[x][c].abs().total_cmp(&a[y][c].abs()))?;
        a.swap(c, p);
        let d = a[c][c];
        if d == 0.0 || !d.is_finite() {
            return None;
        }
        a[c].iter_mut().for_each(|v| *v /= d);
        for r in 0..4 {
            if r != c {
                let k = a[r][c];
                let pivot = a[c];
                a[r].iter_mut().zip(pivot).for_each(|(v, p)| *v -= k * p);
            }
        }
    }
    Some(std::array::from_fn(|c| std::array::from_fn(|r| a[r][4 + c])))
}

/// A ball closer to the eye than this many of its radii is down to
/// [`SmokeDraw::inside`] (the eye is about to enter it: a screen full of
/// smoke hides the game and is the dearest kind to draw); it fades from
/// [`NEAR_FULL`].
const NEAR_GONE: f32 = 1.1;
const NEAR_FULL: f32 = 2.0;
/// Around the eye a ball's square does not fit in front of it: the whole
/// picture is covered instead, up to this many radii away (farther ones
/// are beside or behind the view).
const AROUND: f32 = 3.0;
/// More than any picture's size (GS pixels).
const COVER: f32 = 4096.0;

fn project(m: &Mat4, w: V3) -> [f32; 4] {
    std::array::from_fn(|l| m[0][l] * w[0] + m[1][l] * w[1] + m[2][l] * w[2] + m[3][l])
}

/// The puffs as camera-facing quads around their balls, far to near, in
/// `decal.wgsl`'s vertex layout with the fields renamed (`smoke.wgsl`).
/// `rel` and `eye` from [`eye_view`].
pub fn vertices(d: &SmokeDraw, rel: &Mat4, eye: V3, out: &mut Vec<crate::decal::DecalVertex>) {
    let sub = |a: V3, b: V3| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let mut order: Vec<(f32, V3, &Puff)> = d
        .puffs
        .iter()
        .map(|p| {
            let c = sub(p.pos, eye);
            (dot(c, c).sqrt(), c, p)
        })
        .collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0));
    let fire = sub(d.fire, eye);
    for (dist, c, p) in order {
        let r = p.radius;
        let near = ((dist / r - NEAR_GONE) / (NEAR_FULL - NEAR_GONE)).clamp(0.0, 1.0);
        let alpha = p.alpha * (d.inside + (1.0 - d.inside) * near * near * (3.0 - 2.0 * near));
        if r <= 0.0 || alpha < 0.004 {
            continue;
        }
        let mut q = [([0f32; 2], 0f32); 4];
        let mut ok = dist > r * 1.02;
        if ok {
            let n = c.map(|v| v / dist);
            let right = unit(cross(n, if n[1].abs() < 0.95 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }));
            let up = cross(right, n);
            // The ball's outline in perspective is a little wider than it.
            let h = r * dist / (dist * dist - r * r).sqrt();
            for (k, (sx, sy)) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter().enumerate() {
                let w: V3 = std::array::from_fn(|l| c[l] + (right[l] * sx + up[l] * sy) * h);
                let s = project(rel, w);
                ok &= s[3] > 1e-6;
                q[k] = ([s[0] / s[3], s[1] / s[3]], s[2] / s[3]);
            }
        }
        if !ok {
            // The way the eye looks.
            let ahead = unit([rel[0][3], rel[1][3], rel[2][3]]);
            if d.inside <= 0.0 || dist > r * AROUND || dot(c, ahead) < -r {
                continue;
            }
            let s = project(rel, ahead.map(|v| v * r));
            if s[3] <= 1e-6 {
                continue;
            }
            let [ox, oy] = [s[0] / s[3], s[1] / s[3]];
            q = [(-COVER, -COVER), (COVER, -COVER), (-COVER, COVER), (COVER, COVER)].map(|(x, y)| ([ox + x, oy + y], s[2] / s[3]));
        }
        let z = q.iter().map(|v| v.1).sum::<f32>() / 4.0;
        let v = |k: usize| crate::decal::DecalVertex {
            xy: q[k].0,
            age: z,
            alpha,
            s_row: [c[0], c[1], c[2], r],
            t_row: [fire[0], fire[1], fire[2], d.fire_size],
            h_row: [p.seed[0], p.seed[1], p.seed[2], 0.0],
            rect: [p.color[0], p.color[1], p.color[2], 0.0],
            rgba: [0; 4],
            _pad: [0.0; 3],
        };
        out.extend([v(0), v(1), v(2), v(1), v(3), v(2)]);
    }
}

fn hash(x: i32, y: i32, z: i32, s: u32) -> [f32; 3] {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f) ^ s.wrapping_mul(0x9e37_79b9);
    std::array::from_fn(|_| {
        h ^= h >> 16;
        h = h.wrapping_mul(0x7feb_352d);
        h ^= h >> 15;
        h = h.wrapping_mul(0x846c_a68b);
        h ^= h >> 16;
        (h >> 8) as f32 / (1u32 << 24) as f32
    })
}

/// Tiling billow noise (1 - distance to the nearest of `f`^3 scattered
/// points): rounded lumps with creases between them.
fn billow(p: V3, f: i32, s: u32) -> f32 {
    let q = p.map(|v| v * f as f32);
    let i = q.map(|v| v.floor() as i32);
    let mut best = 4f32;
    for z in -1..=1 {
        for y in -1..=1 {
            for x in -1..=1 {
                let c = [i[0] + x, i[1] + y, i[2] + z];
                let h = hash(c[0].rem_euclid(f), c[1].rem_euclid(f), c[2].rem_euclid(f), s);
                let d: V3 = std::array::from_fn(|k| c[k] as f32 + h[k] - q[k]);
                best = best.min(dot(d, d));
            }
        }
    }
    (1.0 - best.sqrt()).clamp(0.0, 1.0)
}

/// Tiling value noise, 0..1.
fn value(p: V3, f: i32, s: u32) -> f32 {
    let q = p.map(|v| v * f as f32);
    let i = q.map(|v| v.floor() as i32);
    let t: V3 = std::array::from_fn(|k| {
        let x = q[k] - i[k] as f32;
        x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
    });
    let mut v = 0.0;
    for c in 0..8 {
        let o = [c & 1, c >> 1 & 1, c >> 2 & 1];
        let w: f32 = (0..3).map(|k| if o[k] == 1 { t[k] } else { 1.0 - t[k] }).product();
        v += w * hash((i[0] + o[0]).rem_euclid(f), (i[1] + o[1]).rem_euclid(f), (i[2] + o[2]).rem_euclid(f), s)[0];
    }
    v
}

/// The noise volume as an RGBA8 atlas of its slices, each with a one-texel
/// wrapped rim so bilinear taps tile. R: the smoke's lumps (three octaves),
/// G: fine wisps, B and A: two smooth fields that bend the other two.
pub fn noise_atlas() -> Vec<u8> {
    let n = NOISE_N;
    let mut out = vec![0u8; ATLAS * ATLAS * 4];
    let mut slices: Vec<Vec<[u8; 4]>> = Vec::new();
    std::thread::scope(|s| {
        let jobs: Vec<_> = (0..4)
            .map(|j| {
                s.spawn(move || {
                    let mut v = Vec::with_capacity(n * n * n / 4);
                    for z in j * n / 4..(j + 1) * n / 4 {
                        for y in 0..n {
                            for x in 0..n {
                                let p = [x, y, z].map(|v| (v as f32 + 0.5) / n as f32);
                                let lumps = billow(p, 4, 1) * 0.55 + billow(p, 8, 2) * 0.3 + billow(p, 16, 3) * 0.15;
                                let wisps = value(p, 8, 4) * 0.5 + value(p, 16, 5) * 0.3 + value(p, 32, 6) * 0.2;
                                let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                                v.push([q(lumps * 1.25), q(wisps), q(value(p, 4, 7)), q(value(p, 4, 8))]);
                            }
                        }
                    }
                    v
                })
            })
            .collect();
        slices = jobs.into_iter().map(|j| j.join().unwrap_or_default()).collect();
    });
    let all: Vec<[u8; 4]> = slices.concat();
    if all.len() != n * n * n {
        return out;
    }
    for z in 0..n {
        let (ox, oy) = (z % GRID * TILE, z / GRID * TILE);
        for y in 0..TILE {
            for x in 0..TILE {
                let t = all[z * n * n + (y + n - 1) % n * n + (x + n - 1) % n];
                let at = ((oy + y) * ATLAS + ox + x) * 4;
                out[at..at + 4].copy_from_slice(&t);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plain perspective view: eye at (100, 50, -200) looking along +z.
    fn view() -> Mat4 {
        let (f, e) = (300.0f32, [100.0f32, 50.0, -200.0]);
        // x' = f x + 2048 w, y' = -f y + 2048 w, z' = 100, w = z.
        [
            [f, 0.0, 0.0, 0.0],
            [0.0, -f, 0.0, 0.0],
            [2048.0, 2048.0, 0.0, 1.0],
            [-f * e[0] - 2048.0 * e[2], f * e[1] - 2048.0 * e[2], 100.0, -e[2]],
        ]
    }

    fn draw(puffs: Vec<Puff>) -> SmokeDraw {
        SmokeDraw {
            camera: Camera::default(),
            material: material(),
            puffs,
            fire: [100.0, 0.0, 200.0],
            fire_size: 50.0,
            fire_light: 1.0,
            time: 0.0,
            sun_dir: [0.0; 3],
            sun: [0.0; 3],
            ambient: [0.1; 3],
            up: 1.0,
            inside: 0.0,
        }
    }

    #[test]
    fn eye_and_inverse() {
        let (rel, inv, eye) = eye_view(&view()).unwrap();
        for (a, b) in eye.iter().zip([100.0, 50.0, -200.0]) {
            assert!((a - b).abs() < 1e-2, "{eye:?}");
        }
        // An eye-relative point goes to the screen and back.
        let p = [30.0f32, -20.0, 400.0, 1.0];
        let mul = |m: &Mat4, p: [f32; 4]| -> [f32; 4] { std::array::from_fn(|r| (0..4).map(|c| m[c][r] * p[c]).sum()) };
        let s = mul(&rel, p);
        let g = [s[0] / s[3], s[1] / s[3], s[2] / s[3], 1.0];
        let w = mul(&inv, g);
        for k in 0..3 {
            assert!((w[k] / w[3] - p[k]).abs() < 0.05, "{w:?}");
        }
    }

    #[test]
    fn far_puffs_first_and_near_ones_fade_out() {
        let puff = |z: f32| Puff { pos: [100.0, 50.0, z], radius: 60.0, alpha: 1.0, ..Default::default() };
        // 700, 300 and 60 units from the eye: the last is inside its radius.
        let d = draw(vec![puff(100.0), puff(500.0), puff(-140.0)]);
        let (rel, _, eye) = eye_view(&view()).unwrap();
        let mut v = Vec::new();
        vertices(&d, &rel, eye, &mut v);
        assert_eq!(v.len(), 12);
        assert!(v[0].s_row[2] > v[6].s_row[2], "far to near");
        // The quad covers the ball: its half width is at least the radius'.
        let half = (v[1].xy[0] - v[0].xy[0]).abs() / 2.0;
        assert!(half >= 60.0 / 700.0 * 300.0, "{half}");
    }

    #[test]
    fn sand_stays_around_the_eye_and_smoke_goes() {
        let (rel, _, eye) = eye_view(&view()).unwrap();
        let count = |inside: f32, off: [f32; 3], r: f32| {
            let pos = std::array::from_fn(|k| eye[k] + off[k]);
            let puff = Puff { pos, radius: r, alpha: 0.5, color: [1.0, 0.93, 0.74], ..Default::default() };
            let d = SmokeDraw { camera: Camera::default(), material: material(), puffs: vec![puff], fire: [0.0; 3], fire_size: 1.0, fire_light: 0.0, time: 0.0, sun_dir: [0.0; 3], sun: [0.0; 3], ambient: [0.0; 3], up: 1.0, inside };
            let mut v = Vec::new();
            vertices(&d, &rel, eye, &mut v);
            v
        };
        // In it, and with its middle just behind the eye.
        for off in [[10.0, 0.0, 50.0], [0.0, 0.0, -60.0], [90.0, 0.0, 5.0]] {
            assert!(count(0.0, off, 100.0).is_empty());
            let v = count(0.4, off, 100.0);
            assert_eq!(v.len(), 6, "{off:?}");
            assert!(v[1].xy[0] - v[0].xy[0] > 2000.0 && (v[0].alpha - 0.2).abs() < 0.02);
        }
        // Behind, or far off to the side: nothing to draw.
        assert!(count(0.4, [0.0, 0.0, -120.0], 100.0).is_empty());
        assert!(count(0.4, [500.0, 0.0, 0.0], 100.0).is_empty());
        // No jump as the eye goes in.
        let (a, b) = (count(0.4, [0.0, 0.0, 103.0], 100.0), count(0.4, [0.0, 0.0, 101.0], 100.0));
        assert!((a[0].alpha - b[0].alpha).abs() < 0.01);
    }

    #[test]
    fn atlas_tiles() {
        let a = noise_atlas();
        let at = |x: usize, y: usize| &a[(y * ATLAS + x) * 4..][..4];
        // Slice 0's rim repeats its other side.
        for k in 1..=NOISE_N {
            assert_eq!(at(0, k), at(NOISE_N, k));
            assert_eq!(at(NOISE_N + 1, k), at(1, k));
            assert_eq!(at(k, 0), at(k, NOISE_N));
        }
        let mean = a.chunks_exact(4).map(|t| t[0] as f64).sum::<f64>() / (ATLAS * ATLAS) as f64;
        assert!((60.0..200.0).contains(&mean), "{mean}");
    }

    fn material() -> Material {
        smoke_material()
    }

    #[test]
    fn gusts_travel_with_the_wind() {
        let from = [4288.0, 0.0, -2981.0];
        let all: Vec<f32> = (0..600).map(|t| gust(from, 0.0, t as f32 * 0.5)).collect();
        assert!(all.iter().any(|g| *g > 0.9) && all.iter().any(|g| *g < 0.1), "gusts and lulls");
        // A puff keeps the gust it left with.
        for t in 0..50 {
            let (a, b) = (gust(from, 0.0, t as f32), gust(from, SAND_WIND * 5.0, t as f32 + 5.0));
            assert!((a - b).abs() < 1e-2, "{a} {b}");
        }
        // No jumps from tick to tick.
        for t in 0..6000 {
            let (a, b) = (gust(from, 300.0, t as f32 / 60.0), gust(from, 300.0, (t + 1) as f32 / 60.0));
            assert!((a - b).abs() < 0.03, "{a} {b}");
        }
    }

    #[test]
    fn sand_stays_where_the_game_has_it() {
        let s = SandPuff { id: 0x1c1a3e0, pos: [2047.0, 2.0, -5020.0], from: [2715.0, -4.0, -6082.0], half: 86.0, rgba: [133, 119, 95, 15] };
        let v = [-1.0, 0.0, 1.6];
        let now = sand_puffs(&[s], &[v], 0.0, 3.0, 1.0)[0];
        let half = sand_puffs(&[s], &[v], 0.5, 3.0, 1.0)[0];
        assert_eq!([now.pos[0], now.pos[2]], [2047.0, -5020.0]);
        assert_eq!([half.pos[0], half.pos[2]], [2047.5, -5020.8]);
        assert!(now.radius > 215.0 && now.radius < 300.0 && now.alpha > 0.02 && now.alpha < 0.2);
        assert_eq!(heat(now.color), 0.0);
    }
}

/// The material a [`SmokeDraw`] carries (only its texture is used).
pub fn smoke_material() -> Material {
    use crate::items::{Blend, DepthTest, Filter, TexFunc, TexRef};
    Material {
        texture: Some(TexRef::Native(NOISE_ID)),
        filter: Filter::Linear,
        tfx: TexFunc::Modulate,
        tcc: true,
        blend: Blend::Alpha,
        depth_test: DepthTest::Always,
        depth_write: false,
        alpha_ref: None,
        fog: None,
        repeat: false,
        alpha_fail: false,
    }
}
