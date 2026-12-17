//! `Texture::is_unique`: the renderer reuses a picture texture only when no
//! thread holds it and the GPU is done with it.

use sor_gpu as gpu;

#[test]
fn unique_until_held_viewed_or_in_flight() {
    let Ok((device, queue)) = gpu::open(&gpu::Options::default()) else {
        eprintln!("no Vulkan device: skipped");
        return;
    };
    let tex = device.create_texture(&gpu::TextureDescriptor {
        label: Some("pic"),
        size: gpu::Extent3d { width: 16, height: 16, depth_or_array_layers: 1 },
        format: gpu::TextureFormat::Rgba8Unorm,
        usage: gpu::TextureUsages::RENDER_ATTACHMENT,
        ..Default::default()
    });
    assert!(tex.is_unique());
    let held = tex.clone();
    assert!(!tex.is_unique());
    drop(held);
    assert!(tex.is_unique());
    let view = tex.create_view(&Default::default());
    assert!(!tex.is_unique());
    let mut enc = device.create_command_encoder(&Default::default());
    let _ = enc.begin_render_pass(&gpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(gpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: gpu::Operations { load: gpu::LoadOp::Clear(gpu::Color::BLACK), store: gpu::StoreOp::Store },
        })],
        ..Default::default()
    });
    drop(view);
    let at = queue.submit([enc.finish()]);
    device.poll(gpu::PollType::Wait { submission_index: Some(at), timeout: None }).unwrap();
    // Finished work is let go at the next submit.
    queue.submit([device.create_command_encoder(&Default::default()).finish()]);
    assert!(tex.is_unique());
}
