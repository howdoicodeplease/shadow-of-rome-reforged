//! Particles, blood decals and water on Vulkan: the records
//! [`crate::prep_more`] makes, recorded in the same hand-over as the models
//! and level geometry around them, with `fx.wgsl` (vertex buffer input, GS
//! blend with `FIX` as the blend constant).

use std::collections::HashMap;
use std::sync::Arc;

use rhi_vk::ash::vk;
use rhi_vk::pipeline::{self as p, Pipeline, SetLayout};
use rhi_vk::shader::{Shader, Stage};
use rhi_vk::Context;
use sor_native::fx::FxSet;

use super::{compare, Draw, DrawPipe, Kind3, VkNative, Writes, COLOR_FORMAT, DEPTH_FORMAT};
use crate::prep_more::{Factor, FxKey, Op, FX_ATTRS, FX_STRIDE, FX_WGSL};
use crate::{Target, Tex};

/// The fx shaders, set layout and pipelines.
pub(super) struct FxState {
    vs: Shader,
    fs: Shader,
    pub(super) set: SetLayout,
    pub(super) pipes: HashMap<FxKey, Pipeline>,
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
    }
}

impl FxState {
    fn new(ctx: &Arc<Context>) -> rhi_vk::Result<Self> {
        Ok(FxState {
            vs: Shader::from_wgsl(ctx, FX_WGSL, Stage::Vertex, "vs")?,
            fs: Shader::from_wgsl(ctx, FX_WGSL, Stage::Fragment, "fs")?,
            set: SetLayout::new(ctx, &[super::uniform()])?,
            pipes: HashMap::new(),
        })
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
    pub(super) fn fx_draws(&mut self, ctx: &Arc<Context>, t: &Target, set: &FxSet, out: &mut Vec<Draw>, w: &mut Writes) {
        let prepared = self.prep.prepare_fx(t, set);
        if prepared.recs.is_empty() {
            return;
        }
        if self.fx.is_none() {
            match FxState::new(ctx) {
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
            if !self.fx.as_mut().expect("made above").pipeline(ctx, &self.tex_set, r.key) {
                continue;
            }
            let set0 = self.alloc_set(Kind3::Fx);
            let set1 = self.alloc_set(Kind3::Tex);
            let u = self.slots[self.cur].arena.alloc(ctx, bytemuck::bytes_of(&r.params));
            w.bufs.push((
                set0,
                0,
                vk::DescriptorType::UNIFORM_BUFFER,
                vk::DescriptorBufferInfo { buffer: u.0, offset: u.1, range: std::mem::size_of_val(&r.params) as u64 },
            ));
            w.imgs.push((set1, view, self.samplers[r.sampler]));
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
                dyn0: ([0; 3], 0),
                dyn_mat: None,
            instances: 1,
            });
        }
    }
}

