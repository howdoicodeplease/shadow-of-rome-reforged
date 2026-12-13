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
    // x: alpha (0..255 raw), y: depth scale, z: alpha-test reference (-1 = off).
    misc: vec4<f32>,
    // x: program (0 base, 1 no reject, 2 back-face, 3 unlit, 4 world),
    // y: textured, z: tfx, w: tcc.
    flags: vec4<u32>,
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
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(linear) color: vec4<f32>,
    @location(1) @interpolate(linear) stq: vec3<f32>,
};

fn joint(addr: u32) -> mat4x4<f32> {
    let i = addr / 4u;
    if (i >= arrayLength(&joints)) {
        return mat4x4<f32>(vec4(1.0, 0.0, 0.0, 0.0), vec4(0.0, 1.0, 0.0, 0.0), vec4(0.0, 0.0, 1.0, 0.0), vec4(0.0, 0.0, 0.0, 1.0));
    }
    return joints[i];
}

fn skin(v: Vertex) -> mat4x4<f32> {
    if (P.flags.x == 4u) {
        return mat4x4<f32>(vec4(1.0, 0.0, 0.0, 0.0), vec4(0.0, 1.0, 0.0, 0.0), vec4(0.0, 0.0, 1.0, 0.0), vec4(0.0, 0.0, 0.0, 1.0));
    }
    let ma = joint(v.mat_a);
    if (v.mat_b == 0u) {
        return ma;
    }
    let mb = joint(v.mat_b);
    let k = bitcast<f32>(0x3b842108u);
    let wa = f32((v.h & 31u) << 3u) * k;
    let wb = f32(((v.h >> 5u) & 31u) << 3u) * k;
    return mat4x4<f32>(ma[0] * wa + mb[0] * wb, ma[1] * wa + mb[1] * wb, ma[2] * wa + mb[2] * wb, ma[3] * wa + mb[3] * wb);
}

fn outside(k: vec4<f32>) -> bool {
    return any(abs(k.xyz) > vec3(abs(k.w)));
}

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> VOut {
    let tri = vi / 3u;
    let corner = vi % 3u;
    var o: VOut;
    var rejected = false;
    let reject = P.flags.x == 0u || P.flags.x >= 2u;
    for (var c = 0u; c < 3u; c++) {
        let v = verts[tris[tri * 3u + c]];
        let m = skin(v);
        let pw = vec4((m * vec4(v.pos, 1.0)).xyz, 1.0);
        if (reject && outside(P.wc * pw)) {
            rejected = true;
        }
        if (c != corner) {
            continue;
        }
        let nw = (m * vec4(v.normal, 0.0)).xyz;
        var rgb: vec3<f32>;
        if (P.flags.x == 3u) {
            rgb = P.lc[3].xyz;
        } else {
            let d = max(P.lv * vec4(nw, 1.0), vec4(0.0));
            rgb = (P.lc[3] * d.w + P.lc[0] * d.x + P.lc[1] * d.y + P.lc[2] * d.z).xyz;
        }
        rgb = trunc(clamp(rgb, vec3(0.0), vec3(255.0)));
        let s = P.ws * pw;
        let q = 1.0 / s.w;
        let xy = trunc(s.xy * q * 16.0) / 16.0 - P.offset_size.xy;
        let z = floor(trunc(s.z * q * 16.0) / 16.0);
        let uv = vec2(f32(v.uv & 0xffffu), f32(v.uv >> 16u)) / 4096.0;
        o.pos = vec4(xy.x / P.offset_size.z * 2.0 - 1.0, 1.0 - xy.y / P.offset_size.w * 2.0, clamp(z * P.misc.y, 0.0, 1.0), 1.0);
        o.color = vec4(rgb, P.misc.x);
        o.stq = vec3(uv * q, q);
    }
    if (rejected) {
        o.pos = vec4(-2.0, -2.0, 0.0, 1.0);
    }
    return o;
}

// Output convention shared with sor-render: rgb / 255, alpha / 128.
@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    var c = i.color; // 0..255, alpha 0..128 = 0..1
    if (P.flags.y != 0u) {
        let t = textureSample(tex, samp, i.stq.xy / i.stq.z) * 255.0;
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
    return vec4(c.rgb / 255.0, c.a / 128.0);
}
