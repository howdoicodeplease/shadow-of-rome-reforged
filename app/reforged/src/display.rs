//! Display settings: fullscreen, borderless fullscreen or a window, and the
//! picture shape. Kept in `display.ini` beside `controls.ini`; written with
//! the defaults on first run, and again whenever F11 or F9 changes them.
//!
//! ```text
//! mode = borderless        # fullscreen | borderless | windowed
//! resolution = desktop     # fullscreen only: desktop or e.g. 2560x1440
//! widescreen = true        # false for the PS2's 4:3
//! aspect = auto            # auto | 16:9 | 16:10 | 21:9 | 32:9 | W:H
//! hud = edges              # edges | 16:9 | 4:3
//! ```

use std::path::{Path, PathBuf};

use sor_machine::pcboot::Language;
use sor_render::effects::{Effect, Mode as EffectMode};
use winit::dpi::PhysicalSize;
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window, WindowAttributes};

/// One of the game's screen effects that the renderer's effect switches do
/// not cover, switched where the game applies it (`sor_machine::screen_fx`).
/// The others (depth of field, depth fog, glow, anti-aliasing, film grain,
/// colour grading, afterimage with its outline and flicker passes, light
/// shafts, lens flare) are `Effect` rows, switched by the renderer.
pub struct GameFx {
    /// display.ini key.
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kinds: &'static [sor_machine::screen_fx::Kind],
}

/// A starting point for every effect switch at once, shown as the first
/// row of Display > Effects. Changing any switch afterwards makes it Custom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FxPreset {
    /// Every effect off: the sharp PC picture (the default).
    Clean,
    /// Every effect as the game drew it.
    Original,
    /// The modern full-resolution versions where they exist (edge
    /// smoothing, glow, film grain, colour grading), the game's own for the
    /// rest, no afterimage smear.
    Modern,
    /// The Full Remake's look: none of the game's PS2 full-screen filters
    /// (its glow, glare, haze, mist, blur, grain, gamma and grading were
    /// made for a blurry 480i TV and smear a sharp picture). The remake's
    /// own replacements do those jobs: TAA, tone mapping and auto
    /// exposure, lens glare, fog and light shafts, motion blur. Only the
    /// local distortion stays: heat shimmer over fires.
    Remake,
    Custom,
}

/// Effects that have a modern version in the native post chain.
pub const HAS_MODERN: [Effect; 4] = [Effect::EdgeSmoothing, Effect::Bloom, Effect::FilmGrain, Effect::ColourGrading];

impl FxPreset {
    pub const CHOICES: [FxPreset; 4] = [FxPreset::Clean, FxPreset::Original, FxPreset::Modern, FxPreset::Remake];

    pub fn name(self) -> &'static str {
        match self {
            FxPreset::Clean => "clean",
            FxPreset::Original => "original",
            FxPreset::Modern => "modern",
            FxPreset::Remake => "remake",
            FxPreset::Custom => "custom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            FxPreset::Clean => "Clean",
            FxPreset::Original => "Original",
            FxPreset::Modern => "Modern",
            FxPreset::Remake => "Remake",
            FxPreset::Custom => "Custom",
        }
    }

    /// The switches this preset sets (Custom: as Clean).
    pub fn values(self) -> ([EffectMode; Effect::ALL.len()], [bool; GAME_FX.len()]) {
        match self {
            FxPreset::Clean | FxPreset::Custom => ([EffectMode::Off; Effect::ALL.len()], [false; GAME_FX.len()]),
            FxPreset::Original => ([EffectMode::Original; Effect::ALL.len()], [true; GAME_FX.len()]),
            FxPreset::Modern => (
                Effect::ALL.map(|e| {
                    if HAS_MODERN.contains(&e) {
                        EffectMode::Modern
                    } else if e == Effect::Afterimage {
                        EffectMode::Off
                    } else {
                        EffectMode::Original
                    }
                }),
                [true; GAME_FX.len()],
            ),
            FxPreset::Remake => (
                [EffectMode::Off; Effect::ALL.len()],
                GAME_FX.map(|g| REMAKE_GAME_FX.contains(&g.key)),
            ),
        }
    }
}

/// The game's own screen effects the Remake preset keeps: a local
/// distortion with no remake replacement, not a whole-picture filter.
/// The game's water effect has no row: it is the water itself in some
/// places (the forest stream), not a filter over it.
const REMAKE_GAME_FX: [&str; 1] = ["heat_shimmer"];

pub const GAME_FX: [GameFx; 6] = {
    use sor_machine::screen_fx::Kind as K;
    [
        GameFx { key: "focus_blur", label: "Focus blur", help: "The blur around the edges that pulls your eye to one spot, in some scenes and places.", kinds: &[K::Focus] },
        GameFx { key: "heat_shimmer", label: "Heat shimmer", help: "The wavy shimmer over fires and hot air.", kinds: &[K::HeatHaze] },
        GameFx { key: "glare", label: "Glare", help: "The bright streaks and star points around lights and shiny surfaces.", kinds: &[K::StarGlare, K::BloomGlare, K::LightGlare] },
        GameFx { key: "bright_glow", label: "Bright glow", help: "The strong glow some places put around their brightest parts.", kinds: &[K::BloomGlow] },
        GameFx { key: "mist", label: "Mist", help: "The drifting mist laid over the picture in some places.", kinds: &[K::ProceduralMist] },
        GameFx { key: "gamma_curve", label: "Gamma curve", help: "The brightness curve some places apply to the picture.", kinds: &[K::GammaCorrect] },
    ]
};

/// The sizes a monitor offers for fullscreen.
pub fn fullscreen_sizes(m: &MonitorHandle) -> Vec<(u32, u32)> {
    if crate::proton::wine() {
        // winit stops the program when a mode comes without a refresh rate,
        // which Wine's can. The screen is Linux's to switch there anyway
        // (Fullscreen is borderless), so the sizes are for the picture.
        return usual_sizes((m.size().width, m.size().height));
    }
    m.video_modes().map(|v| (v.size().width, v.size().height)).collect()
}

/// The screen's own size and the usual ones that fit it in its shape.
fn usual_sizes(screen: (u32, u32)) -> Vec<(u32, u32)> {
    const HEIGHTS: [u32; 9] = [2160, 1600, 1440, 1200, 1080, 900, 800, 720, 600];
    let (w, h) = (screen.0.max(1) as u64, screen.1.max(1) as u64);
    let mut v = vec![screen];
    v.extend(HEIGHTS.iter().filter(|&&y| y < screen.1).map(|&y| (((u64::from(y) * w + h / 2) / h) as u32 & !1, y)));
    v
}

/// How frames are handed to the screen (`vsync` in `display.ini`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VSync {
    /// Shown as soon as drawn (may tear; best with a G-Sync/FreeSync
    /// screen and a frame cap a little under its refresh rate).
    #[default]
    Off,
    /// Waits for the screen's refresh: no tearing, at most its rate.
    On,
    /// No tearing and no waiting: the newest frame is shown at each
    /// refresh (Vulkan/DX12 "mailbox"; falls back to On where missing).
    Fast,
}

impl VSync {
    pub const ALL: [VSync; 3] = [VSync::Off, VSync::On, VSync::Fast];

    pub fn parse(s: &str) -> Option<VSync> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "false" | "0" | "no" => Some(VSync::Off),
            "on" | "true" | "1" | "yes" => Some(VSync::On),
            "fast" | "mailbox" => Some(VSync::Fast),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            VSync::Off => "off",
            VSync::On => "on",
            VSync::Fast => "fast",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            VSync::Off => "Off",
            VSync::On => "On",
            VSync::Fast => "Fast (no tearing, no wait)",
        }
    }
}

/// Highest frame cap the slider offers (`fps_cap`; 0 = no cap).
pub const FPS_CAP_MAX: u32 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Exclusive fullscreen: the monitor switches to `resolution`.
    Fullscreen,
    /// Fullscreen windowed: a borderless window covering the monitor at
    /// the desktop resolution.
    Borderless,
    /// An ordinary window with a title bar; resizable.
    Windowed,
}

impl Mode {
    fn parse(s: &str) -> Option<Mode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fullscreen" | "exclusive" => Some(Mode::Fullscreen),
            "borderless" | "fullscreen windowed" | "fullscreen_windowed" => Some(Mode::Borderless),
            "windowed" | "window" => Some(Mode::Windowed),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Mode::Fullscreen => "fullscreen",
            Mode::Borderless => "borderless",
            Mode::Windowed => "windowed",
        }
    }

    /// The mode F11 switches to.
    pub fn next(self) -> Mode {
        match self {
            Mode::Fullscreen => Mode::Borderless,
            Mode::Borderless => Mode::Windowed,
            Mode::Windowed => Mode::Fullscreen,
        }
    }
}

/// The wide picture's shape (with `widescreen` on).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Aspect {
    /// The window's own shape.
    Auto,
    /// Width over height, e.g. 16:9 or 21:9.
    Ratio(u32, u32),
}

/// The shapes the settings menu steps through.
pub const ASPECTS: [Aspect; 5] = [
    Aspect::Auto,
    Aspect::Ratio(16, 9),
    Aspect::Ratio(16, 10),
    Aspect::Ratio(21, 9),
    Aspect::Ratio(32, 9),
];

impl Aspect {
    fn parse(s: &str) -> Option<Aspect> {
        let s = s.trim();
        if s.eq_ignore_ascii_case("auto") {
            return Some(Aspect::Auto);
        }
        let (w, h) = s.split_once([':', 'x', 'X'])?;
        let (w, h): (u32, u32) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
        (w > 0 && h > 0).then_some(Aspect::Ratio(w, h))
    }

    pub fn name(self) -> String {
        match self {
            Aspect::Auto => "auto".into(),
            Aspect::Ratio(w, h) => format!("{w}:{h}"),
        }
    }

    /// Width over height for a window of `w` x `h`. "21:9" means the
    /// common ultrawide panels (2560x1080, 3440x1440): 64:27 and 43:18
    /// are both shown as 21:9, so it follows the window when that is close.
    pub fn ratio(self, w: u32, h: u32) -> f32 {
        let win = w.max(1) as f32 / h.max(1) as f32;
        let r = match self {
            Aspect::Auto => win,
            Aspect::Ratio(21, 9) if (2.3..2.45).contains(&win) => win,
            Aspect::Ratio(a, b) => a as f32 / b as f32,
        };
        r.clamp(4.0 / 3.0, 32.0 / 9.0)
    }
}

/// How wide the HUD spreads on a wide picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hud {
    /// At the screen's edges.
    Edges,
    /// Within a 16:9 area in the middle (for ultrawide screens).
    Wide,
    /// The PS2's 4:3 layout in the middle.
    Original,
}

impl Hud {
    pub const ALL: [Hud; 3] = [Hud::Edges, Hud::Wide, Hud::Original];

    fn parse(s: &str) -> Option<Hud> {
        match s.trim().to_ascii_lowercase().as_str() {
            "edges" => Some(Hud::Edges),
            "16:9" => Some(Hud::Wide),
            "4:3" | "original" => Some(Hud::Original),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Hud::Edges => "edges",
            Hud::Wide => "16:9",
            Hud::Original => "4:3",
        }
    }

    /// The widest shape the HUD may spread to (`sor_render::Settings::hud_aspect`).
    pub fn aspect(self) -> f32 {
        match self {
            Hud::Edges => f32::INFINITY,
            Hud::Wide => 16.0 / 9.0,
            Hud::Original => 4.0 / 3.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Display {
    pub mode: Mode,
    /// The mode display.ini holds while `--windowed` overrides it for
    /// one run: written back instead of `mode`, so the override is not
    /// saved. Cleared when the player picks a mode.
    pub saved_mode: Option<Mode>,
    /// Exclusive fullscreen size; `None` is the desktop resolution.
    pub resolution: Option<(u32, u32)>,
    pub widescreen: bool,
    /// With `widescreen`: the picture's shape.
    pub aspect: Aspect,
    /// With `widescreen`: where the HUD sits.
    pub hud: Hud,
    /// With `widescreen`: stretch the 2D (HUD, menus, movies) with the
    /// picture instead of keeping its true shape.
    pub stretch_2d: bool,
    /// Field of view of the 3D, in percent of the game's (100). Only the
    /// picture changes; the game's own camera keeps its view.
    pub fov: u32,
    /// With `widescreen`: show in-game cutscenes at the game's 4:3
    /// framing (black bars at the sides) instead of wider.
    pub cutscenes_43: bool,
    /// With `widescreen` and not `cutscenes_43`: in-game cutscenes fill the
    /// screen as the movies do, without the game's black bars above and
    /// below.
    pub cutscenes_fill: bool,
    /// With `widescreen`: screens with no 3D (title, menus, briefings,
    /// game over) fill the screen, their sides a soft mirror of their
    /// edges (true), or show 4:3 with black bars (false).
    pub fill_menus: bool,
    /// With `fill_menus`: full-screen pictures that have a 16:9 version
    /// (wide-art\ and mods' wide-art\) are drawn with it, so those screens
    /// stay wide (`pictures = 16:9`, the default).
    pub wide_pictures: bool,
    /// The title screen drawn by the PC, 16:9 with a sharp drawn logo and
    /// menu (true, `title = modern`), or the game's own (`original`).
    pub title_modern: bool,
    /// The pause menu drawn by the PC in the settings' style (true,
    /// `pause = modern`), or the game's own (`original`).
    pub pause_modern: bool,
    /// Text drawn from the high-resolution font (true) or the PS2's
    /// bitmap font (false); F8 switches in game.
    pub crisp_text: bool,
    /// Button icons drawn for the device in use (true, `button_icons =
    /// device`), or the game's own PS2 ones (`original`).
    pub button_icons: bool,
    /// The HUD's small pictures (weapons, items, the coin) sharp (true,
    /// `item_pictures = sharp`), or the game's own (`original`).
    pub item_pictures: bool,
    /// The messages name the keys or buttons of the device in use (true,
    /// `message_words = device`), or the PS2's (`original`).
    pub message_words: bool,
    /// The HUD, menus and text drawn by their own renderer (true, the
    /// default) or through the PS2 graphics path (`hud_renderer`).
    pub hud_native: bool,
    /// With `hud_native`: the gameplay HUD drawn the PC way, from the
    /// game's own HUD records, each element placed for the screen's shape
    /// (`hud_renderer = pc`, the default), or from its register list
    /// (`native`).
    pub hud_pc: bool,
    /// With the PC HUD: HUD parts drawn by the PC (`hud_style = modern`,
    /// the default: the crowd meter) or the game's pictures (`exact`).
    pub hud_modern: bool,
    /// Textures read from the PC texture store, the game's uploads kept as
    /// PC images (true, the default), or decoded from the emulated PS2
    /// graphics memory like before (`texture_source`). Pictures are the
    /// same either way.
    pub tex_store: bool,
    /// Native models, levels and effects take their textures from the
    /// texture table, loaded once from the game's own texture files as it
    /// loads them (true, the default: `texture_source = area`), instead of
    /// from the uploads the game repeats every frame. Same picture.
    pub tex_table: bool,
    /// The performance overlay in the top-left corner (`performance`);
    /// F7 cycles its levels in game.
    pub perf: crate::perf_overlay::Level,
    /// The frame-time graph (`frame_graph`).
    pub frame_graph: bool,
    /// Most frames shown a second (`fps_cap`, 0..=1000); 0 = no cap.
    pub fps_cap: u32,
    /// How frames reach the screen (`vsync`).
    pub vsync: VSync,
    /// Draw frames between the game's 60 a second, the native characters
    /// and level moved to the time shown (`inbetween_frames`).
    pub inbetween: bool,
    /// When the GPU falls behind, the game keeps running at 60 and frames
    /// the render thread can't keep up with are not drawn
    /// (`keep_game_speed`); off: the game slows down with the GPU, as on
    /// the PS2.
    pub keep_speed: bool,
    /// Even frame pacing (`even_pace`, `crate::even_pace`): the game's
    /// pictures shown on its clock, a few ms later but evenly spaced.
    pub even_pace: bool,
    /// Game step (`game_step`, `game_live.rs`): true `smooth`, every
    /// picture shows the game at its own moment with the newest input;
    /// false `60`, the game's 60 steps a second as they are.
    pub live_step: bool,
    /// When in-between frames are drawn (`frame_timing`): true `free`
    /// (every frame shown is drawn for its own moment, one after another as
    /// fast as the PC allows, about one game frame behind the game), false
    /// `fit` (the game's frame shown at once, in-betweens only where they
    /// fit before the next one, as before Dec 18 2026).
    pub free_frames: bool,
    /// How each game tick's 3D is drawn (`renderer`): true `pc` (into a
    /// screen picture of its own; frames between ticks redraw only the 3D),
    /// false `original` (the PS2 path's buffers, as before).
    pub pc_frame: bool,
    /// Ray tracing and PBR on the native 3D (`ray_tracing`): 0 off,
    /// 1 shadows, 2 medium, 3 high, 4 ultra (`sor_render::RT_LEVELS`).
    pub ray_tracing: u8,
    /// Ray tracing style (`ray_tracing_style`): false faithful (keeps the
    /// game's lighting look), true full (levels and props cast shadows, no
    /// brightness floor, stronger bounce light).
    pub rt_full: bool,
    /// Reflections (`reflections = auto|off|screen|ray-traced`): on water,
    /// wet ground and shiny armour. Auto follows the Ray tracing preset
    /// (on from High); screen-space runs on any GPU; ray-traced falls back
    /// to screen-space without ray tracing (`sor_render::RT_EFFECT_MODES`
    /// index: 0 auto, 1 off, 2 screen, 3 ray-traced).
    pub reflections: u8,
    /// Ambient occlusion (`ambient_occlusion = auto|off|screen|ray-traced`):
    /// soft contact shadows in corners and under characters; same values,
    /// auto = on from the Medium preset.
    pub ambient_occlusion: u8,
    /// Path-traced lighting (`path_tracing`): replaces the game's lighting
    /// with ReSTIR direct + bounce light. Off = the hybrid ray tracing above
    /// (or the original look with Ray tracing off).
    pub path_tracing: bool,
    /// Dynamic lights (`dynamic_lights = off|on|strong`): the game's fires,
    /// torches and moon traced with soft shadows, fires flicker (needs ray
    /// tracing; `sor_render::DYN_LIGHTS`). 0 off, 1 on, 2 strong.
    pub dyn_lights: u8,
    /// Fire flicker (`fire_flicker = on|off`): fires flicker in the traced
    /// dynamic lights and in path tracing; off keeps them steady.
    pub fire_flicker: bool,
    /// Fire embers (`fire_embers = on|off`): glowing sparks rise from
    /// campfires, torches and braziers (renderer only).
    pub fire_embers: bool,
    /// Stable lighting (`stable_lighting = on|off`): the ray-traced light
    /// holds still while the character walks instead of swinging with it.
    pub stable_lighting: bool,
    /// Lamp and fire brightness in percent (`lamp_fire_brightness = 25..200`,
    /// 100 = as tuned): how strongly candles, lamps and fires light the
    /// scene with dynamic lights (`dynlights::set_fire_brightness`).
    pub lamp_bright: u32,
    /// Light sources (`light_sources = visible|before`): real lights only
    /// where one can see where they come from
    /// (`sor_native::rt::relight::set_new_sources`).
    pub new_lights: bool,
    /// Fire area lights (`fire_area_lights = on|off`): fires light the path
    /// tracer as glowing balls with soft shadows
    /// (`sor_native::rt::game::dynlights::set_fire_area`).
    pub fire_area: bool,
    /// Dynamic light shadows (`dynamic_light_shadows = fast|full`): full
    /// traces every pixel; fast one in four and shares the result
    /// (`sor_native::rt::game::dynlights::set_dyn_shadows_full`).
    pub dyn_shadows_full: bool,
    /// DLSS Ray Reconstruction as the path tracer's denoiser
    /// (`ray_reconstruction`), when the GPU and build have it; else our own.
    pub ray_reconstruction: bool,
    /// Radiance cache for path tracing (`radiance_cache = on|off`): a
    /// world-space cache of bounce light (`sor_native::rt::pt::set_sharc`).
    pub radiance_cache: bool,
    /// Blue-noise sampling for path tracing (`blue_noise = on|off`;
    /// `sor_native::rt::pt::set_blue_noise`).
    pub blue_noise: bool,
    /// Opacity micromaps for cut-out models in ray tracing
    /// (`opacity_micromaps = on|off`; `sor_native::rt::omm`). Speed only.
    pub opacity_micromaps: bool,
    /// Path tracing: glossy reflections reuse last frame's paths
    /// (`reflection_reuse = on|off`; `sor_native::rt::pt::set_spec_reuse`).
    pub reflection_reuse: bool,
    /// Path tracing: new bounce rays for half the pixels per frame, the
    /// other half keep last frame's reused sample (`bounce_rays =
    /// half|every`; `sor_native::rt::pt::set_gi_half`). Speed.
    pub bounce_half: bool,
    /// Path tracing skin subsurface scattering: 0 off, 1 on, 2 strong
    /// (`skin_scattering = off|on|strong`; `sor_native::rt::pt::set_skin_sss`).
    pub skin_sss: u8,
    /// Anti-aliasing on the 3D (`anti_aliasing`): off, TAA, or DLSS
    /// (DLAA, at the screen's resolution) where the build and GPU have it.
    pub anti_aliasing: sor_render::AntiAliasing,
    /// DLSS frame generation (`frame_generation`): off or 2x..4x (Vulkan;
    /// needs the Streamline SDK's DLLs next to the exe). From the next
    /// start: Vulkan is loaded through Streamline.
    pub frame_gen: sor_framegen::Mode,
    /// Render resolution for DLSS / FSR (`upscaling`): native, quality,
    /// balanced, performance or ultra.
    pub upscaling: sor_render::UpscaleQuality,
    /// Sharpening after anti-aliasing (`sharpening`), 0 (none) to 100.
    pub sharpening: u8,
    /// Parallax occlusion mapping on native floors and walls
    /// (`parallax`): 0 off, 1 low, 2 medium, 3 high
    /// (`sor_render::PARALLAX_LEVELS`). Off by default and with the
    /// Original effects preset.
    pub parallax: u8,
    /// Tone mapping (`tone_mapping`): 0 off, 1 filmic (AgX), 2 ACES
    /// (`sor_render::TONE_MAPPING`). Off by default and with the Original
    /// preset; off leaves the picture as it was.
    pub tone_mapping: u8,
    /// Auto exposure while tone mapping (`auto_exposure`).
    pub auto_exposure: bool,
    /// Fog and light shafts (`volumetric_fog`): 0 off, 1 light, 2 medium,
    /// 3 heavy (`sor_render::FOG_LEVELS`).
    pub fog: u8,
    /// Motion blur on the 3D (`camera_motion_blur`): 0 off, 1 low, 2 high
    /// (`sor_render::MOTION_BLUR`); camera turns plus each character's own
    /// motion. Not the game's own blur effect.
    pub motion_blur: u8,
    /// Camera-lens look on the 3D, each 0 off, 1 low, 2 high
    /// (`sor_render::LENS_LEVELS`): lens glare from bright spots
    /// (`lens_glare`), colour fringes at the edges (`chromatic_aberration`),
    /// darker corners (`vignette`).
    pub lens_glare: u8,
    pub chromatic: u8,
    pub vignette: u8,
    /// Modern depth of field (`camera_depth_of_field`): 0 off, 1 low,
    /// 2 high (`sor_render::DOF_LEVELS`), focus blur (`camera_focus_blur`)
    /// and mist in the world (`drifting_mist`). The game's own versions are
    /// `effects` / `game_fx`.
    pub depth_of_field: u8,
    pub focus_blur: bool,
    pub mist: bool,
    /// HDR output (`hdr`): off, hdr10, scrgb. Used once the window
    /// presents through the native swap chain.
    pub hdr: sor_render::HdrOut,
    /// HDR brightness of white text and menus, nits (`hdr_paper_white`).
    pub hdr_paper: u32,
    /// HDR peak brightness, nits (`hdr_peak`); 0 = what the display reports.
    pub hdr_peak: u32,
    /// Persistent bodies (`persistent_bodies`): how many dead enemies stay
    /// on the ground instead of fading out (0 = off, the game's own fade).
    /// Render side only (`sor_machine::native::bodies`).
    pub bodies: u32,
    /// Cloth physics (`cloth_physics = on|off`): kilts, tunic hems and
    /// skirts swing (`sor_machine::native::cloth`). Render side only.
    pub cloth: bool,
    /// Detailed crowd (`detailed_crowd = on|off`): 3D spectators that cheer
    /// with the crowd meter on the arena stands' near cards
    /// (`sor_machine::native::crowd`). Render side only.
    pub crowd: bool,
    /// Street crowds (`street_crowds = 3d|flat`): 3D people in place of the
    /// flat ones in streets and squares (`sor_machine::native::street`).
    /// Render side only.
    pub street_crowd: bool,
    /// Foliage wind and grass (`foliage = on|off`): trees and bushes sway,
    /// grass tufts grow on grass patches (`sor_render::set_foliage`).
    pub foliage: bool,
    /// Real 3D walls and ground (`relief = on|off`; `sor_render::set_relief`).
    pub relief: bool,
    /// PC wording in the game's messages may use every letter of the font
    /// sheet (`pc_text_letters = font|list`; `sor_machine::pctext::
    /// set_full_font`); list = only letters that message list already uses.
    pub full_font: bool,
    /// Draw distance and model detail (`draw_distance`), percent of the
    /// game's distances: 100 = original. Scales where models switch to
    /// their simpler far versions and where they and level parts stop being
    /// drawn (`sor_sim::ports::draw_distance`). Drawing only.
    pub draw_distance: u32,
    /// People (`people_detail = full|original`): full = every model that has
    /// a simpler far version keeps its detailed one for as long as it is
    /// drawn; original = the PS2's swap, 7 to 11 metres from the camera
    /// (times `draw_distance`).
    pub people_detail: bool,
    /// Shadow overlap (`shadow_overlap = merge|original`): a character's
    /// shadow does not darken ground already in the level's own shade
    /// (`sor_native::items::SHADOW_MERGE`).
    pub shadow_merge: bool,
    /// Meshlets (`meshlets = on|off`): big level pieces are split into
    /// 64-triangle clusters and the GPU skips the ones off screen
    /// (`sor_native::items::MESHLETS`; Vulkan only, same picture).
    pub meshlets: bool,
    /// Texture compression (`texture_compression = on|off`): texture-pack
    /// colours and material maps kept BC7-compressed in video memory, a
    /// quarter of the size (`sor_texcomp::ON`, texture-cache folder).
    pub texture_compression: bool,
    /// Crowd in ray tracing (`crowd_ray_tracing = full|instanced|off`):
    /// the detailed crowd's people in the rays as their exact pose rebuilt
    /// every frame, as shared canned poses (much cheaper), or left out
    /// (`sor_native::rt::game::CROWD_RT_*`). The picture's crowd is the same.
    pub crowd_rt: u8,
    /// Upscaled textures (`textures`): 0 the game's own, 1 enhanced
    /// (mods/enhanced-textures), 2 remastered (mods/remastered-textures;
    /// textures it lacks fall back to enhanced). `sor_mod::texpack::COLOUR_SET`.
    pub textures: u8,
    /// Texture edge repair (`texture_edges = smooth|original`): pack
    /// material maps lose the ridge along their borders and upscaled
    /// colours meet their neighbours like the game's own
    /// (`sor_mod::texpack::EDGE_FIX`, `sor_mod::edges`), and forest ground
    /// has no hard joins (`sor_render::set_ground_joins`).
    pub texture_edges: bool,
    /// Sky (`sky`): 0 the game's painted ones, or `sor_render::SKY_MODERN`.
    pub sky: u8,
    /// Blood pools on the ground (`blood_pools`): how many stay before the
    /// oldest fades (64 = the game's own limit; `sor_machine::blood_limit`).
    pub blood_pools: u32,
    /// Blood look (`blood_look = realistic|original`): realistic draws the
    /// splats on the ground as projected decals that lie on the real
    /// ground, wet and glossy dark red drying to matte brown
    /// (`sor_native::decal`); original the game's flat splats.
    pub blood_decals: bool,
    /// Smoke over fires (`smoke_look = realistic|original`): realistic draws
    /// each puff as a ball of lit smoke in the world (`sor_native::smoke`);
    /// original the game's flat puffs.
    pub smoke_realistic: bool,
    /// Material shading on native characters (`materials = on|off`):
    /// normal maps, skin subsurface and specular from a material pack
    /// (Make materials.bat). Vulkan or DX12 renderer only.
    pub materials: bool,
    /// Detailed models (`detailed_models = on|off`): mods' high-detail
    /// meshes (`hd-meshes`, made by `sor-extract --hd`) drawn in place of
    /// the game's. Native renderer only; the game itself is unchanged.
    pub hd_models: bool,
    /// Octavianus drawn as a woman (`octavianus = male|female`): the
    /// `octavianus-female` look mod (`sor_mod::texpack::LOOKS`).
    pub octavianus_female: bool,
    /// Imported model drawn as Agrippa (`agrippa = original|<mod id>`): a
    /// look mod made by `sor-extract --character` ("Import character.bat");
    /// empty = the game's Agrippa.
    pub agrippa_model: String,
    /// Imported model drawn as Octavianus (`octavianus = <mod id>`); wins
    /// over `octavianus_female`; empty = none.
    pub octavianus_model: String,
    /// Imported models drawn as enemies and NPCs, by the character's export
    /// folder name (`look_ch05 = <mod id>` in display.ini; missing =
    /// the game's).
    pub character_models: std::collections::BTreeMap<String, String>,
    /// Eye and teeth gloss (`eye_gloss = on|off`), part of material shading.
    pub eye_gloss: bool,
    /// Skin sweat (`skin_sweat = off|light|heavy`): 0, 1, 2.
    pub sweat: u8,
    /// Blood on skin (`skin_blood = off|light|heavy`): 0, 1, 2.
    pub skin_blood: u8,
    /// Strand hair shading (`strand_hair = on|off`), part of material
    /// shading.
    pub strand_hair: bool,
    /// Footprints, dust, wet surfaces, volumetric light, cloud shadows
    /// (`footprints`, `dust`, `wet_surfaces`, `volumetric_light`,
    /// `cloud_shadows`). All off by default and with the Original preset.
    pub world: sor_render::WorldFx,
    /// Octavianus's stealth missions (`octavianus_missions`): played (the
    /// original game, `Mode::Play`) or skipped (`Mode::Skip`); how a skip
    /// goes is set by the three switches below. `SOR_OCTAVIAN` overrides.
    /// The hook's mode is [`Display::octavian_mode`].
    pub octavian: sor_machine::octavian::Mode,
    /// Skipped missions still play their cutscenes (`octavianus_cutscenes`).
    pub octavian_cutscenes: bool,
    /// A recap card after a skipped mission (`octavianus_recap`).
    pub octavian_recap: bool,
    /// A skipped mission's Fortune Coins are added (`octavianus_coins`).
    pub octavian_coins: bool,
    /// The area travel map (`travel_map`): a 16:9 pop-up menu (default) or
    /// the game's own map screen. `SOR_TRAVEL` overrides.
    pub travel_map: sor_machine::travel::Mode,
    /// The travel map can be opened anywhere outdoors in the hub (hold
    /// Select, or the travel map key), not only at the city's exits
    /// (`travel_anywhere`, needs `travel_map = menu`).
    pub travel_anywhere: bool,
    /// The mini map with the guards' fields of view (`minimap`): off
    /// (original), in stealth missions, or always; its size
    /// (`minimap_size`, index into `crate::minimap::SIZES`) and zoom
    /// (`minimap_range`, index into `crate::minimap::RANGES`).
    pub minimap: crate::minimap::Mode,
    pub minimap_size: u8,
    pub minimap_range: u8,
    /// How far and wide the stealth guards see (`guard_sight`): original,
    /// reduced or short (`sor_machine::guard_sight`).
    pub guard_sight: sor_machine::guard_sight::Level,
    /// A stealth guard takes about a second to be sure he sees the player,
    /// with a mark over him (`guard_notice = gradual|instant`,
    /// `sor_machine::guard_notice`). Instant: the original.
    pub guard_notice: bool,
    /// A stealth guard hears of the player from a shout or another guard
    /// (`guard_alarm = shout|all`, `sor_machine::guard_alarm`). All: the
    /// original, every guard in the area at once.
    pub guard_alarm: bool,
    /// The key or button that drops what Octavianus holds, on screen while
    /// he holds something (`drop_prompt = on|off`, `crate::drop_prompt`).
    pub drop_prompt: bool,
    /// Play the enhanced (upscaled) movies from `game/movies-hd` when they
    /// exist (`movies = hd`), or always the originals (`movies = original`).
    pub hd_movies: bool,
    /// The game's language, used from the next start (`--language`
    /// overrides it).
    pub language: Language,
    /// The game's 60 Hz mode (false: 50 Hz), from the next start
    /// (`--50hz` overrides it).
    pub sixty_hz: bool,
    /// Delta time: when a frame comes late, the game runs every whole
    /// 60 Hz tick it owes (up to 4 a frame), so it keeps its real speed
    /// with everything exactly as at 60 fps. Off: at most one tick a
    /// frame (the game slows down below 60, as the PS2 did). On by default.
    /// (Before Dec 17 2026 "on" stretched only animation steps.)
    pub delta_time: bool,
    /// Fast area transitions: while the screen is fully faded out between
    /// areas the game's ticks run back to back (the ~2 s the PS2 waits for
    /// the music to fade, plus the load), sound for them dropped. The game
    /// itself runs exactly as before. On by default.
    pub fast_transitions: bool,
    /// Seamless area travel: when leaving an area the picture stays as it
    /// is until the next area is ready (no wipe, no "Now Loading" screen,
    /// no fade), the ticks in between run back to back with their sound
    /// dropped. The game itself runs exactly as before. On by default; off
    /// shows the original wipe (full width in widescreen).
    pub seamless_travel: bool,
    /// Instant screen fades: the game's black fades and wipes between
    /// screens finish at once, and while the screen would be black the
    /// last picture stays. On by default; off = the original fades.
    pub instant_fades: bool,
    /// Fast decompression: the game's resource decompressor runs at host
    /// speed (same result byte for byte); off runs the original routine
    /// instruction by instruction, as slow as before. On by default.
    pub fast_decompress: bool,
    /// Texture packs read in the background (`pack_loading = background`):
    /// a texture shows as the game's own for a moment until its pack files
    /// are read, and the game never waits for the disk. Off (`wait`): each
    /// draw waits for its pack files, as before (seconds at an area's
    /// first frame).
    pub pack_background: bool,
    /// Skip the content warning and the Capcom logo at start (`skip_logos`).
    pub skip_logos: bool,
    /// Skip the opening movie before the title menu (`skip_intro`).
    pub skip_intro: bool,
    /// Long loads show a picture and a fact about ancient Rome
    /// (`loading_facts`, see `loading_facts.rs`). On by default.
    pub loading_facts: bool,
    /// How each of the game's full-screen effects is drawn, in
    /// `Effect::ALL` order (all off by default; was all on: the
    /// original look); switched live from the settings menu.
    pub effects: [EffectMode; Effect::ALL.len()],
    /// Each effect's strength in `Effect::ALL` order: 1.0 is the game's,
    /// 0 none, 2.0 double.
    pub effect_strength: [f32; Effect::ALL.len()],
    /// The game's other screen effects ([`GAME_FX`] order), switched at
    /// their source (`sor_machine::screen_fx`); true = drawn (default).
    pub game_fx: [bool; GAME_FX.len()],
    /// `saves.ini` beside this file: where the saves go, read at start.
    pub saves: SaveChoice,
    /// `extras.ini` beside this file: comfort, photo mode, achievements
    /// (`crate::modern`).
    pub modern: crate::modern::Modern,
    /// `cheats.ini` beside this file: F1 > Cheats (`crate::cheats`).
    pub cheats: crate::cheats::Cheats,
    /// `difficulty.ini` beside this file: the PC levels' switch and the
    /// Custom level (see `crate::difficulty`).
    pub difficulty: crate::difficulty::DiffSettings,
    /// Renderer, graphics API and debug tools, used from the next start
    /// (see `crate::startup`; the command line and `SOR_*` override them).
    pub startup: crate::startup::Saved,
    path: PathBuf,
}

/// Where `saves.ini` puts the saves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveFolder {
    /// `saves` beside the game (the default).
    Portable,
    /// `Saved Games\Shadow of Rome Reforged` in the user's folder.
    User,
    /// A folder the player picked.
    Path(PathBuf),
}

/// The settings in `saves.ini`, as the settings menu edits them. The game
/// reads the file at start, so changes apply from the next start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveChoice {
    pub folder: SaveFolder,
    /// Earlier copies of the saves kept (0 = none).
    pub backups: usize,
    /// The last folder picked, kept while another choice is shown.
    pub picked: Option<PathBuf>,
    /// More than ten saves (`sor_machine::shelf`): when all ten of the
    /// game's files are used, the oldest moves to the save folder's shelf
    /// instead of the game asking which to overwrite. Live. On by default.
    pub more_saves: bool,
    /// Show the game's "Loading/Saving data. Do not close the game or
    /// switch off your PC." boxes (`PcSave::show_card_messages`). Live.
    /// Off by default (user asked Dec 18): errors still show.
    pub card_messages: bool,
}

impl Default for SaveChoice {
    fn default() -> Self {
        SaveChoice { folder: SaveFolder::Portable, backups: 10, picked: None, more_saves: true, card_messages: false }
    }
}

impl SaveChoice {
    pub fn parse(text: &str) -> SaveChoice {
        let mut s = SaveChoice::default();
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim().to_ascii_lowercase().as_str() {
                "folder" => {
                    s.folder = match v.to_ascii_lowercase().as_str() {
                        "" | "portable" => SaveFolder::Portable,
                        "user" | "default" => SaveFolder::User,
                        _ => SaveFolder::Path(PathBuf::from(v.trim_matches('"'))),
                    }
                }
                "backups" => s.backups = v.parse().unwrap_or(s.backups),
                "more_saves" => s.more_saves = !matches!(v.to_ascii_lowercase().as_str(), "off" | "false" | "0"),
                "card_messages" => s.card_messages = matches!(v.to_ascii_lowercase().as_str(), "show" | "on" | "true" | "1"),
                _ => {}
            }
        }
        if let SaveFolder::Path(p) = &s.folder {
            s.picked = Some(p.clone());
        }
        s
    }

    pub fn to_ini(&self) -> String {
        let folder = match &self.folder {
            SaveFolder::Portable => "portable".to_string(),
            SaveFolder::User => "user".to_string(),
            SaveFolder::Path(p) => p.display().to_string(),
        };
        format!(
            "# Shadow of Rome: Reforged save settings (used from the next start)\n\
             # folder: portable (saves beside the game), user (Saved Games\\Shadow of Rome Reforged) or a folder path\n\
             folder = {folder}\n\
             # earlier copies of your saves kept in the backups folder (0 = none)\n\
             backups = {}\n\
             # more than 10 saves: on moves the oldest save to the shelf folder when all 10 are used; off = the game asks which to overwrite\n\
             more_saves = {}\n\
             # \"Do not close the game or switch off your PC\" boxes while loading/saving: hide or show (errors always show)\n\
             card_messages = {}\n",
            self.backups,
            if self.more_saves { "on" } else { "off" },
            if self.card_messages { "show" } else { "hide" }
        )
    }

    /// The folder these settings name.
    pub fn resolve(&self) -> PathBuf {
        let game = game_folder();
        match &self.folder {
            SaveFolder::Portable => game.join("saves"),
            SaveFolder::User => user_saves().unwrap_or_else(|| game.join("saves")),
            SaveFolder::Path(p) if p.is_absolute() => p.clone(),
            SaveFolder::Path(p) => game.join(p),
        }
    }
}

/// The game's folder: the one holding the exe, or, while the exe is still
/// in Cargo's `target\release`, the folder holding `target`.
pub fn game_folder() -> PathBuf {
    let exe = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    let Some(dir) = exe else { return PathBuf::from(".") };
    let up = dir.parent();
    if up.and_then(|u| u.file_name()).is_some_and(|n| n.eq_ignore_ascii_case("target")) {
        if let Some(root) = up.and_then(Path::parent) {
            return root.to_path_buf();
        }
    }
    dir
}

/// `%USERPROFILE%\Saved Games\Shadow of Rome Reforged` on Windows;
/// `~/.local/share/shadow-of-rome-reforged` elsewhere.
pub fn user_saves() -> Option<PathBuf> {
    if cfg!(windows) {
        let home = std::env::var_os("USERPROFILE")?;
        return Some(PathBuf::from(home).join("Saved Games").join("Shadow of Rome Reforged"));
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".local/share/shadow-of-rome-reforged"))
}

/// Languages in the order the settings menu lists them.
pub const LANGUAGES: [(Language, &str, &str); 5] = [
    (Language::English, "english", "English"),
    (Language::French, "french", "Français"),
    (Language::German, "german", "Deutsch"),
    (Language::Spanish, "spanish", "Español"),
    (Language::Italian, "italian", "Italiano"),
];

/// `reflections` / `ambient_occlusion` values in display.ini, in
/// `sor_render::RT_EFFECT_MODES` order.
pub const RT_EFFECT_NAMES: [&str; 4] = ["auto", "off", "screen", "ray-traced"];

/// A `reflections` / `ambient_occlusion` value (also `rays`, `ssr`,
/// `screen-space`, `on`).
fn rt_effect_mode(v: &str) -> Option<u8> {
    match v.trim().to_ascii_lowercase().as_str() {
        "auto" => Some(0),
        "off" => Some(1),
        "screen" | "screen-space" | "ssr" | "ssao" => Some(2),
        "ray-traced" | "rays" | "rt" | "on" => Some(3),
        _ => None,
    }
}

pub fn language_index(l: Language) -> usize {
    LANGUAGES.iter().position(|x| x.0 == l).unwrap_or(0)
}

impl Display {
    /// The game's light list is read (`sor_machine::native::lights`) when
    /// dynamic lights, fire flicker or embers need it.
    pub fn fire_lights_read(&self) -> bool {
        // Stable lighting lights the ray-traced level from the game's sun.
        // Realistic blood and smoke take their light from the level's sun.
        self.dyn_lights > 0 || self.fire_flicker || self.fire_embers || self.stable_lighting || self.blood_decals || self.smoke_realistic
    }

    /// Reads `display.ini` in `dir`, writing it with the defaults if it is
    /// missing. Unknown or broken lines keep their defaults.
    pub fn load(dir: &Path) -> Display {
        let mut d = Display {
            mode: Mode::Borderless,
            saved_mode: None,
            resolution: None,
            widescreen: true,
            aspect: Aspect::Auto,
            hud: Hud::Edges,
            stretch_2d: false,
            fov: 100,
            cutscenes_43: false,
            cutscenes_fill: false,
            fill_menus: true,
            wide_pictures: true,
            title_modern: true,
            pause_modern: true,
            crisp_text: true,
            button_icons: true,
            item_pictures: true,
            message_words: true,
            hud_native: true,
            hud_pc: true,
            hud_modern: true,
            tex_store: true,
            tex_table: true,
            perf: crate::perf_overlay::Level::Off,
            frame_graph: false,
            fps_cap: 0,
            // A Steam Deck runs on battery with a 60 to 90 Hz screen: no
            // frames it never shows. (Any choice in display.ini rules.)
            vsync: if crate::proton::steam_deck() { VSync::On } else { VSync::Off },
            inbetween: true,
            keep_speed: true,
            even_pace: false,
            live_step: false,
            free_frames: true,
            pc_frame: true,
            ray_tracing: 0,
            rt_full: false,
            path_tracing: false,
            dyn_lights: 1,
            reflections: 0,
            ambient_occlusion: 0,
            fire_flicker: true,
            fire_embers: true,
            stable_lighting: true,
            lamp_bright: 100,
            new_lights: true,
            fire_area: true,
            dyn_shadows_full: false,
            ray_reconstruction: true,
            radiance_cache: true,
            blue_noise: true,
            opacity_micromaps: true,
            reflection_reuse: true,
            bounce_half: true,
            skin_sss: 1,
            anti_aliasing: sor_render::AntiAliasing::Off,
            frame_gen: sor_framegen::Mode::Off,
            upscaling: sor_render::UpscaleQuality::Native,
            sharpening: 50,
            parallax: 0,
            tone_mapping: 0,
            auto_exposure: true,
            fog: 0,
            motion_blur: 0,
            lens_glare: 0,
            chromatic: 0,
            vignette: 0,
            depth_of_field: 0,
            focus_blur: false,
            mist: false,
            hdr: sor_render::HdrOut::Off,
            hdr_paper: 200,
            hdr_peak: 0,
            bodies: 0,
            cloth: true,
            crowd: true,
            street_crowd: true,
            foliage: true,
            relief: false,
            full_font: true,
            octavian: sor_machine::octavian::Mode::Play,
            octavian_cutscenes: false,
            octavian_recap: true,
            octavian_coins: true,
            travel_map: sor_machine::travel::Mode::Menu,
            travel_anywhere: true,
            minimap: crate::minimap::Mode::Off,
            minimap_size: 1,
            minimap_range: 1,
            guard_sight: sor_machine::guard_sight::Level::Original,
            guard_notice: true,
            guard_alarm: true,
            drop_prompt: true,
            draw_distance: 200,
            people_detail: true,
            shadow_merge: true,
            meshlets: true,
            texture_compression: true,
            crowd_rt: sor_native::rt::game::CROWD_RT_OFF,

            textures: 2,
            texture_edges: true,

            sky: 0,
            blood_pools: 256,
            blood_decals: true,
            smoke_realistic: true,
            materials: false,
            hd_models: false,
            octavianus_female: false,
            agrippa_model: String::new(),
            octavianus_model: String::new(),
            character_models: std::collections::BTreeMap::new(),
            eye_gloss: false,
            sweat: 0,
            skin_blood: 0,
            strand_hair: false,
            world: Default::default(),
            hd_movies: true,
            language: Language::English,
            sixty_hz: true,
            delta_time: true,
            fast_transitions: true,
            seamless_travel: true,
            instant_fades: true,
            fast_decompress: true,
            pack_background: true,
            skip_logos: true,
            skip_intro: false,
            loading_facts: true,
            effects: Default::default(),
            effect_strength: [1.0; Effect::ALL.len()],
            game_fx: [false; GAME_FX.len()],
            saves: std::fs::read_to_string(dir.join("saves.ini")).map(|t| SaveChoice::parse(&t)).unwrap_or_default(),
            modern: crate::modern::Modern::load(dir),
            cheats: crate::cheats::Cheats::load(dir),
            difficulty: crate::difficulty::DiffSettings::load(dir),
            startup: Default::default(),
            path: dir.join("display.ini"),
        };
        match std::fs::read_to_string(&d.path) {
            Ok(text) => d.parse(&text),
            Err(_) => d.save(),
        }
        d.no_ps2_faults();
        d
    }

    /// Settings whose other value only brought a PS2 fault back are fixed
    /// to the PC way (Dec 21 user rule: PS2 faults get no original option;
    /// their F1 rows are gone): the 3D drawn into its own screen-sized
    /// picture, the HUD on the PC HUD layer, textures from the game's files
    /// (not decoded out of PS2 memory), smooth texture edges (no seams),
    /// crisp text (not the PS2 font sheet scaled up), and shadows that do
    /// not darken shade twice. Older display.ini values are ignored.
    pub fn no_ps2_faults(&mut self) {
        self.pc_frame = true;
        self.hud_native = true;
        self.hud_pc = true;
        self.tex_store = true;
        self.tex_table = true;
        self.texture_edges = true;
       
        self.shadow_merge = true;
    }

    fn parse(&mut self, text: &str) {
        // Effect settings count only from files written with the three-way
        // modes (`effects_format = 2`): earlier files held only the old
        // all-on default, and effects now start off.
        let mut effects = Vec::new();
        let mut format2 = false;
        let mut has_preset = false;
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let v = v.trim();
            match k.trim().to_ascii_lowercase().as_str() {
                "mode" => match Mode::parse(v) {
                    Some(m) => self.mode = m,
                    None => eprintln!("display.ini: unknown mode {v}"),
                },
                "resolution" => {
                    self.resolution = v
                        .split_once(['x', 'X'])
                        .and_then(|(w, h)| Some((w.trim().parse().ok()?, h.trim().parse().ok()?)))
                }
                "widescreen" => self.widescreen = !matches!(v, "false" | "0" | "no" | "off"),
                "aspect" => match Aspect::parse(v) {
                    Some(a) => self.aspect = a,
                    None => eprintln!("display.ini: unknown aspect {v}"),
                },
                "hud" => match Hud::parse(v) {
                    Some(h) => self.hud = h,
                    None => eprintln!("display.ini: unknown hud {v}"),
                },
                "stretch_2d" => self.stretch_2d = matches!(v, "true" | "1" | "yes" | "on"),
                "fov" => {
                    if let Ok(f) = v.trim_end_matches('%').trim().parse::<u32>() {
                        self.fov = f.clamp(FOV_MIN, FOV_MAX);
                    }
                }
                // "wide" is what earlier versions wrote for their default,
                // so it means today's.
                "cutscenes" => {
                    self.cutscenes_43 = v.trim() == "4:3";
                    self.cutscenes_fill = v.trim() == "fill";
                }
                "menus" => self.fill_menus = v.trim() != "4:3",
                "pictures" => self.wide_pictures = v.trim() != "original",
                "title" => self.title_modern = v.trim() != "original",
                "pause" => self.pause_modern = v.trim() != "original",
                // The old dust-layer switch, now part of the Haze effect. Every
                // file had it on (the default), so it is not read as a choice.
                "dust_layers" => {}
                "haze" if matches!(v.trim(), "true" | "false") => {}
                "button_icons" => self.button_icons = !v.eq_ignore_ascii_case("original"),
                "message_words" => self.message_words = !v.eq_ignore_ascii_case("original"),
                "item_pictures" => self.item_pictures = !v.eq_ignore_ascii_case("original"),
                "text" => self.crisp_text = !v.eq_ignore_ascii_case("original"),
                "hud_style" => self.hud_modern = !v.trim().eq_ignore_ascii_case("exact"),
                "hud_renderer" => {
                    let v = v.trim();
                    self.hud_native = !v.eq_ignore_ascii_case("original");
                    self.hud_pc = !v.eq_ignore_ascii_case("original") && !v.eq_ignore_ascii_case("native");
                }
                "texture_source" => {
                    let v = v.trim();
                    self.tex_store = !v.eq_ignore_ascii_case("ps2");
                    self.tex_table = !v.eq_ignore_ascii_case("ps2") && !v.eq_ignore_ascii_case("pc");
                }
                // The old on/off frame counter: on is the Compact level.
                "show_fps" | "performance" => match crate::perf_overlay::Level::parse(v) {
                    Some(l) => self.perf = l,
                    None => eprintln!("display.ini: unknown performance level {v}"),
                },
                "frame_graph" => self.frame_graph = matches!(v.trim(), "true" | "1" | "yes" | "on"),
                "fps_cap" => match v.trim().to_ascii_lowercase().as_str() {
                    "off" | "none" | "unlimited" => self.fps_cap = 0,
                    t => match t.parse::<u32>() {
                        Ok(n) => self.fps_cap = n.min(FPS_CAP_MAX),
                        Err(_) => eprintln!("display.ini: fps_cap {v} is not a number"),
                    },
                },
                "inbetween_frames" => self.inbetween = matches!(v.trim().to_ascii_lowercase().as_str(), "on" | "true" | "1" | "yes"),
                "keep_game_speed" => self.keep_speed = matches!(v.trim().to_ascii_lowercase().as_str(), "on" | "true" | "1" | "yes"),
                "game_step" => self.live_step = v.trim().eq_ignore_ascii_case("smooth"),
                "even_pace" => self.even_pace = matches!(v.trim().to_ascii_lowercase().as_str(), "on" | "true" | "1" | "yes"),
                "frame_timing" => self.free_frames = !v.trim().eq_ignore_ascii_case("fit"),
                "renderer_3d" => self.pc_frame = !v.trim().eq_ignore_ascii_case("original"),
                "draw_distance" => {
                    let v = v.trim().to_ascii_lowercase();
                    let v = v.trim_end_matches('%').trim_end_matches('x');
                    match v {
                        "original" | "off" => self.draw_distance = 100,
                        _ => match v.parse::<f32>() {
                            // "2" / "2x" = times, "200" / "200%" = percent.
                            Ok(n) if n > 0.0 && n <= 16.0 => self.draw_distance = (n * 100.0).round() as u32,
                            Ok(n) if n > 16.0 => self.draw_distance = (n.round() as u32).clamp(100, 1600),
                            _ => eprintln!("display.ini: draw_distance {v} is not original or a number like 2x"),
                        },
                    }
                }
                "people_detail" => match v.trim().to_ascii_lowercase().as_str() {
                    "full" | "on" => self.people_detail = true,
                    "original" | "off" => self.people_detail = false,
                    v => eprintln!("display.ini: people_detail {v} is not full or original"),
                },
                "sky" => match sor_render::SKY_MODES.iter().position(|&n| n.eq_ignore_ascii_case(v.trim())) {
                    // The first try at a new sky (physical, blend) gave way to
                    // the modern one.
                    Some(i) => self.sky = if i == 0 { 0 } else { sor_render::SKY_MODERN },
                    None => eprintln!("display.ini: sky {v} is not one of {:?}", sor_render::SKY_MODES),
                },
                "textures" => match sor_mod::texpack::SET_NAMES.iter().position(|&n| n.eq_ignore_ascii_case(v.trim())) {
                    Some(i) => self.textures = i as u8,
                    None => eprintln!("display.ini: textures {v} is not one of {:?}", sor_mod::texpack::SET_NAMES),
                },
                "texture_edges" => match v.trim().to_ascii_lowercase().as_str() {
                    "smooth" | "on" | "true" => self.texture_edges = true,
                    "original" | "off" | "false" => self.texture_edges = false,
                    _ => eprintln!("display.ini: texture_edges {v} is not smooth or original"),
                },
                // Older files' shadow quality (original / sharp / detailed):
                // character shadows are now always the soft, full-model,
                // screen-resolution ones (see `apply_world`).
                "shadows" => {}
                "octavianus_missions" => match sor_machine::octavian::Mode::parse(v) {
                    // The first version's third choice: skip, cutscenes kept.
                    Some(sor_machine::octavian::Mode::SkipKeepCutscenes) => {
                        self.octavian = sor_machine::octavian::Mode::Skip;
                        self.octavian_cutscenes = true;
                    }
                    Some(m) => self.octavian = m,
                    None => eprintln!("display.ini: octavianus_missions {v} is not play or skip"),
                },
                "octavianus_cutscenes" => self.octavian_cutscenes = matches!(v.trim().to_ascii_lowercase().as_str(), "on" | "true" | "1" | "yes"),
                "octavianus_recap" => self.octavian_recap = matches!(v.trim().to_ascii_lowercase().as_str(), "on" | "true" | "1" | "yes"),
                "octavianus_coins" => self.octavian_coins = matches!(v.trim().to_ascii_lowercase().as_str(), "on" | "true" | "1" | "yes"),
                "minimap" => match crate::minimap::Mode::parse(v) {
                    Some(m) => self.minimap = m,
                    None => eprintln!("display.ini: minimap {v} is not off, stealth or always"),
                },
                "minimap_size" => match crate::minimap::SIZES.iter().position(|s| s.0.eq_ignore_ascii_case(v.trim())) {
                    Some(i) => self.minimap_size = i as u8,
                    None => eprintln!("display.ini: minimap_size {v} is not small, medium or large"),
                },
                "guard_sight" => match sor_machine::guard_sight::Level::parse(v) {
                    Some(l) => self.guard_sight = l,
                    None => eprintln!("display.ini: guard_sight {v} is not original, reduced or short"),
                },
                "guard_notice" => self.guard_notice = !matches!(v.trim().to_ascii_lowercase().as_str(), "instant" | "original" | "off" | "0"),
                "guard_alarm" => self.guard_alarm = !matches!(v.trim().to_ascii_lowercase().as_str(), "all" | "original" | "off" | "0"),
                "drop_prompt" => self.drop_prompt = !matches!(v.trim().to_ascii_lowercase().as_str(), "off" | "false" | "0" | "no"),
                "minimap_range" => match crate::minimap::RANGES.iter().position(|s| s.0.eq_ignore_ascii_case(v.trim())) {
                    Some(i) => self.minimap_range = i as u8,
                    None => eprintln!("display.ini: minimap_range {v} is not near, normal or far"),
                },
                "travel_anywhere" => self.travel_anywhere = matches!(v.trim().to_ascii_lowercase().as_str(), "on" | "true" | "1" | "yes"),
                "travel_map" => match sor_machine::travel::Mode::parse(v) {
                    Some(m) => self.travel_map = m,
                    None => eprintln!("display.ini: travel_map {v} is not menu or original"),
                },
                "pc_text_letters" => match v.trim().to_ascii_lowercase().as_str() {
                    "font" | "full" | "on" => self.full_font = true,
                    "list" | "off" => self.full_font = false,
                    v => eprintln!("display.ini: pc_text_letters {v} is not font or list"),
                },
                // Screen effects are always full resolution now (the PS2's
                // low-res, 8-bit way only made them worse): old files'
                // `screen_effects` is ignored.
                "screen_effects" => {}
                "foliage" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "yes" | "true" | "1" => self.foliage = true,
                    "off" | "no" | "false" | "0" => self.foliage = false,
                    v => eprintln!("display.ini: foliage {v} is not on or off"),
                },
                "relief" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "yes" | "true" | "1" => self.relief = true,
                    "off" | "no" | "false" | "0" => self.relief = false,
                    v => eprintln!("display.ini: relief {v} is not on or off"),
                },
                "street_crowds" => match v.trim().to_ascii_lowercase().as_str() {
                    "3d" | "on" => self.street_crowd = true,
                    "flat" | "off" => self.street_crowd = false,
                    v => eprintln!("display.ini: street_crowds {v} is not 3d or flat"),
                },
                "detailed_crowd" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "yes" | "true" | "1" => self.crowd = true,
                    "off" | "no" | "false" | "0" => self.crowd = false,
                    v => eprintln!("display.ini: detailed_crowd {v} is not on or off"),
                },
                "cloth_physics" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "yes" | "true" | "1" => self.cloth = true,
                    "off" | "no" | "false" | "0" => self.cloth = false,
                    v => eprintln!("display.ini: cloth_physics {v} is not on or off"),
                },
                "texture_compression" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "yes" | "true" | "1" | "bc7" => self.texture_compression = true,
                    "off" | "no" | "false" | "0" => self.texture_compression = false,
                    v => eprintln!("display.ini: texture_compression {v} is not on or off"),
                },
                "meshlets" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "yes" | "true" | "1" => self.meshlets = true,
                    "off" | "no" | "false" | "0" => self.meshlets = false,
                    v => eprintln!("display.ini: meshlets {v} is not on or off"),
                },
                "crowd_ray_tracing" => match CROWD_RT_NAMES.iter().position(|n| n.eq_ignore_ascii_case(v.trim())) {
                    Some(i) => self.crowd_rt = i as u8,
                    None => eprintln!("display.ini: crowd_ray_tracing {} is not full, instanced or off", v.trim()),
                },
                "shadow_overlap" => match v.trim().to_ascii_lowercase().as_str() {
                    "merge" | "on" => self.shadow_merge = true,
                    "original" | "stack" | "off" => self.shadow_merge = false,
                    v => eprintln!("display.ini: shadow_overlap {v} is not merge or original"),
                },
                "persistent_bodies" => {
                    let v = v.trim().to_ascii_lowercase();
                    match v.as_str() {
                        "off" | "no" | "false" => self.bodies = 0,
                        _ => match v.parse::<u32>() {
                            Ok(n) => self.bodies = n.min(1024),
                            Err(_) => eprintln!("display.ini: persistent_bodies {v} is not off or a number"),
                        },
                    }
                }
                "blood_look" => match v.trim().to_ascii_lowercase().as_str() {
                    "realistic" | "on" => self.blood_decals = true,
                    "original" | "off" => self.blood_decals = false,
                    other => eprintln!("display.ini: blood_look {other} is not realistic or original"),
                },
                "smoke_look" => match v.trim().to_ascii_lowercase().as_str() {
                    "realistic" | "on" => self.smoke_realistic = true,
                    "original" | "off" => self.smoke_realistic = false,
                    other => eprintln!("display.ini: smoke_look {other} is not realistic or original"),
                },
                "blood_pools" => {
                    let v = v.trim().to_ascii_lowercase();
                    match v.as_str() {
                        "original" | "off" => self.blood_pools = sor_machine::blood_limit::ORIGINAL,
                        _ => match v.parse::<u32>() {
                            Ok(n) => self.blood_pools = n.clamp(sor_machine::blood_limit::ORIGINAL, sor_machine::blood_limit::MAX),
                            Err(_) => eprintln!("display.ini: blood_pools {v} is not original or a number"),
                        },
                    }
                }
                "tone_mapping" => {
                    let v = v.trim().to_ascii_lowercase();
                    match sor_render::TONE_MAPPING.iter().position(|&n| n == v) {
                        Some(i) => self.tone_mapping = i as u8,
                        None => eprintln!("display.ini: unknown tone_mapping {v}"),
                    }
                }
                "auto_exposure" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "1" | "true" => self.auto_exposure = true,
                    "off" | "0" | "false" => self.auto_exposure = false,
                    v => eprintln!("display.ini: auto_exposure {v} is not on or off"),
                },
                "volumetric_fog" => {
                    let v = v.trim().to_ascii_lowercase();
                    match sor_render::FOG_LEVELS.iter().position(|&n| n == v) {
                        Some(i) => self.fog = i as u8,
                        None => eprintln!("display.ini: unknown volumetric_fog {v}"),
                    }
                }
                key @ ("camera_motion_blur" | "lens_glare" | "chromatic_aberration" | "vignette") => {
                    let names: &[&str] = if key == "camera_motion_blur" { &sor_render::MOTION_BLUR } else { &sor_render::LENS_LEVELS };
                    let v = v.trim().to_ascii_lowercase();
                    match names.iter().position(|&n| n == v) {
                        Some(i) => match key {
                            "camera_motion_blur" => self.motion_blur = i as u8,
                            "lens_glare" => self.lens_glare = i as u8,
                            "chromatic_aberration" => self.chromatic = i as u8,
                            _ => self.vignette = i as u8,
                        },
                        None => eprintln!("display.ini: unknown {key} {v}"),
                    }
                }
                "camera_depth_of_field" => match sor_render::DOF_LEVELS.iter().position(|&n| n == v.trim().to_ascii_lowercase()) {
                    Some(i) => self.depth_of_field = i as u8,
                    None => eprintln!("display.ini: unknown camera_depth_of_field {v}"),
                },
                key @ ("camera_focus_blur" | "drifting_mist") => match v.trim().to_ascii_lowercase().as_str() {
                    v @ ("on" | "1" | "true" | "off" | "0" | "false") => {
                        let on = matches!(v, "on" | "1" | "true");
                        if key == "drifting_mist" { self.mist = on } else { self.focus_blur = on }
                    }
                    v => eprintln!("display.ini: {key} {v} is not on or off"),
                },
                "hdr" => match sor_render::HdrOut::parse(v) {
                    Some(h) => self.hdr = h,
                    None => eprintln!("display.ini: unknown hdr {v}"),
                },
                "hdr_paper_white" => match v.trim().parse::<u32>() {
                    Ok(n) => self.hdr_paper = n.clamp(80, 500),
                    Err(_) => eprintln!("display.ini: hdr_paper_white {v} is not a number"),
                },
                "hdr_peak" => match v.trim().to_ascii_lowercase().as_str() {
                    "auto" | "0" => self.hdr_peak = 0,
                    n => match n.parse::<u32>() {
                        Ok(n) => self.hdr_peak = n.clamp(300, 10_000),
                        Err(_) => eprintln!("display.ini: hdr_peak {v} is not auto or a number"),
                    },
                },
                "eye_gloss" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "yes" | "true" | "1" => self.eye_gloss = true,
                    "off" | "no" | "false" | "0" => self.eye_gloss = false,
                    v => eprintln!("display.ini: eye_gloss {v} is not on or off"),
                },
                "skin_sweat" => match SWEAT_LEVELS.iter().position(|&n| n.eq_ignore_ascii_case(v.trim())) {
                    Some(i) => self.sweat = i as u8,
                    None => eprintln!("display.ini: skin_sweat {v} is not off, light or heavy"),
                },
                "skin_blood" => match SWEAT_LEVELS.iter().position(|&n| n.eq_ignore_ascii_case(v.trim())) {
                    Some(i) => self.skin_blood = i as u8,
                    None => eprintln!("display.ini: skin_blood {v} is not off, light or heavy"),
                },
                "strand_hair" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "yes" | "true" | "1" => self.strand_hair = true,
                    "off" | "no" | "false" | "0" => self.strand_hair = false,
                    v => eprintln!("display.ini: strand_hair {v} is not on or off"),
                },
                "octavianus" => {
                    let t = v.trim();
                    match t.to_ascii_lowercase().as_str() {
                        "female" => {
                            self.octavianus_female = true;
                            self.octavianus_model.clear();
                        }
                        "male" | "" => {
                            self.octavianus_female = false;
                            self.octavianus_model.clear();
                        }
                        // An imported model's mod id.
                        _ => self.octavianus_model = t.to_string(),
                    }
                }
                k if k.starts_with("look_") && k.len() > 5 => {
                    let t = v.trim();
                    if t.is_empty() || t.eq_ignore_ascii_case("original") {
                        self.character_models.remove(&k[5..]);
                    } else {
                        self.character_models.insert(k[5..].to_string(), t.to_string());
                    }
                }
                "agrippa" => {
                    let t = v.trim();
                    self.agrippa_model = if t.is_empty() || t.eq_ignore_ascii_case("original") { String::new() } else { t.to_string() };
                }
                "detailed_models" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "yes" | "true" | "1" => self.hd_models = true,
                    "off" | "no" | "false" | "0" => self.hd_models = false,
                    v => eprintln!("display.ini: detailed_models {v} is not on or off"),
                },
                "footprints" | "dust" | "cloud_shadows" => {
                    let on = match v.trim().to_ascii_lowercase().as_str() {
                        "on" | "yes" | "true" | "1" => true,
                        "off" | "no" | "false" | "0" => false,
                        v => {
                            eprintln!("display.ini: {k} {v} is not on or off");
                            continue;
                        }
                    };
                    match k.trim().to_ascii_lowercase().as_str() {
                        "footprints" => self.world.footprints = on,
                        "dust" => self.world.dust = on,
                        _ => self.world.cloud_shadows = on,
                    }
                }
                "wet_surfaces" => {
                    let v = v.trim().to_ascii_lowercase();
                    match sor_render::WET_LEVELS.iter().position(|&n| n == v) {
                        Some(i) => self.world.wet = i as u8,
                        None => eprintln!("display.ini: unknown wet_surfaces {v}"),
                    }
                }
                "volumetric_light" => {
                    let v = v.trim().to_ascii_lowercase();
                    match sor_render::VOLUME_LEVELS.iter().position(|&n| n == v) {
                        Some(i) => self.world.volume = i as u8,
                        None => eprintln!("display.ini: unknown volumetric_light {v}"),
                    }
                }
                "materials" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "yes" | "true" | "1" => self.materials = true,
                    "off" | "no" | "false" | "0" => self.materials = false,
                    v => eprintln!("display.ini: materials {v} is not on or off"),
                },
                "parallax" => {
                    let v = v.trim().to_ascii_lowercase();
                    match sor_render::PARALLAX_LEVELS.iter().position(|&n| n == v) {
                        Some(i) => self.parallax = i as u8,
                        None => eprintln!("display.ini: unknown parallax {v}"),
                    }
                }
                "ray_tracing" => {
                    let v = v.trim().to_ascii_lowercase();
                    match sor_render::RT_LEVELS.iter().position(|&n| n == v) {
                        Some(i) => self.ray_tracing = i as u8,
                        None => eprintln!("display.ini: unknown ray_tracing {v}"),
                    }
                }
                "reflections" | "ambient_occlusion" => match rt_effect_mode(v) {
                    Some(m) if k.trim().eq_ignore_ascii_case("reflections") => self.reflections = m,
                    Some(m) => self.ambient_occlusion = m,
                    None => eprintln!("display.ini: unknown {k} {v}"),
                },
                "ray_tracing_style" => match v.trim().to_ascii_lowercase().as_str() {
                    "faithful" => self.rt_full = false,
                    "full" => self.rt_full = true,
                    v => eprintln!("display.ini: unknown ray_tracing_style {v}"),
                },
                "dynamic_lights" => {
                    let v = v.trim().to_ascii_lowercase();
                    match sor_render::DYN_LIGHTS.iter().position(|&n| n == v) {
                        Some(i) => self.dyn_lights = i as u8,
                        None => eprintln!("display.ini: unknown dynamic_lights {v}"),
                    }
                }
                "fire_flicker" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" => self.fire_flicker = true,
                    "off" => self.fire_flicker = false,
                    v => eprintln!("display.ini: unknown fire_flicker {v}"),
                },
                "dynamic_light_shadows" => match v.trim().to_ascii_lowercase().as_str() {
                    "full" => self.dyn_shadows_full = true,
                    "fast" => self.dyn_shadows_full = false,
                    v => eprintln!("display.ini: dynamic_light_shadows {v} is not fast or full"),
                },
                "light_sources" => match v.trim().to_ascii_lowercase().as_str() {
                    "visible" => self.new_lights = true,
                    "before" => self.new_lights = false,
                    v => eprintln!("display.ini: light_sources {v} is not visible or before"),
                },
                "fire_area_lights" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "yes" | "true" | "1" => self.fire_area = true,
                    "off" | "no" | "false" | "0" => self.fire_area = false,
                    v => eprintln!("display.ini: fire_area_lights {v} is not on or off"),
                },
                "lamp_fire_brightness" => match v.trim().trim_end_matches('%').parse::<u32>() {
                    Ok(n) => self.lamp_bright = n.clamp(25, 200),
                    Err(_) => eprintln!("display.ini: lamp_fire_brightness {v} is not a number (25..200)"),
                },
                "stable_lighting" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" => self.stable_lighting = true,
                    // Always on now (no F1 row): an old "off" is ignored.
                    "off" => self.stable_lighting = true,
                    v => eprintln!("display.ini: unknown stable_lighting {v}"),
                },
                "fire_embers" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" => self.fire_embers = true,
                    "off" => self.fire_embers = false,
                    v => eprintln!("display.ini: unknown fire_embers {v}"),
                },
                "path_tracing" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" => self.path_tracing = true,
                    "off" => self.path_tracing = false,
                    v => eprintln!("display.ini: unknown path_tracing {v}"),
                },
                "blue_noise" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "yes" | "true" | "1" => self.blue_noise = true,
                    "off" | "no" | "false" | "0" => self.blue_noise = false,
                    v => eprintln!("display.ini: blue_noise {v} is not on or off"),
                },
                "opacity_micromaps" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "yes" | "true" | "1" => self.opacity_micromaps = true,
                    "off" | "no" | "false" | "0" => self.opacity_micromaps = false,
                    v => eprintln!("display.ini: opacity_micromaps {v} is not on or off"),
                },
                "reflection_reuse" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "yes" | "true" | "1" => self.reflection_reuse = true,
                    "off" | "no" | "false" | "0" => self.reflection_reuse = false,
                    v => eprintln!("display.ini: reflection_reuse {v} is not on or off"),
                },
                "bounce_rays" => match v.trim().to_ascii_lowercase().as_str() {
                    "half" => self.bounce_half = true,
                    "every" | "all" => self.bounce_half = false,
                    v => eprintln!("display.ini: bounce_rays {v} is not half or every"),
                },
                "skin_scattering" => match v.trim().to_ascii_lowercase().as_str() {
                    "off" | "0" => self.skin_sss = 0,
                    "on" | "1" => self.skin_sss = 1,
                    "strong" | "2" => self.skin_sss = 2,
                    v => eprintln!("display.ini: skin_scattering {v} is not off, on or strong"),
                },
                "radiance_cache" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" | "yes" | "true" | "1" => self.radiance_cache = true,
                    "off" | "no" | "false" | "0" => self.radiance_cache = false,
                    v => eprintln!("display.ini: radiance_cache {v} is not on or off"),
                },
                "ray_reconstruction" => match v.trim().to_ascii_lowercase().as_str() {
                    "on" => self.ray_reconstruction = true,
                    "off" => self.ray_reconstruction = false,
                    v => eprintln!("display.ini: unknown ray_reconstruction {v}"),
                },
                "anti_aliasing" => match sor_render::AntiAliasing::parse(v) {
                    Some(m) => self.anti_aliasing = m,
                    None => eprintln!("display.ini: unknown anti_aliasing {v}"),
                },
                "frame_generation" => match sor_framegen::Mode::parse(v) {
                    Some(m) => self.frame_gen = m,
                    None => eprintln!("display.ini: unknown frame_generation {v}"),
                },
                "upscaling" => match sor_render::UpscaleQuality::parse(v) {
                    Some(q) => self.upscaling = q,
                    None => eprintln!("display.ini: unknown upscaling {v}"),
                },
                "sharpening" => match v.trim().trim_end_matches('%').parse::<u32>() {
                    Ok(n) => self.sharpening = n.min(100) as u8,
                    Err(_) => eprintln!("display.ini: unknown sharpening {v}"),
                },
                "vsync" => match VSync::parse(v) {
                    Some(x) => self.vsync = x,
                    None => eprintln!("display.ini: unknown vsync {v}"),
                },
                // `ps2` (movies through game memory, removed) reads as original.
                "movies" => self.hd_movies = !v.eq_ignore_ascii_case("original") && !v.eq_ignore_ascii_case("ps2"),
                "language" => match Language::parse(v) {
                    Some(l) => self.language = l,
                    None => eprintln!("display.ini: unknown language {v}"),
                },
                "refresh" => self.sixty_hz = !v.trim_end_matches("hz").trim().eq("50"),
                "delta_time" => self.delta_time = matches!(v.to_ascii_lowercase().as_str(), "on" | "true" | "1"),
                "fast_transitions" => self.fast_transitions = !matches!(v.to_ascii_lowercase().as_str(), "off" | "false" | "0"),
                "seamless_travel" => self.seamless_travel = !matches!(v.to_ascii_lowercase().as_str(), "off" | "false" | "0"),
                "screen_fades" => self.instant_fades = !matches!(v.to_ascii_lowercase().as_str(), "original" | "off" | "false" | "0"),
                "fast_decompress" => self.fast_decompress = !matches!(v.to_ascii_lowercase().as_str(), "off" | "false" | "0"),
                "pack_loading" => self.pack_background = !matches!(v.to_ascii_lowercase().as_str(), "wait" | "original" | "off"),
                // `renderer = pc` was the 3D renderer row's key for a while
                // (now `renderer_3d`); that file's own startup line follows.
                "renderer" if v.trim().eq_ignore_ascii_case("pc") => self.pc_frame = true,
                "skip_logos" => self.skip_logos = !matches!(v.to_ascii_lowercase().as_str(), "off" | "false" | "0"),
                "skip_intro" => self.skip_intro = matches!(v.to_ascii_lowercase().as_str(), "on" | "true" | "1"),
                "loading_facts" => self.loading_facts = !matches!(v.to_ascii_lowercase().as_str(), "off" | "false" | "0"),
                "renderer" => match crate::startup::Renderer::parse(v) {
                    Some(r) => self.startup.renderer = r,
                    None => eprintln!("display.ini: unknown renderer {v}"),
                },
                "graphics_api" => match crate::startup::Api::parse(v) {
                    Some(a) => self.startup.api = a,
                    None => eprintln!("display.ini: unknown graphics_api {v}"),
                },
                "native_systems" => self.startup.native_systems = if v.eq_ignore_ascii_case("all") { String::new() } else { v.to_string() },
                "debug_tools" => self.startup.debug_tools = matches!(v.to_ascii_lowercase().as_str(), "on" | "true" | "1" | "yes"),
                "render_stats" => {
                    self.startup.render_stats = match v.to_ascii_lowercase().as_str() {
                        "on" | "true" | "1" | "yes" => Some(true),
                        "off" | "false" | "0" | "no" => Some(false),
                        _ => None,
                    }
                }
                "effects_format" => format2 = v == "2",
                // Written for the menu; the switches below it are what count.
                "effects_preset" => has_preset = true,
                k if GAME_FX.iter().any(|g| g.key == k) => {
                    let i = GAME_FX.iter().position(|g| g.key == k).unwrap_or(0);
                    self.game_fx[i] = !matches!(v.to_ascii_lowercase().as_str(), "off" | "false" | "0" | "no");
                }
                k if k.ends_with("_strength") => {
                    let e = Effect::from_name(k.trim_end_matches("_strength"));
                    if let (Some(e), Ok(x)) = (e, v.parse::<f32>()) {
                        self.set_effect_strength(e, x);
                    }
                }
                k => {
                    if let (Some(e), Some(m)) = (Effect::from_name(k), EffectMode::from_name(&v.to_ascii_lowercase())) {
                        effects.push((e, m));
                    }
                }
            }
        }
        if format2 {
            for (e, m) in effects {
                self.set_effect(e, m);
            }
        }
        // Files from before the presets had every game-effect switch on
        // (then the default). With every effect off they were Clean.
        if !has_preset && self.effects.iter().all(|&m| m == EffectMode::Off) {
            self.game_fx = [false; GAME_FX.len()];
        }
    }

    /// The preset the effect switches match now (Custom if none).
    pub fn preset(&self) -> FxPreset {
        FxPreset::CHOICES
            .into_iter()
            .find(|&p| p.values() == (self.effects, self.game_fx))
            .unwrap_or(FxPreset::Custom)
    }

    /// Sets every effect switch from a preset (strengths are kept).
    pub fn apply_preset(&mut self, p: FxPreset) {
        if p != FxPreset::Custom {
            (self.effects, self.game_fx) = p.values();
        }
        // The original look has flat surfaces.
        if p == FxPreset::Original {
            self.parallax = 0;
            self.draw_distance = 100;
            self.people_detail = false;
            self.textures = 0;
            self.sky = 0;
            self.materials = false;
            self.hd_models = false;
            self.octavianus_female = false;
            self.agrippa_model.clear();
            self.octavianus_model.clear();
            self.character_models.clear();
            self.eye_gloss = false;
            self.sweat = 0;
            self.skin_blood = 0;
            self.blood_decals = false;
            self.smoke_realistic = false;
            self.strand_hair = false;
            self.tone_mapping = 0;
            self.fog = 0;
            self.motion_blur = 0;
            self.lens_glare = 0;
            self.chromatic = 0;
            self.vignette = 0;
            self.depth_of_field = 0;
            self.focus_blur = false;
            self.mist = false;
            self.world = Default::default();
        }
        // Cloth physics (its own lines, so other rows' edits merge).
        if p == FxPreset::Original {
            self.cloth = false;
        }
        // Dynamic lights (its own lines, so other rows' edits merge).
        if p == FxPreset::Original {
            self.dyn_lights = 0;
        }
        // Fire flicker and embers (their own lines, so other rows' edits
        // merge).
        if p == FxPreset::Original {
            self.fire_flicker = false;
            self.fire_embers = false;
        }
        // Detailed crowd (its own lines, so other rows' edits merge).
        if p == FxPreset::Original {
            self.crowd = false;
            self.street_crowd = false;
        }
        // Foliage wind and grass (its own lines).
        if p == FxPreset::Original {
            self.foliage = false;
        }
        // Real 3D walls and ground (its own lines).
        if p == FxPreset::Original {
            self.relief = false;
        }
    }

    /// Hands the game-effect switches to the game.
    pub fn apply_game_fx(&self, h: &sor_machine::screen_fx::Handle) {
        for (g, on) in GAME_FX.iter().zip(self.game_fx) {
            for &k in g.kinds {
                h.set_off(k, !on);
            }
        }
        // The game's lens flare (id 14) is the Lens flare row: the renderer
        // can't tell its draws from torch glows, so Off skips it at source.
        h.set_off(sor_machine::screen_fx::Kind::LensFlare, self.effect(Effect::LensFlare) == EffectMode::Off);
    }

    pub fn effect(&self, e: Effect) -> EffectMode {
        let i = Effect::ALL.iter().position(|&x| x == e).unwrap_or(0);
        self.effects[i]
    }

    pub fn effect_strength(&self, e: Effect) -> f32 {
        let i = Effect::ALL.iter().position(|&x| x == e).unwrap_or(0);
        self.effect_strength[i]
    }

    pub fn set_effect_strength(&mut self, e: Effect, x: f32) {
        if let Some(i) = Effect::ALL.iter().position(|&x| x == e) {
            self.effect_strength[i] = if x.is_finite() { x.clamp(0.0, 2.0) } else { 1.0 };
        }
    }

    pub fn set_effect(&mut self, e: Effect, m: EffectMode) {
        if let Some(i) = Effect::ALL.iter().position(|&x| x == e) {
            self.effects[i] = m;
        }
    }

    pub fn save(&self) {
        let res = match self.resolution {
            Some((w, h)) => format!("{w}x{h}"),
            None => "desktop".into(),
        };
        let refl_name = RT_EFFECT_NAMES[self.reflections.min(3) as usize];
        let ao_name = RT_EFFECT_NAMES[self.ambient_occlusion.min(3) as usize];
        let text = format!(
            "# Shadow of Rome: Reforged display settings\n\
             # mode: fullscreen | borderless | windowed (F11 switches in game)\n\
             mode = {}\n\
             # fullscreen only: desktop, or a size such as 2560x1440\n\
             resolution = {res}\n\
             # wide picture (true) or the PS2's 4:3 (false); F9 switches in game\n\
             widescreen = {}\n\
             # the wide picture's shape: auto (the screen's), 16:9, 16:10, 21:9, 32:9 or any W:H\n\
             aspect = {}\n\
             # where the HUD sits on a wide picture: edges, 16:9 (a 16:9 area in the middle) or 4:3\n\
             hud = {}\n\
             # stretch HUD, menus and movies with a wide picture (true) or keep their shape (false)\n\
             stretch_2d = {}\n\
             # field of view of the 3D in percent of the game's ({}-{})\n\
             fov = {}\n\
             # in-game cutscenes on a wide picture: fill (the whole screen), bars (the game's black bars above and below) or 4:3 (bars all round)\n\
             cutscenes = {}\n\
             # title, menus and other screens with no 3D on a wide picture: fill, or 4:3 with bars\n\
             menus = {}\n\
             # with menus = fill: draw full-screen pictures from their 16:9 versions (wide-art folder\n\
             # and mods' wide-art folders) where there are any: 16:9, or original\n\
             pictures = {}\n\
             # title screen: modern (16:9, sharp drawn logo and menu) or original (the game's own)\n\
             title = {}\n\
             # pause menu: modern (drawn by the PC, in the settings' style) or original (the game's own)\n\
             pause = {}\n\
             # text: crisp (sharp at any resolution) or original (the PS2's bitmap font); F8 switches in game\n\
             text = {}\n\
             # button_icons: device (sharp, for the controller or keyboard in use) or original (the PS2's)\n\
             button_icons = {}\n\
             # item_pictures: sharp (weapons, items and the coin on the HUD) or original (the game's own)\n\
             item_pictures = {}\n\
             # message_words: device (tutorials name your own keys or buttons) or original (the PS2's)\n\
             message_words = {}\n\
             # HUD, menus and text: pc (own renderer; the gameplay HUD drawn from the game's HUD\n\
             # records, each part kept at its edge), native (own renderer, HUD from its PS2\n\
             # register list) or original (drawn like the PS2 did)\n\
             hud_renderer = {}\n\
             # HUD style with hud_renderer = pc: modern (HUD parts drawn by the PC, sharp at\n\
             # any size: the crowd meter) or exact (the game's own HUD pictures)\n\
             hud_style = {}\n\
             # where textures are read from: area (loaded once from the game's texture files\n\
             # as each area loads), pc (the uploads the game repeats every frame, kept as PC\n\
             # images) or ps2 (decoded from the emulated PS2 graphics memory); same picture\n\
             texture_source = {}\n\
             # performance overlay, top left: off, fps, compact or full; F7 cycles in game\n\
             performance = {}\n\
             # frame-time graph under it: on or off\n\
             frame_graph = {}\n\
             # most frames shown a second, 0 to {}; 0 = no cap\n\
             fps_cap = {}\n\
             # vsync: off (may tear; use with G-Sync/FreeSync and a cap under the refresh rate),\n\
             # on (waits for the screen) or fast (no tearing, no waiting)\n\
             vsync = {}\n\
             # in-between frames: on draws frames between the game's 60 a second (characters,\n\
             # level and camera moved to the moment shown; the game itself stays at 60), or off\n\
             inbetween_frames = {}\n\
             # keep game speed: on keeps the game at 60 when the GPU falls behind (frames it can't\n\
             # keep up with are not drawn), or off (the game slows down with the GPU, as on the PS2)\n\
             keep_game_speed = {}\n\
             # even frame pacing: on shows the game's pictures evenly spaced on its clock (a few ms\n\
             # later, steadier), or off (each picture shown as soon as it is ready)\n\
             even_pace = {}\n\
             # game step (experimental): smooth (every picture shows movement, animation and the camera\n\
             # at its own moment, with the newest input; hits and timers stay at 60 a second) or 60\n\
             game_step = {}\n\
             # when in-between frames are drawn: free (every frame drawn for its own moment, as fast\n\
             # as the PC allows, about one game frame behind) or fit (only where they fit, as before)\n\
             frame_timing = {}\n\
             # how the 3D is drawn: pc (a screen picture of its own; in-between frames only redraw\n\
             # the 3D, much cheaper) or original (the PS2 path's buffers, as before)\n\
             renderer_3d = {}\n\
             # ray tracing and PBR on the 3D (needs a GPU with ray tracing): off, shadows,\n\
             # medium (+ ambient occlusion), high (+ bounce light and reflections) or ultra (full resolution)\n\
             ray_tracing = {}\n\
             # ray tracing style: faithful (keeps the game's look) or full (levels and props cast\n\
             # shadows, a lower brightness floor, stronger bounce light; darker indoors)\n\
             ray_tracing_style = {}\n\
             # reflections on water, wet ground and shiny armour: auto (with ray tracing high or ultra),\n\
             # off, screen (screen-space, any GPU) or ray-traced (screen-space without ray tracing)\n\
             reflections = {refl_name}\n\
             # ambient occlusion (soft contact shadows in corners and under characters): auto (with\n\
             # ray tracing medium and up), off, screen or ray-traced\n\
             ambient_occlusion = {ao_name}\n\
             # path-traced lighting (needs a GPU with ray tracing): on replaces the game's lighting\n\
             # with traced sun, torch and bounce light; off keeps the original lighting\n\
             path_tracing = {}\n\
             # DLSS Ray Reconstruction cleans up path tracing (NVIDIA RTX, build with DLSS): on or off\n\
             ray_reconstruction = {}\n\
             # radiance cache for path tracing: on (bounce light from every further bounce, and\n\
             # cheaper) or off (one or two bounces, as before)\n\
             radiance_cache = {}\n\
             # blue-noise sampling for path tracing: on (finer, steadier noise) or off (white noise)\n\
             blue_noise = {}\n\
             # opacity micromaps for cut-out models in ray tracing (Vulkan, faster, same picture): on or off\n\
             opacity_micromaps = {}\n\
             # path tracing: glossy reflections reuse last frame's paths (ReSTIR, steadier): on or off\n\
             reflection_reuse = {}\n\
             # path tracing: new bounce rays per frame for half the pixels (the rest reuse last frame's, faster) or every pixel: half or every\n\
             bounce_rays = {}\n\
             # path tracing: light scatters under skin (needs a material pack's skin maps): off, on or strong\n\
             skin_scattering = {}\n\
             # dynamic lights (with ray tracing on): fires, torches and the moon cast soft traced\n\
             # shadows and fires flicker: off, on or strong (more firelight)\n\
             dynamic_lights = {}\n\
             # fires flicker (dynamic lights and path tracing): on or off\n\
             fire_flicker = {}\n\
             # glowing embers rise from fires: on or off\n\
             fire_embers = {}\n\
             # ray-traced light holds still while you walk (off: it swings with the character): on or off\n\
             stable_lighting = {}\n\
             # how brightly candles, lamps and fires light the scene with dynamic lights, in\n\
             # percent (25..200, 100 = as tuned)\n\
             lamp_fire_brightness = {}\n\
             # with ray tracing, light only from what one can see (visible) or also from added lamps\n\
             # (before)\n\
             light_sources = {}\n\
             # fires as glowing balls with soft shadows in path tracing (on) or points with hard\n\
             # shadows (off)\n\
             fire_area_lights = {}\n\
             # dynamic light shadows: fast (one pixel in four traces, neighbours share; about\n\
             # four times cheaper) or full (every pixel traces its own)\n\
             dynamic_light_shadows = {}\n\
             # anti-aliasing on the 3D (the HUD and text stay sharp): off, taa, dlss or fsr\n\
             # (dlss: NVIDIA, needs a build with DLSS, an RTX GPU and Vulkan, otherwise fsr)\n\
             anti_aliasing = {}\n\
             # with dlss or fsr, the resolution the 3D is drawn at before upscaling: native (dlss: DLAA),\n\
             # quality (67%), balanced (58%), performance (50%) or ultra (33%)\n\
             upscaling = {}\n\
             # sharpening after anti-aliasing, 0 (none) to 100\n\
             sharpening = {}\n\
             # DLSS frame generation (NVIDIA RTX 40/50, Vulkan, Streamline DLLs next to the exe;\n\
             # turns TAA on; from the next start): off, 2x, 3x or 4x\n\
             frame_generation = {}\n\
             # parallax surfaces (native renderer): off, low, medium or high relief on floors and walls\n\
             parallax = {}\n\
             # tone mapping (native renderer): off (the picture as it was), filmic (AgX) or aces;\n\
             # a film-like curve for highlights, the HUD and text are left alone\n\
             tone_mapping = {}\n\
             # auto exposure with tone mapping: on (brightness eases with the scene) or off\n\
             auto_exposure = {}\n\
             # fog and light shafts on the 3D (native renderer): off, light, medium or heavy\n\
             volumetric_fog = {}\n\
             # motion blur on the 3D (native renderer): off, low or high (camera turns and\n\
             # each character's own motion; the game's own blur effect is separate)\n\
             camera_motion_blur = {}\n\
             # camera-lens look on the 3D (native renderer), each off, low or high:\n\
             # glare from bright spots, colour fringes towards the edges, darker corners\n\
             lens_glare = {}\n\
             chromatic_aberration = {}\n\
             vignette = {}\n\
             # modern depth of field (native renderer): off, low or high; focus blur and\n\
             # drifting mist: on or off, shown where the game has them (the game's own\n\
             # versions are the switches focus_blur and mist)\n\
             camera_depth_of_field = {}\n\
             camera_focus_blur = {}\n\
             drifting_mist = {}\n\
             # HDR output: off, hdr10 or scrgb (needs Windows HDR on and the native window)\n\
             hdr = {}\n\
             # HDR brightness of white (menus, text, 18% grey at 18%), in nits\n\
             hdr_paper_white = {}\n\
             # HDR peak brightness in nits, or auto (what the display reports)\n\
             hdr_peak = {}\n\
             # persistent bodies: how many dead enemies stay on the ground instead of fading\n\
             # out (off or a number; native renderer only, the game itself is unchanged)\n\
             persistent_bodies = {}\n\
             # cloth physics: kilts, tunic hems and skirts swing (on/off; native renderer only)\n\
             cloth_physics = {}\n\
             # detailed crowd: animated 3D spectators on the arena stands (on/off; native renderer only)\n\
             detailed_crowd = {}\n\
             # street crowds: 3d (real people) or flat (the game's cut-outs) in streets and squares (native renderer only)\n\
             street_crowds = {}\n\
             # foliage wind and grass: trees and bushes sway, grass tufts on grass patches (on/off; native renderer only)\n\
             foliage = {}\n\
             # 3D walls and ground: joints, stones and planks are real shapes (on/off; native renderer only; in the areas of the story)\n\
             relief = {}\n\
             # letters PC wording in the game's messages may use: font = every letter of the game's font, list = only those the message list already uses\n\
             pc_text_letters = {}\n\
             # Octavianus's stealth missions: play (the original game) or skip\n\
             octavianus_missions = {}\n\
             # skipped missions: still play their cutscenes (on/off), show a recap card of what\n\
             # Octavianus learns (on/off), add the Fortune Coins the mission holds (on/off)\n\
             octavianus_cutscenes = {}\n\
             octavianus_recap = {}\n\
             octavianus_coins = {}\n\
             # the travel map between places in Rome: menu (the game's map drawn over the scene, no map\n\
             # screen; Back/Start/Esc stays) or original (the game's own map screen)\n\
             travel_map = {}\n\
             # travel map anywhere outdoors in the hub (hold Select, or the travel_map key in controls.ini): on/off\n\
             travel_anywhere = {}\n\
             # mini map with the guards' fields of view: off (original), stealth (Octavianus's\n\
             # missions, where guards follow the stealth rules) or always; size small/medium/large;\n\
             # zoom (map radius) near/normal/far\n\
             minimap = {}\n\
             minimap_size = {}\n\
             minimap_range = {}\n\
             # guard sight in Octavianus's stealth missions: original, reduced (3/4 as far,\n\
             # a bit narrower) or short (half as far, narrower); the mini map follows\n\
             guard_sight = {}\n\
             # those guards take about a second to be sure they see you, with a mark over them\n\
             # that fills: gradual, or instant (the original)\n\
             guard_notice = {}\n\
             # how their alarm spreads: shout (those in earshot, and whoever a guard runs into)\n\
             # or all (the original: every guard in the area at once)\n\
             guard_alarm = {}\n\
             # the key or button that drops what Octavianus holds, on screen while he holds something: on/off\n\
             drop_prompt = {}\n\
             # draw distance: how far models stay detailed and models and level parts stay drawn,\n\
             # original or a factor 1.5x, 2x, 3x, 4x (drawing only; the game itself is unchanged)\n\
             draw_distance = {}\n\
             # people in the distance: full (always their detailed models) or original (the PS2's\n\
             # simple ones from 7 to 11 metres on, times draw_distance)\n\
             people_detail = {}\n\
             # shadow overlap: merge (a character's shadow does not darken ground already in a\n\
             # building's shade) or original (darkens it twice, as on the PS2)\n\
             shadow_overlap = {}\n\
             # meshlets: on (level pieces split into small clusters; the GPU skips those off\n\
             # screen, Vulkan only, same picture) or off (each piece drawn whole)\n\
             meshlets = {}\n\
             # texture compression: on (texture packs kept BC7-compressed in video memory, a quarter\n\
             # of the size; copies cached in texture-cache\\) or off (packs as plain RGBA, exact)\n\
             texture_compression = {}\n\
             # crowd in ray tracing: full (each spectator's exact pose, rebuilt every frame: slow),\n\
             # instanced (shared canned poses, much faster) or off (the crowd casts no traced shadows)\n\
             crowd_ray_tracing = {}\n\
             # blood pools on the ground before the oldest fades: 64 = original, up to 512\n\
             blood_pools = {}\n\
             # blood on the ground: realistic (lies on the real ground, wet and glossy, dries to brown)\n\
             # or original (the game's flat splats)\n\
             blood_look = {}\n\
             # smoke over fires: realistic (soft, with depth, lit by the fire and the sun)\n\
             # or original (the game's flat puffs)\n\
             smoke_look = {}\n\
             # textures: original (the game's own), enhanced (mods\\enhanced-textures) or remastered\n\
             # (mods\\remastered-textures from Enhance.bat; missing ones fall back to enhanced)\n\
             textures = {}\n\
             # texture_edges: smooth (no lit ridge along the edges of texture packs' material\n\
             # maps; upscaled textures meet their neighbours like the game's own; forest ground\n\
             # grows together where two pieces meet) or original\n\
             texture_edges = {}\n\
             # sky (Vulkan or DX12): off (the game's painted ones) or modern (deep, slowly moving\n\
             # clouds, a real sun, moon and stars, in each place's own mood and time of day)\n\
             sky = {}\n\
             # material shading on characters (native renderer, Vulkan or DX12, needs\n\
             # mods\\pbr-materials from Make materials.bat): on or off\n\
             materials = {}\n\
             # detailed models (native renderer): mods' high-detail meshes (hd-meshes) drawn\n\
             # in place of the game's; on or off\n\
             detailed_models = {}\n\
             # Octavianus (native renderer): male (the game's), female (mods\\octavianus-female)\n\
             # or the mod id of a model made by Import character.bat\n\
             octavianus = {}\n\
             # Agrippa (native renderer): original or the mod id of a model made by Import character.bat\n\
             agrippa = {}\n\
             # eye and teeth gloss, skin sweat (parts of material shading): on/off, off/light/heavy\n\
             eye_gloss = {}\n\
             skin_sweat = {}\n\
             # blood on skin as characters are hurt (part of material shading): off, light or heavy\n\
             skin_blood = {}\n\
             # strand hair: fine strands and hair highlights (part of material shading): on or off\n\
             strand_hair = {}\n\
             # sand footprints and body marks (native renderer): on or off\n\
             footprints = {}\n\
             # dust kicked up by running steps, landings and falls (native renderer): on or off\n\
             dust = {}\n\
             # wet ground with reflections (native renderer): off, damp, puddles or rain\n\
             wet_surfaces = {}\n\
             # sunlit fog that shadows fall through, light shafts (native renderer; ray traced with\n\
             # ray tracing on): off, light, medium or heavy\n\
             volumetric_light = {}\n\
             # moving cloud shadows on the ground outdoors (native renderer): on or off\n\
             cloud_shadows = {}\n\
             # movies: hd (the upscaled ones made by Enhance.bat, when they exist), original (decoded straight to the GPU)\n\
             movies = {}\n\
             # the game's language: english, french, german, spanish or italian (from the next start)\n\
             language = {}\n\
             # the game's own speed (NTSC 60 or PAL 50), not the screen's refresh rate (from the next start)\n\
             refresh = {}\n\
             # delta time: on keeps the game's real speed below 60 fps by running every 60 Hz\n\
             # game step owed (up to 4 a frame, all values exactly as at 60); off = slows down like the PS2\n\
             delta_time = {}\n\
             # fast area transitions: on skips the black screen between areas (the PS2 waited ~2 s for the music to fade); off = original\n\
             fast_transitions = {}\n\
             # seamless travel: on keeps the picture between areas (no wipe, no Now Loading, no fade); off = original wipe\n\
             seamless_travel = {}\n\
             # screen fades: instant = black fades and wipes between screens finish at once (no black in between); original = the PS2's fades\n\
             screen_fades = {}\n\
             # fast decompression: on unpacks game data at PC speed (same data, ~10x quicker loads); off = original speed\n\
             fast_decompress = {}\n\
             # texture packs: background (read while the game runs; a texture sharpens a moment after it first shows) or wait (the game waits for the files: freezes on area loads)\n\
             pack_loading = {}\n\
             # at start: skip the content warning and Capcom logo (on/off), skip the opening movie (on/off)\n\
             skip_logos = {}\n\
             skip_intro = {}\n\
             # loading screens: on shows a picture and a fact about ancient Rome while the game loads (off = no card)\n\
             loading_facts = {}\n\
             # what draws the game: native (the new PC renderer) or ps2 (the PS2 graphics translation)\n\
             renderer = {}\n\
             # the native renderer's systems: all, or a list such as model:native,stage:native\n\
             native_systems = {}\n\
             # graphics API: auto, vulkan or dx12 (both share the device with the native backends)\n\
             graphics_api = {}\n\
             # debug tools (F2 panel, F3 pause, F4 step, F10 views, F12 draw list): on or off\n\
             debug_tools = {}\n\
             # renderer timing lines in the log: auto (on with the debug tools), on or off\n\
             render_stats = {}\n\
             # (the five above apply from the next start; --renderer, --api, --debug override them)\n\
             # the game's full-screen effects: off, modern or original (as the game drew them),\n\
             # and each one's strength (1.0 = the game's, 0 = none, 2.0 = double)\n\
             effects_format = 2\n\
             # which preset the switches below match: clean, original, modern or custom\n\
             effects_preset = {}\n\
             {}\
             # the game's other screen effects: on (as the game drew them) or off\n\
             {}",
            self.saved_mode.unwrap_or(self.mode).name(),
            self.widescreen,
            self.aspect.name(),
            self.hud.name(),
            self.stretch_2d,
            FOV_MIN,
            FOV_MAX,
            self.fov,
            match (self.cutscenes_43, self.cutscenes_fill) {
                (true, _) => "4:3",
                (_, true) => "fill",
                _ => "bars",
            },
            if self.fill_menus { "fill" } else { "4:3" },
            if self.wide_pictures { "16:9" } else { "original" },
            if self.title_modern { "modern" } else { "original" },
            if self.pause_modern { "modern" } else { "original" },
            if self.crisp_text { "crisp" } else { "original" },
            if self.button_icons { "device" } else { "original" },
            if self.item_pictures { "sharp" } else { "original" },
            if self.message_words { "device" } else { "original" },
            if !self.hud_native { "original" } else if self.hud_pc { "pc" } else { "native" },
            if self.hud_modern { "modern" } else { "exact" },
            if !self.tex_store { "ps2" } else if self.tex_table { "area" } else { "pc" },
            self.perf.name(),
            if self.frame_graph { "on" } else { "off" },
            FPS_CAP_MAX,
            self.fps_cap,
            self.vsync.name(),
            if self.inbetween { "on" } else { "off" },
            if self.keep_speed { "on" } else { "off" },
            if self.even_pace { "on" } else { "off" },
            if self.live_step { "smooth" } else { "60" },
            if self.free_frames { "free" } else { "fit" },
            if self.pc_frame { "pc" } else { "original" },
            sor_render::RT_LEVELS[self.ray_tracing.min(4) as usize],
            sor_render::RT_STYLES[self.rt_full as usize],
            if self.path_tracing { "on" } else { "off" },
            if self.ray_reconstruction { "on" } else { "off" },
            if self.radiance_cache { "on" } else { "off" },
            if self.blue_noise { "on" } else { "off" },
            if self.opacity_micromaps { "on" } else { "off" },
            if self.reflection_reuse { "on" } else { "off" },
            if self.bounce_half { "half" } else { "every" },
            ["off", "on", "strong"][self.skin_sss.min(2) as usize],
            sor_render::DYN_LIGHTS[self.dyn_lights.min(2) as usize],
            if self.fire_flicker { "on" } else { "off" },
            if self.fire_embers { "on" } else { "off" },
            if self.stable_lighting { "on" } else { "off" },
            self.lamp_bright,
            if self.new_lights { "visible" } else { "before" },
            if self.fire_area { "on" } else { "off" },
            if self.dyn_shadows_full { "full" } else { "fast" },
            self.anti_aliasing.name(),
            self.upscaling.name(),
            self.sharpening,
            self.frame_gen.name(),
            sor_render::PARALLAX_LEVELS[self.parallax.min(3) as usize],
            sor_render::TONE_MAPPING[self.tone_mapping.min(2) as usize],
            if self.auto_exposure { "on" } else { "off" },
            sor_render::FOG_LEVELS[self.fog.min(3) as usize],
            sor_render::MOTION_BLUR[self.motion_blur.min(2) as usize],
            sor_render::LENS_LEVELS[self.lens_glare.min(2) as usize],
            sor_render::LENS_LEVELS[self.chromatic.min(2) as usize],
            sor_render::LENS_LEVELS[self.vignette.min(2) as usize],
            sor_render::DOF_LEVELS[self.depth_of_field.min(2) as usize],
            if self.focus_blur { "on" } else { "off" },
            if self.mist { "on" } else { "off" },
            self.hdr.name(),
            self.hdr_paper,
            if self.hdr_peak == 0 { "auto".to_string() } else { self.hdr_peak.to_string() },
            if self.bodies == 0 { "off".to_string() } else { self.bodies.to_string() },
            if self.cloth { "on" } else { "off" },
            if self.crowd { "on" } else { "off" },
            if self.street_crowd { "3d" } else { "flat" },
            if self.foliage { "on" } else { "off" },
            if self.relief { "on" } else { "off" },
            if self.full_font { "font" } else { "list" },
            if self.octavian == sor_machine::octavian::Mode::Play { "play" } else { "skip" },
            if self.octavian_cutscenes { "on" } else { "off" },
            if self.octavian_recap { "on" } else { "off" },
            if self.octavian_coins { "on" } else { "off" },
            self.travel_map.as_str(),
            if self.travel_anywhere { "on" } else { "off" },
            self.minimap.as_str(),
            crate::minimap::SIZES[(self.minimap_size as usize).min(2)].0,
            crate::minimap::RANGES[(self.minimap_range as usize).min(2)].0,
            self.guard_sight.as_str(),
            if self.guard_notice { "gradual" } else { "instant" },
            if self.guard_alarm { "shout" } else { "all" },
            if self.drop_prompt { "on" } else { "off" },
            draw_distance_name(self.draw_distance),
            if self.people_detail { "full" } else { "original" },
            if self.shadow_merge { "merge" } else { "original" },
            if self.meshlets { "on" } else { "off" },
            if self.texture_compression { "on" } else { "off" },
            CROWD_RT_NAMES[self.crowd_rt.min(2) as usize],
            self.blood_pools,
            if self.blood_decals { "realistic" } else { "original" },
            if self.smoke_realistic { "realistic" } else { "original" },
            sor_mod::texpack::SET_NAMES[self.textures.min(2) as usize],
            if self.texture_edges { "smooth" } else { "original" },
            sor_render::SKY_MODES[self.sky.min(sor_render::SKY_MODERN) as usize],
            if self.materials { "on" } else { "off" },
            if self.hd_models { "on" } else { "off" },
            if !self.octavianus_model.is_empty() {
                self.octavianus_model.as_str()
            } else if self.octavianus_female {
                "female"
            } else {
                "male"
            },
            if self.agrippa_model.is_empty() { "original" } else { self.agrippa_model.as_str() },
            if self.eye_gloss { "on" } else { "off" },
            SWEAT_LEVELS[self.sweat.min(2) as usize],
            SWEAT_LEVELS[self.skin_blood.min(2) as usize],
            if self.strand_hair { "on" } else { "off" },
            if self.world.footprints { "on" } else { "off" },
            if self.world.dust { "on" } else { "off" },
            sor_render::WET_LEVELS[self.world.wet.min(3) as usize],
            sor_render::VOLUME_LEVELS[self.world.volume.min(3) as usize],
            if self.world.cloud_shadows { "on" } else { "off" },
            if self.hd_movies { "hd" } else { "original" },
            LANGUAGES[language_index(self.language)].1,
            if self.sixty_hz { 60 } else { 50 },
            if self.delta_time { "on" } else { "off" },
            if self.fast_transitions { "on" } else { "off" },
            if self.seamless_travel { "on" } else { "off" },
            if self.instant_fades { "instant" } else { "original" },
            if self.fast_decompress { "on" } else { "off" },
            if self.pack_background { "background" } else { "wait" },
            if self.skip_logos { "on" } else { "off" },
            if self.skip_intro { "on" } else { "off" },
            if self.loading_facts { "on" } else { "off" },
            self.startup.renderer.name(),
            if self.startup.native_systems.trim().is_empty() { "all" } else { self.startup.native_systems.trim() },
            self.startup.api.name(),
            if self.startup.debug_tools { "on" } else { "off" },
            match self.startup.render_stats {
                None => "auto",
                Some(true) => "on",
                Some(false) => "off",
            },
            self.preset().name(),
            Effect::ALL
                .iter()
                .map(|&e| format!("{} = {}\n{}_strength = {:.1}\n", e.name(), self.effect(e).name(), e.name(), self.effect_strength(e)))
                .collect::<String>(),
            GAME_FX
                .iter()
                .zip(self.game_fx)
                .map(|(g, on)| format!("{} = {}\n", g.key, if on { "on" } else { "off" }))
                .collect::<String>(),
        );
        let mut text = text;
        if !self.character_models.is_empty() {
            text.push_str("# enemies and NPCs drawn as imported models (Import character.bat): look_<character> = <mod id>\n");
            for (c, m) in &self.character_models {
                text.push_str(&format!("look_{c} = {m}\n"));
            }
        }
        if let Err(e) = std::fs::write(&self.path, text) {
            eprintln!("reforged: could not save {}: {e}", self.path.display());
        }
    }

    /// Writes `saves.ini` beside `display.ini`.
    pub fn save_saves(&self) {
        let path = self.path.with_file_name("saves.ini");
        if let Err(e) = std::fs::write(&path, self.saves.to_ini()) {
            eprintln!("reforged: could not save {}: {e}", path.display());
        }
    }

    /// The winit fullscreen setting for the mode on `monitor`.
    pub fn fullscreen(&self, monitor: Option<MonitorHandle>) -> Option<Fullscreen> {
        match self.mode {
            Mode::Windowed => None,
            Mode::Borderless => Some(Fullscreen::Borderless(monitor)),
            Mode::Fullscreen => {
                let Some(m) = monitor else {
                    return Some(Fullscreen::Borderless(None));
                };
                if crate::proton::wine() {
                    return Some(Fullscreen::Borderless(Some(m)));
                }
                let want = self
                    .resolution
                    .unwrap_or_else(|| (m.size().width, m.size().height));
                // The requested size at the best refresh rate and depth.
                let best = m
                    .video_modes()
                    .filter(|v| (v.size().width, v.size().height) == want)
                    .max_by_key(|v| (v.refresh_rate_millihertz(), v.bit_depth()));
                match best {
                    Some(v) => Some(Fullscreen::Exclusive(v)),
                    None => {
                        eprintln!(
                            "reforged: no {}x{} fullscreen mode on this monitor; using borderless",
                            want.0, want.1
                        );
                        Some(Fullscreen::Borderless(Some(m)))
                    }
                }
            }
        }
    }

    /// Window attributes for opening in this mode.
    pub fn attributes(
        &self,
        attrs: WindowAttributes,
        monitor: Option<MonitorHandle>,
    ) -> WindowAttributes {
        let size = monitor.as_ref().map(|m| m.size());
        let attrs = match (self.mode, size) {
            (Mode::Windowed, Some(s)) => attrs.with_inner_size(window_size(s)),
            _ => attrs,
        };
        // A window opens maximized (title bar and taskbar kept), not at
        // winit's 800x600 default.
        attrs
            .with_maximized(self.mode == Mode::Windowed)
            .with_fullscreen(self.fullscreen(monitor))
    }

    /// Switches an open window to this mode.
    pub fn apply(&self, window: &Window) {
        let monitor = window.current_monitor();
        let size = monitor.as_ref().map(|m| m.size());
        window.set_fullscreen(self.fullscreen(monitor));
        if self.mode == Mode::Windowed {
            if let Some(s) = size {
                let _ = window.request_inner_size(window_size(s));
            }
            window.set_maximized(true);
        }
    }
}

/// Field of view limits, percent of the game's.
pub const FOV_MIN: u32 = 80;
pub const FOV_MAX: u32 = 130;

impl Display {
    /// The renderer's shape settings for a window of `w` x `h`.
    pub fn apply_shape(&self, s: &mut sor_render::Settings, w: u32, h: u32) {
        s.widescreen = self.widescreen;
        s.aspect = self.aspect.ratio(w, h);
        s.fix_2d = !self.stretch_2d;
        s.hud_aspect = self.hud.aspect();
        s.fov = self.fov as f32 / 100.0;
        s.cutscenes_43 = self.cutscenes_43;
        s.cutscenes_fill = self.cutscenes_fill;
        s.fill_menus = self.fill_menus;
        s.wide_art = self.fill_menus && self.wide_pictures;
    }
}

/// Size of the window when it is not maximized: three quarters of the
/// monitor.
fn window_size(monitor: PhysicalSize<u32>) -> PhysicalSize<u32> {
    PhysicalSize::new(monitor.width * 3 / 4, monitor.height * 3 / 4)
}

/// `skin_sweat` values (display.ini, F1 > Display > Skin sweat).
pub const SWEAT_LEVELS: [&str; 3] = ["off", "light", "heavy"];

/// Blood on skin level to the renderer's 0..1 (same steps as sweat).
pub fn blood_amount(level: u8) -> f32 {
    [0.0, 0.6, 1.0][level.min(2) as usize]
}

/// Skin sweat level to the renderer's 0..1.
pub fn sweat_amount(level: u8) -> f32 {
    [0.0, 0.5, 1.0][level.min(2) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn octavianus_switches_round_trip() {
        use sor_machine::octavian::Mode;
        let mut d = Display::load(Path::new("no-such-folder-octavian"));
        assert_eq!(d.octavian_mode(), Mode::Play);
        assert!(!d.octavian_cutscenes && d.octavian_recap && d.octavian_coins);
        // The first version's "cutscenes" is skip with cutscenes on.
        d.parse("octavianus_missions = cutscenes\n");
        assert_eq!((d.octavian, d.octavian_cutscenes), (Mode::Skip, true));
        assert_eq!(d.octavian_mode(), Mode::SkipKeepCutscenes);
        d.parse("octavianus_cutscenes = off\noctavianus_recap = off\noctavianus_coins = off\n");
        assert_eq!(d.octavian_mode(), Mode::Skip);
        let dir = std::env::temp_dir().join(format!("sor-oct-ini-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut d2 = Display::load(&dir);
        d2.parse("octavianus_missions = skip\noctavianus_cutscenes = off\noctavianus_recap = off\noctavianus_coins = off\n");
        d2.save();
        let e = Display::load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((e.octavian, e.octavian_cutscenes, e.octavian_recap, e.octavian_coins), (Mode::Skip, false, false, false));
    }

    #[test]
    fn travel_map_round_trips() {
        use sor_machine::travel::Mode;
        let dir = std::env::temp_dir().join(format!("sor-travel-ini-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut d = Display::load(&dir);
        assert_eq!(d.travel_map, Mode::Menu);
        d.parse("travel_map = original\n");
        assert_eq!(d.travel_map, Mode::Original);
        d.save();
        let e = Display::load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(e.travel_map, Mode::Original);
        assert!(e.travel_anywhere);
        let mut f = Display::load(&std::env::temp_dir());
        f.parse("travel_anywhere = off\n");
        assert!(!f.travel_anywhere);
        assert_eq!(f.minimap, crate::minimap::Mode::Off);
        f.parse("minimap = stealth\nminimap_size = large\nminimap_range = near\n");
        assert_eq!(f.guard_sight, sor_machine::guard_sight::Level::Original);
        assert!(f.people_detail);
        f.parse("people_detail = original\n");
        assert!(!f.people_detail);
        f.parse("guard_sight = short\n");
        assert_eq!(f.guard_sight, sor_machine::guard_sight::Level::Short);
        assert!(f.guard_notice);
        f.parse("guard_notice = instant\n");
        assert!(!f.guard_notice);
        assert!(f.guard_alarm);
        f.parse("guard_alarm = all\n");
        assert!(!f.guard_alarm);
        assert!(f.drop_prompt);
        f.parse("drop_prompt = off\n");
        assert!(!f.drop_prompt);
        assert_eq!((f.minimap, f.minimap_size, f.minimap_range), (crate::minimap::Mode::Stealth, 2, 0));
    }

    #[test]
    fn reflections_and_occlusion_round_trip() {
        let dir = std::env::temp_dir().join(format!("sor-rtfx-ini-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut d = Display::load(&dir);
        assert_eq!((d.reflections, d.ambient_occlusion), (0, 0), "auto by default");
        d.parse("reflections = screen
ambient_occlusion = ray-traced
");
        assert_eq!((d.reflections, d.ambient_occlusion), (2, 3));
        d.parse("reflections = bogus
");
        assert_eq!(d.reflections, 2, "unknown values keep the old one");
        d.save();
        let e = Display::load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((e.reflections, e.ambient_occlusion), (2, 3));
    }

    #[test]
    fn imported_character_models_round_trip() {
        let dir = std::env::temp_dir().join(format!("sor-look-ini-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut d = Display::load(&dir);
        d.parse("agrippa = knight\noctavianus = vrm-girl\nlook_ch05 = soldier\nlook_g01_01 = original\n");
        assert_eq!(d.agrippa_model, "knight");
        assert_eq!(d.octavianus_model, "vrm-girl");
        assert_eq!(d.character_models.get("ch05").map(String::as_str), Some("soldier"));
        assert!(!d.character_models.contains_key("g01_01"));
        d.save();
        let e = Display::load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((e.agrippa_model.as_str(), e.octavianus_model.as_str()), ("knight", "vrm-girl"));
        assert_eq!(e.character_models, d.character_models);
    }

    #[test]
    fn texture_set_round_trips() {
        let dir = std::env::temp_dir().join(format!("sor-tex-ini-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut d = Display::load(&dir);
        assert_eq!(d.textures, 2, "remastered (falling back to enhanced) by default");
        d.parse("textures = enhanced\n");
        assert_eq!(d.textures, 1);
        d.save();
        let e = Display::load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(e.textures, 1);
        let mut o = e;
        o.parse("sky = blend\n");
        assert_eq!(o.sky, sor_render::SKY_MODERN, "an old choice of a new sky");
        o.parse("sky = off\n");
        assert_eq!(o.sky, 0);
        o.parse("sky = modern\n");
        assert_eq!(o.sky, sor_render::SKY_MODERN);
        assert!(o.texture_edges, "edges repaired by default");
        std::fs::create_dir_all(&dir).unwrap();
        o.parse("texture_edges = original\n");
        o.save();
        // The seams were a PS2 fault: an old "original" no longer brings them back.
        assert!(Display::load(&dir).texture_edges);
        let _ = std::fs::remove_dir_all(&dir);
        o.texture_edges = true;
        o.apply_preset(FxPreset::Original);
        assert_eq!((o.textures, o.sky, o.texture_edges), (0, 0, true));
    }

    #[test]
    fn game_fx_switches_round_trip() {
        let mut d = Display::load(Path::new("no-such-folder-game-fx"));
        assert!(d.game_fx.iter().all(|&on| !on));
        assert_eq!(d.preset(), FxPreset::Clean);
        d.parse("effects_preset = custom\nglare = off\ngamma_curve = false\nmist = on\n");
        let at = |k: &str| GAME_FX.iter().position(|g| g.key == k).unwrap();
        assert!(!d.game_fx[at("glare")]);
        assert!(!d.game_fx[at("gamma_curve")]);
        assert!(d.game_fx[at("mist")]);
        let h = sor_machine::screen_fx::Handle::new();
        d.apply_game_fx(&h);
        use sor_machine::screen_fx::Kind;
        assert!(h.is_off(Kind::StarGlare) && h.is_off(Kind::LightGlare) && h.is_off(Kind::GammaCorrect));
        assert!(!h.is_off(Kind::ProceduralMist) && !h.is_off(Kind::DepthOfField));
    }

    /// Every preset, and an old file with the row switched off, leaves the
    /// game's water in.
    #[test]
    fn no_setup_removes_the_water() {
        let h = sor_machine::screen_fx::Handle::new();
        for p in [FxPreset::Clean, FxPreset::Original, FxPreset::Modern, FxPreset::Remake] {
            let mut d = Display::load(Path::new("no-such-folder-water"));
            d.apply_preset(p);
            d.parse(&format!("effects_format = 2\neffects_preset = {}\nwater_ripples = off\n", p.name()));
            d.apply_game_fx(&h);
            assert!(!h.is_off(sor_machine::screen_fx::Kind::Water), "{p:?}");
            assert_eq!(d.preset(), p);
        }
    }

    #[test]
    fn presets_set_every_switch() {
        let mut d = Display::load(Path::new("no-such-folder-presets"));
        assert_eq!(d.preset(), FxPreset::Clean);
        d.apply_preset(FxPreset::Original);
        assert_eq!(d.preset(), FxPreset::Original);
        assert!(d.effects.iter().all(|&m| m == EffectMode::Original) && d.game_fx.iter().all(|&on| on));
        d.apply_preset(FxPreset::Modern);
        assert_eq!(d.preset(), FxPreset::Modern);
        assert_eq!(d.effect(Effect::Bloom), EffectMode::Modern);
        assert_eq!(d.effect(Effect::Afterimage), EffectMode::Off);
        d.set_effect(Effect::FilmGrain, EffectMode::Off);
        assert_eq!(d.preset(), FxPreset::Custom);
        // Remake: none of the game's full-screen filters, only its local
        // distortion (heat shimmer).
        d.apply_preset(FxPreset::Remake);
        assert_eq!(d.preset(), FxPreset::Remake);
        assert!(d.effects.iter().all(|&m| m == EffectMode::Off));
        let on: Vec<&str> = GAME_FX.iter().zip(d.game_fx).filter(|x| x.1).map(|x| x.0.key).collect();
        assert_eq!(on, ["heat_shimmer"]);
        let mut back = Display::load(Path::new("no-such-folder-presets"));
        back.parse("effects_format = 2\neffects_preset = remake\nheat_shimmer = on\n");
        assert_eq!(back.preset(), FxPreset::Remake);
        // Old files: every effect off and the game switches on = Clean.
        let mut d = Display::load(Path::new("no-such-folder-presets"));
        d.parse("effects_format = 2\nbloom = off\nglare = on\nmist = on\n");
        assert_eq!(d.preset(), FxPreset::Clean);
        let mut d = Display::load(Path::new("no-such-folder-presets"));
        d.parse("effects_format = 2\neffects_preset = custom\nglare = on\n");
        assert_eq!(d.preset(), FxPreset::Custom);
    }

    #[test]
    fn effect_modes_need_the_new_format() {
        let mut d = Display::load(Path::new("no-such-folder-effects"));
        d.parse("bloom = on\nafterimage = original\n");
        assert_eq!(d.effect(Effect::Bloom), EffectMode::Off);
        d.parse("effects_format = 2\nbloom = modern\nafterimage = original\n");
        assert_eq!(d.effect(Effect::Bloom), EffectMode::Modern);
        assert_eq!(d.effect(Effect::Afterimage), EffectMode::Original);
        assert_eq!(d.effect(Effect::FilmGrain), EffectMode::Off);
        d.parse("bloom_strength = 1.5\nfilm_grain_strength = 9\n");
        assert_eq!(d.effect_strength(Effect::Bloom), 1.5);
        assert_eq!(d.effect_strength(Effect::FilmGrain), 2.0);
        assert_eq!(d.effect_strength(Effect::Afterimage), 1.0);
        // `haze` is the effect now; the old dust switch's true / false is
        // passed over.
        d.parse("effects_format = 2\nhaze = true\n");
        assert_eq!(d.effect(Effect::Haze), EffectMode::Off);
        d.parse("effects_format = 2\nhaze = original\ndust_layers = false\n");
        assert_eq!(d.effect(Effect::Haze), EffectMode::Original);
    }

    #[test]
    fn save_choice_round_trips() {
        let s = SaveChoice::parse("");
        assert_eq!(s.folder, SaveFolder::Portable);
        assert_eq!(s.backups, 10);
        let s = SaveChoice::parse("folder = user\nbackups = 0\n");
        assert_eq!((s.folder.clone(), s.backups), (SaveFolder::User, 0));
        assert_eq!(SaveChoice::parse(&s.to_ini()), s);
        let s = SaveChoice::parse("folder = D:\\Games\\SoR saves  # mine\n");
        assert_eq!(s.folder, SaveFolder::Path(PathBuf::from("D:\\Games\\SoR saves")));
        assert_eq!(SaveChoice::parse(&s.to_ini()), s);
    }

    #[test]
    fn usual_sizes_keep_the_screens_shape() {
        assert_eq!(usual_sizes((1280, 800)), [(1280, 800), (1152, 720), (960, 600)]);
        assert_eq!(usual_sizes((1920, 1080))[..2], [(1920, 1080), (1600, 900)]);
    }

    #[test]
    fn parses_settings() {
        let mut d = Display {
            mode: Mode::Borderless,
            saved_mode: None,
            resolution: None,
            widescreen: true,
            aspect: Aspect::Auto,
            hud: Hud::Edges,
            stretch_2d: false,
            fov: 100,
            cutscenes_43: false,
            cutscenes_fill: true,
            fill_menus: true,
            wide_pictures: true,
            title_modern: true,
            pause_modern: true,
            crisp_text: true,
            button_icons: true,
            item_pictures: true,
            message_words: true,
            hud_native: true,
            hud_pc: true,
            hud_modern: true,
            tex_store: true,
            tex_table: true,
            perf: crate::perf_overlay::Level::Off,
            frame_graph: false,
            fps_cap: 0,
            vsync: VSync::Off,
            inbetween: true,
            keep_speed: true,
            even_pace: false,
            live_step: false,
            free_frames: true,
            pc_frame: true,
            ray_tracing: 0,
            rt_full: false,
            path_tracing: false,
            dyn_lights: 1,
            reflections: 0,
            ambient_occlusion: 0,
            fire_flicker: true,
            fire_embers: true,
            stable_lighting: true,
            lamp_bright: 100,
            new_lights: true,
            fire_area: true,
            dyn_shadows_full: false,
            ray_reconstruction: true,
            radiance_cache: true,
            blue_noise: true,
            opacity_micromaps: true,
            reflection_reuse: true,
            bounce_half: true,
            skin_sss: 1,
            anti_aliasing: sor_render::AntiAliasing::Off,
            frame_gen: sor_framegen::Mode::Off,
            upscaling: sor_render::UpscaleQuality::Native,
            sharpening: 50,
            parallax: 0,
            tone_mapping: 0,
            auto_exposure: true,
            fog: 0,
            motion_blur: 0,
            lens_glare: 0,
            chromatic: 0,
            vignette: 0,
            depth_of_field: 0,
            focus_blur: false,
            mist: false,
            hdr: sor_render::HdrOut::Off,
            hdr_paper: 200,
            hdr_peak: 0,
            bodies: 0,
            cloth: true,
            crowd: true,
            street_crowd: true,
            foliage: true,
            relief: false,
            full_font: true,
            octavian: sor_machine::octavian::Mode::Play,
            octavian_cutscenes: false,
            octavian_recap: true,
            octavian_coins: true,
            travel_map: sor_machine::travel::Mode::Menu,
            travel_anywhere: true,
            minimap: crate::minimap::Mode::Off,
            minimap_size: 1,
            minimap_range: 1,
            guard_sight: sor_machine::guard_sight::Level::Original,
            guard_notice: true,
            guard_alarm: true,
            drop_prompt: true,
            draw_distance: 100,
            people_detail: true,
            shadow_merge: false,
            meshlets: true,
            texture_compression: true,
            crowd_rt: sor_native::rt::game::CROWD_RT_FULL,

            textures: 2,
            texture_edges: true,

            sky: 0,
            blood_pools: 256,
            blood_decals: true,
            smoke_realistic: true,
            materials: false,
            hd_models: false,
            octavianus_female: false,
            agrippa_model: String::new(),
            octavianus_model: String::new(),
            character_models: std::collections::BTreeMap::new(),
            eye_gloss: false,
            sweat: 0,
            skin_blood: 0,
            strand_hair: false,
            world: Default::default(),
            hd_movies: true,
            language: Language::English,
            sixty_hz: true,
            delta_time: false,
            fast_transitions: true,
            seamless_travel: true,
            instant_fades: true,
            fast_decompress: true,
            pack_background: true,
            skip_logos: true,
            skip_intro: false,
            loading_facts: true,
            effects: Default::default(),
            effect_strength: [1.0; Effect::ALL.len()],
            game_fx: [false; GAME_FX.len()],
            saves: SaveChoice::default(),
            modern: crate::modern::Modern::default(),
            cheats: crate::cheats::Cheats::default(),
            difficulty: crate::difficulty::DiffSettings::load(Path::new("no-such-folder")),
            startup: Default::default(),
            path: PathBuf::new(),
        };
        d.parse("mode = Fullscreen # exclusive\nresolution = 2560x1440\nwidescreen = false\n");
        assert_eq!(d.mode, Mode::Fullscreen);
        assert_eq!(d.resolution, Some((2560, 1440)));
        assert!(!d.widescreen);
        d.parse("text = original\n");
        assert!(!d.crisp_text);
        d.parse("text = crisp\n");
        assert!(d.crisp_text);
        d.parse("button_icons = original\n");
        assert!(!d.button_icons);
        d.parse("button_icons = device\n");
        assert!(d.button_icons);
        d.parse("item_pictures = original\n");
        assert!(!d.item_pictures);
        d.parse("item_pictures = sharp\n");
        assert!(d.item_pictures);
        d.parse("message_words = original\n");
        assert!(!d.message_words);
        d.parse("show_fps = true\n");
        assert_eq!(d.perf, crate::perf_overlay::Level::Compact);
        d.parse("performance = full\nframe_graph = on\n");
        assert_eq!(d.perf, crate::perf_overlay::Level::Full);
        assert!(d.frame_graph);
        d.parse("fps_cap = 240\nvsync = fast\n");
        assert_eq!((d.fps_cap, d.vsync), (240, VSync::Fast));
        d.parse("fps_cap = 5000\nvsync = off\n");
        assert_eq!((d.fps_cap, d.vsync), (FPS_CAP_MAX, VSync::Off));
        d.parse("fps_cap = off\n");
        assert_eq!(d.fps_cap, 0);
        d.parse("inbetween_frames = off\n");
        assert!(!d.inbetween);
        assert!(d.free_frames);
        d.parse("frame_timing = fit\n");
        assert!(!d.free_frames);
        d.parse("language = german\nrefresh = 50\n");
        assert_eq!(d.language, Language::German);
        assert!(!d.sixty_hz);
        d.parse("mode = windowed\nresolution = desktop\n");
        assert_eq!(d.mode, Mode::Windowed);
        assert_eq!(d.resolution, None);
        assert_eq!(Mode::Windowed.next(), Mode::Fullscreen);
        d.parse("aspect = 21:9\nhud = 16:9\nfov = 115\ncutscenes = 4:3\nstretch_2d = true\n");
        assert_eq!(d.aspect, Aspect::Ratio(21, 9));
        assert_eq!(d.hud, Hud::Wide);
        assert_eq!(d.fov, 115);
        assert!(d.cutscenes_43 && d.stretch_2d);
        d.parse("cutscenes = bars\n");
        assert!(!d.cutscenes_43 && !d.cutscenes_fill);
        d.parse("cutscenes = wide\n");
        assert!(!d.cutscenes_43 && !d.cutscenes_fill);
        d.parse("cutscenes = fill\n");
        assert!(!d.cutscenes_43 && d.cutscenes_fill);
        assert!(d.fill_menus);
        d.parse("menus = 4:3\n");
        assert!(!d.fill_menus);
        assert!(d.wide_pictures);
        d.parse("pictures = original\n");
        assert!(!d.wide_pictures);
        d.parse("renderer = native\ngraphics_api = vulkan\nnative_systems = all\ndebug_tools = on\nrender_stats = off\n");
        assert_eq!(d.startup.renderer, crate::startup::Renderer::Native);
        assert_eq!(d.startup.api, crate::startup::Api::Vulkan);
        assert!(d.startup.native_systems.is_empty() && d.startup.debug_tools);
        assert_eq!(d.startup.render_stats, Some(false));
        // 21:9 follows a 3440x1440 panel; a fixed shape does not.
        assert!((Aspect::Ratio(21, 9).ratio(3440, 1440) - 3440.0 / 1440.0).abs() < 1e-4);
        assert!((Aspect::Ratio(32, 9).ratio(1920, 1080) - 32.0 / 9.0).abs() < 1e-4);
        assert!((Aspect::Auto.ratio(1280, 1024) - 4.0 / 3.0).abs() < 1e-4);
    }
}

/// Draw distance choices in the settings menu, percent.
pub const DRAW_DISTANCES: [u32; 5] = [100, 150, 200, 300, 400];

/// `draw_distance` as display.ini writes it: original or a factor.
pub fn draw_distance_name(pct: u32) -> String {
    if pct == 100 {
        "original".into()
    } else if pct % 100 == 0 {
        format!("{}x", pct / 100)
    } else {
        format!("{}x", pct as f32 / 100.0)
    }
}

/// `crowd_ray_tracing` values, by `Display::crowd_rt`.
pub const CROWD_RT_NAMES: [&str; 3] = ["full", "instanced", "off"];

impl Display {
    /// Hands draw distance and shadow quality to the game and renderer.
    pub fn apply_world(&self) {
        use std::sync::atomic::Ordering::Relaxed;
        sor_sim::ports::draw_distance::DRAW_DISTANCE.store(self.draw_distance.clamp(100, 1600), Relaxed);
        sor_sim::ports::draw_distance::FULL_DETAIL.store(self.people_detail, Relaxed);
        // Character shadows: always cast by the full models with a soft
        // edge at screen resolution, never the PS2's small shadow map (the
        // user dropped the Original choice, Dec 20).
        sor_native::items::SHADOW_QUALITY.store(2, Relaxed);
        sor_native::items::SHADOW_SOFT.store(sor_native::items::SHADOW_SOFT_MODERN, Relaxed);
        sor_native::items::SHADOW_MERGE.store(self.shadow_merge, Relaxed);
        sor_native::items::MESHLETS.store(self.meshlets, Relaxed);
        sor_texcomp::set_on(self.texture_compression);
        sor_native::rt::game::set_crowd_rt(self.crowd_rt);
        sor_native::rt::pt::set_sharc(self.radiance_cache);
        sor_native::rt::pt::set_blue_noise(self.blue_noise);
        sor_native::rt::omm::set_opacity_micromaps(self.opacity_micromaps);
        sor_native::rt::pt::set_spec_reuse(self.reflection_reuse);
        sor_native::rt::pt::set_gi_half(self.bounce_half);
        sor_native::rt::pt::set_skin_sss(self.skin_sss);
        sor_native::rt::relight::set_new_sources(self.new_lights);
        sor_native::rt::game::dynlights::set_fire_area(self.fire_area);
        sor_native::rt::game::dynlights::set_fire_brightness(self.lamp_bright.clamp(25, 200) as f32 / 100.0);
        sor_native::rt::game::dynlights::set_dyn_shadows_full(self.dyn_shadows_full);
        sor_mod::texpack::COLOUR_SET.store(self.textures.min(2), Relaxed);
        sor_mod::texpack::EDGE_FIX.store(self.texture_edges, Relaxed);
        sor_render::set_ground_joins(self.texture_edges);
        sor_mod::texpack::LOOKS.store(self.looks(), Relaxed);
    }

    /// Character looks turned on (`sor_mod::texpack::LOOKS` bits).
    pub fn looks(&self) -> u32 {
        let mut b = 0;
        if self.octavianus_female && self.octavianus_model.is_empty() {
            b |= sor_mod::texpack::LOOK_OCTAVIANUS_FEMALE;
        }
        for id in [&self.agrippa_model, &self.octavianus_model].into_iter().chain(self.character_models.values()) {
            if !id.is_empty() {
                b |= sor_mod::texpack::look_of_mod(id).unwrap_or(0);
            }
        }
        b
    }
    /// The Octavianus hook's mode from the missions row and the cutscenes
    /// switch.
    pub fn octavian_mode(&self) -> sor_machine::octavian::Mode {
        use sor_machine::octavian::Mode;
        match (self.octavian, self.octavian_cutscenes) {
            (Mode::Play, _) => Mode::Play,
            (_, true) => Mode::SkipKeepCutscenes,
            (_, false) => Mode::Skip,
        }
    }

    /// Hands every Octavianus switch to the hook (F1 changes take effect
    /// at once).
    pub fn apply_octavian(&self) {
        sor_machine::guard_sight::global().set(self.guard_sight);
        sor_machine::guard_notice::global().set(self.guard_notice);
        sor_machine::guard_alarm::global().set(self.guard_alarm);
        sor_machine::octavian::set_mode(self.octavian_mode());
        sor_machine::octavian::set_recap(self.octavian_recap);
        sor_machine::octavian::set_coins(self.octavian_coins);
    }

    /// The travel map's mode, to the hook (read at every call).
    pub fn apply_travel(&self) {
        sor_machine::travel::set_mode(self.travel_map);
    }
}
