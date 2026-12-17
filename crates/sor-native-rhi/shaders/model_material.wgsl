// Per-pixel material shading for native models (characters, weapons,
// props): appended to `model.wgsl` (same vertex stage, `VOut`, `P`, `tex`)
// as the fragment entry `fs_material`. Used only for draws whose texture
// has pack maps (sor-matgen's `_normal _roughness _metal _ao _sss`) when
// materials are on; every other draw keeps `fs`.
//
// The game lights models with three directional lights plus ambient
// (`P.lv` rows: light directions, `P.lc`: colours, 128 = 1.0), per
// vertex. Here the same lights are evaluated per pixel with the mapped
// normal, plus what the PS2 could not do:
// - GGX specular per light (roughness, metal; F0 from the texture colour
//   for metals), seen from the camera (`M.eye`);
// - skin subsurface scattering: wrapped, red-shifted diffuse where the
//   `_sss` map says so (light bleeds past the terminator, soft shadows on
//   faces), plus a little back-lit transmission;
// - cavity AO on the ambient term.
// The result stays in the GS colour convention (`shade`), so blending,
// alpha test and FIX scaling are unchanged.

struct MatParams {
    // xyz: camera position in world space.
    eye: vec4<f32>,
    // x: specular strength, y: subsurface strength, z: normal strength,
    // w: AO strength.
    tune: vec4<f32>,
};

@group(2) @binding(0) var<uniform> M: MatParams;
// rgb: tangent-space normal (+y along +v), a unused.
@group(2) @binding(1) var nmap: texture_2d<f32>;
// r: roughness, g: metal, b: AO, a: subsurface.
@group(2) @binding(2) var rmas: texture_2d<f32>;
@group(2) @binding(3) var msamp: sampler;

fn mat_light_dir(k: u32) -> vec3<f32> {
    // P.lv * vec4(n, 1): component k is dot(row k, n) + lv[3][k].
    return vec3(P.lv[0][k], P.lv[1][k], P.lv[2][k]);
}

fn ggx(n_dot_h: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / max(3.14159265 * d * d, 1e-6);
}

fn smith(n_dot_l: f32, n_dot_v: f32, a: f32) -> f32 {
    let k = a * 0.5;
    return 0.25 / max((n_dot_l * (1.0 - k) + k) * (n_dot_v * (1.0 - k) + k), 1e-4);
}

@fragment
fn fs_material(i: VOut) -> @location(0) vec4<f32> {
    // Alpha, alpha test and the AFAIL pass exactly as the game draws.
    let base = shade(i);
    let q = i.stq.z;
    let uv = i.stq.xy / q;
    let wp = i.wq / q;
    var n = normalize(i.nq / q);

    // Cotangent frame from screen derivatives (no tangents in the mesh).
    let dp1 = dpdx(wp);
    let dp2 = dpdy(wp);
    let du1 = dpdx(uv);
    let du2 = dpdy(uv);
    let dp2perp = cross(dp2, n);
    let dp1perp = cross(n, dp1);
    let t = dp2perp * du1.x + dp1perp * du2.x;
    let b = dp2perp * du1.y + dp1perp * du2.y;
    let inv = inverseSqrt(max(max(dot(t, t), dot(b, b)), 1e-20));
    let tn = textureSample(nmap, msamp, uv).xyz * 2.0 - 1.0;
    let s = M.tune.z;
    let mapped = t * inv * tn.x * s + b * inv * tn.y * s + n * max(tn.z, 0.05);
    if (dot(mapped, mapped) > 1e-8) {
        n = normalize(mapped);
    }

    let m = textureSample(rmas, msamp, uv);
    let rough = clamp(m.r, 0.04, 1.0);
    let metal = m.g;
    let ao = mix(1.0, m.b, M.tune.w);
    let sss = m.a * M.tune.y;

    let tc = textureSample(tex, samp, uv).rgb; // 0..1, the game's colour
    let v = normalize(M.eye.xyz - wp);
    let n_dot_v = max(dot(n, v), 1e-4);
    let a = rough * rough;
    let f0 = mix(vec3(0.04), tc, metal);

    // Ambient: the game's fourth term (lv row 3, usually just the
    // constant lv[3].w), darkened in cavities; then the three lights.
    var diffuse = P.lc[3].xyz * (max(dot(mat_light_dir(3u), n) + P.lv[3].w, 0.0) * ao);
    var spec = vec3(0.0);
    let tint = vec3(1.0, 0.42, 0.28);
    for (var k = 0u; k < 3u; k++) {
        let ld = mat_light_dir(k);
        let len = length(ld);
        let col = P.lc[k].xyz;
        if (len < 1e-6 || dot(col, col) < 1e-6) {
            continue;
        }
        let l = ld / len;
        // The game's own term (scaled light vector, its offset).
        let raw = dot(ld, n) + P.lv[3][k];
        let lit = max(raw, 0.0);
        // Skin: wrapped diffuse, the extra light reddened, and light seen
        // through thin parts (ears, fingers) from behind.
        let w = 0.5 * sss;
        let wrapped = max((raw + w * len) / (1.0 + w), 0.0);
        let back = pow(clamp(dot(v, -l), 0.0, 1.0), 4.0) * 0.25 * sss;
        diffuse += col * (lit + (wrapped - lit + back * len) * tint) * (1.0 - metal);
        // Specular.
        let n_dot_l = dot(n, l);
        if (n_dot_l > 0.0) {
            let h = normalize(l + v);
            let v_dot_h = max(dot(v, h), 0.0);
            let f = f0 + (vec3(1.0) - f0) * pow(1.0 - v_dot_h, 5.0);
            spec += col * f * (ggx(max(dot(n, h), 0.0), a) * smith(n_dot_l, n_dot_v, a) * n_dot_l);
        }
    }
    // Metals get their colour from reflection: a little of the ambient,
    // tinted, so they are not black where no light hits them.
    // The game clamps its light sum to 255 before modulating.
    diffuse = min(diffuse, vec3(255.0));
    let ambient_reflect = P.lc[3].xyz * tc * metal * 0.6 * ao;
    let t255 = tc * 255.0;
    var rgb = t255 * (diffuse + ambient_reflect) / 128.0 + spec * (M.tune.x * 255.0 / 128.0);
    rgb = min(rgb, vec3(255.0));
    // Untextured draws: keep the game's colour.
    if (P.flags.y == 0u) {
        return base;
    }
    return vec4(rgb * P.misc.w / 255.0, base.a);
}
