//! Draft translations of `c_complete_demo_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classCOMPLETE_DEMO_TASK::chain_to_game` at `0x310fe0` (440 bytes), from `c_complete_demo_task/310fe0_chain_to_game.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn chain_to_game_310fe0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    chain_to_game_310fe0_body(&mut m, this)
}

fn chain_to_game_310fe0_body(m: &mut Mem<'_>, this: u32) {
    let fp = m.enter(0x17);
    let mut cnt: i32 = 0i32;
    for __i in 0..23u32 {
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
    m.w_i8(((fp + 0) + 0x14), 12i8);
    m.w_i8(((fp + 0) + 0x15), 23i8);
    m.w_i8(((fp + 0) + 0x16), (-1i8));
    's0: {
        let __entry: usize =
            match (m.r_u8(this.wrapping_add(2 /* classCOMPLETE_DEMO_TASK::mRno2 */)) as i32) {
                0i32 => 0,
                1i32 => 1,
                _ => 2,
            };
        if __entry <= 0 {
            m.w_u8(
                this.wrapping_add(2 /* classCOMPLETE_DEMO_TASK::mRno2 */),
                1u8,
            );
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
            {
                let _ = m.call(0x229d00, &[], &[]);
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
            m.w_u8(this /* classCOMPLETE_DEMO_TASK::mRno0 */, 0u8);
            m.w_u8(
                this.wrapping_add(1 /* classCOMPLETE_DEMO_TASK::mRno1 */),
                0u8,
            );
            m.w_u8(
                this.wrapping_add(2 /* classCOMPLETE_DEMO_TASK::mRno2 */),
                0u8,
            );
            m.w_u8(
                this.wrapping_add(3 /* classCOMPLETE_DEMO_TASK::mRno3 */),
                0u8,
            );
            m.w_i16(
                this.wrapping_add(0xa /* classCOMPLETE_DEMO_TASK::mTimer */),
                0i16,
            );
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
            if ((m.r_i8(0x4be2ffu32) as i32) != 13i32) {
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
                            {
                                let __a = 0x4be300u32;
                                let __v = m.r_i8((fp + 0).wrapping_add((cnt as u32)));
                                m.w_i8(__a, __v);
                            }
                            {
                                let __t9: u32 = 0x4bd720u32;
                                let __t10: u32 = 0x348bd0u32;
                                {
                                    let _ = m.call(0x12e1d0, &[rt::sx(__t9), rt::sx(__t10)], &[]);
                                }
                            };
                        }
                        cnt = cnt.wrapping_add(1i32);
                    }
                    if !((m.r_i8((fp + 0).wrapping_add((cnt as u32))) as i32) >= 0i32) {
                        break;
                    }
                }
                {
                    let __t11: u32 = 0x4bd720u32;
                    let __t12: u32 = 0x144150u32;
                    {
                        let _ = m.call(0x12e1d0, &[rt::sx(__t11), rt::sx(__t12)], &[]);
                    }
                };
            } else {
                {
                    let __t13: u32 = 0x4bd720u32;
                    let __t14: u32 = 0x1405c0u32;
                    {
                        let _ = m.call(0x12e1d0, &[rt::sx(__t13), rt::sx(__t14)], &[]);
                    }
                };
            }
            break 's0;
        }
    }
    m.leave(fp);
}

pub(super) fn run_310fe0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        chain_to_game_310fe0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classCOMPLETE_DEMO_TASK::move_main` at `0x3111a0` (496 bytes), from `c_complete_demo_task/3111a0_move_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_main_3111a0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_main_3111a0_body(&mut m, this)
}

fn move_main_3111a0_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this.wrapping_add(2 /* classCOMPLETE_DEMO_TASK::mRno2 */)) as i32) {
            0i32 => {
                {
                    let __t1 = this.wrapping_add(2 /* classCOMPLETE_DEMO_TASK::mRno2 */);
                    {
                        let __a = __t1;
                        let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
            1i32 => {
                m.w_i16(
                    this.wrapping_add(0xa /* classCOMPLETE_DEMO_TASK::mTimer */),
                    120i16,
                );
                {
                    let __t2 = this.wrapping_add(2 /* classCOMPLETE_DEMO_TASK::mRno2 */);
                    {
                        let __a = __t2;
                        let __v = ((m.r_u8(__t2) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
            }
            2i32 => {
                if (({
                    let __t3 = this.wrapping_add(0xa /* classCOMPLETE_DEMO_TASK::mTimer */);
                    {
                        let __a = __t3;
                        let __v = ((m.r_i16(__t3) as i32).wrapping_sub(1i32) as i16);
                        m.w_i16(__a, __v);
                    }
                    let __t4: i16 = m.r_i16(__t3);
                    __t4
                } as i32)
                    == 0i32)
                {
                    if ((m.r_i8(0x4be2ffu32) as i32) == 13i32) {
                        let _ = {
                            let __t5: u32 = 0x4f0830u32;
                            let __t6: i16 = 0x2e5i16;
                            let __t7: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                3i32
                            } else {
                                0i32
                            }) as u8);
                            let __t8: u32 = 0u32;
                            (m.call(
                                0x218a80,
                                &[rt::sx(__t5), __t6 as i64 as u64, __t7 as u64, rt::sx(__t8)],
                                &[],
                            )
                            .0 as i32)
                        };
                    } else {
                        let _ = {
                            let __t9: u32 = 0x4f0830u32;
                            let __t10: i16 = 0x2e0i16;
                            let __t11: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                                3i32
                            } else {
                                0i32
                            }) as u8);
                            let __t12: u32 = 0u32;
                            (m.call(
                                0x218a80,
                                &[
                                    rt::sx(__t9),
                                    __t10 as i64 as u64,
                                    __t11 as u64,
                                    rt::sx(__t12),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    {
                        let __t13 = this.wrapping_add(2 /* classCOMPLETE_DEMO_TASK::mRno2 */);
                        {
                            let __a = __t13;
                            let __v = ((m.r_u8(__t13) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                }
                if ((m.r_i16(this.wrapping_add(0xa /* classCOMPLETE_DEMO_TASK::mTimer */)) as i32)
                    == 1i32)
                {
                    {
                        let __t14: u32 = 0x7000400u32;
                        let __t15: u32 = (this as u32);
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
                }
            }
            3i32 => {
                's1: {
                    match (m.r_i16(0x4f573eu32) as i32) {
                        1i32 => {
                            {
                                let __t20 =
                                    this.wrapping_add(2 /* classCOMPLETE_DEMO_TASK::mRno2 */);
                                {
                                    let __a = __t20;
                                    let __v = ((m.r_u8(__t20) as i32).wrapping_add(1i32) as u8);
                                    m.w_u8(__a, __v);
                                }
                            }
                        }
                        2i32 => {
                            m.w_u8(
                                this.wrapping_add(1 /* classCOMPLETE_DEMO_TASK::mRno1 */),
                                2u8,
                            );
                            m.w_u8(
                                this.wrapping_add(2 /* classCOMPLETE_DEMO_TASK::mRno2 */),
                                0u8,
                            );
                        }
                        _ => {}
                    }
                }
            }
            4i32 => {
                if ((m.r_i8(0x4be2ffu32) as i32) == 13i32) {
                    m.w_i32(0x4be314u32, 0i32);
                }
                if ({
                    let __t21: u32 = 0x558580u32;
                    let __t22: u8 = 1u8;
                    (m.call(0x342dd0, &[rt::sx(__t21), __t22 as u64], &[]).0 as i32)
                } != 0)
                {
                    m.w_u8(
                        this.wrapping_add(1 /* classCOMPLETE_DEMO_TASK::mRno1 */),
                        2u8,
                    );
                    m.w_u8(
                        this.wrapping_add(2 /* classCOMPLETE_DEMO_TASK::mRno2 */),
                        0u8,
                    );
                }
                return;
            }
            _ => {}
        }
    }
    {
        let __t23: u32 = this;
        {
            let _ = m.call(0x310c40, &[rt::sx(__t23)], &[]);
        }
    };
    let _ = {
        let __t24: u32 = 0x547280u32;
        (m.call(0x2e5460, &[rt::sx(__t24)], &[]).0 as u32)
    };
}

pub(super) fn run_3111a0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_main_3111a0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classCOMPLETE_DEMO_TASK::move_init` at `0x311390` (872 bytes), from `c_complete_demo_task/311390_move_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn move_init_311390(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    move_init_311390_body(&mut m, this)
}

fn move_init_311390_body(m: &mut Mem<'_>, this: u32) {
    let fp = m.enter(0x31);
    let mut cnt: u32 = 0u32;
    let mut admn: u32 = 0u32;
    let mut play_time: i32 = 0i32;
    let mut no: u8 = 0u8;
    let mut no_2: u8 = 0u8;
    let mut n2: u16 = 0u16;
    let mut pd: u32 = 0u32;
    for __i in 0..49u32 {
        m.w_u8((fp + 0) + __i, 0);
    }
    m.w_u8(((fp + 0) + 0), 0u8);
    m.w_u8(((fp + 0) + 1), 1u8);
    m.w_u8(((fp + 0) + 2), 2u8);
    m.w_u8(((fp + 0) + 3), 3u8);
    m.w_u8(((fp + 0) + 4), 4u8);
    m.w_u8(((fp + 0) + 5), 11u8);
    m.w_u8(((fp + 0) + 6), 16u8);
    m.w_u8(((fp + 0) + 7), 20u8);
    m.w_u8(((fp + 0) + 8), 24u8);
    m.w_u8(((fp + 0) + 9), 27u8);
    m.w_u8(((fp + 0) + 0xa), 36u8);
    m.w_u8(((fp + 0) + 0xb), 37u8);
    m.w_u8(((fp + 0) + 0xc), 43u8);
    m.w_u8(((fp + 0) + 0xd), 47u8);
    m.w_u8(((fp + 0) + 0xe), 8u8);
    m.w_u8(((fp + 0) + 0xf), 12u8);
    m.w_u8(((fp + 0) + 0x10), 21u8);
    m.w_u8(((fp + 0) + 0x11), 0u8);
    m.w_u8(((fp + 0) + 0x12), 28u8);
    m.w_u8(((fp + 0) + 0x13), 32u8);
    m.w_u8(((fp + 0) + 0x14), 38u8);
    m.w_u8(((fp + 0) + 0x15), 5u8);
    m.w_u8(((fp + 0) + 0x16), 6u8);
    m.w_u8(((fp + 0) + 0x17), 7u8);
    m.w_u8(((fp + 0) + 0x18), 9u8);
    m.w_u8(((fp + 0) + 0x19), 10u8);
    m.w_u8(((fp + 0) + 0x1a), 13u8);
    m.w_u8(((fp + 0) + 0x1b), 14u8);
    m.w_u8(((fp + 0) + 0x1c), 15u8);
    m.w_u8(((fp + 0) + 0x1d), 17u8);
    m.w_u8(((fp + 0) + 0x1e), 18u8);
    m.w_u8(((fp + 0) + 0x1f), 19u8);
    m.w_u8(((fp + 0) + 0x20), 22u8);
    m.w_u8(((fp + 0) + 0x21), 23u8);
    m.w_u8(((fp + 0) + 0x22), 25u8);
    m.w_u8(((fp + 0) + 0x23), 26u8);
    m.w_u8(((fp + 0) + 0x24), 29u8);
    m.w_u8(((fp + 0) + 0x25), 30u8);
    m.w_u8(((fp + 0) + 0x26), 31u8);
    m.w_u8(((fp + 0) + 0x27), 33u8);
    m.w_u8(((fp + 0) + 0x28), 34u8);
    m.w_u8(((fp + 0) + 0x29), 35u8);
    m.w_u8(((fp + 0) + 0x2a), 39u8);
    m.w_u8(((fp + 0) + 0x2b), 40u8);
    m.w_u8(((fp + 0) + 0x2c), 41u8);
    m.w_u8(((fp + 0) + 0x2d), 42u8);
    m.w_u8(((fp + 0) + 0x2e), 44u8);
    m.w_u8(((fp + 0) + 0x2f), 45u8);
    m.w_u8(((fp + 0) + 0x30), 46u8);
    m.w_u8(
        this.wrapping_add(1 /* classCOMPLETE_DEMO_TASK::mRno1 */),
        1u8,
    );
    m.w_i16(
        this.wrapping_add(0xa /* classCOMPLETE_DEMO_TASK::ma */),
        0i16,
    );
    m.w_i16(this.wrapping_add(8 /* classCOMPLETE_DEMO_TASK::m8 */), 0i16);
    if ((m.r_i8(0x4be2ffu32) as i32) == 13i32) {
        {
            let __t1: u32 = 0x552f60u32;
            let __t2: u32 = 0x551c00u32;
            let __t3: u32 = 0x1360u32;
            {
                let _ = m.call(0x125ba0, &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3)], &[]);
            }
        };
        play_time = m.r_i32(0x4be314u32);
        {
            let __t4: u32 = 0x4c4570u32;
            let __t5: u8 = 0u8;
            {
                let _ = m.call(0x140080, &[rt::sx(__t4), __t5 as u64], &[]);
            }
        };
        m.w_u8(
            0x551c00u32.wrapping_add(0xcc3 /* classSAVEDATA::mClear_flag */),
            1u8,
        );
        if (({
            {
                let __t6 = 0x551c00u32.wrapping_add(0xcc2 /* classSAVEDATA::mClear_cnt */);
                {
                    let __a = __t6;
                    let __v = ((m.r_u8(__t6) as i32).wrapping_add(
                        (((m.r_u8(0x552f60u32.wrapping_add(0xcc2 /* classSAVEDATA::mClear_cnt */))
                            as i32)
                            .wrapping_add(1i32) as u8) as i32),
                    ) as u8);
                    m.w_u8(__a, __v);
                }
            }
            let __t7: u8 = m.r_u8(0x551c00u32.wrapping_add(0xcc2 /* classSAVEDATA::mClear_cnt */));
            __t7
        } as i32)
            >= 100i32)
        {
            m.w_u8(
                0x551c00u32.wrapping_add(0xcc2 /* classSAVEDATA::mClear_cnt */),
                99u8,
            );
        }
        cnt = 0u32;
        'l0: loop {
            m.step();
            if !(cnt < 138u32) {
                break;
            }
            {
                let __t8: u32 = 0x551c00u32;
                let __t9: u32 = cnt;
                let __t12: i32 = {
                    let __t10: u32 = 0x552f60u32;
                    let __t11: u32 = cnt;
                    (m.call(0x2f17c0, &[rt::sx(__t10), rt::sx(__t11)], &[]).0 as i32)
                };
                {
                    let _ = m.call(
                        0x2f1520,
                        &[rt::sx(__t8), rt::sx(__t9), __t12 as i64 as u64],
                        &[],
                    );
                }
            };
            if ({
                let __t13: u32 = 0x552f60u32;
                let __t14: i32 = (cnt as i32);
                move_init_311390__savedata_career_flag_get(m, __t13, __t14)
            } != 0)
            {
                {
                    let __t15: u32 = 0x551c00u32;
                    let __t16: i32 = (cnt as i32);
                    move_init_311390__savedata_career_flag_set(m, __t15, __t16)
                };
            }
            cnt = cnt.wrapping_add(1u32);
        }
        {
            let __t17: u32 = 0x551c00u32;
            let __t18: u32 = 1u32;
            let __t19: i32 = play_time;
            {
                let _ = m.call(
                    0x2f1520,
                    &[rt::sx(__t17), rt::sx(__t18), __t19 as i64 as u64],
                    &[],
                );
            }
        };
        {
            let __t20: u32 = 0x551c00u32;
            let __t21: u32 = 3u32;
            let __t22: i32 = m.r_i32(0x5539c4u32);
            {
                let _ = m.call(
                    0x2f1520,
                    &[rt::sx(__t20), rt::sx(__t21), __t22 as i64 as u64],
                    &[],
                );
            }
        };
        {
            let __t23: u32 = 0x551c00u32;
            let __t24: u32 = 99u32;
            let __t25: i32 = 0i32;
            {
                let _ = m.call(
                    0x2f1630,
                    &[rt::sx(__t23), rt::sx(__t24), __t25 as i64 as u64],
                    &[],
                );
            }
        };
        cnt = 0u32;
        'l0: loop {
            m.step();
            if !(cnt < 4u32) {
                break;
            }
            no = (cnt as u8);
            if (m.r_u32(
                (0x551c00u32/* classSAVEDATA::mMoney */).wrapping_add((no as u32).wrapping_mul(4)),
            ) < 0x1869fu32.wrapping_sub(m.r_u32(
                (0x552f60u32/* classSAVEDATA::mMoney */).wrapping_add((no as u32).wrapping_mul(4)),
            ))) {
                {
                    let __a = (0x551c00u32/* classSAVEDATA::mMoney */)
                        .wrapping_add((no as u32).wrapping_mul(4));
                    let __v = (m.r_u32(
                        (0x551c00u32/* classSAVEDATA::mMoney */)
                            .wrapping_add((no as u32).wrapping_mul(4)),
                    ))
                    .wrapping_add(
                        m.r_u32(
                            (0x552f60u32/* classSAVEDATA::mMoney */)
                                .wrapping_add((no as u32).wrapping_mul(4)),
                        ),
                    );
                    m.w_u32(__a, __v);
                }
            } else {
                m.w_u32(
                    (0x551c00u32/* classSAVEDATA::mMoney */)
                        .wrapping_add((no as u32).wrapping_mul(4)),
                    0x1869fu32,
                );
            }
            cnt = cnt.wrapping_add(1u32);
        }
        {
            let __t26: u32 = 0x552010u32;
            let __t27: i32 = 0i32;
            let __t28: u32 = 0x200u32;
            {
                let _ = m.call(
                    0x125d58,
                    &[rt::sx(__t26), __t27 as i64 as u64, rt::sx(__t28)],
                    &[],
                );
            }
        };
        cnt = 0u32;
        'l0: loop {
            m.step();
            if !(cnt < 0x100u32) {
                break;
            }
            no_2 = (cnt as u8);
            n2 = ((m.r_u16(
                (0x552f60u32.wrapping_add(0x410 /* classSAVEDATA::mNum */))
                    .wrapping_add((no_2 as u32).wrapping_mul(2)), /* SAVE_NUM::num */
            ) >> 0)
                & 0x7fffu16);
            pd = (0x551c00u32.wrapping_add(0x410 /* classSAVEDATA::mNum */))
                .wrapping_add((no_2 as u32).wrapping_mul(2));
            if ((((m.r_u16(pd /* SAVE_NUM::num */) >> 0) & 0x7fffu16) as i32)
                < 0x270fi32.wrapping_sub((n2 as i32)))
            {
                {
                    let __t29 = pd /* SAVE_NUM::num */;
                    {
                        let __a = __t29;
                        let __v = (((((m.r_u16(__t29) >> 0) & 0x7fffu16) as i32)
                            .wrapping_add((n2 as i32)) as u16)
                            as u16);
                        let __o = m.r_u16(__a);
                        m.w_u16(__a, (__o & !(0x7fffu16 << 0)) | ((__v & 0x7fffu16) << 0));
                    }
                }
            } else {
                {
                    let __a = pd /* SAVE_NUM::num */;
                    let __v = (0x270fu16 as u16);
                    let __o = m.r_u16(__a);
                    m.w_u16(__a, (__o & !(0x7fffu16 << 0)) | ((__v & 0x7fffu16) << 0));
                }
            }
            if (((m.r_u16(
                (0x552f60u32.wrapping_add(0x410 /* classSAVEDATA::mNum */))
                    .wrapping_add((no_2 as u32).wrapping_mul(2)), /* SAVE_NUM::flag */
            ) >> 15)
                & 0x1u16)
                != 0)
            {
                {
                    let __a = (0x551c00u32.wrapping_add(0x410 /* classSAVEDATA::mNum */)).wrapping_add((no_2 as u32).wrapping_mul(2)) /* SAVE_NUM::flag */;
                    let __v = (1u16 as u16);
                    let __o = m.r_u16(__a);
                    m.w_u16(__a, (__o & !(0x1u16 << 15)) | ((__v & 0x1u16) << 15));
                }
            }
            cnt = cnt.wrapping_add(1u32);
        }
        admn = 0u32;
        'l0: loop {
            m.step();
            if !(admn < 4u32) {
                break;
            }
            cnt = 146u32;
            'l1: loop {
                m.step();
                if !(cnt <= 175u32) {
                    break;
                }
                {
                    let __t30: u32 = 0x551c00u32;
                    let __t31: u8 = (admn as u8);
                    let __t32: u32 = cnt;
                    let __t36: u8 = {
                        let __t33: u32 = 0x552f60u32;
                        let __t34: u8 = (admn as u8);
                        let __t35: u32 = cnt;
                        (m.call(0x219f30, &[rt::sx(__t33), __t34 as u64, rt::sx(__t35)], &[])
                            .0 as u8)
                    };
                    {
                        let _ = m.call(
                            0x219e30,
                            &[rt::sx(__t30), __t31 as u64, rt::sx(__t32), __t36 as u64],
                            &[],
                        );
                    }
                };
                cnt = cnt.wrapping_add(1u32);
            }
            admn = admn.wrapping_add(1u32);
        }
    }
    m.w_u8(0x4be30au32, 0u8);
    {
        let __a = 0x4be308u32;
        let __v = (m.r_u16(0x4be2eau32) as i16);
        m.w_i16(__a, __v);
    }
    {
        let __a = 0x4be30bu32;
        let __v = {
            let __a = (fp + 0).wrapping_add((m.r_i8(0x4be2ffu32) as u32));
            m.r_u8(__a)
        };
        m.w_u8(__a, __v);
    }
    {
        let __t37: u32 = 0x551c00u32;
        {
            let _ = m.call(0x2f1a90, &[rt::sx(__t37)], &[]);
        }
    };
    m.leave(fp);
}

fn move_init_311390__savedata_career_flag_set(m: &mut Mem<'_>, this: u32, mut no: i32) {
    {
        let __a = (this.wrapping_add(0x1134 /* classSAVEDATA::mCareer */)).wrapping_add((no as u32).wrapping_mul(4)) /* SAVE_CAREER::flag */;
        let __v = (1u32 as u32);
        let __o = m.r_u32(__a);
        m.w_u32(__a, (__o & !(0x1u32 << 31)) | ((__v & 0x1u32) << 31));
    }
}

fn move_init_311390__savedata_career_flag_get(m: &mut Mem<'_>, this: u32, mut no: i32) -> i32 {
    return (((m.r_u32(
        (this.wrapping_add(0x1134 /* classSAVEDATA::mCareer */))
            .wrapping_add((no as u32).wrapping_mul(4)), /* SAVE_CAREER::flag */
    ) >> 31)
        & 0x1u32) as i32);
}

pub(super) fn run_311390(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        move_init_311390_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classCOMPLETE_DEMO_TASK::task_init` at `0x311700` (464 bytes), from `c_complete_demo_task/311700_task_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_init_311700(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_init_311700_body(&mut m, this)
}

fn task_init_311700_body(m: &mut Mem<'_>, this: u32) {
    {
        let __t1: u32 = 0x547280u32;
        {
            let _ = m.call(0x2e6390, &[rt::sx(__t1)], &[]);
        }
    };
    {
        let __t2: u32 = this;
        let __t3: u32 = this.wrapping_add(0xfc4 /* classCOMPLETE_DEMO_TASK::mEnd */);
        {
            let _ = m.call(0x1d72c0, &[rt::sx(__t2), rt::sx(__t3)], &[]);
        }
    };
    m.w_u8(0x4ea14bu32, 0u8);
    m.w_u8(this /* classCOMPLETE_DEMO_TASK::mRno0 */, 1u8);
    {
        let __t4: u32 = 0x4f0830u32;
        let __t5: u8 = 1u8;
        let __t6: u32 = 3u32;
        {
            let _ = m.call(0x219580, &[rt::sx(__t4), __t5 as u64, rt::sx(__t6)], &[]);
        }
    };
    {
        let __t7: u32 = this.wrapping_add(0x10 /* classCOMPLETE_DEMO_TASK::mSpr */);
        {
            let _ = m.call(0x335ac0, &[rt::sx(__t7)], &[]);
        }
    };
    {
        let __t8: u32 = 0x4bf9c0u32;
        let __t9: u8 = 1u8;
        {
            let _ = m.call(0x13c830, &[rt::sx(__t8), __t9 as u64], &[]);
        }
    };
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
        let __t14: u32 = 0x4bf9c0u32;
        let __t15: u8 = 2u8;
        let __t16: u8 = m.r_u8(0x4be2ffu32);
        {
            let _ = m.call(0x13c030, &[rt::sx(__t14), __t15 as u64, __t16 as u64], &[]);
        }
    };
    {
        let __a = this.wrapping_add(0xc /* classCOMPLETE_DEMO_TASK::mpTex */);
        let __v = {
            let __t17: u32 = 0x4ecd50u32;
            let __t18: u8 = 3u8;
            let __t19: u32 = 0x4010u32;
            (m.call(0x12f0a0, &[rt::sx(__t17), __t18 as u64, rt::sx(__t19)], &[])
                .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    {
        let __t20: u32 = 0x504cc0u32;
        let __t21: u32 = 4u32;
        {
            let _ = m.call(0x22cf90, &[rt::sx(__t20), rt::sx(__t21)], &[]);
        }
    };
    {
        let __t22: u32 = 0x503b40u32;
        let __t23: u16 = 60u16;
        let __t24: u32 = 0u32;
        let __t25: u32 = 0u32;
        let __t26: u8 = 255u8;
        let __t27: u32 = 0xfffffdu32;
        {
            let _ = m.call(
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
            );
        }
    };
    {
        let __a = this.wrapping_add(0xfbc /* classCOMPLETE_DEMO_TASK::mFbc */);
        let __v = m.r_u32(0x4be314u32);
        m.w_u32(__a, __v);
    }
    's0: {
        match (task_init_311700__lang_get(m) as i32) {
            5i32 => {
                m.w_i32(
                    this.wrapping_add(0xfc0 /* classCOMPLETE_DEMO_TASK::mFc0 */),
                    12i32,
                );
            }
            4i32 => {
                m.w_i32(
                    this.wrapping_add(0xfc0 /* classCOMPLETE_DEMO_TASK::mFc0 */),
                    13i32,
                );
            }
            7i32 => {
                m.w_i32(
                    this.wrapping_add(0xfc0 /* classCOMPLETE_DEMO_TASK::mFc0 */),
                    14i32,
                );
            }
            6i32 => {
                m.w_i32(
                    this.wrapping_add(0xfc0 /* classCOMPLETE_DEMO_TASK::mFc0 */),
                    15i32,
                );
            }
            8i32 => {
                m.w_i32(
                    this.wrapping_add(0xfc0 /* classCOMPLETE_DEMO_TASK::mFc0 */),
                    16i32,
                );
            }
            _ => {
                m.w_i32(
                    this.wrapping_add(0xfc0 /* classCOMPLETE_DEMO_TASK::mFc0 */),
                    11i32,
                );
            }
        }
    }
}

fn task_init_311700__lang_get(m: &mut Mem<'_>) -> u8 {
    let mut lang: i32 = 0i32;
    if !(m.r_u8(0x55140fu32) != 0) {
        lang = task_init_311700__lang_sub(m);
    } else {
        lang = 2i32;
    }
    return (lang as u8);
}

fn task_init_311700__lang_sub(m: &mut Mem<'_>) -> i32 {
    let mut l: i32 = 0i32;
    l = (m.r_u8(0x551404u32) as i32);
    if (l == 2i32) {
        return 1i32;
    }
    return l;
}

pub(super) fn run_311700(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_init_311700_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `Complete_demo_task_main` at `0x3118d0` (432 bytes), from `c_complete_demo_task/3118d0_Complete_demo_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn complete_demo_task_main_3118d0(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    complete_demo_task_main_3118d0_body(&mut m)
}

fn complete_demo_task_main_3118d0_body(m: &mut Mem<'_>) {
    m.w_u8(0x5559f0u32 /* classCOMPLETE_DEMO_TASK::mRno0 */, 0u8);
    m.w_u8(
        0x5559f0u32.wrapping_add(1 /* classCOMPLETE_DEMO_TASK::mRno1 */),
        0u8,
    );
    m.w_u8(
        0x5559f0u32.wrapping_add(2 /* classCOMPLETE_DEMO_TASK::mRno2 */),
        0u8,
    );
    m.w_u8(
        0x5559f0u32.wrapping_add(3 /* classCOMPLETE_DEMO_TASK::mRno3 */),
        0u8,
    );
    'l0: loop {
        m.step();
        's1: {
            match (m.r_u8(0x5559f0u32 /* classCOMPLETE_DEMO_TASK::mRno0 */) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x5559f0u32;
                        {
                            let _ = m.call(0x311700, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    's2: {
                        let __entry: usize = match (m.r_u8(
                            0x5559f0u32.wrapping_add(1 /* classCOMPLETE_DEMO_TASK::mRno1 */),
                        ) as i32)
                        {
                            0i32 => 0,
                            1i32 => 1,
                            2i32 => 2,
                            _ => 3,
                        };
                        if __entry <= 0 {
                            {
                                let __t2: u32 = 0x5559f0u32;
                                {
                                    let _ = m.call(0x311390, &[rt::sx(__t2)], &[]);
                                }
                            };
                        }
                        if __entry <= 1 {
                            {
                                let __t3: u32 = 0x5559f0u32;
                                {
                                    let _ = m.call(0x3111a0, &[rt::sx(__t3)], &[]);
                                }
                            };
                            break 's2;
                        }
                        if __entry <= 2 {
                            {
                                let __t4: u32 = 0x5559f0u32;
                                {
                                    let _ = m.call(0x310fe0, &[rt::sx(__t4)], &[]);
                                }
                            };
                            break 's2;
                        }
                    }
                }
                _ => {
                    m.w_u8(0x5559f0u32 /* classCOMPLETE_DEMO_TASK::mRno0 */, 0u8);
                    m.w_u8(
                        0x5559f0u32.wrapping_add(1 /* classCOMPLETE_DEMO_TASK::mRno1 */),
                        0u8,
                    );
                    m.w_u8(
                        0x5559f0u32.wrapping_add(2 /* classCOMPLETE_DEMO_TASK::mRno2 */),
                        0u8,
                    );
                    m.w_u8(
                        0x5559f0u32.wrapping_add(3 /* classCOMPLETE_DEMO_TASK::mRno3 */),
                        0u8,
                    );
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
                    if (({
                        let __a = 0x469f70u32.wrapping_add((m.r_i8(0x4be2ffu32) as u32));
                        m.r_u8(__a)
                    } as i32)
                        == 0i32)
                    {
                        {
                            let __t5: u32 = 0x4bd720u32;
                            let __t6: u32 = 0x144150u32;
                            {
                                let _ = m.call(0x12e1d0, &[rt::sx(__t5), rt::sx(__t6)], &[]);
                            }
                        };
                    } else {
                        {
                            let __t7: u32 = 0x4bd720u32;
                            let __t8: u32 = 0x1405c0u32;
                            {
                                let _ = m.call(0x12e1d0, &[rt::sx(__t7), rt::sx(__t8)], &[]);
                            }
                        };
                    }
                }
            }
        }
        {
            let __t9: u32 = 0x4bd720u32;
            let __t10: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t9), __t10 as u64], &[]);
            }
        };
    }
}

pub(super) fn run_3118d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        complete_demo_task_main_3118d0_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `complete_demo_task_main_3118d0_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_3118d0_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_3118d0_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_3118d0_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
's1: {
            match (m.r_u8(0x5559f0u32 /* classCOMPLETE_DEMO_TASK::mRno0 */) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x5559f0u32;
                        {
                            let _ = m.call(0x311700, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    's2: {
                        let __entry: usize = match (m.r_u8(
                            0x5559f0u32.wrapping_add(1 /* classCOMPLETE_DEMO_TASK::mRno1 */),
                        ) as i32)
                        {
                            0i32 => 0,
                            1i32 => 1,
                            2i32 => 2,
                            _ => 3,
                        };
                        if __entry <= 0 {
                            {
                                let __t2: u32 = 0x5559f0u32;
                                {
                                    let _ = m.call(0x311390, &[rt::sx(__t2)], &[]);
                                }
                            };
                        }
                        if __entry <= 1 {
                            {
                                let __t3: u32 = 0x5559f0u32;
                                {
                                    let _ = m.call(0x3111a0, &[rt::sx(__t3)], &[]);
                                }
                            };
                            break 's2;
                        }
                        if __entry <= 2 {
                            {
                                let __t4: u32 = 0x5559f0u32;
                                {
                                    let _ = m.call(0x310fe0, &[rt::sx(__t4)], &[]);
                                }
                            };
                            break 's2;
                        }
                    }
                }
                _ => {
                    m.w_u8(0x5559f0u32 /* classCOMPLETE_DEMO_TASK::mRno0 */, 0u8);
                    m.w_u8(
                        0x5559f0u32.wrapping_add(1 /* classCOMPLETE_DEMO_TASK::mRno1 */),
                        0u8,
                    );
                    m.w_u8(
                        0x5559f0u32.wrapping_add(2 /* classCOMPLETE_DEMO_TASK::mRno2 */),
                        0u8,
                    );
                    m.w_u8(
                        0x5559f0u32.wrapping_add(3 /* classCOMPLETE_DEMO_TASK::mRno3 */),
                        0u8,
                    );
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
                    if (({
                        let __a = 0x469f70u32.wrapping_add((m.r_i8(0x4be2ffu32) as u32));
                        m.r_u8(__a)
                    } as i32)
                        == 0i32)
                    {
                        {
                            let __t5: u32 = 0x4bd720u32;
                            let __t6: u32 = 0x144150u32;
                            {
                                let _ = m.call(0x12e1d0, &[rt::sx(__t5), rt::sx(__t6)], &[]);
                            }
                        };
                    } else {
                        {
                            let __t7: u32 = 0x4bd720u32;
                            let __t8: u32 = 0x1405c0u32;
                            {
                                let _ = m.call(0x12e1d0, &[rt::sx(__t7), rt::sx(__t8)], &[]);
                            }
                        };
                    }
                }
            }
        }
{
            let __t9: u32 = 0x4bd720u32;
            let __t10: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t9), __t10 as u64], &[]);
            }
        };
}
}
}
// ---- end of resume variants ----
