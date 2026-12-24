//! The GS draw path on D3D12: a `sor-render` flush ([`GsBatch`]) recorded
//! with `gs.wgsl` on the shared queue, after the integration's hand-over
//! passes put every target in its render-target (or depth-write) state
//! and every sampled texture in wgpu's shader-read state. Nothing here
//! changes a wgpu texture's state.

use sor_fast::HashMap;
use std::sync::Arc;

use rhi_dx12::cmd::{Targets, Use};
use rhi_dx12::pipeline::{self as p, Binding, DescriptorSet, Kind as BindKind, Pipeline, SetLayout};
use rhi_dx12::resource::{Extent, Image, ImageUsage, Sampler};
use rhi_dx12::shader::{Shader, Stage};
use rhi_dx12::windows::core::Interface;
use rhi_dx12::windows::Win32::Foundation::RECT;
use rhi_dx12::windows::Win32::Graphics::Direct3D12::*;
use rhi_dx12::windows::Win32::Graphics::Dxgi::Common::*;
use rhi_dx12::Context;

use super::{Dx12Native, DEPTH_FORMAT};
use crate::gs::{GsBatch, GsPipe, GS_ATTRS, GS_STRIDE, GS_WGSL};

/// Frames a wrapped sampled texture may go unused before its views go.
const VIEW_FRAMES: u64 = 3;

pub(super) struct GsState {
    vs: Shader,
    fs: Shader,
    pub(super) uset: SetLayout,
    pub(super) tset: SetLayout,
    /// `gs.wgsl` bindings 3 and 4: smooth repeat and clamp.
    samplers: [Sampler; 2],
    pipes: HashMap<(GsPipe, i32), Pipeline>,
    /// Shader views of wgpu textures, by resource.
    views: HashMap<usize, (Image, gpu::Texture, u64)>,
    /// The current flush's data: (batch id, slot, uniforms, vertices,
    /// vertex bytes); uniforms and vertices live in that slot's arena.
    data: Option<(u64, usize, (usize, u64), (usize, u64), u64)>,
}

pub(super) fn factor(f: gpu::BlendFactor) -> D3D12_BLEND {
    use gpu::BlendFactor as F;
    match f {
        F::Zero => D3D12_BLEND_ZERO,
        F::One => D3D12_BLEND_ONE,
        F::Src => D3D12_BLEND_SRC_COLOR,
        F::OneMinusSrc => D3D12_BLEND_INV_SRC_COLOR,
        F::SrcAlpha => D3D12_BLEND_SRC_ALPHA,
        F::OneMinusSrcAlpha => D3D12_BLEND_INV_SRC_ALPHA,
        F::Dst => D3D12_BLEND_DEST_COLOR,
        F::OneMinusDst => D3D12_BLEND_INV_DEST_COLOR,
        F::DstAlpha => D3D12_BLEND_DEST_ALPHA,
        F::OneMinusDstAlpha => D3D12_BLEND_INV_DEST_ALPHA,
        F::SrcAlphaSaturated => D3D12_BLEND_SRC_ALPHA_SAT,
        F::Constant => D3D12_BLEND_BLEND_FACTOR,
        F::OneMinusConstant => D3D12_BLEND_INV_BLEND_FACTOR,
        F::Src1 => D3D12_BLEND_SRC1_COLOR,
        F::OneMinusSrc1 => D3D12_BLEND_INV_SRC1_COLOR,
        F::Src1Alpha => D3D12_BLEND_SRC1_ALPHA,
        F::OneMinusSrc1Alpha => D3D12_BLEND_INV_SRC1_ALPHA,
    }
}

pub(super) fn op(o: gpu::BlendOperation) -> D3D12_BLEND_OP {
    match o {
        gpu::BlendOperation::Add => D3D12_BLEND_OP_ADD,
        gpu::BlendOperation::Subtract => D3D12_BLEND_OP_SUBTRACT,
        gpu::BlendOperation::ReverseSubtract => D3D12_BLEND_OP_REV_SUBTRACT,
        gpu::BlendOperation::Min => D3D12_BLEND_OP_MIN,
        gpu::BlendOperation::Max => D3D12_BLEND_OP_MAX,
    }
}

fn cmp(c: gpu::CompareFunction) -> D3D12_COMPARISON_FUNC {
    use gpu::CompareFunction as C;
    match c {
        C::Never => D3D12_COMPARISON_FUNC_NEVER,
        C::Less => D3D12_COMPARISON_FUNC_LESS,
        C::Equal => D3D12_COMPARISON_FUNC_EQUAL,
        C::LessEqual => D3D12_COMPARISON_FUNC_LESS_EQUAL,
        C::Greater => D3D12_COMPARISON_FUNC_GREATER,
        C::NotEqual => D3D12_COMPARISON_FUNC_NOT_EQUAL,
        C::GreaterEqual => D3D12_COMPARISON_FUNC_GREATER_EQUAL,
        C::Always => D3D12_COMPARISON_FUNC_ALWAYS,
    }
}

/// The DXGI format of a wgpu texture format this path meets (`None`:
/// unknown, wgpu draws the batch).
pub(super) fn dxgi(f: gpu::TextureFormat) -> Option<DXGI_FORMAT> {
    use gpu::TextureFormat as T;
    Some(match f {
        T::Rgba8Unorm => DXGI_FORMAT_R8G8B8A8_UNORM,
        T::Rgba8UnormSrgb => DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
        T::Bgra8Unorm => DXGI_FORMAT_B8G8R8A8_UNORM,
        T::Rgba16Float => DXGI_FORMAT_R16G16B16A16_FLOAT,
        T::Rgba32Float => DXGI_FORMAT_R32G32B32A32_FLOAT,
        T::R8Unorm => DXGI_FORMAT_R8_UNORM,
        T::R16Float => DXGI_FORMAT_R16_FLOAT,
        T::R32Float => DXGI_FORMAT_R32_FLOAT,
        T::Rg16Float => DXGI_FORMAT_R16G16_FLOAT,
        T::Depth32Float => DEPTH_FORMAT,
        _ => return None,
    })
}

impl GsState {
    fn new(ctx: &Arc<Context>) -> rhi_dx12::Result<Self> {
        let tex = |binding| Binding { binding, kind: BindKind::Texture, count: 1 };
        let smp = |binding| Binding { binding, kind: BindKind::Sampler, count: 1 };
        let sampler = |a| {
            // As `sor-render`'s: linear, mipmapped, 16x anisotropy, LOD
            // 0..32 (wgpu's defaults).
            Sampler::from_desc(
                ctx,
                &D3D12_SAMPLER_DESC {
                    Filter: D3D12_FILTER_ANISOTROPIC,
                    AddressU: a,
                    AddressV: a,
                    AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
                    MipLODBias: 0.0,
                    MaxAnisotropy: 16,
                    ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
                    BorderColor: [0.0; 4],
                    MinLOD: 0.0,
                    MaxLOD: 32.0,
                },
            )
        };
        Ok(GsState {
            vs: Shader::from_wgsl(ctx, GS_WGSL, Stage::Vertex, "vs")?,
            fs: Shader::from_wgsl(ctx, GS_WGSL, Stage::Fragment, "fs")?,
            uset: SetLayout::new(ctx, &[Binding { binding: 0, kind: BindKind::Uniform, count: 1 }])?,
            tset: SetLayout::new(ctx, &[tex(0), tex(1), tex(2), smp(3), smp(4), tex(5)])?,
            samplers: [sampler(D3D12_TEXTURE_ADDRESS_MODE_WRAP)?, sampler(D3D12_TEXTURE_ADDRESS_MODE_CLAMP)?],
            pipes: HashMap::new(),
            views: HashMap::new(),
            data: None,
        })
    }

    fn pipeline(&mut self, ctx: &Arc<Context>, key: GsPipe, format: DXGI_FORMAT) -> bool {
        if self.pipes.contains_key(&(key, format.0)) {
            return true;
        }
        let blend = key.blend.map(|(s, d, o)| {
            let (sa, da) = if key.ui { (D3D12_BLEND_ZERO, factor(d)) } else { (D3D12_BLEND_ONE, D3D12_BLEND_ZERO) };
            p::Blend { src: factor(s), dst: factor(d), op: op(o), src_alpha: sa, dst_alpha: da, op_alpha: D3D12_BLEND_OP_ADD }
        });
        let color = [p::ColorTarget { format, blend, write: (key.write_mask & 0xf) as u8 }];
        let depth = key.depth.map(|(c, write)| p::Depth { format: DEPTH_FORMAT, test: true, write, compare: cmp(c) });
        let fmts = [DXGI_FORMAT_R32G32B32_FLOAT, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R32G32B32_FLOAT, DXGI_FORMAT_R32_FLOAT];
        let vb = p::VertexBuffer {
            stride: GS_STRIDE,
            per_instance: false,
            attributes: GS_ATTRS.iter().zip(fmts).map(|(&(loc, off), f)| (loc, f, off)).collect(),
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
                sets: &[&self.uset, &self.tset],
                push: 0,
            },
        );
        match pipe {
            Ok(pp) => {
                self.pipes.insert((key, format.0), pp);
                true
            }
            Err(e) => {
                eprintln!("native dx12: gs pipeline {key:?}: {e}");
                false
            }
        }
    }

    /// A shader view of `view`'s texture (whole texture, as `sor-render`
    /// makes its views), made once.
    pub(super) fn view(&mut self, ctx: &Arc<Context>, view: &gpu::TextureView, frame: u64) -> Option<usize> {
        let tex = view.texture();
        let raw = tex.raw_dx12()?;
        let key = raw.as_raw() as usize;
        if let Some(v) = self.views.get_mut(&key) {
            v.2 = frame;
            return Some(key);
        }
        let format = dxgi(tex.format())?;
        let img = Image::from_raw(ctx, raw, format, tex.width(), tex.height(), tex.mip_level_count(), ImageUsage::SAMPLED).ok()?;
        self.views.insert(key, (img, tex.clone(), frame));
        Some(key)
    }

    /// (views, pipelines) held, for `SOR_DX12_STATS`.
    pub(super) fn counts(&self) -> (usize, usize) {
        (self.views.len(), self.pipes.len())
    }

    /// The image behind a key from [`GsState::view`].
    pub(super) fn image(&self, key: usize) -> &Image {
        &self.views[&key].0
    }
}

struct Draw {
    key: (GsPipe, i32),
    uset: usize,
    tset: usize,
    first: u32,
    count: u32,
    scissor: [u32; 4],
    constant: f32,
}

struct Pass {
    rtv: D3D12_CPU_DESCRIPTOR_HANDLE,
    dsv: Option<D3D12_CPU_DESCRIPTOR_HANDLE>,
    size: [u32; 2],
    draws: Vec<Draw>,
}

impl Dx12Native {
    /// Makes the GS shaders and layouts; false when they cannot be made
    /// (the caller keeps the GS path on wgpu).
    pub fn gs_ready(&mut self) -> bool {
        if self.gs.is_none() {
            match GsState::new(&self.ctx) {
                Ok(s) => self.gs = Some(Box::new(s)),
                Err(e) => {
                    eprintln!("native dx12: gs shaders: {e}");
                    return false;
                }
            }
        }
        true
    }

    /// Lets go of shader views of wgpu textures unused for a few frames
    /// (from `end_frame`).
    pub(super) fn gs_end_frame(&mut self) {
        let frame = self.frame;
        let Some(gs) = self.gs.as_deref_mut() else { return };
        let old: Vec<usize> = gs.views.iter().filter(|(_, v)| v.2 + VIEW_FRAMES < frame).map(|(&k, _)| k).collect();
        for k in old {
            if let Some((img, tex, _)) = gs.views.remove(&k) {
                let g = &mut self.slots[self.cur].garbage;
                g.images.push(img);
                g.wgpu.push(tex);
            }
        }
    }

    /// Records one `sor-render` flush and executes it on the shared queue
    /// (call right after submitting wgpu's work, hand-overs included).
    /// False when nothing was recorded because a handle or format could
    /// not be had (nothing was drawn).
    pub fn encode_gs(&mut self, batch: &GsBatch) -> bool {
        self.encode_gs_many(std::slice::from_ref(batch), None)
    }

    /// [`Dx12Native::encode_gs`] for several groups of one flush (same
    /// id, uniforms and vertices) in one list, after all their hand-overs
    /// were submitted. A texture can be rendered into in one group and
    /// sampled in another: wgpu left each in the state of the last
    /// hand-over that used it, so the list moves each to what its group
    /// wants and, at the end, back to that state (which wgpu's tracking
    /// holds). With `enc` the draws go into it, after its hand-overs, and
    /// to the queue with the rest of the frame (only when textures rest in
    /// one layout: `layouts_on`).
    pub fn encode_gs_many(&mut self, batches: &[GsBatch], enc: Option<&mut gpu::CommandEncoder>) -> bool {
        if batches.iter().all(|b| b.passes.iter().all(|p| p.draws.is_empty())) {
            return true;
        }
        if !self.gs_ready() {
            return false;
        }
        let batch = &batches[0];
        debug_assert!(batches.iter().all(|b| b.id == batch.id));
        let ctx = self.ctx.clone();
        let frame = self.frame;
        // The flush's data (once per batch id).
        let fresh = !matches!(self.gs.as_ref().and_then(|g| g.data.as_ref()), Some((id, slot, ..)) if *id == batch.id && *slot == self.cur);
        if fresh {
            // CBVs cover 256 bytes past the last block's start.
            let mut u = batch.uniforms.to_vec();
            u.resize(u.len() + 256, 0);
            let v: &[u8] = if batch.vertices.is_empty() { &[0u8; 32] } else { batch.vertices };
            let arena = &mut self.slots[self.cur].arena;
            let (Some(ub), Some(vb)) = (arena.alloc_any(&ctx, &u, "native gs uniforms"), arena.alloc_any(&ctx, v, "native gs vertices")) else {
                eprintln!("native dx12: gs: out of memory");
                return false;
            };
            let vlen = v.len() as u64;
            let gs = self.gs.as_deref_mut().expect("made above");
            gs.data = Some((batch.id, self.cur, ub, vb, vlen));
        }
        // Targets, views, pipelines, descriptor sets; and with more than
        // one group, the state each group wants of each texture.
        // With sor-gpu (layouts on) every texture rests in one layout, so
        // targets always need moving in and out, even for one group.
        let many = batches.len() > 1 || rhi_dx12::cmd::layouts_on();
        let mut groups: Vec<Vec<Pass>> = Vec::with_capacity(batches.len());
        let mut wants: Vec<Vec<(usize, Use)>> = Vec::with_capacity(batches.len());
        let mut res: HashMap<usize, ID3D12Resource> = HashMap::new();
        let mut usets: Vec<(DescriptorSet, usize)> = Vec::new();
        let mut uset_of: HashMap<u32, usize> = HashMap::new();
        let mut tsets: Vec<(DescriptorSet, usize)> = Vec::new();
        let mut tset_of: HashMap<[usize; 4], usize> = HashMap::new();
        for b in batches {
            let mut passes = Vec::with_capacity(b.passes.len());
            let mut want: Vec<(usize, Use)> = Vec::new();
            let mut note = |tex: &gpu::Texture, u: Use, want: &mut Vec<(usize, Use)>| -> bool {
                let Some(raw) = tex.raw_dx12() else { return false };
                let k = raw.as_raw() as usize;
                if !want.iter().any(|w| w.0 == k) {
                    want.push((k, u));
                }
                res.entry(k).or_insert(raw);
                true
            };
            for gp in &b.passes {
                let ctex = gp.color.texture();
                let Some(cformat) = dxgi(ctex.format()) else { return false };
                let Some(rtv) = self.wrap_as(ctex, cformat) else { return false };
                let dsv = match gp.depth {
                    Some(v) => match self.wrap(v.texture(), true) {
                        Some(h) => Some(h),
                        None => return false,
                    },
                    None => None,
                };
                if many {
                    if !note(ctex, Use::COLOR_TARGET, &mut want) {
                        return false;
                    }
                    if let Some(v) = gp.depth {
                        if !note(v.texture(), Use::DEPTH_TARGET, &mut want) {
                            return false;
                        }
                    }
                }
                let mut draws = Vec::with_capacity(gp.draws.len());
                for d in &gp.draws {
                    if many {
                        for v in d.views.iter() {
                            if !note(v.texture(), Use::SAMPLED, &mut want) {
                                return false;
                            }
                        }
                    }
                    let gs = self.gs.as_deref_mut().expect("made above");
                    if !gs.pipeline(&ctx, d.pipe, cformat) {
                        continue;
                    }
                    let mut keys = [0usize; 4];
                    for (k, v) in keys.iter_mut().zip(d.views.iter()) {
                        match gs.view(&ctx, v, frame) {
                            Some(x) => *k = x,
                            None => return false,
                        }
                    }
                    let ui = match uset_of.get(&d.uniform_offset) {
                        Some(&i) => i,
                        None => {
                            let set = self.alloc_set(6);
                            usets.push((set, self.slots[self.cur].pool_at));
                            uset_of.insert(d.uniform_offset, usets.len() - 1);
                            usets.len() - 1
                        }
                    };
                    let ti = match tset_of.get(&keys) {
                        Some(&i) => i,
                        None => {
                            let set = self.alloc_set(7);
                            tsets.push((set, self.slots[self.cur].pool_at));
                            tset_of.insert(keys, tsets.len() - 1);
                            tsets.len() - 1
                        }
                    };
                    draws.push(Draw {
                        key: (d.pipe, cformat.0),
                        uset: ui,
                        tset: ti,
                        first: d.first,
                        count: d.count,
                        scissor: d.scissor,
                        constant: d.blend_constant,
                    });
                }
                passes.push(Pass { rtv, dsv, size: gp.size, draws });
            }
            groups.push(passes);
            wants.push(want);
        }
        // Descriptors.
        {
            let gs = self.gs.as_deref().expect("made above");
            let &(_, _, (ui, uo), _, _) = gs.data.as_ref().expect("set above");
            let slot = &self.slots[self.cur];
            let ub = slot.arena.buf(ui);
            // Each set is written through the pool it came from (its
            // sampler indices live in that pool's buffer).
            for (&off, &i) in &uset_of {
                let (set, pi) = &usets[i];
                slot.pools[*pi].write_buffer(set, 0, BindKind::Uniform, ub, uo + off as u64, batch.uniform_size);
            }
            for (keys, &i) in &tset_of {
                let (s, pi) = &tsets[i];
                let pool = &slot.pools[*pi];
                for (b, k) in [(0u32, keys[0]), (1, keys[1]), (2, keys[2]), (5, keys[3])] {
                    pool.write_image(s, b, 0, BindKind::Texture, &gs.views[&k].0);
                }
                pool.write_sampler(s, 3, &gs.samplers[0]);
                pool.write_sampler(s, 4, &gs.samplers[1]);
            }
        }
        // Where wgpu left each texture: the state its last group wants.
        let mut wgpu_state: HashMap<usize, Use> = HashMap::new();
        for want in &wants {
            for &(k, u) in want {
                wgpu_state.insert(k, u);
            }
        }
        // sor-gpu: every texture rests in one layout (DIRECT_QUEUE_COMMON),
        // which `transition_raw` names SAMPLED.
        if rhi_dx12::cmd::layouts_on() {
            for u in wgpu_state.values_mut() {
                *u = Use::SAMPLED;
            }
        }
        let mut now = wgpu_state.clone();
        self.flush_uploads();
        let own = match enc {
            Some(_) => None,
            None => match self.frames.begin() {
                Ok(cl) => Some(cl.clone()),
                Err(e) => {
                    eprintln!("native dx12: {e}");
                    return false;
                }
            },
        };
        let gs = self.gs.as_deref().expect("made above");
        let &(_, _, _, (vi, vo), vlen) = gs.data.as_ref().expect("set above");
        let vbv = D3D12_VERTEX_BUFFER_VIEW { BufferLocation: self.slots[self.cur].arena.buf(vi).address() + vo, SizeInBytes: vlen as u32, StrideInBytes: GS_STRIDE };
        let mut stats = (0u64, 0u64);
        let mut rec = |cl: &ID3D12GraphicsCommandList| {
            for (passes, want) in groups.iter().zip(&wants) {
                for &(k, u) in want {
                    let cur = now.get_mut(&k).expect("noted");
                    if *cur != u {
                        rhi_dx12::cmd::transition_raw(cl, &res[&k], *cur, u);
                        *cur = u;
                    }
                }
                for pass in passes {
                    if pass.draws.is_empty() {
                        continue;
                    }
                    let colors = [(pass.rtv, None)];
                    rhi_dx12::cmd::begin_rendering(
                        &ctx,
                        cl,
                        &Targets {
                            color: &colors,
                            depth: pass.dsv.map(|h| (h, None)),
                            extent: Extent { width: pass.size[0], height: pass.size[1] },
                        },
                    );
                    let mut bound = None;
                    for d in &pass.draws {
                        let Some(p) = gs.pipes.get(&d.key) else { continue };
                        if bound != Some(d.key) {
                            p.bind(cl);
                            // SAFETY: recording; the view points at a live buffer
                            // kept until this slot's fence passes.
                            unsafe { cl.IASetVertexBuffers(0, Some(&[vbv])) };
                            bound = Some(d.key);
                        }
                        p.bind_set(cl, 0, &usets[d.uset].0);
                        p.bind_set(cl, 1, &tsets[d.tset].0);
                        let [x, y, w, h] = d.scissor;
                        let r = RECT { left: x as i32, top: y as i32, right: (x + w) as i32, bottom: (y + h) as i32 };
                        // SAFETY: recording with pipeline, tables and targets set.
                        unsafe {
                            cl.RSSetScissorRects(&[r]);
                            cl.OMSetBlendFactor(Some(&[d.constant; 4]));
                            cl.DrawInstanced(d.count, 1, d.first, 0);
                        }
                        stats.0 += 1;
                    }
                    rhi_dx12::cmd::end_rendering(&ctx, &cl);
                    stats.1 += 1;
                }
            }
            for (k, u) in &wgpu_state {
                if now[k] != *u {
                    rhi_dx12::cmd::transition_raw(cl, &res[k], now[k], *u);
                }
            }
        };
        if let Some(cl) = &own {
            rec(cl);
            if let Err(e) = self.frames.submit() {
                eprintln!("native dx12: submit: {e}");
            }
            self.slots[self.cur].wait = self.frames.last_value();
        } else if let Some(enc) = enc {
            // Used by raw handle: alive until the commands finish.
            for p in batches.iter().flat_map(|b| &b.passes) {
                enc.keep_alive(p.color.keep_alive());
                if let Some(z) = p.depth {
                    enc.keep_alive(z.keep_alive());
                }
                for v in p.draws.iter().flat_map(|d| d.views.iter()) {
                    enc.keep_alive(v.keep_alive());
                }
            }
            enc.record_dx12(|_, cmd| match cmd.list.cast::<ID3D12GraphicsCommandList>() {
                Ok(cl) => rec(&cl),
                Err(e) => eprintln!("native dx12: list: {e}"),
            });
            let v = self.ext_next;
            self.ext_next += 1;
            enc.signal_dx12(self.ext_fence.clone(), v);
            self.slots[self.cur].ext_wait = v;
        }
        self.prep.stats.gs_draws += stats.0;
        self.prep.stats.gs_passes += stats.1;
        self.prep.stats.segments += 1;
        true
    }
}
