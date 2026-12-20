//! The GS draw path on Vulkan: a `sor-render` flush ([`GsBatch`]) recorded
//! with `gs.wgsl`, after the integration's hand-over passes put every
//! target in its attachment layout and every sampled texture in its
//! shader-read layout.

use std::collections::HashMap;
use std::sync::Arc;

use rhi_vk::ash::vk;
use rhi_vk::pipeline::{self as p, Binding, Pipeline, SetLayout};
use rhi_vk::shader::{Shader, Stage};
use rhi_vk::Context;

use super::{full_barrier, record_uploads, Kind3, VkNative, COLOR_FORMAT, DEPTH_FORMAT, DEPTH_LAYOUT};
use crate::gs::{GsBatch, GsPipe, GS_ATTRS, GS_STRIDE, GS_WGSL};

/// The GS shaders, set layouts, samplers and pipelines.
pub(super) struct GsState {
    ctx: Arc<Context>,
    vs: Shader,
    fs: Shader,
    pub(super) uset: SetLayout,
    pub(super) tset: SetLayout,
    /// `gs.wgsl` bindings 3 and 4: smooth repeat and clamp.
    samplers: [vk::Sampler; 2],
    pipes: HashMap<GsPipe, Pipeline>,
}

impl Drop for GsState {
    fn drop(&mut self) {
        for s in self.samplers {
            // SAFETY: dropped with `VkNative`, after its wait for the GPU.
            unsafe { self.ctx.device.destroy_sampler(s, None) };
        }
    }
}

pub(super) fn factor(f: gpu::BlendFactor) -> vk::BlendFactor {
    use vk::BlendFactor as V;
    use gpu::BlendFactor as F;
    match f {
        F::Zero => V::ZERO,
        F::One => V::ONE,
        F::Src => V::SRC_COLOR,
        F::OneMinusSrc => V::ONE_MINUS_SRC_COLOR,
        F::SrcAlpha => V::SRC_ALPHA,
        F::OneMinusSrcAlpha => V::ONE_MINUS_SRC_ALPHA,
        F::Dst => V::DST_COLOR,
        F::OneMinusDst => V::ONE_MINUS_DST_COLOR,
        F::DstAlpha => V::DST_ALPHA,
        F::OneMinusDstAlpha => V::ONE_MINUS_DST_ALPHA,
        F::SrcAlphaSaturated => V::SRC_ALPHA_SATURATE,
        F::Constant => V::CONSTANT_COLOR,
        F::OneMinusConstant => V::ONE_MINUS_CONSTANT_COLOR,
        F::Src1 => V::SRC1_COLOR,
        F::OneMinusSrc1 => V::ONE_MINUS_SRC1_COLOR,
        F::Src1Alpha => V::SRC1_ALPHA,
        F::OneMinusSrc1Alpha => V::ONE_MINUS_SRC1_ALPHA,
    }
}

pub(super) fn op(o: gpu::BlendOperation) -> vk::BlendOp {
    match o {
        gpu::BlendOperation::Add => vk::BlendOp::ADD,
        gpu::BlendOperation::Subtract => vk::BlendOp::SUBTRACT,
        gpu::BlendOperation::ReverseSubtract => vk::BlendOp::REVERSE_SUBTRACT,
        gpu::BlendOperation::Min => vk::BlendOp::MIN,
        gpu::BlendOperation::Max => vk::BlendOp::MAX,
    }
}

fn cmp(c: gpu::CompareFunction) -> vk::CompareOp {
    use gpu::CompareFunction as C;
    match c {
        C::Never => vk::CompareOp::NEVER,
        C::Less => vk::CompareOp::LESS,
        C::Equal => vk::CompareOp::EQUAL,
        C::LessEqual => vk::CompareOp::LESS_OR_EQUAL,
        C::Greater => vk::CompareOp::GREATER,
        C::NotEqual => vk::CompareOp::NOT_EQUAL,
        C::GreaterEqual => vk::CompareOp::GREATER_OR_EQUAL,
        C::Always => vk::CompareOp::ALWAYS,
    }
}

impl GsState {
    fn new(ctx: &Arc<Context>) -> rhi_vk::Result<Self> {
        let frag = vk::ShaderStageFlags::FRAGMENT;
        let img = |binding| Binding { binding, kind: vk::DescriptorType::SAMPLED_IMAGE, count: 1, stages: frag };
        let smp = |binding| Binding { binding, kind: vk::DescriptorType::SAMPLER, count: 1, stages: frag };
        let sampler = |a: vk::SamplerAddressMode| {
            // As `sor-render`'s: linear, mipmapped, 16x anisotropy, LOD
            // 0..32 (wgpu's defaults).
            let ci = vk::SamplerCreateInfo::default()
                .mag_filter(vk::Filter::LINEAR)
                .min_filter(vk::Filter::LINEAR)
                .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
                .address_mode_u(a)
                .address_mode_v(a)
                .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                .anisotropy_enable(true)
                .max_anisotropy(16.0)
                .min_lod(0.0)
                .max_lod(32.0);
            // SAFETY: valid device and create info; destroyed in Drop.
            unsafe { ctx.device.create_sampler(&ci, None) }.expect("native: vkCreateSampler")
        };
        Ok(GsState {
            ctx: ctx.clone(),
            vs: Shader::from_wgsl(ctx, GS_WGSL, Stage::Vertex, "vs")?,
            fs: Shader::from_wgsl(ctx, GS_WGSL, Stage::Fragment, "fs")?,
            uset: SetLayout::new(
                ctx,
                &[Binding {
                    binding: 0,
                    kind: vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC,
                    count: 1,
                    stages: vk::ShaderStageFlags::VERTEX | frag,
                }],
            )?,
            tset: SetLayout::new(ctx, &[img(0), img(1), img(2), smp(3), smp(4), img(5)])?,
            samplers: [sampler(vk::SamplerAddressMode::REPEAT), sampler(vk::SamplerAddressMode::CLAMP_TO_EDGE)],
            pipes: HashMap::new(),
        })
    }

    fn pipeline(&mut self, key: GsPipe) -> bool {
        if self.pipes.contains_key(&key) {
            return true;
        }
        let blend = key.blend.map(|(s, d, o)| {
            let (sa, da) = if key.ui { (vk::BlendFactor::ZERO, factor(d)) } else { (vk::BlendFactor::ONE, vk::BlendFactor::ZERO) };
            p::Blend { src: factor(s), dst: factor(d), op: op(o), src_alpha: sa, dst_alpha: da, op_alpha: vk::BlendOp::ADD }
        });
        let color = [p::ColorTarget { format: COLOR_FORMAT, blend, write: vk::ColorComponentFlags::from_raw(key.write_mask & 0xf) }];
        let depth = key.depth.map(|(c, write)| p::Depth { format: DEPTH_FORMAT, test: true, write, compare: cmp(c) });
        let fmts = [vk::Format::R32G32B32_SFLOAT, vk::Format::R8G8B8A8_UNORM, vk::Format::R32G32B32_SFLOAT, vk::Format::R32_SFLOAT];
        let vb = p::VertexBuffer {
            stride: GS_STRIDE,
            per_instance: false,
            attributes: GS_ATTRS.iter().zip(fmts).map(|(&(loc, off), f)| (loc, f, off)).collect(),
        };
        let pipe = Pipeline::graphics(
            &self.ctx,
            &p::GraphicsDesc {
                vertex: &self.vs,
                fragment: Some(&self.fs),
                buffers: &[vb],
                topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                cull: vk::CullModeFlags::NONE,
                front_ccw: true,
                color: &color,
                depth,
                sets: &[&self.uset, &self.tset],
                push: 0,
            },
        );
        match pipe {
            Ok(pp) => {
                self.pipes.insert(key, pp);
                true
            }
            Err(e) => {
                eprintln!("native vk: gs pipeline {key:?}: {e}");
                false
            }
        }
    }
}

struct Draw {
    pipe: GsPipe,
    tex: vk::DescriptorSet,
    offset: u32,
    first: u32,
    count: u32,
    scissor: [u32; 4],
    constant: f32,
}

struct Pass {
    color: vk::ImageView,
    depth: Option<vk::ImageView>,
    size: [u32; 2],
    clear_depth: bool,
    clear_color: bool,
    draws: Vec<Draw>,
}

/// One draw for [`VkNative::encode_gs_native`]: like [`crate::gs::GsDraw`]
/// but with raw Vulkan image views, for a renderer that owns its targets.
pub struct GsDrawVk {
    pub pipe: GsPipe,
    pub uniform_offset: u32,
    /// Colour, palette, depth source, destination copy.
    pub views: [vk::ImageView; 4],
    pub first: u32,
    pub count: u32,
    pub scissor: [u32; 4],
    pub blend_constant: f32,
}

/// A run of native GS draws into one colour target (and depth buffer).
pub struct GsPassVk {
    pub color: vk::ImageView,
    pub size: [u32; 2],
    pub depth: Option<vk::ImageView>,
    /// Clear the depth buffer before the pass (a newly made one).
    pub clear_depth: bool,
    /// Clear the colour target before the pass (a newly made one).
    pub clear_color: bool,
    pub draws: Vec<GsDrawVk>,
}

/// One native GS flush (no wgpu handles anywhere).
pub struct GsBatchVk<'a> {
    pub id: u64,
    pub uniforms: &'a [u8],
    pub uniform_size: u64,
    pub vertices: &'a [u8],
    pub passes: Vec<GsPassVk>,
}

impl VkNative {

    /// Makes the GS shaders and layouts; false when they cannot be made
    /// (the caller keeps the GS path on wgpu).
    pub fn gs_ready(&mut self) -> bool {
        if self.gs.is_none() {
            match GsState::new(&self.ctx) {
                Ok(s) => self.gs = Some(s),
                Err(e) => {
                    eprintln!("native vk: gs shaders: {e}");
                    return false;
                }
            }
        }
        true
    }

    /// Records one `sor-render` flush. `None` when there is nothing to draw
    /// (or a handle could not be had: the caller then draws it with wgpu).
    pub fn encode_gs(&mut self, batch: &GsBatch) -> Option<gpu::CommandBuffer> {
        if batch.passes.iter().all(|p| p.draws.is_empty()) {
            return None;
        }
        let ctx = self.ctx.clone();
        if self.gs.is_none() {
            match GsState::new(&ctx) {
                Ok(s) => self.gs = Some(s),
                Err(e) => {
                    eprintln!("native vk: gs shaders: {e}");
                    return None;
                }
            }
        }
        // Raw handles first: any missing and wgpu draws the batch.
        let mut passes = Vec::with_capacity(batch.passes.len());
        let mut tex_sets: HashMap<[vk::ImageView; 4], vk::DescriptorSet> = HashMap::new();
        let mut new_sets: Vec<(vk::DescriptorSet, [vk::ImageView; 4])> = Vec::new();
        for gp in &batch.passes {
            let color = gp.color.raw_vk();
            let depth = match gp.depth {
                Some(v) => Some(v.raw_vk()),
                None => None,
            };
            let mut draws = Vec::with_capacity(gp.draws.len());
            for d in &gp.draws {
                if !self.gs.as_mut().expect("made above").pipeline(d.pipe) {
                    continue;
                }
                let mut views = [vk::ImageView::null(); 4];
                for (o, v) in views.iter_mut().zip(d.views.iter()) {
                    *o = v.raw_vk();
                }
                let tex = match tex_sets.get(&views) {
                    Some(&s) => s,
                    None => {
                        let s = self.alloc_set(Kind3::GsTex);
                        tex_sets.insert(views, s);
                        new_sets.push((s, views));
                        s
                    }
                };
                draws.push(Draw {
                    pipe: d.pipe,
                    tex,
                    offset: d.uniform_offset,
                    first: d.first,
                    count: d.count,
                    scissor: d.scissor,
                    constant: d.blend_constant,
                });
            }
            passes.push(Pass { color, depth, size: gp.size, clear_depth: false, clear_color: false, draws });
        }
        let (uset, ub, vb) = match self.gs_data {
            Some((id, slot, set, ub, vb)) if id == batch.id && slot == self.cur => (set, ub, vb),
            _ => {
                let uset = self.alloc_set(Kind3::GsUniform);
                let arena = &mut self.slots[self.cur].arena;
                let ub = arena.alloc(&ctx, batch.uniforms);
                let vb = arena.alloc(&ctx, if batch.vertices.is_empty() { &[0u8; 16] } else { batch.vertices });
                self.gs_data = None;
                (uset, ub, vb)
            }
        };
        let fresh = self.gs_data.is_none();
        self.gs_data = Some((batch.id, self.cur, uset, ub, vb));
        // Descriptors.
        {
            let gs = self.gs.as_ref().expect("made above");
            let binfo = [vk::DescriptorBufferInfo { buffer: ub.0, offset: ub.1, range: batch.uniform_size }];
            let img = |v: vk::ImageView, depth: bool| {
                [vk::DescriptorImageInfo {
                    sampler: vk::Sampler::null(),
                    image_view: v,
                    image_layout: if depth {
                        vk::ImageLayout::GENERAL
                    } else {
                        vk::ImageLayout::GENERAL
                    },
                }]
            };
            let smp = |s: vk::Sampler| [vk::DescriptorImageInfo { sampler: s, image_view: vk::ImageView::null(), image_layout: vk::ImageLayout::UNDEFINED }];
            let infos: Vec<[[vk::DescriptorImageInfo; 1]; 6]> = new_sets
                .iter()
                .map(|(_, v)| [img(v[0], false), img(v[1], false), img(v[2], true), smp(gs.samplers[0]), smp(gs.samplers[1]), img(v[3], false)])
                .collect();
            let mut writes = Vec::new();
            if fresh {
                writes.push(
                    vk::WriteDescriptorSet::default()
                        .dst_set(uset)
                        .dst_binding(0)
                        .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC)
                        .buffer_info(&binfo),
                );
            }
            for ((set, _), info) in new_sets.iter().zip(&infos) {
                for (b, i) in info.iter().enumerate() {
                    let kind = if b == 3 || b == 4 { vk::DescriptorType::SAMPLER } else { vk::DescriptorType::SAMPLED_IMAGE };
                    writes.push(vk::WriteDescriptorSet::default().dst_set(*set).dst_binding(b as u32).descriptor_type(kind).image_info(i));
                }
            }
            // SAFETY: sets from this slot's pools, not in use by the GPU;
            // infos live through the call.
            unsafe { ctx.device.update_descriptor_sets(&writes, &[]) };
        }
        let uploads = std::mem::take(&mut self.uploads);
        let pipes = &self.gs.as_ref().expect("made above").pipes;
        let mut stats = (0u64, 0u64);
        let mut keep: Vec<crate::vk::Keep> = Vec::new();
        for gp in &batch.passes {
            keep.push(gp.color.keep_alive());
            keep.extend(gp.depth.map(|v| v.keep_alive()));
            for d in &gp.draws {
                keep.extend(d.views.iter().map(|v| v.keep_alive()));
            }
        }
        let cb = crate::vk::record(self.device.as_ref().expect("native vk: encode needs a wgpu device"), keep, |cb| {
            let d = &ctx.device;
            // SAFETY (whole closure): `cb` is recording; every handle lives
            // until this submission completes (the slot keeps the views);
            // barriers order everything with wgpu's work around it.
            unsafe {
                record_uploads(d, cb, &uploads);
                for pass in &passes {
                    if pass.draws.is_empty() {
                        continue;
                    }
                    full_barrier(d, cb);
                    let color = [vk::RenderingAttachmentInfo::default()
                        .image_view(pass.color)
                        .image_layout(vk::ImageLayout::GENERAL)
                        .load_op(vk::AttachmentLoadOp::LOAD)
                        .store_op(vk::AttachmentStoreOp::STORE)];
                    let depth = pass.depth.map(|v| {
                        vk::RenderingAttachmentInfo::default()
                            .image_view(v)
                            .image_layout(DEPTH_LAYOUT)
                            .load_op(vk::AttachmentLoadOp::LOAD)
                            .store_op(vk::AttachmentStoreOp::STORE)
                    });
                    let [w, h] = pass.size;
                    let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width: w, height: h } };
                    let mut ri = vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&color);
                    if let Some(z) = depth.as_ref() {
                        ri = ri.depth_attachment(z);
                    }
                    d.cmd_begin_rendering(cb, &ri);
                    d.cmd_set_viewport(
                        cb,
                        0,
                        &[vk::Viewport { x: 0.0, y: h as f32, width: w as f32, height: -(h as f32), min_depth: 0.0, max_depth: 1.0 }],
                    );
                    d.cmd_bind_vertex_buffers(cb, 0, &[vb.0], &[vb.1]);
                    let mut bound: Option<GsPipe> = None;
                    for dr in &pass.draws {
                        let Some(p) = pipes.get(&dr.pipe) else { continue };
                        if bound != Some(dr.pipe) {
                            p.bind(cb);
                            bound = Some(dr.pipe);
                        }
                        d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, p.layout, 0, &[uset, dr.tex], &[dr.offset]);
                        let [x, y, sw, sh] = dr.scissor;
                        d.cmd_set_scissor(cb, 0, &[vk::Rect2D { offset: vk::Offset2D { x: x as i32, y: y as i32 }, extent: vk::Extent2D { width: sw, height: sh } }]);
                        d.cmd_set_blend_constants(cb, &[dr.constant; 4]);
                        d.cmd_draw(cb, dr.count, 1, dr.first, 0);
                        stats.0 += 1;
                    }
                    d.cmd_end_rendering(cb);
                    stats.1 += 1;
                }
                full_barrier(d, cb);
            }
        });
        let slot = &mut self.slots[self.cur];
        for u in uploads {
            match u {
                super::Upload::Buffer { src, .. } => slot.garbage.buffers.push(src),
                super::Upload::Image { src, .. } => slot.garbage.buffers.extend(src),
            }
        }
        let cb = cb?;
        slot.dirty = true;
        for gp in &batch.passes {
            slot.garbage.views.push(gp.color.clone());
            slot.garbage.views.extend(gp.depth.cloned());
            for d in &gp.draws {
                slot.garbage.views.extend(d.views.iter().cloned());
            }
        }
        self.prep.stats.gs_draws += stats.0;
        self.prep.stats.gs_passes += stats.1;
        Some(cb)
    }

    /// Records a native GS batch into `cb`. The caller owns the targets and
    /// their images: colour must be in `COLOR_ATTACHMENT_OPTIMAL`, depth in
    /// `DEPTH_ATTACHMENT_OPTIMAL`, and every sampled view in
    /// `SHADER_READ_ONLY_OPTIMAL` (depth sources in
    /// `DEPTH_STENCIL_READ_ONLY_OPTIMAL`) before the call. Returns false
    /// when the GS shaders could not be made.
    pub fn encode_gs_native(&mut self, batch: &GsBatchVk<'_>, cb: vk::CommandBuffer) -> bool {
        let ctx = self.ctx.clone();
        if self.gs.is_none() {
            match GsState::new(&ctx) {
                Ok(s) => self.gs = Some(s),
                Err(e) => {
                    eprintln!("native vk: gs shaders: {e}");
                    return false;
                }
            }
        }
        let mut tex_sets: HashMap<[vk::ImageView; 4], vk::DescriptorSet> = HashMap::new();
        let mut new_sets: Vec<(vk::DescriptorSet, [vk::ImageView; 4])> = Vec::new();
        let mut passes = Vec::with_capacity(batch.passes.len());
        for gp in &batch.passes {
            let mut draws = Vec::with_capacity(gp.draws.len());
            for d in &gp.draws {
                if !self.gs.as_mut().expect("made above").pipeline(d.pipe) {
                    continue;
                }
                let tex = match tex_sets.get(&d.views) {
                    Some(&s) => s,
                    None => {
                        let s = self.alloc_set(Kind3::GsTex);
                        tex_sets.insert(d.views, s);
                        new_sets.push((s, d.views));
                        s
                    }
                };
                draws.push(Draw {
                    pipe: d.pipe,
                    tex,
                    offset: d.uniform_offset,
                    first: d.first,
                    count: d.count,
                    scissor: d.scissor,
                    constant: d.blend_constant,
                });
            }
            passes.push(Pass { color: gp.color, depth: gp.depth, size: gp.size, clear_depth: gp.clear_depth, clear_color: gp.clear_color, draws });
        }
        let (uset, ub, vb) = match self.gs_data {
            Some((id, slot, set, ub, vb)) if id == batch.id && slot == self.cur => (set, ub, vb),
            _ => {
                let uset = self.alloc_set(Kind3::GsUniform);
                let arena = &mut self.slots[self.cur].arena;
                let ub = arena.alloc(&ctx, batch.uniforms);
                let vb = arena.alloc(&ctx, if batch.vertices.is_empty() { &[0u8; 16] } else { batch.vertices });
                self.gs_data = None;
                (uset, ub, vb)
            }
        };
        let fresh = self.gs_data.is_none();
        self.gs_data = Some((batch.id, self.cur, uset, ub, vb));
        {
            let gs = self.gs.as_ref().expect("made above");
            let binfo = [vk::DescriptorBufferInfo { buffer: ub.0, offset: ub.1, range: batch.uniform_size }];
            let img = |v: vk::ImageView, depth: bool| {
                [vk::DescriptorImageInfo {
                    sampler: vk::Sampler::null(),
                    image_view: v,
                    image_layout: if depth {
                        vk::ImageLayout::GENERAL
                    } else {
                        vk::ImageLayout::GENERAL
                    },
                }]
            };
            let smp = |s: vk::Sampler| [vk::DescriptorImageInfo { sampler: s, image_view: vk::ImageView::null(), image_layout: vk::ImageLayout::UNDEFINED }];
            let infos: Vec<[[vk::DescriptorImageInfo; 1]; 6]> = new_sets
                .iter()
                .map(|(_, v)| [img(v[0], false), img(v[1], false), img(v[2], true), smp(gs.samplers[0]), smp(gs.samplers[1]), img(v[3], false)])
                .collect();
            let mut writes = Vec::new();
            if fresh {
                writes.push(
                    vk::WriteDescriptorSet::default()
                        .dst_set(uset)
                        .dst_binding(0)
                        .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC)
                        .buffer_info(&binfo),
                );
            }
            for ((set, _), info) in new_sets.iter().zip(&infos) {
                for (b, i) in info.iter().enumerate() {
                    let kind = if b == 3 || b == 4 { vk::DescriptorType::SAMPLER } else { vk::DescriptorType::SAMPLED_IMAGE };
                    writes.push(vk::WriteDescriptorSet::default().dst_set(*set).dst_binding(b as u32).descriptor_type(kind).image_info(i));
                }
            }
            // SAFETY: sets from this slot's pools, not in use by the GPU;
            // infos live through the call.
            unsafe { ctx.device.update_descriptor_sets(&writes, &[]) };
        }
        let uploads = std::mem::take(&mut self.uploads);
        let pipes = &self.gs.as_ref().expect("made above").pipes;
        let mut stats = (0u64, 0u64);
        // SAFETY: `cb` is recording; every handle lives until the caller's
        // frame fence, and the caller put the images in the layouts above.
        unsafe {
            let d = &ctx.device;
            record_uploads(d, cb, &uploads);
            for pass in &passes {
                if pass.draws.is_empty() {
                    continue;
                }
                full_barrier(d, cb);
                let color = [vk::RenderingAttachmentInfo::default()
                    .image_view(pass.color)
                    .image_layout(vk::ImageLayout::GENERAL)
                    .load_op(if pass.clear_color { vk::AttachmentLoadOp::CLEAR } else { vk::AttachmentLoadOp::LOAD })
                    .clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: [0.0; 4] } })
                    .store_op(vk::AttachmentStoreOp::STORE)];
                let depth = pass.depth.map(|v| {
                    vk::RenderingAttachmentInfo::default()
                        .image_view(v)
                        .image_layout(vk::ImageLayout::GENERAL)
                        .load_op(if pass.clear_depth { vk::AttachmentLoadOp::CLEAR } else { vk::AttachmentLoadOp::LOAD })
                        .clear_value(vk::ClearValue { depth_stencil: vk::ClearDepthStencilValue { depth: 0.0, stencil: 0 } })
                        .store_op(vk::AttachmentStoreOp::STORE)
                });
                let [w, h] = pass.size;
                let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width: w, height: h } };
                let mut ri = vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&color);
                if let Some(z) = depth.as_ref() {
                    ri = ri.depth_attachment(z);
                }
                d.cmd_begin_rendering(cb, &ri);
                d.cmd_set_viewport(
                    cb,
                    0,
                    &[vk::Viewport { x: 0.0, y: h as f32, width: w as f32, height: -(h as f32), min_depth: 0.0, max_depth: 1.0 }],
                );
                d.cmd_bind_vertex_buffers(cb, 0, &[vb.0], &[vb.1]);
                let mut bound: Option<GsPipe> = None;
                for dr in &pass.draws {
                    let Some(p) = pipes.get(&dr.pipe) else { continue };
                    if bound != Some(dr.pipe) {
                        p.bind(cb);
                        bound = Some(dr.pipe);
                    }
                    d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, p.layout, 0, &[uset, dr.tex], &[dr.offset]);
                    let [x, y, sw, sh] = dr.scissor;
                    d.cmd_set_scissor(cb, 0, &[vk::Rect2D { offset: vk::Offset2D { x: x as i32, y: y as i32 }, extent: vk::Extent2D { width: sw, height: sh } }]);
                    d.cmd_set_blend_constants(cb, &[dr.constant; 4]);
                    d.cmd_draw(cb, dr.count, 1, dr.first, 0);
                    stats.0 += 1;
                }
                d.cmd_end_rendering(cb);
                stats.1 += 1;
            }
            full_barrier(d, cb);
        }
        let slot = &mut self.slots[self.cur];
        for u in uploads {
            match u {
                super::Upload::Buffer { src, .. } => slot.garbage.buffers.push(src),
                super::Upload::Image { src, .. } => slot.garbage.buffers.extend(src),
            }
        }
        slot.dirty = true;
        self.prep.stats.gs_draws += stats.0;
        self.prep.stats.gs_passes += stats.1;
        true
    }
}
