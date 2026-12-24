//! The screen-space tracer (`RtView::render_screen`, `rt_screen.wgsl`):
//! reflections and ambient occlusion found by stepping through the depth
//! buffer, for GPUs without ray tracing and the F1 "Screen-space" choice.
//! Runs on any Vulkan device (software Vulkan included); skipped without one.

use rhi_vk::Options;
use sor_native::pbr::PbrMaterial;
use sor_native::rt::gpu::{Format, Image, ImageDesc, ImageUsage, RtGpu};
use sor_native::rt::reference::{f16_to_f32, shapes, CpuScene, PinholeCamera, Prepass};
use sor_native::rt::*;
use sor_native_rhi::rt_vk::RtVk;

const W: u32 = 96;
const H: u32 = 64;

fn gpu() -> Option<RtVk> {
    match RtVk::standalone_with(&Options { validation: true, ..Default::default() }) {
        Ok(g) => Some(g),
        Err(e) => {
            eprintln!("skipped: no Vulkan device ({e})");
            None
        }
    }
}

fn f32_to_f16(v: f32) -> u16 {
    // Enough for test colours in 0..4.
    let b = v.to_bits();
    let sign = ((b >> 16) & 0x8000) as u16;
    let exp = ((b >> 23) & 0xff) as i32 - 127 + 15;
    if v == 0.0 || exp <= 0 {
        return sign;
    }
    sign | ((exp as u16) << 10) | ((b >> 13) & 0x3ff) as u16
}

fn read(gpu: &mut RtVk, image: Image) -> Vec<[f32; 4]> {
    let data = gpu.read_image(image).expect("standalone read-back");
    let bpp = data.len() / (W * H) as usize;
    data.chunks_exact(bpp)
        .map(|p| {
            if bpp == 4 {
                [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, p[3] as f32 / 255.0]
            } else {
                std::array::from_fn(|c| f16_to_f32(u16::from_le_bytes([p[c * 2], p[c * 2 + 1]])))
            }
        })
        .collect()
}

struct Setup {
    gpu: RtVk,
    cam: PinholeCamera,
    pre: Prepass,
    depth: Image,
    normal: Image,
    color: Image,
}

/// Builds a CPU scene, its prepass and a picture (each material's flat
/// colour), uploaded.
fn setup(meshes: &[((Vec<RtVertex>, Vec<u32>), PbrMaterial, [f32; 3])], cam: PinholeCamera) -> Option<Setup> {
    let mut gpu = gpu()?;
    let mut cpu = CpuScene::default();
    for (i, (m, _, _)) in meshes.iter().enumerate() {
        cpu.add(&m.0, &m.1, &RtInstance::IDENTITY, i as u32, true);
    }
    let pre = cam.prepass(&cpu, &|m| (meshes[m as usize].1.roughness, meshes[m as usize].1.metallic));
    let (depth, normal) = sor_native::rt::reference::upload_prepass(&mut gpu, &pre);
    let texels: Vec<u8> = pre
        .hits
        .iter()
        .flat_map(|h| {
            let c = h.as_ref().map_or([0.0; 3], |h| meshes[h.material as usize].2);
            [c[0], c[1], c[2], 1.0].into_iter().flat_map(|v| f32_to_f16(v).to_le_bytes())
        })
        .collect();
    let color = gpu.create_image(&ImageDesc {
        label: "picture",
        width: W,
        height: H,
        layers: 1,
        format: Format::Rgba16Float,
        usage: ImageUsage { sampled: true, storage: false, target: false },
    });
    gpu.write_image(color, 0, &texels);
    Some(Setup { gpu, cam, pre, depth, normal, color })
}

fn settings(reflections: bool, ao: bool) -> RtSettings {
    RtSettings { reflections, ao, denoise: false, half_res: false, ao_radius: 2.0, max_distance: 200.0, bias: 0.002, ..RtSettings::preset(RtQuality::Off) }
}

fn run(s: &mut Setup, settings: RtSettings, ambient: [f32; 3]) -> RtOutputs {
    let mut view = RtView::new(&mut s.gpu, [W, H], settings);
    view.render_screen(
        &mut s.gpu,
        &RtFrameInput {
            depth: s.depth,
            normal_rough: s.normal,
            motion: None,
            world_from_pixel: s.cam.world_from_pixel(),
            prev_pixel_from_world: s.cam.pixel_from_world(),
            camera_position: s.cam.position,
            depth_clear: 1.0,
            motion_scale: 1.0,
            lights: &[],
            ambient,
            room: None,
            reset_history: true,
        },
        &ScreenTrace { color: s.color, pixel_from_world: s.cam.pixel_from_world() },
    );
    s.gpu.flush();
    let out = view.outputs();
    // The view is dropped with the device; its images go at exit.
    std::mem::forget(view);
    out
}

fn pixel(pre: &Prepass, world: [f32; 3]) -> usize {
    let mut best = (f32::MAX, 0);
    for (i, h) in pre.hits.iter().enumerate() {
        if let Some(h) = h {
            let d = (0..3).map(|k| (h.position[k] - world[k]).powi(2)).sum::<f32>();
            if d < best.0 {
                best = (d, i);
            }
        }
    }
    assert!(best.0 < 0.3, "no pixel near {world:?}");
    best.1
}

fn floor(size: f32) -> (Vec<RtVertex>, Vec<u32>) {
    shapes::quad([[-size, 0.0, size], [size, 0.0, size], [size, 0.0, -size], [-size, 0.0, -size]], [0.0, 1.0, 0.0], 4.0, [255; 4])
}

#[test]
fn screen_reflections_show_what_the_picture_holds() {
    let mirror = PbrMaterial { roughness: 0.02, metallic: 1.0, ..Default::default() };
    let grey = PbrMaterial::default();
    // A green block floating above a mirror floor, seen from the front.
    let cam = PinholeCamera::look_at([0.0, 3.0, 10.0], [0.0, 1.0, 0.0], 50.0, [W, H]);
    let Some(mut s) = setup(&[(floor(12.0), mirror, [0.4, 0.4, 0.4]), (shapes::cuboid([-1.5, 1.0, -1.0], [1.5, 3.0, 1.0], [255; 4]), grey, [0.1, 0.9, 0.2])], cam) else {
        return;
    };
    let ambient = [0.05, 0.05, 0.3];
    let out = run(&mut s, settings(true, false), ambient);
    let refl = read(&mut s.gpu, out.reflection);
    // The floor in front of the block, where the mirror ray climbs into it.
    let under = pixel(&s.pre, [0.0, 0.0, 3.0]);
    let r = refl[under];
    assert!(r[1] > 0.6 && r[0] < 0.3, "the floor reflects the green block: {r:?}");
    assert!(r[3] > 0.0, "with a hit distance: {r:?}");
    // Off to the side the ray leaves the picture: the ambient colour.
    let side = pixel(&s.pre, [3.0, 0.0, 6.0]);
    let a = refl[side];
    assert!((a[2] - 0.3).abs() < 0.02 && a[1] < 0.1, "no hit reads as ambient: {a:?}");
    // Reflections off: nothing traced.
    let out = run(&mut s, settings(false, false), ambient);
    let refl = read(&mut s.gpu, out.reflection);
    assert!(refl[under][3] < 0.0, "reflections off: {:?}", refl[under]);
    assert_eq!(s.gpu.validation_errors(), 0, "Vulkan validation errors");
}

#[test]
fn screen_occlusion_darkens_contact_and_spares_open_ground() {
    let grey = PbrMaterial::default();
    // A block standing on the floor; camera above and in front.
    let cam = PinholeCamera::look_at([0.0, 5.0, 9.0], [0.0, 0.5, 0.0], 50.0, [W, H]);
    let Some(mut s) = setup(&[(floor(12.0), grey, [0.5; 3]), (shapes::cuboid([-2.0, 0.0, -1.0], [2.0, 2.5, 1.0], [255; 4]), grey, [0.5; 3])], cam) else {
        return;
    };
    let mut near = 0.0;
    let mut open = 0.0;
    // Average over frames (the sample pattern moves each frame).
    let frames = 8;
    let mut view = RtView::new(&mut s.gpu, [W, H], settings(false, true));
    let a = pixel(&s.pre, [0.0, 0.0, 1.15]);
    let b = pixel(&s.pre, [5.0, 0.0, 4.0]);
    for _ in 0..frames {
        view.render_screen(
            &mut s.gpu,
            &RtFrameInput {
                depth: s.depth,
                normal_rough: s.normal,
                motion: None,
                world_from_pixel: s.cam.world_from_pixel(),
                prev_pixel_from_world: s.cam.pixel_from_world(),
                camera_position: s.cam.position,
                depth_clear: 1.0,
                motion_scale: 1.0,
                lights: &[],
                ambient: [0.2; 3],
                room: None,
                reset_history: true,
            },
            &ScreenTrace { color: s.color, pixel_from_world: s.cam.pixel_from_world() },
        );
        s.gpu.flush();
        let vis = read(&mut s.gpu, view.outputs().visibility);
        near += vis[a][3] / frames as f32;
        open += vis[b][3] / frames as f32;
        // Shadows need rays: the screen tracer leaves them lit.
        assert_eq!(vis[a][0], 1.0);
    }
    assert!(near < 0.8, "floor at the block's foot is occluded: {near}");
    assert!(open > 0.97, "open floor stays open: {open}");
    eprintln!("screen ao: contact {near:.2}, open {open:.2}");
    view.destroy(&mut s.gpu);
    assert_eq!(s.gpu.validation_errors(), 0, "Vulkan validation errors");
}

/// `GameRt` with the Ray tracing preset Off and both effects set to
/// screen-space: the prepass and screen tracer run, nothing is built for
/// rays, and the composite darkens the floor at a wall's foot. Set to
/// ray-traced on a GPU that traces, the same frame casts rays.
#[test]
fn game_rt_runs_screen_space_effects_with_ray_tracing_off() {
    use sor_native::items::{
        Blend, Camera, Material, MeshKey, ModelDraw, ModelLights, ModelMesh, ModelProgram, ModelSet, ModelVertex, PartKey, StageDraw, StageLights, StageMesh,
        StageProgram, StageSet, StageVertex, TargetKey, TexRef,
    };
    use sor_native::rt::game::{GameRt, RtTarget, EFFECT_OFF, EFFECT_RAYS, EFFECT_SCREEN};

    let Some(mut gpu) = gpu() else { return };
    let (w, h) = (64u32, 48u32);
    let f = 55.0f32;
    let b = 10.0 * 16_777_216.0f32;
    let ws = [[f, 0.0, 0.0, 0.0], [0.0, -f, 0.0, 0.0], [2048.0, 2048.0, 0.0, 1.0], [2048.0 * 100.0, 30.0 * f + 2048.0 * 100.0, b, 100.0]];
    let camera = Camera { ws, offset: [2048.0 - 32.0, 2048.0 - 24.0], ..Default::default() };
    let v = |p: [f32; 3], uv: [u16; 2], restart: bool| StageVertex { pos: p, uv, rgbf: [128, 128, 128, if restart { 2 } else { 0 }] };
    let mesh = StageMesh {
        vertices: vec![v([-60.0, 0.0, -20.0], [0, 0], true), v([60.0, 0.0, -20.0], [4096, 0], true), v([-60.0, 0.0, 200.0], [0, 4096], false), v([60.0, 0.0, 200.0], [4096, 4096], false)],
        groups: vec![4],
    };
    let key = MeshKey { addr: 0x1234_0000, generation: 1 };
    let tex = 0xabcd_u64;
    let material = Material { texture: Some(TexRef::Native(tex)), blend: Blend::Opaque, ..Default::default() };
    let target_key = TargetKey { fbp: 0, fbw: 1, psm: 0, zbuf: Some((0x100, 0x31)) };
    let set = StageSet {
        instance: 1,
        draws: vec![StageDraw {
            part: PartKey { instance: 1, part: 0 },
            mesh: key,
            program: StageProgram::Prelit,
            camera,
            lights: StageLights::default(),
            alpha: 0x80,
            groups: vec![material],
            target: target_key,
            clip: false,
        }],
    };
    // A wall 40 wide, 25 high at z = 30, facing the camera.
    let mv = |p: [f32; 3], uv: [u16; 2], restart: bool| ModelVertex { pos: p, mat_a: 0, normal: [0.0, 0.0, -1.0], mat_b: 0, uv, h: if restart { 1 << 11 } else { 0 } };
    let wall = ModelMesh {
        vertices: vec![mv([-20.0, 0.0, 30.0], [0, 4096], true), mv([20.0, 0.0, 30.0], [4096, 4096], true), mv([-20.0, 25.0, 30.0], [0, 0], false), mv([20.0, 25.0, 30.0], [4096, 0], false)],
        batches: vec![4],
    };
    let wall_key = MeshKey { addr: 0x2000_0000, generation: 1 };
    let identity = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
    let mut lc = [[0.0f32; 4]; 4];
    lc[0] = [128.0, 128.0, 128.0, 0.0];
    lc[3] = [64.0, 64.0, 64.0, 0.0];
    let mut lv = [[0.0f32; 4]; 4];
    (lv[0][1], lv[3][3]) = (1.0, 1.0);
    let models = ModelSet {
        instance: 2,
        draws: vec![ModelDraw {
            part: PartKey { instance: 2, part: 0 },
            mesh: wall_key,
            program: ModelProgram::World,
            joints: vec![identity; 2].into(),
            camera,
            lights: ModelLights { lv, lc },
            alpha: 0x80,
            material,
            target: target_key,
        }],
    };
    let input: Vec<u8> = (0..w * h).flat_map(|_| [120u8, 110, 90, 200]).collect();
    let usage = ImageUsage { sampled: true, storage: false, target: true };
    let color = gpu.create_image(&ImageDesc { label: "game colour", width: w, height: h, layers: 1, format: Format::Rgba8Unorm, usage });
    let depth = gpu.create_image(&ImageDesc { label: "game depth", width: w, height: h, layers: 1, format: Format::Depth32Float, usage });
    gpu.write_image(depth, 0, &vec![0u8; (w * h * 4) as usize]);

    let mut rt = GameRt::new(&mut gpu, Format::Rgba8Unorm);
    assert!(!rt.enabled(), "nothing asked for: off");
    rt.set_effects(EFFECT_SCREEN, EFFECT_SCREEN);
    assert!(rt.enabled() && !rt.uses_rays(), "screen-space effects run without rays");
    let texels: Vec<u8> = (0..16).flat_map(|_| [180, 170, 150, 0x80]).collect();
    rt.add_texture(tex, 4, 4, &texels);
    rt.add_stage_mesh(key, &mesh);
    rt.add_model_mesh(wall_key, &wall);
    let target = RtTarget { color, depth, gs_size: [w as f32, h as f32], zpsm: 0x31, rows: 0 };
    for frame in 0..6 {
        gpu.write_image(color, 0, &input);
        rt.add_stage(&set);
        rt.add_models(&models);
        assert!(rt.render(&mut gpu, &target), "frame {frame} ran nothing");
        gpu.flush();
    }
    assert_eq!(rt.stats.blas_builds, 0, "no acceleration structures for the screen tracer");
    let out = gpu.read_image(color).expect("read-back");
    let lum = |x: u32, y: u32| -> u32 {
        let i = ((y * w + x) * 4) as usize;
        out[i] as u32 + out[i + 1] as u32 + out[i + 2] as u32
    };
    // Find the wall's bottom edge on screen: the floor just below it should
    // be darker than open floor near the bottom of the picture.
    let base = 120 + 110 + 90;
    let darkest = (24..h).flat_map(|y| (16..48).map(move |x| (x, y))).map(|(x, y)| lum(x, y)).min().unwrap();
    assert!(darkest < base - 6, "contact occlusion darkens the floor at the wall: darkest {darkest} vs {base}");
    assert!(out.chunks_exact(4).all(|p| p[3] == 200), "alpha changed");
    eprintln!("screen-space game frame: darkest floor {darkest} of {base}");

    // Ray-traced on a GPU that traces: the same frame builds and casts rays.
    if GameRt::supported(&gpu) {
        rt.set_effects(EFFECT_RAYS, EFFECT_OFF);
        assert!(rt.uses_rays());
        gpu.write_image(color, 0, &input);
        rt.add_stage(&set);
        rt.add_models(&models);
        assert!(rt.render(&mut gpu, &target));
        gpu.flush();
        assert!(rt.stats.instances > 0, "traced frame places instances");
    }
    rt.set_effects(EFFECT_OFF, EFFECT_OFF);
    assert!(!rt.enabled());
    rt.destroy(&mut gpu);
    gpu.destroy_image(color);
    gpu.destroy_image(depth);
    assert_eq!(gpu.validation_errors(), 0, "Vulkan validation errors");
}
