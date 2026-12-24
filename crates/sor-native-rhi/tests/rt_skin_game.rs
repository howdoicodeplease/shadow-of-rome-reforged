//! The whole tracer (`GameRt`) with its models skinned on the GPU against
//! the CPU's, while characters come, die, change weapons and areas load;
//! and what happens when the GPU skinning can't be set up. Skipped without a
//! Vulkan device with ray queries.

use rhi_vk::Options;
use sor_native::items::{
    Blend, Camera, Material, MeshKey, ModelDraw, ModelLights, ModelMesh, ModelProgram, ModelSet, ModelVertex, PartKey, StageDraw, StageLights, StageMesh, StageProgram,
    StageSet, StageVertex, TargetKey, TexRef,
};
use sor_native::rt::game::{GameRt, RtTarget};
use sor_native::rt::gpu::{Format, Image, ImageDesc, ImageUsage, RtGpu};
use sor_native::rt::RtQuality;
use sor_native_rhi::rt_vk::RtVk;

const W: u32 = 96;
const H: u32 = 72;
const TEX: u64 = 0xabcd;

fn gpu() -> Option<RtVk> {
    match RtVk::standalone_with(&Options { validation: true, ..Default::default() }) {
        Ok(g) if g.ray_tracing() => Some(g),
        _ => {
            eprintln!("skipped: no Vulkan device with ray queries");
            None
        }
    }
}

fn camera() -> Camera {
    let f = 80.0f32;
    let b = 10.0 * 16_777_216.0f32;
    let ws = [[f, 0.0, 0.0, 0.0], [0.0, -f, 0.0, 0.0], [2048.0, 2048.0, 0.0, 1.0], [2048.0 * 100.0, 30.0 * f + 2048.0 * 100.0, b, 100.0]];
    Camera { ws, offset: [2048.0 - W as f32 / 2.0, 2048.0 - H as f32 / 2.0], ..Default::default() }
}

fn material() -> Material {
    Material { texture: Some(TexRef::Native(TEX)), blend: Blend::Opaque, ..Default::default() }
}

const TARGET: TargetKey = TargetKey { fbp: 0, fbw: 1, psm: 0, zbuf: Some((0x100, 0x31)) };

fn floor() -> StageMesh {
    let v = |p: [f32; 3], restart: bool| StageVertex { pos: p, uv: [0, 0], rgbf: [128, 128, 128, if restart { 2 } else { 0 }] };
    StageMesh { vertices: vec![v([-90.0, 0.0, -20.0], true), v([90.0, 0.0, -20.0], true), v([-90.0, 0.0, 220.0], false), v([90.0, 0.0, 220.0], false)], groups: vec![4] }
}

/// A strip `n` steps high and `w` wide, bent a little.
fn strip(n: u32, w: f32, bend: f32) -> ModelMesh {
    let vertices = (0..=n)
        .flat_map(|i| {
            let y = 30.0 * i as f32 / n as f32;
            [-w, w].map(|x| ModelVertex { pos: [x, y, bend * (y * 0.2).sin()], mat_a: 0, normal: [0.0, 0.0, -1.0], mat_b: 4 * (i % 2), uv: [0, 0], h: 16 | 15 << 5 | if i == 0 { 1 << 11 } else { 0 } })
        })
        .collect();
    ModelMesh { vertices, batches: vec![2 * (n + 1)] }
}

fn put(turn: f32, at: [f32; 3]) -> [[f32; 4]; 4] {
    let (s, c) = turn.sin_cos();
    [[c, 0.0, s, 0.0], [0.0, 1.0, 0.0, 0.0], [-s, 0.0, c, 0.0], [at[0], at[1], at[2], 1.0]]
}

fn person(id: u32, part: u32, mesh: MeshKey, program: ModelProgram, turn: f32, at: [f32; 3]) -> ModelDraw {
    let mut lv = [[0.0f32; 4]; 4];
    lv[0] = [0.4, 0.0, 0.0, 0.0];
    lv[1] = [0.8, 0.0, 0.0, 0.0];
    lv[2] = [-0.45, 0.0, 0.0, 0.0];
    lv[3][3] = 1.0;
    let mut lc = [[0.0f32; 4]; 4];
    lc[0] = [110.0, 100.0, 90.0, 0.0];
    lc[3] = [60.0, 60.0, 64.0, 0.0];
    let j = put(turn, at);
    ModelDraw {
        part: PartKey { instance: id, part },
        mesh,
        program,
        joints: vec![j, put(turn + 0.1, at)].into(),
        camera: camera(),
        lights: ModelLights { lv, lc },
        alpha: 0x80,
        material: material(),
        target: TARGET,
    }
}

struct Screen {
    color: Image,
    depth: Image,
}

/// One tracer and its picture.
struct Side {
    rt: GameRt,
    s: Screen,
}

fn side(gpu: &mut RtVk, pt: bool, on_gpu: bool) -> Side {
    let usage = ImageUsage { sampled: true, storage: false, target: true };
    let color = gpu.create_image(&ImageDesc { label: "game colour", width: W, height: H, layers: 1, format: Format::Rgba8Unorm, usage });
    let depth = gpu.create_image(&ImageDesc { label: "game depth", width: W, height: H, layers: 1, format: Format::Depth32Float, usage });
    gpu.write_image(depth, 0, &vec![0u8; (W * H * 4) as usize]);
    let mut rt = GameRt::new(gpu, Format::Rgba8Unorm);
    rt.set_quality(RtQuality::High);
    rt.set_full(true);
    rt.set_path_tracing(pt);
    rt.set_gpu_skin(on_gpu);
    let texels: Vec<u8> = (0..16).flat_map(|_| [180, 170, 150, 0x80]).collect();
    rt.add_texture(TEX, 4, 4, &texels);
    Side { rt, s: Screen { color, depth } }
}

/// What a frame of the story does: meshes sent and forgotten, then draws.
#[derive(Default)]
struct Step {
    models: Vec<(MeshKey, ModelMesh)>,
    stage: Option<MeshKey>,
    forget: Vec<MeshKey>,
    draws: Vec<ModelDraw>,
    floor: Option<MeshKey>,
}

impl Side {
    fn frame(&mut self, gpu: &mut RtVk, st: &Step) -> Option<Vec<u8>> {
        let input: Vec<u8> = (0..W * H).flat_map(|_| [200u8, 200, 200, 200]).collect();
        gpu.write_image(self.s.color, 0, &input);
        self.rt.forget_meshes(&st.forget);
        if let Some(k) = st.stage {
            self.rt.add_stage_mesh(k, &floor());
        }
        for (k, m) in &st.models {
            self.rt.add_model_mesh(*k, m);
        }
        if let Some(k) = st.floor {
            self.rt.add_stage(&StageSet {
                instance: 1,
                draws: vec![StageDraw {
                    part: PartKey { instance: 1, part: 0 },
                    mesh: k,
                    program: StageProgram::Prelit,
                    camera: camera(),
                    lights: StageLights::default(),
                    alpha: 0x80,
                    groups: vec![material()],
                    target: TARGET,
                    clip: false,
                }],
            });
        }
        if !st.draws.is_empty() {
            self.rt.add_models(&ModelSet { instance: 2, draws: st.draws.clone() });
        }
        let target = RtTarget { color: self.s.color, depth: self.s.depth, gs_size: [W as f32, H as f32], zpsm: 0x31, rows: 0 };
        let drawn = self.rt.render(gpu, &target);
        gpu.flush();
        drawn.then(|| gpu.read_image(self.s.color).expect("read-back"))
    }

    fn destroy(mut self, gpu: &mut RtVk) {
        self.rt.destroy(gpu);
        gpu.destroy_image(self.s.color);
        gpu.destroy_image(self.s.depth);
        gpu.flush();
    }
}

/// People walk in, die and vanish, swap a weapon for another shape under
/// the same part, cloth is sent again each tick, a mesh is forgotten and
/// its key used for another size, a scene without people, frames with
/// nothing at all, and two area loads.
fn story() -> Vec<Step> {
    let body = |g: u32| MeshKey { addr: 0x2000, generation: g };
    let sword = |g: u32| MeshKey { addr: 0x3000, generation: g };
    let axe = |g: u32| MeshKey { addr: 0x3800, generation: g };
    let cloth = |g: u32| MeshKey { addr: 0x4000, generation: g };
    let ground = |g: u32| MeshKey { addr: 0x1000, generation: g };
    let load = |g: u32| Step {
        models: vec![(body(g), strip(12 + g, 7.0, 1.0)), (sword(g), strip(3, 2.0, 0.0)), (axe(g), strip(40, 4.0, 3.0)), (cloth(g), strip(8, 5.0, 0.0))],
        stage: Some(ground(g)),
        floor: Some(ground(g)),
        ..Default::default()
    };
    let mut out = Vec::new();
    for i in 0..26u32 {
        let g = match i {
            0..=12 => 1,
            13..=19 => 2,
            _ => 3,
        };
        let mut s = match i {
            0 | 13 | 20 => load(g),
            _ => Step { floor: Some(ground(g)), ..Default::default() },
        };
        if i == 13 {
            s.forget = vec![body(1), sword(1), axe(1), cloth(1), ground(1)];
        }
        if i == 6 {
            // The same key, another size.
            s.forget = vec![body(1)];
            s.models.push((body(1), strip(70, 9.0, 2.0)));
        }
        if i % 13 > 0 {
            s.models.push((cloth(g), strip(8, 5.0, i as f32 * 0.4)));
        }
        let t = i as f32;
        let people = match i {
            0 => 0,
            1..=3 => i,
            4..=8 => 4,
            9 => 1,
            // Nobody, then nothing at all.
            10 | 11 => 0,
            12..=16 => 2,
            17 => 0,
            _ => 3,
        };
        for p in 0..people {
            // The first stands still.
            let turn = if p == 0 { 0.3 } else { 0.2 * t + p as f32 };
            let at = [p as f32 * 28.0 - 45.0, 0.0, 20.0 + 14.0 * p as f32 + if p == 0 { 0.0 } else { t }];
            s.draws.push(person(10 + p, 0, body(g), if p == 3 { ModelProgram::Unlit } else { ModelProgram::Base }, turn, at));
            let weapon = if (i / 3 + p) % 2 == 0 { sword(g) } else { axe(g) };
            s.draws.push(person(10 + p, 1, weapon, ModelProgram::Base, turn, [at[0] + 9.0, 4.0, at[2] - 6.0]));
            s.draws.push(person(10 + p, 2, cloth(g), ModelProgram::Base, turn, [at[0], 0.0, at[2] - 4.0]));
        }
        if i == 11 || i == 17 {
            s.floor = None;
        }
        out.push(s);
    }
    out
}

fn differing(a: &[u8], b: &[u8], by: u8) -> usize {
    a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > by)).count()
}

fn play(pt: bool, broken: bool) {
    let Some(mut gpu) = gpu() else { return };
    let (mut a, mut b) = (side(&mut gpu, pt, true), side(&mut gpu, pt, false));
    if broken {
        a.rt.break_gpu_skin(&mut gpu);
    }
    let from = std::time::Instant::now();
    while pt && !sor_native::rt::pt::ready(&mut gpu) {
        assert!(from.elapsed() < std::time::Duration::from_secs(30), "path tracer pipelines not ready after 30 s");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let (mut seen, mut last, mut moved) = (0, Vec::new(), Vec::new());
    for (i, st) in story().iter().enumerate() {
        let (x, y) = (a.frame(&mut gpu, st), b.frame(&mut gpu, st));
        assert_eq!(x.is_some(), y.is_some(), "frame {i}: both draw or none");
        assert_eq!(a.rt.gpu_skin(), !broken);
        let (Some(x), Some(y)) = (x, y) else { continue };
        seen += 1;
        if !last.is_empty() {
            moved.push(differing(&x, &last, 8));
        }
        last.clone_from(&x);
        let (any, far) = (differing(&x, &y, 0), differing(&x, &y, 8));
        eprintln!("pt {pt} broken {broken} frame {i}: {any} pixels differ, {far} by more than 8");
        if broken {
            assert_eq!(any, 0, "frame {i}: the processor's own picture");
        } else {
            assert!(far <= 3, "frame {i}: {far} pixels differ");
        }
    }
    eprintln!("pt {pt}: pixels changed from frame to frame: {moved:?}");
    // The people do show: the pictures compared are not all alike.
    assert!(moved.iter().filter(|&&n| n > 100).count() >= 10, "{moved:?}");
    assert!(seen >= 20, "{seen} frames drawn");
    a.destroy(&mut gpu);
    b.destroy(&mut gpu);
    assert_eq!(gpu.validation_errors(), 0, "Vulkan validation errors");
}

#[test]
fn people_come_and_go() {
    play(false, false);
}

#[test]
fn people_come_and_go_path_traced() {
    play(true, false);
}

#[test]
fn without_gpu_skinning_the_cpu_does_it() {
    play(false, true);
}
