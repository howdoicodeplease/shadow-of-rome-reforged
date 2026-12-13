//! Batch 4, part 2: scr-blood packet setup, ctrl/om/em state stubs,
//! `classIK_AREA::check`, `Efc21` and the em31/ctrl26 combination logic.

use sor_ps2::Ps2F32;

use super::{a32, ret, VOID};
use crate::gen::GenPort;
use crate::guest::Guest;

/// Low 28 bits of a guest address shifted into the upper word of a DMA tag
/// (`dsll32 x, 4; dsrl32 x, 4; dsll32 x, 0`).
fn tag_addr(a: u32) -> u64 {
    ((a & 0x0fff_ffff) as u64) << 32
}

/// Writes the four state bytes at +0x14..=+0x17 in that order.
fn set_state(g: &mut dyn Guest, this: u32, s: [u8; 4]) {
    for (k, v) in s.into_iter().enumerate() {
        g.write_u8(this.wrapping_add(0x14 + k as u32), v);
    }
}

// ---- c_scrblood ----

/// `classSCR_BLOOD::ready` (0x384a90): flips the work buffer and, when a
/// rebuild is pending, re-chains every part's DMA chunks for that buffer.
pub fn scr_blood_ready(g: &mut dyn Guest, this: u32) {
    let wb_p = this.wrapping_add(0x2b0);
    let fl_p = this.wrapping_add(0x2b1);
    let b = g.read_u8(wb_p) ^ 1;
    g.write_u8(wb_p, b);
    if g.read_u8(fl_p) & 1 == 0 {
        return;
    }
    let n = g.read_i32(this.wrapping_add(0x34));
    let mut p = g.read_u32(this.wrapping_add(0x30));
    if n > 0 {
        const CNT: u64 = 0x3000_0000_0000_8014;
        const NEXT: u64 = 0x2000_0000;
        const END: u64 = 0x3000_0000_0000_8000;
        let mut i: i32 = 0;
        loop {
            let wb = g.read_u8(wb_p) as u32;
            let mut c0 = g.read_u32(p.wrapping_add(wb << 2).wrapping_add(8));
            let c1 = g.read_u32(p.wrapping_add((wb ^ 1) << 2).wrapping_add(8));
            let buf = loop {
                let wb = g.read_u8(wb_p) as u32;
                let buf = c0.wrapping_add(wb.wrapping_mul(0x70)).wrapping_add(0x1c0);
                if c0 == c1 {
                    break buf;
                }
                g.write_u64(buf, CNT);
                let wb = g.read_u8(wb_p) as u32;
                c0 = g.read_u32(c0);
                g.write_u32(p.wrapping_add(wb << 2).wrapping_add(8), c0);
                let wb = g.read_u8(wb_p) as u32;
                let t = c0.wrapping_add(wb.wrapping_mul(0x70)).wrapping_add(0x1a0);
                g.write_u64(buf.wrapping_add(0x40), tag_addr(t) | NEXT);
            };
            let num = g.read_u32(p.wrapping_add(0x18));
            let v = (num << 2).wrapping_sub(4) as i32;
            let q = (v % 20).wrapping_add(4);
            g.write_u64(buf, q as i64 as u64 | END);
            g.write_u64(buf.wrapping_add(0x40), 0x6000_0000);
            let next = g.read_u32(p);
            if next != 0 {
                if g.read_u8(fl_p) & 2 != 0 {
                    let off = (g.read_u8(wb_p) as u32).wrapping_mul(0x70);
                    let t = next.wrapping_add(off).wrapping_add(0x30);
                    g.write_u64(p.wrapping_add(off).wrapping_add(0x90), tag_addr(t) | NEXT);
                }
                p = g.read_u32(p);
            }
            let n = g.read_i32(this.wrapping_add(0x34));
            i += 1;
            if i >= n {
                break;
            }
        }
    }
    g.write_u8(fl_p, 0);
}

/// `classSCR_BLOOD::init` (0x384c20): clears the smear list and builds,
/// for both DMA buffers, the GS setup packet and the tail packet.
pub fn scr_blood_init(g: &mut dyn Guest, this: u32) {
    /// `DAT_004d38f0`: shared packet header chained to from each buffer.
    const SHARED_HEAD: u32 = 0x004d_38f0;
    /// `DAT_004d3610`: per-buffer packet heads (0x150 bytes each).
    const PKT_HEAD: u32 = 0x004d_3610;
    /// `classSYSTEM::mWb_id` of the system object at 0x004ea140.
    const SYS_WB_ID: u32 = 0x004e_a14a;
    const CALL_HEAD: u64 = 0x3000_0004;
    const CNT8000: u64 = 0x3000_0000_0000_8000;
    const MASK: u64 = 0x3000_4000_0000_8000;

    let head = tag_addr(SHARED_HEAD) | CALL_HEAD;
    for off in [0x30, 0x34, 0x38, 0x3c, 0x40] {
        g.write_u32(this.wrapping_add(off), 0);
    }
    let wb = g.read_u8(SYS_WB_ID);
    g.write_u8(this.wrapping_add(0x2b0), wb);
    g.write_u8(this.wrapping_add(0x2b1), 0);

    let mut a = this; // $4, steps 0xf0
    let mut e = this; // $18, steps 0x40
    let mut ph = PKT_HEAD; // $19, steps 0x150
    for _ in 0..2 {
        g.write_u64(a.wrapping_add(0x50), 0x1000_0007);
        let t = ph.wrapping_add(0x20);
        g.write_u32(a.wrapping_add(0x58), 0x1000_0000);
        g.write_u32(a.wrapping_add(0x5c), 0x5000_0007);
        g.write_u64(a.wrapping_add(0x60), 0x1000_0000_0000_8006);
        g.write_u64(a.wrapping_add(0x68), 0xe);
        let call = tag_addr(t) | 0x3000_0008;
        let mut q = a.wrapping_add(0x70);
        g.write_u64(q, 0x40_4040);
        g.write_u64(q.wrapping_add(8), 0x3d);
        let end = e.wrapping_add(0x250);
        g.write_u64(q.wrapping_add(0x10), 0);
        g.write_u64(q.wrapping_add(0x18), 8);
        q = q.wrapping_add(0x20);
        g.write_u64(q, 0x5_320b);
        g.write_u64(q.wrapping_add(8), 0x47);
        g.write_u64(q.wrapping_add(0x10), 0x44);
        g.write_u64(q.wrapping_add(0x18), 0x42);
        q = q.wrapping_add(0x20);
        g.write_u64(q, 0x7c);
        let r = q;
        g.write_u64(q.wrapping_add(8), 0);
        g.write_u64(q.wrapping_add(0x10), 0x1_3100_00b0);
        g.write_u64(q.wrapping_add(0x18), 0x4e);
        q = q.wrapping_add(0x20);
        g.write_u64(q, call);
        g.write_u32(q.wrapping_add(8), 0x0100_0404);
        g.write_u32(q.wrapping_add(0xc), 0x6c08_03f0);
        g.write_u64(q.wrapping_add(0x10), head);
        g.write_u32(q.wrapping_add(0x18), 0);
        g.write_u32(q.wrapping_add(0x1c), 0x6c04_0102);
        q = q.wrapping_add(0x20);
        g.write_u64(q, 0x1000_0002);
        g.write_u32(q.wrapping_add(8), 0);
        g.write_u32(q.wrapping_add(0xc), 0x6c02_0100);
        g.write_u64(q.wrapping_add(0x10), CNT8000);
        g.write_u64(q.wrapping_add(0x18), 0x412);
        let v = g.read_u64(r);
        q = q.wrapping_add(0x20);
        g.write_u64(q, ((v & 0x7ff) << 47) | MASK);
        g.write_u64(q.wrapping_add(8), 0x412);
        g.write_u64(q.wrapping_add(0x10), 0x1000_0001);
        g.write_u32(q.wrapping_add(0x18), 0);
        g.write_u32(q.wrapping_add(0x1c), 0x6c01_0106);
        let v = g.read_u64(r);
        q = q.wrapping_add(0x20);
        g.write_u64(q, (((v & 0x7df) | 1) << 47) | MASK);
        g.write_u64(q.wrapping_add(8), 0x412);
        g.write_u64(e.wrapping_add(0x230), 0x1000_0002);
        g.write_u32(e.wrapping_add(0x238), 0x1100_0000);
        g.write_u32(e.wrapping_add(0x23c), 0x5000_0002);
        g.write_u64(e.wrapping_add(0x240), 0x1000_0000_0000_8001);
        g.write_u64(e.wrapping_add(0x248), 0xe);
        g.write_u64(end, 0x3100_00b0);
        g.write_u64(end.wrapping_add(8), 0x4e);
        g.write_u64(end.wrapping_add(0x10), 0x7000_0000);
        g.write_u32(end.wrapping_add(0x18), 0);
        g.write_u32(end.wrapping_add(0x1c), 0);
        a = a.wrapping_add(0xf0);
        e = e.wrapping_add(0x40);
        ph = ph.wrapping_add(0x150);
    }
}

// ---- ctrl1c ----

/// `ctrl1c_move_die` (0x38a970): sets the control state to 2/0/0/0.
pub fn ctrl1c_move_die(g: &mut dyn Guest, ctrl: u32) {
    set_state(g, ctrl, [2, 0, 0, 0]);
}

// ---- ctrl ----

/// `ctrl1e01_move_main` (0x38b160): picks the next scene request from the
/// current stage when the decide flag is 1 (anything else clears it).
pub fn ctrl1e01_move_main(g: &mut dyn Guest, _ctrl: u32) {
    /// `DAT_0053e30f`: current stage selector.
    const STAGE: u32 = 0x0053_e30f;
    /// `DAT_0053e326`: decide flag.
    const DECIDE: u32 = 0x0053_e326;
    /// `DAT_004e74a5`: scene request byte.
    const REQ: u32 = 0x004e_74a5;
    let v = match g.read_u8(STAGE) {
        6 => 5,
        5 => 12,
        2 => 9,
        1 => 2,
        _ => {
            g.write_u8(REQ, 0);
            return;
        }
    };
    if g.read_u16(DECIDE) == 1 {
        g.write_u8(REQ, v);
    }
}

// ---- ctrl20 ----

/// `ctrl2001_move_main` (0x38c6b0): does nothing.
pub fn ctrl2001_move_main(_g: &mut dyn Guest, _ctrl: u32) {}

// ---- c_efc21 ----

/// `Efc21` (0x38d5f0): one step of the EFC21 counter state machine
/// (mode 0 only): start, advance, and flag the end of the countdown.
pub fn efc21(g: &mut dyn Guest, p: u32) {
    if g.read_u8(p.wrapping_add(3)) != 0 {
        return;
    }
    let s = p.wrapping_add(0x2c);
    let st = g.read_u8(s);
    let advance = match st {
        1 => true,
        0 => {
            g.write_u8(s, 1);
            true
        }
        _ => false,
    };
    if advance {
        let c = g.read_u32(p.wrapping_add(0x90));
        let d = g.read_u32(p.wrapping_add(0x94));
        g.write_u32(p.wrapping_add(0x90), c.wrapping_add(d));
        let n = g.read_u32(p.wrapping_add(0x98));
        g.write_u32(p.wrapping_add(0x98), n.wrapping_sub(1));
        if n == 0 {
            g.write_u8(s, 2);
        }
    }
    let c = g.read_u32(p.wrapping_add(0x90));
    g.write_u16(p.wrapping_add(0x24), (c >> 16) as u16);
}

// ---- em42 ----

/// `em42_model_ctrl` (0x38d950): does nothing.
pub fn em42_model_ctrl(_g: &mut dyn Guest, _em: u32) {}

// ---- om34 ----

/// `Om34_quit_prog` (0x39a030): does nothing.
pub fn om34_quit_prog(_g: &mut dyn Guest, _om: u32) {}

/// `om34_die` (0x39a040): sets the object state to 2/0/0/0.
pub fn om34_die(g: &mut dyn Guest, om: u32) {
    set_state(g, om, [2, 0, 0, 0]);
}

/// `om34_init` (0x39a0c0): sets the object state to 1/1/0/0.
pub fn om34_init(g: &mut dyn Guest, om: u32) {
    set_state(g, om, [1, 1, 0, 0]);
}

// ---- om30 ----

/// `om30_die` (0x39cce0): sets the object state to 2/0/0/0.
pub fn om30_die(g: &mut dyn Guest, om: u32) {
    set_state(g, om, [2, 0, 0, 0]);
}

// ---- emf4 ----

/// `emf4_die` (0x39e2e0): sets bit 34 of the 64-bit flag word at +0x30.
pub fn emf4_die(g: &mut dyn Guest, em: u32) {
    let p = em.wrapping_add(0x30);
    let v = g.read_u64(p);
    g.write_u64(p, v | (4u64 << 32));
}

/// `emf4_damage_set` (0x39e310): ignores the damage, returns 0.
pub fn emf4_damage_set(_g: &mut dyn Guest, _em: u32, _dmg: i32) -> i32 {
    0
}

/// `emf4_think_down` (0x39e8d0): once the down sub-step is 0 and the
/// enemy's step byte reaches 3, moves the think work to step 2/0.
pub fn emf4_think_down(g: &mut dyn Guest, em: u32, fw: u32) {
    if g.read_u8(fw.wrapping_add(0x19)) != 0 {
        return;
    }
    if (g.read_u8(em.wrapping_add(0x17)) as i32) < 3 {
        return;
    }
    g.write_u8(fw.wrapping_add(0x18), 2);
    g.write_u8(fw.wrapping_add(0x19), 0);
}

// ---- c_ik_area ----

/// One box test of `classIK_AREA::check` with `min0` (`$f2`) and `p0`
/// (`$f3` / the first load) already loaded, in the retail load order.
fn box_in(g: &mut dyn Guest, bx: u32, p: u32, p0: Ps2F32, min0: Ps2F32) -> bool {
    if p0.ps2_lt(min0) || !p0.ps2_le(g.read_f32(bx.wrapping_add(0xc))) {
        return false;
    }
    let p1 = g.read_f32(p.wrapping_add(4));
    if p1.ps2_lt(g.read_f32(bx.wrapping_add(4))) || !p1.ps2_le(g.read_f32(bx.wrapping_add(0x10))) {
        return false;
    }
    let p2 = g.read_f32(p.wrapping_add(8));
    if p2.ps2_lt(g.read_f32(bx.wrapping_add(8))) || !p2.ps2_le(g.read_f32(bx.wrapping_add(0x14))) {
        return false;
    }
    true
}

/// `classIK_AREA::check` (0x39f250): exclusive areas (flag bit 0) pass when
/// neither point is in any box; otherwise passes when both share a box.
pub fn ik_area_check(g: &mut dyn Guest, this: u32, pos: u32, oya: u32) -> u8 {
    let mut d = g.read_u32(this);
    let excl = g.read_u32(d.wrapping_add(4)) & 1 != 0;
    let n = g.read_u32(d);
    if n == 0 {
        return excl as u8;
    }
    let o0 = g.read_f32(oya);
    let mut i = 0u32;
    while i < n {
        let bx = d.wrapping_add(8);
        let min0 = g.read_f32(bx);
        let oya_in = box_in(g, bx, oya, o0, min0);
        if excl {
            if oya_in {
                return 0;
            }
            let p0 = g.read_f32(pos);
            if box_in(g, bx, pos, p0, min0) {
                return 0;
            }
        } else if oya_in {
            let p0 = g.read_f32(pos);
            if box_in(g, bx, pos, p0, min0) {
                return 1;
            }
        }
        i += 1;
        d = d.wrapping_add(0x18);
    }
    excl as u8
}

/// `classIK_AREA::init` (0x39f560): clears the area data pointer.
pub fn ik_area_init(g: &mut dyn Guest, this: u32) {
    g.write_u32(this, 0);
}

// ---- emf5 ----

/// `emf5_emc_preset_func` (0x39fd10): no preset, returns 0.
pub fn emf5_emc_preset_func(_g: &mut dyn Guest, _code: u32) -> i32 {
    0
}

/// `emf5_move` (0x39fdc0): does nothing.
pub fn emf5_move(_g: &mut dyn Guest, _em: u32) {}

// ---- oma2 ----

/// `oma2_die` (0x3a0ce0): sets the object state to 2/1/0/0.
pub fn oma2_die(g: &mut dyn Guest, om: u32) {
    set_state(g, om, [2, 1, 0, 0]);
}

// ---- em31 ----

/// `em31_combi_think` (0x3a4110): picks the combination attack for the
/// current combi step; returns 1 when an action was chosen.
pub fn em31_combi_think(g: &mut dyn Guest, em: u32) -> i32 {
    /// `DAT_004b1f4c` (`$gp - 0x6b24`): pointer to the combi game state.
    const STATE_PTR: u32 = 0x004b_1f4c;
    /// 600.0: partner distance below which step 3 commits.
    const STEP3_RANGE: u32 = 0x4416_0000;
    /// Gladiator id that gets the alternative step-5/6 actions.
    const ALT_ID: u8 = 0x31;

    let s = g.read_u32(STATE_PTR);
    let step = g.read_u8(s.wrapping_add(0xc));
    let fw = g.read_u32(s.wrapping_add(0x1c)).wrapping_add(0x9a0);
    // Steps 1, 2, 5, 6: confirm against the partner, then choose.
    let confirm = |g: &mut dyn Guest, pick: &dyn Fn(&mut dyn Guest) -> u8| {
        g.write_u8(s.wrapping_add(0xd), step);
        if g.read_u8(fw.wrapping_add(0xd)) == step {
            let v = pick(g);
            let s2 = g.read_u32(STATE_PTR);
            g.write_u8(s2.wrapping_add(9), v);
        } else {
            let s2 = g.read_u32(STATE_PTR);
            g.write_u8(s2.wrapping_add(9), 0);
        }
        1
    };
    match step {
        0 => {
            g.write_u8(s.wrapping_add(0xd), 0);
            0
        }
        1 => confirm(g, &|_| 0x28),
        2 => confirm(g, &|_| 0x29),
        3 => {
            let d = g.read_f32(s.wrapping_add(0x10));
            if d.ps2_lt(Ps2F32::from_bits(STEP3_RANGE)) {
                g.write_u8(s.wrapping_add(9), 0x23);
                1
            } else {
                0
            }
        }
        4 => {
            g.write_u8(s.wrapping_add(9), 0x24);
            1
        }
        5 => confirm(g, &|g| {
            if g.read_u8(em.wrapping_add(2)) == ALT_ID {
                0x21
            } else {
                0x22
            }
        }),
        6 => confirm(g, &|g| {
            if g.read_u8(em.wrapping_add(2)) == ALT_ID {
                0x2a
            } else {
                0x26
            }
        }),
        7 => {
            if g.read_u8(s.wrapping_add(0xa)) != 1 {
                return 0;
            }
            g.write_u8(s.wrapping_add(9), 0x34);
            g.write_u8(fw.wrapping_add(0xe), 0);
            let s2 = g.read_u32(STATE_PTR);
            g.write_u8(s2.wrapping_add(0xe), 0);
            1
        }
        _ => 0,
    }
}

// ---- ctrl26 ----

/// `ctrl26_move_die` (0x3aa990): does nothing.
pub fn ctrl26_move_die(_g: &mut dyn Guest, _ctrl: u32) {}

/// Sets both partners' combo step and the control's combo word to `v`.
fn ctrl26_combo_set(g: &mut dyn Guest, fw: u32, zed: u32, ged: u32, v: u8) {
    g.write_u8(ged.wrapping_add(0x9a0 + 0xc), v);
    g.write_u8(zed.wrapping_add(0x9a0 + 0xc), v);
    g.write_u16(fw.wrapping_add(0x2a), v as u16);
}

/// Combo timer (+0x26) threshold for combo 7 (1080 frames).
const CTRL26_COMBO7_TIME: i16 = 0x438;
/// Combo timer (+0x24) threshold for combo 4 (720 frames).
const CTRL26_COMBO4_TIME: i16 = 0x2d0;

/// Shared body of the three 96-byte `ctrl26_combo_*_think_*` variants:
/// combo 7 after 1080 frames on timer +0x26, else combo 4 after 720 on +0x24.
fn ctrl26_combo_think_both(g: &mut dyn Guest, ctrl: u32, zed: u32, ged: u32) {
    let fw = g.read_u32(ctrl.wrapping_add(0x3a4));
    if g.read_i16(fw.wrapping_add(0x26)) >= CTRL26_COMBO7_TIME {
        ctrl26_combo_set(g, fw, zed, ged, 7);
    } else if g.read_i16(fw.wrapping_add(0x24)) >= CTRL26_COMBO4_TIME {
        ctrl26_combo_set(g, fw, zed, ged, 4);
    }
}

/// `ctrl26_combo_outside_think_outside_inside` (0x3ab290): combo 7 or 4 by timers.
pub fn ctrl26_combo_outside_think_outside_inside(g: &mut dyn Guest, ctrl: u32, zed: u32, ged: u32) {
    ctrl26_combo_think_both(g, ctrl, zed, ged);
}

/// `ctrl26_combo_outside_think_inside_outside` (0x3ab2f0): combo 7 or 4 by timers.
pub fn ctrl26_combo_outside_think_inside_outside(g: &mut dyn Guest, ctrl: u32, zed: u32, ged: u32) {
    ctrl26_combo_think_both(g, ctrl, zed, ged);
}

/// `ctrl26_combo_outside_think_inside_inside` (0x3ab350): combo 4 after 720 frames.
pub fn ctrl26_combo_outside_think_inside_inside(g: &mut dyn Guest, ctrl: u32, zed: u32, ged: u32) {
    let fw = g.read_u32(ctrl.wrapping_add(0x3a4));
    if g.read_i16(fw.wrapping_add(0x24)) >= CTRL26_COMBO4_TIME {
        ctrl26_combo_set(g, fw, zed, ged, 4);
    }
}

/// `ctrl26_combo_inside_think_outside_outside` (0x3ab390): combo 7 after 1080 frames.
pub fn ctrl26_combo_inside_think_outside_outside(g: &mut dyn Guest, ctrl: u32, zed: u32, ged: u32) {
    let fw = g.read_u32(ctrl.wrapping_add(0x3a4));
    if g.read_i16(fw.wrapping_add(0x26)) >= CTRL26_COMBO7_TIME {
        ctrl26_combo_set(g, fw, zed, ged, 7);
    }
}

/// `ctrl26_combo_inside_think_outside_inside` (0x3ab3d0): combo 7 or 4 by timers.
pub fn ctrl26_combo_inside_think_outside_inside(g: &mut dyn Guest, ctrl: u32, zed: u32, ged: u32) {
    ctrl26_combo_think_both(g, ctrl, zed, ged);
}

type R = (u64, Ps2F32);

macro_rules! port {
    ($addr:expr, $name:expr, void1 $f:path) => {
        GenPort {
            addr: $addr,
            name: $name,
            run: |g, i, _| -> R {
                $f(g, a32(i, 0));
                VOID
            },
        }
    };
    ($addr:expr, $name:expr, void3 $f:path) => {
        GenPort {
            addr: $addr,
            name: $name,
            run: |g, i, _| -> R {
                $f(g, a32(i, 0), a32(i, 1), a32(i, 2));
                VOID
            },
        }
    };
}

pub const PORTS: &[GenPort] = &[
    port!(0x39f560, "init__12classIK_AREAFv", void1 ik_area_init),
    port!(0x384a90, "ready__14classSCR_BLOODFv", void1 scr_blood_ready),
    port!(0x384c20, "init__14classSCR_BLOODFv", void1 scr_blood_init),
    port!(0x38a970, "ctrl1c_move_die__FP9classCTRL", void1 ctrl1c_move_die),
    port!(0x38b160, "ctrl1e01_move_main__FP9classCTRL", void1 ctrl1e01_move_main),
    port!(0x38c6b0, "ctrl2001_move_main__FP9classCTRL", void1 ctrl2001_move_main),
    port!(0x38d5f0, "Efc21__FP11classEFFECT", void1 efc21),
    port!(0x38d950, "em42_model_ctrl__FP13classEMNPC_EX", void1 em42_model_ctrl),
    port!(0x39a030, "Om34_quit_prog__FP7classOM", void1 om34_quit_prog),
    port!(0x39a040, "om34_die__FP7classOM", void1 om34_die),
    port!(0x39a0c0, "om34_init__FP7classOM", void1 om34_init),
    port!(0x39cce0, "om30_die__FP7classOM", void1 om30_die),
    port!(0x39e2e0, "emf4_die__FP13classEMNPC_EX", void1 emf4_die),
    GenPort {
        addr: 0x39e310,
        name: "emf4_damage_set__FP13classEMNPC_EXi",
        run: |g, i, _| -> R { ret(emf4_damage_set(g, a32(i, 0), i[1] as i32)) },
    },
    GenPort {
        addr: 0x39e8d0,
        name: "emf4_think_down__FP13classEMNPC_EXP9EMF4_FREE",
        run: |g, i, _| -> R {
            emf4_think_down(g, a32(i, 0), a32(i, 1));
            VOID
        },
    },
    GenPort {
        addr: 0x39fd10,
        name: "emf5_emc_preset_func__FP16classEM_CTRLCODEiiiii",
        run: |g, i, _| -> R { ret(emf5_emc_preset_func(g, a32(i, 0))) },
    },
    port!(0x39fdc0, "emf5_move__FP13classEMNPC_EX", void1 emf5_move),
    port!(0x3a0ce0, "oma2_die__FP7classOM", void1 oma2_die),
    GenPort {
        addr: 0x3a4110,
        name: "em31_combi_think__FP15classEMNPC_CORE",
        run: |g, i, _| -> R { ret(em31_combi_think(g, a32(i, 0))) },
    },
    port!(0x3aa990, "ctrl26_move_die__FP9classCTRL", void1 ctrl26_move_die),
    port!(
        0x3ab290,
        "ctrl26_combo_outside_think_outside_inside__FP9classCTRLP15classEMNPC_COREP15classEMNPC_CORE",
        void3 ctrl26_combo_outside_think_outside_inside
    ),
    port!(
        0x3ab2f0,
        "ctrl26_combo_outside_think_inside_outside__FP9classCTRLP15classEMNPC_COREP15classEMNPC_CORE",
        void3 ctrl26_combo_outside_think_inside_outside
    ),
    port!(
        0x3ab350,
        "ctrl26_combo_outside_think_inside_inside__FP9classCTRLP15classEMNPC_COREP15classEMNPC_CORE",
        void3 ctrl26_combo_outside_think_inside_inside
    ),
    port!(
        0x3ab390,
        "ctrl26_combo_inside_think_outside_outside__FP9classCTRLP15classEMNPC_COREP15classEMNPC_CORE",
        void3 ctrl26_combo_inside_think_outside_outside
    ),
    port!(
        0x3ab3d0,
        "ctrl26_combo_inside_think_outside_inside__FP9classCTRLP15classEMNPC_COREP15classEMNPC_CORE",
        void3 ctrl26_combo_inside_think_outside_inside
    ),
];

/// Ported but not yet verified by port-check (see the batch report in
/// `leaf4.rs`). Not registered, so they do not count as ported.
pub const PENDING: &[GenPort] = &[GenPort {
    addr: 0x39f250,
    name: "check__12classIK_AREAFPfPf",
    run: |g, i, _| -> R { ret(ik_area_check(g, a32(i, 0), a32(i, 1), a32(i, 2)) as i32) },
}];
