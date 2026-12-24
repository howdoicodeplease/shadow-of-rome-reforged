//! Realistic fire smoke (F1 > Display > World > Smoke look): finds the
//! smoke among the game's effect draws and turns it into lit balls of smoke
//! ([`sor_native::smoke`]), drawn in the same place in the draw order.
//!
//! The game projects each puff itself and hands over a screen-space square,
//! so this puts it back into the world (the frame's camera and the square's
//! depth), and follows each puff from tick to tick (it moves little and
//! turns steadily), so every puff keeps its own shape and a frame between
//! two ticks shows it where it was at that moment, from that moment's
//! camera.
//!
//! The sand drifting through the arenas is drawn from the game's list of it
//! (`NativeFrame::sand`) instead: the game leaves out a puff once its middle
//! is behind the camera, and smoke this close to it is not drawn, so the
//! clouds came and went as the camera circled the player.
//!
//! `SOR_SMOKE_LOOK=original|realistic` wins over the setting;
//! `SOR_SMOKE_LOG=1` prints what was found.
//!
//! A child of `native_scene`.

use sor_fast::HashMap;
use std::sync::{Arc, OnceLock};

use sor_gs::draw::{Draw, NativeCtx};
use sor_gs::LocalMemory;
use sor_native::fx::{FxDraw, FxSet, FxVertex};
use sor_native::items::{Camera, TargetKey};
use sor_native::lights::{flicker, LightKind};
use sor_native::smoke::{self, Puff, SandPuff, SmokeDraw};

use crate::photo::m4;
use crate::{Batch, Renderer};

/// The game's smoke puff: its effect texture (by content, the same in every
/// area) and the cell of it in texels. (Fires, torches and burning ships
/// all use it, and so does dust, tinted like sand: `smoke::heat`.)
const TEXTURE: u64 = 0x9fd4_f3f6_8825_5259;
const CELL: [f32; 4] = [0.0, 64.0, 96.0, 160.0];
/// `ALPHA`: (Cs - Cd) * As + Cd. (The glow of torches adds instead.)
const BLEND: u64 = 0x44;
/// The ball's radius from the square's half diagonal: the painted puff
/// fills about this much of its cell.
const BALL: f32 = 0.85;
/// A new puff matches one of the last tick this close to where it should
/// be, in radii.
const NEAR: f32 = 0.35;
/// A square of the game's is one of the sand it keeps when, seen from the
/// eye, its middle is this close to it (world units; a tick's drift is
/// about 2). Along the view it may be up to `SAND_DEEP` of the distance
/// nearer or farther: the game pulls some sources' puffs to the camera.
const SAND_NEAR: f32 = 12.0;
const SAND_DEEP: f32 = 0.2;

#[derive(Clone, Copy)]
struct Tracked {
    puff: Puff,
    /// Which way the square is turned (radians), a second sign that it is
    /// the same puff.
    angle: f32,
    vel: [f32; 3],
    matched: bool,
}

/// Where a fire's smoke rises from, kept steady while puffs come and go.
#[derive(Clone, Copy)]
struct Source {
    pos: [f32; 3],
    size: f32,
    hot: f32,
    seen: u64,
    id: u32,
}

struct Kept {
    draw: SmokeDraw,
    vel: Vec<[f32; 3]>,
}

#[derive(Default)]
pub(crate) struct Smoke {
    /// The setting.
    on: bool,
    /// The view the effects of this picture are drawn with (game form).
    camera: Option<Camera>,
    /// The tick `now` and `kept` belong to.
    frame: u64,
    before: Vec<Tracked>,
    now: Vec<Tracked>,
    /// This tick's smoke by command index, for frames between ticks.
    kept: HashMap<usize, Kept>,
    sources: Vec<Source>,
    next: u32,
    time: f32,
    sand: Sand,
}

/// The arena's drifting sand, from tick to tick.
#[derive(Default)]
struct Sand {
    frame: u64,
    time: f32,
    puffs: Vec<SandPuff>,
    /// How far each went in the last tick.
    vel: Vec<[f32; 3]>,
    /// It was drawn into this picture: the game's own squares of it go.
    drawn: bool,
}

impl Sand {
    fn step(&mut self, frame: u64, now: &[SandPuff]) {
        if self.frame == frame {
            return;
        }
        let steps = frame.saturating_sub(self.frame);
        self.frame = frame;
        self.time += steps.min(2) as f32 / 60.0;
        // The same place in the game's memory is the same puff until it
        // dies; the next one there starts back at the source.
        self.vel = now
            .iter()
            .map(|s| {
                let was = self.puffs.iter().find(|p| p.id == s.id && dist2(p.pos, s.pos) < SAND_NEAR * SAND_NEAR);
                was.filter(|_| steps == 1).map_or([0.0; 3], |p| std::array::from_fn(|k| s.pos[k] - p.pos[k]))
            })
            .collect();
        self.puffs.clear();
        self.puffs.extend_from_slice(now);
    }

    fn has(&self, pos: [f32; 3], eye: [f32; 3]) -> bool {
        self.drawn
            && self.puffs.iter().any(|p| {
                let far = dist2(p.pos, eye).sqrt().max(1.0);
                let k = far / dist2(pos, eye).sqrt().max(1.0);
                let at: [f32; 3] = std::array::from_fn(|n| eye[n] + (pos[n] - eye[n]) * k);
                (k - 1.0).abs() < SAND_DEEP && dist2(p.pos, at) < SAND_NEAR * SAND_NEAR
            })
    }
}

/// `SOR_SMOKE_LOOK`.
fn look_env() -> Option<bool> {
    static V: OnceLock<Option<bool>> = OnceLock::new();
    *V.get_or_init(|| match std::env::var("SOR_SMOKE_LOOK").ok()?.trim() {
        "original" | "0" | "off" => Some(false),
        "realistic" | "1" | "on" => Some(true),
        _ => None,
    })
}

/// The noise atlas, made once on a thread of its own (some tens of
/// milliseconds); until it is there the game's smoke is drawn.
fn noise() -> Option<Arc<Vec<u8>>> {
    static N: OnceLock<Arc<Vec<u8>>> = OnceLock::new();
    static STARTED: OnceLock<bool> = OnceLock::new();
    let threaded = *STARTED.get_or_init(|| {
        std::thread::Builder::new().name("smoke noise".into()).spawn(|| N.set(Arc::new(smoke::noise_atlas()))).is_ok()
    });
    if !threaded {
        return None;
    }
    N.get().cloned()
}

/// A stable pseudo-random offset for puff `n`.
fn seed(n: u32) -> [f32; 3] {
    let f = |k: f64| ((n as f64 * k) % 1.0) as f32;
    [f(0.754_877_666), f(0.569_840_291), f(0.362_091_547)]
}

fn dist2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum()
}

/// Smallest turn between two angles (a square looks the same only after a
/// full turn: its puff is not symmetric).
fn turn(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(std::f32::consts::TAU);
    d.min(std::f32::consts::TAU - d)
}

/// Whether a draw is the game's fire smoke: squares of the puff's cell.
fn is_smoke(d: &Draw, verts: &[FxVertex], mem: &LocalMemory) -> bool {
    let s = &d.state;
    if !s.abe || s.alpha.0 & 0xff != BLEND || !s.tme || verts.is_empty() || verts.len() % 6 != 0 || !s.test.zte() {
        return false;
    }
    if verts.iter().any(|v| {
        let [u, w] = v.st;
        !((u - CELL[0]).abs() < 1.0 || (u - CELL[2]).abs() < 1.0) || !((w - CELL[1]).abs() < 1.0 || (w - CELL[3]).abs() < 1.0)
    }) {
        return false;
    }
    d.texture.as_ref().is_some_and(|t| t.get(mem).id == TEXTURE)
}

impl Smoke {
    /// Follows the puffs of one draw from the last tick.
    fn track(&mut self, found: Vec<(Puff, f32)>) -> (Vec<Puff>, Vec<[f32; 3]>) {
        let mut puffs = Vec::with_capacity(found.len());
        let mut vels = Vec::with_capacity(found.len());
        for (mut p, angle) in found {
            let score = |t: &Tracked| {
                let at: [f32; 3] = std::array::from_fn(|k| t.puff.pos[k] + t.vel[k]);
                let grow = (p.radius / t.puff.radius.max(1e-3) - 1.0).abs();
                let far = dist2(at, p.pos).sqrt() / p.radius.max(1e-3);
                (far < NEAR && grow < 0.2).then_some(far + turn(angle, t.angle) * 0.5 + grow)
            };
            let best = self
                .before
                .iter()
                .enumerate()
                .filter(|(_, t)| !t.matched)
                .filter_map(|(i, t)| score(t).map(|s| (i, s)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let vel = match best {
                Some((i, _)) => {
                    let t = &mut self.before[i];
                    t.matched = true;
                    p.seed = t.puff.seed;
                    std::array::from_fn(|k| p.pos[k] - t.puff.pos[k])
                }
                None => {
                    self.next = self.next.wrapping_add(1);
                    p.seed = seed(self.next);
                    [0.0; 3]
                }
            };
            self.now.push(Tracked { puff: p, angle, vel, matched: false });
            puffs.push(p);
            vels.push(vel);
        }
        (puffs, vels)
    }

    /// The fire under a draw's puffs: where the youngest (still glowing)
    /// ones are, else the lowest; eased over time.
    fn source(&mut self, puffs: &[Puff], up: f32) -> Source {
        let hot = |p: &Puff| ((p.color[0] - p.color[2]) / 0.6).clamp(0.0, 1.0) * smoke::heat(p.color);
        let w: f32 = puffs.iter().map(hot).sum();
        let (pos, size) = if w > 0.05 {
            let mean = |f: &dyn Fn(&Puff) -> f32| puffs.iter().map(|p| f(p) * hot(p)).sum::<f32>() / w;
            ([mean(&|p| p.pos[0]), mean(&|p| p.pos[1]), mean(&|p| p.pos[2])], mean(&|p| p.radius))
        } else {
            let low = puffs.iter().min_by(|a, b| (a.pos[1] * up).total_cmp(&(b.pos[1] * up))).expect("not empty");
            (low.pos, low.radius)
        };
        let bright = (w * 1.5).min(1.0);
        let frame = self.frame;
        let near = self.sources.iter_mut().filter(|s| s.seen != frame && dist2(s.pos, pos) < (size * 3.0).powi(2)).min_by(|a, b| dist2(a.pos, pos).total_cmp(&dist2(b.pos, pos)));
        if let Some(s) = near {
            let k = 0.06;
            for (a, b) in s.pos.iter_mut().zip(pos) {
                *a += (b - *a) * k;
            }
            s.size += (size - s.size) * k;
            s.hot += (bright - s.hot) * k;
            s.seen = frame;
            return *s;
        }
        self.next = self.next.wrapping_add(1);
        let s = Source { pos, size, hot: bright, seen: frame, id: self.next };
        self.sources.push(s);
        s
    }
}

impl Renderer {
    /// Fire smoke (F1 > Display > World > Smoke look): realistic draws the
    /// smoke of fires as soft, churning balls lit by the fire under them;
    /// off draws the game's flat squares.
    pub fn set_smoke_look(&mut self, realistic: bool) {
        self.smoke.on = realistic;
    }

    pub(crate) fn smoke_on(&self) -> bool {
        look_env().unwrap_or(self.smoke.on)
    }

    /// At the point after the 3D scene (as the embers): the camera this
    /// picture's effects are drawn with, a frame between ticks' own one
    /// included.
    pub(crate) fn smoke_note_camera(&mut self) {
        if !self.smoke_on() {
            self.smoke.camera = None;
            return;
        }
        noise();
        self.smoke.camera = self.ember_camera();
    }

    /// Follows the sand by one game step (nothing in a picture between
    /// steps). Also for a game frame nobody sees, which draws none
    /// (`rt_skip`): the pictures after it need where the sand is now.
    pub(crate) fn sand_step(&mut self) {
        if self.replay.alpha.is_none() {
            let now = self.native.values().next_back().map_or(&[][..], |f| &f.sand);
            self.smoke.sand.step(self.frame, now);
        }
    }

    /// The sand drifting through the arena, wherever the camera looks. After
    /// the 3D scene (as the embers), with that point's GS context.
    pub(crate) fn sand_run(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, ctx: &NativeCtx, mem: &LocalMemory) {
        self.smoke.sand.drawn = false;
        // The "haze" switch covers the arenas' sand.
        if !self.settings.effects.on(crate::effects::Effect::Haze) {
            return;
        }
        let Some(camera) = self.smoke.camera else { return };
        let Some(atlas) = noise() else { return };
        self.sand_step();
        if self.smoke.sand.puffs.is_empty() || self.smoke_texture(&atlas).is_none() {
            return;
        }
        let up = if camera.ws[1][1] < 0.0 { 1.0 } else { -1.0 };
        let back = self.replay.alpha.map_or(0.0, |a| 1.0 - a.clamp(0.0, 1.0));
        let s = &mut self.smoke.sand;
        s.drawn = true;
        let time = s.time - back / 60.0;
        let puffs = smoke::sand_puffs(&s.puffs, &s.vel, back, time, up);
        let (sun_dir, sun, ambient) = self.smoke_light();
        let draw = SmokeDraw { camera, material: smoke::smoke_material(), puffs, fire: [0.0; 3], fire_size: 1.0, fire_light: 0.0, time, sun_dir, sun, ambient, up, inside: 0.45 };
        let target = TargetKey {
            fbp: ctx.frame.fbp() as _,
            fbw: ctx.frame.fbw() as _,
            psm: ctx.frame.psm() as _,
            zbuf: Some((ctx.zbuf.zbp() as _, ctx.zbuf.psm() as _)),
        };
        // `draw_fx` gives the camera the context's offset: its own here.
        let ctx = NativeCtx { offset: camera.offset, ..ctx.clone() };
        let set = FxSet { instance: 0x5a4d_0000, draws: vec![FxDraw::Smoke(draw)], target };
        self.draw_fx(enc, b, &set, &ctx, mem);
    }

    /// The puffs of a smoke draw's triangles, in the world, and how each is
    /// turned; and how many more are the arena's sand, which `sand_run` draws.
    fn smoke_puffs(&self, camera: &Camera, verts: &[FxVertex]) -> Option<(Vec<(Puff, f32)>, usize)> {
        // The vertices are as shown (wide picture, field of view): the shown
        // view puts them back into the world.
        let shown = self.smoke_shown_view(camera);
        let inv = m4::invert(&shown.ws)?;
        let world = |v: &FxVertex| -> Option<[f32; 3]> {
            let p = m4::transform(&inv, [v.xy[0] + shown.offset[0], v.xy[1] + shown.offset[1], v.z, 1.0]);
            let w = [p[0] / p[3], p[1] / p[3], p[2] / p[3]];
            w.iter().all(|c| c.is_finite()).then_some(w)
        };
        let mut found = Vec::with_capacity(verts.len() / 6);
        let mut sand = 0;
        let eye = crate::photo::eye_of(&camera.ws).unwrap_or_default();
        for q in verts.chunks_exact(6) {
            // Corners by texture cell: opposite ones share a diagonal.
            let corner = |u: f32, w: f32| q.iter().find(|v| (v.st[0] - u).abs() < 1.0 && (v.st[1] - w).abs() < 1.0);
            let (Some(a), Some(b)) = (corner(CELL[0], CELL[1]), corner(CELL[2], CELL[3])) else { continue };
            let (Some(wa), Some(wb)) = (world(a), world(b)) else { continue };
            let pos: [f32; 3] = std::array::from_fn(|k| (wa[k] + wb[k]) * 0.5);
            let radius = dist2(wa, wb).sqrt() * 0.5 * BALL * std::f32::consts::FRAC_1_SQRT_2 * 1.2;
            let angle = (b.xy[1] - a.xy[1]).atan2(b.xy[0] - a.xy[0]);
            let color = std::array::from_fn(|k| a.rgba[k] as f32 / 128.0);
            if self.smoke.sand.has(pos, eye) && smoke::is_sand(a.rgba) {
                sand += 1;
                continue;
            }
            found.push((Puff { pos, radius, seed: [0.0; 3], alpha: (a.rgba[3] as f32 / 128.0).min(1.0), color }, angle));
        }
        Some((found, sand))
    }

    /// A smoke draw made for a picture between steps (`live_fx`): its puffs
    /// where they are now, each with the look of the tick's puff nearest to
    /// it, and that puff's fire.
    fn smoke_live(&self, camera: Camera, verts: &[FxVertex]) -> Option<SmokeDraw> {
        let (found, sand) = self.smoke_puffs(&camera, verts)?;
        let near = |p: [f32; 3]| {
            let kept = self.smoke.kept.values().flat_map(|k| k.draw.puffs.iter().map(move |q| (dist2(p, q.pos), q, &k.draw)));
            kept.min_by(|a, b| a.0.total_cmp(&b.0))
        };
        let like = match found.first() {
            Some(f) => near(f.0.pos)?.2,
            // All of it sand that `sand_run` drew: nothing left to draw.
            None if sand > 0 => &self.smoke.kept.values().next()?.draw,
            None => return None,
        };
        let mut out = like.clone();
        out.camera = camera;
        out.time += self.live_fx.share().unwrap_or(0.0) / 60.0;
        out.puffs = found.into_iter().map(|(p, _)| Puff { seed: near(p.pos).map_or(p.seed, |n| n.1.seed), ..p }).collect();
        Some(out)
    }

    /// Effect draw `i` as realistic smoke, if it is a fire's smoke.
    /// `verts` are its triangles in frame-buffer pixels, as shown.
    pub(super) fn smoke_draw(&mut self, i: usize, d: &Draw, verts: &[FxVertex], mem: &LocalMemory) -> Option<SmokeDraw> {
        if !self.smoke_on() {
            return None;
        }
        let camera = self.smoke.camera?;
        let atlas = noise()?;
        if self.live_fx.drawing() {
            if !is_smoke(d, verts, mem) {
                return None;
            }
            self.smoke_texture(&atlas)?;
            return self.smoke_live(camera, verts);
        }
        let alpha = self.replay.alpha;
        if let Some(a) = alpha {
            // A frame between ticks: the tick's puffs a moment earlier.
            let back = 1.0 - a.clamp(0.0, 1.0);
            let k = self.smoke.kept.get(&i)?;
            let mut out = k.draw.clone();
            out.camera = camera;
            out.time -= back / 60.0;
            for (p, v) in out.puffs.iter_mut().zip(&k.vel) {
                for (x, v) in p.pos.iter_mut().zip(v) {
                    *x -= v * back;
                }
            }
            self.smoke_texture(&atlas)?;
            return Some(out);
        }
        if !is_smoke(d, verts, mem) {
            return None;
        }
        self.smoke_texture(&atlas)?;
        let frame = self.frame;
        let s = &mut self.smoke;
        if s.frame != frame {
            // A gap (a load, a menu): nothing to follow.
            let steps = frame.saturating_sub(s.frame);
            s.before = std::mem::take(&mut s.now);
            if steps > 2 {
                s.before.clear();
            }
            s.frame = frame;
            s.kept.clear();
            s.time += steps.min(2) as f32 / 60.0;
            s.sources.retain(|x| x.seen + 120 > frame);
        }
        let (found, sand) = self.smoke_puffs(&camera, verts)?;
        if found.is_empty() && sand == 0 {
            return None;
        }
        let up = if camera.ws[1][1] < 0.0 { 1.0 } else { -1.0 };
        let (puffs, vel) = self.smoke.track(found);
        // (None left: it was all the sand drawn by `sand_run`.)
        let src = if puffs.is_empty() { Source { pos: [0.0; 3], size: 1.0, hot: 0.0, seen: 0, id: 0 } } else { self.smoke.source(&puffs, up) };
        let time = self.smoke.time;
        let (sun_dir, sun, ambient) = self.smoke_light();
        let flick = if crate::embers::fire_flicker_on() { flicker(LightKind::Fire, src.id, time).0 } else { 1.0 };
        let draw = SmokeDraw {
            camera,
            material: smoke::smoke_material(),
            puffs,
            fire: src.pos,
            fire_size: src.size,
            fire_light: src.hot * flick,
            time,
            sun_dir,
            sun,
            ambient,
            up,
            inside: 0.0,
        };
        if sor_fast::env::var_os("SOR_SMOKE_LOG").is_some() {
            let new = vel.iter().filter(|v| **v == [0.0; 3]).count();
            eprintln!("smoke: frame {frame} draw {i} sand {sand} puffs {} new {new} fire {:.0?} size {:.0} hot {:.2} sun {sun:.2?} {sun_dir:.2?} ambient {ambient:.2?}", draw.puffs.len(), src.pos, src.size, src.hot);
        }
        if sor_fast::env::var("SOR_SMOKE_LOG").is_ok_and(|v| v == "2") {
            for (p, v) in draw.puffs.iter().zip(&vel) {
                eprintln!("puff {frame} {:.3} {:.1} {:.1} {:.1} r {:.1} a {:.3} v {:.2} {:.2} {:.2}", p.seed[0], p.pos[0], p.pos[1], p.pos[2], p.radius, p.alpha, v[0], v[1], v[2]);
            }
        }
        self.smoke.kept.insert(i, Kept { draw: draw.clone(), vel });
        Some(draw)
    }

    /// The game's camera with the renderer's view changes (as
    /// `Prep::view` makes them).
    fn smoke_shown_view(&self, c: &Camera) -> Camera {
        let st = self.settings;
        let squeeze = if st.widescreen {
            let a = st.aspect;
            if a.is_finite() && a > 0.0 { ((4.0 / 3.0) / a).clamp(0.375, 1.0) } else { 0.75 }
        } else {
            1.0
        };
        let fov = st.fov.max(0.1);
        let mut c = *c;
        super::widen(&mut c.wc, &mut c.ws, squeeze / fov, 1.0 / fov);
        c
    }

    /// The light smoke gets from the area: the sun or moon, and the rest of
    /// the game's directional lights as ambient light.
    fn smoke_light(&self) -> ([f32; 3], [f32; 3], [f32; 3]) {
        let floor = [0.035, 0.036, 0.042];
        let Some(f) = self.native.values().next_back() else { return ([0.0; 3], [0.0; 3], floor) };
        // The game lights characters brighter than the places they stand in:
        // at most `top`, the colour kept.
        let dim = |c: [f32; 3], top: f32| {
            let k = top / c.iter().fold(top, |a, &b| a.max(b));
            c.map(|v| v * k)
        };
        let lum = |c: [f32; 3]| c[0] * 0.3 + c[1] * 0.6 + c[2] * 0.1;
        let lights = &f.lights.infinite;
        let sun = lights.iter().enumerate().max_by(|a, b| lum(a.1.color).total_cmp(&lum(b.1.color)));
        let Some((n, sun)) = sun else { return ([0.0; 3], [0.0; 3], floor) };
        let mut amb = floor;
        for (k, l) in lights.iter().enumerate() {
            let w = if k == n { 0.1 } else { 0.2 };
            amb.iter_mut().zip(l.color).for_each(|(a, c)| *a += c * w);
        }
        // Smoke is grey: the blue of the game's fill lights, which sets off
        // its people, would paint it teal. A little of the colour stays.
        let pale = |c: [f32; 3]| c.map(|v| lum(c) + (v - lum(c)) * 0.35);
        (sun.to_light, dim(pale(sun.color).map(|c| c * 0.4), 0.4), dim(pale(amb), 0.2))
    }

    /// The noise atlas on the backend (None: it cannot draw smoke).
    fn smoke_texture(&mut self, atlas: &[u8]) -> Option<()> {
        let frame = self.frame;
        let r = self.scene.rhi.as_mut()?;
        if !r.has_texture(smoke::NOISE_ID) {
            r.upload_texture(smoke::NOISE_ID, smoke::ATLAS as u32, smoke::ATLAS as u32, atlas);
        }
        self.scene.textures.insert(smoke::NOISE_ID, frame);
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn puff(y: f32, r: f32) -> Puff {
        Puff { pos: [0.0, y, 0.0], radius: r, alpha: 1.0, color: [0.1, 0.1, 0.1], ..Default::default() }
    }

    #[test]
    fn puffs_keep_their_shape_as_they_rise() {
        let mut s = Smoke::default();
        // A column rising 3 units a tick; a new puff every fifth tick.
        let mut born = vec![0i32];
        let mut seeds: HashMap<i32, [f32; 3]> = HashMap::new();
        for t in 0..60 {
            if t % 5 == 0 && t > 0 {
                born.push(t);
            }
            s.before = std::mem::take(&mut s.now);
            let found = born.iter().map(|&b| (puff((t - b) as f32 * 3.0, 40.0 + (t - b) as f32), b as f32 + (t - b) as f32 * 0.02)).collect();
            let (p, v) = s.track(found);
            for (k, b) in born.iter().enumerate() {
                let was = *seeds.entry(*b).or_insert(p[k].seed);
                assert_eq!(was, p[k].seed, "tick {t} puff born {b}");
                if t - b > 1 {
                    assert!((v[k][1] - 3.0).abs() < 1e-3);
                }
            }
        }
        let mut all: Vec<_> = seeds.values().map(|s| s.map(f32::to_bits)).collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), born.len(), "each its own");
    }

    #[test]
    fn the_fire_is_where_the_glowing_puffs_are() {
        let mut s = Smoke { frame: 1, ..Default::default() };
        let hot = Puff { color: [1.0, 0.6, 0.25], ..puff(10.0, 20.0) };
        let a = s.source(&[puff(200.0, 80.0), hot, puff(100.0, 50.0)], 1.0);
        assert_eq!(a.pos[1], 10.0);
        // The same fire next tick, its glowing puff gone for a moment.
        s.frame = 2;
        let b = s.source(&[puff(200.0, 80.0), puff(30.0, 25.0)], 1.0);
        assert_eq!(a.id, b.id);
        assert!(b.pos[1] < 15.0, "eased, no jump: {:?}", b.pos);
    }

    #[test]
    fn the_games_own_sand_is_found_again() {
        let eye = [2000.0, 150.0, -3500.0];
        let at = |id: u32, x: f32| SandPuff { id, pos: [x, 4.0, -5279.0], from: [4291.0, 0.0, -5915.0], half: 90.0, rgba: [133, 119, 95, 22] };
        let mut s = Sand::default();
        s.step(7, &[at(1, 3847.0), at(2, 3300.0)]);
        s.step(8, &[at(1, 3846.0), at(2, 4291.0)]);
        s.drawn = true;
        assert_eq!(s.vel, vec![[-1.0, 0.0, 0.0], [0.0; 3]], "the second died and was born again");
        // Pulled to the camera by the game.
        let p = [3846.0, 4.0, -5279.0];
        let near: [f32; 3] = std::array::from_fn(|k| eye[k] + (p[k] - eye[k]) * 0.96);
        assert!(s.has(p, eye) && s.has(near, eye));
        // Dust at a fighter's feet in front of it is not.
        let feet: [f32; 3] = std::array::from_fn(|k| eye[k] + (p[k] - eye[k]) * 0.5);
        assert!(!s.has(feet, eye) && !s.has([3846.0, 4.0, -5200.0], eye));
        s.drawn = false;
        assert!(!s.has(p, eye));
    }

    #[test]
    fn dust_is_not_a_fire() {
        let mut s = Smoke { frame: 1, ..Default::default() };
        // The arena's sand gusts and the harbour's dust.
        for color in [[1.0, 0.93, 0.74], [0.51, 0.44, 0.34]] {
            assert_eq!(s.source(&[Puff { color, ..puff(10.0, 20.0) }], 1.0).hot, 0.0);
            s.sources.clear();
        }
        assert!(s.source(&[Puff { color: [1.27, 0.72, 0.31], ..puff(10.0, 20.0) }], 1.0).hot > 0.9);
    }
}
