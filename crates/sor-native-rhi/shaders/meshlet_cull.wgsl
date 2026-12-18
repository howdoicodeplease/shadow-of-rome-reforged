// Meshlet culling for level geometry (sor_native::items::meshlets): one
// invocation per cluster of a stage draw's triangle range writes that
// cluster's indirect draw (VkDrawIndirectCommand), with no vertices when
// the cluster's bounding sphere is wholly off the picture or behind the
// eye. The draws keep the clusters' order, so what is drawn is the same.

struct Cull {
    // Object -> GS screen (homogeneous), the stage draw's Ws.
    ws: mat4x4<f32>,
    // The picture in GS pixels: x0, y0, x1, y1 (with a margin).
    rect: vec4<f32>,
    // x: first triangle, y: triangle count, z: vertex invocations per
    // triangle, w: first command of this draw in `cmds`.
    range: vec4<u32>,
};

@group(0) @binding(0) var<uniform> C: Cull;
// Per cluster of 64 triangle slots: centre xyz, radius (object space;
// radius < 0: nothing to draw).
@group(0) @binding(1) var<storage, read> spheres: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> cmds: array<u32>;

fn row(k: u32) -> vec4<f32> {
    return vec4(C.ws[0][k], C.ws[1][k], C.ws[2][k], C.ws[3][k]);
}

// The sphere is wholly on the outside of plane p (inside: dot >= 0).
fn outside(p: vec4<f32>, s: vec4<f32>) -> bool {
    return dot(p.xyz, s.xyz) + p.w < -s.w * length(p.xyz);
}

@compute @workgroup_size(64)
fn cull(@builtin(global_invocation_id) id: vec3<u32>) {
    let first = C.range.x;
    let end = first + C.range.y;
    let c0 = first / 64u;
    let n = (end + 63u) / 64u - c0;
    if (id.x >= n) {
        return;
    }
    let ci = c0 + id.x;
    let lo = max(ci * 64u, first);
    let hi = min(ci * 64u + 64u, end);
    let s = spheres[ci];
    let rx = row(0u);
    let ry = row(1u);
    let rw = row(3u);
    // An empty rect (x0 > x1, tests: SOR_MESHLET_CULL_ALL) drops everything.
    var vis = s.w >= 0.0 && C.rect.x <= C.rect.z;
    if (vis) {
        vis = !(outside(rw, s)
            || outside(rx - C.rect.x * rw, s)
            || outside(C.rect.z * rw - rx, s)
            || outside(ry - C.rect.y * rw, s)
            || outside(C.rect.w * rw - ry, s));
    }
    let o = (C.range.w + id.x) * 4u;
    cmds[o] = select(0u, (hi - lo) * C.range.z, vis);
    cmds[o + 1u] = 1u;
    cmds[o + 2u] = lo * C.range.z;
    cmds[o + 3u] = 0u;
}
