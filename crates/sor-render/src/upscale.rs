//! Upscaling: the 3D drawn below the output resolution and brought up to
//! it by DLSS Super Resolution, AMD FSR 4/3.1, Intel XeSS (all in `taa`'s
//! vendor resolve) or the built-in FSR 1 (EASU + sharpening).
//!
//! The render scale (`Settings::render_ratio`) drops only while an
//! upscaler is on and 3D is shown; menus and movies stay native. Every
//! frame buffer is drawn at the lower scale. At the display copy
//! (`native_frame`) the upscaler turns the copied rectangle of the
//! finished frame into an output-size picture, kept here with where it
//! sits in the displayed buffer. `present` then reads that picture in
//! place of the displayed buffer, and the HUD layer (`ui_layer`, drawn at
//! the render scale) is brought up to the same size with a bicubic filter.
//! The low-resolution copy into the displayed buffer still happens, for
//! effects that read the last frame.

use super::{Renderer, TARGET_FORMAT};

/// The finished upscaled picture of a frame.
pub(crate) struct Upscaled {
    /// Displayed buffer (target key) the copy wrote.
    pub dst: u32,
    pub tex: gpu::Texture,
    pub view: gpu::TextureView,
    /// Where the picture's top-left sits in `dst`, in render pixels.
    pub origin: [f32; 2],
    /// Output pixels per render pixel.
    pub k: [f32; 2],
    /// Sharpening `tex` still needs (0: none): done while it is shown.
    pub sharpen: f32,
    /// `tex` is still Ray Reconstruction's linear light.
    pub linear: bool,
    pub frame: u64,
}

/// What one display copy upscales.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Plan {
    pub dst: u32,
    /// Copied rectangle in the source buffer, render pixels.
    pub base: [u32; 2],
    pub render: [u32; 2],
    /// Output size.
    pub out: [u32; 2],
    pub origin: [f32; 2],
    pub k: [f32; 2],
}

/// A display copy: destination buffer, its rectangle (GS pixels
/// x0,y0,x1,y1) and the source's top-left (GS pixels).
#[derive(Debug, Clone, Copy)]
pub(crate) struct CopyRegion {
    pub dst: u32,
    pub rect: [u32; 4],
    pub src: [u32; 2],
}

#[derive(Default)]
pub(crate) struct UpState {
    pub result: Option<Upscaled>,
    /// The last upscaled display copy: the source's texture size, what was
    /// upscaled, and the renderer frame (`Renderer::rr_up_now`).
    pub last: Option<((u32, u32), Plan, u64)>,
    easu: Option<gpu::RenderPipeline>,
    blit: Option<(gpu::RenderPipeline, gpu::Sampler)>,
    hi: Option<(gpu::Texture, gpu::TextureView)>,
    /// The renderer frame `hi` was last drawn in.
    hi_used: u64,
    /// Ray Reconstruction's linear result as display values, for the
    /// passes apart (`upscale_finish`).
    shown: Option<(gpu::Texture, gpu::TextureView)>,
    ui_hi: Option<(gpu::Texture, gpu::TextureView)>,
    /// The HUD layer with its floor and ceiling (`sor_ui`).
    blit_bounds: Option<gpu::RenderPipeline>,
    floor_hi: Option<(gpu::Texture, gpu::TextureView)>,
    ceiling_hi: Option<(gpu::Texture, gpu::TextureView)>,
    ui_idle: Idle,
    bounds_idle: Idle,
}

impl UpState {
    /// Frees FSR 1's picture once unused for a while: only the first frames
    /// of an area need it when DLSS upscales the rest.
    /// The HUD's pictures at the output size go the same way ([`Idle`]).
    pub(crate) fn drop_idle(&mut self, frame: u64) {
        if self.hi_used + 600 < frame {
            self.hi = None;
        }
        if self.ui_idle.over() {
            self.ui_hi = None;
        }
        if self.bounds_idle.over() {
            self.floor_hi = None;
            self.ceiling_hi = None;
        }
    }
}

/// Counts frames a full-size picture goes unused, to free it. The pictures
/// between the last passes are drawn only while [`one_show`] cannot do them in
/// one (a crosshair, photo mode, headings with a dark rim), and at 4K hold 64
/// MB each. Half a minute: they are not made again and again in a fight.
/// `SOR_PASS_PICTURES_KEEP=1`: they stay.
#[derive(Default)]
pub(crate) struct Idle(u32);

impl Idle {
    /// Of [`Idle::over`]'s calls, one every `IDLE_DROP_EVERY` frames.
    const CALLS: u32 = 225;

    pub fn used(&mut self) {
        self.0 = 0;
    }

    /// Called every `IDLE_DROP_EVERY` frames: whether to free it now.
    pub fn over(&mut self) -> bool {
        static KEEP: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        self.0 = self.0.saturating_add(1);
        self.0 == Self::CALLS && !*KEEP.get_or_init(|| std::env::var("SOR_PASS_PICTURES_KEEP").is_ok_and(|v| v.trim() == "1"))
    }
}

/// The upscaled picture and HUD layer for `present`.
pub(crate) struct PresentUp {
    pub tex: gpu::Texture,
    pub view: gpu::TextureView,
    /// The HUD layer: at its own size until `finished`, then at `tex`'s.
    pub ui: gpu::TextureView,
    /// The layer's floor and ceiling at the same size, when it needs them
    /// (`sor_ui::UiRenderer::bounds`).
    pub bounds: Option<(gpu::TextureView, gpu::TextureView)>,
    pub origin: [f32; 2],
    pub k: [f32; 2],
    /// HUD layer pixels per pixel of `tex`, and where `tex` starts in it.
    pub hud_step: [f32; 2],
    pub hud_origin: [f32; 2],
    /// Sharpening `tex` still needs (0: none).
    pub sharpen: f32,
    /// `tex` is still Ray Reconstruction's linear light.
    pub linear: bool,
    pub finished: bool,
}

/// Sharpening, tone mapping, HUD and display signal of an upscaled picture
/// in one full-size pass (`photo::Tonemap::show`). `SOR_ONE_SHOW=0`: a pass
/// and a full-size picture each, as before.
pub(crate) fn one_show() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_ONE_SHOW").map_or(true, |v| v.trim() != "0"))
}

fn target(device: &gpu::Device, label: &str, size: [u32; 2], storage: bool) -> (gpu::Texture, gpu::TextureView) {
    let mut usage = gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_SRC;
    usage |= if storage { gpu::TextureUsages::STORAGE_BINDING } else { gpu::TextureUsages::RENDER_ATTACHMENT };
    let tex = device.create_texture(&gpu::TextureDescriptor {
        label: Some(label),
        size: gpu::Extent3d { width: size[0].max(1), height: size[1].max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: gpu::TextureDimension::D2,
        format: TARGET_FORMAT,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = tex.create_view(&Default::default());
    (tex, view)
}

/// A texture of `size`, kept in `slot` while the size holds.
pub(crate) fn keep(device: &gpu::Device, slot: &mut Option<(gpu::Texture, gpu::TextureView)>, label: &str, size: [u32; 2], storage: bool) -> (gpu::Texture, gpu::TextureView) {
    if slot.as_ref().is_none_or(|(t, _)| t.width() != size[0] || t.height() != size[1]) {
        *slot = Some(target(device, label, size, storage));
    }
    slot.clone().expect("made above")
}

fn pipeline(device: &gpu::Device, label: &str, src: &str) -> gpu::RenderPipeline {
    pipeline_to(device, label, src, 1)
}

/// `pipeline` with `n` targets.
fn pipeline_to(device: &gpu::Device, label: &str, src: &str, n: usize) -> gpu::RenderPipeline {
    let to = Some(gpu::ColorTargetState { format: TARGET_FORMAT, blend: None, write_mask: gpu::ColorWrites::ALL });
    let targets = vec![to; n];
    let module = device.create_shader_module(gpu::ShaderModuleDescriptor { label: Some(label), source: gpu::ShaderSource::Wgsl(src.into()) });
    device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: None,
        vertex: gpu::VertexState { module: &module, entry_point: Some("vs"), buffers: &[], compilation_options: Default::default() },
        fragment: Some(gpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            targets: &targets,
            compilation_options: Default::default(),
        }),
        primitive: gpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: gpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn draw(enc: &mut gpu::CommandEncoder, label: &str, pipe: &gpu::RenderPipeline, bind: &gpu::BindGroup, dst: &gpu::TextureView) {
    draw_to(enc, label, pipe, bind, &[dst]);
}

fn draw_to(enc: &mut gpu::CommandEncoder, label: &str, pipe: &gpu::RenderPipeline, bind: &gpu::BindGroup, dst: &[&gpu::TextureView]) {
    let to: Vec<_> = dst
        .iter()
        .map(|&view| {
            Some(gpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: gpu::Operations { load: gpu::LoadOp::Clear(gpu::Color::TRANSPARENT), store: gpu::StoreOp::Store },
            })
        })
        .collect();
    let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &to,
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipe);
    pass.set_bind_group(0, bind, &[]);
    pass.draw(0..3, 0..1);
}

fn uniforms(device: &gpu::Device, v: &[f32; 8]) -> gpu::Buffer {
    gpu::util::DeviceExt::create_buffer_init(
        device,
        &gpu::util::BufferInitDescriptor { label: Some("upscale"), contents: bytemuck::cast_slice(v), usage: gpu::BufferUsages::UNIFORM },
    )
}

/// FSR 1 EASU (edge-adaptive spatial upsampling), after AMD's
/// ffx_fsr1.h (MIT): 12 taps, a direction and length from the luma of the
/// four nearest 2x2 quads, a stretched Lanczos-like kernel along the edge,
/// clamped to the nearest four (no ringing).
const EASU: &str = r#"
struct U {
    base: vec2<f32>,
    size: vec2<f32>,
    // render pixels per output pixel
    step: vec2<f32>,
    _p: vec2<f32>,
}
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var src: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn tap(p: vec2<i32>) -> vec4<f32> {
    let lo = vec2<i32>(u.base);
    let hi = lo + vec2<i32>(u.size) - 1;
    return textureLoad(src, clamp(p + lo, lo, hi), 0);
}

fn luma(c: vec4<f32>) -> f32 {
    return c.b * 0.5 + c.r * 0.5 + c.g;
}

struct Acc {
    dir: vec2<f32>,
    len: f32,
}

fn set_f(a: Acc, w: f32, la: f32, lb: f32, lc: f32, ld: f32, le: f32) -> Acc {
    var o = a;
    let dc = ld - lc;
    let cb = lc - lb;
    var lx = max(abs(dc), abs(cb));
    lx = 1.0 / max(lx, 1e-5);
    let dx = ld - lb;
    o.dir.x = o.dir.x + dx * w;
    lx = clamp(abs(dx) * lx, 0.0, 1.0);
    lx = lx * lx;
    o.len = o.len + lx * w;
    let ec = le - lc;
    let ca = lc - la;
    var ly = max(abs(ec), abs(ca));
    ly = 1.0 / max(ly, 1e-5);
    let dy = le - la;
    o.dir.y = o.dir.y + dy * w;
    ly = clamp(abs(dy) * ly, 0.0, 1.0);
    ly = ly * ly;
    o.len = o.len + ly * w;
    return o;
}

struct Sum {
    c: vec3<f32>,
    w: f32,
}

fn tap_w(s: Sum, off: vec2<f32>, dir: vec2<f32>, len: vec2<f32>, lob: f32, clp: f32, c: vec3<f32>) -> Sum {
    var v = vec2<f32>(off.x * dir.x + off.y * dir.y, off.x * (-dir.y) + off.y * dir.x);
    v = v * len;
    let d2 = min(v.x * v.x + v.y * v.y, clp);
    var wb = 0.4 * d2 - 1.0;
    var wa = lob * d2 - 1.0;
    wb = wb * wb;
    wa = wa * wa;
    wb = 1.5625 * wb - 0.5625;
    let w = wb * wa;
    return Sum(s.c + c * w, s.w + w);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let pp = pos.xy * u.step - 0.5;
    let fp = floor(pp);
    let f = pp - fp;
    let ip = vec2<i32>(fp);
    let b = tap(ip + vec2<i32>(0, -1));
    let c = tap(ip + vec2<i32>(1, -1));
    let e = tap(ip + vec2<i32>(-1, 0));
    let ff = tap(ip + vec2<i32>(0, 0));
    let g = tap(ip + vec2<i32>(1, 0));
    let h = tap(ip + vec2<i32>(2, 0));
    let i = tap(ip + vec2<i32>(-1, 1));
    let j = tap(ip + vec2<i32>(0, 1));
    let k = tap(ip + vec2<i32>(1, 1));
    let l = tap(ip + vec2<i32>(2, 1));
    let n = tap(ip + vec2<i32>(0, 2));
    let o = tap(ip + vec2<i32>(1, 2));
    let bl = luma(b); let cl = luma(c); let el = luma(e); let fl = luma(ff);
    let gl = luma(g); let hl = luma(h); let il = luma(i); let jl = luma(j);
    let kl = luma(k); let ll = luma(l); let nl = luma(n); let ol = luma(o);
    var a = Acc(vec2<f32>(0.0), 0.0);
    a = set_f(a, (1.0 - f.x) * (1.0 - f.y), bl, el, fl, gl, jl);
    a = set_f(a, f.x * (1.0 - f.y), cl, fl, gl, hl, kl);
    a = set_f(a, (1.0 - f.x) * f.y, fl, il, jl, kl, nl);
    a = set_f(a, f.x * f.y, gl, jl, kl, ll, ol);
    var dir = a.dir;
    let dir2 = dir * dir;
    var dr = dir2.x + dir2.y;
    let zro = dr < 1.0 / 32768.0;
    dr = select(inverseSqrt(max(dr, 1e-12)), 1.0, zro);
    dir.x = select(dir.x, 1.0, zro);
    dir = dir * dr;
    var len = a.len * 0.5;
    len = len * len;
    let stretch = (dir.x * dir.x + dir.y * dir.y) / max(abs(dir.x), abs(dir.y));
    let len2 = vec2<f32>(1.0 + (stretch - 1.0) * len, 1.0 - 0.5 * len);
    let lob = 0.5 + ((1.0 / 4.0 - 0.04) - 0.5) * len;
    let clp = 1.0 / lob;
    var s = Sum(vec3<f32>(0.0), 0.0);
    s = tap_w(s, vec2<f32>(0.0, -1.0) - f, dir, len2, lob, clp, b.rgb);
    s = tap_w(s, vec2<f32>(1.0, -1.0) - f, dir, len2, lob, clp, c.rgb);
    s = tap_w(s, vec2<f32>(-1.0, 1.0) - f, dir, len2, lob, clp, i.rgb);
    s = tap_w(s, vec2<f32>(0.0, 1.0) - f, dir, len2, lob, clp, j.rgb);
    s = tap_w(s, vec2<f32>(0.0, 0.0) - f, dir, len2, lob, clp, ff.rgb);
    s = tap_w(s, vec2<f32>(-1.0, 0.0) - f, dir, len2, lob, clp, e.rgb);
    s = tap_w(s, vec2<f32>(1.0, 1.0) - f, dir, len2, lob, clp, k.rgb);
    s = tap_w(s, vec2<f32>(2.0, 1.0) - f, dir, len2, lob, clp, l.rgb);
    s = tap_w(s, vec2<f32>(2.0, 0.0) - f, dir, len2, lob, clp, h.rgb);
    s = tap_w(s, vec2<f32>(1.0, 0.0) - f, dir, len2, lob, clp, g.rgb);
    s = tap_w(s, vec2<f32>(1.0, 2.0) - f, dir, len2, lob, clp, o.rgb);
    s = tap_w(s, vec2<f32>(0.0, 2.0) - f, dir, len2, lob, clp, n.rgb);
    let mn = min(min(ff.rgb, g.rgb), min(j.rgb, k.rgb));
    let mx = max(max(ff.rgb, g.rgb), max(j.rgb, k.rgb));
    let rgb = clamp(s.c / max(s.w, 1e-5), mn, mx);
    // Alpha: the nearest texel's.
    let near = select(select(ff, g, f.x >= 0.5), select(j, k, f.x >= 0.5), f.y >= 0.5);
    return vec4<f32>(rgb, near.a);
}
"#;

/// The HUD layer at the upscaled picture's size: bicubic (Catmull-Rom)
/// from the render-scale layer, premultiplied as it is stored.
const BLIT: &str = r#"
struct U {
    // render pixels per output pixel
    step: vec2<f32>,
    origin: vec2<f32>,
    inv: vec2<f32>,
    _p: vec2<f32>,
}
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn s(p: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(src, smp, p * u.inv, 0.0);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = pos.xy * u.step + u.origin;
    let c = floor(p - 0.5) + 0.5;
    let f = p - c;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let o12 = c + w2 / w12;
    let o0 = c - 1.0;
    let o3 = c + 2.0;
    var r = s(vec2<f32>(o12.x, o0.y)) * w12.x * w0.y
        + s(vec2<f32>(o0.x, o12.y)) * w0.x * w12.y
        + s(o12) * w12.x * w12.y
        + s(vec2<f32>(o3.x, o12.y)) * w3.x * w12.y
        + s(vec2<f32>(o12.x, o3.y)) * w12.x * w3.y;
    let wsum = w12.x * w0.y + w0.x * w12.y + w12.x * w12.y + w3.x * w12.y + w12.x * w3.y;
    r = r / wsum;
    // No overshoot past what the layer holds.
    return clamp(r, vec4<f32>(0.0), vec4<f32>(8.0));
}
"#;

/// [`BLIT`] for a layer whose colours leave 0..1: the layer keeps its
/// negative part, and its floor and ceiling (`sor_ui`) come along. Without
/// them the dark rim the game subtracts under a heading came through the
/// letters drawn over it: black headings whenever the picture was upscaled.
fn blit_bounds() -> String {
    let split = BLIT.find("fn s(p").expect("BLIT sampler");
    let filter = &BLIT[split..];
    let body = |name: &str, tex: &str, lo: &str| {
        filter
            .replace("fn s(", &format!("fn s_{name}("))
            .replace("s(vec2", &format!("s_{name}(vec2"))
            .replace("s(o12)", &format!("s_{name}(o12)"))
            .replace("textureSampleLevel(src", &format!("textureSampleLevel({tex}"))
            .replace("@fragment\nfn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32>", &format!("fn up_{name}(pos: vec4<f32>) -> vec4<f32>"))
            .replace("vec4<f32>(0.0), vec4<f32>(8.0)", lo)
    };
    // The negative part goes no lower than the texels around it.
    let low = "min(vec4<f32>(0.0), min(min(s_c(c), s_c(c + vec2<f32>(1.0, 0.0))), min(s_c(c + vec2<f32>(0.0, 1.0)), s_c(c + 1.0)))), vec4<f32>(8.0)";
    format!(
        "{}@group(0) @binding(3) var src_m: texture_2d<f32>;\n@group(0) @binding(4) var src_mc: texture_2d<f32>;\n{}{}{}\
         struct Out {{\n    @location(0) c: vec4<f32>,\n    @location(1) m: vec4<f32>,\n    @location(2) mc: vec4<f32>,\n}};\n\
         @fragment\nfn fs(@builtin(position) pos: vec4<f32>) -> Out {{\n    return Out(up_c(pos), up_m(pos), up_mc(pos));\n}}\n",
        &BLIT[..split],
        body("c", "src", low),
        body("m", "src_m", "vec4<f32>(0.0), vec4<f32>(1.0)"),
        body("mc", "src_mc", "vec4<f32>(0.0), vec4<f32>(1.0)"),
    )
}

/// How a HUD layer with `up` pixels per render pixel lies under an upscaled
/// picture of `size` with `k` pixels per render pixel, from render pixel
/// `origin` on: layer pixels per picture pixel, and the first one. One to
/// one when the two are less than a pixel apart at the far edge (both sizes
/// are rounded).
fn hud_map(up: [f32; 2], k: [f32; 2], origin: [f32; 2], size: [u32; 2]) -> ([f32; 2], [f32; 2]) {
    let mut step = [up[0] / k[0], up[1] / k[1]];
    let mut from = [origin[0] * up[0], origin[1] * up[1]];
    if up != [1.0, 1.0] && (0..2).all(|i| ((step[i] - 1.0) * size[i] as f32).abs() < 1.0) {
        step = [1.0, 1.0];
        from = from.map(f32::round);
    }
    (step, from)
}

impl Renderer {
    /// What a display copy of `region` from a frame buffer of texture size
    /// `size` (texels per GS pixel `k`) upscales, when upscaling.
    pub(crate) fn upscale_plan(&self, size: (u32, u32), k: [f32; 2], g: CopyRegion) -> Option<Plan> {
        if !self.taa.upscaling() || self.settings.output.is_none() {
            return None;
        }
        let mut full = self.settings;
        full.render_ratio = 1.0;
        let full = full.fit(self.display);
        let [sx, sy] = self.settings.scale;
        let ku = [full[0] / sx.max(1e-3), full[1] / sy.max(1e-3)];
        if ku[0] < 1.01 && ku[1] < 1.01 {
            return None;
        }
        let px = |v: u32, s: f32| (v as f32 * s).round() as u32;
        let base = [px(g.src[0], k[0]).min(size.0 - 1), px(g.src[1], k[1]).min(size.1 - 1)];
        let w = g.rect[2].saturating_sub(g.rect[0]);
        let h = g.rect[3].saturating_sub(g.rect[1]);
        let render = [px(w, k[0]).clamp(1, size.0 - base[0]), px(h, k[1]).clamp(1, size.1 - base[1])];
        let out = [(render[0] as f32 * ku[0]).round() as u32, (render[1] as f32 * ku[1]).round() as u32];
        let max = self.device.limits().max_texture_dimension_2d;
        if out[0] > max || out[1] > max {
            return None;
        }
        Some(Plan {
            dst: g.dst,
            base,
            render,
            out,
            origin: [g.rect[0] as f32 * k[0], g.rect[1] as f32 * k[1]],
            k: [out[0] as f32 / render[0] as f32, out[1] as f32 / render[1] as f32],
        })
    }

    /// FSR 1 EASU of `plan`'s rectangle of `src` into the output-size
    /// picture.
    pub(crate) fn fsr_easu(&mut self, enc: &mut gpu::CommandEncoder, src: &gpu::TextureView, plan: &Plan) -> gpu::TextureView {
        let device = self.device.clone();
        let pipe = self.taa.up.easu.get_or_insert_with(|| pipeline(&device, "fsr easu", EASU)).clone();
        let (_, view) = keep(&device, &mut self.taa.up.hi, "fsr easu", plan.out, false);
        self.taa.up.hi_used = self.frame;
        let ub = uniforms(
            &device,
            &[plan.base[0] as f32, plan.base[1] as f32, plan.render[0] as f32, plan.render[1] as f32, 1.0 / plan.k[0], 1.0 / plan.k[1], 0.0, 0.0],
        );
        let bind = device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("fsr easu"),
            layout: &pipe.get_bind_group_layout(0),
            entries: &[
                gpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(src) },
            ],
        });
        draw(enc, "fsr easu", &pipe, &bind, &view);
        self.work[0] += 1;
        view
    }

    /// Keeps a frame's upscaled picture for `present`, which still has to
    /// sharpen it by `sharpen`.
    pub(crate) fn upscale_store(&mut self, plan: &Plan, tex: gpu::Texture, view: gpu::TextureView, sharpen: f32, linear: bool) {
        self.taa.up.result = Some(Upscaled { dst: plan.dst, tex, view, origin: plan.origin, k: plan.k, sharpen, linear, frame: self.frame });
    }

    /// The upscaled picture for a present showing buffers `keys`, as the
    /// upscaler left it ([`Self::upscale_finish`]). `None`: present as
    /// usual.
    pub(crate) fn upscale_for_present(&self, keys: &[u32]) -> Option<PresentUp> {
        let r = self.taa.up.result.as_ref()?;
        if !self.taa.upscaling() || r.frame + 2 < self.frame || keys.is_empty() || keys.iter().any(|&k| k != r.dst) {
            return None;
        }
        let ui = self.ui.view(r.dst).clone();
        let (hud_step, hud_origin) = hud_map(self.ui.up(r.dst), r.k, r.origin, [r.tex.width(), r.tex.height()]);
        Some(PresentUp { tex: r.tex.clone(), view: r.view.clone(), ui, bounds: None, origin: r.origin, k: r.k, hud_step, hud_origin, sharpen: r.sharpen, linear: r.linear, finished: false })
    }

    /// Pixels of a HUD layer per pixel of the frame buffer under it. With an
    /// upscaler on the frame buffer is smaller than the screen; the HUD
    /// renderer still draws letters and pictures at the screen's size, so
    /// nothing has to be stretched. Subtitles over a movie the same: movies
    /// are shown without their black bars, larger than the buffer they are
    /// drawn in. `SOR_HUD_SHARP=0`: at the frame buffer's
    /// size, stretched with the picture (the old way).
    pub(crate) fn hud_up(&self) -> [f32; 2] {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let on = *ON.get_or_init(|| std::env::var("SOR_HUD_SHARP").map_or(true, |v| v.trim() != "0"));
        if !on || self.hud2d.is_none() || self.settings.output.is_none() || self.vr_ratio().is_some() {
            return [1.0, 1.0];
        }
        let full = if let Some(z) = self.movie_zoom {
            z
        } else if self.taa.upscaling() && self.settings.render_ratio < 0.999 {
            let mut full = self.settings;
            full.render_ratio = 1.0;
            full.fit(self.display)
        } else {
            return [1.0, 1.0];
        };
        let [sx, sy] = self.settings.scale;
        let up = [full[0] / sx.max(1e-3), full[1] / sy.max(1e-3)];
        // The upscalers go up to 3x and movies to about 1.5x; anything else
        // is a scale in between two settings.
        if up.iter().any(|u| !(0.75..=4.0).contains(u)) || (up[0] < 1.01 && up[1] < 1.01) {
            return [1.0, 1.0];
        }
        up
    }

    /// Target `key`'s HUD layer, with its floor and ceiling, at the target's
    /// own size. `None` when it already is.
    #[allow(clippy::type_complexity)]
    pub(crate) fn hud_shrink(&mut self, enc: &mut gpu::CommandEncoder, key: u32) -> Option<(gpu::TextureView, Option<(gpu::TextureView, gpu::TextureView)>)> {
        let up = self.ui.up(key);
        if up == [1.0, 1.0] {
            return None;
        }
        let size = self.targets.get(&key)?.tex.size();
        let src = self.ui.view(key).clone();
        Some(self.hud_resample(enc, &src, [size.width, size.height], up, [0.0, 0.0]))
    }

    /// Whether [`one_show`] may draw this picture. The first upscaled one
    /// goes through the passes apart, so their pipelines are there when a
    /// crosshair or photo mode needs them in the middle of play.
    pub(crate) fn one_show_ready(&self) -> bool {
        one_show() && self.taa.up.blit.is_some()
    }

    /// Sharpens the picture where that is still to be done and brings the
    /// HUD layer up to its size, for the passes that read them apart.
    pub(crate) fn upscale_finish(&mut self, enc: &mut gpu::CommandEncoder, up: &mut PresentUp) {
        if std::mem::replace(&mut up.finished, true) {
            return;
        }
        if std::mem::take(&mut up.linear) {
            let device = self.device.clone();
            let size = [up.tex.width(), up.tex.height()];
            let (tex, view) = keep(&device, &mut self.taa.up.shown, "ray reconstruction shown", size, false);
            if let Some(mut hook) = crate::native_gs::fs_hook(&mut self.scene, &self.device, &self.queue) {
                self.tonemap.display(&device, enc, &mut hook, &up.view, &view, size);
            }
            (up.tex, up.view) = (tex, view);
        }
        if up.sharpen > 0.0 {
            up.view = self.taa_sharpen(enc, &up.view, (up.tex.width(), up.tex.height()), up.sharpen);
            up.tex = up.view.texture().clone();
            up.sharpen = 0.0;
        }
        let size = [up.tex.width(), up.tex.height()];
        // Drawn at the picture's size already (`hud_up`): shown as it is.
        let layer = up.ui.texture();
        if up.hud_step == [1.0, 1.0] && up.hud_origin == [0.0, 0.0] && layer.width() >= size[0] && layer.height() >= size[1] {
            up.bounds = self.hud2d.as_ref().and_then(|h| h.bounds(&up.ui)).map(|(m, mc)| (m.clone(), mc.clone()));
            // `one_show_ready` waits for it.
            self.hud_blit();
            return;
        }
        let src = up.ui.clone();
        (up.ui, up.bounds) = self.hud_resample(enc, &src, size, up.hud_step, up.hud_origin);
    }

    /// The pipeline and sampler that resize a HUD layer.
    fn hud_blit(&mut self) -> (gpu::RenderPipeline, gpu::Sampler) {
        let device = self.device.clone();
        self
            .taa
            .up
            .blit
            .get_or_insert_with(|| {
                let smp = device.create_sampler(&gpu::SamplerDescriptor {
                    label: Some("hud upscale"),
                    mag_filter: gpu::FilterMode::Linear,
                    min_filter: gpu::FilterMode::Linear,
                    ..Default::default()
                });
                (pipeline(&device, "hud upscale", BLIT), smp)
            })
            .clone()
    }

    /// HUD layer `src` (with its floor and ceiling, if any) at `size`:
    /// `step` layer pixels per pixel, from layer pixel `origin` on.
    fn hud_resample(&mut self, enc: &mut gpu::CommandEncoder, src: &gpu::TextureView, size: [u32; 2], step: [f32; 2], origin: [f32; 2]) -> (gpu::TextureView, Option<(gpu::TextureView, gpu::TextureView)>) {
        let device = self.device.clone();
        let (pipe, smp) = self.hud_blit();
        let (uw, uh) = (src.texture().width().max(1), src.texture().height().max(1));
        self.taa.up.ui_idle.used();
        let (_, ui) = keep(&device, &mut self.taa.up.ui_hi, "hud upscale", size, false);
        let bounds = self.hud2d.as_ref().and_then(|h| h.bounds(src)).map(|(m, mc)| (m.clone(), mc.clone()));
        let ub = uniforms(&device, &[step[0], step[1], origin[0], origin[1], 1.0 / uw as f32, 1.0 / uh as f32, 0.0, 0.0]);
        if let Some((m, mc)) = bounds {
            self.taa.up.bounds_idle.used();
            let pipe = self.taa.up.blit_bounds.get_or_insert_with(|| pipeline_to(&device, "hud upscale", &blit_bounds(), 3)).clone();
            let (_, floor) = keep(&device, &mut self.taa.up.floor_hi, "hud floor upscale", size, false);
            let (_, ceiling) = keep(&device, &mut self.taa.up.ceiling_hi, "hud ceiling upscale", size, false);
            let bind = device.create_bind_group(&gpu::BindGroupDescriptor {
                label: Some("hud upscale"),
                layout: &pipe.get_bind_group_layout(0),
                entries: &[
                    gpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                    gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(src) },
                    gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::Sampler(&smp) },
                    gpu::BindGroupEntry { binding: 3, resource: gpu::BindingResource::TextureView(&m) },
                    gpu::BindGroupEntry { binding: 4, resource: gpu::BindingResource::TextureView(&mc) },
                ],
            });
            draw_to(enc, "hud upscale", &pipe, &bind, &[&ui, &floor, &ceiling]);
            return (ui, Some((floor, ceiling)));
        }
        let bind = device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("hud upscale"),
            layout: &pipe.get_bind_group_layout(0),
            entries: &[
                gpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(src) },
                gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::Sampler(&smp) },
            ],
        });
        draw(enc, "hud upscale", &pipe, &bind, &ui);
        (ui, None)
    }

    /// After a present: the render scale follows the upscaler and whether
    /// 3D is on screen (menus and movies go back to native after half a
    /// second without 3D).
    pub(crate) fn upscale_ratio_update(&mut self) {
        let three_d = self.taa.last_3d + 30 >= self.frame && self.taa.last_3d > 0;
        let want = self.render_ratio_for(three_d);
        if (want - self.settings.render_ratio).abs() > 1e-3 {
            self.settings.render_ratio = want;
            self.taa.reset = true;
            self.taa.up.result = None;
            self.refit();
        }
    }

    /// The render scale `upscale_ratio_update` moves to, with or without
    /// 3D on screen.
    pub(crate) fn render_ratio_for(&self, three_d: bool) -> f32 {
        // VR: the eyes' own resolution (lower with foveated rendering).
        let vr = self.vr_ratio().filter(|_| three_d);
        if let Some(r) = vr {
            r
        } else if self.taa.upscaling() && three_d {
            self.taa.quality.ratio()
        } else {
            1.0
        }
    }

    /// A 3D frame drawn now is at a size that lasts this frame only: the
    /// render scale is still the no-3D one (menus, a load) and moves to the
    /// upscaler's right after this frame's present. DLSS and Ray
    /// Reconstruction make no feature for it (hundreds of ms, used once).
    /// `SOR_HOLD_TRANSIENT=0`: off (the old way).
    pub(crate) fn size_is_transient(&self) -> bool {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let on = *ON.get_or_init(|| std::env::var("SOR_HOLD_TRANSIENT").map_or(true, |v| v.trim() != "0"));
        on && (self.render_ratio_for(true) - self.settings.render_ratio).abs() > 1e-3
    }

    /// Picks the upscaler's render resolution (F1 > Display > Upscaling).
    pub fn set_upscale_quality(&mut self, q: crate::UpscaleQuality) {
        if self.taa.quality != q {
            self.taa.quality = q;
            self.taa.dlss = None;
            self.taa.dlss_spare = None;
            self.taa.fsr = None;
            self.taa.xess = None;
            self.taa.reset = true;
            self.taa.up.result = None;
        }
    }

    pub fn upscale_quality(&self) -> crate::UpscaleQuality {
        self.taa.quality
    }
}

#[cfg(test)]
mod hud_tests {
    use super::hud_map;

    #[test]
    fn hud_at_screen_size_lies_one_to_one() {
        // DLSS Performance at 4K, and Balanced with its rounded sizes.
        assert_eq!(hud_map([2.0, 2.0], [2.0, 2.0], [0.0, 0.0], [3840, 2160]), ([1.0, 1.0], [0.0, 0.0]));
        assert_eq!(hud_map([1.7241, 1.7241], [3840.0 / 2227.0, 2160.0 / 1253.0], [0.0, 10.0], [3840, 2160]), ([1.0, 1.0], [0.0, 17.0]));
        // A layer at the render size is stretched, as before.
        assert_eq!(hud_map([1.0, 1.0], [2.0, 2.0], [0.0, 3.0], [3840, 2160]), ([0.5, 0.5], [0.0, 3.0]));
    }
}
