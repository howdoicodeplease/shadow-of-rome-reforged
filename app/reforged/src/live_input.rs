//! Input for pictures drawn between two of the game's steps (F1 "Game
//! step", `sor_machine::live`), and the one place where the PC's controls
//! are shaped into what the game gets.
//!
//! The game reads its pad once per 60th of a second. A picture in between
//! shows where the game is going with the input as it is *now*, so the pad,
//! keyboard and mouse are read again for each picture. Two rules:
//!
//! - **Peeking changes nothing.** The next real step must get exactly what
//!   it would have got without the pictures: every latch, count and easing
//!   here is stepped by a tick only ([`Shaper::step`]); a picture steps a
//!   copy ([`Live::peek`]).
//! - **A tap reaches the game exactly once.** A controller button pressed
//!   and let go between two ticks used to be lost, because the pad was only
//!   looked at on ticks. Read at the picture rate it is seen, kept for the
//!   next tick, and given to it once ([`Taps`]). The keyboard and mouse
//!   already did this (`Controls::press`).

use sor_machine::{CamMouse, LockOut, OrbitIn};
use sor_platform::pad::PadInput;

use crate::input::{btn, Controls};

/// Native mouse look: camera turn per mouse count at sensitivity 1
/// (0.15 degrees, in the game's 4096-a-turn angle units).
const YAW_PER_COUNT: f32 = 0.15 * 4096.0 / 360.0;
/// The camera's pitch range at full right-stick tilt, in angle units
/// (`classCAMERA_CTRL` camera types: up 0x154, down 640).
const PITCH_UP: f32 = 340.0;
const PITCH_DOWN: f32 = 640.0;
/// Orbit camera: radians per mouse count at sensitivity 1 (0.15 degrees),
/// and the right stick's top turn speed (radians a tick at 60 a second).
pub const ORBIT_PER_COUNT: f32 = 0.15 * std::f32::consts::PI / 180.0;
const ORBIT_STICK_YAW: f32 = 3.4 / 60.0;
const ORBIT_STICK_PITCH: f32 = 2.0 / 60.0;
/// Controller stick smoothing for the camera, per tick (the mouse is not
/// smoothed).
const STICK_EASE: f32 = 0.3;
/// Lock-on: a sideways mouse move this fast (counts a tick, after
/// sensitivity) switches target; the flick held on the right stick, and
/// the rest after it, in ticks.
const LOCK_FLICK: f32 = 45.0;
const FLICK_TICKS: u8 = 8;
const FLICK_REST: u8 = 12;

/// Controller buttons that went down and up again between two ticks.
#[derive(Debug, Clone, Copy, Default)]
pub struct Taps {
    /// Held at the last look.
    prev: u16,
    /// Held at the last tick.
    tick: u16,
    /// Went down since the last tick.
    went: u16,
    /// Tapped while the game still had the button as held: the game must
    /// see it let go first, so it gets the press one tick later.
    owed: u16,
}

impl Taps {
    /// The buttons held at a picture between ticks.
    pub fn see(&mut self, now: u16) {
        self.went |= now & !self.prev;
        self.prev = now;
    }

    /// What the next tick would get with `now` held.
    pub fn peek(&self, now: u16) -> u16 {
        let went = self.went | (now & !self.prev);
        now | self.owed | (went & !now & !self.tick)
    }

    /// In a menu: only what is held now counts.
    pub fn reset(&mut self, now: u16) -> u16 {
        *self = Taps { prev: now, tick: now, went: 0, owed: 0 };
        now
    }

    /// The tick's buttons, with `now` held: taps are used up.
    pub fn take(&mut self, now: u16) -> u16 {
        self.see(now);
        let out = self.peek(now);
        let owed = self.went & !now & self.tick & !self.owed;
        *self = Taps { prev: now, tick: out, went: 0, owed };
        out
    }
}

impl Taps {
    /// Another co-op player's pad for the tick: a tap seen by a picture
    /// reaches the game once.
    pub fn step(&mut self, mut s: crate::gamepad::PadState, menu: bool) -> crate::gamepad::PadState {
        s.buttons = if menu { self.reset(s.buttons) } else { self.take(s.buttons) };
        s
    }

    /// The same pad for a picture between two ticks.
    pub fn picture(&mut self, mut s: crate::gamepad::PadState) -> crate::gamepad::PadState {
        self.see(s.buttons);
        // Pausing and skipping a scene wait for the real step.
        s.buttons = self.peek(s.buttons) & !(btn::START | btn::SELECT);
        s
    }
}

/// Everything the shaping looks at, for one tick or one picture.
#[derive(Debug, Clone, Copy)]
pub struct Raw {
    pub pad: PadInput,
    /// Mouse motion since the last tick, in counts.
    pub look: (f32, f32),
    /// Gyro motion since the last tick, in camera degrees.
    pub gyro: (f32, f32),
    /// Switch-target went down.
    pub switch: bool,
    /// The separate lock-on toggle button (if one is set) is held.
    pub lock_tap: bool,
    /// A turn by itself: a VR snap turn, in radians.
    pub snap: f32,
    pub lock: Option<LockOut>,
    pub menu: bool,
    pub captured: bool,
    /// No controller test device in use (`Game::device`).
    pub own_mouse: bool,
}

/// The options it goes by (`Controls`).
#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub orbit: bool,
    /// The mouse turns the game's own camera where the orbit stands aside.
    pub mouse_look: bool,
    pub lockon_toggle: bool,
    /// There is a separate lock-on toggle button.
    pub lock_button: bool,
    pub crouch_toggle: bool,
}

impl Options {
    pub fn of(c: &Controls, orbit: bool) -> Options {
        Options {
            orbit,
            mouse_look: c.orbit_camera || c.native_camera,
            lockon_toggle: c.lockon_toggle,
            lock_button: c.pad_lock_toggle.is_some(),
            crouch_toggle: c.crouch_toggle,
        }
    }
}

/// What the game gets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shaped {
    pub pad: PadInput,
    pub orbit: Option<OrbitIn>,
    pub cam_mouse: Option<CamMouse>,
    /// Buttons held by a latch, not by the player (`Machine::crowd_latched`).
    pub latched: u32,
    /// Locked on: the mouse does not turn the view.
    pub locked: bool,
}

/// The state that goes from tick to tick.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Shaper {
    lock_latch: bool,
    lock_lost: u32,
    lock_r1: bool,
    lock_tap: bool,
    crouch_latch: bool,
    crouch_l2: bool,
    flick: u8,
    flick_dir: i8,
    flick_rest: u8,
    stick: (f32, f32),
    yaw_acc: f32,
    pitch: f32,
}

impl Shaper {
    /// One tick's input. (Moved here from `Game::tick_body`, step for step,
    /// so that pictures and ticks go through the same code.)
    pub fn step(&mut self, o: &Options, r: &Raw) -> Shaped {
        let mut pad = r.pad;
        let menu = r.menu;
        // Lock-on is the game's R1 (hold). The toggle option latches it; a
        // separate toggle button (Action preset: R3) works beside a held one.
        let r1 = pad.buttons & btn::R1 != 0;
        let tap_held = !menu && o.lock_button && r.lock_tap;
        let tap = tap_held && !self.lock_tap;
        self.lock_tap = tap_held;
        let hybrid = !o.lockon_toggle && o.lock_button;
        if (o.lockon_toggle || hybrid) && !menu {
            let press = r1 && !self.lock_r1;
            if tap || press && !hybrid {
                self.lock_latch = !self.lock_latch;
                self.lock_lost = 0;
            } else if press {
                // Holding the lock-on button takes over from the latch.
                self.lock_latch = false;
            }
            // Let go by itself once there is nothing left to lock on to.
            if self.lock_latch && r.lock.is_none() {
                self.lock_lost += 1;
                if self.lock_lost > 90 {
                    self.lock_latch = false;
                }
            } else {
                self.lock_lost = 0;
            }
            if !hybrid {
                pad.buttons &= !btn::R1;
            }
            if self.lock_latch {
                pad.buttons |= btn::R1;
            }
        } else {
            self.lock_latch = false;
        }
        self.lock_r1 = r1;
        // Crouch is the game's L2 (hold). The toggle option latches it the
        // same way: press to crouch, press again to stand.
        let l2 = pad.buttons & btn::L2 != 0;
        if o.crouch_toggle && !menu {
            if l2 && !self.crouch_l2 {
                self.crouch_latch = !self.crouch_latch;
            }
            pad.buttons &= !btn::L2;
            if self.crouch_latch {
                pad.buttons |= btn::L2;
            }
        } else {
            self.crouch_latch = false;
        }
        self.crouch_l2 = l2;
        // Held by a latch, not by the player: the crowd meter still drains
        // (sor-machine AUDIENCE_MOVE).
        let latched = if self.lock_latch && !r1 { sor_machine::PAD_R1 } else { 0 } | if self.crouch_latch && !l2 { sor_machine::PAD_L2 } else { 0 };
        // Switch target: while locked on, a short right-stick flick, which
        // is how the game picks another target that way. The switch input
        // flicks right; a fast sideways mouse move flicks its way.
        let locked = !menu && r.lock.is_some_and(|l| l.held);
        if locked && self.flick == 0 && self.flick_rest == 0 {
            let mx = if r.captured { r.look.0 } else { 0.0 };
            if r.switch {
                (self.flick, self.flick_dir) = (FLICK_TICKS, 1);
            } else if mx.abs() > LOCK_FLICK {
                (self.flick, self.flick_dir) = (FLICK_TICKS, if mx > 0.0 { 1 } else { -1 });
            }
        }
        if self.flick > 0 {
            self.flick -= 1;
            pad.sticks[0] = if self.flick_dir > 0 { 0xff } else { 0x00 };
            pad.sticks[1] = 0x80;
            if self.flick == 0 {
                self.flick_rest = FLICK_REST;
            }
        } else if self.flick_rest > 0 {
            self.flick_rest -= 1;
        }
        // Orbit camera: the mouse turns it by angle, 1:1; the right stick
        // (controller or keys) by speed, eased in and out.
        let orbit = o.orbit.then(|| {
            let (mx, my) = if r.captured && !menu { r.look } else { (0.0, 0.0) };
            // Gyro joins the mouse, in the same counts (0.15 degrees).
            let (mx, my) = (mx + r.gyro.0 / 0.15, my + r.gyro.1 / 0.15);
            let tilt = |s: u8| {
                let v = ((s as f32 - 128.0) / 127.0).clamp(-1.0, 1.0);
                v * v.abs()
            };
            let raw = if menu || self.flick > 0 { (0.0, 0.0) } else { (tilt(pad.sticks[0]), tilt(pad.sticks[1])) };
            self.stick.0 += (raw.0 - self.stick.0) * STICK_EASE;
            self.stick.1 += (raw.1 - self.stick.1) * STICK_EASE;
            if raw.0 == 0.0 && self.stick.0.abs() < 0.01 {
                self.stick.0 = 0.0;
            }
            if raw.1 == 0.0 && self.stick.1.abs() < 0.01 {
                self.stick.1 = 0.0;
            }
            OrbitIn {
                yaw: mx * ORBIT_PER_COUNT + r.snap,
                pitch: -my * ORBIT_PER_COUNT,
                stick_yaw: self.stick.0 * ORBIT_STICK_YAW,
                stick_pitch: -self.stick.1 * ORBIT_STICK_PITCH,
            }
        });
        // Plain mouse look also runs with the orbit on: it turns the game's
        // camera whenever the orbit hands back (cutscene cameras, places the
        // orbit cannot take).
        let cam_mouse = if o.mouse_look && r.captured && r.own_mouse && !menu {
            self.yaw_acc += r.look.0 * YAW_PER_COUNT;
            let step = self.yaw_acc.trunc();
            self.yaw_acc -= step;
            // Pitch is held as an angle (up positive). The game tilts up to
            // 0x154 units for full stick up and 640 for full down, so the
            // angle is turned into the stick value that gives it.
            self.pitch = (self.pitch - r.look.1 * YAW_PER_COUNT).clamp(-PITCH_DOWN, PITCH_UP);
            let ry = if self.pitch >= 0.0 { -self.pitch * 128.0 / PITCH_UP } else { -self.pitch * 128.0 / PITCH_DOWN };
            Some(CamMouse { yaw: step as i32, pitch: ry.round() as i16 })
        } else {
            self.yaw_acc = 0.0;
            self.pitch = 0.0;
            None
        };
        Shaped { pad, orbit, cam_mouse, latched, locked }
    }
}

/// What the app keeps for pictures between ticks.
#[derive(Debug, Clone, Copy, Default)]
pub struct Live {
    pub taps: Taps,
    /// The same for local co-op's players 2 to 4.
    pub seat_taps: [Taps; 4],
    /// Gyro motion read by pictures since the last tick (reading the
    /// controller's motion uses it up).
    gyro: (f32, f32),
}

impl Live {
    /// A picture between ticks: the controller's buttons and gyro now.
    pub fn see(&mut self, buttons: u16, gyro: (f32, f32)) {
        self.taps.see(buttons);
        self.gyro.0 += gyro.0;
        self.gyro.1 += gyro.1;
    }

    /// Gyro motion so far, for a picture.
    pub fn gyro(&self) -> (f32, f32) {
        self.gyro
    }

    /// Gyro motion for the tick: what pictures read, plus `now` (`off`:
    /// in a menu or locked on, it does not turn the camera).
    pub fn take_gyro(&mut self, now: (f32, f32), off: bool) -> (f32, f32) {
        let g = std::mem::take(&mut self.gyro);
        if off {
            return now;
        }
        (g.0 + now.0, g.1 + now.1)
    }

    /// What the next tick would give the game if it ran now.
    pub fn peek(shaper: &Shaper, o: &Options, r: &Raw) -> Shaped {
        Live::peek_two(shaper, o, r)[0]
    }

    /// The same, and what the tick after it would give with everything held
    /// as it is: the mouse and gyro have moved only once, and the stick
    /// eases on.
    pub fn peek_two(shaper: &Shaper, o: &Options, r: &Raw) -> [Shaped; 2] {
        let mut s = *shaper;
        let first = s.step(o, r);
        [first, s.step(o, &Raw { look: (0.0, 0.0), gyro: (0.0, 0.0), snap: 0.0, switch: false, ..*r })]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: u16 = btn::CROSS;

    #[test]
    fn the_second_step_is_what_a_held_input_gives() {
        let o = Options { orbit: true, mouse_look: true, lockon_toggle: true, lock_button: false, crouch_toggle: true };
        let mut pad = PadInput::default();
        pad.sticks = [0xff, 0x80, 0x80, 0x80];
        pad.buttons = btn::L2;
        let r = Raw { pad, look: (30.0, 4.0), gyro: (0.0, 0.0), switch: false, lock_tap: false, snap: 0.0, lock: None, menu: false, captured: true, own_mouse: true };
        let mut s = Shaper::default();
        let two = Live::peek_two(&s, &o, &r);
        assert_eq!(two[0], s.step(&o, &r));
        assert_eq!(two[1], s.step(&o, &Raw { look: (0.0, 0.0), ..r }));
        let turn = two.map(|t| t.orbit.expect("orbit"));
        assert!(turn[0].yaw != 0.0 && turn[1].yaw == 0.0);
        assert!(turn[1].stick_yaw.abs() > turn[0].stick_yaw.abs());
        assert_eq!(two[0].latched, two[1].latched);
    }

    #[test]
    fn a_tap_between_ticks_reaches_the_game_once() {
        let mut t = Taps::default();
        assert_eq!(t.take(0), 0);
        t.see(X);
        assert_eq!(t.peek(X), X);
        t.see(0);
        // The pictures after it already show it, and so does the tick.
        assert_eq!(t.peek(0), X);
        assert_eq!(t.take(0), X);
        assert_eq!(t.take(0), 0);
        assert_eq!(t.take(0), 0);
    }

    #[test]
    fn a_tap_right_after_a_hold_is_seen_as_a_new_press() {
        let mut t = Taps::default();
        assert_eq!(t.take(X), X);
        for b in [0, X, 0] {
            t.see(b);
        }
        assert_eq!([t.take(0), t.take(0), t.take(0)], [0, X, 0]);
    }

    #[test]
    fn a_hold_is_never_broken_up() {
        let mut t = Taps::default();
        for _ in 0..5 {
            t.see(X);
            t.see(X);
            assert_eq!(t.take(X), X);
        }
        assert_eq!(t.take(0), 0);
        assert_eq!(t.take(0), 0);
    }

    fn raw() -> Raw {
        Raw { pad: PadInput::default(), look: (0.0, 0.0), gyro: (0.0, 0.0), switch: false, lock_tap: false, snap: 0.0, lock: None, menu: false, captured: true, own_mouse: true }
    }
    const O: Options = Options { orbit: true, mouse_look: true, lockon_toggle: true, lock_button: false, crouch_toggle: true };

    #[test]
    fn any_number_of_pictures_leaves_the_tick_the_same() {
        let input = |i: u32| {
            let mut r = raw();
            r.pad.buttons = if i % 7 < 3 { btn::R1 } else { 0 } | if i % 11 < 2 { btn::L2 } else { 0 };
            r.pad.sticks[0] = (i * 37 % 256) as u8;
            r.look = ((i % 13) as f32 * 9.0 - 50.0, (i % 5) as f32 - 2.0);
            r.lock = (i % 40 > 20).then_some(LockOut { target: 1, pos: [0.0; 3], held: i % 2 == 0, life: None });
            r.switch = i % 17 == 0;
            r
        };
        let (mut a, mut b) = (Shaper::default(), Shaper::default());
        for i in 0..400 {
            for k in 0..i % 4 {
                let _ = Live::peek(&b, &O, &input(i * 5 + k));
            }
            // The last picture before a tick, with the tick's input, gives
            // the tick's own result.
            let shown = Live::peek(&b, &O, &input(i));
            assert_eq!(a.step(&O, &input(i)), b.step(&O, &input(i)));
            assert_eq!(a, b);
            let mut c = a;
            let _ = (shown, c.step(&O, &input(i)));
        }
    }

    #[test]
    fn the_toggle_latches_once_per_press() {
        let mut s = Shaper::default();
        let mut r = raw();
        r.pad.buttons = btn::R1;
        for _ in 0..3 {
            assert!(Live::peek(&s, &O, &r).pad.buttons & btn::R1 != 0);
        }
        assert!(s.step(&O, &r).pad.buttons & btn::R1 != 0);
        r.pad.buttons = 0;
        assert!(s.step(&O, &r).pad.buttons & btn::R1 != 0);
        r.pad.buttons = btn::R1;
        assert!(s.step(&O, &r).pad.buttons & btn::R1 == 0);
    }
}
