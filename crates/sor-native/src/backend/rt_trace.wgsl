// The trace pass: one compute invocation per trace-resolution pixel.
// Reads the thin prepass (depth, normal + roughness), casts
//   - up to three shadow rays (one per shadowed light),
//   - one diffuse ray that gives both ambient occlusion and bounce light,
//   - one reflection ray for smooth surfaces,
// and writes the raw (noisy) results for the denoiser. Inline ray queries
// only: no recursion, no shader tables, one bounce per ray with last frame's
// bounce light fed back in at the hit, which converges to many bounces over
// a few frames at the cost of one.
//
// Prepended: `enable wgpu_ray_query;`, pbr.wgsl, rt_common.wgsl.

struct RtVertex {
    pos: vec3<f32>,
    color: u32,
    normal: vec3<f32>,
    pad0: u32,
    uv: vec2<f32>,
    pad1: vec2<f32>,
}

struct RtInstance {
    first_index: u32,
    base_vertex: u32,
    material: u32,
    // bit 0: dynamic pool.
    flags: u32,
}

@group(0) @binding(1) var g_depth: texture_depth_2d;
@group(0) @binding(2) var g_normal: texture_2d<f32>;
@group(0) @binding(3) var out_vis: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(4) var out_gi: texture_storage_2d<rgba16float, write>;
@group(0) @binding(5) var out_refl: texture_storage_2d<rgba16float, write>;
@group(0) @binding(6) var out_geo: texture_storage_2d<rgba16float, write>;
@group(0) @binding(7) var prev_gi: texture_2d<f32>;
@group(0) @binding(8) var prev_geo: texture_2d<f32>;

@group(1) @binding(0) var tlas: acceleration_structure;
@group(1) @binding(1) var<storage, read> s_verts: array<RtVertex>;
@group(1) @binding(2) var<storage, read> s_idx: array<u32>;
@group(1) @binding(3) var<storage, read> d_verts: array<RtVertex>;
@group(1) @binding(4) var<storage, read> d_idx: array<u32>;
@group(1) @binding(5) var<storage, read> instances: array<RtInstance>;
@group(1) @binding(6) var<storage, read> materials: array<PbrMaterial>;
@group(1) @binding(7) var albedo_layers: texture_2d_array<f32>;
@group(1) @binding(8) var albedo_samp: sampler;

const MASK_SHADOW: u32 = 1u;
const MASK_ALL: u32 = 0xffu;
const RAY_TERMINATE_ON_FIRST_HIT: u32 = 4u;

struct Surface {
    position: vec3<f32>,
    normal: vec3<f32>,
    albedo: vec4<f32>,
    emissive: vec3<f32>,
    flags: u32,
    vcolor: vec3<f32>,
}

struct Tri {
    a: RtVertex,
    b: RtVertex,
    c: RtVertex,
}

// The corners of a triangle: one look at which pool for all three.
fn fetch_tri(inst: RtInstance, prim: u32) -> Tri {
    let slot = inst.first_index + prim * 3u;
    let base = inst.base_vertex;
    if (inst.flags & 1u) != 0u {
        return Tri(d_verts[base + d_idx[slot]], d_verts[base + d_idx[slot + 1u]], d_verts[base + d_idx[slot + 2u]]);
    }
    return Tri(s_verts[base + s_idx[slot]], s_verts[base + s_idx[slot + 1u]], s_verts[base + s_idx[slot + 2u]]);
}

fn unpack_color(c: u32) -> vec4<f32> {
    return vec4<f32>(f32(c & 0xffu), f32((c >> 8u) & 0xffu), f32((c >> 16u) & 0xffu), f32(c >> 24u)) / 255.0;
}

// Texture alpha at a hit, for cut-out geometry (fences, grates, foliage).
fn hit_alpha(hit: RayIntersection) -> f32 {
    let inst = instances[hit.instance_custom_data + hit.geometry_index];
    let mat = materials[inst.material];
    if mat.albedo < 0 {
        return mat.base_color.a;
    }
    let b = vec3<f32>(1.0 - hit.barycentrics.x - hit.barycentrics.y, hit.barycentrics);
    let tri = fetch_tri(inst, hit.primitive_index);
    let uv = tri.a.uv * b.x + tri.b.uv * b.y + tri.c.uv * b.z;
    return textureSampleLevel(albedo_layers, albedo_samp, uv, mat.albedo, 0.0).a * mat.base_color.a;
}

// Closest hit along a ray, with alpha-tested geometry resolved.
fn trace(origin: vec3<f32>, dir: vec3<f32>, t_max: f32, mask: u32, any_hit: bool) -> RayIntersection {
    var rq: ray_query;
    let flags = select(0u, RAY_TERMINATE_ON_FIRST_HIT, any_hit);
    var reach = t_max;
    if rt_room() {
        reach = min(reach, rt_room_exit(origin, dir));
    }
    // A ray that is no ray (not a number, endless, or ending before it
    // starts) hits nothing: no graphics card has to make sense of it.
    let o2 = dot(origin, origin);
    let d2 = dot(dir, dir);
    let good = o2 < 1e30 && d2 > 0.0 && d2 < 1e30 && reach >= 0.0 && reach < 3e38;
    rayQueryInitialize(&rq, tlas, RayDesc(flags, select(0u, mask, good), 0.0, select(0.0, reach, good), select(vec3<f32>(0.0), origin, good), select(vec3<f32>(0.0, 1.0, 0.0), dir, good)));
    // Opaque meshes never stop here; only cut-out meshes (built non-opaque)
    // come back as candidates to be accepted or skipped by their texel.
    while rayQueryProceed(&rq) {
        let c = rayQueryGetCandidateIntersection(&rq);
        if hit_alpha(c) >= 0.5 {
            rayQueryConfirmIntersection(&rq);
        }
    }
    return rayQueryGetCommittedIntersection(&rq);
}

fn occluded(origin: vec3<f32>, dir: vec3<f32>, t_max: f32) -> bool {
    return trace(origin, dir, t_max, MASK_SHADOW, true).kind != RAY_QUERY_INTERSECTION_NONE;
}

fn surface_at(hit: RayIntersection, origin: vec3<f32>, dir: vec3<f32>) -> Surface {
    let inst = instances[hit.instance_custom_data + hit.geometry_index];
    let mat = materials[inst.material];
    let tri = fetch_tri(inst, hit.primitive_index);
    let v0 = tri.a;
    let v1 = tri.b;
    let v2 = tri.c;
    let b = vec3<f32>(1.0 - hit.barycentrics.x - hit.barycentrics.y, hit.barycentrics);
    let n_obj = v0.normal * b.x + v1.normal * b.y + v2.normal * b.z;
    var n = normalize(hit.object_to_world * vec4<f32>(n_obj, 0.0));
    // Rays can arrive at the back of single-sided PS2 geometry; shade the
    // side that was hit.
    if dot(n, dir) > 0.0 {
        n = -n;
    }
    let uv = v0.uv * b.x + v1.uv * b.y + v2.uv * b.z;
    let vc = unpack_color(v0.color) * b.x + unpack_color(v1.color) * b.y + unpack_color(v2.color) * b.z;
    var albedo = mat.base_color;
    if mat.albedo >= 0 {
        albedo *= textureSampleLevel(albedo_layers, albedo_samp, uv, mat.albedo, 0.0);
    }
    var s: Surface;
    s.position = origin + dir * hit.t;
    s.normal = n;
    s.albedo = albedo;
    s.emissive = mat.emissive;
    s.flags = mat.flags;
    s.vcolor = vc.rgb;
    return s;
}

fn ray_bias(position: vec3<f32>) -> f32 {
    return frame.p0.w + distance(position, frame.camera.xyz) * 1e-3;
}

// Light `i` of the frame at `p`: direction and distance, and the light
// arriving unshadowed (linear).
struct RoomLight {
    l: vec3<f32>,
    dist: f32,
    li: vec3<f32>,
}

fn room_light(i: u32, p: vec3<f32>) -> RoomLight {
    let g = frame.lights[i];
    var o: RoomLight;
    if g.pos_dir.w < 0.5 {
        o.l = g.pos_dir.xyz;
        o.dist = frame.p0.y;
        o.li = g.color.rgb;
        return o;
    }
    let d = g.pos_dir.xyz - p;
    o.dist = length(d);
    o.l = d / max(o.dist, 1e-4);
    if g.pos_dir.w >= 1000.0 {
        o.li = g.color.rgb * rt_window(o.l, o.dist, g.pos_dir.w - 1000.0, g.color.w);
    } else {
        o.li = g.color.rgb * rt_lamp(o.dist, g.color.w);
    }
    return o;
}

// Light reflected per unit albedo at a hit in an area with real lights:
// one light, picked by how much it would give unshadowed, one shadow ray.
fn room_direct(p: vec3<f32>, n: vec3<f32>, u: f32) -> vec3<f32> {
    let count = min(frame.counts.y, 32u);
    var w: array<f32, 32>;
    var sum = 0.0;
    for (var i = 0u; i < count; i += 1u) {
        let s = room_light(i, p);
        w[i] = rt_luma(s.li) * max(dot(n, s.l), 0.0);
        sum += w[i];
    }
    if sum <= 0.0 {
        return vec3<f32>(0.0);
    }
    var x = u * sum;
    var pick = 0u;
    for (var i = 0u; i < count; i += 1u) {
        if w[i] > 0.0 {
            pick = i;
            if x < w[i] {
                break;
            }
            x -= w[i];
        }
    }
    let s = room_light(pick, p);
    let bias = ray_bias(p);
    if trace(p + n * bias, s.l, s.dist - bias, MASK_ALL, true).kind != RAY_QUERY_INTERSECTION_NONE {
        return vec3<f32>(0.0);
    }
    return s.li * (max(dot(n, s.l), 0.0) * sum / w[pick]);
}

fn room_albedo(s: Surface) -> vec3<f32> {
    var a = s.albedo.rgb;
    if (s.flags & PBR_PRELIT) == 0u {
        a = a * s.vcolor;
    }
    return pow(clamp(a, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
}

// A hit in an area with real lights: its direct light, one more bounce with
// the light there, and the constant rest. Nothing is read back from the
// screen, so the light is the same wherever the camera looks.
fn room_hit(s: Surface, pixel: vec2<i32>, dim: u32) -> vec3<f32> {
    let u = rt_rand2(pixel, frame.counts.x, dim);
    var light = room_direct(s.position, s.normal, u.x);
    let dir = rt_cosine_dir(s.normal, rt_rand2(pixel, frame.counts.x, dim + 1u));
    let o = s.position + s.normal * ray_bias(s.position);
    let hit = trace(o, dir, frame.p0.y, MASK_ALL, false);
    if hit.kind != RAY_QUERY_INTERSECTION_NONE {
        let t = surface_at(hit, o, dir);
        light += room_albedo(t) * (room_direct(t.position, t.normal, u.y) + frame.room_ambient.rgb);
    } else if rt_outdoors() {
        light += rt_room_sky(o, dir);
    }
    return s.emissive + room_albedo(s) * light;
}

// Light arriving from a hit surface toward the ray origin.
fn shade_hit(s: Surface, pixel: vec2<i32>, dim: u32) -> vec3<f32> {
    if rt_room() {
        return room_hit(s, pixel, dim);
    }
    var out = s.emissive;
    if (s.flags & PBR_PRELIT) != 0u {
        // Level geometry carries the game's baked vertex light. Use it as
        // the radiance the surface sends back: it is free, and it is the
        // artists' own lighting.
        return out + s.albedo.rgb * s.vcolor * frame.p1.z;
    }
    let albedo = s.albedo.rgb * s.vcolor;
    let count = frame.counts.y;
    if count > 0u {
        // One light per hit, chosen at random, weighted by the count: the
        // denoiser averages the choice out, and a hit costs one shadow ray
        // however many lights there are.
        let u = rt_rand2(pixel, frame.counts.x, dim);
        let pick = min(u32(u.x * f32(count)), count - 1u);
        let light = frame.lights[pick];
        var l = light.pos_dir.xyz;
        var dist = frame.p0.y;
        var atten = 1.0;
        if light.pos_dir.w > 0.5 {
            let d = light.pos_dir.xyz - s.position;
            dist = length(d);
            l = d / max(dist, 1e-4);
            // Point lights carry their own range in the colour scale; the
            // game's falloff is 1 - d^2 k^2, k = 1 / range in color.w's
            // place for point lights.
            let k = light.color.w;
            atten = max(0.0, 1.0 - dist * dist * k * k);
        }
        let n_dot_l = dot(s.normal, l);
        if n_dot_l > 0.0 && atten > 0.0 {
            let bias = ray_bias(s.position);
            if !occluded(s.position + s.normal * bias, l, dist - bias) {
                out += albedo * light.color.rgb * (n_dot_l * atten * f32(count));
            }
        }
    }
    // Further bounces: last frame's bounce light at the hit, when the hit
    // is on screen; the ambient colour otherwise.
    var bounce = frame.ambient.rgb;
    if rt_flag(RT_FEEDBACK) && frame.extra.w == 0u {
        let h = frame.prev_pixel_from_world * vec4<f32>(s.position, 1.0);
        if h.w > 0.0 {
            let p = h.xy / h.w;
            let tp = vec2<i32>(floor(p / f32(frame.counts.w)));
            if all(tp >= vec2<i32>(0)) && all(tp < vec2<i32>(frame.size.zw)) {
                let g = textureLoad(prev_geo, tp, 0);
                let expect = distance(s.position, frame.camera.xyz);
                // geo.z is the distance from the eye; accept the history
                // when it is the same surface (the camera moves little in a
                // frame).
                if g.z > 0.0 && abs(g.z - expect) < 0.05 * expect && dot(pbr_oct_decode(g.xy), s.normal) > 0.7 {
                    bounce = textureLoad(prev_gi, tp, 0).rgb;
                }
            }
        }
    }
    return out + albedo * bounce;
}

fn clamp_fireflies(c: vec3<f32>) -> vec3<f32> {
    let l = rt_luma(c);
    let cap = frame.p1.y;
    return c * select(1.0, cap / l, l > cap);
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    if any(p >= vec2<i32>(frame.size.zw)) {
        return;
    }
    let full = rt_full_pixel(p);
    let depth = textureLoad(g_depth, full, 0);
    if depth == frame.camera.w {
        // Nothing drawn here (sky, cleared background).
        textureStore(out_vis, p, vec4<f32>(1.0));
        textureStore(out_gi, p, vec4<f32>(frame.ambient.rgb, 0.0));
        textureStore(out_refl, p, vec4<f32>(0.0));
        textureStore(out_geo, p, vec4<f32>(0.0));
        return;
    }
    let g = textureLoad(g_normal, full, 0);
    let n = pbr_oct_decode(g.xy);
    let roughness = g.z;
    let position = rt_world(full, depth);
    let view_dist = distance(position, frame.camera.xyz);
    let v = (frame.camera.xyz - position) / max(view_dist, 1e-6);
    let bias = ray_bias(position);
    let origin = position + n * bias;
    let fi = frame.counts.x;

    // Shadows: one ray per shadowed light, jittered inside the light's
    // disc so the penumbra widens with distance from the caster.
    var vis = vec4<f32>(1.0);
    if rt_flag(RT_SHADOWS) {
        let shadowed = min(frame.extra.z, min(frame.counts.y, 3u));
        for (var i = 0u; i < shadowed; i += 1u) {
            let light = frame.lights[i];
            var l = light.pos_dir.xyz;
            var dist = frame.p0.y;
            var radius = light.color.w;
            if light.pos_dir.w > 0.5 {
                let d = light.pos_dir.xyz - position;
                dist = length(d);
                l = d / max(dist, 1e-4);
                radius = 0.0;
            }
            var lit = 0.0;
            if dot(n, l) > 0.0 {
                let dir = rt_cone_dir(l, radius, rt_rand2(full, fi, 1u + i));
                lit = select(1.0, 0.0, occluded(origin, dir, dist - bias));
            }
            vis[i] = lit;
        }
    }

    // One diffuse ray: its hit distance is the ambient occlusion sample and
    // its hit radiance is the bounce light sample.
    var gi = vec4<f32>(frame.ambient.rgb, 0.0);
    if rt_room() {
        // A miss leaves through a window, whose light is counted directly.
        gi = vec4<f32>(0.0);
    }
    if rt_flag(RT_AO) || rt_flag(RT_GI) {
        let dir = rt_cosine_dir(n, rt_rand2(full, fi, 7u));
        let want_gi = rt_flag(RT_GI);
        let reach = select(frame.p0.x, frame.p0.y, want_gi);
        let hit = trace(origin, dir, reach, MASK_ALL, !want_gi);
        if hit.kind != RAY_QUERY_INTERSECTION_NONE {
            if !want_gi || hit.t < frame.p0.x {
                // Occlusion fades in with closeness, so far walls do not
                // darken open ground.
                let near = select(1.0 - hit.t / frame.p0.x, 1.0, !want_gi);
                vis.a = 1.0 - clamp(near * 1.5, 0.0, 1.0);
            }
            if want_gi {
                let s = surface_at(hit, origin, dir);
                gi = vec4<f32>(clamp_fireflies(shade_hit(s, full, 11u)), hit.t);
            }
        } else if want_gi && rt_outdoors() {
            gi = vec4<f32>(rt_room_sky(origin, dir), reach);
        }
        if !rt_flag(RT_AO) {
            vis.a = 1.0;
        }
    }

    // One reflection ray for surfaces smooth enough to show one. Rougher
    // surfaces take the denoised bounce light instead (resolve pass).
    var refl = vec4<f32>(0.0, 0.0, 0.0, -1.0);
    if rt_flag(RT_REFLECTIONS) && roughness <= frame.p0.z {
        let r = clamp(roughness, 0.0, 1.0);
        let dir = rt_ggx_reflect(n, v, r * r, rt_rand2(full, fi, 13u));
        let hit = trace(origin, dir, frame.p0.y, MASK_ALL, false);
        if hit.kind != RAY_QUERY_INTERSECTION_NONE {
            let s = surface_at(hit, origin, dir);
            refl = vec4<f32>(clamp_fireflies(shade_hit(s, full, 17u)), hit.t);
        } else {
            refl = vec4<f32>(frame.ambient.rgb, frame.p0.y);
            if rt_room() {
                refl = vec4<f32>(rt_room_sky(origin, dir), frame.p0.y);
            }
        }
    }

    textureStore(out_vis, p, vis);
    textureStore(out_gi, p, gi);
    textureStore(out_refl, p, refl);
    textureStore(out_geo, p, vec4<f32>(g.xy, view_dist, roughness));
}
