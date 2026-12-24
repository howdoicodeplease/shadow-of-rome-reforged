// PBR shading library: no bindings, only types and functions. Prepend it to
// a shader that needs it (`concat!(include_str!("pbr.wgsl"), ...)`).
//
// Every function mirrors its namesake in `src/pbr.rs` line for line; that
// file is the specification and `tests/pbr_gpu.rs` checks the two against
// each other.

// Areas with real lights (`rt::relight`): the faint light characters always
// get, so that they still stand out in the dark (the game lights them
// everywhere).
const ROOM_FIGURE_FILL: f32 = 0.06;

// The light a figure's bare metal catches in such an area, whatever stands
// around it. A real helmet in a dim cell has next to nothing to reflect and
// looks like black iron; the game lays a soft round shine over its steel and
// gold everywhere (LightMap), and that is what makes them read as metal. The
// spot sits where the surface faces the eye from a little above.
fn figure_metal_shine(n: vec3<f32>, v: vec3<f32>, metal: f32) -> vec3<f32> {
    let h = normalize(v + vec3<f32>(0.0, 0.6, 0.0));
    let x = max(dot(n, h), 0.0);
    let spot = x * x * x * x;
    return vec3<f32>(0.39, 0.43, 0.49) * (0.08 + spot * spot) * smoothstep(0.4, 0.9, metal);
}

// How much lighter a figure's texture is taken under real lights: the area's
// `usual`, or a crowd picture's own, packed in its surface kind
// (`Figure::kind` in `rt/people.rs`).
fn figure_lift(kind: f32, usual: f32) -> f32 {
    return select(usual, (kind - 0.55) / 0.19 * 16.0, kind > 0.54);
}

// Whether this pixel is on the far side of a surface the game only draws
// from the front (`side`: the draw's `maps.w`, `GameRt::stage_side` and
// `MODEL_SIDE`; 0 = drawn from both). Thin things (a gate, a banner) are two
// such sheets in one place, each with its own light, and the prepass must
// keep the one in the picture. `n`: the vertices' normal, `v`: to the eye,
// `dx`, `dy`: the picture's steps on the surface.
fn pre_far_side(side: f32, n: vec3<f32>, v: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>) -> bool {
    if side > 1.5 {
        // A model's smooth normals: against the triangle's own plane.
        let g = cross(dx, dy);
        let up = select(-g, g, dot(g, v) > 0.0);
        return dot(n, up) < -0.3 * length(n) * length(up);
    }
    return side * dot(n, v) < 0.0;
}

const PBR_PI: f32 = 3.14159265358979;
const PBR_MIN_ROUGHNESS: f32 = 0.045;

// `pbr::flags`.
const PBR_ALPHA_TEST: u32 = 1u;
const PBR_BLENDED: u32 = 2u;
const PBR_TWO_SIDED: u32 = 4u;
const PBR_POM: u32 = 8u;
const PBR_POM_SHADOW: u32 = 16u;
const PBR_DERIVED: u32 = 32u;
const PBR_PRELIT: u32 = 64u;
const PBR_EMISSIVE: u32 = 128u;

// `pbr::GpuPbrMaterial`, 80 bytes. Map slots are -1 when absent.
struct PbrMaterial {
    base_color: vec4<f32>,
    emissive: vec3<f32>,
    roughness: f32,
    metallic: f32,
    normal_scale: f32,
    height_scale: f32,
    ao_strength: f32,
    flags: u32,
    albedo: i32,
    normal: i32,
    orm: i32,
    height: i32,
    emissive_map: i32,
    pad0: u32,
    pad1: u32,
}

fn pbr_d_ggx(n_dot_h: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / (PBR_PI * d * d);
}

fn pbr_v_smith(n_dot_l: f32, n_dot_v: f32, a: f32) -> f32 {
    let a2 = a * a;
    let gv = n_dot_l * sqrt(n_dot_v * n_dot_v * (1.0 - a2) + a2);
    let gl = n_dot_v * sqrt(n_dot_l * n_dot_l * (1.0 - a2) + a2);
    return 0.5 / max(gv + gl, 1e-5);
}

// F0 of a surface with no shine at all: people painted on flat cards, whose
// one normal points up. Seen edge-on, a low light behind them would turn them
// into white sheets.
const PBR_MATTE: vec3<f32> = vec3<f32>(-1.0);

// The reflectance at a grazing angle: full, except for surfaces duller than
// any real smooth one (below 2%, see `pbr_dull`), which must not shine there
// either.
fn pbr_f90(f0: vec3<f32>) -> f32 {
    return clamp(dot(f0, vec3<f32>(50.0 / 3.0)), 0.0, 1.0);
}

// `f0` of near-black dull paint (hair, folds and hollows painted dark), which
// has almost no sheen: with the usual 4% it turned grey, short black hair
// into a steel helmet and black skin into stone. Smoother paint (skin,
// polished leather) keeps a fifth of it, wet eyes all, dark hair nothing.
fn pbr_dull(f0: vec3<f32>, base: vec3<f32>, roughness: f32, metallic: f32) -> vec3<f32> {
    let dark = 1.0 - smoothstep(0.0, 0.06, dot(base, vec3<f32>(0.2126, 0.7152, 0.0722)));
    let less = 0.8 * smoothstep(0.1, 0.3, roughness) + 0.1 * smoothstep(0.4, 0.6, roughness)
        + 0.1 * smoothstep(0.7, 0.85, roughness);
    return f0 * (1.0 - less * dark * (1.0 - metallic));
}

// How much of a texel is bare metal on a part the game draws a second time
// with its metal shine (LightMap). That pass is as strong as the texture's
// alpha `a`; the texture itself is painted dark under it, so its colour alone
// says "leather" and steel came out as black iron. Skin, red cloth, leather
// and coats shine in the game too, but are no metal: steel is grey, gold has
// next to no blue, brown leather has as much blue as green. Cloth and fur
// marked by hand in materials.txt are dull and let no light through.
fn pbr_gear(a: f32, skin: f32, colour: vec3<f32>, roughness: f32) -> f32 {
    let green = colour.g / max(max(colour.r, max(colour.g, colour.b)), 1e-4);
    let blue = colour.b / max(colour.g, 1e-4);
    let steel = smoothstep(0.45, 0.62, green);
    let gold = smoothstep(0.2, 0.32, green) * (1.0 - smoothstep(0.2, 0.4, blue));
    let cloth = smoothstep(0.72, 0.8, roughness) * (1.0 - smoothstep(0.02, 0.05, skin));
    return smoothstep(0.25, 0.75, a) * (1.0 - smoothstep(0.3, 0.6, skin)) * max(steel, gold) * (1.0 - cloth);
}

// The colour a metal reflects, from paint made for that extra shine: dark
// steel and gold brought up towards what the bare metals reflect. The painted
// scratches and hollows stay, softer.
fn pbr_metal_colour(albedo: vec3<f32>, metal: f32) -> vec3<f32> {
    let l = max(dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722)), 1e-3);
    let up = clamp(pow(0.45 / l, 0.55), 1.0, 5.0);
    return min(albedo * mix(1.0, up, smoothstep(0.4, 0.9, metal)), vec3<f32>(0.95));
}

// Fur and rough cloth on a figure. The formula turns any surface into a white
// mirror when a low sun is seen along it, whatever its roughness; coats and
// wool swallow that light between their hairs, and a brown horse got snow on
// its back. How much of it is so (1 all) travels as a metal value of 0 to
// -0.4 (-1 is `PBR_MATTE`).
fn pbr_fuzz(roughness: f32, metal: f32, skin: f32) -> f32 {
    let fuzz = smoothstep(0.6, 0.8, roughness) * (1.0 - smoothstep(0.0, 0.1, metal)) * (1.0 - smoothstep(0.2, 0.5, skin));
    return select(metal, -0.4 * fuzz, fuzz > 0.0);
}

fn pbr_fuzz_f0(f0: vec3<f32>, metal: f32) -> vec3<f32> {
    return f0 * (1.0 - 0.88 * clamp(metal * -2.5, 0.0, 1.0));
}

fn pbr_f_schlick(f0: vec3<f32>, v_dot_h: f32) -> vec3<f32> {
    if f0.x < 0.0 {
        return vec3<f32>(0.0);
    }
    let f = pow(clamp(1.0 - v_dot_h, 0.0, 1.0), 5.0);
    return f0 + (vec3<f32>(pbr_f90(f0)) - f0) * f;
}

fn pbr_f0(albedo: vec3<f32>, metallic: f32) -> vec3<f32> {
    return mix(vec3<f32>(0.04), albedo, metallic);
}

fn pbr_env_brdf(f0: vec3<f32>, roughness: f32, n_dot_v: f32) -> vec3<f32> {
    if f0.x < 0.0 {
        return vec3<f32>(0.0);
    }
    let c0 = vec4<f32>(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let r = roughness * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * n_dot_v)) * r.x + r.y;
    let ab = vec2<f32>(-1.04, 1.04) * a004 + r.zw;
    return f0 * ab.x + vec3<f32>(ab.y * pbr_f90(f0));
}

// Reflected radiance per unit light radiance for one light, NdotL included.
fn pbr_brdf(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, albedo: vec3<f32>, roughness: f32, metallic: f32) -> vec3<f32> {
    let n_dot_l = dot(n, l);
    if n_dot_l <= 0.0 {
        return vec3<f32>(0.0);
    }
    let n_dot_v = max(abs(dot(n, v)), 1e-4);
    let h = normalize(v + l);
    let n_dot_h = clamp(dot(n, h), 0.0, 1.0);
    let v_dot_h = clamp(dot(v, h), 0.0, 1.0);
    let r = clamp(roughness, PBR_MIN_ROUGHNESS, 1.0);
    let a = r * r;
    let f0 = pbr_f0(albedo, metallic);
    let f = pbr_f_schlick(f0, v_dot_h);
    let spec = pbr_d_ggx(n_dot_h, a) * pbr_v_smith(n_dot_l, n_dot_v, a);
    let left = pbr_env_brdf(f0, r, n_dot_v);
    let kd = (1.0 - metallic) / PBR_PI;
    return (albedo * kd * max(vec3<f32>(1.0) - left, vec3<f32>(0.0)) + f * spec) * n_dot_l;
}

// World normal for a tangent-space normal-map sample `t` (unit, +Z out).
// MikkTSpace: bitangent = sign * cross(n, tangent).
fn pbr_perturb_normal(n: vec3<f32>, tangent: vec3<f32>, sign: f32, t: vec3<f32>, strength: f32) -> vec3<f32> {
    let b = cross(n, tangent) * sign;
    let ts = normalize(vec3<f32>(t.xy * strength, t.z));
    return normalize(tangent * ts.x + b * ts.y + n * ts.z);
}

// Decodes a two- or three-channel normal-map texel (0..1) to a unit vector.
fn pbr_decode_normal(texel: vec3<f32>) -> vec3<f32> {
    let xy = texel.xy * 2.0 - 1.0;
    let z = sqrt(max(1.0 - dot(xy, xy), 0.0));
    return vec3<f32>(xy, z);
}

struct Parallax {
    uv: vec2<f32>,
    depth: f32,
}

fn pbr_pom_steps(view_z: f32, distance_fade: f32) -> u32 {
    let grazing = 1.0 - clamp(view_z, 0.0, 1.0);
    let n = 8.0 + 24.0 * grazing;
    return u32(max(round(n * clamp(distance_fade, 0.25, 1.0)), 4.0));
}

// Parallax occlusion mapping over a height texture (R channel, 1 = surface).
// `view_ts`: unit vector from the surface to the eye in tangent space.
// `ddx`/`ddy`: the uv derivatives of the undisplaced surface, so sampling
// inside the loop keeps the right mip.
fn pbr_pom(height_map: texture_2d<f32>, samp: sampler, uv: vec2<f32>, ddx: vec2<f32>, ddy: vec2<f32>,
           view_ts: vec3<f32>, height_scale: f32, steps: u32) -> Parallax {
    let vz = max(view_ts.z, 0.05);
    let shift = -view_ts.xy / vz * height_scale;
    let layer = 1.0 / f32(steps);
    var depth = 0.0;
    var cur = uv;
    var surface = 1.0 - textureSampleGrad(height_map, samp, cur, ddx, ddy).r;
    var prev_depth = 0.0;
    var prev_surface = surface;
    var i = 0u;
    while i < steps && depth < surface {
        prev_depth = depth;
        prev_surface = surface;
        depth += layer;
        cur = uv + shift * depth;
        surface = 1.0 - textureSampleGrad(height_map, samp, cur, ddx, ddy).r;
        i += 1u;
    }
    let after = surface - depth;
    let before = prev_surface - prev_depth;
    let denom = before - after;
    var t = 1.0;
    if abs(denom) > 1e-6 {
        t = clamp(before / denom, 0.0, 1.0);
    }
    let d = prev_depth + (depth - prev_depth) * t;
    return Parallax(uv + shift * d, d);
}

// Soft self-shadow along the light for a POM hit. Returns visibility 0..1.
fn pbr_pom_shadow(height_map: texture_2d<f32>, samp: sampler, hit: Parallax, ddx: vec2<f32>, ddy: vec2<f32>,
                  light_ts: vec3<f32>, height_scale: f32, steps: u32) -> f32 {
    if light_ts.z <= 0.0 {
        return 0.0;
    }
    let lz = max(light_ts.z, 0.05);
    let shift = light_ts.xy / lz * height_scale;
    let start = hit.depth;
    var vis = 1.0;
    for (var i = 1u; i <= steps; i += 1u) {
        let t = f32(i) / f32(steps);
        let d = start * (1.0 - t);
        let uv = hit.uv + shift * (start - d);
        let surface = 1.0 - textureSampleGrad(height_map, samp, uv, ddx, ddy).r;
        let block = (d - surface) * (1.0 - t) * 12.0;
        vis = min(vis, 1.0 - clamp(block, 0.0, 1.0));
    }
    return vis;
}

// How far (in world units along the view ray) a POM hit lies behind the
// flat surface, for the pixel depth offset: contact shadows and rays then
// start from the displaced point. `world_per_uv` is the world size of one
// texture tile.
fn pbr_pom_view_offset(hit: Parallax, view_z: f32, height_scale: f32, world_per_uv: f32) -> f32 {
    return hit.depth * height_scale * world_per_uv / max(view_z, 0.05);
}

// Octahedral normal encoding (the prepass's normal format).
fn pbr_oct_encode(n: vec3<f32>) -> vec2<f32> {
    let s = abs(n.x) + abs(n.y) + abs(n.z);
    var e = n.xy / s;
    if n.z < 0.0 {
        let o = e;
        e.x = (1.0 - abs(o.y)) * select(-1.0, 1.0, o.x >= 0.0);
        e.y = (1.0 - abs(o.x)) * select(-1.0, 1.0, o.y >= 0.0);
    }
    return e * 0.5 + 0.5;
}

fn pbr_oct_decode(e: vec2<f32>) -> vec3<f32> {
    let p = e * 2.0 - 1.0;
    let z = 1.0 - abs(p.x) - abs(p.y);
    let t = max(-z, 0.0);
    return normalize(vec3<f32>(p.x + select(t, -t, p.x >= 0.0), p.y + select(t, -t, p.y >= 0.0), z));
}

// What the forward pass does with the ray-traced textures, in one place so
// every scene shader shades the same way.
//   direct:      sum over lights of pbr_brdf * light colour * visibility
//   irradiance:  denoised bounce light arriving at the surface (radiance
//                averaged over the cosine lobe), or the game's ambient
//   reflection:  denoised radiance along the mirror direction
//   ao:          ambient occlusion, 1 = open
fn pbr_combine(direct: vec3<f32>, irradiance: vec3<f32>, reflection: vec3<f32>, ao: f32,
               n: vec3<f32>, v: vec3<f32>, albedo: vec3<f32>, roughness: f32, metallic: f32) -> vec3<f32> {
    let n_dot_v = max(abs(dot(n, v)), 1e-4);
    let r = clamp(roughness, PBR_MIN_ROUGHNESS, 1.0);
    let spec_w = pbr_env_brdf(pbr_f0(albedo, metallic), r, n_dot_v);
    let diffuse = albedo * (1.0 - metallic) * max(vec3<f32>(1.0) - spec_w, vec3<f32>(0.0)) * irradiance * ao;
    // Specular occlusion (Lagarde): AO matters less for smooth surfaces
    // seen head-on.
    let so = clamp(pow(n_dot_v + ao, exp2(-16.0 * r - 1.0)) - 1.0 + ao, 0.0, 1.0);
    return direct + diffuse + reflection * spec_w * so;
}

// Wet ground (ray/path tracing prepass): how wet a surface at `world` with
// geometric normal `n` is, 0..1, for wet level 0 dry, 1 damp, 2 puddles,
// 3 rain; `up` is +1 / -1, the sign of world y that points up. Same puddle
// noise as sor-render ground.wgsl `puddle_at` (and ground.rs
// `wetness_at`): keep them in step.
fn rt_wet_hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn rt_wet_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let s = f * f * (3.0 - 2.0 * f);
    let a = rt_wet_hash(i);
    let b = rt_wet_hash(i + vec2<f32>(1.0, 0.0));
    let c = rt_wet_hash(i + vec2<f32>(0.0, 1.0));
    let d = rt_wet_hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

fn rt_wetness(world: vec3<f32>, n: vec3<f32>, level: f32, up: f32) -> f32 {
    if level < 0.5 {
        return 0.0;
    }
    let xz = world.xz;
    let nz = rt_wet_noise(xz / 900.0) * 0.6 + rt_wet_noise(xz / 260.0 + vec2<f32>(17.0, 5.0)) * 0.3 + rt_wet_noise(xz / 70.0) * 0.1;
    let puddle = smoothstep(0.5, 0.58, nz);
    var w = 0.8;
    if level > 1.5 {
        w = max(puddle, 0.8);
    }
    // Flat, up-facing ground only.
    return min(w, 1.0) * smoothstep(0.6, 0.9, n.y * up);
}

// ------------------------------------------------------- natural ground
// `sor_native::seams`, as `stage.wgsl` draws it (keep both the same): the
// borders of a ground texture's repeats are hidden, and overlays carry one
// patch of ground on over the next. `seam`: x bits (1 borders along u, 2
// along v, 4 overlay, 8 dark is high), y mean, z spread of the texture's brightness (0..255).

fn seam_height(layers: texture_2d_array<f32>, samp: sampler, layer: i32, seam: vec4<f32>, uv: vec2<f32>, wide: f32) -> f32 {
    // Two taps half a texel off: about 128 texels a repeat, as the picture's.
    let o = vec2<f32>(0.5 / 256.0);
    let c = textureSampleLevel(layers, samp, uv - o, layer, 0.0).rgb + textureSampleLevel(layers, samp, uv + o, layer, 0.0).rgb;
    // The layers have no smaller copies: far off its brightness counts less.
    let near = 1.0 - smoothstep(1.0 / 128.0, 1.0 / 32.0, wide);
    let h = (dot(c, vec3<f32>(1.0 / 6.0)) * 255.0 - seam.y) / (4.0 * max(seam.z, 1.0)) * near;
    return select(h, -h, (u32(seam.x) & 8u) != 0u);
}

fn seam_other(f: f32, a: f32, b: f32) -> bool {
    let near = 1.0 - min(f, 1.0 - f) / 0.12;
    return near > 0.0 && near + clamp((b - a) * 0.6, -0.5, 0.5) > 0.5;
}

fn seam_along_u(layers: texture_2d_array<f32>, samp: sampler, layer: i32, seam: vec4<f32>, uv: vec2<f32>, wide: f32) -> vec3<f32> {
    let h = seam_height(layers, samp, layer, seam, uv, wide);
    if (u32(seam.x) & 1u) != 0u {
        let on = uv + vec2<f32>(0.5, 0.0);
        let k = seam_height(layers, samp, layer, seam, on, wide);
        if seam_other(fract(uv.x), h, k) {
            return vec3<f32>(on, k);
        }
    }
    return vec3<f32>(uv, h);
}

// Where to look the ground up (xy) and its height there (z).
fn seam_uv(layers: texture_2d_array<f32>, samp: sampler, layer: i32, seam: vec4<f32>, uv: vec2<f32>, du1: vec2<f32>, du2: vec2<f32>) -> vec3<f32> {
    let wide = sqrt(length(du1) * length(du2));
    let g = seam_along_u(layers, samp, layer, seam, uv, wide);
    if (u32(seam.x) & 2u) != 0u {
        let k = seam_along_u(layers, samp, layer, seam, uv + vec2<f32>(0.0, 0.5), wide);
        if seam_other(fract(uv.y), g.z, k.z) {
            return k;
        }
    }
    return g;
}

// Whether an overlay covers what it lies on (`part`: its vertices' alpha).
fn seam_covers(part: f32, h: f32) -> bool {
    return part * 1.26 + clamp(h * 0.6, -0.5, 0.5) > 0.5;
}

// An overlay's place, a little nearer to the eye than the ground it is on.
fn seam_lift(seam: vec4<f32>, w: vec3<f32>, eye: vec3<f32>) -> vec3<f32> {
    return select(w, mix(w, eye, 3e-4), (u32(seam.x) & 4u) != 0u);
}
