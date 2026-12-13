// GS draw shader. Colours are handled in GS units (0..255, alpha 0x80 =
// 1.0) and written to an Rgba16Float target as rgb/255 and alpha/128, so
// blend factors that use alpha (As, Ad) are exact.

struct U {
    // x: target width, y: target height (GS pixels), z: depth scale, w: pixel offset
    rt: vec4<f32>,
    // x,y: logical texture size; z: texel scale of the source;
    // w: source mode: 0 decoded texture, 1 frame buffer, 2 frame buffer as
    // CT24, 3/4/5 frame buffer alpha as a PSMT8H/T4HL/T4HH index,
    // 6/7/8 depth buffer as Z32/Z24/Z16, 9 a 32-bit depth buffer viewed as Z16
    tex: vec4<f32>,
    // tme, fst, tfx, tcc
    f0: vec4<u32>,
    // fge, ate, atst, aref
    f1: vec4<u32>,
    // invert alpha test, fba, wms, wmt
    f2: vec4<u32>,
    // minu, maxu, minv, maxv
    clampv: vec4<u32>,
    // bilinear, src blend: a coef (+1 as 0..2), d coef, c select (0 As, 1 Ad, 2 FIX, 3 none)
    f3: vec4<u32>,
    // fog colour rgb (0..255), FIX (0..255)
    fog: vec4<f32>,
    // TA0, TA1, AEM, bits of a depth source
    texa: vec4<f32>,
    // source TBW, depth buffer width / 64, Z16S
    zmap: vec4<u32>,
    // x: smooth sampling (1 repeat, 2 clamp), y: sharp-bilinear scale
    opt: vec4<u32>,
    // bit-level FBMSK: mask (frame format bits), on, ALPHA selectors | abe<<8,
    // 16-bit frame buffer
    msk: vec4<u32>,
    // x, y: rendered pixels per GS pixel of a frame-buffer source (1 for
    // decoded textures); z, w: half-pixel offset of the target in GS pixels
    sc: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: U;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var pal: texture_2d<f32>;
@group(1) @binding(2) var dtex: texture_depth_2d;
@group(1) @binding(3) var smp_repeat: sampler;
@group(1) @binding(4) var smp_clamp: sampler;
// Copy of the frame buffer, for draws with a bit-level FBMSK.
@group(1) @binding(5) var dstt: texture_2d<f32>;

// Where inside the GS texel being read the output pixel sits (0..1 per
// axis), for format-reinterpreting reads of upscaled buffers. Those views
// move whole GS pixels around, so the same spot inside the source pixel is
// read and the copy keeps every rendered pixel; reading only the pixel's
// corner made the game's depth and fog masks PS2-sized blocks at 4K.
var<private> g_f: vec2<f32> = vec2<f32>(0.0, 0.0);
// The fragment's position in the target and the change of the texture
// coordinates per target pixel (set in `fs`).
var<private> g_pos: vec2<f32> = vec2<f32>(0.0, 0.0);
var<private> g_duv: vec4<f32> = vec4<f32>(0.0, 0.0, 0.0, 0.0);

// A GS pixel of an upscaled source, at the sub-pixel position `g_f`.
// Rendered pixels belong to the GS pixel their centre falls in, so cells
// are not all the same size at fractional scales: stay inside this one.
fn hr_at(x: f32, y: f32, s: vec2<f32>) -> vec2<i32> {
    let p = vec2<f32>(x, y);
    let lo = ceil(p * s - 0.5);
    let n = max(ceil((p + 1.0) * s - 0.5) - lo, vec2<f32>(1.0));
    return vec2<i32>(lo + min(floor(g_f * n), n - 1.0));
}

fn pack32(c: vec4<f32>) -> u32 {
    let v = vec4<u32>(clamp(round(c), vec4<f32>(0.0), vec4<f32>(255.0)));
    return v.r | (v.g << 8u) | (v.b << 16u) | (v.a << 24u);
}

fn pack16(c: vec4<f32>) -> u32 {
    let v = vec3<u32>(clamp(floor(c.rgb), vec3<f32>(0.0), vec3<f32>(255.0))) >> vec3<u32>(3u);
    return v.r | (v.g << 5u) | (v.b << 10u) | select(0u, 0x8000u, c.a >= 128.0);
}

// GS blend (A - B) * C >> 7 + D on one channel set, clamped (COLCLAMP).
fn gs_blend(cs: vec3<f32>, cd: vec3<f32>, as_: f32, ad: f32, sel: u32) -> vec3<f32> {
    var v = array<vec3<f32>, 3>(cs, cd, vec3<f32>(0.0));
    let a = v[min(sel & 3u, 2u)];
    let b = v[min((sel >> 2u) & 3u, 2u)];
    let d = v[min((sel >> 6u) & 3u, 2u)];
    let cc = (sel >> 4u) & 3u;
    let c = select(select(u.fog.w, ad, cc == 1u), as_, cc == 0u);
    return clamp(floor((a - b) * floor(c) / 128.0) + d, vec3<f32>(0.0), vec3<f32>(255.0));
}

// Final colour for a bit-level FBMSK draw: blend against the stored pixel,
// then keep the masked bits of the stored value.
fn fbmsk_merge(pos: vec2<f32>, cs: vec4<f32>) -> vec4<f32> {
    let o = textureLoad(dstt, vec2<i32>(pos), 0);
    let cd = vec4<f32>(round(clamp(o.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0), round(clamp(o.a * 128.0, 0.0, 255.0)));
    var rgb = clamp(round(cs.rgb), vec3<f32>(0.0), vec3<f32>(255.0));
    if ((u.msk.z & 0x100u) != 0u) {
        rgb = gs_blend(rgb, cd.rgb, cs.a, cd.a, u.msk.z);
    }
    let n = vec4<f32>(rgb, clamp(round(cs.a), 0.0, 255.0));
    let m = u.msk.x;
    if (u.msk.w == 1u) {
        let w = (pack16(n) & ~m) | (pack16(cd) & m);
        let r = vec3<f32>(f32((w & 0x1fu) << 3u), f32(((w >> 5u) & 0x1fu) << 3u), f32(((w >> 10u) & 0x1fu) << 3u));
        return vec4<f32>(r / 255.0, select(0.0, 1.0, (w & 0x8000u) != 0u));
    }
    let w = (pack32(n) & ~m) | (pack32(cd) & m);
    let r = vec3<f32>(f32(w & 0xffu), f32((w >> 8u) & 0xffu), f32((w >> 16u) & 0xffu));
    return vec4<f32>(r / 255.0, f32(w >> 24u) / 128.0);
}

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
    // The GS clamps Z to the largest value the depth format holds.
    let z = clamp(v.pos.z * u.rt.z, 0.0, 1.0);
    o.pos = vec4<f32>(p.x / u.rt.x * 2.0 - 1.0, 1.0 - p.y / u.rt.y * 2.0, z, 1.0);
    o.color = v.color * 255.0;
    o.stq = v.stq;
    o.fog = v.fog;
    return o;
}

fn wrap(c: i32, size: i32, mode: u32, mn: i32, mx: i32) -> i32 {
    if (mode == 0u) { // REPEAT
        return c & (size - 1);
    } else if (mode == 1u) { // CLAMP
        return clamp(c, 0, size - 1);
    } else if (mode == 2u) { // REGION_CLAMP
        return clamp(c, mn, mx);
    }
    // REGION_REPEAT: (c & MINU) | MAXU
    return (c & mn) | mx;
}

fn bit(v: u32, i: u32) -> u32 { return (v >> i) & 1u; }
// PSMCT32 page: block id from (bx 0..7, by 0..3) and back.
fn blk32(bx: u32, by: u32) -> u32 { return bit(bx, 0u) | (bit(by, 0u) << 1u) | (bit(bx, 1u) << 2u) | (bit(by, 1u) << 3u) | (bit(bx, 2u) << 4u); }
fn blk32_pos(b: u32) -> vec2<u32> { return vec2<u32>(bit(b, 0u) | (bit(b, 2u) << 1u) | (bit(b, 4u) << 2u), bit(b, 1u) | (bit(b, 3u) << 1u)); }
// PSMCT16 / PSMCT16S pages: (bx 0..3, by 0..7).
fn blk16(bx: u32, by: u32) -> u32 { return bit(by, 0u) | (bit(bx, 0u) << 1u) | (bit(by, 1u) << 2u) | (bit(bx, 1u) << 3u) | (bit(by, 2u) << 4u); }
fn blk16s(bx: u32, by: u32) -> u32 { return bit(by, 0u) | (bit(bx, 0u) << 1u) | (bit(by, 2u) << 2u) | (bit(by, 1u) << 3u) | (bit(bx, 1u) << 4u); }
fn blk16_pos(b: u32) -> vec2<u32> { return vec2<u32>(bit(b, 1u) | (bit(b, 3u) << 1u), bit(b, 0u) | (bit(b, 2u) << 1u) | (bit(b, 4u) << 2u)); }
// Halfword inside a 16x2 PSMCT16 column and back.
fn col16(x: u32, yy: u32) -> u32 { return bit(x, 3u) | (bit(x, 0u) << 1u) | (yy << 2u) | (bit(x, 1u) << 3u) | (bit(x, 2u) << 4u); }
fn col16_pos(h: u32) -> vec2<u32> { return vec2<u32>(bit(h, 1u) | (bit(h, 3u) << 1u) | (bit(h, 4u) << 2u) | (bit(h, 0u) << 3u), bit(h, 2u)); }

// The 16-bit value stored at a byte address (relative to the target base)
// of a frame buffer that was drawn as PSMCT16.
fn ct16_at(addr: u32) -> u32 {
    let b = addr >> 8u;
    let page = b / 32u;
    let pos = blk16_pos(b % 32u);
    let hw = (addr & 255u) >> 1u;
    let cp = col16_pos(hw % 32u);
    let bw = max(u.zmap.y, 1u);
    let x = (page % bw) * 64u + pos.x * 16u + cp.x;
    let y = (page / bw) * 64u + pos.y * 8u + (hw / 32u) * 2u + cp.y;
    let dims = vec2<i32>(textureDimensions(tex));
    let p = clamp(hr_at(f32(x), f32(y), u.sc.xy), vec2<i32>(0), dims - 1);
    let t = textureLoad(tex, p, 0);
    let c = vec3<u32>(clamp(round(t.rgb * 255.0), vec3<f32>(0.0), vec3<f32>(255.0)));
    let abit = select(0u, 0x8000u, t.a * 128.0 >= 127.5);
    return (c.r >> 3u) | ((c.g >> 3u) << 5u) | ((c.b >> 3u) << 10u) | abit;
}

// The 32-bit word at a byte address (relative to the target base) of a
// frame buffer drawn as PSMCT32.
fn ct32_at(addr: u32) -> u32 {
    let b = addr >> 8u;
    let page = b / 32u;
    let pos = blk32_pos(b % 32u);
    let word = (addr >> 2u) & 63u;
    let col = word / 16u;
    let r = word % 16u;
    let bw = max(u.zmap.y, 1u);
    let x = (page % bw) * 64u + pos.x * 8u + (r / 4u) * 2u + r % 2u;
    let y = (page / bw) * 32u + pos.y * 8u + col * 2u + (r / 2u) % 2u;
    let dims = vec2<i32>(textureDimensions(tex));
    let p = clamp(hr_at(f32(x), f32(y), u.sc.xy), vec2<i32>(0), dims - 1);
    let t = textureLoad(tex, p, 0);
    let c = vec4<u32>(clamp(round(vec4<f32>(t.rgb * 255.0, t.a * 128.0)), vec4<f32>(0.0), vec4<f32>(255.0)));
    return c.r | (c.g << 8u) | (c.b << 16u) | (c.a << 24u);
}

// Texel (x, y) of a 32-bit view (PSMCT32 layout) of a PSMCT16 target.
fn ct16_word(x: u32, y: u32) -> u32 {
    let tbw = max(u.zmap.x, 1u);
    let page = (y / 32u) * tbw + x / 64u;
    let blk = blk32((x / 8u) % 8u, (y / 8u) % 4u);
    let xx = x % 8u;
    let yy = y % 8u;
    let word = (yy / 2u) * 16u + (xx / 2u) * 4u + (yy % 2u) * 2u + xx % 2u;
    let addr = (page * 32u + blk) * 256u + word * 4u;
    return ct16_at(addr) | (ct16_at(addr + 2u) << 16u);
}

fn z16_to_z32(x: u32, y: u32) -> vec3<u32> {
    let tbw = max(u.zmap.x, 1u);
    let page = (y / 64u) * tbw + x / 64u;
    var block = blk16((x / 16u) % 4u, (y / 8u) % 8u);
    if (u.zmap.z != 0u) {
        block = blk16s((x / 16u) % 4u, (y / 8u) % 8u);
    }
    block = block ^ 24u;
    let hw = ((y % 8u) / 2u) * 32u + col16(x % 16u, y % 2u);
    // Byte address relative to the buffer base.
    let addr = (page * 32u + block) * 256u + hw * 2u;
    let half = (addr >> 1u) & 1u;
    let word = (addr >> 2u) & 63u;
    let b = addr >> 8u;
    let zp = b / 32u;
    let zb = (b % 32u) ^ 24u;
    let pos = blk32_pos(zb);
    let dbw = max(u.zmap.y, 1u);
    // Inverse of the PSMCT32 column order.
    let col = word / 16u;
    let r = word % 16u;
    let px = (r / 4u) * 2u + r % 2u;
    let py = col * 2u + (r / 2u) % 2u;
    let ox = (zp % dbw) * 64u + pos.x * 8u + px;
    let oy = (zp / dbw) * 32u + pos.y * 8u + py;
    return vec3<u32>(ox, oy, half);
}

fn texel(tc: vec2<i32>) -> vec4<f32> {
    let sz = vec2<i32>(u.tex.xy);
    let x = wrap(tc.x, sz.x, u.f2.z, i32(u.clampv.x), i32(u.clampv.y));
    let y = wrap(tc.y, sz.y, u.f2.w, i32(u.clampv.z), i32(u.clampv.w));
    let mode = u32(u.tex.w + 0.5);
    if (mode >= 6u && mode <= 9u) {
        let dd = vec2<i32>(textureDimensions(dtex));
        var src = vec2<i32>(x, y);
        var half = 0u;
        if (mode == 9u) {
            let m = z16_to_z32(u32(max(x, 0)), u32(max(y, 0)));
            src = vec2<i32>(i32(m.x), i32(m.y));
            half = m.z;
        }
        let dp = clamp(hr_at(f32(src.x), f32(src.y), u.sc.xy), vec2<i32>(0), dd - 1);
        var z = u32(round(textureLoad(dtex, dp, 0) * exp2(u.texa.w)));
        if (mode == 9u) {
            return expand16((z >> (half * 16u)) & 0xffffu);
        }
        if (mode == 6u) {
            return vec4<f32>(f32(z & 0xffu), f32((z >> 8u) & 0xffu), f32((z >> 16u) & 0xffu), f32(z >> 24u));
        } else if (mode == 7u) {
            return ct24(z);
        }
        return expand16(z & 0xffffu);
    }
    if (mode == 16u) {
        // PSMCT16/16S view of a 32-bit buffer.
        let ux = u32(max(x, 0));
        let uy = u32(max(y, 0));
        let tbw = max(u.zmap.x, 1u);
        let page = (uy / 64u) * tbw + ux / 64u;
        var block = blk16((ux / 16u) % 4u, (uy / 8u) % 8u);
        if (u.zmap.z != 0u) {
            block = blk16s((ux / 16u) % 4u, (uy / 8u) % 8u);
        }
        let hw = ((uy % 8u) / 2u) * 32u + col16(ux % 16u, uy % 2u);
        let addr = (page * 32u + block) * 256u + hw * 2u;
        let w = ct32_at(addr & ~3u);
        return expand16((w >> (((addr >> 1u) & 1u) * 16u)) & 0xffffu);
    }
    if (mode >= 11u) {
        // A 32-bit view of a frame buffer drawn as PSMCT16.
        let w = ct16_word(u32(max(x, 0)), u32(max(y, 0)));
        let sub = mode - 10u;
        if (sub == 1u) {
            return vec4<f32>(f32(w & 0xffu), f32((w >> 8u) & 0xffu), f32((w >> 16u) & 0xffu), f32(w >> 24u));
        } else if (sub == 2u) {
            return ct24(w & 0xffffffu);
        }
        var ix = w >> 24u;
        if (sub == 4u) {
            ix = ix & 0xfu;
        } else if (sub == 5u) {
            ix = ix >> 4u;
        }
        return textureLoad(pal, vec2<i32>(i32(ix), 0), 0) * 255.0;
    }
    return color_at(hr_at(f32(x), f32(y), u.sc.xy), mode);
}

// Colour texel at a pixel of the (possibly upscaled) source texture, for
// modes 0..5.
fn color_at(p0: vec2<i32>, mode: u32) -> vec4<f32> {
    let dims = vec2<i32>(textureDimensions(tex));
    let p = clamp(p0, vec2<i32>(0), dims - 1);
    let t = textureLoad(tex, p, 0);
    if (mode == 0u) {
        return t * 255.0;
    }
    // A frame buffer: rgb/255 and a/128. Blending leaves fractions the GS
    // would have truncated when storing; drop them (the small bias absorbs
    // half-float rounding of stored integers).
    let c = floor(vec4<f32>(clamp(t.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0, clamp(t.a * 128.0, 0.0, 255.0)) + 0.13);
    if (mode == 1u) {
        return c;
    } else if (mode == 2u) {
        let rgb = round(c.rgb);
        let black = rgb.r + rgb.g + rgb.b == 0.0;
        return vec4<f32>(rgb, select(u.texa.x, 0.0, black && u.texa.z > 0.5));
    }
    var idx = u32(round(c.a));
    if (mode == 4u) {
        idx = idx & 0xfu;
    } else if (mode == 5u) {
        idx = idx >> 4u;
    }
    return textureLoad(pal, vec2<i32>(i32(idx), 0), 0) * 255.0;
}

fn expand16(v: u32) -> vec4<f32> {
    let rgb = vec3<f32>(f32((v & 0x1fu) << 3u), f32(((v >> 5u) & 0x1fu) << 3u), f32(((v >> 10u) & 0x1fu) << 3u));
    var a = u.texa.x;
    if ((v & 0x8000u) != 0u) {
        a = u.texa.y;
    } else if (u.texa.z > 0.5 && (v & 0x7fffu) == 0u) {
        a = 0.0;
    }
    return vec4<f32>(rgb, a);
}

fn ct24(v: u32) -> vec4<f32> {
    let rgb = vec3<f32>(f32(v & 0xffu), f32((v >> 8u) & 0xffu), f32((v >> 16u) & 0xffu));
    let a = select(u.texa.x, 0.0, u.texa.z > 0.5 && (v & 0xffffffu) == 0u);
    return vec4<f32>(rgb, a);
}

// Texel at a pixel of an upscaled frame-buffer source: wrapping and
// clamping work on PS2 texels, the pixel inside the texel is kept. `s` is
// the source's scale per axis (any size, not only whole multiples).
fn texel_hr(hc: vec2<i32>, s: vec2<f32>) -> vec4<f32> {
    let n = vec2<i32>(floor((vec2<f32>(hc) + 0.5) / s));
    let sub = hc - vec2<i32>(floor(vec2<f32>(n) * s));
    let sz = vec2<i32>(u.tex.xy);
    let x = wrap(n.x, sz.x, u.f2.z, i32(u.clampv.x), i32(u.clampv.y));
    let y = wrap(n.y, sz.y, u.f2.w, i32(u.clampv.z), i32(u.clampv.w));
    let base = vec2<i32>(floor(vec2<f32>(f32(x), f32(y)) * s));
    return color_at(base + sub, u32(u.tex.w + 0.5));
}

// PS2 texel `n` of an upscaled buffer: the mean of four output pixels
// spread over it.
fn texel_box(n: vec2<f32>, s: vec2<f32>) -> vec4<f32> {
    let a = texel_hr(vec2<i32>(floor((n + vec2<f32>(0.25, 0.25)) * s)), s);
    let b = texel_hr(vec2<i32>(floor((n + vec2<f32>(0.75, 0.25)) * s)), s);
    let c = texel_hr(vec2<i32>(floor((n + vec2<f32>(0.25, 0.75)) * s)), s);
    let d = texel_hr(vec2<i32>(floor((n + vec2<f32>(0.75, 0.75)) * s)), s);
    return (a + b + c + d) * 0.25;
}

// Catmull-Rom weights for the four texels around a sample.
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

// Bicubic (Catmull-Rom) sample of a decoded texture: a PS2-sized picture
// (movie frames) enlarged smoothly but without bilinear's blur.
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

// A one-to-one copy: one texel per GS pixel, one GS pixel per s rendered
// pixels.
fn one_to_one(s: vec2<f32>) -> bool {
    return abs(g_duv.x * s.x - 1.0) < 0.01 && abs(g_duv.w * s.y - 1.0) < 0.01
        && abs(g_duv.y) < 1e-4 && abs(g_duv.z) < 1e-4;
}

// Reads a one-to-one copy by GS pixel: the GS pixel is found from the
// output pixel's own GS pixel, as texture coordinates computed at a
// rendered pixel can land a hair inside the neighbouring texel, and the
// game's format-reinterpreting views put unrelated pixels side by side.
// Each rendered pixel reads the same spot inside its source pixel.
fn one_copy(uv: vec2<f32>, s: vec2<f32>) -> vec4<f32> {
    let og = floor(g_pos / s);
    let lo = ceil(og * s - 0.5);
    let n = max(ceil((og + 1.0) * s - 0.5) - lo, vec2<f32>(1.0));
    g_f = clamp((floor(g_pos) - lo + 0.5) / n, vec2<f32>(0.0), vec2<f32>(0.999));
    // Texture coordinates at the GS pixel's corner, where the GS takes
    // them (the vertex shader moved the geometry by sc.zw when rt.w is
    // 1); the GS works in 1/16 pixel steps, so a hair below a whole
    // texel is float error.
    let at = g_pos / s - u.sc.zw * u.rt.w;
    let uvk = uv + (og - at);
    return texel(vec2<i32>(floor(uvk + 1.0 / 64.0)));
}

fn sample_tex(uv: vec2<f32>) -> vec4<f32> {
    // Frame buffers rendered at a higher resolution are read at that
    // resolution, so copies and post effects keep the detail.
    let mode = u32(u.tex.w + 0.5);
    let s = u.sc.xy;
    // opt.z: a decoded texture replaced by a larger copy (crisp text), read
    // like an upscaled frame buffer but always filtered.
    if (max(s.x, s.y) > 1.001 && ((mode >= 1u && mode <= 5u) || u.opt.z == 1u)) {
        let hp = uv * s;
        if (u.f3.x == 0u && u.opt.z == 0u) {
            // A point-sampled one-to-one copy: the GS reads the texel at
            // each pixel's corner. Reading by rendered pixel put half of a
            // GS pixel's rendered pixels on the neighbouring texel, which in
            // the game's 16-bit shuffles is an unrelated pixel (a grid of
            // lines through the characters' shadows).
            if (one_to_one(s)) {
                return one_copy(uv, s);
            }
            return texel_hr(vec2<i32>(floor(hp)), s);
        }
        if (u.opt.w == 1u) {
            // A filtered reduction (the game's glow and blur chains halve
            // a buffer at a time): filter between PS2 texels, each the mean
            // of the output pixels it covers, as the PS2 sees them. Reading
            // the upscaled texels instead skipped most of them, so the
            // chain stopped blurring and glows came out hard and blocky.
            let qn = uv - 0.5;
            let fq = fract(qn);
            let n = floor(qn);
            let c0 = texel_box(n, s);
            let c1 = texel_box(n + vec2<f32>(1.0, 0.0), s);
            let c2 = texel_box(n + vec2<f32>(0.0, 1.0), s);
            let c3 = texel_box(n + vec2<f32>(1.0, 1.0), s);
            return mix(mix(c0, c1, fq.x), mix(c2, c3, fq.x), fq.y);
        }
        let q = hp - 0.5;
        let f = fract(q);
        let i = vec2<i32>(floor(q));
        let a = texel_hr(i, s);
        let b = texel_hr(i + vec2<i32>(1, 0), s);
        let c = texel_hr(i + vec2<i32>(0, 1), s);
        let d = texel_hr(i + vec2<i32>(1, 1), s);
        return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
    }
    // Format-reinterpreting views of upscaled buffers (depth as a texture,
    // 16-bit views of 32-bit buffers and the reverse), point sampled: read
    // the same spot inside the source pixel, so masks and copies the game
    // builds this way keep the full resolution.
    // Only for one-to-one copies (the game's mask passes), where each
    // output pixel has a source pixel: the GS pixel is found from the
    // output pixel's own GS pixel, as texture coordinates computed at a
    // rendered pixel can land a hair inside the neighbouring texel, and
    // these views put unrelated pixels side by side.
    // Filtered or not: the GS's filtering of a one-to-one copy is at most a
    // half-texel blend, while reading these views at PS2 resolution made
    // masks built this way (the characters' shadows) stair-stepped.
    if (max(s.x, s.y) > 1.001 && mode >= 6u && mode != 10u && one_to_one(s)) {
        return one_copy(uv, s);
    }
    // An 8-bit index view (T8H) of a 16-bit buffer, through the CLUT: the
    // game's depth-of-field mask (depth bits looked up as alpha). It only
    // exists at PS2 resolution, so read point-sampled each mask texel
    // covered a block of output pixels and edges stair-stepped and crawled.
    // Filter the looked-up values between texel centres instead.
    if (max(s.x, s.y) > 1.001 && u.f3.x == 0u && mode == 13u) {
        let q = (floor(uv * s) + 0.5) / s - 0.5;
        let f = fract(q);
        let i = vec2<i32>(floor(q));
        let a = texel(i);
        let b = texel(i + vec2<i32>(1, 0));
        let c = texel(i + vec2<i32>(0, 1));
        let d = texel(i + vec2<i32>(1, 1));
        return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
    }
    // Smooth 2D option: sharp bilinear. Each PS2 texel stays a flat block,
    // and only its border (one output pixel wide) is blended, so upscaled
    // HUD art and text get clean edges without going blurry.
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

@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    var c = i.color;
    // Texture coordinates and their screen derivatives, worked out up front
    // where control flow is still uniform.
    var uv = i.stq.xy;
    if (u.f0.y != 1u) {
        let q = select(i.stq.z, 1.0, i.stq.z == 0.0);
        uv = i.stq.xy / q * u.tex.xy;
    }
    let nuv = uv / max(u.tex.xy, vec2<f32>(1.0));
    let gx = dpdx(nuv);
    let gy = dpdy(nuv);
    g_pos = i.pos.xy;
    g_duv = vec4<f32>(gx * u.tex.xy, gy * u.tex.xy);
    if (u.f0.x == 1u) {
        var t: vec4<f32>;
        if (u.opt.x == 1u) {
            t = textureSampleGrad(tex, smp_repeat, nuv, gx, gy) * 255.0;
        } else if (u.opt.x == 2u) {
            t = textureSampleGrad(tex, smp_clamp, nuv, gx, gy) * 255.0;
        } else {
            t = sample_tex(uv);
        }
        let tfx = u.f0.z;
        let tcc = u.f0.w == 1u;
        var rgb: vec3<f32>;
        var a: f32;
        // The GS multiplies in integers: (T * C) >> 7.
        if (tfx == 0u) { // MODULATE
            rgb = floor(t.rgb * c.rgb / 128.0);
            a = select(c.a, floor(t.a * c.a / 128.0), tcc);
        } else if (tfx == 1u) { // DECAL
            rgb = t.rgb;
            a = select(c.a, t.a, tcc);
        } else if (tfx == 2u) { // HIGHLIGHT
            rgb = floor(t.rgb * c.rgb / 128.0) + c.a;
            a = select(c.a, t.a + c.a, tcc);
        } else { // HIGHLIGHT2
            rgb = floor(t.rgb * c.rgb / 128.0) + c.a;
            a = select(c.a, t.a, tcc);
        }
        c = vec4<f32>(min(rgb, vec3<f32>(255.0)), min(a, 255.0));
    }
    if (u.f1.x == 1u) {
        let f = i.fog;
        c = vec4<f32>(mix(u.fog.rgb, c.rgb, f), c.a);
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
    if (u.msk.y == 1u) {
        var a0 = c.a;
        if (u.f2.y == 1u) {
            a0 = max(a0, 128.0);
        }
        // FBA sets the stored alpha's top bit only; the blend uses As.
        let r = fbmsk_merge(i.pos.xy, vec4<f32>(c.rgb, c.a));
        if (u.f2.y == 1u) {
            return vec4<f32>(r.rgb, max(r.a, a0 / 128.0));
        }
        return r;
    }
    // Source side of the GS blend when C is As or FIX: premultiply here.
    var rgb = c.rgb;
    let csel = u.f3.w;
    if (csel == 0u || csel == 2u) {
        let cv = select(c.a / 128.0, u.fog.w / 128.0, csel == 2u);
        let k = (f32(u.f3.y) - 1.0) * cv + f32(u.f3.z);
        rgb = rgb * abs(k);
    }
    var a = c.a;
    if (u.f2.y == 1u) {
        a = max(a, 128.0);
    }
    // PSMCT16 frame buffer without blending: store what the GS would keep,
    // 5 bits per colour and one alpha bit, so later reads of the raw bits
    // (other formats, palettes) see the same values.
    if (u.zmap.w == 1u && csel == 3u) {
        rgb = floor(clamp(rgb, vec3<f32>(0.0), vec3<f32>(255.0)) / 8.0) * 8.0;
        a = select(0.0, 128.0, a >= 128.0);
    }
    return vec4<f32>(rgb / 255.0, a / 128.0);
}
