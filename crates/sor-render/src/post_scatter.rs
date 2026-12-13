//! Native light scattering 12 (`screfc_light_scattering` 0x2c36f0, per
//! frame `update_light_scattering` 0x2c3070), see `native_post`.
//!
//! The game fogs the picture by depth with a sky colour that depends on
//! where the sun is:
//! 1. Extinction: each colour channel is scaled by a table of the pixel's
//!    depth level (`ALPHA` 0x89 = `Cd * As`, the depth level read as an
//!    8-bit texture through the table's CLUT, the other channels masked);
//!    channels with equal coefficients share one pass.
//! 2. In-scatter: a grid of 8 x 7 cells (64 x 32 pixels, two triangles
//!    each) is added over it, its vertex colours the sky colour seen in
//!    that direction (`mTbl_ls_color` by the angle to the sun, rewritten
//!    every frame), modulated by a last table (`128 - extinction`).
//!
//! The tables and vertex colours come from the module itself (see
//! `sor-machine` `native/post_glow.rs`), so they are the ones the game
//! built; one pass here does both halves per pixel.

use wgpu::util::DeviceExt;

use crate::native_post::PostCtx;

pub(crate) const LIGHT_SCATTERING: u8 = 12;

const SHADER: &str = include_str!("post_scatter.wgsl");

/// `classSCREFC::mEnv` scissor (top, bottom, right, left) and `za_cache`.
const SCISSOR_T: u32 = 0x78b4 + 0xc;
const SCISSOR_B: u32 = 0x78b4 + 0x10;
const SCISSOR_R: u32 = 0x78b4 + 0x14;
const SCISSOR_L: u32 = 0x78b4 + 0x18;
const ZA_CACHE: usize = 0x7844 - 0x7800;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct U {
    size: [f32; 4],
    k: [f32; 4],
    ra: [f32; 4],
    rb: [f32; 4],
    masks: [u32; 4],
    att: [[u32; 4]; 192],
    ins: [[u32; 4]; 64],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 2],
    color: [f32; 4],
}

fn pipe(c: &mut PostCtx) -> wgpu::RenderPipeline {
    c.pipeline("post scatter", |d| {
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post scatter"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("post scatter"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &m,
                entry_point: Some("vs_scatter"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &m,
                entry_point: Some("fs_scatter"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: crate::TARGET_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    })
}

/// Draws the effect; false when it can't.
pub(crate) fn draw(c: &mut PostCtx) -> bool {
    let d = c.draw;
    let e = &d.extra;
    // Empty: a module this build doesn't know (attr 0x800 never gets here).
    if e.first() != Some(&3) {
        return false;
    }
    let passes = e[1] as usize;
    let need = 2 + passes * 257 + 224 * 4;
    if !(2..=4).contains(&passes) || e.len() != need {
        return false;
    }
    let Some(depth) = c.depth_copy() else { return false };
    let mut u: U = bytemuck::Zeroable::zeroed();
    for k in 0..passes - 1 {
        let at = 2 + k * 257;
        u.masks[k] = e[at];
        for i in 0..256 {
            let n = k * 256 + i;
            u.att[n / 4][n % 4] = e[at + 1 + i] >> 24;
        }
    }
    let at = 2 + (passes - 1) * 257 + 1;
    for i in 0..256 {
        u.ins[i / 4][i % 4] = e[at + i];
    }
    let (sx, sy) = (c.px[0] as f32 / c.gs[0] as f32, c.px[1] as f32 / c.gs[1] as f32);
    let za_cache = d.env.screfc.get(ZA_CACHE).copied().unwrap_or(0);
    u.size = [c.gs[0] as f32, c.gs[1] as f32, 2f32.powf(c.zbits), if za_cache != 0 { 1.0 } else { 0.0 }];
    u.k = [sx, sy, (passes - 1) as f32, 0.0];
    let env = |o: u32| d.env.screfc_u32(o) as f32;
    let (t, b, r, l) = (env(SCISSOR_T), env(SCISSOR_B), env(SCISSOR_R), env(SCISSOR_L));
    // Extinction strips: 64 wide up to the scissor's right edge; the grid:
    // the whole scissor.
    u.ra = [0.0, t, ((r as u32 >> 6) << 6) as f32, b];
    u.rb = [l, t, r, b];

    // The grid: cell (x, y) by column, vertices (x, y), (x+64, y),
    // (x, y+32), (x+64, y+32), drawn as two triangles.
    let colors = &e[2 + passes * 257..];
    let half = [0.5 / sx, 0.5 / sy];
    let mut tris = Vec::with_capacity(56 * 6);
    for cell in 0..56 {
        let (x, y) = ((cell / 7) as f32 * 64.0, (cell % 7) as f32 * 32.0);
        let v = |k: usize| {
            let col = &colors[(cell * 4 + k) * 4..(cell * 4 + k) * 4 + 4];
            let (dx, dy) = ((k & 1) as f32 * 64.0, (k >> 1) as f32 * 32.0);
            Vertex {
                pos: [x + dx + half[0], y + dy + half[1]],
                color: [col[0] as f32, col[1] as f32, col[2] as f32, col[3] as f32],
            }
        };
        tris.extend([v(0), v(1), v(2), v(1), v(2), v(3)]);
    }
    let rect = [
        0,
        ((t * sy) as u32).min(c.px[1]),
        ((r.max(u.ra[2]) * sx).ceil() as u32).min(c.px[0]),
        ((b * sy).ceil() as u32).min(c.px[1]),
    ];
    if rect[2] <= rect[0] || rect[3] <= rect[1] {
        return true;
    }
    let frame = c.frame_copy();
    let p = pipe(c);
    let ubuf = c.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("post scatter"),
        contents: bytemuck::bytes_of(&u),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let vbuf = c.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("post scatter"),
        contents: bytemuck::cast_slice(&tris),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let fv = frame.create_view(&Default::default());
    let dv = depth.create_view(&Default::default());
    let bind = c.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("post scatter"),
        layout: &p.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&fv) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&dv) },
        ],
    });
    let mut pass = c.enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("post scatter"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: c.color_view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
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
    true
}
