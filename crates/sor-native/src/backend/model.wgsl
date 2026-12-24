// Native VU1 model[0] family: two-matrix skinning, three directional lights
// plus ambient, guard-band triangle reject, GS-style output.
// Follows `reference.rs` line for line (docs/vu1/model-base.md §3.4, §5).
//
// Vertices are pulled from storage buffers: each triangle is three
// consecutive vertex_index values, and every corner looks at all three
// vertices so the reject (any vertex outside Wc) can drop the triangle
// without a geometry stage.
//
// Like the GS, colour, depth and S·Q/T·Q/Q are interpolated linearly in
// screen space (w = 1), and the fragment divides by Q.

struct Params {
    wc: mat4x4<f32>,
    ws: mat4x4<f32>,
    lv: mat4x4<f32>,
    lc: mat4x4<f32>,
    // xy: XYOFFSET in pixels; zw: target size in GS pixels.
    offset_size: vec4<f32>,
    // x: alpha (0..255 raw), y: depth scale, z: alpha-test reference (-1 = off),
    // w: colour scale (FIX / 128 for the FIX blend, else 1).
    misc: vec4<f32>,
    // x: program (0 base, 1 no reject, 2 back-face (with the reject), 3
    // unlit, 4 world, 5 clipped, 6 clipped with back-face, 7 light map:
    // model[12]'s second pass, with the reject; 8 the same clipped:
    // model[13]'s second pass; 9 screen-UV lit (model[15]), 10 screen-UV
    // constant colour (model[10] refraction), 11 mask (model[14]), 12
    // light map with the back-face test (model[11])),
    // y: textured, z: tfx, w: tcc.
    flags: vec4<u32>,
    // Last frame's Ws for this part (motion vectors).
    prev_ws: mat4x4<f32>,
    // xy: jitter in GS pixels (upscalers); z: 1 when prev_ws/prev_joints
    // are last frame's, 0 when there is no history (motion = 0).
    jitter: vec4<f32>,
    // Effect constants: 9/10 screen UV c.xy, k; 11 the mask plane row.
    fx: vec4<f32>,
};

struct Vertex {
    pos: vec3<f32>,
    mat_a: u32,
    normal: vec3<f32>,
    mat_b: u32,
    uv: u32, // u16 u | u16 v << 16
    h: u32,
};

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var<storage, read> verts: array<Vertex>;
@group(0) @binding(2) var<storage, read> tris: array<u32>;
@group(0) @binding(3) var<storage, read> joints: array<mat4x4<f32>>;
@group(0) @binding(4) var<storage, read> prev_joints: array<mat4x4<f32>>;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(linear) color: vec4<f32>,
    @location(1) @interpolate(linear) stq: vec3<f32>,
    // Last frame's x, y, w times Q and this frame's place, both from the
    // picture's middle in GS pixels (`moved`): the motion in GS pixels
    // (previous - current), as DLSS, FSR and XeSS take it (scaled by the
    // integration if an SDK wants another unit).
    @location(2) @interpolate(linear) motion: vec3<f32>,
    @location(6) @interpolate(linear) now: vec2<f32>,
    // World position and normal times Q (divide by stq.z, like S/T), for
    // per-pixel material shading (sor-native-rhi shaders/model_material.wgsl).
    @location(3) @interpolate(linear) wq: vec3<f32>,
    @location(4) @interpolate(linear) nq: vec3<f32>,
};

fn joint(addr: u32) -> mat4x4<f32> {
    let i = addr / 4u;
    if (i >= arrayLength(&joints)) {
        return mat4x4<f32>(vec4(1.0, 0.0, 0.0, 0.0), vec4(0.0, 1.0, 0.0, 0.0), vec4(0.0, 0.0, 1.0, 0.0), vec4(0.0, 0.0, 0.0, 1.0));
    }
    return joints[i];
}

fn prev_joint(addr: u32) -> mat4x4<f32> {
    let i = addr / 4u;
    if (i >= arrayLength(&prev_joints)) {
        return joint(addr);
    }
    return prev_joints[i];
}

fn skin_with(v: Vertex, prev: bool) -> mat4x4<f32> {
    if (P.flags.x == 4u) {
        return mat4x4<f32>(vec4(1.0, 0.0, 0.0, 0.0), vec4(0.0, 1.0, 0.0, 0.0), vec4(0.0, 0.0, 1.0, 0.0), vec4(0.0, 0.0, 0.0, 1.0));
    }
    var ma: mat4x4<f32>;
    if (prev) { ma = prev_joint(v.mat_a); } else { ma = joint(v.mat_a); }
    if (v.mat_b == 0u) {
        return ma;
    }
    var mb: mat4x4<f32>;
    if (prev) { mb = prev_joint(v.mat_b); } else { mb = joint(v.mat_b); }
    let k = bitcast<f32>(0x3b842108u);
    let wa = f32((v.h & 31u) << 3u) * k;
    let wb = f32(((v.h >> 5u) & 31u) << 3u) * k;
    return mat4x4<f32>(ma[0] * wa + mb[0] * wb, ma[1] * wa + mb[1] * wb, ma[2] * wa + mb[2] * wb, ma[3] * wa + mb[3] * wb);
}

fn skin(v: Vertex) -> mat4x4<f32> {
    return skin_with(v, false);
}

fn outside(k: vec4<f32>) -> bool {
    return any(abs(k.xyz) > vec3(abs(k.w)));
}

// VU CLIPw flags: bit 0 +x, 1 -x, 2 +y, 3 -y, 4 +z, 5 -z (against |w|).
fn clip_flags(k: vec4<f32>) -> u32 {
    let w = abs(k.w);
    var f = 0u;
    if (k.x > w) { f |= 1u; }
    if (k.x < -w) { f |= 2u; }
    if (k.y > w) { f |= 4u; }
    if (k.y < -w) { f |= 8u; }
    if (k.z > w) { f |= 16u; }
    if (k.z < -w) { f |= 32u; }
    return f;
}

// A clipper record (reference.rs `ClipRec`): clip-space position, world
// position, output colour, UV.
struct Rec {
    k: vec4<f32>,
    p: vec3<f32>,
    // The same point last frame (world space).
    old: vec3<f32>,
    col: vec3<f32>,
    uv: vec2<f32>,
    n: vec3<f32>,
};

// Smallest clip w a clipped piece keeps (reference.rs CLIP_MIN_W).
const CLIP_MIN_W: f32 = 1e-3;

fn plane_out(k: vec4<f32>, pl: u32) -> bool {
    if (pl == 0u) { return k.z < -abs(k.w); }
    if (pl == 1u) { return k.z > abs(k.w); }
    return k.w < CLIP_MIN_W;
}

fn plane_dist(k: vec4<f32>, pl: u32) -> f32 {
    if (pl == 0u) { return k.z + k.w; }
    if (pl == 1u) { return k.z - k.w; }
    return k.w - CLIP_MIN_W;
}

fn cut(p: Rec, q: Rec, pl: u32) -> Rec {
    let dp = plane_dist(p.k, pl);
    let dq = plane_dist(q.k, pl);
    let t = abs(dp / (dq - dp));
    var r: Rec;
    r.k = (q.k - p.k) * t + p.k;
    r.p = (q.p - p.p) * t + p.p;
    r.old = (q.old - p.old) * t + p.old;
    r.col = (q.col - p.col) * t + p.col;
    r.uv = (q.uv - p.uv) * t + p.uv;
    r.n = (q.n - p.n) * t + p.n;
    return r;
}

fn screen_xy(p: vec3<f32>) -> vec2<f32> {
    let s = P.ws * vec4(p, 1.0);
    return s.xy * (1.0 / s.w);
}

// cz of (p1 - p2) x (p0 - p2) against h bit 10 (model-base.md §4.2).
fn back_facing(p0: vec2<f32>, p1: vec2<f32>, p2: vec2<f32>, parity: bool) -> bool {
    let a = p1 - p2;
    let b = p0 - p2;
    let cz = a.x * b.y - b.x * a.y;
    if (parity) {
        return cz < 0.0;
    }
    return cz >= 0.0;
}

fn dropped() -> VOut {
    var o: VOut;
    o.pos = vec4(-2.0, -2.0, 0.0, 1.0);
    return o;
}

// The GS vertex of a world point. `prev`: last frame's world
// position of the same point (only used when P.jitter.z != 0).
fn gs_vertex(pw: vec3<f32>, uv: vec2<f32>, rgb: vec3<f32>, prev: vec3<f32>, nw: vec3<f32>) -> VOut {
    var o: VOut;
    let s = P.ws * vec4(pw, 1.0);
    let q = 1.0 / s.w;
    // PC precision: the exact screen position and depth (the PS2 snapped
    // corners to 1/16 of its pixel and depth to whole steps: a shimmer at
    // 4K, where one PS2 pixel is 7.5 x 9.6 screen pixels).
    let xy = s.xy * q - P.offset_size.xy;
    let z = s.z * q;
    // Jitter moves the picture, not the motion vectors.
    let jx = xy + P.jitter.xy;
    o.pos = vec4(jx.x / P.offset_size.z * 2.0 - 1.0, 1.0 - jx.y / P.offset_size.w * 2.0, clamp(z * P.misc.y, 0.0, 1.0), 1.0);
    o.motion = vec3(0.0, 0.0, 1.0);
    o.now = vec2(0.0);
    if (P.jitter.z != 0.0) {
        let pp = P.prev_ws * vec4(prev, 1.0);
        // About the picture's middle, so the small numbers stay exact.
        let mid = P.offset_size.xy + P.offset_size.zw * 0.5;
        o.motion = vec3(pp.xy - mid * pp.w, pp.w) * q;
        o.now = s.xy * q - mid;
    }
    o.color = vec4(rgb, P.misc.x);
    o.stq = vec3(uv * q, q);
    o.wq = pw * q;
    o.nq = nw * q;
    return o;
}

fn colour(v: Vertex, m: mat4x4<f32>) -> vec3<f32> {
    let nw = (m * vec4(v.normal, 0.0)).xyz;
    var rgb: vec3<f32>;
    let p = P.flags.x;
    if (p == 3u || p == 7u || p == 8u || p == 10u || p == 12u) {
        rgb = P.lc[3].xyz;
    } else {
        let d = max(P.lv * vec4(nw, 1.0), vec4(0.0));
        rgb = (P.lc[3] * d.w + P.lc[0] * d.x + P.lc[1] * d.y + P.lc[2] * d.z).xyz;
    }
    return clamp(rgb, vec3(0.0), vec3(255.0));
}

// model[12] pass 2 (docs/vu1/model-effects.md, spec3): nV = R * nW,
// X = nV x H, ST = 0.5 + X.xy * Rate. R = lv columns 0-2, H = lv column 3,
// Rate = lc[0].x.
fn light_map_uv(v: Vertex, m: mat4x4<f32>) -> vec2<f32> {
    return shine_uv((m * vec4(v.normal, 0.0)).xyz, P.lv[3].xyz);
}

fn shine_uv(nw: vec3<f32>, h: vec3<f32>) -> vec2<f32> {
    let nv = (P.lv * vec4(nw, 0.0)).xyz;
    let x = vec2(h.y * nv.z - nv.y * h.z, h.z * nv.x - nv.z * h.x);
    return vec2(0.5) + x * P.lc[0].x;
}

// The same shine over a part whose own material already shines (fx.w 1,
// fx.xyz the eye), worked out per pixel. The game's half vector takes every
// point as seen straight ahead, so a flat armour plate has one shine colour
// all over and flashed white as a whole; from the real view direction the
// highlight sits on part of the plate and moves across it.
fn shine_pixel_uv(i: VOut) -> vec2<f32> {
    let h0 = P.lv[3].xyz;
    let to_eye = (P.lv * vec4(normalize(P.fx.xyz - i.wq / i.stq.z), 0.0)).xyz;
    let ahead = vec3(0.0, 0.0, select(-1.0, 1.0, to_eye.z >= 0.0));
    let l = h0 * (2.0 * dot(h0, ahead)) - ahead * dot(h0, h0);
    let h = l + to_eye * length(l);
    return shine_uv(normalize(i.nq), h * (length(h0) / max(length(h), 1e-6)));
}

// model[15]/[10]: ST = (S.xy - c) / 1024 + k * nW.xy, S the screen
// position before the 12.4 truncation (sor-vu1 effects.rs `screen_uv`).
fn screen_uv(v: Vertex, m: mat4x4<f32>, pw: vec3<f32>) -> vec2<f32> {
    let nw = (m * vec4(v.normal, 0.0)).xyz;
    let s = P.ws * vec4(pw, 1.0);
    let sq = s.xy * (1.0 / s.w);
    return (sq - P.fx.xy) * (1.0 / 1024.0) + nw.xy * P.fx.z;
}

// Whether the draw is indexed (sor-native-rhi `indexed.rs`): `vi` is then
// the vertex itself, and nothing of the draw is rejected or clipped. Always
// false but in `model_wgsl_rhi`'s copy.
fn indexed() -> bool {
    return false;
}

// Programs 0..4 take three invocations per triangle. The clipping
// programs (5: model[3], 6: model[4] with the back-face test) take nine:
// up to three fan triangles of the triangle's visible piece
// (docs/vu1/clipping.md; reference.rs `model_clip_polygon`), and their
// triangle list carries the strip across batches.
@vertex
fn vs(@builtin(vertex_index) vi: u32) -> VOut {
    let prog = P.flags.x;
    let own = indexed();
    let clip = !own && (prog == 5u || prog == 6u || prog == 8u);
    var per = 3u;
    if (clip) { per = 9u; }
    let tri = vi / per;
    var sub = (vi % per) / 3u;
    var corner = vi % 3u;
    // The corners worked out: all three, or an indexed draw's one.
    var corners = 3u;
    if (own) {
        sub = 0u;
        corner = 0u;
        corners = 1u;
    }
    let reject = prog == 0u || (prog >= 2u && prog <= 4u) || prog == 7u || prog >= 9u;
    let cull = prog == 2u || prog == 6u || prog == 12u;
    var recs: array<Rec, 3>;
    var flags: array<u32, 3>;
    var last_h = 0u;
    var mask_out = false;
    for (var c = 0u; c < corners; c++) {
        var at = vi;
        if (!own) {
            at = tris[tri * 3u + c];
        }
        let v = verts[at];
        let m = skin(v);
        let pw = (m * vec4(v.pos, 1.0)).xyz;
        recs[c].k = P.wc * vec4(pw, 1.0);
        recs[c].p = pw;
        recs[c].uv = vec2(f32(v.uv & 0xffffu), f32(v.uv >> 16u)) / 4096.0;
        if (prog == 7u || prog == 8u || prog == 12u) {
            recs[c].uv = light_map_uv(v, m);
        }
        if (prog == 9u || prog == 10u) {
            recs[c].uv = screen_uv(v, m, pw);
        }
        // model[14]: the vertex that completes the triangle is not kicked
        // when it lies behind the mask plane (sign bit, -0 included).
        if (prog == 11u && c == 2u && (bitcast<u32>(dot(P.fx, vec4(pw, 1.0))) >> 31u) != 0u) {
            mask_out = true;
        }
        if (!own) {
            flags[c] = clip_flags(recs[c].k);
        }
        last_h = v.h;
        // Colour and motion only where they are used: this corner, or all
        // three for a clipped piece.
        if (c == corner || clip) {
            recs[c].col = colour(v, m);
            recs[c].n = (m * vec4(v.normal, 0.0)).xyz;
            recs[c].old = recs[c].p;
            if (P.jitter.z != 0.0) {
                recs[c].old = (skin_with(v, true) * vec4(v.pos, 1.0)).xyz;
            }
        }
    }
    let parity = (last_h & 0x400u) != 0u;
    let any_out = (flags[0] | flags[1] | flags[2]) != 0u;
    if (!clip || !any_out) {
        if (sub != 0u || (reject && any_out) || mask_out) {
            return dropped();
        }
        if (cull && back_facing(screen_xy(recs[0].p), screen_xy(recs[1].p), screen_xy(recs[2].p), parity)) {
            return dropped();
        }
        let r = recs[corner];
        return gs_vertex(r.p, r.uv, r.col, r.old, r.n);
    }
    if ((flags[0] & flags[1] & flags[2]) != 0u) {
        return dropped();
    }
    // Sutherland-Hodgman against -z, +z and the w floor: at most 6 points.
    var a: array<Rec, 6>;
    var b: array<Rec, 6>;
    a[0] = recs[0];
    a[1] = recs[1];
    a[2] = recs[2];
    var n = 3u;
    for (var pl = 0u; pl < 3u; pl++) {
        var m = 0u;
        for (var e = 0u; e < n; e++) {
            let p = a[e];
            let q = a[(e + 1u) % n];
            let po = plane_out(p.k, pl);
            let qo = plane_out(q.k, pl);
            if (!po) {
                b[m] = p;
                m++;
            }
            if (po != qo) {
                b[m] = cut(p, q, pl);
                m++;
            }
        }
        if (m < 3u) {
            return dropped();
        }
        n = m;
        for (var e = 0u; e < n; e++) {
            a[e] = b[e];
        }
    }
    if (sub + 2u >= n) {
        return dropped();
    }
    if (cull && back_facing(screen_xy(a[0].p), screen_xy(a[1].p), screen_xy(a[2].p), parity)) {
        return dropped();
    }
    var idx = 0u;
    if (corner != 0u) {
        idx = sub + corner;
    }
    let r = a[idx];
    return gs_vertex(r.p, r.uv, clamp(r.col, vec3(0.0), vec3(255.0)), r.old, r.n);
}

// Output convention shared with sor-render: rgb / 255, alpha / 128.
fn shade(i: VOut) -> vec4<f32> {
    var c = i.color; // 0..255, alpha 0..128 = 0..1
    if (P.flags.y != 0u) {
        var st = i.stq.xy / i.stq.z;
        if (P.fx.w == 1.0 && (P.flags.x == 7u || P.flags.x == 8u || P.flags.x == 12u)) {
            st = shine_pixel_uv(i);
        }
        let t = textureSample(tex, samp, st) * 255.0;
        let tfx = P.flags.z;
        if (tfx == 0u) { // MODULATE
            let rgb = min(t.rgb * c.rgb / 128.0, vec3(255.0));
            var a = c.a;
            if (P.flags.w != 0u) { a = min(t.a * c.a / 128.0, 255.0); }
            c = vec4(rgb, a);
        } else if (tfx == 1u) { // DECAL
            c = vec4(t.rgb, select(c.a, t.a, P.flags.w != 0u));
        } else { // HIGHLIGHT / HIGHLIGHT2
            let rgb = min(t.rgb * c.rgb / 128.0 + c.a, vec3(255.0));
            var a = c.a;
            if (P.flags.w != 0u) { a = select(t.a + c.a, t.a, tfx == 3u); }
            c = vec4(rgb, a);
        }
    }
    if (P.misc.z >= 0.0 && c.a < P.misc.z) {
        discard;
    }
    // AFAIL = RGB_ONLY's second pass: only the pixels that failed.
    if (P.misc.z <= -2.0 && c.a >= -2.0 - P.misc.z) {
        discard;
    }
    return vec4(c.rgb * P.misc.w / 255.0, c.a / 128.0);
}

@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    return shade(i);
}

// Screen motion to last frame in GS pixels (previous - current). Worked out
// here, at the pixel: worked out at the corners and spread over the triangle
// it bends on big near ones (the ground at the camera's feet), and is
// nonsense where a corner lies behind the camera.
fn moved(i: VOut) -> vec2<f32> {
    if (i.motion.z <= 1e-6) {
        // Behind the camera last frame: nothing there to look back at.
        return vec2(4096.0);
    }
    let m = i.motion.xy / i.motion.z - i.now;
    return select(m, vec2(0.0), abs(m) < vec2(1e-3));
}

struct MvOut {
    @location(0) color: vec4<f32>,
    @location(1) motion: vec2<f32>,
};

// Scene targets with a motion-vector attachment (upscalers, frame
// generation).
@fragment
fn fs_mv(i: VOut) -> MvOut {
    var o: MvOut;
    o.color = shade(i);
    o.motion = moved(i);
    return o;
}

struct MaskOut {
    @location(0) caster: vec4<f32>,
    @location(1) recv: vec4<f32>,
};

// Planar shadow casters (backend/shadow.rs): coverage only, after the
// part's alpha test (cut-out parts). The pipeline's write masks pick the
// group's channel.
@fragment
fn fs_mask(i: VOut) -> MaskOut {
    let c = shade(i);
    var o: MaskOut;
    o.caster = vec4(1.0, 1.0, 1.0, c.a * 0.0 + 1.0);
    // Shadow map (jitter.w 1): the depth from the light, kept per group
    // by a MIN blend.
    if (P.jitter.w > 0.5) {
        o.caster = vec4(i.pos.z);
    }
    o.recv = o.caster;
    return o;
}
