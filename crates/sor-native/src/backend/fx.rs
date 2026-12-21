//! The fx pipeline: particles, blood decals and water ([`crate::fx`]),
//! drawn as screen-space triangles with the GS blend the game set (raw
//! `ALPHA`, fixed factors included).

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use gpu::util::DeviceExt;

use super::{skip, Backend, TargetViews, COLOR_FORMAT, DEPTH_FORMAT, MOTION_FORMAT};
use crate::fx::{FxSet, FxVertex};
use crate::items::{DepthTest, Material};
use crate::reference::depth_scale;

/// A GS blend `((A - B) * C >> 7) + D` as wgpu can draw it: colour factors
/// and operation, and whether the constant is `FIX`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct FxBlend {
    src: gpu::BlendFactor,
    dst: gpu::BlendFactor,
    op: gpu::BlendOperation,
}

/// The wgpu form of a GS `ALPHA` value (`None` when it has none; the
/// draw is then skipped and counted).
pub(crate) fn gs_blend(alpha: u64) -> Option<FxBlend> {
    use gpu::{BlendFactor as F, BlendOperation as O};
    let (a, b, c, d) = (alpha & 3, (alpha >> 2) & 3, (alpha >> 4) & 3, (alpha >> 6) & 3);
    // C: source alpha, destination alpha, FIX.
    let (cf, one_minus_cf) = match c {
        0 => (F::SrcAlpha, F::OneMinusSrcAlpha),
        1 => (F::DstAlpha, F::OneMinusDstAlpha),
        2 => (F::Constant, F::OneMinusConstant),
        _ => return None,
    };
    // 0 = Cs, 1 = Cd, 2 = 0.
    let f = |src, dst, op| Some(FxBlend { src, dst, op });
    match (a, b, d) {
        // (Cs - Cd) * C + Cd
        (0, 1, 1) => f(cf, one_minus_cf, O::Add),
        // Cs * C + Cd, Cs * C
        (0, 2, 1) => f(cf, F::One, O::Add),
        (0, 2, 2) => f(cf, F::Zero, O::Add),
        // Cd - Cs * C
        (2, 0, 1) => f(cf, F::One, O::ReverseSubtract),
        // (Cs - Cd) * C + Cs is not linear in wgpu terms; (Cd - Cs) * C + Cs
        // = Cs * (1 - C) + Cd * C.
        (1, 0, 0) => f(one_minus_cf, cf, O::Add),
        // (0 - Cd) * C + Cd = Cd * (1 - C): darkening (campfire smoke).
        (2, 1, 1) => f(F::Zero, one_minus_cf, O::Add),
        // Cd * C + Cs, Cd * C, Cs * (1 - C).
        (1, 2, 0) => f(F::One, cf, O::Add),
        (1, 2, 2) => f(F::Zero, cf, O::Add),
        (2, 0, 0) => f(one_minus_cf, F::Zero, O::Add),
        // Cs (A - B = Cs - 0, C = 1 is the D = Cs form's degenerate) and
        // plain copies.
        (0, 0, 0) | (1, 1, 0) | (2, 2, 0) => f(F::One, F::Zero, O::Add),
        (0, 0, 1) | (1, 1, 1) | (2, 2, 1) => f(F::Zero, F::One, O::Add),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct FxKey {
    motion: bool,
    /// Colour writes: 0 all, 1 RGB only, 2 alpha only, 3 none (depth).
    mask: u8,
    blend: Option<FxBlend>,
    depth: Option<(DepthTest, bool)>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FxParams {
    offset_size: [f32; 4],
    misc: [f32; 4],
    flags: [u32; 4],
    tex_size: [f32; 4],
    fog: [f32; 4],    pull: [f32; 4],
}

/// The fx pipelines, made on first use.
#[derive(Default)]
pub(crate) struct FxPipes {
    made: Option<(gpu::ShaderModule, gpu::BindGroupLayout, gpu::PipelineLayout)>,
    pipes: HashMap<FxKey, gpu::RenderPipeline>,
    /// Draws skipped because their GS blend has no wgpu form, by `ALPHA`.
    pub(crate) odd_blends: HashMap<u64, u64>,
}

impl Backend {
    fn fx_pipeline(&mut self, key: FxKey) {
        if self.fx.made.is_none() {
            let module = self.device.create_shader_module(gpu::ShaderModuleDescriptor {
                label: Some("native fx"),
                source: gpu::ShaderSource::Wgsl(include_str!("fx.wgsl").into()),
            });
            let bgl = self.device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
                label: Some("native fx"),
                entries: &[gpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: gpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: gpu::BindingType::Buffer {
                        ty: gpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
            let layout = self.device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
                label: Some("native fx"),
                bind_group_layouts: &[Some(&bgl), Some(&self.tex_bgl)],
                immediate_size: 0,
            });
            self.fx.made = Some((module, bgl, layout));
        }
        if self.fx.pipes.contains_key(&key) {
            return;
        }
        let (module, _, layout) = self.fx.made.as_ref().expect("made above");
        let attrs = gpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Unorm8x4, 4 => Float32];
        let buffers = [Some(gpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<FxVertex>() as u64,
            step_mode: gpu::VertexStepMode::Vertex,
            attributes: &attrs,
        })];
        let blend = key.blend.map(|b| gpu::BlendState {
            color: gpu::BlendComponent { src_factor: b.src, dst_factor: b.dst, operation: b.op },
            alpha: gpu::BlendComponent::REPLACE,
        });
        let pipe = self.device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some("native fx"),
            layout: Some(layout),
            vertex: gpu::VertexState {
                module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &buffers,
            },
            primitive: gpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: key.depth.map(|(test, write)| gpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(write),
                depth_compare: Some(match test {
                    DepthTest::Always => gpu::CompareFunction::Always,
                    DepthTest::GreaterEqual => gpu::CompareFunction::GreaterEqual,
                    DepthTest::Greater => gpu::CompareFunction::Greater,
                    DepthTest::Never => gpu::CompareFunction::Never,
                }),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: gpu::MultisampleState::default(),
            fragment: Some(gpu::FragmentState {
                module,
                compilation_options: Default::default(),
                entry_point: if key.motion { Some("fs_mv") } else { Some("fs") },
                targets: &[
                    Some(gpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend,
                        write_mask: match key.mask {
                            1 => gpu::ColorWrites::COLOR,
                            2 => gpu::ColorWrites::ALPHA,
                            3 => gpu::ColorWrites::empty(),
                            _ => gpu::ColorWrites::ALL,
                        },
                    }),
                    key.motion.then_some(gpu::ColorTargetState {
                        format: MOTION_FORMAT,
                        blend: None,
                        write_mask: gpu::ColorWrites::ALL,
                    }),
                ][..1 + key.motion as usize],
            }),
            multiview_mask: None,
            cache: None,
        });
        self.fx.pipes.insert(key, pipe);
    }

    /// Draws one fx item into `t`, in a pass of its own that loads and
    /// stores what is there. Textures must already be native
    /// ([`crate::items::TexRef::Native`]) or decodable.
    pub fn encode_fx(&mut self, enc: &mut gpu::CommandEncoder, t: &TargetViews, set: &FxSet) {
        struct Rec {
            key: FxKey,
            b0: gpu::BindGroup,
            b1: gpu::BindGroup,
            verts: gpu::Buffer,
            n: u32,
            fix: f64,
        }
        self.stats.items += 1;
        let mut recs = Vec::new();
        let mut tris = Vec::new();
        for d in &set.draws {
            tris.clear();
            d.triangles(&mut tris);
            if tris.is_empty() {
                continue;
            }
            let (blend, fix) = match d.gs_alpha() {
                None => (None, 1.0),
                Some(a) => match gs_blend(a) {
                    Some(b) => (Some(b), ((a >> 32) & 0xff) as f64 / 128.0),
                    None => {
                        *self.fx.odd_blends.entry(a).or_default() += 1;
                        skip(&mut self.stats, "fx blend form");
                        continue;
                    }
                },
            };
            let mut m = d.material();
            if t.depth.is_none() {
                m.depth_write = false;
            }
            let (b1, size, textured) = match self.tex_bind(&m, false) {
                Ok(v) => v,
                Err(why) => {
                    skip(&mut self.stats, why);
                    continue;
                }
            };
            let cam = d.camera();
            let verts = self.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
                label: Some("native fx vertices"),
                contents: bytemuck::cast_slice(&tris),
                usage: gpu::BufferUsages::VERTEX,
            });
            self.stats.triangles += tris.len() as u64 / 3;
            // AFAIL = RGB_ONLY: colour from every pixel, then alpha from
            // the passing ones.
            // (colour mask, alpha-test reference, depth write).
            let dw = m.depth_write;
            let all = if d.color_only() { 1 } else { 0 };
            // SOR_FX_RGB_ONLY=old: AFAIL = RGB_ONLY draws (blood splats)
            // wrote depth from every pixel, see-through ones too.
            let new_rgb = std::env::var_os("SOR_FX_RGB_ONLY").is_none_or(|v| v != "old");
            let passes: &[(u8, Option<u8>, bool)] = match (d.alpha_rgb_only(), d.depth_on_pass()) {
                // AFAIL = FB_ONLY with depth written: colour from every
                // pixel, depth from the passing ones.
                (_, Some(r)) => &[(all, None, false), (3, Some(r), dw)],
                // Alpha is never written: the test changes nothing.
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
            for &(mask, aref, dw) in passes {
                let params = FxParams {
                    offset_size: [cam.offset[0], cam.offset[1], t.gs_size[0], t.gs_size[1]],
                    misc: [
                        depth_scale(t.zpsm),
                        aref.map_or(-1.0, |a| a as f32),
                        self.jitter[0] + self.pixel_shift[0],
                        self.jitter[1] + self.pixel_shift[1],
                    ],
                    flags: [textured as u32, m.tfx as u32, m.tcc as u32, d.normalized_st() as u32],
                    tex_size: [size[0] as f32, size[1] as f32, 0.0, 0.0],
                    fog: match m.fog {
                        Some(c) => [c[0] as f32, c[1] as f32, c[2] as f32, 1.0],
                        None => [0.0; 4],
                    },
                    pull: [0.0; 4],
                };
                let depth = Self::depth_key(&Material { depth_write: dw, ..m }, t.depth.is_some());
                if mask == 3 && depth.is_none_or(|d| !d.1) {
                    continue;
                }
                let key = FxKey { motion: t.motion.is_some(), mask, blend, depth };
                self.fx_pipeline(key);
                let (_, bgl, _) = self.fx.made.as_ref().expect("made by fx_pipeline");
                let uniform = self.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
                    label: Some("native fx params"),
                    contents: bytemuck::bytes_of(&params),
                    usage: gpu::BufferUsages::UNIFORM,
                });
                let b0 = self.device.create_bind_group(&gpu::BindGroupDescriptor {
                    label: Some("native fx"),
                    layout: bgl,
                    entries: &[gpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
                });
                recs.push(Rec { key, b0, b1: b1.clone(), verts: verts.clone(), n: tris.len() as u32, fix });
            }

        }
        if recs.is_empty() {
            return;
        }
        let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("native fx"),
            color_attachments: &[
                Some(gpu::RenderPassColorAttachment {
                    view: t.color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
                }),
                t.motion.map(|v| gpu::RenderPassColorAttachment {
                    view: v,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
                }),
            ][..1 + t.motion.is_some() as usize],
            depth_stencil_attachment: t.depth.map(|v| gpu::RenderPassDepthStencilAttachment {
                view: v,
                depth_ops: Some(gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for r in &recs {
            pass.set_pipeline(&self.fx.pipes[&r.key]);
            pass.set_blend_constant(gpu::Color { r: r.fix, g: r.fix, b: r.fix, a: r.fix });
            pass.set_bind_group(0, &r.b0, &[]);
            pass.set_bind_group(1, &r.b1, &[]);
            pass.set_vertex_buffer(0, r.verts.slice(..));
            pass.draw(0..r.n, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_gs_blends_have_a_wgpu_form() {
        use gpu::BlendFactor as F;
        // (Cs - Cd) * As + Cd
        assert_eq!(gs_blend(0x44).map(|b| (b.src, b.dst)), Some((F::SrcAlpha, F::OneMinusSrcAlpha)));
        // Cs * FIX + Cd
        assert_eq!(gs_blend(0x80_0000_0068).map(|b| (b.src, b.dst)), Some((F::Constant, F::One)));
        // Cd - Cs * As
        assert_eq!(gs_blend(0x42).map(|b| b.op), Some(gpu::BlendOperation::ReverseSubtract));
        assert_eq!(gs_blend(0x46).map(|b| (b.src, b.dst)), Some((F::Zero, F::OneMinusSrcAlpha)));
    }
}
