//! `em06`: enemy type 06 behaviour (`classEMNPC_EX`), plus em2f's battle run.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `em06_action_none(classEMNPC_EX*, classEM_CONTROLLER*)` at 0x2b31a0.
///
/// Empty action handler.
pub fn em06_action_none(_g: &mut dyn Guest, _npc: u32, _ctrl: u32) {}

pub fn em06_action_none_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em06_action_none(g, i[0] as u32, i[1] as u32);
    (0, Ps2F32::ZERO)
}

/// `em06_none(classEMNPC_EX*)` at 0x2b4b10.
///
/// Empty run handler.
pub fn em06_none(_g: &mut dyn Guest, _npc: u32) {}

pub fn em06_none_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em06_none(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `em06_lose_run(classEMNPC_EX*)` at 0x2b4b20.
///
/// "Lost" run state. On its first step (+0x73a == 0) it sends the controlled
/// body (+0xa00) to routine 3,0,0,0, clears its byte +0x698, resets the state
/// block at +0x9a0 (timer +0x16 = 0, value +0x10 = 50.0, byte +0x22 = 0) and
/// advances to step 1, where it stays.
pub fn em06_lose_run(g: &mut dyn Guest, npc: u32) {
    let step = g.read_u8(npc.wrapping_add(1850));
    if step != 0 {
        return;
    }
    let st = npc.wrapping_add(2464);
    let body = g.read_u32(npc.wrapping_add(2560));
    g.write_u8(body.wrapping_add(1584), 3);
    g.write_u8(body.wrapping_add(1585), 0);
    g.write_u8(body.wrapping_add(1586), 0);
    g.write_u8(body.wrapping_add(1587), 0);
    g.write_u8(body.wrapping_add(1688), 0);
    g.write_u16(st.wrapping_add(22), 0);
    g.write_u32(st.wrapping_add(16), 0x4248_0000); // 50.0f
    g.write_u8(st.wrapping_add(34), 0);
    g.write_u8(npc.wrapping_add(1850), 1);
}

pub fn em06_lose_run_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em06_lose_run(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// Guest address of the global pointer whose +0x3a4 record holds the
/// battle's start countdown (+0x3c).
pub const START_OWNER: u32 = 0x004b_1d84;
/// Guest address of the "skip random start delay" flag byte.
pub const START_SYNC_FLAG: u32 = 0x004b_1d7c;
/// Guest address of the global random seed.
pub const G_RNG: u32 = 0x004e_c270;

/// Steps the global random seed as the game's `RAND_STEP` does.
fn rand_step(g: &mut dyn Guest) -> u32 {
    let rng = g.read_u32(G_RNG);
    let rng = (rng << 1).wrapping_add(rng >> 31).wrapping_add(1) ^ 0x873c_a9e5;
    g.write_u32(G_RNG, rng);
    rng
}

/// `em06_start_wait(classEMNPC_EX*)` at 0x2b5d90.
///
/// Waits for the battle start. Step 0: controller task 7,0,0,0, timer 200,
/// go to step 1. Step 1: once the global countdown is <= 180, on exactly 180
/// the timer is set to 180 (or 180 minus 0..15 random frames unless the sync
/// flag is set); the timer then counts down and at 0 the routine word +0x738
/// becomes `rno0 + 0x300` (sync flag) or `rno0 + 0x100`.
pub fn em06_start_wait(g: &mut dyn Guest, npc: u32) {
    match g.read_u8(npc.wrapping_add(1850)) {
        0 => {
            let ctrl = g.read_u32(npc.wrapping_add(2560));
            g.write_u8(ctrl.wrapping_add(1584), 7);
            g.write_u8(ctrl.wrapping_add(1585), 0);
            g.write_u8(ctrl.wrapping_add(1586), 0);
            g.write_u8(ctrl.wrapping_add(1587), 0);
            g.write_u8(ctrl.wrapping_add(1688), 0);
            g.write_u16(npc.wrapping_add(624), 200);
            g.write_u8(npc.wrapping_add(1850), 1);
        }
        1 => {
            let owner = g.read_u32(START_OWNER);
            let r = g.read_u32(owner.wrapping_add(932));
            let t = g.read_i16(r.wrapping_add(60));
            if t > 180 {
                return;
            }
            if t == 180 {
                if g.read_u8(START_SYNC_FLAG) != 0 {
                    g.write_u16(npc.wrapping_add(624), 180);
                } else {
                    let rng = rand_step(g);
                    g.write_u16(npc.wrapping_add(624), 180u32.wrapping_sub(rng & 15) as u16);
                }
            }
            let timer = g.read_u16(npc.wrapping_add(624)).wrapping_sub(1);
            g.write_u16(npc.wrapping_add(624), timer);
            if timer != 0 {
                return;
            }
            let add = if g.read_u8(START_SYNC_FLAG) != 0 {
                768
            } else {
                256
            };
            let rno0 = g.read_u8(npc.wrapping_add(1848)) as u32;
            g.write_u32(npc.wrapping_add(1848), rno0 + add);
        }
        _ => {}
    }
}

pub fn em06_start_wait_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em06_start_wait(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// Guest address of the em06 wander-speed table: 20-byte rows (5 floats)
/// indexed by the stage byte at [`STAGE_NO`].
pub const EM06_SPEED_TBL: u32 = 0x0046_55f0;
/// Guest address of the stage/difficulty byte that selects the speed row.
pub const STAGE_NO: u32 = 0x004b_e304;
/// Guest address of the global event flag word (bit 1: battle start).
pub const EVENT_FLAGS: u32 = 0x0055_2548;

/// `em06_normal_run(classEMNPC_EX*)` at 0x2b5c10.
///
/// Idle wandering. Step 0: controller task 3,0,0,0, clears the move timer,
/// picks the move speed from the speed table (column 2 when the global
/// owner's +0x48 byte is 1, else the column given by the target's +0x19
/// byte), and waits 268..331 random frames (step 1); step 1 counts down and
/// restarts. Afterwards: the battle-start flag sends the routine word to
/// `rno0 + 0x500`, otherwise an alerted target (+0x2c) to `rno0 + 0x200`.
pub fn em06_normal_run(g: &mut dyn Guest, npc: u32) {
    let step = g.read_u8(npc.wrapping_add(1850));
    let free = npc.wrapping_add(2464);
    let om = g.read_u32(free);
    match step {
        0 => {
            let ctrl = g.read_u32(npc.wrapping_add(2560));
            g.write_u8(ctrl.wrapping_add(1584), 3);
            g.write_u8(ctrl.wrapping_add(1585), 0);
            g.write_u8(ctrl.wrapping_add(1586), 0);
            g.write_u8(ctrl.wrapping_add(1587), 0);
            g.write_u8(ctrl.wrapping_add(1688), 0);
            g.write_u16(free.wrapping_add(22), 0);
            let owner = g.read_u32(START_OWNER);
            let info = g.read_u32(owner.wrapping_add(932));
            let col = if g.read_i8(info.wrapping_add(72)) == 1 {
                2
            } else {
                g.read_u8(om.wrapping_add(25)) as u32
            };
            let row = g.read_u8(STAGE_NO) as u32;
            let speed = g.read_u32(EM06_SPEED_TBL.wrapping_add(row * 20).wrapping_add(col * 4));
            g.write_u32(free.wrapping_add(16), speed); // lwc1/swc1: bits unchanged
            g.write_u8(free.wrapping_add(34), 0);
            let rng = rand_step(g);
            g.write_u16(npc.wrapping_add(624), ((rng & 0x3f) + 268) as u16);
            g.write_u8(npc.wrapping_add(1850), 1);
        }
        1 => {
            let t = g.read_i16(npc.wrapping_add(624)).wrapping_sub(1);
            g.write_u16(npc.wrapping_add(624), t as u16);
            if t < 0 {
                g.write_u8(npc.wrapping_add(1850), 0);
            }
        }
        _ => {}
    }
    if g.read_u32(EVENT_FLAGS) & 2 != 0 {
        let rno0 = g.read_u8(npc.wrapping_add(1848)) as u32;
        g.write_u32(npc.wrapping_add(1848), rno0 + 0x500);
        return;
    }
    let om = g.read_u32(free);
    let info = g.read_u32(om.wrapping_add(932));
    if g.read_i8(info.wrapping_add(44)) != 0 {
        let rno0 = g.read_u8(npc.wrapping_add(1848)) as u32;
        g.write_u32(npc.wrapping_add(1848), rno0 + 0x200);
    }
}

pub fn em06_normal_run_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em06_normal_run(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// Weapon id of the weapon that lets em2f use its special attack.
const EM2F_SPECIAL_WEAPON: u8 = 225;

/// Sets the controller's task routine to `task`,0,0,0 and clears its
/// "task finished" byte (+0x698).
fn ctrl_task_set(g: &mut dyn Guest, npc: u32, task: u8) {
    let ctrl = g.read_u32(npc.wrapping_add(2560));
    g.write_u8(ctrl.wrapping_add(1584), task);
    g.write_u8(ctrl.wrapping_add(1585), 0);
    g.write_u8(ctrl.wrapping_add(1586), 0);
    g.write_u8(ctrl.wrapping_add(1587), 0);
    g.write_u8(ctrl.wrapping_add(1688), 0);
}

/// Whether the controller reports its task finished (+0x698).
fn ctrl_task_done(g: &mut dyn Guest, npc: u32) -> bool {
    let ctrl = g.read_u32(npc.wrapping_add(2560));
    g.read_i8(ctrl.wrapping_add(1688)) != 0
}

/// Decrements the timer at +0x270 and returns its new value.
fn timer_tick(g: &mut dyn Guest, npc: u32) -> i16 {
    let t = g.read_i16(npc.wrapping_add(624)).wrapping_sub(1);
    g.write_u16(npc.wrapping_add(624), t as u16);
    t
}

/// Adds `n` to routine byte `rno0` and writes the sum over the whole routine
/// word at +0x738 (selecting the next main routine, sub-steps cleared).
fn rno_jump(g: &mut dyn Guest, npc: u32, n: u32) {
    let rno0 = g.read_u8(npc.wrapping_add(1848)) as u32;
    g.write_u32(npc.wrapping_add(1848), rno0 + n);
}

/// `em2f_battle_run(classEMNPC_EX*)` at 0x2b4b80.
///
/// Battle loop of em2f (step byte +0x73a): 0 picks a guard-break move when
/// the counter +0x9aa is above 10, else idles 30 frames (1); 1 rolls d8:
/// 0 idles again, 2 attacks (4), others use the special attack (2) when
/// holding weapon 225; 2/3 run controller task 16 until done; 4/5 run task
/// 6 for 60 frames then special attack on a coin flip (with weapon 225) or
/// restart; 6/7 run task 5 (dash: mode 2, -1.0, 10.0) until done.
/// Afterwards the battle-start flag selects routine `rno0 + 0x500`; with the
/// sync flag the byte +0x9c3 counts up (it never reaches 361); and when
/// neither condition word has bit 30 and the target is not alerted, the
/// routine becomes `rno0 + 0x300`.
pub fn em2f_battle_run(g: &mut dyn Guest, npc: u32) {
    let free = npc.wrapping_add(2464);
    let step = g.read_u8(npc.wrapping_add(1850));
    let wep = g.read_u32(npc.wrapping_add(1308));
    let has_special =
        |g: &mut dyn Guest| wep != 0 && g.read_u8(wep.wrapping_add(2)) == EM2F_SPECIAL_WEAPON;
    let set_step = |g: &mut dyn Guest, s: u8| g.write_u8(npc.wrapping_add(1850), s);
    match step {
        0 => {
            let v = g.read_i16(free.wrapping_add(10));
            if v > 10 {
                g.write_u16(free.wrapping_add(10), v.wrapping_sub(6) as u16);
                let c = g.read_u8(free.wrapping_add(35)).wrapping_add(60);
                g.write_u8(free.wrapping_add(35), c);
                set_step(g, 4);
            } else {
                ctrl_task_set(g, npc, 0);
                g.write_u16(npc.wrapping_add(624), 30);
                set_step(g, 1);
            }
        }
        1 => {
            if timer_tick(g, npc) <= 0 {
                match rand_step(g) & 7 {
                    0 => {
                        g.write_u16(npc.wrapping_add(624), 30);
                        set_step(g, 1);
                    }
                    2 => set_step(g, 4),
                    _ => {
                        let s = if has_special(g) { 2 } else { 1 };
                        set_step(g, s);
                    }
                }
            }
        }
        2 | 3 => {
            if step == 2 {
                ctrl_task_set(g, npc, 16);
                set_step(g, 3);
            }
            if ctrl_task_done(g, npc) {
                set_step(g, 0);
            }
        }
        4 => {
            ctrl_task_set(g, npc, 6);
            g.write_u16(npc.wrapping_add(624), 60);
            set_step(g, 5);
        }
        5 => {
            if timer_tick(g, npc) <= 0 {
                let s = if rand_step(g) & 1 != 0 && has_special(g) {
                    2
                } else {
                    0
                };
                set_step(g, s);
            }
        }
        6 => {
            ctrl_task_set(g, npc, 5);
            g.write_u16(free.wrapping_add(22), 2);
            g.write_u32(free.wrapping_add(12), 0xbf80_0000); // -1.0
            g.write_u32(free.wrapping_add(16), 0x4120_0000); // 10.0
            set_step(g, 7);
        }
        7 if ctrl_task_done(g, npc) => set_step(g, 0),
        _ => {}
    }
    if g.read_u32(EVENT_FLAGS) & 2 != 0 {
        rno_jump(g, npc, 0x500);
        return;
    }
    if g.read_u8(START_SYNC_FLAG) != 0 {
        let c = g.read_u8(free.wrapping_add(35)).wrapping_add(1);
        g.write_u8(free.wrapping_add(35), c);
        if g.read_u8(free.wrapping_add(35)) as i32 >= 361 {
            rno_jump(g, npc, 0x300);
            return;
        }
    }
    if g.read_u64(npc.wrapping_add(32)) & 0x4000_0000 != 0
        || g.read_u64(npc.wrapping_add(40)) & 0x4000_0000 != 0
    {
        return;
    }
    let om = g.read_u32(free);
    let info = g.read_u32(om.wrapping_add(932));
    if g.read_i8(info.wrapping_add(44)) == 0 {
        rno_jump(g, npc, 0x300);
    }
}

pub fn em2f_battle_run_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em2f_battle_run(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// em06 "near target" range: within it the battle roll favours closing in.
const EM06_NEAR_RANGE: u32 = 0x4348_0000; // 200.0

/// `em06_battle_run(classEMNPC_EX*)` at 0x2b5870.
///
/// Battle loop of em06 (step byte +0x73a). Step 0 clears the guard counter
/// +0x9aa and goes to the attack (4) when it is above 10, else sets
/// controller task 0, timer 30 and step 1; either way it then runs step 1
/// in the same frame. Step 1 counts down; at 0 it rolls d8 with a table
/// that depends on whether the target (+0x514) is within 200 units in XZ:
/// near: 1, 5, 7 combo (2), 2 attack (4), else wait 30 more; far: 1, 4, 7
/// combo, 2 attack, else wait. 2/3 run task 16 until done; 4/5 run task 6
/// for 60 frames then combo or restart on a coin flip; 6/7 run task 5
/// (mode 2, -1.0, 10.0) until done. Afterwards the battle-start flag selects
/// routine `rno0 + 0x500`, and when neither condition word has bit 30 and
/// the target is not alerted the routine becomes `rno0 + 0x100`.
pub fn em06_battle_run(g: &mut dyn Guest, npc: u32) {
    let free = npc.wrapping_add(2464);
    let target = g.read_u32(npc.wrapping_add(1300));
    let dist = if target != 0 {
        let tx = g.read_f32(target.wrapping_add(144));
        let mx = g.read_f32(npc.wrapping_add(144));
        let tz = g.read_f32(target.wrapping_add(152));
        let mz = g.read_f32(npc.wrapping_add(152));
        let dx = tx - mx;
        let dz = tz - mz;
        let acc = dx * dx;
        dz.mul_add(dz, acc).sqrt()
    } else {
        Ps2F32::ZERO
    };
    let set_step = |g: &mut dyn Guest, s: u8| g.write_u8(npc.wrapping_add(1850), s);
    let step = g.read_u8(npc.wrapping_add(1850));
    match step {
        0 | 1 => {
            if step == 0 {
                if g.read_i16(free.wrapping_add(10)) > 10 {
                    g.write_u16(free.wrapping_add(10), 0);
                    set_step(g, 4);
                } else {
                    ctrl_task_set(g, npc, 0);
                    g.write_u16(npc.wrapping_add(624), 30);
                    set_step(g, 1);
                }
            }
            if timer_tick(g, npc) <= 0 {
                let near = dist.ps2_le(Ps2F32::from_bits(EM06_NEAR_RANGE));
                let roll = rand_step(g) & 7;
                let combo = if near {
                    matches!(roll, 1 | 5 | 7)
                } else {
                    matches!(roll, 1 | 4 | 7)
                };
                if roll == 2 {
                    set_step(g, 4);
                } else if combo {
                    set_step(g, 2);
                } else {
                    g.write_u16(npc.wrapping_add(624), 30);
                }
            }
        }
        2 | 3 => {
            if step == 2 {
                ctrl_task_set(g, npc, 16);
                set_step(g, 3);
            }
            if ctrl_task_done(g, npc) {
                set_step(g, 0);
            }
        }
        4 => {
            ctrl_task_set(g, npc, 6);
            g.write_u16(npc.wrapping_add(624), 60);
            set_step(g, 5);
        }
        5 => {
            if timer_tick(g, npc) <= 0 {
                let s = if rand_step(g) & 1 != 0 { 2 } else { 0 };
                set_step(g, s);
            }
        }
        6 => {
            ctrl_task_set(g, npc, 5);
            g.write_u16(free.wrapping_add(22), 2);
            g.write_u32(free.wrapping_add(12), 0xbf80_0000); // -1.0
            g.write_u32(free.wrapping_add(16), 0x4120_0000); // 10.0
            set_step(g, 7);
        }
        7 if ctrl_task_done(g, npc) => set_step(g, 0),
        _ => {}
    }
    if g.read_u32(EVENT_FLAGS) & 2 != 0 {
        rno_jump(g, npc, 0x500);
        return;
    }
    if g.read_u64(npc.wrapping_add(32)) & 0x4000_0000 != 0
        || g.read_u64(npc.wrapping_add(40)) & 0x4000_0000 != 0
    {
        return;
    }
    let om = g.read_u32(free);
    let info = g.read_u32(om.wrapping_add(932));
    if g.read_i8(info.wrapping_add(44)) == 0 {
        rno_jump(g, npc, 0x100);
    }
}

pub fn em06_battle_run_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em06_battle_run(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
