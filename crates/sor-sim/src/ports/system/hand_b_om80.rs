//! Hand ports of `om80` functions the translator could not draft.

use super::vl_d::{lq, sq, vadd};
use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

/// The object manager `classWORK_MAN` instance.
const WORK_MAN: u32 = 0x004e_69e0;
/// `malloc__13classWORK_MANFUiUiUiUi`.
const WORK_MAN_MALLOC: u32 = 0x0016_f040;
/// Called with [`NO_WORK_MSG`] when no object is free.
const PRINT: u32 = 0x0012_6f60;
const NO_WORK_MSG: u32 = 0x004a_04b0;
/// `RotVectorY__FPfPfs`.
const ROT_VECTOR_Y: u32 = 0x0013_2390;
/// `OM80_DATA` index of each object id.
const OM80_DATA_NO: u32 = 0x0045_9e70;
/// `OM80_DATA` records (0x80 bytes each); the door width is at +0.
const OM80_DATA: u32 = 0x0045_a370;

/// `classOM` members.
const ID: u32 = 0x2;
const GROUP: u32 = 0x3;
const TYPE: u32 = 0x4;
const SUB: u32 = 0x5;
const ATTR: u32 = 0x1a;
/// `mModel`: its `mRot.y` (i16) at +0x62, its matrix row at +0x40.
const MODEL: u32 = 0x50;
const POS: u32 = 0x390;
const ROT: u32 = 0x3a0;
/// `mOm_free`: the parent pointer at +0xc.
const OM_FREE: u32 = 0x780;

/// `om80_child_door_set__FP7classOM` at `0x2992a0` (352 bytes), decomp `om80/2992a0_om80_child_door_set.cpp`.
pub fn om80_child_door_set_2992a0(g: &mut dyn Guest, p0: u32) {
    let r = run_2992a0(g, &[sx(p0)], &[]);
    let _ = r;
}

pub(super) fn run_2992a0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let om = int.first().copied().unwrap_or(0) as u32;
    let m = &mut Mem::with_args(g, int, float);
    om80_child_door_set(m, om);
    (0, Ps2F32::ZERO)
}

fn om80_child_door_set(m: &mut Mem<'_>, om: u32) {
    let id = m.r_u8(om.wrapping_add(ID));
    let group = m.r_u8(om.wrapping_add(GROUP));
    let ty = m.r_u8(om.wrapping_add(TYPE));
    let (child, _) = m.call(
        WORK_MAN_MALLOC,
        &[
            sx(WORK_MAN),
            8,
            u64::from(id),
            u64::from(group),
            u64::from(ty),
        ],
        &[],
    );
    if child == 0 {
        m.call(PRINT, &[sx(NO_WORK_MSG)], &[]);
    }
    let child = child as u32;

    // The door sits twice the table width along x from its frame, turned by
    // the frame's y rotation.
    let id = u32::from(m.r_u8(om.wrapping_add(ID)));
    let no = m.r_u32(OM80_DATA_NO.wrapping_add(id << 2));
    let width = m.r_f32(OM80_DATA.wrapping_add(no << 7));
    let ofs = Ps2F32::from_bits(0x4000_0000) * width;
    let rot_y = m.r_i16(om.wrapping_add(MODEL + 0x62));
    let fp = m.enter(0x10);
    m.w_f32(fp, ofs);
    m.w_u32(fp + 4, 0);
    m.w_u32(fp + 8, 0);
    m.w_u32(fp + 0xc, 0);
    super::lcall(
        m,
        fp,
        0x10,
        ROT_VECTOR_Y,
        &[sx(fp), sx(fp), rot_y as i64 as u64],
        &[],
    );
    let base = lq(m, om.wrapping_add(POS));
    let d = lq(m, fp);
    m.leave(fp);
    sq(m, child.wrapping_add(POS), vadd(base, d));
    let p = m.r_u128(child.wrapping_add(POS));
    m.w_u128(child.wrapping_add(MODEL + 0x40), p);

    let ry = m.r_i16(om.wrapping_add(ROT + 2));
    m.w_i16(child.wrapping_add(ROT + 2), ry.wrapping_add(0x800) & 0xfff);
    m.w_u16(child.wrapping_add(ROT + 4), 0);
    m.w_u16(child.wrapping_add(ROT), 0);
    m.w_u32(child.wrapping_add(OM_FREE + 0xc), om);
    let attr = m.r_u8(om.wrapping_add(ATTR));
    m.w_u8(child.wrapping_add(ATTR), (attr & 0x80) | 9);
    let sub = m.r_u8(om.wrapping_add(SUB));
    m.w_u8(child.wrapping_add(SUB), sub.wrapping_add(0x40));
}
