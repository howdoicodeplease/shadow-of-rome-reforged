//! Draft translations of `c_result_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classRESULT_TASK::save_screen` at `0x3dbae0` (712 bytes), from `c_result_task/3dbae0_save_screen.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn save_screen_3dbae0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    save_screen_3dbae0_body(&mut m, this)
}

fn save_screen_3dbae0_body(m: &mut Mem<'_>, this: u32) {
    if ((m.r_u8(0x4be318u32) as i32) == 6i32) {
        if ({
            let __t1: u32 = 0x558580u32;
            (m.call(0x341750, &[rt::sx(__t1)], &[]).0 as i32)
        } != 0)
        {
            m.w_u8(this.wrapping_add(1 /* classRESULT_TASK::mRno1 */), 2u8);
            m.w_u8(this.wrapping_add(2 /* classRESULT_TASK::mRno2 */), 0u8);
            m.w_u8(this.wrapping_add(3 /* classRESULT_TASK::mRno3 */), 0u8);
        }
    } else {
        if (m.r_u8(0x4be319u32) != 0) {
            's0: {
                match (m.r_u8(this.wrapping_add(3 /* classRESULT_TASK::mRno3 */)) as i32) {
                    0i32 => {
                        if (m.r_u32(this.wrapping_add(0xcc /* classRESULT_TASK::mcc */)) != 0) {
                            m.w_u8(this.wrapping_add(3 /* classRESULT_TASK::mRno3 */), 1u8);
                        } else {
                            m.w_u8(this.wrapping_add(3 /* classRESULT_TASK::mRno3 */), 2u8);
                        }
                    }
                    1i32 => {
                        if ({
                            let __t2: u32 = 0x558580u32;
                            (m.call(0x341750, &[rt::sx(__t2)], &[]).0 as i32)
                        } != 0)
                        {
                            m.w_u8(this.wrapping_add(3 /* classRESULT_TASK::mRno3 */), 2u8);
                        }
                    }
                    2i32 => {
                        m.w_u8(0x4be319u32, 0u8);
                        m.w_u8(this.wrapping_add(1 /* classRESULT_TASK::mRno1 */), 2u8);
                        m.w_u8(this.wrapping_add(2 /* classRESULT_TASK::mRno2 */), 0u8);
                        m.w_u8(this.wrapping_add(3 /* classRESULT_TASK::mRno3 */), 0u8);
                    }
                    _ => {}
                }
            }
        } else {
            's0: {
                match (m.r_u8(this.wrapping_add(3 /* classRESULT_TASK::mRno3 */)) as i32) {
                    0i32 => {
                        if ((m.r_i8(0x4be2ffu32) != 0)
                            && !((m.r_u32(this.wrapping_add(0xc8 /* classRESULT_TASK::mFlag */))
                                & 16u32)
                                != 0))
                        {
                            {
                                let __t3 = this.wrapping_add(3 /* classRESULT_TASK::mRno3 */);
                                {
                                    let __a = __t3;
                                    let __v = ((m.r_u8(__t3) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            if ((m.r_u32(this.wrapping_add(0xc8 /* classRESULT_TASK::mFlag */))
                                & 2u32)
                                != 0)
                            {
                                {
                                    let __t4: u32 = 0x551c00u32;
                                    let __t5: u8 = 16u8;
                                    let __t6: u8 = 0u8;
                                    {
                                        let _ = m.call(
                                            0x2f2190,
                                            &[rt::sx(__t4), __t5 as u64, __t6 as u64],
                                            &[],
                                        );
                                    }
                                };
                            } else {
                                if ((m
                                    .r_u32(this.wrapping_add(0xc8 /* classRESULT_TASK::mFlag */))
                                    & 4u32)
                                    != 0)
                                {
                                    {
                                        let __t7: u32 = 0x551c00u32;
                                        let __t8: u8 = 0u8;
                                        let __t9: u8 = 0u8;
                                        {
                                            let _ = m.call(
                                                0x2f2190,
                                                &[rt::sx(__t7), __t8 as u64, __t9 as u64],
                                                &[],
                                            );
                                        }
                                    };
                                }
                            }
                            {
                                let __t10: u32 = 0x551c00u32;
                                let __t11: i8 = m.r_i8(0x552668u32);
                                let __t12: u8 = 0u8;
                                let __t13: i16 = {
                                    let __a = 0x4af040u32.wrapping_add((m.r_u8(0x4be2feu32) as u32).wrapping_mul(0xa)) /* AREA_TBL::m0 */;
                                    m.r_i16(__a)
                                };
                                let __t14: u8 = {
                                    let __a = (0x4af040u32.wrapping_add(
                                        (m.r_u8(0x4be2feu32) as u32).wrapping_mul(0xa),
                                    ))
                                    .wrapping_add(2 /* AREA_TBL::m2 */);
                                    m.r_u8(__a)
                                };
                                let __t15: u8 = {
                                    let __a = (0x4af040u32.wrapping_add(
                                        (m.r_u8(0x4be2feu32) as u32).wrapping_mul(0xa),
                                    ))
                                    .wrapping_add(3 /* AREA_TBL::m3 */);
                                    m.r_u8(__a)
                                };
                                {
                                    let _ = m.call(
                                        0x2f1db0,
                                        &[
                                            rt::sx(__t10),
                                            __t11 as i64 as u64,
                                            __t12 as u64,
                                            __t13 as i64 as u64,
                                            __t14 as u64,
                                            __t15 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                            {
                                let __t16: u32 = 0x4f0830u32;
                                let __t17: i16 = 0x2e0i16;
                                let __t18: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                    3i32
                                } else {
                                    0i32
                                }) as u8);
                                let __t19: u32 = 0u32;
                                {
                                    let _ = m.call(
                                        0x218a80,
                                        &[
                                            rt::sx(__t16),
                                            __t17 as i64 as u64,
                                            __t18 as u64,
                                            rt::sx(__t19),
                                        ],
                                        &[],
                                    );
                                }
                            };
                        } else {
                            {
                                let __t20 = this.wrapping_add(3 /* classRESULT_TASK::mRno3 */);
                                {
                                    let __a = __t20;
                                    let __v = ((m.r_u8(__t20) as i32).wrapping_add(3i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                        }
                    }
                    1i32 => {
                        's1: {
                            match (m.r_i16(0x4f573eu32) as i32) {
                                1i32 => {
                                    {
                                        let __t21 =
                                            this.wrapping_add(3 /* classRESULT_TASK::mRno3 */);
                                        {
                                            let __a = __t21;
                                            let __v =
                                                ((m.r_u8(__t21) as i32).wrapping_add(1i32) as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                }
                                2i32 => {
                                    {
                                        let __t22 =
                                            this.wrapping_add(3 /* classRESULT_TASK::mRno3 */);
                                        {
                                            let __a = __t22;
                                            let __v =
                                                ((m.r_u8(__t22) as i32).wrapping_add(2i32) as u8);
                                            m.w_u8(__a, __v);
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    2i32 => {
                        if ({
                            let __t23: u32 = 0x558580u32;
                            let __t24: i32 = 1i32;
                            (m.call(0x342dd0, &[rt::sx(__t23), __t24 as i64 as u64], &[])
                                .0 as i32)
                        } != 0)
                        {
                            {
                                let __t25 = this.wrapping_add(3 /* classRESULT_TASK::mRno3 */);
                                {
                                    let __a = __t25;
                                    let __v = ((m.r_u8(__t25) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                        }
                    }
                    3i32 => {
                        if ((m.r_u32(this.wrapping_add(0xc8 /* classRESULT_TASK::mFlag */)) & 1u32)
                            != 0)
                        {
                            {
                                let __t26 = this.wrapping_add(2 /* classRESULT_TASK::mRno2 */);
                                {
                                    let __a = __t26;
                                    let __v = ((m.r_u8(__t26) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                            m.w_u8(this.wrapping_add(3 /* classRESULT_TASK::mRno3 */), 0u8);
                        } else {
                            m.w_u8(this.wrapping_add(1 /* classRESULT_TASK::mRno1 */), 2u8);
                            m.w_u8(this.wrapping_add(2 /* classRESULT_TASK::mRno2 */), 0u8);
                            m.w_u8(this.wrapping_add(3 /* classRESULT_TASK::mRno3 */), 0u8);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

pub(super) fn run_3dbae0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        save_screen_3dbae0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classRESULT_TASK::chain_to_game` at `0x3dcef0` (488 bytes), from `c_result_task/3dcef0_chain_to_game.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn chain_to_game_3dcef0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    chain_to_game_3dcef0_body(&mut m, this)
}

fn chain_to_game_3dcef0_body(m: &mut Mem<'_>, this: u32) {
    let fp = m.enter(0x19);
    let mut cnt: i32 = 0i32;
    for __i in 0..25u32 {
        m.w_u8((fp + 0) + __i, 0);
    }
    m.w_i8(((fp + 0) + 0), 14i8);
    m.w_i8(((fp + 0) + 1), 12i8);
    m.w_i8(((fp + 0) + 2), 15i8);
    m.w_i8(((fp + 0) + 3), 13i8);
    m.w_i8(((fp + 0) + 4), 28i8);
    m.w_i8(((fp + 0) + 5), 14i8);
    m.w_i8(((fp + 0) + 6), 6i8);
    m.w_i8(((fp + 0) + 7), 15i8);
    m.w_i8(((fp + 0) + 8), 33i8);
    m.w_i8(((fp + 0) + 9), 16i8);
    m.w_i8(((fp + 0) + 0xa), 8i8);
    m.w_i8(((fp + 0) + 0xb), 17i8);
    m.w_i8(((fp + 0) + 0xc), 18i8);
    m.w_i8(((fp + 0) + 0xd), 18i8);
    m.w_i8(((fp + 0) + 0xe), 38i8);
    m.w_i8(((fp + 0) + 0xf), 19i8);
    m.w_i8(((fp + 0) + 0x10), 19i8);
    m.w_i8(((fp + 0) + 0x11), 20i8);
    m.w_i8(((fp + 0) + 0x12), 10i8);
    m.w_i8(((fp + 0) + 0x13), 21i8);
    m.w_i8(((fp + 0) + 0x14), 45i8);
    m.w_i8(((fp + 0) + 0x15), 22i8);
    m.w_i8(((fp + 0) + 0x16), 12i8);
    m.w_i8(((fp + 0) + 0x17), 23i8);
    m.w_i8(((fp + 0) + 0x18), (-1i8));
    's0: {
        let __entry: usize =
            match (m.r_u8(this.wrapping_add(2 /* classRESULT_TASK::mRno2 */)) as i32) {
                0i32 => 0,
                1i32 => 1,
                _ => 2,
            };
        if __entry <= 0 {
            {
                let _ = m.call(0x229d00, &[], &[]);
            };
            m.w_u8(this.wrapping_add(2 /* classRESULT_TASK::mRno2 */), 1u8);
            let _ = {
                let __t1: u32 = 0x503b40u32;
                let __t2: u16 = 30u16;
                let __t3: u32 = 0u32;
                let __t4: u32 = 0u32;
                let __t5: u8 = 255u8;
                let __t6: u32 = 0xfffffdu32;
                (m.call(
                    0x21e780,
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
        }
        if __entry <= 1 {
            if ({
                let __t7: u32 = 0x503b40u32;
                (m.call(0x21e8e0, &[rt::sx(__t7)], &[]).0 as u32)
            } != 0)
            {
                break 's0;
            }
            m.w_u8(this /* classRESULT_TASK::mRno0 */, 2u8);
            m.w_u8(this.wrapping_add(1 /* classRESULT_TASK::mRno1 */), 0u8);
            m.w_u8(this.wrapping_add(2 /* classRESULT_TASK::mRno2 */), 0u8);
            m.w_u8(this.wrapping_add(3 /* classRESULT_TASK::mRno3 */), 0u8);
            m.w_i16(this.wrapping_add(0xa /* classRESULT_TASK::mTimer */), 0i16);
            if ((m.r_u8(0x4be318u32) as i32) == 6i32) {
                m.w_u8(0x4be2f8u32, 9u8);
                break 's0;
            }
            m.w_i32(0x4ea184u32, 0i32);
            m.w_i32(0x4ea170u32, 0i32);
            m.w_i32(0x4ea184u32.wrapping_add(4), 0i32);
            m.w_i32(0x4ea170u32.wrapping_add(4), 0i32);
            m.w_i32(0x4ea184u32.wrapping_add(8), 0i32);
            m.w_i32(0x4ea170u32.wrapping_add(8), 0i32);
            m.w_i32(0x4ea184u32.wrapping_add(0xc), 0i32);
            m.w_i32(0x4ea170u32.wrapping_add(0xc), 0i32);
            m.w_i32(0x4ea184u32.wrapping_add(0x10), 0i32);
            m.w_i32(0x4ea170u32.wrapping_add(0x10), 0i32);
            if ((m.r_u8(0x4be318u32) as i32) == 6i32) {
                m.w_u8(0x4be2f8u32, 9u8);
                break 's0;
            }
            if !((m.r_u32(this.wrapping_add(0xc8 /* classRESULT_TASK::mFlag */)) & 32u32) != 0) {
                cnt = 0i32;
                'l1: loop {
                    m.step();
                    'c1: {
                        if ((m.r_i8(0x4be2ffu32) as i32)
                            == (m.r_i8((fp + 0).wrapping_add(
                                ({
                                    let __t8: i32 = cnt;
                                    cnt = cnt.wrapping_add(1i32);
                                    __t8
                                } as u32),
                            )) as i32))
                        {
                            m.w_u8(0x4be2f8u32, 7u8);
                            {
                                let __a = 0x4be300u32;
                                let __v = m.r_i8((fp + 0).wrapping_add((cnt as u32)));
                                m.w_i8(__a, __v);
                            }
                            break 'l1;
                        }
                    }
                    if !((m.r_i8((fp + 0).wrapping_add(
                        ({
                            cnt = cnt.wrapping_add(1i32);
                            let __t9: i32 = cnt;
                            __t9
                        } as u32),
                    )) as i32)
                        >= 0i32)
                    {
                        break;
                    }
                }
                if ((m.r_i8((fp + 0).wrapping_add((cnt as u32))) as i32) < 0i32) {
                    m.w_u8(0x4be2f8u32, 3u8);
                }
            } else {
                m.w_u8(0x4be2f8u32, 10u8);
            }
            break 's0;
        }
    }
    {
        let __t10: u32 = this;
        {
            let _ = m.call(0x3db180, &[rt::sx(__t10)], &[]);
        }
    };
    m.leave(fp);
}

pub(super) fn run_3dcef0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        chain_to_game_3dcef0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classRESULT_TASK::move_main` at `0x3dd0e0` (628 bytes), from `c_result_task/3dd0e0_move_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_main_3dd0e0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_main_3dd0e0_body(&mut m, this)
}

fn move_main_3dd0e0_body(m: &mut Mem<'_>, this: u32) {
    let mut trg: u32 = 0u32;
    trg = m.r_u32(0x4bd318u32);
    's0: {
        match (m.r_u8(this.wrapping_add(2 /* classRESULT_TASK::mRno2 */)) as i32) {
            0i32 => {
                's1: {
                    match (m.r_u8(this.wrapping_add(3 /* classRESULT_TASK::mRno3 */)) as i32) {
                        0i32 => {
                            {
                                let __t1: u32 = 0x7000400u32;
                                let __t2: u32 = (this as u32);
                                let __t3: u32 = 0x0u32;
                                let __t4: u32 = 0u32;
                                let __t5: i8 = 0i8;
                                let __t6: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x22ba60,
                                        &[
                                            rt::sx(__t1),
                                            rt::sx(__t2),
                                            rt::sx(__t3),
                                            rt::sx(__t4),
                                            __t5 as i64 as u64,
                                            __t6 as u64,
                                        ],
                                        &[],
                                    );
                                }
                            };
                            if !((m.r_u32(this.wrapping_add(0xc8 /* classRESULT_TASK::mc8 */))
                                & 0x100u32)
                                != 0)
                            {
                                {
                                    let __t7: u32 = 0x555680u32;
                                    let __t8: u8 = 1u8;
                                    let __t9: u8 = 0u8;
                                    let __t10: u16 = 0x105u16;
                                    let __t11: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                                    let __t12: u16 = 0xfff0u16;
                                    let __t13: u32 = 0x0u32;
                                    {
                                        let _ = m.call(
                                            0x2f7920,
                                            &[
                                                rt::sx(__t7),
                                                __t8 as u64,
                                                __t9 as u64,
                                                __t10 as u64,
                                                __t12 as u64,
                                                rt::sx(__t13),
                                            ],
                                            &[__t11],
                                        );
                                    }
                                };
                            }
                            {
                                let __t14 = this.wrapping_add(3 /* classRESULT_TASK::mRno3 */);
                                {
                                    let __a = __t14;
                                    let __v = ((m.r_u8(__t14) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                        }
                        1i32 => {
                            if !({
                                let __t15: u32 = 0x503b40u32;
                                (m.call(0x21e8e0, &[rt::sx(__t15)], &[]).0 as u32)
                            } != 0)
                            {
                                {
                                    let __t16 =
                                        this.wrapping_add(2 /* classRESULT_TASK::mRno2 */);
                                    {
                                        let __a = __t16;
                                        let __v = ((m.r_u8(__t16) as i32).wrapping_add(1i32) as u8);
                                        m.w_u8(__a, __v);
                                    }
                                }
                                m.w_u8(this.wrapping_add(3 /* classRESULT_TASK::mRno3 */), 0u8);
                            }
                        }
                        _ => {}
                    }
                }
            }
            1i32 => {
                {
                    let __t17: u32 = this;
                    {
                        let _ = m.call(0x3dccb0, &[rt::sx(__t17)], &[]);
                    }
                };
            }
            2i32 => {
                {
                    let __t18: u32 = this;
                    {
                        let _ = m.call(0x3dcaa0, &[rt::sx(__t18)], &[]);
                    }
                };
            }
            3i32 => {
                {
                    let __t19: u32 = this;
                    {
                        let _ = m.call(0x3dc9e0, &[rt::sx(__t19)], &[]);
                    }
                };
            }
            4i32 => {
                {
                    let __t20: u32 = this;
                    {
                        let _ = m.call(0x3dc570, &[rt::sx(__t20)], &[]);
                    }
                };
            }
            5i32 => {
                {
                    let __t21: u32 = this;
                    {
                        let _ = m.call(0x3dc440, &[rt::sx(__t21)], &[]);
                    }
                };
            }
            6i32 => {
                {
                    let __t22: u32 = this;
                    {
                        let _ = m.call(0x3dc140, &[rt::sx(__t22)], &[]);
                    }
                };
            }
            7i32 => {
                {
                    let __t23: u32 = this;
                    {
                        let _ = m.call(0x3dbdb0, &[rt::sx(__t23)], &[]);
                    }
                };
            }
            8i32 => {
                {
                    let __t24: u32 = this;
                    {
                        let _ = m.call(0x3dbae0, &[rt::sx(__t24)], &[]);
                    }
                };
            }
            9i32 => {
                's1: {
                    match (m.r_u8(this.wrapping_add(3 /* classRESULT_TASK::mRno3 */)) as i32) {
                        0i32 => {
                            {
                                let __t25: u32 = 0x4f0830u32;
                                let __t26: i16 =
                                    ((m.r_u8(0x4be2feu32) as i32).wrapping_add(11i32) as i16);
                                let __t27: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                    7i32
                                } else {
                                    6i32
                                }) as u8);
                                let __t28: u32 = (((if ((m.r_u8(0x551404u32) as i32) != 1i32) {
                                    153i32
                                } else {
                                    136i32
                                }) | 0xc00i32)
                                    as u32);
                                {
                                    let _ = m.call(
                                        0x218760,
                                        &[
                                            rt::sx(__t25),
                                            __t26 as i64 as u64,
                                            __t27 as u64,
                                            rt::sx(__t28),
                                        ],
                                        &[],
                                    );
                                }
                            };
                            {
                                let __t29 = this.wrapping_add(3 /* classRESULT_TASK::mRno3 */);
                                {
                                    let __a = __t29;
                                    let __v = ((m.r_u8(__t29) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                        }
                        1i32 => {
                            if ((m.r_i16(0x4f5742u32) as i32) == 0i32) {
                                m.w_u8(this.wrapping_add(1 /* classRESULT_TASK::mStep */), 2u8);
                                m.w_u8(this.wrapping_add(2 /* classRESULT_TASK::mRno2 */), 0u8);
                                m.w_u8(this.wrapping_add(3 /* classRESULT_TASK::mRno3 */), 0u8);
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    if !((m.r_u32(0x4ea170u32) & 0x800000u32) != 0) {
        if (!(m.r_u8(this.wrapping_add(0x12f /* classRESULT_TASK::m12f */)) != 0)
            && ((trg & 1u32) != 0))
        {
            m.w_u8(this.wrapping_add(0x12f /* classRESULT_TASK::m12f */), 1u8);
            {
                let __t30: u32 = this;
                {
                    let _ = m.call(0x3db9c0, &[rt::sx(__t30)], &[]);
                }
            };
        }
        {
            let __t31: u32 = this;
            {
                let _ = m.call(0x3db6c0, &[rt::sx(__t31)], &[]);
            }
        };
    }
    {
        let __t32: u32 = this;
        {
            let _ = m.call(0x3db180, &[rt::sx(__t32)], &[]);
        }
    };
}

pub(super) fn run_3dd0e0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_main_3dd0e0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classRESULT_TASK::task_exit` at `0x3dd5d0` (544 bytes), from `c_result_task/3dd5d0_task_exit.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_exit_3dd5d0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_exit_3dd5d0_body(&mut m, this)
}

fn task_exit_3dd5d0_body(m: &mut Mem<'_>, this: u32) {
    let mut i: i32 = 0i32;
    if ((m.r_u32(this.wrapping_add(0xc8 /* classRESULT_TASK::mc8 */)) & 2u32) != 0) {
        {
            let __t1: u32 = 0x551c00u32;
            let __t2: u8 = 16u8;
            let __t3: u8 = 0u8;
            {
                let _ = m.call(0x2f2190, &[rt::sx(__t1), __t2 as u64, __t3 as u64], &[]);
            }
        };
    } else {
        if ((m.r_u32(this.wrapping_add(0xc8 /* classRESULT_TASK::mc8 */)) & 4u32) != 0) {
            {
                let __t4: u32 = 0x551c00u32;
                let __t5: u8 = 0u8;
                let __t6: u8 = 0u8;
                {
                    let _ = m.call(0x2f2190, &[rt::sx(__t4), __t5 as u64, __t6 as u64], &[]);
                }
            };
        }
    }
    {
        let __t7: u32 = 0x551c00u32;
        let __t8: i8 = m.r_i8(0x552668u32);
        let __t9: u8 = 0u8;
        let __t10: i16 = {
            let __a = 0x4af040u32.wrapping_add((m.r_u8(0x4be2feu32) as u32).wrapping_mul(0xa)) /* AREA_TBL::m0 */;
            m.r_i16(__a)
        };
        let __t11: u8 = {
            let __a = (0x4af040u32.wrapping_add((m.r_u8(0x4be2feu32) as u32).wrapping_mul(0xa)))
                .wrapping_add(2 /* AREA_TBL::m2 */);
            m.r_u8(__a)
        };
        let __t12: u8 = {
            let __a = (0x4af040u32.wrapping_add((m.r_u8(0x4be2feu32) as u32).wrapping_mul(0xa)))
                .wrapping_add(3 /* AREA_TBL::m3 */);
            m.r_u8(__a)
        };
        {
            let _ = m.call(
                0x2f1db0,
                &[
                    rt::sx(__t7),
                    __t8 as i64 as u64,
                    __t9 as u64,
                    __t10 as i64 as u64,
                    __t11 as u64,
                    __t12 as u64,
                ],
                &[],
            );
        }
    };
    m.w_u8(this /* classRESULT_TASK::mMode */, 0u8);
    m.w_u8(this.wrapping_add(1 /* classRESULT_TASK::mStep */), 0u8);
    m.w_u8(this.wrapping_add(2 /* classRESULT_TASK::mRno2 */), 0u8);
    m.w_u8(this.wrapping_add(3 /* classRESULT_TASK::mRno3 */), 0u8);
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 5i32) {
            break;
        }
        m.w_u32(0x4ea184u32.wrapping_add((i as u32).wrapping_mul(4)), 0u32);
        m.w_u32(0x4ea170u32.wrapping_add((i as u32).wrapping_mul(4)), 0u32);
        i = i.wrapping_add(1i32);
    }
    if (m.r_u32(this.wrapping_add(0x10 /* classRESULT_TASK::m10 */)) != 0) {
        {
            let __t13: u32 = 0x4bd6c0u32;
            let __t14: u32 = m.r_u32(this.wrapping_add(0x10 /* classRESULT_TASK::m10 */));
            {
                let _ = m.call(0x12c5c0, &[rt::sx(__t13), rt::sx(__t14)], &[]);
            }
        };
    }
    if (((m.r_u8(0x4be318u32) as i32) != 0i32) && ((m.r_u8(0x4be318u32) as i32) != 6i32)) {
        {
            let __t15: u32 = 0x4bd720u32;
            let __t16: u32 = 0x3fc430u32;
            {
                let _ = m.call(0x12e1d0, &[rt::sx(__t15), rt::sx(__t16)], &[]);
            }
        };
    } else {
        's0: {
            match (m.r_u8(0x4be2f8u32) as i32) {
                9i32 => {
                    {
                        let __t17: u32 = 0x4bd720u32;
                        let __t18: u32 = 0x3f7220u32;
                        {
                            let _ = m.call(0x12e1d0, &[rt::sx(__t17), rt::sx(__t18)], &[]);
                        }
                    };
                }
                10i32 => {
                    {
                        let __t19: u32 = 0x4bd720u32;
                        let __t20: u32 = 0x30e3b0u32;
                        {
                            let _ = m.call(0x12e1d0, &[rt::sx(__t19), rt::sx(__t20)], &[]);
                        }
                    };
                }
                7i32 => {
                    {
                        let __t21: u32 = 0x4bd720u32;
                        let __t22: u32 = 0x348bd0u32;
                        {
                            let _ = m.call(0x12e1d0, &[rt::sx(__t21), rt::sx(__t22)], &[]);
                        }
                    };
                }
                3i32 => {
                    {
                        let __t23: u32 = 0x4bd720u32;
                        let __t24: u32 = 0x144150u32;
                        {
                            let _ = m.call(0x12e1d0, &[rt::sx(__t23), rt::sx(__t24)], &[]);
                        }
                    };
                }
                _ => {}
            }
        }
    }
}

pub(super) fn run_3dd5d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_exit_3dd5d0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classRESULT_TASK::task_init` at `0x3dd7f0` (660 bytes), from `c_result_task/3dd7f0_task_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_init_3dd7f0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_init_3dd7f0_body(&mut m, this)
}

fn task_init_3dd7f0_body(m: &mut Mem<'_>, this: u32) {
    let mut i: i32 = 0i32;
    let mut cnt: i32 = 0i32;
    {
        let __t1: u32 = this;
        let __t2: u32 = this.wrapping_add(0x134);
        {
            let _ = m.call(0x1d72c0, &[rt::sx(__t1), rt::sx(__t2)], &[]);
        }
    };
    {
        let __t3: u8 = 1u8;
        {
            let _ = m.call(0x229d50, &[__t3 as u64], &[]);
        }
    };
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 3i32) {
            break;
        }
        m.w_u8(
            ((this.wrapping_add(off!(classRESULT_TASK, mPaper)))
                .wrapping_add((i as u32).wrapping_mul(0x34)))
            .wrapping_add(off!(classPAPER, mNo)),
            255u8,
        );
        m.w_u8(
            ((this.wrapping_add(off!(classRESULT_TASK, mPaper)))
                .wrapping_add((i as u32).wrapping_mul(0x34)))
            .wrapping_add(off!(classPAPER, mZ_no)),
            255u8,
        );
        m.w_u8(
            ((this.wrapping_add(off!(classRESULT_TASK, mPaper)))
                .wrapping_add((i as u32).wrapping_mul(0x34)))
            .wrapping_add(off!(classPAPER, mRno)),
            255u8,
        );
        i = i.wrapping_add(1i32);
    }
    m.w_u8(this.wrapping_add(off!(classRESULT_TASK, mPaper_no)), 255u8);
    {
        let __a = 0x4be200u32.wrapping_add(0xff /* classGLOBAL::m2ff */);
        let __v = {
            let __a = 0x4af1d0u32.wrapping_add(
                (m.r_u8(0x4be200u32.wrapping_add(0xfe /* classGLOBAL::m2fe */)) as u32),
            );
            m.r_u8(__a)
        };
        m.w_u8(__a, __v);
    }
    if ((m.r_u8(0x4be200u32.wrapping_add(0x118 /* classGLOBAL::m318 */)) as i32) == 6i32) {
        m.w_u32(this.wrapping_add(off!(classRESULT_TASK, mReturn)), 0u32);
    } else {
        {
            let __a = this.wrapping_add(off!(classRESULT_TASK, mReturn));
            let __v = ({
                let __a = 0x4af048u32.wrapping_add(
                    (m.r_u8(0x4be200u32.wrapping_add(0xfe /* classGLOBAL::m2fe */)) as u32)
                        .wrapping_mul(0xa),
                );
                m.r_u16(__a)
            } as u32);
            m.w_u32(__a, __v);
        }
    }
    if ((m.r_u8(0x4be200u32.wrapping_add(0xfe /* classGLOBAL::m2fe */)) as i32) >= 34i32) {
        cnt = 0i32;
        m.w_u8(this.wrapping_add(off!(classRESULT_TASK, mPage_num)), 1u8);
    } else {
        m.w_u8(this.wrapping_add(off!(classRESULT_TASK, mPage_num)), 0u8);
        i = 0i32;
        cnt = 1i32;
        'l0: loop {
            m.step();
            if !(i < 0x100i32) {
                break;
            }
            if (m.r_u8(
                (0x55fd00u32.wrapping_add(0x730 /* classSALVO_CHECK::m730 */))
                    .wrapping_add((i as u32)),
            ) != 0)
            {
                if ({
                    cnt = cnt.wrapping_sub(1i32);
                    let __t4: i32 = cnt;
                    __t4
                } == 0i32)
                {
                    {
                        let __a = (this.wrapping_add(off!(classRESULT_TASK, mPage_idx)))
                            .wrapping_add(
                                (m.r_u8(this.wrapping_add(off!(classRESULT_TASK, mPage_num)))
                                    as u32)
                                    .wrapping_mul(2),
                            );
                        let __v = (i as u16);
                        m.w_u16(__a, __v);
                    }
                    {
                        let __t5 = this.wrapping_add(off!(classRESULT_TASK, mPage_num));
                        {
                            let __a = __t5;
                            let __v = ((m.r_u8(__t5) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    cnt = 6i32;
                }
            }
            i = i.wrapping_add(1i32);
        }
    }
    if ((m.r_u8(this.wrapping_add(off!(classRESULT_TASK, mPage_num))) as i32) == 0i32) {
        {
            let __a = (this.wrapping_add(off!(classRESULT_TASK, mPage_idx))).wrapping_add(
                (m.r_u8(this.wrapping_add(off!(classRESULT_TASK, mPage_num))) as u32)
                    .wrapping_mul(2),
            );
            let __v = 0u16;
            m.w_u16(__a, __v);
        }
        {
            let __t6 = this.wrapping_add(off!(classRESULT_TASK, mPage_num));
            {
                let __a = __t6;
                let __v = ((m.r_u8(__t6) as i32).wrapping_add(1i32) as u8);
                m.w_u8(__a, __v);
            }
        }
        cnt = 6i32;
    }
    if (cnt == 1i32) {
        {
            let __a = (this.wrapping_add(off!(classRESULT_TASK, mPage_idx))).wrapping_add(
                (m.r_u8(this.wrapping_add(off!(classRESULT_TASK, mPage_num))) as u32)
                    .wrapping_mul(2),
            );
            let __v = 0xffffu16;
            m.w_u16(__a, __v);
        }
        {
            let __t7 = this.wrapping_add(off!(classRESULT_TASK, mPage_num));
            {
                let __a = __t7;
                let __v = ((m.r_u8(__t7) as i32).wrapping_add(1i32) as u8);
                m.w_u8(__a, __v);
            }
        }
    }
    m.w_u8(this.wrapping_add(off!(classRESULT_TASK, mTrans)), 1u8);
    m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno0)), 1u8);
    m.w_u8(0x4ea14bu32, 0u8);
    let _ = {
        let __t8: u32 = 0x4f0830u32;
        let __t9: u8 = 1u8;
        let __t10: u32 = 3u32;
        (m.call(0x219580, &[rt::sx(__t8), __t9 as u64, rt::sx(__t10)], &[])
            .0 as i32)
    };
    {
        let __t11: u32 = 0x547280u32;
        {
            let _ = m.call(0x2e6390, &[rt::sx(__t11)], &[]);
        }
    };
    {
        let __t12: u32 = 0x568840u32;
        {
            let _ = m.call(0x3e55a0, &[rt::sx(__t12)], &[]);
        }
    };
    {
        let __t13: u32 = 0x4bf9c0u32;
        let __t14: u8 = 1u8;
        {
            let _ = m.call(0x13c830, &[rt::sx(__t13), __t14 as u64], &[]);
        }
    };
    {
        let __a = this.wrapping_add(off!(classRESULT_TASK, mpAnm_spr));
        let __v = {
            let __t15: u32 = 0x4bd6c0u32;
            let __t16: u32 = 0xfacu32;
            let __t17: i32 = 16i32;
            (m.call(
                0x12c6c0,
                &[rt::sx(__t15), rt::sx(__t16), __t17 as i64 as u64],
                &[],
            )
            .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    {
        let __t18: u32 = 0x4ecd50u32;
        let __t19: u8 = 3u8;
        {
            let _ = m.call(0x12feb0, &[rt::sx(__t18), __t19 as u64], &[]);
        }
    };
    {
        let __t20: u32 = 0x4ecd50u32;
        let __t21: u8 = 3u8;
        {
            let _ = m.call(0x12ffa0, &[rt::sx(__t20), __t21 as u64], &[]);
        }
    };
    let _ = {
        let __t22: u32 = m.r_u32(this.wrapping_add(off!(classRESULT_TASK, mpAnm_spr)));
        (m.call(0x335ac0, &[rt::sx(__t22)], &[]).0 as i32)
    };
    {
        let __t23: u32 = 0x4bf9c0u32;
        let __t24: u8 = 7u8;
        let __t25: u8 = 0u8;
        {
            let _ = m.call(0x13c030, &[rt::sx(__t23), __t24 as u64, __t25 as u64], &[]);
        }
    };
    {
        let __a = this.wrapping_add(off!(classRESULT_TASK, mphImg_tex));
        let __v = {
            let __t26: u32 = 0x4ecd50u32;
            let __t27: u8 = 3u8;
            let __t28: u32 = 0x8010u32;
            (m.call(0x12f0a0, &[rt::sx(__t26), __t27 as u64, rt::sx(__t28)], &[])
                .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    if ((m.r_u8(0x4be200u32.wrapping_add(0x119 /* classGLOBAL::m319 */)) != 0)
        && ({
            let __t29: u32 = this;
            (m.call(0x3daec0, &[rt::sx(__t29)], &[]).0 as u32)
        } != 0))
    {
        m.w_u32(
            this.wrapping_add(off!(classRESULT_TASK, mHiscore_flag)),
            1u32,
        );
    }
    let _ = {
        let __t30: u32 = 0x503b40u32;
        let __t31: u16 = 60u16;
        let __t32: u32 = 0u32;
        let __t33: u32 = 0u32;
        let __t34: u8 = 255u8;
        let __t35: u32 = 0xfffffdu32;
        (m.call(
            0x21e680,
            &[
                rt::sx(__t30),
                __t31 as u64,
                rt::sx(__t32),
                rt::sx(__t33),
                __t34 as u64,
                rt::sx(__t35),
            ],
            &[],
        )
        .0 as i32)
    };
}

pub(super) fn run_3dd7f0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_init_3dd7f0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classPAPER, mNo) == 0x2d);
    assert!(core::mem::offset_of!(sor_types::classPAPER, mRno) == 0x2c);
    assert!(core::mem::offset_of!(sor_types::classPAPER, mZ_no) == 0x2e);
    assert!(core::mem::offset_of!(sor_types::classRESULT_TASK, mHiscore_flag) == 0xcc);
    assert!(core::mem::offset_of!(sor_types::classRESULT_TASK, mPage_idx) == 0xd2);
    assert!(core::mem::offset_of!(sor_types::classRESULT_TASK, mPage_num) == 0x129);
    assert!(core::mem::offset_of!(sor_types::classRESULT_TASK, mPaper) == 0x14);
    assert!(core::mem::offset_of!(sor_types::classRESULT_TASK, mPaper_no) == 0x12a);
    assert!(core::mem::offset_of!(sor_types::classRESULT_TASK, mReturn) == 0xc8);
    assert!(core::mem::offset_of!(sor_types::classRESULT_TASK, mTrans) == 0x12e);
    assert!(core::mem::offset_of!(sor_types::classRESULT_TASK, mpAnm_spr) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classRESULT_TASK, mphImg_tex) == 0xc);
    assert!(core::mem::offset_of!(sor_types::classTASK_MODULE, mRno0) == 0x0);
};

/// `Result_task_main` at `0x3dda90` (256 bytes), from `c_result_task/3dda90_Result_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn result_task_main_3dda90(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    result_task_main_3dda90_body(&mut m)
}

fn result_task_main_3dda90_body(m: &mut Mem<'_>) {
    m.w_u8(0x5676e0u32 /* classRESULT_TASK::mRno0 */, 0u8);
    m.w_u8(
        0x5676e0u32.wrapping_add(1 /* classRESULT_TASK::mRno1 */),
        0u8,
    );
    m.w_u8(
        0x5676e0u32.wrapping_add(2 /* classRESULT_TASK::mRno2 */),
        0u8,
    );
    m.w_u8(
        0x5676e0u32.wrapping_add(3 /* classRESULT_TASK::mRno3 */),
        0u8,
    );
    'l0: loop {
        m.step();
        's1: {
            match (m.r_u8(0x5676e0u32 /* classRESULT_TASK::mRno0 */) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x5676e0u32;
                        {
                            let _ = m.call(0x3dd7f0, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    's2: {
                        let __entry: usize = match (m
                            .r_u8(0x5676e0u32.wrapping_add(1 /* classRESULT_TASK::mRno1 */))
                            as i32)
                        {
                            0i32 => 0,
                            1i32 => 1,
                            2i32 => 2,
                            _ => 3,
                        };
                        if __entry <= 0 {
                            {
                                let __t2: u32 = 0x5676e0u32;
                                {
                                    let _ = m.call(0x3dd360, &[rt::sx(__t2)], &[]);
                                }
                            };
                        }
                        if __entry <= 1 {
                            {
                                let __t3: u32 = 0x5676e0u32;
                                {
                                    let _ = m.call(0x3dd0e0, &[rt::sx(__t3)], &[]);
                                }
                            };
                            break 's2;
                        }
                        if __entry <= 2 {
                            {
                                let __t4: u32 = 0x5676e0u32;
                                {
                                    let _ = m.call(0x3dcef0, &[rt::sx(__t4)], &[]);
                                }
                            };
                            break 's2;
                        }
                    }
                }
                _ => {
                    {
                        let __t5: u32 = 0x5676e0u32;
                        {
                            let _ = m.call(0x3dd5d0, &[rt::sx(__t5)], &[]);
                        }
                    };
                }
            }
        }
        {
            let __t6: u32 = 0x4bd720u32;
            let __t7: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t6), __t7 as u64], &[]);
            }
        };
    }
}

pub(super) fn run_3dda90(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        result_task_main_3dda90_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `result_task_main_3dda90_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_3dda90_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_3dda90_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_3dda90_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
's1: {
            match (m.r_u8(0x5676e0u32 /* classRESULT_TASK::mRno0 */) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x5676e0u32;
                        {
                            let _ = m.call(0x3dd7f0, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    's2: {
                        let __entry: usize = match (m
                            .r_u8(0x5676e0u32.wrapping_add(1 /* classRESULT_TASK::mRno1 */))
                            as i32)
                        {
                            0i32 => 0,
                            1i32 => 1,
                            2i32 => 2,
                            _ => 3,
                        };
                        if __entry <= 0 {
                            {
                                let __t2: u32 = 0x5676e0u32;
                                {
                                    let _ = m.call(0x3dd360, &[rt::sx(__t2)], &[]);
                                }
                            };
                        }
                        if __entry <= 1 {
                            {
                                let __t3: u32 = 0x5676e0u32;
                                {
                                    let _ = m.call(0x3dd0e0, &[rt::sx(__t3)], &[]);
                                }
                            };
                            break 's2;
                        }
                        if __entry <= 2 {
                            {
                                let __t4: u32 = 0x5676e0u32;
                                {
                                    let _ = m.call(0x3dcef0, &[rt::sx(__t4)], &[]);
                                }
                            };
                            break 's2;
                        }
                    }
                }
                _ => {
                    {
                        let __t5: u32 = 0x5676e0u32;
                        {
                            let _ = m.call(0x3dd5d0, &[rt::sx(__t5)], &[]);
                        }
                    };
                }
            }
        }
{
            let __t6: u32 = 0x4bd720u32;
            let __t7: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t6), __t7 as u64], &[]);
            }
        };
}
}
}
// ---- end of resume variants ----
