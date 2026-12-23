//! Wall candles with a real shape (F1 "Detailed models"): the GPU-free part.
//! Render side only; the game never sees it.
//!
//! The Senate, the Library and two houses share one wall holder: an iron
//! plate on the wall and two arms with a candle each, all cut out of one
//! small picture on flat cards. The candle is the picture on the arm's card
//! crossed by a second card, the arm two crossed ribbons. Close up that is
//! what one sees: cards. [`rebuild`] finds the cards by where they lie in
//! the picture (every holder is cut from it the same way) and puts a round
//! candle, a drip dish and a round arm in their place, textured from the
//! same picture, so texture packs and the level's stored light still apply.
//! The plate stays: it is flat iron.
//!
//! The flame is not part of the mesh: [`flame`] and [`halo`] draw it as
//! light, facing the camera, right on its wick.

use crate::fx::StripVertex;
use crate::items::{StageMesh, StageVertex};

/// The holder's pictures (texture content ids) and whether their candles
/// burn: Senate Hall North, the Library, Octavianus' room, Antonius' house.
const HOLDERS: &[(u64, bool)] = &[
    (0xab72_6e0b_f9a2_cb56, true),
    (0x6fb3_744b_a5f4_50ce, true),
    (0x1669_ce0e_2539_0c3e, false),
    (0x227c_ddab_5faa_a6a1, false),
];

/// Whether texture `id` is a holder's picture, and if so whether its candles
/// burn.
pub fn holder(id: u64) -> Option<bool> {
    HOLDERS.iter().find(|h| h.0 == id).map(|h| h.1)
}

/// The holders of a level mesh with round candles.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rebuilt {
    /// One group: the plates and the new candles.
    pub mesh: StageMesh,
    /// The tops of the wicks and the size of a flame there (mesh space).
    pub wicks: Vec<([f32; 3], f32)>,
}

type V2 = [f32; 2];
type V3 = [f32; 3];

// Where things are in the picture (u, v of its width and height).
/// The candle's middle, and how far its wax reaches to the sides.
const WAX_U: f32 = 0.893;
const WAX_HALF: f32 = 0.032;
const WAX_V: V2 = [0.165, 0.590];
/// The iron of the arm.
const IRON_U: V2 = [0.624, 0.642];
const IRON_V: V2 = [0.38, 0.70];

// The candle's measures as shares of its crossing card (width, height).
const CARD_TOP_V: f32 = 0.004;
const CARD_H_V: f32 = 0.695;
const CARD_W_U: f32 = 0.209;
const RADIUS: f32 = 0.206;
const DISH: f32 = 0.470;
const ARM: f32 = 0.062;

const SIDES: usize = 20;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Card {
    /// The card that crosses the candle.
    Cross,
    /// The card with the arm and the candle on it.
    Arm,
    /// A piece of the arm's crossing ribbon.
    Ribbon,
    Other,
}

fn card(uv: &[V2; 3]) -> Card {
    let span = |k: usize| {
        let lo = uv.iter().map(|t| t[k]).fold(f32::MAX, f32::min);
        let hi = uv.iter().map(|t| t[k]).fold(f32::MIN, f32::max);
        (lo, hi)
    };
    let ((ul, uh), (vl, vh)) = (span(0), span(1));
    if ul > 0.77 && uh - ul > 0.15 && vh - vl > 0.1 && vh < 0.75 {
        Card::Cross
    } else if ul > 0.59 && uh - ul > 0.3 && vh - vl > 0.1 {
        Card::Arm
    } else if ul > 0.60 && uh < 0.67 && vl > 0.5 && vh < 0.75 {
        Card::Ribbon
    } else {
        Card::Other
    }
}

impl Candle {
    /// The card shows a flame (those of the Library's unlit candles stop at
    /// the wax).
    fn flame(&self) -> bool {
        self.seen[0] < 0.05
    }
}

struct Candle {
    /// Middle of the crossing card, x and z.
    axis: V2,
    top: f32,
    height: f32,
    width: f32,
    /// Stored light at the card's top and bottom, and how far up and down
    /// the picture those were seen.
    light: [V3; 2],
    seen: V2,
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3, k: f32) -> V3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l > 1e-9 { a.map(|x| x / l) } else { [0.0; 3] }
}
fn mix(a: V3, b: V3, t: f32) -> V3 {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}
fn dist(a: V3, b: V3) -> f32 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

/// One corner of a ring: place, picture place, light.
type P = (V3, V2, V3);

fn vertex(p: &P, flag: u8) -> StageVertex {
    let c = p.2.map(|x| x.clamp(0.0, 255.0).round() as u8);
    StageVertex { pos: p.0, uv: p.1.map(|t| (t.clamp(0.0, 15.9) * 4096.0).round() as u16), rgbf: [c[0], c[1], c[2], flag] }
}

/// A band between two rings of equal length, `a` above `b`, both running
/// counter-clockwise seen from above. Bit 0 of the flag: this triangle is
/// counter-clockwise seen from outside.
fn band(out: &mut Vec<StageVertex>, a: &[P], b: &[P]) {
    for (i, (p, q)) in a.iter().zip(b).enumerate() {
        out.push(vertex(p, if i == 0 { 2 } else { 1 }));
        out.push(vertex(q, if i == 0 { 2 } else { 0 }));
    }
}

/// The holders in group `group` of `mesh` rebuilt, as a mesh of their own, or
/// `None` when there is no candle in it that looks like the ones known.
pub fn rebuild(mesh: &StageMesh, group: usize, lit: bool) -> Option<Rebuilt> {
    let range = crate::foliage::group_range(mesh, group);
    let uv = |v: &StageVertex| v.uv.map(|t| t as f32 / 4096.0);
    let mut kept = Vec::new();
    let mut candles: Vec<Candle> = Vec::new();
    let mut ribbons: Vec<[V3; 3]> = Vec::new();
    for i in range {
        if i < 2 || mesh.vertices[i].rgbf[3] & 2 != 0 {
            continue;
        }
        let t: [StageVertex; 3] = std::array::from_fn(|k| mesh.vertices[i - 2 + k]);
        let p = t.map(|v| v.pos);
        let at = t.map(|v| uv(&v));
        match card(&at) {
            Card::Other => {
                for (k, mut v) in t.into_iter().enumerate() {
                    v.rgbf[3] = if k < 2 { v.rgbf[3] | 2 } else { v.rgbf[3] & !2 };
                    kept.push(v);
                }
            }
            Card::Arm => {}
            Card::Ribbon => ribbons.push(p),
            Card::Cross => {
                // Half an upright rectangle: its box is the whole one's.
                let lo: V3 = std::array::from_fn(|k| p.iter().map(|v| v[k]).fold(f32::MAX, f32::min));
                let hi: V3 = std::array::from_fn(|k| p.iter().map(|v| v[k]).fold(f32::MIN, f32::max));
                let axis = [(lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0];
                // The card may show less of the picture than the Senate's, or
                // be cut in two: measured as if it showed as much.
                let span = |k: usize| {
                    let (a, b) = at.iter().fold((f32::MAX, f32::MIN), |(a, b), t| (a.min(t[k]), b.max(t[k])));
                    (a, b - a)
                };
                let ((_, du), (v0, dv)) = (span(0), span(1));
                let width = (hi[0] - lo[0]).hypot(hi[2] - lo[2]) * CARD_W_U / du;
                let height = (hi[1] - lo[1]) * CARD_H_V / dv;
                let top = hi[1] + (v0 - CARD_TOP_V) / CARD_H_V * height;
                if width < 1e-3 || !(1.5..4.0).contains(&(height / width)) {
                    return None;
                }
                let light = [true, false].map(|top| {
                    let near: Vec<&StageVertex> = t.iter().filter(|v| (v.pos[1] > (lo[1] + hi[1]) / 2.0) == top).collect();
                    std::array::from_fn(|k| near.iter().map(|v| v.rgbf[k] as f32).sum::<f32>() / near.len().max(1) as f32)
                });
                let seen = [v0, v0 + dv];
                let same = |c: &&mut Candle| (c.axis[0] - axis[0]).hypot(c.axis[1] - axis[1]) < width * 0.1 && (c.top - top).abs() < width;
                match candles.iter_mut().find(same) {
                    Some(c) => {
                        if seen[0] < c.seen[0] {
                            (c.seen[0], c.light[0]) = (seen[0], light[0]);
                        }
                        if seen[1] > c.seen[1] {
                            (c.seen[1], c.light[1]) = (seen[1], light[1]);
                        }
                    }
                    None => candles.push(Candle { axis, top, height, width, light, seen }),
                }
            }
        }
    }
    if candles.is_empty() {
        return None;
    }
    let paths: Vec<Vec<V3>> = candles.iter().map(|c| arm(c, &ribbons)).collect();
    // An arm not understood would leave its candle in the air.
    if paths.iter().any(|p| p.len() < 4) {
        return None;
    }
    let mut made = kept;
    let mut wicks = Vec::new();
    for (c, path) in candles.iter().zip(&paths) {
        // Away from the wall: from the arm's far end to the candle.
        let wall = path[path.len() - 1];
        let room = (c.axis[1] - wall[2]).atan2(c.axis[0] - wall[0]);
        let wick = candle(&mut made, c, room, lit && c.flame());
        tube(&mut made, path, c, room);
        if lit && c.flame() {
            wicks.push((wick, c.height));
        }
    }
    let groups = vec![made.len() as u32];
    Some(Rebuilt { mesh: StageMesh { vertices: made, groups }, wicks })
}

/// The middle line of the candle's arm, from under the dish to the wall.
fn arm(c: &Candle, ribbons: &[[V3; 3]]) -> Vec<V3> {
    // The ribbon's cross edges are level; each is a point of the line.
    let near = |a: V3, b: V3| dist(a, b) < c.width * 0.01;
    let mut ends: Vec<[V3; 2]> = Vec::new();
    let edge = |t: &[V3; 3]| {
        [(0, 1, 2), (1, 2, 0), (0, 2, 1)]
            .into_iter()
            .filter(|&(a, b, _)| (t[a][1] - t[b][1]).abs() < c.width * 0.01 && dist(t[a], t[b]) < c.width * 0.3)
            .map(|(a, b, o)| ([t[a], t[b]], t[o]))
            .next()
    };
    for t in ribbons {
        if let Some((e, _)) = edge(t) {
            if !ends.iter().any(|x| (near(x[0], e[0]) && near(x[1], e[1])) || (near(x[0], e[1]) && near(x[1], e[0]))) {
                ends.push(e);
            }
        }
    }
    let mid = |e: &[V3; 2]| mix(e[0], e[1], 0.5);
    let linked = |a: usize, b: usize| {
        ribbons.iter().any(|t| {
            edge(t).is_some_and(|(e, o)| {
                [(a, b), (b, a)].iter().any(|&(x, y)| near(mid(&ends[x]), mix(e[0], e[1], 0.5)) && ends[y].iter().any(|&v| near(v, o)))
            })
        })
    };
    let Some(first) = (0..ends.len())
        .filter(|&i| {
            let m = mid(&ends[i]);
            (m[0] - c.axis[0]).hypot(m[2] - c.axis[1]) < c.width * 0.15 && (m[1] - (c.top - c.height)).abs() < c.width * 0.6
        })
        .max_by(|&a, &b| mid(&ends[a])[1].total_cmp(&mid(&ends[b])[1]))
    else {
        return Vec::new();
    };
    let mut order = vec![first];
    while let Some(n) = (0..ends.len()).find(|n| !order.contains(n) && linked(*order.last().expect("not empty"), *n)) {
        order.push(n);
    }
    let start = [c.axis[0], c.top - 0.99 * c.height, c.axis[1]];
    let mut line = vec![start];
    line.extend(order.iter().map(|&i| mid(&ends[i])).filter(|m| m[1] < start[1] - c.width * 0.05 || (m[0] - c.axis[0]).hypot(m[2] - c.axis[1]) > c.width * 0.2));
    line
}

/// The stored light with the shape's own shading: a little darker towards
/// the wall.
fn shade(light: V3, az: f32, room: f32, deep: f32) -> V3 {
    let k = 1.0 - deep * (0.5 - 0.5 * (az - room).cos());
    light.map(|x| x * k)
}

fn around(i: usize) -> f32 {
    i as f32 / SIDES as f32 * std::f32::consts::TAU
}

/// The candle, its cup and dish. Returns the wick's top.
fn candle(out: &mut Vec<StageVertex>, c: &Candle, room: f32, lit: bool) -> V3 {
    let w = c.width;
    let y_at = |v: f32| c.top - (v - CARD_TOP_V) / CARD_H_V * c.height;
    let light = |y: f32| mix(c.light[1], c.light[0], ((y - (c.top - c.height)) / c.height).clamp(0.0, 1.0));
    // Counter-clockwise seen from above, y up: angle falling in (x, z).
    let ring = |r: &dyn Fn(f32) -> f32, y: f32, uv: &dyn Fn(f32) -> V2, k: f32, deep: f32| -> Vec<P> {
        (0..=SIDES)
            .map(|i| {
                let az = room - around(i);
                let r = r(around(i));
                ([c.axis[0] + r * az.cos(), y, c.axis[1] + r * az.sin()], uv(az), shade(light(y), az, room, deep).map(|x| x * k))
            })
            .collect()
    };
    let (top, bottom) = (y_at(0.147), y_at(0.612));
    let r = RADIUS * w;
    // No two candles have run alike.
    let seed = (c.axis[0] * 0.73 + c.axis[1] * 1.31).rem_euclid(std::f32::consts::TAU);
    let drip = move |a: f32, down: f32| {
        // Runs of wax down from the rim, each its own length.
        let run = |f: f32, at: f32, len: f32, wide: f32| {
            let d = (a - at - seed * f).rem_euclid(std::f32::consts::TAU);
            let d = d.min(std::f32::consts::TAU - d) / wide;
            (-d * d).exp() * (1.0 - ((down - len) / 0.12).clamp(0.0, 1.0))
        };
        0.13 * (run(1.0, 0.0, 0.45, 0.30) + run(2.0, 2.2, 0.25, 0.24) + run(3.0, 4.1, 0.65, 0.27))
    };
    let wax = |down: f32| move |az: f32| [WAX_U + WAX_HALF * (az - room).cos(), WAX_V[0] + (WAX_V[1] - WAX_V[0]) * down];
    // Wax lets the flame's light through near the top.
    let through = if lit { 0.30 } else { 0.0 };
    let warm = |down: f32| 1.0 + through * (1.0 - down / 0.35).clamp(0.0, 1.0).powi(2);
    // From the pool round the wick over the rim and down to the cup.
    let mut rings: Vec<Vec<P>> = Vec::new();
    for (share, drop) in [(0.02, 0.16), (0.45, 0.14), (0.78, 0.06), (0.90, 0.0), (0.98, 0.07)] {
        rings.push(ring(&|_| r * share, top - drop * r, &wax(0.02), warm(0.0), 0.0));
    }
    for k in 0..=12 {
        let down = k as f32 / 12.0;
        let y = top - 0.25 * r + (bottom - (top - 0.25 * r)) * down;
        rings.push(ring(&|a| r * (1.0 + drip(a, down)), y, &wax(down), warm(down), 0.30));
    }
    for p in rings.windows(2) {
        band(out, &p[0], &p[1]);
    }
    let iron = |v: f32| {
        move |az: f32| [IRON_U[0] + (IRON_U[1] - IRON_U[0]) * (0.5 + 0.5 * (az - room).cos()), IRON_V[0] + (IRON_V[1] - IRON_V[0]) * v]
    };
    let dish = y_at(0.648);
    // Cup, dish (its top catches the flame's light) and the knob below.
    let metal: [(f32, f32, f32); 10] = [
        (RADIUS * 0.98, bottom + 0.012 * w, 1.0),
        (RADIUS * 1.16, bottom, 1.35),
        (RADIUS * 1.12, dish + 0.055 * w, 1.0),
        (RADIUS * 1.30, dish + 0.030 * w, 1.3),
        (DISH * 0.96, dish + 0.040 * w, 1.5),
        (DISH, dish + 0.022 * w, 1.6),
        (DISH * 0.96, dish, 0.9),
        (DISH * 0.45, y_at(0.672), 0.75),
        (ARM * 1.7, y_at(0.690), 0.8),
        (ARM * 0.9, y_at(0.704), 0.85),
    ];
    let metal: Vec<Vec<P>> = metal.iter().enumerate().map(|(k, &(r, y, l))| ring(&|_| r * w, y, &iron(k as f32 / 9.0), l * 0.8, 0.3)).collect();
    for p in metal.windows(2) {
        band(out, &p[0], &p[1]);
    }
    // The wick, black.
    let tip = top + 0.045 * w;
    let wick: Vec<Vec<P>> = [(0.004, tip), (0.016, tip - 0.01 * w), (0.018, top - 0.05 * w)].iter().map(|&(r, y)| ring(&|_| r * w, y, &iron(0.5), 0.35, 0.0)).collect();
    for p in wick.windows(2) {
        band(out, &p[0], &p[1]);
    }
    [c.axis[0], tip, c.axis[1]]
}

/// A round bar along `path`, smoothed.
fn tube(out: &mut Vec<StageVertex>, path: &[V3], c: &Candle, room: f32) {
    const STEPS: usize = 4;
    const N: usize = 10;
    let at = |i: isize| path[i.clamp(0, path.len() as isize - 1) as usize];
    let mut line = Vec::new();
    for i in 0..path.len() as isize - 1 {
        let (a, b, d, e) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for s in 0..STEPS {
            let t = s as f32 / STEPS as f32;
            // Catmull-Rom.
            line.push(std::array::from_fn(|k| {
                0.5 * (2.0 * b[k] + (d[k] - a[k]) * t + (2.0 * a[k] - 5.0 * b[k] + 4.0 * d[k] - e[k]) * t * t + (3.0 * b[k] - a[k] - 3.0 * d[k] + e[k]) * t * t * t)
            }));
        }
    }
    line.push(at(path.len() as isize - 1));
    // The arm bends in one upright plane; its side is the same all along.
    let side: V3 = [-room.sin(), 0.0, room.cos()];
    let r = ARM * c.width;
    let light = |y: f32| mix(c.light[1], c.light[0], ((y - (c.top - c.height)) / c.height).clamp(0.0, 1.0));
    let last = line.len() - 1;
    let rings: Vec<Vec<P>> = (0..=last)
        .map(|j| {
            let along = unit(sub(line[(j + 1).min(last)], line[j.saturating_sub(1)]));
            let up = cross(side, along);
            let r = if j == last { r * 0.05 } else { r };
            (0..=N)
                .map(|i| {
                    let a = i as f32 / N as f32 * std::f32::consts::TAU;
                    let n: V3 = std::array::from_fn(|k| side[k] * a.cos() + up[k] * a.sin());
                    let p = add(line[j], n, r);
                    let lit = 0.72 + 0.22 * n[1];
                    let uv = [IRON_U[0] + (IRON_U[1] - IRON_U[0]) * (0.5 + 0.5 * a.cos()), IRON_V[0] + (IRON_V[1] - IRON_V[0]) * (j as f32 / last as f32)];
                    (p, uv, light(p[1]).map(|x| x * lit))
                })
                .collect()
        })
        .collect();
    for p in rings.windows(2) {
        band(out, &p[0], &p[1]);
    }
}

/// How a flame burns now: `height` and `lean` (a share of its height, in x
/// and z) follow `t` (seconds), each candle on its own.
fn burn(wick: V3, t: f32) -> (f32, V2, f32) {
    let s = wick[0] * 0.37 + wick[2] * 0.61;
    let wave = |f: f32, p: f32| (t * f + s * p).sin();
    let h = 1.0 + 0.05 * wave(6.1, 1.0) + 0.04 * wave(10.7, 1.7) + 0.02 * wave(17.3, 0.6);
    let lean = [0.05 * wave(2.3, 0.9) + 0.03 * wave(5.3, 1.9), 0.05 * wave(1.9, 1.3) + 0.03 * wave(4.7, 0.4)];
    (h, lean, 1.0 + 0.07 * wave(7.9, 1.2) + 0.05 * wave(12.9, 0.8))
}

/// The flame on a wick as light to add, turned to `eye`: `size` is the
/// candle's height ([`Rebuilt::wicks`]).
pub fn flame(out: &mut Vec<StripVertex>, wick: V3, size: f32, eye: V3, t: f32) {
    const ROWS: usize = 14;
    const COLS: usize = 8;
    let (h, lean, _) = burn(wick, t);
    let tall = size * 0.215 * h;
    let wide = size * 0.044;
    let to = sub(eye, wick);
    let side = unit([to[2], 0.0, -to[0]]);
    let row = |j: usize| -> Vec<(V3, [u8; 3])> {
        let v = j as f32 / ROWS as f32;
        // A drop: round below, drawn out to a point.
        let w = wide * 1.32 * (v.powf(0.55) * (1.0 - v).powf(0.85)) * 1.55;
        let bend = v * v * tall;
        let mid = [wick[0] + lean[0] * bend, wick[1] - 0.012 * size + v * tall, wick[2] + lean[1] * bend];
        (0..=COLS)
            .map(|i| {
                let x = i as f32 / COLS as f32 * 2.0 - 1.0;
                let edge = (1.0 - x * x).max(0.0);
                // Blue-dim at the wick, white-yellow in the heart, orange at the rim.
                let heart = (edge * 1.5).min(1.0) * smooth(0.0, 0.30, v);
                let k = edge.sqrt() * smooth(-0.05, 0.22, v) * (1.0 - 0.45 * smooth(0.75, 1.0, v));
                let c = mix([255.0, 120.0, 25.0], [255.0, 236.0, 178.0], heart);
                (add(mid, side, x * w), c.map(|q| (q * k).clamp(0.0, 255.0) as u8))
            })
            .collect()
    };
    let rows: Vec<_> = (0..=ROWS).map(row).collect();
    for p in rows.windows(2) {
        strip(out, &p[0], &p[1]);
    }
}

/// The soft light in the air round a flame, turned to `eye` and held a
/// little nearer to it, so it is not cut by the wall behind.
pub fn halo(out: &mut Vec<StripVertex>, wick: V3, size: f32, eye: V3, t: f32) {
    const SPOKES: usize = 24;
    const RINGS: usize = 7;
    let (_, _, glow) = burn(wick, t);
    let r = size * 0.62;
    let mid = [wick[0], wick[1] + size * 0.10, wick[2]];
    let to = sub(eye, mid);
    let far = dot(to, to).sqrt();
    let dir = unit(to);
    let mid = add(mid, dir, (r * 0.8).min(far * 0.4));
    let side = unit(cross([0.0, 1.0, 0.0], dir));
    let up = cross(dir, side);
    let ring = |j: usize| -> Vec<(V3, [u8; 3])> {
        let x = j as f32 / RINGS as f32;
        let k = glow * (1.0 - x * x).powi(2) * (-2.2 * x * x).exp();
        let c = [92.0, 66.0, 20.0].map(|q: f32| (q * k).clamp(0.0, 255.0) as u8);
        (0..=SPOKES)
            .map(|i| {
                let a = i as f32 / SPOKES as f32 * std::f32::consts::TAU;
                (add(add(mid, side, a.cos() * r * x), up, a.sin() * r * x), c)
            })
            .collect()
    };
    let rings: Vec<_> = (0..=RINGS).map(ring).collect();
    for p in rings.windows(2) {
        strip(out, &p[0], &p[1]);
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn strip(out: &mut Vec<StripVertex>, a: &[(V3, [u8; 3])], b: &[(V3, [u8; 3])]) {
    for (i, (p, q)) in a.iter().zip(b).enumerate() {
        let flag = if i == 0 { 2 } else { 0 };
        for (pos, c) in [p, q] {
            out.push(StripVertex { pos: *pos, st: [0, 0], rgbf: [c[0], c[1], c[2], flag] });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tri(out: &mut Vec<StageVertex>, t: [(V3, V2); 3]) {
        for (k, (pos, uv)) in t.into_iter().enumerate() {
            out.push(StageVertex { pos, uv: uv.map(|x| (x * 4096.0) as u16), rgbf: [100, 100, 100, if k < 2 { 2 } else { 0 }] });
        }
    }
    fn quad(out: &mut Vec<StageVertex>, q: [(V3, V2); 4]) {
        tri(out, [q[0], q[1], q[2]]);
        tri(out, [q[1], q[2], q[3]]);
    }

    /// One arm of a holder on the wall x = 0, its candle at x = 25.
    fn holder_mesh() -> StageMesh {
        let mut v = Vec::new();
        // The plate.
        quad(&mut v, [([0.0, 0.0, -19.0], [0.01, 0.01]), ([0.0, 0.0, 19.0], [0.01, 0.25]), ([0.0, 84.0, -19.0], [0.61, 0.01]), ([0.0, 84.0, 19.0], [0.61, 0.25])]);
        // The arm's card, the crossing card.
        quad(&mut v, [([0.0, 13.0, 0.0], [0.619, 0.998]), ([37.0, 13.0, 0.0], [0.996, 0.998]), ([0.0, 87.0, 0.0], [0.619, 0.004]), ([37.0, 87.0, 0.0], [0.996, 0.004])]);
        quad(&mut v, [([25.0, 35.0, -10.0], [0.787, 0.699]), ([25.0, 35.0, 10.0], [0.996, 0.699]), ([25.0, 87.0, -10.0], [0.787, 0.004]), ([25.0, 87.0, 10.0], [0.996, 0.004])]);
        let line = [[25.0, 35.0], [24.0, 24.0], [18.0, 15.0], [8.0, 15.0], [1.0, 25.0], [1.0, 60.0]];
        for (k, p) in line.windows(2).enumerate() {
            let (a, b) = if k % 2 == 0 { (0.562, 0.704) } else { (0.704, 0.562) };
            let at = |q: [f32; 2], s: f32| [q[0], q[1], s];
            quad(&mut v, [(at(p[0], -1.9), [0.62, a]), (at(p[0], 1.9), [0.646, a]), (at(p[1], -1.9), [0.62, b]), (at(p[1], 1.9), [0.646, b])]);
        }
        let n = v.len() as u32;
        StageMesh { vertices: v, groups: vec![n] }
    }

    #[test]
    fn a_holder_gets_a_round_candle() {
        let m = holder_mesh();
        let r = rebuild(&m, 0, true).expect("a candle");
        assert_eq!(r.wicks.len(), 1);
        let (w, size) = r.wicks[0];
        assert!((w[0] - 25.0).abs() < 1e-3 && w[2].abs() < 1e-3 && w[1] > 74.0 && w[1] < 80.0, "{w:?}");
        assert!((size - 52.0).abs() < 0.05);
        assert_eq!(r.mesh.groups, vec![r.mesh.vertices.len() as u32]);
        // The plate's two triangles are first, as they were.
        assert!(r.mesh.vertices[..6].iter().zip(&m.vertices[..6]).all(|(a, b)| a.pos == b.pos && a.uv == b.uv));
        // Nothing sticks out of the holder's old outline by more than wax.
        for v in &r.mesh.vertices {
            assert!(v.pos[0] > -1.5 && v.pos[0] < 37.0 && v.pos[1] >= 0.0 && v.pos[1] < 87.0, "{:?}", v.pos);
            assert!(v.pos.iter().all(|x| x.is_finite()));
        }
        // The arm reaches the wall's bar.
        assert!(r.mesh.vertices[6..].iter().any(|v| v.pos[0] < 2.0 && v.pos[1] > 55.0));
        assert!(rebuild(&m, 0, false).expect("a candle").wicks.is_empty());
    }

    #[test]
    fn a_card_that_stops_at_the_wax_gets_the_same_candle_and_no_flame() {
        // As the Library's: the crossing card starts at the wax.
        let mut m = holder_mesh();
        let v = 0.004 + 0.135;
        for p in m.vertices.iter_mut().filter(|p| p.uv[0] > 3200 && p.uv[1] < 100 && p.pos[1] > 80.0) {
            p.uv[1] = (v * 4096.0) as u16;
            p.pos[1] -= 0.135 / 0.695 * 52.0;
        }
        let (a, b) = (rebuild(&holder_mesh(), 0, true).expect("a candle"), rebuild(&m, 0, true).expect("a candle"));
        assert!(b.wicks.is_empty());
        let top = |r: &Rebuilt| r.mesh.vertices[6..].iter().map(|v| v.pos[1]).fold(0.0, f32::max);
        assert!((top(&a) - top(&b)).abs() < 0.1, "{} {}", top(&a), top(&b));
    }

    #[test]
    fn a_card_cut_in_two_is_one_candle() {
        // As the Library's burning ones: cut across at v = 0.31.
        let whole = holder_mesh();
        let mut m = StageMesh::default();
        for t in whole.vertices.chunks_exact(3) {
            let is_cross = t.iter().all(|v| v.uv[0] > 3200);
            if !is_cross {
                m.vertices.extend_from_slice(t);
            }
        }
        let y = |v: f32| 87.0 - (v - 0.004) / 0.695 * 52.0;
        for (a, b) in [(0.004, 0.31), (0.31, 0.699)] {
            let p = |z: f32, u: f32, v: f32| ([25.0, y(v), z], [u, v]);
            quad(&mut m.vertices, [p(-10.0, 0.787, a), p(10.0, 0.996, a), p(-10.0, 0.787, b), p(10.0, 0.996, b)]);
        }
        m.groups = vec![m.vertices.len() as u32];
        let r = rebuild(&m, 0, true).expect("a candle");
        assert_eq!(r.wicks.len(), 1);
        let w = rebuild(&whole, 0, true).expect("a candle").wicks[0];
        assert!((w.0[1] - r.wicks[0].0[1]).abs() < 0.1 && (w.1 - r.wicks[0].1).abs() < 0.1, "{w:?} {:?}", r.wicks);
    }

    #[test]
    fn faces_wind_as_flagged() {
        let r = rebuild(&holder_mesh(), 0, true).expect("a candle");
        // The candle's side (above the cup, outside the pool).
        let v = &r.mesh.vertices;
        let mut seen = 0;
        for i in 8..v.len() {
            if v[i].rgbf[3] & 2 != 0 {
                continue;
            }
            let p = [v[i - 2].pos, v[i - 1].pos, v[i].pos];
            if p.iter().any(|q| q[1] < 45.0 || q[1] > 74.0 || (q[0] - 25.0).hypot(q[2]) < 3.5) || p.iter().any(|q| (q[0] - 25.0).hypot(q[2]) > 6.0) {
                continue;
            }
            let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            let out = dot(n, [p[0][0] - 25.0, 0.0, p[0][2]]) > 0.0;
            assert_eq!(out, v[i].rgbf[3] & 1 == 1, "triangle {i}");
            seen += 1;
        }
        assert!(seen > 100);
    }

    #[test]
    fn other_parts_are_left_alone() {
        let mut m = holder_mesh();
        for v in &mut m.vertices {
            v.uv = v.uv.map(|t| t / 2);
        }
        assert!(rebuild(&m, 0, true).is_none());
        assert_eq!(holder(1), None);
    }

    #[test]
    fn a_flame_stands_on_its_wick() {
        let (mut f, mut h) = (Vec::new(), Vec::new());
        flame(&mut f, [10.0, 50.0, 20.0], 52.0, [300.0, 60.0, 20.0], 1.0);
        halo(&mut h, [10.0, 50.0, 20.0], 52.0, [300.0, 60.0, 20.0], 1.0);
        assert!(f.iter().all(|v| (v.pos[2] - 20.0).abs() < 5.0 && v.pos[1] > 48.0 && v.pos[1] < 64.0));
        // The glow's middle is on the line from the eye to the flame.
        let c = h.iter().max_by_key(|v| v.rgbf[0]).expect("a glow");
        assert!((c.pos[2] - 20.0).abs() < 0.1 && (c.pos[1] - 55.2).abs() < 1.5, "{:?}", c.pos);
        // It fades to nothing at its rim: no edge.
        assert!(h.iter().rev().take(48).step_by(2).all(|v| v.rgbf[..3] == [0, 0, 0]));
    }
}
