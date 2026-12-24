//! Leaves people nobody sees out of the ray tracing work.
//!
//! The arena's 3D spectators and the street people are lit through the
//! prepass but are not in the rays. The game side makes them well past the
//! edges of the picture (the camera turns), and each one was skinned and
//! drawn into the prepass, on screen or not: in the arena most of 1.4
//! million triangles. A draw whose every vertex is past one edge of the
//! picture changes no pixel, so it is dropped here ([`Reach::outside`]).
//!
//! `SOR_RT_CROWD_CULL=0`: all of them, as before.

use crate::items::ModelVertex;
use crate::items::Mat4;

/// Kept this far past the edges (part of the picture's size), so someone
/// coming into the picture already has last frame's positions.
const MARGIN: f32 = 0.08;

/// `SOR_RT_CROWD_CULL`, on by default.
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RT_CROWD_CULL").map_or(true, |v| v.trim() != "0"))
}

/// Balls around the vertices each joint of a mesh moves (rest pose). A
/// vertex between two joints is in the balls of both, so where it ends up
/// is between points of the two moved balls.
#[derive(Debug, Default)]
pub struct Reach {
    /// Joint, centre, radius.
    balls: Vec<(u32, [f32; 3], f32)>,
    /// A vertex whose two weights are not a whole: no bound holds.
    loose: bool,
}

impl Reach {
    pub fn of(vertices: &[ModelVertex]) -> Reach {
        let mut boxes: std::collections::BTreeMap<u32, ([f32; 3], [f32; 3])> = Default::default();
        let mut loose = false;
        for v in vertices {
            let two = v.mat_b != 0;
            loose |= two && (v.h & 31) + ((v.h >> 5) & 31) != 31;
            for joint in std::iter::once(v.mat_a / 4).chain(two.then_some(v.mat_b / 4)) {
                let b = boxes.entry(joint).or_insert(([f32::MAX; 3], [f32::MIN; 3]));
                for k in 0..3 {
                    b.0[k] = b.0[k].min(v.pos[k]);
                    b.1[k] = b.1[k].max(v.pos[k]);
                }
            }
        }
        let balls = boxes
            .into_iter()
            .map(|(j, (lo, hi))| {
                let half: [f32; 3] = std::array::from_fn(|k| (hi[k] - lo[k]) * 0.5);
                (j, std::array::from_fn(|k| (hi[k] + lo[k]) * 0.5), (half[0] * half[0] + half[1] * half[1] + half[2] * half[2]).sqrt())
            })
            .collect();
        Reach { balls, loose }
    }

    /// Whether the mesh posed by `joints` is past one of `edges` with all of
    /// itself. Not sure is no.
    pub fn outside(&self, joints: &[Mat4], edges: &Edges) -> bool {
        if self.loose || self.balls.is_empty() {
            return false;
        }
        // Edges the whole mesh so far is past.
        let mut past = [true; 5];
        for &(j, c, r) in &self.balls {
            let Some(m) = joints.get(j as usize) else { return false };
            let p: [f32; 3] = std::array::from_fn(|k| m[0][k] * c[0] + m[1][k] * c[1] + m[2][k] * c[2] + m[3][k]);
            // No joint makes a length longer than this.
            let grow = (0..3).map(|a| m[a][0] * m[a][0] + m[a][1] * m[a][1] + m[a][2] * m[a][2]).sum::<f32>().sqrt();
            let r = r * grow;
            for (past, e) in past.iter_mut().zip(&edges.0) {
                // (Written so that not-a-number counts as inside.)
                *past = *past && e[0] * p[0] + e[1] * p[1] + e[2] * p[2] + e[3] < -r;
            }
            if past == [false; 5] {
                return false;
            }
        }
        true
    }
}

/// The picture's four sides and the eye's plane in the world, each a plane
/// of length one with the picture on its positive side.
#[derive(Debug, Clone, Copy)]
pub struct Edges([[f32; 4]; 5]);

impl Edges {
    /// `pixel_from_world`: world to `(x w, y w, depth w, w)`, columns first;
    /// `size`: the picture's pixels.
    pub fn of(pixel_from_world: &Mat4, size: [u32; 2]) -> Edges {
        let row = |r: usize| -> [f32; 4] { std::array::from_fn(|c| pixel_from_world[c][r]) };
        let (x, y, w) = (row(0), row(1), row(3));
        let (gx, gy) = (size[0] as f32 * MARGIN, size[1] as f32 * MARGIN);
        let plane = |a: &[f32; 4], ka: f32, kw: f32| -> [f32; 4] {
            let p: [f32; 4] = std::array::from_fn(|i| a[i] * ka + w[i] * kw);
            let l = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            // No plane at all: nothing is past it.
            if l > 1e-12 && l.is_finite() { p.map(|v| v / l) } else { [0.0; 4] }
        };
        Edges([
            plane(&x, 1.0, gx),
            plane(&x, -1.0, size[0] as f32 + gx),
            plane(&y, 1.0, gy),
            plane(&y, -1.0, size[1] as f32 + gy),
            plane(&w, 0.0, 1.0),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const I: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

    fn at(p: [f32; 3]) -> Mat4 {
        [I[0], I[1], I[2], [p[0], p[1], p[2], 1.0]]
    }

    /// A 100 x 100 picture looking along +z, a point at z in pixel
    /// 50 + 50 x / z.
    fn edges() -> Edges {
        Edges::of(&[[50.0, 0.0, 0.0, 0.0], [0.0, 50.0, 0.0, 0.0], [50.0, 50.0, 0.0, 1.0], [0.0, 0.0, 1.0, 0.0]], [100, 100])
    }

    fn v(pos: [f32; 3], a: u32, b: u32, wa: u32, wb: u32) -> ModelVertex {
        ModelVertex { pos, mat_a: a * 4, mat_b: b * 4, h: wa | wb << 5, ..bytemuck::Zeroable::zeroed() }
    }

    #[test]
    fn only_what_is_wholly_past_an_edge_is_outside() {
        let r = Reach::of(&[v([-1.0; 3], 0, 0, 31, 0), v([1.0; 3], 0, 0, 31, 0)]);
        let e = edges();
        for (p, out) in [
            ([0.0, 0.0, 10.0], false),
            ([10.0, 0.0, 10.0], false),
            ([30.0, 0.0, 10.0], true),
            ([-30.0, 0.0, 10.0], true),
            ([0.0, 30.0, 10.0], true),
            ([0.0, -30.0, 10.0], true),
            ([0.0, 0.0, -10.0], true),
            // Around the eye, and not a place at all.
            ([0.0, 0.0, 0.0], false),
            ([f32::NAN, 0.0, 10.0], false),
        ] {
            assert_eq!(r.outside(&[at(p)], &e), out, "{p:?}");
        }
        // Without its joint, and with weights that are not a whole: kept.
        assert!(!r.outside(&[], &e));
        assert!(!Reach::of(&[v([0.0; 3], 0, 1, 31, 31)]).outside(&[at([99.0, 0.0, 1.0]); 2], &e));
    }

    #[test]
    fn past_different_edges_is_not_outside() {
        // One joint far left, one far right: the parts between cross.
        let r = Reach::of(&[v([0.0; 3], 0, 1, 15, 16)]);
        assert!(!r.outside(&[at([-90.0, 0.0, 10.0]), at([90.0, 0.0, 10.0])], &edges()));
        assert!(r.outside(&[at([80.0, 0.0, 10.0]), at([90.0, 0.0, 10.0])], &edges()));
    }

    /// No draw with a vertex in the picture is dropped, for many poses.
    #[test]
    fn nothing_seen_is_dropped() {
        let mut s = 7u64;
        let mut rnd = |k: f32| {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((s >> 40) as f32 / (1u64 << 24) as f32 * 2.0 - 1.0) * k
        };
        let e = edges();
        let mut dropped = 0;
        for _ in 0..20000 {
            let vs: Vec<ModelVertex> = (0..6)
                .map(|i| {
                    let wa = (rnd(1.0).abs() * 31.0) as u32;
                    v([rnd(2.0), rnd(2.0), rnd(2.0)], i % 2, (i + 1) % 2, wa, 31 - wa)
                })
                .collect();
            let base = [rnd(40.0), rnd(40.0), rnd(20.0)];
            let joints: [Mat4; 2] = std::array::from_fn(|_| {
                let mut m = at(std::array::from_fn(|k| base[k] + rnd(3.0)));
                for c in m.iter_mut().take(3) {
                    for x in c.iter_mut().take(3) {
                        *x = rnd(1.2);
                    }
                }
                m
            });
            if !Reach::of(&vs).outside(&joints, &e) {
                continue;
            }
            dropped += 1;
            for v in &vs {
                // `mat_b` 0 is "one joint only", whatever the weights.
                let (wa, wb) = if v.mat_b == 0 { (1.0, 0.0) } else { ((v.h & 31) as f32 / 31.0, (v.h >> 5 & 31) as f32 / 31.0) };
                let (a, b) = (&joints[v.mat_a as usize / 4], &joints[v.mat_b as usize / 4]);
                let p: [f32; 3] = std::array::from_fn(|k| {
                    let go = |m: &Mat4| m[0][k] * v.pos[0] + m[1][k] * v.pos[1] + m[2][k] * v.pos[2] + m[3][k];
                    go(a) * wa + go(b) * wb
                });
                let seen = p[2] > 0.0 && p[0].abs() <= p[2] && p[1].abs() <= p[2];
                assert!(!seen, "{p:?}");
            }
        }
        assert!(dropped > 5000, "{dropped}");
    }
}
