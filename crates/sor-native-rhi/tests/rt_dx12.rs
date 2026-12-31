//! The D3D12 ray tracing backend (`RtDx12`) in standalone mode: acceleration
//! structures and ray queries, BLAS rebuilds, raster passes, staged writes
//! between commands, and the real ray tracing pipelines.
//!
//! Windows only. Tests that trace skip (with a message) without a DXR 1.1
//! device or without DXC; the others need any D3D12 device.
//! `RHI_DX12_VALIDATION=1` turns the debug layer on, and its errors fail
//! the tests (`read_image` panics on them).
#![cfg(windows)]

use sor_native::rt::gpu::*;
use sor_native_rhi::rt_dx12::RtDx12;

/// One test, so one device, at a time. Windows' software device (WARP)
/// sometimes stops the whole test program with an access violation in its own
/// shader compiler (`d3d10warp!FeCleanup::Pass2`) when several devices
/// compile at once: up to 22 of 50 runs here, none one at a time. The game has
/// one device. Hold it from before the device to after it.
fn one_device() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

fn device() -> Option<RtDx12> {
    match RtDx12::standalone() {
        Ok(g) => Some(g),
        Err(e) => {
            eprintln!("skipped: no D3D12 device: {e}");
            None
        }
    }
}

fn rt_device() -> Option<RtDx12> {
    let g = device()?;
    if !g.ray_tracing() {
        eprintln!("skipped: no DXR 1.1 device");
        return None;
    }
    if rhi_dx12::shader::dxc().is_none() {
        eprintln!("skipped: no DXC (ray queries need shader model 6.5)");
        return None;
    }
    Some(g)
}

fn f32s(bytes: &[u8]) -> Vec<f32> {
    bytes.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()
}

fn bytes_f32(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

fn bytes_u32(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

const W: u32 = 16;
const H: u32 = 8;

/// Per pixel: a ray down -z from (x + 0.5, y + 0.5, 10) with the mask in
/// the uniform; writes (custom index, t, instance index, 1) or -1 on a miss.
const TRACE: &str = r#"
enable wgpu_ray_query;
struct Params { mask: vec4<u32> }
@group(0) @binding(0) var tlas: acceleration_structure;
@group(0) @binding(1) var out_img: texture_storage_2d<rgba32float, write>;
@group(1) @binding(0) var<uniform> params: Params;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(out_img);
    if id.x >= size.x || id.y >= size.y {
        return;
    }
    let origin = vec3<f32>(f32(id.x) + 0.5, f32(id.y) + 0.5, 10.0);
    var rq: ray_query;
    rayQueryInitialize(&rq, tlas, RayDesc(0u, params.mask.x, 0.0, 100.0, origin, vec3<f32>(0.0, 0.0, -1.0)));
    rayQueryProceed(&rq);
    let hit = rayQueryGetCommittedIntersection(&rq);
    var v = vec4<f32>(-1.0, -1.0, -1.0, 0.0);
    if hit.kind != RAY_QUERY_INTERSECTION_NONE {
        v = vec4<f32>(f32(hit.instance_custom_data), hit.t, f32(hit.instance_index), 1.0);
    }
    textureStore(out_img, vec2<i32>(id.xy), v);
}
"#;

/// One triangle covering x + y < 16.5 at z = `z` (12-byte vertices).
fn triangle(z: f32) -> Vec<u8> {
    bytes_f32(&[0.0, 0.0, z, 16.5, 0.0, z, 0.0, 16.5, z])
}

fn translate(x: f32, z: f32) -> [f32; 12] {
    [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, z]
}

struct Traced {
    pipe: Pipeline,
    out: Image,
    params: Buffer,
}

fn trace_setup(g: &mut RtDx12) -> Traced {
    let pipe = g.compute_pipeline("test trace", TRACE, "main");
    let out = g.create_image(&ImageDesc {
        label: "trace out",
        width: W,
        height: H,
        layers: 1,
        format: Format::Rgba32Float,
        usage: ImageUsage { sampled: false, storage: true, target: false },
    });
    let params = g.create_buffer("params", 16, BufferUsage::UNIFORM);
    Traced { pipe, out, params }
}

fn trace(g: &mut RtDx12, t: &Traced, tlas: Tlas, mask: u32) -> Vec<[f32; 4]> {
    g.write_buffer(t.params, 0, &bytes_u32(&[mask, 0, 0, 0]));
    g.dispatch(
        t.pipe,
        &[Bind::new(0, 0, Res::Tlas(tlas)), Bind::new(0, 1, Res::StorageImage(t.out)), Bind::new(1, 0, uniform(t.params, 16))],
        [W.div_ceil(8), H.div_ceil(8), 1],
    );
    let px = f32s(&g.read_image(t.out).expect("standalone read-back"));
    px.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

#[test]
fn blas_tlas_two_instances() {
    let _one = one_device();
    let Some(mut g) = rt_device() else { return };
    let t = trace_setup(&mut g);
    let verts = g.create_buffer("verts", 36, BufferUsage::GEOMETRY);
    let idx = g.create_buffer("idx", 12, BufferUsage::GEOMETRY);
    g.write_buffer(verts, 0, &triangle(0.0));
    g.write_buffer(idx, 0, &bytes_u32(&[0, 1, 2]));
    let blas = g.create_blas(&BlasDesc { vertex_count: 3, index_count: 3, opaque: true, fast_build: false, refit: false, micromap: None });
    let tlas = g.create_tlas(4);
    let instances = [
        // A: left half (x < 8 fully), t = 10.
        TlasInstance { blas, transform: translate(0.0, 0.0), custom_index: 7, mask: 0x01, cutout: false },
        // B: moved right by 8 and up to z = 2 (t = 8): every pixel x >= 8.
        TlasInstance { blas, transform: translate(8.0, 2.0), custom_index: 0x00ab_cdef, mask: 0x02, cutout: false },
    ];
    let build = [BlasBuild { blas, vertices: verts, first_vertex: 0, vertex_stride: 12, indices: idx, first_index: 0, update: false }];
    g.build_acceleration_structures(&build, tlas, &instances);

    let all = trace(&mut g, &t, tlas, 0xff);
    for y in 0..H {
        for x in 0..W {
            let p = all[(y * W + x) as usize];
            let want = if x < 8 { [7.0, 10.0, 0.0] } else { [0x00ab_cdef as f32, 8.0, 1.0] };
            assert!(near(p[0], want[0]) && near(p[1], want[1]) && near(p[2], want[2]) && p[3] == 1.0, "mask ff at ({x}, {y}): {p:?}, want {want:?}");
        }
    }
    // Only A: right of its edge (x + y + 1 > 16.5) nothing is hit.
    let a = trace(&mut g, &t, tlas, 0x01);
    for y in 0..H {
        for x in 0..W {
            let p = a[(y * W + x) as usize];
            if (x + y) as f32 + 1.0 < 16.5 {
                assert!(near(p[0], 7.0) && near(p[1], 10.0) && near(p[2], 0.0), "mask 1 at ({x}, {y}): {p:?}");
            } else {
                assert_eq!(p, [-1.0, -1.0, -1.0, 0.0], "mask 1 at ({x}, {y}) should miss");
            }
        }
    }
    // Only B.
    let b = trace(&mut g, &t, tlas, 0x02);
    for y in 0..H {
        for x in 0..W {
            let p = b[(y * W + x) as usize];
            if x >= 8 {
                assert!(near(p[0], 0x00ab_cdef as f32) && near(p[1], 8.0), "mask 2 at ({x}, {y}): {p:?}");
            } else {
                assert_eq!(p[3], 0.0, "mask 2 at ({x}, {y}) should miss: {p:?}");
            }
        }
    }
}

#[test]
fn blas_rebuilt_with_moved_vertices() {
    let _one = one_device();
    let Some(mut g) = rt_device() else { return };
    let t = trace_setup(&mut g);
    let verts = g.create_buffer("verts", 36, BufferUsage::GEOMETRY);
    let idx = g.create_buffer("idx", 12, BufferUsage::GEOMETRY);
    g.write_buffer(idx, 0, &bytes_u32(&[0, 1, 2]));
    let blas = g.create_blas(&BlasDesc { vertex_count: 3, index_count: 3, opaque: true, fast_build: true, refit: false, micromap: None });
    let tlas = g.create_tlas(1);
    let instances = [TlasInstance { blas, transform: translate(0.0, 0.0), custom_index: 3, mask: 0xff, cutout: false }];
    let build = [BlasBuild { blas, vertices: verts, first_vertex: 0, vertex_stride: 12, indices: idx, first_index: 0, update: false }];
    // Frame 1: z = 0 (t = 10). Frame 2: the same BLAS rebuilt at z = 3.
    for (z, want_t) in [(0.0, 10.0), (3.0, 7.0)] {
        g.write_buffer(verts, 0, &triangle(z));
        g.build_acceleration_structures(&build, tlas, &instances);
        let px = trace(&mut g, &t, tlas, 0xff);
        let p = px[0];
        assert!(near(p[0], 3.0) && near(p[1], want_t), "z = {z}: {p:?}, want t = {want_t}");
    }
}

/// Prepass-like (vs / fs: one vertex buffer, uniform at an offset per
/// draw, two colour targets, depth Greater) and composite-like (vs_full /
/// fs_full: no vertices, its own group 0 with a different uniform at
/// binding 0, samples the depth, writes RGB only).
const RASTER: &str = r#"
struct Draw { color: vec4<f32> }
@group(0) @binding(0) var<uniform> draw: Draw;

struct VOut { @builtin(position) pos: vec4<f32> }

@vertex
fn vs(@location(0) p: vec3<f32>) -> VOut {
    var o: VOut;
    o.pos = vec4<f32>(p.xy, p.z, 1.0);
    return o;
}

struct Targets { @location(0) color: vec4<f32>, @location(1) depth: vec4<f32> }

@fragment
fn fs(v: VOut) -> Targets {
    var o: Targets;
    o.color = draw.color;
    o.depth = vec4<f32>(v.pos.z, 0.0, 0.0, 1.0);
    return o;
}

struct Comp { gb: vec4<f32> }
@group(0) @binding(0) var<uniform> comp: Comp;
@group(0) @binding(1) var depth_tex: texture_depth_2d;

@vertex
fn vs_full(@builtin(vertex_index) i: u32) -> VOut {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var o: VOut;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    return o;
}

@fragment
fn fs_full(v: VOut) -> @location(0) vec4<f32> {
    let d = textureLoad(depth_tex, vec2<i32>(v.pos.xy), 0);
    return vec4<f32>(d, comp.gb.x, comp.gb.y, 0.0);
}
"#;

#[test]
fn raster_depth_greater_two_targets_then_rgb_only() {
    let _one = one_device();
    let Some(mut g) = device() else { return };
    let pre = g.raster_pipeline(&RasterDesc {
        label: "test prepass",
        wgsl: RASTER,
        vs: "vs",
        fs: "fs",
        vertex_stride: 12,
        attributes: &[VertexAttr { location: 0, format: VertexFormat::Float32x3, offset: 0 }],
        targets: &[ColorTarget { format: Format::Rgba8Unorm, write_alpha: true }, ColorTarget { format: Format::R32Float, write_alpha: true }],
        depth: Some(DepthState { format: Format::Depth32Float, compare: Compare::Greater, write: true }),
    });
    let comp = g.raster_pipeline(&RasterDesc {
        label: "test composite",
        wgsl: RASTER,
        vs: "vs_full",
        fs: "fs_full",
        vertex_stride: 0,
        attributes: &[],
        targets: &[ColorTarget { format: Format::Rgba8Unorm, write_alpha: false }],
        depth: None,
    });
    let target = |g: &mut RtDx12, label, format| {
        g.create_image(&ImageDesc { label, width: W, height: H, layers: 1, format, usage: ImageUsage { sampled: true, storage: false, target: true } })
    };
    let color = target(&mut g, "color", Format::Rgba8Unorm);
    let zcopy = target(&mut g, "z", Format::R32Float);
    let depth = target(&mut g, "depth", Format::Depth32Float);

    // Full-screen triangles at z 0.6 (red) and 0.2 (green, fails Greater),
    // then a left-half quad at z 0.8 (blue), indexed.
    let full = |z: f32| [-1.0, -1.0, z, 3.0, -1.0, z, -1.0, 3.0, z];
    let mut v = Vec::new();
    v.extend(full(0.6));
    v.extend(full(0.2));
    v.extend([-1.0, -1.0, 0.8, 0.0, -1.0, 0.8, -1.0, 1.0, 0.8, 0.0, 1.0, 0.8]);
    let vb = g.create_buffer("vb", (v.len() * 4) as u64, BufferUsage::VERTEX);
    g.write_buffer(vb, 0, &bytes_f32(&v));
    let ib = g.create_buffer("ib", 24, BufferUsage::INDEX);
    g.write_buffer(ib, 0, &bytes_u32(&[0, 1, 2, 2, 1, 3]));
    let ub = g.create_buffer("draws", 768, BufferUsage::UNIFORM);
    let mut u = vec![0u8; 768];
    u[..16].copy_from_slice(&bytes_f32(&[1.0, 0.0, 0.0, 1.0]));
    u[256..272].copy_from_slice(&bytes_f32(&[0.0, 1.0, 0.0, 1.0]));
    u[512..528].copy_from_slice(&bytes_f32(&[0.0, 0.0, 1.0, 1.0]));
    g.write_buffer(ub, 0, &u);
    let at = |offset| [Bind::new(0, 0, Res::Uniform { buffer: ub, offset, size: 16 })];
    let (b0, b1, b2) = (at(0), at(256), at(512));
    g.render(
        pre,
        &[Attachment { image: color, clear: Some([0.0, 0.0, 0.0, 1.0]) }, Attachment { image: zcopy, clear: Some([0.0; 4]) }],
        Some(DepthAttachment { image: depth, clear: Some(0.0) }),
        &[
            Draw { binds: &b0, vertices: Some((vb, 0)), indices: None, count: 3 },
            Draw { binds: &b1, vertices: Some((vb, 36)), indices: None, count: 3 },
            Draw { binds: &b2, vertices: Some((vb, 72)), indices: Some((ib, 0)), count: 6 },
        ],
    );
    let left = |x: u32| x < W / 2;
    let c = g.read_image(color).unwrap();
    let z = f32s(&g.read_image(zcopy).unwrap());
    let d = f32s(&g.read_image(depth).unwrap());
    for y in 0..H {
        for x in 0..W {
            let i = (y * W + x) as usize;
            let (want_c, want_z) = if left(x) { ([0, 0, 255, 255], 0.8) } else { ([255, 0, 0, 255], 0.6) };
            assert_eq!(&c[i * 4..i * 4 + 4], &want_c, "colour at ({x}, {y})");
            assert!((z[i] - want_z).abs() < 1e-6, "second target at ({x}, {y}): {}", z[i]);
            assert!((d[i] - want_z).abs() < 1e-6, "depth at ({x}, {y}): {}", d[i]);
        }
    }

    // Composite: RGB = (depth, 0.4, 0.2); alpha kept (255).
    let cb = g.create_buffer("comp", 16, BufferUsage::UNIFORM);
    g.write_buffer(cb, 0, &bytes_f32(&[0.4, 0.2, 0.0, 0.0]));
    let binds = [Bind::new(0, 0, uniform(cb, 16)), Bind::new(0, 1, Res::Texture(depth))];
    g.render(comp, &[Attachment { image: color, clear: None }], None, &[Draw { binds: &binds, vertices: None, indices: None, count: 3 }]);
    let c = g.read_image(color).unwrap();
    for y in 0..H {
        for x in 0..W {
            let i = (y * W + x) as usize;
            let r = if left(x) { 204 } else { 153 };
            let got = &c[i * 4..i * 4 + 4];
            let close = |a: u8, b: u8| a.abs_diff(b) <= 1;
            assert!(close(got[0], r) && close(got[1], 102) && close(got[2], 51) && got[3] == 255, "composite at ({x}, {y}): {got:?}");
        }
    }
}

#[test]
fn two_uniform_writes_between_dispatches() {
    let _one = one_device();
    let Some(mut g) = device() else { return };
    let src = r#"
@group(0) @binding(0) var<uniform> u: vec4<u32>;
@group(0) @binding(1) var out_img: texture_storage_2d<r32float, write>;
@compute @workgroup_size(1)
fn main() {
    textureStore(out_img, vec2<i32>(i32(u.y), 0), vec4<f32>(f32(u.x), 0.0, 0.0, 1.0));
}
"#;
    let pipe = g.compute_pipeline("test uniform", src, "main");
    let out = g.create_image(&ImageDesc {
        label: "out",
        width: 2,
        height: 1,
        layers: 1,
        format: Format::R32Float,
        usage: ImageUsage { sampled: false, storage: true, target: false },
    });
    let ub = g.create_buffer("u", 16, BufferUsage::UNIFORM);
    let binds = [Bind::new(0, 0, uniform(ub, 16)), Bind::new(0, 1, Res::StorageImage(out))];
    g.write_buffer(ub, 0, &bytes_u32(&[7, 0, 0, 0]));
    g.dispatch(pipe, &binds, [1, 1, 1]);
    g.write_buffer(ub, 0, &bytes_u32(&[9, 1, 0, 0]));
    g.dispatch(pipe, &binds, [1, 1, 1]);
    assert_eq!(f32s(&g.read_image(out).unwrap()), vec![7.0, 9.0]);
}

#[test]
fn texture_array_layers_and_copy() {
    let _one = one_device();
    let Some(mut g) = device() else { return };
    let src = r#"
@group(0) @binding(0) var layers: texture_2d_array<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var out_img: texture_storage_2d<rgba8unorm, write>;
@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    textureStore(out_img, vec2<i32>(i32(id.x), 0), textureSampleLevel(layers, samp, vec2<f32>(0.5, 0.5), i32(id.x), 0.0));
}
"#;
    let pipe = g.compute_pipeline("test layers", src, "main");
    let arr = g.create_image(&ImageDesc {
        label: "arr",
        width: 1,
        height: 1,
        layers: 3,
        format: Format::Rgba8Unorm,
        usage: ImageUsage { sampled: true, storage: false, target: false },
    });
    for (l, px) in [[10u8, 20, 30, 40], [50, 60, 70, 80], [90, 100, 110, 120]].iter().enumerate() {
        g.write_image(arr, l as u32, px);
    }
    let usage = ImageUsage { sampled: true, storage: true, target: false };
    let out = g.create_image(&ImageDesc { label: "out", width: 3, height: 1, layers: 1, format: Format::Rgba8Unorm, usage });
    let copy = g.create_image(&ImageDesc { label: "copy", width: 3, height: 1, layers: 1, format: Format::Rgba8Unorm, usage });
    let samp = g.create_sampler(false, false);
    g.dispatch(pipe, &[Bind::new(0, 0, Res::Texture(arr)), Bind::new(0, 1, Res::Sampler(samp)), Bind::new(0, 2, Res::StorageImage(out))], [3, 1, 1]);
    g.copy_image(out, copy);
    assert_eq!(g.read_image(copy).unwrap(), vec![10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120]);
}

const PBR: &str = include_str!("../../sor-native/src/backend/pbr.wgsl");
const COMMON: &str = include_str!("../../sor-native/src/backend/rt_common.wgsl");

#[test]
fn real_rt_pipelines() {
    let _one = one_device();
    let Some(mut g) = rt_device() else { return };
    let common = format!("{PBR}\n{COMMON}\n");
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
        targets: &[ColorTarget { format: Format::Rgba16Float, write_alpha: true }, ColorTarget { format: Format::Rgba8Unorm, write_alpha: true }],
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
    g.flush().expect("no debug layer errors");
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
    let _one = one_device();
    let Some(mut g) = rt_device() else { return };
    let mut t = trace_setup(&mut g);
    t.pipe = g.compute_pipeline("joined test", JOINED, "main");
    // Both cover the picture: mesh 0 at z 0, mesh 1 (cut-out) at z 4.
    let verts = g.create_buffer("two", 72, BufferUsage::GEOMETRY);
    let idx = g.create_buffer("idx", 12, BufferUsage::GEOMETRY);
    let tri = |z: f32| bytes_f32(&[-1.0, -1.0, z, 60.0, -1.0, z, -1.0, 60.0, z]);
    g.write_buffer(verts, 0, &[tri(0.0), tri(4.0)].concat());
    g.write_buffer(idx, 0, &bytes_u32(&[0, 1, 2]));
    let part = |opaque| BlasDesc { vertex_count: 3, index_count: 3, opaque, fast_build: false, refit: false, micromap: None };
    let blas = g.create_joined_blas(&[part(true), part(false)]);
    let build = |first_vertex| BlasBuild { blas, vertices: verts, first_vertex, vertex_stride: 12, indices: idx, first_index: 0, update: false };
    g.build_joined_blas(blas, &[build(0), build(3)]);
    let tlas = g.create_tlas(1);
    g.build_acceleration_structures(&[], tlas, &[TlasInstance { blas, transform: translate(0.0, 0.0), custom_index: 20, mask: 0xff, cutout: false }]);
    g.dispatch(t.pipe, &[Bind::new(0, 0, Res::Tlas(tlas)), Bind::new(0, 1, Res::StorageImage(t.out))], [W.div_ceil(8), H.div_ceil(8), 1]);
    let px = f32s(&g.read_image(t.out).expect("standalone read-back"));
    for (i, p) in px.chunks_exact(4).enumerate() {
        // Through the holes to mesh 0.
        let want = if i as u32 % W % 2 == 0 { [21.0, 6.0] } else { [20.0, 10.0] };
        assert!(near(p[0], want[0]) && near(p[1], want[1]), "pixel {i}: {p:?}, want {want:?}");
    }
}

/// A person: two moving meshes in one BLAS, next to a BLAS of one mesh, all
/// in one call.
#[test]
fn joined_blas_updated_in_place() {
    let _one = one_device();
    let Some(mut g) = rt_device() else { return };
    let t = trace_setup(&mut g);
    let verts = g.create_buffer("three", 108, BufferUsage::GEOMETRY);
    let idx = g.create_buffer("idx", 12, BufferUsage::GEOMETRY);
    g.write_buffer(idx, 0, &bytes_u32(&[0, 1, 2]));
    let desc = BlasDesc { vertex_count: 3, index_count: 3, opaque: true, fast_build: false, refit: true, micromap: None };
    let (blas, other) = (g.create_joined_blas(&[desc, desc]), g.create_blas(&desc));
    let tlas = g.create_tlas(2);
    let instances = [(blas, 5), (other, 9)].map(|(blas, custom_index)| TlasInstance { blas, transform: translate(0.0, 0.0), custom_index, mask: 0xff, cutout: false });
    for (frame, z) in [[0.0, -3.0, -9.0], [-4.0, 1.0, -9.0], [2.5, -1.0, -9.0], [-6.0, -7.0, -5.0]].into_iter().enumerate() {
        g.write_buffer(verts, 0, &z.map(triangle).concat());
        let build = |blas, k: u32| BlasBuild { blas, vertices: verts, first_vertex: 3 * k, vertex_stride: 12, indices: idx, first_index: 0, update: frame > 0 };
        g.build_acceleration_structures(&[build(blas, 0), build(blas, 1), build(other, 2)], tlas, &instances);
        let p = trace(&mut g, &t, tlas, 0xff)[0];
        // The nearest of the three.
        let want = [(5.0, 10.0), (5.0, 9.0), (5.0, 7.5), (9.0, 15.0)][frame];
        assert!(near(p[0], want.0) && near(p[1], want.1), "frame {frame}: {p:?}");
    }
}

#[test]
fn blas_updated_in_place() {
    let _one = one_device();
    let Some(mut g) = rt_device() else { return };
    let t = trace_setup(&mut g);
    let verts = g.create_buffer("verts", 36, BufferUsage::GEOMETRY);
    let idx = g.create_buffer("idx", 12, BufferUsage::GEOMETRY);
    g.write_buffer(idx, 0, &bytes_u32(&[0, 1, 2]));
    let blas = g.create_blas(&BlasDesc { vertex_count: 3, index_count: 3, opaque: true, fast_build: false, refit: true, micromap: None });
    let tlas = g.create_tlas(1);
    let instances = [TlasInstance { blas, transform: translate(0.0, 0.0), custom_index: 3, mask: 0xff, cutout: false }];
    for (frame, z) in [0.0, 3.0, -2.5, -40.0].into_iter().enumerate() {
        g.write_buffer(verts, 0, &triangle(z));
        let build = [BlasBuild { blas, vertices: verts, first_vertex: 0, vertex_stride: 12, indices: idx, first_index: 0, update: frame > 0 }];
        g.build_acceleration_structures(&build, tlas, &instances);
        let p = trace(&mut g, &t, tlas, 0xff)[0];
        assert!(near(p[0], 3.0) && near(p[1], 10.0 - z), "z = {z}: {p:?}");
    }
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
    let _one = one_device();
    let Some(mut g) = device() else { return };
    let array = |g: &mut RtDx12, layers| {
        let usage = ImageUsage { sampled: true, ..Default::default() };
        g.create_image_mips(&ImageDesc { label: "layers", width: 16, height: 16, layers, format: Format::Rgba8Unorm, usage }, 3)
    };
    let fill = |g: &mut RtDx12, i, layer: u32| {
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
    let px = f32s(&g.read_image(out).unwrap());
    let got: Vec<u32> = px.chunks_exact(4).map(|p| (p[0] * 255.0).round() as u32).collect();
    assert_eq!(got, (0..9).map(|i| i * 5 + 5).collect::<Vec<_>>());
}

/// Writes `v` into pixel `x` of a row.
const PUT: &str = r#"
@group(0) @binding(0) var<uniform> u: vec4<u32>;
@group(0) @binding(1) var out_img: texture_storage_2d<r32float, write>;
@compute @workgroup_size(1)
fn main() {
    textureStore(out_img, vec2<i32>(i32(u.y), 0), vec4<f32>(f32(u.x), 0.0, 0.0, 1.0));
}
"#;

/// The heap every Direct3D 12 user shares has no 4096 slots in a row left
/// (only holes of 1024): frames are still drawn, right, and without taking
/// more of it with every frame.
#[test]
fn draws_on_when_the_view_heap_is_nearly_full() {
    let _one = one_device();
    let Some(mut g) = device() else { return };
    let ctx = g.context().clone();
    let pipe = g.compute_pipeline("test put", PUT, "main");
    const N: u32 = 64;
    let out = g.create_image(&ImageDesc {
        label: "out",
        width: N,
        height: 1,
        layers: 1,
        format: Format::R32Float,
        usage: ImageUsage { sampled: false, storage: true, target: false },
    });
    let ub = g.create_buffer("u", 16, BufferUsage::UNIFORM);
    let binds = [Bind::new(0, 0, uniform(ub, 16)), Bind::new(0, 1, Res::StorageImage(out))];

    let mut held = Vec::new();
    for len in [1024, 1] {
        while let Ok(v) = rhi_dx12::rt::ViewRange::new(&ctx, len) {
            held.push(Some(v));
        }
    }
    assert_eq!(ctx.view_heap_room(), (0, 0));
    for i in 0..8 {
        held[i * 2] = None;
    }
    assert_eq!(ctx.view_heap_room(), (8 * 1024, 1024));

    let mut least = u32::MAX;
    // Enough frames to go around every hole more than once.
    for frame in 0..200u32 {
        for x in 0..N {
            g.write_buffer(ub, 0, &bytes_u32(&[frame * 100 + x, x, 0, 0]));
            g.dispatch(pipe, &binds, [1, 1, 1]);
        }
        let want: Vec<f32> = (0..N).map(|x| (frame * 100 + x) as f32).collect();
        assert_eq!(f32s(&g.read_image(out).unwrap()), want, "frame {frame}");
        least = least.min(ctx.view_heap_room().0);
    }
    eprintln!("{}; least free {least}", ctx.view_heap_report());
    assert!(least >= 4 * 1024, "the frames took more and more of the heap: {least} slots left");
}
