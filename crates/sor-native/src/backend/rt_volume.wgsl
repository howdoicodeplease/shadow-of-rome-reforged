// Sun visibility along view rays, for volumetric fog / light shafts
// (`GameRt::volume_shadow`). One invocation per output texel: `steps`
// jittered points between the eye and the prepass depth (or the max ray
// distance where nothing was drawn), one shadow ray each toward the key
// light against every instance (levels and characters). Writes the lit
// fraction, 0..1.
//
// Prepended: `enable wgpu_ray_query;`, pbr.wgsl, rt_common.wgsl,
// rt_trace.wgsl (for `trace` and the scene bindings in group 1).

@group(0) @binding(20) var v_depth: texture_depth_2d;
@group(0) @binding(21) var v_out: texture_storage_2d<r32float, write>;

fn v_hash(p: vec2<u32>, f: u32) -> f32 {
    var h = p.x * 1973u + p.y * 9277u + f * 26699u;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h = h ^ (h >> 15u);
    return f32(h & 0xffffffu) / 16777216.0;
}

@compute @workgroup_size(8, 8)
fn volume(@builtin(global_invocation_id) id: vec3<u32>) {
    let od = textureDimensions(v_out);
    if id.x >= od.x || id.y >= od.y {
        return;
    }
    let full = frame.size.xy;
    let fp = (vec2<f32>(id.xy) + 0.5) * full / vec2<f32>(od);
    let pix = clamp(vec2<i32>(fp), vec2<i32>(0), vec2<i32>(full) - 1);
    let d = textureLoad(v_depth, pix, 0);
    let eye = frame.camera.xyz;
    let max_dist = frame.p0.y;
    var end: vec3<f32>;
    var len: f32;
    if d == frame.camera.w {
        // Nothing drawn: any depth gives a point on the pixel's view ray.
        let h = frame.world_from_pixel * vec4<f32>(fp, 0.5, 1.0);
        let dir = normalize(h.xyz / h.w - eye);
        end = eye + dir * max_dist;
        len = max_dist;
    } else {
        end = rt_world(pix, d);
        len = min(distance(end, eye), max_dist);
    }
    let dir = normalize(end - eye);
    let sun = normalize(frame.lights[0].pos_dir.xyz);
    let steps = max(frame.counts.w, 1u);
    let j = v_hash(id.xy, frame.counts.x);
    var lit = 0.0;
    for (var i = 0u; i < steps; i++) {
        let t = (f32(i) + j) / f32(steps) * len;
        let p = eye + dir * t;
        let o = p + sun * ray_bias(p);
        if trace(o, sun, max_dist, 0xffu, true).kind == RAY_QUERY_INTERSECTION_NONE {
            lit += 1.0;
        }
    }
    textureStore(v_out, vec2<i32>(id.xy), vec4<f32>(lit / f32(steps), 0.0, 0.0, 1.0));
}
