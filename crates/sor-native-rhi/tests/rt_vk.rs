//! The Vulkan ray tracing backend on whatever device is here (lavapipe in
//! CI), with the validation layer on: acceleration structures and ray
//! queries, raster passes, staged writes, and the real RT shaders compile.

use rhi_vk::Options;
use sor_native::rt::gpu::*;
use sor_native_rhi::rt_vk::RtVk;

fn gpu() -> Option<RtVk> {
    match RtVk::standalone_with(&Options { validation: true, ..Default::default() }) {
        Ok(g) => Some(g),
        Err(e) => {
            eprintln!("skipped: no Vulkan device ({e})");
            None
        }
    }
}

fn floats(bytes: &[u8]) -> Vec<f32> {
    bytes.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

fn f16_to_f32(h: u16) -> f32 {
    let s = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let e = ((h >> 10) & 0x1f) as i32;
    let m = (h & 0x3ff) as f32;
    s * match e {
        0 => m * 2f32.powi(-24),
        31 => f32::INFINITY,
        _ => (1.0 + m / 1024.0) * 2f32.powi(e - 15),
    }
}

fn bytes_f32(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

fn bytes_u32(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

const SIZE: u32 = 8;

const TRACE: &str = r#"
enable wgpu_ray_query;
@group(0) @binding(0) var tlas: acceleration_structure;
@group(0) @binding(1) var out_img: texture_storage_2d<rgba32float, write>;

fn shoot(p: vec2<f32>, mask: u32) -> vec2<f32> {
    var rq: ray_query;
    rayQueryInitialize(&rq, tlas, RayDesc(0u, mask, 0.0, 100.0, vec3<f32>(p, 10.0), vec3<f32>(0.0, 0.0, -1.0)));
    while rayQueryProceed(&rq) {}
    let h = rayQueryGetCommittedIntersection(&rq);
    if h.kind == RAY_QUERY_INTERSECTION_NONE {
        return vec2<f32>(-1.0, 0.0);
    }
    return vec2<f32>(f32(h.instance_custom_data), h.t);
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<f32>(id.xy) + 0.5;
    let a = shoot(p, 0xFFu);
    let b = shoot(p, 2u);
    let c = shoot(p, 4u);
    textureStore(out_img, vec2<i32>(id.xy), vec4<f32>(a.x, a.y, b.x, c.x));
}
"#;

struct Scene {
    verts: Buffer,
    idx: Buffer,
    blas: Blas,
    tlas: Tlas,
    out: Image,
    pipe: Pipeline,
}

/// One triangle (0,0)-(2,0)-(0,2) at local z = `z`.
fn triangle(z: f32) -> Vec<u8> {
    bytes_f32(&[0.0, 0.0, z, 2.0, 0.0, z, 0.0, 2.0, z])
}

fn scene(g: &mut RtVk, z: f32) -> Scene {
    let verts = g.create_buffer("verts", 36, BufferUsage::GEOMETRY);
    let idx = g.create_buffer("idx", 12, BufferUsage::GEOMETRY);
    g.write_buffer(verts, 0, &triangle(z));
    g.write_buffer(idx, 0, &bytes_u32(&[0, 1, 2]));
    let blas = g.create_blas(&BlasDesc { vertex_count: 3, index_count: 3, opaque: true, fast_build: true, refit: false, micromap: None });
    let tlas = g.create_tlas(4);
    let out = g.create_image(&ImageDesc {
        label: "out",
        width: SIZE,
        height: SIZE,
        layers: 1,
        format: Format::Rgba32Float,
        usage: ImageUsage { sampled: false, storage: true, target: false },
    });
    let pipe = g.compute_pipeline("trace test", TRACE, "main");
    Scene { verts, idx, blas, tlas, out, pipe }
}

fn trace(g: &mut RtVk, s: &Scene, instances: &[TlasInstance]) -> Vec<f32> {
    let build = BlasBuild { blas: s.blas, vertices: s.verts, first_vertex: 0, vertex_stride: 12, indices: s.idx, first_index: 0, update: false };
    g.build_acceleration_structures(&[build], s.tlas, instances);
    g.dispatch(s.pipe, &[Bind::new(0, 0, Res::Tlas(s.tlas)), Bind::new(0, 1, Res::StorageImage(s.out))], [1, 1, 1]);
    floats(&g.read_image(s.out).expect("standalone read-back"))
}

/// Covers pixel centres with x + y < 8.5, at world z 2 + local z.
const A: [f32; 12] = [4.25, 0.0, 0.0, 0.0, 0.0, 4.25, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0];
/// Covers the whole grid, at world z -3.
const B: [f32; 12] = [100.0, 0.0, 0.0, -1.0, 0.0, 100.0, 0.0, -1.0, 0.0, 0.0, 1.0, -3.0];

#[test]
fn tlas_two_instances_masks() {
    let Some(mut g) = gpu() else { return };
    assert!(g.ray_tracing(), "device has no ray query");
    let s = scene(&mut g, 0.0);
    let inst = [
        TlasInstance { blas: s.blas, transform: A, custom_index: 7, mask: 1, cutout: false },
        TlasInstance { blas: s.blas, transform: B, custom_index: 42, mask: 2, cutout: false },
    ];
    let px = trace(&mut g, &s, &inst);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let p = &px[((y * SIZE + x) * 4) as usize..][..4];
            let in_a = (x + y + 1) as f32 + 0.0 < 8.5;
            let (id, t) = if in_a { (7.0, 8.0) } else { (42.0, 13.0) };
            assert_eq!(p[0], id, "pixel {x},{y}: {p:?}");
            assert!((p[1] - t).abs() < 1e-4, "pixel {x},{y}: {p:?}");
            assert_eq!(p[2], 42.0, "mask 2 at {x},{y}: {p:?}");
            assert_eq!(p[3], -1.0, "mask 4 at {x},{y}: {p:?}");
        }
    }
    assert_eq!(g.validation_errors(), 0);
}

#[test]
fn blas_rebuilt_with_moved_vertices() {
    let Some(mut g) = gpu() else { return };
    let s = scene(&mut g, 0.0);
    let inst = [TlasInstance { blas: s.blas, transform: A, custom_index: 5, mask: 0xff, cutout: false }];
    let first = trace(&mut g, &s, &inst);
    assert_eq!(first[0], 5.0);
    assert!((first[1] - 8.0).abs() < 1e-4, "{:?}", &first[..4]);
    // Second frame: the vertices move 3 down (world z -1).
    g.write_buffer(s.verts, 0, &triangle(-3.0));
    let second = trace(&mut g, &s, &inst);
    assert_eq!(second[0], 5.0);
    assert!((second[1] - 11.0).abs() < 1e-4, "{:?}", &second[..4]);
    // A pixel outside the triangle misses in both.
    let last = ((SIZE * SIZE - 1) * 4) as usize;
    assert_eq!(second[last], -1.0);
    // Destroy and rebuild a new one in the same backend (deferred frees).
    g.destroy_blas(s.blas);
    let blas2 = g.create_blas(&BlasDesc { vertex_count: 3, index_count: 3, opaque: true, fast_build: false, refit: false, micromap: None });
    let s2 = Scene { blas: blas2, ..s };
    let third = trace(&mut g, &s2, &[TlasInstance { blas: blas2, transform: A, custom_index: 9, mask: 0xff, cutout: false }]);
    assert_eq!(third[0], 9.0);
    assert!((third[1] - 11.0).abs() < 1e-4);
    assert_eq!(g.validation_errors(), 0);
}

const RASTER: &str = r#"
struct D { color: vec4<f32>, z: vec4<f32> }
@group(0) @binding(0) var<uniform> d: D;
struct O { @location(0) c: vec4<f32>, @location(1) n: vec4<f32> }
@vertex
fn vs(@location(0) p: vec3<f32>) -> @builtin(position) vec4<f32> {
    return vec4<f32>(p.xy, d.z.x, 1.0);
}
@fragment
fn fs() -> O {
    return O(d.color, vec4<f32>(d.z.x, 0.5, 0.25, 1.0));
}

@group(0) @binding(1) var t1: texture_2d<f32>;
@group(0) @binding(2) var dep: texture_depth_2d;
@vertex
fn vs_full(@builtin(vertex_index) v: u32) -> @builtin(position) vec4<f32> {
    let x = f32((v << 1u) & 2u);
    let y = f32(v & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}
@fragment
fn fs_comp(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy);
    return vec4<f32>(textureLoad(t1, p, 0).x, textureLoad(dep, p, 0), 1.0, 0.0);
}
"#;

#[test]
fn raster_depth_greater_two_targets_then_rgb_only() {
    let Some(mut g) = gpu() else { return };
    let target = |g: &mut RtVk, label, format| {
        g.create_image(&ImageDesc {
            label,
            width: SIZE,
            height: SIZE,
            layers: 1,
            format,
            usage: ImageUsage { sampled: true, storage: false, target: true },
        })
    };
    let c0 = target(&mut g, "c0", Format::Rgba8Unorm);
    let c1 = target(&mut g, "c1", Format::Rgba16Float);
    let depth = target(&mut g, "depth", Format::Depth32Float);
    let out = target(&mut g, "out", Format::Rgba8Unorm);

    let pre = g.raster_pipeline(&RasterDesc {
        label: "pre",
        wgsl: RASTER,
        vs: "vs",
        fs: "fs",
        vertex_stride: 12,
        attributes: &[VertexAttr { location: 0, format: VertexFormat::Float32x3, offset: 0 }],
        targets: &[
            ColorTarget { format: Format::Rgba8Unorm, write_alpha: true },
            ColorTarget { format: Format::Rgba16Float, write_alpha: true },
        ],
        depth: Some(DepthState { format: Format::Depth32Float, compare: Compare::Greater, write: true }),
    });
    let comp = g.raster_pipeline(&RasterDesc {
        label: "comp",
        wgsl: RASTER,
        vs: "vs_full",
        fs: "fs_comp",
        vertex_stride: 0,
        attributes: &[],
        targets: &[ColorTarget { format: Format::Rgba8Unorm, write_alpha: false }],
        depth: None,
    });

    // Full-screen triangle, then the left half (x < 0).
    let verts = g.create_buffer("verts", 72, BufferUsage::VERTEX);
    g.write_buffer(
        verts,
        0,
        &bytes_f32(&[-1.0, -1.0, 0.0, 3.0, -1.0, 0.0, -1.0, 3.0, 0.0, 0.0, -3.0, 0.0, 0.0, 3.0, 0.0, -3.0, 0.0, 0.0]),
    );
    let idx = g.create_buffer("idx", 12, BufferUsage::INDEX);
    g.write_buffer(idx, 0, &bytes_u32(&[0, 1, 2]));
    let ubuf = g.create_buffer("draws", 768, BufferUsage::UNIFORM);
    let draw = |color: [f32; 4], z: f32| {
        let mut v = color.to_vec();
        v.extend([z, 0.0, 0.0, 0.0]);
        bytes_f32(&v)
    };
    g.write_buffer(ubuf, 0, &draw([0.0, 1.0, 0.0, 1.0], 0.2));
    g.write_buffer(ubuf, 256, &draw([1.0, 0.0, 0.0, 1.0], 0.8));
    g.write_buffer(ubuf, 512, &draw([0.0, 0.0, 1.0, 1.0], 0.4));
    let u = |offset| [Bind::new(0, 0, Res::Uniform { buffer: ubuf, offset, size: 32 })];
    let (u0, u1, u2) = (u(0), u(256), u(512));
    g.render(
        pre,
        &[Attachment { image: c0, clear: Some([0.0; 4]) }, Attachment { image: c1, clear: Some([0.0; 4]) }],
        Some(DepthAttachment { image: depth, clear: Some(0.0) }),
        &[
            Draw { binds: &u0, vertices: Some((verts, 0)), indices: None, count: 3 },
            Draw { binds: &u1, vertices: Some((verts, 36)), indices: None, count: 3 },
            Draw { binds: &u2, vertices: Some((verts, 0)), indices: Some((idx, 0)), count: 3 },
        ],
    );
    let binds = [Bind::new(0, 1, Res::Texture(c1)), Bind::new(0, 2, Res::Texture(depth))];
    g.render(comp, &[Attachment { image: out, clear: Some([0.0, 0.0, 0.0, 0.6]) }], None, &[Draw { binds: &binds, vertices: None, indices: None, count: 3 }]);

    let c0_px = g.read_image(c0).unwrap();
    let c1_px = g.read_image(c1).unwrap();
    let d_px = floats(&g.read_image(depth).unwrap());
    let out_px = g.read_image(out).unwrap();
    for y in 0..SIZE as usize {
        for x in 0..SIZE as usize {
            let i = y * SIZE as usize + x;
            let left = x < 4;
            let at = format!("pixel {x},{y}");
            assert_eq!(&c0_px[i * 4..][..4], if left { &[255, 0, 0, 255] } else { &[0, 0, 255, 255] }, "{at}");
            let z = if left { 0.8 } else { 0.4 };
            let h = |c: usize| f16_to_f32(u16::from_le_bytes([c1_px[i * 8 + c * 2], c1_px[i * 8 + c * 2 + 1]]));
            assert!((h(0) - z).abs() < 1e-3 && h(1) == 0.5 && h(2) == 0.25 && h(3) == 1.0, "{at}");
            assert!((d_px[i] - z).abs() < 1e-6, "{at}: depth {}", d_px[i]);
            let zb = if left { 204 } else { 102 };
            assert_eq!(&out_px[i * 4..][..4], &[zb, zb, 255, 153], "{at}");
        }
    }
    assert_eq!(g.validation_errors(), 0);
}

const UNIFORM: &str = r#"
struct U { v: vec4<f32>, x: vec4<u32> }
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var out_img: texture_storage_2d<rgba32float, write>;
@compute @workgroup_size(1)
fn main() {
    textureStore(out_img, vec2<i32>(i32(u.x.x), 0), u.v);
}
"#;

#[test]
fn two_writes_between_dispatches() {
    let Some(mut g) = gpu() else { return };
    g.set_timers(true);
    let pipe = g.compute_pipeline("uniform test", UNIFORM, "main");
    let out = g.create_image(&ImageDesc {
        label: "out",
        width: 4,
        height: 1,
        layers: 1,
        format: Format::Rgba32Float,
        usage: ImageUsage { sampled: false, storage: true, target: false },
    });
    let ubuf = g.create_buffer("u", 512, BufferUsage::UNIFORM);
    let value = |v: f32, x: u32| {
        let mut b = bytes_f32(&[v, v + 1.0, v + 2.0, v + 3.0]);
        b.extend(bytes_u32(&[x, 0, 0, 0]));
        b
    };
    let binds = |offset| [Bind::new(0, 0, Res::Uniform { buffer: ubuf, offset, size: 32 }), Bind::new(0, 1, Res::StorageImage(out))];
    g.timer("first");
    g.write_buffer(ubuf, 0, &value(11.0, 0));
    g.dispatch(pipe, &binds(0), [1, 1, 1]);
    g.timer("second");
    g.write_buffer(ubuf, 0, &value(22.0, 1));
    g.dispatch(pipe, &binds(0), [1, 1, 1]);
    g.write_buffer(ubuf, 256, &value(33.0, 2));
    g.dispatch(pipe, &binds(256), [1, 1, 1]);
    g.end_timer();
    let px = floats(&g.read_image(out).unwrap());
    assert_eq!(&px[0..4], &[11.0, 12.0, 13.0, 14.0]);
    assert_eq!(&px[4..8], &[22.0, 23.0, 24.0, 25.0]);
    assert_eq!(&px[8..12], &[33.0, 34.0, 35.0, 36.0]);
    let times = g.take_times().expect("timers on");
    let names: Vec<&str> = times.iter().map(|t| t.0).collect();
    assert_eq!(names, ["first", "second"]);
    assert_eq!(g.validation_errors(), 0);
}

/// One pass, two pipelines (`render_steps`): the second blends one target by
/// the shader's alpha, keeps the other and only tests depth.
#[test]
fn blended_step_keeps_other_target_and_depth() {
    let Some(mut g) = gpu() else { return };
    let usage = ImageUsage { sampled: true, storage: false, target: true };
    let mut target = |label, format| g.create_image(&ImageDesc { label, width: SIZE, height: SIZE, layers: 1, format, usage });
    let c0 = target("c0", Format::Rgba8Unorm);
    let c1 = target("c1", Format::Rgba16Float);
    let depth = target("depth", Format::Depth32Float);
    let desc = RasterDesc {
        label: "solid",
        wgsl: RASTER,
        vs: "vs",
        fs: "fs",
        vertex_stride: 12,
        attributes: &[VertexAttr { location: 0, format: VertexFormat::Float32x3, offset: 0 }],
        targets: &[
            ColorTarget { format: Format::Rgba8Unorm, write_alpha: true },
            ColorTarget { format: Format::Rgba16Float, write_alpha: true },
        ],
        depth: Some(DepthState { format: Format::Depth32Float, compare: Compare::Greater, write: true }),
    };
    let solid = g.raster_pipeline(&desc);
    let blend = g.raster_pipeline_writes(
        &RasterDesc { label: "blend", depth: Some(DepthState { format: Format::Depth32Float, compare: Compare::GreaterEqual, write: false }), ..desc },
        &[TargetWrite::Blend, TargetWrite::Keep],
    );
    // Full-screen triangle, then the left half (x < 0).
    let verts = g.create_buffer("verts", 72, BufferUsage::VERTEX);
    g.write_buffer(verts, 0, &bytes_f32(&[-1.0, -1.0, 0.0, 3.0, -1.0, 0.0, -1.0, 3.0, 0.0, 0.0, -3.0, 0.0, 0.0, 3.0, 0.0, -3.0, 0.0, 0.0]));
    let ubuf = g.create_buffer("draws", 768, BufferUsage::UNIFORM);
    // Green at 0.2; half-clear red on the left at 0.4; blue behind both.
    for (i, v) in [[0.0, 1.0, 0.0, 1.0, 0.2], [1.0, 0.0, 0.0, 0.5, 0.4], [0.0, 0.0, 1.0, 1.0, 0.1]].iter().enumerate() {
        g.write_buffer(ubuf, i as u64 * 256, &bytes_f32(&[v[0], v[1], v[2], v[3], v[4], 0.0, 0.0, 0.0]));
    }
    let u = |offset| [Bind::new(0, 0, Res::Uniform { buffer: ubuf, offset, size: 32 })];
    let (green, red, blue) = (u(0), u(256), u(512));
    let draw = |binds, at| [Draw { binds, vertices: Some((verts, at)), indices: None, count: 3 }];
    g.render_steps(
        &[Attachment { image: c0, clear: Some([0.0; 4]) }, Attachment { image: c1, clear: Some([0.0; 4]) }],
        Some(DepthAttachment { image: depth, clear: Some(0.0) }),
        &[(solid, &draw(&green, 0)), (blend, &draw(&red, 36)), (blend, &draw(&blue, 0))],
    );
    let (px, other) = (g.read_image(c0).unwrap(), g.read_image(c1).unwrap());
    let at = |x: usize| (4 * SIZE as usize + x) * 4;
    let (l, r) = (at(1), at(SIZE as usize - 2));
    for (c, want) in [128, 128, 0, 255].into_iter().enumerate() {
        assert!((px[l + c] as i32 - want).abs() <= 1, "left {:?}", &px[l..l + 4]);
    }
    assert_eq!(&px[r..r + 4], &[0, 255, 0, 255]);
    assert_eq!(other[l * 2..l * 2 + 8], other[r * 2..r * 2 + 8], "the kept target changed");
    assert_eq!(g.validation_errors(), 0);
}

const PBR: &str = include_str!("../../sor-native/src/backend/pbr.wgsl");
const RT_COMMON: &str = include_str!("../../sor-native/src/backend/rt_common.wgsl");

#[test]
fn real_shaders_compile() {
    let Some(mut g) = gpu() else { return };
    let common = format!("{PBR}\n{RT_COMMON}\n");
    g.compute_pipeline("rt trace", &format!("enable wgpu_ray_query;\n{common}{}", include_str!("../../sor-native/src/backend/rt_trace.wgsl")), "main");
    g.compute_pipeline("rt temporal", &format!("{common}{}", include_str!("../../sor-native/src/backend/rt_temporal.wgsl")), "main");
    g.compute_pipeline("rt atrous", &format!("{common}{}", include_str!("../../sor-native/src/backend/rt_atrous.wgsl")), "main");
    g.compute_pipeline("rt resolve", &format!("{common}{}", include_str!("../../sor-native/src/backend/rt_resolve.wgsl")), "main");
    let game = format!("{PBR}\n{}", include_str!("../../sor-native/src/backend/rt_game.wgsl"));
    g.raster_pipeline(&RasterDesc {
        label: "rt prepass",
        wgsl: &game,
        vs: "vs_pre",
        fs: "fs_pre",
        vertex_stride: 36,
        attributes: &[
            VertexAttr { location: 0, format: VertexFormat::Float32x3, offset: 0 },
            VertexAttr { location: 1, format: VertexFormat::Float32x3, offset: 12 },
            VertexAttr { location: 2, format: VertexFormat::Float32x2, offset: 24 },
            VertexAttr { location: 3, format: VertexFormat::Unorm8x4, offset: 32 },
        ],
        targets: &[
            ColorTarget { format: Format::Rgba16Float, write_alpha: true },
            ColorTarget { format: Format::Rgba8Unorm, write_alpha: true },
        ],
        depth: Some(DepthState { format: Format::Depth32Float, compare: Compare::Greater, write: true }),
    });
    g.raster_pipeline(&RasterDesc {
        label: "rt composite",
        wgsl: &game,
        vs: "vs_full",
        fs: "fs_comp",
        vertex_stride: 0,
        attributes: &[],
        targets: &[ColorTarget { format: Format::Rgba16Float, write_alpha: false }],
        depth: None,
    });
    assert_eq!(g.validation_errors(), 0);
}


const FILL: &str = r#"
struct U { c: vec4<f32> }
@group(0) @binding(0) var<uniform> u: U;
@vertex
fn vs_full(@builtin(vertex_index) v: u32) -> @builtin(position) vec4<f32> {
    let x = f32((v << 1u) & 2u);
    let y = f32(v & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}
@fragment
fn fs() -> @location(0) vec4<f32> {
    return u.c;
}
"#;

/// Host mode: frames recorded into the host's command buffer, an imported
/// target returned to its layout, the timeline signalled by the host.
#[test]
fn host_frames_with_imported_target() {
    use rhi_vk::ash::vk;
    use rhi_vk::cmd::{copy_image_to_buffer, transition, Use};
    use rhi_vk::resource::{Buffer as VkBuffer, Image as VkImage, MemoryLocation};

    let Some(mut g) = gpu() else { return };
    let ctx = g.context().clone();
    let host = VkImage::new(
        &ctx,
        SIZE,
        SIZE,
        vk::Format::R8G8B8A8_UNORM,
        vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_SRC,
        1,
        "host target",
    )
    .unwrap();
    ctx.submit_now(|cb| transition(&ctx, cb, &host, Use::UNDEFINED, Use::SAMPLED)).unwrap();
    let target = g.import_image(host.raw, host.view, Format::Rgba8Unorm, [SIZE, SIZE], vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
    let pipe = g.raster_pipeline(&RasterDesc {
        label: "fill",
        wgsl: FILL,
        vs: "vs_full",
        fs: "fs",
        vertex_stride: 0,
        attributes: &[],
        targets: &[ColorTarget { format: Format::Rgba8Unorm, write_alpha: true }],
        depth: None,
    });
    let ubuf = g.create_buffer("u", 16, BufferUsage::UNIFORM);

    // SAFETY (test): a pool and command buffer of our own on the context's
    // device, used from this thread only.
    let pool = unsafe {
        ctx.device.create_command_pool(
            &vk::CommandPoolCreateInfo::default()
                .queue_family_index(ctx.queue_family)
                .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
            None,
        )
    }
    .unwrap();
    let cbs = unsafe {
        ctx.device.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default().command_pool(pool).level(vk::CommandBufferLevel::PRIMARY).command_buffer_count(3),
        )
    }
    .unwrap();
    let mut last = (vk::Semaphore::null(), 0);
    for (frame, &cb) in cbs.iter().enumerate() {
        unsafe { ctx.device.begin_command_buffer(cb, &vk::CommandBufferBeginInfo::default()) }.unwrap();
        g.begin(cb);
        let v = frame as f32 / 4.0;
        g.write_buffer(ubuf, 0, &bytes_f32(&[v, 0.5, 1.0 - v, 1.0]));
        g.render(pipe, &[Attachment { image: target, clear: None }], None, &[Draw { binds: &[Bind::new(0, 0, uniform(ubuf, 16))], vertices: None, indices: None, count: 3 }]);
        assert!(g.read_image(target).is_none(), "no read-back inside a host frame");
        let (sem, value) = g.end();
        unsafe { ctx.device.end_command_buffer(cb) }.unwrap();
        let sig = [vk::SemaphoreSubmitInfo::default().semaphore(sem).value(value).stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
        let cbi = [vk::CommandBufferSubmitInfo::default().command_buffer(cb)];
        let si = [vk::SubmitInfo2::default().command_buffer_infos(&cbi).signal_semaphore_infos(&sig)];
        unsafe { ctx.device.queue_submit2(ctx.queue, &si, vk::Fence::null()) }.unwrap();
        assert!(value > last.1);
        last = (sem, value);
    }
    g.wait(last.1);

    // The host finds its image in its own layout, with the last frame's colour.
    let rb = VkBuffer::new(&ctx, (SIZE * SIZE * 4) as u64, vk::BufferUsageFlags::TRANSFER_DST, MemoryLocation::GpuToCpu, "rb").unwrap();
    ctx.submit_now(|cb| {
        transition(&ctx, cb, &host, Use::SAMPLED, Use::COPY_SRC);
        copy_image_to_buffer(&ctx, cb, &host, &rb);
    })
    .unwrap();
    let px = rb.read().unwrap();
    // 0.5 in a UNORM8 target is 127.5: drivers may round either way
    // (NVIDIA writes 127), so allow ±1.
    for &c in &px[..3] {
        assert!((127..=128).contains(&c), "grey {:?}", &px[..4]);
    }
    assert_eq!(px[3], 255);
    g.release_image(target);
    unsafe { ctx.device.destroy_command_pool(pool, None) };
    assert_eq!(g.validation_errors(), 0);
}

#[test]
fn backend_is_send() {
    fn send<T: Send>() {}
    send::<RtVk>();
}

/// Two meshes in one BLAS: the nearer one is cut-out (asked per hit), and a
/// hit tells its mesh by the geometry index.
const JOINED: &str = r#"
enable wgpu_ray_query;
@group(0) @binding(0) var tlas: acceleration_structure;
@group(0) @binding(1) var out_img: texture_storage_2d<rgba32float, write>;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    var rq: ray_query;
    var asked = 0.0;
    rayQueryInitialize(&rq, tlas, RayDesc(0u, 0xffu, 0.0, 100.0, vec3<f32>(vec2<f32>(id.xy) + 0.5, 10.0), vec3<f32>(0.0, 0.0, -1.0)));
    while rayQueryProceed(&rq) {
        let c = rayQueryGetCandidateIntersection(&rq);
        asked += 1.0 + f32(c.geometry_index);
        // Holes in every other column.
        if (id.x & 1u) == 0u {
            rayQueryConfirmIntersection(&rq);
        }
    }
    let h = rayQueryGetCommittedIntersection(&rq);
    var v = vec4<f32>(-1.0, 0.0, 0.0, asked);
    if h.kind != RAY_QUERY_INTERSECTION_NONE {
        v = vec4<f32>(f32(h.instance_custom_data + h.geometry_index), h.t, f32(h.primitive_index), asked);
    }
    textureStore(out_img, vec2<i32>(id.xy), v);
}
"#;

#[test]
fn joined_blas_tells_its_meshes_apart() {
    let Some(mut g) = gpu() else { return };
    let mut s = scene(&mut g, 0.0);
    s.pipe = g.compute_pipeline("joined test", JOINED, "main");
    // Both cover the grid: mesh 0 at z 0, mesh 1 (cut-out) at z 4.
    let verts = g.create_buffer("two", 72, BufferUsage::GEOMETRY);
    let tri = |z: f32| bytes_f32(&[-1.0, -1.0, z, 40.0, -1.0, z, -1.0, 40.0, z]);
    g.write_buffer(verts, 0, &[tri(0.0), tri(4.0)].concat());
    let part = |opaque| BlasDesc { vertex_count: 3, index_count: 3, opaque, fast_build: false, refit: false, micromap: None };
    let blas = g.create_joined_blas(&[part(true), part(false)]);
    let build = |first_vertex| BlasBuild { blas, vertices: verts, first_vertex, vertex_stride: 12, indices: s.idx, first_index: 0, update: false };
    g.build_joined_blas(blas, &[build(0), build(3)]);
    const HERE: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let px = trace(&mut g, &s, &[TlasInstance { blas, transform: HERE, custom_index: 20, mask: 0xff, cutout: false }]);
    for (i, p) in px.chunks_exact(4).enumerate() {
        // Through the holes to mesh 0; asked once at most, about mesh 1.
        let want = if i as u32 % SIZE % 2 == 0 { [21.0, 6.0] } else { [20.0, 10.0] };
        assert!(p[0] == want[0] && (p[1] - want[1]).abs() < 1e-4 && (p[3] == 2.0 || p[3] == 0.0), "pixel {i}: {p:?}, want {want:?}");
    }
    assert_eq!(g.validation_errors(), 0);
}

#[test]
fn blas_updated_in_place() {
    let Some(mut g) = gpu() else { return };
    let s = scene(&mut g, 0.0);
    let blas = g.create_blas(&BlasDesc { vertex_count: 3, index_count: 3, opaque: true, fast_build: false, refit: true, micromap: None });
    let inst = [TlasInstance { blas, transform: A, custom_index: 5, mask: 0xff, cutout: false }];
    for (frame, z) in [0.0, -3.0, 2.5, -40.0].into_iter().enumerate() {
        g.write_buffer(s.verts, 0, &triangle(z));
        let build = BlasBuild { blas, vertices: s.verts, first_vertex: 0, vertex_stride: 12, indices: s.idx, first_index: 0, update: frame > 0 };
        g.build_acceleration_structures(&[build], s.tlas, &inst);
        g.dispatch(s.pipe, &[Bind::new(0, 0, Res::Tlas(s.tlas)), Bind::new(0, 1, Res::StorageImage(s.out))], [1, 1, 1]);
        let px = floats(&g.read_image(s.out).expect("standalone read-back"));
        assert!(px[0] == 5.0 && (px[1] - (8.0 - z)).abs() < 1e-3, "z {z}: {:?}", &px[..4]);
    }
    assert_eq!(g.validation_errors(), 0);
}

const LAYER_TEXELS: &str = r#"
@group(0) @binding(0) var t: texture_2d_array<f32>;
@group(0) @binding(1) var out_img: texture_storage_2d<rgba32float, write>;
@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    // Column: mip, row: layer; each level's last texel.
    let last = vec2<i32>(textureDimensions(t, i32(id.x))) - 1;
    textureStore(out_img, vec2<i32>(id.xy), textureLoad(t, last, i32(id.y), i32(id.x)));
}
"#;

/// An array grown by a copy keeps every layer and level, and takes new ones.
#[test]
fn copied_layers_keep_every_level() {
    let Some(mut g) = gpu() else { return };
    let array = |g: &mut RtVk, layers| {
        let usage = ImageUsage { sampled: true, ..Default::default() };
        g.create_image_mips(&ImageDesc { label: "layers", width: 16, height: 16, layers, format: Format::Rgba8Unorm, usage }, 3)
    };
    let fill = |g: &mut RtVk, i, layer: u32| {
        for mip in 0..3 {
            let n = (16usize >> mip) * (16 >> mip);
            g.write_image_mip(i, layer, mip, &[(layer * 3 + mip) as u8 * 5 + 5; 1024][..n * 4]);
        }
    };
    let small = array(&mut g, 2);
    fill(&mut g, small, 0);
    fill(&mut g, small, 1);
    let big = array(&mut g, 3);
    g.copy_layers(small, big);
    g.destroy_image(small);
    fill(&mut g, big, 2);
    let pipe = g.compute_pipeline("layer texels", LAYER_TEXELS, "main");
    let out = g.create_image(&ImageDesc {
        label: "out",
        width: 3,
        height: 3,
        layers: 1,
        format: Format::Rgba32Float,
        usage: ImageUsage { sampled: false, storage: true, target: false },
    });
    g.dispatch(pipe, &[Bind::new(0, 0, Res::Texture(big)), Bind::new(0, 1, Res::StorageImage(out))], [3, 3, 1]);
    let px = floats(&g.read_image(out).unwrap());
    let got: Vec<u32> = px.chunks_exact(4).map(|p| (p[0] * 255.0).round() as u32).collect();
    assert_eq!(got, (0..9).map(|i| i * 5 + 5).collect::<Vec<_>>());
}

/// A person: two moving meshes in one BLAS, next to a BLAS of one mesh, all
/// in one call.
#[test]
fn joined_blas_updated_in_place() {
    let Some(mut g) = gpu() else { return };
    let s = scene(&mut g, 0.0);
    let desc = BlasDesc { vertex_count: 3, index_count: 3, opaque: true, fast_build: false, refit: true, micromap: None };
    let (blas, other) = (g.create_joined_blas(&[desc, desc]), g.create_blas(&desc));
    let verts = g.create_buffer("three", 108, BufferUsage::GEOMETRY);
    let inst = [(blas, 5), (other, 9)].map(|(blas, custom_index)| TlasInstance { blas, transform: A, custom_index, mask: 0xff, cutout: false });
    for (frame, z) in [[0.0, -3.0, -9.0], [-4.0, 1.0, -9.0], [2.5, -1.0, -9.0], [-6.0, -7.0, -5.0]].into_iter().enumerate() {
        g.write_buffer(verts, 0, &z.map(triangle).concat());
        let build = |blas, k: u32| BlasBuild { blas, vertices: verts, first_vertex: 3 * k, vertex_stride: 12, indices: s.idx, first_index: 0, update: frame > 0 };
        g.build_acceleration_structures(&[build(blas, 0), build(blas, 1), build(other, 2)], s.tlas, &inst);
        g.dispatch(s.pipe, &[Bind::new(0, 0, Res::Tlas(s.tlas)), Bind::new(0, 1, Res::StorageImage(s.out))], [1, 1, 1]);
        let px = floats(&g.read_image(s.out).expect("standalone read-back"));
        // The nearest of the three.
        let want = [(5.0, 8.0), (5.0, 7.0), (5.0, 5.5), (9.0, 13.0)][frame];
        assert!(px[0] == want.0 && (px[1] - want.1).abs() < 1e-3, "frame {frame}: {:?}", &px[..4]);
    }
    assert_eq!(g.validation_errors(), 0);
}
