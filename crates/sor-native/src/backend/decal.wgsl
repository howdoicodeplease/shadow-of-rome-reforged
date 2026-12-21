// Realistic blood (sor_native::decal): each splat is a thin box drawn by
// its back faces with no depth test; the scene depth under each pixel is
// turned back into a world point and painted when it lies inside the box
// on a surface facing the splat. The result multiplies the picture (blend
// dst * src): wet blood absorbs the light already on the ground (its
// shadows, ray-traced light and all) and adds a glossy highlight relative
// to it; dry blood is a matte brown stain. Colour only, no depth.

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
};

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var scene_depth: texture_depth_2d;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct VIn {
    @location(0) xy: vec2<f32>,
    @location(1) age_alpha: vec2<f32>,
    @location(2) s_row: vec4<f32>,
    @location(3) t_row: vec4<f32>,
    @location(4) h_row: vec4<f32>,
    @location(5) rect: vec4<f32>,
    @location(6) rgba: vec4<f32>, // unorm8x4: 0..1 of 0..255
};

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) age_alpha: vec2<f32>,
    @location(1) @interpolate(flat) s_row: vec4<f32>,
    @location(2) @interpolate(flat) t_row: vec4<f32>,
    @location(3) @interpolate(flat) h_row: vec4<f32>,
    @location(4) @interpolate(flat) rect: vec4<f32>,
    @location(5) @interpolate(flat) rgba: vec4<f32>,
};

@vertex
fn vs(v: VIn) -> VOut {
    var o: VOut;
    let xy = v.xy - P.view.zw + P.misc.yz;
    o.pos = vec4(xy.x / P.view.x * 2.0 - 1.0, 1.0 - xy.y / P.view.y * 2.0, 0.0, 1.0);
    o.age_alpha = v.age_alpha;
    o.s_row = v.s_row;
    o.t_row = v.t_row;
    o.h_row = v.h_row;
    o.rect = v.rect;
    o.rgba = v.rgba;
    return o;
}

// The texture's coverage (alpha, 0x80 = full) with a cubic B-spline
// filter from four bilinear taps: the game's small blood texture comes
// out as rounded, liquid shapes instead of texel squares.
fn mask_at(uv: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(tex));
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
    let a00 = textureSampleLevel(tex, samp, vec2(h0.x, h0.y), 0.0).a;
    let a10 = textureSampleLevel(tex, samp, vec2(h1.x, h0.y), 0.0).a;
    let a01 = textureSampleLevel(tex, samp, vec2(h0.x, h1.y), 0.0).a;
    let a11 = textureSampleLevel(tex, samp, vec2(h1.x, h1.y), 0.0).a;
    let a = g0.y * (g0.x * a00 + g1.x * a10) + g1.y * (g0.x * a01 + g1.x * a11);
    return clamp(a * 255.0 / 128.0, 0.0, 1.0);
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
    let s = dot(i.s_row, p1);
    let t = dot(i.t_row, p1);
    let h = dot(i.h_row, p1);
    let n = i.h_row.xyz;
    let dpx = dpdx(w);
    let dpy = dpdy(w);
    let m = mask_at(vec2(s, t));
    // Liquid edge: a smooth threshold on the filtered coverage, one pixel
    // wide whatever the distance.
    let fw = max(fwidth(m), 1e-4);
    let thr = 0.22;
    let edge = smoothstep(thr - fw, thr + fw, m);
    // Thickness: thin at the rim, pooled in the middle.
    let lin = clamp((m - thr) / (0.9 - thr), 0.0, 1.0);
    let hgt = 1.0 - (1.0 - lin) * (1.0 - lin);
    let dhx = dpdx(hgt);
    let dhy = dpdy(hgt);

    // Inside the box, on a surface that faces the splat.
    let r = i.rect;
    let tex_size = vec2<f32>(textureDimensions(tex));
    let inset = 0.75 / tex_size;
    let in_rect = s > r.x + inset.x && s < r.y - inset.x && t > r.z + inset.y && t < r.w - inset.y;
    var ns = cross(dpx, dpy);
    let nl = length(ns);
    ns = select(n, ns / nl, nl > 1e-12);
    if (dot(ns, P.eye.xyz - w) < 0.0) {
        ns = -ns;
    }
    let facing = smoothstep(0.35, 0.75, dot(ns, n));
    let reach = select(P.tune.y, P.tune.x, h > 0.0);
    let inside = 1.0 - smoothstep(reach * 0.6, reach, abs(h));
    let fresh = d > 0.0 && in_rect;
    var cov = select(0.0, edge * facing * inside * i.age_alpha.y, fresh);

    if ((u32(P.eye.w) & 1u) != 0u) {
        // Debug: the box's pixels green, the splat red.
        return vec4(select(vec3(0.6, 1.0, 0.6), vec3(1.0, 0.2, 0.2), cov > 0.01), 1.0);
    }
    if (cov <= 0.002) {
        discard;
    }

    // Wet to dry.
    let dry = smoothstep(P.tune.z, P.tune.w, i.age_alpha.x);
    let wet = 1.0 - dry;
    // The game's own darkness of this splat (its vertex colour, around
    // 57/6/0 for fresh blood): older or fainter splats keep theirs.
    let dark = clamp(i.rgba.r * 255.0 / 57.0, 0.55, 1.2);
    // What the blood lets through of the light on the ground under it:
    // a film at the rim, a deep red pool in the middle.
    let wet_thin = vec3(0.42, 0.045, 0.035);
    let wet_thick = vec3(0.13, 0.006, 0.005);
    let dry_thin = vec3(0.55, 0.36, 0.27);
    let dry_thick = vec3(0.20, 0.085, 0.055);
    let thick = hgt * dark;
    let tint = mix(mix(dry_thin, dry_thick, thick), mix(wet_thin, wet_thick, thick), wet);
    var x = mix(vec3(1.0), tint, cov);

    // Gloss (wet only): the surface's bumps from the pooled thickness
    // (surface gradient), a sharp highlight of the sun or moon and a sky
    // sheen at grazing angles, relative to the light the ground already
    // has (so it stays dark in shadow).
    let bump = P.tune2.y;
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
        let a = 0.09 * 0.09;
        let dd = noh * noh * (a - 1.0) + 1.0;
        let dist = a / (PI * dd * dd);
        let fr = 0.02 + 0.98 * pow(1.0 - voh, 5.0);
        let spec = dist * fr * 0.25 / max(nol * nov, 0.05) * nol;
        // Relative to the ground's own diffuse light from it (albedo
        // ~0.6, lit at the ground's own angle).
        gloss += min(spec * PI / (0.6 * ngl), 12.0);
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
