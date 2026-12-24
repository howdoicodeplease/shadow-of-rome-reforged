//! The game's full-screen effects, recognised by the draws that put them on
//! the picture, so each can be switched off on PC.
//!
//! Every frame the game renders the scene into the frame buffer at FBP 0,
//! then builds its effects in work buffers (FBP 0x78, 0x88, 0x98) and the
//! previous picture (FBP 0x38, copied from FBP 0 when the frame starts),
//! and finally lays each one over FBP 0 with full-screen sprites drawn in
//! strips. Only those last draws are recognised here: skipping them leaves
//! the picture as it was without the effect, while the work buffers keep
//! being built as the game expects (later effects read them).
//!
//! The draws, in the order a frame makes them (`A, B, C, D` are the
//! `ALPHA` selectors, `Cs` the work buffer, `Cd` the picture):
//!
//! * **Afterimage**: the picture minus a running copy of itself kept in
//!   0x78, blended back by that copy's alpha (`Cs` from 0x78 as 24-bit
//!   colour, `(Cs - Cd) * As + Cd`); also the previous frame (0x38) laid
//!   over the new one by a depth-built alpha. Moving characters leave a
//!   faint trailing copy.
//! * **Bloom**: bright parts, shrunk and blurred down to 64x28, added back
//!   (`Cs * FIX + Cd`).
//! * **Light haze**: a depth-masked glow added from 0x38's alpha
//!   (`Cs * As + Cd`, Cs read as PSMT8H).
//! * **Motion blur**: the picture mixed with an accumulated history in 0x78
//!   (`(Cs - Cd) * FIX + Cd` across whole rows).
//! * **Edge smoothing**: the game's anti-aliasing. It subtracts a
//!   half-pixel-shifted copy of the picture from the picture to find edges,
//!   moves the top bits of that difference into alpha through a 16-bit view
//!   shifted by 8 pixels, maps it through a CLUT, and mixes a softened copy
//!   back in where the mask is set (`(Cs - Cd) * As + Cd`, Cs as 32-bit).
//!   At PC resolutions the edges are already fine, so it only smears them
//!   (the "vaseline" look), and its 8-pixel mask blocks leave faint vertical
//!   lines.
//!
//! On PC every effect is off by default, and each can be set to [`Mode`]:
//! the game's own pass (`Original`), or a modern full-resolution version
//! drawn by the native post chain (`Modern`, which also leaves the
//! original pass out).
//! * **Film grain**: a small moving noise tile mixed in, 128x32 at a time
//!   (`(Cs - Cd) * FIX + Cd`, FIX about 3%).
//! * **Colour grading**: each colour channel remapped through a curve (a
//!   CLUT read through the picture viewed as 8-bit indices).
//! * **Haze**: distance haze (the arena's dusty air): a CLUT colour blended
//!   over the picture by a depth-built alpha in 0x38 (`(Cs - Cd) * As + Cd`,
//!   Cs read as PSMT8H).
//! * **Light rays**: the sun's shafts: a polygon over the sky added from
//!   0x38 (`Cs * FIX + Cd`), the sky's channels lifted through a CLUT, and
//!   a blend from 0x78. Drawn for the 4:3 picture only.
//! * **Lens flare**: small flare textures (the red hexagons) blended over
//!   the picture with the depth test off.

use sor_gs::draw::{Draw, DrawKind};

/// One of the game's full-screen effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Effect {
    Afterimage,
    Bloom,
    LightHaze,
    MotionBlur,
    EdgeSmoothing,
    FilmGrain,
    ColourGrading,
    Haze,
    LightRays,
    LensFlare,
}

impl Effect {
    /// How many there are.
    pub const COUNT: usize = 10;

    pub const ALL: [Effect; Effect::COUNT] = [
        Effect::Afterimage,
        Effect::Bloom,
        Effect::LightHaze,
        Effect::MotionBlur,
        Effect::EdgeSmoothing,
        Effect::FilmGrain,
        Effect::ColourGrading,
        Effect::Haze,
        Effect::LightRays,
        Effect::LensFlare,
    ];

    /// A short name, for settings files and logs.
    pub fn name(self) -> &'static str {
        match self {
            Effect::Afterimage => "afterimage",
            Effect::Bloom => "bloom",
            Effect::LightHaze => "light_haze",
            Effect::MotionBlur => "motion_blur",
            Effect::EdgeSmoothing => "edge_smoothing",
            Effect::FilmGrain => "film_grain",
            Effect::ColourGrading => "colour_grading",
            Effect::Haze => "haze",
            Effect::LightRays => "light_rays",
            Effect::LensFlare => "lens_flare",
        }
    }

    pub fn from_name(s: &str) -> Option<Effect> {
        // Earlier builds called edge smoothing depth of field.
        let s = if s == "depth_of_field" { "edge_smoothing" } else { s };
        Effect::ALL.into_iter().find(|e| e.name() == s)
    }
}

impl Effect {
    /// The game's own effects (`SCREFC_ID_*`, see `sor_native::post`) whose
    /// passes this setting covers, found by taking each off the GS path
    /// alone and seeing which recognised passes went. The settings' names
    /// came from how the passes look; the game's are: afterimage = edge
    /// detect + anti-flicker, bloom = directional glow, light haze =
    /// gradation fog, motion blur = depth of field, edge smoothing = edge
    /// antialias, film grain = random noise, colour grading = colour
    /// correction.
    pub fn game_ids(self) -> &'static [u8] {
        use sor_native::post::*;
        match self {
            Effect::Afterimage => &[EDGE_DETECT, ANTI_FLICKER],
            // The glow family: directional glow, and the glares around
            // light sources (the forest's purple light glare).
            Effect::Bloom => &[DIRECTIONAL_GLOW, STAR_GLARE, BLOOM_GLARE, LIGHT_GLARE, BLOOM_GLOW],
            Effect::LightHaze => &[GRADATION_FOG],
            Effect::MotionBlur => &[DEPTH_OF_FIELD],
            Effect::EdgeSmoothing => &[EDGE_ANTIALIAS],
            Effect::FilmGrain => &[RANDOM_NOISE],
            Effect::ColourGrading => &[COLOR_CORRECTION],
            // Distance haze is a second gradation fog (the forest runs
            // two) and its passes also sit in the colour correction
            // effect, so those two stay while the haze is drawn.
            Effect::Haze => &[GRADATION_FOG, COLOR_CORRECTION],
            // The game's lens flare effect. Off, it is skipped where the
            // game applies it: its GS state (flare textures, depth test
            // always) is shared by the combat effects' dust, trails and
            // hit glows and by torch glows, so it cannot be told from
            // them by draw.
            Effect::LensFlare => &[LENS_FLARE],
            // Which game effects the rays draw with is not confirmed yet,
            // so while they are drawn every game effect stays.
            Effect::LightRays => &ALL_IDS,
        }
    }
}

/// Every game effect id.
const ALL_IDS: [u8; 23] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23];

/// The game effects that need none of their own passes with these
/// settings: every effect that is off (`original` has the effects drawn by
/// the game's passes, `modern` those a native pass draws instead). A
/// modern effect keeps its passes while the native pass reads its
/// parameters from them (colour grading's curve).
pub fn unused_game_effects(original: Effects, modern: Effects) -> u32 {
    let (mut unused, mut used) = (0u32, 0u32);
    for e in Effect::ALL {
        let mask = e.game_ids().iter().fold(0u32, |m, &id| m | 1 << id);
        if original.on(e) || modern.on(e) {
            used |= mask;
        } else if e != Effect::LightRays {
            // (The rays list every id only to keep them all while drawn;
            // off, they release nothing.)
            unused |= mask;
        }
    }
    // A game effect two settings share stays while either wants it.
    unused & !used
}

/// How strong the game's effect `id` is drawn natively: the strength of
/// the setting that asks for it (the first of them, where two share it).
/// The light rays keep every effect the settings cover, so what only they
/// ask for goes by theirs, as does the light scattering (their own).
pub fn game_strength(id: u8, original: Effects, strength: &[f32; Effect::COUNT]) -> f32 {
    let covers = |e: &Effect| *e != Effect::LightRays && e.game_ids().contains(&id);
    let own = Effect::ALL.into_iter().find(|e| covers(e) && original.on(*e));
    let rays = || {
        let theirs = id == sor_native::post::LIGHT_SCATTERING || Effect::ALL.iter().any(covers);
        (theirs && original.on(Effect::LightRays)).then_some(Effect::LightRays)
    };
    own.or_else(rays).map_or(1.0, |e| strength[e as usize].clamp(0.0, 2.0))
}

/// Which effects are drawn. All on gives the game as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effects(u32);

impl Default for Effects {
    fn default() -> Self {
        Effects::NONE
    }
}

/// How one effect is drawn: the PC setting for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Not drawn (the PC default).
    #[default]
    Off,
    /// A modern full-resolution version, drawn by the native post chain.
    Modern,
    /// The game's own pass, as the PS2 drew it.
    Original,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Off, Mode::Modern, Mode::Original];

    /// A short name, for settings files.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Modern => "modern",
            Mode::Original => "original",
        }
    }

    /// Also takes `on` (from the earlier on/off settings) as `Original`.
    pub fn from_name(s: &str) -> Option<Mode> {
        match s {
            "on" => Some(Mode::Original),
            _ => Mode::ALL.into_iter().find(|m| m.name() == s),
        }
    }
}

impl Effects {
    pub const ALL_ON: Effects = Effects((1 << Effect::COUNT) - 1);
    pub const NONE: Effects = Effects(0);

    pub fn on(self, e: Effect) -> bool {
        self.0 & (1 << e as u32) != 0
    }

    pub fn set(&mut self, e: Effect, on: bool) {
        if on {
            self.0 |= 1 << e as u32;
        } else {
            self.0 &= !(1 << e as u32);
        }
    }
}

/// The picture's frame buffer and the effect work buffers, in 2048-byte
/// blocks as `TEX0.TBP0` counts them.
const PICTURE: u32 = 0;
const WORK: u32 = 0x78 * 32;
const PREVIOUS: u32 = 0x38 * 32;

/// The effect a draw lays over the picture, if it is one of them.
pub fn classify(d: &Draw) -> Option<Effect> {
    let st = &d.state;
    if !st.tme || st.frame.fbp() != PICTURE {
        return None;
    }
    let tbp = st.tex0.tbp0();
    let psm = st.tex0.psm();
    let a = st.alpha;
    let sel = (a.a(), a.b(), a.c(), a.d());
    let fbmsk = st.frame.fbmsk();
    if d.kind == DrawKind::Triangles {
        return match (tbp, psm, sel) {
            (PREVIOUS, 0x1b, (0, 2, 2, 1)) if st.abe => Some(Effect::LightRays),
            (WORK, 0x00, (0, 1, 0, 1)) if st.abe => Some(Effect::LightRays),
            // (Lens flares are not told apart here: see
            // `Effect::game_ids`.)
            _ => None,
        };
    }
    if d.kind != DrawKind::Sprites {
        return None;
    }
    let width = {
        let (mut x0, mut x1) = (f32::MAX, f32::MIN);
        for v in &d.vertices {
            x0 = x0.min(v.x);
            x1 = x1.max(v.x);
        }
        x1 - x0
    };
    match (tbp, psm, sel) {
        // (Cs - Cd) * As + Cd from the running copy, 24-bit view.
        (WORK, 0x01, (0, 1, 0, 1)) if st.abe => Some(Effect::Afterimage),
        (PREVIOUS, 0x01, (0, 1, 0, 1)) if st.abe => Some(Effect::Afterimage),
        // Cs * FIX + Cd.
        (WORK, 0x01, (0, 2, 2, 1)) if st.abe => Some(Effect::Bloom),
        // Cs * As + Cd, Cs as PSMT8H.
        (PREVIOUS, 0x1b, (0, 2, 0, 1)) if st.abe => Some(Effect::LightHaze),
        // (Cs - Cd) * FIX + Cd: whole rows are motion blur, 128-wide tiles
        // the grain.
        (WORK, 0x01, (0, 1, 2, 1)) if st.abe && width > 200.0 => Some(Effect::MotionBlur),
        (WORK, 0x01, (0, 1, 2, 1)) if st.abe => Some(Effect::FilmGrain),
        // (Cs - Cd) * As + Cd from the blurred copy, 32-bit view.
        (WORK, 0x00, (0, 1, 0, 1)) if st.abe => Some(Effect::EdgeSmoothing),
        // One channel at a time through a CLUT.
        (WORK, 0x1b, _) if [0xffff_ff00, 0xffff_00ff, 0xff00_ffff].contains(&fbmsk) => {
            Some(Effect::ColourGrading)
        }
        // The same through 0x38's alpha, over the sky: the rays' glow.
        (PREVIOUS, 0x1b, (1, 2, 0, 2)) if [0xffff_ff00, 0xffff_00ff, 0xff00_ffff].contains(&fbmsk) => {
            Some(Effect::LightRays)
        }
        // A CLUT colour over everything by 0x38's depth-built alpha.
        (PREVIOUS, 0x1b, (0, 1, 0, 1)) if st.abe => Some(Effect::Haze),
        _ => None,
    }
}

/// The game's colour grade, read from its draws: per channel, the curve it
/// applies to the picture. The game remaps each channel in turn: the
/// channel's value, moved into the work buffer's alpha, indexes a CLUT
/// whose alpha scales the picture's channel (`Cd * As`, one channel written
/// at a time). The modern grade applies the same curve at full precision.
#[derive(Debug, Default, Clone)]
pub struct GradeCapture {
    curves: [Option<[u8; 256]>; 3],
}

/// One frame's grade: output channel values for each input value.
pub type GradeLut = [[u8; 3]; 256];

impl GradeCapture {
    /// Takes note of a draw (only colour-grading draws matter).
    pub fn note(&mut self, d: &Draw) {
        if classify(d) != Some(Effect::ColourGrading) {
            return;
        }
        let ch = match d.state.frame.fbmsk() {
            0xffff_ff00 => 0,
            0xffff_00ff => 1,
            0xff00_ffff => 2,
            _ => return,
        };
        let Some(pal) = &d.palette else { return };
        let mut curve = [0u8; 256];
        for (i, out) in curve.iter_mut().enumerate() {
            let a = pal[i] >> 24;
            *out = ((i as u32 * a) >> 7).min(255) as u8;
        }
        self.curves[ch] = Some(curve);
    }

    /// The grade the frame just drawn used, if it graded all three
    /// channels; starts over for the next frame.
    pub fn finish(&mut self) -> Option<GradeLut> {
        let c = std::mem::take(&mut self.curves);
        let [Some(r), Some(g), Some(b)] = c else { return None };
        let mut lut = [[0u8; 3]; 256];
        for (i, e) in lut.iter_mut().enumerate() {
            *e = [r[i], g[i], b[i]];
        }
        Some(lut)
    }
}

/// A copy of an effect's draw made stronger or weaker: `strength` 1 is the
/// game's own, 0 leaves the picture as it was, up to 2 doubles it. Scales
/// whatever weights the blend: the `FIX` factor, the CLUT's alpha (effects
/// read through 8-bit views) or `TEXA`'s alpha (24-bit views). Colour
/// grading's curve is eased towards no change instead.
pub fn with_strength(d: &Draw, e: Effect, strength: f32) -> Draw {
    let k = strength.clamp(0.0, 2.0);
    let scale = |v: u32| ((v as f32 * k).round() as u32).min(255);
    let mut d = d.clone();
    let st = &mut d.state;
    if st.alpha.c() == 2 {
        let fix = scale(st.alpha.fix()) as u64;
        st.alpha.0 = (st.alpha.0 & !(0xff << 32)) | (fix << 32);
        return d;
    }
    if let Some(pal) = &d.palette {
        let mut p = **pal;
        for c in p.iter_mut() {
            let a = *c >> 24;
            let a = if e == Effect::ColourGrading {
                (128.0 + (a as f32 - 128.0) * k).round().clamp(0.0, 255.0) as u32
            } else {
                scale(a)
            };
            *c = (*c & 0x00ff_ffff) | (a << 24);
        }
        d.palette = Some(std::sync::Arc::new(p));
        return d;
    }
    let t = st.texa;
    let (ta0, ta1) = (scale(t.ta0()) as u64, scale(t.ta1()) as u64);
    st.texa.0 = (t.0 & !0xff & !(0xff << 32)) | ta0 | (ta1 << 32);
    d
}

#[cfg(test)]
mod game_effect_tests {
    use super::*;

    fn on(list: &[Effect]) -> Effects {
        let mut e = Effects::NONE;
        list.iter().for_each(|&x| e.set(x, true));
        e
    }

    #[test]
    fn a_strength_reaches_the_game_effects_of_its_setting() {
        use sor_native::post::*;
        let mut s = [1.0; Effect::COUNT];
        s[Effect::Bloom as usize] = 0.5;
        s[Effect::LightRays as usize] = 2.0;
        let at = |id, list: &[Effect]| game_strength(id, on(list), &s);
        assert_eq!(at(DIRECTIONAL_GLOW, &[Effect::Bloom]), 0.5);
        assert_eq!(at(DIRECTIONAL_GLOW, &[Effect::Bloom, Effect::LightRays]), 0.5);
        assert_eq!(at(DIRECTIONAL_GLOW, &[Effect::LightRays]), 2.0);
        assert_eq!(at(LIGHT_SCATTERING, &[Effect::LightRays]), 2.0);
        assert_eq!(at(COLOR_CORRECTION, &[Effect::ColourGrading, Effect::Haze]), 1.0);
        // Nobody's: water, cross fade; and effects no setting asks for.
        assert_eq!((at(18, &[Effect::LightRays]), at(20, &[Effect::LightRays]), at(DIRECTIONAL_GLOW, &[])), (1.0, 1.0, 1.0));
    }

    #[test]
    fn off_effects_release_only_their_own_game_effects() {
        use sor_native::post::*;
        let all_off = unused_game_effects(Effects::NONE, Effects::NONE);
        // Unmapped game effects (cross fade 20, heat haze 17, water 18,
        // light scattering 12) are never released.
        for id in [12u8, 17, 18, 19, 20, 21, 22, 23, 1, 4] {
            assert_eq!(all_off & (1 << id), 0, "{id}");
        }
        for id in [EDGE_DETECT, ANTI_FLICKER, DIRECTIONAL_GLOW, LIGHT_GLARE, GRADATION_FOG, DEPTH_OF_FIELD, EDGE_ANTIALIAS, RANDOM_NOISE, COLOR_CORRECTION] {
            assert_ne!(all_off & (1 << id), 0, "{id}");
        }
        // Haze keeps the fog and the colour correction it draws with.
        let haze = unused_game_effects(on(&[Effect::Haze]), Effects::NONE);
        assert_eq!(haze & (1 << GRADATION_FOG | 1 << COLOR_CORRECTION), 0);
        assert_ne!(haze & (1 << LIGHT_GLARE), 0);
        // A modern effect keeps its passes too.
        assert_eq!(unused_game_effects(Effects::NONE, on(&[Effect::Bloom])) & (1 << LIGHT_GLARE), 0);
        // Lens flare: off releases the game's lens flare, drawn keeps it.
        assert_ne!(unused_game_effects(Effects::NONE, Effects::NONE) & (1 << LENS_FLARE), 0);
        assert_eq!(unused_game_effects(on(&[Effect::LensFlare]), Effects::NONE) & (1 << LENS_FLARE), 0);
        // Light rays drawn: nothing is released.
        assert_eq!(unused_game_effects(on(&[Effect::LightRays]), Effects::NONE), 0);
        assert_eq!(unused_game_effects(Effects::ALL_ON, Effects::NONE), 0);
    }
}
