//! Graphics presets (F1 > Display > Graphics preset). Two rows:
//!
//! - **Style**: Original (the PS2 picture: every enhancement off) or Full
//!   Remake (every enhancement on: remastered textures, the PC renderer and
//!   HUD, ray tracing, materials, detailed models, crowd, cloth, foliage,
//!   the PC title screen, HD movies...). The game's own PS2 full-screen
//!   filters stay off in the remake (effects preset Remake): its tone
//!   mapping, glare, fog and motion blur replace them.
//! - **Quality** (Full Remake only): Low, Medium, High, Very High: how much
//!   of the costly work (ray tracing, path tracing, fog, draw distance,
//!   parallax) the remake does.
//!
//! Changing any row the presets set makes them Custom. The preset is not
//! stored: it is worked out from the settings each time. Window,
//! resolution, aspect, frame cap, vsync, HDR, game rules and the
//! accessibility extras stay as they are. Original leaves the switches
//! that do not change the picture (PC renderer, HUD renderer, texture
//! store) and the 16:9 screens as they are.

use crate::display::{Display, FxPreset};
use sor_render::{AntiAliasing, UpscaleQuality};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Original,
    Remake,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    Low,
    Medium,
    High,
    VeryHigh,
}

impl Quality {
    pub const ALL: [Quality; 4] = [Quality::Low, Quality::Medium, Quality::High, Quality::VeryHigh];

    pub fn name(self) -> &'static str {
        match self {
            Quality::Low => "Low",
            Quality::Medium => "Medium",
            Quality::High => "High",
            Quality::VeryHigh => "Very High",
        }
    }
}

/// A whole preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Original,
    Remake(Quality),
}

impl Level {
    pub const ALL: [Level; 5] = [
        Level::Original,
        Level::Remake(Quality::Low),
        Level::Remake(Quality::Medium),
        Level::Remake(Quality::High),
        Level::Remake(Quality::VeryHigh),
    ];
}

/// The picture settings a preset owns, as one comparable value.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Sig {
    rt: u8,
    rt_full: bool,
    pt: bool,
    rr: bool,
    /// Reflections, ambient occlusion (`Display::reflections`,
    /// `ambient_occlusion`: 0 auto, 1 off, 2 screen-space, 3 ray-traced).
    refl_ao: (u8, u8),
    dyn_lights: u8,
    flicker: bool,
    embers: bool,
    aa: AntiAliasing,
    up: UpscaleQuality,
    parallax: u8,
    tone: u8,
    auto_ev: bool,
    fog: u8,
    mblur: u8,
    lens: (u8, u8, u8),
    /// Modern depth of field, focus blur, mist: off in every level until
    /// their GPU cost is measured in the real game.
    deep: (u8, bool, bool),
    bodies: u32,
    cloth: bool,
    crowd: bool,
    street_crowd: bool,
    foliage: bool,
    dist: u32,
    people: bool,
    shadow_merge: bool,
    textures: u8,
    sky: u8,
    blood: u32,
    blood_look: bool,
    smoke_look: bool,
    materials: bool,
    hd_models: bool,
    eyes: bool,
    sweat: u8,
    world: (bool, bool, u8, u8, bool),
    inbetween: bool,
    fx: FxPreset,
}

/// Switches only Full Remake sets (on); Original leaves them alone, as they
/// do not change the original picture or keep the screens 16:9.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RemakeOnly {
    pc_frame: bool,
    hud_native: bool,
    tex_store: bool,
    tex_table: bool,
    title_modern: bool,
    pause_modern: bool,
    crisp_text: bool,
    button_icons: bool,
    item_pictures: bool,
    message_words: bool,
    wide_pictures: bool,
    hd_movies: bool,
}

const REMAKE_ONLY: RemakeOnly = RemakeOnly {
    pc_frame: true,
    hud_native: true,
    tex_store: true,
    tex_table: true,
    title_modern: true,
    pause_modern: true,
    crisp_text: true,
    button_icons: true,
    item_pictures: true,
    message_words: true,
    wide_pictures: true,
    hd_movies: true,
};

fn sig(d: &Display) -> Sig {
    Sig {
        rt: d.ray_tracing,
        rt_full: d.rt_full,
        pt: d.path_tracing,
        rr: d.ray_reconstruction,
        refl_ao: (d.reflections, d.ambient_occlusion),
        dyn_lights: d.dyn_lights,
        flicker: d.fire_flicker,
        embers: d.fire_embers,
        aa: d.anti_aliasing,
        up: d.upscaling,
        parallax: d.parallax,
        tone: d.tone_mapping,
        auto_ev: d.auto_exposure,
        fog: d.fog,
        mblur: d.motion_blur,
        lens: (d.lens_glare, d.chromatic, d.vignette),
        deep: (d.depth_of_field, d.focus_blur, d.mist),
        bodies: d.bodies,
        cloth: d.cloth,
        crowd: d.crowd,
        street_crowd: d.street_crowd,
        foliage: d.foliage,
        dist: d.draw_distance,
        people: d.people_detail,
        shadow_merge: d.shadow_merge,
        textures: d.textures,
        sky: d.sky,
        blood: d.blood_pools,
        blood_look: d.blood_decals,
        smoke_look: d.smoke_realistic,
        materials: d.materials,
        hd_models: d.hd_models,
        eyes: d.eye_gloss,
        sweat: d.sweat,
        world: (d.world.footprints, d.world.dust, d.world.wet, d.world.volume, d.world.cloud_shadows),
        inbetween: d.inbetween,
        fx: d.preset(),
    }
}

fn remake_only(d: &Display) -> RemakeOnly {
    RemakeOnly {
        pc_frame: d.pc_frame,
        hud_native: d.hud_native,
        tex_store: d.tex_store,
        tex_table: d.tex_table,
        title_modern: d.title_modern,
        pause_modern: d.pause_modern,
        crisp_text: d.crisp_text,
        button_icons: d.button_icons,
        item_pictures: d.item_pictures,
        message_words: d.message_words,
        wide_pictures: d.wide_pictures,
        hd_movies: d.hd_movies,
    }
}

fn values(l: Level) -> Sig {
    let orig = Sig {
        rt: 0,
        rt_full: false,
        pt: false,
        rr: true,
        // Auto with Ray tracing off: none.
        refl_ao: (0, 0),
        dyn_lights: 0,
        flicker: false,
        embers: false,
        aa: AntiAliasing::Off,
        up: UpscaleQuality::Native,
        parallax: 0,
        tone: 0,
        auto_ev: false,
        fog: 0,
        mblur: 0,
        lens: (0, 0, 0),
        deep: (0, false, false),
        bodies: 0,
        cloth: false,
        crowd: false,
        street_crowd: false,
        foliage: false,
        dist: 100,
        people: false,
        // Shade darkened twice was a PS2 fault: never brought back.
        shadow_merge: true,
        textures: 0,
        sky: 0,
        blood: sor_machine::blood_limit::ORIGINAL,
        blood_look: false,
        smoke_look: false,
        materials: false,
        hd_models: false,
        eyes: false,
        sweat: 0,
        world: (false, false, 0, 0, false),
        inbetween: false,
        fx: FxPreset::Original,
    };
    // Everything the remake always has, whatever the quality.
    let remake = Sig {
        flicker: true,
        embers: true,
        aa: AntiAliasing::Taa,
        tone: 1,
        auto_ev: true,
        lens: (1, 0, 1),
        bodies: 8,
        cloth: true,
        crowd: true,
        street_crowd: true,
        foliage: true,
        shadow_merge: true,
        textures: 2,
        sky: sor_render::SKY_MODERN,
        blood: 256,
        blood_look: true,
        smoke_look: true,
        materials: true,
        hd_models: true,
        eyes: true,
        sweat: 1,
        world: (true, true, 0, 0, true),
        inbetween: true,
        fx: FxPreset::Remake,
        parallax: 1,
        dist: 150,
        people: true,
        ..orig
    };
    // Reflections / ambient occlusion per tier (own lines): Low
    // screen-space both (no ray tracing), Medium screen-space reflections
    // and traced occlusion, High and up both traced.
    let remake = Sig { refl_ao: (2, 2), ..remake };
    let medium = Sig { rt: 1, dyn_lights: 1, parallax: 2, fog: 1, dist: 200, world: (true, true, 0, 1, true), ..remake };
    let medium = Sig { refl_ao: (2, 3), ..medium };
    let high = Sig { rt: 3, rt_full: true, parallax: 3, dist: 300, bodies: 16, blood: 512, world: (true, true, 0, 2, true), ..medium };
    // Under path tracing fires and fixtures become path-traced lights
    // through the same dynamic-lights setting.
    let high = Sig { refl_ao: (3, 3), ..high };
    let very_high = Sig { rt: 4, pt: true, fog: 2, dist: 400, ..high };
    match l {
        Level::Original => orig,
        Level::Remake(Quality::Low) => remake,
        Level::Remake(Quality::Medium) => medium,
        Level::Remake(Quality::High) => high,
        Level::Remake(Quality::VeryHigh) => very_high,
    }
}

/// The preset the settings match (None: Custom).
pub fn current(d: &Display) -> Option<Level> {
    let s = sig(d);
    Level::ALL.into_iter().find(|&l| {
        values(l) == s && (l == Level::Original || remake_only(d) == REMAKE_ONLY)
    })
}

/// The style the settings match (None: Custom).
pub fn style(d: &Display) -> Option<Style> {
    current(d).map(|l| match l {
        Level::Original => Style::Original,
        Level::Remake(_) => Style::Remake,
    })
}

/// Sets every setting the preset owns.
pub fn apply(d: &mut Display, l: Level) {
    let s = values(l);
    d.ray_tracing = s.rt;
    d.rt_full = s.rt_full;
    d.path_tracing = s.pt;
    d.ray_reconstruction = s.rr;
    (d.reflections, d.ambient_occlusion) = s.refl_ao;
    d.dyn_lights = s.dyn_lights;
    d.fire_flicker = s.flicker;
    d.fire_embers = s.embers;
    d.anti_aliasing = s.aa;
    d.upscaling = s.up;
    d.parallax = s.parallax;
    d.tone_mapping = s.tone;
    d.auto_exposure = s.auto_ev;
    d.fog = s.fog;
    d.motion_blur = s.mblur;
    (d.lens_glare, d.chromatic, d.vignette) = s.lens;
    (d.depth_of_field, d.focus_blur, d.mist) = s.deep;
    d.bodies = s.bodies;
    d.cloth = s.cloth;
    d.crowd = s.crowd;
    d.street_crowd = s.street_crowd;
    d.foliage = s.foliage;
    d.draw_distance = s.dist;
    d.people_detail = s.people;
    d.shadow_merge = s.shadow_merge;
    d.textures = s.textures;
    d.sky = s.sky;
    d.blood_pools = s.blood;
    d.blood_decals = s.blood_look;
    d.smoke_realistic = s.smoke_look;
    d.materials = s.materials;
    d.hd_models = s.hd_models;
    d.eye_gloss = s.eyes;
    d.sweat = s.sweat;
    (d.world.footprints, d.world.dust, d.world.wet, d.world.volume, d.world.cloud_shadows) = s.world;
    d.inbetween = s.inbetween;
    (d.effects, d.game_fx) = s.fx.values();
    if matches!(l, Level::Remake(_)) {
        let r = REMAKE_ONLY;
        d.pc_frame = r.pc_frame;
        d.hud_native = r.hud_native;
        d.tex_store = r.tex_store;
        d.tex_table = r.tex_table;
        d.title_modern = r.title_modern;
        d.pause_modern = r.pause_modern;
        d.crisp_text = r.crisp_text;
        d.button_icons = r.button_icons;
        d.item_pictures = r.item_pictures;
        d.message_words = r.message_words;
        d.wide_pictures = r.wide_pictures;
        d.hd_movies = r.hd_movies;
    }
    sor_machine::native::bodies::set_cap(d.bodies);
    sor_machine::native::cloth::set_enabled(d.cloth);
    sor_machine::native::crowd::set_enabled(d.crowd);
    sor_machine::native::street::set_enabled(d.street_crowd);
    sor_machine::native::lights::set_enabled(d.fire_lights_read());
    sor_gs::store::set_enabled(d.tex_store);
    sor_native::textab::set_enabled(d.tex_store && d.tex_table);
    sor_render::set_foliage(d.foliage);
    d.apply_world();
}

/// What the Style row shows.
pub fn style_label(d: &Display) -> &'static str {
    match style(d) {
        Some(Style::Original) => "Original",
        Some(Style::Remake) => "Full Remake",
        None => "Custom",
    }
}

/// What the Quality row shows.
pub fn quality_label(d: &Display) -> &'static str {
    match current(d) {
        Some(Level::Remake(q)) => q.name(),
        Some(Level::Original) => "-",
        None => "Custom",
    }
}

/// The whole preset in words (benchmark lines, notes).
pub fn label(d: &Display) -> String {
    match current(d) {
        Some(Level::Original) => "Original".into(),
        Some(Level::Remake(q)) => format!("Full Remake, {}", q.name()),
        None => "Custom".into(),
    }
}

/// Steps the Style row: Original <-> Full Remake (High the first time).
pub fn step_style(d: &mut Display, _dir: i32) {
    let to = match current(d) {
        Some(Level::Original) => Level::Remake(Quality::High),
        Some(Level::Remake(_)) => Level::Original,
        None => Level::Remake(Quality::High),
    };
    apply(d, to);
}

/// Steps the Quality row (from Original or Custom: Full Remake at High).
pub fn step_quality(d: &mut Display, dir: i32) {
    let all = Quality::ALL;
    let q = match current(d) {
        Some(Level::Remake(q)) => {
            let i = all.iter().position(|&x| x == q).unwrap_or(0) as i32 + if dir == 0 { 1 } else { dir };
            all[i.rem_euclid(all.len() as i32) as usize]
        }
        _ => Quality::High,
    };
    apply(d, Level::Remake(q));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_preset_reads_back() {
        let dir = std::env::temp_dir().join(format!("sor-gfx-preset-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let mut d = Display::load(&dir);
        for l in Level::ALL {
            apply(&mut d, l);
            assert_eq!(sig(&d), values(l), "{l:?}");
            assert_eq!(current(&d), Some(l), "{l:?}");
        }
        d.parallax = 1;
        d.ray_tracing = 2;
        assert_eq!(current(&d), None);
    }

    #[test]
    fn original_keeps_screen_switches_and_remake_needs_them() {
        let dir = std::env::temp_dir().join(format!("sor-gfx-preset-b-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let mut d = Display::load(&dir);
        apply(&mut d, Level::Remake(Quality::Low));
        apply(&mut d, Level::Original);
        assert!(d.wide_pictures && d.pc_frame, "Original leaves 16:9 pictures and the PC renderer on");
        assert_eq!(current(&d), Some(Level::Original));
        apply(&mut d, Level::Remake(Quality::Medium));
        d.title_modern = false;
        assert_eq!(current(&d), None);
        step_quality(&mut d, 1);
        assert_eq!(current(&d), Some(Level::Remake(Quality::High)));
        step_style(&mut d, 1);
        assert_eq!(current(&d), Some(Level::Original));
    }
}
