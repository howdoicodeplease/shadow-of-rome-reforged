// Per-pixel material shading for native level geometry (floors, walls,
// props in the stage): appended to `stage.wgsl` (same vertex stage,
// `VOut`, `P`, `tex`, `parallax`, `eye_object`) as the fragment entry
// `fs_material`. Used only for MODULATE draws whose texture has pack maps
// (sor-matgen's `_normal _roughness _metal _ao`) when materials are on;
// every other draw keeps `fs`.
//
// Levels are prelit: the vertex colour already holds the game's baked
// light, and there is no light direction. So the flat surface keeps
// exactly that light, and the maps only add what it lacks:
// - bumps: the mapped normal against a soft key light from above the
//   view (the direction that goes up on screen, tilted toward the eye),
//   as a ratio to the flat normal's, so a flat map changes nothing;
// - cavity AO from the pack;
// - GGX specular from that key light, as bright as the baked light there
//   (dark corners do not shine), tinted by the texture on metals.
// Fog, alpha and the alpha test follow `shade` exactly.

struct MatParams {
    // xyz unused for levels (the eye comes from `eye_object`).
    eye: vec4<f32>,
    // x: specular strength, y: subsurface (unused here), z: normal
    // strength, w: AO strength.
    tune: vec4<f32>,
    // Model-only switches (eye gloss, sweat); unused for levels.
    extra: vec4<f32>,
};

@group(2) @binding(0) var<uniform> M: MatParams;
// rgb: tangent-space normal (+y along +v), a unused.
@group(2) @binding(1) var nmap: texture_2d<f32>;
// r: roughness, g: metal, b: AO, a: subsurface.
@group(2) @binding(2) var rmas: texture_2d<f32>;
@group(2) @binding(3) var msamp: sampler;

// Specular anti-aliasing: the material normal maps' bumps are much finer
// than a pixel far away, and a sharp highlight on them sparkled (distant
// walls and floors flickered). The highlight widens by how much the
// mapped normal varies across the pixel (its screen derivatives,
// Tokuyoshi-Kaplanyan) and by how short the mip-filtered normal is
// (Toksvig). `kern`: half the summed squared derivatives of the mapped
// tangent-space normal. Returns the GGX alpha (roughness squared).
fn spec_aa_alpha(rough: f32, tn: vec3<f32>, kern: f32) -> f32 {
    let a = rough * rough;
    let l = length(tn);
    let tok = min(clamp((1.0 - l) / max(l, 1e-3), 0.0, 1.0), 0.5);
    return sqrt(clamp(a * a + min(2.0 * kern, 0.18) + tok, 0.0, 1.0));
}

fn stage_ggx(n_dot_h: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / max(3.14159265 * d * d, 1e-6);
}

fn stage_smith(n_dot_l: f32, n_dot_v: f32, a: f32) -> f32 {
    let k = a * 0.5;
    return 0.25 / max((n_dot_l * (1.0 - k) + k) * (n_dot_v * (1.0 - k) + k), 1e-4);
}

fn material_shade(i: VOut) -> vec4<f32> {
    var c = vertex_light(i);
    let q = i.stq.z;
    var uv0 = i.stq.xy / q;
    let du1 = dpdx(uv0);
    let du2 = dpdy(uv0);
    let ground = (P.flags.x & (HIDE_U | HIDE_V | OVERLAY)) != 0u;
    var shows = 1.0;
    if (ground) {
        let g = ground_uv(uv0, du1, du2);
        uv0 = g.xy;
        shows = overlay_alpha(c.a, g.z);
    }
    let p = i.pq / q;
    let dp1 = dpdx(p);
    let dp2 = dpdy(p);

    // The colour exactly as `shade` samples it (parallax included).
    var uv = uv0;
    var t: vec4<f32>;
    if (P.jitter.w > 0.0) {
        let r = parallax(i, uv0, du1, du2);
        uv = r.xy;
        t = textureSampleGrad(tex, samp, uv, du1, du2) * 255.0;
        t = vec4(t.rgb * mix(0.78, 1.0, r.z), 128.0);
    } else if (ground) {
        t = textureSampleGrad(tex, samp, uv0, du1, du2) * 255.0;
    } else {
        t = textureSample(tex, samp, uv0) * 255.0;
    }
    let tn = textureSampleGrad(nmap, msamp, uv, du1, du2).xyz * 2.0 - 1.0;
    let tnk = tn * vec3(M.tune.z, M.tune.z, 1.0);
    let tn_kern = 0.5 * (dot(dpdx(tnk), dpdx(tnk)) + dot(dpdy(tnk), dpdy(tnk)));
    let m = textureSampleGrad(rmas, msamp, uv, du1, du2);

    // Flat normal toward the eye, view direction, key light.
    let e = eye_object();
    var n = cross(dp1, dp2);
    let nl = length(n);
    let v = e.xyz - p;
    let vl = length(v);
    let s = P.ws * vec4(p, 1.0);
    let gy = vec3(P.ws[0].y, P.ws[1].y, P.ws[2].y);
    let gw = vec3(P.ws[0].w, P.ws[1].w, P.ws[2].w);
    // Screen y grows downward: up on screen is minus its gradient.
    var up = -(gy - gw * (s.y / s.w));
    let ul = length(up);
    let ok = e.w != 0.0 && nl > 1e-20 && vl > 1e-6 && ul > 1e-20 && s.w > 0.0;

    var factor = 1.0;
    var spec = vec3(0.0);
    if (ok) {
        n = n / nl;
        let vn = v / vl;
        if (dot(n, vn) < 0.0) {
            n = -n;
        }
        let l = normalize(up / ul + 0.5 * vn);
        // Cotangent frame (no tangents in level meshes).
        let dp2perp = cross(dp2, n);
        let dp1perp = cross(n, dp1);
        let tt = dp2perp * du1.x + dp1perp * du2.x;
        let bb = dp2perp * du1.y + dp1perp * du2.y;
        let inv = inverseSqrt(max(max(dot(tt, tt), dot(bb, bb)), 1e-20));
        let k = M.tune.z;
        var nm = n;
        let mapped = tt * inv * tn.x * k + bb * inv * tn.y * k + n * max(tn.z, 0.05);
        if (dot(mapped, mapped) > 1e-8) {
            nm = normalize(mapped);
        }
        let bump = clamp((0.4 + 0.6 * max(dot(nm, l), 0.0)) / (0.4 + 0.6 * max(dot(n, l), 0.0)), 0.6, 1.5);
        let ao = mix(1.0, m.b, M.tune.w);
        let metal = m.g;
        factor = bump * ao * (1.0 - 0.35 * metal);
        let rough = clamp(m.r, 0.08, 1.0);
        let a = spec_aa_alpha(rough, tn, tn_kern);
        let n_dot_l = dot(nm, l);
        if (n_dot_l > 0.0) {
            let h = normalize(l + vn);
            let n_dot_v = max(dot(nm, vn), 1e-4);
            let v_dot_h = max(dot(vn, h), 0.0);
            let f0 = mix(vec3(0.04), t.rgb / 255.0, metal);
            let f = f0 + (vec3(1.0) - f0) * pow(1.0 - v_dot_h, 5.0);
            spec = f * (stage_ggx(max(dot(nm, h), 0.0), a) * stage_smith(n_dot_l, n_dot_v, a) * n_dot_l * ao);
        }
    }

    // MODULATE (the only function this entry is used with), then the
    // key light's highlight in the baked light's colour.
    let rgb = min(t.rgb * c.rgb / 128.0 * factor + spec * c.rgb * (M.tune.x * 0.5 * 255.0 / 128.0), vec3(255.0));
    var a = c.a;
    if (P.flags.w != 0u) { a = min(t.a * c.a / 128.0, 255.0); }
    c = vec4(rgb, a);
    if (P.fog.w != 0.0 && i.no_fog == 0u) {
        // Full precision, as stage.wgsl (no PS2 8-bit steps).
        let f = clamp(i.fog, 0.0, 255.0);
        c = vec4((f * c.rgb + (255.0 - f) * P.fog.rgb) / 255.0, c.a);
    }
    if (P.misc.z >= 0.0 && c.a < P.misc.z) {
        discard;
    }
    if (P.misc.z <= -2.0 && c.a >= -2.0 - P.misc.z) {
        discard;
    }
    if ((P.flags.x & OVERLAY) != 0u) {
        return vec4(c.rgb / 255.0, shows);
    }
    return vec4(c.rgb / 255.0, c.a / 128.0);
}

@fragment
fn fs_material(i: VOut) -> @location(0) vec4<f32> {
    return material_shade(i);
}

// With a motion-vector target (anti-aliasing, upscalers, motion blur).
@fragment
fn fs_material_mv(i: VOut) -> MvOut {
    var o: MvOut;
    o.color = material_shade(i);
    o.motion = moved(i);
    return o;
}
