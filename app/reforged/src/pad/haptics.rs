//! The haptics mixer: turns the game's motor output and its vibration
//! events (see `sor_machine::haptics`) into what each kind of controller
//! can do.
//!
//! - Every pad: the game's own rumble, scaled by the player's strength.
//! - Xbox: the same, plus short impulse-trigger kicks on hits and blocks.
//! - DualSense: adaptive trigger resistance chosen by what the trigger does
//!   in the current layout (weapon, guard, lock-on), with a kick-back on
//!   the attack trigger when a hit lands (a hard push against the finger,
//!   then a short shudder); HD haptics (USB) play textured cues per event
//!   through the voice coils.
//! - Footsteps: each step of the player, textured by the ground's sound
//!   attribute (sand, stone, grass and leaves, water, wood) on the voice
//!   coils, or a light motor tap on other pads.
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
    /// Footstep haptics, and their strength 0..1.
    pub footsteps: bool,
    pub footstep_strength: f32,
    /// The feel of each of the game's ground ids (see [`surface`]).
    pub surfaces: [Surface; 16],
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
            footsteps: true,
            footstep_strength: 0.7,
            surfaces: SURFACES,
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
    /// A footstep tap for pads without HD haptics, 0..1 (added to the
    /// motors by the caller when the voice coils are not in use).
    pub step: f32,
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
    /// Seconds to reach full strength (a hard knock is ~0.004, a splash
    /// swells in).
    pub attack: f32,
    /// The tone's pitch at the end, as a multiple of `freq` (1 = steady,
    /// 0.5 = falls an octave: a thud or a splash).
    pub sweep: f32,
    /// How much the noise is smoothed, 0..1 (0 = white hiss, near 1 = a
    /// soft, deep rumble like sand).
    pub soft: f32,
    /// Random sharp clicks a second (twigs and dry leaves, gravel).
    pub crackle: f32,
}

impl Cue {
    /// A plain cue: a knock with a fast attack, steady pitch, no texture.
    pub const BASE: Cue = Cue {
        freq: 100.0,
        amp: 0.0,
        len: 0.1,
        pan: 0.0,
        grit: 0.0,
        ring: 0.0,
        attack: 0.004,
        sweep: 1.0,
        soft: 0.0,
        crackle: 0.0,
    };
}

/// What the ground under a foot is, as far as touch goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Stone,
    Sand,
    Dirt,
    Gravel,
    Grass,
    Wood,
    Water,
    Metal,
}

impl Surface {
    pub const ALL: [Surface; 8] = [
        Surface::Stone,
        Surface::Sand,
        Surface::Dirt,
        Surface::Gravel,
        Surface::Grass,
        Surface::Wood,
        Surface::Water,
        Surface::Metal,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Surface::Stone => "stone",
            Surface::Sand => "sand",
            Surface::Dirt => "dirt",
            Surface::Gravel => "gravel",
            Surface::Grass => "grass",
            Surface::Wood => "wood",
            Surface::Water => "water",
            Surface::Metal => "metal",
        }
    }
    pub fn from_key(k: &str) -> Option<Surface> {
        Surface::ALL.into_iter().find(|s| s.key().eq_ignore_ascii_case(k.trim()))
    }
}

/// The feel of each ground id: the game's sound attribute ids
/// (`SNDATR_INFO::mId`, see `sor_machine::haptics`), 0-15. Found by
/// walking the player through every area headless (Dec 13 2026): 0 is
/// the stone of the cell and most buildings, 1 the arena sand. The rest
/// follow the colour of the game's own dust puff per id (2 dark brown =
/// dirt, 13 grey = gravel; 5 and 6 raise no dust = water) and where they
/// occur (4 in the Germanic camp's forest, 7 and 8 outdoors and in
/// villas); those are best guesses and can be changed in controller.ini
/// (`footstep_surfaces`).
pub const SURFACES: [Surface; 16] = [
    Surface::Stone,  // 0
    Surface::Sand,   // 1
    Surface::Dirt,   // 2
    Surface::Stone,  // 3
    Surface::Grass,  // 4
    Surface::Water,  // 5
    Surface::Water,  // 6
    Surface::Grass,  // 7
    Surface::Wood,   // 8
    Surface::Stone,  // 9
    Surface::Stone,  // 10
    Surface::Stone,  // 11
    Surface::Wood,   // 12
    Surface::Gravel, // 13
    Surface::Stone,  // 14
    Surface::Stone,  // 15
];

/// The surface for ground id `id` under `table`; unknown ids feel like
/// stone.
pub fn surface(table: &[Surface; 16], id: u8) -> Surface {
    table.get(id as usize).copied().unwrap_or(Surface::Stone)
}

/// The voice-coil cue for one step on `s`. `amp` 0..1, `pan` -1..1.
pub fn step_cue(s: Surface, amp: f32, pan: f32) -> Cue {
    let b = Cue { amp, pan, ..Cue::BASE };
    match s {
        // A short, dry heel knock.
        Surface::Stone => Cue { freq: 95.0, len: 0.06, grit: 0.15, sweep: 0.7, ..b },
        // A soft, deep crunch that sinks in.
        Surface::Sand => Cue { freq: 55.0, len: 0.16, grit: 0.75, soft: 0.85, attack: 0.012, sweep: 0.8, ..b },
        // Packed earth: a dull thud with a little grit.
        Surface::Dirt => Cue { freq: 65.0, len: 0.1, grit: 0.4, soft: 0.6, sweep: 0.7, ..b },
        // Loose stones: a crunch full of small clicks.
        Surface::Gravel => Cue { freq: 75.0, len: 0.12, grit: 0.45, soft: 0.4, crackle: 160.0, sweep: 0.8, ..b },
        // Grass and leaves: a light rustle with crackling twigs.
        Surface::Grass => Cue { freq: 80.0, amp: amp * 0.8, len: 0.18, grit: 0.55, soft: 0.3, attack: 0.008, crackle: 90.0, ..b },
        // Hollow boards: a knock with a wooden ring.
        Surface::Wood => Cue { freq: 120.0, len: 0.09, grit: 0.1, ring: 260.0, sweep: 0.85, ..b },
        // A splash: swells in, slushy, pitch falling away.
        Surface::Water => Cue { freq: 70.0, len: 0.26, grit: 0.6, soft: 0.7, attack: 0.03, sweep: 0.5, ..b },
        // Grating or armour plates: a bright clank.
        Surface::Metal => Cue { freq: 140.0, len: 0.1, grit: 0.1, ring: 520.0, ..b },
    }
}

/// How hard a motor tap stands in for a step on `s` (pads without HD
/// haptics), before the strength setting.
fn step_tap(s: Surface) -> f32 {
    match s {
        Surface::Stone | Surface::Metal | Surface::Wood => 0.35,
        Surface::Dirt | Surface::Gravel => 0.3,
        Surface::Sand | Surface::Grass => 0.22,
        Surface::Water => 0.4,
    }
}

/// A kick in progress on one trigger.
#[derive(Debug, Clone, Copy, Default)]
struct Kick {
    ticks: u8,
    amp: f32,
    /// The first ticks push back hard (the "recoil"); the rest shudder.
    push: u8,
}

/// Ticks of a kick spent pushing back before it shudders.
const PUSH_TICKS: u8 = 3;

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
    /// Footsteps since the last frame (ground id, the game's effect type).
    steps: Vec<(u8, u8)>,
    /// Ground ids already reported in the log.
    seen_ground: u32,
    /// The next step's side (feet alternate).
    step_right: bool,
    /// The motor tap of the last step, fading.
    tap: f32,
}

impl Mixer {
    pub fn new() -> Mixer {
        Mixer { weapon: Weapon { bare: true, class: 255, id: 255, left: false, power: 0 }, ..Mixer::default() }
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
        if let Kind::Footstep(id) = e.kind {
            // Steps carry the weapon in hand, so trigger resistance follows
            // a weapon picked up or thrown away without waiting for a hit.
            self.weapon = e.weapon;
            if id < 32 && self.seen_ground & (1 << id) == 0 {
                self.seen_ground |= 1 << id;
                println!("reforged: haptics: ground id {id}");
            }
            if self.steps.len() < 4 {
                self.steps.push((id, e.size));
            }
            return;
        }
        if !e.weapon.bare && !self.seen_classes.contains(&e.weapon.class) {
            self.seen_classes.push(e.weapon.class);
            println!(
                "reforged: haptics: weapon class {} (weapon id {}, power {})",
                e.weapon.class, e.weapon.id, e.weapon.power
            );
        }
        if matches!(e.kind, Kind::Hit) {
            self.weapon = e.weapon;
        }
        let size = e.size as f32 / 7.0;
        let attack = attack_trigger(map);
        let guard = trigger_with(map, Role::Guard).unwrap_or(Button::LeftTrigger2);
        let mut kick = |b: Button, amp: f32, ticks: u8, push: u8| {
            let k = if b == Button::LeftTrigger2 { &mut self.kick_l } else { &mut self.kick_r };
            if amp >= k.amp || k.ticks == 0 {
                *k = Kick { ticks: ticks + push, amp: amp.clamp(0.0, 1.0), push };
            }
        };
        // Heavier weapons recoil longer.
        let heavy = if e.weapon.bare { 0.0 } else { weapon_weight(&e.weapon) };
        let push = PUSH_TICKS + (heavy * 2.0).round() as u8;
        match e.kind {
            // The hit lands: the attack trigger shoves back, then shudders.
            Kind::Hit => kick(attack, 0.5 + 0.5 * size, 5, push),
            // A block: the guard trigger is knocked back.
            Kind::Block => kick(guard, 0.6 + 0.4 * size, 4, PUSH_TICKS),
            Kind::Hurt => {
                kick(Button::LeftTrigger2, 0.25 + 0.35 * size, 4, 0);
                kick(Button::RightTrigger2, 0.25 + 0.35 * size, 4, 0);
            }
            Kind::Pierce => kick(Button::LeftTrigger2, 0.5 + 0.5 * size, 6, 1),
            Kind::World | Kind::Other(_) | Kind::Footstep(_) => {}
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
        // (strength now, pushing back?)
        let step = |k: &mut Kick| {
            let a = if k.ticks > 0 { k.amp } else { 0.0 };
            let pushing = k.push > 0 && k.ticks > 0;
            k.push = k.push.saturating_sub(1);
            k.ticks = k.ticks.saturating_sub(1);
            if !pushing && k.ticks > 0 {
                // The shudder dies away.
                k.amp *= 0.75;
            }
            if k.ticks == 0 {
                k.amp = 0.0;
                k.push = 0;
            }
            (a, pushing)
        };
        let (kl, kr) = (step(&mut self.kick_l), step(&mut self.kick_r));
        if s.impulse_triggers && !paused {
            f.left_trigger = (kl.0 * s.trigger_strength).min(1.0);
            f.right_trigger = (kr.0 * s.trigger_strength).min(1.0);
        }
        if s.adaptive_triggers && !paused && s.trigger_strength > 0.0 {
            f.l2 = self.trigger(Button::LeftTrigger2, map, kl, s.trigger_strength);
            f.r2 = self.trigger(Button::RightTrigger2, map, kr, s.trigger_strength);
        }
        // Footsteps.
        let steps = std::mem::take(&mut self.steps);
        self.tap *= 0.5;
        if self.tap < 0.02 {
            self.tap = 0.0;
        }
        if s.footsteps && !paused && s.footstep_strength > 0.0 {
            for (id, ty) in steps {
                let surf = surface(&s.surfaces, id);
                // Running and sprinting steps land harder.
                let amp = s.footstep_strength.clamp(0.0, 1.0) * (0.6 + 0.13 * ty.min(3) as f32);
                self.step_right = !self.step_right;
                let pan = if self.step_right { 0.7 } else { -0.7 };
                if self.cues.len() < 16 {
                    self.cues.push(step_cue(surf, amp.min(1.0), pan));
                }
                self.tap = self.tap.max(step_tap(surf) * amp);
            }
            f.step = self.tap;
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
    fn trigger(&self, b: Button, map: &PadMap, kick: (f32, bool), strength: f32) -> Trigger {
        let lvl = |x: f32| (1.0 + (x * strength).clamp(0.0, 1.0) * 7.0).round() as u8;
        let (kick, pushing) = kick;
        if pushing {
            // Full-travel resistance switched on at once: the motor shoves
            // the trigger back against the finger.
            return Trigger::Feedback { start: 0, strength: lvl(kick.max(0.8)) };
        }
        if kick > 0.0 {
            return Trigger::Vibrate { start: 0, amplitude: lvl(kick), freq: 30 };
        }
        match role(map, b) {
            Role::MainAttack | Role::SubAttack => {
                if self.weapon.bare {
                    Trigger::Feedback { start: 3, strength: lvl(0.25) }
                } else {
                    // Heavier weapons: stiffer, and the break comes later.
                    let w = weapon_weight(&self.weapon);
                    let end = if w > 0.6 { 7 } else { 6 };
                    Trigger::Weapon { start: 3, end, strength: lvl(0.2 + 0.8 * w) }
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

/// How heavy a weapon feels on the trigger, 0..1, from its power in the
/// game's weapon table (100 light blades .. 400 the heaviest); weapons
/// without a power get a middle weight.
pub fn weapon_weight(w: &Weapon) -> f32 {
    if w.power == 0 {
        return 0.5;
    }
    ((w.power as f32 - 80.0) / 320.0).clamp(0.1, 1.0)
}

/// The HD haptics cue for an event.
pub fn cue(e: &Event) -> Option<Cue> {
    let s = 0.35 + 0.65 * e.size as f32 / 7.0;
    let pan = if e.weapon.left { -0.6 } else { 0.6 };
    // Each weapon class gets its own pitch so swords, clubs and spears
    // feel different (stable for a class, spread over 70-150 Hz).
    let tone = 70.0 + (e.weapon.class as f32 * 37.0) % 80.0;
    Some(match e.kind {
        Kind::Hit if e.weapon.bare => Cue { freq: 60.0, amp: s, len: 0.09, pan, grit: 0.1, sweep: 0.7, ..Cue::BASE },
        Kind::Hit => Cue { freq: tone, amp: s, len: 0.12, pan, grit: 0.35, sweep: 0.6, ..Cue::BASE },
        Kind::Block => Cue { freq: 140.0, amp: 0.8 * s + 0.2, len: 0.14, pan: -0.5, grit: 0.1, ring: 320.0, ..Cue::BASE },
        Kind::Hurt => Cue { freq: 48.0, amp: s, len: 0.22, grit: 0.2, soft: 0.5, sweep: 0.6, ..Cue::BASE },
        Kind::Pierce => Cue { freq: 170.0, amp: s, len: 0.16, grit: 0.5, sweep: 0.5, ..Cue::BASE },
        Kind::World => Cue { freq: 38.0, amp: 0.6 * s, len: 0.4, grit: 0.6, soft: 0.8, ..Cue::BASE },
        Kind::Other(_) | Kind::Footstep(_) => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pad::presets::Preset;

    fn ev(kind: Kind, size: u8, bare: bool) -> Event {
        Event { pad: 0, kind, size, weapon: Weapon { bare, class: 3, id: 9, left: false, power: 250 } }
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
        assert!(matches!(f.r2, Trigger::Feedback { start: 0, .. }), "pushes back first");
        assert!(f.right_trigger > 0.5, "impulse trigger too");
        for _ in 0..4 {
            m.frame(&s, &fps, false);
        }
        assert!(matches!(m.frame(&s, &fps, false).r2, Trigger::Vibrate { .. }), "then shudders");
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
        assert!(matches!(m.frame(&s, &rem, false).l2, Trigger::Feedback { start: 0, .. }));
        // Paused: nothing on the triggers.
        let f = m.frame(&s, &fps, true);
        assert_eq!((f.l2, f.r2, f.left_trigger), (Trigger::Off, Trigger::Off, 0.0));
    }

    #[test]
    fn original_layout_kicks_r2_on_hits() {
        let mut m = Mixer::new();
        let s = HapticSettings::default();
        m.event(&ev(Kind::Hit, 3, false), &PadMap::default());
        assert!(matches!(m.frame(&s, &PadMap::default(), false).r2, Trigger::Feedback { start: 0, .. }));
        assert_eq!(m.take_cues().len(), 1);
        assert!(m.take_cues().is_empty());
    }

    #[test]
    fn footsteps_alternate_and_follow_the_ground() {
        let mut m = Mixer::new();
        let s = HapticSettings::default();
        let map = PadMap::default();
        m.event(&ev(Kind::Footstep(1), 0, true), &map);
        let f = m.frame(&s, &map, false);
        assert!(f.step > 0.0, "a tap for pads without voice coils");
        let a = m.take_cues();
        m.event(&ev(Kind::Footstep(6), 0, true), &map);
        m.frame(&s, &map, false);
        let b = m.take_cues();
        assert_eq!((a.len(), b.len()), (1, 1));
        assert!(a[0].pan * b[0].pan < 0.0, "left, right");
        assert_ne!(a[0], b[0]);
        assert!(b[0].len > a[0].len, "a splash lasts");
        // Not the trigger: footsteps never kick.
        assert_eq!(m.frame(&s, &map, false).r2, Trigger::Off);
        // Off: nothing.
        let off = HapticSettings { footsteps: false, ..s };
        m.event(&ev(Kind::Footstep(1), 0, true), &map);
        assert_eq!(m.frame(&off, &map, false).step, 0.0);
        assert!(m.take_cues().is_empty());
        // Paused: nothing either.
        m.event(&ev(Kind::Footstep(1), 0, true), &map);
        m.frame(&s, &map, true);
        assert!(m.take_cues().is_empty());
    }

    #[test]
    fn every_surface_has_its_own_feel() {
        let all = Surface::ALL;
        for s in all {
            assert_eq!(Surface::from_key(s.key()), Some(s));
        }
        assert_eq!(surface(&SURFACES, 0), Surface::Stone);
        assert_eq!(surface(&SURFACES, 1), Surface::Sand);
        assert_eq!(surface(&SURFACES, 200), Surface::Stone);
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert_ne!(step_cue(*a, 1.0, 0.0), step_cue(*b, 1.0, 0.0), "{a:?} vs {b:?}");
            }
        }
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
