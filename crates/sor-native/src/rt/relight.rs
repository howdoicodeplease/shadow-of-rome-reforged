//! Real lights in place of the PS2's stored light (`rt::game`).
//!
//! The levels keep their light as a brightness and colour on every vertex,
//! the artists' shadows included: the bars of the cell gate are painted on
//! its floor that way. With ray tracing on, an area listed here ([`AREAS`])
//! drops that light and is lit from sources fixed in the world: the sun,
//! the sky through its windows, its lamps. Traced shadows and bounce light
//! do the rest, in ray tracing and in path tracing alike.
//!
//! Every light is where the room shows or implies one. `what` says which,
//! so the list can be checked and extended area by area. Areas not listed,
//! and every area with ray tracing off, keep the game's own light.
//!
//! Light colours are linear radiance scaled as everywhere in the tracer: a
//! white surface facing the light reflects that colour.
//!
//! The areas set up by hand are below; the rest come from
//! `relight_areas.txt`, written by `tools/relight-fit`: it takes a level's
//! shape, its stored light and the game's own light list, and works out
//! which sun, sky, fires and lamps would light it like that.
//!
//! `SOR_RT_RELIGHT_FILE` reads that list from another file while tuning.
//! `SOR_RT_RELIGHT=0` keeps the stored light; `SOR_RT_RELIGHT_TUNE`
//! (`sun=,win=,lamp=,amb=,gain=`) scales the terms while tuning.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use bytemuck::{Pod, Zeroable};

use super::{RtLight, RtLightKind};

/// An opening that daylight comes through, as a glowing panel.
#[derive(Debug, Clone, Copy)]
pub struct Window {
    pub what: &'static str,
    pub center: [f32; 3],
    /// Horizontal unit direction the light goes into the room.
    pub facing: [f32; 3],
    /// Half its width and height, world units.
    pub half: [f32; 2],
    /// Sky seen through it (linear radiance).
    pub sky: [f32; 3],
}

/// A light with a place in the level: a flame, or a lamp the room implies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamp {
    pub pos: [f32; 3],
    /// Where its light ends (`rt_lamp` in `rt_common.wgsl`).
    pub range: f32,
    /// Its size, for soft shadows.
    pub radius: f32,
    pub color: [f32; 3],
    /// Flickers.
    pub fire: bool,
}

/// One area's real lights.
#[derive(Debug, Clone, Copy)]
pub struct AreaLight {
    /// The game's area number.
    pub area: u16,
    pub name: &'static str,
    /// The inside of the level. Rays end at its faces: what lies outside is
    /// a painted backdrop, which would block the sun.
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    /// Faces of the box that are open sky: 1 -x, 2 +x, 4 -y, 8 +y, 16 -z,
    /// 32 +z.
    pub open: u32,
    /// Sky colour seen past those faces (reflections; the light itself
    /// comes from `windows`).
    pub sky: [f32; 3],
    /// Unit direction to the sun, and its light.
    pub to_sun: [f32; 3],
    pub sun: [f32; 3],
    pub windows: &'static [Window],
    pub lamps: &'static [Lamp],
    /// Textures of see-through layers the game paints shadows with; not
    /// drawn where the light is real (the game's texture ids).
    pub painted: &'static [u64],
    /// Textures that glow by themselves (bright window panes): drawn as the
    /// game draws them. The light they give is in `windows` and `lamps`.
    pub glow: &'static [u64],
    /// Textures where only the evenly and brightly lit faces do (a pane in one
    /// texture with a candle and a wall).
    pub panes: &'static [u64],
    /// The level's stored light also paints it (red boards from one grey
    /// texture): its hue belongs to the surface.
    pub paint: bool,
    /// What the light that bounced more often than is traced adds.
    pub ambient: [f32; 3],
    /// Under the open sky: a ray that leaves the level sees `sky`, and every
    /// surface is lit by the share of it that it sees. Else light comes in
    /// through `windows` only.
    pub outdoors: bool,
    /// How much lighter the characters' textures are taken to be: the game
    /// draws them darker than its levels' and lights them harder.
    pub characters: f32,
    /// Exposure of the lit picture.
    pub gain: f32,
}

const CORRIDOR_SKY: [f32; 3] = [10.0, 10.8, 12.0];

/// The corridor's windows are alike: 60 x 80, 200 apart, in its far wall.
const fn corridor_window(x: f32) -> Window {
    Window { what: "high window in the corridor's outer wall", center: [x, 320.0, 958.0], facing: [0.0, 0.0, -1.0], half: [31.0, 40.0], sky: CORRIDOR_SKY }
}

/// Areas lit by real lights. The windows a room gets most from come first
/// (path tracing gives the first its own shadow ray in every pixel, so put
/// the smallest there: its shadows are the sharpest; with fast shadows the first twelve are the cheapest to trace).
pub const AREAS: &[AreaLight] = &[
    AreaLight {
        area: 0x70,
        name: "City Arena cell",
        lo: [-600.0, -800.0, -3520.0],
        hi: [1850.0, 520.0, 985.0],
        open: 32,
        sky: CORRIDOR_SKY,
        // Low enough to come through the corridor windows and the gate onto the
        // cell floor, where the game's painted bar shadows lie.
        to_sun: [0.0998, 0.5438, 0.8332],
        sun: [1.7, 1.5, 1.15],
        windows: &[
            // Added: the sky's bright patch near the sun, small enough to draw
            // the gate's bars across the floor as the painted shadows did.
            Window { what: "bright sky by the sun, in the window facing the gate", center: [650.0, 322.0, 955.0], facing: [0.0, 0.0, -1.0], half: [3.0, 3.0], sky: [4900.0, 4500.0, 3750.0] },
            Window {
                what: "daylight up the passage to the arena, behind the arch",
                center: [225.0, 130.0, -420.0],
                facing: [0.0, 0.0, 1.0],
                half: [120.0, 120.0],
                sky: [9.0, 8.8, 8.1],
            },
            corridor_window(650.0),
            corridor_window(850.0),
            corridor_window(450.0),
            corridor_window(1050.0),
            corridor_window(250.0),
            corridor_window(1250.0),
            corridor_window(50.0),
            corridor_window(1450.0),
            corridor_window(-150.0),
        ],
        lamps: &[],
        // The gate's bars, painted on the floor in front of it.
        painted: &[0xf0b8_9785_dd4f_8d24],
        glow: &[],
        panes: &[],
        paint: false,
        ambient: [0.060, 0.060, 0.064],
        outdoors: false,
        characters: 3.0,
        gain: 4.6,
    },
    AreaLight {
        area: 0x71,
        name: "City Arena",
        lo: [-6000.0, -400.0, -11000.0],
        hi: [9000.0, 6000.0, 3000.0],
        open: 63,
        outdoors: true,
        // The game's own sun of the area (its light file), and its sky.
        to_sun: [0.5000, 0.8125, 0.2997],
        sun: [2.05, 1.94, 1.72],
        sky: [0.27, 0.295, 0.345],
        windows: &[],
        lamps: &[],
        painted: &[],
        glow: &[],
        panes: &[],
        paint: false,
        ambient: [0.05, 0.05, 0.05],
        characters: 3.0,
        gain: 1.0,
    },
    AreaLight {
        area: 0xa2,
        name: "Rome, the forum",
        lo: [-9000.0, -400.0, -9000.0],
        hi: [9000.0, 6000.0, 12000.0],
        open: 63,
        outdoors: true,
        to_sun: [-0.4051, 0.8438, -0.3521],
        sun: [1.42, 1.37, 1.26],
        sky: [0.36, 0.38, 0.43],
        windows: &[],
        lamps: &[],
        painted: &[],
        glow: &[],
        panes: &[],
        paint: false,
        ambient: [0.05, 0.05, 0.055],
        characters: 3.0,
        gain: 1.0,
    },
];

/// Every relit area's brightness at once: below 1 gloomier, above 1 brighter
/// (`gain=` in `SOR_RT_RELIGHT_TUNE` to try one).
pub const BRIGHTNESS: f32 = 1.0;

/// Most lights in a frame record (`RtFrame.lights`).
pub const FRAME_LIGHTS: usize = 16;

/// A lamp this near to the camera counts as if the camera were at it.
const LAMP_NEAR: f32 = 600.0;

static ACTIVE: AtomicBool = AtomicBool::new(false);

/// The level drawn now is lit by real lights: the raster passes leave out
/// their own guesses at light on it (set while the tracer runs).
pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

pub fn set_active(on: bool) {
    ACTIVE.store(on, Ordering::Relaxed);
}

/// Whether texture `id` is a painted shadow that real light replaces now.
pub fn painted_shadow(id: u64) -> bool {
    active() && AREAS.iter().any(|a| a.painted.contains(&id))
}

/// The real lights of `area`, when it has them.
pub fn find(area: u16) -> Option<AreaLight> {
    static OFF: OnceLock<bool> = OnceLock::new();
    if *OFF.get_or_init(|| std::env::var("SOR_RT_RELIGHT").is_ok_and(|v| matches!(v.trim(), "0" | "off"))) {
        return None;
    }
    AREAS.iter().chain(listed()).find(|a| a.area == area).copied()
}

/// The areas of `relight_areas.txt`.
fn listed() -> &'static [AreaLight] {
    static LIST: OnceLock<Vec<AreaLight>> = OnceLock::new();
    LIST.get_or_init(|| {
        let other = std::env::var("SOR_RT_RELIGHT_FILE").ok().and_then(|f| std::fs::read_to_string(f).ok());
        parse(other.as_deref().unwrap_or(include_str!("relight_areas.txt")))
    })
}

/// One area per `area` line (hex number, name), then its `box` (low and
/// high corner), `sky`, `sun` (direction to it, colour), `ambient`, `gain`,
/// `glow` and `panes` (texture ids, hex), `paint 1` and any number of `fire`
/// and `lamp` lines (place, range, radius, colour).
/// `like NEW OLD`: area NEW is the same place as OLD, with the same light.
/// The process keeps the list for good, so the lamps are leaked.
fn parse(text: &str) -> Vec<AreaLight> {
    let mut out: Vec<(AreaLight, Vec<Lamp>)> = Vec::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some((key, rest)) = line.split_once(' ') else { continue };
        if key == "area" {
            let (no, name) = rest.split_once(' ').unwrap_or((rest, ""));
            let Ok(area) = u16::from_str_radix(no, 16) else { continue };
            let name: &'static str = Box::leak(name.trim().to_string().into_boxed_str());
            out.push((AreaLight { area, name, ..NO_LIGHT }, Vec::new()));
            continue;
        }
        if key == "like" {
            // The same place, lit the same: "like NEW OLD".
            let mut n = rest.split_whitespace().filter_map(|w| u16::from_str_radix(w, 16).ok());
            let (Some(new), Some(old)) = (n.next(), n.next()) else { continue };
            let hand = AREAS.iter().find(|a| a.area == old).map(|a| (*a, Vec::new()));
            if let Some((a, l)) = hand.or_else(|| out.iter().find(|a| a.0.area == old).cloned()) {
                out.push((AreaLight { area: new, ..a }, l));
            }
            continue;
        }
        let Some((a, lamps)) = out.last_mut() else { continue };
        let v: Vec<f32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
        let at = |i: usize| [v[i], v[i + 1], v[i + 2]];
        match (key, v.len()) {
            ("box", 6) => (a.lo, a.hi) = (at(0), at(3)),
            ("sky", 3) => a.sky = at(0),
            ("sun", 6) => {
                a.to_sun = crate::pbr::normalize(at(0));
                a.sun = at(3);
            }
            ("glow", _) => a.glow = Box::leak(rest.split_whitespace().filter_map(|w| u64::from_str_radix(w, 16).ok()).collect()),
            ("panes", _) => a.panes = Box::leak(rest.split_whitespace().filter_map(|w| u64::from_str_radix(w, 16).ok()).collect()),
            ("paint", _) => a.paint = rest == "1",
            ("ambient", 3) => a.ambient = at(0),
            ("gain", 1) => a.gain = v[0],
            ("fire" | "lamp", 8) => lamps.push(Lamp { pos: at(0), range: v[3], radius: v[4], color: at(5), fire: key == "fire" }),
            _ => {}
        }
    }
    out.into_iter()
        .map(|(mut a, lamps)| {
            a.lamps = Box::leak(lamps.into_boxed_slice());
            a
        })
        .collect()
}

/// An area of the list before its lines are read.
const NO_LIGHT: AreaLight = AreaLight {
    area: 0,
    name: "",
    lo: [0.0; 3],
    hi: [0.0; 3],
    open: 63,
    sky: [0.0; 3],
    to_sun: [0.0, 1.0, 0.0],
    sun: [0.0; 3],
    windows: &[],
    lamps: &[],
    painted: &[],
    glow: &[],
    panes: &[],
    paint: false,
    ambient: [0.0; 3],
    outdoors: true,
    characters: 3.0,
    gain: 1.0,
};

#[derive(Clone, Copy)]
struct Tune {
    sun: f32,
    win: f32,
    lamp: f32,
    amb: f32,
    gain: f32,
}

fn tune() -> Tune {
    static T: OnceLock<Tune> = OnceLock::new();
    *T.get_or_init(|| {
        let mut t = Tune { sun: 1.0, win: 1.0, lamp: 1.0, amb: 1.0, gain: 1.0 };
        for kv in std::env::var("SOR_RT_RELIGHT_TUNE").unwrap_or_default().split(',') {
            let Some((k, v)) = kv.split_once('=') else { continue };
            let Ok(v) = v.trim().parse::<f32>() else { continue };
            match k.trim() {
                "sun" => t.sun = v,
                "win" => t.win = v,
                "lamp" => t.lamp = v,
                "amb" => t.amb = v,
                "gain" => t.gain = v,
                _ => {}
            }
        }
        t
    })
}

impl AreaLight {
    /// The sun, then the windows, then the lamps nearest to `eye` (`more`
    /// too), as many as a frame has room for. Which ones depends on where
    /// the camera is, never on where it looks, and the last ones fade out,
    /// so none pops in on the way there. `flicker`: a flame's strength and
    /// wobble now, by its number.
    pub fn lights(&self, eye: [f32; 3], more: &[Lamp], flicker: impl Fn(u32) -> (f32, [f32; 3])) -> Vec<RtLight> {
        let t = tune();
        let mut v = vec![RtLight {
            kind: RtLightKind::Directional { to_light: self.to_sun, angular_radius: 0.006 },
            color: self.sun.map(|c| c * t.sun),
        }];
        v.extend(self.windows.iter().map(|w| RtLight {
            kind: RtLightKind::Window {
                position: w.center,
                facing: w.facing,
                radius: (4.0 * w.half[0] * w.half[1] / std::f32::consts::PI).sqrt(),
            },
            color: w.sky.map(|c| c * t.win),
        }));
        // By how much light they give around the camera.
        let mut near: Vec<(f32, usize, &Lamp)> = (self.lamps.iter().chain(more).enumerate())
            .map(|(i, l)| {
                let d = (0..3).map(|k| (l.pos[k] - eye[k]).powi(2)).sum::<f32>().sqrt();
                let x = (d - LAMP_NEAR).max(0.0) / l.range.max(1.0);
                // `rt_lamp`, but never quite nothing.
                let fall = (1.0 - x * x).max(0.0).powi(2) / (1.0 + 25.0 * x * x) + 1e-4 / (1.0 + x * x);
                ((l.color[0] + l.color[1] + l.color[2]) * fall, i, l)
            })
            .collect();
        near.sort_by(|a, b| b.0.total_cmp(&a.0));
        let room = FRAME_LIGHTS - v.len().min(FRAME_LIGHTS);
        let cut = near.get(room).map_or(0.0, |l| l.0);
        for &(s, i, l) in near.iter().take(room) {
            // Those hardly stronger than the first one left out fade.
            let fade = if cut > 0.0 { ((s / cut - 1.0) / 0.5).clamp(0.0, 1.0) } else { 1.0 };
            let (k, wob) = if l.fire { flicker(i as u32) } else { (1.0, [0.0; 3]) };
            // Embers glow redder when the flame drops.
            let ember = (1.0 - k).max(0.0) * 0.6;
            let c = l.color.map(|c| c * k * fade * t.lamp);
            v.push(RtLight {
                kind: RtLightKind::Point { position: std::array::from_fn(|a| l.pos[a] + wob[a]), range: l.range, radius: l.radius },
                color: [c[0], c[1] * (1.0 - ember * 0.5), c[2] * (1.0 - ember)],
            });
        }
        v
    }

    pub fn gain(&self) -> f32 {
        self.gain * BRIGHTNESS * tune().gain
    }

    pub(super) fn gpu(&self) -> GpuRoom {
        let t = tune();
        GpuRoom {
            lo: [self.lo[0], self.lo[1], self.lo[2], if self.outdoors { 2.0 } else { 1.0 }],
            hi: [self.hi[0], self.hi[1], self.hi[2], self.open as f32],
            sky: [self.sky[0] * t.win, self.sky[1] * t.win, self.sky[2] * t.win, self.gain()],
            ambient: [self.ambient[0] * t.amb, self.ambient[1] * t.amb, self.ambient[2] * t.amb, 0.0],
        }
    }
}

/// The end of `RtFrame` (`rt_common.wgsl`); all zero: no real lights here.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(super) struct GpuRoom {
    pub lo: [f32; 4],
    pub hi: [f32; 4],
    pub sky: [f32; 4],
    pub ambient: [f32; 4],
}

/// How a window goes into an `RtLight` record: `pos_dir.w` = 1000 + radius,
/// `color.w` = the heading it faces.
pub(super) fn window_words(facing: [f32; 3], radius: f32) -> (f32, f32) {
    (1000.0 + radius, facing[0].atan2(facing[2]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lights_are_inside_their_area_and_fit_a_frame() {
        for a in AREAS {
            assert!(a.windows.len() < FRAME_LIGHTS, "{}", a.name);
            let len = a.to_sun.iter().map(|c| c * c).sum::<f32>().sqrt();
            assert!((len - 1.0).abs() < 1e-3, "{}: sun direction", a.name);
            for w in a.windows {
                assert!((0..3).all(|k| w.center[k] > a.lo[k] && w.center[k] < a.hi[k]), "{}: {}", a.name, w.what);
                assert!(w.facing[1] == 0.0 && (w.facing[0].hypot(w.facing[2]) - 1.0).abs() < 1e-3, "{}: {}", a.name, w.what);
            }
        }
        assert!(find(0x0).is_none());
    }

    #[test]
    fn the_list_reads_back() {
        let l = parse("area e9 Library # note\nbox -1 -2 -3 4 5 6\nsky 0 0 0\nfire 0 1 2 400 18 1 .8 .5\nlike ee e9\nlike 78 70\n");
        assert_eq!(l.len(), 3);
        assert_eq!((l[0].area, l[0].name, l[0].hi, l[0].lamps.len()), (0xe9, "Library", [4.0, 5.0, 6.0], 1));
        assert_eq!((l[1].area, l[1].lamps), (0xee, l[0].lamps));
        assert_eq!((l[2].area, l[2].windows.len()), (0x78, find(0x70).unwrap().windows.len()));
    }

    #[test]
    fn every_listed_area_is_complete() {
        for a in listed() {
            assert!((0..3).all(|k| a.lo[k] < a.hi[k]), "{:x}: box", a.area);
            assert!(!a.lamps.is_empty() || !a.windows.is_empty() || a.sun != [0.0; 3] || a.sky != [0.0; 3], "{:x}: no light", a.area);
            assert!(a.lamps.iter().all(|l| l.range > 0.0 && l.color.iter().all(|c| c.is_finite() && *c >= 0.0)), "{:x}: lamps", a.area);
        }
    }
}
