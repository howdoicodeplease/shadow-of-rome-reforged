// Native VU1 stage[0..7]: level geometry. Prelit vertex colours, optional
// four point lights (stage[2]/[3]/[6]/[7]), guard-band triangle reject or
// full clipping (stage[4..7]), optional screen-space back-face test
// (stage[1]/[3]/[5]/[7]), per-vertex fog.
// Follows `reference.rs` (`stage_vertex`, `stage_back_facing`) line for
// line (docs/vu1/stage.md §3, §5).
//
// Vertices are pulled from storage buffers. `tris` holds, per triangle,
// the index i of the vertex that closes it; the triangle is (i-2, i-1, i)
// of the part's one long strip, so all three corners are read by every
// corner (reject and back-face need them all).

struct Params {
    wc: mat4x4<f32>,
    ws: mat4x4<f32>,
    // Rows: light colour j (rgb, radius).
    lc: mat4x4<f32>,
    // Rows 0..2: x, y, z of lights 0..3; row 3: k^2 per light.
    lv: mat4x4<f32>,
    // xy: XYOFFSET in pixels; zw: target size in GS pixels.
    offset_size: vec4<f32>,
    // x: alpha (0..255 raw), y: depth scale, z: alpha-test reference (-1 =
    // off), w: fog scale fs.
    misc: vec4<f32>,
    // x: bit 0 back-face test, bit 1 lit, bit 2 clipping, bit 3 light in
    // shadow-receiver tags (sor_native::items::SHADOW_MERGE), bits 7..10 and
    // 16..31 natural ground (sor_native::seams), bit 11 indexed
    // (sor-native-rhi `indexed.rs`): the vertex index is the vertex itself,
    // and nothing of the draw is rejected or clipped, bit 12 the modern sky
    // (`modern_sky`: lc and lv are its colours, not lights),
    // bit 13 the land in a painted sky's picture alone (`land_share`, lc); y:
    // textured,
    // z: tfx, w: tcc.
    flags: vec4<u32>,
    // rgb: FOGCOL (0..255); w: 1 when the part is fogged (PRIM.FGE).
    fog: vec4<f32>,
    prev_ws: mat4x4<f32>,
    // xy: jitter in GS pixels; z: 1 when prev_ws is last frame's; w:
    // parallax relief depth (fraction of a texture repeat; 0 = off). With
    // it on, the texture's alpha is the height (sor_native::parallax).
    jitter: vec4<f32>,
};

struct Vertex {
    pos: vec3<f32>,
    uv: u32, // u16 u | u16 v << 16
    rgbf: u32, // r | g << 8 | b << 16 | f << 24
};

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var<storage, read> verts: array<Vertex>;
@group(0) @binding(2) var<storage, read> tris: array<u32>;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(linear) color: vec4<f32>,
    @location(1) @interpolate(linear) stq: vec3<f32>,
    // Last frame's x, y, w times Q and this frame's place, both from the
    // picture's middle in GS pixels (`moved`).
    @location(2) @interpolate(linear) motion: vec3<f32>,
    @location(6) @interpolate(linear) now: vec2<f32>,
    // XYZF2.F, 0..255.
    @location(3) @interpolate(linear) fog: f32,
    // 1: PRIM.FGE cleared (a clipped piece, Prim1).
    @location(4) @interpolate(flat) no_fog: u32,
    // Object-space position * q (perspective-correct like stq), for the
    // parallax tangent frame.
    @location(5) @interpolate(linear) pq: vec3<f32>,
};

// sor_native::seams: flags.x bits.
const HIDE_U: u32 = 128u;
const HIDE_V: u32 = 256u;
const OVERLAY: u32 = 512u;
const DARK_HIGH: u32 = 1024u;
// Share of the way to the eye an overlay's depth is taken nearer.
const OVERLAY_NEAR: f32 = 3e-4;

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

fn lit(p: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    let dx = P.lv[0] - vec4(p.x);
    let dy = P.lv[1] - vec4(p.y);
    let dz = P.lv[2] - vec4(p.z);
    let a = max(vec4(1.0) - (dx * dx + dy * dy + dz * dz) * P.lv[3], vec4(0.0));
    let col = c + P.lc[0].xyz * 128.0 * a.x + P.lc[1].xyz * 128.0 * a.y + P.lc[2].xyz * 128.0 * a.z + P.lc[3].xyz * 128.0 * a.w;
    return clamp(col, vec3(0.0), vec3(255.0));
}

// A clipper record (reference.rs `ClipRec`): clip-space position, object
// position, output colour, UV.
struct Rec {
    k: vec4<f32>,
    // Screen-space homogeneous position (Ws), for the screen band planes.
    s: vec4<f32>,
    p: vec3<f32>,
    col: vec3<f32>,
    uv: vec2<f32>,
    // How much of a ground overlay shows (sor_native::seams).
    part: f32,
};

// Smallest clip w a clipped piece keeps (reference.rs CLIP_MIN_W).
const CLIP_MIN_W: f32 = 1e-3;

// The screen band: the target plus a quarter of its size on every side (GS
// pixels). Pieces are clipped to it (planes 3..6) so the rasterizer only
// gets points within 1.5x the viewport, whatever its guard band (lavapipe
// garbled floor textures at 2x): the
// picture can be exactly the screen's height (no 512-line margin).
fn band() -> vec4<f32> {
    let m = P.offset_size.zw * 0.25;
    let lo = P.offset_size.xy - m;
    return vec4(lo, lo + P.offset_size.zw + 2.0 * m);
}

// Distance to plane `pl` (the cut only uses its ratio; band planes: >= 0
// inside).
fn plane_dist(r: Rec, pl: u32) -> f32 {
    switch pl {
        case 0u: { return r.k.z + r.k.w; }
        case 1u: { return r.k.z - r.k.w; }
        case 2u: { return r.k.w - CLIP_MIN_W; }
        default: {
            let b = band();
            switch pl {
                case 3u: { return r.s.x - b.x * r.s.w; }
                case 4u: { return b.z * r.s.w - r.s.x; }
                case 5u: { return r.s.y - b.y * r.s.w; }
                default: { return b.w * r.s.w - r.s.y; }
            }
        }
    }
}

fn plane_out(r: Rec, pl: u32) -> bool {
    switch pl {
        case 0u: { return r.k.z < -abs(r.k.w); }
        case 1u: { return r.k.z > abs(r.k.w); }
        case 2u: { return r.k.w < CLIP_MIN_W; }
        default: { return plane_dist(r, pl) < 0.0; }
    }
}

// Outside the screen band (needs s.w > 0).
fn band_out(s: vec4<f32>) -> bool {
    let b = band();
    let xy = s.xy / s.w;
    return s.w <= 0.0 || xy.x < b.x || xy.x > b.z || xy.y < b.y || xy.y > b.w;
}

fn cut(p: Rec, q: Rec, pl: u32) -> Rec {
    let dp = plane_dist(p, pl);
    let dq = plane_dist(q, pl);
    let t = abs(dp / (dq - dp));
    var r: Rec;
    r.k = (q.k - p.k) * t + p.k;
    r.s = (q.s - p.s) * t + p.s;
    r.p = (q.p - p.p) * t + p.p;
    r.col = (q.col - p.col) * t + p.col;
    r.uv = (q.uv - p.uv) * t + p.uv;
    r.part = (q.part - p.part) * t + p.part;
    return r;
}

fn screen_xy(p: vec3<f32>) -> vec2<f32> {
    let s = P.ws * vec4(p, 1.0);
    return s.xy * (1.0 / s.w);
}

// cz of (p1 - p2) x (p0 - p2) against f bit 0 (stage.md §5.1).
fn back_facing(p0: vec2<f32>, p1: vec2<f32>, p2: vec2<f32>, parity: bool) -> bool {
    let a = p1 - p2;
    let b = p0 - p2;
    let cz = a.x * b.y - b.x * a.y;
    if (parity) {
        return cz < 0.0;
    }
    return cz >= 0.0;
}

// The GS vertex of an object-space point (reference.rs `stage_gs`).
fn gs_vertex(r: Rec, rgb: vec3<f32>, no_fog: bool) -> VOut {
    let pos = r.p;
    let uv = r.uv;
    var o: VOut;
    let p = vec4(pos, 1.0);
    let s = P.ws * p;
    let q = 1.0 / s.w;
    // PC precision: the exact screen position and depth (the PS2 snapped
    // corners to 1/16 of its pixel and depth to whole steps: a shimmer at
    // 4K, where one PS2 pixel is 7.5 x 9.6 screen pixels).
    let xy = s.xy * q - P.offset_size.xy;
    let z = s.z * q;
    let jx = xy + P.jitter.xy;
    o.pos = vec4(jx.x / P.offset_size.z * 2.0 - 1.0, 1.0 - jx.y / P.offset_size.w * 2.0, clamp(z * P.misc.y, 0.0, 1.0), 1.0);
    o.motion = vec3(0.0, 0.0, 1.0);
    o.now = vec2(0.0);
    if (P.jitter.z != 0.0) {
        let pp = P.prev_ws * p;
        // About the picture's middle, so the small numbers stay exact.
        let mid = P.offset_size.xy + P.offset_size.zw * 0.5;
        o.motion = vec3(pp.xy - mid * pp.w, pp.w) * q;
        o.now = s.xy * q - mid;
    }
    o.color = vec4(rgb, P.misc.x);
    if ((P.flags.x & 64u) != 0u) {
        // Real lights (sor_native::rt::relight): exactly the light per
        // surface point, so the ray tracing composite can divide it out
        // (the PS2 spread it across the screen, which bends it).
        o.color = vec4(rgb * q, P.misc.x);
    }
    if ((P.flags.x & OVERLAY) != 0u) {
        // On the ground it lies on: as seen a little nearer to the eye.
        let e = eye_object();
        let n = P.ws * vec4(mix(pos, e.xyz, OVERLAY_NEAR), 1.0);
        o.pos.z = clamp(n.z / n.w * P.misc.y, 0.0, 1.0);
        o.color.a = r.part;
    }
    o.stq = vec3(uv * q, q);
    o.pq = pos * q;
    // F = min(fs * z / w, 255), unrounded (the PS2 kept 8 bits; a value
    // below 0 wrapped round to 256 + F there, kept).
    let f = min(P.misc.w * s.z * q, 255.0);
    o.fog = clamp(select(f, f + 256.0, f < 0.0), 0.0, 255.0);
    o.no_fog = u32(no_fog);
    if (P.misc.w < 0.0) {
        // Our own fog on the harbour's sea (sor-render `sea`), also on
        // clipped pieces; the pixel holds it to 0..255.
        o.fog = -P.misc.w * s.z * q;
        o.no_fog = 0u;
    }
    return o;
}

fn dropped() -> VOut {
    var o: VOut;
    o.pos = vec4(-2.0, -2.0, 0.0, 1.0);
    return o;
}

// Without clipping (flags.x bit 2 clear) three invocations per triangle:
// the strip triangle, dropped if any vertex is outside Wc. With clipping
// (stage[4..7]) or the screen band (flags.x bit 4, `band_clip`) CLIP_PER:
// up to CLIP_PER / 3 fan triangles of the triangle's visible piece
// (docs/vu1/clipping.md; reference.rs `stage_clip_polygon`), clipped
// against -z, +z, the w floor (clipping programs, a point outside Wc) and
// then the screen band (`band`) when a point is outside it.
const CLIP_PER: u32 = 18u;
const MAX_POLY: u32 = 10u;

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> VOut {
    let clip = (P.flags.x & 4u) != 0u;
    let band_on = (P.flags.x & 16u) != 0u;
    var per = 3u;
    if (clip || band_on) { per = CLIP_PER; }
    // The corners worked out: all three, or an indexed draw's one.
    let own = (P.flags.x & 2048u) != 0u;
    var first_v = vi;
    var sub = 0u;
    var corner = 0u;
    var corners = 1u;
    if (!own) {
        first_v = tris[vi / per] - 2u;
        sub = (vi % per) / 3u;
        corner = vi % 3u;
        corners = 3u;
    }
    var recs: array<Rec, 3>;
    var flags: array<u32, 3>;
    for (var c = 0u; c < corners; c++) {
        let v = verts[first_v + c];
        var rgb = vec3(f32(v.rgbf & 0xffu), f32((v.rgbf >> 8u) & 0xffu), f32((v.rgbf >> 16u) & 0xffu));
        if ((P.flags.x & 2u) != 0u) {
            rgb = lit(v.pos, rgb);
        }
        recs[c].k = P.wc * vec4(v.pos, 1.0);
        recs[c].s = P.ws * vec4(v.pos, 1.0);
        recs[c].p = v.pos;
        recs[c].col = rgb;
        recs[c].uv = vec2(f32(v.uv & 0xffffu), f32(v.uv >> 16u)) / 4096.0;
        recs[c].part = f32(v.rgbf >> 26u) / 63.0 * 1.26;
        if (!own) {
            flags[c] = clip_flags(recs[c].k);
        }
    }
    // flags.x bit 5: the mirrored sense (stage[11]/[12], water reflection).
    let parity = ((verts[first_v + corners - 1u].rgbf & 0x1000000u) != 0u) != ((P.flags.x & 32u) != 0u);
    let cull = (P.flags.x & 1u) != 0u;
    let any_out = (flags[0] | flags[1] | flags[2]) != 0u;
    let wide = !own && band_on && (band_out(recs[0].s) || band_out(recs[1].s) || band_out(recs[2].s));
    if ((!clip && any_out) || (!any_out && !wide)) {
        if (any_out || sub != 0u) {
            return dropped();
        }
        if (cull && back_facing(screen_xy(recs[0].p), screen_xy(recs[1].p), screen_xy(recs[2].p), parity)) {
            return dropped();
        }
        let r = recs[corner];
        return gs_vertex(r, r.col, false);
    }
    if ((flags[0] & flags[1] & flags[2]) != 0u) {
        return dropped();
    }
    // Sutherland-Hodgman against -z, +z and the w floor (only when a point
    // is outside Wc, as the VU does), then the screen band.
    var a: array<Rec, MAX_POLY>;
    var b: array<Rec, MAX_POLY>;
    a[0] = recs[0];
    a[1] = recs[1];
    a[2] = recs[2];
    var n = 3u;
    var first = 3u;
    if (any_out && clip) { first = 0u; }
    var end = 3u;
    if (wide) { end = 7u; }
    for (var pl = first; pl < end; pl++) {
        var m = 0u;
        for (var e = 0u; e < n; e++) {
            let p = a[e];
            let q = a[(e + 1u) % n];
            let po = plane_out(p, pl);
            let qo = plane_out(q, pl);
            if (!po && m < MAX_POLY) {
                b[m] = p;
                m++;
            }
            if (po != qo && m < MAX_POLY) {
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
    // The back-face test on the first fan triangle (the VU's emit); with
    // only the screen band cut, on the strip triangle itself.
    if (cull) {
        var bf: bool;
        if (any_out) {
            bf = back_facing(screen_xy(a[0].p), screen_xy(a[1].p), screen_xy(a[2].p), parity);
        } else {
            bf = back_facing(screen_xy(recs[0].p), screen_xy(recs[1].p), screen_xy(recs[2].p), parity);
        }
        if (bf) {
            return dropped();
        }
    }
    var idx = 0u;
    if (corner != 0u) {
        idx = sub + corner;
    }
    let r = a[idx];
    // A piece cut only by the band keeps the strip's colour and fog
    // handling; one the VU clipped is drawn as its clipper emits it.
    if (!any_out) {
        return gs_vertex(r, r.col, false);
    }
    return gs_vertex(r, clamp(r.col, vec3(0.0), vec3(255.0)), true);
}

// The eye in object space: the point the clip matrix sends to x = y = w = 0.
fn eye_object() -> vec4<f32> {
    let a = vec3(P.wc[0].x, P.wc[1].x, P.wc[2].x);
    let b = vec3(P.wc[0].y, P.wc[1].y, P.wc[2].y);
    let c = vec3(P.wc[0].w, P.wc[1].w, P.wc[2].w);
    let d = -vec3(P.wc[3].x, P.wc[3].y, P.wc[3].w);
    let bc = cross(b, c);
    let det = dot(a, bc);
    if (abs(det) < 1e-20) {
        return vec4(0.0);
    }
    return vec4((d.x * bc + d.y * cross(c, a) + d.z * cross(a, b)) / det, 1.0);
}

// Longest texture repeat (world units, ~cm) the relief depth scales with.
const MAX_REPEAT: f32 = 200.0;

// Natural ground (sor_native::seams): how high it is at uv, from its
// brightness at 128 texels a repeat; about -0.5..0.5 round its mean. `wide`:
// a pixel's width there in repeats (what is finer would only flicker).
fn ground_height(uv: vec2<f32>, wide: f32) -> f32 {
    let lod = log2(max(f32(textureDimensions(tex).x) * max(wide, 1.0 / 128.0), 1.0));
    let c = textureSampleLevel(tex, samp, uv, lod).rgb;
    let mean = f32((P.flags.x >> 16u) & 0xffu);
    let spread = max(f32(P.flags.x >> 24u) * 0.5, 1.0);
    let h = (dot(c, vec3(1.0 / 3.0)) * 255.0 - mean) / (4.0 * spread);
    return select(h, -h, (P.flags.x & DARK_HIGH) != 0u);
}

// Whether the ground half a repeat on (height `b`) shows instead of the
// one here (`a`), `f` into the repeat: always at its border, never further
// than 0.12 from it, between by which is higher.
fn ground_other(f: f32, a: f32, b: f32) -> bool {
    let near = 1.0 - min(f, 1.0 - f) / 0.12;
    return near > 0.0 && near + clamp((b - a) * 0.6, -0.5, 0.5) > 0.5;
}

// Where to look up ground whose repeats' borders do not show (xy), and the
// height there (z).
fn ground_along_u(uv: vec2<f32>, wide: f32) -> vec3<f32> {
    let h = ground_height(uv, wide);
    if ((P.flags.x & HIDE_U) != 0u) {
        let on = uv + vec2(0.5, 0.0);
        let k = ground_height(on, wide);
        if (ground_other(fract(uv.x), h, k)) {
            return vec3(on, k);
        }
    }
    return vec3(uv, h);
}

fn ground_uv(uv: vec2<f32>, du1: vec2<f32>, du2: vec2<f32>) -> vec3<f32> {
    let wide = sqrt(length(du1) * length(du2));
    let g = ground_along_u(uv, wide);
    if ((P.flags.x & HIDE_V) != 0u) {
        let k = ground_along_u(uv + vec2(0.0, 0.5), wide);
        if (ground_other(fract(uv.y), g.z, k.z)) {
            return k;
        }
    }
    return g;
}

// How much of a ground overlay covers what it lies on: `part` from its
// vertices, `h` its height here.
fn overlay_alpha(part: f32, h: f32) -> f32 {
    return clamp((part + clamp(h * 0.6, -0.5, 0.5) - 0.5) * 10.0 + 0.5, 0.0, 1.0);
}

// The relief height (texture alpha, 1 = surface) at uv, bilinear from the
// top level with wrapping (parallax textures always repeat), whatever the
// sampler filters: a nearest-sampled height marches in visible steps.
fn height_at(uv: vec2<f32>) -> f32 {
    let size = vec2<i32>(textureDimensions(tex));
    let x = uv * vec2<f32>(size) - 0.5;
    let i0 = vec2<i32>(floor(x));
    let f = x - floor(x);
    let a = textureLoad(tex, ((i0 % size) + size) % size, 0).a;
    let b = textureLoad(tex, ((i0 + vec2(1, 0)) % size + size) % size, 0).a;
    let c = textureLoad(tex, ((i0 + vec2(0, 1)) % size + size) % size, 0).a;
    let d = textureLoad(tex, ((i0 + vec2(1, 1)) % size + size) % size, 0).a;
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// Parallax occlusion mapping (sor_native::parallax): the UV where the view
// ray meets the height field in the texture's alpha (1 = surface), and the
// height there (z). The tangent frame is the triangle's, from screen
// derivatives of the object position and UV (gradients of u and v in the
// surface plane), so level meshes need no tangents. Fades out where a
// texel is smaller than a pixel.
fn parallax(i: VOut, uv: vec2<f32>, du1: vec2<f32>, du2: vec2<f32>) -> vec3<f32> {
    let p = i.pq / i.stq.z;
    let dp1 = dpdx(p);
    let dp2 = dpdy(p);
    let e = eye_object();
    var n = cross(dp1, dp2);
    let nl = length(n);
    let v = e.xyz - p;
    let vl = length(v);
    if (e.w == 0.0 || nl < 1e-20 || vl < 1e-6) {
        return vec3(uv, 1.0);
    }
    n = n / nl;
    let vn = v / vl;
    if (dot(n, vn) < 0.0) {
        n = -n;
    }
    let p2 = cross(dp2, n);
    let p1 = cross(n, dp1);
    let det = dot(dp1, p2);
    if (abs(det) < 1e-20) {
        return vec3(uv, 1.0);
    }
    let gu = (p2 * du1.x + p1 * du2.x) / det;
    let gv = (p2 * du1.y + p1 * du2.y) / det;
    let size = vec2<f32>(textureDimensions(tex));
    let footprint = max(length(du1 * size), length(du2 * size));
    let fade = 1.0 - smoothstep(1.5, 4.0, footprint);
    if (fade <= 0.0) {
        return vec3(uv, 1.0);
    }
    let cosv = dot(n, vn);
    let ndv = max(cosv, 0.2);
    // UV move from the top of the relief to its bottom: the ray goes
    // depth / (n.v) along -v; depth is a share of one texture repeat, but
    // never as if the repeat were longer than MAX_REPEAT world units (~cm):
    // a texture stretched over a whole hillside would otherwise grow
    // relief tens of centimetres tall. It also flattens at grazing angles,
    // where a march draws its layers as spikes.
    let repeat_len = min(2.0 / max(length(gu) + length(gv), 1e-20), MAX_REPEAT);
    let depth = P.jitter.w * fade * smoothstep(0.1, 0.35, cosv) * repeat_len;
    if (depth <= 0.0) {
        return vec3(uv, 1.0);
    }
    let shift = -vec2(dot(vn, gu), dot(vn, gv)) / ndv * depth;
    let steps = u32(round(mix(8.0, 32.0, 1.0 - ndv) * max(fade, 0.25)));
    let layer = 1.0 / f32(max(steps, 4u));
    var d = 0.0;
    var pd = 0.0;
    var s = 1.0 - height_at(uv);
    var ps = s;
    var k = 0u;
    loop {
        if (k >= 32u || d >= s) {
            break;
        }
        pd = d;
        ps = s;
        d += layer;
        s = 1.0 - height_at(uv + shift * d);
        k++;
    }
    let after = s - d;
    let before = ps - pd;
    let den = before - after;
    var t = 1.0;
    if (abs(den) > 1e-6) {
        t = clamp(before / den, 0.0, 1.0);
    }
    let hit = pd + (d - pd) * t;
    return vec3(uv + shift * hit, 1.0 - hit * fade);
}

// The vertex light at this pixel.
fn vertex_light(i: VOut) -> vec4<f32> {
    if ((P.flags.x & 64u) != 0u) {
        return vec4(i.color.rgb / i.stq.z, i.color.a);
    }
    return i.color;
}

const SKY: u32 = 4096u;
const LAND: u32 = 8192u;

// How much of a painted sky's picture (`t`, 0..1, at height `v` of it) is
// land, which stays in front of the modern sky (sor_native::sky `Land`).
fn land_share(t: vec3<f32>, v: f32) -> f32 {
    let k = P.lc[0];
    let what = select(-dot(t, vec3(0.299, 0.587, 0.114)), t.r - t.b, P.lc[1].x != 0.0);
    return max(smoothstep(k.x, k.x + 0.01, v) * smoothstep(k.z, k.w, what), smoothstep(k.y, k.y + 0.006, v));
}

const PI: f32 = 3.14159265;

// The clouds' picture (sor_native::sky_bake) in the direction `d`, smooth
// between its texels (cubic: at 4K a texel is several pixels wide). Only
// level 0: the direction jumps by a whole turn at the picture's seam.
fn sky_clouds(d: vec3<f32>, away: vec2<f32>) -> vec4<f32> {
    let el = asin(clamp(d.y, 0.0, 1.0));
    // From the sun's own direction, which is the picture's middle.
    let az = atan2(d.z * away.x - d.x * away.y, d.x * away.x + d.z * away.y);
    let size = vec2<f32>(textureDimensions(tex));
    let v = 1.0 - pow(el / (0.5 * PI), 1.0 / 1.5);
    let at = vec2(az / (2.0 * PI) + 0.5, v) * size - 0.5;
    let p = floor(at);
    let f = at - p;
    let f2 = f * f;
    let f3 = f2 * f;
    let w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    let w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    let w3 = f3 / 6.0;
    let w2 = 1.0 - w0 - w1 - w3;
    let g0 = w0 + w1;
    let g1 = w2 + w3;
    var a = p - 0.5 + w1 / g0;
    var b = p + 1.5 + w3 / g1;
    // The two reads a side fall between texels: the sampler mixes those.
    a.y = clamp(a.y, 0.5, size.y - 0.5);
    b.y = clamp(b.y, 0.5, size.y - 0.5);
    a = a / size;
    b = b / size;
    return (textureSampleLevel(tex, samp, vec2(a.x, a.y), 0.0) * g0.x + textureSampleLevel(tex, samp, vec2(b.x, a.y), 0.0) * g1.x) * g0.y
        + (textureSampleLevel(tex, samp, vec2(a.x, b.y), 0.0) * g0.x + textureSampleLevel(tex, samp, vec2(b.x, b.y), 0.0) * g1.x) * g1.y;
}

// `d` looked up as the clouds are once they have drifted `far` kilometres
// along x, on a layer `h` kilometres up.
fn sky_drift(d: vec3<f32>, far: f32, h: f32) -> vec3<f32> {
    // The layer is that far off in this direction (it bends down with the
    // earth: never further than this lets it be).
    let t = h / (d.y + 0.035);
    return normalize(d - vec3(far / t, 0.0, far * 0.35 / t));
}

fn sky_hash(p: vec3<f32>) -> vec3<f32> {
    var q = vec3<u32>(vec3<i32>(p) + 4096) * vec3(1597334673u, 3812015801u, 2798796415u);
    let n = (q.x ^ q.y ^ q.z) * vec3(1597334673u, 3812015801u, 2798796415u);
    return vec3<f32>(n >> vec3(8u)) / 16777216.0;
}

// Stars: at most one in each cell of a cube round the eye, `wide` a pixel's
// size there. Never narrower than a pixel, so none blinks as the view turns.
fn sky_stars(d: vec3<f32>, wide: f32, time: f32) -> vec3<f32> {
    let m = max(abs(d.x), max(abs(d.y), abs(d.z)));
    let c = d / m * 70.0;
    let cell = floor(c);
    let h = sky_hash(cell);
    // One cell in ten, few of them bright.
    if (h.x > 0.10) {
        return vec3(0.0);
    }
    let h2 = sky_hash(cell + 311.0);
    // Its place in the cell, on the cube's face.
    let sd = normalize(select(cell + 0.25 + 0.5 * h2, c, abs(d) >= vec3(m)));
    let bright = pow(h.y, 7.0) * 2.2 + 0.07;
    let r = max(0.00055, wide * 0.85);
    let off = length(d - sd) / r;
    let share = min(0.00055 * 0.00055 / (r * r) * 2.2, 1.0);
    let twinkle = 1.0 + 0.22 * sin(time * (2.0 + 3.0 * h2.x) + h.z * 40.0) * (1.0 - d.y);
    let tint = mix(vec3(1.0, 0.82, 0.62), vec3(0.72, 0.84, 1.0), h2.z);
    return tint * (bright * share * twinkle * exp(-off * off * 1.4));
}

// The moon's face, across it -1..1: grey seas on it, dim at its rim.
fn sky_moon(p: vec2<f32>) -> f32 {
    let r2 = dot(p, p);
    let z = sqrt(max(1.0 - r2, 0.0));
    var sea = 0.0;
    sea += smoothstep(0.42, 0.10, length(p - vec2(-0.32, 0.38)));
    sea += smoothstep(0.34, 0.08, length(p - vec2(0.18, 0.42)));
    sea += smoothstep(0.30, 0.06, length(p - vec2(0.42, 0.10)));
    sea += smoothstep(0.45, 0.10, length(p - vec2(-0.48, -0.05)));
    sea += 0.7 * smoothstep(0.28, 0.05, length(p - vec2(-0.12, -0.32)));
    sea += 0.35 * sin(p.x * 17.0 + 3.0 * sin(p.y * 11.0)) * sin(p.y * 15.0 + 2.0 * sin(p.x * 13.0));
    return (0.55 + 0.45 * z) * (1.0 - 0.42 * clamp(sea, 0.0, 1.0));
}

// The modern sky (sor_native::sky, which fills lc and lv): the colour of the
// direction this pixel of the sky's dome lies in.
fn modern_sky(i: VOut) -> vec4<f32> {
    let e = eye_object();
    let d = normalize(i.pq / i.stq.z - e.xyz);
    let wide = length(fwidth(d));
    let y = max(d.y, 0.0);
    let zenith = P.lc[0].xyz;
    let horizon = P.lc[1].xyz;
    let sun = P.lc[2].xyz;
    let radius = P.lc[2].w;
    let sky = P.lc[3].xyz;
    let glow = P.lv[0].xyz;
    let s = P.lv[1].xyz;
    let moon = P.lc[3].w != 0.0;
    let time = P.lv[2].y;
    let cs = dot(d, s);

    // The air: the horizon's colour giving way to the zenith's, and the glow
    // round the sun, wide and low, then close.
    var c = mix(horizon, zenith, (1.0 - exp(-P.lv[2].w * y)) / (1.0 - exp(-P.lv[2].w)));
    let side = cs * 0.5 + 0.5;
    let to = max(cs, 0.0);
    c += glow * (pow(side, 6.0) * exp(-(P.lv[2].w - 0.2) * y) * 0.55 + pow(to, 64.0) * 0.35 + pow(to, 900.0) * 1.2);

    if (P.lv[0].w > 0.0) {
        c += sky_stars(d, wide, time) * (P.lv[0].w * smoothstep(0.02, 0.25, d.y));
    }
    // The disc, from how far off it is across: exact for so small an angle.
    let far = length(cross(d, s));
    var disc = vec4(0.0);
    if (cs > 0.0 && far < radius * 1.2) {
        let soft = max(radius * 0.05, wide * 0.7);
        let on = 1.0 - smoothstep(radius - soft, radius + soft, far);
        if (moon) {
            let across = normalize(cross(vec3(0.0, 1.0, 0.0), s));
            let p = vec2(dot(d, across), dot(d, cross(s, across))) / radius;
            disc = vec4(sun * (P.lv[2].x * sky_moon(p)), on);
            c = mix(c, disc.rgb, on);
        } else {
            c += sun * (P.lv[2].x * on);
        }
    }

    // The clouds, thin high ones first.
    let m = sky_clouds(sky_drift(d, P.lc[0].w, P.lc[1].w), normalize(s.xz));
    let thin = m.a;
    c = c * (1.0 - 0.75 * thin) + (sun * (0.25 + 1.2 * pow(to, 8.0)) + sky * 0.8) * (0.6 * thin);
    // Light breaking through round the sun or moon: thin parts pass it on,
    // thick ones hold it back, and the haze between shines a little itself.
    let through = P.lv[2].z;
    let beams = 1.0 + through * pow(to, 60.0);
    c = c * m.b + sun * (m.r * m.r * 4.0 * beams) + sky * (m.g * m.g * 1.5);
    c += glow * (through * (0.25 + 0.75 * m.b) * (0.10 * pow(to, 40.0) + 0.35 * pow(to, 500.0)));
    if (through > 0.0) {
        c = mix(c, max(c, disc.rgb), disc.a * (1.0 - m.b) * 0.8);
    }

    // What is low lies behind much air.
    let hang = exp(-14.0 * y) * P.lv[1].w;
    let low = horizon + glow * (pow(side, 6.0) * 0.55);
    c = mix(c, low, hang);
    // Bright parts bend towards white instead of being cut off there.
    let over = max(c - 0.55, vec3(0.0));
    c = min(c, vec3(0.55)) + 0.45 * over / (over + 0.45);
    // Half a step of noise: no bands in the smooth parts.
    let n = fract(52.9829189 * fract(dot(floor(i.pos.xy), vec2(0.06711056, 0.00583715)))) - 0.5;
    let shown = pow(max(c, vec3(0.0)), vec3(1.0 / 2.2)) + n / 255.0;
    return vec4(clamp(shown, vec3(0.0), vec3(1.0)), i.color.a / 128.0);
}

// Output convention shared with sor-render: rgb / 255, alpha / 128.
fn shade(i: VOut) -> vec4<f32> {
    if ((P.flags.x & SKY) != 0u) {
        return modern_sky(i);
    }
    var c = vertex_light(i);
    var shows = 1.0;
    if (P.flags.y != 0u) {
        var uv0 = i.stq.xy / i.stq.z;
        let du1 = dpdx(uv0);
        let du2 = dpdy(uv0);
        let ground = (P.flags.x & (HIDE_U | HIDE_V | OVERLAY)) != 0u;
        if (ground) {
            let g = ground_uv(uv0, du1, du2);
            uv0 = g.xy;
            shows = overlay_alpha(c.a, g.z);
        }
        var t: vec4<f32>;
        if (P.jitter.w > 0.0) {
            let r = parallax(i, uv0, du1, du2);
            t = textureSampleGrad(tex, samp, r.xy, du1, du2) * 255.0;
            // Alpha carries the height: the texture is opaque. Crevices
            // darken a little (light reaches less of them).
            t = vec4(t.rgb * mix(0.78, 1.0, r.z), 128.0);
        } else if (P.jitter.w < 0.0) {
            // Relief not searched: the path tracer's light covers this.
            t = vec4(textureSampleGrad(tex, samp, uv0, du1, du2).rgb * 255.0, 128.0);
        } else if (ground) {
            t = textureSampleGrad(tex, samp, uv0, du1, du2) * 255.0;
        } else {
            t = textureSample(tex, samp, uv0) * 255.0;
        }
        if ((P.flags.x & LAND) != 0u) {
            shows = land_share(t.rgb / 255.0, uv0.y - floor(uv0.y - 1e-4));
        }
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
    if (P.fog.w != 0.0 && i.no_fog == 0u) {
        // GS fog: (F * C + (255 - F) * FOGCOL) >> 8.
        // Unrounded (the PS2 dropped the low 8 bits of the sum).
        let f = clamp(i.fog, 0.0, 255.0);
        c = vec4((f * c.rgb + (255.0 - f) * P.fog.rgb) / 255.0, c.a);
    }
    if (P.misc.z >= 0.0 && c.a < P.misc.z) {
        discard;
    }
    // AFAIL = RGB_ONLY's second pass: only the pixels that failed.
    if (P.misc.z <= -2.0 && c.a >= -2.0 - P.misc.z) {
        discard;
    }
    if ((P.flags.x & (OVERLAY | LAND)) != 0u) {
        return vec4(c.rgb / 255.0, shows);
    }
    var a = c.a;
    // Shadow overlap merge (PC option): the vertex light (the level's
    // baked shade) rides in the spare fraction of the alpha, for
    // shadow.wgsl. Receiver tags 0xf8..0xfb get +-0.375 (7 steps; the
    // shadow pass rounds the tag), plain 128 gets +0.125..0.375 (3 steps,
    // never below 128; exactly 128 = no light known). Steps are 1/8: one f16 step at this size. Dithered.
    if ((P.flags.x & 8u) != 0u) {
        let l = clamp(dot(vertex_light(i).rgb, vec3(0.299, 0.587, 0.114)) / 255.0, 0.0, 1.0);
        let n = fract(52.9829189 * fract(dot(i.pos.xy, vec2(0.06711056, 0.00583715)))) - 0.5;
        let tag = round(a);
        if (tag >= 248.0 && tag <= 251.0) {
            a = tag - 0.375 + 0.125 * clamp(floor(l * 7.0 + n + 0.5), 0.0, 6.0);
        } else if (a == 128.0) {
            a = 128.0 + 0.125 * (1.0 + clamp(floor(l * 3.0 + n + 0.5), 0.0, 2.0));
        }
    }
    return vec4(c.rgb / 255.0, a / 128.0);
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

@fragment
fn fs_mv(i: VOut) -> MvOut {
    var o: MvOut;
    o.color = shade(i);
    o.motion = moved(i);
    return o;
}
