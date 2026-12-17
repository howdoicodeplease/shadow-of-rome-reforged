// Path tracing, indirect specular light, and the noisy colour.
//
// Surfaces up to `pt.reuse.w` roughness get `pt.counts2.x` GGX rays
// sampled from the distribution of visible normals (Heitz 2018); each is
// shaded like a bounce ray (`pt_trace_path`) and weighted F * G2 / G1.
// Rougher surfaces take the indirect diffuse illumination instead (their
// lobe is wide enough that the cosine-weighted average stands in for it).
// Metals use their albedo as F0.
//
// Writes the specular illumination (direct + indirect, demodulated: times
// the specular albedo = radiance) and the noisy HDR colour
//   diffuse albedo * diffuse illumination + specular albedo * specular illumination,
// the input DLSS Ray Reconstruction (or the fallback denoiser) takes.
//
// Prepended: `enable wgpu_ray_query;`, pbr.wgsl, rt_common.wgsl,
// rt_trace.wgsl, pt_common.wgsl, pt_light.wgsl.

@group(0) @binding(13) var g_albedo: texture_2d<f32>;
@group(0) @binding(14) var sig_s: texture_2d<f32>;
@group(0) @binding(15) var gi_irr: texture_2d<f32>;
@group(0) @binding(16) var diff_illum: texture_2d<f32>;
@group(0) @binding(17) var out_spec_illum: texture_storage_2d<rgba16float, write>;
@group(0) @binding(18) var out_color: texture_storage_2d<rgba16float, write>;

fn smith_g1(n_dot_v: f32, a: f32) -> f32 {
    let a2 = a * a;
    return 2.0 * n_dot_v / max(n_dot_v + sqrt(a2 + (1.0 - a2) * n_dot_v * n_dot_v), 1e-6);
}

@compute @workgroup_size(8, 8)
fn spec_main(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    if any(p >= vec2<i32>(frame.size.xy)) {
        return;
    }
    pt_seed_init(p, 5u);
    let depth = textureLoad(g_depth, p, 0);
    if depth == frame.camera.w {
        textureStore(out_spec_illum, p, vec4<f32>(0.0));
        textureStore(out_color, p, vec4<f32>(0.0));
        return;
    }
    let s = pt_surf(p, depth, textureLoad(g_normal, p, 0), textureLoad(g_albedo, p, 0).rgb);
    let sa = pt_spec_albedo(s);
    var ind = vec3<f32>(0.0);
    if s.rough <= pt.reuse.w {
        let r = clamp(s.rough, PBR_MIN_ROUGHNESS, 1.0);
        let a = r * r;
        let n_dot_v = max(abs(dot(s.n, s.v)), 1e-4);
        let origin = s.pos + s.n * ray_bias(s.pos);
        let paths = max(pt.counts2.x, 1u);
        var sum = vec3<f32>(0.0);
        for (var k = 0u; k < paths; k += 1u) {
            let dir = rt_ggx_reflect(s.n, s.v, a, pt_rand2());
            let n_dot_l = dot(s.n, dir);
            if n_dot_l <= 1e-4 {
                continue;
            }
            let h = normalize(s.v + dir);
            let f = pbr_f_schlick(s.f0, clamp(dot(s.v, h), 0.0, 1.0));
            let g2 = pbr_v_smith(n_dot_l, n_dot_v, a) * 4.0 * n_dot_l * n_dot_v;
            let weight = f * clamp(g2 / max(smith_g1(n_dot_v, a), 1e-4), 0.0, 1.0);
            sum += pt_trace_path(origin, dir).lo * weight;
        }
        ind = (sum / f32(paths)) / max(sa, vec3<f32>(1e-3));
    } else {
        ind = textureLoad(gi_irr, p, 0).rgb;
    }
    let spec = pt_clamp_luma(textureLoad(sig_s, p, 0).rgb + pt_clamp_luma(ind, pt.misc.x * 4.0), pt.misc.x * 16.0);
    let diff = textureLoad(diff_illum, p, 0).rgb;
    textureStore(out_spec_illum, p, vec4<f32>(spec, 1.0));
    textureStore(out_color, p, vec4<f32>(pt_finite3(s.diff * diff + sa * spec), 1.0));
}
