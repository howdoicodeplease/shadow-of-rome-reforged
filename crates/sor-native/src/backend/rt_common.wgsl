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
    lights: array<RtLight, 32>,
    // An area lit by real lights (`rt::relight`; all zero elsewhere).
    // xyz: lowest corner of the inside of the level; w: 1 = on.
    room_lo: vec4<f32>,
    // xyz: highest corner; w: faces that are open sky (bits 1 -x, 2 +x,
    // 4 -y, 8 +y, 16 -z, 32 +z).
    room_hi: vec4<f32>,
    // rgb: sky seen past those faces; w: exposure.
    room_sky: vec4<f32>,
    // rgb: light of the bounces that are not traced.
    room_ambient: vec4<f32>,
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

// Real lights stand in for the level's stored light in this area. The
// passes then work in linear light throughout.
fn rt_room() -> bool {
    return frame.room_lo.w > 0.5;
}

// ... and it lies under the open sky: rays that leave it see `room_sky`.
fn rt_outdoors() -> bool {
    return frame.room_lo.w > 1.5;
}

// Distance along a ray to where it leaves the level's inside (0 when it
// starts outside): beyond is a painted backdrop.
fn rt_room_exit(origin: vec3<f32>, dir: vec3<f32>) -> f32 {
    if any(origin < frame.room_lo.xyz) || any(origin > frame.room_hi.xyz) {
        return 0.0;
    }
    let inv = 1.0 / select(dir, vec3<f32>(1e-9), abs(dir) < vec3<f32>(1e-9));
    let far = max((frame.room_lo.xyz - origin) * inv, (frame.room_hi.xyz - origin) * inv);
    return min(far.x, min(far.y, far.z));
}

// What a ray that hit nothing inside sees: the sky through an open face.
fn rt_room_sky(origin: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
    if rt_outdoors() {
        // Below the horizon: the ground beyond the level.
        return frame.room_sky.rgb * mix(0.3, 1.0, smoothstep(-0.1, 0.1, dir.y));
    }
    let p = origin + dir * rt_room_exit(origin, dir);
    let a = abs(p - frame.room_lo.xyz);
    let b = abs(p - frame.room_hi.xyz);
    let m = min(min(a.x, min(a.y, a.z)), min(b.x, min(b.y, b.z)));
    var bit = 32u;
    if m == a.x { bit = 1u; } else if m == b.x { bit = 2u; }
    else if m == a.y { bit = 4u; } else if m == b.y { bit = 8u; }
    else if m == a.z { bit = 16u; }
    return select(frame.room_ambient.rgb, frame.room_sky.rgb, (u32(frame.room_hi.w) & bit) != 0u);
}

// A window's light arriving from distance `d` along `l` (to the window):
// share of its radiance, for a disc of radius `r` facing heading `yaw`.
fn rt_window(l: vec3<f32>, d: f32, r: f32, yaw: f32) -> f32 {
    let c = max(dot(-l, vec3<f32>(sin(yaw), 0.0, cos(yaw))), 0.0);
    return r * r * c / (d * d + r * r);
}

// A lamp's or flame's light arriving from distance `d` (`k` = 1 / where it
// ends): inverse square from a fifth of its reach on, eased out at the end.
// `fall` in tools/relight-fit is the same.
fn rt_lamp(d: f32, k: f32) -> f32 {
    let x = d * k;
    let e = max(0.0, 1.0 - x * x);
    return e * e / (1.0 + 25.0 * x * x);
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
