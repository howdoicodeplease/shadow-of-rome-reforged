//! Xbox One / Series pads on Windows: rumble with impulse triggers through
//! Windows.Gaming.Input (the only API that drives the trigger motors).
//! Elsewhere, and for other pads, rumble goes through gilrs.

#[cfg(windows)]
mod imp {
    use windows::Gaming::Input::{Gamepad, GamepadVibration};

    pub struct XboxRumble {
        last: Option<[f64; 4]>,
        failed: bool,
    }

    impl XboxRumble {
        pub fn new() -> XboxRumble {
            XboxRumble { last: None, failed: false }
        }

        /// True when Windows sees at least one Xbox pad.
        pub fn available(&mut self) -> bool {
            !self.failed && Gamepad::Gamepads().map(|v| v.Size().unwrap_or(0) > 0).unwrap_or(false)
        }

        /// Motors and triggers, 0..1. Sent to every Xbox pad (only one
        /// plays the game); unchanged values are not resent.
        pub fn set(&mut self, strong: f32, weak: f32, left_trigger: f32, right_trigger: f32) -> bool {
            let v = [strong as f64, weak as f64, left_trigger as f64, right_trigger as f64];
            if self.last == Some(v) || self.failed {
                return !self.failed;
            }
            let pads = match Gamepad::Gamepads() {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("reforged: Xbox rumble unavailable: {e}");
                    self.failed = true;
                    return false;
                }
            };
            let vib = GamepadVibration { LeftMotor: v[0], RightMotor: v[1], LeftTrigger: v[2], RightTrigger: v[3] };
            let n = pads.Size().unwrap_or(0);
            for i in 0..n {
                if let Ok(p) = pads.GetAt(i) {
                    let _ = p.SetVibration(vib);
                }
            }
            self.last = Some(v);
            n > 0
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub struct XboxRumble;

    impl XboxRumble {
        pub fn new() -> XboxRumble {
            XboxRumble
        }
        pub fn available(&mut self) -> bool {
            false
        }
        pub fn set(&mut self, _: f32, _: f32, _: f32, _: f32) -> bool {
            false
        }
    }
}

pub use imp::XboxRumble;
