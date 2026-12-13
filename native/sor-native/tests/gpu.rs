//! Draws native items on whatever adapter is present (a software Vulkan
//! driver is enough) and checks pixels against the CPU reference. Skips when
//! there is no adapter.

use sor_native::backend::{Backend, TargetViews, COLOR_FORMAT, DEPTH_FORMAT};
use sor_native::items::*;
use sor_native::reference::{self, zpsm};

const W: u32 = 64;
const H: u32 = 64;

fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: None,
        apply_limit_buckets: false,
    }))
    .ok()?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("sor-native test"),
        required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
        ..Default::default()
    }))
    .ok()
}

struct Target {
    color: wgpu::Texture,
    depth: wgpu::Texture,
}

fn target(dev: &wgpu::Device, q: &wgpu::Queue, clear: [f64; 4]) -> Target {
    let mk = |format, usage| {
        dev.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    let color = mk(COLOR_FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
    let depth = mk(DEPTH_FORMAT, wgpu::TextureUsages::RENDER_ATTACHMENT);
    let mut enc = dev.create_command_encoder(&Default::default());
    {
        let cv = color.create_view(&Default::default());
        let dv = depth.create_view(&Default::default());
        let _ = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &cv,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r: clear[0], g: clear[1], b: clear[2], a: clear[3] }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &dv,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    q.submit([enc.finish()]);
    Target { color, depth }
}

fn f16(h: u16) -> f32 {
    let s = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let e = ((h >> 10) & 0x1f) as i32;
    let m = (h & 0x3ff) as f32;
    s * match e {
        0 => m * 2f32.powi(-24),
        31 => f32::INFINITY,
        _ => (1.0 + m / 1024.0) * 2f32.powi(e - 15),
    }
}

/// Target pixels as GS values: rgb 0..255, alpha 0..128 = 0..1.
fn read(dev: &wgpu::Device, q: &wgpu::Queue, t: &wgpu::Texture) -> Vec<[f32; 4]> {
    let row = (W * 8).div_ceil(256) * 256;
    let buf = dev.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (row * H) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = dev.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        t.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(H) },
        },
        wgpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 },
    );
    q.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    let _ = dev.poll(wgpu::PollType::wait_indefinitely());
    let data = buf.get_mapped_range(..).expect("mapped");
    let mut out = Vec::new();
    for y in 0..H as usize {
        for x in 0..W as usize {
            let o = y * row as usize + x * 8;
            let c = |i: usize| f16(u16::from_le_bytes([data[o + i * 2], data[o + i * 2 + 1]]));
            out.push([c(0) * 255.0, c(1) * 255.0, c(2) * 255.0, c(3) * 128.0]);
        }
    }
    out
}

const ID: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// A part whose Ws puts model (0,0) at target pixel (32,32), ambient-lit
/// (128, 64, 32) with alpha 0x80; Wc is a box of half-size 100.
fn part(z: f32) -> ModelDraw {
    let mut ws = ID;
    ws[3] = [2048.0, 2048.0, z, 1.0];
    let mut wc = ID;
    wc[3][3] = 100.0;
    let mut lv = [[0.0; 4]; 4];
    lv[3][3] = 1.0;
    let mut lc = [[0.0; 4]; 4];
    lc[3] = [128.0, 64.0, 32.0, 0.0];
    ModelDraw {
        mesh: MeshKey { addr: 0x10_0000, generation: 0 },
        program: ModelProgram::Base,
        joints: vec![ID, ID],
        camera: Camera { wc, ws, offset: [2048.0 - 32.0, 2048.0 - 32.0], fog_scale: 0.0 },
        lights: ModelLights { lv, lc },
        alpha: 0x80,
        material: Material::default(),
        target: TargetKey { fbp: 0, fbw: 1, psm: 0, zbuf: Some((0x40, zpsm::Z24)) },
    }
}

/// A 2-triangle strip square from (-h,-h) to (h,h) in model space.
fn quad(h: f32) -> ModelMesh {
    let v = |x: f32, y: f32| ModelVertex { pos: [x, y, 0.0], ..Default::default() };
    ModelMesh { vertices: vec![v(-h, -h), v(h, -h), v(-h, h), v(h, h)], batches: vec![4] }
}

fn draw(b: &mut Backend, dev: &wgpu::Device, q: &wgpu::Queue, t: &Target, items: &[&Item]) {
    let cv = t.color.create_view(&Default::default());
    let dv = t.depth.create_view(&Default::default());
    let views = TargetViews { color: &cv, depth: Some(&dv), gs_size: [W as f32, H as f32], zpsm: zpsm::Z24 };
    let mut enc = dev.create_command_encoder(&Default::default());
    b.encode(&mut enc, &views, items);
    q.submit([enc.finish()]);
}

fn near(a: [f32; 4], b: [f32; 4], tol: f32) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
}

#[test]
fn model_part_matches_reference() {
    let Some((dev, q)) = device() else {
        eprintln!("no adapter; skipped");
        return;
    };
    let mut b = Backend::new(dev.clone(), q.clone());
    let d = part(1000.0);
    let mesh = quad(10.0);
    b.upload_mesh(d.mesh, &mesh);
    let t = target(&dev, &q, [0.0; 4]);
    draw(&mut b, &dev, &q, &t, &[&Item::Model(d.clone())]);
    let px = read(&dev, &q, &t.color);
    // The reference puts the square at pixels 22..42 with this colour.
    let tris = reference::triangles(&d, &mesh);
    assert_eq!(tris.len(), 2);
    let r = tris[0][0];
    assert_eq!((r.x, r.y), (22.0, 22.0));
    let want = [r.rgba[0] as f32, r.rgba[1] as f32, r.rgba[2] as f32, r.rgba[3] as f32];
    assert!(near(px[32 * W as usize + 32], want, 0.6), "{:?} vs {want:?}", px[32 * 64 + 32]);
    assert!(near(px[23 * W as usize + 23], want, 0.6));
    assert!(near(px[10 * W as usize + 10], [0.0; 4], 0.0));
    assert!(near(px[43 * W as usize + 43], [0.0; 4], 0.0));
    assert_eq!(b.stats.skipped.len(), 0, "{:?}", b.stats.skipped);
}

#[test]
fn guard_band_reject_drops_the_triangle() {
    let Some((dev, q)) = device() else { return };
    let mut b = Backend::new(dev.clone(), q.clone());
    let d = part(1000.0);
    let mut mesh = quad(10.0);
    mesh.vertices[3].pos = [150.0, 10.0, 0.0]; // outside |x| <= 100: second triangle goes
    b.upload_mesh(d.mesh, &mesh);
    let t = target(&dev, &q, [0.0; 4]);
    draw(&mut b, &dev, &q, &t, &[&Item::Model(d.clone())]);
    let px = read(&dev, &q, &t.color);
    assert_eq!(reference::triangles(&d, &mesh).len(), 1);
    // First triangle (-10,-10),(10,-10),(-10,10) covers pixel (25,25);
    // the dropped one alone covered (40,40).
    assert!(px[25 * 64 + 25][3] > 100.0);
    assert_eq!(px[40 * 64 + 40], [0.0; 4]);
}

#[test]
fn two_matrix_skinning_moves_the_part() {
    let Some((dev, q)) = device() else { return };
    let mut b = Backend::new(dev.clone(), q.clone());
    let mut d = part(1000.0);
    let mut shifted = ID;
    shifted[3] = [20.0, 0.0, 0.0, 1.0];
    d.joints = vec![ID, shifted];
    let mut mesh = quad(5.0);
    for v in &mut mesh.vertices {
        // Rigid on joint 1 (VU address 4): mat_b = 0 means "A, unweighted".
        v.mat_a = 4;
    }
    b.upload_mesh(d.mesh, &mesh);
    let t = target(&dev, &q, [0.0; 4]);
    draw(&mut b, &dev, &q, &t, &[&Item::Model(d)]);
    let px = read(&dev, &q, &t.color);
    assert_eq!(px[32 * 64 + 32], [0.0; 4]);
    assert!(px[32 * 64 + 52][0] > 100.0);
}

#[test]
fn depth_test_keeps_the_larger_z() {
    let Some((dev, q)) = device() else { return };
    let mut b = Backend::new(dev.clone(), q.clone());
    let mesh = quad(10.0);
    let mut near_part = part(2000.0);
    near_part.material.depth_test = DepthTest::GreaterEqual;
    near_part.material.depth_write = true;
    let mut far_part = part(1000.0);
    far_part.material = near_part.material;
    far_part.lights.lc[3] = [0.0, 255.0, 0.0, 0.0];
    b.upload_mesh(near_part.mesh, &mesh);
    let t = target(&dev, &q, [0.0; 4]);
    // Nearer (larger Z) first; the farther one must not overwrite it.
    draw(&mut b, &dev, &q, &t, &[&Item::Model(near_part), &Item::Model(far_part)]);
    let px = read(&dev, &q, &t.color);
    assert!(near(px[32 * 64 + 32], [128.0, 64.0, 32.0, 128.0], 0.6), "{:?}", px[32 * 64 + 32]);
}

#[test]
fn sprites_blend_like_the_gs() {
    let Some((dev, q)) = device() else { return };
    let mut b = Backend::new(dev.clone(), q.clone());
    // Background 0x80 grey, then a red sprite at As = 0x40 (0.5).
    let t = target(&dev, &q, [128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, 1.0]);
    let batch = SpriteBatch {
        sprites: vec![Sprite { rect: [8.0, 8.0, 24.0, 24.0], uv: [0.0; 4], rgba: [255, 0, 0, 0x40], z: 0 }],
        tex_size: [0, 0],
        material: Material { blend: Blend::Alpha, ..Default::default() },
        target: TargetKey { fbp: 0, fbw: 1, psm: 0, zbuf: None },
    };
    draw(&mut b, &dev, &q, &t, &[&Item::Sprites(batch)]);
    let px = read(&dev, &q, &t.color);
    // (Cs - Cd) * As + Cd = (255 - 128) * 0.5 + 128 for red, 64 for g/b.
    let p = px[16 * 64 + 16];
    assert!(near([p[0], p[1], p[2], 0.0], [191.5, 64.0, 64.0, 0.0], 1.0), "{p:?}");
    assert!(near(px[30 * 64 + 30], [128.0, 128.0, 128.0, 128.0], 0.6));
}

#[test]
fn textured_sprite_modulates() {
    let Some((dev, q)) = device() else { return };
    let mut b = Backend::new(dev.clone(), q.clone());
    // 2x1 texture: left texel white (255), right texel 0x40 grey.
    b.upload_texture(1, 2, 1, &[255, 255, 255, 0x80, 0x40, 0x40, 0x40, 0x80]);
    let t = target(&dev, &q, [0.0; 4]);
    let batch = SpriteBatch {
        sprites: vec![Sprite { rect: [0.0, 0.0, 64.0, 64.0], uv: [0.0, 0.0, 2.0, 1.0], rgba: [0x80, 0x80, 0x40, 0x80], z: 0 }],
        tex_size: [2, 1],
        material: Material { texture: Some(TexRef::Native(1)), tfx: TexFunc::Modulate, tcc: true, ..Default::default() },
        target: TargetKey { fbp: 0, fbw: 1, psm: 0, zbuf: None },
    };
    draw(&mut b, &dev, &q, &t, &[&Item::Sprites(batch)]);
    let px = read(&dev, &q, &t.color);
    // Texel * vertex colour / 128: (255, 255, 127.5) on the left, 0x40 * 1 on the right.
    assert!(near(px[10 * 64 + 5], [255.0, 255.0, 127.5, 128.0], 1.0), "{:?}", px[10 * 64 + 5]);
    assert!(near(px[10 * 64 + 60], [64.0, 64.0, 32.0, 128.0], 1.0), "{:?}", px[10 * 64 + 60]);
}
