//! Ray tracing and PBR demo, and a benchmark of the presets.
//!
//! Draws a small Roman courtyard through the real path: `RtScene`,
//! `RtView` and `pbr.wgsl` on the GPU (the Vulkan backend, `RtVk`), with the prepass (depth, normal,
//! roughness, albedo) written by the CPU reference so the picture does not
//! depend on any other part of the renderer. The floor's normal, height,
//! roughness and AO maps come from the enhance step (`pbr::derive_maps`) and
//! it is drawn with parallax occlusion mapping.
//!
//! ```text
//! cargo run --release -p sor-native-rhi --example rt_demo -- \
//!     --out <dir> [--size 1920x1080] [--frames 48] [--bench] [--stress] [--lod] [--pt]
//! ```
//!
//! `--pt` instead draws a small game-style arena through `GameRt` with
//! path tracing on (stage parts with baked vertex light and torch point
//! lights, skinned "characters" lit by the game's directional lights) and
//! writes `pt.png` (denoised, composited), `pt-noisy.png`, `pt-nofill.png`
//! (no baked-light fill: the path tracer's light alone),
//! `pt-2bounce.png`, `pt-albedo.png`, `pt-normal.png` and the GPU time of
//! each phase.
//!
//! Writes `rt-off.png` (what a rasteriser without ray tracing shows: no
//! shadows, flat ambient), `rt-high.png`, `rt-ultra.png`, `compare.png`
//! (off | ultra), the three denoised buffers, and with `--bench` a table of
//! milliseconds per frame for each preset and resolution (`bench.md`).
//! `--stress` adds about 200,000 static triangles and thirty rebuilt-every-
//! frame "characters" out of view, to load the acceleration structures the
//! way a full level would.

use std::path::PathBuf;
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use sor_native::cloth::{Cloth, ClothInput, ClothParams, ClothSolver, Collider};
use sor_native::cluster::ClusterLimits;
use sor_native::pbr::{self, flags, DeriveOptions, DerivedMaps, PbrId, PbrMaterial, V3};
use sor_native::rt::reference::{shapes, CpuHit, CpuScene, PinholeCamera, Prepass};
use sor_native::rt::gpu::{uniform, Bind, Buffer, BufferUsage, Format, Image, ImageDesc, ImageUsage, Pipeline, Res, RtGpu};
use sor_native::rt::*;
use sor_native::tangent::{vertex_tangents, TangentInput};
use sor_native_rhi::rt_vk::RtVk;

// ---------------------------------------------------------------- scene

const FLOOR: u32 = 1;
const MARBLE: u32 = 2;
const STONE: u32 = 3;
const PLASTER: u32 = 4;
const GOLD: u32 = 5;
const FIRE: u32 = 6;
const CLOTH: u32 = 7;
const SKIN: u32 = 8;

fn materials() -> Vec<PbrMaterial> {
    let m = |base: [f32; 3], roughness: f32, metallic: f32| PbrMaterial { base_color: [base[0], base[1], base[2], 1.0], roughness, metallic, ..Default::default() };
    vec![
        PbrMaterial::default(),
        PbrMaterial { flags: flags::POM | flags::POM_SHADOW | flags::DERIVED, height_scale: 0.03, ..m([1.0; 3], 0.75, 0.0) },
        m([0.82, 0.80, 0.76], 0.08, 0.0),
        m([0.72, 0.68, 0.60], 0.7, 0.0),
        m([0.80, 0.70, 0.55], 0.9, 0.0),
        m([1.0, 0.77, 0.34], 0.22, 1.0),
        PbrMaterial { emissive: [14.0, 5.5, 1.2], flags: flags::EMISSIVE, ..m([0.0; 3], 1.0, 0.0) },
        m([0.62, 0.05, 0.04], 0.85, 0.0),
        m([0.75, 0.52, 0.40], 0.6, 0.0),
    ]
}

/// Paving: square stone tiles with mortar lines, speckle and a few cracks.
fn paving(size: u32) -> Vec<u8> {
    let hash = |x: u32, y: u32| {
        let mut h = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263));
        h = (h ^ (h >> 13)).wrapping_mul(1274126177);
        ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
    };
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    let tile = size / 4;
    for y in 0..size {
        for x in 0..size {
            let ty = y / tile;
            // Offset every other row, like laid paving.
            let xo = (x + if ty % 2 == 1 { tile / 2 } else { 0 }) % size;
            let (lx, ly) = (xo % tile, y % tile);
            let edge = lx.min(tile - 1 - lx).min(ly).min(tile - 1 - ly) as f32;
            let tint = 0.85 + 0.3 * hash(xo / tile, ty * 7 + xo / tile);
            let speckle = 0.9 + 0.2 * hash(x, y);
            let blotch = 0.92 + 0.16 * hash(x / 6, y / 6);
            let mortar = (edge / 2.5).clamp(0.0, 1.0);
            let crack = if (lx as f32 - tile as f32 * (0.3 + 0.4 * hash(xo / tile, ty + 3)) - (ly as f32 * 0.35)).abs() < 0.8 && hash(xo / tile + 5, ty) > 0.6 { 0.55 } else { 1.0 };
            let v = (0.25 + 0.75 * mortar) * tint * speckle * blotch * crack;
            let c = [0.78 * v, 0.70 * v, 0.56 * v];
            out.extend(c.iter().map(|&c| (c.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8));
            out.push(255);
        }
    }
    out
}

struct Maps {
    size: u32,
    albedo: Vec<u8>,
    derived: DerivedMaps,
}

impl Maps {
    fn texel(&self, x: i64, y: i64) -> usize {
        let s = self.size as i64;
        (y.rem_euclid(s) * s + x.rem_euclid(s)) as usize
    }

    /// Bilinear, wrapping.
    fn sample<T, const N: usize>(&self, uv: [f32; 2], get: impl Fn(usize) -> T) -> [f32; N]
    where
        T: Copy + Into<[f32; N]>,
    {
        let s = self.size as f32;
        let (fx, fy) = (uv[0] * s - 0.5, uv[1] * s - 0.5);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (ax, ay) = (fx - x0, fy - y0);
        let mut out = [0.0; N];
        for (dx, dy, w) in [(0, 0, (1.0 - ax) * (1.0 - ay)), (1, 0, ax * (1.0 - ay)), (0, 1, (1.0 - ax) * ay), (1, 1, ax * ay)] {
            let v: [f32; N] = get(self.texel(x0 as i64 + dx, y0 as i64 + dy)).into();
            for k in 0..N {
                out[k] += v[k] * w;
            }
        }
        out
    }

    fn height(&self, u: f32, v: f32) -> f32 {
        self.sample::<[f32; 1], 1>([u, v], |i| [self.derived.height_map[i]])[0]
    }

    fn albedo(&self, uv: [f32; 2]) -> V3 {
        self.sample::<[f32; 3], 3>(uv, |i| std::array::from_fn(|k| (self.albedo[i * 4 + k] as f32 / 255.0).powf(2.2)))
    }
}

type BuiltMesh = (u64, Vec<RtVertex>, Vec<u32>, u32, bool);

struct Built {
    cpu: CpuScene,
    /// (key, vertices, indices, material, dynamic)
    meshes: Vec<BuiltMesh>,
    floor_tangent: ([f32; 3], f32),
}

fn build_scene() -> Built {
    let mut b = Built { cpu: CpuScene::default(), meshes: Vec::new(), floor_tangent: ([1.0, 0.0, 0.0], 1.0) };
    let white = [255u8; 4];
    let add = |b: &mut Built, mesh: (Vec<RtVertex>, Vec<u32>), material: u32, dynamic: bool| {
        b.cpu.add(&mesh.0, &mesh.1, &RtInstance::IDENTITY, material, true);
        let key = b.meshes.len() as u64 + 1;
        b.meshes.push((key, mesh.0, mesh.1, material, dynamic));
    };
    // Paved floor, 28 x 28, seven texture tiles across.
    let floor = shapes::quad([[-14.0, 0.0, 14.0], [14.0, 0.0, 14.0], [14.0, 0.0, -14.0], [-14.0, 0.0, -14.0]], [0.0, 1.0, 0.0], 7.0, white);
    {
        // The floor's tangent frame, the same way the mesh cache will make
        // it for every mesh.
        let p: Vec<[f32; 3]> = floor.0.iter().map(|v| v.pos).collect();
        let n: Vec<[f32; 3]> = floor.0.iter().map(|v| v.normal).collect();
        let uv: Vec<[f32; 2]> = floor.0.iter().map(|v| v.uv).collect();
        let t = vertex_tangents(&TangentInput { positions: &p, normals: &n, uvs: &uv, indices: &floor.1 }).tangents[0];
        b.floor_tangent = ([t[0], t[1], t[2]], t[3]);
    }
    add(&mut b, floor, FLOOR, false);
    // A polished marble dais in the middle, slightly raised.
    add(&mut b, shapes::cuboid([-4.0, 0.0, -3.0], [4.0, 0.12, 3.0], white), MARBLE, false);
    // Back wall and a side wall.
    add(&mut b, shapes::cuboid([-14.0, 0.0, -9.5], [14.0, 7.0, -9.0], white), PLASTER, false);
    add(&mut b, shapes::cuboid([-10.5, 0.0, -9.0], [-10.0, 7.0, 10.0], white), PLASTER, false);
    // Colonnade: two rows of columns with a lintel across each.
    for row in [-6.5f32, 6.5] {
        for i in 0..5 {
            let z = -7.0 + 3.2 * i as f32;
            add(&mut b, shapes::cuboid([row - 0.65, 0.0, z - 0.65], [row + 0.65, 0.35, z + 0.65], white), STONE, false);
            add(&mut b, shapes::column([row, 0.35, z], 0.45, 4.4, 20, white), STONE, false);
            add(&mut b, shapes::cuboid([row - 0.6, 4.75, z - 0.6], [row + 0.6, 5.0, z + 0.6], white), STONE, false);
        }
        add(&mut b, shapes::cuboid([row - 0.55, 5.0, -8.0], [row + 0.55, 5.7, 6.6], white), STONE, false);
    }
    // A red banner on the back wall, a gold shield beside it.
    add(&mut b, shapes::cuboid([-1.6, 2.2, -8.98], [1.6, 6.2, -8.9], white), CLOTH, false);
    add(&mut b, shapes::cuboid([3.0, 2.6, -8.98], [4.6, 4.2, -8.85], white), GOLD, false);
    add(&mut b, shapes::cuboid([-4.6, 2.6, -8.98], [-3.0, 4.2, -8.85], white), GOLD, false);
    // Braziers: stone bowls with fire.
    for x in [-3.2f32, 3.2] {
        add(&mut b, shapes::column([x, 0.12, 1.9], 0.22, 1.0, 12, white), STONE, false);
        add(&mut b, shapes::cuboid([x - 0.3, 1.12, 1.6], [x + 0.3, 1.5, 2.2], white), FIRE, false);
    }
    // Two "gladiators": stacked boxes, handed over as dynamic meshes.
    for (x, z, cloth) in [(-1.2f32, 0.4f32, CLOTH), (1.3, -0.6, GOLD)] {
        add(&mut b, shapes::cuboid([x - 0.32, 0.12, z - 0.2], [x + 0.32, 1.0, z + 0.2], white), SKIN, true);
        add(&mut b, shapes::cuboid([x - 0.38, 1.0, z - 0.24], [x + 0.38, 1.62, z + 0.24], white), cloth, true);
        add(&mut b, shapes::cuboid([x - 0.17, 1.62, z - 0.17], [x + 0.17, 1.96, z + 0.17], white), SKIN, true);
    }
    // Simulated cloth (visual only): a banner hanging from each lintel in a
    // breeze, and a cape on the first gladiator. Each is settled for three
    // seconds, then handed over like any other animated mesh.
    for (x, z) in [(-5.9f32, -2.2f32), (-5.9, 1.0), (5.9, -2.2)] {
        let (rest, idx, uv) = Cloth::grid([x, 5.0, z - 0.8], [0.0, 0.0, 1.6], [0.0, -2.6, 0.0], 14, 22);
        let freedom: Vec<f32> = (0..rest.len()).map(|i| if i < 14 { 0.0 } else { 1.0 }).collect();
        let mut cloth = Cloth::new(&rest, &idx, &freedom, ClothParams { max_distance: 3.0, bend_compliance: 0.05, drag: 0.8, ..Default::default() });
        for frame in 0..180 {
            let gust = 0.9 + 0.7 * (frame as f32 * 0.11 + z).sin();
            cloth.step(&ClothInput { targets: &rest, colliders: &[], wind: [-gust * x.signum(), 0.0, 0.5], dt: 1.0 / 60.0 });
        }
        add(&mut b, cloth_mesh(&cloth, &uv), CLOTH, true);
    }
    {
        let (x, z) = (-1.2f32, 0.4f32);
        let (rest, idx, uv) = Cloth::grid([x - 0.36, 1.6, z - 0.27], [0.72, 0.0, 0.0], [0.0, -1.25, -0.25], 12, 18);
        let freedom: Vec<f32> = (0..rest.len()).map(|i| if i < 12 { 0.0 } else { 1.0 }).collect();
        let mut cloth = Cloth::new(&rest, &idx, &freedom, ClothParams { max_distance: 1.5, ..Default::default() });
        let body = [Collider::Capsule { a: [x, 0.3, z], b: [x, 1.5, z], radius: 0.42 }, Collider::Plane { normal: [0.0, 1.0, 0.0], offset: 0.13 }];
        for frame in 0..180 {
            let gust = 0.5 + 0.4 * (frame as f32 * 0.09).sin();
            cloth.step(&ClothInput { targets: &rest, colliders: &body, wind: [0.5, 0.0, -gust], dt: 1.0 / 60.0 });
        }
        add(&mut b, cloth_mesh(&cloth, &uv), CLOTH, true);
    }
    b
}

/// A cloth as a mesh with two faces, so it is lit from either side.
fn cloth_mesh(cloth: &Cloth, uv: &[[f32; 2]]) -> (Vec<RtVertex>, Vec<u32>) {
    let (pos, normals) = (cloth.positions(), cloth.normals());
    let n = pos.len() as u32;
    let mut vertices = Vec::new();
    for side in [1.0f32, -1.0] {
        for i in 0..pos.len() {
            let nrm = normals[i].map(|c| c * side);
            let p: [f32; 3] = std::array::from_fn(|k| pos[i][k] + nrm[k] * 0.006);
            vertices.push(RtVertex::new(p, nrm, uv[i], [255; 4]));
        }
    }
    let mut indices = cloth.indices().to_vec();
    for t in cloth.indices().chunks_exact(3) {
        indices.extend_from_slice(&[t[0] + n, t[2] + n, t[1] + n]);
    }
    (vertices, indices)
}

/// Cluster level-of-detail benchmark: a model of about a million triangles
/// ray traced from four distances, against tracing it whole.
fn lod_bench(gpu: &mut Gpu, out: &std::path::Path) {
    let (nu, nv) = (1000u32, 500u32);
    let mut vertices = Vec::new();
    for i in 0..=nu {
        for j in 0..=nv {
            let (u, v) = ((i % nu) as f32 / nu as f32 * std::f32::consts::TAU, (j % nv) as f32 / nv as f32 * std::f32::consts::TAU);
            let r = 0.8 + 0.04 * (u * 23.0).sin() * (v * 11.0).cos() + 0.01 * (u * 131.0).sin() * (v * 67.0).sin();
            let p = [(2.5 + r * v.cos()) * u.cos(), 3.0 + r * v.sin(), (2.5 + r * v.cos()) * u.sin()];
            vertices.push(RtVertex::new(p, [v.cos() * u.cos(), v.sin(), v.cos() * u.sin()], [0.0; 2], [255; 4]));
        }
    }
    let mut indices = Vec::new();
    for i in 0..nu {
        for j in 0..nv {
            let a = i * (nv + 1) + j;
            let b = a + nv + 1;
            indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    let full = indices.len() / 3;
    let t = Instant::now();
    let mut lod = ClusterLod::new(vertices, &indices, true, ClusterLimits::default());
    let build_s = t.elapsed().as_secs_f32();
    let levels = lod.clusters().levels;
    let clusters = lod.clusters().clusters.len();
    eprintln!("cluster build: {full} triangles into {clusters} clusters, {levels} levels, {build_s:.1} s");
    let mut scene = RtScene::new();
    scene.set_material(PbrId(1), &PbrMaterial::default(), None);
    let tolerance = ClusterLod::tolerance(1.0, 50f32.to_radians(), 1080.0);
    let mut table = format!(
        "GPU: {}\n\nMega Geometry in this driver: cluster acceleration structures {}, partitioned top level {}.\n\nModel: {full} triangles, {clusters} clusters in {levels} levels, built in {build_s:.1} s. One pixel of error at 1080p. The acceleration structure is rebuilt every frame in each row.\n\n| eye distance | triangles traced | share of full | build per frame |\n|---|---:|---:|---:|\n",
        gpu.name,
        if gpu.mega.clusters { "offered" } else { "not offered" },
        if gpu.mega.partitioned_tlas { "offered" } else { "not offered" },
    );
    for (label, distance, tol) in [("full detail", 6.0f32, 0.0f32), ("6", 6.0, tolerance), ("20", 20.0, tolerance), ("60", 60.0, tolerance), ("200", 200.0, tolerance)] {
        let eye = [distance, 3.0, 0.0];
        let mut triangles = 0;
        let frames = 20;
        let mut ms = 0.0;
        for pass in 0..2 {
            let t = Instant::now();
            for _ in 0..frames {
                triangles = lod.submit(&mut scene, 1, eye, tol);
                scene.add_instance(RtInstance::new(1, PbrId(1)));
                scene.build(&mut gpu.rt);
                gpu.submit();
            }
            gpu.finish();
            if pass == 1 {
                ms = t.elapsed().as_secs_f64() * 1000.0 / f64::from(frames);
            }
        }
        let row = format!("| {label} | {triangles} | {:.1}% | {ms:.2} ms |", triangles as f64 * 100.0 / full as f64);
        eprintln!("{row}");
        table += &row;
        table.push('\n');
    }
    std::fs::write(out.join("lod.md"), table).expect("lod.md");
    scene.destroy(&mut gpu.rt);
}

// -------------------------------------------------------------- prepass

struct Gbuffer {
    pre: Prepass,
    /// Rgba8: linear albedo, alpha unused.
    albedo: Vec<u8>,
    /// Rgba16Float: emitted radiance.
    emissive: Vec<u16>,
    /// Rgba8: r = parallax self-shadow for the key light, g = material AO.
    misc: Vec<u8>,
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[allow(clippy::too_many_arguments)]
fn shade_pixel(cam: &PinholeCamera, hit: &CpuHit, mats: &[PbrMaterial], maps: &Maps, tangent: ([f32; 3], f32), sun: V3, pom: bool) -> (f32, [f32; 4], [u8; 4], [f32; 3], [u8; 4]) {
    let m = &mats[hit.material as usize];
    let mut albedo = [m.base_color[0], m.base_color[1], m.base_color[2]];
    let mut normal = hit.normal;
    let mut rough = m.roughness;
    let position = hit.position;
    let mut misc = [255u8, 255, 0, 255];
    if hit.material == FLOOR {
        let (t, sign) = tangent;
        let n = hit.normal;
        let b = pbr::cross(n, t).map(|c| c * sign);
        let view = pbr::normalize(sub(cam.position, hit.position));
        let to_ts = |d: V3| [pbr::dot(d, t), pbr::dot(d, b), pbr::dot(d, n)];
        let mut uv = hit.uv;
        if pom && m.flags & flags::POM != 0 {
            let view_ts = to_ts(view);
            let dist = pbr::dot(sub(cam.position, hit.position), sub(cam.position, hit.position)).sqrt();
            let fade = (1.0 - (dist - 14.0) / 16.0).clamp(0.0, 1.0);
            let steps = pbr::pom_steps(view_ts[2], fade);
            let height = |u: f32, v: f32| maps.height(u, v);
            let p = pbr::pom(&height, uv, view_ts, m.height_scale * fade, steps);
            uv = p.uv;
            let shadow = pbr::pom_shadow(&height, p, to_ts(sun), m.height_scale * fade, 16);
            misc[0] = (shadow * 255.0) as u8;
            // No pixel depth offset: the prepass depth must stay on the
            // triangle, because rays start from it and the acceleration
            // structure holds the flat floor.
        }
        albedo = maps.albedo(uv);
        let nm: [f32; 3] = maps.sample::<[f32; 3], 3>(uv, |i| maps.derived.normal[i]);
        normal = pbr::perturb_normal(n, t, sign, pbr::normalize(nm), m.normal_scale);
        rough = maps.sample::<[f32; 1], 1>(uv, |i| [maps.derived.roughness[i]])[0];
        misc[1] = (maps.sample::<[f32; 1], 1>(uv, |i| [maps.derived.ao[i]])[0] * 255.0) as u8;
    }
    let e = pbr::oct_encode(normal);
    (cam.depth_of(position), [e[0], e[1], rough, m.metallic], [(albedo[0] * 255.0) as u8, (albedo[1] * 255.0) as u8, (albedo[2] * 255.0) as u8, 255], m.emissive, misc)
}

fn gbuffer(cam: &PinholeCamera, scene: &CpuScene, mats: &[PbrMaterial], maps: &Maps, tangent: ([f32; 3], f32), sun: V3, pom: bool) -> Gbuffer {
    let (w, h) = (cam.size[0] as usize, cam.size[1] as usize);
    let n = w * h;
    let mut g = Gbuffer { pre: Prepass { size: cam.size, depth: vec![1.0; n], normal_rough: vec![[0.0; 4]; n], hits: vec![None; n] }, albedo: vec![0; n * 4], emissive: vec![0; n * 4], misc: vec![0; n * 4] };
    let threads = std::thread::available_parallelism().map_or(4, |t| t.get());
    let rows = h.div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        let depth = g.pre.depth.chunks_mut(rows * w);
        let normal = g.pre.normal_rough.chunks_mut(rows * w);
        let albedo = g.albedo.chunks_mut(rows * w * 4);
        let emissive = g.emissive.chunks_mut(rows * w * 4);
        let misc = g.misc.chunks_mut(rows * w * 4);
        for (band, ((((depth, normal), albedo), emissive), misc)) in depth.zip(normal).zip(albedo).zip(emissive).zip(misc).enumerate() {
            scope.spawn(move || {
                for i in 0..depth.len() {
                    let (x, y) = ((i % w) as u32, (band * rows + i / w) as u32);
                    let (o, d) = cam.ray(x, y);
                    if let Some(hit) = scene.intersect(o, d, cam.far, false) {
                        let (z, nr, a, e, m) = shade_pixel(cam, &hit, mats, maps, tangent, sun, pom);
                        depth[i] = z;
                        normal[i] = nr;
                        albedo[i * 4..i * 4 + 4].copy_from_slice(&a);
                        for k in 0..3 {
                            emissive[i * 4 + k] = sor_native::rt::reference::f32_to_f16(e[k]);
                        }
                        misc[i * 4..i * 4 + 4].copy_from_slice(&m);
                    }
                }
            });
        }
    });
    g
}

// ------------------------------------------------------------ composite

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Demo {
    world_from_pixel: [[f32; 4]; 4],
    camera: [f32; 4],
    light_dir: [[f32; 4]; 2],
    light_color: [[f32; 4]; 2],
    ambient: [f32; 4],
    sky: [f32; 4],
    mode: [u32; 4],
}

const DEMO_SIZE: u64 = std::mem::size_of::<Demo>() as u64;

const COMPOSITE: &str = r#"
struct Demo {
    world_from_pixel: mat4x4<f32>,
    camera: vec4<f32>,
    light_dir: array<vec4<f32>, 2>,
    light_color: array<vec4<f32>, 2>,
    ambient: vec4<f32>,
    sky: vec4<f32>,
    // x: 0 = no ray tracing, 1 = ray traced; y: debug view.
    mode: vec4<u32>,
}
@group(0) @binding(0) var<uniform> demo: Demo;
@group(0) @binding(1) var g_depth: texture_depth_2d;
@group(0) @binding(2) var g_normal: texture_2d<f32>;
@group(0) @binding(3) var g_albedo: texture_2d<f32>;
@group(0) @binding(4) var g_emissive: texture_2d<f32>;
@group(0) @binding(5) var g_misc: texture_2d<f32>;
@group(0) @binding(6) var rt_vis: texture_2d<f32>;
@group(0) @binding(7) var rt_irr: texture_2d<f32>;
@group(0) @binding(8) var rt_refl: texture_2d<f32>;
@group(0) @binding(9) var out: texture_storage_2d<rgba8unorm, write>;

fn tonemap(c: vec3<f32>) -> vec3<f32> {
    // ACES fit (Narkowicz), then display gamma.
    let x = c * 0.6;
    let t = clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
    return pow(t, vec3<f32>(1.0 / 2.2));
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    let size = vec2<i32>(textureDimensions(out));
    if any(p >= size) { return; }
    let depth = textureLoad(g_depth, p, 0);
    let far_h = demo.world_from_pixel * vec4<f32>(vec2<f32>(p) + 0.5, 0.5, 1.0);
    let view_ray = normalize(far_h.xyz / far_h.w - demo.camera.xyz);
    if depth == demo.camera.w {
        let sky = mix(demo.sky.rgb * 1.6, demo.sky.rgb * 0.7, clamp(view_ray.y * 2.0, 0.0, 1.0));
        textureStore(out, p, vec4<f32>(tonemap(sky), 1.0));
        return;
    }
    let h = demo.world_from_pixel * vec4<f32>(vec2<f32>(p) + 0.5, depth, 1.0);
    let position = h.xyz / h.w;
    let v = normalize(demo.camera.xyz - position);
    let g = textureLoad(g_normal, p, 0);
    let n = pbr_oct_decode(g.xy);
    let albedo = textureLoad(g_albedo, p, 0).rgb;
    let emissive = textureLoad(g_emissive, p, 0).rgb;
    let misc = textureLoad(g_misc, p, 0);

    var vis = vec4<f32>(1.0);
    var irr = demo.ambient.rgb;
    var refl = demo.ambient.rgb;
    if demo.mode.x == 1u {
        vis = textureLoad(rt_vis, p, 0);
        irr = textureLoad(rt_irr, p, 0).rgb;
        refl = textureLoad(rt_refl, p, 0).rgb;
    }
    var direct = vec3<f32>(0.0);
    for (var i = 0; i < 2; i += 1) {
        var shadow = vis[i];
        if i == 0 { shadow *= misc.r; }
        direct += pbr_brdf(n, v, demo.light_dir[i].xyz, albedo, g.z, g.w) * demo.light_color[i].rgb * shadow;
    }
    var color = pbr_combine(direct, irr, refl, vis.a * misc.g, n, v, albedo, g.z, g.w) + emissive;
    if demo.mode.y == 1u { color = vec3<f32>(vis.r * misc.r) * 1.2; }
    if demo.mode.y == 2u { color = vec3<f32>(vis.a) * 1.2; }
    if demo.mode.y == 3u { color = irr * 2.0; }
    if demo.mode.y == 4u { color = refl; }
    textureStore(out, p, vec4<f32>(tonemap(color), 1.0));
}
"#;

struct Gpu {
    rt: RtVk,
    name: String,
    mega: MegaGeometry,
    /// Timeline value of the last batch submitted.
    last: u64,
}

/// Which NVIDIA Mega Geometry extensions the Vulkan driver offers.
struct MegaGeometry {
    clusters: bool,
    partitioned_tlas: bool,
}

impl Gpu {
    /// Submits what was recorded (one frame).
    fn submit(&mut self) {
        if let Some(serial) = self.rt.flush() {
            self.last = serial;
        }
    }

    /// Submits what was recorded and waits for the GPU to finish it all.
    fn finish(&mut self) {
        self.submit();
        if self.last > 0 {
            self.rt.wait(self.last);
        }
    }
}

fn gpu() -> Option<Gpu> {
    let validation = std::env::var("SOR_RT_VALIDATION").is_ok_and(|v| v == "1");
    let rt = match RtVk::standalone_with(&rhi_vk::Options { validation, ..Default::default() }) {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("no Vulkan device: {e}");
            return None;
        }
    };
    let ctx = rt.context().clone();
    let name = format!("{} (Vulkan)", ctx.info.name);
    if !rt.ray_tracing() {
        eprintln!("{name} has no ray queries");
        return None;
    }
    // SAFETY: a query on the context's own physical device.
    let exts = unsafe { ctx.instance.enumerate_device_extension_properties(ctx.physical) }.unwrap_or_default();
    let has = |n: &str| exts.iter().any(|e| e.extension_name_as_c_str().is_ok_and(|c| c.to_bytes() == n.as_bytes()));
    let mega = MegaGeometry { clusters: has("VK_NV_cluster_acceleration_structure"), partitioned_tlas: has("VK_NV_partitioned_acceleration_structure") };
    Some(Gpu { rt, name, mega, last: 0 })
}

fn texture(gpu: &mut Gpu, size: [u32; 2], format: Format, bytes: Option<&[u8]>) -> Image {
    let image = gpu.rt.create_image(&ImageDesc {
        label: "demo",
        width: size[0],
        height: size[1],
        layers: 1,
        format,
        usage: ImageUsage { sampled: true, storage: true, target: false },
    });
    if let Some(b) = bytes {
        gpu.rt.write_image(image, 0, b);
    }
    image
}

fn read_rgba8(gpu: &mut Gpu, image: Image) -> Vec<u8> {
    gpu.rt.read_image(image).expect("standalone read-back")
}

fn save_png(path: &std::path::Path, size: [u32; 2], rgba: &[u8]) {
    let file = std::io::BufWriter::new(std::fs::File::create(path).expect("create png"));
    let mut enc = png::Encoder::new(file, size[0], size[1]);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut w| w.write_image_data(rgba)).expect("write png");
}

/// Everything set up for one resolution.
struct Stage {
    cam: PinholeCamera,
    depth: Image,
    normal: Image,
    albedo: Image,
    emissive: Image,
    misc: Image,
    out: Image,
    demo_buf: Buffer,
    composite: Pipeline,
}

impl Stage {
    fn destroy(&self, gpu: &mut Gpu) {
        for i in [self.depth, self.normal, self.albedo, self.emissive, self.misc, self.out] {
            gpu.rt.destroy_image(i);
        }
        gpu.rt.destroy_buffer(self.demo_buf);
    }
}

struct Lighting {
    sun: V3,
    fill: V3,
    sun_color: V3,
    fill_color: V3,
    ambient: V3,
    sky: V3,
}

impl Lighting {
    fn rt(&self) -> [RtLight; 2] {
        [
            RtLight { kind: RtLightKind::Directional { to_light: self.sun, angular_radius: 0.02 }, color: self.sun_color },
            RtLight { kind: RtLightKind::Directional { to_light: self.fill, angular_radius: 0.15 }, color: self.fill_color },
        ]
    }
}

fn stage(gpu: &mut Gpu, built: &Built, mats: &[PbrMaterial], maps: &Maps, light: &Lighting, size: [u32; 2]) -> Stage {
    let cam = PinholeCamera { near: 0.2, far: 200.0, ..PinholeCamera::look_at([4.6, 2.5, 11.5], [-0.6, 1.5, -2.0], 52.0, size) };
    let t = Instant::now();
    let g = gbuffer(&cam, &built.cpu, mats, maps, built.floor_tangent, light.sun, true);
    eprintln!("  prepass {}x{} on the CPU: {:.1} s", size[0], size[1], t.elapsed().as_secs_f32());
    let (depth, normal) = sor_native::rt::reference::upload_prepass(&mut gpu.rt, &g.pre);
    Stage {
        cam,
        depth,
        normal,
        albedo: texture(gpu, size, Format::Rgba8Unorm, Some(&g.albedo)),
        emissive: texture(gpu, size, Format::Rgba16Float, Some(bytemuck::cast_slice(&g.emissive))),
        misc: texture(gpu, size, Format::Rgba8Unorm, Some(&g.misc)),
        out: texture(gpu, size, Format::Rgba8Unorm, None),
        demo_buf: gpu.rt.create_buffer("demo", DEMO_SIZE, BufferUsage::UNIFORM),
        composite: gpu.rt.compute_pipeline("demo composite", &format!("{}\n{}", pbr::WGSL, COMPOSITE), "main"),
    }
}

/// Adds this frame's meshes and instances.
fn submit(scene: &mut RtScene, built: &Built, stress: &[(Vec<RtVertex>, Vec<u32>)]) {
    for (key, v, i, material, dynamic) in &built.meshes {
        let mesh = RtMesh { vertices: v, indices: i, opaque: true, micromap: None };
        if *dynamic {
            scene.set_dynamic(*key, &mesh);
        } else if !scene.has_mesh(*key) {
            scene.add_static(*key, &mesh);
        }
        scene.add_instance(RtInstance::new(*key, PbrId(*material)));
    }
    for (n, (v, i)) in stress.iter().enumerate() {
        let key = 10_000 + n as u64;
        let mesh = RtMesh { vertices: v, indices: i, opaque: true, micromap: None };
        if n == 0 {
            if !scene.has_mesh(key) {
                scene.add_static(key, &mesh);
            }
        } else {
            scene.set_dynamic(key, &mesh);
        }
        scene.add_instance(RtInstance::new(key, PbrId(STONE)));
    }
}

/// Out-of-view load: a 200,000-triangle static sheet high above the yard
/// and thirty 3,000-triangle "characters" behind the camera, rebuilt every
/// frame.
fn stress_meshes() -> Vec<(Vec<RtVertex>, Vec<u32>)> {
    let grid = |origin: [f32; 3], step: f32, n: u32, bump: f32| {
        let mut v = Vec::new();
        let mut idx = Vec::new();
        for z in 0..=n {
            for x in 0..=n {
                let h = ((x as f32 * 0.7).sin() + (z as f32 * 0.9).cos()) * bump;
                v.push(RtVertex::new([origin[0] + x as f32 * step, origin[1] + h, origin[2] + z as f32 * step], [0.0, -1.0, 0.0], [x as f32, z as f32], [255; 4]));
            }
        }
        for z in 0..n {
            for x in 0..n {
                let a = z * (n + 1) + x;
                idx.extend_from_slice(&[a, a + 1, a + n + 2, a, a + n + 2, a + n + 1]);
            }
        }
        (v, idx)
    };
    // 316 x 316 quads = 199,712 triangles, 60 units up: no ray from the yard
    // is blocked from the sun by it (the sun is low), but every long ray
    // has to consider it.
    let mut out = vec![grid([-300.0, 60.0, -300.0], 0.5, 316, 0.4)];
    for c in 0..30 {
        // 39 x 39 quads = 3,042 triangles each, standing behind the camera.
        let mut m = grid([0.0, 0.0, 0.0], 0.05, 39, 0.02);
        for v in &mut m.0 {
            let (x, z) = (v.pos[0], v.pos[2]);
            v.pos = [20.0 + c as f32 * 1.2 % 12.0 + x * 0.3, z, 30.0 + (c / 10) as f32 * 2.0 + v.pos[1]];
            v.normal = [0.0, 0.0, 1.0];
        }
        out.push(m);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn run(gpu: &mut Gpu, scene: &mut RtScene, view: Option<&mut RtView>, stage: &Stage, built: &Built, stress: &[(Vec<RtVertex>, Vec<u32>)], light: &Lighting, frames: u32, debug: u32) -> (Vec<u8>, f64) {
    let demo = Demo {
        world_from_pixel: stage.cam.world_from_pixel(),
        camera: [stage.cam.position[0], stage.cam.position[1], stage.cam.position[2], 1.0],
        light_dir: [[light.sun[0], light.sun[1], light.sun[2], 0.0], [light.fill[0], light.fill[1], light.fill[2], 0.0]],
        light_color: [[light.sun_color[0], light.sun_color[1], light.sun_color[2], 0.0], [light.fill_color[0], light.fill_color[1], light.fill_color[2], 0.0]],
        ambient: [light.ambient[0], light.ambient[1], light.ambient[2], 0.0],
        sky: [light.sky[0], light.sky[1], light.sky[2], 0.0],
        mode: [view.is_some() as u32, debug, 0, 0],
    };
    gpu.rt.write_buffer(stage.demo_buf, 0, bytemuck::bytes_of(&demo));
    let lights = light.rt();
    let mut ms = 0.0;
    let size = stage.cam.size;
    let mut view = view;
    // Warm-up frame (pipeline compilation, first BLAS builds), then timed.
    for pass in 0..2 {
        let count = if pass == 0 { 1 } else { frames };
        let t = Instant::now();
        for _ in 0..count {
            if let Some(view) = view.as_deref_mut() {
                submit(scene, built, stress);
                scene.build(&mut gpu.rt);
                view.render(
                    &mut gpu.rt,
                    scene,
                    &RtFrameInput {
                        depth: stage.depth,
                        normal_rough: stage.normal,
                        motion: None,
                        world_from_pixel: stage.cam.world_from_pixel(),
                        prev_pixel_from_world: stage.cam.pixel_from_world(),
                        camera_position: stage.cam.position,
                        depth_clear: 1.0,
                        motion_scale: 1.0,
                        lights: &lights,
                        ambient: light.sky,
                        room: None,
                        reset_history: false,
                    },
                );
            }
            gpu.submit();
        }
        gpu.finish();
        if pass == 1 {
            ms = t.elapsed().as_secs_f64() * 1000.0 / count.max(1) as f64;
        }
    }
    // Composite to a picture.
    let empty = texture(gpu, [1, 1], Format::Rgba16Float, None);
    let empty8 = texture(gpu, [1, 1], Format::Rgba8Unorm, None);
    let outputs = view.as_deref().map(|v| v.outputs());
    let t = |binding, image| Bind::new(0, binding, Res::Texture(image));
    let binds = [
        Bind::new(0, 0, uniform(stage.demo_buf, DEMO_SIZE)),
        t(1, stage.depth),
        t(2, stage.normal),
        t(3, stage.albedo),
        t(4, stage.emissive),
        t(5, stage.misc),
        t(6, outputs.map_or(empty8, |o| o.visibility)),
        t(7, outputs.map_or(empty, |o| o.irradiance)),
        t(8, outputs.map_or(empty, |o| o.reflection)),
        Bind::new(0, 9, Res::StorageImage(stage.out)),
    ];
    gpu.rt.dispatch(stage.composite, &binds, [size[0].div_ceil(8), size[1].div_ceil(8), 1]);
    let picture = read_rgba8(gpu, stage.out);
    gpu.rt.destroy_image(empty);
    gpu.rt.destroy_image(empty8);
    (picture, ms)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let out = PathBuf::from(arg("--out").unwrap_or_else(|| "rt-demo".into()));
    let size: [u32; 2] = arg("--size").and_then(|s| s.split_once('x').map(|(w, h)| [w.parse().unwrap_or(1280), h.parse().unwrap_or(720)])).unwrap_or([1280, 720]);
    let frames: u32 = arg("--frames").and_then(|s| s.parse().ok()).unwrap_or(48);
    let bench = args.iter().any(|a| a == "--bench");
    let stress = if args.iter().any(|a| a == "--stress") { stress_meshes() } else { Vec::new() };
    std::fs::create_dir_all(&out).expect("output folder");

    let Some(mut gpu) = gpu() else {
        eprintln!("no adapter with ray queries; nothing drawn");
        std::process::exit(2);
    };
    eprintln!("GPU: {}", gpu.name);
    if args.iter().any(|a| a == "--pt") {
        pt_demo::run(&mut gpu.rt, &out, size, frames);
        return;
    }
    eprintln!("Mega Geometry extensions in this driver: clusters {}, partitioned top level {}", gpu.mega.clusters, gpu.mega.partitioned_tlas);
    if args.iter().any(|a| a == "--lod") {
        lod_bench(&mut gpu, &out);
    }
    let mats = materials();
    let albedo = paving(256);
    let maps = Maps { size: 256, derived: pbr::derive_maps(256, 256, &albedo, DeriveOptions { normal_strength: 5.0, ..Default::default() }), albedo };
    let built = build_scene();
    let light = Lighting {
        sun: pbr::normalize([-0.55, 0.42, 0.5]),
        fill: pbr::normalize([0.5, 0.6, 0.3]),
        sun_color: [4.2, 3.6, 2.8],
        fill_color: [0.25, 0.32, 0.45],
        ambient: [0.32, 0.36, 0.44],
        sky: [0.45, 0.6, 0.85],
    };

    let mut scene = RtScene::new();
    for (i, m) in mats.iter().enumerate() {
        let img = (i as u32 == FLOOR).then_some(AlbedoImage { width: 256, height: 256, rgba: &maps.albedo });
        scene.set_material(PbrId(i as u32), m, img);
    }

    eprintln!("picture at {}x{}, {frames} frames per preset", size[0], size[1]);
    let st = stage(&mut gpu, &built, &mats, &maps, &light, size);
    let (off, _) = run(&mut gpu, &mut scene, None, &st, &built, &stress, &light, 1, 0);
    save_png(&out.join("rt-off.png"), size, &off);
    let mut pictures = vec![("off", off)];
    for (name, q) in [("shadows", RtQuality::Shadows), ("high", RtQuality::High), ("ultra", RtQuality::Ultra)] {
        let mut view = RtView::new(&mut gpu.rt, size, demo_settings(q));
        let (img, ms) = run(&mut gpu, &mut scene, Some(&mut view), &st, &built, &stress, &light, frames, 0);
        save_png(&out.join(format!("rt-{name}.png")), size, &img);
        eprintln!("  {name}: {ms:.2} ms per frame");
        if q == RtQuality::Ultra {
            for (debug, label) in [(1, "shadow"), (2, "ao"), (3, "bounce"), (4, "reflection")] {
                let (dbg, _) = run(&mut gpu, &mut scene, Some(&mut view), &st, &built, &stress, &light, 1, debug);
                save_png(&out.join(format!("buffer-{label}.png")), size, &dbg);
            }
        }
        view.destroy(&mut gpu.rt);
        pictures.push((name, img));
    }
    st.destroy(&mut gpu);
    // off | ultra, side by side.
    let (a, b) = (&pictures[0].1, &pictures[3].1);
    let mut both = Vec::with_capacity(a.len() * 2);
    for y in 0..size[1] as usize {
        let row = y * size[0] as usize * 4..(y + 1) * size[0] as usize * 4;
        both.extend_from_slice(&a[row.clone()]);
        both.extend_from_slice(&b[row]);
    }
    save_png(&out.join("compare.png"), [size[0] * 2, size[1]], &both);
    let s = scene.stats();
    eprintln!("scene: {} static meshes, {} dynamic, {} instances, {} triangles", s.static_meshes, s.dynamic_meshes, s.instances, s.triangles);

    if bench {
        let mut table = format!("GPU: {}\n\nScene: {} triangles in {} instances; {} BLAS rebuilt every frame.\n\n| resolution | shadows | medium | high | ultra |\n|---|---:|---:|---:|---:|\n", gpu.name, s.triangles, s.instances, s.dynamic_meshes);
        for res in [[1920u32, 1080u32], [2560, 1440], [3840, 2160]] {
            let st = stage(&mut gpu, &built, &mats, &maps, &light, res);
            let mut row = format!("| {}x{} |", res[0], res[1]);
            for q in [RtQuality::Shadows, RtQuality::Medium, RtQuality::High, RtQuality::Ultra] {
                let mut view = RtView::new(&mut gpu.rt, res, demo_settings(q));
                let (_, ms) = run(&mut gpu, &mut scene, Some(&mut view), &st, &built, &stress, &light, 120, 0);
                view.destroy(&mut gpu.rt);
                row += &format!(" {ms:.2} ms |");
            }
            st.destroy(&mut gpu);
            eprintln!("{row}");
            table += &row;
            table.push('\n');
        }
        std::fs::write(out.join("bench.md"), table).expect("bench.md");
    }
    scene.destroy(&mut gpu.rt);
    gpu.finish();
    if gpu.rt.validation_errors() > 0 {
        eprintln!("{} Vulkan validation errors", gpu.rt.validation_errors());
    }
    eprintln!("wrote {}", out.display());
}

/// The presets with distances set for this scene's scale (metres).
fn demo_settings(q: RtQuality) -> RtSettings {
    RtSettings { ao_radius: 1.6, max_distance: 400.0, bias: 0.004, ..RtSettings::preset(q) }
}

// ------------------------------------------------------------- --pt

/// A game-style frame through `GameRt` with path tracing on.
mod pt_demo {
    use std::path::Path;

    use sor_native::items::{
        Blend, Camera, Material, MeshKey, ModelDraw, ModelLights, ModelMesh, ModelProgram, ModelSet, ModelVertex, PartKey, StageDraw, StageLights,
        StageMesh, StageProgram, StageSet, StageVertex, TargetKey, TexRef,
    };
    use sor_native::rt::game::{GameRt, RtTarget};
    use sor_native::rt::gpu::{Format, ImageDesc, ImageUsage, RtGpu};
    use sor_native::rt::reference::f16_to_f32;
    use sor_native::rt::PtSettings;
    use sor_native_rhi::rt_vk::RtVk;

    const SAND: u64 = 1;
    const STONE: u64 = 2;
    const MARBLE: u64 = 3;
    const RED: u64 = 4;
    const BRONZE: u64 = 5;
    const IDENTITY: [[f32; 4]; 4] = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

    fn hash(x: u32, y: u32, s: u32) -> f32 {
        let mut h = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263)).wrapping_add(s.wrapping_mul(2246822519));
        h = (h ^ (h >> 13)).wrapping_mul(1274126177);
        ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
    }

    /// 64 x 64 PS2-style texels (alpha 0x80).
    fn texture(id: u64) -> Vec<u8> {
        let mut out = Vec::with_capacity(64 * 64 * 4);
        for y in 0..64u32 {
            for x in 0..64u32 {
                let n = hash(x, y, id as u32);
                let b = hash(x / 4, y / 4, id as u32 + 9);
                let c: [f32; 3] = match id {
                    SAND => {
                        let k = 0.85 + 0.1 * n + 0.08 * b;
                        [0.80 * k, 0.68 * k, 0.48 * k]
                    }
                    STONE => {
                        let mortar = x % 32 < 2 || (y % 16) < 2;
                        let k = if mortar { 0.55 } else { 0.8 + 0.15 * hash((x + if (y / 16) % 2 == 1 { 16 } else { 0 }) / 32, y / 16, 3) + 0.06 * n };
                        [0.70 * k, 0.66 * k, 0.60 * k]
                    }
                    MARBLE => {
                        let v = 0.9 + 0.08 * ((x as f32 * 0.3 + y as f32 * 0.17 + 4.0 * b).sin());
                        [0.92 * v, 0.90 * v, 0.86 * v]
                    }
                    RED => [0.62 * (0.9 + 0.1 * n), 0.08, 0.06],
                    _ => [0.80 * (0.9 + 0.1 * n), 0.55 * (0.9 + 0.1 * n), 0.25],
                };
                out.extend_from_slice(&[(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 0x80]);
            }
        }
        out
    }

    /// Baked vertex light (PS2 scale, 0x80 = 1): darker toward the arena
    /// wall and near the ground of walls and pillars.
    fn bake(p: [f32; 3]) -> u8 {
        let r = (p[0] * p[0] + p[2] * p[2]).sqrt();
        let k = 0.55 + 0.35 * (1.0 - (r / 260.0).clamp(0.0, 1.0)) + 0.1 * (p[1] / 80.0).clamp(0.0, 1.0);
        (k * 128.0).min(128.0) as u8
    }

    fn sv(p: [f32; 3], uv: [u16; 2], restart: bool) -> StageVertex {
        let b = bake(p);
        StageVertex { pos: p, uv, rgbf: [b, b, ((b as f32) * 0.95) as u8, if restart { 2 } else { 0 }] }
    }

    /// A quad as a restarted strip: corners a, b, c, d (a-b one edge, c-d
    /// the opposite), texture repeated `rep` times.
    fn quad(out: &mut Vec<StageVertex>, a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3], rep: [f32; 2]) {
        let uv = |u: f32, v: f32| [(u * rep[0] * 4096.0) as u16, (v * rep[1] * 4096.0) as u16];
        out.extend([sv(a, uv(0.0, 0.0), true), sv(b, uv(1.0, 0.0), true), sv(c, uv(0.0, 1.0), false), sv(d, uv(1.0, 1.0), false)]);
    }

    /// An axis-aligned box's sides and top.
    fn boxy(out: &mut Vec<StageVertex>, lo: [f32; 3], hi: [f32; 3]) {
        let [x0, y0, z0] = lo;
        let [x1, y1, z1] = hi;
        let rep = [((x1 - x0).max(z1 - z0) / 40.0).max(1.0), ((y1 - y0) / 40.0).max(1.0)];
        quad(out, [x0, y0, z0], [x1, y0, z0], [x0, y1, z0], [x1, y1, z0], rep);
        quad(out, [x0, y0, z1], [x1, y0, z1], [x0, y1, z1], [x1, y1, z1], rep);
        quad(out, [x0, y0, z0], [x0, y0, z1], [x0, y1, z0], [x0, y1, z1], rep);
        quad(out, [x1, y0, z0], [x1, y0, z1], [x1, y1, z0], [x1, y1, z1], rep);
        quad(out, [x0, y1, z0], [x1, y1, z0], [x0, y1, z1], [x1, y1, z1], [rep[0], rep[0]]);
        quad(out, [x0, y0, z0], [x1, y0, z0], [x0, y0, z1], [x1, y0, z1], [rep[0], rep[0]]);
    }

    /// The camera's screen matrix (GS pixels around 2048, Z24 depth 10 / w).
    fn camera(eye: [f32; 3], at: [f32; 3], f: f32, size: [u32; 2]) -> Camera {
        let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let norm = |a: [f32; 3]| {
            let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
            [a[0] / l, a[1] / l, a[2] / l]
        };
        let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let fw = norm(sub(at, eye));
        let r = norm(cross([0.0, 1.0, 0.0], fw));
        let u = cross(fw, r);
        let row0: [f32; 3] = std::array::from_fn(|k| f * r[k] + 2048.0 * fw[k]);
        let row1: [f32; 3] = std::array::from_fn(|k| -f * u[k] + 2048.0 * fw[k]);
        let b = 10.0 * 16_777_216.0f32;
        let ws = [
            [row0[0], row1[0], 0.0, fw[0]],
            [row0[1], row1[1], 0.0, fw[1]],
            [row0[2], row1[2], 0.0, fw[2]],
            [-dot(row0, eye), -dot(row1, eye), b, -dot(fw, eye)],
        ];
        Camera { ws, offset: [2048.0 - size[0] as f32 / 2.0, 2048.0 - size[1] as f32 / 2.0], ..Default::default() }
    }

    fn material(tex: u64) -> Material {
        Material { texture: Some(TexRef::Native(tex)), blend: Blend::Opaque, ..Default::default() }
    }

    fn target_key() -> TargetKey {
        TargetKey { fbp: 0, fbw: 1, psm: 0, zbuf: Some((0x100, 0x31)) }
    }

    /// A "character": a box body and head as one skinned model in world
    /// space, standing at `at`.
    fn character(at: [f32; 3]) -> ModelMesh {
        let mut vertices = Vec::new();
        let mut batches = Vec::new();
        let mut face = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3], n: [f32; 3]| {
            let v = |p: [f32; 3], uv: [u16; 2], restart: bool| ModelVertex { pos: p, mat_a: 0, normal: n, mat_b: 0, uv, h: if restart { 1 << 11 } else { 0 } };
            vertices.extend([v(a, [0, 0], true), v(b, [4096, 0], true), v(c, [0, 4096], false), v(d, [4096, 4096], false)]);
            batches.push(4);
        };
        for (lo, hi) in [([-8.0, 0.0, -5.0], [8.0, 34.0, 5.0]), ([-4.0, 34.0, -4.0], [4.0, 43.0, 4.0])] {
            let lo = [at[0] + lo[0], at[1] + lo[1], at[2] + lo[2]];
            let hi = [at[0] + hi[0], at[1] + hi[1], at[2] + hi[2]];
            let [x0, y0, z0] = lo;
            let [x1, y1, z1] = hi;
            face([x0, y0, z0], [x1, y0, z0], [x0, y1, z0], [x1, y1, z0], [0.0, 0.0, -1.0]);
            face([x0, y0, z1], [x1, y0, z1], [x0, y1, z1], [x1, y1, z1], [0.0, 0.0, 1.0]);
            face([x0, y0, z0], [x0, y0, z1], [x0, y1, z0], [x0, y1, z1], [-1.0, 0.0, 0.0]);
            face([x1, y0, z0], [x1, y0, z1], [x1, y1, z0], [x1, y1, z1], [1.0, 0.0, 0.0]);
            face([x0, y1, z0], [x1, y1, z0], [x0, y1, z1], [x1, y1, z1], [0.0, 1.0, 0.0]);
        }
        ModelMesh { vertices, batches }
    }

    struct Scene {
        stage: StageSet,
        models: ModelSet,
        stage_meshes: Vec<(MeshKey, StageMesh)>,
        model_meshes: Vec<(MeshKey, ModelMesh)>,
    }

    fn scene(cam: Camera) -> Scene {
        // Part 0: the sand floor, pillars and an arch (stone and marble).
        let mut sand = Vec::new();
        let n = 6;
        for j in 0..n {
            for i in 0..n {
                let (x0, z0) = (-300.0 + 600.0 * i as f32 / n as f32, -300.0 + 600.0 * j as f32 / n as f32);
                let (x1, z1) = (x0 + 600.0 / n as f32, z0 + 600.0 / n as f32);
                quad(&mut sand, [x0, 0.0, z0], [x1, 0.0, z0], [x0, 0.0, z1], [x1, 0.0, z1], [2.0, 2.0]);
            }
        }
        let mut stone = Vec::new();
        for &(x, z) in &[(-90.0f32, 40.0f32), (90.0, 40.0), (-90.0, 150.0), (90.0, 150.0)] {
            boxy(&mut stone, [x - 10.0, 0.0, z - 10.0], [x + 10.0, 70.0, z + 10.0]);
        }
        let mut marble = Vec::new();
        boxy(&mut marble, [-100.0, 70.0, 30.0], [100.0, 82.0, 50.0]);
        boxy(&mut marble, [-30.0, 0.0, 90.0], [30.0, 12.0, 120.0]);
        let mut verts = sand.clone();
        verts.extend(&stone);
        verts.extend(&marble);
        let part0 = StageMesh { vertices: verts, groups: vec![sand.len() as u32, stone.len() as u32, marble.len() as u32] };

        // Parts 1 and 2: the arena wall, two half rings, each lit (stage[2])
        // by four torches.
        let mut walls = Vec::new();
        let mut draws = Vec::new();
        let key0 = MeshKey { addr: 0x1000, generation: 1 };
        draws.push(StageDraw {
            part: PartKey { instance: 1, part: 0 },
            mesh: key0,
            program: StageProgram::Prelit,
            camera: cam,
            lights: StageLights::default(),
            alpha: 0x80,
            groups: vec![material(SAND), material(STONE), material(MARBLE)],
            target: target_key(),
            clip: false,
        });
        for half in 0..2u32 {
            let mut v = Vec::new();
            let segs = 12;
            for s in 0..segs {
                let a0 = std::f32::consts::PI * (half as f32 + s as f32 / segs as f32);
                let a1 = std::f32::consts::PI * (half as f32 + (s + 1) as f32 / segs as f32);
                let (r, h) = (250.0, 90.0);
                let p = |a: f32, y: f32| [r * a.cos(), y, r * a.sin()];
                quad(&mut v, p(a0, 0.0), p(a1, 0.0), p(a0, h), p(a1, h), [2.0, 2.0]);
            }
            let mut lights = StageLights::default();
            for k in 0..4usize {
                let a = std::f32::consts::PI * (half as f32 + (k as f32 + 0.5) / 4.0);
                let (x, z) = (232.0 * a.cos(), 232.0 * a.sin());
                (lights.lv[0][k], lights.lv[1][k], lights.lv[2][k], lights.lv[3][k]) = (x, 50.0, z, 1.0 / (130.0 * 130.0));
                lights.lc[k] = [1.0, 0.55, 0.2, 0.0];
            }
            let key = MeshKey { addr: 0x2000 + half * 0x100, generation: 1 };
            walls.push((key, StageMesh { groups: vec![v.len() as u32], vertices: v }));
            draws.push(StageDraw {
                part: PartKey { instance: 1, part: 1 + half },
                mesh: key,
                program: StageProgram::Lit,
                camera: cam,
                lights,
                alpha: 0x80,
                groups: vec![material(STONE)],
                target: target_key(),
                clip: false,
            });
        }
        let mut stage_meshes = vec![(key0, part0)];
        stage_meshes.extend(walls);

        // Three characters, lit by the game's sun and a fill light.
        let mut lv = [[0.0f32; 4]; 4];
        let mut lc = [[0.0f32; 4]; 4];
        let sun = { let s = [-0.45f32, 0.75, 0.48]; let l = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt(); [s[0] / l, s[1] / l, s[2] / l] };
        (lv[0][0], lv[1][0], lv[2][0]) = (sun[0], sun[1], sun[2]);
        lc[0] = [128.0, 120.0, 104.0, 0.0];
        (lv[0][1], lv[1][1], lv[2][1]) = (0.6, 0.3, -0.74);
        lc[1] = [24.0, 28.0, 36.0, 0.0];
        lv[3][3] = 1.0;
        lc[3] = [40.0, 44.0, 52.0, 0.0];
        let mut model_meshes = Vec::new();
        let mut mdraws = Vec::new();
        for (i, (at, tex)) in [([-40.0f32, 0.0, 70.0], RED), ([30.0, 0.0, 20.0], BRONZE), ([5.0, 12.0, 105.0], RED)].into_iter().enumerate() {
            let key = MeshKey { addr: 0x9000 + i as u32 * 0x100, generation: 1 };
            model_meshes.push((key, character(at)));
            mdraws.push(ModelDraw {
                part: PartKey { instance: 10 + i as u32, part: 0 },
                mesh: key,
                program: ModelProgram::World,
                joints: vec![IDENTITY; 2].into(),
                camera: cam,
                lights: ModelLights { lv, lc },
                alpha: 0x80,
                material: material(tex),
                target: target_key(),
            });
        }
        Scene { stage: StageSet { instance: 1, draws }, models: ModelSet { instance: 2, draws: mdraws }, stage_meshes, model_meshes }
    }

    fn save(path: &Path, size: [u32; 2], rgba: &[u8]) {
        // Opaque: the game's target keeps the PS2's alpha (0x80).
        let rgba: Vec<u8> = rgba.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2], 255]).collect();
        super::save_png(path, size, &rgba);
        eprintln!("wrote {}", path.display());
    }

    fn tonemap_png(gpu: &mut RtVk, image: sor_native::rt::gpu::Image, exposure: f32) -> Vec<u8> {
        let b = gpu.read_image(image).expect("read-back");
        b.chunks_exact(8)
            .flat_map(|c| {
                let v = |k: usize| f16_to_f32(u16::from_le_bytes([c[2 * k], c[2 * k + 1]])) * exposure;
                let t = |x: f32| {
                    let x = x.max(0.0);
                    let y = if x > 0.8 { 0.8 + 0.2 * ((x - 0.8) / 0.2) / (1.0 + (x - 0.8) / 0.2) } else { x };
                    (y.powf(1.0 / 2.2) * 255.0).round().clamp(0.0, 255.0) as u8
                };
                [t(v(0)), t(v(1)), t(v(2)), 255]
            })
            .collect()
    }

    /// Draws `frames` frames with `settings` and returns the composited
    /// picture.
    fn draw(gpu: &mut RtVk, sc: &Scene, size: [u32; 2], frames: u32, settings: PtSettings, keep: bool) -> (Vec<u8>, Option<GameRt>, [sor_native::rt::gpu::Image; 2]) {
        let usage = ImageUsage { sampled: true, storage: false, target: true };
        let color = gpu.create_image(&ImageDesc { label: "game colour", width: size[0], height: size[1], layers: 1, format: Format::Rgba8Unorm, usage });
        let depth = gpu.create_image(&ImageDesc { label: "game depth", width: size[0], height: size[1], layers: 1, format: Format::Depth32Float, usage });
        // The game's own picture: a sky gradient where nothing is drawn
        // (the path tracer replaces every pixel its prepass draws).
        let sky: Vec<u8> = (0..size[1])
            .flat_map(|y| {
                let t = y as f32 / size[1] as f32;
                (0..size[0]).flat_map(move |_| [(110.0 + 60.0 * t) as u8, (150.0 + 50.0 * t) as u8, (205.0 + 30.0 * t) as u8, 0x80])
            })
            .collect();
        gpu.write_image(depth, 0, &vec![0u8; (size[0] * size[1] * 4) as usize]);
        let mut rt = GameRt::new(gpu, Format::Rgba8Unorm);
        for id in [SAND, STONE, MARBLE, RED, BRONZE] {
            rt.add_texture(id, 64, 64, &texture(id));
        }
        for (k, m) in &sc.stage_meshes {
            rt.add_stage_mesh(*k, m);
        }
        for (k, m) in &sc.model_meshes {
            rt.add_model_mesh(*k, m);
        }
        rt.set_path_tracing(true);
        rt.pt_settings = settings;
        let target = RtTarget { color, depth, gs_size: [size[0] as f32, size[1] as f32], zpsm: 0x31, rows: 0 };
        gpu.set_timers(true);
        let _ = gpu.take_times();
        let t0 = std::time::Instant::now();
        for _ in 0..frames {
            gpu.write_image(color, 0, &sky);
            rt.add_stage(&sc.stage);
            rt.add_models(&sc.models);
            assert!(rt.render(gpu, &target), "nothing traced");
            gpu.flush();
        }
        let out = gpu.read_image(color).expect("read-back");
        let wall = t0.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        if let Some(t) = gpu.take_times() {
            let parts: Vec<String> = t.iter().map(|(n, ms)| format!("{n} {ms:.2}")).collect();
            eprintln!("  gpu ms per frame: {} ({wall:.1} ms wall per frame incl. submit); {:?}", parts.join(", "), rt.stats);
        }
        gpu.set_timers(false);
        if keep {
            (out, Some(rt), [color, depth])
        } else {
            rt.destroy(gpu);
            gpu.destroy_image(color);
            gpu.destroy_image(depth);
            (out, None, [color, depth])
        }
    }

    pub fn run(gpu: &mut RtVk, out: &Path, size: [u32; 2], frames: u32) {
        let f = size[0] as f32 / 2.0 / 35f32.to_radians().tan();
        let cam = camera([-20.0, 95.0, -235.0], [0.0, 25.0, 70.0], f, size);
        let sc = scene(cam);
        let base = PtSettings::default();
        eprintln!("path tracing at {}x{}, {frames} frames", size[0], size[1]);
        eprintln!("default settings ({:.1} rays per pixel):", base.rays_per_pixel());
        let (pic, rt, imgs) = draw(gpu, &sc, size, frames, base, true);
        save(&out.join("pt.png"), size, &pic);
        let mut rt = rt.expect("kept");
        let v = rt.pt_view_outputs().expect("outputs");
        let noisy = tonemap_png(gpu, v.color, base.exposure);
        let mean = |gpu: &mut RtVk, img: sor_native::rt::gpu::Image| {
            let b = gpu.read_image(img).expect("read-back");
            let px: Vec<[f32; 3]> = b.chunks_exact(8).map(|c| std::array::from_fn(|k| f16_to_f32(u16::from_le_bytes([c[2 * k], c[2 * k + 1]])))).collect();
            let n = px.len() as f32;
            let m: [f32; 3] = std::array::from_fn(|k| px.iter().map(|p| p[k]).sum::<f32>() / n);
            let max = px.iter().map(|p| p[0].max(p[1]).max(p[2])).fold(0.0f32, f32::max);
            (m, max)
        };
        for (name, img) in [("noisy colour", v.color), ("final colour", v.final_color), ("diffuse illumination", v.diffuse_illumination), ("specular illumination", v.specular_illumination)] {
            let (m, max) = mean(gpu, img);
            eprintln!("  {name}: mean {:.3} {:.3} {:.3}, max {max:.2}", m[0], m[1], m[2]);
        }
        save(&out.join("pt-noisy.png"), size, &noisy);
        if std::env::var_os("SOR_PT_DEMO_DEBUG").is_some() {
            let fin = tonemap_png(gpu, v.final_color, base.exposure);
            save(&out.join("pt-final-cpu.png"), size, &fin);
        }
        let alb = gpu.read_image(v.diffuse_albedo).expect("read-back");
        let alb: Vec<u8> = alb.chunks_exact(8).flat_map(|c| {
            let g = |k: usize| f16_to_f32(u16::from_le_bytes([c[2 * k], c[2 * k + 1]]));
            let e = |x: f32| (x.max(0.0).powf(1.0 / 2.2) * 255.0).min(255.0) as u8;
            [e(g(0)), e(g(1)), e(g(2)), 255]
        }).collect();
        save(&out.join("pt-albedo.png"), size, &alb);
        let nb = gpu.read_image(v.normal_roughness).expect("read-back");
        let nrm: Vec<u8> = nb.chunks_exact(8).flat_map(|c| {
            let g = |k: usize| f16_to_f32(u16::from_le_bytes([c[2 * k], c[2 * k + 1]]));
            let e = |x: f32| ((x * 0.5 + 0.5) * 255.0).clamp(0.0, 255.0) as u8;
            [e(g(0)), e(g(1)), e(g(2)), 255]
        }).collect();
        save(&out.join("pt-normal.png"), size, &nrm);
        rt.destroy(gpu);
        for i in imgs {
            gpu.destroy_image(i);
        }
        eprintln!("no baked fill:");
        let (pic, _, _) = draw(gpu, &sc, size, frames, PtSettings { fill: 0.0, ..base }, false);
        save(&out.join("pt-nofill.png"), size, &pic);
        eprintln!("two bounces:");
        let (pic, _, _) = draw(gpu, &sc, size, frames, PtSettings { bounces: 2, ..base }, false);
        save(&out.join("pt-2bounce.png"), size, &pic);
        gpu.flush();
    }
}
