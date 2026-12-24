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
    /// The sun's radius seen from the ground (radians): how soft its shadows
    /// are. The moon's are softer: it stands in thin cloud.
    pub sun_size: f32,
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
    /// Textures of a painted sky that stands close to the level: drawn as the
    /// game draws it, and open sky to the rays.
    pub backdrop: &'static [u64],
    /// Textures of polished floors. The game has no reflections: it keeps a
    /// second, upside-down copy of the room under such a floor and draws the
    /// stone half see-through over it. Rays reflect in the floor itself, so
    /// it is drawn and traced as solid stone and the copy stays hidden.
    pub floors: &'static [u64],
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

/// Ground slabs that float over the ground below with no side face: area,
/// texture and how far (game units). Rays meet them that much lower, or the
/// strip one sees under their edge gets no light at all: a black line along
/// every path of the Senate's front garden.
const FLOATING: &[(u16, u64, f32)] = &[(0xe1, 0xef86_5ddc_60e5_9a6a, 5.3)];

/// How much lower rays meet the level's parts with `texture` in `area`.
pub fn sunk(area: u16, texture: u64) -> f32 {
    FLOATING.iter().find(|f| f.0 == area && f.1 == texture).map_or(0.0, |f| f.2)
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
        sun_size: SUN_SIZE,
        windows: &[
            // Added: the sky's bright patch near the sun, small enough to draw
            // the gate's bars across the floor as the painted shadows did.
            Window { what: "bright sky by the sun, in the window facing the gate", center: [650.0, 322.0, 955.0], facing: [0.0, 0.0, -1.0], half: [3.0, 3.0], sky: [4900.0, 4500.0, 3750.0] },
            Window {
                what: "daylight up the passage to the arena, behind the arch",
                center: [225.0, 130.0, -420.0],
                facing: [0.0, 0.0, 1.0],
                half: [120.0, 120.0],
                sky: [2.4, 2.35, 2.2],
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
        // The stairs down behind the doorway in the cell's side wall: no window
        // reaches them, and the doorway was a black hole. As dim as the game
        // had them.
        lamps: &[Lamp { pos: [-125.0, 120.0, 0.0], range: 500.0, radius: 20.0, color: [0.10, 0.10, 0.09], fire: false }],
        // The gate's bars, painted on the floor in front of it.
        painted: &[0xf0b8_9785_dd4f_8d24],
        glow: &[],
        panes: &[],
        backdrop: &[],
        floors: &[],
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
        sun_size: SUN_SIZE,
        sky: [0.27, 0.295, 0.345],
        windows: &[],
        lamps: &[],
        painted: &[],
        glow: &[],
        panes: &[],
        backdrop: &[],
        floors: &[],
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
        sun_size: SUN_SIZE,
        sky: [0.36, 0.38, 0.43],
        windows: &[],
        lamps: &[],
        painted: &[],
        glow: &[],
        panes: &[],
        backdrop: &[],
        floors: &[],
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
pub const FRAME_LIGHTS: usize = 32;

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

static NIGHT: AtomicBool = AtomicBool::new(false);

/// The level drawn now is moonlit: a dark picture is meant dark, so auto
/// exposure doesn't lift it.
pub fn night() -> bool {
    active() && NIGHT.load(Ordering::Relaxed)
}

pub fn set_night(on: bool) {
    NIGHT.store(on, Ordering::Relaxed);
}

/// Whether texture `id` is a painted shadow that real light replaces now.
pub fn painted_shadow(id: u64) -> bool {
    active() && AREAS.iter().any(|a| a.painted.contains(&id))
}

/// Whether texture `id` is a polished floor over an upside-down copy of the
/// room ([`AreaLight::floors`]) that is solid stone now.
pub fn solid_floor(id: u64) -> bool {
    active() && AREAS.iter().chain(listed()).any(|a| a.floors.contains(&id))
}

/// The real lights of `area`, when it has them.
pub fn find(area: u16) -> Option<AreaLight> {
    static OFF: OnceLock<bool> = OnceLock::new();
    if *OFF.get_or_init(|| std::env::var("SOR_RT_RELIGHT").is_ok_and(|v| matches!(v.trim(), "0" | "off"))) {
        return None;
    }
    AREAS.iter().chain(listed()).find(|a| a.area == area).copied()
}

static NEW: AtomicBool = AtomicBool::new(true);

/// F1 "Light sources": Visible lights a place only from what can be seen there
/// and everyone in it alike; Before is how it was until Dec 23 2026.
/// `SOR_RT_LIGHTS=new|before` overrides.
pub fn new_sources() -> bool {
    static ENV: OnceLock<Option<bool>> = OnceLock::new();
    ENV.get_or_init(|| match std::env::var("SOR_RT_LIGHTS").ok()?.trim() {
        "new" | "1" => Some(true),
        "before" | "0" => Some(false),
        _ => None,
    })
    .unwrap_or_else(|| NEW.load(Ordering::Relaxed))
}

pub fn set_new_sources(on: bool) {
    NEW.store(on, Ordering::Relaxed);
}

/// The areas of `relight_areas.txt`.
fn listed() -> &'static [AreaLight] {
    static LISTS: [OnceLock<Vec<AreaLight>>; 2] = [OnceLock::new(), OnceLock::new()];
    let new = new_sources();
    LISTS[usize::from(new)].get_or_init(|| {
        let other = std::env::var("SOR_RT_RELIGHT_FILE").ok().and_then(|f| std::fs::read_to_string(f).ok());
        parse(other.as_deref().unwrap_or(include_str!("relight_areas.txt")), new)
    })
}

/// One area per `area` line (hex number, name), then its `box` (low and
/// high corner), `sky`, `sun` or `moon` (direction to it, colour), `ambient`, `gain`,
/// `glow`, `panes` and `backdrop` (texture ids, hex), `paint 1` and any number
/// of `fire` and `lamp` lines (place, range, radius, colour) and `window` lines
/// (place, x and z of the way into the room, radius, colour).
/// `mirror`: height of a polished floor over an upside-down copy of the room,
/// then its texture ids; lamps under it lit only the copy and are left out.
/// `dim`: how much of the moon, the sky, the fires and the ambient the new
/// light sources keep; `old`: a lamp where nothing glows, which they leave
/// out. A line that starts with `new` or `old` counts only with those light
/// sources or only without them.
/// `like NEW OLD`: area NEW is the same place as OLD, with the same light.
/// The process keeps the list for good, so the lamps are leaked.
fn parse(text: &str, new_sources: bool) -> Vec<AreaLight> {
    let ids = |words: &str| -> &'static [u64] { Box::leak(words.split_whitespace().filter_map(|w| u64::from_str_radix(w, 16).ok()).collect()) };
    let mut out: Vec<(AreaLight, Vec<Lamp>, Vec<Window>)> = Vec::new();
    // Height of the area's `mirror` floor, once read.
    let mut under = f32::MIN;
    let mut dim = [1.0f32; 4];
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        // `new`/`old`: a line for one of the two settings only.
        let line = match line.split_once(' ') {
            Some(("new", l)) if new_sources => l,
            Some(("old", l)) if !new_sources => l,
            Some(("new" | "old", _)) => continue,
            _ => line,
        };
        let Some((key, rest)) = line.split_once(' ') else { continue };
        if key == "area" {
            let (no, name) = rest.split_once(' ').unwrap_or((rest, ""));
            let Ok(area) = u16::from_str_radix(no, 16) else { continue };
            let name: &'static str = Box::leak(name.trim().to_string().into_boxed_str());
            out.push((AreaLight { area, name, ..NO_LIGHT }, Vec::new(), Vec::new()));
            (under, dim) = (f32::MIN, [1.0; 4]);
            continue;
        }
        if key == "like" {
            // The same place, lit the same: "like NEW OLD".
            let mut n = rest.split_whitespace().filter_map(|w| u16::from_str_radix(w, 16).ok());
            let (Some(new), Some(old)) = (n.next(), n.next()) else { continue };
            let hand = AREAS.iter().find(|a| a.area == old).map(|a| (*a, Vec::new(), a.windows.to_vec()));
            if let Some((a, l, w)) = hand.or_else(|| out.iter().find(|a| a.0.area == old).cloned()) {
                out.push((AreaLight { area: new, ..a }, l, w));
            }
            continue;
        }
        let Some((a, lamps, windows)) = out.last_mut() else { continue };
        let v: Vec<f32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
        let at = |i: usize| [v[i], v[i + 1], v[i + 2]];
        match (key, v.len()) {
            ("box", 6) => (a.lo, a.hi) = (at(0), at(3)),
            ("dim", 4) if new_sources => {
                dim = [v[0], v[1], v[2], v[3]];
                a.ambient = a.ambient.map(|c| c * dim[3]);
            }
            ("sky", 3) => a.sky = at(0).map(|c| c * dim[1]),
            ("sun" | "moon", 6) => {
                a.to_sun = crate::pbr::normalize(at(0));
                a.sun = at(3).map(|c| c * dim[0]);
                a.sun_size = if key == "moon" { MOON_SIZE } else { SUN_SIZE };
            }
            ("glow", _) => a.glow = ids(rest),
            ("panes", _) => a.panes = ids(rest),
            ("backdrop", _) => a.backdrop = ids(rest),
            ("window", 9) => {
                let half = v[5] * std::f32::consts::PI.sqrt() / 2.0;
                windows.push(Window { what: "bright window", center: at(0), facing: crate::pbr::normalize([v[3], 0.0, v[4]]), half: [half; 2], sky: at(6) });
            }
            ("mirror", _) => {
                let (height, textures) = rest.split_once(' ').unwrap_or((rest, ""));
                a.floors = ids(textures);
                under = height.parse().unwrap_or(f32::MIN);
                lamps.retain(|l| l.pos[1] > under);
            }
            ("paint", _) => a.paint = rest == "1",
            ("ambient", 3) => a.ambient = at(0),
            ("gain", 1) => a.gain = v[0],
            ("fire" | "lamp", 8) if v[1] > under => {
                let k = if key == "fire" { dim[2] } else { 1.0 };
                lamps.push(Lamp { pos: at(0), range: v[3], radius: v[4], color: at(5).map(|c| c * k), fire: key == "fire" });
            }
            _ => {}
        }
    }
    out.into_iter()
        .map(|(mut a, lamps, windows)| {
            a.lamps = Box::leak(lamps.into_boxed_slice());
            a.windows = Box::leak(windows.into_boxed_slice());
            a
        })
        .collect()
}

/// [`AreaLight::sun_size`] of the two.
const SUN_SIZE: f32 = 0.006;
const MOON_SIZE: f32 = 0.022;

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
    sun_size: SUN_SIZE,
    windows: &[],
    lamps: &[],
    painted: &[],
    glow: &[],
    panes: &[],
    backdrop: &[],
    floors: &[],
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
    /// The sun, then the windows, then the lamps `picks` holds (`more`
    /// too: their numbers follow the area's own). `flicker`: a flame's
    /// strength and wobble now, by its number.
    /// `picks` `None`: every lamp.
    pub fn lights(&self, picks: Option<&LampPicks>, more: &[Lamp], flicker: impl Fn(u32) -> (f32, [f32; 3])) -> Vec<RtLight> {
        let t = tune();
        let mut v = vec![RtLight {
            kind: RtLightKind::Directional { to_light: self.to_sun, angular_radius: self.sun_size },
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
        for (i, l) in self.lamps.iter().chain(more).enumerate() {
            let Some(fade) = picks.map_or(Some(1.0), |p| p.weight(self.lamp_key(i, l))) else { continue };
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

    /// The lamps (`more` too) that matter most around `at`, as many as a
    /// frame has room for beside the sun and the windows, and how much of
    /// each: the last ones are dimmed, so walking there brings them in
    /// slowly.
    fn pick(&self, at: [f32; 3], more: &[Lamp]) -> Vec<(LampKey, f32)> {
        // By how much light they give around that place: there, and (less)
        // at points around it in the room, every way alike, so a small lamp
        // lighting the far end of a hall still gets a place. Never where
        // the camera looks: turning it changes nothing.
        // `SOR_RT_LAMP_PICK=eye`: at the camera only.
        let probes = self.probes(at);
        let room = self.room();
        let power = |l: &Lamp| l.color[0] + l.color[1] + l.color[2];
        let mut near: Vec<(f32, usize, &Lamp)> = (self.lamps.iter().chain(more).enumerate()).map(|(i, l)| (power(l) * lamp_at(l, at), i, l)).collect();
        near.sort_by(|a, b| b.0.total_cmp(&a.0));
        // The places left after the ones lighting the camera's own spot
        // go by the light around it.
        let own = if probes.len() > 1 { room * 5 / 8 } else { near.len() };
        if near.len() > own {
            let (_, rest) = near.split_at_mut(own);
            for e in rest.iter_mut() {
                e.0 = power(e.2) * probes.iter().map(|&(p, w)| w * lamp_at(e.2, p)).fold(0.0f32, f32::max);
            }
            rest.sort_by(|a, b| b.0.total_cmp(&a.0));
        }
        let cut = near.get(room).map_or(0.0, |l| l.0);
        (near.iter().take(room).enumerate())
            .map(|(n, &(s, i, l))| {
                // Those hardly stronger than the first one left out fade.
                let fade = if n < own && own < room { 1.0 } else if cut > 0.0 { ((s / cut - 1.0) / 0.5).clamp(0.0, 1.0) } else { 1.0 };
                (self.lamp_key(i, l), fade)
            })
            .collect()
    }

    /// The lamp with number `i` of the area's own, then of the others.
    fn lamp_key(&self, i: usize, l: &Lamp) -> LampKey {
        if i < self.lamps.len() { LampKey::Own(i) } else { LampKey::Other(l.pos.map(f32::to_bits)) }
    }

    /// Lamps a frame has room for.
    fn room(&self) -> usize {
        room_lights().saturating_sub(1 + self.windows.len())
    }

    /// Where [`Self::pick`] weighs the lamps (place, weight): `eye`,
    /// then points 1500 and 3000 units from it along the level's axes,
    /// kept inside the area's box.
    fn probes(&self, eye: [f32; 3]) -> Vec<([f32; 3], f32)> {
        let mut v = vec![(eye, 1.0)];
        if lamp_pick_eye() {
            return v;
        }
        for (r, w) in [(1500.0f32, 0.5f32), (3000.0, 0.25)] {
            for (dx, dz) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let p = [eye[0] + dx * r, eye[1], eye[2] + dz * r];
                let inside = (0..3).all(|k| p[k] >= self.lo[k].min(self.hi[k]) && p[k] <= self.hi[k].max(self.lo[k]));
                if inside || self.lo == self.hi {
                    v.push((p, w));
                }
            }
        }
        v
    }

    /// Lit by the moon.
    pub fn moonlit(&self) -> bool {
        self.sun_size == MOON_SIZE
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

/// Where the lamps are weighed from: the player the camera at `eye` follows
/// (a camera circling them must not change which lamps light the place),
/// else the camera (cutscenes). `up`: +1 where the level's up is +y.
/// `SOR_RT_LAMP_PICK=camera`: always the camera.
pub fn pick_place(eye: [f32; 3], players: &[[f32; 3]], up: f32) -> [f32; 3] {
    const FOLLOWS: f32 = 1200.0;
    let d = |p: &[f32; 3]| (0..3).map(|k| (p[k] - eye[k]).powi(2)).sum::<f32>();
    match players.iter().min_by(|a, b| d(a).total_cmp(&d(b))) {
        Some(p) if d(p) < FOLLOWS * FOLLOWS && !lamp_pick_camera() => [p[0], p[1] + 150.0 * up, p[2]],
        _ => eye,
    }
}

/// The lamps a relit area gives now, and how much of each. A lamp joins and
/// leaves over [`LAMP_EASE`] seconds, never from one picture to the next.
#[derive(Debug, Default)]
pub struct LampPicks {
    area: Option<u16>,
    at: [f32; 3],
    held: Vec<(LampKey, f32)>,
}

/// Which lamp: one of the area's own by its number (some stand in the same
/// place), one of the game's other fires by its place.
#[derive(Debug, Clone, Copy, PartialEq)]
enum LampKey {
    Own(usize),
    Other([u32; 3]),
}

const LAMP_EASE: f32 = 0.8;
/// A move further than this (world units) is a cut or a warp: the lamps of
/// the new place are there at once.
const LAMP_JUMP: f32 = 1000.0;

impl LampPicks {
    /// Moves on by `dt` seconds towards the lamps around `at`.
    pub fn step(&mut self, a: &AreaLight, at: [f32; 3], more: &[Lamp], dt: f32) {
        let want = a.pick(at, more);
        let jump = (0..3).map(|k| (at[k] - self.at[k]).powi(2)).sum::<f32>() > LAMP_JUMP * LAMP_JUMP;
        let new = self.area != Some(a.area) || jump;
        (self.area, self.at) = (Some(a.area), at);
        if new || lamp_pick_camera() {
            self.held = want;
            return;
        }
        let by = (dt / LAMP_EASE).clamp(0.0, 1.0);
        self.held.retain_mut(|(key, w)| {
            // One that went out (a fire of the game's) is gone at once.
            let there = match key {
                LampKey::Own(_) => true,
                LampKey::Other(p) => more.iter().any(|o| o.pos.map(f32::to_bits) == *p),
            };
            let goal = want.iter().find(|(o, _)| o == key).map_or(0.0, |o| o.1);
            *w += (goal - *w).clamp(-by, by);
            there && (*w > 0.0 || goal > 0.0)
        });
        for (key, goal) in want {
            // A full frame: the newcomers wait for one to fade out.
            if self.held.len() >= a.room() {
                break;
            }
            if goal > 0.0 && !self.held.iter().any(|h| h.0 == key) {
                self.held.push((key, goal.min(by)));
            }
        }
    }

    fn weight(&self, l: LampKey) -> Option<f32> {
        self.held.iter().find(|h| h.0 == l).map(|h| h.1)
    }
}

/// A lamp's light at `p`, as `rt_lamp` falls off (never quite nothing).
fn lamp_at(l: &Lamp, p: [f32; 3]) -> f32 {
    let d = (0..3).map(|k| (l.pos[k] - p[k]).powi(2)).sum::<f32>().sqrt();
    let x = (d - LAMP_NEAR).max(0.0) / l.range.max(1.0);
    (1.0 - x * x).max(0.0).powi(2) / (1.0 + 25.0 * x * x) + 1e-4 / (1.0 + x * x)
}

/// Most lights a relit room gives a frame. `SOR_RT_ROOM_LIGHTS=16` with
/// `SOR_RT_LAMP_PICK=eye` is how it was before, to time the difference.
fn room_lights() -> usize {
    static V: OnceLock<usize> = OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_RT_ROOM_LIGHTS").ok().and_then(|v| v.trim().parse().ok()).map_or(FRAME_LIGHTS, |n: usize| n.min(FRAME_LIGHTS)))
}

/// `SOR_RT_LAMP_PICK=camera`: lamps picked around the camera instead of the
/// player and switched at once (`=eye` does so too), as before.
fn lamp_pick_camera() -> bool {
    static V: OnceLock<bool> = OnceLock::new();
    *V.get_or_init(|| lamp_pick_eye() || std::env::var("SOR_RT_LAMP_PICK").is_ok_and(|v| v.trim() == "camera"))
}

/// `SOR_RT_LAMP_PICK=eye`: lamps weighed at one point only, as before.
fn lamp_pick_eye() -> bool {
    static V: OnceLock<bool> = OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_RT_LAMP_PICK").is_ok_and(|v| v.trim() == "eye"))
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

    /// The lamps' light at `p` (no walls), from the lights a frame gets.
    fn lamp_light(v: &[RtLight], p: [f32; 3]) -> f32 {
        v.iter()
            .map(|l| match l.kind {
                RtLightKind::Point { position, range, radius } => {
                    let c = l.color[0] + l.color[1] + l.color[2];
                    c * lamp_at(&Lamp { pos: position, range, radius, color: l.color, fire: false }, p)
                }
                _ => 0.0,
            })
            .sum()
    }

    /// The camera circling the player (a few metres) must not switch lamps:
    /// the light where the player stands, and around them, stays.
    #[test]
    fn a_circling_camera_keeps_the_light() {
        let mut bad = Vec::new();
        for area in 0..0x200u16 {
            let Some(a) = find(area) else { continue };
            if a.lamps.len() <= 16 {
                continue;
            }
            let (mut worst_step, mut worst_all) = (0.0f32, 0.0f32);
            // The player beside every lamp.
            for l in a.lamps.iter() {
                let pl = [l.pos[0] + 250.0, l.pos[1], l.pos[2] + 150.0];
                let spots = [[0.0, 0.0], [600.0, 0.0], [-600.0, 0.0], [0.0, 600.0], [0.0, -600.0], [1500.0, 0.0], [-1500.0, 0.0]].map(|d| [pl[0] + d[0], pl[1], pl[2] + d[1]]);
                let mut seen: Vec<Vec<f32>> = Vec::new();
                let mut picks = LampPicks::default();
                for deg in (0..360).step_by(3) {
                    let (s, c) = (deg as f32).to_radians().sin_cos();
                    let eye = [pl[0] + 400.0 * s, pl[1], pl[2] + 400.0 * c];
                    picks.step(&a, pick_place(eye, &[pl], 1.0), &[], 1.0 / 60.0);
                    let v = a.lights(Some(&picks), &[], |_| (1.0, [0.0; 3]));
                    seen.push(spots.iter().map(|&p| lamp_light(&v, p)).collect());
                }
                for k in 0..spots.len() {
                    let hi = seen.iter().map(|r| r[k]).fold(0.0f32, f32::max);
                    let lo = seen.iter().map(|r| r[k]).fold(f32::MAX, f32::min);
                    if hi < 0.02 {
                        continue;
                    }
                    worst_all = worst_all.max((hi - lo) / hi);
                    for w in seen.windows(2) {
                        worst_step = worst_step.max((w[0][k] - w[1][k]).abs() / hi);
                    }
                }
            }
            eprintln!("{area:03x} {} lamps {}: step {:.1}% circle {:.1}%", a.name, a.lamps.len(), worst_step * 100.0, worst_all * 100.0);
            if worst_step > 0.0 || worst_all > 0.0 {
                bad.push(area);
            }
        }
        assert!(bad.is_empty(), "{bad:x?}");
    }

    /// Walking past many lamps brings them in and out smoothly, and never
    /// more than a frame has room for.
    #[test]
    fn walking_eases_the_lamps() {
        for area in 0..0x200u16 {
            let Some(a) = find(area).filter(|a| a.lamps.len() > 16) else { continue };
            for w in a.lamps.windows(2) {
                let (from, to) = (w[0].pos, w[1].pos);
                let mut picks = LampPicks::default();
                let mut old: Option<Vec<(LampKey, f32)>> = None;
                let steps = ((0..3).map(|k| (to[k] - from[k]).powi(2)).sum::<f32>().sqrt() / 8.0) as u32 + 1;
                for i in 0..steps.min(600) {
                    let f = i as f32 / steps as f32;
                    picks.step(&a, std::array::from_fn(|k| from[k] + (to[k] - from[k]) * f), &[], 1.0 / 60.0);
                    assert!(picks.held.len() <= a.room(), "{area:x}");
                    if let Some(old) = &old {
                        for (l, w) in old {
                            let now = picks.weight(*l).unwrap_or(0.0);
                            assert!((now - w).abs() < 0.03, "{area:x}: {w} to {now} at step {i}, {l:?}");
                        }
                    }
                    old = Some(picks.held.clone());
                }
            }
        }
    }

    #[test]
    fn the_list_reads_back() {
        let l = parse("area e9 Library # note\nbox -1 -2 -3 4 5 6\nsky 0 0 0\nfire 0 1 2 400 18 1 .8 .5\nlike ee e9\nlike 78 70\n", true);
        assert_eq!(l.len(), 3);
        assert_eq!((l[0].area, l[0].name, l[0].hi, l[0].lamps.len()), (0xe9, "Library", [4.0, 5.0, 6.0], 1));
        assert_eq!((l[1].area, l[1].lamps), (0xee, l[0].lamps));
        assert_eq!((l[2].area, l[2].windows.len()), (0x78, find(0x70).unwrap().windows.len()));
    }

    #[test]
    fn a_window_and_a_backdrop_of_the_new_light() {
        let text = "area 12 Dorm\nold sky 1 1 1\nnew backdrop 926ab7ba6d251a6d\nnew window 10 20 30 0 -1 100 2 3 4\nlike 13 12\n";
        for l in parse(text, true) {
            let w = l.windows[0];
            assert_eq!((l.backdrop, l.sky, w.center, w.facing, w.sky), (&[0x926a_b7ba_6d25_1a6d][..], [0.0; 3], [10.0, 20.0, 30.0], [0.0, 0.0, -1.0], [2.0, 3.0, 4.0]));
            // As large as a disc of that radius.
            assert!((4.0 * w.half[0] * w.half[1] / (std::f32::consts::PI * 100.0 * 100.0) - 1.0).abs() < 1e-4);
        }
        assert!(parse(text, false).iter().all(|l| l.windows.is_empty() && l.backdrop.is_empty() && l.sky == [1.0; 3]));
    }

    #[test]
    fn lamps_under_a_mirror_floor_are_left_out() {
        let l = parse("area ef\nlamp 0 100 0 800 30 1 1 1\nmirror 189 4e5dc2aa65908b25 1f\nlamp 0 188 0 800 30 1 1 1\nfire 0 300 0 800 30 1 1 1\narea e9\nlamp 0 5 0 800 30 1 1 1\n", true);
        assert_eq!(l[0].floors, [0x4e5d_c2aa_6590_8b25, 0x1f]);
        assert_eq!(l[0].lamps.iter().map(|a| a.pos[1]).collect::<Vec<_>>(), [300.0]);
        assert_eq!((l[1].floors.len(), l[1].lamps.len()), (0, 1));
    }

    #[test]
    fn every_listed_area_is_complete() {
        for a in listed() {
            assert!((0..3).all(|k| a.lo[k] < a.hi[k]), "{:x}: box", a.area);
            assert!(!a.lamps.is_empty() || !a.windows.is_empty() || a.sun != [0.0; 3] || a.sky != [0.0; 3], "{:x}: no light", a.area);
            assert!(a.lamps.iter().all(|l| l.range > 0.0 && l.color.iter().all(|c| c.is_finite() && *c >= 0.0)), "{:x}: lamps", a.area);
            assert!(a.windows.iter().all(|w| w.sky.iter().all(|c| c.is_finite() && *c >= 0.0)), "{:x}: windows", a.area);
        }
    }
}
