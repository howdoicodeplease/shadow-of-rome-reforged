//! The camera between two of the game's steps, for pictures drawn at any
//! rate (the "Game step" option, `live.rs`).
//!
//! The game places its camera once per 60th of a second. For a picture at
//! time `n + a` the camera is worked out from where it stands at the whole
//! step `n` ([`Cam`] `from`) and where the game's own camera code would put
//! it one step on with the newest input (`to`, from a trial step): the
//! share `a` of the way.
//!
//! **Mouse turning is not shared out.** A stick turns the view by a speed,
//! so after a share `a` of the step it has turned a share `a`. A mouse
//! turns it by a distance, and the hand has already moved all of what has
//! arrived since the last step. The trial applies all of it; the picture
//! shows all of it at once, and only the rest of the move by its share.
//! The next real step takes the same motion once, so nothing is counted
//! twice.
//!
//! **No share across a cut.** When the camera jumps (cutscene cuts, a new
//! area, the camera handed from one of the game's camera types to one
//! somewhere else) the picture stays at `from` until the real step is
//! there.
//!
//! Reads only; nothing here changes the game.

use crate::{CamMouse, Machine, OrbitIn, OrbitState, CAM_CTRL};

/// What places the camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The PC orbit camera: it turns about its target.
    Orbit,
    /// The PC orbit camera at the player's eyes: it turns about itself.
    FirstPerson,
    /// The game's own camera (stage cameras, cutscenes, aiming).
    Game,
}

/// The camera at one step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cam {
    pub kind: Kind,
    pub pos: [f32; 3],
    pub target: [f32; 3],
    pub up: [f32; 3],
    /// `classCAMERA::mPrj` (the projection distance), as the game stores it.
    pub prj: f32,
    /// `Global` area number: another area is always a cut.
    pub area: u16,
}

/// Mouse and gyro turning in the trial's input, in radians: what arrived
/// since the last whole step (yaw positive turns right, pitch positive
/// tilts up).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Turn {
    pub yaw: f32,
    pub pitch: f32,
}

const MP_CAMERA: u32 = 0x8;
const UP_VEC: u32 = 0x40;
const PRJ: u32 = 0x3c;
const AREA_NO: u32 = 0x004b_e2e8;

/// A move of the camera in one step that is a cut, in game
/// units (about 1 cm): 3 m in a 60th is 180 m a second.
pub const CUT_MOVE: f32 = 300.0;
/// The same for what it looks at, which goes with a person. (Seen in play: up to
/// 46 a step as the camera catches up; 87 and 172 at the game's cuts. The
/// camera's own place glides up to 113 a step about a still target.)
const CUT_TARGET: f32 = 70.0;
/// A turn in one step that is a cut unless the mouse made it: 45 degrees
/// (as the in-between pictures always had it, `interp::ws_move`).
pub const CUT_TURN: f32 = std::f32::consts::FRAC_PI_4;

/// The camera as it stands in `m` (after a whole step, or at the end of a
/// trial before it is undone). `None` before the game has a camera.
pub fn read(m: &Machine) -> Option<Cam> {
    let r32 = |a: u32| -> Option<u32> {
        let a = (a & 0x01ff_ffff) as usize;
        Some(u32::from_le_bytes(m.ram.main.get(a..a + 4)?.try_into().ok()?))
    };
    let cam = r32(CAM_CTRL + MP_CAMERA)?;
    if cam == 0 {
        return None;
    }
    let v3 = |a: u32| -> Option<[f32; 3]> {
        let v = [r32(a)?, r32(a + 4)?, r32(a + 8)?].map(f32::from_bits);
        v.iter().all(|x| x.is_finite()).then_some(v)
    };
    let (pos, target) = (v3(cam)?, v3(cam + 0x10)?);
    let kind = match (m.orbit_state, m.first_person, m.camera_ticks()) {
        (Some(OrbitState { .. }), true, Some(_)) => Kind::FirstPerson,
        (Some(OrbitState { .. }), false, Some(_)) => Kind::Orbit,
        _ => Kind::Game,
    };
    let up = v3(cam + UP_VEC).filter(|u| dot(*u, *u) > 0.5).unwrap_or([0.0, 1.0, 0.0]);
    Some(Cam { kind, pos, target, up, prj: f32::from_bits(r32(cam + PRJ)?), area: r32(AREA_NO)? as u16 })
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
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}
/// The short way round.
fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}

/// A look direction as angles and length: yaw about world up (atan2 of x
/// and z, falling when the view turns right), pitch (up positive).
#[derive(Clone, Copy)]
struct Look {
    yaw: f32,
    pitch: f32,
    dist: f32,
}

impl Look {
    fn of(v: [f32; 3]) -> Look {
        let dist = dot(v, v).sqrt();
        Look { yaw: v[0].atan2(v[2]), pitch: (v[1] / dist.max(1e-6)).clamp(-1.0, 1.0).asin(), dist }
    }
    fn vec(self) -> [f32; 3] {
        let ((sy, cy), (sx, cx)) = (self.yaw.sin_cos(), self.pitch.sin_cos());
        [self.dist * sy * cx, self.dist * sx, self.dist * cy * cx]
    }
}

/// Whether the camera jumped between the two instead of moving.
pub fn cut(from: &Cam, to: &Cam, turn: Turn) -> bool {
    let gap = |a: [f32; 3], b: [f32; 3]| dot(sub(a, b), sub(a, b)).sqrt();
    if from.area != to.area || from.kind != to.kind || gap(from.target, to.target) > CUT_TARGET {
        return true;
    }
    let (a, b) = (Look::of(sub(from.target, from.pos)), Look::of(sub(to.target, to.pos)));
    if a.dist < 1.0 || b.dist < 1.0 {
        return true;
    }
    // Straight down or up the yaw means nothing: compare directions.
    let (va, vb) = (Look { dist: 1.0, ..a }, Look { yaw: b.yaw + turn.yaw, dist: 1.0, ..b });
    if dot(va.vec(), vb.vec()) < CUT_TURN.cos() {
        return true;
    }
    // The eye itself: about the target it may be carried by the turn.
    let turned = turn.yaw != 0.0 || turn.pitch != 0.0;
    !turned && from.kind == Kind::Game && gap(from.pos, to.pos) > CUT_MOVE
}

/// The turning in this input that the trial which ended at `to` applied in
/// full. `m` is the machine at the end of the trial, before it is undone;
/// `orbit` and `mouse` are what the trial was *given*: the orbit camera
/// takes its turn out of `Machine::orbit` as it uses it.
pub fn turn(m: &Machine, orbit: Option<OrbitIn>, mouse: Option<CamMouse>, to: &Cam) -> Turn {
    match to.kind {
        Kind::Game => Turn {
            // Whole angle steps, 4096 a turn. The tilt is an offset the
            // game's camera eases to, so it goes by its share.
            yaw: mouse.map_or(0.0, |c| c.yaw as f32 * std::f32::consts::TAU / 4096.0),
            pitch: 0.0,
        },
        Kind::Orbit | Kind::FirstPerson => {
            let o = orbit.unwrap_or_default();
            // Locked on, the orbit frames the target and leaves out the
            // mouse's sideways part.
            let locked = m.lock_out.is_some_and(|l| l.held);
            Turn { yaw: if locked { 0.0 } else { o.yaw }, pitch: o.pitch }
        }
    }
}

/// An orbit camera this much nearer after one step was put in front of a
/// wall by the game. Any share of that way would be inside the wall.
const PULLED_IN: f32 = 0.85;

/// The camera at share `a` (0 to 1) of the step from `from` to `to`, where
/// `to` already holds all of `turn`.
pub fn at(from: &Cam, to: &Cam, turn: Turn, a: f32) -> Cam {
    let a = if a.is_finite() { a.clamp(0.0, 1.0) } else { 0.0 };
    // Exactly the game's own values where there is nothing to work out.
    if a == 1.0 {
        return *to;
    }
    let still = turn.yaw == 0.0 && turn.pitch == 0.0;
    if (a == 0.0 && still) || cut(from, to, turn) {
        return *from;
    }
    let (l0, l1) = (Look::of(sub(from.target, from.pos)), Look::of(sub(to.target, to.pos)));
    let mut out = Cam { prj: mix(from.prj, to.prj, a), up: mix3(from.up, to.up, a), ..*to };
    // `Look::yaw` falls when the view turns right.
    let own = wrap(l1.yaw + turn.yaw - l0.yaw);
    let yaw = l0.yaw - turn.yaw + own * a;
    // Limits may have cut the tilt short, so take what the turn really did:
    // never past where the trial ended, in the direction of the turn.
    let done = l1.pitch - l0.pitch;
    let tilt = if turn.pitch >= 0.0 { turn.pitch.min(done.max(0.0)) } else { turn.pitch.max(done.min(0.0)) };
    let pitch = l0.pitch + tilt + (done - tilt) * a;
    match from.kind {
        Kind::FirstPerson => {
            // About the eye.
            out.pos = mix3(from.pos, to.pos, a);
            out.target = add(out.pos, Look { yaw, pitch, dist: mix(l0.dist, l1.dist, a) }.vec());
        }
        Kind::Orbit => {
            // About the target. A wall pulls the camera in at once.
            let dist = if l1.dist < l0.dist * PULLED_IN { l1.dist } else { mix(l0.dist, l1.dist, a) };
            out.target = mix3(from.target, to.target, a);
            out.pos = sub(out.target, Look { yaw, pitch, dist }.vec());
        }
        Kind::Game if still => {
            // Both ends straight: a camera that stands still stands still.
            out.target = mix3(from.target, to.target, a);
            out.pos = mix3(from.pos, to.pos, a);
        }
        Kind::Game => {
            out.target = mix3(from.target, to.target, a);
            out.pos = sub(out.target, Look { yaw, pitch, dist: mix(l0.dist, l1.dist, a) }.vec());
        }
    }
    out
}

/// The camera for pictures one after another, without a hitch when the
/// stick changes in the middle of a step.
///
/// New input gives a new way for the whole step, and the share of it that is
/// over already would be made up for in a single picture. As with people
/// ([`crate::live_pose::Ease`]) the new way is followed at once, and the gap
/// between the two at the last picture fades out by the end of the step.
/// The mouse is left out of the gap: all it has moved shows at once.
#[derive(Default)]
pub struct Ease {
    /// The last picture's step, its way and its share.
    last: Option<(u64, Cam, Cam, Turn, f32)>,
    gap: Gap,
    /// The share the gap was measured at (below 0: in the step before).
    gap_at: f32,
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Gap {
    yaw: f32,
    pitch: f32,
    target: [f32; 3],
    /// Of the camera's own place, where it does not follow from the rest.
    pos: [f32; 3],
}

impl Gap {
    fn at(&self, at: f32, a: f32) -> Gap {
        let k = if at < 1.0 { ((1.0 - a) / (1.0 - at)).clamp(0.0, 1.0) } else { 0.0 };
        Gap { yaw: self.yaw * k, pitch: self.pitch * k, target: self.target.map(|x| x * k), pos: self.pos.map(|x| x * k) }
    }
}

impl Ease {
    /// The picture at `n + a` on the way `from` -> `to`. `end`: where the
    /// step before is known to have ended by now, and its turning.
    pub fn picture(&mut self, n: u64, from: &Cam, to: &Cam, turn: Turn, a: f32, end: Option<(Cam, Turn)>) -> Cam {
        let a = if a.is_finite() { a.clamp(0.0, 1.0) } else { 0.0 };
        match self.last {
            Some((m, f, t, u, b)) if m == n && a >= b => {
                if (f, t, u) != (*from, *to, turn) {
                    self.gap = self.between((f, t, u), (*from, *to, turn), b);
                    self.gap_at = b;
                }
            }
            Some((m, f, t, u, b)) if m + 1 == n => {
                // A gap of the step before is gone by its end. Only a new
                // one, found now, goes on into this step.
                self.gap = match end.filter(|e| (e.0, e.1) != (t, u)) {
                    Some((e, v)) => self.between((f, t, u), (f, e, v), b),
                    None => Gap::default(),
                };
                self.gap_at = b - 1.0;
            }
            _ => self.gap = Gap::default(),
        }
        self.last = Some((n, *from, *to, turn, a));
        let mut c = at(from, to, turn, a);
        let g = self.gap.at(self.gap_at, a);
        if g == Gap::default() || cut(from, to, turn) {
            return c;
        }
        let look = Look::of(sub(c.target, c.pos));
        let look = Look { yaw: look.yaw + g.yaw, pitch: look.pitch + g.pitch, ..look };
        match c.kind {
            Kind::FirstPerson => {
                c.pos = add(c.pos, g.pos);
                c.target = add(c.pos, look.vec());
            }
            Kind::Orbit => {
                c.target = add(c.target, g.target);
                c.pos = sub(c.target, look.vec());
            }
            Kind::Game => {
                c.target = add(c.target, g.target);
                c.pos = add(c.pos, g.pos);
            }
        }
        c
    }

    /// What was shown at share `b` of the `old` way against the `new` one.
    fn between(&self, old: (Cam, Cam, Turn), new: (Cam, Cam, Turn), b: f32) -> Gap {
        if cut(&old.0, &old.1, old.2) || cut(&new.0, &new.1, new.2) || old.0.kind != new.0.kind {
            return Gap::default();
        }
        let (c, d) = (at(&old.0, &old.1, old.2, b), at(&new.0, &new.1, new.2, b));
        let (k, l) = (Look::of(sub(c.target, c.pos)), Look::of(sub(d.target, d.pos)));
        let was = self.gap.at(self.gap_at, b);
        let mouse = |t: Turn| t.yaw != 0.0 || t.pitch != 0.0;
        if old.0.kind == Kind::Game {
            // Its place goes with the mouse: only without one.
            if mouse(old.2) || mouse(new.2) {
                return Gap::default();
            }
            return Gap { target: add(sub(c.target, d.target), was.target), pos: add(sub(c.pos, d.pos), was.pos), ..Gap::default() };
        }
        // (The tilt may stop at its limit, so that the mouse's part of it
        // can't be told: no easing then.)
        let pitch = if old.2.pitch == 0.0 && new.2.pitch == 0.0 { k.pitch - l.pitch + was.pitch } else { 0.0 };
        Gap {
            yaw: wrap(k.yaw + old.2.yaw - l.yaw - new.2.yaw) + was.yaw,
            pitch,
            target: add(sub(c.target, d.target), was.target),
            pos: add(sub(c.pos, d.pos), was.pos),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam(kind: Kind, target: [f32; 3], yaw: f32, pitch: f32, dist: f32) -> Cam {
        let pos = sub(target, Look { yaw, pitch, dist }.vec());
        Cam { kind, pos, target, up: [0.0, 1.0, 0.0], prj: 512.0, area: 0x71 }
    }
    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        sub(a, b).iter().all(|d| d.abs() < 0.02)
    }

    #[test]
    fn ends_are_the_games_own() {
        let a = cam(Kind::Orbit, [10.0, 150.0, 0.0], 0.3, -0.2, 400.0);
        let b = cam(Kind::Orbit, [16.0, 151.0, 2.0], 0.34, -0.21, 398.0);
        assert_eq!(at(&a, &b, Turn::default(), 0.0), a);
        assert_eq!(at(&a, &b, Turn { yaw: -0.04, pitch: 0.0 }, 1.0), b);
    }

    #[test]
    fn the_mouse_shows_at_once_and_the_stick_by_its_share() {
        let t = [0.0, 150.0, 0.0];
        let from = cam(Kind::Orbit, t, 0.0, 0.0, 400.0);
        // The trial: 0.2 of mouse to the right (yaw falls) and 0.1 of stick.
        let to = cam(Kind::Orbit, t, -0.3, 0.0, 400.0);
        let turn = Turn { yaw: 0.2, pitch: 0.0 };
        for (a, want) in [(0.0, -0.2), (0.25, -0.225), (0.5, -0.25), (0.999, -0.3)] {
            let v = at(&from, &to, turn, a);
            assert!(near(v.pos, cam(Kind::Orbit, t, want, 0.0, 400.0).pos) || (a > 0.9), "{a}");
            assert!((Look::of(sub(v.target, v.pos)).yaw - want).abs() < 1e-3, "{a}");
            // Never cuts the corner towards the player.
            assert!((Look::of(sub(v.target, v.pos)).dist - 400.0).abs() < 0.01);
        }
    }

    #[test]
    fn a_tilt_stopped_by_its_limit_stays_at_the_limit() {
        let t = [0.0, 150.0, 0.0];
        let from = cam(Kind::Orbit, t, 0.0, 0.40, 400.0);
        let to = cam(Kind::Orbit, t, 0.0, 0.44, 400.0);
        let v = at(&from, &to, Turn { yaw: 0.0, pitch: 0.3 }, 0.1);
        assert!((Look::of(sub(v.target, v.pos)).pitch - 0.44).abs() < 1e-3);
    }

    #[test]
    fn no_picture_from_inside_a_wall() {
        let t = [0.0, 150.0, 0.0];
        let from = cam(Kind::Orbit, t, 0.0, 0.0, 400.0);
        let dist = |to: f32, a: f32| {
            let v = at(&from, &cam(Kind::Orbit, t, -0.02, 0.0, to), Turn::default(), a);
            Look::of(sub(v.target, v.pos)).dist
        };
        assert!((dist(220.0, 0.1) - 220.0).abs() < 0.1);
        // The game's own slow moves, and going back out, go by the share.
        assert!((dist(380.0, 0.5) - 390.0).abs() < 0.1);
        assert!((dist(500.0, 0.5) - 450.0).abs() < 0.1);
    }

    #[test]
    fn first_person_turns_about_the_eye() {
        let eye = [5.0, 160.0, 7.0];
        let look = |yaw: f32| Cam { kind: Kind::FirstPerson, pos: eye, target: add(eye, Look { yaw, pitch: 0.0, dist: 100.0 }.vec()), up: [0.0, 1.0, 0.0], prj: 512.0, area: 1 };
        let v = at(&look(0.0), &look(-0.5), Turn { yaw: 0.5, pitch: 0.0 }, 0.3);
        assert_eq!(v.pos, eye);
        assert!((Look::of(sub(v.target, v.pos)).yaw + 0.5).abs() < 1e-3);
    }

    #[test]
    fn a_standing_stage_camera_stays_where_it_is() {
        let mut a = cam(Kind::Game, [0.0, 100.0, 0.0], 1.0, -0.4, 700.0);
        let mut b = a;
        a.target = [3.0, 100.0, 0.0];
        b.target = [9.0, 100.0, 0.0];
        let v = at(&a, &b, Turn::default(), 0.5);
        assert!(near(v.pos, a.pos) && near(v.target, [6.0, 100.0, 0.0]));
    }

    #[test]
    fn no_share_across_a_cut() {
        let a = cam(Kind::Game, [0.0, 100.0, 0.0], 0.0, 0.0, 500.0);
        for b in [
            cam(Kind::Game, [900.0, 100.0, 0.0], 0.0, 0.0, 500.0),
            cam(Kind::Game, [0.0, 100.0, 0.0], 2.0, 0.0, 500.0),
            cam(Kind::Orbit, [0.0, 100.0, 0.0], 0.0, 0.0, 500.0),
            Cam { area: 0x50, ..a },
        ] {
            assert_eq!(at(&a, &b, Turn::default(), 0.7), a);
        }
        // A fast mouse turn is no cut.
        let o = cam(Kind::Orbit, [0.0, 100.0, 0.0], 0.0, 0.0, 500.0);
        let t = cam(Kind::Orbit, [0.0, 100.0, 0.0], -1.4, 0.0, 500.0);
        assert!(!cut(&o, &t, Turn { yaw: 1.4, pitch: 0.0 }));
    }

    #[test]
    fn a_new_stick_input_does_not_hitch() {
        let t = [0.0, 150.0, 0.0];
        let c = |yaw: f32| cam(Kind::Orbit, t, yaw, 0.0, 400.0);
        let yaw = |v: &Cam| Look::of(sub(v.target, v.pos)).yaw;
        let still = Turn::default();
        let mut e = Ease::default();
        // Turning by 0.04 a step; half way the stick is let go.
        assert_eq!(e.picture(5, &c(0.0), &c(0.04), still, 0.25, None), at(&c(0.0), &c(0.04), still, 0.25));
        let half = yaw(&e.picture(5, &c(0.0), &c(0.04), still, 0.5, None));
        let next = yaw(&e.picture(5, &c(0.0), &c(0.02), still, 0.75, None));
        // Plainly it would fall back from 0.020 to 0.015.
        assert!(next > half - 1e-4 && next < 0.0201, "{half} {next}");
        // The step ends where the game puts it.
        assert!((yaw(&e.picture(5, &c(0.0), &c(0.02), still, 1.0, None)) - 0.02).abs() < 1e-5);
        assert!((yaw(&e.picture(6, &c(0.02), &c(0.03), still, 0.5, None)) - 0.025).abs() < 1e-5);
        // Let go between the last picture of a step and the first of the
        // next: what is left fades over the next one.
        let mut e = Ease::default();
        let last = yaw(&e.picture(5, &c(0.0), &c(0.04), still, 0.75, None));
        let next = yaw(&e.picture(6, &c(0.02), &c(0.02), still, 0.0, Some((c(0.02), still))));
        assert!((last - 0.03).abs() < 1e-5 && (next - 0.032).abs() < 1e-4, "{last} {next}");
    }

    #[test]
    fn easing_leaves_the_mouse_alone() {
        let t = [0.0, 150.0, 0.0];
        let c = |yaw: f32| cam(Kind::Orbit, t, yaw, 0.0, 400.0);
        let mut e = Ease::default();
        let (none, some) = (Turn::default(), Turn { yaw: 0.2, pitch: 0.0 });
        e.picture(5, &c(0.0), &c(0.04), none, 0.5, None);
        // 0.2 of mouse on top of the same stick: all of it at once.
        let v = e.picture(5, &c(0.0), &c(0.04 - 0.2), some, 0.75, None);
        assert!((Look::of(sub(v.target, v.pos)).yaw - (0.03 - 0.2)).abs() < 1e-4);
    }

    #[test]
    fn the_short_way_round() {
        let t = [0.0, 0.0, 0.0];
        let a = cam(Kind::Orbit, t, 3.1, 0.0, 100.0);
        let b = cam(Kind::Orbit, t, -3.1, 0.0, 100.0);
        let y = Look::of(sub(t, at(&a, &b, Turn::default(), 0.5).pos)).yaw;
        assert!(y.abs() > 3.13, "{y}");
    }
}
