// Resolve: brings the denoised trace-resolution results to full resolution
// for the forward pass. At full-resolution tracing this is a copy; at half
// resolution each pixel takes its four nearest traced neighbours, weighted
// by how well their surface matches its own (joint bilateral upsampling), so
// edges stay sharp.
//
// Outputs, full resolution:
//   visibility  rgb = light 0..2 visibility, a = ambient occlusion
//   irradiance  rgb = bounce light (multiply by albedo), a = mean hit distance
//   reflection  rgb = radiance along the mirror direction,
//               a = hit distance, or -1 where it is the rough fallback
//
// Prepended: pbr.wgsl, rt_common.wgsl.

@group(0) @binding(1) var g_depth: texture_depth_2d;
@group(0) @binding(2) var g_normal: texture_2d<f32>;
@group(0) @binding(3) var in_vis: texture_2d<f32>;
@group(0) @binding(4) var in_gi: texture_2d<f32>;
@group(0) @binding(5) var in_refl: texture_2d<f32>;
@group(0) @binding(6) var geo: texture_2d<f32>;
@group(0) @binding(7) var out_vis: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(8) var out_irr: texture_storage_2d<rgba16float, write>;
@group(0) @binding(9) var out_refl: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    if any(p >= vec2<i32>(frame.size.xy)) {
        return;
    }
    let depth = textureLoad(g_depth, p, 0);
    if depth == frame.camera.w {
        textureStore(out_vis, p, vec4<f32>(1.0));
        textureStore(out_irr, p, vec4<f32>(frame.ambient.rgb, 0.0));
        textureStore(out_refl, p, vec4<f32>(0.0, 0.0, 0.0, -1.0));
        return;
    }
    let gn = textureLoad(g_normal, p, 0);
    let n = pbr_oct_decode(gn.xy);
    let size = vec2<i32>(frame.size.zw);
    let div = i32(frame.counts.w);

    var vis: vec4<f32>;
    var gi: vec4<f32>;
    var refl: vec4<f32>;
    if div == 1 {
        vis = textureLoad(in_vis, p, 0);
        gi = textureLoad(in_gi, p, 0);
        refl = textureLoad(in_refl, p, 0);
    } else {
        let z = distance(rt_world(p, depth), frame.camera.xyz);
        let pos = (vec2<f32>(p) - vec2<f32>(frame.extra.xy)) / f32(div);
        let base = vec2<i32>(floor(pos));
        let f = fract(pos);
        var wsum = 0.0;
        var w_refl = 0.0;
        var best = 0.0;
        var nearest = clamp(base, vec2<i32>(0), size - 1);
        vis = vec4<f32>(0.0);
        gi = vec4<f32>(0.0);
        refl = vec4<f32>(0.0);
        for (var i = 0; i < 4; i += 1) {
            let o = vec2<i32>(i & 1, i >> 1);
            let q = clamp(base + o, vec2<i32>(0), size - 1);
            let qg = textureLoad(geo, q, 0);
            let bil = mix(1.0 - f.x, f.x, f32(o.x)) * mix(1.0 - f.y, f.y, f32(o.y));
            if bil > best {
                best = bil;
                nearest = q;
            }
            if qg.z <= 0.0 {
                continue;
            }
            let wz = exp(-abs(qg.z - z) / (0.03 * z + 1e-5));
            let wn = pow(max(dot(pbr_oct_decode(qg.xy), n), 0.0), 8.0);
            let w = (bil + 0.02) * wz * wn;
            vis += textureLoad(in_vis, q, 0) * w;
            gi += textureLoad(in_gi, q, 0) * w;
            wsum += w;
            let r = textureLoad(in_refl, q, 0);
            if r.a >= 0.0 {
                refl += r * w;
                w_refl += w;
            }
        }
        if wsum > 1e-5 {
            vis /= wsum;
            gi /= wsum;
        } else {
            // No traced neighbour lies on this surface (a thin object):
            // take the nearest one rather than nothing.
            vis = textureLoad(in_vis, nearest, 0);
            gi = textureLoad(in_gi, nearest, 0);
        }
        if w_refl > 1e-5 {
            refl /= w_refl;
        } else {
            refl = vec4<f32>(0.0, 0.0, 0.0, -1.0);
        }
    }

    if !rt_flag(RT_GI) {
        gi = vec4<f32>(frame.ambient.rgb, 0.0);
    }
    // Surfaces too rough for a reflection ray reflect the bounce light.
    if refl.a < 0.0 || gn.z > frame.p0.z || !rt_flag(RT_REFLECTIONS) {
        refl = vec4<f32>(gi.rgb, -1.0);
    }
    textureStore(out_vis, p, vis);
    textureStore(out_irr, p, gi);
    textureStore(out_refl, p, refl);
}
