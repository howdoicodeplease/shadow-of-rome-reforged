//! The thin Vulkan layer under `sor-gpu`, the engine's own GPU API.
//!
//! `sor-gpu` (a safe crate) decides what to record; this module only owns
//! the Vulkan objects and makes the calls. Every image is moved to the
//! `GENERAL` layout once, before its first use, and stays there (swapchain
//! images go to `PRESENT_SRC` for presenting), so recording needs no
//! per-image layout tracking: dependencies between passes are full memory
//! barriers ([`Rec::barrier`]).
//!
//! Safety contract for every recording call: `sor-gpu` keeps each object a
//! command buffer names alive until that command buffer has finished on the
//! GPU (it holds references in the submission until the timeline passes).

use crate::{Context, Error, Result, VkCtx};
use ash::vk;
use gpu_allocator::vulkan::{Allocation, AllocationCreateDesc};
pub use gpu_allocator::MemoryLocation;
use sor_fast::HashMap;
use std::ffi::CStr;
use std::sync::{Arc, Mutex};

fn alloc_err(e: gpu_allocator::AllocationError) -> Error {
    Error::Alloc(e.to_string())
}

/// An image (2D, possibly with mips and array layers) and its memory.
pub struct Image {
    ctx: Arc<Context>,
    pub raw: vk::Image,
    pub format: vk::Format,
    pub extent: vk::Extent3D,
    pub mips: u32,
    pub layers: u32,
    alloc: Option<Allocation>,
    owned: bool,
}

impl Image {
    pub fn new(
        ctx: &Arc<Context>,
        extent: vk::Extent3D,
        mips: u32,
        layers: u32,
        format: vk::Format,
        usage: vk::ImageUsageFlags,
        name: &str,
    ) -> Result<Self> {
        let ci = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(vk::Extent3D { depth: 1, ..extent })
            .mip_levels(mips.max(1))
            .array_layers(layers.max(1))
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        // SAFETY: valid device and create info.
        let raw = unsafe { ctx.device.create_image(&ci, None) }.ctx("vkCreateImage")?;
        crate::track::name(raw, name);
        // SAFETY: `raw` was just made from this device.
        let requirements = unsafe { ctx.device.get_image_memory_requirements(raw) };
        let alloc = ctx.allocator.lock().unwrap().as_mut().unwrap().allocate(&AllocationCreateDesc {
            name,
            requirements,
            location: MemoryLocation::GpuOnly,
            linear: false,
            allocation_scheme: crate::image_scheme(raw, requirements.size),
        });
        let alloc = match alloc {
            Ok(a) => a,
            Err(e) => {
                // SAFETY: unused image from this device.
                unsafe { ctx.device.destroy_image(raw, None) };
                return Err(alloc_err(e));
            }
        };
        // SAFETY: memory from the allocator for this image's requirements.
        unsafe { ctx.device.bind_image_memory(raw, alloc.memory(), alloc.offset()) }.ctx("vkBindImageMemory")?;
        Ok(Image { ctx: ctx.clone(), raw, format, extent, mips: mips.max(1), layers: layers.max(1), alloc: Some(alloc), owned: true })
    }

    /// An image someone else owns (a swapchain image): never destroyed here.
    pub fn wrap(ctx: &Arc<Context>, raw: vk::Image, format: vk::Format, extent: vk::Extent3D) -> Self {
        Image { ctx: ctx.clone(), raw, format, extent, mips: 1, layers: 1, alloc: None, owned: false }
    }

    pub fn aspect(&self) -> vk::ImageAspectFlags {
        aspect_of(self.format)
    }
}

/// The aspect a format's images have.
pub fn aspect_of(f: vk::Format) -> vk::ImageAspectFlags {
    if crate::resource::is_depth(f) {
        vk::ImageAspectFlags::DEPTH
    } else {
        vk::ImageAspectFlags::COLOR
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        if !self.owned {
            return;
        }
        // SAFETY: sor-gpu drops an image only after the GPU is done with it.
        unsafe { self.ctx.device.destroy_image(self.raw, None) };
        if let Some(a) = self.alloc.take() {
            if let Some(al) = self.ctx.allocator.lock().unwrap().as_mut() {
                let _ = al.free(a);
            }
        }
    }
}

/// An image view.
pub struct View {
    ctx: Arc<Context>,
    pub raw: vk::ImageView,
}

impl View {
    pub fn new(
        ctx: &Arc<Context>,
        image: vk::Image,
        format: vk::Format,
        aspect: vk::ImageAspectFlags,
        base_mip: u32,
        mips: u32,
        base_layer: u32,
        layers: u32,
    ) -> Result<Self> {
        let vci = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(format)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: aspect,
                base_mip_level: base_mip,
                level_count: mips,
                base_array_layer: base_layer,
                layer_count: layers,
            });
        // SAFETY: the caller keeps `image` alive longer than the view.
        let raw = unsafe { ctx.device.create_image_view(&vci, None) }.ctx("vkCreateImageView")?;
        crate::track::name(raw, "view");
        Ok(View { ctx: ctx.clone(), raw })
    }
}

impl Drop for View {
    fn drop(&mut self) {
        // SAFETY: dropped only after the GPU is done with it.
        unsafe { self.ctx.device.destroy_image_view(self.raw, None) };
    }
}

/// A buffer and its memory. Host-visible buffers are mapped for their life.
pub struct Buffer {
    ctx: Arc<Context>,
    pub raw: vk::Buffer,
    pub size: u64,
    alloc: Option<Allocation>,
}

impl Buffer {
    pub fn new(ctx: &Arc<Context>, size: u64, usage: vk::BufferUsageFlags, location: MemoryLocation, name: &str) -> Result<Self> {
        let ci = vk::BufferCreateInfo::default().size(size.max(4)).usage(usage).sharing_mode(vk::SharingMode::EXCLUSIVE);
        // SAFETY: valid device and create info.
        let raw = unsafe { ctx.device.create_buffer(&ci, None) }.ctx("vkCreateBuffer")?;
        crate::track::created(raw, name);
        // SAFETY: `raw` was just made from this device.
        let requirements = unsafe { ctx.device.get_buffer_memory_requirements(raw) };
        let alloc = ctx.allocator.lock().unwrap().as_mut().unwrap().allocate(&AllocationCreateDesc {
            name,
            requirements,
            location,
            linear: true,
            allocation_scheme: crate::buffer_scheme(raw, requirements.size),
        });
        let alloc = match alloc {
            Ok(a) => a,
            Err(e) => {
                // SAFETY: unused buffer from this device.
                unsafe { ctx.device.destroy_buffer(raw, None) };
                return Err(alloc_err(e));
            }
        };
        // SAFETY: memory from the allocator for this buffer's requirements.
        unsafe { ctx.device.bind_buffer_memory(raw, alloc.memory(), alloc.offset()) }.ctx("vkBindBufferMemory")?;
        Ok(Buffer { ctx: ctx.clone(), raw, size, alloc: Some(alloc) })
    }

    /// Whether the buffer's memory is mapped (host-visible).
    pub fn is_mapped(&self) -> bool {
        self.alloc.as_ref().is_some_and(|a| a.mapped_ptr().is_some())
    }

    /// Copies `data` into the mapped memory at `offset`. The caller makes
    /// sure the GPU is not reading that range (fresh staging memory).
    pub fn write(&self, offset: u64, data: &[u8]) -> bool {
        let Some(p) = self.alloc.as_ref().and_then(|a| a.mapped_ptr()) else { return false };
        if offset + data.len() as u64 > self.size {
            return false;
        }
        // SAFETY: the range is inside the mapped allocation (checked above),
        // the memory is host-coherent, and no GPU work uses it right now
        // (caller's contract); the source does not overlap mapped memory.
        unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), (p.as_ptr() as *mut u8).add(offset as usize), data.len()) };
        true
    }

    /// Copies mapped memory at `offset` into `out`. The caller waited for the
    /// GPU writes to finish.
    pub fn read(&self, offset: u64, out: &mut [u8]) -> bool {
        let Some(p) = self.alloc.as_ref().and_then(|a| a.mapped_ptr()) else { return false };
        if offset + out.len() as u64 > self.size {
            return false;
        }
        // SAFETY: as in `write`, reading instead.
        unsafe { std::ptr::copy_nonoverlapping((p.as_ptr() as *const u8).add(offset as usize), out.as_mut_ptr(), out.len()) };
        true
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: dropped only after the GPU is done with it.
        crate::track::destroyed(self.raw);
        unsafe { self.ctx.device.destroy_buffer(self.raw, None) };
        if let Some(a) = self.alloc.take() {
            if let Some(al) = self.ctx.allocator.lock().unwrap().as_mut() {
                let _ = al.free(a);
            }
        }
    }
}

/// A sampler.
pub struct Sampler {
    ctx: Arc<Context>,
    pub raw: vk::Sampler,
}

impl Sampler {
    pub fn new(ctx: &Arc<Context>, ci: &vk::SamplerCreateInfo) -> Result<Self> {
        // SAFETY: valid device and create info.
        let raw = unsafe { ctx.device.create_sampler(ci, None) }.ctx("vkCreateSampler")?;
        Ok(Sampler { ctx: ctx.clone(), raw })
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        // SAFETY: dropped only after the GPU is done with it.
        unsafe { self.ctx.device.destroy_sampler(self.raw, None) };
    }
}

/// A descriptor set layout.
pub struct SetLayout {
    ctx: Arc<Context>,
    pub raw: vk::DescriptorSetLayout,
}

impl SetLayout {
    pub fn new(ctx: &Arc<Context>, bindings: &[vk::DescriptorSetLayoutBinding]) -> Result<Self> {
        let ci = vk::DescriptorSetLayoutCreateInfo::default().bindings(bindings);
        // SAFETY: valid device and create info.
        let raw = unsafe { ctx.device.create_descriptor_set_layout(&ci, None) }.ctx("vkCreateDescriptorSetLayout")?;
        Ok(SetLayout { ctx: ctx.clone(), raw })
    }
}

impl Drop for SetLayout {
    fn drop(&mut self) {
        // SAFETY: layouts are only read while sets and pipelines are made.
        unsafe { self.ctx.device.destroy_descriptor_set_layout(self.raw, None) };
    }
}

/// A pipeline layout.
pub struct PipelineLayout {
    ctx: Arc<Context>,
    pub raw: vk::PipelineLayout,
}

impl PipelineLayout {
    pub fn new(ctx: &Arc<Context>, sets: &[vk::DescriptorSetLayout], push_size: u32) -> Result<Self> {
        let ranges = [vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::ALL).offset(0).size(push_size)];
        let ci = vk::PipelineLayoutCreateInfo::default()
            .set_layouts(sets)
            .push_constant_ranges(if push_size > 0 { &ranges[..] } else { &[] });
        // SAFETY: valid device and create info; the set layouts are alive.
        let raw = unsafe { ctx.device.create_pipeline_layout(&ci, None) }.ctx("vkCreatePipelineLayout")?;
        Ok(PipelineLayout { ctx: ctx.clone(), raw })
    }
}

impl Drop for PipelineLayout {
    fn drop(&mut self) {
        // SAFETY: dropped only after the GPU is done with pipelines using it.
        unsafe { self.ctx.device.destroy_pipeline_layout(self.raw, None) };
    }
}

/// A SPIR-V module.
pub struct Module {
    ctx: Arc<Context>,
    pub raw: vk::ShaderModule,
}

impl Module {
    pub fn new(ctx: &Arc<Context>, words: &[u32]) -> Result<Self> {
        let ci = vk::ShaderModuleCreateInfo::default().code(words);
        // SAFETY: `words` is SPIR-V from naga and outlives the call.
        let raw = unsafe { ctx.device.create_shader_module(&ci, None) }.ctx("vkCreateShaderModule")?;
        Ok(Module { ctx: ctx.clone(), raw })
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        // SAFETY: modules are only read while pipelines are made.
        unsafe { self.ctx.device.destroy_shader_module(self.raw, None) };
    }
}

/// What a graphics pipeline needs (dynamic rendering, dynamic viewport,
/// scissor and blend constants).
pub struct GraphicsInfo<'a> {
    pub layout: vk::PipelineLayout,
    pub vertex: (vk::ShaderModule, &'a CStr),
    pub fragment: Option<(vk::ShaderModule, &'a CStr)>,
    pub vertex_bindings: &'a [vk::VertexInputBindingDescription],
    pub vertex_attributes: &'a [vk::VertexInputAttributeDescription],
    pub topology: vk::PrimitiveTopology,
    pub cull: vk::CullModeFlags,
    pub front_face: vk::FrontFace,
    pub polygon: vk::PolygonMode,
    pub depth_clamp: bool,
    pub color_formats: &'a [vk::Format],
    pub blends: &'a [vk::PipelineColorBlendAttachmentState],
    pub depth_format: vk::Format,
    pub depth_test: bool,
    pub depth_write: bool,
    pub depth_compare: vk::CompareOp,
    pub depth_bias: Option<(f32, f32, f32)>,
}

/// A graphics or compute pipeline.
pub struct Pipeline {
    ctx: Arc<Context>,
    pub raw: vk::Pipeline,
}

impl Pipeline {
    pub fn graphics(ctx: &Arc<Context>, g: &GraphicsInfo) -> Result<Self> {
        let mut stages = vec![vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::VERTEX)
            .module(g.vertex.0)
            .name(g.vertex.1)];
        if let Some((m, e)) = g.fragment {
            stages.push(vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(m).name(e));
        }
        let vi = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(g.vertex_bindings)
            .vertex_attribute_descriptions(g.vertex_attributes);
        let ia = vk::PipelineInputAssemblyStateCreateInfo::default().topology(g.topology);
        let vp = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
        let mut rs = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(g.polygon)
            .cull_mode(g.cull)
            .front_face(g.front_face)
            .depth_clamp_enable(g.depth_clamp)
            .line_width(1.0);
        if let Some((c, clamp, slope)) = g.depth_bias {
            rs = rs.depth_bias_enable(true).depth_bias_constant_factor(c).depth_bias_clamp(clamp).depth_bias_slope_factor(slope);
        }
        let ms = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let ds = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(g.depth_test)
            .depth_write_enable(g.depth_write)
            .depth_compare_op(g.depth_compare);
        let cb = vk::PipelineColorBlendStateCreateInfo::default().attachments(g.blends);
        let dyn_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR, vk::DynamicState::BLEND_CONSTANTS];
        let dy = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyn_states);
        let mut rendering = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(g.color_formats)
            .depth_attachment_format(g.depth_format);
        let ci = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vi)
            .input_assembly_state(&ia)
            .viewport_state(&vp)
            .rasterization_state(&rs)
            .multisample_state(&ms)
            .depth_stencil_state(&ds)
            .color_blend_state(&cb)
            .dynamic_state(&dy)
            .layout(g.layout)
            .push_next(&mut rendering);
        // SAFETY: all referenced state lives through the call; modules and
        // layout are alive.
        let raw = unsafe { ctx.device.create_graphics_pipelines(ctx.pipe_cache.raw, &[ci], None) }
            .map_err(|(_, e)| e)
            .ctx("vkCreateGraphicsPipelines")?[0];
        ctx.pipe_cache.note();
        Ok(Pipeline { ctx: ctx.clone(), raw })
    }

    pub fn compute(ctx: &Arc<Context>, layout: vk::PipelineLayout, module: vk::ShaderModule, entry: &CStr) -> Result<Self> {
        let stage = vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(module).name(entry);
        let ci = vk::ComputePipelineCreateInfo::default().stage(stage).layout(layout);
        // SAFETY: as in `graphics`.
        let raw = unsafe { ctx.device.create_compute_pipelines(ctx.pipe_cache.raw, &[ci], None) }
            .map_err(|(_, e)| e)
            .ctx("vkCreateComputePipelines")?[0];
        ctx.pipe_cache.note();
        Ok(Pipeline { ctx: ctx.clone(), raw })
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        // SAFETY: dropped only after the GPU is done with it.
        unsafe { self.ctx.device.destroy_pipeline(self.raw, None) };
    }
}

/// Descriptor sets from growing pools; each set is freed on drop.
pub struct SetAllocator {
    ctx: Arc<Context>,
    pools: Mutex<Vec<vk::DescriptorPool>>,
}

impl SetAllocator {
    pub fn new(ctx: &Arc<Context>) -> Arc<Self> {
        Arc::new(SetAllocator { ctx: ctx.clone(), pools: Mutex::new(Vec::new()) })
    }

    fn new_pool(&self) -> Result<vk::DescriptorPool> {
        let sizes = [
            vk::DescriptorPoolSize { ty: vk::DescriptorType::UNIFORM_BUFFER, descriptor_count: 4096 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC, descriptor_count: 1024 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_BUFFER, descriptor_count: 2048 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_BUFFER_DYNAMIC, descriptor_count: 256 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLED_IMAGE, descriptor_count: 8192 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::STORAGE_IMAGE, descriptor_count: 1024 },
            vk::DescriptorPoolSize { ty: vk::DescriptorType::SAMPLER, descriptor_count: 4096 },
        ];
        let ci = vk::DescriptorPoolCreateInfo::default()
            .flags(vk::DescriptorPoolCreateFlags::FREE_DESCRIPTOR_SET)
            .max_sets(2048)
            .pool_sizes(&sizes);
        // SAFETY: valid device and create info.
        unsafe { self.ctx.device.create_descriptor_pool(&ci, None) }.ctx("vkCreateDescriptorPool")
    }

    pub fn alloc(self: &Arc<Self>, layout: vk::DescriptorSetLayout) -> Result<Set> {
        let mut pools = self.pools.lock().unwrap();
        let layouts = [layout];
        for &pool in pools.iter().rev() {
            let ai = vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&layouts);
            // SAFETY: the pool is ours and locked.
            if let Ok(s) = unsafe { self.ctx.device.allocate_descriptor_sets(&ai) } {
                return Ok(Set { owner: self.clone(), raw: s[0], pool });
            }
        }
        let pool = self.new_pool()?;
        pools.push(pool);
        let ai = vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&layouts);
        // SAFETY: fresh pool, locked.
        let s = unsafe { self.ctx.device.allocate_descriptor_sets(&ai) }.ctx("vkAllocateDescriptorSets")?;
        Ok(Set { owner: self.clone(), raw: s[0], pool })
    }
}

impl Drop for SetAllocator {
    fn drop(&mut self) {
        for &p in self.pools.lock().unwrap().iter() {
            // SAFETY: every set holds an Arc to us, so none is left.
            unsafe { self.ctx.device.destroy_descriptor_pool(p, None) };
        }
    }
}

/// One descriptor set.
pub struct Set {
    owner: Arc<SetAllocator>,
    pub raw: vk::DescriptorSet,
    pool: vk::DescriptorPool,
}

/// What a descriptor set binding points at.
pub enum SetWrite {
    Buffer { binding: u32, ty: vk::DescriptorType, buffer: vk::Buffer, offset: u64, range: u64 },
    Image { binding: u32, ty: vk::DescriptorType, view: vk::ImageView },
    Sampler { binding: u32, sampler: vk::Sampler },
}

impl Set {
    /// Points the set's bindings at resources (all images in `GENERAL`).
    pub fn write(&self, writes: &[SetWrite]) {
        let mut buffers = Vec::new();
        let mut images = Vec::new();
        for w in writes {
            match *w {
                SetWrite::Buffer { buffer, offset, range, .. } => buffers.push([vk::DescriptorBufferInfo { buffer, offset, range }]),
                SetWrite::Image { view, .. } => images.push([vk::DescriptorImageInfo {
                    sampler: vk::Sampler::null(),
                    image_view: view,
                    image_layout: vk::ImageLayout::GENERAL,
                }]),
                SetWrite::Sampler { sampler, .. } => images.push([vk::DescriptorImageInfo {
                    sampler,
                    image_view: vk::ImageView::null(),
                    image_layout: vk::ImageLayout::UNDEFINED,
                }]),
            }
        }
        let (mut bi, mut ii) = (0, 0);
        let mut out = Vec::with_capacity(writes.len());
        for w in writes {
            let ws = vk::WriteDescriptorSet::default().dst_set(self.raw);
            out.push(match *w {
                SetWrite::Buffer { binding, ty, .. } => {
                    bi += 1;
                    ws.dst_binding(binding).descriptor_type(ty).buffer_info(&buffers[bi - 1])
                }
                SetWrite::Image { binding, ty, .. } => {
                    ii += 1;
                    ws.dst_binding(binding).descriptor_type(ty).image_info(&images[ii - 1])
                }
                SetWrite::Sampler { binding, .. } => {
                    ii += 1;
                    ws.dst_binding(binding).descriptor_type(vk::DescriptorType::SAMPLER).image_info(&images[ii - 1])
                }
            });
        }
        // SAFETY: the set is not in use by the GPU yet (fresh), the
        // resources are alive, and the infos live through the call.
        unsafe { self.owner.ctx.device.update_descriptor_sets(&out, &[]) };
    }
}

impl Drop for Set {
    fn drop(&mut self) {
        let _pools = self.owner.pools.lock().unwrap();
        // SAFETY: dropped only after the GPU is done with it; pool locked.
        let _ = unsafe { self.owner.ctx.device.free_descriptor_sets(self.pool, &[self.raw]) };
    }
}

/// Timestamp queries.
pub struct QueryPool {
    ctx: Arc<Context>,
    pub raw: vk::QueryPool,
    pub count: u32,
}

impl QueryPool {
    pub fn timestamps(ctx: &Arc<Context>, count: u32) -> Result<Self> {
        let ci = vk::QueryPoolCreateInfo::default().query_type(vk::QueryType::TIMESTAMP).query_count(count);
        // SAFETY: valid device and create info.
        let raw = unsafe { ctx.device.create_query_pool(&ci, None) }.ctx("vkCreateQueryPool")?;
        Ok(QueryPool { ctx: ctx.clone(), raw, count })
    }
}

impl Drop for QueryPool {
    fn drop(&mut self) {
        // SAFETY: dropped only after the GPU is done with it.
        unsafe { self.ctx.device.destroy_query_pool(self.raw, None) };
    }
}

/// Nanoseconds per timestamp tick.
pub fn timestamp_period(ctx: &Context) -> f32 {
    // SAFETY: query on the context's physical device.
    unsafe { ctx.instance.get_physical_device_properties(ctx.physical) }.limits.timestamp_period
}

/// The queue: command buffers, submissions on a timeline semaphore.
pub struct Queue {
    ctx: Arc<Context>,
    /// Command pools not in use. Each command buffer gets a pool of its
    /// own: Vulkan requires a pool to be externally synchronised for every
    /// call on any command buffer allocated from it (recording included),
    /// and `sor-gpu` records on several threads at once (main thread and
    /// render thread). A pool is reset and reused, with its buffer, once
    /// that is freed.
    idle_pools: Mutex<Vec<(vk::CommandPool, vk::CommandBuffer)>>,
    /// The pool each live command buffer came from.
    owners: Mutex<HashMap<vk::CommandBuffer, vk::CommandPool>>,
    timeline: vk::Semaphore,
    next: Mutex<u64>,
}

impl Queue {
    pub fn new(ctx: &Arc<Context>) -> Result<Self> {
        let mut ti = vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE).initial_value(0);
        let sci = vk::SemaphoreCreateInfo::default().push_next(&mut ti);
        // SAFETY: valid device and create info.
        let timeline = unsafe { ctx.device.create_semaphore(&sci, None) }.ctx("vkCreateSemaphore")?;
        Ok(Queue { ctx: ctx.clone(), idle_pools: Mutex::new(Vec::new()), owners: Mutex::new(HashMap::new()), timeline, next: Mutex::new(1) })
    }

    pub fn ctx(&self) -> &Arc<Context> {
        &self.ctx
    }

    /// A fresh command buffer, begun.
    pub fn begin(&self) -> Result<vk::CommandBuffer> {
        let reused = self.idle_pools.lock().unwrap().pop();
        let (pool, cb) = match reused {
            Some(p) => p,
            None => {
                let pci = vk::CommandPoolCreateInfo::default()
                    .queue_family_index(self.ctx.queue_family)
                    .flags(vk::CommandPoolCreateFlags::TRANSIENT);
                // SAFETY: valid device and create info.
                let pool = unsafe { self.ctx.device.create_command_pool(&pci, None) }.ctx("vkCreateCommandPool")?;
                let ai = vk::CommandBufferAllocateInfo::default().command_pool(pool).level(vk::CommandBufferLevel::PRIMARY).command_buffer_count(1);
                // SAFETY: the pool is new and only this call uses it.
                match unsafe { self.ctx.device.allocate_command_buffers(&ai) }.ctx("vkAllocateCommandBuffers") {
                    Ok(v) => (pool, v[0]),
                    Err(e) => {
                        // SAFETY: nothing came from it.
                        unsafe { self.ctx.device.destroy_command_pool(pool, None) };
                        return Err(e);
                    }
                }
            }
        };
        self.owners.lock().unwrap().insert(cb, pool);
        let bi = vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        // SAFETY: a new command buffer, or one whose pool was reset; its
        // pool has no other user.
        unsafe { self.ctx.device.begin_command_buffer(cb, &bi) }.ctx("vkBeginCommandBuffer")?;
        Ok(cb)
    }

    /// Ends recording.
    pub fn end(&self, cb: vk::CommandBuffer) -> Result<()> {
        // SAFETY: a command buffer from `begin`, recorded by one thread.
        unsafe { self.ctx.device.end_command_buffer(cb) }.ctx("vkEndCommandBuffer")
    }

    /// Frees command buffers whose submission finished (or never ran).
    pub fn free(&self, cbs: &[vk::CommandBuffer]) {
        if cbs.is_empty() {
            return;
        }
        for &cb in cbs {
            let Some(pool) = self.owners.lock().unwrap().remove(&cb) else { continue };
            // SAFETY: the GPU is done with `cb`, and `pool` holds only it,
            // so no other thread uses the pool now.
            let _ = unsafe { self.ctx.device.reset_command_pool(pool, vk::CommandPoolResetFlags::empty()) };
            self.idle_pools.lock().unwrap().push((pool, cb));
        }
    }

    /// Submits ended command buffers in order; returns the timeline value
    /// they finish at. `signals`: extra semaphores with their value (0 for
    /// a binary semaphore).
    pub fn submit(&self, cbs: &[vk::CommandBuffer], waits: &[(vk::Semaphore, vk::PipelineStageFlags2)], signals: &[(vk::Semaphore, u64)]) -> Result<u64> {
        let mut next = self.next.lock().unwrap();
        let value = *next;
        let _q = self.ctx.queue_lock.lock().unwrap();
        let w: Vec<vk::SemaphoreSubmitInfo> = waits.iter().map(|(s, st)| vk::SemaphoreSubmitInfo::default().semaphore(*s).stage_mask(*st)).collect();
        let mut sg: Vec<vk::SemaphoreSubmitInfo> = signals
            .iter()
            .map(|(s, v)| vk::SemaphoreSubmitInfo::default().semaphore(*s).value(*v).stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS))
            .collect();
        sg.push(vk::SemaphoreSubmitInfo::default().semaphore(self.timeline).value(value).stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS));
        let c: Vec<vk::CommandBufferSubmitInfo> = cbs.iter().map(|&cb| vk::CommandBufferSubmitInfo::default().command_buffer(cb)).collect();
        let si = [vk::SubmitInfo2::default().wait_semaphore_infos(&w).command_buffer_infos(&c).signal_semaphore_infos(&sg)];
        // SAFETY: the queue is locked (`queue_lock`); command
        // buffers are ended and their objects kept alive by the caller.
        unsafe { self.ctx.device.queue_submit2(self.ctx.queue, &si, vk::Fence::null()) }.ctx("vkQueueSubmit2")?;
        *next += 1;
        Ok(value)
    }

    /// The timeline semaphore every submission signals (its value is the
    /// submission's index).
    pub fn timeline(&self) -> vk::Semaphore {
        self.timeline
    }

    /// The last timeline value the GPU has reached.
    pub fn completed(&self) -> u64 {
        // SAFETY: our timeline semaphore.
        unsafe { self.ctx.device.get_semaphore_counter_value(self.timeline) }.unwrap_or(0)
    }

    /// The value the last submission finishes at.
    pub fn last_submitted(&self) -> u64 {
        *self.next.lock().unwrap() - 1
    }

    /// Waits until the timeline reaches `value` (or the timeout passes).
    pub fn wait(&self, value: u64, timeout_ns: u64) -> bool {
        if value == 0 {
            return true;
        }
        let sems = [self.timeline];
        let vals = [value];
        let wi = vk::SemaphoreWaitInfo::default().semaphores(&sems).values(&vals);
        // SAFETY: our timeline semaphore.
        unsafe { self.ctx.device.wait_semaphores(&wi, timeout_ns) }.is_ok()
    }

    /// Presents a swapchain image after `wait` is signalled.
    pub fn present(&self, swapchain: &mut crate::swapchain::Swapchain, a: &crate::swapchain::Acquired) -> Result<crate::swapchain::Presented> {
        let _g = self.next.lock().unwrap();
        swapchain.present(a)
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        let last = self.last_submitted();
        self.wait(last, u64::MAX);
        // SAFETY: all work is finished.
        unsafe {
            self.ctx.device.destroy_semaphore(self.timeline, None);
            for (p, _) in self.idle_pools.get_mut().unwrap().drain(..) {
                self.ctx.device.destroy_command_pool(p, None);
            }
            for (_, p) in self.owners.get_mut().unwrap().drain() {
                self.ctx.device.destroy_command_pool(p, None);
            }
        }
    }
}

/// A binary semaphore (swapchain acquire / render-done).
pub struct Semaphore {
    ctx: Arc<Context>,
    pub raw: vk::Semaphore,
}

impl Semaphore {
    pub fn new(ctx: &Arc<Context>) -> Result<Self> {
        // SAFETY: valid device.
        let raw = unsafe { ctx.device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None) }.ctx("vkCreateSemaphore")?;
        Ok(Semaphore { ctx: ctx.clone(), raw })
    }
}

impl Drop for Semaphore {
    fn drop(&mut self) {
        // SAFETY: dropped only after the GPU is done with it.
        unsafe { self.ctx.device.destroy_semaphore(self.raw, None) };
    }
}

/// A colour attachment for [`Rec::begin_rendering`].
pub struct ColorAttachment {
    pub view: vk::ImageView,
    pub clear: Option<[f32; 4]>,
    pub store: bool,
}

/// A depth attachment for [`Rec::begin_rendering`].
pub struct DepthAttachment {
    pub view: vk::ImageView,
    pub clear: Option<f32>,
    pub store: bool,
}

/// Recording into one command buffer. Every handle passed in must stay
/// alive until the command buffer has finished (sor-gpu's contract).
pub struct Rec<'a> {
    pub ctx: &'a Context,
    pub cb: vk::CommandBuffer,
}

const ALL: vk::PipelineStageFlags2 = vk::PipelineStageFlags2::ALL_COMMANDS;

impl Rec<'_> {
    /// Everything before finishes (and is visible) before anything after.
    pub fn barrier(&self) {
        crate::BARRIERS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mb = [vk::MemoryBarrier2::default()
            .src_stage_mask(ALL)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(ALL)
            .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)];
        let di = vk::DependencyInfo::default().memory_barriers(&mb);
        // SAFETY: recording into our command buffer.
        unsafe { self.ctx.device.cmd_pipeline_barrier2(self.cb, &di) };
    }

    /// Moves an image between layouts (whole image).
    pub fn layout(&self, image: vk::Image, aspect: vk::ImageAspectFlags, from: vk::ImageLayout, to: vk::ImageLayout) {
        let ib = [vk::ImageMemoryBarrier2::default()
            .src_stage_mask(ALL)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(ALL)
            .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
            .old_layout(from)
            .new_layout(to)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: aspect,
                base_mip_level: 0,
                level_count: vk::REMAINING_MIP_LEVELS,
                base_array_layer: 0,
                layer_count: vk::REMAINING_ARRAY_LAYERS,
            })];
        let di = vk::DependencyInfo::default().image_memory_barriers(&ib);
        // SAFETY: as above.
        unsafe { self.ctx.device.cmd_pipeline_barrier2(self.cb, &di) };
    }

    pub fn begin_rendering(&self, colors: &[ColorAttachment], depth: Option<&DepthAttachment>, extent: vk::Extent2D) {
        let ca: Vec<vk::RenderingAttachmentInfo> = colors
            .iter()
            .map(|c| {
                vk::RenderingAttachmentInfo::default()
                    .image_view(c.view)
                    .image_layout(vk::ImageLayout::GENERAL)
                    .load_op(if c.clear.is_some() { vk::AttachmentLoadOp::CLEAR } else { vk::AttachmentLoadOp::LOAD })
                    .store_op(if c.store { vk::AttachmentStoreOp::STORE } else { vk::AttachmentStoreOp::DONT_CARE })
                    .clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: c.clear.unwrap_or([0.0; 4]) } })
            })
            .collect();
        let da = depth.map(|d| {
            vk::RenderingAttachmentInfo::default()
                .image_view(d.view)
                .image_layout(vk::ImageLayout::GENERAL)
                .load_op(if d.clear.is_some() { vk::AttachmentLoadOp::CLEAR } else { vk::AttachmentLoadOp::LOAD })
                .store_op(if d.store { vk::AttachmentStoreOp::STORE } else { vk::AttachmentStoreOp::DONT_CARE })
                .clear_value(vk::ClearValue { depth_stencil: vk::ClearDepthStencilValue { depth: d.clear.unwrap_or(1.0), stencil: 0 } })
        });
        let mut ri = vk::RenderingInfo::default()
            .render_area(vk::Rect2D { offset: vk::Offset2D { x: 0, y: 0 }, extent })
            .layer_count(1)
            .color_attachments(&ca);
        if let Some(d) = da.as_ref() {
            ri = ri.depth_attachment(d);
        }
        // SAFETY: as above; the infos live through the call.
        unsafe { self.ctx.device.cmd_begin_rendering(self.cb, &ri) };
    }

    pub fn end_rendering(&self) {
        // SAFETY: matches a begin_rendering.
        unsafe { self.ctx.device.cmd_end_rendering(self.cb) };
    }

    /// wgpu-style viewport (y down in framebuffer space): Vulkan's is
    /// flipped with a negative height so clip space matches.
    pub fn viewport(&self, x: f32, y: f32, w: f32, h: f32, min_depth: f32, max_depth: f32) {
        let vp = [vk::Viewport { x, y: y + h, width: w, height: -h, min_depth, max_depth }];
        // SAFETY: recording.
        unsafe { self.ctx.device.cmd_set_viewport(self.cb, 0, &vp) };
    }

    pub fn scissor(&self, x: u32, y: u32, w: u32, h: u32) {
        let r = [vk::Rect2D { offset: vk::Offset2D { x: x as i32, y: y as i32 }, extent: vk::Extent2D { width: w, height: h } }];
        // SAFETY: recording.
        unsafe { self.ctx.device.cmd_set_scissor(self.cb, 0, &r) };
    }

    pub fn blend_constants(&self, c: [f32; 4]) {
        // SAFETY: recording.
        unsafe { self.ctx.device.cmd_set_blend_constants(self.cb, &c) };
    }

    pub fn bind_pipeline(&self, bp: vk::PipelineBindPoint, p: vk::Pipeline) {
        // SAFETY: recording; pipeline alive.
        unsafe { self.ctx.device.cmd_bind_pipeline(self.cb, bp, p) };
    }

    pub fn bind_set(&self, bp: vk::PipelineBindPoint, layout: vk::PipelineLayout, index: u32, set: vk::DescriptorSet, offsets: &[u32]) {
        // SAFETY: recording; set and layout alive and compatible.
        unsafe { self.ctx.device.cmd_bind_descriptor_sets(self.cb, bp, layout, index, &[set], offsets) };
    }

    pub fn push(&self, layout: vk::PipelineLayout, offset: u32, bytes: &[u8]) {
        // SAFETY: recording; the layout has an ALL-stage range covering it.
        unsafe { self.ctx.device.cmd_push_constants(self.cb, layout, vk::ShaderStageFlags::ALL, offset, bytes) };
    }

    pub fn vertex_buffer(&self, slot: u32, buffer: vk::Buffer, offset: u64) {
        // SAFETY: recording; buffer alive.
        unsafe { self.ctx.device.cmd_bind_vertex_buffers(self.cb, slot, &[buffer], &[offset]) };
    }

    pub fn index_buffer(&self, buffer: vk::Buffer, offset: u64, u32_indices: bool) {
        let t = if u32_indices { vk::IndexType::UINT32 } else { vk::IndexType::UINT16 };
        // SAFETY: recording; buffer alive.
        unsafe { self.ctx.device.cmd_bind_index_buffer(self.cb, buffer, offset, t) };
    }

    pub fn draw(&self, vertices: u32, instances: u32, first_vertex: u32, first_instance: u32) {
        // SAFETY: recording inside a rendering scope with a pipeline bound.
        unsafe { self.ctx.device.cmd_draw(self.cb, vertices, instances, first_vertex, first_instance) };
    }

    pub fn draw_indexed(&self, indices: u32, instances: u32, first_index: u32, base_vertex: i32, first_instance: u32) {
        // SAFETY: as above.
        unsafe { self.ctx.device.cmd_draw_indexed(self.cb, indices, instances, first_index, base_vertex, first_instance) };
    }

    pub fn dispatch(&self, x: u32, y: u32, z: u32) {
        // SAFETY: recording with a compute pipeline bound.
        unsafe { self.ctx.device.cmd_dispatch(self.cb, x, y, z) };
    }

    fn layers(aspect: vk::ImageAspectFlags, mip: u32, layer: u32) -> vk::ImageSubresourceLayers {
        vk::ImageSubresourceLayers { aspect_mask: aspect, mip_level: mip, base_array_layer: layer, layer_count: 1 }
    }

    /// Copies a region between two images (both in `GENERAL`).
    #[allow(clippy::too_many_arguments)]
    pub fn copy_image(
        &self,
        src: vk::Image,
        src_aspect: vk::ImageAspectFlags,
        src_mip: u32,
        src_origin: [u32; 3],
        dst: vk::Image,
        dst_aspect: vk::ImageAspectFlags,
        dst_mip: u32,
        dst_origin: [u32; 3],
        extent: [u32; 3],
    ) {
        let r = [vk::ImageCopy {
            src_subresource: Self::layers(src_aspect, src_mip, src_origin[2]),
            src_offset: vk::Offset3D { x: src_origin[0] as i32, y: src_origin[1] as i32, z: 0 },
            dst_subresource: Self::layers(dst_aspect, dst_mip, dst_origin[2]),
            dst_offset: vk::Offset3D { x: dst_origin[0] as i32, y: dst_origin[1] as i32, z: 0 },
            extent: vk::Extent3D { width: extent[0], height: extent[1], depth: 1 },
        }];
        // SAFETY: recording; images alive and in GENERAL.
        unsafe { self.ctx.device.cmd_copy_image(self.cb, src, vk::ImageLayout::GENERAL, dst, vk::ImageLayout::GENERAL, &r) };
    }

    /// Buffer rows (`row_texels` wide, `image_rows` tall per layer) into an image region.
    #[allow(clippy::too_many_arguments)]
    pub fn copy_buffer_to_image(
        &self,
        src: vk::Buffer,
        offset: u64,
        row_texels: u32,
        image_rows: u32,
        dst: vk::Image,
        aspect: vk::ImageAspectFlags,
        mip: u32,
        origin: [u32; 3],
        extent: [u32; 3],
    ) {
        let r = [vk::BufferImageCopy {
            buffer_offset: offset,
            buffer_row_length: row_texels,
            buffer_image_height: image_rows,
            image_subresource: Self::layers(aspect, mip, origin[2]),
            image_offset: vk::Offset3D { x: origin[0] as i32, y: origin[1] as i32, z: 0 },
            image_extent: vk::Extent3D { width: extent[0], height: extent[1], depth: 1 },
        }];
        // SAFETY: recording; objects alive, image in GENERAL.
        unsafe { self.ctx.device.cmd_copy_buffer_to_image(self.cb, src, dst, vk::ImageLayout::GENERAL, &r) };
    }

    #[allow(clippy::too_many_arguments)]
    pub fn copy_image_to_buffer(
        &self,
        src: vk::Image,
        aspect: vk::ImageAspectFlags,
        mip: u32,
        origin: [u32; 3],
        extent: [u32; 3],
        dst: vk::Buffer,
        offset: u64,
        row_texels: u32,
        image_rows: u32,
    ) {
        let r = [vk::BufferImageCopy {
            buffer_offset: offset,
            buffer_row_length: row_texels,
            buffer_image_height: image_rows,
            image_subresource: Self::layers(aspect, mip, origin[2]),
            image_offset: vk::Offset3D { x: origin[0] as i32, y: origin[1] as i32, z: 0 },
            image_extent: vk::Extent3D { width: extent[0], height: extent[1], depth: 1 },
        }];
        // SAFETY: as above.
        unsafe { self.ctx.device.cmd_copy_image_to_buffer(self.cb, src, vk::ImageLayout::GENERAL, dst, &r) };
    }

    pub fn copy_buffer(&self, src: vk::Buffer, src_offset: u64, dst: vk::Buffer, dst_offset: u64, size: u64) {
        let r = [vk::BufferCopy { src_offset, dst_offset, size }];
        // SAFETY: recording; buffers alive.
        crate::track::check(src, "copy_buffer src");
        crate::track::check(dst, "copy_buffer dst");
        unsafe { self.ctx.device.cmd_copy_buffer(self.cb, src, dst, &r) };
    }

    pub fn fill_buffer(&self, dst: vk::Buffer, offset: u64, size: u64, value: u32) {
        // SAFETY: recording; buffer alive.
        unsafe { self.ctx.device.cmd_fill_buffer(self.cb, dst, offset, size, value) };
    }

    /// Clears a whole colour image (in `GENERAL`).
    pub fn clear_color(&self, image: vk::Image, color: [f32; 4]) {
        let range = [vk::ImageSubresourceRange {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            base_mip_level: 0,
            level_count: vk::REMAINING_MIP_LEVELS,
            base_array_layer: 0,
            layer_count: vk::REMAINING_ARRAY_LAYERS,
        }];
        // SAFETY: recording; image alive.
        unsafe {
            self.ctx.device.cmd_clear_color_image(self.cb, image, vk::ImageLayout::GENERAL, &vk::ClearColorValue { float32: color }, &range)
        };
    }

    pub fn reset_queries(&self, pool: vk::QueryPool, first: u32, count: u32) {
        // SAFETY: recording outside a rendering scope.
        unsafe { self.ctx.device.cmd_reset_query_pool(self.cb, pool, first, count) };
    }

    pub fn timestamp(&self, pool: vk::QueryPool, index: u32) {
        // SAFETY: recording; the query was reset earlier in submission order.
        unsafe { self.ctx.device.cmd_write_timestamp2(self.cb, ALL, pool, index) };
    }

    pub fn resolve_queries(&self, pool: vk::QueryPool, first: u32, count: u32, dst: vk::Buffer, offset: u64) {
        // SAFETY: recording; buffer alive with room for `count` u64s.
        unsafe {
            self.ctx.device.cmd_copy_query_pool_results(
                self.cb,
                pool,
                first,
                count,
                dst,
                offset,
                8,
                vk::QueryResultFlags::TYPE_64 | vk::QueryResultFlags::WAIT,
            )
        };
    }
}
