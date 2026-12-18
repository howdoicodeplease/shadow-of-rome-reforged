//! `cargo run -p sor-vr --example xr_check [FRAMES]`: opens the OpenXR
//! runtime and the headset, our Vulkan device on its GPU, a session, and
//! runs FRAMES headset frames (each eye cleared to a colour, the panel
//! half transparent), printing the states and the first frame's eyes.
//! Headless: `XRT_COMPOSITOR_NULL=1 monado-service &` (Monado's simulated
//! headset) first.

use sor_vr::{Session, Show, Status, XrSetup};

fn clear(enc: &mut gpu::CommandEncoder, t: &gpu::Texture, c: gpu::Color) {
    use rhi_vk::ash::vk::ImageLayout as L;
    enc.vk_layout(t, L::COLOR_ATTACHMENT_OPTIMAL, L::GENERAL);
    {
        let view = t.create_view(&Default::default());
        let _ = enc.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("xr clear"),
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: gpu::Operations { load: gpu::LoadOp::Clear(c), store: gpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    enc.vk_layout(t, L::GENERAL, L::COLOR_ATTACHMENT_OPTIMAL);
}

fn main() -> Result<(), String> {
    let frames: u32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(120);
    let setup = XrSetup::new()?;
    println!("runtime {}, headset {:?}, Vulkan >= {:?}", setup.runtime, setup.system_name, setup.vulkan_min);
    println!("instance extensions {:?}", setup.instance_extensions);
    println!("device extensions {:?}", setup.device_extensions);
    let opts = gpu::Options {
        backend: Some(gpu::Backend::Vulkan),
        instance_extensions: setup.instance_extensions.clone(),
        optional_device_extensions: setup.device_extensions.clone(),
        pick_device: Some(setup.pick_device()),
        ..Default::default()
    };
    let (device, queue) = gpu::open(&opts).map_err(|e| e.to_string())?;
    let ctx = device.raw_vk().ok_or("no Vulkan context")?.clone();
    println!("GPU {}", ctx.info.name);
    let mut s = Session::new(setup, ctx)?;
    println!("eyes {:?}, format {:?}", s.eye_chains(), s.format());
    let (mut drawn, mut idle) = (0u32, 0u32);
    let t0 = std::time::Instant::now();
    while drawn < frames && t0.elapsed().as_secs() < 30 {
        match s.poll() {
            Status::Exit => {
                println!("runtime ended the session");
                break;
            }
            Status::Idle => {
                idle += 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
                continue;
            }
            Status::Running => {}
        }
        let Some(f) = s.begin_frame()? else { continue };
        if drawn % 30 == 0 {
            let h = s.hands(&f);
            println!("hands: left {:?} right {:?} head {:?}", h.left, h.right, h.head);
            s.buzz(1, 0.5, 0.05);
        }
        if drawn == 0 {
            println!("first frame: should render {}, period {} ns, eyes {:?}", f.should_render, f.period_ns, f.eyes);
        }
        let im = s.acquire()?;
        let [(lw, lh), (rw, rh)] = s.eye_chains();
        let fmt = s.format();
        let usage = gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::TEXTURE_BINDING;
        let l = device.wrap_vk_image(im.eyes[0], fmt, lw, lh, usage);
        let r = device.wrap_vk_image(im.eyes[1], fmt, rw, rh, usage);
        let p = device.wrap_vk_image(im.panel, fmt, sor_vr::PANEL_SIZE.0, sor_vr::PANEL_SIZE.1, usage);
        let mut enc = device.create_command_encoder(&Default::default());
        clear(&mut enc, &l, gpu::Color { r: 0.8, g: 0.1, b: 0.1, a: 1.0 });
        clear(&mut enc, &r, gpu::Color { r: 0.1, g: 0.1, b: 0.8, a: 1.0 });
        clear(&mut enc, &p, gpu::Color { r: 0.0, g: 0.25, b: 0.0, a: 0.5 });
        queue.submit([enc.finish()]);
        s.end_frame(&f, Show::Stereo { hud: true })?;
        drawn += 1;
    }
    let _ = device.poll(gpu::PollType::wait_indefinitely());
    println!("{drawn} frames in {:.2} s ({idle} idle polls), session state {}", t0.elapsed().as_secs_f32(), s.state);
    if drawn == 0 {
        return Err("no frame drawn".into());
    }
    Ok(())
}
