//! Draft translations of `c_story_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classSTORY_TASK::move_main` at `0x348360` (1760 bytes), from `c_story_task/348360_move_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_main_348360(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_main_348360_body(&mut m, this)
}

fn move_main_348360_body(m: &mut Mem<'_>, this: u32) {
    let mut trg: u32 = 0u32;
    let mut on: u32 = 0u32;
    trg = m.r_u32(0x4bd318u32);
    on = m.r_u32(0x4bd2f4u32);
    if !((m.r_u32(0x4ea170u32) & 0x800000u32) != 0) {
        's0: {
            match (m.r_u8(this.wrapping_add(2 /* classSTORY_TASK::m2 */)) as i32) {
                0i32 => {
                    if (m.r_u32(this.wrapping_add(0x10 /* classSTORY_TASK::m10 */)) != 0) {
                        {
                            let __t1 = this.wrapping_add(0xfcc /* classSTORY_TASK::mfcc */);
                            {
                                let __a = __t1;
                                let __v = (m.r_u32(__t1) | 4u32);
                                m.w_u32(__a, __v);
                            }
                        }
                        m.w_u8(this.wrapping_add(0xfc5 /* classSTORY_TASK::mfc5 */), 128u8);
                        {
                            let __a = this.wrapping_add(0xfd4 /* classSTORY_TASK::mfd4 */);
                            let __v = {
                                let __t2: u32 =
                                    this.wrapping_add(0x18 /* classSTORY_TASK::m18 */);
                                let __t3: i32 = 0i32;
                                let __t4: u32 = 0u32;
                                let __t5: i32 = 0i32;
                                let __t6: i32 = 0i32;
                                let __t7: i32 = m.r_i32(
                                    0x4a1590u32.wrapping_add(0x10), /* STORY_SPR_POS::z */
                                );
                                let __t8: i32 = m.r_i32(
                                    (0x4a1590u32.wrapping_add(0x10))
                                        .wrapping_add(4 /* STORY_SPR_POS::pri */),
                                );
                                let __t9: u32 = 0x80808080u32;
                                let __t10: i32 = 0x100i32;
                                let __t11: i32 = 0x100i32;
                                (m.call(
                                    0x335750,
                                    &[
                                        rt::sx(__t2),
                                        __t3 as i64 as u64,
                                        rt::sx(__t4),
                                        __t5 as i64 as u64,
                                        __t6 as i64 as u64,
                                        __t7 as i64 as u64,
                                        __t8 as i64 as u64,
                                        rt::sx(__t9),
                                        __t10 as i64 as u64,
                                        __t11 as i64 as u64,
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            };
                            m.w_i32(__a, __v);
                        }
                        {
                            let __t12 = this.wrapping_add(2 /* classSTORY_TASK::m2 */);
                            {
                                let __a = __t12;
                                let __v = ((m.r_u8(__t12) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        m.w_u16(this.wrapping_add(0xfc6 /* classSTORY_TASK::mfc6 */), 1u16);
                    } else {
                        m.w_u8(this.wrapping_add(0xfc5 /* classSTORY_TASK::mfc5 */), 0u8);
                        m.w_u8(this.wrapping_add(2 /* classSTORY_TASK::m2 */), 6u8);
                    }
                }
                1i32 => {
                    if !({
                        let __t13: u32 = 0x503b40u32;
                        (m.call(0x21e8e0, &[rt::sx(__t13)], &[]).0 as u32)
                    } != 0)
                    {
                        m.w_u16(this.wrapping_add(0xfc6 /* classSTORY_TASK::mfc6 */), 60u16);
                        {
                            let __t14 = this.wrapping_add(2 /* classSTORY_TASK::m2 */);
                            {
                                let __a = __t14;
                                let __v = ((m.r_u8(__t14) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                    }
                }
                2i32 => {
                    if (({
                        let __t15 = this.wrapping_add(0xfc6 /* classSTORY_TASK::mfc6 */);
                        {
                            let __a = __t15;
                            let __v = ((m.r_u16(__t15) as i32).wrapping_sub(1i32) as u16);
                            m.w_u16(__a, __v);
                        }
                        let __t16: u16 = m.r_u16(__t15);
                        __t16
                    } as i32)
                        == 0i32)
                    {
                        {
                            let __a = this.wrapping_add(0xfe0 /* classSTORY_TASK::mfe0 */);
                            let __v = {
                                let __t17: u32 =
                                    this.wrapping_add(0x18 /* classSTORY_TASK::m18 */);
                                let __t18: i32 = 3i32;
                                let __t19: u32 = 0u32;
                                let __t20: i32 = 0i32;
                                let __t21: i32 = 0i32;
                                let __t22: i32 = m.r_i32(
                                    0x4a1590u32.wrapping_add(0x10), /* STORY_SPR_POS::z */
                                );
                                let __t23: i32 = m.r_i32(
                                    (0x4a1590u32.wrapping_add(0x10))
                                        .wrapping_add(4 /* STORY_SPR_POS::pri */),
                                );
                                let __t24: u32 = 0x80808080u32;
                                let __t25: i32 = 0x100i32;
                                let __t26: i32 = 0x100i32;
                                (m.call(
                                    0x335750,
                                    &[
                                        rt::sx(__t17),
                                        __t18 as i64 as u64,
                                        rt::sx(__t19),
                                        __t20 as i64 as u64,
                                        __t21 as i64 as u64,
                                        __t22 as i64 as u64,
                                        __t23 as i64 as u64,
                                        rt::sx(__t24),
                                        __t25 as i64 as u64,
                                        __t26 as i64 as u64,
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            };
                            m.w_i32(__a, __v);
                        }
                        {
                            let __t27 = this.wrapping_add(2 /* classSTORY_TASK::m2 */);
                            {
                                let __a = __t27;
                                let __v = ((m.r_u8(__t27) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                    }
                }
                3i32 => {
                    if (({
                        let __t28: u32 = this.wrapping_add(0x18 /* classSTORY_TASK::m18 */);
                        let __t29: i32 =
                            m.r_i32(this.wrapping_add(0xfe0 /* classSTORY_TASK::mfe0 */));
                        (m.call(0x335390, &[rt::sx(__t28), __t29 as i64 as u64], &[])
                            .0 as i32)
                    } & 8i32)
                        != 0)
                    {
                        {
                            let __a = this.wrapping_add(0xfd8 /* classSTORY_TASK::mfd8 */);
                            let __v = {
                                let __t30: u32 =
                                    this.wrapping_add(0x18 /* classSTORY_TASK::m18 */);
                                let __t31: i32 = 1i32;
                                let __t32: u32 = 0u32;
                                let __t33: i32 = 0i32;
                                let __t34: i32 = 0i32;
                                let __t35: i32 = m
                                    .r_i32(0x4a1590u32.wrapping_add(8) /* STORY_SPR_POS::z */);
                                let __t36: i32 = m.r_i32(
                                    (0x4a1590u32.wrapping_add(8))
                                        .wrapping_add(4 /* STORY_SPR_POS::pri */),
                                );
                                let __t37: u32 = 0x80808080u32;
                                let __t38: i32 = 0x100i32;
                                let __t39: i32 = 0x100i32;
                                (m.call(
                                    0x335750,
                                    &[
                                        rt::sx(__t30),
                                        __t31 as i64 as u64,
                                        rt::sx(__t32),
                                        __t33 as i64 as u64,
                                        __t34 as i64 as u64,
                                        __t35 as i64 as u64,
                                        __t36 as i64 as u64,
                                        rt::sx(__t37),
                                        __t38 as i64 as u64,
                                        __t39 as i64 as u64,
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            };
                            m.w_i32(__a, __v);
                        }
                        {
                            let __t40 = this.wrapping_add(2 /* classSTORY_TASK::m2 */);
                            {
                                let __a = __t40;
                                let __v = ((m.r_u8(__t40) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        {
                            let __t41: u32 = 0x1150c00u32;
                            let __t42: u32 = (this as u32);
                            let __t43: u32 = 0x0u32;
                            let __t44: u32 = 0u32;
                            let __t45: i8 = 0i8;
                            let __t46: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t41),
                                        rt::sx(__t42),
                                        rt::sx(__t43),
                                        rt::sx(__t44),
                                        __t45 as i64 as u64,
                                        __t46 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                }
                4i32 => {
                    if (({
                        let __t47: u32 = this.wrapping_add(0x18 /* classSTORY_TASK::m18 */);
                        let __t48: i32 =
                            m.r_i32(this.wrapping_add(0xfd8 /* classSTORY_TASK::mfd8 */));
                        (m.call(0x335390, &[rt::sx(__t47), __t48 as i64 as u64], &[])
                            .0 as i32)
                    } & 8i32)
                        != 0)
                    {
                        {
                            let __a = this.wrapping_add(0xfdc /* classSTORY_TASK::mfdc */);
                            let __v = {
                                let __t49: u32 =
                                    this.wrapping_add(0x18 /* classSTORY_TASK::m18 */);
                                let __t50: i32 = 2i32;
                                let __t51: u32 = 0u32;
                                let __t52: i32 = 0i32;
                                let __t53: i32 = 0i32;
                                let __t54: i32 = m.r_i32(0x4a1590u32 /* STORY_SPR_POS::z */);
                                let __t55: i32 =
                                    m.r_i32(0x4a1590u32.wrapping_add(4 /* STORY_SPR_POS::pri */));
                                let __t56: u32 = 0x80808080u32;
                                let __t57: i32 = 0x100i32;
                                let __t58: i32 = 0x100i32;
                                (m.call(
                                    0x335750,
                                    &[
                                        rt::sx(__t49),
                                        __t50 as i64 as u64,
                                        rt::sx(__t51),
                                        __t52 as i64 as u64,
                                        __t53 as i64 as u64,
                                        __t54 as i64 as u64,
                                        __t55 as i64 as u64,
                                        rt::sx(__t56),
                                        __t57 as i64 as u64,
                                        __t58 as i64 as u64,
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            };
                            m.w_i32(__a, __v);
                        }
                        m.w_u16(this.wrapping_add(0xfc6 /* classSTORY_TASK::mfc6 */), 90u16);
                        {
                            let __t59 = this.wrapping_add(2 /* classSTORY_TASK::m2 */);
                            {
                                let __a = __t59;
                                let __v = ((m.r_u8(__t59) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        {
                            let __t60: u32 = 0x150c00u32;
                            let __t61: u32 = (this as u32);
                            let __t62: u32 = 0x0u32;
                            let __t63: u32 = 0u32;
                            let __t64: i8 = 0i8;
                            let __t65: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t60),
                                        rt::sx(__t61),
                                        rt::sx(__t62),
                                        rt::sx(__t63),
                                        __t64 as i64 as u64,
                                        __t65 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                }
                5i32 => {
                    if (({
                        let __t66 = this.wrapping_add(0xfc6 /* classSTORY_TASK::mfc6 */);
                        {
                            let __a = __t66;
                            let __v = ((m.r_u16(__t66) as i32).wrapping_sub(1i32) as u16);
                            m.w_u16(__a, __v);
                        }
                        let __t67: u16 = m.r_u16(__t66);
                        __t67
                    } as i32)
                        == 0i32)
                    {
                        {
                            let __t68 = this.wrapping_add(2 /* classSTORY_TASK::m2 */);
                            {
                                let __a = __t68;
                                let __v = ((m.r_u8(__t68) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                    }
                }
                6i32 => {
                    {
                        let __t69 = this.wrapping_add(0xfcc /* classSTORY_TASK::mfcc */);
                        {
                            let __a = __t69;
                            let __v = (m.r_u32(__t69) | 1u32);
                            m.w_u32(__a, __v);
                        }
                    }
                    {
                        let __t70 = this.wrapping_add(2 /* classSTORY_TASK::m2 */);
                        {
                            let __a = __t70;
                            let __v = ((m.r_u8(__t70) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
                7i32 => {
                    if !({
                        let __t71: u32 = 0x503b40u32;
                        (m.call(0x21e8e0, &[rt::sx(__t71)], &[]).0 as u32)
                    } != 0)
                    {
                        {
                            let __t72 = this.wrapping_add(2 /* classSTORY_TASK::m2 */);
                            {
                                let __a = __t72;
                                let __v = ((m.r_u8(__t72) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                    }
                }
                8i32 => {
                    if ((m.r_u8(this.wrapping_add(0xfc4 /* classSTORY_TASK::mfc4 */)) as i32)
                        == 128i32)
                    {
                        m.w_u8(this.wrapping_add(0xfc5 /* classSTORY_TASK::mfc5 */), 0u8);
                        {
                            let __t73 = this.wrapping_add(0xfcc /* classSTORY_TASK::mfcc */);
                            {
                                let __a = __t73;
                                let __v = (m.r_u32(__t73) & 0xfffffffbu32);
                                m.w_u32(__a, __v);
                            }
                        }
                        {
                            let __t74 = this.wrapping_add(2 /* classSTORY_TASK::m2 */);
                            {
                                let __a = __t74;
                                let __v = ((m.r_u8(__t74) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                    } else {
                        {
                            let __t75 = this.wrapping_add(0xfc4 /* classSTORY_TASK::mfc4 */);
                            {
                                let __a = __t75;
                                let __v = ((m.r_u8(__t75) as i32).wrapping_add(2i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        if ((m.r_u8(this.wrapping_add(0xfc5 /* classSTORY_TASK::mfc5 */)) as i32)
                            < 2i32)
                        {
                            m.w_u8(this.wrapping_add(0xfc5 /* classSTORY_TASK::mfc5 */), 0u8);
                        } else {
                            {
                                let __t76 =
                                    this.wrapping_add(0xfc5 /* classSTORY_TASK::mfc5 */);
                                {
                                    let __a = __t76;
                                    let __v = ((m.r_u8(__t76) as i32).wrapping_sub(2i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                        }
                    }
                }
                9i32 => {
                    let _ = {
                        let __t77: u32 = 0x4f0830u32;
                        let __t78: i16 = ((m.r_i8(0x4be300u32) as i32).wrapping_add(1i32) as i16);
                        let __t79: u8 = 255u8;
                        let __t80: u32 = 0u32;
                        (m.call(
                            0x218a80,
                            &[
                                rt::sx(__t77),
                                __t78 as i64 as u64,
                                __t79 as u64,
                                rt::sx(__t80),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    m.w_u16(this.wrapping_add(0xfc8 /* classSTORY_TASK::mfc8 */), 120u16);
                    {
                        let __t81 = this.wrapping_add(0xfcc /* classSTORY_TASK::mfcc */);
                        {
                            let __a = __t81;
                            let __v = (m.r_u32(__t81) | 8u32);
                            m.w_u32(__a, __v);
                        }
                    }
                    {
                        let __t82 = this.wrapping_add(2 /* classSTORY_TASK::m2 */);
                        {
                            let __a = __t82;
                            let __v = ((m.r_u8(__t82) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
                10i32 => {
                    if ((m.r_u16(this.wrapping_add(0xfc8 /* classSTORY_TASK::mfc8 */)) as i32)
                        == 0i32)
                    {
                        if ((trg & 1u32) != 0) {
                            {
                                let __t83: u32 = 0x4000400u32;
                                let __t84: u32 = (this as u32);
                                let __t85: u32 = 0x0u32;
                                let __t86: u32 = 0u32;
                                let __t87: i8 = 0i8;
                                let __t88: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t83),
                                            rt::sx(__t84),
                                            rt::sx(__t85),
                                            rt::sx(__t86),
                                            __t87 as i64 as u64,
                                            __t88 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                            let _ = {
                                let __t89: u32 = 0x503b40u32;
                                let __t90: u16 = 60u16;
                                let __t91: u32 = 0u32;
                                let __t92: u32 = 0u32;
                                let __t93: u8 = 255u8;
                                let __t94: u32 = 0xfffffdu32;
                                (m.call(
                                    0x21e780,
                                    &[
                                        rt::sx(__t89),
                                        __t90 as u64,
                                        rt::sx(__t91),
                                        rt::sx(__t92),
                                        __t93 as u64,
                                        rt::sx(__t94),
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            };
                            m.w_u8(this.wrapping_add(4 /* classSTORY_TASK::m4 */), 1u8);
                            {
                                let __t95 = this.wrapping_add(2 /* classSTORY_TASK::m2 */);
                                {
                                    let __a = __t95;
                                    let __v = ((m.r_u8(__t95) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                        }
                    } else {
                        {
                            let __t96 = this.wrapping_add(0xfc8 /* classSTORY_TASK::mfc8 */);
                            {
                                let __a = __t96;
                                let __v = ((m.r_u16(__t96) as i32).wrapping_sub(1i32) as u16);
                                m.w_u16(__a, __v);
                            }
                        }
                    }
                }
                11i32 => {
                    if !({
                        let __t97: u32 = 0x503b40u32;
                        (m.call(0x21e8e0, &[rt::sx(__t97)], &[]).0 as u32)
                    } != 0)
                    {
                        m.w_u32(this.wrapping_add(0xfcc /* classSTORY_TASK::mfcc */), 0u32);
                        if ({
                            let __a = 0x4a15b0u32
                                .wrapping_add((m.r_i8(0x4be300u32) as u32).wrapping_mul(2));
                            m.r_u16(__a)
                        } != 0)
                        {
                            if (m.r_i16(0x4f5742u32) != 0) {
                                m.w_i32(0x4f579cu32, 1i32);
                            }
                            let _ = {
                                let __t98: u32 = 0x503b40u32;
                                let __t99: u16 = 1u16;
                                let __t100: u32 = 0u32;
                                let __t101: u32 = 0u32;
                                let __t102: u8 = 255u8;
                                let __t103: u32 = 0xfffffdu32;
                                (m.call(
                                    0x21e680,
                                    &[
                                        rt::sx(__t98),
                                        __t99 as u64,
                                        rt::sx(__t100),
                                        rt::sx(__t101),
                                        __t102 as u64,
                                        rt::sx(__t103),
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            };
                            let _ = {
                                let __t104: u32 = 0x4f0830u32;
                                let __t105: i16 = ({
                                    let __a = 0x4a15b0u32
                                        .wrapping_add((m.r_i8(0x4be300u32) as u32).wrapping_mul(2));
                                    m.r_u16(__a)
                                } as i16);
                                let __t106: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                    7i32
                                } else {
                                    6i32
                                }) as u8);
                                let __t107: u32 = (((if ((m.r_u8(0x551404u32) as i32) != 1i32) {
                                    153i32
                                } else {
                                    136i32
                                }) | 0xc00i32)
                                    as u32);
                                (m.call(
                                    0x218760,
                                    &[
                                        rt::sx(__t104),
                                        __t105 as i64 as u64,
                                        __t106 as u64,
                                        rt::sx(__t107),
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            };
                            {
                                let __t108 = this.wrapping_add(2 /* classSTORY_TASK::m2 */);
                                {
                                    let __a = __t108;
                                    let __v = ((m.r_u8(__t108) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                        } else {
                            {
                                let __t109 = this.wrapping_add(2 /* classSTORY_TASK::m2 */);
                                {
                                    let __a = __t109;
                                    let __v = ((m.r_u8(__t109) as i32).wrapping_add(2i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                        }
                    }
                }
                12i32 => {
                    if ((m.r_i16(0x4f5742u32) as i32) == 0i32) {
                        m.w_u8(this.wrapping_add(4 /* classSTORY_TASK::m4 */), 0u8);
                        {
                            let __t110 = this.wrapping_add(2 /* classSTORY_TASK::m2 */);
                            {
                                let __a = __t110;
                                let __v = ((m.r_u8(__t110) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                    }
                }
                _ => {
                    m.w_u8(this.wrapping_add(1 /* classSTORY_TASK::m1 */), 2u8);
                    m.w_u8(this.wrapping_add(2 /* classSTORY_TASK::m2 */), 0u8);
                    {
                        let _ = m.call(0x229d00, &[], &[]);
                    };
                }
            }
        }
        if ((on & 8u32) != 0) {
            m.w_u8(this.wrapping_add(1 /* classSTORY_TASK::m1 */), 2u8);
            m.w_u8(this.wrapping_add(2 /* classSTORY_TASK::m2 */), 0u8);
            {
                let _ = m.call(0x229d00, &[], &[]);
            };
        }
    }
    if (((({
        let __a = 0x4a15d0u32.wrapping_add((m.r_i8(0x4be300u32) as u32).wrapping_mul(2));
        m.r_u16(__a)
    } as i32)
        != 0i32)
        && ((m.r_u8(this.wrapping_add(2 /* classSTORY_TASK::m2 */)) as i32) > 7i32))
        && ((m.r_u8(this.wrapping_add(2 /* classSTORY_TASK::m2 */)) as i32) < 12i32))
    {
        let _ = {
            let __t111: u32 = 0x4f0830u32;
            let __t112: u16 = {
                let __a = 0x4a15d0u32.wrapping_add((m.r_i8(0x4be300u32) as u32).wrapping_mul(2));
                m.r_u16(__a)
            };
            let __t113: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                7i32
            } else {
                6i32
            }) as u8);
            let __t114: i16 = 0x100i16;
            let __t115: i16 = 200i16;
            let __t116: u32 = (((if ((m.r_u8(0x551404u32) as i32) != 1i32) {
                135i32
            } else {
                118i32
            }) | 0x2002000i32) as u32);
            let __t117: u32 = 0xfffffcu32;
            let __t118: u8 = ((m.r_u8(this.wrapping_add(0xfc4 /* classSTORY_TASK::mfc4 */)) as i32)
                .wrapping_shr(1u32) as u8);
            (m.call(
                0x2183d0,
                &[
                    rt::sx(__t111),
                    __t112 as u64,
                    __t113 as u64,
                    __t114 as i64 as u64,
                    __t115 as i64 as u64,
                    rt::sx(__t116),
                    rt::sx(__t117),
                    __t118 as u64,
                ],
                &[],
            )
            .0 as i16)
        };
    }
    let _ = {
        let __t119: u32 = this.wrapping_add(0x18 /* classSTORY_TASK::m18 */);
        let __t120: u8 = (m.r_i32(this.wrapping_add(0xfd4 /* classSTORY_TASK::mfd4 */)) as u8);
        let __t121: u32 = (((m.r_u8(this.wrapping_add(0xfc5 /* classSTORY_TASK::mfc5 */)) as i32)
            .wrapping_shl(24u32)
            | 0x808080i32) as u32);
        (m.call(
            0x335350,
            &[rt::sx(__t119), __t120 as u64, rt::sx(__t121)],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t122: u32 = this.wrapping_add(0x18 /* classSTORY_TASK::m18 */);
        let __t123: u8 = (m.r_i32(this.wrapping_add(0xfd8 /* classSTORY_TASK::mfd8 */)) as u8);
        let __t124: u32 = (((m.r_u8(this.wrapping_add(0xfc5 /* classSTORY_TASK::mfc5 */)) as i32)
            .wrapping_shl(24u32)
            | 0x808080i32) as u32);
        (m.call(
            0x335350,
            &[rt::sx(__t122), __t123 as u64, rt::sx(__t124)],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t125: u32 = this.wrapping_add(0x18 /* classSTORY_TASK::m18 */);
        let __t126: u8 = (m.r_i32(this.wrapping_add(0xfdc /* classSTORY_TASK::mfdc */)) as u8);
        let __t127: u32 = (((m.r_u8(this.wrapping_add(0xfc5 /* classSTORY_TASK::mfc5 */)) as i32)
            .wrapping_shl(24u32)
            | 0x808080i32) as u32);
        (m.call(
            0x335350,
            &[rt::sx(__t125), __t126 as u64, rt::sx(__t127)],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t128: u32 = this.wrapping_add(0x18 /* classSTORY_TASK::m18 */);
        let __t129: u8 = (m.r_i32(this.wrapping_add(0xfe0 /* classSTORY_TASK::mfe0 */)) as u8);
        let __t130: u32 = (((m.r_u8(this.wrapping_add(0xfc5 /* classSTORY_TASK::mfc5 */)) as i32)
            .wrapping_shl(24u32)
            | 0x808080i32) as u32);
        (m.call(
            0x335350,
            &[rt::sx(__t128), __t129 as u64, rt::sx(__t130)],
            &[],
        )
        .0 as i32)
    };
    let _ = {
        let __t131: u32 = this.wrapping_add(0x18 /* classSTORY_TASK::m18 */);
        let __t132: i32 = (-1i32);
        (m.call(0x335580, &[rt::sx(__t131), __t132 as i64 as u64], &[])
            .0 as i32)
    };
    {
        let __t133: u32 = this;
        {
            let _ = m.call(0x348160, &[rt::sx(__t133)], &[]);
        }
    };
}

pub(super) fn run_348360(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_main_348360_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classSTORY_TASK::task_init` at `0x348a40` (396 bytes), from `c_story_task/348a40_task_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_init_348a40(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_init_348a40_body(&mut m, this)
}

fn task_init_348a40_body(m: &mut Mem<'_>, this: u32) {
    let mut self_: u32 = 0u32;
    let mut pvVar1: u32 = 0u32;
    self_ = this;
    {
        let __t1: u32 = self_;
        let __t2: u32 = self_.wrapping_add(0xfe4);
        {
            let _ = m.call(0x1d72c0, &[rt::sx(__t1), rt::sx(__t2)], &[]);
        }
    };
    m.w_u8(self_, 1u8);
    let _ = {
        let __t3: u32 = self_.wrapping_add(0x18);
        (m.call(0x335ac0, &[rt::sx(__t3)], &[]).0 as i32)
    };
    m.w_u32(self_.wrapping_add(0xfd4), 0xffffffffu32);
    m.w_u32(self_.wrapping_add(0xfd8), 0xffffffffu32);
    m.w_u32(self_.wrapping_add(0xfdc), 0xffffffffu32);
    m.w_u32(self_.wrapping_add(0xfe0), 0xffffffffu32);
    m.w_u8(self_.wrapping_add(4), 0u8);
    m.w_u8(0x4ea14bu32, 0u8);
    let _ = {
        let __t4: u32 = 0x4f0830u32;
        let __t5: i32 = 1i32;
        let __t6: i32 = 3i32;
        (m.call(
            0x219580,
            &[rt::sx(__t4), __t5 as i64 as u64, __t6 as i64 as u64],
            &[],
        )
        .0 as i32)
    };
    {
        let __t7: u32 = 0x4bf9c0u32;
        let __t8: i32 = 1i32;
        {
            let _ = m.call(0x13c830, &[rt::sx(__t7), __t8 as i64 as u64], &[]);
        }
    };
    {
        let __t9: u32 = 0x4ecd50u32;
        let __t10: i32 = 3i32;
        {
            let _ = m.call(0x12feb0, &[rt::sx(__t9), __t10 as i64 as u64], &[]);
        }
    };
    {
        let __t11: u32 = 0x4ecd50u32;
        let __t12: i32 = 3i32;
        {
            let _ = m.call(0x12ffa0, &[rt::sx(__t11), __t12 as i64 as u64], &[]);
        }
    };
    {
        let __t13: u32 = 0x504cc0u32;
        let __t14: i32 = 4i32;
        {
            let _ = m.call(0x22cf90, &[rt::sx(__t13), __t14 as i64 as u64], &[]);
        }
    };
    {
        let __t15: u32 = 0x4bf9c0u32;
        let __t16: i32 = 4i32;
        let __t17: i32 = (m.r_u8(0x4be300u32) as i32);
        {
            let _ = m.call(
                0x13c030,
                &[rt::sx(__t15), __t16 as i64 as u64, __t17 as i64 as u64],
                &[],
            );
        }
    };
    if (({
        let __a = 0x4a15d0u32.wrapping_add(((m.r_u8(0x4be300u32) as i8) as u32).wrapping_mul(2));
        m.r_u16(__a)
    } as i32)
        != 0i32)
    {
        {
            let __t18: u32 = 0x4bf9c0u32;
            let __t19: i32 = 5i32;
            let __t20: i32 = 0i32;
            {
                let _ = m.call(
                    0x13c030,
                    &[rt::sx(__t18), __t19 as i64 as u64, __t20 as i64 as u64],
                    &[],
                );
            }
        };
    }
    pvVar1 = {
        let __t21: u32 = 0x4ecd50u32;
        let __t22: i32 = 3i32;
        let __t23: i32 = 0x7010i32;
        (m.call(
            0x12f0a0,
            &[rt::sx(__t21), __t22 as i64 as u64, __t23 as i64 as u64],
            &[],
        )
        .0 as u32)
    };
    m.w_u32(self_.wrapping_add(8), pvVar1);
    pvVar1 = {
        let __t24: u32 = 0x4ecd50u32;
        let __t25: i32 = 3i32;
        let __t26: i32 = 0x910i32;
        (m.call(
            0x12f0a0,
            &[rt::sx(__t24), __t25 as i64 as u64, __t26 as i64 as u64],
            &[],
        )
        .0 as u32)
    };
    m.w_u32(self_.wrapping_add(0xc), pvVar1);
    pvVar1 = {
        let __t27: u32 = 0x4ecd50u32;
        let __t28: i32 = 3i32;
        let __t29: i32 = 0x7210i32;
        (m.call(
            0x12f0a0,
            &[rt::sx(__t27), __t28 as i64 as u64, __t29 as i64 as u64],
            &[],
        )
        .0 as u32)
    };
    m.w_u32(self_.wrapping_add(0x10), pvVar1);
    pvVar1 = {
        let __t30: u32 = 0x4ecd50u32;
        let __t31: i32 = 3i32;
        let __t32: i32 = 0xa10i32;
        (m.call(
            0x12f0a0,
            &[rt::sx(__t30), __t31 as i64 as u64, __t32 as i64 as u64],
            &[],
        )
        .0 as u32)
    };
    m.w_u32(self_.wrapping_add(0x14), pvVar1);
    m.w_u32(self_.wrapping_add(0xfcc), 0u32);
    let _ = {
        let __t33: u32 = 0x503b40u32;
        let __t34: i32 = 60i32;
        let __t35: i32 = 0i32;
        let __t36: i32 = 0i32;
        let __t37: i32 = 255i32;
        let __t38: i32 = 0xfffffdi32;
        (m.call(
            0x21e680,
            &[
                rt::sx(__t33),
                __t34 as i64 as u64,
                __t35 as i64 as u64,
                __t36 as i64 as u64,
                __t37 as i64 as u64,
                __t38 as i64 as u64,
            ],
            &[],
        )
        .0 as i32)
    };
    {
        let __t39: u32 = 0x568840u32;
        {
            let _ = m.call(0x3e55a0, &[rt::sx(__t39)], &[]);
        }
    };
    return;
}

pub(super) fn run_348a40(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_init_348a40_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `Story_task_main` at `0x348bd0` (536 bytes), from `c_story_task/348bd0_Story_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn story_task_main_348bd0(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    story_task_main_348bd0_body(&mut m)
}

fn story_task_main_348bd0_body(m: &mut Mem<'_>) {
    m.w_u8(0x55d7f0u32 /* classSTORY_TASK::mMode */, 0u8);
    m.w_u8(
        0x55d7f0u32.wrapping_add(1 /* classSTORY_TASK::mStep */),
        0u8,
    );
    m.w_u8(
        0x55d7f0u32.wrapping_add(2 /* classSTORY_TASK::mRno2 */),
        0u8,
    );
    m.w_u8(
        0x55d7f0u32.wrapping_add(3 /* classSTORY_TASK::mRno3 */),
        0u8,
    );
    'l0: loop {
        m.step();
        's1: {
            match (m.r_u8(0x55d7f0u32 /* classSTORY_TASK::mMode */) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x55d7f0u32;
                        {
                            let _ = m.call(0x348a40, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    's2: {
                        let __entry: usize = match (m
                            .r_u8(0x55d7f0u32.wrapping_add(1 /* classSTORY_TASK::mStep */))
                            as i32)
                        {
                            0i32 => 0,
                            1i32 => 1,
                            2i32 => 2,
                            _ => 3,
                        };
                        if __entry <= 0 {
                            m.w_u8(
                                0x55d7f0u32.wrapping_add(1 /* classSTORY_TASK::mStep */),
                                1u8,
                            );
                            m.w_u8(
                                0x55d7f0u32.wrapping_add(2 /* classSTORY_TASK::mRno2 */),
                                0u8,
                            );
                            {
                                let __t2: u32 = 0x555680u32;
                                let __t3: u8 = 0u8;
                                let __t4: u8 = 8u8;
                                let __t5: u16 = 0x108u16;
                                let __t6: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                                let __t7: u16 = 0xb000u16;
                                let __t8: u32 = 0x0u32;
                                {
                                    let _ = m.call(
                                        0x2f7920,
                                        &[
                                            rt::sx(__t2),
                                            __t3 as u64,
                                            __t4 as u64,
                                            __t5 as u64,
                                            __t7 as u64,
                                            rt::sx(__t8),
                                        ],
                                        &[__t6],
                                    );
                                }
                            };
                        }
                        if __entry <= 1 {
                            {
                                let __t9: u32 = 0x55d7f0u32;
                                {
                                    let _ = m.call(0x348360, &[rt::sx(__t9)], &[]);
                                }
                            };
                            break 's2;
                        }
                        if __entry <= 2 {
                            {
                                let __t10: u32 = 0x55d7f0u32;
                                {
                                    let _ = m.call(0x348160, &[rt::sx(__t10)], &[]);
                                }
                            };
                            's3: {
                                let __entry: usize = match (m.r_u8(
                                    0x55d7f0u32.wrapping_add(2 /* classSTORY_TASK::mRno2 */),
                                )
                                    as i32)
                                {
                                    0i32 => 0,
                                    1i32 => 1,
                                    _ => 2,
                                };
                                if __entry <= 0 {
                                    m.w_u8(
                                        0x55d7f0u32
                                            .wrapping_add(2 /* classSTORY_TASK::mRno2 */),
                                        1u8,
                                    );
                                    if !(m.r_u8(
                                        0x55d7f0u32.wrapping_add(4 /* classSTORY_TASK::m4 */),
                                    ) != 0)
                                    {
                                        let _ = {
                                            let __t11: u32 = 0x503b40u32;
                                            let __t12: u16 = 60u16;
                                            let __t13: u32 = 0u32;
                                            let __t14: u32 = 0u32;
                                            let __t15: u8 = 255u8;
                                            let __t16: u32 = 0xfffffdu32;
                                            (m.call(
                                                0x21e780,
                                                &[
                                                    rt::sx(__t11),
                                                    __t12 as u64,
                                                    rt::sx(__t13),
                                                    rt::sx(__t14),
                                                    __t15 as u64,
                                                    rt::sx(__t16),
                                                ],
                                                &[],
                                            )
                                            .0 as i32)
                                        };
                                    }
                                    {
                                        let __t17: u32 = 0x555680u32;
                                        let __t18: u8 = 1u8;
                                        let __t19: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
                                        {
                                            let _ = m.call(
                                                0x2f76f0,
                                                &[rt::sx(__t17), __t18 as u64],
                                                &[__t19],
                                            );
                                        }
                                    };
                                }
                                if __entry <= 1 {
                                    if (!({
                                        let __t20: u32 = 0x555680u32;
                                        (m.call(0x2f76a0, &[rt::sx(__t20)], &[]).0 as i32)
                                    } != 0)
                                        && !({
                                            let __t21: u32 = 0x503b40u32;
                                            (m.call(0x21e8e0, &[rt::sx(__t21)], &[]).0 as u32)
                                        } != 0))
                                    {
                                        m.w_u8(0x55d7f0u32 /* classSTORY_TASK::mMode */, 0u8);
                                        m.w_u8(
                                            0x55d7f0u32
                                                .wrapping_add(1 /* classSTORY_TASK::mStep */),
                                            0u8,
                                        );
                                        m.w_u8(
                                            0x55d7f0u32
                                                .wrapping_add(2 /* classSTORY_TASK::mRno2 */),
                                            0u8,
                                        );
                                        m.w_u8(
                                            0x55d7f0u32
                                                .wrapping_add(3 /* classSTORY_TASK::mRno3 */),
                                            0u8,
                                        );
                                        {
                                            let __t22: u32 = 0x4bd720u32;
                                            let __t23: u32 = 0x144150u32;
                                            {
                                                let _ = m.call(
                                                    0x12e1d0,
                                                    &[rt::sx(__t22), rt::sx(__t23)],
                                                    &[],
                                                );
                                            }
                                        };
                                    }
                                    break 's3;
                                }
                            }
                            break 's2;
                        }
                    }
                }
                _ => {
                    m.w_u8(0x55d7f0u32 /* classSTORY_TASK::mMode */, 0u8);
                    m.w_u8(
                        0x55d7f0u32.wrapping_add(1 /* classSTORY_TASK::mStep */),
                        0u8,
                    );
                    m.w_u8(
                        0x55d7f0u32.wrapping_add(2 /* classSTORY_TASK::mRno2 */),
                        0u8,
                    );
                    m.w_u8(
                        0x55d7f0u32.wrapping_add(3 /* classSTORY_TASK::mRno3 */),
                        0u8,
                    );
                    {
                        let __t24: u32 = 0x4bd720u32;
                        let __t25: u32 = 0x144150u32;
                        {
                            let _ = m.call(0x12e1d0, &[rt::sx(__t24), rt::sx(__t25)], &[]);
                        }
                    };
                }
            }
        }
        {
            let __t26: u32 = 0x4bd720u32;
            let __t27: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t26), __t27 as u64], &[]);
            }
        };
    }
}

pub(super) fn run_348bd0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        story_task_main_348bd0_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `story_task_main_348bd0_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_348bd0_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_348bd0_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_348bd0_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
's1: {
            match (m.r_u8(0x55d7f0u32 /* classSTORY_TASK::mMode */) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x55d7f0u32;
                        {
                            let _ = m.call(0x348a40, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    's2: {
                        let __entry: usize = match (m
                            .r_u8(0x55d7f0u32.wrapping_add(1 /* classSTORY_TASK::mStep */))
                            as i32)
                        {
                            0i32 => 0,
                            1i32 => 1,
                            2i32 => 2,
                            _ => 3,
                        };
                        if __entry <= 0 {
                            m.w_u8(
                                0x55d7f0u32.wrapping_add(1 /* classSTORY_TASK::mStep */),
                                1u8,
                            );
                            m.w_u8(
                                0x55d7f0u32.wrapping_add(2 /* classSTORY_TASK::mRno2 */),
                                0u8,
                            );
                            {
                                let __t2: u32 = 0x555680u32;
                                let __t3: u8 = 0u8;
                                let __t4: u8 = 8u8;
                                let __t5: u16 = 0x108u16;
                                let __t6: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                                let __t7: u16 = 0xb000u16;
                                let __t8: u32 = 0x0u32;
                                {
                                    let _ = m.call(
                                        0x2f7920,
                                        &[
                                            rt::sx(__t2),
                                            __t3 as u64,
                                            __t4 as u64,
                                            __t5 as u64,
                                            __t7 as u64,
                                            rt::sx(__t8),
                                        ],
                                        &[__t6],
                                    );
                                }
                            };
                        }
                        if __entry <= 1 {
                            {
                                let __t9: u32 = 0x55d7f0u32;
                                {
                                    let _ = m.call(0x348360, &[rt::sx(__t9)], &[]);
                                }
                            };
                            break 's2;
                        }
                        if __entry <= 2 {
                            {
                                let __t10: u32 = 0x55d7f0u32;
                                {
                                    let _ = m.call(0x348160, &[rt::sx(__t10)], &[]);
                                }
                            };
                            's3: {
                                let __entry: usize = match (m.r_u8(
                                    0x55d7f0u32.wrapping_add(2 /* classSTORY_TASK::mRno2 */),
                                )
                                    as i32)
                                {
                                    0i32 => 0,
                                    1i32 => 1,
                                    _ => 2,
                                };
                                if __entry <= 0 {
                                    m.w_u8(
                                        0x55d7f0u32
                                            .wrapping_add(2 /* classSTORY_TASK::mRno2 */),
                                        1u8,
                                    );
                                    if !(m.r_u8(
                                        0x55d7f0u32.wrapping_add(4 /* classSTORY_TASK::m4 */),
                                    ) != 0)
                                    {
                                        let _ = {
                                            let __t11: u32 = 0x503b40u32;
                                            let __t12: u16 = 60u16;
                                            let __t13: u32 = 0u32;
                                            let __t14: u32 = 0u32;
                                            let __t15: u8 = 255u8;
                                            let __t16: u32 = 0xfffffdu32;
                                            (m.call(
                                                0x21e780,
                                                &[
                                                    rt::sx(__t11),
                                                    __t12 as u64,
                                                    rt::sx(__t13),
                                                    rt::sx(__t14),
                                                    __t15 as u64,
                                                    rt::sx(__t16),
                                                ],
                                                &[],
                                            )
                                            .0 as i32)
                                        };
                                    }
                                    {
                                        let __t17: u32 = 0x555680u32;
                                        let __t18: u8 = 1u8;
                                        let __t19: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
                                        {
                                            let _ = m.call(
                                                0x2f76f0,
                                                &[rt::sx(__t17), __t18 as u64],
                                                &[__t19],
                                            );
                                        }
                                    };
                                }
                                if __entry <= 1 {
                                    if (!({
                                        let __t20: u32 = 0x555680u32;
                                        (m.call(0x2f76a0, &[rt::sx(__t20)], &[]).0 as i32)
                                    } != 0)
                                        && !({
                                            let __t21: u32 = 0x503b40u32;
                                            (m.call(0x21e8e0, &[rt::sx(__t21)], &[]).0 as u32)
                                        } != 0))
                                    {
                                        m.w_u8(0x55d7f0u32 /* classSTORY_TASK::mMode */, 0u8);
                                        m.w_u8(
                                            0x55d7f0u32
                                                .wrapping_add(1 /* classSTORY_TASK::mStep */),
                                            0u8,
                                        );
                                        m.w_u8(
                                            0x55d7f0u32
                                                .wrapping_add(2 /* classSTORY_TASK::mRno2 */),
                                            0u8,
                                        );
                                        m.w_u8(
                                            0x55d7f0u32
                                                .wrapping_add(3 /* classSTORY_TASK::mRno3 */),
                                            0u8,
                                        );
                                        {
                                            let __t22: u32 = 0x4bd720u32;
                                            let __t23: u32 = 0x144150u32;
                                            {
                                                let _ = m.call(
                                                    0x12e1d0,
                                                    &[rt::sx(__t22), rt::sx(__t23)],
                                                    &[],
                                                );
                                            }
                                        };
                                    }
                                    break 's3;
                                }
                            }
                            break 's2;
                        }
                    }
                }
                _ => {
                    m.w_u8(0x55d7f0u32 /* classSTORY_TASK::mMode */, 0u8);
                    m.w_u8(
                        0x55d7f0u32.wrapping_add(1 /* classSTORY_TASK::mStep */),
                        0u8,
                    );
                    m.w_u8(
                        0x55d7f0u32.wrapping_add(2 /* classSTORY_TASK::mRno2 */),
                        0u8,
                    );
                    m.w_u8(
                        0x55d7f0u32.wrapping_add(3 /* classSTORY_TASK::mRno3 */),
                        0u8,
                    );
                    {
                        let __t24: u32 = 0x4bd720u32;
                        let __t25: u32 = 0x144150u32;
                        {
                            let _ = m.call(0x12e1d0, &[rt::sx(__t24), rt::sx(__t25)], &[]);
                        }
                    };
                }
            }
        }
{
            let __t26: u32 = 0x4bd720u32;
            let __t27: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t26), __t27 as u64], &[]);
            }
        };
}
}
}
// ---- end of resume variants ----
