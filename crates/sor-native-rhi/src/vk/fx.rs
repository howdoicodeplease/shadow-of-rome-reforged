//! Particles, blood decals and water on Vulkan: the records
//! [`crate::prep_more`] makes, recorded in the same hand-over as the models
//! and level geometry around them, with `fx.wgsl` (vertex buffer input, GS
//! blend with `FIX` as the blend constant).

use sor_fast::HashMap;
use std::sync::Arc;

use rhi_vk::ash::vk;
use rhi_vk::pipeline::{self as p, Pipeline, SetLayout};
use rhi_vk::shader::{Shader, Stage};
use rhi_vk::Context;
use sor_native::fx::FxSet;

use super::{compare, Draw, DrawPipe, Kind3, VkNative, Writes, COLOR_FORMAT, DEPTH_FORMAT};
use crate::prep_more::{Factor, FxKey, Op, DECAL_ATTRS, DECAL_STRIDE, DECAL_WGSL, SMOKE_WGSL, DecalKind, FX_ATTRS, FX_STRIDE, FX_WGSL};
use crate::{Target, Tex};

/// The fx shaders, set layout and pipelines.
pub(super) struct FxState {
    vs: Shader,
    fs: Shader,
    pub(super) set: SetLayout,
    pub(super) pipes: HashMap<FxKey, Pipeline>,
    /// Realistic blood (`decal.wgsl`): uniform + scene depth, and its one
    /// pipeline (made on first use; `None` until then or when it failed).
    pub(super) decal_set: SetLayout,
    pub(super) decal: Option<Pipeline>,
    decal_tried: bool,
    /// Fire smoke (`smoke.wgsl`), as `decal`.
    pub(super) smoke: Option<Pipeline>,
    smoke_tried: bool,
}

fn factor(f: Factor) -> vk::BlendFactor {
    use vk::BlendFactor as F;
    match f {
        Factor::Zero => F::ZERO,
        Factor::One => F::ONE,
        Factor::SrcAlpha => F::SRC_ALPHA,
        Factor::OneMinusSrcAlpha => F::ONE_MINUS_SRC_ALPHA,
        Factor::DstAlpha => F::DST_ALPHA,
        Factor::OneMinusDstAlpha => F::ONE_MINUS_DST_ALPHA,
        Factor::Constant => F::CONSTANT_COLOR,
        Factor::OneMinusConstant => F::ONE_MINUS_CONSTANT_COLOR,
        Factor::SrcColor => F::SRC_COLOR,
    }
}

impl FxState {
    /// `kept`: the persistent path, one set for all draws of a draw buffer.
    fn new(ctx: &Arc<Context>, kept: bool) -> rhi_vk::Result<Self> {
        let kind = if kept { vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC } else { vk::DescriptorType::UNIFORM_BUFFER };
        Ok(FxState {
            vs: Shader::from_wgsl(ctx, FX_WGSL, Stage::Vertex, "vs")?,
            fs: Shader::from_wgsl(ctx, FX_WGSL, Stage::Fragment, "fs")?,
            set: SetLayout::new(ctx, &[rhi_vk::pipeline::Binding { kind, ..super::uniform() }])?,
            pipes: HashMap::new(),
            decal_set: SetLayout::new(
                ctx,
                &[
                    super::uniform(),
                    rhi_vk::pipeline::Binding {
                        binding: 1,
                        kind: vk::DescriptorType::SAMPLED_IMAGE,
                        count: 1,
                        stages: vk::ShaderStageFlags::FRAGMENT,
                    },
                    rhi_vk::pipeline::Binding {
                        binding: 2,
                        kind: vk::DescriptorType::SAMPLED_IMAGE,
                        count: 1,
                        stages: vk::ShaderStageFlags::FRAGMENT,
                    },
                ],
            )?,
            decal: None,
            decal_tried: false,
            smoke: None,
            smoke_tried: false,
        })
    }

    /// The realistic blood pipeline (`dst * src` over the colour) or the
    /// fire smoke one (premultiplied over it); no depth attachment
    /// (rendering is begun without it while the depth is read).
    fn decal_pipeline(&mut self, ctx: &Arc<Context>, tex_set: &SetLayout, kind: DecalKind) -> bool {
        let smoke = kind == DecalKind::Smoke;
        let tried = if smoke { &mut self.smoke_tried } else { &mut self.decal_tried };
        if std::mem::replace(tried, true) {
            return if smoke { self.smoke.is_some() } else { self.decal.is_some() };
        }
        let src = if smoke { SMOKE_WGSL } else { DECAL_WGSL };
        let made = (|| -> rhi_vk::Result<Pipeline> {
            let vs = Shader::from_wgsl(ctx, src, Stage::Vertex, "vs")?;
            let fs = Shader::from_wgsl(ctx, src, Stage::Fragment, "fs")?;
            let blend = Some(p::Blend {
                src: if smoke { vk::BlendFactor::ONE } else { vk::BlendFactor::ZERO },
                dst: if smoke { vk::BlendFactor::ONE_MINUS_SRC_ALPHA } else { vk::BlendFactor::SRC_COLOR },
                op: vk::BlendOp::ADD,
                src_alpha: vk::BlendFactor::ZERO,
                dst_alpha: vk::BlendFactor::ONE,
                op_alpha: vk::BlendOp::ADD,
            });
            use vk::ColorComponentFlags as C;
            let color = [p::ColorTarget { format: COLOR_FORMAT, blend, write: C::R | C::G | C::B }];
            let f4 = vk::Format::R32G32B32A32_SFLOAT;
            let fmts = [vk::Format::R32G32_SFLOAT, vk::Format::R32G32_SFLOAT, f4, f4, f4, f4, vk::Format::R8G8B8A8_UNORM];
            let vb = p::VertexBuffer {
                stride: DECAL_STRIDE,
                per_instance: false,
                attributes: DECAL_ATTRS.iter().zip(fmts).map(|(&(loc, off), f)| (loc, f, off)).collect(),
            };
            Pipeline::graphics(
                ctx,
                &p::GraphicsDesc {
                    vertex: &vs,
                    fragment: Some(&fs),
                    buffers: &[vb],
                    topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                    cull: vk::CullModeFlags::NONE,
                    front_ccw: true,
                    color: &color,
                    depth: None,
                    sets: &[&self.decal_set, tex_set],
                    push: 0,
                },
            )
        })();
        match made {
            Ok(pp) if smoke => self.smoke = Some(pp),
            Ok(pp) => self.decal = Some(pp),
            Err(e) => eprintln!("native vk: {kind:?} pipeline: {e}"),
        }
        if smoke { self.smoke.is_some() } else { self.decal.is_some() }
    }

    fn pipeline(&mut self, ctx: &Arc<Context>, tex_set: &SetLayout, key: FxKey) -> bool {
        if self.pipes.contains_key(&key) {
            return true;
        }
        let blend = key.blend.map(|b| p::Blend {
            src: factor(b.src),
            dst: factor(b.dst),
            op: match b.op {
                Op::Add => vk::BlendOp::ADD,
                Op::ReverseSubtract => vk::BlendOp::REVERSE_SUBTRACT,
            },
            src_alpha: vk::BlendFactor::ONE,
            dst_alpha: vk::BlendFactor::ZERO,
            op_alpha: vk::BlendOp::ADD,
        });
        use vk::ColorComponentFlags as C;
        let write = match key.mask {
            1 => C::R | C::G | C::B,
            2 => C::A,
            3 => C::empty(),
            _ => C::RGBA,
        };
        let color = [p::ColorTarget { format: COLOR_FORMAT, blend, write }];
        let depth = key.depth.map(|(test, write)| p::Depth { format: DEPTH_FORMAT, test: true, write, compare: compare(test) });
        let fmts = [
            vk::Format::R32G32_SFLOAT,
            vk::Format::R32G32_SFLOAT,
            vk::Format::R32G32_SFLOAT,
            vk::Format::R8G8B8A8_UNORM,
            vk::Format::R32_SFLOAT,
        ];
        let vb = p::VertexBuffer {
            stride: FX_STRIDE,
            per_instance: false,
            attributes: FX_ATTRS.iter().zip(fmts).map(|(&(loc, off), f)| (loc, f, off)).collect(),
        };
        let pipe = Pipeline::graphics(
            ctx,
            &p::GraphicsDesc {
                vertex: &self.vs,
                fragment: Some(&self.fs),
                buffers: &[vb],
                topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                cull: vk::CullModeFlags::NONE,
                front_ccw: true,
                color: &color,
                depth,
                sets: &[&self.set, tex_set],
                push: 0,
            },
        );
        match pipe {
            Ok(pp) => {
                self.pipes.insert(key, pp);
                true
            }
            Err(e) => {
                eprintln!("native vk: fx pipeline {key:?}: {e}");
                false
            }
        }
    }
}

impl VkNative {
    /// The draws of one fx item (as `Backend::encode_fx` makes them).
    pub(super) fn fx_draws(&mut self, ctx: &Arc<Context>, t: &Target, set: &FxSet, depth_view: Option<vk::ImageView>, out: &mut Vec<Draw>, w: &mut Writes) {
        let mut prepared = self.prep.prepare_fx(t, set);
        if depth_view.is_none() {
            prepared.decals.clear();
        }
        if prepared.recs.is_empty() && prepared.decals.is_empty() {
            return;
        }
        if self.fx.is_none() {
            match FxState::new(ctx, self.persist.is_some()) {
                Ok(s) => self.fx = Some(s),
                Err(e) => {
                    eprintln!("native vk: fx shaders: {e}");
                    return;
                }
            }
        }
        let vbs: Vec<(vk::Buffer, u64)> =
            prepared.vertices.iter().map(|v| self.slots[self.cur].arena.alloc(ctx, bytemuck::cast_slice(v))).collect();
        for r in &prepared.recs {
            let view = match r.tex {
                Tex::Dummy => self.dummy.view,
                Tex::Native(k) => match self.textures.get(&k) {
                    Some(i) => i.view,
                    None => continue,
                },
            };
            if !self.fx.as_mut().expect("made above").pipeline(ctx, &self.parts.tex_set, r.key) {
                continue;
            }
            let set1 = self.tex_group(view, r.sampler, &mut w.imgs);
            let size = std::mem::size_of_val(&r.params) as u64;
            let (set0, dyn0) = if self.persist.is_some() {
                let buf = self.draw_reserve(size);
                let at = self.draw_put(bytemuck::bytes_of(&r.params));
                let set0 = match self.persist.as_ref().and_then(|p| p.fx.get(&buf).copied()) {
                    Some(s) => s,
                    None => {
                        let s = self.keep_set(Kind3::Fx);
                        w.bufs.push((s, 0, vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC, vk::DescriptorBufferInfo { buffer: buf, offset: 0, range: size }));
                        self.persist.as_mut().expect("persistent").fx.insert(buf, s);
                        s
                    }
                };
                (set0, ([at, 0, 0], 1))
            } else {
                let set0 = self.alloc_set(Kind3::Fx);
                let u = self.slots[self.cur].arena.alloc(ctx, bytemuck::bytes_of(&r.params));
                w.bufs.push((set0, 0, vk::DescriptorType::UNIFORM_BUFFER, vk::DescriptorBufferInfo { buffer: u.0, offset: u.1, range: size }));
                (set0, ([0; 3], 0))
            };
            out.push(Draw {
                mat: None,
                pipe: DrawPipe::Fx(r.key),
                sets: [set0, set1],
                first: 0,
                count: prepared.vertices[r.verts].len() as u32,
                vb: Some(vbs[r.verts]),
                fix: r.fix,
                shadow: None,
                indirect: None,
                index: None,
                dyn0,
                dyn_mat: None,
                instances: 1,
            });
        }
        // Realistic blood and smoke, after the item's other draws.
        let Some(depth_view) = depth_view else { return };
        for r in &prepared.decals {
            if !self.fx.as_mut().expect("made above").decal_pipeline(ctx, &self.parts.tex_set, r.kind) {
                continue;
            }
            let view = match r.tex {
                Tex::Dummy => self.dummy.view,
                Tex::Native(k) => match self.textures.get(&k) {
                    Some(i) => i.view,
                    None => continue,
                },
            };
            let view2 = match r.tex2 {
                Tex::Native(k) => self.textures.get(&k).map_or(self.dummy.view, |i| i.view),
                Tex::Dummy => self.dummy.view,
            };
            let verts = &prepared.decal_vertices[r.verts];
            let vb = self.slots[self.cur].arena.alloc(ctx, bytemuck::cast_slice(verts));
            let set0 = self.alloc_set(Kind3::FxDecal);
            let set1 = self.tex_group(view, r.sampler, &mut w.imgs);
            let params = r.uniform();
            let u = self.slots[self.cur].arena.alloc(ctx, &params);
            w.bufs.push((
                set0,
                0,
                vk::DescriptorType::UNIFORM_BUFFER,
                vk::DescriptorBufferInfo { buffer: u.0, offset: u.1, range: params.len() as u64 },
            ));
            w.raw_imgs.push((set0, 1, depth_view));
            w.raw_imgs.push((set0, 2, view2));
            out.push(Draw {
                mat: None,
                pipe: DrawPipe::Decal(r.kind),
                sets: [set0, set1],
                first: 0,
                count: verts.len() as u32,
                vb: Some(vb),
                fix: 1.0,
                shadow: None,
                indirect: None,
                index: None,
                dyn0: ([0; 3], 0),
                dyn_mat: None,
                instances: 1,
            });
        }
    }
}

