//! Draft translations of `c_area` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classAREA::area_init` at `0x1e7250` (1908 bytes), from `c_area/1e7250_area_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
///
/// Translator notes:
/// - calls through a pointer: argument registers the declared type does not use are passed through from this function's own arguments, as the original leaves them
pub fn area_init_1e7250(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    area_init_1e7250_body(&mut m, this)
}

fn area_init_1e7250_body(m: &mut Mem<'_>, this: u32) {
    let fp = m.enter(0x20);
    let mut tbl: u32 = 0u32;
    let mut pPl: u32 = 0u32;
    let mut cnt: i32 = 0i32;
    let mut pTbl: u32 = 0u32;
    let mut scenario: i32 = 0i32;
    let mut pTbl_2: u32 = 0u32;
    m.w_u8(this.wrapping_add(0x34 /* classAREA::m34 */), 1u8);
    m.w_u8(this.wrapping_add(0x37 /* classAREA::m37 */), 0u8);
    m.w_u8(this.wrapping_add(0x36 /* classAREA::m36 */), 0u8);
    m.w_u8(this.wrapping_add(0x35 /* classAREA::m35 */), 0u8);
    m.w_u8((this/* classAREA::mRno */).wrapping_add(3), 0u8);
    m.w_u8((this/* classAREA::mRno */).wrapping_add(2), 0u8);
    m.w_u8((this/* classAREA::mRno */).wrapping_add(1), 0u8);
    m.w_u8(this /* classAREA::mRno */, 0u8);
    m.w_u8(this.wrapping_add(0x65 /* classAREA::m65 */), 0u8);
    m.w_i32(this.wrapping_add(0x5c /* classAREA::m5c */), 0i32);
    {
        let __a = this.wrapping_add(off!(classAREA, mArea_no));
        let __v = m.r_u16(0x4be2e8u32);
        m.w_u16(__a, __v);
    }
    m.w_i16(this.wrapping_add(0xe /* classAREA::m0e */), 0i16);
    m.w_i16(this.wrapping_add(0xc /* classAREA::m0c */), 0i16);
    m.w_i16(this.wrapping_add(0xa /* classAREA::m0a */), 0i16);
    m.w_i16(this.wrapping_add(8 /* classAREA::m08 */), 0i16);
    let _ = {
        let __t1: u32 = this.wrapping_add(0x10 /* classAREA::m10 */);
        let __t2: i32 = 0i32;
        let __t3: u32 = 32u32;
        (m.call(
            0x125d58,
            &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
            &[],
        )
        .0 as u32)
    };
    m.w_i32(this.wrapping_add(0x60 /* classAREA::m60 */), 0i32);
    m.w_u8(this.wrapping_add(0x3b /* classAREA::m3b */), 0u8);
    m.w_u8(this.wrapping_add(5 /* classAREA::m05 */), 0u8);
    m.w_u8(this.wrapping_add(0x64 /* classAREA::m64 */), 0u8);
    {
        let __t4: u32 = 0x5231e0u32;
        {
            let _ = m.call(0x245430, &[rt::sx(__t4)], &[]);
        }
    };
    {
        let __t5: u32 = 0x4e7490u32;
        let __t6: u32 = 1u32;
        let __t7: u8 = 0u8;
        {
            let _ = m.call(0x1ebe10, &[rt::sx(__t5), rt::sx(__t6), __t7 as u64], &[]);
        }
    };
    {
        let __t8 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(0x10);
        {
            let __a = __t8;
            let __v = (m.r_u32(__t8) & 0xffffff7fu32);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t9 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(0x10);
        {
            let __a = __t9;
            let __v = (m.r_u32(__t9) & 0xfffffeffu32);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t10 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(0x10);
        {
            let __a = __t10;
            let __v = (m.r_u32(__t10) & 0xfffffdffu32);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t11 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(0x10);
        {
            let __a = __t11;
            let __v = (m.r_u32(__t11) & 0xfffffbffu32);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t12 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(0x10);
        {
            let __a = __t12;
            let __v = (m.r_u32(__t12) & 0xfffff7ffu32);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t13 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(0x10);
        {
            let __a = __t13;
            let __v = (m.r_u32(__t13) & 0xffffefffu32);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t14 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(0x10);
        {
            let __a = __t14;
            let __v = (m.r_u32(__t14) & 0xffffdfffu32);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t15 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(0x10);
        {
            let __a = __t15;
            let __v = (m.r_u32(__t15) & 0xffffbfffu32);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t16 = (0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(0x10);
        {
            let __a = __t16;
            let __v = (m.r_u32(__t16) & 0xbfffffffu32);
            m.w_u32(__a, __v);
        }
    }
    let _ = {
        let __t17: u32 = this;
        let __t18: u32 = (fp + 0);
        let __t19: u8 = m.r_u8(0x4be2f4u32);
        (m.call(0x1e6b30, &[rt::sx(__t17), rt::sx(__t18), __t19 as u64], &[])
            .0 as u32)
    };
    {
        let __a = (fp + 0x10);
        let __v = m.r_u32((fp + 0) /* PL_START_POS::mPos */);
        m.w_u32(__a, __v);
    }
    {
        let __a = (fp + 0x10).wrapping_add(4);
        let __v = m.r_u32(((fp + 0)/* PL_START_POS::mPos */).wrapping_add(4));
        m.w_u32(__a, __v);
    }
    {
        let __a = (fp + 0x10).wrapping_add(8);
        let __v = m.r_u32(((fp + 0)/* PL_START_POS::mPos */).wrapping_add(8));
        m.w_u32(__a, __v);
    }
    m.w_i32((fp + 0x10).wrapping_add(0xc), 0x3f800000i32);
    {
        let __t20: u32 = this.wrapping_add(0x40 /* classAREA::mPos */);
        let __t21: u32 = (fp + 0x10);
        area_init_1e7250__scevu0copyvector(m, __t20, __t21)
    };
    {
        let __t22: u32 = this;
        let __t23: i16 = (m.r_u16((fp + 0).wrapping_add(0xe /* PL_START_POS::mRot2 */)) as i16);
        area_init_1e7250__area_set_dir(m, __t22, __t23)
    };
    cnt = 0i32;
    'l0: loop {
        m.step();
        if !(cnt < (m.r_i8(0x4e6e70u32) as i32)) {
            break;
        }
        pPl = {
            let __t24: u32 = 0x4e69e0u32;
            let __t25: u32 = 0u32;
            let __t26: u32 = (m.r_u16(
                0x4be338u32.wrapping_add((cnt as u32).wrapping_mul(0x88)), /* PL_ENTRY::mId */
            ) as u32);
            let __t27: u32 = 0u32;
            let __t28: u32 = (m.r_u16(
                (0x4be338u32.wrapping_add((cnt as u32).wrapping_mul(0x88)))
                    .wrapping_add(2 /* PL_ENTRY::mKind */),
            ) as u32);
            (m.call(
                0x16f040,
                &[
                    rt::sx(__t24),
                    rt::sx(__t25),
                    rt::sx(__t26),
                    rt::sx(__t27),
                    rt::sx(__t28),
                ],
                &[],
            )
            .0 as u32)
        };
        if ((pPl as u32) != 0u32) {
            {
                let __t29: u32 = pPl;
                let __t30: i32 = (m.r_u16(
                    0x4be338u32.wrapping_add((cnt as u32).wrapping_mul(0x88)), /* PL_ENTRY::mId */
                ) as i32);
                let __t31: i32 = (m.r_u16(
                    (0x4be338u32.wrapping_add((cnt as u32).wrapping_mul(0x88)))
                        .wrapping_add(4 /* PL_ENTRY::mType */),
                ) as i32);
                let __t32: i32 = (m.r_u16(
                    (0x4be338u32.wrapping_add((cnt as u32).wrapping_mul(0x88)))
                        .wrapping_add(2 /* PL_ENTRY::mKind */),
                ) as i32);
                let __t33: u32 = (fp + 0);
                {
                    let _ = m.call(
                        0x14d2a0,
                        &[
                            rt::sx(__t29),
                            __t30 as i64 as u64,
                            __t31 as i64 as u64,
                            __t32 as i64 as u64,
                            rt::sx(__t33),
                        ],
                        &[],
                    );
                }
            };
        }
        cnt = cnt.wrapping_add(1i32);
    }
    if (((m.r_u16(this.wrapping_add(off!(classAREA, mArea_no))) as i32) == 10i32)
        || ((m.r_u16(this.wrapping_add(off!(classAREA, mArea_no))) as i32) == 48i32))
    {
        {
            let __a = this.wrapping_add(0x32 /* classAREA::m32 */);
            let __v = ((Ps2F32::from_bits(0x43600000) /* 224.0 */ / {
            let __t34: Ps2F32 = Ps2F32::from_bits(0x3f11361e) /* 0.567232 */;
            m.call(0x11f798, &[], &[__t34]).1
        })
            .to_i32() as u16);
            m.w_u16(__a, __v);
        }
    } else {
        {
            let __a = this.wrapping_add(0x32 /* classAREA::m32 */);
            let __v = ((Ps2F32::from_bits(0x43600000) /* 224.0 */ / {
            let __t35: Ps2F32 = Ps2F32::from_bits(0x3ed1ff7f) /* 0.4101524 */;
            m.call(0x11f798, &[], &[__t35]).1
        })
            .to_i32() as u16);
            m.w_u16(__a, __v);
        }
    }
    {
        pTbl = 0x4648b0u32;
        'l0: loop {
            m.step();
            if !(m.r_i32(pTbl /* AREA_SET_TBL::mArea_no */) >= 0i32) {
                break;
            }
            if (m.r_i32(pTbl /* AREA_SET_TBL::mArea_no */) == (m.r_u16(0x4be2e8u32) as i32)) {
                scenario = (m.r_u16(0x552b30u32) as i32);
                if ((m.r_i32(pTbl.wrapping_add(4 /* AREA_SET_TBL::mScenario_no */)) == scenario)
                    || (m.r_i32(pTbl.wrapping_add(4 /* AREA_SET_TBL::mScenario_no */)) < 0i32))
                {
                    if (((((m.r_i32(pTbl.wrapping_add(8 /* AREA_SET_TBL::mScene_no */))
                        == (m.r_i16(0x4be2e0u32) as i32))
                        || (m.r_i32(pTbl.wrapping_add(8 /* AREA_SET_TBL::mScene_no */)) < 0i32))
                        || (m.r_i32(
                            (pTbl.wrapping_add(0x10))
                                .wrapping_add(8 /* AREA_SET_TBL::mScene_no */),
                        ) > (m.r_i16(0x4be2e0u32) as i32)))
                        || ({
                            {
                                let __t36 = pTbl /* AREA_SET_TBL::mArea_no */;
                                {
                                    let __a = __t36;
                                    let __v = (m.r_i32(__t36)
                                        | m.r_i32(
                                            pTbl.wrapping_add(0x10), /* AREA_SET_TBL::mArea_no */
                                        ));
                                    m.w_i32(__a, __v);
                                }
                            }
                            let __t37: i32 = m.r_i32(pTbl /* AREA_SET_TBL::mArea_no */);
                            __t37
                        } != 0))
                        || ({
                            {
                                let __t38 =
                                    pTbl.wrapping_add(4 /* AREA_SET_TBL::mScenario_no */);
                                {
                                    let __a = __t38;
                                    let __v = (m.r_i32(__t38)
                                        | m.r_i32((pTbl.wrapping_add(0x10)).wrapping_add(
                                            4, /* AREA_SET_TBL::mScenario_no */
                                        )));
                                    m.w_i32(__a, __v);
                                }
                            }
                            let __t39: i32 =
                                m.r_i32(pTbl.wrapping_add(4 /* AREA_SET_TBL::mScenario_no */));
                            __t39
                        } != 0))
                    {
                        break 'l0;
                    }
                }
            }
            pTbl = pTbl.wrapping_add(0x10);
        }
        if (((m.r_i32(pTbl /* AREA_SET_TBL::mArea_no */) >= 0i32)
            && (m.r_i32(pTbl.wrapping_add(0xc /* AREA_SET_TBL::mTbl */)) >= 0i32))
            && (m.r_i32(pTbl.wrapping_add(0xc /* AREA_SET_TBL::mTbl */)) != 0i32))
        {
            let _ = {
                let __t40: u32 = 0x4e69e0u32;
                let __t41: u32 = (m.r_i32(pTbl.wrapping_add(0xc /* AREA_SET_TBL::mTbl */)) as u32);
                (m.call(0x16ea90, &[rt::sx(__t40), rt::sx(__t41)], &[]).0 as i32)
            };
        }
    }
    if ((m.r_i16(0x4be2e0u32) as i32) >= 0i32) {
        tbl = {
            let __t42: i16 = m.r_i16(0x4be2e8u32);
            let __t43: i16 = (m.r_u16(0x552b30u32) as i16);
            let __t44: i16 = m.r_i16(0x4be2e0u32);
            (m.call(
                0x1e6430,
                &[
                    __t42 as i64 as u64,
                    __t43 as i64 as u64,
                    __t44 as i64 as u64,
                ],
                &[],
            )
            .0 as u32)
        };
        if ((tbl as u32) != 0u32) {
            if (((m.r_i8(tbl.wrapping_add(7 /* SCENE_INFO_TBL::mWep_file */)) as i32) >= 0i32)
                && !((m.r_u32(0x4ea16cu32) & 0x40000000u32) != 0))
            {
                let _ = {
                    let __t45: u32 = 0x5558d0u32;
                    let __t46: i32 =
                        (m.r_i8(tbl.wrapping_add(7 /* SCENE_INFO_TBL::mWep_file */)) as i32);
                    (m.call(0x3086c0, &[rt::sx(__t45), __t46 as i64 as u64], &[])
                        .0 as i32)
                };
            }
            if ((m.r_i8(tbl.wrapping_add(8 /* SCENE_INFO_TBL::mOm_file */)) as i32) >= 0i32) {
                let _ = {
                    let __t47: u32 = 0x4e7ce0u32;
                    let __t48: i32 =
                        (m.r_i8(tbl.wrapping_add(8 /* SCENE_INFO_TBL::mOm_file */)) as i32);
                    (m.call(0x1d5da0, &[rt::sx(__t47), __t48 as i64 as u64], &[])
                        .0 as i32)
                };
            }
        }
    }
    if ((m.r_i16(0x4be2e0u32) as i32) >= 0i32) {
        tbl = {
            let __t49: i16 = m.r_i16(0x4be2e8u32);
            let __t50: i16 = (m.r_u16(0x552b30u32) as i16);
            let __t51: i16 = m.r_i16(0x4be2e0u32);
            (m.call(
                0x1e6430,
                &[
                    __t49 as i64 as u64,
                    __t50 as i64 as u64,
                    __t51 as i64 as u64,
                ],
                &[],
            )
            .0 as u32)
        };
        if ((tbl as u32) != 0u32) {
            if ((m.r_i8(tbl.wrapping_add(9 /* SCENE_INFO_TBL::mEm_file */)) as i32) != (-1i32)) {
                if (((m.r_i8(tbl.wrapping_add(9 /* SCENE_INFO_TBL::mEm_file */)) as i32) & 128i32)
                    != 0)
                {
                    let _ = {
                        let __t52: u32 = 0x4e7ce0u32;
                        let __t53: i32 =
                            ((m.r_i8(tbl.wrapping_add(9 /* SCENE_INFO_TBL::mEm_file */)) as i32)
                                & 127i32);
                        let __t54: i32 = (-1i32);
                        let __t55: i32 = 1i32;
                        (m.call(
                            0x1d6470,
                            &[
                                rt::sx(__t52),
                                __t53 as i64 as u64,
                                __t54 as i64 as u64,
                                __t55 as i64 as u64,
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                } else {
                    let _ = {
                        let __t56: u32 = 0x4e7ce0u32;
                        let __t57: i32 =
                            (m.r_i8(tbl.wrapping_add(9 /* SCENE_INFO_TBL::mEm_file */)) as i32);
                        (m.call(0x1d6cc0, &[rt::sx(__t56), __t57 as i64 as u64], &[])
                            .0 as i32)
                    };
                }
            }
            if (m.r_u8(tbl.wrapping_add(0xd /* SCENE_INFO_TBL::m0d */)) != 0) {
                {
                    let __a = (m.r_u32(0x4e6e60u32)).wrapping_add(0x451 /* PL_OPT::m451 */);
                    let __v = m.r_u8(tbl.wrapping_add(0xd /* SCENE_INFO_TBL::m0d */));
                    m.w_u8(__a, __v);
                }
            }
            if (m.r_u8(tbl.wrapping_add(0xe /* SCENE_INFO_TBL::m0e */)) != 0) {
                {
                    let __a = (m.r_u32(0x4e6e60u32)).wrapping_add(0x452 /* PL_OPT::m452 */);
                    let __v = m.r_u8(tbl.wrapping_add(0xe /* SCENE_INFO_TBL::m0e */));
                    m.w_u8(__a, __v);
                }
            }
        }
    }
    if !((m.r_u32(0x4ea16cu32) & 0x40000000u32) != 0) {
        pTbl_2 = {
            let __t58: u16 = m.r_u16(0x4be2e8u32);
            area_init_1e7250__search_area_info_tbl(m, __t58)
        };
        if (((pTbl_2 as u32) != 0u32)
            && ((m.r_u32(pTbl_2.wrapping_add(4 /* AREA_INFO_TBL::mpTbl */)) as u32) != 0u32))
        {
            let _ = {
                let __t59: u32 = 0x4e69e0u32;
                let __t60: u32 = m.r_u32(pTbl_2.wrapping_add(4 /* AREA_INFO_TBL::mpTbl */));
                (m.call(0x16ea90, &[rt::sx(__t59), rt::sx(__t60)], &[]).0 as i32)
            };
        }
        let _ = {
            let __t61: u32 = 0x4e69e0u32;
            let __t62: u32 = 0x43bea0u32;
            (m.call(0x16ea90, &[rt::sx(__t61), rt::sx(__t62)], &[]).0 as i32)
        };
        {
            let __t63: u32 = 0x4e7ce0u32;
            {
                let _ = m.call(0x1d2cb0, &[rt::sx(__t63)], &[]);
            }
        };
        {
            let __t64: u32 = 0x5558d0u32;
            {
                let _ = m.call(0x308260, &[rt::sx(__t64)], &[]);
            }
        };
    }
    if ((m.r_u32(0x4bf9c8u32) as u32) != 0u32) {
        {
            let __t67: u32 = m.r_u32(0x4bf9c8u32);
            let __t65: u32 = this;
            let __t66: i32 = 0i32;
            {
                let _ = m.call_through(__t67, &[rt::sx(__t65), __t66 as i64 as u64], &[]);
            }
        };
    }
    m.w_i8(0x5528b0u32, 0i8);
    m.w_i8(0x5528b0u32.wrapping_add(1), 0i8);
    m.w_i8(0x5528b0u32.wrapping_add(2), 0i8);
    m.w_i8(0x5528b0u32.wrapping_add(3), 0i8);
    cnt = 0i32;
    'l0: loop {
        m.step();
        if !((m.r_i16(
            0x464880u32.wrapping_add((cnt as u32).wrapping_mul(0xc)), /* AREA_COL_TBL::mArea0 */
        ) as i32)
            >= 0i32)
        {
            break;
        }
        if (((m.r_u16(0x4be2e8u32) as i32)
            == (m.r_i16(
                0x464880u32.wrapping_add((cnt as u32).wrapping_mul(0xc)), /* AREA_COL_TBL::mArea0 */
            ) as i32))
            || ((m.r_u16(0x4be2e8u32) as i32)
                == (m.r_i16(
                    (0x464880u32.wrapping_add((cnt as u32).wrapping_mul(0xc)))
                        .wrapping_add(4 /* AREA_COL_TBL::mArea1 */),
                ) as i32)))
        {
            {
                let __t68: i8 = m.r_i8(
                    (0x464880u32.wrapping_add((cnt as u32).wrapping_mul(0xc)))
                        .wrapping_add(8 /* AREA_COL_TBL::mCol */),
                );
                let __t69: i8 = m.r_i8(
                    ((0x464880u32.wrapping_add((cnt as u32).wrapping_mul(0xc)))
                        .wrapping_add(8 /* AREA_COL_TBL::mCol */))
                    .wrapping_add(1),
                );
                let __t70: i8 = m.r_i8(
                    ((0x464880u32.wrapping_add((cnt as u32).wrapping_mul(0xc)))
                        .wrapping_add(8 /* AREA_COL_TBL::mCol */))
                    .wrapping_add(2),
                );
                let __t71: i8 = m.r_i8(
                    ((0x464880u32.wrapping_add((cnt as u32).wrapping_mul(0xc)))
                        .wrapping_add(8 /* AREA_COL_TBL::mCol */))
                    .wrapping_add(3),
                );
                area_init_1e7250__set_area_col(m, __t68, __t69, __t70, __t71)
            };
            break 'l0;
        }
        cnt = cnt.wrapping_add(1i32);
    }
    m.leave(fp);
}

fn area_init_1e7250__area_set_dir(m: &mut Mem<'_>, this: u32, mut dir: i16) {
    m.w_i16(this.wrapping_add(0x30 /* classAREA::m30 */), dir);
}

fn area_init_1e7250__set_area_col(m: &mut Mem<'_>, mut c0: i8, mut c1: i8, mut c2: i8, mut c3: i8) {
    m.w_i8(0x5528b0u32, c0);
    m.w_i8(0x5528b0u32.wrapping_add(1), c1);
    m.w_i8(0x5528b0u32.wrapping_add(2), c2);
    m.w_i8(0x5528b0u32.wrapping_add(3), c3);
}

fn area_init_1e7250__scevu0copyvector(m: &mut Mem<'_>, mut v0: u32, mut v1: u32) {
    let mut t: i128 = 0i128;
    {
        let mut r__t1: u128 = 0u128;
        let mut r__t2: u128 = rt::sx((v0) as u32) as u128;
        let mut r__t3: u128 = rt::sx((v1) as u32) as u128;
        // lq %0,0(%2)
        r__t1 = m.r_u128((r__t3 as u32));
        // sq %0,0(%1)
        m.w_u128((r__t2 as u32), r__t1);
        t = (r__t1 as i128);
    }
}

fn area_init_1e7250__search_area_info_tbl(m: &mut Mem<'_>, mut area_no: u16) -> u32 {
    let mut pTbl: u32 = 0u32;
    pTbl = 0x4648f0u32;
    'l0: loop {
        m.step();
        if !(m.r_i32(pTbl /* AREA_INFO_TBL::id */) >= 0i32) {
            break;
        }
        if ((area_no as i32) == m.r_i32(pTbl /* AREA_INFO_TBL::id */)) {
            return pTbl;
        }
        pTbl = pTbl.wrapping_add(0xc);
    }
    return 0x0u32;
}

pub(super) fn run_1e7250(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area_init_1e7250_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classAREA, mArea_no) == 0x38);
};

/// `area0b7_prog` at `0x351eb0` (52 bytes), from `c_area/area0b7_prog.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area0b7_prog_351eb0(g: &mut dyn Guest, pArea: u32, rno: i32) {
    let mut m = Mem::new(g);
    area0b7_prog_351eb0_body(&mut m, pArea, rno)
}

fn area0b7_prog_351eb0_body(m: &mut Mem<'_>, mut pArea: u32, mut rno: i32) {
    if (rno == 0i32) {
        let _ = {
            let __t1: u32 = pArea;
            (m.call(0x351920, &[rt::sx(__t1), rno as i64 as u64], &[]).0 as i32)
        };
    } else {
        let _ = {
            let __t2: u32 = pArea;
            (m.call(0x351550, &[rt::sx(__t2), rno as i64 as u64], &[]).0 as i32)
        };
    }
}

pub(super) fn run_351eb0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area0b7_prog_351eb0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `area0b5_prog` at `0x392df0` (52 bytes), from `c_area/area0b5_prog.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area0b5_prog_392df0(g: &mut dyn Guest, pArea: u32, rno: i32) {
    let mut m = Mem::new(g);
    area0b5_prog_392df0_body(&mut m, pArea, rno)
}

fn area0b5_prog_392df0_body(m: &mut Mem<'_>, mut pArea: u32, mut rno: i32) {
    if (rno == 0i32) {
        let _ = {
            let __t1: u32 = pArea;
            (m.call(0x3927d0, &[rt::sx(__t1), rno as i64 as u64], &[]).0 as i32)
        };
    } else {
        let _ = {
            let __t2: u32 = pArea;
            (m.call(0x392110, &[rt::sx(__t2), rno as i64 as u64], &[]).0 as i32)
        };
    }
}

pub(super) fn run_392df0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area0b5_prog_392df0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}
