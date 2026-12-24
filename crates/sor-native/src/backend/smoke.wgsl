// Fire smoke (sor_native::smoke): each puff is a ball of smoke. The view
// ray through it stops at the scene depth, so smoke thins out where it
// meets walls, the ground and characters. Density comes from a tiling 3D
// noise (an atlas of slices); the fire below, the sun or moon and the
// ambient light light it, and it shades itself. Premultiplied colour over
// the picture; no depth.

struct Params {
    // GS screen point (x, y, z, 1) to the world, eye at the origin.
    inv_ws: mat4x4<f32>,
    // xy: GS size of the target; zw: XYOFFSET.
    view: vec4<f32>,
    // x: depth scale (buffer value per GS z); yz: pixel shift plus jitter;
    // w: seconds.
    misc: vec4<f32>,
    // rgb: the fire's light; w: world up (+1 or -1 along y).
    fire: vec4<f32>,
    // xyz: direction to the sun or moon.
    sun_dir: vec4<f32>,
    sun: vec4<f32>,
    ambient: vec4<f32>,
    // x: density, y: noise lumps across a puff, z: how far noise eats into
    // it, w: self-shadow strength.
    tune: vec4<f32>,
    // x: churn speed, y: brightness of the smoke itself (albedo),
    // z: glow of the hot smoke just over the flames, w: unused.
    tune2: vec4<f32>,
};

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var scene_depth: texture_depth_2d;
@group(1) @binding(0) var noise: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct VIn {
    @location(0) xy: vec2<f32>,
    @location(1) z_alpha: vec2<f32>,
    @location(2) ball: vec4<f32>,
    @location(3) fire: vec4<f32>,
    @location(4) seed: vec4<f32>,
    @location(5) color: vec4<f32>,
    @location(6) unused: vec4<f32>,
};

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) z_alpha: vec2<f32>,
    @location(1) @interpolate(flat) ball: vec4<f32>,
    @location(2) @interpolate(flat) fire: vec4<f32>,
    @location(3) @interpolate(flat) seed: vec4<f32>,
    @location(4) @interpolate(flat) color: vec4<f32>,
};

@vertex
fn vs(v: VIn) -> VOut {
    var o: VOut;
    let xy = v.xy - P.view.zw + P.misc.yz;
    o.pos = vec4(xy.x / P.view.x * 2.0 - 1.0, 1.0 - xy.y / P.view.y * 2.0, 0.0, 1.0);
    o.z_alpha = v.z_alpha;
    o.ball = v.ball;
    o.fire = v.fire;
    o.seed = v.seed;
    o.color = v.color + v.unused * 0.0;
    return o;
}

const N: f32 = 64.0;
const TILE: f32 = 66.0;
const GRID: f32 = 8.0;

// The noise volume at p (it repeats every 1.0): two slices, mixed.
fn vol(p: vec3<f32>) -> vec4<f32> {
    let q = fract(p) * N;
    let z = q.z - 0.5;
    let z0 = floor(z);
    let a = z0 - N * floor(z0 / N);
    let b = select(a + 1.0, 0.0, a + 1.5 > N);
    let size = TILE * GRID;
    let ua = (vec2(a - GRID * floor(a / GRID), floor(a / GRID)) * TILE + 1.0 + q.xy) / size;
    let ub = (vec2(b - GRID * floor(b / GRID), floor(b / GRID)) * TILE + 1.0 + q.xy) / size;
    return mix(textureSampleLevel(noise, samp, ua, 0.0), textureSampleLevel(noise, samp, ub, 0.0), z - z0);
}

// Density at x (ball units: the surface is at length 1).
fn density(x: vec3<f32>, bend: vec3<f32>, seed: vec3<f32>) -> f32 {
    let body = 1.0 - dot(x, x);
    if (body <= 0.0) {
        return 0.0;
    }
    let q = x * P.tune.y + seed + bend;
    let big = vol(q).r * 0.7;
    // Empty even if the fine lumps were full: skip them.
    if (body * 1.35 <= (0.7 - big) * P.tune.z) {
        return 0.0;
    }
    let lumps = big + vol(q * 2.3 + 0.37).g * 0.3;
    return clamp(body * 1.35 - (1.0 - lumps) * P.tune.z, 0.0, 1.0);
}

// The same without the fine lumps, for the shade.
fn density_soft(x: vec3<f32>, bend: vec3<f32>, seed: vec3<f32>) -> f32 {
    let body = 1.0 - dot(x, x);
    if (body <= 0.0) {
        return 0.0;
    }
    let lumps = vol(x * P.tune.y + seed + bend).r * 0.7 + 0.15;
    return clamp(body * 1.35 - (1.0 - lumps) * P.tune.z, 0.0, 1.0);
}

// How much of a puff's colour is flame (as `sor_native::smoke::heat`):
// fires tint theirs orange (green 0.57 of red), dust is sand (0.86 and up).
fn heat(c: vec3<f32>) -> f32 {
    return clamp((0.84 - c.g / max(c.r, 1e-3)) / 0.22, 0.0, 1.0);
}

@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    let dims = vec2<i32>(textureDimensions(scene_depth));
    let pix = clamp(vec2<i32>(i.pos.xy), vec2(0), dims - 1);
    let g = i.pos.xy / vec2<f32>(dims) * P.view.xy + P.view.zw - P.misc.yz;
    let c = i.ball.xyz;
    let r = i.ball.w;

    // The ray, and where it goes through the ball.
    let hd = P.inv_ws * vec4(g, i.z_alpha.x, 1.0);
    let dir = normalize(hd.xyz / hd.w);
    let tm = dot(c, dir);
    let off = dir * tm - c;
    let h2 = r * r - dot(off, off);
    if (h2 <= 0.0) {
        discard;
    }
    let half = sqrt(h2);
    let t0 = max(tm - half, 0.0);
    // The scene under this pixel.
    let d = textureLoad(scene_depth, pix, 0);
    var t1 = tm + half;
    if (d > 0.0) {
        let hs = P.inv_ws * vec4(g, d / max(P.misc.x, 1e-20), 1.0);
        t1 = min(t1, length(hs.xyz / hs.w));
    }
    if (t1 <= t0) {
        discard;
    }

    let up = vec3(0.0, P.fire.w, 0.0);
    let time = P.misc.w * P.tune2.x;
    // The slow fields bend the lumps: the smoke curls instead of sliding.
    let x_mid = (dir * (0.5 * (t0 + t1)) - c) / r;
    let slow = vol(x_mid * 0.35 + i.seed.xyz * 1.7 - up * time * 0.35).ba - 0.5;
    let bend = vec3(slow.x, 0.0, slow.y) * 0.35 - up * time;

    // The fire's light here: from below, fading with the distance.
    let to_fire = i.fire.xyz - c;
    let fd = length(to_fire);
    let fl = to_fire / max(fd, 1e-3);
    let reach = i.fire.w * 2.0;
    let fall = 1.0 / (1.0 + (fd * fd) / (reach * reach));
    let sl = P.sun_dir.xyz;

    // Smoke colour: the game's own darkness for this puff, never quite
    // black; what is flame orange in it is the glow of the flames under it.
    // The game draws dust with the same puffs, tinted like sand: that tint
    // is the dust's own colour, and it neither glows nor burns.
    let grey = min(i.color.r, min(i.color.g, i.color.b));
    let hue = heat(i.color.rgb);
    let own = mix(vec3(1.0), i.color.rgb / max(max(i.color.r, i.color.g), max(i.color.b, 1e-3)), (1.0 - hue) * smoothstep(0.2, 0.4, i.color.r));
    // Sand in the air is pale and lets the light through.
    let sand = (1.0 - hue) * smoothstep(0.2, 0.4, i.color.r) * smoothstep(0.08, 0.2, 1.0 - i.color.b / max(i.color.r, 1e-3));
    let albedo = P.tune2.y * mix(vec3(1.0, 0.95, 0.9), vec3(2.0), sand) * own * (0.75 + 2.0 * grey);
    let shadow = P.tune.w * (1.0 - 0.7 * sand);
    let hot = (max(i.color.rgb - vec3(grey), vec3(0.0)) + vec3(0.0, 0.06, 0.05) * i.color.r) * hue;

    let steps = 3;
    let dt = (t1 - t0) / f32(steps);
    var seen = 1.0;
    var col = vec3(0.0);
    for (var s = 0; s < steps; s++) {
        let t = t0 + (f32(s) + 0.5) * dt;
        let x = (dir * t - c) / r;
        let den = density(x, bend, i.seed.xyz);
        if (den <= 0.003) {
            continue;
        }
        let a = 1.0 - exp(-den * P.tune.x * dt / r);
        // Shaded by the smoke between here and each light.
        let to_f = density_soft(x + fl * 0.35, bend, i.seed.xyz);
        let shade_f = exp(-(to_f + den * 0.4) * shadow);
        let shade_s = exp(-(max(1.0 - dot(x, x), 0.0) * 0.5 + den - 0.8 * dot(x, sl)) * shadow * 0.8);
        let sky = 0.65 + 0.35 * dot(x, up);
        let lit = P.fire.rgb * fall * shade_f * 1.6 + P.sun.rgb * shade_s + P.ambient.rgb * sky * (1.15 - 0.6 * den);
        let c1 = albedo * lit + hot * P.tune2.z * shade_f;
        col += seen * a * c1;
        seen *= 1.0 - a;
    }
    // The game's opacity (its fade in and out) over all of it.
    let k = i.z_alpha.y;
    let cov = (1.0 - seen) * k;
    if (cov <= 0.002) {
        discard;
    }
    return vec4(col * k, cov);
}
