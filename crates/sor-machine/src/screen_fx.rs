//! The game's screen effects, switched one by one at their source.
//!
//! Every frame `classSCREFC::move` walks the 16 effect slots a stage loaded
//! (its type-35 resource) plus any the game made at run time, and lays
//! each one that is in use and on over the picture with
//! `classSCREFC::apply_effect` (`0x2e4960`). The slot's first byte is the
//! effect's id ([`Kind`]). Answering that call for a switched-off id (the
//! game's function then does not run) leaves the effect's draws out of the
//! frame and nothing else: the slot, its settings and the game's logic are
//! untouched, so switching it back on draws it again from the next frame.
//!
//! What each stage of the retail disc loads (counted over its 137 type-35
//! resources): fog 126 stages, edge anti-aliasing 120, depth of field 111,
//! colour correction 95, film grain 95, directional glow 94, bloom glare 65,
//! lens flare 51, light glare 50, light shafts 47, gamma 36, glow 24, focus
//! 22, outline 21, mist 18, water 18, heat haze 14, star glare 1. The
//! base pass and anti-flicker are in every stage; after-image and cross
//! fade are made at run time (an enemy's trail, the character switch).

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use crate::hooks::{Call, CallHook, HookCx};

/// `classSCREFC::apply_effect(SCREFC_EFFECT*)`.
pub const APPLY_EFFECT: u32 = 0x002e_4960;

/// A screen effect the game can lay over the picture: the slot's id byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Kind {
    /// The base pass (picture copies the others build on). Never switched.
    Base = 1,
    /// Dark outlines found from depth and colour edges.
    EdgeDetect = 2,
    DepthOfField = 3,
    /// A blur that pulls the eye to one spot (events and some stages).
    Focus = 4,
    /// Depth fog with a colour gradient.
    GradationFog = 5,
    /// Interlace flicker filter (a slight vertical blur).
    AntiFlicker = 6,
    /// A glow streaked in one direction (sun haze).
    DirectionalGlow = 7,
    StarGlare = 8,
    BloomGlare = 9,
    /// The game's anti-aliasing.
    EdgeAntialias = 10,
    /// Film grain.
    RandomNoise = 11,
    /// Light shafts.
    LightScattering = 12,
    LightGlare = 13,
    LensFlare = 14,
    BloomGlow = 15,
    ColorCorrection = 16,
    HeatHaze = 17,
    /// The game's water: tint, ripples and bending of what is under it.
    /// In some places (the forest stream) all there is of the water.
    Water = 18,
    ProceduralMist = 19,
    /// Blend from one picture to another (character switch). Never switched.
    CrossFade = 20,
    GammaCorrect = 21,
    AfterImage = 22,
    Thermography = 23,
}

impl Kind {
    pub const ALL: [Kind; 23] = [
        Kind::Base,
        Kind::EdgeDetect,
        Kind::DepthOfField,
        Kind::Focus,
        Kind::GradationFog,
        Kind::AntiFlicker,
        Kind::DirectionalGlow,
        Kind::StarGlare,
        Kind::BloomGlare,
        Kind::EdgeAntialias,
        Kind::RandomNoise,
        Kind::LightScattering,
        Kind::LightGlare,
        Kind::LensFlare,
        Kind::BloomGlow,
        Kind::ColorCorrection,
        Kind::HeatHaze,
        Kind::Water,
        Kind::ProceduralMist,
        Kind::CrossFade,
        Kind::GammaCorrect,
        Kind::AfterImage,
        Kind::Thermography,
    ];

    pub fn from_id(id: u8) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| *k as u8 == id)
    }

    /// The game's own name for it (`screfc_<name>`).
    pub fn name(self) -> &'static str {
        match self {
            Kind::Base => "base",
            Kind::EdgeDetect => "edge_detect",
            Kind::DepthOfField => "depth_of_field",
            Kind::Focus => "focus",
            Kind::GradationFog => "gradation_fog",
            Kind::AntiFlicker => "anti_flicker",
            Kind::DirectionalGlow => "directional_glow",
            Kind::StarGlare => "star_glare",
            Kind::BloomGlare => "bloom_glare",
            Kind::EdgeAntialias => "edge_antialiase",
            Kind::RandomNoise => "random_noise",
            Kind::LightScattering => "light_scattering",
            Kind::LightGlare => "light_glare",
            Kind::LensFlare => "lens_flare",
            Kind::BloomGlow => "bloom_glow",
            Kind::ColorCorrection => "color_correction",
            Kind::HeatHaze => "heat_haze",
            Kind::Water => "water",
            Kind::ProceduralMist => "procedural_mist",
            Kind::CrossFade => "cross_fade",
            Kind::GammaCorrect => "gamma_correct",
            Kind::AfterImage => "after_image",
            Kind::Thermography => "thermography",
        }
    }

    /// Whether switching it off is safe: the base pass feeds the others,
    /// the cross fade is how the character switch changes pictures, and the
    /// water is part of the level: without it a stream is a dry bed.
    pub fn switchable(self) -> bool {
        !matches!(self, Kind::Base | Kind::CrossFade | Kind::Water)
    }

    fn bit(self) -> u32 {
        1 << (self as u32)
    }
}

/// Which effects are switched off, and which the game has drawn since
/// the last [`Handle::take_seen`]. Shared with the front end.
#[derive(Debug, Clone, Default)]
pub struct Handle(Arc<[AtomicU32; 2]>);

impl Handle {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_off(&self, k: Kind, off: bool) {
        if !k.switchable() {
            return;
        }
        if off {
            self.0[0].fetch_or(k.bit(), Ordering::Relaxed);
        } else {
            self.0[0].fetch_and(!k.bit(), Ordering::Relaxed);
        }
    }
    pub fn is_off(&self, k: Kind) -> bool {
        self.0[0].load(Ordering::Relaxed) & k.bit() != 0
    }
    /// The effects the game tried to draw since the last call (switched
    /// off or not).
    pub fn take_seen(&self) -> Vec<Kind> {
        let m = self.0[1].swap(0, Ordering::Relaxed);
        Kind::ALL.into_iter().filter(|k| m & k.bit() != 0).collect()
    }
}

/// Installs the switch. With nothing switched off the game runs as before
/// (the hook only reads the slot's id).
pub fn install(m: &mut crate::Machine, shared: Handle) {
    let set = m
        .hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(ScreenFx { shared }));
}

struct ScreenFx {
    shared: Handle,
}

impl CallHook for ScreenFx {
    fn name(&self) -> &str {
        "screen effect switches"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![APPLY_EFFECT]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let slot = call.int.get(1).copied().unwrap_or(0) as u32;
        if slot == 0 {
            return;
        }
        let id = cx.guest().read_u8(slot);
        let Some(k) = Kind::from_id(id) else { return };
        self.shared.0[1].fetch_or(k.bit(), Ordering::Relaxed);
        // Off or not: the renderer's modern versions follow the area's values.
        crate::native::note_area_fx(cx.guest(), slot);
        if self.shared.is_off(k) {
            // apply_effect's result is not used by its caller.
            call.ret = Some((0, sor_ps2::Ps2F32::ZERO));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip() {
        for k in Kind::ALL {
            assert_eq!(Kind::from_id(k as u8), Some(k));
        }
        assert_eq!(Kind::from_id(0), None);
        assert_eq!(Kind::from_id(24), None);
    }

    #[test]
    fn base_and_cross_fade_stay_on() {
        let h = Handle::new();
        h.set_off(Kind::Base, true);
        h.set_off(Kind::CrossFade, true);
        h.set_off(Kind::DepthOfField, true);
        assert!(!h.is_off(Kind::Base));
        assert!(!h.is_off(Kind::CrossFade));
        // Effect 18 is the stream itself, not something drawn over it.
        h.set_off(Kind::Water, true);
        assert!(!h.is_off(Kind::Water));
        assert!(h.is_off(Kind::DepthOfField));
        h.set_off(Kind::DepthOfField, false);
        assert!(!h.is_off(Kind::DepthOfField));
    }
}
