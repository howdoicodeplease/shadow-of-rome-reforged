//! Skinning on the GPU (`rt::skin`) against the CPU's sums
//! (`reference::skin`): every vertex the tracer and the prepass get, over
//! several frames, with meshes sent again, dropped and grown. Skipped when
//! there is no Vulkan device.

use std::sync::Arc;

use rhi_vk::Options;
use sor_native::items::{MeshKey, ModelDraw, ModelLights, ModelProgram, ModelVertex, PartKey, TargetKey};
use sor_native::reference;
use sor_native::rt::gpu::{Bind, Buffer, Format, ImageDesc, ImageUsage, Res, RtGpu};
use sor_native::rt::skin::{GpuSkin, Placed, SkinMesh, PRE_STRIDE, PT_STRIDE};
use sor_native_rhi::rt_vk::RtVk;

/// Copies a buffer's words into an image, the way out for the test.
const PEEK: &str = "
@group(0) @binding(0) var<storage, read> b: array<u32>;
@group(0) @binding(1) var o: texture_storage_2d<rgba8unorm, write>;
@compute @workgroup_size(8, 8) fn main(@builtin(global_invocation_id) g: vec3<u32>) {
    let i = g.y * 1024u + g.x;
    if i < arrayLength(&b) { textureStore(o, vec2<i32>(g.xy), unpack4x8unorm(b[i])); }
}";

fn peek(gpu: &mut RtVk, b: Buffer, words: usize) -> Vec<u32> {
    let h = (words as u32).div_ceil(1024).max(1);
    let img = gpu.create_image(&ImageDesc { label: "peek", width: 1024, height: h, layers: 1, format: Format::Rgba8Unorm, usage: ImageUsage { storage: true, ..Default::default() } });
    let p = gpu.compute_pipeline("peek", PEEK, "main");
    gpu.dispatch(p, &[Bind::new(0, 0, Res::Storage(b)), Bind::new(0, 1, Res::StorageImage(img))], [128, h.div_ceil(8), 1]);
    let data = gpu.read_image(img).expect("standalone read-back");
    gpu.destroy_image(img);
    data.chunks_exact(4).take(words).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

struct Mesh(Vec<ModelVertex>, Vec<u32>);

impl SkinMesh for Mesh {
    fn vertices(&self) -> &[ModelVertex] {
        &self.0
    }
    fn indices(&self) -> &[u32] {
        &self.1
    }
}

/// A small generator, the same numbers every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
        (self.0 >> 33) as u32
    }
    fn f(&mut self, k: f32) -> f32 {
        (self.next() % 20001) as f32 / 10000.0 * k - k
    }
}

const JOINTS: u32 = 12;

fn mesh(r: &mut Rng, n: u32) -> Arc<Mesh> {
    let v = (0..n)
        .map(|i| {
            let wa = r.next() & 31;
            ModelVertex {
                pos: [r.f(50.0), r.f(90.0), r.f(50.0)],
                // One past the last joint now and then (identity).
                mat_a: (r.next() % (JOINTS + 1)) * 4,
                normal: if i % 50 == 7 { [0.0; 3] } else { [r.f(1.0), r.f(1.0), r.f(1.0)] },
                mat_b: if i % 3 == 0 { 0 } else { (r.next() % JOINTS) * 4 },
                uv: [r.next() as u16, r.next() as u16],
                h: wa | (31 - wa) << 5 | 1 << 11,
            }
        })
        .collect();
    let idx = (0..n / 3 * 3).map(|i| (i * 7) % n).collect();
    Arc::new(Mesh(v, idx))
}

fn draw(r: &mut Rng, part: u32, key: MeshKey, program: ModelProgram) -> ModelDraw {
    let joints = (0..JOINTS).map(|_| [[r.f(1.0), r.f(1.0), r.f(1.0), 0.0], [r.f(1.0), r.f(1.0), r.f(1.0), 0.0], [r.f(1.0), r.f(1.0), r.f(1.0), 0.0], [r.f(2000.0), r.f(300.0), r.f(2000.0), 1.0]]).collect();
    let mut m = || std::array::from_fn(|_| std::array::from_fn(|_| r.f(1.0)));
    let (lv, mut lc): ([[f32; 4]; 4], [[f32; 4]; 4]) = (m(), m());
    lc.iter_mut().flatten().for_each(|x| *x *= 200.0);
    ModelDraw { part: PartKey { instance: 1, part }, mesh: key, program, joints, lights: ModelLights { lv, lc }, camera: Default::default(), alpha: 0x80, material: Default::default(), target: TargetKey { fbp: 0, fbw: 1, psm: 0, zbuf: None } }
}

/// The CPU's vertex: position, normal, texture coordinates, light.
fn cpu(d: &ModelDraw, v: &ModelVertex) -> ([f32; 3], [f32; 3], [f32; 2], [u8; 4]) {
    let m = reference::skin(d, v);
    let at = |p: [f32; 3], w: f32| -> [f32; 3] { std::array::from_fn(|k| m[0][k] * p[0] + m[1][k] * p[1] + m[2][k] * p[2] + m[3][k] * w) };
    let nw = at(v.normal, 0.0);
    let l = nw.iter().map(|x| x * x).sum::<f32>().sqrt();
    let n = if l > 1e-12 { nw.map(|x| x / l) } else { [0.0, 1.0, 0.0] };
    let (lv, lc) = (&d.lights.lv, &d.lights.lc);
    let dl: [f32; 4] = std::array::from_fn(|k| (lv[0][k] * nw[0] + lv[1][k] * nw[1] + lv[2][k] * nw[2] + lv[3][k]).max(0.0));
    let rgb: [f32; 3] = if d.program == ModelProgram::Unlit { [lc[3][0], lc[3][1], lc[3][2]] } else { std::array::from_fn(|c| lc[3][c] * dl[3] + lc[0][c] * dl[0] + lc[1][c] * dl[1] + lc[2][c] * dl[2]) };
    let b = rgb.map(|x| x.clamp(0.0, 255.0) as u8);
    (at(v.pos, 1.0), n, v.uv.map(|x| x as f32 / 4096.0), [b[0], b[1], b[2], 255])
}

fn near(a: &[u32], b: [f32; 3], tol: f32, what: &str) {
    for k in 0..3 {
        let x = f32::from_bits(a[k]);
        assert!((x - b[k]).abs() <= tol, "{what} {k}: gpu {x}, cpu {}", b[k]);
    }
}

/// Every fifth draw is one that is not in the rays.
fn rays(i: usize) -> bool {
    i % 5 != 2
}

type Shown = (Placed, ModelDraw, Arc<Mesh>);

/// Checks every vertex and index of a frame; returns the traced positions.
fn check(gpu: &mut RtVk, skin: &GpuSkin, shown: &[Shown], fill: bool, pt: bool, last: Option<&[Vec<[f32; 3]>]>) -> Vec<Vec<[f32; 3]>> {
    let nv = shown.iter().map(|s| s.0.first_vertex + s.0.vertices).max().unwrap() as usize;
    let ni = shown.iter().map(|s| s.0.first_index + s.0.indices).max().unwrap() as usize;
    let words = if pt { PT_STRIDE } else { PRE_STRIDE } as usize / 4;
    let rt = peek(gpu, skin.traced(), nv * 12);
    let pre = peek(gpu, skin.prepass(), nv * words);
    let idx = peek(gpu, skin.indices(), ni);
    let mut out = Vec::new();
    for (di, (p, d, m)) in shown.iter().enumerate() {
        assert_eq!(&idx[p.first_index as usize..][..p.indices as usize], &m.1[..], "indices of draw {di}");
        let mut at = Vec::new();
        for (i, v) in m.0.iter().enumerate() {
            let (pos, n, uv, lit) = cpu(d, v);
            let r = &rt[(p.first_vertex as usize + i) * 12..][..12];
            near(r, pos, 2e-3, "position");
            if rays(di) {
                assert_eq!(r[3], u32::MAX);
                near(&r[4..], n, 1e-4, "normal");
                assert_eq!([r[8], r[9]], uv.map(f32::to_bits));
            }
            let q = &pre[(p.first_vertex as usize + i) * words..][..words];
            assert_eq!(&q[..3], &r[..3], "both outputs hold one position");
            near(&q[3..], n, 1e-4, "prepass normal");
            assert_eq!(q[6..8], uv.map(f32::to_bits));
            let color = q[words - 1].to_le_bytes();
            if fill {
                for k in 0..4 {
                    assert!(color[k].abs_diff(lit[k]) <= 1, "light {color:?}, cpu {lit:?}");
                }
            } else {
                assert_eq!(color, if pt { [255; 4] } else { [128; 4] });
            }
            if pt {
                let was = last.map_or(pos, |l| l[di][i]);
                near(&q[8..], was, 2e-3, "last frame's position");
            }
            at.push([f32::from_bits(r[0]), f32::from_bits(r[1]), f32::from_bits(r[2])]);
        }
        out.push(at);
    }
    out
}

#[test]
fn gpu_skinning_matches_the_cpu() {
    let mut gpu = match RtVk::standalone_with(&Options { validation: true, ..Default::default() }) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("skipped: no Vulkan device ({e})");
            return;
        }
    };
    let mut r = Rng(7);
    let mut skin = GpuSkin::default();
    assert!(skin.ready(&mut gpu));
    let key = |a: u32| MeshKey { addr: a, generation: 1 };
    let programs = [ModelProgram::Base, ModelProgram::World, ModelProgram::Unlit, ModelProgram::BackFace];
    let mut meshes: Vec<Arc<Mesh>> = [3, 64, 65, 200, 1000].iter().map(|&n| mesh(&mut r, n)).collect();
    let mut last: Option<Vec<Vec<[f32; 3]>>> = None;
    for frame in 0..8u32 {
        // Hybrid frames, then path traced ones.
        let pt = frame >= 4;
        let fill = frame % 2 == 1;
        match frame {
            // Sent again, the same size (cloth); another size; more meshes
            // than there was room for.
            1 => meshes[3] = mesh(&mut r, 200),
            2 => meshes[1] = mesh(&mut r, 90),
            3 => meshes.extend((0..12).map(|i| mesh(&mut r, 3000 + i))),
            _ => {}
        }
        skin.begin();
        let mut shown = Vec::new();
        for (i, m) in meshes.iter().enumerate() {
            let d = draw(&mut r, i as u32, key(i as u32), programs[i % 4]);
            let dynm: Arc<dyn SkinMesh> = m.clone();
            let p = skin.draw(&d, &dynm, fill, pt.then_some((i as u64, 0)), rays(i));
            shown.push((p, d, Arc::clone(m)));
        }
        skin.run(&mut gpu, pt);
        let now = check(&mut gpu, &skin, &shown, fill, pt, last.as_deref());
        last = pt.then_some(now);
        gpu.flush();
    }
    // A frame with nothing to skin still has buffers to bind.
    skin.begin();
    skin.run(&mut gpu, false);
    let _ = (skin.traced(), skin.indices(), skin.prepass());
    gpu.flush();
    skin.destroy(&mut gpu);
    gpu.flush();
    assert_eq!(gpu.validation_errors(), 0, "Vulkan validation errors");
}
