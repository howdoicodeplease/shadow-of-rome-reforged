//! Draft translations of `c_battle_select_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classBATTLE_SELECT_TASK::chain_to_game` at `0x3f6050` (1228 bytes), from `c_battle_select_task/3f6050_chain_to_game.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn chain_to_game_3f6050(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    chain_to_game_3f6050_body(&mut m, this)
}

fn chain_to_game_3f6050_body(m: &mut Mem<'_>, this: u32) {
    let mut e: u32 = 0u32;
    let mut f: u8 = 0u8;
    let mut j: i32 = 0i32;
    let mut i: i32 = 0i32;
    let mut sc: u16 = 0u16;
    's0: {
        let __entry: usize =
            match (m.r_u8(this.wrapping_add(2 /* classBATTLE_SELECT_TASK::m2 */)) as i32) {
                0i32 => 0,
                1i32 => 1,
                _ => 2,
            };
        if __entry <= 0 {
            m.w_u8(this.wrapping_add(2 /* classBATTLE_SELECT_TASK::m2 */), 1u8);
            {
                let __t1: u32 = 0x4c4570u32;
                let __t2: u8 = 0u8;
                {
                    let _ = m.call(0x140080, &[rt::sx(__t1), __t2 as u64], &[]);
                }
            };
            e = {
                let __a = (this.wrapping_add(0x1c /* classBATTLE_SELECT_TASK::mSel */)).wrapping_add((m.r_i8(this.wrapping_add(0xd /* classBATTLE_SELECT_TASK::mCursor */)) as u32).wrapping_mul(0xc)) /* BATTLE_SEL::pBtbl */;
                m.r_u32(__a)
            };
            {
                let __t3 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(0x10);
                {
                    let __a = __t3;
                    let __v = (m.r_u32(__t3) | 0x2000000u32);
                    m.w_u32(__a, __v);
                }
            }
            m.w_u8(0x4be318u32, 6u8);
            m.w_u8(0x552504u32, 0u8);
            m.w_u8(0x552505u32, 0u8);
            f = m.r_u8(e.wrapping_add(0xf /* _BATTLE_SELECT_TBL::mf */));
            if ((m.r_u8(0x552505u32) as i32)
                < (m.r_u8(e.wrapping_add(0xe /* _BATTLE_SELECT_TBL::me */)) as i32))
            {
                {
                    let __a = 0x552505u32;
                    let __v = m.r_u8(e.wrapping_add(0xe /* _BATTLE_SELECT_TBL::me */));
                    m.w_u8(__a, __v);
                }
                m.w_u8(0x552504u32, f);
                {
                    let __t4 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
                    {
                        let __a = __t4;
                        let __v = (m.r_u32(__t4) & 0xffefffffu32);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __t5 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
                    {
                        let __a = __t5;
                        let __v = (m.r_u32(__t5) & 0xffdfffffu32);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __t6 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
                    {
                        let __a = __t6;
                        let __v = (m.r_u32(__t6) & 0xffbfffffu32);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __t7 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
                    {
                        let __a = __t7;
                        let __v = (m.r_u32(__t7) & 0xff7fffffu32);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __t8 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
                    {
                        let __a = __t8;
                        let __v = (m.r_u32(__t8) & 0xfeffffffu32);
                        m.w_u32(__a, __v);
                    }
                }
                {
                    let __t9 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
                    {
                        let __a = __t9;
                        let __v = (m.r_u32(__t9) & 0xfdffffffu32);
                        m.w_u32(__a, __v);
                    }
                }
            } else {
                if (((m.r_u8(0x552505u32) as i32)
                    == (m.r_u8(e.wrapping_add(0xe /* _BATTLE_SELECT_TBL::me */)) as i32))
                    && ((m.r_u8(0x552504u32) as i32) < (f as i32)))
                {
                    m.w_u8(0x552504u32, f);
                    {
                        let __t10 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(4);
                        {
                            let __a = __t10;
                            let __v = (m.r_u32(__t10) & 0xfdffffffu32);
                            m.w_u32(__a, __v);
                        }
                    }
                }
            }
            m.w_u8(0x4be2f7u32, 0u8);
            m.w_u16(0x4be2eeu32, 0xffffu16);
            if ((m.r_u8(0x5528c1u32) as i32) != 0i32) {
                m.w_i16(0x4be338u32, 6i16);
            } else {
                if ((m.r_u32(0x55141cu32) & 0x1000000u32) != 0) {
                    m.w_i16(0x4be338u32, 5i16);
                    {
                        let __t11 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(0xc);
                        {
                            let __a = __t11;
                            let __v = (m.r_u32(__t11) | 0x10000u32);
                            m.w_u32(__a, __v);
                        }
                    }
                } else {
                    if ((m.r_u32(0x55141cu32) & 0x800000u32) != 0) {
                        m.w_i16(0x4be338u32, 4i16);
                        {
                            let __t12 = (0x552230u32/* GAME_FLAG::mFlag */).wrapping_add(0xc);
                            {
                                let __a = __t12;
                                let __v = (m.r_u32(__t12) | 0x4000u32);
                                m.w_u32(__a, __v);
                            }
                        }
                    } else {
                        m.w_i16(0x4be338u32, 0i16);
                    }
                }
            }
            m.w_i16(0x4be33au32, 0i16);
            {
                let __a = 0x4be2e8u32;
                let __v = m.r_u16(e.wrapping_add(8 /* _BATTLE_SELECT_TBL::m8 */));
                m.w_u16(__a, __v);
            }
            {
                let __a = 0x4be2eau32;
                let __v = m.r_u16(e.wrapping_add(8 /* _BATTLE_SELECT_TBL::m8 */));
                m.w_u16(__a, __v);
            }
            {
                let __a = 0x4be2f4u32;
                let __v = (((m.r_u8(e.wrapping_add(0xa /* _BATTLE_SELECT_TBL::ma */)) as i32)
                    & 7i32) as u8);
                m.w_u8(__a, __v);
            }
            {
                let __a = 0x4be2f5u32;
                let __v = (((m.r_u8(e.wrapping_add(0xa /* _BATTLE_SELECT_TBL::ma */)) as i32)
                    & 7i32) as u8);
                m.w_u8(__a, __v);
            }
            {
                let __a = 0x4be2e0u32;
                let __v = (m.r_u8(e.wrapping_add(0xb /* _BATTLE_SELECT_TBL::mb */)) as u16);
                m.w_u16(__a, __v);
            }
            m.w_i8(0x4be2ffu32, (-1i8));
            {
                let __t13: u32 = 0x551c00u32;
                {
                    let _ = m.call(0x2f1a90, &[rt::sx(__t13)], &[]);
                }
            };
            {
                let __a = 0x552b30u32;
                let __v = m.r_u16(e.wrapping_add(0xc /* _BATTLE_SELECT_TBL::mc */));
                m.w_u16(__a, __v);
            }
            {
                i = 0i32;
                'l1: loop {
                    m.step();
                    if !(i < 4i32) {
                        break;
                    }
                    j = 0i32;
                    'l2: loop {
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
                        let __t14: u32 = (((m.r_u16(
                            (0x4be200u32.wrapping_add(0x138 /* GAME_DATA::mPl */))
                                .wrapping_add((i as u32).wrapping_mul(0x88)), /* PL_INFO::m0 */
                        ) as i32)
                            .wrapping_shr(4u32)
                            & 15i32) as u32);
                        chain_to_game_3f6050__pl_item_lv(m, __t14)
                    } as i32)
                        == 1i32)
                    {
                        {
                            let __a = (((0x4be200u32.wrapping_add(0x138 /* GAME_DATA::mPl */)).wrapping_add((i as u32).wrapping_mul(0x88))).wrapping_add(0x1c /* PL_INFO::mEnt */)).wrapping_add(0x60) /* PL_ENT::m0 */;
                            let __v =
                                m.r_i16(0x4be200u32.wrapping_add(0x35a /* GAME_DATA::m55a */));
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
            }
            {
                sc = m.r_u16(0x4be2e0u32);
                m.w_u8(0x4be2fcu32, 1u8);
                {
                    let __t15: u32 = 0x551c00u32;
                    let __t16: u16 = m.r_u16(0x4be2e8u32);
                    let __t17: u16 = sc;
                    {
                        let _ = m.call(0x2f24d0, &[rt::sx(__t15), __t16 as u64, __t17 as u64], &[]);
                    }
                };
            }
            m.w_u8(0x4be2f6u32, 0u8);
            m.w_u16(0x4be2ecu32, 0xffffu16);
            m.w_i16(0x4be2e6u32, 0i16);
            {
                let __t18 = 0x552230u32 /* GAME_FLAG::mFlag */;
                {
                    let __a = __t18;
                    let __v = (m.r_u32(__t18) | 0x2000000u32);
                    m.w_u32(__a, __v);
                }
            }
            let _ = {
                let __t19: u32 = 0x503b40u32;
                let __t20: u16 = 240u16;
                let __t21: u32 = 0u32;
                let __t22: u32 = 0x100000u32;
                let __t23: u8 = 0u8;
                let __t24: u32 = 0xfffffdu32;
                (m.call(
                    0x21e780,
                    &[
                        rt::sx(__t19),
                        __t20 as u64,
                        rt::sx(__t21),
                        rt::sx(__t22),
                        __t23 as u64,
                        rt::sx(__t24),
                    ],
                    &[],
                )
                .0 as i32)
            };
            {
                let __t25: u32 = 0x555680u32;
                let __t26: u8 = 0u8;
                let __t27: u8 = 1u8;
                let __t28: Ps2F32 = Ps2F32::from_bits(0x3f000000) /* 0.5 */;
                {
                    let _ = m.call(
                        0x2f78b0,
                        &[rt::sx(__t25), __t26 as u64, __t27 as u64],
                        &[__t28],
                    );
                }
            };
        }
        if __entry <= 1 {
            if ({
                let __t29: u32 = 0x503b40u32;
                (m.call(0x21e8e0, &[rt::sx(__t29)], &[]).0 as i32)
            } == 0i32)
            {
                m.w_u8(0x4be2f8u32, 3u8);
                m.w_u8(this /* classBATTLE_SELECT_TASK::mMode */, 2u8);
                m.w_u8(
                    this.wrapping_add(1 /* classBATTLE_SELECT_TASK::mStep */),
                    0u8,
                );
                m.w_u8(this.wrapping_add(2 /* classBATTLE_SELECT_TASK::m2 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classBATTLE_SELECT_TASK::m3 */), 0u8);
            } else {
                {
                    let __t30: u32 = this;
                    let __t31: u8 = 0u8;
                    {
                        let _ = m.call(0x3f57c0, &[rt::sx(__t30), __t31 as u64], &[]);
                    }
                };
            }
            break 's0;
        }
    }
}

fn chain_to_game_3f6050__pl_item_lv(m: &mut Mem<'_>, mut k: u32) -> u8 {
    return ((if {
        let __t1: u32 = k;
        chain_to_game_3f6050__pl_kind_is_main(m, __t1)
    } {
        0i32
    } else {
        (if (k == 1u32) { 1i32 } else { 2i32 })
    }) as u8);
}

fn chain_to_game_3f6050__pl_kind_is_main(m: &mut Mem<'_>, mut k: u32) -> bool {
    let mut b: bool = false;
    b = true;
    if ((k != 0u32) && (k != 3u32)) {
        b = false;
    }
    return b;
}

pub(super) fn run_3f6050(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        chain_to_game_3f6050_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classBATTLE_SELECT_TASK::task_move` at `0x3f6ab0` (632 bytes), from `c_battle_select_task/3f6ab0_task_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_move_3f6ab0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_move_3f6ab0_body(&mut m, this)
}

fn task_move_3f6ab0_body(m: &mut Mem<'_>, this: u32) {
    let fp = m.enter(0x10);
    let mut x: i16 = 0i16;
    's0: {
        match (m.r_u8(this.wrapping_add(1 /* classBATTLE_SELECT_TASK::mStep */)) as i32) {
            0i32 => {
                if ({
                    let __t1: u32 = 0x503b40u32;
                    (m.call(0x21e8e0, &[rt::sx(__t1)], &[]).0 as i32)
                } != 0)
                {
                    break 's0;
                }
                m.w_u8(0x4ea14bu32, 0u8);
                let _ = {
                    let __t2: u32 = 0x503b40u32;
                    let __t3: u16 = 60u16;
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
                m.w_u8(
                    this.wrapping_add(1 /* classBATTLE_SELECT_TASK::mStep */),
                    1u8,
                );
                x = 0x1a8i16;
                let _ = {
                    let __t8: u32 = 0x4f0830u32;
                    let __t9: u32 = (fp + 0);
                    let __t10: u16 = 0x2a7u16;
                    let __t11: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                        3i32
                    } else {
                        0i32
                    }) as u8);
                    let __t12: u32 = (((if ((m.r_u8(0x551404u32) as i32) != 1i32) {
                        153i32
                    } else {
                        136i32
                    }) | 0xc00i32) as u32);
                    (m.call(
                        0x218320,
                        &[
                            rt::sx(__t8),
                            rt::sx(__t9),
                            __t10 as u64,
                            __t11 as u64,
                            rt::sx(__t12),
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                x = ((x as i32).wrapping_sub(((m.r_i32((fp + 0).wrapping_add(8)) as i16) as i32))
                    as i16);
                m.w_i16(
                    this.wrapping_add(0x18 /* classBATTLE_SELECT_TASK::mX1 */),
                    x,
                );
                let _ = {
                    let __t13: u32 = 0x4f0830u32;
                    let __t14: u32 = (fp + 0);
                    let __t15: u16 = 0x2aau16;
                    let __t16: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                        3i32
                    } else {
                        0i32
                    }) as u8);
                    let __t17: u32 = (((if ((m.r_u8(0x551404u32) as i32) != 1i32) {
                        153i32
                    } else {
                        136i32
                    }) | 0xc00i32) as u32);
                    (m.call(
                        0x218320,
                        &[
                            rt::sx(__t13),
                            rt::sx(__t14),
                            __t15 as u64,
                            __t16 as u64,
                            rt::sx(__t17),
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                x = ((x as i32).wrapping_sub(
                    (((m.r_i32((fp + 0).wrapping_add(8))).wrapping_add(32i32) as i16) as i32),
                ) as i16);
                m.w_i16(
                    this.wrapping_add(0x16 /* classBATTLE_SELECT_TASK::mX0 */),
                    x,
                );
                let _ = {
                    let __t18: u32 = 0x4f0830u32;
                    let __t19: u32 = (fp + 0);
                    let __t20: u16 = 0x2aeu16;
                    let __t21: u8 = ((if (m.r_u8(0x55140fu32) != 0) {
                        3i32
                    } else {
                        0i32
                    }) as u8);
                    let __t22: u32 = (((if ((m.r_u8(0x551404u32) as i32) != 1i32) {
                        153i32
                    } else {
                        136i32
                    }) | 0xc00i32) as u32);
                    (m.call(
                        0x218320,
                        &[
                            rt::sx(__t18),
                            rt::sx(__t19),
                            __t20 as u64,
                            __t21 as u64,
                            rt::sx(__t22),
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                x = ((x as i32).wrapping_sub(
                    (((m.r_i32((fp + 0).wrapping_add(8))).wrapping_add(32i32) as i16) as i32),
                ) as i16);
                m.w_i16(
                    this.wrapping_add(0x1a /* classBATTLE_SELECT_TASK::mX2 */),
                    x,
                );
            }
            1i32 => {
                {
                    let __t23: u32 = this;
                    {
                        let _ = m.call(0x3f6520, &[rt::sx(__t23)], &[]);
                    }
                };
            }
            2i32 => {
                {
                    let __t24: u32 = this;
                    {
                        let _ = m.call(0x3f6050, &[rt::sx(__t24)], &[]);
                    }
                };
            }
            3i32 => {
                's1: {
                    let __entry: usize = match (m
                        .r_u8(this.wrapping_add(2 /* classBATTLE_SELECT_TASK::mStep2 */))
                        as i32)
                    {
                        0i32 => 0,
                        1i32 => 1,
                        _ => 2,
                    };
                    if __entry <= 0 {
                        m.w_u8(
                            this.wrapping_add(2 /* classBATTLE_SELECT_TASK::mStep2 */),
                            1u8,
                        );
                        let _ = {
                            let __t25: u32 = 0x503b40u32;
                            let __t26: u16 = 30u16;
                            let __t27: u32 = 0u32;
                            let __t28: u32 = 0u32;
                            let __t29: u8 = 255u8;
                            let __t30: u32 = 0xfffffdu32;
                            (m.call(
                                0x21e780,
                                &[
                                    rt::sx(__t25),
                                    __t26 as u64,
                                    rt::sx(__t27),
                                    rt::sx(__t28),
                                    __t29 as u64,
                                    rt::sx(__t30),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    if __entry <= 1 {
                        if !({
                            let __t31: u32 = 0x503b40u32;
                            (m.call(0x21e8e0, &[rt::sx(__t31)], &[]).0 as i32)
                        } != 0)
                        {
                            m.w_u8(0x4be2f8u32, 0u8);
                            m.w_u8(this /* classBATTLE_SELECT_TASK::mMode */, 2u8);
                            m.w_u8(
                                this.wrapping_add(1 /* classBATTLE_SELECT_TASK::mStep */),
                                0u8,
                            );
                            m.w_u8(
                                this.wrapping_add(2 /* classBATTLE_SELECT_TASK::mStep2 */),
                                0u8,
                            );
                            m.w_u8(
                                this.wrapping_add(3 /* classBATTLE_SELECT_TASK::mStep3 */),
                                0u8,
                            );
                        } else {
                            {
                                let __t32: u32 = this;
                                let __t33: u8 = 0u8;
                                {
                                    let _ = m.call(0x3f57c0, &[rt::sx(__t32), __t33 as u64], &[]);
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
    m.leave(fp);
}

pub(super) fn run_3f6ab0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_move_3f6ab0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classBATTLE_SELECT_TASK::task_init` at `0x3f6d30` (804 bytes), from `c_battle_select_task/3f6d30_task_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_init_3f6d30(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_init_3f6d30_body(&mut m, this)
}

fn task_init_3f6d30_body(m: &mut Mem<'_>, this: u32) {
    let mut pBtbl: u32 = 0u32;
    let mut sel_num_tmp: i8 = 0i8;
    pBtbl = 0x494250u32;
    m.w_u8(this /* classBATTLE_SELECT_TASK::mMode */, 1u8);
    m.w_u8(
        this.wrapping_add(1 /* classBATTLE_SELECT_TASK::mStep */),
        0u8,
    );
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
        let __t11: u32 = 0x4e7490u32;
        {
            let _ = m.call(0x18fdb0, &[rt::sx(__t11)], &[]);
        }
    };
    {
        let __t12: u32 = 0x547280u32;
        {
            let _ = m.call(0x2e6390, &[rt::sx(__t12)], &[]);
        }
    };
    {
        let __t13: u32 = 0x564980u32;
        {
            let _ = m.call(0x3c1ba0, &[rt::sx(__t13)], &[]);
        }
    };
    {
        let __t14: u32 = 0x568840u32;
        {
            let _ = m.call(0x3e55a0, &[rt::sx(__t14)], &[]);
        }
    };
    let _ = {
        let __t15: u32 = 0x4f0830u32;
        let __t16: u8 = 1u8;
        let __t17: u32 = 3u32;
        (m.call(0x219580, &[rt::sx(__t15), __t16 as u64, rt::sx(__t17)], &[])
            .0 as i32)
    };
    {
        let __t18: u32 = 0x504cc0u32;
        let __t19: u32 = 2u32;
        {
            let _ = m.call(0x22cf90, &[rt::sx(__t18), rt::sx(__t19)], &[]);
        }
    };
    {
        let __t20: u32 = 0x504cc0u32;
        let __t21: u32 = 3u32;
        {
            let _ = m.call(0x22cf90, &[rt::sx(__t20), rt::sx(__t21)], &[]);
        }
    };
    m.w_u8(0x4c45b9u32, 0u8);
    m.w_u32(0x4c45c0u32, 0u32);
    m.w_u32(0x4c67e0u32, 0u32);
    {
        let __t22: u32 = 0x4c47b0u32;
        let __t23: u32 = 0x101u32;
        {
            let _ = m.call(0x1e8120, &[rt::sx(__t22), rt::sx(__t23)], &[]);
        }
    };
    {
        let __t24: u32 = 0x4c57c0u32;
        let __t25: u32 = 0x101u32;
        {
            let _ = m.call(0x1e8120, &[rt::sx(__t24), rt::sx(__t25)], &[]);
        }
    };
    {
        let __t26: u32 = 0x4c69d0u32;
        let __t27: u32 = 0x101u32;
        {
            let _ = m.call(0x1e8120, &[rt::sx(__t26), rt::sx(__t27)], &[]);
        }
    };
    {
        let __t28: u32 = 0x4c79e0u32;
        let __t29: u32 = 0x101u32;
        {
            let _ = m.call(0x1e8120, &[rt::sx(__t28), rt::sx(__t29)], &[]);
        }
    };
    {
        let __a = 0x552240u32;
        let __v = (m.r_u32(0x552240u32) & 0xfdffffffu32);
        m.w_u32(__a, __v);
    }
    {
        let __a = this.wrapping_add(8 /* classBATTLE_SELECT_TASK::mpSpr */);
        let __v = {
            let __t30: u32 = 0x4bd6c0u32;
            let __t31: u32 = 0xfacu32;
            let __t32: i32 = 16i32;
            (m.call(
                0x12c6c0,
                &[rt::sx(__t30), rt::sx(__t31), __t32 as i64 as u64],
                &[],
            )
            .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    if ((m.r_u32(this.wrapping_add(8 /* classBATTLE_SELECT_TASK::mpSpr */)) as u32) == 0u32) {
        m.w_u8(this /* classBATTLE_SELECT_TASK::mMode */, 2u8);
        return;
    }
    {
        let __t33: u32 = m.r_u32(this.wrapping_add(8 /* classBATTLE_SELECT_TASK::mpSpr */));
        {
            let _ = m.call(0x335ac0, &[rt::sx(__t33)], &[]);
        }
    };
    {
        let __t34: u32 = 0x4bf9c0u32;
        let __t35: u8 = 10u8;
        let __t36: u8 = 0u8;
        {
            let _ = m.call(0x13c030, &[rt::sx(__t34), __t35 as u64, __t36 as u64], &[]);
        }
    };
    {
        let __t37: u32 = m.r_u32(this.wrapping_add(8 /* classBATTLE_SELECT_TASK::mpSpr */));
        let __t41: u32 = {
            let __t38: u32 = 0x4ecd50u32;
            let __t39: u8 = 3u8;
            let __t40: u32 = 0xe23u32;
            (m.call(0x12f0a0, &[rt::sx(__t38), __t39 as u64, rt::sx(__t40)], &[])
                .0 as u32)
        };
        {
            let _ = m.call(0x335950, &[rt::sx(__t37), rt::sx(__t41)], &[]);
        }
    };
    m.w_u8(
        this.wrapping_add(0x12 /* classBATTLE_SELECT_TASK::m12 */),
        0u8,
    );
    m.w_u8(
        this.wrapping_add(0x13 /* classBATTLE_SELECT_TASK::m13 */),
        0u8,
    );
    m.w_u8(
        this.wrapping_add(0x14 /* classBATTLE_SELECT_TASK::m14 */),
        0u8,
    );
    sel_num_tmp = 0i8;
    'l0: while ((m.r_i16(pBtbl /* _BATTLE_SELECT_TBL::Id */) as i32) >= 0i32) {
        m.step();
        if (({
            let __a = (((0x551400u32.wrapping_add(
                (m.r_u8(0x4be300u32.wrapping_add(4 /* SYS_WORK::Slot */)) as u32)
                    .wrapping_mul(0x180),
            ))
            .wrapping_add(0x20 /* CAREER::Battle */))
            .wrapping_add((m.r_i16(pBtbl /* _BATTLE_SELECT_TBL::Id */) as u32).wrapping_mul(8)))
            .wrapping_add(5 /* BATTLE_REC::Flag */);
            m.r_u8(__a)
        } as i32)
            != 0i32)
        {
            m.w_u32(
                (this.wrapping_add(0x1c /* classBATTLE_SELECT_TASK::mSel */))
                    .wrapping_add((sel_num_tmp as u32).wrapping_mul(0xc)), /* BATTLE_SEL::pBtbl */
                pBtbl,
            );
            {
                let __a = ((this.wrapping_add(0x1c /* classBATTLE_SELECT_TASK::mSel */))
                    .wrapping_add((sel_num_tmp as u32).wrapping_mul(0xc)))
                .wrapping_add(8 /* BATTLE_SEL::Score */);
                let __v = {
                    let __a = ((0x551400u32.wrapping_add((m.r_u8(0x4be300u32.wrapping_add(4 /* SYS_WORK::Slot */)) as u32).wrapping_mul(0x180))).wrapping_add(0x20 /* CAREER::Battle */)).wrapping_add((m.r_i16(pBtbl /* _BATTLE_SELECT_TBL::Id */) as u32).wrapping_mul(8)) /* BATTLE_REC::Score */;
                    m.r_i32(__a)
                };
                m.w_i32(__a, __v);
            }
            {
                let __a = ((this.wrapping_add(0x1c /* classBATTLE_SELECT_TASK::mSel */))
                    .wrapping_add((sel_num_tmp as u32).wrapping_mul(0xc)))
                .wrapping_add(5 /* BATTLE_SEL::Rank */);
                let __v = {
                    let __t42: u32 = 0x4fe920u32;
                    let __t43: u16 =
                        m.r_u16(pBtbl.wrapping_add(6 /* _BATTLE_SELECT_TBL::Salvo_id */));
                    let __t44: i32 = m.r_i32(
                        ((this.wrapping_add(0x1c /* classBATTLE_SELECT_TASK::mSel */))
                            .wrapping_add((sel_num_tmp as u32).wrapping_mul(0xc)))
                        .wrapping_add(8 /* BATTLE_SEL::Score */),
                    );
                    (m.call(
                        0x1fc340,
                        &[rt::sx(__t42), __t43 as u64, __t44 as i64 as u64],
                        &[],
                    )
                    .0 as u8)
                };
                m.w_u8(__a, __v);
            }
            sel_num_tmp = ((sel_num_tmp as i32).wrapping_add(1i32) as i8);
        }
        pBtbl = pBtbl.wrapping_add(0x10);
    }
    if ((sel_num_tmp as i32) > 0i32) {
        if ((sel_num_tmp as i32)
            != (m.r_i8(this.wrapping_add(off!(classBATTLE_SELECT_TASK, mSel_num))) as i32))
        {
            m.w_i8(
                this.wrapping_add(off!(classBATTLE_SELECT_TASK, mSel_num)),
                0i8,
            );
            m.w_u8(
                this.wrapping_add(0xf /* classBATTLE_SELECT_TASK::mf */),
                0u8,
            );
            m.w_i8(
                this.wrapping_add(0xd /* classBATTLE_SELECT_TASK::mCursor */),
                0i8,
            );
            m.w_u8(
                this.wrapping_add(0xc /* classBATTLE_SELECT_TASK::mTop */),
                0u8,
            );
        }
        m.w_i8(
            this.wrapping_add(off!(classBATTLE_SELECT_TASK, mSel_num)),
            sel_num_tmp,
        );
        {
            let __a = this.wrapping_add(0x10 /* classBATTLE_SELECT_TASK::mSel_id */);
            let __v = ({
                let __a = { let __a = (this.wrapping_add(0x1c /* classBATTLE_SELECT_TASK::mSel */)).wrapping_add((m.r_i8(this.wrapping_add(0xd /* classBATTLE_SELECT_TASK::mCursor */)) as u32).wrapping_mul(0xc)) /* BATTLE_SEL::pBtbl */; m.r_u32(__a) } /* _BATTLE_SELECT_TBL::Id */;
                m.r_i16(__a)
            } as i8);
            m.w_i8(__a, __v);
        }
    } else {
        m.w_i8(
            this.wrapping_add(off!(classBATTLE_SELECT_TASK, mSel_num)),
            0i8,
        );
        m.w_u8(
            this.wrapping_add(0xf /* classBATTLE_SELECT_TASK::mf */),
            0u8,
        );
        m.w_i8(
            this.wrapping_add(0xd /* classBATTLE_SELECT_TASK::mCursor */),
            0i8,
        );
        m.w_u8(
            this.wrapping_add(0xc /* classBATTLE_SELECT_TASK::mTop */),
            0u8,
        );
        m.w_i8(
            this.wrapping_add(0x10 /* classBATTLE_SELECT_TASK::mSel_id */),
            (-1i8),
        );
    }
}

pub(super) fn run_3f6d30(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_init_3f6d30_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classBATTLE_SELECT_TASK, mSel_num) == 0xe);
};

/// `classBATTLE_SELECT_TASK::main_loop` at `0x3f70f0` (292 bytes), from `c_battle_select_task/3f70f0_main_loop.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn main_loop_3f70f0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    main_loop_3f70f0_body(&mut m, this)
}

fn main_loop_3f70f0_body(m: &mut Mem<'_>, this: u32) {
    let mut i: i32 = 0i32;
    's0: {
        match (m.r_u8(this /* classBATTLE_SELECT_TASK::mMode */) as i32) {
            0i32 => {
                {
                    let __t1: u32 = this;
                    {
                        let _ = m.call(0x3f6d30, &[rt::sx(__t1)], &[]);
                    }
                };
            }
            1i32 => {
                {
                    let __t2: u32 = this;
                    {
                        let _ = m.call(0x3f6ab0, &[rt::sx(__t2)], &[]);
                    }
                };
            }
            _ => {
                m.w_u8(this /* classBATTLE_SELECT_TASK::mMode */, 0u8);
                m.w_u8(
                    this.wrapping_add(1 /* classBATTLE_SELECT_TASK::mStep */),
                    0u8,
                );
                m.w_u8(
                    this.wrapping_add(2 /* classBATTLE_SELECT_TASK::mRno2 */),
                    0u8,
                );
                m.w_u8(
                    this.wrapping_add(3 /* classBATTLE_SELECT_TASK::mRno3 */),
                    0u8,
                );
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
                        _ => {
                            {
                                let __t5: u32 = 0x4bd720u32;
                                let __t6: u32 = 0x144150u32;
                                {
                                    let _ = m.call(0x12e1d0, &[rt::sx(__t5), rt::sx(__t6)], &[]);
                                }
                            };
                        }
                    }
                }
            }
        }
    }
}

pub(super) fn run_3f70f0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        main_loop_3f70f0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `Battle_select_task_main` at `0x3f7220` (76 bytes), from `c_battle_select_task/3f7220_Battle_select_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn battle_select_task_main_3f7220(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    battle_select_task_main_3f7220_body(&mut m)
}

fn battle_select_task_main_3f7220_body(m: &mut Mem<'_>) {
    m.w_u8(0x568d70u32, 0u8);
    m.w_u8(0x568d70u32.wrapping_add(1), 0u8);
    m.w_u8(0x568d70u32.wrapping_add(2), 0u8);
    m.w_u8(0x568d70u32.wrapping_add(3), 0u8);
    'l0: while true {
        m.step();
        {
            let __t1: u32 = 0x568d70u32;
            {
                let _ = m.call(0x3f70f0, &[rt::sx(__t1)], &[]);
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

pub(super) fn run_3f7220(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        battle_select_task_main_3f7220_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `battle_select_task_main_3f7220_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_3f7220_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_3f7220_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_3f7220_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
{
            let __t1: u32 = 0x568d70u32;
            {
                let _ = m.call(0x3f70f0, &[rt::sx(__t1)], &[]);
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
