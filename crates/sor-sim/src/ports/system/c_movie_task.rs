//! Draft translations of `c_movie_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classMOVIE_TASK::task_move_wait` at `0x308b20` (372 bytes), from `c_movie_task/308b20_task_move_wait.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_move_wait_308b20(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_move_wait_308b20_body(&mut m, this)
}

fn task_move_wait_308b20_body(m: &mut Mem<'_>, this: u32) {
    let mut mstr: u32 = 0u32;
    mstr = m.r_u32(0x4be2d4u32);
    if !(m.r_u8(this.wrapping_add(1 /* classMOVIE_TASK::mRno1 */)) != 0) {
        if !(m.r_u8(this.wrapping_add(2 /* classMOVIE_TASK::mRno2 */)) != 0) {
            {
                let __t1 = this.wrapping_add(2 /* classMOVIE_TASK::mRno2 */);
                {
                    let __a = __t1;
                    let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            m.w_u8(this.wrapping_add(5 /* classMOVIE_TASK::mTimer */), 240u8);
        }
        if (({
            let __t2 = this.wrapping_add(5 /* classMOVIE_TASK::mTimer */);
            {
                let __a = __t2;
                let __v = ((m.r_u8(__t2) as i32).wrapping_sub(1i32) as u8);
                m.w_u8(__a, __v);
            }
            let __t3: u8 = m.r_u8(__t2);
            __t3
        } as i32)
            == 0i32)
        {
            let _ = {
                let __t4: u32 = mstr;
                (m.call(0x30fd70, &[rt::sx(__t4)], &[]).0 as i32)
            };
            m.w_u8(this.wrapping_add(2 /* classMOVIE_TASK::mRno2 */), 0u8);
        } else {
            if ({
                let __t5: u32 = mstr;
                (m.call(0x30fd60, &[rt::sx(__t5)], &[]).0 as i32)
            } != 0)
            {
                return;
            }
            if ({
                let __t6: u32 = mstr;
                (m.call(0x30fd30, &[rt::sx(__t6)], &[]).0 as i32)
            } != 0)
            {
                return;
            }
        }
        {
            let __t7 = this.wrapping_add(1 /* classMOVIE_TASK::mRno1 */);
            {
                let __a = __t7;
                let __v = ((m.r_u8(__t7) as i32).wrapping_add(1i32) as u8);
                m.w_u8(__a, __v);
            }
        }
        m.w_u8(this.wrapping_add(2 /* classMOVIE_TASK::mRno2 */), 0u8);
    } else {
        {
            let __t8 = this /* classMOVIE_TASK::mRno0 */;
            {
                let __a = __t8;
                let __v = ((m.r_u8(__t8) as i32).wrapping_add(1i32) as u8);
                m.w_u8(__a, __v);
            }
        }
        {
            let __t9 = 0x551a44u32.wrapping_add(
                (rt::div_s32((m.r_u8(0x4be2dau32) as i32), 32i32) as u32).wrapping_mul(4),
            );
            {
                let __a = __t9;
                let __v = (m.r_u32(__t9)
                    | (1i32.wrapping_shl((rt::rem_s32((m.r_u8(0x4be2dau32) as i32), 32i32) as u32))
                        as u32));
                m.w_u32(__a, __v);
            }
        }
        let _ = {
            let __t10: u32 = mstr;
            (m.call(0x30fd20, &[rt::sx(__t10)], &[]).0 as i32)
        };
        let _ = {
            let __t11: i32 = 0i32;
            let __t12: i32 = 1i32;
            let __t13: i32 = 0i32;
            let __t14: i32 = 0i32;
            (m.call(
                0x281730,
                &[
                    __t11 as i64 as u64,
                    __t12 as i64 as u64,
                    __t13 as i64 as u64,
                    __t14 as i64 as u64,
                ],
                &[],
            )
            .0 as i32)
        };
        {
            let __t15: u32 = 0x555680u32;
            let __t16: u8 = (rt::div_s32(
                (m.r_u8(0x551400u32.wrapping_add(off!(classCONFIGDATA, mBgm_volume))) as i32)
                    .wrapping_mul(90i32),
                10i32,
            ) as u8);
            {
                let _ = m.call(0x2f7460, &[rt::sx(__t15), __t16 as u64], &[]);
            }
        };
    }
}

pub(super) fn run_308b20(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_move_wait_308b20_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mBgm_volume) == 0x9);
};

/// `classMOVIE_TASK::task_move` at `0x308ca0` (2424 bytes), from `c_movie_task/308ca0_task_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_move_308ca0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_move_308ca0_body(&mut m, this)
}

fn task_move_308ca0_body(m: &mut Mem<'_>, this: u32) {
    let fp = m.enter(0x20);
    let mut pPacket_data_top: u32 = 0u32;
    let mut pBuf: u32 = 0u32;
    let mut pad: u32 = 0u32;
    let mut mstr: u32 = 0u32;
    let mut x: i16 = 0i16;
    let mut x_2: i16 = 0i16;
    mstr = m.r_u32(0x4be2d4u32);
    if ((((m.r_u8(mstr.wrapping_add(0xa /* __anon_rec1::mStat */)) as i32) & 2i32) != 0)
        && (((m.r_u8(mstr.wrapping_add(0xa /* __anon_rec1::mStat */)) as i32) & 4i32) != 0))
    {
        m.w_u8(0x4ea14bu32, 1u8);
        {
            let __t1: u32 = this;
            let __t2: u32 = mstr;
            task_move_308ca0__classmovie_task_subtitle(m, __t1, __t2)
        };
        if ((m.r_u32(0x12001000u32) & 0x2000u32) != 0) {
            {
                let __t3: u32 = this;
                let __t4: u32 = mstr;
                task_move_308ca0__classmovie_task_subtitle(m, __t3, __t4)
            };
        }
        'l0: loop {
            m.step();
            pBuf = {
                let __t5: u32 = m.r_u32(0x4be2d4u32);
                (m.call(0x30edc0, &[rt::sx(__t5)], &[]).0 as u32)
            };
            pPacket_data_top = {
                let __t6: u32 = 0x4ea140u32;
                let __t7: u32 = 0x16900u32;
                (m.call(0x1e8f00, &[rt::sx(__t6), rt::sx(__t7)], &[]).0 as u32)
            };
            {
                let __t8: u32 = m.r_u32(0x4be2d4u32);
                let __t9: u32 = pBuf.wrapping_add(
                    (rt::div_s32(
                        (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureHeight)))
                            as i32)
                            .wrapping_mul(
                                (m.r_u8(this.wrapping_add(0x10 /* classMOVIE_TASK::mField */))
                                    as i32)
                                    .wrapping_shl(10u32),
                            ),
                        2i32,
                    ) as u32),
                );
                let __t10: u32 = 0x555900u32;
                let __t11: u32 = pPacket_data_top;
                let __t12: i32 = 0xf00i32;
                {
                    let _ = m.call(
                        0x30ec50,
                        &[
                            rt::sx(__t8),
                            rt::sx(__t9),
                            rt::sx(__t10),
                            rt::sx(__t11),
                            __t12 as i64 as u64,
                        ],
                        &[],
                    );
                }
            };
            if (m.r_i32(mstr.wrapping_add(0x90 /* CMS_MOVIE_STREAM::mFrame */)) != 0i32) {
                {
                    let __t13: u32 = 0x4ec4f0u32;
                    let __t14: u32 = m.r_u32(0x555900u32.wrapping_add(off!(sceVif1Packet, pBase)));
                    let __t15: u32 = (m
                        .r_u32(0x555900u32.wrapping_add(off!(sceVif1Packet, pCurrent))))
                    .wrapping_sub(0x10);
                    let __t16: u32 = 2u32;
                    {
                        let _ = m.call(
                            0x21ec20,
                            &[rt::sx(__t13), rt::sx(__t14), rt::sx(__t15), rt::sx(__t16)],
                            &[],
                        );
                    }
                };
            }
            pad = m.r_u32(0x4bd2fcu32);
            if ((({
                let __a = (0x551400u32.wrapping_add(0x644 /* SYSDATA::mMovie_flag */))
                    .wrapping_add(
                        (rt::div_s32((m.r_u8(0x4be2dau32) as i32), 32i32) as u32).wrapping_mul(4),
                    );
                m.r_u32(__a)
            } & (1i32.wrapping_shl((rt::rem_s32((m.r_u8(0x4be2dau32) as i32), 32i32) as u32))
                as u32))
                != 0)
                && (m.r_u8(0x4be2dau32) != 0))
            {
                x = 0x1b4i16;
                let _ = {
                    let __t17: u32 = 0x4f0830u32;
                    let __t18: u32 = (fp + 0);
                    let __t19: u16 = 0x29bu16;
                    let __t20: u8 =
                        ((if (m.r_u8(0x551400u32.wrapping_add(0xf /* SYSDATA::mLang */)) != 0) {
                            3i32
                        } else {
                            0i32
                        }) as u8);
                    let __t21: u32 = 119u32;
                    (m.call(
                        0x218320,
                        &[
                            rt::sx(__t17),
                            rt::sx(__t18),
                            __t19 as u64,
                            __t20 as u64,
                            rt::sx(__t21),
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                x = ((x as i32).wrapping_sub(((m.r_i32((fp + 0).wrapping_add(8)) as i16) as i32))
                    as i16);
                let _ = {
                    let __t22: u32 = 0x4f0830u32;
                    let __t23: u16 = 0x29bu16;
                    let __t24: u8 =
                        ((if (m.r_u8(0x551400u32.wrapping_add(0xf /* SYSDATA::mLang */)) != 0) {
                            3i32
                        } else {
                            0i32
                        }) as u8);
                    let __t25: i16 = x;
                    let __t26: i16 = 26i16;
                    let __t27: u32 = 119u32;
                    let __t28: u32 = 0xfffffcu32;
                    let __t29: u8 = 96u8;
                    (m.call(
                        0x2183d0,
                        &[
                            rt::sx(__t22),
                            __t23 as u64,
                            __t24 as u64,
                            __t25 as i64 as u64,
                            __t26 as i64 as u64,
                            rt::sx(__t27),
                            rt::sx(__t28),
                            __t29 as u64,
                        ],
                        &[],
                    )
                    .0 as i16)
                };
                let _ = {
                    let __t30: u32 = 0x4f0830u32;
                    let __t31: u16 = 0x29bu16;
                    let __t32: u8 =
                        ((if (m.r_u8(0x551400u32.wrapping_add(0xf /* SYSDATA::mLang */)) != 0) {
                            3i32
                        } else {
                            0i32
                        }) as u8);
                    let __t33: i16 = x;
                    let __t34: i16 = 26i16;
                    let __t35: u32 = 0xc77u32;
                    let __t36: u32 = 0xfffffcu32;
                    let __t37: u8 = 96u8;
                    (m.call(
                        0x2183d0,
                        &[
                            rt::sx(__t30),
                            __t31 as u64,
                            __t32 as u64,
                            __t33 as i64 as u64,
                            __t34 as i64 as u64,
                            rt::sx(__t35),
                            rt::sx(__t36),
                            __t37 as u64,
                        ],
                        &[],
                    )
                    .0 as i16)
                };
            }
            {
                let __t38: u32 = this;
                let __t39: u32 = mstr;
                task_move_308ca0__classmovie_task_subtitle(m, __t38, __t39)
            };
            if ({
                let __t40: u32 = this;
                let __t41: u32 = mstr;
                let __t42: u32 =
                    m.r_u32(mstr.wrapping_add(0x124 /* CMS_MOVIE_STREAM::mpPicture */));
                let __t43: i32 = (m
                    .r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureHeight)))
                    as i32)
                    .wrapping_mul(
                        (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureWidth)))
                            as i32),
                    );
                task_move_308ca0__classmovie_task_next(m, __t40, __t41, __t42, __t43)
            } < 0i32)
            {
                m.w_u8(this /* classMOVIE_TASK::mRno0 */, 2u8);
                m.w_u8(this.wrapping_add(1 /* classMOVIE_TASK::mRno1 */), 0u8);
                m.w_u8(this.wrapping_add(2 /* classMOVIE_TASK::mRno2 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classMOVIE_TASK::mRno3 */), 0u8);
                break 'l0;
            }
            pad = (pad | m.r_u32(0x4bd2fcu32));
            pPacket_data_top = {
                let __t44: u32 = 0x4ea140u32;
                let __t45: u32 = 0x16900u32;
                (m.call(0x1e8f00, &[rt::sx(__t44), rt::sx(__t45)], &[]).0 as u32)
            };
            {
                let __t46: u32 = m.r_u32(0x4be2d4u32);
                let __t47: u32 = pBuf.wrapping_add(
                    (rt::div_s32(
                        (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureHeight)))
                            as i32)
                            .wrapping_mul(
                                (m.r_u8(this.wrapping_add(0x10 /* classMOVIE_TASK::mField */))
                                    as i32)
                                    .wrapping_shl(10u32),
                            ),
                        2i32,
                    ) as u32),
                );
                let __t48: u32 = 0x555900u32;
                let __t49: u32 = pPacket_data_top;
                let __t50: i32 = 0xf00i32;
                {
                    let _ = m.call(
                        0x30ec50,
                        &[
                            rt::sx(__t46),
                            rt::sx(__t47),
                            rt::sx(__t48),
                            rt::sx(__t49),
                            __t50 as i64 as u64,
                        ],
                        &[],
                    );
                }
            };
            {
                let __t51: u32 = 0x4ec4f0u32;
                let __t52: u32 = m.r_u32(0x555900u32.wrapping_add(off!(sceVif1Packet, pBase)));
                let __t53: u32 = (m.r_u32(0x555900u32.wrapping_add(off!(sceVif1Packet, pCurrent))))
                    .wrapping_sub(0x10);
                let __t54: u32 = 2u32;
                {
                    let _ = m.call(
                        0x21ec20,
                        &[rt::sx(__t51), rt::sx(__t52), rt::sx(__t53), rt::sx(__t54)],
                        &[],
                    );
                }
            };
            if (((m.r_u16(mstr.wrapping_add(0xa /* __anon_rec1::mFlag */)) as i32) & 16i32) != 0) {
                {
                    let __t55 = mstr.wrapping_add(0xa /* __anon_rec1::mFlag */);
                    {
                        let __a = __t55;
                        let __v = (((m.r_u16(__t55) as i32) | 16i32) as u16);
                        m.w_u16(__a, __v);
                    }
                }
                m.w_u8(this /* classMOVIE_TASK::mRno0 */, 2u8);
                m.w_u8(this.wrapping_add(1 /* classMOVIE_TASK::mRno1 */), 0u8);
                m.w_u8(this.wrapping_add(2 /* classMOVIE_TASK::mRno2 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classMOVIE_TASK::mRno3 */), 0u8);
                break 'l0;
            }
            if (({
                let __a = (0x551400u32.wrapping_add(0x644 /* SYSDATA::mMovie_flag */))
                    .wrapping_add(
                        (rt::div_s32((m.r_u8(0x4be2dau32) as i32), 32i32) as u32).wrapping_mul(4),
                    );
                m.r_u32(__a)
            } & (1i32.wrapping_shl((rt::rem_s32((m.r_u8(0x4be2dau32) as i32), 32i32) as u32))
                as u32))
                != 0)
            {
                if (m.r_u8(0x4be2dau32) != 0) {
                    x_2 = 0x1b4i16;
                    let _ = {
                        let __t56: u32 = 0x4f0830u32;
                        let __t57: u32 = (fp + 0x10);
                        let __t58: u16 = 0x29bu16;
                        let __t59: u8 = ((if (m
                            .r_u8(0x551400u32.wrapping_add(0xf /* SYSDATA::mLang */))
                            != 0)
                        {
                            3i32
                        } else {
                            0i32
                        }) as u8);
                        let __t60: u32 = 119u32;
                        (m.call(
                            0x218320,
                            &[
                                rt::sx(__t56),
                                rt::sx(__t57),
                                __t58 as u64,
                                __t59 as u64,
                                rt::sx(__t60),
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    x_2 = ((x_2 as i32)
                        .wrapping_sub(((m.r_i32((fp + 0x10).wrapping_add(8)) as i16) as i32))
                        as i16);
                    let _ = {
                        let __t61: u32 = 0x4f0830u32;
                        let __t62: u16 = 0x29bu16;
                        let __t63: u8 = ((if (m
                            .r_u8(0x551400u32.wrapping_add(0xf /* SYSDATA::mLang */))
                            != 0)
                        {
                            3i32
                        } else {
                            0i32
                        }) as u8);
                        let __t64: i16 = x_2;
                        let __t65: i16 = 26i16;
                        let __t66: u32 = 119u32;
                        let __t67: u32 = 0xfffffcu32;
                        let __t68: u8 = 96u8;
                        (m.call(
                            0x2183d0,
                            &[
                                rt::sx(__t61),
                                __t62 as u64,
                                __t63 as u64,
                                __t64 as i64 as u64,
                                __t65 as i64 as u64,
                                rt::sx(__t66),
                                rt::sx(__t67),
                                __t68 as u64,
                            ],
                            &[],
                        )
                        .0 as i16)
                    };
                    let _ = {
                        let __t69: u32 = 0x4f0830u32;
                        let __t70: u16 = 0x29bu16;
                        let __t71: u8 = ((if (m
                            .r_u8(0x551400u32.wrapping_add(0xf /* SYSDATA::mLang */))
                            != 0)
                        {
                            3i32
                        } else {
                            0i32
                        }) as u8);
                        let __t72: i16 = x_2;
                        let __t73: i16 = 26i16;
                        let __t74: u32 = 0xc77u32;
                        let __t75: u32 = 0xfffffcu32;
                        let __t76: u8 = 96u8;
                        (m.call(
                            0x2183d0,
                            &[
                                rt::sx(__t69),
                                __t70 as u64,
                                __t71 as u64,
                                __t72 as i64 as u64,
                                __t73 as i64 as u64,
                                rt::sx(__t74),
                                rt::sx(__t75),
                                __t76 as u64,
                            ],
                            &[],
                        )
                        .0 as i16)
                    };
                }
                if ((pad & 8u32) != 0) {
                    if !({
                        let __t77: u32 = mstr;
                        (m.call(0x30fd70, &[rt::sx(__t77)], &[]).0 as i32)
                    } != 0)
                    {
                        m.w_u8(this /* classMOVIE_TASK::mRno0 */, 2u8);
                        m.w_u8(this.wrapping_add(1 /* classMOVIE_TASK::mRno1 */), 0u8);
                        m.w_u8(this.wrapping_add(2 /* classMOVIE_TASK::mRno2 */), 0u8);
                        m.w_u8(this.wrapping_add(3 /* classMOVIE_TASK::mRno3 */), 0u8);
                    } else {
                        m.w_u8(this /* classMOVIE_TASK::mRno0 */, 2u8);
                        m.w_u8(this.wrapping_add(1 /* classMOVIE_TASK::mRno1 */), 1u8);
                        m.w_u8(this.wrapping_add(2 /* classMOVIE_TASK::mRno2 */), 0u8);
                        m.w_u8(this.wrapping_add(3 /* classMOVIE_TASK::mRno3 */), 0u8);
                    }
                    break 'l0;
                }
            }
            {
                let __t78: u32 = this;
                let __t79: u32 = mstr;
                task_move_308ca0__classmovie_task_subtitle(m, __t78, __t79)
            };
            if ({
                let __t80: u32 = this;
                let __t81: u32 = mstr;
                let __t82: u32 =
                    m.r_u32(mstr.wrapping_add(0x124 /* CMS_MOVIE_STREAM::mpPicture */));
                let __t83: i32 = (m
                    .r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureHeight)))
                    as i32)
                    .wrapping_mul(
                        (m.r_u8(mstr.wrapping_add(off!(CMS_MOVIE_STREAM, CmsMoviePictureWidth)))
                            as i32),
                    );
                task_move_308ca0__classmovie_task_next(m, __t80, __t81, __t82, __t83)
            } < 0i32)
            {
                m.w_u8(this /* classMOVIE_TASK::mRno0 */, 2u8);
                m.w_u8(this.wrapping_add(1 /* classMOVIE_TASK::mRno1 */), 0u8);
                m.w_u8(this.wrapping_add(2 /* classMOVIE_TASK::mRno2 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classMOVIE_TASK::mRno3 */), 0u8);
                break 'l0;
            }
            if ((m.r_u32(0x12001000u32) & 0x2000u32) != 0) {
                {
                    let __t84: u32 = this;
                    let __t85: u32 = mstr;
                    task_move_308ca0__classmovie_task_subtitle(m, __t84, __t85)
                };
            }
        }
        m.w_u8(0x4ea14bu32, 0u8);
    }
    m.leave(fp);
}

fn task_move_308ca0__classmovie_task_subtitle(m: &mut Mem<'_>, mut pTask: u32, mut mstr: u32) {
    let mut start: u16 = 0u16;
    let mut no: u8 = 0u8;
    no = m.r_u8(pTask.wrapping_add(0xb /* classMOVIE_TASK::mSub_no */));
    if ((no as i32) < (m.r_u8(0x53e080u32 /* MOVIE_SUBTITLE::mNum */) as i32)) {
        start = m.r_u16(
            (0x53e080u32.wrapping_add(0x82 /* MOVIE_SUBTITLE::mStart */))
                .wrapping_add((no as u32).wrapping_mul(2)),
        );
        if (!((m.r_i32(mstr.wrapping_add(0x90 /* CMS_MOVIE_STREAM::mFrame */))).wrapping_mul(2i32)
            < (start as i32))
            && (start != 0))
        {
            {
                let __a = pTask.wrapping_add(0xa /* classMOVIE_TASK::mSub_msg */);
                let __v = m.r_u8(
                    (0x53e080u32.wrapping_add(1 /* MOVIE_SUBTITLE::mMsg */))
                        .wrapping_add((no as u32)),
                );
                m.w_u8(__a, __v);
            }
            {
                let __a = pTask.wrapping_add(0xc /* classMOVIE_TASK::mSub_time */);
                let __v = (m.r_u16(
                    (0x53e080u32.wrapping_add(0x182 /* MOVIE_SUBTITLE::mTime */))
                        .wrapping_add((no as u32).wrapping_mul(2)),
                ) as i16);
                m.w_i16(__a, __v);
            }
            {
                let __t1 = pTask.wrapping_add(0xb /* classMOVIE_TASK::mSub_no */);
                {
                    let __a = __t1;
                    let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            let _ = {
                let __t2: u32 = 0x4f0830u32;
                let __t3: i16 =
                    (m.r_u8(pTask.wrapping_add(0xa /* classMOVIE_TASK::mSub_msg */)) as i16);
                let __t4: u8 = 255u8;
                let __t5: u32 = 0u32;
                (m.call(
                    0x218760,
                    &[rt::sx(__t2), __t3 as i64 as u64, __t4 as u64, rt::sx(__t5)],
                    &[],
                )
                .0 as i32)
            };
        }
    }
    if (({
        let __t6 = pTask.wrapping_add(0xc /* classMOVIE_TASK::mSub_time */);
        {
            let __a = __t6;
            let __v = ((m.r_i16(__t6) as i32).wrapping_sub(1i32) as i16);
            m.w_i16(__a, __v);
        }
        let __t7: i16 = m.r_i16(__t6);
        __t7
    } as i32)
        == 0i32)
    {
        if (m.r_i16(0x4f0830u32.wrapping_add(0x4f12 /* classMESSAGE::mPrint_flag */)) != 0) {
            m.w_i32(
                0x4f0830u32.wrapping_add(0x4f6c /* classMESSAGE::mClear */),
                1i32,
            );
        }
    }
    {
        let __t8: u32 = 0x4bd720u32;
        let __t9: u8 = 1u8;
        {
            let _ = m.call(0x12e190, &[rt::sx(__t8), __t9 as u64], &[]);
        }
    };
}

fn task_move_308ca0__classmovie_task_next(
    m: &mut Mem<'_>,
    mut pTask: u32,
    mut mstr: u32,
    mut pic: u32,
    mut size: i32,
) -> i32 {
    let mut fps: u32 = 0u32;
    let mut ret: i32 = 0i32;
    let mut get: i32 = 0i32;
    let mut field: u8 = 0u8;
    ret = 0i32;
    get = 0i32;
    fps = (m.r_u8(0x551400u32.wrapping_add(2 /* SYSDATA::mFps */)) as u32);
    field =
        (((m.r_u8(pTask.wrapping_add(0x10 /* classMOVIE_TASK::mField */)) as i32) ^ 1i32) as u8);
    m.w_u8(
        pTask.wrapping_add(0x10 /* classMOVIE_TASK::mField */),
        field,
    );
    if !(field != 0) {
        get = 1i32;
    }
    if (fps == 2u32) {
        if (({
            {
                let __t1 = pTask.wrapping_add(0xe /* classMOVIE_TASK::mFrame_cnt */);
                {
                    let __a = __t1;
                    let __v = ((m.r_u16(__t1) as i32).wrapping_add(0x7d0i32) as u16);
                    m.w_u16(__a, __v);
                }
            }
            let __t2: u16 = m.r_u16(pTask.wrapping_add(0xe /* classMOVIE_TASK::mFrame_cnt */));
            __t2
        } as i32)
            >= 0x2710i32)
        {
            {
                let __t3 = pTask.wrapping_add(0xe /* classMOVIE_TASK::mFrame_cnt */);
                {
                    let __a = __t3;
                    let __v = ((m.r_u16(__t3) as i32).wrapping_sub(0x2710i32) as u16);
                    m.w_u16(__a, __v);
                }
            }
            get = 1i32;
        }
    }
    if (get != 0) {
        ret = {
            let __t4: u32 = mstr;
            let __t5: u32 = pic;
            let __t6: i32 = size;
            (m.call(
                0x30f9f0,
                &[rt::sx(__t4), rt::sx(__t5), __t6 as i64 as u64],
                &[],
            )
            .0 as i32)
        };
    }
    return ret;
}

pub(super) fn run_308ca0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_move_308ca0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMoviePictureHeight) == 0x12d);
    assert!(core::mem::offset_of!(sor_types::CMS_MOVIE_STREAM, CmsMoviePictureWidth) == 0x12c);
    assert!(core::mem::offset_of!(sor_types::sceVif1Packet, pBase) == 0x4);
    assert!(core::mem::offset_of!(sor_types::sceVif1Packet, pCurrent) == 0x0);
};

/// `classMOVIE_TASK::task_init` at `0x309620` (548 bytes), from `c_movie_task/309620_task_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_init_309620(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_init_309620_body(&mut m, this)
}

fn task_init_309620_body(m: &mut Mem<'_>, this: u32) {
    let mut pMpeg: u32 = 0u32;
    let mut pPic: u32 = 0u32;
    let mut pBgm: u32 = 0u32;
    let mut handle: u32 = 0u32;
    handle = m.r_u32(0x4be2d4u32);
    if !(m.r_u8(this.wrapping_add(1 /* classMOVIE_TASK::mRno */)) != 0) {
        if !(m.r_u8(0x4be2dau32) != 0) {
            {
                let __a = 0x551a44u32;
                let __v = (m.r_u32(0x551a44u32) | 1u32);
                m.w_u32(__a, __v);
            }
        }
        {
            let __a = 0x4ea168u32;
            let __v = (m.r_u32(0x4ea168u32) | 0x1000u32);
            m.w_u32(__a, __v);
        }
        {
            let __t1 = this.wrapping_add(1 /* classMOVIE_TASK::mRno */);
            {
                let __a = __t1;
                let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                m.w_u8(__a, __v);
            }
        }
        m.w_i16(this.wrapping_add(0xe /* classMOVIE_TASK::me */), 0i16);
        m.w_u8(this.wrapping_add(0x10 /* classMOVIE_TASK::m10 */), 0u8);
        m.w_u8(this.wrapping_add(0x11 /* classMOVIE_TASK::m11 */), 2u8);
        pMpeg = (((m.r_u32(0x4ecd44u32)).wrapping_add(0x3ffu32) & 0xfffffc00u32) as u32);
        pPic = (((pMpeg.wrapping_add(0xb6bff) as u32) & 0xfffffc00u32) as u32);
        pBgm = (((pPic.wrapping_add(0xa7fff) as u32) & 0xffff8000u32) as u32);
        let _ = {
            let __t2: u32 = 0x551140u32;
            let __t3: u32 = pBgm.wrapping_add(0x40000);
            (m.call(0x2f0880, &[rt::sx(__t2), rt::sx(__t3)], &[]).0 as i32)
        };
        {
            let __t4: u32 = handle;
            let __t5: u32 = (((m.r_u8(0x551408u32) as i32) != 0i32) as u32);
            let __t6: u32 = pMpeg;
            let __t7: u32 = 0xc60000u32;
            let __t8: u32 = pPic;
            let __t9: u32 = 0xa0000u32;
            let __t10: u32 = pBgm;
            let __t11: u32 = 0x40000u32;
            let __t12: u32 = 0x200u32;
            let __t13: u32 = 0x140u32;
            let __t14: u32 = 0x1f8000u32;
            let __t15: u32 = 0x1000u32;
            {
                let _ = m.call(
                    0x30fbb0,
                    &[
                        rt::sx(__t4),
                        rt::sx(__t5),
                        rt::sx(__t6),
                        rt::sx(__t7),
                        rt::sx(__t8),
                        rt::sx(__t9),
                        rt::sx(__t10),
                        rt::sx(__t11),
                        rt::sx(__t12),
                        rt::sx(__t13),
                        rt::sx(__t14),
                        rt::sx(__t15),
                    ],
                    &[],
                );
            }
        };
        {
            let __t16: u32 = handle;
            let __t17: u16 = (rt::div_s32(
                (m.r_u16(0x4be2dcu32) as i32).wrapping_mul((m.r_u8(0x551409u32) as i32)),
                10i32,
            ) as u16);
            {
                let _ = m.call(0x30fb30, &[rt::sx(__t16), __t17 as u64], &[]);
            }
        };
        if ((m.r_u8(0x4be2dau32) as i32) < 30i32) {
            {
                let __t18: u32 = handle;
                let __t19: i32 = (m.r_u16(0x5558e8u32) as i32);
                let __t20: u8 = 1u8;
                {
                    let _ = m.call(
                        0x30fe00,
                        &[rt::sx(__t18), __t19 as i64 as u64, __t20 as u64],
                        &[],
                    );
                }
            };
        } else {
            {
                let __t21: u32 = handle;
                let __t22: i32 = (m.r_u16(0x5558e8u32) as i32);
                let __t23: u8 = 2u8;
                {
                    let _ = m.call(
                        0x30fe00,
                        &[rt::sx(__t21), __t22 as i64 as u64, __t23 as u64],
                        &[],
                    );
                }
            };
        }
    } else {
        if ({
            let __t24: u32 = handle;
            (m.call(0x30fdf0, &[rt::sx(__t24)], &[]).0 as i32)
        } != 0)
        {
            m.w_u8(this /* classMOVIE_TASK::mFlag */, 1u8);
            m.w_u8(this.wrapping_add(1 /* classMOVIE_TASK::mRno */), 0u8);
            m.w_u8(this.wrapping_add(2 /* classMOVIE_TASK::m2 */), 0u8);
            m.w_u8(this.wrapping_add(3 /* classMOVIE_TASK::m3 */), 0u8);
            {
                let __a = 0x4ea16cu32;
                let __v = (m.r_u32(0x4ea16cu32) | 0x20000u32);
                m.w_u32(__a, __v);
            }
            m.w_u8(this.wrapping_add(0xb /* classMOVIE_TASK::mb */), 0u8);
            m.w_i16(this.wrapping_add(0xc /* classMOVIE_TASK::mc */), 0i16);
            {
                let __t25: u32 = handle;
                {
                    let _ = m.call(0x30fde0, &[rt::sx(__t25)], &[]);
                }
            };
            {
                let __t26: u32 = this;
                {
                    let _ = m.call(0x308ca0, &[rt::sx(__t26)], &[]);
                }
            };
        }
    }
}

pub(super) fn run_309620(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_init_309620_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `Movie_task_main` at `0x309850` (280 bytes), from `c_movie_task/309850_Movie_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn movie_task_main_309850(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    movie_task_main_309850_body(&mut m)
}

fn movie_task_main_309850_body(m: &mut Mem<'_>) {
    m.w_u8(0x5558e0u32 /* classMOVIE_TASK::mRno0 */, 0u8);
    m.w_u8(
        0x5558e0u32.wrapping_add(1 /* classMOVIE_TASK::mRno1 */),
        0u8,
    );
    m.w_u8(
        0x5558e0u32.wrapping_add(2 /* classMOVIE_TASK::mRno2 */),
        0u8,
    );
    m.w_u8(
        0x5558e0u32.wrapping_add(3 /* classMOVIE_TASK::mRno3 */),
        0u8,
    );
    'l0: while true {
        m.step();
        's1: {
            match (m.r_u8(0x5558e0u32 /* classMOVIE_TASK::mRno0 */) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x5558e0u32;
                        {
                            let _ = m.call(0x309620, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    {
                        let __t2: u32 = 0x5558e0u32;
                        {
                            let _ = m.call(0x308ca0, &[rt::sx(__t2)], &[]);
                        }
                    };
                }
                2i32 => {
                    {
                        let __t3: u32 = 0x5558e0u32;
                        {
                            let _ = m.call(0x308b20, &[rt::sx(__t3)], &[]);
                        }
                    };
                }
                _ => {
                    m.w_u8(0x5558e0u32 /* classMOVIE_TASK::mRno0 */, 0u8);
                    m.w_u8(
                        0x5558e0u32.wrapping_add(1 /* classMOVIE_TASK::mRno1 */),
                        0u8,
                    );
                    m.w_u8(
                        0x5558e0u32.wrapping_add(2 /* classMOVIE_TASK::mRno2 */),
                        0u8,
                    );
                    m.w_u8(
                        0x5558e0u32.wrapping_add(3 /* classMOVIE_TASK::mRno3 */),
                        0u8,
                    );
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) & 0xfffdffffu32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __a = 0x4ea168u32;
                        let __v = (m.r_u32(0x4ea168u32) & 0xffffefffu32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __t4: u32 = 0x4bd720u32;
                        {
                            let _ = m.call(0x12e180, &[rt::sx(__t4)], &[]);
                        }
                    };
                }
            }
        }
        {
            let __t5: u32 = 0x4bd720u32;
            let __t6: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t5), __t6 as u64], &[]);
            }
        };
    }
}

pub(super) fn run_309850(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        movie_task_main_309850_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `movie_task_main_309850_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_309850_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_309850_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_309850_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
's1: {
            match (m.r_u8(0x5558e0u32 /* classMOVIE_TASK::mRno0 */) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x5558e0u32;
                        {
                            let _ = m.call(0x309620, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    {
                        let __t2: u32 = 0x5558e0u32;
                        {
                            let _ = m.call(0x308ca0, &[rt::sx(__t2)], &[]);
                        }
                    };
                }
                2i32 => {
                    {
                        let __t3: u32 = 0x5558e0u32;
                        {
                            let _ = m.call(0x308b20, &[rt::sx(__t3)], &[]);
                        }
                    };
                }
                _ => {
                    m.w_u8(0x5558e0u32 /* classMOVIE_TASK::mRno0 */, 0u8);
                    m.w_u8(
                        0x5558e0u32.wrapping_add(1 /* classMOVIE_TASK::mRno1 */),
                        0u8,
                    );
                    m.w_u8(
                        0x5558e0u32.wrapping_add(2 /* classMOVIE_TASK::mRno2 */),
                        0u8,
                    );
                    m.w_u8(
                        0x5558e0u32.wrapping_add(3 /* classMOVIE_TASK::mRno3 */),
                        0u8,
                    );
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) & 0xfffdffffu32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __a = 0x4ea168u32;
                        let __v = (m.r_u32(0x4ea168u32) & 0xffffefffu32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __t4: u32 = 0x4bd720u32;
                        {
                            let _ = m.call(0x12e180, &[rt::sx(__t4)], &[]);
                        }
                    };
                }
            }
        }
{
            let __t5: u32 = 0x4bd720u32;
            let __t6: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t5), __t6 as u64], &[]);
            }
        };
}
}
}
// ---- end of resume variants ----
