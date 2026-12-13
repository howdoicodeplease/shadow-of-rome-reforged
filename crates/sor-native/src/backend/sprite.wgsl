// Screen-space sprites (HUD, text, fades, letterbox, movie frames): one
// instance per sprite, six vertices per instance. Same output convention as
// the model shader and sor-render (rgb / 255, alpha / 128).

struct Params {
    // xy: target size in GS pixels; z: depth scale; w: alpha-test ref (-1 off).
    size: vec4<f32>,
    // x: textured, y: tfx, z: tcc; tex size in texels in tex_size.
    flags: vec4<u32>,
    tex_size: vec4<f32>,
};

@group(0) @binding(0) var<uniform> P: Params;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct SIn {
    @location(0) rect: vec4<f32>,
    @location(1) uv: vec4<f32>,
    @location(2) rgba: vec4<f32>, // unorm8x4: 0..1 of 0..255
    @location(3) z: u32,
};

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) color: vec4<f32>,
    @location(1) @interpolate(linear) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32, s: SIn) -> VOut {
    let corner = array(vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0))[vi];
    let p = mix(s.rect.xy, s.rect.zw, corner);
    var o: VOut;
    o.pos = vec4(p.x / P.size.x * 2.0 - 1.0, 1.0 - p.y / P.size.y * 2.0, clamp(f32(s.z) * P.size.z, 0.0, 1.0), 1.0);
    o.color = s.rgba * 255.0;
    o.uv = mix(s.uv.xy, s.uv.zw, corner);
    return o;
}

fn shade(i: VOut) -> vec4<f32> {
    var c = i.color;
    if (P.flags.x != 0u) {
        let t = textureSample(tex, samp, i.uv / P.tex_size.xy) * 255.0;
        if (P.flags.y == 0u) {
            c = vec4(min(t.rgb * c.rgb / 128.0, vec3(255.0)), select(c.a, min(t.a * c.a / 128.0, 255.0), P.flags.z != 0u));
        } else {
            c = vec4(t.rgb, select(c.a, t.a, P.flags.z != 0u));
        }
    }
    if (P.size.w >= 0.0 && c.a < P.size.w) {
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

// Sprites drawn into a scene target (effects) do not move with the camera
// in a way the backend knows; they report no motion and should be in the
// reactive mask.
@fragment
fn fs_mv(i: VOut) -> MvOut {
    var o: MvOut;
    o.color = shade(i);
    o.motion = vec2(0.0);
    return o;
}
