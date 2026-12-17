// Atmosphere: height fog with light scattering, and light shafts (see
// `atmos.rs`). Runs on the frame buffer right after the frame's 3D, before
// the game's own screen effects and the HUD.
//
// Frame buffers hold display values (gamma ~2.2); the light maths happens
// in linear light and the result is encoded back.

struct U {
    // Texel (x, y), depth-buffer value, 1 -> homogeneous world position.
    world_from_pixel: mat4x4<f32>,
    // xyz: the eye; w: which way is up along world y (+1 or -1).
    eye: vec4<f32>,
    // x: extinction per world unit at the base height, y: base height
    // (along up), z: height falloff (world units), w: sky distance.
    fog: vec4<f32>,
    // xyz: direction to the sun (world), w: 1 when there is a sun.
    sun: vec4<f32>,
    // rgb: sun colour (linear), w: light shaft strength.
    sun_col: vec4<f32>,
    // xy: the sun on screen in uv (0..1), z: shafts visible (0..1).
    sun_uv: vec4<f32>,
    // xy: frame-buffer size in texels; z: scattering strength; w: distance
    // beyond which a texel counts as sky.
    size: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: U;
// The frame buffer (a copy of it), or the previous level of a chain.
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var lin: sampler;
// The depth buffer as R32Float: z / 2^bits, larger is nearer, 0 = cleared.
@group(0) @binding(3) var depth: texture_2d<f32>;
// 1x1: rgb = mean sky colour (linear), a = sky share.
@group(0) @binding(4) var sky: texture_2d<f32>;
// Half-size light shafts (linear).
@group(0) @binding(5) var shafts: texture_2d<f32>;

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

fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn to_display(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
}

// World point at texel `p` with depth value `d`; w <= 0: none.
fn world_at(p: vec2<f32>, d: f32) -> vec4<f32> {
    let h = u.world_from_pixel * vec4<f32>(p, d, 1.0);
    if (abs(h.w) < 1e-20) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    return vec4<f32>(h.xyz / h.w, 1.0);
}

// The view ray through texel `p` (unit), and the distance to what the
// depth buffer holds there (the sky distance for sky and cleared texels).
struct Ray {
    dir: vec3<f32>,
    dist: f32,
    sky: f32,
};

fn ray_at(p: vec2<f32>, d: f32) -> Ray {
    var r: Ray;
    let far_d = select(0.5, d * 0.5, d > 0.0);
    let q = world_at(p, far_d);
    var dir = q.xyz - u.eye.xyz;
    if (q.w <= 0.0 || dot(dir, dir) < 1e-6) {
        dir = vec3<f32>(0.0, 0.0, 1.0);
    }
    r.dir = normalize(dir);
    r.dist = u.fog.w;
    r.sky = 1.0;
    if (d > 0.0) {
        let w = world_at(p, d);
        r.sky = 0.0;
        if (w.w > 0.0) {
            let t = length(w.xyz - u.eye.xyz);
            r.dist = min(t, u.fog.w);
            if (t >= u.size.w) {
                r.sky = 1.0;
            }
        } else {
            // Drawn, but no point for it with this camera (a part drawn
            // with another camera): no fog, and not sky.
            r.dist = 0.0;
        }
    }
    return r;
}

fn depth_at(p: vec2<f32>) -> f32 {
    let dd = vec2<i32>(textureDimensions(depth));
    let q = clamp(vec2<i32>(p * vec2<f32>(dd) / u.size.xy), vec2<i32>(0), dd - 1);
    return textureLoad(depth, q, 0).r;
}

// Optical depth of exponential height fog along a ray of length `t`.
fn optical_depth(dir: vec3<f32>, t: f32) -> f32 {
    let up = u.eye.w;
    let h = max(u.fog.z, 1.0);
    let eh = u.eye.y * up - u.fog.y;
    let k = dir.y * up;
    let start = u.fog.x * exp(clamp(-eh / h, -30.0, 30.0));
    if (abs(k) < 1e-4) {
        return start * t;
    }
    let a = clamp(-k * t / h, -30.0, 30.0);
    return start * h * (1.0 - exp(a)) / k;
}

// Henyey-Greenstein, 1 for light scattered evenly.
fn phase(c: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / pow(max(1.0 + g2 - 2.0 * g * c, 1e-4), 1.5);
}

// ---- Sky colour: 32x16 map of sky texels, then 2x2 boxes to 1x1 ----

@fragment
fn fs_sky(i: VOut) -> @location(0) vec4<f32> {
    let cell = vec2<f32>(1.0 / 32.0, 1.0 / 16.0);
    let base = floor(i.uv / cell) * cell;
    var acc = vec4<f32>(0.0);
    for (var a = 0; a < 4; a = a + 1) {
        for (var b = 0; b < 4; b = b + 1) {
            let f = base + (vec2<f32>(f32(a), f32(b)) + 0.5) * 0.25 * cell;
            let p = f * u.size.xy;
            let r = ray_at(p, depth_at(p));
            let c = to_linear(textureSampleLevel(src, lin, f, 0.0).rgb);
            acc = acc + vec4<f32>(c * r.sky, r.sky);
        }
    }
    return acc / 16.0;
}

@fragment
fn fs_down(i: VOut) -> @location(0) vec4<f32> {
    let d = vec2<i32>(textureDimensions(src)) - 1;
    let p = vec2<i32>(i.pos.xy) * 2;
    let s = textureLoad(src, min(p, d), 0) + textureLoad(src, min(p + vec2<i32>(1, 0), d), 0)
        + textureLoad(src, min(p + vec2<i32>(0, 1), d), 0) + textureLoad(src, min(p + vec2<i32>(1, 1), d), 0);
    return s * 0.25;
}

fn sky_colour() -> vec3<f32> {
    // No (or hardly any) sky in view: a soft grey-blue haze.
    let none = vec3<f32>(0.32, 0.36, 0.42);
    let s = textureLoad(sky, vec2<i32>(0, 0), 0);
    // `a` is the share of the screen seen as sky. Below 1% the average is
    // a handful of texels (cracks, the frame's clear colour), and dividing
    // by a tiny share turns rounding into strong colours: not trusted.
    // (Written so NaN fails the test too.)
    if (!(s.a >= 0.01)) {
        return none;
    }
    var c = s.rgb / s.a;
    if (any(c != c)) {
        return none;
    }
    // Haze is never a strong colour: half the sky's saturation, and a
    // brightness between dim and bright (no black or glowing fog).
    c = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    let l = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    c = mix(vec3<f32>(l), c, 0.5);
    c = c * (clamp(l, 0.08, 0.8) / max(l, 1e-4));
    return clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
}

// ---- Light shafts (half size) ----

// What can shine through: bright sky texels.
@fragment
fn fs_mask(i: VOut) -> @location(0) vec4<f32> {
    let p = i.uv * u.size.xy;
    let r = ray_at(p, depth_at(p));
    let c = to_linear(textureSampleLevel(src, lin, i.uv, 0.0).rgb);
    let y = luminance(c);
    let k = max(y - 0.35, 0.0) / max(y, 1e-4);
    return vec4<f32>(c * k * r.sky, 1.0);
}

// Radial blur of the mask towards the sun.
@fragment
fn fs_shafts(i: VOut) -> @location(0) vec4<f32> {
    let n = 48;
    let delta = (u.sun_uv.xy - i.uv) * (0.95 / f32(n));
    var at = i.uv;
    var fall = 1.0;
    var acc = vec3<f32>(0.0);
    for (var k = 0; k < n; k = k + 1) {
        at = at + delta;
        acc = acc + textureSampleLevel(src, lin, at, 0.0).rgb * fall;
        fall = fall * 0.965;
    }
    return vec4<f32>(acc * (1.0 / f32(n)), 1.0);
}

// ---- The frame: fog, scattered light and shafts ----

@fragment
fn fs_apply(i: VOut) -> @location(0) vec4<f32> {
    let s = textureLoad(src, vec2<i32>(i.pos.xy), 0);
    let p = i.pos.xy;
    let r = ray_at(p, depth_at(p));
    var c = to_linear(s.rgb);
    let od = optical_depth(r.dir, r.dist);
    // The sky keeps most of its own colour: haze only near the horizon.
    let t = exp(-od * mix(1.0, 0.6, r.sky));
    let sky = sky_colour();
    var light = sky * 0.9;
    if (u.sun.w > 0.5) {
        let cosv = dot(r.dir, normalize(u.sun.xyz));
        // Forward scattering around the sun plus a little back scatter.
        let ph = 0.8 * phase(cosv, 0.6) + 0.2 * phase(cosv, -0.2);
        light = light + u.sun_col.rgb * ph * 0.12 * u.size.z;
    }
    // Debug views (SOR_FOG_VIEW): 1 distance (white = 20000), 2 haze share.
    if (u.sun_uv.w > 1.5) {
        return vec4<f32>(vec3<f32>(1.0 - t), s.a);
    }
    if (u.sun_uv.w > 0.5) {
        return vec4<f32>(vec3<f32>(r.dist / 20000.0), s.a);
    }
    light = clamp(light, vec3<f32>(0.0), vec3<f32>(1.5));
    c = c * t + light * (1.0 - t);
    if (u.sun_uv.z > 0.0) {
        let sh = textureSampleLevel(shafts, lin, i.uv, 0.0).rgb;
        c = c + sh * u.sun_col.rgb * u.sun_col.w * u.sun_uv.z;
    }
    // Anything not a number (a bad depth or camera): the picture as it was.
    if (any(c != c) || t != t) {
        return s;
    }
    return vec4<f32>(to_display(c), s.a);
}
