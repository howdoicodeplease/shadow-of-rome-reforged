// Prepended with `clouds_common.wgsl` (see sor-native-rhi `fs.rs`).
//
// Volumetric light (see `volume.rs`): fog that the sun lights and that
// shadows fall through, and moving cloud shadows on the ground. A
// half-size march along each view ray, then applied to the frame buffer
// right after the frame's 3D (after the ground effects).
//
// Sun visibility in the air comes from ray tracing when it ran this frame
// (a per-ray lit fraction), else from a screen-space march through the
// depth buffer toward the sun.

struct U {
    world_from_pixel: mat4x4<f32>,
    pixel_from_world: mat4x4<f32>,
    // xyz: the eye; w: which way is up along world y (+1 or -1).
    eye: vec4<f32>,
    // xyz: direction to the sun (world), w: 1 when there is a sun.
    sun: vec4<f32>,
    // rgb: sun colour (linear), w: sky distance.
    sun_col: vec4<f32>,
    // xy: 3D area size in texels; z: seconds; w: frame number.
    size: vec4<f32>,
    // x: extinction per unit at the base height, y: base height (along
    // up), z: height falloff, w: march distance.
    fog: vec4<f32>,
    // x: steps, y: sun strength, z: ray-traced visibility present (1),
    // w: debug view.
    march: vec4<f32>,
    // x: cloud shadows on, y: coverage 0..1, z: cloud base height, w:
    // shadow strength on surfaces.
    cloud: vec4<f32>,
    // xy: wind (units per second), z: noise scale, w: volumetric on (1).
    cloud2: vec4<f32>,
    // The physical sky's clouds (`clouds_common.wgsl`); b.w 0 = sky off,
    // then the shadows use this pass's own cloud noise.
    clouds: Clouds,
    // x: cloud shadows from the quarter-size map (1) or per pixel (0).
    extra: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: U;
// The frame buffer (a copy of it).
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var lin: sampler;
// The depth buffer as R32Float: larger is nearer, 0 = cleared.
@group(0) @binding(3) var depth: texture_2d<f32>;
// 1x1: rgb = mean sky colour (linear), a = sky share of the view.
@group(0) @binding(4) var sky: texture_2d<f32>;
// Half size: rgb in-scattered light (linear), a transmittance (fs_apply);
// or the ray-traced lit fraction in r (fs_march).
@group(0) @binding(5) var vol: texture_2d<f32>;
// Quarter size: sun light through the clouds (r), from fs_cloud.
@group(0) @binding(6) var cloud_map: texture_2d<f32>;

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

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn to_display(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
}

fn world_at(p: vec2<f32>, d: f32) -> vec4<f32> {
    let h = u.world_from_pixel * vec4<f32>(p, d, 1.0);
    if (abs(h.w) < 1e-20) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    return vec4<f32>(h.xyz / h.w, 1.0);
}

fn pixel_of(w: vec3<f32>) -> vec3<f32> {
    let h = u.pixel_from_world * vec4<f32>(w, 1.0);
    if (h.w <= 1e-6) {
        return vec3<f32>(0.0, 0.0, -1.0);
    }
    return h.xyz / h.w;
}

fn depth_load(p: vec2<i32>) -> f32 {
    let dd = vec2<i32>(textureDimensions(depth));
    return textureLoad(depth, clamp(p, vec2<i32>(0), dd - 1), 0).r;
}

fn hash2(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash2(i);
    let b = hash2(i + vec2<f32>(1.0, 0.0));
    let c = hash2(i + vec2<f32>(0.0, 1.0));
    let d = hash2(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

// Interleaved gradient noise: a per-pixel step offset.
fn ign(p: vec2<f32>) -> f32 {
    // The same pattern every frame (a pattern that changes each frame
    // shimmers when nothing averages it over time).
    let q = p;
    return fract(52.9829189 * fract(dot(q, vec2<f32>(0.06711056, 0.00583715))));
}

// How outdoors the view is: sky in view, or open space beyond a room.
fn outdoors() -> f32 {
    // Measured by the ground pass's `fs_sky`, held a few seconds.
    return textureLoad(sky, vec2<i32>(2, 0), 0).r;
}

fn sky_colour() -> vec3<f32> {
    let s = textureLoad(sky, vec2<i32>(0, 0), 0);
    if (s.a < 1e-3) {
        return vec3<f32>(0.18, 0.2, 0.24);
    }
    return s.rgb / s.a;
}

// Sun light through the clouds at world point `w`: 1 clear .. 0 shaded.
fn cloud_light(w: vec3<f32>) -> f32 {
    if (u.cloud.x < 0.5 || u.sun.w < 0.5) {
        return 1.0;
    }
    if (u.clouds.b.w > 0.5) {
        // The same clouds the sky draws.
        return 1.0 - cloud_shadow(w, u.clouds);
    }
    let up = u.eye.w;
    let sy = u.sun.y * up;
    if (sy < 0.05) {
        return 1.0;
    }
    // Where the ray toward the sun meets the cloud layer.
    let h = u.cloud.z - w.y * up;
    let at = vec2<f32>(w.x, w.z) + vec2<f32>(u.sun.x, u.sun.z) * (h / sy);
    let p = (at - u.cloud2.xy * u.size.z) / u.cloud2.z;
    let n = noise2(p) * 0.55 + noise2(p * 2.1 + 13.0) * 0.3 + noise2(p * 4.7 + 41.0) * 0.15;
    let cov = clamp(u.cloud.y, 0.0, 1.0);
    let dens = smoothstep(1.0 - cov, 1.0 - cov + 0.22, n);
    return 1.0 - dens;
}

// Screen-space sun visibility at world point `w` (1 lit, 0 shadowed):
// steps toward the sun; a point behind a drawn surface nearby is shaded.
fn ss_sun(w: vec3<f32>, jit: f32) -> f32 {
    let dir = normalize(u.sun.xyz);
    var t = 40.0 + jit * 60.0;
    for (var k = 0; k < 6; k = k + 1) {
        let q = w + dir * t;
        let p = pixel_of(q);
        if (p.z < 0.0 || p.x < 0.0 || p.y < 0.0 || p.x >= u.size.x || p.y >= u.size.y) {
            return 1.0;
        }
        let d = depth_load(vec2<i32>(p.xy));
        if (d > p.z && d > 0.0) {
            let s = world_at(p.xy, d);
            let gap = length(q - u.eye.xyz) - length(s.xyz - u.eye.xyz);
            if (s.w > 0.0 && gap > 0.0 && gap < 450.0) {
                return 0.0;
            }
        }
        t = t * 1.7 + 40.0;
    }
    return 1.0;
}

// Fog density (extinction per world unit) at a point.
fn density(w: vec3<f32>) -> f32 {
    // Thickest at the floor, thinning above it (never thicker below).
    let h = max(w.y * u.eye.w - u.fog.y, 0.0);
    let base = u.fog.x * exp(clamp(-h / max(u.fog.z, 1.0), -20.0, 20.0));
    // Slow drifting wisps so the shafts are not flat.
    let n = noise2(vec2<f32>(w.x, w.z) / 700.0 + u.size.z * 0.02) * 0.6 + 0.7;
    return base * n;
}

fn phase(c: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / pow(max(1.0 + g2 - 2.0 * g * c, 1e-4), 1.5) * 0.0795775;
}

// ---- Half-size march ----

@fragment
fn fs_march(i: VOut) -> @location(0) vec4<f32> {
    let half = vec2<f32>(textureDimensions(vol));
    // The full-size texel this half texel covers (its middle).
    let p = i.uv * u.size.xy;
    let d = depth_load(vec2<i32>(p));
    var far = world_at(p, max(d * 0.5, 1e-7));
    if (far.w <= 0.0) {
        far = world_at(p, 0.5);
    }
    let dir = normalize(far.xyz - u.eye.xyz);
    var dist = u.fog.w;
    if (d > 0.0) {
        let w = world_at(p, d);
        if (w.w > 0.0) {
            dist = min(length(w.xyz - u.eye.xyz), u.fog.w);
        }
    }
    let steps = max(i32(u.march.x), 4);
    let jit = ign(i.pos.xy);
    let dt = dist / f32(steps);
    let outdoor = outdoors();
    let sun_on = u.sun.w > 0.5;
    let cosv = select(0.0, dot(dir, normalize(u.sun.xyz)), sun_on);
    let ph = 0.75 * phase(cosv, 0.55) + 0.25 * phase(cosv, -0.15);
    let amb = mix(vec3<f32>(0.16, 0.17, 0.2), sky_colour(), 0.6) * 0.08;
    // Ray-traced lit share of the whole ray, when ray tracing ran.
    var rt_vis = -1.0;
    if (u.march.z > 0.5) {
        let hp = vec2<i32>(i.uv * half);
        rt_vis = textureLoad(vol, clamp(hp, vec2<i32>(0), vec2<i32>(half) - 1), 0).r;
    }
    var tr = 1.0;
    var acc = vec3<f32>(0.0);
    for (var k = 0; k < steps; k = k + 1) {
        let t = (f32(k) + jit) * dt;
        let w = u.eye.xyz + dir * t;
        let sig = density(w);
        if (sig <= 0.0) {
            continue;
        }
        var light = amb;
        if (sun_on) {
            var vis = 1.0;
            if (rt_vis >= 0.0) {
                vis = rt_vis;
            } else {
                vis = ss_sun(w, fract(jit + f32(k) * 0.618));
            }
            vis = vis * cloud_light(w) * mix(0.35, 1.0, outdoor);
            light = light + u.sun_col.rgb * u.march.y * ph * vis;
        }
        let a = exp(-sig * dt);
        acc = acc + light * tr * (1.0 - a);
        tr = tr * a;
        if (tr < 0.01) {
            break;
        }
    }
    return vec4<f32>(acc, tr);
}

// Quarter-size cloud shadow map: the sun light through the clouds at
// the surface under each texel (1 for sky).
@fragment
fn fs_cloud(i: VOut) -> @location(0) vec4<f32> {
    let p = i.uv * u.size.xy;
    let d = depth_load(vec2<i32>(p));
    if (d > 0.0) {
        let w = world_at(p, d);
        if (w.w > 0.0 && length(w.xyz - u.eye.xyz) <= u.sun_col.w) {
            return vec4<f32>(cloud_light(w.xyz), 0.0, 0.0, 1.0);
        }
    }
    return vec4<f32>(1.0, 0.0, 0.0, 1.0);
}

// ---- The frame ----

@fragment
fn fs_apply(i: VOut) -> @location(0) vec4<f32> {
    let ip = vec2<i32>(i.pos.xy);
    let s = textureLoad(src, ip, 0);
    var c = to_linear(s.rgb);
    let p = i.pos.xy;
    let d = depth_load(ip);
    var w = vec4<f32>(0.0, 0.0, 0.0, -1.0);
    var dist = u.fog.w;
    if (d > 0.0) {
        w = world_at(p, d);
        if (w.w > 0.0) {
            dist = length(w.xyz - u.eye.xyz);
        }
    }
    let is_sky = w.w <= 0.0 || dist > u.sun_col.w;
    if (u.march.w > 2.5) {
        let sk = textureLoad(sky, vec2<i32>(0, 0), 0).a;
        let op = textureLoad(sky, vec2<i32>(1, 0), 0).r;
        return vec4<f32>(sk * 10.0, op, outdoors(), s.a);
    }
    // Cloud shadows on the ground and walls (outdoors only).
    if (u.cloud.x > 0.5 && !is_sky) {
        let outdoor = outdoors();
        var light = 1.0;
        if (u.extra.x > 0.5) {
            light = textureSampleLevel(cloud_map, lin, i.uv, 0.0).r;
        } else {
            light = cloud_light(w.xyz);
        }
        let sh = 1.0 - light;
        c = c * (1.0 - sh * u.cloud.w * outdoor);
        if (u.march.w > 1.5) {
            return vec4<f32>(vec3<f32>(1.0 - sh), s.a);
        }
    }
    if (u.cloud2.w > 0.5) {
        // Depth-aware upsample of the half-size march: the 4 nearest half
        // texels, weighted by how close their depth is to this texel's.
        let hd = vec2<f32>(textureDimensions(vol));
        let hp = i.uv * hd - 0.5;
        let b = floor(hp);
        let f = hp - b;
        var sum = vec4<f32>(0.0);
        var wsum = 0.0;
        for (var k = 0; k < 4; k = k + 1) {
            let o = vec2<f32>(f32(k & 1), f32(k >> 1));
            let q = clamp(b + o, vec2<f32>(0.0), hd - 1.0);
            let bw = mix(1.0 - f.x, f.x, o.x) * mix(1.0 - f.y, f.y, o.y);
            let qd = depth_load(vec2<i32>((q + 0.5) / hd * u.size.xy));
            let dz = abs(qd - d) / max(max(qd, d), 1e-9);
            let wk = bw * (1.0 / (1.0 + dz * 400.0)) + 1e-4;
            sum = sum + textureLoad(vol, vec2<i32>(q), 0) * wk;
            wsum = wsum + wk;
        }
        let v = sum / wsum;
        if (u.march.w > 0.5 && u.march.w < 1.5) {
            return vec4<f32>(to_display(v.rgb * 4.0), s.a);
        }
        c = c * v.a + v.rgb;
    }
    return vec4<f32>(to_display(c), s.a);
}
