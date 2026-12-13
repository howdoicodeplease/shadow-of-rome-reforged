//! Draft translations of `om1a` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `om1a_init` at `0x3120f0` (740 bytes), from `om1a/3120f0_om1a_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn om1a_init_3120f0(g: &mut dyn Guest, pOm: u32) {
    let mut m = Mem::new(g);
    om1a_init_3120f0_body(&mut m, pOm)
}

fn om1a_init_3120f0_body(m: &mut Mem<'_>, mut pOm: u32) {
    let mut pOf: u32 = 0u32;
    let mut pMod: u32 = 0u32;
    pOf = pOm.wrapping_add(0x780 /* classOM::mFree */);
    pMod = pOm.wrapping_add(0x50 /* classOM::mModel */);
    if (({
        let __a = pOm.wrapping_add(2 /* classOM::mId */);
        m.r_u8(__a)
    } as i32)
        == 26i32)
    {
        {
            let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
            let __v = 0u8;
            m.w_u8(__a, __v);
        }
    } else {
        {
            let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
            let __v = 1u8;
            m.w_u8(__a, __v);
        }
    }
    {
        let __t1 = pMod /* classMODEL::mAttr */;
        {
            let __a = __t1;
            let __v = (m.r_u32(__t1) | 4u32);
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = pOm.wrapping_add(0x14 /* classOM::mRno0 */);
        let __v = 1u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x15 /* classOM::mRno1 */);
        let __v = 1u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x16 /* classOM::mRno2 */);
        let __v = 0u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x17 /* classOM::mRno3 */);
        let __v = 0u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x270 /* classOM::m270 */);
        let __v = 0i16;
        m.w_i16(__a, __v);
    }
    if !({
        let __a = pOm.wrapping_add(0x76c /* classOM::mpHandle */);
        m.r_u32(__a)
    } != 0)
    {
        {
            let __a = pOm.wrapping_add(0x14 /* classOM::mRno0 */);
            let __v = 1u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x15 /* classOM::mRno1 */);
            let __v = 2u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x16 /* classOM::mRno2 */);
            let __v = 0u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x17 /* classOM::mRno3 */);
            let __v = 0u8;
            m.w_u8(__a, __v);
        }
        return;
    }
    {
        let __t2: u32 = pMod;
        let __t3: i32 = 0i32;
        let __t4: i32 = 21i32;
        {
            let _ = m.call(
                0x14def0,
                &[rt::sx(__t2), __t3 as i64 as u64, __t4 as i64 as u64],
                &[],
            );
        }
    };
    {
        let __t5: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
        let __t6: u32 = pOm;
        let __t7: i32 = 1i32;
        {
            let _ = m.call(
                0x173550,
                &[rt::sx(__t5), rt::sx(__t6), __t7 as i64 as u64],
                &[],
            );
        }
    };
    let _ = {
        let __t8: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
        let __t9: i32 = 0i32;
        let __t10: i32 = 5i32;
        let __t11: i32 = (pOm as i32);
        let __t12: u32 = {
            let __a = pOm.wrapping_add(0xe0 /* classOM::mpMatrix */);
            m.r_u32(__a)
        };
        let __t13: u32 = 0x469fe0u32.wrapping_add(
            ({
                let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
                m.r_u8(__a)
            } as u32)
                .wrapping_mul(0x10),
        );
        let __t14: u32 = 0x469fe0u32.wrapping_add(
            ({
                let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
                m.r_u8(__a)
            } as u32)
                .wrapping_mul(0x10),
        );
        let __t15: Ps2F32 = {
            let __a = 0x4b14a0u32.wrapping_add(
                ({
                    let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
                    m.r_u8(__a)
                } as u32)
                    .wrapping_mul(4),
            );
            m.r_f32(__a)
        };
        let __t16: Ps2F32 = {
            let __a = 0x4b14a0u32.wrapping_add(
                ({
                    let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
                    m.r_u8(__a)
                } as u32)
                    .wrapping_mul(4),
            );
            m.r_f32(__a)
        };
        let __t17: i32 = 1i32;
        let __t18: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
        (m.call(
            0x173490,
            &[
                rt::sx(__t8),
                __t9 as i64 as u64,
                __t10 as i64 as u64,
                __t11 as i64 as u64,
                rt::sx(__t12),
                rt::sx(__t13),
                rt::sx(__t14),
                __t17 as i64 as u64,
            ],
            &[__t15, __t16, __t18],
        )
        .0 as u32)
    };
    {
        let __a = ({
            let __t19: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t20: i32 = 0i32;
            (m.call(0x173230, &[rt::sx(__t19), __t20 as i64 as u64], &[])
                .0 as u32)
        })
        .wrapping_add(0x70 /* HIT_WORK::mAttr */);
        let __v = 0xa20000000000000u64;
        m.w_u64(__a, __v);
    }
    if !({
        let __a = pOm.wrapping_add(0x76c /* classOM::mpHandle */);
        m.r_u32(__a)
    } != 0)
    {
        {
            let __a = pOm.wrapping_add(0x14 /* classOM::mRno0 */);
            let __v = 1u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x15 /* classOM::mRno1 */);
            let __v = 2u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x16 /* classOM::mRno2 */);
            let __v = 0u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x17 /* classOM::mRno3 */);
            let __v = 0u8;
            m.w_u8(__a, __v);
        }
        return;
    }
    {
        let __t21: u32 = pOm;
        let __t22: u32 = {
            let __a = pOm.wrapping_add(0x76c /* classOM::mpHandle */);
            m.r_u32(__a)
        };
        om1a_init_3120f0__om1a_adj_entry(m, __t21, __t22)
    };
    {
        let __a = pOf.wrapping_add(off!(OM1A_FREE, pAp));
        let __v = {
            let __t23: u32 = 0x4e8080u32;
            let __t24: u8 = 2u8;
            let __t25: u8 = 14u8;
            let __t26: u32 = pOm;
            let __t27: u32 = 0x46a000u32.wrapping_add(
                ({
                    let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
                    m.r_u8(__a)
                } as u32)
                    .wrapping_mul(0x20),
            );
            let __t28: u32 = (0x46a000u32.wrapping_add(
                ({
                    let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
                    m.r_u8(__a)
                } as u32)
                    .wrapping_mul(0x20),
            ))
            .wrapping_add(0x10);
            let __t29: i16 = 0i16;
            let __t30: i16 = 0i16;
            let __t31: i16 = 0i16;
            let __t32: u16 = 17u16;
            (m.call(
                0x1d7e40,
                &[
                    rt::sx(__t23),
                    __t24 as u64,
                    __t25 as u64,
                    rt::sx(__t26),
                    rt::sx(__t27),
                    rt::sx(__t28),
                    __t29 as i64 as u64,
                    __t30 as i64 as u64,
                    __t31 as i64 as u64,
                    __t32 as u64,
                ],
                &[],
            )
            .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    if !(m.r_u32(pOf.wrapping_add(off!(OM1A_FREE, pAp))) != 0) {
        let _ = {
            let __t33: u32 = 0x4a1060u32;
            (m.call(0x126f60, &[rt::sx(__t33)], &[]).0 as i32)
        };
    } else {
        {
            let __a = (m.r_u32(pOf.wrapping_add(off!(OM1A_FREE, pAp))))
                .wrapping_add(0x10 /* ACT_ATR_PARAM::pOwner */);
            let __v = pOm;
            m.w_u32(__a, __v);
        }
    }
    {
        let __a = pOm.wrapping_add(0x304 /* classOM::m304 */);
        let __v = 10i16;
        m.w_i16(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x382 /* classOM::mLife */);
        let __v = 100i16;
        m.w_i16(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x380 /* classOM::mLife_max */);
        let __v = 100i16;
        m.w_i16(__a, __v);
    }
}

fn om1a_init_3120f0__om1a_adj_entry(m: &mut Mem<'_>, mut pOm: u32, mut pHandle: u32) {
    let mut pOf: u32 = 0u32;
    pOf = pOm.wrapping_add(0x780 /* classOM::mFree */);
    if !(m.r_u8(pOf.wrapping_add(8 /* OM1A_FREE::mEntry */)) != 0) {
        let _ = {
            let __t1: u32 = 0x4c8a60u32;
            let __t2: u32 = pOm;
            let __t3: u32 = pHandle;
            let __t4: u32 = pOm.wrapping_add(0x90 /* classOM::mPos */);
            let __t5: i32 = ({
                let __a = pOm.wrapping_add(0xb2 /* classOM::mRot_y */);
                m.r_i16(__a)
            } as i32);
            let __t6: u32 = 0x46a040u32.wrapping_add(
                ({
                    let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
                    m.r_u8(__a)
                } as u32)
                    .wrapping_mul(0x80),
            );
            let __t7: u32 = (0x46a040u32.wrapping_add(
                ({
                    let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
                    m.r_u8(__a)
                } as u32)
                    .wrapping_mul(0x80),
            ))
            .wrapping_add(0x10);
            let __t8: i32 = 0i32;
            let __t9: i32 = 0i32;
            (m.call(
                0x1458b0,
                &[
                    rt::sx(__t1),
                    rt::sx(__t2),
                    rt::sx(__t3),
                    rt::sx(__t4),
                    __t5 as i64 as u64,
                    rt::sx(__t6),
                    rt::sx(__t7),
                    __t8 as i64 as u64,
                    __t9 as i64 as u64,
                ],
                &[],
            )
            .0 as u32)
        };
        let _ = {
            let __t10: u32 = 0x4c8a60u32;
            let __t11: u32 = pOm;
            let __t12: u32 = pHandle.wrapping_add(0xc);
            let __t13: u32 = pOm.wrapping_add(0x90 /* classOM::mPos */);
            let __t14: i32 = ({
                let __a = pOm.wrapping_add(0xb2 /* classOM::mRot_y */);
                m.r_i16(__a)
            } as i32);
            let __t15: u32 = (0x46a040u32.wrapping_add(
                ({
                    let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
                    m.r_u8(__a)
                } as u32)
                    .wrapping_mul(0x80),
            ))
            .wrapping_add(0x20);
            let __t16: u32 = (0x46a040u32.wrapping_add(
                ({
                    let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
                    m.r_u8(__a)
                } as u32)
                    .wrapping_mul(0x80),
            ))
            .wrapping_add(0x30);
            let __t17: i32 = 0i32;
            let __t18: i32 = 0i32;
            (m.call(
                0x1458b0,
                &[
                    rt::sx(__t10),
                    rt::sx(__t11),
                    rt::sx(__t12),
                    rt::sx(__t13),
                    __t14 as i64 as u64,
                    rt::sx(__t15),
                    rt::sx(__t16),
                    __t17 as i64 as u64,
                    __t18 as i64 as u64,
                ],
                &[],
            )
            .0 as u32)
        };
        let _ = {
            let __t19: u32 = 0x4c8a60u32;
            let __t20: u32 = pOm;
            let __t21: u32 = pHandle.wrapping_add(0x18);
            let __t22: u32 = pOm.wrapping_add(0x90 /* classOM::mPos */);
            let __t23: i32 = ({
                let __a = pOm.wrapping_add(0xb2 /* classOM::mRot_y */);
                m.r_i16(__a)
            } as i32);
            let __t24: u32 = (0x46a040u32.wrapping_add(
                ({
                    let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
                    m.r_u8(__a)
                } as u32)
                    .wrapping_mul(0x80),
            ))
            .wrapping_add(0x40);
            let __t25: u32 = (0x46a040u32.wrapping_add(
                ({
                    let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
                    m.r_u8(__a)
                } as u32)
                    .wrapping_mul(0x80),
            ))
            .wrapping_add(0x50);
            let __t26: i32 = 0i32;
            let __t27: i32 = 0i32;
            (m.call(
                0x1458b0,
                &[
                    rt::sx(__t19),
                    rt::sx(__t20),
                    rt::sx(__t21),
                    rt::sx(__t22),
                    __t23 as i64 as u64,
                    rt::sx(__t24),
                    rt::sx(__t25),
                    __t26 as i64 as u64,
                    __t27 as i64 as u64,
                ],
                &[],
            )
            .0 as u32)
        };
        let _ = {
            let __t28: u32 = 0x4c8a60u32;
            let __t29: u32 = pOm;
            let __t30: u32 = pHandle.wrapping_add(0x24);
            let __t31: u32 = pOm.wrapping_add(0x90 /* classOM::mPos */);
            let __t32: i32 = ({
                let __a = pOm.wrapping_add(0xb2 /* classOM::mRot_y */);
                m.r_i16(__a)
            } as i32);
            let __t33: u32 = (0x46a040u32.wrapping_add(
                ({
                    let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
                    m.r_u8(__a)
                } as u32)
                    .wrapping_mul(0x80),
            ))
            .wrapping_add(0x60);
            let __t34: u32 = (0x46a040u32.wrapping_add(
                ({
                    let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
                    m.r_u8(__a)
                } as u32)
                    .wrapping_mul(0x80),
            ))
            .wrapping_add(0x70);
            let __t35: i32 = 0i32;
            let __t36: i32 = 0i32;
            (m.call(
                0x1458b0,
                &[
                    rt::sx(__t28),
                    rt::sx(__t29),
                    rt::sx(__t30),
                    rt::sx(__t31),
                    __t32 as i64 as u64,
                    rt::sx(__t33),
                    rt::sx(__t34),
                    __t35 as i64 as u64,
                    __t36 as i64 as u64,
                ],
                &[],
            )
            .0 as u32)
        };
        m.w_u8(pOf.wrapping_add(8 /* OM1A_FREE::mEntry */), 1u8);
    }
}

pub(super) fn run_3120f0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        om1a_init_3120f0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::OM1A_FREE, pAp) == 0xc);
};
