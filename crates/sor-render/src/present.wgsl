// Combines the two GS read-out circuits into the displayed picture.
struct P {
    // per circuit: x,y = offset in target pixels (scaled), z,w = size (scaled)
    r1: vec4<f32>,
    r2: vec4<f32>,
    // x: en1, y: en2, z: alpha (0..1) or -1 = use circuit 1 alpha,
    // w: 0, or the share of the width the 4:3 picture fills (a 2D screen
    // filling a wide display: the sides show a soft mirror of its edges)
    mode: vec4<f32>,
    bg: vec4<f32>,
    // HDR signal (`photo.rs`): x: 0 SDR, 1 HDR10 (PQ, BT.2020), 2 scRGB;
    // y: paper white (nits); z: peak (nits).
    out: vec4<f32>,
    // Per circuit (x, y): 1 when its picture is already linear light.
    lin: vec4<f32>,
    // Comfort (`access.rs`): x colour filter (0 off, 1 protanopia,
    // 2 deuteranopia, 3 tritanopia, 4 greyscale), y its strength, z 1 =
    // leave the HUD layer out, w crosshair (style + 8 colour + 64 size,
    // 0 none).
    filt: vec4<f32>,
    // Photo look: saturation, contrast, brightness, vignette (1 1 0 0 = as is).
    look: vec4<f32>,
    // The HUD layers' pixels per picture pixel (x, y) when they are drawn
    // finer than the picture (z: 1 = shown one to one, 2 = in between;
    // 0 = the picture's size, read with it).
    hud: vec4<f32>,
};
@group(0) @binding(0) var<uniform> p: P;
@group(0) @binding(1) var t1: texture_2d<f32>;
@group(0) @binding(2) var t2: texture_2d<f32>;
// The circuits' UI layers (HUD and menus): colour c, alpha k; the picture is
// scene * k + c. A 1x1 (0, 0, 0, 1) when there is none.
@group(0) @binding(3) var u1: texture_2d<f32>;
@group(0) @binding(4) var u2: texture_2d<f32>;
// The layers' floors and ceilings (the HUD renderer's, `sor_ui`): the
// picture is clamp(scene * k + c, m, M), which is where the game's blends
// clamped at black and white under the HUD. 1x1 0 and 1 when there are none.
@group(0) @binding(5) var uf1: texture_2d<f32>;
@group(0) @binding(6) var uf2: texture_2d<f32>;
@group(0) @binding(7) var uc1: texture_2d<f32>;
@group(0) @binding(8) var uc2: texture_2d<f32>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VOut {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var o: VOut;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    o.uv = vec2<f32>(x, y);
    return o;
}

fn texel(t: texture_2d<f32>, u: texture_2d<f32>, m: texture_2d<f32>, mc: texture_2d<f32>, r: vec4<f32>, q: vec2<i32>, lin: f32) -> vec4<f32> {
    let lo = vec2<i32>(r.xy);
    let hi = max(lo, vec2<i32>(r.xy + r.zw) - 1);
    let d = vec2<i32>(textureDimensions(t)) - 1;
    let at = clamp(clamp(q, lo, hi), vec2<i32>(0), d);
    return over(textureLoad(t, at, 0), textureLoad(u, min(at, vec2<i32>(textureDimensions(u)) - 1), 0), textureLoad(m, min(at, vec2<i32>(textureDimensions(m)) - 1), 0), textureLoad(mc, min(at, vec2<i32>(textureDimensions(mc)) - 1), 0), lin);
}

// The HUD layer `l0` with its floor and ceiling over the scene's `s`.
fn over(s: vec4<f32>, l0: vec4<f32>, fl0: vec4<f32>, ce0: vec4<f32>, lin: f32) -> vec4<f32> {
    var l = l0;
    var fl = fl0;
    var ce = ce0;
    if (p.filt.z > 0.5) {
        // Photo mode: no HUD.
        l = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        fl = vec4<f32>(0.0);
        ce = vec4<f32>(1.0);
    }
    if (p.out.x > 0.5) {
        // HDR: linear light, paper white = 1 (the HUD layer at paper white).
        var sl = max(s.rgb, vec3<f32>(0.0));
        if (lin < 0.5) {
            sl = pow(clamp(sl, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
        }
        let hl = sl * l.a + pow(clamp(l.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
        // The ceiling only where a draw lowered it: an HDR scene goes past 1.
        let hc = select(vec3<f32>(1e9), pow(clamp(ce.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2)), ce.rgb < vec3<f32>(1.0));
        return vec4<f32>(min(max(pow(clamp(fl.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2)), hl), hc), s.a);
    }
    // The HUD blends over the scene as the GS stores it: clamped to 0..1
    // (blends can leave the float target outside that range).
    let sc = clamp(s.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let c = vec4<f32>(min(ce.rgb, max(fl.rgb, sc * l.a + l.rgb)), s.a);
    // Full precision: the PS2's 8-bit truncation of stored blends is not
    // copied (it only darkened and banded the picture).
    let rgb = clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(rgb, c.a);
}

// Bilinear read of `t` at texel position `p` (0 = the first texel's middle),
// inside texels `lo` to `hi`.
fn smooth_read(t: texture_2d<f32>, p: vec2<f32>, lo: vec2<i32>, hi: vec2<i32>) -> vec4<f32> {
    let e = vec2<i32>(textureDimensions(t)) - 1;
    let b = floor(p);
    let f = p - b;
    let q0 = clamp(clamp(vec2<i32>(b), lo, hi), vec2<i32>(0), e);
    let q1 = clamp(clamp(vec2<i32>(b) + 1, lo, hi), vec2<i32>(0), e);
    let a = mix(textureLoad(t, q0, 0), textureLoad(t, vec2<i32>(q1.x, q0.y), 0), f.x);
    let c = mix(textureLoad(t, vec2<i32>(q0.x, q1.y), 0), textureLoad(t, q1, 0), f.x);
    return mix(a, c, f.y);
}

// Bilinear read of the circuit's picture. When the output is the same size
// as the picture every sample lands on a texel centre: one read, exact
// (four with weights a rounding error away from 0 and 1 otherwise).
fn fetch(t: texture_2d<f32>, u: texture_2d<f32>, m: texture_2d<f32>, mc: texture_2d<f32>, r: vec4<f32>, uv: vec2<f32>, lin: f32) -> vec4<f32> {
    let pos = r.xy + uv * r.zw - 0.5;
    if (p.hud.z > 0.5) {
        // The HUD layer finer than the picture: each read on its own.
        let lo = vec2<i32>(r.xy);
        let hi = max(lo, vec2<i32>(r.xy + r.zw) - 1);
        let k = p.hud.xy;
        let h = (pos + 0.5) * k - 0.5;
        let hlo = vec2<i32>(vec2<f32>(lo) * k);
        let hhi = max(hlo, vec2<i32>((r.xy + r.zw) * k) - 1);
        let s = smooth_read(t, pos, lo, hi);
        if (p.hud.z < 1.5) {
            let at = clamp(vec2<i32>(floor(h + 0.5)), hlo, hhi);
            return over(s, textureLoad(u, clamp(at, vec2<i32>(0), vec2<i32>(textureDimensions(u)) - 1), 0), textureLoad(m, clamp(at, vec2<i32>(0), vec2<i32>(textureDimensions(m)) - 1), 0), textureLoad(mc, clamp(at, vec2<i32>(0), vec2<i32>(textureDimensions(mc)) - 1), 0), lin);
        }
        return over(s, smooth_read(u, h, hlo, hhi), smooth_read(m, h, hlo, hhi), smooth_read(mc, h, hlo, hhi), lin);
    }
    let near = round(pos);
    if (all(abs(pos - near) < vec2<f32>(0.001))) {
        return texel(t, u, m, mc, r, vec2<i32>(near), lin);
    }
    let b = floor(pos);
    let f = pos - b;
    let q = vec2<i32>(b);
    let a = mix(texel(t, u, m, mc, r, q, lin), texel(t, u, m, mc, r, q + vec2<i32>(1, 0), lin), f.x);
    let c = mix(texel(t, u, m, mc, r, q + vec2<i32>(0, 1), lin), texel(t, u, m, mc, r, q + vec2<i32>(1, 1), lin), f.x);
    return mix(a, c, f.y);
}

// The displayed picture at `uv` (both circuits combined).
fn picture(uv: vec2<f32>) -> vec3<f32> {
    var out = p.bg.rgb;
    if (p.out.x > 0.5) {
        out = pow(clamp(out, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
    }
    // A circuit that is off is not read (the game shows one).
    if (p.mode.y > 0.5) {
        out = fetch(t2, u2, uf2, uc2, p.r2, uv, p.lin.y).rgb;
    }
    if (p.mode.x > 0.5) {
        let c1 = fetch(t1, u1, uf1, uc1, p.r1, uv, p.lin.x);
        // Circuit 1 over circuit 2.
        let a = select(p.mode.z, clamp(c1.a * 128.0 / 255.0, 0.0, 1.0), p.mode.z < 0.0);
        out = select(c1.rgb, mix(out, c1.rgb, a), p.mode.y > 0.5);
    }
    return out;
}

// Linear BT.709 light (paper white = 1) to the HDR signal.
fn hdr_signal(c: vec3<f32>) -> vec3<f32> {
    let nits = max(c, vec3<f32>(0.0)) * p.out.y;
    if (p.out.x > 1.5) {
        // scRGB: 1.0 = 80 nits, BT.709 primaries.
        return nits / 80.0;
    }
    // BT.709 -> BT.2020 (columns), then SMPTE ST 2084 (PQ).
    let m = mat3x3<f32>(
        vec3<f32>(0.6274039, 0.0690973, 0.0163914),
        vec3<f32>(0.3292830, 0.9195404, 0.0880133),
        vec3<f32>(0.0433131, 0.0113623, 0.8955953),
    );
    let y = clamp(m * nits, vec3<f32>(0.0), vec3<f32>(p.out.z)) / 10000.0;
    let m1 = 0.1593017578125;
    let m2 = 78.84375;
    let c1 = 0.8359375;
    let c2 = 18.8515625;
    let c3 = 18.6875;
    let ym = pow(y, vec3<f32>(m1));
    return pow((c1 + c2 * ym) / (1.0 + c3 * ym), vec3<f32>(m2));
}

@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    // Output size in pixels (derivatives taken in uniform control flow).
    let res = 1.0 / max(abs(vec2<f32>(dpdx(i.uv.x), dpdy(i.uv.y))), vec2<f32>(1e-6));
    var c = shade(i);
    let lin = p.out.x > 0.5;
    if (p.filt.x > 0.5 || any(p.look != vec4<f32>(1.0, 1.0, 0.0, 0.0))) {
        c = vec4<f32>(comfort(c.rgb, lin, i.uv), c.a);
    }
    if (p.filt.w > 0.5) {
        c = vec4<f32>(crosshair(c.rgb, i.pos.xy - res * 0.5, res.y, lin), c.a);
    }
    if (lin) {
        return vec4<f32>(hdr_signal(c.rgb), 1.0);
    }
    return c;
}

// Colour filter and photo look (`access.rs`), in linear light.
fn comfort(c0: vec3<f32>, lin: bool, uv: vec2<f32>) -> vec3<f32> {
    var c = max(c0, vec3<f32>(0.0));
    if (!lin) {
        c = pow(min(c, vec3<f32>(1.0)), vec3<f32>(2.2));
    }
    // Photo look.
    let y = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    c = max(mix(vec3<f32>(y), c, p.look.x), vec3<f32>(0.0));
    c = max((c - 0.18) * p.look.y + 0.18 + p.look.z, vec3<f32>(0.0));
    let d = length((uv - 0.5) * vec2<f32>(1.0, 0.75));
    c = c * (1.0 - p.look.w * smoothstep(0.25, 0.75, d));
    let mode = i32(p.filt.x + 0.5);
    if (mode >= 1 && mode <= 3) {
        // Machado et al. 2009, severity 1 (rows), then the error the
        // viewer misses moved into channels they still see.
        var m = mat3x3<f32>(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0));
        if (mode == 1) {
            m = mat3x3<f32>(vec3<f32>(0.152286, 0.114503, -0.003882), vec3<f32>(1.052583, 0.786281, -0.048116), vec3<f32>(-0.204868, 0.099216, 1.051998));
        } else if (mode == 2) {
            m = mat3x3<f32>(vec3<f32>(0.367322, 0.280085, -0.011820), vec3<f32>(0.860646, 0.672501, 0.042940), vec3<f32>(-0.227968, 0.047413, 0.968881));
        } else {
            m = mat3x3<f32>(vec3<f32>(1.255528, -0.078411, 0.004733), vec3<f32>(-0.076749, 0.930809, 0.691367), vec3<f32>(-0.178779, 0.147602, 0.303900));
        }
        let e = c - m * c;
        var shift = vec3<f32>(0.0, 0.7 * e.x + e.y, 0.7 * e.x + e.z);
        if (mode == 3) {
            shift = vec3<f32>(e.x + 0.7 * e.z, e.y + 0.7 * e.z, 0.0);
        }
        c = max(c + shift * p.filt.y, vec3<f32>(0.0));
    } else if (mode == 4) {
        let g = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
        c = mix(c, vec3<f32>(g), p.filt.y);
    }
    if (!lin) {
        c = pow(min(c, vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
    }
    return c;
}

fn shade(i: VOut) -> vec4<f32> {
    let s = p.mode.w;
    if (s <= 0.0) {
        return vec4<f32>(picture(i.uv), 1.0);
    }
    // The 4:3 picture in the middle, as it is.
    let u = (i.uv.x - (1.0 - s) * 0.5) / s;
    if (u >= 0.0 && u <= 1.0) {
        return vec4<f32>(picture(vec2<f32>(u, i.uv.y)), 1.0);
    }
    // The sides: the colours along the picture's edge carried outwards,
    // softened up and down and darkening further out. Only the edge's
    // colours reach the sides, never its details.
    let left = u < 0.0;
    let d = select(u - 1.0, -u, left);
    let t = clamp(d / max((1.0 - s) * 0.5 / s, 1e-4), 0.0, 1.0);
    let ry = 0.03 + 0.07 * t;
    var acc = vec3<f32>(0.0);
    for (var a = 0; a < 4; a = a + 1) {
        let e = 0.004 + 0.012 * f32(a);
        let x = select(1.0 - e, e, left);
        for (var b = -3; b <= 3; b = b + 1) {
            let y = clamp(i.uv.y + ry * f32(b) / 3.0, 0.0, 1.0);
            acc = acc + picture(vec2<f32>(x, y));
        }
    }
    let shade = mix(1.0, 0.25, t);
    return vec4<f32>(acc / 28.0 * shade, 1.0);
}

// How much of a crosshair shape of line width `t` covers offset `d` (pixels
// from the middle): 1 inside, 0 outside, antialiased over a pixel.
fn aim_shape(style: i32, d: vec2<f32>, s: f32, t: f32) -> f32 {
    let a = abs(d);
    if (style == 1) {
        return clamp(s * 0.22 + t * 0.5 - length(d) + 0.5, 0.0, 1.0);
    }
    if (style == 2) {
        let gap = s * 0.3;
        let h = clamp(t * 0.5 - a.y + 0.5, 0.0, 1.0) * clamp(a.x - gap + 0.5, 0.0, 1.0) * clamp(s + 0.5 - a.x, 0.0, 1.0);
        let v = clamp(t * 0.5 - a.x + 0.5, 0.0, 1.0) * clamp(a.y - gap + 0.5, 0.0, 1.0) * clamp(s + 0.5 - a.y, 0.0, 1.0);
        return max(h, v);
    }
    let ring = clamp(t * 0.5 - abs(length(d) - s * 0.75) + 0.5, 0.0, 1.0);
    let mid = clamp(t * 0.6 - length(d) + 0.5, 0.0, 1.0);
    return max(ring, mid);
}

// The crosshair (`access::set_crosshair`) over `c`, with a dark edge.
fn crosshair(c: vec3<f32>, d: vec2<f32>, height: f32, lin: bool) -> vec3<f32> {
    let code = i32(p.filt.w + 0.5);
    let style = code % 8;
    let colour = (code / 8) % 8;
    let size = code / 64;
    let k = max(height / 1080.0, 0.5);
    var sizes = array<f32, 3>(7.0, 11.0, 16.0);
    let s = sizes[clamp(size, 0, 2)] * k;
    let t = max(2.0 * k, 1.0);
    var col = vec3<f32>(1.0, 1.0, 1.0);
    if (colour == 1) {
        col = vec3<f32>(0.3, 1.0, 0.3);
    } else if (colour == 2) {
        col = vec3<f32>(1.0, 0.2, 0.15);
    } else if (colour == 3) {
        col = vec3<f32>(1.0, 0.9, 0.2);
    } else if (colour == 4) {
        col = vec3<f32>(0.2, 0.95, 1.0);
    }
    if (lin) {
        col = pow(col, vec3<f32>(2.2));
    }
    let edge = aim_shape(style, d, s, t + 2.0 * k);
    let fill = aim_shape(style, d, s, t);
    var o = mix(c, c * 0.25, edge * 0.7);
    return mix(o, col, fill * 0.9);
}
