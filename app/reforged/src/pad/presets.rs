//! Control presets: whole layouts for the controller and for keyboard and
//! mouse. Picking one rewrites the bindings (`controls.ini`); changing any
//! single binding afterwards makes the layout "Custom".
//!
//! What the PS2 buttons do in the game (see `input::ACTION_LABELS`):
//! Cross main weapon, Square sub-weapon, Triangle throw, Circle search /
//! pick up, L1 guard, R1 lock-on, L2 crouch, R2 first-person view (toggles
//! `mCamera_fps_mode`), L3 nothing, R3 centre camera, Select map, d-pad up /
//! left / right drop helmet / sub-weapon / main weapon, d-pad up / down
//! also look up / down while peeking (pl10 peep).

use gilrs::Button;

use crate::gamepad::{PadMap, PS2_BUTTONS};
use crate::input::{Controls, Input};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// The PS2 layout, button for button.
    Original,
    /// Modern: attacks on the right trigger and bumper, guard on the left
    /// trigger, lock-on on the right stick click (toggle), map on Menu,
    /// pause on View, crouch on B.
    Remastered,
    /// As Modern, with crouch on the left stick click so the thumbs stay
    /// on the sticks.
    Claw,
    /// Attacks on the shoulders: heavy (main weapon) R2, light (sub-weapon)
    /// R1, throw L2, lock-on held on L1 or toggled with R3.
    Action,
    /// For first-person play: attack on the right trigger, lock-on (aim)
    /// on the left trigger.
    Fps,
    /// Anything else.
    Custom,
}

impl Preset {
    pub const ALL: [Preset; 6] = [Preset::Original, Preset::Remastered, Preset::Claw, Preset::Action, Preset::Fps, Preset::Custom];

    pub fn label(self) -> &'static str {
        match self {
            Preset::Original => "Original",
            Preset::Remastered => "Modern",
            Preset::Claw => "Claw grip",
            Preset::Action => "Action",
            Preset::Fps => "FPS-style",
            Preset::Custom => "Custom",
        }
    }

    /// What a layout does, for the menu's help line when it is picked.
    #[allow(dead_code)]
    pub fn help(self, keyboard: bool) -> &'static str {
        match (self, keyboard) {
            (Preset::Original, false) => "The exact PS2 layout.",
            (Preset::Remastered, false) => "Main attack on the right trigger, sub-weapon on the right bumper, guard on the left trigger, lock-on on the right stick click, map on Menu, pause on View.",
            (Preset::Claw, false) => "As Modern, with crouch on the left stick click so your thumbs never leave the sticks.",
            (Preset::Fps, false) => "For first-person play: attack on the right trigger, lock-on on the left trigger.",
            (Preset::Original, true) => "The PS2 buttons on the keys: face buttons on I J K L, camera on the arrow keys.",
            (Preset::Remastered, true) => "WASD and the mouse: left click main attack, right click sub-weapon, Space throws.",
            (Preset::Action, false) => "Heavy attack R2, light attack R1, throw L2, hold L1 to lock on or press R3 to toggle it, guard on Circle / B, crouch on the left stick click.",
            (Preset::Action, true) => "Not used for keyboard and mouse: same as Modern.",
            (Preset::Claw, true) => "Not used for keyboard and mouse: same as Remastered.",
            (Preset::Fps, true) => "WASD and mouse look in the usual shooter layout.",
            (Preset::Custom, _) => "Your own bindings.",
        }
    }

    /// The controller layout, by PS2 button (`PS2_BUTTONS` order). `None`
    /// for Custom.
    pub fn pad_map(self) -> Option<PadMap> {
        use Button::*;
        let mut m = PadMap::default();
        let set = |m: &mut PadMap, ps2: &str, b: Button| {
            let i = PS2_BUTTONS.iter().position(|x| x.1 == ps2).expect("PS2 button");
            m.0[i] = b;
        };
        match self {
            Preset::Original => {}
            Preset::Remastered | Preset::Claw => {
                set(&mut m, "pad_cross", RightTrigger2); // main attack
                set(&mut m, "pad_square", RightTrigger); // sub attack
                set(&mut m, "pad_l1", LeftTrigger2); // guard
                set(&mut m, "pad_r1", RightThumb); // lock-on
                set(&mut m, "pad_r3", LeftTrigger); // centre camera
                set(&mut m, "pad_circle", South); // search / pick up
                set(&mut m, "pad_r2", West); // first-person view
                set(&mut m, "pad_select", Start); // map
                set(&mut m, "pad_start", Select); // pause
                if self == Preset::Claw {
                    set(&mut m, "pad_l2", LeftThumb); // crouch
                    set(&mut m, "pad_l3", East); // unused
                } else {
                    set(&mut m, "pad_l2", East); // crouch
                    set(&mut m, "pad_l3", LeftThumb); // unused
                }
            }
            Preset::Action => {
                set(&mut m, "pad_cross", RightTrigger2); // main (heavy) attack
                set(&mut m, "pad_square", RightTrigger); // sub (light) attack
                set(&mut m, "pad_triangle", LeftTrigger2); // throw weapon
                set(&mut m, "pad_r1", LeftTrigger); // lock-on (hold; R3 toggles)
                set(&mut m, "pad_circle", South); // search / pick up
                set(&mut m, "pad_l1", East); // guard
                set(&mut m, "pad_l2", LeftThumb); // crouch
                set(&mut m, "pad_r2", West); // first-person view
                set(&mut m, "pad_r3", North); // centre camera
                set(&mut m, "pad_l3", RightThumb); // unused by the game: R3 is the lock-on toggle
                set(&mut m, "pad_select", Start); // map
                set(&mut m, "pad_start", Select); // pause
            }
            Preset::Fps => {
                set(&mut m, "pad_cross", RightTrigger2); // attack
                set(&mut m, "pad_r1", LeftTrigger2); // lock-on / aim
                set(&mut m, "pad_square", RightTrigger); // sub attack
                set(&mut m, "pad_l2", East); // crouch
                set(&mut m, "pad_circle", West); // pick up
                set(&mut m, "pad_r2", South);
                set(&mut m, "pad_l3", LeftThumb);
            }
            Preset::Custom => return None,
        }
        Some(m)
    }

    /// Which preset a controller layout is.
    pub fn of_pad(m: &PadMap) -> Preset {
        Preset::ALL
            .into_iter()
            .find(|p| p.pad_map().as_ref() == Some(m))
            .unwrap_or(Preset::Custom)
    }

    /// Keyboard and mouse bindings, by `controls.ini` action name. `None`
    /// for Custom; Remastered is the game's default file.
    pub fn keys(self) -> Option<&'static [(&'static str, &'static str)]> {
        Some(match self {
            Preset::Original => &[
                ("left_stick_up", "W"),
                ("left_stick_down", "S"),
                ("left_stick_left", "A"),
                ("left_stick_right", "D"),
                ("walk", "LeftCtrl"),
                ("right_stick_up", "Up"),
                ("right_stick_down", "Down"),
                ("right_stick_left", "Left"),
                ("right_stick_right", "Right"),
                ("cross", "K"),
                ("circle", "L"),
                ("square", "J"),
                ("triangle", "I"),
                ("l1", "Q"),
                ("r1", "E"),
                ("l2", "1"),
                ("r2", "3"),
                ("l3", "C"),
                ("r3", "V"),
                ("start", "Enter"),
                ("select", "Backspace"),
                ("dpad_up", "T"),
                ("dpad_down", "G"),
                ("dpad_left", "F"),
                ("dpad_right", "H"),
                ("lock_switch", "Tab"),
                ("travel_map", "M"),
            ],
            Preset::Remastered | Preset::Claw | Preset::Action => &[
                ("left_stick_up", "W"),
                ("left_stick_down", "S"),
                ("left_stick_left", "A"),
                ("left_stick_right", "D"),
                ("walk", "LeftShift"),
                ("right_stick_up", "I"),
                ("right_stick_down", "K"),
                ("right_stick_left", "J"),
                ("right_stick_right", "L"),
                ("cross", "Mouse1, Z"),
                ("circle", "E, X"),
                ("square", "Mouse2"),
                ("triangle", "Space"),
                ("l1", "Q"),
                ("r1", "Tab, Mouse5"),
                ("l2", "LeftCtrl, Mouse4"),
                ("r2", "R"),
                ("l3", "C"),
                ("r3", "Mouse3, V"),
                ("start", "Enter"),
                ("select", "Backspace"),
                ("dpad_up", "Up, WheelUp"),
                ("dpad_down", "Down, WheelDown"),
                ("dpad_left", "Left"),
                ("dpad_right", "G, Right"),
                ("lock_switch", "F"),
                ("travel_map", "M"),
            ],
            Preset::Fps => &[
                ("left_stick_up", "W"),
                ("left_stick_down", "S"),
                ("left_stick_left", "A"),
                ("left_stick_right", "D"),
                ("walk", "LeftAlt"),
                ("right_stick_up", "I"),
                ("right_stick_down", "K"),
                ("right_stick_left", "J"),
                ("right_stick_right", "L"),
                ("cross", "Mouse1"),
                ("circle", "E"),
                ("square", "Mouse4, Q"),
                ("triangle", "G"),
                ("l1", "LeftShift"),
                ("r1", "Mouse2"),
                ("l2", "LeftCtrl, C"),
                ("r2", "R"),
                ("l3", "Space"),
                ("r3", "Mouse3"),
                ("start", "Enter"),
                ("select", "M"),
                ("dpad_up", "1"),
                ("dpad_down", "2"),
                ("dpad_left", "3"),
                ("dpad_right", "4"),
                ("lock_switch", "F, Mouse5"),
                ("travel_map", "N"),
            ],
            Preset::Custom => return None,
        })
    }
}

/// `controls.ini` action names, in the file's order (the same order as
/// `input::ACTION_LABELS`).
pub const ACTION_NAMES: [&str; 27] = [
    "left_stick_up", "left_stick_down", "left_stick_left", "left_stick_right", "walk",
    "right_stick_up", "right_stick_down", "right_stick_left", "right_stick_right",
    "cross", "circle", "square", "triangle", "l1", "r1", "l2", "r2", "l3", "r3",
    "start", "select", "dpad_up", "dpad_down", "dpad_left", "dpad_right", "lock_switch",
    "travel_map",
];

/// The keys the layouts use, by their `controls.ini` names.
pub fn parse_key(name: &str) -> Option<Input> {
    use winit::event::MouseButton as M;
    use winit::keyboard::KeyCode::*;
    let n = name.trim();
    let mouse = |b| Some(Input::Mouse(b));
    match n {
        "Mouse1" => return mouse(M::Left),
        "Mouse2" => return mouse(M::Right),
        "Mouse3" => return mouse(M::Middle),
        "Mouse4" => return mouse(M::Back),
        "Mouse5" => return mouse(M::Forward),
        "WheelUp" => return Some(Input::WheelUp),
        "WheelDown" => return Some(Input::WheelDown),
        _ => {}
    }
    const LETTERS: [winit::keyboard::KeyCode; 26] = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO,
        KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    ];
    const DIGITS: [winit::keyboard::KeyCode; 10] =
        [Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
    let b = n.as_bytes();
    if b.len() == 1 && b[0].is_ascii_uppercase() {
        return Some(Input::Key(LETTERS[(b[0] - b'A') as usize]));
    }
    if b.len() == 1 && b[0].is_ascii_digit() {
        return Some(Input::Key(DIGITS[(b[0] - b'0') as usize]));
    }
    Some(Input::Key(match n {
        "Space" => Space,
        "Enter" => Enter,
        "Tab" => Tab,
        "Backspace" => Backspace,
        "Up" => ArrowUp,
        "Down" => ArrowDown,
        "Left" => ArrowLeft,
        "Right" => ArrowRight,
        "LeftShift" => ShiftLeft,
        "LeftCtrl" => ControlLeft,
        "LeftAlt" => AltLeft,
        _ => return None,
    }))
}

/// Rewrites every keyboard and mouse binding to layout `p`.
pub fn apply_keys(controls: &mut Controls, p: Preset) {
    let Some(keys) = p.keys() else { return };
    // Clear everything first, so a key moving between actions never
    // collides with its old place.
    for i in 0..ACTION_NAMES.len() {
        while !controls.bindings(i).is_empty() {
            let _ = controls.set_binding(i, 0, None);
        }
    }
    for &(name, list) in keys {
        let Some(i) = ACTION_NAMES.iter().position(|n| *n == name) else { continue };
        for (slot, k) in list.split(',').map(str::trim).enumerate() {
            match parse_key(k) {
                Some(inp) => {
                    if let Err(e) = controls.set_binding(i, slot, Some(inp)) {
                        eprintln!("reforged: layout {}: {k}: {e}", p.label());
                    }
                }
                None => eprintln!("reforged: layout {}: unknown key {k}", p.label()),
            }
        }
    }
}

/// Which keyboard layout the bindings are (Custom when none matches).
pub fn of_keys(controls: &Controls) -> Preset {
    for p in [Preset::Remastered, Preset::Original, Preset::Fps] {
        let Some(keys) = p.keys() else { continue };
        let same = keys.iter().all(|&(name, list)| {
            let Some(i) = ACTION_NAMES.iter().position(|n| *n == name) else { return false };
            let want: Vec<Option<Input>> = list.split(',').map(parse_key).collect();
            let have: Vec<Option<Input>> = controls.bindings(i).iter().map(|&x| Some(x)).collect();
            want == have
        });
        if same {
            return p;
        }
    }
    Preset::Custom
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_reach_every_button_once() {
        for p in Preset::ALL {
            let Some(m) = p.pad_map() else { continue };
            for (i, a) in m.0.iter().enumerate() {
                for b in &m.0[i + 1..] {
                    assert_ne!(a, b, "{p:?}: {a:?} used twice");
                }
            }
            assert_eq!(Preset::of_pad(&m), p);
        }
        assert_eq!(Preset::of_pad(&PadMap::default()), Preset::Original);
    }

    #[test]
    fn key_layouts_have_no_clashes() {
        for p in Preset::ALL {
            let Some(keys) = p.keys() else { continue };
            assert_eq!(keys.len(), 27, "{p:?}");
            let mut seen = Vec::new();
            for &(_, list) in keys {
                for k in list.split(',').map(str::trim) {
                    assert!(!seen.contains(&k), "{p:?}: {k} bound twice");
                    seen.push(k);
                }
            }
        }
    }

    #[test]
    fn key_names_read_back_and_follow_the_file() {
        for p in Preset::ALL {
            let Some(keys) = p.keys() else { continue };
            for &(_, list) in keys {
                for k in list.split(',').map(str::trim) {
                    let i = parse_key(k).unwrap_or_else(|| panic!("{k}"));
                    assert_eq!(crate::input::input_name(i).as_deref(), Some(k));
                }
            }
        }
        // ACTION_NAMES is the controls.ini order.
        let dir = std::env::temp_dir().join(format!("pad-presets-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut c = Controls::load(&dir);
        let text = std::fs::read_to_string(dir.join("controls.ini")).unwrap();
        let mut at = 0;
        for name in ACTION_NAMES {
            let k = text[at..].find(&format!("\n{name} =")).unwrap_or_else(|| panic!("{name} out of order"));
            at += k + 1;
        }
        assert_eq!(ACTION_NAMES.len(), crate::input::ACTION_LABELS.len());
        // The default file is the Remastered layout; switching round trips.
        assert_eq!(of_keys(&c), Preset::Remastered);
        apply_keys(&mut c, Preset::Original);
        assert_eq!(of_keys(&c), Preset::Original);
        apply_keys(&mut c, Preset::Fps);
        assert_eq!(of_keys(&c), Preset::Fps);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn layouts_use_each_button_once() {
        for p in Preset::ALL {
            let Some(m) = p.pad_map() else { continue };
            for (i, a) in m.0.iter().enumerate() {
                assert!(!m.0[i + 1..].contains(a), "{p:?}: {a:?} twice");
            }
            assert_eq!(Preset::of_pad(&m), p);
        }
    }

    #[test]
    fn action_layout_and_lock_toggle_round_trip() {
        let dir = std::env::temp_dir().join(format!("pad-action-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut c = Controls::load(&dir);
        let mut o = super::super::PadOptions::default();
        let i = Preset::ALL.iter().position(|&p| p == Preset::Action).unwrap();
        o.set(super::super::Id::PadPreset, i as f32, &mut c);
        assert_eq!(c.pad_lock_toggle, Some(Button::RightThumb));
        assert!(!c.lockon_toggle);
        let d = Controls::load(&dir);
        assert_eq!(d.pad_lock_toggle, Some(Button::RightThumb));
        assert_eq!(Preset::of_pad(&d.pad_map), Preset::Action);
        o.set(super::super::Id::PadPreset, 1.0, &mut c);
        assert_eq!(c.pad_lock_toggle, None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
