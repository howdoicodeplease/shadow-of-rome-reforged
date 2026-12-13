//! Draft translations of `c_jump_map_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classJUMP_MAP_TASK::chain_to_game` at `0x30d9d0` (960 bytes), from `c_jump_map_task/30d9d0_chain_to_game.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn chain_to_game_30d9d0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    chain_to_game_30d9d0_body(&mut m, this)
}

fn chain_to_game_30d9d0_body(m: &mut Mem<'_>, this: u32) {
    let mut k: u8 = 0u8;
    let mut j: i32 = 0i32;
    let mut i: i32 = 0i32;
    's0: {
        let __entry: usize =
            match (m.r_u8(this.wrapping_add(2 /* classJUMP_MAP_TASK::m2 */)) as i32) {
                0i32 => 0,
                1i32 => 1,
                _ => 2,
            };
        if __entry <= 0 {
            m.w_u8(this.wrapping_add(2 /* classJUMP_MAP_TASK::m2 */), 1u8);
            let _ = {
                let __t1: u32 = 0x503b40u32;
                let __t2: u16 = 60u16;
                let __t3: u32 = 0u32;
                let __t4: u32 = 0x100000u32;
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
                let __t7: u32 = 0x555680u32;
                let __t8: u8 = 1u8;
                let __t9: Ps2F32 = Ps2F32::from_bits(0x3f800000) /* 1.0 */;
                {
                    let _ = m.call(0x2f76f0, &[rt::sx(__t7), __t8 as u64], &[__t9]);
                }
            };
            m.w_i16(this.wrapping_add(0x1e /* classJUMP_MAP_TASK::m1e */), 90i16);
            {
                let _ = m.call(0x229d00, &[], &[]);
            };
        }
        if __entry <= 1 {
            if ((({
                let __t10: u32 = 0x503b40u32;
                (m.call(0x21e8e0, &[rt::sx(__t10)], &[]).0 as i32)
            } == 0i32)
                && ({
                    let __t11: u32 = 0x555680u32;
                    (m.call(0x2f76a0, &[rt::sx(__t11)], &[]).0 as i32)
                } == 0i32))
                || (({
                    let __t12 = this.wrapping_add(0x1e /* classJUMP_MAP_TASK::m1e */);
                    let __t13: i16 = m.r_i16(__t12);
                    {
                        let __a = __t12;
                        let __v = ((m.r_i16(__t12) as i32).wrapping_sub(1i32) as i16);
                        m.w_i16(__a, __v);
                    }
                    __t13
                } as i32)
                    < 0i32))
            {
                m.w_i16(this.wrapping_add(0x1e /* classJUMP_MAP_TASK::m1e */), 0i16);
                m.w_u16(0x4be2f2u32, 0xffffu16);
                m.w_u8(0x4be2f7u32, 255u8);
                m.w_u16(0x4be2eeu32, 0xffffu16);
                {
                    let __a = 0x4be2e8u32;
                    let __v = {
                        {
                            let __a = 0x4be2eau32;
                            let __v = {
                                let __a = (m.r_u32(this.wrapping_add(0x10 /* classJUMP_MAP_TASK::m10 */))).wrapping_add((m.r_i16(this.wrapping_add(0x1a /* classJUMP_MAP_TASK::m1a */)) as u32).wrapping_mul(8)) /* JUMP_TBL::m0 */;
                                m.r_u16(__a)
                            };
                            m.w_u16(__a, __v);
                        }
                        let __t14: u16 = m.r_u16(0x4be2eau32);
                        __t14
                    };
                    m.w_u16(__a, __v);
                }
                {
                    let __a = 0x4be2f4u32;
                    let __v = {
                        {
                            let __a = 0x4be2f5u32;
                            let __v = {
                                let __a = ((m
                                    .r_u32(this.wrapping_add(0x10 /* classJUMP_MAP_TASK::m10 */)))
                                .wrapping_add(
                                    (m.r_i16(this.wrapping_add(0x1a /* classJUMP_MAP_TASK::m1a */))
                                        as u32)
                                        .wrapping_mul(8),
                                ))
                                .wrapping_add(2 /* JUMP_TBL::m2 */);
                                m.r_u8(__a)
                            };
                            m.w_u8(__a, __v);
                        }
                        let __t15: u8 = m.r_u8(0x4be2f5u32);
                        __t15
                    };
                    m.w_u8(__a, __v);
                }
                k = {
                    let __a = ((m.r_u32(this.wrapping_add(0x10 /* classJUMP_MAP_TASK::m10 */)))
                        .wrapping_add(
                            (m.r_i16(this.wrapping_add(0x1a /* classJUMP_MAP_TASK::m1a */)) as u32)
                                .wrapping_mul(8),
                        ))
                    .wrapping_add(6 /* JUMP_TBL::m6 */);
                    m.r_u8(__a)
                };
                if ((m.r_u16(0x4be338u32) as i32) != (k as i32)) {
                    if (({
                        let __t16: u32 = (((k as i32).wrapping_shr(4u32) & 15i32) as u32);
                        chain_to_game_30d9d0__pl_item_lv(m, __t16)
                    } as i32)
                        == 1i32)
                    {
                        if ((((m.r_u16(0x4be338u32) as i32) != 16i32)
                            && ((m.r_u16(0x4be338u32) as i32) != 22i32))
                            && ((m.r_u16(0x4be338u32) as i32) != 23i32))
                        {
                            {
                                let __t17: u32 = 0x551c00u32;
                                let __t18: u8 = m.r_u8(0x4be561u32);
                                let __t19: u8 = 0u8;
                                {
                                    let _ = m.call(
                                        0x2f2190,
                                        &[rt::sx(__t17), __t18 as u64, __t19 as u64],
                                        &[],
                                    );
                                }
                            };
                        }
                    } else {
                        {
                            let __t20: u32 = 0x551c00u32;
                            let __t21: u8 = k;
                            let __t22: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x2f2190,
                                    &[rt::sx(__t20), __t21 as u64, __t22 as u64],
                                    &[],
                                );
                            }
                        };
                    }
                }
                if (({
                    let __a = ((m.r_u32(this.wrapping_add(0x10 /* classJUMP_MAP_TASK::m10 */)))
                        .wrapping_add(
                            (m.r_i16(this.wrapping_add(0x1a /* classJUMP_MAP_TASK::m1a */)) as u32)
                                .wrapping_mul(8),
                        ))
                    .wrapping_add(7 /* JUMP_TBL::m7 */);
                    m.r_i8(__a)
                } as i32)
                    >= 0i32)
                {
                    {
                        let __t23: u32 = 0x551c00u32;
                        let __t24: u16 = {
                            let __a = (m.r_u32(this.wrapping_add(0x10 /* classJUMP_MAP_TASK::m10 */))).wrapping_add((m.r_i16(this.wrapping_add(0x1a /* classJUMP_MAP_TASK::m1a */)) as u32).wrapping_mul(8)) /* JUMP_TBL::m0 */;
                            m.r_u16(__a)
                        };
                        let __t25: u16 = ({
                            let __a = ((m
                                .r_u32(this.wrapping_add(0x10 /* classJUMP_MAP_TASK::m10 */)))
                            .wrapping_add(
                                (m.r_i16(this.wrapping_add(0x1a /* classJUMP_MAP_TASK::m1a */))
                                    as u32)
                                    .wrapping_mul(8),
                            ))
                            .wrapping_add(7 /* JUMP_TBL::m7 */);
                            m.r_i8(__a)
                        } as u16);
                        {
                            let _ =
                                m.call(0x2f24d0, &[rt::sx(__t23), __t24 as u64, __t25 as u64], &[]);
                        }
                    };
                }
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
                        let __t26: u32 = (((m.r_u16(
                            (0x4be200u32.wrapping_add(0x138 /* GAME_DATA::mPl */))
                                .wrapping_add((i as u32).wrapping_mul(0x88)), /* PL_INFO::m0 */
                        ) as i32)
                            .wrapping_shr(4u32)
                            & 15i32) as u32);
                        chain_to_game_30d9d0__pl_item_lv(m, __t26)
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
                m.w_u8(0x4be2fcu32, 0u8);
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
                m.w_u8(this /* classJUMP_MAP_TASK::m0 */, 2u8);
                m.w_u8(this.wrapping_add(1 /* classJUMP_MAP_TASK::m1 */), 0u8);
                m.w_u8(this.wrapping_add(2 /* classJUMP_MAP_TASK::m2 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classJUMP_MAP_TASK::m3 */), 0u8);
            }
            if ({
                let __t27: u32 = 0x503b40u32;
                (m.call(0x21e8e0, &[rt::sx(__t27)], &[]).0 as i32)
            } == 1i32)
            {
                {
                    let __t28: u32 = this;
                    {
                        let _ = m.call(0x30d740, &[rt::sx(__t28)], &[]);
                    }
                };
            }
        }
    }
}

fn chain_to_game_30d9d0__pl_item_lv(m: &mut Mem<'_>, mut k: u32) -> u8 {
    let mut b: bool = false;
    b = {
        let __t1: u32 = k;
        chain_to_game_30d9d0__pl_kind_is_main(m, __t1)
    };
    return ((if b {
        0i32
    } else {
        (if (k == 1u32) { 1i32 } else { 2i32 })
    }) as u8);
}

fn chain_to_game_30d9d0__pl_kind_is_main(m: &mut Mem<'_>, mut k: u32) -> bool {
    let mut b: bool = false;
    b = true;
    if ((k != 0u32) && (k != 3u32)) {
        b = false;
    }
    return b;
}

pub(super) fn run_30d9d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        chain_to_game_30d9d0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classJUMP_MAP_TASK::task_init` at `0x30e1c0` (484 bytes), from `c_jump_map_task/30e1c0_task_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_init_30e1c0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_init_30e1c0_body(&mut m, this)
}

fn task_init_30e1c0_body(m: &mut Mem<'_>, this: u32) {
    let mut ii: i32 = 0i32;
    m.w_u8(this /* classJUMP_MAP_TASK::mRno0 */, 1u8);
    m.w_u8(this.wrapping_add(1 /* classJUMP_MAP_TASK::mRno1 */), 0u8);
    m.w_i16(this.wrapping_add(0x1a /* classJUMP_MAP_TASK::m1a */), 0i16);
    ii = 0i32;
    'l0: loop {
        m.step();
        if !(ii < 16i32) {
            break;
        }
        m.w_i32(
            (this.wrapping_add(0x24 /* classJUMP_MAP_TASK::m24 */))
                .wrapping_add((ii as u32).wrapping_mul(4)),
            (-1i32),
        );
        ii = ii.wrapping_add(1i32);
    }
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
    m.w_i32(0x4ea16cu32, 0i32);
    {
        let __a = this.wrapping_add(8 /* classJUMP_MAP_TASK::mpSpr0 */);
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
        let __a = this.wrapping_add(0xc /* classJUMP_MAP_TASK::mpSpr1 */);
        let __v = {
            let __t10: u32 = 0x4bd6c0u32;
            let __t11: u32 = 0xfacu32;
            let __t12: i32 = 16i32;
            (m.call(
                0x12c6c0,
                &[rt::sx(__t10), rt::sx(__t11), __t12 as i64 as u64],
                &[],
            )
            .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    {
        let __t13: u32 = m.r_u32(this.wrapping_add(8 /* classJUMP_MAP_TASK::mpSpr0 */));
        {
            let _ = m.call(0x335ac0, &[rt::sx(__t13)], &[]);
        }
    };
    {
        let __t14: u32 = m.r_u32(this.wrapping_add(0xc /* classJUMP_MAP_TASK::mpSpr1 */));
        {
            let _ = m.call(0x335ac0, &[rt::sx(__t14)], &[]);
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
    {
        let __t19: u32 = 0x4f0830u32;
        let __t20: u8 = 1u8;
        let __t21: u32 = 3u32;
        {
            let _ = m.call(0x219580, &[rt::sx(__t19), __t20 as u64, rt::sx(__t21)], &[]);
        }
    };
    {
        let __t22: u32 = 0x547280u32;
        {
            let _ = m.call(0x2e6390, &[rt::sx(__t22)], &[]);
        }
    };
    {
        let __t23: u32 = 0x564980u32;
        {
            let _ = m.call(0x3c1ba0, &[rt::sx(__t23)], &[]);
        }
    };
    {
        let __t24: u32 = 0x568840u32;
        {
            let _ = m.call(0x3e55a0, &[rt::sx(__t24)], &[]);
        }
    };
    {
        let __t25: u32 = 0x504cc0u32;
        let __t26: u32 = 4u32;
        {
            let _ = m.call(0x22cf90, &[rt::sx(__t25), rt::sx(__t26)], &[]);
        }
    };
    {
        let __t27: u32 = 0x4bf9c0u32;
        let __t28: u8 = 14u8;
        let __t29: u8 = task_init_30e1c0__lang_get(m);
        {
            let _ = m.call(0x13c030, &[rt::sx(__t27), __t28 as u64, __t29 as u64], &[]);
        }
    };
    {
        let __t30: u32 = m.r_u32(this.wrapping_add(8 /* classJUMP_MAP_TASK::mpSpr0 */));
        let __t34: u32 = {
            let __t31: u32 = 0x4ecd50u32;
            let __t32: u8 = 3u8;
            let __t33: u32 = 0x523u32;
            (m.call(0x12f0a0, &[rt::sx(__t31), __t32 as u64, rt::sx(__t33)], &[])
                .0 as u32)
        };
        {
            let _ = m.call(0x335950, &[rt::sx(__t30), rt::sx(__t34)], &[]);
        }
    };
    {
        let __t35: u32 = m.r_u32(this.wrapping_add(0xc /* classJUMP_MAP_TASK::mpSpr1 */));
        let __t39: u32 = {
            let __t36: u32 = 0x4ecd50u32;
            let __t37: u8 = 3u8;
            let __t38: u32 = 0x1223u32;
            (m.call(0x12f0a0, &[rt::sx(__t36), __t37 as u64, rt::sx(__t38)], &[])
                .0 as u32)
        };
        {
            let _ = m.call(0x335950, &[rt::sx(__t35), rt::sx(__t39)], &[]);
        }
    };
}

fn task_init_30e1c0__lang_get(m: &mut Mem<'_>) -> u8 {
    let mut lang: i32 = 0i32;
    if !(m.r_u8(0x55140fu32) != 0) {
        lang = task_init_30e1c0__lang_sub(m);
    } else {
        lang = 2i32;
    }
    return (lang as u8);
}

fn task_init_30e1c0__lang_sub(m: &mut Mem<'_>) -> i32 {
    let mut l: i32 = 0i32;
    l = (m.r_u8(0x551404u32) as i32);
    if (l == 2i32) {
        return 1i32;
    }
    return l;
}

pub(super) fn run_30e1c0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_init_30e1c0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `Jump_map_task_main` at `0x30e3b0` (384 bytes), from `c_jump_map_task/30e3b0_Jump_map_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn jump_map_task_main_30e3b0(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    jump_map_task_main_30e3b0_body(&mut m)
}

fn jump_map_task_main_30e3b0_body(m: &mut Mem<'_>) {
    m.w_u8(0x555980u32 /* classRESULT_TASK::mRno0 */, 0u8);
    m.w_u8(
        0x555980u32.wrapping_add(1 /* classRESULT_TASK::mRno1 */),
        0u8,
    );
    m.w_u8(
        0x555980u32.wrapping_add(2 /* classRESULT_TASK::mRno2 */),
        0u8,
    );
    m.w_u8(
        0x555980u32.wrapping_add(3 /* classRESULT_TASK::mRno3 */),
        0u8,
    );
    'l0: loop {
        m.step();
        's1: {
            match (m.r_u8(0x555980u32 /* classRESULT_TASK::mRno0 */) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x555980u32;
                        {
                            let _ = m.call(0x30e1c0, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    's2: {
                        match (m.r_u8(0x555980u32.wrapping_add(1 /* classRESULT_TASK::mRno1 */))
                            as i32)
                        {
                            0i32 => {
                                {
                                    let __t2: u32 = 0x555980u32;
                                    {
                                        let _ = m.call(0x30dfe0, &[rt::sx(__t2)], &[]);
                                    }
                                };
                            }
                            1i32 => {
                                {
                                    let __t3: u32 = 0x555980u32;
                                    {
                                        let _ = m.call(0x30dd90, &[rt::sx(__t3)], &[]);
                                    }
                                };
                            }
                            2i32 => {
                                {
                                    let __t4: u32 = 0x555980u32;
                                    {
                                        let _ = m.call(0x30d9d0, &[rt::sx(__t4)], &[]);
                                    }
                                };
                            }
                            _ => {}
                        }
                    }
                }
                _ => {
                    {
                        m.w_u8(0x555980u32 /* classRESULT_TASK::mRno0 */, 0u8);
                        m.w_u8(
                            0x555980u32.wrapping_add(1 /* classRESULT_TASK::mRno1 */),
                            0u8,
                        );
                        m.w_u8(
                            0x555980u32.wrapping_add(2 /* classRESULT_TASK::mRno2 */),
                            0u8,
                        );
                        m.w_u8(
                            0x555980u32.wrapping_add(3 /* classRESULT_TASK::mRno3 */),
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
                        {
                            let __t5: u32 = 0x4bd720u32;
                            let __t6: u32 = 0x144150u32;
                            {
                                let _ = m.call(0x12e1d0, &[rt::sx(__t5), rt::sx(__t6)], &[]);
                            }
                        };
                        break 's1;
                    }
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

pub(super) fn run_30e3b0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        jump_map_task_main_30e3b0_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `jump_map_task_main_30e3b0_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_30e3b0_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_30e3b0_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_30e3b0_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
's1: {
            match (m.r_u8(0x555980u32 /* classRESULT_TASK::mRno0 */) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x555980u32;
                        {
                            let _ = m.call(0x30e1c0, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    's2: {
                        match (m.r_u8(0x555980u32.wrapping_add(1 /* classRESULT_TASK::mRno1 */))
                            as i32)
                        {
                            0i32 => {
                                {
                                    let __t2: u32 = 0x555980u32;
                                    {
                                        let _ = m.call(0x30dfe0, &[rt::sx(__t2)], &[]);
                                    }
                                };
                            }
                            1i32 => {
                                {
                                    let __t3: u32 = 0x555980u32;
                                    {
                                        let _ = m.call(0x30dd90, &[rt::sx(__t3)], &[]);
                                    }
                                };
                            }
                            2i32 => {
                                {
                                    let __t4: u32 = 0x555980u32;
                                    {
                                        let _ = m.call(0x30d9d0, &[rt::sx(__t4)], &[]);
                                    }
                                };
                            }
                            _ => {}
                        }
                    }
                }
                _ => {
                    {
                        m.w_u8(0x555980u32 /* classRESULT_TASK::mRno0 */, 0u8);
                        m.w_u8(
                            0x555980u32.wrapping_add(1 /* classRESULT_TASK::mRno1 */),
                            0u8,
                        );
                        m.w_u8(
                            0x555980u32.wrapping_add(2 /* classRESULT_TASK::mRno2 */),
                            0u8,
                        );
                        m.w_u8(
                            0x555980u32.wrapping_add(3 /* classRESULT_TASK::mRno3 */),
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
                        {
                            let __t5: u32 = 0x4bd720u32;
                            let __t6: u32 = 0x144150u32;
                            {
                                let _ = m.call(0x12e1d0, &[rt::sx(__t5), rt::sx(__t6)], &[]);
                            }
                        };
                        break 's1;
                    }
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
