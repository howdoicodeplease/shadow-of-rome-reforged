//! The game's own light sources, as the renderer's dynamic lights read them
//! (F1 > Display > "Dynamic lights", display.ini `dynamic_lights`).
//!
//! The game lights a level with baked vertex colours and lights characters
//! with three directional lights that `classLIGHT::get_obj_light`
//! (0x225060) picks per character from its light list: point lights
//! (campfires, torches, braziers), spot lights and infinite lights (sun,
//! moon). So a fire never casts a shadow and nothing flickers. The light
//! list itself is real data: `sor-machine` reads it from RAM each frame
//! (`native::lights`, render side only) into [`SceneLights`], and the ray
//! tracing composite turns every point light into a traced, flickering
//! light and the strongest infinite light into the moon or sun.
//!
//! Layout (`classLIGHT` at 0x503b80, `docs` names from the debug data):
//! `mList` (+0xc00) holds the area's live lights and `mpData` (+0xc84) the
//! area's light file, whose `list` (+0x14) holds the rest. Each entry is a
//! `LIGHT_HDR`: byte 0 bits 0-2 the kind (1 infinite, 2 point, 3 spot),
//! bits 3-7 the light groups; `attr` (+1) bit 0 / 0x20 off, bit 1 a "cover"
//! light (darkens, does not light), bit 2 colour animated by `LIGHT_ANM`;
//! `color` (+8, 0x00BBGGRR, 0x80 = full) and `intensity` (+0xc). A point
//! light adds `1 / (end - start)` (+0x10), `start` (+0x14), `end` (+0x18),
//! `scale` (+0x1c) and its world position (+0x20); an infinite one its
//! direction (+0x10, the way the light travels).

use serde::{Deserialize, Serialize};

/// What a point light is, from its colour (the light file has no type).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LightKind {
    /// Warm (red over green over blue): a fire, torch or brazier. These
    /// flicker.
    Fire,
    /// Anything else (cold lamps, magic, window light): steady.
    #[default]
    Steady,
}

/// One point (or spot) light of the game, world space.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PointLight {
    pub pos: [f32; 3],
    /// Full strength inside `start`, falling linearly to 0 at `end`.
    pub start: f32,
    pub end: f32,
    /// Linear colour times intensity (1 = the game's full light).
    pub color: [f32; 3],
    pub kind: LightKind,
    /// A stable id (its address in RAM) so flicker phases stay put.
    pub id: u32,
}

/// One infinite light (sun, moon), world space.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DirLight {
    /// Unit direction from a surface towards the light.
    pub to_light: [f32; 3],
    /// Linear colour times intensity times the light's weight (the w of
    /// its direction), 1 = the game's full light.
    pub color: [f32; 3],
}

/// The game's lights this frame. Empty when the reader is off or the area
/// has no light file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SceneLights {
    pub points: Vec<PointLight>,
    pub infinite: Vec<DirLight>,
    /// The game's area number (0: not known).
    #[serde(default)]
    pub area: u16,
    /// Where the players stand (their feet).
    #[serde(default)]
    pub players: Vec<[f32; 3]>,
}

impl SceneLights {
    pub fn is_empty(&self) -> bool {
        self.points.is_empty() && self.infinite.is_empty()
    }
}

/// Classifies a light colour (linear rgb): warm and saturated enough is a
/// fire.
pub fn classify(color: [f32; 3]) -> LightKind {
    let [r, g, b] = color;
    // Orange to yellow flames (braziers are often yellow, 0x30add1).
    if r > 0.0 && r >= g && g >= b && r >= b * 1.6 {
        LightKind::Fire
    } else {
        LightKind::Steady
    }
}

/// Flicker of a fire light at time `t` seconds: a brightness factor around
/// 1 (about 0.7..1.25) and a small position wobble (world units, a fraction
/// of a flame's size), from a few incommensurate sines plus a hashed
/// per-light phase, so neighbouring fires never pulse together. Steady
/// lights get (1, 0).
pub fn flicker(kind: LightKind, id: u32, t: f32) -> (f32, [f32; 3]) {
    if kind != LightKind::Fire {
        return (1.0, [0.0; 3]);
    }
    let h = id.wrapping_mul(0x9e37_79b9) ^ (id >> 7);
    let ph = (h & 0xffff) as f32 / 65536.0 * std::f32::consts::TAU;
    let ph2 = ((h >> 16) & 0xffff) as f32 / 65536.0 * std::f32::consts::TAU;
    // Slow breathing, a faster lick and a quick crackle.
    let slow = (t * 1.7 + ph).sin() * 0.5 + (t * 2.9 + ph2).sin() * 0.5;
    let lick = (t * 7.3 + ph2).sin() * (t * 4.1 + ph).sin();
    let crackle = ((t * 23.0 + ph).sin() * (t * 31.0 + ph2).sin()).powi(3);
    let k = 1.0 + 0.09 * slow + 0.08 * lick + 0.1 * crackle;
    let wob = [
        ((t * 5.1 + ph).sin() + 0.5 * (t * 11.7 + ph2).sin()) * 3.0,
        ((t * 6.3 + ph2).sin() * 0.5 + 0.5) * 6.0,
        ((t * 4.7 + ph2).cos() + 0.5 * (t * 13.3 + ph).sin()) * 3.0,
    ];
    (k.clamp(0.6, 1.35), wob)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fires_are_warm() {
        assert_eq!(classify([1.0, 0.55, 0.2]), LightKind::Fire);
        assert_eq!(classify([1.0, 0.8, 0.5]), LightKind::Fire);
        assert_eq!(classify([0.5, 0.6, 0.9]), LightKind::Steady);
        assert_eq!(classify([0.8, 0.8, 0.8]), LightKind::Steady);
        assert_eq!(classify([0.0, 0.0, 0.0]), LightKind::Steady);
    }

    #[test]
    fn flicker_stays_in_range_and_differs_per_light() {
        let mut lo = f32::MAX;
        let mut hi = f32::MIN;
        let mut same = 0;
        for i in 0..600 {
            let t = i as f32 / 60.0;
            let (a, w) = flicker(LightKind::Fire, 0x10_0000, t);
            let (b, _) = flicker(LightKind::Fire, 0x10_0040, t);
            lo = lo.min(a);
            hi = hi.max(a);
            assert!(w.iter().all(|x| x.abs() <= 6.0));
            if (a - b).abs() < 1e-3 {
                same += 1;
            }
        }
        assert!(lo >= 0.6 && hi <= 1.35 && hi - lo > 0.2, "{lo}..{hi}");
        assert!(same < 30);
        assert_eq!(flicker(LightKind::Steady, 1, 3.0), (1.0, [0.0; 3]));
    }
}
