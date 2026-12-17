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

/// One thread uploads into a fresh texture and reads it back while the
/// other thread keeps submitting. The upload sits in the shared pending
/// command buffer; whichever thread submits next carries it, and it must
/// reach the queue before the reading thread's own submit.
#[test]
fn upload_then_read_while_other_thread_submits() {
    let Some((device, queue)) = device() else {
        eprintln!("no Vulkan device: skipped");
        return;
    };
    let stop = std::sync::atomic::AtomicBool::new(false);
    const N: u32 = 64;
    std::thread::scope(|s| {
        let (device, queue, stop) = (&device, &queue, &stop);
        s.spawn(move || {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let enc = device.create_command_encoder(&Default::default());
                queue.submit([enc.finish()]);
            }
        });
        let readback = device.create_buffer(&gpu::BufferDescriptor {
            label: Some("readback"),
            size: (N * N * 4) as u64,
            usage: gpu::BufferUsages::MAP_READ | gpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut bad = 0;
        for i in 0..3000u32 {
            let tex = device.create_texture(&gpu::TextureDescriptor {
                label: Some("up"),
                size: gpu::Extent3d { width: N, height: N, depth_or_array_layers: 1 },
                format: gpu::TextureFormat::Rgba8Unorm,
                usage: gpu::TextureUsages::COPY_DST | gpu::TextureUsages::COPY_SRC,
                ..Default::default()
            });
            let v = (i % 250) as u8 + 1;
            let data = vec![v; (N * N * 4) as usize];
            queue.write_texture(
                gpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: gpu::Origin3d::ZERO, aspect: gpu::TextureAspect::All },
                &data,
                gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(N * 4), rows_per_image: Some(N) },
                gpu::Extent3d { width: N, height: N, depth_or_array_layers: 1 },
            );
            let mut enc = device.create_command_encoder(&Default::default());
            enc.copy_texture_to_buffer(
                gpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: gpu::Origin3d::ZERO, aspect: gpu::TextureAspect::All },
                gpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(N * 4), rows_per_image: Some(N) },
                },
                gpu::Extent3d { width: N, height: N, depth_or_array_layers: 1 },
            );
            let at = queue.submit([enc.finish()]);
            device.poll(gpu::PollType::Wait { submission_index: Some(at), timeout: None }).unwrap();
            let got = readback.slice(..).get_mapped_range().unwrap();
            if got.iter().any(|&b| b != v) {
                bad += 1;
            }
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(bad, 0, "{bad} of 3000 read-backs did not see their upload");
    });
}
