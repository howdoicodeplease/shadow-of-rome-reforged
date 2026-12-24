//! Path-traced lighting (`GameRt::set_path_tracing`, `rt::pt`) on the
//! Vulkan backend (`RtVk`, validation on). Skipped without a Vulkan device
//! with ray queries; Mesa's lavapipe has them.

use rhi_vk::Options;
use sor_native::items::{
    Blend, Camera, Material, MeshKey, ModelDraw, ModelLights, ModelMesh, ModelProgram, ModelSet, ModelVertex, PartKey, StageDraw, StageLights, StageMesh,
    StageProgram, StageSet, StageVertex, TargetKey, TexRef,
};
use sor_native::rt::game::{GameRt, PackMap, RtTarget};
use sor_native::rt::gpu::{uniform, Bind, BufferUsage, Format, Image, ImageDesc, ImageUsage, Res, RtGpu};
use sor_native::rt::reference::f16_to_f32;
use sor_native::rt::{PtSettings, RtQuality};
use sor_native_rhi::rt_vk::RtVk;

fn gpu() -> Option<RtVk> {
    match RtVk::standalone_with(&Options { validation: true, ..Default::default() }) {
        Ok(mut g) if g.ray_tracing() => {
            wait_pt(&mut g);
            Some(g)
        }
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

/// Waits for the path tracer's pipelines (pt-async-v1: until the warm-up
/// worker is done a frame is not path traced, so `render` would say it
/// traced nothing). The async path is what is tested: the worker makes
/// them, the test polls (`pt::ready` itself gives way after 5 s, the old
/// way, logged); 30 s at most.
fn wait_pt(gpu: &mut RtVk) {
    let from = std::time::Instant::now();
    while !sor_native::rt::pt::ready(gpu) {
        assert!(from.elapsed() < std::time::Duration::from_secs(30), "path tracer pipelines not ready after 30 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

const W: u32 = 64;
const H: u32 = 48;
const F: f32 = 55.0;
const TEX: u64 = 0xabcd;
const WHITE: u64 = 0xffff;
const IDENTITY: [[f32; 4]; 4] = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// Camera at (pan, 30, -100) looking down +z, y up; GS pixels around 2048
/// with XYOFFSET taking them to the 64 x 48 frame; GS Z = 10 * 2^24 (Z24).
fn camera(pan: f32) -> Camera {
    let b = 10.0 * 16_777_216.0f32;
    let ws = [[F, 0.0, 0.0, 0.0], [0.0, -F, 0.0, 0.0], [2048.0, 2048.0, 0.0, 1.0], [2048.0 * 100.0 - F * pan, 30.0 * F + 2048.0 * 100.0, b, 100.0]];
    Camera { ws, offset: [2048.0 - 32.0, 2048.0 - 24.0], ..Default::default() }
}

fn target_key() -> TargetKey {
    TargetKey { fbp: 0, fbw: 1, psm: 0, zbuf: Some((0x100, 0x31)) }
}

fn material(tex: u64) -> Material {
    Material { texture: Some(TexRef::Native(tex)), blend: Blend::Opaque, ..Default::default() }
}

fn sv(p: [f32; 3], uv: [u16; 2], restart: bool) -> StageVertex {
    StageVertex { pos: p, uv, rgbf: [128, 128, 128, if restart { 2 } else { 0 }] }
}

/// A floor quad (y = 0) as a two-triangle strip.
fn quad(x0: f32, x1: f32, z0: f32, z1: f32, y: f32) -> Vec<StageVertex> {
    vec![sv([x0, y, z0], [0, 0], true), sv([x1, y, z0], [4096, 0], true), sv([x0, y, z1], [0, 4096], false), sv([x1, y, z1], [4096, 4096], false)]
}

fn stage_draw(part: u32, mesh: MeshKey, groups: usize, cam: Camera, program: StageProgram, lights: StageLights, tex: u64) -> StageDraw {
    StageDraw {
        part: PartKey { instance: 1, part },
        mesh,
        program,
        camera: cam,
        lights,
        alpha: 0x80,
        groups: vec![material(tex); groups],
        target: target_key(),
        clip: false,
    }
}

/// The game's lights for a model: one directional key light toward
/// `to_light` with colour `key` (PS2 scale, 128 = 1.0), ambient `amb`.
fn model_lights(to_light: [f32; 3], key: f32, amb: f32) -> ModelLights {
    let mut lv = [[0.0f32; 4]; 4];
    (lv[0][0], lv[1][0], lv[2][0], lv[3][3]) = (to_light[0], to_light[1], to_light[2], 1.0);
    let mut lc = [[0.0f32; 4]; 4];
    lc[0] = [key, key, key, 0.0];
    lc[3] = [amb, amb, amb, 0.0];
    ModelLights { lv, lc }
}

fn mv(p: [f32; 3], n: [f32; 3], uv: [u16; 2], restart: bool) -> ModelVertex {
    ModelVertex { pos: p, mat_a: 0, normal: n, mat_b: 0, uv, h: if restart { 1 << 11 } else { 0 } }
}

/// A wall model (already in world space, two joints: casts shadows).
fn wall(x0: f32, x1: f32, y1: f32, z: f32) -> ModelMesh {
    let n = [0.0, 0.0, -1.0];
    ModelMesh {
        vertices: vec![mv([x0, 0.0, z], n, [0, 4096], true), mv([x1, 0.0, z], n, [4096, 4096], true), mv([x0, y1, z], n, [0, 0], false), mv([x1, y1, z], n, [4096, 0], false)],
        batches: vec![4],
    }
}

fn model_set(mesh: MeshKey, cam: Camera, lights: ModelLights, tex: u64) -> ModelSet {
    ModelSet {
        instance: 2,
        draws: vec![ModelDraw {
            part: PartKey { instance: 2, part: 0 },
            mesh,
            program: ModelProgram::World,
            joints: vec![IDENTITY; 2].into(),
            camera: cam,
            lights,
            alpha: 0x80,
            material: material(tex),
            target: target_key(),
        }],
    }
}

/// The game's frame: colour and depth targets (depth cleared to 0, far).
struct Frame {
    color: Image,
    depth: Image,
    input: Vec<u8>,
}

impl Frame {
    fn new(gpu: &mut RtVk) -> Self {
        let input: Vec<u8> = (0..W * H).flat_map(|i| [120 + (i % 7) as u8, 110, 90, 200]).collect();
        let usage = ImageUsage { sampled: true, storage: false, target: true };
        let color = gpu.create_image(&ImageDesc { label: "game colour", width: W, height: H, layers: 1, format: Format::Rgba8Unorm, usage });
        let depth = gpu.create_image(&ImageDesc { label: "game depth", width: W, height: H, layers: 1, format: Format::Depth32Float, usage });
        gpu.write_image(depth, 0, &vec![0u8; (W * H * 4) as usize]);
        Frame { color, depth, input }
    }

    fn target(&self) -> RtTarget {
        RtTarget { color: self.color, depth: self.depth, gs_size: [W as f32, H as f32], zpsm: 0x31, rows: 0 }
    }

    fn reset(&self, gpu: &mut RtVk) {
        gpu.write_image(self.color, 0, &self.input);
    }

    fn destroy(&self, gpu: &mut RtVk) {
        gpu.destroy_image(self.color);
        gpu.destroy_image(self.depth);
    }
}

fn rgba16(gpu: &mut RtVk, image: Image) -> Vec<[f32; 4]> {
    let b = gpu.read_image(image).expect("read-back");
    b.chunks_exact(8).map(|c| std::array::from_fn(|k| f16_to_f32(u16::from_le_bytes([c[2 * k], c[2 * k + 1]])))).collect()
}

fn rgba8(gpu: &mut RtVk, image: Image) -> Vec<[f32; 4]> {
    gpu.read_image(image).expect("read-back").chunks_exact(4).map(|c| std::array::from_fn(|k| c[k] as f32 / 255.0)).collect()
}

/// The synthetic arena of `rt_scene.rs`'s `game_rt_composites_a_stage_frame`:
/// a floor and an overhang (one stage part), and a wall model lit from
/// behind and above by the model's key light. The stage part is lit
/// (stage[2]) with one point light over the open floor on the left.
struct Arena {
    stage: StageSet,
    models: ModelSet,
    stage_key: MeshKey,
    stage_mesh: StageMesh,
    wall_key: MeshKey,
    wall: ModelMesh,
}

fn arena() -> Arena {
    let cam = camera(0.0);
    let mut verts = quad(-60.0, 60.0, -20.0, 200.0, 0.0);
    verts.extend(quad(25.0, 50.0, 40.0, 80.0, 15.0));
    let stage_mesh = StageMesh { vertices: verts, groups: vec![4, 4] };
    let stage_key = MeshKey { addr: 0x1234_0000, generation: 1 };
    // One point light: lv columns x, y, z, k^2; lc rows colours.
    let mut lights = StageLights::default();
    (lights.lv[0][0], lights.lv[1][0], lights.lv[2][0], lights.lv[3][0]) = (-35.0, 12.0, 30.0, 1.0 / (60.0 * 60.0));
    lights.lc[0] = [0.8, 0.6, 0.3, 0.0];
    let stage = StageSet { instance: 1, draws: vec![stage_draw(0, stage_key, 2, cam, StageProgram::Lit, lights, TEX)] };
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let wall_key = MeshKey { addr: 0x2000_0000, generation: 1 };
    let models = model_set(wall_key, cam, model_lights([0.0, s, s], 128.0, 64.0), TEX);
    Arena { stage, models, stage_key, stage_mesh, wall_key, wall: wall(-10.0, 10.0, 25.0, 30.0) }
}

fn new_rt(gpu: &mut RtVk, a: &Arena) -> GameRt {
    let mut rt = GameRt::new(gpu, Format::Rgba8Unorm);
    let texels: Vec<u8> = (0..16).flat_map(|_| [180, 170, 150, 0x80]).collect();
    rt.add_texture(TEX, 4, 4, &texels);
    rt.add_stage_mesh(a.stage_key, &a.stage_mesh);
    rt.add_model_mesh(a.wall_key, &a.wall);
    rt
}

fn run(gpu: &mut RtVk, rt: &mut GameRt, a: &Arena, f: &Frame, frames: u32) {
    for frame in 0..frames {
        f.reset(gpu);
        rt.add_stage(&a.stage);
        rt.add_models(&a.models);
        assert!(rt.render(gpu, &f.target()), "frame {frame} traced nothing");
        gpu.flush();
    }
}

fn sum(p: &[u8]) -> u32 {
    p[0] as u32 + p[1] as u32 + p[2] as u32
}

/// (a) Path tracing changes the geometry, leaves empty pixels and alpha
/// exactly as the game drew them, and the wall's shadow and the floor
/// under the overhang are darker than the open floor.
#[test]
fn path_tracing_lights_a_stage_frame() {
    let Some(mut gpu) = gpu() else { return };
    let a = arena();
    let f = Frame::new(&mut gpu);
    let mut rt = new_rt(&mut gpu, &a);
    rt.set_path_tracing(true);
    assert!(rt.enabled() && rt.path_tracing());
    run(&mut gpu, &mut rt, &a, &f, 24);
    let st = rt.stats;
    // The key light and the stage's point light.
    assert_eq!((st.stage_draws, st.model_draws, st.lights), (1, 1, 2));

    let out = gpu.read_image(f.color).expect("read-back");
    let px = |x: u32, y: u32| &out[((y * W + x) * 4) as usize..((y * W + x) * 4 + 4) as usize];
    let inp = |x: u32, y: u32| &f.input[((y * W + x) * 4) as usize..((y * W + x) * 4 + 4) as usize];
    for y in 0..23 {
        for x in 0..W {
            assert_eq!(px(x, y), inp(x, y), "empty pixel {x},{y} changed");
        }
    }
    assert!(out.chunks_exact(4).all(|p| p[3] == 200), "alpha changed");
    // Geometry pixels: where the prepass drew (diffuse albedo alpha).
    let drawn = rgba16(&mut gpu, rt.pt_view_outputs().unwrap().diffuse_albedo);
    let geo: Vec<(u32, u32)> = (0..H).flat_map(|y| (0..W).map(move |x| (x, y))).filter(|&(x, y)| drawn[(y * W + x) as usize][3] > 0.0).collect();
    let changed = geo.iter().filter(|&&(x, y)| px(x, y) != inp(x, y)).count();
    let total = geo.len();
    for y in 0..H {
        for x in 0..W {
            if drawn[(y * W + x) as usize][3] == 0.0 {
                assert_eq!(px(x, y), inp(x, y), "empty pixel {x},{y} changed");
            }
        }
    }
    if std::env::var_os("SOR_TEST_DUMP").is_some() {
        let v = rt.pt_view_outputs().unwrap();
        let di = rgba16(&mut gpu, v.diffuse_illumination);
        let sp = rgba16(&mut gpu, v.specular_illumination);
        let co = rgba16(&mut gpu, v.color);
        let fi = rgba16(&mut gpu, v.final_color);
        for (x, y) in [(32u32, 37u32), (40, 37), (45, 34), (20, 42), (32, 33)] {
            let i = (y * W + x) as usize;
            eprintln!("{x},{y}: diffuse {:?} specular {:?} noisy {:?} final {:?}", di[i], sp[i], co[i], fi[i]);
        }
    }

    if std::env::var_os("SOR_TEST_DUMP").is_some() {
        for y in 20..H {
            let row: String = (0..W).map(|x| char::from(b"0123456789"[(sum(px(x, y)) * 10 / 766) as usize])).collect();
            eprintln!("{y:2} {row}");
        }
    }
    let mean = |xs: std::ops::Range<u32>, ys: std::ops::Range<u32>| {
        let (mut s, mut n) = (0u32, 0u32);
        for y in ys {
            for x in xs.clone() {
                s += sum(px(x, y));
                n += 1;
            }
        }
        s as f32 / n as f32
    };
    // The wall's shadow (the floor at z 14..28 in front of the wall:
    // columns 29..35, rows 36..38), the floor under the overhang
    // (43..48, 32..35), and open floor beside the shadow on the right
    // (38..42, rows 36..38: away from the point light and the overhang's
    // shadow).
    let shadow = mean(29..36, 36..39);
    let under = mean(43..49, 32..36);
    let open = mean(38..43, 36..39);
    eprintln!("path tracing: {changed}/{total} geometry pixels changed; shadow {shadow:.0}, under the overhang {under:.0}, open floor {open:.0}; {st:?}");
    assert!(changed * 10 >= total * 9, "path tracing changed only {changed} of {total} pixels");
    assert!(shadow < open * 0.8, "the wall's shadow ({shadow}) should be darker than the open floor ({open})");
    assert!(under < open * 0.92, "under the overhang ({under}) should be darker than the open floor ({open})");

    // The outputs for Ray Reconstruction exist and have their formats'
    // sizes; the noisy colour is finite.
    let o = rt.pt_outputs().expect("outputs");
    assert_eq!(o.size, [W, H]);
    for img in [o.color, o.normal_roughness] {
        assert!(rgba16(&mut gpu, img).iter().all(|p| p.iter().all(|c| c.is_finite())));
    }
    assert_eq!(gpu.read_image(o.motion).unwrap().len(), (W * H * 4) as usize);
    assert_eq!(gpu.read_image(o.linear_depth).unwrap().len(), (W * H * 4) as usize);

    rt.destroy(&mut gpu);
    f.destroy(&mut gpu);
    gpu.flush();
    assert_eq!(gpu.validation_errors(), 0, "Vulkan validation errors");
}

/// (b) With path tracing off the hybrid path's output is byte for byte
/// what it is in a `GameRt` that never path traced, also after path
/// tracing was on and off again.
#[test]
fn path_tracing_off_leaves_the_hybrid_path_alone() {
    let Some(mut gpu) = gpu() else { return };
    let a = arena();
    let f = Frame::new(&mut gpu);

    let mut hybrid = new_rt(&mut gpu, &a);
    hybrid.set_quality(RtQuality::High);
    run(&mut gpu, &mut hybrid, &a, &f, 4);
    let want = gpu.read_image(f.color).unwrap();
    hybrid.destroy(&mut gpu);

    let mut rt = new_rt(&mut gpu, &a);
    rt.set_quality(RtQuality::High);
    run(&mut gpu, &mut rt, &a, &f, 1);
    rt.set_path_tracing(true);
    run(&mut gpu, &mut rt, &a, &f, 3);
    let pt = gpu.read_image(f.color).unwrap();
    rt.set_path_tracing(false);
    run(&mut gpu, &mut rt, &a, &f, 4);
    let got = gpu.read_image(f.color).unwrap();
    assert_ne!(pt, want, "path tracing should change the picture");
    let diff = got.iter().zip(&want).filter(|(a, b)| a != b).count();
    assert_eq!(diff, 0, "hybrid output changed in {diff} bytes after path tracing was on");
    // A hash to compare against builds before path tracing existed.
    let h = want.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    eprintln!("hybrid output hash {h:016x}");

    rt.destroy(&mut gpu);
    f.destroy(&mut gpu);
    gpu.flush();
    assert_eq!(gpu.validation_errors(), 0, "Vulkan validation errors");
}

/// (c) Energy: a white Lambertian floor under one directional light of
/// colour c (display-referred; linear L = c^2.2), no occluders, no sky and
/// no fill: the converged HDR radiance is albedo * L * cos.
#[test]
fn path_tracing_conserves_energy() {
    let Some(mut gpu) = gpu() else { return };
    let f = Frame::new(&mut gpu);
    let cam = camera(0.0);
    let key = MeshKey { addr: 0x3000_0000, generation: 1 };
    let mesh = StageMesh { vertices: quad(-400.0, 400.0, -20.0, 600.0, 0.0), groups: vec![4] };
    let stage = StageSet { instance: 1, draws: vec![stage_draw(0, key, 1, cam, StageProgram::Prelit, StageLights::default(), WHITE)] };
    // The model only carries the light: far behind the camera, below the
    // floor, out of every ray's way.
    let probe_key = MeshKey { addr: 0x3100_0000, generation: 1 };
    let probe = ModelMesh {
        vertices: vec![
            mv([0.0, -500.0, -900.0], [0.0, 1.0, 0.0], [0, 0], true),
            mv([1.0, -500.0, -900.0], [0.0, 1.0, 0.0], [0, 0], true),
            mv([0.0, -500.0, -901.0], [0.0, 1.0, 0.0], [0, 0], false),
        ],
        batches: vec![3],
    };
    // Light 60 degrees above the horizon toward +z: cos = sin 60.
    let (sn, cs) = (60f32.to_radians().sin(), 60f32.to_radians().cos());
    let c = 0.75f32;
    let models = model_set(probe_key, cam, model_lights([0.0, sn, cs], c * 128.0, 0.0), WHITE);

    let mut rt = GameRt::new(&mut gpu, Format::Rgba8Unorm);
    let white: Vec<u8> = (0..16).flat_map(|_| [255, 255, 255, 0x80]).collect();
    rt.add_texture(WHITE, 4, 4, &white);
    // Fully rough: Lambertian but for the 4% specular lobe.
    let rough = vec![255u32; 8 * 8];
    rt.add_texture_maps(WHITE, &[PackMap { kind: "roughness", width: 8, height: 8, texels: &rough }]);
    rt.add_stage_mesh(key, &mesh);
    rt.add_model_mesh(probe_key, &probe);
    rt.set_path_tracing(true);
    rt.pt_settings = PtSettings { fill: 0.0, sky_color: Some([0.0; 3]), ..PtSettings::default() };
    for _ in 0..16 {
        f.reset(&mut gpu);
        rt.add_stage(&stage);
        rt.add_models(&models);
        assert!(rt.render(&mut gpu, &f.target()));
        gpu.flush();
    }
    let o = rt.pt_view_outputs().unwrap();
    let illum = rgba16(&mut gpu, o.diffuse_illumination);
    let fin = rgba16(&mut gpu, o.final_color);
    let alb = rgba16(&mut gpu, o.diffuse_albedo);
    let l = c.powf(2.2);
    let want = l * sn;
    let (mut n, mut worst_i, mut worst_f) = (0, 0.0f32, 0.0f32);
    for y in 26..H {
        for x in 0..W {
            let i = (y * W + x) as usize;
            if alb[i][3] == 0.0 {
                continue;
            }
            n += 1;
            assert!((alb[i][0] - 1.0).abs() < 0.01, "albedo {:?}", alb[i]);
            worst_i = worst_i.max((illum[i][0] / want - 1.0).abs());
            worst_f = worst_f.max((fin[i][0] / want - 1.0).abs());
        }
    }
    eprintln!("energy: {n} floor pixels, L cos = {want:.4}, worst diffuse illumination error {:.2}%, worst final colour error {:.2}%", worst_i * 100.0, worst_f * 100.0);
    assert!(n > 500);
    assert!(worst_i < 0.01, "diffuse illumination off by {:.2}%", worst_i * 100.0);
    assert!(worst_f < 0.04, "final colour off by {:.2}%", worst_f * 100.0);

    rt.destroy(&mut gpu);
    f.destroy(&mut gpu);
    gpu.flush();
    assert_eq!(gpu.validation_errors(), 0, "Vulkan validation errors");
}

/// Wet ground (`set_wetness`): the floor (up-facing level) gets smoother
/// and darker in the prepass, the wall model stays as it was.
#[test]
fn wet_ground_is_smoother_and_darker() {
    let Some(mut gpu) = gpu() else { return };
    let a = arena();
    let f = Frame::new(&mut gpu);
    let mut rt = new_rt(&mut gpu, &a);
    rt.set_path_tracing(true);
    let shot = |rt: &mut GameRt, gpu: &mut RtVk, wet: u8| {
        rt.set_wetness(wet);
        run(gpu, rt, &a, &f, 1);
        let o = rt.pt_view_outputs().unwrap();
        (rgba16(gpu, o.normal_roughness), rgba16(gpu, o.diffuse_albedo))
    };
    let (dry_n, dry_a) = shot(&mut rt, &mut gpu, 0);
    let (wet_n, wet_a) = shot(&mut rt, &mut gpu, 1);
    let (mut floor, mut wall) = (0, 0);
    for i in 0..(W * H) as usize {
        if dry_a[i][3] == 0.0 {
            continue;
        }
        let up = dry_n[i][1];
        if up > 0.95 {
            // Damp: wetness 0.8 everywhere on flat ground.
            floor += 1;
            let want = dry_n[i][3] + (0.05 - dry_n[i][3]) * 0.8;
            assert!((wet_n[i][3] - want).abs() < 0.02, "floor roughness {} -> {}, want {want}", dry_n[i][3], wet_n[i][3]);
            let k = wet_a[i][0] / dry_a[i][0].max(1e-3);
            assert!((k - 0.64).abs() < 0.05, "floor albedo x{k}, want x0.64");
        } else if up.abs() < 0.1 {
            wall += 1;
            assert_eq!(wet_n[i][3], dry_n[i][3], "wall roughness changed");
            assert_eq!(wet_a[i], dry_a[i], "wall albedo changed");
        }
    }
    eprintln!("wet ground: {floor} floor pixels changed, {wall} wall pixels kept");
    assert!(floor > 200 && wall > 50, "floor {floor}, wall {wall}");

    rt.destroy(&mut gpu);
    f.destroy(&mut gpu);
    gpu.flush();
    assert_eq!(gpu.validation_errors(), 0, "Vulkan validation errors");
}

/// A floor of `n` x `n` tiles, each its own lit stage part with four point
/// lights over it.
fn tiled_floor(n: u32, cam: Camera) -> (Vec<(MeshKey, StageMesh)>, StageSet) {
    let mut meshes = Vec::new();
    let mut draws = Vec::new();
    let (x0, x1, z0, z1) = (-120.0f32, 120.0f32, -20.0f32, 220.0f32);
    let (dx, dz) = ((x1 - x0) / n as f32, (z1 - z0) / n as f32);
    for j in 0..n {
        for i in 0..n {
            let key = MeshKey { addr: 0x4000_0000 + (j * n + i) * 0x100, generation: 1 };
            let (ax, az) = (x0 + i as f32 * dx, z0 + j as f32 * dz);
            meshes.push((key, StageMesh { vertices: quad(ax, ax + dx, az, az + dz, 0.0), groups: vec![4] }));
            let mut lights = StageLights::default();
            for k in 0..4 {
                let (u, v) = ((k % 2) as f32 * 0.5 + 0.25, (k / 2) as f32 * 0.5 + 0.25);
                (lights.lv[0][k], lights.lv[1][k], lights.lv[2][k], lights.lv[3][k]) = (ax + u * dx, 6.0 + k as f32, az + v * dz, 1.0 / (40.0 * 40.0));
                let hue = ((j * n + i) * 4 + k as u32) as f32 * 0.37;
                lights.lc[k] = [0.5 + 0.3 * hue.sin(), 0.5 + 0.3 * (hue + 2.0).sin(), 0.5 + 0.3 * (hue + 4.0).sin(), 0.0];
            }
            draws.push(stage_draw(j * n + i, key, 1, cam, StageProgram::Lit, lights, TEX));
        }
    }
    (meshes, StageSet { instance: 1, draws })
}

/// (d) Many lights: with 64 point lights the picture converges (the
/// frame-to-frame change of the final colour falls), and the frame time
/// grows much less than the light count (logged).
#[test]
fn reservoirs_converge_with_many_lights() {
    let Some(mut gpu) = gpu() else { return };
    let f = Frame::new(&mut gpu);
    let cam = camera(0.0);
    let texels: Vec<u8> = (0..16).flat_map(|_| [180, 170, 150, 0x80]).collect();
    let mut times = Vec::new();
    for n in [1u32, 4] {
        let (meshes, stage) = tiled_floor(n, cam);
        let mut rt = GameRt::new(&mut gpu, Format::Rgba8Unorm);
        rt.add_texture(TEX, 4, 4, &texels);
        for (k, m) in &meshes {
            rt.add_stage_mesh(*k, m);
        }
        rt.set_path_tracing(true);
        rt.pt_settings.fill = 0.0;
        let mut prev: Option<Vec<[f32; 4]>> = None;
        let mut change = Vec::new();
        let frames = 24;
        let mut ms = 0.0;
        for frame in 0..frames {
            f.reset(&mut gpu);
            rt.add_stage(&stage);
            let t = std::time::Instant::now();
            assert!(rt.render(&mut gpu, &f.target()));
            gpu.flush();
            if frame >= 4 {
                ms += t.elapsed().as_secs_f64() * 1000.0;
            }
            let cur = rgba16(&mut gpu, rt.pt_view_outputs().unwrap().final_color);
            if let Some(p) = &prev {
                let d: f32 = cur.iter().zip(p).map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).abs()).sum::<f32>()).sum::<f32>() / cur.len() as f32;
                change.push(d);
            }
            prev = Some(cur);
        }
        let lights = rt.stats.lights;
        assert_eq!(lights, n * n * 4);
        let early = change[..3].iter().sum::<f32>() / 3.0;
        let late = change[change.len() - 3..].iter().sum::<f32>() / 3.0;
        let per = ms / (frames - 4) as f64;
        eprintln!("{lights} lights: frame-to-frame change {early:.4} -> {late:.4}, {per:.1} ms per frame (lavapipe, includes read-back)");
        times.push((lights, per));
        // Four lights are weighed exactly every frame (no more than the
        // candidate count): nothing to converge but the shadow rays.
        assert!(late < early * 0.6 || late < 1e-3, "{lights} lights: no convergence ({early} -> {late})");
        assert!(late.is_finite());
        rt.destroy(&mut gpu);
    }
    eprintln!("frame time x{:.2} for x{} lights", times[1].1 / times[0].1, times[1].0 / times[0].0);
    f.destroy(&mut gpu);
    gpu.flush();
    assert_eq!(gpu.validation_errors(), 0, "Vulkan validation errors");
}

/// (e) Motion vectors of a camera pan: the camera moves `pan` world units
/// along x; a floor point at view depth w moves by -F * pan / w pixels
/// (current minus previous), exactly, and not at all vertically.
#[test]
fn motion_vectors_follow_a_camera_pan() {
    let Some(mut gpu) = gpu() else { return };
    let f = Frame::new(&mut gpu);
    let key = MeshKey { addr: 0x5000_0000, generation: 1 };
    let mesh = StageMesh { vertices: quad(-2000.0, 2000.0, -20.0, 4000.0, 0.0), groups: vec![4] };
    let mut rt = GameRt::new(&mut gpu, Format::Rgba8Unorm);
    let texels: Vec<u8> = (0..16).flat_map(|_| [180, 170, 150, 0x80]).collect();
    rt.add_texture(TEX, 4, 4, &texels);
    rt.add_stage_mesh(key, &mesh);
    rt.set_path_tracing(true);
    let pan = 3.0f32;
    for p in [0.0, pan] {
        let stage = StageSet { instance: 1, draws: vec![stage_draw(0, key, 1, camera(p), StageProgram::Prelit, StageLights::default(), TEX)] };
        f.reset(&mut gpu);
        rt.add_stage(&stage);
        assert!(rt.render(&mut gpu, &f.target()));
        gpu.flush();
    }
    let o = rt.pt_outputs().unwrap();
    let mb = gpu.read_image(o.motion).unwrap();
    let lin = gpu.read_image(o.linear_depth).unwrap();
    let (mut n, mut worst) = (0, 0.0f32);
    // Rows 25..44: the floor's near edge (z = -20, w = 80) is at row 44.6.
    for y in 25..45 {
        for x in 0..W {
            let i = (y * W + x) as usize;
            let ld = f32::from_le_bytes([lin[i * 4], lin[i * 4 + 1], lin[i * 4 + 2], lin[i * 4 + 3]]);
            if ld <= 0.0 {
                continue;
            }
            let m = [f16_to_f32(u16::from_le_bytes([mb[i * 4], mb[i * 4 + 1]])), f16_to_f32(u16::from_le_bytes([mb[i * 4 + 2], mb[i * 4 + 3]]))];
            // The picture is drawn half a pixel over (`set_pixel_shift`), so
            // this pixel's centre shows the floor at row y: w = 30 F / (y - 24).
            let w = 30.0 * F / (y as f32 - 24.0);
            assert!((ld / w - 1.0).abs() < 1e-3, "linear depth {ld} at {x},{y}, want {w}");
            let want = -F * pan / w;
            worst = worst.max((m[0] - want).abs()).max(m[1].abs());
            n += 1;
        }
    }
    eprintln!("motion vectors: {n} pixels, worst error {worst:.4} px");
    assert!(n as u32 > 20 * W * 9 / 10, "{n} floor pixels");
    assert!(worst < 0.01, "motion vectors off by {worst} px");

    rt.destroy(&mut gpu);
    f.destroy(&mut gpu);
    gpu.flush();
    assert_eq!(gpu.validation_errors(), 0, "Vulkan validation errors");
}

/// The scene's sub-pixel jitter (TAA/DLSS) moves the traced picture but
/// not the motion vectors: a pan with a different jitter on each frame has
/// the same motion as without, and Ray Reconstruction is told the jitter.
#[test]
fn jitter_stays_out_of_the_motion_vectors() {
    let Some(mut gpu) = gpu() else { return };
    let f = Frame::new(&mut gpu);
    let key = MeshKey { addr: 0x5000_0000, generation: 1 };
    let mesh = StageMesh { vertices: quad(-2000.0, 2000.0, -20.0, 4000.0, 0.0), groups: vec![4] };
    let mut rt = GameRt::new(&mut gpu, Format::Rgba8Unorm);
    let texels: Vec<u8> = (0..16).flat_map(|_| [180, 170, 150, 0x80]).collect();
    rt.add_texture(TEX, 4, 4, &texels);
    rt.add_stage_mesh(key, &mesh);
    rt.set_path_tracing(true);
    let pan = 3.0f32;
    for (p, j) in [(0.0, [0.25, -0.125]), (pan, [-0.375, 0.3125])] {
        let stage = StageSet { instance: 1, draws: vec![stage_draw(0, key, 1, camera(p), StageProgram::Prelit, StageLights::default(), TEX)] };
        f.reset(&mut gpu);
        rt.set_jitter(j);
        rt.add_stage(&stage);
        assert!(rt.render(&mut gpu, &f.target()));
        gpu.flush();
    }
    assert_eq!(rt.pt_camera().unwrap().jitter, [-0.375, 0.3125]);
    let o = rt.pt_outputs().unwrap();
    let mb = gpu.read_image(o.motion).unwrap();
    let lin = gpu.read_image(o.linear_depth).unwrap();
    let (mut n, mut worst) = (0, 0.0f32);
    for y in 26..44 {
        for x in 0..W {
            let i = (y * W + x) as usize;
            let ld = f32::from_le_bytes([lin[i * 4], lin[i * 4 + 1], lin[i * 4 + 2], lin[i * 4 + 3]]);
            if ld <= 0.0 {
                continue;
            }
            let m = [f16_to_f32(u16::from_le_bytes([mb[i * 4], mb[i * 4 + 1]])), f16_to_f32(u16::from_le_bytes([mb[i * 4 + 2], mb[i * 4 + 3]]))];
            // Traced at the jittered spot: the floor there is at row
            // y - jy (half a pixel over, as above).
            let w = 30.0 * F / (y as f32 - 0.3125 - 24.0);
            assert!((ld / w - 1.0).abs() < 1e-3, "linear depth {ld} at {x},{y}, want {w} (jittered)");
            let want = -F * pan / w;
            worst = worst.max((m[0] - want).abs()).max(m[1].abs());
            n += 1;
        }
    }
    eprintln!("jittered motion vectors: {n} pixels, worst error {worst:.4} px");
    assert!(n as u32 > 18 * W * 9 / 10, "{n} floor pixels");
    assert!(worst < 0.01, "motion vectors off by {worst} px (jitter leaked in)");
    rt.destroy(&mut gpu);
    f.destroy(&mut gpu);
    gpu.flush();
    assert_eq!(gpu.validation_errors(), 0, "Vulkan validation errors");
}

/// (e, models) A skinned model that moves: the wall of the arena slides
/// `dx` along x between frames under a still camera; its pixels (view
/// depth 130) move F * dx / 130 pixels, the floor's not at all.
#[test]
fn motion_vectors_follow_a_moving_model() {
    let Some(mut gpu) = gpu() else { return };
    let a = arena();
    let f = Frame::new(&mut gpu);
    let mut rt = new_rt(&mut gpu, &a);
    rt.set_path_tracing(true);
    let dx = 2.0f32;
    for k in 0..3 {
        let mut models = a.models.clone();
        let mut m = IDENTITY;
        m[3][0] = dx * k as f32;
        // Base: skinned on joint 0 (World ignores the joints).
        models.draws[0].program = ModelProgram::Base;
        models.draws[0].joints = vec![m; 2].into();
        f.reset(&mut gpu);
        rt.add_stage(&a.stage);
        rt.add_models(&models);
        assert!(rt.render(&mut gpu, &f.target()));
        gpu.flush();
    }
    let o = rt.pt_outputs().unwrap();
    let mb = gpu.read_image(o.motion).unwrap();
    let lin = gpu.read_image(o.linear_depth).unwrap();
    let want = F * dx / 130.0;
    let (mut wall_px, mut floor_px, mut worst) = (0, 0, 0.0f32);
    for i in 0..(W * H) as usize {
        let ld = f32::from_le_bytes([lin[i * 4], lin[i * 4 + 1], lin[i * 4 + 2], lin[i * 4 + 3]]);
        if ld <= 0.0 {
            continue;
        }
        let m = [f16_to_f32(u16::from_le_bytes([mb[i * 4], mb[i * 4 + 1]])), f16_to_f32(u16::from_le_bytes([mb[i * 4 + 2], mb[i * 4 + 3]]))];
        if (ld - 130.0).abs() < 0.5 {
            if std::env::var_os("SOR_TEST_DUMP").is_some() {
                eprintln!("wall pixel {},{}: {m:?}", i as u32 % W, i as u32 / W);
            }
            wall_px += 1;
            worst = worst.max((m[0] - want).abs()).max(m[1].abs());
        } else if m[0].abs() < 1e-3 && m[1].abs() < 1e-3 {
            floor_px += 1;
        }
    }
    eprintln!("moving model: {wall_px} wall pixels, worst error {worst:.4} px (want {want:.3}); {floor_px} still pixels");
    assert!(wall_px > 30, "{wall_px} wall pixels");
    assert!(worst < 0.01, "model motion vectors off by {worst} px");
    assert!(floor_px > 300);

    rt.destroy(&mut gpu);
    f.destroy(&mut gpu);
    gpu.flush();
    assert_eq!(gpu.validation_errors(), 0, "Vulkan validation errors");
}

/// (f) Ray Reconstruction wanted but unavailable (no `dlss` in this build,
/// or no NVIDIA RTX GPU): the renderer's frame logic (`PtDenoiser`) falls
/// back to the path tracer's own denoiser, remembers why, and the picture
/// is byte for byte what `composite_pt(None)` makes.
#[test]
fn ray_reconstruction_unavailable_falls_back() {
    use sor_native_rhi::rt_rr::PtDenoiser;
    let Some(mut gpu) = gpu() else { return };
    let a = arena();
    let f = Frame::new(&mut gpu);

    let mut plain = new_rt(&mut gpu, &a);
    plain.set_path_tracing(true);
    let mut host = new_rt(&mut gpu, &a);
    host.set_path_tracing(true);
    let mut den = PtDenoiser::new();
    let blue = plain.pt_settings.blue_noise;
    for frame in 0..6 {
        // The first picture gets plain random samples, as for Ray
        // Reconstruction: that it is missing is only known after it.
        plain.pt_settings.blue_noise = blue && frame > 0;
        f.reset(&mut gpu);
        plain.add_stage(&a.stage);
        plain.add_models(&a.models);
        assert!(plain.render_pt(&mut gpu, &f.target()) && plain.composite_pt(&mut gpu, &f.target(), None));
        gpu.flush();
        let want = gpu.read_image(f.color).expect("read-back");

        f.reset(&mut gpu);
        host.add_stage(&a.stage);
        host.add_models(&a.models);
        assert!(den.render(&mut gpu, &mut host, &f.target(), true), "frame {frame} traced nothing");
        gpu.flush();
        let got = gpu.read_image(f.color).expect("read-back");
        assert!(got == want, "frame {frame}: the fallback differs from composite_pt(None)");
    }
    if cfg!(not(feature = "dlss")) {
        assert!(den.unavailable().is_some_and(|w| w.contains("dlss")), "{:?}", den.unavailable());
    }
    assert!(!den.active());

    den.destroy(&mut gpu);
    plain.destroy(&mut gpu);
    host.destroy(&mut gpu);
    f.destroy(&mut gpu);
    gpu.flush();
    assert_eq!(gpu.validation_errors(), 0, "Vulkan validation errors");
}

/// (h) `RtTarget::rows`: the path tracer traces only the top rows (the
/// ones on screen), its images are that small, the rows below stay as the
/// game drew them, and the rows traced match a full-height trace away
/// from the cut.
#[test]
fn path_tracing_only_the_rows_on_screen() {
    let Some(mut gpu) = gpu() else { return };
    let a = arena();
    let rows = 44;
    let full_f = Frame::new(&mut gpu);
    let mut full = new_rt(&mut gpu, &a);
    full.set_path_tracing(true);
    run(&mut gpu, &mut full, &a, &full_f, 24);
    let full_out = gpu.read_image(full_f.color).expect("read-back");

    let f = Frame::new(&mut gpu);
    let mut rt = new_rt(&mut gpu, &a);
    rt.set_path_tracing(true);
    for frame in 0..24 {
        f.reset(&mut gpu);
        rt.add_stage(&a.stage);
        rt.add_models(&a.models);
        assert!(rt.render(&mut gpu, &RtTarget { rows, ..f.target() }), "frame {frame} traced nothing");
        gpu.flush();
    }
    assert_eq!(rt.pt_outputs().expect("outputs").size, [W, rows]);
    let out = gpu.read_image(f.color).expect("read-back");
    let at = |b: &[u8], x: u32, y: u32| b[((y * W + x) * 4) as usize..((y * W + x) * 4 + 4) as usize].to_vec();
    for y in rows..H {
        for x in 0..W {
            assert_eq!(at(&out, x, y), at(&f.input, x, y), "pixel {x},{y} below the traced rows changed");
        }
    }
    let (mut same, mut changed, mut n) = (0, 0, 0);
    for y in 0..rows - 4 {
        for x in 0..W {
            let (c, g, i) = (at(&out, x, y), at(&full_out, x, y), at(&f.input, x, y));
            n += 1;
            if c != i {
                changed += 1;
            }
            if c.iter().zip(&g).all(|(a, b)| a.abs_diff(*b) <= 6) {
                same += 1;
            }
        }
    }
    eprintln!("rows {rows}: {changed}/{n} pixels traced, {same}/{n} within 6 of the full-height trace");
    assert!(changed > 0, "nothing traced in the rows on screen");
    assert!(same * 100 >= n * 95, "only {same} of {n} pixels match the full-height trace");

    rt.destroy(&mut gpu);
    full.destroy(&mut gpu);
    f.destroy(&mut gpu);
    full_f.destroy(&mut gpu);
    gpu.flush();
    assert_eq!(gpu.validation_errors(), 0, "Vulkan validation errors");
}

/// The radiance cache brings in light from further bounces: the floor
/// under the overhang (lit only by bounce light) is at least as bright as
/// with the cache off, and stays finite and bounded.
#[test]
fn radiance_cache_adds_further_bounces() {
    let Some(mut gpu) = gpu() else { return };
    let a = arena();
    let f = Frame::new(&mut gpu);
    let mut shade = |sharc: bool| -> f32 {
        let mut rt = new_rt(&mut gpu, &a);
        rt.set_path_tracing(true);
        rt.pt_settings = PtSettings { sharc, ..PtSettings::default() };
        run(&mut gpu, &mut rt, &a, &f, 48);
        let o = rt.pt_view_outputs().unwrap();
        let illum = rgba16(&mut gpu, o.diffuse_illumination);
        let alb = rgba16(&mut gpu, o.diffuse_albedo);
        let (mut s, mut n) = (0.0f32, 0u32);
        for (i, p) in illum.iter().enumerate() {
            if alb[i][3] > 0.0 {
                assert!(p[0].is_finite() && p[1].is_finite() && p[2].is_finite(), "pixel {i}: {p:?}");
                s += p[0] + p[1] + p[2];
                n += 1;
            }
        }
        s / n.max(1) as f32
    };
    let off = shade(false);
    let on = shade(true);
    eprintln!("radiance cache: mean diffuse illumination off {off:.4}, on {on:.4}");
    assert!(on > 0.0 && off > 0.0);
    assert!(on >= off * 0.97, "cache darkened the scene: {off} -> {on}");
    assert!(on <= off * 2.0, "cache blew up: {off} -> {on}");
}

/// A radiance cache cell that takes in far more samples in a frame than its
/// history holds settles on their mean. (Before Dec 22 it blended by more
/// than 1 and, from 128 samples a frame on, swung out further every frame.)
#[test]
fn radiance_cache_settles_in_a_busy_cell() {
    let Some(mut gpu) = gpu() else { return };
    let resolve = gpu.compute_pipeline("sharc resolve", &sor_native::rt::pt::sources::sharc(), "sharc_resolve");
    let show = gpu.compute_pipeline(
        "show cell",
        "@group(0) @binding(0) var<storage, read> rad: array<vec4<f32>>;\n\
         @group(0) @binding(1) var out: texture_storage_2d<rgba16float, write>;\n\
         @compute @workgroup_size(1) fn show() { textureStore(out, vec2<i32>(0), rad[0]); }",
        "show",
    );
    let params = gpu.create_buffer("params", 16, BufferUsage::UNIFORM);
    let keys = gpu.create_buffer("keys", 64 * 4, BufferUsage::STORAGE);
    let acc = gpu.create_buffer("acc", 64 * 20, BufferUsage::STORAGE);
    let rad = gpu.create_buffer("rad", 64 * 16, BufferUsage::STORAGE);
    let out = gpu.create_image(&ImageDesc {
        label: "cell",
        width: 1,
        height: 1,
        layers: 1,
        format: Format::Rgba16Float,
        usage: ImageUsage { sampled: true, storage: true, target: false },
    });
    let binds = [
        Bind::new(0, 0, uniform(params, 16)),
        Bind::new(0, 1, Res::Storage(keys)),
        Bind::new(0, 2, Res::Storage(acc)),
        Bind::new(0, 3, Res::Storage(rad)),
    ];
    for samples in [40u32, 140, 256] {
        // A clear, then frames whose mean goes 0.9, 1.1, 0.9, ...
        gpu.write_buffer(params, 0, bytemuck::cast_slice(&[64u32, 64, 120, 1]));
        gpu.dispatch(resolve, &binds, [1, 1, 1]);
        gpu.flush();
        gpu.write_buffer(params, 0, bytemuck::cast_slice(&[64u32, 64, 120, 0]));
        gpu.write_buffer(keys, 0, bytemuck::cast_slice(&[1u32]));
        for f in 0..30 {
            let sum = (if f % 2 == 0 { 0.9 } else { 1.1 } * 1024.0 * samples as f32) as u32;
            gpu.write_buffer(acc, 0, bytemuck::cast_slice(&[sum, sum, sum, samples, 0]));
            gpu.dispatch(resolve, &binds, [1, 1, 1]);
            gpu.flush();
        }
        gpu.dispatch(show, &[Bind::new(0, 0, Res::Storage(rad)), Bind::new(0, 1, Res::StorageImage(out))], [1, 1, 1]);
        let c = rgba16(&mut gpu, out)[0];
        assert!((0.85..=1.15).contains(&c[0]), "{samples} samples a frame: cell holds {c:?}");
    }
    gpu.flush();
    assert_eq!(gpu.validation_errors(), 0, "Vulkan validation errors");
}

/// Reflection path reuse: same reflections on average, finite, and steadier
/// from frame to frame on glossy pixels.
#[test]
fn reflection_reuse_keeps_reflections() {
    let Some(mut gpu) = gpu() else { return };
    let a = arena();
    let f = Frame::new(&mut gpu);
    let mut shade = |reuse: bool| -> (f32, f32, u32) {
        let mut rt = new_rt(&mut gpu, &a);
        rt.set_path_tracing(true);
        rt.pt_settings = PtSettings { spec_reuse: reuse, spec_max_roughness: 1.0, ..PtSettings::default() };
        run(&mut gpu, &mut rt, &a, &f, 40);
        let o = rt.pt_view_outputs().unwrap();
        let nr = rgba16(&mut gpu, o.normal_roughness);
        let s1 = rgba16(&mut gpu, o.specular_illumination);
        run(&mut gpu, &mut rt, &a, &f, 1);
        let o = rt.pt_view_outputs().unwrap();
        let s2 = rgba16(&mut gpu, o.specular_illumination);
        let (mut sum, mut diff, mut n) = (0.0f32, 0.0f32, 0u32);
        for i in 0..s1.len() {
            let r = nr[i][3];
            if !(0.1..=1.0).contains(&r) || nr[i][0..3].iter().all(|&x| x == 0.0) {
                continue;
            }
            for c in 0..3 {
                assert!(s1[i][c].is_finite() && s2[i][c].is_finite(), "pixel {i}: {:?} {:?}", s1[i], s2[i]);
            }
            let l1 = s1[i][0] + s1[i][1] + s1[i][2];
            let l2 = s2[i][0] + s2[i][1] + s2[i][2];
            sum += l1 + l2;
            diff += (l1 - l2).abs();
            n += 1;
        }
        (sum / (2 * n.max(1)) as f32, diff / n.max(1) as f32, n)
    };
    let (m_off, d_off, n) = shade(false);
    let (m_on, d_on, _) = shade(true);
    eprintln!("reflection reuse: {n} glossy pixels; mean off {m_off:.4} on {m_on:.4}; frame-to-frame change off {d_off:.4} on {d_on:.4}");
    assert!(n > 100, "the arena has glossy pixels");
    assert!(m_on > 0.0 && m_off > 0.0);
    assert!(m_on > m_off * 0.75 && m_on < m_off * 1.3, "reuse changed the mean: {m_off} -> {m_on}");
    assert!(d_on < d_off, "reuse is steadier: {d_off} -> {d_on}");
}

/// Skin subsurface scattering: only on models with a skin map, finite,
/// keeps the light's total about the same, and really runs.
#[test]
fn skin_scattering_spreads_light_on_skin() {
    let Some(mut gpu) = gpu() else { return };
    let mut a = arena();
    // The light in front of the wall (the arena's sits in its plane).
    let l = &mut a.stage.draws[0].lights;
    (l.lv[0][0], l.lv[1][0], l.lv[2][0]) = (-6.0, 12.0, 18.0);
    let f = Frame::new(&mut gpu);
    let skin = vec![0xffff_ffffu32; 16];
    let mut shade = |sss: f32| -> Vec<[f32; 4]> {
        let mut rt = new_rt(&mut gpu, &a);
        rt.add_texture_maps(TEX, &[sor_native::rt::game::PackMap { kind: "sss", width: 4, height: 4, texels: &skin }]);
        rt.set_path_tracing(true);
        rt.pt_settings = PtSettings { skin_sss: sss, ..PtSettings::default() };
        run(&mut gpu, &mut rt, &a, &f, 24);
        let o = rt.pt_view_outputs().unwrap();
        rgba16(&mut gpu, o.diffuse_illumination)
    };
    let off = shade(0.0);
    let on = shade(20.0);
    let (mut s_off, mut s_on, mut changed) = (0.0f32, 0.0f32, 0u32);
    for (x, y) in off.iter().zip(&on) {
        assert!(y[0].is_finite() && y[1].is_finite() && y[2].is_finite(), "{y:?}");
        s_off += x[0] + x[1] + x[2];
        s_on += y[0] + y[1] + y[2];
        changed += ((x[0] - y[0]).abs() > 0.05) as u32;
    }
    eprintln!("skin scattering: total off {s_off:.1} on {s_on:.1}, {changed} pixels changed");
    assert!(changed > 5, "scattering ran on the skinned wall");
    assert!(s_on > s_off * 0.75 && s_on < s_off * 1.25, "{s_off} -> {s_on}");
}

/// A texture pack's colour has an id of its own; its maps come under the
/// game's. Both of the renderer's copies (the pack's colour, and a parallax
/// variant of that) are drawn with them, as the game's texture would be.
#[test]
fn a_pack_colour_is_drawn_with_the_packs_maps() {
    let Some(mut gpu) = gpu() else { return };
    let a = arena();
    let f = Frame::new(&mut gpu);
    let rough = vec![0xff40_4040u32; 16];
    let mut shade = |game: u64, copies: &[(u64, u64)]| -> Vec<[f32; 4]> {
        let mut rt = new_rt(&mut gpu, &a);
        rt.add_texture_maps(game, &[PackMap { kind: "roughness", width: 4, height: 4, texels: &rough }]);
        for &(copy, of) in copies {
            rt.stands_for(copy, of);
        }
        rt.set_path_tracing(true);
        run(&mut gpu, &mut rt, &a, &f, 2);
        let o = rt.pt_view_outputs().unwrap();
        rgba16(&mut gpu, o.normal_roughness)
    };
    const GAME: u64 = 0x1111;
    const PACK: u64 = 0x2222;
    let want = shade(TEX, &[]);
    assert_ne!(want, shade(GAME, &[]), "the maps show");
    assert_eq!(want, shade(GAME, &[(TEX, GAME)]));
    assert_eq!(want, shade(GAME, &[(PACK, GAME), (TEX, PACK)]));
}
