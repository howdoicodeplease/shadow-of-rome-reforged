//! Native directional glow 7, light scattering 12, light glare 13 and lens
//! flare 14 (see `native_post`), from the game's own effect code
//! (`sor-sim` `gen/c_screfc.rs`).
//!
//! # Directional glow (`screfc_directional_glow` 0x2d5c30, per frame
//! `update_directional_glow` 0x2d5670)
//!
//! The PS2 builds it from GS tricks; natively each step is one pass over
//! small work buffers (GS units, see `post_glow.wgsl`):
//! 1. `reduction`: the 512x224 frame to 256x112, bilinear (a 2x2 box).
//! 2. A 16-bit copy shifted 8 pixels moves each pixel's green into the
//!    alpha byte, read back as an 8-bit index (PSMT8H) through the
//!    brightness CLUT (`make_clut` 0x2b9390 from `alpha`/`alpha_t`): the
//!    picture is scaled by `clut[green] / 128`. Then the frame's own alpha
//!    (the object id each draw tags it with) through the object CLUT
//!    (`make_clut` 0x2b9470 from `object_id`) scales it again and becomes
//!    its alpha.
//! 3. `detail` halvings (2x2 box each).
//! 4. `feedback` streak steps: the base copied into a buffer, the last
//!    step drawn over it stretched along the light (`st` rectangle from
//!    the light direction, `length`, `scale`), modulated by `color` and
//!    blended by its alpha; every other step one texel further.
//! 5. The result added over the frame, bilinear, times `lv / 128` (light
//!    level from `ambient`, `diffuse` and how much the light faces the
//!    camera), in the area of the effect scissor.
//!
//! The PS2's quirks are kept: the final pass reads buffer 120, so with an
//! odd `feedback` it shows the step before last.
//!
//! # Bloom glare (`screfc_bloom_glare` 0x2df810)
//!
//! Steps 1 and 2 as above (same tables, same code). Then:
//! 3. `detail` 0: one halving to 128x56; otherwise it stays 256x112.
//! 4. `feedback` star steps, ping-ponging two buffers: four sprites of the
//!    last step moved diagonally by (8, 4) sixteenths of a pixel more each
//!    step, modulated by `color`, the first replacing and the rest added.
//! 5. The last step added over the frame from texel (1, 1), times
//!    `color` alpha / 128, in the effect scissor.

use gpu::util::DeviceExt;

#[path = "post_glare.rs"]
pub(crate) mod glare;
#[path = "post_scatter.rs"]
pub(crate) mod scatter;

use crate::native_post::{PostCtx, FULLSCREEN_VS};

/// The effects drawn here, a bit per `SCREFC_ID_*`.
pub(crate) const IDS: u32 = 1 << DIRECTIONAL_GLOW
    | 1 << BLOOM_GLARE
    | 1 << scatter::LIGHT_SCATTERING
    | 1 << glare::LIGHT_GLARE | 1 << glare::LENS_FLARE;

const DIRECTIONAL_GLOW: u8 = 7;
const BLOOM_GLARE: u8 = 9;

/// Work buffers: GS units in a float format.
const WORK: gpu::TextureFormat = gpu::TextureFormat::Rgba16Float;

/// Draws the effect; false when it can't.
pub(crate) fn draw(c: &mut PostCtx) -> bool {
    let trace = sor_fast::env::var_os("SOR_POST_GLOW_TRACE").is_some();
    let ok = match c.draw.id() {
        DIRECTIONAL_GLOW => directional_glow(c, trace),
        BLOOM_GLARE => bloom_glare(c, trace),
        scatter::LIGHT_SCATTERING => scatter::draw(c),
        glare::LIGHT_GLARE | glare::LENS_FLARE => glare::draw(c),
        _ => false,
    };
    ok
}

/// `classSCREFC::calc_2n`: log2 of the power of two that holds `v`.
fn calc_2n(v: u32) -> u32 {
    let mut n = 0;
    while n < 11 && (1u32 << n) < v {
        n += 1;
    }
    n
}

/// `make_clut` 0x2b9390: alpha by index, interpolated between the
/// `num` (index, alpha) pairs `t[j]`, `a[j]` (integer steps of 1/128).
pub(crate) fn make_level_clut(a: &[u8], t: &[u8], num: usize) -> Option<[u8; 256]> {
    if num < 2 {
        return None;
    }
    let mut out = [0u8; 256];
    for (i, o) in out.iter_mut().enumerate() {
        let i = i as i32;
        let mut v = 0i32;
        for j in 0..num.min(16) {
            if i <= t[j] as i32 {
                let prev = j.saturating_sub(1);
                let tp = t[prev] as i32;
                let rate = if i == tp { 0 } else { (i - tp) * 128 / (t[j] as i32 - tp) };
                v = a[prev] as i32 + ((rate * (a[j] as i32 - a[prev] as i32)) >> 7);
                break;
            }
        }
        *o = v as u8;
    }
    Some(out)
}

/// `make_clut` 0x2b9470: alpha by frame alpha tag (object id). Entry 247
/// is left unwritten by the game (stack garbage); 0 here.
fn make_object_clut(id: &[u8]) -> [u8; 256] {
    let mut out = [0u8; 256];
    for o in out.iter_mut().take(129) {
        *o = id[6];
    }
    for (k, o) in out[248..].iter_mut().enumerate() {
        *o = id[k];
    }
    for i in 60..=118 {
        out[i | 128] = id[8];
    }
    for i in 1..=59 {
        out[i | 128] = id[9];
    }
    out
}

/// `sceVu0ApplyMatrix`: `m` (column-major, as in memory) times `v`.
fn apply(m: &[f32; 16], v: [f32; 4]) -> [f32; 4] {
    let mut o = [0f32; 4];
    for (i, oi) in o.iter_mut().enumerate() {
        *oi = m[i] * v[0] + m[4 + i] * v[1] + m[8 + i] * v[2] + m[12 + i] * v[3];
    }
    o
}

/// `sceVu0Normalize` (x, y, z; w kept).
fn normalize(v: [f32; 4]) -> [f32; 4] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l == 0.0 {
        return v;
    }
    [v[0] / l, v[1] / l, v[2] / l, v[3]]
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    size: [f32; 4],
    st: [f32; 4],
    color: [f32; 4],
    k: [f32; 4],
    tab: [[u32; 4]; 128],
}

impl Uniform {
    fn new() -> Self {
        bytemuck::Zeroable::zeroed()
    }
    fn tables(mut self, a: &[u8; 256], b: &[u8; 256]) -> Self {
        for i in 0..256 {
            self.tab[i / 4][i % 4] = a[i] as u32;
            self.tab[64 + i / 4][i % 4] = b[i] as u32;
        }
        self
    }
}

pub(crate) const SHADER: &str = include_str!("post_glow.wgsl");

fn pipe(c: &mut PostCtx, key: &'static str, fs: &'static str, format: gpu::TextureFormat) -> gpu::RenderPipeline {
    c.pipeline(key, |d| {
        let src = format!("{}\n{FULLSCREEN_VS}\n{SHADER}", crate::native_post::hd_prelude());
        let module = d.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("post glow"),
            source: gpu::ShaderSource::Wgsl(src.into()),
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
        let bgl = d.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("post glow"),
            entries: &[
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
            ],
        });
        let layout = d.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
            label: Some("post glow"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        // Only colour into the frame: its alpha (object tags) stays.
        let write_mask = if format == crate::TARGET_FORMAT && fs == "fs_glow_add" { gpu::ColorWrites::COLOR } else { gpu::ColorWrites::ALL };
        {
            d.create_render_pipeline(&gpu::RenderPipelineDescriptor {
                label: Some(key),
                layout: Some(&layout),
                vertex: gpu::VertexState {
                    module: &module,
                    entry_point: Some("fullscreen_vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(gpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    targets: &[Some(gpu::ColorTargetState { format, blend: None, write_mask })],
                    compilation_options: Default::default(),
                }),
                primitive: gpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: gpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        }
    })
}

/// One full-screen pass of `fs` into `dst` (whole texture, or `rect` in
/// its pixels), sampling `src` (bilinear or not) with `aux` as the second
/// texture.
#[allow(clippy::too_many_arguments)]
fn pass(
    c: &mut PostCtx,
    key: &'static str,
    fs: &'static str,
    dst: &gpu::Texture,
    src: &gpu::Texture,
    linear: bool,
    aux: &gpu::Texture,
    u: &Uniform,
    rect: Option<[u32; 4]>,
) {
    let p = pipe(c, key, fs, dst.format());
    let smp = c.sampler(linear);
    let buf = c.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
        label: Some("post glow uniform"),
        contents: bytemuck::bytes_of(u),
        usage: gpu::BufferUsages::UNIFORM,
    });
    let sv = src.create_view(&Default::default());
    let av = aux.create_view(&Default::default());
    let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
        label: Some(key),
        layout: &p.get_bind_group_layout(0),
        entries: &[
            gpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
            gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(&sv) },
            gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::Sampler(&smp) },
            gpu::BindGroupEntry { binding: 3, resource: gpu::BindingResource::TextureView(&av) },
        ],
    });
    let dv = dst.create_view(&Default::default());
    let r = rect.unwrap_or([0, 0, dst.width(), dst.height()]);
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
    drop(pass);
}

/// `SCREFC_DIRECTIONAL_GLOW` offsets.
mod dg {
    pub const COLOR: usize = 0x20;
    pub const FEEDBACK: usize = 0x24;
    pub const DETAIL: usize = 0x28;
    pub const LENGTH: usize = 0x2c;
    pub const SCALE: usize = 0x30;
    pub const DIFFUSE: usize = 0x34;
    pub const AMBIENT: usize = 0x35;
    pub const ALPHA: usize = 0x38;
    pub const ALPHA_T: usize = 0x48;
    pub const ALPHA_NUM: usize = 0x58;
    pub const OBJECT_ID: usize = 0x5c;
    pub const TDIR: usize = 0x70;
    /// The matrix `update_directional_glow` turns the direction with.
    pub const VIEW: u32 = 0x4d39b0;
    /// `classSCREFC::mEnv` scissor: top, bottom, right.
    pub const SCISSOR_T: u32 = 0x78b4 + 0xc;
    pub const SCISSOR_B: u32 = 0x78b4 + 0x10;
    pub const SCISSOR_R: u32 = 0x78b4 + 0x14;
}

fn directional_glow(c: &mut PostCtx, trace: bool) -> bool {
    let d = c.draw;
    let Some(view) = d.env.matrix(dg::VIEW) else { return false };
    if d.wk.len() < 0x80 {
        return false;
    }
    let feedback = d.u32(dg::FEEDBACK).min(64);
    let detail = d.u32(dg::DETAIL).min(6);
    let wk = &d.wk;
    let num = d.u32(dg::ALPHA_NUM) as usize;
    // Fewer than two points: the game uploads whatever was in its CLUT
    // buffer; treat it as no glow.
    let Some(level) = make_level_clut(&wk[dg::ALPHA..dg::ALPHA + 16], &wk[dg::ALPHA_T..dg::ALPHA_T + 16], num) else {
        return true;
    };
    let objects = make_object_clut(&wk[dg::OBJECT_ID..dg::OBJECT_ID + 10]);

    // `update_directional_glow`: the light direction in view space.
    let tdir = [d.f32(dg::TDIR), d.f32(dg::TDIR + 4), d.f32(dg::TDIR + 8), d.f32(dg::TDIR + 12)];
    let v = normalize(apply(&view, tdir));
    let mut dot = v[2];
    let flat = normalize([v[0], 0.0, v[2], v[3]]);
    let dx = flat[2] * (v[2] * v[2] + v[0] * v[0]).sqrt();
    let length = d.u32(dg::LENGTH) as f32;
    let scale = d.i32(dg::SCALE) as f32;
    let st = (v[1] * length + scale * dot) / 5000.0;
    let sb = (v[1] * length - scale * dot) / 5000.0;
    let sl = (v[0] * length + scale * dx) / 5000.0;
    let sr = (v[0] * length - scale * dx) / 5000.0;
    if dot < 0.0 {
        dot = 0.0;
    }
    let lv = (d.u8(dg::AMBIENT) as u32 + (dot * d.u8(dg::DIFFUSE) as f32) as u32).min(255);
    let color = d.u32(dg::COLOR).to_le_bytes();
    if trace {
        eprintln!(
            "glow7 f{}: feedback {feedback} detail {detail} lv {lv} color {color:?} st [{sl:.4} {st:.4} {sr:.4} {sb:.4}] num {num} level[0,64,128,192,255] {:?} obj {:?}",
            c.frame,
            [level[0], level[64], level[128], level[192], level[255]],
            &wk[dg::OBJECT_ID..dg::OBJECT_ID + 10]
        );
    }

    // 1. Reduction + tables, 256x112, from the frame's 512x224 corner.
    let gs = c.gs;
    let (mut dw, mut dh) = (256u32, 112u32);
    let frame_copy = c.frame_copy();
    let a = c.scratch("glow a", 0, [dw, dh], WORK);
    let mut u = Uniform::new().tables(&level, &objects);
    u.k = [0.0, 512.0 / gs[0] as f32, 224.0 / gs[1] as f32, 0.0];
    u.size = [dw as f32, dh as f32, gs[0] as f32, gs[1] as f32];
    pass(c, "post glow reduce", "fs_glow_reduce", &a, &frame_copy, true, &frame_copy, &u, None);

    // 2. Halvings.
    let mut cur = a;
    for k in 0..detail {
        let (nw, nh) = ((dw / 2).max(1), (dh / 2).max(1));
        let t = c.scratch("glow half", k, [nw, nh], WORK);
        let mut u = Uniform::new();
        u.size = [nw as f32, nh as f32, dw as f32, dh as f32];
        pass(c, "post glow half", "fs_glow_half", &t, &cur, true, &cur, &u, None);
        cur = t;
        dw = nw;
        dh = nh;
    }
    let base = cur;

    // 3. Streak steps. T is normalised to the power-of-two height the GS
    // was given (`mh` = 224 / 256 of it is the picture).
    let mh = 224.0 / (1u32 << calc_2n(224)) as f32;
    let ty = (1u32 << calc_2n(dh)) as f32 / dh as f32;
    let mut last: [Option<gpu::Texture>; 2] = [None, None];
    let mut prev = base.clone();
    for i in 0..feedback {
        let flip = (i & 1) as f32;
        let os = flip / dw as f32;
        let ot = mh * (flip / dh as f32);
        let (s0, t0, s1, t1) = (sl + os, st + ot, 1.0 + sr + os, ot + mh + sb * mh);
        let out = c.scratch("glow step", i & 1, [dw, dh], WORK);
        let mut u = Uniform::new();
        u.size = [dw as f32, dh as f32, dw as f32, dh as f32];
        u.st = [s0, t0 * ty, s1, t1 * ty];
        u.color = [color[0] as f32, color[1] as f32, color[2] as f32, color[3] as f32];
        pass(c, "post glow feedback", "fs_glow_feedback", &out, &prev, true, &base, &u, None);
        last[(i & 1) as usize] = Some(out.clone());
        prev = out;
    }
    // The final pass reads buffer 120, which even steps never write: the
    // last step when `feedback` is even, the one before when it is odd,
    // the base for one step.
    let glow = last[1].clone().unwrap_or(base.clone());

    // 4. Add over the frame within the effect's scissor.
    let top = d.env.screfc_u32(dg::SCISSOR_T).min(gs[1]);
    let bottom = d.env.screfc_u32(dg::SCISSOR_B).min(gs[1]);
    let right = (d.env.screfc_u32(dg::SCISSOR_R).min(gs[0]) >> 5) << 5;
    if trace {
        eprintln!("glow7: scissor t {top} b {bottom} r {right}, gs {gs:?} px {:?}", c.px);
    }
    if bottom <= top || right == 0 {
        return true;
    }
    let sx = c.px[0] as f32 / gs[0] as f32;
    let sy = c.px[1] as f32 / gs[1] as f32;
    let rect = [
        0,
        ((top as f32 * sy) as u32).min(c.px[1]),
        ((right as f32 * sx) as u32).min(c.px[0]),
        ((bottom as f32 * sy) as u32).min(c.px[1]),
    ];
    if rect[3] <= rect[1] || rect[2] == 0 {
        return true;
    }
    let mut u = Uniform::new();
    // The glow covers the 512x224 corner.
    u.k = [lv as f32, gs[0] as f32 / 512.0, gs[1] as f32 / 224.0, 0.0];
    u.size = [c.px[0] as f32, c.px[1] as f32, dw as f32, dh as f32];
    let color_tex = c.color.clone();
    pass(c, "post glow add", "fs_glow_add", &color_tex, &glow, true, &frame_copy, &u, Some(rect));
    true
}

/// `SCREFC_BLOOM_GLARE` offsets.
mod bg {
    pub const COLOR: usize = 0x10;
    pub const ALPHA: usize = 0x14;
    pub const ALPHA_T: usize = 0x24;
    pub const ALPHA_NUM: usize = 0x34;
    pub const FEEDBACK: usize = 0x3c;
    pub const DETAIL: usize = 0x40;
    pub const OBJECT_ID: usize = 0x44;
}

fn bloom_glare(c: &mut PostCtx, trace: bool) -> bool {
    let d = c.draw;
    if d.wk.len() < bg::OBJECT_ID + 10 {
        return false;
    }
    let feedback = d.u32(bg::FEEDBACK).min(64);
    let detail = d.u32(bg::DETAIL) != 0;
    let wk = &d.wk;
    let num = d.u32(bg::ALPHA_NUM) as usize;
    let Some(level) = make_level_clut(&wk[bg::ALPHA..bg::ALPHA + 16], &wk[bg::ALPHA_T..bg::ALPHA_T + 16], num) else {
        return true;
    };
    let objects = make_object_clut(&wk[bg::OBJECT_ID..bg::OBJECT_ID + 10]);
    let color = d.u32(bg::COLOR).to_le_bytes();
    if trace {
        eprintln!(
            "glare9 f{}: feedback {feedback} detail {detail} color {color:?} num {num} level[0,64,128,192,255] {:?} obj {:?}",
            c.frame,
            [level[0], level[64], level[128], level[192], level[255]],
            &wk[bg::OBJECT_ID..bg::OBJECT_ID + 10]
        );
    }

    // 1. Reduction + tables, 256x112, from the frame's 512x224 corner.
    let gs = c.gs;
    let frame_copy = c.frame_copy();
    let a = c.scratch("bloom a", 0, [256, 112], WORK);
    let mut u = Uniform::new().tables(&level, &objects);
    u.k = [0.0, 512.0 / gs[0] as f32, 224.0 / gs[1] as f32, 0.0];
    u.size = [256.0, 112.0, gs[0] as f32, gs[1] as f32];
    pass(c, "post glow reduce", "fs_glow_reduce", &a, &frame_copy, true, &frame_copy, &u, None);

    // 2. Without `detail`, one halving.
    let (dw, dh) = if detail { (256u32, 112u32) } else { (128, 56) };
    let base = if detail {
        a
    } else {
        let t = c.scratch("bloom half", 0, [dw, dh], WORK);
        let mut u = Uniform::new();
        u.size = [dw as f32, dh as f32, 256.0, 112.0];
        pass(c, "post bloom half", "fs_bloom_half", &t, &a, true, &a, &u, None);
        t
    };

    // 3. Star steps. Step i writes the buffer step i - 2 wrote (step 1:
    // the base's), which keeps where its sprites don't reach.
    let kx = (dw as f32 * 16.0 + 1.0) / (dw as f32 * 16.0);
    let ky = (dh as f32 * 16.0 + 1.0) / (dh as f32 * 16.0);
    let mut outs: Vec<gpu::Texture> = Vec::new();
    for i in 0..feedback {
        let src = outs.last().cloned().unwrap_or(base.clone());
        let old = match i {
            0 => src.clone(),
            1 => base.clone(),
            _ => outs[i as usize - 2].clone(),
        };
        let out = c.scratch("bloom step", i % 3, [dw, dh], WORK);
        let mut u = Uniform::new();
        u.size = [dw as f32, dh as f32, dw as f32, dh as f32];
        let (dx, dy) = ((8 + 8 * i) as f32 / 16.0, (4 + 4 * i) as f32 / 16.0);
        u.st = [dx, dy, kx, ky];
        u.color = [color[0] as f32, color[1] as f32, color[2] as f32, color[3] as f32];
        pass(c, "post bloom star", "fs_bloom_star", &out, &src, true, &old, &u, None);
        outs.push(out);
    }
    let glow = outs.last().cloned().unwrap_or(base);

    // 4. Add over the frame within the effect's scissor, from texel (1, 1).
    let top = d.env.screfc_u32(dg::SCISSOR_T).min(gs[1]);
    let bottom = d.env.screfc_u32(dg::SCISSOR_B).min(gs[1]);
    let right = (d.env.screfc_u32(dg::SCISSOR_R).min(gs[0]) >> 5) << 5;
    if bottom <= top || right == 0 {
        return true;
    }
    let sx = c.px[0] as f32 / gs[0] as f32;
    let sy = c.px[1] as f32 / gs[1] as f32;
    let rect = [
        0,
        ((top as f32 * sy) as u32).min(c.px[1]),
        ((right as f32 * sx) as u32).min(c.px[0]),
        ((bottom as f32 * sy) as u32).min(c.px[1]),
    ];
    if trace {
        eprintln!("glare9: scissor t {top} b {bottom} r {right}, gs {gs:?} px {:?} rect {rect:?} {dw}x{dh}", c.px);
    }
    if rect[3] <= rect[1] || rect[2] == 0 {
        return true;
    }
    let mut u = Uniform::new();
    u.k = [color[3] as f32, gs[0] as f32 / 512.0, gs[1] as f32 / 224.0, 0.0];
    u.size = [c.px[0] as f32, c.px[1] as f32, dw as f32, dh as f32];
    u.st = [1.0 / dw as f32, 1.0 / dh as f32, 0.0, 0.0];
    let color_tex = c.color.clone();
    pass(c, "post glow add", "fs_glow_add", &color_tex, &glow, true, &frame_copy, &u, Some(rect));
    true
}
