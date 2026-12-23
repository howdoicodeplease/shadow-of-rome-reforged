//! Controller upgrades: stick and trigger shaping, layouts, haptics, gyro.
//!
//! Settings live in `controller.ini` beside `controls.ini` (which keeps the
//! button bindings themselves). Everything here works on the host side of
//! the PS2 pad: the game still sees a DualShock 2 and runs exactly as it
//! would, so replays and snapshots stay bit-exact.
//!
//! For the PC settings menu: [`ROWS`] lists the options in display order,
//! with [`PadOptions::get`] / [`PadOptions::set`] / [`PadOptions::text`] /
//! [`PadOptions::greyed`] per row and [`PadOptions::save`]. The game reads
//! the options live from `Gamepads::opts`, so a change needs no apply step.

pub mod art;
pub mod gyro;
pub mod haptics;
pub mod hd;
pub mod hid;
pub mod presets;
pub mod shape;
pub mod sony;
pub mod xbox;
pub mod xinput;

use std::path::{Path, PathBuf};

pub use gyro::Gyro;
use gyro::{GyroSettings, Space};
use haptics::{HapticSettings, Lightbar};
use presets::Preset;
use shape::{Curve, Shape, Stick};

use crate::input::Controls;

/// When gyro aim is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GyroMode {
    Off,
    On,
    /// Only while a finger rests on the touchpad.
    Touch,
    /// Except while a finger rests on the touchpad (lift the pad, touch,
    /// put it back: a "ratchet").
    NotTouch,
}

impl GyroMode {
    pub const ALL: [GyroMode; 4] = [GyroMode::Off, GyroMode::On, GyroMode::Touch, GyroMode::NotTouch];
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            GyroMode::Off => "Off",
            GyroMode::On => "On",
            GyroMode::Touch => "While touching the touchpad",
            GyroMode::NotTouch => "Paused while touching the touchpad",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            GyroMode::Off => "off",
            GyroMode::On => "on",
            GyroMode::Touch => "touch",
            GyroMode::NotTouch => "ratchet",
        }
    }
    /// Gyro aim applies now, given whether the touchpad is touched.
    pub fn active(self, touching: bool) -> bool {
        match self {
            GyroMode::Off => false,
            GyroMode::On => true,
            GyroMode::Touch => touching,
            GyroMode::NotTouch => !touching,
        }
    }
}

/// Every controller option.
#[derive(Debug, Clone, PartialEq)]
pub struct PadOptions {
    pub left: Stick,
    pub right: Stick,
    /// Press points of the analog L2 / R2 (0..1).
    pub l2_point: f32,
    pub r2_point: f32,
    /// Send analog trigger and button pressure to the game (the PS2 pad's
    /// pressure-sensitive buttons). The game stores but never reads them,
    /// so this only changes the bytes it is given; off keeps them as the
    /// original digital 0 / 255.
    pub pressure: bool,
    /// Assist: holding a face button repeats it (for button-mash moments).
    /// Changes timing, so off by default.
    pub mash_assist: bool,
    pub haptics: HapticSettings,
    pub gyro_mode: GyroMode,
    pub gyro: GyroSettings,
    path: Option<PathBuf>,
    /// The connected pad's model, for the menu's picture (not saved; the
    /// controller code sets it).
    pub model: art::Model,
}

impl Default for PadOptions {
    fn default() -> Self {
        PadOptions {
            left: Stick::default(),
            right: Stick::default(),
            l2_point: 0.25,
            r2_point: 0.25,
            pressure: false,
            mash_assist: false,
            haptics: HapticSettings::default(),
            gyro_mode: GyroMode::Off,
            gyro: GyroSettings::default(),
            path: None,
            model: art::Model::None,
        }
    }
}

const FILE: &str = "controller.ini";

impl PadOptions {
    /// Loads `controller.ini` from `dir`. A missing file starts from the
    /// older dead-zone settings in `controls.ini` (`old`).
    pub fn load(dir: &Path, old: crate::gamepad::PadSettings) -> PadOptions {
        let path = dir.join(FILE);
        let mut o = PadOptions { path: Some(path.clone()), ..PadOptions::default() };
        match std::fs::read_to_string(&path) {
            Ok(t) => o.parse(&t),
            Err(_) => {
                for s in [&mut o.left, &mut o.right] {
                    s.inner = old.inner;
                    s.outer = old.outer;
                }
                o.l2_point = old.trigger;
                o.r2_point = old.trigger;
            }
        }
        o
    }

    fn parse(&mut self, text: &str) {
        let mut sec = String::new();
        for line in text.lines() {
            let line = line.split(['#', ';']).next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            if let Some(s) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                sec = s.trim().to_ascii_lowercase();
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
            let num = |lo: f32, hi: f32| v.parse::<f32>().ok().filter(|x| x.is_finite()).map(|x| x.clamp(lo, hi));
            let on = !matches!(v.to_ascii_lowercase().as_str(), "0" | "false" | "no" | "off");
            let stick = match sec.as_str() {
                "left_stick" => Some(&mut self.left),
                "right_stick" => Some(&mut self.right),
                _ => None,
            };
            if let Some(s) = stick {
                match k.as_str() {
                    "inner" => s.inner = num(0.0, 0.6).unwrap_or(s.inner),
                    "outer" => s.outer = num(0.5, 1.0).unwrap_or(s.outer),
                    "shape" => s.shape = if v.eq_ignore_ascii_case("axial") { Shape::Axial } else { Shape::Radial },
                    "curve" => s.curve = Curve::parse(v).unwrap_or(s.curve),
                    "anti_deadzone" => s.anti = num(0.0, 0.9).unwrap_or(s.anti),
                    _ => {}
                }
                continue;
            }
            match (sec.as_str(), k.as_str()) {
                ("triggers", "l2_press") => self.l2_point = num(0.02, 1.0).unwrap_or(self.l2_point),
                ("triggers", "r2_press") => self.r2_point = num(0.02, 1.0).unwrap_or(self.r2_point),
                ("buttons", "analog_pressure") => self.pressure = on,
                ("buttons", "mash_assist") => self.mash_assist = on,
                ("haptics", "rumble") => self.haptics.rumble = num(0.0, 2.0).unwrap_or(self.haptics.rumble),
                ("haptics", "adaptive_triggers") => self.haptics.adaptive_triggers = on,
                ("haptics", "trigger_strength") => {
                    self.haptics.trigger_strength = num(0.0, 1.0).unwrap_or(self.haptics.trigger_strength)
                }
                ("haptics", "impulse_triggers") => self.haptics.impulse_triggers = on,
                ("haptics", "hd_haptics") => self.haptics.hd_haptics = on,
                ("haptics", "footsteps") => self.haptics.footsteps = on,
                ("haptics", "footstep_strength") => {
                    self.haptics.footstep_strength = num(0.0, 1.0).unwrap_or(self.haptics.footstep_strength)
                }
                ("haptics", "footstep_surfaces") => {
                    for (i, k) in v.split(',').enumerate().take(16) {
                        if let Some(sf) = haptics::Surface::from_key(k) {
                            self.haptics.surfaces[i] = sf;
                        }
                    }
                }
                ("haptics", "lightbar") => {
                    self.haptics.lightbar =
                        Lightbar::ALL.into_iter().find(|l| l.key().eq_ignore_ascii_case(v)).unwrap_or(self.haptics.lightbar)
                }
                ("gyro", "mode") => {
                    self.gyro_mode = GyroMode::ALL.into_iter().find(|m| m.key().eq_ignore_ascii_case(v)).unwrap_or(self.gyro_mode)
                }
                ("gyro", "sensitivity") => self.gyro.sens = num(0.1, 10.0).unwrap_or(self.gyro.sens),
                ("gyro", "vertical") => self.gyro.vertical = num(0.1, 3.0).unwrap_or(self.gyro.vertical),
                ("gyro", "invert_x") => self.gyro.invert_x = on,
                ("gyro", "invert_y") => self.gyro.invert_y = on,
                ("gyro", "space") => self.gyro.space = if v.eq_ignore_ascii_case("local") { Space::Local } else { Space::Player },
                ("gyro", "smoothing") => self.gyro.smooth_below = num(0.0, 30.0).unwrap_or(self.gyro.smooth_below),
                ("gyro", "tightening") => self.gyro.tighten = num(0.0, 10.0).unwrap_or(self.gyro.tighten),
                _ => eprintln!("reforged: {FILE}: unknown setting `{k}` in [{sec}]"),
            }
        }
    }

    #[allow(dead_code)]
    pub fn to_file(&self) -> String {
        let r2 = |v: f32| (v * 100.0).round() / 100.0;
        let stick = |n: &str, s: &Stick| {
            format!(
                "[{n}]\ninner = {}\nouter = {}\nshape = {}\ncurve = {}\nanti_deadzone = {}\n\n",
                r2(s.inner),
                r2(s.outer),
                if s.shape == Shape::Axial { "axial" } else { "radial" },
                s.curve.name(),
                r2(s.anti)
            )
        };
        let h = &self.haptics;
        let g = &self.gyro;
        format!(
            "# Shadow of Rome: Reforged controller settings. The PC Settings menu\n\
             # (F1) changes these; you can also edit this file while the game is\n\
             # closed. Delete it to get the defaults back. Button bindings are in\n\
             # controls.ini.\n\n\
             # Sticks: inner = dead zone and outer = full tilt (0..1); shape =\n\
             # radial | axial; curve = linear | smooth | precise | aggressive | a\n\
             # power such as 1.7; anti_deadzone = smallest output once past the\n\
             # dead zone (0..0.9).\n\
             {}{}\
             [triggers]\n# Where L2 / R2 count as pressed (0..1).\nl2_press = {}\nr2_press = {}\n\n\
             [buttons]\n\
             # Give the game analog pressure from the triggers and buttons. The\n\
             # original never reads it, so this changes nothing you can feel.\n\
             analog_pressure = {}\n\
             # Assist: holding a face button repeats it (changes timing).\n\
             mash_assist = {}\n\n\
             [haptics]\n\
             # Rumble strength (1 = as the game asks, 0 = off, up to 2).\n\
             rumble = {}\n\
             # DualSense: trigger resistance and kick-back; Xbox: impulse triggers.\n\
             adaptive_triggers = {}\n\
             trigger_strength = {}\n\
             impulse_triggers = {}\n\
             # DualSense on USB: textured haptics through the voice coils.\n\
             hd_haptics = {}\n\
             # Feel your footsteps, textured by the ground (sand, stone, grass,\n\
             # water, wood): voice coils on a USB DualSense, a light rumble on\n\
             # other pads. Strength 0..1.\n\
             footsteps = {}\n\
             footstep_strength = {}\n\
             # How each of the game's ground ids 0-15 feels: stone | sand | dirt |\n\
             # gravel | grass | wood | water | metal. (The log names each id the\n\
             # first time you step on it: \"haptics: ground id N\".)\n\
             footstep_surfaces = {}\n\
             # DualSense / DualShock 4 lightbar: off | gold | health.\n\
             lightbar = {}\n\n\
             [gyro]\n\
             # DualSense / DualShock 4 gyro aim: off | on | touch (only while a\n\
             # finger is on the touchpad) | ratchet (paused while touching).\n\
             mode = {}\n\
             # Camera degrees per degree you turn the pad; vertical relative to it.\n\
             sensitivity = {}\n\
             vertical = {}\n\
             invert_x = {}\n\
             invert_y = {}\n\
             # player (turn around gravity, any grip) | local (the pad's own axis).\n\
             space = {}\n\
             # Speeds (degrees a second) below which motion is smoothed / damped.\n\
             smoothing = {}\n\
             tightening = {}\n",
            stick("left_stick", &self.left),
            stick("right_stick", &self.right),
            r2(self.l2_point),
            r2(self.r2_point),
            self.pressure,
            self.mash_assist,
            r2(h.rumble),
            h.adaptive_triggers,
            r2(h.trigger_strength),
            h.impulse_triggers,
            h.hd_haptics,
            h.footsteps,
            r2(h.footstep_strength),
            h.surfaces.iter().map(|s| s.key()).collect::<Vec<_>>().join(","),
            h.lightbar.key(),
            self.gyro_mode.key(),
            r2(g.sens),
            r2(g.vertical),
            g.invert_x,
            g.invert_y,
            if g.space == Space::Local { "local" } else { "player" },
            r2(g.smooth_below),
            r2(g.tighten),
        )
    }

    /// Puts every setting back to its default, keeping where the file is saved.
    pub fn reset(&mut self) {
        let (path, model) = (self.path.take(), self.model);
        *self = PadOptions { path, model, ..PadOptions::default() };
    }

    pub fn save(&self) {
        if let Some(p) = &self.path {
            if let Err(e) = std::fs::write(p, self.to_file()) {
                eprintln!("reforged: could not save {}: {e}", p.display());
            }
        }
    }
}

// ---------------------------------------------------------------------
// Rows for the PC settings menu. (Until the menu shows them, parts of this
// API have no caller.)

/// How a row is edited.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(dead_code)]
pub enum Kind {
    /// A section title (no value).
    Header,
    /// Pick one of these; the value is the index.
    Choice(&'static [&'static str]),
    /// On / off; the value is 0 or 1.
    Toggle,
    /// A number from `min` to `max` in `step`s, shown with `unit`.
    Slider { min: f32, max: f32, step: f32, unit: Unit },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Unit {
    /// 0..1 shown as 0-100%.
    Percent,
    /// A plain number with two decimals.
    Number,
    /// A multiplier, shown as "2.0x".
    Times,
}

/// Every controller row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Id {
    HLayout,
    PadPreset,
    KeyPreset,
    HSticks,
    LInner,
    LOuter,
    LShape,
    LCurve,
    LAnti,
    RInner,
    ROuter,
    RShape,
    RCurve,
    RAnti,
    HTriggers,
    L2Point,
    R2Point,
    Pressure,
    Mash,
    HHaptics,
    Rumble,
    Adaptive,
    TriggerStrength,
    Impulse,
    Hd,
    Footsteps,
    FootstepStrength,
    LightbarRow,
    HGyro,
    GyroModeRow,
    GyroSens,
    GyroVertical,
    GyroInvertX,
    GyroInvertY,
    GyroSpace,
    GyroSmooth,
}

#[allow(dead_code)]
pub struct Row {
    pub id: Id,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: Kind,
}

#[allow(dead_code)]
const PRESETS: &[&str] = &["Original", "Modern", "Claw grip", "Action", "FPS-style", "Custom"];
#[allow(dead_code)]
const KEY_PRESETS: &[&str] = &["Original", "Modern", "FPS-style", "Custom"];
#[allow(dead_code)]
const SHAPES: &[&str] = &["Radial", "Axial"];
#[allow(dead_code)]
const CURVES: &[&str] = &["Linear", "Smooth", "Precise", "Aggressive", "Custom"];
#[allow(dead_code)]
const LIGHTBARS: &[&str] = &["Off", "Gold", "Health"];
#[allow(dead_code)]
const GYRO_MODES: &[&str] = &["Off", "On", "While touching the touchpad", "Paused while touching the touchpad"];
#[allow(dead_code)]
const SPACES: &[&str] = &["Player space", "Local"];

#[allow(dead_code)]
const fn pct(min: f32, max: f32) -> Kind {
    Kind::Slider { min, max, step: 0.01, unit: Unit::Percent }
}

/// The rows in display order.
#[allow(dead_code)]
pub const ROWS: &[Row] = &[
    Row { id: Id::HLayout, label: "Layout", help: "", kind: Kind::Header },
    Row { id: Id::PadPreset, label: "Controller layout", help: "A whole button layout for the controller. Changing any single button makes it Custom.", kind: Kind::Choice(PRESETS) },
    Row { id: Id::KeyPreset, label: "Keyboard and mouse layout", help: "A whole layout for keyboard and mouse. Changing any single key makes it Custom.", kind: Kind::Choice(KEY_PRESETS) },
    Row { id: Id::HSticks, label: "Sticks", help: "", kind: Kind::Header },
    Row { id: Id::LInner, label: "Left stick dead zone", help: "How far the stick moves before it counts.", kind: pct(0.0, 0.6) },
    Row { id: Id::LOuter, label: "Left stick full tilt at", help: "How far the stick goes before it reads fully pushed.", kind: pct(0.5, 1.0) },
    Row { id: Id::LShape, label: "Left stick dead zone shape", help: "Radial is smooth in every direction; axial makes straight lines easier.", kind: Kind::Choice(SHAPES) },
    Row { id: Id::LCurve, label: "Left stick response", help: "Linear follows the stick; Smooth and Precise give finer control near the centre; Aggressive moves sooner.", kind: Kind::Choice(CURVES) },
    Row { id: Id::LAnti, label: "Left stick anti-dead zone", help: "The smallest output once the stick counts, to skip past the game's own dead zone.", kind: pct(0.0, 0.5) },
    Row { id: Id::RInner, label: "Right stick dead zone", help: "How far the stick moves before it counts.", kind: pct(0.0, 0.6) },
    Row { id: Id::ROuter, label: "Right stick full tilt at", help: "How far the stick goes before it reads fully pushed.", kind: pct(0.5, 1.0) },
    Row { id: Id::RShape, label: "Right stick dead zone shape", help: "Radial is smooth in every direction; axial makes straight lines easier.", kind: Kind::Choice(SHAPES) },
    Row { id: Id::RCurve, label: "Right stick response", help: "How the camera speed follows the stick.", kind: Kind::Choice(CURVES) },
    Row { id: Id::RAnti, label: "Right stick anti-dead zone", help: "The smallest output once the stick counts.", kind: pct(0.0, 0.5) },
    Row { id: Id::HTriggers, label: "Triggers and buttons", help: "", kind: Kind::Header },
    Row { id: Id::L2Point, label: "L2 press point", help: "How far the left trigger goes before it counts as pressed.", kind: pct(0.02, 1.0) },
    Row { id: Id::R2Point, label: "R2 press point", help: "How far the right trigger goes before it counts as pressed.", kind: pct(0.02, 1.0) },
    Row { id: Id::Pressure, label: "Analog pressure", help: "Pass trigger pressure to the game like the PS2's pressure-sensitive buttons. The game never reads it, so you will not feel a difference.", kind: Kind::Toggle },
    Row { id: Id::Mash, label: "Hold to mash (assist)", help: "Holding a face button repeats it. Changes the game's timing.", kind: Kind::Toggle },
    Row { id: Id::HHaptics, label: "Vibration and haptics", help: "", kind: Kind::Header },
    Row { id: Id::Rumble, label: "Vibration strength", help: "The game's own rumble. 100% is as the game asks.", kind: pct(0.0, 2.0) },
    Row { id: Id::Adaptive, label: "Adaptive triggers", help: "DualSense: resistance on the triggers by what they do (weapon, guard, lock-on), heavier for heavier weapons, and the attack trigger pushes back against your finger when a hit lands.", kind: Kind::Toggle },
    Row { id: Id::TriggerStrength, label: "Trigger effect strength", help: "How strong the adaptive and impulse trigger effects are.", kind: pct(0.0, 1.0) },
    Row { id: Id::Impulse, label: "Impulse triggers", help: "Xbox One and Series controllers: the triggers kick when you hit or block.", kind: Kind::Toggle },
    Row { id: Id::Hd, label: "HD haptics", help: "DualSense on a USB cable: textured haptics per weapon and hit instead of plain rumble.", kind: Kind::Toggle },
    Row { id: Id::Footsteps, label: "Footstep haptics", help: "Feel every step, different on sand, stone, grass and leaves, water and wood. Best on a DualSense over USB; other controllers get a light tap.", kind: Kind::Toggle },
    Row { id: Id::FootstepStrength, label: "Footstep strength", help: "How strong the footsteps feel.", kind: pct(0.0, 1.0) },
    Row { id: Id::LightbarRow, label: "Lightbar", help: "DualSense and DualShock 4 lightbar colour.", kind: Kind::Choice(LIGHTBARS) },
    Row { id: Id::HGyro, label: "Gyro aim", help: "", kind: Kind::Header },
    Row { id: Id::GyroModeRow, label: "Gyro aim", help: "Turn the camera by turning the controller (DualSense and DualShock 4).", kind: Kind::Choice(GYRO_MODES) },
    Row { id: Id::GyroSens, label: "Gyro sensitivity", help: "Camera degrees for each degree you turn the controller.", kind: Kind::Slider { min: 0.2, max: 8.0, step: 0.1, unit: Unit::Times } },
    Row { id: Id::GyroVertical, label: "Gyro vertical sensitivity", help: "Up and down speed compared with left and right.", kind: Kind::Slider { min: 0.2, max: 2.0, step: 0.1, unit: Unit::Times } },
    Row { id: Id::GyroInvertX, label: "Invert gyro left / right", help: "", kind: Kind::Toggle },
    Row { id: Id::GyroInvertY, label: "Invert gyro up / down", help: "", kind: Kind::Toggle },
    Row { id: Id::GyroSpace, label: "Gyro turn axis", help: "Player space turns around gravity, so it works however you hold the controller. Local uses the controller's own axis.", kind: Kind::Choice(SPACES) },
    Row { id: Id::GyroSmooth, label: "Gyro smoothing", help: "Smooths only very slow motion, so fine aiming is steady and fast turns have no lag.", kind: Kind::Slider { min: 0.0, max: 20.0, step: 1.0, unit: Unit::Number } },
];

#[allow(dead_code)]
pub fn row(id: Id) -> &'static Row {
    ROWS.iter().find(|r| r.id == id).expect("row")
}

#[allow(dead_code)]
fn key_preset_index(p: Preset) -> usize {
    match p {
        Preset::Original => 0,
        Preset::Remastered | Preset::Claw | Preset::Action => 1,
        Preset::Fps => 2,
        Preset::Custom => 3,
    }
}

#[allow(dead_code)]
impl PadOptions {
    /// The row's value: a choice's index, 0 / 1 for a toggle, the number
    /// for a slider. Headers read 0.
    pub fn get(&self, id: Id, controls: &Controls) -> f32 {
        let b = |x: bool| x as u8 as f32;
        match id {
            Id::PadPreset => Preset::ALL.iter().position(|&p| p == Preset::of_pad(&controls.pad_map)).unwrap_or(Preset::ALL.len() - 1) as f32,
            Id::KeyPreset => key_preset_index(presets::of_keys(controls)) as f32,
            Id::LInner => self.left.inner,
            Id::LOuter => self.left.outer,
            Id::LShape => b(self.left.shape == Shape::Axial),
            Id::LCurve => self.left.curve.index() as f32,
            Id::LAnti => self.left.anti,
            Id::RInner => self.right.inner,
            Id::ROuter => self.right.outer,
            Id::RShape => b(self.right.shape == Shape::Axial),
            Id::RCurve => self.right.curve.index() as f32,
            Id::RAnti => self.right.anti,
            Id::L2Point => self.l2_point,
            Id::R2Point => self.r2_point,
            Id::Pressure => b(self.pressure),
            Id::Mash => b(self.mash_assist),
            Id::Rumble => self.haptics.rumble,
            Id::Adaptive => b(self.haptics.adaptive_triggers),
            Id::TriggerStrength => self.haptics.trigger_strength,
            Id::Impulse => b(self.haptics.impulse_triggers),
            Id::Hd => b(self.haptics.hd_haptics),
            Id::Footsteps => b(self.haptics.footsteps),
            Id::FootstepStrength => self.haptics.footstep_strength,
            Id::LightbarRow => Lightbar::ALL.iter().position(|&l| l == self.haptics.lightbar).unwrap_or(0) as f32,
            Id::GyroModeRow => GyroMode::ALL.iter().position(|&m| m == self.gyro_mode).unwrap_or(0) as f32,
            Id::GyroSens => self.gyro.sens,
            Id::GyroVertical => self.gyro.vertical,
            Id::GyroInvertX => b(self.gyro.invert_x),
            Id::GyroInvertY => b(self.gyro.invert_y),
            Id::GyroSpace => b(self.gyro.space == Space::Local),
            Id::GyroSmooth => self.gyro.smooth_below,
            Id::HLayout | Id::HSticks | Id::HTriggers | Id::HHaptics | Id::HGyro => 0.0,
        }
    }

    /// Sets a row (clamped to its range). Layout rows rewrite the bindings
    /// in `controls` (and save them); the caller then copies
    /// `controls.pad_map` to the controller, as for any binding change.
    /// Returns true when `controls` changed.
    pub fn set(&mut self, id: Id, v: f32, controls: &mut Controls) -> bool {
        let v = match row(id).kind {
            Kind::Slider { min, max, .. } => v.clamp(min, max),
            Kind::Choice(c) => v.round().clamp(0.0, (c.len() - 1) as f32),
            Kind::Toggle => v.round().clamp(0.0, 1.0),
            Kind::Header => return false,
        };
        let on = v >= 0.5;
        let i = v as usize;
        match id {
            Id::PadPreset => {
                if let Some(m) = Preset::ALL[i].pad_map() {
                    controls.pad_map = m;
                    // Lock-on sits on a stick click there: press, not hold.
                    if matches!(Preset::ALL[i], Preset::Remastered | Preset::Claw) {
                        controls.lockon_toggle = true;
                    }
                    // Action: lock-on held on L1, R3 toggles it.
                    if Preset::ALL[i] == Preset::Action {
                        controls.lockon_toggle = false;
                        controls.pad_lock_toggle = Some(gilrs::Button::RightThumb);
                    } else {
                        controls.pad_lock_toggle = None;
                    }
                    controls.save();
                    return true;
                }
            }
            Id::KeyPreset => {
                let p = [Preset::Original, Preset::Remastered, Preset::Fps, Preset::Custom][i];
                if p != Preset::Custom {
                    presets::apply_keys(controls, p);
                    controls.save();
                }
                return p != Preset::Custom;
            }
            Id::LInner => self.left.inner = v.min(self.left.outer - 0.05),
            Id::LOuter => self.left.outer = v.max(self.left.inner + 0.05),
            Id::LShape => self.left.shape = if on { Shape::Axial } else { Shape::Radial },
            Id::LCurve => self.left.curve = Curve::from_index(i, custom_power(self.left.curve)),
            Id::LAnti => self.left.anti = v,
            Id::RInner => self.right.inner = v.min(self.right.outer - 0.05),
            Id::ROuter => self.right.outer = v.max(self.right.inner + 0.05),
            Id::RShape => self.right.shape = if on { Shape::Axial } else { Shape::Radial },
            Id::RCurve => self.right.curve = Curve::from_index(i, custom_power(self.right.curve)),
            Id::RAnti => self.right.anti = v,
            Id::L2Point => self.l2_point = v,
            Id::R2Point => self.r2_point = v,
            Id::Pressure => self.pressure = on,
            Id::Mash => self.mash_assist = on,
            Id::Rumble => self.haptics.rumble = v,
            Id::Adaptive => self.haptics.adaptive_triggers = on,
            Id::TriggerStrength => self.haptics.trigger_strength = v,
            Id::Impulse => self.haptics.impulse_triggers = on,
            Id::Hd => self.haptics.hd_haptics = on,
            Id::Footsteps => self.haptics.footsteps = on,
            Id::FootstepStrength => self.haptics.footstep_strength = v,
            Id::LightbarRow => self.haptics.lightbar = Lightbar::ALL[i],
            Id::GyroModeRow => self.gyro_mode = GyroMode::ALL[i],
            Id::GyroSens => self.gyro.sens = v,
            Id::GyroVertical => self.gyro.vertical = v,
            Id::GyroInvertX => self.gyro.invert_x = on,
            Id::GyroInvertY => self.gyro.invert_y = on,
            Id::GyroSpace => self.gyro.space = if on { Space::Local } else { Space::Player },
            Id::GyroSmooth => self.gyro.smooth_below = v,
            Id::HLayout | Id::HSticks | Id::HTriggers | Id::HHaptics | Id::HGyro => {}
        }
        false
    }

    /// The row's value as shown.
    pub fn text(&self, id: Id, controls: &Controls) -> String {
        let v = self.get(id, controls);
        match row(id).kind {
            Kind::Header => String::new(),
            Kind::Toggle => if v >= 0.5 { "On" } else { "Off" }.to_string(),
            Kind::Choice(c) => match (id, self.curve_of(id)) {
                (_, Some(Curve::Custom(p))) => format!("Custom ({p:.2})"),
                _ => c[(v as usize).min(c.len() - 1)].to_string(),
            },
            Kind::Slider { unit, .. } => match unit {
                Unit::Percent => format!("{:.0}%", v * 100.0),
                Unit::Number => format!("{v:.0}"),
                Unit::Times => format!("{v:.1}x"),
            },
        }
    }

    fn curve_of(&self, id: Id) -> Option<Curve> {
        match id {
            Id::LCurve => Some(self.left.curve),
            Id::RCurve => Some(self.right.curve),
            _ => None,
        }
    }

    /// Rows that do nothing with the current settings (shown dimmed).
    pub fn greyed(&self, id: Id) -> bool {
        let gyro_off = self.gyro_mode == GyroMode::Off;
        match id {
            Id::TriggerStrength => !self.haptics.adaptive_triggers && !self.haptics.impulse_triggers,
            Id::FootstepStrength => !self.haptics.footsteps,
            Id::GyroSens | Id::GyroVertical | Id::GyroInvertX | Id::GyroInvertY | Id::GyroSpace | Id::GyroSmooth => gyro_off,
            _ => false,
        }
    }

}

#[allow(dead_code)]
fn custom_power(c: Curve) -> f32 {
    match c {
        Curve::Custom(p) => p,
        _ => 1.7,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_round_trips() {
        let mut o = PadOptions::default();
        o.left.inner = 0.2;
        o.left.curve = Curve::Custom(1.7);
        o.right.shape = Shape::Axial;
        o.r2_point = 0.4;
        o.pressure = true;
        o.haptics.lightbar = Lightbar::Gold;
        o.haptics.rumble = 1.5;
        o.haptics.footsteps = false;
        o.haptics.footstep_strength = 0.35;
        o.haptics.surfaces[7] = haptics::Surface::Wood;
        o.gyro_mode = GyroMode::Touch;
        o.gyro.space = Space::Local;
        o.gyro.invert_y = true;
        let mut back = PadOptions::default();
        back.parse(&o.to_file());
        assert_eq!(back, o);
        let mut d = PadOptions::default();
        d.parse(&PadOptions::default().to_file());
        assert_eq!(d, PadOptions::default());
    }

    #[test]
    fn rows_cover_every_id_once() {
        let mut ids: Vec<Id> = ROWS.iter().map(|r| r.id).collect();
        let n = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), n);
        for r in ROWS {
            match r.kind {
                Kind::Header => assert!(r.help.is_empty()),
                _ => assert!(!r.label.is_empty()),
            }
        }
    }
}
