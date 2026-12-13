//! Leaf batch 4, part 5: object/controller state setters, effect colours,
//! credits, salvo list and enemy weapon checks (0x3e2860..=0x40c020).
//!
//! Skipped (not ported): the `func_*` dispatchers 0x3e4630, 0x3e4670,
//! 0x3e4690, 0x3e46d0, 0x3e4880, 0x3e48a0, 0x3e48e0, 0x3e7390, 0x3e73b0,
//! 0x3e73f0, 0x3e88c0, 0x3e88f0, 0x3e9430, 0x3e9460, 0x3ea930, 0x3ea950,
//! 0x3ea990, 0x3f08a0, 0x3f0a30, 0x3f0a50, 0x3f0a90, 0x3f7670, 0x3fca10,
//! 0x4001f0 and 0x400310: they end in `jr $2` through a jump table.

use sor_ps2::Ps2F32;

use super::{a32, ret, VOID};
use crate::gen::GenPort;
use crate::guest::Guest;

/// The game's shared random seed (`lui 0x4f; -0x3d90`).
const RAND_SEED: u32 = 0x004e_c270;

/// The game's LCG step on [`RAND_SEED`]: stores and returns the new seed.
fn rand_step(g: &mut dyn Guest) -> u32 {
    let r = g.read_u32(RAND_SEED);
    let r = (r << 1).wrapping_add(r >> 31).wrapping_add(1) ^ 0x873c_a9e5;
    g.write_u32(RAND_SEED, r);
    r
}

/// Stores the four routine numbers `rno0..rno3` at 0x14..=0x17.
fn set_rno(g: &mut dyn Guest, this: u32, r: [u8; 4]) {
    for (k, v) in r.into_iter().enumerate() {
        g.write_u8(this.wrapping_add(0x14 + k as u32), v);
    }
}

// ---- om44 ----

/// `Om44_quit_prog` (0x3e2860): flags the object (0x10) and sets rno 2,1,0,0.
pub fn om44_quit_prog(g: &mut dyn Guest, this: u32) {
    let f = g.read_u8(this);
    g.write_u8(this, f | 0x10);
    set_rno(g, this, [2, 1, 0, 0]);
}

/// `om44_die` (0x3e2890): flags the object (0x10) and sets rno 2,1,0,0.
pub fn om44_die(g: &mut dyn Guest, this: u32) {
    om44_quit_prog(g, this);
}

// ---- ctrl31 ----

/// `ctrl3100_move_main` (0x3e4700): empty.
pub fn ctrl3100_move_main(_g: &mut dyn Guest, _this: u32) {}

// ---- area0c6 ----

/// `area0c6_lamp_fall_init` (0x3e5000): clears bits 18..=21 of the area flag
/// word at 0x55223c one by one; returns 1.
pub fn area0c6_lamp_fall_init(g: &mut dyn Guest) -> i32 {
    const FLAGS: u32 = 0x0055_223c;
    for bit in 18..22 {
        let v = g.read_u32(FLAGS);
        g.write_u32(FLAGS, v & !(1 << bit));
    }
    1
}

// ---- c_eff_anim ----

/// `classEFFANIM::reset` (0x3e55a0): zeroes the words at 0x0, 0x2c, 0x58.
pub fn effanim_reset(g: &mut dyn Guest, this: u32) {
    g.write_u32(this, 0);
    g.write_u32(this.wrapping_add(0x2c), 0);
    g.write_u32(this.wrapping_add(0x58), 0);
}

/// `classEFFANIM::init` (0x3e55b0): zeroes the words at 0x0, 0x2c, 0x58.
pub fn effanim_init(g: &mut dyn Guest, this: u32) {
    effanim_reset(g, this);
}

// ---- om5f / ctrl32 ----

/// `om5f_die` (0x3e5b80): sets rno 2,0,0,0.
pub fn om5f_die(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [2, 0, 0, 0]);
}

/// `ctrl32_move_die` (0x3e6f50): sets rno 2,0,0,0.
pub fn ctrl32_move_die(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [2, 0, 0, 0]);
}

// ---- ctrl33 ----

/// `ctrl33_move_die` (0x3e8780): empty.
pub fn ctrl33_move_die(_g: &mut dyn Guest, _this: u32) {}

/// `ctrl33_move_main` (0x3e8790): once the target (0x3b0) and the player
/// (0x4e6e60) are more than 300 apart in height, and the player is not in
/// the 0x04000000/0x8 states, sets the 0x4000 event flag (0x5233a4) and the
/// byte 0x52323f.
pub fn ctrl33_move_main(g: &mut dyn Guest, this: u32) {
    const EVENT: u32 = 0x0052_33a4;
    let tgt = g.read_u32(this.wrapping_add(0x3b0));
    let pl = g.read_u32(0x004e_6e60);
    if tgt == 0 || g.read_u32(EVENT) & 0x4000 != 0 {
        return;
    }
    let a = g.read_f32(tgt.wrapping_add(0x94));
    let b = g.read_f32(pl.wrapping_add(0x94));
    let mut d = b - a;
    if d.ps2_lt(Ps2F32::ZERO) {
        d = -d;
    }
    let mut hit = false;
    if g.read_u64(pl.wrapping_add(0x20)) & 0x0400_0000 == 0
        && !d.ps2_le(Ps2F32::from_bits(0x4396_0000))
    {
        hit = true;
    }
    if g.read_u64(pl.wrapping_add(0x30)) & 8 != 0 {
        hit = false;
    }
    if hit {
        let e = g.read_u32(EVENT);
        g.write_u8(0x0052_323f, 1);
        g.write_u32(EVENT, e | 0x4000);
    }
}

/// `ctrl33_init` (0x3e88e0): advances rno0.
pub fn ctrl33_init(g: &mut dyn Guest, this: u32) {
    let p = this.wrapping_add(0x14);
    let v = g.read_u8(p);
    g.write_u8(p, v.wrapping_add(1));
}

// ---- ctrl34 ----

/// `ctrl34_move_die` (0x3e8f40): sets byte 0x9a of the target (0x3b0) to 1.
pub fn ctrl34_move_die(g: &mut dyn Guest, this: u32) {
    let p = g.read_u32(this.wrapping_add(0x3b0));
    g.write_u8(p.wrapping_add(0x9a), 1);
}

/// `ctrl34_init` (0x3e9450): advances rno0.
pub fn ctrl34_init(g: &mut dyn Guest, this: u32) {
    ctrl33_init(g, this);
}

// ---- ctrl35 ----

/// `ctrl35_move_die` (0x3ea700): sets rno 2,0,0,0.
pub fn ctrl35_move_die(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [2, 0, 0, 0]);
}

// ---- omc4 ----

/// `Omc4_quit_prog` (0x3eb5c0): empty.
pub fn omc4_quit_prog(_g: &mut dyn Guest, _this: u32) {}

/// `omc4_die` (0x3eb5d0): sets rno 2,1,0,0.
pub fn omc4_die(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [2, 1, 0, 0]);
}

/// `omc4_init` (0x3eb720): sets rno 1,1,0,0, byte 0x795 = 0x80 and the
/// halfword 0x304 = 5.
pub fn omc4_init(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [1, 1, 0, 0]);
    g.write_u8(this.wrapping_add(0x795), 0x80);
    g.write_u16(this.wrapping_add(0x304), 5);
}

// ---- c_salvo_list ----

/// `classSALVO_LIST::complete_check` (0x3ec190): 1 if all 0xc0 salvo
/// entries (ids at 0x493b00, stride 2) are complete: with `mode` 0 bit 7 of
/// the per-id byte at 0x552011, otherwise the per-id bit in the bitset at
/// 0x551a74.
pub fn salvo_complete_check(g: &mut dyn Guest, _this: u32, mode: u64) -> i32 {
    let mut ids = 0x0049_3b00u32;
    if mode == 0 {
        for _ in 0..0xc0 {
            let id = g.read_u8(ids) as u32;
            let v = g.read_u8(0x0055_1c00u32.wrapping_add(id << 1).wrapping_add(0x411));
            if v & 0x80 == 0 {
                return 0;
            }
            ids = ids.wrapping_add(2);
        }
    } else {
        for _ in 0..0xc0 {
            let id = g.read_u8(ids) as u32;
            let w = g.read_u32(
                0x0055_1400u32
                    .wrapping_add((id >> 5) << 2)
                    .wrapping_add(0x674),
            );
            if w & (1 << (id & 0x1f)) == 0 {
                return 0;
            }
            ids = ids.wrapping_add(2);
        }
    }
    1
}

// ---- ctrl36 / ctrl37 ----

/// `ctrl36_init` (0x3f0860): sets rno0 = 1 (2 if the halfwords at 0x4be2e8
/// and 0x4be2f2 match), clears 0x15/0x18/0x1a and sets 0x3b0 = -1.
pub fn ctrl36_init(g: &mut dyn Guest, this: u32) {
    g.write_u8(this.wrapping_add(0x14), 1);
    g.write_u8(this.wrapping_add(0x15), 0);
    g.write_u8(this.wrapping_add(0x18), 0);
    g.write_u8(this.wrapping_add(0x1a), 0);
    g.write_u32(this.wrapping_add(0x3b0), u32::MAX);
    let a = g.read_u16(0x004b_e2e8);
    let b = g.read_u16(0x004b_e2f2);
    if a == b {
        g.write_u8(this.wrapping_add(0x14), 2);
    }
}

/// `ctrl37_move_die` (0x3f08c0): sets rno 2,0,0,0.
pub fn ctrl37_move_die(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [2, 0, 0, 0]);
}

/// `ctrl37_move_main` (0x3f08e0): counts the timer at 0x270 down; at zero
/// sets rno1..3 to 2,0,0.
pub fn ctrl37_move_main(g: &mut dyn Guest, this: u32) {
    let p = this.wrapping_add(0x270);
    let t = (g.read_i16(p) as i32).wrapping_sub(1);
    g.write_u16(p, t as u16);
    if t as i16 == 0 {
        g.write_u8(this.wrapping_add(0x15), 2);
        g.write_u8(this.wrapping_add(0x16), 0);
        g.write_u8(this.wrapping_add(0x17), 0);
    }
}

// ---- om54 / om29 ----

/// `om54_die` (0x3f0af0): sets rno 2,1,0,0.
pub fn om54_die(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [2, 1, 0, 0]);
}

/// `om29_die` (0x3f1070): sets rno 2,1,0,0.
pub fn om29_die(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [2, 1, 0, 0]);
}

// ---- c_shadow_ctrl ----

/// `classSHADOW_CTRL::init` (0x3f3a90): clears the word at 0x404.
pub fn shadow_ctrl_init(g: &mut dyn Guest, this: u32) {
    g.write_u32(this.wrapping_add(0x404), 0);
}

// ---- omc5 ----

/// `omc5_die` (0x3f3b40): sets rno 2,0,0,0.
pub fn omc5_die(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [2, 0, 0, 0]);
}

// ---- c_om ----

/// `omaf_wait` (0x3f4610): counts the set bits 0x94..=0x97 of the bitset at
/// 0x552230; while the counter at 0x781 is below that, bumps it and sets
/// rno 1,1,1,0.
pub fn omaf_wait(g: &mut dyn Guest, this: u32) {
    let mut n = 0u32;
    for k in 0..4u32 {
        let bit = k + 0x94;
        let w = g.read_u32(
            0x0055_1c00u32
                .wrapping_add((bit >> 5) << 2)
                .wrapping_add(0x630),
        );
        if w & (1 << (bit & 0x1f)) != 0 {
            n += 1;
        }
    }
    let p = this.wrapping_add(0x781);
    let c = g.read_u8(p);
    if (c as u32) < n {
        g.write_u8(p, c.wrapping_add(1));
        set_rno(g, this, [1, 1, 1, 0]);
    }
}

// ---- omb0 / omc2 ----

/// `omb0_die` (0x3f49e0): sets rno 2,1,0,0.
pub fn omb0_die(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [2, 1, 0, 0]);
}

/// `Omc2_after_prog` (0x3f5240): empty.
pub fn omc2_after_prog(_g: &mut dyn Guest, _this: u32) {}

// ---- c_battle_select_task ----

/// `classBATTLE_SELECT_TASK::get_battle_select_num` (0x3f7060): counts the
/// selected battles (byte 0x25 of each 8-byte entry, by the index list at
/// 0x494250, stride 16, ended by a negative index) in group `grp`'s table
/// (0x551400 + 0x180 * group), or in all four groups if `grp` < 0.
pub fn get_battle_select_num(g: &mut dyn Guest, _this: u32, grp: u64) -> i8 {
    let grp = grp as u8 as i8 as i32;
    let mut n: i8 = 0;
    let mut tab = 0x0055_1400u32;
    let first = g.read_i16(0x0049_4250) as i32;
    for j in 0..4 {
        if grp == j || grp < 0 {
            let mut list = 0x0049_4250u32;
            let mut idx = first;
            while idx >= 0 {
                let v = g.read_u8(tab.wrapping_add((idx as u32) << 3).wrapping_add(0x25));
                if v != 0 {
                    n = n.wrapping_add(1);
                }
                list = list.wrapping_add(0x10);
                idx = g.read_i16(list) as i32;
            }
        }
        tab = tab.wrapping_add(0x180);
    }
    n
}

// ---- c_efc_col ----

/// Scales one colour byte by a float factor: `min(int(f * b), cap)`.
fn efc_scale(g: &mut dyn Guest, fa: u32, ba: u32, cap: i32) -> u8 {
    let b = g.read_u8(ba);
    let f = g.read_f32(fa);
    let v = (f * Ps2F32::from_i32(b as i32)).to_i32();
    (if v < cap + 1 { v } else { cap }) as u8
}

/// `classEFC_COLOR::efc_col_set` (0x3f7270): colour type 0 copies colour
/// word `col` to the effect (0x20); type 2 scales the effect's RGBA by the
/// factor row `col & 0xffffff` (row 10 for row 1 when `sub` >= 2), clamping
/// RGB to 255 and A to 127.
pub fn efc_col_set(g: &mut dyn Guest, this: u32, eff: u32, col: u64, sub: u64) {
    let c = col as u32;
    // `lui 0xff00` sign-extends, so the mask keeps the upper register half.
    let m = col & 0xffff_ffff_ff00_0000;
    if m == 0x0200_0000 {
        let mut row = (col & 0x00ff_ffff) as u32;
        if row == 1 && sub >= 2 {
            row = 10;
        }
        let base = (row << 4).wrapping_add(this);
        let e = eff.wrapping_add(0x20);
        for k in 0..3u32 {
            let v = efc_scale(g, base.wrapping_add(0x14 + 4 * k), e.wrapping_add(k), 0xff);
            g.write_u8(e.wrapping_add(k), v);
        }
        let f = g.read_f32(base.wrapping_add(0x20));
        let b = g.read_u8(eff.wrapping_add(0x23));
        let v = (f * Ps2F32::from_i32(b as i32)).to_i32();
        let v = if v < 0x80 { v } else { 0x7f };
        g.write_u8(eff.wrapping_add(0x23), v as u8);
    } else if m == 0 {
        let v = g.read_u32(this.wrapping_add(c << 2));
        g.write_u32(eff.wrapping_add(0x20), v);
    }
}

/// `classEFC_COLOR::init` (0x3f7410): copies five base colours from the
/// colour table (0x4935c0) and sets all 72 factor floats to 1.0.
pub fn efc_color_init(g: &mut dyn Guest, this: u32) {
    let t = g.read_u32(0x0049_35c0);
    for (src, dst) in [
        (0x0, 0x0),
        (0x4, 0x4),
        (0x8, 0xc),
        (0x14, 0x8),
        (0x2c, 0x10),
    ] {
        let p = g.read_u32(t.wrapping_add(src));
        let v = g.read_u32(p.wrapping_add(8));
        g.write_u32(this.wrapping_add(dst), v);
    }
    let mut p = this;
    for _ in 0..3 {
        for off in (0x14..=0x70u32).step_by(4) {
            g.write_u32(p.wrapping_add(off), 0x3f80_0000);
        }
        p = p.wrapping_add(0x60);
    }
}

// ---- ctrl38 ----

/// `ctrl38_init` (0x3f7650): sets rno0 = 1 and clears 0x15 and 0x18.
pub fn ctrl38_init(g: &mut dyn Guest, this: u32) {
    g.write_u8(this.wrapping_add(0x14), 1);
    g.write_u8(this.wrapping_add(0x15), 0);
    g.write_u8(this.wrapping_add(0x18), 0);
}

// ---- c_credit_task ----

/// Credit-line hold time: 25 frames at language/mode 2 (0x551402), else 30.
fn credit_wait(g: &mut dyn Guest) -> u32 {
    if g.read_u8(0x0055_1402) == 2 {
        0x19
    } else {
        0x1e
    }
}

/// Entry `field` (0, 2 or 4) of the credit layout row for the work's line.
fn credit_row(g: &mut dyn Guest, w: u32, base: u32) -> i32 {
    let line = g.read_u32(w.wrapping_add(0x10));
    let i = g.read_i8(line.wrapping_add(5)) as i32;
    g.read_i16(base.wrapping_add((i << 3) as u32)) as i32
}

/// `classCREDIT_TASK::work_move01` (0x3f7a80): one credit line's state
/// machine (0 setup, 1 fade in, 2 hold, 3 fade out) on its timer (0xc) and
/// alpha (0x3, steps of 3).
pub fn credit_work_move01(g: &mut dyn Guest, _this: u32, w: u32) {
    let st = g.read_u8(w.wrapping_add(1));
    let timer = w.wrapping_add(0xc);
    match st {
        0 => {
            g.write_u8(w.wrapping_add(1), 1);
            let t = credit_wait(g);
            g.write_u32(timer, t);
            g.write_u8(w.wrapping_add(3), 0);
            let x = credit_row(g, w, 0x0049_4480);
            g.write_u16(w.wrapping_add(4), (x << 3) as u16);
            let y = credit_row(g, w, 0x0049_4482);
            g.write_u16(w.wrapping_add(6), (y << 3) as u16);
        }
        1 => {
            let t = g.read_u32(timer).wrapping_sub(1);
            g.write_u32(timer, t);
            let a = g.read_u8(w.wrapping_add(3));
            if a < 0x80 {
                g.write_u8(w.wrapping_add(3), a.wrapping_add(3));
            }
            if g.read_i32(timer) > 0 {
                return;
            }
            let s = g.read_u8(w.wrapping_add(1));
            g.write_u8(w.wrapping_add(1), s.wrapping_add(1));
            let t = if g.read_u8(0x0055_1402) == 2 {
                let x = credit_row(g, w, 0x0049_4484).wrapping_mul(5);
                let hi = ((0x2aaa_aaabi64 * x as i64) >> 32) as i32;
                hi.wrapping_add(((x as u32) >> 31) as i32)
            } else {
                credit_row(g, w, 0x0049_4484)
            };
            g.write_u32(timer, t as u32);
        }
        2 => {
            let t = g.read_u32(timer).wrapping_sub(1);
            g.write_u32(timer, t);
            if g.read_i32(timer) > 0 {
                return;
            }
            let s = g.read_u8(w.wrapping_add(1));
            g.write_u8(w.wrapping_add(1), s.wrapping_add(1));
            let t = credit_wait(g);
            g.write_u32(timer, t);
        }
        3 => {
            let t = g.read_u32(timer).wrapping_sub(1);
            g.write_u32(timer, t);
            let a = g.read_u8(w.wrapping_add(3));
            if a != 0 {
                g.write_u8(w.wrapping_add(3), a.wrapping_sub(3));
            }
            if g.read_i32(timer) > 0 {
                return;
            }
            if g.read_i8(w) != 0 {
                g.write_u8(w, 0);
            }
        }
        _ => {}
    }
}

// ---- omc1 ----

/// `omc1_move00` (0x3fc910): when active (0x18), sub-state 0 arms a random
/// 48..=79 frame timer (0x270) and moves on; sub-state 1 counts it down and
/// then sets rno2 = 1, rno3 = 0.
pub fn omc1_move00(g: &mut dyn Guest, this: u32) {
    if g.read_u8(this.wrapping_add(0x18)) == 0 {
        return;
    }
    let s = g.read_u8(this.wrapping_add(0x17));
    let tp = this.wrapping_add(0x270);
    if s == 1 {
        let t = g.read_i16(tp) as i32;
        g.write_u16(tp, t.wrapping_sub(1) as u16);
        if t <= 0 {
            g.write_u8(this.wrapping_add(0x16), 1);
            g.write_u8(this.wrapping_add(0x17), 0);
        }
    } else if s == 0 {
        g.write_u8(this.wrapping_add(0x17), 1);
        let r = rand_step(g);
        g.write_u16(tp, ((r & 0x1f) + 0x30) as u16);
    }
}

/// `omc1_move_init` (0x3fca30): sets rno 1,1,0,0, clears the timer (0x270),
/// sets 0xb0 = -0x400 and copies 0x76c to 0x780 when non-zero.
pub fn omc1_move_init(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [1, 1, 0, 0]);
    g.write_u16(this.wrapping_add(0x270), 0);
    g.write_u16(this.wrapping_add(0xb0), 0xfc00);
    let v = g.read_u32(this.wrapping_add(0x76c));
    if v != 0 {
        g.write_u32(this.wrapping_add(0x780), v);
    }
}

// ---- ctrl39 / ctrl3a ----

/// `ctrl39_init` (0x4001d0): sets rno 1,0,0,0.
pub fn ctrl39_init(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [1, 0, 0, 0]);
}

/// `ctrl3a_init` (0x4002f0): sets rno 1,0,0,0.
pub fn ctrl3a_init(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [1, 0, 0, 0]);
}

// ---- om0f / om0c ----

/// `Om0f_quit_prog` (0x400330): empty.
pub fn om0f_quit_prog(_g: &mut dyn Guest, _this: u32) {}

/// `om0f_die` (0x400340): sets rno 2,1,0,0.
pub fn om0f_die(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [2, 1, 0, 0]);
}

/// `om0f_move` (0x400360): while rno2 is 0, clears bit 1 of 0x1b if bit 1
/// of 0x6 is set, else sets 0x1b = 2; always counts 0x270 up.
pub fn om0f_move(g: &mut dyn Guest, this: u32) {
    if g.read_u8(this.wrapping_add(0x16)) == 0 {
        let p = this.wrapping_add(0x1b);
        if g.read_u16(this.wrapping_add(6)) & 2 != 0 {
            let v = g.read_u8(p);
            g.write_u8(p, v & 0xfd);
        } else {
            g.write_u8(p, 2);
        }
    }
    om0c_move(g, this);
}

/// `om0c_move` (0x400540): counts the halfword at 0x270 up.
pub fn om0c_move(g: &mut dyn Guest, this: u32) {
    let p = this.wrapping_add(0x270);
    let v = g.read_u16(p);
    g.write_u16(p, v.wrapping_add(1));
}

// ---- emfa ----

/// `emfa_wep_type_ck` (0x401390): weapon type: 3/4 by bits 50/51 of the
/// held weapon's flags (0x51c -> 0x4e8), 2 for another held weapon, 1 if
/// only 0x520 is set, else 0.
pub fn emfa_wep_type_ck(g: &mut dyn Guest, this: u32) -> u8 {
    let wep = g.read_u32(this.wrapping_add(0x51c));
    let other = g.read_u32(this.wrapping_add(0x520));
    if wep != 0 {
        let f = g.read_u64(wep.wrapping_add(0x4e8));
        if f & (4 << 48) != 0 {
            3
        } else if f & (8 << 48) != 0 {
            4
        } else {
            2
        }
    } else if other != 0 {
        1
    } else {
        0
    }
}

/// `emfa_oiuchi_ck` (0x408e90): if a follow-up attack is pending (0x9b6),
/// its timer (0x9b4) is out and the target (0x514) is down (flag 0x8 at
/// 0x30), starts it: action 0x1f, timer 240 + rand % 180; returns 1.
pub fn emfa_oiuchi_ck(g: &mut dyn Guest, this: u32) -> u8 {
    let w = this.wrapping_add(0x9a0);
    if g.read_u8(this.wrapping_add(0x9b6)) == 0 || g.read_i16(w.wrapping_add(0x14)) != 0 {
        return 0;
    }
    let t = g.read_u32(this.wrapping_add(0x514));
    if t == 0 || g.read_u64(t.wrapping_add(0x30)) & 8 == 0 {
        return 0;
    }
    g.write_u8(this.wrapping_add(0x9b6), 0);
    g.write_u8(this.wrapping_add(0x738), 0x1f);
    g.write_u8(this.wrapping_add(0x739), 0);
    g.write_u8(this.wrapping_add(0x73a), 0);
    g.write_u8(this.wrapping_add(0x73b), 0);
    let r = rand_step(g);
    g.write_u16(w.wrapping_add(0x14), ((r % 180) + 0xf0) as u16);
    1
}

/// `emfa_wep_chg_ck` (0x409500): weapon-change state (0x9b9) versus the
/// held weapon's kind (0x51c -> 0x4e8 & 3); updates 0x9b9 and returns 1 on
/// a change.
pub fn emfa_wep_chg_ck(g: &mut dyn Guest, this: u32) -> u8 {
    let st = g.read_u8(this.wrapping_add(0x9b9));
    let wep = g.read_u32(this.wrapping_add(0x51c));
    let sp = this.wrapping_add(0x9b9);
    match st {
        2 => {
            if wep == 0 {
                g.write_u8(sp, 0);
                return 1;
            }
            if g.read_u64(wep.wrapping_add(0x4e8)) & 3 == 1 {
                g.write_u8(sp, 1);
                return 1;
            }
            0
        }
        1 => {
            if wep == 0 {
                g.write_u8(sp, 0);
                return 1;
            }
            if g.read_u64(wep.wrapping_add(0x4e8)) & 3 == 3 {
                g.write_u8(sp, 2);
                return 1;
            }
            0
        }
        0 => {
            if wep == 0 {
                return 0;
            }
            match g.read_u64(wep.wrapping_add(0x4e8)) & 3 {
                3 => {
                    g.write_u8(sp, 2);
                    1
                }
                1 => {
                    g.write_u8(sp, 1);
                    1
                }
                _ => 0,
            }
        }
        _ => 0,
    }
}

// ---- area201 / area206 ----

/// `area201_prog` (0x40c010): empty.
pub fn area201_prog(_g: &mut dyn Guest, _this: u32, _n: u32) {}

/// `area206_chain_gravity_add` (0x40c020): adds `dy` to the y (0x4) of
/// every joint of every non-fixed chain of object `idx` (table 0x53e340).
pub fn area206_chain_gravity_add(g: &mut dyn Guest, idx: u32, dy: Ps2F32) {
    let obj = g.read_u32(0x0053_e340u32.wrapping_add(idx << 2));
    let ch = g.read_u32(obj.wrapping_add(0x22c));
    if ch == 0 {
        return;
    }
    let hdr = g.read_u32(ch.wrapping_add(8));
    let n = g.read_u8(hdr.wrapping_add(4)) as i32;
    for k in 0..n {
        let tab = g.read_u32(ch.wrapping_add(8));
        let c = g.read_u32(tab.wrapping_add((k as u32) << 2).wrapping_add(0x10));
        if g.read_u8(c) & 1 != 0 {
            continue;
        }
        let m = g.read_u8(c.wrapping_add(3)) as u32;
        for j in 0..m {
            let p = g.read_u32(c.wrapping_add(0x20 + (j << 2)));
            let y = g.read_f32(p.wrapping_add(4));
            g.write_f32(p.wrapping_add(4), y + dy);
        }
    }
}

type R = (u64, Ps2F32);

macro_rules! void1 {
    ($addr:expr, $name:expr, $f:path) => {
        GenPort {
            addr: $addr,
            name: $name,
            run: |g, i, _| -> R {
                $f(g, a32(i, 0));
                VOID
            },
        }
    };
}

pub const PORTS: &[GenPort] = &[
    void1!(0x3e2860, "Om44_quit_prog__FP7classOM", om44_quit_prog),
    void1!(0x3e2890, "om44_die__FP7classOM", om44_die),
    void1!(
        0x3e4700,
        "ctrl3100_move_main__FP9classCTRL",
        ctrl3100_move_main
    ),
    GenPort {
        addr: 0x3e5000,
        name: "area0c6_lamp_fall_init__Fv",
        run: |g, _, _| -> R { ret(area0c6_lamp_fall_init(g)) },
    },
    void1!(0x3e55a0, "reset__12classEFFANIMFv", effanim_reset),
    void1!(0x3e55b0, "init__12classEFFANIMFv", effanim_init),
    void1!(0x3e5b80, "om5f_die__FP7classOM", om5f_die),
    void1!(0x3e6f50, "ctrl32_move_die__FP9classCTRL", ctrl32_move_die),
    void1!(0x3e8780, "ctrl33_move_die__FP9classCTRL", ctrl33_move_die),
    void1!(0x3e8790, "ctrl33_move_main__FP9classCTRL", ctrl33_move_main),
    void1!(0x3e88e0, "ctrl33_init__FP9classCTRL", ctrl33_init),
    void1!(0x3e8f40, "ctrl34_move_die__FP9classCTRL", ctrl34_move_die),
    void1!(0x3e9450, "ctrl34_init__FP9classCTRL", ctrl34_init),
    void1!(0x3ea700, "ctrl35_move_die__FP9classCTRL", ctrl35_move_die),
    void1!(0x3eb5c0, "Omc4_quit_prog__FP7classOM", omc4_quit_prog),
    void1!(0x3eb5d0, "omc4_die__FP7classOM", omc4_die),
    void1!(0x3eb720, "omc4_init__FP7classOM", omc4_init),
    GenPort {
        addr: 0x3ec190,
        name: "complete_check__15classSALVO_LISTFUc",
        run: |g, i, _| -> R { ret(salvo_complete_check(g, a32(i, 0), i[1])) },
    },
    void1!(0x3f0860, "ctrl36_init__FP9classCTRL", ctrl36_init),
    void1!(0x3f08c0, "ctrl37_move_die__FP9classCTRL", ctrl37_move_die),
    void1!(0x3f08e0, "ctrl37_move_main__FP9classCTRL", ctrl37_move_main),
    void1!(0x3f0af0, "om54_die__FP7classOM", om54_die),
    void1!(0x3f1070, "om29_die__FP7classOM", om29_die),
    void1!(0x3f3a90, "init__16classSHADOW_CTRLFv", shadow_ctrl_init),
    void1!(0x3f3b40, "omc5_die__FP7classOM", omc5_die),
    void1!(0x3f4610, "omaf_wait__FP7classOM", omaf_wait),
    void1!(0x3f49e0, "omb0_die__FP7classOM", omb0_die),
    void1!(0x3f5240, "Omc2_after_prog__FP7classOM", omc2_after_prog),
    GenPort {
        addr: 0x3f7060,
        name: "get_battle_select_num__23classBATTLE_SELECT_TASKFSc",
        run: |g, i, _| -> R { ret(get_battle_select_num(g, a32(i, 0), i[1]) as i32) },
    },
    GenPort {
        addr: 0x3f7270,
        name: "efc_col_set__14classEFC_COLORFP11classEFFECTUiUi",
        run: |g, i, _| -> R {
            efc_col_set(g, a32(i, 0), a32(i, 1), i[2], i[3]);
            VOID
        },
    },
    void1!(0x3f7410, "init__14classEFC_COLORFv", efc_color_init),
    void1!(0x3f7650, "ctrl38_init__FP9classCTRL", ctrl38_init),
    GenPort {
        addr: 0x3f7a80,
        name: "work_move01__16classCREDIT_TASKFP12_CREDIT_WORK",
        run: |g, i, _| -> R {
            credit_work_move01(g, a32(i, 0), a32(i, 1));
            VOID
        },
    },
    void1!(0x3fc910, "omc1_move00__FP7classOM", omc1_move00),
    void1!(0x3fca30, "omc1_move_init__FP7classOM", omc1_move_init),
    void1!(0x4001d0, "ctrl39_init__FP9classCTRL", ctrl39_init),
    void1!(0x4002f0, "ctrl3a_init__FP9classCTRL", ctrl3a_init),
    void1!(0x400330, "Om0f_quit_prog__FP7classOM", om0f_quit_prog),
    void1!(0x400340, "om0f_die__FP7classOM", om0f_die),
    void1!(0x400360, "om0f_move__FP7classOM", om0f_move),
    void1!(0x400540, "om0c_move__FP7classOM", om0c_move),
    GenPort {
        addr: 0x401390,
        name: "emfa_wep_type_ck__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(emfa_wep_type_ck(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x408e90,
        name: "emfa_oiuchi_ck__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(emfa_oiuchi_ck(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x409500,
        name: "emfa_wep_chg_ck__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(emfa_wep_chg_ck(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x40c010,
        name: "area201_prog__FP9classAREAi",
        run: |g, i, _| -> R {
            area201_prog(g, a32(i, 0), a32(i, 1));
            VOID
        },
    },
    GenPort {
        addr: 0x40c020,
        name: "area206_chain_gravity_add__Fif",
        run: |g, i, f| -> R {
            area206_chain_gravity_add(g, a32(i, 0), f[0]);
            VOID
        },
    },
];

/// Ported but not yet verified by port-check (see the batch report in
/// `leaf4.rs`). Not registered, so they do not count as ported.
pub const PENDING: &[GenPort] = &[];
