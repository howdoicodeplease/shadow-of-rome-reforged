//! Post effects by the game's own numbering (`SCREFC_ID_*`), and the switch
//! that says which of them the native post chain has taken over.
//!
//! The game applies each active effect once a frame
//! (`classSCREFC::apply_effect`). An effect that is taken over is removed
//! from the GS path whole: its work-buffer passes as well as its final pass
//! over the picture. The renderer sets the switch from the PC effect
//! settings; the capture in `sor-machine` reads it as the game applies each
//! effect, so a change reaches the picture a frame or two later.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;

/// Number of `SCREFC_ID_*` values.
pub const EFFECT_IDS: u8 = 24;

/// The effects by `SCREFC_ID_*`, for `SOR_NATIVE_POST` and traces.
pub const NAMES: [&str; EFFECT_IDS as usize] = [
    "none",
    "base",
    "edge_detect",
    "depth_of_field",
    "focus",
    "gradation_fog",
    "anti_flicker",
    "directional_glow",
    "star_glare",
    "bloom_glare",
    "edge_antialias",
    "random_noise",
    "light_scattering",
    "light_glare",
    "lens_flare",
    "bloom_glow",
    "color_correction",
    "heat_haze",
    "water",
    "procedural_mist",
    "cross_fade",
    "gamma_correct",
    "after_image",
    "thermography",
];

pub const EDGE_DETECT: u8 = 2;
pub const DEPTH_OF_FIELD: u8 = 3;
pub const GRADATION_FOG: u8 = 5;
pub const ANTI_FLICKER: u8 = 6;
pub const DIRECTIONAL_GLOW: u8 = 7;
pub const STAR_GLARE: u8 = 8;
pub const BLOOM_GLARE: u8 = 9;
pub const EDGE_ANTIALIAS: u8 = 10;
pub const RANDOM_NOISE: u8 = 11;
pub const LIGHT_SCATTERING: u8 = 12;
pub const LIGHT_GLARE: u8 = 13;
pub const LENS_FLARE: u8 = 14;
pub const BLOOM_GLOW: u8 = 15;
pub const COLOR_CORRECTION: u8 = 16;

/// Parses a comma list of effect names or ids, or `all`, into a mask with
/// bit `id` set for each.
pub fn parse(text: &str) -> Result<u32, String> {
    let mut mask = 0u32;
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        if part == "all" {
            mask |= (1 << EFFECT_IDS) - 2;
        } else if part == "none" {
        } else if let Some(i) = NAMES.iter().position(|n| *n == part) {
            mask |= 1 << i;
        } else {
            let i: u8 = part.parse().map_err(|_| format!("`{part}`: not an effect name or id"))?;
            if i == 0 || i >= EFFECT_IDS {
                return Err(format!("`{part}`: effect ids are 1 to {}", EFFECT_IDS - 1));
            }
            mask |= 1 << i;
        }
    }
    Ok(mask)
}

static OWN: AtomicU32 = AtomicU32::new(0);
static DRAWN: AtomicU32 = AtomicU32::new(0);

/// `SOR_NATIVE_POST` (names or ids, `all`, `none`): overrides the
/// renderer's choice, for tests.
fn forced() -> Option<u32> {
    static FORCED: OnceLock<Option<u32>> = OnceLock::new();
    *FORCED.get_or_init(|| {
        let v = std::env::var("SOR_NATIVE_POST").ok()?;
        match parse(&v) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("native: SOR_NATIVE_POST ignored: {e}");
                None
            }
        }
    })
}

/// Sets the effects taken over to be left out (a bit per `SCREFC_ID_*`;
/// those drawn natively are added by [`own`]).
pub fn set_own(mask: u32) {
    OWN.store(mask, Ordering::Relaxed);
}

/// The effects taken over: those set by [`set_own`] (left out) and those
/// drawn natively ([`drawn`]).
pub fn own() -> u32 {
    forced().unwrap_or_else(|| OWN.load(Ordering::Relaxed) | drawn())
}

/// `SOR_NATIVE_POST_DRAW` (names or ids, `all`, `none`): which taken-over
/// effects the native post chain draws, for tests (default: every one it
/// has a pass for).
fn forced_drawn() -> Option<u32> {
    static FORCED: OnceLock<Option<u32>> = OnceLock::new();
    *FORCED.get_or_init(|| {
        let v = std::env::var("SOR_NATIVE_POST_DRAW").ok()?;
        match parse(&v) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("native: SOR_NATIVE_POST_DRAW ignored: {e}");
                None
            }
        }
    })
}

/// Sets the taken-over effects the native post chain draws (a bit per
/// `SCREFC_ID_*`; the others are taken over to be left out).
pub fn set_drawn(mask: u32) {
    DRAWN.store(mask, Ordering::Relaxed);
}

/// The taken-over effects that are drawn natively, not dropped. With
/// `SOR_NATIVE_POST` set, every forced effect that has a native pass is
/// drawn (the renderer stores that set here) unless `SOR_NATIVE_POST_DRAW`
/// says otherwise.
pub fn drawn() -> u32 {
    let has_pass = NATIVE_PASSES.load(Ordering::Relaxed);
    match (forced_drawn(), forced()) {
        (Some(d), _) => d & has_pass,
        (None, Some(f)) => f & has_pass,
        (None, None) => DRAWN.load(Ordering::Relaxed),
    }
}

static NATIVE_PASSES: AtomicU32 = AtomicU32::new(0);

/// The effects `sor-render` has a native pass for (edge detect, depth of
/// field, focus, fog, anti-flicker, glow, bloom glare, edge smoothing,
/// noise, scattering, glare, lens flare, star glare, bloom glow, colour
/// correction, heat haze, gamma, after image, water, mist, cross fade,
/// thermography), for tools that run without a renderer
/// (`ps2-census`). The renderer checks it matches.
pub const NATIVE_PASS_IDS: u32 = 1 << 2 | 1 << 3 | 1 << 4 | 1 << 5 | 1 << 6 | 1 << 7 | 1 << 8 | 1 << 9 | 1 << 10 | 1 << 11 | 1 << 12 | 1 << 13 | 1 << 14 | 1 << 15 | 1 << 16 | 1 << 17 | 1 << 18 | 1 << 19 | 1 << 20 | 1 << 21 | 1 << 22 | 1 << 23;

/// Sets which effects have a native pass (the renderer knows).
pub fn set_native_passes(mask: u32) {
    NATIVE_PASSES.store(mask, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_parse() {
        assert_eq!(parse("after_image, 11").unwrap(), (1 << 22) | (1 << 11));
        assert_eq!(parse("all").unwrap(), 0x00ff_fffe);
        assert_eq!(parse("none").unwrap(), 0);
        assert!(parse("0").is_err());
        assert!(parse("nope").is_err());
    }
}
