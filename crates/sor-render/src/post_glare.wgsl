// Native light glare (SCREFC 13) and lens flare (14): see post_glare.rs.

struct O {
    // occlusion box in GS pixels: u1, v1, u2, v2
    box_: vec4<f32>,
    // x: light depth (z / 2^bits), y: what a visible sample counts (TA1),
    // z, w: texture pixels per GS pixel
    k: vec4<f32>,
    // the cover CLUT (RGBA bytes by visibility index), 4 entries per vector
    tab: array<vec4<u32>, 64>,
};

@group(0) @binding(0) var<uniform> o: O;
@group(0) @binding(1) var depth: texture_depth_2d;

// The CLUT entry (RGBA bytes) for index i.
fn cover_table(i: u32) -> vec4<f32> {
    let v = o.tab[i >> 2u];
    let k = i & 3u;
    let c = select(select(select(v.w, v.z, k == 2u), v.y, k == 1u), v.x, k == 0u);
    return vec4<f32>(f32(c & 0xffu), f32((c >> 8u) & 0xffu), f32((c >> 16u) & 0xffu), f32(c >> 24u));
}

// The occlusion test, into a 1x1 target: the GS draws a sprite at the
// light's depth over the box (ZTST GEQUAL) into a cleared 16-bit buffer,
// point-samples the box down to 16x16, halves that four times and reads
// the one texel left through the cover CLUT. So: the share of 16x16 box
// samples where the light is in front, times TA1, as the CLUT index.
@fragment
fn fs_cover(i: FsOut) -> @location(0) vec4<f32> {
    let dims = vec2<i32>(textureDimensions(depth));
    var seen = 0.0;
    for (var y = 0; y < 16; y++) {
        for (var x = 0; x < 16; x++) {
            let f = vec2<f32>(f32(x), f32(y)) / 16.0;
            let uv = mix(o.box_.xy, o.box_.zw, f);
            let t = clamp(floor(uv), vec2<f32>(0.0), vec2<f32>(511.0, 223.0));
            let p = clamp(vec2<i32>(floor((t + 0.5) * o.k.zw)), vec2<i32>(0), dims - 1);
            if (o.k.x >= textureLoad(depth, p, 0)) {
                seen += 1.0;
            }
        }
    }
    let idx = u32(clamp(round(seen / 256.0 * o.k.y), 0.0, 255.0));
    return cover_table(idx);
}

// The shapes: a module of their own (both halves use bindings 0 and 1).
// ---- shape

struct VIn {
    // GS pixels, already moved by the GS path's half-pixel offset
    @location(0) pos: vec2<f32>,
    // GS units
    @location(1) color: vec4<f32>,
};

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
};

struct S {
    // x, y: frame size in GS pixels
    size: vec4<f32>,
};

@group(0) @binding(0) var<uniform> s: S;
@group(0) @binding(1) var cover: texture_2d<f32>;

@vertex
fn vs_shape(v: VIn) -> VOut {
    var out: VOut;
    out.pos = vec4<f32>(v.pos.x / s.size.x * 2.0 - 1.0, 1.0 - v.pos.y / s.size.y * 2.0, 0.0, 1.0);
    out.color = v.color;
    return out;
}

// Gouraud colour modulated by the cover texel (TFX MODULATE, TCC): each
// channel times the texel's / 128. Blending (by the effect's ALPHA) is fixed-function;
// the frame keeps rgb / 255 and alpha / 128.
@fragment
fn fs_shape(i: VOut) -> @location(0) vec4<f32> {
    let t = textureLoad(cover, vec2<i32>(0, 0), 0);
    let c = floor(floor(i.color) * t / 128.0);
    return vec4<f32>(c.rgb / 255.0, c.a / 128.0);
}
