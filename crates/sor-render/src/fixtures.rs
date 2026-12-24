//! Light from glowing fixtures (part of F1 "Dynamic lights").
//!
//! The game's own light list (`NativeFrame::lights`) holds few real light
//! sources: in most areas torches, braziers and many fires have no light at
//! all, only their flames, drawn as additive warm sprites by the game's
//! effect code. This finds those flames in what each frame draws (additive,
//! warm-coloured draws on the 3D picture, and native particles), places
//! them in the world (the screen-space ones through the frame's camera,
//! with their depth), groups them into fixtures, and keeps each fixture as
//! a light ([`LightKind::Fire`]) that the dynamic lights trace (shadows,
//! flicker), path tracing lights with and fire embers rise from.
//!
//! A fixture keeps shining a while after its flames leave the screen (the
//! game stops drawing them, but the light still reaches what is in view),
//! and goes when the camera moves far away or the flames are gone for good.
//! Fixtures near one of the game's own fire lights are left to that light.
//!
//! Env: `SOR_FIXTURE_LIGHTS=0|1` overrides (default: with dynamic lights);
//! `SOR_FIXTURE_LOG=1` prints them; `SOR_FIXTURE_ONLY=1` drops the game's
//! point lights (to test the fixtures alone).

use sor_gs::draw::Draw;
use sor_native::lights::{LightKind, PointLight, SceneLights};

use crate::photo::m4;
use crate::Renderer;

/// Flames closer than this join one fixture (world units).
const JOIN: f32 = 140.0;
/// A fixture this close to a game fire light is that light.
const GAME_LIGHT_NEAR: f32 = 300.0;
/// Seconds a fixture keeps shining with no flames drawn (off screen).
const KEEP_UNSEEN: f32 = 20.0;
/// Fixtures further than this from the camera are dropped.
const KEEP_DIST: f32 = 9000.0;
const MAX_FIXTURES: usize = 32;
/// Frames in a row (gaps up to `MAX_GAP` allowed) a fixture's flames must
/// burn before it lights: a fire burns on, a combo of hit sparks or a
/// flash stops.
const MIN_SEEN: u32 = 45;
/// Frames the flames may miss while a fixture is still on probation; a
/// longer gap starts the count again (hit sparks come in bursts).
const MAX_GAP: u32 = 6;
/// How far (`near`) a fixture's flames may wander from where they were
/// first seen while on probation: a fire stays put, hit sparks follow the
/// fighters and fly off.
const MAX_WANDER: f32 = 45.0;

/// One flame sample: world position and its weight.
#[derive(Clone, Copy, Debug)]
struct Sample {
    pos: [f32; 3],
    color: [f32; 3],
    weight: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Fixture {
    pub(crate) pos: [f32; 3],
    color: [f32; 3],
    /// How big the flame is (0..1), from the summed sample weight.
    strength: f32,
    /// Frames since last seen.
    unseen: u32,
    /// Frames it was seen in, in a row: a fixture lights up only once its
    /// flames have burned steadily a while (a hit spark or a flash is not
    /// a fire).
    seen: u32,
    /// Where the flames were when the count started (probation).
    anchor: [f32; 3],
    /// 0..1 fade in/out.
    fade: f32,
    id: u32,
}

#[derive(Default)]
pub(crate) struct Fixtures {
    /// The 3D camera (game form), kept at the RT point: the picture's
    /// per-frame notes are cleared after it, before the flames draw.
    camera: Option<sor_native::items::Camera>,
    samples: Vec<Sample>,
    pub(crate) list: Vec<Fixture>,
    next_id: u32,
}

pub(crate) fn fixtures_on() -> bool {
    match sor_fast::env::var("SOR_FIXTURE_LIGHTS").ok().as_deref().map(str::trim) {
        Some("0" | "off") => false,
        Some("1" | "on") => true,
        _ => crate::native_rt::dynamic_lights_mode() > 0 || crate::embers::embers_on(),
    }
}

/// A warm flame colour (0..255 per channel): clearly red over blue, not grey.
fn warm(c: [f32; 3]) -> bool {
    c[0] > 40.0 && c[0] >= c[1] * 1.08 && c[0] >= c[2] * 1.6 && c[1] >= c[2]
}

/// Unprojects a GS-space point (pixels, offset included, raw depth).
fn unproject(inv: &m4::Mat4, sx: f32, sy: f32, sz: f32) -> Option<[f32; 3]> {
    let p = m4::transform(inv, [sx, sy, sz, 1.0]);
    if p[3].abs() < 1e-12 {
        return None;
    }
    let w = [p[0] / p[3], p[1] / p[3], p[2] / p[3]];
    w.iter().all(|c| c.is_finite()).then_some(w)
}

impl Renderer {
    /// At the RT point (after the 3D scene): keeps the camera the flames
    /// drawn after it are placed with.
    pub(crate) fn fixtures_note_camera(&mut self) {
        if fixtures_on() && self.replay.alpha.is_none() {
            self.fixtures.camera = self.ember_camera();
        }
    }

    /// A GS draw on the 3D picture: its warm additive triangles are flames.
    pub(crate) fn fixture_note(&mut self, d: &Draw) {
        if self.replay.alpha.is_some() || !fixtures_on() {
            return;
        }
        let st = &d.state;
        // Additive: Cs * (As or FIX) + Cd.
        let a = st.alpha;
        if !st.abe || a.a() != 0 || a.b() != 2 || a.d() != 1 || d.vertices.len() < 3 {
            return;
        }
        // World sprites are depth tested; screen overlays (lens flares,
        // glows) are not.
        if !st.test.zte() || st.test.ztst() < 2 {
            return;
        }
        let Some(cam) = self.fixtures.camera.or_else(|| self.ember_camera()) else { return };
        let Some(inv) = m4::invert(&cam.ws) else { return };
        let fix = (a.0 >> 32) as u8 as f32;
        for t in d.vertices.chunks_exact(3) {
            let c: [f32; 3] = std::array::from_fn(|k| t.iter().map(|v| v.rgba[k] as f32).sum::<f32>() / 3.0);
            let alpha = match a.c() {
                0 => t.iter().map(|v| v.rgba[3] as f32).sum::<f32>() / 3.0 / 128.0,
                2 => fix / 128.0,
                _ => 1.0,
            };
            if !warm(c) || alpha < 0.05 {
                continue;
            }
            let cx = t.iter().map(|v| v.x).sum::<f32>() / 3.0 + cam.offset[0];
            let cy = t.iter().map(|v| v.y).sum::<f32>() / 3.0 + cam.offset[1];
            let cz = t.iter().map(|v| v.z as f64).sum::<f64>() as f32 / 3.0;
            let Some(pos) = unproject(&inv, cx, cy, cz) else { continue };
            let weight = (c[0] + c[1]) / 255.0 * alpha.min(1.5);
            if self.fixtures.samples.len() < 4096 {
                self.fixtures.samples.push(Sample { pos, color: c, weight });
            }
        }
    }

    /// Native particles: additive warm ones are flames (world positions).
    pub(crate) fn fixture_note_fx(&mut self, set: &sor_native::fx::FxSet) {
        if self.replay.alpha.is_some() || !fixtures_on() {
            return;
        }
        for d in &set.draws {
            let sor_native::fx::FxDraw::Particles(p) = d else { continue };
            let Some(ga) = p.gs_alpha else { continue };
            let a = sor_gs::regs::Alpha(ga);
            if a.a() != 0 || a.b() != 2 || a.d() != 1 {
                continue;
            }
            for q in &p.particles {
                let c = [q.rgba[0] as f32, q.rgba[1] as f32, q.rgba[2] as f32];
                if warm(c) && self.fixtures.samples.len() < 4096 {
                    let weight = (c[0] + c[1]) / 255.0 * (q.rgba[3] as f32 / 128.0).min(1.5);
                    self.fixtures.samples.push(Sample { pos: [q.pos[0], q.pos[1], q.pos[2]], color: c, weight });
                }
            }
        }
    }

    /// End of a game frame: this frame's flames update the fixtures.
    pub(crate) fn fixtures_end_frame(&mut self) {
        let samples = std::mem::take(&mut self.fixtures.samples);
        let camera = self.fixtures.camera.take().or_else(|| self.ember_camera());
        if sor_fast::env::var("SOR_FIXTURE_LOG").is_ok_and(|v| v == "1") {
            eprintln!("fixtures: frame {} samples {} camera {}", self.frame, samples.len(), camera.is_some());
        }
        if !fixtures_on() {
            self.fixtures.list.clear();
            return;
        }
        let eye = camera.and_then(|c| crate::photo::eye_of(&c.ws));
        self.fixtures.update(samples, eye);
        let f = &self.fixtures;
        if sor_fast::env::var("SOR_FIXTURE_LOG").is_ok_and(|v| v == "1") {
            for x in &f.list {
                eprintln!("fixture {:#x} pos {:?} colour {:?} strength {:.2} unseen {} fade {:.2}", x.id, x.pos, x.color, x.strength, x.unseen, x.fade);
            }
        }
    }

    /// The game's lights plus the fixtures' (skipping fixtures at a game
    /// fire light).
    pub(crate) fn with_fixtures(&self, lights: &mut SceneLights) {
        if !fixtures_on() {
            return;
        }
        // Test switch: only the fixtures (drops the game's point lights).
        if sor_fast::env::var("SOR_FIXTURE_ONLY").is_ok_and(|v| v == "1") {
            lights.points.clear();
        }
        for x in &self.fixtures.list {
            if x.fade <= 0.01 {
                continue;
            }
            let near_game = lights.points.iter().any(|l| l.kind == LightKind::Fire && dist(l.pos, x.pos) < GAME_LIGHT_NEAR);
            if near_game {
                continue;
            }
            // Flame colour to light colour: the game's fire is about
            // [2.0, 0.95, 0.2] (0x80 = 1).
            let mx = x.color[0].max(1.0);
            let k = x.fade * (0.55 + 0.45 * x.strength) * 1.6;
            let color = [k, k * (x.color[1] / mx * 0.7).clamp(0.3, 0.55), k * (x.color[2] / mx * 0.6).clamp(0.05, 0.15)];
            let end = 280.0 + 220.0 * x.strength;
            lights.points.push(PointLight { pos: x.pos, start: end * 0.6, end, color, kind: LightKind::Fire, id: x.id });
        }
    }
}

impl Fixtures {
    /// One game frame's flame samples update the fixtures (`eye`: the
    /// camera position, if known).
    fn update(&mut self, samples: Vec<Sample>, eye: Option<[f32; 3]>) {
        // Group the samples.
        let mut groups: Vec<(Sample, u32)> = Vec::new();
        for s in samples {
            match groups.iter_mut().find(|(g, _)| near(g.pos, s.pos) < JOIN) {
                Some((g, n)) => {
                    let w = g.weight + s.weight;
                    for k in 0..3 {
                        g.pos[k] = (g.pos[k] * g.weight + s.pos[k] * s.weight) / w.max(1e-6);
                        g.color[k] = g.color[k].max(s.color[k]);
                    }
                    g.weight = w;
                    *n += 1;
                }
                None => groups.push((s, 1)),
            }
        }
        // Lone specks (a spark, a reflection) are not fixtures, nor is
        // anything at the camera itself.
        groups.retain(|(g, n)| *n >= 2 && g.weight > 0.6 && eye.is_none_or(|e| dist(e, g.pos) > 120.0));
        let f = self;
        for fx in &mut f.list {
            fx.unseen += 1;
        }
        for (g, _) in groups {
            let strength = (g.weight / 12.0).clamp(0.25, 1.0);
            let room = f.list.len() < MAX_FIXTURES;
            match f.list.iter_mut().find(|x| near(x.pos, g.pos) < JOIN * 1.5) {
                Some(x) => {
                    // On probation, the flames must burn on in one place:
                    // a long gap or a move starts the count again.
                    if x.seen < MIN_SEEN && (x.unseen > MAX_GAP || near(x.anchor, g.pos) > MAX_WANDER) {
                        x.seen = 0;
                        x.anchor = g.pos;
                        x.pos = g.pos;
                    }
                    // Smooth, so the light does not jump with the flames.
                    for k in 0..3 {
                        x.pos[k] += (g.pos[k] - x.pos[k]) * 0.1;
                        x.color[k] += (g.color[k] - x.color[k]) * 0.1;
                    }
                    x.strength += (strength - x.strength) * 0.1;
                    x.unseen = 0;
                    x.seen = x.seen.saturating_add(1);
                }
                None if room => {
                    f.next_id = f.next_id.wrapping_add(1);
                    f.list.push(Fixture { pos: g.pos, color: g.color, strength, unseen: 0, seen: 1, anchor: g.pos, fade: 0.0, id: 0xf1c0_0000 | f.next_id });
                }
                None => {}
            }
        }
        let keep = (KEEP_UNSEEN * 60.0) as u32;
        for x in &mut f.list {
            let target = if x.unseen < keep && x.seen >= MIN_SEEN { 1.0 } else { 0.0 };
            x.fade += (target - x.fade).clamp(-1.0 / 30.0, 1.0 / 20.0);
        }
        // Flames that never burned steadily go after a second.
        f.list.retain(|x| (x.unseen < keep || x.fade > 0.0) && (x.seen >= MIN_SEEN || x.unseen < 60) && eye.is_none_or(|e| dist(e, x.pos) < KEEP_DIST));
    }
}

/// Distance with the height counted at 0.4: one fire's flames stack up
/// (y is up or down in every area).
fn near(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (0.4 * (a[1] - b[1])).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unproject_inverts_a_projection() {
        // A simple perspective: x' = 2048 + 300 x / z, y' = 2048 - 300 y / z,
        // depth = 1e6 / z, as Ws columns (c, r).
        let ws: m4::Mat4 = [[300.0, 0.0, 0.0, 0.0], [0.0, -300.0, 0.0, 0.0], [2048.0, 2048.0, 0.0, 1.0], [0.0, 0.0, 1e6, 0.0]];
        let p = [120.0, 45.0, 900.0, 1.0];
        let s = m4::transform(&ws, p);
        let inv = m4::invert(&ws).unwrap();
        let w = unproject(&inv, s[0] / s[3], s[1] / s[3], s[2] / s[3]).unwrap();
        for k in 0..3 {
            assert!((w[k] - p[k]).abs() < 0.05, "{w:?}");
        }
    }

    /// A few flame samples around `at` (one frame's flames).
    fn flames(at: [f32; 3], jitter: f32) -> Vec<Sample> {
        (0..6)
            .map(|i| {
                let a = i as f32 * 1.1 + jitter;
                Sample { pos: [at[0] + 8.0 * a.cos(), at[1] + 10.0 + 5.0 * i as f32, at[2] + 8.0 * a.sin()], color: [200.0, 120.0, 30.0], weight: 1.2 }
            })
            .collect()
    }

    fn lit(f: &Fixtures) -> usize {
        f.list.iter().filter(|x| x.fade > 0.01).count()
    }

    #[test]
    fn a_steady_fire_lights_up() {
        let mut f = Fixtures::default();
        let eye = Some([0.0, 150.0, -1500.0]);
        for n in 0..120 {
            // Flame sprites flicker: now and then a frame with none.
            let s = if n % 9 == 4 { Vec::new() } else { flames([300.0, 0.0, 200.0], n as f32 * 0.7) };
            f.update(s, eye);
        }
        assert_eq!(lit(&f), 1, "{:?}", f.list);
    }

    #[test]
    fn hit_sparks_in_a_fight_are_no_fire() {
        // Arena fight (Dec 21 bug report): a burst of warm hit sparks every
        // ~20 frames for a minute, where the fighters are, then 20 s of
        // nothing. No fixture may light (no embers, no firelight).
        let mut f = Fixtures::default();
        let eye = Some([0.0, 150.0, -1500.0]);
        for n in 0..3600u32 {
            let hit = n % 20;
            let s = if hit < 12 {
                // Sparks fly out and fall from the hit point; the fighters
                // shuffle about.
                let at = [100.0 + 40.0 * (n as f32 / 300.0).sin(), 100.0 - 6.0 * hit as f32, 50.0 + 8.0 * hit as f32];
                flames(at, n as f32)
            } else {
                Vec::new()
            };
            f.update(s, eye);
            assert_eq!(lit(&f), 0, "frame {n}: {:?}", f.list);
        }
        // A long combo with sparks every frame but flying about: still none.
        for n in 0..120u32 {
            let at = [100.0 + 30.0 * (n % 4) as f32, 100.0 - 5.0 * (n % 10) as f32, 50.0 + 20.0 * (n % 3) as f32];
            f.update(flames(at, n as f32), eye);
            assert_eq!(lit(&f), 0, "combo frame {n}: {:?}", f.list);
        }
    }

    #[test]
    fn flame_colours_are_warm_and_grey_is_not() {
        assert!(warm([141.0, 96.0, 22.0]));
        assert!(warm([136.0, 64.0, 6.0]));
        assert!(!warm([80.0, 80.0, 80.0]));
        assert!(!warm([35.0, 44.0, 49.0]));
    }
}
