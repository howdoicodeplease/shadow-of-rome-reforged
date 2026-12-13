//! Draft translations of `om80` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `om80_init_normal` at `0x29aba0` (1504 bytes), from `om80/29aba0_om80_init_normal.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn om80_init_normal_29aba0(g: &mut dyn Guest, pOm: u32) {
    let mut m = Mem::new(g);
    om80_init_normal_29aba0_body(&mut m, pOm)
}

fn om80_init_normal_29aba0_body(m: &mut Mem<'_>, mut pOm: u32) {
    let mut pOf: u32 = 0u32;
    let mut pos: u32 = 0u32;
    let mut pMod: u32 = 0u32;
    let mut rot: u16 = 0u16;
    let mut no: u32 = 0u32;
    let mut area: i32 = 0i32;
    let mut area2: i32 = 0i32;
    let mut p: u32 = 0u32;
    let mut tail: u32 = 0u32;
    let mut arg: u32 = 0u32;
    pOf = pOm.wrapping_add(off!(classOM, mOm_free));
    pos = {
        let __a = pOm.wrapping_add(0x76c /* classOM::mpPos */);
        m.r_u32(__a)
    };
    pMod = pOm.wrapping_add(0x50 /* classOM::mModel */);
    if ({
        let __t1: u32 = 0x552258u32;
        let __t2: u32 = (({
            let __a = pOm.wrapping_add(0x19 /* classOM::mFlag_no */);
            m.r_u8(__a)
        } as i32)
            .wrapping_mul(2i32) as u32);
        om80_init_normal_29aba0__flag_ck(m, __t1, __t2)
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
    if ((pos as u32) == 0u32) {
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
        let __t3: u32 = pOm;
        let __t4: u32 = pos;
        om80_init_normal_29aba0__om80_adj_add(m, __t3, __t4)
    };
    {
        if (!((m.r_u32(pOf.wrapping_add(0x14 /* OM80_FREE::mFlag */)) & 0x8000u32) != 0)
            && ({
                area2 = {
                    let __a = 0x45a148u32.wrapping_add(
                        ((({
                            let __a = pOm.wrapping_add(0x1a /* classOM::mArea_no */);
                            m.r_u8(__a)
                        } as i32)
                            & 127i32)
                            .wrapping_mul(4i32) as u32)
                            .wrapping_mul(4),
                    );
                    m.r_i32(__a)
                };
                let __t5: i32 = area2;
                __t5
            } != 0i32))
        {
            if ({
                let __t6: u32 = 0x552230u32;
                let __t7: u32 = (area2 as u32);
                om80_init_normal_29aba0__flag_ck(m, __t6, __t7)
            } != 0)
            {
                {
                    let __t8 = pOf.wrapping_add(0x14 /* OM80_FREE::mFlag */);
                    {
                        let __a = __t8;
                        let __v = (m.r_u32(__t8) | 4u32);
                        m.w_u32(__a, __v);
                    }
                }
            } else {
                let _ = {
                    let __t9: u32 = 0x526f50u32;
                    let __t10: i32 = 1i32;
                    let __t11: i32 = (-1i32);
                    let __t12: u32 = pOm.wrapping_add(0x60);
                    let __t13: u32 = (0x45a300u32.wrapping_add(
                        ({
                            let __a = 0x459e70u32.wrapping_add(
                                ({
                                    let __a = pOm.wrapping_add(2 /* classOM::mId */);
                                    m.r_u8(__a)
                                } as u32)
                                    .wrapping_mul(4),
                            );
                            m.r_i32(__a)
                        } as u32)
                            .wrapping_mul(0x80),
                    )/* OM80_DATA::v */)
                    .wrapping_add(0x60);
                    let __t14: u32 = (0x45a300u32.wrapping_add(
                        ({
                            let __a = 0x459e70u32.wrapping_add(
                                ({
                                    let __a = pOm.wrapping_add(2 /* classOM::mId */);
                                    m.r_u8(__a)
                                } as u32)
                                    .wrapping_mul(4),
                            );
                            m.r_i32(__a)
                        } as u32)
                            .wrapping_mul(0x80),
                    )/* OM80_DATA::v */)
                    .wrapping_add(0x70);
                    (m.call(
                        0x297800,
                        &[
                            rt::sx(__t9),
                            __t10 as i64 as u64,
                            __t11 as i64 as u64,
                            rt::sx(__t12),
                            rt::sx(__t13),
                            rt::sx(__t14),
                        ],
                        &[],
                    )
                    .0 as i32)
                };
            }
        } else {
            if ({
                area = {
                    let __a = 0x45a144u32.wrapping_add(
                        ((({
                            let __a = pOm.wrapping_add(0x1a /* classOM::mArea_no */);
                            m.r_u8(__a)
                        } as i32)
                            & 127i32)
                            .wrapping_mul(4i32) as u32)
                            .wrapping_mul(4),
                    );
                    m.r_i32(__a)
                };
                let __t15: i32 = area;
                __t15
            } != 0i32)
            {
                if ({
                    let __t16: u32 = 0x552258u32;
                    let __t17: u32 = ((({
                        let __a = pOm.wrapping_add(0x19 /* classOM::mFlag_no */);
                        m.r_u8(__a)
                    } as i32)
                        .wrapping_mul(2i32))
                    .wrapping_add(1i32) as u32);
                    om80_init_normal_29aba0__flag_ck(m, __t16, __t17)
                } != 0)
                {
                    if ((m.r_u32(pOf.wrapping_add(0x14 /* OM80_FREE::mFlag */)) & 0x1000u32) != 0) {
                        {
                            let __t18 = pOf.wrapping_add(0x14 /* OM80_FREE::mFlag */);
                            {
                                let __a = __t18;
                                let __v = (m.r_u32(__t18) | 32u32);
                                m.w_u32(__a, __v);
                            }
                        }
                    }
                } else {
                    {
                        let __a = pOm.wrapping_add(0x5a8 /* classOM::mArea_id */);
                        let __v = (area as i16);
                        m.w_i16(__a, __v);
                    }
                    let _ = {
                        let __t19: u32 = 0x526f50u32;
                        let __t20: i32 = 1i32;
                        let __t21: i32 = (-1i32);
                        let __t22: u32 = pOm.wrapping_add(0x60);
                        let __t23: u32 = (0x45a300u32.wrapping_add(
                            ({
                                let __a = 0x459e70u32.wrapping_add(
                                    ({
                                        let __a = pOm.wrapping_add(2 /* classOM::mId */);
                                        m.r_u8(__a)
                                    } as u32)
                                        .wrapping_mul(4),
                                );
                                m.r_i32(__a)
                            } as u32)
                                .wrapping_mul(0x80),
                        )/* OM80_DATA::v */)
                        .wrapping_add(0x60);
                        let __t24: u32 = (0x45a300u32.wrapping_add(
                            ({
                                let __a = 0x459e70u32.wrapping_add(
                                    ({
                                        let __a = pOm.wrapping_add(2 /* classOM::mId */);
                                        m.r_u8(__a)
                                    } as u32)
                                        .wrapping_mul(4),
                                );
                                m.r_i32(__a)
                            } as u32)
                                .wrapping_mul(0x80),
                        )/* OM80_DATA::v */)
                        .wrapping_add(0x70);
                        (m.call(
                            0x297800,
                            &[
                                rt::sx(__t19),
                                __t20 as i64 as u64,
                                __t21 as i64 as u64,
                                rt::sx(__t22),
                                rt::sx(__t23),
                                rt::sx(__t24),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                }
            }
        }
    }
    if ((m.r_u32(pOf.wrapping_add(0x14 /* OM80_FREE::mFlag */)) & 1u32) != 0) {
        let _ = {
            let __t25: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t26: u32 = pOm;
            let __t27: i32 = 1i32;
            (m.call(
                0x173550,
                &[rt::sx(__t25), rt::sx(__t26), __t27 as i64 as u64],
                &[],
            )
            .0 as u32)
        };
        let _ = {
            let __t28: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
            let __t29: i32 = 0i32;
            let __t30: i32 = 5i32;
            let __t31: u32 = pOm;
            let __t32: u32 = m.r_u32(pMod.wrapping_add(0x90 /* classMODEL::mpMtx */));
            let __t33: u32 = 0x45a300u32.wrapping_add(({ let __a = 0x459e70u32.wrapping_add(({ let __a = pOm.wrapping_add(2 /* classOM::mId */); m.r_u8(__a) } as u32).wrapping_mul(4)); m.r_i32(__a) } as u32).wrapping_mul(0x80)) /* OM80_DATA::v */;
            let __t34: u32 = (0x45a300u32.wrapping_add(
                ({
                    let __a = 0x459e70u32.wrapping_add(
                        ({
                            let __a = pOm.wrapping_add(2 /* classOM::mId */);
                            m.r_u8(__a)
                        } as u32)
                            .wrapping_mul(4),
                    );
                    m.r_i32(__a)
                } as u32)
                    .wrapping_mul(0x80),
            )/* OM80_DATA::v */)
            .wrapping_add(0x10);
            let __t35: Ps2F32 = Ps2F32::from_bits(0x42200000) /* 40.0 */;
            let __t36: Ps2F32 = Ps2F32::from_bits(0x42200000) /* 40.0 */;
            let __t37: i32 = 3i32;
            let __t38: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
            (m.call(
                0x173490,
                &[
                    rt::sx(__t28),
                    __t29 as i64 as u64,
                    __t30 as i64 as u64,
                    rt::sx(__t31),
                    rt::sx(__t32),
                    rt::sx(__t33),
                    rt::sx(__t34),
                    __t37 as i64 as u64,
                ],
                &[__t35, __t36, __t38],
            )
            .0 as u32)
        };
        {
            let __a = ({
                let __t39: u32 = pOm.wrapping_add(0x430 /* classOM::mHit */);
                let __t40: i32 = 0i32;
                (m.call(0x173230, &[rt::sx(__t39), __t40 as i64 as u64], &[])
                    .0 as u32)
            })
            .wrapping_add(0x70 /* HIT_WORK_T::mAttr */);
            let __v = 0xa20000000000000u64;
            m.w_u64(__a, __v);
        }
        let _ = {
            let __t41: u32 = pOm.wrapping_add(0x43c /* classOM::mLockon */);
            let __t42: u32 = pOm;
            let __t43: i32 = 1i32;
            (m.call(
                0x173760,
                &[rt::sx(__t41), rt::sx(__t42), __t43 as i64 as u64],
                &[],
            )
            .0 as u32)
        };
        {
            let __t44: u32 = pos;
            let __t45: u32 = 0x45a300u32.wrapping_add(({ let __a = 0x459e70u32.wrapping_add(({ let __a = pOm.wrapping_add(2 /* classOM::mId */); m.r_u8(__a) } as u32).wrapping_mul(4)); m.r_i32(__a) } as u32).wrapping_mul(0x80)) /* OM80_DATA::v */;
            let __t46: u32 = (0x45a300u32.wrapping_add(
                ({
                    let __a = 0x459e70u32.wrapping_add(
                        ({
                            let __a = pOm.wrapping_add(2 /* classOM::mId */);
                            m.r_u8(__a)
                        } as u32)
                            .wrapping_mul(4),
                    );
                    m.r_i32(__a)
                } as u32)
                    .wrapping_mul(0x80),
            )/* OM80_DATA::v */)
            .wrapping_add(0x10);
            om80_init_normal_29aba0__vu0addvector(m, __t44, __t45, __t46)
        };
        {
            let __t47: u32 = pos;
            let __t48: u32 = pos;
            let __t49: Ps2F32 = Ps2F32::from_bits(0x3f000000) /* 0.5 */;
            {
                let _ = m.call(0x103268, &[rt::sx(__t47), rt::sx(__t48)], &[__t49]);
            }
        };
        let _ = {
            let __t50: u32 = pOm.wrapping_add(0x43c /* classOM::mLockon */);
            let __t51: i32 = 0i32;
            let __t52: u8 = 1u8;
            let __t53: u8 = 0u8;
            let __t54: u32 = m.r_u32(pMod.wrapping_add(0x90 /* classMODEL::mpMtx */));
            let __t55: u32 = pos;
            let __t56: Ps2F32 = Ps2F32::from_bits(0x437a0000) /* 250.0 */;
            (m.call(
                0x1736f0,
                &[
                    rt::sx(__t50),
                    __t51 as i64 as u64,
                    __t52 as u64,
                    __t53 as u64,
                    rt::sx(__t54),
                    rt::sx(__t55),
                ],
                &[__t56],
            )
            .0 as u32)
        };
    }
    {
        let __a = pOm.wrapping_add(4 /* classOM::m4 */);
        let __v = 0u8;
        m.w_u8(__a, __v);
    }
    {
        let __t57: u32 = pMod;
        let __t58: u32 = pOm;
        {
            let _ = m.call(0x14df40, &[rt::sx(__t57), rt::sx(__t58)], &[]);
        }
    };
    {
        let __t59: u32 = pMod;
        let __t60: i32 = 0i32;
        let __t61: i32 = 21i32;
        {
            let _ = m.call(
                0x14def0,
                &[rt::sx(__t59), __t60 as i64 as u64, __t61 as i64 as u64],
                &[],
            );
        }
    };
    let _ = {
        let __t62: u32 = pOm.wrapping_add(0x280 /* classOM::mAdj_obj */);
        let __t63: u32 = pOm;
        let __t64: i32 = 1i32;
        let __t65: u32 = 0x3062u32;
        (m.call(
            0x1720d0,
            &[
                rt::sx(__t62),
                rt::sx(__t63),
                __t64 as i64 as u64,
                rt::sx(__t65),
            ],
            &[],
        )
        .0 as u32)
    };
    let _ = {
        let __t66: u32 = pOm.wrapping_add(0x280 /* classOM::mAdj_obj */);
        let __t67: u32 = (0x45a300u32.wrapping_add(
            ({
                let __a = 0x459e70u32.wrapping_add(
                    ({
                        let __a = pOm.wrapping_add(2 /* classOM::mId */);
                        m.r_u8(__a)
                    } as u32)
                        .wrapping_mul(4),
                );
                m.r_i32(__a)
            } as u32)
                .wrapping_mul(0x80),
        )/* OM80_DATA::v */)
        .wrapping_add(0x20);
        let __t68: u32 = 0x0u32;
        let __t69: u32 = (0x45a300u32.wrapping_add(
            ({
                let __a = 0x459e70u32.wrapping_add(
                    ({
                        let __a = pOm.wrapping_add(2 /* classOM::mId */);
                        m.r_u8(__a)
                    } as u32)
                        .wrapping_mul(4),
                );
                m.r_i32(__a)
            } as u32)
                .wrapping_mul(0x80),
        )/* OM80_DATA::v */)
        .wrapping_add(0x30);
        (m.call(
            0x171ef0,
            &[rt::sx(__t66), rt::sx(__t67), rt::sx(__t68), rt::sx(__t69)],
            &[],
        )
        .0 as u32)
    };
    {
        let __t70 = pOm.wrapping_add(0x28c /* classOM::mAdj_flag */);
        {
            let __a = __t70;
            let __v = (m.r_u32(__t70) | 1u32);
            m.w_u32(__a, __v);
        }
    }
    if !((m.r_u32(pOf.wrapping_add(0x14 /* OM80_FREE::mFlag */)) & 32u32) != 0) {
        {
            let __a = pOf.wrapping_add(4 /* OM80_FREE::mpAtr */);
            let __v = {
                let __t71: u32 = 0x4e8080u32;
                let __t72: u8 = 8u8;
                let __t73: u8 = {
                    let __a = pOm.wrapping_add(0x18 /* classOM::mType */);
                    m.r_u8(__a)
                };
                let __t74: u32 = pOm;
                let __t75: u32 = (0x45a300u32.wrapping_add(
                    ({
                        let __a = 0x459e70u32.wrapping_add(
                            ({
                                let __a = pOm.wrapping_add(2 /* classOM::mId */);
                                m.r_u8(__a)
                            } as u32)
                                .wrapping_mul(4),
                        );
                        m.r_i32(__a)
                    } as u32)
                        .wrapping_mul(0x80),
                )/* OM80_DATA::v */)
                .wrapping_add(0x40);
                let __t76: u32 = (0x45a300u32.wrapping_add(
                    ({
                        let __a = 0x459e70u32.wrapping_add(
                            ({
                                let __a = pOm.wrapping_add(2 /* classOM::mId */);
                                m.r_u8(__a)
                            } as u32)
                                .wrapping_mul(4),
                        );
                        m.r_i32(__a)
                    } as u32)
                        .wrapping_mul(0x80),
                )/* OM80_DATA::v */)
                .wrapping_add(0x50);
                let __t77: i16 = 0i16;
                let __t78: i16 = 0i16;
                let __t79: i16 = 0x400i16;
                let __t80: u16 = 17u16;
                (m.call(
                    0x1d7e40,
                    &[
                        rt::sx(__t71),
                        __t72 as u64,
                        __t73 as u64,
                        rt::sx(__t74),
                        rt::sx(__t75),
                        rt::sx(__t76),
                        __t77 as i64 as u64,
                        __t78 as i64 as u64,
                        __t79 as i64 as u64,
                        __t80 as u64,
                    ],
                    &[],
                )
                .0 as u32)
            };
            m.w_u32(__a, __v);
        }
        if ((m.r_u32(pOf.wrapping_add(4 /* OM80_FREE::mpAtr */)) as u32) == 0u32) {
            {
                let __t81: u32 = 0x4a04d0u32;
                {
                    let _ = m.call(0x126f60, &[rt::sx(__t81)], &[]);
                }
            };
        }
    }
    if ((m.r_u32(pOf.wrapping_add(0x14 /* OM80_FREE::mFlag */)) & 4u32) != 0) {
        if ((m.r_u32(pOf.wrapping_add(0x14 /* OM80_FREE::mFlag */)) & 16u32) != 0) {
            rot = 0x800u16;
        } else {
            rot = 0x400u16;
        }
        if ((m.r_u32(pOf.wrapping_add(0x14 /* OM80_FREE::mFlag */)) & 0x200u32) != 0) {
            {
                let __t82 = pMod.wrapping_add(0x62 /* classMODEL::mDir_y */);
                {
                    let __a = __t82;
                    let __v = ((m.r_i16(__t82) as i32).wrapping_sub(((rot as i16) as i32)) as i16);
                    m.w_i16(__a, __v);
                }
            }
        } else {
            {
                let __t83 = pMod.wrapping_add(0x62 /* classMODEL::mDir_y */);
                {
                    let __a = __t83;
                    let __v = ((m.r_i16(__t83) as i32).wrapping_add(((rot as i16) as i32)) as i16);
                    m.w_i16(__a, __v);
                }
            }
        }
        {
            p = {
                let __a = pOm.wrapping_add(0x76c /* classOM::mpPos */);
                m.r_u32(__a)
            };
            tail = pOm.wrapping_add(off!(classOM, mOm_free));
            arg = p.wrapping_add(0x10 /* OM80_POS::handle */);
            if (((m.r_u8(tail.wrapping_add(0x1a /* OM80_FREE::mAdd_flag */)) as i32) != 0i32)
                && ((p as u32) != 0u32))
            {
                {
                    let __t84: u32 = 0x4c8a60u32;
                    let __t85: u32 = arg;
                    {
                        let _ = m.call(0x144c20, &[rt::sx(__t84), rt::sx(__t85)], &[]);
                    }
                };
                {
                    let __t86: u32 = 0x4c8ad0u32;
                    let __t87: u32 = arg.wrapping_add(0xc);
                    {
                        let _ = m.call(0x144c20, &[rt::sx(__t86), rt::sx(__t87)], &[]);
                    }
                };
                m.w_u8(tail.wrapping_add(0x1a /* OM80_FREE::mAdd_flag */), 0u8);
            }
        }
        {
            let __t88 = pOf.wrapping_add(0x14 /* OM80_FREE::mFlag */);
            {
                let __a = __t88;
                let __v = (m.r_u32(__t88) | 4u32);
                m.w_u32(__a, __v);
            }
        }
    }
    if ((m.r_u32(pOf.wrapping_add(0x14 /* OM80_FREE::mFlag */)) & 0x400u32) != 0) {
        {
            let __t89: u32 = pOm;
            {
                let _ = m.call(0x2992a0, &[rt::sx(__t89)], &[]);
            }
        };
    }
}

fn om80_init_normal_29aba0__om80_adj_add(m: &mut Mem<'_>, mut pOm: u32, mut pos: u32) {
    let mut pOf: u32 = 0u32;
    let mut h: u32 = 0u32;
    pOf = pOm.wrapping_add(off!(classOM, mOm_free));
    h = pos.wrapping_add(0x10 /* OM80_POS::handle */);
    if ((m.r_u8(pOf.wrapping_add(0x1a /* OM80_FREE::mAdd_flag */)) as i32) == 0i32) {
        let _ = {
            let __t1: u32 = 0x4c8a60u32;
            let __t2: u32 = pOm;
            let __t3: u32 = h;
            let __t4: u32 = pOm.wrapping_add(0x90);
            let __t5: i32 = ({
                let __a = pOm.wrapping_add(0xb2);
                m.r_i16(__a)
            } as i32);
            let __t6: u32 = (0x45a300u32.wrapping_add(
                ({
                    let __a = 0x459e70u32.wrapping_add(
                        ({
                            let __a = pOm.wrapping_add(2 /* classOM::mId */);
                            m.r_u8(__a)
                        } as u32)
                            .wrapping_mul(4),
                    );
                    m.r_i32(__a)
                } as u32)
                    .wrapping_mul(0x80),
            )/* OM80_DATA::v */)
            .wrapping_add(0x60);
            let __t7: u32 = (0x45a300u32.wrapping_add(
                ({
                    let __a = 0x459e70u32.wrapping_add(
                        ({
                            let __a = pOm.wrapping_add(2 /* classOM::mId */);
                            m.r_u8(__a)
                        } as u32)
                            .wrapping_mul(4),
                    );
                    m.r_i32(__a)
                } as u32)
                    .wrapping_mul(0x80),
            )/* OM80_DATA::v */)
            .wrapping_add(0x70);
            let __t8: i32 = 128i32;
            let __t9: i32 = 10i32;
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
            let __t10: u32 = 0x4c8ad0u32;
            let __t11: u32 = pOm;
            let __t12: u32 = h.wrapping_add(0xc);
            let __t13: u32 = pOm.wrapping_add(0x90);
            let __t14: i32 = ({
                let __a = pOm.wrapping_add(0xb2);
                m.r_i16(__a)
            } as i32);
            let __t15: u32 = (0x45a300u32.wrapping_add(
                ({
                    let __a = 0x459e70u32.wrapping_add(
                        ({
                            let __a = pOm.wrapping_add(2 /* classOM::mId */);
                            m.r_u8(__a)
                        } as u32)
                            .wrapping_mul(4),
                    );
                    m.r_i32(__a)
                } as u32)
                    .wrapping_mul(0x80),
            )/* OM80_DATA::v */)
            .wrapping_add(0x60);
            let __t16: u32 = (0x45a300u32.wrapping_add(
                ({
                    let __a = 0x459e70u32.wrapping_add(
                        ({
                            let __a = pOm.wrapping_add(2 /* classOM::mId */);
                            m.r_u8(__a)
                        } as u32)
                            .wrapping_mul(4),
                    );
                    m.r_i32(__a)
                } as u32)
                    .wrapping_mul(0x80),
            )/* OM80_DATA::v */)
            .wrapping_add(0x70);
            let __t17: i32 = 16i32;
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
        m.w_u8(pOf.wrapping_add(0x1a /* OM80_FREE::mAdd_flag */), 1u8);
    }
}

fn om80_init_normal_29aba0__flag_ck(m: &mut Mem<'_>, mut tbl: u32, mut no: u32) -> u32 {
    let mut p: u32 = 0u32;
    p = tbl.wrapping_add((no.wrapping_shr(5u32)).wrapping_mul(4));
    return (m.r_u32(p) & (1i32.wrapping_shl((no & 31u32)) as u32));
}

/// `vu0AddVector(v0, v1, v2)`: `v0 = v1 + v2`, lane by lane (`vadd.xyzw`).
fn om80_init_normal_29aba0__vu0addvector(m: &mut Mem<'_>, v0: u32, v1: u32, v2: u32) {
    super::vl_d::add_vector(m, v0, v1, v2);
}

pub(super) fn run_29aba0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        om80_init_normal_29aba0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classOM, mOm_free) == 0x780);
};

/// `om80_init` at `0x29b180` (244 bytes), from `om80/29b180_om80_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn om80_init_29b180(g: &mut dyn Guest, pOm: u32) {
    let mut m = Mem::new(g);
    om80_init_29b180_body(&mut m, pOm)
}

fn om80_init_29b180_body(m: &mut Mem<'_>, mut pOm: u32) {
    let mut pOf: u32 = 0u32;
    let mut pMod: u32 = 0u32;
    pOf = pOm.wrapping_add(off!(classOM, mOm_free));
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
        let __a = pOm.wrapping_add(0x304 /* classOM::mWeight */);
        let __v = 10i16;
        m.w_i16(__a, __v);
    }
    {
        let __a = pOm.wrapping_add(0x380 /* classOM::mLife_max */);
        let __v = {
            {
                let __a = pOm.wrapping_add(0x382 /* classOM::mLife */);
                let __v = ({
                    let __a = (0x45a140u32.wrapping_add(
                        ((({
                            let __a = pOm.wrapping_add(0x1a /* classOM::mType */);
                            m.r_u8(__a)
                        } as i32)
                            & 127i32) as u32)
                            .wrapping_mul(0x10),
                    ))
                    .wrapping_add(0xc /* OM80_TBL::mLife */);
                    m.r_i32(__a)
                } as i16);
                m.w_i16(__a, __v);
            }
            let __t1: i16 = {
                let __a = pOm.wrapping_add(0x382 /* classOM::mLife */);
                m.r_i16(__a)
            };
            __t1
        };
        m.w_i16(__a, __v);
    }
    if (!((m.r_u32(0x4e483cu32) & 128u32) != 0) || ((m.r_u32(0x4e483cu32) & 0x400u32) != 0)) {
        {
            let __t2 = pMod /* classMODEL::mAttribute */;
            {
                let __a = __t2;
                let __v = (m.r_u32(__t2) | 4u32);
                m.w_u32(__a, __v);
            }
        }
    }
    if (({
        let __a = pOm.wrapping_add(5 /* classOM::m5 */);
        m.r_u8(__a)
    } as i32)
        >= 128i32)
    {
        {
            let __a = pOm.wrapping_add(0x1a /* classOM::mType */);
            let __v = (((({
                let __a = pOm.wrapping_add(0x1a /* classOM::mType */);
                m.r_u8(__a)
            } as i32)
                & 128i32)
                | 11i32) as u8);
            m.w_u8(__a, __v);
        }
    }
    {
        let __a = pOf.wrapping_add(0x14 /* OM80_FREE::mAttr */);
        let __v = {
            let __a = 0x45a140u32.wrapping_add(((({ let __a = pOm.wrapping_add(0x1a /* classOM::mType */); m.r_u8(__a) } as i32) & 127i32) as u32).wrapping_mul(0x10)) /* OM80_TBL::mAttr */;
            m.r_u32(__a)
        };
        m.w_u32(__a, __v);
    }
    if ((m.r_u32(pOf.wrapping_add(0x14 /* OM80_FREE::mAttr */)) & 0x800u32) != 0) {
        {
            let __t3: u32 = pOm;
            {
                let _ = m.call(0x29aa00, &[rt::sx(__t3)], &[]);
            }
        };
    } else {
        {
            let __t4: u32 = pOm;
            {
                let _ = m.call(0x29aba0, &[rt::sx(__t4)], &[]);
            }
        };
    }
}

pub(super) fn run_29b180(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        om80_init_29b180_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classOM, mOm_free) == 0x780);
};
