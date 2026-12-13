//! wgpu and rhi-dx12 on one device: wgpu clears a texture, rhi-dx12 draws
//! into the same ID3D12Resource, wgpu reads it back.
#![cfg(all(windows, feature = "wgpu"))]

use rhi_dx12::cmd::{self, Targets};
use rhi_dx12::pipeline::{ColorTarget, Cull, GraphicsDesc, Pipeline, Topology, WRITE_ALL};
use rhi_dx12::resource::{Extent, Image, ImageUsage};
use rhi_dx12::shader::{Shader, Stage};
use rhi_dx12::windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM;

const SHADER: &str = r#"
@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(i & 2u) * 2.0 - 1.0;
    // Covers the left half only.
    return vec4<f32>(min(x, 0.0), y, 0.0, 1.0);
}
@fragment
fn fs() -> @location(0) vec4<f32> { return vec4<f32>(0.0, 1.0, 0.0, 1.0); }
"#;

#[test]
fn wgpu_and_rhi_dx12_draw_into_one_texture() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
        eprintln!("skipping: no D3D12 adapter");
        return;
    };
    eprintln!("device: {}", adapter.get_info().name);
    let shared = match rhi_dx12::shared::open_shared(&adapter, &Default::default()) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("skipping: {e}");
            return;
        }
    };
    let (dev, queue, ctx) = (&shared.device, &shared.queue, &shared.ctx);
    let (w, h) = (64u32, 32u32);
    let tex = dev.create_texture(&wgpu::TextureDescriptor {
        label: Some("shared"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = tex.create_view(&Default::default());
    let mut enc = dev.create_command_encoder(&Default::default());
    {
        let _p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::RED), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
    }
    queue.submit([enc.finish()]);

    let raw = rhi_dx12::shared::raw_texture(&tex).unwrap();
    let image = Image::from_raw(ctx, raw, DXGI_FORMAT_R8G8B8A8_UNORM, w, h, 1, ImageUsage::COLOR_TARGET).unwrap();
    let vs = Shader::from_wgsl(ctx, SHADER, Stage::Vertex, "vs").unwrap();
    let fs = Shader::from_wgsl(ctx, SHADER, Stage::Fragment, "fs").unwrap();
    let pipe = Pipeline::graphics(
        ctx,
        &GraphicsDesc {
            vertex: &vs,
            fragment: Some(&fs),
            buffers: &[],
            topology: Topology::TriangleList,
            cull: Cull::None,
            front_ccw: true,
            color: &[ColorTarget { format: DXGI_FORMAT_R8G8B8A8_UNORM, blend: None, write: WRITE_ALL }],
            depth: None,
            sets: &[],
            push: 0,
        },
    )
    .unwrap();
    ctx.submit_now(|cl| {
        // wgpu left it in RENDER_TARGET after its pass; we keep it there.
        cmd::begin_rendering(ctx, cl, &Targets { color: &[(image.rtv(), None)], depth: None, extent: Extent { width: w, height: h } });
        pipe.bind(cl);
        // SAFETY: recording with everything bound.
        unsafe { cl.DrawInstanced(3, 1, 0, 0) };
        cmd::end_rendering(ctx, cl);
    })
    .unwrap();

    let buf = dev.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (256 * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = dev.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        tex.as_image_copy(),
        wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256), rows_per_image: None } },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| ());
    dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = buf.slice(..).get_mapped_range().unwrap().to_vec();
    let at = |x: u32, y: u32| {
        let i = (y * 256 + x * 4) as usize;
        [data[i], data[i + 1], data[i + 2], data[i + 3]]
    };
    assert_eq!(at(5, 16), [0, 255, 0, 255], "rhi-dx12 drew the left half");
    assert_eq!(at(60, 16), [255, 0, 0, 255], "wgpu's clear is kept on the right");
    drop(image);
}
