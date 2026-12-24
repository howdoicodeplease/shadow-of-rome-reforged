//! Pictures between the game's steps: the effect list (sparks, slash
//! trails, particles) where it is at that moment (`sor_native::live_fx`),
//! in place of the kept frame's own.
//!
//! The kept frame's effect draws are left out and made anew from the moved
//! records, on the state the list had at its mark and with the same
//! placement for wide screens; everything after that (`native_efx`) is
//! unchanged. The records may be a step newer than the kept frame (the game
//! sends a frame's packets while it works on the next), so nothing is
//! matched draw for draw: a texture the kept frame did not have yet leaves
//! out what uses it until the next frame.

use std::sync::Arc;

use sor_gs::draw::{Command, Draw, NativeCtx};
use sor_gs::LocalMemory;
use sor_native::fx::{FxDraw, FxSet, ParticleDraw};
use sor_native::items::{HudList, TexRef};
use sor_native::live_fx::{at, at_aside, records, Fx, Kind, Rec};

use crate::{effects, native_scene::efx::EFFECT_OT, wide, Batch, Renderer};

#[derive(Default)]
pub(crate) struct State {
    /// The list the picture is built on, the one it moves towards, and how
    /// far; `None`: `1 - alpha` of the way back to the frame before.
    pair: Option<(Arc<Fx>, Arc<Fx>, Option<f32>)>,
    /// Where the kept frame's effect list starts in its commands, and the
    /// state at its mark.
    mark: Option<(usize, NativeCtx, Option<Arc<sor_native::textab::Table>>)>,
    /// How the wide picture places what stands in the scene.
    pub place: Option<wide::Map>,
    /// This picture's records.
    now: Option<Vec<Rec>>,
    /// Particle batches this picture has drawn, by texture.
    batches: Vec<(u64, usize)>,
    drawing: bool,
    stats: Stats,
}

#[derive(Debug, Default, Clone, Copy)]
struct Stats {
    pictures: u64,
    draws: u64,
    /// Shapes left out: no texture yet.
    missing: u64,
}

impl State {
    /// How far into the step after the newest this picture is, when that is
    /// what it shows.
    pub fn share(&self) -> Option<f32> {
        self.pair.as_ref()?.2
    }

    /// Whether an effect draw now is one of [`Renderer::live_fx_draw`]'s.
    pub fn drawing(&self) -> bool {
        self.drawing
    }
}

impl Renderer {
    /// The effect lists for the pictures between steps drawn next: `from`
    /// moved the share `share` of the way to `to`. `share` = `None`: `from`
    /// belongs to the kept frame, `to` to the one before it, and the
    /// replay's `alpha` says how far. `None` (as at the start): the kept
    /// frame's effects as they were drawn.
    ///
    /// With a `share` the cloth goes with the picture too (by the replay's
    /// `alpha`, from what the steps themselves drew). The HUD:
    /// [`Renderer::set_live_hud`].
    pub fn set_live_fx(&mut self, pair: Option<(Arc<Fx>, Arc<Fx>)>, share: Option<f32>) {
        if let (Some(_), Some(_)) = (&pair, share) {
            self.live_cloth_on(true);
        }
        self.live_fx.pair = pair.map(|(f, t)| (f, t, share));
    }

    /// Pictures with effects of their own moment, their draws, shapes left
    /// out for want of a texture; pictures with a HUD of their own, and
    /// cloth meshes made for them.
    pub fn live_fx_stats(&self) -> [u64; 5] {
        let s = self.live_fx.stats;
        [s.pictures, s.draws, s.missing, self.live_hud.pictures, self.live_cloth.meshes]
    }

    /// The kept frame's effect list: its first draw's place, and its mark.
    pub(crate) fn live_fx_mark(&mut self, at: usize, ctx: &NativeCtx, table: Option<Arc<sor_native::textab::Table>>) {
        self.live_fx.mark = Some((at, ctx.clone(), table));
    }

    /// Before a picture between steps.
    pub(crate) fn live_fx_begin(&mut self) {
        self.live_fx.now = None;
        self.live_fx.batches.clear();
        self.live_cloth_clear();
    }

    /// The picture's records, made at its first effect (its camera is known
    /// by then: the models came before).
    fn live_fx_now(&mut self) -> bool {
        if self.live_fx.now.is_none() {
            let (Some(alpha), Some((from, to, share))) = (self.replay.alpha, self.live_fx.pair.as_ref()) else { return false };
            let ws = match (&self.replay.heading, self.replay.cam_move) {
                (Some(h), _) => h.cam_now.0,
                (None, Some((m, _, _))) => sor_native::interp::mul(&m, &from.ws),
                (None, None) => from.ws,
            };
            let share = share.unwrap_or(1.0 - alpha);
            let now = if self.vr_eye() {
                let Some(view) = self.aside_ws(&ws) else { return false };
                at_aside(from, to, share, &ws, &view)
            } else {
                at(from, to, share, &ws)
            };
            self.live_fx.now = Some(now);
        }
        true
    }

    /// Whether the effect list can be placed for the view being drawn away
    /// from the game's camera (a split screen's, a headset's eye): there
    /// are lists for it. (The kept draws cannot: the game put them on its
    /// own screen.)
    pub(crate) fn live_fx_aside(&self) -> bool {
        self.live_fx.pair.is_some() && self.vr_eye()
    }

    /// Draws the effect list as it is at this moment. `false`: there is
    /// none, draw the kept one.
    pub(crate) fn live_fx_draw(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, mem: &LocalMemory) -> bool {
        if !self.live_fx_now() {
            return false;
        }
        let Some((first, ctx, table)) = self.live_fx.mark.clone() else { return false };
        let recs = records(self.live_fx.now.as_deref().unwrap_or_default());
        let mut tex = std::mem::take(&mut self.ui_table_tex);
        let (out, _, missing) = crate::native_ui::assemble_hud(&HudList { ot: EFFECT_OT, recs }, &ctx, table.as_deref().map(|t| (t, &mut tex)));
        self.ui_table_tex = tex;
        self.live_fx.stats.pictures += 1;
        self.live_fx.stats.missing += missing;
        if sor_fast::env::var_os("SOR_LIVE_HUD_LOG").is_some() {
            eprintln!("live fx: frame {} {} draws, {missing} without a texture, cloth {}", self.frame, out.len(), self.live_cloth.meshes);
        }
        let w = self.display.0 as f32;
        let place = self.live_fx.place;
        for c in out {
            let Command::Draw(d) = c else { continue };
            // As `pc_check` keeps a frame's draws: effects off or weaker,
            // then the wide picture.
            let kind = effects::classify(&d);
            if kind.is_some_and(|e| !self.settings.effects.on(e)) {
                continue;
            }
            let d = if self.settings.effects.on(effects::Effect::Haze) {
                d
            } else {
                match wide::without_haze(&d, w, true) {
                    Some(d) => d.into_owned(),
                    None => continue,
                }
            };
            let d = match effects::classify(&d) {
                Some(e) if self.settings.effect_strength[e as usize] != 1.0 => effects::with_strength(&d, e, self.settings.effect_strength[e as usize]),
                _ => d,
            };
            let d: Draw = place.map_or_else(|| d.clone(), |m| wide::placed(&d, m, w));
            if self.efx_native(&d, false) {
                self.live_fx.stats.draws += 1;
                self.live_fx.drawing = true;
                self.efx_draw(enc, b, first, &d, false, mem);
                self.live_fx.drawing = false;
            }
        }
        true
    }

    /// The kept frame's particle batch as it is at this moment: the batch
    /// of now with the same texture, in order. One that has ended is left
    /// out.
    pub(crate) fn live_fx_particles(&mut self, set: &mut FxSet) {
        if !self.live_fx_now() {
            return;
        }
        let picture = |d: &ParticleDraw| match &d.material.texture {
            Some(TexRef::Gs { tex0, .. }) => *tex0,
            _ => 0,
        };
        let state = &mut self.live_fx;
        let now = state.now.as_deref().unwrap_or_default();
        set.draws.retain_mut(|d| {
            let FxDraw::Particles(d) = d else { return true };
            let key = picture(d);
            let i = match state.batches.iter().position(|b| b.0 == key) {
                Some(i) => i,
                None => {
                    state.batches.push((key, 0));
                    state.batches.len() - 1
                }
            };
            let same = now.iter().filter_map(|r| if let Kind::Particles { draw, .. } = &r.kind { Some(draw) } else { None }).filter(|d| picture(d) == key);
            let found = same.skip(state.batches[i].1).next();
            state.batches[i].1 += 1;
            let Some(n) = found else { return false };
            *d = ParticleDraw { camera: d.camera, billboard: d.billboard, ..n.clone() };
            true
        });
    }
}
