//! Draft translations of `c_gameover_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classGAMEOVER_TASK::move_direct` at `0x2f5f30` (736 bytes), from `c_gameover_task/2f5f30_move_direct.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_direct_2f5f30(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_direct_2f5f30_body(&mut m, this)
}

fn move_direct_2f5f30_body(m: &mut Mem<'_>, this: u32) {
    let mut alpha: u8 = 0u8;
    let mut rgba: u32 = 0u32;
    let mut pTile: u32 = 0u32;
    let mut pPrim: u32 = 0u32;
    let mut pTex: u32 = 0u32;
    alpha = 4u8;
    rgba = 0x30ffffffu32;
    's0: {
        let __entry: usize =
            match (m.r_u8(this.wrapping_add(2 /* classGAMEOVER_TASK::mRno1 */)) as i32) {
                0i32 => 0,
                1i32 => 1,
                2i32 => 2,
                3i32 => 3,
                4i32 => 4,
                _ => 5,
            };
        if __entry <= 0 {
            {
                let __t1 = this.wrapping_add(2 /* classGAMEOVER_TASK::mRno1 */);
                {
                    let __a = __t1;
                    let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            m.w_i16(this.wrapping_add(0xe /* classGAMEOVER_TASK::m0e */), 180i16);
            {
                let __t2: u32 = 0x8170c00u32;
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
            {
                let __t8: u32 = 0x555680u32;
                let __t9: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
                let __t10: i32 = 1i32;
                {
                    let _ = m.call(0x2f76f0, &[rt::sx(__t8), __t10 as i64 as u64], &[__t9]);
                }
            };
        }
        if __entry <= 1 {
            if !({
                let __t11: u32 = 0x555680u32;
                (m.call(0x2f76a0, &[rt::sx(__t11)], &[]).0 as i32)
            } != 0)
            {
                {
                    let __t12 = this.wrapping_add(2 /* classGAMEOVER_TASK::mRno1 */);
                    {
                        let __a = __t12;
                        let __v = ((m.r_u8(__t12) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
            break 's0;
        }
        if __entry <= 2 {
            {
                let __t13 = this.wrapping_add(0xe /* classGAMEOVER_TASK::m0e */);
                {
                    let __a = __t13;
                    let __v = ((m.r_i16(__t13) as i32).wrapping_sub(1i32) as i16);
                    m.w_i16(__a, __v);
                }
            }
            if ((m.r_i16(this.wrapping_add(0xe /* classGAMEOVER_TASK::m0e */)) as i32) < 120i32) {
                alpha = 16u8;
                rgba = 0x80ffffffu32;
            }
            if (((m.r_i16(this.wrapping_add(0xe /* classGAMEOVER_TASK::m0e */)) as i32) < 0i32)
                || ((m.r_u32(0x4bd318u32) & 1u32) != 0))
            {
                m.w_u8(this.wrapping_add(2 /* classGAMEOVER_TASK::mRno1 */), 3u8);
            }
            break 's0;
        }
        if __entry <= 3 {
            m.w_u8(this.wrapping_add(2 /* classGAMEOVER_TASK::mRno1 */), 4u8);
            m.w_i16(this.wrapping_add(0xe /* classGAMEOVER_TASK::m0e */), 0i16);
            {
                let __t14: i32 = 1i32;
                {
                    let _ = m.call(0x229d50, &[__t14 as i64 as u64], &[]);
                }
            };
            let _ = {
                let __t15: u32 = 0x503b40u32;
                let __t16: u16 = 20u16;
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
            break 's0;
        }
        if __entry <= 4 {
            if !({
                let __t21: u32 = 0x503b40u32;
                (m.call(0x21e8e0, &[rt::sx(__t21)], &[]).0 as u32)
            } != 0)
            {
                m.w_u8(this.wrapping_add(1 /* classGAMEOVER_TASK::m1 */), 3u8);
                m.w_u8(this.wrapping_add(2 /* classGAMEOVER_TASK::mRno1 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classGAMEOVER_TASK::mRno2 */), 0u8);
            }
            break 's0;
        }
    }
    pTile = {
        let __t22: u32 = 0x4ea140u32;
        let __t23: u32 = 32u32;
        (m.call(0x1e8f00, &[rt::sx(__t22), rt::sx(__t23)], &[]).0 as u32)
    };
    if (pTile != 0) {
        m.w_u32(pTile /* TILE_WH::mTag */, 0x80000000u32);
        m.w_u32(pTile.wrapping_add(4 /* TILE_WH::mAttr */), 0x18180246u32);
        {
            let __t24 = pTile.wrapping_add(4 /* TILE_WH::mAttr */);
            {
                let __a = __t24;
                let __v = (m.r_u32(__t24) | 0x32000u32);
                m.w_u32(__a, __v);
            }
        }
        m.w_u8(pTile.wrapping_add(0xf /* TILE_WH::mFix */), alpha);
        m.w_u32(pTile.wrapping_add(8 /* TILE_WH::mRgba */), rgba);
        m.w_u32(pTile.wrapping_add(0x10 /* TILE_WH::mXy */), 0x79007000u32);
        m.w_u32(pTile.wrapping_add(0x14 /* TILE_WH::mZ */), 0xfffffcu32);
        m.w_u32(pTile.wrapping_add(0x18 /* TILE_WH::mWh */), 0x1c002000u32);
        {
            let __t25: u32 = 0x4f0800u32;
            let __t26: u32 = pTile;
            let __t27: u32 = 2u32;
            {
                let _ = m.call(
                    0x1378e0,
                    &[rt::sx(__t25), rt::sx(__t26), rt::sx(__t27)],
                    &[],
                );
            }
        };
    }
    if ({
        pPrim = {
            let __t28: u32 = 0x4ea140u32;
            let __t29: u32 = 48u32;
            (m.call(0x1e8f00, &[rt::sx(__t28), rt::sx(__t29)], &[]).0 as u32)
        };
        let __t30: u32 = pPrim;
        __t30
    } != 0)
    {
        pTex = {
            let __t31: u32 = 0x4ecd50u32;
            let __t32: u8 = 2u8;
            let __t33: u32 = 0x213u32;
            (m.call(0x12f0a0, &[rt::sx(__t31), __t32 as u64, rt::sx(__t33)], &[])
                .0 as u32)
        };
        if (pTex != 0) {
            m.w_u32(pPrim /* SPRT_UV::mTag */, 0x80000000u32);
            {
                let __a = pPrim.wrapping_add(4 /* SPRT_UV::mAttr */);
                let __v = 0x20280356u32;
                m.w_u32(__a, __v);
            }
            {
                let __a = pPrim.wrapping_add(0x10 /* SPRT_UV::mpTex */);
                let __v = pTex;
                m.w_u32(__a, __v);
            }
            {
                let __a = pPrim.wrapping_add(0x14 /* SPRT_UV::mU */);
                let __v = 0i16;
                m.w_i16(__a, __v);
            }
            {
                let __a = pPrim.wrapping_add(0x16 /* SPRT_UV::mV */);
                let __v = 0i16;
                m.w_i16(__a, __v);
            }
            {
                let __t34 = pPrim.wrapping_add(4 /* SPRT_UV::mAttr */);
                {
                    let __a = __t34;
                    let __v = (m.r_u32(__t34) | 0x32000u32);
                    m.w_u32(__a, __v);
                }
            }
            {
                let __a = pPrim.wrapping_add(0xf /* SPRT_UV::mFix */);
                let __v = 32u8;
                m.w_u8(__a, __v);
            }
            {
                let __a = pPrim.wrapping_add(8 /* SPRT_UV::mRgba */);
                let __v = 0x30808080u32;
                m.w_u32(__a, __v);
            }
            {
                let __a = pPrim.wrapping_add(0x20 /* SPRT_UV::mUv1 */);
                let __v = 0x7f407800u32;
                m.w_u32(__a, __v);
            }
            {
                let __a = pPrim.wrapping_add(0x24 /* SPRT_UV::mZ */);
                let __v = 0xfffffcu32;
                m.w_u32(__a, __v);
            }
            {
                let __a = pPrim.wrapping_add(0x28 /* SPRT_UV::mXy1 */);
                let __v = 0x3801000u32;
                m.w_u32(__a, __v);
            }
            {
                let __a = pPrim.wrapping_add(0x18 /* SPRT_UV::mUv0 */);
                let __v = 0u32;
                m.w_u32(__a, __v);
            }
            {
                let __a = pPrim.wrapping_add(0x1c /* SPRT_UV::mXy0 */);
                let __v = 0x3700ff0u32;
                m.w_u32(__a, __v);
            }
            {
                let __t35: u32 = 0x4f0800u32;
                let __t36: u32 = pPrim;
                let __t37: u32 = 2u32;
                {
                    let _ = m.call(
                        0x1378e0,
                        &[rt::sx(__t35), rt::sx(__t36), rt::sx(__t37)],
                        &[],
                    );
                }
            };
        }
    }
}

pub(super) fn run_2f5f30(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_direct_2f5f30_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classGAMEOVER_TASK::task_move` at `0x2f6d00` (952 bytes), from `c_gameover_task/2f6d00_task_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_move_2f6d00(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_move_2f6d00_body(&mut m, this)
}

fn task_move_2f6d00_body(m: &mut Mem<'_>, this: u32) {
    let mut i: i32 = 0i32;
    's0: {
        match (m.r_u8(this.wrapping_add(1 /* classGAMEOVER_TASK::mRno1 */)) as i32) {
            0i32 => {
                m.w_u8(this.wrapping_add(1 /* classGAMEOVER_TASK::mRno1 */), 1u8);
                m.w_i16(this.wrapping_add(0xe /* classGAMEOVER_TASK::m0e */), 0i16);
                m.w_u8(0x4ea14bu32, 0u8);
            }
            1i32 => {
                {
                    let __t1: u32 = this;
                    {
                        let _ = m.call(0x2f6210, &[rt::sx(__t1)], &[]);
                    }
                };
            }
            2i32 => {
                {
                    let __t2: u32 = this;
                    task_move_2f6d00__task_exit(m, __t2)
                };
            }
            3i32 => {
                {
                    let __t3: u32 = 0x552f60u32;
                    {
                        let _ = m.call(0x2f19c0, &[rt::sx(__t3)], &[]);
                    }
                };
                {
                    let __t4: u32 = 0x4e7ce0u32;
                    {
                        let _ = m.call(0x1d7010, &[rt::sx(__t4)], &[]);
                    }
                };
                {
                    let __t5: u32 = 0x5558d0u32;
                    {
                        let _ = m.call(0x308930, &[rt::sx(__t5)], &[]);
                    }
                };
                {
                    let __t6: u32 = 0x526f50u32;
                    {
                        let _ = m.call(0x297b40, &[rt::sx(__t6)], &[]);
                    }
                };
                {
                    let _ = m.call(0x229d00, &[], &[]);
                };
                m.w_u8(0x507ec7u32, 0u8);
                if ((m.r_i16(0x5539ccu32) as i32) < 0i32) {
                    {
                        let __t7: u32 = this;
                        task_move_2f6d00__task_exit(m, __t7)
                    };
                } else {
                    m.w_u8(0x4be307u32, 1u8);
                    {
                        let __t8: u32 = 0x551c00u32;
                        let __t9: i32 = 6i32;
                        let __t10: i32 = 1i32;
                        {
                            let _ = m.call(
                                0x2f1520,
                                &[rt::sx(__t8), __t9 as i64 as u64, __t10 as i64 as u64],
                                &[],
                            );
                        }
                    };
                    m.w_u8(0x4ea14bu32, 0u8);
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
                        let __t11: u32 = 0x4bd720u32;
                        let __t12: u32 = 0x144150u32;
                        {
                            let _ = m.call(0x12e1d0, &[rt::sx(__t11), rt::sx(__t12)], &[]);
                        }
                    };
                }
            }
            4i32 => {
                {
                    let __t13: u32 = this;
                    task_move_2f6d00__task_exit(m, __t13)
                };
            }
            5i32 => {
                {
                    let __t14: u32 = this;
                    {
                        let _ = m.call(0x2f5f30, &[rt::sx(__t14)], &[]);
                    }
                };
            }
            6i32 => {
                's1: {
                    match (m.r_u8(this.wrapping_add(2 /* classGAMEOVER_TASK::mRno2 */)) as i32) {
                        0i32 => {
                            m.w_u8(this.wrapping_add(2 /* classGAMEOVER_TASK::mRno2 */), 1u8);
                            let _ = {
                                let __t15: u32 = 0x503b40u32;
                                let __t16: u16 = 30u16;
                                let __t17: u32 = 0xffffffu32;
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
                        }
                        1i32 => {
                            if ({
                                let __t21: u32 = 0x503b40u32;
                                (m.call(0x21e8e0, &[rt::sx(__t21)], &[]).0 as u32)
                            } != 0)
                            {
                                break 's1;
                            }
                            let _ = {
                                let __t22: u32 = 0x503b40u32;
                                let __t23: u16 = 30u16;
                                let __t24: u32 = 0xffffffu32;
                                let __t25: u32 = 0u32;
                                let __t26: u8 = 255u8;
                                let __t27: u32 = 0xfffffdu32;
                                (m.call(
                                    0x21e680,
                                    &[
                                        rt::sx(__t22),
                                        __t23 as u64,
                                        rt::sx(__t24),
                                        rt::sx(__t25),
                                        __t26 as u64,
                                        rt::sx(__t27),
                                    ],
                                    &[],
                                )
                                .0 as i32)
                            };
                            m.w_u8(this /* classGAMEOVER_TASK::mRno0 */, 0u8);
                            m.w_u8(this.wrapping_add(1 /* classGAMEOVER_TASK::mRno1 */), 0u8);
                            m.w_u8(this.wrapping_add(2 /* classGAMEOVER_TASK::mRno2 */), 0u8);
                            m.w_u8(this.wrapping_add(3 /* classGAMEOVER_TASK::mRno3 */), 0u8);
                            m.w_i16(this.wrapping_add(0xe /* classGAMEOVER_TASK::m0e */), 0i16);
                            m.w_u8(0x4ea14bu32, 0u8);
                            i = 0i32;
                            'l2: loop {
                                m.step();
                                if !(i < 5i32) {
                                    break;
                                }
                                m.w_u32(0x4ea184u32.wrapping_add((i as u32).wrapping_mul(4)), 0u32);
                                m.w_u32(0x4ea170u32.wrapping_add((i as u32).wrapping_mul(4)), 0u32);
                                i = i.wrapping_add(1i32);
                            }
                            {
                                let __t28: u32 = 0x4bd720u32;
                                let __t29: u32 = 0x21a7b0u32;
                                {
                                    let _ = m.call(0x12e1d0, &[rt::sx(__t28), rt::sx(__t29)], &[]);
                                }
                            };
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}

fn task_move_2f6d00__task_exit(m: &mut Mem<'_>, mut pTask: u32) {
    {
        let _ = m.call(0x229d00, &[], &[]);
    };
    m.w_u8(pTask /* classGAMEOVER_TASK::mRno0 */, 0u8);
    m.w_u8(pTask.wrapping_add(1 /* classGAMEOVER_TASK::mRno1 */), 0u8);
    m.w_u8(pTask.wrapping_add(2 /* classGAMEOVER_TASK::mRno2 */), 0u8);
    m.w_u8(pTask.wrapping_add(3 /* classGAMEOVER_TASK::mRno3 */), 0u8);
    m.w_i16(pTask.wrapping_add(0xe /* classGAMEOVER_TASK::m0e */), 0i16);
    m.w_u8(0x4ea14bu32, 0u8);
    if ((m.r_u8(0x4be318u32) as i32) == 6i32) {
        {
            let __t1: u32 = 0x4bd720u32;
            let __t2: u32 = 0x3f7220u32;
            {
                let _ = m.call(0x12e1d0, &[rt::sx(__t1), rt::sx(__t2)], &[]);
            }
        };
    } else {
        {
            let __t3: u32 = 0x4bd720u32;
            let __t4: u32 = 0x1405c0u32;
            {
                let _ = m.call(0x12e1d0, &[rt::sx(__t3), rt::sx(__t4)], &[]);
            }
        };
    }
}

pub(super) fn run_2f6d00(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_move_2f6d00_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classGAMEOVER_TASK::task_init` at `0x2f70c0` (496 bytes), from `c_gameover_task/2f70c0_task_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_init_2f70c0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_init_2f70c0_body(&mut m, this)
}

fn task_init_2f70c0_body(m: &mut Mem<'_>, this: u32) {
    let mut i: i32 = 0i32;
    m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno0)), 1u8);
    m.w_u8(this.wrapping_add(off!(classGAMEOVER_TASK, mCnt8)), 0u8);
    m.w_i16(this.wrapping_add(off!(classGAMEOVER_TASK, mTimer16)), 0i16);
    m.w_i8(this.wrapping_add(off!(classGAMEOVER_TASK, mSelect_id)), 0i8);
    {
        let __a = 0x4ea168u32;
        let __v = (m.r_u32(0x4ea168u32) & 0xffffdfffu32);
        m.w_u32(__a, __v);
    }
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 16i32) {
            break;
        }
        m.w_u32(
            (this.wrapping_add(off!(classGAMEOVER_TASK, mAnm_work_no)))
                .wrapping_add((i as u32).wrapping_mul(4)),
            0u32,
        );
        i = i.wrapping_add(1i32);
    }
    's0: {
        match (m.r_u8(0x4be2f9u32) as i32) {
            3i32 => {
                m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno1)), 5u8);
            }
            _ => {
                m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno1)), 0u8);
                m.w_u8(0x4ea14bu32, 1u8);
                {
                    let __t1: u32 = 0x4bf9c0u32;
                    let __t2: u8 = 1u8;
                    {
                        let _ = m.call(0x13c830, &[rt::sx(__t1), __t2 as u64], &[]);
                    }
                };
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
                    let __a = this.wrapping_add(off!(classGAMEOVER_TASK, mpAnm_spr));
                    let __v = {
                        let __t7: u32 = 0x4bd6c0u32;
                        let __t8: u32 = 0xfacu32;
                        let __t9: i32 = 16i32;
                        (m.call(
                            0x12c6c0,
                            &[rt::sx(__t7), rt::sx(__t8), __t9 as i64 as u64],
                            &[],
                        )
                        .0 as u32)
                    };
                    m.w_u32(__a, __v);
                }
                {
                    let __t10: u32 = 0x4ecd50u32;
                    let __t11: u8 = 3u8;
                    {
                        let _ = m.call(0x12feb0, &[rt::sx(__t10), __t11 as u64], &[]);
                    }
                };
                {
                    let __t12: u32 = 0x4ecd50u32;
                    let __t13: u8 = 3u8;
                    {
                        let _ = m.call(0x12ffa0, &[rt::sx(__t12), __t13 as u64], &[]);
                    }
                };
                {
                    let __t14: u32 = 0x4f0830u32;
                    let __t15: u8 = 1u8;
                    let __t16: u32 = 3u32;
                    {
                        let _ =
                            m.call(0x219580, &[rt::sx(__t14), __t15 as u64, rt::sx(__t16)], &[]);
                    }
                };
                {
                    let __t17: u32 = 0x547280u32;
                    {
                        let _ = m.call(0x2e6390, &[rt::sx(__t17)], &[]);
                    }
                };
                {
                    let __t18: u32 = 0x568840u32;
                    {
                        let _ = m.call(0x3e55a0, &[rt::sx(__t18)], &[]);
                    }
                };
                {
                    let __t19: u32 = 0x504cc0u32;
                    let __t20: u32 = 4u32;
                    {
                        let _ = m.call(0x22cf90, &[rt::sx(__t19), rt::sx(__t20)], &[]);
                    }
                };
                {
                    let __t21: u32 =
                        m.r_u32(this.wrapping_add(off!(classGAMEOVER_TASK, mpAnm_spr)));
                    {
                        let _ = m.call(0x335ac0, &[rt::sx(__t21)], &[]);
                    }
                };
                {
                    let __t22: u32 = 0x4bf9c0u32;
                    let __t23: u8 = 15u8;
                    let __t24: u8 = task_init_2f70c0__lang_get(m);
                    {
                        let _ = m.call(0x13c030, &[rt::sx(__t22), __t23 as u64, __t24 as u64], &[]);
                    }
                };
                {
                    let __a = this.wrapping_add(off!(classGAMEOVER_TASK, mphDemo_tex));
                    let __v = {
                        let __t25: u32 = 0x4ecd50u32;
                        let __t26: u8 = 3u8;
                        let __t27: u32 = 0x723u32;
                        (m.call(0x12f0a0, &[rt::sx(__t25), __t26 as u64, rt::sx(__t27)], &[])
                            .0 as u32)
                    };
                    m.w_u32(__a, __v);
                }
                {
                    let __t28: u32 =
                        m.r_u32(this.wrapping_add(off!(classGAMEOVER_TASK, mpAnm_spr)));
                    let __t29: u32 =
                        m.r_u32(this.wrapping_add(off!(classGAMEOVER_TASK, mphDemo_tex)));
                    {
                        let _ = m.call(0x335950, &[rt::sx(__t28), rt::sx(__t29)], &[]);
                    }
                };
            }
        }
    }
}

fn task_init_2f70c0__lang_get(m: &mut Mem<'_>) -> u8 {
    let mut lang: i32 = 0i32;
    if !(m.r_u8(0x55140fu32) != 0) {
        lang = task_init_2f70c0__lang_sub(m);
    } else {
        lang = 2i32;
    }
    return (lang as u8);
}

fn task_init_2f70c0__lang_sub(m: &mut Mem<'_>) -> i32 {
    let mut l: i32 = 0i32;
    l = (m.r_u8(0x551404u32) as i32);
    if (l == 2i32) {
        return 1i32;
    }
    return l;
}

pub(super) fn run_2f70c0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_init_2f70c0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classGAMEOVER_TASK, mAnm_work_no) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classGAMEOVER_TASK, mCnt8) == 0xd);
    assert!(core::mem::offset_of!(sor_types::classGAMEOVER_TASK, mSelect_id) == 0xc);
    assert!(core::mem::offset_of!(sor_types::classGAMEOVER_TASK, mTimer16) == 0xe);
    assert!(core::mem::offset_of!(sor_types::classGAMEOVER_TASK, mpAnm_spr) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classGAMEOVER_TASK, mphDemo_tex) == 0x50);
    assert!(core::mem::offset_of!(sor_types::classTASK_MODULE, mRno0) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classTASK_MODULE, mRno1) == 0x1);
};

/// `Gameover_task_main` at `0x2f72b0` (312 bytes), from `c_gameover_task/2f72b0_Gameover_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn gameover_task_main_2f72b0(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    gameover_task_main_2f72b0_body(&mut m)
}

fn gameover_task_main_2f72b0_body(m: &mut Mem<'_>) {
    m.w_u8(0x555620u32 /* classGAMEOVER_TASK::mRno0 */, 0u8);
    m.w_u8(
        0x555620u32.wrapping_add(1 /* classGAMEOVER_TASK::mRno1 */),
        0u8,
    );
    m.w_u8(
        0x555620u32.wrapping_add(2 /* classGAMEOVER_TASK::mRno2 */),
        0u8,
    );
    m.w_u8(
        0x555620u32.wrapping_add(3 /* classGAMEOVER_TASK::mRno3 */),
        0u8,
    );
    'l0: loop {
        m.step();
        's1: {
            match (m.r_u8(0x555620u32 /* classGAMEOVER_TASK::mRno0 */) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x555620u32;
                        {
                            let _ = m.call(0x2f70c0, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    {
                        let __t2: u32 = 0x555620u32;
                        {
                            let _ = m.call(0x2f6d00, &[rt::sx(__t2)], &[]);
                        }
                    };
                }
                _ => {
                    m.w_u8(0x555620u32 /* classGAMEOVER_TASK::mRno0 */, 0u8);
                    m.w_u8(
                        0x555620u32.wrapping_add(1 /* classGAMEOVER_TASK::mRno1 */),
                        0u8,
                    );
                    m.w_u8(
                        0x555620u32.wrapping_add(2 /* classGAMEOVER_TASK::mRno2 */),
                        0u8,
                    );
                    m.w_u8(
                        0x555620u32.wrapping_add(3 /* classGAMEOVER_TASK::mRno3 */),
                        0u8,
                    );
                    m.w_u32(0x4ea184u32, 0u32);
                    m.w_u32(0x4ea170u32, 0u32);
                    m.w_u32(0x4ea184u32.wrapping_add(4), 0u32);
                    m.w_u32(0x4ea170u32.wrapping_add(4), 0u32);
                    m.w_u32(0x4ea184u32.wrapping_add(8), 0u32);
                    m.w_u32(0x4ea170u32.wrapping_add(8), 0u32);
                    m.w_u32(0x4ea184u32.wrapping_add(0xc), 0u32);
                    m.w_u32(0x4ea170u32.wrapping_add(0xc), 0u32);
                    m.w_u32(0x4ea184u32.wrapping_add(0x10), 0u32);
                    m.w_u32(0x4ea170u32.wrapping_add(0x10), 0u32);
                    if (m.r_u32(0x555620u32.wrapping_add(8 /* classGAMEOVER_TASK::mpBuf */)) != 0) {
                        {
                            let __t3: u32 = 0x4bd6c0u32;
                            let __t4: u32 = m.r_u32(
                                0x555620u32.wrapping_add(8 /* classGAMEOVER_TASK::mpBuf */),
                            );
                            {
                                let _ = m.call(0x12c5c0, &[rt::sx(__t3), rt::sx(__t4)], &[]);
                            }
                        };
                    }
                    {
                        let __t5: u32 = 0x4bd720u32;
                        let __t6: u32 = 0x1405c0u32;
                        {
                            let _ = m.call(0x12e1d0, &[rt::sx(__t5), rt::sx(__t6)], &[]);
                        }
                    };
                }
            }
        }
        {
            let __t7: u32 = 0x4bd720u32;
            let __t8: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t7), __t8 as u64], &[]);
            }
        };
    }
}

pub(super) fn run_2f72b0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        gameover_task_main_2f72b0_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `gameover_task_main_2f72b0_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_2f72b0_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_2f72b0_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_2f72b0_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
's1: {
            match (m.r_u8(0x555620u32 /* classGAMEOVER_TASK::mRno0 */) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x555620u32;
                        {
                            let _ = m.call(0x2f70c0, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    {
                        let __t2: u32 = 0x555620u32;
                        {
                            let _ = m.call(0x2f6d00, &[rt::sx(__t2)], &[]);
                        }
                    };
                }
                _ => {
                    m.w_u8(0x555620u32 /* classGAMEOVER_TASK::mRno0 */, 0u8);
                    m.w_u8(
                        0x555620u32.wrapping_add(1 /* classGAMEOVER_TASK::mRno1 */),
                        0u8,
                    );
                    m.w_u8(
                        0x555620u32.wrapping_add(2 /* classGAMEOVER_TASK::mRno2 */),
                        0u8,
                    );
                    m.w_u8(
                        0x555620u32.wrapping_add(3 /* classGAMEOVER_TASK::mRno3 */),
                        0u8,
                    );
                    m.w_u32(0x4ea184u32, 0u32);
                    m.w_u32(0x4ea170u32, 0u32);
                    m.w_u32(0x4ea184u32.wrapping_add(4), 0u32);
                    m.w_u32(0x4ea170u32.wrapping_add(4), 0u32);
                    m.w_u32(0x4ea184u32.wrapping_add(8), 0u32);
                    m.w_u32(0x4ea170u32.wrapping_add(8), 0u32);
                    m.w_u32(0x4ea184u32.wrapping_add(0xc), 0u32);
                    m.w_u32(0x4ea170u32.wrapping_add(0xc), 0u32);
                    m.w_u32(0x4ea184u32.wrapping_add(0x10), 0u32);
                    m.w_u32(0x4ea170u32.wrapping_add(0x10), 0u32);
                    if (m.r_u32(0x555620u32.wrapping_add(8 /* classGAMEOVER_TASK::mpBuf */)) != 0) {
                        {
                            let __t3: u32 = 0x4bd6c0u32;
                            let __t4: u32 = m.r_u32(
                                0x555620u32.wrapping_add(8 /* classGAMEOVER_TASK::mpBuf */),
                            );
                            {
                                let _ = m.call(0x12c5c0, &[rt::sx(__t3), rt::sx(__t4)], &[]);
                            }
                        };
                    }
                    {
                        let __t5: u32 = 0x4bd720u32;
                        let __t6: u32 = 0x1405c0u32;
                        {
                            let _ = m.call(0x12e1d0, &[rt::sx(__t5), rt::sx(__t6)], &[]);
                        }
                    };
                }
            }
        }
{
            let __t7: u32 = 0x4bd720u32;
            let __t8: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t7), __t8 as u64], &[]);
            }
        };
}
}
}
// ---- end of resume variants ----
