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
    let s = textureLoad(t, at, 0);
    let l = textureLoad(u, min(at, vec2<i32>(textureDimensions(u)) - 1), 0);
    let fl = textureLoad(m, min(at, vec2<i32>(textureDimensions(m)) - 1), 0);
    let ce = textureLoad(mc, min(at, vec2<i32>(textureDimensions(mc)) - 1), 0);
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
    // Stored values keep blend fractions the GS truncates: drop them.
    let rgb = floor(clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0 + 0.13) / 255.0;
    return vec4<f32>(rgb, c.a);
}

// Bilinear read of the circuit's picture. When the output is the same size
// as the picture every sample lands on a texel centre, so it is exact.
fn fetch(t: texture_2d<f32>, u: texture_2d<f32>, m: texture_2d<f32>, mc: texture_2d<f32>, r: vec4<f32>, uv: vec2<f32>, lin: f32) -> vec4<f32> {
    let p = r.xy + uv * r.zw - 0.5;
    let b = floor(p);
    let f = p - b;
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
    let c2 = fetch(t2, u2, uf2, uc2, p.r2, uv, p.lin.y);
    let c1 = fetch(t1, u1, uf1, uc1, p.r1, uv, p.lin.x);
    if (p.mode.y > 0.5) {
        out = c2.rgb;
    }
    if (p.mode.x > 0.5 && p.mode.y < 0.5) {
        out = c1.rgb;
    } else if (p.mode.x > 0.5) {
        // Circuit 1 over circuit 2.
        let a = select(p.mode.z, clamp(c1.a * 128.0 / 255.0, 0.0, 1.0), p.mode.z < 0.0);
        out = mix(out, c1.rgb, a);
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
    let c = shade(i);
    if (p.out.x > 0.5) {
        return vec4<f32>(hdr_signal(c.rgb), 1.0);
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
