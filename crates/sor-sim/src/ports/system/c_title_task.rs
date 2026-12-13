//! Draft translations of `c_title_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classTITLE_TASK::move_to_continue` at `0x13e560` (336 bytes), from `c_title_task/13e560_move_to_continue.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_to_continue_13e560(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_to_continue_13e560_body(&mut m, this)
}

fn move_to_continue_13e560_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this.wrapping_add(2 /* classTITLE_TASK::mRno2 */)) as i32) {
            0i32 => {
                m.w_u8(this.wrapping_add(2 /* classTITLE_TASK::mRno2 */), 1u8);
                m.w_u8(0x4be307u32, 1u8);
                {
                    let __t1: u32 = 0x558580u32;
                    {
                        let _ = m.call(0x33db40, &[rt::sx(__t1)], &[]);
                    }
                };
                {
                    let __a = 0x4be304u32;
                    let __v = m.r_u8(0x559ee8u32);
                    m.w_u8(__a, __v);
                }
                {
                    let __t2: u32 = 0x555680u32;
                    let __t3: i32 = 0i32;
                    let __t4: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
                    {
                        let _ = m.call(0x2f76f0, &[rt::sx(__t2), __t3 as i64 as u64], &[__t4]);
                    }
                };
                m.w_u8(0x4ea14bu32, 1u8);
                let _ = {
                    let __t5: u32 = 0x503b40u32;
                    let __t6: u16 = 240u16;
                    let __t7: u32 = 0u32;
                    let __t8: u32 = 0u32;
                    let __t9: u8 = 0u8;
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
            1i32 => {
                if (!({
                    let __t11: u32 = 0x555680u32;
                    (m.call(0x2f7640, &[rt::sx(__t11)], &[]).0 as i32)
                } != 0)
                    && !({
                        let __t12: u32 = 0x503b40u32;
                        (m.call(0x21e8e0, &[rt::sx(__t12)], &[]).0 as u32)
                    } != 0))
                {
                    {
                        let __t13: u32 = this;
                        let __t14: u8 = 1u8;
                        {
                            let _ = m.call(0x140080, &[rt::sx(__t13), __t14 as u64], &[]);
                        }
                    };
                    if (m.r_u8(0x5528c3u32) != 0) {
                        m.w_u8(0x4ea14bu32, 0u8);
                        let _ = {
                            let __t15: u32 = 0x503b40u32;
                            let __t16: u16 = 30u16;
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
                        m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                        m.w_u8(this.wrapping_add(1 /* classTITLE_TASK::mRno1 */), 1u8);
                        m.w_u8(this.wrapping_add(2 /* classTITLE_TASK::mRno2 */), 4u8);
                        m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */), 3u8);
                        m.w_u8(this.wrapping_add(0x25 /* classTITLE_TASK::m25 */), 0u8);
                    }
                }
            }
            _ => {}
        }
    }
    {
        let __t21: u32 = this;
        let __t22: u8 = 0u8;
        let __t23: u8 = 0u8;
        {
            let _ = m.call(0x13da70, &[rt::sx(__t21), __t22 as u64, __t23 as u64], &[]);
        }
    };
}

pub(super) fn run_13e560(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_to_continue_13e560_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classTITLE_TASK::move_opmovie` at `0x13e6b0` (672 bytes), from `c_title_task/13e6b0_move_opmovie.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_opmovie_13e6b0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_opmovie_13e6b0_body(&mut m, this)
}

fn move_opmovie_13e6b0_body(m: &mut Mem<'_>, this: u32) {
    let mut idx: i32 = 0i32;
    let mut timer: i32 = 0i32;
    idx = 0i32;
    timer = 0i32;
    's0: {
        let __entry: usize =
            match (m.r_u8(this.wrapping_add(2 /* classTITLE_TASK::mRno2 */)) as i32) {
                0i32 => 0,
                1i32 => 1,
                2i32 => 2,
                3i32 => 3,
                4i32 => 4,
                _ => 5,
            };
        if __entry <= 0 {
            {
                let __t1 = this.wrapping_add(2 /* classTITLE_TASK::mRno2 */);
                {
                    let __a = __t1;
                    let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            let _ = {
                let __t2: u32 = 0x503b40u32;
                let __t3: u16 = 1u16;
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
        }
        if __entry <= 1 {
            {
                let __t8: i32 = 1i32;
                {
                    let _ = m.call(0x229d50, &[__t8 as i64 as u64], &[]);
                }
            };
            {
                let __t9 = this.wrapping_add(2 /* classTITLE_TASK::mRno2 */);
                {
                    let __a = __t9;
                    let __v = ((m.r_u8(__t9) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            m.w_u8(0x4be2dau32, 0u8);
            m.w_i16(0x5558e8u32, 0i16);
            m.w_u8(0x53e080u32, 0u8);
            m.w_i16(0x53e444u32, 0i16);
            {
                let __a = 0x4be2dcu32;
                let __v = m.r_u16(0x4698e0u32);
                m.w_u16(__a, __v);
            }
            {
                let __t10: u32 = 0x4bd720u32;
                let __t11: u8 = 4u8;
                {
                    let _ = m.call(0x12e130, &[rt::sx(__t10), __t11 as u64], &[]);
                }
            };
            {
                let __t12: u32 = 0x4bd720u32;
                let __t13: u8 = 4u8;
                let __t14: u32 = 0x309850u32;
                {
                    let _ = m.call(0x12e1f0, &[rt::sx(__t12), __t13 as u64, rt::sx(__t14)], &[]);
                }
            };
        }
        if __entry <= 2 {
            {
                let __t15 = this.wrapping_add(2 /* classTITLE_TASK::mRno2 */);
                {
                    let __a = __t15;
                    let __v = ((m.r_u8(__t15) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            {
                let __t16: u32 = 0x4bd720u32;
                let __t17: u8 = 3u8;
                {
                    let _ = m.call(0x12e190, &[rt::sx(__t16), __t17 as u64], &[]);
                }
            };
            'l1: while ({
                let __t18: u32 = 0x4bd720u32;
                let __t19: u32 = 4u32;
                (m.call(0x12e0e0, &[rt::sx(__t18), rt::sx(__t19)], &[]).0 as u32)
            } != 0)
            {
                m.step();
                if ((m.r_i16(0x428370u32.wrapping_add((idx as u32).wrapping_mul(2))) as i32)
                    >= 0i32)
                {
                    if (timer == 0i32) {
                        if ((m.r_i16(0x428370u32.wrapping_add((idx as u32).wrapping_mul(2)))
                            as i32)
                            < {
                                let __a = (m.r_u32(0x4be2d4u32))
                                    .wrapping_add(0x90 /* MOVIE_WORK::mFrame */);
                                m.r_i32(__a)
                            })
                        {
                            timer = (m.r_i16(
                                0x428370u32.wrapping_add(
                                    ({
                                        idx = idx.wrapping_add(1i32);
                                        let __t20: i32 = idx;
                                        __t20
                                    } as u32)
                                        .wrapping_mul(2),
                                ),
                            ) as i32)
                                .wrapping_mul(2i32);
                            {
                                let __t21: u32 = 0x4f0830u32;
                                let __t23: i16 = m.r_i16(
                                    0x428370u32.wrapping_add(
                                        ({
                                            idx = idx.wrapping_add(1i32);
                                            let __t22: i32 = idx;
                                            __t22
                                        } as u32)
                                            .wrapping_mul(2),
                                    ),
                                );
                                let __t24: u8 = ((if (m.r_u8(
                                    0x551400u32.wrapping_add(off!(classCONFIGDATA, mMess_type)),
                                ) != 0)
                                {
                                    4i32
                                } else {
                                    1i32
                                }) as u8);
                                let __t25: u32 = 0u32;
                                {
                                    let _ = m.call(
                                        0x218760,
                                        &[
                                            rt::sx(__t21),
                                            __t23 as i64 as u64,
                                            __t24 as u64,
                                            rt::sx(__t25),
                                        ],
                                        &[],
                                    );
                                }
                            };
                        }
                    } else {
                        if ({
                            timer = timer.wrapping_sub(1i32);
                            let __t26: i32 = timer;
                            __t26
                        } <= 0i32)
                        {
                            timer = 0i32;
                            idx = idx.wrapping_add(1i32);
                            if (m.r_i16(0x4f5742u32) != 0) {
                                m.w_i32(0x4f579cu32, 1i32);
                            }
                        }
                    }
                }
                {
                    let __t27: u32 = 0x4bd720u32;
                    let __t28: u8 = 1u8;
                    {
                        let _ = m.call(0x12e190, &[rt::sx(__t27), __t28 as u64], &[]);
                    }
                };
            }
            if (m.r_i16(0x4f5742u32) != 0) {
                m.w_i32(0x4f579cu32, 1i32);
            }
            break 's0;
        }
        if __entry <= 3 {
            {
                let __t29 = this.wrapping_add(2 /* classTITLE_TASK::mRno2 */);
                {
                    let __a = __t29;
                    let __v = ((m.r_u8(__t29) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            break 's0;
        }
        if __entry <= 4 {
            if !({
                let __t30: u32 = 0x503b40u32;
                (m.call(0x21e8e0, &[rt::sx(__t30)], &[]).0 as u32)
            } != 0)
            {
                m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                m.w_u8(this.wrapping_add(1 /* classTITLE_TASK::mRno1 */), 1u8);
                m.w_u8(this.wrapping_add(2 /* classTITLE_TASK::mRno2 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */), 0u8);
                {
                    let __t31: u32 = 0x4bd720u32;
                    let __t32: u8 = 4u8;
                    {
                        let _ = m.call(0x12e130, &[rt::sx(__t31), __t32 as u64], &[]);
                    }
                };
                {
                    let __t33: u32 = 0x4bd720u32;
                    let __t34: u8 = 4u8;
                    let __t35: u32 = 0x2f8060u32;
                    {
                        let _ =
                            m.call(0x12e1f0, &[rt::sx(__t33), __t34 as u64, rt::sx(__t35)], &[]);
                    }
                };
            }
            break 's0;
        }
    }
}

pub(super) fn run_13e6b0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_opmovie_13e6b0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classCONFIGDATA, mMess_type) == 0xf);
};

/// `classTITLE_TASK::move_main` at `0x13e950` (3376 bytes), from `c_title_task/13e950_move_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_main_13e950(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_main_13e950_body(&mut m, this)
}

fn move_main_13e950_body(m: &mut Mem<'_>, this: u32) {
    let mut dfc_id: i32 = 0i32;
    let mut trg: u32 = 0u32;
    let mut rep: u32 = 0u32;
    trg = m.r_u32(0x4bd318u32);
    rep = m.r_u32(0x4bd31cu32);
    's0: {
        match (m.r_u8(this.wrapping_add(2 /* classTITLE_TASK::mRno2 */)) as i32) {
            0i32 => {
                's1: {
                    match (m.r_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */)) as i32) {
                        0i32 => {
                            m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */), 1u8);
                            let _ = {
                                let __t1: u32 = 0x503b40u32;
                                let __t2: u16 = 30u16;
                                let __t3: u32 = 0u32;
                                let __t4: u32 = 0u32;
                                let __t5: u8 = 0u8;
                                let __t6: u32 = 0xfffffdu32;
                                (m.call(
                                    0x21e680,
                                    &[
                                        rt::sx(__t1),
                                        __t2 as u64,
                                        rt::sx(__t3),
                                        rt::sx(__t4),
                                        __t5 as u64,
                                        rt::sx(__t6),
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            };
                            {
                                let __t7: u32 = 0x555680u32;
                                let __t8: i32 = 0i32;
                                let __t9: i32 = 8i32;
                                let __t10: i32 = 238i32;
                                let __t11: i32 = 0xf000i32;
                                let __t12: i32 = 0i32;
                                let __t13: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                                {
                                    let _ = m.call(
                                        0x2f7920,
                                        &[
                                            rt::sx(__t7),
                                            __t8 as i64 as u64,
                                            __t9 as i64 as u64,
                                            __t10 as i64 as u64,
                                            __t11 as i64 as u64,
                                            __t12 as i64 as u64,
                                        ],
                                        &[__t13],
                                    );
                                }
                            };
                            if (((m.r_u8(0x551413u32) as i32) & 32i32) != 0) {
                                {
                                    let __a = 0x551413u32;
                                    let __v = (((m.r_u8(0x551413u32) as i32) & 209i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                                m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                m.w_u8(this.wrapping_add(1 /* classTITLE_TASK::mRno1 */), 1u8);
                                m.w_u8(this.wrapping_add(2 /* classTITLE_TASK::mRno2 */), 2u8);
                                m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */), 0u8);
                            }
                        }
                        1i32 => {
                            if !({
                                let __t14: u32 = 0x503b40u32;
                                (m.call(0x21e8e0, &[rt::sx(__t14)], &[]).0 as u32)
                            } != 0)
                            {
                                m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                m.w_u8(this.wrapping_add(1 /* classTITLE_TASK::mRno1 */), 1u8);
                                m.w_u8(this.wrapping_add(2 /* classTITLE_TASK::mRno2 */), 1u8);
                                m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */), 0u8);
                            }
                        }
                        _ => {}
                    }
                }
                {
                    let __t15: u32 = this;
                    let __t16: u8 = 1u8;
                    let __t17: u8 = 0u8;
                    {
                        let _ = m.call(0x13da70, &[rt::sx(__t15), __t16 as u64, __t17 as u64], &[]);
                    }
                };
            }
            1i32 => {
                's1: {
                    match (m.r_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */)) as i32) {
                        0i32 => {
                            if !((m.r_u32(0x4ea170u32) & 0xffff8000u32) != 0) {
                                {
                                    let __t18 =
                                        this.wrapping_add(0x1c /* classTITLE_TASK::mTimer */);
                                    {
                                        let __a = __t18;
                                        let __v =
                                            ((m.r_i16(__t18) as i32).wrapping_add(1i32) as i16);
                                        m.w_i16(__a, __v);
                                    }
                                }
                                if ((m.r_u32(0x4bd2f4u32) & 8u32) != 0) {
                                    m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                    m.w_u8(this.wrapping_add(1 /* classTITLE_TASK::mRno1 */), 1u8);
                                    m.w_u8(this.wrapping_add(2 /* classTITLE_TASK::mRno2 */), 2u8);
                                    m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */), 0u8);
                                    m.w_i16(
                                        this.wrapping_add(0x1c /* classTITLE_TASK::mTimer */),
                                        0i16,
                                    );
                                    m.w_i8(
                                        this.wrapping_add(0x22 /* classTITLE_TASK::mCursor */),
                                        0i8,
                                    );
                                    {
                                        let __t19: u32 = 0xe00u32;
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
                                } else {
                                    if ((m.r_i16(
                                        this.wrapping_add(0x1c /* classTITLE_TASK::mTimer */),
                                    ) as i32)
                                        > 0x708i32)
                                    {
                                        {
                                            let __t25 = this
                                                .wrapping_add(3 /* classTITLE_TASK::mRno3 */);
                                            {
                                                let __a = __t25;
                                                let __v = ((m.r_u8(__t25) as i32).wrapping_add(1i32)
                                                    as u8);
                                                m.w_u8(__a, __v);
                                            }
                                        }
                                        {
                                            let __t26: u32 = 0x555680u32;
                                            let __t27: i32 = 0i32;
                                            let __t28: Ps2F32 = Ps2F32::from_bits(0x3f000000) /* 0.5 */;
                                            {
                                                let _ = m.call(
                                                    0x2f76f0,
                                                    &[rt::sx(__t26), __t27 as i64 as u64],
                                                    &[__t28],
                                                );
                                            }
                                        };
                                        let _ = {
                                            let __t29: u32 = 0x503b40u32;
                                            let __t30: u16 = 35u16;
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
                                    }
                                }
                            }
                        }
                        1i32 => {
                            if (!({
                                let __t35: u32 = 0x555680u32;
                                (m.call(0x2f7640, &[rt::sx(__t35)], &[]).0 as i32)
                            } != 0)
                                && !({
                                    let __t36: u32 = 0x503b40u32;
                                    (m.call(0x21e8e0, &[rt::sx(__t36)], &[]).0 as u32)
                                } != 0))
                            {
                                m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                m.w_u8(this.wrapping_add(1 /* classTITLE_TASK::mRno1 */), 2u8);
                                m.w_u8(this.wrapping_add(2 /* classTITLE_TASK::mRno2 */), 0u8);
                                m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */), 0u8);
                                m.w_i16(
                                    this.wrapping_add(0x1c /* classTITLE_TASK::mTimer */),
                                    0i16,
                                );
                            }
                        }
                        _ => {}
                    }
                }
                {
                    let __t37: u32 = this;
                    let __t38: u8 = 1u8;
                    let __t39: u8 = 0u8;
                    {
                        let _ = m.call(0x13da70, &[rt::sx(__t37), __t38 as u64, __t39 as u64], &[]);
                    }
                };
            }
            2i32 => {
                's1: {
                    let __entry: usize =
                        match (m.r_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */)) as i32) {
                            0i32 => 0,
                            1i32 => 1,
                            _ => 2,
                        };
                    if __entry <= 0 {
                        {
                            let __t40 = this.wrapping_add(3 /* classTITLE_TASK::mRno3 */);
                            {
                                let __a = __t40;
                                let __v = ((m.r_u8(__t40) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        {
                            let __a = this.wrapping_add(0x22 /* classTITLE_TASK::mCursor */);
                            let __v =
                                m.r_i8(this.wrapping_add(0x23 /* classTITLE_TASK::mCursor_old */));
                            m.w_i8(__a, __v);
                        }
                    }
                    if __entry <= 1 {
                        if !((m.r_u32(0x4ea170u32) & 0xffff8000u32) != 0) {
                            if ((rep & 48u32) != 0) {
                                {
                                    let __a =
                                        this.wrapping_add(0x22 /* classTITLE_TASK::mCursor */);
                                    let __v = ({
                                        let __t41: u32 = 0x4bc400u32;
                                        let __t42: i32 =
                                            (m.r_i8(this.wrapping_add(
                                                0x22, /* classTITLE_TASK::mCursor */
                                            )) as i32);
                                        let __t43: i32 = 16i32;
                                        let __t44: i32 = 32i32;
                                        let __t45: i32 = (m.r_i8(this.wrapping_add(
                                            0x26, /* classTITLE_TASK::mMenu_num */
                                        ))
                                            as i32)
                                            .wrapping_sub(1i32);
                                        let __t46: i32 = 0i32;
                                        let __t47: i32 = 1i32;
                                        let __t48: i32 = 0i32;
                                        let __t49: i64 = 0i64;
                                        (m.call(
                                            0x12c830,
                                            &[
                                                rt::sx(__t41),
                                                __t42 as i64 as u64,
                                                __t43 as i64 as u64,
                                                __t44 as i64 as u64,
                                                __t45 as i64 as u64,
                                                __t46 as i64 as u64,
                                                __t47 as i64 as u64,
                                                __t48 as i64 as u64,
                                                __t49 as u64,
                                            ],
                                            &[],
                                        )
                                        .0 as i32)
                                    } as i8);
                                    m.w_i8(__a, __v);
                                }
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
                            } else {
                                if ((trg & 65u32) != 0) {
                                    {
                                        let __a = this.wrapping_add(
                                            0x23, /* classTITLE_TASK::mCursor_old */
                                        );
                                        let __v = m.r_i8(this.wrapping_add(
                                            0x22, /* classTITLE_TASK::mCursor */
                                        ));
                                        m.w_i8(__a, __v);
                                    }
                                    {
                                        let __a = this
                                            .wrapping_add(0x27 /* classTITLE_TASK::mSelect */);
                                        let __v = {
                                            let __a = (this.wrapping_add(
                                                0x28, /* classTITLE_TASK::mMenu_tbl */
                                            ))
                                            .wrapping_add(
                                                (m.r_i8(this.wrapping_add(
                                                    0x22, /* classTITLE_TASK::mCursor */
                                                ))
                                                    as u32),
                                            );
                                            m.r_i8(__a)
                                        };
                                        m.w_i8(__a, __v);
                                    }
                                    's2: {
                                        match (m.r_i8(
                                            this.wrapping_add(
                                                0x27, /* classTITLE_TASK::mSelect */
                                            ),
                                        ) as i32)
                                        {
                                            0i32 => {
                                                if ((m.r_i8(this.wrapping_add(
                                                    0x24, /* classTITLE_TASK::mDfc_num */
                                                ))
                                                    as i32)
                                                    > 1i32)
                                                {
                                                    m.w_u8(
                                                        this, /* classTITLE_TASK::mRno0 */
                                                        1u8,
                                                    );
                                                    m.w_u8(
                                                        this.wrapping_add(
                                                            1, /* classTITLE_TASK::mRno1 */
                                                        ),
                                                        1u8,
                                                    );
                                                    m.w_u8(
                                                        this.wrapping_add(
                                                            2, /* classTITLE_TASK::mRno2 */
                                                        ),
                                                        5u8,
                                                    );
                                                    m.w_u8(
                                                        this.wrapping_add(
                                                            3, /* classTITLE_TASK::mRno3 */
                                                        ),
                                                        0u8,
                                                    );
                                                    {
                                                        let __t56: u32 = 0x4000400u32;
                                                        let __t57: u32 = (this as u32);
                                                        let __t58: u32 = 0x0u32;
                                                        let __t59: u32 = 0u32;
                                                        let __t60: i8 = 0i8;
                                                        let __t61: u8 = 0u8;
                                                        {
                                                            let _ = m.call(
                                                                0x22ba60,
                                                                &[
                                                                    rt::sx(__t56),
                                                                    rt::sx(__t57),
                                                                    rt::sx(__t58),
                                                                    rt::sx(__t59),
                                                                    __t60 as i64 as u64,
                                                                    __t61 as u64,
                                                                ],
                                                                &[],
                                                            );
                                                        }
                                                    };
                                                } else {
                                                    {
                                                        let __t62: u32 = 0xe00u32;
                                                        let __t63: u32 = (this as u32);
                                                        let __t64: u32 = 0x0u32;
                                                        let __t65: u32 = 0u32;
                                                        let __t66: i8 = 0i8;
                                                        let __t67: u8 = 0u8;
                                                        {
                                                            let _ = m.call(
                                                                0x22ba60,
                                                                &[
                                                                    rt::sx(__t62),
                                                                    rt::sx(__t63),
                                                                    rt::sx(__t64),
                                                                    rt::sx(__t65),
                                                                    __t66 as i64 as u64,
                                                                    __t67 as u64,
                                                                ],
                                                                &[],
                                                            );
                                                        }
                                                    };
                                                    m.w_u8(
                                                        this, /* classTITLE_TASK::mRno0 */
                                                        1u8,
                                                    );
                                                    m.w_u8(
                                                        this.wrapping_add(
                                                            1, /* classTITLE_TASK::mRno1 */
                                                        ),
                                                        6u8,
                                                    );
                                                    m.w_u8(
                                                        this.wrapping_add(
                                                            2, /* classTITLE_TASK::mRno2 */
                                                        ),
                                                        0u8,
                                                    );
                                                    m.w_u8(
                                                        this.wrapping_add(
                                                            3, /* classTITLE_TASK::mRno3 */
                                                        ),
                                                        0u8,
                                                    );
                                                }
                                            }
                                            1i32 => {
                                                {
                                                    let __t68: u32 = 0x2000e00u32;
                                                    let __t69: u32 = (this as u32);
                                                    let __t70: u32 = 0x0u32;
                                                    let __t71: u32 = 0u32;
                                                    let __t72: i8 = 0i8;
                                                    let __t73: u8 = 0u8;
                                                    {
                                                        let _ = m.call(
                                                            0x22ba60,
                                                            &[
                                                                rt::sx(__t68),
                                                                rt::sx(__t69),
                                                                rt::sx(__t70),
                                                                rt::sx(__t71),
                                                                __t72 as i64 as u64,
                                                                __t73 as u64,
                                                            ],
                                                            &[],
                                                        );
                                                    }
                                                };
                                                m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                                m.w_u8(
                                                    this.wrapping_add(
                                                        1, /* classTITLE_TASK::mRno1 */
                                                    ),
                                                    4u8,
                                                );
                                                m.w_u8(
                                                    this.wrapping_add(
                                                        2, /* classTITLE_TASK::mRno2 */
                                                    ),
                                                    0u8,
                                                );
                                                m.w_u8(
                                                    this.wrapping_add(
                                                        3, /* classTITLE_TASK::mRno3 */
                                                    ),
                                                    0u8,
                                                );
                                            }
                                            2i32 => {
                                                {
                                                    let __t74: u32 = 0xe00u32;
                                                    let __t75: u32 = (this as u32);
                                                    let __t76: u32 = 0x0u32;
                                                    let __t77: u32 = 0u32;
                                                    let __t78: i8 = 0i8;
                                                    let __t79: u8 = 0u8;
                                                    {
                                                        let _ = m.call(
                                                            0x22ba60,
                                                            &[
                                                                rt::sx(__t74),
                                                                rt::sx(__t75),
                                                                rt::sx(__t76),
                                                                rt::sx(__t77),
                                                                __t78 as i64 as u64,
                                                                __t79 as u64,
                                                            ],
                                                            &[],
                                                        );
                                                    }
                                                };
                                                m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                                m.w_u8(
                                                    this.wrapping_add(
                                                        1, /* classTITLE_TASK::mRno1 */
                                                    ),
                                                    1u8,
                                                );
                                                m.w_u8(
                                                    this.wrapping_add(
                                                        2, /* classTITLE_TASK::mRno2 */
                                                    ),
                                                    4u8,
                                                );
                                                m.w_u8(
                                                    this.wrapping_add(
                                                        3, /* classTITLE_TASK::mRno3 */
                                                    ),
                                                    0u8,
                                                );
                                            }
                                            3i32 => {
                                                {
                                                    let __t80: u32 = 0x4000400u32;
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
                                                m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                                m.w_u8(
                                                    this.wrapping_add(
                                                        1, /* classTITLE_TASK::mRno1 */
                                                    ),
                                                    1u8,
                                                );
                                                m.w_u8(
                                                    this.wrapping_add(
                                                        2, /* classTITLE_TASK::mRno2 */
                                                    ),
                                                    3u8,
                                                );
                                                m.w_u8(
                                                    this.wrapping_add(
                                                        3, /* classTITLE_TASK::mRno3 */
                                                    ),
                                                    0u8,
                                                );
                                            }
                                            4i32 => {
                                                if ((m.r_i8(this.wrapping_add(
                                                    0x24, /* classTITLE_TASK::mDfc_num */
                                                ))
                                                    as i32)
                                                    > 1i32)
                                                {
                                                    m.w_u8(
                                                        this, /* classTITLE_TASK::mRno0 */
                                                        1u8,
                                                    );
                                                    m.w_u8(
                                                        this.wrapping_add(
                                                            1, /* classTITLE_TASK::mRno1 */
                                                        ),
                                                        1u8,
                                                    );
                                                    m.w_u8(
                                                        this.wrapping_add(
                                                            2, /* classTITLE_TASK::mRno2 */
                                                        ),
                                                        5u8,
                                                    );
                                                    m.w_u8(
                                                        this.wrapping_add(
                                                            3, /* classTITLE_TASK::mRno3 */
                                                        ),
                                                        0u8,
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
                                                } else {
                                                    {
                                                        let __t92: u32 = 0xe00u32;
                                                        let __t93: u32 = (this as u32);
                                                        let __t94: u32 = 0x0u32;
                                                        let __t95: u32 = 0u32;
                                                        let __t96: i8 = 0i8;
                                                        let __t97: u8 = 0u8;
                                                        {
                                                            let _ = m.call(
                                                                0x22ba60,
                                                                &[
                                                                    rt::sx(__t92),
                                                                    rt::sx(__t93),
                                                                    rt::sx(__t94),
                                                                    rt::sx(__t95),
                                                                    __t96 as i64 as u64,
                                                                    __t97 as u64,
                                                                ],
                                                                &[],
                                                            );
                                                        }
                                                    };
                                                    m.w_u8(
                                                        this, /* classTITLE_TASK::mRno0 */
                                                        1u8,
                                                    );
                                                    m.w_u8(
                                                        this.wrapping_add(
                                                            1, /* classTITLE_TASK::mRno1 */
                                                        ),
                                                        8u8,
                                                    );
                                                    m.w_u8(
                                                        this.wrapping_add(
                                                            2, /* classTITLE_TASK::mRno2 */
                                                        ),
                                                        0u8,
                                                    );
                                                    m.w_u8(
                                                        this.wrapping_add(
                                                            3, /* classTITLE_TASK::mRno3 */
                                                        ),
                                                        0u8,
                                                    );
                                                }
                                            }
                                            5i32 => {
                                                {
                                                    let __t98: u32 = 0x4000400u32;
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
                                                m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                                m.w_u8(
                                                    this.wrapping_add(
                                                        1, /* classTITLE_TASK::mRno1 */
                                                    ),
                                                    9u8,
                                                );
                                                m.w_u8(
                                                    this.wrapping_add(
                                                        2, /* classTITLE_TASK::mRno2 */
                                                    ),
                                                    0u8,
                                                );
                                                m.w_u8(
                                                    this.wrapping_add(
                                                        3, /* classTITLE_TASK::mRno3 */
                                                    ),
                                                    0u8,
                                                );
                                            }
                                            6i32 => {
                                                {
                                                    let __t104: u32 = 0x4000400u32;
                                                    let __t105: u32 = (this as u32);
                                                    let __t106: u32 = 0x0u32;
                                                    let __t107: u32 = 0u32;
                                                    let __t108: i8 = 0i8;
                                                    let __t109: u8 = 0u8;
                                                    {
                                                        let _ = m.call(
                                                            0x22ba60,
                                                            &[
                                                                rt::sx(__t104),
                                                                rt::sx(__t105),
                                                                rt::sx(__t106),
                                                                rt::sx(__t107),
                                                                __t108 as i64 as u64,
                                                                __t109 as u64,
                                                            ],
                                                            &[],
                                                        );
                                                    }
                                                };
                                                m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                                m.w_u8(
                                                    this.wrapping_add(
                                                        1, /* classTITLE_TASK::mRno1 */
                                                    ),
                                                    7u8,
                                                );
                                                m.w_u8(
                                                    this.wrapping_add(
                                                        2, /* classTITLE_TASK::mRno2 */
                                                    ),
                                                    0u8,
                                                );
                                                m.w_u8(
                                                    this.wrapping_add(
                                                        3, /* classTITLE_TASK::mRno3 */
                                                    ),
                                                    0u8,
                                                );
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                            }
                        }
                        break 's1;
                    }
                }
                {
                    let __t110: u32 = this;
                    let __t111: u8 = 2u8;
                    let __t112: u8 =
                        (m.r_i8(this.wrapping_add(0x22 /* classTITLE_TASK::mCursor */)) as u8);
                    {
                        let _ = m.call(
                            0x13da70,
                            &[rt::sx(__t110), __t111 as u64, __t112 as u64],
                            &[],
                        );
                    }
                };
            }
            3i32 => {
                's1: {
                    let __entry: usize =
                        match (m.r_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */)) as i32) {
                            0i32 => 0,
                            1i32 => 1,
                            2i32 => 2,
                            3i32 => 3,
                            _ => 4,
                        };
                    if __entry <= 0 {
                        m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */), 1u8);
                        let _ = {
                            let __t113: u32 = 0x503b40u32;
                            let __t114: u16 = 10u16;
                            let __t115: u32 = 0u32;
                            let __t116: u32 = 0u32;
                            let __t117: u8 = 255u8;
                            let __t118: u32 = 0xfffffdu32;
                            (m.call(
                                0x21e780,
                                &[
                                    rt::sx(__t113),
                                    __t114 as u64,
                                    rt::sx(__t115),
                                    rt::sx(__t116),
                                    __t117 as u64,
                                    rt::sx(__t118),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    if __entry <= 1 {
                        if !({
                            let __t119: u32 = 0x503b40u32;
                            (m.call(0x21e8e0, &[rt::sx(__t119)], &[]).0 as u32)
                        } != 0)
                        {
                            m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */), 2u8);
                        }
                        {
                            let __t120: u32 = this;
                            let __t121: u8 = 2u8;
                            let __t122: u8 = (m
                                .r_i8(this.wrapping_add(0x22 /* classTITLE_TASK::mCursor */))
                                as u8);
                            {
                                let _ = m.call(
                                    0x13da70,
                                    &[rt::sx(__t120), __t121 as u64, __t122 as u64],
                                    &[],
                                );
                            }
                        };
                        break 's1;
                    }
                    if __entry <= 2 {
                        m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */), 3u8);
                        let _ = {
                            let __t123: u32 = 0x503b40u32;
                            let __t124: u16 = 0u16;
                            let __t125: u32 = 0u32;
                            let __t126: u32 = 0u32;
                            let __t127: u8 = 255u8;
                            let __t128: u32 = 0xfffffdu32;
                            (m.call(
                                0x21e680,
                                &[
                                    rt::sx(__t123),
                                    __t124 as u64,
                                    rt::sx(__t125),
                                    rt::sx(__t126),
                                    __t127 as u64,
                                    rt::sx(__t128),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    if __entry <= 3 {
                        if ({
                            let __t129: u32 = 0x550140u32;
                            let __t130: i32 = 2i32;
                            (m.call(0x2ee2a0, &[rt::sx(__t129), __t130 as i64 as u64], &[])
                                .0 as i32)
                        } == 1i32)
                        {
                            {
                                let __t131: u32 = 0x7000400u32;
                                let __t132: u32 = (this as u32);
                                let __t133: u32 = 0x0u32;
                                let __t134: u32 = 0u32;
                                let __t135: i8 = 0i8;
                                let __t136: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t131),
                                            rt::sx(__t132),
                                            rt::sx(__t133),
                                            rt::sx(__t134),
                                            __t135 as i64 as u64,
                                            __t136 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                            m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                            m.w_u8(this.wrapping_add(1 /* classTITLE_TASK::mRno1 */), 1u8);
                            m.w_u8(this.wrapping_add(2 /* classTITLE_TASK::mRno2 */), 2u8);
                            m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */), 0u8);
                        }
                        break 's1;
                    }
                }
            }
            4i32 => {
                's1: {
                    match (m.r_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */)) as i32) {
                        0i32 => {
                            's2: {
                                match {
                                    let __t137: u32 = 0x558580u32;
                                    (m.call(0x344440, &[rt::sx(__t137)], &[]).0 as i32)
                                } {
                                    1i32 => {
                                        m.w_u8(
                                            this.wrapping_add(3 /* classTITLE_TASK::mRno3 */),
                                            2u8,
                                        );
                                        {
                                            let __a = 0x4be304u32;
                                            let __v = m.r_u8(0x559ee8u32);
                                            m.w_u8(__a, __v);
                                        }
                                        {
                                            let __t138: u32 = 0x555680u32;
                                            let __t139: i32 = 0i32;
                                            let __t140: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
                                            {
                                                let _ = m.call(
                                                    0x2f76f0,
                                                    &[rt::sx(__t138), __t139 as i64 as u64],
                                                    &[__t140],
                                                );
                                            }
                                        };
                                        m.w_u8(0x4ea14bu32, 1u8);
                                        let _ = {
                                            let __t141: u32 = 0x503b40u32;
                                            let __t142: u16 = 60u16;
                                            let __t143: u32 = 0u32;
                                            let __t144: u32 = 0u32;
                                            let __t145: u8 = 255u8;
                                            let __t146: u32 = 0xfffffdu32;
                                            (m.call(
                                                0x21e780,
                                                &[
                                                    rt::sx(__t141),
                                                    __t142 as u64,
                                                    rt::sx(__t143),
                                                    rt::sx(__t144),
                                                    __t145 as u64,
                                                    rt::sx(__t146),
                                                ],
                                                &[],
                                            )
                                            .0 as i32)
                                        };
                                    }
                                    -1i32 => {
                                        {
                                            let __t147 = this
                                                .wrapping_add(3 /* classTITLE_TASK::mRno3 */);
                                            {
                                                let __a = __t147;
                                                let __v = ((m.r_u8(__t147) as i32)
                                                    .wrapping_add(1i32)
                                                    as u8);
                                                m.w_u8(__a, __v);
                                            }
                                        }
                                        m.w_i16(
                                            this.wrapping_add(
                                                0x1c, /* classTITLE_TASK::mTimer */
                                            ),
                                            0i16,
                                        );
                                        m.w_i8(
                                            this.wrapping_add(
                                                0x22, /* classTITLE_TASK::mCursor */
                                            ),
                                            0i8,
                                        );
                                        m.w_u8(0x4ea14bu32, 1u8);
                                        let _ = {
                                            let __t148: u32 = 0x503b40u32;
                                            let __t149: u16 = 60u16;
                                            let __t150: u32 = 0u32;
                                            let __t151: u32 = 0u32;
                                            let __t152: u8 = 255u8;
                                            let __t153: u32 = 0xfffffdu32;
                                            (m.call(
                                                0x21e780,
                                                &[
                                                    rt::sx(__t148),
                                                    __t149 as u64,
                                                    rt::sx(__t150),
                                                    rt::sx(__t151),
                                                    __t152 as u64,
                                                    rt::sx(__t153),
                                                ],
                                                &[],
                                            )
                                            .0 as i32)
                                        };
                                    }
                                    _ => {}
                                }
                            }
                        }
                        1i32 => {
                            if !({
                                let __t154: u32 = 0x503b40u32;
                                (m.call(0x21e8e0, &[rt::sx(__t154)], &[]).0 as u32)
                            } != 0)
                            {
                                let _ = {
                                    let __t155: u32 = 0x503b40u32;
                                    let __t156: u16 = 30u16;
                                    let __t157: u32 = 0u32;
                                    let __t158: u32 = 0u32;
                                    let __t159: u8 = 0u8;
                                    let __t160: u32 = 0xfffffdu32;
                                    (m.call(
                                        0x21e680,
                                        &[
                                            rt::sx(__t155),
                                            __t156 as u64,
                                            rt::sx(__t157),
                                            rt::sx(__t158),
                                            __t159 as u64,
                                            rt::sx(__t160),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                                m.w_u8(0x4ea14bu32, 0u8);
                                m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                m.w_u8(this.wrapping_add(1 /* classTITLE_TASK::mRno1 */), 1u8);
                                m.w_u8(this.wrapping_add(2 /* classTITLE_TASK::mRno2 */), 2u8);
                                m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */), 0u8);
                            }
                        }
                        2i32 => {
                            if (!({
                                let __t161: u32 = 0x555680u32;
                                (m.call(0x2f7640, &[rt::sx(__t161)], &[]).0 as i32)
                            } != 0)
                                && !({
                                    let __t162: u32 = 0x503b40u32;
                                    (m.call(0x21e8e0, &[rt::sx(__t162)], &[]).0 as u32)
                                } != 0))
                            {
                                {
                                    let __t163: u32 = this;
                                    let __t164: u8 = 1u8;
                                    {
                                        let _ =
                                            m.call(0x140080, &[rt::sx(__t163), __t164 as u64], &[]);
                                    }
                                };
                                if (m.r_u8(0x5528c3u32) != 0) {
                                    m.w_u8(0x4ea14bu32, 0u8);
                                    let _ = {
                                        let __t165: u32 = 0x503b40u32;
                                        let __t166: u16 = 30u16;
                                        let __t167: u32 = 0u32;
                                        let __t168: u32 = 0u32;
                                        let __t169: u8 = 255u8;
                                        let __t170: u32 = 0xfffffdu32;
                                        (m.call(
                                            0x21e680,
                                            &[
                                                rt::sx(__t165),
                                                __t166 as u64,
                                                rt::sx(__t167),
                                                rt::sx(__t168),
                                                __t169 as u64,
                                                rt::sx(__t170),
                                            ],
                                            &[],
                                        )
                                        .0 as i32)
                                    };
                                    m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                    m.w_u8(this.wrapping_add(1 /* classTITLE_TASK::mRno1 */), 1u8);
                                    m.w_u8(this.wrapping_add(2 /* classTITLE_TASK::mRno2 */), 4u8);
                                    m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */), 3u8);
                                    m.w_u8(this.wrapping_add(0x25 /* classTITLE_TASK::m25 */), 0u8);
                                }
                            }
                        }
                        3i32 => {
                            if !({
                                let __t171: u32 = this;
                                (m.call(0x13d0d0, &[rt::sx(__t171)], &[]).0 as i32)
                            } != 0)
                            {
                                m.w_u8(0x5528c3u32, 0u8);
                                let _ = {
                                    let __t172: u32 = 0x503b40u32;
                                    let __t173: u16 = 30u16;
                                    let __t174: u32 = 0u32;
                                    let __t175: u32 = 0u32;
                                    let __t176: u8 = 255u8;
                                    let __t177: u32 = 0xfffffdu32;
                                    (m.call(
                                        0x21e780,
                                        &[
                                            rt::sx(__t172),
                                            __t173 as u64,
                                            rt::sx(__t174),
                                            rt::sx(__t175),
                                            __t176 as u64,
                                            rt::sx(__t177),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                                {
                                    let __t178 =
                                        this.wrapping_add(3 /* classTITLE_TASK::mRno3 */);
                                    {
                                        let __a = __t178;
                                        let __v =
                                            ((m.r_u8(__t178) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                            }
                        }
                        4i32 => {
                            if (!({
                                let __t179: u32 = 0x555680u32;
                                (m.call(0x2f7640, &[rt::sx(__t179)], &[]).0 as i32)
                            } != 0)
                                && !({
                                    let __t180: u32 = 0x503b40u32;
                                    (m.call(0x21e8e0, &[rt::sx(__t180)], &[]).0 as u32)
                                } != 0))
                            {
                                m.w_u8(this /* classTITLE_TASK::mRno0 */, 2u8);
                                m.w_u8(this.wrapping_add(1 /* classTITLE_TASK::mRno1 */), 0u8);
                                m.w_u8(this.wrapping_add(2 /* classTITLE_TASK::mRno2 */), 0u8);
                                m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */), 0u8);
                            }
                        }
                        _ => {}
                    }
                }
            }
            5i32 => {
                's1: {
                    let __entry: usize =
                        match (m.r_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */)) as i32) {
                            0i32 => 0,
                            1i32 => 1,
                            _ => 2,
                        };
                    if __entry <= 0 {
                        {
                            let __t181 = this.wrapping_add(3 /* classTITLE_TASK::mRno3 */);
                            {
                                let __a = __t181;
                                let __v = ((m.r_u8(__t181) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        m.w_i8(this.wrapping_add(0x22 /* classTITLE_TASK::mCursor */), 0i8);
                        dfc_id = 0i32;
                        'l2: loop {
                            m.step();
                            if !(dfc_id
                                < (m.r_i8(this.wrapping_add(0x24 /* classTITLE_TASK::mDfc_num */))
                                    as i32))
                            {
                                break;
                            }
                            if ((m.r_i8(
                                (this.wrapping_add(0x2f /* classTITLE_TASK::mDfc_tbl */))
                                    .wrapping_add((dfc_id as u32)),
                            ) as i32)
                                == 0i32)
                            {
                                m.w_i8(
                                    this.wrapping_add(0x22 /* classTITLE_TASK::mCursor */),
                                    (dfc_id as i8),
                                );
                                break 'l2;
                            }
                            dfc_id = dfc_id.wrapping_add(1i32);
                        }
                    }
                    if __entry <= 1 {
                        if ((rep & 48u32) != 0) {
                            {
                                let __a =
                                    this.wrapping_add(0x22 /* classTITLE_TASK::mCursor */);
                                let __v = ({
                                    let __t182: u32 = 0x4bc400u32;
                                    let __t183: i32 = (m.r_i8(
                                        this.wrapping_add(0x22 /* classTITLE_TASK::mCursor */),
                                    )
                                        as i32);
                                    let __t184: i32 = 16i32;
                                    let __t185: i32 = 32i32;
                                    let __t186: i32 =
                                        (m.r_i8(this.wrapping_add(
                                            0x24, /* classTITLE_TASK::mDfc_num */
                                        )) as i32)
                                            .wrapping_sub(1i32);
                                    let __t187: i32 = 0i32;
                                    let __t188: i32 = 1i32;
                                    let __t189: i32 = 0i32;
                                    let __t190: i64 = 0i64;
                                    (m.call(
                                        0x12c830,
                                        &[
                                            rt::sx(__t182),
                                            __t183 as i64 as u64,
                                            __t184 as i64 as u64,
                                            __t185 as i64 as u64,
                                            __t186 as i64 as u64,
                                            __t187 as i64 as u64,
                                            __t188 as i64 as u64,
                                            __t189 as i64 as u64,
                                            __t190 as u64,
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                } as i8);
                                m.w_i8(__a, __v);
                            }
                            {
                                let __t191: u32 = 0x3000400u32;
                                let __t192: u32 = (this as u32);
                                let __t193: u32 = 0x0u32;
                                let __t194: u32 = 0u32;
                                let __t195: i8 = 0i8;
                                let __t196: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t191),
                                            rt::sx(__t192),
                                            rt::sx(__t193),
                                            rt::sx(__t194),
                                            __t195 as i64 as u64,
                                            __t196 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                        } else {
                            if ((trg & 2u32) != 0) {
                                m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                m.w_u8(this.wrapping_add(1 /* classTITLE_TASK::mRno1 */), 1u8);
                                m.w_u8(this.wrapping_add(2 /* classTITLE_TASK::mRno2 */), 2u8);
                                m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */), 0u8);
                                {
                                    let __t197: u32 = 0x6000400u32;
                                    let __t198: u32 = (this as u32);
                                    let __t199: u32 = 0x0u32;
                                    let __t200: u32 = 0u32;
                                    let __t201: i8 = 0i8;
                                    let __t202: u8 = 0u8;
                                    {
                                        let _ = m.call(
                                            0x22ba60,
                                            &[
                                                rt::sx(__t197),
                                                rt::sx(__t198),
                                                rt::sx(__t199),
                                                rt::sx(__t200),
                                                __t201 as i64 as u64,
                                                __t202 as u64,
                                            ],
                                            &[],
                                        );
                                    }
                                };
                            } else {
                                if ((trg & 65u32) != 0) {
                                    {
                                        let __a = 0x4be304u32;
                                        let __v = ({
                                            let __a = (this.wrapping_add(
                                                0x2f, /* classTITLE_TASK::mDfc_tbl */
                                            ))
                                            .wrapping_add(
                                                (m.r_i8(this.wrapping_add(
                                                    0x22, /* classTITLE_TASK::mCursor */
                                                ))
                                                    as u32),
                                            );
                                            m.r_i8(__a)
                                        } as u8);
                                        m.w_u8(__a, __v);
                                    }
                                    if ((m.r_u32(0x551418u32) & 0x8000u32) != 0) {
                                        {
                                            let __t203: u32 = 0x4000400u32;
                                            let __t204: u32 = (this as u32);
                                            let __t205: u32 = 0x0u32;
                                            let __t206: u32 = 0u32;
                                            let __t207: i8 = 0i8;
                                            let __t208: u8 = 0u8;
                                            {
                                                let _ = m.call(
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t203),
                                                        rt::sx(__t204),
                                                        rt::sx(__t205),
                                                        rt::sx(__t206),
                                                        __t207 as i64 as u64,
                                                        __t208 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                        m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                        m.w_u8(
                                            this.wrapping_add(1 /* classTITLE_TASK::mRno1 */),
                                            1u8,
                                        );
                                        m.w_u8(
                                            this.wrapping_add(2 /* classTITLE_TASK::mRno2 */),
                                            6u8,
                                        );
                                        m.w_u8(
                                            this.wrapping_add(3 /* classTITLE_TASK::mRno3 */),
                                            0u8,
                                        );
                                    } else {
                                        if ((m.r_i8(
                                            this.wrapping_add(
                                                0x27, /* classTITLE_TASK::mSelect */
                                            ),
                                        ) as i32)
                                            == 4i32)
                                        {
                                            {
                                                let __t209: u32 = 0xe00u32;
                                                let __t210: u32 = (this as u32);
                                                let __t211: u32 = 0x0u32;
                                                let __t212: u32 = 0u32;
                                                let __t213: i8 = 0i8;
                                                let __t214: u8 = 0u8;
                                                {
                                                    let _ = m.call(
                                                        0x22ba60,
                                                        &[
                                                            rt::sx(__t209),
                                                            rt::sx(__t210),
                                                            rt::sx(__t211),
                                                            rt::sx(__t212),
                                                            __t213 as i64 as u64,
                                                            __t214 as u64,
                                                        ],
                                                        &[],
                                                    );
                                                }
                                            };
                                            m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                            m.w_u8(
                                                this.wrapping_add(
                                                    1, /* classTITLE_TASK::mRno1 */
                                                ),
                                                8u8,
                                            );
                                            m.w_u8(
                                                this.wrapping_add(
                                                    2, /* classTITLE_TASK::mRno2 */
                                                ),
                                                0u8,
                                            );
                                            m.w_u8(
                                                this.wrapping_add(
                                                    3, /* classTITLE_TASK::mRno3 */
                                                ),
                                                0u8,
                                            );
                                        } else {
                                            {
                                                let __t215: u32 = 0x2000e00u32;
                                                let __t216: u32 = (this as u32);
                                                let __t217: u32 = 0x0u32;
                                                let __t218: u32 = 0u32;
                                                let __t219: i8 = 0i8;
                                                let __t220: u8 = 0u8;
                                                {
                                                    let _ = m.call(
                                                        0x22ba60,
                                                        &[
                                                            rt::sx(__t215),
                                                            rt::sx(__t216),
                                                            rt::sx(__t217),
                                                            rt::sx(__t218),
                                                            __t219 as i64 as u64,
                                                            __t220 as u64,
                                                        ],
                                                        &[],
                                                    );
                                                }
                                            };
                                            m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                            m.w_u8(
                                                this.wrapping_add(
                                                    1, /* classTITLE_TASK::mRno1 */
                                                ),
                                                6u8,
                                            );
                                            m.w_u8(
                                                this.wrapping_add(
                                                    2, /* classTITLE_TASK::mRno2 */
                                                ),
                                                0u8,
                                            );
                                            m.w_u8(
                                                this.wrapping_add(
                                                    3, /* classTITLE_TASK::mRno3 */
                                                ),
                                                0u8,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                        break 's1;
                    }
                }
                {
                    let __t221: u32 = this;
                    let __t222: u8 = 3u8;
                    let __t223: u8 =
                        (m.r_i8(this.wrapping_add(0x22 /* classTITLE_TASK::mCursor */)) as u8);
                    {
                        let _ = m.call(
                            0x13da70,
                            &[rt::sx(__t221), __t222 as u64, __t223 as u64],
                            &[],
                        );
                    }
                };
            }
            6i32 => {
                's1: {
                    let __entry: usize =
                        match (m.r_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */)) as i32) {
                            0i32 => 0,
                            1i32 => 1,
                            _ => 2,
                        };
                    if __entry <= 0 {
                        {
                            let __t224 = this.wrapping_add(3 /* classTITLE_TASK::mRno3 */);
                            {
                                let __a = __t224;
                                let __v = ((m.r_u8(__t224) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        m.w_i8(this.wrapping_add(0x22 /* classTITLE_TASK::mCursor */), 0i8);
                    }
                    if __entry <= 1 {
                        if ((rep & 48u32) != 0) {
                            {
                                let __a =
                                    this.wrapping_add(0x22 /* classTITLE_TASK::mCursor */);
                                let __v = ({
                                    let __t225: u32 = 0x4bc400u32;
                                    let __t226: i32 = (m.r_i8(
                                        this.wrapping_add(0x22 /* classTITLE_TASK::mCursor */),
                                    )
                                        as i32);
                                    let __t227: i32 = 16i32;
                                    let __t228: i32 = 32i32;
                                    let __t229: i32 = 1i32;
                                    let __t230: i32 = 0i32;
                                    let __t231: i32 = 1i32;
                                    let __t232: i32 = 0i32;
                                    let __t233: i64 = 0i64;
                                    (m.call(
                                        0x12c830,
                                        &[
                                            rt::sx(__t225),
                                            __t226 as i64 as u64,
                                            __t227 as i64 as u64,
                                            __t228 as i64 as u64,
                                            __t229 as i64 as u64,
                                            __t230 as i64 as u64,
                                            __t231 as i64 as u64,
                                            __t232 as i64 as u64,
                                            __t233 as u64,
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                } as i8);
                                m.w_i8(__a, __v);
                            }
                            {
                                let __t234: u32 = 0x3000400u32;
                                let __t235: u32 = (this as u32);
                                let __t236: u32 = 0x0u32;
                                let __t237: u32 = 0u32;
                                let __t238: i8 = 0i8;
                                let __t239: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t234),
                                            rt::sx(__t235),
                                            rt::sx(__t236),
                                            rt::sx(__t237),
                                            __t238 as i64 as u64,
                                            __t239 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                        } else {
                            if ((trg & 2u32) != 0) {
                                m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                m.w_u8(this.wrapping_add(1 /* classTITLE_TASK::mRno1 */), 1u8);
                                m.w_u8(this.wrapping_add(2 /* classTITLE_TASK::mRno2 */), 5u8);
                                m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::mRno3 */), 0u8);
                                {
                                    let __t240: u32 = 0x6000400u32;
                                    let __t241: u32 = (this as u32);
                                    let __t242: u32 = 0x0u32;
                                    let __t243: u32 = 0u32;
                                    let __t244: i8 = 0i8;
                                    let __t245: u8 = 0u8;
                                    {
                                        let _ = m.call(
                                            0x22ba60,
                                            &[
                                                rt::sx(__t240),
                                                rt::sx(__t241),
                                                rt::sx(__t242),
                                                rt::sx(__t243),
                                                __t244 as i64 as u64,
                                                __t245 as u64,
                                            ],
                                            &[],
                                        );
                                    }
                                };
                            } else {
                                if ((trg & 65u32) != 0) {
                                    {
                                        let __a = 0x5528c1u32;
                                        let __v = m.r_i8(this.wrapping_add(
                                            0x22, /* classTITLE_TASK::mCursor */
                                        ));
                                        m.w_i8(__a, __v);
                                    }
                                    if ((m.r_i8(
                                        this.wrapping_add(0x27 /* classTITLE_TASK::mSelect */),
                                    ) as i32)
                                        == 4i32)
                                    {
                                        {
                                            let __t246: u32 = 0xe00u32;
                                            let __t247: u32 = (this as u32);
                                            let __t248: u32 = 0x0u32;
                                            let __t249: u32 = 0u32;
                                            let __t250: i8 = 0i8;
                                            let __t251: u8 = 0u8;
                                            {
                                                let _ = m.call(
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t246),
                                                        rt::sx(__t247),
                                                        rt::sx(__t248),
                                                        rt::sx(__t249),
                                                        __t250 as i64 as u64,
                                                        __t251 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                        m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                        m.w_u8(
                                            this.wrapping_add(1 /* classTITLE_TASK::mRno1 */),
                                            8u8,
                                        );
                                        m.w_u8(
                                            this.wrapping_add(2 /* classTITLE_TASK::mRno2 */),
                                            0u8,
                                        );
                                        m.w_u8(
                                            this.wrapping_add(3 /* classTITLE_TASK::mRno3 */),
                                            0u8,
                                        );
                                    } else {
                                        {
                                            let __t252: u32 = 0x2000e00u32;
                                            let __t253: u32 = (this as u32);
                                            let __t254: u32 = 0x0u32;
                                            let __t255: u32 = 0u32;
                                            let __t256: i8 = 0i8;
                                            let __t257: u8 = 0u8;
                                            {
                                                let _ = m.call(
                                                    0x22ba60,
                                                    &[
                                                        rt::sx(__t252),
                                                        rt::sx(__t253),
                                                        rt::sx(__t254),
                                                        rt::sx(__t255),
                                                        __t256 as i64 as u64,
                                                        __t257 as u64,
                                                    ],
                                                    &[],
                                                );
                                            }
                                        };
                                        m.w_u8(0x5528c3u32, 0u8);
                                        m.w_u8(this /* classTITLE_TASK::mRno0 */, 1u8);
                                        m.w_u8(
                                            this.wrapping_add(1 /* classTITLE_TASK::mRno1 */),
                                            6u8,
                                        );
                                        m.w_u8(
                                            this.wrapping_add(2 /* classTITLE_TASK::mRno2 */),
                                            0u8,
                                        );
                                        m.w_u8(
                                            this.wrapping_add(3 /* classTITLE_TASK::mRno3 */),
                                            0u8,
                                        );
                                    }
                                }
                            }
                        }
                        break 's1;
                    }
                }
                {
                    let __t258: u32 = this;
                    let __t259: u8 = 4u8;
                    let __t260: u8 =
                        (m.r_i8(this.wrapping_add(0x22 /* classTITLE_TASK::mCursor */)) as u8);
                    {
                        let _ = m.call(
                            0x13da70,
                            &[rt::sx(__t258), __t259 as u64, __t260 as u64],
                            &[],
                        );
                    }
                };
            }
            _ => {}
        }
    }
}

pub(super) fn run_13e950(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_main_13e950_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classTITLE_TASK::move_init` at `0x13f8d0` (240 bytes), from `c_title_task/13f8d0_move_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_init_13f8d0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_init_13f8d0_body(&mut m, this)
}

fn move_init_13f8d0_body(m: &mut Mem<'_>, this: u32) {
    m.w_u8(this.wrapping_add(off!(classTITLE_TASK, mTrans_flag)), 0u8);
    m.w_u8(this.wrapping_add(off!(classTITLE_TASK, mCnt8)), 0u8);
    m.w_i16(this.wrapping_add(off!(classTITLE_TASK, mTimer16)), 0i16);
    m.w_i8(this.wrapping_add(off!(classTITLE_TASK, mCursor_pos)), 0i8);
    m.w_i8(this.wrapping_add(off!(classTITLE_TASK, mSel_menu_num)), 0i8);
    m.w_u8(this.wrapping_add(off!(classTITLE_TASK, mSub_rno)), 0u8);
    {
        let __t1: u32 = 0x551400u32;
        {
            let _ = m.call(0x2f2520, &[rt::sx(__t1)], &[]);
        }
    };
    {
        let __t2: u32 = this;
        {
            let _ = m.call(0x13f680, &[rt::sx(__t2)], &[]);
        }
    };
    m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno0)), 1u8);
    m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno1)), 1u8);
    m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno2)), 0u8);
    m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno3)), 0u8);
    m.w_u8(0x4be318u32, 0u8);
    if !(((m.r_u8(0x551400u32.wrapping_add(0x13 /* classCONFIGDATA::m13 */)) as i32) & 32i32) != 0)
    {
        if (((m.r_u8(0x551400u32.wrapping_add(0x13 /* classCONFIGDATA::m13 */)) as i32) & 2i32)
            != 0)
        {
            {
                let __t3 = 0x551400u32.wrapping_add(0x13 /* classCONFIGDATA::m13 */);
                {
                    let __a = __t3;
                    let __v = (((m.r_u8(__t3) as i32) & (-3i32)) as u8);
                    m.w_u8(__a, __v);
                }
            }
            if (((m.r_u8(0x551400u32.wrapping_add(0x13 /* classCONFIGDATA::m13 */)) as i32) & 8i32)
                != 0)
            {
                {
                    let __t4 = 0x551400u32.wrapping_add(0x13 /* classCONFIGDATA::m13 */);
                    {
                        let __a = __t4;
                        let __v = (((m.r_u8(__t4) as i32) & (-9i32)) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno0)), 1u8);
                m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno1)), 1u8);
                m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno2)), 0u8);
                m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno3)), 0u8);
            } else {
                m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno0)), 1u8);
                m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno1)), 2u8);
                m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno2)), 0u8);
                m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno3)), 0u8);
            }
        } else {
            m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno0)), 1u8);
            m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno1)), 5u8);
            m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno2)), 0u8);
            m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno3)), 0u8);
        }
    }
}

pub(super) fn run_13f8d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_init_13f8d0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classTASK_MODULE, mRno0) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classTASK_MODULE, mRno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classTASK_MODULE, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classTASK_MODULE, mRno3) == 0x3);
    assert!(core::mem::offset_of!(sor_types::classTITLE_TASK, mCnt8) == 0x1e);
    assert!(core::mem::offset_of!(sor_types::classTITLE_TASK, mCursor_pos) == 0x22);
    assert!(core::mem::offset_of!(sor_types::classTITLE_TASK, mSel_menu_num) == 0x26);
    assert!(core::mem::offset_of!(sor_types::classTITLE_TASK, mSub_rno) == 0x25);
    assert!(core::mem::offset_of!(sor_types::classTITLE_TASK, mTimer16) == 0x1c);
    assert!(core::mem::offset_of!(sor_types::classTITLE_TASK, mTrans_flag) == 0x21);
};

/// `classTITLE_TASK::task_exit` at `0x13f9c0` (408 bytes), from `c_title_task/13f9c0_task_exit.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_exit_13f9c0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_exit_13f9c0_body(&mut m, this)
}

fn task_exit_13f9c0_body(m: &mut Mem<'_>, this: u32) {
    m.w_u8(this /* classTITLE_TASK::m0 */, 0u8);
    m.w_u8(this.wrapping_add(1 /* classTITLE_TASK::m1 */), 0u8);
    m.w_u8(this.wrapping_add(2 /* classTITLE_TASK::m2 */), 0u8);
    m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::m3 */), 0u8);
    if ((m.r_u32(this.wrapping_add(0x14 /* classTITLE_TASK::m14 */)) as u32) != 0u32) {
        {
            let __t1: u32 = 0x4bd6c0u32;
            let __t2: u32 = m.r_u32(this.wrapping_add(0x14 /* classTITLE_TASK::m14 */));
            {
                let _ = m.call(0x12c5c0, &[rt::sx(__t1), rt::sx(__t2)], &[]);
            }
        };
    }
    if ((m.r_u32(this.wrapping_add(0x18 /* classTITLE_TASK::m18 */)) as u32) != 0u32) {
        {
            let __t3: u32 = 0x4bd6c0u32;
            let __t4: u32 = m.r_u32(this.wrapping_add(0x18 /* classTITLE_TASK::m18 */));
            {
                let _ = m.call(0x12c5c0, &[rt::sx(__t3), rt::sx(__t4)], &[]);
            }
        };
    }
    if ((m.r_u32(this.wrapping_add(8 /* classTITLE_TASK::m8 */)) as u32) != 0u32) {
        {
            let __t5: u32 = 0x4bd6c0u32;
            let __t6: u32 = m.r_u32(this.wrapping_add(8 /* classTITLE_TASK::m8 */));
            {
                let _ = m.call(0x12c5c0, &[rt::sx(__t5), rt::sx(__t6)], &[]);
            }
        };
    }
    if ((m.r_u32(this.wrapping_add(0xc /* classTITLE_TASK::mc */)) as u32) != 0u32) {
        {
            let __t7: u32 = 0x4bd6c0u32;
            let __t8: u32 = m.r_u32(this.wrapping_add(0xc /* classTITLE_TASK::mc */));
            {
                let _ = m.call(0x12c5c0, &[rt::sx(__t7), rt::sx(__t8)], &[]);
            }
        };
    }
    's0: {
        match (m.r_u8(0x4be2f8u32) as i32) {
            2i32 => {
                m.w_u8(0x4be318u32, 0u8);
                {
                    let __t9: u32 = 0x4bd720u32;
                    let __t10: u32 = 0x2f72b0u32;
                    {
                        let _ = m.call(0x12e1d0, &[rt::sx(__t9), rt::sx(__t10)], &[]);
                    }
                };
            }
            9i32 => {
                m.w_u8(0x4be318u32, 6u8);
                {
                    let __t11: u32 = 0x4bd720u32;
                    let __t12: u32 = 0x3f7220u32;
                    {
                        let _ = m.call(0x12e1d0, &[rt::sx(__t11), rt::sx(__t12)], &[]);
                    }
                };
            }
            11i32 => {
                m.w_u8(0x4be318u32, 0u8);
                {
                    let __t13: u32 = 0x4bd720u32;
                    let __t14: u32 = 0x3fc430u32;
                    {
                        let _ = m.call(0x12e1d0, &[rt::sx(__t13), rt::sx(__t14)], &[]);
                    }
                };
            }
            12i32 => {
                m.w_u8(0x4be318u32, 0u8);
                {
                    let __t15: u32 = 0x4bd720u32;
                    let __t16: u32 = 0x3f87c0u32;
                    {
                        let _ = m.call(0x12e1d0, &[rt::sx(__t15), rt::sx(__t16)], &[]);
                    }
                };
            }
            _ => {
                m.w_u8(0x4be318u32, 0u8);
                {
                    let __t17: u32 = 0x4bd720u32;
                    let __t18: u32 = 0x144150u32;
                    {
                        let _ = m.call(0x12e1d0, &[rt::sx(__t17), rt::sx(__t18)], &[]);
                    }
                };
            }
        }
    }
}

pub(super) fn run_13f9c0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_exit_13f9c0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classTITLE_TASK::task_move` at `0x13fb60` (196 bytes), from `c_title_task/13fb60_task_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_move_13fb60(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_move_13fb60_body(&mut m, this)
}

fn task_move_13fb60_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this.wrapping_add(1 /* classTITLE_TASK::m1 */)) as i32) {
            0i32 => {
                {
                    let __t1: u32 = this;
                    {
                        let _ = m.call(0x13f8d0, &[rt::sx(__t1)], &[]);
                    }
                };
            }
            1i32 => {
                {
                    let __t2: u32 = this;
                    {
                        let _ = m.call(0x13e950, &[rt::sx(__t2)], &[]);
                    }
                };
            }
            2i32 => {
                {
                    let __t3: u32 = this;
                    {
                        let _ = m.call(0x13e6b0, &[rt::sx(__t3)], &[]);
                    }
                };
            }
            3i32 => {}
            4i32 => {
                {
                    let __t4: u32 = this;
                    {
                        let _ = m.call(0x13e560, &[rt::sx(__t4)], &[]);
                    }
                };
            }
            5i32 => {
                {
                    let __t5: u32 = this;
                    {
                        let _ = m.call(0x13e370, &[rt::sx(__t5)], &[]);
                    }
                };
            }
            6i32 => {
                {
                    let __t6: u32 = this;
                    {
                        let _ = m.call(0x13e0b0, &[rt::sx(__t6)], &[]);
                    }
                };
            }
            7i32 => {
                {
                    let __t7: u32 = this;
                    let __t8: u8 = 12u8;
                    {
                        let _ = m.call(0x13df70, &[rt::sx(__t7), __t8 as u64], &[]);
                    }
                };
            }
            8i32 => {
                {
                    let __t9: u32 = this;
                    let __t10: u8 = 9u8;
                    {
                        let _ = m.call(0x13df70, &[rt::sx(__t9), __t10 as u64], &[]);
                    }
                };
            }
            9i32 => {
                {
                    let __t11: u32 = this;
                    let __t12: u8 = 11u8;
                    {
                        let _ = m.call(0x13df70, &[rt::sx(__t11), __t12 as u64], &[]);
                    }
                };
            }
            _ => {}
        }
    }
}

pub(super) fn run_13fb60(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_move_13fb60_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classTITLE_TASK::task_init` at `0x13fc30` (1096 bytes), from `c_title_task/13fc30_task_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_init_13fc30(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_init_13fc30_body(&mut m, this)
}

fn task_init_13fc30_body(m: &mut Mem<'_>, this: u32) {
    let mut i: i32 = 0i32;
    m.w_u8(this /* classTITLE_TASK::mMode */, 1u8);
    m.w_u8(this.wrapping_add(1 /* classTITLE_TASK::mStep */), 0u8);
    m.w_u8(this.wrapping_add(2 /* classTITLE_TASK::m2 */), 0u8);
    m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::m3 */), 0u8);
    m.w_u32(0x4ea168u32, 0u32);
    m.w_u32(0x4ea16cu32, 0u32);
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 5i32) {
            break;
        }
        m.w_i32(0x4ea184u32.wrapping_add((i as u32).wrapping_mul(4)), 0i32);
        m.w_i32(0x4ea170u32.wrapping_add((i as u32).wrapping_mul(4)), 0i32);
        i = i.wrapping_add(1i32);
    }
    m.w_u8(0x4ea14bu32, 0u8);
    if ({
        let __t1: u32 = 0x4bd720u32;
        let __t2: u32 = 2u32;
        (m.call(0x12e0e0, &[rt::sx(__t1), rt::sx(__t2)], &[]).0 as u32)
    } != 0)
    {
        {
            let __t3: u32 = 0x4bd720u32;
            let __t4: u8 = 2u8;
            {
                let _ = m.call(0x12e130, &[rt::sx(__t3), __t4 as u64], &[]);
            }
        };
    }
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 5i32) {
            break;
        }
        m.w_i32(0x4ea184u32.wrapping_add((i as u32).wrapping_mul(4)), 0i32);
        m.w_i32(0x4ea170u32.wrapping_add((i as u32).wrapping_mul(4)), 0i32);
        i = i.wrapping_add(1i32);
    }
    {
        let __a = 0x4ea184u32;
        let __v = (((m.r_i32(0x4ea184u32.wrapping_add(4)) | m.r_i32(0x4ea184u32.wrapping_add(8)))
            | m.r_i32(0x4ea184u32.wrapping_add(0xc)))
            | m.r_i32(0x4ea184u32.wrapping_add(0x10)));
        m.w_i32(__a, __v);
    }
    {
        let __t5: u32 = 0x4bf9c0u32;
        let __t6: u8 = 1u8;
        {
            let _ = m.call(0x13c830, &[rt::sx(__t5), __t6 as u64], &[]);
        }
    };
    m.w_u32(0x4ea16cu32, 0u32);
    m.w_u32(0x4ecd44u32, 0xf85000u32);
    {
        let __t7: u32 = 0x4bd6c0u32;
        let __t8: u32 = 0x1c12000u32;
        let __t9: u32 = 0x3c9800u32;
        {
            let _ = m.call(0x12c7d0, &[rt::sx(__t7), rt::sx(__t8), rt::sx(__t9)], &[]);
        }
    };
    {
        let __t10: u32 = 0x4bd6f0u32;
        let __t11: u32 = 0xa90000u32;
        let __t12: u32 = 0xa0000u32;
        {
            let _ = m.call(
                0x12c7d0,
                &[rt::sx(__t10), rt::sx(__t11), rt::sx(__t12)],
                &[],
            );
        }
    };
    {
        let __t13: u32 = 0x4e69e0u32;
        {
            let _ = m.call(0x16f670, &[rt::sx(__t13)], &[]);
        }
    };
    {
        let __t14: u32 = 0x4e69e0u32;
        {
            let _ = m.call(0x16f5a0, &[rt::sx(__t14)], &[]);
        }
    };
    {
        let __t15: u32 = 0x4ecd50u32;
        let __t16: u8 = 3u8;
        {
            let _ = m.call(0x12feb0, &[rt::sx(__t15), __t16 as u64], &[]);
        }
    };
    {
        let __t17: u32 = 0x4ecd50u32;
        let __t18: u8 = 3u8;
        {
            let _ = m.call(0x12ffa0, &[rt::sx(__t17), __t18 as u64], &[]);
        }
    };
    let _ = {
        let __t19: u32 = 0x4bf9c0u32;
        (m.call(0x13bd30, &[rt::sx(__t19)], &[]).0 as i32)
    };
    {
        let __t20: u32 = 0x4e7490u32;
        {
            let _ = m.call(0x18fdb0, &[rt::sx(__t20)], &[]);
        }
    };
    m.w_u8(0x4c45b9u32, 0u8);
    m.w_u32(0x4c45c0u32, 0u32);
    m.w_u32(0x4c67e0u32, 0u32);
    {
        let __t21: u32 = 0x4c47b0u32;
        let __t22: u32 = 0x101u32;
        {
            let _ = m.call(0x1e8120, &[rt::sx(__t21), rt::sx(__t22)], &[]);
        }
    };
    {
        let __t23: u32 = 0x4c57c0u32;
        let __t24: u32 = 0x101u32;
        {
            let _ = m.call(0x1e8120, &[rt::sx(__t23), rt::sx(__t24)], &[]);
        }
    };
    {
        let __t25: u32 = 0x4c69d0u32;
        let __t26: u32 = 0x101u32;
        {
            let _ = m.call(0x1e8120, &[rt::sx(__t25), rt::sx(__t26)], &[]);
        }
    };
    {
        let __t27: u32 = 0x4c79e0u32;
        let __t28: u32 = 0x101u32;
        {
            let _ = m.call(0x1e8120, &[rt::sx(__t27), rt::sx(__t28)], &[]);
        }
    };
    let _ = {
        let __t29: u32 = 0x4f57d0u32;
        (m.call(0x308ad0, &[rt::sx(__t29)], &[]).0 as i32)
    };
    {
        let __t30: u32 = 0x547280u32;
        {
            let _ = m.call(0x2e6390, &[rt::sx(__t30)], &[]);
        }
    };
    {
        let __t31: u32 = 0x55f7d0u32;
        {
            let _ = m.call(0x362110, &[rt::sx(__t31)], &[]);
        }
    };
    {
        let __t32: u32 = 0x503b80u32;
        {
            let _ = m.call(0x226ad0, &[rt::sx(__t32)], &[]);
        }
    };
    {
        let __t33: u32 = 0x547280u32;
        {
            let _ = m.call(0x2e6390, &[rt::sx(__t33)], &[]);
        }
    };
    {
        let __t34: u32 = 0x568960u32;
        {
            let _ = m.call(0x3f3a90, &[rt::sx(__t34)], &[]);
        }
    };
    {
        let __t35: u32 = 0x564980u32;
        {
            let _ = m.call(0x3c1ba0, &[rt::sx(__t35)], &[]);
        }
    };
    {
        let __t36: u32 = 0x568840u32;
        {
            let _ = m.call(0x3e55a0, &[rt::sx(__t36)], &[]);
        }
    };
    if !(((m.r_u8(0x4be2d8u32) as i32) & 2i32) != 0) {
        {
            let __t37: u32 = this;
            let __t38: u8 = 0u8;
            {
                let _ = m.call(0x140080, &[rt::sx(__t37), __t38 as u64], &[]);
            }
        };
    }
    let _ = {
        let __t39: u32 = 0x4f0830u32;
        let __t40: u8 = 1u8;
        let __t41: u32 = 3u32;
        (m.call(0x219580, &[rt::sx(__t39), __t40 as u64, rt::sx(__t41)], &[])
            .0 as i32)
    };
    {
        let __t42: u32 = 0x550140u32;
        {
            let _ = m.call(0x2ee650, &[rt::sx(__t42)], &[]);
        }
    };
    {
        let __t43: u32 = 0x504cc0u32;
        let __t44: u32 = 2u32;
        {
            let _ = m.call(0x22cf90, &[rt::sx(__t43), rt::sx(__t44)], &[]);
        }
    };
    {
        let __t45: u32 = 0x504cc0u32;
        let __t46: u32 = 3u32;
        {
            let _ = m.call(0x22cf90, &[rt::sx(__t45), rt::sx(__t46)], &[]);
        }
    };
    {
        let __t47: u32 = 0x504cc0u32;
        let __t48: i32 = ({
            let __a = 0x4668c0u32.wrapping_add((m.r_u8(0x55140au32) as u32));
            m.r_u8(__a)
        } as i32);
        let __t49: i32 = (-1i32);
        let __t50: i32 = (-1i32);
        {
            let _ = m.call(
                0x229890,
                &[
                    rt::sx(__t47),
                    __t48 as i64 as u64,
                    __t49 as i64 as u64,
                    __t50 as i64 as u64,
                ],
                &[],
            );
        }
    };
    {
        let __t51: u32 = 0x555680u32;
        let __t52: u8 =
            (rt::div_s32((m.r_u8(0x551409u32) as i32).wrapping_mul(90i32), 10i32) as u8);
        {
            let _ = m.call(0x2f7460, &[rt::sx(__t51), __t52 as u64], &[]);
        }
    };
    m.w_u32(this.wrapping_add(0x14 /* classTITLE_TASK::m14 */), 0u32);
    {
        let __a = this.wrapping_add(8 /* classTITLE_TASK::mpSpr0 */);
        let __v = {
            let __t53: u32 = 0x4bd6c0u32;
            let __t54: u32 = 0xfacu32;
            let __t55: i32 = 16i32;
            (m.call(
                0x12c6c0,
                &[rt::sx(__t53), rt::sx(__t54), __t55 as i64 as u64],
                &[],
            )
            .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    if (m.r_u32(this.wrapping_add(8 /* classTITLE_TASK::mpSpr0 */)) != 0) {
        {
            let __t56: u32 = m.r_u32(this.wrapping_add(8 /* classTITLE_TASK::mpSpr0 */));
            {
                let _ = m.call(0x335ac0, &[rt::sx(__t56)], &[]);
            }
        };
    }
    m.w_u32(this.wrapping_add(0x18 /* classTITLE_TASK::m18 */), 0u32);
    {
        let __a = this.wrapping_add(0xc /* classTITLE_TASK::mpSpr1 */);
        let __v = {
            let __t57: u32 = 0x4bd6c0u32;
            let __t58: u32 = 0xfacu32;
            let __t59: i32 = 16i32;
            (m.call(
                0x12c6c0,
                &[rt::sx(__t57), rt::sx(__t58), __t59 as i64 as u64],
                &[],
            )
            .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    if (m.r_u32(this.wrapping_add(0xc /* classTITLE_TASK::mpSpr1 */)) != 0) {
        {
            let __t60: u32 = m.r_u32(this.wrapping_add(0xc /* classTITLE_TASK::mpSpr1 */));
            {
                let _ = m.call(0x335ac0, &[rt::sx(__t60)], &[]);
            }
        };
    }
    {
        let __t61: u32 = 0x4bf9c0u32;
        {
            let _ = m.call(0x13c580, &[rt::sx(__t61)], &[]);
        }
    };
    let _ = {
        let __t62: u32 = 0x503b40u32;
        let __t63: u16 = 60u16;
        let __t64: u32 = 0u32;
        let __t65: u32 = 0u32;
        let __t66: u8 = 255u8;
        let __t67: u32 = 0xfffffdu32;
        (m.call(
            0x21e680,
            &[
                rt::sx(__t62),
                __t63 as u64,
                rt::sx(__t64),
                rt::sx(__t65),
                __t66 as u64,
                rt::sx(__t67),
            ],
            &[],
        )
        .0 as i32)
    };
}

pub(super) fn run_13fc30(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_init_13fc30_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classTITLE_TASK::game_sys_init` at `0x140080` (956 bytes), from `c_title_task/140080_game_sys_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn game_sys_init_140080(g: &mut dyn Guest, this: u32, mode: u8) {
    let mut m = Mem::new(g);
    game_sys_init_140080_body(&mut m, this, mode)
}

fn game_sys_init_140080_body(m: &mut Mem<'_>, this: u32, mut mode: u8) {
    let mut costume_tmp: u8 = 0u8;
    let mut j: i32 = 0i32;
    let mut i: i32 = 0i32;
    {
        let __t1: u32 = 0x4e7ce0u32;
        {
            let _ = m.call(0x1d3720, &[rt::sx(__t1)], &[]);
        }
    };
    {
        let __t2: u32 = 0x4e69e0u32;
        {
            let _ = m.call(0x16f670, &[rt::sx(__t2)], &[]);
        }
    };
    {
        let __t3: u32 = 0x4e7490u32;
        {
            let _ = m.call(0x18fdb0, &[rt::sx(__t3)], &[]);
        }
    };
    {
        let __t4: u32 = 0x551140u32;
        {
            let _ = m.call(0x2f08d0, &[rt::sx(__t4)], &[]);
        }
    };
    m.w_u16(0x4be2eeu32, 0xffffu16);
    if !(mode != 0) {
        m.w_u8(0x4be305u32, 0u8);
        m.w_u8(0x4be307u32, 0u8);
        m.w_u8(0x4c8a49u32, 0u8);
        m.w_u32(0x4be314u32, 0u32);
        costume_tmp = m.r_u8(0x5528c1u32);
        {
            let __t5: u32 = 0x551c00u32;
            {
                let _ = m.call(0x2f22d0, &[rt::sx(__t5)], &[]);
            }
        };
        m.w_u8(0x5528c1u32, costume_tmp);
        {
            let __t6 = 0x552230u32 /* GAME_FLAG::mFlag */;
            {
                let __a = __t6;
                let __v = (m.r_u32(__t6) | 0x8000u32);
                m.w_u32(__a, __v);
            }
        }
        {
            let __t7 = 0x552230u32 /* GAME_FLAG::mFlag */;
            {
                let __a = __t7;
                let __v = (m.r_u32(__t7) | 0x10000u32);
                m.w_u32(__a, __v);
            }
        }
        {
            let __t8 = 0x552230u32 /* GAME_FLAG::mFlag */;
            {
                let __a = __t8;
                let __v = (m.r_u32(__t8) | 0x20000u32);
                m.w_u32(__a, __v);
            }
        }
        {
            let __t9 = 0x552230u32 /* GAME_FLAG::mFlag */;
            {
                let __a = __t9;
                let __v = (m.r_u32(__t9) | 0x40000u32);
                m.w_u32(__a, __v);
            }
        }
        {
            let __t10 = 0x552230u32 /* GAME_FLAG::mFlag */;
            {
                let __a = __t10;
                let __v = (m.r_u32(__t10) | 0x80000u32);
                m.w_u32(__a, __v);
            }
        }
        {
            let __t11 = 0x552230u32 /* GAME_FLAG::mFlag */;
            {
                let __a = __t11;
                let __v = (m.r_u32(__t11) | 0x100000u32);
                m.w_u32(__a, __v);
            }
        }
        {
            let __t12 = 0x552230u32 /* GAME_FLAG::mFlag */;
            {
                let __a = __t12;
                let __v = (m.r_u32(__t12) | 0x200000u32);
                m.w_u32(__a, __v);
            }
        }
        {
            let __t13 = 0x552230u32 /* GAME_FLAG::mFlag */;
            {
                let __a = __t13;
                let __v = (m.r_u32(__t13) | 0x400000u32);
                m.w_u32(__a, __v);
            }
        }
        {
            let __t14 = 0x552230u32 /* GAME_FLAG::mFlag */;
            {
                let __a = __t14;
                let __v = (m.r_u32(__t14) | 0x800000u32);
                m.w_u32(__a, __v);
            }
        }
        {
            let __t15 = 0x552230u32 /* GAME_FLAG::mFlag */;
            {
                let __a = __t15;
                let __v = (m.r_u32(__t15) | 0x1000000u32);
                m.w_u32(__a, __v);
            }
        }
        {
            let __t16 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
            {
                let __a = __t16;
                let __v = (m.r_u32(__t16) & 0xfff7ffffu32);
                m.w_u32(__a, __v);
            }
        }
        m.w_i16(
            0x552230u32.wrapping_add(0x179c /* GAME_FLAG::m39cc */),
            (-1i16),
        );
        m.w_i16(
            0x552230u32.wrapping_add(0x179e /* GAME_FLAG::m39ce */),
            (-1i16),
        );
        if (costume_tmp != 0) {
            {
                let __a = this.wrapping_add(0x10 /* classTITLE_TASK::mpJump */);
                let __v = 0x4282e0u32.wrapping_add((m.r_u8(0x4be318u32) as u32).wrapping_mul(0xe));
                m.w_u32(__a, __v);
            }
        } else {
            {
                let __a = this.wrapping_add(0x10 /* classTITLE_TASK::mpJump */);
                let __v = 0x428270u32.wrapping_add((m.r_u8(0x4be318u32) as u32).wrapping_mul(0xe));
                m.w_u32(__a, __v);
            }
        }
        {
            let __t17: u32 = this;
            let __t18: u32 = m.r_u32(this.wrapping_add(0x10 /* classTITLE_TASK::mpJump */));
            {
                let _ = m.call(0x13d3c0, &[rt::sx(__t17), rt::sx(__t18)], &[]);
            }
        };
    } else {
        m.w_u8(0x4be305u32, 1u8);
        i = 0i32;
        'l0: loop {
            m.step();
            if !(i < 4i32) {
                break;
            }
            j = 0i32;
            'l1: loop {
                m.step();
                if !(j < 13i32) {
                    break;
                }
                m.w_i16(
                    (((0x4be200u32.wrapping_add(0x138 /* GAME_DATA::mPl */))
                        .wrapping_add((i as u32).wrapping_mul(0x88)))
                    .wrapping_add(0x1c /* PL_INFO::mEnt */))
                    .wrapping_add((j as u32).wrapping_mul(8)), /* PL_ENT::m0 */
                    (-1i16),
                );
                m.w_i16(
                    ((((0x4be200u32.wrapping_add(0x138 /* GAME_DATA::mPl */))
                        .wrapping_add((i as u32).wrapping_mul(0x88)))
                    .wrapping_add(0x1c /* PL_INFO::mEnt */))
                    .wrapping_add((j as u32).wrapping_mul(8)))
                    .wrapping_add(2 /* PL_ENT::m2 */),
                    0i16,
                );
                m.w_u16(
                    ((((0x4be200u32.wrapping_add(0x138 /* GAME_DATA::mPl */))
                        .wrapping_add((i as u32).wrapping_mul(0x88)))
                    .wrapping_add(0x1c /* PL_INFO::mEnt */))
                    .wrapping_add((j as u32).wrapping_mul(8)))
                    .wrapping_add(6 /* PL_ENT::m6 */),
                    0xffffu16,
                );
                j = j.wrapping_add(1i32);
            }
            if (({
                let __t19: u8 = (((m.r_u16(
                    (0x4be200u32.wrapping_add(0x138 /* GAME_DATA::mPl */))
                        .wrapping_add((i as u32).wrapping_mul(0x88)), /* PL_INFO::m0 */
                ) as i32)
                    .wrapping_shr(4u32)
                    & 15i32) as u8);
                game_sys_init_140080__pl_group(m, __t19)
            } as i32)
                == 1i32)
            {
                {
                    let __a = (((0x4be200u32.wrapping_add(0x138 /* GAME_DATA::mPl */)).wrapping_add((i as u32).wrapping_mul(0x88))).wrapping_add(0x1c /* PL_INFO::mEnt */)).wrapping_add(0x60) /* PL_ENT::m0 */;
                    let __v = m.r_i16(0x4be200u32.wrapping_add(0x35a /* GAME_DATA::m55a */));
                    m.w_i16(__a, __v);
                }
                m.w_i16(
                    ((((0x4be200u32.wrapping_add(0x138 /* GAME_DATA::mPl */))
                        .wrapping_add((i as u32).wrapping_mul(0x88)))
                    .wrapping_add(0x1c /* PL_INFO::mEnt */))
                    .wrapping_add(0x60))
                    .wrapping_add(2 /* PL_ENT::m2 */),
                    0i16,
                );
                m.w_u16(
                    ((((0x4be200u32.wrapping_add(0x138 /* GAME_DATA::mPl */))
                        .wrapping_add((i as u32).wrapping_mul(0x88)))
                    .wrapping_add(0x1c /* PL_INFO::mEnt */))
                    .wrapping_add(0x60))
                    .wrapping_add(6 /* PL_ENT::m6 */),
                    0xffffu16,
                );
            }
            i = i.wrapping_add(1i32);
        }
        m.w_u8(0x4be2fcu32, 0u8);
        {
            let __t20: u32 = 0x551c00u32;
            {
                let _ = m.call(0x2f17f0, &[rt::sx(__t20)], &[]);
            }
        };
        {
            let __t21: u32 = 0x552f60u32;
            let __t22: u32 = 0x551c00u32;
            let __t23: u32 = 0x1360u32;
            {
                let _ = m.call(
                    0x125ba0,
                    &[rt::sx(__t21), rt::sx(__t22), rt::sx(__t23)],
                    &[],
                );
            }
        };
        {
            let __t24: u32 = 0x551400u32;
            {
                let _ = m.call(0x2f2520, &[rt::sx(__t24)], &[]);
            }
        };
        {
            let __t25: u32 = 0x4e7ce0u32;
            {
                let _ = m.call(0x1d7010, &[rt::sx(__t25)], &[]);
            }
        };
        {
            let __t26: u32 = 0x5558d0u32;
            {
                let _ = m.call(0x308930, &[rt::sx(__t26)], &[]);
            }
        };
        m.w_u8(0x4be2f8u32, 3u8);
        {
            let __a = 0x4be314u32;
            let __v = m.r_u32(0x552658u32);
            m.w_u32(__a, __v);
        }
        m.w_u8(this /* classTITLE_TASK::mMode */, 2u8);
        m.w_u8(this.wrapping_add(1 /* classTITLE_TASK::mStep */), 0u8);
        m.w_u8(this.wrapping_add(2 /* classTITLE_TASK::m2 */), 0u8);
        m.w_u8(this.wrapping_add(3 /* classTITLE_TASK::m3 */), 0u8);
    }
}

fn game_sys_init_140080__pl_group(m: &mut Mem<'_>, mut g_: u8) -> u8 {
    let mut ret: i32 = 0i32;
    let mut b: bool = false;
    b = true;
    if (((g_ as i32) != 0i32) && ((g_ as i32) != 3i32)) {
        b = false;
    }
    ret = 1i32;
    if b {
        ret = 0i32;
    } else {
        ret = (if ((g_ as i32) == 1i32) { ret } else { 2i32 });
    }
    return (ret as u8);
}

pub(super) fn run_140080(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        game_sys_init_140080_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u8,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `Title_task_main` at `0x1405c0` (200 bytes), from `c_title_task/1405c0_Title_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn title_task_main_1405c0(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    title_task_main_1405c0_body(&mut m)
}

fn title_task_main_1405c0_body(m: &mut Mem<'_>) {
    m.w_u8(0x4c4570u32, 0u8);
    m.w_u8(0x4c4571u32, 0u8);
    m.w_u8(0x4c4572u32, 0u8);
    m.w_u8(0x4c4573u32, 0u8);
    {
        let __a = 0x4ea16cu32;
        let __v = (m.r_u32(0x4ea16cu32) & 0xbfffffffu32);
        m.w_u32(__a, __v);
    }
    'l0: loop {
        m.step();
        's1: {
            match (m.r_u8(0x4c4570u32) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x4c4570u32;
                        {
                            let _ = m.call(0x13fc30, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    {
                        let __t2: u32 = 0x4c4570u32;
                        {
                            let _ = m.call(0x13fb60, &[rt::sx(__t2)], &[]);
                        }
                    };
                }
                _ => {
                    {
                        let __t3: u32 = 0x4c4570u32;
                        {
                            let _ = m.call(0x13f9c0, &[rt::sx(__t3)], &[]);
                        }
                    };
                }
            }
        }
        {
            let __t4: u32 = 0x4bd720u32;
            let __t5: i32 = 1i32;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t4), __t5 as i64 as u64], &[]);
            }
        };
    }
}

pub(super) fn run_1405c0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        title_task_main_1405c0_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `title_task_main_1405c0_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_1405c0_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_1405c0_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_1405c0_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
's1: {
            match (m.r_u8(0x4c4570u32) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x4c4570u32;
                        {
                            let _ = m.call(0x13fc30, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    {
                        let __t2: u32 = 0x4c4570u32;
                        {
                            let _ = m.call(0x13fb60, &[rt::sx(__t2)], &[]);
                        }
                    };
                }
                _ => {
                    {
                        let __t3: u32 = 0x4c4570u32;
                        {
                            let _ = m.call(0x13f9c0, &[rt::sx(__t3)], &[]);
                        }
                    };
                }
            }
        }
{
            let __t4: u32 = 0x4bd720u32;
            let __t5: i32 = 1i32;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t4), __t5 as i64 as u64], &[]);
            }
        };
}
}
}
// ---- end of resume variants ----
