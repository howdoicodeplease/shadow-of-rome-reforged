// Shared by the ray tracing passes: the frame record and small helpers.
// Prepended after pbr.wgsl.

struct RtLight {
    // xyz: direction to the light (directional) or position (point);
    // w: 0 directional, 1 point.
    pos_dir: vec4<f32>,
    // rgb: radiance scale; w: angular radius of the light's disc in
    // radians (directional, for soft shadows), or 1 / range (point: the
    // game's falloff is max(0, 1 - d^2 / range^2)).
    color: vec4<f32>,
}

// `rt::GpuFrame`.
struct RtFrame {
    // (pixel x, pixel y, depth-buffer value, 1) -> homogeneous world.
    world_from_pixel: mat4x4<f32>,
    // World -> last frame's (pixel x, pixel y, depth, w), before the divide.
    prev_pixel_from_world: mat4x4<f32>,
    // xyz: eye position; w: the depth value that means "nothing drawn".
    camera: vec4<f32>,
    // Full-resolution size, then trace-resolution size, in texels.
    size: vec4<f32>,
    // ao radius, max ray distance, reflection roughness cutoff, ray bias.
    p0: vec4<f32>,
    // motion scale (texels per motion unit), firefly clamp, prelit gain,
    // history cap (frames).
    p1: vec4<f32>,
    // rgb: ambient / sky radiance for rays that leave the scene.
    ambient: vec4<f32>,
    // frame index, light count, flags, resolution divisor.
    counts: vec4<u32>,
    // sub-pixel x, y inside the divisor block; lights with shadow rays;
    // 1 = drop history.
    extra: vec4<u32>,
    lights: array<RtLight, 4>,
}

const RT_SHADOWS: u32 = 1u;
const RT_AO: u32 = 2u;
const RT_GI: u32 = 4u;
const RT_REFLECTIONS: u32 = 8u;
const RT_FEEDBACK: u32 = 16u;
const RT_MOTION: u32 = 32u;
const RT_DENOISE: u32 = 64u;

fn rt_luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

@group(0) @binding(0) var<uniform> frame: RtFrame;

// World position of a full-resolution pixel centre with depth `d`.
fn rt_world(pixel: vec2<i32>, d: f32) -> vec3<f32> {
    let h = frame.world_from_pixel * vec4<f32>(vec2<f32>(pixel) + 0.5, d, 1.0);
    return h.xyz / h.w;
}

// The full-resolution pixel a trace-resolution pixel stands for this frame.
fn rt_full_pixel(p: vec2<i32>) -> vec2<i32> {
    let div = i32(frame.counts.w);
    let full = p * div + vec2<i32>(frame.extra.xy);
    return min(full, vec2<i32>(frame.size.xy) - 1);
}

fn rt_flag(bit: u32) -> bool {
    return (frame.counts.z & bit) != 0u;
}

fn rt_pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

// Two uniform numbers in [0, 1) for a pixel, frame and sample dimension:
// a per-pixel hash shifted along the R2 low-discrepancy sequence over time,
// so each pixel's samples cover the domain evenly as frames accumulate.
fn rt_rand2(pixel: vec2<i32>, frame_index: u32, dim: u32) -> vec2<f32> {
    let seed = rt_pcg(u32(pixel.x) + rt_pcg(u32(pixel.y) + rt_pcg(dim)));
    let h = vec2<f32>(f32(seed & 0xffffu), f32(seed >> 16u)) / 65536.0;
    let n = f32(frame_index % 1024u);
    return fract(h + n * vec2<f32>(0.7548776662466927, 0.5698402909980532));
}

// An orthonormal basis around a unit vector (Duff et al. 2017).
fn rt_basis(n: vec3<f32>) -> mat3x3<f32> {
    let s = select(-1.0, 1.0, n.z >= 0.0);
    let a = -1.0 / (s + n.z);
    let b = n.x * n.y * a;
    let t = vec3<f32>(1.0 + s * n.x * n.x * a, s * b, -s * n.x);
    let bt = vec3<f32>(b, s + n.y * n.y * a, -n.y);
    return mat3x3<f32>(t, bt, n);
}

fn rt_cosine_dir(n: vec3<f32>, u: vec2<f32>) -> vec3<f32> {
    let r = sqrt(u.x);
    let phi = 6.283185307 * u.y;
    let local = vec3<f32>(r * cos(phi), r * sin(phi), sqrt(max(1.0 - u.x, 0.0)));
    return normalize(rt_basis(n) * local);
}

// A direction inside a cone of half-angle `radius` (radians) around `d`.
fn rt_cone_dir(d: vec3<f32>, radius: f32, u: vec2<f32>) -> vec3<f32> {
    if radius <= 0.0 {
        return d;
    }
    let r = sqrt(u.x) * tan(radius);
    let phi = 6.283185307 * u.y;
    return normalize(rt_basis(d) * vec3<f32>(r * cos(phi), r * sin(phi), 1.0));
}

// Samples the GGX distribution of visible normals (Heitz 2018) and returns
// the reflected direction. `v` points away from the surface.
fn rt_ggx_reflect(n: vec3<f32>, v: vec3<f32>, a: f32, u: vec2<f32>) -> vec3<f32> {
    if a < 0.002 {
        return reflect(-v, n);
    }
    let basis = rt_basis(n);
    let ve = vec3<f32>(dot(v, basis[0]), dot(v, basis[1]), dot(v, basis[2]));
    let vh = normalize(vec3<f32>(a * ve.x, a * ve.y, ve.z));
    let lensq = vh.x * vh.x + vh.y * vh.y;
    var t1 = vec3<f32>(1.0, 0.0, 0.0);
    if lensq > 1e-8 {
        t1 = vec3<f32>(-vh.y, vh.x, 0.0) / sqrt(lensq);
    }
    let t2 = cross(vh, t1);
    let r = sqrt(u.x);
    let phi = 6.283185307 * u.y;
    let p1 = r * cos(phi);
    var p2 = r * sin(phi);
    let s = 0.5 * (1.0 + vh.z);
    p2 = (1.0 - s) * sqrt(max(1.0 - p1 * p1, 0.0)) + s * p2;
    let nh = p1 * t1 + p2 * t2 + sqrt(max(1.0 - p1 * p1 - p2 * p2, 0.0)) * vh;
    let m = normalize(vec3<f32>(a * nh.x, a * nh.y, max(nh.z, 0.0)));
    let l = reflect(-ve, m);
    let world = basis * l;
    // A sampled direction can dip under the surface at grazing angles;
    // fold it back up.
    let below = dot(world, n);
    return normalize(select(world, world - 2.0 * below * n, below < 0.0));
}
