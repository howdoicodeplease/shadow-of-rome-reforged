// Edge-stopping a-trous wavelet filter (the spatial half of an SVGF-style
// denoiser). Run a few times with a doubling step; each run blurs across
// pixels that lie on the same surface (close in depth along the surface's
// slope, same normal) and, for bounce light, close in brightness relative
// to the measured noise. Shadows and reflections stop after two runs.
//
// Prepended: pbr.wgsl, rt_common.wgsl.

struct Iter {
    // step in texels, iteration number.
    v: vec4<u32>,
}

@group(0) @binding(1) var in_vis: texture_2d<f32>;
@group(0) @binding(2) var in_gi: texture_2d<f32>;
@group(0) @binding(3) var in_refl: texture_2d<f32>;
@group(0) @binding(4) var geo: texture_2d<f32>;
@group(0) @binding(5) var variance: texture_2d<f32>;
@group(0) @binding(6) var out_vis: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(7) var out_gi: texture_storage_2d<rgba16float, write>;
@group(0) @binding(8) var out_refl: texture_storage_2d<rgba16float, write>;
@group(0) @binding(9) var<uniform> iter: Iter;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    let size = vec2<i32>(frame.size.zw);
    if any(p >= size) {
        return;
    }
    let c_vis = textureLoad(in_vis, p, 0);
    let c_gi = textureLoad(in_gi, p, 0);
    let c_refl = textureLoad(in_refl, p, 0);
    let g = textureLoad(geo, p, 0);
    if g.z <= 0.0 {
        textureStore(out_vis, p, c_vis);
        textureStore(out_gi, p, c_gi);
        textureStore(out_refl, p, c_refl);
        return;
    }
    let n = pbr_oct_decode(g.xy);
    let step = i32(iter.v.x);
    let pass_index = iter.v.y;

    // Depth slope across the surface, so a floor seen at a shallow angle is
    // not mistaken for an edge.
    let zl = textureLoad(geo, max(p - vec2<i32>(1, 0), vec2<i32>(0)), 0).z;
    let zr = textureLoad(geo, min(p + vec2<i32>(1, 0), size - 1), 0).z;
    let zu = textureLoad(geo, max(p - vec2<i32>(0, 1), vec2<i32>(0)), 0).z;
    let zd = textureLoad(geo, min(p + vec2<i32>(0, 1), size - 1), 0).z;
    var grad = vec2<f32>(0.0);
    if zl > 0.0 && zr > 0.0 { grad.x = select(zr - g.z, g.z - zl, abs(g.z - zl) < abs(zr - g.z)); }
    if zu > 0.0 && zd > 0.0 { grad.y = select(zd - g.z, g.z - zu, abs(g.z - zu) < abs(zd - g.z)); }

    let sigma_l = 4.0 * sqrt(textureLoad(variance, p, 0).a) + 1e-3;
    let l_c = rt_luma(c_gi.rgb);
    let lr_c = rt_luma(c_refl.rgb);
    let filter_refl = rt_flag(RT_REFLECTIONS) && c_refl.a >= 0.0 && g.w > 0.06 && pass_index < 2u;
    // AO travels in vis.a; the bounce-light channel is only filtered (and
    // read) when bounce light is traced.
    let filter_gi = rt_flag(RT_GI);
    let filter_vis = pass_index < 2u;

    var s_vis = c_vis;
    var s_gi = c_gi;
    var s_refl = c_refl;
    var w_vis = 1.0;
    var w_gi = 1.0;
    var w_refl = 1.0;
    for (var y = -1; y <= 1; y += 1) {
        for (var x = -1; x <= 1; x += 1) {
            if x == 0 && y == 0 {
                continue;
            }
            let o = vec2<i32>(x, y) * step;
            let q = p + o;
            if any(q < vec2<i32>(0)) || any(q >= size) {
                continue;
            }
            let qg = textureLoad(geo, q, 0);
            if qg.z <= 0.0 {
                continue;
            }
            let k = (1.0 / f32(1 + abs(x))) * (1.0 / f32(1 + abs(y)));
            let expect = dot(grad, vec2<f32>(o));
            let wz = exp(-abs(qg.z - g.z - expect) / (0.01 * g.z + 0.25 * abs(expect) + 1e-5));
            let wn = pow(max(dot(pbr_oct_decode(qg.xy), n), 0.0), 32.0);
            let w = k * wz * wn;
            if w < 1e-4 {
                continue;
            }
            if filter_gi {
                let q_gi = textureLoad(in_gi, q, 0);
                let wl = exp(-abs(rt_luma(q_gi.rgb) - l_c) / sigma_l);
                s_gi += q_gi * (w * wl);
                w_gi += w * wl;
            }
            if filter_vis {
                s_vis += textureLoad(in_vis, q, 0) * w;
                w_vis += w;
            }
            if filter_refl {
                let q_refl = textureLoad(in_refl, q, 0);
                if q_refl.a >= 0.0 {
                    let wr = w * exp(-abs(rt_luma(q_refl.rgb) - lr_c) / (0.5 * lr_c + 0.05)) * clamp(g.w * 4.0, 0.0, 1.0);
                    s_refl += q_refl * wr;
                    w_refl += wr;
                }
            }
        }
    }
    textureStore(out_vis, p, s_vis / w_vis);
    textureStore(out_gi, p, s_gi / w_gi);
    textureStore(out_refl, p, s_refl / w_refl);
}
