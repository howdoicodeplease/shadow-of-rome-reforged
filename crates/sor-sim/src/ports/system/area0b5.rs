//! Draft translations of `area0b5` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `area0b5_main` at `0x392110` (1716 bytes), from `area0b5/392110_area0b5_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area0b5_main_392110(g: &mut dyn Guest, pArea: u32, rno: i32) {
    let mut m = Mem::new(g);
    area0b5_main_392110_body(&mut m, pArea, rno)
}

fn area0b5_main_392110_body(m: &mut Mem<'_>, mut pArea: u32, mut rno: i32) {
    let mut pAa: u32 = 0u32;
    's0: {
        match (m.r_i16(0x4be2e0u32) as i32) {
            0i32 => {
                if (({
                    let __t1: u32 = 0x4e8080u32;
                    let __t2: u8 = 0u8;
                    let __t3: u8 = 5u8;
                    let __t4: u8 = 6u8;
                    let __t5: u8 = 255u8;
                    (m.call(
                        0x1d7d60,
                        &[
                            rt::sx(__t1),
                            __t2 as u64,
                            __t3 as u64,
                            __t4 as u64,
                            __t5 as u64,
                        ],
                        &[],
                    )
                    .0 as u32)
                } as u32)
                    != 0u32)
                {
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __t6: i32 = rno;
                    {
                        let _ = m.call(0x391ef0, &[__t6 as i64 as u64], &[]);
                    }
                };
            }
            2i32 => {
                if ((m.r_u32((0x552230u32/* SCENARIO_WORK::mFlag */).wrapping_add(8)) & 1u32) != 0)
                {
                    if (({
                        pAa = {
                            let __t7: u32 = 0x4e8080u32;
                            let __t8: u8 = 5u8;
                            let __t9: u8 = 0u8;
                            let __t10: u8 = 255u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t7), __t8 as u64, __t9 as u64, __t10 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t11: u32 = pAa;
                        __t11
                    } as u32)
                        != 0u32)
                    {
                        {
                            let __t12 = pAa.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t12;
                                let __v = (((m.r_u16(__t12) as i32) | 2i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    if (({
                        pAa = {
                            let __t13: u32 = 0x4e8080u32;
                            let __t14: u8 = 5u8;
                            let __t15: u8 = 5u8;
                            let __t16: u8 = 255u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t13), __t14 as u64, __t15 as u64, __t16 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t17: u32 = pAa;
                        __t17
                    } as u32)
                        != 0u32)
                    {
                        {
                            let __t18 = pAa.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t18;
                                let __v = (((m.r_u16(__t18) as i32) & (-3i32)) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                } else {
                    if (({
                        pAa = {
                            let __t19: u32 = 0x4e8080u32;
                            let __t20: u8 = 5u8;
                            let __t21: u8 = 0u8;
                            let __t22: u8 = 255u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t19), __t20 as u64, __t21 as u64, __t22 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t23: u32 = pAa;
                        __t23
                    } as u32)
                        != 0u32)
                    {
                        {
                            let __t24 = pAa.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t24;
                                let __v = (((m.r_u16(__t24) as i32) & (-3i32)) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    if (({
                        pAa = {
                            let __t25: u32 = 0x4e8080u32;
                            let __t26: u8 = 5u8;
                            let __t27: u8 = 5u8;
                            let __t28: u8 = 255u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t25), __t26 as u64, __t27 as u64, __t28 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t29: u32 = pAa;
                        __t29
                    } as u32)
                        != 0u32)
                    {
                        {
                            let __t30 = pAa.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t30;
                                let __v = (((m.r_u16(__t30) as i32) | 2i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                }
                if (({
                    let __t31: u32 = 0x4e8080u32;
                    let __t32: u8 = 1u8;
                    let __t33: u8 = 5u8;
                    let __t34: u8 = 5u8;
                    let __t35: u8 = 255u8;
                    (m.call(
                        0x1d7d60,
                        &[
                            rt::sx(__t31),
                            __t32 as u64,
                            __t33 as u64,
                            __t34 as u64,
                            __t35 as u64,
                        ],
                        &[],
                    )
                    .0 as u32)
                } as u32)
                    != 0u32)
                {
                    let _ = {
                        let __t36: u32 = 0x4f0830u32;
                        let __t37: i16 = 0x2dai16;
                        let __t38: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                            3i32
                        } else {
                            0i32
                        }) as u8);
                        let __t39: u32 = 0u32;
                        (m.call(
                            0x218a80,
                            &[
                                rt::sx(__t36),
                                __t37 as i64 as u64,
                                __t38 as u64,
                                rt::sx(__t39),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                }
                if (({
                    let __t40: u32 = 0x4e8080u32;
                    let __t41: u8 = 1u8;
                    let __t42: u8 = 5u8;
                    let __t43: u8 = 0u8;
                    let __t44: u8 = 255u8;
                    (m.call(
                        0x1d7d60,
                        &[
                            rt::sx(__t40),
                            __t41 as u64,
                            __t42 as u64,
                            __t43 as u64,
                            __t44 as u64,
                        ],
                        &[],
                    )
                    .0 as u32)
                } as u32)
                    != 0u32)
                {
                    if (({
                        pAa = {
                            let __t45: u32 = 0x4e8080u32;
                            let __t46: u8 = 5u8;
                            let __t47: u8 = 0u8;
                            let __t48: u8 = 255u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t45), __t46 as u64, __t47 as u64, __t48 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t49: u32 = pAa;
                        __t49
                    } as u32)
                        != 0u32)
                    {
                        {
                            let __t50 = pAa.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t50;
                                let __v = (((m.r_u16(__t50) as i32) | 2i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    if (({
                        pAa = {
                            let __t51: u32 = 0x4e8080u32;
                            let __t52: u8 = 5u8;
                            let __t53: u8 = 1u8;
                            let __t54: u8 = 255u8;
                            (m.call(
                                0x1d7b90,
                                &[rt::sx(__t51), __t52 as u64, __t53 as u64, __t54 as u64],
                                &[],
                            )
                            .0 as u32)
                        };
                        let __t55: u32 = pAa;
                        __t55
                    } as u32)
                        != 0u32)
                    {
                        {
                            let __t56 = pAa.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                            {
                                let __a = __t56;
                                let __v = (((m.r_u16(__t56) as i32) & (-3i32)) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __t57: i32 = rno;
                    {
                        let _ = m.call(0x391ef0, &[__t57 as i64 as u64], &[]);
                    }
                };
            }
            4i32 => {
                if !({
                    let __t58: u32 = pArea;
                    area0b5_main_392110__escape_wait(m, __t58)
                } != 0)
                {
                    if (({
                        let __t59: u32 = 0x4e8080u32;
                        let __t60: u8 = 0u8;
                        let __t61: u8 = 5u8;
                        let __t62: u8 = 2u8;
                        let __t63: u8 = 255u8;
                        (m.call(
                            0x1d7d60,
                            &[
                                rt::sx(__t59),
                                __t60 as u64,
                                __t61 as u64,
                                __t62 as u64,
                                __t63 as u64,
                            ],
                            &[],
                        )
                        .0 as u32)
                    } as u32)
                        != 0u32)
                    {
                        if (({
                            pAa = {
                                let __t64: u32 = 0x4e8080u32;
                                let __t65: u8 = 5u8;
                                let __t66: u8 = 2u8;
                                let __t67: u8 = 255u8;
                                (m.call(
                                    0x1d7b90,
                                    &[rt::sx(__t64), __t65 as u64, __t66 as u64, __t67 as u64],
                                    &[],
                                )
                                .0 as u32)
                            };
                            let __t68: u32 = pAa;
                            __t68
                        } as u32)
                            != 0u32)
                        {
                            {
                                let __t69 = pAa.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                                {
                                    let __a = __t69;
                                    let __v = (((m.r_u16(__t69) as i32) | 2i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                            m.w_u32(__a, __v);
                        }
                    }
                }
                if (m.r_u8(pArea /* classAREA::mRno */) != 0) {
                    {
                        let __t70 = pArea /* classAREA::mRno */;
                        {
                            let __a = __t70;
                            let __v = ((m.r_u8(__t70) as i32).wrapping_sub(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    if ((m.r_u8(pArea /* classAREA::mRno */) as i32) == 0i32) {
                        let _ = {
                            let __t71: u32 = 0x4f0830u32;
                            let __t72: i16 = 10i16;
                            let __t73: u8 = 255u8;
                            let __t74: u32 = 0u32;
                            (m.call(
                                0x218760,
                                &[
                                    rt::sx(__t71),
                                    __t72 as i64 as u64,
                                    __t73 as u64,
                                    rt::sx(__t74),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                }
                {
                    let __t75: i32 = rno;
                    {
                        let _ = m.call(0x391ef0, &[__t75 as i64 as u64], &[]);
                    }
                };
            }
            6i32 => {
                if !({
                    let __t76: u32 = pArea;
                    area0b5_main_392110__escape_wait(m, __t76)
                } != 0)
                {
                    if (({
                        let __t77: u32 = 0x4e8080u32;
                        let __t78: u8 = 0u8;
                        let __t79: u8 = 5u8;
                        let __t80: u8 = 3u8;
                        let __t81: u8 = 255u8;
                        (m.call(
                            0x1d7d60,
                            &[
                                rt::sx(__t77),
                                __t78 as u64,
                                __t79 as u64,
                                __t80 as u64,
                                __t81 as u64,
                            ],
                            &[],
                        )
                        .0 as u32)
                    } as u32)
                        != 0u32)
                    {
                        if (({
                            pAa = {
                                let __t82: u32 = 0x4e8080u32;
                                let __t83: u8 = 5u8;
                                let __t84: u8 = 3u8;
                                let __t85: u8 = 255u8;
                                (m.call(
                                    0x1d7b90,
                                    &[rt::sx(__t82), __t83 as u64, __t84 as u64, __t85 as u64],
                                    &[],
                                )
                                .0 as u32)
                            };
                            let __t86: u32 = pAa;
                            __t86
                        } as u32)
                            != 0u32)
                        {
                            {
                                let __t87 = pAa.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                                {
                                    let __a = __t87;
                                    let __v = (((m.r_u16(__t87) as i32) | 2i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __t88: u8 = 5u8;
                            {
                                let _ = m.call(0x229d50, &[__t88 as u64], &[]);
                            }
                        };
                    }
                }
                {
                    let __t89: i32 = rno;
                    {
                        let _ = m.call(0x391ef0, &[__t89 as i64 as u64], &[]);
                    }
                };
            }
            8i32 => {
                if !({
                    let __t90: u32 = pArea;
                    area0b5_main_392110__escape_wait(m, __t90)
                } != 0)
                {
                    if (({
                        let __t91: u32 = 0x4e8080u32;
                        let __t92: u8 = 0u8;
                        let __t93: u8 = 5u8;
                        let __t94: u8 = 4u8;
                        let __t95: u8 = 255u8;
                        (m.call(
                            0x1d7d60,
                            &[
                                rt::sx(__t91),
                                __t92 as u64,
                                __t93 as u64,
                                __t94 as u64,
                                __t95 as u64,
                            ],
                            &[],
                        )
                        .0 as u32)
                    } as u32)
                        != 0u32)
                    {
                        if (({
                            pAa = {
                                let __t96: u32 = 0x4e8080u32;
                                let __t97: u8 = 5u8;
                                let __t98: u8 = 4u8;
                                let __t99: u8 = 255u8;
                                (m.call(
                                    0x1d7b90,
                                    &[rt::sx(__t96), __t97 as u64, __t98 as u64, __t99 as u64],
                                    &[],
                                )
                                .0 as u32)
                            };
                            let __t100: u32 = pAa;
                            __t100
                        } as u32)
                            != 0u32)
                        {
                            {
                                let __t101 = pAa.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                                {
                                    let __a = __t101;
                                    let __v = (((m.r_u16(__t101) as i32) | 2i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __t102: u8 = 5u8;
                            {
                                let _ = m.call(0x229d50, &[__t102 as u64], &[]);
                            }
                        };
                    }
                }
                {
                    let __t103: i32 = rno;
                    {
                        let _ = m.call(0x391ef0, &[__t103 as i64 as u64], &[]);
                    }
                };
            }
            10i32 => {
                if !({
                    let __t104: u32 = pArea;
                    area0b5_main_392110__escape_wait(m, __t104)
                } != 0)
                {
                    if (({
                        let __t105: u32 = 0x4e8080u32;
                        let __t106: u8 = 0u8;
                        let __t107: u8 = 5u8;
                        let __t108: u8 = 1u8;
                        let __t109: u8 = 255u8;
                        (m.call(
                            0x1d7d60,
                            &[
                                rt::sx(__t105),
                                __t106 as u64,
                                __t107 as u64,
                                __t108 as u64,
                                __t109 as u64,
                            ],
                            &[],
                        )
                        .0 as u32)
                    } as u32)
                        != 0u32)
                    {
                        if (({
                            pAa = {
                                let __t110: u32 = 0x4e8080u32;
                                let __t111: u8 = 5u8;
                                let __t112: u8 = 1u8;
                                let __t113: u8 = 255u8;
                                (m.call(
                                    0x1d7b90,
                                    &[rt::sx(__t110), __t111 as u64, __t112 as u64, __t113 as u64],
                                    &[],
                                )
                                .0 as u32)
                            };
                            let __t114: u32 = pAa;
                            __t114
                        } as u32)
                            != 0u32)
                        {
                            {
                                let __t115 = pAa.wrapping_add(4 /* ACT_ATR_PARAM::mFlag */);
                                {
                                    let __a = __t115;
                                    let __v = (((m.r_u16(__t115) as i32) | 2i32) as u16);
                                    m.w_u16(__a, __v);
                                }
                            }
                        }
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                            m.w_u32(__a, __v);
                        }
                    }
                }
                {
                    let __t116: i32 = rno;
                    {
                        let _ = m.call(0x391ef0, &[__t116 as i64 as u64], &[]);
                    }
                };
            }
            5i32 | 13i32 => {
                {
                    let __t117: i32 = rno;
                    {
                        let _ = m.call(0x391ef0, &[__t117 as i64 as u64], &[]);
                    }
                };
            }
            1i32 | 3i32 | 7i32 | 9i32 | 11i32 | 12i32 => {}
            _ => {}
        }
    }
}

fn area0b5_main_392110__escape_wait(m: &mut Mem<'_>, mut pArea: u32) -> i32 {
    let mut ret: i32 = 0i32;
    ret = 0i32;
    's0: {
        match (m.r_u8(pArea.wrapping_add(1 /* classAREA::mRno1 */)) as i32) {
            0i32 => {
                {
                    let __t1 = pArea.wrapping_add(1 /* classAREA::mRno1 */);
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
            1i32 => {
                if (m.r_u8(0x552230u32.wrapping_add(0x2f6 /* SCENARIO_WORK::m2f6 */)) != 0) {
                    {
                        let __t2 = pArea.wrapping_add(1 /* classAREA::mRno1 */);
                        {
                            let __a = __t2;
                            let __v = ((m.r_u8(__t2) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    m.w_u8(0x4be2f8u32, 2u8);
                    m.w_u8(0x4be2f9u32, 3u8);
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) | 0x800u32);
                        m.w_u32(__a, __v);
                    }
                    ret = (-1i32);
                }
            }
            2i32 => {}
            _ => {}
        }
    }
    return ret;
}

pub(super) fn run_392110(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area0b5_main_392110_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}
