// Physically based sky (see `sky.rs`): single-scattering Rayleigh + Mie +
// ozone atmosphere (Earth sizes, km), a sun disk and a moving cloud layer
// (`clouds_common.wgsl`, prepended), drawn over the game's sky texels
// right after the frame's 3D. The result is matched in brightness and
// partly in colour to the game's own sky, so night and dusk stages keep
// their mood.
//
// Frame buffers hold display values (gamma ~2.2); the maths is linear.

struct U {
    // Texel (x, y), depth-buffer value, 1 -> homogeneous world position.
    world_from_pixel: mat4x4<f32>,
    // xyz: the eye; w: up along world y (+1 or -1).
    eye: vec4<f32>,
    // xy: frame-buffer size; z: sky distance (beyond = sky); w: mode
    // (1 physical sky + clouds, 2 physical sky keeping the game's clouds).
    size: vec4<f32>,
    // xyz: the sun's colour after the atmosphere (linear, CPU model);
    // w: sun disk strength.
    sun_col: vec4<f32>,
    // x: colour match 0..1, y: brightness, z: debug view, w: LUT ready.
    tune: vec4<f32>,
    clouds: Clouds,
};

@group(0) @binding(0) var<uniform> u: U;
// The frame buffer (a copy), or the previous level of a chain.
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var lin: sampler;
// The depth buffer as R32Float: z / 2^bits, larger is nearer, 0 = cleared.
@group(0) @binding(3) var depth: texture_2d<f32>;
// 1x1: rgb = mean game sky colour (linear), a = sky share.
@group(0) @binding(4) var sky_mean: texture_2d<f32>;
// The sky-view table: radiance by (azimuth from the sun, elevation).
@group(0) @binding(5) var lut: texture_2d<f32>;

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

const PI: f32 = 3.14159265;

fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn to_display(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
}

// ---- Atmosphere (km) ----

const R_GROUND: f32 = 6360.0;
const R_TOP: f32 = 6460.0;
const VIEW_H: f32 = 0.3;
const RAY_S: vec3<f32> = vec3<f32>(5.802e-3, 13.558e-3, 33.1e-3);
const MIE_S: f32 = 3.996e-3;
const MIE_E: f32 = 4.40e-3;
const OZONE_A: vec3<f32> = vec3<f32>(0.650e-3, 1.881e-3, 0.085e-3);

// Distance along `d` from `o` to the sphere of radius r (far side), -1 if missed.
fn sphere_far(o: vec3<f32>, d: vec3<f32>, r: f32) -> f32 {
    let b = dot(o, d);
    let c = dot(o, o) - r * r;
    let h = b * b - c;
    if (h < 0.0) {
        return -1.0;
    }
    return -b + sqrt(h);
}

fn sphere_near(o: vec3<f32>, d: vec3<f32>, r: f32) -> f32 {
    let b = dot(o, d);
    let c = dot(o, o) - r * r;
    let h = b * b - c;
    if (h < 0.0) {
        return -1.0;
    }
    return -b - sqrt(h);
}

// Rayleigh, Mie and ozone densities at height h (km).
fn dens(h: f32) -> vec3<f32> {
    return vec3<f32>(exp(-h / 8.0), exp(-h / 1.2), max(0.0, 1.0 - abs(h - 25.0) / 15.0));
}

fn extinction(dd: vec3<f32>) -> vec3<f32> {
    return RAY_S * dd.x + vec3<f32>(MIE_E * dd.y) + OZONE_A * dd.z;
}

fn sun_transmittance(p: vec3<f32>, s: vec3<f32>) -> vec3<f32> {
    if (sphere_near(p, s, R_GROUND) > 0.0) {
        return vec3<f32>(0.0);
    }
    let t = sphere_far(p, s, R_TOP);
    let n = 8;
    let dt = t / f32(n);
    var od = vec3<f32>(0.0);
    for (var k = 0; k < n; k = k + 1) {
        let q = p + s * (f32(k) + 0.5) * dt;
        od = od + extinction(dens(length(q) - R_GROUND)) * dt;
    }
    return exp(-od);
}

fn phase_r(c: f32) -> f32 {
    return 3.0 / (16.0 * PI) * (1.0 + c * c);
}

fn phase_hg(c: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / (4.0 * PI * pow(max(1.0 + g2 - 2.0 * g * c, 1e-4), 1.5));
}

// Sky radiance along local direction `d` (y up) for sun direction `s`.
fn sky_radiance(d: vec3<f32>, s: vec3<f32>) -> vec3<f32> {
    let o = vec3<f32>(0.0, R_GROUND + VIEW_H, 0.0);
    var t = sphere_far(o, d, R_TOP);
    let g = sphere_near(o, d, R_GROUND);
    if (g > 0.0) {
        t = g;
    }
    let n = 24;
    let dt = t / f32(n);
    let c = dot(d, s);
    let pr = phase_r(c);
    let pm = phase_hg(c, 0.8);
    var tr = vec3<f32>(1.0);
    var l = vec3<f32>(0.0);
    for (var k = 0; k < n; k = k + 1) {
        let q = o + d * (f32(k) + 0.5) * dt;
        let dd = dens(length(q) - R_GROUND);
        let ext = extinction(dd);
        let ts = sun_transmittance(q, s);
        let scat = RAY_S * dd.x * pr + vec3<f32>(MIE_S * dd.y * pm);
        // Single scattering plus a flat share for the many-bounce light
        // (keeps the horizon and twilight from going black).
        let ms = (RAY_S * dd.x + vec3<f32>(MIE_S * dd.y)) * 0.08 * (ts * 0.5 + vec3<f32>(0.02));
        let st = exp(-ext * dt);
        l = l + tr * (scat * ts + ms) * (vec3<f32>(1.0) - st) / max(ext, vec3<f32>(1e-7));
        tr = tr * st;
    }
    return l * 20.0;
}

// Local frame: y up (world y times u.eye.w).
fn local_dir(w: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(w.x, w.y * u.eye.w, w.z);
}

fn sun_local() -> vec3<f32> {
    return normalize(local_dir(u.clouds.sun.xyz));
}

// LUT mapping (azimuth from the sun 0..pi, elevation with more rows near
// the horizon).
fn lut_uv(d: vec3<f32>) -> vec2<f32> {
    let s = sun_local();
    let el = asin(clamp(d.y, -1.0, 1.0));
    let v = 0.5 + 0.5 * sign(el) * sqrt(abs(el) / (0.5 * PI));
    let hd = d.xz;
    let hs = s.xz;
    var az = 0.0;
    if (dot(hd, hd) > 1e-8 && dot(hs, hs) > 1e-8) {
        az = acos(clamp(dot(normalize(hd), normalize(hs)), -1.0, 1.0));
    }
    return vec2<f32>(az / PI, 1.0 - v);
}

fn lut_dir(uv: vec2<f32>) -> vec3<f32> {
    let s = sun_local();
    let v = 1.0 - uv.y;
    let x = v * 2.0 - 1.0;
    let el = sign(x) * x * x * 0.5 * PI;
    let az = uv.x * PI;
    var hs = s.xz;
    if (dot(hs, hs) < 1e-8) {
        hs = vec2<f32>(1.0, 0.0);
    }
    hs = normalize(hs);
    let hd = vec2<f32>(hs.x * cos(az) - hs.y * sin(az), hs.x * sin(az) + hs.y * cos(az));
    return vec3<f32>(hd.x * cos(el), sin(el), hd.y * cos(el));
}

@fragment
fn fs_lut(i: VOut) -> @location(0) vec4<f32> {
    return vec4<f32>(sky_radiance(lut_dir(i.uv), sun_local()), 1.0);
}

fn sky_at(d: vec3<f32>) -> vec3<f32> {
    return textureSampleLevel(lut, lin, lut_uv(d), 0.0).rgb;
}

// ---- The game's sky texels ----

fn world_at(p: vec2<f32>, d: f32) -> vec4<f32> {
    let h = u.world_from_pixel * vec4<f32>(p, d, 1.0);
    if (abs(h.w) < 1e-20) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    return vec4<f32>(h.xyz / h.w, 1.0);
}

fn depth_at(p: vec2<f32>) -> f32 {
    let dd = vec2<i32>(textureDimensions(depth));
    let q = clamp(vec2<i32>(p * vec2<f32>(dd) / u.size.xy), vec2<i32>(0), dd - 1);
    return textureLoad(depth, q, 0).r;
}

struct Ray {
    dir: vec3<f32>,
    // 1 sky, 0 not; soft over the last fifth of the sky distance.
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
    r.sky = 1.0;
    if (d > 0.0) {
        let w = world_at(p, d);
        if (w.w > 0.0) {
            let t = length(w.xyz - u.eye.xyz);
            r.sky = smoothstep(u.size.z * 0.8, u.size.z, t);
        }
    }
    return r;
}

// Mean colour of the game's sky: 32x16 map, then 2x2 boxes to 1x1.
@fragment
fn fs_mean(i: VOut) -> @location(0) vec4<f32> {
    let cell = vec2<f32>(1.0 / 32.0, 1.0 / 16.0);
    let base = floor(i.uv / cell) * cell;
    var acc = vec4<f32>(0.0);
    for (var a = 0; a < 4; a = a + 1) {
        for (var b = 0; b < 4; b = b + 1) {
            let f = base + (vec2<f32>(f32(a), f32(b)) + 0.5) * 0.25 * cell;
            let p = f * u.size.xy;
            let r = ray_at(p, depth_at(p));
            let s = select(0.0, 1.0, r.sky > 0.99);
            let c = to_linear(textureSampleLevel(src, lin, f, 0.0).rgb);
            acc = acc + vec4<f32>(c * s, s);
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

// ---- The frame ----

// Physical sky's mean over the usual view (5-40 degrees up, all around).
fn phys_mean() -> vec3<f32> {
    var acc = vec3<f32>(0.0);
    for (var a = 0; a < 8; a = a + 1) {
        for (var e = 0; e < 3; e = e + 1) {
            let az = f32(a) * PI / 4.0;
            let el = (5.0 + f32(e) * 17.5) * PI / 180.0;
            acc = acc + sky_at(vec3<f32>(cos(az) * cos(el), sin(el), sin(az) * cos(el)));
        }
    }
    return acc / 24.0;
}

@fragment
fn fs_apply(i: VOut) -> @location(0) vec4<f32> {
    let s = textureLoad(src, vec2<i32>(i.pos.xy), 0);
    let p = i.pos.xy;
    let r = ray_at(p, depth_at(p));
    if (r.sky <= 0.0) {
        return s;
    }
    let game = to_linear(s.rgb);
    let d = normalize(local_dir(r.dir));
    let sun = sun_local();
    // Match the game's sky: brightness fully, colour by tune.x.
    let gm4 = textureLoad(sky_mean, vec2<i32>(0, 0), 0);
    let pm = phys_mean();
    var k = vec3<f32>(1.0);
    var gm = vec3<f32>(0.0);
    if (gm4.a > 1e-3) {
        gm = gm4.rgb / gm4.a;
        let lg = max(luminance(gm), 1e-5);
        let lp = max(luminance(pm), 1e-6);
        let tint = mix(vec3<f32>(1.0), (gm / lg) / max(pm / lp, vec3<f32>(1e-4)), u.tune.x);
        k = vec3<f32>(lg / lp) * tint * u.tune.y;
    } else {
        k = vec3<f32>(0.25 / max(luminance(pm), 1e-6)) * u.tune.y;
    }
    var sky = sky_at(d);
    // Sun disk (0.53 degrees, soft edge), coloured by the atmosphere.
    let cs = dot(d, sun);
    let disk = smoothstep(cos(0.0075), cos(0.0045), cs);
    sky = sky + u.sun_col.rgb * disk * u.sun_col.w;
    var c = sky * k;
    if (u.size.w > 1.5) {
        // Keep the game's painted clouds: its detail over its mean.
        let det = clamp(luminance(game) / max(luminance(gm), 1e-5), 0.15, 4.0);
        c = c * pow(det, 0.8);
    } else if (d.y > 0.0 && u.clouds.b.w > 0.5) {
        // The cloud layer: where the view ray meets its base.
        let rise = u.clouds.a.y - u.eye.y * u.eye.w;
        let t = rise / max(d.y, 0.02);
        let q = u.eye.xyz + r.dir * t;
        let dn = cloud_density(q.xz, u.clouds);
        let od = dn * u.clouds.a.z / 6000.0;
        let tc = exp(-od);
        let lit_sun = u.sun_col.rgb * (0.5 * phase_hg(cs, 0.7) * 4.0 * PI + 0.5) * exp(-dn * 1.5) * (1.0 - exp(-od * 2.0));
        let amb = sky_at(vec3<f32>(0.0, 1.0, 0.0)) * 1.6 + sky_at(normalize(vec3<f32>(d.x, 0.05, d.z))) * 0.6;
        let cloud = (lit_sun * 0.35 + amb) * k * 0.9;
        var cc = c * tc + cloud * (1.0 - tc);
        // Far clouds sink into the haze near the horizon.
        let far = 1.0 - exp(-t / 1.2e6);
        cc = mix(cc, c, far * 0.85);
        c = mix(c, cc, smoothstep(0.02, 0.14, d.y));
    }
    if (u.tune.z > 0.5) {
        // Debug: sky mask.
        return vec4<f32>(vec3<f32>(r.sky), s.a);
    }
    let out = mix(game, c, r.sky);
    return vec4<f32>(to_display(out), s.a);
}
