// Path tracing (`rt::pt`): the parameter block, the light list and small
// helpers shared by every pt_ pass. Prepended after pbr.wgsl and
// rt_common.wgsl (whose `frame` record is filled for these passes too:
// world_from_pixel, prev_pixel_from_world, camera, size, p0.y max distance,
// p0.w ray bias, counts.x frame index; see `pt.rs`).
//
// Units and conventions:
// - Everything is linear light. The game's colours (textures, vertex light,
//   light colours) are display-referred; they are decoded with a 2.2 power
//   (`pt_lin`), so `encode(decode(a) * decode(b)) = a * b` and a surface
//   lit exactly as the PS2 lit it comes out exactly as the PS2 drew it.
// - A light's colour is radiance scaled so that a white Lambertian surface
//   facing it reflects that colour: diffuse = albedo * colour * cos (the
//   1/pi of the BRDF and the pi of the irradiance cancel). Specular uses
//   pi * D * V * F * cos with the same colour.
// - Diffuse albedo = base * (1 - metal) (no Fresnel loss term), specular
//   albedo = pbr_env_brdf(F0, roughness, n.v), F0 = mix(0.04, base, metal).

struct PtParams {
    // World -> this frame's (texel x, texel y, depth, w); w is the linear
    // view depth.
    pixel_from_world: mat4x4<f32>,
    // x: light count, y: light candidates per pixel (RIS), z: spatial
    // neighbours, w: flags (PT_*).
    counts: vec4<u32>,
    // x: GI paths per pixel, y: bounces (1 or 2), z: frame index, w: 1 =
    // history dropped this frame.
    counts2: vec4<u32>,
    // x: DI temporal M cap, y: GI temporal M cap, z: spatial radius
    // (pixels), w: roughest surface that gets a specular ray.
    reuse: vec4<f32>,
    // rgb: sky radiance (linear); w: baked-light fill (0..1).
    sky: vec4<f32>,
    // x: firefly clamp (luminance), y: history cap (frames), z: exposure,
    // w: longest ray.
    misc: vec4<f32>,
    // x: how many of the first lights are directional (weighed every frame
    // at every pixel; the rest are point lights, sampled), y: skin
    // scattering on, z: its radius x 1000, w: more flags (PT2_*).
    counts3: vec4<u32>,
}

const PT_RESTIR: u32 = 1u;
const PT_FEEDBACK: u32 = 2u;
const PT_DENOISE: u32 = 4u;

@group(0) @binding(9) var<uniform> pt: PtParams;

// Flags that stay as they are while the game runs, filled in when the source
// is put together (`sources::settled` in pt.rs): the ways not taken are then
// not in the compiled shader at all.
const PT_NEVER: u32 = 0u;
const PT_ALWAYS: u32 = 0u;
const PT2_NEVER: u32 = 0u;
const PT2_ALWAYS: u32 = 0u;

fn pt_flag(bit: u32) -> bool {
    if (bit & PT_NEVER) != 0u {
        return false;
    }
    if (bit & PT_ALWAYS) != 0u {
        return true;
    }
    return (pt.counts.w & bit) != 0u;
}

// Second flag word (`flags2` in pt.rs).
const PT2_DI_EXACT: u32 = 1u;
const PT2_SHARC_LEAN: u32 = 2u;
const PT2_GI_QUARTER: u32 = 4u;
const PT2_GI_QUAD: u32 = 8u;
// An in-between frame: kept bounce samples only (`gi_initial`). Bits 8-9:
// the turn of the frames that trace new ones.
const PT2_GI_KEEP: u32 = 16u;
const PT2_SPEC_HALF: u32 = 32u;
// Kept and borrowed bounce samples are held to `GI_GAIN` / `GI_GAIN_NEAR`.
const PT2_GI_GAIN: u32 = 1024u;
// The lights come with lists of which reach where (`rt::light_grid`).
const PT2_LIGHT_GRID: u32 = 64u;
// Last frame's light picks were not kept (`di_main`).
const PT2_DI_NEW: u32 = 128u;

fn pt_flag2(bit: u32) -> bool {
    if (bit & PT2_NEVER) != 0u {
        return false;
    }
    if (bit & PT2_ALWAYS) != 0u {
        return true;
    }
    return (pt.counts3.w & bit) != 0u;
}

// Display-referred colour to linear.
fn pt_lin(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn pt_lin_depth(world: vec3<f32>) -> f32 {
    return (pt.pixel_from_world * vec4<f32>(world, 1.0)).w;
}

// Finite and below 1e30, by bit pattern (a compiler may fold `x == x`).
fn pt_finite(x: f32) -> bool {
    return (bitcast<u32>(x) & 0x7f800000u) != 0x7f800000u && abs(x) < 1e30;
}

fn pt_finite3(c: vec3<f32>) -> vec3<f32> {
    // NaN and infinity never leave a pass.
    let ok = pt_finite(c.x) && pt_finite(c.y) && pt_finite(c.z);
    return select(vec3<f32>(0.0), c, ok);
}

fn pt_clamp_luma(c: vec3<f32>, cap: f32) -> vec3<f32> {
    let f = pt_finite3(max(c, vec3<f32>(0.0)));
    let l = rt_luma(f);
    return f * select(1.0, cap / max(l, 1e-6), l > cap);
}

// Per-invocation random numbers (PCG), seeded from pixel, frame and pass.
var<private> pt_seed: u32;
// Blue-noise sampling: this pixel and the next sample dimension.
var<private> pt_pixel: vec2<f32>;
var<private> pt_dim: u32;

const PT_BLUE: u32 = 16u;
// Old GI reuse: one shadow ray per spatial neighbour (SOR_PT_GI_VIS=each).
const PT_GI_VIS_EACH: u32 = 64u;
const PT_GI_HALF: u32 = 128u;
// Old GI half pattern: a per-pixel checkerboard (SOR_PT_GI_HALF_PATTERN=pixel).
// Default: 8x8 blocks, so whole GPU warps skip their bounce rays.
const PT_GI_HALF_PIXEL: u32 = 512u;
// GI half per frame: a kept sample is checked with one shadow ray.
const PT_GI_HALF_CHECK: u32 = 2048u;

fn pt_seed_init(pixel: vec2<i32>, salt: u32) {
    pt_seed = rt_pcg(u32(pixel.x) * 1973u + rt_pcg(u32(pixel.y) * 9277u + rt_pcg(pt.counts2.z * 26699u + salt)));
    pt_pixel = vec2<f32>(pixel);
    pt_dim = salt * 8u;
}

// Interleaved gradient noise: neighbouring pixels get well-spread values
// (blue-noise-like error), moved on each frame along the golden sequence.
fn pt_ign(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

// Random numbers for the first, most visible sample dimensions: blue noise
// across the screen and frames (F1 "Blue-noise sampling"), else white.
fn pt_blue() -> f32 {
    if !pt_flag(PT_BLUE) {
        return pt_rand();
    }
    let d = f32(pt_dim);
    pt_dim += 1u;
    let f = f32(pt.counts2.z % 1024u);
    let shift = vec2<f32>(d * 19.0, d * 47.0);
    return fract(pt_ign(pt_pixel + shift) + f * 0.61803398875);
}

fn pt_blue2() -> vec2<f32> {
    let a = pt_blue();
    return vec2<f32>(a, pt_blue());
}

fn pt_rand() -> f32 {
    pt_seed = rt_pcg(pt_seed);
    return f32(pt_seed >> 8u) / 16777216.0;
}

fn pt_rand2() -> vec2<f32> {
    let a = pt_rand();
    return vec2<f32>(a, pt_rand());
}

// Specular reflectance of one light direction times pi times cos (see the
// conventions above).
fn pt_spec_brdf(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, f0: vec3<f32>, roughness: f32) -> vec3<f32> {
    let n_dot_l = dot(n, l);
    if n_dot_l <= 0.0 {
        return vec3<f32>(0.0);
    }
    let r = clamp(roughness, PBR_MIN_ROUGHNESS, 1.0);
    let a = r * r;
    let h = normalize(v + l);
    let n_dot_v = max(abs(dot(n, v)), 1e-4);
    let n_dot_h = clamp(dot(n, h), 0.0, 1.0);
    let v_dot_h = clamp(dot(v, h), 0.0, 1.0);
    return pbr_d_ggx(n_dot_h, a) * pbr_v_smith(n_dot_l, n_dot_v, a) * pbr_f_schlick(f0, v_dot_h) * (PBR_PI * n_dot_l);
}

// The receiving surface at a pixel.
struct PtSurf {
    pos: vec3<f32>,
    n: vec3<f32>,
    v: vec3<f32>,
    diff: vec3<f32>,
    f0: vec3<f32>,
    rough: f32,
    metal: f32,
}

fn pt_surf(pixel: vec2<i32>, depth: f32, nr: vec4<f32>, base: vec3<f32>) -> PtSurf {
    var s: PtSurf;
    s.pos = rt_world(pixel, depth);
    s.n = pbr_oct_decode(nr.xy);
    s.v = normalize(frame.camera.xyz - s.pos);
    s.rough = clamp(nr.z, 0.0, 1.0);
    s.metal = clamp(nr.w, 0.0, 1.0);
    s.diff = base * (1.0 - s.metal);
    // Below 0: a matte figure (`fs_pt`).
    s.f0 = select(pbr_f0(base, s.metal), PBR_MATTE, nr.w < -0.5);
    if s.f0.x >= 0.0 {
        s.f0 = pbr_fuzz_f0(pbr_dull(s.f0, base, s.rough, s.metal), nr.w);
    }
    return s;
}

fn pt_spec_albedo(s: PtSurf) -> vec3<f32> {
    let n_dot_v = max(abs(dot(s.n, s.v)), 1e-4);
    return clamp(pbr_env_brdf(s.f0, clamp(s.rough, PBR_MIN_ROUGHNESS, 1.0), n_dot_v), vec3<f32>(0.0), vec3<f32>(1.0));
}

// Last frame's pixel of a point this frame sees at `pixel` with motion
// vector `mv` (current minus previous, texels).
fn pt_prev_pixel(pixel: vec2<i32>, mv: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(pixel) + 0.5 - mv;
}

fn pt_in_bounds(p: vec2<i32>) -> bool {
    return all(p >= vec2<i32>(0)) && all(p < vec2<i32>(frame.size.xy));
}

// Geometry history record: (normal xyz, linear depth); 0 = nothing.
fn pt_similar(g: vec4<f32>, n: vec3<f32>, lin_depth: f32, depth_tol: f32, normal_tol: f32) -> bool {
    return g.w > 0.0 && abs(g.w - lin_depth) <= depth_tol * lin_depth && dot(g.xyz, n) >= normal_tol;
}
