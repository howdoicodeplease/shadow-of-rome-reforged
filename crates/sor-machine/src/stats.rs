//! Lifetime stats for achievements (F1 > Extras): read-only hooks that
//! count what happens in play. Nothing is written to the game and no call
//! is changed, so the game runs exactly as without them. The host takes
//! the counts with [`Handle::take`] and keeps the totals.
//!
//! | Count | Where |
//! |---|---|
//! | Enemies defeated | `Emnpc_dead` (0x24d0e0), once per enemy while it lies down (`mRno2` < 10; 10-12 = fading, then freed) |
//! | Birds | `classSALVO_CHECK::bird_kill_counter_up` (0x3af520) |
//! | Salvos | `cheer_cnt_add` (0x1fc6a0) positive counts, after difficulty scaling |
//! | Damage taken / dealt | `Pl_life_set` (0x159420) negative changes / `com_damage_life_set` (0x1b8bc0) on enemies |
//! | Food eaten | `use_food` (0x1dd610) |
//! | Missions finished | `classRESULT_TASK::task_init` (0x3dd7f0) |
//! | Game overs | `game_over_fade_set` (0x1412f0) |

use std::sync::{Arc, Mutex};

use crate::hooks::{Call, CallHook, HookCx};

const EMNPC_DEAD: u32 = 0x24d0e0;
const BIRD: u32 = 0x3af520;
const CHEER_CNT_ADD: u32 = 0x1fc6a0;
const PL_LIFE_SET: u32 = 0x159420;
const COM_DAMAGE_LIFE_SET: u32 = 0x1b8bc0;
const USE_FOOD: u32 = 0x1dd610;
const RESULT_TASK_INIT: u32 = 0x3dd7f0;
const GAME_OVER: u32 = 0x1412f0;
/// `classEMNPC_CORE::mRno2`: the death's step (below 10 lying, 10-12 fading).
const EM_RNO2: u32 = 0x16;

/// Counts since the host last took them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub kills: u64,
    pub birds: u64,
    pub salvos: u64,
    pub damage_taken: u64,
    pub damage_dealt: u64,
    pub food: u64,
    pub missions: u64,
    pub game_overs: u64,
}

#[derive(Clone, Default)]
pub struct Handle(Arc<Mutex<Counts>>);

impl Handle {
    /// The counts so far, reset to zero.
    pub fn take(&self) -> Counts {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }
    fn with(&self, f: impl FnOnce(&mut Counts)) {
        f(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()));
    }
}

pub fn install(m: &mut crate::Machine, shared: Handle) {
    let set = m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(Stats { shared, down: Default::default() }));
}

struct Stats {
    shared: Handle,
    /// Enemies counted and still lying down.
    down: std::collections::HashSet<u32>,
}

impl CallHook for Stats {
    fn name(&self) -> &str {
        "stats"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![EMNPC_DEAD, BIRD, CHEER_CNT_ADD, PL_LIFE_SET, COM_DAMAGE_LIFE_SET, USE_FOOD, RESULT_TASK_INIT, GAME_OVER]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let arg = |i: usize| call.int.get(i).copied().unwrap_or(0);
        match call.addr {
            EMNPC_DEAD => {
                // Runs every frame while an enemy is down: steps below 10
                // lie there, 10-12 fade out (then the enemy is freed). Each
                // enemy counts once, the first time it is seen down.
                let em = arg(0) as u32;
                if em == 0 {
                    return;
                }
                let r = cx.guest().read_u8(em.wrapping_add(EM_RNO2));
                if r >= 10 {
                    self.down.remove(&em);
                } else if self.down.insert(em) {
                    self.shared.with(|c| c.kills += 1);
                }
            }
            BIRD => self.shared.with(|c| c.birds += 1),
            CHEER_CNT_ADD => {
                let n = arg(2) as i32;
                if n > 0 {
                    self.shared.with(|c| c.salvos += n as u64);
                }
            }
            PL_LIFE_SET => {
                let (life, flag) = (arg(1) as i32, arg(2) as i32);
                if flag >= 0 && life < 0 {
                    self.shared.with(|c| c.damage_taken += life.unsigned_abs() as u64);
                }
            }
            COM_DAMAGE_LIFE_SET => {
                let this = arg(0) as u32;
                let dmg = arg(1) as i32;
                // classCHARACTER::mChr_type (+1): 0 is the player.
                if dmg > 0 && cx.guest().read_u8(this.wrapping_add(1)) != 0 {
                    self.shared.with(|c| c.damage_dealt += dmg as u64);
                }
            }
            USE_FOOD => self.shared.with(|c| c.food += 1),
            RESULT_TASK_INIT => self.shared.with(|c| c.missions += 1),
            GAME_OVER => {
                // The same fade plays when the player quits to the title:
                // only leaving because of a fall or a failed fight counts.
                let g = cx.guest();
                let left = g.read_u32(crate::boss_rush::LEAVE) & crate::boss_rush::LEAVE_REASON != 0;
                if left && crate::boss_rush::FAILED.contains(&g.read_u8(crate::boss_rush::REASON)) {
                    self.shared.with(|c| c.game_overs += 1);
                }
            }
            _ => {}
        }
    }

    fn after(&mut self, _cx: &mut HookCx<'_>, _call: &mut Call) {}
}
