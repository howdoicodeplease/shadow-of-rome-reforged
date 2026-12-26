//! The PC settings menu: display mode, resolution, picture shape, text,
//! frame counter, key and controller bindings, mouse and stick settings,
//! cutscene skip, language and refresh mode, so nothing needs editing in
//! the ini files.
//!
//! It is drawn by the PC side over the game picture (see `ui`), not by the
//! game, in the Roman style of the rest of the port: Cinzel headings,
//! Belleza text, bronze and gold on a dark panel, a gladius marking the
//! chosen row. It works with the mouse (point and click, drag sliders,
//! wheel to scroll), the keyboard (arrows, Enter, Q / E for tabs, Esc) and
//! a controller (d-pad or stick, A / Cross, B / Circle, bumpers for tabs).
//!
//! F1 opens it at any time; while the game's own title or pause menu is up
//! a "PC Settings" button shows in the corner, and Select / View opens it
//! from a controller. The game waits while it is open. Every change is
//! applied at once where it can be and written to `display.ini` or
//! `controls.ini` straight away.

use std::time::{Duration, Instant};

use gilrs::Button;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use crate::display::{language_index, Aspect, Display, Hud, Mode, SaveFolder, ASPECTS, FOV_MAX, FOV_MIN, LANGUAGES};
use crate::gamepad::{button_label, MenuPad, PadKind, PS2_BUTTONS};
use crate::input::{display_name, Controls, Input, ACTION_LABELS, ACTION_PS2};
use crate::pad::{self, Id as PadId, Kind as PadKind2, PadOptions};
use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};
use sor_render::effects::{Effect, Mode as EffectMode};

/// Keys the PC side keeps for itself; they cannot be bound to the pad.
pub const RESERVED_KEYS: &[KeyCode] = &[KeyCode::F1, KeyCode::F7, KeyCode::F8, KeyCode::F9, KeyCode::F11];

/// The key that opens the menu.
pub const OPEN_KEY: KeyCode = KeyCode::F1;

// Panel size in design units (pixels at 1080p).
const PW: f32 = 1700.0;
const PH: f32 = 960.0;
const ROW_H: f32 = 50.0;
/// Top of the sub-tab row (the groups of the open tab), under the tabs.
const SUB_Y: f32 = 190.0;
/// Height of one line of sub-tabs.
const SUB_LINE: f32 = 34.0;
/// Sub-tab type size: largest, and smallest before splitting into two lines.
const SUB_SIZE: f32 = 19.0;
const SUB_MIN: f32 = 15.0;
/// The smallest sub-tab size at `s` pixels per design unit: on a small
/// screen (a Steam Deck's 1280x800) names go on two lines before their
/// letters get too small to read there (Valve asks for 9 pixels).
fn sub_min(s: f32) -> f32 {
    (13.0 / s.max(0.01)).clamp(SUB_MIN, 20.0)
}
/// Gap between sub-tab names.
const SUB_GAP: f32 = 26.0;

/// Where a tab's list sits: the highlight band, labels, values.
#[derive(Clone, Copy)]
struct Cols {
    band0: f32,
    band1: f32,
    label: f32,
    vx0: f32,
    vx1: f32,
}

/// The keyboard and controller tabs put a picture on the left and the
/// list on the right; the others centre the list.
fn cols(tab: usize) -> Cols {
    if has_picture(tab) {
        Cols { band0: 930.0, band1: PW - 100.0, label: 958.0, vx0: 1262.0, vx1: PW - 124.0 }
    } else {
        let (b0, b1) = (300.0, PW - 300.0);
        Cols { band0: b0, band1: b1, label: b0 + 40.0, vx0: b1 - 540.0, vx1: b1 - 40.0 }
    }
}

fn has_picture(tab: usize) -> bool {
    tab == 1 || tab == 2
}

// The palette of the game's own Options page: sepia parchment, a darker
// inner panel, light text on it, dark ink on the lit row.
/// Bright accent on the dark panel (lit text, frames, sliders).
pub(crate) const GOLD: Rgba = rgb(0xf3e7cd, 1.0);
/// Quiet accent: frames, rules, leader lines.
const GOLD_DIM: Rgba = rgb(0xb49d7e, 1.0);
const PARCH: Rgba = rgb(0xe9dcc2, 1.0);
const MUTED: Rgba = rgb(0xc6b598, 1.0);
const GREY: Rgba = rgb(0x968369, 1.0);
/// The lit row's bar, as in the game.
pub(crate) const RED: Rgba = rgb(0xb5a28a, 1.0);
/// Dark ink: the title, and text on the lit row.
pub(crate) const INK: Rgba = rgb(0x2a1a0d, 1.0);
/// A row's bar.
pub(crate) const BAR: Rgba = rgb(0x7a6652, 0.55);

const TABS: [&str; 8] = ["Display", "Keyboard", "Controller", "Game", "Audio", "Extras", "Cheats", "Advanced"];
/// The order the tabs are shown in (indices into `TABS`): the game's own
/// options first, then picture, sound and controls.
const ORDER: [usize; 8] = [3, 0, 4, 1, 2, 5, ADVANCED_TAB, 6];

/// Where tab `t` (index into `TABS`) is shown.
fn tab_pos(t: usize) -> usize {
    ORDER.iter().position(|&x| x == t).unwrap_or(0)
}
/// The Extras tab (`crate::modern`).
const EXTRAS_TAB: usize = 5;
/// The Audio tab (`crate::audio`).
const AUDIO_TAB: usize = 4;
/// The Cheats tab (`crate::cheats`).
pub const CHEATS_TAB: usize = 6;
/// The Advanced tab: original-behaviour and technical switches few
/// players change (`advanced_group`), moved out of the other tabs.
const ADVANCED_TAB: usize = 7;
/// The search results page (not a tab of its own in the row).
const SEARCH_TAB: usize = 100;

/// The rows the last search found (`SettingsMenu::run_search`), grouped
/// under their tabs' names.
static SEARCH_HITS: std::sync::Mutex<Vec<Item>> = std::sync::Mutex::new(Vec::new());

/// Lower-case words of `s`.
fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.to_lowercase()).collect()
}

/// Edit distance between two short words (for typos).
fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// How well one typed word matches a text's words: a word starting with
/// it, inside one, or one typo away. 0: no match.
fn word_score(tok: &str, ws: &[String], strong: u32) -> u32 {
    if ws.iter().any(|w| w.starts_with(tok)) {
        return strong;
    }
    if tok.len() >= 3 && ws.iter().any(|w| w.contains(tok)) {
        return strong * 2 / 3;
    }
    let slack = match tok.chars().count() {
        0..=3 => 0,
        4..=6 => 1,
        _ => 2,
    };
    if slack > 0
        && ws.iter().any(|w| {
            let wl = w.chars().count();
            let pre: String = w.chars().take(tok.chars().count()).collect();
            (wl + slack >= tok.chars().count()) && (edit_distance(tok, w) <= slack || edit_distance(tok, &pre) <= slack)
        })
    {
        return strong / 2;
    }
    0
}

/// A row's score for a query (0: not a match). Every typed word must
/// match the row's name, its group or tab, its value or its help text;
/// the name counts most.
fn search_score(query: &str, name: &str, place: &str, value: &str, help: &str) -> u32 {
    let (n, p, v, h) = (words(name), words(place), words(value), words(help));
    let toks = words(query);
    if toks.is_empty() {
        return 0;
    }
    let mut total = 0;
    for t in &toks {
        let best = word_score(t, &n, 30).max(word_score(t, &p, 14)).max(word_score(t, &v, 8)).max(word_score(t, &h, 6));
        if best == 0 {
            return 0;
        }
        total += best;
    }
    // The whole query inside the name reads best.
    let (nl, ql) = (name.to_lowercase(), query.trim().to_lowercase());
    if nl.contains(&ql) {
        total += 20;
    }
    if nl.starts_with(&ql) {
        total += 10;
    }
    total
}

/// The game's own Options page, first in the row of tabs when the PC
/// pages are opened from it.
const GAME_TAB: &str = "Game Options";
/// The tab name used while the pause menu is up.
pub const PAUSE_TAB: &str = "Pause Menu";

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Item {
    Header(&'static str),
    /// One-pick setup preset (`SETUPS`): graphics, game and extras at once.
    SetupPreset,
    Mode,
    Resolution,
    Aspect,
    HudArea,
    Shape2d,
    Fov,
    Cutscenes,
    Menus,
    TitleScreen,
    /// The pause menu: drawn by the PC, or the game's own.
    PauseScreen,
    Movies,
    Text,
    /// Button icons of the device in use, or the PS2's (`Display::button_icons`).
    ButtonIcons,
    /// The HUD's weapon and item pictures sharp, or the game's (`Display::item_pictures`).
    ItemPictures,
    /// The messages' words for the device in use, or the PS2's (`Display::message_words`).
    MessageWords,
    /// HUD and menus on their own renderer or the PS2 path (`Display::hud_native`).
    HudRenderer,
    /// Exact (the game's HUD pictures) or Modern (HUD parts drawn by the
    /// PC: the crowd meter) (`Display::hud_modern`).
    HudStyle,
    /// Textures from the PC texture store or PS2 memory (`Display::tex_store`).
    TextureSource,
    Fps,
    /// The frame-time graph (`Display::frame_graph`).
    FpsGraph,
    /// Frame cap slider, 0 (none) to 1000 (`Display::fps_cap`).
    FpsCap,
    /// VSync off / on / fast (`Display::vsync`).
    VSync,
    /// Graphics style, Original / Full Remake (`crate::gfx_preset`).
    GfxPreset,
    /// Full Remake quality, Low..Very High (`crate::gfx_preset`).
    GfxQuality,
    /// Ray tracing preset (`Display::ray_tracing`).
    RayTracing,
    /// Ray tracing style (`Display::rt_full`).
    RayTracingStyle,
    /// Reflections auto / off / screen-space / ray-traced
    /// (`Display::reflections`).
    Reflections,
    /// Ambient occlusion auto / off / screen-space / ray-traced
    /// (`Display::ambient_occlusion`).
    AmbientOcclusion,
    /// Path-traced lighting (`Display::path_tracing`).
    PathTracing,
    /// Dynamic lights off / on / strong (`Display::dyn_lights`).
    DynamicLights,
    /// Fire flicker on/off (`Display::fire_flicker`).
    FireFlicker,
    /// Fire embers on/off (`Display::fire_embers`).
    FireEmbers,
    /// Stable lighting on/off (`Display::stable_lighting`).
    StableLighting,
    /// Lamp and fire brightness, percent (`Display::lamp_bright`).
    LampBrightness,
    /// Light sources new/before (`Display::new_lights`).
    LightSources,
    /// Fire area lights on/off (`Display::fire_area`).
    FireArea,
    /// Dynamic light shadows Fast/Full (`Display::dyn_shadows_full`).
    DynShadows,
    /// DLSS Ray Reconstruction (`Display::ray_reconstruction`).
    RayReconstruction,
    /// Path tracing radiance cache on/off (`Display::radiance_cache`).
    RadianceCache,
    /// Path tracing blue-noise sampling on/off (`Display::blue_noise`).
    BlueNoise,
    /// Opacity micromaps for cut-out models in ray tracing
    /// (`Display::opacity_micromaps`).
    OpacityMicromaps,
    /// Path tracing reflection path reuse (`Display::reflection_reuse`).
    ReflectionReuse,
    /// Path tracing bounce rays per frame (`Display::bounce_half`).
    BounceRays,
    /// Path tracing skin subsurface scattering (`Display::skin_sss`).
    SkinScattering,
    /// Anti-aliasing off / TAA / DLSS / FSR / XeSS / FSR 1 (`Display::anti_aliasing`).
    AntiAliasing,
    /// Upscaler render resolution (`Display::upscaling`).
    Upscaling,
    /// Sharpening after anti-aliasing, 0-100% (`Display::sharpening`).
    Sharpening,
    /// Parallax surfaces off / low / medium / high (`Display::parallax`).
    Parallax,
    /// Material shading on characters on / off (`Display::materials`).
    Materials,
    /// Detailed models on / off (`Display::hd_models`).
    HdModels,
    /// Octavianus look: male (the game's) / female (`Display::octavianus_female`).
    OctavianusLook,
    /// Agrippa drawn as an imported model (`Display::agrippa_model`).
    AgrippaLook,
    /// An enemy or NPC drawn as an imported model: index into
    /// `other_characters()` (`Display::character_models`).
    CharacterLook(u8),
    /// Eye and teeth gloss on / off (`Display::eye_gloss`).
    EyeGloss,
    /// Skin sweat off / light / heavy (`Display::sweat`).
    Sweat,
    /// Blood on skin off / light / heavy (`Display::skin_blood`).
    SkinBlood,
    /// Strand hair on / off (`Display::strand_hair`).
    StrandHair,
    /// Tone mapping off / filmic / ACES (`Display::tone_mapping`).
    ToneMapping,
    /// Auto exposure on / off (`Display::auto_exposure`).
    AutoExposure,
    /// Fog and light shafts off / light / medium / heavy (`Display::fog`).
    Fog,
    /// Motion blur off / low / high (`Display::motion_blur`).
    MotionBlur3d,
    /// Lens glare, chromatic aberration, vignette: off / low / high.
    LensGlare,
    Chromatic,
    Vignette,
    /// Modern depth of field, focus blur, drifting mist.
    LensDof,
    LensFocus,
    DriftingMist,
    /// HDR output off / HDR10 / scRGB (`Display::hdr`).
    Hdr,
    /// HDR paper white, nits (`Display::hdr_paper`).
    HdrBrightness,
    /// Persistent bodies off / cap (`Display::bodies`).
    Bodies,
    /// Cloth physics on/off (`Display::cloth`).
    Cloth,
    /// Detailed crowd on/off (`Display::crowd`).
    DetailedCrowd,
    /// 3D people in street and square crowds on/off (`Display::street_crowd`).
    StreetCrowd,
    /// Crowd in ray tracing: full / instanced / off (`Display::crowd_rt`).
    CrowdRt,
    /// Foliage wind and grass on/off (`Display::foliage`).
    Foliage,
    /// Real 3D walls and ground on/off (`Display::relief`).
    Relief,
    /// Letters PC wording may use: whole font / list only (`Display::full_font`).
    FullFont,
    /// Detailed people at any distance (`Display::people_detail`).
    PeopleDetail,
    /// Draw distance / model detail (`Display::draw_distance`).
    DrawDistance,
    /// Shadow overlap merge / original (`Display::shadow_merge`).
    ShadowOverlap,
    /// Upscaled texture set (`Display::textures`).
    Textures,
    /// Texture edge repair (`Display::texture_edges`).
    TextureEdges,
    /// The game's painted skies or the modern one (`Display::sky`).
    Sky,
    /// Blood pools kept on the ground (`Display::blood_pools`).
    BloodPools,
    /// Blood on the ground realistic / original (`Display::blood_decals`).
    BloodLook,
    /// Smoke over fires realistic / original (`Display::smoke_realistic`).
    SmokeLook,
    /// Sand footprints on / off (`Display::world.footprints`).
    Footprints,
    /// Dust puffs on / off (`Display::world.dust`).
    Dust,
    /// Wet surfaces off / damp / puddles / rain (`Display::world.wet`).
    WetSurfaces,
    /// Volumetric light off / light / medium / heavy (`Display::world.volume`).
    VolumetricLight,
    /// Cloud shadows on / off (`Display::world.cloud_shadows`).
    CloudShadows,
    /// In-between frames on / off (`Display::inbetween`).
    Inbetween,
    /// In-between frames drawn free or fitted (`Display::free_frames`).
    FrameTiming,
    /// Game stays at 60 when the GPU is behind (`Display::keep_speed`).
    KeepSpeed,
    /// Game pictures shown evenly on the game's clock (`Display::even_pace`).
    EvenPace,
    /// Pictures between the game's steps from the game's own code (`Display::live_step`).
    GameStep,
    /// DLSS frame generation off / 2x / 3x / 4x (`Display::frame_gen`).
    FrameGen,
    /// 3D drawn the PC way or the original way (`Display::pc_frame`).
    Renderer3d,
    /// Meshlet culling on/off (`Display::meshlets`).
    Meshlets,
    /// Texture packs BC7-compressed in video memory (`Display::texture_compression`).
    TextureCompression,
    Sensitivity,
    InvertY,
    OrbitCamera,
    LockMode,
    LockMarker,
    LockSize,
    LockHealth,
    Coop,
    CoopTitle,
    CoopKills,
    CoopColours,
    CoopTags,
    CoopCamera,
    OnlineHost,
    OnlineAddress,
    OnlineJoin,
    OnlineName,
    OnlinePort,
    OnlineRouter,
    OnlineLeave,
    CrouchMode,
    MouseCamera,
    Key(usize),
    ResetKeys,
    Confirm,
    /// A row of the controller options (`crate::pad`).
    PadRow(PadId),
    Pad(usize),
    ResetPad,
    Skip,
    /// Octavianus's missions: play or skip (`Display::octavian`).
    Octavianus,
    /// Skipped missions: cutscenes, recap card, Fortune Coins
    /// (`Display::octavian_cutscenes` / `_recap` / `_coins`).
    OctCutscenes,
    OctRecap,
    OctCoins,
    /// What drops the thing in Octavianus's hand, on screen (`Display::drop_prompt`).
    DropPrompt,
    /// How far and wide the stealth guards see (`Display::guard_sight`).
    GuardSight,
    /// They take about a second to be sure (`Display::guard_notice`).
    GuardNotice,
    /// The others hear of it from a shout (`Display::guard_alarm`).
    GuardAlarm,
    /// The area travel map: pop-up menu or original (`Display::travel_map`).
    TravelMap,
    /// The travel map anywhere outdoors in the hub (`Display::travel_anywhere`).
    TravelHub,
    /// The mini map with the guards' fields of view (`Display::minimap`),
    /// its size and zoom.
    MiniMap,
    MiniMapSize,
    MiniMapRange,
    Language,
    Hz,
    /// Delta time (`Display::delta_time`).
    Delta,
    /// Fast area transitions (`Display::fast_transitions`).
    FastTransitions,
    /// Seamless area travel (`Display::seamless_travel`).
    SeamlessTravel,
    /// Instant screen fades (`Display::instant_fades`).
    InstantFades,
    /// Fast decompression (`Display::fast_decompress`).
    FastDecompress,
    /// Texture packs read in the background (`Display::pack_background`).
    PackLoading,
    /// Skip the warning and logo / the opening movie at start.
    SkipLogos,
    SkipIntro,
    /// Pictures and facts about Rome on loading screens
    /// (`Display::loading_facts`).
    LoadingFacts,
    /// What draws the game, the graphics API and the debug tools, from the
    /// next start (`Display::startup`, see `crate::startup`).
    GfxRenderer,
    GfxApi,
    DebugTools,
    /// One of the game's full-screen effects (index into `Effect::ALL`).
    Effect(usize),
    /// That effect's strength slider.
    Strength(usize),
    /// One of the game's other screen effects (index into `GAME_FX`).
    GameFx(usize),
    /// The effects preset (Clean, Original, Modern; Custom when changed).
    FxPreset,
    SaveFolder,
    Browse,
    Backups,
    /// More than ten saves (`SaveChoice::more_saves`).
    MoreSaves,
    /// The game's "do not switch off" boxes (`SaveChoice::card_messages`).
    CardMessages,
    OpenSaves,
    /// Modding: export every texture and model (`crate::asset_export`),
    /// and open the folder they go to.
    ExportAssets,
    OpenExport,
    /// Modding: who an imported model replaces, the import itself, the mod
    /// to pack and the pack button (`crate::char_import`).
    ImportAs,
    ImportModel,
    PackPick,
    PackMod,
    /// Difficulty: the PC levels on / off, then the Custom level.
    ExtraLevels,
    CustomBase,
    CustomAi,
    Taken,
    Dealt,
    Health,
    Crowd,
    Weapons,
    Healing,
    /// Custom: enemies per fight (`sor_machine::enemies`).
    Enemies,
    /// A row of the extras (`crate::modern`, `extras.ini`).
    ExRow(crate::modern::Id),
    /// A row of the Cheats tab (`crate::cheats`).
    CheatRow(crate::cheats::Id),
    /// A lifetime stat (below `crate::achievements::stat_rows().len()`)
    /// or an achievement (after them); read only.
    StatRow(usize),
    /// Audio: the output device (`crate::audio`, `audio.ini`).
    AudioDevice,
    /// Audio: a volume slider (index into `crate::audio::BUSES`).
    Volume(usize),
    /// Audio: the arena crowd on the controller speaker, and its volume.
    PadSpeaker,
    SpeakerVolume,
    /// Audio: positional effects off, HRTF (headphones) or speakers.
    Audio3d,
    /// Smooth sound (`AudioOptions::smooth`).
    SmoothSound,
    Reverb,
    /// Music timing: real time / game ticks (`AudioOptions::rt_music`).
    MusicTiming,
    /// The game's own options (`crate::game_options`): subtitles,
    /// tutorial messages, violence, blood.
    GameSubtitles,
    GameTutorial,
    GameViolence,
    GameBlood,
    /// The game's camera options: up/down and left/right reverse, auto
    /// camera; and Auto Lock.
    CamUd,
    CamLr,
    AutoCamera,
    AutoLock,
    /// Whose controls the keyboard and controller pages show and change:
    /// Agrippa, Octavianus or the chariot.
    Character,
    /// The game's Options screen: the PC settings in its place, or the
    /// original screen (`Controls::original_options`).
    OptionsScreen,
}

/// The Custom level's percentage sliders.
const PERCENTS: [Item; 6] = [Item::Taken, Item::Dealt, Item::Health, Item::Crowd, Item::Weapons, Item::Healing];

/// The rows of tab `tab`, sorted into their groups (`regroup`).
fn items(tab: usize) -> Vec<Item> {
    if tab == SEARCH_TAB {
        return SEARCH_HITS.lock().map(|v| v.clone()).unwrap_or_default();
    }
    if tab == ADVANCED_TAB {
        return advanced_items();
    }
    let v: Vec<Item> = regroup(tab, base_items(tab)).into_iter().filter(|&x| advanced_group(x).is_none()).collect();
    drop_empty_groups(v)
}

/// The Advanced tab's group for a row that lives there (None: the row
/// stays on its own tab). These are the switches back to the PS2's own
/// behaviour that few players turn on again, and technical renderer
/// switches; each keeps its modern choice as the default. A NEW ROW that
/// only exists for purists or for testing belongs here too.
fn advanced_group(item: Item) -> Option<&'static str> {
    use Item::*;
    Some(match item {
        SeamlessTravel | InstantFades | FastTransitions | FastDecompress | SkipLogos | CardMessages => "Loading",
        Skip | MoreSaves => "Cutscenes and saves",
        Confirm | OptionsScreen | Text | ButtonIcons | ItemPictures | MessageWords | Shape2d | TitleScreen | PauseScreen | Menus | Movies | HudStyle => "Menus and screens",
        Hz | Delta => "Game speed",
        GfxRenderer | GfxApi | HudRenderer | TextureSource | Renderer3d | Meshlets | TextureCompression | DebugTools => "Renderer",
        StableLighting | DynShadows | OpacityMicromaps => "Ray tracing tuning",
        FullFont | Reverb | MusicTiming => "Look and sound",
        _ => return None,
    })
}

/// Advanced tab groups, in the order shown.
const ADVANCED_GROUPS: &[&str] = &["Loading", "Cutscenes and saves", "Menus and screens", "Game speed", "Renderer", "Ray tracing tuning", "Look and sound"];

/// The Advanced tab: the rows `advanced_group` takes from the Game,
/// Display, Extras and Audio tabs, in their groups.
fn advanced_items() -> Vec<Item> {
    let mut groups: Vec<(&str, Vec<Item>)> = ADVANCED_GROUPS.iter().map(|&g| (g, Vec::new())).collect();
    for tab in [3, 0, EXTRAS_TAB, AUDIO_TAB] {
        for it in regroup(tab, base_items(tab)) {
            if let Some(g) = advanced_group(it) {
                if let Some(x) = groups.iter_mut().find(|x| x.0 == g) {
                    if !x.1.contains(&it) {
                        x.1.push(it);
                    }
                }
            }
        }
    }
    groups.into_iter().filter(|g| !g.1.is_empty()).flat_map(|(g, rows)| std::iter::once(Item::Header(g)).chain(rows)).collect()
}

/// Drops headers with no rows under them.
fn drop_empty_groups(v: Vec<Item>) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::with_capacity(v.len());
    for it in v {
        if matches!(it, Item::Header(_)) && matches!(out.last(), Some(Item::Header(_))) {
            out.pop();
        }
        out.push(it);
    }
    if matches!(out.last(), Some(Item::Header(_))) {
        out.pop();
    }
    out
}

/// Display tab groups, in the order shown.
const DISPLAY_GROUPS: &[&str] = &[
    "Graphics preset",
    "Screen",
    "Frame rate",
    "Renderer",
    "Anti-aliasing",
    "Ray tracing",
    "Fire and lights",
    "Path tracing",
    "Materials",
    "Characters",
    "Light and colour",
    "Atmosphere",
    "Camera",
    "World",
    "Effects",
    "Game effects",
];

/// Game tab groups, in the order shown.
const GAME_GROUPS: &[&str] = &[
    "Quick setup",
    "Game options",
    "Menus",
    "Story",
    "Maps",
    "Loading",
    "Region and speed",
    "Difficulty",
    "Custom difficulty",
    "Renderer",
    "Saves",
    "Modding",
];

/// The group a row belongs in on its tab; None keeps it under the header
/// it was listed under (so rows added later land somewhere sensible).
fn group_of(tab: usize, item: Item) -> Option<&'static str> {
    use Item::*;
    match tab {
        0 => Some(match item {
            Mode | Resolution | Aspect | HudArea | Shape2d | Fov | Cutscenes | Menus | TitleScreen | PauseScreen | Movies | Text | ButtonIcons | ItemPictures | MessageWords => "Screen",
            Fps | FpsGraph | FpsCap | VSync | Inbetween | FrameTiming | KeepSpeed | EvenPace | GameStep | FrameGen => "Frame rate",
            HudRenderer | HudStyle | TextureSource | Renderer3d | Meshlets | TextureCompression => "Renderer",
            SetupPreset | GfxPreset | GfxQuality => "Graphics preset",
            AntiAliasing | Upscaling | Sharpening => "Anti-aliasing",
            RayTracing | Reflections | AmbientOcclusion | RayTracingStyle | OpacityMicromaps => "Ray tracing",
            DynamicLights | DynShadows | FireFlicker | FireEmbers | LightSources | FireArea | LampBrightness => "Fire and lights",
            PathTracing | RayReconstruction | RadianceCache | BlueNoise | ReflectionReuse | BounceRays | SkinScattering => "Path tracing",
            Parallax | Relief | Materials | EyeGloss | Sweat | SkinBlood | StrandHair => "Materials",
            HdModels | AgrippaLook | OctavianusLook | CharacterLook(_) | Cloth | DetailedCrowd | StreetCrowd | CrowdRt | Bodies => "Characters",
            ToneMapping | AutoExposure | Hdr | HdrBrightness => "Light and colour",
            Fog | Sky | VolumetricLight | CloudShadows | DriftingMist => "Atmosphere",
            MotionBlur3d | LensDof | LensFocus | LensGlare | Chromatic | Vignette => "Camera",
            Textures | TextureEdges | DrawDistance | PeopleDetail | ShadowOverlap | BloodPools | BloodLook | SmokeLook | Footprints | Dust | WetSurfaces | Foliage => "World",
            FxPreset | FullFont | Effect(_) | Strength(_) => "Effects",
            GameFx(_) => "Game effects",
            _ => return None,
        }),
        3 => Some(match item {
            SetupPreset => "Quick setup",
            Skip | Octavianus | OctCutscenes | OctRecap | OctCoins | GuardSight | GuardNotice | GuardAlarm | DropPrompt => "Story",
            TravelMap | TravelHub | MiniMap | MiniMapSize | MiniMapRange => "Maps",
            SeamlessTravel | InstantFades | FastTransitions | FastDecompress | PackLoading | SkipLogos | SkipIntro | LoadingFacts => "Loading",
            Language | Hz | Delta => "Region and speed",
            _ => return None,
        }),
        _ => None,
    }
}

/// Sorts a tab's rows into groups: each row goes to `group_of`'s group
/// (or stays under its header), groups in the tab's order, then any
/// other headers in the order they came. Rows keep their order inside a
/// group; empty groups are left out.
fn regroup(tab: usize, raw: Vec<Item>) -> Vec<Item> {
    let order: &[&str] = match tab {
        0 => DISPLAY_GROUPS,
        3 => GAME_GROUPS,
        _ => &[],
    };
    let mut groups: Vec<(&'static str, Vec<Item>)> = order.iter().map(|&g| (g, Vec::new())).collect();
    let mut cur: &'static str = "";
    for it in raw {
        if let Item::Header(h) = it {
            cur = h;
            if !groups.iter().any(|g| g.0 == h) {
                groups.push((h, Vec::new()));
            }
            continue;
        }
        let g = group_of(tab, it).unwrap_or(cur);
        match groups.iter_mut().find(|x| x.0 == g) {
            Some(x) => x.1.push(it),
            None => groups.push((g, vec![it])),
        }
    }
    let mut v = Vec::new();
    for (g, rows) in groups {
        if rows.is_empty() {
            continue;
        }
        if !g.is_empty() {
            v.push(Item::Header(g));
        }
        v.extend(rows);
    }
    v
}

/// The groups of a list: (header's index, name).
fn groups(list: &[Item]) -> Vec<(usize, &'static str)> {
    list.iter().enumerate().filter_map(|(i, x)| if let Item::Header(h) = x { Some((i, *h)) } else { None }).collect()
}

/// The short name a group goes by on the sub-tab row.
fn group_short(name: &str) -> &str {
    match name {
        "Graphics preset" => "Preset",
        "Quick setup" => "Setup",
        "Light and colour" => "Colour",
        "Fire and lights" => "Fire",
        "Movement and camera" => "Movement",
        "Lock-on and crouch" => "Lock-on",
        "Triggers and buttons" => "Triggers",
        "Vibration and haptics" => "Haptics",
        "Gyro aim" => "Gyro",
        "Comfort and accessibility" => "Comfort",
        "HUD and crosshair" => "HUD",
        "Achievements and stats" => "Stats",
        "Chapter select" => "Chapters",
        "VR headset" => "VR",
        "Custom difficulty" => "Custom",
        "Region and speed" => "Region",
        "Game options" => "Options",
        "Controller speaker" => "Speaker",
        "Local co-op" => "Co-op",
        "Game effects" => "Game FX",
        n => n,
    }
}

/// Rows that show Off while the setting they need is off.
const SHOWS_OFF: &[Item] = &[
    Item::DynamicLights,
    Item::OpacityMicromaps,
    Item::RayReconstruction,
    Item::RadianceCache,
    Item::BlueNoise,
    Item::ReflectionReuse,
    Item::SkinScattering,
    Item::LightSources,
    Item::FireArea,
    Item::DynShadows,
    Item::FireFlicker,
    Item::EyeGloss,
    Item::Sweat,
    Item::SkinBlood,
    Item::StrandHair,
    Item::AutoExposure,
    Item::CrowdRt,
    Item::TravelHub,
    Item::CoopKills,
    Item::CoopTags,
];

/// The setting a row needs on, when that is off: the row is greyed out,
/// cannot be changed and (`SHOWS_OFF`) reads Off until it is on. Its own
/// saved choice is kept and comes back when the setting it needs is on.
fn needs(item: Item, ctx: &Ctx) -> Option<&'static str> {
    use Item::*;
    let d = &*ctx.display;
    let c = &*ctx.controls;
    let rt = d.ray_tracing > 0;
    let pt = d.path_tracing;
    match item {
        RayTracingStyle | DynamicLights if !rt => Some("Ray tracing"),
        OpacityMicromaps if !rt && !pt => Some("Ray tracing or Path tracing"),
        LightSources if !pt && !rt => Some("Ray tracing or Path tracing"),
        SkinScattering if !pt && !rt => Some("Ray tracing or Path tracing"),
        RayReconstruction | RadianceCache | BlueNoise | ReflectionReuse | BounceRays | FireArea if !pt => Some("Path tracing"),
        FireFlicker if (d.dyn_lights == 0 || !rt) && !pt => Some("Dynamic lights or Path tracing"),
        DynShadows | LampBrightness if d.dyn_lights == 0 || !rt => Some("Dynamic lights"),
        EyeGloss | Sweat | SkinBlood | StrandHair if !d.materials => Some("Material shading"),
        AutoExposure if d.tone_mapping == 0 => Some("Tone mapping"),
        HdrBrightness if d.hdr == sor_render::HdrOut::Off => Some("HDR"),
        Sharpening if d.anti_aliasing == sor_render::AntiAliasing::Off => Some("Anti-aliasing"),
        Upscaling
            if !matches!(
                d.anti_aliasing,
                sor_render::AntiAliasing::Dlss | sor_render::AntiAliasing::Fsr | sor_render::AntiAliasing::Xess | sor_render::AntiAliasing::Fsr1
            ) =>
        {
            Some("DLSS, FSR or XeSS (Anti-aliasing)")
        }
        HudStyle if !(d.hud_native && d.hud_pc) => Some("HUD and menus: PC"),
        CrowdRt if !d.crowd => Some("Detailed crowd"),
        CrowdRt if !rt && !pt => Some("Ray tracing or Path tracing"),
        TravelHub if d.travel_map != sor_machine::travel::Mode::Menu => Some("Travel map (In game)"),
        CustomBase | CustomAi | Taken | Dealt | Health | Crowd | Weapons | Healing | Enemies if !d.difficulty.extra => Some("Extra difficulty levels"),
        SpeakerVolume if crate::audio::options().speaker == sor_audio::mix::Speaker::Off => Some("Controller speaker"),
        CoopKills | CoopColours | CoopTags | CoopCamera if !c.local_coop && !c.coop_title => Some("Local co-op or the Co-op title entry"),
        LockSize | LockHealth if !c.lockon_marker => Some("Lock-on marker (PC marker or Both)"),
        _ => None,
    }
}

/// Imported character models (mods made by `sor-extract --character`) for
/// `character` (`agrippa`, `octavianus`), in load order.
fn imported_looks(character: &str) -> Vec<sor_mod::texpack::ImportedLook> {
    sor_mod::texpack::imported_looks().into_iter().filter(|l| l.character == character).collect()
}

/// Enemies and NPCs with imported models (their `[look] character`), sorted.
fn other_characters() -> Vec<String> {
    let mut v: Vec<String> = sor_mod::texpack::imported_looks().into_iter().map(|l| l.character).filter(|c| c != "agrippa" && c != "octavianus").collect();
    v.sort();
    v.dedup();
    v
}

/// An imported model's name in F1 (its mod id when it isn't loaded).
fn look_name(id: &str) -> String {
    match sor_mod::texpack::imported_looks().into_iter().find(|l| l.id == id) {
        Some(l) => l.name,
        None => format!("{id} (not found)"),
    }
}

/// The setup presets: name, what it is, and the graphics preset under it.
const SETUPS: [(&str, &str, crate::gfx_preset::Level); 5] = {
    use crate::gfx_preset::{Level as L, Quality as Q};
    [
        ("Original", "Original: the game as it was on the PS2, picture, loading and menus (kept in 16:9).", L::Original),
        ("Performance", "Performance: the remastered look without ray tracing, for older PCs and Steam Deck.", L::Remake(Q::Low)),
        ("Remastered", "Remastered: remastered look with ray-traced shadows, fog and fire lights.", L::Remake(Q::Medium)),
        ("Ray traced", "Ray traced: full ray tracing, longer draw distance, more bodies and blood.", L::Remake(Q::High)),
        ("Max", "Max: path tracing with every extra on. Needs a fast RTX-class GPU.", L::Remake(Q::VeryHigh)),
    ]
};

/// Rows the setups set besides the graphics preset's own, with the value
/// each setup picks (in `SETUPS` order; None leaves the row as it is).
/// Parents come before the rows that need them. A NEW ROW must be added
/// here, or to `setup_keeps` (a personal choice) or `gfx_preset` (the
/// test `every_row_has_a_setup_value` checks).
const SETUP_ROWS: &[(Item, [Option<&str>; 5])] = {
    const fn all(o: &'static str, m: &'static str) -> [Option<&'static str>; 5] {
        [Some(o), Some(m), Some(m), Some(m), Some(m)]
    }
    const N: Option<&str> = None;
    &[
        // Display.
        (Item::Movies, [Some("Original"), N, N, N, N]),
        (Item::HudStyle, all("Exact", "Modern")),
        (Item::FullFont, all("List only", "Whole font")),
        // A trial, not timed on a PC yet: off until switched on by hand.
        (Item::Relief, all("Off", "Off")),
        (Item::Reverb, all("PS2", "Modern")),
        (Item::MusicTiming, all("Game frames", "Real time")),
        (Item::KeepSpeed, all("Off", "On")),
        // Off until a timed run shows it wins (run22).
        (Item::EvenPace, all("Off", "Off")),
        (Item::GameStep, all("60 a second", "60 a second")),
        (Item::DynShadows, [N, N, Some("Fast"), Some("Fast"), Some("Full")]),
        (Item::OpacityMicromaps, [N, N, Some("On"), Some("On"), Some("On")]),
        (Item::RadianceCache, [N, N, N, N, Some("On")]),
        (Item::BlueNoise, [N, N, N, N, Some("On")]),
        (Item::ReflectionReuse, [N, N, N, N, Some("On")]),
        (Item::BounceRays, [N, N, N, N, Some("Half per frame")]),
        (Item::SkinScattering, [Some("Off"), N, Some("On"), Some("On"), Some("On")]),
        (Item::FireArea, [N, N, N, N, Some("On")]),
        (Item::SkinBlood, all("Off", "Light")),
        (Item::StrandHair, [Some("Off"), Some("Off"), Some("On"), Some("On"), Some("On")]),
        (Item::OctavianusLook, [Some("Male"), N, N, N, N]),
        (Item::AgrippaLook, [Some("Original"), N, N, N, N]),
        (Item::CrowdRt, [N, N, Some("Instanced"), Some("Instanced"), Some("Instanced")]),
        // Game.
        (Item::Confirm, all("Old (original)", "New")),
        (Item::Skip, all("Original rules", "Every scene")),
        (Item::TravelMap, all("Original", "In game")),
        (Item::TravelHub, [N, Some("On"), Some("On"), Some("On"), Some("On")]),
        (Item::MiniMap, [Some("Off"), N, N, N, N]),
        (Item::DropPrompt, all("Off", "On")),
        (Item::GuardNotice, all("Instantly", "Gradually")),
        (Item::GuardAlarm, all("All at once", "By shouting")),
        (Item::SeamlessTravel, all("Off", "On")),
        (Item::InstantFades, all("Original", "Instant")),
        (Item::FastTransitions, all("Off", "On")),
        (Item::FastDecompress, all("Off", "On")),
        (Item::PackLoading, all("Wait", "Background")),
        (Item::SkipLogos, all("Off", "On")),
        (Item::LoadingFacts, all("Off", "On")),
        (Item::Delta, [Some("Off"), N, N, N, N]),
        (Item::GfxRenderer, [N, Some("Native"), Some("Native"), Some("Native"), Some("Native")]),
        (Item::MoreSaves, all("Off", "On")),
        (Item::CardMessages, all("Shown", "Hidden")),
        // Extras.
        (Item::ExRow(crate::modern::Id::Hudless), [Some("Off"), N, N, N, N]),
        (Item::ExRow(crate::modern::Id::Crosshair), [Some("Off"), N, N, N, N]),
        (Item::ExRow(crate::modern::Id::Parry), [Some("Off"), N, N, N, N]),
        (Item::ExRow(crate::modern::Id::EndlessTitle), all("Off", "On")),
        (Item::ExRow(crate::modern::Id::WeeklyTitle), all("Off", "On")),
        (Item::ExRow(crate::modern::Id::ChapterTitle), all("Off", "On")),
        (Item::ExRow(crate::modern::Id::BossRushTitle), all("Off", "On")),
        (Item::ExRow(crate::modern::Id::TrialTitle), all("Off", "On")),
        (Item::ExRow(crate::modern::Id::MakerTitle), all("Off", "On")),
        (Item::ExRow(crate::modern::Id::TeamsTitle), all("Off", "On")),
        (Item::ExRow(crate::modern::Id::MixPlaces), all("Off", "On")),
        (Item::ExRow(crate::modern::Id::MixWeather), all("Off", "On")),
        (Item::ExRow(crate::modern::Id::MixMods), all("Off", "On")),
        (Item::ExRow(crate::modern::Id::ArenaTips), [Some("On"), Some("Off"), Some("Off"), Some("Off"), Some("Off")]),
    ]
};

/// Rows the setups leave alone: personal, hardware or accessibility
/// choices, buttons and read-only rows.
fn setup_keeps(item: Item) -> bool {
    use crate::modern::Id as X;
    use Item::*;
    matches!(
        item,
        Header(_)
            | SetupPreset
            | LightSources
            | CharacterLook(_)
            | Mode
            | Resolution
            | Aspect
            | HudArea
            | Shape2d
            | Fov
            | Cutscenes
            | Fps
            | FpsGraph
            | FpsCap
            | VSync
            | FrameTiming
            | FrameGen
            | Meshlets
            | TextureCompression
            | Sharpening
            | Hdr
            | HdrBrightness
            | LampBrightness
            | GameSubtitles
            | GameTutorial
            | GameViolence
            | GameBlood
            | OptionsScreen
            | Octavianus
            | OctCutscenes
            | OctRecap
            | OctCoins
            | GuardSight
            | MiniMapSize
            | MiniMapRange
            | SkipIntro
            | Language
            | Hz
            | ExtraLevels
            | CustomBase
            | CustomAi
            | Taken
            | Dealt
            | Health
            | Crowd
            | Weapons
            | Healing
            | Enemies
            | GfxApi
            | DebugTools
            | SaveFolder
            | Browse
            | Backups
            | OpenSaves
            | ExportAssets
            | OpenExport
            | ImportAs
            | ImportModel
            | PackPick
            | PackMod
            | StatRow(_)
    ) || matches!(
        item,
        ExRow(
            X::SubSize
                | X::SubBack
                | X::Shake
                | X::Filter
                | X::FilterStrength
                | X::Background
                | X::HudScale
                | X::CrosshairColour
                | X::CrosshairSize
                | X::PhotoOpen
                | X::PhotoHud
                | X::PhotoLook
                | X::Screenshots
                | X::OpenShots
                | X::Popups
                | X::ChapterSave
                | X::Chapter
                | X::ChapterLevel
                | X::ChapterGo
                | X::BenchRun
                | X::BenchLast
                | X::Vr
                | X::VrScale
                | X::VrPitch
                | X::VrFovea
                | X::VrTurn
                | X::VrGestures
                | X::VrSword
                | X::VrBody
                | X::VrProps
                | X::VrRecenter
        )
    )
}

/// Rows the graphics preset (`crate::gfx_preset`) sets.
fn gfx_preset_sets(item: Item) -> bool {
    use Item::*;
    matches!(
        item,
        GfxPreset
            | GfxQuality
            | Menus
            | TitleScreen
            | PauseScreen
            | Movies
            | Text
            | ButtonIcons
            | ItemPictures
            | MessageWords
            | HudRenderer
            | TextureSource
            | Renderer3d
            | Inbetween
            | AntiAliasing
            | Upscaling
            | RayTracing
            | Reflections
            | AmbientOcclusion
            | RayTracingStyle
            | DynamicLights
            | FireFlicker
            | FireEmbers
            | PathTracing
            | RayReconstruction
            | Parallax
            | Materials
            | EyeGloss
            | Sweat
            | HdModels
            | Cloth
            | DetailedCrowd
            | StreetCrowd
            | Bodies
            | ToneMapping
            | AutoExposure
            | Fog
            | Sky
            | VolumetricLight
            | CloudShadows
            | MotionBlur3d
            | LensGlare
            | Chromatic
            | Vignette
            | LensDof
            | LensFocus
            | DriftingMist
            | Textures
            | TextureEdges
            | DrawDistance
            | PeopleDetail
            | ShadowOverlap
            | Foliage
            | Relief
            | BloodPools
            | BloodLook
            | SmokeLook
            | Footprints
            | Dust
            | WetSurfaces
            | FxPreset
            | Effect(_)
            | Strength(_)
            | GameFx(_)
    )
}

/// The setup the settings match now (None: Custom).
fn current_setup(ctx: &Ctx, desktop: (u32, u32)) -> Option<usize> {
    let g = crate::gfx_preset::current(ctx.display)?;
    let i = SETUPS.iter().position(|x| x.2 == g)?;
    SETUP_ROWS
        .iter()
        .all(|&(item, want)| match want[i] {
            Some(w) => needs(item, ctx).is_some() || value(item, ctx, &[], desktop) == w,
            None => true,
        })
        .then_some(i)
}

/// Rows gone for good: their other value only brought a PS2 fault back
/// (Dec 21 user rule; `Display::no_ps2_faults` fixes their settings).
fn gone(item: Item) -> bool {
    use Item::*;
    matches!(item, HudRenderer | TextureSource | Renderer3d | TextureEdges | ShadowOverlap)
}

fn base_items(tab: usize) -> Vec<Item> {
    base_items_all(tab).into_iter().filter(|&x| !gone(x)).collect()
}

fn base_items_all(tab: usize) -> Vec<Item> {
    use Item::*;
    match tab {
        0 => {
            let mut v = vec![Header("Screen"), Mode, Resolution, Aspect, HudArea, Shape2d, Fov, Cutscenes, Menus, TitleScreen, PauseScreen, Movies, Text, ButtonIcons, ItemPictures, MessageWords, HudRenderer, HudStyle, TextureSource, Fps, FpsGraph, FpsCap, VSync, Inbetween, FrameTiming, KeepSpeed, EvenPace, GameStep, Renderer3d, Meshlets, Header("Ray tracing"), RayTracing, RayTracingStyle, PathTracing, RayReconstruction, Parallax, Materials, EyeGloss, Sweat, SkinBlood, StrandHair, HdModels, AgrippaLook, OctavianusLook, Header("Anti-aliasing"), AntiAliasing, Upscaling, Sharpening, Header("Light and colour"), ToneMapping, AutoExposure, Fog, VolumetricLight, CloudShadows, Hdr, HdrBrightness, Header("World"), DrawDistance, PeopleDetail, ShadowOverlap, Bodies, BloodPools, BloodLook, SmokeLook, Footprints, Dust, WetSurfaces];
            // Upscaled texture set, first in World (its own line, so other rows' edits merge).
            // One row per enemy/NPC with an imported model.
            if let Some(i) = v.iter().position(|x| matches!(x, OctavianusLook)) {
                for k in (0..other_characters().len().min(64)).rev() {
                    v.insert(i + 1, CharacterLook(k as u8));
                }
            }
            if let Some(i) = v.iter().position(|x| matches!(x, DrawDistance)) {
                v.insert(i, Textures);
                v.insert(i + 1, TextureEdges);
            }
            // Texture compression, after meshlets (its own line, so other rows' edits merge).
            if let Some(i) = v.iter().position(|x| matches!(x, Meshlets)) {
                v.insert(i + 1, TextureCompression);
            }
            // Graphics preset: its own section before ray tracing.
            if let Some(i) = v.iter().position(|x| matches!(x, Header("Ray tracing"))) {
                v.splice(i..i, [Header("Graphics preset"), SetupPreset, GfxPreset, GfxQuality]);
            }
            // The sky, after the fog row.
            if let Some(i) = v.iter().position(|x| matches!(x, Fog)) {
                v.insert(i + 1, Sky);
            }
            v.push(Header("Effects"));
            v.push(FxPreset);
            v.push(FullFont);
            // Camera look rows (photo), after HDR brightness (own lines, so
            // other rows' edits merge).
            // Reflections and ambient occlusion, after Ray tracing (own
            // lines, so other rows' edits merge).
            if let Some(i) = v.iter().position(|x| matches!(x, RayTracing)) {
                v.insert(i + 1, AmbientOcclusion);
                v.insert(i + 1, Reflections);
            }
            // Dynamic lights, after Ray tracing style (own lines, so other
            // rows' edits merge).
            if let Some(i) = v.iter().position(|x| matches!(x, RayTracingStyle)) {
                v.insert(i + 1, DynamicLights);
            }
            // Fire flicker and embers, after Dynamic lights (own lines).
            if let Some(i) = v.iter().position(|x| matches!(x, DynamicLights)) {
                v.insert(i + 1, FireArea);
                v.insert(i + 1, LightSources);
                v.insert(i + 1, DynShadows);
                v.insert(i + 1, FireEmbers);
                v.insert(i + 1, FireFlicker);
            }
            // Stable lighting has no row: the level is always lit by the
            // game's world lights (user, Dec 20: no settings nobody would
            // turn on). Lamp and fire brightness, after Fire embers.
            if let Some(i) = v.iter().position(|x| matches!(x, FireEmbers)) {
                v.insert(i + 1, LampBrightness);
            }
            // Cloth physics, before Persistent bodies (own lines, so other
            // rows' edits merge).
            if let Some(i) = v.iter().position(|x| matches!(x, Bodies)) {
                v.insert(i, Cloth);
            }
            // Detailed crowd, after Cloth physics (own lines).
            if let Some(i) = v.iter().position(|x| matches!(x, Cloth)) {
                v.insert(i + 1, DetailedCrowd);
            }
            // Radiance cache, after Ray Reconstruction (own lines).
            if let Some(i) = v.iter().position(|x| matches!(x, RayReconstruction)) {
                v.insert(i + 1, RadianceCache);
                v.insert(i + 2, BlueNoise);
                v.insert(i + 3, ReflectionReuse);
                v.insert(i + 4, BounceRays);
                v.insert(i + 5, SkinScattering);
                v.insert(i + 6, OpacityMicromaps);
            }
            // Crowd in ray tracing, after Detailed crowd (own lines).
            if let Some(i) = v.iter().position(|x| matches!(x, DetailedCrowd)) {
                v.insert(i + 1, CrowdRt);
            }
            // 3D street crowds, after Detailed crowd (own lines).
            if let Some(i) = v.iter().position(|x| matches!(x, DetailedCrowd)) {
                v.insert(i + 1, StreetCrowd);
            }
            // Real 3D walls and ground, after Parallax (own lines).
            if let Some(i) = v.iter().position(|x| matches!(x, Parallax)) {
                v.insert(i + 1, Relief);
            }
            // Foliage wind and grass, after Detailed crowd (own lines).
            if let Some(i) = v.iter().position(|x| matches!(x, DetailedCrowd)) {
                v.insert(i + 1, Foliage);
            }
            // DLSS frame generation, after Sharpening (own lines).
            if let Some(i) = v.iter().position(|x| matches!(x, Sharpening)) {
                v.insert(i + 1, FrameGen);
            }
            if let Some(i) = v.iter().position(|x| matches!(x, HdrBrightness)) {
                v.splice(i + 1..i + 1, [Header("Camera"), MotionBlur3d, LensGlare, Chromatic, Vignette]);
            }
            // Depth of field and focus blur after Motion blur, mist after
            // Fog (own lines).
            if let Some(i) = v.iter().position(|x| matches!(x, MotionBlur3d)) {
                v.splice(i + 1..i + 1, [LensDof, LensFocus]);
            }
            if let Some(i) = v.iter().position(|x| matches!(x, Fog)) {
                v.insert(i + 1, DriftingMist);
            }
            for i in 0..sor_render::effects::Effect::ALL.len() {
                v.extend([Item::Effect(i), Item::Strength(i)]);
            }
            v.extend((0..crate::display::GAME_FX.len()).map(Item::GameFx));
            v
        }
        1 => {
            let mut v = vec![Header("Character"), Character, Header("Mouse"), OrbitCamera, MouseCamera, Sensitivity, InvertY, Header("Movement and camera")];
            v.extend((0..9).map(Key));
            v.push(Header("Buttons"));
            v.extend((9..ACTION_LABELS.len()).map(Key));
            v.extend([Header("Lock-on and crouch"), LockMode, LockMarker, LockSize, LockHealth, CrouchMode]);
            v.extend([Header("Layout"), PadRow(PadId::KeyPreset)]);
            v.push(ResetKeys);
            v
        }
        2 => {
            let mut v = vec![Header("Character"), Character, Header("Camera"), CamUd, CamLr, AutoCamera, Header("Lock-on and crouch"), LockMode, AutoLock, LockMarker, LockSize, LockHealth, CrouchMode];
            v.extend([Header("Local co-op"), Coop, CoopTitle, CoopCamera, CoopKills, CoopColours, CoopTags]);
            v.extend([Header("Online co-op"), OnlineHost, OnlineAddress, OnlineJoin, OnlineName, OnlinePort, OnlineRouter, OnlineLeave]);
            v.extend(pad::ROWS.iter().map(|r| if r.kind == PadKind2::Header { Header(r.label) } else { PadRow(r.id) }));
            v.push(Header("Buttons"));
            v.extend((0..PS2_BUTTONS.len()).map(Pad));
            v.push(ResetPad);
            v
        }
        EXTRAS_TAB => {
            let mut v: Vec<Item> = crate::modern::ROWS.iter().filter(|r| crate::modern::shown(r.id) && !crate::modern::IN_GAME_TAB.contains(&r.id)).map(|r| if r.kind == crate::modern::Kind::Header { Header(r.label) } else { ExRow(r.id) }).collect();
            // Stats and achievements after the pop-ups row.
            if let Some(i) = v.iter().position(|x| matches!(x, ExRow(crate::modern::Id::Popups))) {
                let n = crate::achievements::stat_rows(&Default::default()).len();
                let rows = (0..n).map(StatRow).chain(std::iter::once(Header("Achievements"))).chain((0..crate::achievements::ACHIEVEMENTS.len()).map(|k| StatRow(n + k)));
                v.splice(i + 1..i + 1, rows);
            }
            v
        }
        ADVANCED_TAB => Vec::new(),
        CHEATS_TAB => crate::cheats::ROWS.iter().map(|r| if r.kind == crate::cheats::Kind::Header { Header(r.label) } else { CheatRow(r.id) }).collect(),
        AUDIO_TAB => {
            let mut v = vec![Header("Output"), AudioDevice, Header("Volume")];
            v.extend((0..crate::audio::BUSES.len()).map(Volume));
            v.extend([Header("3D audio"), Audio3d, SmoothSound, Reverb, MusicTiming, Header("Controller speaker"), PadSpeaker, SpeakerVolume]);
            v
        }
        _ => vec![
            Header("Quick setup"),
            SetupPreset,
            Header("Game options"),
            GameSubtitles,
            ExRow(crate::modern::Id::SubSize),
            ExRow(crate::modern::Id::SubBack),
            GameTutorial,
            GameViolence,
            GameBlood,
            Header("Menus"),
            Confirm,
            OptionsScreen,
            Header("Story and speed"),
            Skip,
            Octavianus,
            OctCutscenes,
            OctRecap,
            OctCoins,
            GuardSight,
            GuardNotice,
            GuardAlarm,
            DropPrompt,
            TravelMap,
            TravelHub,
            MiniMap,
            MiniMapSize,
            MiniMapRange,
            Language,
            Hz,
            Delta,
            SeamlessTravel,
            InstantFades,
            FastTransitions,
            FastDecompress,
            PackLoading,
            SkipLogos,
            SkipIntro,
            LoadingFacts,
            Header("Renderer"),
            GfxRenderer,
            GfxApi,
            DebugTools,
            Header("Difficulty"),
            ExtraLevels,
            Header("Custom difficulty"),
            CustomBase,
            CustomAi,
            Taken,
            Dealt,
            Health,
            Crowd,
            Weapons,
            Healing,
            Enemies,
            Header("Saves"),
            SaveFolder,
            Browse,
            Backups,
            MoreSaves,
            CardMessages,
            OpenSaves,
            Header("Modding"),
            ExportAssets,
            OpenExport,
            ImportAs,
            ImportModel,
            PackPick,
            PackMod,
        ],
    }
}

/// Everything the menu reads and changes.
pub struct Ctx<'a> {
    pub display: &'a mut Display,
    pub controls: &'a mut Controls,
    /// The controller options (`controller.ini`).
    pub pad: &'a mut PadOptions,
    /// The device used last (None: keyboard and mouse), for button names.
    pub device: Option<PadKind>,
}

/// What the game must do after a change.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Effects {
    /// Display mode or resolution changed: re-apply to the window.
    pub window: bool,
    pub widescreen: bool,
    pub crisp: bool,
    /// The HUD renderer was switched.
    pub hud: bool,
    /// Controller map or dead zones changed: copy them to the controller.
    pub pads: bool,
    /// The menu closed.
    pub closed: bool,
    /// The difficulty settings changed: hand them to the game.
    pub difficulty: bool,
    /// A full-screen effect was switched: hand the set to the renderer.
    pub effects: bool,
    /// VSync changed: reconfigure the window's swap chain.
    pub present: bool,
    /// Ray tracing preset or anti-aliasing changed: hand them to the
    /// renderer.
    pub rt: bool,
    /// Online co-op: host, join or leave.
    pub online: Option<OnlineAct>,
}

/// What the Online co-op rows ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnlineAct {
    Host,
    Join,
    Leave,
}

/// The Online co-op text row being typed in (0 none, 1 address, 2 name,
/// 3 port): the text goes straight into the controls, shown with a caret.
static EDITING: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

fn editing() -> u8 {
    EDITING.load(std::sync::atomic::Ordering::Relaxed)
}

/// The `EDITING` number of a text row (0: not a text row).
fn edit_row(i: Item) -> u8 {
    match i {
        Item::OnlineAddress => 1,
        Item::OnlineName => 2,
        Item::OnlinePort => 3,
        _ => 0,
    }
}

/// The printable characters a key press typed, with the keyboard's own
/// layout and Shift applied by the system (winit's `KeyEvent::text`);
/// None when it typed nothing printable (Enter, arrows, Ctrl+key).
pub(crate) fn typed(text: Option<&str>) -> Option<String> {
    let t: String = text?.chars().filter(|c| (' '..='~').contains(c)).collect();
    (!t.is_empty()).then_some(t)
}

/// A typed character for the text rows (no shift: lower case). Only used
/// when a key press carried no text (tests, synthetic presses).
pub(crate) fn key_char(code: KeyCode) -> Option<char> {
    use KeyCode::*;
    Some(match code {
        Digit0 | Numpad0 => '0',
        Digit1 | Numpad1 => '1',
        Digit2 | Numpad2 => '2',
        Digit3 | Numpad3 => '3',
        Digit4 | Numpad4 => '4',
        Digit5 | Numpad5 => '5',
        Digit6 | Numpad6 => '6',
        Digit7 | Numpad7 => '7',
        Digit8 | Numpad8 => '8',
        Digit9 | Numpad9 => '9',
        Period | NumpadDecimal => '.',
        Semicolon => ':',
        Minus | NumpadSubtract => '-',
        Space => ' ',
        KeyA => 'a', KeyB => 'b', KeyC => 'c', KeyD => 'd', KeyE => 'e', KeyF => 'f', KeyG => 'g',
        KeyH => 'h', KeyI => 'i', KeyJ => 'j', KeyK => 'k', KeyL => 'l', KeyM => 'm', KeyN => 'n',
        KeyO => 'o', KeyP => 'p', KeyQ => 'q', KeyR => 'r', KeyS => 's', KeyT => 't', KeyU => 'u',
        KeyV => 'v', KeyW => 'w', KeyX => 'x', KeyY => 'y', KeyZ => 'z',
        _ => return None,
    })
}

impl Effects {
    pub fn merge(&mut self, o: Effects) {
        self.window |= o.window;
        self.widescreen |= o.widescreen;
        self.crisp |= o.crisp;
        self.hud |= o.hud;
        self.pads |= o.pads;
        self.closed |= o.closed;
        self.difficulty |= o.difficulty;
        self.effects |= o.effects;
        self.present |= o.present;
        self.rt |= o.rt;
        if o.online.is_some() {
            self.online = o.online;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Listen {
    Key { action: usize, slot: usize },
    Pad { index: usize, since: Instant },
}

/// Something under the pointer.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Tab(usize),
    /// A row (list index), and which part: -1 / +1 arrows, 0 the value,
    /// 10 + n slot n, 20 the slider bar, 30 the row's label.
    Row(usize, i32),
    Close,
    /// The search box.
    Search,
    /// A sub-tab: a group of the open tab (index into `groups`).
    Group(usize),
    /// The scroll bar.
    Bar,
}

struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Rect {
    fn has(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.0 < self.x + self.w && p.1 >= self.y && p.1 < self.y + self.h
    }
}

#[derive(Default, Clone, Copy)]
struct Repeat {
    held: bool,
    next: Option<Instant>,
}

impl Repeat {
    /// True on press and then at a repeating rate while held.
    fn fire(&mut self, held: bool, now: Instant) -> bool {
        let was = self.held;
        self.held = held;
        if !held {
            self.next = None;
            return false;
        }
        if !was {
            self.next = Some(now + Duration::from_millis(380));
            return true;
        }
        match self.next {
            Some(t) if now >= t => {
                self.next = Some(now + Duration::from_millis(85));
                true
            }
            _ => false,
        }
    }
}

pub struct SettingsMenu {
    pub open: bool,
    /// Opened from the game's Options screen: its own page is the first
    /// tab, and leaving the PC pages goes back to it.
    embedded: bool,
    /// Name of the game's own page in the tabs: its Options or pause menu.
    pub game_tab: &'static str,
    /// The game's window, which owns the folder picker.
    pub window: Option<std::sync::Arc<winit::window::Window>>,
    fonts: Fonts,
    /// The gladius pointer picture, for the row marker.
    gladius: Vec<u8>,
    tab: usize,
    sel: usize,
    /// Slot on a key row (0 or 1).
    slot: usize,
    scroll: usize,
    listen: Option<Listen>,
    /// The Online co-op text row's text before typing (Escape puts it back).
    edit_old: Option<String>,
    /// A text row was left by closing the menu: tidy it on the next input.
    edit_fix: bool,
    /// The search box's text, whether it has the keyboard, and the tab
    /// to go back to when the search is cleared.
    search: String,
    searching: bool,
    search_from: usize,
    /// Pointer in window pixels.
    mouse: Option<(f32, f32)>,
    /// Slider being dragged (list index).
    drag: Option<usize>,
    /// The scroll bar's thumb being dragged: where on the thumb it was
    /// grabbed (design units from its top).
    bar_drag: Option<f32>,
    /// The scroll bar as last drawn: top, height, thumb height.
    bar: (f32, f32, f32),
    note: Option<(String, Instant)>,
    dirty: bool,
    /// `asset_export::status()` generation last painted.
    export_seen: std::cell::Cell<u64>,
    /// `char_import::status()` generation last painted.
    import_seen: std::cell::Cell<u64>,
    /// Fullscreen sizes the monitor offers, largest first.
    resolutions: Vec<(u32, u32)>,
    desktop: (u32, u32),
    /// Panel placement in window pixels, and design-unit scale.
    origin: (f32, f32),
    scale: f32,
    hits: Vec<(Rect, Hit)>,
    reps: [Repeat; 4],
    prev_pad: MenuPad,
    /// The tab row over the game's Options screen: each PC tab's window
    /// rectangle, and the one under the pointer.
    strip_hits: Vec<([f32; 4], usize)>,
    strip_hover: Option<usize>,
    /// The page background for the last size drawn.
    page: Option<Canvas>,
}

impl Default for SettingsMenu {
    fn default() -> Self {
        SettingsMenu::new()
    }
}

impl SettingsMenu {
    pub fn new() -> SettingsMenu {
        SettingsMenu {
            open: false,
            embedded: false,
            game_tab: GAME_TAB,
            window: None,
            fonts: Fonts::new(),
            gladius: crate::cursor::gladius(96),
            tab: 0,
            sel: 0,
            slot: 0,
            scroll: 0,
            listen: None,
            edit_old: None,
            edit_fix: false,
            search: String::new(),
            searching: false,
            search_from: 0,
            mouse: None,
            drag: None,
            bar_drag: None,
            bar: (0.0, 1.0, 1.0),
            note: None,
            dirty: true,
            export_seen: std::cell::Cell::new(0),
            import_seen: std::cell::Cell::new(0),
            resolutions: Vec::new(),
            desktop: (1920, 1080),
            origin: (0.0, 0.0),
            scale: 1.0,
            hits: Vec::new(),
            reps: [Repeat::default(); 4],
            prev_pad: MenuPad::default(),
            strip_hits: Vec::new(),
            strip_hover: None,
            page: None,
        }
    }

    /// Opens the menu; `modes` are the monitor's fullscreen sizes.
    pub fn show(&mut self, modes: Vec<(u32, u32)>, desktop: (u32, u32), embedded: bool, tab: usize) {
        self.embedded = embedded;
        self.tab = tab.min(TABS.len() - 1);
        let mut modes = modes;
        modes.sort_by(|a, b| (b.0 * b.1, b.0).cmp(&(a.0 * a.1, a.0)));
        modes.dedup();
        modes.retain(|&(w, h)| w >= 640 && h >= 480);
        self.resolutions = modes;
        self.desktop = desktop;
        self.open = true;
        self.listen = None;
        self.drag = None;
        self.note = None;
        self.dirty = true;
        self.first_selectable();
    }

    /// First run: the Display tab with the graphics preset row picked and
    /// a note on it.
    pub fn first_run(&mut self) {
        self.set_tab(0);
        if let Some(i) = items(0).iter().position(|&x| x == Item::SetupPreset) {
            self.sel = i;
            self.keep_visible();
        }
        self.say("Welcome! Pick a setup (left / right), then close with Esc. Every setting can still be changed one by one here any time with F1.");
    }

    /// Closes the menu from the game (an Extras button).
    pub fn close_now(&mut self) -> Effects {
        self.close()
    }

    fn close(&mut self) -> Effects {
        self.open = false;
        // A row being typed keeps what was typed (as Enter would); the
        // fix-ups (empty name, low port) run on the next input.
        if editing() != 0 {
            EDITING.store(0, std::sync::atomic::Ordering::Relaxed);
            self.edit_old = None;
            self.edit_fix = true;
        }
        self.searching = false;
        self.listen = None;
        self.drag = None;
        self.dirty = true;
        Effects { closed: true, ..Default::default() }
    }

    /// Paint again (something the menu shows changed outside it).
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn needs_paint(&self) -> bool {
        self.dirty
            || self.note.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(4))
            || crate::asset_export::status().0 != self.export_seen.get()
            || crate::char_import::status().0 != self.import_seen.get()
    }

    /// True while a binding is being listened for.
    #[cfg(test)]
    pub fn listening(&self) -> bool {
        self.listen.is_some()
    }

    fn first_selectable(&mut self) {
        let list = items(self.tab);
        self.sel = list.iter().position(|i| !matches!(i, Item::Header(_))).unwrap_or(0);
        self.scroll = 0;
        self.slot = 0;
    }

    /// The tab names shown, in order.
    fn tab_names(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        if self.embedded {
            v.push(self.game_tab);
        }
        v.extend(ORDER.iter().map(|&t| TABS[t]));
        v
    }

    /// Steps to the previous (-1) or next (+1) tab. From the PC pages'
    /// first tab, back steps onto the game's own Options page.
    fn step_tab(&mut self, dir: i32) -> Effects {
        if self.tab == SEARCH_TAB {
            self.end_search();
            return Effects::default();
        }
        let p = tab_pos(self.tab) as i32 + dir;
        if self.embedded {
            if p < 0 {
                return self.close();
            }
            self.set_tab(ORDER[p.min(TABS.len() as i32 - 1) as usize]);
        } else {
            self.set_tab(ORDER[p.rem_euclid(TABS.len() as i32) as usize]);
        }
        Effects::default()
    }

    /// A click on a shown tab (display index).
    fn click_tab(&mut self, i: usize) -> Effects {
        if self.embedded {
            if i == 0 {
                return self.close();
            }
            self.set_tab(ORDER[(i - 1).min(TABS.len() - 1)]);
        } else {
            self.set_tab(ORDER[i.min(TABS.len() - 1)]);
        }
        Effects::default()
    }

    fn set_tab(&mut self, t: usize) {
        if t != SEARCH_TAB && (self.tab == SEARCH_TAB || self.searching) {
            self.search.clear();
            self.searching = false;
        }
        if t != self.tab {
            self.tab = t;
            self.first_selectable();
            self.listen = None;
        }
        self.dirty = true;
    }

    fn move_sel(&mut self, dir: i32) {
        let list = items(self.tab);
        let mut i = self.sel as i32;
        loop {
            i += dir;
            if i < 0 || i >= list.len() as i32 {
                return;
            }
            if !matches!(list[i as usize], Item::Header(_)) {
                break;
            }
        }
        self.sel = i as usize;
        self.slot = self.slot.min(1);
        self.keep_visible();
        self.dirty = true;
    }

    fn keep_visible(&mut self) {
        let list = items(self.tab);
        // Show the header above the first row of a section too.
        let top = if self.sel > 0 && matches!(list[self.sel - 1], Item::Header(_)) {
            self.sel - 1
        } else {
            self.sel
        };
        if top < self.scroll {
            self.scroll = top;
        }
        let vis = self.layout().1;
        if self.sel >= self.scroll + vis {
            self.scroll = self.sel + 1 - vis;
        }
        self.scroll = self.scroll.min(list.len().saturating_sub(vis));
    }

    fn say(&mut self, s: impl Into<String>) {
        self.note = Some((s.into(), Instant::now()));
        self.dirty = true;
    }

    // ------------------------------------------------------------------
    // Groups (sub-tabs) and the scroll bar

    /// Where the sub-tab row sits (design units, left and right).
    fn sub_span(&self) -> (f32, f32) {
        if has_picture(self.tab) {
            let co = cols(self.tab);
            (co.band0, co.band1)
        } else {
            (120.0, PW - 120.0)
        }
    }

    /// The sub-tab names of the open tab, split into lines that fit.
    fn sub_lines(&self) -> Vec<Vec<usize>> {
        let list = items(self.tab);
        let names: Vec<&str> = groups(&list).iter().map(|g| group_short(g.1)).collect();
        if names.is_empty() {
            return Vec::new();
        }
        let (x0, x1) = self.sub_span();
        let (lk, rk) = self.group_keys_plain();
        let s = self.scale.max(0.01);
        let width = x1 - x0 - key_cap_width(&self.fonts, s, &lk) - key_cap_width(&self.fonts, s, &rk) - 48.0;
        let need = |ns: &[&str]| ns.iter().map(|n| Canvas::measure(&self.fonts, Face::Cinzel, sub_min(s) * s, &n.to_uppercase()) / s + SUB_GAP).sum::<f32>();
        if need(&names) <= width {
            return vec![(0..names.len()).collect()];
        }
        let half = names.len().div_ceil(2);
        vec![(0..half).collect(), (half..names.len()).collect()]
    }

    /// Top of the list and how many rows show, for the open tab.
    fn layout(&self) -> (f32, usize) {
        match self.sub_lines().len() {
            0 => (196.0, 12),
            1 => (SUB_Y + SUB_LINE + 12.0, 11),
            _ => (SUB_Y + 2.0 * SUB_LINE + 12.0, 10),
        }
    }

    /// The group the chosen row is in (index into `groups`).
    fn current_group(&self) -> usize {
        let list = items(self.tab);
        groups(&list).iter().rposition(|g| g.0 <= self.sel).unwrap_or(0)
    }

    /// Jumps to group `g`: its header at the top, its first row chosen.
    fn jump_group(&mut self, g: usize) {
        let list = items(self.tab);
        let gs = groups(&list);
        let Some(&(h, _)) = gs.get(g) else { return };
        if let Some(i) = (h..list.len()).find(|&i| !matches!(list[i], Item::Header(_))) {
            self.sel = i;
        }
        self.slot = 0;
        self.scroll = h.min(list.len().saturating_sub(self.layout().1));
        self.dirty = true;
    }

    /// Applies setup `i`: the graphics preset, then each of its rows,
    /// stepped like a press until it shows the value wanted (so every
    /// row's own side effects and saving run).
    fn apply_setup(&mut self, i: usize, ctx: &mut Ctx) -> Effects {
        let mut fx = Effects { rt: true, effects: true, hud: true, crisp: true, widescreen: true, ..Default::default() };
        crate::gfx_preset::apply(ctx.display, SETUPS[i].2);
        ctx.display.save();
        for &(item, want) in SETUP_ROWS {
            let Some(w) = want[i] else { continue };
            for _ in 0..16 {
                if needs(item, ctx).is_some() || value(item, ctx, &[], self.desktop) == w {
                    break;
                }
                fx.merge(self.adjust(item, 1, ctx));
            }
        }
        self.say(format!("Setup: {}. Change any row to fine-tune it.", SETUPS[i].0));
        self.dirty = true;
        fx
    }

    /// Gives the search box the keyboard.
    fn start_search(&mut self) {
        if !self.searching {
            self.searching = true;
            if self.tab != SEARCH_TAB {
                self.search_from = self.tab;
            }
        }
        self.listen = None;
        self.dirty = true;
    }

    /// Clears the search and goes back to the tab it started from.
    fn end_search(&mut self) {
        let back = self.search_from;
        self.search.clear();
        self.searching = false;
        if self.tab == SEARCH_TAB {
            self.set_tab(back);
        }
        self.dirty = true;
    }

    /// Finds the rows matching the search box, best first, grouped under
    /// their tabs, and shows them.
    fn run_search(&mut self, ctx: &Ctx) {
        if self.search.trim().is_empty() {
            let back = self.search_from;
            if self.tab == SEARCH_TAB {
                self.tab = back;
                self.first_selectable();
            }
            self.dirty = true;
            return;
        }
        let mut found: Vec<(usize, u32, Item)> = Vec::new();
        for (k, &t) in ORDER.iter().enumerate() {
            let list = items(t);
            let mut group = "";
            for &it in &list {
                if let Item::Header(h) = it {
                    group = h;
                    continue;
                }
                if found.iter().any(|f| f.2 == it) {
                    continue;
                }
                let place = format!("{} {}", TABS[t], group);
                let sc = search_score(&self.search, &label(it, ctx.device), &place, &value(it, ctx, &[], self.desktop), &help(it, ctx));
                if sc > 0 {
                    found.push((k, sc, it));
                }
            }
        }
        // Tabs in the order of their best match; rows best first.
        let mut tabs: Vec<(usize, u32)> = Vec::new();
        for f in &found {
            match tabs.iter_mut().find(|x| x.0 == f.0) {
                Some(x) => x.1 = x.1.max(f.1),
                None => tabs.push((f.0, f.1)),
            }
        }
        tabs.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut v = Vec::new();
        for (k, _) in tabs {
            let mut rows: Vec<&(usize, u32, Item)> = found.iter().filter(|f| f.0 == k).collect();
            rows.sort_by(|a, b| b.1.cmp(&a.1));
            v.push(Item::Header(TABS[ORDER[k]]));
            v.extend(rows.into_iter().map(|f| f.2));
        }
        if let Ok(mut h) = SEARCH_HITS.lock() {
            *h = v;
        }
        self.tab = SEARCH_TAB;
        self.first_selectable();
        self.dirty = true;
    }

    /// The previous (-1) or next (+1) group.
    fn step_group(&mut self, dir: i32) {
        let n = groups(&items(self.tab)).len() as i32;
        if n == 0 {
            return;
        }
        let g = (self.current_group() as i32 + dir).clamp(0, n - 1);
        self.jump_group(g as usize);
    }

    /// The keys that step groups, as shown (keyboard).
    fn group_keys_plain(&self) -> (String, String) {
        ("[".into(), "]".into())
    }

    /// Scrolls so the thumb's grab point is at `y` (design units).
    fn bar_to(&mut self, y: f32) {
        let Some(grab) = self.bar_drag else { return };
        let n = items(self.tab).len();
        let vis = self.layout().1;
        if n <= vis {
            return;
        }
        let (top, hgt, th) = self.bar;
        let t = ((y - grab - top) / (hgt - th).max(1.0)).clamp(0.0, 1.0);
        let sc = (t * (n - vis) as f32).round() as usize;
        if sc != self.scroll {
            self.scroll = sc;
            self.dirty = true;
        }
    }

    /// The pointer in design units.
    fn mouse_design(&self) -> Option<(f32, f32)> {
        self.mouse.map(|p| ((p.0 - self.origin.0) / self.scale, (p.1 - self.origin.1) / self.scale))
    }

    // ------------------------------------------------------------------
    // Values

    fn disabled(&self, item: Item, ctx: &Ctx) -> bool {
        (item == Item::Resolution && ctx.display.mode != Mode::Fullscreen)
            || matches!(item, Item::Strength(i) if ctx.display.effects[i] == EffectMode::Off)
            || matches!(item, Item::PadRow(id) if ctx.pad.greyed(id))
            || matches!(item, Item::ExRow(id) if ctx.display.modern.greyed(id))
            || (matches!(item, Item::OctCutscenes | Item::OctRecap | Item::OctCoins)
                && ctx.display.octavian == sor_machine::octavian::Mode::Play)
            || (matches!(item, Item::MiniMapSize | Item::MiniMapRange) && ctx.display.minimap == crate::minimap::Mode::Off)
            || (is_game_item(item) && crate::game_options::get().is_none())
            || needs(item, ctx).is_some()
            || (item == Item::GfxApi && !crate::startup::DX12_READY)
    }

    /// Changes `item` one step in `dir` (-1, +1), or (0) activates it.
    fn adjust(&mut self, item: Item, dir: i32, ctx: &mut Ctx) -> Effects {
        let mut fx = Effects::default();
        if let Some(p) = needs(item, ctx) {
            self.say(format!("Needs {p} on first. Your choice here is kept for when it is."));
            return fx;
        }
        if item == Item::GfxApi && !crate::startup::DX12_READY {
            self.say("Vulkan only for now: DirectX 12 comes back here once it matches Vulkan.");
            return fx;
        }
        let step = if dir == 0 { 1 } else { dir };
        let cycle = |v: usize, n: usize| ((v as i32 + step).rem_euclid(n as i32)) as usize;
        let d = &mut *ctx.display;
        let c = &mut *ctx.controls;
        match item {
            Item::Header(_) => return fx,
            Item::Mode => {
                const MODES: [Mode; 3] = [Mode::Fullscreen, Mode::Borderless, Mode::Windowed];
                let i = MODES.iter().position(|&m| m == d.mode).unwrap_or(1);
                d.mode = MODES[cycle(i, 3)];
                fx.window = true;
            }
            Item::Resolution => {
                if d.mode != Mode::Fullscreen {
                    self.say("Resolution is used in Fullscreen mode only.");
                    return fx;
                }
                let mut opts: Vec<Option<(u32, u32)>> = vec![None];
                opts.extend(self.resolutions.iter().map(|&r| Some(r)));
                let i = opts.iter().position(|&r| r == d.resolution).unwrap_or(0);
                d.resolution = opts[cycle(i, opts.len())];
                fx.window = true;
            }
            Item::Aspect => {
                // Original 4:3, then the wide shapes.
                let n = ASPECTS.len() + 1;
                let i = if d.widescreen { ASPECTS.iter().position(|&a| a == d.aspect).map_or(1, |i| i + 1) } else { 0 };
                let j = cycle(i, n);
                d.widescreen = j > 0;
                if j > 0 {
                    d.aspect = ASPECTS[j - 1];
                }
                fx.widescreen = true;
            }
            Item::HudArea => {
                let i = Hud::ALL.iter().position(|&h| h == d.hud).unwrap_or(0);
                d.hud = Hud::ALL[cycle(i, Hud::ALL.len())];
                fx.widescreen = true;
            }
            Item::Shape2d => {
                d.stretch_2d = !d.stretch_2d;
                fx.widescreen = true;
            }
            Item::Fov => {
                let steps = (FOV_MAX - FOV_MIN) / 5 + 1;
                let i = ((d.fov.clamp(FOV_MIN, FOV_MAX) - FOV_MIN) / 5) as usize;
                // Stops at the ends rather than wrapping (0 = Enter wraps).
                let j = if dir == 0 { cycle(i, steps as usize) } else { (i as i32 + dir).clamp(0, steps as i32 - 1) as usize };
                d.fov = FOV_MIN + 5 * j as u32;
                fx.widescreen = true;
            }
            Item::Cutscenes => {
                // Black bars -> fill -> 4:3 -> black bars.
                let i = if d.cutscenes_43 { 2 } else { usize::from(d.cutscenes_fill) };
                let i = cycle(i, 3);
                (d.cutscenes_43, d.cutscenes_fill) = (i == 2, i == 1);
                fx.widescreen = true;
            }
            Item::Menus => {
                // Wide pictures -> soft sides -> 4:3 -> wide pictures.
                (d.fill_menus, d.wide_pictures) = match (d.fill_menus, d.wide_pictures) {
                    (true, true) => (true, false),
                    (true, false) => (false, false),
                    _ => (true, true),
                };
                fx.widescreen = true;
            }
            Item::TitleScreen => d.title_modern = !d.title_modern,
            Item::PauseScreen => d.pause_modern = !d.pause_modern,
            Item::Movies => {
                // HD <-> Original (the PS2 way of decoding them only made
                // them worse: gone).
                d.hd_movies = !d.hd_movies;
                fx.hud = true;
            }
            Item::Text => {
                d.crisp_text = !d.crisp_text;
                fx.crisp = true;
            }
            Item::ButtonIcons => d.button_icons = !d.button_icons,
            Item::MessageWords => d.message_words = !d.message_words,
            Item::ItemPictures => {
                d.item_pictures = !d.item_pictures;
                fx.crisp = true;
            }
            Item::HudStyle => {
                d.hud_modern = !d.hud_modern;
                fx.hud = true;
            }
            Item::HudRenderer => {
                // PC -> Native -> Original -> PC.
                (d.hud_native, d.hud_pc) = match (d.hud_native, d.hud_pc) {
                    (true, true) => (true, false),
                    (true, false) => (false, false),
                    _ => (true, true),
                };
                fx.hud = true;
            }
            Item::TextureSource => {
                // Loaded once -> PC store -> PS2 memory -> Loaded once.
                (d.tex_store, d.tex_table) = match (d.tex_store, d.tex_table) {
                    (true, true) => (true, false),
                    (true, false) => (false, false),
                    _ => (true, true),
                };
                sor_gs::store::set_enabled(d.tex_store);
                sor_native::textab::set_enabled(d.tex_table);
            }
            Item::Fps => {
                use crate::perf_overlay::Level;
                let i = Level::ALL.iter().position(|&l| l == d.perf).unwrap_or(0);
                d.perf = Level::ALL[cycle(i, Level::ALL.len())];
            }
            Item::FpsGraph => d.frame_graph = !d.frame_graph,
            Item::FpsCap => {
                // Arrows move by 10 (from 0 straight to 30); Enter wraps to no cap.
                let v = d.fps_cap as i32;
                d.fps_cap = if dir == 0 {
                    0
                } else if v == 0 && dir > 0 {
                    30
                } else if v <= 30 && dir < 0 {
                    0
                } else {
                    (((v + 10 * dir) / 10) * 10).clamp(0, crate::display::FPS_CAP_MAX as i32) as u32
                };
            }
            Item::Inbetween => d.inbetween = !d.inbetween,
            Item::FrameTiming => d.free_frames = !d.free_frames,
            Item::KeepSpeed => d.keep_speed = !d.keep_speed,
            Item::EvenPace => d.even_pace = !d.even_pace,
            Item::GameStep => d.live_step = !d.live_step,
            Item::Renderer3d => {
                d.pc_frame = !d.pc_frame;
                fx.hud = true;
            }
            Item::RayTracing => {
                d.ray_tracing = cycle(d.ray_tracing.min(4) as usize, sor_render::RT_LEVELS.len()) as u8;
                fx.rt = true;
            }
            Item::PathTracing => {
                d.path_tracing = !d.path_tracing;
                fx.rt = true;
                // Path tracing at the full output size (anti-aliasing off or
                // TAA: no upscaler) costs ~4x a 4K frame (about 20 fps on an
                // RTX 5080): turning it on picks DLSS at Performance, which
                // the row's help names; the rows stay free to change.
                use sor_render::{AntiAliasing as Aa, UpscaleQuality as Q};
                if d.path_tracing && !matches!(d.anti_aliasing, Aa::Dlss | Aa::Fsr | Aa::Xess | Aa::Fsr1) {
                    d.anti_aliasing = Aa::Dlss;
                    if matches!(d.upscaling, Q::Native | Q::Quality | Q::Balanced) {
                        d.upscaling = Q::Performance;
                    }
                    self.say("Path tracing on: anti-aliasing set to DLSS, upscaling to Performance (path tracing at full size is about 4x slower).");
                }
            }
            Item::RayReconstruction => {
                d.ray_reconstruction = !d.ray_reconstruction;
                fx.rt = true;
            }
            Item::RadianceCache => {
                d.radiance_cache = !d.radiance_cache;
                d.apply_world();
            }
            Item::BlueNoise => {
                d.blue_noise = !d.blue_noise;
                d.apply_world();
            }
            Item::OpacityMicromaps => {
                d.opacity_micromaps = !d.opacity_micromaps;
                d.apply_world();
            }
            Item::ReflectionReuse => {
                d.reflection_reuse = !d.reflection_reuse;
                d.apply_world();
            }
            Item::BounceRays => {
                d.bounce_half = !d.bounce_half;
                d.apply_world();
            }
            Item::SkinScattering => {
                d.skin_sss = (d.skin_sss + 1) % 3;
                d.apply_world();
            }
            Item::RayTracingStyle => {
                d.rt_full = !d.rt_full;
                fx.rt = true;
            }
            Item::Reflections => {
                d.reflections = cycle(d.reflections.min(3) as usize, 4) as u8;
                fx.rt = true;
            }
            Item::AmbientOcclusion => {
                d.ambient_occlusion = cycle(d.ambient_occlusion.min(3) as usize, 4) as u8;
                fx.rt = true;
            }
            Item::DynamicLights => {
                d.dyn_lights = cycle(d.dyn_lights.min(2) as usize, sor_render::DYN_LIGHTS.len()) as u8;
                sor_machine::native::lights::set_enabled(d.fire_lights_read());
                fx.rt = true;
            }
            Item::FireFlicker => {
                d.fire_flicker = !d.fire_flicker;
                sor_machine::native::lights::set_enabled(d.fire_lights_read());
                fx.rt = true;
            }
            Item::LightSources => {
                d.new_lights = !d.new_lights;
                d.apply_world();
            }
            Item::FireArea => {
                d.fire_area = !d.fire_area;
                d.apply_world();
            }
            Item::DynShadows => {
                d.dyn_shadows_full = !d.dyn_shadows_full;
                d.apply_world();
            }
            Item::StableLighting => {
                d.stable_lighting = !d.stable_lighting;
                sor_machine::native::lights::set_enabled(d.fire_lights_read());
                fx.rt = true;
            }
            Item::LampBrightness => {
                // 25..=200 % in steps of 25, wrapping.
                let steps: Vec<u32> = (25..=200).step_by(25).collect();
                let i = steps.iter().position(|&x| x >= d.lamp_bright).unwrap_or(0);
                d.lamp_bright = steps[cycle(i, steps.len())];
                d.apply_world();
            }
            Item::FireEmbers => {
                d.fire_embers = !d.fire_embers;
                sor_machine::native::lights::set_enabled(d.fire_lights_read());
                fx.rt = true;
            }
            Item::AntiAliasing => {
                use sor_render::AntiAliasing as Aa;
                let i = Aa::ALL.iter().position(|&x| x == d.anti_aliasing).unwrap_or(0);
                d.anti_aliasing = Aa::ALL[cycle(i, Aa::ALL.len())];
                fx.rt = true;
            }
            Item::Sharpening => {
                let v = d.sharpening as i32 + 5 * step;
                d.sharpening = v.clamp(0, 100) as u8;
                fx.rt = true;
            }
            Item::FrameGen => {
                use sor_framegen::Mode as M;
                // Vulkan offers up to 4x (5x, 6x and dynamic need D3D12).
                const STEPS: [M; 4] = [M::Off, M::Times(2), M::Times(3), M::Times(4)];
                let i = STEPS.iter().position(|&m| m == d.frame_gen).unwrap_or(0);
                d.frame_gen = STEPS[cycle(i, STEPS.len())];
            }
            Item::Upscaling => {
                use sor_render::UpscaleQuality as Q;
                let i = Q::ALL.iter().position(|&x| x == d.upscaling).unwrap_or(0);
                d.upscaling = Q::ALL[cycle(i, Q::ALL.len())];
                fx.rt = true;
            }
            Item::BloodPools => {
                const STEPS: [u32; 4] = [64, 128, 256, 512];
                let i = STEPS.iter().position(|&n| n == d.blood_pools).unwrap_or(2);
                d.blood_pools = STEPS[cycle(i, STEPS.len())];
            }
            Item::PeopleDetail => {
                d.people_detail = !d.people_detail;
                d.apply_world();
            }
            Item::DrawDistance => {
                use crate::display::DRAW_DISTANCES as C;
                let i = C.iter().position(|&n| n == d.draw_distance).unwrap_or(0);
                d.draw_distance = C[cycle(i, C.len())];
                d.apply_world();
            }
            Item::Textures => {
                d.textures = cycle(d.textures.min(2) as usize, sor_mod::texpack::SET_NAMES.len()) as u8;
                d.apply_world();
            }
            Item::TextureEdges => {
                d.texture_edges = !d.texture_edges;
                d.apply_world();
            }
            Item::Octavianus => {
                use sor_machine::octavian::Mode;
                d.octavian = if d.octavian == Mode::Play { Mode::Skip } else { Mode::Play };
                d.apply_octavian();
            }
            Item::OctCutscenes => {
                d.octavian_cutscenes = !d.octavian_cutscenes;
                d.apply_octavian();
            }
            Item::OctRecap => {
                d.octavian_recap = !d.octavian_recap;
                d.apply_octavian();
            }
            Item::OctCoins => {
                d.octavian_coins = !d.octavian_coins;
                d.apply_octavian();
            }
            Item::GuardSight => {
                use sor_machine::guard_sight::Level;
                let i = Level::ALL.iter().position(|l| *l == d.guard_sight).unwrap_or(0);
                d.guard_sight = Level::ALL[cycle(i, Level::ALL.len())];
                d.apply_octavian();
            }
            Item::TravelMap => {
                use sor_machine::travel::Mode;
                d.travel_map = if d.travel_map == Mode::Menu { Mode::Original } else { Mode::Menu };
                d.apply_travel();
            }
            Item::TravelHub => d.travel_anywhere = !d.travel_anywhere,
            Item::MiniMap => {
                use crate::minimap::Mode as M;
                let i = M::ALL.iter().position(|&m| m == d.minimap).unwrap_or(0);
                d.minimap = M::ALL[cycle(i, M::ALL.len())];
            }
            Item::MiniMapSize => d.minimap_size = cycle((d.minimap_size as usize).min(2), crate::minimap::SIZES.len()) as u8,
            Item::DropPrompt => d.drop_prompt = !d.drop_prompt,
            Item::GuardNotice => {
                d.guard_notice = !d.guard_notice;
                d.apply_octavian();
            }
            Item::GuardAlarm => {
                d.guard_alarm = !d.guard_alarm;
                d.apply_octavian();
            }
            Item::MiniMapRange => d.minimap_range = cycle((d.minimap_range as usize).min(2), crate::minimap::RANGES.len()) as u8,
            Item::ShadowOverlap => {
                d.shadow_merge = !d.shadow_merge;
                d.apply_world();
            }
            Item::Meshlets => {
                d.meshlets = !d.meshlets;
                d.apply_world();
            }
            Item::TextureCompression => {
                d.texture_compression = !d.texture_compression;
                d.apply_world();
            }
            Item::Bodies => {
                use sor_machine::native::bodies::CAPS;
                let i = CAPS.iter().position(|&n| n == d.bodies).unwrap_or(0);
                d.bodies = CAPS[cycle(i, CAPS.len())];
                sor_machine::native::bodies::set_cap(d.bodies);
            }
            Item::Cloth => {
                d.cloth = !d.cloth;
                sor_machine::native::cloth::set_enabled(d.cloth);
            }
            Item::DetailedCrowd => {
                d.crowd = !d.crowd;
                sor_machine::native::crowd::set_enabled(d.crowd);
            }
            Item::StreetCrowd => {
                d.street_crowd = !d.street_crowd;
                sor_machine::native::street::set_enabled(d.street_crowd);
            }
            Item::CrowdRt => {
                d.crowd_rt = cycle(d.crowd_rt.min(2) as usize, crate::display::CROWD_RT_NAMES.len()) as u8;
                d.apply_world();
            }
            Item::Foliage => {
                d.foliage = !d.foliage;
                sor_render::set_foliage(d.foliage);
            }
            Item::Relief => {
                d.relief = !d.relief;
                sor_render::set_relief(d.relief);
            }
            Item::FullFont => {
                d.full_font = !d.full_font;
                sor_machine::pctext::set_full_font(d.full_font);
            }
            Item::Parallax => {
                d.parallax = cycle(d.parallax.min(3) as usize, sor_render::PARALLAX_LEVELS.len()) as u8;
                fx.rt = true;
            }
            Item::Materials => {
                d.materials = !d.materials;
                fx.rt = true;
            }
            Item::HdModels => {
                d.hd_models = !d.hd_models;
                fx.rt = true;
            }
            Item::OctavianusLook => {
                // Male, Female, then the imported models.
                let imported = imported_looks("octavianus");
                let cur = match imported.iter().position(|l| l.id == d.octavianus_model) {
                    Some(i) if !d.octavianus_model.is_empty() => i + 2,
                    _ => usize::from(d.octavianus_female),
                };
                match cycle(cur, imported.len() + 2) {
                    0 => (d.octavianus_female, d.octavianus_model) = (false, String::new()),
                    1 => (d.octavianus_female, d.octavianus_model) = (true, String::new()),
                    i => d.octavianus_model = imported[i - 2].id.clone(),
                }
                d.apply_world();
                fx.rt = true;
            }
            Item::CharacterLook(k) => {
                // Original, then the imported models of that character.
                if let Some(c) = other_characters().get(k as usize).cloned() {
                    let imported = imported_looks(&c);
                    let now = d.character_models.get(&c).cloned().unwrap_or_default();
                    let cur = imported.iter().position(|l| l.id == now).map_or(0, |i| i + 1);
                    match cycle(cur, imported.len() + 1) {
                        0 => {
                            d.character_models.remove(&c);
                        }
                        i => {
                            d.character_models.insert(c, imported[i - 1].id.clone());
                        }
                    }
                    d.apply_world();
                    fx.rt = true;
                }
            }
            Item::AgrippaLook => {
                // Original, then the imported models.
                let imported = imported_looks("agrippa");
                let cur = imported.iter().position(|l| l.id == d.agrippa_model).map_or(0, |i| i + 1);
                d.agrippa_model = match cycle(cur, imported.len() + 1) {
                    0 => String::new(),
                    i => imported[i - 1].id.clone(),
                };
                d.apply_world();
                fx.rt = true;
            }
            Item::EyeGloss => {
                d.eye_gloss = !d.eye_gloss;
                fx.rt = true;
            }
            Item::Sweat => {
                d.sweat = cycle(d.sweat.min(2) as usize, 3) as u8;
                fx.rt = true;
            }
            Item::SkinBlood => {
                d.skin_blood = cycle(d.skin_blood.min(2) as usize, 3) as u8;
                sor_machine::native::blood::set_enabled(d.skin_blood > 0);
                fx.rt = true;
            }
            Item::StrandHair => {
                d.strand_hair = !d.strand_hair;
                fx.rt = true;
            }
            Item::Footprints => {
                d.world.footprints = !d.world.footprints;
                fx.rt = true;
            }
            Item::SmokeLook => {
                d.smoke_realistic = !d.smoke_realistic;
                sor_machine::native::lights::set_enabled(d.fire_lights_read());
                fx.rt = true;
            }
            Item::BloodLook => {
                d.blood_decals = !d.blood_decals;
                sor_machine::native::lights::set_enabled(d.fire_lights_read());
                fx.rt = true;
            }
            Item::Dust => {
                d.world.dust = !d.world.dust;
                fx.rt = true;
            }
            Item::WetSurfaces => {
                d.world.wet = cycle(d.world.wet.min(3) as usize, sor_render::WET_LEVELS.len()) as u8;
                fx.rt = true;
            }
            Item::VolumetricLight => {
                d.world.volume = cycle(d.world.volume.min(3) as usize, sor_render::VOLUME_LEVELS.len()) as u8;
                fx.rt = true;
            }
            Item::CloudShadows => {
                d.world.cloud_shadows = !d.world.cloud_shadows;
                fx.rt = true;
            }
            Item::ToneMapping => {
                d.tone_mapping = cycle(d.tone_mapping.min(2) as usize, sor_render::TONE_MAPPING.len()) as u8;
                fx.rt = true;
            }
            Item::AutoExposure => {
                d.auto_exposure = !d.auto_exposure;
                fx.rt = true;
            }
            Item::Sky => {
                d.sky = if d.sky == 0 { sor_render::SKY_MODERN } else { 0 };
                fx.rt = true;
            }
            Item::Fog => {
                d.fog = cycle(d.fog.min(3) as usize, sor_render::FOG_LEVELS.len()) as u8;
                fx.rt = true;
            }
            Item::MotionBlur3d => {
                d.motion_blur = cycle(d.motion_blur.min(2) as usize, 3) as u8;
                fx.rt = true;
            }
            Item::LensDof => {
                d.depth_of_field = cycle(d.depth_of_field.min(2) as usize, sor_render::DOF_LEVELS.len()) as u8;
                fx.rt = true;
            }
            Item::LensFocus => {
                d.focus_blur = !d.focus_blur;
                fx.rt = true;
            }
            Item::DriftingMist => {
                d.mist = !d.mist;
                fx.rt = true;
            }
            Item::LensGlare => {
                d.lens_glare = cycle(d.lens_glare.min(2) as usize, 3) as u8;
                fx.rt = true;
            }
            Item::Chromatic => {
                d.chromatic = cycle(d.chromatic.min(2) as usize, 3) as u8;
                fx.rt = true;
            }
            Item::Vignette => {
                d.vignette = cycle(d.vignette.min(2) as usize, 3) as u8;
                fx.rt = true;
            }
            Item::Hdr => {
                use sor_render::HdrOut as H;
                let all = [H::Off, H::Hdr10, H::ScRgb];
                let i = all.iter().position(|&x| x == d.hdr).unwrap_or(0);
                d.hdr = all[cycle(i, all.len())];
                fx.rt = true;
            }
            Item::HdrBrightness => {
                // 80..=400 nits in steps of 20, wrapping.
                let steps: Vec<u32> = (80..=400).step_by(20).collect();
                let i = steps.iter().position(|&x| x >= d.hdr_paper).unwrap_or(0);
                d.hdr_paper = steps[cycle(i, steps.len())];
                fx.rt = true;
            }
            Item::VSync => {
                use crate::display::VSync;
                let i = VSync::ALL.iter().position(|&x| x == d.vsync).unwrap_or(0);
                d.vsync = VSync::ALL[cycle(i, VSync::ALL.len())];
                fx.present = true;
            }
            Item::Language => {
                d.language = LANGUAGES[cycle(language_index(d.language), LANGUAGES.len())].0;
                self.say("The new language is used from the next start.");
            }
            Item::Hz => {
                d.sixty_hz = !d.sixty_hz;
                self.say("The game speed changes from the next start.");
            }
            Item::GfxRenderer => {
                use crate::startup::Renderer;
                let i = Renderer::ALL.iter().position(|&r| r == d.startup.renderer).unwrap_or(0);
                d.startup.renderer = Renderer::ALL[cycle(i, Renderer::ALL.len())];
                self.say("The renderer changes from the next start.");
            }
            Item::GfxApi => {
                use crate::startup::Api;
                let i = Api::ALL.iter().position(|&a| a == d.startup.api).unwrap_or(0);
                d.startup.api = Api::ALL[cycle(i, Api::ALL.len())];
                self.say("The graphics API changes from the next start.");
            }
            Item::DebugTools => {
                d.startup.debug_tools = !d.startup.debug_tools;
                self.say("Debug tools change from the next start (F2 opens them).");
            }
            Item::FastTransitions => d.fast_transitions = !d.fast_transitions,
            Item::SeamlessTravel => d.seamless_travel = !d.seamless_travel,
            Item::InstantFades => d.instant_fades = !d.instant_fades,
            Item::FastDecompress => d.fast_decompress = !d.fast_decompress,
            Item::PackLoading => d.pack_background = !d.pack_background,
            Item::SkipLogos => {
                d.skip_logos = !d.skip_logos;
                self.say("Used from the next start.");
            }
            Item::LoadingFacts => d.loading_facts = !d.loading_facts,
            Item::SkipIntro => {
                d.skip_intro = !d.skip_intro;
                self.say("Used from the next start.");
            }
            Item::Delta => {
                d.delta_time = !d.delta_time;
                if !d.delta_time {
                    self.say("Below 60 fps the game now slows down instead of keeping its speed.");
                }
            }
            Item::Sensitivity => {
                let v = slider(item, c, d).unwrap_or(1.0);
                set_slider(item, (v + 0.1 * step as f32).clamp(0.1, 4.0), c, d);
            }
            Item::AudioDevice => crate::audio::options().step_device(step),
            Item::PadSpeaker => crate::audio::options().step_speaker(step),
            Item::Audio3d => crate::audio::options().step_spatial(step),
            Item::Reverb => crate::audio::options().step_reverb(step),
            Item::MusicTiming => {
                let mut o = crate::audio::options();
                o.rt_music = !o.rt_music;
                o.apply_volumes();
            }
            Item::SmoothSound => {
                let mut o = crate::audio::options();
                o.smooth = !o.smooth;
                o.apply_volumes();
            }
            Item::Volume(_) | Item::SpeakerVolume => {
                if dir == 0 {
                    return fx;
                }
                let v = slider(item, c, d).unwrap_or(1.0);
                let (lo, hi, st) = slider_range(item);
                set_slider(item, (v + st * step as f32).clamp(lo, hi), c, d);
            }
            Item::StatRow(_) => return fx,
            Item::ExRow(id) => {
                if dir == 0 && !matches!(crate::modern::row(id).kind, crate::modern::Kind::Action(_) | crate::modern::Kind::Toggle | crate::modern::Kind::Choice(_)) {
                    return fx;
                }
                d.modern.step(id, dir);
            }
            Item::CheatRow(id) => {
                if let Some(n) = d.cheats.step(id, dir) {
                    self.say(n);
                }
            }
            Item::PadRow(id) => {
                let p = &mut *ctx.pad;
                let v = p.get(id, c);
                let nv = match pad::row(id).kind {
                    PadKind2::Header => return fx,
                    PadKind2::Toggle => 1.0 - v,
                    PadKind2::Choice(o) => cycle(v.round() as usize, o.len()) as f32,
                    PadKind2::Slider { min, max, step: st, .. } => {
                        if dir == 0 {
                            return fx;
                        }
                        (((v + st * step as f32) / st).round() * st).clamp(min, max)
                    }
                };
                if p.set(id, nv, c) {
                    c.save();
                }
                fx.pads = true;
            }
            Item::ExtraLevels => {
                d.difficulty.extra = !d.difficulty.extra;
                fx.difficulty = true;
            }
            Item::CustomBase | Item::CustomAi => {
                use sor_machine::difficulty::GAME_ORDER;
                let t = &mut d.difficulty.custom;
                let v = if item == Item::CustomBase { &mut t.base } else { &mut t.ai };
                let i = GAME_ORDER.iter().position(|&l| l == *v).unwrap_or(1);
                *v = GAME_ORDER[cycle(i, GAME_ORDER.len())];
                fx.difficulty = true;
                if item == Item::CustomBase {
                    self.say("The base level is used from the next new game.");
                }
            }
            Item::Strength(_) => {
                let v = slider(item, c, d).unwrap_or(1.0);
                let (lo, hi, st) = slider_range(item);
                set_slider(item, (v + st * step as f32).clamp(lo, hi), c, d);
                fx.effects = true;
            }
            Item::Taken | Item::Dealt | Item::Health | Item::Crowd | Item::Weapons | Item::Healing | Item::Enemies => {
                let v = slider(item, c, d).unwrap_or(1.0);
                let (lo, hi, st) = slider_range(item);
                set_slider(item, (v + st * step as f32).clamp(lo, hi), c, d);
                fx.difficulty = true;
            }
            Item::InvertY => c.invert_y = !c.invert_y,
            // Original -> Orbit -> First person -> Original.
            Item::OrbitCamera => {
                (c.orbit_camera, c.first_person) = match (c.orbit_camera, c.first_person) {
                    (false, _) => (true, false),
                    (true, false) => (true, true),
                    (true, true) => (false, false),
                }
            }
            Item::LockMode => c.lockon_toggle = !c.lockon_toggle,
            Item::LockSize => c.lockon_size = cycle(c.lockon_size.min(2) as usize, 3) as u8,
            Item::LockHealth => c.lockon_life = cycle(c.lockon_life.min(2) as usize, 3) as u8,
            Item::CrouchMode => c.crouch_toggle = !c.crouch_toggle,
            Item::LockMarker => {
                // Off -> PC marker -> the game's icon -> both.
                let g = crate::game_options::get().map_or(false, |g| g.lock_icon);
                let i = usize::from(c.lockon_marker) + 2 * usize::from(g);
                let j = cycle(i, 4);
                c.lockon_marker = j & 1 != 0;
                crate::game_options::set(|g| g.lock_icon = j & 2 != 0);
            }
            Item::GameSubtitles => {
                crate::game_options::set(|g| g.subtitles = !g.subtitles);
            }
            Item::GameTutorial => {
                crate::game_options::set(|g| g.tutorial = !g.tutorial);
            }
            Item::GameViolence => {
                crate::game_options::set(|g| g.violence = !g.violence);
            }
            Item::GameBlood => {
                crate::game_options::set(|g| g.blood = cycle(g.blood.min(2) as usize, 3) as u8);
            }
            Item::CamUd => {
                crate::game_options::set(|g| g.cam_ud_reverse = !g.cam_ud_reverse);
            }
            Item::CamLr => {
                crate::game_options::set(|g| g.cam_lr_reverse = !g.cam_lr_reverse);
            }
            Item::AutoCamera => {
                crate::game_options::set(|g| g.auto_camera = !g.auto_camera);
            }
            Item::AutoLock => {
                crate::game_options::set(|g| g.auto_lock = !g.auto_lock);
            }
            Item::Character => {
                c.set_character(cycle(c.character(), 3));
                fx.pads = true;
            }
            Item::OptionsScreen => c.original_options = !c.original_options,
            Item::Coop => c.local_coop = !c.local_coop,
            Item::CoopTitle => c.coop_title = !c.coop_title,
            Item::CoopKills => c.coop_kills = !c.coop_kills,
            Item::CoopColours => c.coop_colours = !c.coop_colours,
            Item::CoopTags => c.coop_tags = !c.coop_tags,
            Item::CoopCamera => c.coop_split = !c.coop_split,
            Item::OnlineHost => fx.online = Some(OnlineAct::Host),
            Item::OnlineJoin => fx.online = Some(OnlineAct::Join),
            Item::OnlineLeave => fx.online = Some(OnlineAct::Leave),
            Item::OnlineAddress | Item::OnlineName | Item::OnlinePort if dir == 0 => {
                let (row, old) = match item {
                    Item::OnlineAddress => (1, c.online_address.clone()),
                    Item::OnlineName => (2, c.online_name.clone()),
                    _ => (3, c.online_port.to_string()),
                };
                self.edit_old = Some(old);
                EDITING.store(row, std::sync::atomic::Ordering::Relaxed);
                self.say("Type, then Enter (Esc to cancel)");
            }
            Item::OnlinePort => c.online_port = (c.online_port as i32 + dir).clamp(1024, 65535) as u16,
            Item::OnlineRouter => c.online_router = !c.online_router,
            Item::OnlineAddress | Item::OnlineName => {}
            Item::MouseCamera => c.native_camera = !c.native_camera,
            Item::Confirm => c.circle_back = !c.circle_back,
            Item::Skip => c.skip_cutscenes = !c.skip_cutscenes,
            Item::SetupPreset => {
                let j = match current_setup(ctx, self.desktop) {
                    Some(i) => cycle(i, SETUPS.len()),
                    None if step > 0 => 0,
                    None => SETUPS.len() - 1,
                };
                return self.apply_setup(j, ctx);
            }
            Item::GfxPreset | Item::GfxQuality => {
                if item == Item::GfxPreset {
                    crate::gfx_preset::step_style(d, dir);
                } else {
                    crate::gfx_preset::step_quality(d, dir);
                }
                fx.rt = true;
                fx.effects = true;
                fx.hud = true;
                fx.crisp = true;
                fx.widescreen = true;
                self.say(format!("Graphics: {}", crate::gfx_preset::label(d)));
            }
            Item::FxPreset => {
                use crate::display::FxPreset as P;
                let j = match P::CHOICES.iter().position(|&p| p == d.preset()) {
                    Some(i) => cycle(i, P::CHOICES.len()),
                    None if step > 0 => 0,
                    None => P::CHOICES.len() - 1,
                };
                d.apply_preset(P::CHOICES[j]);
                sor_machine::native::cloth::set_enabled(d.cloth);
                sor_machine::native::crowd::set_enabled(d.crowd);
                sor_machine::native::street::set_enabled(d.street_crowd);
                sor_machine::native::lights::set_enabled(d.fire_lights_read());
                sor_render::set_foliage(d.foliage);
                sor_render::set_relief(d.relief);
                if P::CHOICES[j] == P::Original {
                    // The Original effects preset is the game as it was,
                    // stereo included.
                    let mut o = crate::audio::options();
                    if o.spatial != sor_audio::spatial::Mode::Off {
                        o.spatial = sor_audio::spatial::Mode::Off;
                        o.apply_volumes();
                        o.save();
                    }
                }
                fx.effects = true;
                fx.rt = true;
            }
            Item::GameFx(i) => {
                d.game_fx[i] = !d.game_fx[i];
                fx.effects = true;
            }
            Item::Effect(i) => {
                const ORDER: [EffectMode; 3] = [EffectMode::Off, EffectMode::Modern, EffectMode::Original];
                let e = Effect::ALL[i];
                let j = ORDER.iter().position(|&m| m == d.effect(e)).unwrap_or(0);
                d.set_effect(e, ORDER[cycle(j, 3)]);
                fx.effects = true;
            }
            Item::SaveFolder => {
                let mut opts = vec![SaveFolder::Portable, SaveFolder::User];
                opts.extend(d.saves.picked.clone().map(SaveFolder::Path));
                let i = opts.iter().position(|o| *o == d.saves.folder).unwrap_or(0);
                d.saves.folder = opts[cycle(i, opts.len())].clone();
                self.say(MOVE_NOTE);
            }
            Item::Browse => {
                if dir != 0 {
                    return fx;
                }
                let start = d.saves.resolve();
                match pick_folder(&start, self.window.as_deref()) {
                    Some(p) => {
                        d.saves.picked = Some(p.clone());
                        d.saves.folder = SaveFolder::Path(p);
                        self.say(MOVE_NOTE);
                    }
                    None => return fx,
                }
            }
            Item::MoreSaves => d.saves.more_saves = !d.saves.more_saves,
            Item::CardMessages => d.saves.card_messages = !d.saves.card_messages,
            Item::Backups => {
                let i = BACKUPS.iter().position(|&b| b == d.saves.backups).unwrap_or(2);
                d.saves.backups = BACKUPS[cycle(i, BACKUPS.len())];
                self.say("Used from the next start.");
            }
            Item::ExportAssets => {
                if dir != 0 {
                    return fx;
                }
                if crate::asset_export::running() {
                    self.say("Already exporting.");
                } else {
                    crate::asset_export::start();
                    self.say("Exporting in the background; you can keep playing.");
                }
                self.dirty = true;
                return fx;
            }
            Item::ImportAs => {
                let t = crate::char_import::targets();
                let cur = crate::char_import::import_target();
                let i = t.iter().position(|x| *x == cur).unwrap_or(0);
                crate::char_import::set_import_target(t[cycle(i, t.len())].clone());
                self.dirty = true;
                return fx;
            }
            Item::ImportModel => {
                if dir != 0 {
                    return fx;
                }
                if crate::char_import::running() {
                    self.say("Busy: wait for the import or pack to finish.");
                } else {
                    let start = crate::char_import::import_dir();
                    let _ = std::fs::create_dir_all(&start);
                    match pick_model(&start, self.window.as_deref()).or_else(crate::char_import::newest_in_import_dir) {
                        Some(p) => {
                            crate::char_import::start_import(p, crate::char_import::import_target());
                            self.say("Importing in the background; you can keep playing.");
                        }
                        None => self.say(format!("No model picked. Put a .glb, .gltf or .vrm in {} and press again.", start.display())),
                    }
                }
                self.dirty = true;
                return fx;
            }
            Item::PackPick => {
                let m = crate::char_import::packable();
                if !m.is_empty() {
                    let cur = crate::char_import::pack_pick();
                    let i = m.iter().position(|x| *x == cur).map_or(0, |i| cycle(i, m.len()));
                    crate::char_import::set_pack_pick(m[i].clone());
                }
                self.dirty = true;
                return fx;
            }
            Item::PackMod => {
                if dir != 0 {
                    return fx;
                }
                let m = crate::char_import::pack_pick();
                if crate::char_import::running() {
                    self.say("Busy: wait for the import or pack to finish.");
                } else if m.is_empty() {
                    self.say("No mods to pack in the mods folder.");
                } else {
                    crate::char_import::start_pack(m);
                }
                self.dirty = true;
                return fx;
            }
            Item::OpenExport => {
                if dir != 0 {
                    return fx;
                }
                let dir = crate::launcher::extract_dir();
                let _ = std::fs::create_dir_all(&dir);
                if let Err(e) = open_folder(&dir) {
                    self.say(format!("Could not open {}: {e}", dir.display()));
                }
                self.dirty = true;
                return fx;
            }
            Item::OpenSaves => {
                if dir != 0 {
                    return fx;
                }
                let dir = d.saves.resolve();
                let _ = std::fs::create_dir_all(&dir);
                if let Err(e) = open_folder(&dir) {
                    self.say(format!("Could not open {}: {e}", dir.display()));
                }
                self.dirty = true;
                return fx;
            }
            Item::Key(a) => {
                if dir == 0 {
                    self.listen = Some(Listen::Key { action: a, slot: self.slot });
                    self.dirty = true;
                    return fx;
                }
                self.slot = if dir > 0 { 1 } else { 0 };
                self.dirty = true;
                return fx;
            }
            Item::Pad(i) => {
                if dir == 0 {
                    self.listen = Some(Listen::Pad { index: i, since: Instant::now() });
                    self.dirty = true;
                }
                return fx;
            }
            Item::ResetKeys => {
                if dir != 0 {
                    return fx;
                }
                if c.character() > 0 {
                    c.copy_agrippa();
                    fx.pads = true;
                    self.say(format!("{} uses Agrippa's controls again.", crate::game_options::CHARACTERS[c.character()]));
                } else {
                    c.reset_keys();
                    self.say("Keyboard and mouse set back to the defaults.");
                }
            }
            Item::ResetPad => {
                if dir != 0 {
                    return fx;
                }
                if c.character() > 0 {
                    c.copy_agrippa();
                    fx.pads = true;
                    self.say(format!("{} uses Agrippa's controls again.", crate::game_options::CHARACTERS[c.character()]));
                    self.dirty = true;
                    save(item, ctx);
                    return fx;
                }
                c.pad_map = Default::default();
                c.pad_settings = Default::default();
                ctx.pad.reset();
                ctx.pad.save();
                c.circle_back = true;
                fx.pads = true;
                self.say("Controller set back to the defaults.");
            }
        }
        self.dirty = true;
        save(item, ctx);
        fx
    }

    fn clear_binding(&mut self, ctx: &mut Ctx) {
        if let Some(Item::Key(a)) = items(self.tab).get(self.sel).copied() {
            if let Ok(n) = ctx.controls.set_binding(a, self.slot, None) {
                let _ = n;
                ctx.controls.save();
                self.dirty = true;
            }
        }
    }

    fn bind_key(&mut self, input: Input, ctx: &mut Ctx) {
        let Some(Listen::Key { action, slot }) = self.listen else { return };
        self.listen = None;
        match ctx.controls.set_binding(action, slot, Some(input)) {
            Ok(note) => {
                ctx.controls.save();
                match note {
                    Some(n) => self.say(n),
                    None => self.note = None,
                }
            }
            Err(e) => self.say(e),
        }
        self.dirty = true;
    }

    // ------------------------------------------------------------------
    // Input

    /// A key press or release. Returns effects; all keys go to the menu
    /// while it is open.
    pub fn key(&mut self, code: KeyCode, pressed: bool, repeat: bool, ctx: &mut Ctx) -> Effects {
        if !pressed {
            return Effects::default();
        }
        self.settle(ctx);
        if editing() != 0 {
            match code {
                KeyCode::Enter | KeyCode::NumpadEnter if !repeat => self.end_edit(true, ctx),
                KeyCode::Escape | KeyCode::F1 if !repeat => self.end_edit(false, ctx),
                KeyCode::Backspace => {
                    let c = &mut *ctx.controls;
                    match editing() {
                        1 => drop(c.online_address.pop()),
                        2 => drop(c.online_name.pop()),
                        _ => c.online_port /= 10,
                    }
                }
                _ => {
                    if let Some(ch) = key_char(code) {
                        self.edit_char(ch, ctx);
                    }
                }
            }
            self.dirty = true;
            return Effects::default();
        }
        if self.listen.is_some() {
            if repeat {
                return Effects::default();
            }
            match (code, self.listen) {
                (KeyCode::Escape, _) => {
                    self.listen = None;
                    self.dirty = true;
                }
                (_, Some(Listen::Key { .. })) => self.bind_key(Input::Key(code), ctx),
                // Waiting for a controller button: other keys do nothing.
                _ => {}
            }
            return Effects::default();
        }
        // The search box: typing goes into it; arrows still choose and
        // change the rows it found.
        if self.searching {
            match code {
                KeyCode::Escape if !repeat => {
                    self.end_search();
                    return Effects::default();
                }
                KeyCode::Enter | KeyCode::NumpadEnter if !repeat => {
                    self.searching = false;
                    self.dirty = true;
                    return Effects::default();
                }
                KeyCode::Backspace => {
                    self.search.pop();
                    self.run_search(ctx);
                    return Effects::default();
                }
                KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::ArrowLeft | KeyCode::ArrowRight | KeyCode::F1 | KeyCode::Tab | KeyCode::PageUp | KeyCode::PageDown => {}
                _ => {
                    if let Some(ch) = key_char(code) {
                        self.search_char(ch, ctx);
                    }
                    return Effects::default();
                }
            }
        }
        match code {
            KeyCode::KeyF | KeyCode::Slash | KeyCode::NumpadDivide if !repeat => {
                self.start_search();
                return Effects::default();
            }
            KeyCode::Escape if !repeat && self.tab == SEARCH_TAB => {
                self.end_search();
                return Effects::default();
            }
            _ => {}
        }
        let item = items(self.tab).get(self.sel).copied();
        match code {
            KeyCode::Escape | KeyCode::F1 if !repeat => return self.close(),
            KeyCode::ArrowUp | KeyCode::KeyW => self.move_sel(-1),
            KeyCode::ArrowDown | KeyCode::KeyS => self.move_sel(1),
            KeyCode::ArrowLeft | KeyCode::KeyA => {
                if let Some(i) = item {
                    return self.adjust(i, -1, ctx);
                }
            }
            KeyCode::ArrowRight | KeyCode::KeyD => {
                if let Some(i) = item {
                    return self.adjust(i, 1, ctx);
                }
            }
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space if !repeat => {
                if let Some(i) = item {
                    return self.adjust(i, 0, ctx);
                }
            }
            KeyCode::Delete | KeyCode::Backspace if !repeat => self.clear_binding(ctx),
            KeyCode::KeyQ | KeyCode::PageUp if !repeat => return self.step_tab(-1),
            KeyCode::KeyE | KeyCode::PageDown | KeyCode::Tab if !repeat => return self.step_tab(1),
            _ if !repeat && ctx.controls.bindings(13).contains(&Input::Key(code)) => return self.step_tab(-1),
            _ if !repeat && ctx.controls.bindings(14).contains(&Input::Key(code)) => return self.step_tab(1),
            KeyCode::BracketLeft if !repeat => self.step_group(-1),
            KeyCode::BracketRight if !repeat => self.step_group(1),
            KeyCode::Home => {
                self.first_selectable();
                self.dirty = true;
            }
            _ => {}
        }
        Effects::default()
    }

    /// A text row or the search box is taking typed text.
    pub fn wants_text(&self) -> bool {
        self.open && (editing() != 0 || self.searching)
    }

    /// Text typed with the keyboard (layout and Shift applied): goes into
    /// the row being typed, or the search box.
    pub fn type_text(&mut self, text: &str, ctx: &mut Ctx) {
        self.settle(ctx);
        for ch in text.chars() {
            if editing() != 0 {
                self.edit_char(ch, ctx);
            } else if self.searching {
                self.search_char(ch, ctx);
            }
        }
        self.dirty = true;
    }

    fn search_char(&mut self, ch: char, ctx: &mut Ctx) {
        if self.search.chars().count() < 40 {
            self.search.push(ch);
            self.run_search(ctx);
        }
    }

    /// One typed character into the Online text row being typed.
    fn edit_char(&mut self, ch: char, ctx: &mut Ctx) {
        let c = &mut *ctx.controls;
        match editing() {
            1 if !ch.is_whitespace() && c.online_address.len() < 64 => c.online_address.push(ch),
            2 if c.online_name.chars().count() < crate::online::NAME_MAX => c.online_name.push(ch),
            3 => {
                if let Some(d) = ch.to_digit(10) {
                    let p = c.online_port as u32 * 10 + d;
                    c.online_port = if p > 65535 { d as u16 } else { p as u16 };
                }
            }
            _ => {}
        }
        self.dirty = true;
    }

    /// Stops typing in the Online text row: `keep` keeps the text (Enter,
    /// a click elsewhere, the controller's confirm), else the old text
    /// comes back (Esc, the controller's back).
    fn end_edit(&mut self, keep: bool, ctx: &mut Ctx) {
        let row = editing();
        if row == 0 {
            return;
        }
        EDITING.store(0, std::sync::atomic::Ordering::Relaxed);
        let c = &mut *ctx.controls;
        match (keep, self.edit_old.take()) {
            (false, Some(old)) => match row {
                1 => c.online_address = old,
                2 => c.online_name = old,
                _ => c.online_port = old.parse().unwrap_or(crate::online::DEFAULT_PORT),
            },
            _ => self.edit_fix = true,
        }
        self.settle(ctx);
        self.dirty = true;
    }

    /// Tidies the Online text rows after typing ended.
    fn settle(&mut self, ctx: &mut Ctx) {
        if std::mem::take(&mut self.edit_fix) {
            let c = &mut *ctx.controls;
            c.online_address = c.online_address.trim().to_string();
            c.online_name = crate::online::clean_name(&c.online_name);
            c.online_port = c.online_port.max(1024);
            c.save();
        }
    }

    /// Pointer moved, in window pixels.
    pub fn cursor(&mut self, p: Option<(f32, f32)>, ctx: &mut Ctx) -> Effects {
        self.mouse = p;
        let strip = p.and_then(|p| {
            self.strip_hits.iter().find(|(r, _)| p.0 >= r[0] && p.0 < r[0] + r[2] && p.1 >= r[1] && p.1 < r[1] + r[3])
        });
        let strip = strip.map(|x| x.1);
        if strip != self.strip_hover {
            self.strip_hover = strip;
            self.dirty = true;
        }
        if !self.open {
            return Effects::default();
        }
        if self.bar_drag.is_some() {
            if let Some(q) = self.mouse_design() {
                self.bar_to(q.1);
            }
            return Effects::default();
        }
        if let Some(row) = self.drag {
            return self.drag_to(row, ctx);
        }
        if self.listen.is_none() {
            if let Some(Hit::Row(r, part)) = self.hit() {
                if r != self.sel || (part >= 10 && part < 20 && (part - 10) as usize != self.slot) {
                    self.sel = r;
                    if part >= 10 && part < 20 {
                        self.slot = (part - 10) as usize;
                    }
                    self.dirty = true;
                }
            }
        }
        Effects::default()
    }

    /// The PC tab under the pointer on the tab row drawn over the game's
    /// Options screen, if any.
    pub fn strip_hovered(&self) -> Option<usize> {
        self.strip_hover
    }

    fn hit(&self) -> Option<Hit> {
        let p = self.mouse?;
        let q = ((p.0 - self.origin.0) / self.scale, (p.1 - self.origin.1) / self.scale);
        self.hits.iter().rev().find(|(r, _)| r.has(q)).map(|(_, h)| *h)
    }

    fn drag_to(&mut self, row: usize, ctx: &mut Ctx) -> Effects {
        let Some(p) = self.mouse else { return Effects::default() };
        let item = items(self.tab)[row];
        if needs(item, ctx).is_some() {
            return Effects::default();
        }
        let x = (p.0 - self.origin.0) / self.scale;
        let (b0, b1) = slider_bar(self.tab);
        let t = ((x - b0) / (b1 - b0)).clamp(0.0, 1.0);
        if let Item::ExRow(id) = item {
            let crate::modern::Kind::Percent { min, max, step } = crate::modern::row(id).kind else { return Effects::default() };
            let v = (((min + t * (max - min)) / step).round() * step).clamp(min, max);
            ctx.display.modern.set(id, v);
            ctx.display.modern.save();
            self.dirty = true;
            return Effects::default();
        }
        if let Item::PadRow(id) = item {
            let PadKind2::Slider { min, max, step, .. } = pad::row(id).kind else { return Effects::default() };
            let v = (((min + t * (max - min)) / step).round() * step).clamp(min, max);
            if ctx.pad.set(id, v, ctx.controls) {
                ctx.controls.save();
            }
            self.dirty = true;
            return Effects { pads: true, ..Default::default() };
        }
        let (lo, hi, st) = slider_range(item);
        let v = ((lo + t * (hi - lo)) / st).round() * st;
        set_slider(item, v.clamp(lo, hi), ctx.controls, ctx.display);
        self.dirty = true;
        if PERCENTS.contains(&item) || item == Item::Enemies {
            return Effects { difficulty: true, ..Default::default() };
        }
        if matches!(item, Item::Strength(_)) {
            return Effects { effects: true, ..Default::default() };
        }
        if item == Item::FpsCap || matches!(item, Item::Volume(_) | Item::SpeakerVolume) {
            return Effects::default();
        }
        if item == Item::Sharpening {
            return Effects { rt: true, ..Default::default() };
        }
        Effects { pads: item != Item::Sensitivity, ..Default::default() }
    }

    /// A mouse button. While open, the menu takes every click.
    pub fn mouse_button(&mut self, b: MouseButton, pressed: bool, ctx: &mut Ctx) -> Effects {
        self.settle(ctx);
        if !pressed {
            if b == MouseButton::Left {
                if self.bar_drag.take().is_some() {
                    self.dirty = true;
                }
                if let Some(row) = self.drag.take() {
                    let item = items(self.tab)[row];
                    save(item, ctx);
                }
            }
            return Effects::default();
        }
        if let Some(Listen::Key { .. }) = self.listen {
            self.bind_key(Input::Mouse(b), ctx);
            return Effects::default();
        }
        if self.listen.is_some() {
            // A click cancels waiting for a controller button.
            self.listen = None;
            self.dirty = true;
            return Effects::default();
        }
        if b == MouseButton::Right {
            return self.close();
        }
        if b != MouseButton::Left {
            return Effects::default();
        }
        let hit = self.hit();
        // A click anywhere but the row being typed keeps the text, like
        // Enter; a click on that row leaves the caret there.
        if editing() != 0 {
            let typed_row = items(self.tab).iter().position(|&i| edit_row(i) == editing());
            if matches!(hit, Some(Hit::Row(r, _)) if Some(r) == typed_row) {
                return Effects::default();
            }
            self.end_edit(true, ctx);
        }
        if hit != Some(Hit::Search) && self.searching {
            self.searching = false;
            self.dirty = true;
        }
        match hit {
            Some(Hit::Search) => {
                self.start_search();
                Effects::default()
            }
            Some(Hit::Close) => self.close(),
            Some(Hit::Tab(t)) => self.click_tab(t),
            Some(Hit::Group(g)) => {
                self.jump_group(g);
                Effects::default()
            }
            Some(Hit::Bar) => {
                if let Some(q) = self.mouse_design() {
                    let n = items(self.tab).len();
                    let vis = self.layout().1;
                    let (top, hgt, th) = self.bar;
                    let ty = top + (hgt - th) * self.scroll as f32 / n.saturating_sub(vis).max(1) as f32;
                    // On the thumb: hold it where grabbed; on the track: centre it there.
                    self.bar_drag = Some(if q.1 >= ty && q.1 < ty + th { q.1 - ty } else { th / 2.0 });
                    self.bar_to(q.1);
                    self.dirty = true;
                }
                Effects::default()
            }
            Some(Hit::Row(r, part)) => {
                self.sel = r;
                let item = items(self.tab)[r];
                self.dirty = true;
                match part {
                    -1 | 1 => self.adjust(item, part, ctx),
                    20 => {
                        self.drag = Some(r);
                        self.drag_to(r, ctx)
                    }
                    p if (10..20).contains(&p) => {
                        self.slot = (p - 10) as usize;
                        self.adjust(item, 0, ctx)
                    }
                    0 if !matches!(item, Item::Key(_)) => self.adjust(item, 0, ctx),
                    _ => Effects::default(),
                }
            }
            None => Effects::default(),
        }
    }

    /// Wheel notches (positive = up).
    pub fn wheel(&mut self, y: f32, ctx: &mut Ctx) {
        if let Some(Listen::Key { .. }) = self.listen {
            self.bind_key(if y > 0.0 { Input::WheelUp } else { Input::WheelDown }, ctx);
            return;
        }
        let n = items(self.tab).len();
        if y > 0.0 {
            self.scroll = self.scroll.saturating_sub(1);
        } else if y < 0.0 {
            self.scroll = (self.scroll + 1).min(n.saturating_sub(self.layout().1));
        }
        self.dirty = true;
    }

    /// Controller input for this frame: held buttons (by position) and the
    /// buttons pressed since last frame. Returns effects, and whether the
    /// menu should open (Select while a game menu is up is handled by the
    /// caller).
    pub fn pad(&mut self, mp: Option<MenuPad>, pressed: Vec<Button>, ctx: &mut Ctx) -> Effects {
        let now = Instant::now();
        let mp = mp.unwrap_or_default();
        let prev = std::mem::replace(&mut self.prev_pad, mp);
        let edge = |a: bool, b: bool| a && !b;
        if let Some(Listen::Pad { index, since }) = self.listen {
            if let Some(&b) = pressed.first() {
                self.listen = None;
                ctx.controls.pad_map.assign(index, b);
                ctx.controls.save();
                self.say(format!(
                    "{} is now {}.",
                    pad_ps2_name(index),
                    button_label(b, Some(pad_kind(ctx)))
                ));
                return Effects { pads: true, ..Default::default() };
            }
            if since.elapsed() > Duration::from_secs(8) {
                self.listen = None;
                self.say("No button pressed; binding unchanged.");
            }
            return Effects::default();
        }
        if self.listen.is_some() {
            return Effects::default();
        }
        self.settle(ctx);
        // A row being typed (on the keyboard): the controller's confirm
        // keeps the text, back puts the old text back; nothing else.
        if editing() != 0 {
            if edge(mp.confirm, prev.confirm) {
                self.end_edit(true, ctx);
            } else if edge(mp.back, prev.back) || edge(mp.close, prev.close) || edge(mp.open, prev.open) {
                self.end_edit(false, ctx);
            }
            return Effects::default();
        }
        let item = items(self.tab).get(self.sel).copied();
        let mut fx = Effects::default();
        if self.reps[0].fire(mp.up, now) {
            self.move_sel(-1);
        }
        if self.reps[1].fire(mp.down, now) {
            self.move_sel(1);
        }
        if let Some(i) = item {
            if self.reps[2].fire(mp.left, now) {
                fx.merge(self.adjust(i, -1, ctx));
            }
            if self.reps[3].fire(mp.right, now) {
                fx.merge(self.adjust(i, 1, ctx));
            }
            if edge(mp.confirm, prev.confirm) {
                fx.merge(self.adjust(i, 0, ctx));
            }
        }
        if edge(mp.clear, prev.clear) {
            self.clear_binding(ctx);
        }
        if edge(mp.prev_tab, prev.prev_tab) {
            fx.merge(self.step_tab(-1));
        }
        if edge(mp.next_tab, prev.next_tab) {
            fx.merge(self.step_tab(1));
        }
        if edge(mp.prev_group, prev.prev_group) {
            self.step_group(-1);
        }
        if edge(mp.next_group, prev.next_group) {
            self.step_group(1);
        }
        if edge(mp.back, prev.back) || edge(mp.close, prev.close) || edge(mp.open, prev.open) {
            fx.merge(self.close());
        }
        fx
    }

    /// Notes the controller's held buttons while the menu is closed, so a
    /// button held when it opens does not count as a press. True when
    /// Select / View was just pressed.
    pub fn idle_pad(&mut self, mp: Option<MenuPad>) -> bool {
        let mp = mp.unwrap_or_default();
        let prev = std::mem::replace(&mut self.prev_pad, mp);
        mp.open && !prev.open
    }

    /// Asks for a repaint (button names or settings changed elsewhere).
    pub fn refresh(&mut self) {
        self.dirty = true;
    }

    // ------------------------------------------------------------------
    // Drawing

    /// Paints the PC pages for a `w` x `h` window. Returns the canvas and
    /// its top-left corner in window pixels.
    pub fn paint(&mut self, w: u32, h: u32, ctx: &Ctx) -> (Canvas, u32, u32) {
        self.dirty = false;
        self.export_seen.set(crate::asset_export::status().0);
        self.import_seen.set(crate::char_import::status().0);
        if self.note.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(4)) {
            self.note = None;
        }
        let s = (w as f32 / 1920.0).min(h as f32 / 1080.0).max(0.4);
        let cw = (PW * s).round() as u32;
        let ch = (PH * s).round() as u32;
        let x0 = w.saturating_sub(cw) / 2;
        let y0 = h.saturating_sub(ch) / 2;
        self.origin = (x0 as f32, y0 as f32);
        self.scale = s;
        let mut hits = Vec::new();
        let mut c = Canvas::new(cw, ch);
        let f = &self.fonts;
        let co = cols(self.tab);
        // All coordinates below are design units, scaled here.
        let r = |v: f32| v * s;

        // The page: torn sepia parchment with Greek-key bands down both
        // sides, the title engraved top left, a darker panel inside.
        // The page is costly to draw, so it is kept per size.
        if self.page.as_ref().map(|p| (p.w, p.h)) != Some((cw, ch)) {
            self.page = Some(page_canvas(cw, ch, s, f));
        }
        c.copy_from(self.page.as_ref().expect("page"));

        // Close button.
        let close_hover = self.mouse_hit_is(Hit::Close);
        let cx = PW - 136.0;
        c.rrect(r(cx), r(40.0), r(36.0), r(36.0), r(4.0), [0.0, 0.0, 0.0, if close_hover { 0.35 } else { 0.18 }]);
        c.rrect_line(r(cx), r(40.0), r(36.0), r(36.0), r(4.0), r(1.5), if close_hover { INK } else { [INK[0], INK[1], INK[2], 0.6] });
        c.text_centred(f, Face::Belleza, r(30.0), r(cx + 18.0), r(68.0), "×", if close_hover { PARCH } else { INK });
        hits.push((Rect { x: cx, y: 40.0, w: 36.0, h: 36.0 }, Hit::Close));

        // Search box, left of the close button.
        {
            let (bx, bw) = (cx - 24.0 - 520.0, 520.0);
            let hover = self.mouse_hit_is(Hit::Search);
            let on = self.searching;
            c.rrect(r(bx), r(40.0), r(bw), r(36.0), r(4.0), [1.0, 0.97, 0.9, if on { 0.35 } else if hover { 0.25 } else { 0.15 }]);
            c.rrect_line(r(bx), r(40.0), r(bw), r(36.0), r(4.0), r(if on { 2.0 } else { 1.5 }), if on { INK } else { [INK[0], INK[1], INK[2], 0.55] });
            // Magnifying glass.
            let (gx, gy) = (bx + 20.0, 56.0);
            c.rrect_line(r(gx - 8.0), r(gy - 8.0), r(15.0), r(15.0), r(7.5), r(2.0), INK);
            c.rect(r(gx + 5.0), r(gy + 5.0), r(7.0), r(2.5), INK);
            let (t, col) = if self.search.is_empty() && !on {
                ("Search settings   (F or /)".to_string(), [INK[0], INK[1], INK[2], 0.6])
            } else if on {
                (format!("{}|", self.search), INK)
            } else {
                (self.search.clone(), INK)
            };
            c.text(f, Face::Belleza, r(23.0), r(bx + 42.0), r(66.0), &t, col);
            hits.push((Rect { x: bx, y: 40.0, w: bw, h: 36.0 }, Hit::Search));
        }

        // Tabs, with the bumper / key names either side.
        let names = self.tab_names();
        let shown = if self.tab == SEARCH_TAB { usize::MAX } else { tab_pos(self.tab) + usize::from(self.embedded) };
        let (lk, rk) = tab_keys(ctx);
        let rw = key_cap_width(f, s, &rk);
        // Between the key hints; each name gets its own width plus an
        // even gap, and the type shrinks a little if they would not fit.
        let (tabs_x0, tabs_x1) = (104.0 + key_cap_width(f, s, &lk) + 28.0, PW - 104.0 - rw - 28.0);
        let (size, slots) = tab_layout(f, s, &names, tabs_x1 - tabs_x0, 23.0, 17.0, 40.0);
        for (i, name) in names.iter().enumerate() {
            let (tx, tw) = (tabs_x0 + slots[i].0, slots[i].1);
            let on = i == shown;
            let hover = self.mouse_hit_is(Hit::Tab(i));
            let col = if on { GOLD } else if hover { PARCH } else { MUTED };
            let up = name.to_uppercase();
            c.text_centred(f, Face::Cinzel, r(size), r(tx + tw / 2.0), r(160.0), &up, col);
            if on || hover {
                let lw = Canvas::measure(f, Face::Cinzel, r(size), &up) / s;
                c.rect(r(tx + tw / 2.0 - lw / 2.0), r(170.0), r(lw), r(if on { 2.5 } else { 1.0 }), if on { GOLD } else { GOLD_DIM });
                if on {
                    c.diamond(r(tx + tw / 2.0), r(171.0), r(5.0), GOLD);
                }
            }
            hits.push((Rect { x: tx, y: 128.0, w: tw, h: 52.0 }, Hit::Tab(i)));
        }
        key_cap(&mut c, f, s, 104.0, 134.0, &lk, GOLD_DIM, GOLD);
        key_cap(&mut c, f, s, PW - 104.0 - rw, 134.0, &rk, GOLD_DIM, GOLD);
        c.rect(r(96.0), r(184.0), r(PW - 192.0), r(1.0), [GOLD_DIM[0], GOLD_DIM[1], GOLD_DIM[2], 0.7]);

        // Sub-tabs: the open tab's groups; a click jumps to one, and the
        // group of the chosen row is lit.
        let (list_y, visible) = self.layout();
        {
            let list = items(self.tab);
            let gs = groups(&list);
            let lines = self.sub_lines();
            if !lines.is_empty() {
                let cur_g = self.current_group();
                let (sx0, sx1) = self.sub_span();
                let (lk, rk) = match ctx.device {
                    Some(k) => (button_label(Button::LeftTrigger2, Some(k)), button_label(Button::RightTrigger2, Some(k))),
                    None => self.group_keys_plain(),
                };
                let (lkw, rkw) = (key_cap_width(f, s, &lk), key_cap_width(f, s, &rk));
                let (gx0, gx1) = (sx0 + lkw + 24.0, sx1 - rkw - 24.0);
                for (ln, idx) in lines.iter().enumerate() {
                    let names: Vec<&str> = idx.iter().map(|&g| group_short(gs[g].1)).collect();
                    let (size, slots) = tab_layout(f, s, &names, gx1 - gx0, SUB_SIZE.max(sub_min(s)), SUB_MIN - 2.0, SUB_GAP);
                    let base = SUB_Y + ln as f32 * SUB_LINE + 25.0;
                    for (k, &g) in idx.iter().enumerate() {
                        let (tx, tw) = (gx0 + slots[k].0, slots[k].1);
                        let on = g == cur_g;
                        let hover = self.mouse_hit_is(Hit::Group(g));
                        let up = names[k].to_uppercase();
                        let col = if on { GOLD } else if hover { PARCH } else { GREY };
                        c.text_centred(f, Face::Cinzel, r(size), r(tx + tw / 2.0), r(base), &up, col);
                        if on || hover {
                            let lw = Canvas::measure(f, Face::Cinzel, r(size), &up) / s;
                            c.rect(r(tx + tw / 2.0 - lw / 2.0), r(base + 6.0), r(lw), r(if on { 2.0 } else { 1.0 }), if on { GOLD } else { GOLD_DIM });
                        }
                        hits.push((Rect { x: tx, y: base - 24.0, w: tw, h: SUB_LINE }, Hit::Group(g)));
                    }
                }
                let ky = SUB_Y + (lines.len() as f32 * SUB_LINE - 30.0) / 2.0;
                key_cap(&mut c, f, s, sx0, ky, &lk, GOLD_DIM, GOLD_DIM);
                key_cap(&mut c, f, s, sx1 - rkw, ky, &rk, GOLD_DIM, GOLD_DIM);
                let rule = SUB_Y + lines.len() as f32 * SUB_LINE + 4.0;
                c.rect(r(sx0), r(rule), r(sx1 - sx0), r(1.0), [GOLD_DIM[0], GOLD_DIM[1], GOLD_DIM[2], 0.4]);
            }
        }

        // The picture on the keyboard and controller tabs.
        let list = items(self.tab);
        let cur = list.get(self.sel).copied();
        match self.tab {
            1 => self.draw_keyboard(&mut c, ctx, cur),
            2 => self.draw_controller(&mut c, ctx, cur),
            _ => {}
        }

        // Rows.
        if self.tab == SEARCH_TAB && list.is_empty() {
            c.text_centred(f, Face::Belleza, r(26.0), r(PW / 2.0), r(list_y + 80.0), &format!("No settings match \"{}\"", self.search), MUTED);
        }
        let end = (self.scroll + visible).min(list.len());
        for (row, li) in (self.scroll..end).enumerate() {
            let item = list[li];
            let y = list_y + row as f32 * ROW_H;
            if let Item::Header(name) = item {
                let up = name.to_uppercase();
                c.text(f, Face::Cinzel, r(19.0), r(co.band0 + 12.0), r(y + 34.0), &up, MUTED);
                let tw = Canvas::measure(f, Face::Cinzel, r(19.0), &up) / s;
                let lx = co.band0 + 24.0 + tw;
                c.rect(r(lx), r(y + 28.0), r(co.vx1 - lx), r(1.0), [GOLD_DIM[0], GOLD_DIM[1], GOLD_DIM[2], 0.5]);
                continue;
            }
            let sel = li == self.sel;
            let dis = self.disabled(item, ctx);
            // Every row sits on a bar, as in the game's Options; the lit
            // one is pale with dark ink, and the gladius points at it.
            c.rect(r(co.band0), r(y + 2.0), r(co.band1 - co.band0), r(ROW_H - 4.0), if sel { RED } else { BAR });
            c.rect(r(co.band0), r(y + ROW_H - 2.0), r(co.band1 - co.band0), r(1.0), [INK[0], INK[1], INK[2], 0.35]);
            if sel {
                c.rect(r(co.band0), r(y + 2.0), r(3.0), r(ROW_H - 4.0), INK);
                c.image_rotated(&self.gladius, 96, 96, r(co.band0 - 50.0), r(y - 2.0), r(54.0), 135f32.to_radians());
            }
            hits.push((Rect { x: co.band0, y, w: co.vx0 - co.band0, h: ROW_H }, Hit::Row(li, 30)));
            let lc = if dis { GREY } else if sel { INK } else { PARCH };
            let lw = c.text(f, Face::Belleza, r(26.0), r(co.label), r(y + 34.0), &label(item, ctx.device), lc) / s;
            // The PS2 button behind a key binding, small and muted.
            let ps2 = match item {
                Item::Key(a) => Some(a),
                Item::Pad(i) => Some(9 + i),
                _ => None,
            };
            if let Some(a) = ps2 {
                if let Some(p) = ACTION_PS2[a] {
                    let pw = Canvas::measure(f, Face::Belleza, r(17.0), p) / s;
                    if crate::input::action_label(crate::input::live_character(), a) != p && co.label + lw + 10.0 + pw < co.vx0 - 8.0 {
                        let pc = if sel { [INK[0], INK[1], INK[2], 0.6] } else { GREY };
                        c.text(f, Face::Belleza, r(17.0), r(co.label + lw + 10.0), r(y + 33.0), p, pc);
                    }
                }
            }
            self.paint_value(&mut c, &mut hits, li, item, y, sel, dis, ctx);
        }
        // Scroll bar: drag the thumb, or click the track to jump there.
        let mut new_bar = None;
        if list.len() > visible {
            let (top, hgt) = (list_y + 4.0, visible as f32 * ROW_H - 8.0);
            let sx = co.band1 + 14.0;
            c.rect(r(sx), r(top), r(3.0), r(hgt), [GOLD_DIM[0], GOLD_DIM[1], GOLD_DIM[2], 0.35]);
            let th = (hgt * visible as f32 / list.len() as f32).max(24.0);
            let ty = top + (hgt - th) * self.scroll as f32 / (list.len() - visible) as f32;
            let lit = self.bar_drag.is_some() || self.mouse_hit_is(Hit::Bar);
            if lit {
                c.rect(r(sx - 4.0), r(ty), r(11.0), r(th), GOLD);
            } else {
                c.rect(r(sx - 2.0), r(ty), r(7.0), r(th), GOLD_DIM);
            }
            new_bar = Some((top, hgt, th));
            hits.push((Rect { x: sx - 12.0, y: top, w: 28.0, h: hgt }, Hit::Bar));
        }

        // Help line (or a note), footer rule and key hints.
        let line = list_y + visible as f32 * ROW_H + 8.0;
        c.rect(r(96.0), r(line), r(PW - 192.0), r(1.0), [GOLD_DIM[0], GOLD_DIM[1], GOLD_DIM[2], 0.7]);
        let help = match (&self.note, self.listen) {
            (_, Some(Listen::Key { action, .. })) => format!(
                "Press a key or mouse button for {}. Esc cancels.",
                crate::input::action_label(crate::input::live_character(), action)
            ),
            (_, Some(Listen::Pad { index, .. })) => format!(
                "Press a controller button for {}. Esc or a click cancels.",
                crate::input::action_label(crate::input::live_character(), 9 + index)
            ),
            (Some((n, _)), None) => n.clone(),
            (None, None) => cur.map_or(String::new(), |i| match needs(i, ctx) {
                Some(p) => format!("Needs {p} on. {}", help(i, ctx)),
                None => help(i, ctx),
            }),
        };
        let help_col = if self.note.is_some() || self.listen.is_some() { GOLD } else { MUTED };
        // Wrapped to the panel; as many lines as fit above the footer.
        let mut hy = line + 34.0;
        let lines = wrap(f, s, Face::Belleza, 22.0, &help, PW - 240.0);
        let room = (((PH - 96.0) - hy) / 29.0) as usize + 1;
        for (k, l) in lines.iter().enumerate().take(room) {
            let l = if k + 1 == room && lines.len() > room { format!("{l}…") } else { l.clone() };
            c.text(f, Face::Belleza, r(22.0), r(120.0), r(hy), &l, help_col);
            hy += 29.0;
        }
        c.rect(r(96.0), r(PH - 86.0), r(PW - 192.0), r(1.0), [GOLD_DIM[0], GOLD_DIM[1], GOLD_DIM[2], 0.4]);
        let is_key = matches!(cur, Some(Item::Key(_)));
        let back = if self.embedded { "Back" } else { "Close" };
        let hints: Vec<(String, &str)> = match ctx.device {
            None => {
                let mut v = vec![("Arrows".to_string(), "Choose"), ("Enter".into(), "Select")];
                if is_key {
                    v.push(("Del".into(), "Clear"));
                }
                v.push(("Esc".into(), back));
                v
            }
            Some(k) => {
                let b = |x| button_label(x, Some(k));
                let mut v = vec![("D-pad".to_string(), "Choose"), (b(Button::South), "Select")];
                if is_key {
                    v.push((b(Button::West), "Clear"));
                }
                v.push((b(Button::East), back));
                v
            }
        };
        let mut x = PW - 120.0;
        for (key, what) in hints.iter().rev() {
            let ww = Canvas::measure(f, Face::Belleza, r(21.0), what) / s;
            x -= ww;
            c.text(f, Face::Belleza, r(21.0), r(x), r(PH - 50.0), what, PARCH);
            let kw = key_cap_width(f, s, key);
            x -= kw + 8.0;
            key_cap(&mut c, f, s, x, PH - 72.0, key, GOLD_DIM, GOLD);
            x -= 28.0;
        }
        c.text(f, Face::Belleza, r(19.0), r(120.0), r(PH - 50.0), "Changes are saved as you go", MUTED);
        if let Some(b) = new_bar {
            self.bar = b;
        }
        self.hits = hits;
        (c, x0, y0)
    }

    fn mouse_hit_is(&self, h: Hit) -> bool {
        self.hit() == Some(h)
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_value(&self, c: &mut Canvas, hits: &mut Vec<(Rect, Hit)>, li: usize, item: Item, y: f32, sel: bool, dis: bool, ctx: &Ctx) {
        let f = &self.fonts;
        let s = self.scale;
        let r = |v: f32| v * s;
        let Cols { vx0, vx1, .. } = cols(self.tab);
        let mid = y + ROW_H / 2.0;
        let vc = if dis { GREY } else if sel { INK } else { PARCH };
        match item {
            Item::Key(a) => {
                let binds = ctx.controls.bindings(a);
                let sw = (vx1 - vx0 - 12.0) / 2.0;
                for slot in 0..2 {
                    let sx = vx0 + slot as f32 * (sw + 12.0);
                    let listening = self.listen == Some(Listen::Key { action: a, slot });
                    let on = sel && self.slot == slot;
                    let border = if listening || on { GOLD } else { GOLD_DIM };
                    c.rect(r(sx), r(y + 7.0), r(sw), r(36.0), rgb(0x3e2f22, if on { 0.95 } else { 0.7 }));
                    c.frame(r(sx), r(y + 7.0), r(sw), r(36.0), r(if on { 2.0 } else { 1.0 }), border);
                    let (t, col) = if listening {
                        ("Press a key…".to_string(), GOLD)
                    } else {
                        match binds.get(slot) {
                            Some(&i) => (display_name(i), if on { GOLD } else { PARCH }),
                            None => ("—".to_string(), GREY),
                        }
                    };
                    c.text_centred(f, Face::Belleza, r(21.0), r(sx + sw / 2.0), r(y + 33.0), &t, col);
                    hits.push((Rect { x: sx, y, w: sw, h: ROW_H }, Hit::Row(li, 10 + slot as i32)));
                }
            }
            Item::Pad(i) => {
                let listening = matches!(self.listen, Some(Listen::Pad { index, .. }) if index == i);
                let b = ctx.controls.pad_map.0[i];
                let t = if listening { "Press a button…".to_string() } else { button_label(b, Some(pad_kind(ctx))) };
                let border = if listening || sel { GOLD } else { GOLD_DIM };
                c.rect(r(vx0), r(y + 7.0), r(vx1 - vx0), r(36.0), rgb(0x3e2f22, if sel { 0.95 } else { 0.7 }));
                c.frame(r(vx0), r(y + 7.0), r(vx1 - vx0), r(36.0), r(if sel { 2.0 } else { 1.0 }), border);
                c.text_centred(f, Face::Belleza, r(22.0), r((vx0 + vx1) / 2.0), r(y + 33.0), &t, if listening || sel { GOLD } else { PARCH });
                hits.push((Rect { x: vx0, y, w: vx1 - vx0, h: ROW_H }, Hit::Row(li, 10)));
            }
            Item::ResetKeys | Item::ResetPad | Item::Browse | Item::OpenSaves | Item::ExportAssets | Item::OpenExport | Item::ImportModel | Item::PackMod => {
                let (bx, bw) = (vx0 + (vx1 - vx0) * 0.2, (vx1 - vx0) * 0.6);
                c.rect(r(bx), r(y + 7.0), r(bw), r(36.0), rgb(0x3e2f22, if sel { 0.95 } else { 0.7 }));
                c.frame(r(bx), r(y + 7.0), r(bw), r(36.0), r(1.5), if sel { GOLD } else { GOLD_DIM });
                c.text_centred(f, Face::Cinzel, r(19.0), r(bx + bw / 2.0), r(y + 32.0), button_text(item), if sel { GOLD } else { PARCH });
                hits.push((Rect { x: bx, y, w: bw, h: ROW_H }, Hit::Row(li, 0)));
            }
            Item::Sensitivity | Item::Taken | Item::Dealt | Item::Health | Item::Crowd | Item::Weapons | Item::Healing | Item::Enemies | Item::Strength(_) | Item::FpsCap | Item::Volume(_) | Item::SpeakerVolume | Item::Sharpening => {
                let v = slider(item, ctx.controls, ctx.display).unwrap_or(0.0);
                let (lo, hi, _) = slider_range(item);
                let txt = match item {
                    Item::Sensitivity => format!("{v:.1}"),
                    Item::Sharpening if v < 0.005 => "Off".to_string(),
                    Item::FpsCap if v < 1.0 => "No cap".to_string(),
                    Item::FpsCap => format!("{v:.0} fps"),
                    _ => format!("{:.0}%", v * 100.0),
                };
                self.draw_slider(c, hits, li, y, sel, ((v - lo) / (hi - lo)).clamp(0.0, 1.0), &txt, vc);
            }
            Item::ExRow(id) if matches!(crate::modern::row(id).kind, crate::modern::Kind::Percent { .. }) => {
                let crate::modern::Kind::Percent { min, max, .. } = crate::modern::row(id).kind else { return };
                let v = ctx.display.modern.get(id);
                let txt = ctx.display.modern.text(id);
                self.draw_slider(c, hits, li, y, sel, ((v - min) / (max - min)).clamp(0.0, 1.0), &txt, vc);
            }
            Item::PadRow(id) if matches!(pad::row(id).kind, PadKind2::Slider { .. }) => {
                let PadKind2::Slider { min, max, .. } = pad::row(id).kind else { return };
                let v = ctx.pad.get(id, ctx.controls);
                let txt = ctx.pad.text(id, ctx.controls);
                self.draw_slider(c, hits, li, y, sel, ((v - min) / (max - min)).clamp(0.0, 1.0), &txt, vc);
            }
            Item::StatRow(_) => {
                // Read only: the value alone.
                let t = value(item, ctx, &self.resolutions, self.desktop);
                c.text_centred(f, Face::Belleza, r(25.0), r((vx0 + vx1) / 2.0), r(y + 34.0), &t, vc);
            }
            _ => {
                // A choice: arrows either side of the value.
                let t = value(item, ctx, &self.resolutions, self.desktop);
                c.text_centred(f, Face::Belleza, r(25.0), r((vx0 + vx1) / 2.0), r(y + 34.0), &t, vc);
                let ac = if dis { GREY } else if sel { INK } else { GOLD_DIM };
                let (l, rr) = (vx0 + 14.0, vx1 - 14.0);
                c.triangle((r(l), r(mid)), (r(l + 12.0), r(mid - 9.0)), (r(l + 12.0), r(mid + 9.0)), ac);
                c.triangle((r(rr), r(mid)), (r(rr - 12.0), r(mid + 9.0)), (r(rr - 12.0), r(mid - 9.0)), ac);
                hits.push((Rect { x: vx0 + 60.0, y, w: vx1 - vx0 - 120.0, h: ROW_H }, Hit::Row(li, 0)));
                hits.push((Rect { x: vx0 - 10.0, y, w: 70.0, h: ROW_H }, Hit::Row(li, -1)));
                hits.push((Rect { x: vx1 - 60.0, y, w: 70.0, h: ROW_H }, Hit::Row(li, 1)));
            }
        }
    }

    /// A slider row's bar, knob and value text (`t`: 0..1 along the bar).
    #[allow(clippy::too_many_arguments)]
    fn draw_slider(&self, c: &mut Canvas, hits: &mut Vec<(Rect, Hit)>, li: usize, y: f32, sel: bool, t: f32, txt: &str, vc: Rgba) {
        let (f, s) = (&self.fonts, self.scale);
        let r = |v: f32| v * s;
        let mid = y + ROW_H / 2.0;
        let vx1 = cols(self.tab).vx1;
        let (b0, b1) = slider_bar(self.tab);
        c.rect(r(b0), r(mid - 3.0), r(b1 - b0), r(6.0), [0.0, 0.0, 0.0, 0.5]);
        c.frame(r(b0), r(mid - 3.0), r(b1 - b0), r(6.0), r(1.0), GOLD_DIM);
        c.rect(r(b0), r(mid - 3.0), r((b1 - b0) * t), r(6.0), if sel { INK } else { GOLD_DIM });
        c.diamond(r(b0 + (b1 - b0) * t), r(mid), r(11.0), if sel { INK } else { PARCH });
        c.text_right(f, Face::Belleza, r(24.0), r(vx1), r(y + 34.0), txt, vc);
        hits.push((Rect { x: b0 - 14.0, y, w: b1 - b0 + 28.0, h: ROW_H }, Hit::Row(li, 20)));
    }

    /// The keyboard and mouse picture: every key bound to the pad shows
    /// what it does; the keys of the chosen row are lit.
    fn draw_keyboard(&self, c: &mut Canvas, ctx: &Ctx, cur: Option<Item>) {
        let f = &self.fonts;
        let s = self.scale;
        let r = |v: f32| v * s;
        let lit: Vec<Input> = match cur {
            Some(Item::Key(a)) => ctx.controls.bindings(a).to_vec(),
            _ => Vec::new(),
        };
        // What each input does: the first action bound to it.
        let action_of = |i: Input| (0..ACTION_LABELS.len()).find(|&a| ctx.controls.bindings(a).contains(&i));
        let (ox, oy, u) = (110.0, 214.0, 40.5);
        for &(code, name, kx, ky, kw) in KEYBOARD {
            let (x, y, w, h) = (ox + kx * u, oy + ky * u, kw * u - 4.0, u - 4.0);
            let inp = Input::Key(code);
            let act = action_of(inp);
            let on = lit.contains(&inp);
            let fill = if on {
                [RED[0], RED[1], RED[2], 0.95]
            } else if act.is_some() {
                rgb(0x3b2a1a, 1.0)
            } else {
                rgb(0x1c1510, 1.0)
            };
            c.rrect(r(x), r(y), r(w), r(h), r(5.0), fill);
            let edge = if on { GOLD } else if act.is_some() { GOLD_DIM } else { rgb(0x4a3d2e, 1.0) };
            c.rrect_line(r(x), r(y), r(w), r(h), r(5.0), r(if on { 2.0 } else { 1.0 }), edge);
            // Keys the PC side keeps for itself.
            let pc = match code {
                KeyCode::Escape => Some("Pause"),
                KeyCode::F1 => Some("Options"),
                KeyCode::F7 => Some("FPS"),
                KeyCode::F8 => Some("Text"),
                KeyCode::F9 => Some("16:9"),
                KeyCode::F11 => Some("Window"),
                _ => None,
            };
            let nc = if act.is_some() || pc.is_some() { PARCH } else { GREY };
            c.text(f, Face::Belleza, r(13.0), r(x + 5.0), r(y + 15.0), name, nc);
            if let (None, Some(t)) = (act, pc) {
                c.text_centred(f, Face::Belleza, r(11.5), r(x + w / 2.0), r(y + h - 6.0), t, MUTED);
            }
            if let Some(a) = act {
                let tag = crate::input::action_tag(crate::input::live_character(), a);
                c.text_centred(f, Face::Belleza, r(12.5), r(x + w / 2.0), r(y + h - 6.0), tag, if on { PARCH } else { GOLD });
            }
        }
        // The mouse, with its bindings listed beside it.
        let (mx, my) = (ox + 40.0, oy + 6.6 * u + 34.0);
        let (mw, mh) = (128.0, 196.0);
        c.rrect(r(mx), r(my), r(mw), r(mh), r(60.0), rgb(0x2a1f15, 1.0));
        c.rrect_line(r(mx), r(my), r(mw), r(mh), r(60.0), r(1.5), GOLD_DIM);
        c.rect(r(mx + mw / 2.0 - 0.75), r(my + 4.0), r(1.5), r(74.0), GOLD_DIM);
        c.rect(r(mx + 6.0), r(my + 78.0), r(mw - 12.0), r(1.5), GOLD_DIM);
        let mouse_parts: [(Input, (f32, f32)); 7] = [
            (Input::Mouse(MouseButton::Left), (mx + 32.0, my + 40.0)),
            (Input::Mouse(MouseButton::Right), (mx + mw - 32.0, my + 40.0)),
            (Input::Mouse(MouseButton::Middle), (mx + mw / 2.0, my + 40.0)),
            (Input::WheelUp, (mx + mw / 2.0, my + 26.0)),
            (Input::WheelDown, (mx + mw / 2.0, my + 54.0)),
            (Input::Mouse(MouseButton::Forward), (mx + 4.0, my + 102.0)),
            (Input::Mouse(MouseButton::Back), (mx + 4.0, my + 132.0)),
        ];
        // Wheel and side buttons.
        c.rrect(r(mx + mw / 2.0 - 9.0), r(my + 20.0), r(18.0), r(40.0), r(9.0), rgb(0x1a130d, 1.0));
        c.rrect_line(r(mx + mw / 2.0 - 9.0), r(my + 20.0), r(18.0), r(40.0), r(9.0), r(1.2), GOLD_DIM);
        for yy in [my + 92.0, my + 122.0] {
            c.rrect(r(mx - 4.0), r(yy), r(10.0), r(22.0), r(4.0), rgb(0x3b2a1a, 1.0));
            c.rrect_line(r(mx - 4.0), r(yy), r(10.0), r(22.0), r(4.0), r(1.0), GOLD_DIM);
        }
        let names = ["Left click", "Right click", "Middle click", "Wheel up", "Wheel down", "Mouse forward", "Mouse back"];
        let (lx, ly0, step) = (mx + mw + 110.0, my + 2.0, 28.0);
        for (k, &(inp, (px, py))) in mouse_parts.iter().enumerate() {
            let ly = ly0 + k as f32 * step;
            let on = lit.contains(&inp);
            let col = if on { GOLD } else { GOLD_DIM };
            c.line((r(px), r(py)), (r(lx - 12.0), r(ly - 6.0)), r(if on { 2.0 } else { 1.0 }), [col[0], col[1], col[2], 0.8]);
            c.diamond(r(px), r(py), r(4.0), col);
            let what = action_of(inp).map_or("—", |a| crate::input::action_label(crate::input::live_character(), a));
            let w = c.text(f, Face::Belleza, r(17.0), r(lx), r(ly), names[k], if on { GOLD } else { MUTED }) / s;
            c.text(f, Face::Belleza, r(19.0), r(lx + w.max(118.0) + 12.0), r(ly), what, if on { GOLD } else { PARCH });
        }
        c.text(f, Face::Belleza, r(17.0), r(ox), r(my + mh + 40.0), "Click in the game to steer the camera with the mouse; Esc pauses.", GREY);
    }

    /// The controller picture, each button labelled with what it does;
    /// the chosen row's button is lit. The connected pad's own picture
    /// when there is one (pad::art), else a generic pad drawn by position.
    fn draw_controller(&self, c: &mut Canvas, ctx: &Ctx, cur: Option<Item>) {
        let f = &self.fonts;
        let s = self.scale;
        let r = |v: f32| v * s;
        let kind = Some(pad_kind(ctx));
        let map = &ctx.controls.pad_map;
        let lit: Option<Button> = match cur {
            Some(Item::Pad(i)) => Some(map.0[i]),
            _ => None,
        };
        // What a physical button does: the PS2 button mapped to it.
        let toggle = ctx.controls.pad_lock_toggle;
        let does = |b: Button| {
            if toggle == Some(b) {
                return Some("Lock-on (toggle)");
            }
            map.0.iter().position(|&x| x == b).map(|i| crate::input::action_label(crate::input::live_character(), 9 + i))
        };
        let (cx, cy) = (500.0, 470.0);
        let body = rgb(0x2e2218, 1.0);
        let edge = GOLD_DIM;
        // The connected pad's picture, 420 wide and centred where the
        // generic pad sits.
        const PIC_W: f32 = 420.0;
        let pic = pad::art::picture(ctx.pad.model, r(PIC_W).round() as u32);
        let mut pts = pad_points(cx, cy);
        let mut rad = [0.0f32; 16];
        if let Some(p) = &pic {
            let (pw, ph) = (p.w as f32, p.h as f32);
            let (ix, iy) = (cx - PIC_W / 2.0, cy + 10.0 - ph / s / 2.0);
            // image_rotated draws into a pw-wide square, centred.
            c.image_rotated(&p.rgba, p.w, p.h, r(ix).round(), r(iy).round() - (pw - ph) / 2.0, pw, 0.0);
            for (k, pt) in pts.iter_mut().enumerate() {
                if let Some((ax, ay, ar)) = p.anchor(pt.0) {
                    pt.1 = (ix + ax / s, iy + ay / s);
                    rad[k] = ar / s;
                }
            }
        }
        // Triggers and bumpers behind the body.
        for side in [-1.0f32, 1.0] {
            if pic.is_some() {
                break;
            }
            let x = cx + side * 128.0 - 56.0;
            c.rrect(r(x), r(cy - 138.0), r(112.0), r(30.0), r(12.0), rgb(0x241a12, 1.0));
            c.rrect_line(r(x), r(cy - 138.0), r(112.0), r(30.0), r(12.0), r(1.2), edge);
            c.rrect(r(x + 4.0), r(cy - 112.0), r(104.0), r(24.0), r(10.0), rgb(0x30241a, 1.0));
            c.rrect_line(r(x + 4.0), r(cy - 112.0), r(104.0), r(24.0), r(10.0), r(1.2), edge);
        }
        // Body: two grips and the middle.
        for side in [-1.0f32, 1.0] {
            if pic.is_some() {
                break;
            }
            c.ellipse(r(cx + side * 132.0), r(cy + 40.0), r(86.0), r(118.0), body);
            c.ellipse_line(r(cx + side * 132.0), r(cy + 40.0), r(86.0), r(118.0), r(1.5), edge);
        }
        if pic.is_none() {
            c.rrect(r(cx - 190.0), r(cy - 96.0), r(380.0), r(170.0), r(60.0), body);
            c.rrect_line(r(cx - 190.0), r(cy - 96.0), r(380.0), r(170.0), r(60.0), r(1.5), edge);
            // Cover the grip outlines inside the body.
            c.rrect(r(cx - 186.0), r(cy - 92.0), r(372.0), r(162.0), r(56.0), body);
            // A small laurel-gold diamond in the middle.
            c.diamond(r(cx), r(cy - 46.0), r(9.0), GOLD_DIM);
        }

        // Labels down each side, with leader lines.
        for (k, &(b, (px, py), _, side, row)) in pts.iter().enumerate() {
            let on = lit == Some(b);
            let ly = 236.0 + row as f32 * 64.0;
            let ax = if side < 0 { cx - 221.0 } else { cx + 221.0 };
            let col = if on { GOLD } else { GOLD_DIM };
            let t = if on { 2.0 } else { 1.0 };
            // On a picture the line stops at the button's edge, with a dot.
            let (dx, dy) = (ax - px, ly - 6.0 - py);
            let len = (dx * dx + dy * dy).sqrt().max(1.0);
            let (sx, sy) = (px + dx / len * rad[k], py + dy / len * rad[k]);
            c.line((r(sx), r(sy)), (r(ax), r(ly - 6.0)), r(t), [col[0], col[1], col[2], if pic.is_some() { 0.85 } else { 0.7 }]);
            if pic.is_some() {
                c.ellipse(r(sx), r(sy), r(2.5), r(2.5), col);
            }
            c.diamond(r(ax), r(ly - 6.0), r(3.5), col);
            let name = button_label(b, kind);
            let what = does(b).unwrap_or("—");
            let (nc, wc) = if on { (GOLD, GOLD) } else { (GOLD_DIM, PARCH) };
            if side < 0 {
                c.text_right(f, Face::Belleza, r(15.0), r(ax - 10.0), r(ly - 12.0), &name, nc);
                c.text_right(f, Face::Belleza, r(19.0), r(ax - 10.0), r(ly + 12.0), what, wc);
            } else {
                c.text(f, Face::Belleza, r(15.0), r(ax + 10.0), r(ly - 12.0), &name, nc);
                c.text(f, Face::Belleza, r(19.0), r(ax + 10.0), r(ly + 12.0), what, wc);
            }
        }
        // On a picture, a ring around the chosen row's button.
        if let Some(k) = pic.as_ref().and_then(|_| pts.iter().position(|p| lit == Some(p.0))) {
            let (px, py) = pts[k].1;
            let rr = rad[k] + 4.0;
            c.ellipse(r(px), r(py), r(rr), r(rr), [GOLD[0], GOLD[1], GOLD[2], 0.22]);
            c.ellipse_line(r(px), r(py), r(rr), r(rr), r(2.5), GOLD);
        }
        // Every physical button over the leader lines (generic pad only).
        for &(b, (px, py), shape, _, _) in &pts {
            if pic.is_some() {
                break;
            }
            let on = lit == Some(b);
            let used = does(b).is_some();
            let fill = if on { RED } else if used { rgb(0x46331f, 1.0) } else { rgb(0x1e1710, 1.0) };
            let line = if on { GOLD } else { edge };
            match shape {
                Shape::Round(rad) => {
                    c.ellipse(r(px), r(py), r(rad), r(rad), fill);
                    c.ellipse_line(r(px), r(py), r(rad), r(rad), r(if on { 2.5 } else { 1.2 }), line);
                }
                Shape::Pill(w, h) => {
                    c.rrect(r(px - w / 2.0), r(py - h / 2.0), r(w), r(h), r(h / 2.0), fill);
                    c.rrect_line(r(px - w / 2.0), r(py - h / 2.0), r(w), r(h), r(h / 2.0), r(if on { 2.5 } else { 1.2 }), line);
                }
                Shape::Arrow(dx, dy) => {
                    let (w, h) = if dx != 0.0 { (26.0, 22.0) } else { (22.0, 26.0) };
                    c.rrect(r(px - w / 2.0), r(py - h / 2.0), r(w), r(h), r(4.0), fill);
                    c.rrect_line(r(px - w / 2.0), r(py - h / 2.0), r(w), r(h), r(4.0), r(if on { 2.5 } else { 1.2 }), line);
                    let (ax, ay) = (px + dx * 3.0, py + dy * 3.0);
                    let (nx, ny) = (-dy, dx);
                    c.triangle(
                        (r(ax + dx * 6.0), r(ay + dy * 6.0)),
                        (r(ax - dx * 4.0 + nx * 6.0), r(ay - dy * 4.0 + ny * 6.0)),
                        (r(ax - dx * 4.0 - nx * 6.0), r(ay - dy * 4.0 - ny * 6.0)),
                        if on { GOLD } else { MUTED },
                    );
                }
            }
            let sym = if on { PARCH } else { GOLD };
            let face_ps = kind == Some(PadKind::PlayStation)
                && matches!(b, Button::South | Button::East | Button::West | Button::North);
            if face_ps {
                // The four shapes, drawn as simple strokes.
                let k = 6.5;
                match b {
                    Button::North => {
                        let p = [(px, py - k), (px + k * 0.95, py + k * 0.65), (px - k * 0.95, py + k * 0.65)];
                        for i in 0..3 {
                            c.line((r(p[i].0), r(p[i].1)), (r(p[(i + 1) % 3].0), r(p[(i + 1) % 3].1)), r(1.6), sym);
                        }
                    }
                    Button::West => c.rrect_line(r(px - k * 0.8), r(py - k * 0.8), r(k * 1.6), r(k * 1.6), r(0.5), r(1.6), sym),
                    Button::East => c.ellipse_line(r(px), r(py), r(k * 0.85), r(k * 0.85), r(1.6), sym),
                    _ => {
                        c.line((r(px - k * 0.8), r(py - k * 0.8)), (r(px + k * 0.8), r(py + k * 0.8)), r(1.6), sym);
                        c.line((r(px - k * 0.8), r(py + k * 0.8)), (r(px + k * 0.8), r(py - k * 0.8)), r(1.6), sym);
                    }
                }
            } else if matches!(shape, Shape::Round(_)) || matches!(shape, Shape::Pill(..)) {
                let t = short_label(b, kind);
                if !t.is_empty() {
                    let size = if matches!(shape, Shape::Round(r) if r > 20.0) { 15.0 } else { 14.0 };
                    c.text_centred(f, Face::Belleza, r(size), r(px), r(py + 5.0), &t, if on { PARCH } else { GOLD });
                }
            }
        }
        c.text_centred(f, Face::Belleza, r(17.0), r(cx), r(758.0), "Left stick moves; right stick turns the camera.", GREY);
    }

    /// Paints the row of tabs laid over the game's own Options screen, so
    /// the PC pages read as more pages of it. Returns the canvas and where
    /// it goes; `None` hides it.
    pub fn paint_strip(&mut self, show: bool, pic: [f32; 4], ctx: &Ctx) -> Option<(Canvas, u32, u32)> {
        self.dirty = false;
        if !show || self.open {
            self.strip_hits.clear();
            self.strip_hover = None;
            return None;
        }
        // Placed on the game's page, right of its "OPTIONS" title, in
        // the picture's own coordinates (so 4:3 and 16:9 both fit).
        let [px, py, pw, ph] = pic;
        let s = (ph / 1080.0).max(0.4);
        let f = &self.fonts;
        let r = |v: f32| v * s;
        let names: Vec<&str> = std::iter::once(self.game_tab).chain(ORDER.iter().map(|&t| TABS[t])).collect();
        let (lk, rk) = tab_keys(ctx);
        let (lw, rw) = (key_cap_width(f, s, &lk), key_cap_width(f, s, &rk));
        // Wide enough for every name at a comfortable size with even gaps,
        // and never past the picture's right edge.
        let natural: f32 = names.iter().map(|n| Canvas::measure(f, Face::Cinzel, r(20.0), &n.to_uppercase()) / s + 34.0).sum();
        let room = if self.game_tab == PAUSE_TAB { pw / s - 40.0 } else { pw * 0.53 / s };
        let sw = (natural + lw + rw + 44.0).clamp(830.0, room.max(830.0));
        let cw = r(sw).ceil() as u32;
        let ch = r(70.0).ceil() as u32;
        // The pause menu is a small scroll over the live scene, so there
        // the row gets its own parchment band, centred above the scroll.
        let pause = self.game_tab == PAUSE_TAB;
        let mut c = Canvas::new(cw, ch);
        if pause {
            c.rrect(0.0, 0.0, cw as f32, ch as f32, r(10.0), rgb(0xa58b6c, 0.96));
            c.rrect_line(r(3.0), r(3.0), cw as f32 - r(6.0), ch as f32 - r(6.0), r(8.0), r(1.5), [INK[0], INK[1], INK[2], 0.55]);
        } else {
            c.rect(0.0, 0.0, cw as f32, ch as f32, rgb(0x3b2d21, 0.35));
            c.rect(0.0, r(68.0), cw as f32, r(1.5), [INK[0], INK[1], INK[2], 0.6]);
        }
        let ink_dim = [INK[0], INK[1], INK[2], 0.7];
        key_cap(&mut c, f, s, 10.0, 20.0, &lk, ink_dim, PARCH);
        key_cap(&mut c, f, s, sw - 10.0 - rw, 20.0, &rk, ink_dim, PARCH);
        let (x0, y0) = if pause {
            ((px + (pw - cw as f32) / 2.0).max(0.0) as u32, (py + ph * 0.035).max(0.0) as u32)
        } else {
            // Right of the "OPTIONS" title, kept inside the picture.
            let x = (px + pw * 0.455).min(px + pw - cw as f32 - pw * 0.012);
            (x.max(0.0) as u32, (py + ph * 0.115).max(0.0) as u32)
        };
        let inner0 = 10.0 + lw + 14.0;
        let inner1 = sw - 10.0 - rw - 14.0;
        let (size, slots) = tab_layout(f, s, &names, inner1 - inner0, 20.0, 15.0, 26.0);
        self.strip_hits.clear();
        for (i, name) in names.iter().enumerate() {
            let (sx, slot) = (inner0 + slots[i].0, slots[i].1);
            let up = name.to_uppercase();
            let tw = Canvas::measure(f, Face::Cinzel, r(size), &up) / s;
            let tx = sx + (slot - tw) / 2.0;
            let hover = i > 0 && self.strip_hover == Some(ORDER[i - 1]);
            let col = if i == 0 || hover { INK } else { [INK[0], INK[1], INK[2], 0.8] };
            c.text(f, Face::Cinzel, r(size), r(tx), r(43.0), &up, col);
            if i == 0 || hover {
                c.rect(r(tx), r(51.0), r(tw), r(2.0), INK);
            }
            if i == 0 {
                c.diamond(r(tx + tw / 2.0), r(52.0), r(4.5), INK);
                // A thin divider between the game's page and the PC pages.
                c.rect(r(sx + slot + 1.0), r(18.0), r(1.2), r(34.0), [INK[0], INK[1], INK[2], 0.45]);
            } else {
                self.strip_hits.push(([x0 as f32 + r(sx), y0 as f32, r(slot), ch as f32], ORDER[i - 1]));
            }
        }
        Some((c, x0, y0))
    }
}

/// Lays out a row of tab names across `width` design units: the largest
/// type size from `size` down to `min` at which every name fits with at
/// least `gap` between names, the room left shared out evenly. Returns the
/// size and each name's slot (start, width), the name centred in it.
/// Splits `text` into lines no wider than `width` design units.
fn wrap(f: &Fonts, s: f32, face: Face, size: f32, text: &str, width: f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for w in text.split_whitespace() {
        let t = if cur.is_empty() { w.to_string() } else { format!("{cur} {w}") };
        if !cur.is_empty() && Canvas::measure(f, face, size * s, &t) / s > width {
            out.push(std::mem::replace(&mut cur, w.to_string()));
        } else {
            cur = t;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn tab_layout(f: &Fonts, s: f32, names: &[&str], width: f32, size: f32, min: f32, gap: f32) -> (f32, Vec<(f32, f32)>) {
    let widths = |sz: f32| -> Vec<f32> { names.iter().map(|n| Canvas::measure(f, Face::Cinzel, sz * s, &n.to_uppercase()) / s).collect() };
    let mut sz = size;
    let mut w = widths(sz);
    while sz > min && w.iter().sum::<f32>() + gap * names.len() as f32 > width {
        sz -= 0.5;
        w = widths(sz);
    }
    let spare = ((width - w.iter().sum::<f32>()) / names.len().max(1) as f32).max(0.0);
    let mut x = 0.0;
    let slots = w
        .iter()
        .map(|&tw| {
            let slot = (tw + spare, x);
            x += tw + spare;
            (slot.1, slot.0)
        })
        .collect();
    (sz, slots)
}

fn slider_bar(tab: usize) -> (f32, f32) {
    let c = cols(tab);
    (c.vx0 + 20.0, c.vx1 - 90.0)
}

/// Names of the keys or buttons that step tabs (the ones bound to L1 and
/// R1), for the hints beside the tabs.
fn tab_keys(ctx: &Ctx) -> (String, String) {
    match ctx.device {
        // The menus step tabs with the bumpers themselves (gamepad.rs
        // MenuPad), whatever the game's L1/R1 are bound to.
        Some(k) => (button_label(Button::LeftTrigger, Some(k)), button_label(Button::RightTrigger, Some(k))),
        None => {
            let first = |a: usize| ctx.controls.bindings(a).iter().find(|i| matches!(i, Input::Key(_))).map(|&i| display_name(i));
            (first(13).unwrap_or_else(|| "Q".into()), first(14).unwrap_or_else(|| "E".into()))
        }
    }
}

fn key_cap_width(f: &Fonts, s: f32, key: &str) -> f32 {
    Canvas::measure(f, Face::Belleza, 19.0 * s, key) / s + 18.0
}

/// A key name in a small frame, top-left at (x, y) in design units.
#[allow(clippy::too_many_arguments)]
fn key_cap(c: &mut Canvas, f: &Fonts, s: f32, x: f32, y: f32, key: &str, frame: Rgba, text: Rgba) {
    let w = key_cap_width(f, s, key);
    c.rrect(x * s, y * s, w * s, 30.0 * s, 4.0 * s, [0.0, 0.0, 0.0, 0.35]);
    c.rrect_line(x * s, y * s, w * s, 30.0 * s, 4.0 * s, 1.2 * s, frame);
    c.text_centred(f, Face::Belleza, 19.0 * s, (x + w / 2.0) * s, (y + 22.0) * s, key, text);
}

/// The keyboard picture: key, printed name, column and row (in key
/// widths) and width.
const KEYBOARD: &[(KeyCode, &str, f32, f32, f32)] = {
    use KeyCode::*;
    &[
        (Escape, "Esc", 0.0, 0.0, 1.0),
        (F1, "F1", 2.0, 0.0, 1.0), (F2, "F2", 3.0, 0.0, 1.0), (F3, "F3", 4.0, 0.0, 1.0), (F4, "F4", 5.0, 0.0, 1.0),
        (F5, "F5", 6.5, 0.0, 1.0), (F6, "F6", 7.5, 0.0, 1.0), (F7, "F7", 8.5, 0.0, 1.0), (F8, "F8", 9.5, 0.0, 1.0),
        (F9, "F9", 11.0, 0.0, 1.0), (F10, "F10", 12.0, 0.0, 1.0), (F11, "F11", 13.0, 0.0, 1.0), (F12, "F12", 14.0, 0.0, 1.0),
        (Backquote, "`", 0.0, 1.2, 1.0), (Digit1, "1", 1.0, 1.2, 1.0), (Digit2, "2", 2.0, 1.2, 1.0), (Digit3, "3", 3.0, 1.2, 1.0),
        (Digit4, "4", 4.0, 1.2, 1.0), (Digit5, "5", 5.0, 1.2, 1.0), (Digit6, "6", 6.0, 1.2, 1.0), (Digit7, "7", 7.0, 1.2, 1.0),
        (Digit8, "8", 8.0, 1.2, 1.0), (Digit9, "9", 9.0, 1.2, 1.0), (Digit0, "0", 10.0, 1.2, 1.0), (Minus, "-", 11.0, 1.2, 1.0),
        (Equal, "=", 12.0, 1.2, 1.0), (Backspace, "Back", 13.0, 1.2, 2.0),
        (Tab, "Tab", 0.0, 2.2, 1.5), (KeyQ, "Q", 1.5, 2.2, 1.0), (KeyW, "W", 2.5, 2.2, 1.0), (KeyE, "E", 3.5, 2.2, 1.0),
        (KeyR, "R", 4.5, 2.2, 1.0), (KeyT, "T", 5.5, 2.2, 1.0), (KeyY, "Y", 6.5, 2.2, 1.0), (KeyU, "U", 7.5, 2.2, 1.0),
        (KeyI, "I", 8.5, 2.2, 1.0), (KeyO, "O", 9.5, 2.2, 1.0), (KeyP, "P", 10.5, 2.2, 1.0), (BracketLeft, "[", 11.5, 2.2, 1.0),
        (BracketRight, "]", 12.5, 2.2, 1.0), (Backslash, "\\", 13.5, 2.2, 1.5),
        (CapsLock, "Caps", 0.0, 3.2, 1.75), (KeyA, "A", 1.75, 3.2, 1.0), (KeyS, "S", 2.75, 3.2, 1.0), (KeyD, "D", 3.75, 3.2, 1.0),
        (KeyF, "F", 4.75, 3.2, 1.0), (KeyG, "G", 5.75, 3.2, 1.0), (KeyH, "H", 6.75, 3.2, 1.0), (KeyJ, "J", 7.75, 3.2, 1.0),
        (KeyK, "K", 8.75, 3.2, 1.0), (KeyL, "L", 9.75, 3.2, 1.0), (Semicolon, ";", 10.75, 3.2, 1.0), (Quote, "'", 11.75, 3.2, 1.0),
        (Enter, "Enter", 12.75, 3.2, 2.25),
        (ShiftLeft, "Shift", 0.0, 4.2, 2.25), (KeyZ, "Z", 2.25, 4.2, 1.0), (KeyX, "X", 3.25, 4.2, 1.0), (KeyC, "C", 4.25, 4.2, 1.0),
        (KeyV, "V", 5.25, 4.2, 1.0), (KeyB, "B", 6.25, 4.2, 1.0), (KeyN, "N", 7.25, 4.2, 1.0), (KeyM, "M", 8.25, 4.2, 1.0),
        (Comma, ",", 9.25, 4.2, 1.0), (Period, ".", 10.25, 4.2, 1.0), (Slash, "/", 11.25, 4.2, 1.0), (ShiftRight, "Shift", 12.25, 4.2, 2.75),
        (ControlLeft, "Ctrl", 0.0, 5.2, 1.5), (AltLeft, "Alt", 2.5, 5.2, 1.5), (Space, "Space", 4.0, 5.2, 6.0),
        (AltRight, "Alt", 10.0, 5.2, 1.5), (ControlRight, "Ctrl", 13.5, 5.2, 1.5),
        (Insert, "Ins", 15.4, 1.2, 1.0), (Home, "Home", 16.4, 1.2, 1.0), (PageUp, "PgUp", 17.4, 1.2, 1.0),
        (Delete, "Del", 15.4, 2.2, 1.0), (End, "End", 16.4, 2.2, 1.0), (PageDown, "PgDn", 17.4, 2.2, 1.0),
        (ArrowUp, "Up", 16.4, 4.2, 1.0), (ArrowLeft, "Left", 15.4, 5.2, 1.0), (ArrowDown, "Down", 16.4, 5.2, 1.0),
        (ArrowRight, "Right", 17.4, 5.2, 1.0),
    ]
};

#[derive(Clone, Copy)]
enum Shape {
    Round(f32),
    Pill(f32, f32),
    /// A d-pad arm pointing (dx, dy).
    Arrow(f32, f32),
}

/// Controller buttons in the picture: button, centre, shape, label side
/// (-1 left, 1 right) and label row.
fn pad_points(cx: f32, cy: f32) -> Vec<(Button, (f32, f32), Shape, i32, usize)> {
    use Button::*;
    let (dx, dy) = (cx - 132.0, cy - 22.0);
    let (fx, fy) = (cx + 132.0, cy - 22.0);
    vec![
        (LeftTrigger2, (cx - 128.0, cy - 123.0), Shape::Pill(96.0, 22.0), -1, 0),
        (LeftTrigger, (cx - 124.0, cy - 100.0), Shape::Pill(88.0, 18.0), -1, 1),
        (DPadUp, (dx, dy - 25.0), Shape::Arrow(0.0, -1.0), -1, 2),
        (DPadLeft, (dx - 25.0, dy), Shape::Arrow(-1.0, 0.0), -1, 3),
        (DPadRight, (dx + 25.0, dy), Shape::Arrow(1.0, 0.0), -1, 4),
        (DPadDown, (dx, dy + 25.0), Shape::Arrow(0.0, 1.0), -1, 5),
        (Select, (cx - 46.0, cy - 6.0), Shape::Pill(34.0, 16.0), -1, 6),
        (LeftThumb, (cx - 66.0, cy + 58.0), Shape::Round(28.0), -1, 7),
        (RightTrigger2, (cx + 128.0, cy - 123.0), Shape::Pill(96.0, 22.0), 1, 0),
        (RightTrigger, (cx + 124.0, cy - 100.0), Shape::Pill(88.0, 18.0), 1, 1),
        (North, (fx, fy - 30.0), Shape::Round(16.0), 1, 2),
        (West, (fx - 30.0, fy), Shape::Round(16.0), 1, 3),
        (East, (fx + 30.0, fy), Shape::Round(16.0), 1, 4),
        (South, (fx, fy + 30.0), Shape::Round(16.0), 1, 5),
        (Start, (cx + 46.0, cy - 6.0), Shape::Pill(34.0, 16.0), 1, 6),
        (RightThumb, (cx + 66.0, cy + 58.0), Shape::Round(28.0), 1, 7),
    ]
}

/// The text printed on a button in the picture.
fn short_label(b: Button, kind: Option<PadKind>) -> String {
    use Button::*;
    match b {
        South | East | West | North => {
            let l = button_label(b, kind);
            if l.len() > 2 {
                // PlayStation shapes by their initial.
                l[..1].to_string()
            } else {
                l
            }
        }
        LeftThumb => "L".into(),
        RightThumb => "R".into(),
        LeftTrigger | RightTrigger | LeftTrigger2 | RightTrigger2 => {
            let l = button_label(b, kind);
            if l.len() <= 3 { l } else { String::new() }
        }
        _ => String::new(),
    }
}

fn slider_range(item: Item) -> (f32, f32, f32) {
    match item {
        Item::Sensitivity => (0.1, 4.0, 0.1),
        Item::Strength(_) => (0.0, 2.0, 0.1),
        Item::Volume(_) | Item::SpeakerVolume | Item::Sharpening => (0.0, 1.0, 0.05),
        Item::FpsCap => (0.0, crate::display::FPS_CAP_MAX as f32, 1.0),
        Item::Enemies => {
            use sor_machine::difficulty::Tuning;
            (Tuning::ENEMIES_MIN as f32 / 100.0, Tuning::ENEMIES_MAX as f32 / 100.0, 0.25)
        }
        i if PERCENTS.contains(&i) => {
            use sor_machine::difficulty::Tuning;
            (Tuning::MIN as f32 / 100.0, Tuning::MAX as f32 / 100.0, 0.05)
        }
        _ => (0.05, 0.95, 0.05),
    }
}

fn slider(item: Item, c: &Controls, d: &Display) -> Option<f32> {
    let t = &d.difficulty.custom;
    let pct = |v: u16| v as f32 / 100.0;
    Some(match item {
        Item::Taken => pct(t.taken),
        Item::Dealt => pct(t.dealt),
        Item::Health => pct(t.health),
        Item::Crowd => pct(t.crowd),
        Item::Weapons => pct(t.weapons),
        Item::Healing => pct(t.healing),
        Item::Enemies => pct(t.enemies),
        Item::Sensitivity => c.sensitivity(),
        Item::Strength(i) => d.effect_strength[i],
        Item::FpsCap => d.fps_cap as f32,
        Item::Sharpening => d.sharpening as f32 / 100.0,
        Item::Volume(i) => crate::audio::options().volume[i],
        Item::SpeakerVolume => crate::audio::options().speaker_volume,
        _ => return None,
    })
}

fn set_slider(item: Item, v: f32, c: &mut Controls, d: &mut Display) {
    let v = (v * 100.0).round() / 100.0;
    let t = &mut d.difficulty.custom;
    let pct = (v * 100.0).round() as u16;
    match item {
        Item::Taken => t.taken = pct,
        Item::Dealt => t.dealt = pct,
        Item::Health => t.health = pct,
        Item::Crowd => t.crowd = pct,
        Item::Weapons => t.weapons = pct,
        Item::Healing => t.healing = pct,
        Item::Enemies => t.enemies = pct,
        Item::Sensitivity => c.set_sensitivity(v),
        Item::Strength(i) => d.effect_strength[i] = v.clamp(0.0, 2.0),
        Item::FpsCap => d.fps_cap = (v.round().max(0.0) as u32).min(crate::display::FPS_CAP_MAX),
        Item::Sharpening => d.sharpening = (v * 100.0).round().clamp(0.0, 100.0) as u8,
        Item::Volume(i) => {
            let mut o = crate::audio::options();
            o.volume[i] = v.clamp(0.0, 1.0);
            o.apply_volumes();
        }
        Item::SpeakerVolume => {
            let mut o = crate::audio::options();
            o.speaker_volume = v.clamp(0.0, 1.0);
            o.apply_volumes();
        }
        _ => {}
    }
}

/// "Auto (On)" / "Auto (Off)", "Off", "Screen-space", "Ray-traced".
fn rt_effect_label(mode: u8, preset_on: bool) -> &'static str {
    match mode {
        0 if preset_on => "Auto (On)",
        0 => "Auto (Off)",
        1 => "Off",
        2 => "Screen-space",
        _ => "Ray-traced",
    }
}

/// Writes the file the item lives in.
fn save(item: Item, ctx: &mut Ctx) {
    match item {
        // Each row it sets saved itself.
        Item::SetupPreset => {}
        Item::Mode
        | Item::Resolution
        | Item::Aspect
        | Item::HudArea
        | Item::Shape2d
        | Item::Fov
        | Item::Cutscenes
        | Item::Menus
        | Item::TitleScreen
        | Item::PauseScreen
        | Item::Movies
        | Item::Text
        | Item::ButtonIcons
        | Item::ItemPictures
        | Item::MessageWords
        | Item::HudRenderer
        | Item::HudStyle
        | Item::TextureSource
        | Item::Fps
        | Item::FpsGraph
        | Item::FpsCap
        | Item::VSync
        | Item::Inbetween
        | Item::FrameTiming
        | Item::KeepSpeed
        | Item::EvenPace
        | Item::GameStep
        | Item::Renderer3d
        | Item::Meshlets
        | Item::TextureCompression
        | Item::RayTracing
        | Item::RayTracingStyle
        | Item::Reflections
        | Item::AmbientOcclusion
        | Item::DynamicLights
        | Item::FireFlicker
        | Item::FireEmbers
        | Item::StableLighting
        | Item::LampBrightness
        | Item::LightSources
        | Item::FireArea
        | Item::DynShadows
        | Item::PathTracing
        | Item::RayReconstruction
        | Item::RadianceCache
        | Item::BlueNoise
        | Item::OpacityMicromaps
        | Item::ReflectionReuse
        | Item::BounceRays
        | Item::SkinScattering
        | Item::AntiAliasing
        | Item::Upscaling
        | Item::FrameGen
        | Item::Sharpening
        | Item::Parallax
        | Item::Materials
        | Item::HdModels
        | Item::OctavianusLook
        | Item::AgrippaLook
        | Item::CharacterLook(_)
        | Item::EyeGloss
        | Item::Sweat
        | Item::SkinBlood
        | Item::StrandHair
        | Item::BloodLook
        | Item::SmokeLook
        | Item::Footprints
        | Item::Dust
        | Item::WetSurfaces
        | Item::VolumetricLight
        | Item::CloudShadows
        | Item::ToneMapping
        | Item::AutoExposure
        | Item::Fog
        | Item::MotionBlur3d
        | Item::LensGlare
        | Item::Chromatic
        | Item::Vignette
        | Item::LensDof
        | Item::LensFocus
        | Item::DriftingMist
        | Item::Hdr
        | Item::HdrBrightness
        | Item::Bodies
        | Item::Cloth
        | Item::DetailedCrowd
        | Item::StreetCrowd
        | Item::CrowdRt
        | Item::Foliage
        | Item::Relief
        | Item::FullFont
        | Item::Octavianus
        | Item::OctCutscenes
        | Item::OctRecap
        | Item::OctCoins
        | Item::GuardSight
        | Item::TravelMap
        | Item::TravelHub
        | Item::MiniMap
        | Item::MiniMapSize
        | Item::MiniMapRange
        | Item::DropPrompt
        | Item::GuardNotice
        | Item::GuardAlarm
        | Item::DrawDistance
        | Item::PeopleDetail
        | Item::ShadowOverlap
        | Item::Textures
        | Item::TextureEdges
        | Item::Sky
        | Item::BloodPools
        | Item::Language
        | Item::Hz
        | Item::Delta
        | Item::FastTransitions
        | Item::SeamlessTravel
        | Item::InstantFades
        | Item::FastDecompress
        | Item::PackLoading
        | Item::SkipLogos
        | Item::SkipIntro
        | Item::LoadingFacts
        | Item::GfxRenderer
        | Item::GfxApi
        | Item::DebugTools
        | Item::Effect(_)
        | Item::GameFx(_)
        | Item::FxPreset
        | Item::GfxPreset
        | Item::GfxQuality
        | Item::Strength(_) => {
            ctx.display.save()
        }
        Item::Header(_) | Item::OpenSaves | Item::ExportAssets | Item::OpenExport | Item::ImportAs | Item::ImportModel | Item::PackPick | Item::PackMod => {}
        // The game's own settings live in its memory and are saved with
        // its system data.
        i if is_game_item(i) => {}
        Item::AudioDevice | Item::Volume(_) | Item::PadSpeaker | Item::SpeakerVolume | Item::Audio3d | Item::SmoothSound | Item::Reverb | Item::MusicTiming => crate::audio::options().save(),
        Item::PadRow(_) => ctx.pad.save(),
        Item::ExRow(_) => ctx.display.modern.save(),
        Item::CheatRow(_) => ctx.display.cheats.save(),
        Item::StatRow(_) => {}
        Item::SaveFolder | Item::Browse | Item::Backups | Item::MoreSaves | Item::CardMessages => ctx.display.save_saves(),
        Item::ExtraLevels | Item::CustomBase | Item::CustomAi | Item::Enemies => ctx.display.difficulty.save(),
        i if PERCENTS.contains(&i) => ctx.display.difficulty.save(),
        _ => ctx.controls.save(),
    }
}

/// Rows that show the game's own settings (`crate::game_options`).
fn is_game_item(item: Item) -> bool {
    matches!(
        item,
        Item::GameSubtitles | Item::GameTutorial | Item::GameViolence | Item::GameBlood | Item::CamUd | Item::CamLr | Item::AutoCamera | Item::AutoLock
    )
}

fn pad_ps2_name(i: usize) -> &'static str {
    const NAMES: [&str; 16] = [
        "Cross", "Circle", "Square", "Triangle", "L1", "R1", "L2", "R2", "L3", "R3", "Start", "Select",
        "D-pad up", "D-pad down", "D-pad left", "D-pad right",
    ];
    NAMES.get(i).copied().unwrap_or("?")
}

fn label(item: Item, _device: Option<PadKind>) -> String {
    match item {
        Item::Header(h) => h.to_string(),
        Item::Mode => "Display mode".into(),
        Item::Resolution => "Resolution".into(),
        Item::Aspect => "Aspect ratio".into(),
        Item::HudArea => "HUD position".into(),
        Item::Shape2d => "Menus and HUD".into(),
        Item::Fov => "Field of view".into(),
        Item::Cutscenes => "Cutscenes".into(),
        Item::Menus => "Menu screens".into(),
        Item::TitleScreen => "Title screen".into(),
        Item::PauseScreen => "Pause menu".into(),
        Item::Movies => "Movies".into(),
        Item::Text => "Text".into(),
        Item::ButtonIcons => "Button icons".into(),
        Item::ItemPictures => "Item pictures".into(),
        Item::MessageWords => "Message wording".into(),
        Item::HudRenderer => "HUD and menus".into(),
        Item::HudStyle => "HUD style".into(),
        Item::TextureSource => "Texture source".into(),
        Item::Fps => "Performance overlay".into(),
        Item::FpsGraph => "Frame-time graph".into(),
        Item::FpsCap => "Frame rate cap".into(),
        Item::VSync => "VSync".into(),
        Item::Inbetween => "In-between frames".into(),
        Item::FrameTiming => "Frame timing".into(),
        Item::KeepSpeed => "Keep game speed".into(),
        Item::EvenPace => "Even frame pacing".into(),
        Item::GameStep => "Game step (experimental)".into(),
        Item::Renderer3d => "3D renderer".into(),
        Item::Meshlets => "Meshlets".into(),
        Item::TextureCompression => "Texture compression".into(),
        Item::RayTracing => "Ray tracing".into(),
        Item::RayTracingStyle => "Ray tracing style".into(),
        Item::Reflections => "Reflections".into(),
        Item::AmbientOcclusion => "Ambient occlusion".into(),
        Item::DynamicLights => "Dynamic lights".into(),
        Item::FireFlicker => "Fire flicker".into(),
        Item::FireEmbers => "Fire embers".into(),
        Item::StableLighting => "Stable lighting".into(),
        Item::LampBrightness => "Lamp and fire brightness".into(),
        Item::LightSources => "Light sources".into(),
        Item::FireArea => "Fire area lights".into(),
        Item::DynShadows => "Dynamic light shadows".into(),
        Item::PathTracing => "Path tracing".into(),
        Item::RayReconstruction => "Ray Reconstruction".into(),
        Item::RadianceCache => "Radiance cache".into(),
        Item::BlueNoise => "Blue-noise sampling".into(),
        Item::OpacityMicromaps => "Opacity micromaps".into(),
        Item::ReflectionReuse => "Reflection path reuse".into(),
        Item::BounceRays => "Bounce light rays".into(),
        Item::SkinScattering => "Skin subsurface scattering".into(),
        Item::AntiAliasing => "Anti-aliasing".into(),
        Item::Upscaling => "Upscaling".into(),
        Item::FrameGen => "Frame generation".into(),
        Item::Sharpening => "Sharpening".into(),
        Item::Parallax => "Parallax surfaces".into(),
        Item::Materials => "Material shading".into(),
        Item::HdModels => "Detailed models".into(),
        Item::OctavianusLook => "Octavianus".into(),
        Item::AgrippaLook => "Agrippa".into(),
        Item::CharacterLook(k) => match other_characters().get(k as usize) {
            Some(c) => format!("Character {c}"),
            None => "Character".into(),
        },
        Item::EyeGloss => "Eye and teeth gloss".into(),
        Item::Sweat => "Skin sweat".into(),
        Item::SkinBlood => "Blood on skin".into(),
        Item::StrandHair => "Strand hair".into(),
        Item::Footprints => "Footprints in sand".into(),
        Item::BloodLook => "Blood look".into(),
        Item::SmokeLook => "Smoke look".into(),
        Item::Dust => "Dust".into(),
        Item::WetSurfaces => "Wet surfaces".into(),
        Item::VolumetricLight => "Volumetric light".into(),
        Item::CloudShadows => "Cloud shadows".into(),
        Item::ToneMapping => "Tone mapping".into(),
        Item::AutoExposure => "Auto exposure".into(),
        Item::Fog => "Fog and light shafts".into(),
        Item::MotionBlur3d => "Motion blur".into(),
        Item::LensGlare => "Lens glare".into(),
        Item::Chromatic => "Chromatic aberration".into(),
        Item::Vignette => "Vignette".into(),
        Item::LensDof => "Depth of field".into(),
        Item::LensFocus => "Focus blur".into(),
        Item::DriftingMist => "Drifting mist".into(),
        Item::Hdr => "HDR".into(),
        Item::HdrBrightness => "HDR brightness".into(),
        Item::Bodies => "Persistent bodies".into(),
        Item::Cloth => "Cloth physics".into(),
        Item::DetailedCrowd => "Detailed crowd".into(),
        Item::StreetCrowd => "Street crowds".into(),
        Item::CrowdRt => "Crowd in ray tracing".into(),
        Item::Foliage => "Foliage wind and grass".into(),
        Item::Relief => "3D walls and ground".into(),
        Item::FullFont => "Letters for PC wording".into(),
        Item::DrawDistance => "Draw distance".into(),
        Item::PeopleDetail => "People in the distance".into(),
        Item::ShadowOverlap => "Shadow overlap".into(),
        Item::Textures => "Textures".into(),
        Item::TextureEdges => "Texture edges".into(),
        Item::Sky => "Sky".into(),
        Item::BloodPools => "Blood on the ground".into(),
        Item::AudioDevice => "Output device".into(),
        Item::PadSpeaker => "Arena crowd".into(),
        Item::SpeakerVolume => "Controller speaker volume".into(),
        Item::Audio3d => "3D audio".into(),
        Item::SmoothSound => "Smooth sound".into(),
        Item::Reverb => "Reverb".into(),
        Item::MusicTiming => "Music timing".into(),
        Item::Volume(i) => crate::audio::BUSES[i].2.into(),
        Item::Sensitivity => "Mouse sensitivity".into(),
        Item::InvertY => "Invert mouse look".into(),
        Item::OrbitCamera => "Camera".into(),
        Item::LockMode => "Lock-on".into(),
        Item::CrouchMode => "Crouch".into(),
        Item::LockMarker => "Lock-on marker".into(),
        Item::LockSize => "Lock-on marker size".into(),
        Item::LockHealth => "Enemy health on marker".into(),
        Item::GameSubtitles => "Subtitles".into(),
        Item::GameTutorial => "Tutorial messages".into(),
        Item::GameViolence => "Violence".into(),
        Item::GameBlood => "Blood".into(),
        Item::CamUd => "Camera up / down".into(),
        Item::CamLr => "Camera left / right".into(),
        Item::AutoCamera => "Auto camera".into(),
        Item::AutoLock => "Auto lock".into(),
        Item::Character => "Controls for".into(),
        Item::OptionsScreen => "Game's Options screen".into(),
        Item::Coop => "Second player".into(),
        Item::CoopTitle => "Co-op on the title menu".into(),
        Item::CoopKills => "Co-op kills after each level".into(),
        Item::CoopColours => "Co-op armour colours".into(),
        Item::CoopTags => "Co-op name tags".into(),
        Item::CoopCamera => "Co-op camera".into(),
        Item::OnlineHost => "Host an online game".into(),
        Item::OnlineAddress => "Host's address".into(),
        Item::OnlineJoin => "Join that game".into(),
        Item::OnlineName => "Your name".into(),
        Item::OnlinePort => "Port".into(),
        Item::OnlineRouter => "Open port on router".into(),
        Item::OnlineLeave => "Leave the online game".into(),
        Item::MouseCamera => "Mouse camera".into(),
        Item::Key(a) => crate::input::action_label(crate::input::live_character(), a).into(),
        Item::ResetKeys if crate::input::live_character() > 0 => "Same as Agrippa".into(),
        Item::ResetPad if crate::input::live_character() > 0 => "Same as Agrippa".into(),
        Item::ResetKeys => "Default keys".into(),
        Item::Confirm => "Menu buttons".into(),
        Item::Pad(i) => crate::input::action_label(crate::input::live_character(), 9 + i).into(),
        Item::ResetPad => "Default controller".into(),
        Item::Skip => "Skip cutscenes".into(),
        Item::Octavianus => "Octavianus missions".into(),
        Item::TravelMap => "Travel map".into(),
        Item::TravelHub => "Travel map in the hub".into(),
        Item::MiniMap => "Mini map".into(),
        Item::MiniMapSize => "  Mini map size".into(),
        Item::MiniMapRange => "  Mini map zoom".into(),
        Item::DropPrompt => "Drop prompt".into(),
        Item::GuardNotice => "Guards notice you".into(),
        Item::GuardAlarm => "Guards alert others".into(),
        Item::OctCutscenes => "  Skipped: cutscenes".into(),
        Item::OctRecap => "  Skipped: recap card".into(),
        Item::OctCoins => "  Skipped: Fortune Coins".into(),
        Item::GuardSight => "Guard sight".into(),
        Item::Language => "Language".into(),
        Item::Hz => "Game speed (PAL/NTSC)".into(),
        Item::Delta => "Delta time".into(),
        Item::FastTransitions => "Fast area transitions".into(),
        Item::SeamlessTravel => "Seamless area travel".into(),
        Item::InstantFades => "Screen fades".into(),
        Item::FastDecompress => "Fast loading (decompression)".into(),
        Item::PackLoading => "Texture pack loading".into(),
        Item::SkipLogos => "Skip warning and logo".into(),
        Item::SkipIntro => "Skip opening movie".into(),
        Item::LoadingFacts => "Loading screen facts".into(),
        Item::GfxRenderer => "Renderer".into(),
        Item::GfxApi => "Graphics API".into(),
        Item::DebugTools => "Debug tools".into(),
        Item::Effect(i) => effect_text(Effect::ALL[i]).0.into(),
        Item::GameFx(i) => crate::display::GAME_FX[i].label.into(),
        Item::FxPreset => "Preset".into(),
        Item::SetupPreset => "Setup".into(),
        Item::GfxPreset => "Graphics style".into(),
        Item::GfxQuality => "Remake quality".into(),
        Item::Strength(_) => "Strength".into(),
        Item::PadRow(id) => pad::row(id).label.into(),
        Item::ExRow(id) => crate::modern::row(id).label.into(),
        Item::CheatRow(id) => crate::cheats::row_of(id).label.into(),
        Item::StatRow(i) => stat_row(i).0,
        Item::SaveFolder => "Save location".into(),
        Item::Browse => "Choose a folder".into(),
        Item::Backups => "Backups kept".into(),
        Item::MoreSaves => "More than 10 saves".into(),
        Item::CardMessages => "Loading and saving messages".into(),
        Item::OpenSaves => "Save folder".into(),
        Item::ExportAssets => "Export textures and models".into(),
        Item::OpenExport => "Exported files".into(),
        Item::ImportAs => "Import as".into(),
        Item::ImportModel => "Import character model".into(),
        Item::PackPick => "Mod to pack".into(),
        Item::PackMod => "Pack a mod".into(),
        Item::ExtraLevels => "Extra difficulty levels".into(),
        Item::CustomBase => "Built on".into(),
        Item::CustomAi => "Enemy tactics".into(),
        Item::Taken => "Damage you take".into(),
        Item::Dealt => "Damage you deal".into(),
        Item::Health => "Enemy health".into(),
        Item::Crowd => "Crowd (salvo) gain".into(),
        Item::Weapons => "Weapon durability".into(),
        Item::Healing => "Food healing".into(),
        Item::Enemies => "Enemy numbers".into(),
    }
}

fn on_off(v: bool) -> String {
    if v { "On" } else { "Off" }.into()
}

fn value(item: Item, ctx: &Ctx, _res: &[(u32, u32)], desktop: (u32, u32)) -> String {
    if SHOWS_OFF.contains(&item) && needs(item, ctx).is_some() {
        return "Off".into();
    }
    let d = &*ctx.display;
    let c = &*ctx.controls;
    match item {
        Item::Mode => match d.mode {
            Mode::Fullscreen => "Fullscreen",
            Mode::Borderless => "Borderless",
            Mode::Windowed => "Windowed",
        }
        .into(),
        Item::Resolution => match (d.mode, d.resolution) {
            (Mode::Fullscreen, Some((w, h))) => format!("{w} × {h}"),
            _ => format!("Desktop ({} × {})", desktop.0, desktop.1),
        },
        Item::Aspect => match (d.widescreen, d.aspect) {
            (false, _) => "Original 4:3".into(),
            (true, Aspect::Auto) => "Match screen".into(),
            (true, Aspect::Ratio(w, h)) => format!("{w}:{h}"),
        },
        Item::HudArea => match d.hud {
            Hud::Edges => "Screen edges",
            Hud::Wide => "16:9 area",
            Hud::Original => "Original 4:3",
        }
        .into(),
        Item::Shape2d => if d.stretch_2d { "Stretched" } else { "True shape" }.into(),
        Item::Fov => if d.fov == 100 { "Original".into() } else { format!("{}%", d.fov) },
        Item::Cutscenes => match (d.cutscenes_43, d.cutscenes_fill) {
            (true, _) => "Original 4:3",
            (_, true) => "Fill screen",
            _ => "Black bars",
        }
        .into(),
        Item::TitleScreen => if d.title_modern { "Modern 16:9" } else { "Original" }.into(),
        Item::Movies => if d.hd_movies { "HD" } else { "Original" }.into(),
        Item::PauseScreen => if d.pause_modern { "Modern" } else { "Original" }.into(),
        Item::Menus => match (d.fill_menus, d.wide_pictures) {
            (true, true) => "16:9 pictures",
            (true, false) => "Fill screen",
            _ => "Original 4:3",
        }
        .into(),
        Item::Text => if d.crisp_text { "Crisp" } else { "Original" }.into(),
        Item::ButtonIcons => if d.button_icons { "Your device" } else { "Original PS2" }.into(),
        Item::MessageWords => if d.message_words { "Your device" } else { "Original PS2" }.into(),
        Item::ItemPictures => if d.item_pictures { "Sharp" } else { "Original PS2" }.into(),
        Item::HudRenderer => if !d.hud_native { "Original" } else if d.hud_pc { "PC" } else { "Native" }.into(),
        Item::HudStyle => if d.hud_modern { "Modern" } else { "Exact" }.into(),
        Item::TextureSource => if !d.tex_store { "PS2 memory" } else if d.tex_table { "Loaded once" } else { "PC store" }.into(),
        Item::Fps => d.perf.label().into(),
        Item::FpsGraph => on_off(d.frame_graph),
        Item::FpsCap => if d.fps_cap == 0 { "No cap".into() } else { format!("{} fps", d.fps_cap) },
        Item::VSync => d.vsync.label().into(),
        Item::Inbetween => on_off(d.inbetween),
        Item::FrameTiming => if d.free_frames { "Free" } else { "Fit" }.into(),
        Item::KeepSpeed => on_off(d.keep_speed),
        Item::EvenPace => on_off(d.even_pace),
        Item::GameStep => if d.live_step { "Every frame" } else { "60 a second" }.into(),
        Item::Renderer3d => if d.pc_frame { "PC" } else { "Original" }.into(),
        Item::Meshlets => if d.meshlets { "On" } else { "Off" }.into(),
        Item::TextureCompression => if d.texture_compression { "On" } else { "Off" }.into(),
        Item::RayTracing => ["Off", "Shadows", "Medium", "High", "Ultra"][d.ray_tracing.min(4) as usize].into(),
        Item::RayTracingStyle => if d.rt_full { "Full" } else { "Faithful" }.into(),
        Item::Reflections => rt_effect_label(d.reflections, d.ray_tracing >= 3).into(),
        Item::AmbientOcclusion => rt_effect_label(d.ambient_occlusion, d.ray_tracing >= 2).into(),
        Item::DynamicLights => ["Off", "On", "Strong"][d.dyn_lights.min(2) as usize].into(),
        Item::FireFlicker => if d.fire_flicker { "On" } else { "Off" }.into(),
        Item::FireEmbers => if d.fire_embers { "On" } else { "Off" }.into(),
        Item::StableLighting => if d.stable_lighting { "On" } else { "Off" }.into(),
        Item::LampBrightness => format!("{}%", d.lamp_bright),
        Item::LightSources => if d.new_lights { "Visible" } else { "Before" }.into(),
        Item::FireArea => if d.fire_area { "On" } else { "Off" }.into(),
        Item::DynShadows => if d.dyn_shadows_full { "Full" } else { "Fast" }.into(),
        Item::PathTracing => if d.path_tracing { "On" } else { "Off" }.into(),
        Item::RayReconstruction => if d.ray_reconstruction { "On" } else { "Off" }.into(),
        Item::RadianceCache => if d.radiance_cache { "On" } else { "Off" }.into(),
        Item::BlueNoise => if d.blue_noise { "On" } else { "Off" }.into(),
        Item::OpacityMicromaps => if d.opacity_micromaps { "On" } else { "Off" }.into(),
        Item::ReflectionReuse => if d.reflection_reuse { "On" } else { "Off" }.into(),
        Item::BounceRays => if d.bounce_half { "Half per frame" } else { "Every pixel" }.into(),
        Item::SkinScattering => ["Off", "On", "Strong"][d.skin_sss.min(2) as usize].into(),
        Item::AntiAliasing => match d.anti_aliasing {
            sor_render::AntiAliasing::Off => "Off",
            sor_render::AntiAliasing::Taa => "TAA",
            sor_render::AntiAliasing::Dlss => {
                if sor_render::dlss_built() {
                    "DLSS"
                } else {
                    "DLSS (not in this build: FSR)"
                }
            }
            sor_render::AntiAliasing::Fsr => {
                if sor_render::fsr_available() {
                    "AMD FSR 4 / 3.1"
                } else {
                    "AMD FSR (library missing: FSR 1)"
                }
            }
            sor_render::AntiAliasing::Xess => {
                if sor_render::xess_available() {
                    "Intel XeSS"
                } else {
                    "Intel XeSS (library missing: FSR 1)"
                }
            }
            sor_render::AntiAliasing::Fsr1 => "FSR 1 (built-in)",
        }
        .into(),
        Item::FrameGen => {
            let m = d.frame_gen;
            match m {
                sor_framegen::Mode::Off => "Off".into(),
                _ if !sor_framegen::BUILT => format!("{} (not in this build)", m.name()),
                _ => format!("DLSS {} (next start)", m.name()),
            }
        }
        Item::Upscaling => {
            use sor_render::{AntiAliasing as Aa, UpscaleQuality as Q};
            let q = match d.upscaling {
                Q::Native => match d.anti_aliasing {
                    Aa::Dlss => "Native (DLAA)",
                    Aa::Fsr => "Native (FSR Native AA)",
                    Aa::Xess => "Native (XeSS AA)",
                    _ => "Native",
                },
                Q::Quality => "Quality (67%)",
                Q::Balanced => "Balanced (58%)",
                Q::Performance => "Performance (50%)",
                Q::UltraPerformance => "Ultra Performance (33%)",
            };
            if matches!(d.anti_aliasing, Aa::Dlss | Aa::Fsr | Aa::Xess | Aa::Fsr1) { q.to_string() } else { format!("{q} (with DLSS, FSR or XeSS)") }
        }
        Item::Parallax => ["Off", "Low", "Medium", "High"][d.parallax.min(3) as usize].into(),
        Item::Materials => if d.materials { "On" } else { "Off" }.into(),
        Item::HdModels => if d.hd_models { "On" } else { "Off" }.into(),
        Item::OctavianusLook => {
            if !d.octavianus_model.is_empty() {
                look_name(&d.octavianus_model)
            } else if d.octavianus_female {
                "Female".into()
            } else {
                "Male".into()
            }
        }
        Item::CharacterLook(k) => match other_characters().get(k as usize).and_then(|c| d.character_models.get(c)) {
            Some(id) => look_name(id),
            None => "Original".into(),
        },
        Item::ImportAs => crate::char_import::target_name(&crate::char_import::import_target()),
        Item::PackPick => match crate::char_import::pack_pick() {
            m if m.is_empty() => "None".into(),
            m => m,
        },
        Item::AgrippaLook => if d.agrippa_model.is_empty() { "Original".into() } else { look_name(&d.agrippa_model) },
        Item::EyeGloss => if d.eye_gloss { "On" } else { "Off" }.into(),
        Item::Sweat => ["Off", "Light", "Heavy"][d.sweat.min(2) as usize].into(),
        Item::SkinBlood => ["Off", "Light", "Heavy"][d.skin_blood.min(2) as usize].into(),
        Item::StrandHair => if d.strand_hair { "On" } else { "Off" }.into(),
        Item::Footprints => if d.world.footprints { "On" } else { "Off" }.into(),
        Item::SmokeLook => if d.smoke_realistic { "Realistic" } else { "Original" }.into(),
        Item::BloodLook => if d.blood_decals { "Realistic" } else { "Original" }.into(),
        Item::Dust => if d.world.dust { "On" } else { "Off" }.into(),
        Item::WetSurfaces => ["Off", "Damp", "Puddles", "Rain"][d.world.wet.min(3) as usize].into(),
        Item::VolumetricLight => ["Off", "Light", "Medium", "Heavy"][d.world.volume.min(3) as usize].into(),
        Item::CloudShadows => if d.world.cloud_shadows { "On" } else { "Off" }.into(),
        Item::ToneMapping => ["Off", "Filmic (AgX)", "ACES"][d.tone_mapping.min(2) as usize].into(),
        Item::AutoExposure => if d.tone_mapping == 0 { format!("{} (with tone mapping)", if d.auto_exposure { "On" } else { "Off" }) } else { on_off(d.auto_exposure) },
        Item::Fog => ["Off", "Light", "Medium", "Heavy"][d.fog.min(3) as usize].into(),
        Item::MotionBlur3d => ["Off", "Low", "High"][d.motion_blur.min(2) as usize].into(),
        Item::LensGlare => ["Off", "Low", "High"][d.lens_glare.min(2) as usize].into(),
        Item::Chromatic => ["Off", "Low", "High"][d.chromatic.min(2) as usize].into(),
        Item::Vignette => ["Off", "Low", "High"][d.vignette.min(2) as usize].into(),
        Item::LensDof => ["Off", "Low", "High"][d.depth_of_field.min(2) as usize].into(),
        Item::LensFocus => on_off(d.focus_blur),
        Item::DriftingMist => on_off(d.mist),
        Item::Hdr => match d.hdr {
            sor_render::HdrOut::Off => "Off".into(),
            h => format!("{} (with the native window)", if h == sor_render::HdrOut::Hdr10 { "HDR10" } else { "scRGB" }),
        },
        Item::HdrBrightness => format!("{} nits", d.hdr_paper),
        Item::AudioDevice => crate::audio::device_label(&crate::audio::options().device),
        Item::PadSpeaker => crate::audio::speaker_label(crate::audio::options().speaker).into(),
        Item::Audio3d => crate::audio::spatial_label(crate::audio::options().spatial).into(),
        Item::SmoothSound => on_off(crate::audio::options().smooth),
        Item::Reverb => crate::audio::reverb_label(crate::audio::options().reverb).into(),
        Item::MusicTiming => if crate::audio::options().rt_music { "Real time" } else { "Game frames" }.into(),
        Item::BloodPools => if d.blood_pools <= 64 { "Original (64)".into() } else { format!("Keep {}", d.blood_pools) },
        Item::Cloth => if d.cloth { "On" } else { "Off" }.into(),
        Item::StreetCrowd => if d.street_crowd { "3D" } else { "Flat" }.into(),
        Item::DetailedCrowd => if d.crowd { "On" } else { "Off" }.into(),
        Item::CrowdRt => ["Full", "Instanced", "Off"][d.crowd_rt.min(2) as usize].into(),
        Item::Foliage => if d.foliage { "On" } else { "Off" }.into(),
        Item::Relief => if d.relief { "On" } else { "Off" }.into(),
        Item::FullFont => if d.full_font { "Whole font" } else { "List only" }.into(),
        Item::Bodies => if d.bodies == 0 { "Off".into() } else { format!("Keep {}", d.bodies) },
        Item::PeopleDetail => if d.people_detail { "Full detail" } else { "Original" }.into(),
        Item::DrawDistance => if d.draw_distance == 100 { "Original".into() } else { crate::display::draw_distance_name(d.draw_distance) },
        Item::ShadowOverlap => if d.shadow_merge { "Merge" } else { "Original" }.into(),
        Item::Textures => ["Original", "Enhanced", "Remastered"][d.textures.min(2) as usize].into(),
        Item::TextureEdges => if d.texture_edges { "Smooth" } else { "Original" }.into(),
        Item::Sky => if d.sky == 0 { "Original" } else { "Modern" }.into(),
        Item::InvertY => on_off(c.invert_y),
        Item::LockMode => if c.lockon_toggle { "Toggle" } else { "Hold" }.into(),
        Item::LockSize => ["Small", "Medium", "Large"][c.lockon_size.min(2) as usize].into(),
        Item::LockHealth => ["Off", "Bar", "Ring"][c.lockon_life.min(2) as usize].into(),
        Item::CrouchMode => if c.crouch_toggle { "Toggle" } else { "Hold" }.into(),
        Item::LockMarker => {
            let g = crate::game_options::get().map_or(false, |g| g.lock_icon);
            match (c.lockon_marker, g) {
                (false, false) => "Off",
                (true, false) => "PC marker",
                (false, true) => "Original icon",
                (true, true) => "Both",
            }
            .into()
        }
        i if is_game_item(i) => match crate::game_options::get() {
            None => "(once the game has started)".into(),
            Some(g) => match i {
                Item::GameSubtitles => on_off(g.subtitles),
                Item::GameTutorial => on_off(g.tutorial),
                Item::GameViolence => on_off(g.violence),
                Item::GameBlood => crate::game_options::BLOOD_NAMES[g.blood.min(2) as usize].into(),
                Item::CamUd => if g.cam_ud_reverse { "Reverse" } else { "Normal" }.into(),
                Item::CamLr => if g.cam_lr_reverse { "Reverse" } else { "Normal" }.into(),
                Item::AutoCamera => on_off(g.auto_camera),
                _ => on_off(g.auto_lock),
            },
        },
        Item::Character => {
            let ch = c.character();
            let n = crate::game_options::CHARACTERS[ch];
            if ch > 0 && !c.has_own(ch) { format!("{n} (as Agrippa)") } else { n.into() }
        }
        Item::OptionsScreen => if c.original_options { "Original" } else { "These settings" }.into(),
        Item::Coop => if c.local_coop { "Press Start to join" } else { "Off" }.into(),
        Item::CoopTitle => if c.coop_title { "On" } else { "Off" }.into(),
        Item::CoopKills => if c.coop_kills { "On" } else { "Off" }.into(),
        Item::CoopColours => if c.coop_colours { "On" } else { "Original" }.into(),
        Item::CoopTags => if c.coop_tags { "On" } else { "Off" }.into(),
        Item::CoopCamera => if c.coop_split { "Split screen" } else { "Shared" }.into(),
        Item::OnlineHost => "Start".into(),
        Item::OnlineJoin => "Join".into(),
        Item::OnlineLeave => "Leave".into(),
        Item::OnlineAddress => match (editing() == 1, c.online_address.is_empty()) {
            (true, _) => format!("{}_", c.online_address),
            (false, true) => "Enter to type".into(),
            (false, false) => c.online_address.clone(),
        },
        Item::OnlineName => if editing() == 2 { format!("{}_", c.online_name) } else { c.online_name.clone() },
        Item::OnlinePort => if editing() == 3 { format!("{}_", c.online_port) } else { c.online_port.to_string() },
        Item::OnlineRouter => if c.online_router { "Automatic (UPnP)" } else { "Off" }.into(),
        Item::OrbitCamera => if !c.orbit_camera {
            "Original"
        } else if c.first_person {
            "First person"
        } else {
            "Orbit"
        }
        .into(),
        Item::MouseCamera => if c.native_camera { "Direct" } else { "Like a stick" }.into(),
        Item::Confirm => if c.circle_back { "New" } else { "Old (original)" }.into(),
        Item::Skip => if c.skip_cutscenes { "Every scene" } else { "Original rules" }.into(),
        Item::Octavianus => if d.octavian == sor_machine::octavian::Mode::Play { "Play" } else { "Skip" }.into(),
        Item::OctCutscenes => if d.octavian_cutscenes { "Watch" } else { "Skip" }.into(),
        Item::OctRecap => on_off(d.octavian_recap),
        Item::OctCoins => if d.octavian_coins { "Add" } else { "Lose" }.into(),
        Item::GuardSight => d.guard_sight.label().into(),
        Item::TravelMap => if d.travel_map == sor_machine::travel::Mode::Menu { "In game" } else { "Original" }.into(),
        Item::TravelHub => if d.travel_anywhere { "On" } else { "Off" }.into(),
        Item::MiniMap => d.minimap.label().into(),
        Item::MiniMapSize => ["Small", "Medium", "Large"][(d.minimap_size as usize).min(2)].into(),
        Item::MiniMapRange => ["Near", "Normal", "Far"][(d.minimap_range as usize).min(2)].into(),
        Item::DropPrompt => on_off(d.drop_prompt),
        Item::GuardAlarm => if d.guard_alarm { "By shouting" } else { "All at once" }.into(),
        Item::GuardNotice => if d.guard_notice { "Gradually" } else { "Instantly" }.into(),
        Item::Language => LANGUAGES[language_index(d.language)].2.into(),
        Item::SaveFolder => match &d.saves.folder {
            SaveFolder::Portable => "Beside the game".into(),
            SaveFolder::User => "Saved Games".into(),
            SaveFolder::Path(p) => short_path(p),
        },
        Item::MoreSaves => on_off(d.saves.more_saves),
        Item::CardMessages => if d.saves.card_messages { "Shown" } else { "Hidden" }.into(),
        Item::Backups => match d.saves.backups {
            0 => "None".into(),
            n => n.to_string(),
        },
        Item::PadRow(id) => ctx.pad.text(id, c),
        Item::ExRow(id) => ctx.display.modern.text(id),
        Item::CheatRow(id) => ctx.display.cheats.text(id),
        Item::StatRow(i) => stat_row(i).1,
        Item::Effect(i) => match d.effect(Effect::ALL[i]) {
            EffectMode::Off => "Off",
            EffectMode::Modern if crate::display::HAS_MODERN.contains(&Effect::ALL[i]) => "Modern",
            EffectMode::Modern => "Modern (coming)",
            EffectMode::Original => "Original",
        }
        .into(),
        Item::Hz => if d.sixty_hz { "60 Hz (NTSC)" } else { "50 Hz (PAL)" }.into(),
        Item::GameFx(i) => on_off(d.game_fx[i]),
        Item::FxPreset => d.preset().label().into(),
        Item::SetupPreset => current_setup(ctx, desktop).map_or("Custom", |i| SETUPS[i].0).into(),
        Item::GfxPreset => crate::gfx_preset::style_label(d).into(),
        Item::GfxQuality => crate::gfx_preset::quality_label(d).into(),
        Item::Delta => on_off(d.delta_time),
        Item::FastTransitions => on_off(d.fast_transitions),
        Item::SeamlessTravel => on_off(d.seamless_travel),
        Item::InstantFades => (if d.instant_fades { "Instant" } else { "Original" }).into(),
        Item::FastDecompress => on_off(d.fast_decompress),
        Item::PackLoading => (if d.pack_background { "Background" } else { "Wait" }).into(),
        Item::SkipLogos => on_off(d.skip_logos),
        Item::SkipIntro => on_off(d.skip_intro),
        Item::LoadingFacts => on_off(d.loading_facts),
        Item::GfxRenderer => d.startup.renderer.label().into(),
        Item::GfxApi if !crate::startup::DX12_READY => "Vulkan".into(),
        Item::GfxApi => d.startup.api.label().into(),
        Item::DebugTools => on_off(d.startup.debug_tools),
        Item::ExtraLevels => if d.difficulty.extra { "Story to Shadow of Rome, and Custom" } else { "The game's own only" }.into(),
        Item::CustomBase => sor_machine::difficulty::level_name(d.difficulty.custom.base).into(),
        Item::CustomAi => format!("As on {}", sor_machine::difficulty::level_name(d.difficulty.custom.ai)),
        _ => String::new(),
    }
}

/// The pad whose button names to show: the one used last, else the one
/// connected (its picture), else Xbox names.
fn pad_kind(ctx: &Ctx) -> PadKind {
    use crate::pad::art::Model;
    ctx.device.unwrap_or(match ctx.pad.model {
        Model::DualSense | Model::DualSenseEdge | Model::DualShock4 => PadKind::PlayStation,
        Model::SwitchPro => PadKind::Nintendo,
        _ => PadKind::Xbox,
    })
}

fn help(item: Item, ctx: &Ctx) -> String {
    let pad = |b| button_label(b, Some(pad_kind(ctx)));
    match item {
        Item::Header(_) => String::new(),
        Item::Mode => "Borderless covers the screen and switches away instantly. F11 also cycles modes.".into(),
        Item::Resolution if ctx.display.mode != Mode::Fullscreen => {
            "Borderless and Windowed use the desktop resolution.".into()
        }
        Item::Resolution => "The screen resolution in Fullscreen mode.".into(),
        Item::Aspect => "Wide shapes show more to the sides, for 16:9, 16:10 and ultrawide screens. Match screen follows the window. F9 switches to 4:3 and back.".into(),
        Item::HudArea => "Where the HUD sits on a wide picture: at the screen's edges, within a 16:9 area in the middle, or where the PS2 put it.".into(),
        Item::Shape2d => "True shape keeps the HUD, menus and movies as the game drew them, with bars beside 4:3 screens. Stretched fills the screen.".into(),
        Item::Fov => "How much of the scene the camera shows. Only the picture changes; the game's own camera is not touched.".into(),
        Item::Menus => "16:9 pictures draws the title, menus, briefings and other 2D screens from 16:9 versions of their pictures (wide-art folder, or a mod's), so they fill the screen like the game; screens without one use Fill screen. Fill screen keeps them their shape in the middle with the sides carrying on their edges softly. Original 4:3 shows black bars at the sides.".into(),
        Item::Movies => "HD plays the upscaled movies the launcher's Upscale movies extra made (the original where a movie has none yet). Original plays the game's own movies, decoded straight to the graphics card and drawn smoothly at your resolution.".into(),
        Item::PauseScreen => "Modern draws the pause menu at your screen's resolution, in the same style as these settings. Every line does what it always did. Original shows the game's own menu.".into(),
        Item::TitleScreen => "Modern 16:9 draws the title screen at your screen's resolution: the picture fills a wide screen from the first frame, \"Shadow of Rome\" is drawn as sharp metal letters, and the menu lines are spaced so they never overlap. Original shows the game's own title (its 4:3 picture and sprite menu).".into(),
        Item::Cutscenes => "Black bars keeps the game's bars above and below in-game cutscenes. Fill screen shows them on the whole screen, as the movies are: the camera is a little closer, so a strip at each side is cut off. Original 4:3 has bars all round.".into(),
        Item::Text => "Crisp redraws the game's text with a sharp font at any size, in messages, on the HUD and in the game's pictures. F8 also switches.".into(),
        Item::ButtonIcons => "Your device shows sharp icons for what you are playing with: PlayStation, Xbox or Nintendo buttons, or your keys and mouse. Original PS2 shows the game's own button pictures whatever you play with.".into(),
        Item::MessageWords => "Your device makes tutorials and hints name the keys or controller buttons you are playing with (the RB button, the G key), and puts a few spelling slips in the English text right. Original PS2 keeps the game's own words. English only.".into(),
        Item::ItemPictures => "Sharp gives the small pictures on the HUD clean edges: the weapons, shields, food and other things you hold, and with the Modern HUD style the coin (drawn anew) and Octavianus's item box. The pictures stay the same. Original PS2 shows the game's own, or your texture set's.".into(),
        Item::TextureSource => "Loaded once reads each texture from the game's own texture files once, when the area loads, the way a PC game does. PC store reads them from the uploads the game repeats every frame, kept as PC images. PS2 memory decodes them from the emulated PS2 graphics memory, as the PS2 did. The picture is the same in all three.".into(),
        Item::HudStyle => "Modern draws the arena's crowd meter in code, sharp at any size: it shows the crowd's true excitement (the game's own bar jitters a few pixels every frame), moves smoothly, glows as the crowd nears its peak, pulses when it is full and rolls the salvo total up with a +N for each new salvo. Exact keeps the game's own HUD pictures.".into(),
        Item::HudRenderer => "PC draws the HUD, menus and text with their own renderer, and the gameplay HUD straight from the game's HUD parts (life gauge, item box, crowd meter, icons), each kept at its own edge of the screen or over what it points at. Native uses the same renderer but places the HUD by looking at the picture. Both stay apart from the 3D picture so anti-aliasing and upscalers never blur them. Original draws them like the PS2 did, into the picture (the motion blur then smears them faintly, as on the console).".into(),
        Item::Fps => "Top left. FPS only: frames per second and frame time. Compact adds the 1% low (the slowest frames) and CPU and GPU time. Full adds where each frame's time goes, which renderer and graphics API are drawing, and how much of the picture the native renderer draws. F7 also cycles.".into(),
        Item::FpsCap => "Most frames shown a second (0 = no cap). The game itself always runs at 60; frames in between are drawn from the newest camera. With G-Sync/FreeSync, set it a few fps under the screen's refresh rate.".into(),
        Item::AntiAliasing => "Smooths jagged edges and shimmer on characters and levels by blending each frame with the last ones (the HUD and text stay sharp). TAA works on any GPU at your screen's resolution. DLSS (NVIDIA AI; needs an RTX GPU and a build with DLSS), AMD FSR (FSR 4 on Radeon GPUs that have it, FSR 3.1 on any other GPU including Steam Deck), Intel XeSS (best on Intel Arc, also runs on other GPUs) and the built-in FSR 1 (any GPU) can also draw the 3D at a lower resolution and upscale it: see Upscaling. Off shows the original picture.".into(),
        Item::Sharpening => "Gives back fine detail after anti-aliasing (TAA, DLSS or FSR), which blends frames and softens the picture a little. 0% is off; around 50% suits most screens; higher looks crisper but can add halos on edges. The HUD and text are never sharpened.".into(),
        Item::FrameGen => "NVIDIA DLSS frame generation: the GPU adds 1 to 3 made-up frames after each real one, for a much higher frame rate on RTX 40 and 50 cards. Turns TAA on (it needs motion vectors) and VSync off, and replaces In-between frames while on. Needs NVIDIA's Streamline files next to the exe (sl.*.dll, nvngx_dlssg.dll) and takes effect at the next start.".into(),
        Item::Upscaling => "With DLSS or FSR: the resolution the 3D is drawn at before it is upscaled to your screen. Lower is faster; Native draws at full resolution (DLSS: DLAA, the sharpest). Menus always use your screen's resolution.".into(),
        Item::BloodPools => "How many pools of blood stay on floors and walls before the oldest fades. The PS2 game keeps 64. Only the picture changes, but fades come later, so later random rolls differ from the original. Original keeps the game exactly as it was.".into(),
        Item::PeopleDetail => "Full detail keeps everyone in their detailed model however far away they stand. The PS2 swapped people for a simple version with about a third of the detail from 7 metres on, which shows on a sharp screen. Only the picture changes. Online, everyone uses the host's choice. Original is the PS2's swap (further away with Draw distance above Original); the Original effects preset sets it back.".into(),
        Item::DrawDistance => "Keeps characters and objects in full detail further away, and draws models and level parts that the game would drop in the distance. 2x doubles every distance. Only the picture changes: the game, its AI and saves run exactly as before. Original uses the PS2's distances; the Original effects preset sets it back.".into(),
        Item::Sky => "Modern replaces the painted skies: clouds with real depth that drift slowly by, a sun or moon where the light comes from, and stars at night. Every place keeps its own mood and time of day, and the hills and towns in front of the sky stay. The first time you see a sky its clouds are made in the background for a few seconds, then kept. Original is the game's painted sky. Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::Textures => "Remastered draws every texture 4x sharper, upscaled on your PC by a model trained on game textures (for now made with the developer tool Enhance.bat, option 3). Enhanced is the first upscale (Real-ESRGAN), made by the launcher's Generate enhanced textures extra. Textures the chosen set lacks fall back to the next one. Original is the game's own; the Original effects preset sets it back.".into(),
        Item::TextureEdges => "Smooth hides the seams where textures meet: material shading no longer lights a thin ridge along every texture's edge, Enhanced/Remastered textures that repeat (sand floors, walls) are joined back up where each copy meets the next, and the rest blend their outermost texels back to the game's own colour so neighbouring textures line up again. In the forest, pieces of ground that met in a straight cut line (pebbles, soil, leaves, moss) grow into each other stone by stone. Only borders change. Colours switch at once; material shading and ray tracing pick it up the next time the game starts. Original uses the texture packs and the forest ground exactly as they are; the Original effects preset sets it back.".into(),
        Item::ShadowOverlap => "Merge stops a character's shadow from darkening ground that is already in a building's shade, so shadows don't double up. Original darkens it twice, as the PS2 did. Native renderer only; the Original effects preset sets it back.".into(),
        Item::FullFont => "Where the game's messages are reworded for the PC (save folder instead of memory card, keyboard keys instead of PS2 buttons), the new words may use every letter of the game's font. List only uses just the letters that message list already contains, so some messages keep their PS2 wording (how the port worked before). Applies to messages loaded after the change.".into(),
        Item::Relief => "Joints between stones, planks and cobbles become real shapes instead of a trick of the texture: they stand out at edges and corners and catch light and shadow, with ray tracing too. Replaces Parallax surfaces where it draws. Only the picture changes: walking and hits stay the same. Rough stone, brick and rock go deep; plaster, wood and marble only a little. Works in the areas of the story. Costs memory and some speed.".into(),
        Item::Foliage => "Trees, bushes and vines sway in a gusting breeze, and grass tufts grow out of the grass patches on the ground and sway with it. Only the picture changes: the game plays exactly as before. Native renderer only. Off draws the plants exactly as the game does; the Original effects preset turns it off.".into(),
        Item::CrowdRt => "How the detailed crowd's spectators take part in ray tracing and path tracing (their shadows, bounce light and reflections). Full traces every spectator in their exact pose, rebuilt every frame: the most exact, and very heavy on the processor with a full arena. Instanced traces each spectator as the nearest of a few shared canned poses, placed like a copy: far faster, and only their shadows can be a beat behind their movement. Off leaves the crowd out of the rays. The crowd you see on screen is the same in all three.".into(),
        Item::StreetCrowd => "The crowds in streets and squares, such as the Forum at night. 3D: real people stand where the game has flat cut-outs and crude folded figures. They are the game's own townspeople and legionaries, in the same clothes as the people in front of them; they shift their weight and look around, and are lit like everyone else, with ray tracing too. Only the picture changes: the game plays exactly as before. Costs some graphics card time in a full square. Flat: the crowd as the game draws it; the Original effects preset picks this.".into(),
        Item::DetailedCrowd => "The arena stands fill with animated 3D spectators (the game's own townsfolk) in place of the flat crowd pictures on screen: they sway, look around and cheer, pump their fists or clap as the crowd meter fills. Only the picture changes: the game plays exactly as before. Native renderer only; heavier on the graphics card (about a million extra triangles in a full arena). Off draws the crowd exactly as the game does; the Original effects preset turns it off.".into(),
        Item::Cloth => "Kilts, tunic hems, skirts and robes swing and sway with the character's movement and a light breeze instead of moving stiffly with the hips. Only the picture changes: the game's animation, hits and saves are exactly as before. Native renderer only. Off draws them exactly as the game does; the Original effects preset turns it off.".into(),
        Item::Bodies => "Defeated enemies stay on the ground instead of fading away, up to this many (oldest go first; cleared when you leave the area). Only the picture changes: the game still removes them, so spawns, AI and saves are exactly as before. Native renderer only; held weapons stay with the body, blood and dropped weapons are not kept yet.".into(),
        Item::ToneMapping => "A film-like response to light on the 3D: bright skies, fire and sun roll off smoothly instead of clipping to flat white, and colours keep their hue in highlights. Filmic (AgX) is soft and natural; ACES has more contrast and punch. Midtones keep the game's brightness; the HUD and text are left alone. Off shows the picture exactly as before. Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::AutoExposure => "With tone mapping: the picture's brightness eases towards what the scene needs, like an eye or camera adjusting when you walk from a dark cell into the sun (about a second). Kept within limits, so the game's own lighting still sets the mood.".into(),
        Item::Fog => "Atmosphere on the 3D: haze that thickens with distance and hangs low near the ground, lit by the sky's colour and glowing around the sun, plus light shafts from bright sky around the sun. Light is a faint haze, Heavy a misty day. The game's own fog is kept. Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::MotionBlur3d => "Modern motion blur on the 3D, like a film camera's shutter: every pixel blurs along its own motion, so turning the camera smears the world and a swinging sword, arm or running fighter blurs along its own path, while still things stay sharp. The blur is the same length at any frame rate (in-between frames at high fps included). Low is a short shutter, High a longer one. Camera cuts are never blurred. The HUD stays sharp. Off in the Original style. Separate from the game's own blur effect. Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::LensGlare => "Glare from a real lens: faint coloured ghosts mirrored across the screen and a soft halo from the brightest spots (sun, fire, bright sky). Separate from the game's own lens flare effect. Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::Chromatic => "Colour fringes that grow towards the edges of the screen, as a real lens splits red and blue slightly. The middle of the screen stays sharp. Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::LensDof => "A real lens's blur on the far distance: bright spots open into soft discs, and nearer things keep clean edges. It starts and ends where the game's designers set it for each area. Low is gentle; High is wider and also softens what is right in front of the camera. Your character, enemies near you and the HUD stay sharp. Separate from the game's own Depth of field under Effects. Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::LensFocus => "In the places where the game focuses on one spot (parts of the villas and some scenes), what lies behind it goes softly out of focus, with the same lens blur as Depth of field. Elsewhere it does nothing. Separate from the game's own Focus blur under Game effects. Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::DriftingMist => "In the few places where the game has mist, it hangs in the world as slow drifting banks: thin around you, thicker with distance, lying low, with things standing in it. Elsewhere it does nothing. Separate from the game's own Mist under Game effects, which slides a flat pattern over the screen. Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::Vignette => "Corners slightly darker than the middle, as a real lens shades them, drawing the eye to the centre. Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::Hdr => "HDR output for an HDR display (turn HDR on in Windows display settings): highlights go brighter than white, up to your display's peak. HDR10 suits most displays and works with frame generation; scRGB is the same picture in 16-bit. Takes effect once the game presents through its own Vulkan / Direct3D 12 window, which is being finished now; until then the picture stays SDR.".into(),
        Item::HdrBrightness => "With HDR: how bright white menus, text and the game's normal brightness are, in nits. Raise it in a bright room, lower it in the dark. Highlights above that use the rest of your display's range.".into(),
        Item::EyeGloss => "Wet, sharp highlights on eyes and a soft sheen on teeth, where the material pack marks them (eye and teeth boxes in mods\\pbr-materials\\materials.txt). Part of Material shading: needs it on.".into(),
        Item::StrandHair => "Hair gets fine strands and the two shiny highlights real hair has, running the way the hair is painted. Only the picture changes. Part of Material shading: needs it on.".into(),
        Item::SkinBlood => "Wet, dark red blood spreads over a fighter's skin as they lose life, the player and enemies alike, stronger on Heavy. Only the picture changes. Part of Material shading: needs it on.".into(),
        Item::Sweat => "A damp sheen on skin that catches the light, stronger on Heavy. Part of Material shading: needs it on.".into(),
        Item::CharacterLook(_) => "Draws this enemy or NPC (named by its folder in extracted\\models\\enemies-and-npcs) as a model you imported (Game > Modding > Import character model), everywhere it appears. Original is the game's. Only the picture changes: animations, hits and gameplay stay the game's. Native renderer only.".into(),
        Item::AgrippaLook => "Draws Agrippa as a model you imported (Game > Modding > Import character model; any rigged human model: glTF, GLB or VRM), fitted to the game's skeleton, in every outfit. Original is the game's Agrippa. Only the picture changes: animations, hits and gameplay stay the game's. Native renderer only.".into(),
        Item::OctavianusLook => "Female draws Octavianus as a woman in every outfit: a remade figure and face on the same skeleton and animations, with a Roman hairstyle (mods\\octavianus-female). Male is the game's Octavianus. Models you imported (Game > Modding > Import character model) follow. Only the picture changes; the story, voice and gameplay stay as they are. Native renderer only.".into(),
        Item::HdModels => "Draws the high-detail versions of characters and props that mods bring (remade models in a mod's hd-models folder, built with sor-extract --hd) in place of the game's own. Only the picture changes: the game loads, animates and plays with its original models. Native renderer only.".into(),
        Item::BloodLook => "Realistic: blood on the ground lies on the real surface (over bumps in the sand, down steps, on slopes) instead of flat squares floating over it, with rounded liquid edges. Fresh blood is wet and glossy dark red and catches the light; it dries to a matte brown over a few minutes. Original: the game's own flat splats. Only the picture changes. Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::SmokeLook => "Realistic: the smoke over fires is a soft cloud with depth. It glows orange near the flames, darkens as it rises, takes the light of the sun or moon, and fades softly where it meets walls, the ground and people. Original: the game's own flat puffs. The flames stay the same. Only the picture changes. Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::Footprints => "Feet press prints into sand as people walk and run, and a body that falls leaves its outline. Prints fade after about a minute and a half. Only the picture changes; the game is the same. Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::Dust => "Puffs of dust kicked up by running steps, hard landings and falls, in the colour of the ground and lit by the sun. Only the picture changes. Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::WetSurfaces => "Wet ground: Damp makes stone, marble and sand darker and glossy, Puddles adds standing water that mirrors the scene and the sky, Rain adds ripples on top. Reflections come from the screen (and ray tracing, when on). Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::VolumetricLight => "Sunlit fog that shadows fall through: light shafts from behind pillars, walls and people, haze that hangs near the ground. With ray tracing on the shadows in the fog are ray traced; otherwise they come from the screen. Light is subtle, Heavy a misty morning. Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::CloudShadows => "Slow-moving shadows of clouds drifting over the ground and walls outdoors, and the same clouds dimming the light in the fog. Needs the Vulkan or Direct3D 12 renderer.".into(),
        Item::Materials => "Shades characters, weapons, floors and walls with full materials: bumps from normal maps, soft light through skin (subsurface scattering), shine on metal, leather and stone, and darker cracks. Needs the material pack (for now made with the developer tool Make materials.bat) and the Vulkan or DX12 renderer. Off draws them exactly as the game does; the Original effects preset turns it off.".into(),
        Item::Parallax => "Gives floors and walls real depth: sand, stone and brick show relief that shifts with the camera (parallax occlusion mapping). Uses a texture pack's height maps, or reads them from the textures. Native renderer only; the Original effects preset turns it off.".into(),
        Item::PathTracing => "Lights the 3D with path tracing: the sun, torches and other lights cast real shadows from everything, light bounces between surfaces and shiny parts get traced reflections. It replaces the game's own lighting, so it looks less like the original. Needs a GPU with ray tracing; heavy. Turning it on sets anti-aliasing to DLSS and upscaling to Performance: with anti-aliasing Off or TAA it traces every pixel of the full screen, about 4x slower. Off keeps the original lighting.".into(),
        Item::SkinScattering => "Path tracing lets light soak into skin and come out a little further on: for each skin pixel it traces short rays to nearby points on the surface, with red travelling furthest, as in real skin. Shadow edges on faces and arms turn soft and warm (light shining through thin parts like ears is not done yet). On: real skin's distances. Strong: three times further, which shows more at the game's camera distances. Needs the skin maps of the material pack (mods\\pbr-materials). With regular ray tracing (path tracing off) skin gets the same soft, warm shadow edges from the traced shadows, and is shaded as rough skin, never as metal. Off: skin lit like any other surface.".into(),
        Item::BounceRays => "Path tracing: how many pixels trace new bounce-light rays each frame. Half per frame: alternate pixels each frame, the others keep the bounce light they found last frame (re-weighted for this frame, ReSTIR), which costs about half of the bounce-light rays and looks the same when still; moving lights catch up one frame later. Every pixel: new rays everywhere every frame. Only matters with Path tracing on.".into(),
        Item::ReflectionReuse => "Path tracing lets each glossy reflection (polished metal, wet stone, armour) reuse the reflected paths it found last frame, re-weighted for this frame's view (ReSTIR path reuse). Same reflections on average with less flicker and noise, for a small cost (a few more textures read and written). Mirror-like surfaces are left as they are. Off: each frame's reflection rays alone. Only matters with Path tracing on.".into(),
        Item::OpacityMicromaps => "Ray tracing marks which parts of see-through models (hair, banners, crowd cards, grates) are solid or empty, once per model, so the graphics card skips them itself instead of asking the shader for the texture at every hit. Same picture, faster rays. Needs Vulkan and a card that supports it (for example NVIDIA RTX 40 and 50 series); elsewhere it does nothing. Off: every hit on those models is checked in the shader, as before.".into(),
        Item::BlueNoise => "Path tracing spreads its first random choices per pixel (bounce and reflection directions, which light to sample, soft-shadow jitter) as blue noise across the screen and over frames, instead of plain random. The light is the same on average; the leftover noise is finer and evenly spread, so the denoiser gets a cleaner, steadier picture. Off: plain random. Only matters with Path tracing on and Ray Reconstruction off: Ray Reconstruction always gets plain random (it kept the blue noise as slanted ripples on walls).".into(),
        Item::RadianceCache => "Path tracing keeps a cache of the light bouncing around the world (a SHaRC-style hash grid). On: bounce light also carries light from every further bounce, so rooms and shaded corners fill with light more like the real thing, and most bounce rays take the cached light instead of tracing on, which is faster. Off: one or two bounces as before. Only matters with Path tracing on.".into(),
        Item::RayReconstruction => "Uses NVIDIA DLSS Ray Reconstruction to clean up the path tracer's noise: sharper, steadier light than the built-in denoiser. Needs an RTX GPU, a recent driver and a build with DLSS; otherwise the built-in denoiser is used. Only matters with Path tracing on.".into(),
        Item::DynamicLights => "Turns the game's own light sources, and every fire, torch and brazier the game drew without a light, into real lights: they flicker and throw soft shadows of characters (and, with the Full style, of levels and props) that move with the flames, and at night the moon lights the ground and casts shadows. Strong adds more firelight. Needs Ray tracing on (any level). Off keeps the game's lighting; the Original effects preset turns it off.".into(),
        Item::FireFlicker => "Campfires, torches and braziers flicker: their light pulses and sways with the flames, in Dynamic lights and in Path tracing (needs one of them on to be seen). Off keeps fires steady; the Original effects preset turns it off.".into(),
        Item::LightSources => "Where the light comes from with ray tracing or path tracing on. Visible: from the sun, sky, moon, flames, lamps, candles and windows of the place (a few soft lamps stay in corners none of them reaches), with darker nights, the arena crowd standing in the same sun and shade as the stands, and (path tracing) every light of a place on at once, wherever you walk. Before: extra lamps nobody can see fill in some rooms and nights, and only the 32 lights that matter most around you are on.".into(),
        Item::FireArea => "With path tracing, fires (campfires, torches, braziers) light the scene as glowing balls the size of their flames, so the shadows they cast are soft and widen away from the object, like real firelight. Off: each fire is a single point with hard-edged shadows, as before.".into(),
        Item::DynShadows => "How dynamic lights (fires, torches) trace their shadows. Fast: one pixel in four traces its shadow rays and the pixels around it on the same surface share the result (edges still trace their own), about four times cheaper. Full: every pixel traces its own, the most exact.".into(),
        Item::FireEmbers => "Glowing embers rise from campfires, torches and braziers, drift and cool from orange to red. Works with or without ray tracing. Off shows the game's fires as they were; the Original effects preset turns it off.".into(),
        Item::LampBrightness => "With dynamic lights: how brightly candles, wall lamps, torches and fires light the room around them. 100% is tuned so a candle lights the wall it hangs on and a camp fire lights the camp; lower it for darker, moodier rooms, raise it for stronger firelight.".into(),
        Item::StableLighting => "With ray tracing on, the game's light on each character is aimed at the nearest lamp from where the character stands, and the whole room is lit with it, so walking a few steps swings the room's light and shadows with you. On holds that light still while you walk and eases changes in. Off lets it follow the character as the game aims it; the Original effects preset turns it off.".into(),
        Item::Reflections => "Reflections on water, wet ground and shiny armour and weapons. Ray-traced shows what is really there, also things off screen; Screen-space reuses what is on screen (cheaper, and works on any GPU, but reflections fade at the edges of the picture). Ray-traced uses screen-space on a GPU without ray tracing. Auto follows Ray tracing (on from High). Off keeps the original look; the Original style turns it off.".into(),
        Item::AmbientOcclusion => "Soft contact shadows where things meet: in corners, under ledges, around feet and under characters. Ray-traced is the most accurate; Screen-space works on any GPU. Ray-traced uses screen-space on a GPU without ray tracing. Auto follows Ray tracing (on from Medium). Off keeps the original look; the Original style turns it off.".into(),
        Item::RayTracingStyle => "Faithful keeps the game's own lighting look: only characters cast shadows and nothing gets darker than the original. Full lets levels and props cast shadows too, removes that floor and doubles the bounce light: more real, less like the original, and it can get dark indoors. Only matters with Ray tracing on.".into(),
        Item::RayTracing => "Ray-traced lighting on characters and levels, drawn over the game's own light. Shadows: characters cast real shadows. Medium adds ambient occlusion. High adds bounce light, reflections and PBR highlights. Ultra traces at full resolution. Needs a GPU with ray tracing; the game itself is unchanged.".into(),
        Item::TextureCompression => "On keeps texture packs (Enhanced/Remastered colours and material maps) BC7-compressed in video memory: a quarter of the size, the way PC games ship their textures, very hard to tell apart. A texture's first use draws it uncompressed for a moment while it is compressed in the background; the copy is kept in the texture-cache folder (up to 3 GB), so later visits load it straight away. Off keeps the packs exact, using four times the video memory. Vulkan and Direct3D 12.".into(),
        Item::Meshlets => "On splits big level pieces into small clusters of 64 triangles and lets the GPU skip the ones that are off screen, so less is drawn. Off draws every piece whole. The picture is the same either way. Vulkan only; Direct3D 12 always draws whole pieces.".into(),
        Item::FrameTiming => "Free: like other PC games, every frame shown is drawn for its own moment, one after another as fast as your PC allows, and none waits for room between the game's frames. The picture is about one game frame (17 ms) behind the game. Fit: the game's frame is shown at once and in-between frames are only added where they fit before the next one (the old way).".into(),
        Item::GameStep => "Every frame: each picture shows movement, turning, animation and the camera where the game has them at that very moment, with your newest input, however many frames a second your PC draws. Enemy choices, hits, combos and timers still happen 60 times a second, so the game keeps its speed. Takes more processor time. Needs the PC 3D renderer. If your graphics card has no time to spare, the game shows its own 60 pictures a second until it has. 60 a second: as before.".into(),
        Item::EvenPace => "On: pictures come evenly spaced, each a fixed time after its moment in the game, so motion feels steady even when the graphics card takes a few ms more or less for some of them; the picture is about 4 ms later. Off: each picture is shown as soon as it is ready (a little sooner, less even). Only with VSync off.".into(),
        Item::KeepSpeed => "On: when your GPU can't draw 60 frames a second, the game itself still runs at full speed and the frames it can't keep up with are skipped, like other PC games. Off: the game slows down with the GPU, as the PS2 did.".into(),
        Item::Renderer3d => "PC draws each game frame's 3D into a picture of its own, the size of your screen, so in-between frames only redraw the 3D (much cheaper, so more of them fit). Original draws into the PS2's frame buffers as before. Both look the same; scenes the PC way cannot draw yet fall back to Original by themselves.".into(),
        Item::Inbetween => "Adds frames between the game's 60 a second, on top of the game's own: characters, level and camera are moved to the moment shown, the HUD stays as the game drew it. The frame rate goes above 60 as far as your GPU allows (Frame rate cap limits it). The game itself always runs at 60, exactly as before.".into(),
        Item::VSync => "Off shows each frame at once (lowest delay, may tear). On waits for the screen. Fast never tears and never waits: the newest frame is shown at each refresh.".into(),
        Item::FpsGraph => "A graph of the last 240 frame times, with lines at 60 and 30 fps. Spikes are stutters.".into(),
        Item::Sensitivity => "How fast the mouse turns the camera (click in the game to use the mouse).".into(),
        Item::InvertY => "Moving the mouse up looks down.".into(),
        Item::LockMode => "Hold: lock on while the lock-on button is held. Toggle: press once to lock on, again to let go.".into(),
        Item::CrouchMode => "Hold: crouch while the crouch button is held. Toggle: press once to crouch, again to stand up.".into(),
        Item::LockMarker => "A marker over the enemy you are locked on to: the PC one, the game's own icon, or both.".into(),
        Item::LockSize => "How big the PC lock-on wreath is: Small, Medium or Large (the first size it had).".into(),
        Item::LockHealth => "The locked-on enemy's health on the wreath: Bar (a bar the ribbon is tied over), Ring (a ring inside the wreath, filling up from the ribbon) or Off. Health just lost shows pale for a moment.".into(),
        Item::GameSubtitles => "Subtitles in cutscenes and conversations (the game's own setting, saved with your game).".into(),
        Item::GameTutorial => "The tutorial messages that explain the controls as you play (the game's own setting).".into(),
        Item::GameViolence => "On: enemies can be cut into pieces and the pieces used as weapons (the game's own setting).".into(),
        Item::GameBlood => "Blood on, off, or green (the game's own setting).".into(),
        Item::CamUd => "Reverse flips the camera's up / down on the right stick and the mouse (the game's own setting).".into(),
        Item::CamLr => "Reverse flips the camera's left / right on the right stick and the mouse (the game's own setting).".into(),
        Item::AutoCamera => "On: the camera swings behind you by itself as you move (the game's own setting). The orbit camera on the Keyboard page never does.".into(),
        Item::AutoLock => "On: the game locks on to the nearest enemy by itself (the game's own setting).".into(),
        Item::Character => format!(
            "Each character has their own buttons; in the game they switch by themselves. Left / right to see and change another's. {}",
            crate::input::COMBOS[ctx.controls.character()]
        ),
        Item::OptionsScreen => "Options in the title and pause menus: open these settings (their Game page) or the original Options screen.".into(),
        Item::CoopKills => "In a co-op run, a card at the end of every level shows each player's kills (and the run's total).".into(),
        Item::CoopColours => "Each co-op player's armour in the colour they pick on the co-op seat screen (Up / Down there). Original keeps everyone in the game's own colours.".into(),
        Item::CoopCamera => "Shared: one camera frames all players (the original game's camera, moved to their middle). Split screen: every local player gets their own part of the screen, side by side for 2 players and quarters for 3 or 4, each following the game's camera from where that player stands. Online play always uses its own screen per PC.".into(),
        Item::CoopTags => "P1..P4 floating over each co-op player, in their colour, so you can tell who is who.".into(),
        Item::OnlineHost => "Opens your game to a friend on another PC: they join as player 2, wherever you are (title or mid-story). Friends on the internet need your internet address and the port open on your router (TCP and UDP). Experimental.".into(),
        Item::OnlineAddress => "The host's address: an IP like 203.0.113.5 (or 192.168.1.20 at home), with :port if it is not the one below. Enter to type it.".into(),
        Item::OnlineJoin => "Joins the host's game as player 2. Your own game is kept and comes back when you leave; nothing is saved to your PC while in theirs.".into(),
        Item::OnlineName => "Shown to the other player (and in chat). Enter to type it.".into(),
        Item::OnlinePort => "The port a host opens (and a friend joins on, unless the address says another). Left / right, or Enter to type it.".into(),
        Item::OnlineRouter => "While you are in an online lobby or game, ask your router to open the port by itself (UPnP), and close it again when you leave. Off: forward the port yourself (TCP and UDP).".into(),
        Item::OnlineLeave => "Leaves the online game (or stops hosting). A friend goes back to their own game.".into(),
        Item::CoopTitle => "Adds a Co-op line under the title's own menu: Story Together, Survive Together (endless arena waves) and Fight Each Other. Off shows the original title.".into(),
        Item::Coop => "A second controller joins as player 2 when you press its Start (Options), right in the fight. Made for arena fights; story levels are experimental. Off plays exactly as the original.".into(),
        Item::OrbitCamera => "Orbit lets the mouse swing the camera freely around your fighter. First person puts the camera at your fighter's eyes with the body, arms, weapon and shield still there (works in VR too). Original keeps the game's own follow camera.".into(),
        Item::MouseCamera => "Direct turns the camera by how far the mouse moves, as in PC games. Like a stick drives the right stick.".into(),
        Item::Key(_) => "Enter or click to change; Delete clears. A key used elsewhere moves here.".into(),
        Item::ResetKeys => "Put every key, mouse button and mouse setting back to the default.".into(),
        Item::Confirm => format!(
            "Every game menu and prompt: New = {s} confirms, {e} goes back. Old = the original ({s} or {e} confirms, {n} goes back). These pages: {s} select, {e} back, {l} / {r} tabs.",
            s = pad(Button::South),
            e = pad(Button::East),
            n = pad(Button::North),
            l = pad(Button::LeftTrigger),
            r = pad(Button::RightTrigger),
        ),
        Item::Pad(_) => "Select, then press a button. Two buttons trade places when you reuse one.".into(),
        Item::ResetPad => "Put every controller button and stick setting back to the default.".into(),
        Item::Skip => "Every scene: hold Start or Esc to skip any cutscene. Original: only where the game allows.".into(),
        Item::Octavianus => "Play: the original game. Skip: Octavianus's stealth missions are skipped; the three rows below choose whether their cutscenes still play, whether a recap card tells what he learns, and whether the Fortune Coins they hold are added. Progress, saves and chapters stay as if the mission was played.".into(),
        Item::OctCutscenes => "Watch: a skipped mission's opening, middle and closing cutscenes still play, only the sneaking is skipped. Skip: straight to the end of the mission.".into(),
        Item::OctRecap => "After a skipped mission, a 16:9 card sums up what Octavianus saw and learned. Press Enter, Space or Cross to go on.".into(),
        Item::GuardSight => "How far and how wide the guards in Octavianus's stealth missions see you. Original: as the game has it. Reduced: three quarters as far and a little narrower. Short: half as far and narrower. A guard still notices you right beside it, and walls block its view as before. While Octavianus wears a disguise they see as in the original. Takes effect at once; the mini map's cones follow. Other enemies are not changed.".into(),
        Item::OctCoins => "Add: the Fortune Coins a skipped mission holds (on the ground, in breakable objects and on guards) go into Octavianus's purse, as if he had picked them all up. Lose: no coins, like an unplayed mission.".into(),
        Item::TravelMap => "In game: the game's own map of Rome is drawn over the scene, with no map screen or fade; pick a place, or press Back, Start or Esc to stay where you are. Original: the game's own map screen.".into(),
        Item::MiniMap => "A round map in the top right corner with you in the middle, the guards around you and what each guard can see, worked out from the game's own guard AI: its view cone, the half circle right in front of it where it notices you even from the side, and (faint ring) how far it hears. Pale = calm, orange = getting suspicious, red = alert; up is where the camera looks. Walls also block a guard's view, which the map does not show. Stealth missions: only where guards follow the stealth rules (Octavianus's missions). Always: whenever you play. Off: the original game.".into(),
        Item::MiniMapSize => "How big the mini map is on screen.".into(),
        Item::GuardAlarm => "By shouting: only the guard who saw you knows. He shouts, and guards who can hear him join in (12 metres in the open, 6 through walls); after that he tells whoever he comes near. The others keep their rounds. All at once: the original game, every guard in the area knows where you are the moment one of them sees you.".into(),
        Item::GuardNotice => "Gradually: a guard in Octavianus's stealth missions who sees you takes about a second to be sure, less when you are close or running, more when you crouch. A mark over him fills while he looks and empties when you get out of sight; red means he raises the alarm. In a disguise the guards behave as in the original: they get suspicious first and look round. Instantly: the original game, alarm at first sight.".into(),
        Item::DropPrompt => "Shows the key or controller button that drops what Octavianus holds, under his item box while he holds something. Off: the original game, which never says.".into(),
        Item::MiniMapRange => "How far the mini map reaches: Near about 15 m, Normal about 25 m, Far about 40 m from you to the edge.".into(),
        Item::TravelHub => "On: hold Select (or press the travel map key, M) anywhere outdoors in the hub to open the travel map; a quick tap of Select still does what it did. Not indoors, in missions or during scenes. Needs Travel map: In game.".into(),
        Item::Language => "The game's text and speech language, from the next start.".into(),
        Item::Hz => "The game's own speed, not your screen's refresh rate: 60 Hz is the smooth mode, 50 Hz the original European speed. From the next start. Frames shown a second follow Frame rate cap, VSync and In-between frames.".into(),
        Item::Delta => "Below 60 fps the game keeps its real speed: it runs every 60 Hz step it owes, so gravity, timers, AI and the camera all behave exactly as at 60. Off: the game slows down instead, as on the PS2. Above 60 fps, see In-between frames.".into(),
        Item::SkipLogos => "At start, goes past the content warning and the Capcom logo. Off shows them as the PS2 did. From the next start.".into(),
        Item::LoadingFacts => "While the game loads for more than a moment (starting a game, a slow area change), shows a painting of ancient Rome and a short historical fact instead of a still or black screen. Off: no card, loading looks as before.".into(),
        Item::SkipIntro => "At start, goes straight to the title menu without the opening movie (it still plays on the title screen when you leave it alone). From the next start.".into(),
        Item::PackLoading => "Background reads the texture packs' files while the game keeps running: a texture shows as the game's own for a moment and then sharpens, and loading into an area never freezes the game. Wait has each draw wait for its files, as before (freezes of several seconds when a new area appears).".into(),
        Item::FastDecompress => "Unpacks the game's data at PC speed instead of running the PS2 routine step by step: the same data, loads about ten times quicker. Off loads at the original speed.".into(),
        Item::InstantFades => "Instant: the black fades and wipes between screens (title, menus, options, areas) finish at once, and where the screen would sit black the last picture stays instead. Screens move on sooner. Original: the PS2's fades and wipes.".into(),
        Item::SeamlessTravel => "Going from one area to the next keeps the picture on screen until the new area is ready: no wipe, no black Now Loading screen, no fade. The game runs exactly the same steps, just without showing or waiting for them. Off shows the original wipe and loading screen (Fast area transitions still shortens the wait).".into(),
        Item::FastTransitions => "Skips the black screen between areas: the PS2 kept it up about two seconds while the music faded out. The game runs exactly the same ticks, just without waiting. Off keeps the original pause.".into(),
        Item::GfxRenderer => "Native: the new PC renderer draws characters, levels, effects, HUD and movies. PS2 path: everything through the PS2 graphics translation. From the next start.".into(),
        Item::GfxApi if !crate::startup::DX12_READY => "Vulkan only for now. DirectX 12 is being rebuilt on the game's own GPU layer and comes back here once it gives the same pictures and speed as Vulkan; until then a saved DirectX 12 choice runs Vulkan.".into(),
        Item::GfxApi => "DirectX 12 and Vulkan give the same pictures; VR and frame generation use Vulkan. Automatic lets the system choose. From the next start.".into(),
        Item::DebugTools => "F2 debug panel (level select, draw inspector, views, cheats), F3 pause, F4 step a frame, F10 views, F12 draw list. From the next start.".into(),
        Item::Effect(i) => effect_text(Effect::ALL[i]).1.into(),
        Item::GameFx(i) => crate::display::GAME_FX[i].help.into(),
        Item::SetupPreset => {
            let i = current_setup(ctx, (1920, 1080)).unwrap_or(usize::MAX);
            let what = SETUPS.get(i).map_or("Custom: your own mix. Pick a setup to set everything at once.", |x| x.1);
            format!("{what} One pick sets the graphics, loading and menu options and the extras together; every row can still be changed on its own afterwards (the setup then shows Custom). Window, resolution, controls, audio, difficulty and accessibility are left as they are.")
        }
        Item::GfxPreset => "Original: the PS2 picture, every enhancement off. Full Remake: every enhancement on: remastered textures, the PC renderer and HUD, ray tracing and fire lights, materials and detailed models, the 3D crowd, cloth, foliage, embers, the PC title screen and HD movies. Changing any row they set makes it Custom.".into(),
        Item::GfxQuality => "How much of the costly work the Full Remake does. Low: no ray tracing. Medium: ray-traced shadows, fog, fire lights. High: full ray tracing, longer draw distance, more bodies and blood. Very High: path tracing and the longest draw distance. Picking one turns the Full Remake on.".into(),
        Item::FxPreset => "Sets every effect at once. Clean: all off. Original: as the game drew them. Modern: sharp new versions where there are some. Remake: the Full Remake's look, none of the game's old full-screen filters (the remake's own tone mapping, glare, fog and motion blur replace them), only heat shimmer kept.".into(),
        Item::PadRow(id) => pad::row(id).help.into(),
        Item::ExRow(id) => crate::modern::row(id).help.into(),
        Item::CheatRow(id) => crate::cheats::Cheats::help(id),
        Item::StatRow(i) => stat_row(i).2,
        Item::Strength(i) => format!("How strong {} is: 100% is the game's own, 0% none, 200% double.", effect_text(Effect::ALL[i]).0.to_lowercase()),
        Item::SaveFolder => format!("Saves go to {}. From the next start.", ctx.display.saves.resolve().display()),
        Item::Browse => "Pick any folder for your saves, such as a cloud-synced one.".into(),
        Item::MoreSaves => "The PS2 game keeps ten saves. On: when a new game finds all ten used, the save played longest ago moves to the shelf folder and Load Game lists the shelf too (loading one swaps it back in). Off: the game asks which save to overwrite, as on the PS2.".into(),
        Item::CardMessages => "Hidden: loading a save, the start-up save check and saving go by with no \"Do not close the game or switch off your PC\" boxes. Shown: those boxes appear, as on the PS2. Errors and questions always show.".into(),
        Item::Backups => "Earlier copies of your saves kept in the save folder's backups.".into(),
        Item::OpenSaves => format!("Opens {} in Explorer.", ctx.display.saves.resolve().display()),
        Item::ExportAssets => {
            let (_, st) = crate::asset_export::status();
            if st.is_empty() {
                format!(
                    "Every texture as a PNG named by its texture-pack id, and every model as glTF, sorted into UI, levels, enemies and NPCs, weapons and armour, and player, straight from the game files (no playing through). Goes to {}; takes about a minute.",
                    crate::launcher::extract_dir().display()
                )
            } else {
                st
            }
        }
        Item::OpenExport => format!("Opens {} in Explorer.", crate::launcher::extract_dir().display()),
        Item::ImportAs => {
            if crate::char_import::targets_known() {
                "Who the next imported model replaces: Agrippa, Octavianus, or one of the enemies and NPCs with a human skeleton (by their game folder name, as in Exported files).".into()
            } else {
                "Who the next imported model replaces: Agrippa or Octavianus (the enemies and NPCs are being looked up in the game files).".into()
            }
        }
        Item::ImportModel | Item::PackPick | Item::PackMod => {
            let (_, st) = crate::char_import::status();
            if !st.is_empty() {
                st
            } else if item == Item::ImportModel {
                "Pick any rigged human model (.glb, .gltf or .vrm, e.g. from Mixamo, VRoid or Sketchfab). It takes the character's place with its own textures, follows the game's animations and fights exactly as before (hits come from the game's skeleton). It is saved as a new mod and shown at once; switch back under Display > Characters.".into()
            } else {
                format!("Zips the chosen mod folder with install notes into {}, ready to share. Nothing is uploaded. Mods made from the game's own files carry its artwork: your call where you share them.", crate::char_import::packed_dir().display())
            }
        }
        Item::ExtraLevels => "Adds Story, Nightmare, Insane, Shadow of Rome (Insane with twice the enemies) and Custom to the game's difficulty select, and shows Easy and Extreme from the start. The game's own levels play exactly as on the PS2.".into(),
        Item::CustomBase => "The game level Custom starts from: its enemy numbers, timings and records. Used from the next new game.".into(),
        Item::CustomAi => "How the enemies fight: the level their tactics are written for.".into(),
        Item::Taken => "Damage enemies, traps and falls do to you, on top of the base level's.".into(),
        Item::Dealt => "Damage you do to enemies, on top of the base level's.".into(),
        Item::Health => "How much punishment enemies can take. 200% takes twice the blows.".into(),
        Item::Crowd => "How fast the crowd's cheering (and salvos) builds up.".into(),
        Item::Weapons => "How long weapons and shields last before they break.".into(),
        Item::Healing => "Life restored by food.".into(),
        Item::Enemies => "How many enemies each fight sends at you. 200% doubles every ordinary enemy (bosses and story characters stay single). 100% is the game's own.".into(),
        Item::AudioDevice => {
            let o = crate::audio::options();
            let now = if o.playing.is_empty() { "nothing (no device found)".to_string() } else { o.playing.clone() };
            format!("Automatic uses your system's default output but never a controller's speaker or headset jack, so plugging in a pad does not move the sound. Playing on: {now}.")
        }
        Item::Volume(0) => "Everything the game plays.".into(),
        Item::Volume(1) => "The music.".into(),
        Item::Volume(2) => "Hits, footsteps, weapons, the crowd and other effects.".into(),
        Item::Volume(3) => "Spoken lines and the arena's streamed ambience.".into(),
        Item::Volume(_) => "Sound of the full-motion movies.".into(),
        Item::PadSpeaker => "Plays the arena crowd's cheers and boos from the DualSense's own speaker (or headphones plugged into it), Astro Bot style: on the controller only, or on both. Needs the DualSense on USB; over Bluetooth the crowd stays on your speakers. Only what you hear changes.".into(),
        Item::SpeakerVolume => "How loud the controller speaker plays.".into(),
        Item::MusicTiming => "Real time plays the game's music tracks on the sound card's own clock, straight from the game files: the same notes, loops and volume, but never stretched when frames run slow and not cut off while an area loads. Speech stays timed by the game, so lip-sync is unchanged. Game frames makes the music once per game frame, as the PS2 did.".into(),
        Item::Reverb => "Room echo in the places the PS2 game had it (stone halls, caves). Modern: a smooth stereo reverb, sound effects included, music kept dry. PS2: the console's own reverb, on what it was used for (music, voices, ambience). Off: dry, as this port sounded before.".into(),
        Item::SmoothSound => "Resamples sound effects and speech to 48 kHz with a smooth cubic curve instead of a straight-line blend: less grain and hiss on the game's low-rate sounds. Off: the plain blend.".into(),
        Item::Audio3d => "Places effects around you where the game puts them: HRTF is binaural, for headphones (sounds to your left, right, above, behind); Speakers is a plain left/right pan. Music, speech, movies and effects without a position stay exactly as they were. Off is the original stereo mix, bit for bit.".into(),
    }
}

/// Said when the save location changes: nothing is moved for the player.
const MOVE_NOTE: &str = "Used from the next start. Copy your saves to the new folder to keep playing them.";

/// An effect's row label and help line.
fn effect_text(e: Effect) -> (&'static str, &'static str) {
    match e {
        Effect::Afterimage => ("Afterimage trail", "The faint ghost that trails behind moving characters. Off gives a sharp picture in motion."),
        Effect::Bloom => ("Glow", "The soft glow streaked around bright lights and skies (the game's directional glow)."),
        Effect::LightHaze => ("Depth fog", "The coloured fog that fades distant parts of a place."),
        Effect::MotionBlur => ("Depth of field", "The blur on things far from (or very near) the camera."),
        Effect::EdgeSmoothing => ("Edge smoothing", "The PS2's edge anti-aliasing. Softens the whole picture and leaves faint lines at high resolution."),
        Effect::FilmGrain => ("Film grain", "The fine moving noise laid over the picture. Modern is a film-like grain of the same size on every screen; Original is the PS2's repeating tile."),
        Effect::ColourGrading => ("Colour grading", "The game's colour tint. Off shows the colours untouched."),
        Effect::Haze => ("Haze", "The sand haze, dust and fog over the arenas and other outdoor places."),
        Effect::LightRays => ("Light rays", "The sun's shafts of light over the sky."),
        Effect::LensFlare => ("Lens flare", "The coloured rings and hexagons when looking towards the sun."),
    }
}

/// The "Backups kept" choices.
const BACKUPS: [usize; 4] = [0, 5, 10, 20];

/// The text on a button row.
fn button_text(item: Item) -> &'static str {
    match item {
        Item::Browse => "BROWSE…",
        Item::OpenSaves | Item::OpenExport => "OPEN",
        Item::ExportAssets => "EXPORT",
        Item::ImportModel => "IMPORT…",
        Item::PackMod => "PACK",
        _ => "RESET",
    }
}

/// A folder path short enough for a value box: its last two parts.
fn short_path(p: &std::path::Path) -> String {
    let parts: Vec<String> = p.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    if parts.len() <= 3 {
        return p.display().to_string();
    }
    format!("…\\{}\\{}", parts[parts.len() - 2], parts[parts.len() - 1])
}

/// Asks for a folder with the system's folder picker.
#[cfg(windows)]
fn pick_folder(start: &std::path::Path, parent: Option<&winit::window::Window>) -> Option<std::path::PathBuf> {
    let mut d = rfd::FileDialog::new().set_title("Choose a folder for your Shadow of Rome saves");
    if let Some(w) = parent {
        d = d.set_parent(w);
    }
    if start.is_dir() {
        d = d.set_directory(start);
    }
    d.pick_folder()
}

/// Asks for a model file with the system's file picker.
#[cfg(windows)]
fn pick_model(start: &std::path::Path, parent: Option<&winit::window::Window>) -> Option<std::path::PathBuf> {
    let mut d = rfd::FileDialog::new().set_title("Choose a character model to import").add_filter("Character models", &["glb", "gltf", "vrm"]);
    if let Some(w) = parent {
        d = d.set_parent(w);
    }
    if start.is_dir() {
        d = d.set_directory(start);
    }
    d.pick_file()
}

/// No picker here (Linux, Steam Deck): the newest model in the import
/// folder is used.
#[cfg(not(windows))]
fn pick_model(_start: &std::path::Path, _parent: Option<&winit::window::Window>) -> Option<std::path::PathBuf> {
    None
}

#[cfg(not(windows))]
fn pick_folder(_start: &std::path::Path, _parent: Option<&winit::window::Window>) -> Option<std::path::PathBuf> {
    None
}

/// Shows a folder in the system's file manager.
/// A stats or achievement row: label, value, help.
fn stat_row(i: usize) -> (String, String, String) {
    let t = crate::achievements::shown();
    let stats = crate::achievements::stat_rows(&t);
    match stats.get(i) {
        Some((l, v)) => (l.to_string(), v.clone(), "Lifetime total on this PC (achievements.ini beside the game).".into()),
        None => match crate::achievements::ACHIEVEMENTS.get(i - stats.len()) {
            Some(a) => (a.name.into(), crate::achievements::progress(a, &t), a.what.into()),
            None => (String::new(), String::new(), String::new()),
        },
    }
}

pub(crate) fn open_folder(dir: &std::path::Path) -> std::io::Result<()> {
    let tool = if cfg!(windows) { "explorer" } else { "xdg-open" };
    std::process::Command::new(tool).arg(dir).spawn().map(|_| ())
}

/// Smooth value noise, about 0..1.
fn noise(x: f32, y: f32) -> f32 {
    let h = |i: i32, j: i32| {
        let mut n = (i as u32).wrapping_mul(0x27d4_eb2d) ^ (j as u32).wrapping_mul(0x1656_67b1);
        n = (n ^ (n >> 15)).wrapping_mul(0x85eb_ca6b);
        n ^= n >> 13;
        (n & 0xffff) as f32 / 65535.0
    };
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = h(i, j) + (h(i + 1, j) - h(i, j)) * sx;
    let b = h(i, j + 1) + (h(i + 1, j + 1) - h(i, j + 1)) * sx;
    a + (b - a) * sy
}

/// A page of mottled sepia parchment over the whole canvas, `pw` x `ph`
/// design units at scale `s`: torn, darkened edges and Greek-key bands
/// `band` wide down both sides.
pub(crate) fn torn_page(c: &mut Canvas, pw: f32, ph: f32, s: f32, band: f32) {
    let (w, h) = (c.w as f32, c.h as f32);
    c.rect_with(0.0, 0.0, w, h, |u, v| {
        let (x, y) = (u * pw, v * ph);
        // Distance in from the nearest edge, roughened for the tear.
        let tear = noise(x / 9.0, y / 9.0) * 12.0 + noise(x / 31.0 + 7.0, y / 31.0) * 14.0;
        let d = x.min(pw - x).min(y).min(ph - y) - tear;
        let a = (d / 2.0).clamp(0.0, 1.0);
        let m = 0.82 + 0.18 * (noise(x / 60.0, y / 60.0) * 0.6 + noise(x / 14.0, y / 14.0) * 0.4);
        // Burnt edges.
        let burn = (d / 70.0).clamp(0.0, 1.0);
        let k = m * (0.55 + 0.45 * burn);
        [0.47 * k, 0.39 * k, 0.31 * k, a]
    });
    for x in [24.0, pw - 24.0 - band] {
        meander_v(c, x * s, 40.0 * s, band * s, (ph - 80.0) * s, [INK[0], INK[1], INK[2], 0.55]);
    }
}

/// The page behind the PC options, drawn like the game's Options page:
/// mottled sepia parchment with torn, darkened edges, Greek-key bands down
/// both sides, "OPTIONS" engraved top left and a darker panel inside.
fn page_canvas(cw: u32, ch: u32, s: f32, f: &Fonts) -> Canvas {
    let mut c = Canvas::new(cw, ch);
    torn_page(&mut c, PW, PH, s, 42.0);
    let r = |v: f32| v * s;
    // Engraved title: a light edge under dark letters.
    c.text(f, Face::Cinzel, r(62.0), r(98.0) + 1.5 * s, r(92.0) + 1.5 * s, "OPTIONS", [0.86, 0.79, 0.68, 0.45]);
    c.text(f, Face::Cinzel, r(62.0), r(98.0), r(92.0), "OPTIONS", rgb(0x31241a, 1.0));
    // The inner panel.
    c.rect(r(90.0), r(118.0), r(PW - 180.0), r(PH - 160.0), rgb(0x3b2d21, 0.55));
    c.frame(r(90.0), r(118.0), r(PW - 180.0), r(PH - 160.0), r(1.0), [INK[0], INK[1], INK[2], 0.5]);
    c
}

/// A vertical Greek-key band, `w` wide and `h` tall.
fn meander_v(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, col: Rgba) {
    let t = (w / 9.0).max(1.0);
    c.rect(x, y, t, h, col);
    c.rect(x + w - t, y, t, h, col);
    let cell = w;
    let n = (h / cell).floor().max(1.0) as i32;
    let y = y + (h - n as f32 * cell) / 2.0;
    let u = (w - 2.0 * t) / 4.0;
    for k in 0..n {
        let (cx, cy) = (x + t, y + k as f32 * cell);
        // A square spiral in each cell.
        c.rect(cx, cy, w - 2.0 * t, t, col);
        c.rect(cx + w - 3.0 * t, cy, t, cell - u, col);
        c.rect(cx + u, cy + cell - u - t, w - 3.0 * t - u, t, col);
        c.rect(cx + u, cy + u + t, t, cell - 2.0 * u - t, col);
        c.rect(cx + u, cy + u + t, 2.0 * u, t, col);
    }
}

// ----------------------------------------------------------------------
// The automatic settings test (`crate::settings_test`): every row a player
// can change, stepped through the same `adjust` a key press uses, so each
// row's own side effects and saving run as in play.

/// A row the settings test walks: its key ("Tab/Label", unique), its tab
/// and the row.
#[derive(Debug, Clone)]
pub(crate) struct TestRow {
    pub key: String,
    pub tab: usize,
    pub item: Item,
}

/// Rows the settings test leaves alone: headers and read-only rows, rows
/// that change the window or open a folder, picker or network session,
/// key and button binding rows (they wait for a key), and the setup row
/// (the test applies each setup itself).
fn test_skips(item: Item) -> bool {
    use Item::*;
    matches!(
        item,
        Header(_)
            | SetupPreset
            | Mode
            | Resolution
            | Key(_)
            | ResetKeys
            | Pad(_)
            | ResetPad
            | OnlineHost
            | OnlineAddress
            | OnlineJoin
            | OnlineName
            | OnlinePort
            | OnlineLeave
            | SaveFolder
            | Browse
            | OpenSaves
            | ExportAssets
            | OpenExport
            | ImportAs
            | ImportModel
            | PackPick
            | PackMod
            | StatRow(_)
            | AudioDevice
            | Character
    ) || matches!(
        item,
        ExRow(crate::modern::Id::PhotoOpen | crate::modern::Id::OpenShots | crate::modern::Id::ChapterGo | crate::modern::Id::BenchRun | crate::modern::Id::VrRecenter)
    )
}

/// Every row the settings test walks, tab by tab (each row once: a row
/// shown on two tabs keeps its first).
pub(crate) fn test_rows() -> Vec<TestRow> {
    let mut out: Vec<TestRow> = Vec::new();
    for tab in 0..TABS.len() {
        for item in items(tab) {
            if test_skips(item) || out.iter().any(|r| r.item == item) {
                continue;
            }
            let base = format!("{}/{}", TABS[tab], label(item, None));
            let mut key = base.clone();
            let mut n = 2;
            while out.iter().any(|r| r.key == key) {
                key = format!("{base} #{n}");
                n += 1;
            }
            out.push(TestRow { key, tab, item });
        }
    }
    out
}

/// True for the game's own Options rows (read from the running game).
pub(crate) fn test_live_only(item: Item) -> bool {
    is_game_item(item)
}

/// The setup names, in order.
pub(crate) fn test_setups() -> Vec<&'static str> {
    SETUPS.iter().map(|s| s.0).collect()
}

/// What a row needs on first (None: it can be changed now).
pub(crate) fn test_needs(item: Item, ctx: &Ctx) -> Option<&'static str> {
    needs(item, ctx)
}

impl SettingsMenu {
    /// The row's value as the menu shows it.
    pub(crate) fn test_value(&self, item: Item, ctx: &Ctx) -> String {
        let v = value(item, ctx, &self.resolutions, self.desktop);
        if !v.is_empty() {
            return v;
        }
        // Sliders show a bar, not text.
        match slider(item, ctx.controls, ctx.display) {
            Some(x) => format!("{x:.2}"),
            None => v,
        }
    }

    /// One press to the right on the row (or left with `dir` -1).
    pub(crate) fn test_press(&mut self, item: Item, dir: i32, ctx: &mut Ctx) -> Effects {
        self.adjust(item, dir, ctx)
    }

    /// Steps the row until it shows `want`: right first, then left (for
    /// sliders that stop at their ends). False when it never does.
    pub(crate) fn test_set(&mut self, item: Item, want: &str, ctx: &mut Ctx) -> (bool, Effects) {
        // "Auto (Off)" and "Auto (Ray-traced)" are the same choice: the
        // part in brackets says what other rows make of it.
        let choice = |v: &str| v.split(" (").next().unwrap_or(v).to_string();
        let same = |v: &str| v == want || choice(v) == choice(want);
        let mut fx = Effects::default();
        if same(&self.test_value(item, ctx)) {
            return (true, fx);
        }
        if needs(item, ctx).is_some() {
            return (false, fx);
        }
        for dir in [1, -1] {
            let start = self.test_value(item, ctx);
            let mut last = start.clone();
            for _ in 0..400 {
                fx.merge(self.adjust(item, dir, ctx));
                let now = self.test_value(item, ctx);
                if same(&now) {
                    return (true, fx);
                }
                // Stopped at an end, or all the way round.
                if now == last || now == start {
                    break;
                }
                last = now;
            }
        }
        (false, fx)
    }

    /// Applies setup `i` as picking it on the Setup row does.
    pub(crate) fn test_setup(&mut self, i: usize, ctx: &mut Ctx) -> Effects {
        self.apply_setup(i, ctx)
    }

    /// The setup the settings match (None: Custom).
    pub(crate) fn test_current_setup(&self, ctx: &Ctx) -> Option<usize> {
        current_setup(ctx, self.desktop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> (Display, Controls) {
        let dir = std::env::temp_dir().join(format!("sor-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        (Display::load(&dir), Controls::load(&dir))
    }

    #[test]
    fn every_row_has_a_setup_value() {
        for tab in [0usize, 3, EXTRAS_TAB, ADVANCED_TAB] {
            for it in items(tab) {
                let set = SETUP_ROWS.iter().any(|r| r.0 == it);
                assert!(set || setup_keeps(it) || gfx_preset_sets(it), "{it:?} (tab {tab}): add it to SETUP_ROWS, setup_keeps or gfx_preset");
            }
        }
    }

    #[test]
    fn each_setup_reads_back() {
        let (mut d, mut c) = fixture("setups");
        let mut po = PadOptions::default();
        let mut m = SettingsMenu::new();
        m.show(vec![(1920, 1080)], (1920, 1080), false, 3);
        let mut ctx = Ctx { display: &mut d, controls: &mut c, pad: &mut po, device: None };
        for i in (0..SETUPS.len()).chain([2, 0]) {
            m.apply_setup(i, &mut ctx);
            for &(item, want) in SETUP_ROWS {
                if let (Some(w), None) = (want[i], needs(item, &ctx)) {
                    assert_eq!(value(item, &ctx, &[], (1920, 1080)), w, "{} {item:?}", SETUPS[i].0);
                }
            }
            assert_eq!(current_setup(&ctx, (1920, 1080)), Some(i), "{}", SETUPS[i].0);
        }
        // Stepping the row walks the setups; a tweak makes it Custom.
        let row = items(3).iter().position(|&x| x == Item::SetupPreset).unwrap();
        m.sel = row;
        m.key(KeyCode::ArrowRight, true, false, &mut ctx);
        assert_eq!(current_setup(&ctx, (1920, 1080)), Some(1));
        m.adjust(Item::Skip, 1, &mut ctx);
        assert_eq!(current_setup(&ctx, (1920, 1080)), None);
        assert_eq!(value(Item::SetupPreset, &ctx, &[], (1920, 1080)), "Custom");
        let dir = std::env::temp_dir().join(format!("sor-settings-setups-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn online_text_rows_keyboard_pad_and_close() {
        let (mut d, mut c) = fixture("online-text");
        let mut po = PadOptions::default();
        let mut m = SettingsMenu::new();
        m.show(vec![(1920, 1080)], (1920, 1080), false, 0);
        let tab = (0..TABS.len()).find(|&t| items(t).contains(&Item::OnlineName)).expect("online tab");
        m.tab = tab;
        m.sel = items(tab).iter().position(|&i| i == Item::OnlineName).unwrap();
        let mut ctx = Ctx { display: &mut d, controls: &mut c, pad: &mut po, device: None };
        ctx.controls.online_name = "Titus".into();
        // Space starts typing too (like Enter); held repeats change nothing.
        m.key(KeyCode::Space, true, false, &mut ctx);
        assert_eq!(editing(), 2);
        assert!(m.wants_text());
        m.key(KeyCode::Enter, true, true, &mut ctx);
        assert_eq!(editing(), 2, "a held Enter does not end typing");
        for _ in 0..5 {
            m.key(KeyCode::Backspace, true, false, &mut ctx);
        }
        // Typed text as the keyboard gave it: capitals, symbols, a space.
        m.type_text("Mr. X_9", &mut ctx);
        assert_eq!(ctx.controls.online_name, "Mr. X_9");
        m.key(KeyCode::Enter, true, false, &mut ctx);
        assert_eq!(editing(), 0);
        assert_eq!(ctx.controls.online_name, "Mr. X_9");
        // Controller: confirm starts nothing new while typing; back puts
        // the old text back.
        m.key(KeyCode::Enter, true, false, &mut ctx);
        m.type_text("!!", &mut ctx);
        let back = MenuPad { back: true, ..Default::default() };
        m.pad(Some(back), vec![], &mut ctx);
        assert_eq!(editing(), 0);
        assert!(m.open, "back while typing does not close the menu");
        assert_eq!(ctx.controls.online_name, "Mr. X_9");
        m.pad(None, vec![], &mut ctx);
        // Address: no spaces; closing the menu mid-typing keeps the text
        // and leaves no typing behind for next time.
        m.sel = items(tab).iter().position(|&i| i == Item::OnlineAddress).unwrap();
        let ok = MenuPad { confirm: true, ..Default::default() };
        m.pad(Some(ok), vec![], &mut ctx);
        assert_eq!(editing(), 1);
        m.type_text("1.2.3.4 :7777", &mut ctx);
        assert_eq!(ctx.controls.online_address, "1.2.3.4:7777");
        m.close_now();
        assert_eq!(editing(), 0);
        assert!(!m.wants_text());
        // Port emptied then closed: tidied to a usable port on next input.
        m.show(vec![(1920, 1080)], (1920, 1080), false, tab);
        m.tab = tab;
        m.sel = items(tab).iter().position(|&i| i == Item::OnlinePort).unwrap();
        m.key(KeyCode::Enter, true, false, &mut ctx);
        for _ in 0..6 {
            m.key(KeyCode::Backspace, true, false, &mut ctx);
        }
        m.close_now();
        m.key(KeyCode::ArrowDown, true, false, &mut ctx);
        assert!(ctx.controls.online_port >= 1024);
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("sor-settings-online-text-{}", std::process::id())));
    }

    #[test]
    fn search_finds_rows_with_typos() {
        let (mut d, mut c) = fixture("search");
        let mut po = PadOptions::default();
        let mut m = SettingsMenu::new();
        m.show(vec![(1920, 1080)], (1920, 1080), false, 3);
        let mut ctx = Ctx { display: &mut d, controls: &mut c, pad: &mut po, device: None };
        let typ = |m: &mut SettingsMenu, ctx: &mut Ctx, t: &str| {
            m.key(KeyCode::Slash, true, false, ctx);
            for ch in t.chars() {
                use KeyCode::*;
                let all = [KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ, Space];
                let code = all.into_iter().find(|&k| key_char(k) == Some(ch)).unwrap();
                m.key(code, true, false, ctx);
            }
        };
        typ(&mut m, &mut ctx, "path trac");
        assert_eq!(m.tab, SEARCH_TAB);
        assert_eq!(items(SEARCH_TAB)[m.sel], Item::PathTracing, "{:?}", items(SEARCH_TAB));
        // Arrows still change the row found; Esc goes back.
        m.key(KeyCode::Escape, true, false, &mut ctx);
        assert_eq!(m.tab, 3);
        typ(&mut m, &mut ctx, "vsyn");
        assert!(items(SEARCH_TAB).contains(&Item::VSync));
        m.key(KeyCode::Escape, true, false, &mut ctx);
        typ(&mut m, &mut ctx, "subtitels");
        assert!(items(SEARCH_TAB).contains(&Item::GameSubtitles), "typo");
        m.key(KeyCode::Escape, true, false, &mut ctx);
        typ(&mut m, &mut ctx, "zzqx");
        assert!(items(SEARCH_TAB).is_empty());
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join(format!("sor-settings-search-{}", std::process::id())));
    }

    #[test]
    fn groups_keep_every_row() {
        for tab in 0..TABS.len() {
            let raw = base_items(tab);
            let got = items(tab);
            let adv = items(ADVANCED_TAB);
            for x in raw.iter().filter(|x| !matches!(x, Item::Header(_))) {
                assert!(got.contains(x) || (advanced_group(*x).is_some() && adv.contains(x)), "tab {tab} lost {x:?}");
                assert!(!(got.contains(x) && advanced_group(*x).is_some()), "tab {tab} still shows advanced {x:?}");
            }
            // No empty group, no group twice.
            let gs = groups(&got);
            for (k, g) in gs.iter().enumerate() {
                assert!(got.get(g.0 + 1).is_some_and(|x| !matches!(x, Item::Header(_))), "tab {tab} empty {}", g.1);
                assert!(!gs[..k].iter().any(|h| h.1 == g.1), "tab {tab} twice {}", g.1);
            }
        }
    }

    #[test]
    fn rows_needing_another_are_locked() {
        let (mut d, mut c) = fixture("needs");
        let mut po = PadOptions::default();
        let mut m = SettingsMenu::new();
        m.show(vec![(1920, 1080)], (1920, 1080), false, 0);
        let mut ctx = Ctx { display: &mut d, controls: &mut c, pad: &mut po, device: None };
        ctx.display.path_tracing = false;
        ctx.display.radiance_cache = true;
        assert_eq!(needs(Item::RadianceCache, &ctx), Some("Path tracing"));
        assert_eq!(value(Item::RadianceCache, &ctx, &[], (1920, 1080)), "Off");
        m.adjust(Item::RadianceCache, 1, &mut ctx);
        assert!(ctx.display.radiance_cache, "kept while locked");
        ctx.display.path_tracing = true;
        assert_eq!(needs(Item::RadianceCache, &ctx), None);
        assert_eq!(value(Item::RadianceCache, &ctx, &[], (1920, 1080)), "On");
        m.adjust(Item::RadianceCache, 1, &mut ctx);
        assert!(!ctx.display.radiance_cache);
        // Scroll bar drag: bottom of the track shows the end of the list.
        m.set_tab(0);
        let (top, hgt) = (300.0, 500.0);
        m.bar = (top, hgt, 50.0);
        m.bar_drag = Some(0.0);
        m.bar_to(top + hgt);
        assert_eq!(m.scroll, items(0).len() - m.layout().1);
        m.bar_to(top - 100.0);
        assert_eq!(m.scroll, 0);
        let dir = std::env::temp_dir().join(format!("sor-settings-needs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn keyboard_navigation_changes_and_saves() {
        let (mut d, mut c) = fixture("keys");
        let mut po = PadOptions::default();
        let mut m = SettingsMenu::new();
        m.show(vec![(2560, 1440), (1920, 1080), (1920, 1080)], (2560, 1440), false, 0);
        let mut ctx = Ctx { display: &mut d, controls: &mut c, pad: &mut po, device: None };
        // The preset group comes first; ] jumps to the Screen group.
        assert_eq!(items(0)[m.sel], Item::SetupPreset);
        m.key(KeyCode::BracketRight, true, false, &mut ctx);
        assert_eq!(items(0)[m.sel], Item::Mode);
        // Display mode: Borderless -> Windowed.
        let fx = m.key(KeyCode::ArrowRight, true, false, &mut ctx);
        assert!(fx.window);
        assert_eq!(ctx.display.mode, Mode::Windowed);
        // Tab to Keyboard (past Audio), rebind Cross's first slot to G.
        m.key(KeyCode::KeyE, true, false, &mut ctx);
        assert_eq!(m.tab, 4);
        m.key(KeyCode::KeyE, true, false, &mut ctx);
        assert_eq!(m.tab, 1);
        while items(1)[m.sel] != Item::Key(9) {
            m.key(KeyCode::ArrowDown, true, false, &mut ctx);
        }
        m.key(KeyCode::Enter, true, false, &mut ctx);
        assert!(m.listening());
        m.key(KeyCode::KeyG, true, false, &mut ctx);
        assert!(!m.listening());
        assert_eq!(ctx.controls.bindings(9)[0], Input::Key(KeyCode::KeyG));
        // Esc closes.
        assert!(m.key(KeyCode::Escape, true, false, &mut ctx).closed);
        let dir = std::env::temp_dir().join(format!("sor-settings-keys-{}", std::process::id()));
        let text = std::fs::read_to_string(dir.join("controls.ini")).unwrap();
        assert!(text.contains("cross = G, Z"), "{text}");
        let text = std::fs::read_to_string(dir.join("display.ini")).unwrap();
        assert!(text.contains("mode = windowed"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn renderer_rows_step_and_save() {
        let (mut d, mut c) = fixture("renderer");
        let mut po = PadOptions::default();
        let mut ctx = Ctx { display: &mut d, controls: &mut c, pad: &mut po, device: None };
        let mut m = SettingsMenu::new();
        m.adjust(Item::GfxRenderer, 1, &mut ctx);
        m.adjust(Item::GfxApi, 1, &mut ctx);
        m.adjust(Item::DebugTools, 0, &mut ctx);
        save(Item::GfxRenderer, &mut ctx);
        let dir = std::env::temp_dir().join(format!("sor-settings-renderer-{}", std::process::id()));
        let back = Display::load(&dir);
        // Native is the default; one step is the PS2 path.
        assert_eq!(back.startup.renderer, crate::startup::Renderer::Ps2);
        // Greyed out (Vulkan only) until DirectX 12 is ready.
        let api = if crate::startup::DX12_READY { crate::startup::Api::Vulkan } else { crate::startup::Api::Auto };
        assert_eq!(back.startup.api, api);
        assert!(back.startup.debug_tools);
        assert_eq!(back.startup.render_stats, None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn guard_rows_reach_the_game_at_once() {
        let (mut d, mut c) = fixture("guards");
        let mut po = PadOptions::default();
        let mut ctx = Ctx { display: &mut d, controls: &mut c, pad: &mut po, device: None };
        let mut m = SettingsMenu::new();
        for _ in 0..2 {
            m.adjust(Item::GuardNotice, 1, &mut ctx);
            assert_eq!(sor_machine::guard_notice::global().on(), ctx.display.guard_notice);
            m.adjust(Item::GuardAlarm, 1, &mut ctx);
            assert_eq!(sor_machine::guard_alarm::global().on(), ctx.display.guard_alarm);
        }
    }

    #[test]
    fn pad_rows_step_and_save() {
        let (mut d, mut c) = fixture("padrows");
        let mut po = PadOptions::default();
        let mut ctx = Ctx { display: &mut d, controls: &mut c, pad: &mut po, device: None };
        let mut m = SettingsMenu::new();
        m.show(vec![], (1920, 1080), false, 2);
        m.sel = items(2).iter().position(|&i| i == Item::PadRow(PadId::LInner)).unwrap();
        let before = ctx.pad.get(PadId::LInner, ctx.controls);
        let fx = m.adjust(Item::PadRow(PadId::LInner), 1, &mut ctx);
        assert!(fx.pads);
        assert!((ctx.pad.get(PadId::LInner, ctx.controls) - before - 0.01).abs() < 1e-4);
        let g = ctx.pad.get(PadId::Pressure, ctx.controls);
        m.adjust(Item::PadRow(PadId::Pressure), 0, &mut ctx);
        assert_eq!(ctx.pad.get(PadId::Pressure, ctx.controls), 1.0 - g);
    }

    #[test]
    fn controller_rebinds_and_paints() {
        let (mut d, mut c) = fixture("pad");
        let mut po = PadOptions::default();
        let mut m = SettingsMenu::new();
        m.show(vec![], (1920, 1080), true, 0);
        let mut ctx = Ctx { display: &mut d, controls: &mut c, pad: &mut po, device: Some(PadKind::PlayStation) };
        let press = |m: &mut SettingsMenu, ctx: &mut Ctx, f: fn(&mut MenuPad)| {
            let mut p = MenuPad::default();
            f(&mut p);
            m.pad(Some(p), vec![], ctx);
            m.pad(Some(MenuPad::default()), vec![], ctx);
        };
        // Display -> Audio -> Keyboard -> Controller.
        press(&mut m, &mut ctx, |p| p.next_tab = true);
        press(&mut m, &mut ctx, |p| p.next_tab = true);
        press(&mut m, &mut ctx, |p| p.next_tab = true);
        assert_eq!(m.tab, 2);
        while !matches!(items(2)[m.sel], Item::Pad(0)) {
            press(&mut m, &mut ctx, |p| p.down = true);
        }
        press(&mut m, &mut ctx, |p| p.confirm = true);
        assert!(m.listening());
        let fx = m.pad(None, vec![Button::East], &mut ctx);
        assert!(fx.pads);
        assert_eq!(ctx.controls.pad_map.0[0], Button::East);
        assert_eq!(ctx.controls.pad_map.0[1], Button::South);
        let (canvas, _, _) = m.paint(1920, 1080, &ctx);
        assert_eq!((canvas.w, canvas.h), (1700, 960));
    }

    /// Writes pictures of each tab to `SOR_MENU_SHOTS` (a folder), over
    /// `SOR_MENU_BACKDROP` (an RGBA8 file with its size in the name, e.g.
    /// `title_1920x1080.rgba`) when given. Run with `--ignored`.
    #[test]
    #[ignore]
    fn shots() {
        let Ok(out) = std::env::var("SOR_MENU_SHOTS") else { return };
        let (mut d, mut c) = fixture("shots");
        let mut po = PadOptions::default();
        let (w, h) = crate::ui::shot_size();
        let back = std::env::var("SOR_MENU_BACKDROP").ok().and_then(|p| std::fs::read(p).ok());
        let mut m = SettingsMenu::new();
        m.show(vec![(3840, 2160), (2560, 1440), (1920, 1080)], (3840, 2160), true, 0);
        use crate::pad::art::Model;
        for (tab, device, want, name, model, ch) in [
            (0usize, None, Item::Mode, "display", Model::None, 0),
            (1, None, Item::Key(9), "keyboard", Model::None, 0),
            (0, None, Item::Strength(1), "display-effects", Model::None, 0),
            (2, Some(PadKind::PlayStation), Item::PadRow(PadId::LInner), "controller-sticks", Model::DualSense, 0),
            (2, Some(PadKind::PlayStation), Item::PadRow(PadId::GyroSens), "controller-gyro", Model::DualSense, 0),
            (1, None, Item::LockMode, "keyboard-lockon", Model::None, 0),
            (2, Some(PadKind::Xbox), Item::Pad(0), "controller", Model::Xbox, 0),
            (2, Some(PadKind::PlayStation), Item::Pad(4), "controller-ps", Model::DualSense, 0),
            (2, Some(PadKind::PlayStation), Item::Pad(2), "controller-ds4", Model::DualShock4, 0),
            (2, Some(PadKind::PlayStation), Item::Pad(6), "controller-edge", Model::DualSenseEdge, 0),
            (2, Some(PadKind::Nintendo), Item::Pad(8), "controller-switch", Model::SwitchPro, 0),
            (2, None, Item::Pad(0), "controller-none", Model::None, 0),
            (3, None, Item::Language, "general", Model::None, 0),
            (3, None, Item::Health, "general-difficulty", Model::None, 0),
            (AUDIO_TAB, None, Item::Volume(1), "audio", Model::None, 0),
            (AUDIO_TAB, None, Item::PadSpeaker, "audio-speaker", Model::None, 0),
            (3, None, Item::GameSubtitles, "game", Model::None, 0),
            (2, Some(PadKind::PlayStation), Item::CamUd, "controller-camera", Model::DualSense, 0),
            (2, Some(PadKind::PlayStation), Item::Pad(0), "controller-chariot", Model::DualSense, 2),
            (1, None, Item::Key(12), "keyboard-octavianus", Model::None, 1),
            (0, None, Item::RadianceCache, "display-path-tracing", Model::None, 0),
            (0, None, Item::GameFx(0), "display-game-fx", Model::None, 0),
            (CHEATS_TAB, None, Item::CheatRow(crate::cheats::Id::DemiGod), "cheats", Model::None, 0),
            (ADVANCED_TAB, None, Item::FastDecompress, "advanced", Model::None, 0),
            (SEARCH_TAB, None, Item::DrawDistance, "search", Model::None, 0),
            (CHEATS_TAB, None, Item::CheatRow(crate::cheats::Id::Speed), "cheats-fun", Model::None, 0),
        ] {
            po.model = model;
            c.set_character(ch);
            crate::game_options::test_known();
            let mut ctx = Ctx { display: &mut d, controls: &mut c, pad: &mut po, device };
            if tab == SEARCH_TAB {
                m.search = "shadow".into();
                m.searching = true;
                m.run_search(&ctx);
            } else {
                m.set_tab(tab);
            }
            m.sel = items(tab).iter().position(|&i| i == want).unwrap();
            m.keep_visible();
            m.mouse = None;
            let (canvas, x0, y0) = m.paint(w, h, &ctx);
            let mut img = back.clone().unwrap_or_else(|| vec![40; (w * h * 4) as usize]);
            // Dim, then the panel.
            for p in img.chunks_mut(4) {
                for v in &mut p[..3] {
                    *v = (*v as f32 * 0.45) as u8;
                }
                p[3] = 255;
            }
            let px = canvas.straight();
            for y in 0..canvas.h {
                for x in 0..canvas.w {
                    let s = ((y * canvas.w + x) * 4) as usize;
                    let a = px[s + 3] as f32 / 255.0;
                    let o = (((y + y0) * w + x + x0) * 4) as usize;
                    for i in 0..3 {
                        img[o + i] = (px[s + i] as f32 * a + img[o + i] as f32 * (1.0 - a)) as u8;
                    }
                }
            }
            let file = std::fs::File::create(format!("{out}/settings-{name}.png")).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&img).unwrap();
            let _ = &mut ctx;
        }
        // The tab row over the game's Options screen.
        m.open = false;
        if std::env::var_os("SOR_MENU_PAUSE").is_some() {
            m.game_tab = PAUSE_TAB;
        }
        let ctx = Ctx { display: &mut d, controls: &mut c, pad: &mut po, device: None };
        let (canvas, x0, y0) = m.paint_strip(true, [0.0, 0.0, w as f32, h as f32], &ctx).unwrap();
        let mut img = back.clone().unwrap_or_else(|| vec![40; (w * h * 4) as usize]);
        let px = canvas.straight();
        for y in 0..canvas.h {
            for x in 0..canvas.w {
                let s = ((y * canvas.w + x) * 4) as usize;
                let a = px[s + 3] as f32 / 255.0;
                let o = (((y + y0) * w + x + x0) * 4) as usize;
                for i in 0..3 {
                    img[o + i] = (px[s + i] as f32 * a + img[o + i] as f32 * (1.0 - a)) as u8;
                }
            }
        }
        let file = std::fs::File::create(format!("{out}/settings-strip.png")).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&img).unwrap();
    }

    /// Writes the settings reference (README.md, between the settings
    /// markers) from the menu
    /// itself: every tab, group and row with its choices, default and help.
    /// `cargo test -p reforged --release settings_reference -- --ignored`
    #[test]
    #[ignore]
    fn settings_reference() {
        let (mut d, mut c) = fixture("reference");
        let mut po = PadOptions::default();
        let mut m = SettingsMenu::new();
        m.show(vec![(1920, 1080)], (1920, 1080), false, 3);
        let mut out = String::new();
        out.push_str("\nEvery row of the in-game settings menu (**F1**), tab by tab, with the\ngame's own description. \"Default\" is what a fresh install starts with.\nEvery row can be found with the search box at the top of the menu.\n\n<!-- Generated from the menu's code: cargo test -p reforged settings_reference -- --ignored -->\n");
        let mut toc = String::from("\n");
        let mut body = String::new();
        for &tab in ORDER.iter() {
            let name = TABS[tab];
            toc.push_str(&format!("- [{name}](#{}-tab)\n", name.to_lowercase()));
            body.push_str(&format!("\n### {name} tab\n"));
            for it in items(tab) {
                if let Item::Header(h) = it {
                    body.push_str(&format!("\n**{h}**\n\n"));
                    continue;
                }
                let (mut d2, mut c2) = fixture("reference-row");
                let mut po2 = PadOptions::default();
                let mut ctx = Ctx { display: &mut d2, controls: &mut c2, pad: &mut po2, device: None };
                let label = label(it, None);
                // Paths of this test run and the choices this build lacks
                // (DLSS, FSR, XeSS libraries) are said as a player sees them.
                let tidy = |v: String| -> String {
                    let mut v = v;
                    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.display().to_string())) {
                        v = v.replace(&format!("{dir}/"), "the game folder's ").replace(&dir, "the game folder");
                    }
                    for cut in [" (not in this build: FSR)", " (not in this build)", " (library missing: FSR 1)"] {
                        v = v.replace(cut, "");
                    }
                    v
                };
                let first = tidy(value(it, &ctx, &[], (1920, 1080)));
                let first = if first.starts_with('(') { String::new() } else { first };
                let help = tidy(help(it, &ctx));
                let mut choices = vec![first.clone()];
                let mut m2 = SettingsMenu::new();
                m2.show(vec![(1920, 1080)], (1920, 1080), false, tab);
                for _ in 0..40 {
                    let _ = m2.adjust(it, 1, &mut ctx);
                    let v = tidy(value(it, &ctx, &[], (1920, 1080)));
                    if v == first || choices.contains(&v) {
                        break;
                    }
                    choices.push(v);
                }
                let ch = if choices.len() > 12 {
                    format!("{} ... {}", choices[..3].join(", "), choices.last().unwrap())
                } else {
                    choices.join(" / ")
                };
                body.push_str(&format!("- **{label}**"));
                if !first.is_empty() {
                    body.push_str(&format!(" (default: {first}"));
                    if choices.len() > 1 {
                        body.push_str(&format!("; choices: {ch}"));
                    }
                    body.push(')');
                }
                if !help.is_empty() {
                    body.push_str(&format!(": {}", help.replace('\n', " ")));
                }
                body.push('\n');
            }
        }
        let _ = (&mut m, &mut d, &mut c, &mut po);
        out.push_str(&toc);
        out.push_str(&body);
        // Goes into README.md between the settings markers.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../README.md");
        let readme = std::fs::read_to_string(&path).unwrap();
        let (a, b) = ("<!-- settings:begin -->", "<!-- settings:end -->");
        let (Some(i), Some(j)) = (readme.find(a), readme.find(b)) else { panic!("README.md lacks the settings markers") };
        let new = format!("{}{a}\n{out}\n{}", &readme[..i], &readme[j..]);
        std::fs::write(path, new).unwrap();
    }
}
