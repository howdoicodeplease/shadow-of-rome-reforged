//! Native water surfaces (`sor_native::water`), drawn in place of their
//! packets like the rest of the native scene.
//!
//! A child of `native_scene`: same target preparation and view changes.
//! The texture is the one the replaced packets drew with (the first one
//! the GS model captured from them). Types 1, 2 and 4 sample a buffer the
//! game drew just before (the frame copy, the mirrored stage): that buffer
//! is this renderer's render target, so its view is handed to the backend
//! for the draw, as the GS path's `target_as_texture` samples it. The
//! triangles go through the fx pipeline (`backend::fx`): screen-space
//! vertices with the raw GS `ALPHA` blend.

use sor_gs::draw::NativeCtx;
use sor_gs::LocalMemory;
use sor_native::backend::TargetViews;
use sor_native::fx::{FxDraw, FxSet};
use sor_native::items::{Blend, DepthTest, Filter, Material, TexFunc, TexRef};
use sor_native::water::WaterSet;

use sor_gs::regs::{psm, Tex0};

use crate::{tkey, Batch, Renderer};

/// The native texture key a sampled render target is held under while
/// one water item is encoded.
const TARGET_KEY: u64 = 0xa7e2_0000_0000_0001;

/// Counters for `SOR_RENDER_STATS`.
#[derive(Default, Clone, Copy, Debug)]
struct WaterStats {
    items: u64,
    triangles: u64,
    /// Items left undrawn: the sampled buffer was not a render target, was
    /// drawn as 16-bit, or is the one being drawn to.
    no_target: u64,
    /// A texture of type 3, 5 or 6 not among the replaced packets'.
    no_texture: u64,
}

thread_local! {
    static STATS: std::cell::Cell<WaterStats> = const { std::cell::Cell::new(WaterStats { items: 0, triangles: 0, no_target: 0, no_texture: 0 }) };
}

fn count(f: impl FnOnce(&mut WaterStats)) {
    STATS.with(|s| {
        let mut v = s.get();
        f(&mut v);
        s.set(v);
        if v.items % 300 == 1 && f_once() {
            eprintln!("native water: {v:?}");
        }
    });
}

fn f_once() -> bool {
    sor_fast::env::var_os("SOR_RENDER_STATS").is_some()
}

impl Renderer {
    /// Draws one water surface path in place of its packets.
    pub(crate) fn draw_water(
        &mut self,
        enc: &mut gpu::CommandEncoder,
        b: &mut Batch,
        set: &WaterSet,
        ctx: &NativeCtx,
        mem: &LocalMemory,
    ) {
        // Water samples the frame's own targets, so it is drawn by wgpu:
        // items waiting for another backend go first, in draw order.
        self.rhi_flush(enc);
        let p = self.scene_prep(enc, b, ctx, mem);
        let frame = self.frame;
        let mut d = set.draw.clone();
        p.view(&mut d.camera);
        let mut m = Material {
            blend: Blend::Alpha,
            depth_test: DepthTest::GreaterEqual,
            depth_write: !p.zmsk,
            ..Material::default()
        };
        // TEX1 and CLAMP as the GS had them for the replaced draws.
        let tex = ctx.textures.first().cloned();
        let mut tex_size = [1.0f32, 1.0];
        let mut held = false;
        if let Some(nt) = &tex {
            let t0 = nt.tex0;
            m.texture = Some(TexRef::Gs { tex0: t0.0, texa: 0 });
            // Always filtered (point sampling was blocky above PS2 resolution).
            m.filter = Filter::Linear;
            m.tfx = match t0.tfx() {
                0 => TexFunc::Modulate,
                1 => TexFunc::Decal,
                2 => TexFunc::Highlight,
                _ => TexFunc::Highlight2,
            };
            m.tcc = t0.tcc();
            tex_size = [(1u32 << t0.tw().min(10)) as f32, (1u32 << t0.th().min(10)) as f32];
            if d.samples_frame() {
                match self.water_target(enc, b, t0, p.key, mem) {
                    Some((view, size)) => {
                        // A 24-bit buffer's alpha is TEXA.TA0, a 16-bit
                        // one's TA0 or TA1 by its A bit. At 0x80 the
                        // modulated alpha is the vertex's own. (The target
                        // keeps alpha as GS alpha / 128, which the fx
                        // pipeline would read as 8-bit alpha: twice as much.)
                        let x = ctx.texa;
                        let fixed = !x.aem()
                            && x.ta0() == 0x80
                            && (t0.psm() == psm::CT24 || x.ta1() == 0x80);
                        if m.tcc && fixed && t0.psm() != psm::CT32 {
                            m.tcc = false;
                        }
                        let be = self.scene.backend.as_mut().expect("made in scene_prep");
                        be.set_view_texture(TARGET_KEY, view, size);
                        m.texture = Some(TexRef::Native(TARGET_KEY));
                        m.repeat = false;
                        held = true;
                    }
                    None => {
                        count(|s| s.no_target += 1);
                        return;
                    }
                }
            } else if !self.scene.native_texture_for(&mut m, ctx, mem, frame, true) {
                count(|s| s.no_texture += 1);
                return;
            }
        }
        // Ray tracing / screen-space reflections take the surface (own
        // line, so other edits here merge).
        self.rt_collect_water(p.key, p.zkey, &WaterSet { draw: d.clone(), ..set.clone() });
        let mut verts = Vec::new();
        d.triangles(tex_size, &mut verts);
        if sor_fast::env::var_os("SOR_WATER_DEBUG").is_some() {
            eprintln!(
                "water draw path {} kind {} textures {:?} tex_size {tex_size:?} held {held} tfx {:?} tcc {} texa {:#x} tris {} first {:?}",
                set.path,
                d.kind,
                ctx.textures.iter().map(|t| format!("{:#x}", t.tex0.0)).collect::<Vec<_>>(),
                m.tfx,
                m.tcc,
                ctx.texa.0,
                verts.len() / 3,
                verts.get(verts.len() / 2)
            );
        }
        // SOR_WATER_TINT=1: solid red, to see where native water lands.
        if sor_fast::env::var_os("SOR_WATER_TINT").is_some() {
            m.texture = None;
            for v in verts.iter_mut() {
                v.rgba = [255, 0, 0, 128];
            }
            d.gs_alpha = 0;
            if sor_fast::env::var_os("SOR_WATER_TINT").is_some_and(|v| v == "2") {
                m.depth_test = DepthTest::Always;
            }
        }
        let n = verts.len() as u64 / 3;
        count(|s| {
            s.items += 1;
            s.triangles += n;
        });
        if !verts.is_empty() {
            let out = FxSet {
                instance: set.instance,
                draws: vec![FxDraw::Triangles { camera: d.camera, material: m, gs_alpha: Some(d.gs_alpha), verts }],
                target: set.target,
            };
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
        if held {
            if let Some(be) = self.scene.backend.as_mut() {
                be.drop_texture(TARGET_KEY);
            }
        }
    }

    /// The render target a water path samples (as `target_as_texture`
    /// finds it), clamped like the GS path does before reading, with its
    /// size in GS pixels. `None` when it is not a colour target the item
    /// can read in place.
    fn water_target(
        &mut self,
        enc: &mut gpu::CommandEncoder,
        b: &mut Batch,
        t0: Tex0,
        dst: u32,
        mem: &LocalMemory,
    ) -> Option<(gpu::TextureView, [u32; 2])> {
        if t0.tbp0() % 32 != 0 || !matches!(t0.psm(), psm::CT32 | psm::CT24 | psm::CT16 | psm::CT16S) {
            return None;
        }
        let page = t0.tbp0() / 32;
        let want = tkey(page, t0.tbw());
        let key = if self.targets.contains_key(&want) {
            want
        } else {
            *self.targets.keys().find(|&&k| k & 0xffff == page)?
        };
        if key == dst {
            return None;
        }
        let frame = self.frame;
        if let Some(t) = self.targets.get_mut(&key) {
            t.last_used = frame;
        }
        self.clamp_target(enc, b, key, mem);
        let t = &self.targets[&key];
        // Read in place only when the buffer holds the sampled format
        // (the planar reflection is drawn and read as 16-bit).
        if t.wrote16 != matches!(t0.psm(), psm::CT16 | psm::CT16S) {
            return None;
        }
        Some((t.view.clone(), [t.width, t.height]))
    }
}
