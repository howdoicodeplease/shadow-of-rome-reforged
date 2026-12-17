//! Two threads recording and submitting at the same time, as the game does
//! (main thread draws the window, render thread draws the frame and stamps
//! GPU timers). Before command buffers got a pool each, this corrupted the
//! driver's shared command pool and crashed in vkEndCommandBuffer /
//! vkQueueSubmit2.

use sor_gpu as gpu;

fn device() -> Option<(gpu::Device, gpu::Queue)> {
    gpu::open(&gpu::Options { validation: std::env::var("RHI_VK_VALIDATION").is_ok_and(|v| v == "1"), ..Default::default() }).ok()
}

#[test]
fn record_and_submit_on_two_threads() {
    let Some((device, queue)) = device() else {
        eprintln!("no Vulkan device: skipped");
        return;
    };
    let target = |label| {
        device.create_texture(&gpu::TextureDescriptor {
            label: Some(label),
            size: gpu::Extent3d { width: 64, height: 64, depth_or_array_layers: 1 },
            format: gpu::TextureFormat::Rgba8Unorm,
            usage: gpu::TextureUsages::RENDER_ATTACHMENT,
            ..Default::default()
        })
    };
    let textures = [target("a"), target("b")];
    std::thread::scope(|s| {
        for t in &textures {
            let (device, queue) = (&device, &queue);
            s.spawn(move || {
                let view = t.create_view(&Default::default());
                for i in 0..2000u32 {
                    let mut enc = device.create_command_encoder(&Default::default());
                    for _ in 0..4 {
                        let _ = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                            label: None,
                            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                                view: &view,
                                depth_slice: None,
                                resolve_target: None,
                                ops: gpu::Operations {
                                    load: gpu::LoadOp::Clear(gpu::Color { r: (i % 7) as f64 / 7.0, g: 0.0, b: 0.0, a: 1.0 }),
                                    store: gpu::StoreOp::Store,
                                },
                            })],
                            ..Default::default()
                        });
                    }
                    queue.submit([enc.finish()]);
                }
            });
        }
    });
    device.poll(gpu::PollType::wait_indefinitely()).unwrap();
}
