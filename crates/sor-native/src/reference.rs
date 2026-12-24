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

use crate::items::{Mat4, ModelDraw, ModelMesh, ModelProgram, ModelVertex, StageDraw, StageMesh, StageProgram, StageVertex};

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
    /// `XYZF2.F` (255 = no fog; only stage parts are fogged).
    pub fog: u8,
    /// Drawn with `PRIM.FGE` cleared whatever the part's own `PRIM` says
    /// (pieces of clipped triangles, `docs/vu1/clipping.md` §7.1).
    pub no_fog: bool,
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
        ModelProgram::Unlit | ModelProgram::LightMap | ModelProgram::LightMapClipped => [d.lights.lc[3][0], d.lights.lc[3][1], d.lights.lc[3][2]],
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
    let mut uv = [v.uv[0] as f32 / 4096.0, v.uv[1] as f32 / 4096.0];
    if matches!(d.program, ModelProgram::LightMap | ModelProgram::LightMapClipped) {
        // model[12] pass 2: nV = R * nW, X = nV x H, ST = 0.5 + X.xy * Rate.
        let nv = mul(&d.lights.lv, [nw[0], nw[1], nw[2], 0.0]);
        let h = d.lights.lv[3];
        let rate = d.lights.lc[0][0];
        uv = [0.5 + (h[1] * nv[2] - nv[1] * h[2]) * rate, 0.5 + (h[2] * nv[0] - nv[2] * h[0]) * rate];
    }
    GsVertex {
        x: fix(sx) - d.camera.offset[0],
        y: fix(sy) - d.camera.offset[1],
        z: (((sz * 16.0).trunc() as i64) >> 4).clamp(0, u32::MAX as i64) as u32,
        rgba: [byte(rgb[0]), byte(rgb[1]), byte(rgb[2]), d.alpha],
        stq: [uv[0] * q, uv[1] * q, q],
        outside,
        fog: 0xff,
        no_fog: false,
    }
}

/// Triangle list of a mesh: one strip over the whole group. The 24-vertex
/// batches are plain slices of the group's arrays and the GS vertex queue
/// carries across them (the program's GIF tags have PRE = 0; model[12]
/// even replays the last two vertices to keep that), so the triangles that
/// close on a batch's first two vertices are drawn too
/// (docs/vu1/model-effects.md "Batch layout", §6). The triangle a vertex
/// completes is skipped when its h bit 11 (no-kick) is set. Indices are
/// into `mesh.vertices`. The Wc reject is per draw (it depends on the
/// matrices), so it is applied by [`triangles`] and in the shader.
pub fn strip_indices(mesh: &ModelMesh) -> Vec<[u32; 3]> {
    let n = mesh.vertices.len() as u32;
    (2..n).filter(|&v| mesh.vertices[v as usize].h & (1 << 11) == 0).map(|v| [v - 2, v - 1, v]).collect()
}

/// Triangle list of a mesh drawn by a clipping program (model[3]/[4]):
/// those carry the strip across batches (they keep the last two vertices,
/// `docs/vu1/clipping.md` §3.3), so a batch's first two vertices close
/// triangles with the previous batch's last two unless no-kick is set.
pub fn strip_indices_continuous(mesh: &ModelMesh) -> Vec<[u32; 3]> {
    (2..mesh.vertices.len() as u32)
        .filter(|&v| mesh.vertices[v as usize].h & (1 << 11) == 0)
        .map(|v| [v - 2, v - 1, v])
        .collect()
}

/// The visible piece of a strip triangle of model[3]/[4] (see
/// [`clip_recs`]), in world space after skinning.
pub fn model_clip_polygon(d: &ModelDraw, mesh: &ModelMesh, t: [u32; 3]) -> Option<Vec<GsVertex>> {
    let recs: [ClipRec; 3] = t.map(|i| {
        let v = &mesh.vertices[i as usize];
        let g = vertex(d, v);
        let m = skin(d, v);
        let pw = mul(&m, [v.pos[0], v.pos[1], v.pos[2], 1.0]);
        ClipRec {
            k: mul(&d.camera.wc, [pw[0], pw[1], pw[2], 1.0]),
            p: [pw[0], pw[1], pw[2]],
            col: [g.rgba[0] as f32, g.rgba[1] as f32, g.rgba[2] as f32],
            uv: if d.program == ModelProgram::LightMapClipped {
                // vertex() already gives the light-map ST (times q).
                [g.stq[0] / g.stq[2], g.stq[1] / g.stq[2]]
            } else {
                [v.uv[0] as f32 / 4096.0, v.uv[1] as f32 / 4096.0]
            },
        }
    });
    let poly = clip_recs(recs)?;
    if poly.is_empty() {
        return Some(Vec::new());
    }
    let xy = |r: &ClipRec| ws_xy(&d.camera.ws, r.p);
    if d.program == (ModelProgram::Clipped { back_face: true })
        && back_facing_xy(xy(&poly[0]), xy(&poly[1]), xy(&poly[2]), mesh.vertices[t[2] as usize].h & (1 << 10) != 0)
    {
        return Some(Vec::new());
    }
    Some(
        poly.iter()
            .map(|r| {
                let s = mul(&d.camera.ws, [r.p[0], r.p[1], r.p[2], 1.0]);
                let q = 1.0 / s[3];
                let fix = |x: f32| (x * 16.0).trunc() / 16.0;
                let byte = |x: f32| x.clamp(0.0, 255.0) as u8;
                GsVertex {
                    x: fix(s[0] * q) - d.camera.offset[0],
                    y: fix(s[1] * q) - d.camera.offset[1],
                    z: (((s[2] * q * 16.0).trunc() as i64) >> 4).clamp(0, u32::MAX as i64) as u32,
                    rgba: [byte(r.col[0]), byte(r.col[1]), byte(r.col[2]), d.alpha],
                    stq: [r.uv[0] * q, r.uv[1] * q, q],
                    outside: false,
                    fog: 0xff,
                    no_fog: true,
                }
            })
            .collect(),
    )
}

pub fn has_reject(p: ModelProgram) -> bool {
    matches!(
        p,
        ModelProgram::Base | ModelProgram::BackFace | ModelProgram::Unlit | ModelProgram::World | ModelProgram::LightMap
    )
}

/// Screen x, y of a vertex after the divide (no 12.4 truncation, offset
/// included), as model[2]'s back-face test uses them.
fn screen_xy(d: &ModelDraw, v: &ModelVertex) -> [f32; 2] {
    let m = skin(d, v);
    let pw = mul(&m, [v.pos[0], v.pos[1], v.pos[2], 1.0]);
    let s = mul(&d.camera.ws, [pw[0], pw[1], pw[2], 1.0]);
    let q = 1.0 / s[3];
    [s[0] * q, s[1] * q]
}

/// model[2]'s screen-space back-face test for the strip triangle (i-2, i-1,
/// i) (`docs/vu1/model-base.md` §4.2): `cz` of `(P(i-1) - P(i)) x (P(i-2) -
/// P(i))`; h bit 10 of vertex i picks which sign is culled.
pub fn back_facing(d: &ModelDraw, mesh: &ModelMesh, t: [u32; 3]) -> bool {
    let p = t.map(|i| screen_xy(d, &mesh.vertices[i as usize]));
    let a = [p[1][0] - p[2][0], p[1][1] - p[2][1]];
    let b = [p[0][0] - p[2][0], p[0][1] - p[2][1]];
    let cz = a[0] * b[1] - b[0] * a[1];
    if mesh.vertices[t[2] as usize].h & (1 << 10) != 0 {
        cz < 0.0
    } else {
        cz >= 0.0
    }
}

/// The triangles the GS would draw for one part. A clipping program's
/// clipped triangle gives its piece as a fan.
pub fn triangles(d: &ModelDraw, mesh: &ModelMesh) -> Vec<[GsVertex; 3]> {
    let clipped = match d.program {
        ModelProgram::Clipped { back_face } => Some(back_face),
        ModelProgram::LightMapClipped => Some(false),
        _ => None,
    };
    if let Some(back_face) = clipped {
        let mut out = Vec::new();
        for t in strip_indices_continuous(mesh) {
            if let Some(poly) = model_clip_polygon(d, mesh, t) {
                out.extend(fan(&poly));
                continue;
            }
            if back_face && back_facing(d, mesh, t) {
                continue;
            }
            out.push(t.map(|i| vertex(d, &mesh.vertices[i as usize])));
        }
        return out;
    }
    strip_indices(mesh)
        .into_iter()
        .filter_map(|t| {
            if d.program == ModelProgram::BackFace && back_facing(d, mesh, t) {
                return None;
            }
            let v = t.map(|i| vertex(d, &mesh.vertices[i as usize]));
            (!(has_reject(d.program) && v.iter().any(|v| v.outside))).then_some(v)
        })
        .collect()
}

/// The strip triangles of a stage part (`docs/vu1/stage.md` §2.4, §3.3):
/// `(group, i)` for each vertex `i >= 2` that closes the triangle `(i-2,
/// i-1, i)`, i.e. whose f bit 1 is clear. The strip runs across batches
/// and groups; the triangle takes the texture of `i`'s group.
pub fn stage_strip(mesh: &StageMesh) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut base = 0u32;
    for (g, &n) in mesh.groups.iter().enumerate() {
        for i in base.max(2)..base + n {
            if mesh.vertices[i as usize].rgbf[3] & 2 == 0 {
                out.push((g as u32, i));
            }
        }
        base += n;
    }
    out
}

pub fn stage_lit(p: StageProgram) -> bool {
    matches!(p, StageProgram::Lit | StageProgram::LitBackFace)
}

pub fn stage_back_face(p: StageProgram) -> bool {
    matches!(p, StageProgram::PrelitBackFace | StageProgram::LitBackFace | StageProgram::PrelitMirror)
}

/// The back-face test in the mirrored sense (stage[11]/[12]).
pub fn stage_mirror(p: StageProgram) -> bool {
    p == StageProgram::PrelitMirror
}

/// A stage vertex's colour as the program outputs it (stage[0..7]): the
/// prelit bytes, plus the four point lights for stage[2]/[3]/[6]/[7].
pub fn stage_colour(d: &StageDraw, v: &StageVertex) -> [u8; 3] {
    if !stage_lit(d.program) {
        return [v.rgbf[0], v.rgbf[1], v.rgbf[2]];
    }
    let (p, c) = (v.pos, [v.rgbf[0] as f32, v.rgbf[1] as f32, v.rgbf[2] as f32]);
    // a_j = max(0, 1 - |L_j - p|^2 k_j^2); col = c + sum 128 Lc_j a_j,
    // clamped to 0..255 and truncated.
    let (lc, lv) = (&d.lights.lc, &d.lights.lv);
    let a: [f32; 4] = std::array::from_fn(|j| {
        let (dx, dy, dz) = (lv[0][j] - p[0], lv[1][j] - p[1], lv[2][j] - p[2]);
        (1.0 - (dx * dx + dy * dy + dz * dz) * lv[3][j]).max(0.0)
    });
    let ch = |k: usize| {
        let x = c[k] + lc[0][k] * 128.0 * a[0] + lc[1][k] * 128.0 * a[1] + lc[2][k] * 128.0 * a[2] + lc[3][k] * 128.0 * a[3];
        x.clamp(0.0, 255.0) as u8
    };
    [ch(0), ch(1), ch(2)]
}

/// The GS vertex of an object-space point with its output colour and
/// texture coordinates (already /4096).
fn stage_gs(d: &StageDraw, pos: [f32; 3], uv: [f32; 2], rgb: [u8; 3]) -> GsVertex {
    let p = [pos[0], pos[1], pos[2], 1.0];
    let s = mul(&d.camera.ws, p);
    let q = 1.0 / s[3];
    let (sx, sy, sz) = (s[0] * q, s[1] * q, s[2] * q);
    let fix = |x: f32| (x * 16.0).trunc() / 16.0;
    let k = mul(&d.camera.wc, p);
    // F = bits 4..11 of FTOI4(min(fs * z / w, 255)): no lower clamp.
    let f = (d.camera.fog_scale * sz).min(255.0);
    let fog = (((f * 16.0).trunc() as i32) >> 4) as u8;
    GsVertex {
        x: fix(sx) - d.camera.offset[0],
        y: fix(sy) - d.camera.offset[1],
        z: (((sz * 16.0).trunc() as i64) >> 4).clamp(0, u32::MAX as i64) as u32,
        rgba: [rgb[0], rgb[1], rgb[2], d.alpha],
        stq: [uv[0] * q, uv[1] * q, q],
        outside: clip_flags(k) != 0,
        fog,
        no_fog: false,
    }
}

/// One stage vertex as the GS would receive it (stage[0..3], §3.3, §5.3).
pub fn stage_vertex(d: &StageDraw, v: &StageVertex) -> GsVertex {
    let uv = [v.uv[0] as f32 / 4096.0, v.uv[1] as f32 / 4096.0];
    stage_gs(d, v.pos, uv, stage_colour(d, v))
}

/// The VU `CLIPw.xyz k, k.w` flags of one clip-space point: bit 0 +x, 1
/// -x, 2 +y, 3 -y, 4 +z, 5 -z (against `|w|`).
pub fn clip_flags(k: [f32; 4]) -> u32 {
    let w = k[3].abs();
    let mut f = 0;
    for c in 0..3 {
        if k[c] > w {
            f |= 1 << (2 * c);
        }
        if k[c] < -w {
            f |= 2 << (2 * c);
        }
    }
    f
}

/// Smallest clip w a clipped piece keeps (see [`stage_clip_polygon`]).
pub const CLIP_MIN_W: f32 = 1e-3;

/// A clipper record: clip-space position, object position, colour, UV.
#[derive(Debug, Clone, Copy)]
struct ClipRec {
    k: [f32; 4],
    p: [f32; 3],
    col: [f32; 3],
    uv: [f32; 2],
}

/// Clips a strip triangle of a clipping program against Wc
/// (`docs/vu1/clipping.md` §4): `None` when no vertex is outside (the
/// triangle is drawn as usual), an empty polygon when nothing is drawn.
///
/// The VU clips against all six planes of `|x|, |y|, |z| <= w`, in the
/// order -z, +z, -x, +x, -y, +y. Wc's x/y planes are a guard band well
/// outside the screen, so only the z planes change what is visible; the
/// screen edges clip the rest. A last pass keeps `w >= CLIP_MIN_W` so the
/// projection is finite (the near plane already keeps w > 0). Attributes
/// are interpolated in clip space as the intersect sub does (`P + (Q - P)
/// t`, `t = |dP / (dQ - dP)|`).
fn clip_recs(recs: [ClipRec; 3]) -> Option<Vec<ClipRec>> {
    let flags = recs.map(|r| clip_flags(r.k));
    if flags.iter().all(|&f| f == 0) {
        return None;
    }
    if flags[0] & flags[1] & flags[2] != 0 {
        return Some(Vec::new());
    }
    // (outside test, plane distance) per pass: -z, +z, w floor.
    type Plane = (fn(&[f32; 4]) -> bool, fn(&[f32; 4]) -> f32);
    const PASSES: [Plane; 3] = [
        (|k| k[2] < -k[3].abs(), |k| k[2] + k[3]),
        (|k| k[2] > k[3].abs(), |k| k[2] - k[3]),
        (|k| k[3] < CLIP_MIN_W, |k| k[3] - CLIP_MIN_W),
    ];
    let mut poly: Vec<ClipRec> = recs.to_vec();
    for (out, dist) in PASSES {
        let mut next = Vec::with_capacity(poly.len() + 1);
        for e in 0..poly.len() {
            let (p, q) = (poly[e], poly[(e + 1) % poly.len()]);
            let cut = || {
                let (dp, dq) = (dist(&p.k), dist(&q.k));
                let t = (dp / (dq - dp)).abs();
                let l = |a: f32, b: f32| (b - a) * t + a;
                ClipRec {
                    k: std::array::from_fn(|c| l(p.k[c], q.k[c])),
                    p: std::array::from_fn(|c| l(p.p[c], q.p[c])),
                    col: std::array::from_fn(|c| l(p.col[c], q.col[c])),
                    uv: std::array::from_fn(|c| l(p.uv[c], q.uv[c])),
                }
            };
            match (out(&p.k), out(&q.k)) {
                (true, false) => next.push(cut()),
                (true, true) => {}
                (false, true) => {
                    next.push(p);
                    next.push(cut());
                }
                (false, false) => next.push(p),
            }
        }
        if next.len() < 3 {
            return Some(Vec::new());
        }
        poly = next;
    }
    Some(poly)
}

/// Screen x, y of a world point after the divide.
fn ws_xy(ws: &Mat4, p: [f32; 3]) -> [f32; 2] {
    let s = mul(ws, [p[0], p[1], p[2], 1.0]);
    [s[0] / s[3], s[1] / s[3]]
}

/// The visible piece of the strip triangle closed by vertex `i` of a
/// stage clipping program (stage[4..7]), as the polygon the GS would fill
/// (see [`clip_recs`]); the colour is truncated after the interpolation,
/// and the piece is drawn without fog.
pub fn stage_clip_polygon(d: &StageDraw, mesh: &StageMesh, i: u32) -> Option<Vec<GsVertex>> {
    let recs: [ClipRec; 3] = std::array::from_fn(|c| {
        let v = &mesh.vertices[(i - 2) as usize + c];
        let rgb = stage_colour(d, v);
        ClipRec {
            k: mul(&d.camera.wc, [v.pos[0], v.pos[1], v.pos[2], 1.0]),
            p: v.pos,
            col: rgb.map(|x| x as f32),
            uv: [v.uv[0] as f32 / 4096.0, v.uv[1] as f32 / 4096.0],
        }
    });
    let poly = clip_recs(recs)?;
    if poly.is_empty() {
        return Some(Vec::new());
    }
    // The emit's back-face test: the first fan triangle, screen floats,
    // the strip vertex's parity (§5).
    let xy = |r: &ClipRec| ws_xy(&d.camera.ws, r.p);
    if stage_back_face(d.program)
        && back_facing_xy(xy(&poly[0]), xy(&poly[1]), xy(&poly[2]), mesh.vertices[i as usize].rgbf[3] & 1 != 0)
    {
        return Some(Vec::new());
    }
    Some(
        poly.iter()
            .map(|r| GsVertex { no_fog: true, ..stage_gs(d, r.p, r.uv, r.col.map(|c| c.clamp(0.0, 255.0) as u8)) })
            .collect(),
    )
}

/// `cz` of `(p1 - p2) x (p0 - p2)` against the parity (stage.md §5.1).
fn back_facing_xy(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], parity: bool) -> bool {
    let a = [p1[0] - p2[0], p1[1] - p2[1]];
    let b = [p0[0] - p2[0], p0[1] - p2[1]];
    let cz = a[0] * b[1] - b[0] * a[1];
    if parity {
        cz < 0.0
    } else {
        cz >= 0.0
    }
}

/// stage[1]/[3]'s back-face test for the triangle closed by vertex `i`
/// (§5.1): `cz` of `(V(i-1) - V(i)) x (V(i-2) - V(i))` in screen space; f
/// bit 0 of vertex `i` picks the sign that is culled.
pub fn stage_back_facing(d: &StageDraw, mesh: &StageMesh, i: u32) -> bool {
    let xy = |k: u32| {
        let v = &mesh.vertices[k as usize];
        let s = mul(&d.camera.ws, [v.pos[0], v.pos[1], v.pos[2], 1.0]);
        [s[0] / s[3], s[1] / s[3]]
    };
    back_facing_xy(xy(i - 2), xy(i - 1), xy(i), (mesh.vertices[i as usize].rgbf[3] & 1 != 0) != stage_mirror(d.program))
}

/// Fan triangles of a polygon, `(0, j, j + 1)`.
fn fan(poly: &[GsVertex]) -> impl Iterator<Item = [GsVertex; 3]> + '_ {
    (1..poly.len().saturating_sub(1)).map(move |j| [poly[0], poly[j], poly[j + 1]])
}

/// The triangles the GS would draw for one stage part, with their group.
/// For a clipping program, a clipped triangle gives its piece as a fan.
pub fn stage_triangles(d: &StageDraw, mesh: &StageMesh) -> Vec<(u32, [GsVertex; 3])> {
    let mut out = Vec::new();
    for (g, i) in stage_strip(mesh) {
        if d.clip {
            if let Some(poly) = stage_clip_polygon(d, mesh, i) {
                out.extend(fan(&poly).map(|t| (g, t)));
                continue;
            }
        }
        if stage_back_face(d.program) && stage_back_facing(d, mesh, i) {
            continue;
        }
        let v = [i - 2, i - 1, i].map(|k| stage_vertex(d, &mesh.vertices[k as usize]));
        if !v.iter().any(|v| v.outside) {
            out.push((g, v));
        }
    }
    out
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
            part: PartKey::default(),
            mesh: MeshKey { addr: 0, generation: 0 },
            program: ModelProgram::Base,
            joints: vec![IDENTITY].into(),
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
        d.joints = vec![IDENTITY, moved].into();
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
    fn strips_run_across_batches_and_no_kick_skips() {
        let mut mesh = ModelMesh { vertices: vec![ModelVertex::default(); 7], batches: vec![4, 3] };
        mesh.vertices[3].h = 1 << 11;
        assert_eq!(strip_indices(&mesh), vec![[0, 1, 2], [2, 3, 4], [3, 4, 5], [4, 5, 6]]);
    }

    #[test]
    fn reject_drops_triangles_outside_wc() {
        let d = draw();
        let mut mesh = ModelMesh { vertices: vec![ModelVertex::default(); 4], batches: vec![4] };
        mesh.vertices[3].pos = [500.0, 0.0, 0.0]; // |x| > w = 100
        assert_eq!(triangles(&d, &mesh).len(), 1);
    }

    fn stage_draw() -> StageDraw {
        let mut ws = IDENTITY;
        ws[3] = [2048.0, 2048.0, 1000.0, 1.0];
        let mut wc = IDENTITY;
        wc[3][3] = 100.0;
        StageDraw {
            part: PartKey::default(),
            mesh: MeshKey { addr: 0, generation: 0 },
            program: StageProgram::Prelit,
            camera: Camera { wc, ws, offset: [2048.0 - 320.0, 2048.0 - 224.0], fog_scale: 0.1 },
            lights: StageLights::default(),
            alpha: 0x81,
            groups: vec![Material::default(); 2],
            target: TargetKey { fbp: 0, fbw: 10, psm: 0, zbuf: None },
            clip: false,
        }
    }

    #[test]
    fn stage_strips_run_across_groups_and_restart_on_f_bit_1() {
        let mut mesh = StageMesh { vertices: vec![StageVertex::default(); 6], groups: vec![3, 3] };
        mesh.vertices[0].rgbf[3] = 2;
        mesh.vertices[1].rgbf[3] = 2;
        mesh.vertices[4].rgbf[3] = 2;
        // Vertex 3 (group 1) closes (1, 2, 3) with the group 0 vertices.
        assert_eq!(stage_strip(&mesh), vec![(0, 2), (1, 3), (1, 5)]);
    }

    #[test]
    fn stage_prelit_fog_and_lights() {
        let mut d = stage_draw();
        let v = StageVertex { pos: [10.0, -5.0, 0.0], uv: [4096, 2048], rgbf: [200, 100, 50, 0] };
        let g = stage_vertex(&d, &v);
        assert_eq!((g.x, g.y, g.z), (330.0, 219.0, 1000));
        assert_eq!(g.rgba, [200, 100, 50, 0x81]);
        // F = min(0.1 * 1000, 255) = 100.
        assert_eq!(g.fog, 100);
        assert_eq!(g.stq, [1.0, 0.5, 1.0]);
        // Light 0 at the vertex with k^2 = 0.01: a = 1 at distance 0; light
        // 1 colour zero. Colour 0.5 * 128 = 64 added, clamped at 255.
        d.program = StageProgram::Lit;
        d.lights.lc[0] = [0.5, 0.5, 0.5, 0.0];
        d.lights.lv[0][0] = 10.0;
        d.lights.lv[1][0] = -5.0;
        d.lights.lv[3][0] = 0.01;
        assert_eq!(stage_vertex(&d, &v).rgba, [255, 164, 114, 0x81]);
        // 5 units away: a = 1 - 25 * 0.01 = 0.75, + 48.
        d.lights.lv[0][0] = 15.0;
        assert_eq!(stage_vertex(&d, &v).rgba, [248, 148, 98, 0x81]);
    }

    #[test]
    fn stage_back_face_parity() {
        let mut d = stage_draw();
        d.program = StageProgram::PrelitBackFace;
        let at = |x: f32, y: f32| StageVertex { pos: [x, y, 0.0], ..Default::default() };
        let mut mesh = StageMesh { vertices: vec![at(0.0, 0.0), at(10.0, 0.0), at(0.0, 10.0)], groups: vec![3] };
        // a = (10, -10), b = (0, -10): cz = -100 < 0.
        assert!(!stage_back_facing(&d, &mesh, 2));
        mesh.vertices[2].rgbf[3] = 1;
        assert!(stage_back_facing(&d, &mesh, 2));
        assert_eq!(stage_triangles(&d, &mesh).len(), 0);
    }
}
