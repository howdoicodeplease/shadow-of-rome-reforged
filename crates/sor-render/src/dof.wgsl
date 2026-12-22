// Depth of field and focus blur (see `depth_fx.rs`): one lens blur for
// both. Every texel has a circle of confusion from its distance; the blur
// is gathered at half size over a disc of that radius, in linear light, so
// bright spots open up into discs instead of smearing. Sharp things keep
// clean edges: they never leak into the blur behind them.
// Runs before the HUD: on the frame buffer after the frame's 3D, or with
// anti-aliasing on the resolved (upscaled) picture, whose depth is still
// the render-size one (`map`).

struct U {
    // Texel (x, y), depth value, 1 -> homogeneous world.
    world_from_pixel: mat4x4<f32>,
    eye: vec4<f32>,
    // xyz: the way the camera looks (unit).
    forward: vec4<f32>,
    // x, y: picture size in texels; z: largest radius in texels; w: taps.
    size: vec4<f32>,
    // Distance blur: start, full, strength.
    dof: vec4<f32>,
    // Near blur: starts at, is full at, strength; w: focus blur strength.
    near: vec4<f32>,
    // Focus blur: starts at, is full at.
    focus_far: vec4<f32>,
    // Picture position (texels) -> depth texel: xy + position * zw.
    map: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: U;
// The picture (fs_pre, fs_apply) or its half-size form (fs_gather).
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var lin: sampler;
@group(0) @binding(3) var depth: texture_2d<f32>;
// fs_apply: the gathered blur, and the half-size picture it came from.
@group(0) @binding(4) var blurred: texture_2d<f32>;
@group(0) @binding(5) var half_src: texture_2d<f32>;
// The `_late` entries: the drawn picture (depth's size) before and after
// what came on top with no depth of its own: flames, smoke, sparks.
@group(0) @binding(6) var before: texture_2d<f32>;
@group(0) @binding(7) var after: texture_2d<f32>;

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

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(clamp(c, vec3<f32>(0.0), vec3<f32>(16.0)), vec3<f32>(2.2));
}

fn to_display(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
}

fn span(v: f32, a: f32, b: f32) -> f32 {
    return clamp((v - a) / max(b - a, 1.0), 0.0, 1.0);
}

// Signed circle of confusion at depth texel `t`, in picture texels:
// negative in front of the focus, positive behind it.
fn coc_texel(t: vec2<i32>) -> f32 {
    let p = clamp(t, vec2<i32>(0), vec2<i32>(textureDimensions(depth)) - 1);
    let d = textureLoad(depth, p, 0).r;
    // Sky and cleared texels: as far as it goes.
    var z = 1.0e6;
    if (d > 0.0) {
        let h = u.world_from_pixel * vec4<f32>(vec2<f32>(p) + 0.5, d, 1.0);
        if (abs(h.w) < 1e-20) {
            return 0.0;
        }
        z = dot(h.xyz / h.w - u.eye.xyz, u.forward.xyz);
        // Drawn with another camera: left sharp.
        if (!(z > 0.0 && z < 1.0e9)) {
            return 0.0;
        }
    }
    // The square root: the blur shows soon after its start, as a lens's
    // does, then levels off.
    let far = max(sqrt(span(z, u.dof.x, u.dof.y)) * u.dof.z, sqrt(span(z, u.focus_far.x, u.focus_far.y)) * u.near.w);
    let near = (1.0 - span(z, u.near.y, u.near.x)) * u.near.z;
    return select(far, -near, near > far) * u.size.z;
}

// The same at picture texel `p`.
fn coc_at(p: vec2<i32>) -> f32 {
    return coc_texel(vec2<i32>(floor(u.map.xy + (vec2<f32>(p) + 0.5) * u.map.zw)));
}

// Smoothed between depth texels where the picture is larger than its
// depth, so edges do not show the depth's steps.
fn coc_smooth(p: vec2<i32>) -> f32 {
    if (u.map.z > 0.99 && u.map.w > 0.99) {
        return coc_at(p);
    }
    let h = u.map.xy + (vec2<f32>(p) + 0.5) * u.map.zw - 0.5;
    let b = floor(h);
    let f = h - b;
    let t = vec2<i32>(b);
    let top = mix(coc_texel(t), coc_texel(t + vec2<i32>(1, 0)), f.x);
    let low = mix(coc_texel(t + vec2<i32>(0, 1)), coc_texel(t + vec2<i32>(1, 1)), f.x);
    return mix(top, low, f.y);
}

// How much of the blur is left at picture texel `p`: none where something
// without depth covers the background the blur is for.
fn uncovered(p: vec2<i32>) -> f32 {
    let t = clamp(vec2<i32>(floor(u.map.xy + (vec2<f32>(p) + 0.5) * u.map.zw)), vec2<i32>(0), vec2<i32>(textureDimensions(before)) - 1);
    // Both held at 1, as the picture given to the upscaler is.
    let one = vec3<f32>(1.0);
    let d = abs(min(textureLoad(after, t, 0).rgb, one) - min(textureLoad(before, t, 0).rgb, one));
    return 1.0 - smoothstep(0.02, 0.12, max(d.r, max(d.g, d.b)));
}

// Half size: the 2x2 texels' colour in linear light, the blurred ones
// counting most; alpha = their circle of confusion in half-size texels.
// 0 beside something sharper than the blurred texels around picture
// position `c`: anti-aliasing mixed its colour into them, and spread by the
// blur that would glow around it.
fn clean(c: vec2<f32>) -> f32 {
    let mid = u.map.xy + c * u.map.zw;
    if (coc_texel(vec2<i32>(floor(mid))) < 0.0) {
        return 1.0;
    }
    let o = u.map.zw + 0.5;
    var least = 1.0e9;
    var most = 0.0;
    for (var k = 0; k < 4; k = k + 1) {
        let side = vec2<f32>(select(-1.0, 1.0, (k & 1) == 1), select(-1.0, 1.0, k > 1));
        let r = max(coc_texel(vec2<i32>(floor(mid + side * o))), 0.0);
        least = min(least, r);
        most = max(most, r);
    }
    return select(smoothstep(0.3, 0.7, least / max(most, 1e-3)), 1.0, most < 0.5);
}

fn pre_texel(p: vec2<i32>, k: i32) -> vec2<i32> {
    return min(p * 2 + vec2<i32>(k & 1, k >> 1u), vec2<i32>(u.size.xy) - 1);
}

@fragment
fn fs_pre(i: VOut) -> @location(0) vec4<f32> {
    return pre(vec2<i32>(i.pos.xy), vec4<f32>(1.0));
}

@fragment
fn fs_pre_late(i: VOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(i.pos.xy);
    let edge = clean(vec2<f32>(p) * 2.0 + 1.0);
    return pre(p, edge * vec4<f32>(uncovered(pre_texel(p, 0)), uncovered(pre_texel(p, 1)), uncovered(pre_texel(p, 2)), uncovered(pre_texel(p, 3))));
}

fn pre(p: vec2<i32>, share: vec4<f32>) -> vec4<f32> {
    var left = share;
    var sum = vec3<f32>(0.0);
    var ws = 0.0;
    var coc = 0.0;
    for (var k = 0; k < 4; k = k + 1) {
        let q = pre_texel(p, k);
        let c = to_linear(textureLoad(src, q, 0).rgb);
        let r = coc_at(q) * left[k];
        // One very bright texel must not flicker as a whole disc.
        let w = (abs(r) + 0.01) / (1.0 + max(c.r, max(c.g, c.b)));
        sum = sum + c * w;
        ws = ws + w;
        if (abs(r) > abs(coc)) {
            coc = r;
        }
    }
    return vec4<f32>(sum / ws, coc * 0.5);
}

// The blur over a disc; alpha = how much a blurred nearer thing covers
// this texel (it smears over what is sharp behind it).
@fragment
fn fs_gather(i: VOut) -> @location(0) vec4<f32> {
    let ip = vec2<i32>(i.pos.xy);
    let c0 = textureLoad(src, ip, 0);
    let dims = vec2<f32>(textureDimensions(src));
    let own = abs(c0.a);
    var r = own;
    // Only something in front can reach a sharp texel.
    if (u.near.z > 0.0) {
        let far_r = u.size.z * 0.5;
        for (var k = 0; k < 6; k = k + 1) {
            let a = f32(k) * 1.0471976 + 0.4;
            let o = vec2<f32>(cos(a), sin(a)) * far_r * select(0.5, 0.95, (k & 1) == 1);
            let s = textureLoad(src, clamp(ip + vec2<i32>(round(o)), vec2<i32>(0), vec2<i32>(dims) - 1), 0).a;
            r = max(r, min(-s, far_r));
        }
    }
    if (r < 0.2) {
        return vec4<f32>(c0.rgb, 0.0);
    }
    let n = i32(u.size.w);
    var sum = c0.rgb;
    var ws = 1.0;
    var front = 0.0;
    for (var k = 0; k < n; k = k + 1) {
        // Golden-angle spiral: even over the disc.
        let q = sqrt((f32(k) + 0.5) / f32(n)) * r;
        let a = f32(k) * 2.3999632;
        let s = textureSampleLevel(src, lin, (i.pos.xy + vec2<f32>(cos(a), sin(a)) * q) / dims, 0.0);
        // A farther tap spreads no wider than this texel's own blur; a
        // nearer one as wide as its own.
        let reach = select(min(s.a, max(own, 0.0)), -s.a, s.a < 0.0);
        let w = clamp(reach - q + 1.0, 0.0, 1.0);
        sum = sum + s.rgb * w;
        ws = ws + w;
        front = front + select(0.0, w, s.a < -0.25);
    }
    return vec4<f32>(sum / ws, clamp(front / f32(n) * 1.5, 0.0, 1.0));
}

@fragment
fn fs_apply(i: VOut) -> @location(0) vec4<f32> {
    return apply(i.pos.xy, 1.0);
}

@fragment
fn fs_apply_late(i: VOut) -> @location(0) vec4<f32> {
    return apply(i.pos.xy, uncovered(vec2<i32>(i.pos.xy)));
}

fn apply(pos: vec2<f32>, share: f32) -> vec4<f32> {
    let p = vec2<i32>(pos);
    let s = textureLoad(src, p, 0);
    let c = coc_smooth(p) * share;
    // The four half-size texels around; those that are blurred themselves
    // count, so a sharp thing's edge leaves no rim in the blur next to it.
    let hd = vec2<i32>(textureDimensions(blurred)) - 1;
    let h = pos * 0.5 - 0.5;
    let b = floor(h);
    let f = h - b;
    var sum = vec3<f32>(0.0);
    var ws = 0.0;
    var front = 0.0;
    for (var k = 0; k < 4; k = k + 1) {
        let o = vec2<i32>(k & 1, k >> 1u);
        let q = clamp(vec2<i32>(b) + o, vec2<i32>(0), hd);
        let g = textureLoad(blurred, q, 0);
        let bw = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
        let w = bw * (max(abs(textureLoad(half_src, q, 0).a), g.a) + 0.001);
        sum = sum + g.rgb * w;
        ws = ws + w;
        front = front + g.a * bw;
    }
    let t = max(smoothstep(0.25, 1.75, abs(c)), front);
    if (t <= 0.0 || ws <= 0.0) {
        return s;
    }
    let o = mix(s.rgb, to_display(sum / ws), t);
    if (any(o != o)) {
        return s;
    }
    return vec4<f32>(o, s.a);
}
