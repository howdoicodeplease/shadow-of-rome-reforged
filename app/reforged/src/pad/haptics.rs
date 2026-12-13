//! The haptics mixer: turns the game's motor output and its vibration
//! events (see `sor_machine::haptics`) into what each kind of controller
//! can do.
//!
//! - Every pad: the game's own rumble, scaled by the player's strength.
//! - Xbox: the same, plus short impulse-trigger kicks on hits and blocks.
//! - DualSense: adaptive trigger resistance chosen by what the trigger does
//!   in the current layout (weapon, guard, lock-on), with a kick-back on
//!   the attack trigger when a hit lands; HD haptics (USB) play textured
//!   cues per event through the voice coils.
//!
//! Nothing here reaches the game: it reads the game's output only.

use sor_machine::haptics::{Event, Kind, Weapon};

use super::sony::Trigger;
use crate::gamepad::{PadMap, PS2_BUTTONS};
use gilrs::Button;

/// Player settings for haptics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HapticSettings {
    /// Rumble strength, 0..2 (1 = as the game asks).
    pub rumble: f32,
    pub adaptive_triggers: bool,
    /// Trigger resistance and kick strength, 0..1.
    pub trigger_strength: f32,
    pub impulse_triggers: bool,
    pub hd_haptics: bool,
    pub lightbar: Lightbar,
}

impl Default for HapticSettings {
    fn default() -> Self {
        HapticSettings {
            rumble: 1.0,
            adaptive_triggers: true,
            trigger_strength: 0.7,
            impulse_triggers: true,
            hd_haptics: true,
            lightbar: Lightbar::Health,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lightbar {
    Off,
    /// Imperial gold.
    Gold,
    /// Green to red with the player's health.
    Health,
}

impl Lightbar {
    pub const ALL: [Lightbar; 3] = [Lightbar::Off, Lightbar::Gold, Lightbar::Health];
    pub fn key(self) -> &'static str {
        match self {
            Lightbar::Off => "off",
            Lightbar::Gold => "gold",
            Lightbar::Health => "health",
        }
    }
}

/// What a physical trigger does in the current layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    MainAttack,
    SubAttack,
    Guard,
    LockOn,
    Other,
}

/// The role of a physical trigger under `map`.
pub fn role(map: &PadMap, trigger: Button) -> Role {
    let Some(i) = map.0.iter().position(|&b| b == trigger) else { return Role::Other };
    match PS2_BUTTONS[i].1 {
        "pad_cross" => Role::MainAttack,
        "pad_square" => Role::SubAttack,
        "pad_l1" => Role::Guard,
        "pad_r1" => Role::LockOn,
        _ => Role::Other,
    }
}

/// One frame of output for the active pad.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Frame {
    /// Rumble motors, 0..1.
    pub strong: f32,
    pub weak: f32,
    /// Xbox impulse triggers, 0..1.
    pub left_trigger: f32,
    pub right_trigger: f32,
    /// DualSense adaptive triggers.
    pub l2: Trigger,
    pub r2: Trigger,
    pub lightbar: [u8; 3],
}

/// A voice-coil cue for HD haptics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cue {
    /// Base frequency (Hz).
    pub freq: f32,
    /// 0..1.
    pub amp: f32,
    /// Seconds.
    pub len: f32,
    /// -1 left .. 1 right.
    pub pan: f32,
    /// Noise mixed in, 0..1 (grit for blades, crowds, stone).
    pub grit: f32,
    /// A second, higher partial (metal ring), Hz; 0 for none.
    pub ring: f32,
}

/// A kick in progress on one trigger.
#[derive(Debug, Clone, Copy, Default)]
struct Kick {
    ticks: u8,
    amp: f32,
}

#[derive(Debug, Default)]
pub struct Mixer {
    /// The game's motors: small on / off, large 0-255.
    small: bool,
    large: u8,
    kick_l: Kick,
    kick_r: Kick,
    /// The last weapon seen (for resistance between hits).
    weapon: Weapon,
    /// Weapon classes already reported in the log.
    seen_classes: Vec<u8>,
    /// Cues for HD haptics since the last `take_cues`.
    cues: Vec<Cue>,
    health: Option<f32>,
}

impl Mixer {
    pub fn new() -> Mixer {
        Mixer { weapon: Weapon { bare: true, class: 255, id: 255, left: false }, ..Mixer::default() }
    }

    /// The game's actuator bytes (`scePadSetActDirect`): byte 0 the small
    /// motor (on / off), byte 1 the large motor's strength.
    pub fn set_motors(&mut self, act: [u8; 6]) {
        self.small = act[0] != 0;
        self.large = act[1];
    }

    pub fn set_health(&mut self, h: Option<f32>) {
        self.health = h;
    }

    /// The game raised a vibration event (pad 1 only).
    pub fn event(&mut self, e: &Event, map: &PadMap) {
        if e.pad != 0 {
            return;
        }
        if !e.weapon.bare && !self.seen_classes.contains(&e.weapon.class) {
            self.seen_classes.push(e.weapon.class);
            println!(
                "reforged: haptics: weapon class {} (weapon id {})",
                e.weapon.class, e.weapon.id
            );
        }
        if matches!(e.kind, Kind::Hit) {
            self.weapon = e.weapon;
        }
        let size = e.size as f32 / 7.0;
        let attack = attack_trigger(map);
        let guard = trigger_with(map, Role::Guard).unwrap_or(Button::LeftTrigger2);
        let mut kick = |b: Button, amp: f32, ticks: u8| {
            let k = if b == Button::LeftTrigger2 { &mut self.kick_l } else { &mut self.kick_r };
            if amp >= k.amp || k.ticks == 0 {
                *k = Kick { ticks, amp: amp.clamp(0.0, 1.0) };
            }
        };
        match e.kind {
            Kind::Hit => kick(attack, 0.45 + 0.55 * size, 6),
            Kind::Block => kick(guard, 0.6 + 0.4 * size, 5),
            Kind::Hurt => {
                kick(Button::LeftTrigger2, 0.25 + 0.35 * size, 4);
                kick(Button::RightTrigger2, 0.25 + 0.35 * size, 4);
            }
            Kind::Pierce => kick(Button::LeftTrigger2, 0.5 + 0.5 * size, 6),
            Kind::World | Kind::Other(_) => {}
        }
        if let Some(c) = cue(e) {
            if self.cues.len() < 16 {
                self.cues.push(c);
            }
        }
    }

    /// HD haptics cues raised since the last call.
    pub fn take_cues(&mut self) -> Vec<Cue> {
        std::mem::take(&mut self.cues)
    }

    /// One tick's output for the active pad, given the layout and the
    /// player's settings; `paused` (menus, pause) quiets the triggers.
    pub fn frame(&mut self, s: &HapticSettings, map: &PadMap, paused: bool) -> Frame {
        let r = s.rumble.clamp(0.0, 2.0);
        let mut f = Frame {
            strong: (self.large as f32 / 255.0 * r).min(1.0),
            weak: if self.small { (0.55 * r).min(1.0) } else { 0.0 },
            ..Frame::default()
        };
        let step = |k: &mut Kick| {
            let a = if k.ticks > 0 { k.amp } else { 0.0 };
            k.ticks = k.ticks.saturating_sub(1);
            if k.ticks == 0 {
                k.amp = 0.0;
            }
            a
        };
        let (kl, kr) = (step(&mut self.kick_l), step(&mut self.kick_r));
        if s.impulse_triggers && !paused {
            f.left_trigger = (kl * s.trigger_strength).min(1.0);
            f.right_trigger = (kr * s.trigger_strength).min(1.0);
        }
        if s.adaptive_triggers && !paused && s.trigger_strength > 0.0 {
            f.l2 = self.trigger(Button::LeftTrigger2, map, kl, s.trigger_strength);
            f.r2 = self.trigger(Button::RightTrigger2, map, kr, s.trigger_strength);
        }
        f.lightbar = match s.lightbar {
            Lightbar::Off => [0, 0, 0],
            Lightbar::Gold => [255, 160, 20],
            Lightbar::Health => match self.health {
                Some(h) => {
                    let h = h.clamp(0.0, 1.0);
                    [(255.0 * (1.0 - h)).round() as u8, (200.0 * h).round() as u8, 0]
                }
                None => [255, 160, 20],
            },
        };
        f
    }

    /// The adaptive trigger effect for one trigger: a kick while one runs,
    /// otherwise resistance by role.
    fn trigger(&self, b: Button, map: &PadMap, kick: f32, strength: f32) -> Trigger {
        let lvl = |x: f32| (1.0 + (x * strength).clamp(0.0, 1.0) * 7.0).round() as u8;
        if kick > 0.0 {
            return Trigger::Vibrate { start: 0, amplitude: lvl(kick), freq: 35 };
        }
        match role(map, b) {
            Role::MainAttack | Role::SubAttack => {
                if self.weapon.bare {
                    Trigger::Feedback { start: 3, strength: lvl(0.25) }
                } else {
                    let w = weapon_weight(self.weapon.class);
                    Trigger::Weapon { start: 3, end: 6, strength: lvl(w) }
                }
            }
            Role::Guard => Trigger::Feedback { start: 1, strength: lvl(0.5) },
            Role::LockOn => Trigger::Weapon { start: 2, end: 4, strength: lvl(0.2) },
            Role::Other => Trigger::Off,
        }
    }
}

/// The trigger that carries an attack in this layout (main weapon first),
/// or R2.
pub fn attack_trigger(map: &PadMap) -> Button {
    trigger_with(map, Role::MainAttack)
        .or_else(|| trigger_with(map, Role::SubAttack))
        .unwrap_or(Button::RightTrigger2)
}

fn trigger_with(map: &PadMap, r: Role) -> Option<Button> {
    [Button::RightTrigger2, Button::LeftTrigger2].into_iter().find(|&b| role(map, b) == r)
}

/// How heavy a weapon class feels on the trigger, 0..1. The game's classes
/// are its weapon motion sets; until they are all named, unknown classes
/// get a middle weight and are printed in the log once.
pub fn weapon_weight(class: u8) -> f32 {
    match class {
        255 => 0.25,
        _ => 0.55,
    }
}

/// The HD haptics cue for an event.
pub fn cue(e: &Event) -> Option<Cue> {
    let s = 0.35 + 0.65 * e.size as f32 / 7.0;
    let pan = if e.weapon.left { -0.6 } else { 0.6 };
    // Each weapon class gets its own pitch so swords, clubs and spears
    // feel different (stable for a class, spread over 70-150 Hz).
    let tone = 70.0 + (e.weapon.class as f32 * 37.0) % 80.0;
    Some(match e.kind {
        Kind::Hit if e.weapon.bare => Cue { freq: 60.0, amp: s, len: 0.09, pan, grit: 0.1, ring: 0.0 },
        Kind::Hit => Cue { freq: tone, amp: s, len: 0.12, pan, grit: 0.35, ring: 0.0 },
        Kind::Block => Cue { freq: 140.0, amp: 0.8 * s + 0.2, len: 0.14, pan: -0.5, grit: 0.1, ring: 320.0 },
        Kind::Hurt => Cue { freq: 48.0, amp: s, len: 0.22, pan: 0.0, grit: 0.2, ring: 0.0 },
        Kind::Pierce => Cue { freq: 170.0, amp: s, len: 0.16, pan: 0.0, grit: 0.5, ring: 0.0 },
        Kind::World => Cue { freq: 38.0, amp: 0.6 * s, len: 0.4, pan: 0.0, grit: 0.6, ring: 0.0 },
        Kind::Other(_) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pad::presets::Preset;

    fn ev(kind: Kind, size: u8, bare: bool) -> Event {
        Event { pad: 0, kind, size, weapon: Weapon { bare, class: 3, id: 9, left: false } }
    }

    #[test]
    fn game_rumble_scales() {
        let mut m = Mixer::new();
        m.set_motors([1, 255, 0, 0, 0, 0]);
        let s = HapticSettings { rumble: 0.5, ..HapticSettings::default() };
        let f = m.frame(&s, &PadMap::default(), false);
        assert!((f.strong - 0.5).abs() < 1e-3 && f.weak > 0.2);
        m.set_motors([0; 6]);
        let f = m.frame(&s, &PadMap::default(), false);
        assert_eq!((f.strong, f.weak), (0.0, 0.0));
    }

    #[test]
    fn triggers_follow_the_layout() {
        let mut m = Mixer::new();
        let s = HapticSettings::default();
        // Original: no attack on a trigger, so no resistance.
        let f = m.frame(&s, &PadMap::default(), false);
        assert_eq!((f.l2, f.r2), (Trigger::Off, Trigger::Off));
        // FPS-style: attack on R2, lock-on on L2.
        let fps = Preset::Fps.pad_map().unwrap();
        let f = m.frame(&s, &fps, false);
        assert!(matches!(f.r2, Trigger::Feedback { .. }), "bare hands: light");
        assert!(matches!(f.l2, Trigger::Weapon { .. }), "lock-on click");
        // A hit with a weapon kicks the attack trigger, then it settles
        // into the weapon's resistance.
        m.event(&ev(Kind::Hit, 7, false), &fps);
        let f = m.frame(&s, &fps, false);
        assert!(matches!(f.r2, Trigger::Vibrate { .. }));
        assert!(f.right_trigger > 0.5, "impulse trigger too");
        for _ in 0..6 {
            m.frame(&s, &fps, false);
        }
        let f = m.frame(&s, &fps, false);
        assert!(matches!(f.r2, Trigger::Weapon { .. }));
        assert_eq!(f.right_trigger, 0.0);
        // Remastered: guard on L2 resists and kicks on a block.
        let rem = Preset::Remastered.pad_map().unwrap();
        assert!(matches!(m.frame(&s, &rem, false).l2, Trigger::Feedback { .. }));
        m.event(&ev(Kind::Block, 4, false), &rem);
        assert!(matches!(m.frame(&s, &rem, false).l2, Trigger::Vibrate { .. }));
        // Paused: nothing on the triggers.
        let f = m.frame(&s, &fps, true);
        assert_eq!((f.l2, f.r2, f.left_trigger), (Trigger::Off, Trigger::Off, 0.0));
    }

    #[test]
    fn original_layout_kicks_r2_on_hits() {
        let mut m = Mixer::new();
        let s = HapticSettings::default();
        m.event(&ev(Kind::Hit, 3, false), &PadMap::default());
        assert!(matches!(m.frame(&s, &PadMap::default(), false).r2, Trigger::Vibrate { .. }));
        assert_eq!(m.take_cues().len(), 1);
        assert!(m.take_cues().is_empty());
    }

    #[test]
    fn health_lightbar() {
        let mut m = Mixer::new();
        let s = HapticSettings::default();
        m.set_health(Some(1.0));
        assert_eq!(m.frame(&s, &PadMap::default(), false).lightbar, [0, 200, 0]);
        m.set_health(Some(0.0));
        assert_eq!(m.frame(&s, &PadMap::default(), false).lightbar, [255, 0, 0]);
    }
}
