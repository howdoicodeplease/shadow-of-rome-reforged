//! Hand ports of `em44` functions the translator could not draft.

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

/// `classEMNPC_EX::mRno0`.
const RNO0: u32 = 0x16;
/// `classEMNPC_EX::mRno1`.
const RNO1: u32 = 0x17;
/// `classEMNPC_EX::mFlag_no`: damage kind in the low nibble, group in the high one.
const FLAG_NO: u32 = 0x19;
/// `classEMNPC_EX::mFlag` (64 bits).
const FLAG: u32 = 0x30;
/// `classEMNPC_EX::mpMotion`.
const MOTION: u32 = 0x214;
/// Motion numbers of the six damage reactions.
const DAMAGE_MOTION: u32 = 0x0045_b180;
/// Called with [`BAD_DAMAGE_MSG`] when the damage kind is out of range.
const PRINT: u32 = 0x0012_6f60;
const BAD_DAMAGE_MSG: u32 = 0x004a_0500;
/// `classMOTION` virtual slots: `set(no, blend)` and `end_check(arg)`.
const VT_SET: u32 = 0x10;
const VT_END_CHECK: u32 = 0xc;

/// `em44_move_damage__FP13classEMNPC_EX` at `0x29f850` (228 bytes), decomp `em44/29f850_em44_move_damage.cpp`.
pub fn em44_move_damage_29f850(g: &mut dyn Guest, p0: u32) -> u32 {
    let r = run_29f850(g, &[sx(p0)], &[]);
    r.0 as u32
}

pub(super) fn run_29f850(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let em = int.first().copied().unwrap_or(0) as u32;
    let m = &mut Mem::with_args(g, int, float);
    (u64::from(em44_move_damage(m, em)), Ps2F32::ZERO)
}

/// A virtual call through `obj`'s vtable slot at byte offset `slot`.
fn vcall(m: &mut Mem<'_>, obj: u32, slot: u32, args: &[u64]) -> u64 {
    let vt = m.r_u32(obj);
    let f = m.r_u32(vt.wrapping_add(slot));
    let mut a = vec![sx(obj)];
    a.extend_from_slice(args);
    m.call(f, &a, &[]).0
}

fn em44_move_damage(m: &mut Mem<'_>, em: u32) -> u32 {
    let rno1 = m.r_u8(em.wrapping_add(RNO1));
    if rno1 != 1 {
        if rno1 != 0 {
            set_flag_bit1(m, em);
            return 0;
        }
        let flag_no = u32::from(m.r_u8(em.wrapping_add(FLAG_NO)));
        let kind = (((flag_no & 0xf0) as i32) >> 3) + (flag_no & 0xf) as i32 - 1;
        if kind >= 6 {
            m.call(PRINT, &[sx(BAD_DAMAGE_MSG)], &[]);
        }
        let mot = m.r_u32(em.wrapping_add(MOTION));
        let no = m.r_u32(DAMAGE_MOTION.wrapping_add((kind as u32) << 2));
        vcall(m, mot, VT_SET, &[sx(no), 0x50]);
        let r = m.r_u8(em.wrapping_add(RNO1));
        m.w_u8(em.wrapping_add(RNO1), r.wrapping_add(1));
    }
    let mot = m.r_u32(em.wrapping_add(MOTION));
    if vcall(m, mot, VT_END_CHECK, &[0]) != 0 {
        m.w_u8(em.wrapping_add(RNO0), 0);
        m.w_u8(em.wrapping_add(RNO1), 0);
    }
    set_flag_bit1(m, em);
    0
}

fn set_flag_bit1(m: &mut Mem<'_>, em: u32) {
    let f = m.r_u64(em.wrapping_add(FLAG));
    m.w_u64(em.wrapping_add(FLAG), f | 2);
}
