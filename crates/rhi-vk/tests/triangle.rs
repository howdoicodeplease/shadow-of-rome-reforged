//! Draws on whatever Vulkan device is there and reads the pixels back.
//! Skips when there is no Vulkan at all.

use rhi_vk::ash::vk;
use rhi_vk::cmd::{self, Targets, Use};
use rhi_vk::pipeline::{ColorTarget, Depth, GraphicsDesc, Pipeline, VertexBuffer};
use rhi_vk::resource::{Buffer, Image, MemoryLocation};
use rhi_vk::shader::{Shader, Stage};
use rhi_vk::{Context, Options};
use std::sync::Arc;

fn ctx() -> Option<Arc<Context>> {
    match Context::new(&Options {
        validation: std::env::var("RHI_VK_VALIDATION").is_ok(),
        ..Default::default()
    }) {
        Ok(c) => {
            eprintln!("device: {}", c.info.name);
            Some(Arc::new(c))
        }
        Err(e) => {
            eprintln!("skipping: {e}");
            None
        }
    }
}

const SHADER: &str = r#"
struct Push { tint: vec4<f32> }
var<immediate> push: Push;

struct V { @builtin(position) pos: vec4<f32>, @location(0) col: vec3<f32> }

@vertex
fn vs(@location(0) p: vec3<f32>, @location(1) c: vec3<f32>) -> V {
    var o: V;
    o.pos = vec4<f32>(p, 1.0);
    o.col = c;
    return o;
}

@fragment
fn fs(v: V) -> @location(0) vec4<f32> {
    return vec4<f32>(v.col, 1.0) * push.tint;
}
"#;

fn read(ctx: &Arc<Context>, img: &Image, from: Use) -> Vec<u8> {
    let n = (img.extent.width * img.extent.height * 4) as u64;
    let out = Buffer::new(ctx, n, vk::BufferUsageFlags::TRANSFER_DST, MemoryLocation::GpuToCpu, "readback").unwrap();
    ctx.submit_now(|cb| {
        cmd::transition(ctx, cb, img, from, Use::COPY_SRC);
        cmd::copy_image_to_buffer(ctx, cb, img, &out);
    })
    .unwrap();
    out.read().unwrap().to_vec()
}

#[test]
fn triangle_with_depth_and_push_constants() {
    let Some(ctx) = ctx() else { return };
    let (w, h) = (64u32, 64u32);
    let color = Image::new(&ctx, w, h, vk::Format::R8G8B8A8_UNORM, vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC, 1, "color").unwrap();
    let depth = Image::new(&ctx, w, h, vk::Format::D32_SFLOAT, vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT, 1, "depth").unwrap();
    let vs = Shader::from_wgsl(&ctx, SHADER, Stage::Vertex, "vs").unwrap();
    let fs = Shader::from_wgsl(&ctx, SHADER, Stage::Fragment, "fs").unwrap();
    let pipe = Pipeline::graphics(
        &ctx,
        &GraphicsDesc {
            vertex: &vs,
            fragment: Some(&fs),
            buffers: &[VertexBuffer {
                stride: 24,
                per_instance: false,
                attributes: vec![(0, vk::Format::R32G32B32_SFLOAT, 0), (1, vk::Format::R32G32B32_SFLOAT, 12)],
            }],
            topology: vk::PrimitiveTopology::TRIANGLE_LIST,
            cull: vk::CullModeFlags::BACK,
            front_ccw: true,
            color: &[ColorTarget { format: vk::Format::R8G8B8A8_UNORM, blend: None, write: vk::ColorComponentFlags::RGBA }],
            depth: Some(Depth { format: vk::Format::D32_SFLOAT, test: true, write: true, compare: vk::CompareOp::GREATER }),
            sets: &[],
            push: 16,
        },
    )
    .unwrap();
    // A red triangle over the top half (CCW in wgpu clip space, y up), and
    // a green one behind it (lower z = further with reverse-Z) covering all.
    #[rustfmt::skip]
    let verts: [f32; 36] = [
        -1.0, 0.0, 0.5,  1.0, 0.0, 0.0,
         1.0, 0.0, 0.5,  1.0, 0.0, 0.0,
         0.0, 1.0, 0.5,  1.0, 0.0, 0.0,
        -1.0, -3.0, 0.2, 0.0, 1.0, 0.0,
         3.0,  1.0, 0.2, 0.0, 1.0, 0.0,
        -1.0,  1.0, 0.2, 0.0, 1.0, 0.0,
    ];
    let bytes: Vec<u8> = verts.iter().flat_map(|f| f.to_le_bytes()).collect();
    let vb = Buffer::with_data(&ctx, &bytes, vk::BufferUsageFlags::VERTEX_BUFFER, "verts").unwrap();
    let tint: Vec<u8> = [1.0f32, 1.0, 1.0, 1.0].iter().flat_map(|f| f.to_le_bytes()).collect();
    ctx.submit_now(|cb| {
        cmd::transition(&ctx, cb, &color, Use::UNDEFINED, Use::COLOR_TARGET);
        cmd::transition(&ctx, cb, &depth, Use::UNDEFINED, Use::DEPTH_TARGET);
        cmd::begin_rendering(
            &ctx,
            cb,
            &Targets {
                color: &[(color.view, Some([0.0, 0.0, 1.0, 1.0]))],
                depth: Some((depth.view, Some(0.0))),
                extent: vk::Extent2D { width: w, height: h },
            },
        );
        pipe.bind(cb);
        pipe.push(cb, &tint);
        // SAFETY: recording, inside rendering, buffer live.
        unsafe {
            ctx.device.cmd_bind_vertex_buffers(cb, 0, &[vb.raw], &[0]);
            ctx.device.cmd_draw(cb, 6, 1, 0, 0);
        }
        cmd::end_rendering(&ctx, cb);
    })
    .unwrap();
    let px = read(&ctx, &color, Use::COLOR_TARGET);
    let at = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [px[i], px[i + 1], px[i + 2], px[i + 3]]
    };
    // Row 0 is the top (y down in the image, like wgpu).
    assert_eq!(at(32, 20), [255, 0, 0, 255], "red triangle in front, top half");
    assert_eq!(at(32, 50), [0, 255, 0, 255], "green behind it, bottom half");
    assert_eq!(at(1, 1), [0, 255, 0, 255], "green covers the corner");
}

#[test]
fn compute_writes_a_storage_buffer() {
    let Some(ctx) = ctx() else { return };
    let src = r#"
@group(0) @binding(0) var<storage, read_write> data: array<u32>;
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    data[id.x] = id.x * 3u + 1u;
}
"#;
    use rhi_vk::pipeline::{Binding, DescriptorPool, SetLayout};
    let sh = Shader::from_wgsl(&ctx, src, Stage::Compute, "main").unwrap();
    let set = SetLayout::new(
        &ctx,
        &[Binding { binding: 0, kind: vk::DescriptorType::STORAGE_BUFFER, count: 1, stages: vk::ShaderStageFlags::COMPUTE }],
    )
    .unwrap();
    let pipe = Pipeline::compute(&ctx, &sh, &[&set], 0).unwrap();
    let buf = Buffer::new(&ctx, 256 * 4, vk::BufferUsageFlags::STORAGE_BUFFER, MemoryLocation::GpuToCpu, "data").unwrap();
    let pool = DescriptorPool::new(&ctx, 4).unwrap();
    let ds = pool.alloc(&set).unwrap();
    let bi = [vk::DescriptorBufferInfo { buffer: buf.raw, offset: 0, range: vk::WHOLE_SIZE }];
    let wr = [vk::WriteDescriptorSet::default()
        .dst_set(ds)
        .dst_binding(0)
        .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
        .buffer_info(&bi)];
    // SAFETY: set and buffer live.
    unsafe { ctx.device.update_descriptor_sets(&wr, &[]) };
    ctx.submit_now(|cb| {
        pipe.bind(cb);
        // SAFETY: recording; set matches layout.
        unsafe {
            ctx.device.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::COMPUTE, pipe.layout, 0, &[ds], &[]);
            ctx.device.cmd_dispatch(cb, 4, 1, 1);
        }
        let b = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
            .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .dst_access_mask(vk::AccessFlags2::HOST_READ)];
        // SAFETY: recording.
        unsafe { ctx.device.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().memory_barriers(&b)) };
    })
    .unwrap();
    let out: Vec<u32> = buf.read().unwrap().chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
    assert!(out.iter().enumerate().all(|(i, &v)| v == i as u32 * 3 + 1));
}

#[test]
fn frames_in_flight_cycle() {
    let Some(ctx) = ctx() else { return };
    let mut frames = rhi_vk::cmd::Frames::new(&ctx, 3).unwrap();
    for _ in 0..10 {
        let _cb = frames.begin().unwrap();
        frames.submit(&[], &[]).unwrap();
    }
    frames.wait_all().unwrap();
}
