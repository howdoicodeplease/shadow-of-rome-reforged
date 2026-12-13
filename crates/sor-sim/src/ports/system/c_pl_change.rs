//! Draft translations of `c_pl_change` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classPL_CHANGE::exit` at `0x30ff40` (268 bytes), from `c_pl_change/30ff40_exit.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn exit_30ff40(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    exit_30ff40_body(&mut m, this)
}

fn exit_30ff40_body(m: &mut Mem<'_>, this: u32) {
    let mut pEfc: u32 = 0u32;
    pEfc = {
        let __t1: u32 = 0x547280u32;
        let __t2: i32 = 20i32;
        let __t3: u32 = 0x0u32;
        (m.call(
            0x2e6320,
            &[rt::sx(__t1), __t2 as i64 as u64, rt::sx(__t3)],
            &[],
        )
        .0 as u32)
    };
    if !(pEfc != 0) {
        pEfc = {
            let __t4: u32 = 0x547280u32;
            let __t5: i32 = 20i32;
            let __t6: bool = true;
            (m.call(
                0x2e6170,
                &[rt::sx(__t4), __t5 as i64 as u64, __t6 as u64],
                &[],
            )
            .0 as u32)
        };
    }
    if (pEfc != 0) {
        m.w_i32(
            pEfc.wrapping_add(0x10 /* SCREFC_CROSS_FADE::mTime */),
            30i32,
        );
        m.w_i32(pEfc.wrapping_add(0x1c /* SCREFC_CROSS_FADE::mMode */), 1i32);
    }
    if ((exit_30ff40__pl_item_lv(m) as i32) == 0i32) {
        if ((m.r_u16(0x4be338u32) as i32) == 6i32) {
            m.w_u8(0x5528c1u32, 1u8);
        } else {
            m.w_u8(0x5528c1u32, 0u8);
        }
    }
    m.w_u8(0x4ea14bu32, 0u8);
    {
        let __a = 0x4ea16cu32;
        let __v = (m.r_u32(0x4ea16cu32) & 0xfffffeffu32);
        m.w_u32(__a, __v);
    }
    {
        let __a = 0x552240u32;
        let __v = (m.r_u32(0x552240u32) | 0x40000000u32);
        m.w_u32(__a, __v);
    }
}

fn exit_30ff40__pl_item_lv(m: &mut Mem<'_>) -> u8 {
    return ((if exit_30ff40__pl_kind_is_main(m) {
        0i32
    } else {
        (if (((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32) == 1i32) {
            1i32
        } else {
            2i32
        })
    }) as u8);
}

fn exit_30ff40__pl_kind_is_main(m: &mut Mem<'_>) -> bool {
    return ((((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32) == 0i32)
        || (((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32) == 3i32));
}

pub(super) fn run_30ff40(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        exit_30ff40_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classPL_CHANGE::main` at `0x310050` (996 bytes), from `c_pl_change/310050_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn main_310050(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    main_310050_body(&mut m, this)
}

fn main_310050_body(m: &mut Mem<'_>, this: u32) -> i32 {
    let mut d0: i32 = 0i32;
    let mut pPl: u32 = 0u32;
    let mut pTex_handle: u32 = 0u32;
    let mut pInfo: u32 = 0u32;
    let mut wksize: u32 = 0u32;
    let mut x: Ps2F32 = Ps2F32::ZERO;
    let mut y: Ps2F32 = Ps2F32::ZERO;
    let mut z: Ps2F32 = Ps2F32::ZERO;
    let mut dir: u16 = 0u16;
    pPl = m.r_u32(0x4e6e60u32);
    if ((m.r_i8(0x4e6e70u32) as i32) != 1i32) {
        return (-1i32);
    }
    if ((m.r_u8(pPl.wrapping_add(2 /* classPLAYER::m2 */)) as i32) == m.r_i32(0x4be30cu32)) {
        return (-1i32);
    }
    's0: {
        let __entry: usize = match (m.r_u8(this /* classPL_CHANGE::mMode */) as i32) {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            _ => 3,
        };
        if __entry <= 0 {
            {
                let __t1 = this /* classPL_CHANGE::mMode */;
                {
                    let __a = __t1;
                    let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            {
                let __t2: u32 = 0x4bc400u32;
                let __t3: i32 = (m.r_u8(pPl.wrapping_add(0x6c2 /* classPLAYER::m6c2 */)) as i32);
                {
                    let _ = m.call(0x12d0d0, &[rt::sx(__t2), __t3 as i64 as u64], &[]);
                }
            };
            let _ = {
                let __t4: u32 = 0x4f0830u32;
                let __t5: i16 = (-1i16);
                let __t6: u8 = 255u8;
                (m.call(
                    0x2185b0,
                    &[rt::sx(__t4), __t5 as i64 as u64, __t6 as u64],
                    &[],
                )
                .0 as i32)
            };
            {
                let __a = 0x4ea16cu32;
                let __v = (m.r_u32(0x4ea16cu32) | 0x4000u32);
                m.w_u32(__a, __v);
            }
            {
                let __a = this.wrapping_add(4 /* classPL_CHANGE::m4 */);
                let __v = m.r_u8(pPl.wrapping_add(2 /* classPLAYER::m2 */));
                m.w_u8(__a, __v);
            }
            {
                let __a = this.wrapping_add(5 /* classPL_CHANGE::m5 */);
                let __v = m.r_u8(pPl.wrapping_add(4 /* classPLAYER::m4 */));
                m.w_u8(__a, __v);
            }
            let _ = {
                let __t7: u32 = 0x4b1bf8u32;
                let __t8: u8 = m.r_u8(pPl.wrapping_add(1 /* classPLAYER::m1 */));
                let __t9: u8 = m.r_u8(pPl.wrapping_add(2 /* classPLAYER::m2 */));
                let __t10: u8 = m.r_u8(pPl.wrapping_add(3 /* classPLAYER::m3 */));
                (m.call(
                    0x1585b0,
                    &[rt::sx(__t7), __t8 as u64, __t9 as u64, __t10 as u64],
                    &[],
                )
                .0 as i32)
            };
            break 's0;
        }
        if __entry <= 1 {
            {
                let __t11 = this /* classPL_CHANGE::mMode */;
                {
                    let __a = __t11;
                    let __v = ((m.r_u8(__t11) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            x = m.r_f32(pPl.wrapping_add(0x90 /* classPLAYER::mPos */));
            dir = m.r_u16(pPl.wrapping_add(0xb2 /* classPLAYER::mDir_y */));
            y = m.r_f32((pPl.wrapping_add(0x90 /* classPLAYER::mPos */)).wrapping_add(4));
            z = m.r_f32((pPl.wrapping_add(0x90 /* classPLAYER::mPos */)).wrapping_add(8));
            d0 = 0i32;
            'l1: loop {
                m.step();
                if !(d0 < 13i32) {
                    break;
                }
                if (m.r_u32(
                    (pPl.wrapping_add(0x51c /* classPLAYER::pWep */))
                        .wrapping_add((d0 as u32).wrapping_mul(4)),
                ) != 0)
                {
                    {
                        let __t12: u32 = m.r_u32(
                            (pPl.wrapping_add(0x51c /* classPLAYER::pWep */))
                                .wrapping_add((d0 as u32).wrapping_mul(4)),
                        );
                        {
                            let _ = m.call(0x1a5ef0, &[rt::sx(__t12)], &[]);
                        }
                    };
                }
                d0 = d0.wrapping_add(1i32);
            }
            if (m.r_u32(pPl.wrapping_add(0x22c /* classPLAYER::pChain */)) != 0) {
                {
                    let __t13: u32 = 0x4bd6c0u32;
                    let __t14: u32 = m.r_u32(pPl.wrapping_add(0x22c /* classPLAYER::pChain */));
                    {
                        let _ = m.call(0x12c5c0, &[rt::sx(__t13), rt::sx(__t14)], &[]);
                    }
                };
                m.w_u32(pPl.wrapping_add(0x22c /* classPLAYER::pChain */), 0x0u32);
            }
            if (m.r_u32(pPl.wrapping_add(0x7c0 /* classPLAYER::pWork_model */)) != 0) {
                {
                    let __t15: u32 = 0x4bd6c0u32;
                    let __t16: u32 =
                        m.r_u32(pPl.wrapping_add(0x7c0 /* classPLAYER::pWork_model */));
                    {
                        let _ = m.call(0x12c5c0, &[rt::sx(__t15), rt::sx(__t16)], &[]);
                    }
                };
            }
            if (m.r_u32(pPl.wrapping_add(0x7c4 /* classPLAYER::m7c4 */)) != 0) {
                {
                    let __t17: u32 = 0x4bd6c0u32;
                    let __t18: u32 = m.r_u32(pPl.wrapping_add(0x7c4 /* classPLAYER::m7c4 */));
                    {
                        let _ = m.call(0x12c5c0, &[rt::sx(__t17), rt::sx(__t18)], &[]);
                    }
                };
            }
            {
                let __t19: u32 = pPl.wrapping_add(0x280 /* classPLAYER::adj_obj */);
                {
                    let _ = m.call(0x171c90, &[rt::sx(__t19)], &[]);
                }
            };
            {
                let __t20: u32 = pPl.wrapping_add(0x3b0 /* classPLAYER::adj_scr */);
                {
                    let _ = m.call(0x1584d0, &[rt::sx(__t20)], &[]);
                }
            };
            {
                let __t21: u32 = pPl.wrapping_add(0x430 /* classPLAYER::hit */);
                {
                    let _ = m.call(0x173280, &[rt::sx(__t21)], &[]);
                }
            };
            let _ = {
                let __t22: u32 = 0x4e7080u32;
                let __t23: u32 = pPl.wrapping_add(0x43c /* classPLAYER::lockon */);
                (m.call(0x176770, &[rt::sx(__t22), rt::sx(__t23)], &[]).0 as i32)
            };
            {
                let __t24: u32 = pPl.wrapping_add(0x43c /* classPLAYER::lockon */);
                {
                    let _ = m.call(0x1736b0, &[rt::sx(__t24)], &[]);
                }
            };
            let _ = {
                let __t25: u32 = 0x4bf9c0u32;
                (m.call(0x13bd30, &[rt::sx(__t25)], &[]).0 as i32)
            };
            {
                let __a = 0x4be338u32;
                let __v = (m.r_i32(0x4be30cu32) as u16);
                m.w_u16(__a, __v);
            }
            {
                let __a = 0x4be33au32;
                let __v = (m.r_i32(0x4be310u32) as u16);
                m.w_u16(__a, __v);
            }
            {
                let __t26: u32 = 0x4bf9c0u32;
                let __t27: u8 = (m.r_u16(0x4be338u32) as u8);
                let __t28: u8 = 0u8;
                {
                    let _ = m.call(0x13bdc0, &[rt::sx(__t26), __t27 as u64, __t28 as u64], &[]);
                }
            };
            {
                let __a = pPl.wrapping_add(2 /* classPLAYER::m2 */);
                let __v = (m.r_u16(0x4be338u32) as u8);
                m.w_u8(__a, __v);
            }
            {
                let __a = pPl.wrapping_add(4 /* classPLAYER::m4 */);
                let __v = (m.r_u16(0x4be33au32) as u8);
                m.w_u8(__a, __v);
            }
            pInfo = {
                let __t29: u32 = 0x4b1bf8u32;
                let __t30: u32 = pPl;
                (m.call(0x158890, &[rt::sx(__t29), rt::sx(__t30)], &[]).0 as u32)
            };
            if ((pInfo as u32) == 0u32) {
                {
                    let __t31: u32 = 0x4a1040u32;
                    {
                        let _ = m.call(0x126f60, &[rt::sx(__t31)], &[]);
                    }
                };
                'l1: while true {
                    m.step();
                }
            }
            pTex_handle = {
                let __t32: u32 = 0x4ecd50u32;
                let __t33: u8 = 2u8;
                let __t34: u32 = (((m.r_u8(pPl.wrapping_add(3 /* classPLAYER::m3 */)) as i32)
                    .wrapping_shl(16u32))
                .wrapping_add(
                    (m.r_u8(pPl.wrapping_add(2 /* classPLAYER::m2 */)) as i32).wrapping_shl(8u32),
                ) as u32);
                (m.call(0x12f0a0, &[rt::sx(__t32), __t33 as u64, rt::sx(__t34)], &[])
                    .0 as u32)
            };
            wksize = {
                let __t35: u32 = m.r_u32(pPl.wrapping_add(0x40 /* classPLAYER::pMod_head */));
                let __t36: u32 = 0u32;
                (m.call(0x14e340, &[rt::sx(__t35), rt::sx(__t36)], &[]).0 as u32)
            };
            {
                let __a = pPl.wrapping_add(0x7c0 /* classPLAYER::pWork_model */);
                let __v = {
                    let __t37: u32 = 0x4bd6c0u32;
                    let __t38: u32 = wksize;
                    let __t39: i32 = 16i32;
                    (m.call(
                        0x12c6c0,
                        &[rt::sx(__t37), rt::sx(__t38), __t39 as i64 as u64],
                        &[],
                    )
                    .0 as u32)
                };
                m.w_u32(__a, __v);
            }
            if ((m.r_u32(pPl.wrapping_add(0x7c0 /* classPLAYER::pWork_model */)) as u32) == 0u32) {
                {
                    let __t40: u32 = 0x4e69e0u32;
                    let __t41: u32 = pPl;
                    {
                        let _ = m.call(0x16f030, &[rt::sx(__t40), rt::sx(__t41)], &[]);
                    }
                };
                return (-1i32);
            }
            {
                let __t42: u32 = pPl.wrapping_add(0x50 /* classPLAYER::model */);
                let __t43: u32 = m.r_u32(pPl.wrapping_add(0x40 /* classPLAYER::pMod_head */));
                let __t44: u32 = pTex_handle;
                let __t45: u32 = m.r_u32(pPl.wrapping_add(0x7c0 /* classPLAYER::pWork_model */));
                let __t46: u32 = 0x4000u32;
                {
                    let _ = m.call(
                        0x152730,
                        &[
                            rt::sx(__t42),
                            rt::sx(__t43),
                            rt::sx(__t44),
                            rt::sx(__t45),
                            rt::sx(__t46),
                        ],
                        &[],
                    );
                }
            };
            m.w_u32(
                pPl.wrapping_add(0x174 /* classPLAYER::m174 */),
                pPl.wrapping_add(0x260 /* classPLAYER::m260 */),
            );
            {
                let __t47: u32 = pPl.wrapping_add(0x50 /* classPLAYER::model */);
                let __t48: u8 = m.r_u8(pPl.wrapping_add(1 /* classPLAYER::m1 */));
                let __t49: u8 = m.r_u8(pPl.wrapping_add(2 /* classPLAYER::m2 */));
                let __t50: u8 = m.r_u8(pPl.wrapping_add(4 /* classPLAYER::m4 */));
                {
                    let _ = m.call(
                        0x14e1d0,
                        &[rt::sx(__t47), __t48 as u64, __t49 as u64, __t50 as u64],
                        &[],
                    );
                }
            };
            pInfo = {
                let __t51: u32 = 0x4b1bf8u32;
                let __t52: u8 = m.r_u8(pPl.wrapping_add(1 /* classPLAYER::m1 */));
                let __t53: u8 = m.r_u8(pPl.wrapping_add(2 /* classPLAYER::m2 */));
                let __t54: i16 = (m.r_u8(pPl.wrapping_add(3 /* classPLAYER::m3 */)) as i16);
                (m.call(
                    0x158660,
                    &[
                        rt::sx(__t51),
                        __t52 as u64,
                        __t53 as u64,
                        __t54 as i64 as u64,
                    ],
                    &[],
                )
                .0 as u32)
            };
            if ((pInfo != 0)
                && (m.r_u32(pInfo.wrapping_add(0xc /* MDR_MAN_INFO::pChain_head */)) != 0))
            {
                {
                    let __a = pPl.wrapping_add(0x22c /* classPLAYER::pChain */);
                    let __v = {
                        let __t55: u32 = 0x4bd6c0u32;
                        let __t57: u32 = {
                            let __t56: u32 =
                                m.r_u32(pInfo.wrapping_add(0xc /* MDR_MAN_INFO::pChain_head */));
                            (m.call(0x328020, &[rt::sx(__t56)], &[]).0 as u32)
                        };
                        let __t58: i32 = 16i32;
                        (m.call(
                            0x12c6c0,
                            &[rt::sx(__t55), rt::sx(__t57), __t58 as i64 as u64],
                            &[],
                        )
                        .0 as u32)
                    };
                    m.w_u32(__a, __v);
                }
                if (m.r_u32(pPl.wrapping_add(0x22c /* classPLAYER::pChain */)) != 0) {
                    {
                        let __t59: u32 = m.r_u32(pPl.wrapping_add(0x22c /* classPLAYER::pChain */));
                        let __t60: u32 =
                            m.r_u32(pInfo.wrapping_add(0xc /* MDR_MAN_INFO::pChain_head */));
                        {
                            let _ = m.call(0x3280f0, &[rt::sx(__t59), rt::sx(__t60)], &[]);
                        }
                    };
                }
            }
            m.w_f32(pPl.wrapping_add(0x90 /* classPLAYER::mPos */), x);
            m.w_f32(
                (pPl.wrapping_add(0x90 /* classPLAYER::mPos */)).wrapping_add(4),
                y,
            );
            m.w_f32(
                (pPl.wrapping_add(0x90 /* classPLAYER::mPos */)).wrapping_add(8),
                z,
            );
            m.w_u16(pPl.wrapping_add(0xb2 /* classPLAYER::mDir_y */), dir);
            m.w_u8(pPl.wrapping_add(0x14 /* classPLAYER::m14 */), 0u8);
            m.w_u8(pPl.wrapping_add(0x15 /* classPLAYER::m15 */), 0u8);
            m.w_u8(pPl.wrapping_add(0x16 /* classPLAYER::m16 */), 0u8);
            m.w_u8(pPl.wrapping_add(0x17 /* classPLAYER::m17 */), 0u8);
        }
        if __entry <= 2 {
            {
                let __a = 0x4ea16cu32;
                let __v = (m.r_u32(0x4ea16cu32) & 0xffffbfffu32);
                m.w_u32(__a, __v);
            }
            {
                let __t61: u32 = this;
                let __t62: u32 = pPl;
                {
                    let _ = m.call(0x30fe20, &[rt::sx(__t61), rt::sx(__t62)], &[]);
                }
            };
            return (-1i32);
        }
    }
    return 0i32;
}

pub(super) fn run_310050(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(main_310050_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32) as u32),
        Ps2F32::ZERO,
    )
}
