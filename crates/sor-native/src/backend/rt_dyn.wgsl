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
        let to = L.pos.xyz - p;
        let dist = length(to);
        let f = d_falloff(dist, L.pos.w, L.col.w);
        if f <= 0.0 {
            continue;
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
        if shade <= 0.0 {
            continue;
        }
        nominal += rt_luma(L.nominal.rgb) * f * shade;
        // Shadow rays toward points on a disc around the flame, facing the
        // surface.
        let b = rt_basis(l);
        var vis = 0.0;
        let rot = d_hash(id.xy, dyn.counts.z, i) * 6.2831853;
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
        vis = vis / f32(rays);
        lit += L.col.rgb * f * shade * vis;
    }
    textureStore(d_out, pix, vec4<f32>(lit, nominal));
}
