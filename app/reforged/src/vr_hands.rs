//! VR motion controllers to game input (F1 > Extras > VR motion gestures).
//!
//! Buttons (both layouts the same, by position):
//! - right trigger: main weapon (Cross), right grip: pick up / search
//!   (Circle), A: sub-weapon (Square), B: throw (Triangle), right stick
//!   click: centre camera (R3), right stick left/right: turn.
//! - left trigger: lock-on (R1), left grip: guard (L1), left stick: move,
//!   left stick click: crouch (L2), X: map (Select), Y / menu: pause (Start).
//!
//! Gestures (when on):
//! - raise the left hand in front of you (shield up): guard, as if the
//!   left grip were held.
//! - swing the right hand: a main-weapon attack.
//! - swing either hand while guarding: parry (`sor_machine::parry`; its
//!   timing is the F1 > Extras > Parry row, Off means no parry).
//!
//! With the VR physical sword on (`sor_machine::vr_physical`) a swing
//! plays no attack: the blade itself hits. A hand holding a prop (VR grab
//! and throw) has its grip taken off the buttons.

use sor_vr::Hands;

use crate::input::btn;

/// Hand speed (m/s) at which a swing fires, and below which it re-arms.
const SWING_FIRE: f32 = 2.2;
const SWING_REARM: f32 = 1.2;
/// Seconds between two swings of one hand.
const SWING_COOLDOWN: f32 = 0.3;
/// Shield up: the left hand this far in front of the head (m) and no lower
/// than this below it; released a little further back / lower.
const SHIELD_FWD: (f32, f32) = (0.18, 0.12);
const SHIELD_LOW: (f32, f32) = (-0.55, -0.65);
/// Trigger / grip pressed.
const PULL: f32 = 0.55;
const STICK_DEAD: f32 = 0.15;
/// Snap turn: stick past this fires one step; back under the other re-arms.
const SNAP_FIRE: f32 = 0.7;
const SNAP_REARM: f32 = 0.3;

/// What the controllers did since the game last read them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VrPad {
    /// The controllers are on: their sticks replace the game pad's.
    pub active: bool,
    /// Buttons held now.
    pub held: u16,
    /// Buttons pressed by a gesture since the last read (pressed for a
    /// few game ticks).
    pub pulses: u16,
    /// Parry presses since the last read.
    pub parries: u32,
    /// Left stick (move) and right stick x (turn), -1..1, y up.
    pub left: [f32; 2],
    pub turn: f32,
    /// Snap turns since the last read, in radians (right positive).
    pub snap: f32,
}

/// A vibration to play: hand (0 left, 1 right), amplitude, seconds.
pub type Buzz = (usize, f32, f32);

#[derive(Debug, Default)]
pub struct Gestures {
    /// A swing fired and the hand has not slowed down since.
    spent: [bool; 2],
    cool: [f32; 2],
    shield: bool,
    guard_was: bool,
    parried_seen: u32,
    /// The stick went back to the middle since the last snap turn.
    snap_ready: bool,
}

fn len(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// The head's forward direction on the floor (-z turned by its yaw).
fn head_forward(q: [f32; 4]) -> [f32; 2] {
    let [x, y, z, w] = q;
    // Rotated (0, 0, -1).
    let f = [-(2.0 * (x * z + w * y)), -(1.0 - 2.0 * (x * x + y * y))];
    let n = f[0].hypot(f[1]);
    if n > 1e-4 { [f[0] / n, f[1] / n] } else { [0.0, -1.0] }
}

impl Gestures {
    /// One headset frame: adds to `pad` and returns vibrations to play.
    /// `parried` is the parry hook's running count (for a buzz on each).
    /// `snap_deg`: snap-turn step (0: smooth turning on the stick).
    /// `physical`: the real blade hits (a swing plays no attack);
    /// `holding`: a hand (left, right) holds a prop (its grip is no button).
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, h: &Hands, dt: f32, gestures: bool, snap_deg: f32, parried: u32, physical: bool, holding: [bool; 2], pad: &mut VrPad) -> Vec<Buzz> {
        let mut buzz = Vec::new();
        let (l, r) = (&h.left, &h.right);
        pad.active = l.active || r.active;
        if !pad.active {
            pad.held = 0;
            pad.left = [0.0; 2];
            pad.turn = 0.0;
            self.parried_seen = parried;
            return buzz;
        }
        let mut held = 0u16;
        let mut on = |c: bool, b: u16| {
            if c {
                held |= b;
            }
        };
        on(r.trigger > PULL, btn::CROSS);
        on(r.grip > PULL && !holding[1], btn::CIRCLE);
        on(r.primary, btn::SQUARE);
        on(r.secondary, btn::TRIANGLE);
        on(r.stick_click, btn::R3);
        on(l.trigger > PULL, btn::R1);
        on(l.grip > PULL && !holding[0], btn::L1);
        on(l.stick_click, btn::L2);
        on(l.primary, btn::SELECT);
        on(l.secondary || l.menu, btn::START);
        let dead = |v: f32| if v.abs() < STICK_DEAD { 0.0 } else { v };
        pad.left = [dead(l.stick[0]), dead(l.stick[1])];
        pad.turn = 0.0;
        let x = r.stick[0];
        if snap_deg <= 0.0 {
            pad.turn = dead(x);
        } else if x.abs() < SNAP_REARM {
            self.snap_ready = true;
        } else if self.snap_ready && x.abs() > SNAP_FIRE {
            self.snap_ready = false;
            pad.snap += snap_deg.to_radians() * x.signum();
            buzz.push((1, 0.15, 0.02));
        }

        // Shield up (left hand in front of the head).
        if gestures {
            if let (Some((hp, hq)), Some(lp)) = (h.head, l.position) {
                let f = head_forward(hq);
                let rel = [lp[0] - hp[0], lp[1] - hp[1], lp[2] - hp[2]];
                let fwd = rel[0] * f[0] + rel[2] * f[1];
                let (fw, lo) = if self.shield { (SHIELD_FWD.1, SHIELD_LOW.1) } else { (SHIELD_FWD.0, SHIELD_LOW.0) };
                self.shield = fwd > fw && rel[1] > lo;
            } else {
                self.shield = false;
            }
            if self.shield {
                held |= btn::L1;
            }
        } else {
            self.shield = false;
        }
        let guard = held & btn::L1 != 0;
        if guard && !self.guard_was {
            // The parry window opens with the fresh guard (the hook sees
            // the button); a light tap says the shield is up.
            buzz.push((0, 0.25, 0.03));
        }
        self.guard_was = guard;

        // Swings.
        for (i, hand) in [l, r].into_iter().enumerate() {
            self.cool[i] = (self.cool[i] - dt).max(0.0);
            let speed = hand.velocity.map_or(0.0, len);
            if speed < SWING_REARM {
                self.spent[i] = false;
            }
            if !gestures || self.spent[i] || self.cool[i] > 0.0 || speed < SWING_FIRE {
                continue;
            }
            self.spent[i] = true;
            self.cool[i] = SWING_COOLDOWN;
            if guard {
                pad.parries += 1;
                buzz.push((i, 0.5, 0.05));
            } else if i == 1 && !physical {
                pad.pulses |= btn::CROSS;
                buzz.push((1, 0.3, 0.04));
            }
        }
        if parried != self.parried_seen {
            self.parried_seen = parried;
            buzz.push((0, 1.0, 0.15));
            buzz.push((1, 1.0, 0.15));
        }
        pad.held = held;
        buzz
    }
}

/// Merges the controllers into the game pad for a tick: buttons held or
/// pulsed, the left stick when it is pushed and the turn on the right
/// stick's x. `pulse_ticks` keeps gesture presses down for 3 ticks.
pub fn merge(v: &VrPad, pulse_ticks: &mut [u8; 16], pad: &mut sor_platform::pad::PadInput) {
    if !v.active {
        return;
    }
    for (b, t) in pulse_ticks.iter_mut().enumerate() {
        if v.pulses & (1 << b) != 0 {
            *t = 3;
        }
        if *t > 0 {
            *t -= 1;
            pad.buttons |= 1 << b;
        }
    }
    pad.buttons |= v.held;
    let byte = |x: f32| (128.0 + x.clamp(-1.0, 1.0) * 127.0).round() as u8;
    if v.left != [0.0; 2] {
        pad.sticks[2] = byte(v.left[0]);
        pad.sticks[3] = byte(-v.left[1]);
    }
    if v.turn != 0.0 {
        pad.sticks[0] = byte(v.turn);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sor_vr::Hand;

    fn hands() -> Hands {
        let hand = Hand { active: true, ..Default::default() };
        Hands { left: hand, right: hand, head: Some(([0.0, 1.6, 0.0], [0.0, 0.0, 0.0, 1.0])), gaze: None }
    }

    #[test]
    fn buttons_map() {
        let mut h = hands();
        h.right.trigger = 1.0;
        h.left.grip = 1.0;
        let (mut g, mut p) = (Gestures::default(), VrPad::default());
        g.step(&h, 0.011, false, 0.0, 0, false, [false; 2], &mut p);
        assert_eq!(p.held, btn::CROSS | btn::L1);
    }

    #[test]
    fn shield_up_guards_and_swing_parries() {
        let mut h = hands();
        // Left hand 30 cm in front of the eyes, 20 cm lower: shield up.
        h.left.position = Some([0.0, 1.4, -0.3]);
        let (mut g, mut p) = (Gestures::default(), VrPad::default());
        let buzz = g.step(&h, 0.011, true, 0.0, 0, false, [false; 2], &mut p);
        assert!(p.held & btn::L1 != 0 && !buzz.is_empty());
        h.right.velocity = Some([3.0, 0.0, 0.0]);
        g.step(&h, 0.011, true, 0.0, 0, false, [false; 2], &mut p);
        assert_eq!((p.parries, p.pulses), (1, 0));
        // Held fast: no second swing until the hand slows down.
        g.step(&h, 0.5, true, 0.0, 0, false, [false; 2], &mut p);
        assert_eq!(p.parries, 1);
    }

    #[test]
    fn swing_attacks_with_shield_down() {
        let mut h = hands();
        h.left.position = Some([0.2, 0.9, 0.0]);
        h.right.velocity = Some([0.0, -3.0, 0.0]);
        let (mut g, mut p) = (Gestures::default(), VrPad::default());
        g.step(&h, 0.011, true, 0.0, 0, false, [false; 2], &mut p);
        assert_eq!((p.held & btn::L1, p.pulses, p.parries), (0, btn::CROSS, 0));
        // Gestures off: nothing.
        let (mut g, mut p) = (Gestures::default(), VrPad::default());
        g.step(&h, 0.011, false, 0.0, 0, false, [false; 2], &mut p);
        assert_eq!(p.pulses, 0);
    }

    #[test]
    fn physical_sword_and_held_props() {
        let mut h = hands();
        h.left.position = Some([0.2, 0.9, 0.0]);
        h.right.velocity = Some([0.0, -3.0, 0.0]);
        let (mut g, mut p) = (Gestures::default(), VrPad::default());
        // The real blade hits: a swing plays no attack.
        g.step(&h, 0.011, true, 0.0, 0, true, [false; 2], &mut p);
        assert_eq!(p.pulses, 0);
        // A hand holding a prop: its grip is not a button.
        h.right.velocity = None;
        h.left.grip = 1.0;
        h.right.grip = 1.0;
        g.step(&h, 0.011, false, 0.0, 0, true, [true, false], &mut p);
        assert_eq!(p.held & (btn::L1 | btn::CIRCLE), btn::CIRCLE);
    }

    #[test]
    fn snap_turn_steps_once_per_push() {
        let mut h = hands();
        let (mut g, mut p) = (Gestures::default(), VrPad::default());
        h.right.stick = [0.0, 0.0];
        g.step(&h, 0.011, false, 30.0, 0, false, [false; 2], &mut p);
        h.right.stick = [0.9, 0.0];
        for _ in 0..10 {
            g.step(&h, 0.011, false, 30.0, 0, false, [false; 2], &mut p);
        }
        assert!((p.snap - 30f32.to_radians()).abs() < 1e-5 && p.turn == 0.0);
        h.right.stick = [0.1, 0.0];
        g.step(&h, 0.011, false, 30.0, 0, false, [false; 2], &mut p);
        h.right.stick = [-0.9, 0.0];
        g.step(&h, 0.011, false, 30.0, 0, false, [false; 2], &mut p);
        assert!(p.snap.abs() < 1e-5);
        // Smooth: the stick turns, no steps.
        let (mut g, mut p) = (Gestures::default(), VrPad::default());
        g.step(&h, 0.011, false, 0.0, 0, false, [false; 2], &mut p);
        assert!(p.turn < -0.8 && p.snap == 0.0);
    }

    #[test]
    fn merge_pulses_three_ticks() {
        let v = VrPad { active: true, pulses: btn::CROSS, left: [0.0, 1.0], ..Default::default() };
        let mut t = [0u8; 16];
        let mut pad = sor_platform::pad::PadInput { sticks: [0x80; 4], ..Default::default() };
        merge(&v, &mut t, &mut pad);
        assert!(pad.buttons & btn::CROSS != 0);
        assert_eq!(pad.sticks[3], 1);
        let idle = VrPad { active: true, ..Default::default() };
        for n in 0..3 {
            let mut pad = sor_platform::pad::PadInput { sticks: [0x80; 4], ..Default::default() };
            merge(&idle, &mut t, &mut pad);
            assert_eq!(pad.buttons & btn::CROSS != 0, n < 2, "tick {n}");
        }
    }
}
