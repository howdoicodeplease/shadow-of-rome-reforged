//! Planar shadows on Vulkan: the four passes of
//! `sor_native::backend::shadow` (as `prep_shadows` prepares them),
//! recorded inside a hand-over. The target is left as it was found
//! (colour attachment, rendering again with its depth afterwards).

use std::collections::HashMap;
use std::sync::Arc;

use rhi_vk::ash::vk;
use rhi_vk::cmd::{transition_raw, Use};
use rhi_vk::pipeline::{self as p, Binding, Pipeline, SetLayout};
use rhi_vk::resource::Image;
use rhi_vk::shader::{Shader, Stage};
use rhi_vk::Context;
use sor_native::items::PlanarShadows;

use super::{Draw, DrawPipe, Kind3, VkNative, Writes, COLOR_FORMAT, DEPTH_FORMAT, DEPTH_LAYOUT};
use crate::prep_shadows::{CasterKey, SHADOW_WGSL};
use crate::Target;

const MASK_FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;
/// The casters: coverage (planar) or the light's depth (shadow map).
const CAST_FORMAT: vk::Format = vk::Format::R16G16B16A16_SFLOAT;

pub(super) struct ShadowState {
    ctx: Arc<Context>,
    vs_full: Shader,
    fs_mask: Shader,
    /// a, b, params (receivers, factor).
    pub(super) set: SetLayout,
    /// params, factor, sampler (multiply).
    pub(super) set_multiply: SetLayout,
    sampler: vk::Sampler,
    recv: Pipeline,
    factor: Pipeline,
    multiply: Pipeline,
    casters: HashMap<CasterKey, Pipeline>,
    masks: Option<Masks>,
}

impl Drop for ShadowState {
    fn drop(&mut self) {
        // SAFETY: dropped with `VkNative`, after its wait for the GPU.
        unsafe { self.ctx.device.destroy_sampler(self.sampler, None) };
    }
}

struct Masks {
    size: [u32; 2],
    cast: Image,
    recv: Image,
    factor: Image,
    /// Never used yet (layout undefined); else all three are sampled.
    fresh: bool,
}

fn full(ctx: &Arc<Context>, vs: &Shader, fs: &Shader, format: vk::Format, blend: Option<p::Blend>, set: &SetLayout) -> rhi_vk::Result<Pipeline> {
    let color = [p::ColorTarget { format, blend, write: vk::ColorComponentFlags::RGBA }];
    Pipeline::graphics(
        ctx,
        &p::GraphicsDesc {
            vertex: vs,
            fragment: Some(fs),
            buffers: &[],
            topology: vk::PrimitiveTopology::TRIANGLE_LIST,
            cull: vk::CullModeFlags::NONE,
            front_ccw: true,
            color: &color,
            depth: None,
            sets: &[set],
            push: 0,
        },
    )
}

impl ShadowState {
    /// Whether the masks are still unused (`None`: none made yet).
    pub(super) fn masks_fresh(&self) -> Option<bool> {
        self.masks.as_ref().map(|m| m.fresh)
    }

    fn new(ctx: &Arc<Context>) -> rhi_vk::Result<Self> {
        let vs_full = Shader::from_wgsl(ctx, SHADOW_WGSL, Stage::Vertex, "vs_full")?;
        let fs_recv = Shader::from_wgsl(ctx, SHADOW_WGSL, Stage::Fragment, "fs_recv")?;
        let fs_factor = Shader::from_wgsl(ctx, SHADOW_WGSL, Stage::Fragment, "fs_factor")?;
        let fs_multiply = Shader::from_wgsl(ctx, SHADOW_WGSL, Stage::Fragment, "fs_multiply")?;
        let fs_mask = Shader::from_wgsl(ctx, &super::model_src(super::persist_on(), false), Stage::Fragment, "fs_mask")?;
        let frag = vk::ShaderStageFlags::FRAGMENT;
        let img = |binding| Binding { binding, kind: vk::DescriptorType::SAMPLED_IMAGE, count: 1, stages: frag };
        let uniform = Binding { binding: 2, kind: vk::DescriptorType::UNIFORM_BUFFER, count: 1, stages: frag };
        let set = SetLayout::new(ctx, &[img(0), img(1), uniform, img(5)])?;
        let set_multiply =
            SetLayout::new(ctx, &[uniform, img(3), Binding { binding: 4, kind: vk::DescriptorType::SAMPLER, count: 1, stages: frag }])?;
        // As the wgpu backend's: linear, clamped, no mips.
        let ci = vk::SamplerCreateInfo::default()
            .mag_filter(vk::Filter::LINEAR)
            .min_filter(vk::Filter::LINEAR)
            .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
            .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
            .min_lod(0.0)
            .max_lod(32.0);
        // SAFETY: valid device and create info; destroyed in Drop.
        let sampler = unsafe { ctx.device.create_sampler(&ci, None) }.expect("native: vkCreateSampler");
        let recv = full(ctx, &vs_full, &fs_recv, MASK_FORMAT, None, &set)?;
        let factor = full(ctx, &vs_full, &fs_factor, MASK_FORMAT, None, &set)?;
        let mul = p::Blend {
            src: vk::BlendFactor::ZERO,
            dst: vk::BlendFactor::SRC_ALPHA,
            op: vk::BlendOp::ADD,
            src_alpha: vk::BlendFactor::ZERO,
            dst_alpha: vk::BlendFactor::ONE,
            op_alpha: vk::BlendOp::ADD,
        };
        let multiply = full(ctx, &vs_full, &fs_multiply, COLOR_FORMAT, Some(mul), &set_multiply)?;
        Ok(ShadowState {
            ctx: ctx.clone(),
            vs_full,
            fs_mask,
            set,
            set_multiply,
            sampler,
            recv,
            factor,
            multiply,
            casters: HashMap::new(),
            masks: None,
        })
    }
}

/// One shadow item, ready to record.
pub(super) struct ShadowDraw {
    recv_set: vk::DescriptorSet,
    factor_set: vk::DescriptorSet,
    multiply_set: vk::DescriptorSet,
    /// Shadow map (else planar).
    map: bool,
    /// Caster pipeline, model sets, vertex count.
    casters: Vec<(CasterKey, [vk::DescriptorSet; 2], u32, ([u32; 3], u8))>,
}

/// What recording a shadow item needs from outside.
pub(super) struct ShadowRec<'a> {
    pub st: &'a ShadowState,
    pub color: vk::Image,
    pub color_view: vk::ImageView,
    pub depth_view: Option<vk::ImageView>,
    pub size: [u32; 2],
}

impl VkNative {
    fn shadow_ready(&mut self, size: [u32; 2]) -> bool {
        if self.shadow.is_none() {
            match ShadowState::new(&self.ctx) {
                Ok(s) => self.shadow = Some(Box::new(s)),
                Err(e) => {
                    eprintln!("native vk: shadow shaders: {e}");
                    return false;
                }
            }
        }
        let ctx = self.ctx.clone();
        let st = self.shadow.as_deref_mut().expect("made above");
        if st.masks.as_ref().is_some_and(|m| m.size == size) {
            return true;
        }
        let make = |name, format| {
            Image::new(&ctx, size[0], size[1], format, vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED, 1, name)
        };
        let (cast, recv, factor) = match (
            make("native shadow casters", CAST_FORMAT),
            make("native shadow receivers", MASK_FORMAT),
            make("native shadow factor", MASK_FORMAT),
        ) {
            (Ok(a), Ok(b), Ok(c)) => (a, b, c),
            _ => {
                eprintln!("native vk: shadow masks: out of video memory");
                return false;
            }
        };
        if let Some(old) = st.masks.replace(Masks { size, cast, recv, factor, fresh: true }) {
            self.slots[self.cur].garbage.images.extend([old.cast, old.recv, old.factor]);
        }
        true
    }

    fn caster_pipe(&mut self, key: CasterKey) -> bool {
        let ctx = self.ctx.clone();
        let (vs, model_set, tex_set) = (&self.parts.shaders[0], &self.parts.model_set, &self.parts.tex_set);
        let Some(st) = self.shadow.as_deref_mut() else { return false };
        if st.casters.contains_key(&key) {
            return true;
        }
        use vk::ColorComponentFlags as C;
        let bit = match key.group {
            0 => C::R,
            1 => C::G,
            2 => C::B,
            _ => C::A,
        };
        // Shadow map: the nearest depth to the light stays.
        let min = p::Blend {
            src: vk::BlendFactor::ONE,
            dst: vk::BlendFactor::ONE,
            op: vk::BlendOp::MIN,
            src_alpha: vk::BlendFactor::ONE,
            dst_alpha: vk::BlendFactor::ONE,
            op_alpha: vk::BlendOp::MIN,
        };
        let color = [
            p::ColorTarget { format: CAST_FORMAT, blend: key.map.then_some(min), write: bit },
            p::ColorTarget { format: MASK_FORMAT, blend: None, write: if key.everywhere { bit } else { C::empty() } },
        ];
        let depth = p::Depth {
            format: DEPTH_FORMAT,
            test: true,
            write: false,
            compare: if key.depth_test { vk::CompareOp::GREATER_OR_EQUAL } else { vk::CompareOp::ALWAYS },
        };
        let pipe = Pipeline::graphics(
            &ctx,
            &p::GraphicsDesc {
                vertex: vs,
                fragment: Some(&st.fs_mask),
                buffers: &[],
                topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                cull: vk::CullModeFlags::NONE,
                front_ccw: true,
                color: &color,
                depth: Some(depth),
                sets: &[model_set, tex_set],
                push: 0,
            },
        );
        match pipe {
            Ok(pp) => {
                st.casters.insert(key, pp);
                true
            }
            Err(e) => {
                eprintln!("native vk: shadow caster pipeline {key:?}: {e}");
                false
            }
        }
    }

    /// Sets and caster draws for one shadow item; `color_view` is the
    /// target's (sampled by the receivers pass).
    pub(super) fn shadow_draws(
        &mut self,
        ctx: &Arc<Context>,
        t: &Target,
        color_view: vk::ImageView,
        depth_view: Option<vk::ImageView>,
        s: &PlanarShadows,
        out: &mut Vec<Draw>,
        w: &mut Writes,
    ) {
        let Some(prepared) = self.prep.prepare_shadows(t, s) else { return };
        // The shadow map reads the target's depth: without one there is no
        // shadow (its casters were drawn from the light).
        if prepared.params.map[0] > 0.5 && depth_view.is_none() {
            return;
        }
        if !self.shadow_ready(t.size) {
            return;
        }
        let mut casters = Vec::with_capacity(prepared.casters.len());
        for (rec, key) in &prepared.casters {
            if !self.caster_pipe(*key) {
                continue;
            }
            let mut one = Vec::with_capacity(1);
            self.scene_draws(ctx, std::slice::from_ref(rec), &mut one, w);
            if let Some(d) = one.pop() {
                casters.push((*key, d.sets, d.count, d.dyn0));
            }
        }
        let u = self.slots[self.cur].arena.alloc(ctx, bytemuck::bytes_of(&prepared.params));
        let usize_ = std::mem::size_of_val(&prepared.params) as u64;
        let recv_set = self.alloc_set(Kind3::Shadow);
        let factor_set = self.alloc_set(Kind3::Shadow);
        let multiply_set = self.alloc_set(Kind3::ShadowMultiply);
        let st = self.shadow.as_deref().expect("made above");
        let m = st.masks.as_ref().expect("made above");
        let ub = vk::DescriptorBufferInfo { buffer: u.0, offset: u.1, range: usize_ };
        w.bufs.push((recv_set, 2, vk::DescriptorType::UNIFORM_BUFFER, ub));
        w.bufs.push((factor_set, 2, vk::DescriptorType::UNIFORM_BUFFER, ub));
        w.bufs.push((multiply_set, 2, vk::DescriptorType::UNIFORM_BUFFER, ub));
        w.raw_imgs.push((recv_set, 0, color_view));
        w.raw_imgs.push((recv_set, 1, color_view));
        w.raw_imgs.push((factor_set, 0, m.cast.view));
        w.raw_imgs.push((factor_set, 1, m.recv.view));
        w.raw_imgs.push((multiply_set, 3, m.factor.view));
        // The target's depth (the shadow map's factor reads it); the
        // receivers' set needs a valid one too.
        let depth_for_sets = depth_view.unwrap_or(m.recv.view);
        w.raw_imgs.push((recv_set, 5, depth_for_sets));
        w.raw_imgs.push((factor_set, 5, depth_for_sets));
        let map = prepared.params.map[0] > 0.5;
        w.samplers.push((multiply_set, 4, st.sampler));
        out.push(Draw {
            mat: None,
            pipe: DrawPipe::Shadow,
            sets: [vk::DescriptorSet::null(); 2],
            first: 0,
            count: 0,
            vb: None,
            fix: 1.0,
            shadow: Some(Box::new(ShadowDraw { recv_set, factor_set, multiply_set, map, casters })),
            indirect: None,
            index: None,
            dyn0: ([0; 3], 0),
            dyn_mat: None,
            instances: 1,
        });
    }

    /// After recording: the masks were used (now sampled).
    pub(super) fn shadows_recorded(&mut self) {
        if let Some(m) = self.shadow.as_deref_mut().and_then(|s| s.masks.as_mut()) {
            m.fresh = false;
        }
    }

    pub(super) fn shadow_state(&self) -> Option<&ShadowState> {
        self.shadow.as_deref()
    }
}

/// Records one shadow item. Rendering into the target (with its depth)
/// is active on entry and again on exit. `fresh`: the masks' layout is
/// undefined (first use), else sampled; on exit they are sampled.
///
/// SAFETY: `cb` is recording; every handle is live.
pub(super) unsafe fn record_shadow(d: &rhi_vk::ash::Device, ctx: &Context, cb: vk::CommandBuffer, r: &ShadowRec, sd: &ShadowDraw, fresh: bool) {
    let st = r.st;
    let Some(m) = st.masks.as_ref() else { return };
    let color_aspect = vk::ImageAspectFlags::COLOR;
    let [w, h] = r.size;
    let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width: w, height: h } };
    let viewport = vk::Viewport { x: 0.0, y: h as f32, width: w as f32, height: -(h as f32), min_depth: 0.0, max_depth: 1.0 };
    let att = |view: vk::ImageView, clear: Option<[f32; 4]>| {
        let a = vk::RenderingAttachmentInfo::default()
            .image_view(view)
            .image_layout(vk::ImageLayout::GENERAL)
            .store_op(vk::AttachmentStoreOp::STORE);
        match clear {
            Some(c) => a
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: c } }),
            None => a.load_op(vk::AttachmentLoadOp::LOAD),
        }
    };
    let depth_att = |view: vk::ImageView| {
        vk::RenderingAttachmentInfo::default()
            .image_view(view)
            .image_layout(DEPTH_LAYOUT)
            .load_op(vk::AttachmentLoadOp::LOAD)
            .store_op(vk::AttachmentStoreOp::STORE)
    };
    let begin = |colors: &[vk::RenderingAttachmentInfo], depth: Option<vk::RenderingAttachmentInfo>| {
        let mut ri = vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(colors);
        let z = depth;
        if let Some(z) = z.as_ref() {
            ri = ri.depth_attachment(z);
        }
        d.cmd_begin_rendering(cb, &ri);
        d.cmd_set_viewport(cb, 0, &[viewport]);
        d.cmd_set_scissor(cb, 0, &[area]);
    };
    let full = |pipe: &Pipeline, set: vk::DescriptorSet| {
        pipe.bind(cb);
        d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, pipe.layout, 0, &[set], &[]);
        d.cmd_draw(cb, 3, 1, 0, 0);
    };
    d.cmd_end_rendering(cb);
    let from = if fresh { Use::UNDEFINED } else { Use::G_SAMPLED };
    for img in [&m.cast, &m.recv, &m.factor] {
        transition_raw(ctx, cb, img.raw, color_aspect, 1, from, Use::G_COLOR);
    }
    // 1. Receivers from the target's alpha tags (planar only: the shadow
    // map finds them by depth).
    if !sd.map {
        transition_raw(ctx, cb, r.color, color_aspect, 1, Use::G_COLOR, Use::G_SAMPLED);
    }
    begin(&[att(m.recv.view, Some([0.0; 4]))], None);
    if !sd.map {
        full(&st.recv, sd.recv_set);
    }
    d.cmd_end_rendering(cb);
    if !sd.map {
        transition_raw(ctx, cb, r.color, color_aspect, 1, Use::G_SAMPLED, Use::G_COLOR);
    }
    // 2. Casters into `cast` (cleared: no coverage, or the far end of the
    // light's view) and, for falls-on-everything ones, `recv`; planar
    // ones depth tested, never written.
    let cast_clear = if sd.map { [1.0; 4] } else { [0.0; 4] };
    begin(&[att(m.cast.view, Some(cast_clear)), att(m.recv.view, None)], r.depth_view.map(depth_att));
    for (key, sets, count, dyn0) in &sd.casters {
        let Some(pp) = st.casters.get(key) else { continue };
        pp.bind(cb);
        d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, pp.layout, 0, sets, &dyn0.0[..dyn0.1 as usize]);
        d.cmd_draw(cb, *count, 1, 0, 0);
    }
    d.cmd_end_rendering(cb);
    // 3. The factor (the shadow map's reads the target's depth).
    if sd.map {
        let mb = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS)
            .src_access_mask(vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::FRAGMENT_SHADER)
            .dst_access_mask(vk::AccessFlags2::SHADER_SAMPLED_READ)];
        d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().memory_barriers(&mb));
    }
    transition_raw(ctx, cb, m.cast.raw, color_aspect, 1, Use::G_COLOR, Use::G_SAMPLED);
    transition_raw(ctx, cb, m.recv.raw, color_aspect, 1, Use::G_COLOR, Use::G_SAMPLED);
    begin(&[att(m.factor.view, Some([1.0; 4]))], None);
    full(&st.factor, sd.factor_set);
    d.cmd_end_rendering(cb);
    // 4. The multiply over the target, then rendering resumes.
    transition_raw(ctx, cb, m.factor.raw, color_aspect, 1, Use::G_COLOR, Use::G_SAMPLED);
    begin(&[att(r.color_view, None)], None);
    full(&st.multiply, sd.multiply_set);
    d.cmd_end_rendering(cb);
    let _ = &st.vs_full;
    begin(&[att(r.color_view, None)], r.depth_view.map(depth_att));
}
