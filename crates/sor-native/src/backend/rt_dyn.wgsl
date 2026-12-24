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
    lights: array<DynLight, 32>,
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
// `dyn_half` traces every light's shadow rays once per 2x2 block (at the
// block's top-left pixel) into `d_half_out`; `dyn_resolve` then shades
// every pixel exactly as `dyn_lights` does, taking each light's visibility
// from the nearby half texels that lie on the same surface (position and
// normal), and traces for itself where none does (edges).
//
// A half texel holds every light's: up to sixteen, four per channel, each a
// count of open eighths in four bits (whole numbers below 65536, exact in
// 32-bit floats). With more (a room with many lamps, `rt::relight`), eight
// per channel, each a count of open sevenths in three bits (below 2^24,
// still exact).
@group(0) @binding(25) var d_half: texture_2d<f32>;
@group(0) @binding(26) var d_half_out: texture_storage_2d<rgba32float, write>;

// Every light open: 0x8888 in each channel, or 0xffffff.
const D_OPEN: vec4<f32> = vec4<f32>(34952.0);
const D_OPEN_MANY: vec4<f32> = vec4<f32>(16777215.0);
const D_SHIFT: vec4<u32> = vec4<u32>(0u, 4u, 8u, 12u);
const D_SHIFT_MANY: vec4<u32> = vec4<u32>(0u, 3u, 6u, 9u);

fn d_count() -> u32 {
    return min(dyn.counts.x, 32u);
}

// In an area with real lights (`rt::relight`) windows are wide, so their
// shadows take a wider filter.
const D_WIDE: f32 = 20.0;

// Light (linear) too weak to see.
const D_FAINT: f32 = 5e-4;
// The same for any light with its angle to the surface: no rays, it counts
// as open (lower: that adds light where shadow was).
const D_SKIP: f32 = 3e-5;

fn d_real() -> bool {
    return frame.room_lo.w > 0.5;
}

// Lights 4g .. 4g + 3 of a half texel, in open eighths (`many`: more than
// sixteen lights).
fn d_unpack(texel: vec4<f32>, g: u32, many: bool) -> vec4<f32> {
    if many {
        // No half added: at 24 bits it would round to the next number.
        let bits = u32(texel[g >> 1u]) >> ((g & 1u) * 12u);
        return vec4<f32>((vec4<u32>(bits) >> D_SHIFT_MANY) & vec4<u32>(7u)) * (8.0 / 7.0);
    }
    return vec4<f32>((vec4<u32>(u32(texel[g] + 0.5)) >> D_SHIFT) & vec4<u32>(15u));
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
        f = select(0.0, f, f * rt_luma(L.col.rgb) > D_FAINT);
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
    let count = d_count();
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
        textureStore(d_half_out, vec2<i32>(id.xy), select(D_OPEN, D_OPEN_MANY, d_count() > 16u));
        return;
    }
    let p = rt_world(pix, depth);
    let n = pbr_oct_decode(textureLoad(d_normal, pix, 0).xy);
    let level = textureLoad(d_info, pix, 0).x > 0.75;
    let bias = ray_bias(p);
    let origin = p + n * bias;
    let count = d_count();
    let rays = clamp(dyn.counts.y, 1u, 8u);
    let many = count > 16u;
    let open = select(8u, 7u, many);
    var v: array<vec4<u32>, 8>;
    for (var g = 0u; g < 8u; g++) {
        v[g] = vec4<u32>(open);
    }
    for (var i = 0u; i < count; i++) {
        let s = d_shade(dyn.lights[i], p, n, level);
        // A light too weak here to see: no rays.
        if s.x * s.y * rt_luma(dyn.lights[i].col.rgb) > D_SKIP {
            v[i >> 2u][i & 3u] = u32(round(d_vis(i, p, origin, bias, vec2<u32>(pix), rays) * f32(open)));
        }
    }
    var o: vec4<f32>;
    for (var c = 0u; c < 4u; c++) {
        if many {
            let b = (v[2u * c] << D_SHIFT_MANY) | (v[2u * c + 1u] << (D_SHIFT_MANY + vec4<u32>(12u)));
            o[c] = f32(b.x | b.y | b.z | b.w);
        } else {
            let b = v[c] << D_SHIFT;
            o[c] = f32(b.x | b.y | b.z | b.w);
        }
    }
    textureStore(d_half_out, vec2<i32>(id.xy), o);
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
    let count = d_count();
    let rays = clamp(dyn.counts.y, 1u, 8u);
    let real = d_real();

    // What each light gives here unshadowed; none: done.
    let groups = (count + 3u) / 4u;
    let many = count > 16u;
    var shade = array<vec4<f32>, 8>();
    var wide = array<vec4<bool>, 8>();
    var any_lit = false;
    var any_wide = false;
    var nominal = 0.0;
    for (var i = 0u; i < count; i++) {
        let s = d_shade(dyn.lights[i], p, n, level);
        let k = s.x * s.y;
        if k > 0.0 {
            shade[i >> 2u][i & 3u] = k;
            nominal += rt_luma(dyn.lights[i].nominal.rgb) * k;
            any_lit = true;
            if real && dyn.lights[i].nominal.w > D_WIDE {
                wide[i >> 2u][i & 3u] = true;
                any_wide = true;
            }
        }
    }
    if !any_lit {
        textureStore(d_out, pix, vec4<f32>(0.0));
        return;
    }

    // The half texels around this pixel (the blocks whose sample pixels
    // are nearest), weighted by distance and by lying on the same surface;
    // for wide windows 4 x 4 of them.
    let hd = vec2<i32>(textureDimensions(d_half));
    let fd = vec2<i32>(od);
    let base = (pix - vec2<i32>(1)) / 2;
    let tol = max(length(p - frame.camera.xyz) * 0.02, 2.0);
    var vsum = array<vec4<f32>, 8>();
    var wsum = 0.0;
    var vwide = array<vec4<f32>, 8>();
    var wwide = 0.0;
    let lo = select(0, -1, any_wide);
    let hi = select(2, 3, any_wide);
    for (var dy = lo; dy < hi; dy++) {
        for (var dx = lo; dx < hi; dx++) {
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
            let on = 1.0 - off / tol;
            let near = dx >= 0 && dx < 2 && dy >= 0 && dy < 2;
            let w = select(0.0, 1.0 / (1.0 + dot(dd, dd)) * on, near);
            let ww = 1.0 / (1.0 + 0.1 * dot(dd, dd)) * on;
            let t = textureLoad(d_half, h, 0);
            for (var c = 0u; c < groups; c++) {
                let o = d_unpack(t, c, many);
                vsum[c] += o * w;
                vwide[c] += o * ww;
            }
            wsum += w;
            wwide += ww;
        }
    }
    let have = wsum > 1e-4;
    let have_wide = wwide > 1e-4;

    var lit = vec3<f32>(0.0);
    for (var i = 0u; i < count; i++) {
        let c = i >> 2u;
        let j = i & 3u;
        let k = shade[c][j];
        if k <= 0.0 {
            continue;
        }
        var v = 0.0;
        if have_wide && wide[c][j] {
            v = vwide[c][j] / (8.0 * wwide);
        } else if have {
            v = vsum[c][j] / (8.0 * wsum);
        } else {
            v = d_vis(i, p, origin, bias, id.xy, rays);
        }
        lit += dyn.lights[i].col.rgb * k * v;
    }
    textureStore(d_out, pix, vec4<f32>(lit, nominal));
}
