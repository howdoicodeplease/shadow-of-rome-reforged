//! Automatic detailed models: every group mesh of a character model,
//! subdivided and rounded (Phong tessellation) on the game's own skeleton,
//! textures and UVs, as `sor_native::hdmesh` files. A first pass that
//! needs no artist: silhouettes lose their PS2 facets (shoulders, heads,
//! armour), everything still animates the way the game moves it. Remakes
//! made by hand in Blender go through [`crate::hdmesh`] instead.
//!
//! Positions are in the model's bind space (both joint matrices act on
//! the same position), so new vertices are interpolated there. Each new
//! vertex takes the two strongest joints of its triangle's corners. The
//! rounding pushes points toward the tangent planes of the corners
//! (Phong tessellation) using one smoothed normal per position over the
//! whole model, so edges shared by triangles, groups or parts stay closed.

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

/// A vertex's joints and weights as (VU matrix address, weight).
fn skin_of(v: &ModelVertex) -> [(u32, f32); 2] {
    if v.mat_b == 0 {
        return [(v.mat_a, 1.0), (0, 0.0)];
    }
    let wa = (v.h & 31) as f32;
    let wb = ((v.h >> 5) & 31) as f32;
    let s = wa + wb;
    if s <= 0.0 {
        return [(v.mat_a, 1.0), (0, 0.0)];
    }
    [(v.mat_a, wa / s), (v.mat_b, wb / s)]
}

/// The two strongest joints of a blend, in the game's encoding:
/// (mat_a, mat_b, weight bits). One joint: mat_b 0 (rigid on A).
fn encode_skin(mut js: Vec<(u32, f32)>) -> (u32, u32, u32) {
    js.retain(|j| j.1 > 1e-4);
    js.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let Some(&(a, wa)) = js.first() else { return (0, 0, 31) };
    let Some(&(b, wb)) = js.get(1) else { return (a, 0, 31) };
    let wa5 = ((wa / (wa + wb)) * 31.0).round().clamp(0.0, 31.0) as u32;
    if wa5 >= 31 {
        return (a, 0, 31);
    }
    let wb5 = 31 - wa5;
    // Address 0 as B would read as "rigid": put joint 0 first.
    if b == 0 {
        (b, a, wb5 | (wa5 << 5))
    } else {
        (a, b, wa5 | (wb5 << 5))
    }
}

/// Triangles of a group mesh as the native backends draw it: per batch,
/// vertex i closes (i-2, i-1, i) unless it is flagged no-kick.
pub fn triangles(m: &ModelMesh) -> Vec<[usize; 3]> {
    let mut out = Vec::new();
    let mut start = 0usize;
    for &n in &m.batches {
        let n = n as usize;
        for i in start + 2..start + n {
            if m.vertices[i].h & NO_KICK == 0 {
                out.push([i - 2, i - 1, i]);
            }
        }
        start += n;
    }
    out
}

/// Smoothed normal per position over all of a model's groups.
fn smooth_normals(meshes: &[&ModelMesh]) -> HashMap<[u32; 3], [f32; 3]> {
    let mut acc: HashMap<[u32; 3], [f32; 3]> = HashMap::new();
    for m in meshes {
        for t in triangles(m) {
            for &i in &t {
                let v = &m.vertices[i];
                let e = acc.entry(key(v.pos)).or_insert([0.0; 3]);
                *e = add(*e, normalize(v.normal));
            }
        }
    }
    for n in acc.values_mut() {
        *n = normalize(*n);
    }
    acc
}

/// One group mesh, subdivided and rounded.
fn refine(m: &ModelMesh, smooth: &HashMap<[u32; 3], [f32; 3]>, opt: Options) -> Option<ModelMesh> {
    let n = 1usize << opt.levels.clamp(1, 3);
    let mut out = ModelMesh::default();
    let mut tris = 0usize;
    for t in triangles(m) {
        let c = t.map(|i| m.vertices[i]);
        let area = cross(sub(c[1].pos, c[0].pos), sub(c[2].pos, c[0].pos));
        if dot(area, area) < 1e-12 {
            continue;
        }
        let sn = c.map(|v| smooth.get(&key(v.pos)).copied().unwrap_or_else(|| normalize(v.normal)));
        let wind = c[2].h & WINDING;
        let skins = c.map(|v| skin_of(&v));
        let point = |i: usize, j: usize| -> ModelVertex {
            let w = [(n - i - j) as f32 / n as f32, i as f32 / n as f32, j as f32 / n as f32];
            let flat = (0..3).fold([0.0; 3], |p, k| add(p, scale(c[k].pos, w[k])));
            let phong = (0..3).fold([0.0; 3], |p, k| {
                let q = sub(flat, scale(sn[k], dot(sub(flat, c[k].pos), sn[k])));
                add(p, scale(q, w[k]))
            });
            let pos = add(scale(flat, 1.0 - opt.roundness), scale(phong, opt.roundness));
            let normal = normalize((0..3).fold([0.0; 3], |p, k| add(p, scale(normalize(c[k].normal), w[k]))));
            let uv = [0, 1].map(|a| {
                let f: f32 = (0..3).map(|k| f32::from(c[k].uv[a]) * w[k]).sum();
                f.round().clamp(0.0, 65535.0) as u16
            });
            let mut js: Vec<(u32, f32)> = Vec::new();
            for k in 0..3 {
                for &(addr, wt) in &skins[k] {
                    if wt <= 0.0 {
                        continue;
                    }
                    match js.iter_mut().find(|e| e.0 == addr) {
                        Some(e) => e.1 += wt * w[k],
                        None => js.push((addr, wt * w[k])),
                    }
                }
            }
            let (mat_a, mat_b, wbits) = encode_skin(js);
            ModelVertex { pos, mat_a, normal, mat_b, uv, h: wbits | wind }
        };
        let mut emit = |tri: [ModelVertex; 3]| {
            out.vertices.push(ModelVertex { h: tri[0].h | NO_KICK, ..tri[0] });
            out.vertices.push(ModelVertex { h: tri[1].h | NO_KICK, ..tri[1] });
            out.vertices.push(ModelVertex { h: tri[2].h & !NO_KICK, ..tri[2] });
            tris += 1;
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
    if tris == 0 {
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
    let smooth = smooth_normals(&meshes);
    gs.iter().filter_map(|g| refine(&g.mesh, &smooth, opt).map(|m| (hdmesh::hash(&g.mesh), m))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(p: [f32; 3], n: [f32; 3], a: u32, b: u32, h: u32) -> ModelVertex {
        ModelVertex { pos: p, mat_a: a, normal: n, mat_b: b, uv: [(p[0] * 1000.0) as u16, (p[1] * 1000.0) as u16], h }
    }

    /// Two triangles of a strip on a bent pair of quads.
    fn mesh() -> ModelMesh {
        let up = normalize([0.0, 1.0, 1.0]);
        ModelMesh {
            vertices: vec![
                v([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 0, 0, NO_KICK | 31),
                v([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 0, 0, NO_KICK | 31),
                v([0.0, 1.0, 0.0], up, 4, 0, 31 | WINDING),
                v([1.0, 1.0, 0.0], up, 4, 8, 15 | (16 << 5)),
            ],
            batches: vec![4],
        }
    }

    #[test]
    fn strips_decode_like_the_backends() {
        assert_eq!(triangles(&mesh()), vec![[0, 1, 2], [1, 2, 3]]);
    }

    #[test]
    fn refined_mesh_keeps_corners_skin_and_batches() {
        let m = mesh();
        let smooth = smooth_normals(&[&m]);
        let r = refine(&m, &smooth, Options { levels: 2, roundness: 0.6 }).unwrap();
        // 2 triangles x 16, 3 vertices each, in batches of 24.
        assert_eq!(r.vertices.len(), 2 * 16 * 3);
        assert!(r.batches.iter().all(|&b| b == 24));
        assert_eq!(triangles(&r).len(), 32);
        // Corners stay where they were.
        assert_eq!(r.vertices[0].pos, [0.0, 0.0, 0.0]);
        // The first small triangle closes with the parent's winding bit.
        assert_eq!(r.vertices[2].h & WINDING, WINDING);
        // Every vertex has valid weights: rigid (B = 0) or A + B = 31.
        for x in &r.vertices {
            if x.mat_b != 0 {
                assert_eq!((x.h & 31) + ((x.h >> 5) & 31), 31);
            }
        }
        // Midway between joint 0 and joint 4 (addr 0, 16): a blend with
        // joint 0 as A.
        assert!(r.vertices.iter().any(|x| x.mat_a == 0 && x.mat_b == 4));
        // Rounding moves inner points off the flat plane z = 0 toward the
        // tilted normals.
        assert!(r.vertices.iter().any(|x| x.pos[2].abs() > 1e-3));
    }

    #[test]
    fn shared_edges_stay_closed() {
        // Both triangles' points on the shared edge (1,0,0)-(0,1,0) land
        // in the same places.
        let m = mesh();
        let smooth = smooth_normals(&[&m]);
        let r = refine(&m, &smooth, Options::default()).unwrap();
        let on_edge = |p: [f32; 3]| (p[0] + p[1] - 1.0).abs() < 0.3 && p[0] > 0.01 && p[1] > 0.01;
        let first: Vec<[u32; 3]> = r.vertices[..48].iter().filter(|x| on_edge(x.pos)).map(|x| key(x.pos)).collect();
        let second: Vec<[u32; 3]> = r.vertices[48..].iter().map(|x| key(x.pos)).collect();
        let shared = first.iter().filter(|k| second.contains(k)).count();
        assert!(shared >= 3, "edge points shared: {shared}");
    }

    #[test]
    fn skin_encoding() {
        assert_eq!(encode_skin(vec![(8, 1.0)]), (8, 0, 31));
        assert_eq!(encode_skin(vec![(8, 0.5), (0, 0.5)]).0, 0);
        let (a, b, w) = encode_skin(vec![(8, 0.25), (12, 0.75), (16, 0.01)]);
        assert_eq!((a, b), (12, 8));
        assert_eq!(w & 31, 23);
    }
}
