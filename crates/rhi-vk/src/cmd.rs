//! Command recording helpers: one-shot submits, frames in flight, layout
//! transitions (synchronization2), copies and dynamic rendering.

use crate::resource::{Buffer, Image};
use crate::{Context, Result, VkCtx};
use ash::vk;
use std::sync::Arc;

impl Context {
    /// Records with `f`, submits, and waits. For uploads, read-backs and
    /// tests, not for per-frame work (use [`Frames`]).
    pub fn submit_now(&self, f: impl FnOnce(vk::CommandBuffer)) -> Result<()> {
        let pool = self.oneshot_pool.lock().unwrap();
        let ai = vk::CommandBufferAllocateInfo::default()
            .command_pool(*pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);
        // SAFETY: the pool is locked, so only this thread records from it.
        let cb = unsafe { self.device.allocate_command_buffers(&ai) }.ctx("vkAllocateCommandBuffers")?[0];
        let bi = vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        // SAFETY: fresh command buffer.
        unsafe { self.device.begin_command_buffer(cb, &bi) }.ctx("vkBeginCommandBuffer")?;
        f(cb);
        // SAFETY: recorded above.
        unsafe { self.device.end_command_buffer(cb) }.ctx("vkEndCommandBuffer")?;
        // SAFETY: valid device.
        let fence = unsafe { self.device.create_fence(&vk::FenceCreateInfo::default(), None) }.ctx("vkCreateFence")?;
        let cbs = [vk::CommandBufferSubmitInfo::default().command_buffer(cb)];
        let si = [vk::SubmitInfo2::default().command_buffer_infos(&cbs)];
        let submitted = {
            let _q = self.queue_lock.lock().unwrap();
            // SAFETY: the queue is locked; the fence and command buffer are
            // ours.
            unsafe { self.device.queue_submit2(self.queue, &si, fence) }
        };
        let r = submitted
            .ctx("vkQueueSubmit2")
            .and_then(|_| unsafe { self.device.wait_for_fences(&[fence], true, u64::MAX) }.ctx("vkWaitForFences"));
        // SAFETY: the work is finished (or failed to submit), so both can go.
        unsafe {
            self.device.destroy_fence(fence, None);
            self.device.free_command_buffers(*pool, &[cb]);
        }
        r
    }
}

/// One image layout change with the stages and accesses around it.
#[derive(Clone, Copy, Debug)]
pub struct Use {
    pub layout: vk::ImageLayout,
    pub stage: vk::PipelineStageFlags2,
    pub access: vk::AccessFlags2,
}

impl Use {
    pub const UNDEFINED: Use = Use {
        layout: vk::ImageLayout::UNDEFINED,
        stage: vk::PipelineStageFlags2::TOP_OF_PIPE,
        access: vk::AccessFlags2::NONE,
    };
    pub const COLOR_TARGET: Use = Use {
        layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
        stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
        access: vk::AccessFlags2::from_raw(
            vk::AccessFlags2::COLOR_ATTACHMENT_READ.as_raw() | vk::AccessFlags2::COLOR_ATTACHMENT_WRITE.as_raw(),
        ),
    };
    pub const DEPTH_TARGET: Use = Use {
        layout: vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL,
        stage: vk::PipelineStageFlags2::from_raw(
            vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS.as_raw() | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS.as_raw(),
        ),
        access: vk::AccessFlags2::from_raw(
            vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ.as_raw()
                | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE.as_raw(),
        ),
    };
    pub const SAMPLED: Use = Use {
        layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
        stage: vk::PipelineStageFlags2::from_raw(
            vk::PipelineStageFlags2::FRAGMENT_SHADER.as_raw() | vk::PipelineStageFlags2::COMPUTE_SHADER.as_raw(),
        ),
        access: vk::AccessFlags2::SHADER_SAMPLED_READ,
    };
    pub const STORAGE: Use = Use {
        layout: vk::ImageLayout::GENERAL,
        stage: vk::PipelineStageFlags2::COMPUTE_SHADER,
        access: vk::AccessFlags2::from_raw(
            vk::AccessFlags2::SHADER_STORAGE_READ.as_raw() | vk::AccessFlags2::SHADER_STORAGE_WRITE.as_raw(),
        ),
    };
    pub const COPY_SRC: Use = Use {
        layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
        stage: vk::PipelineStageFlags2::ALL_TRANSFER,
        access: vk::AccessFlags2::TRANSFER_READ,
    };
    pub const COPY_DST: Use = Use {
        layout: vk::ImageLayout::TRANSFER_DST_OPTIMAL,
        stage: vk::PipelineStageFlags2::ALL_TRANSFER,
        access: vk::AccessFlags2::TRANSFER_WRITE,
    };
    /// The same uses in the `GENERAL` layout, which every sor-gpu image
    /// stays in (sor-native-rhi records into sor-gpu's images).
    pub const G_COLOR: Use = Use { layout: vk::ImageLayout::GENERAL, ..Use::COLOR_TARGET };
    pub const G_DEPTH: Use = Use { layout: vk::ImageLayout::GENERAL, ..Use::DEPTH_TARGET };
    pub const G_SAMPLED: Use = Use { layout: vk::ImageLayout::GENERAL, ..Use::SAMPLED };
    pub const PRESENT: Use = Use {
        layout: vk::ImageLayout::PRESENT_SRC_KHR,
        stage: vk::PipelineStageFlags2::BOTTOM_OF_PIPE,
        access: vk::AccessFlags2::NONE,
    };
}

/// Records a layout change of every mip of `image`.
pub fn transition(ctx: &Context, cb: vk::CommandBuffer, image: &Image, from: Use, to: Use) {
    transition_raw(ctx, cb, image.raw, image.aspect(), image.mips, from, to);
}

/// [`transition`] for an image we do not own (a swapchain image, an SDK's).
pub fn transition_raw(ctx: &Context, cb: vk::CommandBuffer, image: vk::Image, aspect: vk::ImageAspectFlags, mips: u32, from: Use, to: Use) {
    let b = [vk::ImageMemoryBarrier2::default()
        .src_stage_mask(from.stage)
        .src_access_mask(from.access)
        .dst_stage_mask(to.stage)
        .dst_access_mask(to.access)
        .old_layout(from.layout)
        .new_layout(to.layout)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(image)
        .subresource_range(vk::ImageSubresourceRange {
            aspect_mask: aspect,
            base_mip_level: 0,
            level_count: mips,
            base_array_layer: 0,
            layer_count: 1,
        })];
    let di = vk::DependencyInfo::default().image_memory_barriers(&b);
    // SAFETY: `cb` is recording; the barrier names a live image.
    unsafe { ctx.device.cmd_pipeline_barrier2(cb, &di) };
}

/// Copies a whole buffer of tightly packed texels into mip 0 of `image`
/// (which must be in `COPY_DST`).
pub fn copy_buffer_to_image(ctx: &Context, cb: vk::CommandBuffer, src: &Buffer, image: &Image) {
    let r = [buffer_image_region(image)];
    // SAFETY: `cb` is recording; both resources are live.
    unsafe { ctx.device.cmd_copy_buffer_to_image(cb, src.raw, image.raw, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &r) };
}

/// Copies mip 0 of `image` (in `COPY_SRC`) into `dst`, tightly packed.
pub fn copy_image_to_buffer(ctx: &Context, cb: vk::CommandBuffer, image: &Image, dst: &Buffer) {
    let r = [buffer_image_region(image)];
    // SAFETY: `cb` is recording; both resources are live.
    unsafe { ctx.device.cmd_copy_image_to_buffer(cb, image.raw, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, dst.raw, &r) };
}

/// Copies the shared area of `src` into `dst` (both in `COPY_SRC` /
/// `COPY_DST`; formats should match). Mip 0 only.
pub fn copy_image(ctx: &Context, cb: vk::CommandBuffer, src: &Image, dst: &Image) {
    let extent = vk::Extent3D {
        width: src.extent.width.min(dst.extent.width),
        height: src.extent.height.min(dst.extent.height),
        depth: 1,
    };
    let region = [vk::ImageCopy::default()
        .src_subresource(image_subresource(src))
        .dst_subresource(image_subresource(dst))
        .extent(extent)];
    // SAFETY: `cb` is recording; both images are live and in the named
    // layouts.
    unsafe {
        ctx.device.cmd_copy_image(
            cb,
            src.raw,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            dst.raw,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            &region,
        )
    };
}

/// Copies `size` bytes between buffers (buffers have no layout; the caller
/// puts the writes before the later reads).
pub fn copy_buffer(ctx: &Context, cb: vk::CommandBuffer, src: &Buffer, dst: &Buffer, size: u64) {
    let n = size.min(src.size).min(dst.size);
    let region = [vk::BufferCopy::default().size(n)];
    // SAFETY: `cb` is recording; both buffers are live.
    crate::track::check(dst.raw, "cmd copy dst");
    unsafe { ctx.device.cmd_copy_buffer(cb, src.raw, dst.raw, &region) };
}

fn image_subresource(image: &Image) -> vk::ImageSubresourceLayers {
    vk::ImageSubresourceLayers {
        aspect_mask: image.aspect(),
        mip_level: 0,
        base_array_layer: 0,
        layer_count: 1,
    }
}

/// Blits `src` into `dst` (both in `COPY_SRC` / `COPY_DST`), scaling to the
/// destination's size. Formats must be blit-compatible; the caller checks
/// the device's format features.
pub fn blit_image(ctx: &Context, cb: vk::CommandBuffer, src: &Image, dst: &Image) {
    blit_raw(
        ctx,
        cb,
        src.raw,
        src.aspect(),
        src.extent,
        dst.raw,
        dst.aspect(),
        dst.extent,
    );
}

/// [`blit_image`] for an image we do not own (a swapchain image).
pub fn blit_raw(
    ctx: &Context,
    cb: vk::CommandBuffer,
    src: vk::Image,
    src_aspect: vk::ImageAspectFlags,
    src_extent: vk::Extent2D,
    dst: vk::Image,
    dst_aspect: vk::ImageAspectFlags,
    dst_extent: vk::Extent2D,
) {
    blit_rect_raw(
        ctx,
        cb,
        src,
        src_aspect,
        [0, 0, src_extent.width as i32, src_extent.height as i32],
        dst,
        dst_aspect,
        [0, 0, dst_extent.width as i32, dst_extent.height as i32],
    );
}

/// Blits the source rectangle into the destination rectangle (both in
/// `COPY_SRC` / `COPY_DST`), with linear filtering.
pub fn blit_rect(
    ctx: &Context,
    cb: vk::CommandBuffer,
    src: &Image,
    src_rect: [i32; 4],
    dst: &Image,
    dst_rect: [i32; 4],
) {
    blit_rect_raw(ctx, cb, src.raw, src.aspect(), src_rect, dst.raw, dst.aspect(), dst_rect);
}

/// [`blit_rect`] with raw images (a swapchain's).
pub fn blit_rect_raw(
    ctx: &Context,
    cb: vk::CommandBuffer,
    src: vk::Image,
    src_aspect: vk::ImageAspectFlags,
    src_rect: [i32; 4],
    dst: vk::Image,
    dst_aspect: vk::ImageAspectFlags,
    dst_rect: [i32; 4],
) {
    let region = [vk::ImageBlit {
        src_subresource: vk::ImageSubresourceLayers {
            aspect_mask: src_aspect,
            mip_level: 0,
            base_array_layer: 0,
            layer_count: 1,
        },
        src_offsets: [
            vk::Offset3D { x: src_rect[0], y: src_rect[1], z: 0 },
            vk::Offset3D { x: src_rect[2], y: src_rect[3], z: 1 },
        ],
        dst_subresource: vk::ImageSubresourceLayers {
            aspect_mask: dst_aspect,
            mip_level: 0,
            base_array_layer: 0,
            layer_count: 1,
        },
        dst_offsets: [
            vk::Offset3D { x: dst_rect[0], y: dst_rect[1], z: 0 },
            vk::Offset3D { x: dst_rect[2], y: dst_rect[3], z: 1 },
        ],
    }];
    // SAFETY: `cb` is recording; both images are live and in the layouts the
    // caller transitioned them to.
    unsafe {
        ctx.device.cmd_blit_image(
            cb,
            src,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            dst,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            &region,
            vk::Filter::LINEAR,
        )
    };
}

/// Clears `dst` (in `COPY_DST`) to `color`.
pub fn clear_color(ctx: &Context, cb: vk::CommandBuffer, dst: vk::Image, color: [f32; 4]) {
    let range = [vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        base_mip_level: 0,
        level_count: 1,
        base_array_layer: 0,
        layer_count: 1,
    }];
    // SAFETY: `cb` is recording; `dst` is live and in TRANSFER_DST_OPTIMAL.
    unsafe {
        ctx.device.cmd_clear_color_image(
            cb,
            dst,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            &vk::ClearColorValue { float32: color },
            &range,
        )
    };
}

fn buffer_image_region(image: &Image) -> vk::BufferImageCopy {
    vk::BufferImageCopy::default()
        .image_subresource(vk::ImageSubresourceLayers {
            aspect_mask: image.aspect(),
            mip_level: 0,
            base_array_layer: 0,
            layer_count: 1,
        })
        .image_extent(vk::Extent3D {
            width: image.extent.width,
            height: image.extent.height,
            depth: 1,
        })
}

/// What a render pass draws into.
pub struct Targets<'a> {
    /// Colour targets and their clear colour (None keeps the contents).
    pub color: &'a [(vk::ImageView, Option<[f32; 4]>)],
    /// Depth target and its clear depth (None keeps the contents).
    pub depth: Option<(vk::ImageView, Option<f32>)>,
    pub extent: vk::Extent2D,
}

/// Begins dynamic rendering into `t` and sets a full viewport and scissor.
/// Viewport Y is flipped (negative height) so clip space matches wgpu and
/// the shared WGSL.
pub fn begin_rendering(ctx: &Context, cb: vk::CommandBuffer, t: &Targets) {
    let colors: Vec<vk::RenderingAttachmentInfo> = t
        .color
        .iter()
        .map(|(view, clear)| {
            vk::RenderingAttachmentInfo::default()
                .image_view(*view)
                .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .load_op(if clear.is_some() { vk::AttachmentLoadOp::CLEAR } else { vk::AttachmentLoadOp::LOAD })
                .store_op(vk::AttachmentStoreOp::STORE)
                .clear_value(vk::ClearValue {
                    color: vk::ClearColorValue { float32: clear.unwrap_or_default() },
                })
        })
        .collect();
    let depth = t.depth.map(|(view, clear)| {
        vk::RenderingAttachmentInfo::default()
            .image_view(view)
            .image_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL)
            .load_op(if clear.is_some() { vk::AttachmentLoadOp::CLEAR } else { vk::AttachmentLoadOp::LOAD })
            .store_op(vk::AttachmentStoreOp::STORE)
            .clear_value(vk::ClearValue {
                depth_stencil: vk::ClearDepthStencilValue {
                    depth: clear.unwrap_or(0.0),
                    stencil: 0,
                },
            })
    });
    let area = vk::Rect2D {
        offset: vk::Offset2D::default(),
        extent: t.extent,
    };
    let mut ri = vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&colors);
    if let Some(d) = depth.as_ref() {
        ri = ri.depth_attachment(d);
    }
    // SAFETY: `cb` is recording outside a render pass; views are live and in
    // the layouts named above (the caller transitions them first).
    unsafe {
        ctx.device.cmd_begin_rendering(cb, &ri);
        ctx.device.cmd_set_viewport(
            cb,
            0,
            &[vk::Viewport {
                x: 0.0,
                y: t.extent.height as f32,
                width: t.extent.width as f32,
                height: -(t.extent.height as f32),
                min_depth: 0.0,
                max_depth: 1.0,
            }],
        );
        ctx.device.cmd_set_scissor(cb, 0, &[area]);
    }
}

pub fn end_rendering(ctx: &Context, cb: vk::CommandBuffer) {
    // SAFETY: matches a `begin_rendering` on this recording `cb`.
    unsafe { ctx.device.cmd_end_rendering(cb) };
}

/// Frames in flight: a command buffer per frame, and a timeline semaphore
/// so the CPU waits only when it laps the GPU.
pub struct Frames {
    ctx: Arc<Context>,
    pool: vk::CommandPool,
    cbs: Vec<vk::CommandBuffer>,
    timeline: vk::Semaphore,
    /// Timeline value each slot's last submit signals.
    done_at: Vec<u64>,
    next_value: u64,
    slot: usize,
}

impl Frames {
    pub fn new(ctx: &Arc<Context>, in_flight: usize) -> Result<Self> {
        let n = in_flight.max(1);
        let pci = vk::CommandPoolCreateInfo::default()
            .queue_family_index(ctx.queue_family)
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER);
        // SAFETY: valid device and create info.
        let pool = unsafe { ctx.device.create_command_pool(&pci, None) }.ctx("vkCreateCommandPool")?;
        let ai = vk::CommandBufferAllocateInfo::default()
            .command_pool(pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(n as u32);
        // SAFETY: pool just made.
        let cbs = unsafe { ctx.device.allocate_command_buffers(&ai) }.ctx("vkAllocateCommandBuffers")?;
        let mut ti = vk::SemaphoreTypeCreateInfo::default()
            .semaphore_type(vk::SemaphoreType::TIMELINE)
            .initial_value(0);
        let sci = vk::SemaphoreCreateInfo::default().push_next(&mut ti);
        // SAFETY: valid device and create info.
        let timeline = unsafe { ctx.device.create_semaphore(&sci, None) }.ctx("vkCreateSemaphore")?;
        Ok(Frames {
            ctx: ctx.clone(),
            pool,
            cbs,
            timeline,
            done_at: vec![0; n],
            next_value: 1,
            slot: 0,
        })
    }

    /// Waits until the next slot's previous use is done, then begins its
    /// command buffer.
    pub fn begin(&mut self) -> Result<vk::CommandBuffer> {
        self.slot = (self.slot + 1) % self.cbs.len();
        let wait = self.done_at[self.slot];
        if wait > 0 {
            let sems = [self.timeline];
            let vals = [wait];
            let wi = vk::SemaphoreWaitInfo::default().semaphores(&sems).values(&vals);
            // SAFETY: our timeline semaphore.
            unsafe { self.ctx.device.wait_semaphores(&wi, u64::MAX) }.ctx("vkWaitSemaphores")?;
        }
        let cb = self.cbs[self.slot];
        // SAFETY: the GPU is done with `cb` (waited above).
        unsafe {
            self.ctx.device.reset_command_buffer(cb, vk::CommandBufferResetFlags::empty()).ctx("vkResetCommandBuffer")?;
            self.ctx
                .device
                .begin_command_buffer(cb, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT))
                .ctx("vkBeginCommandBuffer")?;
        }
        Ok(cb)
    }

    /// Ends and submits the frame's commands. `wait` and `signal` are binary
    /// semaphores (a swapchain's acquire and present), with the stage that
    /// waits. Returns the timeline value the frame finishes at.
    pub fn submit(&mut self, wait: &[(vk::Semaphore, vk::PipelineStageFlags2)], signal: &[vk::Semaphore]) -> Result<u64> {
        let cb = self.cbs[self.slot];
        // SAFETY: recorded since `begin`.
        unsafe { self.ctx.device.end_command_buffer(cb) }.ctx("vkEndCommandBuffer")?;
        let value = self.next_value;
        self.next_value += 1;
        let waits: Vec<vk::SemaphoreSubmitInfo> = wait
            .iter()
            .map(|(s, stage)| vk::SemaphoreSubmitInfo::default().semaphore(*s).stage_mask(*stage))
            .collect();
        let mut signals: Vec<vk::SemaphoreSubmitInfo> = signal
            .iter()
            .map(|s| vk::SemaphoreSubmitInfo::default().semaphore(*s).stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS))
            .collect();
        signals.push(
            vk::SemaphoreSubmitInfo::default()
                .semaphore(self.timeline)
                .value(value)
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS),
        );
        let cbs = [vk::CommandBufferSubmitInfo::default().command_buffer(cb)];
        let si = [vk::SubmitInfo2::default()
            .wait_semaphore_infos(&waits)
            .command_buffer_infos(&cbs)
            .signal_semaphore_infos(&signals)];
        let _q = self.ctx.queue_lock.lock().unwrap();
        // SAFETY: as in `submit_now`; the queue is locked.
        unsafe { self.ctx.device.queue_submit2(self.ctx.queue, &si, vk::Fence::null()) }.ctx("vkQueueSubmit2")?;
        drop(_q);
        self.done_at[self.slot] = value;
        Ok(value)
    }

    /// Which slot is recording (index into per-frame resources).
    pub fn slot(&self) -> usize {
        self.slot
    }

    /// Waits for every submitted frame.
    pub fn wait_all(&self) -> Result<()> {
        let last = self.next_value - 1;
        if last == 0 {
            return Ok(());
        }
        let sems = [self.timeline];
        let vals = [last];
        let wi = vk::SemaphoreWaitInfo::default().semaphores(&sems).values(&vals);
        // SAFETY: our timeline semaphore.
        unsafe { self.ctx.device.wait_semaphores(&wi, u64::MAX) }.ctx("vkWaitSemaphores")
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        let _ = self.wait_all();
        // SAFETY: all frames are done.
        unsafe {
            self.ctx.device.destroy_semaphore(self.timeline, None);
            self.ctx.device.destroy_command_pool(self.pool, None);
        }
    }
}
