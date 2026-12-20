//! Full-screen passes on Vulkan ([`crate::fs`]): the post chain and the
//! present pass, each after its own hand-over (the integration ends wgpu's
//! use of the destination with an empty pass that loads or clears it and
//! sets the pass's bind group, so the textures read are in their
//! shader-read layout).

use std::collections::HashMap;
use std::sync::Arc;

use rhi_vk::ash::vk;
use rhi_vk::pipeline::{self as p, Binding, Pipeline, SetLayout};
use rhi_vk::shader::{Shader, Stage};
use rhi_vk::Context;

use super::{full_barrier, Kind3, VkNative};
use crate::fs::{FsBinding, FsPass, FsShader};
use crate::vk::gs::{factor, op};

type Sig = Vec<(u32, bool)>;

#[derive(Clone, PartialEq, Eq, Hash)]
struct FsKey {
    shader: FsShader,
    entry: &'static str,
    format: vk::Format,
    blend: Option<(gpu::BlendFactor, gpu::BlendFactor, gpu::BlendOperation)>,
    sig: Sig,
}

pub(super) struct FsState {
    ctx: Arc<Context>,
    shaders: HashMap<(FsShader, &'static str), Shader>,
    pub(super) layouts: HashMap<(FsShader, Sig), SetLayout>,
    pipes: HashMap<FsKey, Pipeline>,
    sampler: vk::Sampler,
}

impl Drop for FsState {
    fn drop(&mut self) {
        // SAFETY: dropped with `VkNative`, after its wait for the GPU.
        unsafe { self.ctx.device.destroy_sampler(self.sampler, None) };
    }
}

fn format(f: gpu::TextureFormat) -> Option<vk::Format> {
    match f {
        gpu::TextureFormat::Rgba16Float => Some(vk::Format::R16G16B16A16_SFLOAT),
        gpu::TextureFormat::Rgba8Unorm => Some(vk::Format::R8G8B8A8_UNORM),
        gpu::TextureFormat::Bgra8Unorm => Some(vk::Format::B8G8R8A8_UNORM),
        gpu::TextureFormat::Rgba8UnormSrgb => Some(vk::Format::R8G8B8A8_SRGB),
        gpu::TextureFormat::Bgra8UnormSrgb => Some(vk::Format::B8G8R8A8_SRGB),
        _ => None,
    }
}

impl FsState {
    fn new(ctx: &Arc<Context>) -> Self {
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
        FsState { ctx: ctx.clone(), shaders: HashMap::new(), layouts: HashMap::new(), pipes: HashMap::new(), sampler }
    }

    fn shader(&mut self, s: FsShader, entry: &'static str, stage: Stage) -> bool {
        if self.shaders.contains_key(&(s, entry)) {
            return true;
        }
        match Shader::from_wgsl(&self.ctx, s.wgsl(), stage, entry) {
            Ok(sh) => {
                self.shaders.insert((s, entry), sh);
                true
            }
            Err(e) => {
                eprintln!("native vk: {s:?} {entry}: {e}");
                false
            }
        }
    }

    fn pipeline(&mut self, key: &FsKey) -> bool {
        if self.pipes.contains_key(key) {
            return true;
        }
        if !self.shader(key.shader, "vs", Stage::Vertex) || !self.shader(key.shader, key.entry, Stage::Fragment) {
            return false;
        }
        let lk = (key.shader, key.sig.clone());
        if !self.layouts.contains_key(&lk) {
            let frag = vk::ShaderStageFlags::FRAGMENT;
            let mut b = vec![Binding { binding: 0, kind: vk::DescriptorType::UNIFORM_BUFFER, count: 1, stages: vk::ShaderStageFlags::VERTEX | frag }];
            for &(binding, tex) in &key.sig {
                let kind = if tex { vk::DescriptorType::SAMPLED_IMAGE } else { vk::DescriptorType::SAMPLER };
                b.push(Binding { binding, kind, count: 1, stages: frag });
            }
            match SetLayout::new(&self.ctx, &b) {
                Ok(l) => {
                    self.layouts.insert(lk.clone(), l);
                }
                Err(e) => {
                    eprintln!("native vk: fs layout: {e}");
                    return false;
                }
            }
        }
        let blend = key.blend.map(|(s, d, o)| p::Blend {
            src: factor(s),
            dst: factor(d),
            op: op(o),
            src_alpha: vk::BlendFactor::ONE,
            dst_alpha: vk::BlendFactor::ZERO,
            op_alpha: vk::BlendOp::ADD,
        });
        let color = [p::ColorTarget { format: key.format, blend, write: vk::ColorComponentFlags::RGBA }];
        let pipe = Pipeline::graphics(
            &self.ctx,
            &p::GraphicsDesc {
                vertex: &self.shaders[&(key.shader, "vs")],
                fragment: Some(&self.shaders[&(key.shader, key.entry)]),
                buffers: &[],
                topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                cull: vk::CullModeFlags::NONE,
                front_ccw: true,
                color: &color,
                depth: None,
                sets: &[&self.layouts[&lk]],
                push: 0,
            },
        );
        match pipe {
            Ok(pp) => {
                self.pipes.insert(key.clone(), pp);
                true
            }
            Err(e) => {
                eprintln!("native vk: fs pipeline {:?} {}: {e}", key.shader, key.entry);
                false
            }
        }
    }
}

impl VkNative {
    /// Records one full-screen pass. `None`: it could not be (the caller
    /// draws it with wgpu: the hand-over has not been made yet, so check
    /// [`VkNative::fs_supported`] first).
    pub fn fs_supported(&self, f: gpu::TextureFormat) -> bool {
        format(f).is_some()
    }

    pub fn encode_fs(&mut self, pass: &FsPass) -> Option<gpu::CommandBuffer> {
        let ctx = self.ctx.clone();
        let fmt = format(pass.format)?;
        if self.fs.is_none() {
            self.fs = Some(FsState::new(&ctx));
        }
        let sig: Sig = pass.bindings.iter().map(|&(b, k)| (b, matches!(k, FsBinding::Texture(_)))).collect();
        let key = FsKey { shader: pass.shader, entry: pass.entry, format: fmt, blend: pass.blend, sig: sig.clone() };
        if !self.fs.as_mut().expect("made above").pipeline(&key) {
            return None;
        }
        let dst = pass.dst.raw_vk();
        let mut views = Vec::with_capacity(pass.bindings.len());
        for &(b, k) in &pass.bindings {
            views.push((b, match k {
                FsBinding::Texture(v) => Some(v.raw_vk()),
                FsBinding::LinearClamp => None,
            }));
        }
        let set = self.alloc_set(Kind3::Fs(pass.shader, sig));
        let u = self.slots[self.cur].arena.alloc(&ctx, pass.uniforms);
        {
            let st = self.fs.as_ref().expect("made above");
            let binfo = [vk::DescriptorBufferInfo { buffer: u.0, offset: u.1, range: pass.uniforms.len() as u64 }];
            let infos: Vec<[vk::DescriptorImageInfo; 1]> = views
                .iter()
                .map(|&(_, v)| match v {
                    Some(v) => [vk::DescriptorImageInfo { sampler: vk::Sampler::null(), image_view: v, image_layout: vk::ImageLayout::GENERAL }],
                    None => [vk::DescriptorImageInfo { sampler: st.sampler, image_view: vk::ImageView::null(), image_layout: vk::ImageLayout::UNDEFINED }],
                })
                .collect();
            let mut writes =
                vec![vk::WriteDescriptorSet::default().dst_set(set).dst_binding(0).descriptor_type(vk::DescriptorType::UNIFORM_BUFFER).buffer_info(&binfo)];
            for ((b, v), info) in views.iter().zip(&infos) {
                let kind = if v.is_some() { vk::DescriptorType::SAMPLED_IMAGE } else { vk::DescriptorType::SAMPLER };
                writes.push(vk::WriteDescriptorSet::default().dst_set(set).dst_binding(*b).descriptor_type(kind).image_info(info));
            }
            // SAFETY: a set from this slot's pools; infos live.
            unsafe { ctx.device.update_descriptor_sets(&writes, &[]) };
        }
        let uploads = std::mem::take(&mut self.uploads);
        let pipe = &self.fs.as_ref().expect("made above").pipes[&key];
        let [w, h] = pass.size;
        let vp = pass.viewport.unwrap_or([0.0, 0.0, w as f32, h as f32]);
        let mut keep: Vec<crate::vk::Keep> = vec![pass.dst.keep_alive()];
        for &(_, k) in &pass.bindings {
            if let FsBinding::Texture(v) = k {
                keep.push(v.keep_alive());
            }
        }
        let cb = crate::vk::record(self.device.as_ref().expect("native vk: encode needs a wgpu device"), keep, |cb| {
            let d = &ctx.device;
            // SAFETY: `cb` is recording; handles live until the slot's
            // submission completes; barriers order it with wgpu's work.
            unsafe {
                super::record_uploads(d, cb, &uploads);
                full_barrier(d, cb);
                let color = [vk::RenderingAttachmentInfo::default()
                    .image_view(dst)
                    .image_layout(vk::ImageLayout::GENERAL)
                    .load_op(vk::AttachmentLoadOp::LOAD)
                    .store_op(vk::AttachmentStoreOp::STORE)];
                let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width: w, height: h } };
                d.cmd_begin_rendering(cb, &vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&color));
                // wgpu's convention: y flipped with a negative height.
                d.cmd_set_viewport(
                    cb,
                    0,
                    &[vk::Viewport { x: vp[0], y: vp[1] + vp[3], width: vp[2], height: -vp[3], min_depth: 0.0, max_depth: 1.0 }],
                );
                d.cmd_set_scissor(cb, 0, &[area]);
                pipe.bind(cb);
                d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, pipe.layout, 0, &[set], &[]);
                d.cmd_draw(cb, 3, 1, 0, 0);
                d.cmd_end_rendering(cb);
                full_barrier(d, cb);
            }
        });
        let slot = &mut self.slots[self.cur];
        for up in uploads {
            match up {
                super::Upload::Buffer { src, .. } => slot.garbage.buffers.push(src),
                super::Upload::Image { src, .. } => slot.garbage.buffers.extend(src),
            }
        }
        let cb = cb?;
        slot.dirty = true;
        slot.garbage.views.push(pass.dst.clone());
        for &(_, k) in &pass.bindings {
            if let FsBinding::Texture(v) = k {
                slot.garbage.views.push(v.clone());
            }
        }
        self.prep.stats.fs_passes += 1;
        Some(cb)
    }
}
