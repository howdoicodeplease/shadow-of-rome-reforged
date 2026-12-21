// Particles, blood decals and water (sor_native::fx): triangles already in
// GS screen space (expanded on the CPU from the game's own particle and
// surface data). Same conventions as the model and stage shaders: colour
// targets hold rgb / 255 and alpha / 128, depth is raw Z times the scale.

struct Params {
    // xy: XYOFFSET in pixels; zw: target size in GS pixels.
    offset_size: vec4<f32>,
    // x: depth scale; y: alpha-test reference (-1 off); zw: pixel shift
    // plus jitter.
    misc: vec4<f32>,
    // x: textured, y: tfx, z: tcc, w: S T normalized (else texels).
    flags: vec4<u32>,
    // Texture size in texels.
    tex_size: vec4<f32>,
    // FOGCOL (0..255) and w: fogged.
    fog: vec4<f32>,
    // Ground decals drawn the PC way (sor_native::fx::decal_params): x
    // dz/dq, y lift toward the eye (world units, depth only), z alpha
    // floor (of 128), w 1 = on.
    pull: vec4<f32>,
};

@group(0) @binding(0) var<uniform> P: Params;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct VIn {
    @location(0) xy: vec2<f32>,
    @location(1) zq: vec2<f32>,
    @location(2) st: vec2<f32>,
    @location(3) rgba: vec4<f32>, // unorm8x4: 0..1 of 0..255
    @location(4) fog: f32,
};

struct VOut {
    @builtin(position) pos: vec4<f32>,
    // The GS interpolates colour and S T Q linearly in screen space.
    @location(0) @interpolate(linear) color: vec4<f32>,
    @location(1) @interpolate(linear) stq: vec3<f32>,
    @location(2) @interpolate(linear) fog: f32,
};

@vertex
fn vs(v: VIn) -> VOut {
    var o: VOut;
    let xy = v.xy - P.offset_size.xy + P.misc.zw;
    var z = v.zq.x;
    if (P.pull.y > 0.0 && v.zq.y > 0.0) {
        // The same point moved `lift` toward the eye along its view ray:
        // only its depth changes.
        let w = 1.0 / v.zq.y;
        let q2 = 1.0 / max(w - P.pull.y, w * 0.5);
        z = z + P.pull.x * (q2 - v.zq.y);
    }
    o.pos = vec4(xy.x / P.offset_size.z * 2.0 - 1.0, 1.0 - xy.y / P.offset_size.w * 2.0, clamp(z * P.misc.x, 0.0, 1.0), 1.0);
    o.color = v.rgba * 255.0;
    o.stq = vec3(v.st * v.zq.y, v.zq.y);
    o.fog = v.fog;
    return o;
}

fn shade(i: VOut) -> vec4<f32> {
    var c = i.color;
    if (P.flags.x != 0u) {
        var uv = i.stq.xy / i.stq.z;
        if (P.flags.w == 0u) {
            uv = uv / P.tex_size.xy;
        }
        let t = textureSample(tex, samp, uv) * 255.0;
        let tfx = P.flags.y;
        if (tfx == 0u) { // MODULATE
            let rgb = min(t.rgb * c.rgb / 128.0, vec3(255.0));
            var a = c.a;
            if (P.flags.z != 0u) { a = min(t.a * c.a / 128.0, 255.0); }
            c = vec4(rgb, a);
        } else if (tfx == 1u) { // DECAL
            c = vec4(t.rgb, select(c.a, t.a, P.flags.z != 0u));
        } else { // HIGHLIGHT / HIGHLIGHT2
            let rgb = min(t.rgb * c.rgb / 128.0 + c.a, vec3(255.0));
            var a = c.a;
            if (P.flags.z != 0u) { a = select(t.a + c.a, t.a, tfx == 3u); }
            c = vec4(rgb, a);
        }
    }
    if (P.pull.w > 0.0 && P.flags.x != 0u && P.flags.z != 0u) {
        // The faintest texels of a decal are left out, the rest keep
        // their strength.
        let fl = P.pull.z;
        c.a = select(0.0, (c.a - fl) * 128.0 / max(128.0 - fl, 1.0), c.a > fl);
    }
    if (P.fog.w != 0.0 && i.fog >= 0.0) {
        // GS fog: (F * C + (255 - F) * FOGCOL) >> 8.
        // Unrounded (the PS2 dropped the low 8 bits of the sum).
        let f = clamp(i.fog, 0.0, 255.0);
        c = vec4((f * c.rgb + (255.0 - f) * P.fog.rgb) / 255.0, c.a);
    }
    if (P.misc.y >= 0.0 && c.a < P.misc.y) {
        discard;
    }
    return vec4(c.rgb / 255.0, c.a / 128.0);
}

@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    return shade(i);
}

struct MvOut {
    @location(0) color: vec4<f32>,
    @location(1) motion: vec2<f32>,
};

// Effects report no motion (they belong in the reactive mask).
@fragment
fn fs_mv(i: VOut) -> MvOut {
    var o: MvOut;
    o.color = shade(i);
    o.motion = vec2(0.0);
    return o;
}
