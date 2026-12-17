// Path tracing, the fallback denoiser (when DLSS Ray Reconstruction is not
// used): SVGF-style, on the demodulated signals (diffuse and specular
// illumination, so texture detail never blurs).
//
// `dn_temporal`: reprojects last frame's history with the motion vectors
// (bilinear over the taps whose depth and normal agree), blends with the
// new sample (1 / history length, capped; specular history is shorter on
// smooth surfaces, whose reflections move with the eye), and keeps the
// first two luminance moments for the variance.
// `dn_atrous`: one 5x5 a-trous run at `step` (run four times: 1, 2, 4, 8),
// edge-stopping on normal, linear depth and luminance against the
// variance.
// `dn_remod`: diffuse albedo * diffuse + specular albedo * specular = the
// denoised HDR colour.
//
// Prepended: pbr.wgsl, rt_common.wgsl, pt_common.wgsl.

@group(0) @binding(13) var in_diff: texture_2d<f32>;
@group(0) @binding(14) var in_spec: texture_2d<f32>;
@group(0) @binding(15) var g_motion: texture_2d<f32>;
@group(0) @binding(16) var geo_cur: texture_2d<f32>;
@group(0) @binding(17) var geo_prev: texture_2d<f32>;
@group(0) @binding(18) var hist_diff: texture_2d<f32>;
@group(0) @binding(19) var hist_spec: texture_2d<f32>;
@group(0) @binding(20) var hist_mom: texture_2d<f32>;
@group(0) @binding(21) var normal_rough: texture_2d<f32>;
@group(0) @binding(22) var out_diff: texture_storage_2d<rgba16float, write>;
@group(0) @binding(23) var out_spec: texture_storage_2d<rgba16float, write>;
@group(0) @binding(24) var out_mom: texture_storage_2d<rgba16float, write>;

struct Step {
    // x: step in pixels.
    v: vec4<u32>,
}
@group(0) @binding(25) var<uniform> dn_step: Step;
@group(0) @binding(26) var mom: texture_2d<f32>;

@group(0) @binding(27) var diff_albedo: texture_2d<f32>;
@group(0) @binding(28) var spec_albedo: texture_2d<f32>;
@group(0) @binding(29) var out_color: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn dn_temporal(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    if any(p >= vec2<i32>(frame.size.xy)) {
        return;
    }
    let g = textureLoad(geo_cur, p, 0);
    if g.w <= 0.0 {
        textureStore(out_diff, p, vec4<f32>(0.0));
        textureStore(out_spec, p, vec4<f32>(0.0));
        textureStore(out_mom, p, vec4<f32>(0.0));
        return;
    }
    let cur_d = pt_finite3(textureLoad(in_diff, p, 0).rgb);
    let cur_s = pt_finite3(textureLoad(in_spec, p, 0).rgb);
    let ld = rt_luma(cur_d);
    let ls = rt_luma(cur_s);

    var sum_w = 0.0;
    var hd = vec4<f32>(0.0);
    var hs = vec4<f32>(0.0);
    var hm = vec4<f32>(0.0);
    if pt.counts2.w == 0u {
        let mv = textureLoad(g_motion, p, 0).xy;
        let pf = pt_prev_pixel(p, mv) - 0.5;
        let base = vec2<i32>(floor(pf));
        let f = pf - floor(pf);
        for (var k = 0; k < 4; k += 1) {
            let o = vec2<i32>(k & 1, k >> 1u);
            let q = base + o;
            if !pt_in_bounds(q) {
                continue;
            }
            let gp = textureLoad(geo_prev, q, 0);
            if !pt_similar(gp, g.xyz, g.w, 0.1, 0.9) {
                continue;
            }
            let bw = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
            if bw <= 0.0 {
                continue;
            }
            sum_w += bw;
            hd += textureLoad(hist_diff, q, 0) * bw;
            hs += textureLoad(hist_spec, q, 0) * bw;
            hm += textureLoad(hist_mom, q, 0) * bw;
        }
    }
    let cap = max(pt.misc.y, 1.0);
    var len_d = 1.0;
    var len_s = 1.0;
    var od = cur_d;
    var os = cur_s;
    var m = vec4<f32>(ld, ld * ld, ls, ls * ls);
    if sum_w > 0.05 {
        hd /= sum_w;
        hs /= sum_w;
        hm /= sum_w;
        let rough = textureLoad(normal_rough, p, 0).a;
        let cap_s = clamp(cap * rough * 2.0, 3.0, cap);
        len_d = min(hd.a + 1.0, cap);
        len_s = min(hs.a + 1.0, cap_s);
        let ad = 1.0 / len_d;
        let as_ = 1.0 / len_s;
        od = mix(hd.rgb, cur_d, ad);
        os = mix(hs.rgb, cur_s, as_);
        m = vec4<f32>(mix(hm.xy, m.xy, ad), mix(hm.zw, m.zw, as_));
    }
    textureStore(out_diff, p, vec4<f32>(pt_finite3(od), len_d));
    textureStore(out_spec, p, vec4<f32>(pt_finite3(os), len_s));
    textureStore(out_mom, p, m);
}

@compute @workgroup_size(8, 8)
fn dn_atrous(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    if any(p >= vec2<i32>(frame.size.xy)) {
        return;
    }
    let g = textureLoad(geo_cur, p, 0);
    let cd = textureLoad(in_diff, p, 0);
    let cs = textureLoad(in_spec, p, 0);
    if g.w <= 0.0 {
        textureStore(out_diff, p, cd);
        textureStore(out_spec, p, cs);
        return;
    }
    let mo = textureLoad(mom, p, 0);
    // The variance of the accumulated mean: the signal's temporal variance
    // over the history length (a young history is trusted less, and
    // blurred more, by the same token), plus a little relative slack.
    let ld0 = rt_luma(cd.rgb);
    let ls0 = rt_luma(cs.rgb);
    let var_d = max(mo.y - mo.x * mo.x, 0.0) / max(cd.a, 1.0) + 0.01 * ld0 * ld0;
    let var_s = max(mo.w - mo.z * mo.z, 0.0) / max(cs.a, 1.0) + 0.01 * ls0 * ls0;
    let sig_d = 3.0 * sqrt(var_d) + 1e-3;
    let sig_s = 3.0 * sqrt(var_s) + 1e-3;
    let lcd = rt_luma(cd.rgb);
    let lcs = rt_luma(cs.rgb);
    let st = i32(max(dn_step.v.x, 1u));
    var kernel = array<f32, 3>(0.375, 0.25, 0.0625);
    var sd = vec3<f32>(0.0);
    var ss = vec3<f32>(0.0);
    var wd = 0.0;
    var ws = 0.0;
    for (var dy = -2; dy <= 2; dy += 1) {
        for (var dx = -2; dx <= 2; dx += 1) {
            let q = p + vec2<i32>(dx, dy) * st;
            if !pt_in_bounds(q) {
                continue;
            }
            let gq = textureLoad(geo_cur, q, 0);
            if gq.w <= 0.0 {
                continue;
            }
            let h = kernel[abs(dx)] * kernel[abs(dy)];
            let wz = exp(-abs(g.w - gq.w) / (max(0.01 * g.w, 1e-4) * f32(st)));
            let wn = pow(max(dot(g.xyz, gq.xyz), 0.0), 32.0);
            let qd = textureLoad(in_diff, q, 0).rgb;
            let qs = textureLoad(in_spec, q, 0).rgb;
            let w1 = h * wz * wn * exp(-abs(rt_luma(qd) - lcd) / sig_d);
            let w2 = h * wz * wn * exp(-abs(rt_luma(qs) - lcs) / sig_s);
            sd += qd * w1;
            wd += w1;
            ss += qs * w2;
            ws += w2;
        }
    }
    let od = select(cd.rgb, sd / wd, wd > 1e-6);
    let os = select(cs.rgb, ss / ws, ws > 1e-6);
    textureStore(out_diff, p, vec4<f32>(pt_finite3(od), cd.a));
    textureStore(out_spec, p, vec4<f32>(pt_finite3(os), cs.a));
}

@compute @workgroup_size(8, 8)
fn dn_remod(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    if any(p >= vec2<i32>(frame.size.xy)) {
        return;
    }
    let c = textureLoad(diff_albedo, p, 0).rgb * textureLoad(in_diff, p, 0).rgb + textureLoad(spec_albedo, p, 0).rgb * textureLoad(in_spec, p, 0).rgb;
    textureStore(out_color, p, vec4<f32>(pt_finite3(c), 1.0));
}
