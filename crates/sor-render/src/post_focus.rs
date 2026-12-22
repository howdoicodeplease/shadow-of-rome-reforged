//! Native focus 4, star glare 8, bloom glow 15 and after image 22 (see
//! `native_post`), from the game's
//! own effect code (`sor-sim` `gen/c_screfc.rs`). The values come from
//! `sor-machine` `native/post_focus.rs` (`PostDraw::extra`).
//!
//! # Focus (`screfc_focus` 0x2c1870)
//!
//! 1. `reduction`: the 512x224 frame to 256x112 (bilinear at each 2x2
//!    block's corner).
//! 2. `power` times: copied to a second buffer and back one texel to the
//!    lower right, bilinear both ways: a 3x3 tent blur each time.
//! 3. Its alpha becomes the depth table (the module's first CLUT, by depth
//!    level of the cached depth, `zbuffer24_to_cache`), bilinear over the
//!    frame's 2x2 block: 0 in focus, up to 127 out of it.
//! 4. With a `scope`, a fan round the target's screen spot (from the
//!    module's marks) turns alpha `a` into `(a - 128) * v / 128` (`v` 128
//!    at the centre, 0 at the rim; the table then holds `255 - level`), and
//!    every pixel's alpha becomes `127 - a` below 128, else 128.
//! 5. The blurred picture stretched back over the frame (UV 0.75 + 0.5 a
//!    pixel), modulated by `color`, blended by its alpha.
//!
//! # Bloom glow (`screfc_bloom_glow` 0x2de220)
//!
//! 1. The same reduction, then the frame's green picks a level from the
//!    module's first CLUT and the frame's alpha (object id, top-left pixel
//!    of each block) one from its second: the picture is scaled by both
//!    (`rgb * a / 128`).
//! 2. Without `detail` halved again to 128x56.
//! 3. `feedback` steps, each four taps shifted diagonally by half a pixel
//!    (and a quarter down) more each step, averaged in one by one (FIX
//!    128, 64, 42, 32) after modulating by `color`. A tap's sprite starts
//!    at a fractional pixel, so near the edges a tap can miss pixels: those
//!    keep what the buffer held (the step before last), as on the PS2.
//! 4. Added over the frame (UV 1 + x * w / 512), times `color` alpha / 128.
//!
//! Work buffers hold GS units in a float format; values are rounded the
//! way the GS truncates (see `post_focus.wgsl`).

use gpu::util::DeviceExt;

use crate::native_post::{PostCtx, FULLSCREEN_VS};

/// The effects drawn here, a bit per `SCREFC_ID_*`.
pub(crate) const IDS: u32 = 1 << FOCUS | 1 << STAR_GLARE | 1 << BLOOM_GLOW | 1 << AFTER_IMAGE;

const FOCUS: u8 = 4;
const STAR_GLARE: u8 = 8;
const BLOOM_GLOW: u8 = 15;
const AFTER_IMAGE: u8 = 22;

/// Work buffers: GS units in a float format.
const WORK: gpu::TextureFormat = gpu::TextureFormat::Rgba16Float;

/// `classSCREFC::mEnv` scissor: top, bottom, right, left.
const SCISSOR_T: u32 = 0x78b4 + 0xc;
const SCISSOR_B: u32 = 0x78b4 + 0x10;
const SCISSOR_R: u32 = 0x78b4 + 0x14;
const SCISSOR_L: u32 = 0x78b4 + 0x18;

/// Most rim points of a focus scope the pass takes.
const FAN_MAX: usize = 130;

/// Draws the effect; false when it can't.
pub(crate) fn draw(c: &mut PostCtx) -> bool {
    match c.draw.id() {
        FOCUS => focus(c),
        BLOOM_GLOW => bloom_glow(c),
        STAR_GLARE => star_glare(c),
        AFTER_IMAGE => after_image(c),
        _ => false,
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    size: [f32; 4],
    k: [f32; 4],
    m: [f32; 4],
    color: [f32; 4],
    sc: [f32; 4],
    tab: [[u32; 4]; 128],
    vtx: [[f32; 4]; FAN_MAX],
}

impl Uniform {
    fn new() -> Self {
        bytemuck::Zeroable::zeroed()
    }
    fn table(mut self, at: usize, t: &[u32]) -> Self {
        for (i, &v) in t.iter().take(256).enumerate() {
            self.tab[at * 64 + i / 4][i % 4] = v & 0xff;
        }
        self
    }
    fn color(mut self, rgba: u32) -> Self {
        let b = rgba.to_le_bytes();
        self.color = [b[0] as f32, b[1] as f32, b[2] as f32, b[3] as f32];
        self
    }
}

pub(crate) const SHADER: &str = include_str!("post_focus.wgsl");

/// What a pass binds besides the uniform: the sampled source (binding 1,
/// with the sampler at 2), `aux` read texel by texel (3), the depth copy
/// (4, only for the passes that read depth).
struct Inputs<'a> {
    src: &'a gpu::Texture,
    aux: &'a gpu::Texture,
    depth: Option<&'a gpu::Texture>,
}

fn pipe(c: &mut PostCtx, key: &'static str, fs: &'static str, format: gpu::TextureFormat, depth: bool) -> gpu::RenderPipeline {
    c.pipeline(key, |d| {
        let module = d.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("post focus"),
            source: gpu::ShaderSource::Wgsl(format!("{}\n{FULLSCREEN_VS}\n{SHADER}", crate::native_post::hd_prelude()).into()),
        });
        let tex = |binding| gpu::BindGroupLayoutEntry {
            binding,
            visibility: gpu::ShaderStages::FRAGMENT,
            ty: gpu::BindingType::Texture {
                sample_type: gpu::TextureSampleType::Float { filterable: true },
                view_dimension: gpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let mut entries = vec![
            gpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: gpu::ShaderStages::VERTEX_FRAGMENT,
                ty: gpu::BindingType::Buffer { ty: gpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            },
            tex(1),
            gpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: gpu::ShaderStages::FRAGMENT,
                ty: gpu::BindingType::Sampler(gpu::SamplerBindingType::Filtering),
                count: None,
            },
            tex(3),
        ];
        if depth {
            entries.push(gpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: gpu::ShaderStages::FRAGMENT,
                ty: gpu::BindingType::Texture {
                    sample_type: gpu::TextureSampleType::Depth,
                    view_dimension: gpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            });
        }
        let bgl = d.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor { label: Some("post focus"), entries: &entries });
        let layout = d.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
            label: Some("post focus"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        d.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some(key),
            layout: Some(&layout),
            vertex: gpu::VertexState { module: &module, entry_point: Some("fullscreen_vs"), buffers: &[], compilation_options: Default::default() },
            fragment: Some(gpu::FragmentState {
                module: &module,
                entry_point: Some(fs),
                targets: &[Some(gpu::ColorTargetState { format, blend: None, write_mask: gpu::ColorWrites::ALL })],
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

/// One full-screen pass of `fs` into `dst` (whole texture, or `rect` in
/// its pixels).
fn pass(c: &mut PostCtx, key: &'static str, fs: &'static str, dst: &gpu::Texture, i: Inputs, u: &Uniform, rect: Option<[u32; 4]>) {
    let p = pipe(c, key, fs, dst.format(), i.depth.is_some());
    let smp = c.sampler(true);
    let buf = c.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
        label: Some("post focus uniform"),
        contents: bytemuck::bytes_of(u),
        usage: gpu::BufferUsages::UNIFORM,
    });
    let sv = i.src.create_view(&Default::default());
    let av = i.aux.create_view(&Default::default());
    let dv_depth = i.depth.map(|d| d.create_view(&Default::default()));
    let mut entries = vec![
        gpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
        gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(&sv) },
        gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::Sampler(&smp) },
        gpu::BindGroupEntry { binding: 3, resource: gpu::BindingResource::TextureView(&av) },
    ];
    if let Some(v) = &dv_depth {
        entries.push(gpu::BindGroupEntry { binding: 4, resource: gpu::BindingResource::TextureView(v) });
    }
    let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
        label: Some(key),
        layout: &p.get_bind_group_layout(0),
        entries: &entries,
    });
    let dv = dst.create_view(&Default::default());
    let r = rect.unwrap_or([0, 0, dst.width(), dst.height()]);
    if r[2] <= r[0] || r[3] <= r[1] {
        return;
    }
    let mut pass = c.enc.begin_render_pass(&gpu::RenderPassDescriptor {
        label: Some(key),
        color_attachments: &[Some(gpu::RenderPassColorAttachment {
            view: &dv,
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
    pass.set_scissor_rect(r[0], r[1], r[2] - r[0], r[3] - r[1]);
    pass.draw(0..3, 0..1);
}

/// The effects' scissor (`SCREFC_ENV`) in GS pixels: left, top, right,
/// bottom (exclusive), within the frame.
fn env_scissor(c: &PostCtx) -> [u32; 4] {
    let e = &c.draw.env;
    let (t, b, r, l) = (e.screfc_u32(SCISSOR_T), e.screfc_u32(SCISSOR_B), e.screfc_u32(SCISSOR_R), e.screfc_u32(SCISSOR_L));
    if r <= l || b <= t {
        return [0, 0, c.gs[0].min(512), c.gs[1].min(224)];
    }
    [l.min(c.gs[0]), t.min(c.gs[1]), r.min(c.gs[0]), b.min(c.gs[1])]
}

/// The final passes' area: strips of 32 pixels up to the scissor's right
/// edge, its rows; in target pixels.
fn final_rect(c: &PostCtx) -> [u32; 4] {
    let s = env_scissor(c);
    let right = (s[2] >> 5) << 5;
    let sx = |v: u32| (v as u64 * c.px[0] as u64 / c.gs[0].max(1) as u64) as u32;
    let sy = |v: u32| (v as u64 * c.px[1] as u64 / c.gs[1].max(1) as u64) as u32;
    [0, sy(s[1]), sx(right).min(c.px[0]), sy(s[3]).min(c.px[1])]
}

/// GS pixels per target pixel.
fn gs_per_px(c: &PostCtx) -> [f32; 2] {
    [c.gs[0] as f32 / c.px[0] as f32, c.gs[1] as f32 / c.px[1] as f32]
}

/// The half-size reduction of the frame (`reduction` 0x2d76b0, filter 1)
/// into scratch `key`.
fn reduce(c: &mut PostCtx, key: &'static str, frame: &gpu::Texture) -> gpu::Texture {
    let a = c.scratch(key, 0, [256, 112], WORK);
    let mut u = Uniform::new();
    u.size = [256.0, 112.0, c.gs[0] as f32, c.gs[1] as f32];
    u.k = [2.0, 2.0, 0.0, 0.0];
    u.m = [1.0, 0.0, 0.0, 0.0];
    pass(c, "post focus reduce", "fs_copy", &a, Inputs { src: frame, aux: frame, depth: None }, &u, None);
    a
}

fn focus(c: &mut PostCtx) -> bool {
    let x = c.draw.extra.clone();
    if x.len() < 5 + 256 + 1 || x[0] != 1 {
        return false;
    }
    let (power, color, scope, za_cache) = (x[1], x[2], x[3] != 0, x[4]);
    let table = &x[5..5 + 256];
    let n = x[5 + 256] as usize;
    let fan = &x[5 + 256 + 1..];
    if scope && (n < 3 || n > FAN_MAX || fan.len() < 2 * n) {
        return false;
    }
    let frame = c.frame_copy();
    let Some(depth) = c.depth_copy() else { return false };

    // 1. Reduction.
    let mut a = reduce(c, "focus a", &frame);
    // 2. Blur: 120 -> 136 as is, 136 -> 120 one texel on.
    for _ in 0..power {
        let b = c.scratch("focus b", 0, [256, 112], WORK);
        let mut u = Uniform::new();
        u.size = [256.0, 112.0, 256.0, 112.0];
        u.k = [1.0, 1.0, 0.0, 0.0];
        pass(c, "post focus blur", "fs_copy", &b, Inputs { src: &a, aux: &a, depth: None }, &u, None);
        let a2 = c.scratch("focus a", 1, [256, 112], WORK);
        u.k = [1.0, 1.0, 1.0, 1.0];
        pass(c, "post focus blur", "fs_copy", &a2, Inputs { src: &b, aux: &b, depth: None }, &u, None);
        // Keep the two slots alternating.
        a = a2;
        let tmp = c.scratch("focus a", 0, [256, 112], WORK);
        c.enc.copy_texture_to_texture(a.as_image_copy(), tmp.as_image_copy(), gpu::Extent3d { width: 256, height: 112, depth_or_array_layers: 1 });
        a = tmp;
    }
    // 3. Depth table into alpha.
    let s = env_scissor(c);
    let with_alpha = c.scratch("focus c", 0, [256, 112], WORK);
    let mut u = Uniform::new().table(0, table);
    u.size = [256.0, 112.0, 256.0, 112.0];
    u.k = [2f32.powf(c.zbits), 0.0, 0.0, 0.0];
    u.m = [0.0, za_cache as f32, c.gs[0] as f32, c.gs[1] as f32];
    u.sc = [s[0] as f32, s[1] as f32, s[2].saturating_sub(1) as f32, s[3].saturating_sub(1) as f32];
    pass(c, "post focus alpha", "fs_focus_alpha", &with_alpha, Inputs { src: &a, aux: &a, depth: Some(&depth) }, &u, None);
    let mut blur = with_alpha;
    // 4. Scope.
    if scope {
        let out = c.scratch("focus c", 1, [256, 112], WORK);
        let mut u = Uniform::new();
        u.size = [256.0, 112.0, 256.0, 112.0];
        u.k = [n as f32, 0.0, 0.0, 0.0];
        for k in 0..n {
            u.vtx[k] = [f32::from_bits(fan[2 * k]), f32::from_bits(fan[2 * k + 1]), 0.0, 0.0];
        }
        pass(c, "post focus scope", "fs_focus_scope", &out, Inputs { src: &blur, aux: &blur, depth: None }, &u, None);
        blur = out;
    }
    // 5. Back over the frame.
    let rect = final_rect(c);
    let g = gs_per_px(c);
    let mut u = Uniform::new().color(color);
    u.size = [c.px[0] as f32, c.px[1] as f32, 256.0, 112.0];
    u.k = [g[0], g[1], 0.0, 0.0];
    let target = c.color.clone();
    pass(c, "post focus final", "fs_focus_final", &target, Inputs { src: &blur, aux: &frame, depth: None }, &u, Some(rect));
    true
}

/// Bloom glow and star glare step 1: the reduction with the level and
/// object tables, 256x112 ("page 120").
fn reduce_tables(c: &mut PostCtx, frame: &gpu::Texture, level: &[u32], object: &[u32]) -> gpu::Texture {
    let p120 = c.scratch("bloom 120", 0, [256, 112], WORK);
    let mut u = Uniform::new().table(0, level).table(1, object);
    u.size = [256.0, 112.0, c.gs[0] as f32, c.gs[1] as f32];
    u.m = [1.0, 0.0, 0.0, 0.0];
    pass(c, "post bloom reduce", "fs_bloom_reduce", &p120, Inputs { src: frame, aux: frame, depth: None }, &u, None);
    p120
}

fn bloom_glow(c: &mut PostCtx) -> bool {
    let x = c.draw.extra.clone();
    if x.len() < 4 + 512 || x[0] != 1 {
        return false;
    }
    let (feedback, detail, color) = (x[1], x[2], x[3]);
    let frame = c.frame_copy();

    // 1. Reduction with the two tables ("page 120").
    let p120 = reduce_tables(c, &frame, &x[4..260], &x[260..516]);

    // 2. Halved again without detail ("page 136").
    let (dw, dh) = if detail != 0 { (256u32, 112u32) } else { (128, 56) };
    let mut src = if detail != 0 {
        p120
    } else {
        let p136 = c.scratch("bloom 136", 0, [dw, dh], WORK);
        let mut u = Uniform::new();
        u.size = [dw as f32, dh as f32, 256.0, 112.0];
        u.k = [2.0, 2.0, 0.0, 0.0];
        pass(c, "post bloom half", "fs_copy", &p136, Inputs { src: &p120, aux: &p120, depth: None }, &u, None);
        p136
    };
    // Three buffers take turns: the source, the destination (whose old
    // content shows where a tap misses) and the step being drawn. "Page
    // 152", the first destination, keeps what it held last frame, as the
    // PS2's buffer does.
    let ext = gpu::Extent3d { width: dw, height: dh, depth_or_array_layers: 1 };
    let ring: Vec<gpu::Texture> = (0..3).map(|k| c.scratch("bloom ring", k | dw << 2, [dw, dh], WORK)).collect();
    let p152 = c.scratch("bloom 152", dw, [dw, dh], WORK);
    c.enc.copy_texture_to_texture(src.as_image_copy(), ring[0].as_image_copy(), ext);
    c.enc.copy_texture_to_texture(p152.as_image_copy(), ring[1].as_image_copy(), ext);
    let (mut s_i, mut d_i) = (0usize, 1usize);

    // 3. Feedback steps.
    for i in 0..feedback {
        let o_i = 3 - s_i - d_i;
        let mut u = Uniform::new().color(color);
        u.size = [dw as f32, dh as f32, dw as f32, dh as f32];
        u.k = [0.5 * (i + 1) as f32, 0.25 * (i + 1) as f32, 0.0, 0.0];
        let (sr, dr, or) = (ring[s_i].clone(), ring[d_i].clone(), ring[o_i].clone());
        pass(c, "post bloom step", "fs_bloom_step", &or, Inputs { src: &sr, aux: &dr, depth: None }, &u, None);
        // The step's buffer becomes the source, the old source the next
        // step's destination.
        d_i = s_i;
        s_i = o_i;
    }
    // Page 152 now holds the last even step's picture.
    if feedback > 0 {
        let last = if feedback & 1 == 1 { s_i } else { d_i };
        c.enc.copy_texture_to_texture(ring[last].as_image_copy(), p152.as_image_copy(), ext);
    }
    src = ring[s_i].clone();

    // 4. Added over the frame.
    let rect = final_rect(c);
    let g = gs_per_px(c);
    let mut u = Uniform::new().color(color);
    u.size = [c.px[0] as f32, c.px[1] as f32, dw as f32, dh as f32];
    u.k = [g[0], g[1], 1.0, 0.0];
    u.m = [0.0, 0.0, dw as f32, dh as f32];
    let target = c.color.clone();
    pass(c, "post bloom add", "fs_bloom_add", &target, Inputs { src: &src, aux: &frame, depth: None }, &u, Some(rect));
    true
}

fn star_glare(c: &mut PostCtx) -> bool {
    let x = c.draw.extra.clone();
    if x.len() < 5 + 512 || x[0] != 1 {
        return false;
    }
    let (detail, color, feedback, dirs) = (x[1], x[2], x[3] as usize, x[4] as usize);
    if x.len() < 5 + 512 + 2 * dirs + feedback {
        return false;
    }
    let shifts = &x[5 + 512..5 + 512 + 2 * dirs];
    let fixes = &x[5 + 512 + 2 * dirs..];
    let frame = c.frame_copy();

    // 1. Reduction with the two tables.
    let p120 = reduce_tables(c, &frame, &x[5..261], &x[261..517]);
    // 2. Halved across (and down without detail) ("page 136").
    let (dw, dh) = if detail != 0 { (128u32, 112u32) } else { (128, 56) };
    let p136 = c.scratch("star 136", 0, [dw, dh], WORK);
    let mut u = Uniform::new();
    u.size = [dw as f32, dh as f32, 256.0, 112.0];
    u.k = [2.0, if detail != 0 { 1.0 } else { 2.0 }, 0.0, 0.0];
    pass(c, "post bloom half", "fs_copy", &p136, Inputs { src: &p120, aux: &p120, depth: None }, &u, None);

    // 3. Per direction a streak, summed (page 120 cleared, `dw` wide).
    let sums: Vec<gpu::Texture> = (0..2).map(|k| c.scratch("star sum", k | dw << 1 | dh << 9, [dw, dh], WORK)).collect();
    {
        let v = sums[0].create_view(&Default::default());
        let _ = c.enc.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("post star clear"),
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view: &v,
                depth_slice: None,
                resolve_target: None,
                ops: gpu::Operations { load: gpu::LoadOp::Clear(gpu::Color::TRANSPARENT), store: gpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    let mut sum = 0usize;
    let steps: Vec<gpu::Texture> = (0..2).map(|k| c.scratch("star step", k | dw << 1 | dh << 9, [dw, dh], WORK)).collect();
    for d in 0..dirs {
        let (dx, dy) = (shifts[2 * d] as i32, shifts[2 * d + 1] as i32);
        let mut cur = p136.clone();
        for (i, &fix) in fixes.iter().enumerate().take(feedback) {
            let dm = 1i32 << i;
            let out = steps[i & 1].clone();
            let mut u = Uniform::new().color(color);
            u.size = [dw as f32, dh as f32, dw as f32, dh as f32];
            u.k = [dx.wrapping_mul(dm) as f32 / 16.0, dy.wrapping_mul(dm) as f32 / 16.0, fix as f32, 0.0];
            pass(c, "post star step", "fs_star_step", &out, Inputs { src: &cur, aux: &cur, depth: None }, &u, None);
            cur = out;
        }
        let next = sums[sum ^ 1].clone();
        let prev = sums[sum].clone();
        let mut u = Uniform::new();
        u.size = [dw as f32, dh as f32, dw as f32, dh as f32];
        pass(c, "post star sum", "fs_star_sum", &next, Inputs { src: &cur, aux: &prev, depth: None }, &u, None);
        sum ^= 1;
    }

    // 4. Added over the frame: the sum stretched over -1..511, -1..223.
    // (The last screen column blends texel 128 on the PS2, whatever the
    // page holds there; here it is the edge texel: up to ~20 steps on that
    // one column.)
    let rect = final_rect(c);
    let g = gs_per_px(c);
    let mut u = Uniform::new().color(color);
    u.size = [c.px[0] as f32, c.px[1] as f32, dw as f32, dh as f32];
    u.k = [g[0], g[1], 0.0, 1.0];
    u.m = [0.0, 0.0, dw as f32, dh as f32];
    let target = c.color.clone();
    let total = sums[sum].clone();
    pass(c, "post bloom add", "fs_bloom_add", &target, Inputs { src: &total, aux: &frame, depth: None }, &u, Some(rect));
    true
}

/// After image (`screfc_after_image` 0x2d8b40, `update_after_image`
/// 0x2d8a10): a motion trail.
///
/// 1. `reduction` filter 3: the half-size reduction, then one texel blur
///    (as a focus blur step).
/// 2. Scaled (`rgb * a / 128`) by the alpha CLUT at its own green (the
///    PS2 moves green into alpha with a 16-bit copy shifted 8 pixels), then
///    by the object-id CLUT at the frame's alpha (top-left pixel of each
///    block, rows clamped to the scissor), then by `c_rate` (modulate).
/// 3. From the second frame of the module on (`count`, read after
///    `update_after_image` counted this frame, is not 1), each channel adds last
///    frame's result times its `p_rate` byte (red 0, green 1, blue 2) / 128
///    (`attr` bit 4: replaced by it instead).
/// 4. The result is kept as next frame's trail (the PS2 keeps green, red
///    and blue as the alpha of three work pages, `rgb_to_alpha`). The GS
///    path's emulation of that PSMT8 channel move leaves green in the red
///    and blue pages, so with a red or blue `p_rate` it trails green there
///    (checked: native with that mistake copied matches it within 11
///    steps after 10 frames of trail); this pass keeps each channel's own.
/// 5. Added over the frame (UV 1 + x / 2) times `power` / 128.
fn after_image(c: &mut PostCtx) -> bool {
    let x = c.draw.extra.clone();
    if x.len() < 6 + 512 || x[0] != 1 {
        return false;
    }
    let (count, c_rate, p_rate, power, attr) = (x[1], x[2], x[3], x[4], x[5]);
    let frame = c.frame_copy();
    let ext = gpu::Extent3d { width: 256, height: 112, depth_or_array_layers: 1 };

    // 1. Reduction, filter 3.
    let a = reduce(c, "after a", &frame);
    let b = c.scratch("after b", 0, [256, 112], WORK);
    let mut u = Uniform::new();
    u.size = [256.0, 112.0, 256.0, 112.0];
    u.k = [1.0, 1.0, 0.0, 0.0];
    pass(c, "post after blur", "fs_copy", &b, Inputs { src: &a, aux: &a, depth: None }, &u, None);
    let r = c.scratch("after a", 1, [256, 112], WORK);
    u.k = [1.0, 1.0, 1.0, 1.0];
    pass(c, "post after blur", "fs_copy", &r, Inputs { src: &b, aux: &b, depth: None }, &u, None);

    // 2. The two tables and c_rate.
    let s = env_scissor(c);
    let m = c.scratch("after b", 1, [256, 112], WORK);
    let mut u = Uniform::new().table(0, &x[6..262]).table(1, &x[262..518]).color(c_rate & 0xff_ffff | 0x80 << 24);
    u.size = [256.0, 112.0, c.gs[0] as f32, c.gs[1] as f32];
    u.sc = [0.0, s[1] as f32, 511.0, s[3].saturating_sub(1) as f32];
    pass(c, "post after mask", "fs_after_mask", &m, Inputs { src: &frame, aux: &r, depth: None }, &u, None);

    // 3, 4. The trail.
    let trail = c.scratch("after trail", 0, [256, 112], WORK);
    let out = c.scratch("after a", 0, [256, 112], WORK);
    let mut u = Uniform::new().color(p_rate);
    u.k = [if count != 1 { 1.0 } else { 0.0 }, if attr & 16 != 0 { 1.0 } else { 0.0 }, 0.0, 0.0];
    u.size = [256.0, 112.0, 256.0, 112.0];
    pass(c, "post after trail", "fs_after_trail", &out, Inputs { src: &trail, aux: &m, depth: None }, &u, None);
    c.enc.copy_texture_to_texture(out.as_image_copy(), trail.as_image_copy(), ext);

    // 5. Added over the frame.
    let rect = final_rect(c);
    let g = gs_per_px(c);
    let mut u = Uniform::new().color(power << 24);
    u.size = [c.px[0] as f32, c.px[1] as f32, 256.0, 112.0];
    u.k = [g[0], g[1], 1.0, 0.0];
    u.m = [0.0, 0.0, 256.0, 112.0];
    let target = c.color.clone();
    pass(c, "post bloom add", "fs_bloom_add", &target, Inputs { src: &out, aux: &frame, depth: None }, &u, Some(rect));
    true
}
