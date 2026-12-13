//! Draft translations of `area0e3` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `area0e3_prog` at `0x362840` (4068 bytes), from `area0e3/362840_area0e3_prog.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area0e3_prog_362840(g: &mut dyn Guest, pArea: u32, rno: i32) {
    let mut m = Mem::new(g);
    area0e3_prog_362840_body(&mut m, pArea, rno)
}

fn area0e3_prog_362840_body(m: &mut Mem<'_>, mut pArea: u32, mut rno: i32) {
    let fp = m.enter(0x10);
    let mut x: i32 = 0i32;
    let mut f: u8 = 0u8;
    if (rno == 0i32) {
        m.w_u8(pArea.wrapping_add(0x3b /* classAREA::m3b */), 1u8);
        's0: {
            let __entry: usize = match ({
                let __t1: u32 = 0x551c00u32;
                let __t2: u16 = m.r_u16(0x4be2e8u32);
                (m.call(0x2f2490, &[rt::sx(__t1), __t2 as u64], &[]).0 as u16)
            } as i32)
            {
                1i32 => 0,
                3i32 => 1,
                5i32 | 7i32 => 2,
                9i32 => 3,
                0i32 => 4,
                10i32 => 5,
                2i32 | 4i32 | 6i32 | 8i32 => 6,
                _ => 7,
            };
            if __entry <= 0 {
                {
                    let __t3: u32 = 0x210c00u32;
                    let __t4: u32 = 0xe30u32;
                    let __t5: u32 = 0x0u32;
                    let __t6: u32 = 0u32;
                    let __t7: i8 = 0i8;
                    let __t8: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x22ba60,
                            &[
                                rt::sx(__t3),
                                rt::sx(__t4),
                                rt::sx(__t5),
                                rt::sx(__t6),
                                __t7 as i64 as u64,
                                __t8 as u64,
                            ],
                            &[],
                        );
                    }
                };
                {
                    let __t9: i32 = rno;
                    {
                        let _ = m.call(0x362620, &[__t9 as i64 as u64], &[]);
                    }
                };
                {
                    let __t10: i32 = rno;
                    {
                        let _ = m.call(0x362400, &[__t10 as i64 as u64], &[]);
                    }
                };
                m.w_u8(0x507ec7u32, 1u8);
                {
                    let __t11: u8 = 5u8;
                    let __t12: u8 = 7u8;
                    area0e3_prog_362840__atr_on(m, __t11, __t12)
                };
                {
                    let __t13: u8 = 5u8;
                    let __t14: u8 = 8u8;
                    area0e3_prog_362840__atr_on(m, __t13, __t14)
                };
                {
                    let __t15: u8 = 3u8;
                    let __t16: u8 = 2u8;
                    area0e3_prog_362840__atr_on(m, __t15, __t16)
                };
                {
                    let __t17: u8 = 5u8;
                    let __t18: u8 = 0u8;
                    area0e3_prog_362840__atr_off(m, __t17, __t18)
                };
                break 's0;
            }
            if __entry <= 1 {
                let _ = {
                    let __t19: u32 = 0x4e7ce0u32;
                    let __t20: i32 = 48i32;
                    let __t21: i32 = (-1i32);
                    let __t22: i32 = 0i32;
                    (m.call(
                        0x1d6470,
                        &[
                            rt::sx(__t19),
                            __t20 as i64 as u64,
                            __t21 as i64 as u64,
                            __t22 as i64 as u64,
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                {
                    let __t23: u8 = 5u8;
                    let __t24: u8 = 7u8;
                    area0e3_prog_362840__atr_on(m, __t23, __t24)
                };
                {
                    let __t25: u8 = 5u8;
                    let __t26: u8 = 8u8;
                    area0e3_prog_362840__atr_on(m, __t25, __t26)
                };
                {
                    let __t27: u8 = 3u8;
                    let __t28: u8 = 2u8;
                    area0e3_prog_362840__atr_on(m, __t27, __t28)
                };
                {
                    let __t29: u8 = 5u8;
                    let __t30: u8 = 0u8;
                    area0e3_prog_362840__atr_off(m, __t29, __t30)
                };
                {
                    let __t31: i32 = rno;
                    {
                        let _ = m.call(0x362620, &[__t31 as i64 as u64], &[]);
                    }
                };
                {
                    let __t32: i32 = rno;
                    {
                        let _ = m.call(0x362400, &[__t32 as i64 as u64], &[]);
                    }
                };
                break 's0;
            }
            if __entry <= 2 {
                {
                    let __t33: i32 = rno;
                    {
                        let _ = m.call(0x362620, &[__t33 as i64 as u64], &[]);
                    }
                };
                {
                    let __t34: i32 = rno;
                    {
                        let _ = m.call(0x362400, &[__t34 as i64 as u64], &[]);
                    }
                };
            }
            if __entry <= 3 {
                let _ = {
                    let __t35: u32 = 0x4e7ce0u32;
                    let __t36: i32 = 49i32;
                    let __t37: i32 = (-1i32);
                    let __t38: i32 = 0i32;
                    (m.call(
                        0x1d6470,
                        &[
                            rt::sx(__t35),
                            __t36 as i64 as u64,
                            __t37 as i64 as u64,
                            __t38 as i64 as u64,
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                m.w_i16(0x4be2e2u32, 10i16);
                {
                    let __t39: u8 = 5u8;
                    let __t40: u8 = 7u8;
                    area0e3_prog_362840__atr_on(m, __t39, __t40)
                };
                {
                    let __t41: u8 = 5u8;
                    let __t42: u8 = 8u8;
                    area0e3_prog_362840__atr_on(m, __t41, __t42)
                };
                {
                    let __t43: u8 = 3u8;
                    let __t44: u8 = 2u8;
                    area0e3_prog_362840__atr_off(m, __t43, __t44)
                };
                {
                    let __t45: u8 = 5u8;
                    let __t46: u8 = 0u8;
                    area0e3_prog_362840__atr_on(m, __t45, __t46)
                };
                break 's0;
            }
            if __entry <= 4 {
                {
                    let __t47: u8 = 5u8;
                    let __t48: u8 = 7u8;
                    area0e3_prog_362840__atr_off(m, __t47, __t48)
                };
                {
                    let __t49: u8 = 5u8;
                    let __t50: u8 = 8u8;
                    area0e3_prog_362840__atr_on(m, __t49, __t50)
                };
                {
                    let __t51: u8 = 3u8;
                    let __t52: u8 = 2u8;
                    area0e3_prog_362840__atr_on(m, __t51, __t52)
                };
                {
                    let __t53: u8 = 5u8;
                    let __t54: u8 = 0u8;
                    area0e3_prog_362840__atr_off(m, __t53, __t54)
                };
                {
                    let __t55: i32 = rno;
                    {
                        let _ = m.call(0x362620, &[__t55 as i64 as u64], &[]);
                    }
                };
                {
                    let __t56: i32 = rno;
                    {
                        let _ = m.call(0x362400, &[__t56 as i64 as u64], &[]);
                    }
                };
                {
                    let __t57: u32 = 0x210c00u32;
                    let __t58: u32 = 0xe30u32;
                    let __t59: u32 = 0x0u32;
                    let __t60: u32 = 0u32;
                    let __t61: i8 = 0i8;
                    let __t62: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x22ba60,
                            &[
                                rt::sx(__t57),
                                rt::sx(__t58),
                                rt::sx(__t59),
                                rt::sx(__t60),
                                __t61 as i64 as u64,
                                __t62 as u64,
                            ],
                            &[],
                        );
                    }
                };
                break 's0;
            }
            if __entry <= 5 {
                {
                    let __t63: u8 = 5u8;
                    let __t64: u8 = 7u8;
                    area0e3_prog_362840__atr_on(m, __t63, __t64)
                };
                {
                    let __t65: u8 = 5u8;
                    let __t66: u8 = 8u8;
                    area0e3_prog_362840__atr_on(m, __t65, __t66)
                };
                {
                    let __t67: u8 = 3u8;
                    let __t68: u8 = 2u8;
                    area0e3_prog_362840__atr_off(m, __t67, __t68)
                };
                {
                    let __t69: u8 = 5u8;
                    let __t70: u8 = 0u8;
                    area0e3_prog_362840__atr_on(m, __t69, __t70)
                };
                if ((m.r_u8(0x507ec7u32) as i32) == 0i32) {
                    {
                        let __t71: u32 = 0x210c00u32;
                        let __t72: u32 = 0xe30u32;
                        let __t73: u32 = 0x0u32;
                        let __t74: u32 = 0u32;
                        let __t75: i8 = 0i8;
                        let __t76: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t71),
                                    rt::sx(__t72),
                                    rt::sx(__t73),
                                    rt::sx(__t74),
                                    __t75 as i64 as u64,
                                    __t76 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                    {
                        let __t77: i32 = rno;
                        {
                            let _ = m.call(0x362620, &[__t77 as i64 as u64], &[]);
                        }
                    };
                    {
                        let __t78: i32 = rno;
                        {
                            let _ = m.call(0x362400, &[__t78 as i64 as u64], &[]);
                        }
                    };
                    m.w_u8(0x507ec7u32, 1u8);
                }
                break 's0;
            }
            if __entry <= 6 {
                m.w_u8(0x552526u32, 0u8);
                if ((m.r_u8(0x507ec7u32) as i32) == 0i32) {
                    {
                        let __t79: u32 = 0x210c00u32;
                        let __t80: u32 = 0xe30u32;
                        let __t81: u32 = 0x0u32;
                        let __t82: u32 = 0u32;
                        let __t83: i8 = 0i8;
                        let __t84: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t79),
                                    rt::sx(__t80),
                                    rt::sx(__t81),
                                    rt::sx(__t82),
                                    __t83 as i64 as u64,
                                    __t84 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                    m.w_u8(0x507ec7u32, 1u8);
                }
                break 's0;
            }
            if __entry <= 7 {
                {
                    let __t85: u8 = 5u8;
                    let __t86: u8 = 7u8;
                    area0e3_prog_362840__atr_on(m, __t85, __t86)
                };
                {
                    let __t87: u8 = 5u8;
                    let __t88: u8 = 8u8;
                    area0e3_prog_362840__atr_on(m, __t87, __t88)
                };
                {
                    let __t89: u8 = 3u8;
                    let __t90: u8 = 2u8;
                    area0e3_prog_362840__atr_on(m, __t89, __t90)
                };
                {
                    let __t91: u8 = 5u8;
                    let __t92: u8 = 0u8;
                    area0e3_prog_362840__atr_off(m, __t91, __t92)
                };
                break 's0;
            }
        }
    } else {
        's0: {
            let __entry: usize = match ({
                let __t93: u32 = 0x551c00u32;
                let __t94: u16 = m.r_u16(0x4be2e8u32);
                (m.call(0x2f2490, &[rt::sx(__t93), __t94 as u64], &[]).0 as u16)
            } as i32)
            {
                0i32 => 0,
                1i32 => 1,
                4i32 | 6i32 | 8i32 => 2,
                2i32 => 3,
                3i32 => 4,
                5i32 | 7i32 | 9i32 => 5,
                10i32 => 6,
                _ => 7,
            };
            if __entry <= 0 {
                {
                    area0e3_prog_362840__exit_check(m);
                    if (!((m.r_u32(0x552234u32) & 2u32) != 0)
                        && ((m.r_i16(0x4be354u32) as i32) == 22i32))
                    {
                        {
                            let __a = 0x552234u32;
                            let __v = (m.r_u32(0x552234u32) | 2u32);
                            m.w_u32(__a, __v);
                        }
                        let _ = {
                            let __t95: u32 = 0x4f0830u32;
                            let __t96: i16 = 0i16;
                            let __t97: u8 = 255u8;
                            let __t98: u32 = 0u32;
                            (m.call(
                                0x218a80,
                                &[
                                    rt::sx(__t95),
                                    __t96 as i64 as u64,
                                    __t97 as u64,
                                    rt::sx(__t98),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    if ((m.r_u32(0x552234u32) & 0x40000000u32) != 0) {
                        {
                            let __t99: u8 = 5u8;
                            let __t100: u8 = 8u8;
                            area0e3_prog_362840__atr_on(m, __t99, __t100)
                        };
                        {
                            let __t101: u8 = 5u8;
                            let __t102: u8 = 7u8;
                            area0e3_prog_362840__atr_off(m, __t101, __t102)
                        };
                    } else {
                        {
                            let __t103: u8 = 5u8;
                            let __t104: u8 = 8u8;
                            area0e3_prog_362840__atr_off(m, __t103, __t104)
                        };
                        {
                            let __t105: u8 = 5u8;
                            let __t106: u8 = 7u8;
                            area0e3_prog_362840__atr_on(m, __t105, __t106)
                        };
                    }
                    if ({
                        let __t107: u32 = 0x4e8080u32;
                        let __t108: u8 = 1u8;
                        let __t109: u8 = 5u8;
                        let __t110: u8 = 7u8;
                        let __t111: u8 = 255u8;
                        (m.call(
                            0x1d7d60,
                            &[
                                rt::sx(__t107),
                                __t108 as u64,
                                __t109 as u64,
                                __t110 as u64,
                                __t111 as u64,
                            ],
                            &[],
                        )
                        .0 as u32)
                    } != 0)
                    {
                        let _ = {
                            let __t112: u32 = 0x4f0830u32;
                            let __t113: i16 = 0x2dai16;
                            let __t114: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                3i32
                            } else {
                                0i32
                            }) as u8);
                            let __t115: u32 = 0u32;
                            (m.call(
                                0x218a80,
                                &[
                                    rt::sx(__t112),
                                    __t113 as i64 as u64,
                                    __t114 as u64,
                                    rt::sx(__t115),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    's1: {
                        match (m.r_u8(0x4ea0d0u32 /* classAREA::m0 */) as i32) {
                            0i32 => {
                                if ((m.r_u32(0x552244u32) & 0x400u32) != 0) {
                                    m.w_u8(0x4ea0d0u32 /* classAREA::m0 */, 4u8);
                                } else {
                                    m.w_u8(0x4ea0d0u32 /* classAREA::m0 */, 1u8);
                                }
                            }
                            1i32 => {
                                x = ((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32);
                                f = 1u8;
                                if ((x != 0i32) && (x != 3i32)) {
                                    f = 0u8;
                                }
                                if ({
                                    let __t116: u32 = 0x551c00u32;
                                    let __t117: i32 = (if (f != 0) {
                                        0i32
                                    } else {
                                        (if (x == 1i32) { 1i32 } else { 2i32 })
                                    });
                                    let __t118: u32 = 133u32;
                                    (m.call(
                                        0x219f30,
                                        &[rt::sx(__t116), __t117 as i64 as u64, rt::sx(__t118)],
                                        &[],
                                    )
                                    .0 as u8)
                                } != 0)
                                {
                                    m.w_u8(0x4ea0d0u32 /* classAREA::m0 */, 2u8);
                                }
                                if ({
                                    let __t119: u32 = 0x4e8080u32;
                                    let __t120: u8 = 1u8;
                                    let __t121: u8 = 5u8;
                                    let __t122: u8 = 8u8;
                                    let __t123: u8 = 255u8;
                                    (m.call(
                                        0x1d7d60,
                                        &[
                                            rt::sx(__t119),
                                            __t120 as u64,
                                            __t121 as u64,
                                            __t122 as u64,
                                            __t123 as u64,
                                        ],
                                        &[],
                                    )
                                    .0 as u32)
                                } != 0)
                                {
                                    {
                                        let __t124: u32 = 0x4f0830u32;
                                        let __t125: i16 = (-1i16);
                                        let __t126: u8 = 255u8;
                                        {
                                            let _ = m.call(
                                                0x2185b0,
                                                &[
                                                    rt::sx(__t124),
                                                    __t125 as i64 as u64,
                                                    __t126 as u64,
                                                ],
                                                &[],
                                            );
                                        }
                                    };
                                    let _ = {
                                        let __t127: u8 = 133u8;
                                        let __t128: i32 = 1i32;
                                        let __t129: u32 = 3u32;
                                        (m.call(
                                            0x212ee0,
                                            &[__t127 as u64, __t128 as i64 as u64, rt::sx(__t129)],
                                            &[],
                                        )
                                        .0 as i32)
                                    };
                                }
                            }
                            2i32 => {
                                if ({
                                    let __t130: u32 = 0x4e8080u32;
                                    let __t131: u8 = 1u8;
                                    let __t132: u8 = 5u8;
                                    let __t133: u8 = 8u8;
                                    let __t134: u8 = 255u8;
                                    (m.call(
                                        0x1d7d60,
                                        &[
                                            rt::sx(__t130),
                                            __t131 as u64,
                                            __t132 as u64,
                                            __t133 as u64,
                                            __t134 as u64,
                                        ],
                                        &[],
                                    )
                                    .0 as u32)
                                } != 0)
                                {
                                    {
                                        let __a = 0x552244u32;
                                        let __v = (m.r_u32(0x552244u32) | 0x400u32);
                                        m.w_u32(__a, __v);
                                    }
                                    {
                                        let __t135: u32 = 0x4f0830u32;
                                        let __t136: i16 = (-1i16);
                                        let __t137: u8 = 255u8;
                                        {
                                            let _ = m.call(
                                                0x2185b0,
                                                &[
                                                    rt::sx(__t135),
                                                    __t136 as i64 as u64,
                                                    __t137 as u64,
                                                ],
                                                &[],
                                            );
                                        }
                                    };
                                    let _ = {
                                        let __t138: u8 = 133u8;
                                        let __t139: i32 = 1i32;
                                        let __t140: u32 = 1u32;
                                        (m.call(
                                            0x212ee0,
                                            &[__t138 as u64, __t139 as i64 as u64, rt::sx(__t140)],
                                            &[],
                                        )
                                        .0 as i32)
                                    };
                                    {
                                        let _ = m.call(0x229ce0, &[], &[]);
                                    };
                                    m.w_u8(0x4ea0d0u32 /* classAREA::m0 */, 3u8);
                                }
                            }
                            3i32 => {
                                if ((m.r_i16(0x4f5742u32) as i32) == 0i32) {
                                    let _ = {
                                        let __t141: u32 = 0x4ea0d0u32;
                                        let __t142: u8 = 1u8;
                                        let __t143: u16 = 239u16;
                                        let __t144: u8 = 0u8;
                                        let __t145: u8 = 255u8;
                                        (m.call(
                                            0x1e6c20,
                                            &[
                                                rt::sx(__t141),
                                                __t142 as u64,
                                                __t143 as u64,
                                                __t144 as u64,
                                                __t145 as u64,
                                            ],
                                            &[],
                                        )
                                        .0 as i32)
                                    };
                                    m.w_u8(0x4ea0d0u32 /* classAREA::m0 */, 4u8);
                                }
                            }
                            _ => {
                                if ({
                                    let __t146: u32 = 0x4e8080u32;
                                    let __t147: u8 = 1u8;
                                    let __t148: u8 = 5u8;
                                    let __t149: u8 = 8u8;
                                    let __t150: u8 = 255u8;
                                    (m.call(
                                        0x1d7d60,
                                        &[
                                            rt::sx(__t146),
                                            __t147 as u64,
                                            __t148 as u64,
                                            __t149 as u64,
                                            __t150 as u64,
                                        ],
                                        &[],
                                    )
                                    .0 as u32)
                                } != 0)
                                {
                                    let _ = {
                                        let __t151: u32 = 0x4ea0d0u32;
                                        let __t152: u8 = 1u8;
                                        let __t153: u16 = 239u16;
                                        let __t154: u8 = 0u8;
                                        let __t155: u8 = 255u8;
                                        (m.call(
                                            0x1e6c20,
                                            &[
                                                rt::sx(__t151),
                                                __t152 as u64,
                                                __t153 as u64,
                                                __t154 as u64,
                                                __t155 as u64,
                                            ],
                                            &[],
                                        )
                                        .0 as i32)
                                    };
                                }
                            }
                        }
                    }
                    {
                        let __t156: i32 = rno;
                        {
                            let _ = m.call(0x362620, &[__t156 as i64 as u64], &[]);
                        }
                    };
                    {
                        let __t157: i32 = rno;
                        {
                            let _ = m.call(0x362400, &[__t157 as i64 as u64], &[]);
                        }
                    };
                    break 's0;
                }
            }
            if __entry <= 1 {
                if ({
                    let __t158: u32 = 0x4e8080u32;
                    let __t159: u8 = 0u8;
                    let __t160: u8 = 5u8;
                    let __t161: u8 = 6u8;
                    let __t162: u8 = 255u8;
                    (m.call(
                        0x1d7d60,
                        &[
                            rt::sx(__t158),
                            __t159 as u64,
                            __t160 as u64,
                            __t161 as u64,
                            __t162 as u64,
                        ],
                        &[],
                    )
                    .0 as u32)
                } != 0)
                {
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                        m.w_u32(__a, __v);
                    }
                } else {
                    area0e3_prog_362840__exit_check(m);
                    {
                        let __t163: u32 = pArea;
                        {
                            let _ = m.call(0x3603c0, &[rt::sx(__t163)], &[]);
                        }
                    };
                }
                if ({
                    let __t164: u32 = 0x4e8080u32;
                    let __t165: u8 = 1u8;
                    let __t166: u8 = 5u8;
                    let __t167: u8 = 0u8;
                    let __t168: u8 = 255u8;
                    (m.call(
                        0x1d7d60,
                        &[
                            rt::sx(__t164),
                            __t165 as u64,
                            __t166 as u64,
                            __t167 as u64,
                            __t168 as u64,
                        ],
                        &[],
                    )
                    .0 as u32)
                } != 0)
                {
                    let _ = {
                        let __t169: u32 = 0x4f0830u32;
                        let __t170: i16 = 0x2dbi16;
                        let __t171: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                            3i32
                        } else {
                            0i32
                        }) as u8);
                        let __t172: u32 = 0u32;
                        (m.call(
                            0x218a80,
                            &[
                                rt::sx(__t169),
                                __t170 as i64 as u64,
                                __t171 as u64,
                                rt::sx(__t172),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                }
                {
                    let __t173: i32 = rno;
                    {
                        let _ = m.call(0x362620, &[__t173 as i64 as u64], &[]);
                    }
                };
                {
                    let __t174: i32 = rno;
                    {
                        let _ = m.call(0x362400, &[__t174 as i64 as u64], &[]);
                    }
                };
                break 's0;
            }
            if __entry <= 2 {
                if ((m.r_u16(0x53e320u32) as i32) == 0x5dci32) {
                    m.w_f32((fp + 0), Ps2F32::from_bits(0xc4a38000) /* -1308.0 */);
                    m.w_f32(
                        (fp + 0).wrapping_add(4),
                        Ps2F32::from_bits(0x43750000), /* 245.0 */
                    );
                    m.w_f32(
                        (fp + 0).wrapping_add(8),
                        Ps2F32::from_bits(0xc4354000), /* -725.0 */
                    );
                    m.w_f32(
                        (fp + 0).wrapping_add(0xc),
                        Ps2F32::from_bits(0x3f800000), /* 1.0 */
                    );
                    {
                        let __t175: u32 = 0x68d0b00u32;
                        let __t176: u32 = 0xe31u32;
                        let __t177: u32 = (fp + 0);
                        let __t178: u32 = 0u32;
                        let __t179: i8 = 0i8;
                        let __t180: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t175),
                                    rt::sx(__t176),
                                    rt::sx(__t177),
                                    rt::sx(__t178),
                                    __t179 as i64 as u64,
                                    __t180 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                }
            }
            if __entry <= 3 {
                {
                    let __t181: u32 = 0x4e7ce0u32;
                    let __t182: i32 = 8i32;
                    let __t183: i32 = (-1i32);
                    {
                        let _ = m.call(
                            0x1d2db0,
                            &[rt::sx(__t181), __t182 as i64 as u64, __t183 as i64 as u64],
                            &[],
                        );
                    }
                };
                break 's0;
            }
            if __entry <= 4 {
                if ({
                    let __t184: u32 = 0x4e8080u32;
                    let __t185: u8 = 0u8;
                    let __t186: u8 = 5u8;
                    let __t187: u8 = 3u8;
                    let __t188: u8 = 255u8;
                    (m.call(
                        0x1d7d60,
                        &[
                            rt::sx(__t184),
                            __t185 as u64,
                            __t186 as u64,
                            __t187 as u64,
                            __t188 as u64,
                        ],
                        &[],
                    )
                    .0 as u32)
                } != 0)
                {
                    {
                        let __a = 0x552230u32;
                        let __v = (m.r_u32(0x552230u32) | 0x4000u32);
                        m.w_u32(__a, __v);
                    }
                    m.w_i16(0x4be2e4u32, 4i16);
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __t189: u8 = 3u8;
                        let __t190: u8 = 2u8;
                        area0e3_prog_362840__atr_off(m, __t189, __t190)
                    };
                    {
                        let __t191: u8 = 5u8;
                        let __t192: u8 = 0u8;
                        area0e3_prog_362840__atr_on(m, __t191, __t192)
                    };
                    {
                        let __t193: u8 = 4u8;
                        {
                            let _ = m.call(0x229d50, &[__t193 as u64], &[]);
                        }
                    };
                } else {
                    if ({
                        let __t194: u32 = 0x4e8080u32;
                        let __t195: u8 = 0u8;
                        let __t196: u8 = 5u8;
                        let __t197: u8 = 4u8;
                        let __t198: u8 = 255u8;
                        (m.call(
                            0x1d7d60,
                            &[
                                rt::sx(__t194),
                                __t195 as u64,
                                __t196 as u64,
                                __t197 as u64,
                                __t198 as u64,
                            ],
                            &[],
                        )
                        .0 as u32)
                    } != 0)
                    {
                        {
                            let __a = 0x552230u32;
                            let __v = (m.r_u32(0x552230u32) | 0x4000u32);
                            m.w_u32(__a, __v);
                        }
                        m.w_i16(0x4be2e4u32, 6i16);
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __t199: u8 = 3u8;
                            let __t200: u8 = 2u8;
                            area0e3_prog_362840__atr_off(m, __t199, __t200)
                        };
                        {
                            let __t201: u8 = 5u8;
                            let __t202: u8 = 0u8;
                            area0e3_prog_362840__atr_on(m, __t201, __t202)
                        };
                        {
                            let __t203: u8 = 4u8;
                            {
                                let _ = m.call(0x229d50, &[__t203 as u64], &[]);
                            }
                        };
                    } else {
                        if ({
                            let __t204: u32 = 0x4e8080u32;
                            let __t205: u8 = 0u8;
                            let __t206: u8 = 5u8;
                            let __t207: u8 = 5u8;
                            let __t208: u8 = 255u8;
                            (m.call(
                                0x1d7d60,
                                &[
                                    rt::sx(__t204),
                                    __t205 as u64,
                                    __t206 as u64,
                                    __t207 as u64,
                                    __t208 as u64,
                                ],
                                &[],
                            )
                            .0 as u32)
                        } != 0)
                        {
                            {
                                let __a = 0x552230u32;
                                let __v = (m.r_u32(0x552230u32) | 0x4000u32);
                                m.w_u32(__a, __v);
                            }
                            m.w_i16(0x4be2e4u32, 8i16);
                            {
                                let __a = 0x4ea16cu32;
                                let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                                m.w_u32(__a, __v);
                            }
                            {
                                let __t209: u8 = 3u8;
                                let __t210: u8 = 2u8;
                                area0e3_prog_362840__atr_off(m, __t209, __t210)
                            };
                            {
                                let __t211: u8 = 5u8;
                                let __t212: u8 = 0u8;
                                area0e3_prog_362840__atr_on(m, __t211, __t212)
                            };
                            {
                                let __t213: u8 = 4u8;
                                {
                                    let _ = m.call(0x229d50, &[__t213 as u64], &[]);
                                }
                            };
                        } else {
                            area0e3_prog_362840__exit_check(m);
                            {
                                let __t214: u32 = pArea;
                                {
                                    let _ = m.call(0x3603c0, &[rt::sx(__t214)], &[]);
                                }
                            };
                        }
                    }
                }
                if ({
                    let __t215: u32 = 0x4e8080u32;
                    let __t216: u8 = 1u8;
                    let __t217: u8 = 5u8;
                    let __t218: u8 = 0u8;
                    let __t219: u8 = 255u8;
                    (m.call(
                        0x1d7d60,
                        &[
                            rt::sx(__t215),
                            __t216 as u64,
                            __t217 as u64,
                            __t218 as u64,
                            __t219 as u64,
                        ],
                        &[],
                    )
                    .0 as u32)
                } != 0)
                {
                    let _ = {
                        let __t220: u32 = 0x4f0830u32;
                        let __t221: i16 = 0x2dbi16;
                        let __t222: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                            3i32
                        } else {
                            0i32
                        }) as u8);
                        let __t223: u32 = 0u32;
                        (m.call(
                            0x218a80,
                            &[
                                rt::sx(__t220),
                                __t221 as i64 as u64,
                                __t222 as u64,
                                rt::sx(__t223),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                }
                {
                    let __t224: i32 = rno;
                    {
                        let _ = m.call(0x362620, &[__t224 as i64 as u64], &[]);
                    }
                };
                {
                    let __t225: i32 = rno;
                    {
                        let _ = m.call(0x362400, &[__t225 as i64 as u64], &[]);
                    }
                };
                break 's0;
            }
            if __entry <= 5 {
                {
                    let __t226: u32 = pArea;
                    {
                        let _ = m.call(0x3603c0, &[rt::sx(__t226)], &[]);
                    }
                };
            }
            if __entry <= 6 {
                area0e3_prog_362840__exit_check(m);
                {
                    let __t227: i32 = rno;
                    {
                        let _ = m.call(0x362620, &[__t227 as i64 as u64], &[]);
                    }
                };
                {
                    let __t228: i32 = rno;
                    {
                        let _ = m.call(0x362400, &[__t228 as i64 as u64], &[]);
                    }
                };
                break 's0;
            }
        }
    }
    m.leave(fp);
}

fn area0e3_prog_362840__exit_check(m: &mut Mem<'_>) {
    if ({
        let __t1: u32 = 0x4e8080u32;
        let __t2: u8 = 1u8;
        let __t3: u8 = 5u8;
        let __t4: u8 = 1u8;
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
    } != 0)
    {
        let _ = {
            let __t6: u32 = 0x4f0830u32;
            let __t7: i16 = 20i16;
            let __t8: u8 = 255u8;
            let __t9: u32 = 0u32;
            (m.call(
                0x218a80,
                &[rt::sx(__t6), __t7 as i64 as u64, __t8 as u64, rt::sx(__t9)],
                &[],
            )
            .0 as i32)
        };
    }
    if ({
        let __t10: u32 = 0x4e8080u32;
        let __t11: u8 = 1u8;
        let __t12: u8 = 5u8;
        let __t13: u8 = 2u8;
        let __t14: u8 = 255u8;
        (m.call(
            0x1d7d60,
            &[
                rt::sx(__t10),
                __t11 as u64,
                __t12 as u64,
                __t13 as u64,
                __t14 as u64,
            ],
            &[],
        )
        .0 as u32)
    } != 0)
    {
        let _ = {
            let __t15: u32 = 0x4ea0d0u32;
            let __t16: u8 = 1u8;
            let __t17: u16 = 225u16;
            let __t18: u8 = 1u8;
            let __t19: u8 = 255u8;
            (m.call(
                0x1e6c20,
                &[
                    rt::sx(__t15),
                    __t16 as u64,
                    __t17 as u64,
                    __t18 as u64,
                    __t19 as u64,
                ],
                &[],
            )
            .0 as i32)
        };
    }
}

fn area0e3_prog_362840__atr_on(m: &mut Mem<'_>, mut a: u8, mut b: u8) {
    let mut pAtr: u32 = 0u32;
    pAtr = {
        let __t1: u32 = 0x4e8080u32;
        let __t2: u8 = a;
        let __t3: u8 = b;
        let __t4: u8 = 255u8;
        (m.call(
            0x1d7b90,
            &[rt::sx(__t1), __t2 as u64, __t3 as u64, __t4 as u64],
            &[],
        )
        .0 as u32)
    };
    if (pAtr != 0) {
        {
            let __t5 = pAtr.wrapping_add(4 /* ACT_ATR_DATA::mFlag */);
            {
                let __a = __t5;
                let __v = (((m.r_u16(__t5) as i32) | 2i32) as u16);
                m.w_u16(__a, __v);
            }
        }
    }
}

fn area0e3_prog_362840__atr_off(m: &mut Mem<'_>, mut a: u8, mut b: u8) {
    let mut pAtr: u32 = 0u32;
    pAtr = {
        let __t1: u32 = 0x4e8080u32;
        let __t2: u8 = a;
        let __t3: u8 = b;
        let __t4: u8 = 255u8;
        (m.call(
            0x1d7b90,
            &[rt::sx(__t1), __t2 as u64, __t3 as u64, __t4 as u64],
            &[],
        )
        .0 as u32)
    };
    if (pAtr != 0) {
        {
            let __t5 = pAtr.wrapping_add(4 /* ACT_ATR_DATA::mFlag */);
            {
                let __a = __t5;
                let __v = (((m.r_u16(__t5) as i32) & (-3i32)) as u16);
                m.w_u16(__a, __v);
            }
        }
    }
}

pub(super) fn run_362840(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area0e3_prog_362840_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}
