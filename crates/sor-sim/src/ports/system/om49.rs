//! Draft translations of `om49` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `om49_init` at `0x3b95f0` (792 bytes), from `om49/3b95f0_om49_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn om49_init_3b95f0(g: &mut dyn Guest, pOm: u32) {
    let mut m = Mem::new(g);
    om49_init_3b95f0_body(&mut m, pOm)
}

fn om49_init_3b95f0_body(m: &mut Mem<'_>, mut pOm: u32) {
    let mut pOf: u32 = 0u32;
    let mut pMod: u32 = 0u32;
    pOf = pOm.wrapping_add(0x780 /* classOM::mFree */);
    pMod = pOm.wrapping_add(0x50 /* classOM::mModel */);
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
        let __a = pOm.wrapping_add(0x270 /* classOM::mTimer0 */);
        let __v = 0i16;
        m.w_i16(__a, __v);
    }
    {
        let __a = pOf /* OM49_FREE::mpBuf */;
        let __v = {
            let __t1: u32 = 0x4bd6c0u32;
            let __t2: u32 = (({
                let __a = pOm.wrapping_add(0xba /* classOM::mBuf_size */);
                m.r_u16(__a)
            } as i32)
                .wrapping_shl(7u32) as u32);
            let __t3: i32 = 16i32;
            (m.call(
                0x12c6c0,
                &[rt::sx(__t1), rt::sx(__t2), __t3 as i64 as u64],
                &[],
            )
            .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    if !(m.r_u32(pOf /* OM49_FREE::mpBuf */) != 0) {
        {
            let __a = pOm.wrapping_add(0x14 /* classOM::mRno0 */);
            let __v = 2u8;
            m.w_u8(__a, __v);
        }
        {
            let __a = pOm.wrapping_add(0x15 /* classOM::mRno1 */);
            let __v = 0u8;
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
    let _ = {
        let __t4: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
        let __t5: u32 = pOm;
        let __t6: i32 = 3i32;
        (m.call(
            0x173550,
            &[rt::sx(__t4), rt::sx(__t5), __t6 as i64 as u64],
            &[],
        )
        .0 as u32)
    };
    let _ = {
        let __t7: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
        let __t8: i32 = 0i32;
        let __t9: i32 = 5i32;
        let __t10: i32 = (pOm as i32);
        let __t11: u32 =
            (m.r_u32(pMod.wrapping_add(0x90 /* retail: lw 144(s0) */))).wrapping_add(0x40);
        let __t12: u32 = 0x484990u32;
        let __t13: u32 = 0x4849a0u32;
        let __t14: Ps2F32 = Ps2F32::from_bits(0x41f00000) /* 30.0 */;
        let __t15: Ps2F32 = Ps2F32::from_bits(0x41f00000) /* 30.0 */;
        let __t16: i32 = 3i32;
        let __t17: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
        (m.call(
            0x173490,
            &[
                rt::sx(__t7),
                __t8 as i64 as u64,
                __t9 as i64 as u64,
                __t10 as i64 as u64,
                rt::sx(__t11),
                rt::sx(__t12),
                rt::sx(__t13),
                __t16 as i64 as u64,
            ],
            &[__t14, __t15, __t17],
        )
        .0 as u32)
    };
    {
        let __a = ({
            let __t18: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t19: i32 = 0i32;
            (m.call(0x173230, &[rt::sx(__t18), __t19 as i64 as u64], &[])
                .0 as u32)
        })
        .wrapping_add(0x70 /* HIT_WORK::mAttr */);
        let __v = 0xa20000000000000u64;
        m.w_u64(__a, __v);
    }
    let _ = {
        let __t20: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
        let __t21: i32 = 1i32;
        let __t22: i32 = 4i32;
        let __t23: i32 = (pOm as i32);
        let __t24: u32 = m.r_u32(pMod.wrapping_add(0x90 /* retail: lw 144(s0) */));
        let __t25: u32 = 0x4849b0u32;
        let __t26: u32 = 0x4849c0u32;
        let __t27: Ps2F32 = Ps2F32::from_bits(0x41a00000) /* 20.0 */;
        let __t28: Ps2F32 = Ps2F32::from_bits(0x41200000) /* 10.0 */;
        let __t29: i32 = 15i32;
        let __t30: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
        (m.call(
            0x173490,
            &[
                rt::sx(__t20),
                __t21 as i64 as u64,
                __t22 as i64 as u64,
                __t23 as i64 as u64,
                rt::sx(__t24),
                rt::sx(__t25),
                rt::sx(__t26),
                __t29 as i64 as u64,
            ],
            &[__t27, __t28, __t30],
        )
        .0 as u32)
    };
    {
        let __a = ({
            let __t31: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t32: i32 = 1i32;
            (m.call(0x173230, &[rt::sx(__t31), __t32 as i64 as u64], &[])
                .0 as u32)
        })
        .wrapping_add(0x70 /* HIT_WORK::mAttr */);
        let __v = 0x12012000008u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = ({
            let __t33: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t34: i32 = 1i32;
            (m.call(0x173230, &[rt::sx(__t33), __t34 as i64 as u64], &[])
                .0 as u32)
        })
        .wrapping_add(0x68 /* HIT_WORK::m68 */);
        let __v = 200u16;
        m.w_u16(__a, __v);
    }
    {
        let __a = ({
            let __t35: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t36: i32 = 1i32;
            (m.call(0x173230, &[rt::sx(__t35), __t36 as i64 as u64], &[])
                .0 as u32)
        })
        .wrapping_add(0x6c /* HIT_WORK::m6c */);
        let __v = 100u16;
        m.w_u16(__a, __v);
    }
    {
        let __a = ({
            let __t37: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t38: i32 = 1i32;
            (m.call(0x173230, &[rt::sx(__t37), __t38 as i64 as u64], &[])
                .0 as u32)
        })
        .wrapping_add(0x80 /* HIT_WORK::m80 */);
        let __v = 5u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = ({
            let __t39: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t40: i32 = 1i32;
            (m.call(0x173230, &[rt::sx(__t39), __t40 as i64 as u64], &[])
                .0 as u32)
        })
        .wrapping_add(0xb0 /* HIT_WORK::mb0 */);
        let __v = 0x100000002u64;
        m.w_u64(__a, __v);
    }
    let _ = {
        let __t41: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
        let __t42: i32 = 2i32;
        let __t43: i32 = 4i32;
        let __t44: i32 = (pOm as i32);
        let __t45: u32 = m.r_u32(pMod.wrapping_add(0x90 /* retail: lw 144(s0) */));
        let __t46: u32 = 0x4849d0u32;
        let __t47: u32 = 0x4849e0u32;
        let __t48: Ps2F32 = Ps2F32::from_bits(0x41a00000) /* 20.0 */;
        let __t49: Ps2F32 = Ps2F32::from_bits(0x41200000) /* 10.0 */;
        let __t50: i32 = 15i32;
        let __t51: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
        (m.call(
            0x173490,
            &[
                rt::sx(__t41),
                __t42 as i64 as u64,
                __t43 as i64 as u64,
                __t44 as i64 as u64,
                rt::sx(__t45),
                rt::sx(__t46),
                rt::sx(__t47),
                __t50 as i64 as u64,
            ],
            &[__t48, __t49, __t51],
        )
        .0 as u32)
    };
    {
        let __a = ({
            let __t52: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t53: i32 = 2i32;
            (m.call(0x173230, &[rt::sx(__t52), __t53 as i64 as u64], &[])
                .0 as u32)
        })
        .wrapping_add(0x70 /* HIT_WORK::mAttr */);
        let __v = 0x12012000008u64;
        m.w_u64(__a, __v);
    }
    {
        let __a = ({
            let __t54: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t55: i32 = 2i32;
            (m.call(0x173230, &[rt::sx(__t54), __t55 as i64 as u64], &[])
                .0 as u32)
        })
        .wrapping_add(0x68 /* HIT_WORK::m68 */);
        let __v = 200u16;
        m.w_u16(__a, __v);
    }
    {
        let __a = ({
            let __t56: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t57: i32 = 2i32;
            (m.call(0x173230, &[rt::sx(__t56), __t57 as i64 as u64], &[])
                .0 as u32)
        })
        .wrapping_add(0x6c /* HIT_WORK::m6c */);
        let __v = 100u16;
        m.w_u16(__a, __v);
    }
    {
        let __a = ({
            let __t58: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t59: i32 = 2i32;
            (m.call(0x173230, &[rt::sx(__t58), __t59 as i64 as u64], &[])
                .0 as u32)
        })
        .wrapping_add(0x80 /* HIT_WORK::m80 */);
        let __v = 5u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = ({
            let __t60: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t61: i32 = 2i32;
            (m.call(0x173230, &[rt::sx(__t60), __t61 as i64 as u64], &[])
                .0 as u32)
        })
        .wrapping_add(0xb0 /* HIT_WORK::mb0 */);
        let __v = 0x100000002u64;
        m.w_u64(__a, __v);
    }
    let _ = {
        let __t62: u32 = pOm.wrapping_add(0x43c /* classOM::mLockon */);
        let __t63: u32 = pOm;
        let __t64: i32 = 1i32;
        (m.call(
            0x173760,
            &[rt::sx(__t62), rt::sx(__t63), __t64 as i64 as u64],
            &[],
        )
        .0 as u32)
    };
    let _ = {
        let __t65: u32 = pOm.wrapping_add(0x43c /* classOM::mLockon */);
        let __t66: i32 = 0i32;
        let __t67: u8 = 1u8;
        let __t68: u8 = 0u8;
        let __t69: u32 = m.r_u32(pMod.wrapping_add(0x90 /* retail: lw 144(s0) */));
        let __t70: u32 = 0x4849f0u32;
        let __t71: Ps2F32 = Ps2F32::from_bits(0x43fa0000) /* 500.0 */;
        (m.call(
            0x1736f0,
            &[
                rt::sx(__t65),
                __t66 as i64 as u64,
                __t67 as u64,
                __t68 as u64,
                rt::sx(__t69),
                rt::sx(__t70),
            ],
            &[__t71],
        )
        .0 as u32)
    };
    {
        let __t72: u32 = pMod;
        let __t73: u32 = pOm;
        {
            let _ = m.call(0x14df40, &[rt::sx(__t72), rt::sx(__t73)], &[]);
        }
    };
    {
        let __t74: u32 = pMod;
        let __t75: i32 = 0i32;
        let __t76: i32 = 21i32;
        {
            let _ = m.call(
                0x14def0,
                &[rt::sx(__t74), __t75 as i64 as u64, __t76 as i64 as u64],
                &[],
            );
        }
    };
    let _ = {
        let __t77: u32 = pOm.wrapping_add(0x280 /* classOM::mAdj */);
        let __t78: u32 = pOm;
        let __t79: i32 = 1i32;
        let __t80: u32 = 0x3020u32;
        (m.call(
            0x1720d0,
            &[
                rt::sx(__t77),
                rt::sx(__t78),
                __t79 as i64 as u64,
                rt::sx(__t80),
            ],
            &[],
        )
        .0 as u32)
    };
    let _ = {
        let __t81: u32 = pOm.wrapping_add(0x280 /* classOM::mAdj */);
        let __t82: u32 = 0x484a10u32;
        let __t83: u32 = 0x0u32;
        let __t84: u32 = 0x560960u32;
        (m.call(
            0x171ef0,
            &[rt::sx(__t81), rt::sx(__t82), rt::sx(__t83), rt::sx(__t84)],
            &[],
        )
        .0 as u32)
    };
    {
        let __a = pOm.wrapping_add(0x304 /* classOM::mWeight */);
        let __v = 0x1f4i16;
        m.w_i16(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x380 /* classOM::m380 */);
        let __v = 0x190i16;
        m.w_i16(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x382 /* classOM::m382 */);
        let __v = 0x190i16;
        m.w_i16(__a, __v);
    }
}

pub(super) fn run_3b95f0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        om49_init_3b95f0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}
