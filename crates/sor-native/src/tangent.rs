//! Tangent frames for normal mapping and POM.
//!
//! Tangents are generated once, when a mesh enters the mesh cache, with
//! MikkTSpace (the convention normal-map bakers and every major engine use,
//! so pack authors can bake against these meshes and get what they see in
//! their tools). PS2 meshes carry no tangents.
//!
//! The result is one tangent per input corner, `[x, y, z, sign]`; the
//! bitangent is `sign * cross(normal, tangent)`
//! ([`crate::pbr::perturb_normal`]).

use bevy_mikktspace::{generate_tangents, Geometry, TangentSpace};

/// A triangle list to make tangents for. `indices` is three per triangle
/// into the vertex arrays.
pub struct TangentInput<'a> {
    pub positions: &'a [[f32; 3]],
    pub normals: &'a [[f32; 3]],
    pub uvs: &'a [[f32; 2]],
    pub indices: &'a [u32],
}

struct Mesh<'a> {
    input: &'a TangentInput<'a>,
    /// Per corner (3 per triangle).
    out: Vec<[f32; 4]>,
}

impl Geometry for Mesh<'_> {
    fn num_faces(&self) -> usize {
        self.input.indices.len() / 3
    }

    fn num_vertices_of_face(&self, _face: usize) -> usize {
        3
    }

    fn position(&self, face: usize, vert: usize) -> [f32; 3] {
        self.input.positions[self.input.indices[face * 3 + vert] as usize]
    }

    fn normal(&self, face: usize, vert: usize) -> [f32; 3] {
        self.input.normals[self.input.indices[face * 3 + vert] as usize]
    }

    fn tex_coord(&self, face: usize, vert: usize) -> [f32; 2] {
        self.input.uvs[self.input.indices[face * 3 + vert] as usize]
    }

    fn set_tangent(&mut self, tangent_space: Option<TangentSpace>, face: usize, vert: usize) {
        self.out[face * 3 + vert] = tangent_space.map_or(FALLBACK, |t| t.tangent_encoded());
    }
}

/// The tangent of a corner MikkTSpace could not solve (a degenerate
/// triangle with no neighbour to borrow from).
pub const FALLBACK: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

/// Tangents per corner: `out[i]` belongs to `indices[i]`.
pub fn corner_tangents(input: &TangentInput) -> Vec<[f32; 4]> {
    let mut mesh = Mesh { input, out: vec![FALLBACK; input.indices.len() / 3 * 3] };
    // The error type has no variants.
    let _ = generate_tangents(&mut mesh);
    mesh.out
}

/// Tangents per vertex, for meshes drawn with their existing index buffer.
///
/// MikkTSpace can give one vertex different tangents on different triangles
/// (a UV seam or mirror). Splitting those vertices is the mesh cache's
/// choice; this keeps the vertex count and averages within a vertex, which
/// is exact wherever the mesh has no seam at that vertex and a smooth
/// compromise where it has. `split_count` reports how many vertices had
/// corners that disagreed (by more than about 25 degrees or in sign), so the
/// cache can decide to split instead.
pub struct VertexTangents {
    pub tangents: Vec<[f32; 4]>,
    pub split_count: usize,
}

pub fn vertex_tangents(input: &TangentInput) -> VertexTangents {
    let corners = corner_tangents(input);
    let n = input.positions.len();
    let mut sum = vec![[0.0f32; 3]; n];
    let mut sign = vec![0.0f32; n];
    let mut first: Vec<Option<[f32; 4]>> = vec![None; n];
    let mut split = vec![false; n];
    for (c, &i) in input.indices[..corners.len()].iter().enumerate() {
        let i = i as usize;
        let t = corners[c];
        match first[i] {
            None => first[i] = Some(t),
            Some(f) => {
                let d = f[0] * t[0] + f[1] * t[1] + f[2] * t[2];
                if d < 0.9 || f[3] != t[3] {
                    split[i] = true;
                }
            }
        }
        // Keep the first corner's handedness; flip opposing tangents into it
        // so a mirrored seam does not average to zero.
        let s = first[i].map_or(1.0, |f| if f[3] == t[3] { 1.0 } else { -1.0 });
        for k in 0..3 {
            sum[i][k] += t[k] * s;
        }
        sign[i] = first[i].map_or(1.0, |f| f[3]);
    }
    let tangents = (0..n)
        .map(|i| {
            let nrm = input.normals[i];
            // Gram-Schmidt against the vertex normal.
            let d = sum[i][0] * nrm[0] + sum[i][1] * nrm[1] + sum[i][2] * nrm[2];
            let t = [sum[i][0] - nrm[0] * d, sum[i][1] - nrm[1] * d, sum[i][2] - nrm[2] * d];
            let len = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
            if len < 1e-6 {
                any_perpendicular(nrm)
            } else {
                [t[0] / len, t[1] / len, t[2] / len, if sign[i] == 0.0 { 1.0 } else { sign[i] }]
            }
        })
        .collect();
    VertexTangents { tangents, split_count: split.iter().filter(|&&s| s).count() }
}

/// A unit tangent perpendicular to `n`, for vertices no triangle uses.
fn any_perpendicular(n: [f32; 3]) -> [f32; 4] {
    let a = if n[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let d = a[0] * n[0] + a[1] * n[1] + a[2] * n[2];
    let t = [a[0] - n[0] * d, a[1] - n[1] * d, a[2] - n[2] * d];
    let len = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt().max(1e-6);
    [t[0] / len, t[1] / len, t[2] / len, 1.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    type Quad = ([[f32; 3]; 4], [[f32; 3]; 4], [[f32; 2]; 4], [u32; 6]);

    fn quad(uvs: [[f32; 2]; 4]) -> Quad {
        // A floor quad in the XZ plane, normal +Y, wound counter-clockwise
        // seen from above.
        let p = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]];
        (p, [[0.0, 1.0, 0.0]; 4], uvs, [0, 2, 1, 0, 3, 2])
    }

    #[test]
    fn tangent_follows_u() {
        // u runs along +X, v along +Z.
        let (p, n, uv, idx) = quad([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        let out = vertex_tangents(&TangentInput { positions: &p, normals: &n, uvs: &uv, indices: &idx });
        assert_eq!(out.split_count, 0);
        for t in &out.tangents {
            assert!((t[0] - 1.0).abs() < 1e-5 && t[1].abs() < 1e-5 && t[2].abs() < 1e-5, "{t:?}");
        }
        // Bitangent = sign * cross(n, t) must run along +v (here +Z).
        let t = out.tangents[0];
        let b = crate::pbr::cross([0.0, 1.0, 0.0], [t[0], t[1], t[2]]);
        assert!((b[2] * t[3] - 1.0).abs() < 1e-5, "bitangent {b:?} sign {}", t[3]);
    }

    #[test]
    fn mirrored_uvs_flip_the_sign() {
        let (p, n, uv, idx) = quad([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        let a = vertex_tangents(&TangentInput { positions: &p, normals: &n, uvs: &uv, indices: &idx });
        // Mirror v.
        let (p, n, uv, idx) = quad([[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
        let b = vertex_tangents(&TangentInput { positions: &p, normals: &n, uvs: &uv, indices: &idx });
        assert_eq!(a.tangents[0][3], -b.tangents[0][3]);
    }

    #[test]
    fn rotated_uvs_rotate_the_tangent() {
        // u runs along +Z.
        let (p, n, uv, idx) = quad([[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]]);
        let out = vertex_tangents(&TangentInput { positions: &p, normals: &n, uvs: &uv, indices: &idx });
        for t in &out.tangents {
            assert!((t[2] - 1.0).abs() < 1e-5, "{t:?}");
        }
    }

    #[test]
    fn degenerate_input_is_safe() {
        let p = [[0.0; 3]; 3];
        let n = [[0.0, 1.0, 0.0]; 3];
        let uv = [[0.0; 2]; 3];
        let out = vertex_tangents(&TangentInput { positions: &p, normals: &n, uvs: &uv, indices: &[0, 1, 2] });
        for t in &out.tangents {
            let len = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
            assert!((len - 1.0).abs() < 1e-4 && t.iter().all(|v| v.is_finite()));
        }
    }
}
