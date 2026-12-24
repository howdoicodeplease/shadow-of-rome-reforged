// Path tracing, indirect specular light, and the noisy colour.
//
// Surfaces up to `pt.reuse.w` roughness get `pt.counts2.x` GGX rays
// sampled from the distribution of visible normals (Heitz 2018); each is
// shaded like a bounce ray (`pt_trace_path`) and weighted F * G2 / G1.
// Rougher surfaces take the indirect diffuse illumination instead (their
// lobe is wide enough that the cosine-weighted average stands in for it).
// Metals use their albedo as F0.
//
// Reflection path reuse (`PT_SPEC_REUSE`, ReSTIR with the reconnection
// shift): on glossy surfaces (roughness 0.1 up to the limit) the rays'
// paths go through a reservoir (target = luminance of BRDF x cos x the
// radiance arriving from the path's first hit), merged with last frame's
// reservoir at the reprojected pixel: its path is reconnected from this
// pixel's surface point to the same hit, and re-weighted by this pixel's
// BRDF. Near-mirror surfaces keep plain Monte Carlo (their lobe is too
// narrow to reconnect into). Reservoir texels as `pt_gi.wgsl`.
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
@group(0) @binding(19) var s_motion: texture_2d<f32>;
@group(0) @binding(20) var sp_prev_a: texture_2d<f32>;
@group(0) @binding(21) var sp_prev_b: texture_2d<f32>;
@group(0) @binding(22) var sp_prev_c: texture_2d<f32>;
@group(0) @binding(23) var sp_out_a: texture_storage_2d<rgba32float, write>;
@group(0) @binding(24) var sp_out_b: texture_storage_2d<rgba16float, write>;
@group(0) @binding(25) var sp_out_c: texture_storage_2d<rgba16float, write>;
// Distance to the reflected surface (Ray Reconstruction's specular hit
// distance), world units; 0 where no reflection ray was traced.
@group(0) @binding(26) var out_spec_hit: texture_storage_2d<r32float, write>;

const PT_SPEC_REUSE: u32 = 32u;
// Smoother than this, every pixel traces a new reflection every frame.
const SPEC_KEEP_ROUGH: f32 = 0.3;
// Rougher than this, a quarter of the blocks trace a new one, not half.
const SPEC_QUARTER_ROUGH: f32 = 0.45;

// BRDF x cos toward `l` (GGX), times nothing else.
fn spec_f_cos(s: PtSurf, l: vec3<f32>, a: f32, n_dot_v: f32) -> vec3<f32> {
    let n_dot_l = dot(s.n, l);
    if n_dot_l <= 1e-4 {
        return vec3<f32>(0.0);
    }
    let h = normalize(s.v + l);
    let f = pbr_f_schlick(s.f0, clamp(dot(s.v, h), 0.0, 1.0));
    return f * (pbr_d_ggx(max(dot(s.n, h), 0.0), a) * pbr_v_smith(n_dot_l, n_dot_v, a) * n_dot_l);
}

struct SpRes {
    pos: vec3<f32>,
    n: vec3<f32>,
    lo: vec3<f32>,
    w_sum: f32,
    m: f32,
    p: f32,
}

fn sp_add(r: ptr<function, SpRes>, pos: vec3<f32>, n: vec3<f32>, lo: vec3<f32>, w: f32, m: f32, p: f32) {
    let ww = select(0.0, w, w > 0.0 && pt_finite(w));
    (*r).w_sum += ww;
    (*r).m += m;
    if ww > 0.0 && pt_rand() * (*r).w_sum <= ww {
        (*r).pos = pos;
        (*r).n = n;
        (*r).lo = lo;
        (*r).p = p;
    }
}

fn smith_g1(n_dot_v: f32, a: f32) -> f32 {
    let a2 = a * a;
    return 2.0 * n_dot_v / max(n_dot_v + sqrt(a2 + (1.0 - a2) * n_dot_v * n_dot_v), 1e-6);
}

// Whether this pixel keeps last frame's reflection path and traces no new
// one, by the turns of the bounce light (`gi_initial`): in a game frame one
// 8x8 block of every two (of every four where rough) traces, in an
// in-between none. Only on surfaces whose lobe is wide enough for a kept
// path to stay in it while the camera moves, with a history long enough to
// stand on its own, and while nothing blocks the path now.
fn spec_keeps(p: vec2<i32>, s: PtSurf, origin: vec3<f32>, last: SpRes, last_m: f32) -> bool {
    if !pt_flag2(PT2_SPEC_HALF) || !pt_flag(PT_GI_HALF) || s.rough < SPEC_KEEP_ROUGH || last_m < 4.0 {
        return false;
    }
    if !pt_flag2(PT2_GI_KEEP) {
        let now = pt.counts3.w >> 8u;
        let checker = (u32(p.x) >> 3u) + (u32(p.y) >> 3u);
        let quarter = ((u32(p.x) >> 3u) & 1u) + 2u * (checker & 1u);
        if select((checker + now) & 1u, (quarter + now) & 3u, s.rough >= SPEC_QUARTER_ROUGH) == 0u {
            return false;
        }
    }
    // No light found in the last frames' reflections: nothing to check.
    if last.p <= 0.0 {
        return true;
    }
    let d = last.pos - s.pos;
    let dl = length(d);
    let bias = ray_bias(s.pos);
    let reach = select(dl - 2.0 * bias, pt.misc.w, dl > 0.5 * pt.misc.w);
    return trace(origin, d / dl, max(reach, bias), MASK_ALL, true).kind == RAY_QUERY_INTERSECTION_NONE;
}

@compute @workgroup_size(8, 8)
fn spec_main(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    if any(p >= vec2<i32>(frame.size.xy)) {
        return;
    }
    pt_seed_init(p, 5u);
    pt_mirror_ray = true;
    let depth = textureLoad(g_depth, p, 0);
    if depth == frame.camera.w {
        textureStore(out_spec_illum, p, vec4<f32>(0.0));
        textureStore(out_color, p, vec4<f32>(0.0));
        textureStore(sp_out_a, p, vec4<f32>(0.0));
        textureStore(sp_out_b, p, vec4<f32>(0.0));
        textureStore(sp_out_c, p, vec4<f32>(0.0));
        textureStore(out_spec_hit, p, vec4<f32>(0.0));
        return;
    }
    let s = pt_surf(p, depth, textureLoad(g_normal, p, 0), textureLoad(g_albedo, p, 0).rgb);
    let sa = pt_spec_albedo(s);
    var ind = vec3<f32>(0.0);
    var hit_dist = 0.0;
    let reuse = pt_flag(PT_SPEC_REUSE) && s.rough >= 0.1 && s.rough <= pt.reuse.w;
    var res = SpRes(vec3<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), 0.0, 0.0, 0.0);
    if reuse {
        let r = clamp(s.rough, PBR_MIN_ROUGHNESS, 1.0);
        let a = r * r;
        let n_dot_v = max(abs(dot(s.n, s.v)), 1e-4);
        let origin = s.pos + s.n * ray_bias(s.pos);
        // Last frame's reservoir, reconnected from this surface point
        // (`last.p` 0: it holds no path).
        var last = SpRes(vec3<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), 0.0, 0.0, 0.0);
        var last_m = 0.0;
        if pt.counts2.w == 0u {
            let mv = textureLoad(s_motion, p, 0).xy;
            let pp = vec2<i32>(floor(pt_prev_pixel(p, mv)));
            if pt_in_bounds(pp) {
                let expect = (frame.prev_pixel_from_world * vec4<f32>(s.pos, 1.0)).w;
                if pt_similar(textureLoad(pt_prev_geo, pp, 0), s.n, expect, 0.1, 0.9) {
                    let qa = textureLoad(sp_prev_a, pp, 0);
                    let qb = textureLoad(sp_prev_b, pp, 0);
                    let qc = textureLoad(sp_prev_c, pp, 0);
                    last_m = min(qb.w, pt.reuse.y);
                    let d = qa.xyz - s.pos;
                    let dl = length(d);
                    if qb.w > 0.0 && qa.w > 0.0 && dl > 1e-3 {
                        last.pos = qa.xyz;
                        last.n = qc.xyz;
                        last.lo = qb.rgb;
                        last.p = rt_luma(qb.rgb * spec_f_cos(s, d / dl, a, n_dot_v));
                        // A path found by a rare ray at the lobe's edge
                        // carries a large weight. On people (moving) and with
                        // the camera turning, the lobe can come to point at
                        // it, and that weight then made a white speck. So a
                        // kept path never gets brighter than it was (a little
                        // more each frame added up to a speck all the same),
                        // and it counts for less the more the surface turned
                        // to or from it, so new paths soon take over.
                        let grown = last.p / max(qc.w, 1e-9);
                        last_m = max(1.0, last_m * clamp(min(grown, 1.0 / max(grown, 1e-9)), 0.1, 1.0));
                        last.w_sum = min(last.p, qc.w) * qa.w * last_m;
                    }
                }
            }
        }
        let paths = select(max(pt.counts2.x, 1u), 0u, spec_keeps(p, s, origin, last, last_m));
        for (var k = 0u; k < paths; k += 1u) {
            let dir = rt_ggx_reflect(s.n, s.v, a, pt_blue2());
            let n_dot_l = dot(s.n, dir);
            if n_dot_l <= 1e-4 {
                res.m += 1.0;
                continue;
            }
            let h = normalize(s.v + dir);
            let f = pbr_f_schlick(s.f0, clamp(dot(s.v, h), 0.0, 1.0));
            let g2 = pbr_v_smith(n_dot_l, n_dot_v, a) * 4.0 * n_dot_l * n_dot_v;
            // f cos / pdf of the visible-normal sampling = F G2 / G1.
            let weight = f * clamp(g2 / max(smith_g1(n_dot_v, a), 1e-4), 0.0, 1.0);
            let path = pt_trace_path(origin, dir);
            let p_hat = rt_luma(path.lo * spec_f_cos(s, dir, a, n_dot_v));
            sp_add(&res, path.pos, path.n, path.lo, rt_luma(path.lo * weight), 1.0, p_hat);
        }
        if last_m > 0.0 {
            sp_add(&res, last.pos, last.n, last.lo, last.w_sum, last_m, last.p);
        }
        var w = 0.0;
        if res.m > 0.0 && res.p > 0.0 {
            w = res.w_sum / (res.m * res.p);
            w = select(0.0, w, pt_finite(w));
        }
        let d = res.pos - s.pos;
        let dl = length(d);
        hit_dist = select(0.0, dl, res.w_sum > 0.0);
        if w > 0.0 && dl > 1e-3 {
            ind = (res.lo * spec_f_cos(s, d / dl, a, n_dot_v) * w) / max(sa, vec3<f32>(1e-3));
        }
        textureStore(sp_out_a, p, vec4<f32>(res.pos, w));
        textureStore(sp_out_b, p, vec4<f32>(res.lo, res.m));
        textureStore(sp_out_c, p, vec4<f32>(res.n, res.p));
    } else {
        textureStore(sp_out_a, p, vec4<f32>(0.0));
        textureStore(sp_out_b, p, vec4<f32>(0.0));
        textureStore(sp_out_c, p, vec4<f32>(0.0));
    }
    if reuse {
    } else if s.rough <= pt.reuse.w {
        let r = clamp(s.rough, PBR_MIN_ROUGHNESS, 1.0);
        let a = r * r;
        let n_dot_v = max(abs(dot(s.n, s.v)), 1e-4);
        let origin = s.pos + s.n * ray_bias(s.pos);
        let paths = max(pt.counts2.x, 1u);
        var sum = vec3<f32>(0.0);
        var dist = 0.0;
        var dist_n = 0.0;
        for (var k = 0u; k < paths; k += 1u) {
            let dir = rt_ggx_reflect(s.n, s.v, a, pt_blue2());
            let n_dot_l = dot(s.n, dir);
            if n_dot_l <= 1e-4 {
                continue;
            }
            let h = normalize(s.v + dir);
            let f = pbr_f_schlick(s.f0, clamp(dot(s.v, h), 0.0, 1.0));
            let g2 = pbr_v_smith(n_dot_l, n_dot_v, a) * 4.0 * n_dot_l * n_dot_v;
            let weight = f * clamp(g2 / max(smith_g1(n_dot_v, a), 1e-4), 0.0, 1.0);
            let path = pt_trace_path(origin, dir);
            sum += path.lo * weight;
            dist += length(path.pos - origin);
            dist_n += 1.0;
        }
        hit_dist = select(0.0, dist / max(dist_n, 1.0), dist_n > 0.0);
        ind = (sum / f32(paths)) / max(sa, vec3<f32>(1e-3));
    } else {
        ind = textureLoad(gi_irr, p, 0).rgb;
    }
    let spec = pt_clamp_luma(textureLoad(sig_s, p, 0).rgb + pt_clamp_luma(ind, pt.misc.x * 4.0), pt.misc.x * 16.0);
    let diff = textureLoad(diff_illum, p, 0).rgb;
    textureStore(out_spec_illum, p, vec4<f32>(spec, 1.0));
    textureStore(out_spec_hit, p, vec4<f32>(select(0.0, hit_dist, pt_finite(hit_dist)), 0.0, 0.0, 0.0));
    textureStore(out_color, p, vec4<f32>(pt_finite3(s.diff * diff + sa * spec), 1.0));
}
