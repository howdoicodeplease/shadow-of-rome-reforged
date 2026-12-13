//! Draft translations of `c_pause_menu` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classPAUSE_MENU::main` at `0x349390` (5480 bytes), from `c_pause_menu/349390_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn main_349390(g: &mut dyn Guest, this: u32, _arg0: i32) -> i32 {
    let mut m = Mem::new(g);
    main_349390_body(&mut m, this, _arg0)
}

fn main_349390_body(m: &mut Mem<'_>, this: u32, mut _arg0: i32) -> i32 {
    let mut ret: i32 = 0i32;
    let mut trg: u32 = 0u32;
    let mut sel: u8 = 0u8;
    let mut pTex: u32 = 0u32;
    let mut reset: i32 = 0i32;
    trg = m.r_u32(0x4bd318u32);
    ret = 0i32;
    's0: {
        match (m.r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno0))) as i32) {
            0i32 => 's1: {
                let __entry: usize =
                    match (m.r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1))) as i32) {
                        0i32 => 0,
                        1i32 => 1,
                        _ => 2,
                    };
                if __entry <= 0 {
                    {
                        let __t1 = this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                        {
                            let __a = __t1;
                            let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    {
                        let __a = this.wrapping_add(off!(classPAUSE_MENU, mSalvo_disp_flag));
                        let __v = (((m.r_u32(0x552230u32) & 0x2000000u32) != 0u32) as u8);
                        m.w_u8(__a, __v);
                    }
                    {
                        let __a = this.wrapping_add(off!(classPAUSE_MENU, mCockpit_disp_flag));
                        let __v = (((m.r_u32(0x4ea16cu32) & 0x4000u32) != 0u32) as u8);
                        m.w_u8(__a, __v);
                    }
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) | 0x4000u32);
                        m.w_u32(__a, __v);
                    }
                    m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 1u8);
                    {
                        let __t2: u32 = 0x7000400u32;
                        let __t3: u32 = (this as u32);
                        let __t4: u32 = 0x0u32;
                        let __t5: u32 = 0u32;
                        let __t6: i8 = 0i8;
                        let __t7: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t2),
                                    rt::sx(__t3),
                                    rt::sx(__t4),
                                    rt::sx(__t5),
                                    __t6 as i64 as u64,
                                    __t7 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                }
                if __entry <= 1 {
                    {
                        let __t8 = this.wrapping_add(off!(classPAUSE_MENU, mMenu_pos_d));
                        {
                            let __a = __t8;
                            let __v = ((m.r_i8(__t8) as i32).wrapping_sub(1i32) as i8);
                            m.w_i8(__a, __v);
                        }
                    }
                    if ((m.r_i8(this.wrapping_add(off!(classPAUSE_MENU, mMenu_pos_d))) as i32)
                        > 0i32)
                    {
                        break 's1;
                    }
                    {
                        let __t9 = this.wrapping_add(off!(classPAUSE_MENU, mSub_rno0));
                        {
                            let __a = __t9;
                            let __v = ((m.r_u8(__t9) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)), 0u8);
                    m.w_i8(this.wrapping_add(off!(classPAUSE_MENU, mMenu_pos_d)), 0i8);
                    break 's1;
                }
            }
            1i32 => 's1: {
                match (m.r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1))) as i32) {
                    0i32 => {
                        m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 1u8);
                        sel = m.r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSelect_no)));
                        {
                            let __a = this.wrapping_add(off!(classPAUSE_MENU, mSelect_no));
                            let __v = ({
                                let __t10: u32 = 0x4bc400u32;
                                let __t11: i32 = (sel as i32);
                                let __t12: u32 = 16u32;
                                let __t13: u32 = 32u32;
                                let __t14: i32 = (m
                                    .r_u8(this.wrapping_add(off!(classPAUSE_MENU, mMenu_num)))
                                    as i32)
                                    .wrapping_sub(1i32);
                                let __t15: i32 = 0i32;
                                let __t16: i32 = 1i32;
                                let __t17: u8 = 0u8;
                                let __t18: u32 = 0u32;
                                (m.call(
                                    0x12c830,
                                    &[
                                        rt::sx(__t10),
                                        __t11 as i64 as u64,
                                        rt::sx(__t12),
                                        rt::sx(__t13),
                                        __t14 as i64 as u64,
                                        __t15 as i64 as u64,
                                        __t16 as i64 as u64,
                                        __t17 as u64,
                                        rt::sx(__t18),
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            } as u8);
                            m.w_u8(__a, __v);
                        }
                        if ((sel as i32)
                            != (m.r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSelect_no)))
                                as i32))
                        {
                            {
                                let __t19: u32 = 0x3000400u32;
                                let __t20: u32 = (this as u32);
                                let __t21: u32 = 0x0u32;
                                let __t22: u32 = 0u32;
                                let __t23: i8 = 0i8;
                                let __t24: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t19),
                                            rt::sx(__t20),
                                            rt::sx(__t21),
                                            rt::sx(__t22),
                                            __t23 as i64 as u64,
                                            __t24 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                        }
                        if ((trg & 66u32) != 0) {
                            m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mSelect_no)), 0u8);
                            {
                                let __t25 = this.wrapping_add(off!(classPAUSE_MENU, mSub_rno0));
                                {
                                    let __a = __t25;
                                    let __v = ((m.r_u8(__t25) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)), 0u8);
                            break 's1;
                        }
                        if !((trg & 1u32) != 0) {
                            break 's1;
                        }
                        's2: {
                            match ({
                                let __a = ((m
                                    .r_u32(this.wrapping_add(off!(classPAUSE_MENU, mpMenu_tbl))))
                                .wrapping_add(
                                    (m.r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSelect_no)))
                                        as u32)
                                        .wrapping_mul(4),
                                ))
                                .wrapping_add(off!(_PAUSE_MENU_TBL, menu_id));
                                m.r_i8(__a)
                            } as i32)
                            {
                                0i32 | 1i32 | 3i32 => {
                                    {
                                        let __t26 =
                                            this.wrapping_add(off!(classPAUSE_MENU, mSub_rno0));
                                        {
                                            let __a = __t26;
                                            let __v =
                                                ((m.r_u8(__t26) as i32).wrapping_add(1i32) as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                    m.w_u8(
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)),
                                        0u8,
                                    );
                                }
                                _ => {
                                    {
                                        let __t27: u32 = 0x4000400u32;
                                        let __t28: u32 = (this as u32);
                                        let __t29: u32 = 0x0u32;
                                        let __t30: u32 = 0u32;
                                        let __t31: i8 = 0i8;
                                        let __t32: u8 = 0u8;
                                        {
                                            let _ = m.call(
                                                0x22ba60,
                                                &[
                                                    rt::sx(__t27),
                                                    rt::sx(__t28),
                                                    rt::sx(__t29),
                                                    rt::sx(__t30),
                                                    __t31 as i64 as u64,
                                                    __t32 as u64,
                                                ],
                                                &[],
                                            );
                                        }
                                    };
                                    let _ = {
                                        let __t33: u32 = 0x503b40u32;
                                        let __t34: u16 = 10u16;
                                        let __t35: u32 = 0u32;
                                        let __t36: u32 = 0u32;
                                        let __t37: u8 = 255u8;
                                        let __t38: u32 = 0xfffffdu32;
                                        (m.call(
                                            0x21e780,
                                            &[
                                                rt::sx(__t33),
                                                __t34 as u64,
                                                rt::sx(__t35),
                                                rt::sx(__t36),
                                                __t37 as u64,
                                                rt::sx(__t38),
                                            ],
                                            &[],
                                        )
                                        .0 as i32)
                                    };
                                    {
                                        let __t39 =
                                            this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                        {
                                            let __a = __t39;
                                            let __v =
                                                ((m.r_u8(__t39) as i32).wrapping_add(1i32) as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    1i32 => {
                        if ({
                            let __t40: u32 = 0x503b40u32;
                            (m.call(0x21e8e0, &[rt::sx(__t40)], &[]).0 as u32)
                        } != 0)
                        {
                            break 's1;
                        }
                        {
                            let __t41 = this.wrapping_add(off!(classPAUSE_MENU, mSub_rno0));
                            {
                                let __a = __t41;
                                let __v = ((m.r_u8(__t41) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)), 0u8);
                    }
                    _ => {}
                }
            }
            2i32 => {
                's1: {
                    match ({
                        let __a = ((m.r_u32(this.wrapping_add(off!(classPAUSE_MENU, mpMenu_tbl))))
                            .wrapping_add(
                                (m.r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSelect_no)))
                                    as u32)
                                    .wrapping_mul(4),
                            ))
                        .wrapping_add(off!(_PAUSE_MENU_TBL, menu_id));
                        m.r_i8(__a)
                    } as i32)
                    {
                        0i32 => 's2: {
                            let __entry: usize = match (m
                                .r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)))
                                as i32)
                            {
                                0i32 => 0,
                                1i32 => 1,
                                _ => 2,
                            };
                            if __entry <= 0 {
                                {
                                    let __t42 = this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                    {
                                        let __a = __t42;
                                        let __v = ((m.r_u8(__t42) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                {
                                    let __t43: u32 = 0x8000400u32;
                                    let __t44: u32 = (this as u32);
                                    let __t45: u32 = 0x0u32;
                                    let __t46: u32 = 0u32;
                                    let __t47: i8 = 0i8;
                                    let __t48: u8 = 0u8;
                                    {
                                        let _ = m.call(
                                            0x22ba60,
                                            &[
                                                rt::sx(__t43),
                                                rt::sx(__t44),
                                                rt::sx(__t45),
                                                rt::sx(__t46),
                                                __t47 as i64 as u64,
                                                __t48 as u64,
                                            ],
                                            &[],
                                        );
                                    }
                                };
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 1u8);
                            }
                            if __entry <= 1 {
                                {
                                    let __t49 =
                                        this.wrapping_add(off!(classPAUSE_MENU, mMenu_pos_d));
                                    {
                                        let __a = __t49;
                                        let __v = ((m.r_i8(__t49) as i32).wrapping_add(1i32) as i8);
                                        m.w_i8(__a, __v);
                                    }
                                }
                                if ((m.r_i8(this.wrapping_add(off!(classPAUSE_MENU, mMenu_pos_d)))
                                    as i32)
                                    < 4i32)
                                {
                                    break 's2;
                                }
                                {
                                    let __t50 = this.wrapping_add(off!(classPAUSE_MENU, mSub_rno0));
                                    {
                                        let __a = __t50;
                                        let __v = ((m.r_u8(__t50) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)), 0u8);
                                m.w_i8(this.wrapping_add(off!(classPAUSE_MENU, mMenu_pos_d)), 4i8);
                                ret = (-1i32);
                                break 's2;
                            }
                        }
                        4i32 => 's2: {
                            match (m.r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)))
                                as i32)
                            {
                                0i32 => {
                                    {
                                        let __t51 =
                                            this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                        {
                                            let __a = __t51;
                                            let __v =
                                                ((m.r_u8(__t51) as i32).wrapping_add(1i32) as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                    m.w_u8(
                                        this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)),
                                        0u8,
                                    );
                                    let _ = {
                                        let __t52: u32 = 0x503b40u32;
                                        let __t53: u16 = 10u16;
                                        let __t54: u32 = 0u32;
                                        let __t55: u32 = 0u32;
                                        let __t56: u8 = 255u8;
                                        let __t57: u32 = 0xfffffdu32;
                                        (m.call(
                                            0x21e680,
                                            &[
                                                rt::sx(__t52),
                                                __t53 as u64,
                                                rt::sx(__t54),
                                                rt::sx(__t55),
                                                __t56 as u64,
                                                rt::sx(__t57),
                                            ],
                                            &[],
                                        )
                                        .0 as i32)
                                    };
                                    if ({
                                        let __t58: u32 = 0x4bd720u32;
                                        let __t59: u32 = 1u32;
                                        (m.call(0x12e0e0, &[rt::sx(__t58), rt::sx(__t59)], &[]).0
                                            as u32)
                                    } != 0)
                                    {
                                        {
                                            let __t60: u32 = 0x4bd720u32;
                                            let __t61: u32 = 1u32;
                                            {
                                                let _ = m.call(
                                                    0x12e110,
                                                    &[rt::sx(__t60), rt::sx(__t61)],
                                                    &[],
                                                );
                                            }
                                        };
                                    }
                                    {
                                        let __t62: u32 = 0x55e800u32;
                                        {
                                            let _ = m.call(0x350d40, &[rt::sx(__t62)], &[]);
                                        }
                                    };
                                    let _ = {
                                        let __t63: u32 = 0x55e800u32;
                                        (m.call(0x350c00, &[rt::sx(__t63)], &[]).0 as i32)
                                    };
                                }
                                1i32 => {
                                    m.w_u8(
                                        this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)),
                                        2u8,
                                    );
                                    if !({
                                        let __t64: u32 = 0x55e800u32;
                                        (m.call(0x350b40, &[rt::sx(__t64)], &[]).0 as i32)
                                    } != 0)
                                    {
                                        break 's2;
                                    }
                                    m.w_u8(0x4ea14bu32, 1u8);
                                    {
                                        let __t65 =
                                            this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                        {
                                            let __a = __t65;
                                            let __v =
                                                ((m.r_u8(__t65) as i32).wrapping_add(1i32) as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                    let _ = {
                                        let __t66: u32 = 0x503b40u32;
                                        let __t67: u16 = 10u16;
                                        let __t68: u32 = 0u32;
                                        let __t69: u32 = 0u32;
                                        let __t70: u8 = 255u8;
                                        let __t71: u32 = 0xfffffdu32;
                                        (m.call(
                                            0x21e780,
                                            &[
                                                rt::sx(__t66),
                                                __t67 as u64,
                                                rt::sx(__t68),
                                                rt::sx(__t69),
                                                __t70 as u64,
                                                rt::sx(__t71),
                                            ],
                                            &[],
                                        )
                                        .0 as i32)
                                    };
                                    let _ = {
                                        let __t72: u32 = 0x55e800u32;
                                        (m.call(0x350b30, &[rt::sx(__t72)], &[]).0 as i32)
                                    };
                                }
                                2i32 => {
                                    m.w_u8(
                                        this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)),
                                        0u8,
                                    );
                                    if ({
                                        let __t73: u32 = 0x503b40u32;
                                        (m.call(0x21e8e0, &[rt::sx(__t73)], &[]).0 as u32)
                                    } != 0)
                                    {
                                        break 's2;
                                    }
                                    {
                                        let __t74 =
                                            this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                        {
                                            let __a = __t74;
                                            let __v =
                                                ((m.r_u8(__t74) as i32).wrapping_add(1i32) as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                    m.w_u8(
                                        this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)),
                                        1u8,
                                    );
                                    m.w_u8(0x4ea14bu32, 0u8);
                                    let _ = {
                                        let __t75: u32 = 0x503b40u32;
                                        let __t76: u16 = 10u16;
                                        let __t77: u32 = 0u32;
                                        let __t78: u32 = 0u32;
                                        let __t79: u8 = 255u8;
                                        let __t80: u32 = 0xfffffdu32;
                                        (m.call(
                                            0x21e680,
                                            &[
                                                rt::sx(__t75),
                                                __t76 as u64,
                                                rt::sx(__t77),
                                                rt::sx(__t78),
                                                __t79 as u64,
                                                rt::sx(__t80),
                                            ],
                                            &[],
                                        )
                                        .0 as i32)
                                    };
                                    if ({
                                        let __t81: u32 = 0x4bd720u32;
                                        let __t82: u32 = 1u32;
                                        (m.call(0x12e0e0, &[rt::sx(__t81), rt::sx(__t82)], &[]).0
                                            as u32)
                                    } != 0)
                                    {
                                        {
                                            let __t83: u32 = 0x4bd720u32;
                                            let __t84: u32 = 1u32;
                                            {
                                                let _ = m.call(
                                                    0x12e0f0,
                                                    &[rt::sx(__t83), rt::sx(__t84)],
                                                    &[],
                                                );
                                            }
                                        };
                                    }
                                }
                                3i32 => {
                                    if ({
                                        let __t85: u32 = 0x503b40u32;
                                        (m.call(0x21e8e0, &[rt::sx(__t85)], &[]).0 as u32)
                                    } != 0)
                                    {
                                        break 's2;
                                    }
                                    m.w_u8(
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno0)),
                                        1u8,
                                    );
                                    m.w_u8(
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)),
                                        0u8,
                                    );
                                }
                                _ => {}
                            }
                        }
                        1i32 => {
                            m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 1u8);
                            's2: {
                                match (m.r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)))
                                    as i32)
                                {
                                    0i32 => {
                                        m.w_u8(
                                            this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)),
                                            1u8,
                                        );
                                        {
                                            let __t86: u32 = 0x4000400u32;
                                            let __t87: u32 = (this as u32);
                                            let __t88: u32 = 0x0u32;
                                            let __t89: u32 = 0u32;
                                            let __t90: i8 = 0i8;
                                            let __t91: u8 = 0u8;
                                            {
                                                let _ = m.call(
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t86),
                                                        rt::sx(__t87),
                                                        rt::sx(__t88),
                                                        rt::sx(__t89),
                                                        __t90 as i64 as u64,
                                                        __t91 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                        {
                                            let __t92 =
                                                this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                            {
                                                let __a = __t92;
                                                let __v = ((m.r_u8(__t92) as i32).wrapping_add(1i32)
                                                    as u8);
                                                m.w_u8(__a, __v);
                                            }
                                        }
                                        's3: {
                                            match (m.r_u8(0x4be318u32) as i32) {
                                                0i32 => {
                                                    if ((main_349390__area_type_get(m) as i32)
                                                        == 0i32)
                                                    {
                                                        {
                                                            let __t93: u32 = 0x4f0830u32;
                                                            let __t94: u16 = 0x32fu16;
                                                            let __t95: u8 =
                                                                ((if (m.r_u8(0x55140fu32) != 0) {
                                                                    3i32
                                                                } else {
                                                                    0i32
                                                                })
                                                                    as u8);
                                                            let __t96: u32 = 0u32;
                                                            {
                                                                let _ = m.call(
                                                                    0x218760,
                                                                    &[
                                                                        rt::sx(__t93),
                                                                        __t94 as u64,
                                                                        __t95 as u64,
                                                                        rt::sx(__t96),
                                                                    ],
                                                                    &[],
                                                                );
                                                            }
                                                        };
                                                    } else {
                                                        {
                                                            let __t97: u32 = 0x4f0830u32;
                                                            let __t98: u16 = 0x33cu16;
                                                            let __t99: u8 =
                                                                ((if (m.r_u8(0x55140fu32) != 0) {
                                                                    3i32
                                                                } else {
                                                                    0i32
                                                                })
                                                                    as u8);
                                                            let __t100: u32 = 0u32;
                                                            {
                                                                let _ = m.call(
                                                                    0x218760,
                                                                    &[
                                                                        rt::sx(__t97),
                                                                        __t98 as u64,
                                                                        __t99 as u64,
                                                                        rt::sx(__t100),
                                                                    ],
                                                                    &[],
                                                                );
                                                            }
                                                        };
                                                    }
                                                }
                                                6i32 => {
                                                    {
                                                        let __t101: u32 = 0x4f0830u32;
                                                        let __t102: u16 = 0x339u16;
                                                        let __t103: u8 =
                                                            ((if (m.r_u8(0x55140fu32) != 0) {
                                                                3i32
                                                            } else {
                                                                0i32
                                                            })
                                                                as u8);
                                                        let __t104: u32 = 0u32;
                                                        {
                                                            let _ = m.call(
                                                                0x218760,
                                                                &[
                                                                    rt::sx(__t101),
                                                                    __t102 as u64,
                                                                    __t103 as u64,
                                                                    rt::sx(__t104),
                                                                ],
                                                                &[],
                                                            );
                                                        }
                                                    };
                                                }
                                                _ => {
                                                    {
                                                        let __t105: u32 = 0x4f0830u32;
                                                        let __t106: u16 = 0x333u16;
                                                        let __t107: u8 =
                                                            ((if (m.r_u8(0x55140fu32) != 0) {
                                                                3i32
                                                            } else {
                                                                0i32
                                                            })
                                                                as u8);
                                                        let __t108: u32 = 0u32;
                                                        {
                                                            let _ = m.call(
                                                                0x218760,
                                                                &[
                                                                    rt::sx(__t105),
                                                                    __t106 as u64,
                                                                    __t107 as u64,
                                                                    rt::sx(__t108),
                                                                ],
                                                                &[],
                                                            );
                                                        }
                                                    };
                                                }
                                            }
                                        }
                                    }
                                    1i32 => {
                                        if ((m.r_i16(0x4f573eu32) as i32) == 7i32) {
                                            {
                                                let _ = m.call(0x229d50, &[], &[]);
                                            };
                                            if ((m.r_u32(0x4ea16cu32) & 0x800u32) != 0) {
                                                break 's2;
                                            }
                                            {
                                                let __t109 = this
                                                    .wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                                {
                                                    let __a = __t109;
                                                    let __v = ((m.r_u8(__t109) as i32)
                                                        .wrapping_add(1i32)
                                                        as u8);
                                                    m.w_u8(__a, __v);
                                                }
                                            }
                                            m.w_u8(0x4be2fau32, 1u8);
                                            {
                                                let __a = 0x4ea16cu32;
                                                let __v = (m.r_u32(0x4ea16cu32) | 0x800u32);
                                                m.w_u32(__a, __v);
                                            }
                                            's3: {
                                                match (m.r_u8(0x4be318u32) as i32) {
                                                    1i32 => {
                                                        m.w_u8(0x4be2f8u32, 13u8);
                                                        m.w_u8(0x4be2f9u32, 2u8);
                                                    }
                                                    2i32 => {
                                                        m.w_u8(0x4be2f8u32, 13u8);
                                                        m.w_u8(0x4be2f9u32, 3u8);
                                                    }
                                                    3i32 => {
                                                        m.w_u8(0x4be2f8u32, 13u8);
                                                        m.w_u8(0x4be2f9u32, 4u8);
                                                    }
                                                    4i32 => {
                                                        m.w_u8(0x4be2f8u32, 13u8);
                                                        m.w_u8(0x4be2f9u32, 5u8);
                                                    }
                                                    5i32 => {
                                                        m.w_u8(0x4be2f8u32, 13u8);
                                                        m.w_u8(0x4be2f9u32, 6u8);
                                                    }
                                                    6i32 => {
                                                        m.w_u8(0x4be2f8u32, 9u8);
                                                    }
                                                    _ => {
                                                        m.w_u8(0x4be2f8u32, 0u8);
                                                        {
                                                            let __a = 0x551413u32;
                                                            let __v = (((m.r_u8(0x551413u32)
                                                                as i32)
                                                                & 209i32)
                                                                as u8);
                                                            m.w_u8(__a, __v);
                                                        }
                                                    }
                                                }
                                            }
                                            ret = (-1i32);
                                        } else {
                                            if ((m.r_i16(0x4f573eu32) as i32) == 8i32) {
                                                m.w_u8(
                                                    this.wrapping_add(off!(
                                                        classPAUSE_MENU,
                                                        mSub_rno0
                                                    )),
                                                    1u8,
                                                );
                                                m.w_u8(
                                                    this.wrapping_add(off!(
                                                        classPAUSE_MENU,
                                                        mSub_rno1
                                                    )),
                                                    0u8,
                                                );
                                            }
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        3i32 => {
                            m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 1u8);
                            's2: {
                                match (m.r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)))
                                    as i32)
                                {
                                    0i32 => {
                                        m.w_u8(
                                            this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)),
                                            1u8,
                                        );
                                        {
                                            let __t110: u32 = 0x4000400u32;
                                            let __t111: u32 = (this as u32);
                                            let __t112: u32 = 0x0u32;
                                            let __t113: u32 = 0u32;
                                            let __t114: i8 = 0i8;
                                            let __t115: u8 = 0u8;
                                            {
                                                let _ = m.call(
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t110),
                                                        rt::sx(__t111),
                                                        rt::sx(__t112),
                                                        rt::sx(__t113),
                                                        __t114 as i64 as u64,
                                                        __t115 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                        {
                                            let __t116 =
                                                this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                            {
                                                let __a = __t116;
                                                let __v = ((m.r_u8(__t116) as i32)
                                                    .wrapping_add(1i32)
                                                    as u8);
                                                m.w_u8(__a, __v);
                                            }
                                        }
                                        m.w_u8(
                                            this.wrapping_add(off!(classPAUSE_MENU, mSub_rno2)),
                                            0u8,
                                        );
                                        's3: {
                                            match (m.r_u8(0x4be318u32) as i32) {
                                                0i32 | 6i32 => {
                                                    if ((main_349390__area_type_get(m) as i32)
                                                        == 0i32)
                                                    {
                                                        {
                                                            let __t117: u32 = 0x4f0830u32;
                                                            let __t118: u16 = 0x330u16;
                                                            let __t119: u8 =
                                                                ((if (m.r_u8(0x55140fu32) != 0) {
                                                                    3i32
                                                                } else {
                                                                    0i32
                                                                })
                                                                    as u8);
                                                            let __t120: u32 = 0u32;
                                                            {
                                                                let _ = m.call(
                                                                    0x218760,
                                                                    &[
                                                                        rt::sx(__t117),
                                                                        __t118 as u64,
                                                                        __t119 as u64,
                                                                        rt::sx(__t120),
                                                                    ],
                                                                    &[],
                                                                );
                                                            }
                                                        };
                                                    } else {
                                                        {
                                                            let __t121: u32 = 0x4f0830u32;
                                                            let __t122: u16 = 0x331u16;
                                                            let __t123: u8 =
                                                                ((if (m.r_u8(0x55140fu32) != 0) {
                                                                    3i32
                                                                } else {
                                                                    0i32
                                                                })
                                                                    as u8);
                                                            let __t124: u32 = 0u32;
                                                            {
                                                                let _ = m.call(
                                                                    0x218760,
                                                                    &[
                                                                        rt::sx(__t121),
                                                                        __t122 as u64,
                                                                        __t123 as u64,
                                                                        rt::sx(__t124),
                                                                    ],
                                                                    &[],
                                                                );
                                                            }
                                                        };
                                                    }
                                                }
                                                _ => {
                                                    {
                                                        let __t125: u32 = 0x4f0830u32;
                                                        let __t126: u16 = 0x332u16;
                                                        let __t127: u8 =
                                                            ((if (m.r_u8(0x55140fu32) != 0) {
                                                                3i32
                                                            } else {
                                                                0i32
                                                            })
                                                                as u8);
                                                        let __t128: u32 = 0u32;
                                                        {
                                                            let _ = m.call(
                                                                0x218760,
                                                                &[
                                                                    rt::sx(__t125),
                                                                    __t126 as u64,
                                                                    __t127 as u64,
                                                                    rt::sx(__t128),
                                                                ],
                                                                &[],
                                                            );
                                                        }
                                                    };
                                                }
                                            }
                                        }
                                    }
                                    1i32 => {
                                        if ((m.r_i16(0x4f573eu32) as i32) == 7i32) {
                                            {
                                                let _ = m.call(0x229d50, &[], &[]);
                                            };
                                            if ((m.r_u32(0x4ea16cu32) & 0x800u32) != 0) {
                                                break 's2;
                                            }
                                            {
                                                let __t129 = this
                                                    .wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                                {
                                                    let __a = __t129;
                                                    let __v = ((m.r_u8(__t129) as i32)
                                                        .wrapping_add(1i32)
                                                        as u8);
                                                    m.w_u8(__a, __v);
                                                }
                                            }
                                            m.w_u8(
                                                this.wrapping_add(off!(classPAUSE_MENU, mSub_rno2)),
                                                0u8,
                                            );
                                            m.w_i16(
                                                this.wrapping_add(off!(classPAUSE_MENU, mTimer)),
                                                90i16,
                                            );
                                            {
                                                let __t130: u32 = 0x555680u32;
                                                let __t131: i32 = 1i32;
                                                let __t132: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
                                                {
                                                    let _ = m.call(
                                                        0x2f76f0,
                                                        &[rt::sx(__t130), __t131 as i64 as u64],
                                                        &[__t132],
                                                    );
                                                }
                                            };
                                            if (m.r_u8(this.wrapping_add(off!(
                                                classPAUSE_MENU,
                                                mSalvo_disp_flag
                                            ))) != 0)
                                            {
                                                {
                                                    let __a = 0x552230u32;
                                                    let __v = (m.r_u32(0x552230u32) | 0x2000000u32);
                                                    m.w_u32(__a, __v);
                                                }
                                            } else {
                                                {
                                                    let __a = 0x552230u32;
                                                    let __v =
                                                        (m.r_u32(0x552230u32) & 0xfdffffffu32);
                                                    m.w_u32(__a, __v);
                                                }
                                            }
                                            if (m.r_u8(this.wrapping_add(off!(
                                                classPAUSE_MENU,
                                                mCockpit_disp_flag
                                            ))) != 0)
                                            {
                                                {
                                                    let __a = 0x4ea16cu32;
                                                    let __v = (m.r_u32(0x4ea16cu32) | 0x4000u32);
                                                    m.w_u32(__a, __v);
                                                }
                                            } else {
                                                {
                                                    let __a = 0x4ea16cu32;
                                                    let __v =
                                                        (m.r_u32(0x4ea16cu32) & 0xffffbfffu32);
                                                    m.w_u32(__a, __v);
                                                }
                                            }
                                        } else {
                                            if ((m.r_i16(0x4f573eu32) as i32) == 8i32) {
                                                m.w_u8(
                                                    this.wrapping_add(off!(
                                                        classPAUSE_MENU,
                                                        mSub_rno0
                                                    )),
                                                    1u8,
                                                );
                                                m.w_u8(
                                                    this.wrapping_add(off!(
                                                        classPAUSE_MENU,
                                                        mSub_rno1
                                                    )),
                                                    0u8,
                                                );
                                            }
                                        }
                                    }
                                    2i32 => {
                                        m.w_u8(
                                            this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)),
                                            0u8,
                                        );
                                        if ({
                                            let __t133: u32 = 0x555680u32;
                                            (m.call(0x2f76a0, &[rt::sx(__t133)], &[]).0 as i32)
                                        } != 0)
                                        {
                                            if (({
                                                let __t134 = this
                                                    .wrapping_add(off!(classPAUSE_MENU, mTimer));
                                                let __t135: i16 = m.r_i16(__t134);
                                                {
                                                    let __a = __t134;
                                                    let __v = ((m.r_i16(__t134) as i32)
                                                        .wrapping_sub(1i32)
                                                        as i16);
                                                    m.w_i16(__a, __v);
                                                }
                                                __t135
                                            }
                                                as i32)
                                                >= 0i32)
                                            {
                                                break 's2;
                                            }
                                        }
                                        {
                                            let __t136: u32 = 0x551c00u32;
                                            let __t137: u8 = m.r_u8(0x4be338u32);
                                            let __t138: u8 = m.r_u8(0x4be33au32);
                                            {
                                                let _ = m.call(
                                                    0x2f2190,
                                                    &[rt::sx(__t136), __t137 as u64, __t138 as u64],
                                                    &[],
                                                );
                                            }
                                        };
                                        m.w_i16(0x552678u32, (-1i16));
                                        m.w_i16(0x55267au32, (-1i16));
                                        if ((m.r_i8(
                                            this.wrapping_add(off!(classPAUSE_MENU, mRestart_type)),
                                        ) as i32)
                                            == 0i32)
                                        {
                                            {
                                                let __t139: u32 = 0x5542c0u32;
                                                {
                                                    let _ =
                                                        m.call(0x2f1a10, &[rt::sx(__t139)], &[]);
                                                }
                                            };
                                            {
                                                let __a = 0x4be2e4u32;
                                                let __v = {
                                                    let __t140: u32 = 0x551c00u32;
                                                    let __t141: u16 = m.r_u16(0x4be2eau32);
                                                    (m.call(
                                                        0x2f2490,
                                                        &[rt::sx(__t140), __t141 as u64],
                                                        &[],
                                                    )
                                                    .0
                                                        as i16)
                                                };
                                                m.w_i16(__a, __v);
                                            }
                                            {
                                                let __t142: u32 = 0x4e7ce0u32;
                                                {
                                                    let _ =
                                                        m.call(0x1d7010, &[rt::sx(__t142)], &[]);
                                                }
                                            };
                                            {
                                                let __t143: u32 = 0x5558d0u32;
                                                {
                                                    let _ =
                                                        m.call(0x308930, &[rt::sx(__t143)], &[]);
                                                }
                                            };
                                            {
                                                let __t144: u32 = 0x526f50u32;
                                                {
                                                    let _ =
                                                        m.call(0x297b40, &[rt::sx(__t144)], &[]);
                                                }
                                            };
                                            if ((m.r_u8(0x4be318u32) as i32) == 1i32) {
                                                m.w_i16(0x4be31au32, 0i16);
                                            }
                                            {
                                                let __a = 0x4ea16cu32;
                                                let __v = (m.r_u32(0x4ea16cu32) | 0x1000000u32);
                                                m.w_u32(__a, __v);
                                            }
                                        } else {
                                            m.w_u8(0x4be2fau32, 0u8);
                                            {
                                                let __a = 0x4ea16cu32;
                                                let __v = (m.r_u32(0x4ea16cu32) | 0x800u32);
                                                m.w_u32(__a, __v);
                                            }
                                            m.w_u8(0x4be2f8u32, 8u8);
                                        }
                                        ret = (-1i32);
                                    }
                                    _ => {}
                                }
                            }
                        }
                        8i32 => 's2: {
                            let __entry: usize = match (m
                                .r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)))
                                as i32)
                            {
                                0i32 => 0,
                                1i32 => 1,
                                2i32 => 2,
                                3i32 => 3,
                                _ => 4,
                            };
                            if __entry <= 0 {
                                {
                                    let __t145 =
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                    {
                                        let __a = __t145;
                                        let __v =
                                            ((m.r_u8(__t145) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 2u8);
                                let _ = {
                                    let __t146: u32 = 0x503b40u32;
                                    let __t147: u16 = 10u16;
                                    let __t148: u32 = 0u32;
                                    let __t149: u32 = 0u32;
                                    let __t150: u8 = 255u8;
                                    let __t151: u32 = 0xfffffdu32;
                                    (m.call(
                                        0x21e680,
                                        &[
                                            rt::sx(__t146),
                                            __t147 as u64,
                                            rt::sx(__t148),
                                            rt::sx(__t149),
                                            __t150 as u64,
                                            rt::sx(__t151),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                                if ({
                                    let __t152: u32 = 0x4bd720u32;
                                    let __t153: u32 = 1u32;
                                    (m.call(0x12e0e0, &[rt::sx(__t152), rt::sx(__t153)], &[]).0
                                        as u32)
                                } != 0)
                                {
                                    {
                                        let __t154: u32 = 0x4bd720u32;
                                        let __t155: u32 = 1u32;
                                        {
                                            let _ = m.call(
                                                0x12e110,
                                                &[rt::sx(__t154), rt::sx(__t155)],
                                                &[],
                                            );
                                        }
                                    };
                                }
                                {
                                    let __t156: u32 = 0x555870u32;
                                    {
                                        let _ = m.call(0x2ff5e0, &[rt::sx(__t156)], &[]);
                                    }
                                };
                                break 's2;
                            }
                            if __entry <= 1 {
                                {
                                    let __t157 =
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                    {
                                        let __a = __t157;
                                        let __v =
                                            ((m.r_u8(__t157) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                            }
                            if __entry <= 2 {
                                if !({
                                    let __t158: u32 = 0x555870u32;
                                    (m.call(0x2ff530, &[rt::sx(__t158)], &[]).0 as i32)
                                } != 0)
                                {
                                    break 's2;
                                }
                                {
                                    let __t159 =
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                    {
                                        let __a = __t159;
                                        let __v =
                                            ((m.r_u8(__t159) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                {
                                    let __t160: u32 = 0x555870u32;
                                    {
                                        let _ = m.call(0x2ff360, &[rt::sx(__t160)], &[]);
                                    }
                                };
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 1u8);
                                let _ = {
                                    let __t161: u32 = 0x503b40u32;
                                    let __t162: u16 = 10u16;
                                    let __t163: u32 = 0u32;
                                    let __t164: u32 = 0u32;
                                    let __t165: u8 = 255u8;
                                    let __t166: u32 = 0xfffffdu32;
                                    (m.call(
                                        0x21e680,
                                        &[
                                            rt::sx(__t161),
                                            __t162 as u64,
                                            rt::sx(__t163),
                                            rt::sx(__t164),
                                            __t165 as u64,
                                            rt::sx(__t166),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                                if ({
                                    let __t167: u32 = 0x4bd720u32;
                                    let __t168: u32 = 1u32;
                                    (m.call(0x12e0e0, &[rt::sx(__t167), rt::sx(__t168)], &[]).0
                                        as u32)
                                } != 0)
                                {
                                    {
                                        let __t169: u32 = 0x4bd720u32;
                                        let __t170: u32 = 1u32;
                                        {
                                            let _ = m.call(
                                                0x12e0f0,
                                                &[rt::sx(__t169), rt::sx(__t170)],
                                                &[],
                                            );
                                        }
                                    };
                                }
                                break 's2;
                            }
                            if __entry <= 3 {
                                if ({
                                    let __t171: u32 = 0x503b40u32;
                                    (m.call(0x21e8e0, &[rt::sx(__t171)], &[]).0 as u32)
                                } != 0)
                                {
                                    break 's2;
                                }
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno0)), 1u8);
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)), 0u8);
                                break 's2;
                            }
                        }
                        6i32 => 's2: {
                            match (m.r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)))
                                as i32)
                            {
                                0i32 => {
                                    {
                                        let __t172 =
                                            this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                        {
                                            let __a = __t172;
                                            let __v =
                                                ((m.r_u8(__t172) as i32).wrapping_add(1i32) as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                    m.w_u8(
                                        this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)),
                                        2u8,
                                    );
                                    let _ = {
                                        let __t173: u32 = 0x503b40u32;
                                        let __t174: u16 = 10u16;
                                        let __t175: u32 = 0u32;
                                        let __t176: u32 = 0u32;
                                        let __t177: u8 = 255u8;
                                        let __t178: u32 = 0xfffffdu32;
                                        (m.call(
                                            0x21e680,
                                            &[
                                                rt::sx(__t173),
                                                __t174 as u64,
                                                rt::sx(__t175),
                                                rt::sx(__t176),
                                                __t177 as u64,
                                                rt::sx(__t178),
                                            ],
                                            &[],
                                        )
                                        .0 as i32)
                                    };
                                    if ({
                                        let __t179: u32 = 0x4bd720u32;
                                        let __t180: u32 = 1u32;
                                        (m.call(0x12e0e0, &[rt::sx(__t179), rt::sx(__t180)], &[]).0
                                            as u32)
                                    } != 0)
                                    {
                                        {
                                            let __t181: u32 = 0x4bd720u32;
                                            let __t182: u32 = 1u32;
                                            {
                                                let _ = m.call(
                                                    0x12e110,
                                                    &[rt::sx(__t181), rt::sx(__t182)],
                                                    &[],
                                                );
                                            }
                                        };
                                    }
                                    {
                                        let __t183: u32 = 0x555810u32;
                                        let __t184: i32 = (-1i32);
                                        {
                                            let _ = m.call(
                                                0x2fda40,
                                                &[rt::sx(__t183), __t184 as i64 as u64],
                                                &[],
                                            );
                                        }
                                    };
                                    {
                                        let __t185: u32 = 0x555810u32;
                                        {
                                            let _ = m.call(0x2fd770, &[rt::sx(__t185)], &[]);
                                        }
                                    };
                                }
                                1i32 => {
                                    let _ = {
                                        let __t186: u32 = 0x555810u32;
                                        (m.call(0x2fd610, &[rt::sx(__t186)], &[]).0 as i32)
                                    };
                                    if ({
                                        let __t187: u32 = 0x503b40u32;
                                        (m.call(0x21e8e0, &[rt::sx(__t187)], &[]).0 as u32)
                                    } != 0)
                                    {
                                        break 's2;
                                    }
                                    {
                                        let __t188 =
                                            this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                        {
                                            let __a = __t188;
                                            let __v =
                                                ((m.r_u8(__t188) as i32).wrapping_add(1i32) as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                }
                                2i32 => {
                                    if !({
                                        let __t189: u32 = 0x555810u32;
                                        (m.call(0x2fd610, &[rt::sx(__t189)], &[]).0 as i32)
                                    } != 0)
                                    {
                                        break 's2;
                                    }
                                    {
                                        let __t190 =
                                            this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                        {
                                            let __a = __t190;
                                            let __v =
                                                ((m.r_u8(__t190) as i32).wrapping_add(1i32) as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                    let _ = {
                                        let __t191: u32 = 0x503b40u32;
                                        let __t192: u16 = 10u16;
                                        let __t193: u32 = 0u32;
                                        let __t194: u32 = 0u32;
                                        let __t195: u8 = 255u8;
                                        let __t196: u32 = 0xfffffdu32;
                                        (m.call(
                                            0x21e780,
                                            &[
                                                rt::sx(__t191),
                                                __t192 as u64,
                                                rt::sx(__t193),
                                                rt::sx(__t194),
                                                __t195 as u64,
                                                rt::sx(__t196),
                                            ],
                                            &[],
                                        )
                                        .0 as i32)
                                    };
                                }
                                3i32 => {
                                    if ({
                                        let __t197: u32 = 0x503b40u32;
                                        (m.call(0x21e8e0, &[rt::sx(__t197)], &[]).0 as u32)
                                    } != 0)
                                    {
                                        break 's2;
                                    }
                                    {
                                        let __t198 =
                                            this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                        {
                                            let __a = __t198;
                                            let __v =
                                                ((m.r_u8(__t198) as i32).wrapping_add(1i32) as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                    m.w_u8(
                                        this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)),
                                        1u8,
                                    );
                                    if ({
                                        let __t199: u32 = 0x4bd720u32;
                                        let __t200: u32 = 1u32;
                                        (m.call(0x12e0e0, &[rt::sx(__t199), rt::sx(__t200)], &[]).0
                                            as u32)
                                    } != 0)
                                    {
                                        {
                                            let __t201: u32 = 0x4bd720u32;
                                            let __t202: u32 = 1u32;
                                            {
                                                let _ = m.call(
                                                    0x12e0f0,
                                                    &[rt::sx(__t201), rt::sx(__t202)],
                                                    &[],
                                                );
                                            }
                                        };
                                    }
                                }
                                4i32 => {
                                    m.w_u8(
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno0)),
                                        1u8,
                                    );
                                    m.w_u8(
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)),
                                        0u8,
                                    );
                                    {
                                        let __t203: u32 = 0x555810u32;
                                        {
                                            let _ = m.call(0x2fd500, &[rt::sx(__t203)], &[]);
                                        }
                                    };
                                    {
                                        let __a = 0x4ea168u32;
                                        let __v = (m.r_u32(0x4ea168u32) & 0xfffeffffu32);
                                        m.w_u32(__a, __v);
                                    }
                                    {
                                        let __t204: u32 = 0x4ecd50u32;
                                        let __t205: u32 = 8u32;
                                        {
                                            let _ = m.call(
                                                0x12feb0,
                                                &[rt::sx(__t204), rt::sx(__t205)],
                                                &[],
                                            );
                                        }
                                    };
                                    {
                                        let __t206: u32 = 0x4ecd50u32;
                                        let __t207: u32 = 8u32;
                                        {
                                            let _ = m.call(
                                                0x12ffa0,
                                                &[rt::sx(__t206), rt::sx(__t207)],
                                                &[],
                                            );
                                        }
                                    };
                                    let _ = {
                                        let __t208: u32 = 0x4bf9c0u32;
                                        let __t209: u32 = m.r_u32(0x5510f4u32);
                                        let __t210: u8 = 2u8;
                                        let __t211: u8 = 0u8;
                                        (m.call(
                                            0x13ba00,
                                            &[
                                                rt::sx(__t208),
                                                rt::sx(__t209),
                                                __t210 as u64,
                                                __t211 as u64,
                                            ],
                                            &[],
                                        )
                                        .0 as i32)
                                    };
                                    pTex = {
                                        let __t212: u32 = 0x4ecd50u32;
                                        let __t213: u8 = 8u8;
                                        let __t214: u32 = 0x223u32;
                                        (m.call(
                                            0x12f0a0,
                                            &[rt::sx(__t212), __t213 as u64, rt::sx(__t214)],
                                            &[],
                                        )
                                        .0 as u32)
                                    };
                                    if (pTex != 0) {
                                        let _ = {
                                            let __t215: u32 = 0x550148u32;
                                            let __t216: u32 = pTex;
                                            (m.call(
                                                0x335950,
                                                &[rt::sx(__t215), rt::sx(__t216)],
                                                &[],
                                            )
                                            .0 as i32)
                                        };
                                    }
                                    let _ = {
                                        let __t217: u32 = 0x503b40u32;
                                        let __t218: u16 = 10u16;
                                        let __t219: u32 = 0u32;
                                        let __t220: u32 = 0u32;
                                        let __t221: u8 = 255u8;
                                        let __t222: u32 = 0xfffffdu32;
                                        (m.call(
                                            0x21e680,
                                            &[
                                                rt::sx(__t217),
                                                __t218 as u64,
                                                rt::sx(__t219),
                                                rt::sx(__t220),
                                                __t221 as u64,
                                                rt::sx(__t222),
                                            ],
                                            &[],
                                        )
                                        .0 as i32)
                                    };
                                }
                                _ => {}
                            }
                        }
                        7i32 => 's2: {
                            let __entry: usize = match (m
                                .r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)))
                                as i32)
                            {
                                0i32 => 0,
                                1i32 => 1,
                                2i32 => 2,
                                3i32 => 3,
                                4i32 => 4,
                                _ => 5,
                            };
                            if __entry <= 0 {
                                {
                                    let __t223 =
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                    {
                                        let __a = __t223;
                                        let __v =
                                            ((m.r_u8(__t223) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 0u8);
                                {
                                    let __t224: u32 = 0x567860u32;
                                    {
                                        let _ = m.call(0x3e4500, &[rt::sx(__t224)], &[]);
                                    }
                                };
                                {
                                    let __t225: u32 = 0x567860u32;
                                    {
                                        let _ = m.call(0x3e4440, &[rt::sx(__t225)], &[]);
                                    }
                                };
                                {
                                    let __t226: u32 = 0x567860u32;
                                    {
                                        let _ = m.call(0x3e4340, &[rt::sx(__t226)], &[]);
                                    }
                                };
                                break 's2;
                            }
                            if __entry <= 1 {
                                {
                                    let __t227 =
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                    {
                                        let __a = __t227;
                                        let __v =
                                            ((m.r_u8(__t227) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                let _ = {
                                    let __t228: u32 = 0x503b40u32;
                                    let __t229: u16 = 10u16;
                                    let __t230: u32 = 0u32;
                                    let __t231: u32 = 0u32;
                                    let __t232: u8 = 255u8;
                                    let __t233: u32 = 0xfffffdu32;
                                    (m.call(
                                        0x21e680,
                                        &[
                                            rt::sx(__t228),
                                            __t229 as u64,
                                            rt::sx(__t230),
                                            rt::sx(__t231),
                                            __t232 as u64,
                                            rt::sx(__t233),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                                if ({
                                    let __t234: u32 = 0x4bd720u32;
                                    let __t235: u32 = 1u32;
                                    (m.call(0x12e0e0, &[rt::sx(__t234), rt::sx(__t235)], &[]).0
                                        as u32)
                                } != 0)
                                {
                                    {
                                        let __t236: u32 = 0x4bd720u32;
                                        let __t237: u32 = 1u32;
                                        {
                                            let _ = m.call(
                                                0x12e110,
                                                &[rt::sx(__t236), rt::sx(__t237)],
                                                &[],
                                            );
                                        }
                                    };
                                }
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 2u8);
                                break 's2;
                            }
                            if __entry <= 2 {
                                if !({
                                    let __t238: u32 = 0x567860u32;
                                    (m.call(0x3e4290, &[rt::sx(__t238)], &[]).0 as i32)
                                } != 0)
                                {
                                    break 's2;
                                }
                                {
                                    let __t239 =
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                    {
                                        let __a = __t239;
                                        let __v =
                                            ((m.r_u8(__t239) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                m.w_u8(0x4ea14bu32, 1u8);
                                break 's2;
                            }
                            if __entry <= 3 {
                                {
                                    let __t240 =
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                    {
                                        let __a = __t240;
                                        let __v =
                                            ((m.r_u8(__t240) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                {
                                    let __t241: u32 = 0x567860u32;
                                    {
                                        let _ = m.call(0x3e41f0, &[rt::sx(__t241)], &[]);
                                    }
                                };
                                let _ = {
                                    let __t242: u32 = 0x503b40u32;
                                    let __t243: u16 = 10u16;
                                    let __t244: u32 = 0u32;
                                    let __t245: u32 = 0u32;
                                    let __t246: u8 = 255u8;
                                    let __t247: u32 = 0xfffffdu32;
                                    (m.call(
                                        0x21e780,
                                        &[
                                            rt::sx(__t242),
                                            __t243 as u64,
                                            rt::sx(__t244),
                                            rt::sx(__t245),
                                            __t246 as u64,
                                            rt::sx(__t247),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 0u8);
                            }
                            if __entry <= 4 {
                                if ({
                                    let __t248: u32 = 0x503b40u32;
                                    (m.call(0x21e8e0, &[rt::sx(__t248)], &[]).0 as u32)
                                } != 0)
                                {
                                    break 's2;
                                }
                                if ({
                                    let __t249: u32 = 0x4bd720u32;
                                    let __t250: u32 = 1u32;
                                    (m.call(0x12e0e0, &[rt::sx(__t249), rt::sx(__t250)], &[]).0
                                        as u32)
                                } != 0)
                                {
                                    {
                                        let __t251: u32 = 0x4bd720u32;
                                        let __t252: u32 = 1u32;
                                        {
                                            let _ = m.call(
                                                0x12e0f0,
                                                &[rt::sx(__t251), rt::sx(__t252)],
                                                &[],
                                            );
                                        }
                                    };
                                }
                                let _ = {
                                    let __t253: u32 = 0x503b40u32;
                                    let __t254: u16 = 10u16;
                                    let __t255: u32 = 0u32;
                                    let __t256: u32 = 0u32;
                                    let __t257: u8 = 255u8;
                                    let __t258: u32 = 0xfffffdu32;
                                    (m.call(
                                        0x21e680,
                                        &[
                                            rt::sx(__t253),
                                            __t254 as u64,
                                            rt::sx(__t255),
                                            rt::sx(__t256),
                                            __t257 as u64,
                                            rt::sx(__t258),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                                m.w_u8(0x4ea14bu32, 0u8);
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno0)), 1u8);
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)), 0u8);
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 1u8);
                                break 's2;
                            }
                        }
                        2i32 => 's2: {
                            let __entry: usize = match (m
                                .r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)))
                                as i32)
                            {
                                0i32 => 0,
                                1i32 => 1,
                                2i32 => 2,
                                3i32 => 3,
                                4i32 => 4,
                                _ => 5,
                            };
                            if __entry <= 0 {
                                {
                                    let __t259 =
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                    {
                                        let __a = __t259;
                                        let __v =
                                            ((m.r_u8(__t259) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 0u8);
                                {
                                    let __t260: u32 = 0x5557e0u32;
                                    {
                                        let _ = m.call(0x2fc250, &[rt::sx(__t260)], &[]);
                                    }
                                };
                                let _ = {
                                    let __t261: u32 = 0x503b40u32;
                                    let __t262: u16 = 10u16;
                                    let __t263: u32 = 0u32;
                                    let __t264: u32 = 0u32;
                                    let __t265: u8 = 255u8;
                                    let __t266: u32 = 0xfffffdu32;
                                    (m.call(
                                        0x21e680,
                                        &[
                                            rt::sx(__t261),
                                            __t262 as u64,
                                            rt::sx(__t263),
                                            rt::sx(__t264),
                                            __t265 as u64,
                                            rt::sx(__t266),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                                if ({
                                    let __t267: u32 = 0x4bd720u32;
                                    let __t268: u32 = 1u32;
                                    (m.call(0x12e0e0, &[rt::sx(__t267), rt::sx(__t268)], &[]).0
                                        as u32)
                                } != 0)
                                {
                                    {
                                        let __t269: u32 = 0x4bd720u32;
                                        let __t270: u32 = 1u32;
                                        {
                                            let _ = m.call(
                                                0x12e110,
                                                &[rt::sx(__t269), rt::sx(__t270)],
                                                &[],
                                            );
                                        }
                                    };
                                }
                                break 's2;
                            }
                            if __entry <= 1 {
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 2u8);
                                if !({
                                    let __t271: u32 = 0x5557e0u32;
                                    (m.call(0x2fb440, &[rt::sx(__t271)], &[]).0 as i32)
                                } != 0)
                                {
                                    break 's2;
                                }
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)), 4u8);
                                {
                                    let __t272: u32 = 0x5557e0u32;
                                    {
                                        let _ = m.call(0x2fb3e0, &[rt::sx(__t272)], &[]);
                                    }
                                };
                                m.w_u8(0x4ea14bu32, 0u8);
                                let _ = {
                                    let __t273: u32 = 0x503b40u32;
                                    let __t274: u16 = 10u16;
                                    let __t275: u32 = 0u32;
                                    let __t276: u32 = 0u32;
                                    let __t277: u8 = 255u8;
                                    let __t278: u32 = 0xfffffdu32;
                                    (m.call(
                                        0x21e680,
                                        &[
                                            rt::sx(__t273),
                                            __t274 as u64,
                                            rt::sx(__t275),
                                            rt::sx(__t276),
                                            __t277 as u64,
                                            rt::sx(__t278),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 1u8);
                                if ({
                                    let __t279: u32 = 0x4bd720u32;
                                    let __t280: u32 = 1u32;
                                    (m.call(0x12e0e0, &[rt::sx(__t279), rt::sx(__t280)], &[]).0
                                        as u32)
                                } != 0)
                                {
                                    {
                                        let __t281: u32 = 0x4bd720u32;
                                        let __t282: u32 = 1u32;
                                        {
                                            let _ = m.call(
                                                0x12e0f0,
                                                &[rt::sx(__t281), rt::sx(__t282)],
                                                &[],
                                            );
                                        }
                                    };
                                }
                                break 's2;
                            }
                            if __entry <= 2 {
                                {
                                    let __t283 =
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                    {
                                        let __a = __t283;
                                        let __v =
                                            ((m.r_u8(__t283) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 0u8);
                                {
                                    let __t284: u32 = 0x5557e0u32;
                                    {
                                        let _ = m.call(0x2fb3e0, &[rt::sx(__t284)], &[]);
                                    }
                                };
                            }
                            if __entry <= 3 {
                                if ({
                                    let __t285: u32 = 0x503b40u32;
                                    (m.call(0x21e8e0, &[rt::sx(__t285)], &[]).0 as u32)
                                } != 0)
                                {
                                    break 's2;
                                }
                                {
                                    let __t286 =
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                    {
                                        let __a = __t286;
                                        let __v =
                                            ((m.r_u8(__t286) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                m.w_u8(0x4ea14bu32, 0u8);
                                let _ = {
                                    let __t287: u32 = 0x503b40u32;
                                    let __t288: u16 = 10u16;
                                    let __t289: u32 = 0u32;
                                    let __t290: u32 = 0u32;
                                    let __t291: u8 = 255u8;
                                    let __t292: u32 = 0xfffffdu32;
                                    (m.call(
                                        0x21e680,
                                        &[
                                            rt::sx(__t287),
                                            __t288 as u64,
                                            rt::sx(__t289),
                                            rt::sx(__t290),
                                            __t291 as u64,
                                            rt::sx(__t292),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 1u8);
                                if ({
                                    let __t293: u32 = 0x4bd720u32;
                                    let __t294: u32 = 1u32;
                                    (m.call(0x12e0e0, &[rt::sx(__t293), rt::sx(__t294)], &[]).0
                                        as u32)
                                } != 0)
                                {
                                    {
                                        let __t295: u32 = 0x4bd720u32;
                                        let __t296: u32 = 1u32;
                                        {
                                            let _ = m.call(
                                                0x12e0f0,
                                                &[rt::sx(__t295), rt::sx(__t296)],
                                                &[],
                                            );
                                        }
                                    };
                                }
                                break 's2;
                            }
                            if __entry <= 4 {
                                if ({
                                    let __t297: u32 = 0x503b40u32;
                                    (m.call(0x21e8e0, &[rt::sx(__t297)], &[]).0 as u32)
                                } != 0)
                                {
                                    break 's2;
                                }
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno0)), 1u8);
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)), 0u8);
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 1u8);
                                break 's2;
                            }
                        }
                        5i32 => 's2: {
                            let __entry: usize = match (m
                                .r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)))
                                as i32)
                            {
                                0i32 => 0,
                                1i32 => 1,
                                2i32 => 2,
                                3i32 => 3,
                                _ => 4,
                            };
                            if __entry <= 0 {
                                {
                                    let __t298 =
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                    {
                                        let __a = __t298;
                                        let __v =
                                            ((m.r_u8(__t298) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 2u8);
                                let _ = {
                                    let __t299: u32 = 0x503b40u32;
                                    let __t300: u16 = 10u16;
                                    let __t301: u32 = 0u32;
                                    let __t302: u32 = 0u32;
                                    let __t303: u8 = 255u8;
                                    let __t304: u32 = 0xfffffdu32;
                                    (m.call(
                                        0x21e680,
                                        &[
                                            rt::sx(__t299),
                                            __t300 as u64,
                                            rt::sx(__t301),
                                            rt::sx(__t302),
                                            __t303 as u64,
                                            rt::sx(__t304),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                                if ({
                                    let __t305: u32 = 0x4bd720u32;
                                    let __t306: u32 = 1u32;
                                    (m.call(0x12e0e0, &[rt::sx(__t305), rt::sx(__t306)], &[]).0
                                        as u32)
                                } != 0)
                                {
                                    {
                                        let __t307: u32 = 0x4bd720u32;
                                        let __t308: u32 = 1u32;
                                        {
                                            let _ = m.call(
                                                0x12e110,
                                                &[rt::sx(__t307), rt::sx(__t308)],
                                                &[],
                                            );
                                        }
                                    };
                                }
                                if ((m.r_u8(0x4be318u32) as i32) == 0i32) {
                                    {
                                        let __t309: u32 = 0x568940u32;
                                        let __t310: i32 = 0i32;
                                        {
                                            let _ = m.call(
                                                0x3edbf0,
                                                &[rt::sx(__t309), __t310 as i64 as u64],
                                                &[],
                                            );
                                        }
                                    };
                                } else {
                                    {
                                        let __t311: u32 = 0x568940u32;
                                        let __t312: i32 = 1i32;
                                        {
                                            let _ = m.call(
                                                0x3edbf0,
                                                &[rt::sx(__t311), __t312 as i64 as u64],
                                                &[],
                                            );
                                        }
                                    };
                                }
                                break 's2;
                            }
                            if __entry <= 1 {
                                {
                                    let __t313 =
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                    {
                                        let __a = __t313;
                                        let __v =
                                            ((m.r_u8(__t313) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                            }
                            if __entry <= 2 {
                                if !({
                                    let __t314: u32 = 0x568940u32;
                                    (m.call(0x3edb70, &[rt::sx(__t314)], &[]).0 as i32)
                                } != 0)
                                {
                                    break 's2;
                                }
                                {
                                    let __t315 =
                                        this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1));
                                    {
                                        let __a = __t315;
                                        let __v =
                                            ((m.r_u8(__t315) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                {
                                    let __t316: u32 = 0x568940u32;
                                    {
                                        let _ = m.call(0x3edb50, &[rt::sx(__t316)], &[]);
                                    }
                                };
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mTrans_flag)), 1u8);
                                let _ = {
                                    let __t317: u32 = 0x503b40u32;
                                    let __t318: u16 = 10u16;
                                    let __t319: u32 = 0u32;
                                    let __t320: u32 = 0u32;
                                    let __t321: u8 = 255u8;
                                    let __t322: u32 = 0xfffffdu32;
                                    (m.call(
                                        0x21e680,
                                        &[
                                            rt::sx(__t317),
                                            __t318 as u64,
                                            rt::sx(__t319),
                                            rt::sx(__t320),
                                            __t321 as u64,
                                            rt::sx(__t322),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                                if ({
                                    let __t323: u32 = 0x4bd720u32;
                                    let __t324: u32 = 1u32;
                                    (m.call(0x12e0e0, &[rt::sx(__t323), rt::sx(__t324)], &[]).0
                                        as u32)
                                } != 0)
                                {
                                    {
                                        let __t325: u32 = 0x4bd720u32;
                                        let __t326: u32 = 1u32;
                                        {
                                            let _ = m.call(
                                                0x12e0f0,
                                                &[rt::sx(__t325), rt::sx(__t326)],
                                                &[],
                                            );
                                        }
                                    };
                                }
                                break 's2;
                            }
                            if __entry <= 3 {
                                if ({
                                    let __t327: u32 = 0x503b40u32;
                                    (m.call(0x21e8e0, &[rt::sx(__t327)], &[]).0 as u32)
                                } != 0)
                                {
                                    break 's2;
                                }
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno0)), 1u8);
                                m.w_u8(this.wrapping_add(off!(classPAUSE_MENU, mSub_rno1)), 0u8);
                                break 's2;
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    {
        reset = 0i32;
        if ((m.r_u32(0x4ea16cu32) & 0x800u32) != 0) {
            reset = 1i32;
        }
        if (reset != 0) {
            {
                let __t328: u32 = 0x4f0830u32;
                let __t329: i32 = (-1i32);
                let __t330: i32 = 255i32;
                {
                    let _ = m.call(
                        0x2185b0,
                        &[rt::sx(__t328), __t329 as i64 as u64, __t330 as i64 as u64],
                        &[],
                    );
                }
            };
            ret = (-1i32);
        }
    }
    if (ret != 0) {
        if (m.r_u8(this.wrapping_add(off!(classPAUSE_MENU, mSalvo_disp_flag))) != 0) {
            {
                let __a = 0x552230u32;
                let __v = (m.r_u32(0x552230u32) | 0x2000000u32);
                m.w_u32(__a, __v);
            }
        } else {
            {
                let __a = 0x552230u32;
                let __v = (m.r_u32(0x552230u32) & 0xfdffffffu32);
                m.w_u32(__a, __v);
            }
        }
        if (m.r_u8(this.wrapping_add(off!(classPAUSE_MENU, mCockpit_disp_flag))) != 0) {
            {
                let __a = 0x4ea16cu32;
                let __v = (m.r_u32(0x4ea16cu32) | 0x4000u32);
                m.w_u32(__a, __v);
            }
        } else {
            {
                let __a = 0x4ea16cu32;
                let __v = (m.r_u32(0x4ea16cu32) & 0xffffbfffu32);
                m.w_u32(__a, __v);
            }
        }
    }
    return ret;
}

fn main_349390__area_type_get(m: &mut Mem<'_>) -> u8 {
    let mut flag: bool = false;
    let mut type_: i32 = 0i32;
    flag = true;
    type_ = ((m.r_u16(0x4be338u32) as i32).wrapping_shr(4u32) & 15i32);
    if ((type_ != 0i32) && (type_ != 3i32)) {
        flag = false;
    }
    return ((if flag {
        0i32
    } else {
        (if (type_ == 1i32) { 1i32 } else { 2i32 })
    }) as u8);
}

pub(super) fn run_349390(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(main_349390_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::_PAUSE_MENU_TBL, menu_id) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classPAUSE_MENU, mCockpit_disp_flag) == 0x9);
    assert!(core::mem::offset_of!(sor_types::classPAUSE_MENU, mMenu_num) == 0x6);
    assert!(core::mem::offset_of!(sor_types::classPAUSE_MENU, mMenu_pos_d) == 0x7);
    assert!(core::mem::offset_of!(sor_types::classPAUSE_MENU, mRestart_type) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classPAUSE_MENU, mSalvo_disp_flag) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classPAUSE_MENU, mSelect_no) == 0x5);
    assert!(core::mem::offset_of!(sor_types::classPAUSE_MENU, mSub_rno0) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classPAUSE_MENU, mSub_rno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classPAUSE_MENU, mSub_rno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classPAUSE_MENU, mTimer) == 0xa);
    assert!(core::mem::offset_of!(sor_types::classPAUSE_MENU, mTrans_flag) == 0x4);
    assert!(core::mem::offset_of!(sor_types::classPAUSE_MENU, mpMenu_tbl) == 0x10);
};

/// `classPAUSE_MENU::data_load` at `0x34aa50` (180 bytes), from `c_pause_menu/34aa50_data_load.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn data_load_34aa50(g: &mut dyn Guest, this: u32, arg: i32) -> i32 {
    let mut m = Mem::new(g);
    data_load_34aa50_body(&mut m, this, arg)
}

fn data_load_34aa50_body(m: &mut Mem<'_>, this: u32, mut arg: i32) -> i32 {
    let mut ret: i32 = 0i32;
    let mut handle: u32 = 0u32;
    ret = 1i32;
    {
        let __a = 0x4ea168u32;
        let __v = (m.r_u32(0x4ea168u32) & 0xfffeffffu32);
        m.w_u32(__a, __v);
    }
    {
        let __t1: u32 = 0x4ecd50u32;
        let __t2: u8 = 8u8;
        {
            let _ = m.call(0x12feb0, &[rt::sx(__t1), __t2 as u64], &[]);
        }
    };
    {
        let __t3: u32 = 0x4ecd50u32;
        let __t4: u8 = 8u8;
        {
            let _ = m.call(0x12ffa0, &[rt::sx(__t3), __t4 as u64], &[]);
        }
    };
    {
        let __t5: u32 = 0x4bf9c0u32;
        let __t6: u32 = m.r_u32(0x5510f4u32);
        let __t7: u8 = 2u8;
        let __t8: u8 = 0u8;
        {
            let _ = m.call(
                0x13ba00,
                &[rt::sx(__t5), rt::sx(__t6), __t7 as u64, __t8 as u64],
                &[],
            );
        }
    };
    handle = {
        let __t9: u32 = 0x4ecd50u32;
        let __t10: u8 = 8u8;
        let __t11: u32 = 0x223u32;
        (m.call(0x12f0a0, &[rt::sx(__t9), __t10 as u64, rt::sx(__t11)], &[])
            .0 as u32)
    };
    if ((handle as u32) != 0u32) {
        {
            let __t12: u32 = 0x550148u32;
            let __t13: u32 = handle;
            {
                let _ = m.call(0x335950, &[rt::sx(__t12), rt::sx(__t13)], &[]);
            }
        };
    } else {
        ret = 0i32;
    }
    return ret;
}

pub(super) fn run_34aa50(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(data_load_34aa50_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}
