//! The level as it is drawn, for the PC orbit camera. The game's own check
//! (`obstruct_check`) knows simpler shapes than the ones on screen: thin
//! posts, mouldings and roof corners are not in it, and a camera inside one
//! shows its dark inside or a wedge across the picture. The camera asks here
//! for the last stretch before the place it wants to stand.
//!
//! Host side only: the meshes are the ones sent to the renderer. Copies of
//! the game that must stay in step (online) do not ask.

use std::collections::HashMap;

use sor_native::items::{MeshKey, StageMesh, StageSet};

/// How near drawn surfaces may come to the camera, and how far before the
/// place it wants to stand they are looked for (world units, about a
/// centimetre each). Further ones stay between the camera and the player,
/// as a post in front of the picture does in any game.
const GAP: f32 = 25.0;
const LAST: f32 = 60.0;

struct Part {
    tris: Vec<[[f32; 3]; 3]>,
    lo: [f32; 3],
    hi: [f32; 3],
    /// The area it was last drawn in as a fixed part of the level; `None`:
    /// not yet (a moving part's vertices are not places in the world).
    area: Option<u16>,
}

#[derive(Default)]
pub struct CameraWalls {
    parts: HashMap<MeshKey, Part>,
}

impl CameraWalls {
    /// A level mesh the renderer gets.
    pub fn note_mesh(&mut self, key: MeshKey, mesh: &StageMesh) {
        let v = &mesh.vertices;
        let mut p = Part { tris: Vec::new(), lo: [f32::MAX; 3], hi: [f32::MIN; 3], area: None };
        for i in 2..v.len() {
            // The strip's rule (`StageMesh`).
            if v[i].rgbf[3] & 2 != 0 {
                continue;
            }
            let t = [v[i - 2].pos, v[i - 1].pos, v[i].pos];
            if t[0] == t[1] || t[1] == t[2] || t[0] == t[2] || t.iter().flatten().any(|x| !x.is_finite()) {
                continue;
            }
            for c in &t {
                for k in 0..3 {
                    p.lo[k] = p.lo[k].min(c[k]);
                    p.hi[k] = p.hi[k].max(c[k]);
                }
            }
            p.tris.push(t);
        }
        // Read again after the memory it stood in was loaded anew.
        self.parts.retain(|k, _| k.addr != key.addr);
        self.parts.insert(key, p);
    }

    /// A level model the game drew in `area` (in the picture or for the
    /// rays alone).
    pub fn note_drawn(&mut self, set: &StageSet, area: u16) {
        // A mirrored or moving part.
        if set.instance & 0xc000_0000 != 0 {
            return;
        }
        for d in &set.draws {
            if let Some(p) = self.parts.get_mut(&d.mesh) {
                p.area = Some(area);
            }
        }
    }

    /// Whether someone at `feet` in `area` stands under a roof or ceiling of
    /// the level as drawn; `None` before any of it was drawn.
    pub fn roofed(&self, area: u16, feet: [f32; 3]) -> Option<bool> {
        let mut here = self.parts.values().filter(|p| p.area == Some(area)).peekable();
        here.peek()?;
        let over = |p: &&Part| [0, 2].iter().all(|&k| p.lo[k] <= feet[k] + AROUND && p.hi[k] >= feet[k] - AROUND) && p.hi[1] > feet[1];
        Some(under(feet, here.filter(over).flat_map(|p| &p.tris)))
    }

    /// How far from `from` along the unit direction `dir` a camera may
    /// stand that wants to be `reach` away; `side` is its half width to
    /// either side. Never nearer than `least`.
    pub fn reach(&self, area: u16, from: [f32; 3], dir: [f32; 3], side: [f32; 3], reach: f32, least: f32) -> f32 {
        let at = |r: f32| -> [f32; 3] { std::array::from_fn(|k| from[k] + dir[k] * r) };
        let (a, b) = (at((reach - LAST).max(0.0)), at(reach + GAP));
        // A pull shortens the stretch towards `from`: the box holds a few.
        let (lo, hi): ([f32; 3], [f32; 3]) = (std::array::from_fn(|k| a[k].min(b[k]) - 3.0 * LAST), std::array::from_fn(|k| a[k].max(b[k]) + 3.0 * LAST));
        let near: Vec<&[[f32; 3]; 3]> = (self.parts.values())
            .filter(|p| p.area == Some(area) && (0..3).all(|k| p.lo[k] <= hi[k] && p.hi[k] >= lo[k]))
            .flat_map(|p| &p.tris)
            .filter(|t| (0..3).all(|k| t.iter().any(|c| c[k] <= hi[k]) && t.iter().any(|c| c[k] >= lo[k])))
            .collect();
        let mut r = reach;
        // In front of what it touches there may be more.
        for _ in 0..4 {
            let first = [0.0f32, -1.0, 1.0]
                .iter()
                .flat_map(|&s| {
                    let o: [f32; 3] = std::array::from_fn(|k| from[k] + side[k] * s);
                    near.iter().filter_map(move |t| hit(o, dir, t))
                })
                .filter(|&h| h > (r - LAST).max(least) && h < r + GAP)
                .fold(f32::INFINITY, f32::min);
            if !first.is_finite() {
                break;
            }
            r = (first - GAP).max(least);
        }
        r
    }
}

/// Higher than this above the player counts as open sky (the sky itself can
/// be a part of the level).
const ROOF: f32 = 2500.0;
/// How far around the player a roof is looked for.
const AROUND: f32 = 80.0;

/// Whether someone at `feet` stands under a roof or ceiling: most of nine
/// lines straight up, a step apart, meet one of `tris`.
fn under<'a>(feet: [f32; 3], tris: impl Iterator<Item = &'a [[f32; 3]; 3]>) -> bool {
    let from = |i: usize| [feet[0] + (i % 3) as f32 * AROUND - AROUND, feet[1] + 150.0, feet[2] + (i / 3) as f32 * AROUND - AROUND];
    let mut met = [false; 9];
    for t in tris {
        let out = |k: usize, lo: f32, hi: f32| t.iter().all(|c| c[k] < lo) || t.iter().all(|c| c[k] > hi);
        if out(0, feet[0] - AROUND, feet[0] + AROUND) || out(2, feet[2] - AROUND, feet[2] + AROUND) || out(1, feet[1], feet[1] + ROOF) {
            continue;
        }
        for (i, m) in met.iter_mut().enumerate() {
            *m = *m || hit(from(i), [0.0, 1.0, 0.0], t).is_some_and(|h| h < ROOF);
        }
    }
    met.iter().filter(|m| **m).count() > 4
}

/// Where the ray meets the triangle, from either side.
fn hit(o: [f32; 3], d: [f32; 3], t: &[[f32; 3]; 3]) -> Option<f32> {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-6 {
        return None;
    }
    let s = sub(o, t[0]);
    let u = dot(s, p) / det;
    let q = cross(s, e1);
    let v = dot(d, q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0).then(|| dot(e2, q) / det).filter(|x| *x > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sor_native::items::StageVertex;

    /// An upright post from (x0, z0) to (x1, z1), four sides.
    fn post(x0: f32, z0: f32, x1: f32, z1: f32) -> StageMesh {
        let mut vertices = Vec::new();
        for (x, z) in [(x0, z0), (x1, z0), (x1, z1), (x0, z1), (x0, z0)] {
            for y in [0.0, 500.0] {
                let f = if vertices.len() < 2 { 2 } else { 0 };
                vertices.push(StageVertex { pos: [x, y, z], uv: [0; 2], rgbf: [0, 0, 0, f] });
            }
        }
        StageMesh { groups: vec![vertices.len() as u32], vertices }
    }

    fn walls(m: &StageMesh) -> CameraWalls {
        let key = MeshKey { addr: 1, generation: 0 };
        let mut w = CameraWalls::default();
        w.note_mesh(key, m);
        w.parts.get_mut(&key).unwrap().area = Some(0xa0);
        w
    }

    #[test]
    fn a_ceiling_is_a_roof_and_the_sky_is_not() {
        let slab = |y: f32| [[[-500.0, y, -500.0], [500.0, y, -500.0], [-500.0, y, 500.0]], [[500.0, y, -500.0], [500.0, y, 500.0], [-500.0, y, 500.0]]];
        let feet = [10.0, 0.0, 10.0];
        assert!(under(feet, slab(300.0).iter()));
        // The floor, and a sky dome far above.
        assert!(!under(feet, slab(0.0).iter()));
        assert!(!under(feet, slab(20_000.0).iter()));
        // Beside the roof's edge.
        assert!(!under([560.0, 0.0, 0.0], slab(300.0).iter()));
        assert_eq!(CameraWalls::default().roofed(1, feet), None);
    }

    #[test]
    fn stays_out_of_a_thin_post() {
        let w = walls(&post(-15.0, 385.0, 15.0, 415.0));
        let ask = |r: f32| w.reach(0xa0, [0.0, 150.0, 0.0], [0.0, 0.0, 1.0], [18.0, 0.0, 0.0], r, 40.0);
        // Inside it, just in front of it, just behind it.
        for r in [370.0, 400.0, 430.0] {
            assert!((ask(r) - 360.0).abs() < 0.01, "{r}: {}", ask(r));
        }
        // Well short of it, and well past it: left alone.
        assert_eq!(ask(300.0), 300.0);
        assert_eq!(ask(600.0), 600.0);
        // Another area's.
        assert_eq!(w.reach(0x30, [0.0, 150.0, 0.0], [0.0, 0.0, 1.0], [18.0, 0.0, 0.0], 400.0, 40.0), 400.0);
    }

    #[test]
    fn a_post_beside_the_middle_counts_and_least_holds() {
        let w = walls(&post(10.0, 385.0, 40.0, 415.0));
        assert!((w.reach(0xa0, [0.0, 150.0, 0.0], [0.0, 0.0, 1.0], [18.0, 0.0, 0.0], 400.0, 40.0) - 360.0).abs() < 0.01);
        let w = walls(&post(-15.0, 55.0, 15.0, 85.0));
        assert_eq!(w.reach(0xa0, [0.0, 150.0, 0.0], [0.0, 0.0, 1.0], [18.0, 0.0, 0.0], 70.0, 40.0), 40.0);
    }
}
