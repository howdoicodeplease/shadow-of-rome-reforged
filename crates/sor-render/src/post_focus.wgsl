// Native focus (SCREFC 4), star glare (8), bloom glow (15) and after
// image (22): see post_focus.rs. Work
// buffers hold GS units (0..255 per channel and alpha); the frame holds
// rgb/255 and alpha/128 (see gs.wgsl).

struct U {
    // x, y: output size (pixels); z, w: source size (GS pixels)
    size: vec4<f32>,
    // per pass (see each entry)
    k: vec4<f32>,
    m: vec4<f32>,
    // colour (GS units)
    color: vec4<f32>,
    // region (GS pixels, inclusive): left, top, right, bottom
    sc: vec4<f32>,
    // two 256-entry tables (4 per vector): [0..64) and [64..128)
    tab: array<vec4<u32>, 128>,
    // focus scope fan: vertex xy (half-size GS pixels), centre first
    vtx: array<vec4<f32>, 130>,
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
@group(0) @binding(3) var aux: texture_2d<f32>;
@group(0) @binding(4) var depth: texture_depth_2d;

fn table(i: u32) -> f32 {
    let v = u.tab[i >> 2u];
    let k = i & 3u;
    return f32(select(select(select(v.w, v.z, k == 2u), v.y, k == 1u), v.x, k == 0u));
}

// Frame texel to GS units.
fn gs_units(c: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0, clamp(c.a * 128.0, 0.0, 255.0));
}

fn to8(c: vec3<f32>) -> vec3<f32> {
    return round(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0);
}

// Bilinear sample at GS texture coordinates `uv` (GS texels of the
// source, which is `size.zw` big), rounded to GS units. The GS samples a
// sprite at each pixel's top-left corner: callers pass corner UVs.
fn bilinear(uv: vec2<f32>) -> vec4<f32> {
    let t = textureSampleLevel(src, smp, uv / u.size.zw, 0.0);
    if u.m.x != 0.0 {
        return floor(gs_units(t) + 0.5);
    }
    return floor(t + 0.5);
}

// A copy from `src`, UV = corner * k.xy + k.zw (GS texels): the reduction
// (k.xy = 2, from the frame when m.x = 1) and the focus blur steps
// (k.xy = 1, offset 0 or 1).
@fragment
fn fs_copy(i: FsOut) -> @location(0) vec4<f32> {
    return bilinear(floor(i.pos.xy) * u.k.xy + u.k.zw);
}

// Depth level of a GS pixel as the helpers leave it (`zbuffer24_to_cache`
// when m.y = 1: 255 - z bits 8..15, 0 where z > 0xffff; else z bits 8..15).
fn depth_level(g: vec2<i32>) -> u32 {
    let dd = vec2<f32>(textureDimensions(depth));
    let dp = vec2<i32>((vec2<f32>(g) + 0.5) * dd / u.m.zw);
    let z = u32(round(textureLoad(depth, dp, 0) * u.k.x));
    if u.m.y != 0.0 {
        if z > 0xffffu {
            return 0u;
        }
        return 255u - ((z >> 8u) & 255u);
    }
    return (z >> 8u) & 255u;
}

fn region(g: vec2<i32>) -> vec2<i32> {
    return clamp(g, vec2<i32>(u.sc.xy), vec2<i32>(u.sc.zw));
}

// Focus: the half-size picture (`aux`) gets as alpha the depth table of
// the 2x2 frame block at its corner (bilinear after the CLUT, as the GS
// filters looked-up colours).
@fragment
fn fs_focus_alpha(i: FsOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(i.pos.xy));
    let c = textureLoad(aux, p, 0);
    let g = p * 2;
    let a = table(depth_level(region(g + vec2<i32>(-1, -1))))
        + table(depth_level(region(g + vec2<i32>(0, -1))))
        + table(depth_level(region(g + vec2<i32>(-1, 0))))
        + table(depth_level(region(g)));
    return vec4<f32>(c.rgb, floor(a / 4.0));
}

fn cross2(a: vec2<f32>, b: vec2<f32>) -> f32 {
    return a.x * b.y - a.y * b.x;
}

// Focus scope: inside the fan, alpha = ((a - 128) & 255) * v >> 7 with v
// 0x80 at the centre falling to 0 at the rim; then everywhere alpha =
// 127 - a below 128, else 128 (k.x = rim points).
@fragment
fn fs_focus_scope(i: FsOut) -> @location(0) vec4<f32> {
    let p = floor(i.pos.xy);
    let c = textureLoad(aux, vec2<i32>(p), 0);
    var a = u32(c.a);
    let n = u32(u.k.x);
    let o = u.vtx[0].xy;
    var inside = false;
    var v = 0.0;
    for (var k = 1u; k + 1u < n; k = k + 1u) {
        if inside {
            break;
        }
        let b = u.vtx[k].xy;
        let d = u.vtx[k + 1u].xy;
        let area = cross2(b - o, d - o);
        if abs(area) < 1e-6 {
            continue;
        }
        // Barycentric weights at the pixel's corner.
        let wo = cross2(b - p, d - p) / area;
        let wb = cross2(d - p, o - p) / area;
        let wd = 1.0 - wo - wb;
        if wo >= 0.0 && wb >= 0.0 && wd >= 0.0 {
            inside = true;
            v = floor(128.0 * wo);
        }
    }
    if inside {
        a = (((a - 128u) & 255u) * u32(v)) >> 7u;
    }
    var o2 = 128u;
    if a < 128u {
        o2 = 127u - a;
    }
    return vec4<f32>(c.rgb, f32(o2));
}

// Focus final: the half-size result stretched over the frame (UV 0.75 +
// 0.5 per pixel), modulated by the colour, blended by its alpha.
// k.xy: GS pixels per target pixel.
@fragment
fn fs_focus_final(i: FsOut) -> @location(0) vec4<f32> {
    let f = textureLoad(aux, vec2<i32>(floor(i.pos.xy)), 0);
    let g = floor(i.pos.xy) * u.k.xy;
    if HD {
        let gc = (i.pos.xy - 0.5) * u.k.xy;
        let t = hd_bicubic(src, smp, (vec2<f32>(0.75, 0.75) + gc * 0.5) / u.size.zw);
        let cs = clamp(t * u.color / 128.0, vec4<f32>(0.0), vec4<f32>(255.0));
        let cd = clamp(f.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0;
        let rgb = clamp((cs.rgb - cd) * cs.a / 128.0 + cd, vec3<f32>(0.0), vec3<f32>(255.0));
        return vec4<f32>(rgb / 255.0, f.a);
    }
    let t = bilinear(vec2<f32>(0.75, 0.75) + g * 0.5);
    let cs = min(floor(t * u.color / 128.0), vec4<f32>(255.0));
    let cd = to8(f.rgb);
    let rgb = clamp(floor((cs.rgb - cd) * cs.a / 128.0) + cd, vec3<f32>(0.0), vec3<f32>(255.0));
    return vec4<f32>(rgb / 255.0, f.a);
}

// Bloom glow 1: half-size reduction of the frame (corner of each 2x2
// block), then the level table on green and the object table on the frame
// alpha of the block's top-left pixel (rgb * a / 128 twice).
@fragment
fn fs_bloom_reduce(i: FsOut) -> @location(0) vec4<f32> {
    let p = floor(i.pos.xy);
    var c = bilinear(p * 2.0);
    if HD && u.m.x != 0.0 {
        // The whole 2x2 GS block, at render size.
        c = gs_units(hd_area(src, smp, (p * 2.0 - 1.0) / u.size.zw, (p * 2.0 + 1.0) / u.size.zw));
    }
    let lum = table(u32(c.g));
    var rgb = min(floor(c.rgb * lum / 128.0), vec3<f32>(255.0));
    let fs = vec2<f32>(textureDimensions(src));
    let q = vec2<i32>(floor(p * 2.0 * fs / u.size.zw));
    let fa = u32(clamp(round(textureLoad(src, q, 0).a * 128.0), 0.0, 255.0));
    let oa = table(256u + fa);
    rgb = min(floor(rgb * oa / 128.0), vec3<f32>(255.0));
    return vec4<f32>(rgb, oa);
}

// One tap of a bloom step: the source shifted by `off` (GS pixels), UV
// 0.5 .. size + 0.5625 across, modulated by the colour; false where the
// shifted sprite doesn't cover the pixel.
fn tap(p: vec2<f32>, off: vec2<f32>, out_c: ptr<function, vec4<f32>>) -> bool {
    let wh = u.size.xy;
    let lo = ceil(off);
    let hi = ceil(wh + off);
    if p.x < lo.x || p.y < lo.y || p.x >= hi.x || p.y >= hi.y {
        return false;
    }
    let uv = vec2<f32>(0.5) + (p - off) * (wh + vec2<f32>(0.0625)) / wh;
    let t = bilinear(uv);
    *out_c = min(floor(t * u.color / 128.0), vec4<f32>(255.0));
    return true;
}

// Bloom glow 2: one feedback step (k.xy = the shift, k.zw unused): four
// shifted taps averaged in (FIX 128, 64, 42, 32) over what the buffer
// held (`aux`), alpha the last drawn tap's.
@fragment
fn fs_bloom_step(i: FsOut) -> @location(0) vec4<f32> {
    let p = floor(i.pos.xy);
    var v = textureLoad(aux, vec2<i32>(p), 0);
    var c = vec4<f32>(0.0);
    let d = u.k.xy;
    if tap(p, vec2<f32>(-d.x, -d.y), &c) {
        v = c;
    }
    if tap(p, vec2<f32>(d.x, -d.y), &c) {
        v = vec4<f32>(clamp(floor((c.rgb - v.rgb) * 64.0 / 128.0) + v.rgb, vec3<f32>(0.0), vec3<f32>(255.0)), c.a);
    }
    if tap(p, vec2<f32>(-d.x, d.y), &c) {
        v = vec4<f32>(clamp(floor((c.rgb - v.rgb) * 42.0 / 128.0) + v.rgb, vec3<f32>(0.0), vec3<f32>(255.0)), c.a);
    }
    if tap(p, vec2<f32>(d.x, d.y), &c) {
        v = vec4<f32>(clamp(floor((c.rgb - v.rgb) * 32.0 / 128.0) + v.rgb, vec3<f32>(0.0), vec3<f32>(255.0)), c.a);
    }
    return v;
}

// Bloom glow 3 and star glare 3: added over the frame, times colour
// alpha / 128. UV = k.z + (x + k.w) * w / 512 (bloom: 1 + x * w / 512;
// star: (x + 1) * w / 512). k.xy: GS pixels per target pixel; m.zw: the
// glow buffer's size.
@fragment
fn fs_bloom_add(i: FsOut) -> @location(0) vec4<f32> {
    let f = textureLoad(aux, vec2<i32>(floor(i.pos.xy)), 0);
    let g = floor(i.pos.xy) * u.k.xy;
    if HD {
        let gc = (i.pos.xy - 0.5) * u.k.xy;
        let uv = (vec2<f32>(u.k.z) + (gc + vec2<f32>(u.k.w)) * u.m.zw / vec2<f32>(512.0, 224.0)) / u.size.zw;
        let t = max(hd_bicubic(src, smp, uv), vec4<f32>(0.0));
        let cd = clamp(f.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0;
        let rgb = min(cd + t.rgb * u.color.a / 128.0, vec3<f32>(255.0));
        return vec4<f32>(rgb / 255.0, f.a);
    }
    let t = bilinear(vec2<f32>(u.k.z) + (g + vec2<f32>(u.k.w)) * u.m.zw / vec2<f32>(512.0, 224.0));
    let rgb = min(to8(f.rgb) + floor(t.rgb * u.color.a / 128.0), vec3<f32>(255.0));
    return vec4<f32>(rgb / 255.0, f.a);
}

// Star glare 1: one streak step: the source (UV 0.5 .. size + 0.5625)
// modulated by the colour, plus the same shifted by k.xy GS pixels times
// FIX k.z / 128 where that sprite covers the pixel.
@fragment
fn fs_star_step(i: FsOut) -> @location(0) vec4<f32> {
    let p = floor(i.pos.xy);
    let wh = u.size.xy;
    let base = bilinear(vec2<f32>(0.5) + p * (wh + vec2<f32>(0.0625)) / wh);
    var v = min(floor(base * u.color / 128.0), vec4<f32>(255.0));
    var c = vec4<f32>(0.0);
    if tap(p, u.k.xy, &c) {
        v = vec4<f32>(min(v.rgb + floor(c.rgb * u.k.z / 128.0), vec3<f32>(255.0)), c.a);
    }
    return v;
}

// Star glare 2: a direction's streak added into the sum (`aux`), texel
// for texel.
@fragment
fn fs_star_sum(i: FsOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(i.pos.xy));
    let s = textureLoad(src, p, 0);
    let a = textureLoad(aux, p, 0);
    return vec4<f32>(min(a.rgb + s.rgb, vec3<f32>(255.0)), s.a);
}


// After image 2: `aux` (the reduction) scaled by the alpha table (0) at
// its green, the object-id table (1) at the frame's alpha (`src`, the
// block's top-left pixel, rows clamped to sc.y..sc.w), then by the colour
// (c_rate, modulate). Alpha: the object-id table's.
@fragment
fn fs_after_mask(i: FsOut) -> @location(0) vec4<f32> {
    let p = floor(i.pos.xy);
    let c = textureLoad(aux, vec2<i32>(p), 0);
    var rgb = min(floor(c.rgb * table(u32(c.g)) / 128.0), vec3<f32>(255.0));
    let fs = vec2<f32>(textureDimensions(src));
    let gy = clamp(p.y * 2.0, u.sc.y, u.sc.w);
    let q = vec2<i32>(floor(vec2<f32>(p.x * 2.0, gy) * fs / u.size.zw));
    let fa = u32(clamp(round(textureLoad(src, q, 0).a * 128.0), 0.0, 255.0));
    let oa = table(256u + fa);
    rgb = min(floor(rgb * oa / 128.0), vec3<f32>(255.0));
    rgb = min(floor(rgb * u.color.rgb / 128.0), vec3<f32>(255.0));
    return vec4<f32>(rgb, oa);
}

// After image 3: last frame's result (`src`) added into `aux` per channel
// times the colour (p_rate bytes) / 128 when k.x = 1; k.y = 1 replaces.
@fragment
fn fs_after_trail(i: FsOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(i.pos.xy));
    let c = textureLoad(aux, p, 0);
    if u.k.x == 0.0 {
        return c;
    }
    let h = textureLoad(src, p, 0).rgb;
    if u.k.y != 0.0 {
        return vec4<f32>(h, c.a);
    }
    return vec4<f32>(min(c.rgb + floor(h * u.color.rgb / 128.0), vec3<f32>(255.0)), c.a);
}
