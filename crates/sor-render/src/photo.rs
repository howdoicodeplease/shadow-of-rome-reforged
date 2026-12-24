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

use sor_fast::HashMap;

use sor_native::items::{Camera, ModelLights};
use sor_native_rhi::fs::{FsBinding, FsPass, FsShader};

use crate::Renderer;

/// Tone mapping settings, in `Settings`/ini order.
pub const TONE_MAPPING: [&str; 3] = ["off", "filmic", "aces"];
/// Atmosphere (fog and light shafts) levels, in ini order.
pub const FOG_LEVELS: [&str; 4] = ["off", "light", "medium", "heavy"];
/// HDR output modes, in ini order.
pub const HDR_MODES: [&str; 3] = ["off", "hdr10", "scrgb"];
/// Motion blur levels, in ini order.
pub const MOTION_BLUR: [&str; 3] = ["off", "low", "high"];
/// Lens glare / chromatic aberration / vignette levels, in ini order.
pub const LENS_LEVELS: [&str; 3] = ["off", "low", "high"];

pub(crate) const FORMAT: gpu::TextureFormat = gpu::TextureFormat::Rgba16Float;
pub(crate) const DEPTH_COPY: gpu::TextureFormat = gpu::TextureFormat::R32Float;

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
pub(crate) fn image(device: &gpu::Device, label: &str, w: u32, h: u32, format: gpu::TextureFormat) -> gpu::Texture {
    device.create_texture(&gpu::TextureDescriptor {
        label: Some(label),
        size: gpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: gpu::TextureDimension::D2,
        format,
        usage: gpu::TextureUsages::TEXTURE_BINDING
            | gpu::TextureUsages::COPY_DST
            | gpu::TextureUsages::COPY_SRC
            | if format == DEPTH_COPY { gpu::TextureUsages::empty() } else { gpu::TextureUsages::RENDER_ATTACHMENT },
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

pub(crate) fn view(t: &gpu::Texture) -> gpu::TextureView {
    t.create_view(&Default::default())
}

pub(crate) type Hook<'h> = &'h mut dyn FnMut(&mut gpu::CommandEncoder, &FsPass) -> bool;

/// Hand-over bind group layouts (textures only), by binding list.
#[derive(Default)]
pub(crate) struct Layouts(HashMap<Vec<u32>, gpu::BindGroupLayout>);

impl Layouts {
    fn get(&mut self, device: &gpu::Device, bindings: &[u32]) -> &gpu::BindGroupLayout {
        self.0.entry(bindings.to_vec()).or_insert_with(|| {
            let entries: Vec<gpu::BindGroupLayoutEntry> = bindings
                .iter()
                .map(|&b| gpu::BindGroupLayoutEntry {
                    binding: b,
                    visibility: gpu::ShaderStages::FRAGMENT,
                    ty: gpu::BindingType::Texture {
                        sample_type: gpu::TextureSampleType::Float { filterable: false },
                        view_dimension: gpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                })
                .collect();
            device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor { label: Some("photo hand-over"), entries: &entries })
        })
    }
}

/// One full-screen pass: hand-over, then the native backend records it.
/// False: not drawn (no backend for it, or the format is not supported).
#[allow(clippy::too_many_arguments)]
pub(crate) fn pass(
    device: &gpu::Device,
    layouts: &mut Layouts,
    enc: &mut gpu::CommandEncoder,
    hook: Hook,
    shader: FsShader,
    entry: &'static str,
    dst: (&gpu::TextureView, [u32; 2], Option<[f32; 4]>),
    uniforms: &[u8],
    textures: &[(u32, &gpu::TextureView)],
    sampler: bool,
) -> bool {
    let ids: Vec<u32> = textures.iter().map(|t| t.0).collect();
    let layout = layouts.get(device, &ids);
    let entries: Vec<gpu::BindGroupEntry> =
        textures.iter().map(|&(b, v)| gpu::BindGroupEntry { binding: b, resource: gpu::BindingResource::TextureView(v) }).collect();
    let bind = device.create_bind_group(&gpu::BindGroupDescriptor { label: Some("photo hand-over"), layout, entries: &entries });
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

/// `SOR_LENS_TUNE=threshold=0.5`: lens debug values.
fn tune_lens(name: &str) -> Option<f32> {
    let v = sor_fast::env::var("SOR_LENS_TUNE").ok()?;
    v.split(',').find_map(|kv| {
        let (k, x) = kv.split_once('=')?;
        (k.trim() == name).then(|| x.trim().parse().ok()).flatten()
    })
}

fn tune(name: &str) -> Option<f32> {
    let v = sor_fast::env::var("SOR_FOG_TUNE").ok()?;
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
    hud: [f32; 4],
    sig: [f32; 4],
    at: [f32; 4],
    from: [f32; 4],
}

/// Everything after the upscaler drawn in one pass ([`Tonemap::show`]).
pub(crate) struct Show<'a> {
    /// The upscaled picture, and the sharpening it still needs (0 none).
    pub src: &'a gpu::Texture,
    pub sharpen: f32,
    /// It is Ray Reconstruction's linear light (`rr_up_resolve`).
    pub linear: bool,
    /// The part of it shown, texels (x, y, w, h).
    pub rect: [f32; 4],
    /// Apply the tone curve (3D is on screen and a curve is set).
    pub tone: bool,
    /// The HUD layer at the render size, and shown texel -> its texel
    /// (scale, offset).
    pub hud: &'a gpu::TextureView,
    pub hud_map: [f32; 4],
    /// The layer's floor and ceiling, when it needs them (`sor_ui`).
    pub bounds: Option<(&'a gpu::TextureView, &'a gpu::TextureView)>,
    /// `Renderer::present_hdr_uniforms`.
    pub signal: [f32; 4],
    pub dst: &'a gpu::TextureView,
    pub size: [u32; 2],
    pub viewport: [f32; 4],
    pub format: gpu::TextureFormat,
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
    chain: Vec<gpu::Texture>,
    expo: Vec<gpu::Texture>,
    cur: usize,
    fresh: bool,
    /// The camera of the picture being drawn (its first main 3D item's) and
    /// the last picture's eye and forward: exposure follows the place, not
    /// the direction looked in ([`walked`]).
    camera: Option<Camera>,
    stood: Option<([f32; 3], [f32; 3])>,
    /// The picture being shown is an in-between one (`replay`).
    pub(crate) between: bool,
    /// Auto exposure was on for the last picture.
    was_auto: bool,
    /// `fs_show_bounds` has drawn once: its pipeline is there.
    pub(crate) bounds_ready: bool,
    out: Option<gpu::Texture>,
    out_view: Option<gpu::TextureView>,
    out_idle: crate::upscale::Idle,
    last: Option<std::time::Instant>,
    layouts: Layouts,
    warned: bool,
    /// Lens look: output (size of the source) and half-size bright and
    /// soft images (size of the shown rectangle).
    lens_out: Option<(gpu::Texture, gpu::TextureView)>,
    lens_half: Option<(gpu::Texture, gpu::Texture)>,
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
            camera: None,
            stood: None,
            between: false,
            was_auto: false,
            bounds_ready: false,
            out: None,
            out_view: None,
            out_idle: Default::default(),
            last: None,
            layouts: Layouts::default(),
            warned: false,
            lens_out: None,
            lens_half: None,
        }
    }
}

/// `SOR_EXPOSURE_TURN=1`: auto exposure follows whatever the camera looks
/// at, as before (the whole picture changes when it turns).
fn exposure_turns() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_EXPOSURE_TURN").is_ok_and(|v| v.trim() == "1"))
}

/// The eye and forward direction of a perspective screen matrix (its w row
/// grows along the view).
fn stand_of(screen: &m4::Mat4) -> Option<([f32; 3], [f32; 3])> {
    let f = [screen[0][3], screen[1][3], screen[2][3]];
    let l = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt();
    let eye = eye_of(screen)?;
    (l > 1e-12 && eye.iter().all(|v| v.is_finite())).then(|| (eye, f.map(|v| v / l)))
}

/// How far (world units, about a centimetre each) the player went between
/// two pictures, from their cameras alone. The camera circles a point some
/// way in front of it, so that point is what is followed; how far in front
/// changes with walls and aiming, so what a turn could account for is taken
/// off.
fn walked(a: ([f32; 3], [f32; 3]), b: ([f32; 3], [f32; 3])) -> f32 {
    const AHEAD: f32 = 350.0;
    const SLACK: f32 = 300.0;
    let len = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let d = |i: usize| (b.0[i] + b.1[i] * AHEAD) - (a.0[i] + a.1[i] * AHEAD);
    let turn = len([0, 1, 2].map(|i| b.1[i] - a.1[i]));
    (len([d(0), d(1), d(2)]) - turn * SLACK).max(0.0)
}

impl Tonemap {
    /// The curve in use (`SOR_TONEMAP` over the setting).
    pub(crate) fn curve(&self) -> u8 {
        match sor_fast::env::var("SOR_TONEMAP").ok().as_deref().map(str::trim) {
            Some(v) => TONE_MAPPING.iter().position(|&n| n == v).map(|i| i as u8).unwrap_or(self.curve),
            None => self.curve,
        }
    }

    fn auto(&self) -> bool {
        match sor_fast::env::var("SOR_AUTO_EXPOSURE").as_deref() {
            Ok("0") => false,
            Ok("1") => true,
            _ => self.auto_exposure,
        }
    }

    /// The HDR signal in use (`SOR_HDR` over the presenter's).
    pub(crate) fn hdr(&self) -> HdrDisplay {
        let mut h = self.hdr;
        if let Some(m) = sor_fast::env::var("SOR_HDR").ok().and_then(|v| HdrOut::parse(&v)) {
            h.mode = m;
        }
        h
    }

    fn sized(&mut self, device: &gpu::Device) {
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
    /// Lens glare, chromatic aberration and vignette on `src`'s shown
    /// rectangle, into a picture of its own (None: not drawn).
    #[allow(clippy::too_many_arguments)]
    fn lens(
        &mut self,
        device: &gpu::Device,
        enc: &mut gpu::CommandEncoder,
        hook: Hook,
        src: &gpu::Texture,
        rect: [f32; 4],
        lens: [u8; 3],
        linear: bool,
    ) -> Option<gpu::TextureView> {
        if src.format() != FORMAT || rect[2] < 2.0 || rect[3] < 2.0 {
            return None;
        }
        let (w, h) = (src.width(), src.height());
        if self.lens_out.as_ref().is_none_or(|t| t.0.width() != w || t.0.height() != h) {
            let t = image(device, "lens out", w, h, FORMAT);
            let v = view(&t);
            self.lens_out = Some((t, v));
        }
        let (hw, hh) = (((rect[2] / 2.0) as u32).max(1), ((rect[3] / 2.0) as u32).max(1));
        if self.lens_half.as_ref().is_none_or(|t| t.0.width() != hw || t.0.height() != hh) {
            self.lens_half = Some((image(device, "lens bright", hw, hh, FORMAT), image(device, "lens soft", hw, hh, FORMAT)));
        }
        let u = LensU {
            rect,
            lens: [
                [0.0, 1.0, 2.2][lens[0] as usize],
                [0.0, 0.004, 0.009][lens[1] as usize],
                [0.0, 0.35, 0.65][lens[2] as usize],
                tune_lens("threshold").unwrap_or(0.55),
            ],
            misc: [linear as u32 as f32, 0.0, 0.0, 0.0],
        };
        let ub = bytemuck::bytes_of(&u);
        let (bt, st) = self.lens_half.as_ref().expect("made above");
        let (bv, sv, srcv) = (view(bt), view(st), view(src));
        let half = [hw, hh];
        let out = self.lens_out.as_ref().expect("made above").1.clone();
        let l = &mut self.layouts;
        let vp = Some([rect[0], rect[1], rect[2], rect[3]]);
        let ok = (lens[0] == 0
            || (pass(device, l, enc, &mut *hook, FsShader::Lens, "fs_bright", (&bv, half, None), ub, &[(1, &srcv)], true)
                && pass(device, l, enc, &mut *hook, FsShader::Lens, "fs_soft", (&sv, half, None), ub, &[(1, &bv)], true)))
            && pass(device, l, enc, &mut *hook, FsShader::Lens, "fs_lens", (&out, [w, h], vp), ub, &[(1, &srcv), (4, &sv)], true);
        if !ok {
            if !self.warned {
                eprintln!("sor-render: the lens look needs the native full-screen passes (Vulkan or Direct3D 12); it stays off");
                self.warned = true;
            }
            return None;
        }
        Some(out)
    }

    /// Measures the picture's exposure and eases the one in use towards it:
    /// the uniforms for the curve and the 1x1 exposure to use (`None`:
    /// nothing to do, or not possible). `sharpen`: sharpening `src` still
    /// needs, measured as if it had it.
    fn measure(&mut self, device: &gpu::Device, enc: &mut gpu::CommandEncoder, hook: Hook, src: &gpu::Texture, rect: [f32; 4], sharpen: f32, linear: bool) -> Option<(ToneU, gpu::TextureView)> {
        let curve = self.curve();
        let hdr = self.hdr();
        if curve == 0 && hdr.mode == HdrOut::Off {
            return None;
        }
        if src.format() != FORMAT {
            return None;
        }
        self.sized(device);
        // Auto exposure off: the exposure is 0 for good once one pass has
        // written it. An in-between picture keeps the one of the game
        // picture just before it: the next eases over the whole time since.
        // `SOR_EXPOSE_ALL=1`: every picture measured (the old way).
        let auto = self.auto();
        self.fresh |= std::mem::replace(&mut self.was_auto, auto) != auto && !auto;
        let recent = self.last.is_some_and(|t| t.elapsed().as_millis() < 40);
        let keep = !self.fresh && (!auto || self.between && recent) && !std::env::var("SOR_EXPOSE_ALL").is_ok_and(|v| v == "1");
        if keep {
            self.camera = None;
            return Some((self.uniforms(&hdr, curve, rect, sharpen, linear), view(&self.expo[self.cur])));
        }
        let now = std::time::Instant::now();
        let dt = self.last.map(|t| (now - t).as_secs_f32()).unwrap_or(0.0).clamp(0.0, 0.25);
        self.last = Some(now);
        // Turning the camera on the spot must not change the light: once the
        // exposure has settled (`fs_adapt`: after a load, a fade or a cut)
        // it moves on with the ground covered, and only very slowly by time.
        let fast = 1.0 - (-dt * 1.6).exp();
        let (step, cut) = if exposure_turns() {
            (fast, false)
        } else {
            let now = self.camera.take().and_then(|c| stand_of(&screen_matrix(&c)));
            let moved = match (now, self.stood) {
                (Some(a), Some(b)) => walked(b, a),
                _ => 0.0,
            };
            if now.is_some() {
                self.stood = now;
            }
            ((1.0 - (-dt * 0.04 - moved / 800.0).exp()).min(fast), moved > 600.0)
        };
        let mut u = self.uniforms(&hdr, curve, rect, sharpen, linear);
        u.look[2] = step;
        u.misc = [self.fresh as u32 as f32, u.misc[1], fast, if cut { -1.0 } else { dt }];
        let ub = bytemuck::bytes_of(&u);
        let src_view = view(src);
        let views: Vec<gpu::TextureView> = self.chain.iter().map(view).collect();
        let ev: Vec<gpu::TextureView> = self.expo.iter().map(view).collect();
        let size = |t: &gpu::Texture| [t.width(), t.height()];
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
            true
        })();
        if !ok {
            self.failed();
            return None;
        }
        self.fresh = false;
        Some((u, ev[self.cur].clone()))
    }

    /// The passes' uniforms, but for the exposure's step (`measure`).
    fn uniforms(&self, hdr: &HdrDisplay, curve: u8, rect: [f32; 4], sharpen: f32, linear: bool) -> ToneU {
        let paper_scale = hdr.peak_nits / hdr.paper_nits.max(1.0);
        ToneU {
            rect,
            mode: [
                curve.max(1) as f32,
                if self.auto() { 0.5 } else { 0.0 },
                (hdr.mode != HdrOut::Off) as u32 as f32,
                paper_scale.max(1.0),
            ],
            // AgX is soft and pale on its own: a little more colour and
            // contrast (tuned on arena shots); ACES as it is.
            look: [0.0, 0.5, 0.0, if curve == 2 { 1.0 } else { 1.25 }],
            misc: [0.0, if curve == 2 { 1.0 } else { 1.12 }, 0.0, 0.0],
            // w: how far up the exposure may go (EV): not at all at night.
            at: [0.0, 0.0, sharpen, if sor_native::rt::relight::night() { 0.0 } else { 1.0 }],
            from: [linear as u32 as f32, 0.0, 0.0, 0.0],
            ..Default::default()
        }
    }

    /// Ray Reconstruction's linear `src` as display values into `dst`.
    pub(crate) fn display(&mut self, device: &gpu::Device, enc: &mut gpu::CommandEncoder, hook: Hook, src: &gpu::TextureView, dst: &gpu::TextureView, size: [u32; 2]) -> bool {
        let u = ToneU { from: [1.0, 0.0, 0.0, 0.0], ..Default::default() };
        pass(device, &mut self.layouts, enc, hook, FsShader::Tonemap, "fs_display", (dst, size, None), bytemuck::bytes_of(&u), &[(1, src)], false)
    }

    fn failed(&mut self) {
        if !self.warned {
            eprintln!("sor-render: tone mapping needs the native full-screen passes (Vulkan or Direct3D 12); it stays off");
            self.warned = true;
        }
        self.fresh = true;
    }

    /// Frees the tone mapped picture once unused for a while.
    pub(crate) fn drop_idle(&mut self) {
        if self.out_idle.over() {
            self.out = None;
            self.out_view = None;
        }
    }

    pub(crate) fn run(
        &mut self,
        device: &gpu::Device,
        enc: &mut gpu::CommandEncoder,
        hook: Hook,
        src: &gpu::Texture,
        rect: [f32; 4],
    ) -> Option<&gpu::TextureView> {
        let (u, ev) = self.measure(device, enc, &mut *hook, src, rect, 0.0, false)?;
        let (w, h) = (src.width(), src.height());
        self.out_idle.used();
        if self.out.as_ref().is_none_or(|t| t.width() != w || t.height() != h) {
            let t = image(device, "tonemap out", w, h, FORMAT);
            self.out_view = Some(view(&t));
            self.out = Some(t);
        }
        let out = self.out_view.as_ref().expect("made above");
        let vp = Some([rect[0], rect[1], rect[2].max(1.0), rect[3].max(1.0)]);
        if !pass(device, &mut self.layouts, enc, hook, FsShader::Tonemap, "fs_tone", (out, [w, h], vp), bytemuck::bytes_of(&u), &[(1, &view(src)), (3, &ev)], false) {
            self.failed();
            return None;
        }
        self.out_view.as_ref()
    }

    /// Sharpening, tone mapping, the HUD layer brought up to size and the
    /// display's signal in one pass into the presented picture, in place of
    /// a full-size pass and picture each. False: not drawn.
    pub(crate) fn show(&mut self, device: &gpu::Device, enc: &mut gpu::CommandEncoder, hook: Hook, s: &Show) -> bool {
        if s.src.format() != FORMAT {
            return false;
        }
        let (mut u, ev) = if s.tone {
            match self.measure(device, enc, &mut *hook, s.src, s.rect, s.sharpen, s.linear) {
                Some(m) => m,
                None => return false,
            }
        } else {
            self.last = None;
            self.camera = None;
            self.sized(device);
            (ToneU { misc: [0.0, 1.0, 0.0, 0.0], from: [s.linear as u32 as f32, 0.0, 0.0, 0.0], ..Default::default() }, view(&self.expo[self.cur]))
        };
        u.hud = s.hud_map;
        u.sig = s.signal;
        u.at = [(s.rect[0] - s.viewport[0]).round(), (s.rect[1] - s.viewport[1]).round(), s.sharpen, s.tone as u32 as f32];
        let src = view(s.src);
        let mut textures = vec![(1, &src), (3, &ev), (4, s.hud)];
        if let Some((floor, ceiling)) = s.bounds {
            textures.extend([(5, floor), (6, ceiling)]);
        }
        let ids: Vec<u32> = textures.iter().map(|t| t.0).collect();
        let layout = self.layouts.get(device, &ids);
        let entries: Vec<gpu::BindGroupEntry> = textures.iter().map(|&(b, v)| gpu::BindGroupEntry { binding: b, resource: gpu::BindingResource::TextureView(v) }).collect();
        let bind = device.create_bind_group(&gpu::BindGroupDescriptor { label: Some("show hand-over"), layout, entries: &entries });
        let mut bindings: Vec<(u32, FsBinding)> = textures.iter().map(|&(b, v)| (b, FsBinding::Texture(v))).collect();
        bindings.insert(1, (2, FsBinding::LinearClamp));
        crate::post::hand_over(enc, s.dst, true, &bind);
        hook(
            enc,
            &FsPass {
                shader: FsShader::Tonemap,
                entry: if s.bounds.is_some() { "fs_show_bounds" } else { "fs_show" },
                blend: None,
                format: s.format,
                dst: s.dst,
                size: s.size,
                viewport: Some(s.viewport),
                uniforms: bytemuck::bytes_of(&u),
                bindings,
            },
        )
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
    pub(crate) counts: Vec<((u32, u32), usize)>,
    pub(crate) camera: Option<(Camera, bool)>,
    pub(crate) lights: Option<ModelLights>,
}

/// Height fog and light shafts (state between frames).
pub(crate) struct Atmos {
    /// 0 off .. 3 heavy ([`FOG_LEVELS`]).
    pub(crate) level: u8,
    pub(crate) frame: AtmosFrame,
    /// Up along world y: +1 or -1, as last seen.
    up: f32,
    sky: Vec<gpu::Texture>,
    sized: Option<(u32, u32, gpu::Texture, gpu::Texture, gpu::Texture, gpu::Texture, gpu::Buffer)>,
    layouts: Layouts,
    warned: bool,
    /// Motion blur: 0 off, 1 low, 2 high ([`MOTION_BLUR`]).
    pub(crate) blur: u8,
    /// Last real frame's camera (world -> texel), eye, frame number and
    /// size, for motion blur of texels no native 3D drew (sky, GS draws).
    prev: Option<PrevFrame>,
    /// Renderer frame of the last camera cut (`taa_frame_parts`): no blur.
    pub(crate) cut_at: Option<u64>,
    /// Motion blur scratch: (width, height, tile size, velocity, tile max
    /// across, tile max, neighbourhood max).
    blur_tex: Option<(u32, u32, u32, [gpu::Texture; 4])>,
    /// Lens glare, chromatic aberration, vignette: each 0 off, 1 low,
    /// 2 high ([`LENS_LEVELS`]).
    pub(crate) lens: [u8; 3],
    /// Depth of field, focus blur and mist (`depth_fx`).
    pub(crate) depth_fx: crate::depth_fx::DepthFx,
}

struct PrevFrame {
    pfw: m4::Mat4,
    eye: [f32; 3],
    frame: u64,
    size: (u32, u32),
}

/// One frame's motion blur (`Atmos::motion_blur`).
struct BlurJob<'a> {
    /// The frame buffer (texture, view).
    target: (&'a gpu::Texture, &'a gpu::TextureView),
    /// The 3D area at its top, in texels.
    area: (u32, u32),
    /// Texels per GS pixel.
    k: [f32; 2],
    /// GS pixel -> texel scale (with the depth scale).
    sc: m4::Mat4,
    camera: &'a Camera,
    pfw: m4::Mat4,
    wfp: m4::Mat4,
    eye: [f32; 3],
    level: u8,
    frame: u64,
    real: bool,
    motion: Option<&'a gpu::TextureView>,
    cam_move: Option<(m4::Mat4, m4::Mat4, m4::Mat4)>,
    taa_on: bool,
}

/// Shutter (share of a game tick) and longest blur radius (share of the
/// picture width) per level.
const BLUR_SHUTTER: [f32; 3] = [0.0, 0.4, 0.75];
const BLUR_RADIUS: [f32; 3] = [0.0, 0.015, 0.025];

impl Atmos {
    /// Motion blur of `job.target`'s 3D area (see `blur.wgsl`). The
    /// colour copy (`sized`) must exist; false: nothing drawn.
    fn motion_blur(&mut self, device: &gpu::Device, enc: &mut gpu::CommandEncoder, hook: Hook, job: BlurJob) -> bool {
        let (w, h) = job.area;
        let lv = job.level.min(2) as usize;
        let shutter = tune_blur("shutter").unwrap_or(BLUR_SHUTTER[lv]);
        let radius = (tune_blur("radius").unwrap_or(BLUR_RADIUS[lv]) * w as f32).max(4.0);
        let tile = (radius.ceil() as u32).clamp(8, 96);
        // One tick back for the camera: last real frame's camera, or for
        // an in-between frame the camera's move one tick back from the
        // moment drawn.
        let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let (prev, cam_ok) = if job.real {
            match self.prev.as_ref().filter(|q| {
                let m = sub(q.eye, job.eye);
                q.size == (w, h) && (1..=2).contains(&job.frame.saturating_sub(q.frame)) && m[0] * m[0] + m[1] * m[1] + m[2] * m[2] < 600.0 * 600.0
            }) {
                Some(q) => (q.pfw, true),
                None => (job.pfw, false),
            }
        } else {
            match job.cam_move.and_then(|(mws, _, mback)| sor_native::interp::inverse(&mws).map(|i| sor_native::interp::mul(&mback, &i))) {
                Some(d) => {
                    let mut c = *job.camera;
                    c.ws = sor_native::interp::mul(&d, &c.ws);
                    (m4::mul(&job.sc, &screen_matrix(&c)), true)
                }
                None => (job.pfw, true),
            }
        };
        if job.motion.is_none() && !cam_ok {
            return false;
        }
        let (cw, ch) = (w.div_ceil(tile), h.div_ceil(tile));
        if self.blur_tex.as_ref().is_none_or(|b| (b.0, b.1, b.2) != (w, h, tile)) {
            self.blur_tex = Some((
                w,
                h,
                tile,
                [
                    image(device, "blur velocity", w, h, FORMAT),
                    image(device, "blur tiles across", cw, h, FORMAT),
                    image(device, "blur tiles", cw, ch, FORMAT),
                    image(device, "blur neighbourhood", cw, ch, FORMAT),
                ],
            ));
        }
        let Some((_, _, _, _, _, _, _)) = self.sized.as_ref() else { return false };
        let s = self.sized.as_ref().expect("checked");
        let (colour, depth) = (view(&s.2), view(&s.3));
        let ext = gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        enc.copy_texture_to_texture(job.target.0.as_image_copy(), s.2.as_image_copy(), ext);
        let bt = &self.blur_tex.as_ref().expect("made above").3;
        let [vel, tx, tl, nb] = [view(&bt[0]), view(&bt[1]), view(&bt[2]), view(&bt[3])];
        let uni = BlurU {
            world_from_pixel: job.wfp,
            prev_pixel_from_world: prev,
            eye: [job.eye[0], job.eye[1], job.eye[2], 0.0],
            size: [w as f32, h as f32, shutter, radius],
            motion: [job.motion.is_some() as u32 as f32, job.k[0], job.k[1], tile as f32],
            misc: [cam_ok as u32 as f32, job.taa_on as u32 as f32, (job.frame % 64) as f32, if lv >= 2 { 15.0 } else { 11.0 }],
        };
        let ub = bytemuck::bytes_of(&uni);
        // Without motion vectors the depth copy stands in (not read).
        let mv = job.motion.unwrap_or(&depth);
        let l = &mut self.layouts;
        let (tw, th) = (job.target.0.width(), job.target.0.height());
        pass(device, l, enc, &mut *hook, FsShader::Blur, "fs_vel", (&vel, [w, h], None), ub, &[(3, &depth), (4, mv)], true)
            && pass(device, l, enc, &mut *hook, FsShader::Blur, "fs_tile_x", (&tx, [cw, h], None), ub, &[(5, &vel)], true)
            && pass(device, l, enc, &mut *hook, FsShader::Blur, "fs_tile_y", (&tl, [cw, ch], None), ub, &[(5, &tx)], true)
            && pass(device, l, enc, &mut *hook, FsShader::Blur, "fs_neighbor", (&nb, [cw, ch], None), ub, &[(5, &tl)], true)
            && pass(
                device,
                l,
                enc,
                &mut *hook,
                FsShader::Blur,
                "fs_blur",
                (job.target.1, [tw, th], Some([0.0, 0.0, w as f32, h as f32])),
                ub,
                &[(1, &colour), (5, &vel), (6, &nb)],
                true,
            )
    }
}

/// `SOR_BLUR_TUNE=shutter=0.5,radius=0.03`: motion blur debug values.
fn tune_blur(name: &str) -> Option<f32> {
    let v = sor_fast::env::var("SOR_BLUR_TUNE").ok()?;
    v.split(',').find_map(|kv| {
        let (k, x) = kv.split_once('=')?;
        (k.trim() == name).then(|| x.trim().parse().ok()).flatten()
    })
}

impl Default for Atmos {
    fn default() -> Self {
        Atmos {
            level: 0,
            frame: AtmosFrame::default(),
            up: -1.0,
            sky: Vec::new(),
            sized: None,
            layouts: Layouts::default(),
            warned: false,
            blur: 0,
            prev: None,
            cut_at: None,
            blur_tex: None,
            lens: [0; 3],
            depth_fx: Default::default(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct BlurU {
    world_from_pixel: [[f32; 4]; 4],
    prev_pixel_from_world: [[f32; 4]; 4],
    eye: [f32; 4],
    /// Picture size in texels, shutter (share of a game tick), longest
    /// blur radius in texels.
    size: [f32; 4],
    /// Motion vectors given (1/0), texels per GS pixel x and y, tile size.
    motion: [f32; 4],
    /// Camera motion usable (1/0), motion vectors exact-zero = none (TAA
    /// on: no marker), frame (noise), samples.
    misc: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LensU {
    rect: [f32; 4],
    lens: [f32; 4],
    misc: [f32; 4],
}

impl Atmos {
    /// Lens levels (`SOR_LENS=glare,ca,vignette` over the settings, each 0-2).
    pub(crate) fn lens(&self) -> [u8; 3] {
        match sor_fast::env::var("SOR_LENS") {
            Ok(v) => {
                let mut out = self.lens;
                for (i, p) in v.split(',').take(3).enumerate() {
                    if let Ok(n) = p.trim().parse::<u8>() {
                        out[i] = n.min(2);
                    }
                }
                out
            }
            Err(_) => self.lens,
        }
    }

    /// Motion blur level (`SOR_MOTION_BLUR` over the setting).
    pub(crate) fn blur(&self) -> u8 {
        match sor_fast::env::var("SOR_MOTION_BLUR").ok().as_deref().map(str::trim) {
            Some(v) => MOTION_BLUR.iter().position(|&n| n == v).map(|i| i as u8).unwrap_or(self.blur),
            None => self.blur,
        }
    }

    pub(crate) fn level(&self) -> u8 {
        match sor_fast::env::var("SOR_FOG").ok().as_deref().map(str::trim) {
            Some(v) => FOG_LEVELS.iter().position(|&n| n == v).map(|i| i as u8).unwrap_or(self.level),
            None => self.level,
        }
    }
}

/// Column-major 4x4 helpers (`m[column][row]`), in f64 where it matters.
pub mod m4 {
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
pub(crate) fn depth_scale(psm: u8) -> f32 {
    match psm {
        0x30 => 1.0 / 4_294_967_296.0,
        0x31 => 1.0 / 16_777_216.0,
        _ => 1.0 / 65_536.0,
    }
}

/// The eye of a perspective screen matrix: the point it sends to
/// x = y = w = 0 (rows x, y, w solved in f64).
pub(crate) fn eye_of(ws: &m4::Mat4) -> Option<[f32; 3]> {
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
pub(crate) fn screen_matrix(c: &Camera) -> m4::Mat4 {
    let mut m = c.ws;
    for col in &mut m {
        col[0] -= c.offset[0] * col[3];
        col[1] -= c.offset[1] * col[3];
    }
    m
}

impl Renderer {
    /// Notes the main camera for the exposure (not a floor's or the
    /// water's mirrored one); the first of a picture counts.
    pub(crate) fn exposure_camera(&mut self, camera: Option<&Camera>) {
        if self.tonemap.camera.is_none() {
            self.tonemap.camera = camera.copied();
        }
    }

    /// Notes a native 3D item for the atmosphere and tone mapping
    /// (`native_scene`): where it was drawn, its camera, and for
    /// characters their lights.
    pub(crate) fn photo_note(&mut self, key: u32, zkey: u32, camera: Option<&Camera>, lights: Option<&ModelLights>) {
        // Field of view centre for EE-projected 3D (`wide::Layout::world_cy`).
        if let Some(c) = camera {
            self.wide.centre_y = Some(2048.0 - c.offset[1]);
        }
        if self.fg.on {
            if let Some(c) = camera {
                self.fg.camera = Some(*c);
            }
        }
        self.tonemap.last_3d = Some(self.frame);
        // The physical sky (`sky.rs`) reads these notes too.
        if !self.atmos_on() && !self.world_fx_on() && !self.sky_on()
            && !crate::embers::embers_on()
            && !crate::fixtures::fixtures_on()
            && !self.smoke_on()
        {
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

    /// Whether the atmosphere, depth effects or motion blur run after the frame's 3D
    /// (see `rt_points`).
    pub(crate) fn atmos_on(&self) -> bool {
        self.atmos.level() > 0 || self.atmos.blur() > 0 || self.atmos.depth_fx.on()
    }

    /// Draws the atmosphere into this frame's main 3D buffer.
    pub(crate) fn atmos_run(&mut self, enc: &mut gpu::CommandEncoder, b: &mut crate::Batch) {
        let frame = std::mem::take(&mut self.atmos.frame);
        let level = self.atmos.level();
        let blur = self.atmos.blur();
        // Depth of field, focus blur, mist: not in a VR eye (the eyes focus
        // for themselves, and a blur they do not control tires them).
        let real = self.replay.alpha.is_none();
        let cut = self.atmos.cut_at == Some(self.frame);
        let depth_fx = self.atmos.depth_fx.begin(real, cut) && !self.vr_eye();
        if level == 0 && blur == 0 {
            self.atmos.prev = None;
            if !depth_fx {
                return;
            }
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

        uni.sun_uv[3] = match sor_fast::env::var("SOR_FOG_VIEW").as_deref() {
            Ok("dist") => 1.0,
            Ok("haze") => 2.0,
            _ => 0.0,
        };
        if sor_fast::env::var("SOR_FOG_LOG").is_ok_and(|v| v == "all" || (v == "1" && self.frame % 60 == 0)) {
            eprintln!(
                "atmos: frame {} buffer {key:#x} {w}x{h} eye {eye:?} up {up} forward {forward:?} sun {:?} sun_col {:?} sun_uv {:?} density {density} base {base}",
                self.frame, uni.sun, uni.sun_col, uni.sun_uv
            );
        }
        // Scratch: colour copy, depth copy, half-size mask and shafts.
        let device = self.device.clone();
        if self.atmos.sized.as_ref().is_none_or(|s| s.0 != w || s.1 != h) {
            let row = (w * 4).div_ceil(256) * 256;
            let buf = device.create_buffer(&gpu::BufferDescriptor {
                label: Some("atmos depth"),
                size: row as u64 * h as u64,
                usage: gpu::BufferUsages::COPY_SRC | gpu::BufferUsages::COPY_DST,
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
        let ext = gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        enc.copy_texture_to_texture(t.tex.as_image_copy(), colour.as_image_copy(), ext);
        let row = (w * 4).div_ceil(256) * 256;
        let layout = gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) };
        enc.copy_texture_to_buffer(
            gpu::TexelCopyTextureInfo { texture: &d._tex, mip_level: 0, origin: gpu::Origin3d::ZERO, aspect: gpu::TextureAspect::DepthOnly },
            gpu::TexelCopyBufferInfo { buffer: buf, layout },
            ext,
        );
        enc.copy_buffer_to_texture(gpu::TexelCopyBufferInfo { buffer: buf, layout }, depth.as_image_copy(), ext);

        let ub = bytemuck::bytes_of(&uni);
        let (cv, dv, mv, shv) = (view(colour), view(depth), view(mask), view(shaft));
        let skyv: Vec<gpu::TextureView> = self.atmos.sky.iter().map(view).collect();
        let sky_sizes: Vec<[u32; 2]> = self.atmos.sky.iter().map(|t| [t.width(), t.height()]).collect();
        let half = [mask.width(), mask.height()];
        let target_view = t.view.clone();
        // Motion blur inputs: this frame's motion vectors, and for an
        // in-between frame the camera's move (`replay`).
        let motion = if blur > 0 { self.motion_now(key) } else { None };
        let cam_move = self.replay.cam_move;
        let taa_on = self.taa.active();
        let frame_no = self.frame;
        // Game time, between ticks too.
        let time = (frame_no as f64 % 216_000.0 + self.replay.alpha.map_or(0.0, |a| a as f64 - 1.0)) as f32 / 60.0;
        let t = &self.targets[&key];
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
        let ok = level == 0 || (|| {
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
        // Mist, depth of field and focus blur, on the picture with its fog.
        let (mut deep, mut late) = (false, false);
        if ok && depth_fx {
            let job = crate::depth_fx::Job { target: (&t.tex, &target_view), area: (w, h), colour, depth: &dv, wfp, eye, forward, up, time };
            crate::gpu_prof::mark(&mut self.gprof, enc, "depth fx: copies");
            let mist = self.atmos.depth_fx.draw_mist(&device, enc, &mut *hook, &job);
            crate::gpu_prof::mark(&mut self.gprof, enc, "depth fx: mist");
            // With anti-aliasing the lens blur goes over its result.
            let wait = if taa_on && crate::pc_frame::pc_aa() { self.atmos.depth_fx.wait(&device, real, &job, self.taa.jitter()) } else { crate::depth_fx::Wait::Now };
            late = wait == crate::depth_fx::Wait::Later;
            let lens = wait == crate::depth_fx::Wait::Now && self.atmos.depth_fx.draw_blur(&device, enc, &mut *hook, &job);
            crate::gpu_prof::mark(&mut self.gprof, enc, "depth fx: lens blur");
            deep = mist || lens;
        }
        // Motion blur: on the picture as it is now (fog included).
        let mut blurred = false;
        if ok && blur > 0 && self.atmos.cut_at != Some(frame_no) {
            let job = BlurJob { target: (&t.tex, &target_view), area: (w, h), k, sc, camera: &camera, pfw, wfp, eye, level: blur, frame: frame_no, real, motion: motion.as_ref(), cam_move, taa_on };
            blurred = self.atmos.motion_blur(&device, enc, &mut *hook, job);
        }
        if late {
            if let Some(s) = self.atmos.sized.as_mut() {
                self.atmos.depth_fx.keep(enc, real, &mut s.3, &t.tex);
            }
        }
        if real {
            self.atmos.prev = (blur > 0).then(|| PrevFrame { pfw, eye, frame: frame_no, size: (w, h) });
        }
        if !ok && !self.atmos.warned {
            eprintln!("sor-render: fog and light shafts: a pass could not be drawn natively; they stay off this frame");
            self.atmos.warned = true;
        }
        if (ok && level > 0) || deep || blurred {
            self.fb_copy = None;
            self.work[0] += 1;
        }
    }

    /// Motion blur: 0 off, 1 low, 2 high.
    pub fn set_motion_blur(&mut self, level: u8) {
        if self.atmos.blur != level.min(2) {
            self.atmos.blur = level.min(2);
            self.atmos.prev = None;
        }
    }

    /// Camera-lens look: lens glare, chromatic aberration, vignette, each
    /// 0 off, 1 low, 2 high.
    pub fn set_lens(&mut self, glare: u8, chromatic: u8, vignette: u8) {
        self.atmos.lens = [glare.min(2), chromatic.min(2), vignette.min(2)];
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
    pub fn present_format(&self) -> gpu::TextureFormat {
        if self.hdr_active() {
            gpu::TextureFormat::Rgba16Float
        } else {
            crate::OUT_FORMAT
        }
    }

    pub(crate) fn hdr_active(&self) -> bool {
        self.tonemap.hdr().mode != HdrOut::Off && crate::native_gs::fs_hook_available(&self.scene)
    }

    /// The HUD layer follows tone mapping / HDR (they must not touch it).
    pub(crate) fn photo_ui(&mut self) {
        let want = self.tonemap.curve() > 0 || self.tonemap.hdr().mode != HdrOut::Off || self.atmos.lens() != [0; 3];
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
    pub(crate) fn tonemap_present(&mut self, enc: &mut gpu::CommandEncoder, src: &gpu::Texture, rect: [f32; 4]) -> Option<gpu::TextureView> {
        // Settings or environment may have changed: keep the HUD layer in step.
        self.photo_ui();
        let recent = self.tone_recent();
        let hdr = self.hdr_active();
        let lens = self.atmos.lens();
        if !recent || (self.tonemap.curve() == 0 && !hdr && lens == [0; 3]) {
            // No 3D (menus, movies): SDR stays as it is; HDR shows it at
            // paper white in the present pass.
            self.tonemap.last = None;
            self.tonemap.camera = None;
            return None;
        }
        let device = self.device.clone();
        let mut f = crate::native_gs::fs_hook(&mut self.scene, &self.device, &self.queue)?;
        let hook: Hook = &mut f;
        // HDR without a curve: the present pass maps display values to
        // paper white; nothing to draw here for the curve.
        let toned = if self.tonemap.curve() == 0 { None } else { self.tonemap.run(&device, enc, &mut *hook, src, rect).cloned() };
        if lens == [0; 3] {
            return toned;
        }
        // Tone mapping with HDR out leaves linear light.
        let linear = toned.is_some() && hdr;
        let input = match &toned {
            Some(v) => v.texture().clone(),
            None => src.clone(),
        };
        self.tonemap.lens(&device, enc, hook, &input, rect, lens, linear).or(toned)
    }

    /// Native 3D was on screen a moment ago (menus and movies are not tone
    /// mapped).
    fn tone_recent(&self) -> bool {
        self.tonemap.last_3d.is_some_and(|f| self.frame.saturating_sub(f) < 30)
    }

    /// Whether the one-pass way ([`Tonemap::show`]) can stand in for the
    /// lens look and tone mapping now, and whether it tone maps.
    pub(crate) fn show_tone(&mut self) -> Option<bool> {
        self.photo_ui();
        if self.atmos.lens() != [0; 3] && self.tone_recent() {
            return None;
        }
        Some(self.tone_recent() && self.tonemap.curve() != 0)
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
    fn exposure_follows_the_player_not_the_turn() {
        let cam = |yaw: f32, dist: f32, x: f32| {
            let f = [yaw.sin(), 0.0, yaw.cos()];
            ([x - f[0] * dist, 150.0, -f[2] * dist], f)
        };
        for dist in [0.0, 100.0, 350.0, 600.0] {
            for deg in [1.0f32, 5.0, 20.0] {
                let w = walked(cam(0.3, dist, 0.0), cam(0.3 + deg.to_radians(), dist, 0.0));
                // On the spot (first person) a little is left over.
                assert!(w <= if dist < 50.0 { 60.0 * deg.to_radians() } else { 0.5 }, "{dist} {deg}: {w}");
            }
        }
        assert!((walked(cam(0.3, 400.0, 0.0), cam(0.3, 400.0, 20.0)) - 20.0).abs() < 0.1);
    }

    #[test]
    fn names_parse() {
        assert_eq!(HdrOut::parse("HDR10"), Some(HdrOut::Hdr10));
        assert_eq!(HdrOut::parse("scrgb"), Some(HdrOut::ScRgb));
        assert_eq!(HdrOut::Off.name(), "off");
    }
}
