//! Native water 18, procedural mist 19, cross fade 20 and thermography 23
//! (see `native_post`).
//!
//! What the game draws for each (`sor-sim` `gen/c_screfc.rs`), and how it
//! is drawn here:
//!
//! - Procedural mist (`screfc_procedural_mist` 0x2c7060, update 0x2c6910)
//!   uploads a 64x32 grey noise texture and sums `octaves` copies of it,
//!   each stretched over a (128 << detail) square work buffer at its own
//!   frequency and scrolled by the camera's motion and the wind (octave 1
//!   written, octave `i` added at weight `128 >> i`, bilinear, wrapping).
//!   The sum's green, shuffled into an 8-bit texture, indexes a colour and
//!   alpha table (`make_clut`), and that coloured buffer is stretched over
//!   the screen twice, each layer zooming in a little more every frame and
//!   fading in and out (`sin(pi * offset)`), blended by its alpha (type 0)
//!   or added (type 1). Here one pass sums the octaves into a work texture
//!   and one draws both layers over the frame.
//!
//! - Water (`screfc_water` 0x2cef40) ripples what is seen through a water
//!   surface: the water plane, clipped to the view, marks its pixels in front of
//!   the scene with the water's object id (frame alpha); the frame is
//!   copied (halved when `reduction` is set) and tinted by `blend`; then a
//!   rippling mesh draws the copy back over the frame, modulated and
//!   blended by `color`, only on pixels whose object id the effect lists
//!   (`make_clut` 0x2b9470 of `object_id`: the game tests it as a Z32
//!   depth). Here the plane is drawn into the frame's alpha, the tinted
//!   copy made, and the mesh from the module drawn through the id table.
//!   The Original (GS path) renderer draws the ripple over the whole
//!   screen instead: it keeps the id table, written as a colour target in
//!   Z32 format at page 120, apart from the depth buffer the mesh then
//!   tests against page 120 (empty, so every pixel passes). On the PS2
//!   only the listed ids pass; that is what is drawn here.
//!
//! - Cross fade (`screfc_cross_fade` 0x2be0e0, update 0x2bded0) blends a
//!   picture of the moment it started over the new frames, less each
//!   frame. On its first frame (attr 0x4000) the game captures the frame
//!   at half size (`screen_capture` 0x2bbf60: a bilinear 512x224 to
//!   256x112, its channels kept in the alpha of three work buffers) and
//!   draws nothing; after that it rebuilds the picture and stretches it
//!   back over the frame (bilinear) blended by `rate * alpha`. Here the
//!   half-size capture is kept in a texture of its own.
//!
//! - Thermography (`screfc_thermography` 0x2daeb0) stops after its first
//!   pass unless the debug word 0x4b1d9c is set, which the game never
//!   does; that pass only writes a work buffer. So it draws nothing (see
//!   `sor-machine` `native/post_misc.rs`).
//!
//! The tables, the noise texture and this frame's coordinates come from
//! the game side (`sor-machine` `native/post_misc.rs`, `PostDraw::extra`).

use gpu::util::DeviceExt;

use crate::native_post::{PostCtx, FULLSCREEN_VS};
use crate::TARGET_FORMAT;

/// The effects drawn here, a bit per `SCREFC_ID_*`.
pub(crate) const IDS: u32 = 1 << 18 | 1 << 19 | 1 << 20 | 1 << 23;

/// Draws the effect; false when it can't.
pub(crate) fn draw(c: &mut PostCtx) -> bool {
    match c.draw.id() {
        18 => water(c),
        19 => mist(c),
        20 => cross_fade(c),
        // Thermography: with the game's debug stage word at 0 (it always
        // is: nothing writes it) the module only fills a work buffer no
        // later pass reads, so nothing is drawn. Other stages are not
        // drawn natively.
        23 => c.draw.extra.first() == Some(&0),
        _ => false,
    }
}

/// `classSCREFC::mEnv` (`za_level`, then scissor t, b, r, l).
const MENV: u32 = 0x78b4;

/// The effects' scissor (`SCREFC_ENV`) in GS pixels: left, top, right,
/// bottom (exclusive).
fn scissor(c: &PostCtx) -> [u32; 4] {
    let e = &c.draw.env;
    let (t, b, r, l) = (
        e.screfc_u32(MENV + 0xc),
        e.screfc_u32(MENV + 0x10),
        e.screfc_u32(MENV + 0x14),
        e.screfc_u32(MENV + 0x18),
    );
    if r <= l || b <= t {
        return [0, 0, c.gs[0], c.gs[1]];
    }
    [l.min(c.gs[0]), t.min(c.gs[1]), r.min(c.gs[0]), b.min(c.gs[1])]
}

/// A GS-pixel rectangle in target pixels.
fn to_px(c: &PostCtx, r: [u32; 4]) -> [u32; 4] {
    let sx = |v: u32| (v as u64 * c.px[0] as u64 / c.gs[0].max(1) as u64) as u32;
    let sy = |v: u32| (v as u64 * c.px[1] as u64 / c.gs[1].max(1) as u64) as u32;
    [sx(r[0]), sy(r[1]), sx(r[2]).min(c.px[0]), sy(r[3]).min(c.px[1])]
}

fn uniform(c: &PostCtx, label: &str, bytes: &[u8]) -> gpu::Buffer {
    c.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytes,
        usage: gpu::BufferUsages::UNIFORM,
    })
}

/// One full-screen pass into `view` inside `rect` (target pixels),
/// loading what is there.
fn pass(c: &mut PostCtx, label: &str, view: &gpu::TextureView, pipeline: &gpu::RenderPipeline, bind: &gpu::BindGroup, rect: [u32; 4]) {
    if rect[2] <= rect[0] || rect[3] <= rect[1] {
        return;
    }
    let mut pass = c.enc.begin_render_pass(&gpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(gpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_scissor_rect(rect[0], rect[1], rect[2] - rect[0], rect[3] - rect[1]);
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind, &[]);
    pass.draw(0..3, 0..1);
}

fn pipeline(c: &mut PostCtx, key: &'static str, shader: &'static str, fs: &'static str, format: gpu::TextureFormat) -> gpu::RenderPipeline {
    c.pipeline(key, |d| {
        let m = d.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some(key),
            source: gpu::ShaderSource::Wgsl(format!("{FULLSCREEN_VS}\n{shader}").into()),
        });
        crate::native_post::fullscreen_pipeline(d, key, &m, fs, format, None)
    })
}

const MIST_SHADER: &str = r#"
struct M {
    // work size w, h, octaves, type
    a: vec4<u32>,
    // GS size, target size
    size: vec4<u32>,
    // per octave: s0, t0, s1, t1
    st: array<vec4<f32>, 16>,
    // per layer: x0, y0, x1, y1 (GS pixels), u0, v0, u1, v1 (texels)
    lay: array<vec4<f32>, 4>,
    // per layer: alpha (0..255), unused x3
    la: array<vec4<f32>, 2>,
};
@group(0) @binding(0) var<uniform> m: M;
@group(0) @binding(1) var<uniform> lut: array<vec4<u32>, 64>;
@group(0) @binding(2) var noise: texture_2d<f32>;
@group(0) @binding(3) var frame: texture_2d<f32>;
@group(0) @binding(4) var sum: texture_2d<f32>;

fn noise_at(x: i32, y: i32) -> f32 {
    return round(textureLoad(noise, vec2<i32>(x & 63, y & 31), 0).g * 255.0);
}

// The octave sum of work texel `p`: each octave sampled bilinear (GS
// texel corners, 1/16 steps) at the texel's top-left corner.
@fragment
fn fs_sum(i: FsOut) -> @location(0) vec4<f32> {
    let p = vec2<f32>(floor(i.pos.xy));
    let wh = vec2<f32>(f32(m.a.x), f32(m.a.y));
    var acc = 0.0;
    for (var o = 0u; o < m.a.z; o = o + 1u) {
        let st = m.st[o];
        let s = st.x + (st.z - st.x) * p.x / wh.x;
        let t = st.y + (st.w - st.y) * p.y / wh.y;
        let uv = vec2<f32>(s * 64.0, t * 32.0) - 0.5;
        let n = floor(uv);
        let f = uv - n;
        let x = i32(n.x);
        let y = i32(n.y);
        let v = mix(
            mix(noise_at(x, y), noise_at(x + 1, y), f.x),
            mix(noise_at(x, y + 1), noise_at(x + 1, y + 1), f.x),
            f.y,
        );
        // Stored as the GS path stores it: the fraction dropped.
        if o == 0u {
            acc = floor(v + 0.13);
        } else {
            let fix = f32(128u >> (o + 1u));
            acc = min(floor(acc + floor(v * fix / 128.0) + 0.13), 255.0);
        }
    }
    return vec4<f32>(acc / 255.0, acc / 255.0, acc / 255.0, 1.0);
}

fn lut_at(i: u32) -> vec4<f32> {
    let w = lut[i >> 2u][i & 3u];
    return vec4<f32>(f32(w & 255u), f32((w >> 8u) & 255u), f32((w >> 16u) & 255u), f32(w >> 24u));
}

fn sum_lut(x: i32, y: i32) -> vec4<f32> {
    let w = i32(m.a.x);
    let h = i32(m.a.y);
    let v = textureLoad(sum, vec2<i32>(x & (w - 1), y & (h - 1)), 0).g;
    return lut_at(u32(round(v * 255.0)));
}

// One layer over `cd` (0..255) at GS pixel `g`.
fn layer(cd: vec3<f32>, g: vec2<f32>, k: u32) -> vec3<f32> {
    let xy = m.lay[k * 2u];
    let uv = m.lay[k * 2u + 1u];
    let r = (g - xy.xy) / (xy.zw - xy.xy);
    let q = uv.xy + (uv.zw - uv.xy) * r - 0.5;
    let n = floor(q);
    let f = q - n;
    let x = i32(n.x);
    let y = i32(n.y);
    let t = mix(mix(sum_lut(x, y), sum_lut(x + 1, y), f.x), mix(sum_lut(x, y + 1), sum_lut(x + 1, y + 1), f.x), f.y);
    // Modulated by the vertex colour (0x80: as is) and alpha.
    let cs = t.rgb;
    let a = floor(t.a * m.la[k].x / 128.0);
    if m.a.w == 1u {
        return min(floor(cs * a / 128.0) + cd, vec3<f32>(255.0));
    }
    return clamp(floor((cs - cd) * a / 128.0) + cd, vec3<f32>(0.0), vec3<f32>(255.0));
}

@fragment
fn fs_mist(i: FsOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.pos.xy);
    let src = textureLoad(frame, px, 0);
    let g = floor(i.pos.xy * vec2<f32>(m.size.xy) / vec2<f32>(m.size.zw));
    var cd = round(clamp(src.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0);
    cd = layer(cd, g, 0u);
    cd = layer(cd, g, 1u);
    return vec4<f32>(cd / 255.0, src.a);
}
"#;

/// A GS 12.4 XYZ word as pixels (the effects' 0x7000/0x7900 offset off).
fn xy(w: u32) -> [f32; 2] {
    [(w & 0xffff) as f32 / 16.0 - 1792.0, (w >> 16) as f32 / 16.0 - 1936.0]
}

/// A GS UV word (14.4 each) as texels.
fn uv(w: u32) -> [f32; 2] {
    [(w & 0x3fff) as f32 / 16.0, ((w >> 16) & 0x3fff) as f32 / 16.0]
}

/// Procedural mist (SCREFC_PROCEDURAL_MIST: type +0x10, detail +0xa8).
fn mist(c: &mut PostCtx) -> bool {
    let d = c.draw;
    let x = &d.extra;
    if x.len() < 256 + 2048 + 1 {
        return false;
    }
    let octaves = x[2304] as usize;
    let at = 2305 + octaves * 4;
    if octaves == 0 || octaves > 16 || x.len() < at + 10 {
        return false;
    }
    let w = 128u32 << d.u32(0xa8).min(2);
    let kind = d.u32(0x10).min(1);
    // The uniform block `M`: 2 + 16 + 4 + 2 vec4s.
    let mut u = [0u32; 96];
    u[..8].copy_from_slice(&[w, w, octaves as u32, kind, c.gs[0], c.gs[1], c.px[0], c.px[1]]);
    for o in 0..octaves {
        for k in 0..4 {
            u[8 + o * 4 + k] = x[2305 + o * 4 + k];
        }
    }
    for l in 0..2 {
        let v = &x[at + l * 5..at + l * 5 + 5];
        let (p0, p1) = (xy(v[2]), xy(v[4]));
        let (t0, t1) = (uv(v[1]), uv(v[3]));
        let f = [p0[0], p0[1], p1[0], p1[1], t0[0], t0[1], t1[0], t1[1]];
        for (k, f) in f.iter().enumerate() {
            u[72 + l * 8 + k] = f.to_bits();
        }
        u[88 + l * 4] = ((v[0] >> 24) as f32).to_bits();
    }
    let ub = uniform(c, "post mist params", bytemuck::cast_slice(&u));
    let lut = uniform(c, "post mist lut", bytemuck::cast_slice(&x[..256]));
    // The noise texture (grey: every channel the same).
    let rgba: Vec<u8> = x[256..2304].iter().flat_map(|w| w.to_le_bytes()).collect();
    let noise = c.scratch("post mist noise", 0, [64, 32], gpu::TextureFormat::Rgba8Unorm);
    c.queue.write_texture(
        noise.as_image_copy(),
        &rgba,
        gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(64 * 4), rows_per_image: None },
        gpu::Extent3d { width: 64, height: 32, depth_or_array_layers: 1 },
    );
    let noise_view = noise.create_view(&Default::default());
    // The octave sum.
    let sum = c.scratch("post mist sum", 0, [w, w], gpu::TextureFormat::Rgba8Unorm);
    let sum_view = sum.create_view(&Default::default());
    {
        let p = pipeline(c, "post mist sum", MIST_SHADER, "fs_sum", gpu::TextureFormat::Rgba8Unorm);
        let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("post mist sum"),
            layout: &p.get_bind_group_layout(0),
            entries: &[
                gpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::TextureView(&noise_view) },
            ],
        });
        pass(c, "post mist sum", &sum_view, &p, &bind, [0, 0, w, w]);
    }
    // Both layers over the frame.
    let copy = c.frame_copy();
    let copy_view = copy.create_view(&Default::default());
    let p = pipeline(c, "post mist", MIST_SHADER, "fs_mist", TARGET_FORMAT);
    let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
        label: Some("post mist"),
        layout: &p.get_bind_group_layout(0),
        entries: &[
            gpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
            gpu::BindGroupEntry { binding: 1, resource: lut.as_entire_binding() },
            gpu::BindGroupEntry { binding: 3, resource: gpu::BindingResource::TextureView(&copy_view) },
            gpu::BindGroupEntry { binding: 4, resource: gpu::BindingResource::TextureView(&sum_view) },
        ],
    });
    let rect = to_px(c, scissor(c));
    let view = c.color_view;
    pass(c, "post mist", view, &p, &bind, rect);
    true
}

const WATER_SHADER: &str = r#"
struct W {
    // GS size, uv scale (texels per s, t over the source's size)
    size: vec4<f32>,
    // tint colour r, g, b, fix (0..255) / modulate colour r, g, b, fix
    blend: vec4<f32>,
    color: vec4<f32>,
};
@group(0) @binding(0) var<uniform> w: W;
@group(0) @binding(1) var<uniform> mask: array<vec4<u32>, 64>;
@group(0) @binding(2) var frame: texture_2d<f32>;
@group(0) @binding(3) var src: texture_2d<f32>;
@group(0) @binding(4) var samp: sampler;

fn to8(v: vec3<f32>) -> vec3<f32> {
    return round(clamp(v, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0);
}

// The tinted copy: (blend - Cd) * fix + Cd.
@fragment
fn fs_tint(i: FsOut) -> @location(0) vec4<f32> {
    let t = textureSampleLevel(frame, samp, i.uv, 0.0);
    let cd = to8(t.rgb);
    let rgb = clamp(floor((w.blend.rgb - cd) * w.blend.a / 128.0) + cd, vec3<f32>(0.0), vec3<f32>(255.0));
    return vec4<f32>(rgb / 255.0, t.a);
}

struct PlaneOut {
    @builtin(position) pos: vec4<f32>,
};

@vertex
fn plane_vs(@location(0) xyz: vec3<f32>) -> PlaneOut {
    var o: PlaneOut;
    let xy = (xyz.xy + 0.5) / w.size.xy;
    o.pos = vec4<f32>(xy.x * 2.0 - 1.0, 1.0 - xy.y * 2.0, xyz.z, 1.0);
    return o;
}

// The water's object id into the frame's alpha (stored as value / 128).
@fragment
fn plane_fs(v: PlaneOut) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, w.size.z / 128.0);
}

struct MeshOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) st: vec2<f32>,
};

@vertex
fn mesh_vs(@location(0) xy: vec2<f32>, @location(1) st: vec2<f32>) -> MeshOut {
    var o: MeshOut;
    let p = (xy + 0.5) / w.size.xy;
    o.pos = vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
    o.st = st * w.size.zw;
    return o;
}

@fragment
fn mesh_fs(v: MeshOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(v.pos.xy);
    let f = textureLoad(frame, px, 0);
    let id = u32(clamp(round(f.a * 128.0), 0.0, 255.0));
    if (mask[id >> 2u][id & 3u] >> 24u) != 0u {
        discard;
    }
    let t = to8(textureSampleLevel(src, samp, v.st, 0.0).rgb);
    let cs = min(floor(t * w.color.rgb / 128.0), vec3<f32>(255.0));
    let cd = to8(f.rgb);
    let rgb = clamp(floor((cs - cd) * w.color.a / 128.0) + cd, vec3<f32>(0.0), vec3<f32>(255.0));
    return vec4<f32>(rgb / 255.0, f.a);
}
"#;

fn water_pipeline(c: &mut PostCtx, key: &'static str, vs: &'static str, fs: &'static str, attrs: &'static [gpu::VertexAttribute], stride: u64, strip: bool, depth: bool, write: gpu::ColorWrites) -> gpu::RenderPipeline {
    c.pipeline(key, |d| {
        let m = d.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("post water"),
            source: gpu::ShaderSource::Wgsl(format!("{FULLSCREEN_VS}\n{WATER_SHADER}").into()),
        });
        d.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some(key),
            layout: None,
            vertex: gpu::VertexState {
                module: &m,
                entry_point: Some(vs),
                buffers: &[Some(gpu::VertexBufferLayout { array_stride: stride, step_mode: gpu::VertexStepMode::Vertex, attributes: attrs })],
                compilation_options: Default::default(),
            },
            fragment: Some(gpu::FragmentState {
                module: &m,
                entry_point: Some(fs),
                targets: &[Some(gpu::ColorTargetState { format: TARGET_FORMAT, blend: None, write_mask: write })],
                compilation_options: Default::default(),
            }),
            primitive: gpu::PrimitiveState {
                topology: if strip { gpu::PrimitiveTopology::TriangleStrip } else { gpu::PrimitiveTopology::TriangleList },
                ..Default::default()
            },
            depth_stencil: depth.then(|| gpu::DepthStencilState {
                format: crate::DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(gpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: gpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    })
}

/// One draw of `n` vertices from `vbuf` into the frame inside `rect`.
#[allow(clippy::too_many_arguments)]
fn draw_into_frame(c: &mut PostCtx, label: &str, pipeline: &gpu::RenderPipeline, bind: &gpu::BindGroup, rect: [u32; 4], vbuf: &gpu::Buffer, n: u32, depth: bool) {
    if rect[2] <= rect[0] || rect[3] <= rect[1] || n == 0 {
        return;
    }
    let depth_view = if depth { c.depth_view } else { None };
    let mut pass = c.enc.begin_render_pass(&gpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(gpu::RenderPassColorAttachment {
            view: c.color_view,
            depth_slice: None,
            resolve_target: None,
            ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
        })],
        depth_stencil_attachment: depth_view.map(|v| gpu::RenderPassDepthStencilAttachment {
            view: v,
            depth_ops: Some(gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_scissor_rect(rect[0], rect[1], rect[2] - rect[0], rect[3] - rect[1]);
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind, &[]);
    pass.set_vertex_buffer(0, vbuf.slice(..));
    pass.draw(0..n, 0..1);
}

/// Water (SCREFC_WATER: blend +0x20, color +0x24, reduction +0x5c,
/// water_id +0x6c).
fn water(c: &mut PostCtx) -> bool {
    let d = c.draw;
    let x = &d.extra;
    if x.len() < 257 {
        return false;
    }
    let np = x[256] as usize;
    let at = 257 + np * 2;
    if x.len() < at + 1 {
        return false;
    }
    let nm = x[at] as usize;
    if x.len() < at + 1 + nm * 4 {
        return false;
    }
    let (blend, color) = (d.u32(0x20), d.u32(0x24));
    let reduction = d.u32(0x5c);
    let water_id = d.u32(0x6c);
    let (dw, dh) = if reduction != 0 { (256u32, 112u32) } else { (512, 224) };
    let calc_2n = |v: u32| 32 - v.saturating_sub(1).leading_zeros();
    let ch = |v: u32, s: u32| ((v >> s) & 255) as f32;
    let id_alpha = ((water_id + 119) | 128) & 255;
    let u: [f32; 12] = [
        c.gs[0] as f32,
        c.gs[1] as f32,
        // plane pass: the id; mesh pass: GS texel = st * 2^TW in the
        // (maybe halved) copy, which covers the whole target: normalised
        // by the target's GS size.
        (1u32 << calc_2n(dw)) as f32 * (512 / dw) as f32 / c.gs[0] as f32,
        (1u32 << calc_2n(dh)) as f32 * (224 / dh) as f32 / c.gs[1] as f32,
        ch(blend, 0),
        ch(blend, 8),
        ch(blend, 16),
        ch(blend, 24),
        ch(color, 0),
        ch(color, 8),
        ch(color, 16),
        ch(color, 24),
    ];
    let mut up = u;
    up[2] = id_alpha as f32;
    let ub = uniform(c, "post water params", bytemuck::cast_slice(&u));
    let ubp = uniform(c, "post water plane params", bytemuck::cast_slice(&up));
    let maskb = uniform(c, "post water mask", bytemuck::cast_slice(&x[..256]));
    let rect = to_px(c, scissor(c));
    let samp = c.sampler(true);
    // 1. The plane: the water's id where it is in front of the scene.
    if np >= 3 && water_id != 0 && c.depth_view.is_some() {
        let zscale = 2f64.powf(c.zbits as f64);
        let v: Vec<[f32; 3]> = x[257..at]
            .chunks_exact(2)
            .map(|p| {
                let q = xy(p[0]);
                [q[0], q[1], (p[1] as f64 / zscale).min(1.0) as f32]
            })
            .collect();
        let mut tris: Vec<f32> = Vec::with_capacity((np - 2) * 9);
        for k in 1..np - 1 {
            for p in [v[0], v[k], v[k + 1]] {
                tris.extend_from_slice(&p);
            }
        }
        let vbuf = c.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
            label: Some("post water plane"),
            contents: bytemuck::cast_slice(&tris),
            usage: gpu::BufferUsages::VERTEX,
        });
        const A: [gpu::VertexAttribute; 1] = gpu::vertex_attr_array![0 => Float32x3];
        let p = water_pipeline(c, "post water plane", "plane_vs", "plane_fs", &A, 12, false, true, gpu::ColorWrites::ALPHA);
        let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("post water plane"),
            layout: &p.get_bind_group_layout(0),
            entries: &[gpu::BindGroupEntry { binding: 0, resource: ubp.as_entire_binding() }],
        });
        draw_into_frame(c, "post water plane", &p, &bind, rect, &vbuf, ((np - 2) * 3) as u32, true);
    }
    let copy = c.frame_copy();
    let copy_view = copy.create_view(&Default::default());
    // 2. The tinted copy (half size when the game reduces it).
    let size = if reduction != 0 { [(c.px[0] / 2).max(1), (c.px[1] / 2).max(1)] } else { c.px };
    // The copy covers the GS frame; the mesh's texture is dw x dh texels.
    let src = c.scratch("post water source", 0, size, TARGET_FORMAT);
    let src_view = src.create_view(&Default::default());
    {
        let p = pipeline(c, "post water tint", WATER_SHADER, "fs_tint", TARGET_FORMAT);
        let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("post water tint"),
            layout: &p.get_bind_group_layout(0),
            entries: &[
                gpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::TextureView(&copy_view) },
                gpu::BindGroupEntry { binding: 4, resource: gpu::BindingResource::Sampler(&samp) },
            ],
        });
        crate::native_post::run_pass(c.enc, "post water tint", &src_view, false, &p, &bind, 3);
    }
    // 3. The mesh through the id table.
    let mut verts: Vec<f32> = Vec::with_capacity(nm * 4);
    for v in x[at + 1..at + 1 + nm * 4].chunks_exact(4) {
        let q = xy(v[2]);
        verts.extend_from_slice(&[q[0], q[1], f32::from_bits(v[0]), f32::from_bits(v[1])]);
    }
    let vbuf = c.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
        label: Some("post water mesh"),
        contents: bytemuck::cast_slice(&verts),
        usage: gpu::BufferUsages::VERTEX,
    });
    const B: [gpu::VertexAttribute; 2] = gpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2];
    let p = water_pipeline(c, "post water mesh", "mesh_vs", "mesh_fs", &B, 16, true, false, gpu::ColorWrites::COLOR);
    let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
        label: Some("post water mesh"),
        layout: &p.get_bind_group_layout(0),
        entries: &[
            gpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
            gpu::BindGroupEntry { binding: 1, resource: maskb.as_entire_binding() },
            gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::TextureView(&copy_view) },
            gpu::BindGroupEntry { binding: 3, resource: gpu::BindingResource::TextureView(&src_view) },
            gpu::BindGroupEntry { binding: 4, resource: gpu::BindingResource::Sampler(&samp) },
        ],
    });
    draw_into_frame(c, "post water mesh", &p, &bind, rect, &vbuf, nm as u32, false);
    true
}

const FADE_SHADER: &str = r#"
struct F {
    // GS size, fix (0..255), unused
    a: vec4<f32>,
};
@group(0) @binding(0) var<uniform> f: F;
@group(0) @binding(1) var frame: texture_2d<f32>;
@group(0) @binding(2) var cap: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;

// The capture: texel (x, y) of 256x112 is the frame read bilinear at GS
// (2x, 2y), a pixel corner (between frame pixels 2x - 1 and 2x).
@fragment
fn fs_capture(i: FsOut) -> @location(0) vec4<f32> {
    let p = floor(i.pos.xy) * 2.0 / f.a.xy;
    let t = textureSampleLevel(frame, samp, p, 0.0);
    return vec4<f32>(floor(clamp(t.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0 + 0.13) / 255.0, 1.0);
}

// The capture stretched back (UV 0.75 + x / 2, bilinear, clamped to the
// 256x112 picture), blended (Cs - Cd) * fix + Cd.
@fragment
fn fs_fade(i: FsOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.pos.xy);
    let src = textureLoad(frame, px, 0);
    let g = floor(i.pos.xy * f.a.xy / vec2<f32>(textureDimensions(frame)));
    let uv = (vec2<f32>(0.75) + g * 0.5) / vec2<f32>(256.0, 112.0);
    let cs = round(textureSampleLevel(cap, samp, uv, 0.0).rgb * 255.0);
    let cd = round(clamp(src.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0);
    let rgb = clamp(floor((cs - cd) * f.a.z / 128.0) + cd, vec3<f32>(0.0), vec3<f32>(255.0));
    return vec4<f32>(rgb / 255.0, src.a);
}
"#;

/// Cross fade (SCREFC_CROSS_FADE: attr +4).
fn cross_fade(c: &mut PostCtx) -> bool {
    let d = c.draw;
    let attr = d.u32(4) & 0xffff;
    let fix = d.extra.first().copied().unwrap_or(0);
    let u: [f32; 4] = [c.gs[0] as f32, c.gs[1] as f32, fix as f32, 0.0];
    let ub = uniform(c, "post fade params", bytemuck::cast_slice(&u));
    let cap = c.scratch("post fade capture", 0, [256, 112], TARGET_FORMAT);
    let cap_view = cap.create_view(&Default::default());
    let samp = c.sampler(true);
    let copy = c.frame_copy();
    let copy_view = copy.create_view(&Default::default());
    if attr & 0x4000 != 0 {
        let p = pipeline(c, "post fade capture", FADE_SHADER, "fs_capture", TARGET_FORMAT);
        let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("post fade capture"),
            layout: &p.get_bind_group_layout(0),
            entries: &[
                gpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(&copy_view) },
                gpu::BindGroupEntry { binding: 3, resource: gpu::BindingResource::Sampler(&samp) },
            ],
        });
        pass(c, "post fade capture", &cap_view, &p, &bind, [0, 0, 256, 112]);
    }
    if attr & 0x800 != 0 || fix == 0 {
        return true;
    }
    let p = pipeline(c, "post fade", FADE_SHADER, "fs_fade", TARGET_FORMAT);
    let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
        label: Some("post fade"),
        layout: &p.get_bind_group_layout(0),
        entries: &[
            gpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
            gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(&copy_view) },
            gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::TextureView(&cap_view) },
            gpu::BindGroupEntry { binding: 3, resource: gpu::BindingResource::Sampler(&samp) },
        ],
    });
    let rect = to_px(c, scissor(c));
    let view = c.color_view;
    pass(c, "post fade", view, &p, &bind, rect);
    true
}

#[cfg(test)]
mod tests {
    use crate::native_post::FULLSCREEN_VS;

    #[test]
    fn shaders_parse_and_validate() {
        for (name, body) in [("mist", super::MIST_SHADER), ("water", super::WATER_SHADER), ("fade", super::FADE_SHADER)] {
            let src = format!("{FULLSCREEN_VS}\n{body}");
            let m = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
                .validate(&m)
                .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
        }
    }
}
