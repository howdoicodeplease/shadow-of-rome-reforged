//! Dynamic lights (`sor_native::rt::game::dynlights`) on the Vulkan
//! backend (validation on): a campfire behind a wall lights the open floor
//! beside the wall and leaves the floor in the wall's shadow alone; off,
//! the composite is the plain ray-traced one. Skipped without a Vulkan
//! device with ray queries (Mesa's lavapipe has them).

use rhi_vk::Options;
use sor_native::items::{
    Blend, Camera, Material, MeshKey, ModelDraw, ModelLights, ModelMesh, ModelProgram, ModelSet, ModelVertex, PartKey, StageDraw, StageLights, StageMesh,
    StageProgram, StageSet, StageVertex, TargetKey, TexRef,
};
use sor_native::lights::{LightKind, PointLight, SceneLights};
use sor_native::rt::game::{GameRt, RtTarget};
use sor_native::rt::gpu::{Format, ImageDesc, ImageUsage, RtGpu};
use sor_native::rt::RtQuality;
use sor_native_rhi::rt_vk::RtVk;

fn gpu() -> Option<RtVk> {
    match RtVk::standalone_with(&Options { validation: true, ..Default::default() }) {
        Ok(g) if g.ray_tracing() => Some(g),
        Ok(_) => {
            eprintln!("skipped: the Vulkan device has no ray queries");
            None
        }
        Err(e) => {
            eprintln!("skipped: no Vulkan device ({e})");
            None
        }
    }
}

/// Renders the test frame with dynamic lights `mode` and returns the
/// picture (RGBA8, 64 x 48) and the game's input picture.
fn frame(gpu: &mut RtVk, mode: u8) -> (Vec<u8>, Vec<u8>) {
    let (w, h) = (64u32, 48u32);
    // Camera at (0, 30, -100) looking down +z, y up (as rt_scene's
    // game_rt_composites_a_stage_frame).
    let f = 55.0f32;
    let b = 10.0 * 16_777_216.0f32;
    let ws = [[f, 0.0, 0.0, 0.0], [0.0, -f, 0.0, 0.0], [2048.0, 2048.0, 0.0, 1.0], [2048.0 * 100.0, 30.0 * f + 2048.0 * 100.0, b, 100.0]];
    let camera = Camera { ws, offset: [2048.0 - 32.0, 2048.0 - 24.0], ..Default::default() };
    let v = |p: [f32; 3], uv: [u16; 2], restart: bool| StageVertex { pos: p, uv, rgbf: [128, 128, 128, if restart { 2 } else { 0 }] };
    // The floor, y = 0.
    let mesh = StageMesh {
        vertices: vec![
            v([-80.0, 0.0, -20.0], [0, 0], true),
            v([80.0, 0.0, -20.0], [4096, 0], true),
            v([-80.0, 0.0, 200.0], [0, 4096], false),
            v([80.0, 0.0, 200.0], [4096, 4096], false),
        ],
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
    // A wall 20 wide, 25 high at z = 30 (a skinned model: it casts).
    let mv = |p: [f32; 3], uv: [u16; 2], restart: bool| ModelVertex { pos: p, mat_a: 0, normal: [0.0, 0.0, -1.0], mat_b: 0, uv, h: if restart { 1 << 11 } else { 0 } };
    let wall = ModelMesh {
        vertices: vec![
            mv([-10.0, 0.0, 30.0], [0, 4096], true),
            mv([10.0, 0.0, 30.0], [4096, 4096], true),
            mv([-10.0, 25.0, 30.0], [0, 0], false),
            mv([10.0, 25.0, 30.0], [4096, 0], false),
        ],
        batches: vec![4],
    };
    let wall_key = MeshKey { addr: 0x2000_0000, generation: 1 };
    let identity = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
    // Only the ambient light (no key light: the fire is the only light).
    let mut lv = [[0.0f32; 4]; 4];
    lv[3][3] = 1.0;
    let mut lc = [[0.0f32; 4]; 4];
    lc[3] = [64.0, 64.0, 64.0, 0.0];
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
    // The campfire, behind the wall and lower than its top: the wall's
    // shadow runs toward the camera.
    let fire = SceneLights {
        points: vec![PointLight { pos: [0.0, 20.0, 60.0], start: 0.0, end: 100.0, color: [1.0, 0.5, 0.12], kind: LightKind::Fire, id: 0x1000 }],
        infinite: Vec::new(),
        area: 0,
        players: Vec::new(),
    };

    let input: Vec<u8> = (0..w * h).flat_map(|_| [40u8, 40, 40, 200]).collect();
    let usage = ImageUsage { sampled: true, storage: false, target: true };
    let color = gpu.create_image(&ImageDesc { label: "game colour", width: w, height: h, layers: 1, format: Format::Rgba8Unorm, usage });
    let depth = gpu.create_image(&ImageDesc { label: "game depth", width: w, height: h, layers: 1, format: Format::Depth32Float, usage });
    gpu.write_image(depth, 0, &vec![0u8; (w * h * 4) as usize]);
    let mut rt = GameRt::new(gpu, Format::Rgba8Unorm);
    rt.set_quality(RtQuality::Shadows);
    rt.set_full(true);
    rt.set_dynamic_lights(mode);
    let texels: Vec<u8> = (0..16).flat_map(|_| [180, 170, 150, 0x80]).collect();
    rt.add_texture(tex, 4, 4, &texels);
    rt.add_stage_mesh(key, &mesh);
    rt.add_model_mesh(wall_key, &wall);
    let target = RtTarget { color, depth, gs_size: [w as f32, h as f32], zpsm: 0x31, rows: 0 };
    for _ in 0..2 {
        gpu.write_image(color, 0, &input);
        rt.add_stage(&set);
        rt.add_models(&models);
        rt.set_scene_lights(&fire, 0.0);
        assert!(rt.render(gpu, &target));
        gpu.flush();
    }
    assert_eq!(rt.dynamic_lights_traced(), (mode > 0) as u32);
    let out = gpu.read_image(color).expect("read-back");
    rt.destroy(gpu);
    gpu.destroy_image(color);
    gpu.destroy_image(depth);
    gpu.flush();
    (out, input)
}

#[test]
fn a_campfire_lights_the_floor_and_the_wall_shadows_it() {
    std::env::set_var("SOR_DYN_TUNE", "lift=0");
    let Some(mut gpu) = gpu() else { return };
    let (off, input) = frame(&mut gpu, 0);
    let (on, _) = frame(&mut gpu, 1);
    let w = 64u32;
    let sum = |img: &[u8], x: u32, y: u32| -> u32 {
        let i = ((y * w + x) * 4) as usize;
        img[i] as u32 + img[i + 1] as u32 + img[i + 2] as u32
    };
    let mean = |img: &[u8], xs: std::ops::Range<u32>, ys: std::ops::Range<u32>| {
        let (mut a, mut n) = (0u32, 0u32);
        for y in ys {
            for x in xs.clone() {
                a += sum(img, x, y);
                n += 1;
            }
        }
        a as f32 / n as f32
    };
    if std::env::var_os("SOR_TEST_DUMP").is_some() {
        for y in 24..48 {
            let row: String = (0..w)
                .map(|x| {
                    let (a, b) = (sum(&on, x, y), sum(&off, x, y));
                    if a > b + 3 { '+' } else if a + 3 < b { '-' } else { '.' }
                })
                .collect();
            eprintln!("{y:2} {row}");
        }
    }
    // The game's alpha stays.
    assert!(on.chunks_exact(4).all(|p| p[3] == 200), "alpha changed");
    // Open floor beside the wall, near the fire (x ~ 40..50, z ~ 0..10):
    // brighter and warmer with the fire on.
    let lit_on = mean(&on, 53..60, 39..42);
    let lit_off = mean(&off, 53..60, 39..42);
    // The floor in the wall's shadow (x ~ -5..5, z ~ -5..5).
    let sh_on = mean(&on, 29..36, 40..43);
    let sh_off = mean(&off, 29..36, 40..43);
    eprintln!("dynamic lights: lit floor {lit_off:.1} -> {lit_on:.1}, shadowed floor {sh_off:.1} -> {sh_on:.1}");
    assert!(lit_on > lit_off * 1.05, "the fire should light the open floor ({lit_off} -> {lit_on})");
    assert!(sh_on <= sh_off + 1.0, "the wall's shadow should get no firelight ({sh_off} -> {sh_on})");
    let i = ((40 * w + 56) * 4) as usize;
    assert!(on[i] as i32 - on[i + 2] as i32 > off[i] as i32 - off[i + 2] as i32, "firelight is warm");
    // Off draws what plain ray tracing draws: compare the unlit sky rows.
    for y in 0..20 {
        for x in 0..w {
            let k = ((y * w + x) * 4) as usize;
            assert_eq!(off[k..k + 4], input[k..k + 4], "empty pixel {x},{y} changed");
        }
    }
    // Full shadows (every pixel traces) against the default fast ones (one
    // pixel in four, the rest from neighbours on the same surface): the
    // same firelight and shadow, a few pixels off at most.
    sor_native::rt::game::dynlights::set_dyn_shadows_full(true);
    let (full, _) = frame(&mut gpu, 1);
    sor_native::rt::game::dynlights::set_dyn_shadows_full(false);
    let diff: Vec<u32> = (0..(w * 48) as usize).map(|p| (0..3).map(|c| (full[p * 4 + c] as i32 - on[p * 4 + c] as i32).unsigned_abs()).max().unwrap()).collect();
    let big = diff.iter().filter(|&&d| d > 8).count();
    let mean_d = diff.iter().sum::<u32>() as f32 / diff.len() as f32;
    eprintln!("dynamic light shadows fast vs full: mean {mean_d:.2}, {big} px over 8");
    assert!(mean(&full, 53..60, 39..42) > lit_off * 1.05, "full: the fire should light the open floor");
    assert!(mean(&full, 29..36, 40..43) <= sh_off + 1.0, "full: the wall's shadow should get no firelight");
    assert!(mean_d < 1.5 && big < (w * 48 / 50) as usize, "fast shadows should match full ones (mean {mean_d}, {big} px)");
    assert_eq!(gpu.validation_errors(), 0, "Vulkan validation errors");
}
