// DLSS Ray Reconstruction as the upscaler (`rt::rr_up`): its guides taken
// from the path tracer when a picture is traced, its colour from the
// finished picture at the display copy, and the picture it gives back shown.
//
// Prepended: pt_match.wgsl.

struct RrUp {
    // Depth match tolerance (relative, absolute); z: 1 = the stand-in
    // starts over, w: its history's weight.
    misc: vec4<f32>,
    // Render size (xy), output size (zw).
    size: vec4<f32>,
    // This picture's jitter (render pixels, xy); motion texels to render
    // pixels, previous minus current (zw).
    move_by: vec4<f32>,
}

@group(0) @binding(0) var<uniform> u: RrUp;

@vertex
fn vs_rr(@builtin(vertex_index) v: u32) -> @builtin(position) vec4<f32> {
    let x = f32((v << 1u) & 2u);
    let y = f32(v & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn to_light(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn to_display(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
}

// What `pt_tonemap` turns into `y` (held just under white).
fn untonemap(y: vec3<f32>) -> vec3<f32> {
    let k = 0.8;
    let s = clamp((y - vec3<f32>(k)) / (1.0 - k), vec3<f32>(0.0), vec3<f32>(0.97));
    return min(y, vec3<f32>(k)) + (1.0 - k) * s / (vec3<f32>(1.0) - s);
}

// ----------------------------------------------------------------- guides

@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var game_depth: texture_depth_2d;
@group(0) @binding(3) var pre_depth: texture_depth_2d;
@group(0) @binding(4) var pt_diffuse: texture_2d<f32>;
@group(0) @binding(5) var pt_specular: texture_2d<f32>;
@group(0) @binding(6) var pt_normal: texture_2d<f32>;

struct Guides {
    // a: 1 where the path tracer's colour shows.
    @location(0) diffuse: vec4<f32>,
    @location(1) specular: vec4<f32>,
    // a: roughness.
    @location(2) normal: vec4<f32>,
    @location(3) depth: vec4<f32>,
}

@fragment
fn fs_guides(@builtin(position) pos: vec4<f32>) -> Guides {
    let p = vec2<i32>(pos.xy);
    let gd = textureLoad(game_depth, p, 0);
    let pdp = textureLoad(pre_depth, p, 0);
    var g: Guides;
    if traced_at(game_depth, pre_depth, p, gd, pdp, u.misc.xy) {
        g.diffuse = vec4<f32>(textureLoad(pt_diffuse, p, 0).rgb, 1.0);
        g.specular = vec4<f32>(textureLoad(pt_specular, p, 0).rgb, 1.0);
        g.normal = textureLoad(pt_normal, p, 0);
        g.depth = vec4<f32>(pdp, 0.0, 0.0, 1.0);
        return g;
    }
    // The game's own picture, free of noise: its colour is its best guide;
    // nothing drawn (sky): NVIDIA's defaults.
    let drawn = gd > 0.0;
    let c = clamp(to_light(textureLoad(picture, p, 0).rgb), vec3<f32>(0.02), vec3<f32>(1.0));
    g.diffuse = vec4<f32>(select(vec3<f32>(0.5), c, drawn), 0.0);
    g.specular = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    g.normal = vec4<f32>(0.0, 0.0, 0.0, select(0.0, 1.0, drawn));
    g.depth = vec4<f32>(gd, 0.0, 0.0, 1.0);
    return g;
}

// ----------------------------------------------------------------- colour

// `picture` finished, and as it was with nothing drawn over the traced
// colour yet.
@group(0) @binding(7) var before: texture_2d<f32>;
@group(0) @binding(8) var guide_diffuse: texture_2d<f32>;

struct Colours {
    @location(0) now: vec4<f32>,
    @location(1) before: vec4<f32>,
}

fn light_in(c: vec3<f32>, traced: bool) -> vec4<f32> {
    let l = to_light(c);
    // Held inside what half floats store.
    return vec4<f32>(min(select(untonemap(l), l, traced), vec3<f32>(6e4)), 1.0);
}

@fragment
fn fs_colour(@builtin(position) pos: vec4<f32>) -> Colours {
    let p = vec2<i32>(pos.xy);
    let traced = textureLoad(guide_diffuse, p, 0).a > 0.5;
    var o: Colours;
    o.now = light_in(textureLoad(picture, p, 0).rgb, traced);
    o.before = light_in(textureLoad(before, p, 0).rgb, traced);
    return o;
}

// ----------------------------------------------------------------- result

@group(0) @binding(9) var result: texture_2d<f32>;
@group(0) @binding(10) var lin: sampler;

@fragment
fn fs_show(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = textureLoad(result, vec2<i32>(pos.xy), 0).rgb;
    return vec4<f32>(to_display(pt_tonemap(max(c, vec3<f32>(0.0)))), 1.0);
}

// The result at the render size, back in the picture it came from: what
// reads that picture later (a pause, a screen copy) finds no noise.
@fragment
fn fs_back(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    if pos.x >= u.size.x || pos.y >= u.size.y {
        discard;
    }
    let c = textureSampleLevel(result, lin, (pos.xy - u.move_by.xy) / u.size.xy, 0.0).rgb;
    return vec4<f32>(to_display(pt_tonemap(max(c, vec3<f32>(0.0)))), 1.0);
}

// --------------------------------------------------------------- stand-in

// Where there is no DLSS (tests, `SOR_RR_FAKE=1`): the colour averaged over
// the pictures and brought up to the output size, told the same things.
@group(0) @binding(11) var motion: texture_2d<f32>;
@group(0) @binding(12) var history: texture_2d<f32>;
@group(0) @binding(13) var out: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn cs_stand_in(@builtin(global_invocation_id) id: vec3<u32>) {
    let o = vec2<f32>(id.xy) + 0.5;
    if any(o >= u.size.zw) {
        return;
    }
    let q = o * u.size.xy / u.size.zw + u.move_by.xy;
    let c = clamp(vec2<i32>(floor(q)), vec2<i32>(0), vec2<i32>(u.size.xy) - 1);
    let now = textureLoad(picture, c, 0).rgb;
    let from_px = q - u.move_by.xy + textureLoad(motion, c, 0).xy * u.move_by.zw;
    let uv = from_px / u.size.xy;
    // A fresh history holds anything, NaN too: read only when it counts.
    var c_out = now;
    if u.misc.z < 0.5 && all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)) {
        let d = q - vec2<f32>(c) - 0.5;
        let was = textureSampleLevel(history, lin, uv, 0.0).rgb;
        c_out = mix(was, now, u.misc.w * exp(-2.0 * dot(d, d)));
    }
    textureStore(out, vec2<i32>(id.xy), vec4<f32>(c_out, 1.0));
}
