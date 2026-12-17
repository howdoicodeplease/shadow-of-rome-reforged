//! Graphics presets (F1 > Display > Graphics preset): one row that sets
//! every picture setting at once, from Original (the PS2 picture) to
//! Ultra. Changing any of the rows it sets makes it Custom. The preset is
//! not stored: it is worked out from the settings each time.
//!
//! Only picture settings are touched: window, resolution, aspect, frame
//! cap, HDR, the HUD and game rules stay as they are.

use crate::display::{Display, FxPreset};
use sor_render::{AntiAliasing, UpscaleQuality};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Original,
    Low,
    Medium,
    High,
    Ultra,
}

impl Level {
    pub const ALL: [Level; 5] = [Level::Original, Level::Low, Level::Medium, Level::High, Level::Ultra];

    pub fn name(self) -> &'static str {
        match self {
            Level::Original => "Original",
            Level::Low => "Low",
            Level::Medium => "Medium",
            Level::High => "High",
            Level::Ultra => "Ultra",
        }
    }
}

/// The settings a preset owns, as one comparable value.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Sig {
    rt: u8,
    rt_full: bool,
    pt: bool,
    aa: AntiAliasing,
    up: UpscaleQuality,
    parallax: u8,
    tone: u8,
    auto_ev: bool,
    fog: u8,
    mblur: u8,
    lens: (u8, u8, u8),
    bodies: u32,
    cloth: bool,
    dist: u32,
    shadows: u8,
    textures: u8,
    sky: u8,
    blood: u32,
    materials: bool,
    hd_models: bool,
    eyes: bool,
    sweat: u8,
    world: (bool, bool, u8, u8, bool),
    inbetween: bool,
    fx: FxPreset,
}

fn sig(d: &Display) -> Sig {
    Sig {
        rt: d.ray_tracing,
        rt_full: d.rt_full,
        pt: d.path_tracing,
        aa: d.anti_aliasing,
        up: d.upscaling,
        parallax: d.parallax,
        tone: d.tone_mapping,
        auto_ev: d.auto_exposure,
        fog: d.fog,
        mblur: d.motion_blur,
        lens: (d.lens_glare, d.chromatic, d.vignette),
        bodies: d.bodies,
        cloth: d.cloth,
        dist: d.draw_distance,
        shadows: d.shadows,
        textures: d.textures,
        sky: d.sky,
        blood: d.blood_pools,
        materials: d.materials,
        hd_models: d.hd_models,
        eyes: d.eye_gloss,
        sweat: d.sweat,
        world: (d.world.footprints, d.world.dust, d.world.wet, d.world.volume, d.world.cloud_shadows),
        inbetween: d.inbetween,
        fx: d.preset(),
    }
}

fn values(l: Level) -> Sig {
    let orig = Sig {
        rt: 0,
        rt_full: false,
        pt: false,
        aa: AntiAliasing::Off,
        up: UpscaleQuality::Native,
        parallax: 0,
        tone: 0,
        auto_ev: false,
        fog: 0,
        mblur: 0,
        lens: (0, 0, 0),
        bodies: 0,
        cloth: false,
        dist: 100,
        shadows: 0,
        textures: 0,
        sky: 0,
        blood: sor_machine::blood_limit::ORIGINAL,
        materials: false,
        hd_models: false,
        eyes: false,
        sweat: 0,
        world: (false, false, 0, 0, false),
        inbetween: false,
        fx: FxPreset::Original,
    };
    let low = Sig { aa: AntiAliasing::Taa, up: UpscaleQuality::Native, textures: 1, dist: 150, shadows: 1, inbetween: true, ..orig };
    let medium = Sig {
        parallax: 1,
        tone: 1,
        auto_ev: true,
        bodies: 8,
        cloth: true,
        dist: 200,
        textures: 2,
        blood: 256,
        materials: true,
        world: (true, true, 0, 0, false),
        ..low
    };
    let high = Sig {
        rt: 1,
        parallax: 2,
        fog: 1,
        sky: 1,
        shadows: 2,
        hd_models: true,
        eyes: true,
        dist: 300,
        lens: (1, 0, 1),
        world: (true, true, 0, 1, true),
        fx: FxPreset::Modern,
        ..medium
    };
    let ultra = Sig { rt: 3, rt_full: true, parallax: 3, dist: 400, blood: 512, bodies: 16, world: (true, true, 0, 2, true), ..high };
    match l {
        Level::Original => orig,
        Level::Low => low,
        Level::Medium => medium,
        Level::High => high,
        Level::Ultra => ultra,
    }
}

/// The preset the settings match (None: Custom).
pub fn current(d: &Display) -> Option<Level> {
    let s = sig(d);
    Level::ALL.into_iter().find(|&l| values(l) == s)
}

/// Sets every setting the preset owns.
pub fn apply(d: &mut Display, l: Level) {
    let s = values(l);
    d.ray_tracing = s.rt;
    d.rt_full = s.rt_full;
    d.path_tracing = s.pt;
    d.anti_aliasing = s.aa;
    d.upscaling = s.up;
    d.parallax = s.parallax;
    d.tone_mapping = s.tone;
    d.auto_exposure = s.auto_ev;
    d.fog = s.fog;
    d.motion_blur = s.mblur;
    (d.lens_glare, d.chromatic, d.vignette) = s.lens;
    d.bodies = s.bodies;
    d.cloth = s.cloth;
    d.draw_distance = s.dist;
    d.shadows = s.shadows;
    d.textures = s.textures;
    d.sky = s.sky;
    d.blood_pools = s.blood;
    d.materials = s.materials;
    d.hd_models = s.hd_models;
    d.eye_gloss = s.eyes;
    d.sweat = s.sweat;
    (d.world.footprints, d.world.dust, d.world.wet, d.world.volume, d.world.cloud_shadows) = s.world;
    d.inbetween = s.inbetween;
    (d.effects, d.game_fx) = s.fx.values();
    sor_machine::native::bodies::set_cap(d.bodies);
    sor_machine::native::cloth::set_enabled(d.cloth);
    d.apply_world();
}

/// What the row shows.
pub fn label(d: &Display) -> &'static str {
    current(d).map_or("Custom", Level::name)
}

/// The next preset in `dir` from the current one (Custom: from the ends).
pub fn step(d: &mut Display, dir: i32) {
    let all = Level::ALL;
    let i = match current(d) {
        Some(l) => (all.iter().position(|&x| x == l).unwrap_or(0) as i32 + if dir == 0 { 1 } else { dir }).rem_euclid(all.len() as i32) as usize,
        None if dir < 0 => all.len() - 1,
        None => 0,
    };
    apply(d, all[i]);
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
        }
        d.parallax = 1;
        d.ray_tracing = 4;
        assert_eq!(current(&d), None);
    }
}
