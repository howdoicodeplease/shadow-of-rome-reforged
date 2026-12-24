// Ground effects on the native 3D (see `ground.rs`): sand footprints and
// body marks, dust kicked up by steps, landings and falls, and wet
// surfaces with reflections. Runs on the frame buffer right after the
// frame's 3D (where ray tracing composites), before the game's own screen
// effects and the HUD.
//
// Frame buffers hold display values (gamma ~2.2); the light maths happens
// in linear light and the result is encoded back.

const MAX_PRINTS: u32 = 96u;
const MAX_PUFFS: u32 = 32u;

struct U {
    // Texel (x, y), depth-buffer value, 1 -> homogeneous world position.
    world_from_pixel: mat4x4<f32>,
    // World -> texel x, y, depth-buffer value (homogeneous).
    pixel_from_world: mat4x4<f32>,
    // xyz: the eye; w: which way is up along world y (+1 or -1).
    eye: vec4<f32>,
    // xyz: direction to the sun (world), w: 1 when there is a sun.
    sun: vec4<f32>,
    // rgb: sun colour (linear), w: sky distance (beyond it a texel is sky).
    sun_col: vec4<f32>,
    // xy: 3D area size in texels; z: seconds (wraps); w: debug view.
    size: vec4<f32>,
    // x: wet level (0 off, 1 damp, 2 puddles, 3 rain), y: strength,
    // z: reflection steps, w: footprints on (1) / off (0).
    wet: vec4<f32>,
    // x: prints, y: puffs, z: dust on, w: frame number (noise).
    counts: vec4<f32>,
    // x: last frame's sky texture valid (1), y: outdoor memory decay per frame,
    // z: characters in `chars`, w: open sky above the player (1).
    sky_mem: vec4<f32>,
    // Two entries per print: (pos.xyz, size), (dir.xz, kind, alpha * side).
    prints: array<vec4<f32>, 192>,
    // Two entries per puff: (pos.xyz, radius), (density, age 0..1, seed, 0).
    puffs: array<vec4<f32>, 64>,
    // Two entries per character: box low corner (xyz), high corner (xyz).
    chars: array<vec4<f32>, 64>,
    // x, y: tile size (pixels), z: columns, w: 1 tiles on.
    tile: vec4<f32>,
    // Per tile: bits of the prints (0-31, 32-63, 64-95) and puffs that
    // can touch it.
    tiles: array<vec4<u32>, 576>,
};

// This pixel's tile bits (all set when tiles are off).
fn tile_bits(p: vec2<f32>) -> vec4<u32> {
    if (u.tile.w < 0.5) {
        return vec4<u32>(0xffffffffu);
    }
    let t = vec2<u32>(p / u.tile.xy);
    let i = min(t.y * u32(u.tile.z) + t.x, 575u);
    return u.tiles[i];
}

@group(0) @binding(0) var<uniform> u: U;
// The frame buffer (a copy of it).
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var lin: sampler;
// The depth buffer (binding 3): `depth_copy.wgsl` or `depth_direct.wgsl`
// is put in front of this file; read it through `depth_load`.
// 3x1: texel 0 rgb = mean sky colour (premultiplied), a = sky share;
// texel 1 r = open-space share; texel 2 r = outdoor memory 0..1. In
// `fs_sky` this is last frame's copy.
@group(0) @binding(4) var sky: texture_2d<f32>;
// fs_sky: the 32x32 samples from fs_sky_samples (rows 0-15: sky colour
// premultiplied and sky share; rows 16-31: open space, ceiling).
@group(0) @binding(5) var samples: texture_2d<f32>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VOut {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VOut;
    o.pos = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    o.uv = uv;
    return o;
}

fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn to_display(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
}

fn up_vec() -> vec3<f32> {
    return vec3<f32>(0.0, u.eye.w, 0.0);
}

// World point at texel `p` with depth value `d`; w <= 0: none.
fn world_at(p: vec2<f32>, d: f32) -> vec4<f32> {
    let h = u.world_from_pixel * vec4<f32>(p, d, 1.0);
    if (abs(h.w) < 1e-20) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    return vec4<f32>(h.xyz / h.w, 1.0);
}

// Texel x, y and depth value of a world point; z < 0: behind the eye.
fn pixel_of(w: vec3<f32>) -> vec3<f32> {
    let h = u.pixel_from_world * vec4<f32>(w, 1.0);
    if (h.w <= 1e-6) {
        return vec3<f32>(0.0, 0.0, -1.0);
    }
    return h.xyz / h.w;
}

fn depth_load(p: vec2<i32>) -> f32 {
    return depth_raw(p);
}

fn colour_at(p: vec2<f32>) -> vec3<f32> {
    let dd = vec2<f32>(textureDimensions(src));
    return to_linear(textureSampleLevel(src, lin, (p + 0.5) / dd, 0.0).rgb);
}

// Cheap hash and value noise (same maths as `ground.rs` `noise2`).
fn hash2(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash2(i);
    let b = hash2(i + vec2<f32>(1.0, 0.0));
    let c = hash2(i + vec2<f32>(0.0, 1.0));
    let d = hash2(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

// Puddles: 0 dry .. 1 standing water, by ground position (world units).
// Same maths as `ground.rs` `puddle_at`.
fn puddle_at(xz: vec2<f32>) -> f32 {
    let n = noise2(xz / 900.0) * 0.6 + noise2(xz / 260.0 + vec2<f32>(17.0, 5.0)) * 0.3 + noise2(xz / 70.0) * 0.1;
    return smoothstep(0.5, 0.58, n);
}

// ---- Sky colour and share: 1x1 from 16x8 samples of the view ----

@fragment
fn fs_sky_samples(i: VOut) -> @location(0) vec4<f32> {
    // One of the 32x16 view samples fs_sky sums: rows 0-15 sky colour
    // (premultiplied) and sky share; rows 16-31 open space and ceiling.
    // Sky test as the physical sky's (`sky.wgsl`): soft over the last
    // fifth of the sky distance.
    let a = i32(i.pos.x);
    let row = i32(i.pos.y);
    let b = row % 16;
    let up = up_vec();
    let p = (vec2<f32>(f32(a), f32(b)) + 0.5) / vec2<f32>(32.0, 16.0) * u.size.xy;
    let d = depth_load(vec2<i32>(p));
    var s = 1.0;
    var o = 1.0;
    var roof = 0.0;
    if (d > 0.0) {
        let w = world_at(p, d);
        if (w.w > 0.0) {
            let t = length(w.xyz - u.eye.xyz);
            s = smoothstep(u.sun_col.w * 0.8, u.sun_col.w, t);
            if (t < 2500.0) {
                o = 0.0;
                // A ceiling: a nearby surface above the eye that faces
                // down (a room, even one with windows).
                if (row >= 16 && dot(w.xyz - u.eye.xyz, up) > 40.0) {
                    let wx = world_at(p + vec2<f32>(2.0, 0.0), depth_load(vec2<i32>(p) + vec2<i32>(2, 0)));
                    let wy = world_at(p + vec2<f32>(0.0, 2.0), depth_load(vec2<i32>(p) + vec2<i32>(0, 2)));
                    if (wx.w > 0.0 && wy.w > 0.0) {
                        var n = cross(wx.xyz - w.xyz, wy.xyz - w.xyz);
                        let l = length(n);
                        if (l > 1e-6) {
                            n = n / l;
                            if (dot(n, u.eye.xyz - w.xyz) < 0.0) {
                                n = -n;
                            }
                            if (dot(n, up) < -0.7) {
                                roof = 1.0;
                            }
                        }
                    }
                }
            }
        }
    }
    if (row >= 16) {
        return vec4<f32>(o, roof, 0.0, 1.0);
    }
    return vec4<f32>(colour_at(p) * s, s);
}

@fragment
fn fs_sky(i: VOut) -> @location(0) vec4<f32> {
    // Texel 0: sky colour (premultiplied) and sky share; texel 1: share of
    // the view that is open space (sky, or farther than a big room);
    // texel 2: outdoor memory (holds a few seconds after the sky leaves
    // the view, e.g. while the camera looks down at the sand). Sums the
    // samples fs_sky_samples made (many pixels at once, not one long loop).
    var acc = vec4<f32>(0.0);
    var open = 0.0;
    var roof = 0.0;
    for (var a = 0; a < 32; a = a + 1) {
        for (var b = 0; b < 16; b = b + 1) {
            acc = acc + textureLoad(samples, vec2<i32>(a, b), 0);
            let q = textureLoad(samples, vec2<i32>(a, b + 16), 0);
            open = open + q.r;
            roof = roof + q.g;
        }
    }
    acc = acc / 512.0;
    open = open / 512.0;
    roof = roof / 512.0;
    if (i.pos.x > 2.0) {
        // Under a ceiling: indoors now, whatever the windows show.
        let covered = smoothstep(0.004, 0.02, roof);
        let now = max(smoothstep(0.0002, 0.006, acc.a), smoothstep(0.05, 0.25, open)) * (1.0 - covered);
        let open_above = u.sky_mem.w > 0.5;
        var mem = select(now, 1.0 - covered, open_above);
        if (u.sky_mem.x > 0.5) {
            // Under the open sky it rises instead (a second), also when the
            // camera looks down and shows neither sky nor far space.
            let last = textureLoad(sky, vec2<i32>(2, 0), 0).r;
            mem = max(now, select(last - u.sky_mem.y, min(last + 1.0 / 60.0, 1.0), open_above));
            // A ceiling in view drops the memory at once.
            mem = mix(mem, now, covered);
        }
        return vec4<f32>(clamp(mem, 0.0, 1.0), now, 0.0, 1.0);
    }
    if (i.pos.x > 1.0) {
        return vec4<f32>(open, 0.0, 0.0, 1.0);
    }
    // The sky colour eases over time and is kept while no sky is in view,
    // so what the fog and reflections take from it does not jump as the
    // camera turns.
    if (u.sky_mem.x > 0.5) {
        let prev = textureLoad(sky, vec2<i32>(0, 0), 0);
        if (prev.a > 1e-3) {
            let pc = prev.rgb / prev.a;
            var col = pc;
            if (acc.a > 1e-3) {
                col = mix(pc, acc.rgb / acc.a, 0.08);
            }
            let share = max(acc.a, 2e-3);
            return vec4<f32>(col * share, share);
        }
    }
    return acc;
}

fn sky_colour() -> vec3<f32> {
    let s = textureLoad(sky, vec2<i32>(0, 0), 0);
    if (s.a < 1e-3) {
        // No sky in view: a soft grey-blue.
        return vec3<f32>(0.18, 0.2, 0.24);
    }
    return s.rgb / s.a;
}

// 1 where world point `p` is on a character (inside its box, above its
// feet), 0 on the ground: wet ground leaves characters dry.
fn on_character(p: vec3<f32>) -> f32 {
    let n = u32(u.sky_mem.z);
    for (var i = 0u; i < n; i = i + 1u) {
        let lo = u.chars[i * 2u].xyz - vec3<f32>(6.0);
        let hi = u.chars[i * 2u + 1u].xyz + vec3<f32>(6.0);
        if (all(p >= lo) && all(p <= hi)) {
            // Height above the feet along world up.
            var h = p.y - (lo.y + 6.0);
            if (u.eye.w < 0.0) {
                h = (hi.y - 6.0) - p.y;
            }
            if (h > 4.0) {
                return 1.0;
            }
        }
    }
    return 0.0;
}

// ---- Footprints ----

// Signed distance (world units) to an ellipse with radii r (approximate).
fn ellipse(p: vec2<f32>, r: vec2<f32>) -> f32 {
    let k = length(p / r);
    return (k - 1.0) * min(r.x, r.y);
}

// Mark depth profile at local (x forward, y side): 1 = fully pressed,
// negative = the raised rim. kind 0 foot, 1 body, 2 skid.
fn mark(q: vec2<f32>, size: f32, kind: f32) -> f32 {
    var d = 1e9;
    if (kind < 0.5) {
        let s = size / 26.0;
        let p = q / s;
        // Heel, ball and toes of a sandal sole.
        d = min(ellipse(p - vec2<f32>(-8.0, 0.6), vec2<f32>(5.2, 3.9)), ellipse(p - vec2<f32>(3.5, -0.4), vec2<f32>(7.2, 4.8)));
        d = min(d, ellipse(p - vec2<f32>(10.5, -1.0), vec2<f32>(2.6, 3.4)));
        d = d * s;
    } else if (kind < 1.5) {
        // Body: torso, head, legs.
        let s = size / 170.0;
        let p = q / s;
        d = min(ellipse(p - vec2<f32>(25.0, 0.0), vec2<f32>(38.0, 22.0)), ellipse(p - vec2<f32>(72.0, 0.0), vec2<f32>(12.0, 10.0)));
        d = min(d, ellipse(p - vec2<f32>(-35.0, 9.0), vec2<f32>(40.0, 8.0)));
        d = min(d, ellipse(p - vec2<f32>(-35.0, -9.0), vec2<f32>(40.0, 8.0)));
        d = d * s;
    } else {
        // Skid: a long streak.
        d = ellipse(q, vec2<f32>(size, size * 0.22));
    }
    let press = 1.0 - smoothstep(-2.0, 0.6, d);
    let rim = smoothstep(0.0, 1.2, d) * (1.0 - smoothstep(1.2, 4.5, d));
    return press - 0.35 * rim;
}

struct Marks {
    // Height change (world units, down is positive press).
    h: f32,
    // Its gradient along world x and z.
    g: vec2<f32>,
};

fn marks_at(w: vec3<f32>, tb: vec4<u32>) -> Marks {
    var m: Marks;
    m.h = 0.0;
    m.g = vec2<f32>(0.0);
    let n = u32(u.counts.x);
    let up = up_vec();
    for (var word = 0u; word < 3u; word = word + 1u) {
      var bits = tb[word];
      loop {
        if (bits == 0u) {
            break;
        }
        let i = word * 32u + firstTrailingBit(bits);
        bits = bits & (bits - 1u);
        if (i >= n) {
            break;
        }
        let a = u.prints[i * 2u];
        let b = u.prints[i * 2u + 1u];
        let rel = w - a.xyz;
        let v = dot(rel, up);
        if (abs(v) > 30.0) {
            continue;
        }
        let r = vec2<f32>(rel.x, rel.z);
        if (dot(r, r) > a.w * a.w * 4.0 + 400.0) {
            continue;
        }
        let f = b.xy;
        let side = sign(b.w + 1e-6);
        let alpha = abs(b.w);
        let s = vec2<f32>(-f.y, f.x) * side;
        let q = vec2<f32>(dot(r, f), dot(r, s));
        let e = 0.8;
        let h0 = mark(q, a.w, b.z);
        let hx = mark(q + vec2<f32>(e, 0.0), a.w, b.z);
        let hy = mark(q + vec2<f32>(0.0, e), a.w, b.z);
        let depth_k = select(1.6, 3.0, b.z > 0.5) * alpha;
        m.h = m.h + h0 * depth_k;
        // Gradient in local, then back to world x/z.
        let gl = vec2<f32>(hx - h0, hy - h0) / e * depth_k;
        m.g = m.g + f * gl.x + s * gl.y;
      }
    }
    return m;
}

// How much a texel looks like sand: warm, not saturated, not dark.
fn sandy(c: vec3<f32>) -> f32 {
    let mx = max(c.r, max(c.g, c.b));
    let mn = min(c.r, min(c.g, c.b));
    let warm = smoothstep(0.02, 0.12, (c.r - c.b) / max(mx, 1e-4));
    let sat = (mx - mn) / max(mx, 1e-4);
    let y = luminance(c);
    return warm * (1.0 - smoothstep(0.6, 0.85, sat)) * smoothstep(0.015, 0.05, y);
}

// ---- Wet surfaces ----

// Rain ripples: a normal offset along world x/z.
fn ripples(xz: vec2<f32>, t: f32) -> vec2<f32> {
    var g = vec2<f32>(0.0);
    for (var k = 0; k < 3; k = k + 1) {
        let cell = 28.0 + f32(k) * 9.0;
        let p = xz / cell + vec2<f32>(f32(k) * 3.7, f32(k) * 1.3);
        let id = floor(p);
        let f = p - id - 0.5;
        let r = hash2(id + f32(k) * 11.0);
        let ph = fract(t * 0.9 + r);
        let ofs = vec2<f32>(hash2(id + 3.1), hash2(id + 7.7)) - 0.5;
        let d = length(f - ofs * 0.4);
        let ring = sin((d - ph * 0.5) * 40.0) * (1.0 - ph) * smoothstep(0.5, 0.0, abs(d - ph * 0.5) * 4.0);
        g = g + (f - ofs * 0.4) / max(d, 1e-3) * ring * 0.35;
    }
    return g;
}

// Screen-space reflection along `dir` from `w`: rgb + hit (a).
fn reflect_trace(w: vec3<f32>, dir: vec3<f32>, steps: i32, jit: f32) -> vec4<f32> {
    var t = 12.0 + jit * 20.0;
    for (var k = 0; k < steps; k = k + 1) {
        let q = w + dir * t;
        let p = pixel_of(q);
        if (p.z < 0.0 || p.x < 0.0 || p.y < 0.0 || p.x >= u.size.x || p.y >= u.size.y) {
            return vec4<f32>(0.0);
        }
        let d = depth_load(vec2<i32>(p.xy));
        if (d > p.z && d > 0.0) {
            // Behind something drawn: accept when it is near the ray.
            let s = world_at(p.xy, d);
            let gap = length(q - u.eye.xyz) - length(s.xyz - u.eye.xyz);
            if (s.w > 0.0 && gap < t * 0.35 + 40.0) {
                let edge = min(min(p.x, u.size.x - p.x), min(p.y, u.size.y - p.y));
                let fade = smoothstep(0.0, 40.0, edge) * (1.0 - f32(k) / f32(steps));
                return vec4<f32>(colour_at(p.xy), fade);
            }
        }
        t = t * 1.28 + 10.0;
    }
    return vec4<f32>(0.0);
}

// ---- Dust ----

// The colour of the ground under a puff (its base projected on screen).
fn dust_ground(i: u32) -> vec3<f32> {
    let a = u.puffs[i * 2u];
    let p = pixel_of(a.xyz - up_vec() * a.w * 0.4);
    if (p.z < 0.0) {
        return vec3<f32>(0.45, 0.36, 0.26);
    }
    let q = clamp(p.xy, vec2<f32>(0.0), u.size.xy - 1.0);
    return mix(vec3<f32>(0.45, 0.36, 0.26), colour_at(q), 0.7);
}

// Front-to-back dust over the view ray: rgb premultiplied, a coverage.
fn dust(dir: vec3<f32>, dist: f32, tb: vec4<u32>) -> vec4<f32> {
    var acc = vec4<f32>(0.0);
    let n = u32(u.counts.y);
    let e = u.eye.xyz;
    let up = up_vec();
    var bits = tb.w;
    loop {
        if (bits == 0u) {
            break;
        }
        let i = firstTrailingBit(bits);
        bits = bits & (bits - 1u);
        if (i >= n) {
            break;
        }
        let a = u.puffs[i * 2u];
        let b = u.puffs[i * 2u + 1u];
        let oc = e - a.xyz;
        let bq = dot(oc, dir);
        let cq = dot(oc, oc) - a.w * a.w;
        let disc = bq * bq - cq;
        if (disc <= 0.0) {
            continue;
        }
        let sq = sqrt(disc);
        let t0 = max(-bq - sq, 0.0);
        let t1 = min(-bq + sq, dist);
        if (t1 <= t0) {
            continue;
        }
        // Middle of the chord: billowy noise there, thinner at the edge.
        let mid = e + dir * (0.5 * (t0 + t1));
        let rel = (mid - a.xyz) / a.w;
        let edge = 1.0 - clamp(dot(rel, rel), 0.0, 1.0);
        let np = vec2<f32>(dot(mid, vec3<f32>(1.0, 0.0, 0.0)), dot(mid, up) + dot(mid, vec3<f32>(0.0, 0.0, 1.0))) / (a.w * 0.45);
        let nz = noise2(np + b.z * 31.0 - vec2<f32>(0.0, b.y * 3.0)) * 0.65 + noise2(np * 2.3 + b.z * 7.0) * 0.35;
        let dens = b.x * edge * smoothstep(0.25, 0.75, nz) * (1.0 - b.y) * (1.0 - b.y);
        let alpha = 1.0 - exp(-dens * (t1 - t0) / max(a.w, 1.0) * 2.2);
        // Lit dust in the ground's colour.
        var light = vec3<f32>(0.55);
        if (u.sun.w > 0.5) {
            let cosv = dot(dir, normalize(u.sun.xyz));
            light = light + u.sun_col.rgb * (0.45 + 0.5 * max(cosv, 0.0));
        }
        let col = dust_ground(i) * 1.15 * light;
        acc = acc + vec4<f32>(col * alpha, alpha) * (1.0 - acc.a);
    }
    return acc;
}

// ---- The frame ----

@fragment
fn fs_ground(i: VOut) -> @location(0) vec4<f32> {
    let ip = vec2<i32>(i.pos.xy);
    let s = textureLoad(src, ip, 0);
    let tb = tile_bits(i.pos.xy);
    // Nothing here: no marks or dust can touch this tile, and no wet
    // ground (or debug view) needs every pixel.
    if (u.wet.x < 0.5 && u.size.w < 0.5 && all(tb == vec4<u32>(0u))) {
        return s;
    }
    let p = i.pos.xy;
    let d = depth_load(ip);
    var c = to_linear(s.rgb);
    let up = up_vec();
    var dist = u.sun_col.w * 4.0;
    var w = vec4<f32>(0.0, 0.0, 0.0, -1.0);
    if (d > 0.0) {
        w = world_at(p, d);
    }
    // View ray.
    var far = world_at(p, max(d * 0.5, 1e-7));
    if (far.w <= 0.0) {
        far = world_at(p, 0.5);
    }
    let dir = normalize(far.xyz - u.eye.xyz);
    var dbg = 0.0;
    if (w.w > 0.0) {
        dist = length(w.xyz - u.eye.xyz);
        // Normal from the neighbours' positions (the side nearest in depth).
        let px = world_at(p + vec2<f32>(1.0, 0.0), depth_load(ip + vec2<i32>(1, 0)));
        let nx = world_at(p - vec2<f32>(1.0, 0.0), depth_load(ip - vec2<i32>(1, 0)));
        let py = world_at(p + vec2<f32>(0.0, 1.0), depth_load(ip + vec2<i32>(0, 1)));
        let ny = world_at(p - vec2<f32>(0.0, 1.0), depth_load(ip - vec2<i32>(0, 1)));
        var ex = px.xyz - w.xyz;
        if (length(nx.xyz - w.xyz) < length(ex)) {
            ex = w.xyz - nx.xyz;
        }
        var ey = py.xyz - w.xyz;
        if (length(ny.xyz - w.xyz) < length(ey)) {
            ey = w.xyz - ny.xyz;
        }
        var n = normalize(cross(ex, ey));
        if (dot(n, -dir) < 0.0) {
            n = -n;
        }
        let upness = dot(n, up);
        let flat_k = smoothstep(0.72, 0.93, upness);
        let near_k = 1.0 - smoothstep(u.sun_col.w * 0.5, u.sun_col.w, dist);

        // Footprints and body marks in sand.
        if (u.size.w > 5.5) {
            return vec4<f32>(on_character(w.xyz), u.sky_mem.z / 32.0, 0.0, 1.0);
        }
        if (u.size.w > 4.5) {
            return vec4<f32>(vec3<f32>(s.a), 1.0);
        }
        if (u.size.w > 3.5) {
            return vec4<f32>(clamp(vec3<f32>((w.y + 12.0) / 200.0 + 0.5, (w.x - 2700.0) / 1000.0 + 0.5, (w.z + 5600.0) / 1000.0 + 0.5), vec3<f32>(0.0), vec3<f32>(1.0)), s.a);
        }
        if (u.size.w > 2.5) {
            let m = marks_at(w.xyz, tb);
            return vec4<f32>(sandy(c) * flat_k, min(abs(m.h), 1.0), upness * 0.5 + 0.5, s.a);
        }
        if (u.wet.w > 0.5 && u.counts.x > 0.0) {
            let m = marks_at(w.xyz, tb);
            let k = sandy(c) * flat_k;
            if (k > 0.0 && (m.h != 0.0 || dot(m.g, m.g) > 0.0)) {
                // Light across the dents: the sun's side lights, the far
                // side shades; pressed sand a little darker.
                var l = normalize(vec2<f32>(0.4, 0.7));
                if (u.sun.w > 0.5) {
                    let sh = vec2<f32>(u.sun.x, u.sun.z);
                    if (dot(sh, sh) > 1e-4) {
                        l = normalize(sh);
                    }
                }
                let shade = clamp(1.0 + dot(m.g, l) * 0.55, 0.45, 1.5);
                let press = clamp(m.h, -1.0, 3.0);
                c = c * mix(1.0, shade * (1.0 - 0.07 * max(press, 0.0)), k);
                dbg = k * min(abs(m.h), 1.0);
            }
        }

        // Wet surfaces.
        // Wet ground: outdoors only (the outdoor memory), never on characters.
        let wet_k = u.wet.y * textureLoad(sky, vec2<i32>(2, 0), 0).r * (1.0 - on_character(w.xyz));
        if (u.wet.x > 0.5 && wet_k > 0.001) {
            let level = u.wet.x;
            let pud = puddle_at(vec2<f32>(w.x, w.z));
            // How wet: damp everywhere flat-ish; puddles on flat ground.
            var wet = 0.55 * smoothstep(0.2, 0.7, upness) + 0.25;
            var water = 0.0;
            if (level > 1.5) {
                water = pud * flat_k;
                wet = max(wet, water);
            }
            if (level > 2.5) {
                wet = max(wet, 0.8);
            }
            wet = wet * wet_k * near_k;
            water = water * wet_k * near_k;
            // Wet things are darker (water fills the pores).
            c = c * mix(1.0, 0.6, wet) * mix(1.0, 0.7, water);
            // Reflection: puddles are mirrors, damp ground is glossy.
            var rn = normalize(mix(n, up, water));
            if (level > 2.5) {
                let rp = ripples(vec2<f32>(w.x, w.z), u.size.z) * (0.4 + 0.6 * water);
                rn = normalize(rn + vec3<f32>(rp.x, 0.0, rp.y));
            }
            let r = reflect(dir, rn);
            let cosv = clamp(dot(-dir, rn), 0.0, 1.0);
            let fres = 0.02 + 0.98 * pow(1.0 - cosv, 5.0);
            let gloss = mix(0.35, 1.0, water) * wet;
            if (gloss > 0.01 && dot(r, up) > 0.0) {
                let jit = hash2(p + u.counts.w * 0.37);
                var hit = vec4<f32>(0.0);
                if (u.wet.z > 0.5) {
                    hit = reflect_trace(w.xyz, r, i32(u.wet.z), jit);
                }
                let env = mix(sky_colour(), hit.rgb, hit.a);
                // Rough damp ground blurs the mirror: less of it.
                let k = max(fres, 0.06 + 0.22 * water) * gloss;
                c = c * (1.0 - k) + env * k;
            }
            if (u.size.w > 1.5) {
                return vec4<f32>(vec3<f32>(wet, water, 0.0), s.a);
            }
        }
    }
    if (u.size.w > 0.5 && u.size.w < 1.5) {
        return vec4<f32>(vec3<f32>(dbg, dbg * 0.5, 0.0) + to_linear(s.rgb) * 0.25, s.a);
    }
    // Dust in front of everything along the ray.
    if (u.counts.z > 0.5 && u.counts.y > 0.0) {
        let dd = dust(dir, dist, tb);
        c = c * (1.0 - dd.a) + dd.rgb;
    }
    return vec4<f32>(to_display(c), s.a);
}
