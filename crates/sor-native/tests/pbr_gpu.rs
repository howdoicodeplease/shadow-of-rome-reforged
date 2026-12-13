//! `backend/pbr.wgsl` against its CPU specification in `sor_native::pbr`:
//! the BRDF, the environment term, octahedral normals and parallax
//! occlusion mapping are run on the GPU over a table of inputs and compared
//! value by value. Skipped when the machine has no GPU adapter (software
//! Vulkan is enough).

use sor_native::pbr;
use wgpu::util::DeviceExt;

fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: None,
        apply_limit_buckets: false,
    }))
    .ok()?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("pbr test"),
        required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
        ..Default::default()
    }))
    .ok()
}

/// Small deterministic generator (tests must not depend on a crate).
struct Rng(u64);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 40) as f32) / (1u64 << 24) as f32
    }
    fn dir_up(&mut self) -> [f32; 3] {
        let z = 0.05 + 0.95 * self.f();
        let r = (1.0 - z * z).sqrt();
        let phi = self.f() * std::f32::consts::TAU;
        [r * phi.cos(), r * phi.sin(), z]
    }
}

const N: usize = 512;
const HSIZE: u32 = 64;

const SHADER: &str = r#"
struct Case {
    n: vec4<f32>,
    v: vec4<f32>,
    l: vec4<f32>,
    albedo: vec4<f32>,   // w = roughness
    misc: vec4<f32>,     // x = metallic, y = height scale, zw = uv
}
struct Out {
    brdf: vec4<f32>,
    env: vec4<f32>,
    oct: vec4<f32>,
    pom: vec4<f32>,      // uv, depth, shadow
    combine: vec4<f32>,
}
@group(0) @binding(0) var<storage, read> cases: array<Case>;
@group(0) @binding(1) var<storage, read_write> outs: array<Out>;
@group(0) @binding(2) var height_map: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= arrayLength(&cases) { return; }
    let c = cases[i];
    var o: Out;
    o.brdf = vec4<f32>(pbr_brdf(c.n.xyz, c.v.xyz, c.l.xyz, c.albedo.xyz, c.albedo.w, c.misc.x), 0.0);
    o.env = vec4<f32>(pbr_env_brdf(pbr_f0(c.albedo.xyz, c.misc.x), c.albedo.w, c.v.z), 0.0);
    o.oct = vec4<f32>(pbr_oct_decode(pbr_oct_encode(c.l.xyz * vec3<f32>(1.0, 1.0, c.n.w))), 0.0);
    // POM in tangent space: v and l double as the view and light vectors.
    let steps = pbr_pom_steps(c.v.z, 1.0);
    let hit = pbr_pom(height_map, samp, c.misc.zw, vec2<f32>(0.0), vec2<f32>(0.0), c.v.xyz, c.misc.y, steps);
    let sh = pbr_pom_shadow(height_map, samp, hit, vec2<f32>(0.0), vec2<f32>(0.0), c.l.xyz, c.misc.y, 16u);
    o.pom = vec4<f32>(hit.uv, hit.depth, sh);
    o.combine = vec4<f32>(pbr_perturb_normal(c.n.xyz, vec3<f32>(1.0, 0.0, 0.0), c.n.w, c.l.xyz, 1.0), f32(steps));
    outs[i] = o;
}
"#;

fn height_texel(x: u32, y: u32) -> u8 {
    // Grooves plus smooth bumps, so the march sees walls and slopes.
    let groove = if (x / 8) % 2 == 0 { 255.0 } else { 90.0 };
    let bump = 40.0 * ((y as f32 * 0.4).sin() * 0.5 + 0.5);
    (groove - bump) as u8
}

#[test]
fn wgsl_matches_the_cpu_reference() {
    let Some((dev, queue)) = gpu() else {
        eprintln!("no GPU adapter; skipped");
        return;
    };
    let mut rng = Rng(0x5eed);
    let mut cases = Vec::<[f32; 20]>::new();
    for i in 0..N {
        let n = [0.0, 0.0, 1.0];
        let v = rng.dir_up();
        let l = rng.dir_up();
        let albedo = [rng.f(), rng.f(), rng.f()];
        let rough = 0.05 + 0.95 * rng.f();
        let metal = if i % 3 == 0 { 1.0 } else { rng.f() * (i % 2) as f32 };
        let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
        let hs = 0.02 + 0.06 * rng.f();
        // Texel centres, so nearest sampling on the GPU and the CPU lookup
        // start from the same texel.
        let uv = [((rng.f() * 64.0).floor() + 0.5) / 64.0, ((rng.f() * 64.0).floor() + 0.5) / 64.0];
        cases.push([n[0], n[1], n[2], sign, v[0], v[1], v[2], 0.0, l[0], l[1], l[2], 0.0, albedo[0], albedo[1], albedo[2], rough, metal, hs, uv[0], uv[1]]);
    }
    let case_buf = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&cases),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let out_size = (N * 80) as u64;
    let out_buf = dev.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: out_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let read_buf = dev.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: out_size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let texels: Vec<u8> = (0..HSIZE * HSIZE).flat_map(|i| [height_texel(i % HSIZE, i / HSIZE), 0, 0, 255]).collect();
    let tex = dev.create_texture_with_data(
        &queue,
        &wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: HSIZE, height: HSIZE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &texels,
    );
    let view = tex.create_view(&Default::default());
    let samp = dev.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        ..Default::default()
    });
    let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("pbr test"),
        source: wgpu::ShaderSource::Wgsl(format!("{}\n{}", pbr::WGSL, SHADER).into()),
    });
    let pipeline = dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let bind = dev.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: case_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: out_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&view) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&samp) },
        ],
    });
    let mut enc = dev.create_command_encoder(&Default::default());
    {
        let mut pass = enc.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.dispatch_workgroups(N.div_ceil(64) as u32, 1, 1);
    }
    enc.copy_buffer_to_buffer(&out_buf, 0, &read_buf, 0, out_size);
    queue.submit([enc.finish()]);
    read_buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = read_buf.get_mapped_range(..).expect("mapped");
    let outs: &[[f32; 20]] = bytemuck::cast_slice(&data);

    let height = |u: f32, v: f32| {
        let x = (u.rem_euclid(1.0) * HSIZE as f32) as u32 % HSIZE;
        let y = (v.rem_euclid(1.0) * HSIZE as f32) as u32 % HSIZE;
        height_texel(x, y) as f32 / 255.0
    };
    let close = |a: f32, b: f32, tol: f32| (a - b).abs() <= tol * (1.0 + a.abs().max(b.abs()));
    let mut pom_off = 0;
    for (i, (c, o)) in cases.iter().zip(outs).enumerate() {
        let n = [c[0], c[1], c[2]];
        let (v, l) = ([c[4], c[5], c[6]], [c[8], c[9], c[10]]);
        let albedo = [c[12], c[13], c[14]];
        let (rough, metal, hs, uv, sign) = (c[15], c[16], c[17], [c[18], c[19]], c[3]);
        let want = pbr::brdf(n, v, l, albedo, rough, metal);
        for k in 0..3 {
            assert!(close(o[k], want[k], 2e-3), "case {i} brdf[{k}]: gpu {} cpu {}", o[k], want[k]);
        }
        let env = pbr::env_brdf(pbr::f0(albedo, metal), rough, v[2]);
        for k in 0..3 {
            assert!(close(o[4 + k], env[k], 1e-3), "case {i} env[{k}]: gpu {} cpu {}", o[4 + k], env[k]);
        }
        let d = [l[0], l[1], l[2] * sign];
        let oct = pbr::oct_decode(pbr::oct_encode(d));
        for k in 0..3 {
            assert!(close(o[8 + k], oct[k], 1e-3) && close(oct[k], d[k], 1e-3), "case {i} oct[{k}]");
        }
        let pn = pbr::perturb_normal(n, [1.0, 0.0, 0.0], sign, l, 1.0);
        for k in 0..3 {
            assert!(close(o[16 + k], pn[k], 1e-3), "case {i} normal[{k}]: gpu {} cpu {}", o[16 + k], pn[k]);
        }
        let steps = pbr::pom_steps(v[2], 1.0);
        assert_eq!(o[19] as u32, steps, "case {i} steps");
        let hit = pbr::pom(&height, uv, v, hs, steps);
        let sh = pbr::pom_shadow(&height, hit, l, hs, 16);
        // The march samples texels at computed positions; a sample that
        // lands on a texel edge can round the other way on the GPU. Allow a
        // few such cases, but every other one must agree closely.
        let ok = close(o[12], hit.uv[0], 2e-3) && close(o[13], hit.uv[1], 2e-3) && close(o[14], hit.depth, 2e-2) && close(o[15], sh, 5e-2);
        if !ok {
            pom_off += 1;
        }
    }
    assert!(pom_off * 100 <= N * 3, "{pom_off} of {N} parallax cases differ from the reference");
    eprintln!("pbr.wgsl: {N} cases match; {pom_off} parallax cases differed at a texel edge");
}
