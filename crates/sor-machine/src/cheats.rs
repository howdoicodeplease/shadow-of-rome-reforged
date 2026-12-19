//! Cheats on the game side: the game's own six (its "Secrets of Rome"
//! cheats) and a few PC ones.
//!
//! # The game's own cheats
//!
//! The retail game unlocks six cheats with event ranks and switches them
//! in Secrets of Rome (`classOMAKE_TASK::move_main_cheat`, 0x3f98f0, rows
//! in `CHEAT_TBL` at 0x494bb0). Switching one only sets a bit of the
//! game's flag word `classGAME::mFlag[0]` (Global + 0x364 = 0x4be564), and
//! the game code reads those bits directly:
//!
//! | flag | bit | what reads it | cheat |
//! |---|---|---|---|
//! | 6 | 0x040 | `classEMNPC_CORE::core_move` (life gauge over the locked-on enemy) | opponent vitality gauge |
//! | 7 | 0x080 | `Wep_break_able_check`, `classWEAPON::life_set` | unbreakable weapons |
//! | 8 | 0x100 | `com_damage_life_set`: any hit kills (player too) | instant kills |
//! | 9 | 0x200 | enemy / object model attr 0x200 (not drawn) | invisible opponents |
//! | 10 | 0x400 | `attack_result_check` answers 2, guards skipped | juggernaut |
//! | 11 | 0x800 | `Pl_life_set` returns at once (no damage) | demi-god |
//!
//! Here the host's switches are the authority: before every game tick the
//! six bits are set to what the host wants. When the game's own Secrets of
//! Rome screen changes them, the new bits are taken as the host's (and
//! [`CheatState::adopted`] tells the host, which saves them), so both
//! screens always agree. With every switch off and the bits clear, the
//! hook writes nothing: the game runs exactly as without it.
//!
//! # PC cheats
//!
//! * Vampire: damage dealt to an enemy heals the players by a share of it.
//! * Crowd always roaring: the arena crowd meter (`classAUDIENCE` at
//!   0x4fe920, meter +0xc98, max +0xc9c, state +0xc54) is filled before each
//!   `classAUDIENCE::move` while the crowd is still building up (state 0).
//!
//! The host's other PC cheats (one-hit kills, double enemies, armour
//! colours, game speed) reuse `crate::debug`, `crate::enemies` and
//! `crate::coop_look`.

use std::sync::{Arc, Mutex};

use crate::hooks::{Call, CallHook, HookCx};

/// `classGAME::mFlag[0]` (Global + 0x364).
pub const FLAG_WORD: u32 = 0x004b_e564;
/// The game's six cheat bits (flags 6..=11).
pub const GAME_BITS: u32 = 0x0fc0;

/// `classTASK::manager`: once per game tick.
const TICK: u32 = 0x0012_e230;
/// `classOMAKE_TASK::move_main_cheat`: the Secrets of Rome cheat screen.
const OMAKE_CHEAT: u32 = 0x003f_98f0;
/// `com_damage_life_set(this, damage)`.
const COM_DAMAGE_LIFE_SET: u32 = 0x001b_8bc0;
/// `classAUDIENCE::move` (`crate::AUDIENCE_MOVE`).
const AUDIENCE_MOVE: u32 = crate::AUDIENCE_MOVE;

const AUDIENCE: u32 = 0x004f_e920;
const AUD_STATE: u32 = AUDIENCE + 0xc54;
const AUD_METER: u32 = AUDIENCE + 0xc98;
const AUD_MAX: u32 = AUDIENCE + 0xc9c;

/// classCHARACTER / classPLAYER.
const CHR_TYPE: u32 = 0x1;
const LIFE_MAX: u32 = 0x380;
const LIFE: u32 = 0x382;

/// Share of the damage dealt that Vampire gives back, percent.
pub const VAMPIRE_PERCENT: i32 = 30;

/// One of the game's own cheats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameCheat {
    /// The game's flag number (bit in [`FLAG_WORD`]).
    pub flag: u8,
}

impl GameCheat {
    pub const fn bit(self) -> u32 {
        1 << self.flag
    }
}

pub const VITALITY_GAUGE: GameCheat = GameCheat { flag: 6 };
pub const UNBREAKABLE: GameCheat = GameCheat { flag: 7 };
pub const INSTANT_KILLS: GameCheat = GameCheat { flag: 8 };
pub const INVISIBLE: GameCheat = GameCheat { flag: 9 };
pub const JUGGERNAUT: GameCheat = GameCheat { flag: 10 };
pub const DEMI_GOD: GameCheat = GameCheat { flag: 11 };

/// What the host wants. Shared with the host by [`Handle`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheatState {
    /// The game's cheat bits wanted (inside [`GAME_BITS`]).
    pub game: u32,
    /// Hits on enemies heal the players.
    pub vampire: bool,
    /// The arena crowd meter stays full.
    pub crowd: bool,
    /// The game's Secrets of Rome screen set its cheats to these bits (the
    /// host takes it, saves it and clears it).
    pub adopted: Option<u32>,
    /// Counts for logs and tests.
    pub healed: u64,
    pub filled: u64,
}

impl CheatState {
    /// Nothing the hook would change.
    pub fn idle(&self) -> bool {
        self.game == 0 && !self.vampire && !self.crowd
    }
}

pub type Handle = Arc<Mutex<CheatState>>;

pub fn lock(h: &Handle) -> std::sync::MutexGuard<'_, CheatState> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

struct CheatHook {
    st: Handle,
    /// The flag bits as the Secrets of Rome screen found them this call.
    omake_before: Option<u32>,
}

impl CallHook for CheatHook {
    fn name(&self) -> &str {
        "cheats"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![TICK, OMAKE_CHEAT, COM_DAMAGE_LIFE_SET, AUDIENCE_MOVE]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let arg = |i: usize| call.int.get(i).copied().unwrap_or(0);
        match call.addr {
            TICK => {
                let want = lock(&self.st).game & GAME_BITS;
                let g = cx.guest();
                let cur = g.read_u32(FLAG_WORD);
                let new = (cur & !GAME_BITS) | want;
                if new != cur {
                    g.write_u32(FLAG_WORD, new);
                }
            }
            OMAKE_CHEAT => {
                self.omake_before = Some(cx.guest().read_u32(FLAG_WORD) & GAME_BITS);
            }
            COM_DAMAGE_LIFE_SET => {
                let mut s = lock(&self.st);
                if !s.vampire {
                    return;
                }
                let this = arg(0) as u32;
                let dmg = arg(1) as i32;
                let g = cx.guest();
                // Enemies only (mChr_type 0 is a player).
                if dmg <= 0 || this == 0 || g.read_u8(this.wrapping_add(CHR_TYPE)) == 0 {
                    return;
                }
                if (g.read_u16(this.wrapping_add(LIFE)) as i16) < 0 {
                    return;
                }
                let heal = (dmg.min(10_000) * VAMPIRE_PERCENT / 100).max(1);
                for pl in crate::coop::real_players(g) {
                    if pl == 0 {
                        continue;
                    }
                    let life = g.read_u16(pl + LIFE) as i16 as i32;
                    let max = g.read_u16(pl + LIFE_MAX) as i16 as i32;
                    if life <= 0 || max <= 0 || life >= max {
                        continue;
                    }
                    g.write_u16(pl + LIFE, (life + heal).min(max) as i16 as u16);
                    s.healed += 1;
                }
            }
            AUDIENCE_MOVE => {
                let mut s = lock(&self.st);
                if !s.crowd {
                    return;
                }
                let g = cx.guest();
                let max = g.read_u32(AUD_MAX) as i32;
                if g.read_u8(AUD_STATE) == 0 && (1..=1_000_000).contains(&max) && (g.read_u32(AUD_METER) as i32) < max {
                    g.write_u32(AUD_METER, max as u32);
                    s.filled += 1;
                }
            }
            _ => {}
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr != OMAKE_CHEAT {
            return;
        }
        let Some(before) = self.omake_before.take() else { return };
        let now = cx.guest().read_u32(FLAG_WORD) & GAME_BITS;
        if now != before {
            let mut s = lock(&self.st);
            s.game = now;
            s.adopted = Some(now);
        }
    }

    // Online both PCs must run the same game: the switches travel with
    // the hook's state.
    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        let s = lock(&self.st);
        w.u32(s.game);
        w.bool(s.vampire);
        w.bool(s.crowd);
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        let (game, vampire, crowd) = (r.u32()?, r.bool()?, r.bool()?);
        let mut s = lock(&self.st);
        s.game = game & GAME_BITS;
        s.vampire = vampire;
        s.crowd = crowd;
        Ok(())
    }
}

/// Adds the cheats hook; everything starts off.
pub fn install(m: &mut crate::Machine) -> Handle {
    let st: Handle = Default::default();
    m.hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()))
        .add(Box::new(CheatHook { st: st.clone(), omake_before: None }));
    st
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_cheats_are_the_six_flag_bits() {
        let all = [VITALITY_GAUGE, UNBREAKABLE, INSTANT_KILLS, INVISIBLE, JUGGERNAUT, DEMI_GOD];
        assert_eq!(all.iter().fold(0, |a, c| a | c.bit()), GAME_BITS);
        assert_eq!(DEMI_GOD.bit(), 0x800);
        assert_eq!(INSTANT_KILLS.bit(), 0x100);
    }
}
