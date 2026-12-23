// Path tracing, direct light: ReSTIR DI over the light list.
//
// `di_initial` (one invocation per render pixel) writes the noise-free
// guide buffers (world normal + roughness, diffuse and specular albedo,
// linear depth, the geometry record the history tests use), then streams
// light candidates through a reservoir (RIS: uniform choice of light,
// target = unshadowed reflected luminance) and merges last frame's reservoir
// at the motion-vector reprojected pixel when depth and normal agree (M
// capped at `reuse.x` frames). Directional lights are candidates at every
// pixel every frame; point lights are drawn uniformly.
//
// `di_spatial` merges a few neighbours' reservoirs (same similarity tests),
// casts the one shadow ray for the chosen light and writes the direct light
// demodulated: diffuse illumination (times the diffuse albedo = radiance)
// plus the baked fill, and specular illumination (times the specular
// albedo = radiance).
//
// Reservoir texel (rgba32float): light index (-1 none), W, M, target of the
// chosen sample. Combining is the biased 1/M form with similarity tests.
//
// Prepended: `enable wgpu_ray_query;`, pbr.wgsl, rt_common.wgsl,
// rt_trace.wgsl, pt_common.wgsl, pt_light.wgsl.

@group(0) @binding(13) var g_albedo: texture_2d<f32>;
@group(0) @binding(14) var g_motion: texture_2d<f32>;
@group(0) @binding(15) var di_prev: texture_2d<f32>;
@group(0) @binding(16) var out_di: texture_storage_2d<rgba32float, write>;
@group(0) @binding(17) var out_pt_geo: texture_storage_2d<rgba16float, write>;
@group(0) @binding(18) var out_normal: texture_storage_2d<rgba16float, write>;
@group(0) @binding(19) var out_diff_albedo: texture_storage_2d<rgba16float, write>;
@group(0) @binding(20) var out_spec_albedo: texture_storage_2d<rgba16float, write>;
@group(0) @binding(21) var out_lin_depth: texture_storage_2d<r32float, write>;

@group(0) @binding(22) var di_cur: texture_2d<f32>;
@group(0) @binding(23) var geo_cur: texture_2d<f32>;
@group(0) @binding(24) var g_bake: texture_2d<f32>;
@group(0) @binding(25) var out_sig_d: texture_storage_2d<rgba16float, write>;
@group(0) @binding(26) var out_sig_s: texture_storage_2d<rgba16float, write>;

// Whether `di_initial` weighs every light at every pixel (no random
// candidates). Its pick is then already drawn exactly by the target, and
// merging other pixels' or frames' picks can't improve it: it only makes
// neighbours and frames pick alike.
fn di_exact(count: u32) -> bool {
    let dirs = select(min(pt.counts3.x, count), min(2u, count), rt_room());
    return pt_flag2(PT2_DI_EXACT) && count - dirs <= max(pt.counts.y, 1u);
}

// An area with real lights where each pixel traces its own strongest light
// (always, so its shadow is sharp) and one of the others, picked by what
// they give (`di_initial` leaves the strongest one's index + 1 in M).
// Not where light comes in through windows: the cell is set up around its
// first window's own ray, and its floor gets streaks without it.
fn di_main(count: u32) -> bool {
    return rt_room() && pt_flag2(PT2_DI_MAIN) && di_exact(count) && count > 1u && pt_lights[1].pos_dir.w < 1000.0;
}

// Below this share of a pixel's direct light, the light picked from the
// others is traced only some of the time and counts for more when it is.
const DI_FAINT: f32 = 0.1;

struct DiRes {
    y: i32,
    w_sum: f32,
    m: f32,
    p: f32,
}

fn di_add(r: ptr<function, DiRes>, y: i32, w: f32, m: f32, p: f32) {
    let ww = select(0.0, w, w > 0.0 && pt_finite(w));
    (*r).w_sum += ww;
    (*r).m += m;
    if ww > 0.0 && pt_rand() * (*r).w_sum <= ww {
        (*r).y = y;
        (*r).p = p;
    }
}

fn di_weight(r: DiRes) -> f32 {
    if r.y < 0 || r.m <= 0.0 || r.p <= 0.0 {
        return 0.0;
    }
    let w = r.w_sum / (r.m * r.p);
    return select(0.0, w, pt_finite(w));
}

@compute @workgroup_size(8, 8)
fn di_initial(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    if any(p >= vec2<i32>(frame.size.xy)) {
        return;
    }
    pt_seed_init(p, 1u);
    let depth = textureLoad(g_depth, p, 0);
    if depth == frame.camera.w {
        textureStore(out_di, p, vec4<f32>(-1.0, 0.0, 0.0, 0.0));
        textureStore(out_pt_geo, p, vec4<f32>(0.0));
        textureStore(out_normal, p, vec4<f32>(0.0, 0.0, 0.0, 1.0));
        textureStore(out_diff_albedo, p, vec4<f32>(0.0));
        textureStore(out_spec_albedo, p, vec4<f32>(0.0));
        textureStore(out_lin_depth, p, vec4<f32>(0.0));
        return;
    }
    let nr = textureLoad(g_normal, p, 0);
    let s = pt_surf(p, depth, nr, textureLoad(g_albedo, p, 0).rgb);
    let lin = pt_lin_depth(s.pos);
    textureStore(out_normal, p, vec4<f32>(s.n, s.rough));
    textureStore(out_diff_albedo, p, vec4<f32>(s.diff, 1.0));
    textureStore(out_spec_albedo, p, vec4<f32>(pt_spec_albedo(s), 1.0));
    textureStore(out_lin_depth, p, vec4<f32>(lin, 0.0, 0.0, 0.0));
    textureStore(out_pt_geo, p, vec4<f32>(s.n, lin));

    // Candidates (generalised RIS, the 1/M folded into the weights, so M
    // is 1 per frame): every directional light once, weight = target; then
    // `cand` point lights drawn uniformly, weight = target * points / cand.
    // With no more point lights than `cand`, every one once instead.
    var r = DiRes(-1, 0.0, 0.0, 0.0);
    let count = pt_light_count();
    // An area with real lights: its sun and first window are traced in
    // every pixel by `di_spatial`; the rest are picked from here.
    let real = rt_room();
    if di_main(count) {
        var main = 0u;
        var main_t = 0.0;
        for (var i = 0u; i < count; i += 1u) {
            var j = i;
            var t = pt_di_target(s, i);
            if t > main_t {
                let last = main_t;
                main_t = t;
                t = last;
                j = main;
                main = i;
            }
            di_add(&r, i32(j), t, 0.0, t);
        }
        r.m = 1.0;
        textureStore(out_di, p, vec4<f32>(f32(r.y), di_weight(r), f32(main + 1u), r.p));
        return;
    }
    let dirs = select(min(pt.counts3.x, count), min(2u, count), real);
    let points = count - dirs;
    let cand = max(pt.counts.y, 1u);
    for (var i = select(0u, dirs, real); i < dirs; i += 1u) {
        let t = pt_di_target(s, i);
        di_add(&r, i32(i), t, 0.0, t);
    }
    if points <= cand {
        for (var i = dirs; i < count; i += 1u) {
            let t = pt_di_target(s, i);
            di_add(&r, i32(i), t, 0.0, t);
        }
    } else {
        let k = f32(points) / f32(cand);
        for (var j = 0u; j < cand; j += 1u) {
            let i = dirs + min(u32(pt_blue() * f32(points)), points - 1u);
            let t = pt_di_target(s, i);
            di_add(&r, i32(i), t * k, 0.0, t);
        }
    }
    r.m = 1.0;

    // Temporal reuse.
    if pt_flag(PT_RESTIR) && pt.counts2.w == 0u && !di_exact(count) {
        let mv = textureLoad(g_motion, p, 0).xy;
        let pp = vec2<i32>(floor(pt_prev_pixel(p, mv)));
        if pt_in_bounds(pp) {
            let expect = (frame.prev_pixel_from_world * vec4<f32>(s.pos, 1.0)).w;
            if pt_similar(textureLoad(pt_prev_geo, pp, 0), s.n, expect, 0.1, 0.9) {
                let q = textureLoad(di_prev, pp, 0);
                let y = i32(q.x);
                if y >= 0 && u32(y) < count {
                    let m = min(q.z, pt.reuse.x);
                    let t = pt_di_target(s, u32(y));
                    di_add(&r, y, t * q.y * m, m, t);
                }
            }
        }
    }
    textureStore(out_di, p, vec4<f32>(f32(r.y), di_weight(r), r.m, r.p));
}

// Ray-traced subsurface scattering for skin (disk projection): per colour
// channel, a point at a distance drawn from that channel's scattering
// profile (exponential, mean = the skin's mean free path: red reaches
// furthest) is found on the surface around this one by a short probe ray
// along -n; the light arriving there (same light sample, shadowed) stands
// in for this point's. Lit skin bleeds red into shadow edges and thin
// parts (ears, nose) glow. Units: the game's (~cm). `pt.counts3.z` =
// radius scale x 1000.
fn pt_skin_light(s: PtSurf, light: u32, w: f32, here: vec3<f32>) -> vec3<f32> {
    let mfp = vec3<f32>(0.367, 0.137, 0.068) * (f32(pt.counts3.z) / 1000.0);
    let basis = rt_basis(s.n);
    var out = here;
    for (var k = 0u; k < 3u; k += 1u) {
        let u = pt_rand2();
        let d = mfp[k];
        let rad = min(-d * log(max(1.0 - u.x, 1e-4)), 4.0 * d);
        let a = 6.2831853 * u.y;
        let t = basis[0] * cos(a) + basis[1] * sin(a);
        let o = s.pos + s.n * rad + t * rad;
        let hit = trace(o, -s.n, 2.0 * rad + ray_bias(s.pos), MASK_ALL, false);
        if hit.kind == RAY_QUERY_INTERSECTION_NONE {
            continue;
        }
        let y = surface_at(hit, o, -s.n);
        var ny = y.normal;
        if dot(ny, s.n) < 0.0 {
            ny = -ny;
        }
        let ls = pt_light_at(light, y.position);
        let c = dot(ny, ls.l);
        var e = 0.0;
        if c > 0.0 && pt_visible(y.position, ny, ls) {
            e = ls.li[k] * c * w;
        }
        out[k] = e;
    }
    return out;
}

// Light `i` with its shadow, as diffuse and specular light,
// both times `w`.
struct DiLit {
    diff: vec3<f32>,
    spec: vec3<f32>,
}

fn di_light(s: PtSurf, i: u32, w: f32, skin: f32) -> DiLit {
    var o = DiLit(vec3<f32>(0.0), vec3<f32>(0.0));
    let ls = pt_light_at(i, s.pos);
    let c = dot(s.n, ls.l);
    if c > 0.0 && any(ls.li > vec3<f32>(0.0)) && pt_visible(s.pos, s.n, ls) {
        o.diff = ls.li * (c * w);
        o.spec = ls.li * pt_spec_brdf(s.n, s.v, ls.l, s.f0, s.rough) * w;
    }
    // (The sun and the first window never scattered under skin.)
    if i > 1u && pt.counts3.y > 0u && skin > 0.02 {
        o.diff = mix(o.diff, pt_skin_light(s, i, w, o.diff), skin);
    }
    return o;
}

@compute @workgroup_size(8, 8)
fn di_spatial(@builtin(global_invocation_id) id: vec3<u32>) {
    let p = vec2<i32>(id.xy);
    if any(p >= vec2<i32>(frame.size.xy)) {
        return;
    }
    pt_seed_init(p, 2u);
    let depth = textureLoad(g_depth, p, 0);
    if depth == frame.camera.w {
        textureStore(out_sig_d, p, vec4<f32>(0.0));
        textureStore(out_sig_s, p, vec4<f32>(0.0));
        return;
    }
    let nr = textureLoad(g_normal, p, 0);
    let s = pt_surf(p, depth, nr, textureLoad(g_albedo, p, 0).rgb);
    let lin = pt_lin_depth(s.pos);
    let count = pt_light_count();

    let q = textureLoad(di_cur, p, 0);
    var r = DiRes(-1, 0.0, 0.0, 0.0);
    if i32(q.x) >= 0 && u32(i32(q.x)) < count {
        di_add(&r, i32(q.x), q.w * q.y * q.z, q.z, q.w);
    } else {
        r.m = q.z;
    }
    if pt_flag(PT_RESTIR) && !di_exact(count) {
        for (var k = 0u; k < pt.counts.z; k += 1u) {
            let u = pt_rand2();
            let rad = pt.reuse.z * sqrt(u.x);
            let off = vec2<i32>(round(rad * vec2<f32>(cos(6.2831853 * u.y), sin(6.2831853 * u.y))));
            let np = p + off;
            if !pt_in_bounds(np) || all(off == vec2<i32>(0)) {
                continue;
            }
            if !pt_similar(textureLoad(geo_cur, np, 0), s.n, lin, 0.1, 0.9) {
                continue;
            }
            let qn = textureLoad(di_cur, np, 0);
            let y = i32(qn.x);
            if y < 0 || u32(y) >= count {
                continue;
            }
            let t = pt_di_target(s, u32(y));
            di_add(&r, y, t * qn.y * qn.z, qn.z, t);
        }
    }
    let w = di_weight(r);

    var diff = vec3<f32>(0.0);
    var spec = vec3<f32>(0.0);
    let main = di_main(count);
    if main {
        let skin = 1.0 - textureLoad(g_albedo, p, 0).a;
        let i = min(u32(max(q.z, 1.0)) - 1u, count - 1u);
        let a = di_light(s, i, 1.0, skin);
        diff = a.diff;
        spec = a.spec;
        // What the others give together, unshadowed (the pick's target
        // times its weight).
        let rest = q.w * q.y;
        if i32(q.x) >= 0 && rest > 0.0 {
            let odds = min(rest / (DI_FAINT * (rest + pt_di_target(s, i))), 1.0);
            if pt_rand() < odds {
                let b = di_light(s, min(u32(q.x), count - 1u), q.y / odds, skin);
                diff += b.diff;
                spec += b.spec;
            }
        }
    } else if w > 0.0 {
        let ls = pt_light_at(u32(r.y), s.pos);
        let c = dot(s.n, ls.l);
        if c > 0.0 && pt_visible(s.pos, s.n, ls) {
            diff = ls.li * (c * w);
            spec = ls.li * pt_spec_brdf(s.n, s.v, ls.l, s.f0, s.rough) * w;
        }
        // Skin: light that entered nearby and scattered under the skin.
        let skin = 1.0 - textureLoad(g_albedo, p, 0).a;
        if pt.counts3.y > 0u && skin > 0.02 {
            diff = mix(diff, pt_skin_light(s, u32(r.y), w, diff), skin);
        }
    }
    if rt_room() && !main {
        // The small bright lights, whose shadows are sharp: a ray each.
        // Picked by chance they came out as sparse dots and the denoiser
        // smeared the shadows of the gate's bars away.
        for (var i = 0u; i < min(2u, count); i += 1u) {
            let ls = pt_light_at(i, s.pos);
            let c = dot(s.n, ls.l);
            if c > 0.0 && any(ls.li > vec3<f32>(0.0)) && pt_visible(s.pos, s.n, ls) {
                diff += ls.li * c;
                spec += ls.li * pt_spec_brdf(s.n, s.v, ls.l, s.f0, s.rough);
            }
        }
    }
    let sa = pt_spec_albedo(s);
    var spec_illum = spec / max(sa, vec3<f32>(1e-3));
    // The baked fill (level geometry: the PS2's own light, scaled).
    let bake = textureLoad(g_bake, p, 0);
    if rt_room() && bake.a > 0.05 && bake.a < 0.15 {
        diff += vec3<f32>(ROOM_FIGURE_FILL);
    } else if rt_room() && bake.a > 0.05 && bake.a < 0.25 {
        // A bright window pane.
        diff = pt_lin(bake.rgb);
    }
    if bake.a > 0.75 {
        diff += pt_lin(bake.rgb) * pt.sky.w;
    } else if bake.a > 0.25 {
        // Characters: the game's own character light (stored halved: the
        // PS2 lights up to twice the texture), a bigger share than levels
        // get (the tracer has no light for them but the stage's point
        // lights). Metal reflects it too (no environment to reflect).
        let game = pt_lin(bake.rgb * 2.0) * min(pt.sky.w * 2.5, 1.0);
        diff += game;
        spec_illum += game * smoothstep(0.08, 0.6, max(s.f0.x, max(s.f0.y, s.f0.z)));
    }
    let cap = pt.misc.x * 16.0;
    textureStore(out_sig_d, p, vec4<f32>(pt_clamp_luma(diff, cap), 1.0));
    textureStore(out_sig_s, p, vec4<f32>(pt_clamp_luma(spec_illum, cap), 1.0));
}
