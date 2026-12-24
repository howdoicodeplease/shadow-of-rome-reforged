// Ray tracing in the game frame (`rt::game`): the thin prepass the tracer
// reads, and the composite that puts the traced shadows, ambient
// occlusion, bounce light, reflections and PBR highlights onto the picture
// the game's own passes drew.
//
// Prepended: pbr.wgsl.
//
// The game's lighting is baked into each pixel (vertex light times
// texture), so the composite works as a relighting of that colour: the
// share of each pixel's light that a traced ray finds blocked is taken
// away, ambient occlusion darkens the ambient share, bounce light tints it,
// and the PBR terms (GGX highlights from the game's own lights and traced
// reflections) are added on top.

// ---------------------------------------------------------------- prepass

struct PreFrame {
    // World -> (texel x, texel y, depth value, w) before the divide.
    pixel_from_world: mat4x4<f32>,
    // Target size in texels (xy); z: wet ground level (0..3), w: +1 / -1,
    // the sign of world y that points up.
    size: vec4<f32>,
    // Eye position (xyz).
    eye: vec4<f32>,
    // Direction to the key light (xyz), w = 1 when there is one.
    key_light: vec4<f32>,
}

struct PreDraw {
    // Object -> world (identity for meshes already in world space).
    model: mat4x4<f32>,
    // roughness, metallic, kind (0.5 = character/object, 1 = level), shiny.
    params: vec4<f32>,
    // Texture-pack maps: slot (-1 none), bits (1 normal, 2 roughness,
    // 4 metal, 8 ao), 1 when the texture clamps to its edge, the side it is
    // drawn from (`pre_far_side`).
    maps: vec4<f32>,
    // The path tracer's two vectors (`pt_game.wgsl`).
    pt0: vec4<f32>,
    pt1: vec4<f32>,
    // Alpha test: x albedo layer, y cut-off in its alpha (0: none).
    cut: vec4<f32>,
    // Natural ground (pbr.wgsl `seam_uv`); its height is in layer w.
    seam: vec4<f32>,
}

@group(0) @binding(0) var<uniform> pf: PreFrame;
@group(1) @binding(0) var<uniform> pd: PreDraw;
// Two layers per slot: tangent-space normal (y along +v, as the enhance
// step writes it), then roughness / metal / ao.
@group(2) @binding(0) var pack_maps: texture_2d_array<f32>;
@group(2) @binding(1) var pack_samp: sampler;
// The game's textures, 256 x 256 per layer (`game::AlbedoStore`): alpha for
// cut-out draws.
@group(2) @binding(2) var albedo_layers: texture_2d_array<f32>;

struct PreOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // The light the game put into the picture here (0.5 = the PS2's 0x80).
    @location(3) color: vec4<f32>,
}

// The prepass with that light for the composite (`fs_pre_lit`).
@vertex
fn vs_pre_lit(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) color: vec4<f32>) -> PreOut {
    var o = pre_vertex(p, n, uv);
    o.color = color;
    return o;
}

@vertex
fn vs_pre(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) color: vec4<f32>) -> PreOut {
    var o = pre_vertex(p, n, uv);
    o.color = color;
    return o;
}

// Where the draw's texture is read: textures that clamp to their edge stay
// inside (the layers' sampler repeats: hair whose ends run past the edge
// showed the other end of the texture, dark holes on the crown).
fn pre_uv(uv: vec2<f32>) -> vec2<f32> {
    return select(uv, clamp(uv, vec2<f32>(0.5 / 256.0), vec2<f32>(1.0 - 0.5 / 256.0)), pd.maps.z > 0.5);
}

@fragment
fn fs_pre(i: PreOut) -> PreTargets {
    return pre_targets(i);
}

fn pre_vertex(p: vec3<f32>, n: vec3<f32>, uv: vec2<f32>) -> PreOut {
    let w = (pd.model * vec4<f32>(p, 1.0)).xyz;
    let h = pf.pixel_from_world * vec4<f32>(seam_lift(pd.seam, w, pf.eye.xyz), 1.0);
    var o: PreOut;
    o.pos = vec4<f32>(h.x * 2.0 / pf.size.x - h.w, h.w - h.y * 2.0 / pf.size.y, h.z, h.w);
    o.normal = (pd.model * vec4<f32>(n, 0.0)).xyz;
    o.world = w;
    o.uv = uv;
    return o;
}

struct PreLitTargets {
    @location(0) normal_rough: vec4<f32>,
    @location(1) info: vec4<f32>,
    @location(2) light: vec4<f32>,
}

@fragment
fn fs_pre_lit(i: PreOut) -> PreLitTargets {
    let t = pre_targets(i);
    // How much of the pixel a soft-edged draw covers (`game::SOFT_EDGE`):
    // the rest of it shows what lies behind.
    let covers = textureSampleGrad(albedo_layers, pack_samp, pre_uv(i.uv), i32(max(pd.cut.x, 0.0)), dpdx(i.uv), dpdy(i.uv)).a;
    let soft = pd.cut.z == 0.0 && pd.cut.w > 1.5;
    return PreLitTargets(t.normal_rough, t.info, vec4<f32>(i.color.rgb, select(1.0, covers, soft)));
}

struct PreTargets {
    @location(0) normal_rough: vec4<f32>,
    @location(1) info: vec4<f32>,
}

// A relief mesh's normal (`sor_native::relief`, sent twice as long) leans
// with the joints, so seen edge-on it can point away from the eye though the
// surface does not: it is bent back to the picture's side, not turned round.
//
// Nor may it lean out of its own triangle (`dx`, `dy`: the picture's steps
// on it): rays leave along the normal, and would start inside the wall.
fn relief_normal(n: vec3<f32>, v: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>) -> vec3<f32> {
    let e = normalize(v);
    var r = normalize(n + e * max(0.05 - dot(n, e), 0.0));
    let g = cross(dx, dy);
    let l = length(g);
    if l > 1e-12 {
        let up = g * (select(-1.0, 1.0, dot(g, e) > 0.0) / l);
        r = normalize(r + up * max(0.5 - dot(r, up), 0.0));
    }
    return r;
}

fn pre_targets(i: PreOut) -> PreTargets {
    let dp1 = dpdx(i.world);
    let dp2 = dpdy(i.world);
    let far_side = pre_far_side(pd.maps.w, i.normal, pf.eye.xyz - i.world, dp1, dp2);
    var n = i.normal;
    let l = length(n);
    n = select(vec3<f32>(0.0, 1.0, 0.0), n / l, l > 1e-8);
    // Level strips have no consistent winding and models are drawn two-
    // sided: the normal faces the eye.
    if l > 1.4 && pd.params.z > 0.75 {
        n = relief_normal(n, pf.eye.xyz - i.world, dp1, dp2);
    } else if dot(n, pf.eye.xyz - i.world) < 0.0 {
        n = -n;
    }
    if pd.cut.z > 0.0 {
        // People in the level mesh: see `rt/people.rs`.
        n = normalize(vec3<f32>(0.0, 1.0, 0.0) + n * pd.cut.w);
    }
    // Texture-pack maps. Derivatives first (uniform control flow).
    let du1 = dpdx(i.uv);
    let du2 = dpdy(i.uv);
    var uv = pre_uv(i.uv);
    if pd.seam.x > 0.0 {
        let g = seam_uv(albedo_layers, pack_samp, i32(pd.seam.w), pd.seam, uv, du1, du2);
        if (u32(pd.seam.x) & 4u) != 0u && !seam_covers(i.color.a, g.z) {
            discard;
        }
        uv = g.xy;
    }
    // See-through texels of alpha-tested draws (foliage, tassels): no
    // surface here, as the game drew none.
    let cut_a = textureSampleLevel(albedo_layers, pack_samp, uv, i32(max(pd.cut.x, 0.0)), 0.0).a;
    if far_side || (pd.cut.y > 0.0 && cut_a < pd.cut.y) {
        discard;
    }
    // Wet ground (levels only), from the geometric normal.
    let wet = select(0.0, rt_wetness(i.world, n, pf.size.z, pf.size.w), pd.params.z > 0.75);
    var rough = pd.params.x;
    var metal = pd.params.y;
    var skin = 0.0;
    var ao = 1.0;
    var bump = 1.0;
    var hair = 0.0;
    if pd.maps.x >= 0.0 {
        let layer = i32(pd.maps.x) * 2;
        let bits = u32(pd.maps.y);
        if (bits & 1u) != 0u {
            let ns = textureSampleGrad(pack_maps, pack_samp, uv, layer, du1, du2);
            let t = ns.xyz * 2.0 - 1.0;
            // Hair (sor-matgen: the way its strands run, 255 elsewhere).
            hair = select(0.0, 1.0 - smoothstep(0.97, 0.998, ns.a), pd.params.z <= 0.75);
            // Tangent frame from screen derivatives (no tangents needed).
            let dp2perp = cross(dp2, n);
            let dp1perp = cross(n, dp1);
            let tt = dp2perp * du1.x + dp1perp * du2.x;
            let bb = dp2perp * du1.y + dp1perp * du2.y;
            let m = max(dot(tt, tt), dot(bb, bb));
            if m > 1e-30 {
                let k = inverseSqrt(m);
                let nm = normalize(tt * (k * t.x) + bb * (k * t.y) + n * max(t.z, 0.05));
                if pf.key_light.w > 0.5 {
                    // The bumps' own shading against the key light: the
                    // game's colour was lit with the flat normal.
                    let l = pf.key_light.xyz;
                    bump = clamp((0.4 + 0.6 * max(dot(nm, l), 0.0)) / (0.4 + 0.6 * max(dot(n, l), 0.0)), 0.5, 1.5);
                }
                n = nm;
            }
        }
        let orm = textureSampleGrad(pack_maps, pack_samp, uv, layer + 1, du1, du2);
        if (bits & 2u) != 0u {
            rough = orm.r;
        }
        if (bits & 4u) != 0u {
            metal = orm.g;
        }
        if (bits & 8u) != 0u {
            ao = orm.b;
        }
        // Skin amount (the pack's `_sss` map), models only.
        if (bits & 16u) != 0u && pd.params.z <= 0.75 {
            skin = orm.a;
        }
        // Hair is never metal and hardly shines; dark hair not at all
        // (`pbr_dull`).
        metal = metal * (1.0 - hair);
        rough = mix(rough, max(rough, 0.9), hair);
        skin = skin * (1.0 - hair);
    }
    var o: PreTargets;
    rough = mix(rough, 0.05, wet);
    // Metal -1: a painted figure, matte (`PBR_MATTE`).
    if pd.params.z <= 0.75 {
        metal = pbr_fuzz(rough, metal, skin);
    }
    o.normal_rough = vec4<f32>(pbr_oct_encode(n), rough, select(metal, -1.0, pd.cut.z > 0.0));
    // y: skin amount, z: the pack's ambient occlusion, w: bump shading / 2.
    // A level part that glows by itself (a window pane, 1) and water (0.5)
    // say so in y.
    if pd.params.z > 0.75 {
        skin = pd.params.w;
    }
    o.info = vec4<f32>(pd.params.z, skin, ao, bump * 0.5);
    return o;
}

// -------------------------------------------------------------- composite

struct Comp {
    // (texel x, texel y, depth value, 1) -> homogeneous world.
    world_from_pixel: mat4x4<f32>,
    // xyz eye; w: debug view (0 = off).
    eye: vec4<f32>,
    // Depth match tolerance: relative, absolute; light count; flags
    // (1 shadows, 2 ao, 4 gi, 8 reflections).
    misc: vec4<f32>,
    // Ambient colour (rgb); w: how much the bounce light's own colour tints.
    ambient: vec4<f32>,
    // Directions to the lights (xyz, unit).
    light_dir: array<vec4<f32>, 3>,
    // Light colours (rgb, 1 = the game's full light).
    light_col: array<vec4<f32>, 3>,
    // Level sun share, ambient occlusion strength, bounce light strength,
    // highlight strength.
    tune0: vec4<f32>,
    // Reflection strength, metal darkening, character shadow strength,
    // brightness floor scale (0 = none, the full style).
    tune1: vec4<f32>,
    // An area with real lights (`rt::relight`): xyz lowest corner of its
    // inside, w 0 = off, else how much lighter characters' textures are taken; xyz highest corner, w exposure.
    room_lo: vec4<f32>,
    room_hi: vec4<f32>,
    // xy: where the denoised layers hold a pixel's value, from the pixel
    // (texels): minus the frame's jitter.
    shift: vec4<f32>,
}

@group(0) @binding(0) var<uniform> c: Comp;
@group(0) @binding(1) var scene_color: texture_2d<f32>;
@group(0) @binding(2) var game_depth: texture_depth_2d;
@group(0) @binding(3) var pre_depth: texture_depth_2d;
@group(0) @binding(4) var pre_normal: texture_2d<f32>;
@group(0) @binding(5) var pre_info: texture_2d<f32>;
@group(0) @binding(6) var rt_vis: texture_2d<f32>;
@group(0) @binding(7) var rt_irr: texture_2d<f32>;
@group(0) @binding(8) var rt_refl: texture_2d<f32>;

// Dynamic lights (`rt::game::dynlights`, F1 "Dynamic lights").
struct DynComp {
    // x: 1 = dyn_light holds this frame's traced lights, y: extra light,
    // z: the rest of a pixel's light the fires' share is weighed against,
    // w: shadow strength.
    on: vec4<f32>,
    // x: moon boost on its lit side (0 = not night), y: share of a level
    // pixel's light the moon's traced shadow removes.
    moon: vec4<f32>,
    moon_tint: vec4<f32>,
    // x: heat glow count.
    glow_n: vec4<f32>,
    // Per flame: centre (xyz), size (w); colour times strength.
    glow_pos: array<vec4<f32>, 16>,
    glow_col: array<vec4<f32>, 16>,
}
// rgb: fire light arriving (flicker, shadows); a: luma of the same light
// unshadowed and steady.
@group(0) @binding(9) var dyn_light: texture_2d<f32>;
@group(0) @binding(10) var<uniform> dc: DynComp;
@group(0) @binding(11) var pre_light: texture_2d<f32>;

// Up to 0.8 as it is, then a shoulder (the path tracer's `pt_tonemap`).
fn room_tone(x: vec3<f32>) -> vec3<f32> {
    let t = max(x - vec3<f32>(0.8), vec3<f32>(0.0)) / 0.2;
    return min(x, vec3<f32>(0.8)) + 0.2 * t / (vec3<f32>(1.0) + t);
}

@vertex
fn vs_full(@builtin(vertex_index) v: u32) -> @builtin(position) vec4<f32> {
    let x = f32((v << 1u) & 2u);
    let y = f32(v & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// GGX highlight only (no diffuse: the game's colour already has it).
fn highlight(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, f0: vec3<f32>, roughness: f32) -> vec3<f32> {
    let r = clamp(roughness, PBR_MIN_ROUGHNESS, 1.0);
    let a = r * r;
    let h = normalize(v + l);
    let n_dot_l = max(dot(n, l), 0.0);
    let n_dot_v = max(abs(dot(n, v)), 1e-4);
    let n_dot_h = max(dot(n, h), 0.0);
    let v_dot_h = max(dot(v, h), 0.0);
    return pbr_d_ggx(n_dot_h, a) * pbr_v_smith(n_dot_l, n_dot_v, a) * pbr_f_schlick(f0, v_dot_h) * n_dot_l;
}

struct Layers {
    vis: vec4<f32>,
    irr: vec3<f32>,
}

// Shadows, occlusion and bounce light at pixel `p` (prepass depth `pd`).
// The denoiser averages frames drawn with different jitters texel by texel,
// so its result sits still while the picture moves by the jitter: read at
// the shifted spot it moves along. Without that, DLSS/TAA got the same
// texels every frame there, and soft shadows came out in steps of one
// render pixel. Bilinear, from taps on the same surface only.
fn layers_at(p: vec2<i32>, pd: f32) -> Layers {
    let here = Layers(textureLoad(rt_vis, p, 0), textureLoad(rt_irr, p, 0).rgb);
    if all(c.shift.xy == vec2<f32>(0.0)) {
        return here;
    }
    let hi = vec2<i32>(textureDimensions(rt_vis)) - vec2<i32>(1);
    let q = vec2<f32>(p) + c.shift.xy;
    let q0 = floor(q);
    let f = q - q0;
    let n = pbr_oct_decode(textureLoad(pre_normal, p, 0).xy);
    var vis = vec4<f32>(0.0);
    var irr = vec3<f32>(0.0);
    var wsum = 0.0;
    for (var k = 0; k < 4; k++) {
        let o = vec2<i32>(k & 1, k >> 1);
        let t = clamp(vec2<i32>(q0) + o, vec2<i32>(0), hi);
        let w = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
        let td = textureLoad(pre_depth, t, 0);
        let tn = pbr_oct_decode(textureLoad(pre_normal, t, 0).xy);
        if w > 0.0 && td > 0.0 && abs(td - pd) <= pd * 0.02 + 4e-6 && dot(tn, n) > 0.8 {
            vis += textureLoad(rt_vis, t, 0) * w;
            irr += textureLoad(rt_irr, t, 0).rgb * w;
            wsum += w;
        }
    }
    if wsum < 1e-3 {
        return here;
    }
    return Layers(vis / wsum, irr / wsum);
}

// The game's surface (depth `gd`) is the prepass's (`traced`, 0: none) or lies
// behind it, within `k` times the tolerance.
fn same_surface(gd: f32, traced: f32, k: f32) -> bool {
    return traced > 0.0 && gd - traced <= max(c.misc.y, traced * c.misc.x) * k;
}

// How far over the level (game units) a layer the game lays on it can be:
// ground stains sit within 1.5, peeling plaster on walls up to 12.
const LAID_ON: f32 = 12.0;

// Whether the game's surface (depth `gd`) is a layer laid on the level's
// (`pd`): grit, puddles, stains and plaster that write depth. They are a hair over
// it, but seen along the ground that is a long way down the ray, and they
// kept the game's own light in patches.
fn on_level(p: vec2<i32>, pd: f32, gd: f32) -> bool {
    if textureLoad(pre_info, p, 0).x <= 0.75 {
        return false;
    }
    let n = pbr_oct_decode(textureLoad(pre_normal, p, 0).xy);
    let at = vec2<f32>(p) + 0.5;
    let a = c.world_from_pixel * vec4<f32>(at, pd, 1.0);
    let b = c.world_from_pixel * vec4<f32>(at, gd, 1.0);
    return abs(dot(b.xyz / b.w - a.xyz / a.w, n)) <= LAID_ON;
}

// The solid part of the surface beside pixel `p`, where the picture mixes a
// soft edge (a leaf, a thin bar) with what is behind it: that one's bare
// colour, w 0 when there is none.
fn solid_beside(p: vec2<i32>, pd: f32) -> vec4<f32> {
    let last = vec2<i32>(textureDimensions(pre_depth)) - vec2<i32>(1);
    var best = SOLID;
    var found = vec4<f32>(0.0);
    for (var k = 0; k < 9; k++) {
        let q = clamp(p + vec2<i32>(k % 3 - 1, k / 3 - 1), vec2<i32>(0), last);
        let d = textureLoad(pre_depth, q, 0);
        if d <= 0.0 || abs(d - pd) > pd * 0.02 + 4e-6 || textureLoad(pre_info, q, 0).x <= 0.75 {
            continue;
        }
        let l = textureLoad(pre_light, q, 0);
        if l.a > best {
            best = l.a;
            found = vec4<f32>(textureLoad(scene_color, q, 0).rgb / max(l.rgb * (255.0 / 128.0), vec3<f32>(0.02)), 1.0);
        }
    }
    return found;
}

// Whether all around pixel `p` lies the same surface: a soft edge there is
// grit or a stain on it, and what shows through is under the same light. (A
// leaf's edge has something further off beside it.) Mixed with the game's
// own light, grit in a traced shadow came out as bright dots.
fn lies_flat(p: vec2<i32>, pd: f32) -> bool {
    let last = vec2<i32>(textureDimensions(pre_depth)) - vec2<i32>(1);
    for (var k = 0; k < 9; k++) {
        let q = clamp(p + vec2<i32>(k % 3 - 1, k / 3 - 1), vec2<i32>(0), last);
        let d = textureLoad(pre_depth, q, 0);
        if abs(d - pd) > pd * 0.02 + 4e-6 || textureLoad(pre_info, q, 0).x <= 0.75 {
            return false;
        }
    }
    return true;
}

// Coverage from which a pixel is taken to show its surface alone.
const SOLID: f32 = 0.9;

// The brightest stored light of the same surface within three pixels of `p`.
fn light_beside(p: vec2<i32>, pd: f32) -> vec3<f32> {
    let last = vec2<i32>(textureDimensions(pre_depth)) - vec2<i32>(1);
    var best = vec3<f32>(0.0);
    for (var k = 0; k < 24; k++) {
        let o = vec2<i32>(k % 5 - 2, k / 5 - 2);
        let q = clamp(p + o + o / 2, vec2<i32>(0), last);
        let d = textureLoad(pre_depth, q, 0);
        if d <= 0.0 || abs(d - pd) > pd * 0.02 + 4e-6 || textureLoad(pre_info, q, 0).x <= 0.75 {
            continue;
        }
        let l = textureLoad(pre_light, q, 0).rgb * (255.0 / 128.0);
        if luma(l) > luma(best) { best = l; }
    }
    return best;
}

// The bare surface at level pixel `p`: the game's picture (`base`) with its
// stored light (`was`) divided out. Where that light changes sharply (the
// rim of a painted shadow), the two passes can put the pixel on different
// sides of the edge, and it came out as a white or black dot: such a pixel
// is held to its neighbours.
fn bare_level(p: vec2<i32>, pd: f32, base: vec3<f32>, was: vec3<f32>) -> vec3<f32> {
    let least = vec3<f32>(0.02);
    let here = base / max(was, least);
    let last = vec2<i32>(textureDimensions(pre_depth)) - vec2<i32>(1);
    let w = luma(was);
    var lo = here;
    var hi = here;
    var lo_l = 1e9;
    var hi_l = -1.0;
    var edge = false;
    for (var k = 0; k < 4; k++) {
        let o = select(vec2<i32>(0, 1 - (k & 2)), vec2<i32>(1 - (k & 2), 0), (k & 1) == 0);
        let q = clamp(p + o, vec2<i32>(0), last);
        let d = textureLoad(pre_depth, q, 0);
        if d <= 0.0 || abs(d - pd) > pd * 0.02 + 4e-6 || textureLoad(pre_info, q, 0).x <= 0.75 {
            continue;
        }
        let l = textureLoad(pre_light, q, 0).rgb * (255.0 / 128.0);
        let s = textureLoad(scene_color, q, 0).rgb / max(l, least);
        let lw = luma(l);
        edge = edge || max(lw, w) > 1.25 * min(lw, w) + 0.02;
        let sl = luma(s);
        if sl < lo_l { lo_l = sl; lo = s; }
        if sl > hi_l { hi_l = sl; hi = s; }
    }
    let l = luma(here);
    if edge && hi_l >= 0.0 {
        if l > hi_l * 1.15 { return hi; }
        if l < lo_l * 0.85 { return lo; }
    }
    return here;
}

@fragment
fn fs_comp(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy);
    let pd = textureLoad(pre_depth, p, 0);
    let gd = textureLoad(game_depth, p, 0);
    // Only where the game's picture shows the same surface the prepass
    // drew (not over effects, see-through parts or GS-drawn geometry).
    // The game's picture shows the prepass surface, or something drawn on
    // it without writing depth (sand and decal layers, blood, see-through
    // parts): not where the game has a nearer surface the prepass lacks.
    var matched = same_surface(gd, pd, 1.0);
    if !matched && same_surface(gd, pd, 8.0) {
        // A lone texel just in front of what was traced: the edge of a hair
        // layer or fringe, where the two passes' alpha tests disagree by a
        // hair's breadth. It is lit like its neighbours, or it stands out as
        // a bright dot.
        let last = vec2<i32>(textureDimensions(pre_depth)) - vec2<i32>(1);
        var n = 0;
        for (var k = 0; k < 9; k++) {
            let t = clamp(p + vec2<i32>(k % 3 - 1, k / 3 - 1), vec2<i32>(0), last);
            n += select(0, 1, same_surface(textureLoad(game_depth, t, 0), textureLoad(pre_depth, t, 0), 1.0));
        }
        matched = n >= 5;
    }
    if !matched && gd > pd && pd > 0.0 && on_level(p, pd, gd) {
        matched = true;
    }
    if u32(c.eye.w) == 8u {
        // Debug: where the prepass and the game's depth agree.
        if matched {
            return vec4<f32>(0.0, 1.0, 0.0, 1.0);
        }
        if pd <= 0.0 {
            return vec4<f32>(0.0, 0.0, select(0.0, 1.0, gd > 0.0), 1.0);
        }
        return vec4<f32>(1.0, select(0.0, 1.0, pd > gd) * 0.5, 0.0, 1.0);
    }
    if !matched {
        discard;
    }
    let base = textureLoad(scene_color, p, 0).rgb;
    let nr = textureLoad(pre_normal, p, 0);
    let info = textureLoad(pre_info, p, 0);
    let n = pbr_oct_decode(nr.xy);
    let level = info.x > 0.75;
    // Skin (flag 16): a rough dielectric (F0 0.028 below), never metal,
    // even on a part the game gives a shine pass.
    let skin = select(0.0, clamp(info.y, 0.0, 1.0), (u32(c.misc.w) & 16u) != 0u && !level);
    let roughness = mix(nr.z, max(nr.z, 0.6), skin);
    // Below 0: a matte figure (`fs_pre`).
    let matte = nr.w < -0.5;
    let metallic = max(nr.w, 0.0) * (1.0 - skin);
    let h = c.world_from_pixel * vec4<f32>(vec2<f32>(p) + 0.5, pd, 1.0);
    let world = h.xyz / h.w;
    let v = normalize(c.eye.xyz - world);
    let flags = u32(c.misc.w);
    let lights = u32(c.misc.z);

    let layers = layers_at(p, pd);
    let vis_ao = layers.vis;
    let irr = layers.irr;
    let refl = textureLoad(rt_refl, p, 0);
    let ao = select(1.0, vis_ao.a, (flags & 2u) != 0u);
    let ao_k = mix(1.0, ao, c.tune0.y);

    // Real lights here: the stored light is divided out of the picture,
    // which leaves the bare surface, and the traced light goes on instead.
    if c.room_lo.w > 0.5 {
        if level && info.y > 0.5 {
            // A bright window pane: the game's picture is its light.
            discard;
        }
        if level && info.y > 0.25 {
            // Water: the game drew what is seen through it; what it mirrors
            // goes on top.
            var wet = pow(base, vec3<f32>(2.2));
            if (flags & 8u) != 0u {
                wet += max(refl.rgb, vec3<f32>(0.0)) * pbr_env_brdf(vec3<f32>(0.02), clamp(nr.z, PBR_MIN_ROUGHNESS, 1.0), max(abs(dot(n, v)), 1e-4));
            }
            return vec4<f32>(pow(wet, vec3<f32>(1.0 / 2.2)), 1.0);
        }
        if any(world < c.room_lo.xyz) || any(world > c.room_hi.xyz) {
            // The painted view outside a window.
            discard;
        }
        let stored = textureLoad(pre_light, p, 0);
        var was = stored.rgb * (255.0 / 128.0);
        var bare = base / max(was, vec3<f32>(0.02));
        let edge = level && stored.a <= SOLID && !lies_flat(p, pd);
        if edge {
            let s = solid_beside(p, pd);
            if s.w == 0.0 {
                discard;
            }
            bare = s.rgb;
        } else if level {
            bare = bare_level(p, pd, base, was);
            if max(bare.r, max(bare.g, bare.b)) > 1.0 {
                // The rim of a dark stain on bright ground: the picture shows
                // the ground, the prepass the stain and its darker light.
                let ground = light_beside(p, pd);
                if luma(ground) > luma(was) * 1.25 {
                    was = ground;
                    bare = base / max(was, vec3<f32>(0.02));
                }
            }
        }
        let most = max(bare.r, max(bare.g, bare.b));
        bare = pow(clamp(bare, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
        if !level {
            bare = min(bare * figure_lift(info.x, c.room_lo.w), vec3<f32>(0.9));
        }
        var light = irr * mix(1.0, info.z, 0.6);
        if dc.on.x > 0.5 {
            light += textureLoad(dyn_light, p, 0).rgb;
        }
        if !level {
            light += ROOM_FIGURE_FILL * info.z;
        }
        var shine = vec3<f32>(0.0);
        var sf0 = select(mix(pbr_f0(bare, metallic), vec3<f32>(0.028), skin), PBR_MATTE, matte);
        if !level && !matte {
            sf0 = pbr_fuzz_f0(pbr_dull(sf0, bare, roughness, metallic), nr.w);
        }
        if lights > 0u {
            let sun = c.light_col[0].rgb * vis_ao.r;
            light = light + sun * max(dot(n, c.light_dir[0].xyz), 0.0);
            shine = highlight(n, v, c.light_dir[0].xyz, sf0, roughness) * sun * PBR_PI;
        }
        if (flags & 8u) != 0u {
            shine = shine + refl.rgb * pbr_env_brdf(sf0, clamp(roughness, PBR_MIN_ROUGHNESS, 1.0), max(abs(dot(n, v)), 1e-4));
        }
        var lit = bare * (1.0 - metallic) * light + shine;
        let rv = u32(c.eye.w);
        if rv == 1u { lit = vis_ao.rgb; }
        if rv == 3u { lit = irr; }
        if rv == 9u { lit = textureLoad(dyn_light, p, 0).rgb; }
        if rv == 10u { lit = bare; }
        if rv == 11u { return vec4<f32>(was * 0.5, 1.0); }
        var col = room_tone(pow(max(lit * c.room_hi.w, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)));
        if level && rv != 10u {
            // A surface is never brighter than the light on it: what is more
            // was drawn over it (water, haze) and stays as the game has it.
            let over = smoothstep(1.05, 1.6, min(most, max(base.r, max(base.g, base.b)) / (max(was.r, max(was.g, was.b)) + 0.02)));
            col = mix(col, base, over);
        }
        if edge && rv != 10u {
            col = mix(base, col, stored.a);
        }
        return vec4<f32>(col, 1.0);
    }

    // 1. Direct light the rays found blocked, and ambient occlusion.
    var keep = 1.0;
    var keep3 = vec3<f32>(-1.0);
    if level {
        // Baked level light: the key light's share goes where its shadow
        // ray is blocked, on faces turned to it.
        if (flags & 1u) != 0u && lights > 0u {
            let facing = smoothstep(0.0, 0.25, dot(n, c.light_dir[0].xyz));
            keep = 1.0 - c.tune0.x * (1.0 - vis_ao.r) * facing;
        }
        keep = keep * ao_k;
    } else {
        // Characters are lit by the game's three lights plus ambient, so
        // the shares are known per pixel.
        let amb = luma(c.ambient.rgb);
        var total = amb;
        var kept = amb * ao_k;
        for (var i = 0u; i < min(lights, 3u); i = i + 1u) {
            let d = luma(c.light_col[i].rgb) * max(dot(n, c.light_dir[i].xyz), 0.0);
            total = total + d;
            var vis = 1.0;
            if (flags & 1u) != 0u {
                vis = mix(1.0, vis_ao[i], c.tune1.z);
            }
            kept = kept + d * vis;
        }
        keep = kept / max(total, 1e-3);
        // Flag 512 (Full style): the game's character lights leave out the
        // sky (no ambient at all with the world's lights), so blocking them
        // took the light the sky still gives and characters in shade went
        // near black. As on the level, only the sun's share (tune0.x) goes.
        if (flags & 512u) != 0u {
            keep = 1.0 - c.tune0.x * (1.0 - keep);
        }
        // Skin scattering (flag 128; 256 = strong): light goes in under the
        // skin and comes out a little way off, red furthest, so shadow
        // edges on skin are soft and warm. Each light's traced visibility
        // is averaged over the nearby skin with a falloff per colour
        // (reach ~3 mean free paths, the path tracer's: 0.367/0.137/0.068
        // game units ~ cm), from this pixel's size in the world.
        if (flags & 128u) != 0u && skin > 0.02 && (flags & 1u) != 0u && lights > 0u {
            let scale = select(1.0, 3.0, (flags & 256u) != 0u);
            let h1 = c.world_from_pixel * vec4<f32>(vec2<f32>(p) + vec2<f32>(1.5, 0.5), pd, 1.0);
            let px_w = max(distance(h1.xyz / h1.w, world), 1e-4);
            let reach = vec3<f32>(0.367, 0.137, 0.068) * 3.0 * scale / px_w;
            let rmax = min(reach.x, 48.0);
            if rmax >= 1.0 {
                let dims = vec2<i32>(textureDimensions(rt_vis));
                var acc = array<vec3<f32>, 3>(vis_ao.rrr, vis_ao.ggg, vis_ao.bbb);
                var wsum = vec3<f32>(1.0);
                for (var k = 0u; k < 16u; k = k + 1u) {
                    let fk = f32(k) + 0.5;
                    let r = rmax * sqrt(fk / 16.0);
                    let a = fk * 2.39996;
                    let q = clamp(p + vec2<i32>(round(vec2<f32>(cos(a), sin(a)) * r)), vec2<i32>(0), dims - 1);
                    let qd = textureLoad(pre_depth, q, 0);
                    // Only other skin on the same surface.
                    if textureLoad(pre_info, q, 0).y <= 0.02 || abs(qd - pd) > pd * 0.02 + 1e-5 {
                        continue;
                    }
                    let w = exp(-2.0 * (r / max(reach, vec3<f32>(1e-3))) * (r / max(reach, vec3<f32>(1e-3))));
                    let qv = textureLoad(rt_vis, q, 0);
                    acc[0] = acc[0] + w * qv.r;
                    acc[1] = acc[1] + w * qv.g;
                    acc[2] = acc[2] + w * qv.b;
                    wsum = wsum + w;
                }
                var kept3 = vec3<f32>(amb * ao_k);
                for (var i = 0u; i < min(lights, 3u); i = i + 1u) {
                    let d = luma(c.light_col[i].rgb) * max(dot(n, c.light_dir[i].xyz), 0.0);
                    kept3 = kept3 + d * mix(vec3<f32>(1.0), acc[i] / wsum, c.tune1.z);
                }
                keep3 = mix(vec3<f32>(keep), kept3 / max(total, 1e-3), skin);
            }
        }
    }
    // Texture-pack maps (1 where a texture has none): bump shading and
    // half of the pack's ambient occlusion (the picture's colour already
    // carries some of it).
    // Flag 32: the raster pass shaded these maps already (Material shading).
    let raster_maps = (flags & 32u) != 0u;
    let bump = select(mix(1.0, info.w * 2.0, 0.6), 1.0, raster_maps);
    let pack_ao = select(mix(1.0, info.z, 0.35), 1.0, raster_maps);
    // Never darker than this share of the game's own shading: its colour
    // already carries the light, so a fully blocked pixel keeps some.
    let floor = select(0.4, 0.3, level) * c.tune1.w;
    if keep3.x < 0.0 {
        keep3 = vec3<f32>(keep);
    }
    var col = base * max(keep3 * bump * pack_ao, vec3<f32>(floor));

    // 1b. Dynamic lights. The moon at night: its traced shadow takes its
    // share of level light (more than the day's sun share: at night the
    // moon is most of what lights the ground), and its lit side gets a
    // little cool light.
    if dc.moon.x > 0.0 && lights > 0u && (flags & 1u) != 0u {
        let facing = smoothstep(0.0, 0.25, dot(n, c.light_dir[0].xyz));
        let mv = vis_ao.r;
        if level {
            let extra = max(dc.moon.y - c.tune0.x, 0.0);
            col = col * (1.0 - extra * (1.0 - mv) * facing);
        }
        col = col * mix(vec3<f32>(1.0), dc.moon_tint.rgb * (1.0 + dc.moon.x), facing * mv);
    }
    // Fires and other point lights: the share of this pixel's light they
    // give (against the rest, `dc.on.z` plus the ambient) follows the
    // traced visibility and the flicker; then extra fire light on top.
    if dc.on.x > 0.5 {
        let dl = textureLoad(dyn_light, p, 0);
        let u = dl.a;
        if u > 1e-4 {
            let rest = dc.on.z + luma(c.ambient.rgb);
            let s = u / (u + rest);
            let v = luma(dl.rgb) / u;
            col = col * (1.0 - s * dc.on.w + s * dc.on.w * v);
            let tint = dl.rgb / max(luma(dl.rgb), 1e-4);
            // The extra light goes mostly where the game left it dark: a
            // surface its own baking already lit (next to a brazier) gets
            // less, so it is not blown out.
            let kb = 1.0 - 0.75 * smoothstep(0.1, 0.45, luma(col));
            // The extra light grows with the light's strength (a candle adds
            // less than a camp fire right next to it), saturating later than
            // the share (`glow_n.y` more weighed against it).
            let sx = u / (u + rest + dc.glow_n.y);
            col = col * (vec3<f32>(1.0) + dc.on.y * kb * sx * v * tint);
        }
    }

    // Heat glow: light scattered in the warm air around each flame, along
    // the view ray up to this surface.
    let ng = u32(dc.glow_n.x);
    for (var gi = 0u; gi < min(ng, 16u); gi = gi + 1u) {
        let gp = dc.glow_pos[gi];
        let seg = world - c.eye.xyz;
        let len = length(seg);
        let dir = seg / max(len, 1e-3);
        let t = clamp(dot(gp.xyz - c.eye.xyz, dir), 0.0, len);
        let d = distance(c.eye.xyz + dir * t, gp.xyz) / max(gp.w, 1.0);
        col = col + dc.glow_col[gi].rgb * exp(-d * d) + dc.glow_col[gi].rgb * 0.25 * exp(-d * 0.35);
    }

    // 2. Bounce light: the traced irradiance against the flat ambient the
    // game assumed, on the ambient share.
    if (flags & 4u) != 0u {
        var g: vec3<f32>;
        if (flags & 64u) != 0u {
            // Old: a ratio per colour channel. A channel the ambient barely
            // has (a dim green) got up to 1.8x while the others got 0.6x:
            // rooms washed purple or magenta.
            g = clamp(irr / max(c.ambient.rgb, vec3<f32>(0.05)), vec3<f32>(0.6), vec3<f32>(1.8));
        } else {
            // Brightness from the luminance ratio; the bounce's own colour
            // only as a mild tint against the ambient's.
            let li = luma(irr);
            let la = max(luma(c.ambient.rgb), 0.05);
            let gl = clamp(li / la, 0.6, 1.8);
            let ti = irr / max(li, 1e-4);
            let ta = max(c.ambient.rgb, vec3<f32>(1e-3)) / max(luma(c.ambient.rgb), 1e-3);
            let tint = clamp(ti / ta, vec3<f32>(0.8), vec3<f32>(1.25));
            g = gl * mix(vec3<f32>(1.0), tint, c.ambient.w);
        }
        col = col * mix(vec3<f32>(1.0), g, c.tune0.z);
    }

    // 3. PBR highlights from the game's lights and traced reflections.
    let albedo = clamp(base * 1.4, vec3<f32>(0.0), vec3<f32>(1.0));
    var f0 = mix(pbr_f0(albedo, metallic), vec3<f32>(0.028), skin);
    if info.x <= 0.75 {
        f0 = pbr_fuzz_f0(pbr_dull(f0, albedo, roughness, metallic), nr.w);
    }
    var spec = vec3<f32>(0.0);
    for (var i = 0u; i < min(lights, 3u); i = i + 1u) {
        var vis = 1.0;
        if (flags & 1u) != 0u {
            vis = vis_ao[i];
        }
        spec = spec + highlight(n, v, c.light_dir[i].xyz, f0, roughness) * c.light_col[i].rgb * vis;
    }
    col = col * (1.0 - metallic * c.tune1.y) + spec * c.tune0.w;
    if (flags & 8u) != 0u && refl.a >= 0.0 {
        let n_dot_v = max(abs(dot(n, v)), 1e-4);
        let r = clamp(roughness, PBR_MIN_ROUGHNESS, 1.0);
        let w = pbr_env_brdf(f0, r, n_dot_v);
        let so = clamp(pow(n_dot_v + ao, exp2(-16.0 * r - 1.0)) - 1.0 + ao, 0.0, 1.0);
        col = col + refl.rgb * w * so * c.tune1.x * (1.0 - 0.7 * skin);
    }

    // Debug views (SOR_RT_VIEW).
    let view = u32(c.eye.w);
    if view == 1u {
        col = vis_ao.rgb;
    } else if view == 2u {
        col = vec3<f32>(ao);
    } else if view == 3u {
        col = irr * 0.5;
    } else if view == 4u {
        col = max(refl.rgb, vec3<f32>(0.0));
    } else if view == 5u {
        col = n * 0.5 + 0.5;
    } else if view == 6u {
        col = vec3<f32>(roughness, metallic, select(0.0, 1.0, level));
    } else if view == 7u {
        col = vec3<f32>(keep);
    } else if view == 9u {
        let dl = textureLoad(dyn_light, p, 0);
        col = vec3<f32>(dl.rgb * 0.5);
    }
    // GS colour steps (the target holds rgb / 255).
    return vec4<f32>(round(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0) / 255.0, 1.0);
}
