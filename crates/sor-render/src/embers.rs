//! Fire embers (F1 Display "Fire embers") and the fire flicker switch
//! (F1 Display "Fire flicker").
//!
//! Embers: glowing sparks that rise from the game's fires, drawn by the
//! renderer only (the game never sees them, so game RAM stays the same).
//! The fires come from the game's light list (`NativeFrame::lights`, read by
//! `sor_machine::native::lights`) and the fixtures: every big warm point
//! light ([`LightKind::Fire`] reaching at least `reach`, 400 units: camp
//! fires, braziers) near the camera spawns sparks. Candles, oil lamps and
//! small torches (reach 250-350) give light but no sparks. A small CPU
//! simulation moves them (rise, drag, turbulence, cooling from orange to
//! red), and each spark is drawn as a short additive streak along its
//! motion, facing the camera, through the native effects path
//! ([`FxDraw::Strip`]), at the same point as the sky and world effects (after
//! the 3D scene, before fog and post). In-between frames (`pc_frame`) move
//! them on too, so they stay smooth at high frame rates.
//!
//! Env: `SOR_EMBERS=0|1` and `SOR_FIRE_FLICKER=0|1` override the settings;
//! `SOR_EMBERS_TUNE=rate,life,rise,size,bright,reach` (comma separated `key=value`);
//! `SOR_EMBERS_LOG=1`; `SOR_EMBERS_DT` pins the time step (tests).

use std::sync::atomic::{AtomicU8, Ordering};

use sor_gs::LocalMemory;
use sor_native::fx::{FxDraw, FxSet, StripDraw, StripVertex};
use sor_native::items::{Blend, Camera, DepthTest, Filter, Material, TargetKey, TexFunc};
use sor_native::lights::LightKind;
use sor_gs::draw::NativeCtx;

use crate::{Batch, Renderer};

/// 0 off, 1 on, 255 unset (then the default).
static EMBERS: AtomicU8 = AtomicU8::new(255);
static FLICKER: AtomicU8 = AtomicU8::new(255);
static STABLE: AtomicU8 = AtomicU8::new(255);

fn env_switch(name: &'static str) -> Option<bool> {
    match sor_fast::env::var(name).ok().as_deref().map(str::trim) {
        Some("0" | "off") => Some(false),
        Some("1" | "on") => Some(true),
        _ => None,
    }
}

/// Fire embers on (`SOR_EMBERS`, else the setting; off until set).
pub fn embers_on() -> bool {
    env_switch("SOR_EMBERS").unwrap_or(EMBERS.load(Ordering::Relaxed) == 1)
}

/// Stable lighting on (`SOR_STABLE_LIGHTS`, else the setting; on until
/// set): the ray-traced character lights hold still while the character
/// walks (`sor_native::rt::game::dynlights`).
pub fn stable_lights_on() -> bool {
    env_switch("SOR_STABLE_LIGHTS").unwrap_or(STABLE.load(Ordering::Relaxed) != 0)
}

/// Fire flicker on (`SOR_FIRE_FLICKER`, else the setting; on until set).
pub fn fire_flicker_on() -> bool {
    env_switch("SOR_FIRE_FLICKER").unwrap_or(FLICKER.load(Ordering::Relaxed) != 0)
}

impl Renderer {
    /// Fire embers (F1 "Fire embers"). The game side
    /// (`sor_machine::native::lights`) must be on too, or there are no fires.
    pub fn set_embers(&mut self, on: bool) {
        EMBERS.store(on as u8, Ordering::Relaxed);
    }

    /// Stable lighting (F1 "Stable lighting"): off lets the ray-traced
    /// light swing with the character as the game aims it.
    pub fn set_stable_lighting(&mut self, on: bool) {
        STABLE.store(on as u8, Ordering::Relaxed);
    }

    /// Fire flicker (F1 "Fire flicker"): the traced fires and the path
    /// tracer's fires flicker; off keeps them steady.
    pub fn set_fire_flicker(&mut self, on: bool) {
        FLICKER.store(on as u8, Ordering::Relaxed);
    }
}

#[derive(Clone, Copy)]
struct Tune {
    /// Sparks per second per fire.
    rate: f32,
    /// Seconds a spark lives (mean).
    life: f32,
    /// Rise speed (units per second, mean).
    rise: f32,
    /// Streak width (units).
    size: f32,
    /// Brightness (1 = full vertex colour).
    bright: f32,
    /// Smallest fire (its light's reach, units) that throws sparks: a
    /// wood fire, not a candle or an oil lamp.
    reach: f32,
}

impl Tune {
    fn from_env() -> Tune {
        let mut t = Tune { rate: 32.0, life: 2.6, rise: 95.0, size: 2.2, bright: 1.0, reach: 400.0 };
        if let Ok(s) = sor_fast::env::var("SOR_EMBERS_TUNE") {
            for kv in s.split(',') {
                let Some((k, v)) = kv.split_once('=') else { continue };
                let Ok(v) = v.trim().parse::<f32>() else { continue };
                match k.trim() {
                    "rate" => t.rate = v,
                    "life" => t.life = v,
                    "rise" => t.rise = v,
                    "size" => t.size = v,
                    "bright" => t.bright = v,
                    "reach" => t.reach = v,
                    _ => {}
                }
            }
        }
        t
    }
}

#[derive(Clone, Copy)]
struct Ember {
    pos: [f32; 3],
    vel: [f32; 3],
    age: f32,
    life: f32,
    seed: f32,
}

/// Embers that rise further than this from the camera are not simulated.
const MAX_DIST: f32 = 9000.0;
const MAX_EMBERS: usize = 600;

#[derive(Default)]
pub(crate) struct Embers {
    sparks: Vec<Ember>,
    /// Spawn credit per fire (light id).
    credit: Vec<(u32, f32)>,
    last: Option<std::time::Instant>,
    time: f32,
    rng: u32,
    tune: Option<Tune>,
    /// World up sign (+1 y up).
    up: f32,
    /// Sparks drawn last frame (stats).
    pub(crate) drawn: u32,
}

impl Embers {
    fn rand(&mut self) -> f32 {
        // xorshift32
        let mut x = if self.rng == 0 { 0x9e37_79b9 } else { self.rng };
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Moves the sparks on by `dt` and spawns new ones at `fires`
    /// (position, light id, reach).
    fn step(&mut self, dt: f32, fires: &[([f32; 3], u32)], eye: [f32; 3]) {
        let tu = *self.tune.get_or_insert_with(Tune::from_env);
        let up = self.up;
        self.time += dt;
        let t = self.time;
        // Move: buoyancy fades, drag, a swirling sideways drift.
        for e in &mut self.sparks {
            e.age += dt;
            let s = e.seed * 37.0;
            let sx = (t * 2.3 + s).sin() + 0.5 * (t * 5.1 + s * 1.7).sin();
            let sz = (t * 1.9 + s * 2.3).cos() + 0.5 * (t * 4.7 + s * 0.6).cos();
            e.vel[0] += sx * 70.0 * dt;
            e.vel[2] += sz * 70.0 * dt;
            e.vel[1] += up * 20.0 * dt;
            let drag = (1.0 - 0.9 * dt).max(0.0);
            for v in &mut e.vel {
                *v *= drag;
            }
            for k in 0..3 {
                e.pos[k] += e.vel[k] * dt;
            }
        }
        self.sparks.retain(|e| e.age < e.life);
        // Spawn.
        self.credit.retain(|(id, _)| fires.iter().any(|f| f.1 == *id));
        for &(pos, id) in fires {
            let d2: f32 = (0..3).map(|k| (pos[k] - eye[k]).powi(2)).sum();
            if d2 > MAX_DIST * MAX_DIST {
                continue;
            }
            let c = match self.credit.iter_mut().find(|c| c.0 == id) {
                Some(c) => c,
                None => {
                    self.credit.push((id, 0.0));
                    self.credit.last_mut().expect("pushed")
                }
            };
            c.1 = (c.1 + tu.rate * dt).min(8.0);
            let n = c.1.floor();
            c.1 -= n;
            for _ in 0..n as u32 {
                if self.sparks.len() >= MAX_EMBERS {
                    break;
                }
                let a = self.rand() * std::f32::consts::TAU;
                let r = self.rand().sqrt() * 28.0;
                let h = 15.0 + self.rand() * 45.0;
                let rise = tu.rise * (0.6 + 0.8 * self.rand());
                let side = 30.0 * self.rand();
                let b = self.rand() * std::f32::consts::TAU;
                let life = tu.life * (0.5 + self.rand());
                let seed = self.rand();
                self.sparks.push(Ember {
                    pos: [pos[0] + a.cos() * r, pos[1] + up * h, pos[2] + a.sin() * r],
                    vel: [b.cos() * side, up * rise, b.sin() * side],
                    age: 0.0,
                    life,
                    seed,
                });
            }
        }
    }

    /// The sparks as one strip of streaks facing `eye`.
    fn strip(&self, eye: [f32; 3]) -> Vec<StripVertex> {
        let tu = self.tune.unwrap_or_else(Tune::from_env);
        let mut out = Vec::with_capacity(self.sparks.len() * 4);
        for e in &self.sparks {
            let u = e.age / e.life;
            // Fade in fast, cool and fade out; a twinkle.
            let fade = (e.age / 0.12).min(1.0) * (1.0 - u).powf(1.4);
            let tw = 0.75 + 0.25 * (self.time * 13.0 + e.seed * 50.0).sin();
            let k = (fade * tw * tu.bright).clamp(0.0, 1.0);
            // Hot yellow-orange to deep red.
            let hot = [255.0, 150.0, 30.0];
            let cold = [230.0, 50.0, 5.0];
            let c: [f32; 3] = std::array::from_fn(|i| (hot[i] + (cold[i] - hot[i]) * u.min(1.0)) * k);
            let speed = (e.vel[0] * e.vel[0] + e.vel[1] * e.vel[1] + e.vel[2] * e.vel[2]).sqrt();
            if speed < 1e-3 || k <= 0.01 {
                continue;
            }
            let axis = e.vel.map(|v| v / speed);
            let len = (speed * 0.09).clamp(4.0, 16.0);
            let to_eye = sub(eye, e.pos);
            let mut side = cross(axis, to_eye);
            let sl = dot(side, side).sqrt();
            if sl < 1e-4 {
                continue;
            }
            let w = tu.size * 0.5 * (1.0 - 0.4 * u);
            side = side.map(|s| s / sl * w);
            let head = e.pos;
            let tail = sub(e.pos, axis.map(|a| a * len));
            let rgb = |s: f32| [(c[0] * s) as u8, (c[1] * s) as u8, (c[2] * s) as u8];
            let ct = rgb(0.35);
            let ch = rgb(1.0);
            let v = |p: [f32; 3], c: [u8; 3], flag: u8| StripVertex { pos: p, st: [0, 0], rgbf: [c[0], c[1], c[2], flag] };
            out.push(v(sub(tail, side), ct, 2));
            out.push(v(add(tail, side), ct, 2));
            out.push(v(sub(head, side), ch, 0));
            out.push(v(add(head, side), ch, 0));
        }
        out
    }
}

/// The fires that throw sparks: warm lights reaching at least `reach`
/// (wood fires; candles and oil lamps reach less).
fn spark_fires(lights: &sor_native::lights::SceneLights, reach: f32) -> Vec<([f32; 3], u32)> {
    lights.points.iter().filter(|l| l.kind == LightKind::Fire && l.end >= reach).map(|l| (l.pos, l.id)).collect()
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

impl Renderer {
    /// The game's camera as it was before the renderer's view changes
    /// (`native_scene::widen` with the same squeeze and field of view,
    /// undone), so `draw_fx` can apply them once.
    pub(crate) fn ember_camera(&self) -> Option<Camera> {
        let (mut c, _) = self.atmos.frame.camera?;
        let st = self.settings;
        let squeeze = if st.widescreen {
            let a = st.aspect;
            if a.is_finite() && a > 0.0 { ((4.0 / 3.0) / a).clamp(0.375, 1.0) } else { 0.75 }
        } else {
            1.0
        };
        let fov = st.fov.max(0.1);
        let (kx, ky) = (squeeze / fov, 1.0 / fov);
        if kx != 1.0 || ky != 1.0 {
            crate::native_scene::widen(&mut c.wc, &mut c.ws, 1.0 / kx, 1.0 / ky);
        }
        Some(c)
    }

    /// Moves the embers on and draws them into the 3D picture. Called at
    /// each RT point (after the 3D scene), with that point's GS context.
    pub(crate) fn embers_run(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, ctx: &NativeCtx, mem: &LocalMemory) {
        self.fixtures_note_camera();
        self.smoke_note_camera();
        self.sand_run(enc, b, ctx, mem);
        if !embers_on() {
            if !self.embers.sparks.is_empty() {
                self.embers = Embers::default();
            }
            return;
        }
        let now = std::time::Instant::now();
        // `SOR_EMBERS_DT` pins the step (seconds), for tests.
        let fixed = sor_fast::env::var("SOR_EMBERS_DT").ok().and_then(|v| v.trim().parse::<f32>().ok());
        let dt = fixed.unwrap_or_else(|| self.embers.last.map_or(0.0, |l| now.duration_since(l).as_secs_f32())).clamp(0.0, 0.1);
        self.embers.last = Some(now);
        let Some(camera) = self.ember_camera() else { return };
        let Some(eye) = crate::photo::eye_of(&camera.ws) else { return };
        // World up: a world-up step moves up the screen.
        if self.embers.up == 0.0 || camera.ws[1][1].abs() > 1e-6 {
            self.embers.up = if camera.ws[1][1] < 0.0 { 1.0 } else { -1.0 };
        }
        let mut lights = self.native.values().next_back().map(|f| f.lights.clone()).unwrap_or_default();
        // Torches and braziers the game gave no light (`fixtures`).
        self.with_fixtures(&mut lights);
        let reach = self.embers.tune.get_or_insert_with(Tune::from_env).reach;
        let fires = spark_fires(&lights, reach);
        self.embers.step(dt, &fires, eye);
        let verts = self.embers.strip(eye);
        self.embers.drawn = (verts.len() / 4) as u32;
        if sor_fast::env::var("SOR_EMBERS_LOG").is_ok_and(|v| v == "1") {
            eprintln!("embers: frame {} fires {} sparks {} drawn {} up {} eye {:?}", self.frame, fires.len(), self.embers.sparks.len(), self.embers.drawn, self.embers.up, eye);
        }
        if verts.is_empty() {
            return;
        }
        let material = Material {
            texture: None,
            filter: Filter::Linear,
            tfx: TexFunc::Modulate,
            tcc: false,
            blend: Blend::AddFix(0x80),
            depth_test: DepthTest::GreaterEqual,
            depth_write: false,
            alpha_ref: None,
            fog: None,
            repeat: false,
            alpha_fail: false,
        };
        let draw = StripDraw { camera, material, gs_alpha: Some(0x80_0000_0068), alpha_rgb_only: None, clip: true, verts };
        let target = TargetKey {
            fbp: ctx.frame.fbp() as _,
            fbw: ctx.frame.fbw() as _,
            psm: ctx.frame.psm() as _,
            zbuf: Some((ctx.zbuf.zbp() as _, ctx.zbuf.psm() as _)),
        };
        let set = FxSet { instance: 0xe3be_0000, draws: vec![FxDraw::Strip(draw)], target };
        self.draw_fx(enc, b, &set, ctx, mem);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candles_and_lamps_throw_no_sparks() {
        use sor_native::lights::{PointLight, SceneLights};
        let fire = |end: f32, id: u32| PointLight { pos: [0.0; 3], start: end * 0.6, end, color: [2.0, 1.0, 0.2], kind: LightKind::Fire, id };
        let mut l = SceneLights::default();
        // Campfire (500), brazier (400), candle (250), small torch fixture (335).
        l.points = vec![fire(500.0, 1), fire(400.0, 2), fire(250.0, 3), fire(335.0, 4)];
        let ids: Vec<u32> = spark_fires(&l, 400.0).iter().map(|f| f.1).collect();
        assert_eq!(ids, vec![1, 2]);
    }

    #[test]
    fn sparks_rise_cool_and_die() {
        let mut e = Embers { up: 1.0, ..Default::default() };
        let fire = [([100.0, 0.0, 50.0], 7u32)];
        for _ in 0..60 {
            e.step(1.0 / 60.0, &fire, [0.0, 200.0, -1000.0]);
        }
        assert!(e.sparks.len() > 5, "spawned {}", e.sparks.len());
        assert!(e.sparks.iter().all(|s| s.pos[1] > 0.0), "all above the fire");
        let v = e.strip([0.0, 200.0, -1000.0]);
        assert_eq!(v.len() % 4, 0);
        assert!(!v.is_empty());
        // No fires: they all burn out.
        for _ in 0..600 {
            e.step(1.0 / 60.0, &[], [0.0, 200.0, -1000.0]);
        }
        assert!(e.sparks.is_empty());
    }
}
