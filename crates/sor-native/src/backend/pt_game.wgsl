// Path tracing in the game frame (`rt::game`, path tracing on): the
// prepass with the extra targets the path tracer and DLSS Ray
// Reconstruction need, and the composite of the path-traced colour.
//
// Prepended: pbr.wgsl.

// ---------------------------------------------------------------- prepass

struct PtPreFrame {
    // World -> (texel x, texel y, depth value, w) before the divide, this
    // frame and last frame.
    pixel_from_world: mat4x4<f32>,
    prev_pixel_from_world: mat4x4<f32>,
    // Target size in texels (xy); z: wet ground level (0..3), w: +1 / -1,
    // the sign of world y that points up.
    size: vec4<f32>,
    // Eye position (xyz).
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
    // 4 metal, 8 ao).
    maps: vec4<f32>,
    // x: albedo layer (-1: none, use `base`), y: 1 = level (vertex colour
    // is baked light), 0.5 = character (vertex colour is the game's light).
    pt: vec4<f32>,
    // Linear colour when there is no albedo layer.
    base: vec4<f32>,
    // Alpha test: x albedo layer, y cut-off in its alpha (0: none).
    cut: vec4<f32>,
}

@group(0) @binding(0) var<uniform> pf: PtPreFrame;
@group(1) @binding(0) var<uniform> pd: PtPreDraw;
@group(2) @binding(0) var pack_maps: texture_2d_array<f32>;
@group(2) @binding(1) var pack_samp: sampler;
// The game's textures, 256 x 256 per layer, as drawn (display-referred).
@group(2) @binding(2) var albedo_layers: texture_2d_array<f32>;

struct PtPreOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) prev_world: vec3<f32>,
    @location(4) color: vec4<f32>,
}

@vertex
fn vs_pt(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) prev: vec3<f32>, @location(4) color: vec4<f32>) -> PtPreOut {
    let w = (pd.model * vec4<f32>(p, 1.0)).xyz;
    let h = pf.pixel_from_world * vec4<f32>(w, 1.0);
    var o: PtPreOut;
    o.pos = vec4<f32>(h.x * 2.0 / pf.size.x - h.w, h.w - h.y * 2.0 / pf.size.y, h.z, h.w);
    o.normal = (pd.model * vec4<f32>(n, 0.0)).xyz;
    o.world = w;
    o.uv = uv;
    o.prev_world = (pd.model * vec4<f32>(prev, 1.0)).xyz;
    o.color = color;
    return o;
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

@fragment
fn fs_pt(i: PtPreOut) -> PtPreTargets {
    let dp1 = dpdx(i.world);
    let dp2 = dpdy(i.world);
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
    // See-through texels of alpha-tested draws: no surface here.
    let cut_a = textureSampleGrad(albedo_layers, pack_samp, i.uv, i32(max(pd.cut.x, 0.0)), du1, du2).a;
    if pd.cut.y > 0.0 && cut_a < pd.cut.y {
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
    if pd.maps.x >= 0.0 {
        let layer = i32(pd.maps.x) * 2;
        let bits = u32(pd.maps.y);
        if (bits & 1u) != 0u {
            let t = textureSampleGrad(pack_maps, pack_samp, i.uv, layer, du1, du2).xyz * 2.0 - 1.0;
            let dp2perp = cross(dp2, n);
            let dp1perp = cross(n, dp1);
            let tt = dp2perp * du1.x + dp1perp * du2.x;
            let bb = dp2perp * du1.y + dp1perp * du2.y;
            let m = max(dot(tt, tt), dot(bb, bb));
            if m > 1e-30 {
                let k = inverseSqrt(m);
                n = normalize(tt * (k * t.x) + bb * (k * t.y) + n * max(t.z, 0.05));
                if relief {
                    n = relief_normal(n, pf.eye.xyz - i.world, dp1, dp2);
                }
            }
        }
        let orm = textureSampleGrad(pack_maps, pack_samp, i.uv, layer + 1, du1, du2);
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
    }
    var albedo = pd.base.rgb;
    if pd.pt.x >= 0.0 {
        let t = textureSampleGrad(albedo_layers, pack_samp, i.uv, i32(pd.pt.x), du1, du2).rgb;
        albedo = pow(max(t, vec3<f32>(0.0)), vec3<f32>(2.2));
    }
    if pf.room_lo.w > 0.5 && pd.params.z <= 0.75 {
        albedo = min(albedo * select(pf.room_lo.w, pd.cut.z, pd.cut.z > 0.0), vec3<f32>(0.9));
    }
    if pf.room_lo.w > 0.5 && pf.room_hi.w > 0.5 && pd.params.z > 0.75 {
        // This level's stored light is paint too: its hue stays.
        albedo = albedo * pow(i.color.rgb / max(max(i.color.r, max(i.color.g, i.color.b)), 1e-3), vec3<f32>(2.2));
    }
    albedo = albedo * mix(1.0, 0.55, wet);
    var mv = vec2<f32>(0.0);
    let c = pf.pixel_from_world * vec4<f32>(i.world, 1.0);
    let pr = pf.prev_pixel_from_world * vec4<f32>(i.prev_world, 1.0);
    if c.w > 0.0 && pr.w > 0.0 {
        mv = c.xy / c.w - pr.xy / pr.w;
    }
    var o: PtPreTargets;
    rough = mix(rough, 0.05, wet);
    o.normal_rough = vec4<f32>(pbr_oct_encode(n), rough, metal);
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
    // tonemapped colour, 1 raw [0, 1], 2 normals, 3 motion, 4 match mask).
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

// Linear HDR to the game's display-referred range: identity up to 0.8 (so
// a surface the path tracer lights as the PS2 did keeps its colour), then
// a Reinhard shoulder that reaches 1 only at infinity, per channel.
fn pt_tonemap(x: vec3<f32>) -> vec3<f32> {
    let k = 0.8;
    let t = max(x - vec3<f32>(k), vec3<f32>(0.0)) / (1.0 - k);
    let s = vec3<f32>(k) + (1.0 - k) * t / (vec3<f32>(1.0) + t);
    return select(max(x, vec3<f32>(0.0)), s, x > vec3<f32>(k));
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
    let matched = pdp > 0.0 && gd - pdp <= max(pc.misc.y, pdp * pc.misc.x);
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
    } else {
        col = pow(pt_tonemap(c.rgb * pc.misc.z), vec3<f32>(1.0 / 2.2));
    }
    // GS colour steps (the target holds rgb / 255).
    return vec4<f32>(round(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0) / 255.0, 1.0);
}
