//! Draws native items on whatever adapter is present (a software Vulkan
//! driver is enough) and checks pixels against the CPU reference. Skips when
//! there is no adapter.

use sor_native::backend::{Backend, TargetViews, COLOR_FORMAT, DEPTH_FORMAT, MOTION_FORMAT};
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
        part: PartKey { instance: 0x50_0000, part: 0 },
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
    let views = TargetViews { color: &cv, depth: Some(&dv), gs_size: [W as f32, H as f32], zpsm: zpsm::Z24, motion: None };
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
fn back_face_test_follows_the_winding_parity_bit() {
    let Some((dev, q)) = device() else { return };
    let mut d = part(1000.0);
    d.program = ModelProgram::BackFace;
    // With h bit 10 clear on every vertex, the strip's second triangle
    // (cz >= 0) is culled; with bit 10 set on its last vertex it is kept.
    for (bit, kept) in [(0u32, 1usize), (1 << 10, 2)] {
        let mut b = Backend::new(dev.clone(), q.clone());
        let mut mesh = quad(10.0);
        mesh.vertices[3].h |= bit;
        b.upload_mesh(d.mesh, &mesh);
        let t = target(&dev, &q, [0.0; 4]);
        draw(&mut b, &dev, &q, &t, &[&Item::Model(d.clone())]);
        let px = read(&dev, &q, &t.color);
        assert_eq!(reference::triangles(&d, &mesh).len(), kept);
        assert!(px[25 * 64 + 25][3] > 100.0);
        assert_eq!(px[40 * 64 + 40][3] > 100.0, kept == 2);
    }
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
        layer: Layer::Ui,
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
        layer: Layer::Ui,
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

fn motion_target(dev: &wgpu::Device) -> wgpu::Texture {
    dev.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: MOTION_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn read_motion(dev: &wgpu::Device, q: &wgpu::Queue, t: &wgpu::Texture) -> Vec<[f32; 2]> {
    let row = (W * 4).div_ceil(256) * 256;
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
            let o = y * row as usize + x * 4;
            let c = |i: usize| f16(u16::from_le_bytes([data[o + i * 2], data[o + i * 2 + 1]]));
            out.push([c(0), c(1)]);
        }
    }
    out
}

fn draw_mv(b: &mut Backend, dev: &wgpu::Device, q: &wgpu::Queue, t: &Target, mv: &wgpu::Texture, items: &[&Item]) {
    let cv = t.color.create_view(&Default::default());
    let dv = t.depth.create_view(&Default::default());
    let mvv = mv.create_view(&Default::default());
    let views =
        TargetViews { color: &cv, depth: Some(&dv), gs_size: [W as f32, H as f32], zpsm: zpsm::Z24, motion: Some(&mvv) };
    let mut enc = dev.create_command_encoder(&Default::default());
    b.encode(&mut enc, &views, items);
    q.submit([enc.finish()]);
}

#[test]
fn motion_vectors_follow_the_part_and_ignore_jitter() {
    let Some((dev, q)) = device() else { return };
    let mut b = Backend::new(dev.clone(), q.clone());
    let mesh = quad(10.0);
    let mut d = part(1000.0);
    b.upload_mesh(d.mesh, &mesh);
    // Frame 1: no history, so no motion.
    b.begin_frame([0.0, 0.0], false);
    let t = target(&dev, &q, [0.0; 4]);
    let mv = motion_target(&dev);
    draw_mv(&mut b, &dev, &q, &t, &mv, &[&Item::Model(d.clone())]);
    assert_eq!(read_motion(&dev, &q, &mv)[32 * 64 + 32], [0.0, 0.0]);
    b.end_frame();
    // Frame 2: the part moved 4 pixels right, and the frame is jittered by
    // a quarter pixel; motion must be exactly -4, 0.
    d.camera.ws[3][0] += 4.0;
    b.begin_frame([0.25, -0.25], false);
    let t = target(&dev, &q, [0.0; 4]);
    let mv = motion_target(&dev);
    draw_mv(&mut b, &dev, &q, &t, &mv, &[&Item::Model(d.clone())]);
    let m = read_motion(&dev, &q, &mv)[32 * 64 + 34];
    assert!((m[0] + 4.0).abs() < 0.01 && m[1].abs() < 0.01, "{m:?}");
    b.end_frame();
    // A camera cut drops history: motion is zero again.
    b.begin_frame([0.0, 0.0], true);
    let t = target(&dev, &q, [0.0; 4]);
    let mv = motion_target(&dev);
    d.camera.ws[3][0] += 4.0;
    draw_mv(&mut b, &dev, &q, &t, &mv, &[&Item::Model(d)]);
    assert_eq!(read_motion(&dev, &q, &mv)[32 * 64 + 36], [0.0, 0.0]);
}

/// A stage part with the same camera as [`part`]: model (0,0) at pixel
/// (32,32), fog scale 0.1 (Z 1000 gives F = 100), alpha tag 0x81.
fn stage_part(groups: usize) -> StageDraw {
    let m = part(1000.0);
    StageDraw {
        part: PartKey { instance: 0x60_0000, part: 0 },
        mesh: MeshKey { addr: 0x20_0000, generation: 0 },
        program: StageProgram::Prelit,
        camera: Camera { fog_scale: 0.1, ..m.camera },
        lights: StageLights::default(),
        alpha: 0x81,
        groups: vec![Material::default(); groups],
        target: m.target,
        clip: false,
    }
}

/// A square strip from (-h,-h) to (h,h), prelit colour `rgb`, the first two
/// vertices flagged as a strip start.
fn stage_quad(h: f32, rgb: [u8; 3]) -> StageMesh {
    let v = |x: f32, y: f32, f: u8| StageVertex { pos: [x, y, 0.0], uv: [0, 0], rgbf: [rgb[0], rgb[1], rgb[2], f] };
    StageMesh { vertices: vec![v(-h, -h, 2), v(h, -h, 2), v(-h, h, 0), v(h, h, 0)], groups: vec![4] }
}

#[test]
fn stage_part_matches_reference_with_fog() {
    let Some((dev, q)) = device() else { return };
    let mut b = Backend::new(dev.clone(), q.clone());
    let mut d = stage_part(1);
    d.groups[0].fog = Some([0x40, 0x40, 0x40]);
    let mesh = stage_quad(10.0, [200, 100, 50]);
    b.upload_stage_mesh(d.mesh, &mesh);
    let t = target(&dev, &q, [0.0; 4]);
    draw(&mut b, &dev, &q, &t, &[&Item::Stage(StageSet { instance: 0, draws: vec![d.clone()] })]);
    let px = read(&dev, &q, &t.color);
    let tris = reference::stage_triangles(&d, &mesh);
    assert_eq!(tris.len(), 2);
    let r = tris[0].1[2];
    assert_eq!(r.fog, 100);
    // (F * C + (255 - F) * 0x40) >> 8.
    let fog = |c: u8| ((100 * c as u32 + 155 * 0x40) >> 8) as f32;
    let want = [fog(r.rgba[0]), fog(r.rgba[1]), fog(r.rgba[2]), 0x81 as f32];
    assert!(near(px[32 * 64 + 32], want, 0.6), "{:?} vs {want:?}", px[32 * 64 + 32]);
    assert_eq!(px[10 * 64 + 10], [0.0; 4]);
    assert_eq!(b.stats.skipped.len(), 0, "{:?}", b.stats.skipped);
}

#[test]
fn stage_strip_crosses_groups_and_lights_add() {
    let Some((dev, q)) = device() else { return };
    let mut b = Backend::new(dev.clone(), q.clone());
    let mut d = stage_part(2);
    // Group 1 is untextured too, but its draw must cover the triangle its
    // first vertex closes with group 0's two.
    let mut mesh = stage_quad(10.0, [100, 0, 0]);
    mesh.groups = vec![3, 1];
    d.program = StageProgram::Lit;
    d.lights.lc[1] = [0.5, 0.25, 0.0, 0.0];
    d.lights.lv[0][1] = 10.0;
    d.lights.lv[1][1] = 10.0;
    d.lights.lv[3][1] = 1e-6;
    b.upload_stage_mesh(d.mesh, &mesh);
    let t = target(&dev, &q, [0.0; 4]);
    draw(&mut b, &dev, &q, &t, &[&Item::Stage(StageSet { instance: 0, draws: vec![d.clone()] })]);
    let px = read(&dev, &q, &t.color);
    let tris = reference::stage_triangles(&d, &mesh);
    assert_eq!(tris.iter().map(|t| t.0).collect::<Vec<_>>(), vec![0, 1]);
    // Near the light (top right corner) colour is about 100 + 64, 32.
    let p = px[41 * 64 + 41];
    assert!(p[0] > 155.0 && p[1] > 25.0 && p[3] > 100.0, "{p:?}");
}

#[test]
fn stage_back_face_uses_f_bit_0() {
    let Some((dev, q)) = device() else { return };
    for (bit, kept) in [(0u8, 1usize), (1, 2)] {
        let mut b = Backend::new(dev.clone(), q.clone());
        let mut d = stage_part(1);
        d.program = StageProgram::PrelitBackFace;
        let mut mesh = stage_quad(10.0, [100, 100, 100]);
        mesh.vertices[3].rgbf[3] |= bit;
        b.upload_stage_mesh(d.mesh, &mesh);
        let t = target(&dev, &q, [0.0; 4]);
        draw(&mut b, &dev, &q, &t, &[&Item::Stage(StageSet { instance: 0, draws: vec![d.clone()] })]);
        let px = read(&dev, &q, &t.color);
        assert_eq!(reference::stage_triangles(&d, &mesh).len(), kept);
        assert!(px[25 * 64 + 25][3] > 100.0);
        assert_eq!(px[40 * 64 + 40][3] > 100.0, kept == 2);
    }
}

#[test]
fn stage_clipping_keeps_the_piece_inside_near_z_without_fog() {
    let Some((dev, q)) = device() else { return };
    // Left edge at z = -300 (beyond Wc's -z plane at -100), right edge at
    // z = 0: z = -100 at x = 10/3, so only x > 3.33 survives.
    let mut mesh = stage_quad(10.0, [200, 100, 50]);
    for v in &mut mesh.vertices {
        v.pos[2] = if v.pos[0] < 0.0 { -300.0 } else { 0.0 };
    }
    for clip in [false, true] {
        let mut b = Backend::new(dev.clone(), q.clone());
        let mut d = stage_part(1);
        d.clip = clip;
        d.groups[0].fog = Some([0x40, 0x40, 0x40]);
        b.upload_stage_mesh(d.mesh, &mesh);
        let t = target(&dev, &q, [0.0; 4]);
        draw(&mut b, &dev, &q, &t, &[&Item::Stage(StageSet { instance: 0, draws: vec![d.clone()] })]);
        let px = read(&dev, &q, &t.color);
        let tris = reference::stage_triangles(&d, &mesh);
        if !clip {
            assert!(tris.is_empty());
            assert_eq!(px[32 * 64 + 40], [0.0; 4]);
            continue;
        }
        assert!(!tris.is_empty() && tris.iter().all(|t| t.1.iter().all(|v| v.no_fog)));
        let xs: Vec<f32> = tris.iter().flat_map(|t| t.1.iter().map(|v| v.x)).collect();
        let min_x = xs.iter().cloned().fold(f32::MAX, f32::min);
        assert!((min_x - 35.3125).abs() < 0.1, "{min_x}");
        // Unfogged prelit colour on the kept side, nothing on the cut side.
        assert!(near(px[32 * 64 + 40], [200.0, 100.0, 50.0, 0x81 as f32], 0.6), "{:?}", px[32 * 64 + 40]);
        assert_eq!(px[32 * 64 + 30], [0.0; 4]);
        assert_eq!(b.stats.skipped.len(), 0, "{:?}", b.stats.skipped);
    }
}

#[test]
fn stage_clipping_drops_trivially_outside_and_culls_back_faces() {
    let Some((dev, q)) = device() else { return };
    let mut b = Backend::new(dev.clone(), q.clone());
    let mut d = stage_part(1);
    d.clip = true;
    d.program = StageProgram::PrelitBackFace;
    let mut mesh = stage_quad(10.0, [100, 100, 100]);
    // Triangle (0,1,2) partly beyond -z; (1,2,3) fully inside.
    mesh.vertices[0].pos[2] = -300.0;
    // The strip alternates winding: parity 1 on vertex 3 makes (1,2,3)
    // front-facing, parity 1 on vertex 2 makes the clipped one's piece
    // back-facing.
    mesh.vertices[2].rgbf[3] |= 1;
    mesh.vertices[3].rgbf[3] |= 1;
    b.upload_stage_mesh(d.mesh, &mesh);
    let t = target(&dev, &q, [0.0; 4]);
    draw(&mut b, &dev, &q, &t, &[&Item::Stage(StageSet { instance: 0, draws: vec![d.clone()] })]);
    let px = read(&dev, &q, &t.color);
    let tris = reference::stage_triangles(&d, &mesh);
    assert_eq!(tris.len(), 1);
    assert!(!tris[0].1[0].no_fog);
    assert!(px[40 * 64 + 40][3] > 100.0);
    assert_eq!(px[25 * 64 + 25], [0.0; 4]);
    // Every vertex beyond +x: dropped whatever the program.
    let mut far = stage_quad(10.0, [100, 100, 100]);
    for v in &mut far.vertices {
        v.pos[0] += 500.0;
    }
    assert!(reference::stage_triangles(&d, &far).is_empty());
}

#[test]
fn clipped_model_keeps_the_piece_inside_near_z_and_joins_batches() {
    let Some((dev, q)) = device() else { return };
    // Left edge at z = -300 (beyond Wc's -z plane at -100), right edge at
    // z = 0: only x > 10/3 survives, unlit by the clip (ambient colour).
    let mut mesh = quad(10.0);
    for v in &mut mesh.vertices {
        v.pos[2] = if v.pos[0] < 0.0 { -300.0 } else { 0.0 };
    }
    for clip in [false, true] {
        let mut b = Backend::new(dev.clone(), q.clone());
        let mut d = part(1000.0);
        if clip {
            d.program = ModelProgram::Clipped { back_face: false };
        }
        b.upload_mesh(d.mesh, &mesh);
        let t = target(&dev, &q, [0.0; 4]);
        draw(&mut b, &dev, &q, &t, &[&Item::Model(d.clone())]);
        let px = read(&dev, &q, &t.color);
        let tris = reference::triangles(&d, &mesh);
        assert_eq!(tris.is_empty(), !clip);
        if clip {
            assert!(near(px[32 * 64 + 40], [128.0, 64.0, 32.0, 128.0], 0.6), "{:?}", px[32 * 64 + 40]);
        } else {
            assert_eq!(px[32 * 64 + 40], [0.0; 4]);
        }
        assert_eq!(px[32 * 64 + 30], [0.0; 4]);
    }
    // Two batches of two vertices each: a strip that only closes across
    // the batch boundary. The GS vertex queue carries across the kicks, so
    // model[0] and model[3] both draw both triangles.
    let mut split = quad(10.0);
    split.batches = vec![2, 2];
    let mut d = part(1000.0);
    assert_eq!(reference::triangles(&d, &split).len(), 2);
    d.program = ModelProgram::Clipped { back_face: false };
    assert_eq!(reference::triangles(&d, &split).len(), 2);
    let mut b = Backend::new(dev.clone(), q.clone());
    b.upload_mesh(d.mesh, &split);
    let t = target(&dev, &q, [0.0; 4]);
    draw(&mut b, &dev, &q, &t, &[&Item::Model(d)]);
    let px = read(&dev, &q, &t.color);
    assert!(px[28 * 64 + 28][3] > 100.0 && px[36 * 64 + 36][3] > 100.0);
}
