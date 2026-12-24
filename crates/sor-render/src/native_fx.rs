//! Native particles, blood decals and water (`sor_native::fx`), drawn in
//! place of their packets like the rest of the native scene.
//!
//! A child of `native_scene`: it uses the same target preparation (the GS
//! context at the item's mark, the view changes) and the same texture path
//! (textures captured from the replaced packets).

use sor_gs::draw::NativeCtx;
use sor_gs::LocalMemory;
use sor_native::backend::TargetViews;
use sor_native::fx::FxSet;
use sor_native::items::Filter;

use crate::{Batch, Renderer};

impl Renderer {
    /// Draws one particle header, decal or water surface in place of its
    /// packets.
    pub(crate) fn draw_fx(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, set: &FxSet, ctx: &NativeCtx, mem: &LocalMemory) {
        // On a native backend (Vulkan, D3D12), it joins the waiting
        // model/level items like they do (`native_scene::rhi_flush`).
        let rhi = self.scene.rhi.is_some() && sor_native_rhi::supports(&sor_native::Item::Fx(FxSet { instance: 0, draws: Vec::new(), target: set.target }));
        if rhi {
            self.rhi_flush_unless_joins(enc, b, ctx);
        }
        self.fixture_note_fx(set);
        let p = self.scene_prep(enc, b, ctx, mem);
        let frame = self.frame;
        let fog = ctx.fogcol.to_le_bytes();
        let mut out = FxSet { instance: set.instance, draws: Vec::with_capacity(set.draws.len()), target: set.target };
        for d in &set.draws {
            let mut d = d.clone();
            p.view(d.camera_mut());
            let m = d.material_mut();
            m.depth_write &= !p.zmsk;
            // FOGCOL as the GS has it at the mark.
            if m.fog.is_some() {
                m.fog = Some([fog[0], fog[1], fog[2]]);
            }
            // Always filtered: the GS context's TEX1 may ask for point
            // sampling, which only made effects blocky above PS2 resolution.
            m.filter = Filter::Linear;
            if !self.scene.native_texture_for(m, ctx, mem, frame, !rhi) {
                continue;
            }
            out.draws.push(d);
        }
        if out.draws.is_empty() {
            return;
        }
        if rhi {
            self.scene_encode(enc, &p, sor_native::Item::Fx(out));
            return;
        }
        self.rhi_flush(enc);
        let views = TargetViews {
            color: &self.targets[&p.key].view,
            depth: Some(&self.depths[&p.zkey].view),
            gs_size: [p.tw as f32, p.th as f32],
            zpsm: p.zpsm,
            motion: None,
        };
        let be = self.scene.backend.as_mut().expect("made in scene_prep");
        be.encode_fx(enc, &views, &out);
        self.work[0] += 1;
    }
}
