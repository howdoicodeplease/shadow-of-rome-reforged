//! Draft translations of `c_config` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classCONFIG::operation` at `0x2fa340` (648 bytes), from `c_config/2fa340_operation.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn operation_2fa340(g: &mut dyn Guest, this: u32, type_: u8) -> i32 {
    let mut m = Mem::new(g);
    operation_2fa340_body(&mut m, this, type_)
}

fn operation_2fa340_body(m: &mut Mem<'_>, this: u32, mut type_: u8) -> i32 {
    let mut ret: i32 = 0i32;
    let mut trg: u32 = 0u32;
    trg = m.r_u32(0x4bd318u32);
    ret = 0i32;
    's0: {
        let __entry: usize = match (m.r_u8(this.wrapping_add(7 /* classCONFIG::mOpe_rno */)) as i32)
        {
            0i32 => 0,
            1i32 => 1,
            2i32 => 2,
            3i32 => 3,
            _ => 4,
        };
        if __entry <= 0 {
            {
                let __a = this /* classCONFIG::mpOpe */;
                let __v = {
                    let __t1: u32 = 0x4ec4bcu32;
                    let __t2: u32 = 0xfacu32;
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
            if !(m.r_u32(this /* classCONFIG::mpOpe */) != 0) {
                m.w_u8(this.wrapping_add(7 /* classCONFIG::mOpe_rno */), 3u8);
                return 1i32;
            }
            {
                let __t4 = this.wrapping_add(7 /* classCONFIG::mOpe_rno */);
                {
                    let __a = __t4;
                    let __v = ((m.r_u8(__t4) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            m.w_u8(this.wrapping_add(0xd /* classCONFIG::mOpe_disp */), 1u8);
            let _ = {
                let __t5: u32 = 0x503b40u32;
                let __t6: u16 = 10u16;
                let __t7: u32 = 0u32;
                let __t8: u32 = 0u32;
                let __t9: u8 = 255u8;
                let __t10: u32 = 0xfffffdu32;
                (m.call(
                    0x21e780,
                    &[
                        rt::sx(__t5),
                        __t6 as u64,
                        rt::sx(__t7),
                        rt::sx(__t8),
                        __t9 as u64,
                        rt::sx(__t10),
                    ],
                    &[],
                )
                .0 as i32)
            };
        }
        if __entry <= 1 {
            if ({
                let __t11: u32 = 0x503b40u32;
                (m.call(0x21e8e0, &[rt::sx(__t11)], &[]).0 as u32)
            } != 0)
            {
                break 's0;
            }
            {
                let __t12 = this.wrapping_add(7 /* classCONFIG::mOpe_rno */);
                {
                    let __a = __t12;
                    let __v = ((m.r_u8(__t12) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            m.w_u8(this.wrapping_add(0xd /* classCONFIG::mOpe_disp */), 2u8);
            let _ = {
                let __t13: u32 = m.r_u32(this /* classCONFIG::mpOpe */);
                (m.call(0x335ac0, &[rt::sx(__t13)], &[]).0 as i32)
            };
            let _ = {
                let __t14: u32 = this;
                let __t15: i32 = (type_ as i32);
                (m.call(0x2fb060, &[rt::sx(__t14), __t15 as i64 as u64], &[])
                    .0 as i32)
            };
            {
                let __a = 0x4ea168u32;
                let __v = (m.r_u32(0x4ea168u32) & 0xfffeffffu32);
                m.w_u32(__a, __v);
            }
            {
                let __a = 0x4ea168u32;
                let __v = (m.r_u32(0x4ea168u32) | 0x8000u32);
                m.w_u32(__a, __v);
            }
            let _ = {
                let __t16: u32 = 0x503b40u32;
                let __t17: u16 = 10u16;
                let __t18: u32 = 0u32;
                let __t19: u32 = 0u32;
                let __t20: u8 = 255u8;
                let __t21: u32 = 0xfffffdu32;
                (m.call(
                    0x21e680,
                    &[
                        rt::sx(__t16),
                        __t17 as u64,
                        rt::sx(__t18),
                        rt::sx(__t19),
                        __t20 as u64,
                        rt::sx(__t21),
                    ],
                    &[],
                )
                .0 as i32)
            };
            {
                let __t22: u32 = 0x7000400u32;
                let __t23: u32 = (this as u32);
                let __t24: u32 = 0x0u32;
                let __t25: u32 = 0u32;
                let __t26: i8 = 0i8;
                let __t27: u8 = 0u8;
                {
                    let _ = m.call(
                        0x22ba60,
                        &[
                            rt::sx(__t22),
                            rt::sx(__t23),
                            rt::sx(__t24),
                            rt::sx(__t25),
                            __t26 as i64 as u64,
                            __t27 as u64,
                        ],
                        &[],
                    );
                }
            };
            break 's0;
        }
        if __entry <= 2 {
            if ((trg & 2u32) != 0) {
                {
                    let __t28 = this.wrapping_add(7 /* classCONFIG::mOpe_rno */);
                    {
                        let __a = __t28;
                        let __v = ((m.r_u8(__t28) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                let _ = {
                    let __t29: u32 = 0x503b40u32;
                    let __t30: u16 = 10u16;
                    let __t31: u32 = 0u32;
                    let __t32: u32 = 0u32;
                    let __t33: u8 = 255u8;
                    let __t34: u32 = 0xfffffdu32;
                    (m.call(
                        0x21e780,
                        &[
                            rt::sx(__t29),
                            __t30 as u64,
                            rt::sx(__t31),
                            rt::sx(__t32),
                            __t33 as u64,
                            rt::sx(__t34),
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                {
                    let __t35: u32 = 0x6000400u32;
                    let __t36: u32 = (this as u32);
                    let __t37: u32 = 0x0u32;
                    let __t38: u32 = 0u32;
                    let __t39: i8 = 0i8;
                    let __t40: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x22ba60,
                            &[
                                rt::sx(__t35),
                                rt::sx(__t36),
                                rt::sx(__t37),
                                rt::sx(__t38),
                                __t39 as i64 as u64,
                                __t40 as u64,
                            ],
                            &[],
                        );
                    }
                };
            }
            break 's0;
        }
        if __entry <= 3 {
            if ({
                let __t41: u32 = 0x503b40u32;
                (m.call(0x21e8e0, &[rt::sx(__t41)], &[]).0 as u32)
            } != 0)
            {
                break 's0;
            }
            m.w_u8(this.wrapping_add(0xd /* classCONFIG::mOpe_disp */), 1u8);
            if (m.r_u32(this /* classCONFIG::mpOpe */) != 0) {
                {
                    let __t42: u32 = 0x4ec4bcu32;
                    let __t43: u32 = m.r_u32(this /* classCONFIG::mpOpe */);
                    {
                        let _ = m.call(0x12c5c0, &[rt::sx(__t42), rt::sx(__t43)], &[]);
                    }
                };
            }
            let _ = {
                let __t44: u32 = 0x503b40u32;
                let __t45: u16 = 10u16;
                let __t46: u32 = 0u32;
                let __t47: u32 = 0u32;
                let __t48: u8 = 255u8;
                let __t49: u32 = 0xfffffdu32;
                (m.call(
                    0x21e680,
                    &[
                        rt::sx(__t44),
                        __t45 as u64,
                        rt::sx(__t46),
                        rt::sx(__t47),
                        __t48 as u64,
                        rt::sx(__t49),
                    ],
                    &[],
                )
                .0 as i32)
            };
            {
                let __a = 0x4ea168u32;
                let __v = (m.r_u32(0x4ea168u32) | 0x10000u32);
                m.w_u32(__a, __v);
            }
            {
                let __a = 0x4ea168u32;
                let __v = (m.r_u32(0x4ea168u32) & 0xffff7fffu32);
                m.w_u32(__a, __v);
            }
            ret = 1i32;
            break 's0;
        }
    }
    return ret;
}

pub(super) fn run_2fa340(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(operation_2fa340_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u8,
        ) as u32),
        Ps2F32::ZERO,
    )
}

/// `classCONFIG::scrpos` at `0x2fa5d0` (1068 bytes), from `c_config/2fa5d0_scrpos.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn scrpos_2fa5d0(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    scrpos_2fa5d0_body(&mut m, this)
}

fn scrpos_2fa5d0_body(m: &mut Mem<'_>, this: u32) -> i32 {
    let mut ret: i32 = 0i32;
    let mut trg: u32 = 0u32;
    trg = m.r_u32(0x4bd318u32);
    ret = 0i32;
    's0: {
        match (m.r_u8(this.wrapping_add(7 /* classCONFIG::mRno */)) as i32) {
            0i32 => {
                m.w_u8(this.wrapping_add(0xd /* classCONFIG::mBright_mode */), 1u8);
                {
                    let __t1 = this.wrapping_add(7 /* classCONFIG::mRno */);
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                {
                    let __a = this.wrapping_add(0x1e /* classCONFIG::mScr_x_bak */);
                    let __v = m.r_i8(0x551400u32.wrapping_add(5 /* classCONFIGDATA::mScr_x */));
                    m.w_i8(__a, __v);
                }
                {
                    let __a = this.wrapping_add(0x1f /* classCONFIG::mScr_y_bak */);
                    let __v = m.r_i8(0x551400u32.wrapping_add(6 /* classCONFIGDATA::mScr_y */));
                    m.w_i8(__a, __v);
                }
                let _ = {
                    let __t2: u32 = 0x503b40u32;
                    let __t3: u16 = 10u16;
                    let __t4: u32 = 0u32;
                    let __t5: u32 = 0u32;
                    let __t6: u8 = 255u8;
                    let __t7: u32 = 0xfffffdu32;
                    (m.call(
                        0x21e780,
                        &[
                            rt::sx(__t2),
                            __t3 as u64,
                            rt::sx(__t4),
                            rt::sx(__t5),
                            __t6 as u64,
                            rt::sx(__t7),
                        ],
                        &[],
                    )
                    .0 as i32)
                };
            }
            1i32 => {
                if !({
                    let __t8: u32 = 0x503b40u32;
                    (m.call(0x21e8e0, &[rt::sx(__t8)], &[]).0 as u32)
                } != 0)
                {
                    {
                        let __t9 = this.wrapping_add(7 /* classCONFIG::mRno */);
                        {
                            let __a = __t9;
                            let __v = ((m.r_u8(__t9) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    m.w_u8(this.wrapping_add(0xd /* classCONFIG::mBright_mode */), 2u8);
                    let _ = {
                        let __t10: u32 = 0x503b40u32;
                        let __t11: u16 = 10u16;
                        let __t12: u32 = 0u32;
                        let __t13: u32 = 0u32;
                        let __t14: u8 = 255u8;
                        let __t15: u32 = 0xfffffdu32;
                        (m.call(
                            0x21e680,
                            &[
                                rt::sx(__t10),
                                __t11 as u64,
                                rt::sx(__t12),
                                rt::sx(__t13),
                                __t14 as u64,
                                rt::sx(__t15),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    {
                        let __t16: u32 = 0x7000400u32;
                        let __t17: u32 = (this as u32);
                        let __t18: u32 = 0x0u32;
                        let __t19: u32 = 0u32;
                        let __t20: i8 = 0i8;
                        let __t21: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t16),
                                    rt::sx(__t17),
                                    rt::sx(__t18),
                                    rt::sx(__t19),
                                    __t20 as i64 as u64,
                                    __t21 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                }
            }
            2i32 => {
                if !({
                    let __t22: u32 = 0x503b40u32;
                    (m.call(0x21e8e0, &[rt::sx(__t22)], &[]).0 as u32)
                } != 0)
                {
                    {
                        let __t23 = this.wrapping_add(7 /* classCONFIG::mRno */);
                        {
                            let __a = __t23;
                            let __v = ((m.r_u8(__t23) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            3i32 => {
                if ((trg & 1u32) != 0) {
                    {
                        let __t24 = this.wrapping_add(7 /* classCONFIG::mRno */);
                        {
                            let __a = __t24;
                            let __v = ((m.r_u8(__t24) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    m.w_i8(this.wrapping_add(0xc /* classCONFIG::mResult */), 1i8);
                    {
                        let __t25: u32 = 0x4000400u32;
                        let __t26: u32 = (this as u32);
                        let __t27: u32 = 0x0u32;
                        let __t28: u32 = 0u32;
                        let __t29: i8 = 0i8;
                        let __t30: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t25),
                                    rt::sx(__t26),
                                    rt::sx(__t27),
                                    rt::sx(__t28),
                                    __t29 as i64 as u64,
                                    __t30 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                    let _ = {
                        let __t31: u32 = 0x503b40u32;
                        let __t32: u16 = 10u16;
                        let __t33: u32 = 0u32;
                        let __t34: u32 = 0u32;
                        let __t35: u8 = 255u8;
                        let __t36: u32 = 0xfffffdu32;
                        (m.call(
                            0x21e780,
                            &[
                                rt::sx(__t31),
                                __t32 as u64,
                                rt::sx(__t33),
                                rt::sx(__t34),
                                __t35 as u64,
                                rt::sx(__t36),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                } else {
                    if ((trg & 2u32) != 0) {
                        {
                            let __t37 = this.wrapping_add(7 /* classCONFIG::mRno */);
                            {
                                let __a = __t37;
                                let __v = ((m.r_u8(__t37) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        m.w_i8(this.wrapping_add(0xc /* classCONFIG::mResult */), 2i8);
                        {
                            let __a =
                                0x551400u32.wrapping_add(5 /* classCONFIGDATA::mScr_x */);
                            let __v = m.r_i8(this.wrapping_add(0x1e /* classCONFIG::mScr_x_bak */));
                            m.w_i8(__a, __v);
                        }
                        {
                            let __a =
                                0x551400u32.wrapping_add(6 /* classCONFIGDATA::mScr_y */);
                            let __v = m.r_i8(this.wrapping_add(0x1f /* classCONFIG::mScr_y_bak */));
                            m.w_i8(__a, __v);
                        }
                        {
                            let __t38: u32 = 0x6000400u32;
                            let __t39: u32 = (this as u32);
                            let __t40: u32 = 0x0u32;
                            let __t41: u32 = 0u32;
                            let __t42: i8 = 0i8;
                            let __t43: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t38),
                                        rt::sx(__t39),
                                        rt::sx(__t40),
                                        rt::sx(__t41),
                                        __t42 as i64 as u64,
                                        __t43 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                        let _ = {
                            let __t44: u32 = 0x503b40u32;
                            let __t45: u16 = 10u16;
                            let __t46: u32 = 0u32;
                            let __t47: u32 = 0u32;
                            let __t48: u8 = 255u8;
                            let __t49: u32 = 0xfffffdu32;
                            (m.call(
                                0x21e780,
                                &[
                                    rt::sx(__t44),
                                    __t45 as u64,
                                    rt::sx(__t46),
                                    rt::sx(__t47),
                                    __t48 as u64,
                                    rt::sx(__t49),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    } else {
                        if ((trg & 48u32) != 0) {
                            if ((trg & 32u32) != 0) {
                                if ((m.r_i8(
                                    0x551400u32.wrapping_add(6 /* classCONFIGDATA::mScr_y */),
                                ) as i32)
                                    > (-8i32))
                                {
                                    {
                                        let __t50: u32 = 0x3000400u32;
                                        let __t51: u32 = (this as u32);
                                        let __t52: u32 = 0x0u32;
                                        let __t53: u32 = 0u32;
                                        let __t54: i8 = 0i8;
                                        let __t55: u8 = 0u8;
                                        {
                                            let _ = m.call(
                                                0x22ba60,
                                                &[
                                                    rt::sx(__t50),
                                                    rt::sx(__t51),
                                                    rt::sx(__t52),
                                                    rt::sx(__t53),
                                                    __t54 as i64 as u64,
                                                    __t55 as u64,
                                                ],
                                                &[],
                                            );
                                        }
                                    };
                                    {
                                        let __t56 = 0x551400u32
                                            .wrapping_add(6 /* classCONFIGDATA::mScr_y */);
                                        {
                                            let __a = __t56;
                                            let __v =
                                                ((m.r_i8(__t56) as i32).wrapping_sub(2i32) as i8);
                                            m.w_i8(__a, __v);
                                        }
                                    }
                                }
                            } else {
                                if ((m.r_i8(
                                    0x551400u32.wrapping_add(6 /* classCONFIGDATA::mScr_y */),
                                ) as i32)
                                    < 8i32)
                                {
                                    {
                                        let __t57: u32 = 0x3000400u32;
                                        let __t58: u32 = (this as u32);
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
                                    {
                                        let __t63 = 0x551400u32
                                            .wrapping_add(6 /* classCONFIGDATA::mScr_y */);
                                        {
                                            let __a = __t63;
                                            let __v =
                                                ((m.r_i8(__t63) as i32).wrapping_add(2i32) as i8);
                                            m.w_i8(__a, __v);
                                        }
                                    }
                                }
                            }
                            {
                                let __t64 =
                                    0x551400u32.wrapping_add(6 /* classCONFIGDATA::mScr_y */);
                                {
                                    let __a = __t64;
                                    let __v = (((m.r_i8(__t64) as i32) & (-2i32)) as i8);
                                    m.w_i8(__a, __v);
                                }
                            }
                        }
                        if ((trg & 12u32) != 0) {
                            if ((trg & 8u32) != 0) {
                                if ((m.r_i8(
                                    0x551400u32.wrapping_add(5 /* classCONFIGDATA::mScr_x */),
                                ) as i32)
                                    > (-8i32))
                                {
                                    {
                                        let __t65: u32 = 0x3000400u32;
                                        let __t66: u32 = (this as u32);
                                        let __t67: u32 = 0x0u32;
                                        let __t68: u32 = 0u32;
                                        let __t69: i8 = 0i8;
                                        let __t70: u8 = 0u8;
                                        {
                                            let _ = m.call(
                                                0x22ba60,
                                                &[
                                                    rt::sx(__t65),
                                                    rt::sx(__t66),
                                                    rt::sx(__t67),
                                                    rt::sx(__t68),
                                                    __t69 as i64 as u64,
                                                    __t70 as u64,
                                                ],
                                                &[],
                                            );
                                        }
                                    };
                                    {
                                        let __t71 = 0x551400u32
                                            .wrapping_add(5 /* classCONFIGDATA::mScr_x */);
                                        {
                                            let __a = __t71;
                                            let __v =
                                                ((m.r_i8(__t71) as i32).wrapping_sub(2i32) as i8);
                                            m.w_i8(__a, __v);
                                        }
                                    }
                                }
                            } else {
                                if ((m.r_i8(
                                    0x551400u32.wrapping_add(5 /* classCONFIGDATA::mScr_x */),
                                ) as i32)
                                    < 8i32)
                                {
                                    {
                                        let __t72: u32 = 0x3000400u32;
                                        let __t73: u32 = (this as u32);
                                        let __t74: u32 = 0x0u32;
                                        let __t75: u32 = 0u32;
                                        let __t76: i8 = 0i8;
                                        let __t77: u8 = 0u8;
                                        {
                                            let _ = m.call(
                                                0x22ba60,
                                                &[
                                                    rt::sx(__t72),
                                                    rt::sx(__t73),
                                                    rt::sx(__t74),
                                                    rt::sx(__t75),
                                                    __t76 as i64 as u64,
                                                    __t77 as u64,
                                                ],
                                                &[],
                                            );
                                        }
                                    };
                                    {
                                        let __t78 = 0x551400u32
                                            .wrapping_add(5 /* classCONFIGDATA::mScr_x */);
                                        {
                                            let __a = __t78;
                                            let __v =
                                                ((m.r_i8(__t78) as i32).wrapping_add(2i32) as i8);
                                            m.w_i8(__a, __v);
                                        }
                                    }
                                }
                            }
                            {
                                let __t79 =
                                    0x551400u32.wrapping_add(5 /* classCONFIGDATA::mScr_x */);
                                {
                                    let __a = __t79;
                                    let __v = (((m.r_i8(__t79) as i32) & (-2i32)) as i8);
                                    m.w_i8(__a, __v);
                                }
                            }
                        }
                        {
                            let __t80: u32 = 0x551400u32;
                            {
                                let _ = m.call(0x2f2520, &[rt::sx(__t80)], &[]);
                            }
                        };
                    }
                }
            }
            4i32 => {
                if !({
                    let __t81: u32 = 0x503b40u32;
                    (m.call(0x21e8e0, &[rt::sx(__t81)], &[]).0 as u32)
                } != 0)
                {
                    m.w_u8(this.wrapping_add(0xd /* classCONFIG::mBright_mode */), 1u8);
                    let _ = {
                        let __t82: u32 = 0x503b40u32;
                        let __t83: u16 = 10u16;
                        let __t84: u32 = 0u32;
                        let __t85: u32 = 0u32;
                        let __t86: u8 = 255u8;
                        let __t87: u32 = 0xfffffdu32;
                        (m.call(
                            0x21e680,
                            &[
                                rt::sx(__t82),
                                __t83 as u64,
                                rt::sx(__t84),
                                rt::sx(__t85),
                                __t86 as u64,
                                rt::sx(__t87),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    ret = (m.r_i8(this.wrapping_add(0xc /* classCONFIG::mResult */)) as i32);
                }
            }
            _ => {}
        }
    }
    return ret;
}

pub(super) fn run_2fa5d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(
            scrpos_2fa5d0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32) as u32,
        ),
        Ps2F32::ZERO,
    )
}

/// `classCONFIG::restore` at `0x2fafa0` (180 bytes), from `c_config/2fafa0_restore.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn restore_2fafa0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    restore_2fafa0_body(&mut m, this)
}

fn restore_2fafa0_body(m: &mut Mem<'_>, this: u32) {
    let mut self_: u32 = 0u32;
    self_ = this;
    {
        let __a = 0x551405u32;
        let __v = (m.r_i8(self_.wrapping_add(0x1c)) as u8);
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x551406u32;
        let __v = (m.r_i8(self_.wrapping_add(0x1d)) as u8);
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x55140fu32;
        let __v = m.r_u8(self_.wrapping_add(0x20));
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x551407u32;
        let __v = m.r_u8(self_.wrapping_add(0x21));
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x551408u32;
        let __v = m.r_u8(self_.wrapping_add(0x22));
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x551409u32;
        let __v = m.r_u8(self_.wrapping_add(0x23));
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x55140au32;
        let __v = m.r_u8(self_.wrapping_add(0x24));
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x55140bu32;
        let __v = m.r_u8(self_.wrapping_add(0x25));
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x55140cu32;
        let __v = m.r_u8(self_.wrapping_add(0x26));
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x55140du32;
        let __v = m.r_u8(self_.wrapping_add(0x27));
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x551403u32;
        let __v = m.r_u8(self_.wrapping_add(0x28));
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x4be304u32;
        let __v = m.r_u8(self_.wrapping_add(0x29));
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x551411u32;
        let __v = m.r_u8(self_.wrapping_add(0x2a));
        m.w_u8(__a, __v);
    }
    {
        let __a = 0x551412u32;
        let __v = m.r_u8(self_.wrapping_add(0x2b));
        m.w_u8(__a, __v);
    }
    {
        let __t1: u32 = 0x551400u32;
        {
            let _ = m.call(0x2f2520, &[rt::sx(__t1)], &[]);
        }
    };
    return;
}

pub(super) fn run_2fafa0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        restore_2fafa0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classCONFIG::ope_data_load` at `0x2fb060` (268 bytes), from `c_config/2fb060_ope_data_load.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn ope_data_load_2fb060(g: &mut dyn Guest, this: u32, type_: i32) -> i32 {
    let mut m = Mem::new(g);
    ope_data_load_2fb060_body(&mut m, this, type_)
}

fn ope_data_load_2fb060_body(m: &mut Mem<'_>, this: u32, mut type_: i32) -> i32 {
    let mut pSubtask_tex_handle: u32 = 0u32;
    let mut data_id: u8 = 0u8;
    let mut lang_id: u8 = 0u8;
    if (type_ >= 0i32) {
        lang_id = ((if ((m.r_u8(0x55140fu32) as i32) == 0i32) {
            (m.r_u8(0x551404u32) as i32)
        } else {
            0i32
        }) as u8);
        {
            let __a = 0x4ea168u32;
            let __v = (m.r_u32(0x4ea168u32) & 0xffff7fffu32);
            m.w_u32(__a, __v);
        }
        {
            let __t1: u32 = 0x4ecd50u32;
            let __t2: u8 = 9u8;
            {
                let _ = m.call(0x12feb0, &[rt::sx(__t1), __t2 as u64], &[]);
            }
        };
        {
            let __t3: u32 = 0x4ecd50u32;
            let __t4: u8 = 9u8;
            {
                let _ = m.call(0x12ffa0, &[rt::sx(__t3), __t4 as u64], &[]);
            }
        };
        m.w_u32(this.wrapping_add(0x14 /* classCONFIG::m14 */), 0xb30000u32);
        if (type_ == 1i32) {
            data_id = ((lang_id as i32).wrapping_add(9i32) as u8);
        } else {
            if (type_ == 2i32) {
                data_id = ((lang_id as i32).wrapping_add(18i32) as u8);
            } else {
                data_id = lang_id;
            }
        }
        {
            let __t5: u32 = 0x4bf9c0u32;
            let __t6: u8 = 8u8;
            let __t7: u8 = data_id;
            {
                let _ = m.call(0x13c030, &[rt::sx(__t5), __t6 as u64, __t7 as u64], &[]);
            }
        };
        pSubtask_tex_handle = {
            let __t8: u32 = 0x4ecd50u32;
            let __t9: u8 = 9u8;
            let __t10: u32 = 0xc23u32;
            (m.call(0x12f0a0, &[rt::sx(__t8), __t9 as u64, rt::sx(__t10)], &[])
                .0 as u32)
        };
        if (pSubtask_tex_handle != 0) {
            {
                let __t11: u32 = m.r_u32(this /* classCONFIG::mpSpr */);
                let __t12: u32 = pSubtask_tex_handle;
                {
                    let _ = m.call(0x335950, &[rt::sx(__t11), rt::sx(__t12)], &[]);
                }
            };
        }
    }
    return 1i32;
}

pub(super) fn run_2fb060(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(ope_data_load_2fb060_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

/// `classCONFIG::main` at `0x2fb440` (3600 bytes), from `c_config/2fb440_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn main_2fb440(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    main_2fb440_body(&mut m, this)
}

fn main_2fb440_body(m: &mut Mem<'_>, this: u32) -> i32 {
    let mut ret: i32 = 0i32;
    let mut ret0: i32 = 0i32;
    let mut sel: i8 = 0i8;
    let mut pTbl: u32 = 0u32;
    let mut f: u8 = 0u8;
    let mut old: u8 = 0u8;
    ret = 0i32;
    's0: {
        match (m.r_u8(this.wrapping_add(off!(classCONFIG, mSub_rno1))) as i32) {
            0i32 => 's1: {
                match (m.r_u8(this.wrapping_add(off!(classCONFIG, mSub_rno2))) as i32) {
                    0i32 => {
                        {
                            let __t1 = this.wrapping_add(off!(classCONFIG, mSub_rno2));
                            {
                                let __a = __t1;
                                let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        {
                            let __a = this.wrapping_add(off!(classCONFIG, mDisp_user_ofs_x_back));
                            let __v = m.r_i8(
                                0x551400u32.wrapping_add(off!(classCONFIGDATA, mDisp_user_ofs_x)),
                            );
                            m.w_i8(__a, __v);
                        }
                        {
                            let __a = this.wrapping_add(off!(classCONFIG, mDisp_user_ofs_y_back));
                            let __v = m.r_i8(
                                0x551400u32.wrapping_add(off!(classCONFIGDATA, mDisp_user_ofs_y)),
                            );
                            m.w_i8(__a, __v);
                        }
                        {
                            let __a = this.wrapping_add(off!(classCONFIG, mMess_type_back));
                            let __v =
                                m.r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mMess_type)));
                            m.w_u8(__a, __v);
                        }
                        {
                            let __a = this.wrapping_add(off!(classCONFIG, mCaption_back));
                            let __v =
                                m.r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mCaption)));
                            m.w_u8(__a, __v);
                        }
                        {
                            let __a = this.wrapping_add(off!(classCONFIG, mAudio_back));
                            let __v =
                                m.r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mAudio)));
                            m.w_u8(__a, __v);
                        }
                        {
                            let __a = this.wrapping_add(off!(classCONFIG, mBgm_volume_back));
                            let __v = m
                                .r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mBgm_volume)));
                            m.w_u8(__a, __v);
                        }
                        {
                            let __a = this.wrapping_add(off!(classCONFIG, mSe_volume_back));
                            let __v =
                                m.r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mSe_volume)));
                            m.w_u8(__a, __v);
                        }
                        {
                            let __a = this.wrapping_add(off!(classCONFIG, mVoice_volume_back));
                            let __v = m.r_u8(
                                0x551400u32.wrapping_add(off!(classCONFIGDATA, mVoice_volume)),
                            );
                            m.w_u8(__a, __v);
                        }
                        {
                            let __a = this.wrapping_add(off!(classCONFIG, mVibration_back));
                            let __v =
                                m.r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mVibration)));
                            m.w_u8(__a, __v);
                        }
                        {
                            let __a = this.wrapping_add(off!(classCONFIG, mCam_type_back));
                            let __v =
                                m.r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mCam_type)));
                            m.w_u8(__a, __v);
                        }
                        {
                            let __a = this.wrapping_add(off!(classCONFIG, mAge_limit_back));
                            let __v =
                                m.r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mAge_limit)));
                            m.w_u8(__a, __v);
                        }
                        {
                            let __a = this.wrapping_add(off!(classCONFIG, mDifficulty_back));
                            let __v = m.r_u8(0x4be304u32);
                            m.w_u8(__a, __v);
                        }
                        {
                            let __a = this.wrapping_add(off!(classCONFIG, mLock_type_back));
                            let __v =
                                m.r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mLock_type)));
                            m.w_u8(__a, __v);
                        }
                        {
                            let __a = this.wrapping_add(off!(classCONFIG, mTutorial_back));
                            let __v =
                                m.r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mTutorial)));
                            m.w_u8(__a, __v);
                        }
                        m.w_u8(this.wrapping_add(off!(classCONFIG, mTrans_flag)), 1u8);
                        let _ = {
                            let __t2: u32 = 0x503b40u32;
                            let __t3: u16 = 10u16;
                            let __t4: u32 = 0u32;
                            let __t5: u32 = 0u32;
                            let __t6: u8 = 255u8;
                            let __t7: u32 = 0xfffffdu32;
                            (m.call(
                                0x21e680,
                                &[
                                    rt::sx(__t2),
                                    __t3 as u64,
                                    rt::sx(__t4),
                                    rt::sx(__t5),
                                    __t6 as u64,
                                    rt::sx(__t7),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                        {
                            let __t8: u32 = 0x7000400u32;
                            let __t9: u32 = (this as u32);
                            let __t10: u32 = 0x0u32;
                            let __t11: u32 = 0u32;
                            let __t12: i8 = 0i8;
                            let __t13: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t8),
                                        rt::sx(__t9),
                                        rt::sx(__t10),
                                        rt::sx(__t11),
                                        __t12 as i64 as u64,
                                        __t13 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                    1i32 => {
                        if !({
                            let __t14: u32 = 0x503b40u32;
                            (m.call(0x21e8e0, &[rt::sx(__t14)], &[]).0 as u32)
                        } != 0)
                        {
                            {
                                let __t15 = this.wrapping_add(off!(classCONFIG, mSub_rno1));
                                {
                                    let __a = __t15;
                                    let __v = ((m.r_u8(__t15) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            m.w_u8(this.wrapping_add(off!(classCONFIG, mSub_rno2)), 0u8);
                        }
                    }
                    _ => {}
                }
            }
            1i32 => {
                ret0 = {
                    let __t16: u32 = this;
                    (m.call(0x2faca0, &[rt::sx(__t16)], &[]).0 as i32)
                };
                if (ret0 == 2i32) {
                    m.w_u8(this.wrapping_add(off!(classCONFIG, mTrans_flag)), 1u8);
                    m.w_u8(this.wrapping_add(off!(classCONFIG, mSub_rno1)), 3u8);
                    m.w_u8(this.wrapping_add(off!(classCONFIG, mSub_rno2)), 0u8);
                } else {
                    if (ret0 == 1i32) {
                        m.w_u8(this.wrapping_add(off!(classCONFIG, mTrans_flag)), 1u8);
                        m.w_u8(this.wrapping_add(off!(classCONFIG, mSub_rno1)), 2u8);
                        m.w_u8(this.wrapping_add(off!(classCONFIG, mSub_rno2)), 0u8);
                        m.w_i8(this.wrapping_add(off!(classCONFIG, mSel_id)), 0i8);
                        m.w_u8(this.wrapping_add(off!(classCONFIG, mBeep_trg)), 0u8);
                        {
                            let __t17: u32 = 0x4000400u32;
                            let __t18: u32 = (this as u32);
                            let __t19: u32 = 0x0u32;
                            let __t20: u32 = 0u32;
                            let __t21: i8 = 0i8;
                            let __t22: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t17),
                                        rt::sx(__t18),
                                        rt::sx(__t19),
                                        rt::sx(__t20),
                                        __t21 as i64 as u64,
                                        __t22 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                    } else {
                        if (ret0 == 3i32) {
                            m.w_u8(this.wrapping_add(off!(classCONFIG, mTrans_flag)), 1u8);
                            m.w_u8(this.wrapping_add(off!(classCONFIG, mSub_rno1)), 4u8);
                            m.w_u8(this.wrapping_add(off!(classCONFIG, mSub_rno2)), 0u8);
                            {
                                let __t23: u32 = 0x4000400u32;
                                let __t24: u32 = (this as u32);
                                let __t25: u32 = 0x0u32;
                                let __t26: u32 = 0u32;
                                let __t27: i8 = 0i8;
                                let __t28: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t23),
                                            rt::sx(__t24),
                                            rt::sx(__t25),
                                            rt::sx(__t26),
                                            __t27 as i64 as u64,
                                            __t28 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                        }
                    }
                }
            }
            2i32 => 's1: {
                match (m.r_u8(this.wrapping_add(off!(classCONFIG, mSub_rno2))) as i32) {
                    0i32 => {
                        ret0 = {
                            let __t29: u32 = this;
                            main_2fb440__config_select_id(m, __t29)
                        };
                        if (ret0 == 2i32) {
                            m.w_u8(this.wrapping_add(off!(classCONFIG, mTrans_flag)), 1u8);
                            m.w_u8(this.wrapping_add(off!(classCONFIG, mSub_rno1)), 1u8);
                            m.w_u8(this.wrapping_add(off!(classCONFIG, mSub_rno2)), 0u8);
                            {
                                let __t30: u32 = 0x6000400u32;
                                let __t31: u32 = (this as u32);
                                let __t32: u32 = 0x0u32;
                                let __t33: u32 = 0u32;
                                let __t34: i8 = 0i8;
                                let __t35: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t30),
                                            rt::sx(__t31),
                                            rt::sx(__t32),
                                            rt::sx(__t33),
                                            __t34 as i64 as u64,
                                            __t35 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                            break 's1;
                        }
                        's2: {
                            match ({
                                let __a = ((m
                                    .r_u32(this.wrapping_add(off!(classCONFIG, mpCategory_tbl))))
                                .wrapping_add(
                                    (m.r_i8(this.wrapping_add(off!(classCONFIG, mSel_id))) as u32)
                                        .wrapping_mul(0xc),
                                ))
                                .wrapping_add(off!(_CONFIG_MENU_TBL, menu_id));
                                m.r_i8(__a)
                            } as i32)
                            {
                                0i32 => {
                                    if ((m.r_u32(0x4bd318u32) & 12u32) != 0) {
                                        {
                                            let __t36: u32 = 0x3000400u32;
                                            let __t37: u32 = (this as u32);
                                            let __t38: u32 = 0x0u32;
                                            let __t39: u32 = 0u32;
                                            let __t40: i8 = 0i8;
                                            let __t41: u8 = 0u8;
                                            {
                                                let _ = m.call(
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t36),
                                                        rt::sx(__t37),
                                                        rt::sx(__t38),
                                                        rt::sx(__t39),
                                                        __t40 as i64 as u64,
                                                        __t41 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                        {
                                            let __a = 0x551400u32
                                                .wrapping_add(off!(classCONFIGDATA, mCaption));
                                            let __v = (((m.r_u8(
                                                0x551400u32
                                                    .wrapping_add(off!(classCONFIGDATA, mCaption)),
                                            )
                                                as i32)
                                                != 1i32)
                                                as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                }
                                13i32 => {
                                    if ((m.r_u32(0x4bd318u32) & 12u32) != 0) {
                                        {
                                            let __t42: u32 = 0x3000400u32;
                                            let __t43: u32 = (this as u32);
                                            let __t44: u32 = 0x0u32;
                                            let __t45: u32 = 0u32;
                                            let __t46: i8 = 0i8;
                                            let __t47: u8 = 0u8;
                                            {
                                                let _ = m.call(
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t42),
                                                        rt::sx(__t43),
                                                        rt::sx(__t44),
                                                        rt::sx(__t45),
                                                        __t46 as i64 as u64,
                                                        __t47 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                        {
                                            let __a = 0x551400u32
                                                .wrapping_add(off!(classCONFIGDATA, mTutorial));
                                            let __v = (((m.r_u8(
                                                0x551400u32
                                                    .wrapping_add(off!(classCONFIGDATA, mTutorial)),
                                            )
                                                as i32)
                                                != 1i32)
                                                as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                }
                                5i32 => {
                                    if ((m.r_u32(0x4bd318u32) & 12u32) != 0) {
                                        {
                                            let __t48: u32 = 0x3000400u32;
                                            let __t49: u32 = (this as u32);
                                            let __t50: u32 = 0x0u32;
                                            let __t51: u32 = 0u32;
                                            let __t52: i8 = 0i8;
                                            let __t53: u8 = 0u8;
                                            {
                                                let _ = m.call(
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t48),
                                                        rt::sx(__t49),
                                                        rt::sx(__t50),
                                                        rt::sx(__t51),
                                                        __t52 as i64 as u64,
                                                        __t53 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                        {
                                            let __a = 0x551400u32
                                                .wrapping_add(off!(classCONFIGDATA, mVibration));
                                            let __v =
                                                (((m.r_u8(0x551400u32.wrapping_add(off!(
                                                    classCONFIGDATA,
                                                    mVibration
                                                )))
                                                    as i32)
                                                    != 1i32)
                                                    as u8);
                                            m.w_u8(__a, __v);
                                        }
                                        {
                                            let __t54: u32 = 0x551400u32;
                                            {
                                                let _ = m.call(0x2f2520, &[rt::sx(__t54)], &[]);
                                            }
                                        };
                                        if ((m.r_u8(
                                            0x551400u32
                                                .wrapping_add(off!(classCONFIGDATA, mVibration)),
                                        ) as i32)
                                            == 1i32)
                                        {
                                            let _ = {
                                                let __t55: u32 = 0x4b1ba4u32;
                                                let __t56: u8 = 0u8;
                                                let __t57: u8 = 0u8;
                                                let __t58: i8 = 7i8;
                                                (m.call(
                                                    0x1d9650,
                                                    &[
                                                        rt::sx(__t55),
                                                        __t56 as u64,
                                                        __t57 as u64,
                                                        __t58 as i64 as u64,
                                                    ],
                                                    &[],
                                                )
                                                .0
                                                    as i8)
                                            };
                                        }
                                    }
                                }
                                19i32 => {
                                    if ((m.r_u32(0x4bd318u32) & 12u32) != 0) {
                                        {
                                            let __t59: u32 = 0x3000400u32;
                                            let __t60: u32 = (this as u32);
                                            let __t61: u32 = 0x0u32;
                                            let __t62: u32 = 0u32;
                                            let __t63: i8 = 0i8;
                                            let __t64: u8 = 0u8;
                                            {
                                                let _ = m.call(
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t59),
                                                        rt::sx(__t60),
                                                        rt::sx(__t61),
                                                        rt::sx(__t62),
                                                        __t63 as i64 as u64,
                                                        __t64 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                        {
                                            let __a = 0x551400u32
                                                .wrapping_add(off!(classCONFIGDATA, mLock_type));
                                            let __v =
                                                ((((m.r_u8(0x551400u32.wrapping_add(off!(
                                                    classCONFIGDATA,
                                                    mLock_type
                                                )))
                                                    as i32)
                                                    & (-2i32))
                                                    | ((((m.r_u8(0x551400u32.wrapping_add(off!(
                                                        classCONFIGDATA,
                                                        mLock_type
                                                    )))
                                                        as i32)
                                                        & 1i32)
                                                        == 0i32)
                                                        as i32))
                                                    as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                }
                                20i32 => {
                                    if ((m.r_u32(0x4bd318u32) & 12u32) != 0) {
                                        f = (((m.r_u8(
                                            0x551400u32
                                                .wrapping_add(off!(classCONFIGDATA, mLock_type)),
                                        ) as i32)
                                            & 2i32)
                                            .wrapping_shr(1u32)
                                            as u8);
                                        {
                                            let __t65: u32 = 0x3000400u32;
                                            let __t66: u32 = (this as u32);
                                            let __t67: u32 = 0x0u32;
                                            let __t68: u32 = 0u32;
                                            let __t69: i8 = 0i8;
                                            let __t70: u8 = 0u8;
                                            {
                                                let _ = m.call(
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t65),
                                                        rt::sx(__t66),
                                                        rt::sx(__t67),
                                                        rt::sx(__t68),
                                                        __t69 as i64 as u64,
                                                        __t70 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                        {
                                            let __a = 0x551400u32
                                                .wrapping_add(off!(classCONFIGDATA, mLock_type));
                                            let __v = ((((m.r_u8(
                                                0x551400u32.wrapping_add(off!(
                                                    classCONFIGDATA,
                                                    mLock_type
                                                )),
                                            )
                                                as i32)
                                                & (-3i32))
                                                | (((f as i32) == 0i32) as i32).wrapping_shl(1u32))
                                                as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                }
                                4i32 => {
                                    let _ = {
                                        let __t71: u32 = this;
                                        (m.call(0x2fac00, &[rt::sx(__t71)], &[]).0 as i32)
                                    };
                                }
                                1i32 => {
                                    if ((m.r_u32(0x4bd318u32) & 12u32) != 0) {
                                        {
                                            let __t72: u32 = 0x3000400u32;
                                            let __t73: u32 = (this as u32);
                                            let __t74: u32 = 0x0u32;
                                            let __t75: u32 = 0u32;
                                            let __t76: i8 = 0i8;
                                            let __t77: u8 = 0u8;
                                            {
                                                let _ = m.call(
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t72),
                                                        rt::sx(__t73),
                                                        rt::sx(__t74),
                                                        rt::sx(__t75),
                                                        __t76 as i64 as u64,
                                                        __t77 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                        {
                                            let __a = 0x551400u32
                                                .wrapping_add(off!(classCONFIGDATA, mAudio));
                                            let __v = ({
                                                let __t78: u32 = 0x4bc400u32;
                                                let __t79: i32 =
                                                    (m.r_u8(0x551400u32.wrapping_add(off!(
                                                        classCONFIGDATA,
                                                        mAudio
                                                    )))
                                                        as i32);
                                                let __t80: u32 = 4u32;
                                                let __t81: u32 = 8u32;
                                                let __t82: i32 = 2i32;
                                                let __t83: i32 = 0i32;
                                                let __t84: i32 = 1i32;
                                                let __t85: u8 = 0u8;
                                                let __t86: u32 = 0u32;
                                                (m.call(
                                                    0x12c830,
                                                    &[
                                                        rt::sx(__t78),
                                                        __t79 as i64 as u64,
                                                        rt::sx(__t80),
                                                        rt::sx(__t81),
                                                        __t82 as i64 as u64,
                                                        __t83 as i64 as u64,
                                                        __t84 as i64 as u64,
                                                        __t85 as u64,
                                                        rt::sx(__t86),
                                                    ],
                                                    &[],
                                                )
                                                .0
                                                    as i32)
                                            }
                                                as u8);
                                            m.w_u8(__a, __v);
                                        }
                                        {
                                            let __t87: u32 = 0x504cc0u32;
                                            let __t88: u32 = (m.r_u8(
                                                0x551400u32
                                                    .wrapping_add(off!(classCONFIGDATA, mAudio)),
                                            )
                                                as u32);
                                            {
                                                let _ = m.call(
                                                    0x229820,
                                                    &[rt::sx(__t87), rt::sx(__t88)],
                                                    &[],
                                                );
                                            }
                                        };
                                        {
                                            let __t89: u32 = 0x555680u32;
                                            let __t90: u16 = (m.r_u8(
                                                0x551400u32
                                                    .wrapping_add(off!(classCONFIGDATA, mAudio)),
                                            )
                                                as u16);
                                            {
                                                let _ = m.call(
                                                    0x2f73f0,
                                                    &[rt::sx(__t89), __t90 as u64],
                                                    &[],
                                                );
                                            }
                                        };
                                    }
                                }
                                17i32 => {
                                    if ((m.r_u32(0x4bd318u32) & 12u32) != 0) {
                                        {
                                            let __t91: u32 = 0x3000400u32;
                                            let __t92: u32 = (this as u32);
                                            let __t93: u32 = 0x0u32;
                                            let __t94: u32 = 0u32;
                                            let __t95: i8 = 0i8;
                                            let __t96: u8 = 0u8;
                                            {
                                                let _ = m.call(
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t91),
                                                        rt::sx(__t92),
                                                        rt::sx(__t93),
                                                        rt::sx(__t94),
                                                        __t95 as i64 as u64,
                                                        __t96 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                        {
                                            let __a = 0x551400u32
                                                .wrapping_add(off!(classCONFIGDATA, mCam_type));
                                            let __v = ((((m.r_u8(
                                                0x551400u32
                                                    .wrapping_add(off!(classCONFIGDATA, mCam_type)),
                                            )
                                                as i32)
                                                & 253i32)
                                                | ((((((m.r_u8(
                                                    0x551400u32.wrapping_add(off!(
                                                        classCONFIGDATA,
                                                        mCam_type
                                                    )),
                                                )
                                                    as i32)
                                                    & 2i32)
                                                    .wrapping_shr(1u32)
                                                    as u8)
                                                    as i32)
                                                    == 0i32)
                                                    as i32)
                                                    .wrapping_shl(1u32))
                                                as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                }
                                18i32 => {
                                    if ((m.r_u32(0x4bd318u32) & 12u32) != 0) {
                                        {
                                            let __t97: u32 = 0x3000400u32;
                                            let __t98: u32 = (this as u32);
                                            let __t99: u32 = 0x0u32;
                                            let __t100: u32 = 0u32;
                                            let __t101: i8 = 0i8;
                                            let __t102: u8 = 0u8;
                                            {
                                                let _ = m.call(
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t97),
                                                        rt::sx(__t98),
                                                        rt::sx(__t99),
                                                        rt::sx(__t100),
                                                        __t101 as i64 as u64,
                                                        __t102 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                        {
                                            let __a = 0x551400u32
                                                .wrapping_add(off!(classCONFIGDATA, mCam_type));
                                            let __v = ((((m.r_u8(
                                                0x551400u32
                                                    .wrapping_add(off!(classCONFIGDATA, mCam_type)),
                                            )
                                                as i32)
                                                & 254i32)
                                                | ((((m.r_u8(
                                                    0x551400u32.wrapping_add(off!(
                                                        classCONFIGDATA,
                                                        mCam_type
                                                    )),
                                                )
                                                    as i32)
                                                    & 1i32)
                                                    == 0i32)
                                                    as i32))
                                                as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                }
                                2i32 => {
                                    if !((m.r_u32(0x4bd310u32) & 12u32) != 0) {
                                        m.w_u8(
                                            this.wrapping_add(off!(classCONFIG, mBeep_trg)),
                                            0u8,
                                        );
                                    }
                                    if ((m.r_u32(0x4bd31cu32) & 12u32) != 0) {
                                        old = m.r_u8(
                                            0x551400u32
                                                .wrapping_add(off!(classCONFIGDATA, mBgm_volume)),
                                        );
                                        {
                                            let __a = 0x551400u32
                                                .wrapping_add(off!(classCONFIGDATA, mBgm_volume));
                                            let __v = ({
                                                let __t103: u32 = 0x4bc400u32;
                                                let __t104: i32 = (old as i32);
                                                let __t105: u32 = 4u32;
                                                let __t106: u32 = 8u32;
                                                let __t107: i32 = 10i32;
                                                let __t108: i32 = 0i32;
                                                let __t109: i32 = 1i32;
                                                let __t110: u8 = 2u8;
                                                let __t111: u32 = 0u32;
                                                (m.call(
                                                    0x12c830,
                                                    &[
                                                        rt::sx(__t103),
                                                        __t104 as i64 as u64,
                                                        rt::sx(__t105),
                                                        rt::sx(__t106),
                                                        __t107 as i64 as u64,
                                                        __t108 as i64 as u64,
                                                        __t109 as i64 as u64,
                                                        __t110 as u64,
                                                        rt::sx(__t111),
                                                    ],
                                                    &[],
                                                )
                                                .0
                                                    as i32)
                                            }
                                                as u8);
                                            m.w_u8(__a, __v);
                                        }
                                        if ((old as i32)
                                            != (m.r_u8(
                                                0x551400u32.wrapping_add(off!(
                                                    classCONFIGDATA,
                                                    mBgm_volume
                                                )),
                                            )
                                                as i32))
                                        {
                                            m.w_u8(
                                                this.wrapping_add(off!(classCONFIG, mBeep_trg)),
                                                0u8,
                                            );
                                            {
                                                let __t112: u32 = 0x3000400u32;
                                                let __t113: u32 = (this as u32);
                                                let __t114: u32 = 0x0u32;
                                                let __t115: u32 = 0u32;
                                                let __t116: i8 = 0i8;
                                                let __t117: u8 = 0u8;
                                                {
                                                    let _ = m.call(
                                                        0x22ba60,
                                                        &[
                                                            rt::sx(__t112),
                                                            rt::sx(__t113),
                                                            rt::sx(__t114),
                                                            rt::sx(__t115),
                                                            __t116 as i64 as u64,
                                                            __t117 as u64,
                                                        ],
                                                        &[],
                                                    );
                                                }
                                            };
                                            {
                                                let __t118: u32 = 0x555680u32;
                                                let __t119: u8 = (rt::div_s32(
                                                    (m.r_u8(0x551400u32.wrapping_add(off!(
                                                        classCONFIGDATA,
                                                        mBgm_volume
                                                    )))
                                                        as i32)
                                                        .wrapping_mul(90i32),
                                                    10i32,
                                                )
                                                    as u8);
                                                {
                                                    let _ = m.call(
                                                        0x2f7460,
                                                        &[rt::sx(__t118), __t119 as u64],
                                                        &[],
                                                    );
                                                }
                                            };
                                        } else {
                                            if !(m.r_u8(
                                                this.wrapping_add(off!(classCONFIG, mBeep_trg)),
                                            ) != 0)
                                            {
                                                {
                                                    let __t120: u32 = 0x5000400u32;
                                                    let __t121: u32 = (this as u32);
                                                    let __t122: u32 = 0x0u32;
                                                    let __t123: u32 = 0u32;
                                                    let __t124: i8 = 0i8;
                                                    let __t125: u8 = 0u8;
                                                    {
                                                        let _ = m.call(
                                                            0x22ba60,
                                                            &[
                                                                rt::sx(__t120),
                                                                rt::sx(__t121),
                                                                rt::sx(__t122),
                                                                rt::sx(__t123),
                                                                __t124 as i64 as u64,
                                                                __t125 as u64,
                                                            ],
                                                            &[],
                                                        );
                                                    }
                                                };
                                            }
                                            m.w_u8(
                                                this.wrapping_add(off!(classCONFIG, mBeep_trg)),
                                                1u8,
                                            );
                                        }
                                    }
                                }
                                3i32 => {
                                    if !((m.r_u32(0x4bd310u32) & 12u32) != 0) {
                                        m.w_u8(
                                            this.wrapping_add(off!(classCONFIG, mBeep_trg)),
                                            0u8,
                                        );
                                    }
                                    if ((m.r_u32(0x4bd31cu32) & 12u32) != 0) {
                                        old = m.r_u8(
                                            0x551400u32
                                                .wrapping_add(off!(classCONFIGDATA, mSe_volume)),
                                        );
                                        {
                                            let __a = 0x551400u32
                                                .wrapping_add(off!(classCONFIGDATA, mSe_volume));
                                            let __v = ({
                                                let __t126: u32 = 0x4bc400u32;
                                                let __t127: i32 = (old as i32);
                                                let __t128: u32 = 4u32;
                                                let __t129: u32 = 8u32;
                                                let __t130: i32 = 10i32;
                                                let __t131: i32 = 0i32;
                                                let __t132: i32 = 1i32;
                                                let __t133: u8 = 2u8;
                                                let __t134: u32 = 0u32;
                                                (m.call(
                                                    0x12c830,
                                                    &[
                                                        rt::sx(__t126),
                                                        __t127 as i64 as u64,
                                                        rt::sx(__t128),
                                                        rt::sx(__t129),
                                                        __t130 as i64 as u64,
                                                        __t131 as i64 as u64,
                                                        __t132 as i64 as u64,
                                                        __t133 as u64,
                                                        rt::sx(__t134),
                                                    ],
                                                    &[],
                                                )
                                                .0
                                                    as i32)
                                            }
                                                as u8);
                                            m.w_u8(__a, __v);
                                        }
                                        if ((old as i32)
                                            != (m.r_u8(
                                                0x551400u32.wrapping_add(off!(
                                                    classCONFIGDATA,
                                                    mSe_volume
                                                )),
                                            )
                                                as i32))
                                        {
                                            m.w_u8(
                                                this.wrapping_add(off!(classCONFIG, mBeep_trg)),
                                                0u8,
                                            );
                                            {
                                                let __t135: u32 = 0x3000400u32;
                                                let __t136: u32 = (this as u32);
                                                let __t137: u32 = 0x0u32;
                                                let __t138: u32 = 0u32;
                                                let __t139: i8 = 0i8;
                                                let __t140: u8 = 0u8;
                                                {
                                                    let _ = m.call(
                                                        0x22ba60,
                                                        &[
                                                            rt::sx(__t135),
                                                            rt::sx(__t136),
                                                            rt::sx(__t137),
                                                            rt::sx(__t138),
                                                            __t139 as i64 as u64,
                                                            __t140 as u64,
                                                        ],
                                                        &[],
                                                    );
                                                }
                                            };
                                            {
                                                let __t141: u32 = 0x504cc0u32;
                                                let __t142: i32 = ({
                                                    let __a = 0x4668c0u32.wrapping_add(
                                                        (m.r_u8(0x551400u32.wrapping_add(off!(
                                                            classCONFIGDATA,
                                                            mSe_volume
                                                        )))
                                                            as u32),
                                                    );
                                                    m.r_u8(__a)
                                                }
                                                    as i32);
                                                let __t143: i32 = (-1i32);
                                                let __t144: i32 = (-1i32);
                                                {
                                                    let _ = m.call(
                                                        0x229890,
                                                        &[
                                                            rt::sx(__t141),
                                                            __t142 as i64 as u64,
                                                            __t143 as i64 as u64,
                                                            __t144 as i64 as u64,
                                                        ],
                                                        &[],
                                                    );
                                                }
                                            };
                                        } else {
                                            if !(m.r_u8(
                                                this.wrapping_add(off!(classCONFIG, mBeep_trg)),
                                            ) != 0)
                                            {
                                                {
                                                    let __t145: u32 = 0x5000400u32;
                                                    let __t146: u32 = (this as u32);
                                                    let __t147: u32 = 0x0u32;
                                                    let __t148: u32 = 0u32;
                                                    let __t149: i8 = 0i8;
                                                    let __t150: u8 = 0u8;
                                                    {
                                                        let _ = m.call(
                                                            0x22ba60,
                                                            &[
                                                                rt::sx(__t145),
                                                                rt::sx(__t146),
                                                                rt::sx(__t147),
                                                                rt::sx(__t148),
                                                                __t149 as i64 as u64,
                                                                __t150 as u64,
                                                            ],
                                                            &[],
                                                        );
                                                    }
                                                };
                                            }
                                            m.w_u8(
                                                this.wrapping_add(off!(classCONFIG, mBeep_trg)),
                                                1u8,
                                            );
                                        }
                                    }
                                }
                                10i32 => {
                                    let _ = {
                                        let __t151: u32 = this;
                                        (m.call(0x2fa1d0, &[rt::sx(__t151)], &[]).0 as i32)
                                    };
                                }
                                14i32 => {
                                    let _ = {
                                        let __t152: u32 = this;
                                        (m.call(0x2fa0a0, &[rt::sx(__t152)], &[]).0 as i32)
                                    };
                                }
                                21i32 => {
                                    if ((m.r_u32(0x4bd318u32) & 12u32) != 0) {
                                        f = (((m.r_u8(
                                            0x551400u32
                                                .wrapping_add(off!(classCONFIGDATA, mLock_type)),
                                        ) as i32)
                                            & 4i32)
                                            .wrapping_shr(2u32)
                                            as u8);
                                        {
                                            let __t153: u32 = 0x3000400u32;
                                            let __t154: u32 = (this as u32);
                                            let __t155: u32 = 0x0u32;
                                            let __t156: u32 = 0u32;
                                            let __t157: i8 = 0i8;
                                            let __t158: u8 = 0u8;
                                            {
                                                let _ = m.call(
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t153),
                                                        rt::sx(__t154),
                                                        rt::sx(__t155),
                                                        rt::sx(__t156),
                                                        __t157 as i64 as u64,
                                                        __t158 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                        {
                                            let __a = 0x551400u32
                                                .wrapping_add(off!(classCONFIGDATA, mLock_type));
                                            let __v = ((((m.r_u8(
                                                0x551400u32.wrapping_add(off!(
                                                    classCONFIGDATA,
                                                    mLock_type
                                                )),
                                            )
                                                as i32)
                                                & (-5i32))
                                                | (((f as i32) == 0i32) as i32).wrapping_shl(2u32))
                                                as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                }
                                _ => {
                                    if (ret0 == 1i32) {
                                        m.w_u8(
                                            this.wrapping_add(off!(classCONFIG, mSub_rno2)),
                                            1u8,
                                        );
                                        {
                                            let __t159: u32 = 0x4000400u32;
                                            let __t160: u32 = (this as u32);
                                            let __t161: u32 = 0x0u32;
                                            let __t162: u32 = 0u32;
                                            let __t163: i8 = 0i8;
                                            let __t164: u8 = 0u8;
                                            {
                                                let _ = m.call(
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t159),
                                                        rt::sx(__t160),
                                                        rt::sx(__t161),
                                                        rt::sx(__t162),
                                                        __t163 as i64 as u64,
                                                        __t164 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                    }
                                }
                            }
                        }
                    }
                    1i32 => {
                        pTbl = m.r_u32(this.wrapping_add(off!(classCONFIG, mpCategory_tbl)));
                        pTbl = pTbl.wrapping_add(
                            (m.r_i8(this.wrapping_add(off!(classCONFIG, mSel_id))) as u32)
                                .wrapping_mul(0xc),
                        );
                        's2: {
                            match (m.r_i8(pTbl.wrapping_add(off!(_CONFIG_MENU_TBL, menu_id)))
                                as i32)
                            {
                                15i32 => {
                                    m.w_u8(this.wrapping_add(off!(classCONFIG, mTrans_flag)), 3u8);
                                    {
                                        let __t165: u32 = 0x4000400u32;
                                        let __t166: u32 = (this as u32);
                                        let __t167: u32 = 0x0u32;
                                        let __t168: u32 = 0u32;
                                        let __t169: i8 = 0i8;
                                        let __t170: u8 = 0u8;
                                        {
                                            let _ = m.call(
                                                0x22ba60,
                                                &[
                                                    rt::sx(__t165),
                                                    rt::sx(__t166),
                                                    rt::sx(__t167),
                                                    rt::sx(__t168),
                                                    __t169 as i64 as u64,
                                                    __t170 as u64,
                                                ],
                                                &[],
                                            );
                                        }
                                    };
                                    {
                                        let __t171: u32 = 0x551400u32;
                                        {
                                            let _ = m.call(0x2f26d0, &[rt::sx(__t171)], &[]);
                                        }
                                    };
                                    m.w_u8(this.wrapping_add(off!(classCONFIG, mSub_rno1)), 1u8);
                                    m.w_u8(this.wrapping_add(off!(classCONFIG, mSub_rno2)), 0u8);
                                    m.w_u8(this.wrapping_add(off!(classCONFIG, mSub_rno3)), 0u8);
                                }
                                8i32 => {
                                    ret0 = {
                                        let __t172: u32 = this;
                                        let __t173: u8 = (m.r_i8(
                                            pTbl.wrapping_add(off!(_CONFIG_MENU_TBL, menu_type)),
                                        )
                                            as u8);
                                        (m.call(0x2fa340, &[rt::sx(__t172), __t173 as u64], &[]).0
                                            as i32)
                                    };
                                    if ((ret0 == 2i32) || (ret0 == 1i32)) {
                                        m.w_u8(
                                            this.wrapping_add(off!(classCONFIG, mSub_rno2)),
                                            0u8,
                                        );
                                        m.w_u8(
                                            this.wrapping_add(off!(classCONFIG, mSub_rno3)),
                                            0u8,
                                        );
                                    }
                                }
                                6i32 => {
                                    ret0 = {
                                        let __t174: u32 = this;
                                        (m.call(0x2faa00, &[rt::sx(__t174)], &[]).0 as i32)
                                    };
                                    if ((ret0 == 2i32) || (ret0 == 1i32)) {
                                        m.w_u8(
                                            this.wrapping_add(off!(classCONFIG, mSub_rno2)),
                                            0u8,
                                        );
                                        m.w_u8(
                                            this.wrapping_add(off!(classCONFIG, mSub_rno3)),
                                            0u8,
                                        );
                                    }
                                }
                                7i32 => {
                                    ret0 = {
                                        let __t175: u32 = this;
                                        (m.call(0x2fa5d0, &[rt::sx(__t175)], &[]).0 as i32)
                                    };
                                    if ((ret0 == 2i32) || (ret0 == 1i32)) {
                                        m.w_u8(
                                            this.wrapping_add(off!(classCONFIG, mSub_rno2)),
                                            0u8,
                                        );
                                        m.w_u8(
                                            this.wrapping_add(off!(classCONFIG, mSub_rno3)),
                                            0u8,
                                        );
                                    }
                                }
                                _ => {
                                    ret0 = {
                                        let __t176: u32 = this;
                                        main_2fb440__config_select_id(m, __t176)
                                    };
                                    if ((ret0 == 2i32) || (ret0 == 1i32)) {
                                        m.w_u8(
                                            this.wrapping_add(off!(classCONFIG, mSub_rno1)),
                                            1u8,
                                        );
                                        m.w_u8(
                                            this.wrapping_add(off!(classCONFIG, mSub_rno2)),
                                            0u8,
                                        );
                                        m.w_u8(
                                            this.wrapping_add(off!(classCONFIG, mSub_rno3)),
                                            0u8,
                                        );
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            3i32 => 's1: {
                let __entry: usize =
                    match (m.r_u8(this.wrapping_add(off!(classCONFIG, mSub_rno2))) as i32) {
                        0i32 => 0,
                        1i32 => 1,
                        _ => 2,
                    };
                if __entry <= 0 {
                    {
                        let __t177 = this.wrapping_add(off!(classCONFIG, mSub_rno2));
                        {
                            let __a = __t177;
                            let __v = ((m.r_u8(__t177) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    let _ = {
                        let __t178: u32 = 0x503b40u32;
                        let __t179: u16 = 10u16;
                        let __t180: u32 = 0u32;
                        let __t181: u32 = 0u32;
                        let __t182: u8 = 255u8;
                        let __t183: u32 = 0xfffffdu32;
                        (m.call(
                            0x21e780,
                            &[
                                rt::sx(__t178),
                                __t179 as u64,
                                rt::sx(__t180),
                                rt::sx(__t181),
                                __t182 as u64,
                                rt::sx(__t183),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                }
                if __entry <= 1 {
                    if ({
                        let __t184: u32 = 0x503b40u32;
                        (m.call(0x21e8e0, &[rt::sx(__t184)], &[]).0 as u32)
                    } != 0)
                    {
                        break 's1;
                    }
                    if ((m.r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mRegion))) as i32)
                        != 1i32)
                    {
                        {
                            let __t185: u32 = this;
                            {
                                let _ = m.call(0x2fafa0, &[rt::sx(__t185)], &[]);
                            }
                        };
                    }
                    {
                        let __t186: u32 = 0x7000400u32;
                        let __t187: u32 = (this as u32);
                        let __t188: u32 = 0x0u32;
                        let __t189: u32 = 0u32;
                        let __t190: i8 = 0i8;
                        let __t191: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t186),
                                    rt::sx(__t187),
                                    rt::sx(__t188),
                                    rt::sx(__t189),
                                    __t190 as i64 as u64,
                                    __t191 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                    let _ = {
                        let __t192: u32 = 0x503b40u32;
                        let __t193: u16 = 10u16;
                        let __t194: u32 = 0u32;
                        let __t195: u32 = 0u32;
                        let __t196: u8 = 255u8;
                        let __t197: u32 = 0xfffffdu32;
                        (m.call(
                            0x21e680,
                            &[
                                rt::sx(__t192),
                                __t193 as u64,
                                rt::sx(__t194),
                                rt::sx(__t195),
                                __t196 as u64,
                                rt::sx(__t197),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    m.w_u8(this.wrapping_add(off!(classCONFIG, mSub_rno1)), 5u8);
                    m.w_u8(this.wrapping_add(off!(classCONFIG, mSub_rno2)), 0u8);
                    break 's1;
                }
            }
            4i32 => 's1: {
                let __entry: usize =
                    match (m.r_u8(this.wrapping_add(off!(classCONFIG, mSub_rno2))) as i32) {
                        0i32 => 0,
                        1i32 => 1,
                        _ => 2,
                    };
                if __entry <= 0 {
                    {
                        let __t198 = this.wrapping_add(off!(classCONFIG, mSub_rno2));
                        {
                            let __a = __t198;
                            let __v = ((m.r_u8(__t198) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    let _ = {
                        let __t199: u32 = 0x503b40u32;
                        let __t200: u16 = 10u16;
                        let __t201: u32 = 0u32;
                        let __t202: u32 = 0u32;
                        let __t203: u8 = 255u8;
                        let __t204: u32 = 0xfffffdu32;
                        (m.call(
                            0x21e780,
                            &[
                                rt::sx(__t199),
                                __t200 as u64,
                                rt::sx(__t201),
                                rt::sx(__t202),
                                __t203 as u64,
                                rt::sx(__t204),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                }
                if __entry <= 1 {
                    if ({
                        let __t205: u32 = 0x503b40u32;
                        (m.call(0x21e8e0, &[rt::sx(__t205)], &[]).0 as u32)
                    } != 0)
                    {
                        break 's1;
                    }
                    {
                        let __t206: u32 = 0x7000400u32;
                        let __t207: u32 = (this as u32);
                        let __t208: u32 = 0x0u32;
                        let __t209: u32 = 0u32;
                        let __t210: i8 = 0i8;
                        let __t211: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t206),
                                    rt::sx(__t207),
                                    rt::sx(__t208),
                                    rt::sx(__t209),
                                    __t210 as i64 as u64,
                                    __t211 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                    let _ = {
                        let __t212: u32 = 0x503b40u32;
                        let __t213: u16 = 10u16;
                        let __t214: u32 = 0u32;
                        let __t215: u32 = 0u32;
                        let __t216: u8 = 255u8;
                        let __t217: u32 = 0xfffffdu32;
                        (m.call(
                            0x21e680,
                            &[
                                rt::sx(__t212),
                                __t213 as u64,
                                rt::sx(__t214),
                                rt::sx(__t215),
                                __t216 as u64,
                                rt::sx(__t217),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    m.w_u8(this.wrapping_add(off!(classCONFIG, mSub_rno1)), 5u8);
                    m.w_u8(this.wrapping_add(off!(classCONFIG, mSub_rno2)), 0u8);
                    break 's1;
                }
            }
            5i32 => {
                ret = (-1i32);
            }
            _ => {}
        }
    }
    return ret;
}

fn main_2fb440__config_select_id(m: &mut Mem<'_>, this: u32) -> i32 {
    let mut ret: i32 = 0i32;
    let mut sel: i8 = 0i8;
    ret = 0i32;
    if ((m.r_u32(0x4bd318u32) & 48u32) != 0) {
        sel = ({
            let __t1: u32 = 0x4bc400u32;
            let __t2: i32 = (m.r_i8(this.wrapping_add(off!(classCONFIG, mSel_id))) as i32);
            let __t3: u32 = 16u32;
            let __t4: u32 = 32u32;
            let __t5: i32 =
                (m.r_i8(this.wrapping_add(off!(classCONFIG, mId_num))) as i32).wrapping_sub(1i32);
            let __t6: i32 = 0i32;
            let __t7: i32 = 1i32;
            let __t8: u8 = 0u8;
            let __t9: u32 = 0u32;
            (m.call(
                0x12c830,
                &[
                    rt::sx(__t1),
                    __t2 as i64 as u64,
                    rt::sx(__t3),
                    rt::sx(__t4),
                    __t5 as i64 as u64,
                    __t6 as i64 as u64,
                    __t7 as i64 as u64,
                    __t8 as u64,
                    rt::sx(__t9),
                ],
                &[],
            )
            .0 as i32)
        } as i8);
        if ((m.r_i8(this.wrapping_add(off!(classCONFIG, mSel_id))) as i32) != (sel as i32)) {
            {
                let __t10: u32 = 0x3000400u32;
                let __t11: u32 = (this as u32);
                let __t12: u32 = 0x0u32;
                let __t13: u32 = 0u32;
                let __t14: i8 = 0i8;
                let __t15: u8 = 0u8;
                {
                    let _ = m.call(
                        0x22ba60,
                        &[
                            rt::sx(__t10),
                            rt::sx(__t11),
                            rt::sx(__t12),
                            rt::sx(__t13),
                            __t14 as i64 as u64,
                            __t15 as u64,
                        ],
                        &[],
                    );
                }
            };
            m.w_i8(this.wrapping_add(off!(classCONFIG, mSel_id)), sel);
        }
    } else {
        if ((m.r_u32(0x4bd318u32) & 1u32) != 0) {
            ret = 1i32;
        } else {
            if ((m.r_u32(0x4bd318u32) & 2u32) != 0) {
                ret = 2i32;
            }
        }
    }
    return ret;
}

pub(super) fn run_2fb440(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(main_2fb440_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::_CONFIG_MENU_TBL, menu_id) == 0x0);
    assert!(core::mem::offset_of!(sor_types::_CONFIG_MENU_TBL, menu_type) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mAge_limit_back) == 0x28);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mAudio_back) == 0x22);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mBeep_trg) == 0xe);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mBgm_volume_back) == 0x23);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mCam_type_back) == 0x27);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mCaption_back) == 0x21);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mDifficulty_back) == 0x29);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mDisp_user_ofs_x_back) == 0x1c);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mDisp_user_ofs_y_back) == 0x1d);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mId_num) == 0xb);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mLock_type_back) == 0x2a);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mMess_type_back) == 0x20);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mSe_volume_back) == 0x24);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mSel_id) == 0x9);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mSub_rno1) == 0x5);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mSub_rno2) == 0x6);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mSub_rno3) == 0x7);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mTrans_flag) == 0xd);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mTutorial_back) == 0x2b);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mVibration_back) == 0x26);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mVoice_volume_back) == 0x25);
    assert!(core::mem::offset_of!(sor_types::classCONFIG, mpCategory_tbl) == 0x18);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mAge_limit) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mAudio) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mBgm_volume) == 0x9);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mCam_type) == 0xd);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mCaption) == 0x7);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mDisp_user_ofs_x) == 0x5);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mDisp_user_ofs_y) == 0x6);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mLock_type) == 0x11);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mMess_type) == 0xf);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mRegion) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mSe_volume) == 0xa);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mTutorial) == 0x12);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mVibration) == 0xc);
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mVoice_volume) == 0xb);
};
