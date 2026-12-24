// Camera-lens look (see `photo.rs`): lens glare (ghosts + halo from the
// brightest spots), chromatic aberration and vignette, on the picture as
// it is presented (after tone mapping), before the HUD layer. Never
// written back into the game's frame buffer (the game reads that again,
// so an added glare would build up frame after frame).

struct U {
    // The shown rectangle in `src` texels: x, y, width, height.
    rect: vec4<f32>,
    // x: glare strength; y: chromatic aberration (share of the width at
    // the corners); z: vignette strength; w: glare threshold (linear).
    lens: vec4<f32>,
    // x: 1 when `src` holds linear light (HDR tone mapping), else display
    // values (gamma 2.2).
    misc: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var lin: sampler;
@group(0) @binding(4) var glare: texture_2d<f32>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VOut {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VOut;
    o.pos = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    o.uv = uv;
    return o;
}

fn to_lin(c: vec3<f32>) -> vec3<f32> {
    let k = clamp(c, vec3<f32>(0.0), vec3<f32>(64.0));
    return select(pow(k, vec3<f32>(2.2)), k, u.misc.x > 0.5);
}

fn from_lin(c: vec3<f32>) -> vec3<f32> {
    return select(pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)), c, u.misc.x > 0.5);
}

// A point of the shown rectangle (0..1) as a `src` coordinate.
fn src_uv(q: vec2<f32>) -> vec2<f32> {
    return (u.rect.xy + q * u.rect.zw) / vec2<f32>(textureDimensions(src));
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Half size: only what is brighter than the threshold, as linear light.
@fragment
fn fs_bright(i: VOut) -> @location(0) vec4<f32> {
    var c = vec3<f32>(0.0);
    // 4 taps of the full-size picture around this texel.
    let t = 1.0 / u.rect.zw;
    for (var k = 0; k < 4; k++) {
        let o = vec2<f32>(f32(k & 1) - 0.5, f32(k >> 1u) - 0.5) * t;
        c += to_lin(textureSampleLevel(src, lin, src_uv(clamp(i.uv + o, 0.5 * t, 1.0 - 0.5 * t)), 0.0).rgb);
    }
    c = min(c * 0.25, vec3<f32>(8.0));
    let l = luma(c);
    let k = max(l - u.lens.w, 0.0) / max(l, 1e-4);
    return vec4<f32>(c * k, 1.0);
}

// Soft: a wide 13-tap blur of the bright image (half size).
@fragment
fn fs_soft(i: VOut) -> @location(0) vec4<f32> {
    let t = 3.0 / vec2<f32>(textureDimensions(src));
    var c = textureSampleLevel(src, lin, i.uv, 0.0).rgb * 0.2;
    for (var k = 0; k < 12; k++) {
        let a = f32(k) * 0.5235988;
        let r = select(1.0, 2.2, (k & 1) == 1);
        c += textureSampleLevel(src, lin, i.uv + vec2<f32>(cos(a), sin(a)) * t * r, 0.0).rgb * select(0.0833, 0.05, (k & 1) == 1);
    }
    return vec4<f32>(c, 1.0);
}

@fragment
fn fs_lens(i: VOut) -> @location(0) vec4<f32> {
    let p = i.pos.xy;
    let uv = (p - u.rect.xy) / u.rect.zw;
    let base = textureLoad(src, vec2<i32>(p), 0);
    var c = base.rgb;
    let d = uv - 0.5;
    let aspect = u.rect.z / max(u.rect.w, 1.0);
    // Chromatic aberration: red out, blue in, growing with distance from
    // the middle (none at the middle).
    if (u.lens.y > 0.0) {
        let off = d * dot(d, d) * 4.0 * u.lens.y;
        // Half a pixel inside: what lies beyond the picture in its texture
        // is left over from anything, and showed along the bottom edge.
        let lo = 0.5 / u.rect.zw;
        let hi = 1.0 - lo;
        c.r = textureSampleLevel(src, lin, src_uv(clamp(uv + off, lo, hi)), 0.0).r;
        c.b = textureSampleLevel(src, lin, src_uv(clamp(uv - off, lo, hi)), 0.0).b;
    }
    // Glare: ghosts mirrored through the middle, and a halo ring.
    if (u.lens.x > 0.0) {
        var g = vec3<f32>(0.0);
        let m = 0.5 - d;
        let scales = array<f32, 4>(1.0, 0.55, -0.35, 1.7);
        let tints = array<vec3<f32>, 4>(
            vec3<f32>(1.0, 0.85, 0.6),
            vec3<f32>(0.5, 0.8, 1.0),
            vec3<f32>(0.8, 1.0, 0.7),
            vec3<f32>(1.0, 0.6, 0.8),
        );
        for (var k = 0; k < 4; k++) {
            let q = 0.5 + (m - 0.5) * scales[k];
            let edge = 1.0 - smoothstep(0.25, 0.5, length((q - 0.5) * vec2<f32>(aspect, 1.0)) / aspect);
            g += textureSampleLevel(glare, lin, clamp(q, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb * tints[k] * edge;
        }
        // Halo: what is bright a fixed distance towards the middle.
        let dir = select(vec2<f32>(0.0), normalize(d * vec2<f32>(aspect, 1.0)) / vec2<f32>(aspect, 1.0), dot(d, d) > 1e-8);
        let hq = uv - dir * 0.42;
        let hw = pow(1.0 - min(abs(length(d * vec2<f32>(aspect, 1.0)) - 0.42) * 3.0, 1.0), 4.0);
        g += textureSampleLevel(glare, lin, clamp(hq, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb * hw * vec3<f32>(0.9, 0.85, 1.0);
        // Back to display values, added on top.
        c = from_lin(to_lin(c) + g * 0.12 * u.lens.x);
    }
    // Vignette: a cos^4-like fall-off towards the corners.
    if (u.lens.z > 0.0) {
        let r2 = dot(d * vec2<f32>(aspect, 1.0), d * vec2<f32>(aspect, 1.0)) / (0.25 * (aspect * aspect + 1.0));
        c *= 1.0 - u.lens.z * r2 * r2 * 0.9 - u.lens.z * r2 * 0.25;
    }
    return vec4<f32>(c, base.a);
}
