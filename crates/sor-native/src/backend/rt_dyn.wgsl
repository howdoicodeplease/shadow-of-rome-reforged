// Dynamic lights (`rt::game::dynlights`): the game's fires, torches and
// other point lights as traced lights. One invocation per frame pixel:
// for each light that reaches the prepass surface, a few shadow rays
// toward points inside the flame (stratified, rotated per pixel and frame,
// so the penumbra is soft and the shadow edge moves with the flicker),
// against every instance that casts (characters always; levels and props
// with the full style).
//
// Writes rgb = the light that arrives (flicker and shadows applied), a =
// luma of the same light unshadowed and steady (what the game's baked
// picture would have had from these lights): the composite turns the
// ratio into shadows and flicker and adds the rest as extra light.
//
// Prepended: `enable wgpu_ray_query;`, pbr.wgsl, rt_common.wgsl,
// rt_trace.wgsl (for `trace` and the scene bindings in group 1).

struct DynLight {
    // xyz world position (flicker wobble included), w: start of falloff.
    pos: vec4<f32>,
    // rgb light now (flicker applied), w: end of reach.
    col: vec4<f32>,
    // rgb steady light, w: flame radius (soft shadows).
    nominal: vec4<f32>,
}

struct DynFrame {
    // x: light count, y: rays per light, z: frame index, w: casters mask.
    counts: vec4<u32>,
    // x: wrap (characters' soft terminator), y: min n.l for levels,
    // z, w: unused.
    misc: vec4<f32>,
    lights: array<DynLight, 16>,
}

@group(0) @binding(20) var d_depth: texture_depth_2d;
@group(0) @binding(21) var d_out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(22) var<uniform> dyn: DynFrame;
@group(0) @binding(23) var d_normal: texture_2d<f32>;
@group(0) @binding(24) var d_info: texture_2d<f32>;

fn d_hash(p: vec2<u32>, f: u32, k: u32) -> f32 {
    var h = p.x * 1973u + p.y * 9277u + f * 26699u + k * 7919u;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h = h ^ (h >> 15u);
    return f32(h & 0xffffffu) / 16777216.0;
}

// Reach of a light at distance `d`: full inside `start`, a smooth fall to
// zero at `end`.
fn d_falloff(d: f32, start: f32, end: f32) -> f32 {
    let x = clamp((d - start) / max(end - start, 1.0), 0.0, 1.0);
    let k = 1.0 - x * x;
    return k * k;
}

// Fast mode (`set_dyn_shadows(false)`, F1 "Dynamic light shadows: Fast"):
// `dyn_half` traces the shadow rays of the first 4 lights once per 2x2
// block (at the block's top-left pixel) into `d_half_out` (one visibility
// per channel); `dyn_resolve` then shades every pixel exactly as
// `dyn_lights` does, taking each light's visibility from the nearby half
// texels that lie on the same surface (position and normal), and traces
// for itself where none does (edges) and for lights past the fourth.
@group(0) @binding(25) var d_half: texture_2d<f32>;
@group(0) @binding(26) var d_half_out: texture_storage_2d<rgba16float, write>;

// In an area with real lights (`rt::relight`) a texel holds twelve lights:
// three per channel, each a count of open eighths (base 9, exact in 16-bit
// floats). Its windows are wide, so their shadows take a wider filter.
const D_WIDE: f32 = 20.0;

fn d_real() -> bool {
    return frame.room_lo.w > 0.5;
}

fn d_half_lights() -> u32 {
    return select(4u, 12u, d_real());
}

fn d_unpack(t: vec4<f32>, i: u32) -> f32 {
    if !d_real() {
        return t[i & 3u];
    }
    let c = u32(t[i / 3u] + 0.5);
    var d = 1u;
    if i % 3u == 1u { d = 9u; }
    if i % 3u == 2u { d = 81u; }
    return f32((c / d) % 9u) / 8.0;
}

// One light's falloff and n.l at `p` (x or y 0 when it does not reach).
fn d_shade(L: DynLight, p: vec3<f32>, n: vec3<f32>, level: bool) -> vec2<f32> {
    let to = L.pos.xyz - p;
    let dist = length(to);
    var f = 0.0;
    if L.pos.w < -500.0 {
        // A window (`rt::relight`): `pos.w` = its heading - 1000.
        f = rt_window(to / max(dist, 1e-3), dist, L.nominal.w, L.pos.w + 1000.0);
        // Too little to see: no rays.
        f = select(0.0, f, f * rt_luma(L.col.rgb) > 5e-4);
    } else {
        f = d_falloff(dist, L.pos.w, L.col.w);
        if d_real() {
            f = rt_lamp(dist, 1.0 / max(L.col.w, 1.0));
        }
    }
    if f <= 0.0 {
        return vec2<f32>(0.0);
    }
    let l = to / max(dist, 1e-3);
    // Characters: a little wrap, so the terminator is soft like skin
    // and cloth; level faces: plain n.l with a floor for strips whose
    // normals are rough guesses.
    let ndl = dot(n, l);
    var shade = 0.0;
    if level {
        shade = max(ndl, dyn.misc.y);
    } else {
        shade = max((ndl + dyn.misc.x) / (1.0 + dyn.misc.x), 0.0);
    }
    return vec2<f32>(f, max(shade, 0.0));
}

// Share of `rays` shadow rays from `origin` (surface `p`) that reach
// points on a disc around light `i`'s flame, facing the surface.
fn d_vis(i: u32, p: vec3<f32>, origin: vec3<f32>, bias: f32, px: vec2<u32>, rays: u32) -> f32 {
    let L = dyn.lights[i];
    let to = L.pos.xyz - p;
    let b = rt_basis(to / max(length(to), 1e-3));
    var vis = 0.0;
    let rot = d_hash(px, dyn.counts.z, i) * 6.2831853;
    for (var r = 0u; r < rays; r++) {
        let a = rot + f32(r) * 6.2831853 / f32(rays);
        let rad = L.nominal.w * sqrt((f32(r) + 0.5) / f32(rays));
        let tp = L.pos.xyz + (b[0] * cos(a) + b[1] * sin(a)) * rad;
        let tv = tp - origin;
        let td = length(tv);
        if td <= bias * 2.0 {
            vis += 1.0;
            continue;
        }
        // Stop short of the flame itself (logs and the fire's own
        // geometry sit right at the light).
        let t_max = max(td - max(L.nominal.w, 8.0), bias);
        if trace(origin, tv / td, t_max, dyn.counts.w, true).kind == RAY_QUERY_INTERSECTION_NONE {
            vis += 1.0;
        }
    }
    return vis / f32(rays);
}

@compute @workgroup_size(8, 8)
fn dyn_lights(@builtin(global_invocation_id) id: vec3<u32>) {
    let od = textureDimensions(d_out);
    if id.x >= od.x || id.y >= od.y {
        return;
    }
    let pix = vec2<i32>(id.xy);
    let depth = textureLoad(d_depth, pix, 0);
    if depth == frame.camera.w {
        textureStore(d_out, pix, vec4<f32>(0.0));
        return;
    }
    let p = rt_world(pix, depth);
    let n = pbr_oct_decode(textureLoad(d_normal, pix, 0).xy);
    let level = textureLoad(d_info, pix, 0).x > 0.75;
    let bias = ray_bias(p);
    let origin = p + n * bias;
    let count = min(dyn.counts.x, 16u);
    let rays = clamp(dyn.counts.y, 1u, 8u);
    var lit = vec3<f32>(0.0);
    var nominal = 0.0;
    for (var i = 0u; i < count; i++) {
        let L = dyn.lights[i];
        let s = d_shade(L, p, n, level);
        if s.x <= 0.0 || s.y <= 0.0 {
            continue;
        }
        nominal += rt_luma(L.nominal.rgb) * s.x * s.y;
        lit += L.col.rgb * s.x * s.y * d_vis(i, p, origin, bias, id.xy, rays);
    }
    textureStore(d_out, pix, vec4<f32>(lit, nominal));
}

@compute @workgroup_size(8, 8)
fn dyn_half(@builtin(global_invocation_id) id: vec3<u32>) {
    let hd = textureDimensions(d_half_out);
    if id.x >= hd.x || id.y >= hd.y {
        return;
    }
    let fd = textureDimensions(d_depth);
    let pix = vec2<i32>(min(id.xy * 2u, fd - 1u));
    let depth = textureLoad(d_depth, pix, 0);
    if depth == frame.camera.w {
        textureStore(d_half_out, vec2<i32>(id.xy), select(vec4<f32>(1.0), vec4<f32>(728.0), d_real()));
        return;
    }
    let p = rt_world(pix, depth);
    let n = pbr_oct_decode(textureLoad(d_normal, pix, 0).xy);
    let level = textureLoad(d_info, pix, 0).x > 0.75;
    let bias = ray_bias(p);
    let origin = p + n * bias;
    let count = min(dyn.counts.x, d_half_lights());
    let rays = clamp(dyn.counts.y, 1u, 8u);
    let real = d_real();
    var v = select(vec4<f32>(1.0), vec4<f32>(0.0), real);
    for (var i = 0u; i < count; i++) {
        let s = d_shade(dyn.lights[i], p, n, level);
        var open = 1.0;
        if s.x > 0.0 && s.y > 0.0 {
            open = d_vis(i, p, origin, bias, vec2<u32>(pix), rays);
        }
        if real {
            var d = 1.0;
            if i % 3u == 1u { d = 9.0; }
            if i % 3u == 2u { d = 81.0; }
            v[i / 3u] += round(open * 8.0) * d;
        } else {
            v[i] = open;
        }
    }
    textureStore(d_half_out, vec2<i32>(id.xy), v);
}

@compute @workgroup_size(8, 8)
fn dyn_resolve(@builtin(global_invocation_id) id: vec3<u32>) {
    let od = textureDimensions(d_out);
    if id.x >= od.x || id.y >= od.y {
        return;
    }
    let pix = vec2<i32>(id.xy);
    let depth = textureLoad(d_depth, pix, 0);
    if depth == frame.camera.w {
        textureStore(d_out, pix, vec4<f32>(0.0));
        return;
    }
    let p = rt_world(pix, depth);
    let n = pbr_oct_decode(textureLoad(d_normal, pix, 0).xy);
    let level = textureLoad(d_info, pix, 0).x > 0.75;
    let bias = ray_bias(p);
    let origin = p + n * bias;
    let count = min(dyn.counts.x, 16u);
    let rays = clamp(dyn.counts.y, 1u, 8u);

    // The half texels around this pixel (the blocks whose sample pixels
    // are nearest), weighted by distance and by lying on the same surface.
    let hd = vec2<i32>(textureDimensions(d_half));
    let fd = vec2<i32>(od);
    let base = (pix - vec2<i32>(1)) / 2;
    let tol = max(length(p - frame.camera.xyz) * 0.02, 2.0);
    var vsum: array<f32, 12>;
    var wsum = 0.0;
    // Wide windows: 4 x 4 texels.
    var vwide: array<f32, 12>;
    var wwide = 0.0;
    let real = d_real();
    let packed = min(count, d_half_lights());
    for (var dy = select(0, -1, real); dy < select(2, 3, real); dy++) {
        for (var dx = select(0, -1, real); dx < select(2, 3, real); dx++) {
            let h = clamp(base + vec2<i32>(dx, dy), vec2<i32>(0), hd - 1);
            let sp = min(h * 2, fd - 1);
            let sd = textureLoad(d_depth, sp, 0);
            if sd == frame.camera.w {
                continue;
            }
            let q = rt_world(sp, sd);
            let qn = pbr_oct_decode(textureLoad(d_normal, sp, 0).xy);
            // Off the surface's plane, or a different facing: skip.
            let off = abs(dot(q - p, n));
            if off > tol || dot(qn, n) < 0.8 {
                continue;
            }
            let dd = vec2<f32>(sp - pix);
            let w = 1.0 / (1.0 + dot(dd, dd)) * (1.0 - off / tol);
            let near = dx >= 0 && dx < 2 && dy >= 0 && dy < 2;
            let t = textureLoad(d_half, h, 0);
            let ww = select(0.0, 1.0 / (1.0 + 0.1 * dot(dd, dd)) * (1.0 - off / tol), real);
            for (var i = 0u; i < packed; i++) {
                let o = d_unpack(t, i);
                if near {
                    vsum[i] += o * w;
                }
                vwide[i] += o * ww;
            }
            if near {
                wsum += w;
            }
            wwide += ww;
        }
    }
    let have = wsum > 1e-4;

    var lit = vec3<f32>(0.0);
    var nominal = 0.0;
    for (var i = 0u; i < count; i++) {
        let L = dyn.lights[i];
        let s = d_shade(L, p, n, level);
        if s.x <= 0.0 || s.y <= 0.0 {
            continue;
        }
        nominal += rt_luma(L.nominal.rgb) * s.x * s.y;
        var v = 0.0;
        if real && i < packed && L.nominal.w > D_WIDE && wwide > 1e-4 {
            v = vwide[i] / wwide;
        } else if have && i < packed {
            v = vsum[i] / max(wsum, 1e-4);
        } else {
            v = d_vis(i, p, origin, bias, id.xy, rays);
        }
        lit += L.col.rgb * s.x * s.y * v;
    }
    textureStore(d_out, pix, vec4<f32>(lit, nominal));
}
