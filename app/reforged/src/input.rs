//! Keyboard and mouse to PS2 pad 1.
//!
//! Every pad button and both sticks can be driven from the keyboard and
//! mouse. Bindings live in `controls.ini` in the folder the game is started
//! from; it is written with the defaults on first run and can be edited
//! freely (one action per line, several inputs separated by commas).
//!
//! Mouse look: click inside the window to capture the mouse, and mouse
//! movement then drives the right stick. Menus and focus loss release it.
//! Esc always presses Start (pause, skip cutscenes); Alt+F4 quits.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use sor_platform::pad::PadInput;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

/// libpad button bits, active high: `(data[2] << 8) | data[3]`.
pub mod btn {
    pub const SELECT: u16 = 0x0100;
    pub const L3: u16 = 0x0200;
    pub const R3: u16 = 0x0400;
    pub const START: u16 = 0x0800;
    pub const UP: u16 = 0x1000;
    pub const RIGHT: u16 = 0x2000;
    pub const DOWN: u16 = 0x4000;
    pub const LEFT: u16 = 0x8000;
    pub const L2: u16 = 0x0001;
    pub const R2: u16 = 0x0002;
    pub const L1: u16 = 0x0004;
    pub const R1: u16 = 0x0008;
    pub const TRIANGLE: u16 = 0x0010;
    pub const CIRCLE: u16 = 0x0020;
    pub const CROSS: u16 = 0x0040;
    pub const SQUARE: u16 = 0x0080;
}

/// What a physical input does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Button(u16),
    /// Left stick: 0 up, 1 down, 2 left, 3 right.
    LStick(u8),
    /// Right stick: 0 up, 1 down, 2 left, 3 right.
    RStick(u8),
    /// Held: the left stick moves at half tilt.
    Walk,
    /// PC: while locked on, switch to the next target (a short right-stick
    /// flick, the game's own way of picking another target).
    LockSwitch,
    /// PC: the travel map, where the game allows it (outdoors in the hub,
    /// `sor_machine::travel::here`).
    TravelMap,
}

/// A physical input that can be bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Input {
    Key(KeyCode),
    Mouse(MouseButton),
    WheelUp,
    WheelDown,
}

/// Action names in `controls.ini`, in file order, with their defaults.
const ACTIONS: &[(&str, Action, &str)] = &[
    ("left_stick_up", Action::LStick(0), "W"),
    ("left_stick_down", Action::LStick(1), "S"),
    ("left_stick_left", Action::LStick(2), "A"),
    ("left_stick_right", Action::LStick(3), "D"),
    ("walk", Action::Walk, "LeftShift"),
    ("right_stick_up", Action::RStick(0), "I"),
    ("right_stick_down", Action::RStick(1), "K"),
    ("right_stick_left", Action::RStick(2), "J"),
    ("right_stick_right", Action::RStick(3), "L"),
    ("cross", Action::Button(btn::CROSS), "Mouse1, Z"),
    ("circle", Action::Button(btn::CIRCLE), "E, X"),
    ("square", Action::Button(btn::SQUARE), "Mouse2"),
    ("triangle", Action::Button(btn::TRIANGLE), "Space"),
    ("l1", Action::Button(btn::L1), "Q"),
    ("r1", Action::Button(btn::R1), "Tab, Mouse5"),
    ("l2", Action::Button(btn::L2), "LeftCtrl, Mouse4"),
    ("r2", Action::Button(btn::R2), "R"),
    ("l3", Action::Button(btn::L3), "C"),
    ("r3", Action::Button(btn::R3), "Mouse3, V"),
    ("start", Action::Button(btn::START), "Enter"),
    ("select", Action::Button(btn::SELECT), "Backspace"),
    ("dpad_up", Action::Button(btn::UP), "Up, WheelUp"),
    ("dpad_down", Action::Button(btn::DOWN), "Down, WheelDown"),
    ("dpad_left", Action::Button(btn::LEFT), "Left"),
    ("dpad_right", Action::Button(btn::RIGHT), "G, Right"),
    ("lock_switch", Action::LockSwitch, "F"),
    ("travel_map", Action::TravelMap, "M"),
];

/// The version of the default keys, as `keys_layout` in `controls.ini`.
/// 2: Ctrl crouches, Shift walks, Tab locks on and G drops what is in
/// hand. Files without the line are from before that (see [`new_keys`]).
const KEYS_LAYOUT: u32 = 2;

/// Moves a file from before `KEYS_LAYOUT` 2 to the new default keys, one
/// character's lists at a time: Shift goes from lock-on to walk, Ctrl from
/// walk to crouch, Tab from crouch to lock-on, and G drops as well as the
/// right arrow. Every other key stays where the player put it, and a set
/// that uses one of the three for something else is left alone. Returns
/// true when anything moved.
fn new_keys(lists: &mut [Vec<Input>]) -> bool {
    use KeyCode::{ArrowRight, ControlLeft, KeyG, ShiftLeft, Tab};
    let at = |a: Action| ACTIONS.iter().position(|x| x.1 == a).unwrap_or(0);
    let (walk, lock, crouch) = (at(Action::Walk), at(Action::Button(btn::R1)), at(Action::Button(btn::L2)));
    // (key, the action it had, the action it gets)
    let moves = [(ShiftLeft, lock, walk), (ControlLeft, walk, crouch), (Tab, crouch, lock)];
    let had = |lists: &[Vec<Input>], k: KeyCode, a: usize| lists[a].contains(&Input::Key(k));
    let elsewhere = moves.iter().any(|&(k, old, _)| (0..lists.len()).any(|a| a != old && had(lists, k, a)));
    if elsewhere || moves.iter().filter(|&&(k, old, _)| had(lists, k, old)).count() < 2 {
        return false;
    }
    // Each action's old key becomes its new one, in the same slot. An
    // action the player gave keys of its own keeps just those.
    for &(new, _, a) in &moves {
        let old = moves.iter().find(|m| m.1 == a).map(|m| Input::Key(m.0));
        for i in lists[a].iter_mut().filter(|i| Some(**i) == old) {
            *i = Input::Key(new);
        }
    }
    let drop = at(Action::Button(btn::RIGHT));
    if lists[drop] == [Input::Key(ArrowRight)] && !lists.iter().any(|l| l.contains(&Input::Key(KeyG))) {
        lists[drop].insert(0, Input::Key(KeyG));
    }
    true
}

/// Names for the PC settings menu, in `ACTIONS` order.
pub const ACTION_LABELS: &[&str] = &[
    "Move forward",
    "Move back",
    "Move left",
    "Move right",
    "Walk (hold)",
    "Camera up",
    "Camera down",
    "Camera left",
    "Camera right",
    "Main weapon attack",
    "Search / pick up",
    "Sub-weapon attack",
    "Throw weapon / back",
    "Guard",
    "Lock-on",
    "Crouch",
    "First-person view",
    "Unused",
    "Centre camera",
    "Pause",
    "Map",
    "Drop helmet",
    "Peek: look down",
    "Drop sub-weapon",
    "Drop main weapon",
    "Switch lock-on target",
    "Travel map (in the hub)",
];

/// Which character's controls are live (and shown in the menu): 0
/// Agrippa, 1 Octavianus, 2 the chariot (`crate::game_options::CHARACTERS`).
static LIVE_CHARACTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The character whose controls are live.
pub fn live_character() -> usize {
    LIVE_CHARACTER.load(std::sync::atomic::Ordering::Relaxed)
}

/// What action `a` does for character `ch` (from the game's own Control
/// Explanation screens).
pub fn action_label(ch: usize, a: usize) -> &'static str {
    match (ch, a) {
        // Octavianus: Triangle sneaks along walls, L1 walks.
        (1, 12) => "Sneak along walls",
        (1, 13) => "Walk",
        (1, 4) => "Walk (hold, stick)",
        // The jug, stone or other thing in Octavianus's hand.
        (1, 24) => "Drop what you hold",
        // The chariot.
        (2, 0) => "Unused",
        (2, 1) => "Unused",
        (2, 2) => "Steer left",
        (2, 3) => "Steer right",
        (2, 4) => "Unused",
        (2, 9) => "Accelerate",
        (2, 10) => "Attack with weapons",
        (2, 11) => "Slow down",
        (2, 12) => "Guard",
        (2, 13) => "Left slide attack",
        (2, 14) => "Right slide attack",
        (2, 19) => "Pause",
        (2, 5..=8) => ACTION_LABELS[a],
        (2, _) => "Unused",
        _ => ACTION_LABELS[a],
    }
}

/// Short name for action `a` on the keyboard picture, per character.
pub fn action_tag(ch: usize, a: usize) -> &'static str {
    match (ch, a) {
        (1, 12) => "Sneak",
        (1, 13) => "Walk",
        (1, 24) => "Drop",
        (2, 2) => "Steer L",
        (2, 3) => "Steer R",
        (2, 9) => "Accel",
        (2, 10) => "Attack",
        (2, 11) => "Slow",
        (2, 12) => "Guard",
        (2, 13) => "Slide L",
        (2, 14) => "Slide R",
        (2, 19) => "Pause",
        (2, 5..=8) => ACTION_TAGS[a],
        (2, _) => "Unused",
        _ => ACTION_TAGS[a],
    }
}

/// Button combinations the game reads for each character (shown with the
/// character row).
pub const COMBOS: [&str; 3] = [
    "Square + Cross: get attention.",
    "L1 + R1: hide item. Square + Cross: whistle.",
    "Left stick steers, right stick moves the camera.",
];

/// The PS2 button behind each action, `None` for sticks and walk.
pub const ACTION_PS2: &[Option<&str>] = &[
    None, None, None, None, None, None, None, None, None,
    Some("Cross"), Some("Circle"), Some("Square"), Some("Triangle"), Some("L1"), Some("R1"),
    Some("L2"), Some("R2"), Some("L3"), Some("R3"), Some("Start"), Some("Select"),
    Some("D-pad up"), Some("D-pad down"), Some("D-pad left"), Some("D-pad right"),
    None, None,
];

/// Short names printed on the keyboard picture.
pub const ACTION_TAGS: &[&str] = &[
    "Fwd", "Back", "Left", "Right", "Walk", "Cam U", "Cam D", "Cam L", "Cam R",
    "Attack", "Grab", "Sub", "Throw", "Guard", "Lock", "Crouch", "1st P", "Unused", "Centre", "Pause", "Map",
    "Helmet", "Look Dn", "Drop S", "Drop W", "Switch", "Travel",
];

pub struct Controls {
    binds: HashMap<Input, Vec<Action>>,
    /// Inputs bound to each action, in `ACTIONS` order (the file's lists).
    lists: Vec<Vec<Input>>,
    /// Mouse look speed (1.0 = full tilt at 40 mouse units a frame).
    sensitivity: f32,
    path: PathBuf,
    /// Controller button for each PS2 button.
    pub pad_map: crate::gamepad::PadMap,
    /// Mouse units for a full right-stick tilt within one tick.
    mouse_full: f32,
    pub invert_y: bool,
    /// Held inputs.
    held: HashMap<Input, ()>,
    /// Inputs pressed since the last tick ended: a key tapped and let go
    /// between two ticks still counts as held for one tick (a quick Enter
    /// or Space in a menu was lost when the press and release came in the
    /// same frame).
    taps: Vec<Input>,
    /// Wheel notches: ticks left to hold the bound action.
    wheel: [u8; 2],
    /// Mouse motion since the last tick.
    mouse_delta: (f64, f64),
    /// Smoothed right-stick value from the mouse, -1..1.
    mouse_stick: (f32, f32),
    /// Native mouse look: the mouse turns the camera by angle (not as a
    /// right stick). Motion since the last `take_look`, sensitivity and
    /// invert applied.
    pub native_camera: bool,
    /// PC camera: a free orbit around the player that only the mouse and
    /// right stick turn (no auto-recentring), held at a steady distance.
    /// `false` keeps the original follow camera.
    pub orbit_camera: bool,
    /// PC first-person view (with the orbit camera): the camera at the
    /// fighter's eyes, body, arms, weapon and shield still drawn.
    pub first_person: bool,
    look: (f32, f32),
    pub captured: bool,
    /// Controller dead zones and trigger threshold.
    pub pad_settings: crate::gamepad::PadSettings,
    /// In menus, Circle goes back (sent as the game's Triangle) and only
    /// Cross confirms, as in most modern games. `false` keeps the
    /// original PAL layout (Cross or Circle confirm, Triangle back).
    pub circle_back: bool,
    /// A controller button that toggles lock-on while the lock-on button
    /// itself is held as usual (`pad_lock_toggle`), or none.
    pub pad_lock_toggle: Option<gilrs::Button>,
    /// PC option: Start (Esc) skips any in-engine cutscene, not only the
    /// ones the game lets you skip.
    pub skip_cutscenes: bool,
    /// PC lock-on (R1): `true` = press once to lock on and again to let go;
    /// `false` = hold, as the original.
    pub lockon_toggle: bool,
    /// PC crouch (L2): `true` = press once to crouch and again to stand;
    /// `false` = hold, as the original.
    pub crouch_toggle: bool,
    /// PC: a marker over the locked-on target.
    pub lockon_marker: bool,
    /// Size of the PC lock-on marker: 0 small, 1 medium, 2 large (the
    /// first marker's size).
    pub lockon_size: u8,
    /// The target's life on the PC lock-on marker: 0 off, 1 a bar under
    /// the wreath, 2 a ring inside it.
    pub lockon_life: u8,
    /// Local co-op: Start on a second controller joins as player 2
    /// (`false` = the original single player; nothing changes).
    pub local_coop: bool,
    /// Co-op on the title: a "Co-op" line under the game's menu, opening
    /// the co-op modes (`false` = the original title).
    pub coop_title: bool,
    /// Co-op: each player's kills on a card after every level.
    pub coop_kills: bool,
    /// Co-op: each player's armour in the colour picked on the assign
    /// screen (`false` = everyone in the original colours).
    pub coop_colours: bool,
    /// Co-op: P1..P4 tags floating over the players.
    pub coop_tags: bool,
    /// Local co-op: a part of the screen per player (`false` = one shared
    /// camera, the original way).
    pub coop_split: bool,
    /// Online co-op: the host's address to join ("1.2.3.4" or with
    /// ":port"), this PC's port when hosting, and the name shown to the
    /// other player.
    pub online_address: String,
    pub online_port: u16,
    pub online_name: String,
    /// Online: ask the router to open the game port (UPnP) while in an
    /// online lobby or game.
    pub online_router: bool,
    /// The switch-target input: held last tick, and pressed this tick.
    switch_prev: bool,
    switch_edge: bool,
    travel_prev: bool,
    travel_edge: bool,
    /// Set when a key or mouse input arrived since `take_used`.
    used: bool,
    /// The character whose bindings are live (`lists`, `pad_map`).
    character: usize,
    /// Bindings of the characters that are not live: Agrippa's always,
    /// Octavianus's and the chariot's only when they differ from
    /// Agrippa's (otherwise they follow his).
    saved: [Option<(Vec<Vec<Input>>, crate::gamepad::PadMap)>; 3],
    /// The file was from before the current default keys and its keys
    /// were moved (see [`new_keys`]).
    moved_keys: bool,
    /// The game's Options screen (title and pause menus): `false` opens the
    /// PC settings in its place, `true` keeps the original screen.
    pub original_options: bool,
}

impl Controls {
    /// Loads `controls.ini` from `dir`, writing the defaults if it is missing.
    pub fn load(dir: &Path) -> Controls {
        let path = dir.join("controls.ini");
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(_) => {
                let t = default_file();
                if let Err(e) = std::fs::write(&path, &t) {
                    eprintln!("reforged: could not write {}: {e}", path.display());
                } else {
                    println!("reforged: wrote default controls to {}", path.display());
                }
                t
            }
        };
        let c = Controls::parse(&text, &path);
        println!("reforged: controls from {}", path.display());
        if c.moved_keys {
            println!("reforged: moved to the new default keys (Ctrl crouch, Shift walk, Tab lock-on, G drop)");
            c.save();
        }
        c
    }

    fn parse(text: &str, path: &PathBuf) -> Controls {
        let mut c = Controls {
            binds: HashMap::new(),
            lists: vec![Vec::new(); ACTIONS.len()],
            sensitivity: 1.0,
            path: path.clone(),
            pad_map: Default::default(),
            mouse_full: 40.0,
            taps: Vec::new(),
            pad_settings: Default::default(),
            circle_back: true,
            pad_lock_toggle: None,
            skip_cutscenes: true,
            lockon_toggle: false,
            crouch_toggle: false,
            lockon_marker: true,
            lockon_size: 0,
            lockon_life: 1,
            local_coop: false,
            coop_title: true,
            coop_kills: true,
            coop_colours: true,
            coop_tags: true,
            coop_split: false,
            online_address: String::new(),
            online_port: crate::online::DEFAULT_PORT,
            online_name: "Player".into(),
            online_router: true,
            switch_prev: false,
            switch_edge: false,
            travel_prev: false,
            travel_edge: false,
            used: false,
            character: 0,
            saved: [None, None, None],
            moved_keys: false,
            original_options: false,
            invert_y: false,
            held: HashMap::new(),
            wheel: [0; 2],
            mouse_delta: (0.0, 0.0),
            mouse_stick: (0.0, 0.0),
            native_camera: true,
            orbit_camera: true,
            first_person: false,
            look: (0.0, 0.0),
            captured: false,
        };
        let mut seen: Vec<&str> = Vec::new();
        let mut layout = 1u32;
        // [octavianus] and [chariot] sections hold those characters' own
        // bindings; they start from Agrippa's (the lines above them).
        let mut sec = 0usize;
        let mut store: [Option<(Vec<Vec<Input>>, crate::gamepad::PadMap)>; 3] = [None, None, None];
        for (n, line) in text.lines().enumerate() {
            let line = line.split(['#', ';']).next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('[') {
                let new = match line.trim_matches(['[', ']', ' ']).to_ascii_lowercase().as_str() {
                    "octavianus" => 1,
                    "chariot" => 2,
                    _ => 0,
                };
                if new != sec {
                    store[sec] = Some((std::mem::take(&mut c.lists), c.pad_map));
                    if sec == 0 {
                        // Agrippa's are complete now: fill what the file left out.
                        c.lists = store[0].take().map(|x| x.0).unwrap_or_default();
                        for (i, &(name, _, def)) in ACTIONS.iter().enumerate() {
                            if !seen.contains(&name) {
                                c.bind_list(i, def, "default");
                                seen.push(name);
                            }
                        }
                        store[0] = Some((std::mem::take(&mut c.lists), c.pad_map));
                    }
                    let base = store[0].clone().unwrap_or_else(|| (vec![Vec::new(); ACTIONS.len()], Default::default()));
                    (c.lists, c.pad_map) = store[new].take().unwrap_or(base);
                    sec = new;
                }
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                eprintln!(
                    "reforged: {}:{}: expected name = value",
                    path.display(),
                    n + 1
                );
                continue;
            };
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
            match k.as_str() {
                "keys_layout" => layout = v.parse().unwrap_or(1),
                "mouse_sensitivity" => match v.parse::<f32>() {
                    // 1.0 = full tilt at 40 mouse units per frame.
                    Ok(s) if s > 0.0 => c.set_sensitivity(s),
                    _ => eprintln!("reforged: {}:{}: bad sensitivity", path.display(), n + 1),
                },
                "invert_mouse_y" => c.invert_y = matches!(v, "1" | "true" | "yes" | "on"),
                "native_mouse_camera" => {
                    c.native_camera = !matches!(v, "0" | "false" | "no" | "off")
                }
                "orbit_camera" => c.orbit_camera = !matches!(v, "0" | "false" | "no" | "off"),
                "first_person" => c.first_person = matches!(v, "1" | "true" | "yes" | "on"),
                "lockon_mode" => c.lockon_toggle = v.eq_ignore_ascii_case("toggle"),
                "crouch_mode" => c.crouch_toggle = v.eq_ignore_ascii_case("toggle"),
                "pad_lock_toggle" => c.pad_lock_toggle = crate::gamepad::parse_button(v),
                "lockon_marker" => c.lockon_marker = !matches!(v, "0" | "false" | "no" | "off"),
                "lockon_size" => {
                    c.lockon_size = LOCK_SIZES.iter().position(|n| n.eq_ignore_ascii_case(v)).unwrap_or(0) as u8
                }
                "lockon_health" => {
                    c.lockon_life = LOCK_LIFE.iter().position(|n| n.eq_ignore_ascii_case(v)).unwrap_or(1) as u8
                }
                "local_coop" => c.local_coop = matches!(v, "1" | "true" | "yes" | "on"),
                "coop_title" => c.coop_title = matches!(v, "1" | "true" | "yes" | "on"),
                "coop_kills" => c.coop_kills = !matches!(v, "0" | "false" | "no" | "off"),
                "coop_colours" => c.coop_colours = !matches!(v, "0" | "false" | "no" | "off"),
                "coop_tags" => c.coop_tags = !matches!(v, "0" | "false" | "no" | "off"),
                "coop_camera" => c.coop_split = v == "split",
                "online_address" => c.online_address = v.chars().filter(|ch| !ch.is_whitespace()).take(64).collect(),
                "online_port" => c.online_port = v.parse().ok().filter(|&p: &u16| p >= 1024).unwrap_or(crate::online::DEFAULT_PORT),
                "online_router" => c.online_router = !matches!(v, "0" | "false" | "no" | "off"),
                "online_name" => {
                    let n: String = v.chars().filter(|ch| !ch.is_control()).take(16).collect();
                    if !n.trim().is_empty() {
                        c.online_name = n.trim().to_string();
                    }
                }
                "options_menu" => c.original_options = v.eq_ignore_ascii_case("original"),
                "skip_cutscenes" => c.skip_cutscenes = !matches!(v, "0" | "false" | "no" | "off"),
                "menu_circle_goes_back" => {
                    c.circle_back = !matches!(v, "0" | "false" | "no" | "off")
                }
                "stick_deadzone" | "stick_outer" | "trigger_threshold" => match v.parse::<f32>() {
                    Ok(x) if (0.0..=1.0).contains(&x) => match k.as_str() {
                        "stick_deadzone" => c.pad_settings.inner = x,
                        "stick_outer" => c.pad_settings.outer = x,
                        _ => c.pad_settings.trigger = x,
                    },
                    _ => eprintln!("reforged: {}:{}: expected 0..1", path.display(), n + 1),
                },
                _ if k.starts_with("pad_") => {
                    let i = crate::gamepad::PS2_BUTTONS.iter().position(|b| b.1 == k);
                    match (i, crate::gamepad::parse_button(v)) {
                        (Some(i), Some(b)) => c.pad_map.assign(i, b),
                        _ => eprintln!("reforged: {}:{}: bad controller binding", path.display(), n + 1),
                    }
                }
                _ => {
                    let Some(&(name, _, _)) = ACTIONS.iter().find(|a| a.0 == k) else {
                        eprintln!(
                            "reforged: {}:{}: unknown action `{k}`",
                            path.display(),
                            n + 1
                        );
                        continue;
                    };
                    let i = ACTIONS.iter().position(|a| a.0 == name).unwrap_or(0);
                    if sec > 0 {
                        // A section's line replaces the binding it started with.
                        c.lists[i].clear();
                    } else {
                        seen.push(name);
                    }
                    c.bind_list(i, v, &format!("{}:{}", path.display(), n + 1));
                }
            }
        }
        if sec != 0 {
            store[sec] = Some((std::mem::take(&mut c.lists), c.pad_map));
            (c.lists, c.pad_map) = store[0].take().unwrap_or_default();
        }
        // Actions missing from an older file keep their defaults.
        for (i, &(name, _, def)) in ACTIONS.iter().enumerate() {
            if !seen.contains(&name) {
                c.bind_list(i, def, "default");
            }
        }
        if layout < KEYS_LAYOUT {
            c.moved_keys = new_keys(&mut c.lists);
            for own in store[1..].iter_mut().flatten() {
                c.moved_keys |= new_keys(&mut own.0);
            }
        }
        // A section the same as Agrippa's just follows his.
        for k in 1..3 {
            c.saved[k] = store[k].take().filter(|x| x.0 != c.lists || x.1 != c.pad_map);
        }
        LIVE_CHARACTER.store(0, std::sync::atomic::Ordering::Relaxed);
        c.rebuild();
        c
    }

    /// The character whose bindings are live.
    pub fn character(&self) -> usize {
        self.character
    }

    /// Makes character `ch`'s bindings live (0 Agrippa, 1 Octavianus, 2
    /// the chariot). Returns true when they changed; then the controller
    /// map (`pad_map`) must be handed to the controller again.
    pub fn set_character(&mut self, ch: usize) -> bool {
        let ch = ch.min(2);
        if ch == self.character {
            return false;
        }
        let live = (std::mem::take(&mut self.lists), self.pad_map);
        let old = self.character;
        if old == 0 {
            self.saved[0] = Some(live);
        } else {
            // Kept only when it differs from Agrippa's.
            let same = self.saved[0].as_ref().is_some_and(|a| *a == live);
            self.saved[old] = (!same).then_some(live);
        }
        let set = if ch == 0 {
            self.saved[0].take()
        } else {
            self.saved[ch].take().or_else(|| self.saved[0].clone())
        };
        let (lists, map) = set.unwrap_or_else(|| (vec![Vec::new(); ACTIONS.len()], Default::default()));
        let before = self.pad_map;
        self.lists = lists;
        self.pad_map = map;
        self.character = ch;
        LIVE_CHARACTER.store(ch, std::sync::atomic::Ordering::Relaxed);
        self.rebuild();
        self.held.clear();
        self.taps.clear();
        let _ = before;
        true
    }

    /// True when character `ch` (1 or 2) has bindings of its own.
    pub fn has_own(&self, ch: usize) -> bool {
        match ch {
            0 => true,
            c if c == self.character => self.saved[0].as_ref().is_some_and(|a| a.0 != self.lists || a.1 != self.pad_map),
            c => self.saved.get(c).is_some_and(Option::is_some),
        }
    }

    /// Makes the live character follow Agrippa's bindings again.
    pub fn copy_agrippa(&mut self) {
        if self.character == 0 {
            return;
        }
        if let Some((l, p)) = self.saved[0].clone() {
            self.lists = l;
            self.pad_map = p;
            self.rebuild();
            self.held.clear();
            self.taps.clear();
        }
    }

    fn bind_list(&mut self, action: usize, list: &str, at: &str) {
        for name in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            match parse_input(name) {
                Some(i) => {
                    if !self.lists[action].contains(&i) {
                        self.lists[action].push(i)
                    }
                }
                None => eprintln!("reforged: {at}: unknown key or button `{name}`"),
            }
        }
    }

    /// Rebuilds the input-to-action table from the per-action lists.
    fn rebuild(&mut self) {
        self.binds.clear();
        for (i, list) in self.lists.iter().enumerate() {
            for &inp in list {
                self.binds.entry(inp).or_default().push(ACTIONS[i].1);
            }
        }
        // Esc is the PC pause / skip key, whatever the file says.
        self.binds
            .entry(Input::Key(KeyCode::Escape))
            .or_default()
            .push(Action::Button(btn::START));
    }

    pub fn sensitivity(&self) -> f32 {
        self.sensitivity
    }

    pub fn set_sensitivity(&mut self, s: f32) {
        self.sensitivity = s.clamp(0.05, 10.0);
        self.mouse_full = 40.0 / self.sensitivity;
    }

    /// The inputs bound to action `i`.
    pub fn bindings(&self, i: usize) -> &[Input] {
        &self.lists[i]
    }

    /// Binds `input` to action `i` in `slot` (0 first, 1 second), or
    /// clears the slot. An input bound elsewhere moves here. Returns a
    /// note for the player, or an error when the input cannot be bound.
    pub fn set_binding(&mut self, i: usize, slot: usize, input: Option<Input>) -> Result<Option<String>, String> {
        let mut note = None;
        if let Some(inp) = input {
            let name = input_name(inp).ok_or("That key can't be bound.")?;
            if matches!(inp, Input::Key(KeyCode::Escape)) {
                return Err("Esc is kept for pause and the menus.".into());
            }
            if let Input::Key(k) = inp {
                if crate::settings_menu::RESERVED_KEYS.contains(&k) {
                    return Err(format!("{} is kept for a PC function.", display_name(inp)));
                }
            }
            if self.lists[i].contains(&inp) {
                // Already here: just move it to this slot.
                self.lists[i].retain(|&x| x != inp);
            }
            for (j, list) in self.lists.iter_mut().enumerate() {
                if j != i && list.contains(&inp) {
                    list.retain(|&x| x != inp);
                    note = Some(format!("{} moved from {}.", display_name(inp), ACTION_LABELS[j]));
                }
            }
            let _ = name;
            let list = &mut self.lists[i];
            if slot < list.len() {
                list[slot] = inp;
            } else {
                list.push(inp);
            }
        } else if slot < self.lists[i].len() {
            self.lists[i].remove(slot);
        }
        self.rebuild();
        self.held.clear();
        self.taps.clear();
        Ok(note)
    }

    /// Puts every keyboard and mouse binding back to its default.
    pub fn reset_keys(&mut self) {
        self.lists = vec![Vec::new(); ACTIONS.len()];
        for (i, &(_, _, def)) in ACTIONS.iter().enumerate() {
            self.bind_list(i, def, "default");
        }
        self.set_sensitivity(1.0);
        self.invert_y = false;
        self.rebuild();
    }

    /// Writes the settings back to `controls.ini`, in the default file's
    /// layout.
    pub fn save(&self) {
        if let Err(e) = std::fs::write(&self.path, self.to_file()) {
            eprintln!("reforged: could not save {}: {e}", self.path.display());
        }
    }

    fn to_file(&self) -> String {
        let p = &self.pad_settings;
        let mut s = format!(
            "{HEADER}\
             # Which default keys this file started from. Leave it as it is.\n\
             keys_layout = {KEYS_LAYOUT}\n\
             mouse_sensitivity = {}\n\
             invert_mouse_y = {}\n\
             # The mouse turns the camera by angle, like a PC game (false = the\n\
             # mouse acts as the right stick).\n\
             native_mouse_camera = {}\n\
             # Free orbit camera around the player, turned only by the mouse and\n\
             # right stick (false = the original follow camera).\n\
             orbit_camera = {}\n\
             # First-person view at the fighter's eyes (body, arms, weapon and\n\
             # shield drawn); needs orbit_camera.\n\
             first_person = {}\n\n\
             # Controllers: Xbox, PlayStation and others, by button position.\n\
             # Dead zones are stick tilt from 0 to 1.\n\
             stick_deadzone = {}\n\
             stick_outer = {}\n\
             trigger_threshold = {}\n\
             # Menus: Cross / A confirms and Circle / B goes back (modern layout).\n\
             # false = the original PAL layout (Cross or Circle confirm, Triangle back).\n\
             menu_circle_goes_back = {}\n\
             # Start / Esc skips every in-engine cutscene (false = only the ones\n\
             # the original lets you skip).\n\
             skip_cutscenes = {}\n\
             # Lock-on (R1 on the PS2): hold (as the original) or toggle (press\n\
             # to lock on, again to let go). Switch target with lock_switch below,\n\
             # a flick of the mouse or the right stick.\n\
             lockon_mode = {}\n\
             # Crouch (L2 on the PS2): hold (as the original) or toggle (press\n\
             # to crouch, again to stand up).\n\
             crouch_mode = {}\n\
             # A controller button that toggles lock-on while the lock-on button\n\
             # still works held (none = no such button).\n\
             pad_lock_toggle = {}\n\
             # A marker over the target you are locked on to.\n\
             lockon_marker = {}\n\
             # Its size (small, medium or large) and the target's health on it\n\
             # (off, bar under the wreath, or ring inside it).\n\
             lockon_size = {}\n\
             lockon_health = {}\n\
             # Local co-op: Start on a second controller joins as player 2.\n\
             local_coop = {}\n\
             # Co-op modes from the title menu (a \"Co-op\" line under New Game...).\n\
             coop_title = {}\n\
             # Co-op: kills per player after every level, armour colours, P1..P4\n\
             # name tags over the players.\n\
             coop_kills = {}\n\
             coop_colours = {}\n\
             coop_tags = {}\n\
             # Local co-op camera: shared (one camera for all) or split (a part\n\
             # of the screen per player).\n\
             coop_camera = {}\n\
             # Online co-op: the host's address to join (an IP, or IP:port),\n\
             # the port to host on (open it on your router for friends on the\n\
             # internet: TCP and UDP) and the name the other player sees.\n\
             online_address = {}\n\
             online_port = {}\n\
             online_name = {}\n\
             # Online: ask the router to open the port by itself (UPnP) while in\n\
             # an online lobby or game (closed again on leaving): true or false.\n\
             online_router = {}\n\
             # The game's Options screen: pc (opens these settings in its place)\n\
             # or original (the original screen).\n\
             options_menu = {}\n\n",
            round2(self.sensitivity),
            self.invert_y,
            self.native_camera,
            self.orbit_camera,
            self.first_person,
            round2(p.inner),
            round2(p.outer),
            round2(p.trigger),
            self.circle_back,
            self.skip_cutscenes,
            if self.lockon_toggle { "toggle" } else { "hold" },
            if self.crouch_toggle { "toggle" } else { "hold" },
            self.pad_lock_toggle.and_then(crate::gamepad::button_name).unwrap_or("none"),
            self.lockon_marker,
            LOCK_SIZES[(self.lockon_size as usize).min(2)],
            LOCK_LIFE[(self.lockon_life as usize).min(2)],
            self.local_coop,
            self.coop_title,
            self.coop_kills,
            self.coop_colours,
            self.coop_tags,
            if self.coop_split { "split" } else { "shared" },
            self.online_address,
            self.online_port,
            self.online_name,
            self.online_router,
            if self.original_options { "original" } else { "pc" },
        );
        // Agrippa's bindings first, then the other characters' own ones.
        let live = (self.lists.clone(), self.pad_map);
        let agrippa = if self.character == 0 { live.clone() } else { self.saved[0].clone().unwrap_or_else(|| live.clone()) };
        write_set(&mut s, &agrippa.0, &agrippa.1);
        for (k, sec) in [(1, "octavianus"), (2, "chariot")] {
            let own = if k == self.character { (live != agrippa).then(|| live.clone()) } else { self.saved[k].clone() };
            if let Some((l, p)) = own {
                s.push_str(&format!(
                    "\n# {} has bindings of its own (the same names as above).\n[{sec}]\n",
                    crate::game_options::CHARACTERS[k]
                ));
                write_set(&mut s, &l, &p);
            }
        }
        s
    }

    /// Esc is held and nothing else held gives Start: the Start this
    /// tick (if any) is Esc's alone, so the caller may turn it into Back
    /// in a menu (Esc means Back in menus, Pause / Resume in play).
    pub fn esc_only_start(&self) -> bool {
        let esc = Input::Key(KeyCode::Escape);
        self.down(esc)
            && !self.held.keys().chain(self.taps.iter()).any(|i| {
                *i != esc && self.binds.get(i).is_some_and(|a| a.contains(&Action::Button(btn::START)))
            })
    }

    pub fn is_bound(&self, i: Input) -> bool {
        self.binds.contains_key(&i)
    }

    pub fn press(&mut self, i: Input) {
        self.used = true;
        if self.held.insert(i, ()).is_none() && !self.taps.contains(&i) {
            self.taps.push(i);
        }
    }

    /// Held now, or pressed since the last tick ended.
    fn down(&self, i: Input) -> bool {
        self.held.contains_key(&i) || self.taps.contains(&i)
    }

    /// The tick is over: taps seen by it no longer count.
    pub fn end_tick(&mut self) {
        self.taps.clear();
    }

    pub fn release(&mut self, i: Input) {
        self.held.remove(&i);
    }

    /// One wheel notch (positive = up).
    pub fn wheel(&mut self, notches: f32) {
        self.used = true;
        if notches > 0.0 {
            self.wheel[0] = 3;
        } else if notches < 0.0 {
            self.wheel[1] = 3;
        }
    }

    pub fn mouse_motion(&mut self, dx: f64, dy: f64) {
        if self.captured {
            self.used = true;
            self.mouse_delta.0 += dx;
            self.mouse_delta.1 += dy;
        }
    }

    /// Lets go of everything (focus lost, mouse released).
    pub fn clear(&mut self) {
        self.held.clear();
        self.taps.clear();
        self.wheel = [0; 2];
        self.mouse_delta = (0.0, 0.0);
        self.mouse_stick = (0.0, 0.0);
    }

    /// The pad state for the coming tick.
    /// Mouse motion for native look since the last call (counts, with
    /// sensitivity and invert applied).
    pub fn take_look(&mut self) -> (f32, f32) {
        std::mem::take(&mut self.look)
    }

    /// Mouse motion that has arrived since the last tick and not reached
    /// the game yet (counts, sensitivity and invert applied), for turning
    /// the view at display rate between game frames.
    pub fn pending_look(&self) -> (f32, f32) {
        let dy = if self.invert_y { -self.mouse_delta.1 } else { self.mouse_delta.1 };
        (
            self.mouse_delta.0 as f32 * self.sensitivity,
            dy as f32 * self.sensitivity,
        )
    }

    /// True on the tick the switch-target input went down.
    pub fn take_switch(&mut self) -> bool {
        std::mem::take(&mut self.switch_edge)
    }

    /// True on the tick the travel map key went down.
    pub fn take_travel_key(&mut self) -> bool {
        std::mem::take(&mut self.travel_edge)
    }

    /// True once after keyboard or mouse input.
    pub fn take_used(&mut self) -> bool {
        std::mem::take(&mut self.used)
    }

    /// The pad state for the coming tick, from keyboard and mouse alone.
    #[cfg(test)]
    pub fn pad(&mut self) -> PadInput {
        self.pad_with(None)
    }

    /// The pad state for the coming tick: keyboard and mouse merged with a
    /// controller (buttons combined, the larger tilt wins on each stick).
    /// The keyboard as a menu pad, for the co-op assign screen: Space or
    /// Enter = Cross, Enter also = Start, Escape or Backspace = Circle,
    /// arrows / A D W S = the d-pad, C = Square. Fixed keys (not the bindings).
    pub fn keyboard_menu_bits(&self) -> u16 {
        let k = |c: KeyCode| self.down(Input::Key(c));
        let mut b = 0;
        if k(KeyCode::Space) || k(KeyCode::Enter) || k(KeyCode::NumpadEnter) {
            b |= btn::CROSS;
        }
        if k(KeyCode::Enter) || k(KeyCode::NumpadEnter) {
            b |= btn::START;
        }
        if k(KeyCode::Escape) || k(KeyCode::Backspace) {
            b |= btn::CIRCLE;
        }
        if k(KeyCode::ArrowLeft) || k(KeyCode::KeyA) {
            b |= btn::LEFT;
        }
        if k(KeyCode::ArrowRight) || k(KeyCode::KeyD) {
            b |= btn::RIGHT;
        }
        if k(KeyCode::ArrowUp) || k(KeyCode::KeyW) {
            b |= btn::UP;
        }
        if k(KeyCode::ArrowDown) || k(KeyCode::KeyS) {
            b |= btn::DOWN;
        }
        // C = Square (the co-op screen's character pick).
        if k(KeyCode::KeyC) {
            b |= btn::SQUARE;
        }
        // Q / E = L1 / R1 (move a seat on the co-op screen).
        if k(KeyCode::KeyQ) {
            b |= btn::L1;
        }
        if k(KeyCode::KeyE) {
            b |= btn::R1;
        }
        b
    }

    /// What [`Controls::pad_with`] would give the game now, with the mouse
    /// motion since the last tick and whether switch-target went down, for
    /// a picture between two ticks: nothing is used up, so the next tick
    /// still gets all of it, once.
    pub fn peek(&mut self, gp: Option<crate::gamepad::PadState>) -> (PadInput, (f32, f32), bool) {
        let keep = (self.wheel, self.switch_edge, self.switch_prev, self.travel_edge, self.travel_prev, self.look, self.mouse_delta, self.mouse_stick);
        let pad = self.pad_with(gp);
        let out = (pad, self.look, self.switch_edge);
        (self.wheel, self.switch_edge, self.switch_prev, self.travel_edge, self.travel_prev, self.look, self.mouse_delta, self.mouse_stick) = keep;
        out
    }

    pub fn pad_with(&mut self, gp: Option<crate::gamepad::PadState>) -> PadInput {
        let mut buttons = 0u16;
        let mut l = [false; 4];
        let mut r = [false; 4];
        let mut walk = false;
        let mut sw = false;
        let mut tm = false;
        let mut apply = |a: Action| match a {
            Action::Button(b) => buttons |= b,
            Action::LStick(d) => l[d as usize] = true,
            Action::RStick(d) => r[d as usize] = true,
            Action::Walk => walk = true,
            Action::LockSwitch => sw = true,
            Action::TravelMap => tm = true,
        };
        let mut active: Vec<Input> = self.held.keys().copied().collect();
        active.extend(self.taps.iter().copied().filter(|i| !self.held.contains_key(i)));
        if self.wheel[0] > 0 {
            active.push(Input::WheelUp);
            self.wheel[0] -= 1;
        }
        if self.wheel[1] > 0 {
            active.push(Input::WheelDown);
            self.wheel[1] -= 1;
        }
        for i in active {
            if let Some(acts) = self.binds.get(&i) {
                for &a in acts {
                    apply(a);
                }
            }
        }

        self.switch_edge = sw && !self.switch_prev;
        self.switch_prev = sw;
        self.travel_edge |= tm && !self.travel_prev;
        self.travel_prev = tm;
        let dir = |d: &[bool; 4]| {
            let x = d[3] as i32 as f32 - d[2] as i32 as f32;
            let y = d[1] as i32 as f32 - d[0] as i32 as f32;
            // Diagonals go to the corner, as a DualShock 2 reports a stick
            // pushed fully into its gate: the game reads each axis for the
            // run speed, so a scaled-down diagonal would only walk.
            (x, y)
        };
        let (mut lx, mut ly) = dir(&l);
        if walk {
            lx *= 0.5;
            ly *= 0.5;
        }

        // Mouse: this tick's motion, blended with the last value so slow
        // movement does not flicker between centre and tilt.
        let mut dy = self.mouse_delta.1 as f32;
        if self.invert_y {
            dy = -dy;
        }
        let (mut mx, mut my) = (
            (self.mouse_delta.0 as f32 / self.mouse_full).clamp(-1.0, 1.0),
            (dy / self.mouse_full).clamp(-1.0, 1.0),
        );
        if self.native_camera || self.orbit_camera {
            // The camera takes the motion itself (see `take_look`).
            self.look.0 += self.mouse_delta.0 as f32 * self.sensitivity;
            self.look.1 += dy * self.sensitivity;
            (mx, my) = (0.0, 0.0);
        }
        self.mouse_delta = (0.0, 0.0);
        self.mouse_stick.0 = self.mouse_stick.0 * 0.4 + mx * 0.6;
        self.mouse_stick.1 = self.mouse_stick.1 * 0.4 + my * 0.6;
        if self.mouse_stick.0.abs() < 0.01 {
            self.mouse_stick.0 = 0.0;
        }
        if self.mouse_stick.1.abs() < 0.01 {
            self.mouse_stick.1 = 0.0;
        }
        let (kx, ky) = dir(&r);
        let rx = (kx + self.mouse_stick.0).clamp(-1.0, 1.0);
        let ry = (ky + self.mouse_stick.1).clamp(-1.0, 1.0);
        let (mut rx, mut ry, mut lx, mut ly) = (rx, ry, lx, ly);
        if let Some(g) = gp {
            buttons |= g.buttons;
            let bigger = |a: (f32, f32), b: (f32, f32)| {
                if b.0.hypot(b.1) > a.0.hypot(a.1) {
                    b
                } else {
                    a
                }
            };
            (lx, ly) = bigger((lx, ly), g.left);
            (rx, ry) = bigger((rx, ry), g.right);
        }

        PadInput {
            buttons,
            sticks: [axis(rx), axis(ry), axis(lx), axis(ly)],
            ..Default::default()
        }
    }
}

/// -1..1 to the pad's 0..255 with 0x80 centred (down / right positive).
fn axis(v: f32) -> u8 {
    let v = v.clamp(-1.0, 1.0);
    let s = if v < 0.0 { 128.0 } else { 127.0 };
    (128.0 + v * s).round().clamp(0.0, 255.0) as u8
}

/// Writes one set of key and controller bindings.
fn write_set(s: &mut String, lists: &[Vec<Input>], pad: &crate::gamepad::PadMap) {
    for (i, &(name, _, _)) in ACTIONS.iter().enumerate() {
        let list: Vec<String> = lists[i].iter().filter_map(|&x| input_name(x)).collect();
        s.push_str(&format!("{name} = {}\n", list.join(", ")));
    }
    s.push_str(PAD_HEADER);
    for (i, &(_, name, _)) in crate::gamepad::PS2_BUTTONS.iter().enumerate() {
        let b = crate::gamepad::button_name(pad.0[i]).unwrap_or("South");
        s.push_str(&format!("{name} = {b}\n"));
    }
}

const HEADER: &str = "# Shadow of Rome: Reforged keyboard and mouse controls (pad 1).\n\
# The in-game PC Settings menu (F1) changes everything here; you can also\n\
# edit this file by hand while the game is closed.\n\
# One action per line; several inputs separated by commas.\n\
# Keys: A-Z, 0-9, F1-F12, Space, Enter, Tab, Backspace, Up, Down, Left, Right,\n\
#   LeftShift, RightShift, LeftCtrl, RightCtrl, LeftAlt, RightAlt, CapsLock,\n\
#   Insert, Delete, Home, End, PageUp, PageDown, Numpad0-Numpad9, or any winit\n\
#   KeyCode name such as Semicolon or Backquote.\n\
# Mouse: Mouse1 (left), Mouse2 (right), Mouse3 (middle), Mouse4 (back),\n\
#   Mouse5 (forward), Mouse6 and up for extra buttons, WheelUp, WheelDown.\n\
# Click in the game window to capture the mouse for the right stick;\n\
# menus give the pointer back. Esc is always Start (pause, skip\n\
# cutscenes). Alt+F4 quits. F11 toggles fullscreen.\n\
# Delete this file to get the defaults back.\n\n";

const PAD_HEADER: &str = "\n# Controller buttons for each PS2 button, by position:\n\
# South East West North (face buttons), L1 R1 (bumpers), L2 R2 (triggers),\n\
# L3 R3 (stick clicks), Start, Select, Home, Up Down Left Right (d-pad).\n";

fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

/// The `controls.ini` name of an input, if it has one that reads back.
pub fn input_name(i: Input) -> Option<String> {
    let n = match i {
        Input::WheelUp => "WheelUp".to_string(),
        Input::WheelDown => "WheelDown".to_string(),
        Input::Mouse(MouseButton::Left) => "Mouse1".into(),
        Input::Mouse(MouseButton::Right) => "Mouse2".into(),
        Input::Mouse(MouseButton::Middle) => "Mouse3".into(),
        Input::Mouse(MouseButton::Back) => "Mouse4".into(),
        Input::Mouse(MouseButton::Forward) => "Mouse5".into(),
        Input::Mouse(MouseButton::Other(n)) if n >= 5 => format!("Mouse{}", n + 1),
        Input::Mouse(_) => return None,
        Input::Key(k) => {
            use KeyCode::*;
            let d = format!("{k:?}");
            match k {
                ArrowUp => "Up".into(),
                ArrowDown => "Down".into(),
                ArrowLeft => "Left".into(),
                ArrowRight => "Right".into(),
                ShiftLeft => "LeftShift".into(),
                ShiftRight => "RightShift".into(),
                ControlLeft => "LeftCtrl".into(),
                ControlRight => "RightCtrl".into(),
                AltLeft => "LeftAlt".into(),
                AltRight => "RightAlt".into(),
                _ => {
                    if let Some(l) = d.strip_prefix("Key") {
                        l.to_string()
                    } else if let Some(l) = d.strip_prefix("Digit") {
                        l.to_string()
                    } else {
                        d
                    }
                }
            }
        }
    };
    (parse_input(&n) == Some(i)).then_some(n)
}

/// A friendlier name for the settings menu: "Left Shift", "Mouse 4".
pub fn display_name(i: Input) -> String {
    let Some(n) = input_name(i) else { return "?".into() };
    match i {
        Input::Mouse(MouseButton::Left) => return "Left Click".into(),
        Input::Mouse(MouseButton::Right) => return "Right Click".into(),
        Input::Mouse(MouseButton::Middle) => return "Middle Click".into(),
        Input::Mouse(MouseButton::Back) => return "Mouse Back".into(),
        Input::Mouse(MouseButton::Forward) => return "Mouse Forward".into(),
        Input::WheelUp => return "Wheel Up".into(),
        Input::WheelDown => return "Wheel Down".into(),
        _ => {}
    }
    let mut out = String::new();
    let b: Vec<char> = n.chars().collect();
    for (k, &c) in b.iter().enumerate() {
        // Space between words and before trailing digits: "Left Shift",
        // "Mouse 6", "Numpad 4".
        if k > 0 && ((c.is_ascii_uppercase() && b[k - 1].is_ascii_lowercase())
            || (c.is_ascii_digit() && b[k - 1].is_ascii_alphabetic() && n.len() > 3 && !n.starts_with('F')))
        {
            out.push(' ');
        }
        out.push(c);
    }
    match out.as_str() {
        "Up" => "Up Arrow".into(),
        "Down" => "Down Arrow".into(),
        "Left" => "Left Arrow".into(),
        "Right" => "Right Arrow".into(),
        _ => out,
    }
}

fn default_file() -> String {
    Controls::parse("", &PathBuf::from("controls.ini")).to_file()
}

fn parse_input(name: &str) -> Option<Input> {
    let n = name.to_ascii_lowercase().replace(['_', ' ', '-'], "");
    let mouse = |b| Some(Input::Mouse(b));
    match n.as_str() {
        "mouse1" | "mouseleft" | "lmb" => return mouse(MouseButton::Left),
        "mouse2" | "mouseright" | "rmb" => return mouse(MouseButton::Right),
        "mouse3" | "mousemiddle" | "mmb" => return mouse(MouseButton::Middle),
        "mouse4" | "mouseback" => return mouse(MouseButton::Back),
        "mouse5" | "mouseforward" => return mouse(MouseButton::Forward),
        "wheelup" | "mousewheelup" => return Some(Input::WheelUp),
        "wheeldown" | "mousewheeldown" => return Some(Input::WheelDown),
        _ => {}
    }
    if let Some(num) = n.strip_prefix("mouse").and_then(|r| r.parse::<u16>().ok()) {
        // winit numbers extra buttons from 0 in `Other`; Mouse6 is the first.
        return (num >= 6).then_some(Input::Mouse(MouseButton::Other(num - 6 + 5)));
    }
    key_code(&n).map(Input::Key)
}

fn key_code(n: &str) -> Option<KeyCode> {
    use KeyCode::*;
    let b = n.as_bytes();
    if b.len() == 1 {
        let c = b[0];
        const LETTERS: [KeyCode; 26] = [
            KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN,
            KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
        ];
        const DIGITS: [KeyCode; 10] = [
            Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
        ];
        if c.is_ascii_lowercase() {
            return Some(LETTERS[(c - b'a') as usize]);
        }
        if c.is_ascii_digit() {
            return Some(DIGITS[(c - b'0') as usize]);
        }
    }
    let k = match n {
        "space" => Space,
        "enter" | "return" => Enter,
        "tab" => Tab,
        "backspace" => Backspace,
        "escape" | "esc" => Escape,
        "up" | "arrowup" => ArrowUp,
        "down" | "arrowdown" => ArrowDown,
        "left" | "arrowleft" => ArrowLeft,
        "right" | "arrowright" => ArrowRight,
        "leftshift" | "lshift" | "shift" | "shiftleft" => ShiftLeft,
        "rightshift" | "rshift" | "shiftright" => ShiftRight,
        "leftctrl" | "lctrl" | "ctrl" | "control" | "controlleft" => ControlLeft,
        "rightctrl" | "rctrl" | "controlright" => ControlRight,
        "leftalt" | "lalt" | "alt" | "altleft" => AltLeft,
        "rightalt" | "ralt" | "altright" => AltRight,
        "capslock" => CapsLock,
        "insert" => Insert,
        "delete" => Delete,
        "home" => Home,
        "end" => End,
        "pageup" => PageUp,
        "pagedown" => PageDown,
        "semicolon" => Semicolon,
        "quote" => Quote,
        "comma" => Comma,
        "period" => Period,
        "slash" => Slash,
        "backslash" => Backslash,
        "backquote" | "grave" | "tilde" => Backquote,
        "minus" => Minus,
        "equal" | "equals" => Equal,
        "bracketleft" | "leftbracket" => BracketLeft,
        "bracketright" | "rightbracket" => BracketRight,
        _ => {
            if let Some(f) = n.strip_prefix('f').and_then(|r| r.parse::<u8>().ok()) {
                const FS: [KeyCode; 12] = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
                return FS.get((f as usize).wrapping_sub(1)).copied();
            }
            if let Some(d) = n.strip_prefix("numpad").and_then(|r| r.parse::<u8>().ok()) {
                const NP: [KeyCode; 10] = [
                    Numpad0, Numpad1, Numpad2, Numpad3, Numpad4, Numpad5, Numpad6, Numpad7,
                    Numpad8, Numpad9,
                ];
                return NP.get(d as usize).copied();
            }
            if let Some(l) = n.strip_prefix("key").filter(|l| l.len() == 1) {
                return key_code(l);
            }
            if let Some(d) = n.strip_prefix("digit").filter(|l| l.len() == 1) {
                return key_code(d);
            }
            return None;
        }
    };
    Some(k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_peek_uses_nothing_up() {
        let mut c = Controls::parse(&default_file(), &PathBuf::from("controls.ini"));
        (c.orbit_camera, c.captured) = (true, true);
        c.press(Input::Key(KeyCode::KeyW));
        c.release(Input::Key(KeyCode::KeyW));
        c.wheel(1.0);
        c.mouse_motion(40.0, 0.0);
        let a = c.peek(None);
        assert_eq!(a, c.peek(None));
        // The tick then gets exactly what the pictures saw, once.
        let pad = c.pad_with(None);
        assert_eq!((pad, c.take_look()), (a.0, a.1));
        c.end_tick();
        assert_eq!(c.peek(None).1, (0.0, 0.0));
    }

    #[test]
    fn characters_have_their_own_bindings() {
        let mut c = Controls::parse(&default_file(), &PathBuf::from("controls.ini"));
        let agrippa = c.bindings(9).to_vec();
        // Octavianus follows Agrippa until changed.
        assert!(c.set_character(1));
        assert_eq!(c.bindings(9), &agrippa[..]);
        assert!(!c.has_own(1));
        c.set_binding(9, 0, Some(Input::Key(KeyCode::KeyJ))).unwrap();
        c.pad_map.assign(0, gilrs::Button::North);
        assert!(c.has_own(1));
        // Back to Agrippa: his are untouched.
        c.set_character(0);
        assert_eq!(c.bindings(9), &agrippa[..]);
        assert_eq!(c.pad_map, crate::gamepad::PadMap::default());
        // The chariot still follows Agrippa.
        c.set_character(2);
        assert_eq!(c.bindings(9), &agrippa[..]);
        assert!(!c.has_own(2));
        // The file keeps Octavianus's section and reads back the same.
        let text = c.to_file();
        assert!(text.contains("[octavianus]") && !text.contains("[chariot]"), "{text}");
        let mut d = Controls::parse(&text, &PathBuf::from("controls.ini"));
        assert_eq!(d.bindings(9), &agrippa[..]);
        d.set_character(1);
        assert_eq!(d.bindings(9)[0], Input::Key(KeyCode::KeyJ));
        assert_eq!(d.pad_map.0[0], gilrs::Button::North);
        d.copy_agrippa();
        assert!(!d.has_own(1));
        assert_eq!(action_label(2, 9), "Accelerate");
        assert_eq!(action_label(1, 12), "Sneak along walls");
    }

    #[test]
    fn defaults_parse_and_drive_the_pad() {
        let mut c = Controls::parse(&default_file(), &PathBuf::from("controls.ini"));
        for &(_, _, def) in ACTIONS {
            for n in def.split(',') {
                assert!(parse_input(n.trim()).is_some(), "{n}");
            }
        }
        assert_eq!(c.pad().sticks, [0x80; 4]);
        c.press(Input::Key(KeyCode::KeyW));
        c.press(Input::Mouse(MouseButton::Left));
        c.press(Input::Key(KeyCode::Space));
        let p = c.pad();
        assert_eq!(p.buttons, btn::CROSS | btn::TRIANGLE);
        assert_eq!(p.sticks[3], 0);
        assert_eq!(p.sticks[2], 0x80);
        c.press(Input::Key(KeyCode::ShiftLeft));
        assert_eq!(c.pad().sticks[3], 0x40);
        c.clear();
        for (k, b) in [(KeyCode::ControlLeft, btn::L2), (KeyCode::Tab, btn::R1), (KeyCode::KeyG, btn::RIGHT), (KeyCode::KeyE, btn::CIRCLE)] {
            c.press(Input::Key(k));
            assert_eq!(c.pad().buttons, b, "{k:?}");
            c.clear();
        }
        c.captured = true;
        // Native look: the mouse leaves the stick alone and turns the
        // camera through `take_look`.
        c.mouse_motion(400.0, 0.0);
        assert_eq!(c.pad().sticks[0], 0x80);
        assert_eq!(c.take_look(), (400.0, 0.0));
        // Stick mode: the mouse tilts the right stick.
        c.native_camera = false;
        c.orbit_camera = false;
        c.mouse_motion(400.0, 0.0);
        assert!(c.pad().sticks[0] > 0xc0);
        c.wheel(1.0);
        assert_eq!(c.pad().buttons, btn::UP);
    }

    /// A `controls.ini` from before the keys moved, with `edits` made to it.
    fn old_file(edits: &[(&str, &str)]) -> String {
        let mut keys: Vec<(String, String)> = ACTIONS.iter().map(|a| (a.0.to_string(), a.2.to_string())).collect();
        let old = [("walk", "LeftCtrl"), ("r1", "LeftShift, Mouse5"), ("l2", "Tab, Mouse4"), ("dpad_right", "Right")];
        for (k, v) in old.iter().chain(edits) {
            keys.iter_mut().find(|x| x.0 == *k).unwrap().1 = v.to_string();
        }
        keys.iter().map(|(k, v)| format!("{k} = {v}\n")).collect()
    }

    #[test]
    fn an_old_file_gets_the_new_keys_once() {
        let at = PathBuf::from("x");
        let new = Controls::parse("", &at);
        let c = Controls::parse(&old_file(&[]), &at);
        assert!(c.moved_keys);
        assert_eq!(c.lists, new.lists);
        // Saved and read again: nothing moves a second time, even when the
        // player then puts the old keys back.
        assert!(!Controls::parse(&c.to_file(), &at).moved_keys);
        let back = format!("keys_layout = 2\n{}", old_file(&[]));
        assert_eq!(input_name(Controls::parse(&back, &at).bindings(4)[0]).as_deref(), Some("LeftCtrl"));
        // The player's own crouch and drop keys stay; the rest moves.
        let c = Controls::parse(&old_file(&[("l2", "C"), ("l3", ""), ("dpad_right", "P")]), &at);
        let names = |i: usize| c.bindings(i).iter().filter_map(|&x| input_name(x)).collect::<Vec<_>>().join(", ");
        assert_eq!((names(4), names(14), names(15), names(24)), ("LeftShift".into(), "Tab, Mouse5".into(), "C".into(), "P".into()));
        // Shift used for something else: left alone.
        let own = old_file(&[("r1", "Mouse5"), ("l1", "LeftShift")]);
        let c = Controls::parse(&own, &at);
        assert!(!c.moved_keys);
        assert_eq!(c.bindings(4), &[Input::Key(KeyCode::ControlLeft)]);
        // Octavianus's own section moves too.
        let mut c = Controls::parse(&format!("{}[octavianus]\nl3 = P\n", old_file(&[])), &at);
        assert!(c.set_character(1) && c.has_own(1));
        assert_eq!(c.bindings(4), &[Input::Key(KeyCode::ShiftLeft)]);
        assert_eq!(c.bindings(17), &[Input::Key(KeyCode::KeyP)]);
    }

    #[test]
    fn names_round_trip_and_save_reads_back() {
        for &(_, _, def) in ACTIONS {
            for n in def.split(',') {
                let i = parse_input(n.trim()).unwrap();
                assert!(input_name(i).is_some(), "{n}");
            }
        }
        assert_eq!(input_name(Input::Key(KeyCode::Semicolon)).as_deref(), Some("Semicolon"));
        assert_eq!(display_name(Input::Key(KeyCode::ShiftLeft)), "Left Shift");
        assert_eq!(display_name(Input::Key(KeyCode::KeyW)), "W");
        assert_eq!(display_name(Input::Key(KeyCode::F5)), "F5");
        assert_eq!(display_name(Input::Key(KeyCode::Numpad4)), "Numpad 4");
        let mut c = Controls::parse(&default_file(), &PathBuf::from("x"));
        // Z moves from Cross to Circle.
        let note = c.set_binding(10, 0, Some(Input::Key(KeyCode::KeyZ))).unwrap();
        assert!(note.unwrap().contains("Main weapon attack"));
        assert!(c.set_binding(10, 0, Some(Input::Key(KeyCode::Escape))).is_err());
        c.set_sensitivity(2.5);
        c.pad_map.assign(0, gilrs::Button::East);
        c.circle_back = false;
        let text = c.to_file();
        let d = Controls::parse(&text, &PathBuf::from("x"));
        assert_eq!(d.lists, c.lists);
        assert_eq!(d.sensitivity(), 2.5);
        assert_eq!(d.pad_map, c.pad_map);
        assert!(!d.circle_back);
        assert!(d.is_bound(Input::Key(KeyCode::Escape)));
        let mut e = d;
        e.reset_keys();
        assert_eq!(e.bindings(9), &[Input::Mouse(MouseButton::Left), Input::Key(KeyCode::KeyZ)]);
    }

    #[test]
    fn esc_alone_is_known() {
        let mut c = Controls::parse(&default_file(), &PathBuf::from("x"));
        assert!(!c.esc_only_start());
        c.press(Input::Key(KeyCode::Escape));
        assert!(c.esc_only_start());
        assert!(c.pad().buttons & btn::START != 0);
        // Another key bound to Start held too: that Start is not Esc's.
        let other = c.lists[ACTIONS.iter().position(|a| a.1 == Action::Button(btn::START)).unwrap()].first().copied();
        if let Some(o) = other.filter(|o| *o != Input::Key(KeyCode::Escape)) {
            c.press(o);
            assert!(!c.esc_only_start());
            c.release(o);
        }
        c.release(Input::Key(KeyCode::Escape));
        c.end_tick();
        assert!(!c.esc_only_start());
    }

    #[test]
    fn quick_tap_lasts_one_tick() {
        let mut c = Controls::parse(&default_file(), &PathBuf::from("x"));
        // Enter pressed and let go between two ticks: the next tick sees it.
        c.press(Input::Key(KeyCode::Enter));
        c.release(Input::Key(KeyCode::Enter));
        assert!(c.keyboard_menu_bits() & btn::CROSS != 0);
        c.end_tick();
        assert_eq!(c.keyboard_menu_bits() & btn::CROSS, 0);
        // Space too, and a held key stays held after the tick.
        c.press(Input::Key(KeyCode::Space));
        c.end_tick();
        assert!(c.keyboard_menu_bits() & btn::CROSS != 0);
        c.release(Input::Key(KeyCode::Space));
        assert_eq!(c.keyboard_menu_bits() & btn::CROSS, 0);
    }

    #[test]
    fn user_file_overrides_and_extra_mouse_buttons() {
        let c = Controls::parse("cross = Mouse6, F5\n", &PathBuf::from("x"));
        assert!(c.is_bound(Input::Mouse(MouseButton::Other(5))));
        assert!(c.is_bound(Input::Key(KeyCode::F5)));
        assert!(!c.is_bound(Input::Mouse(MouseButton::Left)));
        assert!(c.is_bound(Input::Key(KeyCode::KeyW)));
    }
}

/// A controller's state as the PS2 pad it stands for (player 2 in co-op:
/// the controller alone, no keyboard or mouse).
pub fn pad_from_state(g: crate::gamepad::PadState) -> PadInput {
    PadInput {
        buttons: g.buttons,
        sticks: [axis(g.right.0), axis(g.right.1), axis(g.left.0), axis(g.left.1)],
        ..Default::default()
    }
}

/// `lockon_size` values in controls.ini, by `Controls::lockon_size`.
pub const LOCK_SIZES: [&str; 3] = ["small", "medium", "large"];
/// `lockon_health` values in controls.ini, by `Controls::lockon_life`.
pub const LOCK_LIFE: [&str; 3] = ["off", "bar", "ring"];
