//! Ground effects on the native 3D, each opt-in (F1 > Display > World):
//!
//! - **Footprints** in sand: every character's feet are followed from
//!   their joint matrices (the lowest joints of a skinned model); where a
//!   foot comes to rest on the ground a sole-shaped dent is pressed into
//!   the sand, and a body that hits the ground leaves its outline. Marks
//!   are drawn only on texels that look like sand (warm, unsaturated) and
//!   face up, and fade after a while.
//! - **Dust** kicked up by steps, landings and falls on loose ground: small
//!   soft puffs in the colour of the ground under them, lit by the sun.
//!   Where a step lands and what the ground is comes from the game itself
//!   (its own step dust call, `sor_machine::footsteps`, handed in through
//!   [`GroundSteps`]): sand, dirt and gravel raise dust, stone, wood,
//!   grass and water do not. Footprints follow the same ground (sand and
//!   dirt only) once the game has reported steps.
//! - **Wet surfaces**: damp, darker ground with glossy screen-space
//!   reflections, puddles that mirror the scene and the sky, and rain
//!   ripples ([`WET_LEVELS`]). [`wetness_at`] gives the same puddles to ray
//!   tracing.
//!
//! All of it reads the game's pictures and joint matrices only: the game
//! (RAM, timing) is unchanged. Drawn as [`FsPass`]es on the native
//! backends (Vulkan, Direct3D 12) into the frame buffer right after the
//! frame's 3D, before the game's own screen effects and the HUD; off draws
//! nothing. Volumetric light and cloud shadows are in `volume.rs` and share
//! [`View`] and the scratch images here.
//!
//! Environment: `SOR_FOOTPRINTS=0|1`, `SOR_DUST=0|1`,
//! `SOR_WET=off|damp|puddles|rain`, `SOR_GROUND_VIEW=marks|wet` (debug),
//! `SOR_GROUND_LOG=1` (tracker log), `SOR_GROUND_TEST=1` (a ring of test
//! prints and puffs around the first character).

use sor_fast::HashMap;
use std::sync::{Arc, Mutex};

use sor_native::items::{Camera, MeshKey, ModelDraw, ModelLights, ModelMesh, ModelProgram, ModelSet};
use sor_native_rhi::fs::FsShader;

use crate::photo::{self, m4, Hook, Layouts};
use crate::Renderer;

/// Wet surface levels, in `Settings`/ini order.
pub const WET_LEVELS: [&str; 4] = ["off", "damp", "puddles", "rain"];

/// A foot landing as the game reports it (see `sor_machine::footsteps`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundStep {
    /// World position (the game's units).
    pub pos: [f32; 3],
    /// The game's ground sound attribute id: 0 stone, 1 sand, 2 dirt,
    /// 13 gravel, 5/6 water, 255 none (others: grass, wood, ...).
    pub ground: u8,
    /// The game's foot effect type: 0 walk, 1-3 faster / heavier.
    pub kind: u8,
}

/// Steps the host pushes (from the game thread) and the renderer takes
/// each frame. [`Renderer::set_ground_steps`].
pub type GroundSteps = Arc<Mutex<Vec<GroundStep>>>;

/// How much dust ground `id` raises (0 none): sand most, dirt a bit
/// less, gravel little.
pub fn dust_of(id: u8) -> f32 {
    match id {
        1 => 1.0,
        2 => 0.8,
        13 => 0.45,
        _ => 0.0,
    }
}

/// Ground `id` takes footprints (sand, dirt).
pub fn prints_in(id: u8) -> bool {
    matches!(id, 1 | 2)
}

/// Known steps are used for the ground under a point within this
/// distance (world units, along the ground) and this long (seconds).
const STEP_NEAR: f32 = 450.0;
const STEP_KEEP: f32 = 20.0;
/// Farther than that, the latest step this long ago stands for the area.
const STEP_AREA: f32 = 60.0;

/// The ground under `p` from recent steps `(time, pos, id)`: the nearest
/// one close by, else the latest one in the area; `None` when none.
fn ground_of(steps: &[(f32, [f32; 3], u8)], now: f32, p: &[f32; 3]) -> Option<u8> {
    steps
        .iter()
        .filter(|s| now - s.0 < STEP_KEEP && dist2h(&s.1, p) < STEP_NEAR * STEP_NEAR)
        .min_by(|a, b| dist2h(&a.1, p).total_cmp(&dist2h(&b.1, p)))
        .or_else(|| steps.iter().filter(|s| now - s.0 < STEP_AREA).max_by(|a, b| a.0.total_cmp(&b.0)))
        .map(|s| s.2)
}

const MAX_PRINTS: usize = 96;
/// Mesh key generation of the detailed crowd's spectators
/// (`sor_machine::native::crowd` PERSON_GEN).
const SPECTATOR_GEN: u32 = 0xc20d_c20d;
/// Screen tiles for the ground pass: each says which prints and puffs
/// can touch it (bits), so a pixel only looks at those and pixels with
/// none are skipped (or not drawn at all when wet ground is off).
const TILE_COLS: usize = 32;
const TILE_ROWS: usize = 18;
const MAX_PUFFS: usize = 32;
/// Characters' boxes the wet pass leaves dry (the nearest ones).
const MAX_CHARS: usize = 32;
/// Prints kept (the nearest `MAX_PRINTS` are drawn).
const KEEP_PRINTS: usize = 400;
/// Seconds a print lasts, and how long it fades out at the end.
const PRINT_LIFE: f32 = 90.0;
const PRINT_FADE: f32 = 25.0;

/// The world effects' settings (`Renderer::set_world_fx`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorldFx {
    pub footprints: bool,
    pub dust: bool,
    /// 0 off, 1 damp, 2 puddles, 3 rain ([`WET_LEVELS`]).
    pub wet: u8,
    /// Volumetric light: 0 off, 1 light, 2 medium, 3 heavy
    /// (`crate::VOLUME_LEVELS`).
    pub volume: u8,
    pub cloud_shadows: bool,
}

fn env_bool(name: &'static str) -> Option<bool> {
    match sor_fast::env::var(name).ok()?.trim() {
        "1" | "on" | "true" => Some(true),
        "0" | "off" | "false" => Some(false),
        _ => None,
    }
}

impl WorldFx {
    /// The settings with environment overrides.
    pub(crate) fn effective(&self) -> WorldFx {
        let mut w = *self;
        if let Some(b) = env_bool("SOR_FOOTPRINTS") {
            w.footprints = b;
        }
        if let Some(b) = env_bool("SOR_DUST") {
            w.dust = b;
        }
        if let Some(v) = sor_fast::env::var("SOR_WET").ok() {
            if let Some(i) = WET_LEVELS.iter().position(|&n| n == v.trim()) {
                w.wet = i as u8;
            }
        }
        if let Some(v) = sor_fast::env::var("SOR_VOLUME").ok() {
            if let Some(i) = crate::volume::VOLUME_LEVELS.iter().position(|&n| n == v.trim()) {
                w.volume = i as u8;
            }
        }
        if let Some(b) = env_bool("SOR_CLOUD_SHADOWS") {
            w.cloud_shadows = b;
        }
        w
    }

    pub(crate) fn ground_on(&self) -> bool {
        self.footprints || self.dust || self.wet > 0
    }

    pub(crate) fn any(&self) -> bool {
        self.ground_on() || self.volume > 0 || self.cloud_shadows
    }
}

// ------------------------------------------------------------ shared maths

/// Same hash and value noise as `ground.wgsl` (f32 maths in the same
/// order, so CPU and GPU agree closely).
fn fract(x: f32) -> f32 {
    x - x.floor()
}

fn hash2(p: [f32; 2]) -> f32 {
    let q = [fract(p[0] * 0.1031), fract(p[1] * 0.1030)];
    let d = q[0] * (q[1] + 33.33) + q[1] * (q[0] + 33.33);
    let r = [q[0] + d, q[1] + d];
    fract((r[0] + r[1]) * r[0])
}

fn noise2(p: [f32; 2]) -> f32 {
    let i = [p[0].floor(), p[1].floor()];
    let f = [p[0] - i[0], p[1] - i[1]];
    let s = [f[0] * f[0] * (3.0 - 2.0 * f[0]), f[1] * f[1] * (3.0 - 2.0 * f[1])];
    let a = hash2(i);
    let b = hash2([i[0] + 1.0, i[1]]);
    let c = hash2([i[0], i[1] + 1.0]);
    let d = hash2([i[0] + 1.0, i[1] + 1.0]);
    let mix = |x: f32, y: f32, t: f32| x + (y - x) * t;
    mix(mix(a, b, s[0]), mix(c, d, s[0]), s[1])
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Standing water at a ground position (x, z in world units): 0 dry .. 1
/// puddle. Same as `ground.wgsl` `puddle_at`.
pub fn puddle_at(x: f32, z: f32) -> f32 {
    let n = noise2([x / 900.0, z / 900.0]) * 0.6 + noise2([x / 260.0 + 17.0, z / 260.0 + 5.0]) * 0.3 + noise2([x / 70.0, z / 70.0]) * 0.1;
    smoothstep(0.5, 0.58, n)
}

/// How wet an upward-facing surface at `world` is with wet level `wet`
/// (0 off .. 3 rain): 0 dry .. 1 standing water. For ray tracing's
/// roughness (wet = smoother). Matches `ground.wgsl` on flat ground.
pub fn wetness_at(world: [f32; 3], wet: u8) -> f32 {
    match wet {
        0 => 0.0,
        1 => 0.8,
        2 => puddle_at(world[0], world[2]).max(0.8),
        _ => 1.0f32.min(0.8f32.max(puddle_at(world[0], world[2]))),
    }
}

// ------------------------------------------------------------------- view

/// This frame's 3D view, shared by the ground and volume passes.
pub(crate) struct View {
    pub key: u32,
    /// The frame's depth buffer.
    pub zkey: u32,
    /// 3D area (texels) and the whole target.
    pub w: u32,
    pub h: u32,
    pub tw: u32,
    pub th: u32,
    pub wfp: m4::Mat4,
    pub pfw: m4::Mat4,
    pub eye: [f32; 3],
    pub up: f32,
    /// Direction to the sun and its linear colour (brightest channel 1).
    pub sun: Option<([f32; 3], [f32; 3])>,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm(a: [f32; 3]) -> [f32; 3] {
    let l = dot(a, a).sqrt().max(1e-12);
    [a[0] / l, a[1] / l, a[2] / l]
}

/// The sun: the characters' brightest directional light (as `photo`).
pub(crate) fn sun_of(l: &ModelLights) -> Option<([f32; 3], [f32; 3])> {
    let mut best = 0.0f32;
    let mut sun = None;
    for i in 0..3 {
        let v = [l.lv[0][i], l.lv[1][i], l.lv[2][i]];
        let len = dot(v, v).sqrt();
        let col = [l.lc[i][0] / 128.0 * len, l.lc[i][1] / 128.0 * len, l.lc[i][2] / 128.0 * len];
        let s = col[0] + col[1] + col[2];
        if len > 1e-6 && s > best {
            best = s;
            let m = col[0].max(col[1]).max(col[2]).max(1e-4);
            sun = Some((norm(v), [(col[0] / m).powf(2.2), (col[1] / m).powf(2.2), (col[2] / m).powf(2.2)]));
        }
    }
    sun
}

impl View {
    pub(crate) fn new(
        key: u32,
        zkey: u32,
        target: (u32, u32, u32, u32),
        dpsm: u8,
        camera: &Camera,
        lights: Option<&ModelLights>,
        up_was: f32,
    ) -> Option<View> {
        let (tw, th, gw, gh) = target;
        let k = [tw as f32 / gw.max(1) as f32, th as f32 / gh.max(1) as f32];
        let rows = ((gh.min(512) as f32) * k[1]).round().clamp(1.0, th as f32) as u32;
        let (w, h) = (tw, rows);
        let screen = photo::screen_matrix(camera);
        let mut sc = [[0.0f32; 4]; 4];
        sc[0][0] = k[0];
        sc[1][1] = k[1];
        sc[2][2] = photo::depth_scale(dpsm);
        sc[3][3] = 1.0;
        let pfw = m4::mul(&sc, &screen);
        let wfp = m4::invert(&pfw)?;
        let eye = photo::eye_of(&screen)?;
        // Up: a point ahead of the eye and one 100 units higher along +y;
        // if the higher one is higher on screen, +y is up.
        let mut up = up_was;
        let wrow = [screen[0][3], screen[1][3], screen[2][3]];
        let l = dot(wrow, wrow).sqrt();
        if l > 1e-12 {
            let fwd = [wrow[0] / l, wrow[1] / l, wrow[2] / l];
            let p = [eye[0] + fwd[0] * 1000.0, eye[1] + fwd[1] * 1000.0, eye[2] + fwd[2] * 1000.0];
            let a = m4::transform(&screen, [p[0], p[1], p[2], 1.0]);
            let b = m4::transform(&screen, [p[0], p[1] + 100.0, p[2], 1.0]);
            if a[3] > 1e-6 && b[3] > 1e-6 {
                let dy = b[1] / b[3] - a[1] / a[3];
                if dy.abs() > 1e-3 {
                    // Screen y grows downward.
                    up = if dy < 0.0 { 1.0 } else { -1.0 };
                }
            }
        }
        Some(View { key, zkey, w, h, tw, th, wfp, pfw, eye, up, sun: lights.and_then(sun_of) })
    }
}

// ---------------------------------------------------------------- tracker

#[derive(Debug, Clone, Copy)]
pub(crate) struct Print {
    pub pos: [f32; 3],
    /// Unit direction along the ground (x, z).
    pub dir: [f32; 2],
    /// 0 foot, 1 body, 2 skid.
    pub kind: u8,
    /// +1 right foot, -1 left (mirrors the sole).
    pub side: f32,
    pub size: f32,
    pub born: f32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Puff {
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub r0: f32,
    pub r1: f32,
    pub density: f32,
    pub born: f32,
    pub life: f32,
    pub seed: f32,
}

#[derive(Debug, Clone, Copy, Default)]
struct Foot {
    pos: [f32; 3],
    planted: bool,
    /// Fastest speed since it last came to rest (units per second).
    swing: f32,
    /// Direction of travel while swinging (x, z).
    dir: [f32; 2],
    last_print: Option<[f32; 3]>,
}

#[derive(Debug, Clone, Default)]
struct Track {
    feet: Vec<Foot>,
    root: [f32; 3],
    root_vy: f32,
    /// Ground height (along up) under the character.
    ground: Option<f32>,
    lying: bool,
    /// Tallest the model has stood (height of its points above its
    /// lowest), seen over time.
    tall: f32,
    cooldown: f32,
    seen: f32,
}

/// Footprint and dust state between frames.
#[derive(Default)]
pub(crate) struct Tracker {
    tracks: HashMap<u32, Track>,
    pub prints: Vec<Print>,
    pub puffs: Vec<Puff>,
    /// Characters this frame: instance -> joint positions (world).
    pub notes: Vec<(u32, Vec<[f32; 3]>)>,
    pub now: f32,
    seed: u32,
    last_frame: Option<u64>,
    last_eye: Option<[f32; 3]>,
    test_done: bool,
    /// Recent game steps: (time, position, ground id).
    steps: Vec<(f32, [f32; 3], u8)>,
    /// The game has reported steps (else the ground is not known and
    /// footprints go by the picture alone).
    steps_known: bool,
}

/// Where a skinned set's vertices are this frame (world), at most about
/// 800 of them, spread over the whole model. `None`: not a skinned
/// character (no part with joints), or its meshes are not known.
pub(crate) fn points_of(set: &ModelSet, meshes: &mut HashMap<MeshKey, (Arc<ModelMesh>, u64)>, frame: u64) -> Option<Vec<[f32; 3]>> {
    let draws: Vec<(&ModelDraw, Arc<ModelMesh>)> = set
        .draws
        .iter()
        .filter(|d| d.joints.len() >= 2 && !matches!(d.program, ModelProgram::Effect(_) | ModelProgram::LightMap | ModelProgram::LightMapClipped | ModelProgram::LightMapCull))
        .filter_map(|d| {
            let e = meshes.get_mut(&d.mesh)?;
            e.1 = frame;
            Some((d, e.0.clone()))
        })
        .collect();
    let total: usize = draws.iter().map(|(_, m)| m.vertices.len()).sum();
    if total < 24 {
        return None;
    }
    let stride = total.div_ceil(800).max(1);
    let mut out = Vec::with_capacity(total / stride + draws.len());
    let mut k = 0usize;
    for (d, m) in draws {
        for v in &m.vertices {
            k += 1;
            if k % stride != 0 {
                continue;
            }
            let t = sor_native::reference::skin(d, v);
            let p = std::array::from_fn(|i| t[0][i] * v.pos[0] + t[1][i] * v.pos[1] + t[2][i] * v.pos[2] + t[3][i]);
            if p.iter().all(|x: &f32| x.is_finite()) {
                out.push(p);
            }
        }
    }
    (out.len() >= 12).then_some(out)
}

impl Tracker {
    fn rand(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    fn print(&mut self, p: Print) {
        if self.prints.len() >= KEEP_PRINTS {
            self.prints.remove(0);
        }
        self.prints.push(p);
    }

    /// The ground under `p` from the game's recent steps nearby: `None`
    /// when no step is known there.
    fn ground_near(&self, p: &[f32; 3]) -> Option<u8> {
        ground_of(&self.steps, self.now, p)
    }

    /// The ground height (along up) from the game's latest steps: the
    /// median of the last few. `None` when none in the last minute.
    pub(crate) fn floor(&self, up: f32) -> Option<f32> {
        let mut h: Vec<f32> = self.steps.iter().rev().filter(|s| self.now - s.0 < STEP_AREA).take(9).map(|s| s.1[1] * up).collect();
        if h.is_empty() {
            return None;
        }
        h.sort_by(f32::total_cmp);
        Some(h[h.len() / 2])
    }

    /// Dust strength for ground under `p`: 0 when not loose or not known.
    fn dust_near(&self, p: &[f32; 3]) -> f32 {
        self.ground_near(p).map_or(0.0, dust_of)
    }

    /// The game's steps since last frame: remembered (for the ground
    /// under prints and falls) and a small puff on loose ground.
    pub(crate) fn steps(&mut self, fx: &WorldFx, up: f32, steps: &[GroundStep]) {
        if steps.is_empty() {
            return;
        }
        self.steps_known = true;
        let now = self.now;
        self.steps.retain(|s| now - s.0 < STEP_AREA);
        for (i, s) in steps.iter().enumerate() {
            // The game sometimes reports one step twice.
            if steps[..i].iter().any(|o| dist2h(&o.pos, &s.pos) < 25.0) {
                continue;
            }
            if self.steps.len() >= 256 {
                self.steps.remove(0);
            }
            self.steps.push((now, s.pos, s.ground));
            let k = dust_of(s.ground);
            if fx.dust && k > 0.0 {
                let strength = if s.kind == 0 { 0.12 } else { 0.25 } * k;
                self.puff(s.pos, up, strength, 0.5);
            }
        }
    }

    fn puff(&mut self, pos: [f32; 3], up: f32, strength: f32, wide: f32) {
        // Small: a step is a hand-sized puff, a falling body about a
        // stride across.
        let n = (1.0 + strength * 2.0).round() as usize;
        for _ in 0..n {
            let a = self.rand() * std::f32::consts::TAU;
            let sp = (10.0 + 25.0 * self.rand()) * wide;
            let seed = self.rand();
            let r0 = (4.0 + 6.0 * strength) * (0.7 + 0.6 * self.rand());
            let life = 0.6 + 0.6 * strength + 0.3 * self.rand();
            if self.puffs.len() >= MAX_PUFFS * 2 {
                self.puffs.remove(0);
            }
            let now = self.now;
            self.puffs.push(Puff {
                pos: [pos[0] + a.cos() * 3.0 * wide, pos[1] + up * r0 * 0.5, pos[2] + a.sin() * 3.0 * wide],
                vel: [a.cos() * sp, up * (12.0 + 18.0 * strength), a.sin() * sp],
                r0,
                r1: r0 * (1.6 + 0.5 * wide),
                density: (0.3 + 0.4 * strength).min(1.0),
                born: now,
                life,
                seed,
            });
        }
    }

    /// Follows every noted character one frame: plants footprints, spawns
    /// dust, ages everything. `up`: +1 or -1 along world y.
    pub(crate) fn update(&mut self, fx: &WorldFx, up: f32, eye: [f32; 3], frame: u64) {
        // Game time: the game runs at 60 frames a second (headless runs and
        // slow frames keep the same speeds).
        let dt = self.last_frame.map(|f| frame.saturating_sub(f) as f32 / 60.0).unwrap_or(0.0);
        self.last_frame = Some(frame);
        let notes = merge_parts(std::mem::take(&mut self.notes));
        // A cut to elsewhere (or a long pause): start over.
        if let Some(e) = self.last_eye {
            let d = sub(eye, e);
            if dot(d, d).sqrt() > 2500.0 && dt < 0.5 {
                // Camera cuts in a fight are common; only forget the feet.
                self.tracks.clear();
            }
        }
        self.last_eye = Some(eye);
        if dt > 2.0 || notes.is_empty() && dt > 0.0 && self.tracks.values().all(|t| self.now - t.seen > 3.0) {
            self.tracks.clear();
        }
        if !(0.0..=0.25).contains(&dt) {
            // Paused or first frame: no velocities this frame.
            self.now += dt.min(0.25);
            for (inst, j) in &notes {
                let t = self.tracks.entry(*inst).or_default();
                t.root = centroid(j);
                t.feet.clear();
                t.seen = self.now;
            }
            return;
        }
        if dt <= 0.0 {
            return;
        }
        self.now += dt;
        let now = self.now;
        let log = sor_fast::env::var("SOR_GROUND_LOG").is_ok_and(|v| v == "1");
        let h = |p: &[f32; 3]| p[1] * up;
        let mut new_prints = Vec::new();
        let mut new_puffs: Vec<([f32; 3], f32, f32)> = Vec::new();
        // The ground the game reported recently (the loop below borrows
        // the tracks mutably).
        let self_steps_known = self.steps_known;
        let self_steps = self.steps.clone();
        for (inst, joints) in &notes {
            let t = self.tracks.entry(*inst).or_default();
            t.seen = now;
            let root = centroid(joints);
            let root_v = sub(root, t.root);
            let root_vy = h(&root_v) / dt;
            let minh = joints.iter().map(h).fold(f32::MAX, f32::min);
            let maxh = joints.iter().map(h).fold(f32::MIN, f32::max);
            let extent = maxh - minh;
            t.tall = t.tall.max(extent);
            // Only people and animals: something that has stood at least
            // 60 cm tall: legs or a whole body (armour, weapons and props
            // are not).
            if log && t.tall < 60.0 && t.seen == now {
                eprintln!("ground: skip {inst:#x} tall {}", t.tall as i32);
            }
            if t.tall < 60.0 {
                t.root = centroid(joints);
                continue;
            }
            let ground = match t.ground {
                None => minh,
                Some(g) if minh < g => minh,
                Some(g) => g + (minh - g) * (dt * 0.5).min(1.0),
            };
            t.ground = Some(ground);
            // Feet: clusters of joints in the lowest band.
            let mut clusters: Vec<([f32; 3], usize)> = Vec::new();
            for p in joints.iter().filter(|p| h(p) < minh + 5.0) {
                match clusters.iter_mut().find(|(c, _)| {
                    let d = [c[0] - p[0], c[2] - p[2]];
                    d[0] * d[0] + d[1] * d[1] < 18.0 * 18.0
                }) {
                    Some((c, n)) => {
                        let k = 1.0 / (*n as f32 + 1.0);
                        for i in 0..3 {
                            c[i] += (p[i] - c[i]) * k;
                        }
                        *n += 1;
                    }
                    None => clusters.push((*p, 1)),
                }
            }
            // The two lowest clusters.
            clusters.sort_by(|a, b| h(&a.0).total_cmp(&h(&b.0)));
            clusters.truncate(2);
            let mut feet: Vec<Foot> = Vec::new();
            for (c, _) in &clusters {
                let prev = t
                    .feet
                    .iter()
                    .min_by(|a, b| dist2h(&a.pos, c).total_cmp(&dist2h(&b.pos, c)))
                    .filter(|f| dist2h(&f.pos, c) < 60.0 * 60.0)
                    .copied();
                let mut f = prev.unwrap_or(Foot { pos: *c, ..Default::default() });
                let v = sub(*c, f.pos);
                let speed = (v[0] * v[0] + v[2] * v[2]).sqrt() / dt;
                if speed > 30.0 {
                    let l = (v[0] * v[0] + v[2] * v[2]).sqrt().max(1e-6);
                    f.dir = [v[0] / l, v[2] / l];
                }
                f.pos = *c;
                let on_ground = h(c) - ground < 7.0;
                let planted = on_ground && speed < 45.0;
                if planted && prev.is_some() {
                    let far = f.last_print.is_none_or(|q| dist2h(&q, c) > 16.0 * 16.0);
                    // Once the game reports steps: only in sand and dirt.
                    let soft = !self_steps_known || ground_of(&self_steps, now, c).is_some_and(prints_in);
                    if far && fx.footprints && soft {
                        // The way the character went: the swing, else the body.
                        let mut dir = f.dir;
                        let rl = (root_v[0] * root_v[0] + root_v[2] * root_v[2]).sqrt();
                        if dir == [0.0, 0.0] && rl > 1e-3 {
                            dir = [root_v[0] / rl, root_v[2] / rl];
                        }
                        if dir != [0.0, 0.0] {
                            // Which foot: the side of the body it is on.
                            let rel = [c[0] - root[0], c[2] - root[2]];
                            let side = if dir[0] * rel[1] - dir[1] * rel[0] > 0.0 { 1.0 } else { -1.0 };
                            let g = up * (ground - 2.0);
                            new_prints.push(Print { pos: [c[0], g, c[2]], dir, kind: 0, side, size: 26.0, born: now });
                            if log {
                                eprintln!("ground: PRINT {inst:#x} at {:?} swing {} tall {}", [c[0] as i32, g as i32, c[2] as i32], f.swing as i32, t.tall as i32);
                            }
                            f.last_print = Some(*c);
                        }
                    }
                    if !f.planted {
                        f.swing = 0.0;
                    }
                } else {
                    f.swing = f.swing.max(speed);
                }
                f.planted = planted;
                feet.push(f);
            }
            t.feet = feet;
            // Landing: falling fast, then stopped.
            if t.root_vy < -320.0 && root_vy > -60.0 && fx.dust && t.cooldown <= 0.0 {
                let s = ((-t.root_vy - 320.0) / 600.0).clamp(0.0, 1.0);
                new_puffs.push(([root[0], up * ground, root[2]], 0.35 + 0.3 * s, 1.0));
                t.cooldown = 0.4;
            }
            // Lying on the ground: once tall, now flat and near the ground.
            let low = joints.iter().filter(|p| h(p) - ground < 30.0).count();
            let lying = extent < t.tall * 0.4 && low * 10 >= joints.len() * 7;
            if lying && !t.lying && t.cooldown <= 0.0 {
                if let Some(axis) = long_axis(joints) {
                    // Head end: the highest joints are toward the head.
                    let top = joints.iter().copied().max_by(|a, b| h(a).total_cmp(&h(b))).unwrap_or(root);
                    let rel = [top[0] - root[0], top[2] - root[2]];
                    let dir = if axis[0] * rel[0] + axis[1] * rel[1] < 0.0 { [-axis[0], -axis[1]] } else { axis };
                    let soft = !self_steps_known || ground_of(&self_steps, now, &root).is_some_and(prints_in);
                    if fx.footprints && soft {
                        new_prints.push(Print { pos: [root[0], up * (ground - 2.0), root[2]], dir, kind: 1, side: 1.0, size: 170.0, born: now });
                    }
                    if fx.dust {
                        new_puffs.push(([root[0], up * ground, root[2]], 0.7, 1.6));
                    }
                }
                t.cooldown = 1.5;
            }
            t.lying = lying;
            t.cooldown -= dt;
            t.root = root;
            t.root_vy = root_vy;
            if log {
                eprintln!(
                    "ground: {inst:#x} joints {} ground {ground:.1} root_vy {root_vy:.0} feet {:?}",
                    joints.len(),
                    t.feet.iter().map(|f| (f.planted, f.swing as i32)).collect::<Vec<_>>()
                );
            }
        }
        self.tracks.retain(|_, t| now - t.seen < 5.0);
        for p in new_prints {
            self.print(p);
        }
        // Landings and falls: only on loose ground the game has reported.
        for (pos, s, wide) in new_puffs {
            let k = self.dust_near(&pos);
            if k > 0.0 {
                self.puff(pos, up, s * k, wide);
            }
        }
        if sor_fast::env::var("SOR_GROUND_TEST").is_ok_and(|v| v == "1") && !self.test_done {
            if let Some((_, j)) = notes.iter().max_by_key(|n| n.1.len()) {
                let c = centroid(j);
                let g = j.iter().map(|p| p[1] * up).fold(f32::MAX, f32::min);
                for k in 0..12 {
                    let a = k as f32 / 12.0 * std::f32::consts::TAU;
                    let pos = [c[0] + a.cos() * 120.0, up * (g - 2.0), c[2] + a.sin() * 120.0];
                    self.print(Print { pos, dir: [-a.sin(), a.cos()], kind: 0, side: if k % 2 == 0 { 1.0 } else { -1.0 }, size: 26.0, born: now });
                }
                self.print(Print { pos: [c[0] + 220.0, up * (g - 2.0), c[2]], dir: [1.0, 0.0], kind: 1, side: 1.0, size: 170.0, born: now });
                self.puff([c[0] - 200.0, up * g, c[2]], up, 1.0, 2.0);
                self.test_done = true;
            }
        }
        // Age: prints fade, puffs drift up and spread.
        self.prints.retain(|p| now - p.born < PRINT_LIFE);
        for p in &mut self.puffs {
            for i in 0..3 {
                p.pos[i] += p.vel[i] * dt;
            }
            let drag = (-dt * 2.5).exp();
            p.vel[0] *= drag;
            p.vel[2] *= drag;
            p.vel[1] *= (-dt * 1.2).exp();
        }
        self.puffs.retain(|p| now - p.born < p.life);
    }
}

/// One character can be several model sets (legs, body, head drawn as
/// their own models): sets whose middles are within ~70 units along the
/// ground are joined, named by the biggest.
fn merge_parts(mut notes: Vec<(u32, Vec<[f32; 3]>)>) -> Vec<(u32, Vec<[f32; 3]>)> {
    notes.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
    let mut out: Vec<(u32, Vec<[f32; 3]>, [f32; 3])> = Vec::new();
    for (inst, pts) in notes {
        let c = centroid(&pts);
        match out.iter_mut().find(|g| dist2h(&g.2, &c) < 70.0 * 70.0) {
            Some(g) => g.1.extend(pts),
            None => out.push((inst, pts, c)),
        }
    }
    out.into_iter().map(|g| (g.0, g.1)).collect()
}

fn centroid(j: &[[f32; 3]]) -> [f32; 3] {
    let n = j.len().max(1) as f32;
    let s = j.iter().fold([0.0f32; 3], |a, p| [a[0] + p[0], a[1] + p[1], a[2] + p[2]]);
    [s[0] / n, s[1] / n, s[2] / n]
}

fn dist2h(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    let d = [a[0] - b[0], a[2] - b[2]];
    d[0] * d[0] + d[1] * d[1]
}

/// The main horizontal axis of a set of points (x, z), unit.
fn long_axis(j: &[[f32; 3]]) -> Option<[f32; 2]> {
    let c = centroid(j);
    let (mut xx, mut xz, mut zz) = (0.0f32, 0.0f32, 0.0f32);
    for p in j {
        let (x, z) = (p[0] - c[0], p[2] - c[2]);
        xx += x * x;
        xz += x * z;
        zz += z * z;
    }
    let a = 0.5 * (2.0 * xz).atan2(xx - zz);
    let v = [a.cos(), a.sin()];
    (xx + zz > 1.0).then_some(v)
}

// ------------------------------------------------------------------- pass

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GroundU {
    world_from_pixel: [[f32; 4]; 4],
    pixel_from_world: [[f32; 4]; 4],
    eye: [f32; 4],
    sun: [f32; 4],
    sun_col: [f32; 4],
    size: [f32; 4],
    wet: [f32; 4],
    counts: [f32; 4],
    /// x: last frame's sky texture is valid (1), y: outdoor memory decay
    /// per frame, z: characters in `chars`, w: open sky above the player (1).
    sky: [f32; 4],
    prints: [[f32; 4]; MAX_PRINTS * 2],
    puffs: [[f32; 4]; MAX_PUFFS * 2],
    /// Two entries per character: box low corner, high corner (world).
    chars: [[f32; 4]; MAX_CHARS * 2],
    /// x, y: tile size (pixels), z: columns, w: 1 tiles on (else every
    /// pixel looks at everything).
    tile: [f32; 4],
    /// Per tile: bits of prints 0-31, 32-63, 64-95 and of puffs 0-31.
    tiles: [[u32; 4]; TILE_COLS * TILE_ROWS],
}

/// Screen rectangle (pixels: x0, y0, x1, y1) of a world box around `c`
/// with half sizes `h`; `None` when part of it is behind the eye (then it
/// may cover anything).
fn screen_box(pfw: &[[f32; 4]; 4], c: [f32; 3], h: [f32; 3]) -> Option<[f32; 4]> {
    let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for k in 0..8 {
        let p = [
            c[0] + if k & 1 == 0 { -h[0] } else { h[0] },
            c[1] + if k & 2 == 0 { -h[1] } else { h[1] },
            c[2] + if k & 4 == 0 { -h[2] } else { h[2] },
        ];
        let q = m4::transform(pfw, [p[0], p[1], p[2], 1.0]);
        if q[3] <= 1e-3 {
            return None;
        }
        let (x, y) = (q[0] / q[3], q[1] / q[3]);
        r = [r[0].min(x), r[1].min(y), r[2].max(x), r[3].max(y)];
    }
    Some(r)
}

/// The outdoor memory read back to the CPU (for the ray/path tracers'
/// wet ground), a frame or two late: one 1x1 copy every few frames.
#[derive(Default)]
pub(crate) struct OutdoorReadback {
    buf: Option<gpu::Buffer>,
    /// 0 idle, 1 copied (not yet asked for), 2 asked for (`ready` tells).
    state: u8,
    ready: Arc<std::sync::atomic::AtomicBool>,
    /// The last value read, 0 (indoors) ..1 (outdoors).
    pub value: f32,
    /// Whether a value was read at all.
    pub known: bool,
}

/// Scratch images shared with `volume`: colour copy, depth copy, sky
/// (1x1), a buffer for the depth copy; by 3D area size.
pub(crate) struct Scratch {
    pub w: u32,
    pub h: u32,
    pub colour: gpu::Texture,
    pub depth: gpu::Texture,
    /// 3x1: sky colour/share, open-space share, outdoor memory.
    pub sky: gpu::Texture,
    /// 32x32 view samples fs_sky sums (see `fs_sky_samples`).
    samples: gpu::Texture,
    /// Last frame's `sky` (the outdoor memory reads it).
    sky_prev: gpu::Texture,
    /// Frames drawn with these images (0: `sky_prev` holds nothing yet).
    sky_frames: u32,
    buf: gpu::Buffer,
}

/// Ground effects state between frames.
#[derive(Default)]
pub(crate) struct Ground {
    pub fx: WorldFx,
    pub tracker: Tracker,
    /// The game's footsteps, pushed by the host ([`Renderer::set_ground_steps`]).
    steps_in: Option<GroundSteps>,
    /// CPU copies of model meshes (for where feet are), with the frame
    /// each was last used in.
    pub meshes: HashMap<MeshKey, (Arc<ModelMesh>, u64)>,
    pub up: Option<f32>,
    pub scratch: Option<Scratch>,
    pub layouts: Layouts,
    pub warned: bool,
    frame_no: u32,
    /// Characters this frame (box low, high corners), kept dry.
    chars: Vec<([f32; 3], [f32; 3])>,
    /// Boxes of the model sets noted since the last world fx run (one
    /// instance can come as several sets: every part counts).
    pub(crate) char_boxes: Vec<([f32; 3], [f32; 3])>,
    pub outdoor: OutdoorReadback,
    /// The part of the frame the last ground pass drew (x, y, w, h), for
    /// the colour copy after it; `None`: nothing drawn.
    drawn: Option<[u32; 4]>,
    /// Rain or snow (`precip.rs`), its clock and pass layouts.
    pub weather_in: Option<crate::precip::WeatherNow>,
    pub precip_start: Option<std::time::Instant>,
    pub precip_layouts: Layouts,
    pub precip_warned: bool,
}

/// The sky distance: beyond it a texel counts as sky.
pub(crate) const SKY_DIST: f32 = 9000.0;

impl Renderer {
    /// Whether any world effect is on (`photo_note` then records the 3D).
    pub(crate) fn world_fx_on(&self) -> bool {
        self.ground.fx.effective().any() || self.weather_now().on()
    }

    /// Sets the world effects (F1 > Display > World).
    pub fn set_world_fx(&mut self, fx: WorldFx) {
        self.ground.fx = fx;
        if !fx.footprints && !fx.dust {
            self.ground.tracker = Tracker::default();
        }
    }

    /// Where the host pushes the game's footsteps (from
    /// `sor_machine::footsteps`): dust and prints then follow the game's
    /// own ground (sand, dirt, gravel). Without it, no step dust.
    pub fn set_ground_steps(&mut self, q: GroundSteps) {
        self.ground.steps_in = Some(q);
    }

    /// The world effects as set (not environment overrides).
    pub fn world_fx(&self) -> WorldFx {
        self.ground.fx
    }

    /// Keeps a CPU copy of each model mesh the native frames send (feet
    /// are found from the skinned vertices); unused ones are dropped after
    /// a while.
    pub(crate) fn ground_meshes(&mut self, uploads: Vec<(MeshKey, Arc<ModelMesh>)>) {
        let frame = self.frame;
        for (k, m) in uploads {
            if k.generation == SPECTATOR_GEN || sor_native::street::is_street(k) {
                continue;
            }
            self.ground.meshes.insert(k, (m, frame));
        }
        // Meshes nobody says goodbye to (`SOR_MESH_FORGET=0`); the others
        // go one by one in [`Self::ground_forget`].
        if self.ground.meshes.len() > 3000 {
            let mut used: Vec<u64> = self.ground.meshes.values().map(|e| e.1).collect();
            used.sort_unstable();
            let cut = used[used.len() / 2];
            self.ground.meshes.retain(|_, e| e.1 >= cut);
        }
    }

    /// Lets go of the copies of meshes no frame draws any more. Cloth sends
    /// each part under a new key every tick: kept, they piled up to 3000
    /// and half of them were freed at once, a 10-14 ms wait of the render
    /// thread (every ~25 s in the library, sooner with more cloth in view).
    pub(crate) fn ground_forget(&mut self, keys: &[MeshKey]) {
        for k in keys {
            self.ground.meshes.remove(k);
        }
    }

    /// Notes a character model set (its joints) for footprints and dust.
    pub(crate) fn ground_note_models(&mut self, set: &ModelSet) {
        // Spectators in the stands (the detailed crowd, ~170 sets) leave no
        // prints and stay out of the rain's way: skinning them cost ~1 ms.
        if set.draws.iter().any(|d| d.mesh.generation == SPECTATOR_GEN) {
            return;
        }
        // Street crowds (`sor_native::street`) neither, but the character
        // whose set they are drawn with does.
        let own;
        let set = if set.draws.iter().any(|d| sor_native::street::is_street(d.mesh)) {
            own = ModelSet { instance: set.instance, draws: set.draws.iter().filter(|d| !sor_native::street::is_street(d.mesh)).cloned().collect() };
            &own
        } else {
            set
        };
        let fx = self.ground.fx.effective();
        // Wet ground needs them too: characters stay dry.
        if !(fx.footprints || fx.dust || fx.wet > 0) {
            return;
        }
        static LOG2: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *LOG2.get_or_init(|| std::env::var("SOR_GROUND_LOG").is_ok_and(|v| v == "2")) {
            eprintln!("ground: set {:#x} draws {} joints {:?}", set.instance, set.draws.len(), set.draws.iter().map(|d| d.joints.len()).collect::<Vec<_>>());
        }
        let frame = self.frame;
        if let Some(j) = points_of(set, &mut self.ground.meshes, frame) {
            if fx.wet > 0 && self.ground.char_boxes.len() < 256 {
                let mut lo = [f32::MAX; 3];
                let mut hi = [f32::MIN; 3];
                for p in &j {
                    for k in 0..3 {
                        lo[k] = lo[k].min(p[k]);
                        hi[k] = hi[k].max(p[k]);
                    }
                }
                self.ground.char_boxes.push((lo, hi));
            }
            if !(fx.footprints || fx.dust) {
                return;
            }
            let n = &mut self.ground.tracker.notes;
            match n.iter_mut().find(|(i, _)| *i == set.instance) {
                Some(e) => e.1 = j,
                None => n.push((set.instance, j)),
            }
        }
    }

    /// The frame's 3D view (from the atmosphere's notes), and copies of
    /// the frame buffer and depth into the scratch images. `None`: no 3D
    /// this frame, or a target this cannot use.
    pub(crate) fn world_view(&mut self, enc: &mut gpu::CommandEncoder, b: &mut crate::Batch) -> Option<View> {
        let f = &self.atmos.frame;
        let &((key, zkey), _) = f.counts.iter().max_by_key(|c| c.1)?;
        let (camera, _) = f.camera?;
        let lights = f.lights;
        let t = self.targets.get(&key)?;
        let d = self.depths.get(&zkey)?;
        let (tw, th) = (t.tex.width(), t.tex.height());
        if d._tex.width() != tw || d._tex.height() != th || t.tex.format() != photo::FORMAT {
            return None;
        }
        let v = View::new(key, zkey, (tw, th, t.width, t.height), d.psm, &camera, lights.as_ref(), self.ground.up.unwrap_or(-1.0))?;
        self.ground.up = Some(v.up);
        self.flush(enc, b);
        self.rhi_flush(enc);
        let device = self.device.clone();
        let (w, h) = (v.w, v.h);
        if self.ground.scratch.as_ref().is_none_or(|s| s.w != w || s.h != h) {
            let row = (w * 4).div_ceil(256) * 256;
            self.ground.scratch = Some(Scratch {
                w,
                h,
                colour: photo::image(&device, "ground colour", w, h, photo::FORMAT),
                depth: photo::image(&device, "ground depth", w, h, photo::DEPTH_COPY),
                sky: photo::image(&device, "ground sky", 3, 1, photo::FORMAT),
                sky_prev: photo::image(&device, "ground sky", 3, 1, photo::FORMAT),
                samples: photo::image(&device, "ground sky samples", 32, 32, photo::FORMAT),
                sky_frames: 0,
                buf: device.create_buffer(&gpu::BufferDescriptor {
                    label: Some("ground depth"),
                    size: row as u64 * h as u64,
                    usage: gpu::BufferUsages::COPY_SRC | gpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
            });
        }
        let t = &self.targets[&key];
        let d = &self.depths[&zkey];
        let s = self.ground.scratch.as_ref().expect("made above");
        let ext = gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        enc.copy_texture_to_texture(t.tex.as_image_copy(), s.colour.as_image_copy(), ext);
        if self.wfx_depth_direct() {
            // The passes read the depth buffer itself.
            return Some(v);
        }
        let row = (w * 4).div_ceil(256) * 256;
        let layout = gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) };
        enc.copy_texture_to_buffer(
            gpu::TexelCopyTextureInfo { texture: &d._tex, mip_level: 0, origin: gpu::Origin3d::ZERO, aspect: gpu::TextureAspect::DepthOnly },
            gpu::TexelCopyBufferInfo { buffer: &s.buf, layout },
            ext,
        );
        enc.copy_buffer_to_texture(gpu::TexelCopyBufferInfo { buffer: &s.buf, layout }, s.depth.as_image_copy(), ext);
        Some(v)
    }

    /// Copies the frame buffer into the colour scratch again (after a pass
    /// changed it).
    pub(crate) fn world_recopy(&mut self, enc: &mut gpu::CommandEncoder, v: &View) {
        let (Some(t), Some(s)) = (self.targets.get(&v.key), self.ground.scratch.as_ref()) else { return };
        // Only what the ground pass drew changed.
        let Some(r) = self.ground.drawn else { return };
        if r[2] == 0 || r[3] == 0 {
            return;
        }
        let ext = gpu::Extent3d { width: r[2], height: r[3], depth_or_array_layers: 1 };
        let origin = gpu::Origin3d { x: r[0], y: r[1], z: 0 };
        let mut src = t.tex.as_image_copy();
        src.origin = origin;
        let mut dst = s.colour.as_image_copy();
        dst.origin = origin;
        enc.copy_texture_to_texture(src, dst, ext);
    }

    /// Ground effects, volumetric light and cloud shadows into this
    /// frame's main 3D buffer (after ray tracing, before the atmosphere).
    pub(crate) fn world_fx_run(&mut self, enc: &mut gpu::CommandEncoder, b: &mut crate::Batch) {
        let mut fx = self.ground.fx.effective();
        // Rain (the arena mix's weather): the ground gets wet while it
        // falls, whatever the wet surfaces setting.
        let weather = self.weather_now();
        if weather.kind == 1 && weather.on() {
            fx.wet = fx.wet.max(3);
        }
        if !fx.any() && !weather.on() {
            self.ground.tracker.notes.clear();
            self.ground.char_boxes.clear();
            return;
        }
        if sor_fast::env::var("SOR_GROUND_LOG").is_ok_and(|v| v == "1") {
            let f = &self.atmos.frame;
            eprintln!("ground: frame {} notes {} counts {:?} camera {}", self.frame, self.ground.tracker.notes.len(), f.counts, f.camera.is_some());
        }
        let Some(v) = self.world_view(enc, b) else {
            self.ground.tracker.notes.clear();
            self.ground.char_boxes.clear();
            return;
        };
        let frame = self.frame;
        self.ground.chars = std::mem::take(&mut self.ground.char_boxes);
        self.ground.tracker.update(&fx, v.up, v.eye, frame);
        if let Some(q) = &self.ground.steps_in {
            let steps = std::mem::take(&mut *q.lock().unwrap_or_else(|e| e.into_inner()));
            if sor_fast::env::var("SOR_GROUND_LOG").is_ok_and(|x| x == "1") {
                for st in &steps {
                    eprintln!("ground: game step {:?} ground {} kind {}", st.pos, st.ground, st.kind);
                }
            }
            // Always noted (the fog's floor uses them too); dust only when on.
            {
                self.ground.tracker.steps(&fx, v.up, &steps);
            }
        }
        if sor_fast::env::var("SOR_GROUND_LOG").is_ok_and(|x| x == "1") {
            eprintln!("ground: view up {} eye {:?} sun {:?} prints {:?}", v.up, v.eye, v.sun, self.ground.tracker.prints.first());
            for p in self.ground.tracker.prints.iter().take(3) {
                let q = m4::transform(&v.pfw, [p.pos[0], p.pos[1], p.pos[2], 1.0]);
                eprintln!("ground: print {:?} -> pixel {:.1} {:.1} depth {:e} w {}", p.pos, q[0] / q[3], q[1] / q[3], q[2] / q[3], q[3]);
            }
        }
        self.ground.frame_no = self.ground.frame_no.wrapping_add(1);
        self.gmark(enc, "world fx: copies");
        // The sky colour and share: always (the volume pass reads it too).
        if !self.ground_pass(enc, &v, &fx, true) {
            return;
        }
        self.outdoor_readback(enc);
        self.gmark(enc, "world fx: sky");
        if fx.ground_on() {
            self.ground_pass(enc, &v, &fx, false);
            self.gmark(enc, "world fx: ground");
            if fx.volume > 0 || fx.cloud_shadows {
                self.world_recopy(enc, &v);
            }
        }
        if fx.volume > 0 || fx.cloud_shadows {
            self.volume_run(enc, &v, &fx);
            self.gmark(enc, "world fx: volume");
        }
        if weather.on() {
            // The drops read the whole frame as it is now.
            self.ground.drawn = Some([0, 0, v.w, v.h]);
            self.world_recopy(enc, &v);
            self.precip_run(enc, &v, weather);
        }
        self.fb_copy = None;
        self.work[0] += 1;
    }

    /// The world effects read the frame's depth buffer itself (Vulkan),
    /// not a copy made first (Direct3D 12, or SOR_WFX_DEPTH_COPY=1).
    pub(crate) fn wfx_depth_direct(&self) -> bool {
        matches!(self.scene.rhi.as_ref(), Some(crate::native_scene::Rhi::Vk(_))) && !sor_fast::env::var("SOR_WFX_DEPTH_COPY").is_ok_and(|x| x == "1")
    }

    /// The depth view and shader the world effects use (see
    /// [`Self::wfx_depth_direct`]).
    pub(crate) fn wfx_depth(&self, v: &View, copy: &gpu::Texture, copy_shader: FsShader, direct_shader: FsShader) -> Option<(gpu::TextureView, FsShader)> {
        if self.wfx_depth_direct() {
            let d = self.depths.get(&v.zkey)?;
            Some((d.view.clone(), direct_shader))
        } else {
            Some((photo::view(copy), copy_shader))
        }
    }

    /// How outdoors the view has been lately (the ground pass's outdoor
    /// memory), for the ray/path tracers' wet ground: 1 until a value has
    /// been read.
    pub(crate) fn outdoor_now(&self) -> f32 {
        let o = &self.ground.outdoor;
        if o.known { o.value } else { 1.0 }
    }

    /// Copies the outdoor memory texel to the CPU now and then (a frame or
    /// two late; never waits for the GPU).
    fn outdoor_readback(&mut self, enc: &mut gpu::CommandEncoder) {
        use std::sync::atomic::Ordering;
        let device = self.device.clone();
        let frame_no = self.ground.frame_no;
        let Some(s) = self.ground.scratch.as_ref() else { return };
        let o = &mut self.ground.outdoor;
        match o.state {
            1 => {
                // Copied in an earlier frame's commands, now submitted.
                if let Some(b) = o.buf.as_ref() {
                    o.ready.store(false, Ordering::Release);
                    let r = Arc::clone(&o.ready);
                    b.map_async(gpu::MapMode::Read, .., move |_| r.store(true, Ordering::Release));
                    o.state = 2;
                }
                let _ = device.poll(gpu::PollType::Poll);
            }
            2 => {
                let _ = device.poll(gpu::PollType::Poll);
                if o.ready.load(Ordering::Acquire) {
                    if let Some(b) = o.buf.as_ref() {
                        if let Ok(d) = b.get_mapped_range(..) {
                            let v = crate::f16_to_f32(u16::from_le_bytes([d[0], d[1]]));
                            if v.is_finite() {
                                o.value = v.clamp(0.0, 1.0);
                                o.known = true;
                            }
                        }
                        b.unmap();
                    }
                    o.state = 0;
                }
            }
            _ => {
                if frame_no % 8 != 0 {
                    return;
                }
                let b = o.buf.get_or_insert_with(|| {
                    device.create_buffer(&gpu::BufferDescriptor {
                        label: Some("outdoor readback"),
                        size: 256,
                        usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::MAP_READ,
                        mapped_at_creation: false,
                    })
                });
                enc.copy_texture_to_buffer(
                    gpu::TexelCopyTextureInfo { texture: &s.sky, mip_level: 0, origin: gpu::Origin3d { x: 2, y: 0, z: 0 }, aspect: gpu::TextureAspect::All },
                    gpu::TexelCopyBufferInfo { buffer: b, layout: gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256), rows_per_image: Some(1) } },
                    gpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                );
                o.state = 1;
            }
        }
    }

    /// The ground pass (`sky_only`: just the 1x1 sky colour/share).
    fn ground_pass(&mut self, enc: &mut gpu::CommandEncoder, v: &View, fx: &WorldFx, sky_only: bool) -> bool {
        let tr = &self.ground.tracker;
        let now = tr.now;
        let mut u: GroundU = bytemuck::Zeroable::zeroed();
        u.world_from_pixel = v.wfp;
        u.pixel_from_world = v.pfw;
        u.eye = [v.eye[0], v.eye[1], v.eye[2], v.up];
        if let Some((d, c)) = v.sun {
            u.sun = [d[0], d[1], d[2], 1.0];
            u.sun_col = [c[0], c[1], c[2], SKY_DIST];
        } else {
            u.sun_col[3] = SKY_DIST;
        }
        let view = match sor_fast::env::var("SOR_GROUND_VIEW").as_deref() {
            Ok("marks") => 1.0,
            Ok("wet") => 2.0,
            Ok("sand") => 3.0,
            Ok("pos") => 4.0,
            Ok("alpha") => 5.0,
            Ok("chars") => 6.0,
            _ => 0.0,
        };
        u.size = [v.w as f32, v.h as f32, now % 3600.0, view];
        let steps = if fx.wet >= 2 { 24.0 } else { 14.0 };
        u.wet = [fx.wet as f32, 1.0, steps, fx.footprints as u32 as f32];
        let tiles_on = !sky_only && !sor_fast::env::var("SOR_GROUND_TILES").is_ok_and(|x| x == "0");
        let (sw, sh) = (v.w as f32, v.h as f32);
        let on_screen = |b: &Option<[f32; 4]>| b.is_none_or(|r| r[2] >= 0.0 && r[3] >= 0.0 && r[0] < sw && r[1] < sh);
        // The nearest prints (to the eye) on screen, faded with age.
        // A mark reaches 2 sizes + 20 along the ground, 30 up and down.
        let pbox = |p: &Print| {
            let e = p.size * 2.0 + 20.0;
            screen_box(&v.pfw, p.pos, [e, 30.0, e])
        };
        let mut prints: Vec<(&Print, Option<[f32; 4]>)> = tr.prints.iter().map(|p| (p, pbox(p))).filter(|(_, b)| !tiles_on || on_screen(b)).collect();
        prints.sort_by(|a, b| dist2h(&a.0.pos, &v.eye).total_cmp(&dist2h(&b.0.pos, &v.eye)));
        let np = prints.len().min(MAX_PRINTS);
        let mut boxes: Vec<(usize, Option<[f32; 4]>)> = Vec::new();
        for (i, (p, bx)) in prints.iter().take(np).enumerate() {
            boxes.push((i, *bx));
            let age = now - p.born;
            let alpha = 1.0 - smoothstep(PRINT_LIFE - PRINT_FADE, PRINT_LIFE, age);
            u.prints[i * 2] = [p.pos[0], p.pos[1], p.pos[2], p.size];
            u.prints[i * 2 + 1] = [p.dir[0], p.dir[1], p.kind as f32, alpha.max(0.01) * p.side];
        }
        let radius = |p: &Puff| {
            let t = ((now - p.born) / p.life).clamp(0.0, 1.0);
            (t, p.r0 + (p.r1 - p.r0) * (1.0 - (1.0 - t) * (1.0 - t)))
        };
        let mut puffs: Vec<(&Puff, Option<[f32; 4]>)> =
            tr.puffs.iter().map(|p| (p, screen_box(&v.pfw, p.pos, [radius(p).1; 3]))).filter(|(_, b)| !tiles_on || on_screen(b)).collect();
        puffs.sort_by(|a, b| {
            let da = sub(a.0.pos, v.eye);
            let db = sub(b.0.pos, v.eye);
            dot(da, da).total_cmp(&dot(db, db))
        });
        let nf = puffs.len().min(MAX_PUFFS);
        for (i, (p, bx)) in puffs.iter().take(nf).enumerate() {
            let (t, r) = radius(p);
            u.puffs[i * 2] = [p.pos[0], p.pos[1], p.pos[2], r];
            u.puffs[i * 2 + 1] = [p.density, t, p.seed, 0.0];
            boxes.push((96 + i, *bx));
        }
        // Tiles: which prints / puffs can touch each; the union of the
        // tiles that have any (the pass draws only there when wet ground is
        // off and no debug view is on).
        let full_pass = !tiles_on || fx.wet > 0 || view > 0.0;
        let mut drawn: Option<[u32; 4]> = None;
        if tiles_on {
            let (tw, th) = ((v.w as usize).div_ceil(TILE_COLS).max(1), (v.h as usize).div_ceil(TILE_ROWS).max(1));
            u.tile = [tw as f32, th as f32, TILE_COLS as f32, 1.0];
            let mut lo = [usize::MAX; 2];
            let mut hi = [0usize; 2];
            for (bit, bx) in &boxes {
                let (c0, r0, c1, r1) = match bx {
                    // Grown a little for the shader's 1-pixel neighbours.
                    Some(r) => (
                        ((r[0] - 2.0).max(0.0) as usize / tw).min(TILE_COLS - 1),
                        ((r[1] - 2.0).max(0.0) as usize / th).min(TILE_ROWS - 1),
                        ((r[2] + 2.0).clamp(0.0, sw - 1.0) as usize / tw).min(TILE_COLS - 1),
                        ((r[3] + 2.0).clamp(0.0, sh - 1.0) as usize / th).min(TILE_ROWS - 1),
                    ),
                    None => (0, 0, TILE_COLS - 1, TILE_ROWS - 1),
                };
                for ty in r0..=r1 {
                    for tx in c0..=c1 {
                        u.tiles[ty * TILE_COLS + tx][bit / 32] |= 1 << (bit % 32);
                    }
                }
                lo = [lo[0].min(c0), lo[1].min(r0)];
                hi = [hi[0].max(c1), hi[1].max(r1)];
            }
            if lo[0] != usize::MAX {
                let x0 = (lo[0] * tw) as u32;
                let y0 = (lo[1] * th) as u32;
                let x1 = (((hi[0] + 1) * tw) as u32).min(v.w);
                let y1 = (((hi[1] + 1) * th) as u32).min(v.h);
                drawn = Some([x0, y0, x1 - x0, y1 - y0]);
            }
        }
        if !sky_only {
            if full_pass {
                drawn = Some([0, 0, v.w, v.h]);
            } else if drawn.is_none() {
                // Nothing on screen and no wet ground: no pass at all.
                self.ground.drawn = None;
                return true;
            }
            self.ground.drawn = drawn;
        }
        if sky_only {
            if let Some(s) = self.ground.scratch.as_mut() {
                std::mem::swap(&mut s.sky, &mut s.sky_prev);
                s.sky_frames = s.sky_frames.saturating_add(1);
            }
        }
        let valid = self.ground.scratch.as_ref().is_some_and(|s| s.sky_frames > 1);
        // The outdoor memory falls from 1 to 0 over ~8 s without sky in view
        // (under a roof, or where that is not known).
        u.sky = [valid as u32 as f32, 1.0 / 480.0, 0.0, 0.0];
        // The nearest characters' boxes (wet ground leaves them dry).
        let mut chars: Vec<&([f32; 3], [f32; 3])> = self.ground.chars.iter().collect();
        let mid = |c: &([f32; 3], [f32; 3])| -> [f32; 3] { std::array::from_fn(|k| (c.0[k] + c.1[k]) * 0.5) };
        chars.sort_by(|a, b| dist2h(&mid(a), &v.eye).total_cmp(&dist2h(&mid(b), &v.eye)));
        let nc = chars.len().min(MAX_CHARS);
        for (i, c) in chars.iter().take(nc).enumerate() {
            u.chars[i * 2] = [c.0[0], c.0[1], c.0[2], 0.0];
            u.chars[i * 2 + 1] = [c.1[0], c.1[1], c.1[2], 0.0];
        }
        u.sky[2] = nc as f32;
        // Open sky above the player, though it is not in view (the camera
        // looks down at the street): outdoors.
        u.sky[3] = (self.native.values().next_back().and_then(|f| f.roof) == Some(false)) as u32 as f32;
        if sor_fast::env::var("SOR_GROUND_LOG").is_ok_and(|x| x == "1") && !sky_only {
            eprintln!("ground: chars {nc}");
        }
        u.counts = [if fx.footprints { np as f32 } else { 0.0 }, if fx.dust { nf as f32 } else { 0.0 }, fx.dust as u32 as f32, self.ground.frame_no as f32];

        let device = self.device.clone();
        let Some(s) = self.ground.scratch.as_ref() else { return false };
        let (cv, skv) = (photo::view(&s.colour), photo::view(&s.sky));
        let prev = photo::view(&s.sky_prev);
        let smv = photo::view(&s.samples);
        let Some((dv, sh)) = self.wfx_depth(v, &s.depth, FsShader::Ground, FsShader::GroundZ) else { return false };
        let Some(t) = self.targets.get(&v.key) else { return false };
        let target_view = t.view.clone();
        let Some(mut f) = crate::native_gs::fs_hook(&mut self.scene, &self.device, &self.queue) else {
            if !self.ground.warned {
                eprintln!("sor-render: footprints, dust, wet surfaces and volumetric light need the native full-screen passes (Vulkan or Direct3D 12); they stay off");
                self.ground.warned = true;
            }
            return false;
        };
        let hook: Hook = &mut f;
        let l = &mut self.ground.layouts;
        let ub = bytemuck::bytes_of(&u);
        let ok = if sky_only {
            photo::pass(&device, l, enc, &mut *hook, sh, "fs_sky_samples", (&smv, [32, 32], None), ub, &[(1, &cv), (3, &dv)], true)
                && photo::pass(&device, l, enc, &mut *hook, sh, "fs_sky", (&skv, [3, 1], None), ub, &[(1, &cv), (3, &dv), (4, &prev), (5, &smv)], true)
        } else {
            let r = self.ground.drawn.unwrap_or([0, 0, v.w, v.h]);
            let vp = Some([r[0] as f32, r[1] as f32, r[2] as f32, r[3] as f32]);
            photo::pass(&device, l, enc, &mut *hook, sh, "fs_ground", (&target_view, [v.tw, v.th], vp), ub, &[(1, &cv), (3, &dv), (4, &skv)], true)
        };
        if !ok && !self.ground.warned {
            eprintln!("sor-render: ground effects: a pass could not be drawn natively; they stay off this frame");
            self.ground.warned = true;
        }
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cloth sends its parts under new keys every tick and says goodbye to
    /// the last ones; the copies kept here go with them.
    #[test]
    fn forgotten_meshes_leave_no_copy() {
        let mut r = match Renderer::new(crate::Settings::default()) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("skipping: {e}");
                return;
            }
        };
        let key = |n: u64| MeshKey { addr: 0xc10f_0000, generation: n as u32 + 1 };
        let mut most = 0;
        for n in 0..200u64 {
            let forget = if n > 0 { vec![key(n - 1)] } else { Vec::new() };
            r.add_native(sor_native::NativeFrame { frame: n, uploads: vec![(key(n), ModelMesh::default())], forget, ..Default::default() });
            most = most.max(r.ground.meshes.len());
        }
        assert!(r.ground.meshes.contains_key(&key(199)), "the mesh in use is kept");
        // Up to 16 frames wait to be drawn, each may still need its mesh.
        assert!(most <= 20, "{most} copies kept");
    }

    /// A walker along +x (y down, as the game: up = -1): a body and two
    /// feet that alternate swinging and resting on the ground at y = 0.
    fn walker(t: f32) -> Vec<[f32; 3]> {
        let speed = 150.0;
        let x = t * speed;
        let phase = (t * 2.0).fract();
        // Each foot rests half the cycle; the swinging one moves twice as
        // fast and lifts.
        let foot = |off: f32, z: f32| {
            let p = (phase + off).fract();
            let step = 75.0;
            let base = ((t * 2.0 + off).floor()) * step;
            if p < 0.5 {
                [base, 0.0, z]
            } else {
                let s = (p - 0.5) * 2.0;
                [base + s * step, -8.0 * (s * std::f32::consts::PI).sin(), z]
            }
        };
        let _ = x;
        let l = foot(0.0, -10.0);
        let r = foot(0.5, 10.0);
        let mid = (l[0] + r[0]) * 0.5;
        vec![
            l,
            [l[0], -10.0, l[2]],
            r,
            [r[0], -10.0, r[2]],
            [mid, -50.0, 0.0],
            [mid, -95.0, 0.0],
            [mid, -130.0, 0.0],
            [mid, -160.0, 0.0],
            [mid, -120.0, -20.0],
            [mid, -120.0, 20.0],
        ]
    }

    #[test]
    fn walking_leaves_alternating_prints() {
        let fx = WorldFx { footprints: true, dust: true, ..Default::default() };
        let mut tr = Tracker::default();
        // Drive time by hand: fake `last` so dt is 1/60 s.
        let dt = 1.0 / 60.0;
        for k in 0..240 {
            let t = k as f32 * dt;
            tr.notes.push((0x100, walker(t)));
            tr.update(&fx, -1.0, [0.0, -200.0, -500.0], k as u64);
        }
        let feet: Vec<&Print> = tr.prints.iter().filter(|p| p.kind == 0).collect();
        // ~2 steps per second per foot over 4 s.
        assert!(feet.len() >= 10 && feet.len() <= 20, "{} prints: {:?}", feet.len(), feet);
        assert!(feet.iter().all(|p| p.dir[0] > 0.9), "walking +x");
        let left = feet.iter().filter(|p| p.side < 0.0).count();
        let right = feet.len() - left;
        assert!(left.abs_diff(right) <= 2, "left {left} right {right}");
        // Prints sit on the ground (y = 0 with up = -1: pos.y = -(0 - 2) = 2).
        assert!(feet.iter().all(|p| (p.pos[1] - 2.0).abs() < 3.0), "{feet:?}");
    }

    #[test]
    fn standing_still_leaves_two_prints_at_most() {
        let fx = WorldFx { footprints: true, dust: true, ..Default::default() };
        let mut tr = Tracker::default();
        let pose = walker(0.0);
        for k in 0..120 {
            tr.notes.push((1, pose.clone()));
            tr.update(&fx, -1.0, [0.0, -200.0, -500.0], k as u64);
        }
        assert!(tr.prints.len() <= 2, "{:?}", tr.prints);
        assert!(tr.puffs.is_empty());
    }

    /// A body toppling over on ground `id` (the game reported one step
    /// there first).
    fn fall_on(id: u8) -> Tracker {
        let fx = WorldFx { footprints: true, dust: true, ..Default::default() };
        let mut tr = Tracker::default();
        let dt = 1.0 / 60.0;
        let stand = walker(0.0);
        for k in 0..90 {
            // Topple over 0.5 s from 0.5 s on: heights shrink to the ground.
            let s = ((k as f32 * dt - 0.5) / 0.5).clamp(0.0, 1.0);
            let pose: Vec<[f32; 3]> = stand
                .iter()
                .map(|p| {
                    let hgt = -p[1];
                    [p[0] + hgt * s, -(hgt * (1.0 - s)).max(0.0) - 3.0 * s, p[2]]
                })
                .collect();
            tr.notes.push((7, pose.clone()));
            tr.update(&fx, -1.0, [0.0, -200.0, -500.0], k as u64);
            if k == 2 {
                tr.steps(&fx, -1.0, &[GroundStep { pos: [0.0, 0.0, 0.0], ground: id, kind: 1 }]);
            }
        }
        tr
    }

    #[test]
    fn falling_body_leaves_outline_and_dust() {
        let tr = fall_on(1);
        let body: Vec<&Print> = tr.prints.iter().filter(|p| p.kind == 1).collect();
        assert_eq!(body.len(), 1, "{:?}", tr.prints);
        assert!(body[0].dir[0].abs() > 0.9, "lies along x: {:?}", body[0].dir);
        assert!(!tr.puffs.is_empty());
        // Small: a fallen body's dust stays within about a stride.
        assert!(tr.puffs.iter().all(|p| p.r1 < 40.0), "{:?}", tr.puffs.iter().map(|p| p.r1).collect::<Vec<_>>());
    }

    #[test]
    fn stone_raises_no_dust_and_takes_no_prints() {
        let tr = fall_on(0);
        assert!(tr.prints.is_empty(), "{:?}", tr.prints);
        assert!(tr.puffs.is_empty());
        // A step on sand puffs a little; on stone, not at all.
        let fx = WorldFx { footprints: true, dust: true, ..Default::default() };
        let mut tr = Tracker::default();
        tr.steps(&fx, -1.0, &[GroundStep { pos: [0.0; 3], ground: 0, kind: 1 }]);
        assert!(tr.puffs.is_empty());
        tr.steps(&fx, -1.0, &[GroundStep { pos: [0.0; 3], ground: 1, kind: 1 }]);
        assert!(!tr.puffs.is_empty() && tr.puffs.iter().all(|p| p.r1 < 20.0));
    }

    #[test]
    fn off_records_nothing() {
        let fx = WorldFx::default();
        let mut tr = Tracker::default();
        let dt = 1.0 / 60.0;
        for k in 0..120 {
            tr.notes.push((1, walker(k as f32 * dt)));
            tr.update(&fx, -1.0, [0.0; 3], k as u64);
        }
        assert!(tr.prints.is_empty() && tr.puffs.is_empty());
    }

    #[test]
    fn puddles_match_the_shader_formula() {
        // Deterministic and in range; a fair share of ground is puddle.
        let mut wet = 0;
        for i in 0..100 {
            for j in 0..100 {
                let p = puddle_at(i as f32 * 53.0, j as f32 * 47.0);
                assert!((0.0..=1.0).contains(&p));
                wet += (p > 0.5) as u32;
            }
        }
        assert!(wet > 300 && wet < 6000, "{wet}");
        assert_eq!(wetness_at([0.0; 3], 0), 0.0);
        assert!(wetness_at([0.0; 3], 3) >= 0.8);
    }

    #[test]
    fn shaders_parse() {
        use sor_native_rhi::fs::{GROUND_WGSL, GROUND_Z_WGSL, VOLUME_WGSL, VOLUME_Z_WGSL};
        for (name, src) in [("ground", GROUND_WGSL), ("ground z", GROUND_Z_WGSL), ("volume", VOLUME_WGSL), ("volume z", VOLUME_Z_WGSL)] {
            let m = naga::front::wgsl::parse_str(src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(src)));
            let mut v = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all());
            v.validate(&m).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
    }
}
