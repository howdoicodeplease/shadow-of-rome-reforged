//! The modern sky (F1 "Sky"): what each of the game's painted skies becomes.
//!
//! The game draws a sky as a level part of its own, a dome with a painted
//! picture on it. The modern sky is drawn by the same draw (so its depth, the
//! water's mirrored copy, anti-aliasing and motion all stay the game's), but
//! each pixel's colour comes from its direction alone: air, sun or moon,
//! stars, and clouds from a picture worked out beforehand
//! ([`crate::sky_bake`]). Layers the game draws in front of the dome (hills,
//! towns, ships) are other textures and stay.
//!
//! [`LOOKS`] says, by the painted picture's content id, how the new sky looks:
//! the same mood and time of day. Where the sun stands comes from the area's
//! own light ([`crate::rt::relight`]) when it has one, so shadows point away
//! from it. Colours are linear, 1 = white on screen.

use crate::rt::relight;
use crate::sky_bake::Clouds;

type Rgb = [f32; 3];

/// How one sky looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub clouds: Clouds,
    /// Straight up, and at the horizon.
    pub zenith: Rgb,
    pub horizon: Rgb,
    /// The air's own light round the sun or moon.
    pub glow: Rgb,
    /// What lights the clouds: the sun or moon, and the sky.
    pub sun: Rgb,
    pub sky: Rgb,
    /// Between which heights (degrees) the sun may stand, and the way to it
    /// (degrees from +x to +z) and height where the area does not say.
    pub height: [f32; 2],
    pub stands: [f32; 2],
    /// The sun is the moon: a face instead of a blinding disc, and stars this
    /// bright.
    pub moon: bool,
    pub stars: f32,
    /// How bright the disc is, in `sun`s, and its radius in degrees.
    pub disc: f32,
    pub radius: f32,
    /// How much of the horizon's colour hangs in front of what is low.
    pub haze: f32,
    /// How much more light than theirs the clouds round the sun or moon let
    /// through: beams breaking out of a dark sky.
    pub through: f32,
    /// How far the clouds drift ([`drift`]), in kilometres.
    pub drift: f32,
    /// How soon the horizon's colour gives way to the zenith's on the way up.
    pub fall: f32,
}

const DAY: Look = Look {
    clouds: Clouds { cover: 0.42, base: 1.2, top: 2.6, dense: 16.0, sheet: 0.0, size: 0.7, high: 0.18, seed: 7 },
    zenith: [0.0, 0.040, 0.24],
    horizon: [0.02, 0.30, 0.62],
    glow: [0.12, 0.24, 0.26],
    sun: [0.84, 0.80, 0.68],
    sky: [0.17, 0.29, 0.40],
    height: [25.0, 65.0],
    stands: [40.0, 45.0],
    moon: false,
    stars: 0.0,
    disc: 30.0,
    radius: 0.6,
    haze: 0.6,
    through: 0.0,
    drift: 1.2,
    fall: 3.2,
};

/// An evening of orange light, the sun low but still up.
const EVENING: Look = Look {
    clouds: Clouds { cover: 0.42, base: 2.2, top: 3.0, dense: 14.0, sheet: 0.35, size: 0.8, high: 0.8, seed: 3 },
    zenith: [0.30, 0.17, 0.115],
    horizon: [0.72, 0.33, 0.125],
    glow: [1.0, 0.47, 0.14],
    sun: [1.15, 0.56, 0.22],
    sky: [0.34, 0.165, 0.10],
    height: [8.0, 20.0],
    stands: [40.0, 13.0],
    disc: 22.0,
    radius: 0.8,
    ..DAY
};

/// Rome burning: the same hour, dark and red with smoke.
const BURNING: Look = Look {
    clouds: Clouds { cover: 0.55, base: 1.8, top: 2.8, dense: 15.0, sheet: 0.4, size: 0.9, high: 0.6, seed: 3 },
    zenith: [0.085, 0.036, 0.017],
    horizon: [0.30, 0.088, 0.020],
    glow: [0.55, 0.19, 0.045],
    sun: [0.50, 0.17, 0.048],
    sky: [0.105, 0.042, 0.022],
    ..EVENING
};

/// Pink and gold (the harbour's own tint makes it a deep orange), the sun nearly down.
const SUNSET: Look = Look {
    clouds: Clouds { cover: 0.38, base: 2.4, top: 3.1, dense: 12.0, sheet: 0.45, size: 0.9, high: 1.0, seed: 12 },
    zenith: [0.40, 0.13, 0.085],
    horizon: [0.85, 0.36, 0.16],
    glow: [2.60, 1.75, 0.45],
    sun: [1.2, 0.60, 0.33],
    sky: [0.42, 0.225, 0.235],
    height: [5.0, 11.0],
    stands: [40.0, 8.0],
    ..EVENING
};

/// The last light: dark overhead, a band of yellow over the sea.
const DUSK: Look = Look {
    clouds: Clouds { cover: 0.36, base: 1.6, top: 2.4, dense: 18.0, sheet: 0.25, size: 0.7, high: 0.6, seed: 21 },
    zenith: [0.020, 0.019, 0.030],
    horizon: [0.46, 0.29, 0.060],
    glow: [0.95, 0.56, 0.080],
    sun: [0.10, 0.070, 0.050],
    sky: [0.016, 0.015, 0.021],
    height: [2.0, 5.0],
    stands: [-76.0, 3.0],
    stars: 0.10,
    fall: 8.0,
    ..EVENING
};

const OVERCAST: Look = Look {
    clouds: Clouds { cover: 0.66, base: 1.0, top: 2.2, dense: 13.0, sheet: 0.35, size: 1.0, high: 0.3, seed: 5 },
    zenith: [0.10, 0.20, 0.36],
    horizon: [0.40, 0.45, 0.50],
    glow: [0.35, 0.34, 0.31],
    sun: [0.72, 0.71, 0.68],
    sky: [0.24, 0.28, 0.34],
    height: [30.0, 60.0],
    stands: [40.0, 42.0],
    ..DAY
};

/// White cloud with blue between.
const BRIGHT: Look = Look {
    clouds: Clouds { cover: 0.56, dense: 11.0, ..OVERCAST.clouds },
    zenith: [0.08, 0.20, 0.42],
    horizon: [0.46, 0.54, 0.62],
    sun: [1.00, 0.98, 0.94],
    sky: [0.36, 0.42, 0.50],
    ..OVERCAST
};

const STORM: Look = Look {
    clouds: Clouds { cover: 0.70, base: 0.9, top: 2.2, dense: 17.0, sheet: 0.35, size: 1.0, high: 0.0, seed: 5 },
    zenith: [0.10, 0.13, 0.15],
    horizon: [0.17, 0.205, 0.215],
    glow: [0.2, 0.2, 0.2],
    sun: [0.42, 0.44, 0.44],
    sky: [0.050, 0.075, 0.092],
    ..OVERCAST
};

/// Moonlight through broken cloud.
const NIGHT: Look = Look {
    clouds: Clouds { cover: 0.55, base: 1.4, top: 2.4, dense: 12.0, sheet: 0.3, size: 0.8, high: 0.5, seed: 9 },
    zenith: [0.0010, 0.0018, 0.0042],
    horizon: [0.0034, 0.0048, 0.0080],
    glow: [0.040, 0.045, 0.051],
    sun: [0.062, 0.068, 0.077],
    sky: [0.0018, 0.0027, 0.0045],
    height: [16.0, 50.0],
    stands: [40.0, 27.0],
    moon: true,
    stars: 1.0,
    disc: 10.0,
    radius: 0.95,
    haze: 0.6,
    through: 0.0,
    drift: 1.2,
    fall: 3.2,
};

/// The night Caesar dies: heavy cloud from end to end, and the moon in the one
/// gap there is. It hardly drifts, so that the gap stays with the moon.
const MOURNING: Look = Look {
    clouds: Clouds { cover: 0.72, base: 1.0, top: 2.3, dense: 14.0, sheet: 0.3, size: 0.85, high: 0.0, seed: 25 },
    zenith: [0.0010, 0.0014, 0.0024],
    horizon: [0.0036, 0.0040, 0.0050],
    glow: [0.070, 0.074, 0.080],
    sun: [0.0125, 0.0128, 0.0135],
    sky: [0.0033, 0.0029, 0.0027],
    stands: [-110.0, 28.0],
    stars: 0.25,
    through: 5.0,
    disc: 110.0,
    drift: 0.15,
    ..NIGHT
};

/// A stormy night: cloud nearly everywhere, the moon behind it.
const WILD: Look = Look {
    clouds: Clouds { cover: 0.63, base: 1.0, top: 2.4, dense: 13.0, sheet: 0.4, size: 1.0, high: 0.2, seed: 14 },
    zenith: [0.0035, 0.0055, 0.0085],
    horizon: [0.0170, 0.0215, 0.0260],
    glow: [0.075, 0.082, 0.088],
    sun: [0.190, 0.210, 0.222],
    sky: [0.0045, 0.0062, 0.0085],
    ..NIGHT
};

/// A clear night full of stars.
const STARRY: Look = Look {
    clouds: Clouds { cover: 0.40, base: 1.5, top: 2.4, dense: 10.0, sheet: 0.15, size: 0.8, high: 0.35, seed: 17 },
    zenith: [0.0030, 0.0075, 0.0160],
    horizon: [0.0120, 0.0230, 0.0330],
    glow: [0.070, 0.080, 0.080],
    sun: [0.170, 0.180, 0.170],
    sky: [0.0080, 0.0130, 0.0180],
    // The game hangs a moon of its own in this one.
    disc: 0.0,
    height: [13.0, 13.0],
    stands: [-158.0, 13.0],
    stars: 1.6,
    ..NIGHT
};

/// A golden afternoon under tall cloud.
const MILD: Look = Look {
    clouds: Clouds { cover: 0.52, base: 1.2, top: 2.7, dense: 14.0, sheet: 0.1, size: 0.9, high: 0.35, seed: 27 },
    zenith: [0.055, 0.115, 0.185],
    horizon: [0.42, 0.50, 0.50],
    glow: [0.50, 0.45, 0.32],
    sun: [0.95, 0.84, 0.62],
    sky: [0.22, 0.25, 0.22],
    height: [18.0, 40.0],
    ..DAY
};

/// Hazy blue going to white, wisps of cloud.
const PALE: Look = Look {
    clouds: Clouds { cover: 0.27, base: 1.6, top: 2.3, dense: 9.0, sheet: 0.25, size: 0.7, high: 0.6, seed: 31 },
    zenith: [0.12, 0.25, 0.52],
    horizon: [0.74, 0.82, 0.90],
    glow: [0.35, 0.33, 0.28],
    sun: [0.84, 0.82, 0.76],
    sky: [0.38, 0.45, 0.54],
    ..DAY
};

/// Greenish blue, as over the town.
const TEAL: Look = Look {
    clouds: Clouds { cover: 0.40, base: 1.3, top: 2.5, dense: 13.0, sheet: 0.1, size: 0.8, high: 0.35, seed: 41 },
    zenith: [0.020, 0.110, 0.175],
    horizon: [0.16, 0.37, 0.43],
    glow: [0.28, 0.27, 0.20],
    sun: [0.82, 0.78, 0.64],
    sky: [0.18, 0.27, 0.29],
    ..DAY
};

/// Big grey clouds after rain, blue between them.
const BROKEN: Look = Look {
    clouds: Clouds { cover: 0.48, base: 0.9, top: 2.5, dense: 18.0, sheet: 0.15, size: 0.9, high: 0.2, seed: 52 },
    zenith: [0.010, 0.095, 0.170],
    horizon: [0.17, 0.33, 0.42],
    glow: [0.30, 0.30, 0.25],
    sun: [0.92, 0.89, 0.76],
    sky: [0.20, 0.25, 0.26],
    ..DAY
};

/// Violet overhead, fire along the horizon.
const VIOLET: Look = Look {
    clouds: Clouds { cover: 0.46, base: 2.4, top: 3.0, dense: 13.0, sheet: 0.6, size: 0.8, high: 0.9, seed: 63 },
    zenith: [0.070, 0.040, 0.120],
    horizon: [0.62, 0.23, 0.13],
    glow: [0.75, 0.34, 0.14],
    sun: [0.95, 0.40, 0.22],
    sky: [0.145, 0.070, 0.130],
    height: [3.0, 8.0],
    stands: [40.0, 5.0],
    ..EVENING
};

/// Rose clouds in a grey violet sky.
const ROSE: Look = Look {
    clouds: Clouds { cover: 0.50, base: 2.2, top: 3.0, dense: 13.0, sheet: 0.5, size: 0.9, high: 0.8, seed: 66 },
    zenith: [0.085, 0.052, 0.075],
    horizon: [0.55, 0.155, 0.095],
    glow: [0.80, 0.32, 0.17],
    sun: [0.85, 0.32, 0.21],
    sky: [0.17, 0.070, 0.075],
    stands: [57.0, 6.0],
    ..VIOLET
};

/// Dark heaps before a golden evening, blue above them.
const GOLDEN: Look = Look {
    clouds: Clouds { cover: 0.52, base: 1.5, top: 2.5, dense: 16.0, sheet: 0.35, size: 0.8, high: 0.9, seed: 81 },
    zenith: [0.060, 0.135, 0.270],
    horizon: [0.50, 0.27, 0.095],
    glow: [1.0, 0.58, 0.20],
    sun: [0.75, 0.50, 0.24],
    sky: [0.080, 0.095, 0.125],
    height: [6.0, 12.0],
    stands: [64.0, 8.0],
    ..EVENING
};

/// The same evening gone brown.
const UMBER: Look = Look {
    clouds: Clouds { cover: 0.70, base: 1.3, top: 2.1, dense: 9.0, sheet: 0.55, size: 0.95, high: 0.9, seed: 33 },
    zenith: [0.060, 0.034, 0.040],
    horizon: [0.25, 0.120, 0.082],
    glow: [0.55, 0.29, 0.14],
    sun: [0.66, 0.39, 0.25],
    sky: [0.078, 0.045, 0.046],
    ..GOLDEN
};

/// Steel grey clouds, bright gaps.
const STEEL: Look = Look {
    zenith: [0.22, 0.22, 0.22],
    horizon: [0.30, 0.30, 0.30],
    sun: [0.62, 0.62, 0.61],
    sky: [0.055, 0.056, 0.058],
    ..STORM
};

/// Slate blue between white and grey clouds.
const SLATE: Look = Look {
    clouds: Clouds { cover: 0.55, seed: 58, ..BROKEN.clouds },
    zenith: [0.050, 0.058, 0.145],
    horizon: [0.140, 0.150, 0.250],
    glow: [0.22, 0.21, 0.22],
    sun: [0.52, 0.51, 0.54],
    sky: [0.110, 0.112, 0.160],
    ..BROKEN
};

/// Nearly night under a storm: a pale band where the cloud ends.
const TEMPEST: Look = Look {
    clouds: Clouds { cover: 0.72, base: 0.9, top: 2.1, dense: 15.0, sheet: 0.5, size: 1.1, high: 0.0, seed: 93 },
    zenith: [0.010, 0.030, 0.045],
    horizon: [0.050, 0.105, 0.165],
    glow: [0.050, 0.075, 0.100],
    sun: [0.075, 0.110, 0.140],
    sky: [0.016, 0.036, 0.050],
    disc: 0.0,
    ..STORM
};

/// After sunset, before night: grey violet, no sun to be seen.
const GLOOM: Look = Look {
    clouds: Clouds { cover: 0.55, base: 1.6, top: 2.4, dense: 14.0, sheet: 0.4, size: 0.9, high: 0.4, seed: 70 },
    zenith: [0.026, 0.028, 0.050],
    horizon: [0.150, 0.140, 0.190],
    glow: [0.050, 0.045, 0.060],
    sun: [0.050, 0.046, 0.062],
    sky: [0.030, 0.031, 0.048],
    disc: 0.0,
    stars: 0.15,
    ..DUSK
};

/// Hardly a cloud: the sky full of stars.
const CLEAR_NIGHT: Look = Look {
    clouds: Clouds { cover: 0.14, ..STARRY.clouds },
    zenith: [0.0010, 0.0014, 0.0032],
    horizon: [0.0040, 0.0050, 0.0085],
    sun: [0.050, 0.055, 0.062],
    sky: [0.0020, 0.0028, 0.0045],
    ..NIGHT
};

/// A day with fewer, smaller clouds.
const FAIR: Look = Look { clouds: Clouds { cover: 0.31, size: 0.6, high: 0.35, seed: 19, ..DAY.clouds }, ..DAY };

/// Land painted into a sky's picture, kept in front of the modern sky.
/// Where in the picture (0 top, 1 bottom) it can begin, below where all of
/// it is land, and between the two what tells it from the sky: from `lo` to
/// `hi`, its brightness (negative: the darker the more it is land) or how
/// much redder than blue it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Land {
    pub from: f32,
    pub all: f32,
    pub lo: f32,
    pub hi: f32,
    pub warm: bool,
}

const LANDS: &[(u64, Land)] = &[
    // Trees and blue hills round the arenas.
    (0xd069_e3ad_335c_9061, Land { from: 0.92, all: 2.0, lo: -0.34, hi: -0.24, warm: false }),
    // The town's roofs.
    (0x3a19_033c_6444_d91c, Land { from: 0.825, all: 0.875, lo: -0.02, hi: 0.06, warm: true }),
    // Dark hills.
    (0xca9f_a25d_183c_d5c7, Land { from: 0.90, all: 0.95, lo: -0.42, hi: -0.32, warm: false }),
    // Black trees against the last light.
    (0x0d9d_2cc1_b994_010c, Land { from: 0.72, all: 2.0, lo: -0.09, hi: -0.05, warm: false }),
    // Black roofs against the sky.
    (0xe78a_2a5e_c715_853b, Land { from: 0.87, all: 0.985, lo: -0.12, hi: -0.06, warm: false }),
    (0x59f5_1be7_a7da_32ec, Land { from: 0.91, all: 0.985, lo: -0.10, hi: -0.05, warm: false }),
    (0xe732_d653_7d38_90e7, Land { from: 0.91, all: 0.985, lo: -0.10, hi: -0.05, warm: false }),
    (0x6c5e_769d_97b1_13a6, Land { from: 0.95, all: 0.975, lo: -0.06, hi: -0.03, warm: false }),
    // The sea.
    (0x8d09_ca76_c45f_9b5b, Land { from: 0.95, all: 0.957, lo: 1.0, hi: 2.0, warm: false }),
    (0xe6ac_166d_baff_01fc, Land { from: 0.95, all: 0.957, lo: 1.0, hi: 2.0, warm: false }),
];

/// The land in a painted sky's picture, as the draw that lays it over the
/// modern sky takes it (`stage.wgsl` `LAND`, its `lc`).
pub fn land(texture: u64) -> Option<[[f32; 4]; 4]> {
    let l = LANDS.iter().find(|l| l.0 == texture)?.1;
    Some([[l.from, l.all, l.lo, l.hi], [l.warm as u32 as f32, 0.0, 0.0, 0.0], [0.0; 4], [0.0; 4]])
}

/// The game's painted skies, by content id, and how much darker than 1 (or in
/// what colour) the game draws each by its dome's vertex colours.
const LOOKS: &[(u64, &Look, Rgb)] = &[
    (0xd069_e3ad_335c_9061, &DAY, [1.0, 1.0, 1.0]),
    (0xdb08_4f22_f52b_973a, &TEAL, [1.0, 1.0, 1.0]),
    (0x0cc4_f481_1269_c884, &FAIR, [1.0, 1.0, 1.0]),
    (0xfb2a_594f_fd88_c70c, &OVERCAST, [1.0, 1.0, 1.0]),
    (0x040c_243e_4b02_d0af, &BRIGHT, [1.0, 1.0, 1.0]),
    (0xe78a_2a5e_c715_853b, &STEEL, [1.0, 1.0, 1.0]),
    (0x0940_4a2d_3d85_a1c4, &ROSE, [1.0, 1.0, 1.0]),
    (0x59f5_1be7_a7da_32ec, &UMBER, [1.0, 1.0, 1.0]),
    (0xe732_d653_7d38_90e7, &GOLDEN, [1.0, 1.0, 1.0]),
    (0x004a_183e_179c_2550, &SLATE, [1.0, 1.0, 1.0]),
    (0x6c5e_769d_97b1_13a6, &TEMPEST, [0.85, 0.85, 0.85]),
    (0x4d6c_dec4_8dee_c726, &EVENING, [1.0, 1.0, 1.0]),
    (0x2583_f503_b3e5_2691, &DAY, [1.0, 1.0, 1.0]),
    (0xca9f_a25d_183c_d5c7, &DAY, [0.62, 0.62, 0.64]),
    (0xf300_a362_1ca2_eca0, &FAIR, [1.0, 1.0, 1.0]),
    (0x3fdc_1c8e_b92a_ee7e, &FAIR, [1.0, 1.0, 1.0]),
    (0xaace_7d5d_860d_45e2, &FAIR, [1.0, 1.0, 1.0]),
    (0x3be6_e620_abb7_5138, &MILD, [1.0, 1.0, 1.0]),
    (0x44cc_d446_2727_64ce, &PALE, [1.0, 1.0, 1.0]),
    (0x5131_bd53_4ced_7375, &PALE, [1.0, 1.0, 1.0]),
    (0xf960_0dae_808e_c788, &FAIR, [1.0, 1.0, 1.0]),
    (0x3a19_033c_6444_d91c, &TEAL, [1.0, 1.0, 1.0]),
    (0x3b5a_c7c2_2af9_bec1, &BROKEN, [1.0, 1.0, 1.0]),
    (0x8b7b_f488_985c_f289, &VIOLET, [1.0, 1.0, 1.0]),
    (0x0d9d_2cc1_b994_010c, &GLOOM, [0.75, 0.75, 0.75]),
    (0x2a79_de8d_7f05_1bb9, &EVENING, [1.0, 1.0, 1.0]),
    (0xa1d8_7e32_9f84_c645, &EVENING, [1.0, 1.0, 1.0]),
    (0xa701_631b_8697_fb30, &BURNING, [0.82, 0.93, 0.97]),
    (0xe6ac_166d_baff_01fc, &DUSK, [0.80, 0.62, 0.60]),
    (0x4f09_af0e_fa44_8f4c, &NIGHT, [0.70, 0.72, 0.85]),
    (0x4c9b_924c_8929_1556, &CLEAR_NIGHT, [0.90, 0.90, 0.90]),
    (0x6a49_43fd_af3b_1162, &EVENING, [1.0, 1.0, 1.0]),
    (0x8137_860d_051e_fbd9, &BURNING, [1.0, 1.0, 1.0]),
    (0x90f2_58da_0f21_52a5, &SUNSET, [0.72, 0.55, 0.44]),
    (0x8d09_ca76_c45f_9b5b, &DUSK, [0.80, 0.62, 0.60]),
    (0x4e79_df3b_8826_0e9d, &OVERCAST, [1.0, 1.0, 1.0]),
    (0x5a27_1c5a_4820_8a72, &STORM, [0.86, 0.86, 0.86]),
    (0xa7d8_8738_8204_b0a9, &WILD, [1.0, 1.0, 1.0]),
    (0x6bcc_670b_f6f5_3045, &WILD, [0.62, 0.62, 0.65]),
    (0xf797_8c79_2cd5_6601, &NIGHT, [1.0, 1.0, 1.0]),
    (0x5bb0_e7fc_25e5_7151, &NIGHT, [1.0, 1.0, 1.0]),
    (0x3dbc_89ef_0d8e_17b1, &MOURNING, [1.0, 1.0, 1.0]),
    (0xfa07_4026_b852_4eb5, &MOURNING, [1.0, 1.0, 1.0]),
    (0xf7fe_0bf6_c664_4092, &STARRY, [0.62, 0.63, 0.63]),
];

/// The look for a painted sky's texture, and its tint.
pub fn look(texture: u64) -> Option<(&'static Look, Rgb)> {
    LOOKS.iter().find(|l| l.0 == texture).map(|l| (l.1, l.2))
}

/// The sun's height as the clouds are worked out for it: in 64ths of its
/// sine, so that areas with nearly the same sun share a picture.
pub fn height_step(up: f32) -> i32 {
    (up * 64.0).round().clamp(1.0, 63.0) as i32
}

/// The unit direction to the sun (or moon) of `look` in `area`; y is up.
pub fn to_sun(look: &Look, area: u16) -> [f32; 3] {
    let own = relight::find(area).filter(|a| a.sun.iter().sum::<f32>() > 0.0 && a.to_sun[1] > 0.0).map(|a| a.to_sun);
    let (way, up) = match own {
        Some(d) if d[0].hypot(d[2]) > 1e-3 => (d[2].atan2(d[0]), d[1].clamp(-1.0, 1.0).asin()),
        _ => (look.stands[0].to_radians(), look.stands[1].to_radians()),
    };
    let up = up.clamp(look.height[0].to_radians(), look.height[1].to_radians());
    // The height the clouds were lit for.
    let y = height_step(up.sin()) as f32 / 64.0;
    let flat = (1.0 - y * y).sqrt();
    [way.cos() * flat, y, way.sin() * flat]
}

/// The clouds drift there and back in so many seconds, a look's `drift` either
/// side of where they were worked out: some 6 metres a second for minutes on
/// end, too slow a turn to notice. Much further off the picture's own view of
/// them would no longer fit.
const THERE_AND_BACK: f64 = 1200.0;

/// How far the clouds have drifted at `time` (seconds), in `drift`s.
fn drift(time: f64) -> f32 {
    ((time / THERE_AND_BACK).fract() * std::f64::consts::TAU).sin() as f32
}

/// Everything the shader needs, as the draw's spare light matrices carry it
/// (`stage.wgsl` `modern_sky`): `lc`, `lv`. `time`: seconds.
pub fn params(look: &Look, tint: Rgb, area: u16, time: f64) -> ([[f32; 4]; 4], [[f32; 4]; 4]) {
    let s = to_sun(look, area);
    // The game's tint is on what is shown, these colours are linear.
    let tint = tint.map(|t| t.powf(2.2));
    let with = |c: Rgb, w: f32| [c[0] * tint[0], c[1] * tint[1], c[2] * tint[2], w];
    // The layer drifts as one, at the height most of it is seen at.
    let height = look.clouds.base + 0.35 * (look.clouds.top - look.clouds.base);
    (
        [
            with(look.zenith, drift(time) * look.drift),
            with(look.horizon, height),
            with(look.sun, look.radius.to_radians()),
            with(look.sky, look.moon as u32 as f32),
        ],
        [
            with(look.glow, look.stars),
            [s[0], s[1], s[2], look.haze],
            [look.disc, time.rem_euclid(3600.0) as f32, look.through, look.fall],
            [0.0; 4],
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clouds_drift_without_a_jump() {
        let step = 1.0 / 30.0;
        let mut last = drift(0.0);
        for i in 1..(THERE_AND_BACK * 2.5 / step) as usize {
            let now = drift(i as f64 * step);
            // Never faster than 8 metres a second.
            assert!(((now - last) * DAY.drift).abs() < 0.008 * step as f32 + 1e-6);
            last = now;
        }
    }

    #[test]
    fn the_sun_stands_where_the_look_allows() {
        for (_, l, _) in LOOKS {
            for area in [0u16, 0x70, 0x30, 0xa0, 0xcf] {
                let s = to_sun(l, area);
                assert!((s.iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 1e-4);
                let up = s[1].asin().to_degrees();
                assert!(up > l.height[0] - 1.0 && up < l.height[1] + 1.0, "{up}");
            }
        }
    }

    #[test]
    fn each_painted_sky_has_one_look() {
        for (i, (id, ..)) in LOOKS.iter().enumerate() {
            assert!(LOOKS[..i].iter().all(|l| l.0 != *id), "{id:x}");
        }
    }
}
