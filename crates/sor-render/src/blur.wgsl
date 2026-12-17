// Motion blur (see `photo.rs`): each texel smeared along how far it moved
// on screen since the last game frame, scaled by the shutter. Still parts
// of the world move by the camera alone (depth reprojected with last
// frame's camera); characters move by their own skeleton's screen motion
// (a box per character, with a depth range, from `photo_note_models`).
// Runs on the frame buffer after the frame's 3D, before the HUD.

struct Obj {
    // Screen box in texels: x0, y0, x1, y1.
    rect: vec4<f32>,
    // xy: screen motion in texels; z, w: distance range from the eye.
    vel: vec4<f32>,
};

struct U {
    // Texel (x, y), depth value, 1 -> homogeneous world, this frame.
    world_from_pixel: mat4x4<f32>,
    // World -> texel and depth, last frame's camera.
    prev_pixel_from_world: mat4x4<f32>,
    // xyz: the eye.
    eye: vec4<f32>,
    // x, y: buffer size; z: shutter (share of a frame); w: longest smear
    // in texels.
    size: vec4<f32>,
    // x: characters in `objs`.
    misc: vec4<f32>,
    objs: array<Obj, 16>,
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var lin: sampler;
@group(0) @binding(3) var depth: texture_2d<f32>;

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

@fragment
fn fs_blur(i: VOut) -> @location(0) vec4<f32> {
    let p = i.pos.xy;
    let s = textureLoad(src, vec2<i32>(p), 0);
    let dd = vec2<i32>(textureDimensions(depth));
    let d = textureLoad(depth, clamp(vec2<i32>(p), vec2<i32>(0), dd - 1), 0).r;
    // Sky and cleared texels: a far point, so the camera's turn shows.
    let dz = select(1e-6, d, d > 0.0);
    let h = u.world_from_pixel * vec4<f32>(p, dz, 1.0);
    var v = vec2<f32>(0.0);
    if (abs(h.w) > 1e-20) {
        let w = h.xyz / h.w;
        let q = u.prev_pixel_from_world * vec4<f32>(w, 1.0);
        if (q.w > 1e-6) {
            v = p - q.xy / q.w;
        }
        let t = length(w - u.eye.xyz);
        let n = i32(u.misc.x);
        for (var k = 0; k < 16; k = k + 1) {
            if (k >= n) {
                break;
            }
            let o = u.objs[k];
            if (d > 0.0 && p.x >= o.rect.x && p.y >= o.rect.y && p.x <= o.rect.z && p.y <= o.rect.w && t >= o.vel.z && t <= o.vel.w) {
                v = o.vel.xy;
            }
        }
    }
    v = v * u.size.z;
    let len = length(v);
    if (len < 0.5) {
        return s;
    }
    if (len > u.size.w) {
        v = v * (u.size.w / len);
    }
    // 12 taps centred on the texel, nearer texels kept from smearing over
    // this one only by their own blur (cheap, no tile max).
    var acc = vec3<f32>(0.0);
    let inv = 1.0 / vec2<f32>(textureDimensions(src));
    for (var k = 0; k < 12; k = k + 1) {
        let f = f32(k) / 11.0 - 0.5;
        acc = acc + textureSampleLevel(src, lin, (p + v * f) * inv, 0.0).rgb;
    }
    return vec4<f32>(acc / 12.0, s.a);
}
