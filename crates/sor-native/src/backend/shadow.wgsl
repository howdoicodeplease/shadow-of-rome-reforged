// Planar shadows (backend/shadow.rs): receivers from the target's alpha
// tags, then the multiply of the target's colour where a group both casts
// and receives.

struct Params {
    // x: colour scale where shadowed, (128 - darkness) / 128; yz: one GS
    // pixel in target pixels; w unused.
    scale: vec4<f32>,
};

@group(0) @binding(0) var a: texture_2d<f32>;
@group(0) @binding(1) var b: texture_2d<f32>;
@group(0) @binding(2) var<uniform> P: Params;

@vertex
fn vs_full(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4(uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0);
}

// `a`: the target. Its alpha is the tag / 128 (sor-render's convention);
// tags 0xf8..0xfb mark the ground that receives groups 0..3.
@fragment
fn fs_recv(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let tag = round(textureLoad(a, vec2<i32>(p.xy), 0).a * 128.0);
    return vec4<f32>(vec4(tag) == vec4(248.0, 249.0, 250.0, 251.0));
}

// `a`: casters, `b`: receivers. The colour factor per pixel.
@fragment
fn fs_factor(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let c = textureLoad(a, vec2<i32>(p.xy), 0) > vec4(0.5);
    let r = textureLoad(b, vec2<i32>(p.xy), 0) > vec4(0.5);
    return vec4(select(1.0, P.scale.x, any(c & r)));
}

@group(0) @binding(3) var factor: texture_2d<f32>;
@group(0) @binding(4) var smp: sampler;

// The PS2 reads its factor back with bilinear filtering at whole texel
// coordinates, one texel to the right and below: each frame pixel gets the
// mean of a 2x2 block of the shadow mask, which softens the edges. Here
// that is a box of one GS pixel, half a GS pixel down and right, taken
// with four bilinear taps (exact at 1x). Output alpha is the factor (the
// pipeline blends dst * src alpha, keeping dst alpha).
@fragment
fn fs_multiply(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(factor));
    let g = P.scale.yz;
    let c = p.xy + 0.5 * g;
    let q = 0.25 * g;
    let f = textureSampleLevel(factor, smp, (c + vec2(-q.x, -q.y)) / size, 0.0).r
        + textureSampleLevel(factor, smp, (c + vec2(q.x, -q.y)) / size, 0.0).r
        + textureSampleLevel(factor, smp, (c + vec2(-q.x, q.y)) / size, 0.0).r
        + textureSampleLevel(factor, smp, (c + vec2(q.x, q.y)) / size, 0.0).r;
    return vec4(0.0, 0.0, 0.0, 0.25 * f);
}
