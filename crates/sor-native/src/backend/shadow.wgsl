// Planar shadows (backend/shadow.rs): receivers from the target's alpha
// tags, then the multiply of the target's colour where a group both casts
// and receives.

struct Params {
    // x: colour scale where shadowed, (128 - darkness) / 128; yz: one GS
    // pixel in target pixels; w: bits (PC options, `items::shadow_edge_mode`):
    // 1 sharp edges, 2 merge with baked shade, 4..252 the soft edge's
    // radius in quarter GS pixels (bits 2-7), 256..3840 the groups whose
    // casters fall on everything (bits 8-11).
    scale: vec4<f32>,
};

fn flags() -> u32 {
    return u32(max(P.scale.w, 0.0) + 0.5);
}

fn merge_on() -> bool {
    return (flags() & 2u) != 0u;
}

fn soft_radius() -> f32 {
    return f32((flags() >> 2u) & 63u) * 0.25 * P.scale.y;
}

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
// Merge (w >= 2): the vertex light the stage put in the alpha's fraction
// (stage.wgsl), 0..1 with 0.5 neutral; 0.5 where there is none.
fn tag_light(t: f32) -> f32 {
    let tag = round(t);
    if (tag >= 248.0 && tag <= 251.0) {
        return (round((t - tag + 0.375) * 8.0) + 0.5) / 7.0;
    }
    let f = t - 128.0;
    if (f > 0.06 && f < 0.45) {
        return (round(f * 8.0) - 0.5) / 3.0;
    }
    return 0.5;
}

@fragment
fn fs_recv(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let t = textureLoad(a, vec2<i32>(p.xy), 0).a * 128.0;
    let tag = round(t);
    let hit = vec4(tag) == vec4(248.0, 249.0, 250.0, 251.0);
    if (!merge_on()) {
        return vec4<f32>(hit);
    }
    // Merge: receiving groups 0.3..1.0, the others 0..0.24, both carrying
    // the light (an everywhere caster overwrites its group with 1).
    let light = tag_light(t);
    return select(vec4(0.24 * light), vec4(0.3 + 0.7 * light), hit);
}

// Soft edges (a PC option): the casters' coverage averaged over a disc of
// `SOFT_TAPS` taps (a golden-angle spiral, Gaussian weights) with the
// radius in GS pixels, so the edge is as wide on screen at any resolution.
// A pixel whose outer ring of taps and own value all agree is inside or
// outside every shadow and skips the rest.
const SOFT_TAPS: i32 = 48;
const GOLDEN: f32 = 2.39996323;

fn soft_offset(k: i32, radius: f32) -> vec2<f32> {
    let t = (f32(k) + 0.5) / f32(SOFT_TAPS);
    let ang = f32(k) * GOLDEN;
    return sqrt(t) * radius * vec2(cos(ang), sin(ang));
}

fn cast_at(p: vec2<f32>) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(a));
    let q = clamp(vec2<i32>(floor(p)), vec2(0), size - 1);
    return select(vec4(0.0), vec4(1.0), textureLoad(a, q, 0) > vec4(0.5));
}

// Per group, the share of the disc around `p` the casters cover.
fn soft_cover(p: vec2<f32>, radius: f32) -> vec4<f32> {
    let here = cast_at(p);
    var lo = here;
    var hi = here;
    for (var k = SOFT_TAPS - 12; k < SOFT_TAPS; k++) {
        let v = cast_at(p + soft_offset(k, radius));
        lo = min(lo, v);
        hi = max(hi, v);
    }
    if (all(hi - lo < vec4(0.5))) {
        return here;
    }
    var sum = vec4(0.0);
    var wsum = 0.0;
    for (var k = 0; k < SOFT_TAPS; k++) {
        let w = exp(-2.5 * (f32(k) + 0.5) / f32(SOFT_TAPS));
        sum += cast_at(p + soft_offset(k, radius)) * w;
        wsum += w;
    }
    return sum / wsum;
}

// `a`: casters, `b`: receivers. The colour factor per pixel.
@fragment
fn fs_factor(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let rv = textureLoad(b, vec2<i32>(p.xy), 0);
    let radius = soft_radius();
    if (radius > 0.0) {
        // Groups that fall on everything receive everywhere (their
        // receivers mask is only their own hard shape); the others on
        // their tagged ground.
        let ev = (vec4(flags() >> 8u) >> vec4(0u, 1u, 2u, 3u)) & vec4(1u);
        let recv = (rv > vec4(0.25)) | (ev == vec4(1u));
        let cover = soft_cover(p.xy, radius) * select(vec4(0.0), vec4(1.0), recv);
        let s = max(max(cover.x, cover.y), max(cover.z, cover.w));
        if (s <= 0.0) {
            return vec4(1.0);
        }
        var full = P.scale.x;
        if (merge_on()) {
            var light = 0.5;
            for (var k = 3; k >= 0; k--) {
                let v = rv[k];
                if (v < 0.99) {
                    light = select(v / 0.24, (v - 0.3) / 0.7, v >= 0.27);
                }
            }
            full = clamp(0.5 * P.scale.x / max(light, 1e-3), P.scale.x, mix(1.0, P.scale.x, 0.5));
        }
        return vec4(mix(1.0, full, s));
    }
    let c = textureLoad(a, vec2<i32>(p.xy), 0) > vec4(0.5);
    let r = rv > vec4(0.25);
    if (!merge_on() || !any(c & r)) {
        return vec4(select(1.0, P.scale.x, any(c & r)));
    }
    // Merge: darken only down to scale x the neutral light (0.5), so ground
    // the level already shades is not darkened twice. Half of the shadow
    // always stays (soft contact shade), so a character standing in shade
    // still has one.
    var light = 0.5;
    for (var k = 3; k >= 0; k--) {
        let v = rv[k];
        if (v < 0.99) {
            light = select(v / 0.24, (v - 0.3) / 0.7, v >= 0.27);
        }
    }
    return vec4(clamp(0.5 * P.scale.x / max(light, 1e-3), P.scale.x, mix(1.0, P.scale.x, 0.5)));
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
//
// Sharp edges (w = 1, a PC option): the same four taps half a target pixel
// around the pixel itself, a tent one target pixel wide: the edge is as
// crisp as the output resolution allows, still without stair steps.
fn fs_multiply(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(factor));
    // Soft edges are already in the factor: filtered like sharp ones.
    let sharp = (flags() & 1u) != 0u || soft_radius() > 0.0;
    let g = P.scale.yz;
    let c = select(p.xy + 0.5 * g, p.xy, sharp);
    let q = select(0.25 * g, vec2(0.5), sharp);
    let f = textureSampleLevel(factor, smp, (c + vec2(-q.x, -q.y)) / size, 0.0).r
        + textureSampleLevel(factor, smp, (c + vec2(q.x, -q.y)) / size, 0.0).r
        + textureSampleLevel(factor, smp, (c + vec2(-q.x, q.y)) / size, 0.0).r
        + textureSampleLevel(factor, smp, (c + vec2(q.x, q.y)) / size, 0.0).r;
    return vec4(0.0, 0.0, 0.0, 0.25 * f);
}
