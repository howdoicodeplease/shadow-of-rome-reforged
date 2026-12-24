//! Shared preparation for the item kinds beyond models and level geometry:
//! particles, blood decals and water (`sor_native::fx`), drawn with
//! `fx.wgsl` exactly as `sor_native::backend::fx` draws them. API modules
//! (`dx12`, `vk`) only record what this hands them.

use bytemuck::{Pod, Zeroable};
use sor_fast::HashMap;

use sor_native::decal::DecalVertex;
use sor_native::fx::{FxDraw, FxSet, FxVertex};
use sor_native::items::{DepthTest, Filter, Material, TexRef};
use sor_native::reference::depth_scale;

use crate::{Prep, Target, Tex};

/// The shader, shared with the wgpu backend.
pub const FX_WGSL: &str = include_str!("../../sor-native/src/backend/fx.wgsl");

/// `fx.wgsl`'s `Params`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
pub struct FxParams {
    pub offset_size: [f32; 4],
    pub misc: [f32; 4],
    pub flags: [u32; 4],
    pub tex_size: [f32; 4],
    pub fog: [f32; 4],
    /// Ground decals the PC way (`sor_native::fx::decal_params`).
    pub pull: [f32; 4],
}

/// `decal.wgsl`, the realistic blood decals ([`sor_native::decal`]).
pub const DECAL_WGSL: &str = include_str!("../../sor-native/src/backend/decal.wgsl");

/// `smoke.wgsl`, the realistic fire smoke ([`sor_native::smoke`]).
pub const SMOKE_WGSL: &str = include_str!("../../sor-native/src/backend/smoke.wgsl");

/// `decal.wgsl`'s `Params` (`smoke.wgsl`'s has the same size, its own
/// meaning: see [`Prep::smoke_draw`]).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
pub struct DecalParams {
    pub inv_ws: [[f32; 4]; 4],
    pub view: [f32; 4],
    pub misc: [f32; 4],
    pub eye: [f32; 4],
    pub light: [f32; 4],
    pub light_col: [f32; 4],
    pub fog: [f32; 4],
    pub tune: [f32; 4],
    pub tune2: [f32; 4],
}

/// `DecalVertex` attributes as `decal.wgsl` reads them: (location,
/// offset); formats RG32F, RG32F, four RGBA32F, RGBA8 unorm.
pub const DECAL_ATTRS: [(u32, u32); 7] = [(0, 0), (1, 8), (2, 16), (3, 32), (4, 48), (5, 64), (6, 80)];
pub const DECAL_STRIDE: u32 = std::mem::size_of::<DecalVertex>() as u32;

/// What a [`DecalRec`] draws: both read the scene depth and draw colour
/// only, with the same sets and vertex layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DecalKind {
    /// `decal.wgsl`, `dst * src`.
    Blood,
    /// `smoke.wgsl`, premultiplied over the picture.
    Smoke,
}

/// One realistic blood draw: its box corners are
/// [`FxPrepared::decal_vertices`]`[verts]`; drawn colour only with
/// `dst * src` blending and the scene depth bound (group 0 binding 1).
#[derive(Debug, Clone)]
pub struct DecalRec {
    pub kind: DecalKind,
    pub params: DecalParams,
    /// After `params` in the uniform: blood's `splats`, always
    /// `decal::SPLATS` of them (empty for smoke).
    pub splats: Vec<[f32; 4]>,
    pub tex: Tex,
    /// Group 0 binding 2: blood's second splat texture.
    pub tex2: Tex,
    pub sampler: usize,
    pub verts: usize,
}

impl DecalRec {
    /// The uniform's bytes.
    pub fn uniform(&self) -> Vec<u8> {
        [bytemuck::bytes_of(&self.params), bytemuck::cast_slice(&self.splats)].concat()
    }
}

/// Realistic blood on the ground (F1 > Display > World > Blood look).
#[derive(Debug, Default)]
pub struct BloodDecals {
    /// Projected wet-to-dry decals (else the game's flat splats).
    pub realistic: bool,
    /// Direction to the level's sun or moon (world, unit) when the game's
    /// light list gives one: the wet blood's highlight.
    pub light: Option<[f32; 3]>,
    /// Game time, seconds (splats dry as it passes).
    pub time: f32,
    /// When each splat was first and last seen (game seconds).
    ages: HashMap<(i32, i32, i32, u16, u16), (f32, f32)>,
}

impl BloodDecals {
    /// Seconds since the splat `key` was first seen.
    fn age(&mut self, key: (i32, i32, i32, u16, u16)) -> f32 {
        let now = self.time;
        let e = self.ages.entry(key).or_insert((now, now));
        e.1 = now;
        (now - e.0).max(0.0)
    }

    /// The game time now (once per frame): splats unseen for a minute are
    /// forgotten, and all of them when time went back (a load).
    pub fn set_time(&mut self, t: f32) {
        if t + 1.0 < self.time {
            self.ages.clear();
        }
        self.time = t;
        if self.ages.len() > 256 {
            self.ages.retain(|_, v| v.1 + 60.0 > t);
        }
    }
}

/// `SOR_BLOOD_TUNE=above,below,dry_from,dry_to,gloss,bump,sheen` (world
/// units, seconds, strengths); `SOR_BLOOD_DEBUG=1` shows the boxes.
fn blood_tuning() -> ([f32; 7], bool) {
    static T: std::sync::OnceLock<([f32; 7], bool)> = std::sync::OnceLock::new();
    *T.get_or_init(|| {
        let mut t = [8.0, 26.0, 45.0, 200.0, 1.0, 0.5, 0.45];
        if let Ok(v) = std::env::var("SOR_BLOOD_TUNE") {
            for (i, x) in v.split(',').enumerate().take(7) {
                if let Ok(f) = x.trim().parse::<f32>() {
                    t[i] = f;
                }
            }
        }
        (t, sor_fast::env::var("SOR_BLOOD_DEBUG").is_ok_and(|v| v.trim() == "1"))
    })
}

/// A blend factor, API-neutral.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Factor {
    Zero,
    One,
    SrcAlpha,
    OneMinusSrcAlpha,
    DstAlpha,
    OneMinusDstAlpha,
    Constant,
    OneMinusConstant,
    /// The source colour (realistic blood multiplies the picture).
    SrcColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Op {
    Add,
    ReverseSubtract,
}

/// A GS blend `((A - B) * C >> 7) + D` in fixed-function terms (colour
/// only; alpha is replaced).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FxBlend {
    pub src: Factor,
    pub dst: Factor,
    pub op: Op,
}

/// Mirrors `sor_native::backend::fx::gs_blend` (keep in step; the test
/// below pins the common forms).
pub fn gs_blend(alpha: u64) -> Option<FxBlend> {
    use Factor as F;
    let (a, b, c, d) = (
        alpha & 3,
        (alpha >> 2) & 3,
        (alpha >> 4) & 3,
        (alpha >> 6) & 3,
    );
    let (cf, one_minus_cf) = match c {
        0 => (F::SrcAlpha, F::OneMinusSrcAlpha),
        1 => (F::DstAlpha, F::OneMinusDstAlpha),
        2 => (F::Constant, F::OneMinusConstant),
        _ => return None,
    };
    let f = |src, dst, op| Some(FxBlend { src, dst, op });
    match (a, b, d) {
        (0, 1, 1) => f(cf, one_minus_cf, Op::Add),
        (0, 2, 1) => f(cf, F::One, Op::Add),
        (0, 2, 2) => f(cf, F::Zero, Op::Add),
        (2, 0, 1) => f(cf, F::One, Op::ReverseSubtract),
        (1, 0, 0) => f(one_minus_cf, cf, Op::Add),
        // (0 - Cd) * C + Cd = Cd * (1 - C): darkening (campfire smoke).
        (2, 1, 1) => f(F::Zero, one_minus_cf, Op::Add),
        (1, 2, 0) => f(F::One, cf, Op::Add),
        (1, 2, 2) => f(F::Zero, cf, Op::Add),
        (2, 0, 0) => f(one_minus_cf, F::Zero, Op::Add),
        (0, 0, 0) | (1, 1, 0) | (2, 2, 0) => f(F::One, F::Zero, Op::Add),
        (0, 0, 1) | (1, 1, 1) | (2, 2, 1) => f(F::Zero, F::One, Op::Add),
        _ => None,
    }
}

/// One fx pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FxKey {
    /// Colour writes: 0 all, 1 RGB only, 2 alpha only, 3 none (depth).
    pub mask: u8,
    pub blend: Option<FxBlend>,
    pub depth: Option<(DepthTest, bool)>,
}

/// One fx draw: `verts` is an index into [`FxPrepared::vertices`].
#[derive(Debug, Clone)]
pub struct FxRec {
    pub key: FxKey,
    pub params: FxParams,
    pub tex: Tex,
    pub sampler: usize,
    /// Blend constant (`FIX / 128`).
    pub fix: f32,
    pub verts: usize,
}

/// An fx item ready for an API module: vertex lists (each shared by the
/// draws of one GS draw's passes) and the draws in order.
#[derive(Debug, Default)]
pub struct FxPrepared {
    pub vertices: Vec<Vec<FxVertex>>,
    pub recs: Vec<FxRec>,
    /// Realistic blood: drawn after `recs`.
    pub decal_vertices: Vec<Vec<DecalVertex>>,
    pub decals: Vec<DecalRec>,
}

/// Vertex attributes of `FxVertex` as `fx.wgsl` reads them: (location,
/// byte offset); formats: 0-2 two f32, 3 four unorm8, 4 one f32.
pub const FX_ATTRS: [(u32, u32); 5] = [(0, 0), (1, 8), (2, 16), (3, 24), (4, 28)];
pub const FX_STRIDE: u32 = std::mem::size_of::<FxVertex>() as u32;

impl Prep {
    fn fx_tex(&self, m: &Material) -> Result<(Tex, [u32; 2], bool), &'static str> {
        match m.texture {
            None => Ok((Tex::Dummy, [1, 1], false)),
            Some(TexRef::Native(k)) => match self.textures.get(&k) {
                Some(&s) => Ok((Tex::Native(k), s, true)),
                None => Err("texture not available"),
            },
            _ => Err("texture not available"),
        }
    }

    /// The draws of one fx item, as `Backend::encode_fx` makes them.
    pub fn prepare_fx(&mut self, t: &Target, set: &FxSet) -> FxPrepared {
        self.stats.items += 1;
        let mut out = FxPrepared::default();
        let mut pools = Vec::new();
        for d in &set.draws {
            if let FxDraw::Smoke(sm) = d {
                if t.has_depth {
                    self.smoke_draw(t, sm, &mut out);
                }
                continue;
            }
            if self.blood_decals.realistic && t.has_depth && self.decal_draw(d, &mut pools) {
                continue;
            }
            let mut tris = Vec::new();
            d.triangles(&mut tris);
            if tris.is_empty() {
                continue;
            }
            let (blend, fix) = match d.gs_alpha() {
                None => (None, 1.0),
                Some(a) => match gs_blend(a) {
                    Some(b) => (Some(b), ((a >> 32) & 0xff) as f32 / 128.0),
                    None => {
                        crate::skip(&mut self.stats, "fx blend form");
                        continue;
                    }
                },
            };
            let mut m = d.material();
            if !t.has_depth {
                m.depth_write = false;
            }
            let (tex, size, textured) = match self.fx_tex(&m) {
                Ok(v) => v,
                Err(why) => {
                    crate::skip(&mut self.stats, why);
                    continue;
                }
            };
            let sampler = (m.filter == Filter::Linear) as usize + 2 * m.repeat as usize;
            let cam = d.camera();
            let vi = out.vertices.len();
            self.stats.triangles += tris.len() as u64 / 3;
            let dw = m.depth_write;
            let all = if d.color_only() { 1 } else { 0 };
            // SOR_FX_RGB_ONLY=old: AFAIL = RGB_ONLY draws (blood splats)
            // wrote depth from every pixel, see-through ones too.
            let new_rgb = sor_fast::env::var_os("SOR_FX_RGB_ONLY").is_none_or(|v| v != "old");
            let passes: &[(u8, Option<u8>, bool)] = match (d.alpha_rgb_only(), d.depth_on_pass()) {
                (_, Some(r)) => &[(all, None, false), (3, Some(r), dw)],
                (Some(r), _) if all == 1 && new_rgb => &[(1, None, false), (3, Some(r), dw)],
                (Some(_), _) if all == 1 => &[(1, None, dw)],
                (None, _) => &[(all, m.alpha_ref, dw)],
                // AFAIL = RGB_ONLY writes no depth either: only passing pixels
                // get theirs. (A splat's see-through background wrote depth
                // and hid the splats under it, which showed and hid as the
                // camera turned; SOR_FX_RGB_ONLY=old.)
                (Some(r), _) if new_rgb => &[(1, None, false), (2, Some(r), dw)],
                (Some(r), _) => &[(1, None, dw), (2, Some(r), dw)],
            };
            let pull = if d.is_decal() && t.has_depth { sor_native::fx::decal_params(&tris) } else { [0.0; 4] };
            let mut used = false;
            for &(mask, aref, dw) in passes {
                let params = FxParams {
                    offset_size: [cam.offset[0], cam.offset[1], t.gs_size[0], t.gs_size[1]],
                    misc: [
                        depth_scale(t.zpsm),
                        aref.map_or(-1.0, |a| a as f32),
                        self.jitter[0] + self.pixel_shift[0],
                        self.jitter[1] + self.pixel_shift[1],
                    ],
                    flags: [
                        textured as u32,
                        m.tfx as u32,
                        m.tcc as u32,
                        d.normalized_st() as u32,
                    ],
                    tex_size: [size[0] as f32, size[1] as f32, 0.0, 0.0],
                    fog: match m.fog {
                        Some(c) => [c[0] as f32, c[1] as f32, c[2] as f32, 1.0],
                        None => [0.0; 4],
                    },
                    pull,
                };
                let depth = t.has_depth.then_some((m.depth_test, dw));
                if mask == 3 && depth.is_none_or(|d| !d.1) {
                    continue;
                }
                used = true;
                out.recs.push(FxRec {
                    key: FxKey { mask, blend, depth },
                    params,
                    tex,
                    sampler,
                    fix,
                    verts: vi,
                });
            }
            if used {
                out.vertices.push(tris);
            }
        }
        for p in pools {
            self.pools_draw(t, p, &mut out);
        }
        out
    }
}

/// `SOR_SMOKE_TUNE=density,lumps,erode,shadow,churn,albedo,glow,fire`.
fn smoke_tuning() -> [f32; 8] {
    static T: std::sync::OnceLock<[f32; 8]> = std::sync::OnceLock::new();
    *T.get_or_init(|| {
        let mut t = [4.5, 0.55, 1.45, 1.9, 0.10, 0.5, 0.4, 0.6];
        if let Ok(v) = std::env::var("SOR_SMOKE_TUNE") {
            for (o, x) in t.iter_mut().zip(v.split(',')) {
                if let Ok(f) = x.trim().parse::<f32>() {
                    *o = f;
                }
            }
        }
        t
    })
}

impl Prep {
    /// Realistic fire smoke: one fire's puffs, far to near.
    fn smoke_draw(&mut self, t: &Target, d: &sor_native::smoke::SmokeDraw, out: &mut FxPrepared) {
        let (tex, _, true) = (match self.fx_tex(&d.material) {
            Ok(v) => v,
            Err(why) => return crate::skip(&mut self.stats, why),
        }) else {
            return;
        };
        let Some((rel, inv, eye)) = sor_native::smoke::eye_view(&d.camera.ws) else { return };
        let mut verts = Vec::with_capacity(d.puffs.len() * 6);
        sor_native::smoke::vertices(d, &rel, eye, &mut verts);
        if verts.is_empty() {
            return;
        }
        self.stats.triangles += verts.len() as u64 / 3;
        let k = smoke_tuning();
        let fire = [1.0, 0.56, 0.24].map(|c| c * d.fire_light * k[7]);
        let v4 = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
        // `smoke.wgsl`'s names: misc.w seconds, fire, sun_dir, sun, ambient.
        let params = DecalParams {
            inv_ws: inv,
            view: [t.gs_size[0], t.gs_size[1], d.camera.offset[0], d.camera.offset[1]],
            misc: [depth_scale(t.zpsm), self.jitter[0] + self.pixel_shift[0], self.jitter[1] + self.pixel_shift[1], d.time],
            eye: v4(fire, d.up),
            light: v4(d.sun_dir, 0.0),
            light_col: v4(d.sun, 0.0),
            fog: v4(d.ambient, 0.0),
            tune: [k[0], k[1], k[2], k[3]],
            tune2: [k[4], k[5], k[6], 0.0],
        };
        out.decals.push(DecalRec { kind: DecalKind::Smoke, params, splats: Vec::new(), tex, tex2: Tex::Dummy, sampler: 1, verts: out.decal_vertices.len() });
        out.decal_vertices.push(verts);
    }

    /// Realistic blood: a blood strip as projected decals, put with the
    /// others of its item (`false`: the draw is not one, or cannot be; it is
    /// drawn the game's way).
    fn decal_draw(&mut self, d: &FxDraw, pools: &mut Vec<Pools>) -> bool {
        let FxDraw::Strip(sd) = d else { return false };
        let Some(decals) = sor_native::decal::strip_decals(sd) else { return false };
        if decals.is_empty() {
            return true;
        }
        let m = d.material();
        let (tex, _, textured) = match self.fx_tex(&m) {
            Ok(v) => v,
            Err(_) => return false,
        };
        if !textured {
            return false;
        }
        let cam = d.camera();
        // The game's splats come in two textures, in turns: all of them
        // that share a view and fog are painted together.
        let joins = |p: &Pools| p.camera == cam && p.fog == m.fog && (p.tex.contains(&tex) || p.tex.len() < 2);
        let at = match pools.iter().position(joins) {
            Some(at) => at,
            None => {
                pools.push(Pools { camera: cam, fog: m.fog, tex: Vec::new(), splats: Vec::new() });
                pools.len() - 1
            }
        };
        let p = &mut pools[at];
        let which = p.tex.iter().position(|t| *t == tex).unwrap_or_else(|| {
            p.tex.push(tex);
            p.tex.len() - 1
        });
        p.splats.extend(decals.into_iter().map(|d| (d, which)));
        true
    }

    /// Draws an item's realistic blood.
    fn pools_draw(&mut self, t: &Target, pools: Pools, out: &mut FxPrepared) {
        let cam = pools.camera;
        let Some(inv) = sor_native::decal::invert(&cam.ws) else { return };
        let Some(eye) = sor_native::decal::eye(&inv) else { return };
        let (k, debug) = blood_tuning();
        let reach = sor_native::decal::Reach { above: k[0], below: k[1] };
        let light = self.blood_decals.light;
        let params = DecalParams {
            inv_ws: inv,
            view: [t.gs_size[0], t.gs_size[1], cam.offset[0], cam.offset[1]],
            misc: [depth_scale(t.zpsm), self.jitter[0] + self.pixel_shift[0], self.jitter[1] + self.pixel_shift[1], cam.fog_scale],
            eye: [eye[0], eye[1], eye[2], debug as u32 as f32],
            light: match light {
                Some(l) => [l[0], l[1], l[2], 1.0],
                None => [0.0; 4],
            },
            light_col: [1.0, 1.0, 1.0, k[6]],
            fog: match pools.fog {
                Some(c) => [c[0] as f32, c[1] as f32, c[2] as f32, 1.0],
                None => [0.0; 4],
            },
            tune: [k[0], k[1], k[2], k[3]],
            tune2: [k[4], k[5], 0.0, 0.0],
        };
        for splats in sor_native::decal::batches(pools.splats, reach) {
            let mut verts = Vec::with_capacity(splats.len() * 30);
            let mut rows = Vec::with_capacity(sor_native::decal::SPLATS * 5);
            let near = sor_native::decal::neighbours(&splats, reach);
            for (k, ((dec, which), near)) in splats.iter().zip(near).enumerate() {
                let age = self.blood_decals.age(dec.key());
                rows.extend(sor_native::decal::splat_params(dec, eye, age, *which));
                let from = verts.len();
                sor_native::decal::decal_box(dec, &cam.ws, eye, reach, k as f32, &mut verts);
                for v in &mut verts[from..] {
                    v.s_row = std::array::from_fn(|b| (near >> (16 * b) & 0xffff) as f32);
                }
            }
            if verts.is_empty() {
                continue;
            }
            rows.resize(sor_native::decal::SPLATS * 5, [0.0; 4]);
            self.stats.triangles += verts.len() as u64 / 3;
            let tex2 = pools.tex.get(1).copied().unwrap_or(pools.tex[0]);
            out.decals.push(DecalRec { kind: DecalKind::Blood, params, splats: rows, tex: pools.tex[0], tex2, sampler: 1, verts: out.decal_vertices.len() });
            out.decal_vertices.push(verts);
        }
    }
}

/// Blood that is painted together: the same view and fog, at most two
/// textures.
struct Pools {
    camera: sor_native::items::Camera,
    fog: Option<[u8; 3]>,
    tex: Vec<Tex>,
    /// Each splat and which of `tex` it uses.
    splats: Vec<(sor_native::decal::Decal, usize)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_gs_blends() {
        assert_eq!(
            gs_blend(0x44).map(|b| (b.src, b.dst)),
            Some((Factor::SrcAlpha, Factor::OneMinusSrcAlpha))
        );
        assert_eq!(
            gs_blend(0x80_0000_0068).map(|b| (b.src, b.dst)),
            Some((Factor::Constant, Factor::One))
        );
        assert_eq!(gs_blend(0x42).map(|b| b.op), Some(Op::ReverseSubtract));
        assert_eq!(gs_blend(0x46).map(|b| (b.src, b.dst)), Some((Factor::Zero, Factor::OneMinusSrcAlpha)));
    }

    #[test]
    fn fx_vertex_layout() {
        assert_eq!(FX_STRIDE, 32);
        assert_eq!(std::mem::size_of::<FxParams>(), 96);
        assert_eq!(DECAL_STRIDE, 96);
        assert_eq!(std::mem::size_of::<DecalParams>(), 192);
    }
}
