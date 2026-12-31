//! Draws on whatever D3D12 adapter is there and reads the pixels back.
//! Skips when there is no D3D12 at all. The same scenes as rhi-vk's tests,
//! so both backends are held to the same pictures.
#![cfg(windows)]

use rhi_dx12::cmd::{self, Targets, Use};
use rhi_dx12::pipeline::{Binding, ColorTarget, Cull, Depth, DescriptorPool, GraphicsDesc, Kind, Pipeline, SetLayout, Topology, VertexBuffer, WRITE_ALL};
use rhi_dx12::resource::{Buffer, BufferUsage, Extent, Image, ImageUsage, MemoryLocation, Sampler};
use rhi_dx12::shader::{Shader, Stage};
use rhi_dx12::windows::Win32::Graphics::Direct3D12::*;
use rhi_dx12::windows::Win32::Graphics::Dxgi::Common::*;
use rhi_dx12::{Context, Options};
use std::sync::Arc;

/// One test, so one device, at a time. Windows' software device (WARP)
/// sometimes stops the whole test program with an access violation in its own
/// shader compiler (`d3d10warp!FeCleanup::Pass2`) when several devices
/// compile at once: up to 22 of 50 runs here, none one at a time. The game has
/// one device. Hold it from before the device to after it.
fn one_device() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

fn ctx() -> Option<Arc<Context>> {
    match Context::new(&Options {
        validation: std::env::var("RHI_DX12_VALIDATION").is_ok(),
        ..Default::default()
    }) {
        Ok(c) => {
            eprintln!(
                "device: {} (SM 6.{}, DXR tier {}, ray query {}, mesh tier {}, enhanced barriers {}, {} MB)",
                c.info.name,
                c.info.shader_model_minor,
                c.info.raytracing_tier,
                c.info.ray_query,
                c.info.mesh_shader_tier,
                c.info.enhanced_barriers,
                c.info.video_memory >> 20
            );
            eprintln!(
                "compiler: {}",
                rhi_dx12::shader::dxc().map(|d| d.path.display().to_string()).unwrap_or_else(|| "FXC (DXC off or not found)".into())
            );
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
    let out = Buffer::new(ctx, cmd::copy_size(img), BufferUsage::COPY_DST, MemoryLocation::GpuToCpu, "readback").unwrap();
    ctx.submit_now(|cl| {
        cmd::transition(ctx, cl, img, from, Use::COPY_SRC);
        cmd::copy_image_to_buffer(ctx, cl, img, &out);
        cmd::transition(ctx, cl, img, Use::COPY_SRC, from);
    })
    .unwrap();
    cmd::unpad(img, out.read().unwrap())
}

#[test]
fn triangle_with_depth_and_push_constants() {
    let _one = one_device();
    let Some(ctx) = ctx() else { return };
    let (w, h) = (64u32, 64u32);
    let color = Image::new(&ctx, w, h, DXGI_FORMAT_R8G8B8A8_UNORM, ImageUsage::COLOR_TARGET | ImageUsage::COPY_SRC, 1, "color").unwrap();
    let depth = Image::new(&ctx, w, h, DXGI_FORMAT_D32_FLOAT, ImageUsage::DEPTH_TARGET, 1, "depth").unwrap();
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
                attributes: vec![(0, DXGI_FORMAT_R32G32B32_FLOAT, 0), (1, DXGI_FORMAT_R32G32B32_FLOAT, 12)],
            }],
            topology: Topology::TriangleList,
            cull: Cull::Back,
            front_ccw: true,
            color: &[ColorTarget { format: DXGI_FORMAT_R8G8B8A8_UNORM, blend: None, write: WRITE_ALL }],
            depth: Some(Depth { format: DXGI_FORMAT_D32_FLOAT, test: true, write: true, compare: D3D12_COMPARISON_FUNC_GREATER }),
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
    let vb = Buffer::with_data(&ctx, &bytes, BufferUsage::VERTEX, "verts").unwrap();
    let tint: Vec<u8> = [1.0f32, 1.0, 1.0, 1.0].iter().flat_map(|f| f.to_le_bytes()).collect();
    ctx.submit_now(|cl| {
        cmd::transition(&ctx, cl, &color, Use::UNDEFINED, Use::COLOR_TARGET);
        cmd::transition(&ctx, cl, &depth, Use::UNDEFINED, Use::DEPTH_TARGET);
        cmd::begin_rendering(
            &ctx,
            cl,
            &Targets {
                color: &[(color.rtv(), Some([0.0, 0.0, 1.0, 1.0]))],
                depth: Some((depth.dsv(), Some(0.0))),
                extent: Extent { width: w, height: h },
            },
        );
        pipe.bind(cl);
        pipe.push(cl, &tint);
        // SAFETY: recording, buffer live.
        unsafe {
            cl.IASetVertexBuffers(0, Some(&[vb.vertex_view(24)]));
            cl.DrawInstanced(6, 1, 0, 0);
        }
        cmd::end_rendering(&ctx, cl);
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
    let _one = one_device();
    let Some(ctx) = ctx() else { return };
    let src = r#"
@group(0) @binding(0) var<storage, read_write> data: array<u32>;
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    data[id.x] = id.x * 3u + 1u;
}
"#;
    let sh = Shader::from_wgsl(&ctx, src, Stage::Compute, "main").unwrap();
    let set = SetLayout::new(&ctx, &[Binding { binding: 0, kind: Kind::Storage, count: 1 }]).unwrap();
    let pipe = Pipeline::compute(&ctx, &sh, &[&set], 0).unwrap();
    let buf = Buffer::new(&ctx, 256 * 4, BufferUsage::STORAGE | BufferUsage::COPY_SRC, MemoryLocation::GpuOnly, "data").unwrap();
    let out = Buffer::new(&ctx, 256 * 4, BufferUsage::COPY_DST, MemoryLocation::GpuToCpu, "readback").unwrap();
    let pool = DescriptorPool::new(&ctx, 4).unwrap();
    let ds = pool.alloc(&set).unwrap();
    pool.write_buffer(&ds, 0, Kind::Storage, &buf, 0, 256 * 4);
    ctx.submit_now(|cl| {
        pipe.bind(cl);
        pipe.bind_set(cl, 0, &ds);
        // SAFETY: recording; buffers live.
        unsafe {
            cl.Dispatch(4, 1, 1);
            let b = D3D12_RESOURCE_BARRIER {
                Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
                Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
                Anonymous: D3D12_RESOURCE_BARRIER_0 {
                    Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                        pResource: std::mem::transmute_copy(&buf.raw),
                        Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                        StateBefore: D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                        StateAfter: D3D12_RESOURCE_STATE_COPY_SOURCE,
                    }),
                },
            };
            cl.ResourceBarrier(&[b]);
            cl.CopyResource(&out.raw, &buf.raw);
        }
    })
    .unwrap();
    let got: Vec<u32> = out.read().unwrap().chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
    assert!(got.iter().enumerate().all(|(i, &v)| v == i as u32 * 3 + 1), "{:?}", &got[..8]);
}

#[test]
fn sampled_texture_through_a_set() {
    // Exercises the parts rhi-vk's tests leave to the descriptor sets here:
    // a uniform buffer, a texture, and a sampler through naga's sampler heap.
    let _one = one_device();
    let Some(ctx) = ctx() else { return };
    let src = r#"
struct U { scale: vec4<f32> }
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
struct V { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var o: V;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    o.uv = vec2<f32>(x, y);
    return o;
}
@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    return textureSample(tex, smp, v.uv) * u.scale;
}
"#;
    let (w, h) = (32u32, 32u32);
    // 2x2 texture: red, green / blue, white; sampled nearest.
    let tex = Image::new(&ctx, 2, 2, DXGI_FORMAT_R8G8B8A8_UNORM, ImageUsage::SAMPLED | ImageUsage::COPY_DST, 1, "tex").unwrap();
    let mut texels = vec![0u8; cmd::copy_size(&tex) as usize];
    let pitch = cmd::row_pitch(&tex) as usize;
    texels[..8].copy_from_slice(&[255, 0, 0, 255, 0, 255, 0, 255]);
    texels[pitch..pitch + 8].copy_from_slice(&[0, 0, 255, 255, 255, 255, 255, 255]);
    let up = Buffer::with_data(&ctx, &texels, BufferUsage::COPY_SRC, "texels").unwrap();
    let ub = Buffer::with_data(&ctx, &[0.5f32, 1.0, 1.0, 1.0].iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>(), BufferUsage::UNIFORM, "u").unwrap();
    let smp = Sampler::new(&ctx, false, false).unwrap();
    let color = Image::new(&ctx, w, h, DXGI_FORMAT_R8G8B8A8_UNORM, ImageUsage::COLOR_TARGET | ImageUsage::COPY_SRC, 1, "color").unwrap();
    let layout = SetLayout::new(
        &ctx,
        &[
            Binding { binding: 0, kind: Kind::Uniform, count: 1 },
            Binding { binding: 1, kind: Kind::Texture, count: 1 },
            Binding { binding: 2, kind: Kind::Sampler, count: 1 },
        ],
    )
    .unwrap();
    let vs = Shader::from_wgsl(&ctx, src, Stage::Vertex, "vs").unwrap();
    let fs = Shader::from_wgsl(&ctx, src, Stage::Fragment, "fs").unwrap();
    let pipe = Pipeline::graphics(
        &ctx,
        &GraphicsDesc {
            vertex: &vs,
            fragment: Some(&fs),
            buffers: &[],
            topology: Topology::TriangleList,
            cull: Cull::None,
            front_ccw: true,
            color: &[ColorTarget { format: DXGI_FORMAT_R8G8B8A8_UNORM, blend: None, write: WRITE_ALL }],
            depth: None,
            sets: &[&layout],
            push: 0,
        },
    )
    .unwrap();
    let pool = DescriptorPool::new(&ctx, 4).unwrap();
    let set = pool.alloc(&layout).unwrap();
    pool.write_buffer(&set, 0, Kind::Uniform, &ub, 0, 16);
    pool.write_image(&set, 1, 0, Kind::Texture, &tex);
    pool.write_sampler(&set, 2, &smp);
    ctx.submit_now(|cl| {
        cmd::transition(&ctx, cl, &tex, Use::UNDEFINED, Use::COPY_DST);
        cmd::copy_buffer_to_image(&ctx, cl, &up, &tex);
        cmd::transition(&ctx, cl, &tex, Use::COPY_DST, Use::SAMPLED);
        cmd::transition(&ctx, cl, &color, Use::UNDEFINED, Use::COLOR_TARGET);
        cmd::begin_rendering(&ctx, cl, &Targets { color: &[(color.rtv(), Some([0.0; 4]))], depth: None, extent: Extent { width: w, height: h } });
        pipe.bind(cl);
        pipe.bind_set(cl, 0, &set);
        // SAFETY: recording with everything bound.
        unsafe { cl.DrawInstanced(3, 1, 0, 0) };
        cmd::end_rendering(&ctx, cl);
    })
    .unwrap();
    let px = read(&ctx, &color, Use::COLOR_TARGET);
    let at = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [px[i], px[i + 1], px[i + 2], px[i + 3]]
    };
    // Red is halved by the uniform; uv (0,0) is the image's top left.
    let tl = at(4, 4);
    assert!(matches!(tl, [127 | 128, 0, 0, 255]), "top left texel (red * 0.5): {tl:?}");
    assert_eq!(at(20, 4), [0, 255, 0, 255], "top right texel (green)");
    assert_eq!(at(4, 20), [0, 0, 255, 255], "bottom left texel (blue)");
}

#[test]
fn frames_in_flight_cycle() {
    let _one = one_device();
    let Some(ctx) = ctx() else { return };
    let mut frames = rhi_dx12::cmd::Frames::new(&ctx, 3).unwrap();
    for _ in 0..10 {
        let _cl = frames.begin().unwrap();
        frames.submit().unwrap();
    }
    frames.wait_all().unwrap();
}
