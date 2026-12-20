// Native directional glow (SCREFC 7), light scattering (12), light glare
// (13) and lens flare (14): see post_glow.rs. Work buffers hold GS units
// (0..255 per channel, alpha 0x80 = 1.0); the frame holds rgb/255 and
// alpha/128 (see gs.wgsl).

struct G {
    // x, y: output size (pixels); z, w: source size (pixels)
    size: vec4<f32>,
    // st rectangle: s0, t0, s1, t1 (normalised source coordinates)
    st: vec4<f32>,
    // colour (GS units, rgb and alpha)
    color: vec4<f32>,
    // x: FIX / level (0..255), y, z: uv scale to the frame's 512x224 corner (or back)
    k: vec4<f32>,
    // tables: [0..64) brightness CLUT alpha, [64..128) object-id CLUT alpha
    // (4 entries per vector)
    tab: array<vec4<u32>, 128>,
};

@group(0) @binding(0) var<uniform> g: G;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
@group(0) @binding(3) var aux: texture_2d<f32>;

fn table(i: u32) -> f32 {
    let v = g.tab[i >> 2u];
    let k = i & 3u;
    return f32(select(select(select(v.w, v.z, k == 2u), v.y, k == 1u), v.x, k == 0u));
}

// Frame texel to GS units.
fn gs_units(c: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0, clamp(c.a * 128.0, 0.0, 255.0));
}

// 1. Half-size reduction of the frame (bilinear at the corner of each 2x2
// block), then the brightness table on green and the object-id table on
// the frame's alpha: rgb * a / 128 twice, alpha = the object table's.
@fragment
fn fs_glow_reduce(i: FsOut) -> @location(0) vec4<f32> {
    // Sampled at the pixel's corner like the GS: the 2x2 block at
    // (2x-1, 2y-1), clamped at the frame's edge.
    let corner = floor(i.pos.xy) / g.size.xy;
    var c = floor(gs_units(textureSampleLevel(src, smp, corner * g.k.yz, 0.0)) + 0.5);
    if HD {
        // The whole 2x2 GS block this texel stands for, at render size.
        let lo = (floor(i.pos.xy) - 0.5) / g.size.xy * g.k.yz;
        let hi = (floor(i.pos.xy) + 0.5) / g.size.xy * g.k.yz;
        c = gs_units(hd_area(src, smp, lo, hi));
    }
    let lum = table(u32(c.g));
    var rgb = min(floor(c.rgb * lum / 128.0), vec3<f32>(255.0));
    // The object id: the frame alpha of the top-left pixel of the block.
    let fs = vec2<f32>(textureDimensions(src));
    let p = vec2<i32>(floor(floor(i.pos.xy) * 2.0 * fs / g.size.zw));
    let fa = u32(clamp(round(textureLoad(src, p, 0).a * 128.0), 0.0, 255.0));
    let oa = table(64u * 4u + fa);
    rgb = min(floor(rgb * oa / 128.0), vec3<f32>(255.0));
    return vec4<f32>(rgb, oa);
}

// 2. Half-size box reduction (bilinear at block corners), all channels.
@fragment
fn fs_glow_half(i: FsOut) -> @location(0) vec4<f32> {
    return floor(textureSampleLevel(src, smp, i.uv, 0.0) + 0.5);
}

// 3. One streak step: the previous step's picture sampled over the st
// rectangle, modulated by the colour, blended over the base (`aux`) by its
// alpha; alpha is the source's.
@fragment
fn fs_glow_feedback(i: FsOut) -> @location(0) vec4<f32> {
    // The GS interpolates ST at each pixel's top-left corner, not its
    // centre: every step shifts by half a texel (the odd steps' +1 texel
    // offset makes up for two of them), which also blurs the streak.
    let c = floor(i.pos.xy) / g.size.xy;
    let uv = vec2<f32>(mix(g.st.x, g.st.z, c.x), mix(g.st.y, g.st.w, c.y));
    // The previous step is read as CT24: texture alpha is always 0x80 (TEXA TA0).
    let t = vec4<f32>(floor(textureSampleLevel(src, smp, uv, 0.0).rgb + 0.5), 128.0);
    let cs = floor(t * g.color / 128.0);
    let base = textureLoad(aux, vec2<i32>(floor(i.pos.xy)), 0);
    let rgb = clamp(floor((min(cs.rgb, vec3<f32>(255.0)) - base.rgb) * min(cs.a, 255.0) / 128.0) + base.rgb, vec3<f32>(0.0), vec3<f32>(255.0));
    return vec4<f32>(rgb, min(cs.a, 255.0));
}

// 4. Adds the glow over the frame: frame.rgb + glow.rgb * level / 128.
// `aux` is a copy of the frame; alpha stays.
@fragment
fn fs_glow_add(i: FsOut) -> @location(0) vec4<f32> {
    let f = textureLoad(aux, vec2<i32>(floor(i.pos.xy)), 0);
    let corner = floor(i.pos.xy) / g.size.xy;
    // st.xy: a texel offset (bloom glare reads from (1, 1)); work buffers
    // may hold sums past 255 (see fs_bloom_star), the GS would have clamped.
    if HD {
        // Smooth, unstepped (the same glow, no 8-bit bands or blocks).
        let uv = (i.pos.xy / g.size.xy) * g.k.yz + g.st.xy;
        let c = min(max(hd_bicubic(src, smp, uv), vec4<f32>(0.0)), vec4<f32>(255.0));
        let fr = clamp(f.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0;
        let rgb = min(fr + c.rgb * g.k.x / 128.0, vec3<f32>(255.0));
        return vec4<f32>(rgb / 255.0, f.a);
    }
    let c = min(floor(textureSampleLevel(src, smp, corner * g.k.yz + g.st.xy, 0.0) + 0.5), vec4<f32>(255.0));
    let fr = round(clamp(f.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0);
    let rgb = min(fr + floor(c.rgb * g.k.x / 128.0), vec3<f32>(255.0));
    return vec4<f32>(rgb / 255.0, f.a);
}

// Bloom glare (SCREFC 9, `screfc_bloom_glare` 0x2df810): the halving
// `reduction` (0x2d76b0) does when `detail` is 0, sampled at each pixel's
// corner like the frame reduction (the 2x2 block at (2x-1, 2y-1)).
@fragment
fn fs_bloom_half(i: FsOut) -> @location(0) vec4<f32> {
    let corner = floor(i.pos.xy) / g.size.xy;
    return floor(textureSampleLevel(src, smp, corner, 0.0) + 0.5);
}

// Bloom glare: one `feedback` step, the GS's four sprites in one pass. Each
// sprite is the source moved by (-+st.x, -+st.y) pixels (UV 0.5 .. size +
// 9/16 texels, st.zw = its scale), modulated by the colour; the first one
// replaces, the other three add (ALPHA Cs * 128 / 128 + Cd), clamped to 255
// after each. Pixels a sprite doesn't cover keep what was there: `aux` is
// what the GS buffer held (the step two before).
@fragment
fn fs_bloom_star(i: FsOut) -> @location(0) vec4<f32> {
    let p = floor(i.pos.xy);
    var acc = textureLoad(aux, vec2<i32>(p), 0);
    acc = vec4<f32>(min(acc.rgb, vec3<f32>(255.0)), acc.a);
    for (var k = 0u; k < 4u; k = k + 1u) {
        let o = vec2<f32>(select(-g.st.x, g.st.x, (k & 1u) == 1u), select(-g.st.y, g.st.y, k >= 2u));
        if (any(p < o) || any(p >= g.size.xy + o)) {
            continue;
        }
        let uv = (vec2<f32>(0.5) + (p - o) * g.st.zw) / g.size.zw;
        let t = min(floor(textureSampleLevel(src, smp, uv, 0.0) + 0.5), vec4<f32>(255.0));
        let cs = min(floor(t * g.color / 128.0), vec4<f32>(255.0));
        if (k == 0u) {
            acc = cs;
        } else {
            acc = vec4<f32>(min(acc.rgb + cs.rgb, vec3<f32>(255.0)), cs.a);
        }
    }
    return acc;
}
