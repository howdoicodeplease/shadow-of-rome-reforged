//! Native combat effects: the 3D primitives of the game's effect table
//! (`classEFFECT` entry00 .. entry16: sparks, blood sprays, slash trails,
//! rings, polylines), drawn on the native fx pipeline (`backend::fx`).
//!
//! The effects project themselves on the EE and enter primitives into
//! `classPRIM_OT` 0x4f07f0, which `System::Hud` captures as a register
//! stream (`native_ui`). With `System::Effects` native, the draws that
//! stream makes which are 3D in the scene (EE-projected: varying depth or
//! perspective, or a depth-tested layer that is not the haze; the same test
//! `wide` uses to squeeze them like the 3D) are taken off the GS path here
//! and drawn as fx triangles into the scene's own targets, in order, after
//! every view change (`wide` squeeze, effect strength) the GS path would
//! have made. A draw this pipeline cannot match exactly (alpha-test forms
//! other than the common ones, destination alpha, frame masks, region
//! clamps, textures read from a render target, blend forms with no wgpu
//! form) stays on the GS path.
//!
//! A child of `native_scene` (target preparation, textures).

use std::collections::HashSet;
use std::sync::Arc;

use sor_gs::draw::{Draw, NativeCtx, NativeTex};
use sor_gs::LocalMemory;
use sor_native::fx::{FxDraw, FxSet, FxVertex, ScreenDraw};
use sor_native::items::{Blend, Camera, DepthTest, Filter, Material, TargetKey, TexFunc, TexRef};
use sor_native::{Mode, Switches, System};

use crate::{Batch, Renderer};

/// `classPRIM_OT` the effects enter their primitives into (`dspl_lv` 12).
pub(crate) const EFFECT_OT: u32 = 0x4f07f0;

/// The renderer's effect state.
#[derive(Default)]
pub(crate) struct State {
    /// `SOR_NATIVE` turns `effects` native (read once).
    on: Option<bool>,
    /// Indices in this frame's expanded command list of draws made by the
    /// effect table's native list.
    pub(crate) idx: HashSet<usize>,
    /// Draws queued for one fx pass: the GS context they share and the
    /// sets, in order (realistic smoke is a set of its own: a set's draws
    /// that read the depth come after its others).
    pending: Option<(NativeCtx, Key, Vec<FxSet>)>,
    pub(crate) stats: Stats,
}

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Stats {
    /// Draws drawn natively, and left to the GS path (by reason).
    pub native: u64,
    pub gs: u64,
}

/// What one fx pass shares: frame, depth buffer, scissor.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    frame: u64,
    zbuf: u64,
    scissor: u64,
    fogcol: u32,
}

impl State {
    /// Whether effect draws go native (`SOR_NATIVE` with `effects:native`;
    /// `SOR_NATIVE_EFX=0` keeps them on the GS path for comparisons).
    pub(crate) fn on(&mut self) -> bool {
        *self.on.get_or_insert_with(|| {
            Switches::from_env().get(System::Effects) == Mode::Native
                && std::env::var("SOR_NATIVE_EFX").map_or(true, |v| v != "0")
        })
    }
}

/// The GS blends the fx pipeline has a form for (`backend::fx::gs_blend`).
fn blend_ok(alpha: u64) -> bool {
    let (a, b, c, d) = (alpha & 3, (alpha >> 2) & 3, (alpha >> 4) & 3, (alpha >> 6) & 3);
    c <= 2
        && matches!(
            (a, b, d),
            (0, 1, 1) | (0, 2, 1) | (0, 2, 2) | (2, 0, 1) | (1, 0, 0) | (2, 1, 1) | (1, 2, 0) | (1, 2, 2) | (2, 0, 0) | (0, 0, 0) | (1, 1, 0) | (2, 2, 0) | (0, 0, 1) | (1, 1, 1) | (2, 2, 1)
        )
}

/// How a draw writes: its material, colour only (alpha masked), and the
/// `AFAIL = RGB_ONLY` reference.
struct Writes {
    material: Material,
    color_only: bool,
    alpha_rgb_only: Option<u8>,
    depth_on_pass: Option<u8>,
}

/// Why a draw stays on the GS path, or how it writes and whether it draws
/// at all (`None`: nothing to draw, as `ATST = NEVER, KEEP`).
fn material(d: &Draw) -> Result<Option<Writes>, &'static str> {
    let s = &d.state;
    let t = s.test;
    if t.date() {
        return Err("destination alpha test");
    }
    if s.fba || s.pabe || !s.colclamp {
        return Err("alpha / clamp mode");
    }
    let color_only = match s.frame.fbmsk() {
        0 => false,
        0xff00_0000 => true,
        _ => return Err("frame mask"),
    };
    if !matches!(s.frame.psm(), 0 | 1) {
        return Err("frame format");
    }
    if s.abe && !blend_ok(s.alpha.0) {
        return Err("blend form");
    }
    let mut depth_write = !s.zbuf.zmsk();
    let mut alpha_rgb_only = None;
    let mut depth_on_pass = None;
    let alpha_ref = if !t.ate() {
        None
    } else {
        let (atst, aref, afail) = (t.atst(), t.aref() as u8, t.afail());
        match (atst, afail) {
            // ALWAYS.
            (1, _) => None,
            // NEVER: KEEP draws nothing, FB_ONLY writes colour only.
            (0, 0) => return Ok(None),
            (0, 1) => {
                depth_write = false;
                None
            }
            // GEQUAL / GREATER with KEEP (or FB_ONLY when depth is not
            // written anyway).
            (5, 0) => Some(aref),
            (6, 0) if aref < 255 => Some(aref + 1),
            (5 | 6, 1) if !depth_write => None,
            // FB_ONLY: colour from every pixel, depth from passing ones.
            (5, 1) => {
                depth_on_pass = Some(aref);
                None
            }
            (6, 1) if aref < 255 => {
                depth_on_pass = Some(aref + 1);
                None
            }
            // RGB_ONLY: every pixel gets its colour, passing ones their
            // alpha (depth is not written: checked).
            (5, 3) if !depth_write => {
                alpha_rgb_only = Some(aref);
                None
            }
            (6, 3) if !depth_write && aref < 255 => {
                alpha_rgb_only = Some(aref + 1);
                None
            }
            _ => return Err("alpha test form"),
        }
    };
    let texture = if s.tme {
        if d.texture.is_none() {
            return Err("no texture");
        }
        if s.clamp.wms() >= 2 || s.clamp.wmt() >= 2 {
            return Err("region clamp");
        }
        Some(TexRef::Gs { tex0: s.tex0.0, texa: s.texa.0 })
    } else {
        None
    };
    let depth_test = if !t.zte() {
        DepthTest::Always
    } else {
        match t.ztst() {
            0 => DepthTest::Never,
            1 => DepthTest::Always,
            2 => DepthTest::GreaterEqual,
            _ => DepthTest::Greater,
        }
    };
    let material = Material {
        texture,
        // Always filtered: the PS2's point sampling only made effects blocky
        // when drawn above PS2 resolution.
        filter: Filter::Linear,
        tfx: match s.tex0.tfx() {
            0 => TexFunc::Modulate,
            1 => TexFunc::Decal,
            2 => TexFunc::Highlight,
            _ => TexFunc::Highlight2,
        },
        tcc: s.tex0.tcc(),
        blend: if s.abe { Blend::Alpha } else { Blend::Opaque },
        depth_test,
        depth_write,
        alpha_ref,
        fog: s.fge.then_some([0; 3]),
        repeat: s.clamp.wms() == 0 && s.clamp.wmt() == 0,
        alpha_fail: false,
    };
    Ok(Some(Writes { material, color_only, alpha_rgb_only, depth_on_pass }))
}

/// The draw's triangles as fx vertices (frame-buffer pixels; the pass's
/// offset is 0). Texture coordinates in texels times Q, as the fx shader
/// interpolates them.
fn vertices(d: &Draw, size: [f32; 2]) -> Vec<FxVertex> {
    d.vertices
        .iter()
        .map(|v| {
            let (st, q) = if !d.state.tme {
                ([0.0, 0.0], 1.0)
            } else if d.state.fst {
                ([v.s, v.t], 1.0)
            } else {
                let q = if v.q == 0.0 { f32::MIN_POSITIVE } else { v.q };
                ([v.s / q * size[0], v.t / q * size[1]], q)
            };
            FxVertex { xy: [v.x, v.y], z: v.z as f32, q, st, rgba: v.rgba, fog: v.fog as f32 }
        })
        .collect()
}

/// `SOR_EFX_LOG=1`: one line per effect draw and texture cell (what it is,
/// where and in which colours), to tell the game's effects apart.
fn log_draw(frame: u64, i: usize, d: &Draw, verts: &[FxVertex], mem: &LocalMemory) {
    let id = d.texture.as_ref().map_or(0, |t| t.get(mem).id);
    let mut cells: std::collections::BTreeMap<[i32; 4], (u32, [f32; 4], [f32; 4], [f32; 4])> = Default::default();
    for t in verts.chunks_exact(6) {
        let mm = |f: &dyn Fn(&FxVertex) -> f32| t.iter().map(f).fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v)));
        let (s, w) = (mm(&|v| v.st[0]), mm(&|v| v.st[1]));
        let (x, y) = (mm(&|v| v.xy[0]), mm(&|v| v.xy[1]));
        let e = cells.entry([s.0, w.0, s.1, w.1].map(|v| v.round() as i32)).or_insert((0, [f32::MAX, f32::MAX, f32::MIN, f32::MIN], [255.0; 4], [0.0; 4]));
        e.0 += 1;
        e.1 = [e.1[0].min(x.0), e.1[1].min(y.0), e.1[2].max(x.1), e.1[3].max(y.1)];
        for v in t {
            for k in 0..4 {
                e.2[k] = e.2[k].min(v.rgba[k] as f32);
                e.3[k] = e.3[k].max(v.rgba[k] as f32);
            }
        }
    }
    let s = &d.state;
    for (c, (n, b, lo, hi)) in cells.iter().take(6) {
        eprintln!("efx-log f{frame} d{i} tex {id:016x} cell {c:?} n {n} at {b:.0?} rgba {lo:.0?}..{hi:.0?} alpha {:02x} abe {} fst {} test {:x}", s.alpha.0 & 0xff, s.abe, s.fst, s.test.0);
    }
}

impl Renderer {
    /// A 2D effect-list draw (screen-space overlay, not placed in the
    /// world) taken by the fx pipeline too when the PC frame is on: it is
    /// a screen draw like the rest, drawn at the picture's resolution
    /// instead of by the GS emulation shader (audit item 2).
    /// `SOR_EFX_2D_GS=1`: the old way.
    fn efx_2d_ok(&self) -> bool {
        static OLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        self.pc_frame() && !*OLD.get_or_init(|| std::env::var_os("SOR_EFX_2D_GS").is_some())
    }

    /// Whether `efx_draw` takes this effect-list draw natively (the PC
    /// frame then draws it into its picture, `pc_frame`).
    pub(crate) fn efx_native(&self, d: &Draw, route_ui: bool) -> bool {
        let w = self.display.0 as f32;
        let world = crate::wide::is_world(d) || (crate::wide::scene_layer(d) && !crate::wide::is_haze(d, w)) || self.efx_2d_ok();
        world && !route_ui && self.draw_debug.is_none() && !self.samples_target(d) && material(d).is_ok()
    }

    /// Whether command `i` (a draw of the effect table's native list) is
    /// drawn natively; queued with the draws before it that share its
    /// target. False: the caller draws it on the GS path (pending native
    /// draws already flushed).
    pub(crate) fn efx_draw(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, i: usize, d: &Draw, route_ui: bool, mem: &LocalMemory) -> bool {
        let _prof = crate::prof::time(crate::prof::Part::Efx);
        if !self.efx.idx.contains(&i) {
            return false;
        }
        // Wall candles with flames of their own: not the game's glow too.
        let rest = self.candle_glow_out(d);
        let d = match &rest {
            Some(d) if d.vertices.is_empty() => return true,
            Some(d) => d,
            None => d,
        };
        let w = self.display.0 as f32;
        let world = crate::wide::is_world(d) || (crate::wide::scene_layer(d) && !crate::wide::is_haze(d, w)) || self.efx_2d_ok();
        let why = if !world {
            Err("not 3D")
        } else if route_ui || self.draw_debug.is_some() {
            Err("UI layer / debug")
        } else if self.samples_target(d) {
            Err("reads a render target")
        } else {
            material(d)
        };
        let m = match why {
            Ok(m) => m,
            Err(why) => {
                self.efx.stats.gs += 1;
                if std::env::var_os("SOR_NATIVE_FX_TRACE").is_some() {
                    eprintln!("efx: draw {i} to GS: {why}");
                }
                self.efx_flush(enc, b, mem);
                return false;
            }
        };
        self.efx.stats.native += 1;
        let Some(m) = m else { return true };
        let s = &d.state;
        let key = Key { frame: s.frame.0, zbuf: s.zbuf.0, scissor: s.scissor.0, fogcol: s.fogcol };
        if self.efx.pending.as_ref().is_some_and(|p| p.1 != key) {
            self.efx_flush(enc, b, mem);
        }
        // One picture for each `TEX0` in a set: the same one in another
        // palette starts the next.
        let other = |p: &(NativeCtx, Key, Vec<FxSet>)| d.texture.is_some() && p.0.texture(s.tex0.0).is_some_and(|t| t.clut_hash != s.clut_hash);
        if self.efx.pending.as_ref().is_some_and(other) {
            self.efx_flush(enc, b, mem);
        }
        let size = d.texture.as_ref().map_or([1.0, 1.0], |t| [t.width as f32, t.height as f32]);
        let verts = vertices(d, size);
        if std::env::var_os("SOR_EFX_LOG").is_some() {
            log_draw(self.frame, i, d, &verts, mem);
        }
        let smoke = self.smoke_draw(i, d, &verts, mem);
        let new_set = |draws| FxSet { instance: EFFECT_OT, draws, target: TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None } };
        let (ctx, _, sets) = self.efx.pending.get_or_insert_with(|| {
            let ctx = NativeCtx { frame: s.frame, zbuf: s.zbuf, scissor: s.scissor, texa: s.texa, fogcol: s.fogcol, path: d.path, ..Default::default() };
            (ctx, key, vec![new_set(Vec::new())])
        });
        if let Some(s) = smoke {
            sets.push(new_set(vec![FxDraw::Smoke(s)]));
            sets.push(new_set(Vec::new()));
            return true;
        }
        if let Some(t) = &d.texture {
            if ctx.texture(s.tex0.0).is_none() {
                ctx.textures.push(NativeTex {
                    tex0: s.tex0,
                    tex1: s.tex1,
                    clamp: s.clamp,
                    clut_hash: s.clut_hash,
                    texture: Arc::clone(t),
                    palette: d.palette.clone(),
                    clut_from: s.tex0.cbp(),
                });
            }
        }
        let Some(set) = sets.last_mut() else { return true };
        set.draws.push(FxDraw::Screen(ScreenDraw {
            camera: Camera::default(),
            material: m.material,
            gs_alpha: s.abe.then_some(s.alpha.0),
            color_only: m.color_only,
            alpha_rgb_only: m.alpha_rgb_only,
            depth_on_pass: m.depth_on_pass,
            verts,
        }));
        true
    }

    /// Draws the queued effect draws (before any other command).
    pub(crate) fn efx_flush(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, mem: &LocalMemory) {
        let _prof = crate::prof::time(crate::prof::Part::Efx);
        let Some((ctx, _, sets)) = self.efx.pending.take() else { return };
        if std::env::var_os("SOR_NATIVE_FX_TRACE").is_some() {
            eprintln!("efx: {} native draws in one pass ({} so far, {} left to GS)", sets.iter().map(|s| s.draws.len()).sum::<usize>(), self.efx.stats.native, self.efx.stats.gs);
        }
        // SOR_NATIVE_HIDE_EFX=1: drop them (to see that they are drawn here).
        if std::env::var_os("SOR_NATIVE_HIDE_EFX").is_some() {
            return;
        }
        // Drawn outside `draw`: the feedback copy's bookkeeping does not
        // see it.
        self.fb_copy = None;
        // The vertices are frame-buffer pixels already squeezed by `wide`
        // (offset 0); the view changes only touch the unused camera.
        for set in sets.iter().filter(|s| !s.draws.is_empty()) {
            // Smoke is in the world (GS coordinates, the view's offset);
            // the rest are frame-buffer pixels (offset 0).
            if let [FxDraw::Smoke(s)] = set.draws.as_slice() {
                let world = NativeCtx { offset: s.camera.offset, ..ctx.clone() };
                self.draw_fx(enc, b, set, &world, mem);
                continue;
            }
            self.draw_fx(enc, b, set, &ctx, mem);
        }
        // Drawn now, before the command that flushed it records anything
        // (on D3D12 the item would otherwise wait for the next flush).
        self.rhi_flush(enc);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_effect_blends_are_supported() {
        // (Cs - Cd) * As + Cd, Cs * As + Cd, Cd - Cs * As.
        assert!(blend_ok(0x44) && blend_ok(0x48) && blend_ok(0x42) && blend_ok(0x46));
        // (Cs - 0) * As + 0 is fine; C = 3 is not a GS form.
        assert!(!blend_ok(0x34));
    }
}
