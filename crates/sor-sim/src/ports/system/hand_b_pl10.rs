//! Hand ports of `pl10` functions the translator could not draft.

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

/// `classPLAYER` members.
const JNT_TBL_ROW: u32 = 0x8;
const JNT_TBL_COL: u32 = 0x9;
const RNO0: u32 = 0x16;
const RNO1: u32 = 0x17;
const FLAG: u32 = 0x20;
const POS_X: u32 = 0x90;
const POS_Z: u32 = 0x98;
const ROT_Y: u32 = 0xb2;
const JNT_MAT: u32 = 0xe0;
const MOTION: u32 = 0x21c;
const TARGET: u32 = 0x514;
/// The target's `mpPhysics`; its rigid body is at +0x10.
const TARGET_PHYSICS: u32 = 0x234;

/// Rows of joint-index tables, indexed by [`JNT_TBL_ROW`] then [`JNT_TBL_COL`].
const JNT_TBL: u32 = 0x0043_2c40;
const DIR_GET: u32 = 0x0013_2190;
const DIR_MOVE: u32 = 0x0013_1f20;
const COM_WEP_EX_MOTION_SET: u32 = 0x001b_6e60;
const FRAME_NO_GET: u32 = 0x0023_e530;
const PHYSICS_JNT_ENABLE: u32 = 0x0032_c340;
const SE_CALL: u32 = 0x0022_ba60;
const VU0_MAKE_MATRIX_XY: u32 = 0x0013_3330;
const VU0_APPLY_MATRIX: u32 = 0x0010_3000;
const FPU_NORMALIZE: u32 = 0x0013_2b70;
const VU0_SCALE_VECTOR: u32 = 0x0010_3268;
const REFLECTION_WALL: u32 = 0x0032_d4d0;
const PL_WAIT_PARAM_SET: u32 = 0x0015_9da0;
/// `classMOTION` virtual slots: `set(no, blend)` and `end_check(arg)`.
const VT_SET: u32 = 0x10;
const VT_END_CHECK: u32 = 0xc;

const fn f(bits: u32) -> Ps2F32 {
    Ps2F32::from_bits(bits)
}

/// `pl10_move_roll_taru__FP11classPLAYER` at `0x282ad0` (812 bytes), decomp `pl10/282ad0_pl10_move_roll_taru.cpp`.
pub fn pl10_move_roll_taru_282ad0(g: &mut dyn Guest, p0: u32) -> u32 {
    let r = run_282ad0(g, &[sx(p0)], &[]);
    r.0 as u32
}

pub(super) fn run_282ad0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let pl = int.first().copied().unwrap_or(0) as u32;
    let m = &mut Mem::with_args(g, int, float);
    (u64::from(move_roll_taru(m, pl)), Ps2F32::ZERO)
}

/// A virtual call through `obj`'s vtable slot at byte offset `slot`.
fn vcall(m: &mut Mem<'_>, obj: u32, slot: u32, args: &[u64]) -> u64 {
    let vt = m.r_u32(obj);
    let f = m.r_u32(vt.wrapping_add(slot));
    let mut a = vec![sx(obj)];
    a.extend_from_slice(args);
    m.call(f, &a, &[]).0
}

fn add_rno0(m: &mut Mem<'_>, pl: u32, n: u8) {
    let r = m.r_u8(pl.wrapping_add(RNO0));
    m.w_u8(pl.wrapping_add(RNO0), r.wrapping_add(n));
}

fn move_roll_taru(m: &mut Mem<'_>, pl: u32) -> u32 {
    let at = |o: u32| pl.wrapping_add(o);
    let mut done = 0;
    let rno0 = m.r_u8(at(RNO0));
    match rno0 {
        0 | 1 => {
            if rno0 == 0 {
                let mot = m.r_u32(at(MOTION));
                vcall(m, mot, VT_SET, &[0xa01, 0]);
                add_rno0(m, pl, 1);
            }
            // Turn towards the target.
            let tgt = m.r_u32(at(TARGET));
            let fl = [
                m.r_f32(at(POS_X)),
                m.r_f32(at(POS_Z)),
                m.r_f32(tgt.wrapping_add(POS_X)),
                m.r_f32(tgt.wrapping_add(POS_Z)),
            ];
            let (dir, _) = m.call(DIR_GET, &[], &fl);
            if m.call(DIR_MOVE, &[sx(at(ROT_Y)), dir, 0x80], &[]).0 == 0 {
                add_rno0(m, pl, 1);
            }
        }
        2 => {
            m.call(COM_WEP_EX_MOTION_SET, &[sx(pl), 4, 0xe3], &[]);
            // A step outside 0..=2 leaves the motion number's low byte as
            // the caller's `$s0` held it; the oracle enters with it zero.
            let no = match m.r_u8(at(RNO1)) {
                2 => {
                    add_rno0(m, pl, 2);
                    0x4e
                }
                1 => {
                    add_rno0(m, pl, 1);
                    0x4d
                }
                0 => {
                    add_rno0(m, pl, 1);
                    0x4c
                }
                _ => 0,
            };
            let mot = m.r_u32(at(MOTION));
            vcall(m, mot, VT_SET, &[no | 0xa00, 0x4_0040]);
        }
        3 => {
            let mot = m.r_u32(at(MOTION));
            if m.call(FRAME_NO_GET, &[sx(mot), 0], &[]).0 >= 0x17 {
                let ry = m.r_i16(at(ROT_Y));
                let tgt = m.r_u32(at(TARGET));
                m.w_i16(tgt.wrapping_add(ROT_Y), ry);
                let fp = m.enter(0x10);
                for (i, w) in [0u32, 0x4040_0000, 0, 0].into_iter().enumerate() {
                    m.w_u32(fp + 4 * i as u32, w);
                }
                let tgt = m.r_u32(at(TARGET));
                let phys = m.r_u32(tgt.wrapping_add(TARGET_PHYSICS));
                super::lcall(
                    m,
                    fp,
                    0x10,
                    PHYSICS_JNT_ENABLE,
                    &[sx(phys), 0, sx(fp)],
                    &[Ps2F32::ZERO],
                );
                m.leave(fp);
                add_rno0(m, pl, 1);
                let tgt = m.r_u32(at(TARGET));
                m.call(
                    SE_CALL,
                    &[0x1808_0600, sx(tgt), sx(tgt.wrapping_add(POS_X)), 0, 0, 0],
                    &[],
                );
            }
        }
        4 => bounce_off(m, pl),
        5 => {
            let mot = m.r_u32(at(MOTION));
            if vcall(m, mot, VT_END_CHECK, &[0]) != 0 {
                m.call(PL_WAIT_PARAM_SET, &[sx(pl), 0], &[]);
                done = 1;
            }
        }
        _ => {}
    }
    let flag = m.r_u64(at(FLAG));
    let bit = if m.r_u8(at(RNO0)) < 5 { 1 } else { 2 };
    m.w_u64(at(FLAG), flag | bit);
    done
}

/// Throws the target's rigid body off along the player's facing.
fn bounce_off(m: &mut Mem<'_>, pl: u32) {
    let at = |o: u32| pl.wrapping_add(o);
    // Frame: rotation matrix (0x40), direction, joint position.
    let fp = m.enter(0x60);
    let (mat, dir, jpos) = (fp, fp + 0x40, fp + 0x50);
    for (i, w) in [0u32, 0, 0x3f80_0000, 0].into_iter().enumerate() {
        m.w_u32(dir + 4 * i as u32, w);
    }
    let tgt = m.r_u32(at(TARGET));
    let ry = sx(m.r_i16(tgt.wrapping_add(ROT_Y)) as u32);
    super::lcall(m, fp, 0x60, VU0_MAKE_MATRIX_XY, &[sx(mat), 0xe00, ry], &[]);
    super::lcall(
        m,
        fp,
        0x60,
        VU0_APPLY_MATRIX,
        &[sx(dir), sx(mat), sx(dir)],
        &[],
    );
    super::lcall(m, fp, 0x60, FPU_NORMALIZE, &[sx(dir), sx(dir)], &[]);

    let row = u32::from(m.r_u8(at(JNT_TBL_ROW)));
    let col = u32::from(m.r_u8(at(JNT_TBL_COL)));
    let jmat = m.r_u32(at(JNT_MAT));
    let tgt = m.r_u32(at(TARGET));
    let phys = m.r_u32(tgt.wrapping_add(TARGET_PHYSICS));
    let tbl = m.r_u32(JNT_TBL.wrapping_add(row << 2));
    let rigid = m.r_u32(phys.wrapping_add(0x10));
    let jdesc = m.r_u32(tbl.wrapping_add(col << 2));
    let joint = u32::from(m.r_u8(jdesc.wrapping_add(8)));
    let src = jmat.wrapping_add(joint << 6).wrapping_add(0x30);
    super::lcall(
        m,
        fp,
        0x60,
        VU0_SCALE_VECTOR,
        &[sx(jpos), sx(src)],
        &[f(0x3c23_d70a)],
    );
    super::lcall(
        m,
        fp,
        0x60,
        REFLECTION_WALL,
        &[sx(rigid), sx(jpos), sx(dir)],
        &[f(0x3e4c_cccd), f(0x3f80_0000), f(0x3f33_3333)],
    );
    m.leave(fp);
    add_rno0(m, pl, 1);
}
