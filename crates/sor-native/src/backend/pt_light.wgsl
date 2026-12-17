// Path tracing: lights and hit shading, for the passes that trace.
// Prepended: `enable wgpu_ray_query;`, pbr.wgsl, rt_common.wgsl,
// rt_trace.wgsl (scene bindings at group 1, `trace`, `occluded`,
// `surface_at`, `ray_bias`), pt_common.wgsl.

// Every light, in any number: `RtLight` records (linear colours).
@group(0) @binding(10) var<storage, read> pt_lights: array<RtLight>;
// Last frame's geometry record (normal, linear depth) and final radiance
// (denoised, or what the host's denoiser returned): further bounces.
@group(0) @binding(11) var pt_prev_geo: texture_2d<f32>;
@group(0) @binding(12) var pt_prev_radiance: texture_2d<f32>;

struct PtLightSample {
    // Unit direction to the light, distance (the longest ray for
    // directional lights), radiance arriving (falloff applied), disc
    // angular radius (directional) for soft shadows.
    l: vec3<f32>,
    dist: f32,
    li: vec3<f32>,
    radius: f32,
}

fn pt_light_count() -> u32 {
    return min(pt.counts.x, arrayLength(&pt_lights));
}

fn pt_light_at(i: u32, x: vec3<f32>) -> PtLightSample {
    let light = pt_lights[i];
    var s: PtLightSample;
    if light.pos_dir.w > 0.5 {
        let d = light.pos_dir.xyz - x;
        let dist = length(d);
        s.dist = dist;
        s.l = d / max(dist, 1e-4);
        // The game's falloff: max(0, 1 - d^2 / range^2), w = 1 / range.
        let k = light.color.w;
        s.li = light.color.rgb * max(0.0, 1.0 - dist * dist * k * k);
        s.radius = 0.0;
    } else {
        s.l = light.pos_dir.xyz;
        s.dist = pt.misc.w;
        s.li = light.color.rgb;
        s.radius = light.color.w;
    }
    return s;
}

// RIS target: unshadowed reflected luminance of light `i` at the surface.
fn pt_di_target(s: PtSurf, i: u32) -> f32 {
    if i >= pt_light_count() {
        return 0.0;
    }
    let ls = pt_light_at(i, s.pos);
    let c = dot(s.n, ls.l);
    if c <= 0.0 {
        return 0.0;
    }
    let f = s.diff * c + pt_spec_brdf(s.n, s.v, ls.l, s.f0, s.rough);
    // A small diffuse floor keeps black surfaces choosing by light.
    let p = rt_luma(ls.li * f) + 1e-3 * rt_luma(ls.li) * c;
    return select(0.0, p, pt_finite(p));
}

// A shadow ray toward a light sample, jittered over its disc.
fn pt_visible(pos: vec3<f32>, n: vec3<f32>, ls: PtLightSample) -> bool {
    let bias = ray_bias(pos);
    let dir = rt_cone_dir(ls.l, ls.radius, pt_rand2());
    if dot(dir, n) <= 0.0 {
        return false;
    }
    return !occluded(pos + n * bias, dir, max(ls.dist - 2.0 * bias, bias));
}

// Linear diffuse albedo of a hit (texture times vertex colour for models;
// level geometry's vertex colour is baked light, not albedo).
fn pt_hit_albedo(h: Surface) -> vec3<f32> {
    var a = pt_lin(h.albedo.rgb);
    if (h.flags & PBR_PRELIT) == 0u {
        a = a * pt_lin(h.vcolor);
    }
    return clamp(a, vec3<f32>(0.0), vec3<f32>(1.0));
}

// Next-event estimation at a hit: one light, one shadow ray, diffuse
// only.
fn pt_nee(pos: vec3<f32>, n: vec3<f32>, albedo: vec3<f32>) -> vec3<f32> {
    let count = pt_light_count();
    if count == 0u {
        return vec3<f32>(0.0);
    }
    // Half the samples go to the directional lights and half to the point
    // lights when there are both (each set picked uniformly).
    let dirs = min(pt.counts3.x, count);
    let points = count - dirs;
    var i = 0u;
    var inv_pdf = f32(count);
    if dirs > 0u && points > 0u {
        let u = pt_rand();
        if u < 0.5 {
            i = min(u32(u * 2.0 * f32(dirs)), dirs - 1u);
            inv_pdf = 2.0 * f32(dirs);
        } else {
            i = dirs + min(u32((u - 0.5) * 2.0 * f32(points)), points - 1u);
            inv_pdf = 2.0 * f32(points);
        }
    } else {
        i = min(u32(pt_rand() * f32(count)), count - 1u);
    }
    let ls = pt_light_at(i, pos);
    let c = dot(n, ls.l);
    if c <= 0.0 || rt_luma(ls.li) <= 0.0 {
        return vec3<f32>(0.0);
    }
    if !pt_visible(pos, n, ls) {
        return vec3<f32>(0.0);
    }
    return albedo * ls.li * (c * inv_pdf);
}

// The baked-light fill at a hit on level geometry.
fn pt_hit_fill(h: Surface) -> vec3<f32> {
    if (h.flags & PBR_PRELIT) == 0u {
        return vec3<f32>(0.0);
    }
    return pt_lin(h.albedo.rgb) * pt_lin(h.vcolor) * pt.sky.w;
}

// Last frame's final radiance at a world point that was on screen, if the
// same surface was there.
fn pt_prev_lookup(pos: vec3<f32>, n: vec3<f32>, result: ptr<function, vec3<f32>>) -> bool {
    if !pt_flag(PT_FEEDBACK) || pt.counts2.w != 0u {
        return false;
    }
    let h = frame.prev_pixel_from_world * vec4<f32>(pos, 1.0);
    if h.w <= 0.0 {
        return false;
    }
    let pp = vec2<i32>(floor(h.xy / h.w));
    if !pt_in_bounds(pp) {
        return false;
    }
    let g = textureLoad(pt_prev_geo, pp, 0);
    if !pt_similar(g, n, h.w, 0.03, 0.8) {
        return false;
    }
    *result = textureLoad(pt_prev_radiance, pp, 0).rgb;
    return true;
}

// Radiance leaving a hit toward the ray's origin, without tracing further.
fn pt_shade_hit_local(h: Surface) -> vec3<f32> {
    let albedo = pt_hit_albedo(h);
    return h.emissive + pt_nee(h.position, h.normal, albedo) + pt_hit_fill(h);
}

// Radiance leaving a hit toward the ray's origin: emission, one light
// sample, the baked fill, and the light arriving from further away: last
// frame's radiance where the hit was on screen, otherwise a second bounce
// (bounces = 2) or the sky with a fixed openness guess.
fn pt_shade_hit(h: Surface) -> vec3<f32> {
    var prev = vec3<f32>(0.0);
    if pt_prev_lookup(h.position, h.normal, &prev) {
        return h.emissive + pt_clamp_luma(prev, pt.misc.x);
    }
    let albedo = pt_hit_albedo(h);
    var lo = h.emissive + pt_nee(h.position, h.normal, albedo) + pt_hit_fill(h);
    if pt.counts2.y >= 2u {
        let bias = ray_bias(h.position);
        let o = h.position + h.normal * bias;
        let dir = rt_cosine_dir(h.normal, pt_rand2());
        let hit = trace(o, dir, pt.misc.w, MASK_ALL, false);
        if hit.kind != RAY_QUERY_INTERSECTION_NONE {
            lo += albedo * pt_shade_hit_local(surface_at(hit, o, dir));
        } else {
            lo += albedo * pt.sky.rgb;
        }
    } else {
        lo += albedo * pt.sky.rgb * 0.5;
    }
    return lo;
}

// Radiance arriving along a ray (sky on a miss), firefly-clamped, and the
// hit point and normal (a miss is a point far along the ray facing back).
struct PtPath {
    lo: vec3<f32>,
    pos: vec3<f32>,
    n: vec3<f32>,
    hit: bool,
}

fn pt_trace_path(origin: vec3<f32>, dir: vec3<f32>) -> PtPath {
    var p: PtPath;
    let hit = trace(origin, dir, pt.misc.w, MASK_ALL, false);
    if hit.kind != RAY_QUERY_INTERSECTION_NONE {
        let h = surface_at(hit, origin, dir);
        p.lo = pt_clamp_luma(pt_shade_hit(h), pt.misc.x);
        p.pos = h.position;
        p.n = h.normal;
        p.hit = true;
    } else {
        p.lo = pt_clamp_luma(pt.sky.rgb, pt.misc.x);
        p.pos = origin + dir * pt.misc.w;
        p.n = -dir;
        p.hit = false;
    }
    return p;
}
