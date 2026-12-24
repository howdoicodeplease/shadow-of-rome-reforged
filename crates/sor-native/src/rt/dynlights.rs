//! Dynamic lights on top of the hybrid ray tracing (F1 > Display >
//! "Dynamic lights", display.ini `dynamic_lights = off | on | strong`).
//!
//! The game bakes its fires into vertex colours and hands each character
//! the nearest fire as one of three directional lights, so a campfire
//! never throws a shadow and never flickers, and the moon only lights the
//! characters. With this on:
//!
//! - every point light of the game's light list ([`SceneLights`], read
//!   from RAM by `sor-machine`) near the camera is traced from each pixel
//!   (`rt_dyn.wgsl`): soft shadows from characters (and, with the full
//!   style, from levels and props) toward the flame;
//! - warm lights (fires, torches, braziers) flicker: brightness and a
//!   small wobble of the light's position ([`crate::lights::flicker`]), so
//!   the light and the shadows move like firelight;
//! - the composite (`rt_game.wgsl`, `dyn_*` bindings) removes the share of
//!   each pixel's light that the fire would have given where the shadow
//!   rays are blocked, applies the flicker to that share, and adds some
//!   more of the fire's light (Strong adds more);
//! - at night (the key light is the game's cool infinite light, the moon)
//!   the moon's lit side gets a little brighter and cooler, so its traced
//!   shadows read.
//!
//! Off, nothing here runs and the composite's dynamic terms are zero
//! (pictures identical). Render side only.

use bytemuck::{Pod, Zeroable};

use crate::rt::gpu::{uniform, Bind, Buffer, BufferUsage, Format, Image, ImageDesc, ImageUsage, Pipeline, Res, RtGpu};
use super::{GameRt, GpuVolFrame, Mat4, RtLight, RtLightKind, MASK_ALL, MASK_SHADOW};
use crate::lights::{flicker, LightKind, SceneLights};
use crate::rt::relight::Lamp;

/// Most of the game's lights traced per frame (nearest to the camera first).
pub const MAX_LIGHTS: usize = 16;
/// Most lights a frame has room for: an area with real lights gives all of
/// its own (`rt::relight::FRAME_LIGHTS`). Cut to [`MAX_LIGHTS`], the second
/// half of a room's lamps gave no direct light and it came out far too dark.
const ROOM_LIGHTS: usize = crate::rt::relight::FRAME_LIGHTS;

/// The setting's choices, in menu order.
pub const DYN_MODES: [&str; 3] = ["off", "on", "strong"];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuDynLight {
    pos: [f32; 4],
    col: [f32; 4],
    nominal: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuDynFrame {
    counts: [u32; 4],
    misc: [f32; 4],
    lights: [GpuDynLight; ROOM_LIGHTS],
}

/// The composite's dynamic-light terms (`DynComp` in `rt_game.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct GpuDynComp {
    /// x: 1 when the dynamic image holds this frame's lights, y: extra
    /// light strength, z: the rest of a pixel's light the fire's share is
    /// measured against, w: shadow strength.
    pub on: [f32; 4],
    /// Moon (night key light): x boost on its lit side, y share of its
    /// light the traced shadow removes on levels, z, w unused.
    pub moon: [f32; 4],
    /// Moon tint (rgb, 1 = none).
    pub moon_tint: [f32; 4],
    /// Heat glow around flames: x count, y unused.
    pub glow_n: [f32; 4],
    /// Per flame: world centre (xyz) and size (w).
    pub glow_pos: [[f32; 4]; MAX_LIGHTS],
    /// Per flame: colour times strength (rgb, flicker applied).
    pub glow_col: [[f32; 4]; MAX_LIGHTS],
}

pub(super) const DYN_COMP_SIZE: u64 = std::mem::size_of::<GpuDynComp>() as u64;

/// F1 > Display > "Fire area lights" (path tracing): fires light the
/// scene as glowing balls the size of their flames, so their shadows are
/// soft like real firelight; off: points with hard shadows.
/// `SOR_FIRE_AREA` = 0/1 overrides.
static FIRE_AREA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Dynamic light shadows: full (every pixel traces its own shadow rays) or
/// fast (one pixel in four traces, for every light; the rest take the
/// shadow from neighbours on the same surface; edges still trace). F1 "Dynamic light
/// shadows". `SOR_DYN_SHADOWS` = full/fast overrides.
static DYN_FULL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_dyn_shadows_full(on: bool) {
    DYN_FULL.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The dynamic lights' shader source (all entry points).
pub(super) fn source() -> String {
    format!(
        "enable wgpu_ray_query;\n{}\n{}\n{}\n{}",
        include_str!("../backend/pbr.wgsl"),
        include_str!("../backend/rt_common.wgsl"),
        include_str!("../backend/rt_trace.wgsl"),
        include_str!("../backend/rt_dyn.wgsl")
    )
}

pub fn dyn_shadows_full() -> bool {
    match sor_fast::env::var("SOR_DYN_SHADOWS").as_deref() {
        Ok("full") | Ok("1") => true,
        Ok("fast") | Ok("0") => false,
        _ => DYN_FULL.load(std::sync::atomic::Ordering::Relaxed),
    }
}

pub fn set_fire_area(on: bool) {
    FIRE_AREA.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn fire_area_on() -> bool {
    match sor_fast::env::var("SOR_FIRE_AREA").as_deref() {
        Ok("0") | Ok("off") => false,
        Ok("1") | Ok("on") => true,
        _ => FIRE_AREA.load(std::sync::atomic::Ordering::Relaxed),
    }
}

/// Lamp and fire light brightness (F1 "Lamp and fire brightness", 1 = as tuned), as
/// f32 bits. `SOR_FIRE_BRIGHT` overrides.
static FIRE_BRIGHT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);

/// Sets how bright fires, candles and lamps light the scene (F1 "Lamp and
/// fire brightness": 0.25..2, 1 = as tuned).
pub fn set_fire_brightness(k: f32) {
    FIRE_BRIGHT.store(k.clamp(0.0, 4.0).to_bits(), std::sync::atomic::Ordering::Relaxed);
}

pub fn fire_brightness() -> f32 {
    sor_fast::env::var("SOR_FIRE_BRIGHT")
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .unwrap_or_else(|| f32::from_bits(FIRE_BRIGHT.load(std::sync::atomic::Ordering::Relaxed)))
}

/// Knobs, `SOR_DYN_TUNE=key=value,...` (range, radius, rays, boost, share,
/// shadow, moon, moonshadow, wrap, small, smallrange, smallstart, smallgain).
#[derive(Debug, Clone, Copy)]
pub struct DynTuning {
    /// Reach scale over the game's own `end` (the game's fires reach ~5 m,
    /// lit only the characters standing at them).
    pub range: f32,
    /// Flame radius for soft shadows, world units (~cm).
    pub radius: f32,
    pub rays: u32,
    /// Extra light added on top of the game's (On; Strong doubles it).
    pub boost: f32,
    /// What the rest of a pixel's light weighs against the fire's.
    pub share: f32,
    /// How much of the fire's share a blocked ray removes.
    pub shadow: f32,
    pub moon: f32,
    pub moon_shadow: f32,
    pub wrap: f32,
    /// Fires: how far above the game's light point the flames' light
    /// centre sits (the game puts it at the logs).
    pub lift: f32,
    /// Heat glow strength around flames (On; Strong x1.5) and its size.
    pub glow: f32,
    pub glow_size: f32,
    /// How much overlapping lights cut each other's share (0 = none).
    pub overlap: f32,
    /// Lights the game gives this reach or less (candles, wall lamps, small
    /// torch stands; camp fires reach 500), unless deep orange (braziers,
    /// some reaching 400), are small
    /// flames: a short reach (`small_range` over the game's), falling off
    /// from `small_start` of it, and `small_gain` of the colour.
    pub small: f32,
    pub small_range: f32,
    pub small_start: f32,
    pub small_gain: f32,
    /// Extra light (`boost`) is weighed against the rest of the pixel's
    /// light plus this, so it follows the light's strength (0 = old: a
    /// candle's extra as strong as a fire's next to it).
    pub extra_rest: f32,
}

impl Default for DynTuning {
    fn default() -> Self {
        DynTuning { range: 2.5, radius: 18.0, rays: 4, boost: 2.5, share: 0.25, shadow: 0.9, moon: 0.35, moon_shadow: 0.85, wrap: 0.3, lift: 60.0, glow: 0.08, glow_size: 70.0, overlap: 0.6, small: 400.0, small_range: 1.3, small_start: 0.1, small_gain: 0.35, extra_rest: 1.5 }
    }
}

impl DynTuning {
    pub fn from_env() -> Self {
        let mut t = DynTuning::default();
        if let Ok(v) = sor_fast::env::var("SOR_DYN_TUNE") {
            for kv in v.split(',') {
                let Some((k, x)) = kv.split_once('=') else { continue };
                let Ok(x) = x.trim().parse::<f32>() else { continue };
                match k.trim() {
                    "range" => t.range = x,
                    "radius" => t.radius = x,
                    "rays" => t.rays = x as u32,
                    "boost" => t.boost = x,
                    "share" => t.share = x,
                    "shadow" => t.shadow = x,
                    "moon" => t.moon = x,
                    "moonshadow" => t.moon_shadow = x,
                    "wrap" => t.wrap = x,
                    "lift" => t.lift = x,
                    "glow" => t.glow = x,
                    "glowsize" => t.glow_size = x,
                    "overlap" => t.overlap = x,
                    "small" => t.small = x,
                    "smallrange" => t.small_range = x,
                    "smallstart" => t.small_start = x,
                    "smallgain" => t.small_gain = x,
                    "extrarest" => t.extra_rest = x,
                    _ => {}
                }
            }
        }
        t
    }
}

/// The dynamic lights' state inside [`GameRt`].
#[derive(Default)]
pub struct DynLights {
    /// 0 off, 1 on, 2 strong.
    pub(super) mode: u8,
    lights: SceneLights,
    /// Seconds, for the flicker.
    time: f32,
    /// The relit area's lamps in use, and the time they were picked.
    picks: crate::rt::relight::LampPicks,
    picked: f32,
    /// All of the area's lights, for the path tracer (empty: use the picks).
    pub(super) every: Vec<RtLight>,
    tuning: Option<DynTuning>,
    pipeline: Option<Pipeline>,
    /// Fast shadows: the quarter-rate trace and the full-size resolve.
    half_pipeline: Option<Pipeline>,
    resolve_pipeline: Option<Pipeline>,
    half_image: Option<(Image, [u32; 2])>,
    frame_buf: Option<Buffer>,
    dyn_buf: Option<Buffer>,
    comp_buf: Option<Buffer>,
    image: Option<(Image, [u32; 2])>,
    dummy: Option<Image>,
    frame: u32,
    /// Fire flicker turned off (steady fires, in the traced lights and in
    /// path tracing).
    no_flicker: bool,
    /// Path-traced fires last frame (stats).
    pub pt_fires: u32,
    /// Lights traced in the last frame (stats).
    pub traced: u32,
    /// Stable lighting turned off (the level is lit by the character's
    /// own lights as they swing, as before).
    no_stable: bool,
    /// Last frame's eased directional lights (stable lighting).
    eased: Vec<RtLight>,
    /// The model whose lights light the level (kept while it is drawn, so
    /// the light doesn't jump to another character's), and the last
    /// lights and ambient taken from a model (for frames with none).
    pub(super) light_model: Option<u32>,
    pub(super) last_lights: Option<(Vec<RtLight>, [f32; 3])>,
    /// When the light model was last drawn: while it is off screen (the
    /// camera turned away) its last lights stay for [`light_hold`].
    pub(super) light_seen: Option<std::time::Instant>,
    /// Last frame's eased ambient (stable lighting).
    eased_ambient: Option<[f32; 3]>,
}

impl DynLights {
    /// The game's light list as last read.
    pub(super) fn lights(&self) -> &SceneLights {
        &self.lights
    }
}

impl GameRt {
    /// Dynamic lights: 0 off, 1 on, 2 strong ([`DYN_MODES`]).
    pub fn set_dynamic_lights(&mut self, mode: u8) {
        self.dynl.mode = mode.min(2);
    }

    /// Fire flicker on or off (F1 "Fire flicker"): with it off fires stay
    /// steady in the traced lights and in path tracing.
    pub fn set_fire_flicker(&mut self, on: bool) {
        self.dynl.no_flicker = !on;
    }

    pub fn fire_flicker(&self) -> bool {
        !self.dynl.no_flicker
    }

    /// Flicker of a light now, or none when fire flicker is off.
    fn flicker_now(&self, kind: LightKind, id: u32) -> (f32, [f32; 3]) {
        if self.dynl.no_flicker {
            (1.0, [0.0; 3])
        } else {
            flicker(kind, id, self.dynl.time)
        }
    }

    /// Path tracing: makes the game's fires flicker. A stage point light
    /// near a fire (within 200 units) takes its flicker (brightness and
    /// wobble); a fire with no stage light of its own is added as a
    /// point light when dynamic lights are on, so it lights and shadows the
    /// scene in the path tracer too (steady when fire flicker is off).
    pub(super) fn pt_fire_lights(&mut self, point_lights: &mut Vec<RtLight>) {
        self.dynl.pt_fires = 0;
        // Real lights: the flames are among them ([`Self::room_lights`]).
        if self.relight.is_some() {
            return;
        }
        if self.dynl.no_flicker && self.dynl.mode == 0 {
            return;
        }
        let tu = *self.dynl.tuning.get_or_insert_with(DynTuning::from_env);
        let fires: Vec<_> = self.dynl.lights.points.iter().filter(|l| l.kind == LightKind::Fire).cloned().collect();
        // F1 "Fire area lights": flames are glowing balls (soft shadows),
        // else points (hard shadows).
        let fire_radius = if fire_area_on() { tu.radius } else { 0.0 };
        let mut added: Vec<usize> = Vec::new();
        for l in fires {
            let (k, wob) = self.flicker_now(l.kind, l.id);
            let ember = (1.0 - k).max(0.0) * 0.6;
            let tint = [k, k * (1.0 - ember * 0.5), k * (1.0 - ember)];
            let mut matched = false;
            for p in point_lights.iter_mut() {
                if let RtLightKind::Point { position, radius, .. } = &mut p.kind {
                    let d2 = (0..3).map(|i| (position[i] - l.pos[i]).powi(2)).sum::<f32>();
                    if d2 < 200.0 * 200.0 {
                        for i in 0..3 {
                            position[i] += wob[i];
                            p.color[i] *= tint[i];
                        }
                        *radius = fire_radius;
                        matched = true;
                    }
                }
            }
            if !matched && self.dynl.mode > 0 {
                // Only with dynamic lights on: otherwise path tracing keeps
                // the stage's own lights, as before. The same reach and
                // strength as ray tracing's (`dyn_trace`): a candle lights
                // the wall it hangs on, at the lamp brightness setting. (Every
                // candle was a full-strength fire reaching 2.5x the game's
                // range: a candle-lit library came out flat daytime orange,
                // mean brightness 120 against 18. `SOR_PT_FIRES=old`.)
                let old = pt_fires_old();
                let deep = l.color[2] < 0.3 * l.color[0];
                let small = !old && l.end <= tu.small && !deep;
                let range = l.end * if small { tu.small_range } else { tu.range };
                let gain = if old { 1.0 } else if small { tu.small_gain * fire_brightness() } else { fire_brightness() };
                let lift = if small { 0.0 } else { tu.lift };
                let position = [l.pos[0] + wob[0], l.pos[1] + (lift + wob[1].abs()) * self.up, l.pos[2] + wob[2]];
                let color = [l.color[0] * tint[0] * gain, l.color[1] * tint[1] * gain, l.color[2] * tint[2] * gain];
                let color = if old || self.relight.is_some() { color } else { fire_hue(color) };
                added.push(point_lights.len());
                point_lights.push(RtLight { kind: RtLightKind::Point { position, range, radius: fire_radius }, color });
            }
            self.dynl.pt_fires += 1;
        }
        // Rows of flames overlap: each added one's share is cut by its
        // neighbours within reach, as in ray tracing.
        if !pt_fires_old() {
            let reach: Vec<([f32; 3], f32)> = added
                .iter()
                .filter_map(|&i| match point_lights[i].kind {
                    RtLightKind::Point { position, range, .. } => Some((position, range)),
                    _ => None,
                })
                .collect();
            for (a, &i) in added.iter().enumerate() {
                let (p, e) = reach[a];
                let n: f32 = reach
                    .iter()
                    .enumerate()
                    .filter(|&(b, _)| b != a)
                    .map(|(_, (q, f))| {
                        let d = ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2) + (q[2] - p[2]).powi(2)).sqrt();
                        (1.0 - d / (0.5 * (e + f)).max(1.0)).clamp(0.0, 1.0)
                    })
                    .sum();
                let k = 1.0 / (1.0 + tu.overlap * n);
                for c in &mut point_lights[i].color {
                    *c *= k;
                }
            }
        }
    }

    /// The lights of an area lit by real ones, for the camera at `eye`: its
    /// own ([`AreaLight::lights`](crate::rt::relight::AreaLight::lights)),
    /// flames flickering, and any fire of the game's list that has no lamp
    /// (one the game lit since).
    pub(super) fn room_lights(&mut self, a: &crate::rt::relight::AreaLight, eye: [f32; 3]) -> Vec<RtLight> {
        let tu = self.dynl.tuning.unwrap_or_default();
        let near = |p: &[f32; 3], q: &[f32; 3]| (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f32>() < 200.0 * 200.0;
        let more: Vec<Lamp> = (self.dynl.lights.points.iter())
            .filter(|l| l.kind == LightKind::Fire && !a.lamps.iter().any(|o| near(&o.pos, &l.pos)))
            .map(|l| Lamp {
                pos: [l.pos[0], l.pos[1] + 0.5 * tu.lift * self.up, l.pos[2]],
                range: l.end * 2.0,
                radius: tu.radius,
                color: l.color,
                fire: true,
            })
            .collect();
        let bright = fire_brightness();
        // Seconds since the last picture (a frozen clock: one tick).
        let dt = self.dynl.time - self.dynl.picked;
        self.dynl.picked = self.dynl.time;
        let at = crate::rt::relight::pick_place(eye, &self.dynl.lights.players, self.up);
        self.dynl.picks.step(a, at, &more, if dt > 0.0 { dt.min(0.1) } else { 1.0 / 60.0 });
        let lights = |picks| {
            let mut out = a.lights(picks, &more, |i| self.flicker_now(LightKind::Fire, i.wrapping_mul(0x9e37_79b9)));
            for l in &mut out {
                if matches!(l.kind, RtLightKind::Point { .. }) {
                    l.color = l.color.map(|c| c * bright);
                }
            }
            out
        };
        let every = if crate::rt::relight::new_sources() { lights(None) } else { Vec::new() };
        let out = lights(Some(&self.dynl.picks));
        self.dynl.every = every;
        out
    }

    pub fn dynamic_lights(&self) -> u8 {
        self.dynl.mode
    }

    /// This frame's game lights and the time (seconds) for the flicker.
    pub fn set_scene_lights(&mut self, lights: &SceneLights, time: f32) {
        self.dynl.lights.clone_from(lights);
        self.dynl.time = time;
    }

    /// Lights traced last frame.
    pub fn dynamic_lights_traced(&self) -> u32 {
        self.dynl.traced
    }

    /// Traces this frame's dynamic lights into their image and fills the
    /// composite's terms. Returns the image and uniform buffer for the
    /// composite (a cleared 1x1 image and zero terms when off). Call after
    /// the prepass and the scene build.
    pub(super) fn dyn_trace(&mut self, gpu: &mut dyn RtGpu, wfp: Mat4, eye: [f32; 3], size: [u32; 2], lights: &[RtLight]) -> (Image, Buffer) {
        let comp_buf = *self.dynl.comp_buf.get_or_insert_with(|| gpu.create_buffer("rt dyn composite", DYN_COMP_SIZE, BufferUsage::UNIFORM));
        let dummy = *self.dynl.dummy.get_or_insert_with(|| {
            let i = gpu.create_image(&ImageDesc {
                label: "rt dyn none",
                width: 1,
                height: 1,
                layers: 1,
                format: Format::Rgba16Float,
                usage: ImageUsage { sampled: true, ..Default::default() },
            });
            gpu.write_image(i, 0, &[0u8; 8]);
            i
        });
        let mut comp = GpuDynComp::zeroed();
        self.dynl.traced = 0;
        let room = self.relight;
        if self.dynl.mode == 0 && room.is_none() {
            gpu.write_buffer(comp_buf, 0, bytemuck::bytes_of(&comp));
            return (dummy, comp_buf);
        }
        let tu = *self.dynl.tuning.get_or_insert_with(DynTuning::from_env);
        let strong = self.dynl.mode == 2;

        // Moon: the key light at night (a cool infinite light).
        if let Some(RtLight { kind: RtLightKind::Directional { .. }, color }) = lights.first() {
            let night = self.dynl.lights.infinite.iter().any(|l| l.color[2] > l.color[0] * 1.1)
                || (color[2] > color[0] * 1.1 && color[1] >= color[0]);
            if night {
                let m = tu.moon * if strong { 1.6 } else { 1.0 };
                comp.moon = [m, tu.moon_shadow, 0.0, 0.0];
                let mx = color[0].max(color[1]).max(color[2]).max(1e-3);
                comp.moon_tint = [0.75 + 0.25 * color[0] / mx, 0.75 + 0.25 * color[1] / mx, 0.75 + 0.25 * color[2] / mx, 1.0];
            }
        }

        // Point lights: nearest first, those that can reach the view.
        let mut pts: Vec<(f32, GpuDynLight)> = Vec::new();
        let bright = fire_brightness();
        for l in &self.dynl.lights.points {
            // Real lights: the game's fill lights have no source to see.
            if room.is_some() && (l.kind != LightKind::Fire || self.dynl.mode == 0) {
                continue;
            }
            // A candle lights the wall it hangs on, not the room.
            // Deep orange fires (braziers, 0x30add1) stay big whatever their reach.
            let deep = l.color[2] < 0.3 * l.color[0];
            let small = l.end <= tu.small && !deep;
            let end = l.end * if small { tu.small_range } else { tu.range };
            let start = if small { end * tu.small_start } else { l.start * tu.range };
            // Fills and lamps (not fires) are lit by the game already: they
            // add shadows and a little light, not a blaze.
            let gain = if small || l.kind != LightKind::Fire { tu.small_gain } else { 1.0 } * bright;
            let d = ((l.pos[0] - eye[0]).powi(2) + (l.pos[1] - eye[1]).powi(2) + (l.pos[2] - eye[2]).powi(2)).sqrt();
            // Beyond its reach plus the furthest a lit pixel matters.
            if d > end + 6000.0 {
                continue;
            }
            let (k, wob) = self.flicker_now(l.kind, l.id);
            // Fires: the game's colour is the flame's; a touch more red in
            // the dips, as embers glow when the flame drops.
            let ember = if l.kind == LightKind::Fire { (1.0 - k).max(0.0) * 0.6 } else { 0.0 };
            let col = [l.color[0] * k * gain, l.color[1] * k * (1.0 - ember * 0.5) * gain, l.color[2] * k * (1.0 - ember) * gain];
            let radius = if l.kind == LightKind::Fire { tu.radius } else { tu.radius * 0.5 };
            let lift = if l.kind == LightKind::Fire && !small { tu.lift } else { 0.0 };
            pts.push((
                d,
                GpuDynLight {
                    pos: [l.pos[0] + wob[0], l.pos[1] + (lift + wob[1].abs()) * self.up, l.pos[2] + wob[2], start],
                    col: [col[0], col[1], col[2], end],
                    nominal: [l.color[0] * gain, l.color[1] * gain, l.color[2] * gain, radius],
                },
            ));
        }
        pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        pts.truncate(MAX_LIGHTS);
        // Rows of lights (braziers along a street) overlap: each one's
        // share is cut by its neighbours within reach, so a row is not
        // blown out while a lone fire keeps its full strength.
        let reach: Vec<([f32; 3], f32)> = pts.iter().map(|(_, l)| ([l.pos[0], l.pos[1], l.pos[2]], l.col[3])).collect();
        for (i, (_, l)) in pts.iter_mut().enumerate() {
            let n: f32 = reach
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != i)
                .map(|(_, (p, e))| {
                    let d = ((p[0] - l.pos[0]).powi(2) + (p[1] - l.pos[1]).powi(2) + (p[2] - l.pos[2]).powi(2)).sqrt();
                    (1.0 - d / (0.5 * (e + l.col[3])).max(1.0)).clamp(0.0, 1.0)
                })
                .sum();
            let k = 1.0 / (1.0 + tu.overlap * n);
            for c in 0..3 {
                l.col[c] *= k;
                l.nominal[c] *= k;
            }
        }
        // Heat glow: fires only, a soft halo around the flames that pulses
        // with them.
        let gk = tu.glow * if strong { 1.5 } else { 1.0 };
        let mut ng = 0;
        for (_, l) in &pts {
            let warm = l.nominal[0] > l.nominal[2] * 1.6 && l.nominal[0] >= l.nominal[1] * 1.15;
            if warm && gk > 0.0 && ng < 4 {
                // A small flame's halo is smaller.
                let size = if l.col[3] <= tu.small * tu.small_range + 0.5 { tu.glow_size * 0.5 } else { tu.glow_size };
                comp.glow_pos[ng] = [l.pos[0], l.pos[1], l.pos[2], size];
                comp.glow_col[ng] = [l.col[0] * gk, l.col[1] * gk, l.col[2] * gk, 0.0];
                ng += 1;
            }
        }
        comp.glow_n = [ng as f32, tu.extra_rest, 0.0, 0.0];
        if room.is_some() {
            // The area's own lights ([`Self::room_lights`]), linear already.
            let own = lights.iter().filter_map(|l| match l.kind {
                RtLightKind::Window { position, facing, radius } => {
                    let c = l.color;
                    let yaw = super::super::relight::window_words(facing, radius).1;
                    Some((0.0, GpuDynLight { pos: [position[0], position[1], position[2], yaw - 1000.0], col: [c[0], c[1], c[2], 0.0], nominal: [c[0], c[1], c[2], radius] }))
                }
                RtLightKind::Point { position: p, range, radius } => {
                    let c = l.color;
                    Some((0.0, GpuDynLight { pos: [p[0], p[1], p[2], 0.0], col: [c[0], c[1], c[2], range], nominal: [c[0], c[1], c[2], radius] }))
                }
                RtLightKind::Directional { .. } => None,
            });
            pts = own.collect();
            pts.truncate(ROOM_LIGHTS);
        }
        if sor_fast::env::var_os("SOR_DYN_LIST").is_some() && self.dynl.frame % 30 == 0 {
            for (d, l) in &pts {
                eprintln!("dyn light d {d:.0} pos {:?} start {:.0} end {:.0} col {:?}", l.pos, l.pos[3], l.col[3], &l.col[..3]);
            }
        }
        if sor_fast::env::var_os("SOR_DYN_LOG").is_some() && self.dynl.frame % 30 == 0 {
            eprintln!(
                "dynamic lights: {} game point lights, {} infinite, {} traced, moon {:?}, eye {eye:?}, first {:?}",
                self.dynl.lights.points.len(),
                self.dynl.lights.infinite.len(),
                pts.len(),
                comp.moon,
                pts.first().map(|p| (p.0, p.1.pos, p.1.col))
            );
        }
        let Some(tg) = self.targets.as_ref() else {
            gpu.write_buffer(comp_buf, 0, bytemuck::bytes_of(&comp));
            return (dummy, comp_buf);
        };
        if pts.is_empty() {
            gpu.write_buffer(comp_buf, 0, bytemuck::bytes_of(&comp));
            return (dummy, comp_buf);
        }
        let (depth, normal, info) = (tg.depth, tg.normal, tg.info);

        let image = match self.dynl.image {
            Some((i, s)) if s == size => i,
            old => {
                if let Some((i, _)) = old {
                    gpu.destroy_image(i);
                }
                let i = gpu.create_image(&ImageDesc {
                    label: "rt dyn lights",
                    width: size[0],
                    height: size[1],
                    layers: 1,
                    format: Format::Rgba16Float,
                    usage: ImageUsage { sampled: true, storage: true, target: false },
                });
                self.dynl.image = Some((i, size));
                i
            }
        };
        let full = dyn_shadows_full();
        let pipeline = if full {
            *self.dynl.pipeline.get_or_insert_with(|| gpu.compute_pipeline("rt dynamic lights", &source(), "dyn_lights"))
        } else {
            *self.dynl.resolve_pipeline.get_or_insert_with(|| gpu.compute_pipeline("rt dynamic lights resolve", &source(), "dyn_resolve"))
        };
        let half = if full {
            None
        } else {
            let hs = [size[0].div_ceil(2), size[1].div_ceil(2)];
            let hi = match self.dynl.half_image {
                Some((i, s)) if s == hs => i,
                old => {
                    if let Some((i, _)) = old {
                        gpu.destroy_image(i);
                    }
                    let i = gpu.create_image(&ImageDesc {
                        label: "rt dyn lights half",
                        width: hs[0],
                        height: hs[1],
                        layers: 1,
                        format: Format::Rgba32Float,
                        usage: ImageUsage { sampled: true, storage: true, target: false },
                    });
                    self.dynl.half_image = Some((i, hs));
                    i
                }
            };
            let hp = *self.dynl.half_pipeline.get_or_insert_with(|| gpu.compute_pipeline("rt dynamic lights half", &source(), "dyn_half"));
            Some((hi, hs, hp))
        };
        let fsize = std::mem::size_of::<GpuVolFrame>() as u64;
        let frame_buf = *self.dynl.frame_buf.get_or_insert_with(|| gpu.create_buffer("rt dyn frame", fsize, BufferUsage::UNIFORM));
        let dsize = std::mem::size_of::<GpuDynFrame>() as u64;
        let dyn_buf = *self.dynl.dyn_buf.get_or_insert_with(|| gpu.create_buffer("rt dyn lights", dsize, BufferUsage::UNIFORM));
        let mut f = GpuVolFrame::zeroed();
        f.world_from_pixel = wfp;
        f.camera = [eye[0], eye[1], eye[2], 0.0];
        f.size = [size[0] as f32, size[1] as f32, size[0] as f32, size[1] as f32];
        f.p0 = [0.0, self.settings().max_distance, 0.0, self.tuning.bias];
        f.room = room.map_or(super::super::relight::GpuRoom::zeroed(), |r| r.gpu());
        gpu.write_buffer(frame_buf, 0, bytemuck::bytes_of(&f));
        let mut d = GpuDynFrame::zeroed();
        // Who casts: characters always; levels and props with the style
        // that lets them shadow the key light too.
        let casters = if self.tuning.level_shadows || room.is_some() { MASK_ALL } else { MASK_SHADOW };
        self.dynl.frame = self.dynl.frame.wrapping_add(1);
        d.counts = [pts.len() as u32, tu.rays.clamp(1, 8), 0, casters as u32];
        d.misc = [tu.wrap, 0.0, 0.0, 0.0];
        for (k, (_, l)) in pts.iter().enumerate() {
            d.lights[k] = *l;
        }
        gpu.write_buffer(dyn_buf, 0, bytemuck::bytes_of(&d));
        let mut binds = vec![
            Bind::new(0, 0, uniform(frame_buf, fsize)),
            Bind::new(0, 20, Res::Texture(depth)),
            Bind::new(0, 21, Res::StorageImage(image)),
            Bind::new(0, 22, uniform(dyn_buf, dsize)),
            Bind::new(0, 23, Res::Texture(normal)),
            Bind::new(0, 24, Res::Texture(info)),
        ];
        binds.extend(self.scene.binds(1));
        gpu.timer("dynamic");
        if let Some((hi, hs, hp)) = half {
            let mut hb = binds.clone();
            hb.retain(|b| !(b.group == 0 && b.binding == 21));
            hb.push(Bind::new(0, 26, Res::StorageImage(hi)));
            gpu.dispatch(hp, &hb, [hs[0].div_ceil(8), hs[1].div_ceil(8), 1]);
            binds.push(Bind::new(0, 25, Res::Texture(hi)));
        }
        gpu.dispatch(pipeline, &binds, [size[0].div_ceil(8), size[1].div_ceil(8), 1]);
        self.dynl.traced = pts.len() as u32;
        let boost = tu.boost * if strong { 1.75 } else { 1.0 };
        comp.on = [1.0, boost, tu.share, tu.shadow];
        gpu.write_buffer(comp_buf, 0, bytemuck::bytes_of(&comp));
        (image, comp_buf)
    }

    /// Frees the dynamic lights' GPU objects.
    pub(super) fn dyn_destroy(&mut self, gpu: &mut dyn RtGpu) {
        let d = &mut self.dynl;
        for b in [d.frame_buf.take(), d.dyn_buf.take(), d.comp_buf.take()].into_iter().flatten() {
            gpu.destroy_buffer(b);
        }
        for i in [d.image.take().map(|x| x.0), d.half_image.take().map(|x| x.0), d.dummy.take()].into_iter().flatten() {
            gpu.destroy_image(i);
        }
    }
}

/// Stable lighting: a character light's direction stays put while it is
/// within this angle (radians, 15 degrees) of where the game aims it ...
const HOLD: f32 = 0.26;
/// ... and past that turns at most this much per frame (0.5 degrees, 30
/// degrees a second at 60 frames).
const TURN: f32 = 0.0087;
/// Colour eases this share of the way each frame.
const EASE: f32 = 0.08;

impl GameRt {
    /// Stable lighting (F1 "Stable lighting"): on by default.
    pub fn set_stable_lights(&mut self, on: bool) {
        self.dynl.no_stable = !on;
    }

    /// Stable lighting. The game gives each character three directional
    /// lights aimed from the character at the nearest lamps
    /// (`get_obj_light`), and the tracer lights the whole level with them,
    /// so walking a couple of metres swung the room's light with the
    /// character and walls flipped between lit and shadowed. Here each
    /// light keeps its direction while the game's stays within [`HOLD`] of
    /// it and past that turns slowly ([`TURN`]); colours ease, new lights
    /// fade in and gone ones fade out.
    pub(super) fn stable_lights(&mut self, lights: &mut Vec<RtLight>) {
        if self.dynl.no_stable {
            self.dynl.eased.clear();
            return;
        }
        let prev = std::mem::take(&mut self.dynl.eased);
        let mut used = vec![false; prev.len()];
        let mut out: Vec<RtLight> = Vec::with_capacity(lights.len());
        for l in lights.iter() {
            let RtLightKind::Directional { to_light: t, angular_radius } = l.kind else {
                out.push(*l);
                continue;
            };
            let best = prev
                .iter()
                .enumerate()
                .filter(|(i, _)| !used[*i])
                .filter_map(|(i, p)| match p.kind {
                    RtLightKind::Directional { to_light: q, .. } => Some((i, q, p.color, dot3(t, q))),
                    _ => None,
                })
                .filter(|x| x.3 > 0.5)
                .max_by(|a, b| a.3.total_cmp(&b.3));
            let (dir, col) = match best {
                Some((i, q, pc, c)) => {
                    used[i] = true;
                    let ang = c.clamp(-1.0, 1.0).acos();
                    let dir = if ang <= HOLD {
                        q
                    } else {
                        // Turn toward the game's direction, at most TURN.
                        let step = (ang - HOLD).min(TURN) / ang;
                        let m: [f32; 3] = std::array::from_fn(|k| q[k] + (t[k] - q[k]) * step);
                        let n = dot3(m, m).sqrt().max(1e-6);
                        m.map(|x| x / n)
                    };
                    (dir, std::array::from_fn(|k| pc[k] + (l.color[k] - pc[k]) * EASE))
                }
                // The first frame (a new area, a cut) takes the lights as
                // they are; later new lights fade in.
                None if prev.is_empty() => (t, l.color),
                None => (t, l.color.map(|c| c * EASE)),
            };
            out.push(RtLight { kind: RtLightKind::Directional { to_light: dir, angular_radius }, color: col });
        }
        for (i, p) in prev.iter().enumerate() {
            if !used[i] && p.color.iter().any(|&c| c > 0.01) {
                out.push(RtLight { kind: p.kind, color: p.color.map(|c| c * (1.0 - EASE)) });
            }
        }
        self.dynl.eased = out.iter().filter(|l| matches!(l.kind, RtLightKind::Directional { .. })).copied().collect();
        *lights = out;
    }
}

impl GameRt {
    /// Ambient eases like the lights' colours (F1 "Stable lighting"): a
    /// new light model's ambient used to land in one frame and shift the
    /// whole picture's colour.
    pub(super) fn stable_ambient(&mut self, ambient: &mut [f32; 3]) {
        if self.dynl.no_stable {
            self.dynl.eased_ambient = None;
            return;
        }
        if let Some(p) = self.dynl.eased_ambient {
            *ambient = std::array::from_fn(|k| p[k] + (ambient[k] - p[k]) * EASE);
        }
        self.dynl.eased_ambient = Some(*ambient);
    }

    /// The level's own sun and sky lights (the game's infinite lights, in
    /// world space), when the light list is read and "Stable lighting" is
    /// on: they light the level the same wherever the camera looks, as in
    /// any PC engine. None: light the level from a character's lights, as
    /// before (`SOR_RT_WORLD_LIGHTS=0`, or no list).
    pub(super) fn world_lights(&self) -> Option<Vec<RtLight>> {
        if self.dynl.no_stable || !world_lights_on() || self.dynl.lights.infinite.is_empty() {
            return None;
        }
        let k = world_light_scale();
        let v: Vec<RtLight> = self
            .dynl
            .lights
            .infinite
            .iter()
            .map(|l| RtLight {
                kind: RtLightKind::Directional { to_light: l.to_light, angular_radius: 0.03 },
                color: l.color.map(|c| c * k),
            })
            .filter(|l| l.color.iter().any(|&c| c > 1e-3))
            .collect();
        (!v.is_empty()).then_some(v)
    }

    /// A new area: the level's light is picked and taken afresh.
    pub(super) fn reset_light_pick(&mut self) {
        self.dynl.light_model = None;
        self.dynl.last_lights = None;
        self.dynl.light_seen = None;
        self.dynl.eased.clear();
        self.dynl.eased_ambient = None;
    }
}

/// A flame's colour (display-referred) so that the path tracer's decoding
/// (`pt::linear`) keeps its brightness but gives the hue the game's numbers
/// have as linear light. Decoded like a texture, a candle's red over blue
/// went from 2.3 to 6 and the light turned deep orange, while the game lights
/// the walls round the same candles almost white.
fn fire_hue(c: [f32; 3]) -> [f32; 3] {
    let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let given = luma(c);
    if given <= 1e-6 {
        return c;
    }
    let k = luma(crate::rt::pt::linear(c)) / given;
    c.map(|x| (x.max(0.0) * k).powf(1.0 / 2.2))
}

/// `SOR_PT_FIRES=old`: path tracing's added flames as before Dec 21 (full
/// strength, 2.5x the game's reach, candles included).
fn pt_fires_old() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_PT_FIRES").is_ok_and(|v| v == "old"))
}

/// `SOR_RT_WORLD_LIGHTS=0`: no world lights (character lights as before).
fn world_lights_on() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| !std::env::var("SOR_RT_WORLD_LIGHTS").is_ok_and(|v| matches!(v.trim(), "0" | "off")))
}

/// Game light colour (0x80 = 1, times intensity and weight) to the
/// strength a character gets from the same light: measured in the endless
/// arena, both its lights match a character's to 1% at 0.59
/// (`SOR_RT_WORLD_LIGHT_SCALE`).
fn world_light_scale() -> f32 {
    static V: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_RT_WORLD_LIGHT_SCALE").ok().and_then(|v| v.parse().ok()).unwrap_or(0.59))
}

/// How long the level keeps an off-screen light model's lights before it
/// takes another character's (`SOR_RT_LIGHT_HOLD` seconds, default 3; 0 =
/// switch at once, as before).
pub(super) fn light_hold() -> std::time::Duration {
    static H: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    let s = *H.get_or_init(|| std::env::var("SOR_RT_LIGHT_HOLD").ok().and_then(|v| v.parse().ok()).unwrap_or(3.0));
    std::time::Duration::from_secs_f32(s.max(0.0))
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::fire_hue;
    use crate::rt::pt::linear;

    #[test]
    fn a_flames_light_keeps_its_brightness_and_the_games_hue() {
        let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        // A library candle and a deep orange camp fire.
        for c in [[0.79, 0.57, 0.35], [2.0, 0.96, 0.2]] {
            let l = linear(fire_hue(c));
            assert!((luma(l) / luma(linear(c)) - 1.0).abs() < 1e-3);
            assert!((l[0] / l[2] - c[0] / c[2]).abs() < 1e-2);
        }
        assert_eq!(fire_hue([0.0; 3]), [0.0; 3]);
    }
}
