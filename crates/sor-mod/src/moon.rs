//! The moon in the upscaled night skies.
//!
//! The game's night sky is one 64 x 64 picture stretched over the whole dome,
//! its moon four texels wide. The upscalers guessed what that smudge was: a
//! moon with a tail, and small dark or bright specks in clouds that have none.
//! Here, when a pack's sky is read ([`crate::texpack`], with the texture edge
//! repair): the upscale may not leave the range of the game's own texels
//! around it, which keeps its clouds but not its inventions, the specks that are left are
//! filled from the cloud around them, and the moon is drawn anew, round on the dome and at the place the game has it.

/// A sky with a moon to draw again.
struct Moon {
    /// The game texture's id.
    id: u64,
    /// The moon's middle (0..1 across the picture).
    at: [f32; 2],
    /// Its radius across and down: the same angle once on the dome.
    radius: [f32; 2],
    /// Specks the upscaler drew in the clouds: place and radius.
    specks: &'static [[f32; 3]],
}

const MOONS: &[Moon] = &[
    // The forum at night (area 0xa0).
    Moon { id: 0x3dbc_89ef_0d8e_17b1, at: [0.514, 0.542], radius: [0.0235, 0.0249], specks: SPECKS },
    // In front of the senate (0xe8): the same picture, wider on its dome.
    Moon { id: 0xfa07_4026_b852_4eb5, at: [0.514, 0.542], radius: [0.0195, 0.0300], specks: SPECKS },
];

/// The dark blot left of the moon, and two bright scratches.
const SPECKS: &[[f32; 3]] = &[[0.298, 0.496, 0.026], [0.287, 0.725, 0.013], [0.287, 0.277, 0.011]];

/// How far past the game's own texels the upscale may go (0..255).
const MARGIN: f32 = 5.0;
/// The old moon and its tail end this many radii out.
const CLEAR: f32 = 2.3;
/// The new sky's width: the moon's edge is sharp at 4K.
const WIDTH: usize = 2048;

fn rgb(c: u32) -> [f32; 3] {
    std::array::from_fn(|i| ((c >> (8 * i)) & 0xff) as f32)
}

fn pack(c: [f32; 3], alpha: u32) -> u32 {
    (0..3).fold(alpha & 0xff00_0000, |n, i| n | (c[i].round().clamp(0.0, 255.0) as u32) << (8 * i))
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A picture read between its texels (`x`, `y` 0..1), clamped at the edges.
fn sample<T: Copy>(p: &[T], w: usize, h: usize, x: f32, y: f32, get: impl Fn(T) -> [f32; 3]) -> [f32; 3] {
    let fx = (x * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
    let fy = (y * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (fx as usize, fy as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let at = |x: usize, y: usize| get(p[y * w + x]);
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    mix(mix(at(x0, y0), at(x1, y0), tx), mix(at(x0, y1), at(x1, y1), tx), ty)
}

/// The moon's face at `x`, `y` (-1..1 over the disc): pale, with the seas a
/// little darker. Drawn from nothing but these numbers.
fn face(x: f32, y: f32) -> [f32; 3] {
    // Middle, radius and depth of each sea.
    const SEAS: [[f32; 4]; 8] = [
        [-0.42, -0.36, 0.34, 0.15],
        [-0.55, 0.08, 0.36, 0.13],
        [-0.22, 0.42, 0.24, 0.10],
        [0.18, -0.38, 0.22, 0.14],
        [0.36, -0.10, 0.24, 0.16],
        [0.62, -0.24, 0.12, 0.13],
        [0.58, 0.16, 0.18, 0.11],
        [0.02, 0.02, 0.20, 0.05],
    ];
    let dark: f32 = SEAS.iter().map(|s| s[3] * (-((x - s[0]).powi(2) + (y - s[1]).powi(2)) / (s[2] * s[2])).exp()).sum();
    let k = (1.0 - dark) * (1.0 - 0.10 * (x * x + y * y).min(1.0).powi(2));
    [250.0 * k, 252.0 * k, 255.0 * k]
}

/// The sky along an ellipse, by heading: what is inside is filled from it.
struct Ring {
    at: [f32; 2],
    radius: [f32; 2],
    rim: Vec<[f32; 3]>,
    mean: [f32; 3],
}

impl Ring {
    const STEPS: usize = 64;

    /// `reach`: how many steps of the ring to each side are averaged.
    fn new(sky: &impl Fn(f32, f32) -> [f32; 3], at: [f32; 2], radius: [f32; 2], reach: i32) -> Ring {
        let raw: Vec<[f32; 3]> = (0..Self::STEPS)
            .map(|i| {
                let a = i as f32 / Self::STEPS as f32 * std::f32::consts::TAU;
                sky(at[0] + a.cos() * radius[0], at[1] + a.sin() * radius[1])
            })
            .collect();
        let rim: Vec<[f32; 3]> = (0..Self::STEPS)
            .map(|i| {
                let (mut c, mut all) = ([0.0; 3], 0.0);
                for d in -reach..=reach {
                    let w = (-(d as f32 / reach as f32 * 2.0).powi(2)).exp();
                    let o = raw[(i as i32 + d).rem_euclid(Self::STEPS as i32) as usize];
                    c = std::array::from_fn(|k| c[k] + o[k] * w);
                    all += w;
                }
                c.map(|x| x / all)
            })
            .collect();
        let mean = std::array::from_fn(|k| rim.iter().map(|c| c[k]).sum::<f32>() / Self::STEPS as f32);
        Ring { at, radius, rim, mean }
    }

    /// `c`, the sky at `u`, `v`, or the fill inside the ring.
    fn over(&self, c: [f32; 3], u: f32, v: f32) -> [f32; 3] {
        let (dx, dy) = ((u - self.at[0]) / self.radius[0], (v - self.at[1]) / self.radius[1]);
        let r = (dx * dx + dy * dy).sqrt();
        if r >= 1.35 {
            return c;
        }
        let a = dy.atan2(dx).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * Self::STEPS as f32;
        let i = a as usize % Self::STEPS;
        let side = mix(self.rim[i], self.rim[(i + 1) % Self::STEPS], a.fract());
        mix(mix(self.mean, side, smooth(0.0, 1.0, r)), c, smooth(0.7, 1.35, r))
    }
}

/// The repaired sky for texture `id` (width, height, texels), or None when
/// it has no moon to repair. `sky` is the pack's upscale, `game` the game's
/// own picture.
pub fn repair(id: u64, sky: (usize, usize, &[u32]), game: (usize, usize, &[u32])) -> Option<(u32, u32, Vec<u32>)> {
    let m = MOONS.iter().find(|m| m.id == id)?;
    let (w, h, texels) = sky;
    let (gw, gh, own) = game;
    if w <= gw || h <= gh || gw == 0 || gh == 0 || texels.len() < w * h || own.len() < gw * gh {
        return None;
    }
    // The darkest and brightest of the game's texels around each one.
    let around = |pick: fn(f32, f32) -> f32| -> Vec<[f32; 3]> {
        (0..gw * gh)
            .map(|i| {
                let (x, y) = (i % gw, i / gw);
                let mut c = rgb(own[i]);
                for yy in y.saturating_sub(1)..(y + 2).min(gh) {
                    for xx in x.saturating_sub(1)..(x + 2).min(gw) {
                        let o = rgb(own[yy * gw + xx]);
                        c = std::array::from_fn(|k| pick(c[k], o[k]));
                    }
                }
                c
            })
            .collect()
    };
    let (low, high) = (around(f32::min), around(f32::max));
    let cloud = |u: f32, v: f32| {
        let c = sample(texels, w, h, u, v, rgb);
        let lo = sample(&low, gw, gh, u, v, |c| c);
        let hi = sample(&high, gw, gh, u, v, |c| c);
        std::array::from_fn(|k| c[k].clamp(lo[k] - MARGIN, hi[k] + MARGIN))
    };
    // The sky just outside the old moon: what goes in its place. Evened out
    // along the ring, or a single wisp of cloud there becomes a ray from the
    // moon.
    let gone = Ring::new(&cloud, m.at, m.radius.map(|r| r * CLEAR), 14);
    let specks: Vec<Ring> = m.specks.iter().map(|s| Ring::new(&cloud, [s[0], s[1]], [s[2]; 2], 3)).collect();

    let (nw, nh) = (WIDTH.max(w), WIDTH.max(w) * h / w);
    // Half a texel, in radii: the disc's soft edge.
    let edge = 1.2 / (m.radius[0] * nw as f32);
    let mut out = Vec::with_capacity(nw * nh);
    for y in 0..nh {
        let v = (y as f32 + 0.5) / nh as f32;
        for x in 0..nw {
            let u = (x as f32 + 0.5) / nw as f32;
            let mut c = cloud(u, v);
            let (dx, dy) = ((u - m.at[0]) / m.radius[0], (v - m.at[1]) / m.radius[1]);
            let r = (dx * dx + dy * dy).sqrt();
            for ring in std::iter::once(&gone).chain(&specks) {
                c = ring.over(c, u, v);
            }
            // Its light in the thin cloud around it.
            let glow = 60.0 * (-(r - 1.0).max(0.0) * 1.3).exp();
            c = [c[0] + glow * 0.88, c[1] + glow * 0.95, c[2] + glow];
            c = mix(face(dx, dy), c, smooth(1.0 - edge, 1.0 + edge, r));
            let old = texels[(y * h / nh) * w + x * w / nw];
            out.push(pack(c, old));
        }
    }
    Some((nw as u32, nh as u32, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(v: u32) -> u32 {
        0x8000_0000 | v | v << 8 | v << 16
    }

    #[test]
    fn a_round_moon_and_no_specks() {
        let own = vec![grey(40); 64 * 64];
        let mut up = vec![grey(42); 256 * 256];
        up[20 * 256 + 20] = grey(0);
        up[127 * 256 + 76] = grey(0);
        let id = MOONS[0].id;
        let (w, h, t) = repair(id, (256, 256, &up), (64, 64, &own)).unwrap();
        assert_eq!((w, h), (2048, 2048));
        let at = |u: f32, v: f32| t[(v * h as f32) as usize * w as usize + (u * w as f32) as usize] & 0xff;
        // The speck is gone.
        assert!(at(20.5 / 256.0, 20.5 / 256.0) >= 35);
        assert!(at(76.5 / 256.0, 127.5 / 256.0) >= 41);
        // The disc ends at the same radius on every side.
        let m = &MOONS[0];
        for k in 0..16 {
            let a = k as f32 / 16.0 * std::f32::consts::TAU;
            let p = |r: f32| at(m.at[0] + a.cos() * m.radius[0] * r, m.at[1] + a.sin() * m.radius[1] * r);
            assert!(p(0.9) > 170 && p(1.1) < 125, "{k}: {} {}", p(0.9), p(1.1));
        }
        assert!(t.iter().all(|c| c >> 24 == 0x80));
    }

    #[test]
    fn other_textures_are_left_alone() {
        let (a, b) = (vec![0u32; 16], vec![0u32; 4]);
        assert!(repair(1, (4, 4, &a), (2, 2, &b)).is_none());
        // Not an upscale.
        assert!(repair(MOONS[0].id, (2, 2, &b), (2, 2, &b)).is_none());
    }
}
