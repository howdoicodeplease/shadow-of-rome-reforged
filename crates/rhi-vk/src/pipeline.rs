//! Graphics and compute pipelines (dynamic rendering, no render passes),
//! with descriptor set layouts and push constants.

use crate::shader::Shader;
use crate::{Context, Result, VkCtx};
use ash::vk;
use std::sync::Arc;

/// One binding of a descriptor set.
#[derive(Clone, Copy, Debug)]
pub struct Binding {
    pub binding: u32,
    pub kind: vk::DescriptorType,
    pub count: u32,
    pub stages: vk::ShaderStageFlags,
}

/// A descriptor set layout.
pub struct SetLayout {
    ctx: Arc<Context>,
    pub raw: vk::DescriptorSetLayout,
    pub bindings: Vec<Binding>,
}

impl SetLayout {
    pub fn new(ctx: &Arc<Context>, bindings: &[Binding]) -> Result<Self> {
        let b: Vec<vk::DescriptorSetLayoutBinding> = bindings
            .iter()
            .map(|b| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(b.binding)
                    .descriptor_type(b.kind)
                    .descriptor_count(b.count)
                    .stage_flags(b.stages)
            })
            .collect();
        let ci = vk::DescriptorSetLayoutCreateInfo::default().bindings(&b);
        // SAFETY: valid device and create info.
        let raw = unsafe { ctx.device.create_descriptor_set_layout(&ci, None) }.ctx("vkCreateDescriptorSetLayout")?;
        Ok(SetLayout {
            ctx: ctx.clone(),
            raw,
            bindings: bindings.to_vec(),
        })
    }
}

impl Drop for SetLayout {
    fn drop(&mut self) {
        // SAFETY: owner keeps it alive while pipelines and sets use it.
        unsafe { self.ctx.device.destroy_descriptor_set_layout(self.raw, None) };
    }
}

/// Blending of one colour target, in Vulkan's terms.
#[derive(Clone, Copy, Debug)]
pub struct Blend {
    pub src: vk::BlendFactor,
    pub dst: vk::BlendFactor,
    pub op: vk::BlendOp,
    pub src_alpha: vk::BlendFactor,
    pub dst_alpha: vk::BlendFactor,
    pub op_alpha: vk::BlendOp,
}

impl Blend {
    /// Straight alpha over.
    pub const ALPHA: Blend = Blend {
        src: vk::BlendFactor::SRC_ALPHA,
        dst: vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
        op: vk::BlendOp::ADD,
        src_alpha: vk::BlendFactor::ONE,
        dst_alpha: vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
        op_alpha: vk::BlendOp::ADD,
    };
}

/// One colour target of a pipeline.
#[derive(Clone, Copy, Debug)]
pub struct ColorTarget {
    pub format: vk::Format,
    pub blend: Option<Blend>,
    pub write: vk::ColorComponentFlags,
}

/// Depth testing (reverse-Z is the convention: GREATER, clear 0).
#[derive(Clone, Copy, Debug)]
pub struct Depth {
    pub format: vk::Format,
    pub test: bool,
    pub write: bool,
    pub compare: vk::CompareOp,
}

/// One vertex buffer's layout.
#[derive(Clone, Debug)]
pub struct VertexBuffer {
    pub stride: u32,
    pub per_instance: bool,
    /// (location, format, offset)
    pub attributes: Vec<(u32, vk::Format, u32)>,
}

/// Everything a graphics pipeline needs.
pub struct GraphicsDesc<'a> {
    pub vertex: &'a Shader,
    pub fragment: Option<&'a Shader>,
    pub buffers: &'a [VertexBuffer],
    pub topology: vk::PrimitiveTopology,
    pub cull: vk::CullModeFlags,
    pub front_ccw: bool,
    pub color: &'a [ColorTarget],
    pub depth: Option<Depth>,
    pub sets: &'a [&'a SetLayout],
    /// Push-constant bytes, visible to every stage.
    pub push: u32,
}

/// A pipeline and its layout.
pub struct Pipeline {
    ctx: Arc<Context>,
    pub raw: vk::Pipeline,
    pub layout: vk::PipelineLayout,
    pub bind_point: vk::PipelineBindPoint,
}

fn make_layout(ctx: &Context, sets: &[&SetLayout], push: u32, stages: vk::ShaderStageFlags) -> Result<vk::PipelineLayout> {
    let set_raw: Vec<vk::DescriptorSetLayout> = sets.iter().map(|s| s.raw).collect();
    let ranges = [vk::PushConstantRange::default().stage_flags(stages).offset(0).size(push)];
    let mut ci = vk::PipelineLayoutCreateInfo::default().set_layouts(&set_raw);
    if push > 0 {
        ci = ci.push_constant_ranges(&ranges);
    }
    // SAFETY: valid device and create info.
    unsafe { ctx.device.create_pipeline_layout(&ci, None) }.ctx("vkCreatePipelineLayout")
}

impl Pipeline {
    pub fn graphics(ctx: &Arc<Context>, d: &GraphicsDesc) -> Result<Self> {
        let layout = make_layout(ctx, d.sets, d.push, vk::ShaderStageFlags::ALL_GRAPHICS)?;
        let mut stages = vec![vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::VERTEX)
            .module(d.vertex.raw)
            .name(&d.vertex.entry)];
        if let Some(f) = d.fragment {
            stages.push(
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(f.raw)
                    .name(&f.entry),
            );
        }
        let bindings: Vec<vk::VertexInputBindingDescription> = d
            .buffers
            .iter()
            .enumerate()
            .map(|(i, b)| {
                vk::VertexInputBindingDescription::default()
                    .binding(i as u32)
                    .stride(b.stride)
                    .input_rate(if b.per_instance { vk::VertexInputRate::INSTANCE } else { vk::VertexInputRate::VERTEX })
            })
            .collect();
        let attrs: Vec<vk::VertexInputAttributeDescription> = d
            .buffers
            .iter()
            .enumerate()
            .flat_map(|(i, b)| {
                b.attributes.iter().map(move |&(loc, fmt, off)| {
                    vk::VertexInputAttributeDescription::default()
                        .binding(i as u32)
                        .location(loc)
                        .format(fmt)
                        .offset(off)
                })
            })
            .collect();
        let vi = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&bindings)
            .vertex_attribute_descriptions(&attrs);
        let ia = vk::PipelineInputAssemblyStateCreateInfo::default().topology(d.topology);
        let vp = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
        let rs = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(d.cull)
            // Winding as seen in wgpu's clip space; with the flipped viewport
            // (see `cmd::begin_rendering`) Vulkan's rule gives the same
            // answer, as in wgpu-hal.
            .front_face(if d.front_ccw { vk::FrontFace::COUNTER_CLOCKWISE } else { vk::FrontFace::CLOCKWISE })
            .line_width(1.0);
        let ms = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let ds = match d.depth {
            Some(z) => vk::PipelineDepthStencilStateCreateInfo::default()
                .depth_test_enable(z.test)
                .depth_write_enable(z.write)
                .depth_compare_op(z.compare),
            None => vk::PipelineDepthStencilStateCreateInfo::default(),
        };
        let blends: Vec<vk::PipelineColorBlendAttachmentState> = d
            .color
            .iter()
            .map(|c| match c.blend {
                Some(b) => vk::PipelineColorBlendAttachmentState::default()
                    .blend_enable(true)
                    .src_color_blend_factor(b.src)
                    .dst_color_blend_factor(b.dst)
                    .color_blend_op(b.op)
                    .src_alpha_blend_factor(b.src_alpha)
                    .dst_alpha_blend_factor(b.dst_alpha)
                    .alpha_blend_op(b.op_alpha)
                    .color_write_mask(c.write),
                None => vk::PipelineColorBlendAttachmentState::default().color_write_mask(c.write),
            })
            .collect();
        let cb = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blends);
        let dyn_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR, vk::DynamicState::BLEND_CONSTANTS];
        let dy = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyn_states);
        let formats: Vec<vk::Format> = d.color.iter().map(|c| c.format).collect();
        let mut rendering = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);
        if let Some(z) = d.depth {
            rendering = rendering.depth_attachment_format(z.format);
        }
        let ci = [vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vi)
            .input_assembly_state(&ia)
            .viewport_state(&vp)
            .rasterization_state(&rs)
            .multisample_state(&ms)
            .depth_stencil_state(&ds)
            .color_blend_state(&cb)
            .dynamic_state(&dy)
            .layout(layout)
            .push_next(&mut rendering)];
        // SAFETY: every struct above lives through the call.
        let raw = unsafe { ctx.device.create_graphics_pipelines(ctx.pipe_cache.raw, &ci, None) };
        match raw {
            Ok(p) => {
                ctx.pipe_cache.note();
                Ok(Pipeline {
                    ctx: ctx.clone(),
                    raw: p[0],
                    layout,
                    bind_point: vk::PipelineBindPoint::GRAPHICS,
                })
            }
            Err((_, e)) => {
                // SAFETY: unused layout.
                unsafe { ctx.device.destroy_pipeline_layout(layout, None) };
                Err(crate::Error::Vk("vkCreateGraphicsPipelines", e))
            }
        }
    }

    pub fn compute(ctx: &Arc<Context>, shader: &Shader, sets: &[&SetLayout], push: u32) -> Result<Self> {
        let layout = make_layout(ctx, sets, push, vk::ShaderStageFlags::COMPUTE)?;
        let stage = vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::COMPUTE)
            .module(shader.raw)
            .name(&shader.entry);
        let ci = [vk::ComputePipelineCreateInfo::default().stage(stage).layout(layout)];
        // SAFETY: as above.
        let raw = unsafe { ctx.device.create_compute_pipelines(ctx.pipe_cache.raw, &ci, None) };
        match raw {
            Ok(p) => {
                ctx.pipe_cache.note();
                Ok(Pipeline {
                    ctx: ctx.clone(),
                    raw: p[0],
                    layout,
                    bind_point: vk::PipelineBindPoint::COMPUTE,
                })
            }
            Err((_, e)) => {
                // SAFETY: unused layout.
                unsafe { ctx.device.destroy_pipeline_layout(layout, None) };
                Err(crate::Error::Vk("vkCreateComputePipelines", e))
            }
        }
    }

    /// Binds the pipeline on a recording command buffer.
    pub fn bind(&self, cb: vk::CommandBuffer) {
        // SAFETY: `cb` is recording; the pipeline is live.
        unsafe { self.ctx.device.cmd_bind_pipeline(cb, self.bind_point, self.raw) };
    }

    /// Pushes constants (all stages of the layout).
    pub fn push(&self, cb: vk::CommandBuffer, bytes: &[u8]) {
        let stages = if self.bind_point == vk::PipelineBindPoint::COMPUTE {
            vk::ShaderStageFlags::COMPUTE
        } else {
            vk::ShaderStageFlags::ALL_GRAPHICS
        };
        // SAFETY: `cb` is recording with this pipeline's layout compatible.
        unsafe { self.ctx.device.cmd_push_constants(cb, self.layout, stages, 0, bytes) };
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        // SAFETY: owner keeps it alive until the GPU is done with it.
        unsafe {
            self.ctx.device.destroy_pipeline(self.raw, None);
            self.ctx.device.destroy_pipeline_layout(self.layout, None);
        }
    }
}

/// A descriptor pool that hands out sets and is reset as a whole (one per
/// frame in flight).
pub struct DescriptorPool {
    ctx: Arc<Context>,
    pub raw: vk::DescriptorPool,
}

impl DescriptorPool {
    pub fn new(ctx: &Arc<Context>, max_sets: u32) -> Result<Self> {
        let sizes = [
            vk::DescriptorPoolSize { ty: vk::DescriptorType::UNIFORM_BUFFER, descriptor_count: max_sets * 4 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC, descriptor_count: max_sets },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_BUFFER, descriptor_count: max_sets * 4 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_BUFFER_DYNAMIC, descriptor_count: max_sets * 2 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLED_IMAGE, descriptor_count: max_sets * 8 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLER, descriptor_count: max_sets * 4 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_IMAGE, descriptor_count: max_sets * 4 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::COMBINED_IMAGE_SAMPLER, descriptor_count: max_sets * 4 },
        ];
        let ci = vk::DescriptorPoolCreateInfo::default().max_sets(max_sets).pool_sizes(&sizes);
        // SAFETY: valid device and create info.
        let raw = unsafe { ctx.device.create_descriptor_pool(&ci, None) }.ctx("vkCreateDescriptorPool")?;
        Ok(DescriptorPool { ctx: ctx.clone(), raw })
    }

    pub fn alloc(&self, layout: &SetLayout) -> Result<vk::DescriptorSet> {
        let l = [layout.raw];
        let ai = vk::DescriptorSetAllocateInfo::default().descriptor_pool(self.raw).set_layouts(&l);
        // SAFETY: pool and layout live.
        Ok(unsafe { self.ctx.device.allocate_descriptor_sets(&ai) }.ctx("vkAllocateDescriptorSets")?[0])
    }

    /// Frees every set (the GPU must be done with them).
    pub fn reset(&self) -> Result<()> {
        // SAFETY: the caller waited for the frame that used these sets.
        unsafe { self.ctx.device.reset_descriptor_pool(self.raw, vk::DescriptorPoolResetFlags::empty()) }.ctx("vkResetDescriptorPool")
    }
}

impl Drop for DescriptorPool {
    fn drop(&mut self) {
        // SAFETY: owner keeps it alive until the GPU is done with its sets.
        unsafe { self.ctx.device.destroy_descriptor_pool(self.raw, None) };
    }
}
