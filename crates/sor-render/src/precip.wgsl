// Falling rain and snow (see `precip.rs`): drawn over the frame's 3D after
// the ground effects, outdoors only, hidden behind anything nearer than
// each drop.
//
// Drops live on cylinders around the eye (a few layers, nearest first).
// On each layer a drop's place is fixed by the world direction around the
// up axis and by the world height, so turning the camera or looking up and
// down moves them as world things; they fall (and drift) with time. Each
// layer's cells are as wide as the layer is far, so every layer shows drops
// of about the same size on screen.

struct U {
    world_from_pixel: mat4x4<f32>,
    // xyz: the eye; w: which way is up along world y (+1 or -1).
    eye: vec4<f32>,
    // xy: 3D area size in texels; z: seconds; w: kind (1 rain, 2 snow).
    size: vec4<f32>,
    // x: strength 0..1, y: nearest layer distance, z: layer spacing ratio,
    // w: layers.
    shape: vec4<f32>,
    // xy: wind (units per second along world x, z), z: fall speed, w:
    // indoors too (1, tests).
    wind: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: U;
// The frame buffer (a copy of it).
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var lin: sampler;
// Binding 3, the depth (larger is nearer, 0 = cleared): from the prefix,
// depth_copy.wgsl or depth_direct.wgsl (`depth_raw`).
// The ground pass's sky texels: 0 = mean sky colour, 2 = outdoor memory.
@group(0) @binding(4) var sky: texture_2d<f32>;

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
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn to_display(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
}

fn world_at(p: vec2<f32>, d: f32) -> vec4<f32> {
    let h = u.world_from_pixel * vec4<f32>(p, d, 1.0);
    if (abs(h.w) < 1e-20) {
        return vec4<f32>(0.0, 0.0, 0.0, -1.0);
    }
    return vec4<f32>(h.xyz / h.w, 1.0);
}

fn depth_load(p: vec2<i32>) -> f32 {
    return depth_raw(p);
}

fn hash2(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn hash22(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(hash2(p), hash2(p + vec2<f32>(17.31, 5.77)));
}

const PI: f32 = 3.14159265;

@fragment
fn fs_apply(i: VOut) -> @location(0) vec4<f32> {
    let ip = vec2<i32>(i.pos.xy);
    let s = textureLoad(src, ip, 0);
    let outdoor = select(textureLoad(sky, vec2<i32>(2, 0), 0).r, 1.0, u.wind.w > 0.5);
    let strength = u.shape.x * clamp(outdoor * 1.4 - 0.2, 0.0, 1.0);
    if (strength <= 0.001) {
        return s;
    }
    let p = i.pos.xy;
    // The view ray (a point far along it, minus the eye).
    let far = world_at(p, 1e-4);
    if (far.w <= 0.0) {
        return s;
    }
    let dir = normalize(far.xyz - u.eye.xyz);
    let up = u.eye.w;
    // Horizontal part of the ray (world x, z): the cylinders' radius grows
    // along it.
    let hz = length(dir.xz);
    if (hz < 0.12) {
        return s;
    }
    // What the pixel shows: its distance (sky = very far).
    let d = depth_load(ip);
    var scene = 1e9;
    if (d > 0.0) {
        let w = world_at(p, d);
        if (w.w > 0.0) {
            scene = length(w.xyz - u.eye.xyz);
        }
    }
    let snow = u.size.w > 1.5;
    let t = u.size.z;
    let azimuth = atan2(dir.z, dir.x);
    // Light of the drops: the sky's colour, brighter for snow.
    let skyc = textureLoad(sky, vec2<i32>(0, 0), 0);
    var light = vec3<f32>(0.75, 0.78, 0.82);
    if (skyc.a > 1e-3) {
        light = mix(light, clamp(skyc.rgb * 1.6, vec3<f32>(0.25), vec3<f32>(1.2)), 0.5);
    }
    var col = to_linear(s.rgb);
    var r = u.shape.y;
    let layers = i32(u.shape.w);
    for (var k = 0; k < layers; k = k + 1) {
        let fk = f32(k);
        // Along the ray to this cylinder.
        let along = r / hz;
        if (along > scene) {
            break;
        }
        let pt = u.eye.xyz + dir * along;
        // Cell size on this layer (about the same on screen everywhere).
        let cell = r * select(0.06, 0.1, snow);
        // Layer coordinates: around the eye (arc length) and world height,
        // moved by the fall and the wind.
        let fall = u.wind.z * select(1.0, 0.18 + 0.05 * fk, snow);
        let wind_turn = (u.wind.x * dir.z - u.wind.y * dir.x) / max(r, 1.0);
        var c = vec2<f32>((azimuth + wind_turn * t) * r, pt.y * up + fall * t);
        if (snow) {
            // Flakes sway.
            c.x = c.x + sin(t * 1.3 + fk * 2.1 + c.y / (cell * 3.0)) * cell * 0.25;
        }
        let g = c / cell;
        let id = floor(g) + vec2<f32>(fk * 31.0, fk * 7.0);
        let f = fract(g);
        let h = hash22(id);
        // Not every cell has a drop; fewer when weak.
        if (hash2(id + vec2<f32>(3.1, 9.7)) < 0.55 + 0.4 * strength) {
            var a = 0.0;
            if (snow) {
                let q = (f - (0.2 + 0.6 * h)) * vec2<f32>(1.0, 1.0);
                let rr = 0.07 + 0.05 * hash2(id + 1.7);
                a = 1.0 - smoothstep(rr * 0.5, rr, length(q));
                a = a * 0.75;
            } else {
                // A streak: thin across, long along the fall.
                let q = f - (0.15 + 0.7 * h);
                let across = abs(q.x) / 0.022;
                let len = 0.35 + 0.25 * hash2(id + 4.2);
                let along_s = q.y / len;
                a = (1.0 - smoothstep(0.4, 1.0, across)) * (1.0 - smoothstep(0.35, 0.5, abs(along_s)));
                a = a * 0.26;
            }
            // Fade the nearest layer in (no drops in the eye) and the
            // farthest out.
            let fade = smoothstep(0.0, 1.0, fk + 0.6) * (1.0 - fk / f32(layers + 1));
            a = a * fade * strength;
            col = mix(col, light, clamp(a, 0.0, 1.0));
        }
        r = r * u.shape.z;
    }
    // Rain: a little haze of falling water in the distance.
    if (!snow && scene > 1500.0) {
        let haze = strength * 0.12 * smoothstep(1500.0, 9000.0, min(scene, 9000.0));
        col = mix(col, light * 0.8, haze);
    }
    if (snow) {
        let haze = strength * 0.18 * smoothstep(800.0, 7000.0, min(scene, 7000.0));
        col = mix(col, light, haze);
    }
    return vec4<f32>(to_display(col), s.a);
}
