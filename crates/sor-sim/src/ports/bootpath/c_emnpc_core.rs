//! `c_emnpc_core` functions on the boot path (drafts from `tools/decomp2rs`, verified by port-check).

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}


/// `classEMNPC_CORE::init_param_hit_init` at `0x24ed10` (348 bytes), from `c_emnpc_core/24ed10_init_param_hit_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn init_param_hit_init_24ed10(g: &mut dyn Guest, this: u32, pHit_tbl: u32) -> i32 {
    let mut m = Mem::new(g);
    init_param_hit_init_24ed10_body(&mut m, this, pHit_tbl)
}

fn init_param_hit_init_24ed10_body(m: &mut Mem<'_>, this: u32, mut pHit_tbl: u32) -> i32 {
    let mut pHit_size: u32 = 0u32;
    let mut pPos0: u32 = 0u32;
    let mut pPos1: u32 = 0u32;
    let mut pMat: u32 = 0u32;
    let mut i: i32 = 0i32;
    let mut rep: i32 = 0i32;
    rep = 0i32;
    if ((pHit_tbl as u32) != 0u32) {
        let _ = {
            let __t1: u32 = this.wrapping_add(0x430 /* classEMNPC_CORE::mHit */);
            let __t2: u32 = this;
            let __t3: i32 = m.r_i32(pHit_tbl /* EM_HIT_INIT_TBL::num */);
            (m.call(0x173550, &[rt::sx(__t1), rt::sx(__t2), __t3 as i64 as u64], &[]).0 as u32)
        };
        pHit_size = m.r_u32(pHit_tbl.wrapping_add(4 /* EM_HIT_INIT_TBL::pSize */));
        i = 0i32;
        'l0: loop {
            m.step();
            if !((i < m.r_i32(pHit_tbl /* EM_HIT_INIT_TBL::num */))) {
                break;
            }
            if ((m.r_u32(pHit_size.wrapping_add(off!(EM_HIT_SIZE_TBL, pOfs0))) as u32) == 0u32) {
                if ((m.r_i8(pHit_size.wrapping_add(2 /* EM_HIT_SIZE_TBL::jnt0 */)) as i32) < 0i32) {
                    pPos0 = (this.wrapping_add(0x60 /* classEMNPC_CORE::mMat */)).wrapping_add(0x30);
                } else {
                    pPos0 = ((m.r_u32(this.wrapping_add(0xe0 /* classEMNPC_CORE::mpJnt */))).wrapping_add((m.r_i8(pHit_size.wrapping_add(2 /* EM_HIT_SIZE_TBL::jnt0 */)) as u32).wrapping_mul(0x40)) /* JNT_WORK::mat */).wrapping_add(0x30);
                }
                if ((m.r_i8(pHit_size.wrapping_add(3 /* EM_HIT_SIZE_TBL::jnt1 */)) as i32) < 0i32) {
                    pPos1 = (this.wrapping_add(0x60 /* classEMNPC_CORE::mMat */)).wrapping_add(0x30);
                } else {
                    pPos1 = ((m.r_u32(this.wrapping_add(0xe0 /* classEMNPC_CORE::mpJnt */))).wrapping_add((m.r_i8(pHit_size.wrapping_add(3 /* EM_HIT_SIZE_TBL::jnt1 */)) as u32).wrapping_mul(0x40)) /* JNT_WORK::mat */).wrapping_add(0x30);
                }
                let _ = {
                    let __t4: u32 = this.wrapping_add(0x430 /* classEMNPC_CORE::mHit */);
                    let __t5: i32 = i;
                    let __t6: i32 = (m.r_u8(pHit_size /* EM_HIT_SIZE_TBL::hit_id */) as i32);
                    let __t7: i32 = (this as i32);
                    let __t8: u32 = pPos0;
                    let __t9: u32 = pPos1;
                    let __t10: Ps2F32 = m.r_f32(pHit_size.wrapping_add(off!(EM_HIT_SIZE_TBL, rad0)));
                    let __t11: Ps2F32 = m.r_f32(pHit_size.wrapping_add(off!(EM_HIT_SIZE_TBL, rad1)));
                    let __t12: i32 = (m.r_i16(pHit_size.wrapping_add(off!(EM_HIT_SIZE_TBL, hit_num))) as i32);
                    let __t13: Ps2F32 = Ps2F32::from_i32(m.r_i16(pHit_size.wrapping_add(0x16 /* EM_HIT_SIZE_TBL::time_div */)) as i32);
                    (m.call(0x1734f0, &[rt::sx(__t4), __t5 as i64 as u64, __t6 as i64 as u64, __t7 as i64 as u64, rt::sx(__t8), rt::sx(__t9), __t12 as i64 as u64], &[__t10, __t11, __t13]).0 as u32)
                };
            } else {
                if ((m.r_i8(pHit_size.wrapping_add(2 /* EM_HIT_SIZE_TBL::jnt0 */)) as i32) < 0i32) {
                    pMat = this.wrapping_add(0x60 /* classEMNPC_CORE::mMat */);
                } else {
                    pMat = (m.r_u32(this.wrapping_add(0xe0 /* classEMNPC_CORE::mpJnt */))).wrapping_add((m.r_i8(pHit_size.wrapping_add(2 /* EM_HIT_SIZE_TBL::jnt0 */)) as u32).wrapping_mul(0x40)) /* JNT_WORK::mat */;
                }
                let _ = {
                    let __t14: u32 = this.wrapping_add(0x430 /* classEMNPC_CORE::mHit */);
                    let __t15: i32 = i;
                    let __t16: i32 = (m.r_u8(pHit_size /* EM_HIT_SIZE_TBL::hit_id */) as i32);
                    let __t17: i32 = (this as i32);
                    let __t18: u32 = pMat;
                    let __t19: u32 = m.r_u32(pHit_size.wrapping_add(off!(EM_HIT_SIZE_TBL, pOfs0)));
                    let __t20: u32 = m.r_u32(pHit_size.wrapping_add(off!(EM_HIT_SIZE_TBL, pOfs1)));
                    let __t21: Ps2F32 = m.r_f32(pHit_size.wrapping_add(off!(EM_HIT_SIZE_TBL, rad0)));
                    let __t22: Ps2F32 = m.r_f32(pHit_size.wrapping_add(off!(EM_HIT_SIZE_TBL, rad1)));
                    let __t23: i32 = (m.r_i16(pHit_size.wrapping_add(off!(EM_HIT_SIZE_TBL, hit_num))) as i32);
                    let __t24: Ps2F32 = Ps2F32::from_i32(m.r_i16(pHit_size.wrapping_add(0x16 /* EM_HIT_SIZE_TBL::time_div */)) as i32);
                    (m.call(0x173490, &[rt::sx(__t14), __t15 as i64 as u64, __t16 as i64 as u64, __t17 as i64 as u64, rt::sx(__t18), rt::sx(__t19), rt::sx(__t20), __t23 as i64 as u64], &[__t21, __t22, __t24]).0 as u32)
                };
            }
            i = i.wrapping_add(1i32);
            pHit_size = pHit_size.wrapping_add(0x18);
        }
        rep = 1i32;
    }
    return rep;
}

pub(super) fn run_24ed10(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (rt::sx(init_param_hit_init_24ed10_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32, rt_arg(int, 1) as u32) as u32), Ps2F32::ZERO)
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::EM_HIT_SIZE_TBL, hit_num) == 0x14);
    assert!(core::mem::offset_of!(sor_types::EM_HIT_SIZE_TBL, pOfs0) == 0x4);
    assert!(core::mem::offset_of!(sor_types::EM_HIT_SIZE_TBL, pOfs1) == 0x8);
    assert!(core::mem::offset_of!(sor_types::EM_HIT_SIZE_TBL, rad0) == 0xc);
    assert!(core::mem::offset_of!(sor_types::EM_HIT_SIZE_TBL, rad1) == 0x10);
};

