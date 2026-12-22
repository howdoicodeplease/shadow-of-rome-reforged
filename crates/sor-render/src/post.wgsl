// The native post chain: modern versions of the game's full-screen effects,
// run at the internal resolution on the scene alone (the HUD and menus are
// in their own layer and are laid over afterwards). See `post.rs`.

struct P {
    // Size of the texture being read, and 1/size.
    src_size: vec2<f32>,
    src_texel: vec2<f32>,
    // Bloom: threshold, soft knee, strength, unused.
    bloom: vec4<f32>,
    // Edge smoothing strength, grain strength, grade on (0/1), frame number.
    misc: vec4<f32>,
};

@group(0) @binding(0) var<uniform> p: P;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var lin: sampler;
// The scene (final pass): `src` is the smallest bloom level there.
@group(0) @binding(3) var scene: texture_2d<f32>;
// The colour grade: 256x1, entry i = the game's curve at i/255.
@group(0) @binding(4) var lut: texture_2d<f32>;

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

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

fn at(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(src, lin, uv, 0.0).rgb;
}

// ---- Edge smoothing: FXAA (quality preset 12-like), full resolution. ----

@fragment
fn fs_aa(i: VOut) -> @location(0) vec4<f32> {
    let t = p.src_texel;
    let uv = i.uv;
    let c = at(uv);
    let lm = luma(c);
    let ln = luma(at(uv + vec2<f32>(0.0, -t.y)));
    let ls = luma(at(uv + vec2<f32>(0.0, t.y)));
    let lw = luma(at(uv + vec2<f32>(-t.x, 0.0)));
    let le = luma(at(uv + vec2<f32>(t.x, 0.0)));
    let lo = min(lm, min(min(ln, ls), min(lw, le)));
    let hi = max(lm, max(max(ln, ls), max(lw, le)));
    let range = hi - lo;
    if range < max(0.0312, hi * 0.125) {
        return vec4<f32>(c, 1.0);
    }
    let lnw = luma(at(uv + vec2<f32>(-t.x, -t.y)));
    let lne = luma(at(uv + vec2<f32>(t.x, -t.y)));
    let lsw = luma(at(uv + vec2<f32>(-t.x, t.y)));
    let lse = luma(at(uv + vec2<f32>(t.x, t.y)));
    // Sub-pixel blend amount.
    let avg = (2.0 * (ln + ls + lw + le) + lnw + lne + lsw + lse) / 12.0;
    let sub0 = clamp(abs(avg - lm) / range, 0.0, 1.0);
    let sub1 = (-2.0 * sub0 + 3.0) * sub0 * sub0;
    let sub = sub1 * sub1 * 0.75;
    // Edge direction.
    let eh = abs(lnw + lne - 2.0 * ln) + 2.0 * abs(lw + le - 2.0 * lm) + abs(lsw + lse - 2.0 * ls);
    let ev = abs(lnw + lsw - 2.0 * lw) + 2.0 * abs(ln + ls - 2.0 * lm) + abs(lne + lse - 2.0 * le);
    let horiz = eh >= ev;
    var step = select(t.x, t.y, horiz);
    let l1 = select(lw, ln, horiz);
    let l2 = select(le, ls, horiz);
    let g1 = abs(l1 - lm);
    let g2 = abs(l2 - lm);
    var ledge = 0.0;
    var grad = 0.0;
    if g1 >= g2 {
        step = -step;
        ledge = 0.5 * (l1 + lm);
        grad = g1;
    } else {
        ledge = 0.5 * (l2 + lm);
        grad = g2;
    }
    var e_uv = uv;
    if horiz {
        e_uv.y += step * 0.5;
    } else {
        e_uv.x += step * 0.5;
    }
    let dir = select(vec2<f32>(0.0, t.y), vec2<f32>(t.x, 0.0), horiz);
    let scale = grad * 0.25;
    // Walk along the edge both ways.
    var p1 = e_uv - dir;
    var p2 = e_uv + dir;
    var d1 = luma(at(p1)) - ledge;
    var d2 = luma(at(p2)) - ledge;
    var done1 = abs(d1) >= scale;
    var done2 = abs(d2) >= scale;
    let steps = array<f32, 10>(1.0, 1.0, 1.0, 1.5, 2.0, 2.0, 2.0, 2.0, 4.0, 8.0);
    for (var k = 0; k < 10; k++) {
        if done1 && done2 {
            break;
        }
        if !done1 {
            p1 -= dir * steps[k];
            d1 = luma(at(p1)) - ledge;
            done1 = abs(d1) >= scale;
        }
        if !done2 {
            p2 += dir * steps[k];
            d2 = luma(at(p2)) - ledge;
            done2 = abs(d2) >= scale;
        }
    }
    let dist1 = select(uv.y - p1.y, uv.x - p1.x, horiz);
    let dist2 = select(p2.y - uv.y, p2.x - uv.x, horiz);
    let near1 = dist1 < dist2;
    let dmin = min(dist1, dist2);
    let span = dist1 + dist2;
    let below = lm - ledge < 0.0;
    let right = select(d2, d1, near1) < 0.0;
    var off = 0.0;
    if right != below {
        off = -dmin / span + 0.5;
    }
    let amount = max(off, sub) * p.misc.x;
    var f_uv = uv;
    if horiz {
        f_uv.y += amount * step;
    } else {
        f_uv.x += amount * step;
    }
    return vec4<f32>(at(f_uv), 1.0);
}

// ---- Bloom: bright parts, down a mip chain and back up (13-tap down, ----
// ---- 9-tap tent up), added to the scene in the final pass.            ----

fn down13(uv: vec2<f32>) -> vec3<f32> {
    let t = p.src_texel;
    let a = at(uv + t * vec2<f32>(-2.0, -2.0));
    let b = at(uv + t * vec2<f32>(0.0, -2.0));
    let c = at(uv + t * vec2<f32>(2.0, -2.0));
    let d = at(uv + t * vec2<f32>(-2.0, 0.0));
    let e = at(uv);
    let f = at(uv + t * vec2<f32>(2.0, 0.0));
    let g = at(uv + t * vec2<f32>(-2.0, 2.0));
    let h = at(uv + t * vec2<f32>(0.0, 2.0));
    let ii = at(uv + t * vec2<f32>(2.0, 2.0));
    let j = at(uv + t * vec2<f32>(-1.0, -1.0));
    let k = at(uv + t * vec2<f32>(1.0, -1.0));
    let l = at(uv + t * vec2<f32>(-1.0, 1.0));
    let m = at(uv + t * vec2<f32>(1.0, 1.0));
    return e * 0.125 + (a + c + g + ii) * 0.03125 + (b + d + f + h) * 0.0625 + (j + k + l + m) * 0.125;
}

// First level: the scene's bright parts (soft-knee threshold).
@fragment
fn fs_bright(i: VOut) -> @location(0) vec4<f32> {
    let c = down13(i.uv);
    let br = max(c.r, max(c.g, c.b));
    let th = p.bloom.x;
    let knee = th * p.bloom.y;
    var soft = clamp(br - th + knee, 0.0, 2.0 * knee);
    soft = soft * soft / (4.0 * knee + 1e-4);
    let w = max(soft, br - th) / max(br, 1e-4);
    return vec4<f32>(c * w, 1.0);
}

@fragment
fn fs_down(i: VOut) -> @location(0) vec4<f32> {
    return vec4<f32>(down13(i.uv), 1.0);
}

// Up one level, added onto the larger level (additive blend).
@fragment
fn fs_up(i: VOut) -> @location(0) vec4<f32> {
    let t = p.src_texel;
    let uv = i.uv;
    var s = at(uv) * 4.0;
    s += (at(uv + vec2<f32>(-t.x, 0.0)) + at(uv + vec2<f32>(t.x, 0.0)) + at(uv + vec2<f32>(0.0, -t.y)) + at(uv + vec2<f32>(0.0, t.y))) * 2.0;
    s += at(uv + vec2<f32>(-t.x, -t.y)) + at(uv + vec2<f32>(t.x, -t.y)) + at(uv + vec2<f32>(-t.x, t.y)) + at(uv + vec2<f32>(t.x, t.y));
    return vec4<f32>(s / 16.0, 1.0);
}

// ---- Final: scene + bloom, colour grade, film grain. ----

fn hash(q: vec3<u32>) -> f32 {
    var v = q.x * 1664525u + q.y * 1013904223u + q.z * 2654435761u;
    v ^= v >> 16u;
    v *= 0x7feb352du;
    v ^= v >> 15u;
    v *= 0x846ca68bu;
    v ^= v >> 16u;
    return f32(v) / 4294967295.0;
}

fn grade(c: vec3<f32>) -> vec3<f32> {
    // The game's curve per channel, read between entries.
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0;
    let i0 = vec3<i32>(floor(x));
    let i1 = min(i0 + 1, vec3<i32>(255));
    let f = x - floor(x);
    let r = mix(textureLoad(lut, vec2<i32>(i0.r, 0), 0).r, textureLoad(lut, vec2<i32>(i1.r, 0), 0).r, f.r);
    let g = mix(textureLoad(lut, vec2<i32>(i0.g, 0), 0).g, textureLoad(lut, vec2<i32>(i1.g, 0), 0).g, f.g);
    let b = mix(textureLoad(lut, vec2<i32>(i0.b, 0), 0).b, textureLoad(lut, vec2<i32>(i1.b, 0), 0).b, f.b);
    return vec3<f32>(r, g, b);
}

@fragment
fn fs_final(i: VOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.pos.xy);
    let s = textureLoad(scene, px, 0);
    var c = s.rgb;
    if p.bloom.z > 0.0 {
        c += textureSampleLevel(src, lin, i.uv, 0.0).rgb * p.bloom.z;
    }
    // The game's targets hold 0..1 (the GS clamps); keep that range.
    c = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    if p.misc.z > 0.0 {
        c = grade(c);
    }
    if p.misc.y > 0.0 {
        // Grains of one size on every screen (900 of them down the picture),
        // soft-edged: single texels at 4K are too fine to see.
        let g = vec2<f32>(px) / max(p.src_size.y / 900.0, 1.0);
        let b = floor(g);
        let f = g - b;
        let q = vec2<u32>(b);
        let t = u32(p.misc.w);
        let n = (mix(
            mix(hash(vec3<u32>(q, t)), hash(vec3<u32>(q + vec2<u32>(1u, 0u), t)), f.x),
            mix(hash(vec3<u32>(q + vec2<u32>(0u, 1u), t)), hash(vec3<u32>(q + vec2<u32>(1u, 1u), t)), f.x),
            f.y,
        ) - 0.5) * 1.4;
        // Stronger in the mid-tones and shadows, as film is.
        let l = luma(c);
        let w = mix(1.0, 0.4, l * l);
        c = clamp(c + vec3<f32>(n * p.misc.y * w), vec3<f32>(0.0), vec3<f32>(1.0));
    }
    return vec4<f32>(c, s.a);
}
