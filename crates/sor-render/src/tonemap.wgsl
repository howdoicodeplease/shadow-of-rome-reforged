// Filmic tone mapping with auto exposure (see `tonemap.rs`).
//
// The game's frame buffers hold display values (sRGB-like, 0..1, a little
// over 1 where bloom added light). They are turned back into scene light
// (gamma 2.2 and a gentle highlight expansion, so bright parts get room to
// roll off), exposed, and put through a filmic curve: AgX or ACES for SDR,
// a hue-preserving shoulder up to the display's peak for HDR. Midtones keep
// their brightness (the curves are pre-scaled so 18% grey stays 18% grey).

struct U {
    // Picture rectangle in the source, in texels: x, y, width, height.
    rect: vec4<f32>,
    // x: curve (1 AgX, 2 ACES), y: auto exposure strength (0..1),
    // z: output (0 SDR display values, 1 HDR linear, paper white = 1),
    // w: HDR peak / paper white.
    mode: vec4<f32>,
    // x: exposure bias (EV), y: highlight expansion (0..0.9),
    // z: adaptation step this frame (0..1), w: saturation.
    look: vec4<f32>,
    // x: 1 = no history (take the measured exposure at once); y: contrast
    // around 18% grey after the curve.
    misc: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var lin: sampler;
// 1x1: r = log2 exposure in use, g = measured mean log2 luminance.
@group(0) @binding(3) var expo: texture_2d<f32>;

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

fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Display value -> scene light: gamma 2.2, then highlights expanded
// (y / (1 - e y^2): 18% grey moves ~2%, white goes to 1 / (1 - e)).
fn to_scene(c: vec3<f32>) -> vec3<f32> {
    let l = pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
    let y = luminance(l);
    if (y <= 1e-6) {
        return l;
    }
    let yc = min(y, 1.0);
    let ye = y / max(1.0 - u.look.y * yc * yc, 0.05);
    return l * (ye / y);
}

// ---- Exposure measurement ----

// 64x32 log-luminance map of the picture, centre weighted: r = weighted
// log2 luminance, g = weight (their ratio is the mean).
@fragment
fn fs_lum(i: VOut) -> @location(0) vec4<f32> {
    let dims = vec2<f32>(textureDimensions(src));
    let cell = vec2<f32>(1.0 / 64.0, 1.0 / 32.0);
    let base = floor(i.uv / cell) * cell;
    var acc = 0.0;
    for (var a = 0; a < 4; a = a + 1) {
        for (var b = 0; b < 4; b = b + 1) {
            let f = base + (vec2<f32>(f32(a), f32(b)) + 0.5) * 0.25 * cell;
            let px = u.rect.xy + f * u.rect.zw;
            let c = textureSampleLevel(src, lin, px / dims, 0.0).rgb;
            // Clamped: a bright window or sky (or a pitch-black corner)
            // must not swing the whole picture's exposure.
            // A NaN texel (a shader's 0/0 somewhere in the 3D) must not
            // poison the exposure: one made every game frame black on
            // NVIDIA (the frames between ticks reset it).
            var lv = log2(luminance(to_scene(c)) + 1e-4);
            if (!(lv > -1e30 && lv < 1e30)) {
                lv = -10.0;
            }
            acc = acc + clamp(lv, -10.0, -1.5);
        }
    }
    let m = acc / 16.0;
    // Centre weight: 1 in the middle, 0.25 at the corners.
    let d = (i.uv - 0.5) * vec2<f32>(1.0, 0.75);
    let w = mix(1.0, 0.25, clamp(dot(d, d) * 3.0, 0.0, 1.0));
    return vec4<f32>(m * w, w, 0.0, 1.0);
}

// Half size, 2x2 box (the source is always even-sized or 1 wide).
@fragment
fn fs_down(i: VOut) -> @location(0) vec4<f32> {
    let d = vec2<i32>(textureDimensions(src)) - 1;
    let p = vec2<i32>(i.pos.xy) * 2;
    let s = textureLoad(src, min(p, d), 0) + textureLoad(src, min(p + vec2<i32>(1, 0), d), 0)
        + textureLoad(src, min(p + vec2<i32>(0, 1), d), 0) + textureLoad(src, min(p + vec2<i32>(1, 1), d), 0);
    return s * 0.25;
}

// 1x1: the exposure for this frame, eased from the last one.
@fragment
fn fs_adapt(i: VOut) -> @location(0) vec4<f32> {
    let m = textureLoad(src, vec2<i32>(0, 0), 0);
    var mean = m.r / max(m.g, 1e-4);
    if (!(abs(mean) < 1e30)) {
        mean = log2(0.08);
    }
    // Bring the mean towards the game's usual exposure (its frames average
    // about 8% linear), part of the way and within a stop either side: the
    // game's own lighting stays the artistic intent.
    // Darkening is held to half a stop (the game's bright scenes are meant
    // bright; a dark room never goes darker than the game drew it).
    let want = clamp(log2(0.08) - mean, -0.5, 1.0) * u.mode.y;
    let prev = textureLoad(expo, vec2<i32>(0, 0), 0).r;
    var ev = mix(prev, want, u.look.z);
    if (u.misc.x > 0.5 || !(abs(prev) < 16.0)) {
        ev = want;
    }
    return vec4<f32>(ev, mean, 0.0, 1.0);
}

// ---- Curves ----

// AgX (Troy Sobotka's, minimal fit by Benjamin Wrensch): returns display
// values (gamma 2.2 encoded).
fn agx(v0: vec3<f32>) -> vec3<f32> {
    let m = mat3x3<f32>(
        vec3<f32>(0.842479062253094, 0.0423282422610123, 0.0423756549057051),
        vec3<f32>(0.0784335999999992, 0.878468636469772, 0.0784336),
        vec3<f32>(0.0792237451477643, 0.0791661274605434, 0.879142973793104),
    );
    let lo = -12.47393;
    let hi = 4.026069;
    var v = m * max(v0, vec3<f32>(1e-10));
    v = clamp(log2(v), vec3<f32>(lo), vec3<f32>(hi));
    v = (v - lo) / (hi - lo);
    let x2 = v * v;
    let x4 = x2 * x2;
    v = 15.5 * x4 * x2 - 40.14 * x4 * v + 31.96 * x4 - 6.868 * x2 * v + 0.4298 * x2 + 0.1191 * v - 0.00232;
    let inv = mat3x3<f32>(
        vec3<f32>(1.19687900512017, -0.0528968517574562, -0.0529716355144438),
        vec3<f32>(-0.0980208811401368, 1.15190312990417, -0.0980434501171241),
        vec3<f32>(-0.0990297440797205, -0.0989611768448433, 1.15107367264116),
    );
    return clamp(inv * v, vec3<f32>(0.0), vec3<f32>(1.0));
}

// ACES (Stephen Hill's RRT + ODT fit): returns display values.
fn aces(v0: vec3<f32>) -> vec3<f32> {
    // Rows of the reference matrices, written as columns for WGSL.
    let mi = transpose(mat3x3<f32>(
        vec3<f32>(0.59719, 0.35458, 0.04823),
        vec3<f32>(0.07600, 0.90834, 0.01566),
        vec3<f32>(0.02840, 0.13383, 0.83777),
    ));
    let mo = transpose(mat3x3<f32>(
        vec3<f32>(1.60475, -0.53108, -0.07367),
        vec3<f32>(-0.10208, 1.10813, -0.00605),
        vec3<f32>(-0.00327, -0.07276, 1.07602),
    ));
    let v = mi * v0;
    let a = v * (v + 0.0245786) - 0.000090537;
    let b = v * (0.983729 * v + 0.4329510) + 0.238081;
    let l = clamp(mo * (a / b), vec3<f32>(0.0), vec3<f32>(1.0));
    return pow(l, vec3<f32>(1.0 / 2.2));
}

// HDR: linear output in paper-white units, 1:1 up to a knee, then a smooth
// shoulder that reaches the peak, on the largest channel (hue kept), with
// the brightest parts easing towards white like film.
fn hdr_curve(v: vec3<f32>, peak: f32) -> vec3<f32> {
    let m = max(max(v.r, v.g), v.b);
    if (m <= 1e-6) {
        return max(v, vec3<f32>(0.0));
    }
    let knee = min(1.0, 0.5 * peak);
    var mo = m;
    if (m > knee) {
        let room = max(peak - knee, 1e-3);
        mo = knee + room * (1.0 - exp(-(m - knee) / room));
    }
    let c = max(v, vec3<f32>(0.0)) * (mo / m);
    let white = clamp((mo - knee) / max(peak - knee, 1e-3), 0.0, 1.0);
    return mix(c, vec3<f32>(luminance(c)), white * white * 0.5);
}

// Gains that keep 18% grey at 18% (display 0.459) through each curve.
const AGX_GAIN: f32 = 0.8086;
const ACES_GAIN: f32 = 1.4619;

fn tone(c: vec3<f32>) -> vec3<f32> {
    var ev = textureLoad(expo, vec2<i32>(0, 0), 0).r + u.look.x;
    if (!(abs(ev) < 64.0)) {
        ev = u.look.x;
    }
    var v = to_scene(c) * exp2(ev);
    let y = luminance(v);
    v = max(mix(vec3<f32>(y), v, u.look.w), vec3<f32>(0.0));
    if (u.mode.z > 0.5) {
        return hdr_curve(v, u.mode.w);
    }
    var o: vec3<f32>;
    if (u.mode.x > 1.5) {
        o = aces(v * ACES_GAIN);
    } else {
        o = agx(v * AGX_GAIN);
    }
    // Shadows and dark mid-tones as the game drew them (the curves' toes
    // crush dim interiors to black); the curve takes over towards the
    // highlights, where it rolls them off.
    let plain = pow(min(v, vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
    o = mix(plain, o, smoothstep(0.08, 0.45, y));
    // 18% grey is 0.4587 in display values.
    return clamp(0.4587 + (o - 0.4587) * u.misc.y, vec3<f32>(0.0), vec3<f32>(1.0));
}

// The picture tone mapped, texel for texel (the pass's viewport is the
// picture rectangle; alpha kept).
@fragment
fn fs_tone(i: VOut) -> @location(0) vec4<f32> {
    let s = textureLoad(src, vec2<i32>(i.pos.xy), 0);
    return vec4<f32>(tone(s.rgb), s.a);
}
