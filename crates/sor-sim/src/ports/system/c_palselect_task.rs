//! Draft translations of `c_palselect_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classPALSELECT_TASK::move_pos_adjust` at `0x32acd0` (712 bytes), from `c_palselect_task/32acd0_move_pos_adjust.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_pos_adjust_32acd0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_pos_adjust_32acd0_body(&mut m, this)
}

fn move_pos_adjust_32acd0_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */)) as i32) {
            0i32 => {
                {
                    let __t1 = this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */);
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
            1i32 => {
                if ((m.r_u32(this.wrapping_add(0x20 /* classPALSELECT_TASK::mTrg */)) & 1u32) != 0)
                {
                    m.w_u8(this /* classPALSELECT_TASK::mRno0 */, 1u8);
                    m.w_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */), 2u8);
                    m.w_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classPALSELECT_TASK::mRno3 */), 0u8);
                    {
                        let __t2: u32 = 0x4000400u32;
                        let __t3: u32 = 0xffffu32;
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
                    {
                        let __a = this.wrapping_add(0x14 /* classPALSELECT_TASK::mPos_x */);
                        let __v = m.r_i8(0x551400u32.wrapping_add(5 /* classCONFIGDATA::mPos_x */));
                        m.w_i8(__a, __v);
                    }
                    {
                        let __a = this.wrapping_add(0x15 /* classPALSELECT_TASK::mPos_y */);
                        let __v = m.r_i8(0x551400u32.wrapping_add(6 /* classCONFIGDATA::mPos_y */));
                        m.w_i8(__a, __v);
                    }
                    break 's0;
                }
                if ((m.r_u32(this.wrapping_add(0x20 /* classPALSELECT_TASK::mTrg */)) & 2u32) != 0)
                {
                    m.w_u8(this /* classPALSELECT_TASK::mRno0 */, 1u8);
                    m.w_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */), 2u8);
                    m.w_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classPALSELECT_TASK::mRno3 */), 0u8);
                    {
                        let __t8: u32 = 0x6000400u32;
                        let __t9: u32 = 0xffffu32;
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
                    {
                        let __a = 0x551400u32.wrapping_add(5 /* classCONFIGDATA::mPos_x */);
                        let __v = m.r_i8(this.wrapping_add(0x14 /* classPALSELECT_TASK::mPos_x */));
                        m.w_i8(__a, __v);
                    }
                    {
                        let __a = 0x551400u32.wrapping_add(6 /* classCONFIGDATA::mPos_y */);
                        let __v = m.r_i8(this.wrapping_add(0x15 /* classPALSELECT_TASK::mPos_y */));
                        m.w_i8(__a, __v);
                    }
                    {
                        let __t14: u32 = 0x551400u32;
                        {
                            let _ = m.call(0x2f2520, &[rt::sx(__t14)], &[]);
                        }
                    };
                    break 's0;
                }
                if ((m.r_u32(this.wrapping_add(0x20 /* classPALSELECT_TASK::mTrg */)) & 0x40000u32)
                    != 0)
                {
                    m.w_i8(
                        0x551400u32.wrapping_add(5 /* classCONFIGDATA::mPos_x */),
                        0i8,
                    );
                    m.w_i8(
                        0x551400u32.wrapping_add(6 /* classCONFIGDATA::mPos_y */),
                        0i8,
                    );
                    break 's0;
                }
                if ((m.r_u32(this.wrapping_add(0x20 /* classPALSELECT_TASK::mTrg */)) & 48u32) != 0)
                {
                    if ((m.r_u32(this.wrapping_add(0x20 /* classPALSELECT_TASK::mTrg */)) & 32u32)
                        != 0)
                    {
                        if ((m.r_i8(0x551400u32.wrapping_add(6 /* classCONFIGDATA::mPos_y */))
                            as i32)
                            > (-8i32))
                        {
                            {
                                let __t15: u32 = 0x3000400u32;
                                let __t16: u32 = (this as u32);
                                let __t17: u32 = 0x0u32;
                                let __t18: u32 = 0u32;
                                let __t19: i8 = 0i8;
                                let __t20: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t15),
                                            rt::sx(__t16),
                                            rt::sx(__t17),
                                            rt::sx(__t18),
                                            __t19 as i64 as u64,
                                            __t20 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                            {
                                let __t21 =
                                    0x551400u32.wrapping_add(6 /* classCONFIGDATA::mPos_y */);
                                {
                                    let __a = __t21;
                                    let __v = ((m.r_i8(__t21) as i32).wrapping_sub(2i32) as i8);
                                    m.w_i8(__a, __v);
                                }
                            }
                        }
                    } else {
                        if ((m.r_i8(0x551400u32.wrapping_add(6 /* classCONFIGDATA::mPos_y */))
                            as i32)
                            < 8i32)
                        {
                            {
                                let __t22: u32 = 0x3000400u32;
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
                            {
                                let __t28 =
                                    0x551400u32.wrapping_add(6 /* classCONFIGDATA::mPos_y */);
                                {
                                    let __a = __t28;
                                    let __v = ((m.r_i8(__t28) as i32).wrapping_add(2i32) as i8);
                                    m.w_i8(__a, __v);
                                }
                            }
                        }
                    }
                    {
                        let __t29 = 0x551400u32.wrapping_add(6 /* classCONFIGDATA::mPos_y */);
                        {
                            let __a = __t29;
                            let __v = (((m.r_i8(__t29) as i32) & (-2i32)) as i8);
                            m.w_i8(__a, __v);
                        }
                    }
                }
                if ((m.r_u32(this.wrapping_add(0x20 /* classPALSELECT_TASK::mTrg */)) & 12u32) != 0)
                {
                    if ((m.r_u32(this.wrapping_add(0x20 /* classPALSELECT_TASK::mTrg */)) & 8u32)
                        != 0)
                    {
                        if ((m.r_i8(0x551400u32.wrapping_add(5 /* classCONFIGDATA::mPos_x */))
                            as i32)
                            > (-8i32))
                        {
                            {
                                let __t30: u32 = 0x3000400u32;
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
                            {
                                let __t36 =
                                    0x551400u32.wrapping_add(5 /* classCONFIGDATA::mPos_x */);
                                {
                                    let __a = __t36;
                                    let __v = ((m.r_i8(__t36) as i32).wrapping_sub(2i32) as i8);
                                    m.w_i8(__a, __v);
                                }
                            }
                        }
                    } else {
                        if ((m.r_i8(0x551400u32.wrapping_add(5 /* classCONFIGDATA::mPos_x */))
                            as i32)
                            < 8i32)
                        {
                            {
                                let __t37: u32 = 0x3000400u32;
                                let __t38: u32 = (this as u32);
                                let __t39: u32 = 0x0u32;
                                let __t40: u32 = 0u32;
                                let __t41: i8 = 0i8;
                                let __t42: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t37),
                                            rt::sx(__t38),
                                            rt::sx(__t39),
                                            rt::sx(__t40),
                                            __t41 as i64 as u64,
                                            __t42 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                            {
                                let __t43 =
                                    0x551400u32.wrapping_add(5 /* classCONFIGDATA::mPos_x */);
                                {
                                    let __a = __t43;
                                    let __v = ((m.r_i8(__t43) as i32).wrapping_add(2i32) as i8);
                                    m.w_i8(__a, __v);
                                }
                            }
                        }
                    }
                    {
                        let __t44 = 0x551400u32.wrapping_add(5 /* classCONFIGDATA::mPos_x */);
                        {
                            let __a = __t44;
                            let __v = (((m.r_i8(__t44) as i32) & (-2i32)) as i8);
                            m.w_i8(__a, __v);
                        }
                    }
                }
                {
                    let __t45: u32 = 0x551400u32;
                    {
                        let _ = m.call(0x2f2520, &[rt::sx(__t45)], &[]);
                    }
                };
            }
            _ => {}
        }
    }
}

pub(super) fn run_32acd0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_pos_adjust_32acd0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classPALSELECT_TASK::move_memcd_check` at `0x32b330` (344 bytes), from `c_palselect_task/32b330_move_memcd_check.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_memcd_check_32b330(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_memcd_check_32b330_body(&mut m, this)
}

fn move_memcd_check_32b330_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */)) as i32) {
            0i32 => {
                {
                    let __t1 = this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */);
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                {
                    let __t2: u32 = 0x4bf9c0u32;
                    let __t3: i32 = 2i32;
                    {
                        let _ = m.call(0x13c5c0, &[rt::sx(__t2), __t3 as i64 as u64], &[]);
                    }
                };
                {
                    let __a = this.wrapping_add(0x16 /* classPALSELECT_TASK::mSave_402 */);
                    let __v = m.r_u8(0x551402u32);
                    m.w_u8(__a, __v);
                }
                {
                    let __a = this.wrapping_add(0x17 /* classPALSELECT_TASK::mSave_404 */);
                    let __v = ((if ((m.r_u8(0x55140fu32) as i32) == 0i32) {
                        (if ((m.r_u8(0x551404u32) as i32) == 2i32) {
                            1i32
                        } else {
                            (m.r_u8(0x551404u32) as i32)
                        })
                    } else {
                        2i32
                    }) as u8);
                    m.w_u8(__a, __v);
                }
                {
                    let __a = this.wrapping_add(0x18 /* classPALSELECT_TASK::mSave_40f */);
                    let __v = m.r_u8(0x55140fu32);
                    m.w_u8(__a, __v);
                }
                {
                    let __a = this.wrapping_add(0x19 /* classPALSELECT_TASK::mSave_410 */);
                    let __v = m.r_u8(0x551410u32);
                    m.w_u8(__a, __v);
                }
                let _ = {
                    let __t4: u32 = 0x4be564u32;
                    let __t5: i32 = 0i32;
                    let __t6: u32 = 8u32;
                    (m.call(
                        0x125d58,
                        &[rt::sx(__t4), __t5 as i64 as u64, rt::sx(__t6)],
                        &[],
                    )
                    .0 as u32)
                };
            }
            1i32 => {
                if ({
                    let __t7: u32 = 0x558580u32;
                    (m.call(0x345a80, &[rt::sx(__t7)], &[]).0 as i32)
                } != 0)
                {
                    m.w_u8(this /* classPALSELECT_TASK::mRno0 */, 1u8);
                    m.w_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */), 5u8);
                    m.w_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classPALSELECT_TASK::mRno3 */), 0u8);
                }
                {
                    let __a = 0x551413u32;
                    let __v = (((m.r_u8(0x551413u32) as i32) & 209i32) as u8);
                    m.w_u8(__a, __v);
                }
                {
                    let __a = 0x551402u32;
                    let __v = m.r_u8(this.wrapping_add(0x16 /* classPALSELECT_TASK::mSave_402 */));
                    m.w_u8(__a, __v);
                }
                {
                    let __a = 0x551404u32;
                    let __v = m.r_u8(this.wrapping_add(0x17 /* classPALSELECT_TASK::mSave_404 */));
                    m.w_u8(__a, __v);
                }
                {
                    let __a = 0x55140fu32;
                    let __v = (((m.r_u8(0x551404u32) as i32) == 2i32) as u8);
                    m.w_u8(__a, __v);
                }
                {
                    let __a = 0x55140fu32;
                    let __v = m.r_u8(this.wrapping_add(0x18 /* classPALSELECT_TASK::mSave_40f */));
                    m.w_u8(__a, __v);
                }
                {
                    let __a = 0x551410u32;
                    let __v = m.r_u8(this.wrapping_add(0x19 /* classPALSELECT_TASK::mSave_410 */));
                    m.w_u8(__a, __v);
                }
            }
            _ => {}
        }
    }
}

pub(super) fn run_32b330(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_memcd_check_32b330_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classPALSELECT_TASK::move_freq_test` at `0x32b490` (360 bytes), from `c_palselect_task/32b490_move_freq_test.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_freq_test_32b490(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_freq_test_32b490_body(&mut m, this)
}

fn move_freq_test_32b490_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */)) as i32) {
            0i32 => {
                {
                    let __t1 = this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */);
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_i16(
                    this.wrapping_add(off!(classPALSELECT_TASK, mTimer)),
                    0x384i16,
                );
                m.w_u8(this.wrapping_add(0x1a /* classPALSELECT_TASK::m1a */), 0u8);
                m.w_u8(0x551402u32, 1u8);
                {
                    let __t2: u32 = 0x4ea140u32;
                    let __t3: i32 = (m.r_u8(0x551402u32) as i32);
                    {
                        let _ = m.call(0x1e8750, &[rt::sx(__t2), __t3 as i64 as u64], &[]);
                    }
                };
            }
            1i32 => {
                if ((({
                    let __t4 = this.wrapping_add(off!(classPALSELECT_TASK, mTimer));
                    let __t5: i16 = m.r_i16(__t4);
                    {
                        let __a = __t4;
                        let __v = ((m.r_i16(__t4) as i32).wrapping_sub(1i32) as i16);
                        m.w_i16(__a, __v);
                    }
                    __t5
                } as i32)
                    <= 0i32)
                    || ((m.r_u32(this.wrapping_add(0x20 /* classPALSELECT_TASK::mTrg */)) & 2u32)
                        != 0))
                {
                    {
                        let __t6 = this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */);
                        {
                            let __a = __t6;
                            let __v = ((m.r_u8(__t6) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    {
                        let __t7: u32 = 0x6000400u32;
                        let __t8: u32 = 0xffffu32;
                        let __t9: u32 = 0x0u32;
                        let __t10: u32 = 0u32;
                        let __t11: i8 = 0i8;
                        let __t12: u8 = 0u8;
                        {
                            let _ = m.call(
                                0x22ba60,
                                &[
                                    rt::sx(__t7),
                                    rt::sx(__t8),
                                    rt::sx(__t9),
                                    rt::sx(__t10),
                                    __t11 as i64 as u64,
                                    __t12 as u64,
                                ],
                                &[],
                            );
                        }
                    };
                    m.w_u8(this.wrapping_add(0x1a /* classPALSELECT_TASK::m1a */), 0u8);
                    m.w_u8(
                        this.wrapping_add(0x16 /* classPALSELECT_TASK::mFreq */),
                        2u8,
                    );
                } else {
                    if ((m.r_u32(this.wrapping_add(0x20 /* classPALSELECT_TASK::mTrg */)) & 1u32)
                        != 0)
                    {
                        {
                            let __t13 = this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */);
                            {
                                let __a = __t13;
                                let __v = ((m.r_u8(__t13) as i32).wrapping_add(1i32) as u8);
                                m.w_u8(__a, __v);
                            }
                        }
                        {
                            let __t14: u32 = 0x4000400u32;
                            let __t15: u32 = 0xffffu32;
                            let __t16: u32 = 0x0u32;
                            let __t17: u32 = 0u32;
                            let __t18: i8 = 0i8;
                            let __t19: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t14),
                                        rt::sx(__t15),
                                        rt::sx(__t16),
                                        rt::sx(__t17),
                                        __t18 as i64 as u64,
                                        __t19 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                        m.w_u8(this.wrapping_add(0x1a /* classPALSELECT_TASK::m1a */), 0u8);
                        m.w_u8(
                            this.wrapping_add(0x16 /* classPALSELECT_TASK::mFreq */),
                            1u8,
                        );
                    }
                }
            }
            2i32 => {
                m.w_u8(this /* classPALSELECT_TASK::mRno0 */, 1u8);
                m.w_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */), 2u8);
                m.w_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classPALSELECT_TASK::mRno3 */), 0u8);
                {
                    let __a = 0x551402u32;
                    let __v = m.r_u8(this.wrapping_add(0x16 /* classPALSELECT_TASK::mFreq */));
                    m.w_u8(__a, __v);
                }
                {
                    let __t20: u32 = 0x4ea140u32;
                    let __t21: i32 = (m.r_u8(0x551402u32) as i32);
                    {
                        let _ = m.call(0x1e8750, &[rt::sx(__t20), __t21 as i64 as u64], &[]);
                    }
                };
                m.w_u8(this.wrapping_add(0x1a /* classPALSELECT_TASK::m1a */), 0u8);
            }
            _ => {}
        }
    }
}

pub(super) fn run_32b490(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_freq_test_32b490_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classPALSELECT_TASK, mTimer) == 0x1c);
};

/// `classPALSELECT_TASK::move_freq_select` at `0x32b600` (452 bytes), from `c_palselect_task/32b600_move_freq_select.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_freq_select_32b600(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_freq_select_32b600_body(&mut m, this)
}

fn move_freq_select_32b600_body(m: &mut Mem<'_>, this: u32) {
    let mut old: i32 = 0i32;
    's0: {
        match (m.r_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */)) as i32) {
            0i32 => {
                {
                    let __t1 = this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */);
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                {
                    let __a = this.wrapping_add(0x16 /* classPALSELECT_TASK::mFreq */);
                    let __v = m.r_u8(0x551402u32);
                    m.w_u8(__a, __v);
                }
            }
            1i32 => {
                if ((m.r_u32(this.wrapping_add(0x20 /* classPALSELECT_TASK::mTrg */)) & 1u32) != 0)
                {
                    {
                        let __t2: u32 = 0x4000400u32;
                        let __t3: u32 = 0xffffu32;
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
                    if ((m.r_i8(this.wrapping_add(0x12 /* classPALSELECT_TASK::mSel */)) as i32)
                        == 0i32)
                    {
                        m.w_u8(this /* classPALSELECT_TASK::mRno0 */, 1u8);
                        m.w_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */), 3u8);
                        m.w_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */), 0u8);
                        m.w_u8(this.wrapping_add(3 /* classPALSELECT_TASK::mRno3 */), 0u8);
                    } else {
                        if ((m.r_i8(this.wrapping_add(0x12 /* classPALSELECT_TASK::mSel */))
                            as i32)
                            == 3i32)
                        {
                            m.w_u8(this /* classPALSELECT_TASK::mRno0 */, 1u8);
                            m.w_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */), 7u8);
                            m.w_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */), 0u8);
                            m.w_u8(this.wrapping_add(3 /* classPALSELECT_TASK::mRno3 */), 0u8);
                        } else {
                            {
                                let __a = 0x551402u32;
                                let __v = ((if ((m.r_i8(
                                    this.wrapping_add(0x12 /* classPALSELECT_TASK::mSel */),
                                ) as i32)
                                    == 1i32)
                                {
                                    2i32
                                } else {
                                    1i32
                                }) as u8);
                                m.w_u8(__a, __v);
                            }
                            {
                                let __a =
                                    this.wrapping_add(0x16 /* classPALSELECT_TASK::mFreq */);
                                let __v = m.r_u8(0x551402u32);
                                m.w_u8(__a, __v);
                            }
                            {
                                let __t8: u32 = 0x4ea140u32;
                                let __t9: i32 = (m.r_u8(0x551402u32) as i32);
                                {
                                    let _ =
                                        m.call(0x1e8750, &[rt::sx(__t8), __t9 as i64 as u64], &[]);
                                }
                            };
                        }
                    }
                } else {
                    if ((m.r_u32(this.wrapping_add(0x20 /* classPALSELECT_TASK::mTrg */)) & 2u32)
                        != 0)
                    {
                        {
                            let __t10: u32 = 0x6000400u32;
                            let __t11: u32 = 0xffffu32;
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
                        m.w_u8(this /* classPALSELECT_TASK::mRno0 */, 1u8);
                        m.w_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */), 6u8);
                        m.w_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */), 0u8);
                        m.w_u8(this.wrapping_add(3 /* classPALSELECT_TASK::mRno3 */), 0u8);
                    } else {
                        old = (m.r_i8(this.wrapping_add(0x12 /* classPALSELECT_TASK::mSel */))
                            as i32);
                        {
                            let __a = this.wrapping_add(0x12 /* classPALSELECT_TASK::mSel */);
                            let __v = ({
                                let __t16: u32 = 0x4bc400u32;
                                let __t17: i32 = old;
                                let __t18: u32 = 4u32;
                                let __t19: u32 = 8u32;
                                let __t20: i32 = 3i32;
                                let __t21: i32 = 0i32;
                                let __t22: i32 = 1i32;
                                let __t23: u8 = 0u8;
                                let __t24: u32 = 0u32;
                                (m.call(
                                    0x12c830,
                                    &[
                                        rt::sx(__t16),
                                        __t17 as i64 as u64,
                                        rt::sx(__t18),
                                        rt::sx(__t19),
                                        __t20 as i64 as u64,
                                        __t21 as i64 as u64,
                                        __t22 as i64 as u64,
                                        __t23 as u64,
                                        rt::sx(__t24),
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            } as i8);
                            m.w_i8(__a, __v);
                        }
                        if (old
                            != (m.r_i8(this.wrapping_add(0x12 /* classPALSELECT_TASK::mSel */))
                                as i32))
                        {
                            {
                                let __t25: u32 = 0x3000400u32;
                                let __t26: u32 = 0xffffu32;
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
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

pub(super) fn run_32b600(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_freq_select_32b600_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classPALSELECT_TASK::move_init` at `0x32b7d0` (552 bytes), from `c_palselect_task/32b7d0_move_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_init_32b7d0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_init_32b7d0_body(&mut m, this)
}

fn move_init_32b7d0_body(m: &mut Mem<'_>, this: u32) {
    if ((m.r_u32(0x4ea16cu32) & 0x2000u32) != 0) {
        if ((m.r_i16(this.wrapping_add(off!(classPALSELECT_TASK, mTimer))) as i32) < 90i32) {
            {
                let __t1 = this.wrapping_add(off!(classPALSELECT_TASK, mTimer));
                {
                    let __a = __t1;
                    let __v = ((m.r_i16(__t1) as i32).wrapping_add(1i32) as i16);
                    m.w_i16(__a, __v);
                }
            }
        } else {
            if ((m.r_i16(0x4f5742u32) as i32) == 0i32) {
                {
                    let __t2: u32 = 0x503b40u32;
                    {
                        let _ = m.call(0x21e650, &[rt::sx(__t2)], &[]);
                    }
                };
                if (((m.r_u8(0x551400u32.wrapping_add(1 /* CONFIGDATA::mRegion */)) as i32)
                    == 3i32)
                    && ((move_init_32b7d0__lang_get(m) as i32) == 2i32))
                {
                    let _ = {
                        let __t3: u32 = 0x4f0830u32;
                        let __t4: i16 = 94i16;
                        let __t5: u8 = 7u8;
                        let __t6: u32 = 0u32;
                        (m.call(
                            0x218760,
                            &[rt::sx(__t3), __t4 as i64 as u64, __t5 as u64, rt::sx(__t6)],
                            &[],
                        )
                        .0 as i32)
                    };
                } else {
                    let _ = {
                        let __t7: u32 = 0x4f0830u32;
                        let __t8: i16 = ({
                            let __a = 0x4b1518u32.wrapping_add(
                                ({
                                    let __a = 0x46ea50u32
                                        .wrapping_add((move_init_32b7d0__lang_get(m) as u32));
                                    m.r_u8(__a)
                                } as u32),
                            );
                            m.r_u8(__a)
                        } as i16);
                        let __t9: u8 = 7u8;
                        let __t10: u32 = 0u32;
                        (m.call(
                            0x218760,
                            &[rt::sx(__t7), __t8 as i64 as u64, __t9 as u64, rt::sx(__t10)],
                            &[],
                        )
                        .0 as i32)
                    };
                }
            }
        }
        return;
    } else {
        if (m.r_i16(0x4f5742u32) != 0) {
            m.w_i32(0x4f579cu32, 1i32);
        }
        {
            let __t11: u32 = 0x4bd720u32;
            let __t12: u8 = 20u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t11), __t12 as u64], &[]);
            }
        };
        if ((m.r_u8(0x551400u32.wrapping_add(1 /* CONFIGDATA::mRegion */)) as i32) == 3i32) {
            m.w_u8(this /* classPALSELECT_TASK::mRno0 */, 1u8);
            m.w_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */), 1u8);
            m.w_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */), 0u8);
            m.w_u8(this.wrapping_add(3 /* classPALSELECT_TASK::mRno3 */), 0u8);
            m.w_u8(this.wrapping_add(0x10 /* classPALSELECT_TASK::m10 */), 0u8);
            m.w_u8(0x551400u32.wrapping_add(4 /* CONFIGDATA::mLanguage */), 2u8);
            {
                let __a = 0x551400u32.wrapping_add(0xf /* CONFIGDATA::mMess_type */);
                let __v = (((m.r_u8(0x551400u32.wrapping_add(4 /* CONFIGDATA::mLanguage */))
                    as i32)
                    == 2i32) as u8);
                m.w_u8(__a, __v);
            }
            {
                let __t13: u32 = 0x4ea140u32;
                let __t14: i32 =
                    (m.r_u8(0x551400u32.wrapping_add(2 /* CONFIGDATA::mFreq_mode */)) as i32);
                {
                    let _ = m.call(0x1e8750, &[rt::sx(__t13), __t14 as i64 as u64], &[]);
                }
            };
        } else {
            let _ = {
                let __t15: u32 = 0x503b40u32;
                let __t16: u16 = 1u16;
                let __t17: u32 = 0u32;
                let __t18: u32 = 0u32;
                let __t19: u8 = 255u8;
                let __t20: u32 = 0xfffffdu32;
                (m.call(
                    0x21e780,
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
            m.w_u8(this /* classPALSELECT_TASK::mRno0 */, 1u8);
            m.w_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */), 4u8);
            m.w_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */), 0u8);
            m.w_u8(this.wrapping_add(3 /* classPALSELECT_TASK::mRno3 */), 0u8);
        }
    }
}

fn move_init_32b7d0__lang_get(m: &mut Mem<'_>) -> u8 {
    let mut lang: i32 = 0i32;
    if ((m.r_u8(0x551400u32.wrapping_add(0xf /* CONFIGDATA::mMess_type */)) as i32) == 0i32) {
        lang = (m.r_u8(0x551400u32.wrapping_add(4 /* CONFIGDATA::mLanguage */)) as i32);
        lang = (if (lang == 2i32) { 1i32 } else { lang });
    } else {
        lang = 2i32;
    }
    return (lang as u8);
}

pub(super) fn run_32b7d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_init_32b7d0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classPALSELECT_TASK, mTimer) == 0x1c);
};

/// `classPALSELECT_TASK::task_move` at `0x32ba00` (572 bytes), from `c_palselect_task/32ba00_task_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_move_32ba00(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_move_32ba00_body(&mut m, this)
}

fn task_move_32ba00_body(m: &mut Mem<'_>, this: u32) {
    let mut old: i32 = 0i32;
    {
        let __a = this.wrapping_add(0x20 /* classPALSELECT_TASK::mTrg */);
        let __v = m.r_u32(0x4bd31cu32);
        m.w_u32(__a, __v);
    }
    m.w_u8(this.wrapping_add(0x1a /* classPALSELECT_TASK::m1a */), 1u8);
    if ((m.r_u32(0x4ea16cu32) & 0x2000u32) != 0) {
        if (((((m.r_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */)) as i32) != 0i32)
            && ((m.r_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */)) as i32) != 3i32))
            && ((m.r_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */)) as i32) != 4i32))
            && ((m.r_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */)) as i32) != 5i32))
        {
            m.w_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */), 0u8);
            m.w_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */), 0u8);
            m.w_u8(this.wrapping_add(3 /* classPALSELECT_TASK::mRno3 */), 0u8);
            m.w_u8(this.wrapping_add(0x10 /* classPALSELECT_TASK::m10 */), 0u8);
            m.w_i16(this.wrapping_add(0x1c /* classPALSELECT_TASK::m1c */), 0i16);
            m.w_i8(this.wrapping_add(0x11 /* classPALSELECT_TASK::mSel */), 0i8);
            m.w_u8(this.wrapping_add(0x12 /* classPALSELECT_TASK::m12 */), 0u8);
            m.w_u8(this.wrapping_add(0x13 /* classPALSELECT_TASK::m13 */), 0u8);
            m.w_u8(this.wrapping_add(0x14 /* classPALSELECT_TASK::m14 */), 0u8);
            m.w_u8(this.wrapping_add(0x15 /* classPALSELECT_TASK::m15 */), 0u8);
        }
    }
    's0: {
        match (m.r_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */)) as i32) {
            0i32 => {
                {
                    let __t1: u32 = this;
                    {
                        let _ = m.call(0x32b7d0, &[rt::sx(__t1)], &[]);
                    }
                };
            }
            1i32 => {
                's1: {
                    match (m.r_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */)) as i32) {
                        0i32 => {
                            {
                                let __t2 =
                                    this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */);
                                {
                                    let __a = __t2;
                                    let __v = ((m.r_u8(__t2) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                        }
                        1i32 => {
                            if ((m.r_u32(this.wrapping_add(0x20 /* classPALSELECT_TASK::mTrg */))
                                & 1u32)
                                != 0)
                            {
                                {
                                    let __t3: u32 = 0x4000400u32;
                                    let __t4: u32 = 0xffffu32;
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
                                m.w_u8(this /* classPALSELECT_TASK::mRno0 */, 1u8);
                                m.w_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */), 6u8);
                                m.w_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */), 0u8);
                                m.w_u8(this.wrapping_add(3 /* classPALSELECT_TASK::mRno3 */), 0u8);
                            } else {
                                old = (m.r_i8(
                                    this.wrapping_add(0x11 /* classPALSELECT_TASK::mSel */),
                                ) as i32);
                                {
                                    let __a = this
                                        .wrapping_add(0x11 /* classPALSELECT_TASK::mSel */);
                                    let __v = ({
                                        let __t9: u32 = 0x4bc400u32;
                                        let __t10: i32 = old;
                                        let __t11: u32 = 4u32;
                                        let __t12: u32 = 8u32;
                                        let __t13: i32 = 4i32;
                                        let __t14: i32 = 0i32;
                                        let __t15: i32 = 1i32;
                                        let __t16: u8 = 0u8;
                                        let __t17: u32 = 0u32;
                                        (m.call(
                                            0x12c830,
                                            &[
                                                rt::sx(__t9),
                                                __t10 as i64 as u64,
                                                rt::sx(__t11),
                                                rt::sx(__t12),
                                                __t13 as i64 as u64,
                                                __t14 as i64 as u64,
                                                __t15 as i64 as u64,
                                                __t16 as u64,
                                                rt::sx(__t17),
                                            ],
                                            &[],
                                        )
                                        .0 as i32)
                                    } as i8);
                                    m.w_i8(__a, __v);
                                }
                                if (old
                                    != (m.r_i8(
                                        this.wrapping_add(
                                            0x11, /* classPALSELECT_TASK::mSel */
                                        ),
                                    ) as i32))
                                {
                                    {
                                        let __t18: u32 = 0x3000400u32;
                                        let __t19: u32 = 0xffffu32;
                                        let __t20: u32 = 0x0u32;
                                        let __t21: u32 = 0u32;
                                        let __t22: i8 = 0i8;
                                        let __t23: u8 = 0u8;
                                        {
                                            let _ = m.call(
                                                0x22ba60,
                                                &[
                                                    rt::sx(__t18),
                                                    rt::sx(__t19),
                                                    rt::sx(__t20),
                                                    rt::sx(__t21),
                                                    __t22 as i64 as u64,
                                                    __t23 as u64,
                                                ],
                                                &[],
                                            );
                                        }
                                    };
                                }
                                {
                                    let __a = 0x551404u32;
                                    let __v = {
                                        let __a = 0x4b14f0u32.wrapping_add(
                                            (m.r_i8(this.wrapping_add(
                                                0x11, /* classPALSELECT_TASK::mSel */
                                            )) as u32),
                                        );
                                        m.r_u8(__a)
                                    };
                                    m.w_u8(__a, __v);
                                }
                                {
                                    let __a = 0x55140fu32;
                                    let __v = (((m.r_u8(0x551404u32) as i32) == 2i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            2i32 => {
                {
                    let __t24: u32 = this;
                    {
                        let _ = m.call(0x32b600, &[rt::sx(__t24)], &[]);
                    }
                };
            }
            3i32 => {
                {
                    let __t25: u32 = this;
                    {
                        let _ = m.call(0x32b490, &[rt::sx(__t25)], &[]);
                    }
                };
            }
            4i32 => {
                {
                    let __t26: u32 = this;
                    {
                        let _ = m.call(0x32b330, &[rt::sx(__t26)], &[]);
                    }
                };
            }
            5i32 => {
                {
                    let __t27: u32 = this;
                    {
                        let _ = m.call(0x32b170, &[rt::sx(__t27)], &[]);
                    }
                };
            }
            6i32 => {
                {
                    let __t28: u32 = this;
                    {
                        let _ = m.call(0x32afa0, &[rt::sx(__t28)], &[]);
                    }
                };
            }
            7i32 => {
                {
                    let __t29: u32 = this;
                    {
                        let _ = m.call(0x32acd0, &[rt::sx(__t29)], &[]);
                    }
                };
            }
            _ => {}
        }
    }
}

pub(super) fn run_32ba00(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_move_32ba00_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classPALSELECT_TASK::task_init` at `0x32bc40` (560 bytes), from `c_palselect_task/32bc40_task_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_init_32bc40(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_init_32bc40_body(&mut m, this)
}

fn task_init_32bc40_body(m: &mut Mem<'_>, this: u32) {
    m.w_u8(this /* classPALSELECT_TASK::mRno0 */, 1u8);
    m.w_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */), 0u8);
    m.w_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */), 0u8);
    m.w_u8(this.wrapping_add(3 /* classPALSELECT_TASK::mRno3 */), 0u8);
    m.w_u8(this.wrapping_add(0x10 /* classPALSELECT_TASK::m10 */), 0u8);
    m.w_i16(this.wrapping_add(0x1c /* classPALSELECT_TASK::m1c */), 0i16);
    m.w_i8(this.wrapping_add(0x11 /* classPALSELECT_TASK::mSel */), 0i8);
    m.w_u8(this.wrapping_add(0x12 /* classPALSELECT_TASK::m12 */), 0u8);
    m.w_u8(this.wrapping_add(0x13 /* classPALSELECT_TASK::m13 */), 0u8);
    m.w_u8(this.wrapping_add(0x14 /* classPALSELECT_TASK::m14 */), 0u8);
    m.w_u8(this.wrapping_add(0x15 /* classPALSELECT_TASK::m15 */), 0u8);
    m.w_u8(0x551400u32.wrapping_add(1 /* classCONFIG::m1 */), 3u8);
    if (((m.r_u8(0x551400u32.wrapping_add(1 /* classCONFIG::m1 */)) as i32) == 2i32)
        || ((m.r_u8(0x551400u32.wrapping_add(1 /* classCONFIG::m1 */)) as i32) == 3i32))
    {
        m.w_u8(0x551400u32.wrapping_add(4 /* classCONFIG::m4 */), 2u8);
        {
            let __a = 0x551400u32.wrapping_add(0xf /* classCONFIG::mf */);
            let __v = (((m.r_u8(0x551400u32.wrapping_add(4 /* classCONFIG::m4 */)) as i32) == 2i32)
                as u8);
            m.w_u8(__a, __v);
        }
    }
    {
        let __t1: u32 = 0x4bf9c0u32;
        let __t2: u8 = 0u8;
        {
            let _ = m.call(0x13c830, &[rt::sx(__t1), __t2 as u64], &[]);
        }
    };
    {
        let __t3: u32 = 0x4ecd50u32;
        let __t4: u8 = 0u8;
        {
            let _ = m.call(0x12feb0, &[rt::sx(__t3), __t4 as u64], &[]);
        }
    };
    {
        let __t5: u32 = 0x4ecd50u32;
        let __t6: u8 = 0u8;
        {
            let _ = m.call(0x12ffa0, &[rt::sx(__t5), __t6 as u64], &[]);
        }
    };
    {
        let __t7: u32 = 0x4ecd50u32;
        let __t8: u8 = 3u8;
        {
            let _ = m.call(0x12feb0, &[rt::sx(__t7), __t8 as u64], &[]);
        }
    };
    {
        let __t9: u32 = 0x4ecd50u32;
        let __t10: u8 = 3u8;
        {
            let _ = m.call(0x12ffa0, &[rt::sx(__t9), __t10 as u64], &[]);
        }
    };
    {
        let __t11: u32 = 0x4bd6c0u32;
        let __t12: u32 = 0x1c12000u32;
        let __t13: u32 = 0x3c9800u32;
        {
            let _ = m.call(
                0x12c7d0,
                &[rt::sx(__t11), rt::sx(__t12), rt::sx(__t13)],
                &[],
            );
        }
    };
    let _ = {
        let __t14: u32 = 0x4f0830u32;
        let __t15: u8 = 0u8;
        let __t16: u32 = 3u32;
        (m.call(0x219580, &[rt::sx(__t14), __t15 as u64, rt::sx(__t16)], &[])
            .0 as i32)
    };
    m.w_i32(this.wrapping_add(0xc /* classPALSELECT_TASK::mc */), 0i32);
    {
        let __a = this.wrapping_add(8 /* classPALSELECT_TASK::m8 */);
        let __v = {
            let __t17: u32 = 0x4bd6c0u32;
            let __t18: u32 = 0xfacu32;
            let __t19: i32 = 16i32;
            (m.call(
                0x12c6c0,
                &[rt::sx(__t17), rt::sx(__t18), __t19 as i64 as u64],
                &[],
            )
            .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    if (m.r_u32(this.wrapping_add(8 /* classPALSELECT_TASK::m8 */)) != 0) {
        {
            let __t20: u32 = m.r_u32(this.wrapping_add(8 /* classPALSELECT_TASK::m8 */));
            {
                let _ = m.call(0x335ac0, &[rt::sx(__t20)], &[]);
            }
        };
    }
    {
        let __t21: u32 = 0x4bf9c0u32;
        let __t22: i32 = 0i32;
        {
            let _ = m.call(0x13c5c0, &[rt::sx(__t21), __t22 as i64 as u64], &[]);
        }
    };
    if ((m.r_u8(0x551400u32.wrapping_add(2 /* classCONFIG::m2 */)) as i32) == 2i32) {
        m.w_u8(0x551400u32.wrapping_add(4 /* classCONFIG::m4 */), 2u8);
        {
            let __a = 0x551400u32.wrapping_add(0xf /* classCONFIG::mf */);
            let __v = (((m.r_u8(0x551400u32.wrapping_add(4 /* classCONFIG::m4 */)) as i32) == 2i32)
                as u8);
            m.w_u8(__a, __v);
        }
    }
    {
        let __t23: u32 = 0x4bd720u32;
        let __t24: u8 = 4u8;
        let __t25: u32 = 0x2f8060u32;
        {
            let _ = m.call(0x12e1f0, &[rt::sx(__t23), __t24 as u64, rt::sx(__t25)], &[]);
        }
    };
    {
        let __t26: u32 = 0x4bd720u32;
        let __t27: u8 = 1u8;
        {
            let _ = m.call(0x12e190, &[rt::sx(__t26), __t27 as u64], &[]);
        }
    };
    {
        let __t28: u32 = 0x551400u32;
        {
            let _ = m.call(0x2f26d0, &[rt::sx(__t28)], &[]);
        }
    };
    {
        let __t29: u32 = 0x555680u32;
        let __t30: u8 = (rt::div_s32(
            (m.r_u8(0x551400u32.wrapping_add(9 /* classCONFIG::m9 */)) as i32).wrapping_mul(90i32),
            10i32,
        ) as u8);
        {
            let _ = m.call(0x2f7460, &[rt::sx(__t29), __t30 as u64], &[]);
        }
    };
    {
        let __a = 0x4ea168u32;
        let __v = (m.r_u32(0x4ea168u32) & 0xf7ffffffu32);
        m.w_u32(__a, __v);
    }
}

pub(super) fn run_32bc40(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_init_32bc40_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classPALSELECT_TASK::main_loop` at `0x32bf30` (328 bytes), from `c_palselect_task/32bf30_main_loop.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn main_loop_32bf30(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    main_loop_32bf30_body(&mut m, this)
}

fn main_loop_32bf30_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this /* classPALSELECT_TASK::mRno0 */) as i32) {
            0i32 => {
                {
                    let __t1: u32 = this;
                    {
                        let _ = m.call(0x32bc40, &[rt::sx(__t1)], &[]);
                    }
                };
            }
            1i32 => {
                {
                    let __t2: u32 = this;
                    {
                        let _ = m.call(0x32ba00, &[rt::sx(__t2)], &[]);
                    }
                };
            }
            _ => {
                m.w_u8(this /* classPALSELECT_TASK::mRno0 */, 0u8);
                m.w_u8(this.wrapping_add(1 /* classPALSELECT_TASK::mRno1 */), 0u8);
                m.w_u8(this.wrapping_add(2 /* classPALSELECT_TASK::mRno2 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classPALSELECT_TASK::mRno3 */), 0u8);
                if (((m.r_u32(0x4bd2ecu32) & 0xc00u32) == 0xc00u32)
                    && ((m.r_u32(0x4bd2ecu32) & 0xc00u32) == 0xc00u32))
                {
                    {
                        let __a = 0x551413u32;
                        let __v = (((m.r_u8(0x551413u32) as i32) | 40i32) as u8);
                        m.w_u8(__a, __v);
                    }
                    if (((m.r_u8(0x4be2d8u32) as i32) & 2i32) != 0) {
                        {
                            let __a = 0x551413u32;
                            let __v = (((m.r_u8(0x551413u32) as i32) | 6i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
                if (m.r_u32(this.wrapping_add(0xc /* classPALSELECT_TASK::mpBuff1 */)) != 0) {
                    {
                        let __t3: u32 = 0x4bd6c0u32;
                        let __t4: u32 =
                            m.r_u32(this.wrapping_add(0xc /* classPALSELECT_TASK::mpBuff1 */));
                        {
                            let _ = m.call(0x12c5c0, &[rt::sx(__t3), rt::sx(__t4)], &[]);
                        }
                    };
                }
                if (m.r_u32(this.wrapping_add(8 /* classPALSELECT_TASK::mpBuff0 */)) != 0) {
                    {
                        let __t5: u32 = 0x4bd6c0u32;
                        let __t6: u32 =
                            m.r_u32(this.wrapping_add(8 /* classPALSELECT_TASK::mpBuff0 */));
                        {
                            let _ = m.call(0x12c5c0, &[rt::sx(__t5), rt::sx(__t6)], &[]);
                        }
                    };
                }
                {
                    let __t7: u32 = 0x4f0830u32;
                    {
                        let _ = m.call(0x2194b0, &[rt::sx(__t7)], &[]);
                    }
                };
                {
                    let __a = 0x4ea168u32;
                    let __v = (m.r_u32(0x4ea168u32) | 0x8000000u32);
                    m.w_u32(__a, __v);
                }
                {
                    let __t8: u32 = 0x4bd720u32;
                    let __t9: u32 = 0x2987c0u32;
                    {
                        let _ = m.call(0x12e1d0, &[rt::sx(__t8), rt::sx(__t9)], &[]);
                    }
                };
            }
        }
    }
    if ((m.r_u8(this /* classPALSELECT_TASK::mRno0 */) as i32) == 1i32) {
        {
            let __t10: u32 = this;
            {
                let _ = m.call(0x329b90, &[rt::sx(__t10)], &[]);
            }
        };
    }
}

pub(super) fn run_32bf30(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        main_loop_32bf30_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `Palselect_task_main` at `0x32c080` (96 bytes), from `c_palselect_task/32c080_Palselect_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn palselect_task_main_32c080(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    palselect_task_main_32c080_body(&mut m)
}

fn palselect_task_main_32c080_body(m: &mut Mem<'_>) {
    m.w_u8(0x558460u32, 0u8);
    m.w_u8(0x558461u32, 0u8);
    m.w_u8(0x558462u32, 0u8);
    m.w_u8(0x558463u32, 0u8);
    'l0: while true {
        m.step();
        {
            let __a = 0x4ea168u32;
            let __v = (m.r_i32(0x4ea168u32) | 0x1000i32);
            m.w_i32(__a, __v);
        }
        {
            let __t1: u32 = 0x558460u32;
            {
                let _ = m.call(0x32bf30, &[rt::sx(__t1)], &[]);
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

pub(super) fn run_32c080(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        palselect_task_main_32c080_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `palselect_task_main_32c080_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_32c080_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_32c080_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_32c080_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
{
            let __a = 0x4ea168u32;
            let __v = (m.r_i32(0x4ea168u32) | 0x1000i32);
            m.w_i32(__a, __v);
        }
{
            let __t1: u32 = 0x558460u32;
            {
                let _ = m.call(0x32bf30, &[rt::sx(__t1)], &[]);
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
