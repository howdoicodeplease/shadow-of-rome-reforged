//! Shared preparation for the item kinds beyond models and level geometry:
//! particles, blood decals and water (`sor_native::fx`), drawn with
//! `fx.wgsl` exactly as `sor_native::backend::fx` draws them. API modules
//! (`dx12`, `vk`) only record what this hands them.

use bytemuck::{Pod, Zeroable};
use sor_native::fx::{FxSet, FxVertex};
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
        for d in &set.draws {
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
            let new_rgb = std::env::var_os("SOR_FX_RGB_ONLY").is_none_or(|v| v != "old");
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
        out
    }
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
    }

    #[test]
    fn fx_vertex_layout() {
        assert_eq!(FX_STRIDE, 32);
        assert_eq!(std::mem::size_of::<FxParams>(), 96);
    }
}
