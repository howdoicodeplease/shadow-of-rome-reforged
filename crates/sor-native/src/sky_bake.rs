//! The clouds of the modern sky (`sky.rs`), worked out on the processor:
//! light marched through a volume of noise, seen from the ground, into one
//! picture of the whole sky. It is made once for a sky (its clouds and how
//! high the sun stands), on threads of its own, and kept on disk; drawing it
//! is then a few texture reads a pixel, and nothing of it can flicker.
//!
//! The picture: across, the direction round the horizon ([`WIDTH`] texels
//! for 360 degrees, the sun's own direction in the middle); up, the height
//! above the horizon with more rows low down ([`row_height`]). Per texel:
//! red the sun's light the clouds send this way, green the sky's, blue how
//! much of what is behind shows, alpha thin high cloud. Red and green are
//! kept as square roots of their value over [`SUN_MOST`] and [`SKY_MOST`].
//!
//! Kilometres, y up.

use std::sync::atomic::{AtomicUsize, Ordering};

pub const WIDTH: usize = 4096;
pub const HEIGHT: usize = 1024;
/// What a full red and a full green stand for.
pub const SUN_MOST: f32 = 4.0;
pub const SKY_MOST: f32 = 1.5;
/// Part of what a cached picture is known by: change it with the clouds.
pub const VERSION: u32 = 2;

/// What the clouds of a sky are like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clouds {
    /// Share of the sky they cover, 0..1.
    pub cover: f32,
    /// Bottom and top of the layer.
    pub base: f32,
    pub top: f32,
    /// How thick they are to light, per kilometre.
    pub dense: f32,
    /// 0 heaps with flat bottoms, 1 a flat sheet.
    pub sheet: f32,
    /// Size of the heaps (1 = about two kilometres).
    pub size: f32,
    /// Thin high cloud, 0..1.
    pub high: f32,
    pub seed: u32,
}

impl Clouds {
    /// What makes two pictures the same (`up`: the sine of the sun's
    /// height, in 64ths).
    pub fn key(&self, up: i32) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |v: u32| {
            for b in v.to_le_bytes() {
                h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
            }
        };
        for v in [self.cover, self.base, self.top, self.dense, self.sheet, self.size, self.high] {
            eat(v.to_bits());
        }
        eat(self.seed);
        eat(up as u32);
        eat(VERSION);
        h
    }
}

/// Height above the horizon (radians) of the row `v` (0 at the horizon, 1
/// overhead).
pub fn row_height(v: f32) -> f32 {
    v * v.abs().sqrt() * std::f32::consts::FRAC_PI_2
}

fn hash(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    let mut h = seed ^ (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / 16_777_216.0
}

fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `x` taken from a..1 to 0..1.
fn above(x: f32, a: f32) -> f32 {
    ((x - a) / (1.0 - a).max(1e-4)).clamp(0.0, 1.0)
}

/// Gradient noise that repeats every `n` cells, about -1..1.
fn gradient(p: [f32; 3], n: i32, seed: u32) -> f32 {
    let c = p.map(|v| v.floor());
    let f = [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
    let c = c.map(|v| v as i32);
    let corner = |i: i32, j: i32, k: i32| {
        let h = hash((c[0] + i).rem_euclid(n), (c[1] + j).rem_euclid(n), (c[2] + k).rem_euclid(n), seed);
        let (x, y, z) = (f[0] - i as f32, f[1] - j as f32, f[2] - k as f32);
        let g = h >> 28;
        let u = if g < 8 { x } else { y };
        let v = if g < 4 {
            y
        } else if g == 12 || g == 14 {
            x
        } else {
            z
        };
        (if g & 1 == 0 { u } else { -u }) + (if g & 2 == 0 { v } else { -v })
    };
    let (u, v, w) = (fade(f[0]), fade(f[1]), fade(f[2]));
    let x = |j, k| mix(corner(0, j, k), corner(1, j, k), u);
    mix(mix(x(0, 0), x(1, 0), v), mix(x(0, 1), x(1, 1), v), w)
}

/// Cell noise that repeats every `n` cells: 1 at the cells' points, 0 far off.
fn cells(p: [f32; 3], n: i32, seed: u32) -> f32 {
    let c = p.map(|v| v.floor() as i32);
    let mut near = 9.0f32;
    for i in -1..=1 {
        for j in -1..=1 {
            for k in -1..=1 {
                let q = [c[0] + i, c[1] + j, c[2] + k];
                let h = hash(q[0].rem_euclid(n), q[1].rem_euclid(n), q[2].rem_euclid(n), seed);
                let at = |s: u32, a: usize| q[a] as f32 + unit(h.wrapping_mul(s) ^ (h >> 7)) - p[a];
                let d = [at(0x9e37_79b1, 0), at(0x85eb_ca77, 1), at(0xc2b2_ae3d, 2)];
                near = near.min(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
            }
        }
    }
    (1.0 - near.sqrt()).max(0.0)
}

/// A cube of numbers that repeats, read between its points.
struct Volume {
    n: usize,
    v: Vec<f32>,
}

impl Volume {
    fn make(n: usize, threads: usize, f: impl Fn([f32; 3]) -> f32 + Sync) -> Volume {
        let mut v = vec![0.0f32; n * n * n];
        std::thread::scope(|s| {
            for (t, part) in v.chunks_mut(n * n * n.div_ceil(threads)).enumerate() {
                let (f, first) = (&f, t * n.div_ceil(threads));
                s.spawn(move || {
                    for (i, o) in part.iter_mut().enumerate() {
                        let (x, y, z) = (i % n, i / n % n, first + i / (n * n));
                        *o = f([x, y, z].map(|a| a as f32 / n as f32));
                    }
                });
            }
        });
        Volume { n, v }
    }

    /// At `p`, the cube being 1 wide.
    fn at(&self, p: [f32; 3]) -> f32 {
        let m = self.n - 1;
        let split = |x: f32| {
            let x = x * self.n as f32;
            let f = x.floor();
            (f as i64 as usize & m, x - f)
        };
        let ((x, fx), (y, fy), (z, fz)) = (split(p[0]), split(p[1]), split(p[2]));
        let (x1, y1, z1) = ((x + 1) & m, (y + 1) & m, (z + 1) & m);
        let n = self.n;
        let g = |x: usize, y: usize, z: usize| self.v[(z * n + y) * n + x];
        let l = |y: usize, z: usize| mix(g(x, y, z), g(x1, y, z), fx);
        mix(mix(l(y, z), l(y1, z), fy), mix(l(y, z1), l(y1, z1), fy), fz)
    }
}

/// The two volumes every sky is cut from.
pub struct Noise {
    shape: Volume,
    detail: Volume,
}

impl Noise {
    pub fn new(threads: usize) -> Noise {
        let shape = Volume::make(128, threads, |p| {
            let at = |n: i32| p.map(|v| v * n as f32);
            let mut g = 0.0;
            let mut a = 0.55;
            for (k, n) in [4, 8, 16, 32].into_iter().enumerate() {
                g += a * gradient(at(n), n, 11 + k as u32);
                a *= 0.5;
            }
            let g = (g * 0.62 + 0.5).clamp(0.0, 1.0);
            let w = cells(at(6), 6, 21) * 0.48 + cells(at(12), 12, 22) * 0.30 + cells(at(24), 24, 23) * 0.22;
            // Billows: the gradient noise swollen by the cells.
            mix(w, 1.0, g) * 0.62 + g * 0.38
        });
        let detail = Volume::make(64, threads, |p| {
            let at = |n: i32| p.map(|v| v * n as f32);
            cells(at(4), 4, 31) * 0.55 + cells(at(8), 8, 32) * 0.3 + cells(at(16), 16, 33) * 0.15
        });
        Noise { shape, detail }
    }
}

/// Smooth noise over the ground, 0..1, that does not repeat.
fn ground(x: f32, z: f32, seed: u32) -> f32 {
    let (i, j) = (x.floor(), z.floor());
    let (u, v) = (fade(x - i), fade(z - j));
    let g = |a: i32, b: i32| unit(hash(i as i32 + a, b + j as i32, 7, seed));
    mix(mix(g(0, 0), g(1, 0), u), mix(g(0, 1), g(1, 1), u), v)
}

struct Sky<'a> {
    c: Clouds,
    n: &'a Noise,
}

impl Sky<'_> {
    /// How much cloud is at `p` (0..1); `fine` false: without the small
    /// curls (for light on its way in).
    fn density(&self, p: [f32; 3], fine: bool) -> f32 {
        let c = &self.c;
        let h = (p[1] - c.base) / (c.top - c.base);
        if !(0.0..=1.0).contains(&h) {
            return 0.0;
        }
        let far = 5.5 * c.size;
        // Where there are clouds at all: groups and gaps.
        let group = ground(p[0] / far, p[2] / far, c.seed) * 0.6 + ground(p[0] / far * 2.3 + 7.0, p[2] / far * 2.3, c.seed ^ 5) * 0.4;
        let cover = (c.cover + (group - 0.5) * 0.85 * (1.0 - (2.0 * c.cover - 1.0).abs()).max(0.25)).clamp(0.0, 1.0);
        if cover <= 0.02 {
            return 0.0;
        }
        // Heaps: a flat bottom, round tops, the taller the more there is.
        let tall = mix(0.35 + 0.65 * cover, 1.0, c.sheet);
        let heap = smooth(0.0, 0.07, h) * (1.0 - smooth(0.25 * tall, tall, h)).powf(0.7);
        let sheet = smooth(0.0, 0.3, h) * (1.0 - smooth(0.6, 1.0, h));
        let body = mix(heap, sheet, c.sheet);
        let k = 1.0 / (7.5 * c.size);
        let off = c.seed as f32 * 0.173;
        let s = self.n.shape.at([p[0] * k + off, p[1] * k * 1.15, p[2] * k + off * 1.7]);
        // The noise lies about 0.5..0.9: spread to 0..1.
        let s = ((s - 0.42) / 0.36).clamp(0.0, 1.0);
        let mut d = above(s * body, 1.0 - cover * 0.94);
        if d <= 0.0 {
            return 0.0;
        }
        if fine {
            // Ever smaller cells; stretched, so that they cut deep.
            let k = 1.0 / (1.3 * c.size.sqrt());
            let mut e = 0.0;
            for (k, w) in [(k, 0.50), (k * 2.7, 0.31), (k * 7.9, 0.19)] {
                e += w * self.n.detail.at([p[0] * k + off, p[1] * k, p[2] * k + off * 0.7]);
            }
            let e = ((e - 0.22) / 0.36).clamp(0.0, 1.0);
            // Between the cells it is eaten away: round puffs, up from a
            // ragged bottom.
            let e = mix(e, 1.0 - e, smooth(0.02, 0.25, h));
            d = above(d, e * 0.80 * (1.0 - d * 0.25));
        }
        (d * 3.6).min(1.0)
    }

    /// Thin high cloud over the ground point, 0..1: combed streaks.
    fn high(&self, x: f32, z: f32) -> f32 {
        let c = &self.c;
        let (a, b) = (x * 0.83 + z * 0.56, z * 0.83 - x * 0.56);
        let bend = ground(a * 0.06, b * 0.06, c.seed ^ 31) * 7.0;
        let (mut f, mut amp, mut sa, mut sb) = (0.0, 0.5, 0.045, 0.16);
        for k in 0..6u32 {
            f += amp * ground(a * sa + bend * 0.3, b * sb + bend + k as f32 * 9.0, c.seed ^ (40 + k));
            amp *= 0.55;
            sa *= 1.9;
            sb *= 2.15;
        }
        let where_ = ground(x * 0.035 + 3.0, z * 0.035, c.seed ^ 77);
        smooth(0.45, 1.05, f + where_ * 0.45) * c.high
    }

    /// The four values of the sky in the direction `d`; `s`: to the sun.
    fn ray(&self, d: [f32; 3], s: [f32; 3], jitter: f32, steps: usize) -> [f32; 4] {
        let c = &self.c;
        // The earth's bend: a layer never goes further off than this.
        let along = |h: f32| {
            let r = 6360.0f32;
            let b = d[1] * r;
            ((b * b + 2.0 * r * h).sqrt() - b).max(0.0)
        };
        let (t0, t1) = (along(c.base), along(c.top));
        let len = t1 - t0;
        let n = ((steps as f32) * (1.0 + 1.2 * (1.0 - d[1]).powi(4))) as usize;
        let dt = len / n as f32;
        let cos = d[0] * s[0] + d[1] * s[1] + d[2] * s[2];
        let hg = |g: f32| (1.0 - g * g) / (1.0 + g * g - 2.0 * g * cos).max(1e-3).powf(1.5);
        // Light that has gone through many drops spreads out: three rounds,
        // each dimmer, less hindered and less aimed (Wrenninge).
        let phase: [f32; 3] = std::array::from_fn(|k| {
            let m = 0.55f32.powi(k as i32);
            0.7 * hg(0.78 * m) + 0.3 * hg(-0.22 * m)
        });
        let mut open = 1.0f32;
        let (mut sun, mut sky, mut dist) = (0.0f32, 0.0f32, 0.0f32);
        for k in 0..n {
            let t = t0 + (k as f32 + jitter) * dt;
            let bend = t * t * (1.0 - d[1] * d[1]) / (2.0 * 6360.0);
            let p = [d[0] * t, d[1] * t + bend, d[2] * t];
            let den = self.density(p, true);
            if den <= 0.0 {
                continue;
            }
            // Towards the sun, steps growing.
            let (mut od, mut st, mut at) = (0.0, 0.05, 0.0);
            for _ in 0..6 {
                let q: [f32; 3] = std::array::from_fn(|a| p[a] + s[a] * (at + st * 0.5));
                od += self.density(q, false) * st;
                at += st;
                st *= 1.75;
            }
            od *= c.dense;
            let mut lit = 0.0;
            for (k, ph) in phase.iter().enumerate() {
                let m = 0.5f32.powi(k as i32);
                lit += m * ph * (-od * 0.42f32.powi(k as i32)).exp();
            }
            // Thin edges have not much to scatter with yet.
            let edge = 1.0 - 0.55 * (-den * 5.0).exp();
            let h = ((p[1] - c.base) / (c.top - c.base)).clamp(0.0, 1.0);
            let above = self.density([p[0], p[1] + 0.22, p[2]], false) + self.density([p[0], p[1] + 0.6, p[2]], false);
            let amb = (0.5 + 0.7 * h) * (0.5 + 0.6 * (-above * 1.6).exp());
            let tr = (-den * c.dense * dt).exp();
            let took = open * (1.0 - tr);
            sun += took * lit * edge * 1.7;
            sky += took * amb;
            dist += took * t;
            open *= tr;
            if open < 0.004 {
                open = 0.0;
                break;
            }
        }
        let hid = 1.0 - open;
        // Air between: far clouds sink into it.
        let haze = if hid > 1e-3 { (-(dist / hid / 26.0).powf(1.3)).exp() } else { 1.0 };
        let hi = {
            let t = along(8.5);
            self.high(d[0] * t, d[2] * t) * (-(t / 60.0)).exp()
        };
        [sun * haze, sky * haze, 1.0 - hid * haze, hi]
    }
}

/// The picture of the clouds `c` with the sun `up` (sine of its height),
/// `w` x `h` RGBA8, on `threads` threads. `None`: `stop` was set.
pub fn bake(noise: &Noise, c: &Clouds, up: f32, w: usize, h: usize, threads: usize, stop: &std::sync::atomic::AtomicBool) -> Option<Vec<u8>> {
    let mut out = vec![0u8; w * h * 4];
    let sky = Sky { c: *c, n: noise };
    let s = [(1.0 - up * up).max(0.0).sqrt(), up, 0.0];
    let next = AtomicUsize::new(0);
    let rows: Vec<std::sync::Mutex<&mut [u8]>> = out.chunks_mut(w * 4).map(std::sync::Mutex::new).collect();
    std::thread::scope(|sc| {
        for _ in 0..threads.max(1) {
            sc.spawn(|| loop {
                let y = next.fetch_add(1, Ordering::Relaxed);
                if y >= h || stop.load(Ordering::Relaxed) {
                    return;
                }
                let Ok(mut row) = rows[y].lock() else { return };
                // The first row is overhead.
                let el = row_height(1.0 - (y as f32 + 0.5) / h as f32);
                let (se, ce) = el.sin_cos();
                for x in 0..w {
                    let az = ((x as f32 + 0.5) / w as f32 - 0.5) * std::f32::consts::TAU;
                    let d = [az.cos() * ce, se, az.sin() * ce];
                    let j = unit(hash(x as i32, y as i32, 3, 99));
                    let v = sky.ray(d, s, j, 110);
                    // Rounded by chance: no steps in the dark ones.
                    let dither = unit(hash(x as i32, y as i32, 4, 98));
                    let put = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + dither).min(255.0) as u8;
                    row[x * 4..x * 4 + 4].copy_from_slice(&[put((v[0] / SUN_MOST).sqrt()), put((v[1] / SKY_MOST).sqrt()), put(v[2]), put(v[3])]);
                }
            });
        }
    });
    drop(rows);
    (!stop.load(Ordering::Relaxed)).then_some(out)
}
