//! Draft translations of `c_omake_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classOMAKE_TASK::move_main_salvo` at `0x3f8810` (328 bytes), from `c_omake_task/3f8810_move_main_salvo.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_main_salvo_3f8810(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_main_salvo_3f8810_body(&mut m, this)
}

fn move_main_salvo_3f8810_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */)) as i32) {
            0i32 => {
                if !({
                    let __t1: u32 = 0x503b40u32;
                    (m.call(0x21e8e0, &[rt::sx(__t1)], &[]).0 as u32)
                } != 0)
                {
                    if ({
                        let __t2: u32 = 0x568940u32;
                        let __t3: u8 = 1u8;
                        (m.call(0x3edbf0, &[rt::sx(__t2), __t3 as u64], &[]).0 as i32)
                    } != 0)
                    {
                        {
                            let __a = 0x4ea168u32;
                            let __v = (m.r_u32(0x4ea168u32) | 0x10000u32);
                            m.w_u32(__a, __v);
                        }
                        m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 1u8);
                    } else {
                        m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 2u8);
                    }
                }
            }
            1i32 => {
                if ({
                    let __t4: u32 = 0x568940u32;
                    (m.call(0x3edb70, &[rt::sx(__t4)], &[]).0 as i32)
                } != 0)
                {
                    {
                        let __t5: u32 = 0x568940u32;
                        {
                            let _ = m.call(0x3edb50, &[rt::sx(__t5)], &[]);
                        }
                    };
                    m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 2u8);
                }
            }
            2i32 => {
                if !({
                    let __t6: u32 = 0x503b40u32;
                    (m.call(0x21e8e0, &[rt::sx(__t6)], &[]).0 as u32)
                } != 0)
                {
                    {
                        let __a = 0x4ea168u32;
                        let __v = (m.r_u32(0x4ea168u32) & 0xfffeffffu32);
                        m.w_u32(__a, __v);
                    }
                    m.w_u8(this /* classOMAKE_TASK::mRno0 */, 1u8);
                    m.w_u8(this.wrapping_add(1 /* classOMAKE_TASK::mRno1 */), 0u8);
                    m.w_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 1u8);
                }
            }
            _ => {}
        }
    }
    if (((m.r_u8(this.wrapping_add(1 /* classOMAKE_TASK::mRno1 */)) as i32) == 1i32)
        && ((m.r_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */)) as i32) == 0i32))
    {
        {
            let __t7: u32 = this;
            {
                let _ = m.call(0x3fb290, &[rt::sx(__t7)], &[]);
            }
        };
    } else {
        {
            let __t8: u32 = 0x568940u32;
            {
                let _ = m.call(0x3ec7a0, &[rt::sx(__t8)], &[]);
            }
        };
    }
}

pub(super) fn run_3f8810(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_main_salvo_3f8810_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classOMAKE_TASK::move_main_game` at `0x3f9160` (732 bytes), from `c_omake_task/3f9160_move_main_game.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_main_game_3f9160(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_main_game_3f9160_body(&mut m, this)
}

fn move_main_game_3f9160_body(m: &mut Mem<'_>, this: u32) {
    let mut pOmake: u32 = 0u32;
    let mut trg: u32 = 0u32;
    let mut no: i32 = 0i32;
    pOmake = 0x494b50u32.wrapping_add(
        (m.r_i8(this.wrapping_add(0xfbc /* classOMAKE_TASK::mSelect */)) as u32).wrapping_mul(0xc),
    );
    trg = m.r_u32(0x4bd318u32);
    's0: {
        match (m.r_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */)) as i32) {
            0i32 => {
                if ({
                    let __t1: u32 = 0x503b40u32;
                    (m.call(0x21e8e0, &[rt::sx(__t1)], &[]).0 as u32)
                } != 0)
                {
                    break 's0;
                }
                m.w_u8(0x4ea14bu32, 0u8);
                no = (m.r_i16(pOmake.wrapping_add(4 /* OMAKE_TBL::mDemo_no */)) as i32);
                let _ = {
                    let __t2: u32 = this.wrapping_add(8 /* classOMAKE_TASK::mSpr */);
                    (m.call(0x335ac0, &[rt::sx(__t2)], &[]).0 as i32)
                };
                {
                    let __a = 0x4ea168u32;
                    let __v = (m.r_u32(0x4ea168u32) & 0xffff7fffu32);
                    m.w_u32(__a, __v);
                }
                {
                    let __t3: u32 = 0x4ecd50u32;
                    let __t4: u8 = 9u8;
                    {
                        let _ = m.call(0x12feb0, &[rt::sx(__t3), __t4 as u64], &[]);
                    }
                };
                {
                    let __t5: u32 = 0x4ecd50u32;
                    let __t6: u8 = 9u8;
                    {
                        let _ = m.call(0x12ffa0, &[rt::sx(__t5), __t6 as u64], &[]);
                    }
                };
                m.w_u32(
                    this.wrapping_add(0xfb4 /* classOMAKE_TASK::mfb4 */),
                    0xb30000u32,
                );
                {
                    let __t7: u32 = 0x4bf9c0u32;
                    let __t8: u8 = 12u8;
                    let __t9: u8 = (no as u8);
                    {
                        let _ = m.call(0x13c030, &[rt::sx(__t7), __t8 as u64, __t9 as u64], &[]);
                    }
                };
                let _ = {
                    let __t10: u32 = this.wrapping_add(8 /* classOMAKE_TASK::mSpr */);
                    let __t14: u32 = {
                        let __t11: u32 = 0x4ecd50u32;
                        let __t12: u8 = 9u8;
                        let __t13: u32 = ((no.wrapping_shl(16u32)).wrapping_add(0x1023i32) as u32);
                        (m.call(0x12f0a0, &[rt::sx(__t11), __t12 as u64, rt::sx(__t13)], &[])
                            .0 as u32)
                    };
                    (m.call(0x335950, &[rt::sx(__t10), rt::sx(__t14)], &[]).0 as i32)
                };
                let _ = {
                    let __t15: u32 = 0x503b40u32;
                    let __t16: u16 = 15u16;
                    let __t17: u32 = 0u32;
                    let __t18: u32 = 0u32;
                    let __t19: u8 = 255u8;
                    let __t20: u32 = 0xfffffdu32;
                    (m.call(
                        0x21e680,
                        &[
                            rt::sx(__t15),
                            __t16 as u64,
                            rt::sx(__t17),
                            rt::sx(__t18),
                            __t19 as u64,
                            rt::sx(__t20),
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 1u8);
                m.w_u8(this.wrapping_add(0xfc7 /* classOMAKE_TASK::mYes_no */), 0u8);
            }
            1i32 => {
                if ((trg & 2u32) != 0) {
                    {
                        let __t21: u32 = 0x6000400u32;
                        let __t22: u32 = (this as u32);
                        let __t23: u32 = 0x0u32;
                        let __t24: u32 = 0u32;
                        let __t25: i8 = 0i8;
                        let __t26: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t21),
                                    rt::sx(__t22),
                                    rt::sx(__t23),
                                    rt::sx(__t24),
                                    __t25 as i64 as u64,
                                    __t26 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                    let _ = {
                        let __t27: u32 = 0x503b40u32;
                        let __t28: u16 = 15u16;
                        let __t29: u32 = 0u32;
                        let __t30: u32 = 0u32;
                        let __t31: u8 = 255u8;
                        let __t32: u32 = 0xfffffdu32;
                        (m.call(
                            0x21e780,
                            &[
                                rt::sx(__t27),
                                __t28 as u64,
                                rt::sx(__t29),
                                rt::sx(__t30),
                                __t31 as u64,
                                rt::sx(__t32),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 2u8);
                } else {
                    if ((trg & 1u32) != 0) {
                        if ((m.r_u8(this.wrapping_add(0xfc7 /* classOMAKE_TASK::mYes_no */))
                            as i32)
                            == 0i32)
                        {
                            {
                                let __t33: u32 = 0x12000e00u32;
                                let __t34: u32 = (this as u32);
                                let __t35: u32 = 0x0u32;
                                let __t36: u32 = 0u32;
                                let __t37: i8 = 0i8;
                                let __t38: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t33),
                                            rt::sx(__t34),
                                            rt::sx(__t35),
                                            rt::sx(__t36),
                                            __t37 as i64 as u64,
                                            __t38 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                            m.w_u8(this /* classOMAKE_TASK::mRno0 */, 1u8);
                            m.w_u8(this.wrapping_add(1 /* classOMAKE_TASK::mRno1 */), 2u8);
                            m.w_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */), 0u8);
                            m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 0u8);
                        } else {
                            {
                                let __t39: u32 = 0x4000400u32;
                                let __t40: u32 = (this as u32);
                                let __t41: u32 = 0x0u32;
                                let __t42: u32 = 0u32;
                                let __t43: i8 = 0i8;
                                let __t44: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t39),
                                            rt::sx(__t40),
                                            rt::sx(__t41),
                                            rt::sx(__t42),
                                            __t43 as i64 as u64,
                                            __t44 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                            let _ = {
                                let __t45: u32 = 0x503b40u32;
                                let __t46: u16 = 15u16;
                                let __t47: u32 = 0u32;
                                let __t48: u32 = 0u32;
                                let __t49: u8 = 255u8;
                                let __t50: u32 = 0xfffffdu32;
                                (m.call(
                                    0x21e780,
                                    &[
                                        rt::sx(__t45),
                                        __t46 as u64,
                                        rt::sx(__t47),
                                        rt::sx(__t48),
                                        __t49 as u64,
                                        rt::sx(__t50),
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            };
                            m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 2u8);
                        }
                    } else {
                        if ((trg & 48u32) != 0) {
                            {
                                let __t51: u32 = 0x3000400u32;
                                let __t52: u32 = (this as u32);
                                let __t53: u32 = 0x0u32;
                                let __t54: u32 = 0u32;
                                let __t55: i8 = 0i8;
                                let __t56: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t51),
                                            rt::sx(__t52),
                                            rt::sx(__t53),
                                            rt::sx(__t54),
                                            __t55 as i64 as u64,
                                            __t56 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                            {
                                let __t57 =
                                    this.wrapping_add(0xfc7 /* classOMAKE_TASK::mYes_no */);
                                {
                                    let __a = __t57;
                                    let __v = (((m.r_u8(__t57) as i32) ^ 1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                        }
                    }
                }
            }
            2i32 => {
                if !({
                    let __t58: u32 = 0x503b40u32;
                    (m.call(0x21e8e0, &[rt::sx(__t58)], &[]).0 as u32)
                } != 0)
                {
                    m.w_u8(this /* classOMAKE_TASK::mRno0 */, 1u8);
                    m.w_u8(this.wrapping_add(1 /* classOMAKE_TASK::mRno1 */), 0u8);
                    m.w_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 1u8);
                }
            }
            _ => {}
        }
    }
    if (((m.r_u8(this.wrapping_add(1 /* classOMAKE_TASK::mRno1 */)) as i32) == 1i32)
        && ((m.r_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */)) as i32) == 0i32))
    {
        {
            let __t59: u32 = this;
            {
                let _ = m.call(0x3fb290, &[rt::sx(__t59)], &[]);
            }
        };
    } else {
        {
            let __t60: u32 = this;
            {
                let _ = m.call(0x3f8960, &[rt::sx(__t60)], &[]);
            }
        };
    }
}

pub(super) fn run_3f9160(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_main_game_3f9160_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classOMAKE_TASK::move_main_art` at `0x3fa8a0` (2540 bytes), from `c_omake_task/3fa8a0_move_main_art.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_main_art_3fa8a0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_main_art_3fa8a0_body(&mut m, this)
}

fn move_main_art_3fa8a0_body(m: &mut Mem<'_>, this: u32) {
    let mut trg: u32 = 0u32;
    let mut rep: u32 = 0u32;
    let mut on: u32 = 0u32;
    let mut no: i32 = 0i32;
    let mut bgm: u16 = 0u16;
    trg = m.r_u32(0x4bd318u32);
    rep = m.r_u32(0x4bd31cu32);
    on = m.r_u32(0x4bd2fcu32);
    's0: {
        match (m.r_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */)) as i32) {
            0i32 => {
                if ({
                    let __t1: u32 = 0x555680u32;
                    (m.call(0x2f7640, &[rt::sx(__t1)], &[]).0 as i32)
                } != 0)
                {
                    break 's0;
                }
                if ({
                    let __t2: u32 = 0x503b40u32;
                    (m.call(0x21e8e0, &[rt::sx(__t2)], &[]).0 as u32)
                } != 0)
                {
                    break 's0;
                }
                m.w_u8(0x4ea140u32.wrapping_add(0xb /* classSYSTEM::mb */), 0u8);
                let _ = {
                    let __t3: u32 = m.r_u32(this.wrapping_add(0xfb8 /* classOMAKE_TASK::mpSpr */));
                    (m.call(0x335ac0, &[rt::sx(__t3)], &[]).0 as i32)
                };
                {
                    let __t4: u32 = 0x4ecd50u32;
                    let __t5: u8 = 3u8;
                    {
                        let _ = m.call(0x12feb0, &[rt::sx(__t4), __t5 as u64], &[]);
                    }
                };
                {
                    let __t6: u32 = 0x4ecd50u32;
                    let __t7: u8 = 3u8;
                    {
                        let _ = m.call(0x12ffa0, &[rt::sx(__t6), __t7 as u64], &[]);
                    }
                };
                {
                    let __t8: u32 = 0x4bf9c0u32;
                    let __t9: u8 = 13u8;
                    let __t10: u8 = 0u8;
                    {
                        let _ = m.call(0x13c030, &[rt::sx(__t8), __t9 as u64, __t10 as u64], &[]);
                    }
                };
                let _ = {
                    let __t11: u32 = m.r_u32(this.wrapping_add(0xfb8 /* classOMAKE_TASK::mpSpr */));
                    let __t15: u32 = {
                        let __t12: u32 = 0x4ecd50u32;
                        let __t13: u8 = 3u8;
                        let __t14: u32 = 0x1123u32;
                        (m.call(0x12f0a0, &[rt::sx(__t12), __t13 as u64, rt::sx(__t14)], &[])
                            .0 as u32)
                    };
                    (m.call(0x335950, &[rt::sx(__t11), rt::sx(__t15)], &[]).0 as i32)
                };
                let _ = {
                    let __t16: u32 = 0x503b40u32;
                    let __t17: u16 = 15u16;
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
                m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 1u8);
                bgm = ((m.r_u8(0x4be200u32.wrapping_add(0x106 /* classGAME::mArt_bgm */)) as i32)
                    .wrapping_mul(2i32) as u16);
                {
                    let __t22: u32 = 0x555680u32;
                    let __t23: u8 = 0u8;
                    let __t24: u8 = 8u8;
                    let __t25: u16 =
                        m.r_u16(0x494c40u32.wrapping_add((bgm as u32).wrapping_mul(2)));
                    let __t26: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                    let __t27: u16 = m.r_u16(0x494c40u32.wrapping_add(
                        (((bgm as i32).wrapping_add(1i32) as u16) as u32).wrapping_mul(2),
                    ));
                    let __t28: u32 = 0x0u32;
                    {
                        let _ = m.call(
                            0x2f7920,
                            &[
                                rt::sx(__t22),
                                __t23 as u64,
                                __t24 as u64,
                                __t25 as u64,
                                __t27 as u64,
                                rt::sx(__t28),
                            ],
                            &[__t26],
                        );
                    }
                };
                {
                    let __t29 = 0x4be200u32.wrapping_add(0x106 /* classGAME::mArt_bgm */);
                    {
                        let __a = __t29;
                        let __v = ((m.r_u8(__t29) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                {
                    let __t30 = 0x4be200u32.wrapping_add(0x106 /* classGAME::mArt_bgm */);
                    {
                        let __a = __t30;
                        let __v = (rt::rem_s32((m.r_u8(__t30) as i32), 3i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
            1i32 => {
                if ((trg & 2u32) != 0) {
                    {
                        let __t31: u32 = 0x6000400u32;
                        let __t32: u32 = (this as u32);
                        let __t33: u32 = 0x0u32;
                        let __t34: u32 = 0u32;
                        let __t35: i8 = 0i8;
                        let __t36: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t31),
                                    rt::sx(__t32),
                                    rt::sx(__t33),
                                    rt::sx(__t34),
                                    __t35 as i64 as u64,
                                    __t36 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                    let _ = {
                        let __t37: u32 = 0x503b40u32;
                        let __t38: u16 = 15u16;
                        let __t39: u32 = 0u32;
                        let __t40: u32 = 0u32;
                        let __t41: u8 = 255u8;
                        let __t42: u32 = 0xfffffdu32;
                        (m.call(
                            0x21e780,
                            &[
                                rt::sx(__t37),
                                __t38 as u64,
                                rt::sx(__t39),
                                rt::sx(__t40),
                                __t41 as u64,
                                rt::sx(__t42),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    {
                        let __t43: u32 = 0x555680u32;
                        let __t44: u8 = 1u8;
                        let __t45: Ps2F32 = Ps2F32::from_bits(0x3f000000) /* 0.5 */;
                        {
                            let _ = m.call(0x2f76f0, &[rt::sx(__t43), __t44 as u64], &[__t45]);
                        }
                    };
                    m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 2u8);
                } else {
                    if ((trg & 1u32) != 0) {
                        {
                            let __t46: u32 = 0x4000400u32;
                            let __t47: u32 = (this as u32);
                            let __t48: u32 = 0x0u32;
                            let __t49: u32 = 0u32;
                            let __t50: i8 = 0i8;
                            let __t51: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t46),
                                        rt::sx(__t47),
                                        rt::sx(__t48),
                                        rt::sx(__t49),
                                        __t50 as i64 as u64,
                                        __t51 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                        let _ = {
                            let __t52: u32 = 0x503b40u32;
                            let __t53: u16 = 15u16;
                            let __t54: u32 = 0u32;
                            let __t55: u32 = 0u32;
                            let __t56: u8 = 255u8;
                            let __t57: u32 = 0xfffffdu32;
                            (m.call(
                                0x21e780,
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
                        m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 4u8);
                    } else {
                        if ((rep & 32u32) != 0) {
                            if ((m.r_u8(this.wrapping_add(0xfc1 /* classOMAKE_TASK::mRow */))
                                as i32)
                                > 0i32)
                            {
                                {
                                    let __t58 =
                                        this.wrapping_add(0xfc1 /* classOMAKE_TASK::mRow */);
                                    {
                                        let __a = __t58;
                                        let __v = ((m.r_u8(__t58) as i32).wrapping_sub(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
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
                            }
                        } else {
                            if ((rep & 16u32) != 0) {
                                if ((m.r_u8(this.wrapping_add(0xfc1 /* classOMAKE_TASK::mRow */))
                                    as i32)
                                    < 1i32)
                                {
                                    {
                                        let __t65 = this
                                            .wrapping_add(0xfc1 /* classOMAKE_TASK::mRow */);
                                        {
                                            let __a = __t65;
                                            let __v =
                                                ((m.r_u8(__t65) as i32).wrapping_add(1i32) as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                    {
                                        let __t66: u32 = 0x3000400u32;
                                        let __t67: u32 = (this as u32);
                                        let __t68: u32 = 0x0u32;
                                        let __t69: u32 = 0u32;
                                        let __t70: i8 = 0i8;
                                        let __t71: u8 = 0u8;
                                        {
                                            let _ = m.call(
                                                0x22ba60,
                                                &[
                                                    rt::sx(__t66),
                                                    rt::sx(__t67),
                                                    rt::sx(__t68),
                                                    rt::sx(__t69),
                                                    __t70 as i64 as u64,
                                                    __t71 as u64,
                                                ],
                                                &[],
                                            );
                                        }
                                    };
                                }
                            } else {
                                if ((rep & 8u32) != 0) {
                                    if ((m.r_u8(
                                        this.wrapping_add(0xfc0 /* classOMAKE_TASK::mCol */),
                                    ) as i32)
                                        > 0i32)
                                    {
                                        {
                                            let __t72 = this.wrapping_add(
                                                0xfc0, /* classOMAKE_TASK::mCol */
                                            );
                                            {
                                                let __a = __t72;
                                                let __v = ((m.r_u8(__t72) as i32).wrapping_sub(1i32)
                                                    as u8);
                                                m.w_u8(__a, __v);
                                            }
                                        }
                                        {
                                            let __t73: u32 = 0x3000400u32;
                                            let __t74: u32 = (this as u32);
                                            let __t75: u32 = 0x0u32;
                                            let __t76: u32 = 0u32;
                                            let __t77: i8 = 0i8;
                                            let __t78: u8 = 0u8;
                                            {
                                                let _ = m.call(
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t73),
                                                        rt::sx(__t74),
                                                        rt::sx(__t75),
                                                        rt::sx(__t76),
                                                        __t77 as i64 as u64,
                                                        __t78 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                    }
                                } else {
                                    if ((rep & 4u32) != 0) {
                                        if ((m.r_u8(
                                            this.wrapping_add(
                                                0xfc0, /* classOMAKE_TASK::mCol */
                                            ),
                                        ) as i32)
                                            < 2i32)
                                        {
                                            {
                                                let __t79 = this.wrapping_add(
                                                    0xfc0, /* classOMAKE_TASK::mCol */
                                                );
                                                {
                                                    let __a = __t79;
                                                    let __v = ((m.r_u8(__t79) as i32)
                                                        .wrapping_add(1i32)
                                                        as u8);
                                                    m.w_u8(__a, __v);
                                                }
                                            }
                                            {
                                                let __t80: u32 = 0x3000400u32;
                                                let __t81: u32 = (this as u32);
                                                let __t82: u32 = 0x0u32;
                                                let __t83: u32 = 0u32;
                                                let __t84: i8 = 0i8;
                                                let __t85: u8 = 0u8;
                                                {
                                                    let _ = m.call(
                                                        0x22ba60,
                                                        &[
                                                            rt::sx(__t80),
                                                            rt::sx(__t81),
                                                            rt::sx(__t82),
                                                            rt::sx(__t83),
                                                            __t84 as i64 as u64,
                                                            __t85 as u64,
                                                        ],
                                                        &[],
                                                    );
                                                }
                                            };
                                        }
                                    } else {
                                        if ((on & 0x400u32) != 0) {
                                            if ((m.r_u8(this.wrapping_add(
                                                0xfc2, /* classOMAKE_TASK::mPage */
                                            ))
                                                as i32)
                                                > 0i32)
                                            {
                                                {
                                                    let __a = this.wrapping_add(off!(
                                                        classOMAKE_TASK,
                                                        mPage_next
                                                    ));
                                                    let __v = ((m.r_u8(this.wrapping_add(
                                                        0xfc2, /* classOMAKE_TASK::mPage */
                                                    ))
                                                        as i32)
                                                        .wrapping_sub(1i32)
                                                        as u8);
                                                    m.w_u8(__a, __v);
                                                }
                                            } else {
                                                m.w_u8(
                                                    this.wrapping_add(off!(
                                                        classOMAKE_TASK,
                                                        mPage_next
                                                    )),
                                                    7u8,
                                                );
                                            }
                                            {
                                                let __t86: u32 = 0x9000400u32;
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
                                            let _ = {
                                                let __t92: u32 = 0x503b40u32;
                                                let __t93: u16 = 15u16;
                                                let __t94: u32 = 0u32;
                                                let __t95: u32 = 0u32;
                                                let __t96: u8 = 255u8;
                                                let __t97: u32 = 0xfffffdu32;
                                                (m.call(
                                                    0x21e780,
                                                    &[
                                                        rt::sx(__t92),
                                                        __t93 as u64,
                                                        rt::sx(__t94),
                                                        rt::sx(__t95),
                                                        __t96 as u64,
                                                        rt::sx(__t97),
                                                    ],
                                                    &[],
                                                )
                                                .0
                                                    as i32)
                                            };
                                            m.w_u8(
                                                this.wrapping_add(
                                                    3, /* classOMAKE_TASK::mRno3 */
                                                ),
                                                3u8,
                                            );
                                        } else {
                                            if ((on & 0x800u32) != 0) {
                                                if ((m.r_u8(this.wrapping_add(
                                                    0xfc2, /* classOMAKE_TASK::mPage */
                                                ))
                                                    as i32)
                                                    < 7i32)
                                                {
                                                    {
                                                        let __a = this.wrapping_add(off!(
                                                            classOMAKE_TASK,
                                                            mPage_next
                                                        ));
                                                        let __v = ((m.r_u8(this.wrapping_add(
                                                            0xfc2, /* classOMAKE_TASK::mPage */
                                                        ))
                                                            as i32)
                                                            .wrapping_add(1i32)
                                                            as u8);
                                                        m.w_u8(__a, __v);
                                                    }
                                                } else {
                                                    m.w_u8(
                                                        this.wrapping_add(off!(
                                                            classOMAKE_TASK,
                                                            mPage_next
                                                        )),
                                                        0u8,
                                                    );
                                                }
                                                {
                                                    let __t98: u32 = 0x9000400u32;
                                                    let __t99: u32 = (this as u32);
                                                    let __t100: u32 = 0x0u32;
                                                    let __t101: u32 = 0u32;
                                                    let __t102: i8 = 0i8;
                                                    let __t103: u8 = 0u8;
                                                    {
                                                        let _ = m.call(
                                                            0x22ba60,
                                                            &[
                                                                rt::sx(__t98),
                                                                rt::sx(__t99),
                                                                rt::sx(__t100),
                                                                rt::sx(__t101),
                                                                __t102 as i64 as u64,
                                                                __t103 as u64,
                                                            ],
                                                            &[],
                                                        );
                                                    }
                                                };
                                                let _ = {
                                                    let __t104: u32 = 0x503b40u32;
                                                    let __t105: u16 = 15u16;
                                                    let __t106: u32 = 0u32;
                                                    let __t107: u32 = 0u32;
                                                    let __t108: u8 = 255u8;
                                                    let __t109: u32 = 0xfffffdu32;
                                                    (m.call(
                                                        0x21e780,
                                                        &[
                                                            rt::sx(__t104),
                                                            __t105 as u64,
                                                            rt::sx(__t106),
                                                            rt::sx(__t107),
                                                            __t108 as u64,
                                                            rt::sx(__t109),
                                                        ],
                                                        &[],
                                                    )
                                                    .0
                                                        as i32)
                                                };
                                                m.w_u8(
                                                    this.wrapping_add(
                                                        3, /* classOMAKE_TASK::mRno3 */
                                                    ),
                                                    3u8,
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            2i32 => {
                if ({
                    let __t110: u32 = 0x555680u32;
                    (m.call(0x2f7640, &[rt::sx(__t110)], &[]).0 as i32)
                } != 0)
                {
                    break 's0;
                }
                if ({
                    let __t111: u32 = 0x503b40u32;
                    (m.call(0x21e8e0, &[rt::sx(__t111)], &[]).0 as u32)
                } != 0)
                {
                    break 's0;
                }
                let _ = {
                    let __t112: u32 =
                        m.r_u32(this.wrapping_add(0xfb8 /* classOMAKE_TASK::mpSpr */));
                    (m.call(0x335ac0, &[rt::sx(__t112)], &[]).0 as i32)
                };
                {
                    let __t113: u32 = 0x4ecd50u32;
                    let __t114: u8 = 3u8;
                    {
                        let _ = m.call(0x12feb0, &[rt::sx(__t113), __t114 as u64], &[]);
                    }
                };
                {
                    let __t115: u32 = 0x4ecd50u32;
                    let __t116: u8 = 3u8;
                    {
                        let _ = m.call(0x12ffa0, &[rt::sx(__t115), __t116 as u64], &[]);
                    }
                };
                {
                    let __t117: u32 = 0x4bf9c0u32;
                    let __t118: u8 = 12u8;
                    let __t119: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x13c030,
                            &[rt::sx(__t117), __t118 as u64, __t119 as u64],
                            &[],
                        );
                    }
                };
                let _ = {
                    let __t120: u32 =
                        m.r_u32(this.wrapping_add(0xfb8 /* classOMAKE_TASK::mpSpr */));
                    let __t124: u32 = {
                        let __t121: u32 = 0x4ecd50u32;
                        let __t122: u8 = 3u8;
                        let __t123: u32 = 0x1023u32;
                        (m.call(
                            0x12f0a0,
                            &[rt::sx(__t121), __t122 as u64, rt::sx(__t123)],
                            &[],
                        )
                        .0 as u32)
                    };
                    (m.call(0x335950, &[rt::sx(__t120), rt::sx(__t124)], &[]).0 as i32)
                };
                m.w_u8(this /* classOMAKE_TASK::mRno0 */, 1u8);
                m.w_u8(this.wrapping_add(1 /* classOMAKE_TASK::mRno1 */), 0u8);
                m.w_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 1u8);
                {
                    let __t125: u32 = 0x555680u32;
                    let __t126: u8 = 0u8;
                    let __t127: u8 = 8u8;
                    let __t128: u16 = 238u16;
                    let __t129: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                    let __t130: u16 = 0xf000u16;
                    let __t131: u32 = 0x0u32;
                    {
                        let _ = m.call(
                            0x2f7920,
                            &[
                                rt::sx(__t125),
                                __t126 as u64,
                                __t127 as u64,
                                __t128 as u64,
                                __t130 as u64,
                                rt::sx(__t131),
                            ],
                            &[__t129],
                        );
                    }
                };
            }
            3i32 => {
                if ({
                    let __t132: u32 = 0x503b40u32;
                    (m.call(0x21e8e0, &[rt::sx(__t132)], &[]).0 as u32)
                } != 0)
                {
                    break 's0;
                }
                let _ = {
                    let __t133: u32 = 0x503b40u32;
                    let __t134: u16 = 15u16;
                    let __t135: u32 = 0u32;
                    let __t136: u32 = 0u32;
                    let __t137: u8 = 255u8;
                    let __t138: u32 = 0xfffffdu32;
                    (m.call(
                        0x21e680,
                        &[
                            rt::sx(__t133),
                            __t134 as u64,
                            rt::sx(__t135),
                            rt::sx(__t136),
                            __t137 as u64,
                            rt::sx(__t138),
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                {
                    let __a = this.wrapping_add(0xfc2 /* classOMAKE_TASK::mPage */);
                    let __v = m.r_u8(this.wrapping_add(off!(classOMAKE_TASK, mPage_next)));
                    m.w_u8(__a, __v);
                }
                m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 1u8);
            }
            4i32 => {
                if ({
                    let __t139: u32 = 0x503b40u32;
                    (m.call(0x21e8e0, &[rt::sx(__t139)], &[]).0 as u32)
                } != 0)
                {
                    break 's0;
                }
                m.w_u8(0x4ea140u32.wrapping_add(0xb /* classSYSTEM::mb */), 0u8);
                no = (m.r_u8(this.wrapping_add(0xfc4 /* classOMAKE_TASK::mPic_no */)) as i32)
                    .wrapping_add(1i32);
                let _ = {
                    let __t140: u32 = this.wrapping_add(8 /* classOMAKE_TASK::mSpr */);
                    (m.call(0x335ac0, &[rt::sx(__t140)], &[]).0 as i32)
                };
                {
                    let __t141 = 0x4ea140u32.wrapping_add(off!(classSYSTEM, mSystem_flg));
                    {
                        let __a = __t141;
                        let __v = (m.r_u32(__t141) & 0xffff7fffu32);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __t142: u32 = 0x4ecd50u32;
                    let __t143: u8 = 9u8;
                    {
                        let _ = m.call(0x12feb0, &[rt::sx(__t142), __t143 as u64], &[]);
                    }
                };
                {
                    let __t144: u32 = 0x4ecd50u32;
                    let __t145: u8 = 9u8;
                    {
                        let _ = m.call(0x12ffa0, &[rt::sx(__t144), __t145 as u64], &[]);
                    }
                };
                m.w_u32(
                    this.wrapping_add(0xfb4 /* classOMAKE_TASK::mfb4 */),
                    0xb30000u32,
                );
                {
                    let __t146: u32 = 0x4bf9c0u32;
                    let __t147: u8 = 13u8;
                    let __t148: u8 = (no as u8);
                    {
                        let _ = m.call(
                            0x13c030,
                            &[rt::sx(__t146), __t147 as u64, __t148 as u64],
                            &[],
                        );
                    }
                };
                let _ = {
                    let __t149: u32 = this.wrapping_add(8 /* classOMAKE_TASK::mSpr */);
                    let __t153: u32 = {
                        let __t150: u32 = 0x4ecd50u32;
                        let __t151: u8 = 9u8;
                        let __t152: u32 = ((no.wrapping_shl(16u32)).wrapping_add(0x1123i32) as u32);
                        (m.call(
                            0x12f0a0,
                            &[rt::sx(__t150), __t151 as u64, rt::sx(__t152)],
                            &[],
                        )
                        .0 as u32)
                    };
                    (m.call(0x335950, &[rt::sx(__t149), rt::sx(__t153)], &[]).0 as i32)
                };
                let _ = {
                    let __t154: u32 = 0x503b40u32;
                    let __t155: u16 = 15u16;
                    let __t156: u32 = 0u32;
                    let __t157: u32 = 0u32;
                    let __t158: u8 = 255u8;
                    let __t159: u32 = 0xfffffdu32;
                    (m.call(
                        0x21e680,
                        &[
                            rt::sx(__t154),
                            __t155 as u64,
                            rt::sx(__t156),
                            rt::sx(__t157),
                            __t158 as u64,
                            rt::sx(__t159),
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 5u8);
                m.w_u8(this.wrapping_add(0xfc7 /* classOMAKE_TASK::mYes_no */), 0u8);
            }
            5i32 => {
                if ((trg & 2u32) != 0) {
                    {
                        let __t160: u32 = 0x6000400u32;
                        let __t161: u32 = (this as u32);
                        let __t162: u32 = 0x0u32;
                        let __t163: u32 = 0u32;
                        let __t164: i8 = 0i8;
                        let __t165: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t160),
                                    rt::sx(__t161),
                                    rt::sx(__t162),
                                    rt::sx(__t163),
                                    __t164 as i64 as u64,
                                    __t165 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                    let _ = {
                        let __t166: u32 = 0x503b40u32;
                        let __t167: u16 = 15u16;
                        let __t168: u32 = 0u32;
                        let __t169: u32 = 0u32;
                        let __t170: u8 = 255u8;
                        let __t171: u32 = 0xfffffdu32;
                        (m.call(
                            0x21e780,
                            &[
                                rt::sx(__t166),
                                __t167 as u64,
                                rt::sx(__t168),
                                rt::sx(__t169),
                                __t170 as u64,
                                rt::sx(__t171),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 6u8);
                } else {
                    if ((on & 0x400u32) != 0) {
                        if ((m.r_u8(this.wrapping_add(0xfc4 /* classOMAKE_TASK::mPic_no */))
                            as i32)
                            > 0i32)
                        {
                            {
                                let __a =
                                    this.wrapping_add(0xfc5 /* classOMAKE_TASK::mPic_next */);
                                let __v = ((m.r_u8(
                                    this.wrapping_add(0xfc4 /* classOMAKE_TASK::mPic_no */),
                                ) as i32)
                                    .wrapping_sub(1i32)
                                    as u8);
                                m.w_u8(__a, __v);
                            }
                        } else {
                            m.w_u8(
                                this.wrapping_add(0xfc5 /* classOMAKE_TASK::mPic_next */),
                                47u8,
                            );
                        }
                        {
                            let __t172: u32 = 0x9000400u32;
                            let __t173: u32 = (this as u32);
                            let __t174: u32 = 0x0u32;
                            let __t175: u32 = 0u32;
                            let __t176: i8 = 0i8;
                            let __t177: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t172),
                                        rt::sx(__t173),
                                        rt::sx(__t174),
                                        rt::sx(__t175),
                                        __t176 as i64 as u64,
                                        __t177 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                        let _ = {
                            let __t178: u32 = 0x503b40u32;
                            let __t179: u16 = 15u16;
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
                        m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 7u8);
                    } else {
                        if ((on & 0x800u32) != 0) {
                            if ((m.r_u8(this.wrapping_add(0xfc4 /* classOMAKE_TASK::mPic_no */))
                                as i32)
                                < 47i32)
                            {
                                {
                                    let __a = this
                                        .wrapping_add(0xfc5 /* classOMAKE_TASK::mPic_next */);
                                    let __v =
                                        ((m.r_u8(this.wrapping_add(
                                            0xfc4, /* classOMAKE_TASK::mPic_no */
                                        )) as i32)
                                            .wrapping_add(1i32)
                                            as u8);
                                    m.w_u8(__a, __v);
                                }
                            } else {
                                m.w_u8(
                                    this.wrapping_add(0xfc5 /* classOMAKE_TASK::mPic_next */),
                                    0u8,
                                );
                            }
                            {
                                let __t184: u32 = 0x9000400u32;
                                let __t185: u32 = (this as u32);
                                let __t186: u32 = 0x0u32;
                                let __t187: u32 = 0u32;
                                let __t188: i8 = 0i8;
                                let __t189: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t184),
                                            rt::sx(__t185),
                                            rt::sx(__t186),
                                            rt::sx(__t187),
                                            __t188 as i64 as u64,
                                            __t189 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                            let _ = {
                                let __t190: u32 = 0x503b40u32;
                                let __t191: u16 = 15u16;
                                let __t192: u32 = 0u32;
                                let __t193: u32 = 0u32;
                                let __t194: u8 = 255u8;
                                let __t195: u32 = 0xfffffdu32;
                                (m.call(
                                    0x21e780,
                                    &[
                                        rt::sx(__t190),
                                        __t191 as u64,
                                        rt::sx(__t192),
                                        rt::sx(__t193),
                                        __t194 as u64,
                                        rt::sx(__t195),
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            };
                            m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 7u8);
                        }
                    }
                }
                if ((trg & 1u32) != 0) {
                    {
                        let __t196 = this.wrapping_add(0xfc7 /* classOMAKE_TASK::mYes_no */);
                        {
                            let __a = __t196;
                            let __v = (((m.r_u8(__t196) as i32) ^ 1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
            }
            6i32 => {
                if ({
                    let __t197: u32 = 0x503b40u32;
                    (m.call(0x21e8e0, &[rt::sx(__t197)], &[]).0 as u32)
                } != 0)
                {
                    break 's0;
                }
                let _ = {
                    let __t198: u32 = 0x503b40u32;
                    let __t199: u16 = 15u16;
                    let __t200: u32 = 0u32;
                    let __t201: u32 = 0u32;
                    let __t202: u8 = 255u8;
                    let __t203: u32 = 0xfffffdu32;
                    (m.call(
                        0x21e680,
                        &[
                            rt::sx(__t198),
                            __t199 as u64,
                            rt::sx(__t200),
                            rt::sx(__t201),
                            __t202 as u64,
                            rt::sx(__t203),
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 1u8);
            }
            7i32 => {
                if ({
                    let __t204: u32 = 0x503b40u32;
                    (m.call(0x21e8e0, &[rt::sx(__t204)], &[]).0 as u32)
                } != 0)
                {
                    break 's0;
                }
                m.w_u8(0x4ea140u32.wrapping_add(0xb /* classSYSTEM::mb */), 0u8);
                no = (m.r_u8(this.wrapping_add(0xfc5 /* classOMAKE_TASK::mPic_next */)) as i32)
                    .wrapping_add(1i32);
                let _ = {
                    let __t205: u32 = this.wrapping_add(8 /* classOMAKE_TASK::mSpr */);
                    (m.call(0x335ac0, &[rt::sx(__t205)], &[]).0 as i32)
                };
                {
                    let __t206 = 0x4ea140u32.wrapping_add(off!(classSYSTEM, mSystem_flg));
                    {
                        let __a = __t206;
                        let __v = (m.r_u32(__t206) & 0xffff7fffu32);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __t207: u32 = 0x4ecd50u32;
                    let __t208: u8 = 9u8;
                    {
                        let _ = m.call(0x12feb0, &[rt::sx(__t207), __t208 as u64], &[]);
                    }
                };
                {
                    let __t209: u32 = 0x4ecd50u32;
                    let __t210: u8 = 9u8;
                    {
                        let _ = m.call(0x12ffa0, &[rt::sx(__t209), __t210 as u64], &[]);
                    }
                };
                m.w_u32(
                    this.wrapping_add(0xfb4 /* classOMAKE_TASK::mfb4 */),
                    0xb30000u32,
                );
                {
                    let __t211: u32 = 0x4bf9c0u32;
                    let __t212: u8 = 13u8;
                    let __t213: u8 = (no as u8);
                    {
                        let _ = m.call(
                            0x13c030,
                            &[rt::sx(__t211), __t212 as u64, __t213 as u64],
                            &[],
                        );
                    }
                };
                let _ = {
                    let __t214: u32 = this.wrapping_add(8 /* classOMAKE_TASK::mSpr */);
                    let __t218: u32 = {
                        let __t215: u32 = 0x4ecd50u32;
                        let __t216: u8 = 9u8;
                        let __t217: u32 = ((no.wrapping_shl(16u32)).wrapping_add(0x1123i32) as u32);
                        (m.call(
                            0x12f0a0,
                            &[rt::sx(__t215), __t216 as u64, rt::sx(__t217)],
                            &[],
                        )
                        .0 as u32)
                    };
                    (m.call(0x335950, &[rt::sx(__t214), rt::sx(__t218)], &[]).0 as i32)
                };
                let _ = {
                    let __t219: u32 = 0x503b40u32;
                    let __t220: u16 = 15u16;
                    let __t221: u32 = 0u32;
                    let __t222: u32 = 0u32;
                    let __t223: u8 = 255u8;
                    let __t224: u32 = 0xfffffdu32;
                    (m.call(
                        0x21e680,
                        &[
                            rt::sx(__t219),
                            __t220 as u64,
                            rt::sx(__t221),
                            rt::sx(__t222),
                            __t223 as u64,
                            rt::sx(__t224),
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                {
                    let __a = this.wrapping_add(0xfc2 /* classOMAKE_TASK::mPage */);
                    let __v = (rt::div_s32(
                        (m.r_u8(this.wrapping_add(0xfc5 /* classOMAKE_TASK::mPic_next */)) as i32),
                        6i32,
                    ) as u8);
                    m.w_u8(__a, __v);
                }
                {
                    let __a = this.wrapping_add(0xfc0 /* classOMAKE_TASK::mCol */);
                    let __v = (rt::rem_s32(
                        (m.r_u8(this.wrapping_add(0xfc5 /* classOMAKE_TASK::mPic_next */)) as i32),
                        3i32,
                    ) as u8);
                    m.w_u8(__a, __v);
                }
                {
                    let __a = this.wrapping_add(0xfc1 /* classOMAKE_TASK::mRow */);
                    let __v = (rt::rem_s32(
                        rt::div_s32(
                            (m.r_u8(this.wrapping_add(0xfc5 /* classOMAKE_TASK::mPic_next */))
                                as i32),
                            3i32,
                        ),
                        2i32,
                    ) as u8);
                    m.w_u8(__a, __v);
                }
                m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 5u8);
            }
            _ => {}
        }
    }
    {
        let __a = this.wrapping_add(0xfc4 /* classOMAKE_TASK::mPic_no */);
        let __v = (((m.r_u8(this.wrapping_add(0xfc0 /* classOMAKE_TASK::mCol */)) as i32)
            .wrapping_add(
                (m.r_u8(this.wrapping_add(0xfc1 /* classOMAKE_TASK::mRow */)) as i32)
                    .wrapping_mul(3i32),
            ))
        .wrapping_add(
            (m.r_u8(this.wrapping_add(0xfc2 /* classOMAKE_TASK::mPage */)) as i32)
                .wrapping_mul(6i32),
        ) as u8);
        m.w_u8(__a, __v);
    }
    if ((m.r_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */)) as i32) == 0i32) {
        {
            let __t225: u32 = this;
            {
                let _ = m.call(0x3fb290, &[rt::sx(__t225)], &[]);
            }
        };
    } else {
        if (((m.r_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */)) as i32) & 255i32) < 5i32) {
            {
                let __t226: u32 = this;
                {
                    let _ = m.call(0x3fa0b0, &[rt::sx(__t226)], &[]);
                }
            };
        } else {
            {
                let __t227: u32 = this;
                {
                    let _ = m.call(0x3f9d30, &[rt::sx(__t227)], &[]);
                }
            };
        }
    }
}

pub(super) fn run_3fa8a0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_main_art_3fa8a0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classOMAKE_TASK, mPage_next) == 0xfc3);
    assert!(core::mem::offset_of!(sor_types::classSYSTEM, mSystem_flg) == 0x28);
};

/// `classOMAKE_TASK::task_move` at `0x3fbd10` (596 bytes), from `c_omake_task/3fbd10_task_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_move_3fbd10(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_move_3fbd10_body(&mut m, this)
}

fn task_move_3fbd10_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this.wrapping_add(1 /* classOMAKE_TASK::mStep */)) as i32) {
            0i32 => {
                if !({
                    let __t1: u32 = 0x503b40u32;
                    (m.call(0x21e8e0, &[rt::sx(__t1)], &[]).0 as u32)
                } != 0)
                {
                    m.w_u8(0x4ea14bu32, 0u8);
                    if !(m.r_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */)) != 0) {
                        let _ = {
                            let __t2: u32 = 0x503b40u32;
                            let __t3: u16 = 30u16;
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
                    } else {
                        let _ = {
                            let __t8: u32 = 0x503b40u32;
                            let __t9: u16 = 15u16;
                            let __t10: u32 = 0u32;
                            let __t11: u32 = 0u32;
                            let __t12: u8 = 255u8;
                            let __t13: u32 = 0xfffffdu32;
                            (m.call(
                                0x21e680,
                                &[
                                    rt::sx(__t8),
                                    __t9 as u64,
                                    rt::sx(__t10),
                                    rt::sx(__t11),
                                    __t12 as u64,
                                    rt::sx(__t13),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                        if (({
                            let __t14: u32 = 0x555680u32;
                            (m.call(0x2f76a0, &[rt::sx(__t14)], &[]).0 as i32)
                        } & 4i32)
                            != 0)
                        {
                            {
                                let __t15: u32 = 0x555680u32;
                                let __t16: u8 = 1u8;
                                let __t17: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
                                {
                                    let _ =
                                        m.call(0x2f7780, &[rt::sx(__t15), __t16 as u64], &[__t17]);
                                }
                            };
                        } else {
                            {
                                let __t18: u32 = 0x555680u32;
                                let __t19: u8 = 0u8;
                                let __t20: u8 = 8u8;
                                let __t21: u16 = 238u16;
                                let __t22: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                                let __t23: u16 = 0xf000u16;
                                let __t24: u32 = 0x0u32;
                                {
                                    let _ = m.call(
                                        0x2f7920,
                                        &[
                                            rt::sx(__t18),
                                            __t19 as u64,
                                            __t20 as u64,
                                            __t21 as u64,
                                            __t23 as u64,
                                            rt::sx(__t24),
                                        ],
                                        &[__t22],
                                    );
                                }
                            };
                        }
                    }
                    m.w_u8(this /* classOMAKE_TASK::mMode */, 1u8);
                    m.w_u8(this.wrapping_add(1 /* classOMAKE_TASK::mStep */), 1u8);
                    m.w_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 0u8);
                }
            }
            1i32 => {
                's1: {
                    match (m.r_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */)) as i32) {
                        0i32 => {
                            {
                                let __t25: u32 = this;
                                {
                                    let _ = m.call(0x3fb6e0, &[rt::sx(__t25)], &[]);
                                }
                            };
                        }
                        1i32 => {
                            {
                                let __t26: u32 = this;
                                {
                                    let _ = m.call(0x3fa8a0, &[rt::sx(__t26)], &[]);
                                }
                            };
                        }
                        2i32 | 3i32 | 4i32 | 5i32 | 6i32 => {
                            {
                                let __t27: u32 = this;
                                {
                                    let _ = m.call(0x3f9160, &[rt::sx(__t27)], &[]);
                                }
                            };
                        }
                        7i32 => {
                            {
                                let __t28: u32 = this;
                                {
                                    let _ = m.call(0x3f98f0, &[rt::sx(__t28)], &[]);
                                }
                            };
                        }
                        8i32 => {
                            {
                                let __t29: u32 = this;
                                {
                                    let _ = m.call(0x3f8810, &[rt::sx(__t29)], &[]);
                                }
                            };
                        }
                        _ => {}
                    }
                }
            }
            2i32 => {
                {
                    let __t30: u32 = this;
                    {
                        let _ = m.call(0x3fb920, &[rt::sx(__t30)], &[]);
                    }
                };
            }
            3i32 => {
                's1: {
                    let __entry: usize =
                        match (m.r_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */)) as i32) {
                            0i32 => 0,
                            1i32 => 1,
                            _ => 2,
                        };
                    if __entry <= 0 {
                        m.w_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */), 1u8);
                        let _ = {
                            let __t31: u32 = 0x503b40u32;
                            let __t32: u16 = 30u16;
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
                    }
                    if __entry <= 1 {
                        if !({
                            let __t37: u32 = 0x503b40u32;
                            (m.call(0x21e8e0, &[rt::sx(__t37)], &[]).0 as u32)
                        } != 0)
                        {
                            m.w_u8(this /* classOMAKE_TASK::mMode */, 2u8);
                            m.w_u8(this.wrapping_add(1 /* classOMAKE_TASK::mStep */), 0u8);
                            m.w_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */), 0u8);
                            m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 0u8);
                            m.w_u8(0x4be2f8u32, 0u8);
                        } else {
                            {
                                let __t38: u32 = this;
                                {
                                    let _ = m.call(0x3fb290, &[rt::sx(__t38)], &[]);
                                }
                            };
                        }
                        break 's1;
                    }
                }
            }
            _ => {}
        }
    }
    {
        let __t39 = this.wrapping_add(0xfc6 /* classOMAKE_TASK::mfc6 */);
        {
            let __a = __t39;
            let __v = ((m.r_u8(__t39) as i32).wrapping_add(1i32) as u8);
            m.w_u8(__a, __v);
        }
    }
}

pub(super) fn run_3fbd10(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_move_3fbd10_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classOMAKE_TASK::task_init` at `0x3fbf70` (912 bytes), from `c_omake_task/3fbf70_task_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_init_3fbf70(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_init_3fbf70_body(&mut m, this)
}

fn task_init_3fbf70_body(m: &mut Mem<'_>, this: u32) {
    let mut i: i32 = 0i32;
    m.w_u8(this /* classOMAKE_TASK::mRno0 */, 0u8);
    m.w_u8(this.wrapping_add(1 /* classOMAKE_TASK::mRno1 */), 0u8);
    m.w_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */), 0u8);
    m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 0u8);
    {
        let __t1: u32 = 0x4bf9c0u32;
        let __t2: u8 = 1u8;
        {
            let _ = m.call(0x13c830, &[rt::sx(__t1), __t2 as u64], &[]);
        }
    };
    m.w_u32(0x4ecd44u32, 0xf85000u32);
    {
        let __t3: u32 = 0x4bd6c0u32;
        let __t4: u32 = 0x1c12000u32;
        let __t5: u32 = 0x3c9800u32;
        {
            let _ = m.call(0x12c7d0, &[rt::sx(__t3), rt::sx(__t4), rt::sx(__t5)], &[]);
        }
    };
    {
        let __t6: u32 = 0x4e69e0u32;
        {
            let _ = m.call(0x16f670, &[rt::sx(__t6)], &[]);
        }
    };
    m.w_u32(0x4ea16cu32, 0u32);
    {
        let __t7: u32 = 0x4e7490u32;
        {
            let _ = m.call(0x18fdb0, &[rt::sx(__t7)], &[]);
        }
    };
    {
        let __t8: u32 = 0x504cc0u32;
        let __t9: u32 = 2u32;
        {
            let _ = m.call(0x22cf90, &[rt::sx(__t8), rt::sx(__t9)], &[]);
        }
    };
    {
        let __t10: u32 = 0x504cc0u32;
        let __t11: u32 = 4u32;
        {
            let _ = m.call(0x22cf90, &[rt::sx(__t10), rt::sx(__t11)], &[]);
        }
    };
    m.w_u8(0x4c45b9u32, 0u8);
    m.w_u32(0x4c45c0u32, 0u32);
    m.w_u32(0x4c67e0u32, 0u32);
    {
        let __t12: u32 = 0x4c47b0u32;
        let __t13: u32 = 0x101u32;
        {
            let _ = m.call(0x1e8120, &[rt::sx(__t12), rt::sx(__t13)], &[]);
        }
    };
    {
        let __t14: u32 = 0x4c57c0u32;
        let __t15: u32 = 0x101u32;
        {
            let _ = m.call(0x1e8120, &[rt::sx(__t14), rt::sx(__t15)], &[]);
        }
    };
    {
        let __t16: u32 = 0x4c69d0u32;
        let __t17: u32 = 0x101u32;
        {
            let _ = m.call(0x1e8120, &[rt::sx(__t16), rt::sx(__t17)], &[]);
        }
    };
    {
        let __t18: u32 = 0x4c79e0u32;
        let __t19: u32 = 0x101u32;
        {
            let _ = m.call(0x1e8120, &[rt::sx(__t18), rt::sx(__t19)], &[]);
        }
    };
    {
        let __a = this.wrapping_add(0xfb8 /* classOMAKE_TASK::mpSpr */);
        let __v = {
            let __t20: u32 = 0x4bd6c0u32;
            let __t21: u32 = 0xfacu32;
            let __t22: i32 = 16i32;
            (m.call(
                0x12c6c0,
                &[rt::sx(__t20), rt::sx(__t21), __t22 as i64 as u64],
                &[],
            )
            .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    if ((m.r_u32(this.wrapping_add(0xfb8 /* classOMAKE_TASK::mpSpr */)) as u32) == 0u32) {
        m.w_u8(this /* classOMAKE_TASK::mRno0 */, 2u8);
        return;
    }
    {
        let __t23: u32 = 0x568840u32;
        {
            let _ = m.call(0x3e55a0, &[rt::sx(__t23)], &[]);
        }
    };
    let _ = {
        let __t24: u32 = 0x4f0830u32;
        let __t25: u8 = 1u8;
        let __t26: u32 = 3u32;
        (m.call(0x219580, &[rt::sx(__t24), __t25 as u64, rt::sx(__t26)], &[])
            .0 as i32)
    };
    {
        let __t27: u32 = m.r_u32(this.wrapping_add(0xfb8 /* classOMAKE_TASK::mpSpr */));
        {
            let _ = m.call(0x335ac0, &[rt::sx(__t27)], &[]);
        }
    };
    {
        let __t28: u32 = 0x4ecd50u32;
        let __t29: u8 = 3u8;
        {
            let _ = m.call(0x12feb0, &[rt::sx(__t28), __t29 as u64], &[]);
        }
    };
    {
        let __t30: u32 = 0x4ecd50u32;
        let __t31: u8 = 3u8;
        {
            let _ = m.call(0x12ffa0, &[rt::sx(__t30), __t31 as u64], &[]);
        }
    };
    {
        let __t32: u32 = 0x4bf9c0u32;
        let __t33: u8 = 12u8;
        let __t34: u8 = 0u8;
        {
            let _ = m.call(0x13c030, &[rt::sx(__t32), __t33 as u64, __t34 as u64], &[]);
        }
    };
    {
        let __t35: u32 = m.r_u32(this.wrapping_add(0xfb8 /* classOMAKE_TASK::mpSpr */));
        let __t39: u32 = {
            let __t36: u32 = 0x4ecd50u32;
            let __t37: u8 = 3u8;
            let __t38: u32 = 0x1023u32;
            (m.call(0x12f0a0, &[rt::sx(__t36), __t37 as u64, rt::sx(__t38)], &[])
                .0 as u32)
        };
        {
            let _ = m.call(0x335950, &[rt::sx(__t35), rt::sx(__t39)], &[]);
        }
    };
    m.w_u16(this.wrapping_add(0xfbe /* classOMAKE_TASK::mOpen */), 0u16);
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 6i32) {
            break;
        }
        if (!(((m.r_u16(this.wrapping_add(0xfbe /* classOMAKE_TASK::mOpen */)) as i32)
            & 0x8000i32)
            != 0)
            && (({
                let __a = (0x551400u32.wrapping_add(0x18 /* CAREER_FLAG::mFlag */)).wrapping_add(((m.r_i16(0x494bb0u32.wrapping_add((i as u32).wrapping_mul(8)) /* OMAKE_TBL::mFlag_no */) as u32).wrapping_shr(5u32)).wrapping_mul(4));
                m.r_u32(__a)
            } & (1i32.wrapping_shl(
                (((m.r_i16(
                    0x494bb0u32.wrapping_add((i as u32).wrapping_mul(8)), /* OMAKE_TBL::mFlag_no */
                ) as i32)
                    & 31i32) as u32),
            ) as u32))
                != 0))
        {
            {
                let __t40 = this.wrapping_add(0xfbe /* classOMAKE_TASK::mOpen */);
                {
                    let __a = __t40;
                    let __v = (((m.r_u16(__t40) as i32) | 0x8000i32) as u16);
                    m.w_u16(__a, __v);
                }
            }
        }
        if (({
            let __a = (0x4be200u32.wrapping_add(0x364 /* SYS_FLAG::mFlag */)).wrapping_add(
                ((m.r_i16(
                    0x494bb0u32.wrapping_add((i as u32).wrapping_mul(8)), /* OMAKE_TBL::mFlag_no */
                ) as u32)
                    .wrapping_shr(5u32))
                .wrapping_mul(4),
            );
            m.r_u32(__a)
        } & (1i32.wrapping_shl(
            (((m.r_i16(
                0x494bb0u32.wrapping_add((i as u32).wrapping_mul(8)), /* OMAKE_TBL::mFlag_no */
            ) as i32)
                & 31i32) as u32),
        ) as u32))
            != 0)
        {
            {
                let __t41 = this.wrapping_add(0xfbe /* classOMAKE_TASK::mOpen */);
                {
                    let __a = __t41;
                    let __v = (((m.r_u16(__t41) as i32)
                        | ((1i32.wrapping_shl((i as u32)) as u16) as i32))
                        as u16);
                    m.w_u16(__a, __v);
                }
            }
        }
        i = i.wrapping_add(1i32);
    }
    m.w_u8(this.wrapping_add(0xfbd /* classOMAKE_TASK::mfbd */), 0u8);
    m.w_u8(this.wrapping_add(0xfc0 /* classOMAKE_TASK::mfc0 */), 0u8);
    m.w_u8(this.wrapping_add(0xfc1 /* classOMAKE_TASK::mfc1 */), 0u8);
    m.w_u8(this.wrapping_add(0xfc2 /* classOMAKE_TASK::mfc2 */), 0u8);
    m.w_u8(this.wrapping_add(0xfc3 /* classOMAKE_TASK::mfc3 */), 0u8);
    m.w_u8(this.wrapping_add(0xfc4 /* classOMAKE_TASK::mfc4 */), 0u8);
    m.w_u8(this.wrapping_add(0xfc5 /* classOMAKE_TASK::mfc5 */), 0u8);
    m.w_u8(this.wrapping_add(0xfc6 /* classOMAKE_TASK::mfc6 */), 0u8);
    's0: {
        match (m.r_u8(0x4be318u32) as i32) {
            1i32 => {
                m.w_u8(this /* classOMAKE_TASK::mRno0 */, 1u8);
                m.w_u8(this.wrapping_add(1 /* classOMAKE_TASK::mRno1 */), 1u8);
                m.w_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */), 2u8);
                m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 0u8);
                {
                    let __a = this.wrapping_add(0xfbc /* classOMAKE_TASK::mMenu */);
                    let __v = ((m.r_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */)) as i32)
                        .wrapping_sub(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            3i32 => {
                m.w_u8(this /* classOMAKE_TASK::mRno0 */, 1u8);
                m.w_u8(this.wrapping_add(1 /* classOMAKE_TASK::mRno1 */), 1u8);
                m.w_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */), 4u8);
                m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 0u8);
                {
                    let __a = this.wrapping_add(0xfbc /* classOMAKE_TASK::mMenu */);
                    let __v = ((m.r_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */)) as i32)
                        .wrapping_sub(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            2i32 => {
                m.w_u8(this /* classOMAKE_TASK::mRno0 */, 1u8);
                m.w_u8(this.wrapping_add(1 /* classOMAKE_TASK::mRno1 */), 1u8);
                m.w_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */), 3u8);
                m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 0u8);
                {
                    let __a = this.wrapping_add(0xfbc /* classOMAKE_TASK::mMenu */);
                    let __v = ((m.r_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */)) as i32)
                        .wrapping_sub(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            4i32 => {
                m.w_u8(this /* classOMAKE_TASK::mRno0 */, 1u8);
                m.w_u8(this.wrapping_add(1 /* classOMAKE_TASK::mRno1 */), 1u8);
                m.w_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */), 5u8);
                m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 0u8);
                {
                    let __a = this.wrapping_add(0xfbc /* classOMAKE_TASK::mMenu */);
                    let __v = ((m.r_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */)) as i32)
                        .wrapping_sub(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            5i32 => {
                m.w_u8(this /* classOMAKE_TASK::mRno0 */, 1u8);
                m.w_u8(this.wrapping_add(1 /* classOMAKE_TASK::mRno1 */), 1u8);
                m.w_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */), 6u8);
                m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 0u8);
                {
                    let __a = this.wrapping_add(0xfbc /* classOMAKE_TASK::mMenu */);
                    let __v = ((m.r_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */)) as i32)
                        .wrapping_sub(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            _ => {
                m.w_u8(this /* classOMAKE_TASK::mRno0 */, 1u8);
                m.w_u8(this.wrapping_add(1 /* classOMAKE_TASK::mRno1 */), 0u8);
                m.w_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 0u8);
                m.w_u8(this.wrapping_add(0xfbc /* classOMAKE_TASK::mMenu */), 0u8);
            }
        }
    }
}

pub(super) fn run_3fbf70(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_init_3fbf70_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classOMAKE_TASK::main_loop` at `0x3fc300` (300 bytes), from `c_omake_task/3fc300_main_loop.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn main_loop_3fc300(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    main_loop_3fc300_body(&mut m, this)
}

fn main_loop_3fc300_body(m: &mut Mem<'_>, this: u32) {
    let mut i: i32 = 0i32;
    's0: {
        match (m.r_u8(this /* classOMAKE_TASK::mMode */) as i32) {
            0i32 => {
                {
                    let __t1: u32 = this;
                    {
                        let _ = m.call(0x3fbf70, &[rt::sx(__t1)], &[]);
                    }
                };
            }
            1i32 => {
                {
                    let __t2: u32 = this;
                    {
                        let _ = m.call(0x3fbd10, &[rt::sx(__t2)], &[]);
                    }
                };
            }
            _ => {
                m.w_u8(this /* classOMAKE_TASK::mMode */, 0u8);
                m.w_u8(this.wrapping_add(1 /* classOMAKE_TASK::mStep */), 0u8);
                m.w_u8(this.wrapping_add(2 /* classOMAKE_TASK::mRno2 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classOMAKE_TASK::mRno3 */), 0u8);
                i = 0i32;
                'l1: loop {
                    m.step();
                    if !(i < 5i32) {
                        break;
                    }
                    m.w_u32(0x4ea184u32.wrapping_add((i as u32).wrapping_mul(4)), 0u32);
                    m.w_u32(0x4ea170u32.wrapping_add((i as u32).wrapping_mul(4)), 0u32);
                    i = i.wrapping_add(1i32);
                }
                {
                    let __a = 0x551413u32;
                    let __v = (((m.r_u8(0x551413u32) as i32) | 46i32) as u8);
                    m.w_u8(__a, __v);
                }
                's1: {
                    match (m.r_u8(0x4be2f8u32) as i32) {
                        0i32 => {
                            {
                                let __t3: u32 = 0x4bd720u32;
                                let __t4: u32 = 0x1405c0u32;
                                {
                                    let _ = m.call(0x12e1d0, &[rt::sx(__t3), rt::sx(__t4)], &[]);
                                }
                            };
                        }
                        3i32 => {
                            m.w_u8(0x4be304u32, 0u8);
                            {
                                let __t5: u32 = 0x4bd720u32;
                                let __t6: u32 = 0x144150u32;
                                {
                                    let _ = m.call(0x12e1d0, &[rt::sx(__t5), rt::sx(__t6)], &[]);
                                }
                            };
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}

pub(super) fn run_3fc300(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        main_loop_3fc300_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `Omake_task_main` at `0x3fc430` (76 bytes), from `c_omake_task/3fc430_Omake_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn omake_task_main_3fc430(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    omake_task_main_3fc430_body(&mut m)
}

fn omake_task_main_3fc430_body(m: &mut Mem<'_>) {
    m.w_u8(0x569330u32, 0u8);
    m.w_u8(0x569330u32.wrapping_add(1), 0u8);
    m.w_u8(0x569330u32.wrapping_add(2), 0u8);
    m.w_u8(0x569330u32.wrapping_add(3), 0u8);
    'l0: while true {
        m.step();
        {
            let __t1: u32 = 0x569330u32;
            {
                let _ = m.call(0x3fc300, &[rt::sx(__t1)], &[]);
            }
        };
        {
            let __t2: u32 = 0x4bd720u32;
            let __t3: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t2), __t3 as u64], &[]);
            }
        };
    }
}

pub(super) fn run_3fc430(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        omake_task_main_3fc430_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `omake_task_main_3fc430_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_3fc430_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_3fc430_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_3fc430_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
{
            let __t1: u32 = 0x569330u32;
            {
                let _ = m.call(0x3fc300, &[rt::sx(__t1)], &[]);
            }
        };
{
            let __t2: u32 = 0x4bd720u32;
            let __t3: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t2), __t3 as u64], &[]);
            }
        };
}
}
}
// ---- end of resume variants ----
