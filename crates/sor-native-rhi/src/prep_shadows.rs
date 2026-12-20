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
}

/// One caster's pipeline: mask channel, whether it also marks receivers,
/// and whether it is depth tested (GEQUAL, never written).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CasterKey {
    pub group: u8,
    pub everywhere: bool,
    pub depth_test: bool,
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
        let mut casters = Vec::with_capacity(s.casters.len());
        let mut recs = Vec::with_capacity(1);
        for c in &s.casters {
            recs.clear();
            self.model(&c.draw, t, &mut recs);
            if let Some(r) = recs.pop() {
                let key = CasterKey {
                    group: c.group,
                    everywhere: c.everywhere,
                    depth_test: c.draw.material.depth_test != DepthTest::Always,
                };
                casters.push((r, key));
            }
        }
        let scale = (128.0 - s.darkness.min(128) as f32) / 128.0;
        let params = ShadowParams {
            scale: [
                scale,
                px[0] as f32 / t.gs_size[0].max(1.0),
                px[1] as f32 / t.gs_size[1].max(1.0),
                sor_native::items::shadow_edge_mode_for(s),
            ],
        };
        Some(ShadowPrepared { params, casters })
    }
}
