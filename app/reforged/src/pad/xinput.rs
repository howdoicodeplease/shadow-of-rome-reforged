//! Controllers through XInput when the game runs under Wine or Proton
//! (Steam Deck, Linux). Windows itself uses `gilrs` (Windows.Gaming.Input),
//! as before.
//!
//! gilrs asks Windows.Gaming.Input for each pad's `NonRoamableId` and gives
//! up on every controller when that fails. Wine does not implement it, and
//! Proton answers only for Steam Input's virtual pad: with Steam Input off
//! for a pad (or the game started outside Steam) no controller worked at
//! all. XInput is the interface Wine and Proton support for every pad.
//!
//! `SOR_XINPUT=1` / `0` forces it on or off (tests).

use gilrs::Button;

/// One pad's reading: sticks -1..1 with down / right positive, triggers
/// 0..1, `buttons` as XInput's `wButtons`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct XiPad {
    pub buttons: u16,
    pub left: (f32, f32),
    pub right: (f32, f32),
    pub l2: f32,
    pub r2: f32,
}

/// XInput button bits and the gilrs button at the same position.
const BUTTONS: [(u16, Button); 15] = [
    (0x0001, Button::DPadUp),
    (0x0002, Button::DPadDown),
    (0x0004, Button::DPadLeft),
    (0x0008, Button::DPadRight),
    (0x0010, Button::Start),
    (0x0020, Button::Select),
    (0x0040, Button::LeftThumb),
    (0x0080, Button::RightThumb),
    (0x0100, Button::LeftTrigger),
    (0x0200, Button::RightTrigger),
    (0x0400, Button::Mode),
    (0x1000, Button::South),
    (0x2000, Button::East),
    (0x4000, Button::West),
    (0x8000, Button::North),
];

/// Trigger travel that counts as pressed where a plain button is wanted
/// (menus, rebinding); play uses the player's own press points.
const TRIGGER: f32 = 0.25;

impl XiPad {
    pub fn held(&self, b: Button) -> bool {
        match b {
            Button::LeftTrigger2 => self.l2 > TRIGGER,
            Button::RightTrigger2 => self.r2 > TRIGGER,
            _ => BUTTONS.iter().any(|x| x.1 == b && self.buttons & x.0 != 0),
        }
    }

    /// The buttons held now that were not held in `prev`.
    pub fn newly(&self, prev: &XiPad) -> Vec<Button> {
        BUTTONS
            .iter()
            .map(|x| x.1)
            .chain([Button::LeftTrigger2, Button::RightTrigger2])
            .filter(|&b| self.held(b) && !prev.held(b))
            .collect()
    }

    /// A stick is well off centre.
    pub fn stick_moved(&self) -> bool {
        [self.left.0, self.left.1, self.right.0, self.right.1].iter().any(|v| v.abs() > 0.5)
    }

    /// From XInput's own numbers (up positive, triggers 0..255).
    #[cfg(any(windows, test))]
    fn from_raw(buttons: u16, l: (i16, i16), r: (i16, i16), lt: u8, rt: u8) -> XiPad {
        let a = |v: i16| (v as f32 / 32767.0).max(-1.0);
        XiPad {
            buttons,
            left: (a(l.0), -a(l.1)),
            right: (a(r.0), -a(r.1)),
            l2: lt as f32 / 255.0,
            r2: rt as f32 / 255.0,
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::XiPad;
    use rusty_xinput::XInputHandle;
    use std::time::{Duration, Instant};

    /// Empty places are looked at this often (asking about a pad that is
    /// not there is slow).
    const LOOK: Duration = Duration::from_secs(1);

    pub struct XInputPads {
        xi: XInputHandle,
        pads: [Option<XiPad>; 4],
        looked: Option<Instant>,
        /// Motors last sent, per place.
        sent: [(u16, u16); 4],
    }

    impl XInputPads {
        /// Some under Wine / Proton (or when `SOR_XINPUT=1`).
        pub fn start() -> Option<XInputPads> {
            let on = match std::env::var("SOR_XINPUT").ok().as_deref().map(str::trim) {
                Some("0") => false,
                Some("1") => true,
                _ => crate::proton::wine(),
            };
            if !on {
                return None;
            }
            match XInputHandle::load_default() {
                Ok(xi) => {
                    println!("reforged: controllers through XInput (Wine / Proton)");
                    let mut p = XInputPads { xi, pads: [None; 4], looked: None, sent: [(0, 0); 4] };
                    p.poll();
                    Some(p)
                }
                Err(e) => {
                    eprintln!("reforged: XInput did not load: {e:?}");
                    None
                }
            }
        }

        /// Reads every pad. Returns what each place held before.
        pub fn poll(&mut self) -> [Option<XiPad>; 4] {
            let before = self.pads;
            let look = self.looked.map_or(true, |t| t.elapsed() >= LOOK);
            if look {
                self.looked = Some(Instant::now());
            }
            for i in 0..4 {
                if self.pads[i].is_none() && !look {
                    continue;
                }
                self.pads[i] = self.xi.get_state(i as u32).ok().map(|s| {
                    XiPad::from_raw(s.raw.Gamepad.wButtons, s.left_stick_raw(), s.right_stick_raw(), s.left_trigger(), s.right_trigger())
                });
                match (before[i].is_some(), self.pads[i].is_some()) {
                    (false, true) => println!("reforged: controller {} connected (XInput)", i + 1),
                    (true, false) => {
                        println!("reforged: controller {} gone (XInput)", i + 1);
                        self.sent[i] = (0, 0);
                    }
                    _ => {}
                }
            }
            before
        }

        pub fn pad(&self, i: u32) -> Option<XiPad> {
            self.pads.get(i as usize).copied().flatten()
        }

        /// The places that hold a pad.
        pub fn connected(&self) -> Vec<u32> {
            (0..4).filter(|&i| self.pad(i).is_some()).collect()
        }

        /// Rumble on pad `on` (none: all quiet); motors 0..1.
        pub fn rumble(&mut self, on: Option<u32>, strong: f32, weak: f32) {
            let m = |v: f32| (v.clamp(0.0, 1.0) * 65535.0) as u16;
            for i in 0..4u32 {
                let want = if on == Some(i) { (m(strong), m(weak)) } else { (0, 0) };
                if self.pad(i).is_none() || self.sent[i as usize] == want {
                    continue;
                }
                if self.xi.set_state(i, want.0, want.1).is_ok() {
                    self.sent[i as usize] = want;
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::XiPad;

    /// Native Linux reads pads through gilrs (evdev).
    pub struct XInputPads;

    impl XInputPads {
        pub fn start() -> Option<XInputPads> {
            None
        }
        pub fn poll(&mut self) -> [Option<XiPad>; 4] {
            [None; 4]
        }
        pub fn pad(&self, _: u32) -> Option<XiPad> {
            None
        }
        pub fn connected(&self) -> Vec<u32> {
            Vec::new()
        }
        pub fn rumble(&mut self, _: Option<u32>, _: f32, _: f32) {}
    }
}

pub use imp::XInputPads;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readings_keep_the_ps2s_directions() {
        // Left stick up-left, right stick right, A + LB, L2 half way.
        let p = XiPad::from_raw(0x1100, (-32768, 32767), (32767, 0), 128, 0);
        assert_eq!(p.left, (-1.0, -1.0), "up is negative on the PS2");
        assert_eq!(p.right, (1.0, 0.0));
        assert!(p.held(Button::South) && p.held(Button::LeftTrigger) && p.held(Button::LeftTrigger2));
        assert!(!p.held(Button::RightTrigger2) && !p.held(Button::East));
        assert!(p.stick_moved());
        let q = XiPad { buttons: 0x1000, l2: 0.5, ..Default::default() };
        assert_eq!(p.newly(&q), vec![Button::LeftTrigger], "held buttons are not pressed again");
        assert!(!q.stick_moved());
    }

    #[test]
    fn every_ps2_button_has_a_place() {
        for &(_, name, b) in crate::gamepad::PS2_BUTTONS {
            let p = XiPad { buttons: !0, l2: 1.0, r2: 1.0, ..Default::default() };
            assert!(p.held(b), "{name}");
        }
    }
}
