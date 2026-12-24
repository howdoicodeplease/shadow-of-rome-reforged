// Temporal accumulation: each trace-resolution pixel finds where its
// surface was last frame (motion vectors, or the previous camera when there
// are none), checks that the history there is the same surface, and blends
// this frame's noisy sample into it. Also tracks the brightness moments of
// the bounce light, whose variance steers the spatial filter.
//
// Prepended: pbr.wgsl, rt_common.wgsl.

@group(0) @binding(1) var raw_vis: texture_2d<f32>;
@group(0) @binding(2) var raw_gi: texture_2d<f32>;
@group(0) @binding(3) var raw_refl: texture_2d<f32>;
@group(0) @binding(4) var geo: texture_2d<f32>;
@group(0) @binding(5) var prev_geo: texture_2d<f32>;
@group(0) @binding(6) var hist_vis: texture_2d<f32>;
@group(0) @binding(7) var hist_gi: texture_2d<f32>;
@group(0) @binding(8) var hist_refl: texture_2d<f32>;
@group(0) @binding(9) var hist_var: texture_2d<f32>;
@group(0) @binding(10) var motion: texture_2d<f32>;
@group(0) @binding(11) var g_depth: texture_depth_2d;
@group(0) @binding(12) var out_vis: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(13) var out_gi: texture_storage_2d<rgba16float, write>;
@group(0) @binding(14) var out_refl: texture_storage_2d<rgba16float, write>;
@group(0) @binding(15) var out_var: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    let size = vec2<i32>(frame.size.zw);
    if any(p >= size) {
        return;
    }
    let vis = textureLoad(raw_vis, p, 0);
    let gi = textureLoad(raw_gi, p, 0);
    let refl = textureLoad(raw_refl, p, 0);
    let g = textureLoad(geo, p, 0);
    if g.z <= 0.0 {
        textureStore(out_vis, p, vis);
        textureStore(out_gi, p, gi);
        textureStore(out_refl, p, refl);
        textureStore(out_var, p, vec4<f32>(0.0));
        return;
    }
    let n = pbr_oct_decode(g.xy);
    let full = rt_full_pixel(p);

    // Where this surface was last frame, in full-resolution pixels.
    var prev_full: vec2<f32>;
    if rt_flag(RT_MOTION) {
        prev_full = vec2<f32>(full) + 0.5 + textureLoad(motion, full, 0).xy * frame.p1.x;
    } else {
        let world = rt_world(full, textureLoad(g_depth, full, 0));
        let h = frame.prev_pixel_from_world * vec4<f32>(world, 1.0);
        prev_full = h.xy / max(h.w, 1e-6);
    }
    let pos = prev_full / f32(frame.counts.w) - 0.5;
    let base = vec2<i32>(floor(pos));
    let f = fract(pos);

    var h_vis = vec4<f32>(0.0);
    var h_gi = vec4<f32>(0.0);
    var h_refl = vec4<f32>(0.0);
    var h_var = vec4<f32>(0.0);
    var wsum = 0.0;
    if frame.extra.w == 0u {
        for (var i = 0; i < 4; i += 1) {
            let o = vec2<i32>(i & 1, i >> 1);
            let q = base + o;
            if any(q < vec2<i32>(0)) || any(q >= size) {
                continue;
            }
            let pg = textureLoad(prev_geo, q, 0);
            // Same surface: close in distance from the eye and facing the
            // same way.
            if pg.z <= 0.0 || abs(pg.z - g.z) > 0.08 * g.z || dot(pbr_oct_decode(pg.xy), n) < 0.85 {
                continue;
            }
            let w = mix(1.0 - f.x, f.x, f32(o.x)) * mix(1.0 - f.y, f.y, f32(o.y)) + 1e-4;
            h_vis += textureLoad(hist_vis, q, 0) * w;
            h_gi += textureLoad(hist_gi, q, 0) * w;
            h_refl += textureLoad(hist_refl, q, 0) * w;
            h_var += textureLoad(hist_var, q, 0) * w;
            wsum += w;
        }
    }

    var count = 0.0;
    if wsum > 1e-3 {
        h_vis /= wsum;
        h_gi /= wsum;
        h_refl /= wsum;
        h_var /= wsum;
        count = h_var.z;
    }
    count = min(count + 1.0, frame.p1.w);
    let a = 1.0 / count;

    // Shadows and occlusion follow moving casters, so they keep a shorter
    // history than bounce light.
    let a_vis = max(a, 1.0 / 12.0);
    let o_vis = mix(h_vis, vis, a_vis);
    let o_gi = mix(h_gi, gi, a);

    // Reflections move differently from the surface that shows them, so a
    // mirror keeps little history and a rough surface keeps more.
    var o_refl = refl;
    if refl.a >= 0.0 && h_refl.a >= 0.0 && count > 1.0 {
        let rough = clamp(g.w / max(frame.p0.z, 1e-3), 0.0, 1.0);
        o_refl = mix(h_refl, refl, max(a, mix(0.3, 0.08, rough)));
    }

    let l = rt_luma(gi.rgb);
    let a_m = max(a, 0.05);
    let m1 = mix(h_var.x, l, a_m);
    let m2 = mix(h_var.y, l * l, a_m);
    var variance = max(m2 - m1 * m1, 0.0);
    // Too little history to trust the estimate: assume it is noisy.
    if count < 4.0 {
        // How bright the light is here comes from the samples around it on
        // the same surface: a first sample that found none said there was no
        // noise either, and the filter kept it as a black dot.
        var sum = l;
        var w = 1.0;
        for (var i = 0; i < 9; i += 1) {
            let o = vec2<i32>(i % 3 - 1, i / 3 - 1) * 2;
            let q = p + o;
            if i == 4 || any(q < vec2<i32>(0)) || any(q >= size) {
                continue;
            }
            let qg = textureLoad(geo, q, 0);
            if qg.z <= 0.0 || abs(qg.z - g.z) > 0.08 * g.z || dot(pbr_oct_decode(qg.xy), n) < 0.85 {
                continue;
            }
            sum += rt_luma(textureLoad(raw_gi, q, 0).rgb);
            w += 1.0;
        }
        let around = max(m1, sum / w);
        variance = max(variance, around * around * 4.0 / count + 1e-3);
    }

    textureStore(out_vis, p, o_vis);
    textureStore(out_gi, p, o_gi);
    textureStore(out_refl, p, o_refl);
    textureStore(out_var, p, vec4<f32>(m1, m2, count, variance));
}
