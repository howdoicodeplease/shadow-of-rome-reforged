//! Photoreal lighting and colour, opt-in (F1 > Display):
//!
//! - **Atmosphere** ([`Atmos`]): exponential height fog that scatters the
//!   sky's colour and the sun, plus screen-space light shafts from bright
//!   sky around the sun. Drawn into the frame buffer right after the
//!   frame's 3D (where ray tracing composites), so the game's own screen
//!   effects and the HUD come after it. World positions come from the depth
//!   buffer and the camera the native characters and levels were drawn
//!   with; the sun is the characters' brightest light.
//! - **Tone mapping** ([`Tonemap`]): the scene picture through a filmic
//!   curve (AgX or ACES) with auto exposure, before the HUD layer is laid
//!   over at present (tone mapping turns the HUD layer on, as
//!   anti-aliasing does). Midtones keep their brightness; highlights roll
//!   off like film.
//! - **HDR output** ([`HdrOut`]): the presented picture as an HDR10 (PQ,
//!   BT.2020) or scRGB signal for an HDR swap chain. Only used once the
//!   window's presenter says its swap chain is HDR
//!   ([`Renderer::set_hdr_output`]).
//!
//! Every pass is a [`FsPass`] recorded by the native backends (Vulkan,
//! Direct3D 12); there is no wgpu pipeline here. Without a native backend
//! for full-screen passes (`SOR_NATIVE_RHI_POST=0`), these stay off. Off
//! (the default) draws nothing and leaves pictures identical.
//!
//! Scratch images are made in [`image`] alone (wgpu textures are the
//! hand-over currency until the wgpu removal moves them to `rhi-*`).
//!
//! Environment overrides: `SOR_TONEMAP=off|filmic|aces`,
//! `SOR_AUTO_EXPOSURE=0|1`, `SOR_FOG=off|light|medium|heavy`,
//! `SOR_HDR=off|hdr10|scrgb` (headless tests), `SOR_FOG_TUNE=k=v,..`
//! (density, base, falloff, sky, scatter, shafts).

use std::collections::HashMap;

use sor_native::items::{Camera, ModelLights};
use sor_native_rhi::fs::{FsBinding, FsPass, FsShader};

use crate::Renderer;

/// Tone mapping settings, in `Settings`/ini order.
pub const TONE_MAPPING: [&str; 3] = ["off", "filmic", "aces"];
/// Atmosphere (fog and light shafts) levels, in ini order.
pub const FOG_LEVELS: [&str; 4] = ["off", "light", "medium", "heavy"];
/// HDR output modes, in ini order.
pub const HDR_MODES: [&str; 3] = ["off", "hdr10", "scrgb"];

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH_COPY: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

/// The HDR signal the presented picture carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HdrOut {
    /// SDR: display values, as always.
    #[default]
    Off,
    /// PQ (SMPTE ST 2084) in BT.2020, for a 10-bit HDR10 swap chain.
    Hdr10,
    /// Linear BT.709, 1.0 = 80 nits, for an FP16 scRGB swap chain.
    ScRgb,
}

impl HdrOut {
    pub fn name(self) -> &'static str {
        HDR_MODES[self as usize]
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "0" | "sdr" => Some(HdrOut::Off),
            "hdr10" | "pq" | "on" | "1" => Some(HdrOut::Hdr10),
            "scrgb" | "fp16" => Some(HdrOut::ScRgb),
            _ => None,
        }
    }
}

/// What the HDR display is told and shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HdrDisplay {
    pub mode: HdrOut,
    /// Brightness of SDR white (the HUD, menus, a grey card at 100%).
    pub paper_nits: f32,
    /// The display's peak brightness.
    pub peak_nits: f32,
}

impl Default for HdrDisplay {
    fn default() -> Self {
        HdrDisplay { mode: HdrOut::Off, paper_nits: 200.0, peak_nits: 1000.0 }
    }
}

/// A scratch image for these passes (the one place they are made).
fn image(device: &wgpu::Device, label: &str, w: u32, h: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC
            | if format == DEPTH_COPY { wgpu::TextureUsages::empty() } else { wgpu::TextureUsages::RENDER_ATTACHMENT },
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn view(t: &wgpu::Texture) -> wgpu::TextureView {
    t.create_view(&Default::default())
}

type Hook<'h> = &'h mut dyn FnMut(&mut wgpu::CommandEncoder, &FsPass) -> bool;

/// Hand-over bind group layouts (textures only), by binding list.
#[derive(Default)]
struct Layouts(HashMap<Vec<u32>, wgpu::BindGroupLayout>);

impl Layouts {
    fn get(&mut self, device: &wgpu::Device, bindings: &[u32]) -> &wgpu::BindGroupLayout {
        self.0.entry(bindings.to_vec()).or_insert_with(|| {
            let entries: Vec<wgpu::BindGroupLayoutEntry> = bindings
                .iter()
                .map(|&b| wgpu::BindGroupLayoutEntry {
                    binding: b,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                })
                .collect();
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("photo hand-over"), entries: &entries })
        })
    }
}

/// One full-screen pass: hand-over, then the native backend records it.
/// False: not drawn (no backend for it, or the format is not supported).
#[allow(clippy::too_many_arguments)]
fn pass(
    device: &wgpu::Device,
    layouts: &mut Layouts,
    enc: &mut wgpu::CommandEncoder,
    hook: Hook,
    shader: FsShader,
    entry: &'static str,
    dst: (&wgpu::TextureView, [u32; 2], Option<[f32; 4]>),
    uniforms: &[u8],
    textures: &[(u32, &wgpu::TextureView)],
    sampler: bool,
) -> bool {
    let ids: Vec<u32> = textures.iter().map(|t| t.0).collect();
    let layout = layouts.get(device, &ids);
    let entries: Vec<wgpu::BindGroupEntry> =
        textures.iter().map(|&(b, v)| wgpu::BindGroupEntry { binding: b, resource: wgpu::BindingResource::TextureView(v) }).collect();
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("photo hand-over"), layout, entries: &entries });
    let mut bindings: Vec<(u32, FsBinding)> = textures.iter().map(|&(b, v)| (b, FsBinding::Texture(v))).collect();
    if sampler {
        bindings.push((2, FsBinding::LinearClamp));
    }
    bindings.sort_by_key(|b| b.0);
    let fp = FsPass {
        shader,
        entry,
        blend: None,
        format: FORMAT,
        dst: dst.0,
        size: dst.1,
        viewport: dst.2,
        uniforms,
        bindings,
    };
    crate::post::hand_over(enc, dst.0, dst.2.is_none(), &bind);
    hook(enc, &fp)
}

fn tune(name: &str) -> Option<f32> {
    let v = std::env::var("SOR_FOG_TUNE").ok()?;
    v.split(',').find_map(|kv| {
        let (k, x) = kv.split_once('=')?;
        (k.trim() == name).then(|| x.trim().parse().ok()).flatten()
    })
}

// ---------------------------------------------------------------- tone map

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Default)]
struct ToneU {
    rect: [f32; 4],
    mode: [f32; 4],
    look: [f32; 4],
    misc: [f32; 4],
}

/// Log-luminance map size (`fs_lum` assumes it).
const LUM: [u32; 2] = [64, 32];

/// Filmic tone mapping and auto exposure (state between frames).
pub(crate) struct Tonemap {
    /// 0 off, 1 filmic (AgX), 2 ACES ([`TONE_MAPPING`]).
    pub(crate) curve: u8,
    pub(crate) auto_exposure: bool,
    pub(crate) hdr: HdrDisplay,
    /// The HUD layer's state before tone mapping turned it on.
    pub(crate) ui_before: Option<bool>,
    /// Frame of the last native 3D (tone map only while there is some).
    pub(crate) last_3d: Option<u64>,
    chain: Vec<wgpu::Texture>,
    expo: Vec<wgpu::Texture>,
    cur: usize,
    fresh: bool,
    out: Option<wgpu::Texture>,
    out_view: Option<wgpu::TextureView>,
    last: Option<std::time::Instant>,
    layouts: Layouts,
    warned: bool,
}

impl Default for Tonemap {
    fn default() -> Self {
        Tonemap {
            curve: 0,
            auto_exposure: true,
            hdr: HdrDisplay::default(),
            ui_before: None,
            last_3d: None,
            chain: Vec::new(),
            expo: Vec::new(),
            cur: 0,
            fresh: true,
            out: None,
            out_view: None,
            last: None,
            layouts: Layouts::default(),
            warned: false,
        }
    }
}

impl Tonemap {
    /// The curve in use (`SOR_TONEMAP` over the setting).
    pub(crate) fn curve(&self) -> u8 {
        match std::env::var("SOR_TONEMAP").ok().as_deref().map(str::trim) {
            Some(v) => TONE_MAPPING.iter().position(|&n| n == v).map(|i| i as u8).unwrap_or(self.curve),
            None => self.curve,
        }
    }

    fn auto(&self) -> bool {
        match std::env::var("SOR_AUTO_EXPOSURE").as_deref() {
            Ok("0") => false,
            Ok("1") => true,
            _ => self.auto_exposure,
        }
    }

    /// The HDR signal in use (`SOR_HDR` over the presenter's).
    pub(crate) fn hdr(&self) -> HdrDisplay {
        let mut h = self.hdr;
        if let Some(m) = std::env::var("SOR_HDR").ok().and_then(|v| HdrOut::parse(&v)) {
            h.mode = m;
        }
        h
    }

    fn sized(&mut self, device: &wgpu::Device) {
        if self.chain.is_empty() {
            let (mut w, mut h) = (LUM[0], LUM[1]);
            loop {
                self.chain.push(image(device, "tonemap luminance", w, h, FORMAT));
                if w == 1 && h == 1 {
                    break;
                }
                w = (w / 2).max(1);
                h = (h / 2).max(1);
            }
            self.expo = (0..2).map(|_| image(device, "tonemap exposure", 1, 1, FORMAT)).collect();
            self.fresh = true;
        }
    }

    /// Tone maps `rect` (texels: x, y, w, h) of `src` into a same-size
    /// copy and returns its view (`None`: drawn nothing).
    pub(crate) fn run(
        &mut self,
        device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        hook: Hook,
        src: &wgpu::Texture,
        rect: [f32; 4],
    ) -> Option<&wgpu::TextureView> {
        let curve = self.curve();
        let hdr = self.hdr();
        if curve == 0 && hdr.mode == HdrOut::Off {
            return None;
        }
        if src.format() != FORMAT {
            return None;
        }
        self.sized(device);
        let (w, h) = (src.width(), src.height());
        if self.out.as_ref().is_none_or(|t| t.width() != w || t.height() != h) {
            let t = image(device, "tonemap out", w, h, FORMAT);
            self.out_view = Some(view(&t));
            self.out = Some(t);
        }
        let now = std::time::Instant::now();
        let dt = self.last.map(|t| (now - t).as_secs_f32()).unwrap_or(0.0).clamp(0.0, 0.25);
        self.last = Some(now);
        let paper_scale = hdr.peak_nits / hdr.paper_nits.max(1.0);
        let u = ToneU {
            rect,
            mode: [
                curve.max(1) as f32,
                if self.auto() { 0.5 } else { 0.0 },
                (hdr.mode != HdrOut::Off) as u32 as f32,
                paper_scale.max(1.0),
            ],
            // Brightening is quick, darkening slower (eyes adapt so): about
            // a second either way.
            // AgX is soft and pale on its own: a little more colour and
            // contrast (tuned on arena shots); ACES as it is.
            look: [0.0, 0.5, 1.0 - (-dt * 1.6).exp(), if curve == 2 { 1.0 } else { 1.25 }],
            misc: [self.fresh as u32 as f32, if curve == 2 { 1.0 } else { 1.12 }, 0.0, 0.0],
        };
        let ub = bytemuck::bytes_of(&u);
        let src_view = view(src);
        let views: Vec<wgpu::TextureView> = self.chain.iter().map(view).collect();
        let ev: Vec<wgpu::TextureView> = self.expo.iter().map(view).collect();
        let size = |t: &wgpu::Texture| [t.width(), t.height()];
        let ok = (|| {
            let l = &mut self.layouts;
            if !pass(device, l, enc, &mut *hook, FsShader::Tonemap, "fs_lum", (&views[0], size(&self.chain[0]), None), ub, &[(1, &src_view)], true) {
                return false;
            }
            for i in 1..views.len() {
                let dst = (&views[i], size(&self.chain[i]), None);
                if !pass(device, l, enc, &mut *hook, FsShader::Tonemap, "fs_down", dst, ub, &[(1, &views[i - 1])], false) {
                    return false;
                }
            }
            let (prev, next) = (self.cur, 1 - self.cur);
            let last = views.last().expect("chain");
            if !pass(device, l, enc, &mut *hook, FsShader::Tonemap, "fs_adapt", (&ev[next], [1, 1], None), ub, &[(1, last), (3, &ev[prev])], false) {
                return false;
            }
            self.cur = next;
            let out = self.out_view.as_ref().expect("made above");
            let vp = Some([rect[0], rect[1], rect[2].max(1.0), rect[3].max(1.0)]);
            pass(device, l, enc, &mut *hook, FsShader::Tonemap, "fs_tone", (out, [w, h], vp), ub, &[(1, &src_view), (3, &ev[next])], false)
        })();
        if !ok {
            if !self.warned {
                eprintln!("sor-render: tone mapping needs the native full-screen passes (Vulkan or Direct3D 12); it stays off");
                self.warned = true;
            }
            self.fresh = true;
            return None;
        }
        self.fresh = false;
        self.out_view.as_ref()
    }
}

// -------------------------------------------------------------- atmosphere

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Default)]
struct AtmosU {
    world_from_pixel: [[f32; 4]; 4],
    eye: [f32; 4],
    fog: [f32; 4],
    sun: [f32; 4],
    sun_col: [f32; 4],
    sun_uv: [f32; 4],
    size: [f32; 4],
}

/// What this frame's 3D was drawn with: (frame buffer, depth buffer)
/// counts, the camera and the characters' lights.
#[derive(Default)]
pub(crate) struct AtmosFrame {
    counts: Vec<((u32, u32), usize)>,
    camera: Option<(Camera, bool)>,
    lights: Option<ModelLights>,
}

/// Height fog and light shafts (state between frames).
pub(crate) struct Atmos {
    /// 0 off .. 3 heavy ([`FOG_LEVELS`]).
    pub(crate) level: u8,
    pub(crate) frame: AtmosFrame,
    /// Up along world y: +1 or -1, as last seen.
    up: f32,
    sky: Vec<wgpu::Texture>,
    sized: Option<(u32, u32, wgpu::Texture, wgpu::Texture, wgpu::Texture, wgpu::Texture, wgpu::Buffer)>,
    layouts: Layouts,
    warned: bool,
}

impl Default for Atmos {
    fn default() -> Self {
        Atmos { level: 0, frame: AtmosFrame::default(), up: -1.0, sky: Vec::new(), sized: None, layouts: Layouts::default(), warned: false }
    }
}

impl Atmos {
    pub(crate) fn level(&self) -> u8 {
        match std::env::var("SOR_FOG").ok().as_deref().map(str::trim) {
            Some(v) => FOG_LEVELS.iter().position(|&n| n == v).map(|i| i as u8).unwrap_or(self.level),
            None => self.level,
        }
    }
}

/// Column-major 4x4 helpers (`m[column][row]`), in f64 where it matters.
mod m4 {
    pub type Mat4 = [[f32; 4]; 4];

    pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
        let mut out = [[0.0f32; 4]; 4];
        for c in 0..4 {
            for r in 0..4 {
                out[c][r] = (0..4).map(|k| a[k][r] as f64 * b[c][k] as f64).sum::<f64>() as f32;
            }
        }
        out
    }

    pub fn transform(m: &Mat4, v: [f32; 4]) -> [f32; 4] {
        std::array::from_fn(|r| (0..4).map(|c| m[c][r] as f64 * v[c] as f64).sum::<f64>() as f32)
    }

    pub fn invert(m: &Mat4) -> Option<Mat4> {
        let a: [[f64; 4]; 4] = std::array::from_fn(|c| std::array::from_fn(|r| m[c][r] as f64));
        // Gauss-Jordan on rows of the transposed layout.
        let mut x = [[0.0f64; 8]; 4];
        for r in 0..4 {
            for c in 0..4 {
                x[r][c] = a[c][r];
            }
            x[r][4 + r] = 1.0;
        }
        for col in 0..4 {
            let piv = (col..4).max_by(|&i, &j| x[i][col].abs().total_cmp(&x[j][col].abs()))?;
            if x[piv][col].abs() < 1e-300 || !x[piv][col].is_finite() {
                return None;
            }
            x.swap(col, piv);
            let p = x[col][col];
            for v in x[col].iter_mut() {
                *v /= p;
            }
            for r in 0..4 {
                if r != col {
                    let f = x[r][col];
                    if f != 0.0 {
                        for k in 0..8 {
                            x[r][k] -= f * x[col][k];
                        }
                    }
                }
            }
        }
        let mut out = [[0.0f32; 4]; 4];
        for r in 0..4 {
            for c in 0..4 {
                out[c][r] = x[r][4 + c] as f32;
            }
        }
        Some(out)
    }
}

/// Raw Z to the depth buffer's float value (as `sor-render` stores it).
fn depth_scale(psm: u8) -> f32 {
    match psm {
        0x30 => 1.0 / 4_294_967_296.0,
        0x31 => 1.0 / 16_777_216.0,
        _ => 1.0 / 65_536.0,
    }
}

/// The eye of a perspective screen matrix: the point it sends to
/// x = y = w = 0 (rows x, y, w solved in f64).
fn eye_of(ws: &m4::Mat4) -> Option<[f32; 3]> {
    let row = |r: usize| [ws[0][r] as f64, ws[1][r] as f64, ws[2][r] as f64, ws[3][r] as f64];
    let (a, b, c) = (row(0), row(1), row(3));
    let det3 = |m: [[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let m = [[a[0], a[1], a[2]], [b[0], b[1], b[2]], [c[0], c[1], c[2]]];
    let d = det3(m);
    if d.abs() < 1e-30 || !d.is_finite() {
        return None;
    }
    let rhs = [-a[3], -b[3], -c[3]];
    let mut out = [0.0f32; 3];
    for (k, o) in out.iter_mut().enumerate() {
        let mut mk = m;
        for r in 0..3 {
            mk[r][k] = rhs[r];
        }
        *o = (det3(mk) / d) as f32;
    }
    Some(out)
}

/// The camera's screen matrix with `XYOFFSET` taken off.
fn screen_matrix(c: &Camera) -> m4::Mat4 {
    let mut m = c.ws;
    for col in &mut m {
        col[0] -= c.offset[0] * col[3];
        col[1] -= c.offset[1] * col[3];
    }
    m
}

impl Renderer {
    /// Notes a native 3D item for the atmosphere and tone mapping
    /// (`native_scene`): where it was drawn, its camera, and for
    /// characters their lights.
    pub(crate) fn photo_note(&mut self, key: u32, zkey: u32, camera: Option<&Camera>, lights: Option<&ModelLights>) {
        self.tonemap.last_3d = Some(self.frame);
        if self.atmos.level() == 0 {
            return;
        }
        let f = &mut self.atmos.frame;
        match f.counts.iter_mut().find(|c| c.0 == (key, zkey)) {
            Some(c) => c.1 += 1,
            None => f.counts.push(((key, zkey), 1)),
        }
        if let Some(c) = camera {
            // A character's camera wins over a level part's.
            let model = lights.is_some();
            if f.camera.as_ref().is_none_or(|(_, m)| model && !m) {
                f.camera = Some((*c, model));
            }
        }
        if f.lights.is_none() {
            if let Some(l) = lights {
                f.lights = Some(*l);
            }
        }
    }

    /// Whether the atmosphere runs after the frame's 3D (see `rt_points`).
    pub(crate) fn atmos_on(&self) -> bool {
        self.atmos.level() > 0
    }

    /// Draws the atmosphere into this frame's main 3D buffer.
    pub(crate) fn atmos_run(&mut self, enc: &mut wgpu::CommandEncoder, b: &mut crate::Batch) {
        let frame = std::mem::take(&mut self.atmos.frame);
        let level = self.atmos.level();
        if level == 0 {
            return;
        }
        let Some(&((key, zkey), _)) = frame.counts.iter().max_by_key(|c| c.1) else { return };
        let Some((camera, _)) = frame.camera else { return };
        if !self.targets.contains_key(&key) || !self.depths.contains_key(&zkey) {
            return;
        }
        // Everything drawn so far reaches the buffer first.
        self.flush(enc, b);
        self.rhi_flush(enc);
        let t = &self.targets[&key];
        let d = &self.depths[&zkey];
        let (tw, th) = (t.tex.width(), t.tex.height());
        if d._tex.width() != tw || d._tex.height() != th || t.tex.format() != FORMAT {
            return;
        }
        // The 3D area: the top of the buffer (a GS frame is at most 512
        // lines; the rest of a big buffer holds other things).
        let k = [tw as f32 / t.width.max(1) as f32, th as f32 / t.height.max(1) as f32];
        let rows = ((t.height.min(512) as f32) * k[1]).round().clamp(1.0, th as f32) as u32;
        let (w, h) = (tw, rows);

        let screen = screen_matrix(&camera);
        let dscale = depth_scale(d.psm);
        let mut sc = [[0.0f32; 4]; 4];
        sc[0][0] = k[0];
        sc[1][1] = k[1];
        sc[2][2] = dscale;
        sc[3][3] = 1.0;
        let pfw = m4::mul(&sc, &screen);
        let Some(wfp) = m4::invert(&pfw) else { return };
        let at = |x: f32, y: f32, z: f32| {
            let v = m4::transform(&wfp, [x, y, z, 1.0]);
            (v[3].abs() > 1e-20).then(|| [v[0] / v[3], v[1] / v[3], v[2] / v[3]])
        };
        // The eye: where every depth along the centre ray meets.
        let (cx, cy) = (w as f32 * 0.5, h as f32 * 0.5);
        let Some(p2) = at(cx, cy, 0.75) else { return };
        let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let norm = |a: [f32; 3]| {
            let l = dot(a, a).sqrt().max(1e-12);
            [a[0] / l, a[1] / l, a[2] / l]
        };
        let Some(eye) = eye_of(&screen) else { return };
        // Forward: from the eye through the screen's middle.
        let forward = norm(sub(p2, eye));
        // Up: where the screen's up points in the world (y's sign).
        if let (Some(a), Some(b2)) = (at(cx, cy, 0.5), at(cx, cy - h as f32 * 0.1, 0.5)) {
            let du = norm(sub(b2, a));
            if du[1].abs() > 0.3 {
                self.atmos.up = du[1].signum();
            }
        }
        let up = self.atmos.up;

        // The sun: the characters' brightest directional light.
        let mut sun = None;
        if let Some(l) = frame.lights {
            let mut best = 0.0f32;
            for i in 0..3 {
                let v = [l.lv[0][i], l.lv[1][i], l.lv[2][i]];
                let len = dot(v, v).sqrt();
                let col = [l.lc[i][0] / 128.0 * len, l.lc[i][1] / 128.0 * len, l.lc[i][2] / 128.0 * len];
                let s = col[0] + col[1] + col[2];
                if len > 1e-6 && s > best {
                    best = s;
                    sun = Some((norm(v), col));
                }
            }
        }
        let strength = [0.0, 0.5, 1.0, 2.2][level.min(3) as usize];
        let density = tune("density").unwrap_or(1.0 / 35_000.0) * strength;
        let base = tune("base").unwrap_or(eye[1] * up - 300.0);
        let falloff = tune("falloff").unwrap_or(2500.0);
        let sky_dist = tune("sky").unwrap_or(9000.0);
        let scatter = tune("scatter").unwrap_or(1.0);
        let shafts = tune("shafts").unwrap_or(0.6) * strength.min(1.5);
        let mut uni = AtmosU {
            world_from_pixel: wfp,
            eye: [eye[0], eye[1], eye[2], up],
            fog: [density, base, falloff, 80_000.0],
            size: [w as f32, h as f32, scatter, sky_dist],
            ..Default::default()
        };
        if let Some((dir, col)) = sun {
            // Linear sun colour, normalised to its brightest channel.
            let m = col[0].max(col[1]).max(col[2]).max(1e-4);
            let c = [col[0] / m, col[1] / m, col[2] / m];
            uni.sun = [dir[0], dir[1], dir[2], 1.0];
            uni.sun_col = [c[0].powf(2.2), c[1].powf(2.2), c[2].powf(2.2), shafts];
            let far = [eye[0] + dir[0] * 1.0e5, eye[1] + dir[1] * 1.0e5, eye[2] + dir[2] * 1.0e5];
            let s = m4::transform(&pfw, [far[0], far[1], far[2], 1.0]);
            if dot(dir, forward) > 0.05 && s[3].abs() > 1e-20 {
                let uv = [s[0] / s[3] / w as f32, s[1] / s[3] / h as f32];
                // Fade out as the sun leaves the screen.
                let off = (uv[0] - uv[0].clamp(0.0, 1.0)).abs().max((uv[1] - uv[1].clamp(0.0, 1.0)).abs());
                let vis = (1.0 - off * 2.0).clamp(0.0, 1.0);
                uni.sun_uv = [uv[0], uv[1], vis * (shafts > 0.0) as u32 as f32, 0.0];
            }
        }

        uni.sun_uv[3] = match std::env::var("SOR_FOG_VIEW").as_deref() {
            Ok("dist") => 1.0,
            Ok("haze") => 2.0,
            _ => 0.0,
        };
        if std::env::var("SOR_FOG_LOG").is_ok_and(|v| v == "1") && self.frame % 60 == 0 {
            eprintln!(
                "atmos: frame {} buffer {key:#x} {w}x{h} eye {eye:?} up {up} forward {forward:?} sun {:?} sun_uv {:?} density {density} base {base}",
                self.frame, uni.sun, uni.sun_uv
            );
        }
        // Scratch: colour copy, depth copy, half-size mask and shafts.
        let device = self.device.clone();
        if self.atmos.sized.as_ref().is_none_or(|s| s.0 != w || s.1 != h) {
            let row = (w * 4).div_ceil(256) * 256;
            let buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("atmos depth"),
                size: row as u64 * h as u64,
                usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let (hw, hh) = ((w / 2).max(1), (h / 2).max(1));
            self.atmos.sized = Some((
                w,
                h,
                image(&device, "atmos colour", w, h, FORMAT),
                image(&device, "atmos depth", w, h, DEPTH_COPY),
                image(&device, "atmos mask", hw, hh, FORMAT),
                image(&device, "atmos shafts", hw, hh, FORMAT),
                buf,
            ));
        }
        if self.atmos.sky.is_empty() {
            let (mut sw, mut sh) = (32u32, 16u32);
            loop {
                self.atmos.sky.push(image(&device, "atmos sky", sw, sh, FORMAT));
                if sw == 1 && sh == 1 {
                    break;
                }
                sw = (sw / 2).max(1);
                sh = (sh / 2).max(1);
            }
        }
        let (_, _, colour, depth, mask, shaft, buf) = self.atmos.sized.as_ref().expect("made above");
        let ext = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        enc.copy_texture_to_texture(t.tex.as_image_copy(), colour.as_image_copy(), ext);
        let row = (w * 4).div_ceil(256) * 256;
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) };
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &d._tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::DepthOnly },
            wgpu::TexelCopyBufferInfo { buffer: buf, layout },
            ext,
        );
        enc.copy_buffer_to_texture(wgpu::TexelCopyBufferInfo { buffer: buf, layout }, depth.as_image_copy(), ext);

        let ub = bytemuck::bytes_of(&uni);
        let (cv, dv, mv, shv) = (view(colour), view(depth), view(mask), view(shaft));
        let skyv: Vec<wgpu::TextureView> = self.atmos.sky.iter().map(view).collect();
        let sky_sizes: Vec<[u32; 2]> = self.atmos.sky.iter().map(|t| [t.width(), t.height()]).collect();
        let half = [mask.width(), mask.height()];
        let target_view = t.view.clone();
        let Some(mut f) = crate::native_gs::fs_hook(&mut self.scene, &self.device, &self.queue) else {
            if !self.atmos.warned {
                eprintln!("sor-render: fog and light shafts need the native full-screen passes (Vulkan or Direct3D 12); they stay off");
                self.atmos.warned = true;
            }
            return;
        };
        let hook: Hook = &mut f;
        let l = &mut self.atmos.layouts;
        let shafts_on = uni.sun_uv[2] > 0.0;
        let ok = (|| {
            if !pass(&device, l, enc, &mut *hook, FsShader::Atmos, "fs_sky", (&skyv[0], sky_sizes[0], None), ub, &[(1, &cv), (3, &dv)], true) {
                return false;
            }
            for i in 1..skyv.len() {
                if !pass(&device, l, enc, &mut *hook, FsShader::Atmos, "fs_down", (&skyv[i], sky_sizes[i], None), ub, &[(1, &skyv[i - 1])], false) {
                    return false;
                }
            }
            if shafts_on {
                if !pass(&device, l, enc, &mut *hook, FsShader::Atmos, "fs_mask", (&mv, half, None), ub, &[(1, &cv), (3, &dv)], true) {
                    return false;
                }
                if !pass(&device, l, enc, &mut *hook, FsShader::Atmos, "fs_shafts", (&shv, half, None), ub, &[(1, &mv)], true) {
                    return false;
                }
            }
            let sky1 = skyv.last().expect("chain");
            let vp = Some([0.0, 0.0, w as f32, h as f32]);
            // Without shafts the mask image stands in (shafts are off in
            // the uniforms, so it is not read for anything).
            let sh = if shafts_on { &shv } else { &mv };
            pass(&device, l, enc, &mut *hook, FsShader::Atmos, "fs_apply", (&target_view, [tw, th], vp), ub, &[(1, &cv), (3, &dv), (4, sky1), (5, sh)], true)
        })();
        if !ok && !self.atmos.warned {
            eprintln!("sor-render: fog and light shafts: a pass could not be drawn natively; they stay off this frame");
            self.atmos.warned = true;
        }
        if ok {
            self.fb_copy = None;
            self.work[0] += 1;
        }
    }

    /// Fog and light shafts: 0 off, 1 light, 2 medium, 3 heavy.
    pub fn set_fog(&mut self, level: u8) {
        self.atmos.level = level.min(3);
        self.atmos.frame = AtmosFrame::default();
    }

    /// Tone mapping: 0 off, 1 filmic (AgX), 2 ACES; and auto exposure.
    /// Turns the HUD layer on while on, so the HUD keeps its colours.
    pub fn set_tone_mapping(&mut self, curve: u8, auto_exposure: bool) {
        self.tonemap.curve = curve.min(2);
        self.tonemap.auto_exposure = auto_exposure;
        self.photo_ui();
    }

    /// What the window's presenter shows: call with the HDR mode its swap
    /// chain actually runs (Off for SDR), the paper white and the display
    /// peak. The presented picture then carries that signal
    /// ([`Renderer::present_format`]).
    pub fn set_hdr_output(&mut self, hdr: HdrDisplay) {
        self.tonemap.hdr = hdr;
        self.photo_ui();
    }

    /// The format of the presented picture: `Rgba16Float` with an HDR
    /// signal (PQ code values for HDR10, linear for scRGB), else RGBA8.
    pub fn present_format(&self) -> wgpu::TextureFormat {
        if self.hdr_active() {
            wgpu::TextureFormat::Rgba16Float
        } else {
            crate::OUT_FORMAT
        }
    }

    pub(crate) fn hdr_active(&self) -> bool {
        self.tonemap.hdr().mode != HdrOut::Off && crate::native_gs::fs_hook_available(&self.scene)
    }

    /// The HUD layer follows tone mapping / HDR (they must not touch it).
    pub(crate) fn photo_ui(&mut self) {
        let want = self.tonemap.curve() > 0 || self.tonemap.hdr().mode != HdrOut::Off;
        match (want, self.tonemap.ui_before) {
            (true, None) => {
                self.tonemap.ui_before = Some(self.ui_layer());
                self.set_ui_layer(true);
            }
            (false, Some(before)) => {
                self.tonemap.ui_before = None;
                if !self.taa.active() {
                    self.set_ui_layer(before);
                }
            }
            _ => {}
        }
    }

    /// Whether tone mapping still wants the HUD layer (anti-aliasing
    /// switching off must keep it).
    pub(crate) fn photo_wants_ui(&self) -> bool {
        self.tonemap.ui_before.is_some()
    }

    /// The tone-mapped picture standing in for `src` at present (`None`:
    /// present `src` as it is). `rect`: the picture in `src`'s texels.
    pub(crate) fn tonemap_present(&mut self, enc: &mut wgpu::CommandEncoder, src: &wgpu::Texture, rect: [f32; 4]) -> Option<wgpu::TextureView> {
        // Settings or environment may have changed: keep the HUD layer in step.
        self.photo_ui();
        let recent = self.tonemap.last_3d.is_some_and(|f| self.frame.saturating_sub(f) < 30);
        let hdr = self.hdr_active();
        if !recent || (self.tonemap.curve() == 0 && !hdr) {
            // No 3D (menus, movies): SDR stays as it is; HDR shows it at
            // paper white in the present pass.
            self.tonemap.last = None;
            return None;
        }
        let device = self.device.clone();
        let mut f = crate::native_gs::fs_hook(&mut self.scene, &self.device, &self.queue)?;
        let hook: Hook = &mut f;
        if self.tonemap.curve() == 0 {
            // HDR without a curve: the present pass maps display values to
            // paper white; nothing to draw here.
            return None;
        }
        self.tonemap.run(&device, enc, hook, src, rect).cloned()
    }

    /// The present pass's HDR fields (`present.wgsl` P.out): mode, paper
    /// white, peak.
    pub(crate) fn present_hdr_uniforms(&self) -> [f32; 4] {
        if !self.hdr_active() {
            return [0.0; 4];
        }
        let h = self.tonemap.hdr();
        [h.mode as u32 as f32, h.paper_nits, h.peak_nits, 0.0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invert_round_trips() {
        let m: m4::Mat4 = [[320.0, 0.0, 0.0, 0.0], [0.0, -224.0, 0.0, 0.0], [2048.0, 2048.0, 1.0e6, 1.0], [10.0, 20.0, -3.0e7, 5.0]];
        let inv = m4::invert(&m).unwrap();
        let id = m4::mul(&m, &inv);
        for (c, col) in id.iter().enumerate() {
            for (r, &v) in col.iter().enumerate() {
                assert!((v - if c == r { 1.0 } else { 0.0 }).abs() < 1e-2, "[{c}][{r}] = {v}");
            }
        }
    }

    #[test]
    fn names_parse() {
        assert_eq!(HdrOut::parse("HDR10"), Some(HdrOut::Hdr10));
        assert_eq!(HdrOut::parse("scrgb"), Some(HdrOut::ScRgb));
        assert_eq!(HdrOut::Off.name(), "off");
    }
}
