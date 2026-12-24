//! Controllers (Xbox, DualSense / DualShock, Switch Pro and others),
//! mapped onto PS2 pad 1 by position: the bottom face button is Cross, the
//! right one Circle, and so on, whatever the labels say.
//!
//! Most pads come through `gilrs`. DualSense and DualShock 4 pads are read
//! over raw HID instead when possible (`pad::hid`), for gyro, adaptive
//! triggers, lightbar and proper rumble. Under Wine and Proton XInput takes
//! gilrs' place (`pad::xinput`). Sticks and triggers are shaped by
//! `pad::shape` (dead zones, curves) with the settings in `controller.ini`;
//! button bindings live in `controls.ini`. Rumble and haptics go out
//! through the best route for the pad (`pad::haptics`).

use gilrs::ff::{BaseEffect, BaseEffectType, EffectBuilder, Replay, Ticks};
use gilrs::{Axis, Button, EventType, GamepadId, Gilrs};

use crate::input::btn;
use crate::pad::haptics::{Frame, Mixer};
use crate::pad::hd::HdHaptics;
use crate::pad::hid::SonyPads;
use crate::pad::sony::{self, b as sb, Output};
use crate::pad::xbox::XboxRumble;
use crate::pad::xinput::{XInputPads, XiPad};
use crate::pad::{shape, Gyro, PadOptions};

/// Which kind of controller, for button names on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadKind {
    Xbox,
    PlayStation,
    Nintendo,
    Other,
}

/// Dead zone and trigger settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadSettings {
    /// Stick tilt (0..1) below which the stick reads centred.
    pub inner: f32,
    /// Stick tilt above which it reads fully tilted.
    pub outer: f32,
    /// Trigger travel (0..1) at which L2 / R2 count as pressed.
    pub trigger: f32,
}

impl Default for PadSettings {
    fn default() -> Self {
        PadSettings { inner: 0.15, outer: 0.95, trigger: 0.25 }
    }
}

/// One controller's state this tick.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PadState {
    pub buttons: u16,
    /// Left and right stick, -1..1, down / right positive.
    pub left: (f32, f32),
    pub right: (f32, f32),
}

/// Which controller drives pad 1 (or seat 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Active {
    Gilrs(GamepadId),
    /// A Sony pad on raw HID, by its `pad::hid` id.
    Sony(u64),
    /// An XInput pad (0..3), under Wine / Proton.
    XInput(u32),
}

/// What a co-op player plays with (the assign screen).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    Keyboard,
    Pad(Active),
}

/// Players 1..4's devices, set on the co-op assign screen.
pub type Assign = [Option<Device>; 4];

pub struct Gamepads {
    /// None when `xi` reads the pads.
    gilrs: Option<Gilrs>,
    xi: Option<XInputPads>,
    /// The controller used last; it drives pad 1.
    active: Option<Active>,
    /// Kept for `controls.ini`'s older dead-zone keys; `opts` rules.
    pub settings: PadSettings,
    pub map: PadMap,
    /// Every controller option (`controller.ini`), read live.
    pub opts: PadOptions,
    /// Buttons pressed since the last `take_pressed`, for rebinding.
    pressed: Vec<Button>,
    /// Set when a controller was used since the last `take_used`.
    used: bool,
    sony: Option<SonyPads>,
    /// Buttons of the active Sony pad last poll (for press events).
    sony_prev: u32,
    xbox: XboxRumble,
    /// gilrs rumble: the effect playing and its strengths.
    ff: Option<(gilrs::ff::Effect, u16, u16, GamepadId)>,
    hd: Option<HdHaptics>,
    /// When to look for the DualSense's audio device again.
    hd_retry: u32,
    gyro: Gyro,
    /// Hold-to-mash: ticks each face button has been held.
    held: [u16; 4],
    /// The analog triggers of the active pad this tick (0..1).
    triggers: (f32, f32),
    /// Local co-op: while armed, Start on a controller other than player
    /// 1's seats it as player 2 (`seat2`); player 1's "last used" switch
    /// then never takes it.
    pub coop_armed: bool,
    pub seat2: Option<Active>,
    /// Set once when a controller took seat 2.
    pub seat2_joined: bool,
    /// Co-op with the assign screen's choices: each player has their own
    /// device (player 1's pad stays player 1's; other pads never take
    /// over). None: the usual "last used drives player 1".
    pub assign: Option<Assign>,
}

/// PS2 buttons a controller drives, with their `controls.ini` names and
/// default controller button (by position).
pub const PS2_BUTTONS: &[(u16, &str, Button)] = &[
    (btn::CROSS, "pad_cross", Button::South),
    (btn::CIRCLE, "pad_circle", Button::East),
    (btn::SQUARE, "pad_square", Button::West),
    (btn::TRIANGLE, "pad_triangle", Button::North),
    (btn::L1, "pad_l1", Button::LeftTrigger),
    (btn::R1, "pad_r1", Button::RightTrigger),
    (btn::L2, "pad_l2", Button::LeftTrigger2),
    (btn::R2, "pad_r2", Button::RightTrigger2),
    (btn::L3, "pad_l3", Button::LeftThumb),
    (btn::R3, "pad_r3", Button::RightThumb),
    (btn::START, "pad_start", Button::Start),
    (btn::SELECT, "pad_select", Button::Select),
    (btn::UP, "pad_dpad_up", Button::DPadUp),
    (btn::DOWN, "pad_dpad_down", Button::DPadDown),
    (btn::LEFT, "pad_dpad_left", Button::DPadLeft),
    (btn::RIGHT, "pad_dpad_right", Button::DPadRight),
];

/// Controller button names in `controls.ini`, by position.
const BUTTON_NAMES: &[(Button, &str)] = &[
    (Button::South, "South"),
    (Button::East, "East"),
    (Button::West, "West"),
    (Button::North, "North"),
    (Button::LeftTrigger, "L1"),
    (Button::RightTrigger, "R1"),
    (Button::LeftTrigger2, "L2"),
    (Button::RightTrigger2, "R2"),
    (Button::LeftThumb, "L3"),
    (Button::RightThumb, "R3"),
    (Button::Start, "Start"),
    (Button::Select, "Select"),
    (Button::Mode, "Home"),
    (Button::DPadUp, "Up"),
    (Button::DPadDown, "Down"),
    (Button::DPadLeft, "Left"),
    (Button::DPadRight, "Right"),
];

pub fn button_name(b: Button) -> Option<&'static str> {
    BUTTON_NAMES.iter().find(|n| n.0 == b).map(|n| n.1)
}

pub fn parse_button(s: &str) -> Option<Button> {
    let s = s.trim();
    BUTTON_NAMES.iter().find(|n| n.1.eq_ignore_ascii_case(s)).map(|n| n.0)
}

/// The label printed on a controller button, for the kind of controller.
pub fn button_label(b: Button, kind: Option<PadKind>) -> String {
    use Button::*;
    let k = kind.unwrap_or(PadKind::Xbox);
    let s = match (b, k) {
        (South, PadKind::PlayStation) => "Cross",
        (East, PadKind::PlayStation) => "Circle",
        (West, PadKind::PlayStation) => "Square",
        (North, PadKind::PlayStation) => "Triangle",
        (South, PadKind::Nintendo) => "B",
        (East, PadKind::Nintendo) => "A",
        (West, PadKind::Nintendo) => "Y",
        (North, PadKind::Nintendo) => "X",
        (South, _) => "A",
        (East, _) => "B",
        (West, _) => "X",
        (North, _) => "Y",
        (LeftTrigger, PadKind::PlayStation) => "L1",
        (RightTrigger, PadKind::PlayStation) => "R1",
        (LeftTrigger2, PadKind::PlayStation) => "L2",
        (RightTrigger2, PadKind::PlayStation) => "R2",
        (LeftThumb, PadKind::PlayStation) => "L3",
        (RightThumb, PadKind::PlayStation) => "R3",
        (Start, PadKind::PlayStation) => "Options",
        (Select, PadKind::PlayStation) => "Share",
        (LeftTrigger, PadKind::Nintendo) => "L",
        (RightTrigger, PadKind::Nintendo) => "R",
        (LeftTrigger2, PadKind::Nintendo) => "ZL",
        (RightTrigger2, PadKind::Nintendo) => "ZR",
        (Start, PadKind::Nintendo) => "+",
        (Select, PadKind::Nintendo) => "-",
        (LeftTrigger, _) => "LB",
        (RightTrigger, _) => "RB",
        (LeftTrigger2, _) => "LT",
        (RightTrigger2, _) => "RT",
        (LeftThumb, _) => "Left Stick",
        (RightThumb, _) => "Right Stick",
        (Start, _) => "Menu",
        (Select, _) => "View",
        (Mode, _) => "Home",
        (DPadUp, _) => "D-pad Up",
        (DPadDown, _) => "D-pad Down",
        (DPadLeft, _) => "D-pad Left",
        (DPadRight, _) => "D-pad Right",
        _ => return format!("{b:?}"),
    };
    s.to_string()
}

/// Which controller button drives each PS2 button (`PS2_BUTTONS` order).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadMap(pub [Button; 16]);

impl Default for PadMap {
    fn default() -> Self {
        let mut m = [Button::Unknown; 16];
        for (i, b) in PS2_BUTTONS.iter().enumerate() {
            m[i] = b.2;
        }
        PadMap(m)
    }
}

impl PadMap {
    /// Sets PS2 button `i` to `b`; a PS2 button that had `b` takes `i`'s
    /// old button, so every PS2 button stays reachable.
    pub fn assign(&mut self, i: usize, b: Button) {
        if let Some(j) = self.0.iter().position(|&x| x == b) {
            self.0[j] = self.0[i];
        }
        self.0[i] = b;
    }
}

/// Physical buttons held for driving the PC menus (not remapped).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MenuPad {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub confirm: bool,
    pub back: bool,
    /// North face button (Triangle / Y): back in the original PAL menus.
    pub north: bool,
    pub prev_tab: bool,
    pub next_tab: bool,
    /// L2 / R2: the previous / next group (sub-tab) in the settings.
    pub prev_group: bool,
    pub next_group: bool,
    pub close: bool,
    pub clear: bool,
    pub open: bool,
}

impl Gamepads {
    pub fn new(settings: PadSettings, map: PadMap) -> Gamepads {
        let xi = XInputPads::start();
        let gilrs = match (&xi, Gilrs::new as fn() -> _) {
            (Some(_), _) => None,
            (None, new) => match new() {
                Ok(g) => Some(g),
                Err(gilrs::Error::NotImplemented(g)) => Some(g),
                Err(e) => {
                    eprintln!("reforged: controllers unavailable: {e}");
                    None
                }
            },
        };
        let mut opts = PadOptions::default();
        for s in [&mut opts.left, &mut opts.right] {
            s.inner = settings.inner;
            s.outer = settings.outer;
        }
        opts.l2_point = settings.trigger;
        opts.r2_point = settings.trigger;
        let mut pads = Gamepads {
            gilrs,
            xi,
            active: None,
            settings,
            map,
            opts,
            pressed: Vec::new(),
            used: false,
            sony: SonyPads::start(),
            sony_prev: 0,
            xbox: XboxRumble::new(),
            ff: None,
            hd: None,
            hd_retry: 0,
            gyro: Gyro::default(),
            held: [0; 4],
            triggers: (0.0, 0.0),
            coop_armed: false,
            seat2: None,
            seat2_joined: false,
            assign: None,
        };
        if let Some(g) = &pads.gilrs {
            for (id, gp) in g.gamepads() {
                println!("reforged: controller {} ({:?})", gp.name(), kind_of(gp.vendor_id(), gp.name()));
                pads.active.get_or_insert(Active::Gilrs(id));
            }
        }
        if let Some(x) = &pads.xi {
            pads.active = x.connected().first().map(|&i| Active::XInput(i));
        }
        pads
    }

    /// Uses `opts` (from `controller.ini`).
    pub fn with_options(mut self, opts: PadOptions) -> Gamepads {
        self.opts = opts;
        self
    }

    /// True while Sony pads are read over HID (gilrs' view of them is
    /// then ignored, so they are not counted twice).
    fn sony_live(&self) -> bool {
        self.sony.as_ref().is_some_and(|s| !s.pads().is_empty())
    }

    fn sony_pad(&self) -> Option<crate::pad::hid::Pad> {
        match self.active? {
            Active::Sony(id) => self.sony.as_ref()?.pad(id),
            Active::Gilrs(_) | Active::XInput(_) => None,
        }
    }

    fn xinput_pad(&self) -> Option<XiPad> {
        match self.active? {
            Active::XInput(i) => self.xi.as_ref()?.pad(i),
            _ => None,
        }
    }

    /// Takes pending controller events; the last controller pressed or
    /// moved becomes the active one.
    pub fn poll(&mut self) {
        self.poll_events();
        if let Some(a) = self.assign {
            // Player 1's pad drives pad 1 whatever else was pressed.
            if let Some(Device::Pad(p)) = a[0] {
                if self.active != Some(p) {
                    self.sony_prev = 0;
                }
                self.active = Some(p);
            }
            self.seat2 = None;
        }
        self.opts.model = self.model();
    }

    /// The connected controllers, with a name to show.
    pub fn pads(&self) -> Vec<(Active, String)> {
        let mut v = Vec::new();
        let sony = self.sony.as_ref().map(|sp| sp.pads()).unwrap_or_default();
        for p in &sony {
            let name = match format!("{:?}", p.model).as_str() {
                "DualSense" => "DualSense".to_string(),
                "DualSenseEdge" => "DualSense Edge".to_string(),
                "DualShock4" => "DualShock 4".to_string(),
                m => m.to_string(),
            };
            v.push((Active::Sony(p.id), name));
        }
        for i in self.xi.as_ref().map(|x| x.connected()).unwrap_or_default() {
            v.push((Active::XInput(i), format!("Controller {}", i + 1)));
        }
        if let Some(g) = self.gilrs.as_ref() {
            for (id, gp) in g.gamepads() {
                if !sony.is_empty() && gp.vendor_id() == Some(sony::VENDOR) {
                    continue;
                }
                v.push((Active::Gilrs(id), gp.name().to_string()));
            }
        }
        v
    }

    /// PS2 buttons a controller holds now, by position (Cross = the bottom
    /// face button whatever the layout preset); the left stick counts as
    /// the d-pad. For menus.
    pub fn menu_buttons_of(&self, a: Active) -> u16 {
        let Some((raw, left, _, _, _)) = self.raw_of(a) else { return 0 };
        let mut out = 0;
        for &(bit, _, b) in PS2_BUTTONS {
            if raw(b) {
                out |= bit;
            }
        }
        if left.0 < -0.6 {
            out |= btn::LEFT;
        }
        if left.0 > 0.6 {
            out |= btn::RIGHT;
        }
        if left.1 < -0.6 {
            out |= btn::UP;
        }
        if left.1 > 0.6 {
            out |= btn::DOWN;
        }
        out
    }

    /// XInput has no events: presses are what is held now and was not before.
    fn poll_xinput(&mut self) {
        let Some(x) = self.xi.as_mut() else { return };
        let before = x.poll();
        for i in 0..4u32 {
            let me = Active::XInput(i);
            let Some(now) = x.pad(i) else {
                if self.seat2 == Some(me) {
                    self.seat2 = None;
                }
                if self.active == Some(me) {
                    self.active = x.connected().first().map(|&i| Active::XInput(i));
                }
                continue;
            };
            // Seat 2's controller is player 2's alone.
            if self.seat2 == Some(me) {
                continue;
            }
            self.active.get_or_insert(me);
            let was = before[i as usize].unwrap_or(now);
            let new = now.newly(&was);
            if self.coop_armed && self.seat2.is_none() && self.active != Some(me) && new.contains(&Button::Start) {
                self.seat2 = Some(me);
                self.seat2_joined = true;
                continue;
            }
            if !new.is_empty() || (now != was && now.stick_moved()) {
                self.active = Some(me);
                self.used = true;
            }
            for b in new {
                if self.pressed.len() < 16 {
                    self.pressed.push(b);
                }
            }
        }
    }

    fn poll_events(&mut self) {
        self.poll_xinput();
        let sony_live = self.sony_live();
        if let Some(g) = self.gilrs.as_mut() {
            while let Some(ev) = g.next_event() {
                // A Sony pad read over HID speaks for itself.
                let sony_dup = sony_live && g.gamepad(ev.id).vendor_id() == Some(sony::VENDOR);
                match ev.event {
                    EventType::Connected => {
                        let gp = g.gamepad(ev.id);
                        println!("reforged: controller connected: {}", gp.name());
                        if !sony_dup {
                            self.active.get_or_insert(Active::Gilrs(ev.id));
                        }
                    }
                    EventType::Disconnected => {
                        if self.seat2 == Some(Active::Gilrs(ev.id)) {
                            self.seat2 = None;
                        }
                        if self.active == Some(Active::Gilrs(ev.id)) {
                            self.active = g
                                .gamepads()
                                .map(|(id, _)| id)
                                .find(|&id| id != ev.id)
                                .map(Active::Gilrs);
                        }
                    }
                    _ if sony_dup => {}
                    // Seat 2's controller is player 2's alone.
                    _ if self.seat2 == Some(Active::Gilrs(ev.id)) => {}
                    EventType::ButtonPressed(Button::Start, _)
                        if self.coop_armed
                            && self.seat2.is_none()
                            && self.active.is_some_and(|a| a != Active::Gilrs(ev.id)) =>
                    {
                        self.seat2 = Some(Active::Gilrs(ev.id));
                        self.seat2_joined = true;
                    }
                    EventType::ButtonPressed(b, _) => {
                        if self.pressed.len() < 16 {
                            self.pressed.push(b);
                        }
                        self.active = Some(Active::Gilrs(ev.id));
                        self.used = true;
                    }
                    EventType::AxisChanged(_, v, _) if v.abs() > 0.5 => {
                        self.active = Some(Active::Gilrs(ev.id));
                        self.used = true;
                    }
                    _ => {}
                }
            }
        }
        let Some(sp) = self.sony.as_ref() else { return };
        for id in sp.take_used() {
            if self.seat2 == Some(Active::Sony(id)) {
                continue;
            }
            if self.coop_armed
                && self.seat2.is_none()
                && self.active.is_some_and(|a| a != Active::Sony(id))
                && sp.pad(id).is_some_and(|p| p.input.buttons & sb::START != 0)
            {
                self.seat2 = Some(Active::Sony(id));
                self.seat2_joined = true;
                continue;
            }
            if self.active != Some(Active::Sony(id)) {
                self.sony_prev = sp.pad(id).map_or(0, |p| p.input.buttons);
                self.gyro.reset_motion();
            }
            self.active = Some(Active::Sony(id));
            self.used = true;
        }
        if let Some(Active::Sony(id)) = self.seat2 {
            if sp.pad(id).is_none() {
                self.seat2 = None;
            }
        }
        // A pad that went away hands over to any other.
        if let Some(Active::Sony(id)) = self.active {
            if sp.pad(id).is_none() {
                self.active = sp.pads().first().map(|p| Active::Sony(p.id)).or_else(|| {
                    self.gilrs.as_ref().and_then(|g| g.gamepads().next().map(|(id, _)| Active::Gilrs(id)))
                        .or_else(|| self.xi.as_ref().and_then(|x| x.connected().first().map(|&i| Active::XInput(i))))
                });
            }
        } else if self.active.is_none() {
            self.active = sp.pads().first().map(|p| Active::Sony(p.id));
        }
        // Presses on the active Sony pad, for rebinding.
        if let Some(p) = self.sony_pad() {
            let now = p.input.buttons;
            let new = now & !self.sony_prev;
            self.sony_prev = now;
            for &(bit, b) in SONY_BUTTONS {
                if new & bit != 0 && self.pressed.len() < 16 {
                    self.pressed.push(b);
                }
            }
        }
    }

    /// True once after a controller was used.
    pub fn take_used(&mut self) -> bool {
        std::mem::take(&mut self.used)
    }

    /// Buttons pressed since the last call.
    pub fn take_pressed(&mut self) -> Vec<Button> {
        std::mem::take(&mut self.pressed)
    }

    /// The active controller's buttons and left stick for the PC menus,
    /// by position, whatever the bindings.
    pub fn menu_pad(&self) -> Option<MenuPad> {
        let (p, x, y) = if let Some(sp) = self.sony_pad() {
            let i = sp.input;
            let p: Box<dyn Fn(Button) -> bool> = Box::new(move |b| sony_bit(b).is_some_and(|bit| i.buttons & bit != 0));
            (p, i.left.0, -i.left.1)
        } else if let Some(x) = self.xinput_pad() {
            let p: Box<dyn Fn(Button) -> bool> = Box::new(move |b| x.held(b));
            (p, x.left.0, -x.left.1)
        } else {
            let g = self.gilrs.as_ref()?;
            let Active::Gilrs(id) = self.active? else { return None };
            let gp = g.connected_gamepad(id)?;
            let (x, y) = (gp.value(Axis::LeftStickX), gp.value(Axis::LeftStickY));
            let p: Box<dyn Fn(Button) -> bool + '_> = Box::new(move |b| gp.is_pressed(b));
            (p, x, y)
        };
        Some(MenuPad {
            up: p(Button::DPadUp) || y > 0.6,
            down: p(Button::DPadDown) || y < -0.6,
            left: p(Button::DPadLeft) || x < -0.6,
            right: p(Button::DPadRight) || x > 0.6,
            confirm: p(Button::South),
            back: p(Button::East),
            north: p(Button::North),
            clear: p(Button::West),
            prev_tab: p(Button::LeftTrigger),
            next_tab: p(Button::RightTrigger),
            prev_group: p(Button::LeftTrigger2),
            next_group: p(Button::RightTrigger2),
            close: p(Button::Start),
            open: p(Button::Select),
        })
    }

    /// The active controller's model, for the settings picture.
    pub fn model(&self) -> crate::pad::art::Model {
        use crate::pad::art::Model;
        if let Some(p) = self.sony_pad() {
            return Model::from_sony(p.model);
        }
        if self.xinput_pad().is_some() {
            return Model::from_ids(None, None, PadKind::Xbox);
        }
        let Some(g) = self.gilrs.as_ref() else { return Model::None };
        let Some(Active::Gilrs(id)) = self.active else { return Model::None };
        let Some(gp) = g.connected_gamepad(id) else { return Model::None };
        Model::from_ids(gp.vendor_id(), gp.product_id(), kind_of(gp.vendor_id(), gp.name()))
    }

    pub fn kind(&self) -> Option<PadKind> {
        if self.sony_pad().is_some() {
            return Some(PadKind::PlayStation);
        }
        // Steam Input's pad and every other one show A / B / X / Y.
        if self.xinput_pad().is_some() {
            return Some(PadKind::Xbox);
        }
        let g = self.gilrs.as_ref()?;
        let Active::Gilrs(id) = self.active? else { return None };
        let gp = g.connected_gamepad(id)?;
        Some(kind_of(gp.vendor_id(), gp.name()))
    }

    /// The active controller's state, if one is connected: bindings
    /// applied, sticks and triggers shaped.
    /// Player 2's controller this tick (button map and stick shaping as
    /// player 1's; no mash assist, gyro or haptics yet).
    pub fn state2(&self) -> Option<PadState> {
        self.state_of(self.seat2?)
    }

    /// The controller of co-op player `k + 1` (2 to 4) on this PC, as
    /// [`Self::state_of`]; `None`: no such player, or on the keyboard.
    pub fn seat_state(&self, k: usize) -> Option<PadState> {
        match self.assign {
            Some(a) => match a.get(k).copied().flatten()? {
                Device::Pad(p) => Some(self.state_of(p).unwrap_or_default()),
                Device::Keyboard => None,
            },
            None if k == 1 && self.seat2.is_some() => Some(self.state2().unwrap_or_default()),
            None => None,
        }
    }

    /// A controller's state this tick with player 1's button map and stick
    /// shaping (other co-op players; no mash assist, gyro or haptics).
    pub fn state_of(&self, a: Active) -> Option<PadState> {
        let (raw, left, right, l2, r2) = self.raw_of(a)?;
        let mut s = PadState::default();
        for (i, &(bit, _, _)) in PS2_BUTTONS.iter().enumerate() {
            let down = match self.map.0[i] {
                Button::LeftTrigger2 => shape::trigger_pressed(l2, self.opts.l2_point),
                Button::RightTrigger2 => shape::trigger_pressed(r2, self.opts.r2_point),
                b => raw(b),
            };
            if down {
                s.buttons |= bit;
            }
        }
        let (lx, ly) = self.opts.left.apply(left.0, left.1);
        s.left = to_square(lx, ly);
        s.right = self.opts.right.apply(right.0, right.1);
        Some(s)
    }

    /// Whether controller button `b` is held right now (no mapping).
    pub fn held(&self, b: Button) -> bool {
        self.raw().is_some_and(|(raw, _, _, l2, r2)| match b {
            Button::LeftTrigger2 => shape::trigger_pressed(l2, self.opts.l2_point),
            Button::RightTrigger2 => shape::trigger_pressed(r2, self.opts.r2_point),
            b => raw(b),
        })
    }

    /// [`Gamepads::state`] for a picture between two ticks: the hold-to-
    /// mash count, which goes by ticks, stays where it is.
    pub fn peek(&mut self) -> Option<PadState> {
        let held = self.held;
        let s = self.state();
        self.held = held;
        s
    }

    pub fn state(&mut self) -> Option<PadState> {
        let mut s = PadState::default();
        let (left, right, l2, r2) = {
            let (raw, left, right, l2, r2) = self.raw()?;
            for (i, &(bit, _, _)) in PS2_BUTTONS.iter().enumerate() {
                let b = self.map.0[i];
                // Analog triggers count past their press points.
                let down = match b {
                    Button::LeftTrigger2 => shape::trigger_pressed(l2, self.opts.l2_point),
                    Button::RightTrigger2 => shape::trigger_pressed(r2, self.opts.r2_point),
                    b => raw(b),
                };
                if down {
                    s.buttons |= bit;
                }
            }
            (left, right, l2, r2)
        };
        self.triggers = (l2, r2);
        if self.opts.mash_assist {
            s.buttons = self.mash(s.buttons);
        } else {
            self.held = [0; 4];
        }
        let (lx, ly) = self.opts.left.apply(left.0, left.1);
        s.left = to_square(lx, ly);
        s.right = self.opts.right.apply(right.0, right.1);
        Some(s)
    }

    /// The active pad's raw reading: a "button held" test, the sticks
    /// (down / right positive) and the analog triggers.
    #[allow(clippy::type_complexity)]
    fn raw(&self) -> Option<(Box<dyn Fn(Button) -> bool + '_>, (f32, f32), (f32, f32), f32, f32)> {
        self.raw_of(self.active?)
    }

    #[allow(clippy::type_complexity)]
    fn raw_of(&self, a: Active) -> Option<(Box<dyn Fn(Button) -> bool + '_>, (f32, f32), (f32, f32), f32, f32)> {
        if let Active::Sony(id) = a {
            let p = self.sony.as_ref()?.pad(id)?;
            let i = p.input;
            let held: Box<dyn Fn(Button) -> bool> = Box::new(move |b| sony_bit(b).is_some_and(|bit| i.buttons & bit != 0));
            return Some((held, i.left, i.right, i.l2, i.r2));
        }
        if let Active::XInput(i) = a {
            let p = self.xi.as_ref()?.pad(i)?;
            return Some((Box::new(move |b| p.held(b)), p.left, p.right, p.l2, p.r2));
        }
        let g = self.gilrs.as_ref()?;
        let Active::Gilrs(id) = a else { return None };
        let gp = g.connected_gamepad(id)?;
        let trig = |b| gp.button_data(b).map_or(0.0, |d| d.value());
        let (l2, r2) = (trig(Button::LeftTrigger2), trig(Button::RightTrigger2));
        // gilrs has up positive; the PS2 has down positive.
        let left = (gp.value(Axis::LeftStickX), -gp.value(Axis::LeftStickY));
        let right = (gp.value(Axis::RightStickX), -gp.value(Axis::RightStickY));
        Some((Box::new(move |b| gp.is_pressed(b)), left, right, l2, r2))
    }

    /// Hold to mash: a face button held past a moment repeats at 15 a
    /// second.
    fn mash(&mut self, buttons: u16) -> u16 {
        const FACE: [u16; 4] = [btn::CROSS, btn::CIRCLE, btn::SQUARE, btn::TRIANGLE];
        let mut out = buttons;
        for (k, &bit) in FACE.iter().enumerate() {
            if buttons & bit == 0 {
                self.held[k] = 0;
                continue;
            }
            self.held[k] = self.held[k].saturating_add(1);
            let t = self.held[k];
            if t > 12 && (t / 2) % 2 == 1 {
                out &= !bit;
            }
        }
        out
    }

    /// DualShock 2 pressure bytes for this tick (right, left, up, down,
    /// triangle, circle, cross, square, L1, R1, L2, R2), when analog
    /// pressure is on: analog triggers give their travel, buttons 0 / 255.
    pub fn pressure(&self, buttons: u16) -> Option<[u8; 12]> {
        if !self.opts.pressure || self.active.is_none() {
            return None;
        }
        const BITS: [u16; 12] = [
            btn::RIGHT, btn::LEFT, btn::UP, btn::DOWN, btn::TRIANGLE, btn::CIRCLE,
            btn::CROSS, btn::SQUARE, btn::L1, btn::R1, btn::L2, btn::R2,
        ];
        let mut p = [0u8; 12];
        for (k, &bit) in BITS.iter().enumerate() {
            let i = PS2_BUTTONS.iter().position(|x| x.0 == bit).unwrap_or(0);
            p[k] = match self.map.0[i] {
                Button::LeftTrigger2 => shape::pressure(self.triggers.0),
                Button::RightTrigger2 => shape::pressure(self.triggers.1),
                _ if buttons & bit != 0 => 255,
                _ => 0,
            };
        }
        Some(p)
    }

    /// Gyro aim since the last call, in camera degrees (right, down
    /// positive). Zero when gyro is off, `paused`, or the pad has none.
    pub fn gyro_look(&mut self, paused: bool) -> (f32, f32) {
        let (Some(sp), Some(Active::Sony(id))) = (self.sony.as_ref(), self.active) else {
            return (0.0, 0.0);
        };
        let samples = sp.take_motion(id);
        let touching = sp.pad(id).is_some_and(|p| p.input.touching);
        let on = !paused && self.opts.gyro_mode.active(touching);
        let mut out = (0.0, 0.0);
        for m in samples {
            // Run the filter even when off, so drift and gravity stay learned.
            let (x, y) = self.gyro.sample(&self.opts.gyro, m.dps, m.accel, m.dt);
            if on {
                out.0 += x;
                out.1 += y;
            }
        }
        out
    }

    /// One tick of rumble and haptics for the active pad. `paused`: a
    /// menu or the pause screen is up (trigger effects let go).
    pub fn haptics(&mut self, mixer: &mut Mixer, paused: bool) {
        let mut f = mixer.frame(&self.opts.haptics, &self.map, paused);
        let cues = mixer.take_cues();
        let sony = self.sony_pad();
        if let Some(sp) = &self.sony {
            sp.quiet_others(sony.as_ref().map(|p| p.id));
        }
        // HD haptics: a DualSense on USB, while it is the pad in use.
        // The same stream carries the pad speaker (audio settings).
        let speaker = sor_audio::mix::speaker_mode() != sor_audio::mix::Speaker::Off;
        let want_hd = (self.opts.haptics.hd_haptics || speaker)
            && sony.as_ref().is_some_and(|p| p.model.is_dualsense() && !p.bluetooth);
        if want_hd && self.hd.is_none() {
            if self.hd_retry == 0 {
                self.hd = HdHaptics::open();
                self.hd_retry = 600;
            } else {
                self.hd_retry -= 1;
            }
        } else if !want_hd {
            self.hd = None;
            self.hd_retry = 0;
        }
        if let Some(hd) = self.hd.as_ref().filter(|_| self.opts.haptics.hd_haptics) {
            hd.motors(f.strong, f.weak);
            for c in cues {
                hd.play(c);
            }
        }
        // Footsteps on pads without voice coils: a light tap on the motors.
        let coils = self.hd.is_some() && self.opts.haptics.hd_haptics;
        if !coils && f.step > 0.0 {
            f.weak = f.weak.max(f.step);
            f.strong = f.strong.max(f.step * 0.5);
        }
        let kind = self.kind();
        let on = match self.active {
            Some(Active::XInput(i)) => Some(i),
            _ => None,
        };
        if let Some(x) = self.xi.as_mut() {
            x.rumble(on, f.strong, f.weak);
        }
        if on.is_some() {
            return;
        }
        if let (Some(p), Some(sp)) = (&sony, &self.sony) {
            sp.set_output(p.id, sony_output(&f, p.model.is_dualsense(), coils));
            self.xbox.set(0.0, 0.0, 0.0, 0.0);
            self.ff_set(0.0, 0.0);
            return;
        }
        if kind == Some(PadKind::Xbox) && self.xbox.available() {
            self.xbox.set(f.strong, f.weak, f.left_trigger, f.right_trigger);
            self.ff_set(0.0, 0.0);
            return;
        }
        self.xbox.set(0.0, 0.0, 0.0, 0.0);
        self.ff_set(f.strong, f.weak);
    }

    /// Plain rumble through gilrs (strong and weak motor, 0..1).
    fn ff_set(&mut self, strong: f32, weak: f32) {
        let (s, w) = ((strong.clamp(0.0, 1.0) * 65535.0) as u16, (weak.clamp(0.0, 1.0) * 65535.0) as u16);
        let target = match self.active {
            Some(Active::Gilrs(id)) if s > 0 || w > 0 => Some(id),
            _ => None,
        };
        if let (Some((_, os, ow, oid)), Some(id)) = (&self.ff, target) {
            if (*os, *ow, *oid) == (s, w, id) {
                return;
            }
        }
        if let Some((e, ..)) = self.ff.take() {
            let _ = e.stop();
        }
        let (Some(id), Some(g)) = (target, self.gilrs.as_mut()) else { return };
        if !g.gamepad(id).is_ff_supported() {
            return;
        }
        let replay = Replay { after: Ticks::from_ms(0), play_for: Ticks::from_ms(1000), with_delay: Ticks::from_ms(0) };
        let e = EffectBuilder::new()
            .add_effect(BaseEffect { kind: BaseEffectType::Strong { magnitude: s }, scheduling: replay, ..Default::default() })
            .add_effect(BaseEffect { kind: BaseEffectType::Weak { magnitude: w }, scheduling: replay, ..Default::default() })
            .gamepads(&[id])
            .finish(g);
        if let Ok(e) = e {
            if e.play().is_ok() {
                self.ff = Some((e, s, w, id));
            }
        }
    }
}

/// The Sony output for a haptics frame.
fn sony_output(f: &Frame, dualsense: bool, audio: bool) -> Output {
    Output {
        strong: (f.strong * 255.0) as u8,
        weak: (f.weak * 255.0) as u8,
        l2: if dualsense { f.l2 } else { Default::default() },
        r2: if dualsense { f.r2 } else { Default::default() },
        lightbar: f.lightbar,
        player_leds: 0b00100,
        audio_haptics: audio,
    }
}

/// Sony button bits and the gilrs button at the same position.
const SONY_BUTTONS: &[(u32, Button)] = &[
    (sb::SOUTH, Button::South),
    (sb::EAST, Button::East),
    (sb::WEST, Button::West),
    (sb::NORTH, Button::North),
    (sb::L1, Button::LeftTrigger),
    (sb::R1, Button::RightTrigger),
    (sb::L2, Button::LeftTrigger2),
    (sb::R2, Button::RightTrigger2),
    (sb::L3, Button::LeftThumb),
    (sb::R3, Button::RightThumb),
    (sb::START, Button::Start),
    (sb::SELECT, Button::Select),
    (sb::HOME, Button::Mode),
    (sb::UP, Button::DPadUp),
    (sb::DOWN, Button::DPadDown),
    (sb::LEFT, Button::DPadLeft),
    (sb::RIGHT, Button::DPadRight),
];

fn sony_bit(b: Button) -> Option<u32> {
    SONY_BUTTONS.iter().find(|x| x.1 == b).map(|x| x.0)
}

/// Stretches a round stick reading onto the square a DualShock 2 reports:
/// a full diagonal reads full on both axes (the game takes its run speed
/// from each axis, so round diagonals would only walk).
pub fn to_square(x: f32, y: f32) -> (f32, f32) {
    let m = (x * x + y * y).sqrt();
    let big = x.abs().max(y.abs());
    if big == 0.0 {
        return (0.0, 0.0);
    }
    let k = m / big;
    ((x * k).clamp(-1.0, 1.0), (y * k).clamp(-1.0, 1.0))
}

/// Radial dead zone: below `inner` reads 0, above `outer` reads 1, linear
/// between, direction kept. (The default stick shaping in `pad::shape`
/// gives the same result; kept for its tests.)
#[cfg(test)]
pub fn radial(x: f32, y: f32, inner: f32, outer: f32) -> (f32, f32) {
    let m = (x * x + y * y).sqrt();
    if m <= inner || m == 0.0 {
        return (0.0, 0.0);
    }
    let scaled = ((m - inner) / (outer - inner).max(0.01)).min(1.0);
    (x / m * scaled, y / m * scaled)
}

fn kind_of(vendor: Option<u16>, name: &str) -> PadKind {
    let n = name.to_ascii_lowercase();
    match vendor {
        Some(0x054c) => PadKind::PlayStation,
        Some(0x045e) => PadKind::Xbox,
        Some(0x057e) => PadKind::Nintendo,
        // Valve: the Steam Deck's own controls and Steam Input's virtual
        // pad both use the A / B / X / Y layout.
        Some(0x28de) => PadKind::Xbox,
        _ if n.contains("steam deck") || n.contains("steam virtual") || n.contains("steam controller") => PadKind::Xbox,
        _ if n.contains("dualsense") || n.contains("dualshock") || n.contains("ps4") || n.contains("ps5") => {
            PadKind::PlayStation
        }
        _ if n.contains("xbox") || n.contains("xinput") => PadKind::Xbox,
        _ if n.contains("switch") || n.contains("nintendo") => PadKind::Nintendo,
        _ => PadKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_pads_use_abxy() {
        assert_eq!(kind_of(Some(0x28de), "Steam Deck"), PadKind::Xbox);
        assert_eq!(kind_of(None, "Steam Virtual Gamepad"), PadKind::Xbox);
    }

    #[test]
    fn dead_zone_rescales() {
        assert_eq!(radial(0.1, 0.0, 0.15, 0.95), (0.0, 0.0));
        let (x, _) = radial(0.95, 0.0, 0.15, 0.95);
        assert!((x - 1.0).abs() < 1e-5);
        let (x, y) = radial(0.0, -0.55, 0.15, 0.95);
        assert_eq!(x, 0.0);
        assert!((y + 0.5).abs() < 1e-5);
    }

    #[test]
    fn map_names_and_swaps() {
        for &(_, _, b) in PS2_BUTTONS {
            assert_eq!(parse_button(button_name(b).unwrap()), Some(b));
        }
        let mut m = PadMap::default();
        m.assign(0, Button::East);
        assert_eq!(m.0[0], Button::East);
        assert_eq!(m.0[1], Button::South);
        assert_eq!(button_label(Button::South, Some(PadKind::PlayStation)), "Cross");
    }

    #[test]
    fn kinds() {
        assert_eq!(kind_of(Some(0x054c), "Wireless Controller"), PadKind::PlayStation);
        assert_eq!(kind_of(None, "Xbox Series X Controller"), PadKind::Xbox);
        assert_eq!(kind_of(None, "Generic USB"), PadKind::Other);
    }
}
