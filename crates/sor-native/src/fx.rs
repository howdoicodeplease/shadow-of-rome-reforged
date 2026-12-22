//! Particles, blood decals and water (plan phases 5 and 6): draw items in
//! the game's own terms, and their expansion to screen-space vertices.
//!
//! The hooks (`sor-machine` `native/fx.rs`) read the game's particle
//! headers, decal parts and water meshes; nothing here reads packets. The
//! expansion does what the VU1 programs did (0x40c500 particles: camera
//! facing sprites and rotated quads; the blood and water programs), in
//! ordinary `f32`, so the renderer can draw the result with one native
//! pipeline (`backend::fx`). It runs on the render thread after the view
//! changes (widescreen squeeze, field of view) are applied to the camera,
//! so native effects land exactly where the rest of the native scene does.

use serde::{Deserialize, Serialize};

use crate::items::{Camera, Mat4, Material, TargetKey};

/// One particle as the game keeps it (`PARTICLE_HEADER` arrays).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Particle {
    /// `pVertex`: position, and the half size in `w`.
    pub pos: [f32; 4],
    /// Modes 2 and 3: the rotation's sine/cosine pair, 1.15 fixed point.
    pub rot: [i16; 2],
    /// The particle's texture cell (`mAddr` table entry): u0, v0, u1, v1
    /// in 1/16 texels.
    pub uv: [u16; 4],
    /// `pColor` (GS colour, 0x80 = 1.0).
    pub rgba: [u8; 4],
}

/// One `PARTICLE_HEADER`: a batch of particles with one texture and blend.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParticleDraw {
    pub camera: Camera,
    /// `classPARTICLE::mpMat` (VU 1000): the view's rotation, so corners
    /// face the camera. Columns as the VU reads them.
    pub billboard: Mat4,
    /// `mFlag & 3`: 0 sprites, 1 sprites with a depth offset, 2 rotated
    /// quads, 3 rotated quads with a depth offset.
    pub mode: u8,
    /// Modes 1 and 3: `mParam` and the scene's two depth factors
    /// (0x4d3a98, 0x4d3a9c).
    pub param: i32,
    pub depth: [f32; 2],
    pub particles: Vec<Particle>,
    pub material: Material,
    /// The GS `ALPHA` register when blending is on (`None`: opaque). The
    /// effects use forms [`crate::items::Blend`] does not have (a fixed
    /// factor), so the raw register goes to the fx pipeline.
    pub gs_alpha: Option<u64>,
}

/// A screen-space vertex: GS coordinates (offset included, 1/16 pixel
/// steps), raw GS Z, `S T Q` (texel coordinates times Q, as the GS
/// interpolates them) and colour.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct FxVertex {
    pub xy: [f32; 2],
    pub z: f32,
    pub q: f32,
    pub st: [f32; 2],
    pub rgba: [u8; 4],
    /// GS fog value F (0..255; 255 = no fog), when the draw is fogged.
    pub fog: f32,
}

/// Everything one hooked call hands over.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FxDraw {
    Particles(ParticleDraw),
    /// Already expanded triangles (three vertices each) with their material
    /// and camera (the camera is only used for the view changes).
    Triangles { camera: Camera, material: Material, gs_alpha: Option<u64>, verts: Vec<FxVertex> },
    /// A triangle strip in world space as the stage-family programs take
    /// it (blood decals: program 0x40c4e0), expanded with the camera.
    Strip(StripDraw),
    /// Screen-space triangles the game projected on the EE itself (the
    /// combat effects of `classEFFECT`), with the GS write state the
    /// [`FxDraw::Triangles`] form has no room for.
    Screen(ScreenDraw),
    /// A fire's smoke as lit balls ([`crate::smoke`]); it has no triangles
    /// of its own (`prep_more` makes them).
    Smoke(crate::smoke::SmokeDraw),
}

/// See [`FxDraw::Screen`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScreenDraw {
    /// Unused (the vertices are already on screen); kept so every draw has
    /// one.
    pub camera: Camera,
    pub material: Material,
    pub gs_alpha: Option<u64>,
    /// `FRAME.FBMSK` masks the alpha channel: colour only.
    pub color_only: bool,
    /// As [`StripDraw::alpha_rgb_only`].
    pub alpha_rgb_only: Option<u8>,
    /// `TEST` alpha GEQUAL this with `AFAIL = FB_ONLY` and depth written:
    /// every pixel gets its colour, only passing ones their depth.
    #[serde(default)]
    pub depth_on_pass: Option<u8>,
    /// Texture coordinates are texels times Q.
    pub verts: Vec<FxVertex>,
}

/// One vertex of a [`StripDraw`], as the game uploads it.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct StripVertex {
    pub pos: [f32; 3],
    /// S, T in 4.12 fixed point (normalized texture coordinates).
    pub st: [u16; 2],
    /// R, G, B and the flag byte, which is also the alpha (bit 1: no
    /// triangle ends at this vertex).
    pub rgbf: [u8; 4],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StripDraw {
    pub camera: Camera,
    pub material: Material,
    pub gs_alpha: Option<u64>,
    /// `TEST` alpha GEQUAL this with `AFAIL = RGB_ONLY`: every pixel gets
    /// its colour, only passing ones their alpha.
    pub alpha_rgb_only: Option<u8>,
    /// The full-clipping program (0x40c4f0): triangles crossing the guard
    /// band are clipped to it (unfogged, as its fan primitive clears FGE)
    /// instead of dropped.
    pub clip: bool,
    pub verts: Vec<StripVertex>,
}

impl FxDraw {
    pub fn camera_mut(&mut self) -> &mut Camera {
        match self {
            FxDraw::Particles(p) => &mut p.camera,
            FxDraw::Triangles { camera, .. } => camera,
            FxDraw::Strip(d) => &mut d.camera,
            FxDraw::Screen(d) => &mut d.camera,
            FxDraw::Smoke(d) => &mut d.camera,
        }
    }

    pub fn camera(&self) -> Camera {
        match self {
            FxDraw::Particles(p) => p.camera,
            FxDraw::Triangles { camera, .. } => *camera,
            FxDraw::Strip(d) => d.camera,
            FxDraw::Screen(d) => d.camera,
            FxDraw::Smoke(d) => d.camera,
        }
    }

    pub fn material(&self) -> Material {
        match self {
            FxDraw::Particles(p) => p.material,
            FxDraw::Triangles { material, .. } => *material,
            FxDraw::Strip(d) => d.material,
            FxDraw::Screen(d) => d.material,
            FxDraw::Smoke(d) => d.material,
        }
    }

    /// See [`StripDraw::alpha_rgb_only`].
    pub fn alpha_rgb_only(&self) -> Option<u8> {
        match self {
            FxDraw::Strip(d) => d.alpha_rgb_only,
            FxDraw::Screen(d) => d.alpha_rgb_only,
            _ => None,
        }
    }

    /// See [`ScreenDraw::depth_on_pass`].
    pub fn depth_on_pass(&self) -> Option<u8> {
        match self {
            FxDraw::Screen(d) => d.depth_on_pass,
            _ => None,
        }
    }

    /// Only the colour channels are written (`FRAME.FBMSK` = alpha).
    pub fn color_only(&self) -> bool {
        matches!(self, FxDraw::Screen(d) if d.color_only)
    }

    /// Texture coordinates are normalized (STQ) rather than texels (UV).
    pub fn normalized_st(&self) -> bool {
        matches!(self, FxDraw::Strip(_))
    }

    pub fn gs_alpha(&self) -> Option<u64> {
        match self {
            FxDraw::Particles(p) => p.gs_alpha,
            FxDraw::Triangles { gs_alpha, .. } => *gs_alpha,
            FxDraw::Strip(d) => d.gs_alpha,
            FxDraw::Screen(d) => d.gs_alpha,
            FxDraw::Smoke(_) => None,
        }
    }

    pub fn material_mut(&mut self) -> &mut Material {
        match self {
            FxDraw::Particles(p) => &mut p.material,
            FxDraw::Triangles { material, .. } => material,
            FxDraw::Strip(d) => &mut d.material,
            FxDraw::Screen(d) => &mut d.material,
            FxDraw::Smoke(d) => &mut d.material,
        }
    }

    /// Ground decals (blood strips and the game's projected blood pools):
    /// drawn as PC decals ([`decal_params`]).
    pub fn is_decal(&self) -> bool {
        // Screen draws that write depth where the texture is solid are the
        // blood pools; the rest (sword trails, sparks) stay as they are.
        matches!(self, FxDraw::Strip(_)) || matches!(self, FxDraw::Screen(d) if d.depth_on_pass.is_some())
    }

    /// Its triangles in screen space (GS coordinates).
    pub fn triangles(&self, out: &mut Vec<FxVertex>) {
        match self {
            FxDraw::Particles(p) => particle_triangles(p, out),
            FxDraw::Triangles { verts, .. } => out.extend_from_slice(verts),
            FxDraw::Strip(d) => strip_triangles(d, out),
            FxDraw::Screen(d) => out.extend_from_slice(&d.verts),
            FxDraw::Smoke(_) => {}
        }
    }
}

/// The item: one particle header, one decal or one water surface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FxSet {
    /// The game object (header, decal part, surface) for traces.
    pub instance: u32,
    pub draws: Vec<FxDraw>,
    pub target: TargetKey,
}

type V4 = [f32; 4];

/// `ACC = m[o0]*s[o0]; ACC += m[o1]*s[o1] ...` as the VU chains it.
fn chain(m: &Mat4, s: V4, order: [usize; 4]) -> V4 {
    let mut acc = [0.0f32; 4];
    for l in 0..4 {
        acc[l] = m[order[0]][l] * s[order[0]];
    }
    for &c in &order[1..] {
        for l in 0..4 {
            acc[l] = m[c][l].mul_add(s[c], acc[l]);
        }
    }
    acc
}

const W_FIRST: [usize; 4] = [3, 0, 1, 2];
const X_FIRST: [usize; 4] = [0, 1, 2, 3];

/// `CLIPw.xyz`: any flag set means outside the guard band.
fn outside(k: V4) -> bool {
    let w = k[3].abs();
    k[..3].iter().any(|&x| x > w || x < -w)
}

fn rot3(b: &Mat4, d: V4) -> V4 {
    let mut r = [0.0; 4];
    for l in 0..4 {
        r[l] = b[2][l].mul_add(d[2], b[1][l].mul_add(d[1], b[0][l] * d[0]));
    }
    r
}

fn corner(dir: V4, size: f32, p: V4) -> V4 {
    [p[0] + dir[0] * size, p[1] + dir[1] * size, p[2] + dir[2] * size, 1.0]
}

/// `FTOI4` then back: positions in 1/16 pixel steps.
fn fix4(x: f32) -> f32 {
    (x * 16.0).trunc() / 16.0
}

/// The depth-offset Z of modes 1 and 3 (see `sor-vu1` `particles.rs`).
fn depth_offset(ws: &Mat4, c: V4, param: f32, k: [f32; 2]) -> f32 {
    let mut acc = [0.0f32; 4];
    for l in 2..4 {
        acc[l] = ws[2][l].mul_add(c[2], ws[1][l].mul_add(c[1], ws[0][l] * c[0]));
    }
    let z = k[0].mul_add(param, acc[2]) + ws[3][2];
    let w = k[1].mul_add(param, acc[3]) + ws[3][3];
    z / w
}

fn vert(s: V4, q: f32, z: f32, st: [f32; 2], rgba: [u8; 4]) -> FxVertex {
    FxVertex {
        xy: [fix4(s[0] * q), fix4(s[1] * q)],
        z: z.max(0.0).trunc(),
        q: 1.0,
        st,
        rgba,
        fog: 255.0,
    }
}

/// The particle program (0x40c500) on the CPU: two triangles per particle
/// that the program would have drawn, none for one it rejected (a corner
/// outside the guard band).
pub fn particle_triangles(d: &ParticleDraw, out: &mut Vec<FxVertex>) {
    let (ws, wc, b) = (&d.camera.ws, &d.camera.wc, &d.billboard);
    let param = d.param as f32;
    let uvf = |x: u16| (x & 0x3fff) as f32 / 16.0;
    match d.mode {
        0 | 1 => {
            let c0 = rot3(b, [-1.0, -1.0, 0.0, 1.0]);
            let c1 = rot3(b, [1.0, 1.0, 0.0, 1.0]);
            for p in &d.particles {
                let a = corner(c0, p.pos[3], p.pos);
                let bb = corner(c1, p.pos[3], p.pos);
                if outside(chain(wc, a, X_FIRST)) || outside(chain(wc, bb, X_FIRST)) {
                    continue;
                }
                let sa = chain(ws, a, if d.mode == 1 { X_FIRST } else { W_FIRST });
                let sb = chain(ws, bb, W_FIRST);
                let q = 1.0 / sa[3];
                // A GS sprite takes its Z from the second vertex.
                let z = if d.mode == 1 { depth_offset(ws, a, param, d.depth) } else { sb[2] * q };
                let (u0, v0, u1, v1) = (uvf(p.uv[0]), uvf(p.uv[1]), uvf(p.uv[2]), uvf(p.uv[3]));
                let va = vert(sa, q, z, [u0, v0], p.rgba);
                let vb = vert(sb, q, z, [u1, v1], p.rgba);
                let vc = FxVertex { xy: [vb.xy[0], va.xy[1]], st: [u1, v0], ..va };
                let vd = FxVertex { xy: [va.xy[0], vb.xy[1]], st: [u0, v1], ..va };
                out.extend_from_slice(&[va, vc, vd, vc, vb, vd]);
            }
        }
        _ => {
            for p in &d.particles {
                let size = p.pos[3] * std::f32::consts::SQRT_2;
                let d1 = [p.rot[0] as f32 / 32768.0, p.rot[1] as f32 / 32768.0, 0.0, 1.0];
                let d0 = [d1[1], -d1[0], 0.0, 1.0];
                let d2 = [-d1[0], -d1[1], 0.0, -1.0];
                let d3 = [-d0[0], -d0[1], 0.0, -1.0];
                let c = [d0, d1, d2, d3].map(|dd| corner(rot3(b, dd), size, p.pos));
                if c.iter().any(|&ck| outside(chain(wc, ck, W_FIRST))) {
                    continue;
                }
                let s0 = chain(ws, c[0], if d.mode == 3 { X_FIRST } else { W_FIRST });
                let s = [s0, chain(ws, c[1], W_FIRST), chain(ws, c[2], W_FIRST), chain(ws, c[3], W_FIRST)];
                // The program divides every corner by the first one's w.
                let q = 1.0 / s0[3];
                let zo = (d.mode == 3).then(|| depth_offset(ws, c[0], param, d.depth));
                let (u0, v0, u1, v1) = (uvf(p.uv[0]), uvf(p.uv[1]), uvf(p.uv[2]), uvf(p.uv[3]));
                let st = [[u0, v0], [u1, v0], [u0, v1], [u1, v1]];
                let v: Vec<FxVertex> =
                    (0..4).map(|k| vert(s[k], q, zo.unwrap_or(s[k][2] * q), st[k], p.rgba)).collect();
                // A strip: (0 1 2) then (1 2 3).
                out.extend_from_slice(&[v[0], v[1], v[2], v[1], v[2], v[3]]);
            }
        }
    }
}

/// The blood-decal program (0x40c4e0, no clipping) on the CPU: a strip
/// where vertex k closes the triangle (k-2, k-1, k) unless its flag byte
/// has bit 1 or one of the three is outside the guard band.
pub fn strip_triangles(d: &StripDraw, out: &mut Vec<FxVertex>) {
    let (ws, wc, fs) = (&d.camera.ws, &d.camera.wc, d.camera.fog_scale);
    let screen = |p: V4, st: [f32; 2], rgba: [u8; 4], fogged: bool| {
        let sc = chain(ws, p, W_FIRST);
        let q = 1.0 / sc[3];
        let fog = (fs * sc[2] * q).min(255.0);
        let f = (((fog * 16.0).trunc() as i32) >> 4) & 0xff;
        FxVertex {
            xy: [fix4(sc[0] * q), fix4(sc[1] * q)],
            z: (sc[2] * q).max(0.0).trunc(),
            q,
            st,
            rgba,
            fog: if fogged { f as f32 } else { -1.0 },
        }
    };
    let mut win: [FxVertex; 3] = [FxVertex::default(); 3];
    let mut recs: [Rec; 3] = [[0.0; REC]; 3];
    let mut bits = [0u32; 3];
    for (k, v) in d.verts.iter().enumerate() {
        let p = [v.pos[0], v.pos[1], v.pos[2], 1.0];
        let kc = chain(wc, p, X_FIRST);
        let st = [v.st[0] as f32 / 4096.0, v.st[1] as f32 / 4096.0];
        win = [win[1], win[2], screen(p, st, v.rgbf, true)];
        let c = v.rgbf.map(|x| x as f32);
        recs = [recs[1], recs[2], [kc[0], kc[1], kc[2], kc[3], p[0], p[1], p[2], c[0], c[1], c[2], c[3], st[0], st[1]]];
        bits = [bits[1], bits[2], clip_flags(kc)];
        if k < 2 || v.rgbf[3] & 2 != 0 {
            continue;
        }
        let in_front = recs.iter().all(|r| r[3] >= NEAR_W);
        if bits.iter().all(|&b| b == 0) && (in_front || guard_drop()) {
            out.extend_from_slice(&win);
        } else if guard_drop() {
            if d.clip && bits[0] & bits[1] & bits[2] == 0 {
                fan_out(out, &clip_polygon(&recs), false, &screen);
            }
        } else if bits[0] & bits[1] & bits[2] == 0 {
            // The PS2 programs drop a triangle with a corner outside the
            // guard band (0x40c4e0) or clip it to the band (0x40c4f0), and
            // the band test takes |w|, so a corner behind the eye can pass
            // and be drawn stretched. Near the camera (a decal under the
            // player, a wide field of view) big decals came out cut into
            // wedges, and which wedges went changed with every camera move
            // and in-between frame: the blood flickered. Here only the part
            // behind the eye is cut off; the rasteriser clips the rest.
            fan_out(out, &clip_near(&recs), !d.clip, &screen);
        }
    }
}

/// The clipped polygon `poly` as a fan of screen triangles.
fn fan_out(out: &mut Vec<FxVertex>, poly: &[Rec], fogged: bool, screen: &dyn Fn(V4, [f32; 2], [u8; 4], bool) -> FxVertex) {
    let fan: Vec<FxVertex> = poly
        .iter()
        .map(|r| {
            let rgba = [r[7], r[8], r[9], r[10]].map(|x| x.clamp(0.0, 255.0) as u8);
            screen([r[4], r[5], r[6], 1.0], [r[11], r[12]], rgba, fogged)
        })
        .collect();
    for i in 1..fan.len().saturating_sub(1) {
        out.extend_from_slice(&[fan[0], fan[i], fan[i + 1]]);
    }
}

/// `SOR_BLOOD_GUARD_DROP=1`: blood decals drop (or band-clip) triangles
/// by the PS2 programs' guard-band test (the old look).
fn guard_drop() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_BLOOD_GUARD_DROP").is_ok_and(|v| v.trim() == "1"))
}

/// Nearest clip-space w kept by [`clip_near`] (world units in front of
/// the eye).
const NEAR_W: f32 = 1.0;

/// The triangle with the part closer than [`NEAR_W`] (and behind the eye)
/// cut off; every attribute interpolated in clip space.
fn clip_near(tri: &[Rec; 3]) -> Vec<Rec> {
    let mut out = Vec::with_capacity(4);
    for e in 0..3 {
        let (p, q) = (tri[e], tri[(e + 1) % 3]);
        let (dp, dq) = (p[3] - NEAR_W, q[3] - NEAR_W);
        if dp >= 0.0 {
            out.push(p);
        }
        if (dp >= 0.0) != (dq >= 0.0) {
            let t = dp / (dp - dq);
            let mut r = [0.0; REC];
            for l in 0..REC {
                r[l] = (q[l] - p[l]) * t + p[l];
            }
            out.push(r);
        }
    }
    out
}

/// A clipper record: clip-space position, world position, colour, S T.
const REC: usize = 13;
type Rec = [f32; REC];

/// `CLIPw` flags: bit 2c set when component c > w, bit 2c+1 when < -w.
fn clip_flags(k: V4) -> u32 {
    let w = k[3].abs();
    let mut b = 0;
    for i in 0..3 {
        if k[i] > w {
            b |= 1 << (2 * i);
        }
        if k[i] < -w {
            b |= 1 << (2 * i + 1);
        }
    }
    b
}

/// The VU clipper's six passes (-z, +z, -x, +x, -y, +y), every attribute
/// interpolated in clip space.
fn clip_polygon(tri: &[Rec; 3]) -> Vec<Rec> {
    const PASSES: [(u32, usize, f32); 6] = [(5, 2, -1.0), (4, 2, 1.0), (1, 0, -1.0), (0, 0, 1.0), (3, 1, -1.0), (2, 1, 1.0)];
    let mut src: Vec<Rec> = tri.to_vec();
    for &(bit, c, s) in &PASSES {
        let mut dst = Vec::with_capacity(src.len() + 2);
        for e in 0..src.len() {
            let (p, q) = (src[e], src[(e + 1) % src.len()]);
            let pout = clip_flags([p[0], p[1], p[2], p[3]]) & (1 << bit) != 0;
            let qout = clip_flags([q[0], q[1], q[2], q[3]]) & (1 << bit) != 0;
            let cut = || {
                let dp = p[c] - p[3] * s;
                let dq = q[c] - q[3] * s;
                let t = (dp / (dq - dp)).abs();
                let mut r = [0.0; REC];
                for l in 0..REC {
                    r[l] = (q[l] - p[l]) * t + p[l];
                }
                r
            };
            match (pout, qout) {
                (true, false) => dst.push(cut()),
                (true, true) => {}
                (false, true) => {
                    dst.push(p);
                    dst.push(cut());
                }
                (false, false) => dst.push(p),
            }
        }
        if dst.is_empty() {
            return dst;
        }
        src = dst;
    }
    src
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam() -> Camera {
        let id: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        // Screen: x*10 + 2048, y*10 + 2048, z = 100.
        let ws: Mat4 = [[10.0, 0.0, 0.0, 0.0], [0.0, 10.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0], [2048.0, 2048.0, 100.0, 1.0]];
        let wc: Mat4 = [[0.1, 0.0, 0.0, 0.0], [0.0, 0.1, 0.0, 0.0], [0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let _ = id;
        Camera { wc, ws, offset: [0.0; 2], fog_scale: 0.0 }
    }

    fn draw(mode: u8, pos: [f32; 4]) -> ParticleDraw {
        let id: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        ParticleDraw {
            camera: cam(),
            billboard: id,
            mode,
            param: 0,
            depth: [0.0; 2],
            particles: vec![Particle { pos, rot: [0, 0x7fff], uv: [0, 0, 256, 256], rgba: [0x80; 4] }],
            material: Material::default(),
            gs_alpha: None,
        }
    }

    #[test]
    fn sprite_covers_its_size_and_uv_cell() {
        let mut v = Vec::new();
        particle_triangles(&draw(0, [1.0, 2.0, 0.0, 0.5]), &mut v);
        assert_eq!(v.len(), 6);
        let xs: Vec<f32> = v.iter().map(|x| x.xy[0]).collect();
        let ys: Vec<f32> = v.iter().map(|x| x.xy[1]).collect();
        assert_eq!(xs.iter().cloned().fold(f32::MAX, f32::min), 2048.0 + 5.0);
        assert_eq!(xs.iter().cloned().fold(f32::MIN, f32::max), 2048.0 + 15.0);
        assert_eq!(ys.iter().cloned().fold(f32::MIN, f32::max), 2048.0 + 25.0);
        assert!(v.iter().all(|x| x.z == 100.0));
        assert_eq!(v[0].st, [0.0, 0.0]);
        assert_eq!(v[4].st, [16.0, 16.0]);
    }

    fn strip(clip: bool, xs: [f32; 3]) -> StripDraw {
        StripDraw {
            camera: cam(),
            material: Material::default(),
            gs_alpha: None,
            alpha_rgb_only: None,
            clip,
            verts: xs.iter().enumerate().map(|(i, &x)| StripVertex { pos: [x, i as f32, 0.0], st: [0, 0], rgbf: [0x80, 0, 0, 0x80] }).collect(),
        }
    }

    #[test]
    fn blood_strip_crossing_the_guard_band_is_drawn_not_dropped() {
        // Guard band: |x * 0.1| <= 1, so x = 20 is outside.
        let mut v = Vec::new();
        strip_triangles(&strip(false, [0.0, 1.0, 20.0]), &mut v);
        assert_eq!(v.len(), 3, "drawn whole (nothing behind the eye)");
        assert_eq!(v[2].xy[0], 2048.0 + 200.0);
        // Wholly outside on one side: still skipped.
        v.clear();
        strip_triangles(&strip(false, [15.0, 16.0, 20.0]), &mut v);
        assert!(v.is_empty());
    }

    #[test]
    fn clip_near_cuts_the_part_behind_the_eye() {
        let r = |w: f32| {
            let mut x = [0.0; REC];
            x[3] = w;
            x[4] = w;
            x
        };
        let poly = clip_near(&[r(5.0), r(-5.0), r(5.0)]);
        assert_eq!(poly.len(), 4);
        assert!(poly.iter().all(|p| p[3] >= NEAR_W - 1e-4));
        assert!(clip_near(&[r(-1.0), r(-2.0), r(0.5)]).is_empty());
    }

    #[test]
    fn rejected_outside_the_guard_band() {
        let mut v = Vec::new();
        particle_triangles(&draw(0, [20.0, 0.0, 0.0, 0.5]), &mut v);
        assert!(v.is_empty());
        particle_triangles(&draw(2, [20.0, 0.0, 0.0, 0.5]), &mut v);
        assert!(v.is_empty());
    }

    #[test]
    fn rotated_quad_corners_are_size_times_root_two_away() {
        let mut v = Vec::new();
        particle_triangles(&draw(2, [0.0, 0.0, 0.0, 1.0]), &mut v);
        assert_eq!(v.len(), 6);
        // rot = (0, ~1): d1 = (0, 1) so corner 1 is straight up (y + size*sqrt2).
        let up = v[1].xy;
        assert!((up[0] - 2048.0).abs() < 0.1, "{up:?}");
        assert!((up[1] - (2048.0 + 10.0 * std::f32::consts::SQRT_2)).abs() < 0.1, "{up:?}");
    }
}

/// How a ground decal is drawn on PC (`fx.wgsl` `pull`): `[dz/dq, lift,
/// alpha floor, 1]`, or zeros for the PS2 way.
///
/// The PS2 drew the ground and its blood with the same integer depth maths,
/// so blood lay exactly on the ground. On PC the ground's depth comes from
/// the GPU and the blood's from the CPU, a hair apart, so the ground cut
/// splats along straight lines and they flickered as the camera moved. A
/// decal is now lifted `lift` world units toward the eye in depth only
/// (its place on screen and its texture stay), so the ground under it can
/// never win, while anything standing on it (feet, bodies) still covers it.
/// The texture's faintest texels (below `alpha floor`, of 128) are left
/// out: on the PS2's soft sand they were invisible, on detailed ground they
/// showed as a lighter haze around each splat.
///
/// `dz/dq`: GS depth is linear in Q (1 / view depth) for one camera, and
/// the slope comes from the decal's own vertices (least squares). Too
/// little spread in Q (a decal seen flat on, far away) gives none, and the
/// decal is drawn the PS2 way. `SOR_DECALS=ps2` draws all the PS2 way;
/// `SOR_DECAL_TUNE=lift,floor` (defaults 16, 6).
pub fn decal_params(verts: &[FxVertex]) -> [f32; 4] {
    let (lift, floor) = decal_tuning();
    if lift <= 0.0 && floor <= 0.0 {
        return [0.0; 4];
    }
    let n = verts.len() as f64;
    if n < 3.0 {
        return [0.0; 4];
    }
    let (mut sq, mut sz, mut sqq, mut sqz) = (0f64, 0f64, 0f64, 0f64);
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for v in verts {
        let (q, z) = (v.q as f64, v.z as f64);
        sq += q;
        sz += z;
        sqq += q * q;
        sqz += q * z;
        lo = lo.min(v.q);
        hi = hi.max(v.q);
    }
    let var = sqq - sq * sq / n;
    let slope = if hi > 0.0 && lo > 0.0 && (hi - lo) > hi * 1e-3 && var > 0.0 { ((sqz - sq * sz / n) / var) as f32 } else { 0.0 };
    if !slope.is_finite() {
        return [0.0, 0.0, floor, 1.0];
    }
    [slope, if slope != 0.0 { lift } else { 0.0 }, floor, 1.0]
}

fn decal_tuning() -> (f32, f32) {
    static T: std::sync::OnceLock<(f32, f32)> = std::sync::OnceLock::new();
    *T.get_or_init(|| {
        if std::env::var("SOR_DECALS").is_ok_and(|v| matches!(v.trim(), "ps2" | "old" | "0" | "off")) {
            return (0.0, 0.0);
        }
        let mut t = (16.0, 6.0);
        if let Ok(v) = std::env::var("SOR_DECAL_TUNE") {
            let p: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if let Some(&a) = p.first() {
                t.0 = a;
            }
            if let Some(&b) = p.get(1) {
                t.1 = b;
            }
        }
        t
    })
}
