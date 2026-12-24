//! GPU renderer for the GS command lists produced by `sor-gs`.
//!
//! The PS2 draws everything through the GS: a fixed-function rasteriser
//! with its own blending formula, alpha/depth tests and swizzled 4 MB
//! memory. This crate maps that onto a modern GPU through `wgpu` (D3D12,
//! Vulkan or Metal):
//!
//! * Each GS frame buffer (`FRAME.FBP`) becomes a GPU render target at
//!   `scale` × its GS size. With an output set, `scale` is whatever draws
//!   the picture 1:1 on it (any size, any shape: not whole multiples), so
//!   the game renders at the screen's resolution like a PC game. Targets
//!   are `Rgba16Float` holding rgb/255 and alpha/128, which keeps the GS's
//!   "0x80 = 1.0" alpha exact for blending and alpha tests.
//! * The GS blend `((A - B) * C >> 7) + D` is split into a shader-side
//!   premultiply (when C is the source alpha or FIX) and fixed-function
//!   factors for the destination side (see [`blend_for`]).
//! * Textures arrive already decoded by `sor-gs` (`Draw::texture`) and are
//!   cached by id. A texture whose address is a render target is sampled
//!   from the GPU copy instead, so render-to-texture effects work at any
//!   scale.
//! * [`Renderer::present`] reads the privileged registers (PMODE, DISPFB,
//!   DISPLAY) to build the picture the TV would show.
//!
//! The renderer never reads or writes game state: it only consumes
//! commands, so `sor-sim` stays independent of it.

#![forbid(unsafe_code)]

pub mod debug_draws;
mod beside;
mod depth_fx;
pub mod effects;
pub mod font;
pub mod hud_art;
pub mod item_art;
pub mod prompts;
pub mod thread;
pub mod wide;
mod native_gs;
pub mod native_vk;
mod prof;
mod sheets;
mod tex_ahead;
mod native_frame;
mod near_fade;
mod sea;
mod movie_caption;
mod native_movie;
mod native_post;
mod post_color;
mod post_edge;
mod post_focus;
mod post_misc;
mod post_glow;
mod native_scene;
mod hd_load;
mod mem_trim;
mod tex_prep;


/// Foliage wind and denser grass on or off (F1 > Display > "Foliage wind
/// and grass"; any thread; env `SOR_FOLIAGE` wins).
pub fn set_foliage(on: bool) {
    native_scene::foliage::set_enabled(on);
}

/// Real 3D walls and ground on or off (F1 > Display > "3D walls and
/// ground"; any thread; env `SOR_RELIEF` wins).
pub fn set_relief(on: bool) {
    native_scene::relief::set_enabled(on);
}
/// Natural ground without hard joins (part of F1 "Texture edges"; any
/// thread; env `SOR_SEAMS` wins).
pub fn set_ground_joins(hidden: bool) {
    native_scene::seams::set_enabled(hidden);
}
mod native_rt;
pub use native_rt::{RT_LEVELS, RT_STYLES};
/// `SOR_PERF_SLOW_MS`: the slowest render frame since the last call, with
/// its parts and loads (`prof::watch`).
pub fn slowest_render_frame() -> Option<String> {
    prof::take_slowest()
}

/// `SOR_PERF_SLOW_MS`: the slowest `add_native` since the last call (its
/// parts and what the frame carried), when it took 2 ms or more.
pub fn slowest_add_native() -> Option<String> {
    prof::take_add_native()
}
pub use native_rt::{dynamic_lights_mode, DYN_LIGHTS};
pub use native_rt::RT_EFFECT_MODES;
pub use embers::{embers_on, fire_flicker_on, stable_lights_on};
pub mod access;
mod native_ui;
mod ui_layer;
mod taa;
mod upscale;
mod photo;
mod modern_sky;
mod sky;
pub use sky::{CloudParams, SkyLight, SKY_MODERN, SKY_MODES};
pub use depth_fx::DOF_LEVELS;
pub use photo::{HdrDisplay, HdrOut, FOG_LEVELS, HDR_MODES, LENS_LEVELS, MOTION_BLUR, TONE_MAPPING};
mod ground;
pub use ground::{puddle_at, wetness_at, GroundStep, GroundSteps, WorldFx, WET_LEVELS};
mod volume;
pub mod precip;
pub use volume::VOLUME_LEVELS;
pub use taa::{dlss_built, AntiAliasing, UpscaleQuality};

/// Whether AMD's FSR libraries are next to the game (F1 shows FSR 1 is
/// used otherwise).
pub fn fsr_available() -> bool {
    sor_upscale::ffx::available()
}

/// Whether Intel's `libxess.dll` is next to the game.
pub fn xess_available() -> bool {
    sor_upscale::xess::available()
}
mod read_out;
mod live_cloth;
mod live_fx;
mod live_hud;
mod live_post;
mod replay;
pub use replay::{Heading, Was};
mod pc_frame;
pub use pc_frame::pc_frame_text;
mod embers;
mod fixtures;
mod framegen;
mod vr;
pub use framegen::{FgFrame, FgImage, FgSlot};
pub use live_hud::LiveHud;
pub use sor_native::live_hud::Lists as HudLists;
pub use vr::{Around, split_rects, split_views, SplitView, VrAhead, VrAheadSlot, VrEye, VrFovea, VrShown, VrTargets, VrView};
mod gpu_prof;
pub use gpu_prof::{forget_between_gpu_ms, gpu_frame_ms, gpu_log_epoch, gpu_profile_text};
pub mod post;

pub use thread::RenderThread;

use std::collections::BTreeMap;
use sor_fast::HashMap;
use std::sync::Arc;

use sor_gs::draw::{Command, Draw, DrawKind, DrawState, MemRect};
use sor_gs::regs::{psm, Alpha, PrivRegs, Tex0};
use sor_gs::tex::Texture as GsTexture;
use sor_gs::LocalMemory;

const TARGET_FORMAT: gpu::TextureFormat = gpu::TextureFormat::Rgba16Float;
const DEPTH_FORMAT: gpu::TextureFormat = gpu::TextureFormat::Depth32Float;
const OUT_FORMAT: gpu::TextureFormat = gpu::TextureFormat::Rgba8Unorm;
const UNIFORM_STRIDE: u64 = 256;

/// The display the game sets up: 512 pixels by 224 lines per field.
pub const GAME_DISPLAY: (u32, u32) = (512, 224);

/// Video memory for decoded game textures, in bytes; the least recently
/// used go first past it.
const TEXTURE_BUDGET: u64 = 1024 * 1024 * 1024;

/// Textures this big (1024x1024 and up) are kept long when unused
/// ([`sheet_keep`]).
const BIG_TEXELS: u64 = 1 << 20;

/// Whether a draw of the game's own path is of the 3D scene: sent by VU1 and
/// textured in perspective. Menus and the HUD give plain texel positions
/// (`fst`), whichever way they are sent.
fn scene_draw(path: u8, fst: bool) -> bool {
    path == 1 && !fst
}

/// `SOR_SHEET_KEEP=0`: big textures leave after 120 unused frames, as
/// small ones do (the old rule).
fn sheet_keep() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_SHEET_KEEP").map_or(true, |v| v.trim() != "0"))
}

/// Default video memory budget for GS frame buffers, in MiB. Buffers not
/// used in the last two frames are dropped (and rebuilt from GS memory if
/// the game comes back to them) when the total goes over it.
/// At a 4K internal scale one buffer takes about 80 MiB and some scenes
/// (the forest) use about 40: 3 GiB was full there (39 buffers, 2.9 GiB),
/// so buffers were dropped and rebuilt from GS memory. `SOR_VRAM_MB`
/// overrides it.
pub const DEFAULT_VRAM_BUDGET_MB: u32 = 6144;

/// The fewest lines a strip buffer is made with (see `fewest_lines`), from
/// `SOR_TARGET_MIN_LINES` (default 32).
static SMALLEST_TARGET_LINES_ENV: std::sync::OnceLock<u32> = std::sync::OnceLock::new();

/// The feedback copy's contents: GS pixel rect `have` of target `key` as it
/// was when copied, and the box GS draws have written in that target
/// since (`[0; 4]`: nothing). A draw that reads the buffer it draws to
/// reuses the copy when what it reads is in `have` and outside `dirty`,
/// so it sees exactly what a fresh copy would hold. Forest scenes draw
/// their haze in about 80 strips that each read the buffer: one whole
/// 4K-scaled copy apiece was most of the frame.
#[derive(Debug, Clone, Copy)]
struct FbCopy {
    key: u32,
    have: [u32; 4],
    dirty: [u32; 4],
}

fn rect_empty(r: [u32; 4]) -> bool {
    r[0] >= r[2] || r[1] >= r[3]
}

fn rect_union(a: [u32; 4], b: [u32; 4]) -> [u32; 4] {
    if rect_empty(a) {
        return b;
    }
    if rect_empty(b) {
        return a;
    }
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

fn rect_contains(outer: [u32; 4], inner: [u32; 4]) -> bool {
    outer[0] <= inner[0] && outer[1] <= inner[1] && outer[2] >= inner[2] && outer[3] >= inner[3]
}

fn rect_overlaps(a: [u32; 4], b: [u32; 4]) -> bool {
    !rect_empty(a) && !rect_empty(b) && a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// The GS pixels a draw can touch: its vertices' box, padded (vertex
/// shifts, wide lines, rounding) and cut to the scissor.
fn write_box(d: &Draw) -> [u32; 4] {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for v in &d.vertices {
        x0 = x0.min(v.x);
        y0 = y0.min(v.y);
        x1 = x1.max(v.x);
        y1 = y1.max(v.y);
    }
    if x0 > x1 {
        return [0; 4];
    }
    let sc = d.state.scissor;
    [
        ((x0 - 4.0).floor().max(0.0) as u32).max(sc.x0()),
        ((y0 - 4.0).floor().max(0.0) as u32).max(sc.y0()),
        ((x1 + 4.0).ceil().max(0.0) as u32).min(sc.x1() + 1),
        ((y1 + 4.0).ceil().max(0.0) as u32).min(sc.y1() + 1),
    ]
}

/// One axis of [`read_box`]: the range the wrap mode `wm` leaves the
/// coordinates `lo..hi` in.
fn read_axis(lo: f32, hi: f32, wm: u32, size: f32, min: u32, max: u32) -> Option<(u32, u32)> {
    const PAD: f32 = 4.0;
    let (lo, hi) = match wm {
        // Repeat: a box only while it stays inside the texture.
        0 if lo < 0.0 || hi > size => return None,
        0 | 1 => (lo, hi),
        // Region clamp: held inside [min, max]. Games can leave them the
        // wrong way round (seen after loading a snapshot); no plain box then.
        2 if min <= max => (lo.clamp(min as f32, max as f32), hi.clamp(min as f32, max as f32)),
        _ => return None,
    };
    Some(((lo - PAD).floor().clamp(0.0, size) as u32, (hi + PAD).ceil().clamp(0.0, size) as u32 + 1))
}

/// The texels a draw can sample, in GS pixels of the buffer it reads
/// (padded for filtering and box sampling), or `None` when that is not
/// a plain box (repeats past the texture's edge, region repeats).
fn read_box(d: &Draw) -> Option<[u32; 4]> {
    let st = &d.state;
    let c = st.clamp;
    let (tw, th) = (st.tex0.width() as f32, st.tex0.height() as f32);
    let (mut u0, mut v0, mut u1, mut v1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for v in &d.vertices {
        let (u, w) = if st.fst {
            (v.s, v.t)
        } else {
            if v.q == 0.0 || !v.q.is_finite() {
                return None;
            }
            (v.s / v.q * tw, v.t / v.q * th)
        };
        if !u.is_finite() || !w.is_finite() {
            return None;
        }
        u0 = u0.min(u);
        v0 = v0.min(w);
        u1 = u1.max(u);
        v1 = v1.max(w);
    }
    if u0 > u1 {
        return None;
    }
    let (x0, x1) = read_axis(u0, u1, c.wms(), tw, c.minu(), c.maxu())?;
    let (y0, y1) = read_axis(v0, v1, c.wmt(), th, c.minv(), c.maxv())?;
    Some([x0, y0, x1, y1])
}

/// Renderer settings that do not change game behaviour.
/// A render target read back for debugging: ((FBP, FBW), width, height,
/// RGBA8 pixels).
pub type TargetImage = ((u32, u32), u32, u32, Vec<u8>);

#[derive(Debug, Clone, Copy)]
pub struct Settings {
    /// Size of one GS pixel in rendered pixels, per axis (1 = native PS2).
    /// With `output` set this is worked out from it (`fit`), so the game is
    /// drawn at the output's own resolution: one rendered pixel per screen
    /// pixel, whatever the screen's size or shape.
    pub scale: [f32; 2],
    /// PC option: build mipmaps for 3D textures and sample them with
    /// trilinear and anisotropic filtering. The game asks for mipmapped
    /// filtering but ships no mip levels, so on the PS2 detailed floor and
    /// wall textures shimmer and look grainy. Off gives the PS2 look.
    pub smooth_textures: bool,
    /// PC option: size of the presented picture in pixels, normally the
    /// window's (the monitor's resolution when fullscreen). `None` gives
    /// the PS2 display size times `scale`.
    pub output: Option<(u32, u32)>,
    /// With `output` set: keep the PS2's 4:3 shape (black bars at the sides
    /// on a wide monitor) instead of stretching to fill it.
    pub keep_aspect: bool,
    /// PC option: when upscaling, smooth the edges of 2D art (HUD, menus,
    /// text) that the PS2 draws with blocky nearest-texel sampling.
    pub smooth_2d: bool,
    /// PC option: show the picture 16:9 instead of 4:3. Pair it with
    /// `sor_vu1::Vif1::widescreen`, which draws 3D with the wider view
    /// squeezed into the frame buffer; the stretch here undoes the squeeze.
    pub widescreen: bool,
    /// With `widescreen`: the picture's shape, width over height (16:9 by
    /// default; 21:9 and 32:9 for ultrawide screens). The squeeze VU1 draws
    /// the 3D with must match (`sor_vu1::squeeze_for`).
    pub aspect: f32,
    /// PC option, with `widescreen`: keep the game's 2D (HUD, menus, text)
    /// its true shape instead of stretched with the picture, and show
    /// screens with no 3D (menus, movies) at 4:3. See [`wide`].
    pub fix_2d: bool,
    /// With `fix_2d`: the widest shape the HUD spreads to. Infinity puts it
    /// at the screen's edges; 16:9 keeps it within a 16:9 area in the
    /// middle of an ultrawide screen; 4:3 keeps the PS2 layout.
    pub hud_aspect: f32,
    /// PC option: field of view of the 3D over the game's (1 = as the
    /// game). Pair with `sor_vu1::Vif1::fov`; EE-drawn 3D is matched here.
    pub fov: f32,
    /// PC option, with `widescreen`: show in-game cutscenes (detected by
    /// their black bars) at the game's 4:3 framing, the middle of the wide
    /// picture, with bars at the sides.
    pub cutscenes_43: bool,
    /// PC option, with `widescreen` and not `cutscenes_43`: in-game
    /// cutscenes fill the screen instead of keeping the game's black bars
    /// above and below (see `Renderer::fill_cutscene`).
    pub cutscenes_fill: bool,
    /// PC option, with `widescreen`: screens with no 3D (title, menus,
    /// briefings, game over) fill the wide picture. They stay where the
    /// 4:3 picture has them, at their true shape, and the sides show a
    /// soft mirror of their edges. Off: 4:3 with black bars.
    pub fill_menus: bool,
    /// Full-screen 4:3 pictures with a wide version (`set_wide_art`) are
    /// drawn with it, so those screens stay wide. Off: the 4:3 pictures.
    pub wide_art: bool,
    /// Unused: the in-scene haze layers ([`wide::is_haze`]) now follow the
    /// Haze effect ([`effects::Effect::Haze`]), so there is one haze
    /// setting. Kept until the app stops setting it.
    pub haze: bool,
    /// Video memory the GS frame buffers may use, in MiB.
    pub vram_budget_mb: u32,
    /// PC option: draw the game's text from a high-resolution copy of its
    /// font sheet (see [`font`]), so it stays sharp at any resolution. Off
    /// gives the PS2's bitmap text.
    pub crisp_text: bool,
    /// PC option: the HUD's weapon and item pictures with clean edges, and
    /// its coin drawn in code (see [`item_art`], [`hud_art`]).
    pub item_art: bool,
    /// PC option (Modern HUD style): the life bar's frame drawn from vector
    /// art (see [`hud_art`]) instead of the game's low-resolution sheet.
    pub hud_art: bool,
    /// PC option: when upscaling, let the game's glow and blur passes
    /// average every texel they shrink, so bright windows and lights glow
    /// smoothly instead of in blocks. Off gives the PS2's sampling.
    pub smooth_glow: bool,
    /// PC option: which of the game's full-screen effects are drawn (see
    /// [`effects`]). All on gives the game as it was.
    /// The default is none of them (see [`effects::Mode`]).
    pub effects: effects::Effects,
    /// PC option: effects set to [`effects::Mode::Modern`], drawn by the
    /// native post chain instead of the game's pass.
    pub modern_effects: effects::Effects,
    /// PC option: how strong each effect is, in [`effects::Effect::ALL`]
    /// order: 1 is the game's own, 0 none, up to 2 (see
    /// [`effects::with_strength`]).
    pub effect_strength: [f32; effects::Effect::COUNT],
    /// PC option: ray tracing and PBR on the native 3D (see [`native_rt`]):
    /// 0 off, 1 shadows, 2 medium, 3 high, 4 ultra ([`RT_LEVELS`]). Needs
    /// a device made with [`request_features`].
    pub ray_tracing: u8,
    /// PC option: parallax occlusion mapping on native level geometry
    /// (`sor_native::parallax`): 0 off, 1 low, 2 medium, 3 high
    /// ([`PARALLAX_LEVELS`]).
    pub parallax: u8,
    /// Share of the output resolution the 3D is drawn at, per axis (1 =
    /// native). Below 1 only while an upscaler (DLSS / FSR) is on and 3D
    /// is shown (`upscale`); menus stay native.
    pub render_ratio: f32,
}

/// `Settings::parallax` names, in order (display.ini `parallax`).
pub const PARALLAX_LEVELS: [&str; 4] = sor_native::parallax::LEVELS;

impl Default for Settings {
    fn default() -> Self {
        Settings {
            scale: [1.0, 1.0],
            smooth_textures: true,
            output: None,
            keep_aspect: true,
            smooth_2d: true,
            widescreen: false,
            aspect: 16.0 / 9.0,
            fix_2d: true,
            hud_aspect: f32::INFINITY,
            fov: 1.0,
            cutscenes_43: false,
            cutscenes_fill: false,
            fill_menus: true,
            wide_art: true,
            haze: true,
            vram_budget_mb: DEFAULT_VRAM_BUDGET_MB,
            crisp_text: true,
            item_art: true,
            hud_art: false,
            smooth_glow: true,
            effects: effects::Effects::NONE,
            modern_effects: effects::Effects::NONE,
            effect_strength: [1.0; effects::Effect::COUNT],
            ray_tracing: 0,
            parallax: 0,
            render_ratio: 1.0,
        }
    }
}

impl Settings {
    /// Settings for an output (window or monitor) of `width` x `height`
    /// pixels: the game is drawn at exactly the size the picture takes on
    /// it, like a PC game at the screen's resolution.
    pub fn for_display(width: u32, height: u32) -> Self {
        let mut s = Settings {
            output: Some((width.max(1), height.max(1))),
            ..Default::default()
        };
        s.scale = s.fit(GAME_DISPLAY);
        s
    }

    /// The per-axis scale that draws a `display` (GS read-out size) at
    /// the size of the picture on the output: 1:1 with the screen. Without
    /// an output, `scale` as set.
    pub fn fit(&self, display: (u32, u32)) -> [f32; 2] {
        let Some((w, h)) = self.output else {
            return self.scale;
        };
        let r = self.picture_rect(w, h);
        let q = self.render_ratio.clamp(0.2, 1.0);
        [
            (r[2] * q / display.0.max(1) as f32).max(1.0),
            (r[3] * q / display.1.max(1) as f32).max(1.0),
        ]
    }

    /// Where the game picture sits inside an output of `w` x `h`:
    /// (x, y, width, height).
    pub fn picture_rect(&self, w: u32, h: u32) -> [f32; 4] {
        let (w, h) = (w as f32, h as f32);
        if self.output.is_none() || !self.keep_aspect {
            return [0.0, 0.0, w, h];
        }
        let aspect = if self.widescreen {
            self.picture_aspect()
        } else {
            4.0 / 3.0
        };
        Self::rect_at(w, h, aspect)
    }

    /// The widescreen picture's shape, kept between 4:3 and 32:9.
    pub fn picture_aspect(&self) -> f32 {
        if self.aspect.is_finite() {
            self.aspect.clamp(4.0 / 3.0, 32.0 / 9.0)
        } else {
            16.0 / 9.0
        }
    }

    /// Where the game's 4:3 menus and screens sit on an output of `w` x
    /// `h` (for mapping the mouse onto them): with the 2D kept its true
    /// shape on a wide picture, the middle 4:3 part; else the picture.
    pub fn menu_rect(&self, w: u32, h: u32) -> [f32; 4] {
        if self.widescreen && self.fix_2d && self.output.is_some() && self.keep_aspect {
            Self::rect_at(w as f32, h as f32, 4.0 / 3.0)
        } else {
            self.picture_rect(w, h)
        }
    }

    /// The largest `aspect`-shaped rectangle centred in `w` x `h`.
    pub fn rect_at(w: f32, h: f32, aspect: f32) -> [f32; 4] {
        let pw = (h * aspect).min(w);
        let ph = (pw / aspect).min(h);
        let (pw, ph) = (pw.round(), ph.round());
        [((w - pw) / 2.0).floor(), ((h - ph) / 2.0).floor(), pw, ph]
    }
}

#[derive(Debug)]
pub enum RenderError {
    NoAdapter(String),
    Device(String),
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RenderError::NoAdapter(e) => write!(f, "no GPU adapter: {e}"),
            RenderError::Device(e) => write!(f, "device: {e}"),
        }
    }
}
impl std::error::Error for RenderError {}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GpuVertex {
    pos: [f32; 3],
    color: [u8; 4],
    stq: [f32; 3],
    fog: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Default)]
struct Uniforms {
    rt: [f32; 4],
    tex: [f32; 4],
    f0: [u32; 4],
    f1: [u32; 4],
    f2: [u32; 4],
    clampv: [u32; 4],
    f3: [u32; 4],
    fog: [f32; 4],
    texa: [f32; 4],
    // 16-bit Z view of a 32-bit depth buffer: source TBW, depth buffer width
    // in 64-pixel units, Z16S flag.
    zmap: [u32; 4],
    // x: sample with the mipmapped sampler (1 repeat, 2 clamp)
    opt: [u32; 4],
    // Bit-level FBMSK (merge with a copy of the target in the shader):
    // x: mask in the frame format's bits, y: 1 = on, z: ALPHA A|B<<2|C<<4|
    // D<<6 plus 0x100 when blending, w: 16-bit frame buffer
    msk: [u32; 4],
    // x, y: rendered pixels per GS pixel of the texture source (1 for
    // decoded textures); z, w: the half-pixel offset of the target, in GS
    // pixels (applied when rt.w is 1)
    sc: [f32; 4],
}

/// A texture binding (frame generation's second present).
fn tex_entry(binding: u32, v: &gpu::TextureView) -> gpu::BindGroupEntry<'_> {
    gpu::BindGroupEntry {
        binding,
        resource: gpu::BindingResource::TextureView(v),
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Default)]
struct PresentUniforms {
    r1: [f32; 4],
    r2: [f32; 4],
    mode: [f32; 4],
    bg: [f32; 4],
    /// HDR signal (`photo`): mode (0 SDR, 1 HDR10, 2 scRGB), paper white
    /// nits, peak nits.
    out: [f32; 4],
    /// Per circuit: 1 when its picture is already linear (tone mapped
    /// for HDR).
    lin: [f32; 4],
    /// Colour filter / hide HUD and photo look (`access`).
    filt: [f32; 4],
    look: [f32; 4],
    /// HUD layer pixels per picture pixel, and how it is read (`present.wgsl`).
    hud: [f32; 4],
}

/// Fixed-function half of a GS blend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlendKey {
    pub src: gpu::BlendFactor,
    pub dst: gpu::BlendFactor,
    pub op: gpu::BlendOperation,
}

/// How far to move a sprite's texture coordinates (in texels) so that a
/// rendered pixel samples where the GS samples the pixel it belongs to: the
/// GS pixel's corner, half a GS pixel before the middle the rendered pixels
/// stand for. Zero at native resolution.
fn sprite_uv_shift(v: &[sor_gs::draw::Vertex], scale: [f32; 2]) -> [f32; 2] {
    let (Some(a), Some(b)) = (
        v.iter().min_by(|p, q| (p.x + p.y).total_cmp(&(q.x + q.y))),
        v.iter().max_by(|p, q| (p.x + p.y).total_cmp(&(q.x + q.y))),
    ) else {
        return [0.0; 2];
    };
    let grad = |d: f32, w: f32| if w.abs() > 1e-3 { d / w } else { 0.0 };
    [
        0.5 * (1.0 - 1.0 / scale[0].max(1.0)) * grad(b.s - a.s, b.x - a.x),
        0.5 * (1.0 - 1.0 / scale[1].max(1.0)) * grad(b.t - a.t, b.y - a.y),
    ]
}

/// Sprites moved to the GS pixel edges they cover, texture coordinates
/// moved along. The GS fills pixel `p` of a sprite from `x0` to `x1` when
/// `x0 <= p < x1`, the whole pixel; drawn at a higher resolution, only the
/// rendered pixels left of `x1` were filled. The game's glow and blur
/// chains (in front of the Senate) draw their small buffers with sprites
/// offset by fractions of a pixel, so the last row and column were left
/// part-filled with what the buffer held before. Fed back frame after
/// frame, that built up into orange lines along the bottom and right of
/// the screen at 4x and up. Same coverage at 1x, so no change there.
fn snap_sprites(v: &[sor_gs::draw::Vertex]) -> Vec<sor_gs::draw::Vertex> {
    let axis = |x: f32, s: f32, xa: f32, xb: f32, sa: f32, sb: f32| -> (f32, f32) {
        let w = xb - xa;
        if w.abs() < 1e-6 || !x.is_finite() {
            return (x, s);
        }
        let xn = x.ceil();
        (xn, s + (xn - x) * (sb - sa) / w)
    };
    let mut out = v.to_vec();
    for q in out.chunks_mut(6) {
        if q.len() < 6 {
            break;
        }
        // p00, p10, p01, p10, p11, p01 (see sor_gs): corners 0 and 4.
        let (a, b) = (q[0], q[4]);
        for p in q.iter_mut() {
            (p.x, p.s) = axis(p.x, p.s, a.x, b.x, a.s, b.s);
            (p.y, p.t) = axis(p.y, p.t, a.y, b.y, a.t, b.t);
        }
    }
    out
}

/// Splits `ALPHA` into the shader's source premultiply coefficients
/// (`a + 1`, `d`, `c` select; `c = 3` means none) and fixed-function
/// factors.
pub fn blend_for(al: Alpha) -> ([u32; 3], BlendKey) {
    use gpu::BlendFactor as F;
    // Coefficient of Cs and Cd in (A - B) * C + D, as (multiple of C, constant).
    let coef = |sel: u32| -> (i32, i32) {
        let a = (al.a() == sel) as i32;
        let b = (al.b() == sel) as i32;
        let d = (al.d() == sel) as i32;
        (a - b, d)
    };
    let (sa, sd) = coef(0);
    let (da, dd) = coef(1);
    let c = al.c().min(2);
    let cf = |one_minus: bool| -> F {
        match (c, one_minus) {
            (0, false) => F::SrcAlpha,
            (0, true) => F::OneMinusSrcAlpha,
            (1, false) => F::DstAlpha,
            (1, true) => F::OneMinusDstAlpha,
            (_, false) => F::Constant,
            (_, true) => F::OneMinusConstant,
        }
    };
    let factor = |m: i32, k: i32| -> (F, bool) {
        match (m, k) {
            (0, 0) => (F::Zero, false),
            (0, _) => (F::One, false),
            (1, 0) => (cf(false), false),
            (-1, 1) => (cf(true), false),
            (-1, 0) => (cf(false), true),
            _ => (F::One, false), // 1 + C: not expressible, approximated
        }
    };
    let (dst, dneg) = factor(da, dd);
    let (src, sneg, shader) = if c == 1 {
        let (f, n) = factor(sa, sd);
        (f, n, [1, 0, 3])
    } else {
        let neg = sa == -1 && sd == 0;
        let zero = sa == 0 && sd == 0;
        (
            if zero { F::Zero } else { F::One },
            neg,
            [(sa + 1) as u32, sd as u32, c],
        )
    };
    let op = if sneg {
        gpu::BlendOperation::ReverseSubtract
    } else if dneg {
        gpu::BlendOperation::Subtract
    } else {
        gpu::BlendOperation::Add
    };
    (shader, BlendKey { src, dst, op })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PipeKey {
    blend: Option<BlendKey>,
    write_mask: u32,
    depth: Option<(gpu::CompareFunction, bool)>,
    /// Drawn into a UI layer: alpha keeps the layer's `k` (see `ui_layer`).
    ui: bool,
}

struct Target {
    tex: gpu::Texture,
    view: gpu::TextureView,
    /// Bind group that samples this target directly (for presenting).
    _fbw: u32,
    width: u32,
    height: u32,
    /// Whether the last draw into this target used a 16-bit format.
    wrote16: bool,
    /// A blended draw may have left values outside 0..=255 (the GS clamps
    /// every blend result; float targets do not).
    unclamped: bool,
    /// The area blended draws touched since the last clamp, in GS pixels
    /// (x0, y0, x1, y1, exclusive). Clamping only that area keeps it cheap
    /// at high resolutions.
    dirty: [u32; 4],
    /// Frame this target was last drawn to or read (for eviction).
    last_used: u64,
}

struct Depth {
    _tex: gpu::Texture,
    psm: u8,
    view: gpu::TextureView,
    width: u32,
    height: u32,
    last_used: u64,
}

struct CachedTex {
    bind: Bind,
    tex: gpu::Texture,
    last_used: u64,
    /// A memory write's pixels (`blit_pixels`): dropped once submitted.
    one_shot: bool,
    /// A pack picture of a 3D draw: not kept long ([`sheet_keep`]).
    scene: bool,
}

/// One GPU draw recorded for the current batch.
struct Recorded {
    fbp: u32,
    /// Into the target's UI layer instead of the target.
    ui: bool,
    zbp: Option<u32>,
    pipe: PipeKey,
    uniform_offset: u32,
    tex_bind: TexBind,
    first: u32,
    count: u32,
    scissor: [u32; 4],
    blend_constant: f64,
}

#[derive(Clone)]
enum TexBind {
    None,
    Cached(u64),
    /// A copy of a render target taken before this draw.
    TargetCopy(Arc<Bind>),
}

/// A texture bind group (`gs.wgsl` group 1) and the views in it (colour,
/// palette, depth, destination copy), for the native backend's own sets.
struct Bind {
    group: gpu::BindGroup,
    views: [gpu::TextureView; 4],
    /// The textures behind `views` (dummies left out).
    texs: Vec<gpu::Texture>,
}

/// A picture on its way to the CPU ([`Renderer::start_read`]).
pub struct Readback {
    buf: gpu::Buffer,
    sent: gpu::SubmissionIndex,
    w: u32,
    h: u32,
    row: u32,
    half: bool,
    unorm16: bool,
}

impl Readback {
    pub fn width(&self) -> u32 {
        self.w
    }
}

/// The renderer. Feed it commands with [`Renderer::execute`]; get the
/// picture with [`Renderer::present`].
pub struct Renderer {
    pub device: gpu::Device,
    pub queue: gpu::Queue,
    settings: Settings,
    /// The field of view asked for (`Settings::fov`); a cutscene that fills
    /// the screen narrows the one in `settings` (`fill_cutscene`).
    fov_set: f32,
    shader: gpu::ShaderModule,
    _present_shader: gpu::ShaderModule,
    uniform_layout: gpu::BindGroupLayout,
    tex_layout: gpu::BindGroupLayout,
    present_layout: gpu::BindGroupLayout,
    layout: gpu::PipelineLayout,
    present_pipeline: gpu::RenderPipeline,
    pipelines: HashMap<PipeKey, gpu::RenderPipeline>,
    targets: HashMap<u32, Target>,
    depths: HashMap<u32, Depth>,
    textures: HashMap<u64, CachedTex>,
    /// High-resolution copies of the font sheet (crisp text).
    font: font::FontSwap,
    hud_art: hud_art::HudArt,
    item_art: item_art::ItemArt,
    /// The button icon texture's redrawn copies (PC prompts).
    prompts: prompts::PromptSwap,
    /// The prompts to draw; `None` keeps the game's icons.
    prompt_set: Option<prompts::PromptSet>,
    /// Moves the current draw's quads (crisp text's halo copies).
    vertex_shift: Option<Vec<[f32; 2]>>,
    dummy_bind: Option<Bind>,
    dummy_color: gpu::Texture,
    /// Mipmapped samplers for the smooth-textures option: repeat, clamp.
    samplers: [gpu::Sampler; 2],
    dummy_depth: gpu::Texture,
    frame: u64,
    /// The big sheet on its way to video memory (`sheets`).
    sheet_sending: Option<sheets::Sending>,
    /// The last picture that took a big sheet (see `sheet_turn`).
    sheet_sent: Option<u64>,
    /// Draws seen since creation (for statistics).
    pub draws: u64,
    /// Ids for textures created from memory writes.
    next_upload_id: u64,
    /// Depth buffers created and not yet cleared.
    fresh_depth: Vec<u32>,
    /// Set while a format conversion draw runs (no nested conversion).
    converting: bool,
    /// Set while a colour clamp draw runs: 1 clamps above at 255, 2 below at 0.
    clamping: u8,
    /// Copy of the frame buffer for a draw with a bit-level FBMSK; bound by
    /// the next `make_bind`.
    pending_dst: Option<gpu::Texture>,
    /// GS read-out size of the last presented picture; with an output set,
    /// the scale follows it so the picture stays 1:1 with the screen.
    display: (u32, u32),
    /// Decides when a new read-out size is followed.
    display_next: read_out::ReadOut,
    /// Next frame to print `stats` at (SOR_RENDER_STATS).
    stats_next: u64,
    /// Textures for the presented picture, least recently drawn first.
    /// A picture goes to the main thread, which shows it while this thread
    /// draws the next ones (real and in-between frames), so each is drawn
    /// into a texture nobody holds any more (`out_texture`).
    out: Vec<gpu::Texture>,
    /// The ring grew to its limit with every texture still held (logged once).
    out_full_logged: bool,
    /// Seamless area travel: while set, frames are still drawn (the GPU
    /// state carries over) but no picture is handed out, so the last one
    /// shown stays on screen.
    /// Where a consumed frame's GS memory copy goes back to the front end
    /// for reuse (`set_mem_return`).
    mem_back: Option<std::sync::mpsc::SyncSender<Box<LocalMemory>>>,
    pub hold_picture: bool,
    /// A replay nobody sees (a load warm-up): its GPU time does not count as
    /// an in-between frame's (`gpu_frame_ms`).
    pub untimed_replay: bool,
    /// Game frames dropped by `execute_light`.
    light_frames: u64,
    /// Wide screens: which frames have 3D, for the 2D shape fix.
    wide: wide::WideState,
    /// Reused copy textures (see `scratch`).
    scratch: [Option<gpu::Texture>; 2],
    /// Areas of frame buffers written from the CPU (movie frames) since the
    /// last draw: target key -> (psm, x0, y0, x1, y1) in GS pixels. They
    /// are redrawn smoothly from GS memory before anything uses them.
    lowres: HashMap<u32, (u8, [u32; 4])>,
    /// Mod texture packs (see [`Renderer::set_texture_replacer`]).
    texture_replacer: Option<Box<dyn sor_gs::tex::TextureReplacer>>,
    /// Wide versions of full-screen 4:3 pictures (see `scan_wide_art`).
    wide_art: Option<Box<dyn sor_gs::tex::WideArt>>,
    /// The wide picture's piece for the draw being drawn.
    art_now: Option<Arc<sor_gs::tex::Replacement>>,
    /// Reused copy of a depth buffer sampled as a texture.
    depth_scratch: Option<gpu::Texture>,
    /// Work since the last stats line: render passes, texture copies,
    /// copied bytes, textures created.
    work: [u64; 4],
    /// Render-thread CPU time since the last stats line (SOR_RENDER_STATS),
    /// by command: GS draws, native models, native levels, other native
    /// items, memory writes, frame ends (flush and submit); then the queue
    /// submits alone and `present`.
    prof: [std::time::Duration; 8],
    /// Frame buffers and depth buffers dropped for the budget, and frame
    /// buffers (re)made, since the last stats line.
    churn: [u64; 2],
    /// What the feedback copy (`scratch` slot 0) holds, so draws that read
    /// the buffer they draw to can share one copy (see `FbCopy`).
    fb_copy: Option<FbCopy>,
    /// The HUD and menus' own layers (see `ui_layer`).
    ui: ui_layer::UiLayers,
    /// The HUD's own 2D renderer (`sor-ui`): draws the layer's draws
    /// instead of the GS path. Off with `SOR_UI_NATIVE=0`.
    hud2d: Option<sor_ui::UiRenderer>,
    /// SOR_PRESENT_DEBUG: present_inner's inputs, read back by `present`.
    dbg_present: Option<(String, Vec<(&'static str, gpu::Texture)>)>,
    /// The UI layer as asked for by `set_ui_layer` (anti-aliasing,
    /// `SOR_UI_LAYER`); the native HUD turns it on as well.
    ui_wanted: bool,
    /// Floor for layers `hud2d` did not draw (see `sor_ui::no_floor`).
    no_floor: (gpu::Texture, gpu::TextureView),
    /// Ceiling for the same (`sor_ui::no_ceiling`).
    no_ceiling: (gpu::Texture, gpu::TextureView),
    /// HUD draws the GS path still drew, by reason: reads a frame buffer,
    /// blend the layer cannot hold, after a fold, bit-level mask.
    ui_gs: [u64; 4],
    /// The last layer draw went to `hud2d` (not the GS path).
    ui_native_last: bool,
    /// The last `draw` reached the GS emulation pipeline (not the HUD
    /// renderer, not dropped): audit item 2's count.
    drew_gs: bool,
    /// Filmic tone mapping, auto exposure, HDR signal (`photo`).
    tonemap: photo::Tonemap,
    /// Height fog and light shafts (`photo`).
    atmos: photo::Atmos,
    /// Physical sky and clouds (`sky.rs`).
    sky: sky::Sky,
    /// The modern sky's clouds (`modern_sky.rs`).
    modern_sky: modern_sky::ModernSky,
    /// Footprints, dust, wet surfaces (`ground`).
    ground: ground::Ground,
    embers: embers::Embers,
    /// Realistic fire smoke (`native_smoke`).
    smoke: native_scene::smoke::Smoke,
    fixtures: fixtures::Fixtures,
    /// Volumetric light and cloud shadows (`volume`).
    volume: volume::Volume,
    /// Native renderer frames by capture frame number, waiting for their
    /// `Command::Native` marks (see `add_native`).
    native: std::collections::BTreeMap<u64, std::sync::Arc<sor_native::NativeFrame>>,
    /// Meshes frames asked to free (`NativeFrame::forget`), by frame:
    /// freed once no older frame is left to draw (`flush_forget`).
    forget_wait: Vec<(u64, Vec<sor_native::items::MeshKey>)>,
    /// Frame-buffer areas the CPU wrote since the last present (movie
    /// frames): target key -> (x0, y0, x1, y1) in GS pixels.
    movie_acc: HashMap<u32, [u32; 4]>,
    /// Uploads into frame-buffer memory no target held yet (oldest first),
    /// for seeding a target made later without reading GS memory
    /// (`seed_from_uploads`).
    orphan_writes: std::collections::VecDeque<(MemRect, Vec<u32>)>,
    /// CPU copies of what uploads wrote into targets waiting for
    /// `refilter_lowres` (width, pixels), when it reads no GS memory.
    lowres_px: HashMap<u32, (u32, Vec<u32>)>,
    /// Movies the PC way: decoder planes / HD pack on the GPU (`native_movie`).
    movie_gpu: native_movie::MovieGpu,
    /// The movie playing, if any (see `movie_view`).
    movie: Option<Movie>,
    /// Screen pixels per game pixel of the movie shown last (it is shown
    /// without its black bars, so larger than the rest of the game): the
    /// subtitles over it are drawn at that size (`hud_up`).
    movie_zoom: Option<[f32; 2]>,
    /// Pictures presented so far.
    presents: u64,
    /// Game frames executed so far: the clock a movie's hold runs on
    /// (`Movie::seen`). It ran on presents before, so with in-between
    /// frames (5+ presents a tick) a held full-screen picture lapsed
    /// between the game's writes and ticks flipped between the original
    /// path (picture shown) and the PC frame (picture lost): the cell's
    /// room board flickered. `SOR_MOVIE_CLOCK=presents` = old.
    movie_clock: u64,
    /// 3D (VU1) draws since the last present.
    movie_3d: u32,
    /// Tells area loads by the level's meshes.
    level_seen: sor_native::warm::LevelSeen,
    mem: mem_trim::MemTrim,
    /// Native scene items (characters, levels; see `native_scene`).
    scene: native_scene::NativeScene,
    /// Native 2D lists drawn (see `native_ui`), for SOR_RENDER_STATS.
    ui_native: native_ui::Stats,
    /// The texture table's pictures, ready for 2D lists.
    ui_table_tex: native_ui::TableTex,
    /// Native combat effects (`native_scene::efx`).
    efx: native_scene::efx::State,
    /// The game's colour grade, gathered while a frame is drawn.
    grade: effects::GradeCapture,
    /// The last finished frame's colour grade (see [`Renderer::grade_lut`]).
    grade_lut: Option<effects::GradeLut>,
    /// Debug tools' draw inspector and pass views (`None`: off).
    draw_debug: Option<debug_draws::State>,
    /// The native Vulkan backend on the same device (`SOR_VK=1`), for the
    /// passes built on it. Dropped by `Drop` before the wgpu device goes.
    vk: Option<std::sync::Arc<rhi_vk::Context>>,
    /// The native D3D12 backend on the same device (`SOR_DX12=1`). Released by `Drop` before the wgpu device.
    #[cfg(windows)]
    dx12: Option<std::sync::Arc<rhi_dx12::Context>>,
    /// The native post chain (effects set to Modern; see `post`).
    post: post::Post,
    /// The game's own effects drawn natively (`native_post`).
    post_native: native_post::PostPool,
    frame_native: native_frame::FramePool,
    near_fade: near_fade::NearFade,
    /// Frames between ticks (see `replay`).
    replay: replay::ReplayState,
    live_fx: live_fx::State,
    live_hud: live_hud::State,
    live_cloth: live_cloth::State,
    /// The PC frame (`pc_frame`).
    pc: pc_frame::PcFrame,
    /// While presenting the PC picture: the shown buffer's key and the
    /// display copy's source/destination scale.
    pc_present_k: Option<(u32, [f32; 2])>,
    /// Displayed buffers kept through a change of the internal scale
    /// (`rescale`), with the scale they were drawn at: shown (scaled) until
    /// the next frame is drawn, so the screen never goes black.
    held: BTreeMap<u32, [f32; 2]>,
    /// GPU time per step (`gpu_prof`, SOR_GPU_PROF=1).
    gprof: Option<gpu_prof::GpuProf>,
    /// Anti-aliasing (TAA / DLSS; see `taa`).
    taa: taa::Taa,
    /// VR eyes (`vr`).
    vr: vr::VrState,
    /// Frame generation inputs (`framegen`).
    fg: framegen::FrameGen,
}

/// Renderer frames between two buffers freed by `drop_idle_targets`.
const IDLE_DROP_EVERY: u64 = 8;

impl Renderer {
    /// Creates a renderer on the best available GPU (headless), on the
    /// engine's own GPU layer (`sor-gpu`): Vulkan, or Direct3D 12 with
    /// `SOR_DX12=1` (test tools; the game itself goes through
    /// `with_device_native`).
    pub fn new(settings: Settings) -> Result<Self, RenderError> {
        if std::env::var("SOR_DX12").is_ok_and(|v| v == "1") {
            let opts = gpu::Options {
                backend: Some(gpu::Backend::Dx12),
                prefer: std::env::var("SOR_GPU").ok().filter(|s| !s.is_empty()),
                validation: std::env::var("RHI_DX12_VALIDATION").is_ok_and(|v| v == "1"),
                ..Default::default()
            };
            let (device, queue) = gpu::open(&opts).map_err(|e| RenderError::Device(e.to_string()))?;
            eprintln!("sor-render: headless on Direct3D 12 ({})", device.adapter_info().name);
            return Ok(Self::with_device_native(device, queue, settings));
        }
        let opts = gpu::Options {
            backend: Some(gpu::Backend::Vulkan),
            prefer: std::env::var("SOR_GPU").ok().filter(|s| !s.is_empty()),
            validation: std::env::var("RHI_VK_VALIDATION").is_ok_and(|v| v == "1"),
            // DLSS (when built) and XeSS (when its library is there) need
            // extensions and features; FSR 4 uses more where the GPU has them.
            instance_extensions: sor_upscale::upscaler_instance_extensions(),
            extra_device_extensions: Some(sor_upscale::upscaler_device_extensions),
            extra_device_features: Some(sor_upscale::upscaler_device_features),
            upscaler_features: true,
            ..Default::default()
        };
        let (device, queue) = gpu::open(&opts).map_err(|e| RenderError::Device(e.to_string()))?;
        Ok(Self::with_device_native(device, queue, settings))
    }

    /// [`Renderer::with_device`] plus the native scene renderer on the
    /// device's own Vulkan context.
    pub fn with_device_native(device: gpu::Device, queue: gpu::Queue, settings: Settings) -> Self {
        let ctx = device.raw_vk().cloned();
        #[cfg(windows)]
        let dx = device.raw_dx12().cloned();
        let mut r = Self::with_device(device, queue, settings);
        if let Some(ctx) = ctx {
            r.set_vulkan(ctx);
        }
        // Direct3D 12: scene items through sor-native-rhi's D3D12 renderer
        // (SOR_NATIVE_RHI=0 keeps them on the generic sor-gpu path).
        #[cfg(windows)]
        if let Some(ctx) = dx {
            r.set_dx12(ctx);
        }
        r
    }

    /// Name of the GPU in use.
    pub fn describe(device: &gpu::Device) -> String {
        let i = device.adapter_info();
        format!("{} ({:?})", i.name, i.backend)
    }

    /// Hands over the Vulkan context opened on this renderer's device
    /// (`rhi_vk::shared::open_shared`).
    pub fn set_vulkan(&mut self, ctx: std::sync::Arc<rhi_vk::Context>) {
        if native_scene::rhi_wanted() && self.scene.rhi.is_none() {
            match sor_native_rhi::vk::VkNative::new(ctx.clone(), self.device.clone()) {
                Ok(r) => {
                    eprintln!("sor-render: native scene items draw through Vulkan (rhi-vk)");
                    self.scene.rhi.set(Some(native_scene::Rhi::Vk(r)));
                }
                Err(e) => eprintln!("sor-render: native Vulkan scene renderer: {e}; drawing them with wgpu"),
            }
        }
        self.vk = Some(ctx);
    }

    /// The Vulkan context on this renderer's device, if any.
    pub fn vulkan(&self) -> Option<&std::sync::Arc<rhi_vk::Context>> {
        self.vk.as_ref()
    }

    /// Hands over the D3D12 context opened on this renderer's device (`rhi_dx12::shared::open_shared`).
    #[cfg(windows)]
    pub fn set_dx12(&mut self, ctx: std::sync::Arc<rhi_dx12::Context>) {
        if native_scene::rhi_wanted() && self.scene.rhi.is_none() {
            match sor_native_rhi::dx12::Dx12Native::new(ctx.clone(), self.device.clone()) {
                Ok(r) => {
                    eprintln!("sor-render: native scene items draw through D3D12 (rhi-dx12)");
                    self.scene.rhi.set(Some(native_scene::Rhi::Dx12(r)));
                }
                Err(e) => eprintln!("sor-render: native D3D12 scene renderer: {e}; drawing them with wgpu"),
            }
        }
        self.dx12 = Some(ctx);
    }

    /// The D3D12 context on this renderer's device, if any.
    #[cfg(windows)]
    pub fn dx12(&self) -> Option<&std::sync::Arc<rhi_dx12::Context>> {
        self.dx12.as_ref()
    }

    pub fn with_device(device: gpu::Device, queue: gpu::Queue, mut settings: Settings) -> Self {
        if let Some(i) = sor_fast::env::var("SOR_PARALLAX").ok().and_then(|v| PARALLAX_LEVELS.iter().position(|&n| n.eq_ignore_ascii_case(v.trim()))) {
            settings.parallax = i as u8;
        }
        // With an output, the scale always comes from it and the picture's
        // shape. Callers set `widescreen` after `Settings::for_display`, so
        // the scale was fitted to a 4:3 picture: a 16:9 one was then drawn
        // at three quarters of the screen's width and stretched (soft at
        // any resolution, very visibly so at 4K).
        if settings.output.is_some() {
            settings.scale = settings.fit(GAME_DISPLAY);
        }
        let shader = device.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("gs"),
            source: gpu::ShaderSource::Wgsl(include_str!("gs.wgsl").into()),
        });
        let present_shader = device.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("present"),
            source: gpu::ShaderSource::Wgsl(include_str!("present.wgsl").into()),
        });
        let uniform_layout = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("uniforms"),
            entries: &[gpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: gpu::ShaderStages::VERTEX_FRAGMENT,
                ty: gpu::BindingType::Buffer {
                    ty: gpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: gpu::BufferSize::new(std::mem::size_of::<Uniforms>() as u64),
                },
                count: None,
            }],
        });
        let tex_entry = |binding: u32| gpu::BindGroupLayoutEntry {
            binding,
            visibility: gpu::ShaderStages::FRAGMENT,
            ty: gpu::BindingType::Texture {
                sample_type: gpu::TextureSampleType::Float { filterable: true },
                view_dimension: gpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let tex_layout = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("texture"),
            entries: &[
                tex_entry(0),
                tex_entry(1),
                gpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: gpu::ShaderStages::FRAGMENT,
                    ty: gpu::BindingType::Texture {
                        sample_type: gpu::TextureSampleType::Depth,
                        view_dimension: gpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                gpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: gpu::ShaderStages::FRAGMENT,
                    ty: gpu::BindingType::Sampler(gpu::SamplerBindingType::Filtering),
                    count: None,
                },
                gpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: gpu::ShaderStages::FRAGMENT,
                    ty: gpu::BindingType::Sampler(gpu::SamplerBindingType::Filtering),
                    count: None,
                },
                tex_entry(5),
            ],
        });
        let present_layout = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("present"),
            entries: &[
                gpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: gpu::ShaderStages::FRAGMENT,
                    ty: gpu::BindingType::Buffer {
                        ty: gpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                tex_entry(1),
                tex_entry(2),
                // The circuits' UI layers.
                tex_entry(3),
                tex_entry(4),
                // Their floors and ceilings (`sor_ui`).
                tex_entry(5),
                tex_entry(6),
                tex_entry(7),
                tex_entry(8),
            ],
        });
        let layout = device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
            label: Some("gs"),
            bind_group_layouts: &[Some(&uniform_layout), Some(&tex_layout)],
            immediate_size: 0,
        });
        let present_pl = device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
            label: Some("present"),
            bind_group_layouts: &[Some(&present_layout)],
            immediate_size: 0,
        });
        let present_pipeline = device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some("present"),
            layout: Some(&present_pl),
            vertex: gpu::VertexState {
                module: &present_shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: gpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: gpu::MultisampleState::default(),
            fragment: Some(gpu::FragmentState {
                module: &present_shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(gpu::ColorTargetState {
                    format: OUT_FORMAT,
                    blend: None,
                    write_mask: gpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let mk = |format: gpu::TextureFormat, label: &str| {
            device.create_texture(&gpu::TextureDescriptor {
                label: Some(label),
                size: gpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format,
                usage: gpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let dummy_color = mk(gpu::TextureFormat::Rgba8Unorm, "dummy colour");
        let dummy_depth = mk(DEPTH_FORMAT, "dummy depth");
        let sampler = |mode: gpu::AddressMode| {
            device.create_sampler(&gpu::SamplerDescriptor {
                label: Some("smooth"),
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: gpu::FilterMode::Linear,
                min_filter: gpu::FilterMode::Linear,
                mipmap_filter: gpu::MipmapFilterMode::Linear,
                anisotropy_clamp: 16,
                ..Default::default()
            })
        };
        let samplers = [
            sampler(gpu::AddressMode::Repeat),
            sampler(gpu::AddressMode::ClampToEdge),
        ];
        let mut ui = ui_layer::UiLayers::new(&device, &queue);
        let ui_wanted = ui.on;
        // The HUD, menus and text on their own 2D renderer (`sor_ui`), on
        // by default; `SOR_UI_NATIVE=0` (or `set_hud_native(false)`, the
        // Display menu's "HUD and menus: Original") draws them through the
        // GS path as before.
        let hud2d = match sor_fast::env::var("SOR_UI_NATIVE").as_deref() {
            Ok("0") => None,
            _ => {
                ui.on = true;
                Some(sor_ui::UiRenderer::new(&device, &queue))
            }
        };
        let post = post::Post::new(&device);
        let mut r = Renderer {
            ui,
            hud2d,
            dbg_present: None,
            ui_wanted,
            no_floor: sor_ui::no_floor(&device, &queue),
            no_ceiling: sor_ui::no_ceiling(&device, &queue),
            ui_gs: [0; 4],
            ui_native_last: true,
            drew_gs: false,
            tonemap: Default::default(),
            atmos: Default::default(),
            sky: Default::default(),
            modern_sky: Default::default(),
            ground: Default::default(),
            embers: Default::default(),
            smoke: Default::default(),
            fixtures: Default::default(),
            volume: Default::default(),
            post,
            post_native: Default::default(),
            frame_native: Default::default(),
            near_fade: Default::default(),
            replay: Default::default(),
            live_fx: Default::default(),
            live_hud: Default::default(),
            live_cloth: Default::default(),
            pc: Default::default(),
            pc_present_k: None,
            held: BTreeMap::new(),
            gprof: gpu_prof::GpuProf::new(&device, &queue),
            taa: taa::Taa::new(),
            vr: Default::default(),
            fg: Default::default(),
            native: std::collections::BTreeMap::new(),
            forget_wait: Vec::new(),
            movie_acc: HashMap::new(),
            orphan_writes: Default::default(),
            lowres_px: HashMap::new(),
            movie_gpu: Default::default(),
            movie: None,
            movie_zoom: None,
            presents: 0,
            movie_clock: 0,
            movie_3d: 0,
            level_seen: Default::default(),
            mem: Default::default(),
            scene: native_scene::NativeScene::default(),
            ui_native: native_ui::Stats::default(),
            ui_table_tex: native_ui::TableTex::default(),
            efx: Default::default(),
            grade: effects::GradeCapture::default(),
            grade_lut: None,
            draw_debug: None,
            vk: None,
            #[cfg(windows)]
            dx12: None,
            device,
            queue,
            settings: Settings {
                scale: settings.scale.map(|x| x.clamp(1.0, 16.0)),
                ..settings
            },
            shader,
            _present_shader: present_shader,
            uniform_layout,
            tex_layout,
            present_layout,
            layout,
            present_pipeline,
            pipelines: HashMap::new(),
            targets: HashMap::new(),
            depths: HashMap::new(),
            textures: HashMap::new(),
            font: font::FontSwap::new(),
            hud_art: hud_art::HudArt::default(),
            item_art: item_art::ItemArt::default(),
            prompts: prompts::PromptSwap::new(),
            prompt_set: None,
            vertex_shift: None,
            dummy_bind: None,
            dummy_color,
            dummy_depth,
            samplers,
            frame: 0,
            sheet_sending: None,
            sheet_sent: None,
            draws: 0,
            next_upload_id: 1 << 62,
            fresh_depth: Vec::new(),
            converting: false,
            clamping: 0,
            pending_dst: None,
            display: GAME_DISPLAY,
            scratch: [None, None],
            lowres: HashMap::new(),
            texture_replacer: None,
            wide_art: None,
            art_now: None,
            depth_scratch: None,
            work: [0; 4],
            prof: Default::default(),
            churn: [0; 2],
            fb_copy: None,
            out: Vec::new(),
            out_full_logged: false,
            mem_back: None,
            untimed_replay: false,
            hold_picture: false,
            light_frames: 0,
            fov_set: settings.fov,
            wide: wide::WideState::default(),
            stats_next: 0,
            display_next: read_out::ReadOut::default(),
        };
        r.rt_apply();
        // SOR_AA=off|taa|dlss|fsr|xess|fsr1: anti-aliasing for headless runs and tests.
        if let Some(m) = sor_fast::env::var("SOR_AA").ok().and_then(|v| AntiAliasing::parse(&v)) {
            r.set_anti_aliasing(m);
        }
        // SOR_UPSCALE=native|quality|balanced|performance|ultra.
        if let Some(q) = sor_fast::env::var("SOR_UPSCALE").ok().and_then(|v| UpscaleQuality::parse(&v)) {
            r.set_upscale_quality(q);
        }
        r
    }

    pub fn settings(&self) -> Settings {
        self.settings
    }

    fn pipeline(&mut self, key: PipeKey) -> &gpu::RenderPipeline {
        let (device, layout, shader) = (&self.device, &self.layout, &self.shader);
        self.pipelines.entry(key).or_insert_with(|| {
            let attrs = gpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4, 2 => Float32x3, 3 => Float32];
            device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
                label: Some("gs draw"),
                layout: Some(layout),
                vertex: gpu::VertexState {
                    module: shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(gpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<GpuVertex>() as u64,
                        step_mode: gpu::VertexStepMode::Vertex,
                        attributes: &attrs,
                    })],
                },
                primitive: gpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: key.depth.map(|(cmp, write)| gpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(write),
                    depth_compare: Some(cmp),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: gpu::MultisampleState::default(),
                fragment: Some(gpu::FragmentState {
                    module: shader,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(gpu::ColorTargetState {
                        format: TARGET_FORMAT,
                        blend: key.blend.map(|b| gpu::BlendState {
                            color: gpu::BlendComponent { src_factor: b.src, dst_factor: b.dst, operation: b.op },
                            // A UI layer's alpha is the product of the
                            // destination factors (`k`).
                            alpha: if key.ui {
                                gpu::BlendComponent {
                                    src_factor: gpu::BlendFactor::Zero,
                                    dst_factor: b.dst,
                                    operation: gpu::BlendOperation::Add,
                                }
                            } else {
                                gpu::BlendComponent::REPLACE
                            },
                        }),
                        write_mask: gpu::ColorWrites::from_bits_truncate(key.write_mask),
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        })
    }

    /// Rendered size of an area of `w` x `h` GS pixels.
    fn px(&self, w: u32, h: u32) -> (u32, u32) {
        let [sx, sy] = self.settings.scale;
        let max = self.device.limits().max_texture_dimension_2d;
        (
            ((w as f32 * sx).round() as u32).clamp(1, max),
            ((h as f32 * sy).round() as u32).clamp(1, max),
        )
    }

    /// Changes the internal scale. Everything held at the old scale is
    /// dropped; the game redraws its frame buffers every frame, and anything
    /// not redrawn is seeded again from GS memory.
    fn rescale(&mut self, want: [f32; 2]) {
        if sor_fast::env::var_os("SOR_RENDER_STATS").is_some() {
            static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            if N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 12 {
                eprintln!("render scale: {:?} -> {want:?} at frame {}", self.settings.scale, self.frame);
            }
        }
        let want = want.map(|x| x.clamp(1.0, 16.0));
        let old = self.settings.scale;
        let close = (0..2).all(|i| (want[i] - old[i]).abs() <= old[i] * 0.005);
        if close {
            return;
        }
        if sor_fast::env::var_os("SOR_RENDER_TRACE").is_some() {
            eprintln!("render scale {old:?} -> {want:?}");
        }
        self.settings.scale = want;
        let pc = self.pc_take_slots();
        // The buffers on screen are kept, at their old scale, until the next
        // frame is drawn (a paused game, e.g. in the settings menu, would
        // otherwise show black: nothing redraws them).
        let mut keep = Vec::new();
        for &k in &self.ui.displayed {
            if let Some(t) = self.targets.remove(&k) {
                keep.push((k, t));
            }
        }
        self.targets.clear();
        for (k, t) in keep {
            self.held.entry(k).or_insert(old);
            self.targets.insert(k, t);
        }
        self.held.retain(|k, _| self.targets.contains_key(k));
        self.pc_rescaled(pc);
        // Their HUD layers stay with them.
        let layers: Vec<_> = self.held.keys().filter_map(|k| self.ui.layers.remove(k).map(|l| (*k, l))).collect();
        self.ui.clear();
        self.ui.layers.extend(layers);
        self.depths.clear();
        self.fresh_depth.clear();
        self.pending_dst = None;
        self.scratch = [None, None];
        self.depth_scratch = None;
    }

    /// Follows the output: with one set, the scale is whatever draws the
    /// current picture 1:1 on it.
    fn refit(&mut self) {
        if self.settings.output.is_some() {
            let want = self.settings.fit(self.display);
            self.rescale(want);
        }
    }

    /// Frees frame and depth buffers (and their UI layers) not drawn to or
    /// read for `SOR_TARGET_IDLE_FRAMES` renderer frames (600, about 10 s;
    /// 0 = keep them, the old way). Switching settings (Remake quality,
    /// Graphics style) left the buffers of the other way cached for good:
    /// the settings test came back to defaults at 13.5 GB against 5-7 GB
    /// at the start (and every kept buffer is copied aside per replay).
    /// One buffer at a time, [`IDLE_DROP_EVERY`] frames apart: a load leaves
    /// several behind that all run out together, and the frame that freed them
    /// all (about 10.8 s after every load) took twice as long as the others.
    fn drop_idle_targets(&mut self) {
        static IDLE: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
        let idle = *IDLE.get_or_init(|| std::env::var("SOR_TARGET_IDLE_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(600));
        let frame = self.frame;
        if idle == 0 || frame % IDLE_DROP_EVERY != 0 {
            return;
        }
        let target = self.targets.iter().filter(|(k, t)| **k < pc_frame::PC_KEY && t.last_used + idle <= frame).min_by_key(|(k, t)| (t.last_used, **k)).map(|(k, _)| *k);
        if let Some(k) = target {
            self.ui.layers.remove(&k);
            self.targets.remove(&k);
            self.churn[0] += 1;
            return;
        }
        let depth = self.depths.iter().filter(|(k, d)| **k != pc_frame::PC_ZKEY && d.last_used + idle <= frame).min_by_key(|(k, d)| (d.last_used, **k)).map(|(k, _)| *k);
        if let Some(k) = depth {
            self.depths.remove(&k);
        }
    }

    /// Frees frame and depth buffers not used in the last two frames, oldest
    /// first, until `extra` more bytes fit in the video memory budget.
    fn make_room(&mut self, extra: u64, keep_target: Option<u32>, keep_depth: Option<u32>) {
        let mb = sor_fast::env::var("SOR_VRAM_MB").ok().and_then(|v| v.parse::<u64>().ok());
        let budget = mb.unwrap_or(self.settings.vram_budget_mb as u64) * 1024 * 1024;
        let tbytes = |t: &Target| t.tex.width() as u64 * t.tex.height() as u64 * 8;
        let dbytes = |d: &Depth| d._tex.width() as u64 * d._tex.height() as u64 * 4;
        let mut used: u64 = self.targets.values().map(tbytes).sum::<u64>()
            + self.depths.values().map(dbytes).sum::<u64>();
        while used + extra > budget {
            let frame = self.frame;
            let t = self
                .targets
                .iter()
                .filter(|(k, t)| Some(**k) != keep_target && **k < pc_frame::PC_KEY && t.last_used + 2 <= frame)
                .min_by_key(|(_, t)| t.last_used)
                .map(|(k, t)| (*k, t.last_used));
            let d = self
                .depths
                .iter()
                .filter(|(k, d)| Some(**k) != keep_depth && **k != pc_frame::PC_ZKEY && d.last_used + 2 <= frame)
                .min_by_key(|(_, d)| d.last_used)
                .map(|(k, d)| (*k, d.last_used));
            let freed = match (t, d) {
                (Some(t), Some(d)) if d.1 < t.1 => self.depths.remove(&d.0).map(|d| dbytes(&d)),
                (Some(t), _) => {
                    self.ui.layers.remove(&t.0);
                    self.targets.remove(&t.0).map(|t| tbytes(&t))
                }
                (None, Some(d)) => self.depths.remove(&d.0).map(|d| dbytes(&d)),
                (None, None) => break,
            };
            if sor_fast::env::var_os("SOR_RENDER_TRACE").is_some() {
                eprintln!("evicted {} bytes", freed.unwrap_or(0));
            }
            used -= freed.unwrap_or(0);
            self.churn[0] += 1;
        }
    }

    /// The fewest lines buffer `key` (`tkey`) is made with when `lines`
    /// are asked for: 512 (a whole PS2 frame), except for a strip buffer,
    /// one asked for at most 64 lines that starts inside another buffer of
    /// the same width. In front of the Senate the game draws into ~60 of
    /// those a page apart, and 512 lines apiece at a 4K scale was 7-8 GB of
    /// video memory (1 fps). `SOR_TARGET_MIN_LINES` sets the strip size.
    fn fewest_lines(&self, key: u32, lines: u32) -> u32 {
        let strip_min = *SMALLEST_TARGET_LINES_ENV.get_or_init(|| {
            std::env::var("SOR_TARGET_MIN_LINES").ok().and_then(|v| v.parse().ok()).unwrap_or(32).clamp(1, 2048)
        });
        let (fbp, fbw) = (key & 0xffff, key >> 16);
        let strip = lines <= 64
            && self.targets.iter().any(|(&k, t)| {
                let p = k & 0xffff;
                k != key && k >> 16 == fbw && p < fbp && fbp < p + fbw * (t.height / 32).max(1)
            });
        if strip {
            strip_min
        } else {
            512
        }
    }

    /// Records that a GS draw wrote box `r` of target `key` (for `FbCopy`).
    fn note_write(&mut self, key: u32, r: [u32; 4]) {
        if let Some(c) = self.fb_copy.as_mut() {
            if c.key == key {
                c.dirty = rect_union(c.dirty, r);
            }
        }
    }

    /// A reusable texture the size of target `key` (slot 0: feedback reads,
    /// 1: FBMSK copies). Made once per size instead of once per draw: a copy
    /// of a 4K-scaled buffer is hundreds of MB, and each one stayed alive
    /// until the frame's commands were submitted.
    fn scratch(&mut self, slot: usize, key: &u32) -> gpu::Texture {
        let t = &self.targets[key];
        let size = t.tex.size();
        if let Some(s) = &self.scratch[slot] {
            if s.size() == size {
                return s.clone();
            }
        }
        let tex = self.new_color_px(size.width, size.height, ["feedback copy", "fbmsk copy"][slot]);
        self.scratch[slot] = Some(tex.clone());
        if slot == 0 {
            self.fb_copy = None;
        }
        tex
    }

    /// Copies GS pixel rect `r` (x0, y0, x1, y1; clipped to the target) of
    /// target `key` into `dst`, a texture of the same size.
    fn copy_rect(
        &mut self,
        enc: &mut gpu::CommandEncoder,
        key: u32,
        dst: &gpu::Texture,
        r: [u32; 4],
    ) {
        let t = &self.targets[&key];
        let [sx, sy] = self.scale_of(key);
        let (tw, th) = (t.tex.width(), t.tex.height());
        let x0 = ((r[0] as f32 * sx).floor() as u32).min(tw);
        let y0 = ((r[1] as f32 * sy).floor() as u32).min(th);
        let x1 = ((r[2] as f32 * sx).ceil() as u32).min(tw);
        let y1 = ((r[3] as f32 * sy).ceil() as u32).min(th);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        fn at(tex: &gpu::Texture, x: u32, y: u32) -> gpu::TexelCopyTextureInfo<'_> {
            gpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: 0,
                origin: gpu::Origin3d { x, y, z: 0 },
                aspect: gpu::TextureAspect::All,
            }
        }
        enc.copy_texture_to_texture(
            at(&t.tex, x0, y0),
            at(dst, x0, y0),
            gpu::Extent3d {
                width: x1 - x0,
                height: y1 - y0,
                depth_or_array_layers: 1,
            },
        );
        self.work[1] += 1;
    }

    /// Texels per GS pixel of target `key`: the global scale, or the
    /// target's own where it was made at another (the PC picture of a
    /// stretching display copy, and what is copied from it; `new_color_px`).
    /// Read and clipped at the global scale, a pillar blended back from such
    /// a copy stood an eighth too low.
    fn scale_of(&self, key: u32) -> [f32; 2] {
        let s = self.settings.scale;
        let Some(t) = self.targets.get(&key) else { return s };
        // Pixel sizes are rounded: one texel off is still the global scale.
        let own = |k: f32, gs: u32, px: u32| if (gs as f32 * k - px as f32).abs() <= 1.0 { k } else { px as f32 / gs.max(1) as f32 };
        [own(s[0], t.width, t.tex.width()), own(s[1], t.height, t.tex.height())]
    }

    fn new_color(&self, w: u32, h: u32, label: &str) -> gpu::Texture {
        let (pw, ph) = self.px(w, h);
        self.new_color_px(pw, ph, label)
    }

    /// A colour target of `pw` x `ph` texels (its own density, not
    /// `settings.scale`: the PC picture of a stretching display copy).
    fn new_color_px(&self, pw: u32, ph: u32, label: &str) -> gpu::Texture {
        self.device.create_texture(&gpu::TextureDescriptor {
            label: Some(label),
            size: gpu::Extent3d {
                width: pw,
                height: ph,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: gpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            usage: gpu::TextureUsages::RENDER_ATTACHMENT
                | gpu::TextureUsages::TEXTURE_BINDING
                | gpu::TextureUsages::COPY_SRC
                | gpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// Uploads an RGBA8 image as a sampled texture and caches it by id.
    #[track_caller]
    fn upload(&mut self, id: u64, w: u32, h: u32, texels: &[u32]) {
        self.upload_as(id, w, h, texels, false);
    }

    /// Whether the PC copy of a game sheet (text, button icons, HUD art) may
    /// be drawn in this picture: when it is in video memory. A small one
    /// goes there at once; a big one takes several milliseconds, so it goes
    /// a part a picture (`sheets`), one sheet at a time, and the game's own
    /// is drawn until then.
    fn sheet_turn(&mut self, h: &font::HiRes) -> bool {
        if self.textures.contains_key(&h.id) || font::made_in_place() {
            return true;
        }
        let big = h.width * h.height >= sheets::BIG;
        if !sheets::parts_on() {
            if big && self.sheet_sent == Some(self.frame) {
                return false;
            }
            if big {
                self.sheet_sent = Some(self.frame);
            }
            return true;
        }
        let _prof = prof::time(prof::Part::Upload);
        let (frame, mips) = (self.frame, self.settings.smooth_textures);
        let mut s = if big {
            if self.sheet_sent == Some(frame) {
                return false;
            }
            match self.sheet_sending.take() {
                Some(s) if s.id == h.id => s,
                // Another one is on its way and still wanted.
                Some(s) if s.frame + 2 >= frame => {
                    self.sheet_sending = Some(s);
                    return false;
                }
                _ => sheets::Sending::new(&self.device, h, mips, frame),
            }
        } else {
            sheets::Sending::new(&self.device, h, mips, frame)
        };
        if big {
            self.sheet_sent = Some(frame);
        }
        s.frame = frame;
        if !s.step(&self.queue, h, !big) {
            self.sheet_sending = Some(s);
            return false;
        }
        let bind = self.make_bind(Some(&s.tex), None, None);
        self.textures.insert(h.id, CachedTex { bind, tex: s.tex, last_used: frame, one_shot: false, scene: false });
        true
    }

    /// [`Self::upload`]; `one_shot` textures are dropped at the next
    /// submit. Texture ids are content hashes over all 64 bits, so being
    /// one-shot is kept as a flag: telling them apart by id range dropped
    /// three in four game textures every frame and uploaded them again.
    #[track_caller]
    fn upload_as(&mut self, id: u64, w: u32, h: u32, texels: &[u32], one_shot: bool) {
        let _prof = prof::time(prof::Part::Upload);
        if let Some(c) = self.textures.get_mut(&id) {
            c.last_used = self.frame;
            return;
        }
        let levels = if self.settings.smooth_textures {
            32 - w.max(h).max(1).leading_zeros()
        } else {
            1
        };
        if sor_fast::env::var_os("SOR_UPLOAD_LOG").is_some() {
            eprintln!("upload f{} {w}x{h} id {id:x} from {}", self.frame, std::panic::Location::caller());
        }
        prof::count(0, 1);
        prof::count(1, u64::from(w) * u64::from(h));
        prof::count(2, u64::from(levels - 1));
        let tex = self.device.create_texture(&gpu::TextureDescriptor {
            label: Some("gs texture"),
            size: gpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: gpu::TextureDimension::D2,
            format: gpu::TextureFormat::Rgba8Unorm,
            usage: gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.queue.write_texture(
            tex.as_image_copy(),
            bytemuck::cast_slice(texels),
            gpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            gpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        let (mut lw, mut lh, mut level) = (w, h, Vec::new());
        for mip in 1..levels {
            (lw, lh, level) = downsample(lw, lh, if mip == 1 { texels } else { &level });
            self.queue.write_texture(
                gpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: mip,
                    origin: gpu::Origin3d::ZERO,
                    aspect: gpu::TextureAspect::All,
                },
                bytemuck::cast_slice(&level),
                gpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(lw * 4),
                    rows_per_image: Some(lh),
                },
                gpu::Extent3d {
                    width: lw,
                    height: lh,
                    depth_or_array_layers: 1,
                },
            );
        }
        let bind = self.make_bind(Some(&tex), None, None);
        self.textures.insert(
            id,
            CachedTex {
                bind,
                tex,
                last_used: self.frame,
                one_shot,
                scene: false,
            },
        );
    }

    /// Runs a list of GS commands. `mem` is the GS local memory as it is
    /// now (used to seed new render targets).
    /// Waits until the GPU has finished everything submitted so far (a
    /// hidden replay, which no present paces: `reforged` load warm-up).
    pub fn wait_gpu(&self) {
        let _ = self.device.poll(gpu::PollType::wait_indefinitely());
    }

    pub fn execute(&mut self, cmds: &[Command], mem: &LocalMemory) {
        let _watch = prof::watch();
        self.movie_clock += 1;
        self.upscale_ratio_early(cmds);
        // Buffers kept through a rescale are at the old scale: drawing goes
        // into fresh ones.
        for k in std::mem::take(&mut self.held).into_keys() {
            self.targets.remove(&k);
            self.ui.drop_layer(k);
        }
        self.replay_new_frame();
        self.pc_slot_report("exec-start");
        self.live_hud_begin();
        // The list as it is drawn, before anything else looks at the frame.
        let (expanded, fades) = self.drawn_list(cmds);
        let cmds: &[Command] = expanded.as_deref().unwrap_or(cmds);
        let filled = self.fill_cutscene(cmds);
        let cmds: &[Command] = filled.as_deref().unwrap_or(cmds);
        let mut b = Batch::default();
        let mut enc = self.device.create_command_encoder(&Default::default());
        let mut since_submit = 0usize;
        // Effects that are off need none of the game's own passes (taken
        // off the GS path when the post system is native).
        // Effects drawn the game's way whose native pass exists are taken
        // over and drawn natively (`native_post`), unless a Modern setting
        // still reads their passes.
        let unused = effects::unused_game_effects(self.settings.effects, self.settings.modern_effects);
        let passes = native_post::native_passes();
        let modern = effects::Effect::ALL
            .into_iter()
            .filter(|&e| self.settings.modern_effects.on(e))
            .fold(0u32, |m, e| e.game_ids().iter().fold(m, |m, &id| m | 1 << id));
        let drawn = passes & !unused & !modern;
        sor_native::post::set_native_passes(passes);
        sor_native::post::set_drawn(drawn);
        sor_native::post::set_own(unused);
        // Crisp text: outlined characters' halo copies, pulled in.
        let shifts = if self.settings.crisp_text { self.font.halo_shifts(cmds, mem) } else { Vec::new() };
        let mut shifts = shifts.into_iter().peekable();
        // Wide screens: 2D kept its true shape (see `wide`).
        let art = self.scan_wide_art(cmds, mem);
        self.wide.art_draws = art.keys().copied().collect();
        let plan = self.plan_wide(cmds);
        // Native models and levels are 3D too: a frame with any is not a
        // movie, so a stopped movie's framing ends here (it was held for up
        // to MOVIE_HOLD presents over gameplay, which then showed in the
        // movie's box: 4:3-ish bars for the first seconds after the opening
        // movie, as only VU1 draws counted).
        let native_3d = cmds
            .iter()
            .filter(|c| match c {
                Command::Native { frame, anchor, .. } => self.native.get(frame).and_then(|f| f.entries.get(*anchor as usize)).is_some_and(|e| {
                    matches!(e.item, sor_native::Item::Model(_) | sor_native::Item::Models(_) | sor_native::Item::Stage(_))
                }),
                _ => false,
            })
            .count() as u32;
        self.movie_3d = self.movie_3d.saturating_add(native_3d);
        // The area drawn, told by its level's meshes, for the load warm-up
        // (`sor_native::warm`) and ray tracing: real frames only.
        if self.replay.alpha.is_none() {
            let stages = cmds.iter().filter_map(|c| match c {
                Command::Native { frame, anchor, .. } => match self.native.get(frame).and_then(|f| f.entries.get(*anchor as usize)).map(|e| &e.item) {
                    Some(sor_native::Item::Stage(s)) => Some(s),
                    _ => None,
                },
                _ => None,
            });
            self.level_seen.frame(stages.flat_map(|s| s.draws.iter().map(|d| d.mesh)));
            if let Some(g) = self.level_seen.name() {
                sor_native::warm::note_area(g);
            }
        }
        // The HUD's draws, for its own layer.
        let hud = if self.ui.on { ui_layer::split(cmds, &self.ui.displayed, &|c| self.native_mark(c)) } else { Vec::new() };
        if let Some(l) = cmds.iter().rev().find_map(|c| self.copy_lines(c)) {
            self.ui.lines = l;
        }
        // The debug tools name HUD draws even with the UI layer off.
        let hud_dbg = if self.draw_debug.is_some() && !self.ui.on {
            ui_layer::split(cmds, &self.ui.displayed, &|c| self.native_mark(c))
        } else {
            Vec::new()
        };
        let profiling = sor_fast::env::var_os("SOR_RENDER_STATS").is_some();
        let mut last: Option<(usize, std::time::Instant)> = None;
        // Ray tracing runs after each frame's last native 3D item.
        let rt_points = self.rt_points(cmds, &fades);
        if self.replay.alpha.is_none() {
            self.pc.art_scan = art.clone();
            self.pc_begin(cmds, &hud, &rt_points, &plan, &fades);
            self.pc_seed_shown(&mut enc);
        }
        // A game frame nobody sees (only kept for pictures the game places
        // itself, `set_unseen`): its 3D is drawn as usual for the replays'
        // bookkeeping (motion history, uploads, HUD layer), but not traced.
        let light = self.unseen_light();
        let census = sor_fast::env::var_os("SOR_FRAME_CENSUS").is_some();
        let mut cen: std::collections::BTreeMap<String, u32> = Default::default();
        let mut cen_work = self.work;
        self.gmark(&mut enc, "execute start");
        // `SOR_PC_TRACE=1` (frames `present_debug` picks, ticks only): after
        // every command, which PC tick slots' middle patch changed lit
        // state, and by which command (slow: a submit and readback each).
        let trace = pc_frame::pc_trace_on() && present_debug(self.frame) && self.replay.alpha.is_none() && self.pc.layout.is_some();
        let mut probe = if trace { self.pc_probe() } else { [0.0; 2] };
        if trace {
            eprintln!("pc-trace frame {} start {} cmds slot {} shown {:?} active {} probe {probe:?}", self.frame, cmds.len(), self.pc.slot, self.pc.shown, self.pc.active);
        }
        for (i, c) in cmds.iter().enumerate() {
            if trace && i > 0 {
                enc = self.submit(enc, &mut b);
                let now = self.pc_probe();
                if (0..2).any(|k| (now[k] - probe[k]).abs() > 0.2) {
                    let prev = &cmds[i - 1];
                    let what = match prev {
                        Command::Draw(d) => format!("draw fbp {:#x} fbw {} tme {} tex {:#x} kind {:?} n {} hud {} abe {} path {}", d.state.frame.fbp(), d.state.frame.fbw(), d.state.tme, d.state.tex0.tbp0(), d.kind, d.vertices.len(), hud.get(i - 1).copied().unwrap_or(false), d.state.abe, d.path),
                        Command::Native { frame, anchor, ctx } => format!("native {} into {:#x}", self.native.get(frame).and_then(|f| f.entries.get(*anchor as usize)).map(|e| format!("{:?}", e.item).chars().take(60).collect::<String>()).unwrap_or_default(), ctx.frame.fbp()),
                        Command::MemWrite { rect, .. } => format!("memwrite bp {:#x}", rect.bp),
                        Command::MemRead(_) => "memread".into(),
                        Command::VSync { .. } => "vsync".into(),
                    };
                    eprintln!("pc-trace frame {} after cmd {} ({what}) rt_point {}: slot {} shown {:?} probe {probe:?} -> {now:?}", self.frame, i - 1, rt_points.contains(&(i - 1)), self.pc.slot, self.pc.shown);
                    probe = now;
                }
            }
            if i > 0 && self.gprof.is_some() {
                let l = self.gprof_label(&cmds[i - 1]);
                self.gmark(&mut enc, l);
            }
            if census {
                let k = match c {
                    Command::Draw(d) => {
                        let st = &d.state;
                        format!("draw fbp={:#x} fbw={} psm={} tex={} ui={} fx={:?}", st.frame.fbp(), st.frame.fbw(), st.frame.psm(), st.tme as u8, hud.get(i).copied().unwrap_or(false) as u8, effects::classify(d))
                    }
                    Command::Native { frame, anchor, ctx } => {
                        let it = self.native.get(frame).and_then(|f| f.entries.get(*anchor as usize)).map(|e| &e.item);
                        let n = match it {
                            Some(sor_native::Item::Models(_)) => "models",
                            Some(sor_native::Item::Model(_)) => "model",
                            Some(sor_native::Item::Stage(_)) => "stage",
                            Some(sor_native::Item::Sprites(_)) => "sprites",
                            Some(sor_native::Item::Movie(_)) => "movie",
                            Some(sor_native::Item::Post(_)) => "post",
                            Some(sor_native::Item::Water(_)) => "water",
                            Some(sor_native::Item::Ui(_) | sor_native::Item::Hud(_)) => "ui",
                            Some(sor_native::Item::Fx(_)) => "fx",
                            Some(sor_native::Item::Shadows(_)) => "shadows",
                            Some(sor_native::Item::Frame(_)) => "frame",
                            None => "missing",
                        };
                        format!("native {n} fbp={:#x} fbw={}", ctx.frame.fbp(), ctx.frame.fbw())
                    }
                    Command::MemWrite { rect, pixels } => format!("memwrite bp={:#x} px={}", rect.bp, pixels.is_some() as u8),
                    Command::MemRead(_) => "memread".into(),
                    Command::VSync { .. } => {
                        let w = self.work;
                        eprintln!("census frame {}: passes {} copies {} cmds {}", self.frame, w[0] - cen_work[0], w[1] - cen_work[1], cen.values().sum::<u32>());
                        cen_work = w;
                        for (k, n) in std::mem::take(&mut cen) { eprintln!("census   {n:5} {k}"); }
                        String::new()
                    }
                };
                if !k.is_empty() { *cen.entry(k).or_default() += 1; }
            }
            if profiling {
                if let Some((k, t)) = last {
                    self.prof[k] += t.elapsed();
                }
                let k = match c {
                    Command::Draw(_) => 0,
                    Command::Native { frame, anchor, .. } => {
                        match self.native.get(frame).and_then(|f| f.entries.get(*anchor as usize)).map(|e| &e.item) {
                            Some(sor_native::Item::Models(_)) => 1,
                            Some(sor_native::Item::Stage(_)) => 2,
                            _ => 3,
                        }
                    }
                    Command::MemWrite { .. } | Command::MemRead(_) => 4,
                    Command::VSync { .. } => 5,
                };
                last = Some((k, std::time::Instant::now()));
            }
            if !matches!(c, Command::Draw(_)) {
                // Native items, CPU writes and frame ends draw outside
                // `draw`: the feedback copy's bookkeeping does not see them.
                self.fb_copy = None;
            }
            if self.scene.rhi.is_some() && !self.is_native_scene_item(c) && !self.rhi_keeps_over(c) {
                if sor_fast::env::var_os("SOR_FLUSH_LOG").is_some() && self.scene.waiting.as_ref().is_some_and(|q| !q.items.is_empty()) && self.frame % 60 == 30 {
                    let what = match c {
                        Command::Native { frame, anchor, ctx } => format!("native {} into {:#x}", self.native.get(frame).and_then(|f| f.entries.get(*anchor as usize)).map(|e| format!("{:?}", std::mem::discriminant(&e.item))).unwrap_or_default(), ctx.frame.fbp()),
                        Command::Draw(d) => format!("draw fbp {:#x} zbp {:#x} tme {} tex {:#x} kind {:?} n {} hud {} path {}", d.state.frame.fbp(), d.state.zbuf.zbp(), d.state.tme, d.state.tex0.tbp0(), d.kind, d.vertices.len(), hud.get(i).copied().unwrap_or(false), d.path),
                        Command::MemWrite { rect, .. } => format!("memwrite bp {:#x}", rect.bp),
                        Command::VSync { .. } => "vsync".into(),
                        _ => "other".into(),
                    };
                    eprintln!("flush frame {} at {i}: {what}", self.frame);
                }
                self.rhi_flush(&mut enc);
            }
            if !matches!(c, Command::Draw(_)) || !self.efx.idx.contains(&i) {
                self.efx_flush(&mut enc, &mut b, mem);
            }
            match c {
                Command::Draw(d) if self.replay.skip.is_some() && self.replay_skips(d) => continue,
                Command::Draw(d) => {
                    // The display copy (`pc_frame`): a stretching one reads
                    // the PC picture in place of the back buffer.
                    let pc_copy = if self.pc.layout.is_some() && self.pc.layout == Self::pc_gs_copy_layout(d) {
                        self.pc_on_copy();
                        match (self.pc.layout, self.pc.shown) {
                            (Some(l), Some(s)) if l.stretch != [1.0, 1.0] && self.replay.alpha.is_none() && self.pc_copy_swap(s) => Some(s),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    if !self.lowres.is_empty() {
                        self.fb_copy = None;
                        self.refilter_lowres(&mut b, mem);
                    }
                    self.vertex_shift = shifts.next_if(|s| s.0 == i).map(|s| s.1);
                    self.grade.note(d);
                    if !hud.get(i).copied().unwrap_or(false) {
                        self.fixture_note(d);
                    }
                    if self.settings.effects != effects::Effects::ALL_ON
                        && effects::classify(d).is_some_and(|e| !self.settings.effects.on(e))
                    {
                        self.vertex_shift = None;
                        continue;
                    }
                    let hazeless;
                    let d = if self.settings.effects.on(effects::Effect::Haze) {
                        d
                    } else if let Some(x) = wide::without_haze(d, self.display.0 as f32, self.efx.idx.contains(&i)) {
                        hazeless = x;
                        &*hazeless
                    } else {
                        self.vertex_shift = None;
                        continue;
                    };
                    self.ui.route = hud.get(i).copied().unwrap_or(false);
                    let strong;
                    let d = match effects::classify(d) {
                        Some(e) if self.settings.effect_strength[e as usize] != 1.0 => {
                            strong = effects::with_strength(d, e, self.settings.effect_strength[e as usize]);
                            &strong
                        }
                        _ => d,
                    };
                    let widened;
                    let d = match plan.get(&i) {
                        Some(maps) => {
                            widened = wide::apply(d, maps);
                            &widened
                        }
                        None => d,
                    };
                    let lifted;
                    let d = match self.movie_lift(d) {
                        Some(x) => {
                            lifted = x;
                            &lifted
                        }
                        None => d,
                    };
                    let reached;
                    let d = match self.ui.lines.filter(|_| self.ui.route).and_then(|l| ui_layer::reach_bottom(d, l)) {
                        Some(x) => {
                            reached = x;
                            &reached
                        }
                        None => d,
                    };
                    let dbg = match self.draw_debug.is_some() {
                        true => {
                            let reads_fb = self.samples_target(d);
                            let route = self.ui.route || hud_dbg.get(i).copied().unwrap_or(false);
                            self.draw_debug.as_mut().map(|x| x.plan(d, route, reads_fb)).unwrap_or_default()
                        }
                        false => debug_draws::Plan::default(),
                    };
                    self.art_now = art.get(&i).cloned();
                    let reads = self.pc_reads_swap(&mut enc, &mut b, i);
                    if self.ui.route && !dbg.skip && self.live_hud_on() {
                        self.live_hud_draw(i, dbg.replace.as_ref().unwrap_or(d));
                    }
                    if !dbg.skip && !self.efx_draw(&mut enc, &mut b, i, d, self.ui.route, mem) {
                        self.draw(&mut enc, &mut b, dbg.replace.as_ref().unwrap_or(d), mem);
                        // Audit item 2: a GS-path draw inside a PC tick (effects the fx
                        // pipeline took and HUD draws the HUD renderer took are
                        // not counted).
                        if self.drew_gs && self.pc.active && self.pc.layout.is_some() && pc_copy.is_none() && !dbg.skip && self.replay.alpha.is_none() {
                            self.pc.gs_draws += 1;
                            if sor_fast::env::var_os("SOR_PC_DEBUG").is_some() {
                                eprintln!(
                                    "pc: gs-path draw {i} in a pc tick: fbp {:#x} fbw {} psm {:#x} fbmsk {:#x} tme {} tex {:#x} kind {:?} n {} hud {} path {} effect list {}",
                                    d.state.frame.fbp(), d.state.frame.fbw(), d.state.frame.psm(), d.state.frame.fbmsk(), d.state.tme, d.state.tex0.tbp0(), d.kind, d.vertices.len(), self.ui.route, d.path, self.efx.idx.contains(&i)
                                );
                                eprintln!(
                                    "pc:   tex0 {:#x} abe {} alpha {:#x} test {:#x} zbuf {:#x} scissor {:?} fx {:?} v {:?}",
                                    d.state.tex0.0, d.state.abe, d.state.alpha.0, d.state.test.0, d.state.zbuf.0, d.state.scissor, crate::effects::classify(d),
                                    d.vertices.iter().take(2).map(|v| (v.x, v.y, v.s, v.t, v.rgba)).collect::<Vec<_>>()
                                );
                            }
                        }
                    }
                    if let Some(slot) = reads {
                        self.flush(&mut enc, &mut b);
                        self.pc.reads_swapped = false;
                        self.pc_copy_swap(slot);
                    }
                    self.art_now = None;
                    if let Some(slot) = pc_copy {
                        self.flush(&mut enc, &mut b);
                        self.pc_copy_swap(slot);
                        self.pc.copied = true;
                    }
                    self.ui.route = false;
                    self.vertex_shift = None;
                    for x in &dbg.after {
                        self.draw(&mut enc, &mut b, x, mem);
                    }
                }
                Command::MemWrite { rect, pixels } => {
                    if let Some(px) = pixels {
                        self.mem_write(&mut enc, &mut b, rect, px);
                    }
                }
                Command::MemRead(_) => {}
                // Native renderer items (sor-native): drawn by the native
                // host once it is attached; ignored otherwise.
                Command::Native { ctx, .. } => {
                    self.draw_native_faded(&mut enc, &mut b, c, fades.get(&i).copied(), mem);
                    if light && rt_points.binary_search(&i).is_ok() {
                        self.rt_skip();
                    } else if rt_points.binary_search(&i).is_ok() {
                        let l = self.gprof_label(c);
                        self.gmark(&mut enc, l);
                        self.rt_run(&mut enc, &mut b);
                        self.gmark(&mut enc, "ray tracing");
                        self.gpu_start(&mut enc);
                        self.sky_run(&mut enc, &mut b);
                        self.gmark(&mut enc, "sky");
                        self.world_fx_run(&mut enc, &mut b);
                        self.gmark(&mut enc, "world fx");
                        self.candles_run(&mut enc, &mut b, ctx, mem);
                        self.embers_run(&mut enc, &mut b, ctx, mem);
                        self.atmos_run(&mut enc, &mut b);
                        self.gmark(&mut enc, "atmosphere");
                        self.gpu_start(&mut enc);
                    }
                    if near_fade::ends(&fades, i) {
                        self.near_fade_after(&mut enc, &mut b, ctx, mem);
                    }
                }
                Command::VSync { .. } => {
                    self.grade_lut = self.grade.finish();
                    self.fixtures_end_frame();
                    self.atmos.frame = Default::default();
                    if let Some(x) = self.draw_debug.as_mut() {
                        x.end_frame(self.frame, self.display);
                    }
                    self.native_end_frame();
                    self.frame += 1;
                    // Submit per frame: everything dropped while recording
                    // (uploads' staging memory, replaced buffers) is only
                    // freed once its commands are submitted, so a list
                    // spanning many frames would hold all of it.
                    enc = self.submit(enc, &mut b);
                    since_submit = 0;
                    continue;
                }
            }
            since_submit += 1;
            if since_submit >= 4096 {
                enc = self.submit(enc, &mut b);
                since_submit = 0;
            }
        }
        self.efx_flush(&mut enc, &mut b, mem);
        if let Some((k, t)) = last {
            self.prof[k] += t.elapsed();
        }
        let t = std::time::Instant::now();
        self.submit(enc, &mut b);
        self.prof[5] += t.elapsed();
        if trace {
            let now = self.pc_probe();
            eprintln!("pc-trace frame {} end slot {} shown {:?} probe {probe:?} -> {now:?}", self.frame, self.pc.slot, self.pc.shown);
        }
        self.pc_slot_report("exec-end");
    }

    /// A game frame the render thread is too far behind to draw ("Keep
    /// game speed"): only what later frames count on is done (the game's
    /// memory writes, the frame's end bookkeeping, native frame aging);
    /// nothing is drawn and no picture is made, so the caller presents
    /// nothing and the last picture stays up. Only for a frame of 3D play
    /// after one drawn the PC way (`pc_frame`): its picture lives in the PC
    /// slots, which this leaves alone. Any other frame (menus, loading,
    /// movies: cheap, and they may build pictures once that later frames
    /// read) does nothing and returns false: the caller draws it as usual.
    /// The front end's spare-memory channel: frames' memory copies the
    /// renderer is done with go back there (see `give_back_mem`).
    pub fn set_mem_return(&mut self, tx: std::sync::mpsc::SyncSender<Box<LocalMemory>>) {
        self.mem_back = Some(tx);
    }

    /// Hands a frame's memory copy back for reuse (dropped when there is no
    /// channel or it is full).
    pub fn give_back_mem(&mut self, mem: Box<LocalMemory>) {
        if let Some(tx) = &self.mem_back {
            let _ = tx.try_send(mem);
        }
    }

    /// unseen-light-v1: whether this game frame's ray tracing, sky,
    /// world effects and atmosphere are left out: it is unseen (pictures
    /// the game places itself are on show, `set_unseen`), drawn the PC way
    /// with its own clear (a tick with no clear is copied as drawn by the
    /// replays, so it is drawn in full), and not a replay. With path tracing
    /// at 4K that is most of the frame's GPU time, for a picture never
    /// shown. `SOR_UNSEEN_LIGHT=0`: drawn in full (old).
    fn unseen_light(&self) -> bool {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| std::env::var("SOR_UNSEEN_LIGHT").map_or(true, |v| v.trim() != "0"))
            && self.replay.unseen
            && self.replay.alpha.is_none()
            && self.pc.active
            && self.pc.layout.is_some()
            && self.pc.clear.is_some_and(|c| !c.seed)
            && !self.split_wanted()
    }

    /// Whether this game frame's 3D scene is prepared but not drawn: the same
    /// frames `unseen_light` leaves unlit, whose picture nothing reads. The
    /// pictures between draw the scene themselves. `SOR_UNSEEN_DRAWS=1`:
    /// drawn all the same (old).
    fn unseen_draws(&self) -> bool {
        static OLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        !*OLD.get_or_init(|| std::env::var("SOR_UNSEEN_DRAWS").is_ok_and(|v| v.trim() == "1")) && self.unseen_light()
    }

    pub fn execute_light(&mut self, cmds: &[Command], _mem: &LocalMemory) -> bool {
        if !self.pc_frame() || !self.pc.active || self.pc.layout.is_none() || !self.held.is_empty() || self.replay.alpha.is_some() {
            return false;
        }
        let native_3d = cmds.iter().any(|c| match c {
            Command::Native { frame, anchor, .. } => self.native.get(frame).and_then(|f| f.entries.get(*anchor as usize)).is_some_and(|e| {
                matches!(e.item, sor_native::Item::Model(_) | sor_native::Item::Models(_) | sor_native::Item::Stage(_))
            }),
            _ => false,
        });
        if !native_3d {
            return false;
        }
        let mut b = Batch::default();
        let mut enc = self.device.create_command_encoder(&Default::default());
        for c in cmds {
            match c {
                Command::MemWrite { rect, pixels: Some(px) } => {
                    self.fb_copy = None;
                    self.mem_write(&mut enc, &mut b, rect, px);
                }
                Command::VSync { .. } => {
                    self.atmos.frame = Default::default();
                    // No native_end_frame: nothing native was drawn, and
                    // moving the native backends' frame slots on would free
                    // retired buffers that recorded-later uploads still name
                    // (Vulkan: copy into a destroyed buffer, device lost).
                    self.frame += 1;
                    enc = self.submit(enc, &mut b);
                }
                _ => {}
            }
        }
        self.submit(enc, &mut b);
        self.light_frames += 1;
        true
    }

    /// Game frames `execute_light` dropped so far.
    pub fn light_frames(&self) -> u64 {
        self.light_frames
    }

    /// Debug tools: attaches the draw inspector and pass views (`None`
    /// takes them off; see [`debug_draws`]).
    pub fn set_draw_debug(&mut self, link: Option<debug_draws::DrawDebug>) {
        self.draw_debug = link.map(debug_draws::State::new);
    }

    /// Whether a draw samples a frame buffer the game drew (as
    /// `target_as_texture` would pick one).
    fn samples_target(&self, d: &Draw) -> bool {
        if !d.state.tme {
            return false;
        }
        let tbp = d.state.tex0.tbp0();
        if tbp % 32 != 0 {
            return false;
        }
        let page = tbp / 32;
        matches!(
            d.state.tex0.psm(),
            psm::CT32 | psm::CT24 | psm::CT16 | psm::CT16S | psm::T8H | psm::T4HL | psm::T4HH
        ) && self.targets.keys().any(|k| k & 0xffff == page)
    }

    /// In-game cutscenes that fill a wide screen (`Settings::cutscenes_fill`),
    /// as the movies do: the game's black bars are left out and the camera
    /// is brought closer by as much, so the shot keeps the framing the game
    /// gave it between them. The bars slide in and out over about a second,
    /// and the camera moves with them. Returns the commands without the
    /// bars while there are any.
    fn fill_cutscene(&mut self, cmds: &[Command]) -> Option<Vec<Command>> {
        let st = self.settings;
        self.settings.fov = self.fov_set;
        self.wide.bars_hidden = false;
        if !st.widescreen || !st.cutscenes_fill || st.cutscenes_43 || self.movie.as_ref().is_some_and(|m| m.active(self.movie_now())) {
            return None;
        }
        // The camera is the native renderer's: VU1's 3D is already
        // projected, so a frame with any keeps its bars.
        if cmds.iter().any(|c| matches!(c, Command::Draw(d) if d.path == 1)) {
            return None;
        }
        let height = self.display.1 as f32;
        let ([top, bottom], out) = self.wide.take_bars(cmds, self.display.0 as f32, height)?;
        self.settings.fov = self.fov_set / wide::bars_zoom(top, bottom, height, st.picture_aspect());
        self.wide.bars_hidden = true;
        Some(out)
    }

    /// The 2D shape changes for `cmds` on a wide picture (empty otherwise).
    fn plan_wide(&mut self, cmds: &[Command]) -> wide::Plan {
        let st = self.settings;
        if !st.widescreen && st.fov == 1.0 {
            self.wide = wide::WideState::default();
            return wide::Plan::new();
        }
        let aspect = if st.widescreen { st.picture_aspect() } else { 4.0 / 3.0 };
        let mut lay = wide::Layout::new(self.display.0, aspect, st.hud_aspect);
        lay.cy = self.display.1 as f32;
        lay.height = self.display.1 as f32;
        // EE-projected 3D scales about the camera's centre, as VU1's does
        // (it used the read-out height, the bottom: with a wider field of
        // view flames and glows slid down).
        lay.world_cy = self.wide.centre_y;
        lay.fov = st.fov;
        lay.cutscenes_43 = st.cutscenes_43 && st.widescreen;
        lay.fix_2d = st.fix_2d;
        lay.hud_scale = access::hud_scale();
        let targets = &self.targets;
        let is_target = |d: &Draw| {
            let tbp = d.state.tex0.tbp0();
            if tbp % 32 != 0 {
                return false;
            }
            // As `target_as_texture` picks one: a buffer starting at the
            // texture's page, read in a format it can reinterpret.
            let page = tbp / 32;
            matches!(
                d.state.tex0.psm(),
                psm::CT32 | psm::CT24 | psm::CT16 | psm::CT16S | psm::T8H | psm::T4HL | psm::T4HH
            ) && targets.keys().any(|k| k & 0xffff == page)
        };
        // Native models and levels count as the frame's 3D (see
        // `wide::WideState::native_3d`).
        self.wide.native_3d.clear();
        self.wide.native_clears.clear();
        for c in cmds {
            if let Command::Native { frame, anchor, .. } = c {
                match self.native.get(frame).and_then(|f| f.entries.get(*anchor as usize)).map(|e| &e.item) {
                    Some(sor_native::Item::Model(_) | sor_native::Item::Models(_) | sor_native::Item::Stage(_)) => {
                        self.wide.native_3d.insert((*frame, *anchor));
                    }
                    Some(sor_native::Item::Frame(op)) if !op.inner && matches!(op.kind, sor_native::items::FrameOpKind::Clear { .. }) => {
                        self.wide.native_clears.insert((*frame, *anchor));
                    }
                    _ => {}
                }
            }
        }
        self.live_fx.place = Some(lay.world());
        self.wide.plan(cmds, lay, &is_target)
    }

    /// Encodes the batch, submits the encoder, frees what is no longer
    /// needed and returns a fresh encoder.
    fn submit(&mut self, mut enc: gpu::CommandEncoder, b: &mut Batch) -> gpu::CommandEncoder {
        self.flush(&mut enc, b);
        self.rhi_flush(&mut enc);
        let t = std::time::Instant::now();
        if self.scene.rhi.is_some() || !self.scene.queued.is_empty() {
            // Native hand-overs (and DLSS, `taa`) recorded since the last
            // submit go first, in order (see `native_scene::Rhi`).
            self.scene.start_recording();
            self.scene.start_due = false;
            let mut cbs = self.scene.queued.take();
            cbs.push(enc.finish());
            let index = self.queue.submit(cbs);
            if let (Some(r), Some(i)) = (self.scene.rhi.as_mut(), Some(&index)) {
                r.submitted(i);
            }
        } else {
            self.queue.submit([enc.finish()]);
        }
        self.prof[6] += t.elapsed();
        // Drop textures unused for a while, and one-shot uploads (memory
        // writes into frame buffers) now that their draws are submitted.
        let frame = self.frame;
        self.drop_idle_targets();
        if frame % IDLE_DROP_EVERY == 0 {
            if let Some(h) = self.hud2d.as_mut() {
                h.keep_layers(self.ui.live_views());
            }
            self.taa.up.drop_idle(frame);
            self.taa.drop_idle();
            self.tonemap.drop_idle();
        }
        // Big ones (HUD, button-prompt and text sheets at 2048x2048, pack
        // replacements) stay much longer: such a sheet comes back every
        // few seconds in a fight (a prompt, a banner), and making it again
        // took 7-8 ms of the render thread (mips made on the CPU). The
        // budget below still drops them when memory runs short.
        // `SOR_SHEET_KEEP=0`: every texture goes after 120 frames unused.
        let keep_big = sheet_keep();
        self.textures.retain(|_, t| {
            let s = t.tex.size();
            let idle = if keep_big && !t.scene && s.width as u64 * s.height as u64 >= BIG_TEXELS { 36_000 } else { 120 };
            !t.one_shot && frame.saturating_sub(t.last_used) < idle
        });
        // And keep decoded textures within a budget (oldest out first).
        let bytes = |t: &CachedTex| {
            let s = t.tex.size();
            s.width as u64 * s.height as u64 * 4 * 4 / 3
        };
        let mut total: u64 = self.textures.values().map(bytes).sum();
        if total > TEXTURE_BUDGET {
            let mut old: Vec<(u64, u64, u64)> = self
                .textures
                .iter()
                .map(|(&k, t)| (t.last_used, k, bytes(t)))
                .collect();
            old.sort_unstable();
            for (used, k, n) in old {
                if total <= TEXTURE_BUDGET * 3 / 4 || used == frame {
                    break;
                }
                self.textures.remove(&k);
                total -= n;
            }
        }
        if sor_fast::env::var_os("SOR_RENDER_STATS").is_some() && frame >= self.stats_next {
            self.stats_next = frame + 60;
            let w = std::mem::take(&mut self.work);
            let p = std::mem::take(&mut self.prof);
            let c = std::mem::take(&mut self.churn);
            let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0 / 60.0;
            eprintln!(
                "render stats frame {frame}: {}; last 60 frames: {} passes, {} copies, {} flushes, {} draw records; \
                 cpu ms/frame: gs {:.2} models {:.2} stage {:.2} other-native {:.2} memwrite {:.2} frame-end {:.2} \
                 (queue {:.2}) present {:.2}; {} buffers dropped for the budget, {} made",
                self.stats(),
                w[0],
                w[1],
                w[2],
                w[3],
                ms(p[0]),
                ms(p[1]),
                ms(p[2]),
                ms(p[3]),
                ms(p[4]),
                ms(p[5]),
                ms(p[6]),
                ms(p[7]),
                c[0],
                c[1]
            );
            eprintln!("{}", prof::take(60.0));
            eprintln!("{}", gsmem_text());
            // Every 600 frames: where video memory goes (Vulkan allocator).
            if frame % 600 < 60 || sor_fast::env::var_os("SOR_VK_MEMREPORT").is_some() {
                if let Some(r) = self.device.memory_report(30) {
                    eprintln!("{r}");
                }
            }
            if self.pc_frame() {
                eprintln!("{}", self.pc_stats());
            }
            if self.ui.on {
                eprintln!("ui layer: {} draws, {} folds", self.ui.drawn, self.ui.folds);
            }
            if let Some(u) = &self.hud2d {
                eprintln!(
                    "ui native: {} draws, {} passes; GS path: {} fb reads, {} blends the layer cannot hold, {} after a fold, {} -",
                    u.stats.draws, u.stats.passes, self.ui_gs[0], self.ui_gs[1], self.ui_gs[2], self.ui_gs[3]
                );
            }
        }
        self.device.create_command_encoder(&Default::default())
    }

    /// What the renderer holds, for diagnosing memory use.
    pub fn stats(&self) -> String {
        let mb = |b: u64| b / (1024 * 1024);
        let t: u64 = self
            .targets
            .values()
            .map(|t| t.tex.width() as u64 * t.tex.height() as u64 * 8)
            .sum();
        let d: u64 = self
            .depths
            .values()
            .map(|d| d._tex.width() as u64 * d._tex.height() as u64 * 4)
            .sum();
        let x: u64 = self
            .textures
            .values()
            .map(|c| c.tex.width() as u64 * c.tex.height() as u64 * 4)
            .sum();
        format!(
            "{} targets {} MB, {} depths {} MB, {} textures {} MB, {} pipelines, scale {:?}",
            self.targets.len(),
            mb(t),
            self.depths.len(),
            mb(d),
            self.textures.len(),
            mb(x),
            self.pipelines.len(),
            self.settings.scale
        )
    }

    /// Makes sure a target exists for `fbp`, `fbw` wide and at least
    /// `height` lines. Returns true if a new one was made (and seeded from
    /// memory).
    #[allow(clippy::too_many_arguments)]
    fn ensure_target(
        &mut self,
        enc: &mut gpu::CommandEncoder,
        b: &mut Batch,
        fbp: u32,
        fbw: u32,
        fpsm: u8,
        height: u32,
        mem: &LocalMemory,
    ) -> u32 {
        let _prof = prof::time(prof::Part::EnsureTarget);
        let fbw = fbw.max(1);
        let key = tkey(fbp, fbw);
        let width = fbw * 64;
        // Audit item 8: what still asks for a GS-shaped buffer in a PC tick
        // (`SOR_TARGET_WHY=1`, the first callers by name).
        static WHY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if self.pc.active && *WHY.get_or_init(|| std::env::var_os("SOR_TARGET_WHY").is_some()) {
            let bt = std::backtrace::Backtrace::force_capture().to_string();
            let fns: Vec<&str> = bt.lines().filter(|l| l.contains("sor_render::") && !l.contains("ensure_target")).take(3).map(|l| l.trim()).collect();
            eprintln!("target-why {fbp:#x}/{fbw} h {height}: {fns:?}");
        }
        // At least 512 lines (a whole PS2 frame), in powers of two, so frame
        // buffers sharing a depth buffer mostly have the same size and it is
        // rarely remade mid-frame (depth buffers are kept per height too:
        // a main buffer that started short and grew lost the native items'
        // depth, arena sand). Strip buffers are the exception (see
        // `fewest_lines`).
        let max_lines = (self.device.limits().max_texture_dimension_2d as f32
            / self.settings.scale[1])
            .floor() as u32;
        let height = height
            .clamp(1, 2048)
            .next_power_of_two()
            .clamp(self.fewest_lines(key, height), 2048)
            .min(max_lines.max(1));
        let frame = self.frame;
        // The PC picture stands in the back buffer's place for the display
        // copy's resolve (`pc_aa_copy_begin`): it keeps its own (screen)
        // height. Growing it to the GS path's 512 lines here (the clamp
        // draw of an unclamped picture did, in arena fights) made the
        // resolve see a 512-line picture: TAA/DLSS dropped out for those
        // frames. The same while it stands there for a draw that copies the
        // frame aside (`pc_reads_swap`): the arena's knock-down blur grew it
        // every tick, and the scene was black behind the HUD until the blur
        // was over. `SOR_PC_AA_GROW=1` = old.
        if (self.pc.aa_swapped || self.pc.reads_swapped) && self.pc.layout.is_some_and(|l| l.scene == key) && !pc_aa_grow_old() {
            if let Some(t) = self.targets.get_mut(&key) {
                t.last_used = frame;
                return key;
            }
        }
        if let Some(t) = self.targets.get_mut(&key) {
            t.last_used = frame;
            if t.height >= height {
                return key;
            }
        }
        self.flush(enc, b);
        let (pw, ph) = self.px(width, height);
        self.make_room(pw as u64 * ph as u64 * 8, Some(key), None);
        self.churn[1] += 1;
        self.fb_copy = None;
        let tex = self.new_color(width, height, "gs target");
        let view = tex.create_view(&Default::default());
        let old = self.targets.remove(&key);
        let had_old = old.is_some();
        if let Some(o) = &old {
            let (cw, ch) = self.px(o.width.min(width), o.height.min(height));
            self.work[1] += 1;
            enc.copy_texture_to_texture(
                o.tex.as_image_copy(),
                tex.as_image_copy(),
                gpu::Extent3d {
                    width: cw,
                    height: ch,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.targets.insert(
            key,
            Target {
                tex,
                view,
                _fbw: fbw,
                width,
                height,
                wrote16: old
                    .as_ref()
                    .map(|o| o.wrote16)
                    .unwrap_or(matches!(fpsm, psm::CT16 | psm::CT16S)),
                unclamped: old.as_ref().is_some_and(|o| o.unclamped),
                dirty: old.as_ref().map_or([0, 0, width, height], |o| o.dirty),
                last_used: frame,
            },
        );
        // Seed the new area from local memory (the GS memory is the truth
        // for anything not drawn on the GPU yet).
        let p = if matches!(fpsm, psm::CT32 | psm::CT24 | psm::CT16 | psm::CT16S) {
            fpsm
        } else {
            psm::CT32
        };
        let y0 = if had_old {
            old.as_ref().map(|o| o.height).unwrap_or(0)
        } else {
            0
        };
        if y0 >= height {
            return key;
        }
        let h = height - y0;
        if seed_from_uploads() {
            // Black, with the uploads into this buffer that came before it
            // existed, in order (in native drawing nothing else writes GS
            // memory, so this is what memory holds).
            let mut px = vec![0u32; (width * h) as usize];
            let mut used = Vec::new();
            for (n, (r, data)) in self.orphan_writes.iter().enumerate() {
                if r.bp != fbp * 32 || r.bw.max(1) != fbw {
                    continue;
                }
                used.push(n);
                for yy in 0..r.h {
                    let y = r.y + yy;
                    if y < y0 || y >= height {
                        continue;
                    }
                    for xx in 0..r.w {
                        let x = r.x + xx;
                        if x < width {
                            px[((y - y0) * width + x) as usize] = data[(yy * r.w + xx) as usize];
                        }
                    }
                }
            }
            for n in used.into_iter().rev() {
                self.orphan_writes.remove(n);
            }
            let rect = MemRect { bp: fbp * 32, bw: fbw, psm: p, x: 0, y: y0, w: width, h };
            self.blit_pixels(b, key, &rect, &px);
            return key;
        }
        GSMEM_READS[0].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        GSMEM_READS[1].fetch_add(u64::from(width * h), std::sync::atomic::Ordering::Relaxed);
        let mut px = Vec::with_capacity((width * h) as usize);
        for y in y0..height {
            for x in 0..width {
                px.push(sor_gs::tex::fb_to_rgba(
                    p,
                    mem.read_pixel(p, fbp * 32, fbw, x, y),
                ));
            }
        }
        let rect = MemRect {
            bp: fbp * 32,
            bw: fbw,
            psm: p,
            x: 0,
            y: y0,
            w: width,
            h,
        };
        self.blit_pixels(b, key, &rect, &px);
        key
    }

    /// Writes RGBA8 pixels into a target rectangle by drawing a sprite.
    fn blit_pixels(&mut self, b: &mut Batch, fbp: u32, rect: &MemRect, px: &[u32]) {
        let id = self.next_upload_id;
        self.next_upload_id += 1;
        self.upload_as(id, rect.w, rect.h, px, true);
        let Some(t) = self.targets.get(&fbp) else {
            return;
        };
        let mut u = Uniforms {
            rt: [t.width as f32, t.height as f32, 0.0, 0.0],
            tex: [rect.w as f32, rect.h as f32, 1.0, 0.0],
            f0: [1, 1, 1, 1],
            sc: [1.0, 1.0, 0.0, 0.0],
            ..Default::default()
        };
        u.f3 = [0, 1, 0, 3];
        u.f2 = [0, 0, 1, 1];
        let (x0, y0) = (rect.x as f32, rect.y as f32);
        let (x1, y1) = (x0 + rect.w as f32, y0 + rect.h as f32);
        let v = |x: f32, y: f32, s: f32, t: f32| GpuVertex {
            pos: [x, y, 0.0],
            color: [128; 4],
            stq: [s, t, 1.0],
            fog: 1.0,
        };
        let (w, h) = (rect.w as f32, rect.h as f32);
        let verts = [
            v(x0, y0, 0.0, 0.0),
            v(x1, y0, w, 0.0),
            v(x0, y1, 0.0, h),
            v(x1, y0, w, 0.0),
            v(x1, y1, w, h),
            v(x0, y1, 0.0, h),
        ];
        // Pixel-exact copy: no half-pixel offset.
        u.rt[3] = 0.0;
        let mask = if rect.psm == psm::CT24 { 0x7 } else { 0xf };
        b.push(
            Recorded {
                fbp,
                ui: false,
                zbp: None,
                pipe: PipeKey {
                    blend: None,
                    write_mask: mask,
                    depth: None,
                    ui: false,
                },
                uniform_offset: 0,
                tex_bind: TexBind::Cached(id),
                first: 0,
                count: 0,
                scissor: [0, 0, t.width, t.height],
                blend_constant: 0.0,
            },
            u,
            &verts,
        );
    }

    fn mem_write(
        &mut self,
        _enc: &mut gpu::CommandEncoder,
        b: &mut Batch,
        rect: &MemRect,
        px: &[u32],
    ) {
        // Only frame buffers we hold on the GPU need updating; textures are
        // decoded from memory by sor-gs at draw time.
        if rect.bp % 32 != 0 {
            return;
        }
        let key = tkey(rect.bp / 32, rect.bw);
        let fits = self
            .targets
            .get(&key)
            .map(|t| rect.y + rect.h <= t.height)
            .unwrap_or(false);
        if fits {
            let r = [rect.x, rect.y, rect.x + rect.w, rect.y + rect.h];
            let e = self.movie_acc.entry(key).or_insert(r);
            *e = [e[0].min(r[0]), e[1].min(r[1]), e[2].max(r[2]), e[3].max(r[3])];
            if self.ui.layers.contains_key(&key) {
                self.flush(_enc, b);
                self.ui.drop_layer(key);
            }
            self.blit_pixels(b, key, rect, px);
            let [sx, sy] = self.settings.scale;
            if self.settings.smooth_2d && sx.max(sy) > 1.001 {
                let r = [rect.x, rect.y, rect.x + rect.w, rect.y + rect.h];
                let e = self.lowres.entry(key).or_insert((rect.psm, r));
                if e.0 == rect.psm {
                    e.1 = [e.1[0].min(r[0]), e.1[1].min(r[1]), e.1[2].max(r[2]), e.1[3].max(r[3])];
                }
                if seed_from_uploads() && px.len() == (rect.w * rect.h) as usize {
                    // What memory would hold there, for the refilter.
                    let tw = self.targets.get(&key).map_or(0, |t| t.width);
                    let th = self.targets.get(&key).map_or(0, |t| t.height);
                    let (w, buf) = self.lowres_px.entry(key).or_insert_with(|| (tw, vec![0; (tw * th) as usize]));
                    if (*w, buf.len()) != (tw, (tw * th) as usize) {
                        // The target was remade at another size: keep what fits.
                        let mut n = vec![0u32; (tw * th) as usize];
                        for y in 0..th.min(buf.len() as u32 / (*w).max(1)) {
                            for x in 0..tw.min(*w) {
                                n[(y * tw + x) as usize] = buf[(y * *w + x) as usize];
                            }
                        }
                        (*w, *buf) = (tw, n);
                    }
                    for yy in 0..rect.h {
                        for xx in 0..rect.w {
                            let (x, y) = (rect.x + xx, rect.y + yy);
                            if x < *w {
                                if let Some(d) = buf.get_mut((y * *w + x) as usize) {
                                    *d = px[(yy * rect.w + xx) as usize];
                                }
                            }
                        }
                    }
                }
            }
        } else if seed_from_uploads() && px.len() == (rect.w * rect.h) as usize {
            // Kept for a target made later (bounded: oldest go first).
            self.orphan_writes.retain(|(r, _)| (r.bp, r.bw, r.x, r.y, r.w, r.h) != (rect.bp, rect.bw, rect.x, rect.y, rect.w, rect.h));
            self.orphan_writes.push_back((*rect, px.to_vec()));
            let mut total: usize = self.orphan_writes.iter().map(|(_, p)| p.len()).sum();
            while total > ORPHAN_PX_MAX {
                let Some((_, p)) = self.orphan_writes.pop_front() else { break };
                total -= p.len();
            }
        }
    }

    /// Redraws the frame-buffer areas the CPU wrote since the last draw
    /// (`lowres`) from GS memory with smooth (bicubic) upscaling. The game
    /// plays its movies by writing each frame into the frame buffer in
    /// 16x16 blocks; copied pixel for pixel, a PS2-sized picture showed as
    /// big square blocks at high resolutions. Done once the whole picture
    /// is in, so filtering crosses the block edges without seams. Small
    /// writes (lookup tables, noise patterns) are left exact.
    fn refilter_lowres(&mut self, b: &mut Batch, mem: &LocalMemory) {
        let pending: Vec<_> = self.lowres.drain().collect();
        for (key, (p, r)) in pending {
            let (w, h) = (r[2].saturating_sub(r[0]), r[3].saturating_sub(r[1]));
            if w < 64 || h < 32 || w * h < 8192 {
                continue;
            }
            let Some(t) = self.targets.get(&key) else {
                continue;
            };
            if r[3] > t.height {
                continue;
            }
            let (fbp, fbw) = (key & 0xffff, t._fbw);
            let p = if matches!(p, psm::CT32 | psm::CT24 | psm::CT16 | psm::CT16S) {
                p
            } else {
                continue;
            };
            let mut px = Vec::with_capacity((w * h) as usize);
            if seed_from_uploads() {
                // From the uploads' own pixels (`lowres_px`).
                let Some((bw, buf)) = self.lowres_px.get(&key) else { continue };
                for y in r[1]..r[3] {
                    for x in r[0]..r[2] {
                        px.push(buf.get((y * bw + x) as usize).copied().unwrap_or(0));
                    }
                }
            } else {
            GSMEM_READS[2].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            GSMEM_READS[3].fetch_add(u64::from(w * h), std::sync::atomic::Ordering::Relaxed);
            for y in r[1]..r[3] {
                for x in r[0]..r[2] {
                    px.push(sor_gs::tex::fb_to_rgba(
                        p,
                        mem.read_pixel(p, fbp * 32, fbw, x % 2048, y % 2048),
                    ));
                }
            }
            }
            let rect = MemRect {
                bp: fbp * 32,
                bw: fbw,
                psm: p,
                x: r[0],
                y: r[1],
                w,
                h,
            };
            let n = b.draws.len();
            self.blit_pixels(b, key, &rect, &px);
            // Filtered (bicubic) instead of the exact copy.
            if b.draws.len() > n {
                let off = b.draws[n].uniform_offset as usize;
                let mut u: Uniforms =
                    bytemuck::pod_read_unaligned(&b.uniforms[off..off + std::mem::size_of::<Uniforms>()]);
                u.f3[0] = 1;
                u.opt[3] = 2;
                b.uniforms[off..off + std::mem::size_of::<Uniforms>()].copy_from_slice(bytemuck::bytes_of(&u));
            }
        }
    }

    fn draw(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, d: &Draw, mem: &LocalMemory) {
        let _prof = prof::time(prof::Part::Draw);
        if self.clamping == 0 && !self.converting {
            self.drew_gs = false;
        }
        // Taken first: the format-conversion and clamp passes below draw too.
        let shift = if self.clamping == 0 && !self.converting { self.vertex_shift.take() } else { None };
        let st = &d.state;
        let fbp = st.frame.fbp();
        let sc = st.scissor;
        if sc.x0() > sc.x1() || sc.y0() > sc.y1() {
            return;
        }
        self.draws += 1;
        self.movie_overlay(d);
        // The lines this draw can reach: the scissor, or less when its
        // vertices stop short of it (strip buffers keep a full-height
        // scissor but draw one strip).
        let lowest = d.vertices.iter().fold(0.0f32, |m, v| m.max(v.y));
        let lines = (sc.y1() + 1).min(lowest.ceil().max(0.0) as u32 + 2);
        let fbp = self.ensure_target(
            enc,
            b,
            fbp,
            st.frame.fbw(),
            st.frame.psm(),
            lines,
            mem,
        );
        // The PC frame: draws into the back buffer go to the picture
        // (`pc_frame`; only ticks where that is exact get here).
        let pc_depth = match self.pc_target_for(fbp) {
            Some(slot) if self.clamping == 0 && !self.converting && !self.ui.route => {
                self.flush(enc, b);
                self.pc_seed(enc);
                Some(self.pc_ensure(slot))
            }
            _ => None,
        };
        let fbp = pc_depth.map_or(fbp, |p| p.0);
        // The GS keeps one memory; we keep each buffer as pixels of the
        // width it was last drawn with. When the game switches a buffer
        // between 16- and 32-bit formats, convert it first so the stored bits
        // stay exactly what memory would hold.
        let fb16 = matches!(st.frame.psm(), psm::CT16 | psm::CT16S);
        if !self.converting && self.targets.get(&fbp).is_some_and(|t| t.wrote16 != fb16) {
            let t = &self.targets[&fbp];
            let conv = convert_draw(st.frame.fbp(), t._fbw, fb16, t.height);
            self.converting = true;
            self.draw(enc, b, &conv, mem);
            self.converting = false;
            self.draws -= 1;
        }
        let (tw, th) = {
            let t = &self.targets[&fbp];
            (t.width, t.height)
        };
        let top = self.clamping == 0 && !self.converting;
        // The HUD's own renderer holds more blends (text halos); see `sor_ui::blend`.
        let holds = if self.hud2d.is_some() {
            !st.test.date()
                && (0..3).all(|c| (st.frame.fbmsk() >> (c * 8)) & 0xff == 0)
                && sor_ui::blend(st.abe, st.alpha.a(), st.alpha.b(), st.alpha.c(), st.alpha.d()).is_some()
        } else {
            ui_layer::holds(st)
        };
        let ui = top && self.ui.route && self.ui.stopped != Some(self.frame) && holds;
        // A blend that reads the frame buffer must see clamped values. A
        // draw into the HUD layer reads the layer, not the frame buffer: the
        // buffer is neither clamped for it nor marked by it (below).
        // SOR_UI_CLAMP_OLD=1: as before (clamp passes over the GS buffer).
        let reads_cd = st.abe && (st.alpha.a() == 1 || st.alpha.b() == 1 || st.alpha.d() == 1);
        if reads_cd && self.clamping == 0 && (!ui || ui_clamp_old()) {
            self.clamp_target(enc, b, fbp, mem);
        }
        if ui {
            let up = self.hud_up();
            let size = ui_layer::scaled(self.targets[&fbp].tex.size(), up);
            // Starting (clearing or resizing) a layer: the HUD renderer's
            // queued draws go first.
            let starts = !self.ui.layers.get(&fbp).is_some_and(|l| l.frame == self.frame && l.tex.size() == size && l.up == up);
            if starts {
                if let Some(un) = self.hud2d.as_mut() {
                    un.flush(&self.device, &self.queue, enc);
                }
            }
            self.ui.begin(&self.device, enc, fbp, size, up, self.frame);
            if starts {
                if let Some(un) = self.hud2d.as_mut() {
                    let l = &self.ui.layers[&fbp];
                    un.start_layer(&self.device, enc, &l.view, [l.tex.width(), l.tex.height()]);
                }
            }
        } else if top
            && self.ui.layers.contains_key(&fbp)
            // A draw that writes only alpha leaves the picture (and its HUD).
            && (self.ui.route || (0..3).any(|c| (st.frame.fbmsk() >> (c * 8)) & 0xff != 0xff))
        {
            self.flush(enc, b);
            if self.ui.route {
                // A HUD draw the layer cannot hold: the HUD so far goes
                // into the scene, and the rest of the frame's HUD with it.
                let bounds = self.hud2d.as_ref().map(|h| {
                    let lv = self.ui.view(fbp);
                    (h.floor(lv).clone(), h.ceiling(lv).clone())
                });
                let small = self.hud_shrink(enc, fbp);
                let (small, bounds) = match small {
                    Some((v, b)) => (Some(v), b.or_else(|| bounds.map(|_| (self.no_floor.1.clone(), self.no_ceiling.1.clone())))),
                    None => (None, bounds),
                };
                self.ui.fold(&self.device, enc, fbp, &self.targets[&fbp].view, small, bounds);
                self.fb_copy = None;
                self.ui.stopped = Some(self.frame);
                if let Some(t) = self.targets.get_mut(&fbp) {
                    t.dirty = [0, 0, t.width, t.height];
                    t.unclamped = true;
                }
            } else {
                // The buffer is being redrawn: its old HUD is gone.
                self.ui.drop_layer(fbp);
            }
        }

        // FBMSK that keeps part of a channel: the GPU can only mask whole
        // channels, so merge the bits in the shader against a copy of the
        // frame buffer (blending is done there too).
        let fb16 = matches!(st.frame.psm(), psm::CT16 | psm::CT16S);
        let fm = st.frame.fbmsk();
        let fm_eff = if fb16 {
            ((fm >> 3) & 0x1f) | ((fm >> 6) & 0x3e0) | ((fm >> 9) & 0x7c00) | ((fm >> 16) & 0x8000)
        } else {
            fm
        };
        // Not for a HUD layer at the screen's size: the copy is the scene's
        // size, and only alpha can be partly kept there, which a layer does
        // not store.
        let hud_up = if ui { self.ui.up(fbp) } else { [1.0, 1.0] };
        let partial = self.clamping == 0
            && hud_up == [1.0, 1.0]
            && if fb16 {
                [0x1fu32, 0x3e0, 0x7c00]
                    .iter()
                    .any(|&f| fm_eff & f != 0 && fm_eff & f != f)
            } else {
                (0..4).any(|c| {
                    let byte = (fm >> (c * 8)) & 0xff;
                    byte != 0 && byte != 0xff
                })
            };
        if partial {
            self.flush(enc, b);
            let copy = self.scratch(1, &fbp);
            // Only the pixels this draw can touch are read back.
            let sc = st.scissor;
            let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for v in &d.vertices {
                x0 = x0.min(v.x);
                y0 = y0.min(v.y);
                x1 = x1.max(v.x);
                y1 = y1.max(v.y);
            }
            let r = [
                (x0.floor().max(0.0) as u32).max(sc.x0()),
                (y0.floor().max(0.0) as u32).max(sc.y0()),
                (x1.ceil().max(0.0) as u32 + 1).min(sc.x1() + 1),
                (y1.ceil().max(0.0) as u32 + 1).min(sc.y1() + 1),
            ];
            self.copy_rect(enc, fbp, &copy, r);
            self.pending_dst = Some(copy);
        }

        // Texture source.
        let mut u = Uniforms {
            sc: [1.0, 1.0, 0.0, 0.0],
            ..Default::default()
        };
        if partial {
            let a = st.alpha;
            u.msk = [
                fm_eff,
                1,
                a.a() | a.b() << 2 | a.c() << 4 | a.d() << 6 | (st.abe as u32) << 8,
                fb16 as u32,
            ];
        }
        let mut tex_bind = TexBind::None;
        let mut uv_shift = [0.0f32; 2];
        let mut snap = false;
        let wbox = write_box(d);
        if !st.tme {
            self.note_write(fbp, wbox);
        }
        if st.tme {
            let t0 = st.tex0;
            u.tex = [t0.width() as f32, t0.height() as f32, 1.0, 0.0];
            let ta = st.texa;
            u.texa = [
                ta.ta0() as f32,
                ta.ta1() as f32,
                ta.aem() as u32 as f32,
                0.0,
            ];
            let read = read_box(d);
            let tat = self.target_as_texture(enc, b, t0, d.palette.as_deref(), mem, fbp, read);
            self.note_write(fbp, wbox);
            if let Some((bind, mode, zbits, zmap, src)) = tat {
                u.zmap = zmap;
                u.sc[0] = src[0];
                u.sc[1] = src[1];
                u.tex[3] = mode as f32;
                u.texa[3] = zbits;
                tex_bind = TexBind::TargetCopy(bind);
                snap = d.kind == sor_gs::draw::DrawKind::Sprites && (1..=5).contains(&mode);
                // A filtered sprite that shrinks its source (two or more
                // texels per pixel): see `texel_box` in gs.wgsl.
                if self.settings.smooth_glow
                    && st.fst
                    && st.tex1.mmag()
                    && d.kind == sor_gs::draw::DrawKind::Sprites
                {
                    let (mut x0, mut x1, mut s0, mut s1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
                    for v in &d.vertices {
                        x0 = x0.min(v.x);
                        x1 = x1.max(v.x);
                        s0 = s0.min(v.s);
                        s1 = s1.max(v.s);
                    }
                    if x1 > x0 && (s1 - s0) >= 1.5 * (x1 - x0) {
                        u.opt[3] = 1;
                    }
                }
                // The GS samples a pixel's texture coordinate at the pixel's
                // corner, so a filtered copy whose UVs sit on whole texels
                // reads between two texels (the game's own half-pixel blur).
                // A rendered pixel is mapped to the middle of its GS pixel,
                // so without this the copy lands up to half a GS pixel
                // further along: the depth-of-field layer then sits a whole
                // GS pixel off the picture it is blended over (a doubled,
                // blocky outline at high resolutions).
                // Format-reinterpreting views (mode 6 up) are read one GS
                // pixel per GS pixel at full resolution (gs.wgsl) and take
                // no shift.
                if st.fst
                    && st.tex1.mmag()
                    && d.kind == sor_gs::draw::DrawKind::Sprites
                    && (1..=5).contains(&mode)
                {
                    let s = self.scale_of(fbp);
                    uv_shift = sprite_uv_shift(&d.vertices, [s[0] * hud_up[0], s[1] * hud_up[1]]);
                }
            } else if let Some((h, w, hh)) = self
                .art_now
                .clone()
                .filter(|_| self.settings.crisp_text)
                .and_then(|r| Some((d.texture.as_ref()?.get(mem), r)))
                .and_then(|(t, r)| Some((self.font.picture(t, Some(&r), None, self.prompt_set.as_ref())?, t.width, t.height)))
                .filter(|(h, _, _)| self.sheet_turn(h))
            {
                // A wide picture with words in it: the words redrawn.
                self.upload(h.id, h.width, h.height, &h.texels);
                tex_bind = TexBind::Cached(h.id);
                u.sc[0] = h.width as f32 / w.max(1) as f32;
                u.sc[1] = h.height as f32 / hh.max(1) as f32;
                u.opt[2] = 1;
            } else if let Some((r, w, hh)) = self
                .art_now
                .clone()
                .and_then(|r| d.texture.as_ref().map(|t| (r, t.width, t.height)))
            {
                // A wide picture's piece (`scan_wide_art`): the texture's
                // texel space cut from the wide image, read through the
                // upscaled-source path.
                self.upload(r.id, r.width, r.height, &r.texels);
                tex_bind = TexBind::Cached(r.id);
                u.sc[0] = r.width as f32 / w.max(1) as f32;
                u.sc[1] = r.height as f32 / hh.max(1) as f32;
                u.opt[2] = 1;
            } else if let Some(h) = d.texture.as_ref().filter(|_| self.settings.hud_art && st.fst).and_then(|t| {
                let t = t.get(mem);
                self.hud_art.hires(t, self.texture_replacer.as_mut(), self.settings.crisp_text, self.settings.item_art, self.prompt_set.as_ref())
            }).filter(|h| self.sheet_turn(h)) {
                // The life-bar frame drawn from vector art, with the crisp
                // digits and the button icons: the sheet's 8x copy, read through the upscaled-source path.
                self.upload(h.id, h.width, h.height, &h.texels);
                tex_bind = TexBind::Cached(h.id);
                u.sc[0] = hud_art::SCALE as f32;
                u.sc[1] = hud_art::SCALE as f32;
                u.opt[2] = 1;
            } else if let Some(h) = d.texture.as_ref().filter(|_| self.settings.item_art && d.path != 1).and_then(|t| {
                let t = t.get(mem);
                self.item_art.hires(t, self.texture_replacer.as_mut(), self.settings.crisp_text)
            }).filter(|h| self.sheet_turn(h)) {
                // The weapon and item pictures with clean edges.
                self.upload(h.id, h.width, h.height, &h.texels);
                tex_bind = TexBind::Cached(h.id);
                u.sc[0] = item_art::SCALE as f32;
                u.sc[1] = item_art::SCALE as f32;
                u.opt[2] = 1;
            } else if let Some(h) = d
                .texture
                .as_ref()
                .filter(|_| matches!(d.kind, sor_gs::draw::DrawKind::Sprites | sor_gs::draw::DrawKind::Triangles))
                .and_then(|t| Some((t, self.prompt_set.as_ref()?)))
                .and_then(|(t, set)| {
                    let tex = t.get(mem);
                    Some((self.prompts.hires(tex, set)?, tex.width as f32, tex.height as f32))
                })
                .filter(|(sw, tw, th)| {
                    // Each primitive's texel box: sprites are vertex pairs,
                    // quads two triangles (STQ coordinates are scaled to
                    // texels; floating labels such as "Talk" use them).
                    let per = if d.kind == sor_gs::draw::DrawKind::Sprites { 2 } else { 6 };
                    let prims: Vec<[f32; 4]> = d
                        .vertices
                        .chunks(per)
                        .map(|q| {
                            let (mut a, mut b) = ([f32::MAX; 2], [f32::MIN; 2]);
                            for v in q {
                                let (s, t) = if st.fst {
                                    (v.s, v.t)
                                } else {
                                    let q = if v.q != 0.0 { v.q } else { 1.0 };
                                    (v.s / q * tw, v.t / q * th)
                                };
                                a = [a[0].min(s), a[1].min(t)];
                                b = [b[0].max(s), b[1].max(t)];
                            }
                            [a[0], a[1], b[0], b[1]]
                        })
                        .collect();
                    sw.takes(&prims)
                })
                .map(|(sw, _, _)| sw)
                .map(|sw| sw.hires.clone())
                .filter(|h| self.sheet_turn(h))
            {
                // PC button prompts: an icon of the message or HUD texture,
                // redrawn for the keys or controller in use.
                self.upload(h.id, h.width, h.height, &h.texels);
                tex_bind = TexBind::Cached(h.id);
                u.sc[0] = prompts::SCALE as f32;
                u.sc[1] = prompts::SCALE as f32;
                u.opt[2] = 1;
            } else if let Some(h) = d
                .texture
                .as_ref()
                .filter(|_| self.settings.crisp_text && st.fst)
                .and_then(|t| self.font.hires(t.get(mem)))
                .filter(|h| self.sheet_turn(h))
            {
                // Crisp text: the font sheet's high-resolution copy, read
                // through the upscaled-source path with bilinear filtering.
                self.upload(h.id, h.width, h.height, &h.texels);
                tex_bind = TexBind::Cached(h.id);
                u.sc[0] = font::SCALE as f32;
                u.sc[1] = font::SCALE as f32;
                u.opt[2] = 1;
            } else if let Some((h, w, hh)) = d
                .texture
                .as_ref()
                .filter(|_| self.settings.crisp_text && d.path != 1)
                .and_then(|t| {
                    let t = t.get(mem);
                    Some((self.font.picture(t, None, self.texture_replacer.as_mut(), self.prompt_set.as_ref())?, t.width, t.height))
                })
                .filter(|(h, _, _)| self.sheet_turn(h))
            {
                // A picture with words in it: the words redrawn.
                self.upload(h.id, h.width, h.height, &h.texels);
                tex_bind = TexBind::Cached(h.id);
                u.sc[0] = h.width as f32 / w.max(1) as f32;
                u.sc[1] = h.height as f32 / hh.max(1) as f32;
                u.opt[2] = 1;
            } else if let Some(h) = d.texture.as_ref().and_then(|t| {
                let t = t.get(mem);
                let packs = self.texture_replacer.as_mut()?;
                // A 3D draw (the game's own path, while an area's native one
                // starts): nothing to keep for a menu.
                let r = if scene_draw(d.path, st.fst) { packs.replace(t)? } else { packs.replace_ui(t)? };
                Some((r, t.width, t.height))
            }) {
                // A mod's texture pack: the replacement, read through the
                // upscaled-source path when it is larger than the original.
                let (r, w, hh) = h;
                // A sheet a 2D draw has used keeps its long stay.
                let scene = scene_draw(d.path, st.fst) && self.textures.get(&r.id).is_none_or(|c| c.scene);
                self.upload(r.id, r.width, r.height, &r.texels);
                if let Some(c) = self.textures.get_mut(&r.id) {
                    c.scene = scene;
                }
                tex_bind = TexBind::Cached(r.id);
                let (sx, sy) = (r.width as f32 / w.max(1) as f32, r.height as f32 / hh.max(1) as f32);
                if sx.max(sy) > 1.001 {
                    u.sc[0] = sx;
                    u.sc[1] = sy;
                    u.opt[2] = 1;
                } else {
                    let c = st.clamp;
                    if self.settings.smooth_textures && !st.fst && c.wms() == c.wmt() && c.wms() <= 1 {
                        u.opt[0] = 1 + c.wms();
                    }
                }
            } else if let Some(t) = &d.texture {
                let t = {
                    let _prof = prof::time(prof::Part::TexGet);
                    t.get(mem)
                };
                self.upload(t.id, t.width, t.height, &t.texels);
                tex_bind = TexBind::Cached(t.id);
                // Only perspective (STQ) 3D draws: sprites and HUD art keep
                // their exact texels. Region clamp/repeat stays manual.
                let c = st.clamp;
                if self.settings.smooth_textures && !st.fst && c.wms() == c.wmt() && c.wms() <= 1 {
                    u.opt[0] = 1 + c.wms();
                }
                // 2D art drawn with nearest sampling: sharp bilinear.
                let sharp = (self.settings.scale[0] * hud_up[0]).max(self.settings.scale[1] * hud_up[1]).round() as u32;
                if self.settings.smooth_2d && st.fst && sharp > 1 && !st.tex1.mmag() {
                    u.opt[1] = sharp;
                }
            }
        }
        if partial {
            // Rebind with the frame buffer copy alongside the texture.
            tex_bind = match tex_bind {
                TexBind::TargetCopy(bg) => TexBind::TargetCopy(bg),
                TexBind::Cached(id) => {
                    let t = self.textures[&id].tex.clone();
                    TexBind::TargetCopy(Arc::new(self.make_bind(Some(&t), None, None)))
                }
                TexBind::None => TexBind::TargetCopy(Arc::new(self.make_bind(None, None, None))),
            };
            self.pending_dst = None;
        }
        let [sx, sy] = self.scale_of(fbp);
        let (sx, sy) = (sx * hud_up[0], sy * hud_up[1]);
        u.rt = [tw as f32, th as f32, depth_scale(st), 1.0];
        u.sc[2] = 0.5 / sx;
        u.sc[3] = 0.5 / sy;
        u.f0 = [
            st.tme as u32,
            st.fst as u32,
            st.tex0.tfx(),
            st.tex0.tcc() as u32,
        ];
        let test = st.test;
        let atst_active = test.ate() && test.atst() != 1;
        u.f1 = [st.fge as u32, atst_active as u32, test.atst(), test.aref()];
        let c = st.clamp;
        u.f2 = [
            0,
            (st.fba && st.frame.psm() == psm::CT32) as u32,
            c.wms(),
            c.wmt(),
        ];
        u.zmap[3] = (fb16 && self.clamping == 0 && !partial) as u32;
        if let Some(t) = self.targets.get_mut(&fbp) {
            t.wrote16 = fb16;
            if self.clamping == 0 && st.abe && (!ui || ui_clamp_old()) {
                // Bounding box of the draw, inside the scissor.
                let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                for v in &d.vertices {
                    x0 = x0.min(v.x);
                    y0 = y0.min(v.y);
                    x1 = x1.max(v.x);
                    y1 = y1.max(v.y);
                }
                let r = [
                    (x0.floor().max(0.0) as u32).max(sc.x0()),
                    (y0.floor().max(0.0) as u32).max(sc.y0()),
                    (x1.ceil().max(0.0) as u32 + 1).min(sc.x1() + 1),
                    (y1.ceil().max(0.0) as u32 + 1).min(sc.y1() + 1),
                ];
                if r[0] < r[2] && r[1] < r[3] {
                    t.dirty = if t.unclamped {
                        [
                            t.dirty[0].min(r[0]),
                            t.dirty[1].min(r[1]),
                            t.dirty[2].max(r[2]),
                            t.dirty[3].max(r[3]),
                        ]
                    } else {
                        r
                    };
                    t.unclamped = true;
                }
            }
        }
        u.clampv = [c.minu(), c.maxu(), c.minv(), c.maxv()];
        let bilinear = st.tme && st.tex1.mmag();
        let (blend_shader, blend_key) = if self.clamping != 0 {
            (
                [1, 0, 3],
                BlendKey {
                    src: gpu::BlendFactor::One,
                    dst: gpu::BlendFactor::One,
                    op: if self.clamping == 1 {
                        gpu::BlendOperation::Min
                    } else {
                        gpu::BlendOperation::Max
                    },
                },
            )
        } else if st.abe {
            blend_for(st.alpha)
        } else {
            (
                [1, 0, 3],
                BlendKey {
                    src: gpu::BlendFactor::One,
                    dst: gpu::BlendFactor::Zero,
                    op: gpu::BlendOperation::Add,
                },
            )
        };
        u.f3 = [
            bilinear as u32,
            blend_shader[0],
            blend_shader[1],
            blend_shader[2],
        ];
        let fc = st.fogcol;
        u.fog = [
            (fc & 0xff) as f32,
            ((fc >> 8) & 0xff) as f32,
            ((fc >> 16) & 0xff) as f32,
            st.alpha.fix() as f32,
        ];

        // Colour write mask from FBMSK (whole channels only) and the format.
        let m = st.frame.fbmsk();
        let mut mask = 0u32;
        for ch in 0..4 {
            if (m >> (ch * 8)) & 0xff != 0xff {
                mask |= 1 << ch;
            }
        }
        if partial {
            mask = 0xf;
        }
        if matches!(st.frame.psm(), psm::CT24 | psm::Z24) || self.clamping != 0 {
            mask &= 0x7;
        }

        // Depth.
        let zmsk = st.zbuf.zmsk();
        let ztst = if test.zte() { test.ztst() } else { 1 };
        let cmp = match ztst {
            0 => gpu::CompareFunction::Never,
            1 => gpu::CompareFunction::Always,
            2 => gpu::CompareFunction::GreaterEqual,
            _ => gpu::CompareFunction::Greater,
        };
        let use_depth = !zmsk || ztst >= 2 || ztst == 0;
        let zbp = if use_depth {
            Some(match pc_depth {
                Some((_, z)) => z,
                None => self.ensure_depth(enc, b, st.zbuf.zbp(), st.zbuf.psm(), tw, th),
            })
        } else {
            None
        };

        // Screen-effect sprites cover whole GS pixels, as on the PS2 (see
        // `snap_sprites`).
        let snapped = (snap && shift.is_none() && self.clamping == 0 && self.settings.scale.iter().any(|&s| s > 1.001))
            .then(|| snap_sprites(&d.vertices));
        let mut verts: Vec<GpuVertex> = snapped
            .as_deref()
            .unwrap_or(&d.vertices)
            .iter()
            .enumerate()
            .map(|(i, v)| (v, shift.as_ref().and_then(|s| s.get(i / 6)).copied().unwrap_or([0.0; 2])))
            .map(|(v, sh)| GpuVertex {
                pos: [v.x + sh[0], v.y + sh[1], v.z as f32],
                color: v.rgba,
                stq: [v.s - uv_shift[0], v.t - uv_shift[1], v.q],
                fog: v.fog as f32 / 255.0,
            })
            .collect();
        let blend = if st.abe && !partial {
            Some(blend_key)
        } else if ui {
            // Opaque: c = Cs, k = 0.
            Some(BlendKey {
                src: gpu::BlendFactor::One,
                dst: gpu::BlendFactor::Zero,
                op: gpu::BlendOperation::Add,
            })
        } else {
            None
        };
        if ui {
            // The layer's alpha is k; FBA only marks the stored alpha.
            u.f2[1] = 0;
            mask |= 0x8;
            self.ui.drawn += 1;
        }
        if top && self.ui.route && !ui && self.hud2d.is_some() {
            // A HUD draw the layer cannot hold (or after one, this frame).
            self.ui_gs[if self.ui.stopped == Some(self.frame) { 2 } else { 1 }] += 1;
        }
        if ui && self.hud2d.is_some() {
            let al = st.alpha;
            let why = if matches!(tex_bind, TexBind::TargetCopy(_)) {
                Some(0)
            } else if partial {
                Some(3)
            } else {
                None
            };
            let bl = sor_ui::blend(st.abe, al.a(), al.b(), al.c(), al.d());
            let scissor_gs = [sc.x0(), sc.y0(), sc.x1() + 1, sc.y1() + 1];
            match (why, bl) {
                (Some(w), _) => self.ui_gs[w] += 1,
                (None, None) => self.ui_gs[1] += 1,
                (None, Some(_)) if matches!(cmp, gpu::CompareFunction::Never) && zbp.is_some() => return,
                (None, Some(bl)) => {
                    // Keep the order with the GS path's own layer draws
                    // (a fallback): record those first.
                    if !self.ui_native_last {
                        self.flush(enc, b);
                        self.ui_native_last = true;
                    }
                    let texture = match &tex_bind {
                        TexBind::Cached(id) => self.textures.get(id).map(|t| t.tex.clone()),
                        _ => None,
                    };
                    if bl.neg && shift.is_some() && u.opt[2] == 1 {
                        // The dark copies around an outlined character, off
                        // the redrawn sheet: softened into one edge.
                        u.opt[2] = 2;
                        for q in verts.chunks_exact_mut(6) {
                            font::widen_soft(q);
                        }
                    }
                    let p = sor_ui::UiParams {
                        rt: u.rt,
                        tex: u.tex,
                        f0: u.f0,
                        f1: u.f1,
                        f2: u.f2,
                        clampv: u.clampv,
                        f3: [u.f3[0], bl.src[0], bl.src[1], bl.src[2]],
                        fog: u.fog,
                        opt: u.opt,
                        sc: u.sc,
                    };
                    let layer = &self.ui.layers[&fbp];
                    let lsize = [layer.tex.width(), layer.tex.height()];
                    let (lw, lh) = (lsize[0], lsize[1]);
                    let fx = |v: u32| ((v as f32 * sx).round() as u32).min(lw);
                    let fy = |v: u32| ((v as f32 * sy).round() as u32).min(lh);
                    let (x0, y0, x1, y1) = (fx(scissor_gs[0]), fy(scissor_gs[1]), fx(scissor_gs[2]), fy(scissor_gs[3]));
                    let mut ud = sor_ui::UiDraw {
                        params: p,
                        vertices: bytemuck::cast_slice(&verts),
                        texture: texture.as_ref(),
                        keep: bl.keep,
                        neg: bl.neg,
                        fix: st.alpha.fix() as f32 / 128.0,
                        scissor: [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)],
                        // The HUD orders its pieces with depth (z just
                        // under the maximum, written, GEQUAL).
                        depth: zbp.map(|_| (cmp, !zmsk)),
                        color: true,
                    };
                    let un = self.hud2d.as_mut().expect("checked above");
                    let afail = test.afail();
                    un.push(&self.device, &layer.view, lsize, &ud);
                    if atst_active && afail != 0 {
                        // Pixels failing the alpha test: colour only
                        // (FB_ONLY, RGB_ONLY; the layer's alpha is its k)
                        // or depth only (ZB_ONLY).
                        ud.params.f2[0] = 1;
                        ud.color = afail != 2;
                        ud.depth = zbp.map(|_| (cmp, afail == 2 && !zmsk));
                        un.push(&self.device, &layer.view, lsize, &ud);
                    }
                    return;
                }
            }
        }
        if ui && self.ui_native_last {
            // A layer draw the HUD renderer could not take: its queued
            // draws come first.
            if self.hud2d.as_ref().is_some_and(|h| h.pending()) {
                self.flush(enc, b);
            }
            self.ui_native_last = false;
        }
        if top {
            self.drew_gs = true;
        }
        let scissor = [sc.x0(), sc.y0(), sc.x1() + 1, sc.y1() + 1];
        let blend_constant = st.alpha.fix() as f64 / 128.0;
        let rec = |pipe: PipeKey, tex_bind: TexBind| Recorded {
            fbp,
            ui,
            zbp,
            pipe,
            uniform_offset: 0,
            tex_bind,
            first: 0,
            count: 0,
            scissor,
            blend_constant,
        };
        let depth = zbp.map(|_| (cmp, !zmsk));
        let afail = test.afail();
        if atst_active && afail != 0 {
            // Pass 1: pixels that pass the alpha test, full writes.
            b.push(
                rec(
                    PipeKey {
                        blend,
                        write_mask: mask,
                        depth,
                        ui,
                    },
                    tex_bind.clone(),
                ),
                u,
                &verts,
            );
            // Pass 2: pixels that fail, writing only what AFAIL allows.
            let (fmask, zwrite) = match afail {
                1 => (mask, false),       // FB_ONLY
                2 => (0, !zmsk),          // ZB_ONLY
                _ if ui => (mask, false), // RGB_ONLY: a UI layer's alpha is its k
                _ => (mask & 0x7, false), // RGB_ONLY
            };
            let mut u2 = u;
            u2.f2[0] = 1;
            b.push(
                rec(
                    PipeKey {
                        blend,
                        write_mask: fmask,
                        depth: zbp.map(|_| (cmp, zwrite)),
                        ui,
                    },
                    tex_bind,
                ),
                u2,
                &verts,
            );
        } else {
            b.push(
                rec(
                    PipeKey {
                        blend,
                        write_mask: mask,
                        depth,
                        ui,
                    },
                    tex_bind,
                ),
                u,
                &verts,
            );
        }
        let _ = DrawKind::Triangles;
        // A whole-buffer copy carries the source's HUD layer along.
        if top && !ui && !self.ui.layers.is_empty() {
            if let Some(page) = ui_layer::copy_source(d) {
                let src = self.ui.layers.keys().copied().find(|&k| k & 0xffff == page && k != fbp);
                if let Some(src) = src {
                    self.flush(enc, b);
                    let size = self.targets[&fbp].tex.size();
                    if let Some(l) = self.ui.layers.remove(&src) {
                        if l.fits(size) {
                            self.ui.drop_layer(fbp);
                            self.ui.layers.insert(fbp, l);
                        } else {
                            self.ui.spare = Some(l);
                        }
                    }
                }
            }
        }
    }

    /// Clamps a target's colours to 0..=255 if a blend may have left them
    /// outside, as the GS does after every blend (COLCLAMP).
    fn clamp_target(
        &mut self,
        enc: &mut gpu::CommandEncoder,
        b: &mut Batch,
        key: u32,
        mem: &LocalMemory,
    ) {
        let _prof = prof::time(prof::Part::Clamp);
        let Some(t) = self.targets.get(&key) else {
            return;
        };
        if !t.unclamped || self.clamping != 0 {
            return;
        }
        let (fbw, wrote16) = (t._fbw, t.wrote16);
        let r = [
            t.dirty[0],
            t.dirty[1],
            t.dirty[2].min(t.width),
            t.dirty[3].min(t.height),
        ];
        for pass in [1u8, 2] {
            if r[0] >= r[2] || r[1] >= r[3] {
                break;
            }
            let d = clamp_draw(key & 0xffff, fbw, wrote16, r, pass == 1);
            self.clamping = pass;
            self.draw(enc, b, &d, mem);
            self.clamping = 0;
            self.draws -= 1;
        }
        if let Some(t) = self.targets.get_mut(&key) {
            t.unclamped = false;
        }
    }

    /// If `tex0` points at a frame buffer or depth buffer held on the GPU,
    /// returns a bind group for a copy of it and the shader mode that reads
    /// it in the texture's format (see `gs.wgsl`), plus the depth buffer's
    /// bit depth for depth sources.
    fn target_as_texture(
        &mut self,
        enc: &mut gpu::CommandEncoder,
        b: &mut Batch,
        t0: Tex0,
        palette: Option<&[u32; 256]>,
        mem: &LocalMemory,
        dst: u32,
        read: Option<[u32; 4]>,
    ) -> Option<(Arc<Bind>, u32, f32, [u32; 4], [f32; 2])> {
        let _prof = prof::time(prof::Part::TargetTex);
        if t0.tbp0() % 32 != 0 {
            return None;
        }
        let page = t0.tbp0() / 32;
        let p = t0.psm();
        // Depth buffers sampled as Z formats.
        let want = page | ((t0.tbw().max(1) * 64) << 16);
        let depth_key = if self.depths.contains_key(&want) {
            Some(want)
        } else {
            self.depths.keys().find(|&&k| k & 0xffff == page).copied()
        };
        if let (true, Some(dkey)) = (
            matches!(p, psm::Z32 | psm::Z24 | psm::Z16 | psm::Z16S),
            depth_key,
        ) {
            let (w, h, zpsm) = self.depths.get(&dkey).map(|d| (d.width, d.height, d.psm))?;
            self.flush(enc, b);
            let (pw, ph) = self.px(w, h);
            // One copy texture, reused while the size holds: at 4K a fresh
            // one per draw was tens of MB each, several times a frame.
            let size = gpu::Extent3d {
                width: pw,
                height: ph,
                depth_or_array_layers: 1,
            };
            let copy = match &self.depth_scratch {
                Some(t) if t.size() == size => t.clone(),
                _ => {
                    let t = self.device.create_texture(&gpu::TextureDescriptor {
                        label: Some("depth copy"),
                        size,
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: gpu::TextureDimension::D2,
                        format: DEPTH_FORMAT,
                        usage: gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                        texture_binding_view_dimension: None,
                    });
                    self.depth_scratch = Some(t.clone());
                    t
                }
            };
            let d = &self.depths[&dkey];
            self.work[1] += 1;
            enc.copy_texture_to_texture(
                d._tex.as_image_copy(),
                copy.as_image_copy(),
                gpu::Extent3d {
                    width: pw,
                    height: ph,
                    depth_or_array_layers: 1,
                },
            );
            let wide = matches!(zpsm, psm::Z32 | psm::Z24);
            let mode = match p {
                psm::Z32 => 6,
                psm::Z24 => 7,
                // A 16-bit view of a 32-bit buffer reads halves of words
                // that sit at other pixels: remap through the swizzles.
                _ if wide => 9,
                _ => 8,
            };
            let zmap = [t0.tbw().max(1), (w / 64).max(1), (p == psm::Z16S) as u32, 0];
            let bits = match zpsm {
                psm::Z32 => 32.0,
                psm::Z24 => 24.0,
                _ => 16.0,
            };
            let bind = self.make_bind(None, None, Some(&copy));
            return Some((Arc::new(bind), mode, bits, zmap, self.settings.scale));
        }
        // A Z format read from a colour buffer: the game copies buffers with
        // Z swizzling on both sides (read and FRAME), which cancels out, so
        // read it as the matching colour format.
        let p = match p {
            psm::Z32 => psm::CT32,
            psm::Z24 => psm::CT24,
            psm::Z16 => psm::CT16,
            psm::Z16S => psm::CT16S,
            p => p,
        };
        let mode = match p {
            psm::CT32 | psm::CT16 | psm::CT16S => 1,
            psm::CT24 => 2,
            psm::T8H => 3,
            psm::T4HL => 4,
            psm::T4HH => 5,
            _ => return None,
        };
        let key = {
            let want = tkey(page, t0.tbw());
            if self.targets.contains_key(&want) {
                want
            } else {
                *self.targets.keys().find(|&&k| k & 0xffff == page)?
            }
        };
        let frame = self.frame;
        if let Some(t) = self.targets.get_mut(&key) {
            t.last_used = frame;
        }
        self.clamp_target(enc, b, key, mem);
        let t = &self.targets[&key];
        let (wrote16, fbw) = (t.wrote16, t._fbw);
        let copy = if key != dst {
            // Another buffer: sampled in place. Passes run in draw order, so
            // it reads what the GS would.
            t.tex.clone()
        } else {
            // The buffer being drawn to (feedback): read a copy. Copies must
            // sit between render passes; the scratch texture is reused, as
            // every draw reading the last copy is encoded by then.
            // Reinterpreting views (16-bit over 32-bit, palette reads) read
            // texels away from their own pixel: those take the whole buffer.
            // T8H/T4HL/T4HH read their own pixel's upper bits: still a box.
            let plain = matches!(mode, 1..=5)
                && !(wrote16 && p != psm::CT16 && p != psm::CT16S)
                && !(!wrote16 && matches!(p, psm::CT16 | psm::CT16S));
            let full = [0, 0, 4096, 4096];
            // SOR_FB_COPY_FULL=1: one whole copy per draw, as before (checks).
            let old_way = sor_fast::env::var_os("SOR_FB_COPY_FULL").is_some();
            let need = if plain && !old_way { read.unwrap_or(full) } else { full };
            // Made (or remade, which forgets `fb_copy`) before the check.
            let copy = self.scratch(0, &key);
            // The copy holds what is needed: reuse it as it is, or bring the
            // part drawn since up to date (the rest is unchanged).
            let held = self.fb_copy.filter(|c| !old_way && c.key == key && rect_contains(c.have, need));
            let reuse = held.is_some_and(|c| !rect_overlaps(c.dirty, need));
            if let (false, Some(c)) = (reuse, held) {
                self.flush(enc, b);
                let d = c.dirty;
                let h = c.have;
                let r = [d[0].max(h[0]), d[1].max(h[1]), d[2].min(h[2]), d[3].min(h[3])];
                self.copy_rect(enc, key, &copy, r);
                self.fb_copy = Some(FbCopy { key, have: h, dirty: [0; 4] });
            } else if !reuse {
                self.flush(enc, b);
                self.copy_rect(enc, key, &copy, need);
                self.fb_copy = Some(FbCopy { key, have: need, dirty: [0; 4] });
            }
            copy
        };
        let pal_tex = if mode >= 3 {
            let pal = palette.copied().unwrap_or([0; 256]);
            let pt = self.device.create_texture(&gpu::TextureDescriptor {
                label: Some("palette"),
                size: gpu::Extent3d {
                    width: 256,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format: gpu::TextureFormat::Rgba8Unorm,
                usage: gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            self.queue.write_texture(
                pt.as_image_copy(),
                bytemuck::cast_slice(&pal),
                gpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(1024),
                    rows_per_image: Some(1),
                },
                gpu::Extent3d {
                    width: 256,
                    height: 1,
                    depth_or_array_layers: 1,
                },
            );
            Some(pt)
        } else {
            None
        };
        let bind = self.make_bind(Some(&copy), pal_tex.as_ref(), None);
        let scale = self.scale_of(key);
        // A 32-bit format read from a buffer drawn as 16-bit: rebuild the
        // words from pairs of 16-bit pixels.
        if wrote16 && p != psm::CT16 && p != psm::CT16S {
            return Some((Arc::new(bind), mode + 10, 0.0, [t0.tbw().max(1), fbw, 0, 0], scale));
        }
        // A 16-bit format read from a buffer drawn as 32-bit: each texel is
        // one half of a word that sits at another pixel.
        if !wrote16 && matches!(p, psm::CT16 | psm::CT16S) {
            return Some((
                Arc::new(bind),
                16,
                0.0,
                [t0.tbw().max(1), fbw, (p == psm::CT16S) as u32, 0],
                scale,
            ));
        }
        Some((Arc::new(bind), mode, 0.0, [0; 4], scale))
    }

    /// A texture bind group; missing parts use 1x1 dummies.
    fn make_bind(
        &self,
        color: Option<&gpu::Texture>,
        palette: Option<&gpu::Texture>,
        depth: Option<&gpu::Texture>,
    ) -> Bind {
        let _prof = prof::time(prof::Part::Bind);
        let v = |t: Option<&gpu::Texture>, d: &gpu::Texture| {
            t.unwrap_or(d).create_view(&Default::default())
        };
        let (c, p, z) = (
            v(color, &self.dummy_color),
            v(palette, &self.dummy_color),
            v(depth, &self.dummy_depth),
        );
        let d = v(self.pending_dst.as_ref(), &self.dummy_color);
        let group = self.device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("gs texture"),
            layout: &self.tex_layout,
            entries: &[
                gpu::BindGroupEntry {
                    binding: 0,
                    resource: gpu::BindingResource::TextureView(&c),
                },
                gpu::BindGroupEntry {
                    binding: 1,
                    resource: gpu::BindingResource::TextureView(&p),
                },
                gpu::BindGroupEntry {
                    binding: 2,
                    resource: gpu::BindingResource::TextureView(&z),
                },
                gpu::BindGroupEntry {
                    binding: 3,
                    resource: gpu::BindingResource::Sampler(&self.samplers[0]),
                },
                gpu::BindGroupEntry {
                    binding: 4,
                    resource: gpu::BindingResource::Sampler(&self.samplers[1]),
                },
                gpu::BindGroupEntry {
                    binding: 5,
                    resource: gpu::BindingResource::TextureView(&d),
                },
            ],
        });
        let texs = [color, palette, depth, self.pending_dst.as_ref()].into_iter().flatten().cloned().collect();
        Bind { group, views: [c, p, z, d], texs }
    }

    fn ensure_depth(
        &mut self,
        enc: &mut gpu::CommandEncoder,
        b: &mut Batch,
        zbp: u32,
        zpsm: u8,
        w: u32,
        h: u32,
    ) -> u32 {
        // Keyed by base, width and (power-of-two) height; a depth buffer used
        // with frame buffers of two sizes is kept twice, as a render pass
        // needs its colour and depth attachments the same size.
        let zbp = zbp | (w << 16) | ((h.next_power_of_two().trailing_zeros() & 7) << 29);
        let frame = self.frame;
        if let Some(d) = self.depths.get_mut(&zbp) {
            d.psm = zpsm;
            d.last_used = frame;
        }
        let ok = self
            .depths
            .get(&zbp)
            .map(|d| d.width == w && d.height == h)
            .unwrap_or(false);
        if !ok {
            if sor_fast::env::var_os("SOR_RENDER_TRACE").is_some() {
                eprintln!("depth {zbp:#x} (re)created {w}x{h} draw {}", self.draws);
            }
            let (pw, ph) = self.px(w, h);
            if self.depths.contains_key(&zbp) {
                // Draws already recorded with the old one must be encoded
                // before it is replaced.
                self.flush(enc, b);
            }
            self.depths.remove(&zbp);
            self.make_room(pw as u64 * ph as u64 * 4, None, Some(zbp));
            let tex = self.device.create_texture(&gpu::TextureDescriptor {
                label: Some("gs depth"),
                size: gpu::Extent3d {
                    width: pw,
                    height: ph,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                // COPY_DST: replays put depth back as it was (replay.rs).
                // TEXTURE_BINDING: DLSS reads it (taa.rs).
                usage: gpu::TextureUsages::RENDER_ATTACHMENT
                    | gpu::TextureUsages::COPY_SRC
                    | gpu::TextureUsages::COPY_DST
                    | gpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = tex.create_view(&Default::default());
            self.depths.insert(
                zbp,
                Depth {
                    _tex: tex,
                    psm: zpsm,
                    view,
                    width: w,
                    height: h,
                    last_used: frame,
                },
            );
            self.fresh_depth.push(zbp);
        }
        zbp
    }

    /// Encodes the recorded draws as render passes.
    fn flush(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch) {
        let _prof = prof::time(prof::Part::Flush);
        // The HUD renderer's queued draws: every caller of `flush` is about
        // to read, copy, drop or present a layer, or submit.
        if let Some(un) = self.hud2d.as_mut() {
            un.flush(&self.device, &self.queue, enc);
        }
        if b.draws.is_empty() {
            return;
        }
        self.work[2] += 1;
        self.work[3] += b.draws.len() as u64;
        let ubuf = self.device.create_buffer(&gpu::BufferDescriptor {
            label: Some("gs uniforms"),
            size: b.uniforms.len() as u64,
            usage: gpu::BufferUsages::UNIFORM | gpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&ubuf, 0, &b.uniforms);
        let vbuf = self.device.create_buffer(&gpu::BufferDescriptor {
            label: Some("gs vertices"),
            size: (b.vertices.len() * std::mem::size_of::<GpuVertex>()).max(16) as u64,
            usage: gpu::BufferUsages::VERTEX | gpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue
            .write_buffer(&vbuf, 0, bytemuck::cast_slice(&b.vertices));
        let ubind = self.device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("gs uniforms"),
            layout: &self.uniform_layout,
            entries: &[gpu::BindGroupEntry {
                binding: 0,
                resource: gpu::BindingResource::Buffer(gpu::BufferBinding {
                    buffer: &ubuf,
                    offset: 0,
                    size: gpu::BufferSize::new(std::mem::size_of::<Uniforms>() as u64),
                }),
            }],
        });
        if self.dummy_bind.is_none() {
            self.dummy_bind = Some(self.make_bind(None, None, None));
        }
        // Passes: runs of draws into one frame buffer. Draws without a
        // depth buffer join a neighbour's pass that has one, with a
        // pipeline that neither tests nor writes depth (the same result as
        // no depth attachment): the game interleaves the two kinds one or
        // two draws at a time, and a pass for each cost hundreds a frame.
        let draws = std::mem::take(&mut b.draws);
        let mut runs: Vec<(usize, usize, Option<u32>)> = Vec::new();
        let mut i = 0;
        while i < draws.len() {
            let fbp = draws[i].fbp;
            let mut zbp = draws[i].zbp;
            let mut j = i;
            while j < draws.len()
                && draws[j].fbp == fbp
                && draws[j].ui == draws[i].ui
                && (draws[j].zbp == zbp || draws[j].zbp.is_none() || zbp.is_none())
            {
                zbp = zbp.or(draws[j].zbp);
                j += 1;
            }
            // A HUD layer at the screen's size (`hud_up`) has no depth buffer
            // of its size; the draws come without one.
            let zbp = zbp.filter(|_| !draws[i].ui || self.ui.up(draws[i].fbp) == [1.0, 1.0]);
            runs.push((i, j, zbp));
            i = j;
        }
        let no_depth = Some((gpu::CompareFunction::Always, false));
        let pipe_for = |r: &Recorded, zbp: Option<u32>| {
            let mut k = r.pipe;
            if zbp.is_none() {
                k.depth = None;
            } else if r.zbp.is_none() {
                k.depth = no_depth;
            }
            k
        };
        if self.gs_on_rhi() {
            self.flush_rhi(enc, b, draws, runs, pipe_for);
            return;
        }
        // Make every pipeline first (needs &mut self).
        for &(i, j, zbp) in &runs {
            for r in &draws[i..j] {
                self.pipeline(pipe_for(r, zbp));
            }
        }
        for &(i, j, zbp) in &runs {
            let fbp = draws[i].fbp;
            let [sx, sy] = if draws[i].ui { self.settings.scale } else { self.scale_of(fbp) };
            let up = if draws[i].ui { self.ui.up(fbp) } else { [1.0, 1.0] };
            let (sx, sy) = (sx * up[0], sy * up[1]);
            let target = &self.targets[&fbp];
            let color_view = if draws[i].ui {
                match self.ui.layers.get(&fbp) {
                    Some(l) => &l.view,
                    None => continue,
                }
            } else {
                &target.view
            };
            let depth_view = zbp.and_then(|z| self.depths.get(&z)).map(|d| &d.view);
            let clear_depth = zbp.map(|z| self.fresh_depth.contains(&z)).unwrap_or(false);
            self.work[0] += 1;
            let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                label: Some("gs pass"),
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations {
                        load: gpu::LoadOp::Load,
                        store: gpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: depth_view.map(|v| {
                    gpu::RenderPassDepthStencilAttachment {
                        view: v,
                        depth_ops: Some(gpu::Operations {
                            load: if clear_depth {
                                gpu::LoadOp::Clear(0.0)
                            } else {
                                gpu::LoadOp::Load
                            },
                            store: gpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some(z) = zbp {
                self.fresh_depth.retain(|&d| d != z);
            }
            pass.set_vertex_buffer(0, vbuf.slice(..));
            let size = ui_layer::scaled(target.tex.size(), up);
            let (tw, th) = (size.width, size.height);
            let fx = |v: u32| ((v as f32 * sx).round() as u32).min(tw);
            let fy = |v: u32| ((v as f32 * sy).round() as u32).min(th);
            for r in &draws[i..j] {
                let (x0, y0) = (fx(r.scissor[0]), fy(r.scissor[1]));
                let (x1, y1) = (fx(r.scissor[2]), fy(r.scissor[3]));
                if x1 <= x0 || y1 <= y0 || r.count == 0 {
                    continue;
                }
                pass.set_pipeline(&self.pipelines[&pipe_for(r, zbp)]);
                pass.set_bind_group(0, &ubind, &[r.uniform_offset]);
                match &r.tex_bind {
                    TexBind::None => pass.set_bind_group(1, self.dummy_bind.as_ref().map(|b| &b.group), &[]),
                    TexBind::Cached(id) => match self.textures.get(id) {
                        Some(t) => pass.set_bind_group(1, &t.bind.group, &[]),
                        None => pass.set_bind_group(1, self.dummy_bind.as_ref().map(|b| &b.group), &[]),
                    },
                    TexBind::TargetCopy(bg) => pass.set_bind_group(1, &bg.group, &[]),
                }
                pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
                pass.set_blend_constant(gpu::Color {
                    r: r.blend_constant,
                    g: r.blend_constant,
                    b: r.blend_constant,
                    a: r.blend_constant,
                });
                pass.draw(r.first..r.first + r.count, 0..1);
            }
            drop(pass);
        }
        b.uniforms.clear();
        b.vertices.clear();
    }

    /// Builds the displayed picture from the privileged registers and
    /// returns it as an RGBA8 texture (`scale` × the read-out size).
    /// A texture to draw the next presented picture into: one of the ring
    /// (`out`) that no thread holds and the GPU is done with, or a new one.
    /// Never one the main thread may still show: drawing into that would
    /// replace the picture it chose with a later one (a shaking picture
    /// with in-between frames).
    /// (Fields passed apart: `present_inner` holds other fields borrowed.)
    fn out_texture(device: &gpu::Device, ring: &mut Vec<gpu::Texture>, full_logged: &mut bool, w: u32, h: u32, format: gpu::TextureFormat) -> gpu::Texture {
        /// At most this many; past it the least recently drawn is reused.
        const MAX: usize = 8;
        ring.retain(|t| t.width() == w && t.height() == h && t.format() == format);
        let at = match ring.iter().position(|t| t.is_unique()) {
            Some(i) => i,
            None if ring.len() < MAX => {
                ring.push(device.create_texture(&gpu::TextureDescriptor {
                    label: Some("display"),
                    size: gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: gpu::TextureDimension::D2,
                    format,
                    usage: gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::COPY_SRC | gpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                }));
                ring.len() - 1
            }
            None => {
                if !*full_logged {
                    *full_logged = true;
                    eprintln!("sor-render: all {MAX} picture textures still in use; reusing the oldest");
                }
                0
            }
        };
        // Most recently drawn last.
        let t = ring.remove(at);
        // Spare textures past two go: a burst of held pictures (settings
        // changes, a stall) grew the ring to 8 and it stayed (4K: 2 GB).
        let mut spare = 0;
        ring.retain(|r| {
            if !r.is_unique() {
                return true;
            }
            spare += 1;
            spare <= 2
        });
        ring.push(t.clone());
        t
    }

    pub fn present(&mut self, regs: &PrivRegs, mem: &LocalMemory) -> Option<gpu::Texture> {
        if self.hold_picture {
            self.fb_copy = None;
            return None;
        }
        let t = std::time::Instant::now();
        self.gmark_now("before present");
        self.pc_slot_report(if self.replay.alpha.is_some() { "present-between" } else { "present-tick" });
        let swap = self.pc_present_begin(regs);
        // The PC picture standing in for the displayed buffer already covers
        // the display (`pc_present_begin` checked): growing it to the GS
        // buffer's 512+ lines here remade it every frame (a new 4K texture,
        // a copy and the extra lines seeded from GS memory on the CPU).
        let stand_in = if swap.is_some() && !pc_regrow_shown() { self.pc.layout.map(|l| l.shown) } else { None };
        let dbg_pre = present_debug(self.frame).then(|| format!(
            "present-dbg frame {} replay {:?} layout {:?} slot {} shown {:?} replay_slot {:?} copied {} aa_swapped {} active {} prev_active {} swap {} stand_in {:?}",
            self.frame, self.replay.alpha, self.pc.layout.map(|l| (l.scene, l.shown)), self.pc.slot, self.pc.shown, self.pc.replay_slot,
            self.pc.copied, self.pc.aa_swapped, self.pc.active, self.pc.prev_active, swap.is_some(), stand_in));
        let out = self.present_inner(regs, mem, stand_in);
        if let Some(pre) = dbg_pre {
            let lit = |px: &[u8]| px.chunks_exact(4).filter(|c| c[0] | c[1] | c[2] != 0).count() as f32 / (px.len() / 4).max(1) as f32;
            let main = if regs.en(0) { 0 } else { 1 };
            let c = regs.circuit(main);
            let src = self.targets.get(&tkey(c.fbp, c.fbw)).map(|t| { let (w, h, px) = self.read_rgba(&t.tex); format!("{w}x{h} lit {:.3}", lit(&px)) });
            let slots: Vec<String> = (0..3).map(|i| self.targets.get(&(pc_frame::PC_KEY + i)).map(|t| { let (w, h, px) = self.read_rgba(&t.tex); format!("{i}:{w}x{h} lit {:.3}", lit(&px)) }).unwrap_or_else(|| format!("{i}:none"))).collect();
            let o = out.as_ref().map(|t| { let (w, h, px) = self.read_rgba(t); format!("{w}x{h} lit {:.3}", lit(&px)) });
            eprintln!("{pre} | shown fbp {:#x} src {src:?} slots {slots:?} out {o:?}", c.fbp);
            if let Some((line, texs)) = self.dbg_present.take() {
                let parts: Vec<String> = texs.iter().map(|(n, t)| { let (w, h, px) = self.read_rgba(t); format!("{n} {w}x{h} {:?} lit {:.3} a {:.3}", t.format(), lit(&px), px.chunks_exact(4).filter(|c| c[3] != 0).count() as f32 / (px.len() / 4).max(1) as f32) }).collect();
                eprintln!("{line} | {}", parts.join(" | "));
            }
        }
        self.vr_presented(&out);
        self.pc_present_end(swap);
        self.gmark_now("present");
        let between = self.replay.alpha.is_some();
        self.gprof_end(between);
        self.prof[7] += t.elapsed();
        out
    }

    fn present_inner(&mut self, regs: &PrivRegs, mem: &LocalMemory, stand_in: Option<u32>) -> Option<gpu::Texture> {
        self.fb_copy = None;
        let en = [regs.en(0), regs.en(1)];
        if !en[0] && !en[1] {
            return None;
        }
        let main = if en[0] { 0 } else { 1 };
        let circ = [regs.circuit(0), regs.circuit(1)];
        let (w, h) = (circ[main].width.max(1), circ[main].height.max(1));
        let mut enc = self.device.create_command_encoder(&Default::default());
        let mut b = Batch::default();
        for (i, c) in circ.iter().enumerate() {
            if en[i] && !(stand_in == Some(tkey(c.fbp, c.fbw)) && self.targets.contains_key(&tkey(c.fbp, c.fbw))) {
                self.ensure_target(&mut enc, &mut b, c.fbp, c.fbw, c.psm, c.dby + c.height, mem);
            }
        }
        if !self.lowres.is_empty() {
            self.refilter_lowres(&mut b, mem);
        }
        self.flush(&mut enc, &mut b);
        // An upscaler's output-size picture stands in for the displayed
        // buffer (`upscale`).
        let shown_keys: Vec<u32> = (0..2).filter(|&i| en[i]).map(|i| tkey(circ[i].fbp, circ[i].fbw)).collect();
        let mut up = self.upscale_for_present(&shown_keys);
        // Effects set to Modern: the native post chain on the scene picture
        // (the HUD and menus are in their own layer, laid over later).
        let fx = self.settings.modern_effects;
        let strength = |e: effects::Effect| if fx.on(e) { self.settings.effect_strength[e as usize] } else { 0.0 };
        let grade = self.grade_lut.clone().filter(|_| fx.on(effects::Effect::ColourGrading));
        let pp = post::Params {
            aa: strength(effects::Effect::EdgeSmoothing),
            bloom: strength(effects::Effect::Bloom),
            grain: strength(effects::Effect::FilmGrain),
            grade: grade.as_ref(),
            // The grain changes at a film's pace (30 a second), however
            // many pictures are shown.
            frame: (self.frame / 2) as u32,
        };
        let main_key = tkey(circ[main].fbp, circ[main].fbw);
        let pp_any = pp.any();
        if let Some(u) = up.as_mut().filter(|_| pp_any) {
            self.upscale_finish(&mut enc, u);
        }
        let post_src = match &up {
            Some(u) => Some(u.tex.clone()),
            None => self.targets.get(&main_key).map(|t| t.tex.clone()),
        };
        let post_view = match (pp.any(), post_src) {
            (true, Some(tex)) => {
                let mut f = native_gs::fs_hook(&mut self.scene, &self.device, &self.queue);
                let hook: post::Hook = f.as_mut().map(|f| f as &mut dyn FnMut(&mut gpu::CommandEncoder, &sor_native_rhi::fs::FsPass) -> bool);
                self.post.run_with(&self.device, &self.queue, &mut enc, &tex, &pp, hook).cloned()
            }
            _ => None,
        };
        let [sx, sy] = self.settings.scale;
        let (ow, oh) = self
            .settings
            .output
            .unwrap_or(((w as f32 * sx) as u32, (h as f32 * sy) as u32));
        // A movie: its picture alone, filling the screen (see `movie_view`).
        let movie = self.movie_view(&circ[main], ow, oh);
        self.movie_zoom = movie.map(|(f, v)| [v[2] / (f[2] * circ[main].width.max(1) as f32), v[3] / (f[3] * circ[main].height.max(1) as f32)]);
        // An in-game cutscene shown at the game's 4:3 framing: the middle
        // of the wide picture.
        let crop = if movie.is_some() {
            1.0
        } else if self.settings.widescreen && self.settings.cutscenes_43 && self.wide.cutscene && !self.wide.flat {
            (4.0 / 3.0) / self.settings.picture_aspect()
        } else {
            1.0
        };
        // The PC frame's picture stands in for a buffer the game filled
        // with a stretching copy: read it at the copy's scale.
        let pc_k = self.pc_present_k;
        let held = &self.held;
        let scale = self.settings.scale;
        let rect = |c: &sor_gs::regs::DisplayCircuit| {
            let w = c.width as f32 * sx;
            let mut r = [
                c.dbx as f32 * sx + w * (1.0 - crop) / 2.0,
                c.dby as f32 * sy,
                w * crop,
                c.height as f32 * sy,
            ];
            let key = tkey(c.fbp, c.fbw);
            let k = match pc_k {
                Some((pk, k)) if pk == key => Some(k),
                _ => held.get(&key).map(|h| [h[0] / scale[0], h[1] / scale[1]]),
            };
            if let Some(k) = k {
                r = [r[0] * k[0], r[1] * k[1], r[2] * k[0], r[3] * k[1]];
            }
            match &movie {
                Some((f, _)) => [r[0] + f[0] * r[2], r[1] + f[1] * r[3], f[2] * r[2], f[3] * r[3]],
                None => r,
            }
        };
        let mut vp = self.settings.picture_rect(ow, oh);
        // A wide picture with no 3D for a while (menus, title, briefings):
        // shown 4:3, with its sides filled (see `fill_menus`) or black.
        let flat = self.settings.widescreen
            && (self.settings.fix_2d && self.wide.flat || crop < 1.0)
            && self.settings.output.is_some();
        let fill = flat && movie.is_none() && crop >= 1.0 && self.settings.fill_menus;
        // The 4:3 part's share of the picture's width (0: no fill).
        let mut fill_share = 0.0;
        if fill && vp[2] > 0.0 {
            fill_share = ((4.0 / 3.0) * vp[3] / vp[2]).min(1.0);
        } else if flat {
            vp = Settings::rect_at(ow as f32, oh as f32, 4.0 / 3.0);
        }
        if let Some((_, v)) = movie {
            vp = v;
        }
        let alp = if regs.mmod() {
            -1.0
        } else {
            regs.alp() as f32 / 255.0
        };
        let bg = regs.bg_rgb();
        let tr = |r: [f32; 4]| match &up {
            Some(u) => [(r[0] - u.origin[0]) * u.k[0], (r[1] - u.origin[1]) * u.k[1], r[2] * u.k[0], r[3] * u.k[1]],
            None => r,
        };
        let mut pu = PresentUniforms {
            r1: tr(rect(&circ[0])),
            r2: tr(rect(&circ[1])),
            mode: [en[0] as u32 as f32, en[1] as u32 as f32, alp, fill_share],
            bg: [
                bg[0] as f32 / 255.0,
                bg[1] as f32 / 255.0,
                bg[2] as f32 / 255.0,
                1.0,
            ],
            ..Default::default()
        };
        // Without an upscaled picture (which brings its HUD along) a HUD
        // layer drawn finer than the picture is read at its own size.
        let hud_k = if up.is_none() { self.ui.up(main_key) } else { [1.0, 1.0] };
        if hud_k != [1.0, 1.0] {
            let r = if main == 0 { pu.r1 } else { pu.r2 };
            let one = (0..2).all(|i| (r[2 + i] * hud_k[i] - vp[2 + i]).abs() < 1.0);
            pu.hud = [hud_k[0], hud_k[1], if one { 1.0 } else { 2.0 }, 0.0];
        }
        pu.out = self.present_hdr_uniforms();
        (pu.filt, pu.look) = access::present_fields();
        if self.vr.hide_hud {
            pu.filt[2] = 1.0;
        }
        let out_format = self.present_format();
        // Frame generation: picture-sized targets for the HUD-less picture
        // and the HUD layer (`framegen`).
        let fg_targets = self.fg_targets(vp, out_format);
        self.tonemap.between = self.replay_alpha().is_some();
        // An upscaled picture shown texel for texel, nothing but the HUD
        // over it: one pass does the rest (`photo::Tonemap::show`).
        let mut shown = None;
        if let Some(u) = up.as_ref().filter(|u| !u.finished && self.one_show_ready()) {
            let r = if main == 0 { pu.r1 } else { pu.r2 };
            let bounds = self.hud2d.as_ref().and_then(|h| h.bounds(&u.ui)).map(|(m, mc)| (m.clone(), mc.clone()));
            let plain = !pp_any
                && movie.is_none()
                && fill_share == 0.0
                && fg_targets.is_none()
                && self.vr.hud_to.is_none()
                // Headings with a floor and a ceiling (`sor_ui`) took the
                // passes apart before (`SOR_SHOW_BOUNDS=0`).
                && (bounds.is_none() || std::env::var("SOR_SHOW_BOUNDS").map_or(true, |v| v != "0"))
                // No colour filter (y is its strength), HUD shown, no crosshair.
                && [pu.filt[0], pu.filt[2], pu.filt[3]] == [0.0; 3]
                && pu.look == [1.0, 1.0, 0.0, 0.0]
                && (!(en[0] && en[1]) || pu.r1 == pu.r2);
            if plain && shows_texels(r, vp, [u.tex.width(), u.tex.height()]) {
                if let Some(tone) = self.show_tone() {
                    let out = Self::out_texture(&self.device, &mut self.out, &mut self.out_full_logged, ow, oh, out_format);
                    let dst = out.create_view(&Default::default());
                    let s = photo::Show {
                        src: &u.tex,
                        sharpen: u.sharpen,
                        linear: u.linear,
                        rect: r,
                        tone,
                        hud: &u.ui,
                        // The first picture takes that way whatever is on
                        // it (nothing to hold: the same picture), so its
                        // pipeline isn't made when a choice pops up.
                        bounds: bounds.as_ref().map(|(m, mc)| (m, mc)).or((!self.tonemap.bounds_ready).then_some((&self.no_floor.1, &self.no_ceiling.1))),
                        hud_map: [u.hud_step[0], u.hud_step[1], u.hud_origin[0], u.hud_origin[1]],
                        signal: pu.out,
                        dst: &dst,
                        size: [ow, oh],
                        viewport: vp,
                        format: out_format,
                    };
                    if let Some(mut hook) = native_gs::fs_hook(&mut self.scene, &self.device, &self.queue) {
                        if self.tonemap.show(&self.device, &mut enc, &mut hook, &s) {
                            shown = Some(out);
                            self.tonemap.bounds_ready = true;
                        }
                    }
                }
            }
        }
        let one_pass = shown.is_some();
        if let Some(u) = up.as_mut().filter(|_| !one_pass) {
            self.upscale_finish(&mut enc, u);
        }
        // Tone mapping (`photo`): the scene picture through a filmic curve,
        // before the HUD layer is laid over.
        let tone_view = {
            let src = match (&post_view, &up) {
                (Some(v), _) => Some(v.texture().clone()),
                (_, Some(u)) => Some(u.tex.clone()),
                _ => self.targets.get(&main_key).map(|t| t.tex.clone()),
            };
            let r = if main == 0 { pu.r1 } else { pu.r2 };
            match (src, movie.is_some() || one_pass) {
                (Some(src), false) => self.tonemap_present(&mut enc, &src, r),
                _ => None,
            }
        };
        self.vr.last_vp = Some(vp);
        if tone_view.is_some() && pu.out[0] > 0.0 {
            for i in 0..2 {
                let c = circ[if en[i] { i } else { main }];
                if tkey(c.fbp, c.fbw) == main_key {
                    pu.lin[i] = 1.0;
                }
            }
        }
        if present_debug(self.frame) {
            // Read back after the present is submitted (`present`).
            let mut t: Vec<(&'static str, gpu::Texture)> = Vec::new();
            if let Some(v) = &post_view { t.push(("post", v.texture().clone())); }
            if let Some(v) = &tone_view { t.push(("tone", v.texture().clone())); }
            t.push(("ui", self.ui.view(main_key).texture().clone()));
            if let Some(h) = &self.hud2d {
                t.push(("floor", h.floor(self.ui.view(main_key)).texture().clone()));
                t.push(("ceiling", h.ceiling(self.ui.view(main_key)).texture().clone()));
            }
            self.dbg_present = Some((format!("present-dbg2 frame {} one pass {one_pass} pp {} movie {} crop {crop} flat {flat} vp {vp:?} r1 {:?} r2 {:?} mode {:?} lin {:?} out {:?}",
                self.frame, pp_any, movie.is_some(), pu.r1, pu.r2, pu.mode, pu.lin, pu.out), t));
        }
        let ubuf = self.device.create_buffer(&gpu::BufferDescriptor {
            label: Some("present uniforms"),
            size: std::mem::size_of::<PresentUniforms>() as u64,
            usage: gpu::BufferUsages::UNIFORM | gpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&ubuf, 0, bytemuck::bytes_of(&pu));
        let key_of = |i: usize| {
            let c = circ[if en[i] { i } else { main }];
            tkey(c.fbp, c.fbw)
        };
        let view_of = |i: usize| -> &gpu::TextureView {
            if let Some(v) = tone_view.as_ref().filter(|_| key_of(i) == main_key) {
                return v;
            }
            match (&post_view, &up) {
                (Some(v), _) if key_of(i) == main_key => v,
                (_, Some(u)) => &u.view,
                _ => &self.targets[&key_of(i)].view,
            }
        };
        let ui_of = |i: usize| -> &gpu::TextureView {
            match &up {
                Some(u) => &u.ui,
                None => self.ui.view(key_of(i)),
            }
        };
        let floor_of = |i: usize| -> &gpu::TextureView {
            match (&up, &self.hud2d) {
                (None, Some(h)) => h.floor(self.ui.view(key_of(i))),
                (Some(upscale::PresentUp { bounds: Some((m, _)), .. }), _) => m,
                _ => &self.no_floor.1,
            }
        };
        let ceiling_of = |i: usize| -> &gpu::TextureView {
            match (&up, &self.hud2d) {
                (None, Some(h)) => h.ceiling(self.ui.view(key_of(i))),
                (Some(upscale::PresentUp { bounds: Some((_, mc)), .. }), _) => mc,
                _ => &self.no_ceiling.1,
            }
        };
        let bind = self.device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("present"),
            layout: &self.present_layout,
            entries: &[
                gpu::BindGroupEntry {
                    binding: 0,
                    resource: ubuf.as_entire_binding(),
                },
                gpu::BindGroupEntry {
                    binding: 1,
                    resource: gpu::BindingResource::TextureView(view_of(0)),
                },
                gpu::BindGroupEntry {
                    binding: 2,
                    resource: gpu::BindingResource::TextureView(view_of(1)),
                },
                gpu::BindGroupEntry {
                    binding: 3,
                    resource: gpu::BindingResource::TextureView(ui_of(0)),
                },
                gpu::BindGroupEntry {
                    binding: 4,
                    resource: gpu::BindingResource::TextureView(ui_of(1)),
                },
                gpu::BindGroupEntry {
                    binding: 5,
                    resource: gpu::BindingResource::TextureView(floor_of(0)),
                },
                gpu::BindGroupEntry {
                    binding: 6,
                    resource: gpu::BindingResource::TextureView(floor_of(1)),
                },
                gpu::BindGroupEntry {
                    binding: 7,
                    resource: gpu::BindingResource::TextureView(ceiling_of(0)),
                },
                gpu::BindGroupEntry {
                    binding: 8,
                    resource: gpu::BindingResource::TextureView(ceiling_of(1)),
                },
            ],
        });
        let out = match shown {
            Some(out) => out,
            None => Self::out_texture(&self.device, &mut self.out, &mut self.out_full_logged, ow, oh, out_format),
        };
        let native = one_pass || {
            let view = out.create_view(&Default::default());
            match native_gs::fs_hook(&mut self.scene, &self.device, &self.queue) {
                Some(mut h) => {
                    post::hand_over(&mut enc, &view, true, &bind);
                    let fp = sor_native_rhi::fs::FsPass {
                        shader: sor_native_rhi::fs::FsShader::Present,
                        entry: "fs",
                        blend: None,
                        format: out_format,
                        dst: &view,
                        size: [ow, oh],
                        viewport: Some(vp),
                        uniforms: bytemuck::bytes_of(&pu),
                        bindings: vec![
                            (1, sor_native_rhi::fs::FsBinding::Texture(view_of(0))),
                            (2, sor_native_rhi::fs::FsBinding::Texture(view_of(1))),
                            (3, sor_native_rhi::fs::FsBinding::Texture(ui_of(0))),
                            (4, sor_native_rhi::fs::FsBinding::Texture(ui_of(1))),
                            (5, sor_native_rhi::fs::FsBinding::Texture(floor_of(0))),
                            (6, sor_native_rhi::fs::FsBinding::Texture(floor_of(1))),
                            (7, sor_native_rhi::fs::FsBinding::Texture(ceiling_of(0))),
                            (8, sor_native_rhi::fs::FsBinding::Texture(ceiling_of(1))),
                        ],
                    };
                    h(&mut enc, &fp)
                }
                None => false,
            }
        };
        if !native && out_format != OUT_FORMAT {
            eprintln!("sor-render: HDR present needs the native present pass; frame left black");
        } else if !native {
            let view = out.create_view(&Default::default());
            let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                label: Some("present"),
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations {
                        load: gpu::LoadOp::Clear(gpu::Color::BLACK),
                        store: gpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.present_pipeline);
            pass.set_viewport(vp[0], vp[1], vp[2], vp[3], 0.0, 1.0);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        // VR: the HUD layer on its own, for the headset's HUD panel.
        if let Some(dst) = self.vr.hud_to.take() {
            let r = if main == 0 { pu.r1 } else { pu.r2 };
            let r = [r[0] * hud_k[0], r[1] * hud_k[1], r[2] * hud_k[0], r[3] * hud_k[1]];
            let layers = [ui_of(main), floor_of(main), ceiling_of(main)];
            vr::hud_pass(&self.device, &self.queue, &mut self.vr.pipes, &mut enc, layers, r, &dst);
            self.vr.hud_written = true;
        }
        // Frame generation: the same present with the HUD hidden into a
        // picture-sized texture, and the HUD layer on its own.
        if let Some((hudless, ui)) = &fg_targets {
            let mut pu2 = pu;
            pu2.filt[2] = 1.0;
            let (hw, hh) = (hudless.width(), hudless.height());
            let hv = hudless.create_view(&Default::default());
            let ubuf2 = self.device.create_buffer(&gpu::BufferDescriptor {
                label: Some("frame gen hudless uniforms"),
                size: std::mem::size_of::<PresentUniforms>() as u64,
                usage: gpu::BufferUsages::UNIFORM | gpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.queue.write_buffer(&ubuf2, 0, bytemuck::bytes_of(&pu2));
            let bind2 = self.device.create_bind_group(&gpu::BindGroupDescriptor {
                label: Some("frame gen hudless"),
                layout: &self.present_layout,
                entries: &[
                    gpu::BindGroupEntry {
                        binding: 0,
                        resource: ubuf2.as_entire_binding(),
                    },
                    tex_entry(1, view_of(0)),
                    tex_entry(2, view_of(1)),
                    tex_entry(3, ui_of(0)),
                    tex_entry(4, ui_of(1)),
                    tex_entry(5, floor_of(0)),
                    tex_entry(6, floor_of(1)),
                    tex_entry(7, ceiling_of(0)),
                    tex_entry(8, ceiling_of(1)),
                ],
            });
            let vp2 = [0.0, 0.0, hw as f32, hh as f32];
            let drawn = native
                && match native_gs::fs_hook(&mut self.scene, &self.device, &self.queue) {
                    Some(mut h) => {
                        post::hand_over(&mut enc, &hv, true, &bind2);
                        let fp = sor_native_rhi::fs::FsPass {
                            shader: sor_native_rhi::fs::FsShader::Present,
                            entry: "fs",
                            blend: None,
                            format: out_format,
                            dst: &hv,
                            size: [hw, hh],
                            viewport: Some(vp2),
                            uniforms: bytemuck::bytes_of(&pu2),
                            bindings: vec![
                                (1, sor_native_rhi::fs::FsBinding::Texture(view_of(0))),
                                (2, sor_native_rhi::fs::FsBinding::Texture(view_of(1))),
                                (3, sor_native_rhi::fs::FsBinding::Texture(ui_of(0))),
                                (4, sor_native_rhi::fs::FsBinding::Texture(ui_of(1))),
                                (5, sor_native_rhi::fs::FsBinding::Texture(floor_of(0))),
                                (6, sor_native_rhi::fs::FsBinding::Texture(floor_of(1))),
                                (7, sor_native_rhi::fs::FsBinding::Texture(ceiling_of(0))),
                                (8, sor_native_rhi::fs::FsBinding::Texture(ceiling_of(1))),
                            ],
                        };
                        h(&mut enc, &fp)
                    }
                    None => false,
                };
            if !drawn && out_format == OUT_FORMAT {
                let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                    label: Some("frame gen hudless"),
                    color_attachments: &[Some(gpu::RenderPassColorAttachment {
                        view: &hv,
                        depth_slice: None,
                        resolve_target: None,
                        ops: gpu::Operations {
                            load: gpu::LoadOp::Clear(gpu::Color::BLACK),
                            store: gpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&self.present_pipeline);
                pass.set_viewport(vp2[0], vp2[1], vp2[2], vp2[3], 0.0, 1.0);
                pass.set_bind_group(0, &bind2, &[]);
                pass.draw(0..3, 0..1);
            }
            let r = if main == 0 { pu.r1 } else { pu.r2 };
            let r = [r[0] * hud_k[0], r[1] * hud_k[1], r[2] * hud_k[0], r[3] * hud_k[1]];
            vr::hud_pass(
                &self.device,
                &self.queue,
                &mut self.fg.pipes,
                &mut enc,
                [ui_of(main), floor_of(main), ceiling_of(main)],
                r,
                ui,
            );
        }
        if let Some((hudless, ui)) = fg_targets {
            self.fg_finish(&out, vp, &hudless, &ui);
        }
        self.submit_with_native(enc);
        self.ui.displayed = (0..2).filter(|&i| en[i]).map(key_of).collect();
        self.upscale_ratio_update();
        // A new read-out size (a mode change) refits the scale; it takes
        // effect from the next frame.
        if self.display_next.seen((w, h), self.display, sor_native::warm::area_changes(), sor_native::warm::area_frames()) {
            self.display = (w, h);
            self.refit();
        }
        Some(out)
    }

    /// Changes the presented size (the window was resized or moved to a
    /// screen with another resolution). The internal resolution follows,
    /// so the picture stays 1:1 with the screen.
    pub fn set_output(&mut self, output: Option<(u32, u32)>) {
        self.settings.output = output;
        self.refit();
    }

    /// Whether subtitles under a movie are moved onto its picture (see
    /// `subtitle_lift`): on a wide screen, unless cutscenes are kept 4:3.
    fn lifts_subtitles(&self) -> bool {
        self.settings.widescreen
            && !self.settings.cutscenes_43
            && self.settings.output.is_some()
            && self.settings.keep_aspect
            && !sor_fast::env::var("SOR_MOVIE_FILL").is_ok_and(|v| v == "0")
    }

    /// `d` moved up onto the picture when it is a subtitle in the bottom
    /// bar of a playing movie (the same draws `movie_overlay` would frame).
    fn movie_lift(&self, d: &Draw) -> Option<Draw> {
        let m = self.movie.as_ref().filter(|m| m.active(self.movie_now()))?;
        let st = &d.state;
        if !self.lifts_subtitles()
            || d.path == 1
            || !st.tme
            || st.frame.fbw() != m.fbw
            || ui_layer::full_screen(d)
        {
            return None;
        }
        let [x0, y0, x1, y1] = ui_layer::bbox(d);
        let w = m.fbw as f32 * 64.0;
        if !(x0 >= 0.0 && y0 >= 0.0 && x1 <= w && x1 > x0 && y1 > y0) || x1 - x0 > w * 0.9 {
            return None;
        }
        let below = y1.ceil() as u32 > m.rect[3] && y0 as u32 >= (m.rect[1] + m.rect[3]) / 2;
        let dy = subtitle_lift(m.rect[3], m.bottom);
        if !below || dy == 0.0 {
            return None;
        }
        let mut out = d.clone();
        for v in &mut out.vertices {
            v.y += dy;
        }
        Some(out)
    }

    /// Notes a small textured draw over a playing movie but below its
    /// picture (a subtitle in the bottom bar), so the framing keeps it.
    /// Prompts in the top bar (SKIP) are left out: keeping them framed the
    /// movie in a box again. Also counts 3D draws: a frame with any is not
    /// a movie (in-engine cutscenes stay as they are).
    fn movie_overlay(&mut self, d: &Draw) {
        if d.path == 1 {
            self.movie_3d += 1;
        }
        let presents = self.movie_now();
        // Another picture over the whole buffer (not a clear or a fade to
        // black: the subtitles fading out over it keep the movie's framing).
        let full = ui_layer::full_screen(d);
        let picture = full && d.state.tme && !self.samples_target(d);
        let (see_through, clears) = (d.state.abe, full && !d.state.tme && !d.state.abe);
        let Some(m) = self.movie.as_mut().filter(|m| m.active(presents)) else {
            return;
        };
        let st = &d.state;
        if st.frame.fbw() == m.fbw {
            if clears {
                m.cleared = Some(presents);
            } else if picture {
                m.picture_over(see_through, presents);
            }
        }
        if !st.tme || st.frame.fbw() != m.fbw || ui_layer::full_screen(d) {
            return;
        }
        let [x0, y0, x1, y1] = ui_layer::bbox(d);
        let w = m.fbw as f32 * 64.0;
        if !(x0 >= 0.0 && y0 >= 0.0 && x1 <= w && x1 > x0 && y1 > y0) || x1 - x0 > w * 0.9 {
            return;
        }
        let r = [x0 as u32, y0 as u32, x1.ceil() as u32, y1.ceil() as u32];
        let below = r[3] > m.rect[3] && r[1] >= (m.rect[1] + m.rect[3]) / 2;
        if below {
            let o = m.over.get_or_insert(r);
            *o = [o[0].min(r[0]), o[1].min(r[1]), o[2].max(r[2]), o[3].max(r[3])];
        }
    }

    /// While a movie plays (and with an output that keeps the picture's
    /// shape): the part of the read-out area to show, as fractions of it,
    /// and where on the output it goes. The game's movies are wide pictures
    /// with black bars baked in above and below; shown as is, inside the
    /// 4:3 frame, they sat in a small box on a wide screen. `SOR_MOVIE_FILL=0`
    /// turns this off.
    /// Now on the clock a movie's hold runs on (see `movie_clock`).
    fn movie_now(&self) -> u64 {
        static OLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *OLD.get_or_init(|| std::env::var("SOR_MOVIE_CLOCK").is_ok_and(|v| v.trim() == "presents")) {
            self.presents
        } else {
            self.movie_clock
        }
    }

    fn movie_view(&mut self, c: &sor_gs::regs::DisplayCircuit, ow: u32, oh: u32) -> Option<([f32; 4], [f32; 4])> {
        self.presents += 1;
        let acc = std::mem::take(&mut self.movie_acc);
        let has_3d = std::mem::take(&mut self.movie_3d) > 0;
        if has_3d {
            self.movie = None;
            return None;
        }
        let (cx0, cy0) = (c.dbx as u32, c.dby as u32);
        let (cw, ch) = (c.width.max(1) as u32, c.height.max(1) as u32);
        let wrote = acc
            .into_iter()
            .filter(|(k, r)| {
                (k >> 16) as u32 == c.fbw as u32
                    && r[2] - r[0] >= cw / 2
                    && r[3] - r[1] >= 32
                    && r[0] >= cx0
                    && r[1] >= cy0
                    && r[2] <= cx0 + cw
                    && r[3] <= cy0 + ch
            })
            .map(|(_, r)| r)
            .reduce(|a, r| [a[0].min(r[0]), a[1].min(r[1]), a[2].max(r[2]), a[3].max(r[3])]);
        let active = |m: &Movie, now: u64| m.active(now);
        if let Some(r) = wrote {
            let now = self.movie_now();
            self.movie = Some(match self.movie {
                Some(m) if now <= m.seen + 3 && m.fbw == c.fbw as u32 => Movie {
                    rect: [m.rect[0].min(r[0]), m.rect[1].min(r[1]), m.rect[2].max(r[2]), m.rect[3].max(r[3])],
                    seen: now,
                    bottom: cy0 + ch,
                    covered: false,
                    cleared: None,
                    ..m
                },
                _ => Movie {
                    rect: r,
                    fbw: c.fbw as u32,
                    over: None,
                    seen: now,
                    bottom: cy0 + ch,
                    covered: false,
                    cleared: None,
                },
            });
        }
        let m = self.movie.filter(|m| active(m, self.movie_now()))?;
        if self.settings.output.is_none() || !self.settings.keep_aspect || sor_fast::env::var("SOR_MOVIE_FILL").is_ok_and(|v| v == "0")
        {
            return None;
        }
        let mut r = m.rect;
        if let Some(o) = m.over {
            r = [r[0].min(o[0]), r[1].min(o[1]), r[2].max(o[2]), r[3].max(o[3])];
        }
        let r = [r[0].max(cx0), r[1].max(cy0), r[2].min(cx0 + cw), r[3].min(cy0 + ch)];
        if r[2] <= r[0] || r[3] <= r[1] {
            return None;
        }
        // The read-out area shows 4:3.
        let f = [
            (r[0] - cx0) as f32 / cw as f32,
            (r[1] - cy0) as f32 / ch as f32,
            (r[2] - r[0]) as f32 / cw as f32,
            (r[3] - r[1]) as f32 / ch as f32,
        ];
        let a = 4.0 / 3.0 * f[2] / f[3];
        let (k, vp) = movie_fit(a, ow, oh);
        Some(([f[0] + k[0] * f[2], f[1] + k[1] * f[3], k[2] * f[2], k[3] * f[3]], vp))
    }

    /// Hands over a native renderer frame (`sor-native`): its items are
    /// drawn where the front end placed their `Command::Native` marks, in
    /// place of the GS data they own. Frames arrive before their commands;
    /// the oldest are dropped once 16 are waiting.
    /// A frame that is not drawn (online play: played again after going
    /// back): only what it uploads is kept (meshes, textures), since later
    /// frames count on it being there.
    pub fn add_native_uploads(&mut self, mut f: sor_native::NativeFrame) {
        self.native_uploads(&mut f.uploads);
        self.native_stage_uploads(&mut f.stage_uploads);
        self.hold_textures(&mut f.textures);
        if !f.forget.is_empty() {
            self.forget_wait.push((f.frame, std::mem::take(&mut f.forget)));
        }
        self.flush_forget();
    }

    /// Frees the meshes frames asked to forget once every frame older than
    /// the asking one is gone (drawn, or dropped): the asking frame and
    /// later ones never draw them, older ones might.
    fn flush_forget(&mut self) {
        if self.forget_wait.is_empty() {
            return;
        }
        let oldest = self.native.first_key_value().map(|(&k, _)| k);
        let mut done: Vec<sor_native::items::MeshKey> = Vec::new();
        self.forget_wait.retain_mut(|(f, keys)| {
            if oldest.is_none_or(|o| o >= *f) {
                done.append(keys);
                false
            } else {
                true
            }
        });
        if !done.is_empty() {
            self.native_forget(&done);
        }
    }

    /// Keeps a native frame's own textures (the detailed crowd's). One
    /// already held is kept as it is: the id is the texels' hash, and the
    /// crowd sends each again every 10 s for replays.
    /// `SOR_CROWD_RESEND_SPREAD=0`: replaced each time (the old way).
    fn hold_textures(&mut self, textures: &mut Vec<std::sync::Arc<sor_native::crowd::Texture>>) {
        static KEEP: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let keep = *KEEP.get_or_init(|| std::env::var("SOR_CROWD_RESEND_SPREAD").map_or(true, |v| v.trim() != "0"));
        for t in textures.drain(..) {
            if keep && self.scene.held.contains_key(&t.id) {
                continue;
            }
            self.scene.held.insert(t.id, t);
        }
    }

    pub fn add_native(&mut self, mut f: sor_native::NativeFrame) {
        self.live_cloth_note(&f);
        let mut w = prof::AddNative::start(&f);
        self.native_uploads(&mut f.uploads);
        w.lap(0);
        self.native_stage_uploads(&mut f.stage_uploads);
        w.lap(1);
        self.hold_textures(&mut f.textures);
        w.lap(2);
        if !f.forget.is_empty() {
            self.forget_wait.push((f.frame, std::mem::take(&mut f.forget)));
        }
        self.native.insert(f.frame, std::sync::Arc::new(f));
        while self.native.len() > 16 {
            self.native.pop_first();
        }
        self.flush_forget();
        w.lap(3);
        w.done();
    }

    /// The first 3D frame after a load (or a menu, a movie) is drawn at the
    /// upscaler's render size: the scale moves before the frame instead of
    /// after its present, so its targets are not made at full size and then
    /// again at the render size the next frame. `SOR_EARLY_3D_SCALE=0`: off
    /// (that frame drawn at full size, the old way).
    fn upscale_ratio_early(&mut self, cmds: &[Command]) {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if !*ON.get_or_init(|| std::env::var("SOR_EARLY_3D_SCALE").map_or(true, |v| v.trim() != "0")) {
            return;
        }
        let want = self.render_ratio_for(true);
        if (want - self.settings.render_ratio).abs() <= 1e-3 || self.native.is_empty() {
            return;
        }
        if !cmds.iter().any(|c| matches!(self.native_mark(c), Some(ui_layer::NativeMark::Scene))) {
            return;
        }
        self.settings.render_ratio = want;
        self.taa.reset = true;
        self.taa.up.result = None;
        self.refit();
        // 3D is on screen from now: the update after the present keeps it.
        self.taa.last_3d = self.frame;
    }

    /// The frame's commands with each native 2D list's draws after its
    /// mark (see `native_ui`); `None` when the frame has none.
    /// For the copy into the buffer on screen, whether it stretches the
    /// picture down (`UiLayers::lines`); `None` for anything else (the
    /// reflections copy the picture too, into buffers of their own).
    fn copy_lines(&self, c: &Command) -> Option<Option<[f32; 2]>> {
        let (from, to) = match c {
            Command::Draw(d) => {
                let l = Self::pc_gs_copy_layout(d).filter(|l| self.ui.displayed.contains(&l.shown))?;
                (l.size[1] as f32, l.size[1] as f32 / l.stretch[1])
            }
            Command::Native { ctx, .. } if self.ui.displayed.contains(&tkey(ctx.frame.fbp(), ctx.frame.fbw())) => match self.pc_item(c) {
                Some(sor_native::Item::Frame(op)) if !op.inner => match op.kind {
                    sor_native::items::FrameOpKind::Copy { stretch, .. } if op.rect[0] == 0 && op.rect[1] == 0 && op.rect[2] >= 256 && op.rect[3] >= 128 => {
                        let to = op.rect[3] as f32;
                        let k = stretch.map_or(1.0, |st| st.affine()[1][1] as f32);
                        ((to * k).round(), to)
                    }
                    _ => return None,
                },
                _ => return None,
            },
            _ => return None,
        };
        Some((to > from + 0.5).then_some([from, to.round()]))
    }

    /// What a native item means for finding the HUD (`ui_layer::split`).
    fn native_mark(&self, c: &Command) -> Option<ui_layer::NativeMark> {
        use sor_native::items::FrameOpKind;
        use ui_layer::NativeMark;
        let Command::Native { frame, anchor, ctx } = c else { return None };
        let item = &self.native.get(frame)?.entries.get(*anchor as usize)?.item;
        // Covers the buffer as `ui_layer::full_screen` asks of a draw.
        let full = |r: &[u32; 4]| {
            let w = ctx.frame.fbw().max(1) as f32 * 64.0;
            r[0] as f32 <= w * 0.05 && r[2] as f32 >= w * 0.95 && r[1] <= 8 && (r[3] - r[1].min(r[3])) as f32 >= w * 0.4
        };
        match item {
            // Inside the frame (the water's buffers): drawn like 3D.
            sor_native::Item::Frame(op) if op.inner => Some(NativeMark::Scene),
            sor_native::Item::Frame(op) if full(&op.rect) => Some(match op.kind {
                FrameOpKind::Copy { fbp, .. } => NativeMark::Copy(fbp),
                FrameOpKind::Clear { .. } => NativeMark::Boundary,
            }),
            sor_native::Item::Frame(_) | sor_native::Item::Ui(_) | sor_native::Item::Hud(_) => None,
            sor_native::Item::Post(_) | sor_native::Item::Movie(_) => Some(NativeMark::Boundary),
            _ => Some(NativeMark::Scene),
        }
    }

    /// A frame's commands as they are drawn (`None`: as they are): scenery
    /// fading out close to the camera is part of the scene (`near_fade`;
    /// those models by index), and native 2D lists are the draws they make,
    /// in place (`native_ui`). What the 2D passes note by index
    /// (`efx.idx`, `wide.hud_elems`) is for this list.
    fn drawn_list(&mut self, cmds: &[Command]) -> (Option<Vec<Command>>, near_fade::Fades) {
        let (faded, fades) = self.near_fades(cmds).unzip();
        let mut fades = fades.unwrap_or_default();
        let expanded = self.expand_native_ui(faded.as_deref().unwrap_or(cmds), &mut fades);
        (expanded.or(faded), fades)
    }

    fn expand_native_ui(&mut self, cmds: &[Command], fades: &mut near_fade::Fades) -> Option<Vec<Command>> {
        let _prof = prof::time(prof::Part::NativeUi);
        self.efx.idx.clear();
        self.wide.hud_elems.clear();
        let is_ui = |r: &Self, frame: u64, anchor: u32| {
            r.native
                .get(&frame)
                .and_then(|f| f.entries.get(anchor as usize))
                .is_some_and(|e| matches!(e.item, sor_native::Item::Ui(_) | sor_native::Item::Hud(_)))
        };
        if self.native.is_empty()
            || !cmds.iter().any(|c| matches!(c, Command::Native { frame, anchor, .. } if is_ui(self, *frame, *anchor)))
        {
            return None;
        }
        let mut out = Vec::with_capacity(cmds.len() + 64);
        let mut table_tex = std::mem::take(&mut self.ui_table_tex);
        let faded = std::mem::take(fades);
        for (i, c) in cmds.iter().enumerate() {
            if let Some(&solid) = faded.get(&i) {
                fades.insert(out.len(), solid);
            }
            out.push(c.clone());
            let Command::Native { frame, anchor, ctx } = c else { continue };
            let table = self.native.get(frame).and_then(|f| f.tex_table.clone().filter(|_| f.table_only || sor_native::textab::enabled()));
            let item = self.native.get(frame).and_then(|f| f.entries.get(*anchor as usize)).map(|e| &e.item);
            if sor_fast::env::var_os("SOR_NATIVE_HIDE").is_some() {
                continue;
            }
            // The PC HUD: drawn from the game's records, each draw tagged
            // with its HUD element for the wide placement (`wide`).
            if let Some(sor_native::Item::Hud(list)) = item {
                let (draws, elems, missing) = native_ui::assemble_hud(list, ctx, table.as_deref().map(|t| (t, &mut table_tex)));
                for (i, e) in elems.into_iter().enumerate() {
                    self.wide.hud_elems.insert(out.len() + i, e);
                }
                self.ui_native.lists += 1;
                self.ui_native.draws += draws.len() as u64;
                self.ui_native.missing += missing;
                if self.live_hud_on() {
                    let list = list.clone();
                    self.live_hud_list(&list, ctx, table.clone(), out.len(), &draws);
                }
                out.extend(draws);
                continue;
            }
            let Some(sor_native::Item::Ui(list)) = item else {
                continue;
            };
            let (draws, missing) = native_ui::assemble(list, ctx, table.as_deref().map(|t| (t, &mut table_tex)));
            if list.ot == native_scene::efx::EFFECT_OT && self.efx.on() {
                self.efx.idx.extend(out.len()..out.len() + draws.len());
                if self.replay.alpha.is_none() {
                    self.live_fx_mark(out.len(), ctx, table.clone());
                }
            }
            self.ui_native.lists += 1;
            self.ui_native.draws += draws.len() as u64;
            self.ui_native.missing += missing;
            out.extend(draws);
        }
        self.ui_table_tex = table_tex;
        Some(out)
    }

    /// Draws native item `anchor` of capture frame `frame`.
    /// A native model/level item: drawn through `scene.rhi` with the
    /// waiting ones when it can join them (`native_scene::rhi_flush`).
    /// Whether the waiting native 3D can stay open across `c`: a CPU write
    /// into GS memory while the 3D goes into the PC picture (its own
    /// targets, outside GS memory; the items' textures were uploaded when
    /// they were queued). Keeps the frame's 3D in one pass where the game
    /// uploads textures between models. `SOR_RHI_ONE_PASS=0`: off.
    fn rhi_keeps_over(&self, c: &Command) -> bool {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if !*ON.get_or_init(|| std::env::var("SOR_RHI_ONE_PASS").map_or(true, |v| v != "0")) {
            return false;
        }
        matches!(c, Command::MemWrite { .. })
            && self.scene.waiting.as_ref().is_some_and(|q| {
                (pc_frame::PC_KEY..pc_frame::PC_KEY + 3).contains(&q.key) && q.zkey == pc_frame::PC_ZKEY
            })
    }

    fn is_native_scene_item(&self, c: &Command) -> bool {
        let Command::Native { frame, anchor, .. } = c else { return false };
        let item = self.native.get(frame).and_then(|f| f.entries.get(*anchor as usize)).map(|e| &e.item);
        let joins = match item {
            Some(sor_native::Item::Models(_) | sor_native::Item::Stage(_)) => true,
            // Fx joins on a backend that draws it (D3D12).
            Some(i @ (sor_native::Item::Fx(_) | sor_native::Item::Shadows(_))) => {
                self.scene.rhi.is_some() && sor_native_rhi::supports(i)
            }
            _ => false,
        };
        joins && sor_fast::env::var_os("SOR_NATIVE_HIDE").is_none()
    }

    fn draw_native(
        &mut self,
        enc: &mut gpu::CommandEncoder,
        b: &mut Batch,
        frame: u64,
        anchor: u32,
        ctx: &sor_gs::draw::NativeCtx,
        mem: &LocalMemory,
    ) {
        let _prof = prof::time(prof::Part::DrawNative);
        let _steps = prof::Steps;
        prof::step("free old frames");
        // Frames two older than this one are done. One older is kept: the
        // game's frame clear and display copy (claimed by capture frame N)
        // come in the stream before frame N-1's scene items.
        let mut popped = false;
        while self.native.first_key_value().is_some_and(|(&k, _)| k + 1 < frame) {
            self.native.pop_first();
            popped = true;
        }
        if popped {
            prof::step("forget meshes");
            self.flush_forget();
        }
        let Some(held) = self.native.get(&frame).cloned() else { return };
        let Some(entry) = held.entries.get(anchor as usize) else { return };
        // The textures as the game had them loaded when this frame was
        // captured (`sor_native::textab`).
        self.scene.tex_table = held.tex_table.clone().filter(|_| held.table_only || sor_native::textab::enabled());
        self.atmos.depth_fx.area = held.area_fx;
        // A game frame's item is drawn as it is; an in-between picture and a
        // VR eye (`vr`: the eye's camera on top) move a copy of it.
        let moved = if self.replay.alpha.is_some() || self.vr.eye.is_some() {
            prof::step("copy item");
            let item = entry.item.clone();
            if self.replay.alpha.is_none() {
                self.note_item(&item);
            }
            prof::step("replay item");
            let item = self.replay_item(item);
            Some(self.vr_move(item, ctx))
        } else {
            prof::step("replay item");
            self.note_item(&entry.item);
            None
        };
        let item = moved.as_ref().unwrap_or(&entry.item);
        // SOR_NATIVE_HIDE=1 skips drawing native items (to check that they,
        // not the GS path, draw what they own: those areas go black).
        if sor_fast::env::var_os("SOR_NATIVE_HIDE").is_some() {
            return;
        }
        prof::step(match item {
            sor_native::Item::Movie(_) => "movie",
            sor_native::Item::Models(_) => "models: rest",
            sor_native::Item::Stage(_) => "level: rest",
            sor_native::Item::Fx(_) => "effects",
            sor_native::Item::Shadows(_) => "shadows",
            sor_native::Item::Water(_) => "water",
            sor_native::Item::Post(_) => "screen effect",
            sor_native::Item::Frame(_) => "clear or copy",
            _ => "other item",
        });
        match item {
            sor_native::Item::Movie(m) if self.draw_movie_native(enc, b, m, mem) => {}
            sor_native::Item::Movie(m) => {
                // The decoded picture, written where the game's upload went;
                // drawn smoothly like any CPU-written picture (`lowres`).
                if m.width == 0 || m.height == 0 || m.rgba.len() < (m.width * m.height * 4) as usize {
                    return;
                }
                let px: Vec<u32> = m
                    .rgba
                    .chunks_exact(4)
                    .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                    .collect();
                let rect = MemRect {
                    bp: m.target.fbp * 32,
                    bw: m.target.fbw,
                    psm: m.target.psm,
                    x: m.rect[0] as u32,
                    y: m.rect[1] as u32,
                    w: m.width,
                    h: m.height,
                };
                self.mem_write(enc, b, &rect, &px);
            }
            sor_native::Item::Models(m) => self.draw_models(enc, b, m, ctx, mem),
            sor_native::Item::Stage(m) => self.draw_stage(enc, b, m, ctx, mem),
            sor_native::Item::Fx(m) => self.draw_fx(enc, b, m, ctx, mem),
            sor_native::Item::Shadows(s) => self.draw_shadows(enc, b, s, ctx, mem),
            sor_native::Item::Water(m) => self.draw_water(enc, b, m, ctx, mem),
            sor_native::Item::Post(p) => self.draw_post(enc, b, p, ctx, mem, frame),
            sor_native::Item::Frame(f) => self.draw_frame_op(enc, b, f, ctx, mem),
            // Already in the command list as draws (`expand_native_ui`).
            sor_native::Item::Ui(_) | sor_native::Item::Hud(_) => {}
            // Later phases draw these.
            _ => {}
        }
    }

    /// Draws the HUD and menus into their own layer, laid over the scene
    /// when presenting (see `ui_layer`), so an upscaler or frame generation
    /// sees the scene alone. Also on with `SOR_UI_LAYER=1`.
    pub fn set_ui_layer(&mut self, on: bool) {
        self.ui_wanted = on;
        self.ui.on = on || self.hud2d.is_some();
        if !self.ui.on {
            self.ui.clear();
        }
    }

    /// Draws the HUD, menus and text with their own 2D renderer (`sor_ui`,
    /// true) or through the GS path like the rest of the PS2 picture
    /// (false). The native HUD lives in the UI layer, so it turns the layer
    /// on.
    pub fn set_hud_native(&mut self, on: bool) {
        if on == self.hud2d.is_some() {
            return;
        }
        self.hud2d = on.then(|| sor_ui::UiRenderer::new(&self.device, &self.queue));
        // Layers drawn by the other path start again.
        self.ui.clear();
        self.ui.on = self.ui_wanted || on;
    }

    /// Whether the HUD is drawn by its own renderer.
    pub fn hud_native(&self) -> bool {
        self.hud2d.is_some()
    }

    /// Whether the HUD is drawn into its own layer.
    pub fn ui_layer(&self) -> bool {
        self.ui_wanted
    }

    /// Switches the presented shape between 16:9 and 4:3 (see
    /// `Settings::widescreen`).
    pub fn set_widescreen(&mut self, on: bool) {
        self.settings.widescreen = on;
        self.refit();
    }

    /// Changes the widescreen picture's shape (see `Settings::aspect`).
    pub fn set_aspect(&mut self, aspect: f32) {
        self.settings.aspect = aspect;
        self.refit();
    }

    /// Turns the wide-screen 2D shape fix on or off and sets how wide the
    /// HUD spreads (see `Settings::fix_2d`, `Settings::hud_aspect`).
    pub fn set_hud(&mut self, fix_2d: bool, hud_aspect: f32) {
        self.settings.fix_2d = fix_2d;
        self.settings.hud_aspect = hud_aspect;
    }

    /// Sets every wide-screen option at once from `s` (the shape, the 2D,
    /// the field of view and the cutscene framing); the rest of the
    /// settings stay.
    pub fn set_shape(&mut self, s: &Settings) {
        self.settings.widescreen = s.widescreen;
        self.settings.aspect = s.aspect;
        self.settings.fix_2d = s.fix_2d;
        self.settings.hud_aspect = s.hud_aspect;
        self.settings.fov = s.fov;
        self.fov_set = s.fov;
        self.settings.cutscenes_43 = s.cutscenes_43;
        self.settings.cutscenes_fill = s.cutscenes_fill;
        self.settings.fill_menus = s.fill_menus;
        self.settings.wide_art = s.wide_art;
        self.settings.haze = s.haze;
        self.refit();
    }

    /// Switches between crisp and the PS2's bitmap text (see
    /// `Settings::crisp_text`).
    /// Parallax occlusion mapping on native level geometry: 0 off .. 3 high
    /// (`Settings::parallax`). `SOR_PARALLAX=off|low|medium|high` overrides.
    pub fn set_parallax(&mut self, level: u8) {
        let env = sor_fast::env::var("SOR_PARALLAX").ok().and_then(|v| PARALLAX_LEVELS.iter().position(|&n| n.eq_ignore_ascii_case(v.trim())));
        self.settings.parallax = env.map_or(level, |i| i as u8).min(3);
    }

    /// The life-bar frame from vector art (Modern HUD style) or the game's
    /// sheet.
    pub fn set_hud_art(&mut self, on: bool) {
        self.settings.hud_art = on;
    }

    /// Sharp item pictures or the game's (`Settings::item_art`).
    pub fn set_item_art(&mut self, on: bool) {
        self.settings.item_art = on;
    }

    pub fn set_crisp_text(&mut self, on: bool) {
        self.settings.crisp_text = on;
    }

    /// Installs (or with `None` removes) the texture packs from mods: each
    /// decoded texture with a replacement is drawn with it instead.
    /// Wide versions of full-screen 4:3 pictures (`sor_mod::wideart`):
    /// with one for the picture on screen, the screen stays wide instead
    /// of showing 4:3 in the middle.
    pub fn set_wide_art(&mut self, a: Option<Box<dyn sor_gs::tex::WideArt>>) {
        self.wide_art = a;
    }

    /// Full-screen pictures in frames with no 3D: the textured draws that
    /// cover the screen first. Each is offered to `wide_art` (which also
    /// dumps it); draws whose picture has a wide version are returned with
    /// their piece.
    fn scan_wide_art(&mut self, cmds: &[Command], mem: &LocalMemory) -> HashMap<usize, Arc<sor_gs::tex::Replacement>> {
        let mut out = HashMap::new();
        self.wide.edge_lines.clear();
        let st = self.settings;
        if self.wide_art.is_none() || !st.wide_art || !st.widescreen || !st.fix_2d {
            return out;
        }
        let aspect = st.picture_aspect();
        let (w, h) = (self.display.0 as f32, self.display.1 as f32);
        if w < 64.0 || h < 64.0 {
            return out;
        }
        let targets = &self.targets;
        let is_target = |d: &Draw| {
            let tbp = d.state.tex0.tbp0();
            tbp % 32 == 0 && {
                let page = tbp / 32;
                matches!(
                    d.state.tex0.psm(),
                    psm::CT32 | psm::CT24 | psm::CT16 | psm::CT16S | psm::T8H | psm::T4HL | psm::T4HH
                ) && targets.keys().any(|k| k & 0xffff == page)
            }
        };
        let native = &self.native;
        let is_3d = |c: &Command| match c {
            Command::Draw(d) => d.path == 1,
            Command::Native { frame, anchor, .. } => native
                .get(frame)
                .and_then(|f| f.entries.get(*anchor as usize))
                .is_some_and(|e| matches!(e.item, sor_native::Item::Model(_) | sor_native::Item::Models(_) | sor_native::Item::Stage(_))),
            _ => false,
        };
        const GX: usize = 32;
        const GY: usize = 28;
        let mut start = 0;
        while start < cmds.len() {
            let end = cmds[start..].iter().position(|c| matches!(c, Command::VSync { .. })).map_or(cmds.len(), |p| start + p + 1);
            let seg = &cmds[start..end];
            let base = start;
            start = end;
            if seg.iter().any(is_3d) {
                continue;
            }
            let mut grid = [false; GX * GY];
            let mut strips: Vec<(usize, sor_gs::tex::ArtStrip)> = Vec::new();
            let mut full = false;
            for (j, c) in seg.iter().enumerate() {
                let Command::Draw(d) = c else { continue };
                let Some(t) = d.texture.as_ref() else { continue };
                if !d.state.tme || d.vertices.is_empty() || is_target(d) {
                    continue;
                }
                let (tw, th) = (t.width as f32, t.height as f32);
                let (mut r, mut uv) = ([f32::MAX, f32::MAX, f32::MIN, f32::MIN], [f32::MAX, f32::MAX, f32::MIN, f32::MIN]);
                for v in &d.vertices {
                    let (s, tt) = if d.state.fst {
                        (v.s, v.t)
                    } else {
                        let q = if v.q != 0.0 { v.q } else { 1.0 };
                        (v.s / q * tw, v.t / q * th)
                    };
                    r = [r[0].min(v.x), r[1].min(v.y), r[2].max(v.x), r[3].max(v.y)];
                    uv = [uv[0].min(s), uv[1].min(tt), uv[2].max(s), uv[3].max(tt)];
                }
                // Pictures are often drawn a few lines taller than shown.
                let inside = r[0] >= -1.0 && r[1] >= -1.0 && r[2] <= w + 1.0 && r[3] <= h * 1.1 + 1.0;
                if !inside || (r[2] - r[0]) * (r[3] - r[1]) < 0.02 * w * h || uv[2] - uv[0] < 1.0 || uv[3] - uv[1] < 1.0 {
                    continue;
                }
                // One draw covering (nearly) everything starts the picture
                // again: what was under it doesn't show. Once the screen is
                // covered, smaller draws are the 2D on top of the picture.
                let alone = r[0] <= 0.02 * w && r[2] >= 0.98 * w && r[1] <= 0.02 * h && r[3] >= 0.9 * h;
                if alone {
                    strips.clear();
                    grid = [false; GX * GY];
                } else if full {
                    continue;
                }
                strips.push((
                    base + j,
                    sor_gs::tex::ArtStrip { id: 0, tex_w: t.width, tex_h: t.height, rect: r, uv },
                ));
                for gy in 0..GY {
                    for gx in 0..GX {
                        let (cx, cy) = ((gx as f32 + 0.5) * w / GX as f32, (gy as f32 + 0.5) * h / GY as f32);
                        if cx >= r[0] && cx <= r[2] && cy >= r[1] && cy <= r[3] {
                            grid[gy * GX + gx] = true;
                        }
                    }
                }
                if grid.iter().filter(|&&g| g).count() * 100 >= GX * GY * 97 {
                    full = true;
                }
            }
            if !full {
                continue;
            }
            let texs: Vec<&sor_gs::tex::Texture> = strips
                .iter()
                .filter_map(|(i, _)| match &cmds[*i] {
                    Command::Draw(d) => d.texture.as_ref().map(|t| t.get(mem)),
                    _ => None,
                })
                .collect();
            if texs.len() != strips.len() {
                continue;
            }
            let screen = sor_gs::tex::ArtScreen {
                width: self.display.0,
                height: self.display.1,
                strips: strips
                    .iter()
                    .zip(&texs)
                    .map(|((_, s), t)| sor_gs::tex::ArtStrip { id: t.id, ..s.clone() })
                    .collect(),
            };
            let Some(art) = self.wide_art.as_mut() else { break };
            if let Some(pieces) = art.pieces(&screen, &texs, aspect) {
                for ((i, _), p) in strips.iter().zip(pieces) {
                    out.insert(*i, p);
                }
                for (j, c) in seg.iter().enumerate() {
                    if let (Command::Draw(d), false) = (c, out.contains_key(&(base + j))) {
                        if d.state.tme && !is_target(d) {
                            edge_lines(d, base + j, w, mem, &mut self.wide.edge_lines);
                        }
                    }
                }
            }
        }
        out
    }

    pub fn set_texture_replacer(&mut self, r: Option<Box<dyn sor_gs::tex::TextureReplacer>>) {
        self.texture_replacer = r;
    }

    /// Has the texture packs read these textures' replacements quietly in
    /// the background, for the areas that may come next (most wanted
    /// first; replaces the list before it).
    pub fn prefetch_ahead(&mut self, ts: Vec<sor_gs::tex::Texture>) {
        if let Some(r) = self.texture_replacer.as_mut() {
            r.prefetch_ahead(ts);
        }
    }

    /// Sets the button prompts drawn in place of the game's icons (see
    /// [`prompts`]); `None` keeps the game's own.
    pub fn set_prompts(&mut self, set: Option<prompts::PromptSet>) {
        self.font.set_title(set.as_ref().map(|s| s.title.clone()));
        self.prompt_set = set;
    }

    /// Switches one of the game's full-screen effects on or off (see
    /// [`effects`]).
    pub fn set_effect(&mut self, e: effects::Effect, on: bool) {
        self.settings.effects.set(e, on);
    }

    /// Sets how one effect is drawn: off, the modern version or the game's
    /// own pass (see [`effects::Mode`]).
    pub fn set_effect_mode(&mut self, e: effects::Effect, mode: effects::Mode) {
        self.settings.effects.set(e, mode == effects::Mode::Original);
        self.settings.modern_effects.set(e, mode == effects::Mode::Modern);
    }

    /// The colour grade of the last finished frame: for each input value,
    /// the red, green and blue the game's grading turns it into. None when
    /// that frame had no grading. For the modern grade in the native post
    /// chain.
    pub fn grade_lut(&self) -> Option<&effects::GradeLut> {
        self.grade_lut.as_ref()
    }

    /// Sets how strong one effect is: 1 the game's own, 0 none, up to 2.
    /// Applies to the game's pass (`Original`); the native post chain reads
    /// the same value for `Modern`.
    pub fn set_effect_strength(&mut self, e: effects::Effect, strength: f32) {
        self.settings.effect_strength[e as usize] = strength.clamp(0.0, 2.0);
    }

    /// How one effect is drawn now.
    pub fn effect_mode(&self, e: effects::Effect) -> effects::Mode {
        if self.settings.effects.on(e) {
            effects::Mode::Original
        } else if self.settings.modern_effects.on(e) {
            effects::Mode::Modern
        } else {
            effects::Mode::Off
        }
    }

    /// Switches the smooth glow on or off (see `Settings::smooth_glow`).
    pub fn set_smooth_glow(&mut self, on: bool) {
        self.settings.smooth_glow = on;
    }

    /// Reads an RGBA8 texture back to the CPU (for screenshots and tests).
    /// An `Rgba16Float` picture (the HDR signal, see `photo`) is clamped to
    /// 0..1 and scaled to 8 bits.
    /// The texture's bytes, rows padded to 256 (debug readback).
    pub(crate) fn read_raw(&self, tex: &gpu::Texture) -> Vec<u8> {
        let (w, h) = (tex.width(), tex.height());
        let bpp = if matches!(tex.format(), gpu::TextureFormat::Rgba16Float | gpu::TextureFormat::Rgba16Unorm) { 8 } else { 4 };
        let row = (w * bpp).div_ceil(256) * 256;
        let buf = self.device.create_buffer(&gpu::BufferDescriptor { label: Some("readback raw"), size: (row * h) as u64, usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            tex.as_image_copy(),
            gpu::TexelCopyBufferInfo { buffer: &buf, layout: gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
            gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([enc.finish()]);
        buf.slice(..).map_async(gpu::MapMode::Read, |_| {});
        let _ = self.device.poll(gpu::PollType::wait_indefinitely());
        buf.get_mapped_range(..).map(|d| d.to_vec()).unwrap_or_else(|_| vec![0; (row * h) as usize])
    }

    pub fn read_rgba(&self, tex: &gpu::Texture) -> (u32, u32, Vec<u8>) {
        self.finish_read(self.start_read(tex), 1)
    }

    /// Copies a picture to memory the CPU can read, without waiting for
    /// it: [`Renderer::finish_read`] a few frames later costs no wait.
    pub fn start_read(&self, tex: &gpu::Texture) -> Readback {
        let (w, h) = (tex.width(), tex.height());
        let half = tex.format() == gpu::TextureFormat::Rgba16Float;
        // 16-bit unorm (the HUD layer's floor and ceiling): 8 bytes a texel
        // too; a 4-byte row here overran the buffer (GPU fault).
        let unorm16 = tex.format() == gpu::TextureFormat::Rgba16Unorm;
        let bpp = if half || unorm16 { 8 } else { 4 };
        let row = (w * bpp).div_ceil(256) * 256;
        let buf = self.device.create_buffer(&gpu::BufferDescriptor {
            label: Some("readback"),
            size: (row * h) as u64,
            usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            tex.as_image_copy(),
            gpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: gpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(h),
                },
            },
            gpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        let sent = self.queue.submit([enc.finish()]);
        Readback { buf, sent, w, h, row, half, unorm16 }
    }

    /// A [`Renderer::start_read`] picture as RGBA8, every `step`-th pixel
    /// of every `step`-th line (1: all of it).
    pub fn finish_read(&self, b: Readback, step: u32) -> (u32, u32, Vec<u8>) {
        let Readback { buf, sent, w, h, row, half, unorm16 } = b;
        let step = step.max(1) as usize;
        let bpp = if half || unorm16 { 8 } else { 4 };
        let (ow, oh) = ((w as usize).div_ceil(step), (h as usize).div_ceil(step));
        buf.slice(..).map_async(gpu::MapMode::Read, |_| {});
        let _ = self.device.poll(gpu::PollType::Wait { submission_index: Some(sent), timeout: None });
        let Ok(data) = buf.get_mapped_range(..) else {
            return (ow as u32, oh as u32, Vec::new());
        };
        let mut out = Vec::with_capacity(ow * oh * 4);
        let mut thin = Vec::new();
        for y in (0..h as usize).step_by(step) {
            let mut line = &data[y * row as usize..y * row as usize + w as usize * bpp];
            if step > 1 {
                thin.clear();
                for px in line.chunks_exact(bpp).step_by(step) {
                    thin.extend_from_slice(px);
                }
                line = &thin;
            }
            if half {
                out.extend(line.chunks_exact(2).map(|c| {
                    let v = f16_to_f32(u16::from_le_bytes([c[0], c[1]]));
                    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
                }));
            } else if unorm16 {
                out.extend(line.chunks_exact(2).map(|c| c[1]));
            } else {
                out.extend_from_slice(line);
            }
        }
        drop(data);
        buf.unmap();
        (ow as u32, oh as u32, out)
    }

    /// Reads every render target back as RGBA8 (alpha as the GS stores it,
    /// 0x80 = 1.0), keyed by `(fbp, fbw)`. For debugging.
    pub fn read_targets(&self) -> Vec<TargetImage> {
        let mut keys: Vec<u32> = self.targets.keys().copied().collect();
        keys.sort_unstable();
        let mut out = Vec::new();
        for k in keys {
            let t = &self.targets[&k];
            let (w, h) = (t.tex.width(), t.tex.height());
            let row = (w * 8).div_ceil(256) * 256;
            let buf = self.device.create_buffer(&gpu::BufferDescriptor {
                label: Some("target readback"),
                size: (row * h) as u64,
                usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut enc = self.device.create_command_encoder(&Default::default());
            enc.copy_texture_to_buffer(
                t.tex.as_image_copy(),
                gpu::TexelCopyBufferInfo {
                    buffer: &buf,
                    layout: gpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row),
                        rows_per_image: Some(h),
                    },
                },
                gpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            self.queue.submit([enc.finish()]);
            buf.slice(..).map_async(gpu::MapMode::Read, |_| {});
            let _ = self.device.poll(gpu::PollType::wait_indefinitely());
            let Ok(data) = buf.get_mapped_range(..) else {
                continue;
            };
            let mut px = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h as usize {
                for x in 0..w as usize {
                    let o = y * row as usize + x * 8;
                    for c in 0..4 {
                        let v =
                            f16_to_f32(u16::from_le_bytes([data[o + c * 2], data[o + c * 2 + 1]]));
                        let m = if c == 3 { 128.0 } else { 255.0 };
                        px.push((v * m).round().clamp(0.0, 255.0) as u8);
                    }
                }
            }
            drop(data);
            buf.unmap();
            out.push(((k & 0xffff, k >> 16), w, h, px));
        }
        out
    }

    /// Number of live render targets (for statistics).
    pub fn target_count(&self) -> usize {
        self.targets.len()
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        // The Vulkan context wraps this renderer's device without owning
        // it: let it go (and free what it made) while the device lives.
        // The native scene renderer first: it frees on that context.
        self.scene.rhi.set(None);
        self.scene.queued.clear();
        if let Some(vk) = self.vk.take() {
            let _ = vk.wait_idle();
        }
        #[cfg(windows)]
        if let Some(dx) = self.dx12.take() {
            let _ = dx.wait_idle();
        }
    }
}

pub(crate) fn f16_to_f32_pub(h: u16) -> f32 {
    f16_to_f32(h)
}

fn f16_to_f32(h: u16) -> f32 {
    let s = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let e = ((h >> 10) & 0x1f) as i32;
    let m = (h & 0x3ff) as f32;
    match e {
        0 => s * m * 2f32.powi(-24),
        31 => s * f32::INFINITY,
        _ => s * (1.0 + m / 1024.0) * 2f32.powi(e - 15),
    }
}

/// Targets are keyed by base page and width: the same base drawn with a
/// different width is a different memory layout.
fn tkey(fbp: u32, fbw: u32) -> u32 {
    fbp | (fbw.max(1) << 16)
}

fn depth_scale(st: &DrawState) -> f32 {
    match st.zbuf.psm() {
        psm::Z32 => 1.0 / 4_294_967_296.0,
        psm::Z24 => 1.0 / 16_777_216.0,
        _ => 1.0 / 65_536.0,
    }
}

/// A movie being played (frames the CPU writes into a frame buffer).
#[derive(Clone, Copy, Debug)]
struct Movie {
    /// The picture's area in GS pixels: x0, y0, x1, y1.
    rect: [u32; 4],
    /// Its buffer's width in 64-pixel units.
    fbw: u32,
    /// Subtitles and other small textured draws over it outside its area,
    /// kept until the movie ends so the framing doesn't jump.
    over: Option<[u32; 4]>,
    /// The game frame (`movie_clock`) it was last written in.
    seen: u64,
    /// Bottom of the read-out area, in GS pixels (where the bottom bar,
    /// and the subtitles in it, end).
    bottom: u32,
    /// Another opaque picture was drawn over the whole buffer since the
    /// last movie frame. Until then a stopped movie keeps its framing, so
    /// the fade out of its last frame (and of its subtitles) does not drop
    /// to 4:3.
    covered: bool,
    /// The game frame the whole buffer was last cleared in since then.
    cleared: Option<u64>,
}

/// Game frames a stopped movie keeps its framing while its last frame is
/// still on screen (see `Movie::covered`).
const MOVIE_HOLD: u64 = 240;

impl Movie {
    fn active(&self, now: u64) -> bool {
        now <= self.seen + 3 || (!self.covered && now <= self.seen + MOVIE_HOLD)
    }

    /// Another picture drawn over the whole buffer. One that is still fading
    /// in is see-through: it covers the movie only when the buffer was
    /// cleared before it in the same frame, so nothing of the movie is left
    /// under it. (The story page after a movie, "The Ides Of March", faded
    /// in with the movie's zoom and jumped to its own size once opaque.)
    fn picture_over(&mut self, see_through: bool, now: u64) {
        if !see_through || self.cleared == Some(now) {
            self.covered = true;
        }
    }

    /// A native clear of `rect` in a buffer `fbw` wide, keeping the pixel
    /// bits in `mask`.
    fn native_clear(&mut self, rect: [u32; 4], fbw: u32, mask: u32, now: u64) {
        let w = fbw.max(1) * 64;
        let whole = rect[0] <= w / 20 && rect[2] * 20 >= w * 19 && rect[1] <= 8 && rect[3].saturating_sub(rect[1]) * 5 >= w * 2;
        if whole && fbw == self.fbw && mask & 0xff_ffff == 0 {
            self.cleared = Some(now);
        }
    }
}

/// How far up subtitles in a movie's bottom bar move so they sit on the
/// bottom of the picture (`bottom`: the bar's end, `picture`: the picture's
/// last line): the movie can then fill a wide screen instead of shrinking
/// to keep the bar in view. 0 when there is no bar below the picture.
fn subtitle_lift(picture: u32, bottom: u32) -> f32 {
    if bottom < picture + 8 {
        return 0.0;
    }
    picture as f32 - 6.0 - bottom as f32
}

/// Movies fill the screen: the picture without the black bars baked in
/// around it, its sides cropped by up to this much to fill a screen
/// narrower than it.
const MOVIE_MAX_CROP: f32 = 0.15;

/// Where the source `s` (display aspect `a`) sits on an `ow` x `oh` output:
/// returns the part of it shown (x, y, w, h as fractions) and where it goes.
fn movie_fit(a: f32, ow: u32, oh: u32) -> ([f32; 4], [f32; 4]) {
    let o = ow as f32 / oh.max(1) as f32;
    if a > o {
        // Wider than the screen: crop the sides, then letterbox the rest.
        let keep = (o / a).max(1.0 - MOVIE_MAX_CROP);
        let shown = a * keep;
        ([(1.0 - keep) / 2.0, 0.0, keep, 1.0], Settings::rect_at(ow as f32, oh as f32, shown))
    } else {
        // Narrower: never crop top or bottom (subtitles live there).
        ([0.0, 0.0, 1.0, 1.0], Settings::rect_at(ow as f32, oh as f32, a))
    }
}

/// Draws waiting to be encoded, with their uniform and vertex data.
#[derive(Default)]
struct Batch {
    draws: Vec<Recorded>,
    uniforms: Vec<u8>,
    vertices: Vec<GpuVertex>,
}

impl Batch {
    fn push(&mut self, mut r: Recorded, u: Uniforms, verts: &[GpuVertex]) {
        r.uniform_offset = self.uniforms.len() as u32;
        self.uniforms.extend_from_slice(bytemuck::bytes_of(&u));
        self.uniforms.resize(
            self.uniforms
                .len()
                .next_multiple_of(UNIFORM_STRIDE as usize),
            0,
        );
        r.first = self.vertices.len() as u32;
        r.count = verts.len() as u32;
        self.vertices.extend_from_slice(verts);
        self.draws.push(r);
    }
}

#[allow(dead_code)]
fn _assert_texture_type(_: &GsTexture) {}

/// One mip level down: 2x2 box filter on RGBA8 texels (edges repeat).
fn downsample(w: u32, h: u32, src: &[u32]) -> (u32, u32, Vec<u32>) {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    // Two channels at a time: a sum of four fits its 16 bits.
    const LANES: u32 = 0x00ff_00ff;
    let mean = |a: u32, b: u32, c: u32, d: u32| {
        let even = (a & LANES) + (b & LANES) + (c & LANES) + (d & LANES) + 0x0002_0002;
        let odd = (a >> 8 & LANES) + (b >> 8 & LANES) + (c >> 8 & LANES) + (d >> 8 & LANES) + 0x0002_0002;
        (even >> 2 & LANES) | (odd >> 2 & LANES) << 8
    };
    let row = |y: u32| {
        let at = (y.min(h - 1) * w) as usize;
        &src[at..at + w as usize]
    };
    let mut out = Vec::with_capacity((nw * nh) as usize);
    for y in 0..nh {
        let (top, bottom) = (row(y * 2), row(y * 2 + 1));
        if w == 1 {
            out.push(mean(top[0], top[0], bottom[0], bottom[0]));
        } else {
            out.extend(top.chunks_exact(2).zip(bottom.chunks_exact(2)).map(|(t, b)| mean(t[0], t[1], b[0], b[1])));
        }
    }
    (nw, nh, out)
}

/// A draw that rewrites the whole buffer at `fbp` in the other bit width:
/// as PSMCT32 from its PSMCT16 contents (`to16` false) or as PSMCT16 from
/// its PSMCT32 contents. Both directions keep every bit.
/// A colourless full-buffer sprite for a clamp pass: white for the upper
/// bound (min), black for the lower (max).
/// Clamps the rectangle `r` (x0, y0, x1, y1, exclusive) of a buffer.
fn clamp_draw(fbp: u32, fbw: u32, is16: bool, r: [u32; 4], upper: bool) -> Draw {
    use sor_gs::regs::{Frame, Scissor, Zbuf};
    let [x0, y0, x1, y1] = r;
    let fpsm = if is16 { psm::CT16 } else { psm::CT32 };
    let state = DrawState {
        frame: Frame(u64::from(fbp) | (u64::from(fbw.max(1)) << 16) | (u64::from(fpsm) << 24)),
        zbuf: Zbuf(1 << 32),
        abe: true,
        tme: false,
        scissor: Scissor(
            u64::from(x0) | u64::from(x1 - 1) << 16 | u64::from(y0) << 32 | u64::from(y1 - 1) << 48,
        ),
        ..Default::default()
    };
    let c = if upper { 255 } else { 0 };
    let v = |x: u32, y: u32| sor_gs::Vertex {
        x: x as f32,
        y: y as f32,
        z: 0,
        rgba: [c, c, c, c],
        s: 0.0,
        t: 0.0,
        q: 1.0,
        fog: 255,
    };
    Draw {
        state,
        vertices: vec![
            v(x0, y0),
            v(x1, y0),
            v(x0, y1),
            v(x1, y0),
            v(x1, y1),
            v(x0, y1),
        ],
        kind: DrawKind::Sprites,
        texture: None,
        palette: None,
        path: 0,
    }
}

fn convert_draw(fbp: u32, fbw: u32, to16: bool, height: u32) -> Draw {
    use sor_gs::regs::{Clamp, Frame, Scissor, Test, Tex1, Texa, Zbuf};
    let w = fbw.max(1) * 64;
    // 32-bit rows converted; the 16-bit view of the same memory has twice
    // as many.
    let rows32 = (height / 2).clamp(1, 512);
    let rows = if to16 { rows32 * 2 } else { rows32 };
    let (dst_psm, src_psm) = if to16 {
        (psm::CT16, psm::CT16)
    } else {
        (psm::CT32, psm::CT32)
    };
    let log2 = |v: u32| 32 - (v.max(1) - 1).leading_zeros();
    let tex0 = u64::from(fbp * 32)
        | (u64::from(fbw.max(1)) << 14)
        | (u64::from(src_psm) << 20)
        | (u64::from(log2(w).min(10)) << 26)
        | (u64::from(log2(rows).min(10)) << 30)
        | (1 << 34)
        | (1 << 35);
    let state = DrawState {
        frame: Frame(u64::from(fbp) | (u64::from(fbw.max(1)) << 16) | (u64::from(dst_psm) << 24)),
        zbuf: Zbuf(1 << 32),
        test: Test(0),
        alpha: Alpha(0),
        abe: false,
        tme: true,
        fst: true,
        fge: false,
        tex0: Tex0(tex0),
        tex1: Tex1(0),
        clamp: Clamp(1 | (1 << 2)),
        texa: Texa(0x80 << 32),
        scissor: Scissor(u64::from(w - 1) << 16 | u64::from(rows - 1) << 48),
        ..Default::default()
    };
    let v = |x: u32, y: u32| sor_gs::Vertex {
        x: x as f32,
        y: y as f32,
        z: 0,
        rgba: [128, 128, 128, 128],
        s: x as f32,
        t: y as f32,
        q: 1.0,
        fog: 255,
    };
    Draw {
        state,
        vertices: vec![
            v(0, 0),
            v(w, 0),
            v(0, rows),
            v(w, 0),
            v(w, rows),
            v(0, rows),
        ],
        kind: DrawKind::Sprites,
        texture: None,
        palette: None,
        path: 0,
    }
}

/// Copies a presented picture onto a window's surface texture, whatever its
/// format (the display texture is RGBA8; swap chains are often BGRA/sRGB).
pub struct Blit {
    layout: gpu::BindGroupLayout,
    pipeline: gpu::RenderPipeline,
    format: gpu::TextureFormat,
}

impl Blit {
    pub fn new(device: &gpu::Device, format: gpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("blit"),
            source: gpu::ShaderSource::Wgsl(BLIT_WGSL.into()),
        });
        let layout = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("blit"),
            entries: &[gpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: gpu::ShaderStages::FRAGMENT,
                ty: gpu::BindingType::Texture {
                    sample_type: gpu::TextureSampleType::Float { filterable: false },
                    view_dimension: gpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pl = device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
            label: Some("blit"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some("blit"),
            layout: Some(&pl),
            vertex: gpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(gpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(gpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: gpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Blit {
            layout,
            pipeline,
            format,
        }
    }

    pub fn format(&self) -> gpu::TextureFormat {
        self.format
    }

    /// Draws `src` (same size as `dst`) into `dst`.
    pub fn draw(
        &self,
        device: &gpu::Device,
        enc: &mut gpu::CommandEncoder,
        src: &gpu::Texture,
        dst: &gpu::TextureView,
    ) {
        let view = src.create_view(&Default::default());
        let bind = device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("blit"),
            layout: &self.layout,
            entries: &[gpu::BindGroupEntry {
                binding: 0,
                resource: gpu::BindingResource::TextureView(&view),
            }],
        });
        let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("blit"),
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view: dst,
                depth_slice: None,
                resolve_target: None,
                ops: gpu::Operations {
                    load: gpu::LoadOp::Clear(gpu::Color::BLACK),
                    store: gpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

const BLIT_WGSL: &str = r#"
@group(0) @binding(0) var src: texture_2d<f32>;
@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}
@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let d = vec2<i32>(textureDimensions(src)) - 1;
    return textureLoad(src, clamp(vec2<i32>(p.xy), vec2<i32>(0), d), 0);
}
"#;

#[cfg(test)]
mod downsample_tests {
    /// Channel by channel, every texel looked up.
    fn plain(w: u32, h: u32, src: &[u32]) -> Vec<u32> {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut out = Vec::new();
        for (x, y) in (0..nh).flat_map(|y| (0..nw).map(move |x| (x, y))) {
            let at = |dx: u32, dy: u32| src[((y * 2 + dy).min(h - 1) * w + (x * 2 + dx).min(w - 1)) as usize];
            let four = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
            out.push((0..4).fold(0, |v, c| {
                let sum: u32 = four.iter().map(|p| p >> (c * 8) & 0xff).sum();
                v | (sum + 2) / 4 << (c * 8)
            }));
        }
        out
    }

    #[test]
    fn a_mip_level_is_the_rounded_mean_of_each_channel() {
        let mut seed = 1u32;
        for (w, h) in [(1, 1), (2, 1), (1, 2), (1, 7), (7, 1), (2, 2), (5, 3), (6, 4), (33, 17), (64, 64)] {
            let src: Vec<u32> = (0..w * h)
                .map(|i| {
                    seed = seed.wrapping_mul(0x9e37_79b1).wrapping_add(0x7f4a_7c15);
                    [seed, seed ^ seed >> 15, u32::MAX, 0][(i % 7).min(3) as usize]
                })
                .collect();
            let (nw, nh, got) = super::downsample(w, h, &src);
            assert_eq!((nw, nh), ((w / 2).max(1), (h / 2).max(1)));
            assert_eq!(got, plain(w, h, &src), "{w}x{h}");
        }
    }

    /// `cargo test --release -p sor-render mip_speed -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn mip_speed() {
        let src = vec![0x1234_5678u32; 2048 * 2048];
        let ms = |f: &dyn Fn() -> Vec<u32>| {
            let t = std::time::Instant::now();
            std::hint::black_box(f());
            t.elapsed().as_secs_f64() * 1000.0
        };
        ms(&|| super::downsample(2048, 2048, &src).2);
        println!("write 4 MB {:.1} ms", ms(&|| vec![1u32; 1 << 20]));
        println!("plain {:.1} ms, downsample {:.1} ms", ms(&|| plain(2048, 2048, &src)), ms(&|| super::downsample(2048, 2048, &src).2));
    }
}

#[cfg(test)]
mod display_tests {
    use super::{movie_fit, Settings};

    #[test]
    fn movies_fill_the_screen() {
        // The game's movie: 512x160 of a 512x224 read-out (bars baked in).
        let a = 4.0 / 3.0 * 224.0 / 160.0;
        // 16:9: the sides lose under 5% and the picture fills the screen.
        let (k, vp) = movie_fit(a, 3840, 2160);
        assert_eq!(vp, [0.0, 0.0, 3840.0, 2160.0]);
        assert!((k[2] - (16.0 / 9.0) / a).abs() < 1e-4 && (k[0] - (1.0 - k[2]) / 2.0).abs() < 1e-6);
        assert_eq!(k[3], 1.0);
        // 32:9: whole, with bars only at the sides.
        let (k, vp) = movie_fit(a, 5120, 1440);
        assert_eq!(k, [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(vp, Settings::rect_at(5120.0, 1440.0, a));
        // 4:3: at most 15% cropped, the rest letterboxed.
        let (k, vp) = movie_fit(a, 1600, 1200);
        assert!((k[2] - 0.85).abs() < 1e-6);
        assert!(vp[1] > 0.0 && vp[2] == 1600.0);
    }

    #[test]
    fn display_settings() {
        let s = Settings::for_display(1920, 1080);
        // 4:3 picture 1440x1080 from the 512x224 read-out: exactly 1:1.
        assert_eq!(s.scale, [1440.0 / 512.0, 1080.0 / 224.0]);
        assert_eq!(s.picture_rect(1920, 1080), [240.0, 0.0, 1440.0, 1080.0]);
        let mut w = Settings::for_display(2560, 1440);
        w.widescreen = true;
        assert_eq!(w.fit((512, 224)), [2560.0 / 512.0, 1440.0 / 224.0]);
        // Never below 1:1 with the PS2.
        assert_eq!(Settings::for_display(320, 200).scale, [1.0, 1.0]);
        let mut w = Settings::for_display(3840, 2160);
        w.widescreen = true;
        assert_eq!(w.picture_rect(3840, 2160), [0.0, 0.0, 3840.0, 2160.0]);
        // A 4:3 or taller screen gets bars top and bottom instead.
        assert_eq!(
            Settings::for_display(1280, 1024).picture_rect(1280, 1024),
            [0.0, 32.0, 1280.0, 960.0]
        );
        let mut st = Settings::for_display(1920, 1080);
        st.keep_aspect = false;
        assert_eq!(st.picture_rect(1920, 1080), [0.0, 0.0, 1920.0, 1080.0]);
    }
}

#[cfg(test)]
mod movie_tests {
    use super::*;

    #[test]
    fn subtitles_move_onto_the_picture() {
        // The First Battle cutscene: picture on lines 32..192 of 224, its
        // subtitle lines 185..221 in the bottom bar.
        let dy = subtitle_lift(192, 224);
        assert!(221.0 + dy <= 192.0 - 4.0);
        assert!(185.0 + dy >= 32.0);
        // No bar below the picture: nothing moves.
        assert_eq!(subtitle_lift(220, 224), 0.0);
    }

    #[test]
    fn a_stopped_movie_keeps_its_framing_until_covered() {
        let mut m = Movie {
            rect: [0, 32, 512, 192],
            fbw: 8,
            over: None,
            seen: 100,
            bottom: 224,
            covered: false,
            cleared: None,
        };
        assert!(m.active(103));
        assert!(m.active(150));
        assert!(!m.active(100 + MOVIE_HOLD + 1));
        m.covered = true;
        assert!(m.active(103));
        assert!(!m.active(104));
    }

    #[test]
    fn a_page_fading_in_ends_a_stopped_movies_framing() {
        let m = Movie {
            rect: [0, 32, 512, 192],
            fbw: 8,
            over: None,
            seen: 100,
            bottom: 224,
            covered: false,
            cleared: None,
        };
        // Over the movie's last frame (not cleared, or in an older frame):
        // the movie still shows through.
        let mut a = m;
        a.picture_over(true, 110);
        assert!(a.active(110));
        a.native_clear([0, 0, 512, 224], 8, 0, 110);
        a.picture_over(true, 111);
        assert!(a.active(111));
        // Over a cleared screen, or opaque.
        a.native_clear([0, 0, 512, 224], 8, 0, 112);
        a.picture_over(true, 112);
        assert!(!a.active(112));
        let mut b = m;
        b.picture_over(false, 110);
        assert!(!b.active(110));
        // Clears that leave the movie: another buffer, a part, depth only.
        for (r, fbw, mask) in [([0, 0, 512, 224], 4, 0), ([0, 0, 512, 32], 8, 0), ([0, 0, 512, 224], 8, u32::MAX)] {
            let mut c = m;
            c.native_clear(r, fbw, mask, 110);
            c.picture_over(true, 110);
            assert!(c.active(110));
        }
    }
}

/// Whether the PC picture swapped in for the displayed buffer is grown to
/// the GS buffer's size at present. Dec 19 skipping it showed black game
/// frames in the game; that black was the native post swap bug (E:
/// 6194199), so since Dec 20 it is skipped with screen-high pictures.
/// Finds thin textured lines in `d` that visibly run off the left or right
/// side of a screen `w` wide (the blood line under "Game Over"): sprites
/// that touch the side with texels showing there. See
/// `wide::WideState::edge_lines`.
fn edge_lines(d: &Draw, i: usize, w: f32, mem: &LocalMemory, out: &mut HashMap<(usize, usize), [bool; 2]>) {
    let Some(t) = d.texture.as_ref() else { return };
    let (tw, th) = (t.width as f32, t.height as f32);
    let sc = d.state.scissor;
    let thin = 0.06 * (sc.y1() as f32 + 1.0 - sc.y0() as f32);
    for (p, v) in d.vertices.chunks(wide::prim_len(d)).enumerate() {
        let (mut r, mut uv) = ([f32::MAX, f32::MAX, f32::MIN, f32::MIN], [f32::MAX, f32::MAX, f32::MIN, f32::MIN]);
        for v in v {
            let (s, tt) = if d.state.fst {
                (v.s, v.t)
            } else {
                let q = if v.q != 0.0 { v.q } else { 1.0 };
                (v.s / q * tw, v.t / q * th)
            };
            r = [r[0].min(v.x), r[1].min(v.y), r[2].max(v.x), r[3].max(v.y)];
            uv = [uv[0].min(s), uv[1].min(tt), uv[2].max(s), uv[3].max(tt)];
        }
        let sides = [r[0].abs() <= 1.0, (r[2] - w).abs() <= 1.0];
        if r[3] - r[1] > thin || r[2] - r[0] < 8.0 || sides == [false, false] {
            continue;
        }
        let tex = t.get(mem);
        let shows = |u: f32| {
            let x = (u.max(0.0) as u32).min(tex.width.saturating_sub(1));
            let (y0, y1) = (uv[1].max(0.0) as u32, (uv[3].ceil() as u32).min(tex.height));
            (y0..y1).any(|y| tex.texels.get((y * tex.width + x) as usize).is_some_and(|c| c >> 24 > 8))
        };
        let e = [sides[0] && shows(uv[0] + 1.0), sides[1] && shows(uv[2] - 2.0)];
        if e != [false, false] {
            out.insert((i, p), e);
        }
    }
}

/// SOR_PRESENT_DEBUG=1 (tests): for 8 presents every 300 renderer
/// frames, logs what the present showed and reads back how much of the
/// source, the PC pictures and the output is not black (slow).
/// Whether rectangle `r` of a picture of size `size` lands on viewport `vp`
/// texel for texel, all of it inside the picture.
fn shows_texels(r: [f32; 4], vp: [f32; 4], size: [u32; 2]) -> bool {
    (0..2).all(|i| {
        let shift = r[i] - vp[i];
        (r[i + 2] - vp[i + 2]).abs() < 0.01
            && (shift - shift.round()).abs() < 0.001
            && r[i] > -0.01
            && r[i] + r[i + 2] < size[i] as f32 + 0.01
    })
}

fn present_debug(frame: u64) -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    static ALL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    // `SOR_PRESENT_DEBUG=all`: every frame (short test runs).
    let all = *ALL.get_or_init(|| std::env::var("SOR_PRESENT_DEBUG").is_ok_and(|v| v == "all"));
    *ON.get_or_init(|| std::env::var_os("SOR_PRESENT_DEBUG").is_some()) && (all || frame % 300 < 8)
}

fn ui_clamp_old() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_UI_CLAMP_OLD").is_ok_and(|v| v.trim() == "1"))
}

fn pc_regrow_shown() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    // Regrowing a screen-high picture to the GS buffer's size at present
    // made a new texture + copy every frame; off with screen-high pictures
    // (the default). `SOR_PC_REGROW_SHOWN=1|0` forces it.
    *ON.get_or_init(|| match std::env::var("SOR_PC_REGROW_SHOWN").ok().as_deref() {
        Some("0") => false,
        Some(_) => true,
        None => pc_frame::pc_full_height(),
    })
}

/// What the renderer read from GS local memory (the PS2 memory model):
/// [new targets seeded from memory, their pixels, movie pictures refiltered
/// from memory, their pixels]. Item 8 of the PS2-way audit: all must stay 0
/// before the memory model can go.
static GSMEM_READS: [std::sync::atomic::AtomicU64; 4] = [const { std::sync::atomic::AtomicU64::new(0) }; 4];

/// The renderer's reads of GS memory so far (with the texture store's
/// decodes from memory), for stats lines and bug reports.
pub fn gsmem_text() -> String {
    let r: Vec<u64> = GSMEM_READS.iter().map(|a| a.load(std::sync::atomic::Ordering::Relaxed)).collect();
    let st = sor_gs::store::stats();
    format!(
        "GS memory reads: renderer {} targets seeded ({} px), {} movie refilters ({} px); PS2 front end (GS model) {} textures decoded from memory ({} of them render targets), {} palettes from memory",
        r[0], r[1], r[2], r[3], st.fallback, st.targets, st.clut_fallback
    )
}

/// Most pixels of uploads kept for targets made later (`orphan_writes`).
const ORPHAN_PX_MAX: usize = 4 << 20;

/// The renderer reads no GS memory: new render targets start black plus
/// the uploads made into them before they existed (the GS model never
/// draws into its memory, so that is what memory holds, except right after
/// a snapshot load), and the movie refilter takes the uploads' own pixels.
/// `SOR_TARGET_SEED=mem`: read GS memory as before.
fn seed_from_uploads() -> bool {
    static E: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *E.get_or_init(|| std::env::var("SOR_TARGET_SEED").map_or(true, |v| v != "mem"))
}

/// `SOR_PC_AA_GROW=1`: the PC picture swapped in for the resolve may be
/// grown to the GS path's height again (see `ensure_target`).
fn pc_aa_grow_old() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_PC_AA_GROW").is_ok_and(|v| v == "1"))
}

#[cfg(test)]
mod read_axis_tests {
    use super::read_axis;

    #[test]
    fn region_clamp_limits() {
        assert_eq!(read_axis(0.0, 60.0, 2, 64.0, 8, 49), Some((4, 54)));
        // The wrong way round: this ended the render thread.
        assert_eq!(read_axis(0.0, 60.0, 2, 64.0, 49, 0), None);
    }
}
