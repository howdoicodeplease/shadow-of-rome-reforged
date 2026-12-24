//! Wall candles with a real shape, a flame each and the glow on the flame
//! (with F1 > Display > "Detailed models"). See `sor_native::candles` for
//! the shape. Render side only; the game never sees it.
//!
//! A level part's group of wall holders is left out of the part and drawn
//! as a mesh of its own, so 3D walls, foliage and ray tracing take the rest
//! of the part as it is. The game draws one glow for both candles of a
//! holder, between them; it is left out where the holder's own flames burn
//! (it still counts as a light source: `fixtures`).

use sor_fast::HashMap;
use std::sync::Arc;

use sor_gs::draw::{Draw, NativeCtx, Vertex as GsVertex};
use sor_gs::LocalMemory;
use sor_native::candles;
use sor_native::fx::{FxDraw, FxSet, StripDraw};
use sor_native::items::{Blend, Camera, DepthTest, Filter, Material, MeshKey, StageDraw, StageMesh, TargetKey, TexFunc};

use crate::photo::eye_of;
use crate::{Batch, Renderer};

/// Mesh keys: no guest address or other native key is this high.
const CANDLE_ADDR: u32 = 0xf012_0000;
const CANDLE_GEN: u32 = 0xf012_f012;

/// A burning wick: where, and its candle's height.
type Wick = ([f32; 3], f32);

struct Made {
    key: MeshKey,
    mesh: StageMesh,
    wicks: Vec<Wick>,
}

#[derive(Default)]
pub(crate) struct Candles {
    /// By level mesh and group; `None`: nothing there to rebuild.
    made: HashMap<(MeshKey, u32), Option<Arc<Made>>>,
    sent: sor_fast::HashSet<MeshKey>,
    next: u32,
    /// The wicks in the level parts drawn since the last flames, with the
    /// game's camera and the view it became.
    burning: Vec<(Camera, Camera, Vec<Wick>)>,
    /// Where the wicks were on screen (x, y, view depth) at the last game
    /// tick: the game's glows are drawn after them, in-betweens included.
    lit: Vec<[f32; 3]>,
    clock: Option<std::time::Instant>,
}

impl Candles {
    /// Level meshes sent again or no longer drawn: returns the keys of the
    /// candles made for them.
    pub(crate) fn forget(&mut self, keys: &[MeshKey]) -> Vec<MeshKey> {
        let mut gone = Vec::new();
        self.made.retain(|(k, _), m| {
            let keep = !keys.contains(k);
            if let (false, Some(m)) = (keep, m) {
                gone.push(m.key);
            }
            keep
        });
        for k in &gone {
            self.sent.remove(k);
        }
        gone
    }

    /// The holders in group `group` of level mesh `key` rebuilt.
    fn made(&mut self, key: MeshKey, group: usize, lit: bool, mesh: impl FnOnce() -> Option<Arc<StageMesh>>) -> Option<Arc<Made>> {
        if let Some(m) = self.made.get(&(key, group as u32)) {
            return m.clone();
        }
        let mesh = mesh()?;
        let m = candles::rebuild(&mesh, group, lit).map(|r| {
            self.next += 1;
            let key = MeshKey { addr: CANDLE_ADDR | (self.next & 0xffff), generation: CANDLE_GEN ^ (self.next >> 16) };
            Arc::new(Made { key, mesh: r.mesh, wicks: r.wicks })
        });
        if sor_fast::env::var_os("SOR_CANDLE_TRACE").is_some() {
            let n = m.as_ref().map_or(0, |m| m.mesh.vertices.len());
            eprintln!("candles: mesh {:08x} group {group}: {n} vertices, flames at {:?}", key.addr, m.as_ref().map(|m| &m.wicks));
        }
        self.made.insert((key, group as u32), m.clone());
        m
    }
}

impl super::NativeScene {
    /// The holder group's own draw, if group `g` of `d` holds wall candles
    /// (`id`: its texture's content id; `camera`: the game's). The caller
    /// leaves the group out of `d`.
    pub(crate) fn candle_draw(&mut self, d: &StageDraw, g: usize, id: u64, camera: &Camera, wgpu_too: bool) -> Option<StageDraw> {
        if !self.hd_on {
            return None;
        }
        let lit = candles::holder(id)?;
        let foliage = &self.foliage;
        let made = self.candles.made(d.mesh, g, lit, || foliage.mesh(&d.mesh))?;
        if self.candles.sent.insert(made.key) {
            if let Some(r) = self.rhi.as_mut() {
                r.upload_stage_mesh(made.key, &made.mesh);
            }
            if let Some(be) = self.backend.as_mut().filter(|_| wgpu_too) {
                be.upload_stage_mesh(made.key, &made.mesh);
            }
        }
        // (The colour-only pass is the same candles once more.)
        if !d.groups[g].alpha_fail && !made.wicks.is_empty() {
            self.candles.burning.push((*camera, d.camera, made.wicks.clone()));
        }
        Some(StageDraw { mesh: made.key, groups: vec![d.groups[g]], ..d.clone() })
    }
}

/// A point as the GS has it in the frame: pixels (no offset) and depth.
fn on_screen(c: &Camera, p: [f32; 3]) -> Option<[f32; 3]> {
    let s = |r: usize| c.ws[0][r] * p[0] + c.ws[1][r] * p[1] + c.ws[2][r] * p[2] + c.ws[3][r];
    let w = s(3);
    (w > 1e-6).then(|| [s(0) / w - c.offset[0], s(1) / w - c.offset[1], s(2) / w])
}

/// Whether sprite `q` (two triangles) is the game's glow on one of the
/// candles `lit` (on screen).
fn is_glow(q: &[GsVertex], lit: &[[f32; 3]]) -> bool {
    let c = q[0].rgba;
    if !(c[0] > c[1] && c[1] > c[2] && c[0] as u32 > 2 * c[2] as u32) || q.iter().any(|v| v.rgba[..3] != c[..3] || v.z != q[0].z) {
        return false;
    }
    let span = |f: fn(&GsVertex) -> f32| {
        let lo = q.iter().map(f).fold(f32::MAX, f32::min);
        let hi = q.iter().map(f).fold(f32::MIN, f32::max);
        ((lo + hi) / 2.0, (hi - lo) / 2.0)
    };
    let ((x, rx), (y, ry)) = (span(|v| v.x), span(|v| v.y));
    let z = q[0].z as f32;
    // Its middle is a third of its half height above the wick, its depth a
    // few hundredths nearer.
    lit.iter().any(|w| (x - w[0]).abs() < 0.3 * rx && (w[1] - y - 0.35 * ry).abs() < 0.3 * ry && (0.95..1.15).contains(&(z / w[2])))
}

impl Renderer {
    /// The game's own glow on each candle of a holder: the effect list draws
    /// it as one warm additive sprite over the flame, a good way nearer to
    /// the eye than the flame. `d` without the sprites whose candle has a
    /// flame and glow of its own now ([`Self::candles_run`]); `None`: none
    /// are.
    pub(crate) fn candle_glow_out(&self, d: &Draw) -> Option<Draw> {
        let (a, lit) = (d.state.alpha, &self.scene.candles.lit);
        if lit.is_empty() || !d.state.abe || a.a() != 0 || a.b() != 2 || a.d() != 1 || d.vertices.len() % 6 != 0 {
            return None;
        }
        let mut out = d.clone();
        out.vertices.clear();
        for q in d.vertices.chunks_exact(6) {
            if !is_glow(q, lit) {
                out.vertices.extend_from_slice(q);
            }
        }
        (out.vertices.len() < d.vertices.len()).then_some(out)
    }

    /// Level meshes sent again or no longer drawn: their candles go too.
    pub(crate) fn candles_forget(&mut self, keys: &[MeshKey]) {
        let gone = self.scene.candles.forget(keys);
        if gone.is_empty() {
            return;
        }
        if let Some(r) = self.scene.rhi.as_mut() {
            r.forget_meshes(&gone);
        }
        if let Some(be) = self.scene.backend.as_mut() {
            be.forget_meshes(&gone);
        }
    }

    /// Draws the flames of the candles in view, each with its glow. Called
    /// at each RT point (after the 3D scene), like the embers.
    /// A game frame drawn without its flames (`rt_skip`): its lit wicks are
    /// noted as `candles_run` notes them, and nothing is left queued.
    pub(crate) fn candles_skip(&mut self) {
        let burning = std::mem::take(&mut self.scene.candles.burning);
        self.scene.candles.lit = burning.iter().flat_map(|(_, view, w)| w.iter().filter_map(|w| on_screen(view, w.0))).collect();
    }

    pub(crate) fn candles_run(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, ctx: &NativeCtx, mem: &LocalMemory) {
        let burning = std::mem::take(&mut self.scene.candles.burning);
        if self.replay.alpha.is_none() {
            self.scene.candles.lit = burning.iter().flat_map(|(_, view, w)| w.iter().filter_map(|w| on_screen(view, w.0))).collect();
        }
        if burning.is_empty() {
            return;
        }
        // `SOR_EMBERS_DT` pins the step, for tests.
        let fixed = sor_fast::env::var("SOR_EMBERS_DT").ok().and_then(|v| v.trim().parse::<f32>().ok());
        let t = match fixed {
            _ if !crate::embers::fire_flicker_on() => 0.0,
            Some(dt) => self.frame as f32 * dt,
            None => self.scene.candles.clock.get_or_insert_with(std::time::Instant::now).elapsed().as_secs_f32(),
        };
        let material = Material {
            texture: None,
            filter: Filter::Linear,
            tfx: TexFunc::Modulate,
            tcc: false,
            blend: Blend::AddFix(0x80),
            depth_test: DepthTest::GreaterEqual,
            depth_write: false,
            alpha_ref: None,
            fog: None,
            repeat: false,
            alpha_fail: false,
        };
        let mut draws = Vec::new();
        for (camera, _, wicks) in burning {
            let Some(eye) = eye_of(&camera.ws) else { continue };
            let mut verts = Vec::new();
            for (w, size) in wicks {
                candles::flame(&mut verts, w, size, eye, t);
                candles::halo(&mut verts, w, size, eye, t);
            }
            draws.push(FxDraw::Strip(StripDraw { camera, material, gs_alpha: Some(0x80_0000_0068), alpha_rgb_only: None, clip: true, verts }));
        }
        let target = TargetKey {
            fbp: ctx.frame.fbp() as _,
            fbw: ctx.frame.fbw() as _,
            psm: ctx.frame.psm() as _,
            zbuf: Some((ctx.zbuf.zbp() as _, ctx.zbuf.psm() as _)),
        };
        self.draw_fx(enc, b, &FxSet { instance: 0xca9d_0000, draws, target }, ctx, mem);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sprite(x: f32, y: f32, r: [f32; 2], z: u32, rgba: [u8; 4]) -> Vec<GsVertex> {
        [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .iter()
            .map(|c| GsVertex { x: x + c.0 * r[0], y: y + c.1 * r[1], z, rgba, ..Default::default() })
            .collect()
    }

    #[test]
    fn only_a_candles_own_glow_is_taken_out() {
        // As Senate Hall North draws them: two candles side by side.
        let lit = [[315.9, 91.55, 43530.0], [321.0, 91.48, 45134.0]];
        let warm = [122, 96, 32, 26];
        assert!(is_glow(&sprite(315.55, 88.9, [9.63, 7.4], 44544, warm), &lit));
        assert!(is_glow(&sprite(320.4, 89.0, [9.98, 7.69], 46143, warm), &lit));
        // A fire further away in the same direction, one beside the
        // holder, a pale sprite.
        assert!(!is_glow(&sprite(315.55, 88.9, [4.0, 3.0], 20000, warm), &lit));
        assert!(!is_glow(&sprite(300.0, 88.9, [9.63, 7.4], 44544, warm), &lit));
        assert!(!is_glow(&sprite(315.55, 88.9, [9.63, 7.4], 44544, [120, 118, 110, 26]), &lit));
        assert!(!is_glow(&sprite(315.55, 88.9, [9.63, 7.4], 44544, warm), &[]));
    }
}
