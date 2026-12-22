// Drifting mist (see `depth_fx.rs`): banks of it hanging in the world,
// marched along each view ray at a quarter of the picture's size, then
// laid over the picture following its depth edges. Things stand in it: it
// is thin near the camera and thickens with distance.

struct U {
    world_from_pixel: mat4x4<f32>,
    // xyz: the eye; w: which way is up along world y (+1 or -1).
    eye: vec4<f32>,
    // x, y: picture size in texels; z: seconds; w: ground height along up.
    size: vec4<f32>,
    // rgb: colour of the thin parts (linear); w: extinction per unit.
    thin: vec4<f32>,
    // rgb: colour of the thick parts (linear); w: how far it is marched.
    thick: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var lin: sampler;
@group(0) @binding(3) var depth: texture_2d<f32>;
// fs_apply: the marched mist (rgb light, a = what shines through).
@group(0) @binding(4) var mist: texture_2d<f32>;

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

fn world_at(p: vec2<f32>, d: f32) -> vec3<f32> {
    let h = u.world_from_pixel * vec4<f32>(p, d, 1.0);
    return h.xyz / select(h.w, 1e-20, abs(h.w) < 1e-20);
}

// Distance to what the picture shows at full-size texel `p`; -1 = drawn
// with another camera (no mist there).
fn dist_at(p: vec2<i32>) -> f32 {
    let d = textureLoad(depth, clamp(p, vec2<i32>(0), vec2<i32>(u.size.xy) - 1), 0).r;
    if (d <= 0.0) {
        return u.thick.w;
    }
    let t = length(world_at(vec2<f32>(p) + 0.5, d) - u.eye.xyz);
    if (!(t < 1.0e9)) {
        return -1.0;
    }
    return min(t, u.thick.w);
}

fn hash(q: vec3<i32>) -> f32 {
    var v = u32(q.x) * 1664525u + u32(q.y) * 1013904223u + u32(q.z) * 2654435761u;
    v ^= v >> 16u;
    v *= 0x7feb352du;
    v ^= v >> 15u;
    return f32(v & 0xffffu) / 65535.0;
}

fn noise(p: vec3<f32>) -> f32 {
    let b = floor(p);
    let i = vec3<i32>(b);
    let t = p - b;
    let f = t * t * (3.0 - 2.0 * t);
    let e = vec2<i32>(0, 1);
    return mix(
        mix(mix(hash(i), hash(i + e.yxx), f.x), mix(hash(i + e.xyx), hash(i + e.yyx), f.x), f.y),
        mix(mix(hash(i + e.xxy), hash(i + e.yxy), f.x), mix(hash(i + e.xyy), hash(i + e.yyy), f.x), f.y),
        f.z,
    );
}

// How thick the mist is at a world point, about 0..2 with a mean near 1.
fn banks(w: vec3<f32>, t: f32) -> f32 {
    let p = w / vec3<f32>(1500.0, 700.0, 1500.0);
    let a = noise(p + vec3<f32>(t * 0.05, 0.0, t * 0.03));
    let b = noise(p * 2.3 + vec3<f32>(-t * 0.04, t * 0.02, t * 0.07) + 17.0);
    let c = noise(p * 5.1 + vec3<f32>(t * 0.1, -t * 0.03, 0.0) + 31.0);
    let n = a * 0.55 + b * 0.3 + c * 0.15;
    return smoothstep(0.3, 0.75, n) * 2.2;
}

@fragment
fn fs_march(i: VOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(i.pos.xy * 4.0);
    let far = dist_at(p);
    if (far <= 0.0) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let q = world_at(vec2<f32>(p) + 0.5, 0.5);
    let dir = normalize(q - u.eye.xyz);
    let n = 12;
    // A fixed dither pattern: no banding, and nothing that flickers.
    let j = fract(52.9829189 * fract(dot(i.pos.xy, vec2<f32>(0.06711056, 0.00583715))));
    var through = 1.0;
    var light = vec3<f32>(0.0);
    var last = 0.0;
    for (var k = 0; k < n; k = k + 1) {
        // Steps grow with distance.
        let e = (f32(k) + 1.0) / f32(n);
        let next = far * e * e;
        let at = mix(last, next, 0.25 + 0.5 * j);
        let w = u.eye.xyz + dir * at;
        let b = banks(w, u.size.z);
        // Lies low: thins out above the ground.
        let h = max(w.y * u.eye.w - u.size.w, 0.0);
        let dens = u.thin.w * b * (0.25 + 0.75 * exp(-h / 1200.0));
        let tr = exp(-dens * (next - last));
        light = light + mix(u.thin.rgb, u.thick.rgb, clamp(b * 0.35, 0.0, 1.0)) * through * (1.0 - tr);
        through = through * tr;
        last = next;
    }
    return vec4<f32>(light, through);
}

@fragment
fn fs_mist(i: VOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(i.pos.xy);
    let s = textureLoad(src, p, 0);
    let d = dist_at(p);
    if (d <= 0.0) {
        return s;
    }
    let hd = vec2<i32>(textureDimensions(mist)) - 1;
    let h = i.pos.xy * 0.25 - 0.5;
    let b = floor(h);
    let f = h - b;
    var sum = vec4<f32>(0.0);
    var ws = 0.0;
    for (var k = 0; k < 4; k = k + 1) {
        let o = vec2<i32>(k & 1, k >> 1u);
        let q = clamp(vec2<i32>(b) + o, vec2<i32>(0), hd);
        let bw = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
        // Mist marched to about this depth only.
        let dq = dist_at(q * 4 + 2);
        let w = (bw + 0.001) / (0.02 + abs(dq - d) / max(d, 1.0));
        sum = sum + textureLoad(mist, q, 0) * w;
        ws = ws + w;
    }
    let m = sum / ws;
    let c = pow(max(s.rgb, vec3<f32>(0.0)), vec3<f32>(2.2)) * m.a + m.rgb;
    if (any(c != c)) {
        return s;
    }
    return vec4<f32>(pow(c, vec3<f32>(1.0 / 2.2)), s.a);
}
