//! Batch 4, part 1: em43 / em2a / em2e enemy AI checks, `classCOLOSSEUM`
//! team-battle control, `classWEAPON_SUPPLY` and `classSCR_BLOOD` helpers.

use sor_ps2::Ps2F32;

use super::{a32, ret, ret_u, VOID};
use crate::gen::GenPort;
use crate::guest::Guest;

/// `DAT_004e6e60`: the player character (`classPLAYER *`).
const PLAYER_PTR: u32 = 0x004e_6e60;
/// `DAT_004ec270`: the game's random seed.
const RAND_SEED: u32 = 0x004e_c270;

/// One step of the game's inline random generator: loads the seed, advances
/// it, stores it back and returns the new value.
fn rand_step(g: &mut dyn Guest) -> u32 {
    let r = g.read_u32(RAND_SEED);
    let n = (r << 1).wrapping_add(r >> 31).wrapping_add(1) ^ 0x873c_a9e5;
    g.write_u32(RAND_SEED, n);
    n
}

// ---- em43 ----

/// The inlined `em43_rno_set`/`em2e`-style action switch: remembers the
/// previous action in the free work (+0x9e7), then sets `mEmnpc_rno`.
fn em_rno_set(g: &mut dyn Guest, em: u32, rno: u8) {
    let prev = if g.read_u8(em.wrapping_add(0x9e6)) == 1 {
        g.read_u8(em.wrapping_add(0x16))
    } else {
        rno
    };
    g.write_u8(em.wrapping_add(0x9e7), prev);
    g.write_u8(em.wrapping_add(0x9e6), 1);
    g.write_u8(em.wrapping_add(0x9e5), 0);
    g.write_u8(em.wrapping_add(0x738), rno);
    g.write_u8(em.wrapping_add(0x739), 0);
    g.write_u8(em.wrapping_add(0x73a), 0);
    g.write_u8(em.wrapping_add(0x73b), 0);
}

/// `em43_fannel_atk_ck` (0x368ea0): switches to the fannel attack (rno 6)
/// when the parent's attack bit for this unit and its trigger bit are set.
pub fn em43_fannel_atk_ck(g: &mut dyn Guest, em: u32) -> u8 {
    if g.read_u8(em.wrapping_add(0x9e6)) != 1 {
        return 0;
    }
    if g.read_u8(em.wrapping_add(0x9f0)) & 1 == 0 {
        return 0;
    }
    let parent = g.read_u32(em.wrapping_add(0x9b0));
    if parent == 0 {
        return 0;
    }
    let p = g.read_u32(em.wrapping_add(0x9b0));
    // Loaded in the delay slot of the `p == 0` test, so always.
    let bit = g.read_i8(em.wrapping_add(0x9de)) as i32;
    let set = p != 0
        && bit >= 0
        && (g.read_u8(p.wrapping_add(0x19)) as u32 >> (bit as u32 & 31)) & 1 != 0;
    if !set || g.read_u8(parent.wrapping_add(0x1a)) & 1 == 0 {
        return 0;
    }
    em_rno_set(g, em, 6);
    1
}

/// `em43_caw_timer_ck` (0x368fa0): always 0.
pub fn em43_caw_timer_ck(_g: &mut dyn Guest, _em: u32) -> u8 {
    0
}

/// `em43_battle_alone` (0x368fb0): idle timers; occasionally switches to
/// action 5, and engages the player (action 1) when flagged.
pub fn em43_battle_alone(g: &mut dyn Guest, em: u32) {
    let cond = g.read_u64(em.wrapping_add(0x28));
    let pl = g.read_u32(PLAYER_PTR);
    if cond & 0x4000_0000 == 0 {
        let t = g.read_u16(em.wrapping_add(0x9d8));
        if t != 0 {
            g.write_u16(em.wrapping_add(0x9d8), t.wrapping_sub(1));
        } else {
            em_rno_set(g, em, 5);
            let r = rand_step(g);
            g.write_u16(em.wrapping_add(0x9d8), (r % 120 + 300) as u16);
        }
    }
    let t = g.read_u16(em.wrapping_add(0x9d6));
    if t != 0 {
        g.write_u16(em.wrapping_add(0x9d6), t.wrapping_sub(1));
    }
    if g.read_u8(em.wrapping_add(0x9e5)) != 0 {
        g.write_u32(em.wrapping_add(0x514), pl);
        em_rno_set(g, em, 1);
    }
}

/// `em43_battle_offensive` (0x3692d0): keeps the attack timer at least 300
/// while the player is in a vulnerable state, then picks the next action.
pub fn em43_battle_offensive(g: &mut dyn Guest, em: u32) {
    let parent = g.read_u32(em.wrapping_add(0x9b0));
    let pl = g.read_u32(PLAYER_PTR);
    if g.read_u64(pl.wrapping_add(0x30)) & 0x42 != 0
        && (g.read_i16(em.wrapping_add(0x9d8)) as i32) < 300
    {
        g.write_u16(em.wrapping_add(0x9d8), 300);
    }
    let t = g.read_u16(em.wrapping_add(0x9d8));
    if t != 0 {
        g.write_u16(em.wrapping_add(0x9d8), t.wrapping_sub(1));
    }
    if g.read_u8(em.wrapping_add(0x9e5)) == 0 {
        return;
    }
    g.write_u32(em.wrapping_add(0x514), pl);
    if g.read_u32(em.wrapping_add(0x51c)) != 0 {
        em_rno_set(g, em, 7);
    } else if parent != 0 {
        em_rno_set(g, em, 2);
    } else {
        g.write_u8(em.wrapping_add(0x9e8), 1);
        em_rno_set(g, em, 1);
    }
}

// ---- em2a ----

/// `em2a_emc_preset_func` (0x36a370): always 0.
pub fn em2a_emc_preset_func(_g: &mut dyn Guest, _ctrl: u32) -> i32 {
    0
}

/// `em2a_move` (0x36a420): does nothing.
pub fn em2a_move(_g: &mut dyn Guest, _em: u32) {}

// ---- c_colosseum ----

fn slot(this: u32, team: u32, off: u32) -> u32 {
    (team << 2).wrapping_add(this).wrapping_add(off)
}

/// `classCOLOSSEUM::team_battle_area_act_set` (0x36c6c0).
pub fn team_battle_area_act_set(g: &mut dyn Guest, this: u32, team: u32, chr: u32) {
    g.write_u32(slot(this, team, 0x44), chr);
}

/// `classCOLOSSEUM::team_battle_sub_get` (0x36c6d0).
pub fn team_battle_sub_get(g: &mut dyn Guest, this: u32, team: u32) -> u32 {
    g.read_u32(slot(this, team, 0x34))
}

/// `classCOLOSSEUM::team_battle_reader_get` (0x36c6e0).
pub fn team_battle_reader_get(g: &mut dyn Guest, this: u32, team: u32) -> u32 {
    g.read_u32(slot(this, team, 0x2c))
}

/// `DAT_004e69e8`: list of live characters (`WORK_MAN_LIST *`).
const WORK_MAN_LIST: u32 = 0x004e_69e8;

/// True when a character is gone (`mBe_flag & 8`) or dead (`mLife < 0`).
fn chr_gone(g: &mut dyn Guest, c: u32) -> bool {
    g.read_u8(c) & 8 != 0 || g.read_i16(c.wrapping_add(0x382)) < 0
}

/// `Colosseum_battle_ctrl_prog02` (0x36c730): team battle: drops dead
/// targets, picks the enemy team's next leader (mid, then small, then large
/// class) and clears a destroyed stone.
pub fn colosseum_battle_ctrl_prog02(g: &mut dyn Guest, this: u32) -> i32 {
    let fr = this.wrapping_add(0x2c);
    for i in 0..2u32 {
        let p = fr.wrapping_add(i * 4);
        let c = g.read_u32(p);
        if c != 0 && chr_gone(g, c) {
            g.write_u32(p, 0);
        }
        let c = g.read_u32(p.wrapping_add(8));
        if c != 0 && chr_gone(g, c) {
            g.write_u32(p.wrapping_add(8), 0);
            g.write_u32(p.wrapping_add(0x18), 0);
        }
    }
    if g.read_u32(fr.wrapping_add(4)) == 0 {
        let next = g.read_u32(fr.wrapping_add(0xc));
        if next != 0 {
            g.write_u32(fr.wrapping_add(4), next);
            g.write_u32(fr.wrapping_add(0xc), 0);
            g.write_u32(this.wrapping_add(0x48), 0);
        } else {
            let (mut s, mut m, mut l) = (0u32, 0u32, 0u32);
            let mut node = g.read_u32(WORK_MAN_LIST);
            while node != 0 {
                let c = g.read_u32(node.wrapping_add(4));
                if g.read_u8(c) & 8 == 0
                    && g.read_u8(c.wrapping_add(0x450)) == 1
                    && g.read_i16(c.wrapping_add(0x382)) >= 0
                {
                    match g.read_u64(c.wrapping_add(0x448)) & 7 {
                        2 if l == 0 => l = c,
                        1 if m == 0 => m = c,
                        0 if s == 0 => s = c,
                        _ => {}
                    }
                }
                node = g.read_u32(node);
            }
            let pick = if m != 0 {
                m
            } else if s != 0 {
                s
            } else {
                l
            };
            g.write_u32(fr.wrapping_add(4), pick);
        }
    }
    let stone = g.read_u32(fr.wrapping_add(0x24));
    if stone != 0
        && (g.read_u8(stone) & 8 != 0 || g.read_u64(stone.wrapping_add(0x30)) & (4u64 << 32) != 0)
    {
        g.write_u32(this.wrapping_add(0x40), 0);
        g.write_u32(fr.wrapping_add(0x24), 0);
        let n = g.read_u8(fr.wrapping_add(0x20));
        g.write_u8(fr.wrapping_add(0x20), n.wrapping_add(1));
    }
    0
}

/// `DAT_00552230`: the game's event-flag bit array.
const EVENT_FLAGS: u32 = 0x0055_2230;

/// `Colosseum_prog04` (0x36e290): 1 when all four required event flags (ids
/// at +4..+0x10, -1 = none) are set, else 0; -1 when the end is requested.
pub fn colosseum_prog04(g: &mut dyn Guest, this: u32) -> i32 {
    let mut ok = 1;
    for off in [4u32, 8, 0xc, 0x10] {
        let id = g.read_u32(this.wrapping_add(off));
        if id != u32::MAX {
            let w = g.read_u32(EVENT_FLAGS.wrapping_add((id >> 5) << 2));
            if w & (1 << (id & 0x1f)) == 0 {
                ok = 0;
            }
        }
    }
    if g.read_i8(this.wrapping_add(0x1a)) == -1 {
        ok = -1;
    }
    ok
}

/// `Colosseum_prog03` (0x36e3b0): returns `mEnd_req_flag`.
pub fn colosseum_prog03(g: &mut dyn Guest, this: u32) -> i32 {
    g.read_i8(this.wrapping_add(0x1a)) as i32
}

// ---- em2e ----

/// `em2e_bird_num_ck` (0x36f960): counts the set bits of the bird mask
/// (+0x19) in the range for `kind` (0: bits 0-2, 1: bit 3, 2: bit 4).
///
/// For any other `kind` the retail code leaves the range start in `$a2`
/// (uninitialised) and the end at `kind`; `a2` stands for that register.
pub fn em2e_bird_num_ck(g: &mut dyn Guest, em: u32, kind: u8, a2: u64) -> i8 {
    let (start, end) = match kind {
        0 => (0u32, 3u32),
        1 => (3, 4),
        2 => (4, 5),
        _ => (a2 as u32 & 0xff, u32::from(kind)),
    };
    let mut n: u32 = 0;
    let mut i = start;
    if (i as i32) < end as i32 {
        let mask = g.read_u8(em.wrapping_add(0x19)) as u32;
        while (i as i32) < end as i32 {
            if (mask >> (i & 31)) & 0xff & 1 != 0 {
                n = (n + 1) & 0xff;
            }
            i = (i + 1) & 0xff;
        }
    }
    n as u8 as i8
}

/// `em2e_set_action` (0x36ffb0): switches to `action`, remembering the
/// previous one.
pub fn em2e_set_action(g: &mut dyn Guest, em: u32, action: u8) {
    let fr = em.wrapping_add(0x9a0);
    let prev = if g.read_u8(fr.wrapping_add(0x28)) == 1 {
        g.read_u8(em.wrapping_add(0x16))
    } else {
        action
    };
    g.write_u8(fr.wrapping_add(0x29), prev);
    g.write_u8(fr.wrapping_add(0x28), 1);
    if g.read_i8(em.wrapping_add(0x4cd)) < 0 {
        g.write_u8(em.wrapping_add(0x4cd), 1);
    }
    g.write_u8(fr.wrapping_add(0x3a), 0);
    g.write_u8(fr.wrapping_add(0x2a), 0);
    g.write_u8(fr.wrapping_add(0x2b), 0);
    g.write_u8(em.wrapping_add(0x16), action);
    g.write_u8(em.wrapping_add(0x17), 0);
    g.write_u8(em.wrapping_add(0x739), 0);
}

/// `em2e_move00_sub` (0x375fa0): does nothing.
pub fn em2e_move00_sub(_g: &mut dyn Guest, _em: u32) {}

/// `em2e_search_target` (0x376000): targets the player when close enough
/// (distance < 800 + margin), else the partner if it is active.
pub fn em2e_search_target(g: &mut dyn Guest, em: u32) -> u8 {
    let margin = g.read_f32(em.wrapping_add(0x9a8));
    let dist = g.read_f32(em.wrapping_add(0x9a4));
    let pl = g.read_u32(PLAYER_PTR);
    let fr = em.wrapping_add(0x9a0);
    let limit = Ps2F32::from_bits(0x4448_0000) + margin; // 800.0
    if dist.ps2_lt(limit) {
        g.write_u32(em.wrapping_add(0x514), pl);
        g.write_u8(fr.wrapping_add(0x24), 1);
        return 0;
    }
    let mate = g.read_u32(fr.wrapping_add(0x48));
    if mate == 0 {
        g.write_u32(em.wrapping_add(0x514), 0);
        g.write_u8(fr.wrapping_add(0x24), 0);
    } else if g.read_u64(mate.wrapping_add(0x30)) & 8 != 0 {
        g.write_u32(em.wrapping_add(0x514), mate);
        g.write_u8(fr.wrapping_add(0x24), 2);
    } else {
        g.write_u32(em.wrapping_add(0x514), pl);
        g.write_u8(fr.wrapping_add(0x24), 1);
    }
    0
}

/// `em2e_target_info_get` (0x376090): classifies the target distance into
/// bands (>1200: 4, >500: 3, >170: 2, else 1; 0 with no target).
pub fn em2e_target_info_get(g: &mut dyn Guest, em: u32) {
    let fr = em.wrapping_add(0x9a0);
    let mode = g.read_u8(em.wrapping_add(0x9c4));
    let band = if mode == 0 {
        0
    } else {
        let d = match mode {
            1 => g.read_f32(fr.wrapping_add(4)),
            2 => g.read_f32(fr.wrapping_add(8)),
            _ => Ps2F32::ZERO,
        };
        if !d.ps2_le(Ps2F32::from_bits(0x4496_0000)) {
            4 // > 1200.0
        } else if !d.ps2_le(Ps2F32::from_bits(0x43fa_0000)) {
            3 // > 500.0
        } else if !d.ps2_le(Ps2F32::from_bits(0x432a_0000)) {
            2 // > 170.0
        } else {
            1
        }
    };
    g.write_u8(fr.wrapping_add(0x25), band);
}

/// `em2e_wep_supply_ck` (0x3789a0): counts the weapon-supply timer down.
pub fn em2e_wep_supply_ck(g: &mut dyn Guest, em: u32) -> u8 {
    let t = g.read_u16(em.wrapping_add(0x9b8));
    if t != 0 {
        g.write_u16(em.wrapping_add(0x9b8), t.wrapping_sub(1));
    }
    0
}

/// `em2e_pole_up_ck` (0x3789c0): when holding a pole, starts the pole-up
/// action (rno 3/1) with random timers.
pub fn em2e_pole_up_ck(g: &mut dyn Guest, em: u32) -> u8 {
    let fr = em.wrapping_add(0x9a0);
    if g.read_u8(em.wrapping_add(0x739)) == 0 && g.read_u8(em.wrapping_add(0x16)) == 0x35 {
        return 0;
    }
    if g.read_u8(fr.wrapping_add(0x4c)) == 0 {
        return 0;
    }
    g.write_u8(em.wrapping_add(0x4c8), 0);
    let r = rand_step(g);
    g.write_u16(fr.wrapping_add(0x3e), (r % 120 + 30) as u16);
    g.write_u16(fr.wrapping_add(0x3c), 100);
    let r = rand_step(g);
    g.write_u8(fr.wrapping_add(0x46), (r % 3 + 2) as u8);
    g.write_u8(fr.wrapping_add(0x47), 0);
    g.write_u32(em.wrapping_add(0x738), 0x103);
    1
}

/// `em2e_battle_timer_ck` (0x378c30): counts the battle timer down, ten
/// times faster when the target is farther than 2500.
pub fn em2e_battle_timer_ck(g: &mut dyn Guest, em: u32) -> u8 {
    let fr = em.wrapping_add(0x9a0);
    if g.read_u8(em.wrapping_add(0x9c8)) != 1 {
        return 0;
    }
    if g.read_u8(em.wrapping_add(0x16)) == 0x31 {
        return 0;
    }
    let d = g.read_f32(fr.wrapping_add(4));
    let step: i32 = if d.ps2_le(Ps2F32::from_bits(0x451c_4000)) {
        1
    } else {
        10 // farther than 2500.0
    };
    let t = g.read_u16(fr.wrapping_add(0x1a)) as i32;
    if step < t {
        g.write_u16(fr.wrapping_add(0x1a), (t - step) as u16);
    } else {
        g.write_u16(fr.wrapping_add(0x1a), 0);
    }
    0
}

// ---- c_weapon_supply ----

/// `DAT_004e69f0`: list of live objects (`WORK_LINK *`).
const OBJ_LIST: u32 = 0x004e_69f0;
/// `DAT_004e6a00`: list of placed items (`WORK_LINK *`).
const ITEM_LIST: u32 = 0x004e_6a00;

fn is_supply_weapon(t: u8) -> bool {
    matches!(t, 0x30 | 0x31 | 0x92 | 0x95 | 0xa1)
}

fn inc16(g: &mut dyn Guest, a: u32) {
    let v = g.read_u16(a);
    g.write_u16(a, v.wrapping_add(1));
}

/// `classWEAPON_SUPPLY::search_weapon_count` (0x37bdf0): counts weapons in
/// play (held and lying around), updating the type-5 (+0x38) and
/// supply-weapon (+0x60) tallies.
pub fn search_weapon_count(g: &mut dyn Guest, this: u32) -> i32 {
    g.write_u16(this.wrapping_add(0x38), 0);
    g.write_u16(this.wrapping_add(0x60), 0);
    let mut cnt: i32 = 0;
    let mut link = g.read_u32(OBJ_LIST);
    while link != 0 {
        let o = g.read_u32(link.wrapping_add(4));
        if g.read_u8(o) & 8 == 0 {
            if g.read_u8(o.wrapping_add(2)) == 5 {
                inc16(g, this.wrapping_add(0x38));
            }
            if is_supply_weapon(g.read_u8(o.wrapping_add(2))) {
                let st = g.read_i8(o.wrapping_add(0x397));
                if (st == 2 || st == 3) && {
                    let prm = g.read_u32(o.wrapping_add(0x384));
                    g.read_u8(prm.wrapping_add(1)) == 0
                } {
                    inc16(g, this.wrapping_add(0x60));
                }
                let st = g.read_i8(o.wrapping_add(0x397));
                if st == 0 || st == 1 {
                    inc16(g, this.wrapping_add(0x60));
                }
            }
            if g.read_u64(o.wrapping_add(0x4e8)) & (0x200u64 << 32) != 0 {
                cnt = cnt.wrapping_add(1);
            }
        }
        link = g.read_u32(link);
    }
    let mut link = g.read_u32(ITEM_LIST);
    while link != 0 {
        let o = g.read_u32(link.wrapping_add(4));
        if g.read_u8(o) & 8 == 0
            && g.read_u8(o.wrapping_add(2)) == 0xe
            && g.read_u8(o.wrapping_add(0x18)) == 1
            && g.read_u8(o.wrapping_add(0x16)) != 2
        {
            if g.read_u8(o.wrapping_add(0x19)) == 5 {
                inc16(g, this.wrapping_add(0x38));
            }
            if is_supply_weapon(g.read_u8(o.wrapping_add(0x19))) {
                inc16(g, this.wrapping_add(0x60));
            }
            cnt = cnt.wrapping_add(1);
        }
        link = g.read_u32(link);
    }
    cnt
}

/// `DAT_004be304`: current difficulty level (index into the food tables).
const DIFFICULTY: u32 = 0x004b_e304;

/// `classWEAPON_SUPPLY::weapon_supply_main00` (0x37da60): initial state:
/// loads the per-difficulty food maxima and clears the counters.
pub fn weapon_supply_main00(g: &mut dyn Guest, this: u32) {
    let rno = g.read_u8(this.wrapping_add(7));
    let no = g.read_u16(this.wrapping_add(0x14)) as u32;
    let tbl = g.read_u32(this.wrapping_add(0xc));
    g.write_u8(this.wrapping_add(7), rno.wrapping_add(1));
    let wst = tbl.wrapping_add(no << 6);
    for off in [0x22u32, 0x20, 0x1e, 0x1c, 0x16] {
        g.write_u16(this.wrapping_add(off), 0);
    }
    let food = g.read_u32(wst.wrapping_add(0x24));
    if food != 0 {
        let lv = g.read_u8(DIFFICULTY) as u32;
        let p = food.wrapping_add(lv * 6);
        if p != 0 {
            let v = g.read_u16(p);
            g.write_u8(this.wrapping_add(0x24), v as u8);
            let v = g.read_u16(p.wrapping_add(2));
            g.write_u8(this.wrapping_add(0x25), v as u8);
            let v = g.read_u16(p.wrapping_add(4));
            g.write_u8(this.wrapping_add(0x26), v as u8);
        }
    } else {
        g.write_u8(this.wrapping_add(0x24), 0);
        g.write_u8(this.wrapping_add(0x25), 0);
        g.write_u8(this.wrapping_add(0x26), 0);
    }
    for i in 0..8u32 {
        g.write_u32(this.wrapping_add(0x40 + i * 4), 0);
    }
    for i in 0..4u32 {
        g.write_u16(this.wrapping_add(0x62 + i * 2), 0);
        g.write_u8(this.wrapping_add(0x6a + i), 0);
        g.write_u8(this.wrapping_add(0x6e + i), 0);
        g.write_u8(this.wrapping_add(0x72 + i), 0);
        g.write_u8(this.wrapping_add(0x76 + i), 0);
    }
}

/// `classWEAPON_SUPPLY::weapon_supply_init` (0x37de20): resets the supply
/// state for supplier `id`.
pub fn weapon_supply_init(g: &mut dyn Guest, this: u32, id: u8) {
    g.write_u8(this.wrapping_add(2), id);
    g.write_u8(this.wrapping_add(6), 1);
    g.write_u8(this.wrapping_add(9), 0);
    g.write_u8(this.wrapping_add(8), 0);
    g.write_u8(this.wrapping_add(7), 0);
    g.write_u32(this.wrapping_add(0xc), 0);
    g.write_u16(this.wrapping_add(0x16), 0);
    g.write_u16(this.wrapping_add(0x14), 0);
    g.write_u32(this.wrapping_add(0x3c), 0);
    g.write_u16(this.wrapping_add(0x3a), 0xffff);
}

// ---- c_scrblood ----

/// A DMA tag address field: the low 28 bits of a guest address in the
/// upper word.
fn tag_addr(a: u32) -> u64 {
    u64::from(a & 0x0fff_ffff) << 32
}

/// `classSCR_BLOOD::make_chank_tag` (0x3841c0): builds the two
/// double-buffered DMA/VIF packets that upload a blood chunk.
pub fn make_chank_tag(g: &mut dyn Guest, _this: u32, chank: u32) {
    let d_buf2 = tag_addr(chank.wrapping_add(0x150)) | 0x3000_0005;
    let d_buf0 = tag_addr(chank.wrapping_add(0x10)) | 0x3000_000f;
    let d_buf1 = tag_addr(chank.wrapping_add(0x100)) | 0x3000_0005;
    g.write_u32(chank, 0);
    g.write_u32(chank.wrapping_add(4), 0);
    for i in 0..2u32 {
        let b = chank.wrapping_add(i * 0x70);
        let at = |o: u32| b.wrapping_add(0x1a0 + o);
        g.write_u64(at(0x00), 0x1000_0002);
        g.write_u32(at(0x08), 0);
        g.write_u32(at(0x0c), 0);
        g.write_u32(at(0x10), 0x2000_0000);
        g.write_u32(at(0x14), 0);
        g.write_u32(at(0x18), 0x0100_0404);
        g.write_u32(at(0x1c), 0x6c01_8000);
        g.write_u64(at(0x20), 0x3000_0000_0000_8004);
        g.write_u64(at(0x28), 0x412);
        g.write_u64(at(0x30), d_buf2);
        g.write_u32(at(0x38), 0x0100_0104);
        g.write_u32(at(0x3c), 0x6e14_c004);
        g.write_u64(at(0x40), d_buf0);
        g.write_u32(at(0x48), 0);
        g.write_u32(at(0x4c), 0x7814_8001);
        g.write_u64(at(0x50), d_buf1);
        g.write_u32(at(0x58), 0);
        g.write_u32(at(0x5c), 0x6514_c003);
        g.write_u64(at(0x60), 0x6000_0000);
        g.write_u32(at(0x68), 0x1700_0000);
        g.write_u32(at(0x6c), 0x0100_0404);
    }
}

/// `DAT_0040c4e0`: the parts packet's leading DMA tag.
const PARTS_TAG0: u32 = 0x0040_c4e0;

/// `classSCR_BLOOD::make_parts_tag` (0x384310): builds the DMA/VIF packet of
/// a blood part for buffer `wb`.
pub fn make_parts_tag(g: &mut dyn Guest, this: u32, parts: u32, wb: u8) {
    let wb = u32::from(wb);
    let tag0 = g.read_u64(PARTS_TAG0);
    let off = (wb * 7) << 4;
    let tail = tag_addr(this.wrapping_add(wb << 6).wrapping_add(0x230)) | 0x2000_0000;
    let p = parts.wrapping_add(off);
    g.write_u64(p.wrapping_add(0x30), tag0);
    g.write_u64(p.wrapping_add(0x38), 0);
    let vtx = g.read_u32(parts.wrapping_add(4));
    let d = tag_addr(vtx.wrapping_add(off).wrapping_add(0x1a0)) | 0x5000_0004;
    g.write_u64(p.wrapping_add(0x40), d);
    g.write_u32(p.wrapping_add(0x48), 0x1000_0000);
    g.write_u32(p.wrapping_add(0x4c), 0x5000_0004);
    g.write_u64(p.wrapping_add(0x50), 0x1000_0000_0000_8003);
    g.write_u64(p.wrapping_add(0x58), 14);
    let reg = g.read_u32(parts.wrapping_add(0x10));
    let r = g.read_u64(reg);
    g.write_u64(p.wrapping_add(0x60), r);
    g.write_u64(p.wrapping_add(0x68), 6);
    g.write_u64(p.wrapping_add(0x70), 0);
    g.write_u64(p.wrapping_add(0x78), 0x34);
    g.write_u64(p.wrapping_add(0x80), 0x360);
    g.write_u64(p.wrapping_add(0x88), 0x14);
    g.write_u64(p.wrapping_add(0x90), tail);
    g.write_u32(p.wrapping_add(0x98), 0);
    g.write_u32(p.wrapping_add(0x9c), 0);
}

/// `classSCR_BLOOD::check_blood` (0x3846e0): 1 when `pos` lies inside one
/// of the blood segments of a part of type `kind`.
pub fn check_blood(g: &mut dyn Guest, this: u32, pos: u32, kind: u8) -> u8 {
    let n = g.read_i32(this.wrapping_add(0x34));
    let mut parts = g.read_u32(this.wrapping_add(0x30));
    let half = Ps2F32::from_bits(0x3f00_0000); // 0.5
    let mut i: i32 = 0;
    while i < n {
        if g.read_u8(parts.wrapping_add(0x15)) == kind {
            let p1 = g.read_f32(pos.wrapping_add(4));
            let c1 = g.read_f32(parts.wrapping_add(0x24));
            let p0 = g.read_f32(pos);
            let c0 = g.read_f32(parts.wrapping_add(0x20));
            let p2 = g.read_f32(pos.wrapping_add(8));
            let c2 = g.read_f32(parts.wrapping_add(0x28));
            let rad = g.read_f32(parts.wrapping_add(0x2c));
            let dy = c1 - p1;
            let dx = c0 - p0;
            let acc = dx * dx + dy * dy;
            let dz = c2 - p2;
            let r2 = rad * rad;
            if dz.mul_add(dz, acc).ps2_lt(r2) {
                let num = g.read_i32(parts.wrapping_add(0x18));
                let mut chank = g.read_u32(parts.wrapping_add(4));
                let mut j: i32 = 0;
                let mut k: i32 = 0;
                while j < num {
                    if k >= 5 {
                        k = 0;
                    }
                    let v = chank.wrapping_add(((k as u32 * 4 + 1) * 3) << 2);
                    let bx = g.read_f32(v.wrapping_add(0x1c));
                    let ax = g.read_f32(v.wrapping_add(0x10));
                    let by = g.read_f32(v.wrapping_add(0x20));
                    let ay = g.read_f32(v.wrapping_add(0x14));
                    let bz = g.read_f32(v.wrapping_add(0x24));
                    let az = g.read_f32(v.wrapping_add(0x18));
                    let rx = ax - bx;
                    let sx = ax + bx;
                    let sy = ay + by;
                    let cx = half * sx - p0;
                    let cy = half * sy - p1;
                    let acc = cx * cx + cy * cy;
                    let ry = ay - by;
                    let sz = az + bz;
                    let rx = half * rx;
                    let ry = half * ry;
                    let sz = half * sz;
                    let rz = az - bz;
                    let cz = sz - p2;
                    let rx2 = rx * rx;
                    let ry2 = ry * ry;
                    let lhs = cz.mul_add(cz, acc);
                    let rz = half * rz;
                    let acc = rx2 + ry2;
                    let rhs = rz.mul_add(rz, acc);
                    if lhs.ps2_lt(rhs) {
                        return 1;
                    }
                    if k == 4 {
                        let nx = g.read_u32(chank);
                        if nx != 0 {
                            chank = nx;
                        }
                    }
                    j = j.wrapping_add(1);
                    k = k.wrapping_add(1);
                }
            }
        }
        let nx = g.read_u32(parts);
        if nx != 0 {
            parts = nx;
        }
        i = i.wrapping_add(1);
    }
    0
}

type R = (u64, Ps2F32);

pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x368ea0,
        name: "em43_fannel_atk_ck__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(em43_fannel_atk_ck(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x368fa0,
        name: "em43_caw_timer_ck__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(em43_caw_timer_ck(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x368fb0,
        name: "em43_battle_alone__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            em43_battle_alone(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3692d0,
        name: "em43_battle_offensive__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            em43_battle_offensive(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x36a370,
        name: "em2a_emc_preset_func__FP16classEM_CTRLCODEiiiii",
        run: |g, i, _| -> R { ret(em2a_emc_preset_func(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x36a420,
        name: "em2a_move__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            em2a_move(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x36c6c0,
        name: "team_battle_area_act_set__14classCOLOSSEUMFiP14classCHARACTER",
        run: |g, i, _| -> R {
            team_battle_area_act_set(g, a32(i, 0), a32(i, 1), a32(i, 2));
            VOID
        },
    },
    GenPort {
        addr: 0x36c6d0,
        name: "team_battle_sub_get__14classCOLOSSEUMFi",
        run: |g, i, _| -> R { ret_u(team_battle_sub_get(g, a32(i, 0), a32(i, 1))) },
    },
    GenPort {
        addr: 0x36c6e0,
        name: "team_battle_reader_get__14classCOLOSSEUMFi",
        run: |g, i, _| -> R { ret_u(team_battle_reader_get(g, a32(i, 0), a32(i, 1))) },
    },
    GenPort {
        addr: 0x36e3b0,
        name: "Colosseum_prog03__FP14classCOLOSSEUM",
        run: |g, i, _| -> R { ret(colosseum_prog03(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x36ffb0,
        name: "em2e_set_action__FP13classEMNPC_EXUc",
        run: |g, i, _| -> R {
            em2e_set_action(g, a32(i, 0), i[1] as u8);
            VOID
        },
    },
    GenPort {
        addr: 0x375fa0,
        name: "em2e_move00_sub__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            em2e_move00_sub(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x376000,
        name: "em2e_search_target__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(em2e_search_target(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x376090,
        name: "em2e_target_info_get__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            em2e_target_info_get(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3789a0,
        name: "em2e_wep_supply_ck__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(em2e_wep_supply_ck(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x3789c0,
        name: "em2e_pole_up_ck__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(em2e_pole_up_ck(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x378c30,
        name: "em2e_battle_timer_ck__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(em2e_battle_timer_ck(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x37bdf0,
        name: "search_weapon_count__18classWEAPON_SUPPLYFv",
        run: |g, i, _| -> R { ret(search_weapon_count(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x37de20,
        name: "weapon_supply_init__18classWEAPON_SUPPLYFUc",
        run: |g, i, _| -> R {
            weapon_supply_init(g, a32(i, 0), i[1] as u8);
            VOID
        },
    },
    GenPort {
        addr: 0x3841c0,
        name: "make_chank_tag__14classSCR_BLOODFP10_SCRB_C_WKP10_SCRB_P_WK",
        run: |g, i, _| -> R {
            make_chank_tag(g, a32(i, 0), a32(i, 1));
            VOID
        },
    },
    GenPort {
        addr: 0x3846e0,
        name: "check_blood__14classSCR_BLOODFPfUc",
        run: |g, i, _| -> R { ret(check_blood(g, a32(i, 0), a32(i, 1), i[2] as u8) as i32) },
    },
];

/// Ported but not yet verified by port-check (see the batch report in
/// `leaf4.rs`). Not registered, so they do not count as ported.
pub const PENDING: &[GenPort] = &[
    GenPort {
        addr: 0x36c730,
        name: "Colosseum_battle_ctrl_prog02__FP14classCOLOSSEUM",
        run: |g, i, _| -> R { ret(colosseum_battle_ctrl_prog02(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x36e290,
        name: "Colosseum_prog04__FP14classCOLOSSEUM",
        run: |g, i, _| -> R { ret(colosseum_prog04(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x36f960,
        name: "em2e_bird_num_ck__FP13classEMNPC_EXUc",
        run: |g, i, _| -> R {
            let a2 = i.get(2).copied().unwrap_or(0);
            ret(em2e_bird_num_ck(g, a32(i, 0), i[1] as u8, a2) as i32)
        },
    },
    GenPort {
        addr: 0x37da60,
        name: "weapon_supply_main00__18classWEAPON_SUPPLYFv",
        run: |g, i, _| -> R {
            weapon_supply_main00(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x384310,
        name: "make_parts_tag__14classSCR_BLOODFP10_SCRB_P_WKUc",
        run: |g, i, _| -> R {
            make_parts_tag(g, a32(i, 0), a32(i, 1), i[2] as u8);
            VOID
        },
    },
];
