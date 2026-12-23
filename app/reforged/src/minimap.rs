//! Mini map (F1 > Game > "Mini map"): a round radar in the top right of
//! the 16:9 picture with the player in the middle, the guards around them
//! and each guard's field of view as the game's AI tests it
//! (`sor_machine::minimap`). Up is where the camera looks. Cones are pale
//! while a guard is calm, orange while its suspicion rises and red once
//! it is on alert. A faint ring shows how far a stealth guard hears.
//! Guards beyond the map's edge that are suspicious or alert get a mark on
//! the rim pointing at them.

use sor_machine::minimap::{Awareness, Guard, View, NEAR_HALF, NEAR_RAD};

use crate::ui::{rgb, Canvas, Rgba};

/// When the map shows (`display.ini` `minimap`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// The original game: no map.
    #[default]
    Off,
    /// Only where guards follow the stealth rules (Octavianus's missions).
    Stealth,
    /// Whenever an area is being played.
    Always,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Off, Mode::Stealth, Mode::Always];

    pub fn parse(s: &str) -> Option<Mode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "original" | "0" | "false" | "no" => Some(Mode::Off),
            "stealth" | "missions" | "on" | "1" | "true" | "yes" => Some(Mode::Stealth),
            "always" => Some(Mode::Always),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Stealth => "stealth",
            Mode::Always => "always",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::Off => "Off",
            Mode::Stealth => "Stealth missions",
            Mode::Always => "Always",
        }
    }

    /// Whether `v` is a view this mode shows.
    pub fn shows(self, v: &View) -> bool {
        match self {
            Mode::Off => false,
            Mode::Stealth => v.stealth(),
            Mode::Always => true,
        }
    }
}

/// Map sizes (`display.ini` `minimap_size`): diameter as a share of the
/// picture height.
pub const SIZES: [(&str, f32); 3] = [("small", 0.22), ("medium", 0.28), ("large", 0.36)];
/// Map zoom (`display.ini` `minimap_range`): game units (~1 cm) from the
/// middle to the rim.
pub const RANGES: [(&str, f32); 3] = [("near", 1500.0), ("normal", 2500.0), ("far", 4000.0)];

/// Where the map goes for a picture rectangle `r` (x, y, w, h): canvas
/// side and top-left corner, top right inside the picture.
pub fn layout(r: [f32; 4], size: u8) -> (u32, u32, u32) {
    let k = SIZES[(size as usize).min(SIZES.len() - 1)].1;
    let side = (r[3] * k).round().clamp(96.0, 1200.0) as u32;
    let x = (r[0] + r[2] - side as f32 - r[3] * 0.035).max(0.0) as u32;
    let y = (r[1] + r[3] * 0.035).max(0.0) as u32;
    (side, x, y)
}

fn colour(a: Awareness) -> u32 {
    match a {
        Awareness::Calm => 0xffd24a,
        Awareness::Suspicious => 0xffa028,
        Awareness::Alert => 0xff3a28,
    }
}

#[inline(always)]
fn len(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

/// iq's pie: signed distance to a sector of radius `r` and half-angle
/// `h` (radians) around +y, at local point (x, y).
fn pie(x: f32, y: f32, h: f32, r: f32) -> f32 {
    let (s, c) = h.min(std::f32::consts::PI).sin_cos();
    let x = x.abs();
    let l = len(x, y) - r;
    let k = (x * s + y * c).clamp(0.0, r);
    let m = len((x - s * k), y - c * k);
    let side = c * x - s * y;
    l.max(if side >= 0.0 { m } else { -m })
}

/// Signed distance (map pixels) to the area a guard sees, as the game
/// tests it: its view cone out to its sight reach, and a half disc in
/// front of it out to 250 units. `(x, y)` is relative to the guard on the
/// map (y down), `phi` the map angle it looks at, `k` pixels per unit.
fn seen(g: &Guard, x: f32, y: f32, phi: f32, k: f32) -> f32 {
    let (s, c) = phi.sin_cos();
    let up = -y;
    let fwd = x * s + up * c;
    let side = x * c - up * s;
    let cone = pie(side, fwd, g.half, g.sight * k);
    let near = pie(side, fwd, NEAR_HALF, NEAR_RAD.min(g.sight) * k);
    cone.min(near)
}

/// The level's layout baked once into a top-down picture (world space):
/// where there is floor near the player's height and where walls stand at
/// about waist height, from the game's own collision (`sor_machine::
/// minimap::level`). Baked again when the area's collision changes or the
/// player goes up or down a floor.
pub struct Plan {
    /// The collision fingerprint and the height the plan was cut at.
    pub key: u64,
    pub y: f32,
    x0: f32,
    z0: f32,
    /// Game units a cell.
    s: f32,
    w: usize,
    h: usize,
    floor: Vec<u8>,
    wall: Vec<u8>,
    /// The walls again at 2, 4, 8... times the cell size, each cell the
    /// strongest wall under it, so a zoomed-out map keeps every wall a
    /// full pixel wide (no broken, dashed lines).
    wall_mips: Vec<(usize, usize, Vec<u8>)>,
    /// The triangles the guards' wall test uses (`sor_machine::minimap::
    /// sight_walls`), each with its ground box (x0, z0, x1, z1).
    sight: Vec<(Tri, [f32; 4])>,
    /// Each guard's ray fan from the last paint, by where it stands and
    /// looks: a guard that keeps still is not worked out again every frame.
    fans: std::sync::Mutex<std::collections::HashMap<[i32; 9], std::sync::Arc<Fan>>>,
}

use sor_machine::minimap::Tri;

/// Where a guard's view is blocked, ray by ray: `RAYS` rays from `a0`
/// (radians, game convention) in steps of `da`, each a sorted list of
/// blocked stretches (game units along the ground from the guard's feet).
/// Worked out the way the game tests sight (`target_check_sight`
/// 0x173c50 + `Obstruct_check` 0x276c40): the player at ground distance
/// d is seen only if the line from the guard's eyes to the player's aimed
/// joint crosses no wall, the up/down angle from feet to feet is within
/// the guard's limit, and eyes-to-feet is within its sight reach.
pub struct Fan {
    a0: f32,
    da: f32,
    rays: Vec<Vec<(f32, f32)>>,
}

impl Fan {
    /// Signed distance (game units, along the ray) from ground distance
    /// `d` on ray angle `a` to the edge of what is seen: negative inside
    /// the seen part, positive where blocked.
    #[inline]
    fn edge(&self, a: f32, d: f32) -> f32 {
        let f = ((a - self.a0) / self.da).round();
        let i = (f.max(0.0) as usize).min(self.rays.len() - 1);
        let mut best = f32::MAX;
        for &(lo, hi) in &self.rays[i] {
            if d >= lo && d <= hi {
                return (d - lo).min(hi - d);
            }
            best = best.min((lo - d).abs()).min((d - hi).abs());
        }
        -best
    }
}

/// Floors count as "this floor" from this far below to this far above the
/// player's feet; walls are cut at this height above them (waist, about
/// where the game's sight test runs from a guard's neck to a target).
const FLOOR_BELOW: f32 = 160.0;
const FLOOR_ABOVE: f32 = 120.0;
const WALL_CUT: f32 = 90.0;
/// Re-cut the plan once the player is this far up or down from its cut.
pub const RECUT: f32 = 110.0;
/// Guards further up or down than this are on another floor: a dim dot
/// (their cone still shows where they see onto the player's floor).
const OTHER_FLOOR: f32 = 250.0;

impl Plan {
    pub fn bake(tris: &[Tri], sight: &[Tri], key: u64, y: f32) -> Plan {
        let (mut x0, mut z0, mut x1, mut z1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for t in tris {
            for v in &t.v {
                x0 = x0.min(v[0]);
                x1 = x1.max(v[0]);
                z0 = z0.min(v[2]);
                z1 = z1.max(v[2]);
            }
        }
        if tris.is_empty() || !(x1 > x0 && z1 > z0) {
            return Plan { key, y, x0: 0.0, z0: 0.0, s: 1.0, w: 0, h: 0, floor: vec![], wall: vec![], wall_mips: vec![], sight: boxed(sight), fans: Default::default() };
        }
        let s = ((x1 - x0).max(z1 - z0) / 3072.0).max(8.0);
        let (w, h) = (((x1 - x0) / s) as usize + 3, ((z1 - z0) / s) as usize + 3);
        let (x0, z0) = (x0 - s, z0 - s);
        let mut floor = vec![0u8; w * h];
        let mut wall = vec![0u8; w * h];
        let cell = |x: f32, z: f32| ((x - x0) / s, (z - z0) / s);
        // Floors on this level: filled triangles.
        for t in tris.iter().filter(|t| t.n[1] > 0.5 && t.v.iter().all(|v| v[1] > y - FLOOR_BELOW && v[1] < y + FLOOR_ABOVE)) {
            let p: Vec<(f32, f32)> = t.v.iter().map(|v| cell(v[0], v[2])).collect();
            let e = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
            let area = e(p[0], p[1], p[2]);
            if area.abs() < 1e-6 {
                continue;
            }
            let (bx0, bx1) = (p.iter().map(|q| q.0).fold(f32::MAX, f32::min).floor().max(0.0) as usize, p.iter().map(|q| q.0).fold(f32::MIN, f32::max).ceil().min(w as f32 - 1.0) as usize);
            let (by0, by1) = (p.iter().map(|q| q.1).fold(f32::MAX, f32::min).floor().max(0.0) as usize, p.iter().map(|q| q.1).fold(f32::MIN, f32::max).ceil().min(h as f32 - 1.0) as usize);
            for cy in by0..=by1 {
                for cx in bx0..=bx1 {
                    let q = (cx as f32 + 0.5, cy as f32 + 0.5);
                    let (a, b, c) = (e(p[1], p[2], q), e(p[2], p[0], q), e(p[0], p[1], q));
                    // A little slack so seams between triangles close.
                    let tol = -0.6 * area.abs().sqrt();
                    let inside = if area > 0.0 { a >= tol && b >= tol && c >= tol } else { -a >= tol && -b >= tol && -c >= tol };
                    if inside {
                        floor[cy * w + cx] = 255;
                    }
                }
            }
        }
        // Walls: where steep triangles cross the cut, a line one cell wide.
        let hc = y + WALL_CUT;
        for t in tris.iter().filter(|t| t.n[1].abs() < 0.6) {
            let mut pts = [(0f32, 0f32); 3];
            let mut n = 0;
            for i in 0..3 {
                let (a, b) = (t.v[i], t.v[(i + 1) % 3]);
                if (a[1] - hc) * (b[1] - hc) < 0.0 && n < 3 {
                    let k = (hc - a[1]) / (b[1] - a[1]);
                    pts[n] = cell(a[0] + k * (b[0] - a[0]), a[2] + k * (b[2] - a[2]));
                    n += 1;
                }
            }
            if n < 2 {
                continue;
            }
            let (a, b) = (pts[0], pts[1]);
            let (lx0, lx1) = ((a.0.min(b.0) - 2.0).max(0.0) as usize, ((a.0.max(b.0) + 2.0) as usize).min(w - 1));
            let (ly0, ly1) = ((a.1.min(b.1) - 2.0).max(0.0) as usize, ((a.1.max(b.1) + 2.0) as usize).min(h - 1));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l2 = (dx * dx + dy * dy).max(1e-6);
            for cy in ly0..=ly1 {
                for cx in lx0..=lx1 {
                    let q = (cx as f32 + 0.5, cy as f32 + 0.5);
                    let k = (((q.0 - a.0) * dx + (q.1 - a.1) * dy) / l2).clamp(0.0, 1.0);
                    let d = len((q.0 - a.0 - k * dx), q.1 - a.1 - k * dy);
                    let v = ((1.2 - d).clamp(0.0, 1.0) * 255.0) as u8;
                    let c = &mut wall[cy * w + cx];
                    *c = (*c).max(v);
                }
            }
        }
        let mut wall_mips = Vec::new();
        let (mut mw, mut mh, mut g) = (w, h, wall.clone());
        while mw > 8 && mh > 8 && wall_mips.len() < 6 {
            let (nw, nh) = (mw.div_ceil(2), mh.div_ceil(2));
            let mut n = vec![0u8; nw * nh];
            for z in 0..mh {
                for x in 0..mw {
                    let o = &mut n[(z / 2) * nw + x / 2];
                    *o = (*o).max(g[z * mw + x]);
                }
            }
            wall_mips.push((nw, nh, n.clone()));
            (mw, mh, g) = (nw, nh, n);
        }
        Plan { key, y, x0, z0, s, w, h, floor, wall, wall_mips, sight: boxed(sight), fans: Default::default() }
    }

    /// Floor and wall cover (0..1) at world (x, z), bilinear.
    #[inline]
    fn sample(&self, x: f32, z: f32, px: f32) -> (f32, f32) {
        if self.w < 2 {
            return (0.0, 0.0);
        }
        let fl = Self::bilinear(&self.floor, self.w, self.h, (x - self.x0) / self.s, (z - self.z0) / self.s);
        // The wall level whose cells are about a pixel (`px` units) wide.
        let mut level = 0;
        while level < self.wall_mips.len() && self.s * (2 << level) as f32 <= px * 1.2 {
            level += 1;
        }
        let (g, w, h, s) = match level {
            0 => (&self.wall, self.w, self.h, self.s),
            l => {
                let m = &self.wall_mips[l - 1];
                (&m.2, m.0, m.1, self.s * (1 << l) as f32)
            }
        };
        (fl, Self::bilinear(g, w, h, (x - self.x0) / s, (z - self.z0) / s))
    }

    /// Bilinear read of a w x h byte grid at cell coordinates (x, z), 0..1.
    #[inline]
    fn bilinear(g: &[u8], w: usize, h: usize, x: f32, z: f32) -> f32 {
        let (fx, fz) = (x - 0.5, z - 0.5);
        if w < 2 || h < 2 || fx < 0.0 || fz < 0.0 || fx >= (w - 1) as f32 || fz >= (h - 1) as f32 {
            return 0.0;
        }
        let (ix, iz) = (fx as usize, fz as usize);
        let (tx, tz) = (fx - ix as f32, fz - iz as f32);
        let i = iz * w + ix;
        let a = g[i] as f32 * (1.0 - tx) + g[i + 1] as f32 * tx;
        let b = g[i + w] as f32 * (1.0 - tx) + g[i + w + 1] as f32 * tx;
        (a * (1.0 - tz) + b * tz) / 255.0
    }


    /// A guard's [`Fan`] (`span` either side of where it looks), kept for
    /// the next paint. `floor` is the player's feet height (the map shows
    /// where the player could stand on their own floor), `blockers` the
    /// objects in the way this frame.
    fn fan(&self, g: &Guard, span: f32, floor: f32, blockers: &[Tri], bkey: u64) -> std::sync::Arc<Fan> {
        let q = |v: f32, s: f32| (v * s).round() as i32;
        let id = [q(g.pos[0], 1.0), q(g.pos[1], 1.0), q(g.look, 2000.0), q(span, 2000.0), q(g.sight, 1.0), q(g.eye, 0.5), q(g.aim, 0.5), q(floor, 0.5), bkey as i32 ^ (bkey >> 32) as i32 ^ q(g.pitch, 1000.0) ^ ((g.walls as i32) << 30)];
        let mut fans = self.fans.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(f) = fans.get(&id) {
            return f.clone();
        }
        let near: Vec<&Tri> = if g.walls {
            let r = g.sight;
            self.sight
                .iter()
                .filter(|(_, b)| b[0] < g.pos[0] + r && b[2] > g.pos[0] - r && b[1] < g.pos[1] + r && b[3] > g.pos[1] - r)
                .map(|(t, _)| t)
                .chain(blockers.iter())
                .collect()
        } else {
            vec![]
        };
        let f = std::sync::Arc::new(fan(g, span, floor, &near));
        // Old fans of guards that moved on: dropped now and then.
        if fans.len() > 256 {
            fans.clear();
        }
        fans.insert(id, f.clone());
        f
    }
}

fn boxed(tris: &[Tri]) -> Vec<(Tri, [f32; 4])> {
    tris.iter()
        .map(|t| {
            let (xs, zs) = (t.v.map(|v| v[0]), t.v.map(|v| v[2]));
            let b = [xs[0].min(xs[1]).min(xs[2]), zs[0].min(zs[1]).min(zs[2]), xs[0].max(xs[1]).max(xs[2]), zs[0].max(zs[1]).max(zs[2])];
            (*t, b)
        })
        .collect()
}

/// Works out a guard's [`Fan`] against the triangles `tris`.
fn fan(g: &Guard, span: f32, floor: f32, tris: &[&Tri]) -> Fan {
    let a0 = g.look - span;
    let da = 2.0 * span / (RAYS - 1) as f32;
    let mut rays: Vec<Vec<(f32, f32)>> = vec![Vec::new(); RAYS];
    let e = g.eye;
    let mut t = g.aim;
    if (t - e).abs() < 0.01 {
        t = e - 0.01;
    }
    let (ylo, yhi) = (e.min(t), e.max(t));
    // Reach: eyes to feet within the sight reach (3D).
    let dh = e - floor;
    let reach = (g.sight * g.sight - dh * dh).max(0.0).sqrt();
    // Up/down limit from the guard's feet to the player's feet.
    let rise = (floor - g.y).abs();
    let close = if g.pitch >= 0.0 { if g.pitch >= std::f32::consts::FRAC_PI_2 - 1e-3 { 0.0 } else { rise / g.pitch.tan() } } else { 0.0 };
    for r in rays.iter_mut() {
        if close > 0.0 {
            r.push((0.0, close));
        }
        r.push((reach, f32::MAX));
    }
    let wrap = |a: f32| (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    for tri in tris {
        // Which rays the triangle can touch.
        let rel = tri.v.map(|v| wrap((v[0] - g.pos[0]).atan2(v[2] - g.pos[1]) - g.look));
        let (lo, hi) = (rel[0].min(rel[1]).min(rel[2]), rel[0].max(rel[1]).max(rel[2]));
        let (i0, i1) = if hi - lo > std::f32::consts::PI {
            (0, RAYS - 1)
        } else {
            let i0 = ((lo + span) / da).floor();
            let i1 = ((hi + span) / da).ceil();
            if i1 < 0.0 || i0 > (RAYS - 1) as f32 {
                continue;
            }
            (i0.max(0.0) as usize, (i1 as usize).min(RAYS - 1))
        };
        for (i, r) in rays.iter_mut().enumerate().take(i1 + 1).skip(i0) {
            let (sx, cz) = (a0 + da * i as f32).sin_cos();
            // The triangle cut by the upright plane through the ray: a
            // segment in (along, height).
            let w = tri.v.map(|v| (v[0] - g.pos[0]) * cz - (v[2] - g.pos[1]) * sx);
            let al = tri.v.map(|v| (v[0] - g.pos[0]) * sx + (v[2] - g.pos[1]) * cz);
            let mut pts: [(f32, f32); 3] = [(0.0, 0.0); 3];
            let mut n = 0;
            for k in 0..3 {
                let j = (k + 1) % 3;
                let (wa, wb) = (w[k], w[j]);
                if (wa <= 0.0 && wb >= 0.0) || (wa >= 0.0 && wb <= 0.0) {
                    let u = if (wa - wb).abs() < 1e-9 { 0.0 } else { wa / (wa - wb) };
                    if n < 3 {
                        pts[n] = (al[k] + (al[j] - al[k]) * u, tri.v[k][1] + (tri.v[j][1] - tri.v[k][1]) * u);
                        n += 1;
                    }
                }
            }
            if n < 2 {
                continue;
            }
            let (mut p, mut q) = (pts[0], pts[1]);
            if n == 3 {
                // A corner on the plane: take the two farthest apart.
                let d = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() + (a.1 - b.1).abs();
                if d(pts[0], pts[2]) > d(p, q) {
                    q = pts[2];
                }
                if d(pts[1], pts[2]) > d(p, q) {
                    p = pts[1];
                    q = pts[2];
                }
            }
            // In front of the guard only.
            let clip_s = |p: (f32, f32), q: (f32, f32)| -> Option<((f32, f32), (f32, f32))> {
                if p.0 < 0.0 && q.0 < 0.0 {
                    return None;
                }
                let cut = |a: (f32, f32), b: (f32, f32)| {
                    let u = a.0 / (a.0 - b.0);
                    (0.0, a.1 + (b.1 - a.1) * u)
                };
                Some(if p.0 < 0.0 { (cut(p, q), q) } else if q.0 < 0.0 { (p, cut(q, p)) } else { (p, q) })
            };
            let Some((p, q)) = clip_s(p, q) else { continue };
            // Only the part between the eyes' and the aimed joint's height
            // can cross the line of sight.
            let clip_y = |p: (f32, f32), q: (f32, f32)| -> Option<((f32, f32), (f32, f32))> {
                let (mut p, mut q) = (p, q);
                if p.1 > q.1 {
                    std::mem::swap(&mut p, &mut q);
                }
                if q.1 < ylo || p.1 > yhi {
                    return None;
                }
                let at = |a: (f32, f32), b: (f32, f32), y: f32| if (b.1 - a.1).abs() < 1e-9 { a } else { (a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1), y) };
                let np = if p.1 < ylo { at(p, q, ylo) } else { p };
                let nq = if q.1 > yhi { at(p, q, yhi) } else { q };
                Some((np, nq))
            };
            let Some((p, q)) = clip_y(p, q) else { continue };
            // Seen from the eyes, the segment hides the ground stretch
            // whose sight lines pass through it.
            let proj = |(s, y): (f32, f32)| if (y - e).abs() < 1e-3 { f32::MAX } else { (s * (t - e) / (y - e)).max(s) };
            let (d1, d2) = (proj(p), proj(q));
            r.push((d1.min(d2), d1.max(d2)));
        }
    }
    for r in rays.iter_mut() {
        r.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut m: Vec<(f32, f32)> = Vec::with_capacity(r.len());
        for &(lo, hi) in r.iter() {
            match m.last_mut() {
                Some(l) if lo <= l.1 => l.1 = l.1.max(hi),
                _ => m.push((lo, hi)),
            }
        }
        *r = m;
    }
    Fan { a0, da, rays }
}

/// One guard's cone ready to paint: map pixel position, look direction,
/// reach, and how far its view gets past walls ray by ray.
struct Cone {
    gx: f32,
    gy: f32,
    phi: f32,
    sin: f32,
    cos: f32,
    reach: f32,
    /// The "right next to it" radius (map pixels).
    near: f32,
    level: usize,
    guard: Guard,
    /// Where walls and the up/down limit block the view.
    fan: Option<std::sync::Arc<Fan>>,
}

const RAYS: usize = 720;

/// Paints the map on a `side` square canvas, `range` game units to the
/// rim, over the level plan when there is one.
pub fn paint(side: u32, v: &View, range: f32, stealth_only: bool, plan: Option<&Plan>) -> Canvas {
    let mut cv = Canvas::new(side, side);
    let s = side as f32;
    let (cx, cy) = (s / 2.0, s / 2.0);
    let rim = s / 2.0 - s * 0.04;
    let k = rim / range.max(1.0);
    let t = (s / 220.0).max(1.0);
    let py = v.player[1];
    // The cones that show: on this floor, inside the map, and (in stealth
    // missions) only the guards that follow the stealth rules.
    let mut cones: Vec<Cone> = Vec::new();
    let bkey = v.blockers.iter().flat_map(|t| t.v.iter().flatten()).fold(0xcbf2_9ce4_8422_2325u64, |h, x| (h ^ x.to_bits() as u64).wrapping_mul(0x0100_0000_01b3));
    // A hiding player is seen by no one (`Pl_stealth_check`).
    for g in v.guards.iter().filter(|_| !v.hidden) {
        // The game measures from the eyes to the player's feet (3D).
        let dh = g.eye - py;
        let ground = |r: f32| (r * r - dh * dh).max(0.0).sqrt();
        let reach = ground(g.sight) * k;
        let (mx, my) = v.to_map(g.pos);
        let (gx, gy) = (cx + mx * k, cy - my * k);
        if reach <= 0.0 || (stealth_only && !g.stealth) || len((gx - cx), gy - cy) - reach > rim {
            continue;
        }
        let span = g.half.max(NEAR_HALF).min(std::f32::consts::PI);
        let fan = match plan {
            Some(p) => p.fan(g, span, py, &v.blockers, bkey),
            None => std::sync::Arc::new(fan(g, span, py, &v.blockers.iter().collect::<Vec<_>>())),
        };
        let phi = v.map_angle(g.look);
        let near = ground(NEAR_RAD.min(g.sight)) * k;
        cones.push(Cone { gx, gy, phi, sin: phi.sin(), cos: phi.cos(), reach, near, level: g.awareness as usize, guard: *g, fan: Some(fan) });
    }
    let bg = [0.06, 0.05, 0.04];
    let floor_c = [0.27, 0.25, 0.22];
    let wall_c = [0.93, 0.86, 0.68];
    let cone_c = [colour(Awareness::Calm), colour(Awareness::Suspicious), colour(Awareness::Alert)].map(|h| [((h >> 16) & 255) as f32 / 255.0, ((h >> 8) & 255) as f32 / 255.0, (h & 255) as f32 / 255.0]);
    let (fw, rt) = (v.fwd, v.right);
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
    // The cones' union as a distance field on a coarse grid (every CELL
    // pixels), read back bilinearly: a distance field stays smooth, so the
    // edge keeps its anti-aliasing at a quarter of the work.
    const CELL: f32 = 2.0;
    let gw = (s / CELL) as usize + 2;
    let mut field = vec![[f32::MAX; 3]; gw * gw];
    for q in &cones {
        let near_r = q.near;
        let lo = |c: f32| (((c - q.reach - 2.0) / CELL).floor().max(0.0) as usize).min(gw - 1);
        let hi = |c: f32| (((c + q.reach + 2.0) / CELL).ceil().max(0.0) as usize).min(gw - 1);
        for j in lo(q.gy)..=hi(q.gy) {
            for i in lo(q.gx)..=hi(q.gx) {
                let (dx, dy) = (i as f32 * CELL - q.gx, j as f32 * CELL - q.gy);
                let up = -dy;
                let fwd = dx * q.sin + up * q.cos;
                let side = dx * q.cos - up * q.sin;
                let mut d = pie(side, fwd, q.guard.half, q.reach).min(pie(side, fwd, NEAR_HALF, near_r));
                if d < CELL * 2.0 + 2.0 {
                    // Walls, and the up/down limit: what the game's test
                    // would not see is cut away.
                    if let Some(f) = &q.fan {
                        d = d.max(f.edge(q.guard.look + side.atan2(fwd), len(side, fwd) / k) * k);
                    }
                }
                let e = &mut field[j * gw + i];
                e[0] = e[0].min(d);
                e[q.level] = e[q.level].min(d);
                if q.level == 2 {
                    e[1] = e[1].min(d);
                }
            }
        }
    }
    let any = !cones.is_empty();
    let read = |x: f32, y: f32| -> [f32; 3] {
        let (fx, fy) = ((x / CELL).clamp(0.0, (gw - 2) as f32), (y / CELL).clamp(0.0, (gw - 2) as f32));
        let (i, j) = ((fx as usize).min(gw - 2), (fy as usize).min(gw - 2));
        let (tx, ty) = (fx - i as f32, fy - j as f32);
        let (a, b, c, d) = (field[j * gw + i], field[j * gw + i + 1], field[(j + 1) * gw + i], field[(j + 1) * gw + i + 1]);
        let mut o = [0.0; 3];
        for n in 0..3 {
            // Far from every cone the field holds MAX: keep it far.
            let m = a[n].max(b[n]).max(c[n]).max(d[n]);
            o[n] = if m > 1e30 { a[n].min(b[n]).min(c[n]).min(d[n]).max(8.0) } else { (a[n] * (1.0 - tx) + b[n] * tx) * (1.0 - ty) + (c[n] * (1.0 - tx) + d[n] * tx) * ty };
        }
        o
    };
    let rings = [(rim + t * 1.6, t * 1.4, [0.10, 0.07, 0.04], 0.9), (rim, t * 2.2, [0.69, 0.54, 0.29], 0.95), (rim - t * 1.4, t * 0.7, [0.94, 0.85, 0.6], 0.6)];
    let outer = rim + t * 2.4;
    cv.rect_with(0.0, 0.0, s, s, |u, w| {
        let (x, y) = (u * s, w * s);
        let r = len((x - cx), y - cy);
        if r > outer + 1.0 {
            return [0.0; 4];
        }
        let disc = r - rim;
        let inside = (0.5 - disc).clamp(0.0, 1.0);
        let mut c = bg;
        let mut a = 0.0;
        if inside > 0.0 {
            // Map units right / up of the player, then world.
            let (mr, mu) = ((x - cx) / k, (cy - y) / k);
            let wx = v.player[0] + mr * rt[0] + mu * fw[0];
            let wz = v.player[2] + mr * rt[1] + mu * fw[1];
            let (fl, wl) = plan.map_or((0.0, 0.0), |p| p.sample(wx, wz, 1.0 / k));
            c = mix(bg, floor_c, fl);
            if any {
                // All cones as one shape: the distance to their union, and
                // the most alarmed guard's colour where several overlap.
                let [d_all, d_sus, d_alert] = read(x, y);
                if d_all < 2.0 {
                    let fill = (0.5 - d_all).clamp(0.0, 1.0);
                    let mut cc = cone_c[0];
                    cc = mix(cc, cone_c[1], (0.5 - d_sus).clamp(0.0, 1.0));
                    cc = mix(cc, cone_c[2], (0.5 - d_alert).clamp(0.0, 1.0));
                    c = mix(c, cc, fill * 0.45);
                    // One outline round the whole shape.
                    let edge = (t * 0.7 + 0.5 - d_all.abs()).clamp(0.0, 1.0);
                    c = mix(c, cc, edge * 0.85);
                }
            }
            c = mix(c, wall_c, wl);
            a = 0.88 * inside;
        }
        // The bronze rim (the game's HUD frames are bronze and gold): a
        // dark outer line, the gold band, a fine light inner line.
        for (rr, wd, col, op) in rings {
            let cov = (0.5 - ((r - rr).abs() - wd / 2.0)).clamp(0.0, 1.0) * op;
            if cov > 0.0 {
                let na = cov + a * (1.0 - cov);
                c = mix(c, col, cov / na.max(1e-6));
                a = na;
            }
        }
        [c[0], c[1], c[2], a]
    });
    // Guards: a dot with a nose where the head points; off the map, a
    // mark on the rim for the ones that are after the player.
    let dot = (s * 0.02).max(3.0);
    let mut order: Vec<&Guard> = v.guards.iter().collect();
    order.sort_by_key(|g| g.awareness as u8);
    for g in &order {
        let (mx, my) = v.to_map(g.pos);
        let (gx, gy) = (cx + mx * k, cy - my * k);
        let other = (g.y - py).abs() > OTHER_FLOOR;
        // Knocked out (or otherwise not looking): a grey dot, no cone.
        let minor = (stealth_only && !g.stealth) || g.down;
        let col = if minor || other { 0x8a8478 } else { colour(g.awareness) };
        let dot = if minor || other { dot * 0.7 } else { dot };
        let dist = len((gx - cx), gy - cy);
        if dist > rim - dot {
            if g.awareness != Awareness::Calm && !minor {
                let (ux, uy) = ((gx - cx) / dist, (gy - cy) / dist);
                let tip = (cx + ux * (rim + dot * 0.6), cy + uy * (rim + dot * 0.6));
                let base = (cx + ux * (rim - dot * 1.4), cy + uy * (rim - dot * 1.4));
                let (px, py) = (-uy * dot, ux * dot);
                cv.triangle(tip, (base.0 + px, base.1 + py), (base.0 - px, base.1 - py), rgb(col, 0.95));
            }
            continue;
        }
        let phi = v.map_angle(g.look);
        let (sx, sy) = (phi.sin(), -phi.cos());
        cv.triangle(
            (gx + sx * dot * 1.9, gy + sy * dot * 1.9),
            (gx - sy * dot * 0.8, gy + sx * dot * 0.8),
            (gx + sy * dot * 0.8, gy - sx * dot * 0.8),
            rgb(0x14100a, 0.9),
        );
        cv.ellipse(gx, gy, dot + t, dot + t, rgb(0x14100a, 0.9));
        cv.ellipse(gx, gy, dot, dot, rgb(col, 1.0));
    }
    // The player: an arrow the way they face.
    let phi = v.map_angle(v.facing);
    let (sx, sy) = (phi.sin(), -phi.cos());
    let (px, py) = (-sy, sx);
    let a = dot * 2.2;
    let arrow = |cv: &mut Canvas, a: f32, c: Rgba| {
        let tip = (cx + sx * a, cy + sy * a);
        let l = (cx - sx * a * 0.7 + px * a * 0.75, cy - sy * a * 0.7 + py * a * 0.75);
        let r = (cx - sx * a * 0.7 - px * a * 0.75, cy - sy * a * 0.7 - py * a * 0.75);
        let n = (cx - sx * a * 0.3, cy - sy * a * 0.3);
        cv.triangle(tip, l, n, c);
        cv.triangle(tip, n, r, c);
    };
    arrow(&mut cv, a + t * 2.0, rgb(0x14100a, 0.9));
    arrow(&mut cv, a, rgb(0x8fd8ff, 1.0));
    // A notch at the top: the way the camera looks.
    cv.triangle((cx, cy - rim + t * 4.0), (cx - dot * 0.9, cy - rim - t), (cx + dot * 0.9, cy - rim - t), rgb(0xf0d898, 0.95));
    cv
}

/// The map painted off the main loop: a 4K map is ~600 px square and
/// costs 10-30 ms of CPU to paint, and it changes on almost every game
/// frame in a stealth area (guards turn and walk), which held the whole
/// main loop to the paint's pace (no in-between frames). One worker
/// thread paints the newest asked-for view; older asks it never started
/// are dropped. The main loop only uploads finished maps.
pub struct Painter {
    shared: std::sync::Arc<(std::sync::Mutex<Slot>, std::sync::Condvar)>,
}

/// A map to paint: the view, canvas side, range, stealth-only, and a tag
/// handed back with the result (key and place).
pub struct Job<T> {
    pub view: View,
    pub side: u32,
    pub range: f32,
    pub stealth_only: bool,
    /// The stage's collision and its fingerprint (`sor_machine::minimap::
    /// level`), shared: the worker bakes its plan only when it changes.
    pub level: Option<Level>,
    pub tag: T,
}

type Tag = (Vec<i32>, u32, u32);

/// A stage's collision triangles with their fingerprint.
/// The stage's collision: fingerprint, triangles to draw, and the wall
/// triangles the guards' sight test uses.
pub type Level = std::sync::Arc<(u64, Vec<Tri>, Vec<Tri>)>;

#[derive(Default)]
struct Slot {
    job: Option<Job<Tag>>,
    done: Option<(Tag, u32, Vec<u8>)>,
    quit: bool,
}

impl Painter {
    pub fn new() -> Painter {
        let shared = std::sync::Arc::new((std::sync::Mutex::new(Slot::default()), std::sync::Condvar::new()));
        let w = shared.clone();
        let spawned = std::thread::Builder::new().name("minimap paint".into()).spawn(move || {
            let (m, cv) = &*w;
            let mut plan: Option<Plan> = None;
            loop {
                let job = {
                    let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
                    loop {
                        if g.quit {
                            return;
                        }
                        if let Some(j) = g.job.take() {
                            break j;
                        }
                        g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
                    }
                };
                // The level plan: baked again for a new stage or floor.
                match &job.level {
                    Some(l) => {
                        let y = job.view.player[1];
                        if plan.as_ref().map_or(true, |p| p.key != l.0 || (p.y - y).abs() > RECUT) {
                            plan = Some(Plan::bake(&l.1, &l.2, l.0, y));
                        }
                    }
                    None => plan = None,
                }
                let bytes = paint(job.side, &job.view, job.range, job.stealth_only, plan.as_ref()).bytes();
                m.lock().unwrap_or_else(|e| e.into_inner()).done = Some((job.tag, job.side, bytes));
            }
        });
        if let Err(e) = spawned {
            eprintln!("reforged: mini map painter thread: {e}");
        }
        Painter { shared }
    }

    /// Asks for a map; replaces an ask the worker has not started yet.
    pub fn ask(&self, job: Job<Tag>) {
        let (m, cv) = &*self.shared;
        m.lock().unwrap_or_else(|e| e.into_inner()).job = Some(job);
        cv.notify_one();
    }

    /// The newest finished map, if one came since the last call: its tag,
    /// side and premultiplied RGBA8 pixels.
    pub fn take(&self) -> Option<(Tag, u32, Vec<u8>)> {
        self.shared.0.lock().unwrap_or_else(|e| e.into_inner()).done.take()
    }

    /// Drops any ask and any finished map (the map went away).
    pub fn clear(&self) {
        let mut g = self.shared.0.lock().unwrap_or_else(|e| e.into_inner());
        g.job = None;
        g.done = None;
    }
}

impl Default for Painter {
    fn default() -> Painter {
        Painter::new()
    }
}

impl Drop for Painter {
    fn drop(&mut self) {
        let (m, cv) = &*self.shared;
        m.lock().unwrap_or_else(|e| e.into_inner()).quit = true;
        cv.notify_one();
    }
}

/// What the map last showed, to repaint only on a change: positions in
/// pixels, angles in degrees, rounded.
pub fn key(v: &View, side: u32, range: f32, level: u64) -> Vec<i32> {
    let k = side as f32 / 2.0 / range.max(1.0);
    // The layout moves under the player: their position to a pixel, the
    // camera's turn to a fifth of a degree, the floor they are on.
    let cam = v.fwd[0].atan2(v.fwd[1]).to_degrees();
    let mut out = vec![
        side as i32,
        range as i32,
        (v.map_angle(v.facing).to_degrees()) as i32,
        (v.player[0] * k) as i32,
        (v.player[2] * k) as i32,
        (cam * 5.0) as i32,
        (v.player[1] / RECUT) as i32,
        level as i32,
        (level >> 32) as i32,
    ];
    for g in &v.guards {
        let (x, y) = v.to_map(g.pos);
        out.extend([(x * k) as i32, (y * k) as i32, v.map_angle(g.look).to_degrees() as i32, g.awareness as i32, (g.sight * k) as i32, (g.half.to_degrees()) as i32]);
    }
    out
}

/// Reads a `describe()` log line block back into a view (headless shots).
#[cfg(test)]
pub fn parse_log(text: &str) -> Option<View> {
    let num = |s: &str| -> Vec<f32> {
        s.split(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.'))
            .filter(|t| !t.is_empty() && *t != "-" && *t != ".")
            .filter_map(|t| t.parse().ok())
            .collect()
    };
    let mut lines = text.lines().filter(|l| l.contains("player (") || l.contains("guard at"));
    let first = lines.next()?;
    let p = num(&first[first.find("player (")?..]);
    // player x y z, facing, fwd x z, right x z
    let mut v = View { player: [p[0], p[1], p[2]], facing: p[3].to_radians(), fwd: [p[4], p[5]], right: [p[6], p[7]], guards: vec![], blockers: vec![], hidden: false };
    for l in lines {
        let n = num(&l[l.find("guard at")?..]);
        let aw = if l.contains("Alert") {
            Awareness::Alert
        } else if l.contains("Suspicious") {
            Awareness::Suspicious
        } else {
            Awareness::Calm
        };
        v.guards.push(Guard {
            pos: [n[0], n[1]],
            y: v.player[1],
            look: n[4].to_radians(),
            sight: n[5],
            half: n[6].to_radians(),
            hearing: n[7],
            awareness: aw,
            stealth: l.contains("stealth"),
            down: l.contains(" down"),
            eye: v.player[1] + 160.0,
            pitch: -1.0,
            walls: true,
            aim: v.player[1] + 88.0,
        });
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> View {
        let g = |x: f32, z: f32, look: f32, a| Guard {
            pos: [x, z],
            y: 0.0,
            look: look.to_radians(),
            sight: 1200.0,
            half: 30f32.to_radians(),
            hearing: 400.0,
            awareness: a,
            stealth: true,
            down: false,
            eye: 160.0,
            pitch: -1.0,
            walls: true,
            aim: 88.0,
        };
        View {
            player: [0.0, 0.0, 0.0],
            facing: 0.0,
            fwd: [0.0, 1.0],
            right: [1.0, 0.0],
            guards: vec![
                g(800.0, 900.0, 200.0, Awareness::Calm),
                g(-1200.0, 200.0, 90.0, Awareness::Suspicious),
                g(300.0, -700.0, 0.0, Awareness::Alert),
                g(5000.0, 0.0, 0.0, Awareness::Alert),
            ],
            blockers: vec![],
            hidden: false,
        }
    }

    #[test]
    fn modes_round_trip() {
        for m in Mode::ALL {
            assert_eq!(Mode::parse(m.as_str()), Some(m));
        }
        assert_eq!(Mode::parse("x"), None);
    }

    #[test]
    fn map_sits_top_right_inside_the_picture() {
        let r = [0.0, 0.0, 1920.0, 1080.0];
        for size in 0..3 {
            let (side, x, y) = layout(r, size);
            assert!(x as f32 + side as f32 <= r[2] && x as f32 > r[2] / 2.0);
            assert!(y as f32 + side as f32 <= r[3] / 2.0);
        }
    }

    #[test]
    fn pie_matches_the_sight_test() {
        let g = view().guards[0];
        // Painted area and the game's test agree away from the edges.
        let v = View { guards: vec![g], ..view() };
        let k = 0.1;
        for (x, z) in [(800.0, 1500.0), (1500.0, 900.0), (800.0, 300.0), (600.0, 400.0), (700.0, 800.0)] {
            let (mx, my) = v.to_map([x, z]);
            let (gx, gy) = v.to_map(g.pos);
            let d = seen(&g, (mx - gx) * k, -(my - gy) * k, v.map_angle(g.look), k);
            if d.abs() > 1.0 {
                assert_eq!(d < 0.0, sor_machine::minimap::sees(&g, [x, z]), "at ({x}, {z}) d {d}");
            }
        }
    }

    #[test]
    fn paints() {
        let c = paint(300, &view(), 2500.0, true, None);
        assert_eq!((c.w, c.h), (300, 300));
    }

    /// `SOR_MENU_SHOTS=dir [SOR_MINIMAP_LOG_FILE=log] cargo test -p reforged minimap_shot -- --ignored`
    #[test]
    #[ignore]
    fn minimap_shot() {
        let Some(dir) = std::env::var_os("SOR_MENU_SHOTS") else { return };
        let v = match std::env::var("SOR_MINIMAP_LOG_FILE") {
            Ok(f) => parse_log(&std::fs::read_to_string(f).unwrap()).expect("log"),
            Err(_) => view(),
        };
        for (name, range) in RANGES {
            let c = paint(300, &v, range, std::env::var_os("SOR_MINIMAP_ALL").is_none(), None);
            let f = std::fs::File::create(std::path::Path::new(&dir).join(format!("minimap-{name}.png"))).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(f), c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&c.bytes()).unwrap();
        }
    }

    /// Segment p-q crosses triangle t (Moller-Trumbore).
    fn crosses(p: [f32; 3], q: [f32; 3], t: &Tri) -> bool {
        let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let d = sub(q, p);
        let (e1, e2) = (sub(t.v[1], t.v[0]), sub(t.v[2], t.v[0]));
        let h = cross(d, e2);
        let a = dot(e1, h);
        if a.abs() < 1e-9 {
            return false;
        }
        let f = 1.0 / a;
        let s = sub(p, t.v[0]);
        let u = f * dot(s, h);
        if !(0.0..=1.0).contains(&u) {
            return false;
        }
        let qq = cross(s, e1);
        let v = f * dot(d, qq);
        if v < 0.0 || u + v > 1.0 {
            return false;
        }
        let tt = f * dot(e2, qq);
        (0.0..=1.0).contains(&tt)
    }

    /// The fans against a brute-force 3D test of the game's rules on a
    /// grid of points round each guard: `SOR_MINIMAP_RAM=a.bin,b.bin
    /// cargo test -p reforged minimap_fan_matches -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn minimap_fan_matches_3d() {
        let Ok(rams) = std::env::var("SOR_MINIMAP_RAM") else { return };
        for path in rams.split(',') {
            let ram = std::fs::read(path).unwrap();
            let v = sor_machine::minimap::read_ram(&ram).expect("view");
            let sight = sor_machine::minimap::sight_walls(&ram);
            let py = v.player[1];
            let (mut agree, mut differ, mut edge) = (0, 0, 0);
            for g in v.guards.iter().filter(|g| g.sight > 0.0) {
                let span = g.half.max(NEAR_HALF).min(std::f32::consts::PI);
                let f = fan(g, span, py, &sight.iter().collect::<Vec<_>>());
                let eye = [g.pos[0], g.eye, g.pos[1]];
                let n = 120;
                for i in 0..n {
                    for j in 0..n {
                        let x = g.pos[0] + (i as f32 / n as f32 * 2.0 - 1.0) * g.sight;
                        let z = g.pos[1] + (j as f32 / n as f32 * 2.0 - 1.0) * g.sight;
                        let (dx, dz) = (x - g.pos[0], z - g.pos[1]);
                        let d = dx.hypot(dz);
                        if d < 1.0 {
                            continue;
                        }
                        let a = dx.atan2(dz);
                        let rel = (a - g.look + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                        let d3 = (d * d + (g.eye - py).powi(2)).sqrt();
                        let ang = if d3 < NEAR_RAD { NEAR_HALF } else { g.half };
                        let pitch_ok = g.pitch < 0.0 || (py - g.y).abs().atan2(d) < g.pitch;
                        let blocked = sight.iter().any(|t| crosses(eye, [x, g.aim, z], t));
                        let exact = rel.abs() < ang && d3 < g.sight && pitch_ok && !blocked;
                        if rel.abs() > span {
                            continue;
                        }
                        let e = f.edge(a, d);
                        let ours = e < 0.0 && rel.abs() < ang && d3 < g.sight;
                        // Points within a ray step of an edge may go either way.
                        let step = d * f.da;
                        // Or beside a shadow's side edge: the next ray over
                        // says otherwise.
                        let side = (f.edge(a - f.da, d) < 0.0) != (e < 0.0) || (f.edge(a + f.da, d) < 0.0) != (e < 0.0);
                        if e.abs() < 4.0 || side || (rel.abs() - ang).abs() * d < 4.0 + step {
                            edge += 1;
                        } else if ours == exact {
                            agree += 1;
                        } else {
                            differ += 1;
                            // Slivers narrower than a ray (between two
                            // pillars, past a corner) are the rest.
                        }
                    }
                }
            }
            println!("{path}: {agree} agree, {differ} differ, {edge} on an edge");
            assert!(differ * 100 <= agree, "{differ} of {agree} points differ");
        }
    }

    /// A map from a RAM dump (`sor-boot --dump-ram`), with the level plan:
    /// `SOR_MENU_SHOTS=dir SOR_MINIMAP_RAM=a.bin[,b.bin] [SOR_MINIMAP_SIDE=605]
    /// cargo test --release -p reforged minimap_ram_shot -- --ignored --nocapture`
    /// writes `minimap-<dump>-<zoom>.png` and prints paint times.
    #[test]
    #[ignore]
    fn minimap_ram_shot() {
        let (Some(dir), Ok(rams)) = (std::env::var_os("SOR_MENU_SHOTS"), std::env::var("SOR_MINIMAP_RAM")) else { return };
        let side: u32 = std::env::var("SOR_MINIMAP_SIDE").ok().and_then(|v| v.parse().ok()).unwrap_or(300);
        for path in rams.split(',') {
            let ram = std::fs::read(path).unwrap();
            let v = sor_machine::minimap::read_ram(&ram).expect("view");
            let t0 = std::time::Instant::now();
            let tris = sor_machine::minimap::level(&ram);
            let sight = sor_machine::minimap::sight_walls(&ram);
            let key = sor_machine::minimap::level_key(&ram);
            let t1 = std::time::Instant::now();
            let plan = Plan::bake(&tris, &sight, key, v.player[1]);
            let t2 = std::time::Instant::now();
            print!("{}", sor_machine::minimap::describe(&v));
            let stem = std::path::Path::new(path).file_stem().unwrap().to_string_lossy().to_string();
            std::fs::write(std::path::Path::new(&dir).join(format!("minimap-{stem}.txt")), sor_machine::minimap::describe(&v)).unwrap();
            println!("{path}: {} triangles, read {:?}, bake {:?} ({}x{} cells)", tris.len(), t1 - t0, t2 - t1, plan.w, plan.h);
            let name = std::path::Path::new(path).file_stem().unwrap().to_string_lossy().to_string();
            for (zoom, range) in RANGES {
                let t = std::time::Instant::now();
                let c = paint(side, &v, range, true, Some(&plan));
                let cold = t.elapsed();
                // Again, as the next frame would (guards' fans kept).
                let t = std::time::Instant::now();
                let n = 5;
                for _ in 0..n {
                    std::hint::black_box(paint(side, &v, range, true, Some(&plan)));
                }
                println!("  {zoom}: paint {side} px {cold:?} first, {:?} after", t.elapsed() / n);
                let f = std::fs::File::create(std::path::Path::new(&dir).join(format!("minimap-{name}-{zoom}.png"))).unwrap();
                let mut e = png::Encoder::new(std::io::BufWriter::new(f), c.w, c.h);
                e.set_color(png::ColorType::Rgba);
                e.set_depth(png::BitDepth::Eight);
                e.write_header().unwrap().write_image_data(&c.bytes()).unwrap();
            }
        }
    }
}
