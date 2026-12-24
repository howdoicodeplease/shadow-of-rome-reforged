// Realistic blood (sor_native::decal): each splat is a thin box drawn by
// its back faces with no depth test; the scene depth under each pixel is
// turned back into a world point and painted when it lies inside the box
// on a surface facing the splat. The result multiplies the picture (blend
// dst * src): wet blood absorbs the light already on the ground (its
// shadows, ray-traced light and all) and adds a glossy highlight relative
// to it; dry blood is a matte brown stain. Colour only, no depth.
//
// Splats that overlap run together: each pixel is painted once, by the
// first splat of the draw that covers it, for all of them (painted one over
// the other they multiplied down to black).

struct Splat {
    // World point (x, y, z, 1) to S, to T, and to the height over the
    // splat's plane.
    s_row: vec4<f32>,
    t_row: vec4<f32>,
    h_row: vec4<f32>,
    // The texture cell: S min, S max, T min, T max.
    rect: vec4<f32>,
    // x: age (seconds), y: strength (0..1), z: the game's own darkness,
    // w: 1 when it is of `tex2`.
    more: vec4<f32>,
};

struct Params {
    // GS screen point (x, y, z, 1) to world (homogeneous).
    inv_ws: mat4x4<f32>,
    // xy: GS size of the target; zw: XYOFFSET.
    view: vec4<f32>,
    // x: depth scale (buffer value per GS z); yz: pixel shift plus jitter;
    // w: fog scale (GS fog value per GS z).
    misc: vec4<f32>,
    // xyz: the eye (world); w: bits: 1 debug view (box coverage).
    eye: vec4<f32>,
    // xyz: direction to the sun or moon (world, unit); w: 1 when known.
    light: vec4<f32>,
    // rgb: unused; w: sky sheen strength (relative to the ground's light).
    light_col: vec4<f32>,
    // FOGCOL (0..255) and w: fogged.
    fog: vec4<f32>,
    // x: reach above the plane, y: below (world units); z, w: drying
    // starts, ends (seconds).
    tune: vec4<f32>,
    // x: gloss strength, y: bump height (world units), zw: unused.
    tune2: vec4<f32>,
    splats: array<Splat, 64>,
};

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var scene_depth: texture_depth_2d;
// The game's second splat texture.
@group(0) @binding(2) var tex2: texture_2d<f32>;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct VIn {
    @location(0) xy: vec2<f32>,
    // x: which of `splats` this box is.
    @location(1) which: vec2<f32>,
    // The splats that touch it (itself too), 16 bits in each.
    @location(2) near: vec4<f32>,
    @location(3) unused0: vec4<f32>,
    @location(4) unused1: vec4<f32>,
    @location(5) unused2: vec4<f32>,
    @location(6) unused3: vec4<f32>,
};

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) which: u32,
    @location(1) @interpolate(flat) near: vec2<u32>,
};

@vertex
fn vs(v: VIn) -> VOut {
    var o: VOut;
    let xy = v.xy - P.view.zw + P.misc.yz;
    let none = (v.unused0 + v.unused1 + v.unused2 + v.unused3).x * 0.0;
    o.pos = vec4(xy.x / P.view.x * 2.0 - 1.0, 1.0 - xy.y / P.view.y * 2.0, none, 1.0);
    o.which = u32(v.which.x + 0.5);
    let n = vec4<u32>(v.near + 0.5);
    o.near = vec2(n.x | (n.y << 16u), n.z | (n.w << 16u));
    return o;
}

fn alpha_at(uv: vec2<f32>, two: bool) -> f32 {
    if (two) {
        return textureSampleLevel(tex2, samp, uv, 0.0).a;
    }
    return textureSampleLevel(tex, samp, uv, 0.0).a;
}

// The texture's coverage (alpha, 0x80 = full) with a cubic B-spline
// filter from four bilinear taps: the game's small blood texture comes
// out as rounded, liquid shapes instead of texel squares.
fn mask_at(uv: vec2<f32>, two: bool) -> f32 {
    let size = select(vec2<f32>(textureDimensions(tex)), vec2<f32>(textureDimensions(tex2)), two);
    let p = uv * size - 0.5;
    let i = floor(p);
    let f = p - i;
    let f2 = f * f;
    let f3 = f2 * f;
    let w0 = (1.0 - 3.0 * f + 3.0 * f2 - f3) / 6.0;
    let w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    let w2 = (1.0 + 3.0 * f + 3.0 * f2 - 3.0 * f3) / 6.0;
    let w3 = f3 / 6.0;
    let g0 = w0 + w1;
    let g1 = w2 + w3;
    let h0 = (i - 0.5 + w1 / g0) / size;
    let h1 = (i + 1.5 + w3 / g1) / size;
    let a00 = alpha_at(vec2(h0.x, h0.y), two);
    let a10 = alpha_at(vec2(h1.x, h0.y), two);
    let a01 = alpha_at(vec2(h0.x, h1.y), two);
    let a11 = alpha_at(vec2(h1.x, h1.y), two);
    let a = g0.y * (g0.x * a00 + g1.x * a10) + g1.y * (g0.x * a01 + g1.x * a11);
    return clamp(a * 255.0 / 128.0, 0.0, 1.0);
}

// The game's splat textures are drawn for 256 texels a side.
const TEXEL: f32 = 1.0 / 256.0;

fn coverage(uv: vec2<f32>, r: vec4<f32>, two: bool) -> f32 {
    let q = clamp(uv, r.xz + TEXEL, r.yw - TEXEL);
    return min(alpha_at(q, two) * 255.0 / 128.0, 1.0);
}

// How much blood lies at `uv` of a splat. The game paints a splat as a
// cloud of small dots; up close it looked like beads. The dots' density
// around the point (two rings) joins them into a pool where they are
// close, and leaves the drops at the rim on their own.
// x: that, with the drops' own edges; y: the density alone (how deep the
// pool is: no steps from the painted dots in it).
// `far` 0..1: the dots are finer than the pixels (far off, or seen along
// the ground). Only their density counts then: picked out one by one they
// broke the pool into slices that crawled as the camera moved.
fn amount(uv: vec2<f32>, r: vec4<f32>, two: bool, far: f32) -> vec2<f32> {
    var wide = coverage(uv, r, two) * 0.16;
    for (var k = 0; k < 6; k++) {
        let a = f32(k) * 1.0471976;
        let d = vec2(cos(a), sin(a));
        wide += coverage(uv + d * TEXEL * 2.2, r, two) * 0.085;
        wide += coverage(uv + vec2(-d.y, d.x) * TEXEL * 4.6, r, two) * 0.055;
    }
    return vec2(clamp(mix(mask_at(uv, two), wide, far) * 0.5 + wide * 0.85, 0.0, 1.0), wide);
}

fn hash2(p: vec2<f32>) -> vec2<f32> {
    let q = fract(p * vec2(0.1031, 0.1030) + vec2(0.71, 0.113));
    let k = q + dot(q, q.yx + 33.33);
    return fract((k.xx + k.yx) * k.yy * vec2(1.0, 1.7));
}

// Smooth noise, -1..1, two channels.
fn wobble(p: vec2<f32>) -> vec2<f32> {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash2(i), hash2(i + vec2(1.0, 0.0)), u.x);
    let b = mix(hash2(i + vec2(0.0, 1.0)), hash2(i + vec2(1.0, 1.0)), u.x);
    return mix(a, b, u.y) * 2.0 - 1.0;
}

const PI: f32 = 3.14159265;

@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    // The world point under this pixel (everything that takes derivatives
    // comes first, while every pixel of the quad still runs).
    let dims = vec2<i32>(textureDimensions(scene_depth));
    let pix = clamp(vec2<i32>(i.pos.xy), vec2(0), dims - 1);
    let d = textureLoad(scene_depth, pix, 0);
    let g = i.pos.xy / vec2<f32>(dims) * P.view.xy + P.view.zw - P.misc.yz;
    let zg = d / max(P.misc.x, 1e-20);
    let hw = P.inv_ws * vec4(g, zg, 1.0);
    let w = hw.xyz / select(hw.w, 1e-20, abs(hw.w) < 1e-20);
    let p1 = vec4(w, 1.0);
    let n = P.splats[i.which].h_row.xyz;
    let dpx = dpdx(w);
    let dpy = dpdy(w);

    // A pixel's length on the ground, in texels of the splat, and from it
    // how far the drops are too fine to be told apart. (The shorter side:
    // the other may reach over the edge of something in front.)
    let slant = max(abs(dot(n, normalize(P.eye.xyz - w))), 0.04);
    let print = min(length(dpx), length(dpy)) / slant * length(P.splats[i.which].s_row.xyz) / TEXEL;
    let far = smoothstep(0.7, 2.2, print);

    // All the splats here as one: their amounts run together (a soft
    // maximum), the rest is their mean, weighted by amount.
    let ragged = (wobble(w.xz * 0.45) * 0.6 + wobble(w.xz * 1.3) * 0.3) * TEXEL * (1.0 - far);
    var first = 64u;
    var sum = 0.0;
    var deep = 0.0;
    var mean = vec4(0.0);
    for (var half = 0u; half < 2u; half++) {
        var bits = i.near[half];
        while (bits != 0u) {
            let b = firstTrailingBit(bits);
            bits &= bits - 1u;
            let j = b + 32u * half;
            let c = P.splats[j];
            let uv = vec2(dot(c.s_row, p1), dot(c.t_row, p1));
            let h = dot(c.h_row, p1);
            let reach = select(P.tune.y, P.tune.x, h > 0.0);
            if (uv.x <= c.rect.x || uv.x >= c.rect.y || uv.y <= c.rect.z || uv.y >= c.rect.w || abs(h) >= reach) {
                continue;
            }
            first = min(first, j);
            // Nothing at the cell's border, so its square never shows.
            let e = min(min(uv.x - c.rect.x, c.rect.y - uv.x), min(uv.y - c.rect.z, c.rect.w - uv.y));
            let inside = (1.0 - smoothstep(reach * 0.6, reach, abs(h))) * smoothstep(0.5, 2.5, e / TEXEL);
            let a = amount(uv + ragged, c.rect, c.more.w > 0.5, far) * inside;
            let k = a.x * a.x * a.x;
            sum += k;
            deep += a.y;
            mean += k * vec4(c.more.xyz, 1.0);
        }
    }
    let m = pow(sum, 1.0 / 3.0);
    let more = mean / max(mean.w, 1e-9);
    // Liquid edge: a smooth threshold, one pixel wide whatever the distance.
    let fw = max(fwidth(m), 1e-4);
    let thr = 0.33;
    let edge = smoothstep(thr - fw, thr + fw, m);
    // Thickness: a thin film at the rim, deeper where the blood is dense
    // or splats lie together; uneven, as sand and stone take it up.
    let rim = smoothstep(thr, thr + 0.22, m);
    let hgt = rim * (1.0 - exp(-deep * 2.6)) * (0.9 + 0.1 * (1.0 - far) * wobble(w.xz * 0.8).x);
    let dhx = dpdx(hgt);
    let dhy = dpdy(hgt);

    // On a surface that faces the splat.
    var ns = cross(dpx, dpy);
    let nl = length(ns);
    ns = select(n, ns / nl, nl > 1e-12);
    if (dot(ns, P.eye.xyz - w) < 0.0) {
        ns = -ns;
    }
    let facing = smoothstep(0.35, 0.75, dot(ns, n));
    let fresh = d > 0.0 && first == i.which;
    let cov = select(0.0, edge * facing * more.y, fresh);

    if ((u32(P.eye.w) & 1u) != 0u) {
        // Debug: the box's pixels green, the splat red.
        return vec4(select(vec3(0.6, 1.0, 0.6), vec3(1.0, 0.2, 0.2), cov > 0.01), 1.0);
    }
    if (cov <= 0.002) {
        discard;
    }

    // Wet to dry.
    let dry = smoothstep(P.tune.z, P.tune.w, more.x);
    let wet = 1.0 - dry;
    // What the blood lets through of the light on the ground under it:
    // a film at the rim, a deep red pool in the middle.
    let wet_thin = vec3(0.50, 0.075, 0.055);
    let wet_thick = vec3(0.24, 0.016, 0.014);
    let dry_thin = vec3(0.56, 0.36, 0.27);
    let dry_thick = vec3(0.24, 0.105, 0.075);
    let thick = hgt * more.z;
    let tint = mix(mix(dry_thin, dry_thick, thick), mix(wet_thin, wet_thick, thick), wet);
    var x = mix(vec3(1.0), tint, cov);

    // Gloss (wet only): the surface's bumps from the pooled thickness
    // (surface gradient), a sharp highlight of the sun or moon and a sky
    // sheen at grazing angles, relative to the light the ground already
    // has (so it stays dark in shadow). Drops finer than the pixels have no
    // bumps of their own: a glint on each rim jumped from drop to drop with
    // every move of the camera. Their shine is one broad, soft one.
    let bump = P.tune2.y * (1.0 - far) * (1.0 - far);
    let r1 = cross(dpy, n);
    let r2 = cross(n, dpx);
    let det = dot(dpx, r1);
    let grad = sign(det) * (dhx * r1 + dhy * r2) * bump;
    var nb = abs(det) * n - grad;
    let nbl = length(nb);
    nb = select(n, nb / nbl, nbl > 1e-12);
    let v = normalize(P.eye.xyz - w);
    let nov = max(dot(nb, v), 0.02);
    let f_v = 0.02 + 0.98 * pow(1.0 - nov, 5.0);
    var gloss = f_v * P.light_col.w;
    if (P.light.w > 0.0) {
        let l = P.light.xyz;
        let nol = max(dot(nb, l), 0.0);
        let ngl = max(dot(ns, l), 0.25);
        let hv = normalize(l + v);
        let noh = max(dot(nb, hv), 0.0);
        let voh = max(dot(v, hv), 0.0);
        let soft = mix(0.14, 0.4, far);
        let a = soft * soft;
        let dd = noh * noh * (a - 1.0) + 1.0;
        let dist = a / (PI * dd * dd);
        let fr = 0.02 + 0.98 * pow(1.0 - voh, 5.0);
        let spec = dist * fr * 0.25 / max(nol * nov, 0.05) * nol;
        // Relative to the ground's own diffuse light from it (albedo
        // ~0.6, lit at the ground's own angle).
        gloss += min(spec * PI / (0.6 * ngl), mix(3.0, 0.8, far));
    }
    let core = cov * hgt * hgt;
    x += vec3(gloss * P.tune2.x * wet * core);

    // GS fog: the stain fades with the ground into FOGCOL.
    if (P.fog.w != 0.0) {
        let f = clamp(P.misc.w * zg, 0.0, 255.0) / 255.0;
        x = mix(vec3(1.0), x, f);
    }
    return vec4(x, 1.0);
}
