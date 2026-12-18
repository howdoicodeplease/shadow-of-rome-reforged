//! Automatic detailed models: every group mesh of a character model,
//! subdivided and rounded (Phong tessellation) on the game's own skeleton,
//! textures and UVs, as `sor_native::hdmesh` files. A first pass that
//! needs no artist: silhouettes lose their PS2 facets (shoulders, heads,
//! armour), everything still animates the way the game moves it. Remakes
//! made by hand in Blender go through [`crate::hdmesh`] instead.
//!
//! Positions are in the model's bind space (both joint matrices act on
//! the same position). Only triangles whose three corners have the same
//! skin (joints and weights) are subdivided: there every new point moves
//! exactly like the corners, in every pose. A triangle across a joint
//! (corners on different joints or weights) is kept as the game made it,
//! because a point between two differently skinned corners cannot follow
//! the straight line between them once the joint bends (it would shrink
//! away: cracks at elbows, skirts torn open).
//!
//! The rounding (Phong tessellation) is written per edge. An edge bulges
//! only when every triangle using it (in any group of the model) is
//! subdivided and sees the same smoothed normals at its ends; open borders,
//! creases and edges next to kept triangles stay straight, so the pieces on
//! either side still meet.

use std::collections::HashMap;

use sor_native::hdmesh;
use sor_native::items::{ModelMesh, ModelVertex};

use crate::hdmesh::groups;

/// How much to subdivide and round.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// Each triangle becomes 4^levels (1-3).
    pub levels: u32,
    /// Phong tessellation shape factor (0 = flat, 0.75 = usual).
    pub roundness: f32,
}

impl Default for Options {
    fn default() -> Self {
        Options { levels: 2, roundness: 0.6 }
    }
}

/// h bit 11: the vertex does not close a triangle; bit 10: winding.
const NO_KICK: u32 = 0x800;
const WINDING: u32 = 0x400;
/// Vertices per batch (one GS kick on the PS2; multiple of 3).
const BATCH: u32 = 24;

fn key(p: [f32; 3]) -> [u32; 3] {
    // -0.0 and 0.0 are one position.
    p.map(|x| (x + 0.0).to_bits())
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn normalize(a: [f32; 3]) -> [f32; 3] {
    let l = dot(a, a).sqrt();
    if l > 1e-12 {
        scale(a, 1.0 / l)
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// Triangles of a group mesh as the native backends draw it
/// (`sor_native::reference::strip_indices`): vertex i closes (i-2, i-1, i)
/// unless it is flagged no-kick. The strip runs on across batches (VU1
/// keeps the last two vertices), so a batch's first vertices can close
/// triangles with the previous batch's last ones.
pub fn triangles(m: &ModelMesh) -> Vec<[usize; 3]> {
    (2..m.vertices.len()).filter(|&i| m.vertices[i].h & NO_KICK == 0).map(|i| [i - 2, i - 1, i]).collect()
}

/// A corner's skin as the game encodes it, for comparing corners.
fn skin_key(v: &ModelVertex) -> (u32, u32, u32) {
    if v.mat_b == 0 {
        (v.mat_a, 0, 0)
    } else {
        (v.mat_a, v.mat_b, v.h & 0x3ff)
    }
}

/// Whether a triangle is subdivided: all corners skinned alike.
fn uniform(c: &[ModelVertex; 3]) -> bool {
    let k = skin_key(&c[0]);
    skin_key(&c[1]) == k && skin_key(&c[2]) == k
}

fn degenerate(c: &[ModelVertex; 3]) -> bool {
    let e1 = sub(c[1].pos, c[0].pos);
    let e2 = sub(c[2].pos, c[0].pos);
    let a = cross(e1, e2);
    let d = dot(a, a);
    d <= 1e-12 * dot(e1, e1) * dot(e2, e2) || d == 0.0
}

/// Smoothed normals of a whole model: per position, the corner normals
/// are grouped by direction (front and back of a thin sheet, or the two
/// sides of a crease, stay apart) and each group is averaged.
struct Smooth {
    clusters: HashMap<[u32; 3], Vec<[f32; 3]>>,
}

impl Smooth {
    const SAME: f32 = 0.5;

    fn new(meshes: &[&ModelMesh]) -> Smooth {
        let mut sums: HashMap<[u32; 3], Vec<([f32; 3], [f32; 3])>> = HashMap::new();
        for m in meshes {
            for t in triangles(m) {
                for &i in &t {
                    let v = &m.vertices[i];
                    let n = normalize(v.normal);
                    let list = sums.entry(key(v.pos)).or_default();
                    match list.iter_mut().find(|(first, _)| dot(*first, n) > Self::SAME) {
                        Some(e) => e.1 = add(e.1, n),
                        None => list.push((n, n)),
                    }
                }
            }
        }
        let clusters = sums.into_iter().map(|(k, l)| (k, l.into_iter().map(|(_, s)| normalize(s)).collect())).collect();
        Smooth { clusters }
    }

    /// (cluster index, smoothed normal) of a corner.
    fn of(&self, v: &ModelVertex) -> (usize, [f32; 3]) {
        let n = normalize(v.normal);
        if let Some(l) = self.clusters.get(&key(v.pos)) {
            // The cluster this normal was put in (its seed is within SAME;
            // the closest mean is the same one in practice).
            let mut best = (0usize, f32::MIN);
            for (i, c) in l.iter().enumerate() {
                let d = dot(*c, n);
                if d > best.1 {
                    best = (i, d);
                }
            }
            if best.1 > f32::MIN {
                return (best.0, l[best.0]);
            }
        }
        (usize::MAX, n)
    }
}

/// An edge: its two ends as (position, normal cluster), in key order, so
/// the front and back of a thin sheet are different edges.
type EdgeKey = (([u32; 3], usize), ([u32; 3], usize));

fn edge_key(smooth: &Smooth, a: &ModelVertex, b: &ModelVertex) -> (EdgeKey, bool) {
    let ea = (key(a.pos), smooth.of(a).0);
    let eb = (key(b.pos), smooth.of(b).0);
    if ea <= eb {
        ((ea, eb), false)
    } else {
        ((eb, ea), true)
    }
}

/// Edges that may bulge: used by at least two triangles (in any group),
/// all of them subdivided. Open borders, creases (the sides' normals fall
/// in different clusters) and edges next to kept triangles stay straight.
fn round_edges(meshes: &[&ModelMesh], smooth: &Smooth) -> HashMap<EdgeKey, bool> {
    let mut acc: HashMap<EdgeKey, (u32, bool)> = HashMap::new();
    for m in meshes {
        for t in triangles(m) {
            let c = t.map(|i| m.vertices[i]);
            if degenerate(&c) {
                continue;
            }
            let ok = uniform(&c);
            for e in 0..3 {
                let (k, _) = edge_key(smooth, &c[e], &c[(e + 1) % 3]);
                let entry = acc.entry(k).or_insert((0, true));
                entry.0 += 1;
                entry.1 &= ok;
            }
        }
    }
    acc.into_iter().map(|(k, (users, ok))| (k, ok && users >= 2)).collect()
}

/// One group mesh, subdivided and rounded where that is safe.
fn refine(m: &ModelMesh, smooth: &Smooth, round: &HashMap<EdgeKey, bool>, opt: Options) -> Option<ModelMesh> {
    let n = 1usize << opt.levels.clamp(1, 3);
    let mut out = ModelMesh::default();
    let mut tris = 0usize;
    let mut subdivided = 0usize;
    for t in triangles(m) {
        let c = t.map(|i| m.vertices[i]);
        if degenerate(&c) {
            continue;
        }
        let mut emit = |tri: [ModelVertex; 3]| {
            out.vertices.push(ModelVertex { h: tri[0].h | NO_KICK, ..tri[0] });
            out.vertices.push(ModelVertex { h: tri[1].h | NO_KICK, ..tri[1] });
            out.vertices.push(ModelVertex { h: tri[2].h & !NO_KICK, ..tri[2] });
            tris += 1;
        };
        if !uniform(&c) {
            // Across a joint: as the game made it.
            emit(c);
            continue;
        }
        subdivided += 1;
        let sn = c.map(|v| smooth.of(&v).1);
        let wind = c[2].h & WINDING;
        // Skin bits shared by all corners (weights without flags).
        let skin = c[0].h & 0x3ff;
        // Per edge (k, k+1): the bulge direction term, computed with the
        // ends in key order so both triangles of an edge get the same
        // numbers, or None when the edge stays straight.
        let bulge: [Option<[f32; 3]>; 3] = std::array::from_fn(|e| {
            let (i, j) = (e, (e + 1) % 3);
            let (k, flip) = edge_key(smooth, &c[i], &c[j]);
            if !round.get(&k).copied().unwrap_or(false) {
                return None;
            }
            let (a, b) = if flip { (j, i) } else { (i, j) };
            let (pa, pb, na, nb) = (c[a].pos, c[b].pos, sn[a], sn[b]);
            // pi_a(pb) + pi_b(pa) - pa - pb.
            let d = sub(pb, pa);
            Some(add(scale(na, -dot(d, na)), scale(nb, dot(d, nb))))
        });
        let point = |i: usize, j: usize| -> ModelVertex {
            let w = [(n - i - j) as f32 / n as f32, i as f32 / n as f32, j as f32 / n as f32];
            let mut pos = (0..3).fold([0.0; 3], |p, k| add(p, scale(c[k].pos, w[k])));
            for e in 0..3 {
                if let Some(b) = bulge[e] {
                    let uv = w[e] * w[(e + 1) % 3];
                    pos = add(pos, scale(b, uv * opt.roundness));
                }
            }
            let normal = normalize((0..3).fold([0.0; 3], |p, k| add(p, scale(normalize(c[k].normal), w[k]))));
            let uv = [0, 1].map(|a| {
                let f: f32 = (0..3).map(|k| f32::from(c[k].uv[a]) * w[k]).sum();
                f.round().clamp(0.0, 65535.0) as u16
            });
            ModelVertex { pos, mat_a: c[0].mat_a, normal, mat_b: c[0].mat_b, uv, h: skin | wind }
        };
        // The grid keeps the corner order, so every small triangle winds
        // like its parent.
        for j in 0..n {
            for i in 0..n - j {
                emit([point(i, j), point(i + 1, j), point(i, j + 1)]);
                if i + j + 2 <= n {
                    emit([point(i + 1, j), point(i + 1, j + 1), point(i, j + 1)]);
                }
            }
        }
    }
    if tris == 0 || subdivided == 0 {
        return None;
    }
    let mut left = out.vertices.len() as u32;
    while left > 0 {
        let k = left.min(BATCH);
        out.batches.push(k);
        left -= k;
    }
    Some(out)
}

/// Every group mesh of a character model file (format 0), refined:
/// (hash of the game's mesh, detailed mesh). Empty for other files.
pub fn refine_model(model: &[u8], opt: Options) -> Vec<(u64, ModelMesh)> {
    let gs = groups(model);
    let meshes: Vec<&ModelMesh> = gs.iter().map(|g| &g.mesh).collect();
    let smooth = Smooth::new(&meshes);
    let round = round_edges(&meshes, &smooth);
    gs.iter().filter_map(|g| refine(&g.mesh, &smooth, &round, opt).map(|m| (hdmesh::hash(&g.mesh), m))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(p: [f32; 3], n: [f32; 3], a: u32, b: u32, h: u32) -> ModelVertex {
        ModelVertex { pos: p, mat_a: a, normal: n, mat_b: b, uv: [(p[0] * 1000.0) as u16, (p[1] * 1000.0) as u16], h }
    }

    /// Two triangles of a strip on a bent pair of quads, all on one
    /// blend of joints 1 and 2 (weights 20 + 13, not summing to 31).
    fn mesh() -> ModelMesh {
        let up = normalize([0.0, 1.0, 1.0]);
        let s = 20 | (13 << 5);
        ModelMesh {
            vertices: vec![
                v([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 4, 8, NO_KICK | s),
                v([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 4, 8, NO_KICK | s),
                v([0.0, 1.0, 0.0], up, 4, 8, s | WINDING),
                v([1.0, 1.0, 0.0], up, 4, 8, s),
            ],
            batches: vec![4],
        }
    }

    fn run(m: &ModelMesh, opt: Options) -> Option<ModelMesh> {
        let smooth = Smooth::new(&[m]);
        let round = round_edges(&[m], &smooth);
        refine(m, &smooth, &round, opt)
    }

    #[test]
    fn strips_decode_like_the_backends() {
        assert_eq!(triangles(&mesh()), vec![[0, 1, 2], [1, 2, 3]]);
        // The strip carries on into the next batch.
        let mut m = mesh();
        m.batches = vec![2, 2];
        assert_eq!(triangles(&m), vec![[0, 1, 2], [1, 2, 3]]);
    }

    #[test]
    fn refined_mesh_keeps_corners_skin_and_batches() {
        let r = run(&mesh(), Options { levels: 2, roundness: 0.6 }).unwrap();
        // 2 triangles x 16, 3 vertices each, in batches of 24.
        assert_eq!(r.vertices.len(), 2 * 16 * 3);
        assert!(r.batches.iter().all(|&b| b == 24));
        assert_eq!(triangles(&r).len(), 32);
        assert_eq!(r.vertices[0].pos, [0.0, 0.0, 0.0]);
        assert_eq!(r.vertices[2].h & WINDING, WINDING);
        // Every new vertex has the corners' skin, bit for bit.
        for x in &r.vertices {
            assert_eq!((x.mat_a, x.mat_b, x.h & 0x3ff), (4, 8, 20 | (13 << 5)));
        }
        // The shared edge (1,0,0)-(0,1,0) bulges toward the tilted normals.
        assert!(r.vertices.iter().any(|x| x.pos[2].abs() > 1e-3));
    }

    #[test]
    fn open_borders_stay_straight_and_shared_edges_closed() {
        let r = run(&mesh(), Options::default()).unwrap();
        // Border y = 0 (first triangle only): every point still on it.
        for x in &r.vertices[..48] {
            if x.pos[1].abs() < 1e-6 {
                assert!(x.pos[2].abs() < 1e-6, "border point lifted: {:?}", x.pos);
            }
        }
        // Points on the shared edge land in the same places from both sides.
        let on_edge = |p: [f32; 3]| (p[0] + p[1] - 1.0).abs() < 0.3 && p[0] > 0.01 && p[1] > 0.01;
        let first: Vec<[u32; 3]> = r.vertices[..48].iter().filter(|x| on_edge(x.pos)).map(|x| key(x.pos)).collect();
        let second: Vec<[u32; 3]> = r.vertices[48..].iter().map(|x| key(x.pos)).collect();
        let shared = first.iter().filter(|k| second.contains(k)).count();
        assert!(shared >= 3, "edge points shared: {shared}");
    }

    #[test]
    fn triangles_across_joints_are_kept() {
        let mut m = mesh();
        // Last corner rigid on another joint: the second triangle crosses
        // a joint and stays as it was; the shared edge stays straight.
        m.vertices[3] = v([1.0, 1.0, 0.0], [0.0, 0.0, 1.0], 12, 0, 31);
        let r = run(&m, Options::default()).unwrap();
        assert_eq!(r.vertices.len(), 16 * 3 + 3);
        let kept = &r.vertices[48..];
        assert_eq!(kept[2].pos, [1.0, 1.0, 0.0]);
        assert_eq!((kept[2].mat_a, kept[2].mat_b, kept[2].h & NO_KICK), (12, 0, 0));
        assert_eq!(kept[0].h & NO_KICK, NO_KICK);
        for x in &r.vertices[..48] {
            if (x.pos[0] + x.pos[1] - 1.0).abs() < 1e-5 {
                assert!(x.pos[2].abs() < 1e-6);
            }
        }
        // All triangles across joints: nothing to write.
        m.vertices[0] = v([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 16, 0, NO_KICK | 31);
        assert!(run(&m, Options::default()).is_none());
    }

    #[test]
    fn opposite_normals_are_not_averaged() {
        let mut m = mesh();
        let mut back = m.vertices.clone();
        for x in &mut back {
            x.normal = scale(x.normal, -1.0);
        }
        m.vertices.extend(back);
        m.batches = vec![4, 4];
        let s = Smooth::new(&[&m]);
        let (_, a) = s.of(&m.vertices[0]);
        let (_, b) = s.of(&m.vertices[4]);
        assert!(dot(a, [0.0, 0.0, 1.0]) > 0.99 && dot(b, [0.0, 0.0, -1.0]) > 0.99);
        // Both sheets still round their own shared edge.
        let r = run(&m, Options::default()).unwrap();
        assert!(r.vertices[..96].iter().any(|x| x.pos[2] > 1e-3));
        assert!(r.vertices[96..].iter().any(|x| x.pos[2].abs() > 1e-3));
    }
}
