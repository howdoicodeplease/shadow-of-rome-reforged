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
    /// Each guard's ray fan from the last paint, by where it stands and
    /// looks: a guard that keeps still is not marched again every frame.
    fans: std::sync::Mutex<std::collections::HashMap<[i32; 5], std::sync::Arc<Vec<f32>>>>,
}

/// Floors count as "this floor" from this far below to this far above the
/// player's feet; walls are cut at this height above them (waist, about
/// where the game's sight test runs from a guard's neck to a target).
const FLOOR_BELOW: f32 = 160.0;
const FLOOR_ABOVE: f32 = 120.0;
const WALL_CUT: f32 = 90.0;
/// Re-cut the plan once the player is this far up or down from its cut.
pub const RECUT: f32 = 110.0;
/// Guards further up or down than this are on another floor: a dim dot,
/// no cone.
const OTHER_FLOOR: f32 = 250.0;

impl Plan {
    pub fn bake(tris: &[sor_machine::minimap::Tri], key: u64, y: f32) -> Plan {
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
            return Plan { key, y, x0: 0.0, z0: 0.0, s: 1.0, w: 0, h: 0, floor: vec![], wall: vec![], wall_mips: vec![], fans: Default::default() };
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
        Plan { key, y, x0, z0, s, w, h, floor, wall, wall_mips, fans: Default::default() }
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


    /// Whether a wall stands in the cell at world (x, z).
    #[inline]
    fn blocked(&self, x: f32, z: f32) -> bool {
        let (fx, fz) = ((x - self.x0) / self.s, (z - self.z0) / self.s);
        if fx < 0.0 || fz < 0.0 {
            return false;
        }
        let (ix, iz) = (fx as usize, fz as usize);
        ix < self.w && iz < self.h && self.wall[iz * self.w + ix] > 100
    }

    /// How far a guard at `p` sees along each of `n` rays from
    /// `a0` (radians, game convention) in steps of `da`, up to `reach`:
    /// the first wall on the plan stops a ray.
    /// [`Plan::rays`] for a guard's whole view (`RAYS` rays over `span`
    /// either side of `look`), kept for the next paint.
    fn fan(&self, p: [f32; 2], look: f32, span: f32, reach: f32) -> std::sync::Arc<Vec<f32>> {
        let id = [p[0].round() as i32, p[1].round() as i32, (look * 2000.0).round() as i32, (span * 2000.0).round() as i32, reach.round() as i32];
        let mut fans = self.fans.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(f) = fans.get(&id) {
            return f.clone();
        }
        let f = std::sync::Arc::new(self.rays(p, look - span, 2.0 * span / (RAYS - 1) as f32, RAYS, reach));
        // Old fans of guards that moved on: dropped now and then.
        if fans.len() > 256 {
            fans.clear();
        }
        fans.insert(id, f.clone());
        f
    }

    fn rays(&self, p: [f32; 2], a0: f32, da: f32, n: usize, reach: f32) -> Vec<f32> {
        let step = self.s * 0.5;
        (0..n)
            .map(|i| {
                let (sx, cz) = (a0 + da * i as f32).sin_cos();
                // Start a little out so a guard against a wall still sees
                // along it.
                let mut d = step * 2.0;
                while d < reach {
                    if self.blocked(p[0] + sx * d, p[1] + cz * d) {
                        return d;
                    }
                    d += step;
                }
                reach
            })
            .collect()
    }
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
    level: usize,
    guard: Guard,
    /// Ray limits in map pixels from `-span` to `span` about the look.
    rays: Vec<f32>,
    span: f32,
}

const RAYS: usize = 240;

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
    for g in &v.guards {
        let reach = g.sight * k;
        let (mx, my) = v.to_map(g.pos);
        let (gx, gy) = (cx + mx * k, cy - my * k);
        if reach <= 0.0 || (stealth_only && !g.stealth) || (g.y - py).abs() > OTHER_FLOOR || len((gx - cx), gy - cy) - reach > rim {
            continue;
        }
        let span = g.half.max(NEAR_HALF).min(std::f32::consts::PI);
        let rays = match plan {
            Some(p) if p.w > 1 => p.fan(g.pos, g.look, span, g.sight).iter().map(|d| d * k).collect(),
            _ => vec![reach; RAYS],
        };
        let phi = v.map_angle(g.look);
        cones.push(Cone { gx, gy, phi, sin: phi.sin(), cos: phi.cos(), reach, level: g.awareness as usize, guard: *g, rays, span });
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
        let near_r = NEAR_RAD.min(q.guard.sight) * k;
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
                    // Walls: past the ray's limit is hidden.
                    let a = side.atan2(fwd);
                    let f = ((a + q.span) / (2.0 * q.span) * (RAYS - 1) as f32).clamp(0.0, (RAYS - 1) as f32);
                    let n = (f as usize).min(RAYS - 2);
                    let lim = q.rays[n] + (q.rays[n + 1] - q.rays[n]) * (f - n as f32);
                    d = d.max(len(side, fwd) - lim);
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
pub type Level = std::sync::Arc<(u64, Vec<sor_machine::minimap::Tri>)>;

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
                            plan = Some(Plan::bake(&l.1, l.0, y));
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
    let mut v = View { player: [p[0], p[1], p[2]], facing: p[3].to_radians(), fwd: [p[4], p[5]], right: [p[6], p[7]], guards: vec![] };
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
            let key = sor_machine::minimap::level_key(&ram);
            let t1 = std::time::Instant::now();
            let plan = Plan::bake(&tris, key, v.player[1]);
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
