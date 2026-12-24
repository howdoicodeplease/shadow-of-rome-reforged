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

// Radiance cache (SHaRC-style spatial hash, `pt_sharc.wgsl` resolves it):
// world-space cells, bigger further from the camera, and the face they
// point at (one of six). `sharc_keys`: each slot's checksum (0 free);
// `sharc_acc`: this frame's sums per slot (r, g, b fixed point, count, age);
// `sharc_rad`: the resolved radiance (rgb) and its sample count (w).
@group(0) @binding(27) var<storage, read_write> sharc_keys: array<atomic<u32>>;
@group(0) @binding(28) var<storage, read_write> sharc_acc: array<atomic<u32>>;
@group(0) @binding(29) var<storage, read> sharc_rad: array<vec4<f32>>;

const PT_SHARC: u32 = 8u;
const PT_SHARC_ALL: u32 = 256u;
// Old cache feedback (no albedo cap, no per-channel cap): SOR_PT_SHARC_CAP=old.
const PT_SHARC_OLD: u32 = 1024u;
// Most albedo the cache's own bounce passes on: light going round between
// cached cells loses at least this share each time, so it settles.
const SHARC_BOUNCE_ALBEDO: f32 = 0.8;

// Whether a hit may train or read the radiance cache: the level only. The
// cache's cells are fixed in the world and live for seconds, so a moving
// character's colour (a purple skirt, striped arm wraps) stayed in the
// cells it passed and lit the wall or pillar beside them as a coloured
// smear. Characters and props are shaded at the hit instead.
fn pt_cacheable(h: Surface) -> bool {
    return (h.flags & PBR_PRELIT) != 0u || pt_flag(PT_SHARC_ALL);
}
const SHARC_PROBE: u32 = 8u;
const SHARC_FIXED: f32 = 1024.0;
// Samples a slot must have before it stands in for a path.
const SHARC_MIN_SAMPLES: f32 = 16.0;
// Share of cache-eligible hits still shaded in full (keeps it learning).
const SHARC_TRAIN: f32 = 0.25;
// The same for a cell with a full history (`SHARC_HISTORY` in pt.rs).
const SHARC_TRAIN_FULL: f32 = 0.0625;
const SHARC_FULL_SAMPLES: f32 = 64.0;

fn sharc_hash(x: u32) -> u32 {
    var h = x * 747796405u + 2891336453u;
    h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
    return (h >> 22u) ^ h;
}

// Cell side at `pos`: about 1/128 of its distance from the camera, a power
// of two, at least 4 units.
fn sharc_cell_size(pos: vec3<f32>) -> f32 {
    let d = length(pos - frame.camera.xyz);
    return exp2(ceil(log2(max(d * (1.0 / 128.0), 4.0))));
}

// (slot hash, checksum) of the cell at `pos` facing `n`.
fn sharc_key(pos: vec3<f32>, n: vec3<f32>) -> vec2<u32> {
    let size = sharc_cell_size(pos);
    let q = vec3<i32>(floor(pos / size));
    let a = abs(n);
    var face = 0u;
    if a.y >= a.x && a.y >= a.z {
        face = 2u;
    } else if a.z >= a.x {
        face = 4u;
    }
    if (face == 0u && n.x < 0.0) || (face == 2u && n.y < 0.0) || (face == 4u && n.z < 0.0) {
        face += 1u;
    }
    let level = u32(log2(size));
    var h = sharc_hash(bitcast<u32>(q.x));
    h = sharc_hash(h ^ bitcast<u32>(q.y));
    h = sharc_hash(h ^ bitcast<u32>(q.z));
    h = sharc_hash(h ^ (level << 3u) ^ face);
    let check = sharc_hash(h ^ 0x9e3779b9u) | 1u;
    return vec2<u32>(h, check);
}

fn sharc_slots() -> u32 {
    return arrayLength(&sharc_rad);
}

// The slot of a cell, made if missing (or none: table full there).
fn sharc_insert(k: vec2<u32>) -> i32 {
    let mask = sharc_slots() - 1u;
    for (var i = 0u; i < SHARC_PROBE; i += 1u) {
        let slot = (k.x + i) & mask;
        let r = atomicCompareExchangeWeak(&sharc_keys[slot], 0u, k.y);
        if r.exchanged || r.old_value == k.y {
            return i32(slot);
        }
    }
    return -1;
}

fn sharc_find(k: vec2<u32>) -> i32 {
    let mask = sharc_slots() - 1u;
    for (var i = 0u; i < SHARC_PROBE; i += 1u) {
        let slot = (k.x + i) & mask;
        let v = atomicLoad(&sharc_keys[slot]);
        if v == k.y {
            return i32(slot);
        }
        if v == 0u {
            return -1;
        }
    }
    return -1;
}

// Adds a radiance sample leaving `pos` (facing `n`) to its cell.
fn sharc_update(pos: vec3<f32>, n: vec3<f32>, lo: vec3<f32>) {
    let slot = sharc_insert(sharc_key(pos, n));
    if slot < 0 {
        return;
    }
    let b = u32(slot) * 5u;
    // Enough samples this frame: the sums stay far from overflowing.
    if atomicAdd(&sharc_acc[b + 3u], 1u) >= 256u {
        return;
    }
    // Each channel capped like brightness: a luma cap alone lets blue
    // and red (which brightness barely counts) climb without end.
    let cap = select(pt.misc.x, 4000.0, pt_flag(PT_SHARC_OLD));
    let f = vec3<u32>(clamp(lo, vec3<f32>(0.0), vec3<f32>(min(cap, 4000.0))) * SHARC_FIXED);
    atomicAdd(&sharc_acc[b], f.x);
    atomicAdd(&sharc_acc[b + 1u], f.y);
    atomicAdd(&sharc_acc[b + 2u], f.z);
}

// The cached radiance leaving `pos` toward a ray that travelled `dist`
// to it, when the cell is trained and small next to the ray's spread.
// `skip` (0..1, random): a settled cell answers only above its training share.
fn sharc_query(pos: vec3<f32>, n: vec3<f32>, dist: f32, skip: f32, result: ptr<function, vec3<f32>>) -> bool {
    if dist < sharc_cell_size(pos) * 2.0 {
        return false;
    }
    let slot = sharc_find(sharc_key(pos, n));
    if slot < 0 {
        return false;
    }
    let r = sharc_rad[u32(slot)];
    if r.w < SHARC_MIN_SAMPLES {
        return false;
    }
    let lean = pt_flag2(PT2_SHARC_LEAN) && r.w >= SHARC_FULL_SAMPLES;
    if skip < select(SHARC_TRAIN, SHARC_TRAIN_FULL, lean) {
        return false;
    }
    *result = r.rgb;
    return true;
}

struct PtLightSample {
    // Unit direction to the light, distance (the longest ray for
    // directional lights), radiance arriving (falloff applied), disc
    // angular radius (directional) for soft shadows.
    l: vec3<f32>,
    dist: f32,
    li: vec3<f32>,
    radius: f32,
    // A glowing ball (a lamp or flame), not a sky or window.
    ball: bool,
}

fn pt_light_count() -> u32 {
    return min(pt.counts.x, arrayLength(&pt_lights));
}

// The lists of `rt::light_grid`, behind the lights: which of them reach the
// cell `x` is in. Where there is none, every light is on the list.
const PT_GRID = vec3<f32>(16.0, 4.0, 16.0);
const PT_GRID_HELD: u32 = 48u;

struct PtLightList {
    // The cell's first record; how many numbers to read at most.
    at: u32,
    most: u32,
    listed: bool,
}

fn pt_lights_near(x: vec3<f32>) -> PtLightList {
    if !pt_flag2(PT2_LIGHT_GRID) {
        return PtLightList(0u, pt_light_count(), false);
    }
    let size = max(frame.room_hi.xyz - frame.room_lo.xyz, vec3<f32>(1.0));
    let c = vec3<u32>(clamp(floor((x - frame.room_lo.xyz) / size * PT_GRID), vec3<f32>(0.0), PT_GRID - 1.0));
    return PtLightList(pt_light_count() + 2u * (c.x + 16u * (c.y + 4u * c.z)), PT_GRID_HELD, true);
}

// The number of the list's light `k`, at least `lights` (the count) past
// its end. Light 0, the sun, is on no list: it has a ray of its own.
fn pt_list_light(list: PtLightList, k: u32) -> u32 {
    if !list.listed {
        return k;
    }
    let word = k / 3u;
    let record = pt_lights[list.at + word / 8u];
    let four = select(record.pos_dir, record.color, (word & 4u) != 0u);
    let i = (u32(four[word & 3u]) >> (8u * (k % 3u))) & 255u;
    return select(i, 0xffffffffu, i == 0u);
}

fn pt_light_at(i: u32, x: vec3<f32>) -> PtLightSample {
    let light = pt_lights[i];
    var s: PtLightSample;
    if light.pos_dir.w >= 1000.0 {
        // A window (`rt::relight`).
        let d = light.pos_dir.xyz - x;
        let r = light.pos_dir.w - 1000.0;
        s.dist = length(d);
        s.l = d / max(s.dist, 1e-4);
        s.li = light.color.rgb * rt_window(s.l, s.dist, r, light.color.w);
        s.radius = atan(r / max(s.dist, 1e-4));
    } else if light.pos_dir.w > 0.5 {
        let d = light.pos_dir.xyz - x;
        let dist = length(d);
        s.dist = dist;
        s.l = d / max(dist, 1e-4);
        // The game's falloff: max(0, 1 - d^2 / range^2), w = 1 / range.
        let k = light.color.w;
        s.li = light.color.rgb * select(max(0.0, 1.0 - dist * dist * k * k), rt_lamp(dist, k), rt_room());
        // A glowing ball (pos_dir.w = 1 + radius): its disc as seen from
        // here, for soft shadows.
        let r = light.pos_dir.w - 1.0;
        s.radius = select(0.0, asin(clamp(r / max(dist, 1e-4), 0.0, 1.0)), r > 0.0);
        s.ball = true;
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
    // Behind the surface, or out of the light's reach: no shine to work out.
    if c <= 0.0 || all(ls.li <= vec3<f32>(0.0)) {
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
    // A ball light hung closer to a wall than its own size would reach into
    // it: seen from inside the ball the disc fills the sky, and a pale
    // hard-edged circle showed on the wall. The ball shrinks to fit (half
    // its height over this surface; the same all over a flat wall).
    var radius = ls.radius;
    if ls.ball {
        radius = min(radius, asin(clamp(0.5 * dot(n, ls.l), 0.0, 1.0)));
    }
    let dir = rt_cone_dir(ls.l, radius, pt_blue2());
    if dot(dir, n) <= 0.0 {
        return false;
    }
    // Up to the light's surface (a ball light's near side).
    return !occluded(pos + n * bias, dir, max(ls.dist * (1.0 - sin(radius)) - 2.0 * bias, bias));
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
    // The light picked, and one over the chance it had (`up / down`). Both
    // ways to pick end at the one shadow ray below: a compiled shader holds
    // a copy of the ray code for every place that calls it, and pixels in
    // different copies wait for each other.
    var pick = 0u;
    var up = 0.0;
    var down = 1.0;
    if rt_room() {
        // Real lights: the pick follows what each would give unshadowed
        // (most windows are nowhere near).
        var sum = 0.0;
        var pw = 0.0;
        let list = pt_lights_near(pos);
        // The sun first, then the list (all of them where there is none).
        let first = select(0u, 1u, list.listed);
        for (var j = 0u; j < list.most + first; j += 1u) {
            let k = select(pt_list_light(list, j - min(j, first)), 0u, j < first);
            if k >= count {
                break;
            }
            let g = pt_light_at(k, pos);
            let w = rt_luma(g.li) * max(dot(n, g.l), 0.0);
            sum += w;
            if w > 0.0 && pt_rand() * sum <= w {
                pick = k;
                pw = w;
            }
        }
        if pw <= 0.0 {
            return vec3<f32>(0.0);
        }
        up = sum;
        down = pw;
    } else {
        // Half the samples go to the directional lights and half to the
        // point lights when there are both (each set picked uniformly).
        let dirs = min(pt.counts3.x, count);
        let points = count - dirs;
        up = f32(count);
        if dirs > 0u && points > 0u {
            let u = pt_rand();
            if u < 0.5 {
                pick = min(u32(u * 2.0 * f32(dirs)), dirs - 1u);
                up = 2.0 * f32(dirs);
            } else {
                pick = dirs + min(u32((u - 0.5) * 2.0 * f32(points)), points - 1u);
                up = 2.0 * f32(points);
            }
        } else {
            pick = min(u32(pt_rand() * f32(count)), count - 1u);
        }
    }
    let ls = pt_light_at(pick, pos);
    let c = dot(n, ls.l);
    if c <= 0.0 || rt_luma(ls.li) <= 0.0 {
        return vec3<f32>(0.0);
    }
    if !pt_visible(pos, n, ls) {
        return vec3<f32>(0.0);
    }
    return albedo * ls.li * (c * up / down);
}

// The baked-light fill at a hit on level geometry.
fn pt_hit_fill(h: Surface) -> vec3<f32> {
    if (h.flags & PBR_PRELIT) == 0u {
        return vec3<f32>(0.0);
    }
    return pt_lin(h.albedo.rgb) * pt_lin(h.vcolor) * pt.sky.w;
}

// Light of a ray that hit nothing. Where real lights stand in for the
// stored light, the sky is counted as the windows' own light, so only
// mirror rays (`pt_mirror_ray`) see it.
var<private> pt_mirror_ray: bool;
fn pt_miss(origin: vec3<f32>, dir: vec3<f32>, mirror: bool) -> vec3<f32> {
    if !rt_room() {
        return pt.sky.rgb;
    }
    if !mirror && !rt_outdoors() {
        return vec3<f32>(0.0);
    }
    return rt_room_sky(origin, dir);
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
fn pt_shade_hit(h: Surface, dist: f32) -> vec3<f32> {
    var prev = vec3<f32>(0.0);
    if pt_prev_lookup(h.position, h.normal, &prev) {
        return h.emissive + pt_clamp_luma(prev, pt.misc.x);
    }
    let sharc = pt_flag(PT_SHARC) && pt_cacheable(h);
    // Radiance cache: a trained cell stands in for the whole path (no
    // light sample, no further bounce), except a share kept for training.
    if sharc {
        var c = vec3<f32>(0.0);
        if sharc_query(h.position, h.normal, dist, pt_rand(), &c) {
            return c;
        }
    }
    let albedo = pt_hit_albedo(h);
    var lo = h.emissive + pt_nee(h.position, h.normal, albedo) + pt_hit_fill(h);
    if !sharc && pt.counts2.y < 2u {
        if rt_room() {
            return lo + albedo * frame.room_ambient.rgb;
        }
        return lo + albedo * pt.sky.rgb * 0.5;
    }
    // One more bounce. With the cache its hit takes the cache's radiance
    // (light from every further bounce) where trained, else its own light
    // sample. The level (cached) and people (not) share the one ray here.
    let bias = ray_bias(h.position);
    let o = h.position + h.normal * bias;
    let dir = rt_cosine_dir(h.normal, pt_rand2());
    let hit = trace(o, dir, pt.misc.w, MASK_ALL, false);
    var train = sharc;
    if hit.kind != RAY_QUERY_INTERSECTION_NONE {
        let h2 = surface_at(hit, o, dir);
        var c = vec3<f32>(0.0);
        var cached = false;
        if sharc && pt_cacheable(h2) {
            cached = sharc_query(h2.position, h2.normal, length(h2.position - o), 1.0, &c);
        }
        if cached {
            let a = select(min(albedo, vec3<f32>(SHARC_BOUNCE_ALBEDO)), albedo, pt_flag(PT_SHARC_OLD));
            lo += a * c;
        } else {
            lo += albedo * pt_shade_hit_local(h2);
            // Light off a character would outlive it in the cell.
            train = sharc && pt_cacheable(h2);
        }
    } else {
        lo += albedo * pt_miss(o, dir, false);
    }
    if train {
        sharc_update(h.position, h.normal, pt_clamp_luma(lo, pt.misc.x));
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
        p.lo = pt_clamp_luma(pt_shade_hit(h, length(h.position - origin)), pt.misc.x);
        p.pos = h.position;
        p.n = h.normal;
        p.hit = true;
    } else {
        p.lo = pt_clamp_luma(pt_miss(origin, dir, pt_mirror_ray), pt.misc.x);
        p.pos = origin + dir * pt.misc.w;
        p.n = -dir;
        p.hit = false;
    }
    return p;
}
