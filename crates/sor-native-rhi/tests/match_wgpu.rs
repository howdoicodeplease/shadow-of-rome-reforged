//! The native backends draw exactly what the wgpu backend draws.
//!
//! A small scene (skinned and textured model parts, alpha blending, depth,
//! a two-group level part with fog) is drawn by `sor_native::backend` with
//! wgpu into one target and by this crate into another, on one shared
//! device, handed over the way `sor-render` does it; the two must be the
//! same to the bit. Vulkan runs anywhere with a Vulkan 1.3 driver
//! (lavapipe is enough); D3D12 on Windows. Each skips without its API.

use sor_native::backend::{Backend, TargetViews, COLOR_FORMAT, DEPTH_FORMAT};
use sor_native::items::*;
use sor_native::reference::zpsm;

const W: u32 = 96;
const H: u32 = 64;
const ID: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// One device, the native renderer on its Vulkan context.
struct Shared {
    device: gpu::Device,
    queue: gpu::Queue,
    ctx: std::sync::Arc<rhi_vk::Context>,
}

fn open_vk() -> Option<Shared> {
    let opts = gpu::Options { validation: std::env::var("RHI_VK_VALIDATION").is_ok_and(|v| v == "1"), ..Default::default() };
    match gpu::open(&opts) {
        Ok((device, queue)) => {
            let ctx = device.raw_vk()?.clone();
            Some(Shared { device, queue, ctx })
        }
        Err(e) => {
            eprintln!("no Vulkan device ({e}): skipped");
            None
        }
    }
}

struct Target {
    color: gpu::Texture,
    depth: gpu::Texture,
    cv: gpu::TextureView,
    dv: gpu::TextureView,
}

fn target(dev: &gpu::Device, q: &gpu::Queue) -> Target {
    let mk = |format, usage| {
        dev.create_texture(&gpu::TextureDescriptor {
            label: None,
            size: gpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: gpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    // As sor-render makes them.
    let color = mk(
        COLOR_FORMAT,
        gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::COPY_SRC | gpu::TextureUsages::TEXTURE_BINDING,
    );
    let depth = mk(DEPTH_FORMAT, gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::COPY_SRC);
    let cv = color.create_view(&Default::default());
    let dv = depth.create_view(&Default::default());
    let mut enc = dev.create_command_encoder(&Default::default());
    pass(&mut enc, &cv, &dv, true);
    q.submit([enc.finish()]);
    Target { color, depth, cv, dv }
}

/// A pass that clears (setup) or only loads and stores (the hand-over).
fn pass(enc: &mut gpu::CommandEncoder, cv: &gpu::TextureView, dv: &gpu::TextureView, clear: bool) {
    let _ = enc.begin_render_pass(&gpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(gpu::RenderPassColorAttachment {
            view: cv,
            depth_slice: None,
            resolve_target: None,
            ops: gpu::Operations {
                load: if clear { gpu::LoadOp::Clear(gpu::Color { r: 0.1, g: 0.2, b: 0.3, a: 0.5 }) } else { gpu::LoadOp::Load },
                store: gpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(gpu::RenderPassDepthStencilAttachment {
            view: dv,
            depth_ops: Some(gpu::Operations {
                load: if clear { gpu::LoadOp::Clear(0.0) } else { gpu::LoadOp::Load },
                store: gpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
}

fn read(dev: &gpu::Device, q: &gpu::Queue, t: &gpu::Texture) -> Vec<u8> {
    read_px(dev, q, t, 8)
}

/// `read` for a texture of `bpp` bytes per texel.
fn read_px(dev: &gpu::Device, q: &gpu::Queue, t: &gpu::Texture, bpp: u32) -> Vec<u8> {
    let row = (W * bpp).div_ceil(256) * 256;
    let buf = dev.create_buffer(&gpu::BufferDescriptor {
        label: None,
        size: (row * H) as u64,
        usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = dev.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        t.as_image_copy(),
        gpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(H) },
        },
        gpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 },
    );
    q.submit([enc.finish()]);
    buf.slice(..).map_async(gpu::MapMode::Read, |_| {});
    let _ = dev.poll(gpu::PollType::wait_indefinitely());
    let data = buf.get_mapped_range(..).expect("mapped");
    (0..H as usize).flat_map(|y| data[y * row as usize..y * row as usize + (W * bpp) as usize].to_vec()).collect()
}

const TEX: u64 = 0xabc;

fn checker() -> Vec<u8> {
    let mut t = Vec::new();
    for y in 0..8u32 {
        for x in 0..8u32 {
            let on = (x + y) % 2 == 0;
            t.extend_from_slice(&if on { [250, 40, 10, 0x80] } else { [20, 200, 90, 0x40] });
        }
    }
    t
}

fn model_part(n: u32, x: f32, z: f32, m: Material) -> ModelDraw {
    let mut ws = ID;
    ws[3] = [2048.0 + x, 2048.0, z, 1.0];
    let mut wc = ID;
    wc[3][3] = 200.0;
    let mut lv = [[0.0; 4]; 4];
    lv[0] = [0.0, 0.0, 1.0, 0.0];
    lv[3][3] = 1.0;
    let mut lc = [[0.0; 4]; 4];
    lc[0] = [60.0, 30.0, 10.0, 0.0];
    lc[3] = [100.0, 64.0, 32.0, 0.0];
    let mut j1 = ID;
    j1[3] = [3.0, -2.0, 0.0, 1.0];
    ModelDraw {
        part: PartKey { instance: 0x50_0000, part: n },
        mesh: MeshKey { addr: 0x10_0000, generation: 0 },
        program: ModelProgram::Base,
        joints: vec![ID, j1].into(),
        camera: Camera { wc, ws, offset: [2048.0 - 48.0, 2048.0 - 32.0], fog_scale: 0.0 },
        lights: ModelLights { lv, lc },
        alpha: 0x70 + n as u8,
        material: m,
        target: TargetKey { fbp: 0, fbw: 2, psm: 0, zbuf: Some((0x40, zpsm::Z24)) },
    }
}

fn model_mesh() -> ModelMesh {
    let v = |x: f32, y: f32, u: u16, vv: u16, mat_b: u32| ModelVertex {
        pos: [x, y, 0.0],
        normal: [0.0, 0.0, 1.0],
        uv: [u, vv],
        mat_a: 0,
        mat_b,
        h: 16 | (16 << 5),
        ..Default::default()
    };
    ModelMesh {
        vertices: vec![v(-12.0, -12.0, 0, 0, 0), v(12.0, -12.0, 4096, 0, 4), v(-12.0, 12.0, 0, 4096, 0), v(12.0, 12.0, 4096, 4096, 4)],
        batches: vec![4],
    }
}

fn stage_mesh() -> StageMesh {
    let v = |x: f32, y: f32, rgb: [u8; 3], f: u8| StageVertex { pos: [x, y, 0.0], uv: [(x as i32 * 64 + 2048) as u16, 100], rgbf: [rgb[0], rgb[1], rgb[2], f] };
    // Group 0: one triangle; group 1: a strip of five (so it starts at an
    // offset that needs the padding).
    let mut vs = vec![v(-40.0, -30.0, [200, 10, 10], 2), v(-20.0, -30.0, [200, 10, 10], 2), v(-40.0, -10.0, [200, 10, 10], 0)];
    for i in 0..7 {
        let x = -30.0 + i as f32 * 8.0;
        let y = if i % 2 == 0 { 10.0 } else { 28.0 };
        vs.push(v(x, y, [10, 120, 220], if i < 2 { 2 } else { 0 }));
    }
    StageMesh { vertices: vs, groups: vec![3, 7] }
}

fn stage_draw(tex: bool) -> StageDraw {
    let m = model_part(9, 0.0, 900.0, Material::default());
    let mut g1 = Material { fog: Some([0x40, 0x50, 0x60]), depth_test: DepthTest::GreaterEqual, depth_write: true, ..Default::default() };
    if tex {
        g1.texture = Some(TexRef::Native(TEX));
        g1.repeat = true;
    }
    StageDraw {
        part: PartKey { instance: 0x60_0000, part: 0 },
        mesh: MeshKey { addr: 0x20_0000, generation: 0 },
        program: StageProgram::Prelit,
        camera: Camera { fog_scale: 0.1, ..m.camera },
        lights: StageLights::default(),
        alpha: 0x81,
        groups: vec![Material { depth_test: DepthTest::GreaterEqual, depth_write: true, ..Default::default() }, g1],
        target: m.target,
        clip: false,
    }
}

const BIG: MeshKey = MeshKey { addr: 0x30_0000, generation: 0 };

/// A quad far bigger than the clip box (half-size 200): the clipping
/// programs cut it.
fn big_mesh() -> ModelMesh {
    let v = |x: f32, y: f32| ModelVertex { pos: [x, y, 0.0], normal: [0.0, 0.0, 1.0], ..Default::default() };
    ModelMesh { vertices: vec![v(-260.0, -230.0), v(250.0, -240.0), v(-240.0, 250.0), v(230.0, 260.0)], batches: vec![4] }
}

/// model[12]'s second pass over a part: light-map UVs from the normal,
/// constant colour.
fn light_map(mut d: ModelDraw, rate: f32) -> ModelDraw {
    d.program = ModelProgram::LightMap;
    d.lights.lv = [[0.8, 0.1, 0.0, 0.0], [-0.1, 0.9, 0.2, 0.0], [0.0, -0.2, 0.7, 0.0], [0.3, 0.5, 0.8, 0.0]];
    d.lights.lc[3] = [90.0, 140.0, 200.0, 0.0];
    d.lights.lc[0][0] = rate;
    d
}

fn scene() -> Vec<Item> {
    let textured = Material {
        texture: Some(TexRef::Native(TEX)),
        tfx: TexFunc::Modulate,
        tcc: true,
        depth_test: DepthTest::GreaterEqual,
        depth_write: true,
        ..Default::default()
    };
    let blended = Material { blend: Blend::Alpha, depth_test: DepthTest::GreaterEqual, alpha_ref: Some(0x10), ..textured };
    let added = Material { blend: Blend::Add, texture: None, ..Default::default() };
    let mut big = model_part(7, 0.0, 400.0, Material { depth_test: DepthTest::GreaterEqual, depth_write: true, ..Default::default() });
    big.mesh = BIG;
    big.program = ModelProgram::Clipped { back_face: false };
    let mut clipped_stage = stage_draw(false);
    clipped_stage.clip = true;
    clipped_stage.part.part = 1;
    clipped_stage.camera.ws[3][0] += 30.0;
    vec![
        Item::Models(ModelSet { instance: 3, draws: vec![big] }),
        Item::Stage(StageSet { instance: 1, draws: vec![stage_draw(true)] }),
        Item::Stage(StageSet { instance: 4, draws: vec![clipped_stage] }),
        Item::Models(ModelSet {
            instance: 2,
            draws: vec![
                model_part(0, -20.0, 1000.0, textured),
                model_part(1, -8.0, 1200.0, blended),
                model_part(2, 20.0, 800.0, Material { filter: Filter::Linear, ..textured }),
                model_part(3, 26.0, 1500.0, added),
                light_map(model_part(4, 0.0, 1000.0, Material { blend: Blend::AddFix(0x60), ..textured }), 0.3),
                light_map(model_part(5, -20.0, 1000.0, Material { blend: Blend::AddDst, ..textured }), 0.2),
                // AFAIL = RGB_ONLY: the passing pixels, then the failing
                // ones colour only.
                model_part(6, 10.0, 900.0, Material { blend: Blend::Alpha, alpha_ref: Some(0x40), ..textured }),
                model_part(
                    7,
                    10.0,
                    900.0,
                    Material { blend: Blend::Alpha, alpha_ref: Some(0x40), alpha_fail: true, depth_write: false, ..textured },
                ),
            ],
        }),
    ]
}

/// The wgpu backend's picture.
fn wgpu_picture(dev: &gpu::Device, q: &gpu::Queue) -> Vec<u8> {
    wgpu_picture_parallax(dev, q, 0.0)
}

/// The wgpu backend's picture with the level texture marked as a parallax
/// one (height in alpha, `sor_native::parallax`) of relief `depth`.
fn wgpu_picture_parallax(dev: &gpu::Device, q: &gpu::Queue, depth: f32) -> Vec<u8> {
    let mut b = Backend::new(dev.clone(), q.clone());
    b.set_parallax(TEX, depth);
    let items = if depth > 0.0 { parallax_scene() } else { scene() };
    b.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
    b.upload_mesh(BIG, &big_mesh());
    b.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
    b.upload_texture(TEX, 8, 8, &checker());
    let t = target(dev, q);
    let views = TargetViews { color: &t.cv, depth: Some(&t.dv), gs_size: [W as f32, H as f32], zpsm: zpsm::Z24, motion: None };
    for item in &items {
        let mut enc = dev.create_command_encoder(&Default::default());
        b.encode(&mut enc, &views, &[item]);
        q.submit([enc.finish()]);
    }
    assert!(b.stats.skipped.is_empty(), "{:?}", b.stats.skipped);
    read(dev, q, &t.color)
}

fn rhi_target() -> sor_native_rhi::Target {
    sor_native_rhi::Target { gs_size: [W as f32, H as f32], size: [W, H], zpsm: zpsm::Z24, has_depth: true }
}

fn compare(a: &[u8], b: &[u8], what: &str) {
    let differ = a.chunks(8).zip(b.chunks(8)).filter(|(x, y)| x != y).count();
    let drawn = a.chunks(8).filter(|x| *x != &a[..8]).count();
    assert!(drawn > 500, "scene drew too little ({drawn} pixels) to compare");
    assert_eq!(differ, 0, "{what}: {differ} of {} pixels differ from wgpu", a.len() / 8);
}

#[test]
fn vulkan_draws_what_wgpu_draws() {
    let Some(sh) = open_vk() else { return };
    let (dev, q) = (sh.device.clone(), sh.queue.clone());
    let want = wgpu_picture(&dev, &q);
    let mut r = sor_native_rhi::vk::VkNative::new(sh.ctx.clone(), dev.clone()).expect("native vk");
    r.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
    r.upload_mesh(BIG, &big_mesh());
    r.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
    r.upload_texture(TEX, 8, 8, &checker());
    let t = target(&dev, &q);
    let items = scene();
    for item in &items {
        // As sor-render: wgpu's pass ends its use, then ours follows.
        let mut enc = dev.create_command_encoder(&Default::default());
        pass(&mut enc, &t.cv, &t.dv, false);
        let vt = sor_native_rhi::vk::VkTarget { color: &t.color, color_view: &t.cv, depth: Some((&t.depth, &t.dv)), motion: None, t: rhi_target() };
        let cb = r.encode(&vt, &[item]).expect("recorded");
        let i = q.submit([enc.finish(), cb]);
        r.submitted(&i);
    }
    assert!(r.prep.stats.skipped.is_empty(), "{:?}", r.prep.stats.skipped);
    let got = read(&dev, &q, &t.color);
    compare(&want, &got, "Vulkan");
    // Frames go round the slots without trouble.
    for _ in 0..4 {
        r.end_frame();
    }
    drop(r);
}

/// The persistent path (`SOR_RHI_PERSIST`, default on): the same scene
/// drawn over several frames, round every slot, keeps making the same
/// picture, and from the second round on no draw makes a set of its own.
/// A mesh uploaded again (area change) gets fresh sets.
#[test]
fn vulkan_keeps_sets_across_frames() {
    let Some(sh) = open_vk() else { return };
    let (dev, q) = (sh.device.clone(), sh.queue.clone());
    let want = wgpu_picture(&dev, &q);
    let mut r = sor_native_rhi::vk::VkNative::new(sh.ctx.clone(), dev.clone()).expect("native vk");
    let Some(_) = r.persist_stats() else { return };
    r.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
    r.upload_mesh(BIG, &big_mesh());
    r.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
    r.upload_texture(TEX, 8, 8, &checker());
    let items = scene();
    let mut made = Vec::new();
    for frame in 0..8 {
        if frame == 6 {
            // An area change: the model mesh comes again.
            r.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
        }
        let t = target(&dev, &q);
        for item in &items {
            let mut enc = dev.create_command_encoder(&Default::default());
            pass(&mut enc, &t.cv, &t.dv, false);
            let vt = sor_native_rhi::vk::VkTarget { color: &t.color, color_view: &t.cv, depth: Some((&t.depth, &t.dv)), motion: None, t: rhi_target() };
            let cb = r.encode(&vt, &[item]).expect("recorded");
            let i = q.submit([enc.finish(), cb]);
            r.submitted(&i);
        }
        let got = read(&dev, &q, &t.color);
        compare(&want, &got, &format!("Vulkan frame {frame}"));
        made.push(r.persist_stats().expect("on").0);
        r.end_frame();
    }
    // One draw buffer per slot (3): its sets are made in the first round.
    assert!(made[2] > made[0], "{made:?}");
    assert_eq!(made[3], made[2], "second round made sets: {made:?}");
    assert_eq!(made[5], made[2], "{made:?}");
    assert!(made[6] > made[5], "a mesh uploaded again kept its old sets: {made:?}");
    assert!(r.persist_stats().expect("on").1 > 0);
    drop(r);
}

/// `scene` with the level draws seen in perspective (the eye at z =
/// -20000; the other cameras are orthographic, where parallax has no eye).
fn parallax_scene() -> Vec<Item> {
    let mut items = scene();
    for item in &mut items {
        if let Item::Stage(set) = item {
            for d in &mut set.draws {
                d.camera.wc[2][3] = 0.01;
            }
        }
    }
    items
}

/// Parallax occlusion mapping on a level group (the stage shader's
/// march): Vulkan draws what wgpu draws, and it changes the picture.
#[test]
fn vulkan_draws_parallax_like_wgpu() {
    let Some(sh) = open_vk() else { return };
    let (dev, q) = (sh.device.clone(), sh.queue.clone());
    let plain = wgpu_picture(&dev, &q);
    let want = wgpu_picture_parallax(&dev, &q, 0.3);
    assert_ne!(plain, want, "parallax changed nothing");
    let mut r = sor_native_rhi::vk::VkNative::new(sh.ctx.clone(), dev.clone()).expect("native vk");
    r.prep.parallax.insert(TEX, 0.3);
    r.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
    r.upload_mesh(BIG, &big_mesh());
    r.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
    r.upload_texture(TEX, 8, 8, &checker());
    let t = target(&dev, &q);
    for item in &parallax_scene() {
        let mut enc = dev.create_command_encoder(&Default::default());
        pass(&mut enc, &t.cv, &t.dv, false);
        let vt = sor_native_rhi::vk::VkTarget { color: &t.color, color_view: &t.cv, depth: Some((&t.depth, &t.dv)), motion: None, t: rhi_target() };
        let cb = r.encode(&vt, &[item]).expect("recorded");
        let i = q.submit([enc.finish(), cb]);
            r.submitted(&i);
    }
    let got = read(&dev, &q, &t.color);
    compare(&want, &got, "Vulkan parallax");
    drop(r);
}

#[cfg(windows)]
// Off until sor-gpu has its Direct3D 12 backend.
#[cfg(any())]
#[test]
fn d3d12_draws_what_wgpu_draws() {
    let Some(a) = adapter(gpu::Backends::DX12) else {
        eprintln!("no D3D12 adapter: skipped");
        return;
    };
    let sh = match rhi_dx12::shared::open_shared(&a, &desc(&a)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("rhi-dx12: {e}: skipped");
            return;
        }
    };
    let (dev, q) = (sh.device.clone(), sh.queue.clone());
    let want = wgpu_picture(&dev, &q);
    let mut r = sor_native_rhi::dx12::Dx12Native::new(sh.ctx.clone(), dev.clone()).expect("native dx12");
    r.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
    r.upload_mesh(BIG, &big_mesh());
    r.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
    r.upload_texture(TEX, 8, 8, &checker());
    let t = target(&dev, &q);
    let items = scene();
    for item in &items {
        let mut enc = dev.create_command_encoder(&Default::default());
        pass(&mut enc, &t.cv, &t.dv, false);
        q.submit([enc.finish()]);
        let dt = sor_native_rhi::dx12::DxTarget { color: &t.color, depth: Some(&t.depth), motion: None, t: rhi_target() };
        r.encode(&dt, &[item]);
    }
    assert!(r.prep.stats.skipped.is_empty(), "{:?}", r.prep.stats.skipped);
    // Our lists ran after wgpu's last submit: wait for them before reading.
    sh.ctx.wait_idle().expect("idle");
    sh.ctx.check_validation().expect("D3D12 debug layer");
    let got = read(&dev, &q, &t.color);
    compare(&want, &got, "D3D12");
    for _ in 0..4 {
        r.end_frame();
    }
    drop(r);
}

/// Screen-space fx draws (particles, decals and effects reach the backend
/// in this form or are expanded to it): a textured alpha blend, a FIX
/// additive one, a colour-only one with an alpha-test split, depth tested.
fn fx_item() -> Item {
    use sor_native::fx::{FxDraw, FxSet, FxVertex, ScreenDraw};
    let quad = |x0: f32, y0: f32, x1: f32, y1: f32, z: f32, rgba: [u8; 4]| -> Vec<FxVertex> {
        let v = |x: f32, y: f32, s: f32, t: f32| FxVertex { xy: [x, y], z, q: 1.0, st: [s, t], rgba, fog: 255.0 };
        let (a, b, c, d) = (v(x0, y0, 0.0, 0.0), v(x1, y0, 8.0, 0.0), v(x0, y1, 0.0, 8.0), v(x1, y1, 8.0, 8.0));
        vec![a, b, c, b, d, c]
    };
    let tex = Material {
        texture: Some(TexRef::Native(TEX)),
        tfx: TexFunc::Modulate,
        tcc: true,
        depth_test: DepthTest::GreaterEqual,
        ..Default::default()
    };
    let screen = |material, gs_alpha, color_only, alpha_rgb_only, verts| {
        FxDraw::Screen(ScreenDraw { camera: Camera::default(), material, gs_alpha, color_only, alpha_rgb_only, depth_on_pass: None, verts })
    };
    Item::Fx(FxSet {
        instance: 9,
        draws: vec![
            screen(tex, Some(0x44), false, None, quad(10.0, 8.0, 50.0, 40.0, 3000.0, [0x80, 0x60, 0x40, 0x50])),
            screen(
                Material { texture: None, depth_test: DepthTest::Always, ..Default::default() },
                Some(0x60_0000_0068),
                false,
                None,
                quad(30.0, 20.0, 80.0, 60.0, 0.0, [0x40, 0x80, 0x20, 0x80]),
            ),
            screen(
                Material { depth_write: true, alpha_ref: None, ..tex },
                Some(0x44),
                false,
                Some(0x30),
                quad(5.0, 30.0, 45.0, 62.0, 9000.0, [0x30, 0x30, 0x90, 0x40]),
            ),
        ],
        target: TargetKey { fbp: 0, fbw: 2, psm: 0, zbuf: None },
    })
}

#[cfg(windows)]
// Off until sor-gpu has its Direct3D 12 backend.
#[cfg(any())]
#[test]
fn d3d12_draws_fx_like_wgpu_in_one_batch() {
    let Some(a) = adapter(gpu::Backends::DX12) else {
        eprintln!("no D3D12 adapter: skipped");
        return;
    };
    let sh = match rhi_dx12::shared::open_shared(&a, &desc(&a)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("rhi-dx12: {e}: skipped");
            return;
        }
    };
    let (dev, q) = (sh.device.clone(), sh.queue.clone());
    // wgpu: the scene, then the fx item through `encode_fx`.
    let mut items = scene();
    items.insert(2, fx_item());
    let want = {
        let mut b = Backend::new(dev.clone(), q.clone());
        b.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
        b.upload_mesh(BIG, &big_mesh());
        b.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
        b.upload_texture(TEX, 8, 8, &checker());
        let t = target(&dev, &q);
        let views = TargetViews { color: &t.cv, depth: Some(&t.dv), gs_size: [W as f32, H as f32], zpsm: zpsm::Z24, motion: None };
        for item in &items {
            let mut enc = dev.create_command_encoder(&Default::default());
            match item {
                Item::Fx(set) => b.encode_fx(&mut enc, &views, set),
                _ => b.encode(&mut enc, &views, &[item]),
            }
            q.submit([enc.finish()]);
        }
        assert!(b.stats.skipped.is_empty(), "{:?}", b.stats.skipped);
        read(&dev, &q, &t.color)
    };
    // D3D12: everything in one hand-over, as `sor-render` batches it.
    let mut r = sor_native_rhi::dx12::Dx12Native::new(sh.ctx.clone(), dev.clone()).expect("native dx12");
    r.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
    r.upload_mesh(BIG, &big_mesh());
    r.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
    r.upload_texture(TEX, 8, 8, &checker());
    let t = target(&dev, &q);
    let mut enc = dev.create_command_encoder(&Default::default());
    pass(&mut enc, &t.cv, &t.dv, false);
    q.submit([enc.finish()]);
    let dt = sor_native_rhi::dx12::DxTarget { color: &t.color, depth: Some(&t.depth), motion: None, t: rhi_target() };
    let refs: Vec<&Item> = items.iter().collect();
    r.encode(&dt, &refs);
    assert!(r.prep.stats.skipped.is_empty(), "{:?}", r.prep.stats.skipped);
    assert_eq!(r.prep.stats.segments, 1, "one hand-over");
    sh.ctx.wait_idle().expect("idle");
    sh.ctx.check_validation().expect("D3D12 debug layer");
    let got = read(&dev, &q, &t.color);
    compare(&want, &got, "D3D12 with fx");
    for _ in 0..4 {
        r.end_frame();
    }
    drop(r);
}

/// Planar shadows: one caster that falls on everything (group 0, depth
/// tested), one that only falls on receiving ground (group 1, none here),
/// one cut-out part with a texture and alpha test.
fn shadow_item() -> Item {
    let tex = Material {
        texture: Some(TexRef::Native(TEX)),
        tfx: TexFunc::Modulate,
        tcc: true,
        alpha_ref: Some(0x40),
        depth_test: DepthTest::GreaterEqual,
        ..Default::default()
    };
    let caster = |n, x, z, m, group, everywhere| ShadowCaster { draw: model_part(n, x, z, m), flatten: ID, group, everywhere, scene: None };
    Item::Shadows(PlanarShadows {
        casters: vec![
            caster(10, -12.0, 3000.0, Material { depth_test: DepthTest::GreaterEqual, ..Default::default() }, 0, true),
            caster(11, 10.0, 2000.0, Material::default(), 1, false),
            caster(12, 22.0, 2500.0, tex, 2, true),
        ],
        darkness: 0x30,
        target: TargetKey { fbp: 0, fbw: 2, psm: 0, zbuf: Some((0x40, zpsm::Z24)) },
    })
}

#[cfg(windows)]
// Off until sor-gpu has its Direct3D 12 backend.
#[cfg(any())]
#[test]
fn d3d12_draws_shadows_like_wgpu() {
    let Some(a) = adapter(gpu::Backends::DX12) else {
        eprintln!("no D3D12 adapter: skipped");
        return;
    };
    let sh = match rhi_dx12::shared::open_shared(&a, &desc(&a)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("rhi-dx12: {e}: skipped");
            return;
        }
    };
    let (dev, q) = (sh.device.clone(), sh.queue.clone());
    let mut items = scene();
    items.push(shadow_item());
    items.push(fx_item());
    let want = {
        let mut b = Backend::new(dev.clone(), q.clone());
        b.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
        b.upload_mesh(BIG, &big_mesh());
        b.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
        b.upload_texture(TEX, 8, 8, &checker());
        let t = target(&dev, &q);
        let views = TargetViews { color: &t.cv, depth: Some(&t.dv), gs_size: [W as f32, H as f32], zpsm: zpsm::Z24, motion: None };
        for item in &items {
            let mut enc = dev.create_command_encoder(&Default::default());
            match item {
                Item::Fx(set) => b.encode_fx(&mut enc, &views, set),
                Item::Shadows(s) => b.encode_shadows(&mut enc, &views, [W, H], s),
                _ => b.encode(&mut enc, &views, &[item]),
            }
            q.submit([enc.finish()]);
        }
        assert!(b.stats.skipped.is_empty(), "{:?}", b.stats.skipped);
        read(&dev, &q, &t.color)
    };
    let mut r = sor_native_rhi::dx12::Dx12Native::new(sh.ctx.clone(), dev.clone()).expect("native dx12");
    r.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
    r.upload_mesh(BIG, &big_mesh());
    r.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
    r.upload_texture(TEX, 8, 8, &checker());
    let t = target(&dev, &q);
    // Twice (the second into a fresh target): the second run reuses the masks (their
    // state carried from the first list).
    for round in 0..2 {
        let t2;
        let tt = if round == 0 {
            &t
        } else {
            t2 = target(&dev, &q);
            &t2
        };
        let mut enc = dev.create_command_encoder(&Default::default());
        pass(&mut enc, &tt.cv, &tt.dv, false);
        q.submit([enc.finish()]);
        let dt = sor_native_rhi::dx12::DxTarget { color: &tt.color, depth: Some(&tt.depth), motion: None, t: rhi_target() };
        let refs: Vec<&Item> = items.iter().collect();
        r.encode(&dt, &refs);
        assert!(r.prep.stats.skipped.is_empty(), "{:?}", r.prep.stats.skipped);
        sh.ctx.wait_idle().expect("idle");
        sh.ctx.check_validation().expect("D3D12 debug layer");
        let got = read(&dev, &q, &tt.color);
        compare(&want, &got, &format!("D3D12 with shadows, round {round}"));
        r.end_frame();
    }
    for _ in 0..4 {
        r.end_frame();
    }
    drop(r);
}

/// The scene with smooth textures (mips, trilinear + 16x anisotropic
/// samplers, as the game runs by default), plus fx and shadows, through
/// one D3D12 hand-over: shader compiler and sampler details show here.
#[cfg(windows)]
// Off until sor-gpu has its Direct3D 12 backend.
#[cfg(any())]
#[test]
fn d3d12_smooth_textures_like_wgpu() {
    let Some(a) = adapter(gpu::Backends::DX12) else {
        eprintln!("no D3D12 adapter: skipped");
        return;
    };
    let sh = match rhi_dx12::shared::open_shared(&a, &desc(&a)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("rhi-dx12: {e}: skipped");
            return;
        }
    };
    let (dev, q) = (sh.device.clone(), sh.queue.clone());
    let mut items = scene();
    items.push(fx_item());
    items.push(shadow_item());
    // A 64x64 texture (7 mip levels) so the smooth samplers have levels.
    let big_tex: Vec<u8> = (0..64 * 64).flat_map(|i| {
        let (x, y) = (i % 64, i / 64);
        [(x * 4) as u8, (y * 4) as u8, ((x ^ y) * 4) as u8, 0x80]
    }).collect();
    let want = {
        let mut b = Backend::new(dev.clone(), q.clone());
        b.set_smooth_textures(true);
        b.set_pixel_shift([2.0, 2.0]);
        b.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
        b.upload_mesh(BIG, &big_mesh());
        b.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
        b.upload_texture(TEX, 64, 64, &big_tex);
        let t = target(&dev, &q);
        let views = TargetViews { color: &t.cv, depth: Some(&t.dv), gs_size: [W as f32, H as f32], zpsm: zpsm::Z24, motion: None };
        for item in &items {
            let mut enc = dev.create_command_encoder(&Default::default());
            match item {
                Item::Fx(set) => b.encode_fx(&mut enc, &views, set),
                Item::Shadows(s) => b.encode_shadows(&mut enc, &views, [W, H], s),
                _ => b.encode(&mut enc, &views, &[item]),
            }
            q.submit([enc.finish()]);
        }
        assert!(b.stats.skipped.is_empty(), "{:?}", b.stats.skipped);
        read(&dev, &q, &t.color)
    };
    let mut r = sor_native_rhi::dx12::Dx12Native::new(sh.ctx.clone(), dev.clone()).expect("native dx12");
    r.prep.smooth_textures = true;
    r.prep.set_pixel_shift([2.0, 2.0]);
    r.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
    r.upload_mesh(BIG, &big_mesh());
    r.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
    r.upload_texture(TEX, 64, 64, &big_tex);
    let t = target(&dev, &q);
    let mut enc = dev.create_command_encoder(&Default::default());
    pass(&mut enc, &t.cv, &t.dv, false);
    q.submit([enc.finish()]);
    let dt = sor_native_rhi::dx12::DxTarget { color: &t.color, depth: Some(&t.depth), motion: None, t: rhi_target() };
    let refs: Vec<&Item> = items.iter().collect();
    r.encode(&dt, &refs);
    assert!(r.prep.stats.skipped.is_empty(), "{:?}", r.prep.stats.skipped);
    sh.ctx.wait_idle().expect("idle");
    sh.ctx.check_validation().expect("D3D12 debug layer");
    compare(&want, &read(&dev, &q, &t.color), "D3D12 smooth textures");
    for _ in 0..4 {
        r.end_frame();
    }
    drop(r);
}

/// wgpu's picture of the scene with an fx item among the scene items.
fn wgpu_picture_with_fx(dev: &gpu::Device, q: &gpu::Queue, items: &[Item]) -> Vec<u8> {
    let mut b = Backend::new(dev.clone(), q.clone());
    b.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
    b.upload_mesh(BIG, &big_mesh());
    b.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
    b.upload_texture(TEX, 8, 8, &checker());
    let t = target(dev, q);
    let views = TargetViews { color: &t.cv, depth: Some(&t.dv), gs_size: [W as f32, H as f32], zpsm: zpsm::Z24, motion: None };
    for item in items {
        let mut enc = dev.create_command_encoder(&Default::default());
        match item {
            Item::Fx(set) => b.encode_fx(&mut enc, &views, set),
            _ => b.encode(&mut enc, &views, &[item]),
        }
        q.submit([enc.finish()]);
    }
    assert!(b.stats.skipped.is_empty(), "{:?}", b.stats.skipped);
    read(dev, q, &t.color)
}

#[test]
fn vulkan_draws_fx_like_wgpu_in_one_batch() {
    let Some(sh) = open_vk() else { return };
    let (dev, q) = (sh.device.clone(), sh.queue.clone());
    let mut items = scene();
    items.insert(2, fx_item());
    let want = wgpu_picture_with_fx(&dev, &q, &items);
    let mut r = sor_native_rhi::vk::VkNative::new(sh.ctx.clone(), dev.clone()).expect("native vk");
    r.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
    r.upload_mesh(BIG, &big_mesh());
    r.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
    r.upload_texture(TEX, 8, 8, &checker());
    let t = target(&dev, &q);
    let mut enc = dev.create_command_encoder(&Default::default());
    pass(&mut enc, &t.cv, &t.dv, false);
    let vt = sor_native_rhi::vk::VkTarget { color: &t.color, color_view: &t.cv, depth: Some((&t.depth, &t.dv)), motion: None, t: rhi_target() };
    let refs: Vec<&Item> = items.iter().collect();
    let cb = r.encode(&vt, &refs).expect("recorded");
    let i = q.submit([enc.finish(), cb]);
        r.submitted(&i);
    assert!(r.prep.stats.skipped.is_empty(), "{:?}", r.prep.stats.skipped);
    assert_eq!(r.prep.stats.segments, 1);
    let got = read(&dev, &q, &t.color);
    compare(&want, &got, "Vulkan with fx");
    drop(r);
}

#[test]
fn vulkan_draws_shadows_like_wgpu() {
    let Some(sh) = open_vk() else { return };
    let (dev, q) = (sh.device.clone(), sh.queue.clone());
    let mut items = scene();
    items.push(shadow_item());
    items.push(fx_item());
    let want = {
        let mut b = Backend::new(dev.clone(), q.clone());
        b.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
        b.upload_mesh(BIG, &big_mesh());
        b.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
        b.upload_texture(TEX, 8, 8, &checker());
        let t = target(&dev, &q);
        let views = TargetViews { color: &t.cv, depth: Some(&t.dv), gs_size: [W as f32, H as f32], zpsm: zpsm::Z24, motion: None };
        for item in &items {
            let mut enc = dev.create_command_encoder(&Default::default());
            match item {
                Item::Fx(set) => b.encode_fx(&mut enc, &views, set),
                Item::Shadows(s) => b.encode_shadows(&mut enc, &views, [W, H], s),
                _ => b.encode(&mut enc, &views, &[item]),
            }
            q.submit([enc.finish()]);
        }
        assert!(b.stats.skipped.is_empty(), "{:?}", b.stats.skipped);
        read(&dev, &q, &t.color)
    };
    let mut r = sor_native_rhi::vk::VkNative::new(sh.ctx.clone(), dev.clone()).expect("native vk");
    r.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
    r.upload_mesh(BIG, &big_mesh());
    r.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
    r.upload_texture(TEX, 8, 8, &checker());
    // Twice, the second into a fresh target: the masks are reused (sampled
    // on entry instead of undefined).
    for round in 0..2 {
        let t = target(&dev, &q);
        let mut enc = dev.create_command_encoder(&Default::default());
        pass(&mut enc, &t.cv, &t.dv, false);
        let vt = sor_native_rhi::vk::VkTarget { color: &t.color, color_view: &t.cv, depth: Some((&t.depth, &t.dv)), motion: None, t: rhi_target() };
        let refs: Vec<&Item> = items.iter().collect();
        let cb = r.encode(&vt, &refs).expect("recorded");
        let i = q.submit([enc.finish(), cb]);
            r.submitted(&i);
        assert!(r.prep.stats.skipped.is_empty(), "{:?}", r.prep.stats.skipped);
        let got = read(&dev, &q, &t.color);
        compare(&want, &got, &format!("Vulkan with shadows, round {round}"));
        r.end_frame();
    }
    drop(r);
}

/// A post-chain pass (`post.wgsl` `fs_up`: linear-clamp taps of a
/// texture, added onto the target) inside a viewport, drawn by wgpu and
/// by D3D12 after the same hand-over (the target cleared, the bind group
/// set), must match to the bit.
#[cfg(windows)]
// Off until sor-gpu has its Direct3D 12 backend.
#[cfg(any())]
#[test]
fn d3d12_post_pass_like_wgpu() {
    use sor_native_rhi::fs::{FsBinding, FsPass, FsShader, POST_WGSL};
    let Some(a) = adapter(gpu::Backends::DX12) else {
        eprintln!("no D3D12 adapter: skipped");
        return;
    };
    let sh = match rhi_dx12::shared::open_shared(&a, &desc(&a)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("rhi-dx12: {e}: skipped");
            return;
        }
    };
    let (dev, q) = (sh.device.clone(), sh.queue.clone());
    let tex = |w: u32, h: u32, format, usage| {
        dev.create_texture(&gpu::TextureDescriptor {
            label: None,
            size: gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: gpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    };
    // Source: a 24x16 colour ramp (upsampled into the viewport).
    let (sw, shh) = (24u32, 16u32);
    let src = tex(sw, shh, gpu::TextureFormat::Rgba8Unorm, gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_DST);
    let px: Vec<u8> = (0..sw * shh).flat_map(|i| [(i * 7 % 256) as u8, (i * 13 % 256) as u8, (i * 29 % 256) as u8, 255]).collect();
    q.write_texture(
        src.as_image_copy(),
        &px,
        gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(sw * 4), rows_per_image: Some(shh) },
        gpu::Extent3d { width: sw, height: shh, depth_or_array_layers: 1 },
    );
    let black = tex(1, 1, gpu::TextureFormat::Rgba16Float, gpu::TextureUsages::TEXTURE_BINDING);
    let src_v = src.create_view(&Default::default());
    let black_v = black.create_view(&Default::default());
    let mut u = [0f32; 12];
    u[..4].copy_from_slice(&[sw as f32, shh as f32, 1.0 / sw as f32, 1.0 / shh as f32]);
    let ub: &[u8] = bytemuck::cast_slice(&u);
    let ubuf = dev.create_buffer(&gpu::BufferDescriptor {
        label: None,
        size: ub.len() as u64,
        usage: gpu::BufferUsages::UNIFORM | gpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    q.write_buffer(&ubuf, 0, ub);
    let sampler = dev.create_sampler(&gpu::SamplerDescriptor {
        mag_filter: gpu::FilterMode::Linear,
        min_filter: gpu::FilterMode::Linear,
        ..Default::default()
    });
    let frag = gpu::ShaderStages::FRAGMENT;
    let texb = |binding| gpu::BindGroupLayoutEntry {
        binding,
        visibility: frag,
        ty: gpu::BindingType::Texture {
            sample_type: gpu::TextureSampleType::Float { filterable: true },
            view_dimension: gpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let bgl = dev.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            gpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: gpu::ShaderStages::VERTEX | frag,
                ty: gpu::BindingType::Buffer { ty: gpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            },
            texb(1),
            gpu::BindGroupLayoutEntry { binding: 2, visibility: frag, ty: gpu::BindingType::Sampler(gpu::SamplerBindingType::Filtering), count: None },
            texb(3),
            texb(4),
        ],
    });
    let bind = dev.create_bind_group(&gpu::BindGroupDescriptor {
        label: None,
        layout: &bgl,
        entries: &[
            gpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
            gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(&src_v) },
            gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::Sampler(&sampler) },
            gpu::BindGroupEntry { binding: 3, resource: gpu::BindingResource::TextureView(&black_v) },
            gpu::BindGroupEntry { binding: 4, resource: gpu::BindingResource::TextureView(&black_v) },
        ],
    });
    let module = dev.create_shader_module(gpu::ShaderModuleDescriptor { label: None, source: gpu::ShaderSource::Wgsl(POST_WGSL.into()) });
    let layout = dev.create_pipeline_layout(&gpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
    let add = gpu::BlendComponent { src_factor: gpu::BlendFactor::One, dst_factor: gpu::BlendFactor::One, operation: gpu::BlendOperation::Add };
    let pipe = dev.create_render_pipeline(&gpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(&layout),
        vertex: gpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        fragment: Some(gpu::FragmentState {
            module: &module,
            entry_point: Some("fs_up"),
            compilation_options: Default::default(),
            targets: &[Some(gpu::ColorTargetState {
                format: gpu::TextureFormat::Rgba16Float,
                blend: Some(gpu::BlendState { color: add, alpha: gpu::BlendComponent::REPLACE }),
                write_mask: gpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    let vp = [8.0f32, 4.0, 64.0, 48.0];
    let usage = gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_SRC;
    let fmt = gpu::TextureFormat::Rgba16Float;
    let (want_t, got_t) = (tex(W, H, fmt, usage), tex(W, H, fmt, usage));
    let (want_v, got_v) = (want_t.create_view(&Default::default()), got_t.create_view(&Default::default()));
    let begin = |enc: &mut gpu::CommandEncoder, v: &gpu::TextureView, f: &dyn Fn(&mut gpu::RenderPass)| {
        let mut p = enc.begin_render_pass(&gpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view: v,
                depth_slice: None,
                resolve_target: None,
                ops: gpu::Operations { load: gpu::LoadOp::Clear(gpu::Color { r: 0.25, g: 0.5, b: 0.125, a: 1.0 }), store: gpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_bind_group(0, &bind, &[]);
        f(&mut p);
    };
    // wgpu.
    let mut enc = dev.create_command_encoder(&Default::default());
    begin(&mut enc, &want_v, &|p| {
        p.set_pipeline(&pipe);
        p.set_viewport(vp[0], vp[1], vp[2], vp[3], 0.0, 1.0);
        p.draw(0..3, 0..1);
    });
    q.submit([enc.finish()]);
    let want = read(&dev, &q, &want_t);
    // D3D12, after the hand-over (cleared, bind group set).
    let mut r = sor_native_rhi::dx12::Dx12Native::new(sh.ctx.clone(), dev.clone()).expect("native dx12");
    assert!(r.fs_supported(fmt));
    for round in 0..2 {
        let mut enc = dev.create_command_encoder(&Default::default());
        begin(&mut enc, &got_v, &|_| {});
        q.submit([enc.finish()]);
        let fp = FsPass {
            shader: FsShader::Post,
            entry: "fs_up",
            blend: Some((gpu::BlendFactor::One, gpu::BlendFactor::One, gpu::BlendOperation::Add)),
            format: fmt,
            dst: &got_v,
            size: [W, H],
            viewport: Some(vp),
            uniforms: ub,
            bindings: vec![(1, FsBinding::Texture(&src_v)), (2, FsBinding::LinearClamp), (3, FsBinding::Texture(&black_v)), (4, FsBinding::Texture(&black_v))],
        };
        assert!(r.encode_fs(&fp, None), "round {round}: not drawn");
        sh.ctx.wait_idle().expect("idle");
        sh.ctx.check_validation().expect("D3D12 debug layer");
        let got = read(&dev, &q, &got_t);
        compare(&want, &got, "D3D12 post pass");
        r.end_frame();
    }
    assert_eq!(r.prep.stats.fs_passes, 2);
    for _ in 0..4 {
        r.end_frame();
    }
    drop(r);
}

/// f16 bits to f32 (the targets are RGBA16F).
fn half(b: u16) -> f32 {
    let (s, e, m) = ((b >> 15) as u32, ((b >> 10) & 31) as i32, (b & 1023) as f32);
    let v = if e == 0 { m / 1024.0 * 2f32.powi(-14) } else { (1.0 + m / 1024.0) * 2f32.powi(e - 15) };
    if s == 1 { -v } else { v }
}

/// Largest colour difference between two RGBA16F pictures, in 0..1, and
/// how many pixels differ by more than `tol`.
fn diff(a: &[u8], b: &[u8], tol: f32) -> (f32, usize) {
    let mut worst = 0.0f32;
    let mut n = 0;
    for (pa, pb) in a.chunks(8).zip(b.chunks(8)) {
        let mut d = 0.0f32;
        for c in 0..3 {
            let x = half(u16::from_le_bytes([pa[c * 2], pa[c * 2 + 1]]));
            let y = half(u16::from_le_bytes([pb[c * 2], pb[c * 2 + 1]]));
            d = d.max((x - y).abs());
        }
        worst = worst.max(d);
        n += (d > tol) as usize;
    }
    (worst, n)
}

/// The scene's textured model parts lit by a key light from the side and
/// seen in perspective (so materials have an eye).
fn material_scene() -> Vec<Item> {
    let mut items = scene();
    for item in &mut items {
        if let Item::Models(set) = item {
            for d in &mut set.draws {
                d.camera.wc[2][3] = 0.01;
                // Light 0 along +x (column-major: row 0 of lv is x).
                d.lights.lv[0] = [0.7, 0.0, 0.0, 0.0];
                d.lights.lv[2] = [0.7, 0.0, 0.0, 0.0];
            }
        }
    }
    items
}

fn vk_picture(
    dev: &gpu::Device,
    q: &gpu::Queue,
    ctx: &std::sync::Arc<rhi_vk::Context>,
    items: &[Item],
    material: Option<(&[u8], &[u8], sor_native_rhi::Materials)>,
) -> (Vec<u8>, u64) {
    let mut r = sor_native_rhi::vk::VkNative::new(ctx.clone(), dev.clone()).expect("native vk");
    r.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
    r.upload_mesh(BIG, &big_mesh());
    r.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
    r.upload_texture(TEX, 8, 8, &checker());
    if let Some((n, m, mt)) = material {
        r.upload_material(TEX, 8, 8, n, m);
        r.prep.materials = mt;
        if mt.blood > 0.0 {
            // Blood on skin: every model instance fully hurt.
            for it in items {
                if let Item::Models(set) = it {
                    for d in &set.draws {
                        r.prep.blood.insert(d.part.instance, 1.0);
                    }
                }
                if let Item::Model(d) = it {
                    r.prep.blood.insert(d.part.instance, 1.0);
                }
            }
        }
    }
    let t = target(dev, q);
    for item in items {
        let mut enc = dev.create_command_encoder(&Default::default());
        pass(&mut enc, &t.cv, &t.dv, false);
        let vt = sor_native_rhi::vk::VkTarget { color: &t.color, color_view: &t.cv, depth: Some((&t.depth, &t.dv)), motion: None, t: rhi_target() };
        let cb = r.encode(&vt, &[item]).expect("recorded");
        let i = q.submit([enc.finish(), cb]);
            r.submitted(&i);
    }
    let drawn = r.prep.stats.skipped.get("material shading (drawn)").copied().unwrap_or(0)
        + r.prep.stats.skipped.get("level material shading (drawn)").copied().unwrap_or(0);
    let pic = read(dev, q, &t.color);
    drop(r);
    (pic, drawn)
}

/// Material shading (`fs_material`): with flat maps and no specular or
/// subsurface it lights like the game (per pixel instead of per vertex:
/// within rounding); with a bumpy normal map, skin and specular it changes
/// the lit parts; off, it changes nothing.
#[test]
fn vulkan_material_shading() {
    let Some(sh) = open_vk() else { return };
    let (dev, q) = (sh.device.clone(), sh.queue.clone());
    let items = material_scene();
    let (plain, n0) = vk_picture(&dev, &q, &sh.ctx, &items, None);
    assert_eq!(n0, 0);
    // Maps uploaded but materials off: identical.
    let flat_n: Vec<u8> = (0..64).flat_map(|_| [128u8, 128, 255, 255]).collect();
    let flat_m: Vec<u8> = (0..64).flat_map(|_| [255u8, 0, 255, 0]).collect();
    let off = sor_native_rhi::Materials::default();
    let (same, n1) = vk_picture(&dev, &q, &sh.ctx, &items, Some((&flat_n, &flat_m, off)));
    assert_eq!(n1, 0);
    assert_eq!(diff(&plain, &same, 0.0).1, 0, "materials off changed the picture");
    // Flat maps, no specular/subsurface: the game's lighting per pixel.
    let quiet = sor_native_rhi::Materials { on: true, specular: 0.0, subsurface: 0.0, normal: 1.0, ao: 1.0, ..Default::default() };
    let (flat, n2) = vk_picture(&dev, &q, &sh.ctx, &items, Some((&flat_n, &flat_m, quiet)));
    assert!(n2 > 0, "no draw took the material path");
    let (worst, _) = diff(&plain, &flat, 0.0);
    assert!(worst <= 2.5 / 255.0, "flat material differs from the game's lighting by {worst}");
    // Bumps, skin and specular: a visibly different picture.
    let bumpy_n: Vec<u8> = (0..64u32).flat_map(|i| if (i / 2) % 2 == 0 { [200u8, 128, 220, 255] } else { [56u8, 128, 220, 255] }).collect();
    let skin_m: Vec<u8> = (0..64).flat_map(|_| [100u8, 0, 255, 255]).collect();
    let on = sor_native_rhi::Materials { on: true, ..Default::default() };
    let (rich, _) = vk_picture(&dev, &q, &sh.ctx, &items, Some((&bumpy_n, &skin_m, on)));
    let (worst, changed) = diff(&plain, &rich, 2.0 / 255.0);
    assert!(changed > 50 && worst > 0.02, "materials changed too little ({changed} px, worst {worst})");
    eprintln!("material shading: {changed} px changed, worst {worst}");
    // Eye marks (metal byte 1, subsurface 255): the gloss switch changes
    // them; sweat changes skin.
    let eye_m: Vec<u8> = (0..64).flat_map(|_| [140u8, 1, 255, 255]).collect();
    let dull = sor_native_rhi::Materials { on: true, ..Default::default() };
    let wet = sor_native_rhi::Materials { on: true, eyes: true, ..Default::default() };
    let (a, _) = vk_picture(&dev, &q, &sh.ctx, &items, Some((&flat_n, &eye_m, dull)));
    let (b, _) = vk_picture(&dev, &q, &sh.ctx, &items, Some((&flat_n, &eye_m, wet)));
    assert!(diff(&a, &b, 1.0 / 255.0).1 > 0, "eye gloss changed nothing");
    let sweaty = sor_native_rhi::Materials { on: true, sweat: 1.0, ..Default::default() };
    let (c, _) = vk_picture(&dev, &q, &sh.ctx, &items, Some((&bumpy_n, &skin_m, on)));
    let (d, _) = vk_picture(&dev, &q, &sh.ctx, &items, Some((&bumpy_n, &skin_m, sweaty)));
    eprintln!("sweat diff {:?} eye diff {:?}", diff(&c, &d, 0.0), diff(&a, &b, 0.0));
    assert!(diff(&c, &d, 0.0).1 > 0, "sweat changed nothing");
    // Blood on skin: hurt characters get red patches; none on eye marks.
    let bloody = sor_native_rhi::Materials { on: true, blood: 1.0, ..Default::default() };
    let (e, _) = vk_picture(&dev, &q, &sh.ctx, &items, Some((&bumpy_n, &skin_m, bloody)));
    let (worst, changed) = diff(&c, &e, 1.0 / 255.0);
    eprintln!("blood: {changed} px changed, worst {worst}");
    assert!(changed > 20, "blood changed nothing");
    let eye_blood = sor_native_rhi::Materials { on: true, blood: 1.0, ..Default::default() };
    let (f, _) = vk_picture(&dev, &q, &sh.ctx, &items, Some((&flat_n, &eye_m, eye_blood)));
    assert_eq!(diff(&a, &f, 0.0).1, 0, "blood on eye marks");
    // Strand hair: hair texels (strand direction in the normal map's
    // alpha) change with the switch; maps without hair don't.
    let hair_n: Vec<u8> = (0..64).flat_map(|_| [128u8, 128, 255, 127]).collect();
    let hair_m: Vec<u8> = (0..64).flat_map(|_| [140u8, 0, 255, 20]).collect();
    let hair_on = sor_native_rhi::Materials { on: true, hair: true, ..Default::default() };
    let (g, _) = vk_picture(&dev, &q, &sh.ctx, &items, Some((&hair_n, &hair_m, on)));
    let (h, _) = vk_picture(&dev, &q, &sh.ctx, &items, Some((&hair_n, &hair_m, hair_on)));
    let (worst, changed) = diff(&g, &h, 1.0 / 255.0);
    eprintln!("strand hair: {changed} px changed, worst {worst}");
    assert!(changed > 20, "strand hair changed nothing");
    let (k, _) = vk_picture(&dev, &q, &sh.ctx, &items, Some((&bumpy_n, &skin_m, hair_on)));
    assert_eq!(diff(&c, &k, 0.0).1, 0, "strand hair on texels without hair");
}

/// Material shading on a level group (`stage_material.wgsl`): off and
/// flat maps leave the game's prelit picture, bumps and specular change it.
#[test]
fn vulkan_stage_material_shading() {
    let Some(sh) = open_vk() else { return };
    let (dev, q) = (sh.device.clone(), sh.queue.clone());
    // Only the level: perspective camera (the shader needs an eye).
    let items: Vec<Item> = parallax_scene().into_iter().filter(|i| matches!(i, Item::Stage(_))).collect();
    assert!(!items.is_empty());
    let (plain, n0) = vk_picture(&dev, &q, &sh.ctx, &items, None);
    assert_eq!(n0, 0);
    let flat_n: Vec<u8> = (0..64).flat_map(|_| [128u8, 128, 255, 255]).collect();
    let flat_m: Vec<u8> = (0..64).flat_map(|_| [255u8, 0, 255, 0]).collect();
    let off = sor_native_rhi::Materials::default();
    let (same, _) = vk_picture(&dev, &q, &sh.ctx, &items, Some((&flat_n, &flat_m, off)));
    assert_eq!(diff(&plain, &same, 0.0).1, 0, "materials off changed the level");
    let quiet = sor_native_rhi::Materials { on: true, specular: 0.0, subsurface: 0.0, normal: 1.0, ao: 1.0, ..Default::default() };
    let (flat, n2) = vk_picture(&dev, &q, &sh.ctx, &items, Some((&flat_n, &flat_m, quiet)));
    assert!(n2 > 0, "no level group took the material path");
    let (worst, _) = diff(&plain, &flat, 0.0);
    assert!(worst <= 1.5 / 255.0, "flat level material differs from the prelit picture by {worst}");
    let bumpy_n: Vec<u8> = (0..64u32).flat_map(|i| if (i / 2) % 2 == 0 { [220u8, 128, 200, 255] } else { [36u8, 128, 200, 255] }).collect();
    let shiny_m: Vec<u8> = (0..64).flat_map(|_| [60u8, 0, 140, 0]).collect();
    let on = sor_native_rhi::Materials { on: true, ..Default::default() };
    let (rich, _) = vk_picture(&dev, &q, &sh.ctx, &items, Some((&bumpy_n, &shiny_m, on)));
    let (worst, changed) = diff(&plain, &rich, 2.0 / 255.0);
    assert!(changed > 20 && worst > 0.02, "level materials changed too little ({changed} px, worst {worst})");
    eprintln!("level material shading: {changed} px changed, worst {worst}");
}

/// `scene` one frame on: every part moved and the skinned joint bent, so
/// the motion vectors are not zero.
fn moved_scene() -> Vec<Item> {
    let mut items = scene();
    for item in &mut items {
        match item {
            Item::Models(set) => {
                for d in &mut set.draws {
                    d.camera.ws[3][0] += 3.0;
                    d.camera.ws[3][1] -= 1.5;
                    d.joints[1][3][0] += 2.0;
                }
            }
            Item::Stage(set) => {
                for d in &mut set.draws {
                    d.camera.ws[3][0] -= 2.5;
                }
            }
            _ => {}
        }
    }
    items
}

fn motion_target(dev: &gpu::Device, q: &gpu::Queue) -> (gpu::Texture, gpu::TextureView) {
    let t = dev.create_texture(&gpu::TextureDescriptor {
        label: None,
        size: gpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: gpu::TextureDimension::D2,
        format: sor_native::backend::MOTION_FORMAT,
        usage: gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::COPY_SRC | gpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let v = t.create_view(&Default::default());
    let mut enc = dev.create_command_encoder(&Default::default());
    let _ = enc.begin_render_pass(&gpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(gpu::RenderPassColorAttachment {
            view: &v,
            depth_slice: None,
            resolve_target: None,
            ops: gpu::Operations { load: gpu::LoadOp::Clear(gpu::Color::TRANSPARENT), store: gpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    q.submit([enc.finish()]);
    (t, v)
}

const JITTER: [f32; 2] = [0.25, -0.375];

/// Anti-aliasing frames (jitter, a motion-vector target, last frame's
/// matrices) on Vulkan: picture and motion vectors as the wgpu backend's,
/// an fx item between the models keeps working (one colour target), and
/// an in-between frame's motion points one tick back as wgpu's does.
#[test]
fn vulkan_motion_vectors_like_wgpu() {
    let Some(sh) = open_vk() else { return };
    let (dev, q) = (sh.device.clone(), sh.queue.clone());
    // Frame 2 is an in-between frame (a pose between frames 0 and 1); its
    // model parts are given the pose one tick back (`set_motion_prev`).
    let frames = [scene(), moved_scene(), moved_scene()];
    let fx = fx_item();
    let back = |items: &[Item]| -> Vec<(PartKey, Vec<Mat4>, Mat4)> {
        let Item::Models(set) = &items[3] else { unreachable!() };
        set.draws
            .iter()
            .map(|d| {
                let mut ws = d.camera.ws;
                ws[3][0] -= 5.0;
                (d.part, d.joints.to_vec(), ws)
            })
            .collect()
    };
    // wgpu.
    let mut b = Backend::new(dev.clone(), q.clone());
    b.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
    b.upload_mesh(BIG, &big_mesh());
    b.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
    b.upload_texture(TEX, 8, 8, &checker());
    let mut want = Vec::new();
    for (f, items) in frames.iter().enumerate() {
        let t = target(&dev, &q);
        let (mt, mv) = motion_target(&dev, &q);
        b.begin_frame(JITTER, f == 0);
        if f == 2 {
            b.replay_begin();
            for (p, j, ws) in back(items) {
                b.set_motion_prev(p, j, ws);
            }
        }
        let views = TargetViews { color: &t.cv, depth: Some(&t.dv), gs_size: [W as f32, H as f32], zpsm: zpsm::Z24, motion: Some(&mv) };
        let plain = TargetViews { motion: None, ..views };
        for (i, item) in items.iter().enumerate() {
            let mut enc = dev.create_command_encoder(&Default::default());
            b.encode(&mut enc, &views, &[item]);
            if let (1, Item::Fx(set)) = (i, &fx) {
                b.encode_fx(&mut enc, &plain, set);
            }
            q.submit([enc.finish()]);
        }
        want.push((read(&dev, &q, &t.color), read_px(&dev, &q, &mt, 4)));
        b.end_frame();
        if f == 2 {
            b.replay_end();
        }
    }
    assert!(b.stats.skipped.is_empty(), "{:?}", b.stats.skipped);
    // Vulkan: the fx item in the same hand-over as the models.
    let mut r = sor_native_rhi::vk::VkNative::new(sh.ctx.clone(), dev.clone()).expect("native vk");
    r.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
    r.upload_mesh(BIG, &big_mesh());
    r.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
    r.upload_texture(TEX, 8, 8, &checker());
    for (f, items) in frames.iter().enumerate() {
        let t = target(&dev, &q);
        let (mt, mv) = motion_target(&dev, &q);
        r.prep.begin_frame(JITTER, f == 0);
        if f == 2 {
            r.prep.replay_begin();
            for (p, j, ws) in back(items) {
                r.prep.set_motion_prev(p, j, ws);
            }
        }
        let mut all: Vec<&Item> = items.iter().collect();
        all.insert(2, &fx);
        let mut enc = dev.create_command_encoder(&Default::default());
        pass(&mut enc, &t.cv, &t.dv, false);
        let vt = sor_native_rhi::vk::VkTarget { color: &t.color, color_view: &t.cv, depth: Some((&t.depth, &t.dv)), motion: Some((&mt, &mv)), t: rhi_target() };
        let cb = r.encode(&vt, &all).expect("recorded");
        let i = q.submit([enc.finish(), cb]);
        r.submitted(&i);
        let got = (read(&dev, &q, &t.color), read_px(&dev, &q, &mt, 4));
        compare(&want[f].0, &got.0, &format!("Vulkan with motion, frame {f}"));
        let moving = want[f].1.chunks(4).filter(|p| *p != [0u8; 4]).count();
        if f >= 1 {
            assert!(moving > 100, "frame {f}: too little motion to compare ({moving} texels)");
        }
        let differ = want[f].1.chunks(4).zip(got.1.chunks(4)).filter(|(a, b)| a != b).count();
        assert_eq!(differ, 0, "frame {f}: {differ} motion texels differ from wgpu ({moving} moving)");
        r.end_frame();
        if f == 2 {
            r.prep.replay_end();
        }
    }
    assert_ne!(want[1].1, want[2].1, "the in-between frame's motion should differ");
    assert!(r.prep.stats.skipped.is_empty(), "{:?}", r.prep.stats.skipped);
    drop(r);
}


/// A 64x64 pack-sized stand-in for `checker`: smooth colours, opaque and
/// half alpha, so BC7 keeps it close.
fn pack_colour() -> Vec<u8> {
    let mut t = Vec::new();
    for y in 0..64u32 {
        for x in 0..64u32 {
            let on = (x / 8 + y / 8) % 2 == 0;
            t.extend_from_slice(&if on { [250 - x as u8, 40 + y as u8, 10, 0x80] } else { [20, 200 - y as u8, 90 + x as u8, 0x40] });
        }
    }
    t
}

fn pack_picture(sh: &Shared, r: &mut sor_native_rhi::vk::VkNative) -> Vec<u8> {
    let (dev, q) = (&sh.device, &sh.queue);
    let t = target(dev, q);
    for item in &scene() {
        let mut enc = dev.create_command_encoder(&Default::default());
        pass(&mut enc, &t.cv, &t.dv, false);
        let vt = sor_native_rhi::vk::VkTarget { color: &t.color, color_view: &t.cv, depth: Some((&t.depth, &t.dv)), motion: None, t: rhi_target() };
        let cb = r.encode(&vt, &[item]).expect("recorded");
        let i = q.submit([enc.finish(), cb]);
        r.submitted(&i);
    }
    read(dev, q, &t.color)
}

/// Texture compression (`sor-texcomp`, F1 "Texture compression"): a pack
/// colour's first upload is RGBA8 (the same picture as a plain upload),
/// its BC7 copy is swapped in once the encoder thread has cached it (the
/// picture stays close), the next upload reads the cache, and turning the
/// setting off drops it so it is uploaded again as RGBA8.
#[test]
fn vulkan_pack_textures_compress() {
    let Some(sh) = open_vk() else { return };
    if !sh.ctx.texture_compression_bc {
        eprintln!("device without BC textures: skipped");
        return;
    }
    let dir = std::env::temp_dir().join(format!("sor-texcomp-vk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::env::set_var("SOR_TEXCACHE_DIR", &dir);
    let mk = |sh: &Shared| {
        let mut r = sor_native_rhi::vk::VkNative::new(sh.ctx.clone(), sh.device.clone()).expect("native vk");
        r.upload_mesh(MeshKey { addr: 0x10_0000, generation: 0 }, &model_mesh());
        r.upload_mesh(BIG, &big_mesh());
        r.upload_stage_mesh(MeshKey { addr: 0x20_0000, generation: 0 }, &stage_mesh());
        r
    };
    let mut plain = mk(&sh);
    plain.upload_texture(TEX, 64, 64, &pack_colour());
    let want = pack_picture(&sh, &mut plain);
    drop(plain);

    let mut r = mk(&sh);
    r.upload_pack_texture(TEX, 64, 64, &pack_colour());
    compare(&want, &pack_picture(&sh, &mut r), "first upload (RGBA8 while compressing)");
    // The encoder thread caches it; the next frame swaps it in.
    let t = std::time::Instant::now();
    while sor_texcomp::queued() > 0 {
        assert!(t.elapsed().as_secs() < 60, "never compressed");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    r.end_frame();
    let before = sor_texcomp::STATS.gpu_bytes.load(std::sync::atomic::Ordering::Relaxed);
    assert!(before > 0, "the BC7 copy was uploaded");
    let got = pack_picture(&sh, &mut r);
    // The target is RGBA16F: compare values, not bytes.
    let half = |b: &[u8]| -> f32 {
        let h = u16::from_le_bytes([b[0], b[1]]) as u32;
        let (e, m) = ((h >> 10) & 0x1f, h & 0x3ff);
        let v = if e == 0 { m as f32 / 1024.0 * 2f32.powi(-14) } else { (1.0 + m as f32 / 1024.0) * 2f32.powi(e as i32 - 15) };
        if h & 0x8000 != 0 { -v } else { v }
    };
    let worst = want.chunks(2).zip(got.chunks(2)).map(|(a, b)| (half(a) - half(b)).abs()).fold(0f32, f32::max);
    let differ = want.chunks(8).zip(got.chunks(8)).filter(|(a, b)| a != b).count();
    eprintln!("BC7 vs RGBA8: {differ} pixels differ, worst channel {:.1}/255", worst * 255.0);
    assert!(worst * 255.0 <= 24.0, "compressed picture strays: worst {:.1}/255", worst * 255.0);
    // A fresh renderer (next game start) reads the cache straight away.
    let mut again = mk(&sh);
    again.upload_pack_texture(TEX, 64, 64, &pack_colour());
    // The cache file is read on a thread of its own (hitch-free-loads-v1):
    // RGBA8 at first, the BC7 copy a frame or so later.
    let t = std::time::Instant::now();
    while sor_texcomp::STATS.gpu_bytes.load(std::sync::atomic::Ordering::Relaxed) <= before {
        assert!(t.elapsed().as_secs() < 30, "cache hit never swapped in");
        again.end_frame();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(sor_texcomp::STATS.gpu_bytes.load(std::sync::atomic::Ordering::Relaxed) > before, "cache hit uploads BC7");
    assert_eq!(pack_picture(&sh, &mut again), got, "cache copy = swapped copy");
    // Setting off: dropped, then uploaded as RGBA8 again by the renderer.
    sor_texcomp::set_on(false);
    again.end_frame();
    assert!(!again.has_texture(TEX), "dropped for re-upload");
    again.upload_pack_texture(TEX, 64, 64, &pack_colour());
    compare(&want, &pack_picture(&sh, &mut again), "setting off");
    sor_texcomp::set_on(true);
    for _ in 0..4 {
        r.end_frame();
        again.end_frame();
    }
    let _ = std::fs::remove_dir_all(&dir);
}
