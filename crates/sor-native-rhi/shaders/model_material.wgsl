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
    // x: eye and teeth gloss on (1) or off (0), y: skin sweat (0..1),
    // z: blood on skin (0..1: the setting times how hurt this one is),
    // w: strand hair on (1) or off (0).
    extra: vec4<f32>,
};

@group(2) @binding(0) var<uniform> M: MatParams;
// rgb: tangent-space normal (+y along +v), a: on hair texels the strand
// direction in uv space (0..254/255 = 0..pi), 255 elsewhere.
@group(2) @binding(1) var nmap: texture_2d<f32>;
// r: roughness, g: metal, b: AO, a: subsurface.
@group(2) @binding(2) var rmas: texture_2d<f32>;
@group(2) @binding(3) var msamp: sampler;

fn blood_hash(p: vec2<f32>) -> f32 {
    let h = dot(p, vec2(127.1, 311.7));
    return fract(sin(h) * 43758.5453);
}

// Smooth value noise, 0..1, in texture space (so patches stay on the skin
// as it moves).
fn blood_noise(p: vec2<f32>) -> f32 {
    let c = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = blood_hash(c);
    let b = blood_hash(c + vec2(1.0, 0.0));
    let d = blood_hash(c + vec2(0.0, 1.0));
    let e = blood_hash(c + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(d, e, u.x), u.y);
}

fn mat_light_dir(k: u32) -> vec3<f32> {
    // P.lv * vec4(n, 1): component k is dot(row k, n) + lv[3][k].
    return vec3(P.lv[0][k], P.lv[1][k], P.lv[2][k]);
}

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

fn ggx(n_dot_h: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / max(3.14159265 * d * d, 1e-6);
}

fn smith(n_dot_l: f32, n_dot_v: f32, a: f32) -> f32 {
    let k = a * 0.5;
    return 0.25 / max((n_dot_l * (1.0 - k) + k) * (n_dot_v * (1.0 - k) + k), 1e-4);
}

fn material_shade(i: VOut) -> vec4<f32> {
    // Alpha, alpha test and the AFAIL pass exactly as the game draws.
    let base = shade(i);
    let q = i.stq.z;
    let uv = i.stq.xy / q;
    let wp = i.wq / q;
    // The game lights the normal as its joints leave it (not unit
    // length); the light terms below keep that length so a flat map gives
    // exactly the game's light.
    let n_len = length(i.nq / q);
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
    let ns = textureSample(nmap, msamp, uv);
    let tn = ns.xyz * 2.0 - 1.0;
    let s = M.tune.z;
    let tnk = tn * vec3(s, s, 1.0);
    let tn_kern = 0.5 * (dot(dpdx(tnk), dpdx(tnk)) + dot(dpdy(tnk), dpdy(tnk)));
    let mapped = t * inv * tn.x * s + b * inv * tn.y * s + n * max(tn.z, 0.05);
    if (dot(mapped, mapped) > 1e-8) {
        n = normalize(mapped);
    }

    let m = textureSample(rmas, msamp, uv);
    var rough = clamp(m.r, 0.04, 1.0);
    var metal = m.g;
    let ao = mix(1.0, m.b, M.tune.w);
    var sss = m.a * M.tune.y;
    var spec_k = 1.0;
    // Eye / teeth marks (sor-matgen: metal byte 1 / 2 with subsurface
    // 255). With the gloss on, a wet cornea (sharp highlight, no
    // scattering) and enamel; off, plain diffuse as the game has them.
    let mark = m.g * 255.0;
    let special = m.a > 0.97 && mark > 0.4 && mark < 2.6;
    if (special) {
        metal = 0.0;
        if (M.extra.x > 0.5) {
            if (mark < 1.5) {
                rough = 0.07;
                sss = 0.0;
                spec_k = 2.0;
            } else {
                rough = 0.22;
                sss = 0.25 * M.tune.y;
                spec_k = 1.2;
            }
        } else {
            rough = 0.5;
            sss = 0.3 * M.tune.y;
            spec_k = 0.0;
        }
    }
    // Sweat: skin (the subsurface map) gets a damp, sharper sheen.
    let skin = select(clamp(m.a, 0.0, 1.0), 0.0, special);
    // (A satin film, not glass: at 0.15 roughness with a 3.5x highlight
    // every bump of the skin's normal map lit up as a white speck.)
    rough = mix(rough, max(rough * 0.6, 0.3), M.extra.y * skin);
    spec_k *= 1.0 + M.extra.y * skin * 0.8;

    var tc = textureSample(tex, samp, uv).rgb; // 0..1, the game's colour
    // Blood: wet, dark red patches that spread as the character is hurt;
    // fully on skin, thinner on cloth and gear, never on eyes or teeth.
    let hurt = select(M.extra.z, 0.0, special);
    if (hurt > 0.0) {
        // Smears with ragged edges and fine spots, soaked into the colour
        // under them (even patches of one red looked like paint).
        let warp = vec2(blood_noise(uv * 37.0 + vec2(1.9, 8.3)), blood_noise(uv * 37.0 + vec2(6.1, 2.7))) - 0.5;
        let fine = 1.0 - smoothstep(0.3, 0.8, length(fwidth(uv)) * 190.0);
        let nz = blood_noise(uv * 17.0 + warp * 1.5) * 0.55
            + blood_noise(uv * 61.0 + warp * 2.5) * 0.3
            + mix(0.5, blood_noise(uv * 190.0), fine) * 0.15;
        let edge = 0.88 - 0.5 * hurt;
        // Not on blades and other metal.
        let blood = smoothstep(edge - 0.03, edge + 0.2, nz) * mix(0.5, 1.0, skin) * min(hurt * 3.0, 1.0) * (1.0 - smoothstep(0.2, 0.5, metal));
        tc = mix(tc, tc * vec3(0.5, 0.12, 0.1) + vec3(0.05, 0.003, 0.002), blood * 0.95);
        rough = mix(rough, 0.38, blood);
        sss = sss * (1.0 - 0.7 * blood);
        spec_k *= 1.0 + blood * 0.3;
    }
    // Strand hair: the painted hair gets fine strands running the way
    // sor-matgen found the texture's streaks run, and the two highlights
    // of real hair (Kajiya-Kay along the strand tangent, Scheuermann's
    // shifted pair: a white one and a coloured one further along).
    var hair = 0.0;
    var ht = vec3(0.0);
    var strand = 0.5;
    let is_hair = select(1.0 - smoothstep(0.97, 0.998, ns.a), 0.0, special);
    // Dark hair hardly shines: on heads this smooth its gloss would cover
    // the painted strands. (With fine strands or without.)
    let dark_hair = is_hair * (1.0 - smoothstep(0.02, 0.1, dot(tc * tc, vec3(0.2126, 0.7152, 0.0722))));
    spec_k *= 1.0 - 0.9 * dark_hair;
    if (M.extra.w > 0.5 && is_hair > 0.0) {
        hair = is_hair;
        let phi = ns.a * (255.0 / 254.0) * 3.14159265;
        let du = vec2(cos(phi), sin(phi));
        let tt = t * du.x + b * du.y;
        let tp = tt - n * dot(tt, n);
        if (dot(tp, tp) > 1e-12) {
            ht = normalize(tp);
        } else {
            hair = 0.0;
        }
        // Strand pattern in texels of the map: thin across, long along.
        let dims = vec2<f32>(textureDimensions(nmap));
        let along_t = normalize(du * dims);
        let across_t = vec2(-along_t.y, along_t.x);
        let p = uv * dims;
        let q2 = vec2(dot(p, across_t) * 2.5, dot(p, along_t) * 0.12);
        // Fade the strands out where they would shimmer (far away).
        let fade = 1.0 - smoothstep(0.6, 1.6, length(fwidth(q2.x)));
        strand = mix(0.5, blood_noise(q2) * 0.7 + blood_noise(q2 * vec2(2.3, 1.7) + vec2(3.1, 7.7)) * 0.3, fade);
        tc = tc * (1.0 + (strand - 0.5) * 0.55 * hair);
    }
    let v = normalize(M.eye.xyz - wp);
    let n_dot_v = max(dot(n, v), 1e-4);
    // Specular anti-aliasing (Tokuyoshi and Kaplanyan): where the normal
    // turns faster than a pixel can show (a normal map seen small or at a
    // glance), the highlight is widened to match, so it shades as a sheen
    // instead of glittering pixels that flicker as the camera moves.
    let dn = vec2(dot(dpdx(n), dpdx(n)), dot(dpdy(n), dpdy(n)));
    let kappa = min(0.5 * (dn.x + dn.y), 0.18);
    let a = sqrt(clamp(rough * rough * rough * rough + kappa, 0.0, 1.0));
    let f0 = mix(vec3(0.04), tc, metal);

    // Ambient: the game's fourth term (lv row 3, usually just the
    // constant lv[3].w), darkened in cavities; then the three lights.
    var diffuse = P.lc[3].xyz * (max(dot(mat_light_dir(3u), n) * n_len + P.lv[3].w, 0.0) * ao);
    var spec = vec3(0.0);
    let tint = vec3(1.0, 0.42, 0.28);
    for (var k = 0u; k < 3u; k++) {
        let ld = mat_light_dir(k);
        let len = length(ld);
        let col = P.lc[k].xyz;
        if (dot(col, col) < 1e-6) {
            continue;
        }
        // The game's own term (scaled light vector, its offset).
        let raw = dot(ld, n) * n_len + P.lv[3][k];
        let lit = max(raw, 0.0);
        // A light with no direction is a flat fill (only its offset): the
        // game uses these, e.g. in town shade. It lights every side the
        // same; skipping it left characters there near black.
        if (len < 1e-6) {
            diffuse += col * lit * (1.0 - metal);
            continue;
        }
        let l = ld / len;
        // Skin: wrapped diffuse, the extra light reddened, and light seen
        // through thin parts (ears, fingers) from behind.
        let w = 0.5 * sss;
        // Only the light's direction wraps, not its flat share (the offset):
        // with that in, a light with a large one came out below `lit`, and
        // the difference took red away: grey-green skin in lit rooms.
        let flat_share = P.lv[3][k];
        let wrapped = max(max((raw - flat_share + w * len) / (1.0 + w) + flat_share, 0.0), lit);
        // Light through from behind only at thin edges (the outline seen
        // against the light), not over a whole back or arm.
        let back = pow(clamp(dot(v, -l), 0.0, 1.0), 4.0) * 0.25 * sss * (1.0 - n_dot_v) * (1.0 - n_dot_v);
        diffuse += col * (lit + (wrapped - lit + back * len) * tint) * (1.0 - metal);
        // Specular.
        let n_dot_l = dot(n, l);
        if (n_dot_l > 0.0) {
            let h = normalize(l + v);
            let v_dot_h = max(dot(v, h), 0.0);
            let f = f0 + (vec3(1.0) - f0) * pow(1.0 - v_dot_h, 5.0);
            var sp = f * (ggx(max(dot(n, h), 0.0), a) * smith(n_dot_l, n_dot_v, a) * n_dot_l * spec_k);
            if (hair > 0.0) {
                let t1 = normalize(ht - n * 0.08);
                let t2 = normalize(ht + n * 0.12);
                let c1 = dot(t1, h);
                let c2 = dot(t2, h);
                let s1 = pow(sqrt(max(1.0 - c1 * c1, 0.0)), 90.0);
                let s2 = pow(sqrt(max(1.0 - c2 * c2, 0.0)), 22.0);
                let kk = (vec3(s1 * 0.22 * (1.0 - 0.8 * dark_hair)) + tc * (s2 * 0.3 * (0.4 + strand))) * smoothstep(0.0, 0.3, n_dot_l);
                sp = mix(sp, kk, hair);
            }
            spec += col * sp;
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
