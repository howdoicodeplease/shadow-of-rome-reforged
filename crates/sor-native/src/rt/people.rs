//! Level pictures that show people: the game's street and stand crowds are
//! part of the level mesh, as flat cut-out cards or as crude folded bodies.
//!
//! With real lights in an area ([`super::relight`]) the level's stored light
//! is dropped. A wall can take that; these can not: a card's one flat side
//! says nothing about the round person painted on it, the rows shade each
//! other, and the night pictures are painted nearly black. So they are lit as
//! figures: a normal that points up (never one that follows the camera), the
//! characters' faint fill, and the picture taken as light as the other
//! people's.

/// How a people picture is lit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figure {
    /// How much lighter the picture is taken.
    pub lift: f32,
    /// The mesh is a crude body whose own shape counts, not a flat card.
    pub body: bool,
}

impl Figure {
    /// The largest [`Self::lift`] ([`Self::kind`] packs it into 8 bits).
    pub const MAX_LIFT: f32 = 16.0;

    /// The prepass's surface kind: a character's (up to 0.75), with the lift
    /// in what is left above 0.55 (`figure_lift` in `pbr.wgsl` reads it).
    pub fn kind(&self) -> f32 {
        0.55 + 0.19 * (self.lift / Self::MAX_LIFT).clamp(0.0, 1.0)
    }
}

/// The brightness (linear) every people picture is brought up to; brighter
/// ones stay as they are.
const TARGET: f32 = 0.05;

/// Content id, mean linear brightness of the picture's solid texels, body.
const PEOPLE: &[(u64, f32, bool)] = &[
    // Cards: day streets and stands.
    (0x5f51920ada631b71, 0.232, false),
    (0xf86fc0d4b9b733a2, 0.258, false),
    (0x00f547f5a06aad47, 0.132, false),
    (0xbed9c251e7a76cd6, 0.230, false),
    (0x1e2b58d91a949a52, 0.232, false),
    (0x177cd2f216885247, 0.232, false),
    (0xe67a899dde385b43, 0.232, false),
    (0xdc510f6cff9c0874, 0.231, false),
    // Dusk, night and indoors.
    (0xa9a8142313336940, 0.063, false),
    (0x1cef782008587ee1, 0.021, false),
    (0x52a7845dad69df24, 0.041, false),
    // The Forum at night: townspeople, soldiers, togas.
    (0x530340eb2c0a8b38, 0.009, false),
    (0xc3c358276578b454, 0.010, false),
    (0x7fe7a9456f1ded8d, 0.010, false),
    (0xa4dac29f3428cfaa, 0.009, false),
    (0x43983e227cb72dc5, 0.014, false),
    // Folded bodies: faces, clothes, armour.
    (0x4be10e1d91c62aab, 0.013, true),
    (0xec444fd3c1a73486, 0.018, true),
    (0x24455fe626c88ebd, 0.015, true),
    (0x8929bacbf4413222, 0.045, true),
    (0x894c66f85b8697f1, 0.016, true),
    (0x02f6d75603a59583, 0.011, true),
    (0xbcbf810bad3aa8a1, 0.048, true),
    (0x134aa2b57bfa8595, 0.015, true),
    (0x78e82b6a64945aca, 0.017, true),
    (0x30304439fbf8f1c7, 0.073, true),
    (0x1d28950d0ebcdf38, 0.046, true),
];

/// The most joints a thing has (a double door, a hanging lamp); the simplest
/// people have 15.
pub const THING_JOINTS: usize = 4;

/// How much lighter the picture of a thing (`mean`: its mean linear colour)
/// is taken: as people's (3) while it is as dark as those are painted, not at
/// all once it is as light as the level's stone and wood, which gates, doors
/// and carts stand among.
pub fn thing_lift(mean: [f32; 3]) -> f32 {
    let mean = 0.2126 * mean[0] + 0.7152 * mean[1] + 0.0722 * mean[2];
    (0.15 / mean.max(1e-3)).clamp(1.0, 3.0)
}

/// The figure a level texture shows, if it shows people.
pub fn figure(texture: u64) -> Option<Figure> {
    let &(_, mean, body) = PEOPLE.iter().find(|p| p.0 == texture)?;
    Some(Figure { lift: (TARGET / mean).clamp(1.0, Figure::MAX_LIFT), body })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_light_gate_stays_as_painted() {
        // Dark as clothes: as people. The arena's gate and its door.
        assert_eq!(thing_lift([0.03; 3]), 3.0);
        assert_eq!(thing_lift([0.0; 3]), 3.0);
        assert_eq!(thing_lift([0.169; 3]), 1.0);
        assert!((1.0..1.2).contains(&thing_lift([0.136; 3])));
    }

    #[test]
    fn people_are_told_from_walls() {
        assert_eq!(figure(0x0a3a508ef3000000), None);
        let night = figure(0x530340eb2c0a8b38).unwrap();
        assert!(night.lift > 4.0 && !night.body);
        // Day pictures stay as they are.
        assert_eq!(figure(0x5f51920ada631b71).unwrap().lift, 1.0);
    }

    #[test]
    fn kind_stays_a_characters_and_keeps_the_lift() {
        for &(id, ..) in PEOPLE {
            let f = figure(id).unwrap();
            // As the 8-bit target stores it.
            let k = (f.kind() * 255.0).round() / 255.0;
            assert!(k > 0.54 && k < 0.75, "{id:x}: {k}");
            let back = (k - 0.55) / 0.19 * Figure::MAX_LIFT;
            assert!((back - f.lift).abs() < 0.2, "{id:x}: {back} {}", f.lift);
        }
    }
}
