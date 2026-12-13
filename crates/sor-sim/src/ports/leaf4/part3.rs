//! Batch 4, part 3: `ctrl26` (Zed/Ged combo control), `classSALVO_CHECK`
//! counters, small `om*`/`ctrl28` state setters, `classPARTICLE`, the `emf3`
//! enemy AI checks and `classSHADOW::packet_scr_draw`.
//!
//! Skipped (end in a `jr` through a jump table, not `$ra`): 0x3ab9f0,
//! 0x3abb00, 0x3ae110, 0x3aeb20, 0x3af2d0, 0x3b9b00, 0x3b9b40, 0x3b9b60,
//! 0x3b9ba0, 0x3bcdd0, 0x3bd260, 0x3bed70.

use sor_ps2::Ps2F32;

use super::{a32, ret, ret_u, VOID};
use crate::gen::GenPort;
use crate::guest::Guest;

/// The game's LCG state word (`lui $1,0x4f; lw -0x3d90($1)`).
const RNG_STATE: u32 = 0x004e_c270;

/// Steps the game's LCG at [`RNG_STATE`]: load, step, store, return the new
/// value.
fn rng_next(g: &mut dyn Guest) -> u32 {
    let r = g.read_u32(RNG_STATE);
    let n = (r << 1).wrapping_add(r >> 31).wrapping_add(1) ^ 0x873c_a9e5;
    g.write_u32(RNG_STATE, n);
    n
}

// ---- ctrl26 ----

/// `ctrl26` combo store: Ged's then Zed's `m0c` byte, then the free work's
/// `m2a` short, all set to `v`.
fn combo_set(g: &mut dyn Guest, fw: u32, zed: u32, ged: u32, v: u8) {
    g.write_u8(ged.wrapping_add(0xc), v);
    g.write_u8(zed.wrapping_add(0xc), v);
    g.write_u16(fw.wrapping_add(0x2a), v as u16);
}

/// `ctrl26_combo_inside_think_inside_outside` (0x3ab430): picks combo 7 once
/// the 1080-frame timer is full, else combo 4 once the 720-frame one is.
pub fn ctrl26_combo_inside_think_inside_outside(g: &mut dyn Guest, this: u32, zed: u32, ged: u32) {
    let fw = g.read_u32(this.wrapping_add(0x3a4));
    let zf = zed.wrapping_add(0x9a0);
    let gf = ged.wrapping_add(0x9a0);
    if g.read_i16(fw.wrapping_add(0x26)) >= 0x438 {
        combo_set(g, fw, zf, gf, 7);
        return;
    }
    if g.read_i16(fw.wrapping_add(0x24)) >= 0x2d0 {
        combo_set(g, fw, zf, gf, 4);
    }
}

/// `ctrl26_combo_inside_think_inside_inside` (0x3ab490): combo 4 once the
/// 720-frame timer is full, else (if armed) 1 when both are within 600 of
/// the target, 2 otherwise.
pub fn ctrl26_combo_inside_think_inside_inside(g: &mut dyn Guest, this: u32, zed: u32, ged: u32) {
    let fw = g.read_u32(this.wrapping_add(0x3a4));
    let zf = zed.wrapping_add(0x9a0);
    let gf = ged.wrapping_add(0x9a0);
    if g.read_i16(fw.wrapping_add(0x24)) >= 0x2d0 {
        combo_set(g, fw, zf, gf, 4);
        return;
    }
    if g.read_i16(fw.wrapping_add(0x20)) <= 0 {
        return;
    }
    let near = Ps2F32::from_bits(0x4416_0000); // 600.0
    if g.read_f32(zf.wrapping_add(0x10)).ps2_lt(near)
        && g.read_f32(gf.wrapping_add(0x10)).ps2_lt(near)
    {
        combo_set(g, fw, zf, gf, 1);
        return;
    }
    combo_set(g, fw, zf, gf, 2);
}

/// `zedged_timer_control` (0x3ab530): arms/disarms the Zed/Ged edge timers
/// and advances the 720/1080-frame counters and the 480-frame reload timer.
pub fn zedged_timer_control(g: &mut dyn Guest, this: u32, flag: u8) {
    let fw = g.read_u32(this.wrapping_add(0x3a4));
    let zed = g.read_u32(fw.wrapping_add(0x8)).wrapping_add(0x9a0);
    let ged = g.read_u32(fw.wrapping_add(0xc)).wrapping_add(0x9a0);
    if flag == 3 {
        if g.read_u8(fw.wrapping_add(0x2d)) != 3 {
            g.write_u8(fw.wrapping_add(0x29), 1);
            g.write_u16(fw.wrapping_add(0x24), 0);
            g.write_u8(fw.wrapping_add(0x28), 0);
            g.write_u8(ged.wrapping_add(0xe), 1);
            g.write_u8(zed.wrapping_add(0xe), 1);
            let r = rng_next(g);
            g.write_u8(zed.wrapping_add(0xf), (r & 1) as u8);
            let r = rng_next(g);
            g.write_u8(ged.wrapping_add(0xf), (r & 1) as u8);
        }
    } else if flag == 0 && g.read_u8(fw.wrapping_add(0x2d)) != 0 {
        g.write_u8(fw.wrapping_add(0x28), 1);
        g.write_u16(fw.wrapping_add(0x26), 0);
        g.write_u8(fw.wrapping_add(0x29), 0);
        g.write_u8(ged.wrapping_add(0xe), 0);
        g.write_u8(zed.wrapping_add(0xe), 0);
    }
    g.write_u8(fw.wrapping_add(0x2d), flag);
    if g.read_u8(fw.wrapping_add(0x28)) != 0 {
        let t = g.read_i16(fw.wrapping_add(0x24));
        if t < 0x2d0 {
            g.write_u16(fw.wrapping_add(0x24), t.wrapping_add(1) as u16);
        }
    }
    if g.read_u8(fw.wrapping_add(0x29)) != 0 {
        let t = g.read_i16(fw.wrapping_add(0x26));
        if t < 0x438 {
            g.write_u16(fw.wrapping_add(0x26), t.wrapping_add(1) as u16);
        }
    }
    let t = g.read_u16(fw.wrapping_add(0x22));
    if t != 0 {
        g.write_u16(fw.wrapping_add(0x22), t.wrapping_sub(1));
    } else if g.read_u8(zed.wrapping_add(0xd)) != 0 && g.read_u8(ged.wrapping_add(0xd)) != 0 {
        g.write_u16(fw.wrapping_add(0x22), 0x1e0);
    }
}

/// `ctrl26_move_init` (0x3ab9d0): next routine step, clears three free-work
/// flags.
pub fn ctrl26_move_init(g: &mut dyn Guest, this: u32) {
    let r = g.read_u8(this.wrapping_add(0x15));
    let fw = g.read_u32(this.wrapping_add(0x3a4));
    g.write_u8(this.wrapping_add(0x15), r.wrapping_add(1));
    g.write_u8(fw.wrapping_add(0x30), 0);
    g.write_u8(fw.wrapping_add(0x2f), 0);
    g.write_u8(fw.wrapping_add(0x2e), 0);
}

// ---- c_recovered (classSALVO_CHECK count checks) ----

/// Shared body of the `*_count_check` functions: while the cool-down byte at
/// `timer` is not positive, reset the count and reload the cool-down with
/// `reload`; otherwise count up to 127. Returns the count.
fn count_check(g: &mut dyn Guest, this: u32, timer: u32, reload: u8) -> i32 {
    let t = this.wrapping_add(timer);
    let c = this.wrapping_add(timer + 1);
    if g.read_i8(t) <= 0 {
        g.write_u8(c, 0);
        g.write_u8(t, reload);
    } else {
        let n = g.read_i8(c);
        if n < 0x7f {
            g.write_u8(c, n.wrapping_add(1) as u8);
        }
    }
    g.read_i8(c) as i32
}

/// `classSALVO_CHECK::domino_count_check` (0x3af420): domino counter, 10-frame window.
pub fn domino_count_check(g: &mut dyn Guest, this: u32) -> i32 {
    count_check(g, this, 0x72a, 10)
}

/// `classSALVO_CHECK::pressed_count_check` (0x3af460): pressed counter, 20-frame window.
pub fn pressed_count_check(g: &mut dyn Guest, this: u32) -> i32 {
    count_check(g, this, 0x726, 20)
}

/// `classSALVO_CHECK::into_flame_count_check` (0x3af4a0): into-flame counter, 20-frame window.
pub fn into_flame_count_check(g: &mut dyn Guest, this: u32) -> i32 {
    count_check(g, this, 0x724, 20)
}

/// `classSALVO_CHECK::lift_off_count_check` (0x3af4e0): lift-off counter, 10-frame window.
pub fn lift_off_count_check(g: &mut dyn Guest, this: u32) -> i32 {
    count_check(g, this, 0x722, 10)
}

// ---- c_salvo_check ----

/// Shared body of the `*_counter_up` functions: saturating byte increment
/// (to 255), returns the re-loaded counter.
fn counter_up(g: &mut dyn Guest, this: u32, off: u32) -> u32 {
    let p = this.wrapping_add(off);
    let n = g.read_u8(p);
    if n < 0xff {
        g.write_u8(p, n + 1);
    }
    g.read_u8(p) as u32
}

/// `classSALVO_CHECK::bird_kill_counter_up` (0x3af520): counts bird kills.
pub fn bird_kill_counter_up(g: &mut dyn Guest, this: u32) -> u32 {
    counter_up(g, this, 0x72d)
}

/// `classSALVO_CHECK::decius_nail_counter_up` (0x3af540): counts Decius nails.
pub fn decius_nail_counter_up(g: &mut dyn Guest, this: u32) -> u32 {
    counter_up(g, this, 0x72c)
}

/// `classSALVO_CHECK::om30_break_counter_up` (0x3af560): counts om30 breaks.
pub fn om30_break_counter_up(g: &mut dyn Guest, this: u32) -> u32 {
    counter_up(g, this, 0x729)
}

/// `classSALVO_CHECK::throw_in_counter_up` (0x3af580): counts throw-ins.
pub fn throw_in_counter_up(g: &mut dyn Guest, this: u32) -> u32 {
    counter_up(g, this, 0x728)
}

/// `classSALVO_CHECK::throw_hit_counter_up` (0x3af5a0): counts throw hits.
pub fn throw_hit_counter_up(g: &mut dyn Guest, this: u32) -> u32 {
    counter_up(g, this, 0x721)
}

/// `classSALVO_CHECK::fury_counter_up` (0x3af5c0): counts fury hits.
pub fn fury_counter_up(g: &mut dyn Guest, this: u32) -> u32 {
    counter_up(g, this, 0x720)
}

/// `classSALVO_CHECK::fracture_counter_up` (0x3af5e0): counts fractures.
pub fn fracture_counter_up(g: &mut dyn Guest, this: u32) -> u32 {
    counter_up(g, this, 0x71e)
}

/// `classSALVO_CHECK::chop_counter_up` (0x3af600): counts chops.
pub fn chop_counter_up(g: &mut dyn Guest, this: u32) -> u32 {
    counter_up(g, this, 0x71d)
}

/// `Pr_throw_atck_om_by_pl_check` (0x3af620): the thrower at +0x480 if the
/// object's hit bits (+0x30) match `mask`, else null.
pub fn pr_throw_atck_om_by_pl_check(g: &mut dyn Guest, om: u32, mask: u64) -> u32 {
    if g.read_u64(om.wrapping_add(0x30)) & mask != 0 {
        let p = g.read_u32(om.wrapping_add(0x480));
        if p != 0 {
            return p;
        }
    }
    0
}

/// `Pr_atck_om_by_pl_check` (0x3af660): 1 if the object's hit bits match
/// `mask` and an attacker is recorded at +0x47c.
pub fn pr_atck_om_by_pl_check(g: &mut dyn Guest, om: u32, mask: u64) -> i32 {
    if g.read_u64(om.wrapping_add(0x30)) & mask != 0 && g.read_u32(om.wrapping_add(0x47c)) != 0 {
        return 1;
    }
    0
}

/// Shared test of the two `Pr_*_by_pl_check` enemy variants: hit bits match,
/// state below 4, a recorded attacker at `who`, and `kind` is -1 or the
/// enemy's kind byte. Returns the attacker word, or 0.
fn by_pl_check(g: &mut dyn Guest, em: u32, mask: u64, kind: i64, who: u32) -> u32 {
    if g.read_u64(em.wrapping_add(0x30)) & mask == 0 {
        return 0;
    }
    if g.read_u8(em.wrapping_add(0x450)) >= 4 {
        return 0;
    }
    let p = g.read_u32(em.wrapping_add(who));
    if p == 0 {
        return 0;
    }
    if kind != -1 && g.read_i8(em.wrapping_add(0x77c)) as i64 != kind {
        return 0;
    }
    p
}

/// `Pr_throw_atck_by_pl_check` (0x3af6a0): the thrower (+0x480) of an enemy
/// hit by `mask`, filtered by kind (-1 = any), or null.
pub fn pr_throw_atck_by_pl_check(g: &mut dyn Guest, em: u32, mask: u64, kind: i64) -> u32 {
    by_pl_check(g, em, mask, kind, 0x480)
}

/// `Pr_atck_by_pl_check` (0x3af700): 1 if the enemy was hit by `mask` from a
/// recorded attacker (+0x47c), filtered by kind (-1 = any).
pub fn pr_atck_by_pl_check(g: &mut dyn Guest, em: u32, mask: u64, kind: i64) -> i32 {
    (by_pl_check(g, em, mask, kind, 0x47c) != 0) as i32
}

/// `classSALVO_CHECK::chain_timer_max_get` (0x3affb0): the chain window in
/// frames, table byte (indexed by the difficulty byte) * 300 / 100.
pub fn chain_timer_max_get(g: &mut dyn Guest, _this: u32) -> i16 {
    // Index byte at 0x4be304; table at $gp-0x6fa8 = 0x4b1ac8.
    let i = g.read_u8(0x004b_e304) as u32;
    let b = g.read_u8(0x004b_1ac8u32.wrapping_add(i)) as i32;
    let x = ((b << 4).wrapping_sub(b) * 5) << 2; // b * 300
    let hi = ((0x51eb_851fi64 * x as i64) >> 32) as i32;
    let q = (hi >> 5).wrapping_add((x as u32 >> 31) as i32);
    q as i16
}

/// `classSALVO_CHECK::salvo_stack_check` (0x3b0c10): 1 if the salvo stack
/// count (+0xc5c) is non-zero.
pub fn salvo_stack_check(g: &mut dyn Guest, this: u32) -> i32 {
    (g.read_i16(this.wrapping_add(0xc5c)) != 0) as i32
}

// ---- salvo_check_opt ----

/// `classSALVO_CHECK::init` (0x3b0e70): clears all counters and the
/// 256-entry flag table, sets the 256 weights to 1.
pub fn salvo_check_init(g: &mut dyn Guest, this: u32) {
    for off in [
        0x71d, 0x71e, 0x71f, 0x721, 0x722, 0x723, 0x724, 0x725, 0x726, 0x727, 0x728, 0x729, 0x72a,
        0x72b, 0x4,
    ] {
        g.write_u8(this.wrapping_add(off), 0);
    }
    g.write_u32(this, 0);
    for off in [0x711, 0x72c, 0x72d, 0x72e] {
        g.write_u8(this.wrapping_add(off), 0);
    }
    let mut i: u32 = 0;
    while i < 0x100 {
        let b = this.wrapping_add(i);
        let h = this.wrapping_add(i * 2);
        for k in 0..8 {
            g.write_u8(b.wrapping_add(0x730 + k), 0);
            g.write_u16(h.wrapping_add(0x830 + 2 * k), 1);
        }
        i += 8;
    }
}

/// `Salvo_check1c` (0x3b5440): always 2.
pub fn salvo_check1c(_g: &mut dyn Guest, _this: u32, _work: u32) -> i32 {
    2
}

// ---- om3e / om49 / om4a / ctrl28 ----

/// Sets the four routine bytes +0x14..+0x17.
fn set_rno(g: &mut dyn Guest, this: u32, r: [u8; 4]) {
    for (k, v) in r.into_iter().enumerate() {
        g.write_u8(this.wrapping_add(0x14 + k as u32), v);
    }
}

/// `om3e_die` (0x3b8da0): routine (2, 1, 0, 0).
pub fn om3e_die(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [2, 1, 0, 0]);
}

/// `om49_die` (0x3b9160): routine (2, 0, 0, 0).
pub fn om49_die(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [2, 0, 0, 0]);
}

/// `om4a_die` (0x3b9bd0): routine (2, 0, 0, 0).
pub fn om4a_die(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [2, 0, 0, 0]);
}

/// `om4a_move` (0x3b9bf0): does nothing.
pub fn om4a_move(_g: &mut dyn Guest, _this: u32) {}

/// `ctrl28_move` (0x3beda0): routine (2, 0, 0, 0).
pub fn ctrl28_move(g: &mut dyn Guest, this: u32) {
    set_rno(g, this, [2, 0, 0, 0]);
}

/// `ctrl28_init` (0x3bedc0): does nothing.
pub fn ctrl28_init(_g: &mut dyn Guest, _this: u32) {}

// ---- c_particle ----

/// `classPARTICLE::replace_malloc` (0x3b9ee0): lays out a particle block of
/// `n` entries in `buf` (header, 16-byte records, byte and word arrays, plus
/// an extra array for types 2 and 3) and returns `buf`.
pub fn replace_malloc(g: &mut dyn Guest, _this: u32, buf: u32, ty: u32, n: u32) -> u32 {
    g.write_u32(buf, 0);
    g.write_u32(buf.wrapping_add(4), 0);
    g.write_u8(buf.wrapping_add(8), ty as u8);
    g.write_u32(buf.wrapping_add(0xc), n);
    g.write_u32(buf.wrapping_add(0x10), buf.wrapping_add(0x40));
    let mut off = 0x40u32.wrapping_add(n << 4);
    g.write_u32(buf.wrapping_add(0x14), buf.wrapping_add(off));
    off = off.wrapping_add(n.wrapping_add(0xf) & !0xf);
    let words = ((n << 2).wrapping_add(0xf) & !0xf) << 2;
    g.write_u32(buf.wrapping_add(0x18), buf.wrapping_add(off));
    off = off.wrapping_add(words);
    let t = ty & 0xff;
    if t == 3 || t == 2 {
        g.write_u32(buf.wrapping_add(0x1c), buf.wrapping_add(off));
    } else {
        g.write_u32(buf.wrapping_add(0x1c), 0);
    }
    buf
}

// ---- emf3 ----

/// The player pointer (`lui $1,0x4e; lw 0x6e60($1)`).
const PLAYER_PTR: u32 = 0x004e_6e60;

/// Horizontal (x/z) distance between the objects at `a` and `b`, as
/// `sqrt((a-b).x^2 + (a-b).z^2)` via `mula.s`/`madd.s`. The loads are made
/// in the order `a.x, b.x, a.z, b.z`.
fn xz_dist(g: &mut dyn Guest, a: u32, b: u32) -> Ps2F32 {
    let ax = g.read_f32(a.wrapping_add(0x90));
    let bx = g.read_f32(b.wrapping_add(0x90));
    let az = g.read_f32(a.wrapping_add(0x98));
    let bz = g.read_f32(b.wrapping_add(0x98));
    let dx = ax - bx;
    let dz = az - bz;
    let acc = dx * dx;
    dz.mul_add(dz, acc).sqrt()
}

/// Enters AI mode `new`: the previous mode byte (+0x9b5) becomes the current
/// action (`cur`, or re-loaded from +0x16 when `None`) if the mode-change
/// flag (+0x9b4) is 1, else `other`; then flag = 1, action = `new`, sub = 0,
/// +0x739 = 0.
fn enter_mode(g: &mut dyn Guest, this: u32, cur: Option<u8>, other: u8, new: u8) {
    let w = this.wrapping_add(0x9a0);
    let prev = if g.read_u8(w.wrapping_add(0x14)) == 1 {
        match cur {
            Some(c) => c,
            None => g.read_u8(this.wrapping_add(0x16)),
        }
    } else {
        other
    };
    g.write_u8(w.wrapping_add(0x15), prev);
    g.write_u8(w.wrapping_add(0x14), 1);
    g.write_u8(this.wrapping_add(0x16), new);
    g.write_u8(this.wrapping_add(0x17), 0);
    g.write_u8(this.wrapping_add(0x739), 0);
}

/// `emf3_target_info_get` (0x3bd400): every few frames updates the distance
/// to the player and to the target and buckets the latter (1..4 at 300 /
/// 500 / 700), then rerolls the 2..4-frame countdown.
pub fn emf3_target_info_get(g: &mut dyn Guest, this: u32) {
    let w = this.wrapping_add(0x9a0);
    let cnt = g.read_i8(this.wrapping_add(0x9b9));
    let pl = g.read_u32(PLAYER_PTR);
    if cnt != 0 {
        g.write_u8(w.wrapping_add(0x19), cnt.wrapping_sub(1) as u8);
        return;
    }
    let d = xz_dist(g, pl, this);
    g.write_f32(w.wrapping_add(4), d);
    let tgt = g.read_u32(this.wrapping_add(0x514));
    if tgt == 0 {
        g.write_u8(w.wrapping_add(0x13), 0);
    } else {
        let d = xz_dist(g, tgt, this);
        g.write_f32(w.wrapping_add(8), d);
        let band = if !d.ps2_le(Ps2F32::from_bits(0x442f_0000)) {
            4 // > 700
        } else if !d.ps2_le(Ps2F32::from_bits(0x43fa_0000)) {
            3 // > 500
        } else if !d.ps2_le(Ps2F32::from_bits(0x4396_0000)) {
            2 // > 300
        } else {
            1
        };
        g.write_u8(w.wrapping_add(0x13), band);
    }
    let r = rng_next(g);
    g.write_u8(w.wrapping_add(0x19), (r % 3 + 2) as u8);
}

/// `emf3_battle_burn` (0x3bd550): unless burning, records the battle state
/// word (0x101 with a weapon, else 0x102); while burning, enters mode 0x34
/// once.
pub fn emf3_battle_burn(g: &mut dyn Guest, this: u32) {
    let st = g.read_u64(this.wrapping_add(0x20));
    if st & (0x200u64 << 32) == 0 {
        let v = if g.read_u32(this.wrapping_add(0x51c)) != 0 {
            0x101
        } else {
            0x102
        };
        g.write_u32(this.wrapping_add(0x738), v);
        return;
    }
    if g.read_u8(this.wrapping_add(0x739)) == 0 {
        return;
    }
    enter_mode(g, this, None, 0x34, 0x34);
}

/// `emf3_pick_up_wep_ck` (0x3bd7a0): never picks up a weapon.
pub fn emf3_pick_up_wep_ck(_g: &mut dyn Guest, _this: u32) -> u8 {
    0
}

/// `emf3_guard_ck` (0x3bd7b0): while the guard timer (armed to 20 when the
/// target attacks) runs and the target targets us, guards (mode 0x30) when
/// closer than 300, else dodges at random (mode 0x0e or 0x0d).
pub fn emf3_guard_ck(g: &mut dyn Guest, this: u32) -> u8 {
    let w = this.wrapping_add(0x9a0);
    let tgt = g.read_u32(this.wrapping_add(0x514));
    if tgt == 0 {
        return 0;
    }
    if g.read_u64(tgt.wrapping_add(0x20)) & 0x8000_0000 != 0 {
        g.write_u16(w.wrapping_add(0xc), 0x14);
    }
    let t = g.read_i16(w.wrapping_add(0xc));
    if t == 0 {
        return 0;
    }
    g.write_u16(w.wrapping_add(0xc), t.wrapping_sub(1) as u16);
    if g.read_u32(tgt.wrapping_add(0x514)) != this {
        g.write_u16(w.wrapping_add(0xc), 0);
        return 0;
    }
    let act = g.read_u8(this.wrapping_add(0x16));
    if act == 0x30 || act == 0xe || act == 0xd {
        g.write_u16(w.wrapping_add(0xc), 0);
        return 0;
    }
    let d = g.read_f32(w.wrapping_add(8));
    if d.ps2_lt(Ps2F32::from_bits(0x4396_0000)) {
        enter_mode(g, this, Some(act), 0x30, 0x30);
    } else if rng_next(g) & 1 != 0 {
        enter_mode(g, this, None, 0xe, 0xe);
    } else {
        enter_mode(g, this, None, 0xd, 0xd);
    }
    1
}

/// `emf3_damage_ck` (0x3bd970): on a pending damage flag enters mode 0x32;
/// clears the flag either way.
pub fn emf3_damage_ck(g: &mut dyn Guest, this: u32) -> u8 {
    let w = this.wrapping_add(0x9a0);
    if g.read_i8(this.wrapping_add(0x9b6)) == 1 {
        enter_mode(g, this, None, 0x32, 0x32);
        g.write_u8(w.wrapping_add(0x16), 0);
        return 1;
    }
    g.write_u8(w.wrapping_add(0x16), 0);
    0
}

/// `emf3_patient_ck` (0x3bd9d0): a 600-frame patience timer, reset when the
/// target is attacking within 300 of the player; when it runs out with a
/// weapon, enters mode 0x21.
pub fn emf3_patient_ck(g: &mut dyn Guest, this: u32) -> u8 {
    let w = this.wrapping_add(0x9a0);
    let act = g.read_u8(this.wrapping_add(0x16));
    if act == 0x21 || act == 0x30 || act == 0x32 || act == 0x20 {
        return 0;
    }
    let tgt = g.read_u32(this.wrapping_add(0x514));
    if tgt != 0 && g.read_u64(tgt.wrapping_add(0x30)) & 1 != 0 {
        let pl = g.read_u32(PLAYER_PTR);
        let d = xz_dist(g, tgt, pl);
        if d.ps2_lt(Ps2F32::from_bits(0x4396_0000)) {
            g.write_u16(w.wrapping_add(0x10), 0);
        }
    }
    let t = g.read_i16(w.wrapping_add(0x10));
    if t != 0 {
        g.write_u16(w.wrapping_add(0x10), t.wrapping_sub(1) as u16);
        return 0;
    }
    g.write_u16(w.wrapping_add(0x10), 0x258);
    if g.read_u32(this.wrapping_add(0x51c)) == 0 {
        return 0;
    }
    enter_mode(g, this, None, 0x21, 0x21);
    1
}

/// `emf3_battle_mode_ck` (0x3bdaf0): when the weapon state changed (state
/// word 2 with a weapon, 1 without), resets to mode 0 and records the new
/// state word.
pub fn emf3_battle_mode_ck(g: &mut dyn Guest, this: u32) -> u8 {
    let act = g.read_u8(this.wrapping_add(0x16));
    if act == 0x33 {
        return 0;
    }
    let (want, word) = if g.read_u32(this.wrapping_add(0x51c)) != 0 {
        (2, 0x101)
    } else {
        (1, 0x102)
    };
    if g.read_u8(this.wrapping_add(0x738)) != want {
        return 0;
    }
    enter_mode(g, this, Some(act), 0, 0);
    g.write_u32(this.wrapping_add(0x738), word);
    1
}

/// Shared body of `emf3_battle_wep00/01`: with a target, picks the next
/// action at random from the far/mid/near 32-entry table by distance
/// (`far` / 650 thresholds); without one, returns to mode 0.
fn battle_wep(g: &mut dyn Guest, this: u32, far: Ps2F32) {
    let w = this.wrapping_add(0x9a0);
    if g.read_u32(this.wrapping_add(0x514)) == 0 {
        enter_mode(g, this, None, 0, 0);
        return;
    }
    let d = g.read_f32(w.wrapping_add(8));
    let table: u32 = if !d.ps2_le(far) {
        0x0048_4b20
    } else if !d.ps2_le(Ps2F32::from_bits(0x4422_8000)) {
        0x0048_4b00 // > 650
    } else {
        0x0048_4ae0
    };
    let r = rng_next(g);
    let a = g.read_u8(table.wrapping_add(r & 0x1f));
    enter_mode(g, this, None, a, a);
}

/// `emf3_battle_wep01` (0x3bdbd0): weapon-1 action pick (far beyond 800).
pub fn emf3_battle_wep01(g: &mut dyn Guest, this: u32) {
    battle_wep(g, this, Ps2F32::from_bits(0x4448_0000));
}

/// `emf3_battle_wep00` (0x3bddb0): weapon-0 action pick (far beyond 1000).
pub fn emf3_battle_wep00(g: &mut dyn Guest, this: u32) {
    battle_wep(g, this, Ps2F32::from_bits(0x447a_0000));
}

// ---- c_shadow ----

/// `$gp`-relative packet tag pointers (`$gp` = 0x4b8a70).
const PKT_TOP: u32 = 0x004b_1f5c; // $gp-0x6b14
const PKT_DMA: u32 = 0x004b_1f60; // $gp-0x6b10
const PKT_GIF: u32 = 0x004b_1f64; // $gp-0x6b0c

/// `(end - start) / 16 - 1` in quadwords, with the compiler's signed
/// rounding toward zero.
fn qwc(end: u32, start: u32) -> i32 {
    let d = end.wrapping_sub(start) as i32;
    let q = if d >= 0 {
        d >> 4
    } else {
        d.wrapping_add(15) >> 4
    };
    q.wrapping_sub(1)
}

/// `classSHADOW::packet_scr_draw` (0x3bedd0): builds the DMA/GIF packet that
/// draws model screen shadow `idx` with texture `tex` into `pkt`, patching
/// the tag lengths, and returns the packet end.
pub fn packet_scr_draw(
    g: &mut dyn Guest,
    _this: u32,
    pkt: u32,
    model: u32,
    idx: u32,
    tex: u32,
) -> u32 {
    let stride = idx.wrapping_mul(3) << 7; // idx * 384
    g.write_u32(pkt, 0x1000_0000);
    g.write_u32(pkt.wrapping_add(4), 0);
    g.write_u32(pkt.wrapping_add(8), 0);
    g.write_u32(pkt.wrapping_add(0xc), 0);
    g.write_u32(PKT_TOP, pkt);
    g.write_u32(pkt.wrapping_add(0x10), 0);
    g.write_u32(pkt.wrapping_add(0x14), 0);
    g.write_u32(pkt.wrapping_add(0x18), 0);
    let p = pkt.wrapping_add(0x20);
    g.write_u32(PKT_DMA, pkt.wrapping_add(0x10));
    g.write_u64(p, 0x1000_0000u64 << 32);
    g.write_u64(p.wrapping_add(8), 0xe);
    g.write_u32(PKT_GIF, p);
    let src = g
        .read_u32(model.wrapping_add(0x7c))
        .wrapping_add(stride)
        .wrapping_add(0xc0);
    let q = g.read_u128(src & !0xf);
    g.write_u128(p.wrapping_add(0x10) & !0xf, q);
    let end = p.wrapping_add(0x20);

    let gif = g.read_u32(PKT_GIF);
    let tag = g.read_u32(gif.wrapping_add(4));
    let nreg = (tag >> 28) & 0xf;
    let flg = (tag >> 26) & 3;
    // `$11` is left unset by the original when FLG is 3 (never the case
    // here: the tag was just written with FLG 0).
    let nloop: u32 = match flg {
        1 => {
            // `divu` by a zero NREG leaves LO undefined; taken as 0
            // (unreachable for the tag written above).
            let n = (qwc(end, gif) << 1) as u32;
            n.checked_div(nreg).unwrap_or(0) & 0xffff
        }
        0 | 2 => qwc(end, gif) as u32 & 0xffff,
        _ => 0,
    };
    g.write_u16(gif, (nloop | 0x8000) as u16);
    let dma = g.read_u32(PKT_DMA);
    g.write_u32(dma.wrapping_add(0xc), qwc(end, dma) as u32 | 0x5000_0000);
    let top = g.read_u32(PKT_TOP);
    g.write_u16(top, qwc(end, top) as u16);

    let base = g.read_u32(model.wrapping_add(0x7c));
    let addr = base.wrapping_add(stride).wrapping_add(0xd0) as i32 as i64 as u64;
    let addr = ((addr << 36) >> 36) << 32;
    g.write_u64(end, addr | 0x3000_0003);
    g.write_u32(end.wrapping_add(8), 0x1000_0000);
    g.write_u32(end.wrapping_add(0xc), 0);
    let texp = g.read_u32(model.wrapping_add(0x1a0)).wrapping_add(tex << 2);
    let texp = g.read_u32(texp);
    let v = g.read_u64(texp);
    g.write_u64(end.wrapping_add(0x10), v);
    g.write_u64(end.wrapping_add(0x18), 0);
    let base = g.read_u32(model.wrapping_add(0x7c));
    let out = end.wrapping_add(0x20);
    // Shadow-type byte `lui $1,0x4f; lbu -0x5eb6($1)` = 0x4ea14a.
    let k = g.read_u8(0x004e_a14a) as u32;
    let lp = (k << 2).wrapping_add(stride.wrapping_add(base));
    let lp = g.read_u32(lp.wrapping_add(0x68));
    let v = g.read_u64(lp);
    g.write_u64(out, v);
    g.write_u64(out.wrapping_add(8), 0);
    out.wrapping_add(0x10)
}

type R = (u64, Ps2F32);

pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x3ab430,
        name: "ctrl26_combo_inside_think_inside_outside__FP9classCTRLP15classEMNPC_COREP15classEMNPC_CORE",
        run: |g, i, _| -> R {
            ctrl26_combo_inside_think_inside_outside(g, a32(i, 0), a32(i, 1), a32(i, 2));
            VOID
        },
    },
    GenPort {
        addr: 0x3ab490,
        name: "ctrl26_combo_inside_think_inside_inside__FP9classCTRLP15classEMNPC_COREP15classEMNPC_CORE",
        run: |g, i, _| -> R {
            ctrl26_combo_inside_think_inside_inside(g, a32(i, 0), a32(i, 1), a32(i, 2));
            VOID
        },
    },
    GenPort {
        addr: 0x3ab530,
        name: "zedged_timer_control__FP9classCTRLUc",
        run: |g, i, _| -> R {
            zedged_timer_control(g, a32(i, 0), i[1] as u8);
            VOID
        },
    },
    GenPort {
        addr: 0x3ab9d0,
        name: "ctrl26_move_init__FP9classCTRL",
        run: |g, i, _| -> R {
            ctrl26_move_init(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3af420,
        name: "domino_count_check__16classSALVO_CHECKFv",
        run: |g, i, _| -> R { ret(domino_count_check(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3af460,
        name: "pressed_count_check__16classSALVO_CHECKFv",
        run: |g, i, _| -> R { ret(pressed_count_check(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3af4a0,
        name: "into_flame_count_check__16classSALVO_CHECKFv",
        run: |g, i, _| -> R { ret(into_flame_count_check(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3af4e0,
        name: "lift_off_count_check__16classSALVO_CHECKFv",
        run: |g, i, _| -> R { ret(lift_off_count_check(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3af520,
        name: "bird_kill_counter_up__16classSALVO_CHECKFv",
        run: |g, i, _| -> R { ret_u(bird_kill_counter_up(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3af540,
        name: "decius_nail_counter_up__16classSALVO_CHECKFv",
        run: |g, i, _| -> R { ret_u(decius_nail_counter_up(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3af560,
        name: "om30_break_counter_up__16classSALVO_CHECKFv",
        run: |g, i, _| -> R { ret_u(om30_break_counter_up(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3af580,
        name: "throw_in_counter_up__16classSALVO_CHECKFv",
        run: |g, i, _| -> R { ret_u(throw_in_counter_up(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3af5a0,
        name: "throw_hit_counter_up__16classSALVO_CHECKFv",
        run: |g, i, _| -> R { ret_u(throw_hit_counter_up(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3af5c0,
        name: "fury_counter_up__16classSALVO_CHECKFv",
        run: |g, i, _| -> R { ret_u(fury_counter_up(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3af5e0,
        name: "fracture_counter_up__16classSALVO_CHECKFv",
        run: |g, i, _| -> R { ret_u(fracture_counter_up(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3af600,
        name: "chop_counter_up__16classSALVO_CHECKFv",
        run: |g, i, _| -> R { ret_u(chop_counter_up(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3af620,
        name: "Pr_throw_atck_om_by_pl_check__FP7classOMUl",
        run: |g, i, _| -> R { ret_u(pr_throw_atck_om_by_pl_check(g, a32(i, 0), i[1])) },
    },
    GenPort {
        addr: 0x3af660,
        name: "Pr_atck_om_by_pl_check__FP7classOMUl",
        run: |g, i, _| -> R { ret(pr_atck_om_by_pl_check(g, a32(i, 0), i[1])) },
    },
    GenPort {
        addr: 0x3af6a0,
        name: "Pr_throw_atck_by_pl_check__FP15classEMNPC_COREUli",
        run: |g, i, _| -> R {
            ret_u(pr_throw_atck_by_pl_check(g, a32(i, 0), i[1], i[2] as i64))
        },
    },
    GenPort {
        addr: 0x3af700,
        name: "Pr_atck_by_pl_check__FP15classEMNPC_COREUli",
        run: |g, i, _| -> R { ret(pr_atck_by_pl_check(g, a32(i, 0), i[1], i[2] as i64)) },
    },
    GenPort {
        addr: 0x3affb0,
        name: "chain_timer_max_get__16classSALVO_CHECKFv",
        run: |g, i, _| -> R { ret(chain_timer_max_get(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x3b0c10,
        name: "salvo_stack_check__16classSALVO_CHECKFv",
        run: |g, i, _| -> R { ret(salvo_stack_check(g, a32(i, 0))) },
    },
    GenPort {
        addr: 0x3b0e70,
        name: "init__16classSALVO_CHECKFv",
        run: |g, i, _| -> R {
            salvo_check_init(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3b5440,
        name: "Salvo_check1c__FP16classSALVO_CHECKP16SALVO_CHECK_WORK",
        run: |g, i, _| -> R { ret(salvo_check1c(g, a32(i, 0), a32(i, 1))) },
    },
    GenPort {
        addr: 0x3b8da0,
        name: "om3e_die__FP7classOM",
        run: |g, i, _| -> R {
            om3e_die(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3b9160,
        name: "om49_die__FP7classOM",
        run: |g, i, _| -> R {
            om49_die(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3b9bd0,
        name: "om4a_die__FP7classOM",
        run: |g, i, _| -> R {
            om4a_die(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3b9bf0,
        name: "om4a_move__FP7classOM",
        run: |g, i, _| -> R {
            om4a_move(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3b9ee0,
        name: "replace_malloc__13classPARTICLEFPv13PARTICLE_TYPEUi",
        run: |g, i, _| -> R {
            ret_u(replace_malloc(g, a32(i, 0), a32(i, 1), a32(i, 2), a32(i, 3)))
        },
    },
    GenPort {
        addr: 0x3bd400,
        name: "emf3_target_info_get__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            emf3_target_info_get(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3bd550,
        name: "emf3_battle_burn__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            emf3_battle_burn(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3bd7a0,
        name: "emf3_pick_up_wep_ck__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(emf3_pick_up_wep_ck(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x3bd7b0,
        name: "emf3_guard_ck__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(emf3_guard_ck(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x3bd970,
        name: "emf3_damage_ck__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(emf3_damage_ck(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x3bd9d0,
        name: "emf3_patient_ck__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(emf3_patient_ck(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x3bdaf0,
        name: "emf3_battle_mode_ck__FP13classEMNPC_EX",
        run: |g, i, _| -> R { ret(emf3_battle_mode_ck(g, a32(i, 0)) as i32) },
    },
    GenPort {
        addr: 0x3bdbd0,
        name: "emf3_battle_wep01__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            emf3_battle_wep01(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3bddb0,
        name: "emf3_battle_wep00__FP13classEMNPC_EX",
        run: |g, i, _| -> R {
            emf3_battle_wep00(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3beda0,
        name: "ctrl28_move__FP9classCTRL",
        run: |g, i, _| -> R {
            ctrl28_move(g, a32(i, 0));
            VOID
        },
    },
    GenPort {
        addr: 0x3bedc0,
        name: "ctrl28_init__FP9classCTRL",
        run: |g, i, _| -> R {
            ctrl28_init(g, a32(i, 0));
            VOID
        },
    },
];

/// Ported but not yet verified by port-check (see the batch report in
/// `leaf4.rs`). Not registered, so they do not count as ported.
pub const PENDING: &[GenPort] = &[GenPort {
    addr: 0x3bedd0,
    name: "packet_scr_draw__11classSHADOWFP5QWORDP15classMODEL_BASEUiUi",
    run: |g, i, _| -> R {
        ret_u(packet_scr_draw(
            g,
            a32(i, 0),
            a32(i, 1),
            a32(i, 2),
            a32(i, 3),
            a32(i, 4),
        ))
    },
}];
