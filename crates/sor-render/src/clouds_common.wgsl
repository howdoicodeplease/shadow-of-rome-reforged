// Cloud layer shared by the sky (`sky.wgsl`) and anything that draws cloud
// shadows (`volume.wgsl`): one 2D layer of moving clouds, the same noise
// everywhere. Prepend this file to a shader (it declares no bindings).
// Owner: `sky.rs` (thread "Upscale textures and improve sky and
// atmosphere"); change it there so the sky and its shadows stay matched.
//
// World units are the game's (~1 cm); "up" is world y times `c.sun.w`.

struct Clouds {
    // x: coverage 0..1, y: base height (world, along up), z: thickness
    // (world units), w: time in seconds.
    a: vec4<f32>,
    // xy: wind (world units per second, along x and z), z: seed, w: 1 on.
    b: vec4<f32>,
    // xyz: direction to the sun (world, unit), w: up along world y (+-1).
    sun: vec4<f32>,
};

// Horizontal size of the noise's largest features (world units).
const CLOUD_SCALE: f32 = 60000.0;

fn cloud_hash(p: vec2<f32>, seed: f32) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030) + vec2<f32>(seed * 0.0137, seed * 0.0291));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn cloud_noise(p: vec2<f32>, seed: f32) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    let a = cloud_hash(i, seed);
    let b = cloud_hash(i + vec2<f32>(1.0, 0.0), seed);
    let c = cloud_hash(i + vec2<f32>(0.0, 1.0), seed);
    let d = cloud_hash(i + vec2<f32>(1.0, 1.0), seed);
    return mix(mix(a, b, w.x), mix(c, d, w.x), w.y);
}

// Density 0..1 of the layer above world point (x, z).
fn cloud_density(xz: vec2<f32>, c: Clouds) -> f32 {
    if (c.b.w < 0.5) {
        return 0.0;
    }
    var p = (xz - c.b.xy * c.a.w) / CLOUD_SCALE;
    var n = 0.0;
    var amp = 0.5;
    // Rotated octaves (no grid lines); later octaves drift a little faster.
    let rot = mat2x2<f32>(vec2<f32>(0.8, 0.6), vec2<f32>(-0.6, 0.8));
    for (var k = 0; k < 5; k = k + 1) {
        n = n + amp * cloud_noise(p, c.b.z + f32(k) * 17.0);
        p = rot * p * 2.03 + vec2<f32>(c.a.w * 0.004, 0.0);
        amp = amp * 0.5;
    }
    let cov = clamp(c.a.x, 0.0, 1.0);
    // Coverage moves the threshold; the edge stays soft.
    return smoothstep(1.0 - cov - 0.05, 1.0 - cov + 0.25, n);
}

// How much of the sun the clouds block at world point `p` (0 none .. 1),
// for cloud shadows on the ground.
fn cloud_shadow(p: vec3<f32>, c: Clouds) -> f32 {
    let up = c.sun.w;
    let sy = c.sun.y * up;
    if (c.b.w < 0.5 || sy < 0.02) {
        return 0.0;
    }
    let t = (c.a.y - p.y * up) / sy;
    let q = p + c.sun.xyz * max(t, 0.0);
    let d = cloud_density(q.xz, c);
    return 1.0 - exp(-d * c.a.z / 8000.0);
}
