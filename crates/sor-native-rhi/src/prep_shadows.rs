//! Shared preparation for planar shadows (`Item::Shadows`), drawn as
//! `sor_native::backend::shadow` draws them: receivers from the target's
//! alpha tags, the casters (the model pipeline's vertex stage, `fs_mask`)
//! into a mask, the factor, then a multiply of the target's colour. API
//! modules record the four passes.

use bytemuck::{Pod, Zeroable};
use sor_native::items::{DepthTest, PlanarShadows};

use crate::{Prep, Rec, Target};

/// The shader, shared with the wgpu backend.
pub const SHADOW_WGSL: &str = include_str!("../../sor-native/src/backend/shadow.wgsl");

/// `shadow.wgsl`'s `Params`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
pub struct ShadowParams {
    /// x: colour scale where shadowed; yz: one GS pixel in target pixels;
    /// w: 1 = sharp edges.
    pub scale: [f32; 4],
    /// Shadow map: GS screen point (x, y, z, 1) to world (homogeneous).
    pub inv_scene: [[f32; 4]; 4],
    /// Shadow map: world point to (u, v, depth, 1) of the casters' map
    /// (u, v 0..1 across it, depth 0 at the light's end).
    pub light: [[f32; 4]; 4],
    /// x: 1 = shadow map, 0 = planar; y: depth scale (depth buffer value
    /// per GS z); zw: the screen's `XYOFFSET` (GS pixels).
    pub map: [f32; 4],
    /// x, y: the map's world size across and down; z: its depth range
    /// (world); w: debug view (`SOR_SHADOW_MAP_DEBUG`, 0 = off).
    pub map2: [f32; 4],
    /// The direction to the light (world, unit), w 0.
    pub to_light: [f32; 4],
}

/// One caster's pipeline: mask channel, whether it also marks receivers,
/// and whether it is depth tested (GEQUAL, never written). `map`: drawn
/// from the light into the shadow map (its depth kept by a MIN blend in
/// the group's channel, no depth test).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CasterKey {
    pub group: u8,
    pub everywhere: bool,
    pub depth_test: bool,
    pub map: bool,
}

/// Character shadows from a shadow map (casters drawn from the light,
/// every screen pixel facing the light looked up in it), not the PS2's
/// flattened casters on alpha-tagged ground. `SOR_SHADOW_MAP=0`: planar as
/// before.
pub fn shadow_map_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_SHADOW_MAP").map_or(true, |v| v.trim() != "0"))
}

/// `SOR_SHADOW_MAP_DEBUG`: 1 world height bands, 2 hard map test, 3
/// normals, 4 the map itself (the factor pass shows it instead).
fn map_debug() -> f32 {
    static D: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *D.get_or_init(|| std::env::var("SOR_SHADOW_MAP_DEBUG").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0))
}

type M4 = [[f32; 4]; 4];

/// Column-major (`m[column][row]`), as the shaders read it.
fn apply(m: &M4, v: [f32; 4]) -> [f32; 4] {
    let mut o = [0.0; 4];
    for (c, col) in m.iter().enumerate() {
        for r in 0..4 {
            o[r] += col[r] * v[c];
        }
    }
    o
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm(a: [f32; 3]) -> Option<[f32; 3]> {
    let l = dot3(a, a).sqrt();
    (l > 1e-6 && l.is_finite()).then(|| [a[0] / l, a[1] / l, a[2] / l])
}

/// Inverse of a column-major 4x4 (None when singular).
pub fn invert(m: &M4) -> Option<M4> {
    // Row-major copy, Gauss-Jordan with partial pivoting in f64.
    let mut a = [[0f64; 8]; 4];
    for r in 0..4 {
        for c in 0..4 {
            a[r][c] = m[c][r] as f64;
        }
        a[r][4 + r] = 1.0;
    }
    for col in 0..4 {
        let piv = (col..4).max_by(|&x, &y| a[x][col].abs().total_cmp(&a[y][col].abs()))?;
        if a[piv][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, piv);
        let d = a[col][col];
        for k in 0..8 {
            a[col][k] /= d;
        }
        for r in 0..4 {
            if r != col {
                let f = a[r][col];
                if f != 0.0 {
                    for k in 0..8 {
                        a[r][k] -= f * a[col][k];
                    }
                }
            }
        }
    }
    let mut o = [[0f32; 4]; 4];
    for r in 0..4 {
        for c in 0..4 {
            o[c][r] = a[r][4 + c] as f32;
        }
    }
    Some(o)
}

/// The world point a joint matrix puts the joint's origin at.
fn origin(j: &M4) -> [f32; 3] {
    [j[3][0], j[3][1], j[3][2]]
}

/// Direction to the light from a flattening matrix (`x - flatten(x)`
/// points from a point's shadow back to it).
fn to_light(flatten: &M4, near: [f32; 3]) -> Option<[f32; 3]> {
    for lift in [0.0f32, 50.0, 500.0] {
        let p = [near[0], near[1] + lift, near[2], 1.0];
        let s = apply(flatten, p);
        if s[3].abs() < 1e-9 {
            continue;
        }
        let d = [p[0] - s[0] / s[3], p[1] - s[1] / s[3], p[2] - s[2] / s[3]];
        if let Some(n) = norm(d) {
            return Some(n);
        }
    }
    None
}

/// The light's view of the casters: (world to (u, v, depth, 1) of the
/// map, the map's world size across, down and deep, direction to the
/// light). The box fits every caster's joints plus a margin for the
/// meshes around them (limbs, weapons).
fn light_view(s: &PlanarShadows) -> Option<(M4, [f32; 3], [f32; 3])> {
    let first = s.casters.first()?;
    let mut pts: Vec<[f32; 3]> = Vec::new();
    let mut extent = 0f32;
    for c in &s.casters {
        let js: Vec<[f32; 3]> = c.draw.joints.iter().map(origin).filter(|p| p.iter().all(|v| v.is_finite())).collect();
        if let (Some(a), Some(b)) = (
            js.iter().copied().reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])]),
            js.iter().copied().reduce(|a, b| [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])]),
        ) {
            extent = extent.max(((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt());
        }
        pts.extend(js);
    }
    if pts.is_empty() {
        return None;
    }
    let n = pts.len() as f32;
    let mean = pts.iter().fold([0.0; 3], |a, p| [a[0] + p[0] / n, a[1] + p[1] / n, a[2] + p[2] / n]);
    let l = to_light(&first.flatten, mean)?;
    let refv = if l[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let u = norm(cross(refv, l))?;
    let v = cross(l, u);
    let pad = (0.6 * extent).max(1e-3);
    let (mut u0, mut u1, mut v0, mut v1, mut l0, mut l1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for p in &pts {
        let (a, b, c) = (dot3(*p, u), dot3(*p, v), dot3(*p, l));
        u0 = u0.min(a);
        u1 = u1.max(a);
        v0 = v0.min(b);
        v1 = v1.max(b);
        l0 = l0.min(c);
        l1 = l1.max(c);
    }
    // Square texels: the wider side sets both.
    let (u0, u1, v0, v1) = (u0 - pad, u1 + pad, v0 - pad, v1 + pad);
    let side = (u1 - u0).max(v1 - v0);
    let (cu, cv) = (0.5 * (u0 + u1), 0.5 * (v0 + v1));
    let (u0, v0) = (cu - 0.5 * side, cv - 0.5 * side);
    // Depth: from just above the highest caster down past the ground
    // below the lowest (receivers further down read as 1).
    let top = l1 + pad;
    let deep = (top - (l0 - 4.0 * pad)).max(1e-3);
    let m: M4 = [
        [u[0] / side, v[0] / side, -l[0] / deep, 0.0],
        [u[1] / side, v[1] / side, -l[1] / deep, 0.0],
        [u[2] / side, v[2] / side, -l[2] / deep, 0.0],
        [-u0 / side, -v0 / side, top / deep, 1.0],
    ];
    if sor_fast::env::var_os("SOR_SHADOW_MAP_LOG").is_some() {
        let mut seen: Vec<[f32; 3]> = Vec::new();
        for c in &s.casters {
            if let Some(d) = to_light(&c.flatten, mean) {
                if !seen.iter().any(|x| dot3(*x, d) > 0.999) {
                    seen.push(d);
                }
            }
        }
        eprintln!("shadow map: light dirs {seen:?}");
        eprintln!(
            "shadow map: {} casters, {} joints, extent {extent:.1}, side {side:.1}, deep {deep:.1}, to light {l:?}, mean {mean:?}",
            s.casters.len(),
            pts.len()
        );
    }
    Some((m, [side, side, deep], l))
}

/// The casters' camera for drawing into the map: the model vertex stage
/// turns `ws` into the target's GS pixels (map u, v times its GS size)
/// and depth (z times `zscale`); `wc` keeps the map's box inside clip.
fn map_camera(light: &M4, gs: [f32; 2], zscale: f32) -> sor_native::items::Camera {
    let mut ws = *light;
    let mut wc = *light;
    for col in 0..4 {
        ws[col][0] = light[col][0] * gs[0];
        ws[col][1] = light[col][1] * gs[1];
        ws[col][2] = light[col][2] / zscale;
        // Clip: 2x - 1 on x, y, z (w is 1).
        wc[col][0] = 2.0 * light[col][0] - light[col][3];
        wc[col][1] = 2.0 * light[col][1] - light[col][3];
        wc[col][2] = 2.0 * light[col][2] - light[col][3];
    }
    sor_native::items::Camera { wc, ws, offset: [0.0; 2], fog_scale: 0.0 }
}

/// A shadow item ready for an API module.
pub struct ShadowPrepared {
    pub params: ShadowParams,
    /// Model records (their `pipe` is unused: casters draw with their own
    /// pipelines) and their caster pipelines, in order.
    pub casters: Vec<(Rec, CasterKey)>,
}

impl Prep {
    /// `None`: nothing to draw (counted in `stats` when skipped).
    pub fn prepare_shadows(&mut self, t: &Target, s: &PlanarShadows) -> Option<ShadowPrepared> {
        self.stats.items += 1;
        if !t.has_depth {
            crate::skip(&mut self.stats, "shadows without a depth buffer");
            return None;
        }
        let px = t.size;
        if sor_native::items::planar_shadows_off() {
            return None;
        }
        if s.casters.is_empty() || px[0] == 0 || px[1] == 0 {
            return None;
        }
        let zscale = sor_native::reference::depth_scale(t.zpsm);
        // Shadow map: the light's view of the casters and the screen's
        // camera (every caster carries the same one).
        let map = shadow_map_on()
            .then(|| {
                let scene = s.casters.first()?.scene?;
                let inv = invert(&scene.ws)?;
                let (light, size, l) = light_view(s)?;
                Some((light, size, l, inv, scene.offset))
            })
            .flatten();
        let mut casters = Vec::with_capacity(s.casters.len());
        let mut recs = Vec::with_capacity(1);
        for c in &s.casters {
            recs.clear();
            match &map {
                Some((light, ..)) => {
                    let mut d = c.draw.clone();
                    d.camera = map_camera(light, t.gs_size, zscale);
                    self.model(&d, t, &mut recs);
                    // No screen jitter or motion in the light's view; w:
                    // `fs_mask` writes the light depth.
                    if let Some(Rec::Model { params, .. }) = recs.last_mut() {
                        params.jitter = [0.0, 0.0, 0.0, 1.0];
                        params.prev_ws = params.ws;
                    }
                }
                None => self.model(&c.draw, t, &mut recs),
            }
            if let Some(r) = recs.pop() {
                let key = CasterKey {
                    group: c.group,
                    everywhere: c.everywhere && map.is_none(),
                    depth_test: map.is_none() && c.draw.material.depth_test != DepthTest::Always,
                    map: map.is_some(),
                };
                casters.push((r, key));
            }
        }
        let scale = (128.0 - s.darkness.min(128) as f32) / 128.0;
        let id: M4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let params = ShadowParams {
            scale: [
                scale,
                px[0] as f32 / t.gs_size[0].max(1.0),
                px[1] as f32 / t.gs_size[1].max(1.0),
                sor_native::items::shadow_edge_mode_for(s),
            ],
            inv_scene: map.as_ref().map_or(id, |m| m.3),
            light: map.as_ref().map_or(id, |m| m.0),
            map: match &map {
                Some(m) => [1.0, zscale, m.4[0], m.4[1]],
                None => [0.0, zscale, 0.0, 0.0],
            },
            map2: map.as_ref().map_or([0.0; 4], |m| [m.1[0], m.1[1], m.1[2], map_debug()]),
            to_light: map.as_ref().map_or([0.0; 4], |m| [m.2[0], m.2[1], m.2[2], 0.0]),
        };
        Some(ShadowPrepared { params, casters })
    }
}
