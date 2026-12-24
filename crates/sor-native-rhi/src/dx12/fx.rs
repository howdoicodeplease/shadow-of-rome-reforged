//! Particles, blood decals and water on D3D12: the records
//! [`crate::prep_more`] makes, recorded in the same hand-over as the
//! models and level geometry around them, drawn with `fx.wgsl` (vertex buffer input,
//! GS blend with the `FIX` constant as the blend factor).

use std::collections::HashMap;

use rhi_dx12::pipeline::{
    self as p, Binding, DescriptorSet, Kind as BindKind, Pipeline, SetLayout,
};
use rhi_dx12::resource::ImageUsage;
use rhi_dx12::shader::{Shader, Stage};
use rhi_dx12::windows::Win32::Graphics::Direct3D12::*;
use rhi_dx12::windows::Win32::Graphics::Dxgi::Common::*;
use sor_native::fx::FxSet;
use sor_native::items::DepthTest;

use super::{Draw, Dx12Native, COLOR_FORMAT, DEPTH_FORMAT};
use crate::prep_more::{Factor, FxKey, Op, DECAL_ATTRS, DECAL_STRIDE, DECAL_WGSL, SMOKE_WGSL, DecalKind, FX_ATTRS, FX_STRIDE, FX_WGSL};
use crate::{Target, Tex};

/// The fx shaders, set layout and pipelines (made on first use).
pub(super) struct FxState {
    vs: Shader,
    fs: Shader,
    pub(super) set: SetLayout,
    pipes: HashMap<FxKey, Pipeline>,
    /// Realistic blood (`decal.wgsl`): uniform + scene depth, and its one
    /// pipeline (made on first use; `None` until then or when it failed).
    pub(super) decal_set: SetLayout,
    decal: Option<Pipeline>,
    decal_tried: bool,
    /// Fire smoke (`smoke.wgsl`), as `decal`.
    smoke: Option<Pipeline>,
    smoke_tried: bool,
}

fn factor(f: Factor) -> D3D12_BLEND {
    match f {
        Factor::Zero => D3D12_BLEND_ZERO,
        Factor::One => D3D12_BLEND_ONE,
        Factor::SrcAlpha => D3D12_BLEND_SRC_ALPHA,
        Factor::OneMinusSrcAlpha => D3D12_BLEND_INV_SRC_ALPHA,
        Factor::DstAlpha => D3D12_BLEND_DEST_ALPHA,
        Factor::OneMinusDstAlpha => D3D12_BLEND_INV_DEST_ALPHA,
        Factor::Constant => D3D12_BLEND_BLEND_FACTOR,
        Factor::OneMinusConstant => D3D12_BLEND_INV_BLEND_FACTOR,
        Factor::SrcColor => D3D12_BLEND_SRC_COLOR,
    }
}

pub(super) fn compare(t: DepthTest) -> D3D12_COMPARISON_FUNC {
    match t {
        DepthTest::Always => D3D12_COMPARISON_FUNC_ALWAYS,
        DepthTest::GreaterEqual => D3D12_COMPARISON_FUNC_GREATER_EQUAL,
        DepthTest::Greater => D3D12_COMPARISON_FUNC_GREATER,
        DepthTest::Never => D3D12_COMPARISON_FUNC_NEVER,
    }
}

impl FxState {
    pub(super) fn new(ctx: &std::sync::Arc<rhi_dx12::Context>) -> rhi_dx12::Result<Self> {
        Ok(FxState {
            vs: Shader::from_wgsl(ctx, FX_WGSL, Stage::Vertex, "vs")?,
            fs: Shader::from_wgsl(ctx, FX_WGSL, Stage::Fragment, "fs")?,
            set: SetLayout::new(
                ctx,
                &[Binding {
                    binding: 0,
                    kind: BindKind::Uniform,
                    count: 1,
                }],
            )?,
            pipes: HashMap::new(),
            decal_set: SetLayout::new(
                ctx,
                &[
                    Binding {
                        binding: 0,
                        kind: BindKind::Uniform,
                        count: 1,
                    },
                    Binding {
                        binding: 1,
                        kind: BindKind::Texture,
                        count: 1,
                    },
                    Binding {
                        binding: 2,
                        kind: BindKind::Texture,
                        count: 1,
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
    /// fire smoke one (premultiplied over it); no depth (rendering is begun
    /// without it while the depth is read).
    fn decal_pipeline(&mut self, ctx: &std::sync::Arc<rhi_dx12::Context>, tex_set: &SetLayout, kind: DecalKind) -> bool {
        let smoke = kind == DecalKind::Smoke;
        let tried = if smoke { &mut self.smoke_tried } else { &mut self.decal_tried };
        if std::mem::replace(tried, true) {
            return if smoke { self.smoke.is_some() } else { self.decal.is_some() };
        }
        let src = if smoke { SMOKE_WGSL } else { DECAL_WGSL };
        let made = (|| -> rhi_dx12::Result<Pipeline> {
            let vs = Shader::from_wgsl(ctx, src, Stage::Vertex, "vs")?;
            let fs = Shader::from_wgsl(ctx, src, Stage::Fragment, "fs")?;
            let blend = Some(p::Blend {
                src: if smoke { D3D12_BLEND_ONE } else { D3D12_BLEND_ZERO },
                dst: if smoke { D3D12_BLEND_INV_SRC_ALPHA } else { D3D12_BLEND_SRC_COLOR },
                op: D3D12_BLEND_OP_ADD,
                src_alpha: D3D12_BLEND_ZERO,
                dst_alpha: D3D12_BLEND_ONE,
                op_alpha: D3D12_BLEND_OP_ADD,
            });
            let write = (D3D12_COLOR_WRITE_ENABLE_RED.0 | D3D12_COLOR_WRITE_ENABLE_GREEN.0 | D3D12_COLOR_WRITE_ENABLE_BLUE.0) as u8;
            let color = [p::ColorTarget {
                format: COLOR_FORMAT,
                blend,
                write,
            }];
            let f4 = DXGI_FORMAT_R32G32B32A32_FLOAT;
            let fmts = [DXGI_FORMAT_R32G32_FLOAT, DXGI_FORMAT_R32G32_FLOAT, f4, f4, f4, f4, DXGI_FORMAT_R8G8B8A8_UNORM];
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
                    topology: p::Topology::TriangleList,
                    cull: p::Cull::None,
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
            Err(e) => eprintln!("native dx12: {kind:?} pipeline: {e}"),
        }
        if smoke { self.smoke.is_some() } else { self.decal.is_some() }
    }

    fn pipeline(
        &mut self,
        ctx: &std::sync::Arc<rhi_dx12::Context>,
        tex_set: &SetLayout,
        key: FxKey,
    ) -> Option<&Pipeline> {
        if !self.pipes.contains_key(&key) {
            let blend = key.blend.map(|b| p::Blend {
                src: factor(b.src),
                dst: factor(b.dst),
                op: match b.op {
                    Op::Add => D3D12_BLEND_OP_ADD,
                    Op::ReverseSubtract => D3D12_BLEND_OP_REV_SUBTRACT,
                },
                src_alpha: D3D12_BLEND_ONE,
                dst_alpha: D3D12_BLEND_ZERO,
                op_alpha: D3D12_BLEND_OP_ADD,
            });
            let write = match key.mask {
                1 => {
                    (D3D12_COLOR_WRITE_ENABLE_RED.0
                        | D3D12_COLOR_WRITE_ENABLE_GREEN.0
                        | D3D12_COLOR_WRITE_ENABLE_BLUE.0) as u8
                }
                2 => D3D12_COLOR_WRITE_ENABLE_ALPHA.0 as u8,
                3 => 0,
                _ => p::WRITE_ALL,
            };
            let color = [p::ColorTarget {
                format: COLOR_FORMAT,
                blend,
                write,
            }];
            let depth = key.depth.map(|(test, write)| p::Depth {
                format: DEPTH_FORMAT,
                test: true,
                write,
                compare: compare(test),
            });
            let fmts = [
                DXGI_FORMAT_R32G32_FLOAT,
                DXGI_FORMAT_R32G32_FLOAT,
                DXGI_FORMAT_R32G32_FLOAT,
                DXGI_FORMAT_R8G8B8A8_UNORM,
                DXGI_FORMAT_R32_FLOAT,
            ];
            let vb = p::VertexBuffer {
                stride: FX_STRIDE,
                per_instance: false,
                attributes: FX_ATTRS
                    .iter()
                    .zip(fmts)
                    .map(|(&(loc, off), f)| (loc, f, off))
                    .collect(),
            };
            let pipe = Pipeline::graphics(
                ctx,
                &p::GraphicsDesc {
                    vertex: &self.vs,
                    fragment: Some(&self.fs),
                    buffers: &[vb],
                    topology: p::Topology::TriangleList,
                    cull: p::Cull::None,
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
                }
                Err(e) => {
                    eprintln!("native dx12: fx pipeline {key:?}: {e}");
                    return None;
                }
            }
        }
        self.pipes.get(&key)
    }
}

/// One fx draw, ready to record.
pub(super) struct FxDraw {
    key: FxKey,
    sets: [DescriptorSet; 2],
    vb: D3D12_VERTEX_BUFFER_VIEW,
    n: u32,
    fix: f32,
    /// Realistic blood (the decal pipeline): rendered colour only, with
    /// this depth (the target's) read as a texture.
    pub(super) decal: Option<ID3D12Resource>,
    /// With `decal`: which of the two pipelines.
    kind: DecalKind,
}

impl Dx12Native {
    /// The draws of one fx item (as `Backend::encode_fx` makes them),
    /// appended to `out`: vertices go to the frame arena.
    pub(super) fn fx_draws(&mut self, t: &Target, set: &FxSet, depth_key: Option<usize>, out: &mut Vec<Draw>) {
        let mut prepared = self.prep.prepare_fx(t, set);
        // Realistic blood reads the target's depth: without a sampleable
        // one it is not drawn.
        let depth = depth_key.and_then(|k| self.depths.get(&k)).filter(|w| w.color.usage.contains(ImageUsage::SAMPLED)).map(|w| w.color.raw.clone());
        if depth.is_none() {
            prepared.decals.clear();
        }
        if prepared.recs.is_empty() && prepared.decals.is_empty() {
            return;
        }
        if self.fx.is_none() {
            match FxState::new(&self.ctx) {
                Ok(s) => self.fx = Some(s),
                Err(e) => {
                    eprintln!("native dx12: fx shaders: {e}");
                    return;
                }
            }
        }
        let ctx = self.ctx.clone();
        let mut vbs = Vec::with_capacity(prepared.vertices.len());
        for v in &prepared.vertices {
            let bytes: &[u8] = bytemuck::cast_slice(v);
            let (c, off) = self.slots[self.cur].arena.alloc(&ctx, bytes);
            let addr = self.slots[self.cur].arena.chunks[c].address() + off;
            vbs.push(D3D12_VERTEX_BUFFER_VIEW {
                BufferLocation: addr,
                SizeInBytes: bytes.len() as u32,
                StrideInBytes: FX_STRIDE,
            });
        }
        for r in &prepared.recs {
            if let Tex::Native(k) = r.tex {
                if !self.textures.contains_key(&k) {
                    continue;
                }
            }
            {
                let fx = self.fx.as_mut().expect("made above");
                if fx.pipeline(&ctx, &self.parts.tex_set, r.key).is_none() {
                    continue;
                }
            }
            let set0 = self.alloc_set(3);
            let set1 = self.alloc_set(2);
            let slot = &mut self.slots[self.cur];
            let u = slot.arena.alloc(&ctx, bytemuck::bytes_of(&r.params));
            let pool = &slot.pools[slot.pool_at];
            pool.write_buffer(
                &set0,
                0,
                BindKind::Uniform,
                &slot.arena.chunks[u.0],
                u.1,
                std::mem::size_of_val(&r.params) as u64,
            );
            let img = match r.tex {
                Tex::Dummy => &self.dummy,
                Tex::Native(k) => &self.textures[&k],
            };
            pool.write_image(&set1, 0, 0, BindKind::Texture, img);
            pool.write_sampler(&set1, 1, &self.samplers[r.sampler]);
            out.push(Draw::Fx(FxDraw {
                key: r.key,
                sets: [set0, set1],
                vb: vbs[r.verts],
                n: prepared.vertices[r.verts].len() as u32,
                fix: r.fix,
                decal: None,
                kind: DecalKind::Blood,
            }));
        }
        // Realistic blood and smoke, after the item's other draws.
        let Some(depth) = depth else { return };
        for r in &prepared.decals {
            if !self.fx.as_mut().expect("made above").decal_pipeline(&ctx, &self.parts.tex_set, r.kind) {
                continue;
            }
            if let Tex::Native(k) = r.tex {
                if !self.textures.contains_key(&k) {
                    continue;
                }
            }
            let verts = &prepared.decal_vertices[r.verts];
            let bytes: &[u8] = bytemuck::cast_slice(verts);
            let (c, off) = self.slots[self.cur].arena.alloc(&ctx, bytes);
            let vb = D3D12_VERTEX_BUFFER_VIEW {
                BufferLocation: self.slots[self.cur].arena.chunks[c].address() + off,
                SizeInBytes: bytes.len() as u32,
                StrideInBytes: DECAL_STRIDE,
            };
            let set0 = self.alloc_set(9);
            let set1 = self.alloc_set(2);
            let Some(depth_img) = depth_key.and_then(|k| self.depths.get(&k)).map(|w| &w.color) else { return };
            let slot = &mut self.slots[self.cur];
            let params = r.uniform();
            let u = slot.arena.alloc(&ctx, &params);
            let pool = &slot.pools[slot.pool_at];
            pool.write_buffer(
                &set0,
                0,
                BindKind::Uniform,
                &slot.arena.chunks[u.0],
                u.1,
                params.len() as u64,
            );
            pool.write_image(&set0, 1, 0, BindKind::Texture, depth_img);
            let img2 = match r.tex2 {
                Tex::Native(k) => self.textures.get(&k).unwrap_or(&self.dummy),
                Tex::Dummy => &self.dummy,
            };
            pool.write_image(&set0, 2, 0, BindKind::Texture, img2);
            let img = match r.tex {
                Tex::Dummy => &self.dummy,
                Tex::Native(k) => &self.textures[&k],
            };
            pool.write_image(&set1, 0, 0, BindKind::Texture, img);
            pool.write_sampler(&set1, 1, &self.samplers[r.sampler]);
            out.push(Draw::Fx(FxDraw {
                key: FxKey { mask: 1, blend: None, depth: None },
                sets: [set0, set1],
                vb,
                n: verts.len() as u32,
                fix: 1.0,
                decal: Some(depth.clone()),
                kind: r.kind,
            }));
        }
    }

    /// Records one fx draw inside the hand-over's rendering.
    pub(super) fn record_fx(&self, cl: &ID3D12GraphicsCommandList, d: &FxDraw) {
        let p = match d.decal {
            Some(_) => self.fx.as_ref().and_then(|f| if d.kind == DecalKind::Smoke { f.smoke.as_ref() } else { f.decal.as_ref() }),
            None => self.fx.as_ref().and_then(|f| f.pipes.get(&d.key)),
        };
        let Some(p) = p else {
            return;
        };
        p.bind(cl);
        p.bind_set(cl, 0, &d.sets[0]);
        p.bind_set(cl, 1, &d.sets[1]);
        // SAFETY: recording with pipeline, tables and targets set; the
        // vertex view points into this slot's arena, live until its fence
        // passes.
        unsafe {
            cl.OMSetBlendFactor(Some(&[d.fix; 4]));
            cl.IASetVertexBuffers(0, Some(&[d.vb]));
            cl.DrawInstanced(d.n, 1, 0, 0);
        }
    }
}
