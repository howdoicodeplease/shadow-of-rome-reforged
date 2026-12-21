//! Haptic events: a read-only window on the game's own vibration calls,
//! for PC haptics (DualSense adaptive triggers and voice-coil haptics,
//! Xbox impulse triggers).
//!
//! The game rumbles its pad through `classVIBRATION::set_common_vib`
//! (0x1d9650, `(this, pad_no, vib_type, vib_size)`), which picks a row of
//! the motor table at 0x437f80 by type and size. The type says what
//! happened, so it is a better source for modern haptics than the two
//! motor values alone:
//!
//! | type | callers | meaning |
//! |---|---|---|
//! | 0, 3 | `Pl_attack_result_check` | the player's attack landed (size = `mCom_attack_vib_level`) |
//! | 1 | `Pl_move_guard_reaction`, `pl03_move_guard_*` | the player blocked a hit |
//! | 2 | `Pl_damage_result_check`, grabs, `ctrl34` | the player was hurt or held (size 1-7) |
//! | 4 | spear spit, thrusts, maul, `em22` dash | a piercing / crushing hit on the player |
//! | 5 | gates, falling weapons, `om00`/`om03`/`om04`/`om06` | the world: gates, falls, impacts |
//!
//! Footsteps come from the motion sound sequence: when a foot lands,
//! `classCHARACTER::snd_seq_call_main` (0x1b4650, `(this, seq)`) asks the
//! sound attribute map under the foot (`Get_sndatr_id` 0x3ac2d0) what the
//! ground is and passes that id to `Set_foot_efc` (0x1ce450, `(pos,
//! sndatr_id, efc_type)`) for the dust puff. The hook notes when the
//! character in `snd_seq_call_main` is the player and reports each
//! `Set_foot_efc` inside it as a [`Kind::Footstep`] with the ground id.
//!
//! [`HapticsHook`] only reads: it never writes guest memory, never answers
//! a call and never changes arguments, so the game runs exactly as without
//! it. Besides the call itself it reads the player's weapon (the pointer at
//! 0x4e6e60, `classPLAYER::mpWeapon` at +0x51c, the weapon's `mRes_id` at
//! +9 and the player's `mWep_motion_id_wep_rh` weapon class at +0x4e3) so
//! haptics can be textured per weapon.

use std::sync::{Arc, Mutex};

use crate::hooks::{Call, CallHook, HookCx};

/// `classVIBRATION::set_common_vib`.
pub const SET_COMMON_VIB: u32 = 0x1d9650;
/// `classCHARACTER::snd_seq_call_main(this, seq)`.
pub const SND_SEQ_CALL_MAIN: u32 = 0x1b4650;
/// `Set_foot_efc(pos, sndatr_id, efc_type)`.
pub const SET_FOOT_EFC: u32 = 0x1ce450;
/// The player (`classPLAYER *`).
const PLAYER_PTR: u32 = 0x4e6e60;
/// `classPLAYER::mpWeapon[2]` (right hand, left hand).
const PL_WEAPON: u32 = 0x51c;
/// `classCHARACTER::mWep_motion_id_wep_rh`: the motion set of the weapon in
/// the right hand, which groups weapons by kind.
const PL_WEP_CLASS: u32 = 0x4e3;
/// `classCHARACTER::mCom_attack_mode` (0 bare hands, 1 right, 2 left).
const PL_ATTACK_MODE: u32 = 0x63c;
/// `classWORK_CORE::mRes_id`.
const RES_ID: u32 = 9;
/// `classWEAPON::mId`: the row of the weapon table.
const WEP_ID: u32 = 2;
/// The weapon table (`WEP_DATA_TBL`, 0x28 a row) and its `mPower` (i16):
/// 100 for light blades up to 400 for the heaviest, so it stands in for
/// weight on the triggers.
const WEP_TBL: u32 = 0x451fc0;
const WEP_POWER: u32 = 2;

/// What a vibration call was about (its `vib_type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The player's attack landed (types 0 and 3).
    Hit,
    /// The player blocked (type 1).
    Block,
    /// The player was hurt or grabbed (type 2).
    Hurt,
    /// A piercing or crushing hit on the player (type 4).
    Pierce,
    /// The world: gates, falling objects (type 5).
    World,
    /// Any other type.
    Other(u8),
    /// The player's foot landed on ground with this sound attribute id
    /// (`SNDATR_INFO::mId`, 255 = none); `size` is the game's foot effect
    /// type (0 walk, 1-3 by the player's status).
    Footstep(u8),
}

impl Kind {
    pub fn from_type(t: u8) -> Kind {
        match t {
            0 | 3 => Kind::Hit,
            1 => Kind::Block,
            2 => Kind::Hurt,
            4 => Kind::Pierce,
            5 => Kind::World,
            t => Kind::Other(t),
        }
    }
}

/// One vibration call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    pub pad: u8,
    pub kind: Kind,
    /// The game's strength, 0-7.
    pub size: u8,
    /// The weapon in use when it happened.
    pub weapon: Weapon,
}

/// The player's weapon, as far as haptics care.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Weapon {
    /// No weapon in the hand the attack used (bare hands).
    pub bare: bool,
    /// The game's weapon class (motion set), 255 when unknown.
    pub class: u8,
    /// The weapon's resource id, 255 when none.
    pub id: u8,
    /// The left hand did it (for left / right haptics).
    pub left: bool,
    /// The weapon's power from the game's weapon table (0 when none).
    pub power: u16,
}

/// Events the game raised, waiting for the host.
pub type Queue = Arc<Mutex<Vec<Event>>>;

/// The read-only hook (see the module docs).
pub struct HapticsHook {
    queue: Queue,
    /// For each `snd_seq_call_main` running: the player it is for (their
    /// pad, `classCHARACTER::mPad_no`), `None` for anyone else.
    seq_stack: Vec<Option<u8>>,
}

impl HapticsHook {
    pub fn new(queue: Queue) -> Self {
        Self { queue, seq_stack: Vec::new() }
    }

    fn push(&self, ev: Event) {
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        // The host takes them every frame; cap the queue if it does not.
        if q.len() < 64 {
            q.push(ev);
        }
    }
}

/// Installs the hook in `m`; events arrive in the returned queue.
pub fn install(m: &mut crate::Machine) -> Queue {
    let q: Queue = Arc::default();
    let set = m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(HapticsHook::new(q.clone())));
    q
}

/// The player's weapon now (reads only).
pub fn weapon(g: &mut dyn sor_sim::guest::Guest) -> Weapon {
    let pl = g.read_u32(PLAYER_PTR);
    if pl == 0 || pl >= 0x0200_0000 {
        return Weapon { bare: true, class: 255, id: 255, left: false, power: 0 };
    }
    let mode = g.read_u8(pl + PL_ATTACK_MODE);
    let left = mode == 2;
    let wep = g.read_u32(pl + PL_WEAPON + if left { 4 } else { 0 });
    let valid = wep != 0 && wep < 0x0200_0000;
    let power = if valid {
        let row = g.read_u8(wep + WEP_ID) as u32;
        if row < 64 { (g.read_u16(WEP_TBL + row * 0x28 + WEP_POWER) as i16).max(0) as u16 } else { 0 }
    } else {
        0
    };
    Weapon {
        power,
        bare: mode == 0 || !valid,
        class: g.read_u8(pl + PL_WEP_CLASS),
        id: if valid { g.read_u8(wep + RES_ID) } else { 255 },
        left,
    }
}

/// Player `seat`'s health (0 = player 1), 0..1, read straight from guest
/// RAM (for the DualSense lightbar). `None` outside play.
pub fn player_health(m: &crate::Machine, seat: usize) -> Option<f32> {
    let ram = &m.ram.main;
    let rd = |a: u32, n: usize| -> Option<&[u8]> {
        let a = (a & 0x01ff_ffff) as usize;
        ram.get(a..a + n)
    };
    let p = rd(PLAYER_PTR + 4 * seat.min(3) as u32, 4)?;
    let pl = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
    if pl == 0 || pl >= 0x0200_0000 {
        return None;
    }
    let l = rd(pl + 0x380, 4)?;
    let max = i16::from_le_bytes([l[0], l[1]]);
    let life = i16::from_le_bytes([l[2], l[3]]);
    (max > 0).then(|| (life.max(0) as f32 / max as f32).min(1.0))
}

impl CallHook for HapticsHook {
    fn name(&self) -> &str {
        "haptics"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![SET_COMMON_VIB, SND_SEQ_CALL_MAIN, SET_FOOT_EFC]
    }

    fn after(&mut self, _cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr == SND_SEQ_CALL_MAIN {
            self.seq_stack.pop();
        }
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let arg = |i: usize| call.int.get(i).copied().unwrap_or(0);
        if call.addr == SND_SEQ_CALL_MAIN {
            // Co-op: any player's step, tagged with that player's pad (in
            // a co-op player's own calls slot 0 holds them, so the slots
            // are read as they really are).
            let this = arg(0) as u32;
            let g = cx.guest();
            let players = crate::coop::real_players(g);
            let pad = (this != 0 && players.contains(&this)).then(|| g.read_u8(this + crate::coop::PAD_NO));
            // Never let a lost `after` grow this without end.
            if self.seq_stack.len() > 8 {
                self.seq_stack.clear();
            }
            self.seq_stack.push(pad);
            return;
        }
        if call.addr == SET_FOOT_EFC {
            if let Some(&Some(pad)) = self.seq_stack.last() {
                let weapon = weapon(cx.guest());
                let ev = Event { pad, kind: Kind::Footstep(arg(1) as u8), size: (arg(2) as u8).min(7), weapon };
                self.push(ev);
            }
            return;
        }
        let (pad, ty, size) = (arg(1) as u8, arg(2) as u8, arg(3) as u8 as i8);
        // The game ignores these too (it returns -1 without rumbling).
        if ty > 6 || size < 0 {
            return;
        }
        let weapon = weapon(cx.guest());
        let ev = Event { pad, kind: Kind::from_type(ty), size: (size as u8).min(7), weapon };
        self.push(ev);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_follow_the_callers() {
        assert_eq!(Kind::from_type(0), Kind::Hit);
        assert_eq!(Kind::from_type(3), Kind::Hit);
        assert_eq!(Kind::from_type(1), Kind::Block);
        assert_eq!(Kind::from_type(2), Kind::Hurt);
        assert_eq!(Kind::from_type(4), Kind::Pierce);
        assert_eq!(Kind::from_type(5), Kind::World);
        assert_eq!(Kind::from_type(6), Kind::Other(6));
    }
}
