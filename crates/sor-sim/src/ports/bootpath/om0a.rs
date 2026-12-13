//! `om0a` functions on the boot path (drafts from `tools/decomp2rs`, verified by port-check).

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}


/// `Om0a_hit_work_set` at `0x293740` (444 bytes), from `om0a/293740_Om0a_hit_work_set.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn om0a_hit_work_set_293740(g: &mut dyn Guest, pOm: u32, no: i32, wheel_r: Ps2F32) {
    let mut m = Mem::new(g);
    om0a_hit_work_set_293740_body(&mut m, pOm, no, wheel_r)
}

fn om0a_hit_work_set_293740_body(m: &mut Mem<'_>, mut pOm: u32, mut no: i32, mut wheel_r: Ps2F32) {
    let mut flg: u32 = 0u32;
    flg = ((({ let __a = pOm.wrapping_add(0x1a /* classOM::mType */); m.r_u8(__a) } as i32) == 3i32) as u32);
    if (no == 0i32) {
        if (flg != 0) {
            m.w_f32(0x459da0u32.wrapping_add(0x10), (Ps2F32::from_bits(0x40800000) /* 4.0 */ + wheel_r));
        }
        {
            let __t1: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t2: i32 = 0i32;
            let __t3: i32 = 14i32;
            let __t4: i32 = (pOm as i32);
            let __t5: u32 = ({ let __a = pOm.wrapping_add(0xe0 /* classOM::mpJoint */); m.r_u32(__a) }).wrapping_add(0x100);
            let __t6: u32 = 0x459da0u32.wrapping_add(flg.wrapping_mul(0x10));
            let __t7: u32 = 0x459da0u32.wrapping_add(flg.wrapping_mul(0x10));
            let __t8: Ps2F32 = Ps2F32::from_bits(0x42200000) /* 40.0 */;
            let __t9: Ps2F32 = Ps2F32::from_bits(0x42200000) /* 40.0 */;
            let __t10: i32 = 1i32;
            let __t11: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
            {
            let _ = m.call(0x173490, &[rt::sx(__t1), __t2 as i64 as u64, __t3 as i64 as u64, __t4 as i64 as u64, rt::sx(__t5), rt::sx(__t6), rt::sx(__t7), __t10 as i64 as u64], &[__t8, __t9, __t11]);
        }
        };
        {
            let __a = ({
            let __t12: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t13: i32 = 0i32;
            (m.call(0x173230, &[rt::sx(__t12), __t13 as i64 as u64], &[]).0 as u32)
        }).wrapping_add(0x70 /* HIT_WORK::mAttr */);
            let __v = 0x14000000002u64;
            m.w_u64(__a, __v);
        }
        {
            let __a = ({
            let __t14: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t15: i32 = 0i32;
            (m.call(0x173230, &[rt::sx(__t14), __t15 as i64 as u64], &[]).0 as u32)
        }).wrapping_add(0x68 /* HIT_WORK::mPower */);
            let __v = 4u16;
            m.w_u16(__a, __v);
        }
        {
            let __a = ({
            let __t16: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t17: i32 = 0i32;
            (m.call(0x173230, &[rt::sx(__t16), __t17 as i64 as u64], &[]).0 as u32)
        }).wrapping_add(0x6c /* HIT_WORK::m6c */);
            let __v = 0u16;
            m.w_u16(__a, __v);
        }
        {
            let __a = ({
            let __t18: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t19: i32 = 0i32;
            (m.call(0x173230, &[rt::sx(__t18), __t19 as i64 as u64], &[]).0 as u32)
        }).wrapping_add(0x80 /* HIT_WORK::mType */);
            let __v = 5u8;
            m.w_u8(__a, __v);
        }
    } else {
        if (flg != 0) {
            m.w_f32(0x459dc0u32.wrapping_add(0x10), (Ps2F32::from_bits(0x3f800000) /* 1.0 */ - wheel_r));
        }
        {
            let __t20: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t21: i32 = 1i32;
            let __t22: i32 = 14i32;
            let __t23: i32 = (pOm as i32);
            let __t24: u32 = ({ let __a = pOm.wrapping_add(0xe0 /* classOM::mpJoint */); m.r_u32(__a) }).wrapping_add(0x140);
            let __t25: u32 = 0x459dc0u32.wrapping_add(flg.wrapping_mul(0x10));
            let __t26: u32 = 0x459dc0u32.wrapping_add(flg.wrapping_mul(0x10));
            let __t27: Ps2F32 = Ps2F32::from_bits(0x42200000) /* 40.0 */;
            let __t28: Ps2F32 = Ps2F32::from_bits(0x42200000) /* 40.0 */;
            let __t29: i32 = 1i32;
            let __t30: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
            {
            let _ = m.call(0x173490, &[rt::sx(__t20), __t21 as i64 as u64, __t22 as i64 as u64, __t23 as i64 as u64, rt::sx(__t24), rt::sx(__t25), rt::sx(__t26), __t29 as i64 as u64], &[__t27, __t28, __t30]);
        }
        };
        {
            let __a = ({
            let __t31: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t32: i32 = 1i32;
            (m.call(0x173230, &[rt::sx(__t31), __t32 as i64 as u64], &[]).0 as u32)
        }).wrapping_add(0x70 /* HIT_WORK::mAttr */);
            let __v = 0x14000000002u64;
            m.w_u64(__a, __v);
        }
        {
            let __a = ({
            let __t33: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t34: i32 = 1i32;
            (m.call(0x173230, &[rt::sx(__t33), __t34 as i64 as u64], &[]).0 as u32)
        }).wrapping_add(0x68 /* HIT_WORK::mPower */);
            let __v = 4u16;
            m.w_u16(__a, __v);
        }
        {
            let __a = ({
            let __t35: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t36: i32 = 1i32;
            (m.call(0x173230, &[rt::sx(__t35), __t36 as i64 as u64], &[]).0 as u32)
        }).wrapping_add(0x6c /* HIT_WORK::m6c */);
            let __v = 0u16;
            m.w_u16(__a, __v);
        }
        {
            let __a = ({
            let __t37: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t38: i32 = 1i32;
            (m.call(0x173230, &[rt::sx(__t37), __t38 as i64 as u64], &[]).0 as u32)
        }).wrapping_add(0x80 /* HIT_WORK::mType */);
            let __v = 5u8;
            m.w_u8(__a, __v);
        }
    }
}

pub(super) fn run_293740(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        om0a_hit_work_set_293740_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32, rt_arg(int, 1) as i32, float.get(0).copied().unwrap_or(Ps2F32::ZERO));
        (0, Ps2F32::ZERO)
    }
}

