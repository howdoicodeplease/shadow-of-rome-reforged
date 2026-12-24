//! Which button pictures the game's icons show (see
//! `sor_render::prompts`): the keys and mouse buttons bound in
//! `controls.ini` while keyboard and mouse were used last, or the
//! controller's own buttons (PlayStation shapes, Xbox or Nintendo
//! letters) once a controller was.

use gilrs::Button;
use sor_render::prompts::{Prompt, PromptSet};
use winit::event::MouseButton;

use crate::gamepad::{button_label, PadKind};
use crate::input::{display_name, Controls, Input};

/// `Controls` action indices (`ACTIONS` order) of the PS2 buttons.
const CROSS: usize = 9;
const CIRCLE: usize = 10;
const SQUARE: usize = 11;
const TRIANGLE: usize = 12;
const R2: usize = 16;

/// `PadMap` indices (`PS2_BUTTONS` order).
const PAD_CROSS: usize = 0;
const PAD_CIRCLE: usize = 1;
const PAD_SQUARE: usize = 2;
const PAD_TRIANGLE: usize = 3;
const PAD_L1: usize = 4;
const PAD_R1: usize = 5;
const PAD_R2: usize = 7;
const PAD_L2: usize = 6;
const PAD_L3: usize = 8;
const PAD_R3: usize = 9;
const PAD_START: usize = 10;
const PAD_SELECT: usize = 11;
/// `Controls` action indices of Start and the other buttons the messages
/// name, and of the sticks' and d-pad's directions.
const START: usize = 19;
const SELECT: usize = 20;
const L1: usize = 13;
const R1: usize = 14;
const L2: usize = 15;
const L3: usize = 17;
const R3: usize = 18;
const MOVE_UP: usize = 0;
const MOVE_DOWN: usize = 1;
const MOVE_LEFT: usize = 2;
const MOVE_RIGHT: usize = 3;
const DPAD_UP: usize = 21;
const DPAD_DOWN: usize = 22;
pub const DPAD_LEFT: usize = 23;
pub const DPAD_RIGHT: usize = 24;

/// The prompts for the device in use. `in_menu`: a game menu is up, where
/// the modern layout (`circle_back`) turns Circle into back.
pub fn prompt_set(c: &Controls, device: Option<PadKind>, in_menu: bool) -> PromptSet {
    let modern = in_menu && c.circle_back;
    match device {
        None => {
            let key = |i: usize, n: usize| c.bindings(i).get(n).copied().map(input_prompt);
            let cross = key(CROSS, 0).unwrap_or_else(|| Prompt::Mouse(0));
            // In a menu with the modern layout Circle goes back, so the
            // "✕ / ○ next" pair shows the two ways to confirm: the second
            // Cross key (or a click, which confirms in menus).
            let circle = if modern {
                key(CROSS, 1).filter(|p| *p != cross).unwrap_or(Prompt::Mouse(0))
            } else {
                key(CIRCLE, 0).unwrap_or_else(|| Prompt::Key("?".into()))
            };
            PromptSet {
                cross,
                circle,
                square: key(SQUARE, 0).unwrap_or_else(|| Prompt::Key("?".into())),
                triangle: key(TRIANGLE, 0).unwrap_or_else(|| Prompt::Key("?".into())),
                // Esc is always Start.
                start: Prompt::Key("Esc".into()),
                r2: key(R2, 0).unwrap_or_else(|| Prompt::Key("?".into())),
                l1: key(L1, 0).unwrap_or_else(|| Prompt::Key("?".into())),
                r1: key(R1, 0).unwrap_or_else(|| Prompt::Key("?".into())),
                title: title_words(c.bindings(START).first().map(|&i| display_name(i)).unwrap_or_else(|| "Esc".into())),
            }
        }
        Some(kind) => {
            let m = &c.pad_map.0;
            let p = |i: usize| pad_prompt(m[i], kind);
            PromptSet {
                cross: p(PAD_CROSS),
                // Modern menus: only Cross confirms; Circle is back, so it
                // stands for back under the Triangle icon too.
                circle: if modern { p(PAD_CROSS) } else { p(PAD_CIRCLE) },
                square: p(PAD_SQUARE),
                triangle: if modern { p(PAD_CIRCLE) } else { p(PAD_TRIANGLE) },
                start: p(PAD_START),
                r2: p(PAD_R2),
                l1: p(PAD_L1),
                r1: p(PAD_R1),
                title: title_words(button_label(m[PAD_START], Some(kind))),
            }
        }
    }
}

/// What the game's messages should say for each controller part (see
/// `sor_machine::pcterms`), on the device in use.
pub fn message_terms(c: &Controls, device: Option<PadKind>) -> sor_machine::pcterms::Terms {
    match device {
        None => keyboard_terms(c),
        Some(kind) => pad_terms(c, kind),
    }
}

/// The controller's own names, through the player's button layout: "RB
/// button" for "R1 button", "D-pad" for the directional button. The sticks
/// keep the game's words.
fn pad_terms(c: &Controls, kind: PadKind) -> sor_machine::pcterms::Terms {
    let name = |i: usize| button_label(c.pad_map.0[i], Some(kind));
    let button = |i: usize| {
        let n = name(i);
        if n.starts_with("D-pad") || n.ends_with("Stick") { n } else { format!("{n} button") }
    };
    let mut t = sor_machine::pcterms::Terms::new();
    for (tok, i) in [
        ("L1", PAD_L1), ("R1", PAD_R1), ("L2", PAD_L2), ("R2", PAD_R2), ("L3", PAD_L3), ("R3", PAD_R3),
        ("SELECT", PAD_SELECT), ("START", PAD_START),
    ] {
        t.insert(tok.into(), button(i));
    }
    t.insert("L1R1".into(), format!("{} and {} buttons", name(PAD_L1), name(PAD_R1)));
    t.insert("DPAD".into(), "D-pad".into());
    t.insert("DPADS".into(), "D-pad".into());
    t
}

/// The keys and mouse buttons: "Left Shift key" for "R1 button", "W key"
/// for the left stick pushed forward, "mouse" for the right stick. Each
/// with shorter forms for messages with little room.
fn keyboard_terms(c: &Controls) -> sor_machine::pcterms::Terms {
    use crate::input::input_name;
    // Full ("Left Shift key"), short ("L Shift key"), without the side
    // ("Shift key") and bare ("L Shift").
    let forms = |i: usize| -> Option<String> {
        let b = *c.bindings(i).first()?;
        let short = match input_prompt(b) {
            Prompt::Key(k) | Prompt::Tab(k) => k,
            _ => input_name(b).unwrap_or_default(),
        };
        Some(match b {
            Input::Mouse(MouseButton::Left) => "left mouse button\tleft click".into(),
            Input::Mouse(MouseButton::Right) => "right mouse button\tright click".into(),
            Input::Mouse(MouseButton::Middle) => "middle mouse button\tmiddle click".into(),
            Input::Mouse(_) => format!("{} button\t{short}", display_name(b)),
            Input::WheelUp | Input::WheelDown => format!("{}\t{short}", display_name(b).to_lowercase()),
            Input::Key(_) => {
                let side = short.trim_start_matches("L ").trim_start_matches("R ");
                format!("{} key\t{short} key\t{side} key\t{short}", display_name(b))
            }
        })
    };
    let mut t = sor_machine::pcterms::Terms::new();
    for (tok, i) in [("R1", R1), ("L1", L1), ("R2", R2), ("L2", L2), ("R3", R3), ("L3", L3), ("SELECT", SELECT), ("START", START)] {
        if let Some(f) = forms(i) {
            t.insert(tok.into(), f);
        }
    }
    for (tok, i) in [
        ("FORWARD", MOVE_UP), ("BACKWARD", MOVE_DOWN), ("LEFT", MOVE_LEFT), ("RIGHT", MOVE_RIGHT),
        ("UP", DPAD_UP), ("DOWN", DPAD_DOWN), ("DLEFT", DPAD_LEFT), ("DRIGHT", DPAD_RIGHT),
    ] {
        if let Some(f) = forms(i) {
            t.insert(tok.into(), f);
        }
    }
    // Two at once: "Q and Left Shift keys", "Q key and right mouse button".
    let pair = |a: usize, b: usize, word: &str| -> Option<String> {
        let one = |i: usize| c.bindings(i).first().copied();
        Some(match (one(a)?, one(b)?) {
            (x @ Input::Key(_), y @ Input::Key(_)) if word == "or" => format!("{} or {} key", display_name(x), display_name(y)),
            (x @ Input::Key(_), y @ Input::Key(_)) => format!("{} {word} {} keys", display_name(x), display_name(y)),
            _ => {
                let full = |i: usize| forms(i).and_then(|f| f.split('\t').next().map(str::to_string));
                format!("{} {word} {}", full(a)?, full(b)?)
            }
        })
    };
    for (tok, p) in [("L1R1", pair(L1, R1, "and")), ("STEER", pair(MOVE_LEFT, MOVE_RIGHT, "or"))] {
        if let Some(p) = p {
            t.insert(tok.into(), p);
        }
    }
    // The left stick as a whole: "WASD keys" when each is one letter.
    let letters: Option<String> = [MOVE_UP, MOVE_LEFT, MOVE_DOWN, MOVE_RIGHT]
        .iter()
        .map(|&i| c.bindings(i).first().and_then(|&b| input_name(b)).filter(|n| n.chars().count() == 1))
        .collect();
    t.insert("MOVE".into(), match letters {
        Some(l) => format!("{l} keys\t{l}"),
        None => "movement keys".into(),
    });
    // "[icon] button": a key's icon reads "key". Icon values as
    // `classMESSAGE::disp` (0x215880) reads them: Triangle, Square, Cross,
    // Circle.
    for (v, i) in [TRIANGLE, SQUARE, CROSS, CIRCLE].into_iter().enumerate() {
        let noun = match c.bindings(i).first() {
            Some(Input::Key(_)) => "key",
            _ => "button",
        };
        t.insert(format!("ICON{v}"), noun.into());
    }
    // The right stick turns the camera; the mouse always does too.
    t.insert("CAMERA".into(), "mouse".into());
    let arrows = [DPAD_UP, DPAD_DOWN, DPAD_LEFT, DPAD_RIGHT]
        .iter()
        .all(|&i| c.bindings(i).iter().filter_map(|&b| input_name(b)).any(|n| ["Up", "Down", "Left", "Right"].contains(&n.as_str())));
    let (one, many) = if arrows { ("arrow key", "arrow keys") } else { ("direction key", "direction keys") };
    t.insert("DPAD".into(), one.into());
    t.insert("DPADS".into(), many.into());
    t
}

/// The title screen's line for the start key or button: "Press Enter",
/// "Press Options", "Press +" (a click is "Click").
fn title_words(name: String) -> String {
    match name.as_str() {
        "Left Click" | "Right Click" | "Middle Click" => "Click to Start".into(),
        _ => format!("Press {name}"),
    }
}

/// A key or mouse button as a picture, with a name short enough for the
/// game's small icon.
pub fn input_prompt(i: Input) -> Prompt {
    match i {
        Input::Mouse(MouseButton::Left) => return Prompt::Mouse(0),
        Input::Mouse(MouseButton::Right) => return Prompt::Mouse(1),
        Input::Mouse(MouseButton::Middle) => return Prompt::Mouse(2),
        Input::Mouse(MouseButton::Back) => return Prompt::Key("M4".into()),
        Input::Mouse(MouseButton::Forward) => return Prompt::Key("M5".into()),
        Input::WheelUp => return Prompt::Key("Wheel".into()),
        Input::WheelDown => return Prompt::Key("Wheel".into()),
        _ => {}
    }
    let n = display_name(i);
    let short = match n.as_str() {
        "Escape" => "Esc".to_string(),
        "Backspace" => "Bksp".into(),
        "Up Arrow" => "Up".into(),
        "Down Arrow" => "Down".into(),
        "Left Arrow" => "Left".into(),
        "Right Arrow" => "Right".into(),
        "Page Up" | "PageUp" => "PgUp".into(),
        "Page Down" | "PageDown" => "PgDn".into(),
        "Delete" => "Del".into(),
        "Insert" => "Ins".into(),
        "Caps Lock" | "CapsLock" => "Caps".into(),
        "Semicolon" => ";".into(),
        "Quote" => "'".into(),
        "Comma" => ",".into(),
        "Period" => ".".into(),
        "Slash" => "/".into(),
        "Backslash" => "\\".into(),
        "Minus" => "-".into(),
        "Equal" => "=".into(),
        "Backquote" => "`".into(),
        "Bracket Left" | "BracketLeft" => "[".into(),
        "Bracket Right" | "BracketRight" => "]".into(),
        _ => n
            .replace("Left ", "L ")
            .replace("Right ", "R ")
            .replace("Control", "Ctrl")
            .replace("Numpad ", "Num"),
    };
    Prompt::Key(short)
}

/// A controller button as a picture.
pub fn pad_prompt(b: Button, kind: PadKind) -> Prompt {
    use Button::*;
    match (kind, b) {
        (PadKind::PlayStation, South) => Prompt::PsCross,
        (PadKind::PlayStation, East) => Prompt::PsCircle,
        (PadKind::PlayStation, West) => Prompt::PsSquare,
        (PadKind::PlayStation, North) => Prompt::PsTriangle,
        (PadKind::Nintendo, South | East | West | North) => {
            Prompt::Face(button_label(b, Some(kind)), [236, 230, 218])
        }
        (_, South) => Prompt::Face("A".into(), [118, 196, 92]),
        (_, East) => Prompt::Face("B".into(), [232, 92, 82]),
        (_, West) => Prompt::Face("X".into(), [92, 152, 236]),
        (_, North) => Prompt::Face("Y".into(), [236, 196, 70]),
        (_, LeftThumb) => Prompt::Tab(if kind == PadKind::PlayStation { "L3" } else { "LS" }.into()),
        (_, RightThumb) => Prompt::Tab(if kind == PadKind::PlayStation { "R3" } else { "RS" }.into()),
        (_, DPadUp) => Prompt::Tab("Up".into()),
        (_, DPadDown) => Prompt::Tab("Down".into()),
        (_, DPadLeft) => Prompt::Tab("Left".into()),
        (_, DPadRight) => Prompt::Tab("Right".into()),
        _ => Prompt::Tab(button_label(b, Some(kind))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::keyboard::KeyCode;

    #[test]
    fn message_terms_name_the_default_keys() {
        let dir = std::env::temp_dir().join(format!("sor-terms-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let c = Controls::load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        let t = message_terms(&c, None);
        assert_eq!(t["MOVE"].split('\t').next(), Some("WASD keys"));
        assert_eq!(t["FORWARD"].split('\t').next(), Some("W key"));
        assert!(t["R1"].starts_with("Tab key"), "{}", t["R1"]);
        assert_eq!(t["L2"].split('\t').next(), Some("Left Ctrl key"));
        assert_eq!(t["SELECT"].split('\t').next(), Some("Backspace key"));
        assert_eq!(t["DPADS"], "arrow keys");
        assert_eq!(t["ICON0"], "key");
        // Square and Cross are mouse buttons, Circle is E.
        assert_eq!(t["ICON1"], "button");
        assert_eq!(t["ICON2"], "button");
        assert_eq!(t["ICON3"], "key");
        assert_eq!(t["STEER"], "A or D key");
        assert_eq!(t["L1R1"], "Q and Tab keys");
        assert_eq!(t["DRIGHT"].split('\t').next(), Some("G key"));
    }

    #[test]
    fn message_terms_name_the_controllers_buttons() {
        let c = Controls::load(std::path::Path::new("/nonexistent"));
        let t = message_terms(&c, Some(PadKind::Xbox));
        assert_eq!((t["R1"].as_str(), t["SELECT"].as_str(), t["L1R1"].as_str()), ("RB button", "View button", "LB and RB buttons"));
        assert_eq!(t["R3"], "Right Stick");
        let t = message_terms(&c, Some(PadKind::PlayStation));
        assert_eq!((t["R1"].as_str(), t["START"].as_str()), ("R1 button", "Options button"));
        assert!(!t.contains_key("MOVE") && !t.contains_key("ICON2"));
    }

    #[test]
    fn short_key_names() {
        assert_eq!(input_prompt(Input::Key(KeyCode::Space)), Prompt::Key("Space".into()));
        assert_eq!(input_prompt(Input::Key(KeyCode::ShiftLeft)), Prompt::Key("L Shift".into()));
        assert_eq!(input_prompt(Input::Key(KeyCode::KeyE)), Prompt::Key("E".into()));
        assert_eq!(input_prompt(Input::Mouse(MouseButton::Right)), Prompt::Mouse(1));
    }

    #[test]
    fn controller_faces() {
        assert_eq!(pad_prompt(Button::South, PadKind::PlayStation), Prompt::PsCross);
        assert!(matches!(pad_prompt(Button::East, PadKind::Xbox), Prompt::Face(ref l, _) if l == "B"));
        assert_eq!(pad_prompt(Button::RightTrigger, PadKind::Xbox), Prompt::Tab("RB".into()));
    }
}
