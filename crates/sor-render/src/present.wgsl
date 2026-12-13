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
};
@group(0) @binding(0) var<uniform> p: P;
@group(0) @binding(1) var t1: texture_2d<f32>;
@group(0) @binding(2) var t2: texture_2d<f32>;
// The circuits' UI layers (HUD and menus): colour c, alpha k; the picture is
// scene * k + c. A 1x1 (0, 0, 0, 1) when there is none.
@group(0) @binding(3) var u1: texture_2d<f32>;
@group(0) @binding(4) var u2: texture_2d<f32>;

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

fn texel(t: texture_2d<f32>, u: texture_2d<f32>, r: vec4<f32>, q: vec2<i32>) -> vec4<f32> {
    let lo = vec2<i32>(r.xy);
    let hi = max(lo, vec2<i32>(r.xy + r.zw) - 1);
    let d = vec2<i32>(textureDimensions(t)) - 1;
    let at = clamp(clamp(q, lo, hi), vec2<i32>(0), d);
    let s = textureLoad(t, at, 0);
    let l = textureLoad(u, min(at, vec2<i32>(textureDimensions(u)) - 1), 0);
    let c = vec4<f32>(s.rgb * l.a + l.rgb, s.a);
    // Stored values keep blend fractions the GS truncates: drop them.
    let rgb = floor(clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0 + 0.13) / 255.0;
    return vec4<f32>(rgb, c.a);
}

// Bilinear read of the circuit's picture. When the output is the same size
// as the picture every sample lands on a texel centre, so it is exact.
fn fetch(t: texture_2d<f32>, u: texture_2d<f32>, r: vec4<f32>, uv: vec2<f32>) -> vec4<f32> {
    let p = r.xy + uv * r.zw - 0.5;
    let b = floor(p);
    let f = p - b;
    let q = vec2<i32>(b);
    let a = mix(texel(t, u, r, q), texel(t, u, r, q + vec2<i32>(1, 0)), f.x);
    let c = mix(texel(t, u, r, q + vec2<i32>(0, 1)), texel(t, u, r, q + vec2<i32>(1, 1)), f.x);
    return mix(a, c, f.y);
}

// The displayed picture at `uv` (both circuits combined).
fn picture(uv: vec2<f32>) -> vec3<f32> {
    var out = p.bg.rgb;
    let c2 = fetch(t2, u2, p.r2, uv);
    let c1 = fetch(t1, u1, p.r1, uv);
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

@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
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
