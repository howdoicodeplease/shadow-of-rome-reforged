//! CPU reference of the native model maths (VU1 model[0] family), in plain
//! `f32`.
//!
//! This is the specification the WGSL in `backend/model.wgsl` follows, line
//! for line, written where it can be tested without a GPU. Phase 2 checks it
//! against the bit-exact VU1 port (`sor-vu1`, `Ps2F32`) on recorded batches:
//! positions to 1/16 pixel, colours to 1 step. The GPU is then checked
//! against this on the same input (see `tests/gpu.rs`).
//!
//! Source: `docs/vu1/model-base.md` §3.4 and §5.

use crate::items::{Mat4, ModelDraw, ModelMesh, ModelProgram, ModelVertex};

/// `as_float(0x3b842108)`: the program's weight scale (about 1/248).
pub fn weight_scale() -> f32 {
    f32::from_bits(0x3b84_2108)
}

/// GS depth buffer formats (`ZBUF.PSM`).
pub mod zpsm {
    pub const Z32: u8 = 0x30;
    pub const Z24: u8 = 0x31;
    pub const Z16: u8 = 0x32;
    pub const Z16S: u8 = 0x3a;
}

/// Raw Z to a `Depth32Float` value, as `sor-render` stores depth.
pub fn depth_scale(psm: u8) -> f32 {
    match psm {
        zpsm::Z32 => 1.0 / 4_294_967_296.0,
        zpsm::Z24 => 1.0 / 16_777_216.0,
        _ => 1.0 / 65_536.0,
    }
}

fn mul(m: &Mat4, v: [f32; 4]) -> [f32; 4] {
    // Columns first, accumulated in the VU's order: c0*x + c1*y + c2*z + c3*w.
    let mut r = [0.0; 4];
    for (i, r) in r.iter_mut().enumerate() {
        *r = m[0][i] * v[0] + m[1][i] * v[1] + m[2][i] * v[2] + m[3][i] * v[3];
    }
    r
}

const IDENTITY: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// The blended joint matrix of one vertex.
pub fn skin(d: &ModelDraw, v: &ModelVertex) -> Mat4 {
    if d.program == ModelProgram::World {
        return IDENTITY;
    }
    let joint = |addr: u32| d.joints.get(addr as usize / 4).copied().unwrap_or(IDENTITY);
    let ma = joint(v.mat_a);
    if v.mat_b == 0 {
        return ma;
    }
    let mb = joint(v.mat_b);
    let wa = ((v.h & 31) << 3) as f32 * weight_scale();
    let wb = (((v.h >> 5) & 31) << 3) as f32 * weight_scale();
    let mut m = [[0.0; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            m[c][r] = ma[c][r] * wa + mb[c][r] * wb;
        }
    }
    m
}

/// One vertex as the GS would receive it, in frame-buffer pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GsVertex {
    /// Frame-buffer x, y (12.4 truncation applied, offset removed).
    pub x: f32,
    pub y: f32,
    /// Raw Z.
    pub z: u32,
    /// 0..=255 colour, alpha as written.
    pub rgba: [u8; 4],
    /// S·Q, T·Q, Q.
    pub stq: [f32; 3],
    /// Outside the Wc volume (counts for the triangle reject).
    pub outside: bool,
}

pub fn vertex(d: &ModelDraw, v: &ModelVertex) -> GsVertex {
    let m = skin(d, v);
    let pw = mul(&m, [v.pos[0], v.pos[1], v.pos[2], 1.0]);
    let pw1 = [pw[0], pw[1], pw[2], 1.0];
    let nw = mul(&m, [v.normal[0], v.normal[1], v.normal[2], 0.0]);
    let lit = |c: usize| -> f32 {
        let dl = mul(&d.lights.lv, [nw[0], nw[1], nw[2], 1.0]).map(|x| x.max(0.0));
        // Ambient first, then the three lights (the VU's ACC order).
        let lc = &d.lights.lc;
        lc[3][c] * dl[3] + lc[0][c] * dl[0] + lc[1][c] * dl[1] + lc[2][c] * dl[2]
    };
    let rgb = match d.program {
        ModelProgram::Unlit => [d.lights.lc[3][0], d.lights.lc[3][1], d.lights.lc[3][2]],
        _ => [lit(0), lit(1), lit(2)],
    };
    // min(c, 255), no lower clamp, then ftoi0 (truncation) into a byte.
    let byte = |x: f32| x.clamp(0.0, 255.0) as u8;
    let s = mul(&d.camera.ws, pw1);
    let q = 1.0 / s[3];
    let (sx, sy, sz) = (s[0] * q, s[1] * q, s[2] * q);
    let fix = |x: f32| (x * 16.0).trunc() / 16.0;
    let k = mul(&d.camera.wc, pw1);
    let outside = k[0].abs() > k[3].abs() || k[1].abs() > k[3].abs() || k[2].abs() > k[3].abs();
    let uv = [v.uv[0] as f32 / 4096.0, v.uv[1] as f32 / 4096.0];
    GsVertex {
        x: fix(sx) - d.camera.offset[0],
        y: fix(sy) - d.camera.offset[1],
        z: (((sz * 16.0).trunc() as i64) >> 4).clamp(0, u32::MAX as i64) as u32,
        rgba: [byte(rgb[0]), byte(rgb[1]), byte(rgb[2]), d.alpha],
        stq: [uv[0] * q, uv[1] * q, q],
        outside,
    }
}

/// Triangle list of a mesh: strips restart at every batch, and the triangle
/// a vertex completes is skipped when its h bit 11 (no-kick) is set. Indices
/// are into `mesh.vertices`. The Wc reject is per draw (it depends on the
/// matrices), so it is applied by [`triangles`] and in the shader.
pub fn strip_indices(mesh: &ModelMesh) -> Vec<[u32; 3]> {
    let mut out = Vec::new();
    let mut base = 0u32;
    for &n in &mesh.batches {
        for i in 2..n {
            let v = base + i;
            if mesh.vertices[v as usize].h & (1 << 11) == 0 {
                out.push([v - 2, v - 1, v]);
            }
        }
        base += n;
    }
    out
}

pub fn has_reject(p: ModelProgram) -> bool {
    matches!(p, ModelProgram::Base | ModelProgram::BackFace | ModelProgram::Unlit | ModelProgram::World)
}

/// The triangles the GS would draw for one part.
pub fn triangles(d: &ModelDraw, mesh: &ModelMesh) -> Vec<[GsVertex; 3]> {
    strip_indices(mesh)
        .into_iter()
        .filter_map(|t| {
            let v = t.map(|i| vertex(d, &mesh.vertices[i as usize]));
            (!(has_reject(d.program) && v.iter().any(|v| v.outside))).then_some(v)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::*;

    pub fn draw() -> ModelDraw {
        let mut ws = IDENTITY;
        ws[3] = [2048.0, 2048.0, 1000.0, 1.0];
        let mut wc = IDENTITY;
        wc[3][3] = 100.0;
        let mut lc = [[0.0; 4]; 4];
        lc[3] = [128.0, 64.0, 32.0, 0.0];
        let mut lv = [[0.0; 4]; 4];
        lv[3][3] = 1.0;
        ModelDraw {
            mesh: MeshKey { addr: 0, generation: 0 },
            program: ModelProgram::Base,
            joints: vec![IDENTITY],
            camera: Camera { wc, ws, offset: [2048.0 - 320.0, 2048.0 - 224.0], fog_scale: 0.0 },
            lights: ModelLights { lv, lc },
            alpha: 0x80,
            material: Material::default(),
            target: TargetKey { fbp: 0, fbw: 10, psm: 0, zbuf: None },
        }
    }

    #[test]
    fn rigid_vertex_ambient_only() {
        let d = draw();
        let v = vertex(&d, &ModelVertex { pos: [10.0, -5.0, 0.0], ..Default::default() });
        assert_eq!((v.x, v.y, v.z), (330.0, 219.0, 1000));
        assert_eq!(v.rgba, [128, 64, 32, 0x80]);
        assert!(!v.outside);
    }

    #[test]
    fn two_matrix_blend_uses_5_bit_weights() {
        let mut d = draw();
        let mut moved = IDENTITY;
        moved[3] = [31.0, 0.0, 0.0, 1.0];
        d.joints = vec![IDENTITY, moved];
        // Matrix A at VU address 0 (joint 0), B at 4 (joint 1), weights 31/31 each.
        let v = ModelVertex { mat_a: 0, mat_b: 4, h: 31 | (31 << 5), ..Default::default() };
        let s = skin(&d, &v);
        let w = 248.0 * weight_scale();
        assert!((s[0][0] - 2.0 * w).abs() < 1e-6);
        assert!((s[3][0] - 31.0 * w).abs() < 1e-4);
        // mat_b = 0: matrix A unweighted, whatever the weights say.
        let v = ModelVertex { mat_a: 4, mat_b: 0, h: 3, ..Default::default() };
        assert_eq!(skin(&d, &v), moved);
    }

    #[test]
    fn strips_restart_per_batch_and_no_kick_skips() {
        let mut mesh = ModelMesh { vertices: vec![ModelVertex::default(); 7], batches: vec![4, 3] };
        mesh.vertices[3].h = 1 << 11;
        assert_eq!(strip_indices(&mesh), vec![[0, 1, 2], [4, 5, 6]]);
    }

    #[test]
    fn reject_drops_triangles_outside_wc() {
        let d = draw();
        let mut mesh = ModelMesh { vertices: vec![ModelVertex::default(); 4], batches: vec![4] };
        mesh.vertices[3].pos = [500.0, 0.0, 0.0]; // |x| > w = 100
        assert_eq!(triangles(&d, &mesh).len(), 1);
    }
}
