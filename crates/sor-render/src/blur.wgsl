// Motion blur (see `photo.rs`), on each texel's own motion: native models
// and levels give per-texel motion vectors (skinned joints included, so a
// swinging arm or sword blurs along its swing); texels they did not draw
// (sky, the game's own GS-drawn parts) move by the camera alone (depth
// reprojected with last tick's camera). Motion is always one game tick
// long, also in in-between frames, so the blur is the same length at any
// frame rate. Reconstruction after McGuire et al. 2012 ("A reconstruction
// filter for plausible motion blur"): tile max velocity, its 3x3
// neighbourhood, then samples along it weighted by depth so moving things
// smear over what is behind them and not the other way round.
// Runs on the frame buffer after the frame's 3D, before the HUD.

struct U {
    // Texel (x, y), depth value, 1 -> homogeneous world, this frame.
    world_from_pixel: mat4x4<f32>,
    // World -> texel and depth, one tick before.
    prev_pixel_from_world: mat4x4<f32>,
    // xyz: the eye.
    eye: vec4<f32>,
    // x, y: picture size; z: shutter (share of a tick); w: longest blur
    // radius in texels.
    size: vec4<f32>,
    // x: motion vectors given; y, z: texels per GS pixel; w: tile size.
    motion: vec4<f32>,
    // x: camera motion usable; y: zero motion means none (no marker);
    // z: frame (noise); w: samples.
    misc: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var lin: sampler;
@group(0) @binding(3) var depth: texture_2d<f32>;
@group(0) @binding(4) var mv: texture_2d<f32>;
@group(0) @binding(5) var vel: texture_2d<f32>;
@group(0) @binding(6) var nbr: texture_2d<f32>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VOut {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VOut;
    o.pos = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    o.uv = uv;
    return o;
}

// Each texel's blur: xy = radius vector in texels (half the smear), z =
// distance from the eye / 1024 (60000 = sky).
@fragment
fn fs_vel(i: VOut) -> @location(0) vec4<f32> {
    let p = i.pos.xy;
    let ip = vec2<i32>(p);
    let dd = vec2<i32>(textureDimensions(depth));
    let d = textureLoad(depth, clamp(ip, vec2<i32>(0), dd - 1), 0).r;
    // Sky and cleared texels: a far point, so the camera's turn shows.
    let dz = select(1e-6, d, d > 0.0);
    let h = u.world_from_pixel * vec4<f32>(p, dz, 1.0);
    var z = 60000.0;
    var v = vec2<f32>(0.0);
    var cam = vec2<f32>(0.0);
    if (abs(h.w) > 1e-20) {
        let w = h.xyz / h.w;
        if (d > 0.0) {
            z = min(length(w - u.eye.xyz) / 1024.0, 59000.0);
        }
        let q = u.prev_pixel_from_world * vec4<f32>(w, 1.0);
        if (q.w > 1e-6 && u.misc.x > 0.5) {
            cam = p - q.xy / q.w;
        }
    }
    v = cam;
    if (u.motion.x > 0.5) {
        let md = vec2<i32>(textureDimensions(mv));
        let m = textureLoad(mv, clamp(ip, vec2<i32>(0), md - 1), 0).xy;
        let none = abs(m.x) > 30000.0 || (u.misc.y > 0.5 && m.x == 0.0 && m.y == 0.0);
        if (!none) {
            // Previous minus current, in GS pixels.
            v = -m * u.motion.yz;
        }
    }
    v = v * (u.size.z * 0.5);
    let l = length(v);
    if (l > u.size.w) {
        v = v * (u.size.w / l);
    }
    return vec4<f32>(v, z, 1.0);
}

fn longer(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return select(a, b, dot(b, b) > dot(a, a));
}

// Longest blur of each tile's row of texels (x), then of its column (y).
@fragment
fn fs_tile_x(i: VOut) -> @location(0) vec4<f32> {
    let t = i32(u.motion.w);
    let y = i32(i.pos.y);
    let x0 = i32(i.pos.x) * t;
    let sz = vec2<i32>(textureDimensions(vel));
    var m = vec2<f32>(0.0);
    for (var k = 0; k < t; k = k + 1) {
        let x = x0 + k;
        if (x >= sz.x) {
            break;
        }
        m = longer(m, textureLoad(vel, vec2<i32>(x, y), 0).xy);
    }
    return vec4<f32>(m, 0.0, 1.0);
}

@fragment
fn fs_tile_y(i: VOut) -> @location(0) vec4<f32> {
    let t = i32(u.motion.w);
    let x = i32(i.pos.x);
    let y0 = i32(i.pos.y) * t;
    let sz = vec2<i32>(textureDimensions(vel));
    var m = vec2<f32>(0.0);
    for (var k = 0; k < t; k = k + 1) {
        let y = y0 + k;
        if (y >= sz.y) {
            break;
        }
        m = longer(m, textureLoad(vel, vec2<i32>(x, y), 0).xy);
    }
    return vec4<f32>(m, 0.0, 1.0);
}

// Longest blur among each tile and its eight neighbours.
@fragment
fn fs_neighbor(i: VOut) -> @location(0) vec4<f32> {
    let c = vec2<i32>(i.pos.xy);
    let sz = vec2<i32>(textureDimensions(vel));
    var m = vec2<f32>(0.0);
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            let q = clamp(c + vec2<i32>(dx, dy), vec2<i32>(0), sz - 1);
            m = longer(m, textureLoad(vel, q, 0).xy);
        }
    }
    return vec4<f32>(m, 0.0, 1.0);
}

fn cone(d: f32, l: f32) -> f32 {
    return clamp(1.0 - d / l, 0.0, 1.0);
}

fn cylinder(d: f32, l: f32) -> f32 {
    return 1.0 - smoothstep(0.95 * l, 1.05 * l, d);
}

@fragment
fn fs_blur(i: VOut) -> @location(0) vec4<f32> {
    let ip = vec2<i32>(i.pos.xy);
    let c0 = textureLoad(src, ip, 0);
    let t = u.motion.w;
    let nd = vec2<i32>(textureDimensions(nbr));
    let vn = textureLoad(nbr, clamp(vec2<i32>(i.pos.xy / t), vec2<i32>(0), nd - 1), 0).xy;
    let ln = length(vn);
    if (ln < 0.5) {
        return c0;
    }
    let vc = textureLoad(vel, ip, 0);
    let lc = max(length(vc.xy), 0.5);
    let zc = vc.z;
    let n = i32(u.misc.w);
    // Interleaved gradient noise, moved each frame: no banding.
    let fp = i.pos.xy + vec2<f32>(u.misc.z * 5.588238, u.misc.z * 5.588238);
    let j = fract(52.9829189 * fract(dot(fp, vec2<f32>(0.06711056, 0.00583715)))) - 0.5;
    let hi = vec2<i32>(u.size.xy) - 1;
    var wsum = 1.0 / lc;
    var sum = c0.rgb * wsum;
    for (var k = 0; k < n; k = k + 1) {
        let f = mix(-1.0, 1.0, (f32(k) + j + 1.0) / (f32(n) + 1.0));
        let sp = clamp(vec2<i32>(round(i.pos.xy + vn * f - vec2<f32>(0.5))), vec2<i32>(0), hi);
        let vs4 = textureLoad(vel, sp, 0);
        let ls = max(length(vs4.xy), 0.5);
        let zs = vs4.z;
        let dist = abs(f) * ln;
        let soft = max(0.02 * min(zc, zs), 0.002);
        // In front of this texel / behind it.
        let fg = clamp(1.0 - (zs - zc) / soft, 0.0, 1.0);
        let bg = clamp(1.0 - (zc - zs) / soft, 0.0, 1.0);
        let w = fg * cone(dist, ls) + bg * cone(dist, lc) + cylinder(dist, ls) * cylinder(dist, lc) * 2.0;
        sum = sum + textureLoad(src, sp, 0).rgb * w;
        wsum = wsum + w;
    }
    return vec4<f32>(sum / wsum, c0.a);
}
