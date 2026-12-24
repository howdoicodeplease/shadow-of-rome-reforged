//! Native edge detect 2, depth of field 3, anti-flicker 6 and edge
//! antialias 10 (see `native_post`).
//!
//! The game builds each of these from full-screen GS sprites that read the
//! frame (or its alpha, or its depth) back with a texel's offset and blend
//! it over. Here each effect is what those sprites add up to, worked out
//! per pixel in one or two shader passes over the frame:
//!
//! - Edge detect (type 0): the frame's alpha is an object class; through a
//!   table (`extra`) it becomes a weight `d`. Where the weight's 2x2 mean
//!   differs from the weight itself by a whole step, the pixel is an edge;
//!   the frame is darkened by `color.a / 128` times the share of edge
//!   pixels among the four to its lower right.
//! - Depth of field: a copy of the frame `W`; then `power` times: where the
//!   scene is at least as far as the step's first depth, `W` moves
//!   `color.a / 128` of the way to the frame's 2x2 mean to the upper left;
//!   where it is at least as far as the second depth, the frame moves that
//!   far to `W`'s 2x2 mean to the lower right. Far things blur, a little
//!   more each step.
//! - Anti-flicker: the frame moves `color.a / 128` of the way to the
//!   picture shown last frame (the display buffer). With video mode 2 that
//!   buffer is 256 lines and is read squeezed back to 224. The menu calls
//!   the result "afterimage".
//! - Edge antialias (type 1): `W` is the frame's 2x2 mean to the lower
//!   right; the green step from the pixel to that mean, as a signed byte,
//!   picks a level from the effect's table (`extra`); the frame moves to
//!   `W`'s 2x2 mean to the upper left by that level (times `alpha / 128`).
//!   Mode 2 darkens by the level instead.
//!
//! Values are handled as the GS would hold them: 0..255 integers, the
//! game's floors where its texture function truncates, the frame's half
//! floats where a value was stored in between. Offsets are whole GS
//! pixels, so above PS2 resolution an offset is `scale` rendered pixels and
//! each rendered pixel reads the same spot inside its neighbours.

use std::borrow::Cow;

use gpu::util::DeviceExt;

use crate::native_post::PostCtx;
use crate::TARGET_FORMAT;

/// The effects drawn here, a bit per `SCREFC_ID_*`.
pub(crate) const IDS: u32 = (1 << 2) | (1 << 3) | (1 << 6) | (1 << 10);

/// `classSCREFC::mEnv` (`SCREFC_SYS_ENV`) and its scissor fields.
const ENV: u32 = 0x78b4;
const ENV_SCISSOR_T: u32 = ENV + 0xc;
const ENV_SCISSOR_B: u32 = ENV + 0x10;
const ENV_SCISSOR_R: u32 = ENV + 0x14;
const ENV_SCISSOR_L: u32 = ENV + 0x18;
/// The display buffer (TBP0 0x700) the anti-flicker pass reads.
const DISPLAY_FBP: u32 = 0x700 / 32;

const WGSL: &str = r#"
struct P {
    // x, y: rendered pixels per GS pixel of the frame; z, w: of texture b
    sc: vec4<f32>,
    // region the effect covers and clamps reads to, GS pixels [x0, x1) [y0, y1)
    reg: vec4<i32>,
    // per effect (see each entry); w: 2^depth bits
    k: vec4<f32>,
    // per effect
    z: vec4<u32>,
    // per effect
    e: vec4<f32>,
    // x: 1 for the HD versions (Screen effects: Modern): read and blend
    // in full precision per screen pixel, blurs as area averages; 0 for
    // the PS2 versions (8-bit steps, GS pixel grid)
    hd: vec4<f32>,
    // a 256-entry table
    tab: array<vec4<u32>, 64>,
};

@group(0) @binding(0) var<uniform> u: P;
@group(0) @binding(1) var ta: texture_2d<f32>;
@group(0) @binding(2) var tb: texture_2d<f32>;
@group(0) @binding(3) var td: texture_depth_2d;

struct FsOut {
    @builtin(position) pos: vec4<f32>,
};

@vertex
fn fullscreen_vs(@builtin(vertex_index) i: u32) -> FsOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: FsOut;
    o.pos = vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
    return o;
}

fn tab(i: u32) -> u32 {
    let j = min(i, 255u);
    return u.tab[j / 4u][j % 4u];
}

// A value as a half float target stores it.
fn h(v: f32) -> f32 {
    if (g_hd) {
        return v;
    }
    return unpack2x16float(pack2x16float(vec2<f32>(v, 0.0))).x;
}

fn h3(v: vec3<f32>) -> vec3<f32> {
    if (g_hd) {
        return v;
    }
    return vec3<f32>(unpack2x16float(pack2x16float(v.xy)), h(v.z));
}

// The GS pixel a rendered pixel belongs to, and where inside it the
// rendered pixel sits (0..1).
var<private> g_n: vec2<i32>;
var<private> g_sub: vec2<f32>;
var<private> g_pos: vec2<f32>;
var<private> g_hd: bool;

fn setup(pos: vec2<f32>) {
    let g = pos / u.sc.xy;
    g_n = vec2<i32>(floor(g));
    g_sub = fract(g);
    g_pos = pos;
    g_hd = u.hd.x > 0.5;
}

// An 8-bit step of the PS2 versions; the HD versions keep the value.
fn q8(v: f32) -> f32 {
    if (g_hd) {
        return v;
    }
    return floor(v);
}

fn q83(v: vec3<f32>) -> vec3<f32> {
    if (g_hd) {
        return v;
    }
    return floor(v);
}

// HD: the mean colour (0..255) of texture `t` over a box `size` GS pixels
// wide whose corner is `lo` GS pixels from this screen pixel (4x4 taps,
// each a bilinear-free load inside the region).
fn box_rgb(t: texture_2d<f32>, lo: vec2<f32>, size: vec2<f32>, s: vec2<f32>) -> vec3<f32> {
    let dims = vec2<i32>(textureDimensions(t));
    let rlo = vec2<f32>(u.reg.xy) * s;
    let rhi = vec2<f32>(u.reg.zw) * s - 1.0;
    var c = vec3<f32>(0.0);
    for (var ty = 0; ty < 4; ty++) {
        for (var tx = 0; tx < 4; tx++) {
            let o = lo + (vec2<f32>(f32(tx), f32(ty)) + 0.5) * 0.25 * size;
            let p = clamp(g_pos + o * s, rlo, rhi);
            let v = textureLoad(t, clamp(vec2<i32>(floor(p)), vec2<i32>(0), dims - 1), 0);
            c += clamp(v.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
        }
    }
    return c * (255.0 / 16.0);
}

fn creg(n: vec2<i32>) -> vec2<i32> {
    return clamp(n, u.reg.xy, u.reg.zw - 1);
}

// A frame buffer texel in GS units (GS texel `n`, clamped to the region, at
// this pixel's spot inside it): rgb 0..255, alpha 0..255 (0x80 = 1.0),
// with fractions a blend left behind dropped (as the GS path reads them).
fn fb(t: texture_2d<f32>, n: vec2<i32>, s: vec2<f32>) -> vec4<f32> {
    let dims = vec2<i32>(textureDimensions(t));
    let p = clamp(vec2<i32>(floor((vec2<f32>(creg(n)) + g_sub) * s)), vec2<i32>(0), dims - 1);
    let v = textureLoad(t, p, 0);
    let a = floor(clamp(v.a * 128.0, 0.0, 255.0) + 0.13);
    if (g_hd) {
        return vec4<f32>(clamp(v.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0, a);
    }
    return vec4<f32>(floor(clamp(v.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0 + 0.13), a);
}

// The stored value of a texture at this rendered pixel (rgb 0..1).
fn here(t: texture_2d<f32>, pos: vec2<f32>) -> vec4<f32> {
    return textureLoad(t, vec2<i32>(pos), 0);
}

// GS z of the scene at this rendered pixel.
fn scene_z(pos: vec2<f32>) -> f32 {
    let dims = vec2<i32>(textureDimensions(td));
    return textureLoad(td, clamp(vec2<i32>(pos), vec2<i32>(0), dims - 1), 0) * u.k.w;
}

// Edge detect, type 0. a: frame copy. k.x: colour alpha (0..255);
// tab: weight per frame alpha.
@fragment
fn fs_edge(i: FsOut) -> @location(0) vec4<f32> {
    setup(i.pos.xy);
    let s = u.sc.xy;
    var edges = 0.0;
    for (var oy = 0; oy < 2; oy++) {
        for (var ox = 0; ox < 2; ox++) {
            let q = creg(g_n + vec2<i32>(ox, oy));
            var w = 0.0;
            for (var ey = -1; ey < 1; ey++) {
                for (var ex = -1; ex < 1; ex++) {
                    w += f32(tab(u32(fb(ta, q + vec2<i32>(ex, ey), s).a)));
                }
            }
            w *= 0.25;
            let d = f32(tab(u32(fb(ta, q, s).a)));
            // (d, 255 - d): the mean minus the value here, as stored.
            let r = h(h(w / 255.0) - d / 255.0);
            let g = h(h((255.0 - w) / 255.0) - (255.0 - d) / 255.0);
            let nz = floor(clamp(r, 0.0, 1.0) * 255.0 + 0.13) + floor(clamp(g, 0.0, 1.0) * 255.0 + 0.13);
            if (nz > 0.0) {
                edges += 1.0;
            }
        }
    }
    let a = q8(u.k.x * edges * 0.25);
    let f = here(ta, i.pos.xy);
    return vec4<f32>(f.rgb * (1.0 - a / 128.0), f.a);
}

// Depth of field, first half of a step: into W. a: the frame. z.x: depth;
// k.x: blend (FIX / 128).
@fragment
fn fs_dof_a(i: FsOut) -> @location(0) vec4<f32> {
    setup(i.pos.xy);
    if (f32(u.z.x) < scene_z(i.pos.xy)) {
        discard;
    }
    let s = u.sc.xy;
    var c = vec3<f32>(0.0);
    if (g_hd) {
        c = box_rgb(ta, vec2<f32>(-1.5), vec2<f32>(2.0), s);
    } else {
        for (var ey = -1; ey < 1; ey++) {
            for (var ex = -1; ex < 1; ex++) {
                c += round(fb(ta, g_n + vec2<i32>(ex, ey), s).rgb);
            }
        }
        c = floor(c * 0.25);
    }
    return vec4<f32>(c * u.k.x / 255.0, 0.0);
}

// Depth of field, second half: into the frame. b: W. z.x: depth.
@fragment
fn fs_dof_b(i: FsOut) -> @location(0) vec4<f32> {
    setup(i.pos.xy);
    if (f32(u.z.x) < scene_z(i.pos.xy)) {
        discard;
    }
    let s = u.sc.xy;
    var c = vec3<f32>(0.0);
    if (g_hd) {
        c = box_rgb(tb, vec2<f32>(-0.5), vec2<f32>(2.0), s);
    } else {
        for (var ey = 0; ey < 2; ey++) {
            for (var ex = 0; ex < 2; ex++) {
                c += round(fb(tb, g_n + vec2<i32>(ex, ey), s).rgb);
            }
        }
        c = floor(c * 0.25);
    }
    return vec4<f32>(c * u.k.x / 255.0, 0.0);
}

// Anti-flicker. b: the display buffer (scale sc.zw). k.x: blend (alpha /
// 128); k.y, k.z: texels per pixel across and down; z.x, z.y: the
// display buffer's last column and line read.
@fragment
fn fs_af(i: FsOut) -> @location(0) vec4<f32> {
    setup(i.pos.xy);
    if (g_hd) {
        // Where this screen pixel falls in the display buffer, read
        // bilinearly in full precision.
        let uv = (g_pos / u.sc.xy - 0.5) * u.k.yz;
        let i0 = vec2<i32>(floor(uv));
        let fr = fract(uv);
        let dims = vec2<i32>(textureDimensions(tb));
        var t: array<vec3<f32>, 4>;
        for (var k = 0; k < 4; k++) {
            let n = clamp(i0 + vec2<i32>(k & 1, k >> 1), vec2<i32>(0), vec2<i32>(u.z.xy));
            let p = clamp(vec2<i32>(floor((vec2<f32>(n) + 0.5) * u.sc.zw)), vec2<i32>(0), dims - 1);
            t[k] = clamp(textureLoad(tb, p, 0).rgb, vec3<f32>(0.0), vec3<f32>(1.0));
        }
        let m = mix(mix(t[0], t[1], fr.x), mix(t[2], t[3], fr.x), fr.y);
        return vec4<f32>(m * u.k.x, 0.0);
    }
    let t = vec2<i32>(floor(0.5 + vec2<f32>(g_n) * u.k.yz));
    let dims = vec2<i32>(textureDimensions(tb));
    let n = clamp(t, vec2<i32>(0), vec2<i32>(u.z.xy));
    let p = clamp(vec2<i32>(floor((vec2<f32>(n) + g_sub) * u.sc.zw)), vec2<i32>(0), dims - 1);
    let v = textureLoad(tb, p, 0);
    let c = round(floor(clamp(v.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0 + 0.13));
    return vec4<f32>(c * u.k.x / 255.0, 0.0);
}

// Edge antialias, type 1. a: frame copy. k.x: alpha (0..255); k.y: 1 to
// blend to the blur, 0 to darken (mode 2); tab: level per signed green step.
@fragment
fn fs_eaa(i: FsOut) -> @location(0) vec4<f32> {
    setup(i.pos.xy);
    let s = u.sc.xy;
    var blur = vec3<f32>(0.0);
    var level = 0.0;
    for (var ty = -1; ty < 1; ty++) {
        for (var tx = -1; tx < 1; tx++) {
            let q = creg(g_n + vec2<i32>(tx, ty));
            var m = vec3<f32>(0.0);
            for (var ey = 0; ey < 2; ey++) {
                for (var ex = 0; ex < 2; ex++) {
                    m += fb(ta, q + vec2<i32>(ex, ey), s).rgb;
                }
            }
            m *= 0.25;
            // W: the mean as stored, read back (HD: an area average).
            if (g_hd) {
                blur += box_rgb(ta, vec2<f32>(f32(tx), f32(ty)) - 0.5, vec2<f32>(2.0), s);
            } else {
                blur += floor(h3(m / 255.0) * 255.0 + 0.13);
            }
            // The green step, wrapped to a byte, picks the level.
            var step = i32(floor(m.g)) - i32(fb(ta, q, s).g);
            if (u.z.w == 1u) {
                // Old GS path: COLCLAMP off ignored, negative steps are 0.
                step = max(step, 0);
            }
            step = step & 255;
            let lv = f32(tab(u32(step)));
            level += q8(clamp(h(lv / 128.0) * 128.0, 0.0, 255.0) + select(0.13, 0.0, g_hd));
        }
    }
    let cs = q83(blur * 0.25) * u.k.y;
    let a = q8(level * 0.25 * u.k.x / 128.0);
    let f = here(ta, i.pos.xy);
    let o = cs / 255.0 * (a / 128.0) + f.rgb * (1.0 - a / 128.0);
    return vec4<f32>(clamp(o, vec3<f32>(0.0), vec3<f32>(1.0)), f.a);
}
// Whether a W texel the game built by subtracting is not black. `gs`: as
// the old GS path stored it (negative values read as 0); otherwise as the
// PS2 holds it (COLCLAMP off: the difference wraps to a byte).
fn nz_step(v: f32, gs: bool) -> bool {
    if (gs) {
        return floor(clamp(h(v / 255.0), 0.0, 1.0) * 255.0 + 0.13) > 0.0;
    }
    return (i32(floor(v)) & 255) != 0;
}

// Edge detect, type 1 (outlines `thick` pixels wide). a: frame copy.
// k.x: colour alpha; e.xyz: colour; z.x, z.y: thick_h, thick_v; z.w: 1
// for the old GS path's one-sided steps; tab: weight per frame alpha.
@fragment
fn fs_edge1(i: FsOut) -> @location(0) vec4<f32> {
    setup(i.pos.xy);
    let s = u.sc.xy;
    let th = i32(u.z.x);
    let tv = i32(u.z.y);
    let gs = u.z.w == 1u;
    var edges = 0.0;
    for (var oy = 0; oy < 2; oy++) {
        for (var ox = 0; ox < 2; ox++) {
            let q = creg(g_n + vec2<i32>(ox, oy));
            let d = f32(tab(u32(fb(ta, q, s).a)));
            let inx = q.x >= u.reg.x + th;
            let iny = q.y >= u.reg.y + tv;
            var r = d;
            var g = d;
            var b = d;
            if (inx) { r = d - f32(tab(u32(fb(ta, q - vec2<i32>(th, 0), s).a))); }
            if (iny) { g = d - f32(tab(u32(fb(ta, q - vec2<i32>(0, tv), s).a))); }
            if (inx && iny) { b = d - f32(tab(u32(fb(ta, q - vec2<i32>(th, tv), s).a))); }
            if (nz_step(r, gs) || nz_step(g, gs) || nz_step(b, gs)) {
                edges += 1.0;
            }
        }
    }
    let a = q8(32.0 * edges * u.k.x / 128.0);
    let f = here(ta, i.pos.xy);
    let o = u.e.xyz / 255.0 * (a / 128.0) + f.rgb * (1.0 - a / 128.0);
    return vec4<f32>(o, f.a);
}

// Anti-flicker with a slide (the previous picture zoomed or moved). b: the
// display buffer (scale sc.zw). k.x: blend; e: texel position at pixel 0
// (x, y) and per pixel (z, w); z.x, z.y: last column and line read;
// z.z: colour (0xBBGGRR).
@fragment
fn fs_af_slide(i: FsOut) -> @location(0) vec4<f32> {
    setup(i.pos.xy);
    var gp = vec2<f32>(g_n);
    if (g_hd) {
        gp = g_pos / u.sc.xy - 0.5;
    }
    let uv = u.e.xy + gp * u.e.zw - 0.5;
    let i0 = vec2<i32>(floor(uv));
    let f = fract(uv);
    let dims = vec2<i32>(textureDimensions(tb));
    var t: array<vec3<f32>, 4>;
    for (var k = 0; k < 4; k++) {
        let n = clamp(i0 + vec2<i32>(k & 1, k >> 1), vec2<i32>(0), vec2<i32>(u.z.xy));
        let p = clamp(vec2<i32>(floor((vec2<f32>(n) + g_sub) * u.sc.zw)), vec2<i32>(0), dims - 1);
        t[k] = q83(clamp(textureLoad(tb, p, 0).rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0 + select(0.13, 0.0, g_hd));
        if (!g_hd) {
            t[k] = round(t[k]);
        }
    }
    let m = mix(mix(t[0], t[1], f.x), mix(t[2], t[3], f.x), f.y);
    let col = vec3<f32>(f32(u.z.z & 255u), f32((u.z.z >> 8u) & 255u), f32((u.z.z >> 16u) & 255u));
    let c = q83(m * col / 128.0);
    return vec4<f32>(c * u.k.x / 255.0, 0.0);
}

// Edge antialias, type 0 (edges between object classes). a: frame copy.
// k.x: alpha; k.y: 1 blend to the blur, 0 darken; z.w: 1 for the old GS
// path's one-sided steps.
fn eaa0_class(a: f32) -> vec2<f32> {
    if (a < 128.0) {
        return vec2<f32>(128.0, 128.0);
    }
    return vec2<f32>(a, 383.0 - a);
}

fn eaa0_nz(r: vec2<i32>, s: vec2<f32>, gs: bool) -> bool {
    var m = vec2<f32>(0.0);
    for (var ey = 0; ey < 2; ey++) {
        for (var ex = 0; ex < 2; ex++) {
            m += eaa0_class(fb(ta, r + vec2<i32>(ex, ey), s).a);
        }
    }
    m *= 0.25;
    let c = eaa0_class(fb(ta, r, s).a);
    if (gs) {
        let dr = h(h(m.x / 255.0) - c.x / 255.0);
        let dg = h(h(m.y / 255.0) - c.y / 255.0);
        return floor(clamp(dr, 0.0, 1.0) * 255.0 + 0.13) + floor(clamp(dg, 0.0, 1.0) * 255.0 + 0.13) > 0.0;
    }
    return ((i32(floor(m.x)) - i32(c.x)) & 255) != 0 || ((i32(floor(m.y)) - i32(c.y)) & 255) != 0;
}

@fragment
fn fs_eaa0(i: FsOut) -> @location(0) vec4<f32> {
    setup(i.pos.xy);
    let s = u.sc.xy;
    let gs = u.z.w == 1u;
    var blur = vec3<f32>(0.0);
    var level = 0.0;
    for (var ty = -1; ty < 1; ty++) {
        for (var tx = -1; tx < 1; tx++) {
            let q = creg(g_n + vec2<i32>(tx, ty));
            var m = vec3<f32>(0.0);
            var edges = 0.0;
            for (var ey = 0; ey < 2; ey++) {
                for (var ex = 0; ex < 2; ex++) {
                    let r = creg(q + vec2<i32>(ex, ey));
                    m += fb(ta, r, s).rgb;
                    if (eaa0_nz(r, s, gs)) {
                        edges += 1.0;
                    }
                }
            }
            if (g_hd) {
                blur += box_rgb(ta, vec2<f32>(f32(tx), f32(ty)) - 0.5, vec2<f32>(2.0), s);
            } else {
                blur += floor(h3(m * 0.25 / 255.0) * 255.0 + 0.13);
            }
            // Fully inside an edge zone is cleared (DATE on alpha >= 0x80).
            var lv = 32.0 * edges;
            if (lv >= 128.0) {
                lv = 0.0;
            }
            level += lv;
        }
    }
    let cs = q83(blur * 0.25) * u.k.y;
    let a = q8(level * 0.25 * u.k.x / 128.0);
    let f = here(ta, i.pos.xy);
    let o = cs / 255.0 * (a / 128.0) + f.rgb * (1.0 - a / 128.0);
    return vec4<f32>(clamp(o, vec3<f32>(0.0), vec3<f32>(1.0)), f.a);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    sc: [f32; 4],
    reg: [i32; 4],
    k: [f32; 4],
    z: [u32; 4],
    e: [f32; 4],
    hd: [f32; 4],
    tab: [u32; 256],
}

impl Params {
    fn new(c: &PostCtx, reg: [i32; 4]) -> Self {
        let s = scale(c);
        Params { sc: [s[0], s[1], 1.0, 1.0], reg, k: [0.0, 0.0, 0.0, c.zbits.exp2()], z: [0; 4], e: [0.0; 4], hd: [crate::native_post::hd_effects() as u32 as f32, 0.0, 0.0, 0.0], tab: [0; 256] }
    }
}

fn scale(c: &PostCtx) -> [f32; 2] {
    [c.px[0] as f32 / c.gs[0].max(1) as f32, c.px[1] as f32 / c.gs[1].max(1) as f32]
}

/// The effect's region in GS pixels, `[x0, y0, x1, y1)`: the scissor the
/// game draws its strips in and clamps its reads to.
fn region(c: &PostCtx) -> [i32; 4] {
    let e = &c.draw.env;
    let (t, b, r, l) = (
        e.screfc_u32(ENV_SCISSOR_T),
        e.screfc_u32(ENV_SCISSOR_B),
        e.screfc_u32(ENV_SCISSOR_R),
        e.screfc_u32(ENV_SCISSOR_L),
    );
    let (w, h) = (c.gs[0] as i32, c.gs[1] as i32);
    let r = if r == 0 { 512 } else { r as i32 };
    let b = if b == 0 { 224 } else { b as i32 };
    [(l as i32).clamp(0, w - 1), (t as i32).clamp(0, h - 1), r.clamp(1, w), b.clamp(1, h)]
}

/// How a pass writes its target (always RGB only).
#[derive(Clone, Copy)]
enum Write {
    /// The shader's colour.
    Replace,
    /// The shader's colour plus `(1 - constant)` of what is there.
    Blend,
}

fn layout(device: &gpu::Device) -> gpu::BindGroupLayout {
    let tex = |binding| gpu::BindGroupLayoutEntry {
        binding,
        visibility: gpu::ShaderStages::FRAGMENT,
        ty: gpu::BindingType::Texture {
            sample_type: gpu::TextureSampleType::Float { filterable: false },
            view_dimension: gpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
        label: Some("post edge"),
        entries: &[
            gpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: gpu::ShaderStages::FRAGMENT,
                ty: gpu::BindingType::Buffer {
                    ty: gpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            tex(1),
            tex(2),
            gpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: gpu::ShaderStages::FRAGMENT,
                ty: gpu::BindingType::Texture {
                    sample_type: gpu::TextureSampleType::Depth,
                    view_dimension: gpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    })
}

fn pipeline(c: &mut PostCtx, key: &'static str, entry: &'static str, write: Write) -> gpu::RenderPipeline {
    c.pipeline(key, |device| {
        let module = device.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("post edge"),
            source: gpu::ShaderSource::Wgsl(Cow::Borrowed(WGSL)),
        });
        let bgl = layout(device);
        let pl = device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
            label: Some("post edge"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let blend = match write {
            Write::Replace => None,
            Write::Blend => Some(gpu::BlendState {
                color: gpu::BlendComponent {
                    src_factor: gpu::BlendFactor::One,
                    dst_factor: gpu::BlendFactor::OneMinusConstant,
                    operation: gpu::BlendOperation::Add,
                },
                alpha: gpu::BlendComponent::REPLACE,
            }),
        };
        device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some(key),
            layout: Some(&pl),
            vertex: gpu::VertexState {
                module: &module,
                entry_point: Some("fullscreen_vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(gpu::FragmentState {
                module: &module,
                entry_point: Some(entry),
                targets: &[Some(gpu::ColorTargetState { format: TARGET_FORMAT, blend, write_mask: gpu::ColorWrites::COLOR })],
                compilation_options: Default::default(),
            }),
            primitive: gpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: gpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    })
}

/// The textures one pass reads: `a`, `b` and the depth copy.
struct Inputs<'t> {
    a: &'t gpu::Texture,
    b: &'t gpu::Texture,
    depth: Option<&'t gpu::Texture>,
}

/// One pass of `entry` into `target`, over the effect's region.
#[allow(clippy::too_many_arguments)]
fn pass(c: &mut PostCtx, key: &'static str, entry: &'static str, write: Write, p: &Params, i: Inputs, target: &gpu::Texture, blend: f64) {
    let pipe = pipeline(c, key, entry, write);
    let buf = c.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
        label: Some("post edge"),
        contents: bytemuck::bytes_of(p),
        usage: gpu::BufferUsages::UNIFORM,
    });
    let no_depth;
    let depth = match i.depth {
        Some(d) => d,
        None => {
            no_depth = c.scratch("post edge no depth", 0, [1, 1], crate::DEPTH_FORMAT);
            &no_depth
        }
    };
    let va = i.a.create_view(&Default::default());
    let vb = i.b.create_view(&Default::default());
    let vd = depth.create_view(&gpu::TextureViewDescriptor { aspect: gpu::TextureAspect::DepthOnly, ..Default::default() });
    let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
        label: Some("post edge"),
        layout: &pipe.get_bind_group_layout(0),
        entries: &[
            gpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
            gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(&va) },
            gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::TextureView(&vb) },
            gpu::BindGroupEntry { binding: 3, resource: gpu::BindingResource::TextureView(&vd) },
        ],
    });
    let view = target.create_view(&Default::default());
    let s = scale(c);
    let (tw, th) = (target.width(), target.height());
    let x0 = ((p.reg[0] as f32 * s[0]).round() as u32).min(tw);
    let y0 = ((p.reg[1] as f32 * s[1]).round() as u32).min(th);
    let x1 = ((p.reg[2] as f32 * s[0]).round() as u32).min(tw);
    let y1 = ((p.reg[3] as f32 * s[1]).round() as u32).min(th);
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let mut rp = c.enc.begin_render_pass(&gpu::RenderPassDescriptor {
        label: Some(key),
        color_attachments: &[Some(gpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    rp.set_pipeline(&pipe);
    rp.set_bind_group(0, &bind, &[]);
    rp.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
    rp.set_blend_constant(gpu::Color { r: blend, g: blend, b: blend, a: blend });
    rp.draw(0..3, 0..1);
}

/// The 256-entry table after the video mode in `extra`.
fn table(p: &mut Params, extra: &[u32]) -> bool {
    let Some(t) = extra.get(1..257) else {
        return false;
    };
    p.tab.copy_from_slice(t);
    true
}

/// Draws the effect; false when it can't.
pub(crate) fn draw(c: &mut PostCtx) -> bool {
    if sor_fast::env::var_os("SOR_EDGE_TRACE").is_some() {
        let w: Vec<String> = c.draw.wk.chunks(4).map(|b| format!("{:02x?}", b)).collect();
        eprintln!(
            "edgetrace f{} id {} wk [{}] extra {:?} gs {:?} px {:?} zbits {}",
            c.frame,
            c.draw.id(),
            w.join(" "),
            &c.draw.extra[..c.draw.extra.len().min(12)],
            c.gs,
            c.px,
            c.zbits
        );
    }
    match c.draw.id() {
        2 => edge_detect(c),
        3 => depth_of_field(c),
        6 => anti_flicker(c),
        10 => edge_antialias(c),
        _ => false,
    }
}

/// `SOR_EDGE_GS_STEPS=1`: differences the game builds with COLCLAMP off
/// read as the old GS path held them (negative ones as 0) instead of
/// wrapped to a byte as on the PS2. For comparing with that path only.
fn gs_steps() -> u32 {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_EDGE_GS_STEPS").is_ok_and(|v| v == "1")) as u32
}

/// `SCREFC_EDGE_DETECT`: thick_h 0x10, thick_v 0x14, color 0x18, type 0x1c.
fn edge_detect(c: &mut PostCtx) -> bool {
    let d = c.draw;
    let mut p = Params::new(c, region(c));
    if !table(&mut p, &d.extra) {
        return false;
    }
    let color = d.u32(0x18);
    p.k[0] = (color >> 24) as f32;
    let copy = c.frame_copy();
    let target = c.color.clone();
    let i = Inputs { a: &copy, b: &copy, depth: None };
    if d.u32(0x1c) == 0 {
        pass(c, "post edge detect", "fs_edge", Write::Replace, &p, i, &target, 0.0);
    } else {
        p.e = [(color & 0xff) as f32, ((color >> 8) & 0xff) as f32, ((color >> 16) & 0xff) as f32, 0.0];
        p.z = [d.u32(0x10).min(512), d.u32(0x14).min(512), 0, gs_steps()];
        pass(c, "post edge detect 1", "fs_edge1", Write::Replace, &p, i, &target, 0.0);
    }
    true
}

/// `SCREFC_DEPTH_OF_FIELD`: start_z 0x10, end_z 0x14, power 0x18, color
/// 0x1c. `extra`: video mode, power, then (z1, z2) per step.
fn depth_of_field(c: &mut PostCtx) -> bool {
    let d = c.draw;
    let steps = d.extra.get(1).copied().unwrap_or(0) as usize;
    if steps == 0 {
        // power 0: the game draws nothing either.
        return true;
    }
    let Some(zs) = d.extra.get(2..2 + 2 * steps).map(<[u32]>::to_vec) else {
        return false;
    };
    let mut p = Params::new(c, region(c));
    let fix = (d.u32(0x1c) >> 24) as f32 / 128.0;
    p.k[0] = fix;
    let Some(depth) = c.depth_copy() else {
        return false;
    };
    let w = c.scratch("post dof", 0, c.px, TARGET_FORMAT);
    let color = c.color.clone();
    c.enc.copy_texture_to_texture(
        color.as_image_copy(),
        w.as_image_copy(),
        gpu::Extent3d { width: c.px[0], height: c.px[1], depth_or_array_layers: 1 },
    );
    for z in zs.chunks(2) {
        p.z[0] = z[0];
        pass(c, "post dof a", "fs_dof_a", Write::Blend, &p, Inputs { a: &color, b: &color, depth: Some(&depth) }, &w, fix as f64);
        p.z[0] = z[1];
        pass(c, "post dof b", "fs_dof_b", Write::Blend, &p, Inputs { a: &w, b: &w, depth: Some(&depth) }, &color, fix as f64);
    }
    true
}

/// `SCREFC_ANTI_FLICKER`: color 0x10, slide_l/t/r/b 0x14..0x24.
fn anti_flicker(c: &mut PostCtx) -> bool {
    let d = c.draw;
    let Some((disp, dgs)) = c.target_at(DISPLAY_FBP).map(|(t, g)| (t.clone(), g)) else {
        return false;
    };
    let mode2 = d.extra.first() == Some(&2);
    let reg = region(c);
    let mut p = Params::new(c, reg);
    let color = d.u32(0x10);
    let a = (color >> 24) as f32 / 128.0;
    p.sc[2] = disp.width() as f32 / dgs[0].max(1) as f32;
    p.sc[3] = disp.height() as f32 / dgs[1].max(1) as f32;
    let maxv = if mode2 { 255 } else { (reg[3] - 1).max(0) as u32 };
    p.z = [511.min(dgs[0].saturating_sub(1)), maxv.min(dgs[1].saturating_sub(1)), color & 0xff_ffff, 0];
    let lines = if mode2 { 256.0 } else { 224.0 };
    let [sl, st, sr, sb] = [d.i32(0x14), d.i32(0x18), d.i32(0x1c), d.i32(0x20)].map(|v| v as f32 / 4000.0);
    let target = c.color.clone();
    let i = Inputs { a: &disp, b: &disp, depth: None };
    if [sl, st, sr, sb].iter().all(|&v| v == 0.0) {
        // Point sampled: U 0.5 to 512.5625 across 512 pixels, V to 224.5625
        // (from the 256-line buffer, 256.5625) down 224.
        p.k = [a, 512.0625 / 512.0, (lines + 0.0625) / 224.0, p.k[3]];
        pass(c, "post anti flicker", "fs_af", Write::Blend, &p, i, &target, a as f64);
    } else {
        // Filtered, S from slide_l to 1 + slide_r and T from slide_t to
        // mh (1 + slide_b) over a 512x256 texture, mh = lines / 256.
        let mh = lines / 256.0;
        let (w, h) = ((reg[2] - reg[0]).max(1) as f32, (reg[3] - reg[1]).max(1) as f32);
        p.k[0] = a;
        p.e = [sl * 512.0, st * 256.0, (1.0 + sr - sl) * 512.0 / w, (mh + sb * mh - st) * 256.0 / h];
        pass(c, "post anti flicker slide", "fs_af_slide", Write::Blend, &p, i, &target, a as f64);
    }
    true
}

/// `SCREFC_EDGE_ANTIALIASE`: alpha 0x18, mode 0x1c, level 0x20, level_t
/// 0x30, level_num 0x40, type 0x44.
fn edge_antialias(c: &mut PostCtx) -> bool {
    let d = c.draw;
    let mode = d.u32(0x1c);
    if mode == 1 {
        // A debug view of the mask (`debug_show_alpha`): nothing to draw.
        return true;
    }
    let ty = d.u32(0x44);
    let mut p = Params::new(c, region(c));
    if ty != 0 && !table(&mut p, &d.extra) {
        return false;
    }
    p.k[0] = (d.u32(0x18) >> 24) as f32;
    p.k[1] = if mode == 2 { 0.0 } else { 1.0 };
    p.z[3] = gs_steps();
    let copy = c.frame_copy();
    let target = c.color.clone();
    let i = Inputs { a: &copy, b: &copy, depth: None };
    if ty == 0 {
        pass(c, "post edge antialias 0", "fs_eaa0", Write::Replace, &p, i, &target, 0.0);
    } else {
        pass(c, "post edge antialias", "fs_eaa", Write::Replace, &p, i, &target, 0.0);
    }
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn shader_parses_and_validates() {
        let m = naga::front::wgsl::parse_str(super::WGSL).unwrap_or_else(|e| panic!("{}", e.emit_to_string(super::WGSL)));
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
            .validate(&m)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(super::WGSL)));
    }
}
