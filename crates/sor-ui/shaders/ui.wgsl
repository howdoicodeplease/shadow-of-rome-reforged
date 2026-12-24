// The UI renderer's shader: textured, coloured 2D primitives (the HUD,
// menus, message text, prompts) drawn into a UI layer.
//
// Colours are in the game's units (0..255, with 0x80 meaning 1.0 for
// vertex colour and alpha), so the colour combine, alpha test and blend
// factors give the same numbers the console's 2D hardware did. Output is
// the layer's affine form (see `lib.rs`): rgb = the draw's constant
// contribution c / 255, alpha = As / 128 so that the fixed-function
// destination factor (k) reads it.

struct U {
    // x, y: layer size in game pixels; z: depth scale; w: 1 = move geometry by sc.zw
    rt: vec4<f32>,
    // x, y: logical texture size in texels
    tex: vec4<f32>,
    // textured, texel coordinates (else s/q, t/q), combine (0 modulate,
    // 1 decal, 2 highlight, 3 highlight2), texture alpha used
    f0: vec4<u32>,
    // fog, alpha test on, test (0 never .. 7 not-equal), reference
    f1: vec4<u32>,
    // inverted alpha test (second pass), wrap u, wrap v
    f2: vec4<u32>,
    // region clamp/repeat: minu, maxu, minv, maxv
    clampv: vec4<u32>,
    // bilinear, source coefficient: (y - 1) * C + z, C select (0 As, 2 FIX, 3 none)
    f3: vec4<u32>,
    // fog colour rgb, FIX
    fog: vec4<f32>,
    // x: hardware sampler (1 repeat, 2 clamp), y: sharp-bilinear scale,
    // z: texture is a larger copy (scale sc.xy; 2 = softened, for the dark
    // copies around outlined letters), w: 2 bicubic
    opt: vec4<u32>,
    // x, y: texels of the bound image per logical texel; z, w: half-pixel
    // offset of the layer in game pixels
    sc: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: U;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var smp_repeat: sampler;
@group(1) @binding(2) var smp_clamp: sampler;

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) stq: vec3<f32>,
    @location(3) fog: f32,
};

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) stq: vec3<f32>,
    @location(2) fog: f32,
};

@vertex
fn vs(v: VIn) -> VOut {
    var o: VOut;
    let p = v.pos.xy + u.sc.zw * u.rt.w;
    // Depth as the game's: z scaled to 0..1 by the depth format's range.
    // Stored as 1 - z, where floats are dense (lib.rs `flipped`); the
    // subtraction is exact for z in 0.5..1.
    let z = 1.0 - clamp(v.pos.z * u.rt.z, 0.0, 1.0);
    o.pos = vec4<f32>(p.x / u.rt.x * 2.0 - 1.0, 1.0 - p.y / u.rt.y * 2.0, z, 1.0);
    o.color = v.color * 255.0;
    o.stq = v.stq;
    o.fog = v.fog;
    return o;
}

fn wrap(c: i32, size: i32, mode: u32, mn: i32, mx: i32) -> i32 {
    if (mode == 0u) {
        return c & (size - 1);
    } else if (mode == 1u) {
        return clamp(c, 0, size - 1);
    } else if (mode == 2u) {
        return clamp(c, mn, mx);
    }
    return (c & mn) | mx;
}

fn load(p0: vec2<i32>) -> vec4<f32> {
    let dims = vec2<i32>(textureDimensions(tex));
    return textureLoad(tex, clamp(p0, vec2<i32>(0), dims - 1), 0) * 255.0;
}

// One logical texel, wrapped or clamped as the draw asks.
fn texel(tc: vec2<i32>) -> vec4<f32> {
    let sz = vec2<i32>(u.tex.xy);
    let x = wrap(tc.x, sz.x, u.f2.z, i32(u.clampv.x), i32(u.clampv.y));
    let y = wrap(tc.y, sz.y, u.f2.w, i32(u.clampv.z), i32(u.clampv.w));
    return load(vec2<i32>(x, y));
}

// A pixel of a larger copy: wrapping works on logical texels, the pixel
// inside the texel is kept.
fn texel_hr(hc: vec2<i32>, s: vec2<f32>) -> vec4<f32> {
    let n = vec2<i32>(floor((vec2<f32>(hc) + 0.5) / s));
    let sub = hc - vec2<i32>(floor(vec2<f32>(n) * s));
    let sz = vec2<i32>(u.tex.xy);
    let x = wrap(n.x, sz.x, u.f2.z, i32(u.clampv.x), i32(u.clampv.y));
    let y = wrap(n.y, sz.y, u.f2.w, i32(u.clampv.z), i32(u.clampv.w));
    let base = vec2<i32>(floor(vec2<f32>(f32(x), f32(y)) * s));
    return load(base + sub);
}

fn cr_w(t: f32) -> vec4<f32> {
    let t2 = t * t;
    let t3 = t2 * t;
    return vec4<f32>(
        -0.5 * t3 + t2 - 0.5 * t,
        1.5 * t3 - 2.5 * t2 + 1.0,
        -1.5 * t3 + 2.0 * t2 + 0.5 * t,
        0.5 * t3 - 0.5 * t2,
    );
}

fn bicubic(uv: vec2<f32>) -> vec4<f32> {
    let p = uv - 0.5;
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let wx = cr_w(f.x);
    let wy = cr_w(f.y);
    var acc = vec4<f32>(0.0);
    for (var y = 0; y < 4; y++) {
        var row = vec4<f32>(0.0);
        for (var x = 0; x < 4; x++) {
            row += texel(i + vec2<i32>(x - 1, y - 1)) * wx[x];
        }
        acc += row * wy[y];
    }
    return clamp(acc, vec4<f32>(0.0), vec4<f32>(255.0));
}

// How far the dark copies of a letter are softened, in texels.
const SOFT: f32 = 1.0;

// `cell`: for softened reads, the character's place on the sheet (first
// texel * 64 + size, x and y).
fn sample_tex(uv: vec2<f32>, cell: vec2<f32>) -> vec4<f32> {
    let s = u.sc.xy;
    // A larger copy (crisp text, prompts, texture packs, wide art): always
    // filtered, between its own pixels.
    if (max(s.x, s.y) > 1.001 && u.opt.z >= 1u) {
        if (u.opt.z == 2u) {
            // The outline is eight copies of the letter a pixel or two apart:
            // drawn sharp they show as steps around every corner on a bright
            // picture. Averaged over a disc they join into one smooth edge.
            let c = round(cell);
            let lo = floor(c / 64.0);
            let hi = lo + (c - lo * 64.0);
            var acc = vec4<f32>(0.0);
            for (var n = 0; n < 12; n++) {
                let t = f32(n) * 2.399963;
                let r = SOFT * sqrt((f32(n) + 0.5) / 12.0);
                let at = uv + vec2<f32>(cos(t), sin(t)) * r;
                if (all(at >= lo) && all(at < hi)) {
                    acc += texel_hr(vec2<i32>(floor(at * s)), s);
                }
            }
            return acc / 12.0;
        }
        let q = uv * s - 0.5;
        let f = fract(q);
        let i = vec2<i32>(floor(q));
        let a = texel_hr(i, s);
        let b = texel_hr(i + vec2<i32>(1, 0), s);
        let c = texel_hr(i + vec2<i32>(0, 1), s);
        let d = texel_hr(i + vec2<i32>(1, 1), s);
        return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
    }
    let sharp = u.opt.y;
    if (u.f3.x == 0u && sharp == 0u) {
        return texel(vec2<i32>(floor(uv)));
    }
    if (u.opt.w == 2u) {
        return bicubic(uv);
    }
    let p = uv - 0.5;
    var f = fract(p);
    if (u.f3.x == 0u) {
        // Sharp bilinear: each texel a flat block, only its border blended.
        f = clamp((f - 0.5) * f32(sharp) + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    }
    let i = vec2<i32>(floor(p));
    let a = texel(i);
    let b = texel(i + vec2<i32>(1, 0));
    let c = texel(i + vec2<i32>(0, 1));
    let d = texel(i + vec2<i32>(1, 1));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

fn atest(a: f32) -> bool {
    let r = f32(u.f1.w);
    let ai = floor(a);
    switch u.f1.z {
        case 0u: { return false; }
        case 1u: { return true; }
        case 2u: { return ai < r; }
        case 3u: { return ai <= r; }
        case 4u: { return ai == r; }
        case 5u: { return ai >= r; }
        case 6u: { return ai > r; }
        default: { return ai != r; }
    }
}

struct FOut {
    // The layer: c, k.
    @location(0) layer: vec4<f32>,
    // The floor m and ceiling M (see `Aux` in lib.rs): blended like c.
    @location(1) floor: vec4<f32>,
    @location(2) ceiling: vec4<f32>,
};

@fragment
fn fs(i: VOut) -> FOut {
    return shade(i);
}

// The layer alone: no draw in it needs the floor and ceiling.
@fragment
fn fs_layer(i: VOut) -> @location(0) vec4<f32> {
    return shade(i).layer;
}

fn shade(i: VOut) -> FOut {
    var c = i.color;
    var uv = i.stq.xy;
    if (u.f0.y != 1u) {
        let q = select(i.stq.z, 1.0, i.stq.z == 0.0);
        uv = i.stq.xy / q * u.tex.xy;
    }
    let nuv = uv / max(u.tex.xy, vec2<f32>(1.0));
    let gx = dpdx(nuv);
    let gy = dpdy(nuv);
    if (u.f0.x == 1u) {
        var t: vec4<f32>;
        if (u.opt.x == 1u) {
            t = textureSampleGrad(tex, smp_repeat, nuv, gx, gy) * 255.0;
        } else if (u.opt.x == 2u) {
            t = textureSampleGrad(tex, smp_clamp, nuv, gx, gy) * 255.0;
        } else {
            t = sample_tex(uv, vec2<f32>(i.stq.z, i.fog));
        }
        let tfx = u.f0.z;
        let tcc = u.f0.w == 1u;
        var rgb: vec3<f32>;
        var a: f32;
        // T * C / 128, kept smooth (the GS cut it to whole steps: banding
        // on 4K gradients). Alpha keeps the whole step, as the alpha test
        // compares it with an integer reference.
        if (tfx == 0u) {
            rgb = t.rgb * c.rgb / 128.0;
            a = select(c.a, floor(t.a * c.a / 128.0), tcc);
        } else if (tfx == 1u) {
            rgb = t.rgb;
            a = select(c.a, t.a, tcc);
        } else if (tfx == 2u) {
            rgb = t.rgb * c.rgb / 128.0 + c.a;
            a = select(c.a, t.a + c.a, tcc);
        } else {
            rgb = t.rgb * c.rgb / 128.0 + c.a;
            a = select(c.a, t.a, tcc);
        }
        c = vec4<f32>(min(rgb, vec3<f32>(255.0)), min(a, 255.0));
    }
    if (u.f1.x == 1u) {
        c = vec4<f32>(mix(u.fog.rgb, c.rgb, i.fog), c.a);
    }
    if (u.f1.y == 1u) {
        var ok = atest(c.a);
        if (u.f2.x == 1u) {
            ok = !ok;
        }
        if (!ok) {
            discard;
        }
    }
    // The draw's own share of the blend: (A - B) * C + D's Cs terms.
    var rgb = c.rgb;
    let csel = u.f3.w;
    if (csel == 0u || csel == 2u) {
        let cv = select(c.a / 128.0, u.fog.w / 128.0, csel == 2u);
        let k = (f32(u.f3.y) - 1.0) * cv + f32(u.f3.z);
        rgb = rgb * abs(k);
    }
    var o: FOut;
    o.layer = vec4<f32>(rgb / 255.0, c.a / 128.0);
    o.floor = o.layer;
    o.ceiling = o.layer;
    return o;
}
