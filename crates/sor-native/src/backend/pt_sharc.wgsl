// Path tracing radiance cache: once per frame, folds each slot's sums from
// the frame (`sharc_update` in pt_light.wgsl) into its radiance, and frees
// slots no ray has reached for a while.
//
// acc per slot: r, g, b (fixed point, x SHARC_FIXED), count, age (frames
// since its last sample).

struct SharcParams {
    // x: slots, y: most samples a slot keeps (its history), z: frames a
    // slot lives unused, w: 1 = clear everything.
    p: vec4<u32>,
}

@group(0) @binding(0) var<uniform> sp: SharcParams;
@group(0) @binding(1) var<storage, read_write> keys: array<u32>;
@group(0) @binding(2) var<storage, read_write> acc: array<u32>;
@group(0) @binding(3) var<storage, read_write> rad: array<vec4<f32>>;

@compute @workgroup_size(64)
fn sharc_resolve(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= sp.p.x {
        return;
    }
    let b = i * 5u;
    if sp.p.w != 0u {
        keys[i] = 0u;
        acc[b] = 0u;
        acc[b + 1u] = 0u;
        acc[b + 2u] = 0u;
        acc[b + 3u] = 0u;
        acc[b + 4u] = 0u;
        rad[i] = vec4<f32>(0.0);
        return;
    }
    if keys[i] == 0u {
        return;
    }
    let n = min(acc[b + 3u], 256u);
    if n == 0u {
        let age = acc[b + 4u] + 1u;
        if age > sp.p.z {
            keys[i] = 0u;
            acc[b + 4u] = 0u;
            rad[i] = vec4<f32>(0.0);
        } else {
            acc[b + 4u] = age;
        }
        return;
    }
    let mean = vec3<f32>(f32(acc[b]), f32(acc[b + 1u]), f32(acc[b + 2u])) / (1024.0 * f32(n));
    let old = rad[i];
    let total = min(old.w + f32(n), f32(sp.p.y));
    // At most 1: a busy cell takes in more samples in one frame than the
    // history holds, and a bigger share would overshoot past their mean
    // (and, from twice the history on, swing further out every frame).
    let k = min(f32(n) / max(total, 1.0), 1.0);
    rad[i] = vec4<f32>(mix(old.rgb, mean, k), total);
    acc[b] = 0u;
    acc[b + 1u] = 0u;
    acc[b + 2u] = 0u;
    acc[b + 3u] = 0u;
    acc[b + 4u] = 0u;
}
