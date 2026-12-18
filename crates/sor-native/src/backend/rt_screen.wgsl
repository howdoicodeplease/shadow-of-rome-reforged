// The screen-space trace pass: the stand-in for rt_trace.wgsl on GPUs
// without ray tracing, or when only screen-space effects are asked for.
// Same inputs and outputs, so the denoiser, resolve and composite are
// shared:
//   - ambient occlusion: two short cosine-weighted rays per pixel, each
//     stepped through the prepass depth buffer; a step that lands behind
//     the visible surface (and not too far behind) counts as blocked,
//     faded with distance as the traced version does;
//   - reflections: one GGX-sampled mirror ray per smooth pixel, stepped
//     across the picture with growing steps and refined by bisection; the
//     hit takes the colour the picture has there, faded at the picture's
//     edges and where the hit is a back face. A ray that leaves the picture
//     or finds nothing returns the ambient colour, like a traced ray that
//     leaves the scene.
// Shadows and bounce light need rays: their outputs stay neutral.
//
// Prepended: pbr.wgsl, rt_common.wgsl.

struct ScreenFrame {
    // World -> (texel x, texel y, depth value, w) before the divide.
    pixel_from_world: mat4x4<f32>,
    // Reflection steps, bisection steps, surface thickness (world units),
    // edge fade (share of the picture).
    march: vec4<f32>,
}

@group(0) @binding(1) var g_depth: texture_depth_2d;
@group(0) @binding(2) var g_normal: texture_2d<f32>;
@group(0) @binding(3) var out_vis: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(4) var out_gi: texture_storage_2d<rgba16float, write>;
@group(0) @binding(5) var out_refl: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var out_geo: texture_storage_2d<rgba16float, write>;
@group(0) @binding(9) var scene_color: texture_2d<f32>;
@group(0) @binding(10) var<uniform> sf: ScreenFrame;

struct Probe {
    // 0 off the picture or behind the eye, 1 nothing drawn there, 2 a
    // surface.
    kind: u32,
    pixel: vec2<i32>,
    // Distance from the eye to the probe point and to the drawn surface.
    dist: f32,
    surf: f32,
    // Where the probe lands, in texels (for the edge fade).
    at: vec2<f32>,
}

fn probe(w: vec3<f32>) -> Probe {
    var o: Probe;
    o.kind = 0u;
    let h = sf.pixel_from_world * vec4<f32>(w, 1.0);
    if h.w <= 1e-6 {
        return o;
    }
    let at = h.xy / h.w;
    o.at = at;
    if any(at < vec2<f32>(0.0)) || any(at >= frame.size.xy) {
        return o;
    }
    let q = vec2<i32>(at);
    o.pixel = q;
    let d = textureLoad(g_depth, q, 0);
    if d == frame.camera.w {
        o.kind = 1u;
        return o;
    }
    o.kind = 2u;
    o.dist = distance(w, frame.camera.xyz);
    o.surf = distance(rt_world(q, d), frame.camera.xyz);
    return o;
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    if any(p >= vec2<i32>(frame.size.zw)) {
        return;
    }
    let full = rt_full_pixel(p);
    let depth = textureLoad(g_depth, full, 0);
    if depth == frame.camera.w {
        textureStore(out_vis, p, vec4<f32>(1.0));
        textureStore(out_gi, p, vec4<f32>(frame.ambient.rgb, 0.0));
        textureStore(out_refl, p, vec4<f32>(0.0));
        textureStore(out_geo, p, vec4<f32>(0.0));
        return;
    }
    let g = textureLoad(g_normal, full, 0);
    let n = pbr_oct_decode(g.xy);
    let roughness = g.z;
    let position = rt_world(full, depth);
    let view_dist = distance(position, frame.camera.xyz);
    let v = (frame.camera.xyz - position) / max(view_dist, 1e-6);
    let bias = frame.p0.w + view_dist * 1e-3;
    let origin = position + n * bias;
    let fi = frame.counts.x;

    // Ambient occlusion.
    var vis = vec4<f32>(1.0);
    if rt_flag(RT_AO) {
        let radius = frame.p0.x;
        var occ = 0.0;
        for (var k = 0u; k < 2u; k += 1u) {
            let dir = rt_cosine_dir(n, rt_rand2(full, fi, 7u + k));
            let j = rt_rand2(full, fi, 21u + k).x;
            for (var i = 0u; i < 6u; i += 1u) {
                let f = (f32(i) + j) / 6.0;
                let t = radius * f * f + bias;
                let pr = probe(origin + dir * t);
                if pr.kind == 0u {
                    break;
                }
                if pr.kind == 2u {
                    let gap = pr.dist - pr.surf;
                    if gap > max(frame.p0.w, pr.dist * 1e-3) && gap < radius {
                        occ += clamp((1.0 - t / radius) * 1.5, 0.0, 1.0);
                        break;
                    }
                }
            }
        }
        vis.a = 1.0 - occ * 0.5;
    }

    // Reflections.
    var refl = vec4<f32>(0.0, 0.0, 0.0, -1.0);
    if rt_flag(RT_REFLECTIONS) && roughness <= frame.p0.z {
        let r = clamp(roughness, 0.0, 1.0);
        let dir = rt_ggx_reflect(n, v, r * r, rt_rand2(full, fi, 13u));
        let reach = min(frame.p0.y, view_dist * 4.0 + 2000.0);
        let steps = u32(sf.march.x);
        let jitter = rt_rand2(full, fi, 17u).x;
        var t_prev = bias;
        var hit = false;
        var at = vec2<f32>(0.0);
        var hit_px = vec2<i32>(0);
        var hit_t = 0.0;
        for (var i = 0u; i < steps; i += 1u) {
            let f = (f32(i) + jitter) / f32(steps);
            let t = bias + reach * f * f;
            let pr = probe(origin + dir * t);
            if pr.kind == 0u {
                break;
            }
            if pr.kind == 2u {
                let gap = pr.dist - pr.surf;
                if gap > max(frame.p0.w, pr.dist * 1e-3) && gap < sf.march.z + (t - t_prev) {
                    // Bisect between the last step in front and this one.
                    var lo = t_prev;
                    var hi = t;
                    var best = pr;
                    for (var b = 0u; b < u32(sf.march.y); b += 1u) {
                        let mid = 0.5 * (lo + hi);
                        let pm = probe(origin + dir * mid);
                        if pm.kind == 2u && pm.dist > pm.surf {
                            hi = mid;
                            best = pm;
                        } else {
                            lo = mid;
                        }
                    }
                    hit = true;
                    hit_px = best.pixel;
                    at = best.at;
                    hit_t = hi;
                    break;
                }
            }
            t_prev = t;
        }
        refl = vec4<f32>(frame.ambient.rgb, frame.p0.y);
        if hit {
            // A back face (the picture holds its other side) is no hit.
            let hn = pbr_oct_decode(textureLoad(g_normal, hit_px, 0).xy);
            let facing = smoothstep(0.0, 0.2, -dot(hn, dir));
            let e = min(min(at.x, frame.size.x - at.x) / frame.size.x, min(at.y, frame.size.y - at.y) / frame.size.y);
            let edge = smoothstep(0.0, max(sf.march.w, 1e-3), e);
            let c = textureLoad(scene_color, hit_px, 0).rgb;
            refl = vec4<f32>(mix(frame.ambient.rgb, c, edge * facing), hit_t);
        }
    }

    textureStore(out_vis, p, vis);
    textureStore(out_gi, p, vec4<f32>(frame.ambient.rgb, 0.0));
    textureStore(out_refl, p, refl);
    textureStore(out_geo, p, vec4<f32>(g.xy, view_dist, roughness));
}
