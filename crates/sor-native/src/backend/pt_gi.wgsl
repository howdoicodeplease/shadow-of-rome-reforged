// Path tracing, indirect diffuse light: ReSTIR GI.
//
// `gi_initial`: per pixel, `pt.counts2.x` cosine-weighted bounce rays; each
// hit is shaded (`pt_shade_hit`: one light sample with its shadow ray times
// the hit's albedo, the baked fill, and last frame's radiance where the hit
// was on screen for further bounces; the sky on a miss). The samples go
// through a reservoir (target = luminance of the arriving radiance times
// cos), merged with last frame's reservoir at the reprojected pixel.
//
// `gi_spatial`: merges neighbours' reservoirs, each re-targeted at this
// pixel with the solid-angle Jacobian of the shift (receiver moved from the
// neighbour's surface point to this one) and a visibility ray, then writes
// the diffuse illumination: direct (from `di_spatial`, with the fill) plus
// indirect, demodulated (multiply by the diffuse albedo for radiance), and
// the indirect part alone (the rough-surface specular fallback).
//
// Reservoir texels: a (rgba32float) = sample position xyz, W;
// b (rgba16float) = arriving radiance rgb, M; c (rgba16float) = sample
// normal xyz, target.
//
// Prepended: `enable wgpu_ray_query;`, pbr.wgsl, rt_common.wgsl,
// rt_trace.wgsl, pt_common.wgsl, pt_light.wgsl.

@group(0) @binding(13) var g_motion: texture_2d<f32>;
@group(0) @binding(14) var gi_prev_a: texture_2d<f32>;
@group(0) @binding(15) var gi_prev_b: texture_2d<f32>;
@group(0) @binding(16) var gi_prev_c: texture_2d<f32>;
@group(0) @binding(17) var out_a: texture_storage_2d<rgba32float, write>;
@group(0) @binding(18) var out_b: texture_storage_2d<rgba16float, write>;
@group(0) @binding(19) var out_c: texture_storage_2d<rgba16float, write>;

@group(0) @binding(20) var gi_a: texture_2d<f32>;
@group(0) @binding(21) var gi_b: texture_2d<f32>;
@group(0) @binding(22) var gi_c: texture_2d<f32>;
@group(0) @binding(23) var geo_cur: texture_2d<f32>;
@group(0) @binding(24) var sig_d: texture_2d<f32>;
@group(0) @binding(25) var out_diff_illum: texture_storage_2d<rgba16float, write>;
@group(0) @binding(26) var out_gi_irr: texture_storage_2d<rgba16float, write>;

// How much brighter a bounce sample may get on another surface point than it
// was where it was found: kept from last frame, and taken from a neighbour. A
// ray found just above the surface carries a large weight; on a bump or a
// moving person that then faces it, that weight made a white speck, which
// stayed for as long as the sample was kept.
const GI_GAIN: f32 = 1.25;
const GI_GAIN_NEAR: f32 = 2.0;

struct GiRes {
    pos: vec3<f32>,
    n: vec3<f32>,
    lo: vec3<f32>,
    w_sum: f32,
    m: f32,
    p: f32,
}

fn gi_empty() -> GiRes {
    return GiRes(vec3<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), 0.0, 0.0, 0.0);
}

fn gi_add(r: ptr<function, GiRes>, pos: vec3<f32>, n: vec3<f32>, lo: vec3<f32>, w: f32, m: f32, p: f32) {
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

fn gi_weight(r: GiRes) -> f32 {
    if r.m <= 0.0 || r.p <= 0.0 {
        return 0.0;
    }
    let w = r.w_sum / (r.m * r.p);
    return select(0.0, w, pt_finite(w));
}

// Target of a sample at a receiver: arriving luminance times cos.
fn gi_target(x: vec3<f32>, n: vec3<f32>, pos: vec3<f32>, lo: vec3<f32>) -> f32 {
    let d = pos - x;
    let l = length(d);
    if l <= 1e-4 {
        return 0.0;
    }
    return rt_luma(lo) * max(dot(n, d / l), 0.0);
}

@compute @workgroup_size(8, 8)
fn gi_initial(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    if any(p >= vec2<i32>(frame.size.xy)) {
        return;
    }
    pt_seed_init(p, 3u);
    let depth = textureLoad(g_depth, p, 0);
    if depth == frame.camera.w {
        textureStore(out_a, p, vec4<f32>(0.0));
        textureStore(out_b, p, vec4<f32>(0.0));
        textureStore(out_c, p, vec4<f32>(0.0));
        return;
    }
    let s = pt_surf(p, depth, textureLoad(g_normal, p, 0), vec3<f32>(1.0));
    let origin = s.pos + s.n * ray_bias(s.pos);

    var r = gi_empty();
    // Last frame's reservoir first (the merge order does not matter): with
    // PT_GI_HALF the pixels of one checkerboard colour per frame keep it
    // and trace nothing new, unless it was lost (disocclusion, new pixel).
    var reused = false;
    if pt_flag(PT_RESTIR) && pt.counts2.w == 0u {
        let mv = textureLoad(g_motion, p, 0).xy;
        let pp = vec2<i32>(floor(pt_prev_pixel(p, mv)));
        if pt_in_bounds(pp) {
            let expect = (frame.prev_pixel_from_world * vec4<f32>(s.pos, 1.0)).w;
            if pt_similar(textureLoad(pt_prev_geo, pp, 0), s.n, expect, 0.1, 0.9) {
                let qa = textureLoad(gi_prev_a, pp, 0);
                let qb = textureLoad(gi_prev_b, pp, 0);
                let qc = textureLoad(gi_prev_c, pp, 0);
                if qb.w > 0.0 && qa.w > 0.0 {
                    let m = min(qb.w, pt.reuse.y);
                    let t = gi_target(s.pos, s.n, qa.xyz, qb.rgb);
                    let held = select(t, min(t, qc.w * GI_GAIN), pt_flag2(PT2_GI_GAIN));
                    gi_add(&r, qa.xyz, qc.xyz, qb.rgb, held * qa.w * m, m, t);
                    reused = true;
                } else if qb.w > 0.0 {
                    r.m += min(qb.w, pt.reuse.y);
                }
            }
        }
    }
    // Which half traces this frame: 8x8 blocks (a whole warp/wave skips
    // or traces together; a per-pixel checkerboard left half of every
    // warp idle and saved little), or the old per-pixel checkerboard.
    let cell = select((u32(p.x) >> 3u) + (u32(p.y) >> 3u), u32(p.x + p.y), pt_flag(PT_GI_HALF_PIXEL));
    let turn_now = (pt.counts3.w >> 8u) & 3u;
    var skip = reused && pt_flag(PT_GI_HALF) && ((cell + turn_now) & 1u) == 1u;
    if reused && pt_flag2(PT2_GI_QUARTER) {
        // One 8x8 block of every 2x2 blocks per frame.
        let turn = ((u32(p.x) >> 3u) & 1u) + 2u * ((((u32(p.x) >> 3u) + (u32(p.y) >> 3u))) & 1u);
        skip = ((turn + turn_now) & 3u) != 0u;
    }
    // In-between frames: every pixel that found its reservoir keeps it (the
    // game frames around it trace as many new samples a second as without
    // in-betweens); only pixels that lost theirs trace.
    skip = skip || (reused && pt_flag2(PT2_GI_KEEP));
    // A kept sample that something now blocks (a character walked in front
    // of the bounce, its shadow moved) is stale: this pixel traces anew
    // this frame. Without it the kept half showed last frame's bounce in
    // 8x8 blocks next to the fresh half, a checkerboard DLSS RR shows
    // raw where it has no history (disocclusion; Dec 22). One shadow ray
    // instead of a path (PT_GI_HALF_CHECK, SOR_PT_GI_HALF_CHECK=0 = old).
    if skip && pt_flag(PT_GI_HALF_CHECK) {
        let dq = r.pos - s.pos;
        let dist_q = length(dq);
        if dist_q > 1e-3 {
            let far = dist_q > 0.5 * pt.misc.w;
            let bias = ray_bias(s.pos);
            let reach = select(dist_q - 2.0 * bias, pt.misc.w, far);
            if trace(origin, dq / dist_q, max(reach, bias), MASK_ALL, true).kind != RAY_QUERY_INTERSECTION_NONE {
                skip = false;
                r = gi_empty();
            }
        }
    }
    let paths = select(max(pt.counts2.x, 1u), 0u, skip);
    for (var k = 0u; k < paths; k += 1u) {
        let dir = rt_cosine_dir(s.n, pt_blue2());
        let c = dot(s.n, dir);
        if c <= 1e-4 {
            r.m += 1.0;
            continue;
        }
        let path = pt_trace_path(origin, dir);
        let t = rt_luma(path.lo) * c;
        // Source pdf cos / pi.
        gi_add(&r, path.pos, path.n, path.lo, t * PBR_PI / c, 1.0, t);
    }
    textureStore(out_a, p, vec4<f32>(r.pos, gi_weight(r)));
    textureStore(out_b, p, vec4<f32>(r.lo, r.m));
    textureStore(out_c, p, vec4<f32>(r.n, r.p));
}

@compute @workgroup_size(8, 8)
fn gi_spatial(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    if any(p >= vec2<i32>(frame.size.xy)) {
        return;
    }
    pt_seed_init(p, 4u);
    let depth = textureLoad(g_depth, p, 0);
    if depth == frame.camera.w {
        textureStore(out_diff_illum, p, vec4<f32>(0.0));
        textureStore(out_gi_irr, p, vec4<f32>(0.0));
        return;
    }
    let s = pt_surf(p, depth, textureLoad(g_normal, p, 0), vec3<f32>(1.0));
    let lin = pt_lin_depth(s.pos);
    let bias = ray_bias(s.pos);
    let origin = s.pos + s.n * bias;

    var r = gi_empty();
    let qa = textureLoad(gi_a, p, 0);
    let qb = textureLoad(gi_b, p, 0);
    let qc = textureLoad(gi_c, p, 0);
    gi_add(&r, qa.xyz, qc.xyz, qb.rgb, qc.w * qa.w * qb.w, qb.w, qc.w);
    // Visibility at the end (PT_GI_VIS_EACH off): neighbours merge
    // untraced and only the winner gets one shadow ray; a blocked winner
    // falls back to the pixel's own sample. Saves ~3 rays a pixel.
    let vis_each = pt_flag(PT_GI_VIS_EACH);
    let own = r;
    var won_far = false;
    var won_nb = false;

    if pt_flag(PT_RESTIR) {
        for (var k = 0u; k < pt.counts.z; k += 1u) {
            let u = pt_rand2();
            let rad = pt.reuse.z * sqrt(u.x);
            // One neighbour per quarter of the disc, in the same order at
            // every pixel: better spread, and pixels side by side read
            // memory side by side.
            let turn = 6.2831853 * select(u.y, (f32(k & 3u) + u.y) * 0.25, pt_flag2(PT2_GI_QUAD));
            let off = vec2<i32>(round(rad * vec2<f32>(cos(turn), sin(turn))));
            let np = p + off;
            if !pt_in_bounds(np) || all(off == vec2<i32>(0)) {
                continue;
            }
            if !pt_similar(textureLoad(geo_cur, np, 0), s.n, lin, 0.1, 0.9) {
                continue;
            }
            let na = textureLoad(gi_a, np, 0);
            let nb = textureLoad(gi_b, np, 0);
            let nc = textureLoad(gi_c, np, 0);
            if nb.w <= 0.0 || na.w <= 0.0 {
                continue;
            }
            let y = na.xyz;
            let dq = y - s.pos;
            let dist_q = length(dq);
            if dist_q <= 1e-3 {
                continue;
            }
            let dir_q = dq / dist_q;
            if dot(s.n, dir_q) <= 0.0 {
                continue;
            }
            // Jacobian of moving the receiver from the neighbour's point
            // to this one (1 for sky samples, which sit at the ray's end).
            var jac = 1.0;
            let far = dist_q > 0.5 * pt.misc.w;
            if !far {
                let xr = rt_world(np, textureLoad(g_depth, np, 0));
                let dr = y - xr;
                let dist_r = length(dr);
                let cos_q = dot(nc.xyz, -dir_q);
                let cos_r = dot(nc.xyz, -dr / max(dist_r, 1e-4));
                if cos_q <= 0.0 || cos_r <= 1e-3 {
                    continue;
                }
                jac = (cos_q / cos_r) * (dist_r * dist_r) / (dist_q * dist_q);
                if !(jac > 0.05 && jac < 20.0) {
                    continue;
                }
                jac = min(jac, 8.0);
            }
            if vis_each {
                let reach = select(dist_q - 2.0 * bias, pt.misc.w, far);
                if trace(origin, dir_q, max(reach, bias), MASK_ALL, true).kind != RAY_QUERY_INTERSECTION_NONE {
                    continue;
                }
            }
            let t = gi_target(s.pos, s.n, y, nb.rgb);
            let held = select(t * jac, min(t * jac, nc.w * GI_GAIN_NEAR), pt_flag2(PT2_GI_GAIN));
            gi_add(&r, y, nc.xyz, nb.rgb, held * na.w * nb.w, nb.w, t);
            // The current pick is this neighbour's (the pixel's own sample
            // can't be picked again once a neighbour won).
            if all(r.pos == y) && r.p == t {
                won_nb = true;
                won_far = far;
            }
        }
        if !vis_each && won_nb {
            let dq = r.pos - s.pos;
            let dist_q = length(dq);
            let reach = select(dist_q - 2.0 * bias, pt.misc.w, won_far);
            if trace(origin, dq / max(dist_q, 1e-4), max(reach, bias), MASK_ALL, true).kind != RAY_QUERY_INTERSECTION_NONE {
                r = own;
            }
        }
    }

    let w = gi_weight(r);
    var ind = vec3<f32>(0.0);
    let d = r.pos - s.pos;
    let dl = length(d);
    if w > 0.0 && dl > 1e-4 {
        ind = r.lo * (max(dot(s.n, d / dl), 0.0) * w / PBR_PI);
    }
    ind = pt_clamp_luma(ind, pt.misc.x);
    let direct = textureLoad(sig_d, p, 0).rgb;
    textureStore(out_diff_illum, p, vec4<f32>(direct + ind, 1.0));
    textureStore(out_gi_irr, p, vec4<f32>(ind, 1.0));
}
