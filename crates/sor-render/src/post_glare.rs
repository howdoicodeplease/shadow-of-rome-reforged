//! Native light glare 13 (`screfc_light_glare` 0x2d41b0) and lens flare 14
//! (`screfc_lens_flare` 0x2d1fd0), see `native_post`.
//!
//! Both fade with how much of the light is hidden. The PS2 measures it on
//! the GS: a sprite at the light's depth over a box around it, z-tested
//! against the scene, shrunk to one texel and read as an 8-bit index
//! through the "cover" CLUT (`make_clut` 0x2b9390). Natively one pass
//! counts the same 16x16 samples of the depth buffer into a 1x1 texture
//! (`fs_cover`), and the shapes are drawn modulated by it:
//! - glare: a triangle fan, `color_in` at the light, `color_out` on a
//!   wobbling rim, blended by `type` (add, subtract, mix, darken);
//! - flare: one triangle strip of up to three rings per flare, added.
//!
//! Where things are this frame (box, depth, fan and ring vertices) comes
//! from the game's update through `PostDraw::extra`, see `sor-machine`
//! `native/post_glow.rs`.

use gpu::util::DeviceExt;

use crate::native_post::{PostCtx, FULLSCREEN_VS};

pub(crate) const LIGHT_GLARE: u8 = 13;
pub(crate) const LENS_FLARE: u8 = 14;

const SHADER: &str = include_str!("post_glare.wgsl");

/// The cover value (GS units, 0..255) in a 1x1 texture.
const COVER: gpu::TextureFormat = gpu::TextureFormat::Rgba16Float;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CoverU {
    box_: [f32; 4],
    k: [f32; 4],
    tab: [[u32; 4]; 64],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 2],
    color: [f32; 4],
}

/// One primitive of `extra`: 5 = fan, 4 = strip.
struct Prim {
    kind: u32,
    verts: Vec<(u32, u32)>,
}

struct Extra {
    box_: [u32; 4],
    /// The module's cover CLUT (RGBA by index), if found.
    clut: Option<Vec<u32>>,
    z: u32,
    ta1: u32,
    prims: Vec<Prim>,
}

fn parse(e: &[u32]) -> Option<Extra> {
    if e.len() < 9 || e[0] != 2 {
        return None;
    }
    let nclut = e[7] as usize;
    let clut = (nclut == 256).then(|| e.get(8..8 + 256).map(|c| c.to_vec())).flatten();
    let mut at = 8 + nclut;
    let mut prims = Vec::new();
    let count = *e.get(at)?;
    at += 1;
    for _ in 0..count {
        let (kind, n) = (*e.get(at)?, *e.get(at + 1)? as usize);
        let v = e.get(at + 2..at + 2 + 2 * n)?;
        prims.push(Prim { kind, verts: v.chunks(2).map(|c| (c[0], c[1])).collect() });
        at += 2 + 2 * n;
    }
    Some(Extra { box_: [e[1], e[2], e[3], e[4]], clut, z: e[5], ta1: e[6], prims })
}

/// Fixed-function blend for the GS ALPHA (A - B) * C / 128 + D used here,
/// with the shader writing rgb / 255 and As / 128.
fn blend(alpha: u8) -> gpu::BlendState {
    use gpu::{BlendComponent as C, BlendFactor as F, BlendOperation as O};
    let color = match alpha {
        // (0 - Cs) * As + Cd
        0x42 => C { src_factor: F::SrcAlpha, dst_factor: F::One, operation: O::ReverseSubtract },
        // (Cs - Cd) * As + Cd
        0x44 => C { src_factor: F::SrcAlpha, dst_factor: F::OneMinusSrcAlpha, operation: O::Add },
        // (0 - Cd) * As + Cd
        0x46 => C { src_factor: F::Zero, dst_factor: F::OneMinusSrcAlpha, operation: O::Add },
        // (Cs - 0) * As + Cd
        _ => C { src_factor: F::SrcAlpha, dst_factor: F::One, operation: O::Add },
    };
    gpu::BlendState { color, alpha: C { src_factor: F::Zero, dst_factor: F::One, operation: O::Add } }
}

fn module(d: &gpu::Device, src: String) -> gpu::ShaderModule {
    d.create_shader_module(gpu::ShaderModuleDescriptor { label: Some("post glare"), source: gpu::ShaderSource::Wgsl(src.into()) })
}

fn halves() -> (&'static str, &'static str) {
    SHADER.split_once("// ---- shape").expect("post_glare.wgsl has two halves")
}

fn cover_pipe(c: &mut PostCtx) -> gpu::RenderPipeline {
    c.pipeline("post glare cover", |d| {
        let m = module(d, format!("{FULLSCREEN_VS}\n{}", halves().0));
        crate::native_post::fullscreen_pipeline(d, "post glare cover", &m, "fs_cover", COVER, None)
    })
}

fn shape_pipe(c: &mut PostCtx, alpha: u8) -> gpu::RenderPipeline {
    let key: &'static str = match alpha {
        0x42 => "post glare shape 42",
        0x44 => "post glare shape 44",
        0x46 => "post glare shape 46",
        _ => "post glare shape 48",
    };
    c.pipeline(key, |d| {
        let m = module(d, halves().1.to_string());
        d.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some(key),
            layout: None,
            vertex: gpu::VertexState {
                module: &m,
                entry_point: Some("vs_shape"),
                buffers: &[Some(gpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: gpu::VertexStepMode::Vertex,
                    attributes: &gpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(gpu::FragmentState {
                module: &m,
                entry_point: Some("fs_shape"),
                // FRAME alpha masked: the frame's object tags stay.
                targets: &[Some(gpu::ColorTargetState {
                    format: crate::TARGET_FORMAT,
                    blend: Some(blend(alpha)),
                    write_mask: gpu::ColorWrites::COLOR,
                })],
                compilation_options: Default::default(),
            }),
            primitive: gpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: gpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    })
}

/// Draws glare or flare; false when it can't (nothing drawn).
pub(crate) fn draw(c: &mut PostCtx) -> bool {
    let d = c.draw;
    let id = d.id();
    // attr 0x800 or nothing read: the light is off screen this frame.
    if d.extra.is_empty() {
        if sor_fast::env::var_os("SOR_POST_GLARE_TRACE").is_some() {
            eprintln!("glare{id} f{}: nothing (attr {:#x})", c.frame, d.u32(4) & 0xffff);
        }
        return true;
    }
    let Some(e) = parse(&d.extra) else { return false };
    if sor_fast::env::var_os("SOR_POST_GLARE_TRACE").is_some() {
        eprintln!(
            "glare{id} f{}: box {:?} z {:#x} ta1 {} prims {:?} first {:x?}",
            c.frame,
            e.box_,
            e.z,
            e.ta1,
            e.prims.iter().map(|p| (p.kind, p.verts.len())).collect::<Vec<_>>(),
            e.prims.first().map(|p| p.verts.iter().take(3).copied().collect::<Vec<_>>())
        );
    }
    let Some(depth) = c.depth_copy() else { return false };
    let (table, alpha) = if id == LIGHT_GLARE {
        let num = d.u32(0x54) as usize;
        let ty = d.u32(0x78);
        (cover_clut(&d.wk, 0x34, 0x44, 16, num), [0x48u8, 0x42, 0x44, 0x46].get(ty as usize).copied().unwrap_or(0x48))
    } else {
        (cover_clut(&d.wk, 0x20, 0x28, 8, d.u32(0x30) as usize), 0x48)
    };
    // The CLUT the module uploads when it is there (RGBA), else the one
    // make_clut gives (the same alpha in all four bytes).
    let table: Vec<u32> = match (&e.clut, table) {
        (Some(c), _) => c.clone(),
        (None, Some(t)) => t.iter().map(|&a| u32::from_le_bytes([a; 4])).collect(),
        (None, None) => return false,
    };
    let (sx, sy) = (c.px[0] as f32 / c.gs[0] as f32, c.px[1] as f32 / c.gs[1] as f32);

    // 1. The occlusion test.
    let mut u: CoverU = bytemuck::Zeroable::zeroed();
    u.box_ = e.box_.map(|v| v as f32 / 16.0);
    u.k = [e.z as f32 / 2f32.powf(c.zbits), e.ta1 as f32, sx, sy];
    for (i, v) in table.iter().enumerate().take(256) {
        u.tab[i / 4][i % 4] = *v;
    }
    let cover = c.scratch("post glare cover", 0, [1, 1], COVER);
    let p = cover_pipe(c);
    let buf = c.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
        label: Some("post glare cover"),
        contents: bytemuck::bytes_of(&u),
        usage: gpu::BufferUsages::UNIFORM,
    });
    let dv = depth.create_view(&Default::default());
    let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
        label: Some("post glare cover"),
        layout: &p.get_bind_group_layout(0),
        entries: &[
            gpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
            gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(&dv) },
        ],
    });
    let cv = cover.create_view(&Default::default());
    crate::native_post::run_pass(c.enc, "post glare cover", &cv, true, &p, &bind, 3);

    // 2. The shapes, as triangle lists, in GS pixels (+ the GS path's
    // half-pixel offset).
    let half = [0.5 / sx, 0.5 / sy];
    let vert = |(rgba, xy): (u32, u32)| Vertex {
        pos: [
            ((xy & 0xffff) as f32 - 28672.0) / 16.0 + half[0],
            ((xy >> 16) as f32 - 30976.0) / 16.0 + half[1],
        ],
        color: [(rgba & 0xff) as f32, (rgba >> 8 & 0xff) as f32, (rgba >> 16 & 0xff) as f32, (rgba >> 24) as f32],
    };
    let mut tris = Vec::new();
    for pr in &e.prims {
        let v: Vec<Vertex> = pr.verts.iter().map(|&p| vert(p)).collect();
        for i in 2..v.len() {
            match pr.kind {
                5 => tris.extend([v[0], v[i - 1], v[i]]),
                _ => tris.extend([v[i - 2], v[i - 1], v[i]]),
            }
        }
    }
    if tris.is_empty() {
        return true;
    }
    // The effect scissor (classSCREFC::mEnv: top, bottom, right, left).
    let env = |o: u32| d.env.screfc_u32(0x78b4 + o);
    let (t, b, r, l) = (env(0xc), env(0x10), env(0x14), env(0x18));
    let rect = [
        ((l.min(c.gs[0]) as f32) * sx) as u32,
        ((t.min(c.gs[1]) as f32) * sy) as u32,
        (((r.min(c.gs[0])) as f32) * sx).ceil() as u32,
        (((b.min(c.gs[1])) as f32) * sy).ceil() as u32,
    ];
    let rect = [rect[0], rect[1], rect[2].min(c.px[0]), rect[3].min(c.px[1])];
    if rect[2] <= rect[0] || rect[3] <= rect[1] {
        return true;
    }
    let p = shape_pipe(c, alpha);
    let su = [c.gs[0] as f32, c.gs[1] as f32, 0.0, 0.0];
    let ubuf = c.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
        label: Some("post glare shape"),
        contents: bytemuck::cast_slice(&su),
        usage: gpu::BufferUsages::UNIFORM,
    });
    let vbuf = c.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
        label: Some("post glare shape"),
        contents: bytemuck::cast_slice(&tris),
        usage: gpu::BufferUsages::VERTEX,
    });
    let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
        label: Some("post glare shape"),
        layout: &p.get_bind_group_layout(0),
        entries: &[
            gpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
            gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(&cv) },
        ],
    });
    {
        let mut pass = c.enc.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("post glare shape"),
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view: c.color_view,
                depth_slice: None,
                resolve_target: None,
                ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&p);
        pass.set_bind_group(0, &bind, &[]);
        pass.set_vertex_buffer(0, vbuf.slice(..));
        pass.set_scissor_rect(rect[0], rect[1], rect[2] - rect[0], rect[3] - rect[1]);
        pass.draw(0..tris.len() as u32, 0..1);
    }
    // Blends may leave colours past 255: the renderer clamps them like
    // the GS before the frame is read.
    c.dirty = Some([l.min(c.gs[0]), t.min(c.gs[1]), r.min(c.gs[0]), b.min(c.gs[1])]);
    true
}

/// The cover CLUT from `num` (alpha, index) pairs at `a`, `t` (`len` each).
fn cover_clut(wk: &[u8], a: usize, t: usize, len: usize, num: usize) -> Option<[u8; 256]> {
    let a = wk.get(a..a + len)?;
    let t = wk.get(t..t + len)?;
    super::make_level_clut(a, t, num.min(len))
}

#[cfg(test)]
pub(crate) fn shader_halves() -> (&'static str, &'static str) {
    halves()
}
