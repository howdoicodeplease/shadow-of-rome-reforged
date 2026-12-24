// Path tracing in the game frame (`rt::game`, path tracing on): the
// prepass with the extra targets the path tracer and DLSS Ray
// Reconstruction need, and the composite of the path-traced colour.
//
// Prepended: pbr.wgsl, pt_match.wgsl.

// ---------------------------------------------------------------- prepass

struct PtPreFrame {
    // World -> (texel x, texel y, depth value, w) before the divide, this
    // frame and last frame.
    pixel_from_world: mat4x4<f32>,
    prev_pixel_from_world: mat4x4<f32>,
    // Target size in texels (xy); z: wet ground level (0..3), w: +1 / -1,
    // the sign of world y that points up.
    size: vec4<f32>,
    // Eye position (xyz), w: 1 = fine strands on hair.
    eye: vec4<f32>,
    // Direction to the key light (xyz), w = 1 when there is one.
    key_light: vec4<f32>,
    // The inside of an area with real lights (`rt::relight`): xyz corners,
    // room_hi.w: 1 = the stored light's hue is the surface's paint.
    // room_lo.w 0 = off, else how much lighter characters' textures are taken. The painted view outside it is left as it is.
    room_lo: vec4<f32>,
    room_hi: vec4<f32>,
}

// `game::PreDraw` (the hybrid prepass's record, whose padding carries the
// path tracer's two extra vectors).
struct PtPreDraw {
    // Object -> world (identity for meshes already in world space).
    model: mat4x4<f32>,
    // roughness, metallic, kind (0.5 = character/object, 1 = level), shiny.
    params: vec4<f32>,
    // Texture-pack maps: slot (-1 none), bits (1 normal, 2 roughness,
    // 4 metal, 8 ao), 1 when the texture clamps to its edge, the side it is
    // drawn from (`pre_far_side`).
    maps: vec4<f32>,
    // x: albedo layer (-1: none, use `base`), y: 1 = level (vertex colour
    // is baked light), 0.5 = character (vertex colour is the game's light).
    pt: vec4<f32>,
    // Linear colour when there is no albedo layer.
    base: vec4<f32>,
    // Alpha test: x albedo layer, y cut-off in its alpha (0: none).
    cut: vec4<f32>,
    // Natural ground (pbr.wgsl `seam_uv`); its height is in layer w.
    seam: vec4<f32>,
}

@group(0) @binding(0) var<uniform> pf: PtPreFrame;
@group(1) @binding(0) var<uniform> pd: PtPreDraw;
@group(2) @binding(0) var pack_maps: texture_2d_array<f32>;
@group(2) @binding(1) var pack_samp: sampler;
// The game's textures, 256 x 256 per layer, as drawn (display-referred).
@group(2) @binding(2) var albedo_layers: texture_2d_array<f32>;

struct PtPreOut {
    // The same to the last digit in every pipeline: `fs_pt_depth`.
    @invariant @builtin(position) pos: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) prev_world: vec3<f32>,
    @location(4) color: vec4<f32>,
}

@vertex
fn vs_pt(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) prev: vec3<f32>, @location(4) color: vec4<f32>) -> PtPreOut {
    let w = (pd.model * vec4<f32>(p, 1.0)).xyz;
    let h = pf.pixel_from_world * vec4<f32>(seam_lift(pd.seam, w, pf.eye.xyz), 1.0);
    var o: PtPreOut;
    o.pos = vec4<f32>(h.x * 2.0 / pf.size.x - h.w, h.w - h.y * 2.0 / pf.size.y, h.z, h.w);
    o.normal = (pd.model * vec4<f32>(n, 0.0)).xyz;
    o.world = w;
    o.uv = uv;
    o.prev_world = (pd.model * vec4<f32>(prev, 1.0)).xyz;
    o.color = color;
    return o;
}

// Where the draw's texture is read: textures that clamp to their edge stay
// inside (the layers' sampler repeats: hair whose ends run past the edge
// showed the other end of the texture, dark holes on the crown).
fn pt_uv(uv: vec2<f32>) -> vec2<f32> {
    return select(uv, clamp(uv, vec2<f32>(0.5 / 256.0), vec2<f32>(1.0 - 0.5 / 256.0)), pd.maps.z > 0.5);
}

struct PtPreTargets {
    @location(0) normal_rough: vec4<f32>,
    @location(1) info: vec4<f32>,
    // Linear base colour.
    @location(2) albedo: vec4<f32>,
    // Baked vertex light (display-referred, 1 = the PS2's 0x80), a = 1 on
    // level geometry.
    @location(3) bake: vec4<f32>,
    // Current minus previous position, texels.
    @location(4) motion: vec4<f32>,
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

// One mip sharper than this pass's own pixels ask for: its pixels are moved
// about and gathered over frames, often into a bigger picture (DLSS).
const SHARP: f32 = 0.5;

struct PtHair {
    // 0: no hair here.
    amount: f32,
    // This strand's shade and lean, 0..1 (0.5: too far away to tell).
    strand: f32,
    lean: f32,
    // The way the strand runs, in texture space.
    along: vec2<f32>,
}

// Strand hair, as the raster pass finds it (model_material.wgsl): sor-matgen
// stores the way the painted hair runs in the normal map's alpha, 255
// everywhere else.
fn pt_hair(uv: vec2<f32>, du1: vec2<f32>, du2: vec2<f32>) -> PtHair {
    var h = PtHair(0.0, 0.5, 0.5, vec2<f32>(1.0, 0.0));
    if pd.maps.x < 0.0 || pd.params.z > 0.75 || (u32(pd.maps.y) & 1u) == 0u {
        return h;
    }
    let a = textureSampleGrad(pack_maps, pack_samp, pt_uv(uv), i32(pd.maps.x) * 2, du1 * SHARP, du2 * SHARP).a;
    if a >= 0.998 {
        return h;
    }
    h.amount = 1.0 - smoothstep(0.97, 0.998, a);
    let phi = a * (255.0 / 254.0) * 3.14159265;
    h.along = vec2<f32>(cos(phi), sin(phi));
    // The fine strands are a setting (F1 > Strand hair); that hair is not
    // skin, cloth or metal is not.
    if pf.eye.w < 0.5 {
        return h;
    }
    // Thin across, long along, in texels of a 512 wide map.
    let across = vec2<f32>(-h.along.y, h.along.x) * 512.0 * 2.5;
    let q = vec2<f32>(dot(uv, across), dot(uv, h.along) * 512.0 * 0.12);
    // Faded out where the strands would shimmer (far away).
    let fade = 1.0 - smoothstep(0.6, 1.6, abs(dot(du1, across)) + abs(dot(du2, across)));
    h.strand = mix(0.5, rt_wet_noise(q) * 0.7 + rt_wet_noise(q * vec2<f32>(2.3, 1.7) + vec2<f32>(3.1, 7.7)) * 0.3, fade);
    h.lean = mix(0.5, rt_wet_noise(q + vec2<f32>(17.3, 5.9)), fade);
    return h;
}

// The texture's alpha, 1 = solid.
fn pt_alpha(uv: vec2<f32>, du1: vec2<f32>, du2: vec2<f32>) -> f32 {
    return textureSampleLevel(albedo_layers, pack_samp, pt_uv(uv), i32(max(pd.pt.x, 0.0)), 0.0).a;
}

// The surface's linear colour, before wetness (`uv`: where its texture is read).
fn pt_albedo(i: PtPreOut, uv: vec2<f32>, du1: vec2<f32>, du2: vec2<f32>, hair: PtHair) -> vec3<f32> {
    var albedo = pd.base.rgb;
    if pd.pt.x >= 0.0 {
        let t = textureSampleGrad(albedo_layers, pack_samp, uv, i32(pd.pt.x), du1 * SHARP, du2 * SHARP).rgb;
        albedo = pow(max(t * (1.0 + (hair.strand - 0.5) * 0.55 * hair.amount), vec3<f32>(0.0)), vec3<f32>(2.2));
    }
    if pf.room_lo.w > 0.5 && pd.params.z <= 0.75 {
        albedo = min(albedo * select(pf.room_lo.w, abs(pd.cut.z), pd.cut.z != 0.0), vec3<f32>(0.9));
    }
    if pf.room_lo.w > 0.5 && pf.room_hi.w > 0.5 && pd.params.z > 0.75 {
        // This level's stored light is paint too: its hue stays.
        albedo = albedo * pow(i.color.rgb / max(max(i.color.r, max(i.color.g, i.color.b)), 1e-3), vec3<f32>(2.2));
    }
    return albedo;
}

// Alpha-blended parts (hair, fringes) in the game's two passes. First
// `fs_pt_solid`: texels the alpha test keeps are a surface, their colour laid
// over what is behind by their alpha. Then this one: the colour alone of the
// thinner texels, which leave the surface behind them in place.
@fragment
fn fs_pt_blend(i: PtPreOut) -> PtPreTargets {
    let du1 = dpdx(i.uv);
    let du2 = dpdy(i.uv);
    if pf.room_lo.w > 0.5 && (any(i.world < pf.room_lo.xyz) || any(i.world > pf.room_hi.xyz)) {
        discard;
    }
    let a = pt_alpha(i.uv, du1, du2);
    if pd.cut.y <= 0.0 || a >= pd.cut.y {
        discard;
    }
    let c = pt_albedo(i, pt_uv(i.uv), du1, du2, pt_hair(i.uv, du1, du2));
    var o: PtPreTargets;
    // Only the colour is written; the rest is masked off.
    o.normal_rough = vec4<f32>(0.0);
    o.info = vec4<f32>(0.0);
    o.albedo = vec4<f32>(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), a);
    o.bake = vec4<f32>(0.0);
    o.motion = vec4<f32>(0.0);
    return o;
}

// The level's depth alone, drawn first: its surfaces (`fs_pt` again, where
// the depth is equal) are then worked out once a pixel, not once for every
// wall behind another. Leaves out what `pt_surface` does (by a hair more
// where that turns on a sum), so no depth is left without its surface.
@fragment
fn fs_pt_depth(i: PtPreOut) {
    let dp1 = dpdx(i.world);
    let dp2 = dpdy(i.world);
    let du1 = dpdx(i.uv);
    let du2 = dpdy(i.uv);
    let v = pf.eye.xyz - i.world;
    let side = pd.maps.w;
    if side != 0.0 && (pre_far_side(side, i.normal, v, dp1, dp2) || (side < 1.5 && side * dot(i.normal, v) < 1e-6 * length(v))) {
        discard;
    }
    var uv = pt_uv(i.uv);
    if pd.seam.x > 0.0 && (pd.cut.y > 0.0 || (u32(pd.seam.x) & 4u) != 0u) {
        let g = seam_uv(albedo_layers, pack_samp, i32(pd.seam.w), pd.seam, uv, du1, du2);
        if (u32(pd.seam.x) & 4u) != 0u && !seam_covers(i.color.a - 1e-5, g.z) {
            discard;
        }
        uv = g.xy;
    }
    if pd.cut.y > 0.0 && textureSampleLevel(albedo_layers, pack_samp, uv, i32(max(pd.cut.x, 0.0)), 0.0).a < pd.cut.y {
        discard;
    }
    if pf.room_lo.w > 0.5 && (any(i.world < pf.room_lo.xyz + 1e-2) || any(i.world > pf.room_hi.xyz - 1e-2)) {
        discard;
    }
}

@fragment
fn fs_pt(i: PtPreOut) -> PtPreTargets {
    return pt_surface(i);
}

@fragment
fn fs_pt_solid(i: PtPreOut) -> PtPreTargets {
    var o = pt_surface(i);
    o.albedo.a = pt_alpha(i.uv, dpdx(i.uv), dpdy(i.uv));
    return o;
}

fn pt_surface(i: PtPreOut) -> PtPreTargets {
    let dp1 = dpdx(i.world);
    let dp2 = dpdy(i.world);
    let far_side = pre_far_side(pd.maps.w, i.normal, pf.eye.xyz - i.world, dp1, dp2);
    var n = i.normal;
    let l = length(n);
    n = select(vec3<f32>(0.0, 1.0, 0.0), n / l, l > 1e-8);
    let relief = l > 1.1 && pd.pt.y > 0.75;
    if relief {
        n = relief_normal(n, pf.eye.xyz - i.world, dp1, dp2);
    } else if dot(n, pf.eye.xyz - i.world) < 0.0 {
        n = -n;
    }
    if pd.cut.z > 0.0 {
        // People in the level mesh: see `rt/people.rs`.
        n = normalize(vec3<f32>(0.0, 1.0, 0.0) + n * pd.cut.w);
    }
    let du1 = dpdx(i.uv);
    let du2 = dpdy(i.uv);
    var uv = pt_uv(i.uv);
    if pd.seam.x > 0.0 {
        let g = seam_uv(albedo_layers, pack_samp, i32(pd.seam.w), pd.seam, uv, du1, du2);
        if (u32(pd.seam.x) & 4u) != 0u && !seam_covers(i.color.a, g.z) {
            discard;
        }
        uv = g.xy;
    }
    // See-through texels of alpha-tested draws: no surface here.
    let cut_a = textureSampleLevel(albedo_layers, pack_samp, uv, i32(max(pd.cut.x, 0.0)), 0.0).a;
    if far_side || (pd.cut.y > 0.0 && cut_a < pd.cut.y) {
        discard;
    }
    if pf.room_lo.w > 0.5 && (any(i.world < pf.room_lo.xyz) || any(i.world > pf.room_hi.xyz)) {
        discard;
    }
    // Wet ground (levels only), from the geometric normal.
    let wet = select(0.0, rt_wetness(i.world, n, pf.size.z, pf.size.w), pd.params.z > 0.75);
    var rough = pd.params.x;
    var metal = pd.params.y;
    var ao = 1.0;
    var bump = 1.0;
    var sss = 0.0;
    let hair = pt_hair(i.uv, du1, du2);
    if pd.maps.x >= 0.0 {
        let layer = i32(pd.maps.x) * 2;
        let bits = u32(pd.maps.y);
        if (bits & 1u) != 0u {
            let t = textureSampleGrad(pack_maps, pack_samp, uv, layer, du1 * SHARP, du2 * SHARP).xyz * 2.0 - 1.0;
            let dp2perp = cross(dp2, n);
            let dp1perp = cross(n, dp1);
            let tt = dp2perp * du1.x + dp1perp * du2.x;
            let bb = dp2perp * du1.y + dp1perp * du2.y;
            let m = max(dot(tt, tt), dot(bb, bb));
            if m > 1e-30 {
                let k = inverseSqrt(m);
                let g = n;
                n = normalize(tt * (k * t.x) + bb * (k * t.y) + n * max(t.z, 0.05));
                if hair.amount > 0.0 {
                    // Each strand is a thin cylinder: its normals fan out
                    // across it, so together they catch the light as a broken
                    // band over the hair, not as one smooth cap.
                    let along = (tt * hair.along.x + bb * hair.along.y) * k;
                    let across = cross(g, along);
                    let w = across * (hair.strand - 0.5) * 1.1 + along * (hair.lean - 0.5) * 0.4;
                    n = normalize(n + w * hair.amount);
                    // Never away from the eye (seen edge-on).
                    let e = normalize(pf.eye.xyz - i.world);
                    n = normalize(n + e * max(0.05 - dot(n, e), 0.0));
                }
                if relief {
                    n = relief_normal(n, pf.eye.xyz - i.world, dp1, dp2);
                }
            }
        }
        let orm = textureSampleGrad(pack_maps, pack_samp, uv, layer + 1, du1 * SHARP, du2 * SHARP);
        if (bits & 2u) != 0u {
            rough = orm.r;
        }
        if (bits & 4u) != 0u {
            metal = orm.g;
        }
        if (bits & 8u) != 0u {
            ao = orm.b;
        }
        // Skin (subsurface scattering), models only.
        if (bits & 16u) != 0u && pd.params.z <= 0.75 {
            sss = orm.a;
        }
        // Hair is never metal, and shines softly, each strand its own: one
        // even sheen made short black hair a grey helmet.
        metal = metal * (1.0 - hair.amount);
        rough = mix(rough, 0.5 + 0.35 * hair.strand, hair.amount);
    }
    var albedo = pt_albedo(i, uv, du1, du2, hair);
    if pd.params.z <= 0.75 && pd.params.w > 0.5 {
        let gear = pbr_gear(pt_alpha(i.uv, du1, du2), sss, albedo, rough) * (1.0 - hair.amount);
        metal = max(metal, gear);
        rough = mix(rough, min(rough, 0.42), gear);
    }
    if pd.params.z <= 0.75 {
        albedo = pbr_metal_colour(albedo, metal);
    }
    // Very dark skin shows its shape by its shine (the game gives it a strong,
    // narrow one), not by its colour.
    let dark = 1.0 - smoothstep(0.0, 0.06, dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722)));
    // Only where the skin all around is that dark: tanned skin glared white in
    // the sun, and the painted hollows of a pale face (eyes, ears) turned to
    // blue-grey glass.
    var around = albedo;
    if pd.pt.x >= 0.0 {
        around = min(albedo * 1.5, vec3<f32>(1.0));
        let wide = textureSampleLevel(albedo_layers, pack_samp, pt_uv(i.uv), i32(pd.pt.x), 4.0).rgb;
        let lift = select(1.0, select(pf.room_lo.w, abs(pd.cut.z), pd.cut.z != 0.0), pf.room_lo.w > 0.5);
        around = max(around, pow(max(wide, vec3<f32>(0.0)), vec3<f32>(2.2)) * lift);
    }
    let black = 1.0 - smoothstep(0.0, 0.035, dot(around, vec3<f32>(0.2126, 0.7152, 0.0722)));
    rough = mix(rough, min(rough, 0.38), black * sss * (1.0 - hair.amount));
    // Dark hair is painted near black, for the game's doubling light: as a
    // real surface it is a black hole. Brought up to dark brown hair, so its
    // shape and its painted strands show. Not where it thins out over skin.
    let hair_lum = dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722));
    // Judged by the strongest channel: the red-brown tips of blond hair are
    // dark to the eye but no black hole, and the lift turned them skin pink.
    let hair_top = max(albedo.r, max(albedo.g, albedo.b));
    let lift = hair.amount * (1.0 - smoothstep(0.015, 0.09, max(hair_lum, hair_top * 0.9)));
    albedo = mix(albedo, mix(vec3<f32>(hair_lum), albedo, 0.75) * 3.2 + vec3<f32>(0.0035, 0.0024, 0.0017), lift);
    albedo = albedo * mix(1.0, 0.55, wet);
    var mv = vec2<f32>(0.0);
    let c = pf.pixel_from_world * vec4<f32>(i.world, 1.0);
    let pr = pf.prev_pixel_from_world * vec4<f32>(i.prev_world, 1.0);
    if c.w > 0.0 && pr.w > 0.0 {
        mv = c.xy / c.w - pr.xy / pr.w;
    }
    var o: PtPreTargets;
    rough = mix(rough, 0.05, wet);
    // Metal -1: a painted figure, matte (`PBR_MATTE`).
    // So is dark hair: any sheen at all, on heads this smooth, covers the
    // painted strands with a grey gloss.
    // Blond hair too: the blue of the night sky on its red-brown ends turned
    // them pink. The strands of F1 > Strand hair catch the light themselves.
    let matte_hair = hair.amount > 0.5 && (dark > 0.35 || pf.eye.w < 0.5);
    if pd.params.z <= 0.75 {
        metal = pbr_fuzz(rough, metal, sss);
        // Skin sheds most of a low sun the same way (sweat, down, pores): a
        // bare shoulder glared white. Paint far darker than the skin around it
        // (stubble, a brow, a hollow) shines not at all, nearly black skin
        // twice as much, as in the game. Wet eyes keep theirs.
        if metal <= 0.0 && rough > 0.25 {
            let less = mix(mix(0.26, 0.4, dark), 0.12, black);
            metal = min(metal, -less * smoothstep(0.2, 0.5, sss));
        }
    }
    o.normal_rough = vec4<f32>(pbr_oct_encode(n), rough, select(metal, -1.0, pd.cut.z > 0.0 || matte_hair));
    o.info = vec4<f32>(pd.params.z, pd.params.w, ao, bump * 0.5);
    // a: 1 - skin amount (1 = no subsurface scattering).
    o.albedo = vec4<f32>(clamp(albedo, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0 - sss);
    // Baked light: levels' vertex colour (a = 1); characters' game vertex
    // light (a = 0.5, `pt.y` 0.5), so they keep the PS2's lighting share.
    o.bake = select(vec4<f32>(0.0), vec4<f32>(i.color.rgb, select(0.5, 1.0, pd.pt.y > 0.75)), pd.pt.y > 0.25);
    if pf.room_lo.w > 0.5 && pd.params.z <= 0.75 {
        // A character in an area with real lights: only the faint fill.
        o.bake = vec4<f32>(0.0, 0.0, 0.0, 0.1);
    }
    if pf.room_lo.w > 0.5 && pd.params.z > 0.75 && pd.params.w > 0.5 {
        // A bright window pane: its stored light is its own.
        o.bake = vec4<f32>(i.color.rgb, 0.2);
    }
    o.motion = vec4<f32>(mv, 0.0, 0.0);
    return o;
}

// -------------------------------------------------------------- composite

struct PtComp {
    // Depth match tolerance: relative, absolute; exposure; view (0 the
    // tonemapped colour, 1 raw [0, 1], 2 normals, 3 motion, 4 match mask,
    // 5 the colour with no tone curve).
    misc: vec4<f32>,
    // xy: where this pixel's colour is in `hdr`, relative to the pixel
    // (texels; minus the jitter for Ray Reconstruction's unjittered
    // picture, read bilinearly), else 0.
    shift: vec4<f32>,
}

@group(0) @binding(0) var<uniform> pc: PtComp;
@group(0) @binding(1) var game_depth: texture_depth_2d;
@group(0) @binding(2) var pre_depth: texture_depth_2d;
@group(0) @binding(3) var hdr: texture_2d<f32>;

@vertex
fn vs_pt_full(@builtin(vertex_index) v: u32) -> @builtin(position) vec4<f32> {
    let x = f32((v << 1u) & 2u);
    let y = f32(v & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

@fragment
fn fs_pt_comp(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy);
    // The path tracer may cover only the top rows (the ones on screen).
    if any(vec2<u32>(p) >= textureDimensions(pre_depth)) {
        discard;
    }
    let pdp = textureLoad(pre_depth, p, 0);
    let gd = textureLoad(game_depth, p, 0);
    let matched = traced_at(game_depth, pre_depth, p, gd, pdp, pc.misc.xy);
    let view = u32(pc.misc.w);
    if view == 4u {
        return vec4<f32>(select(1.0, 0.0, matched), select(0.0, 1.0, matched), 0.0, 1.0);
    }
    if !matched {
        discard;
    }
    var c = textureLoad(hdr, p, 0);
    if any(pc.shift.xy != vec2<f32>(0.0)) {
        // Bilinear at the shifted spot, clamped to the picture, from taps
        // on the same surface only (prepass depth close to this pixel's):
        // a tap across an edge (another surface, or nothing traced, which
        // is black) left dark or light outlines.
        let hi = vec2<i32>(textureDimensions(hdr)) - vec2<i32>(1);
        let q = vec2<f32>(p) + pc.shift.xy;
        let q0 = floor(q);
        let f = q - q0;
        var acc = vec4<f32>(0.0);
        var wsum = 0.0;
        for (var k = 0; k < 4; k++) {
            let o = vec2<i32>(k & 1, k >> 1);
            let t = clamp(vec2<i32>(q0) + o, vec2<i32>(0), hi);
            let w = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
            let td = textureLoad(pre_depth, t, 0);
            let same = td > 0.0 && abs(td - pdp) <= max(pc.misc.y, pdp * pc.misc.x) * 4.0;
            if same && w > 0.0 {
                acc += textureLoad(hdr, t, 0) * w;
                wsum += w;
            }
        }
        if wsum > 1e-4 {
            c = acc / wsum;
        }
    }
    var col = vec3<f32>(0.0);
    if view == 1u {
        col = c.rgb;
    } else if view == 2u {
        col = c.rgb * 0.5 + 0.5;
    } else if view == 3u {
        col = vec3<f32>(abs(c.xy) * 0.25, 0.0);
    } else if view == 5u {
        // Still noisy, for Ray Reconstruction at the end of the frame
        // (`rr_up.wgsl`): the tone curve and the steps come after it.
        return vec4<f32>(pow(max(c.rgb * pc.misc.z, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)), 1.0);
    } else {
        col = pow(pt_tonemap(c.rgb * pc.misc.z), vec3<f32>(1.0 / 2.2));
    }
    // GS colour steps (the target holds rgb / 255).
    return vec4<f32>(round(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0) / 255.0, 1.0);
}
