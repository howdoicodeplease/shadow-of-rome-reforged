//! Draft translations of `c_game_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classGAME_TASK::task_move_clear` at `0x141730` (1088 bytes), from `c_game_task/141730_task_move_clear.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_move_clear_141730(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_move_clear_141730_body(&mut m, this)
}

fn task_move_clear_141730_body(m: &mut Mem<'_>, this: u32) {
    let mut id: u16 = 0u16;
    let mut q: u32 = 0u32;
    if !(m.r_i8(0x4b1bb0u32) != 0) {
        {
            let __a = 0x4b1bacu32;
            let __v = m.r_u32(0x4be2d0u32);
            m.w_u32(__a, __v);
        }
        m.w_i8(0x4b1bb0u32, 1i8);
    }
    if ((m.r_u8(this.wrapping_add(2 /* classGAME_TASK::m2 */)) as i32) == 2i32) {
        's0: {
            match (m.r_u8(this.wrapping_add(3 /* classGAME_TASK::m3 */)) as i32) {
                0i32 => {
                    {
                        let __t1 = this.wrapping_add(3 /* classGAME_TASK::m3 */);
                        {
                            let __a = __t1;
                            let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                            m.w_u8(__a, __v);
                        }
                    }
                    m.w_u8(0x4be305u32, 0u8);
                    {
                        let __a = 0x4be2eau32;
                        let __v = m.r_u16(0x4be2e8u32);
                        m.w_u16(__a, __v);
                    }
                    {
                        let __t2: u32 = 0x4fe920u32;
                        {
                            let _ = m.call(0x1fc100, &[rt::sx(__t2)], &[]);
                        }
                    };
                    {
                        let __t3: u32 = this;
                        {
                            let _ = m.call(0x141b70, &[rt::sx(__t3)], &[]);
                        }
                    };
                    if !((m.r_u32(0x4ea16cu32) & 0x40000000u32) != 0) {
                        {
                            let __t4: u32 = 0x503b40u32;
                            let __t5: u16 = 30u16;
                            let __t6: u32 = 0u32;
                            let __t7: u32 = 0x40000u32;
                            let __t8: u8 = 255u8;
                            let __t9: u32 = 0xfffffdu32;
                            {
                                let _ = m.call(
                                    0x21e780,
                                    &[
                                        rt::sx(__t4),
                                        __t5 as u64,
                                        rt::sx(__t6),
                                        rt::sx(__t7),
                                        __t8 as u64,
                                        rt::sx(__t9),
                                    ],
                                    &[],
                                );
                            }
                        };
                    }
                }
                1i32 => {
                    if (((m.r_i16(0x4be2deu32) as i32) >= 0i32)
                        && ({
                            let __t10: u32 = 0x555680u32;
                            (m.call(0x2f76a0, &[rt::sx(__t10)], &[]).0 as i32)
                        } != 0))
                    {
                        break 's0;
                    }
                    if ({
                        let __t11: u32 = 0x555680u32;
                        (m.call(0x2f7640, &[rt::sx(__t11)], &[]).0 as i32)
                    } != 0)
                    {
                        break 's0;
                    }
                    if ({
                        let __t12: u32 = 0x503b40u32;
                        (m.call(0x21e8e0, &[rt::sx(__t12)], &[]).0 as u32)
                    } != 0)
                    {
                        break 's0;
                    }
                    m.w_u8(0x4ea14bu32, 0u8);
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) & 0xfffdffffu32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __a = 0x4ea188u32;
                        let __v = (m.r_u32(0x4ea188u32) & 0x9e7fffu32);
                        m.w_u32(__a, __v);
                    }
                    {
                        let __a = 0x4ea184u32;
                        let __v = (((m.r_u32(0x4ea188u32) | m.r_u32(0x4ea18cu32))
                            | m.r_u32(0x4ea190u32))
                            | m.r_u32(0x4ea194u32));
                        m.w_u32(__a, __v);
                    }
                    {
                        let __t13: u32 = 0x4e7ce0u32;
                        let __t14: i32 = 1i32;
                        {
                            let _ = m.call(0x1d2bc0, &[rt::sx(__t13), __t14 as i64 as u64], &[]);
                        }
                    };
                    {
                        let __t15: u32 = 0x5558d0u32;
                        {
                            let _ = m.call(0x3083d0, &[rt::sx(__t15)], &[]);
                        }
                    };
                    m.w_u8(this.wrapping_add(1 /* classGAME_TASK::m1 */), 0u8);
                    m.w_u8(this.wrapping_add(2 /* classGAME_TASK::m2 */), 1u8);
                    {
                        let __t16: u32 = 0x551c00u32;
                        {
                            let _ = m.call(0x2f1a90, &[rt::sx(__t16)], &[]);
                        }
                    };
                    if (m.r_u32(this.wrapping_add(0x10 /* classGAME_TASK::mpModel0 */)) != 0) {
                        {
                            let __t17: u32 =
                                m.r_u32(this.wrapping_add(0x10 /* classGAME_TASK::mpModel0 */));
                            {
                                let _ = m.call(0x221b00, &[rt::sx(__t17)], &[]);
                            }
                        };
                    }
                    if (m.r_u32(this.wrapping_add(0x2230 /* classGAME_TASK::mpModel1 */)) != 0) {
                        {
                            let __t18: u32 =
                                m.r_u32(this.wrapping_add(0x2230 /* classGAME_TASK::mpModel1 */));
                            {
                                let _ = m.call(0x221b00, &[rt::sx(__t18)], &[]);
                            }
                        };
                    }
                    {
                        let __t19: u32 = this;
                        {
                            let _ = m.call(0x141f10, &[rt::sx(__t19)], &[]);
                        }
                    };
                }
                _ => {}
            }
        }
    } else {
        's0: {
            let __entry: usize =
                match (m.r_u8(this.wrapping_add(3 /* classGAME_TASK::m3 */)) as i32) {
                    0i32 => 0,
                    1i32 => 1,
                    2i32 => 2,
                    3i32 => 3,
                    _ => 4,
                };
            if __entry <= 0 {
                {
                    let __t20 = this.wrapping_add(3 /* classGAME_TASK::m3 */);
                    {
                        let __a = __t20;
                        let __v = ((m.r_u8(__t20) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_u8(0x4be305u32, 0u8);
                m.w_u32(0x4b1bacu32, 0u32);
                if !((m.r_u32(0x4ea16cu32) & 0x40000000u32) != 0) {
                    {
                        let __t21: u32 = 0x4f0830u32;
                        let __t22: i16 = (-1i16);
                        let __t23: u8 = 255u8;
                        {
                            let _ = m.call(
                                0x2185b0,
                                &[rt::sx(__t21), __t22 as i64 as u64, __t23 as u64],
                                &[],
                            );
                        }
                    };
                    {
                        let __t24: u32 = this;
                        let __t25: i32 = 0i32;
                        {
                            let _ = m.call(0x1412f0, &[rt::sx(__t24), __t25 as i64 as u64], &[]);
                        }
                    };
                }
                {
                    let __t26: u32 = this;
                    {
                        let _ = m.call(0x141b70, &[rt::sx(__t26)], &[]);
                    }
                };
                if (!((m.r_u32(0x4ea16cu32) & 0x800u32) != 0)
                    || (((m.r_u8(0x4be2f9u32) as i32) != 2i32)
                        && ((m.r_u8(0x4be2f9u32) as i32) != 8i32)))
                {
                    {
                        let __t27: u8 = 1u8;
                        {
                            let _ = m.call(0x229d50, &[__t27 as u64], &[]);
                        }
                    };
                }
            }
            if __entry <= 1 {
                if ({
                    let __t28: u32 = 0x551140u32;
                    (m.call(0x2efbe0, &[rt::sx(__t28)], &[]).0 as i32)
                } > 0i32)
                {
                    break 's0;
                }
                if ({
                    let __t29: u32 = 0x555680u32;
                    (m.call(0x2f7640, &[rt::sx(__t29)], &[]).0 as i32)
                } != 0)
                {
                    break 's0;
                }
                {
                    let __t30 = this.wrapping_add(3 /* classGAME_TASK::m3 */);
                    {
                        let __a = __t30;
                        let __v = ((m.r_u8(__t30) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                m.w_u16(0x55134cu32 /* BG_LOAD_QUEUE::mNum */, 0u16);
                if ((m.r_u8(this.wrapping_add(2 /* classGAME_TASK::m2 */)) as i32) == 3i32) {
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) & 0xfffdffffu32);
                        m.w_u32(__a, __v);
                    }
                    m.w_u8(this /* classGAME_TASK::m0 */, 1u8);
                    m.w_u8(this.wrapping_add(1 /* classGAME_TASK::m1 */), 3u8);
                    m.w_u8(this.wrapping_add(2 /* classGAME_TASK::m2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classGAME_TASK::m3 */), 0u8);
                    break 's0;
                }
            }
            if __entry <= 2 {
                {
                    let __t31 = this.wrapping_add(3 /* classGAME_TASK::m3 */);
                    {
                        let __a = __t31;
                        let __v = ((m.r_u8(__t31) as i32).wrapping_add(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                }
                {
                    let __t32: u32 = 0x4bf9c0u32;
                    let __t33: u8 = 1u8;
                    {
                        let _ = m.call(0x13c830, &[rt::sx(__t32), __t33 as u64], &[]);
                    }
                };
                if !(({
                    let __t34: u16 = m.r_u16(0x4be2eau32);
                    (m.call(0x13c930, &[__t34 as u64], &[]).0 as u32)
                } & 0xf00u32)
                    != 0)
                {
                    id = ({
                        let __t35: u16 = m.r_u16(0x4be2eau32);
                        (m.call(0x13c930, &[__t35 as u64], &[]).0 as u32)
                    } as u16);
                    if ((m.r_u16(0x55134cu32 /* BG_LOAD_QUEUE::mNum */) as i32) < 16i32) {
                        q = 0x55134cu32;
                        {
                            let __a = (q.wrapping_add(2 /* BG_LOAD_QUEUE::mFlag */))
                                .wrapping_add((m.r_u16(q /* BG_LOAD_QUEUE::mNum */) as u32));
                            let __v = 0u8;
                            m.w_u8(__a, __v);
                        }
                        {
                            let __a = (q.wrapping_add(0x12 /* BG_LOAD_QUEUE::mId */)).wrapping_add(
                                ({
                                    let __t36 = q /* BG_LOAD_QUEUE::mNum */;
                                    let __t37: u16 = m.r_u16(__t36);
                                    {
                                        let __a = __t36;
                                        let __v =
                                            ((m.r_u16(__t36) as i32).wrapping_add(1i32) as u16);
                                        m.w_u16(__a, __v);
                                    }
                                    __t37
                                } as u32)
                                    .wrapping_mul(2),
                            );
                            let __v = id;
                            m.w_u16(__a, __v);
                        }
                    }
                }
            }
            if __entry <= 3 {
                if ((({
                    let __t38: u32 = 0x551140u32;
                    (m.call(0x2efbe0, &[rt::sx(__t38)], &[]).0 as i32)
                } == 0i32)
                    && ({
                        let __t39: u32 = 0x503b40u32;
                        (m.call(0x21e8e0, &[rt::sx(__t39)], &[]).0 as u32)
                    } == 0u32))
                    && ({
                        let __t40: u32 = 0x555680u32;
                        (m.call(0x2f7640, &[rt::sx(__t40)], &[]).0 as i32)
                    } == 0i32))
                {
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) & 0xfffdffffu32);
                        m.w_u32(__a, __v);
                    }
                    m.w_u8(this /* classGAME_TASK::m0 */, 1u8);
                    m.w_u8(this.wrapping_add(1 /* classGAME_TASK::m1 */), 3u8);
                    m.w_u8(this.wrapping_add(2 /* classGAME_TASK::m2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classGAME_TASK::m3 */), 0u8);
                    {
                        let __t41: u32 = 0x551c00u32;
                        {
                            let _ = m.call(0x2f1a90, &[rt::sx(__t41)], &[]);
                        }
                    };
                    {
                        let __t42: u32 = this;
                        {
                            let _ = m.call(0x141f10, &[rt::sx(__t42)], &[]);
                        }
                    };
                }
                break 's0;
            }
        }
    }
}

pub(super) fn run_141730(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_move_clear_141730_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classGAME_TASK::movie_play_wait` at `0x141f10` (620 bytes), from `c_game_task/141f10_movie_play_wait.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn movie_play_wait_141f10(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    movie_play_wait_141f10_body(&mut m)
}

fn movie_play_wait_141f10_body(m: &mut Mem<'_>) {
    if ((m.r_i16(0x4be2deu32) as i32) < 0i32) {
        return;
    }
    {
        let __t1: u8 = 1u8;
        {
            let _ = m.call(0x229d50, &[__t1 as u64], &[]);
        }
    };
    {
        let __a = 0x4be2dcu32;
        let __v = (m.r_u16(0x4698e0u32) as i16);
        m.w_i16(__a, __v);
    }
    {
        let __a = 0x5558e8u32;
        let __v = m.r_i16(0x4be2deu32);
        m.w_i16(__a, __v);
    }
    if ({
        let __t2: u32 = 0x555680u32;
        (m.call(0x2f76a0, &[rt::sx(__t2)], &[]).0 as i32)
    } != 0)
    {
        {
            let __t3: u32 = 0x555680u32;
            let __t4: u8 = 1u8;
            let __t5: Ps2F32 = Ps2F32::from_bits(0x3f000000) /* 0.5 */;
            {
                let _ = m.call(0x2f76f0, &[rt::sx(__t3), __t4 as u64], &[__t5]);
            }
        };
        'l0: while ({
            let __t6: u32 = 0x555680u32;
            (m.call(0x2f76a0, &[rt::sx(__t6)], &[]).0 as i32)
        } != 0)
        {
            m.step();
            {
                let __t7: u32 = 0x4bd720u32;
                let __t8: u8 = 1u8;
                {
                    let _ = m.call(0x12e190, &[rt::sx(__t7), __t8 as u64], &[]);
                }
            };
        }
    }
    if ({
        let __t9: u32 = 0x4bd720u32;
        let __t10: u32 = 0u32;
        (m.call(0x12e0e0, &[rt::sx(__t9), rt::sx(__t10)], &[]).0 as u32)
    } != 0)
    {
        {
            let __t11: u32 = 0x4bd720u32;
            let __t12: u32 = 0u32;
            {
                let _ = m.call(0x12e110, &[rt::sx(__t11), rt::sx(__t12)], &[]);
            }
        };
    }
    if ({
        let __t13: u32 = 0x4bd720u32;
        let __t14: u32 = 2u32;
        (m.call(0x12e0e0, &[rt::sx(__t13), rt::sx(__t14)], &[]).0 as u32)
    } != 0)
    {
        {
            let __t15: u32 = 0x4bd720u32;
            let __t16: u32 = 2u32;
            {
                let _ = m.call(0x12e110, &[rt::sx(__t15), rt::sx(__t16)], &[]);
            }
        };
    }
    if ({
        let __t17: u32 = 0x4bd720u32;
        let __t18: u32 = 3u32;
        (m.call(0x12e0e0, &[rt::sx(__t17), rt::sx(__t18)], &[]).0 as u32)
    } != 0)
    {
        {
            let __t19: u32 = 0x4bd720u32;
            let __t20: u32 = 3u32;
            {
                let _ = m.call(0x12e110, &[rt::sx(__t19), rt::sx(__t20)], &[]);
            }
        };
    }
    {
        let __t21: u32 = 0x4bd720u32;
        let __t22: u8 = 4u8;
        {
            let _ = m.call(0x12e130, &[rt::sx(__t21), __t22 as u64], &[]);
        }
    };
    {
        let __t23: u32 = 0x4bd720u32;
        let __t24: u8 = 4u8;
        let __t25: u32 = 0x309850u32;
        {
            let _ = m.call(0x12e1f0, &[rt::sx(__t23), __t24 as u64, rt::sx(__t25)], &[]);
        }
    };
    'l0: while ({
        let __t26: u32 = 0x4bd720u32;
        let __t27: u32 = 4u32;
        (m.call(0x12e0e0, &[rt::sx(__t26), rt::sx(__t27)], &[]).0 as u32)
    } != 0)
    {
        m.step();
        {
            let __t28: u32 = 0x4bd720u32;
            let __t29: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t28), __t29 as u64], &[]);
            }
        };
    }
    {
        let __t30: u32 = 0x4bd720u32;
        let __t31: u8 = 4u8;
        {
            let _ = m.call(0x12e130, &[rt::sx(__t30), __t31 as u64], &[]);
        }
    };
    {
        let __t32: u32 = 0x4bd720u32;
        let __t33: u8 = 4u8;
        let __t34: u32 = 0x2f8060u32;
        {
            let _ = m.call(0x12e1f0, &[rt::sx(__t32), __t33 as u64, rt::sx(__t34)], &[]);
        }
    };
    if ({
        let __t35: u32 = 0x4bd720u32;
        let __t36: u32 = 0u32;
        (m.call(0x12e0e0, &[rt::sx(__t35), rt::sx(__t36)], &[]).0 as u32)
    } != 64u32)
    {
        {
            let __t37: u32 = 0x4bd720u32;
            let __t38: u32 = 0u32;
            {
                let _ = m.call(0x12e0f0, &[rt::sx(__t37), rt::sx(__t38)], &[]);
            }
        };
    }
    if ({
        let __t39: u32 = 0x4bd720u32;
        let __t40: u32 = 2u32;
        (m.call(0x12e0e0, &[rt::sx(__t39), rt::sx(__t40)], &[]).0 as u32)
    } != 64u32)
    {
        {
            let __t41: u32 = 0x4bd720u32;
            let __t42: u32 = 2u32;
            {
                let _ = m.call(0x12e0f0, &[rt::sx(__t41), rt::sx(__t42)], &[]);
            }
        };
    }
    if ({
        let __t43: u32 = 0x4bd720u32;
        let __t44: u32 = 3u32;
        (m.call(0x12e0e0, &[rt::sx(__t43), rt::sx(__t44)], &[]).0 as u32)
    } != 64u32)
    {
        {
            let __t45: u32 = 0x4bd720u32;
            let __t46: u32 = 3u32;
            {
                let _ = m.call(0x12e0f0, &[rt::sx(__t45), rt::sx(__t46)], &[]);
            }
        };
    }
    let _ = {
        let __t47: u32 = 0x503b40u32;
        let __t48: u16 = 1u16;
        let __t49: u32 = 0u32;
        let __t50: u32 = 0u32;
        let __t51: u8 = 255u8;
        let __t52: u32 = 0xfffffdu32;
        (m.call(
            0x21e780,
            &[
                rt::sx(__t47),
                __t48 as u64,
                rt::sx(__t49),
                rt::sx(__t50),
                __t51 as u64,
                rt::sx(__t52),
            ],
            &[],
        )
        .0 as i32)
    };
    {
        let __t53: u32 = 0x4bd720u32;
        let __t54: u8 = 1u8;
        {
            let _ = m.call(0x12e190, &[rt::sx(__t53), __t54 as u64], &[]);
        }
    };
}

pub(super) fn run_141f10(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        movie_play_wait_141f10_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

/// `classGAME_TASK::task_move_main` at `0x142180` (1488 bytes), from `c_game_task/142180_task_move_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_move_main_142180(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_move_main_142180_body(&mut m, this)
}

fn task_move_main_142180_body(m: &mut Mem<'_>, this: u32) {
    let mut i: i32 = 0i32;
    let mut no: i32 = 0i32;
    let mut __pc = 0u32;
    'f: loop {
        m.step();
        match __pc {
            0 => {
                if ((m.r_u8(this.wrapping_add(2 /* classGAME_TASK::mMode */)) as i32) == 255i32) {
                    let _ = {
                        let __t1: u32 = 0x53e080u32;
                        (m.call(0x2aba00, &[rt::sx(__t1)], &[]).0 as i32)
                    };
                    let _ = {
                        let __t2: u32 = this;
                        (m.call(0x140c10, &[rt::sx(__t2)], &[]).0 as i32)
                    };
                    return;
                }
                {
                    let __t3: u32 = 0x564980u32;
                    {
                        let _ = m.call(0x3c1b80, &[rt::sx(__t3)], &[]);
                    }
                };
                let _ = {
                    let __t4: u32 = 0x551140u32;
                    (m.call(0x2efbe0, &[rt::sx(__t4)], &[]).0 as i32)
                };
                {
                    let __t5: u32 = 0x4e7ce0u32;
                    {
                        let _ = m.call(0x1d3790, &[rt::sx(__t5)], &[]);
                    }
                };
                {
                    let __t6: u32 = 0x4e69e0u32;
                    let __t7: i32 = (-1i32);
                    {
                        let _ = m.call(0x16eb70, &[rt::sx(__t6), __t7 as i64 as u64], &[]);
                    }
                };
                {
                    let __t8: u32 = 0x4c8a60u32;
                    let __t9: i32 = 1i32;
                    {
                        let _ = m.call(0x145f10, &[rt::sx(__t8), __t9 as i64 as u64], &[]);
                    }
                };
                {
                    let __t10: u32 = 0x4c8ad0u32;
                    let __t11: i32 = 1i32;
                    {
                        let _ = m.call(0x145f10, &[rt::sx(__t10), __t11 as i64 as u64], &[]);
                    }
                };
                {
                    let __t12: u32 = 0x4e7ce0u32;
                    {
                        let _ = m.call(0x1d3710, &[rt::sx(__t12)], &[]);
                    }
                };
                {
                    let __t13: u32 = 0x4e7490u32;
                    {
                        let _ = m.call(0x18fc60, &[rt::sx(__t13)], &[]);
                    }
                };
                {
                    let __t14: u32 = 0x560970u32;
                    {
                        let _ = m.call(0x3bae00, &[rt::sx(__t14)], &[]);
                    }
                };
                {
                    let __t15: u32 = 0x55f960u32;
                    {
                        let _ = m.call(0x384a90, &[rt::sx(__t15)], &[]);
                    }
                };
                if ((m.r_u32(0x4ea16cu32) & 0x40000000u32) == 0u32) {
                    if ((m.r_u32(0x4ea16cu32) & 0x4000u32) == 0u32) {
                        {
                            let __t16: u32 = 0x4ff610u32;
                            {
                                let _ = m.call(0x20db80, &[rt::sx(__t16)], &[]);
                            }
                        };
                    }
                    if (((m.r_u32(0x4ea170u32) & 0x40000000u32) == 0u32)
                        && ((m.r_u32(0x4ea170u32) & 0x80000000u32) == 0u32))
                    {
                        {
                            let __t17: u32 = 0x4b1c08u32;
                            {
                                let _ = m.call(0x172f90, &[rt::sx(__t17)], &[]);
                            }
                        };
                    }
                    {
                        let __t18: u32 = 0x4e6980u32;
                        {
                            let _ = m.call(0x158f60, &[rt::sx(__t18)], &[]);
                        }
                    };
                    {
                        let __t19: u32 = 0x4e69e0u32;
                        let __t20: u8 = 0u8;
                        {
                            let _ = m.call(0x16e400, &[rt::sx(__t19), __t20 as u64], &[]);
                        }
                    };
                }
                if ((m.r_u32(0x4ea170u32) & 0x200000u32) == 0u32) {
                    {
                        let __t21: u32 = 0x4ea0d0u32;
                        {
                            let _ = m.call(0x1e6d60, &[rt::sx(__t21)], &[]);
                        }
                    };
                }
                if ((((m.r_u32(0x4ea170u32) & 0x200000u32) == 0u32)
                    && ((m.r_i8(this.wrapping_add(0x44a8 /* classGAME_TASK::mPlay_time_on */))
                        as i32)
                        != 0i32))
                    && (m.r_i32(this.wrapping_add(0x44a4 /* classGAME_TASK::mPlay_time */))
                        != 0x7fffffffi32))
                {
                    {
                        let __t22 = this.wrapping_add(0x44a4 /* classGAME_TASK::mPlay_time */);
                        {
                            let __a = __t22;
                            let __v = (m.r_i32(__t22)).wrapping_add(1i32);
                            m.w_i32(__a, __v);
                        }
                    }
                }
                if ((m.r_u32(0x4ea16cu32) & 0x40000000u32) != 0u32) {
                    if ({
                        let __t23: u32 = 0x53e080u32;
                        (m.call(0x2aba00, &[rt::sx(__t23)], &[]).0 as i32)
                    } == 1i32)
                    {
                        __pc = 1;
                        continue 'f;
                    }
                    no = {
                        let __t24: u32 = 0x4f57d0u32;
                        let __t25: i32 = 0i32;
                        let __t26: u16 = m.r_u16(0x53e320u32);
                        let __t27: u8 = m.r_u8(0x551407u32);
                        (m.call(
                            0x308990,
                            &[
                                rt::sx(__t24),
                                __t25 as i64 as u64,
                                __t26 as u64,
                                __t27 as u64,
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                    if (no >= 0i32) {
                        let _ = {
                            let __t28: u32 = 0x4f0830u32;
                            let __t29: i16 = (no as i16);
                            let __t30: u8 = 255u8;
                            let __t31: u32 = 0u32;
                            (m.call(
                                0x218760,
                                &[
                                    rt::sx(__t28),
                                    __t29 as i64 as u64,
                                    __t30 as u64,
                                    rt::sx(__t31),
                                ],
                                &[],
                            )
                            .0 as i32)
                        };
                    }
                    {
                        let __t32: u32 = 0x4e69e0u32;
                        let __t33: u8 = 0u8;
                        {
                            let _ = m.call(0x16e400, &[rt::sx(__t32), __t33 as u64], &[]);
                        }
                    };
                    {
                        let __t34: u32 = 0x4e69e0u32;
                        {
                            let _ = m.call(0x16e590, &[rt::sx(__t34)], &[]);
                        }
                    };
                    {
                        let __t35: u32 = 0x4e69e0u32;
                        {
                            let _ = m.call(0x16e490, &[rt::sx(__t35)], &[]);
                        }
                    };
                    {
                        let __t36: u32 = 0x4e69e0u32;
                        {
                            let _ = m.call(0x16e510, &[rt::sx(__t36)], &[]);
                        }
                    };
                    {
                        let __t37: u32 = 0x4e69e0u32;
                        let __t38: u8 = 1u8;
                        {
                            let _ = m.call(0x16e400, &[rt::sx(__t37), __t38 as u64], &[]);
                        }
                    };
                } else {
                    {
                        let __t39: u32 = this;
                        {
                            let _ = m.call(0x140690, &[rt::sx(__t39)], &[]);
                        }
                    };
                    if (((m.r_u32(0x4ea170u32) & 0x40000000u32) == 0u32)
                        && ((m.r_u32(0x4ea170u32) & 0x80000000u32) == 0u32))
                    {
                        {
                            let __t40: u32 = 0x4e7080u32;
                            {
                                let _ = m.call(0x176a90, &[rt::sx(__t40)], &[]);
                            }
                        };
                    }
                    {
                        let __t41: u32 = 0x556c50u32;
                        {
                            let _ = m.call(0x328ba0, &[rt::sx(__t41)], &[]);
                        }
                    };
                    {
                        let __t42: u32 = 0x55f8e0u32;
                        {
                            let _ = m.call(0x37db60, &[rt::sx(__t42)], &[]);
                        }
                    };
                    {
                        let __t43: u32 = 0x4e69e0u32;
                        {
                            let _ = m.call(0x16e870, &[rt::sx(__t43)], &[]);
                        }
                    };
                    {
                        let __t44: u32 = 0x4e69e0u32;
                        {
                            let _ = m.call(0x16e800, &[rt::sx(__t44)], &[]);
                        }
                    };
                    {
                        let __t45: u32 = 0x4e69e0u32;
                        let __t46: u8 = 2u8;
                        {
                            let _ = m.call(0x16e400, &[rt::sx(__t45), __t46 as u64], &[]);
                        }
                    };
                    {
                        let __t47: u32 = 0x4e7ce0u32;
                        {
                            let _ = m.call(0x1d4f40, &[rt::sx(__t47)], &[]);
                        }
                    };
                    {
                        let __t48: u32 = 0x558540u32;
                        {
                            let _ = m.call(0x32fb60, &[rt::sx(__t48)], &[]);
                        }
                    };
                    {
                        let __t49: u32 = 0x4e7ce0u32;
                        {
                            let _ = m.call(0x1d40e0, &[rt::sx(__t49)], &[]);
                        }
                    };
                    {
                        let __t50: u32 = 0x526aa0u32;
                        {
                            let _ = m.call(0x2884f0, &[rt::sx(__t50)], &[]);
                        }
                    };
                    {
                        let __t51: u32 = 0x4e69e0u32;
                        {
                            let _ = m.call(0x16e730, &[rt::sx(__t51)], &[]);
                        }
                    };
                    {
                        let __t52: u32 = 0x4e7ce0u32;
                        {
                            let _ = m.call(0x1d40a0, &[rt::sx(__t52)], &[]);
                        }
                    };
                    {
                        let __t53: u32 = 0x526aa0u32;
                        {
                            let _ = m.call(0x288330, &[rt::sx(__t53)], &[]);
                        }
                    };
                    {
                        let __t54: u32 = 0x4e69e0u32;
                        {
                            let _ = m.call(0x16e660, &[rt::sx(__t54)], &[]);
                        }
                    };
                    {
                        let __t55: u32 = 0x4e7ce0u32;
                        {
                            let _ = m.call(0x1d18a0, &[rt::sx(__t55)], &[]);
                        }
                    };
                    {
                        let __t56: u32 = 0x4e69e0u32;
                        {
                            let _ = m.call(0x16e490, &[rt::sx(__t56)], &[]);
                        }
                    };
                    {
                        let __t57: u32 = 0x4e69e0u32;
                        {
                            let _ = m.call(0x16e510, &[rt::sx(__t57)], &[]);
                        }
                    };
                    {
                        let __t58: u32 = 0x4e69e0u32;
                        {
                            let _ = m.call(0x16e7a0, &[rt::sx(__t58)], &[]);
                        }
                    };
                    {
                        let __t59: u32 = 0x4e69e0u32;
                        {
                            let _ = m.call(0x16e6d0, &[rt::sx(__t59)], &[]);
                        }
                    };
                    {
                        let __t60: u32 = 0x4e69e0u32;
                        {
                            let _ = m.call(0x16e600, &[rt::sx(__t60)], &[]);
                        }
                    };
                    if ((m.r_u32(0x4ea16cu32) & 0x1000000u32) == 0u32) {
                        {
                            let __t61: u32 = this;
                            {
                                let _ = m.call(0x140b60, &[rt::sx(__t61)], &[]);
                            }
                        };
                    }
                    {
                        let __t62: u32 = 0x4e69e0u32;
                        let __t63: u8 = 1u8;
                        {
                            let _ = m.call(0x16e400, &[rt::sx(__t62), __t63 as u64], &[]);
                        }
                    };
                    if ((m.r_u32(0x4ea170u32) & 0x800000u32) == 0u32) {
                        {
                            let __t64: u32 = 0x4e7ce0u32;
                            {
                                let _ = m.call(0x1d37d0, &[rt::sx(__t64)], &[]);
                            }
                        };
                        {
                            let __t65: u32 = 0x55fd00u32;
                            {
                                let _ = m.call(0x3b0010, &[rt::sx(__t65)], &[]);
                            }
                        };
                        {
                            let __t66: u32 = 0x556a10u32;
                            {
                                let _ = m.call(0x316680, &[rt::sx(__t66)], &[]);
                            }
                        };
                    }
                    {
                        let __t67: u32 = 0x4e7ce0u32;
                        {
                            let _ = m.call(0x1d3760, &[rt::sx(__t67)], &[]);
                        }
                    };
                    {
                        let __t68: u32 = 0x523230u32;
                        {
                            let _ = m.call(0x269450, &[rt::sx(__t68)], &[]);
                        }
                    };
                    if (((m.r_u32(0x4ea170u32) & 0x40000000u32) == 0u32)
                        && ((m.r_u32(0x4ea170u32) & 0x80000000u32) == 0u32))
                    {
                        {
                            let __t69: u32 = 0x4b1c08u32;
                            {
                                let _ = m.call(0x172af0, &[rt::sx(__t69)], &[]);
                            }
                        };
                    }
                    {
                        let __t70: u32 = 0x503af0u32;
                        {
                            let _ = m.call(0x212820, &[rt::sx(__t70)], &[]);
                        }
                    };
                }
                let _ = {
                    let __t71: u32 = 0x503b80u32;
                    (m.call(0x226400, &[rt::sx(__t71)], &[]).0 as i32)
                };
                {
                    let __t72: u32 = 0x55f960u32;
                    {
                        let _ = m.call(0x384880, &[rt::sx(__t72)], &[]);
                    }
                };
                {
                    let __t73: u32 = 0x4e7490u32;
                    {
                        let _ = m.call(0x18fc50, &[rt::sx(__t73)], &[]);
                    }
                };
                {
                    let __t74: u32 = 0x4e7490u32;
                    let __t75: u32 = 0u32;
                    {
                        let _ = m.call(0x1eb870, &[rt::sx(__t74), rt::sx(__t75)], &[]);
                    }
                };
                {
                    let __t76: u32 = 0x4e7490u32;
                    {
                        let _ = m.call(0x1eb240, &[rt::sx(__t76)], &[]);
                    }
                };
                {
                    let __t77: u32 = 0x4e7490u32;
                    {
                        let _ = m.call(0x18fb10, &[rt::sx(__t77)], &[]);
                    }
                };
                {
                    let __t78: u32 = 0x560970u32;
                    {
                        let _ = m.call(0x3ba060, &[rt::sx(__t78)], &[]);
                    }
                };
                let _ = {
                    let __t79: u32 = 0x4e8080u32;
                    (m.call(0x1d8330, &[rt::sx(__t79)], &[]).0 as i32)
                };
                if ((m.r_u32(0x4ea16cu32) & 0x40000000u32) == 0u32) {
                    if ((m.r_u32(0x4ea170u32) & 0x8000u32) == 0u32) {
                        {
                            let __t80: u32 = 0x4ff610u32;
                            {
                                let _ = m.call(0x20d160, &[rt::sx(__t80)], &[]);
                            }
                        };
                    }
                    if ((m.r_u32(0x4ea16cu32) & 0x4000u32) == 0u32) {
                        {
                            let __t81: u32 = 0x4ff610u32;
                            {
                                let _ = m.call(0x20c230, &[rt::sx(__t81)], &[]);
                            }
                        };
                    }
                }
                {
                    let __t82: u32 = 0x568960u32;
                    {
                        let _ = m.call(0x3f31b0, &[rt::sx(__t82)], &[]);
                    }
                };
                {
                    let __t83: u32 = 0x564980u32;
                    {
                        let _ = m.call(0x3c1a80, &[rt::sx(__t83)], &[]);
                    }
                };
                let _ = {
                    let __t84: u32 = 0x547280u32;
                    (m.call(0x2e5460, &[rt::sx(__t84)], &[]).0 as i32)
                };
                {
                    let __t85: u32 = 0x55f7d0u32;
                    {
                        let _ = m.call(0x3620c0, &[rt::sx(__t85)], &[]);
                    }
                };
                i = 0i32;
                'l0: loop {
                    m.step();
                    if !(i < (m.r_u8(this.wrapping_add(off!(classGAME_TASK, mScr_num))) as i32)) {
                        break;
                    }
                    {
                        let __t86: u32 = ((this.wrapping_add((i as u32).wrapping_mul(0x2220)))
                            .wrapping_add(0x200 /* GAME_TASK_SCR::Ot */))
                        .wrapping_add((m.r_u8(0x4ea14au32) as u32).wrapping_mul(0x1010));
                        let __t87: u32 = 0x101u32;
                        {
                            let _ = m.call(0x1e8120, &[rt::sx(__t86), rt::sx(__t87)], &[]);
                        }
                    };
                    {
                        let __t88: u32 = (this.wrapping_add((i as u32).wrapping_mul(0x2220)))
                            .wrapping_add(0x10 /* GAME_TASK_SCR::Scr */);
                        let __t89: u32 = (i as u32);
                        {
                            let _ = m.call(0x223e30, &[rt::sx(__t88), rt::sx(__t89)], &[]);
                        }
                    };
                    {
                        let __t90: u32 = (this.wrapping_add((i as u32).wrapping_mul(0x2220)))
                            .wrapping_add(0x10 /* GAME_TASK_SCR::Scr */);
                        {
                            let _ = m.call(0x223a90, &[rt::sx(__t90)], &[]);
                        }
                    };
                    i = i.wrapping_add(1i32);
                }
                {
                    let __t91: u32 = 0x4d3b70u32;
                    {
                        let _ = m.call(0x1497d0, &[rt::sx(__t91)], &[]);
                    }
                };
                {
                    let __t92: u32 = 0x4d3b70u32;
                    {
                        let _ = m.call(0x1494b0, &[rt::sx(__t92)], &[]);
                    }
                };
                __pc = 1;
            }
            _ => {
                if ({
                    let __t93: u32 = this;
                    (m.call(0x140c10, &[rt::sx(__t93)], &[]).0 as i32)
                } == 0i32)
                {
                    {
                        let __t94: u32 = this;
                        {
                            let _ = m.call(0x141110, &[rt::sx(__t94)], &[]);
                        }
                    };
                }
                return;
            }
        }
    }
}

pub(super) fn run_142180(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_move_main_142180_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classGAME_TASK, mScr_num) == 0x9);
};

/// `classGAME_TASK::task_move_init` at `0x142750` (2248 bytes), from `c_game_task/142750_task_move_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_move_init_142750(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_move_init_142750_body(&mut m, this)
}

fn task_move_init_142750_body(m: &mut Mem<'_>, this: u32) {
    let mut pEv: u32 = 0u32;
    let mut pInfo: u32 = 0u32;
    let mut pBgm: u32 = 0u32;
    let mut i: i32 = 0i32;
    let mut c: i32 = 0i32;
    let mut pGd: u32 = 0u32;
    let mut j: i32 = 0i32;
    m.w_u16(this.wrapping_add(0x449e /* classGAME_TASK::m449e */), 0u16);
    m.w_u8(0x4be2dau32, 0u8);
    m.w_i16(0x4be2deu32, (-1i16));
    {
        let __t1: u32 = 0x551c00u32;
        {
            let _ = m.call(0x2f17f0, &[rt::sx(__t1)], &[]);
        }
    };
    {
        let __t2: u32 = 0x4e69e0u32;
        {
            let _ = m.call(0x16f5a0, &[rt::sx(__t2)], &[]);
        }
    };
    {
        let __a = 0x4e6e70u32;
        let __v = ((if ((m.r_u16(0x4be2e8u32) as i32) == 1i32) {
            4i32
        } else {
            1i32
        }) as i8);
        m.w_i8(__a, __v);
    }
    {
        let __t3: u32 = 0x4f57f0u32;
        {
            let _ = m.call(0x350f50, &[rt::sx(__t3)], &[]);
        }
    };
    {
        let __t4: u32 = 0x4b1c08u32;
        {
            let _ = m.call(0x172fa0, &[rt::sx(__t4)], &[]);
        }
    };
    {
        let __t5: u32 = 0x4e7080u32;
        {
            let _ = m.call(0x176b30, &[rt::sx(__t5)], &[]);
        }
    };
    {
        let __t6: u32 = 0x556c50u32;
        {
            let _ = m.call(0x328bc0, &[rt::sx(__t6)], &[]);
        }
    };
    if ((m.r_u8(this.wrapping_add(0x4498 /* classGAME_TASK::m4498 */)) as i32) == 0i32) {
        {
            let __t7: u32 = 0x4e7490u32;
            let __t8: u32 = 0u32;
            {
                let _ = m.call(0x18fce0, &[rt::sx(__t7), rt::sx(__t8)], &[]);
            }
        };
    } else {
        {
            let __t9: u32 = 0x4e7490u32;
            let __t10: u32 = 1u32;
            {
                let _ = m.call(0x18fce0, &[rt::sx(__t9), rt::sx(__t10)], &[]);
            }
        };
    }
    {
        let __t11: u32 = 0x53e080u32;
        {
            let _ = m.call(0x2abce0, &[rt::sx(__t11)], &[]);
        }
    };
    if (({
        pEv = (m.call(0x1e63a0, &[], &[]).0 as u32);
        let __t12: u32 = pEv;
        __t12
    } as u32)
        != 0u32)
    {
        c = (m.r_u8(pEv.wrapping_add(9 /* EVENT_PRC_TBL::m9 */)) as i32);
        if (c != 0) {
            if ((c & 128i32) == 0i32) {
                {
                    let __t13: u32 = 0x551c00u32;
                    let __t14: u8 = (c as u8);
                    {
                        let _ = m.call(0x2f1ea0, &[rt::sx(__t13), __t14 as u64], &[]);
                    }
                };
            } else {
                {
                    let __t15: u32 = 0x5542c0u32;
                    {
                        let _ = m.call(0x2f1e80, &[rt::sx(__t15)], &[]);
                    }
                };
            }
        }
        if ((m.r_u8(pEv.wrapping_add(8 /* EVENT_PRC_TBL::m8 */)) as i32) == 1i32) {
            m.w_u8(this.wrapping_add(1 /* classGAME_TASK::m1 */), 1u8);
            m.w_u8(this.wrapping_add(2 /* classGAME_TASK::m2 */), 255u8);
            m.w_u8(this.wrapping_add(3 /* classGAME_TASK::m3 */), 0u8);
            return;
        }
    }
    if ((m.r_u8(this.wrapping_add(0x4498 /* classGAME_TASK::m4498 */)) as i32) == 0i32) {
        m.w_u8(this.wrapping_add(0x4498 /* classGAME_TASK::m4498 */), 1u8);
        m.w_u8(this.wrapping_add(0x44a9 /* classGAME_TASK::m44a9 */), 0u8);
        m.w_u8(this.wrapping_add(0x44aa /* classGAME_TASK::m44aa */), 0u8);
        m.w_u8(this.wrapping_add(0x44ab /* classGAME_TASK::m44ab */), 0u8);
        m.w_u8(this.wrapping_add(9 /* classGAME_TASK::m9 */), 0u8);
        m.w_i32(
            this.wrapping_add(0x10 /* classGAME_TASK::mScene */), /* __anon_rec1::mScr_w */
            0i32,
        );
        m.w_i32((this.wrapping_add(0x10 /* classGAME_TASK::mScene */)).wrapping_add(0x2220) /* __anon_rec1::mScr_w */, 0i32);
        m.w_u8(0x4be30au32, 0u8);
        {
            let __a = 0x4be308u32;
            let __v = m.r_u16(0x4be2e8u32);
            m.w_u16(__a, __v);
        }
        {
            let __a = 0x4ea16cu32;
            let __v = (m.r_u32(0x4ea16cu32) & 0xfffffff7u32);
            m.w_u32(__a, __v);
        }
        {
            let __a = 0x4ea16cu32;
            let __v = (m.r_u32(0x4ea16cu32) & 0xfffffffbu32);
            m.w_u32(__a, __v);
        }
        {
            let __a = 0x4ea16cu32;
            let __v = (m.r_u32(0x4ea16cu32) & 0xfffffffeu32);
            m.w_u32(__a, __v);
        }
        {
            let __t16: u32 = 0x4bf9c0u32;
            let __t17: u8 = 1u8;
            {
                let _ = m.call(0x13c830, &[rt::sx(__t16), __t17 as u64], &[]);
            }
        };
        {
            let _ = m.call(0x144910, &[], &[]);
        };
        {
            let __t18: u32 = 0x4bd8c0u32;
            let __t19: u32 = 0x4c8a60u32;
            let __t20: u32 = 0x0u32;
            {
                let _ = m.call(
                    0x154f90,
                    &[rt::sx(__t18), rt::sx(__t19), rt::sx(__t20)],
                    &[],
                );
            }
        };
        {
            let __t21: u32 = 0x4bd960u32;
            let __t22: u32 = 0x4c8ad0u32;
            let __t23: u32 = 0x0u32;
            {
                let _ = m.call(
                    0x154f90,
                    &[rt::sx(__t21), rt::sx(__t22), rt::sx(__t23)],
                    &[],
                );
            }
        };
        {
            let __t24: u32 = 0x4e7ce0u32;
            {
                let _ = m.call(0x1d71f0, &[rt::sx(__t24)], &[]);
            }
        };
        {
            let __t25: u32 = 0x558540u32;
            {
                let _ = m.call(0x32fde0, &[rt::sx(__t25)], &[]);
            }
        };
        {
            let __t26: u32 = 0x556a10u32;
            {
                let _ = m.call(0x3179c0, &[rt::sx(__t26)], &[]);
            }
        };
        {
            let __t27: u32 = 0x523bd0u32;
            {
                let _ = m.call(0x26b470, &[rt::sx(__t27)], &[]);
            }
        };
        {
            let __t28: u32 = 0x503af0u32;
            {
                let _ = m.call(0x212b60, &[rt::sx(__t28)], &[]);
            }
        };
        {
            let __t29: u32 = 0x503b00u32;
            {
                let _ = m.call(0x212b60, &[rt::sx(__t29)], &[]);
            }
        };
        {
            let __t30: u32 = 0x55f830u32;
            {
                let _ = m.call(0x36eba0, &[rt::sx(__t30)], &[]);
            }
        };
        {
            let __t31: u32 = 0x5558d0u32;
            {
                let _ = m.call(0x308980, &[rt::sx(__t31)], &[]);
            }
        };
        {
            let __t32: u32 = 0x545210u32;
            {
                let _ = m.call(0x2b16f0, &[rt::sx(__t32)], &[]);
            }
        };
        let _ = {
            let __t33: u32 = 0x4e8080u32;
            (m.call(0x1d86a0, &[rt::sx(__t33)], &[]).0 as i32)
        };
        {
            let __t34: u32 = 0x4b1d70u32;
            {
                let _ = m.call(0x2a7770, &[rt::sx(__t34)], &[]);
            }
        };
        {
            let __t35: u32 = 0x4b1f40u32;
            {
                let _ = m.call(0x39f560, &[rt::sx(__t35)], &[]);
            }
        };
        {
            let __t36: u32 = 0x55fd00u32;
            {
                let _ = m.call(0x3b0c90, &[rt::sx(__t36)], &[]);
            }
        };
        {
            let __t37: u32 = 0x4e7080u32;
            {
                let _ = m.call(0x176ae0, &[rt::sx(__t37)], &[]);
            }
        };
        {
            let __t38: u32 = 0x4b1bf8u32;
            {
                let _ = m.call(0x158ba0, &[rt::sx(__t38)], &[]);
            }
        };
        let _ = {
            let __t39: u32 = 0x4b1e38u32;
            (m.call(0x31c7f0, &[rt::sx(__t39)], &[]).0 as i32)
        };
        {
            let __t40: u32 = 0x4ecd50u32;
            let __t41: u8 = 3u8;
            {
                let _ = m.call(0x12feb0, &[rt::sx(__t40), __t41 as u64], &[]);
            }
        };
        {
            let __t42: u32 = 0x4ecd50u32;
            let __t43: u8 = 3u8;
            {
                let _ = m.call(0x12ffa0, &[rt::sx(__t42), __t43 as u64], &[]);
            }
        };
        {
            let __a = 0x4ea168u32;
            let __v = (m.r_u32(0x4ea168u32) & 0xffefffffu32);
            m.w_u32(__a, __v);
        }
        {
            let __t44: u32 = 0x4ecd50u32;
            let __t45: u8 = 4u8;
            {
                let _ = m.call(0x12feb0, &[rt::sx(__t44), __t45 as u64], &[]);
            }
        };
        {
            let __t46: u32 = 0x4ecd50u32;
            let __t47: u8 = 4u8;
            {
                let _ = m.call(0x12ffa0, &[rt::sx(__t46), __t47 as u64], &[]);
            }
        };
        {
            let __a = 0x4ea168u32;
            let __v = (m.r_u32(0x4ea168u32) & 0xfff7ffffu32);
            m.w_u32(__a, __v);
        }
        {
            let __t48: u32 = 0x4ecd50u32;
            let __t49: u8 = 5u8;
            {
                let _ = m.call(0x12feb0, &[rt::sx(__t48), __t49 as u64], &[]);
            }
        };
        {
            let __t50: u32 = 0x4ecd50u32;
            let __t51: u8 = 5u8;
            {
                let _ = m.call(0x12ffa0, &[rt::sx(__t50), __t51 as u64], &[]);
            }
        };
        {
            let __a = 0x4ea168u32;
            let __v = (m.r_u32(0x4ea168u32) & 0xfffbffffu32);
            m.w_u32(__a, __v);
        }
        {
            let __t52: u32 = 0x4ecd50u32;
            let __t53: u8 = 6u8;
            {
                let _ = m.call(0x12feb0, &[rt::sx(__t52), __t53 as u64], &[]);
            }
        };
        {
            let __t54: u32 = 0x4ecd50u32;
            let __t55: u8 = 6u8;
            {
                let _ = m.call(0x12ffa0, &[rt::sx(__t54), __t55 as u64], &[]);
            }
        };
        {
            let __a = 0x4ea168u32;
            let __v = (m.r_u32(0x4ea168u32) & 0xfffdffffu32);
            m.w_u32(__a, __v);
        }
        {
            let __t56: u32 = 0x4ecd50u32;
            let __t57: u8 = 7u8;
            {
                let _ = m.call(0x12feb0, &[rt::sx(__t56), __t57 as u64], &[]);
            }
        };
        {
            let __t58: u32 = 0x4ecd50u32;
            let __t59: u8 = 7u8;
            {
                let _ = m.call(0x12ffa0, &[rt::sx(__t58), __t59 as u64], &[]);
            }
        };
        {
            let __a = 0x4ea168u32;
            let __v = (m.r_u32(0x4ea168u32) & 0xfffeffffu32);
            m.w_u32(__a, __v);
        }
        {
            let __t60: u32 = 0x4ecd50u32;
            let __t61: u8 = 8u8;
            {
                let _ = m.call(0x12feb0, &[rt::sx(__t60), __t61 as u64], &[]);
            }
        };
        {
            let __t62: u32 = 0x4ecd50u32;
            let __t63: u8 = 8u8;
            {
                let _ = m.call(0x12ffa0, &[rt::sx(__t62), __t63 as u64], &[]);
            }
        };
        {
            let __a = 0x4ea168u32;
            let __v = (m.r_u32(0x4ea168u32) & 0xffff7fffu32);
            m.w_u32(__a, __v);
        }
        {
            let __t64: u32 = 0x4ecd50u32;
            let __t65: u8 = 9u8;
            {
                let _ = m.call(0x12feb0, &[rt::sx(__t64), __t65 as u64], &[]);
            }
        };
        {
            let __t66: u32 = 0x4ecd50u32;
            let __t67: u8 = 9u8;
            {
                let _ = m.call(0x12ffa0, &[rt::sx(__t66), __t67 as u64], &[]);
            }
        };
        {
            let __t68: u32 = 0x4bf9c0u32;
            {
                let _ = m.call(0x13c740, &[rt::sx(__t68)], &[]);
            }
        };
        {
            let __t69: u32 = 0x4d3b70u32;
            {
                let _ = m.call(0x1497c0, &[rt::sx(__t69)], &[]);
            }
        };
        m.w_u8(this.wrapping_add(0x44a8 /* classGAME_TASK::m44a8 */), 0u8);
        if ((m.r_u16(0x4be2eeu32) as i32) != (m.r_u16(0x4be2e8u32) as i32)) {
            {
                let __a = 0x4be2f0u32;
                let __v = m.r_u16(0x4be2eeu32);
                m.w_u16(__a, __v);
            }
            if (({
                let __a = 0x434570u32.wrapping_add((m.r_i16(0x4be354u32) as u32).wrapping_mul(8));
                m.r_u64(__a)
            } & 0x400000000000000u64)
                != 0)
            {
                m.w_i16(0x4be354u32, (-1i16));
            }
        }
        if (m.r_u8(this.wrapping_add(0x4499 /* classGAME_TASK::m4499 */)) != 0) {
            m.w_u8(this.wrapping_add(0x4499 /* classGAME_TASK::m4499 */), 0u8);
            {
                let __t70: u32 = 0x4bd6f0u32;
                let __t71: u32 = 0xa90000u32;
                let __t72: u32 = 0xa0000u32;
                {
                    let _ = m.call(
                        0x12c7d0,
                        &[rt::sx(__t70), rt::sx(__t71), rt::sx(__t72)],
                        &[],
                    );
                }
            };
            {
                let __t73: u32 = 0x523bd0u32;
                {
                    let _ = m.call(0x26b480, &[rt::sx(__t73)], &[]);
                }
            };
            {
                let __t74: u32 = 0x526f20u32;
                {
                    let _ = m.call(0x28bdb0, &[rt::sx(__t74)], &[]);
                }
            };
            {
                let __t75: u32 = 0x4bf9c0u32;
                let __t76: u32 = (m.r_u16(0x4be2e8u32) as u32);
                {
                    let _ = m.call(0x13b970, &[rt::sx(__t75), rt::sx(__t76)], &[]);
                }
            };
            {
                let __t77: u32 = 0x526f20u32;
                {
                    let _ = m.call(0x28baf0, &[rt::sx(__t77)], &[]);
                }
            };
            let _ = {
                let __t78: u32 = 0x4ea0d0u32;
                (m.call(0x1e65e0, &[rt::sx(__t78)], &[]).0 as i32)
            };
            {
                let __t79: u32 = 0x552250u32;
                let __t80: i32 = 0i32;
                let __t81: u32 = 8u32;
                {
                    let _ = m.call(
                        0x125d58,
                        &[rt::sx(__t79), __t80 as i64 as u64, rt::sx(__t81)],
                        &[],
                    );
                }
            };
            {
                let __t82: u32 = 0x552548u32;
                let __t83: i32 = 0i32;
                let __t84: u32 = 8u32;
                {
                    let _ = m.call(
                        0x125d58,
                        &[rt::sx(__t82), __t83 as i64 as u64, rt::sx(__t84)],
                        &[],
                    );
                }
            };
        }
        {
            let __t85: u32 = 0x4e7ce0u32;
            {
                let _ = m.call(0x1d35a0, &[rt::sx(__t85)], &[]);
            }
        };
        {
            j = 0i32;
            if (j < (m.r_i8(0x4e6e70u32) as i32)) {
                pGd = 0x4be200u32;
                'l0: loop {
                    m.step();
                    'c0: {
                        {
                            let __t86: u32 = 0x4bf9c0u32;
                            let __t87: u8 = m.r_u8(
                                pGd.wrapping_add(0x138 /* GAME_DATA::mPl */), /* PL_INFO::m0 */
                            );
                            let __t88: u8 = m.r_u8(
                                (pGd.wrapping_add(0x138 /* GAME_DATA::mPl */))
                                    .wrapping_add(4 /* PL_INFO::m4 */),
                            );
                            {
                                let _ = m.call(
                                    0x13bdc0,
                                    &[rt::sx(__t86), __t87 as u64, __t88 as u64],
                                    &[],
                                );
                            }
                        };
                        j = j.wrapping_add(1i32);
                        pGd = pGd.wrapping_add(0x88);
                    }
                    if !(j < (m.r_i8(0x4e6e70u32) as i32)) {
                        break;
                    }
                }
            }
        }
        {
            let __t89: u32 = 0x551140u32;
            {
                let _ = m.call(0x2efdc0, &[rt::sx(__t89)], &[]);
            }
        };
        {
            let __t90: u32 = 0x4bf9c0u32;
            let __t91: u32 = (m.r_u16(0x4be2e8u32) as u32);
            {
                let _ = m.call(0x13bbc0, &[rt::sx(__t90), rt::sx(__t91)], &[]);
            }
        };
        {
            let __t92: u32 = 0x4bf9c0u32;
            let __t93: u32 = (m.r_u16(0x4be2e8u32) as u32);
            let __t94: u32 = (m.r_i16(0x4be2e0u32) as u32);
            {
                let _ = m.call(
                    0x13bb30,
                    &[rt::sx(__t92), rt::sx(__t93), rt::sx(__t94)],
                    &[],
                );
            }
        };
        let _ = {
            let __t95: u32 = 0x4d3610u32;
            let __t96: u16 = m.r_u16(0x4be2e8u32);
            (m.call(0x14d510, &[rt::sx(__t95), __t96 as u64], &[]).0 as i32)
        };
        {
            let __t97: u32 = 0x523230u32;
            let __t98: u32 =
                (if (m.r_i32(0x4bf9c0u32.wrapping_add(0xc8 /* classRESOURCE::mc8 */)) == 0i32) {
                    0x0u32
                } else {
                    m.r_u32(0x4bf9c0u32.wrapping_add(0x48 /* classRESOURCE::m48 */))
                });
            {
                let _ = m.call(0x26b130, &[rt::sx(__t97), rt::sx(__t98)], &[]);
            }
        };
        m.w_i16(
            0x4e7ce0u32.wrapping_add(0x14 /* classENEMY_MAN::m14 */),
            0i16,
        );
        m.w_i32(
            0x4e7ce0u32.wrapping_add(0x18 /* classENEMY_MAN::m18 */),
            0i32,
        );
        m.w_u8(this.wrapping_add(0x449d /* classGAME_TASK::m449d */), 0u8);
        m.w_u8(this.wrapping_add(0x449c /* classGAME_TASK::m449c */), 0u8);
        m.w_u8(this.wrapping_add(0x449b /* classGAME_TASK::m449b */), 0u8);
        m.w_u8(this.wrapping_add(0x449a /* classGAME_TASK::m449a */), 0u8);
        {
            let __t99: u32 = 0x55f960u32;
            {
                let _ = m.call(0x384c20, &[rt::sx(__t99)], &[]);
            }
        };
    }
    pEv = {
        let __t100: i16 = (m.r_u16(0x4be2e8u32) as i16);
        let __t101: i16 = m.r_i16(0x4be2e0u32);
        (m.call(0x1e6320, &[__t100 as i64 as u64, __t101 as i64 as u64], &[])
            .0 as u32)
    };
    if (!(pEv != 0)
        || !(((m.r_u8(pEv.wrapping_add(8 /* EVENT_PRC_TBL::m8 */)) as i32) & 3i32) != 0))
    {
        m.w_i16(0x552678u32, (-1i16));
        m.w_i16(0x55267au32, (-1i16));
        pInfo = (m.call(0x1e6500, &[], &[]).0 as u32);
        if (pInfo != 0) {
            pBgm = 0x460a90u32.wrapping_add(
                (m.r_i8(pInfo.wrapping_add(0xc /* SCENE_INFO_TBL::mc */)) as u32).wrapping_mul(8),
            );
            if ((m.r_i16(pBgm /* SCENE_BGM::mNo0 */) as i32) >= 0i32) {
                {
                    let __a = 0x552678u32;
                    let __v = m.r_i16(pBgm /* SCENE_BGM::mNo0 */);
                    m.w_i16(__a, __v);
                }
                {
                    let __a = 0x552680u32;
                    let __v = {
                        let __a = pBgm.wrapping_add(2 /* SCENE_BGM::mVol0 */);
                        m.r_u16(__a)
                    };
                    m.w_u16(__a, __v);
                }
                {
                    let __t102: u32 = 0x555680u32;
                    let __t103: u8 = 0u8;
                    let __t104: u8 = 8u8;
                    let __t105: u16 = (m.r_i16(pBgm /* SCENE_BGM::mNo0 */) as u16);
                    let __t106: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                    let __t107: u16 = {
                        let __a = pBgm.wrapping_add(2 /* SCENE_BGM::mVol0 */);
                        m.r_u16(__a)
                    };
                    let __t108: u32 = 0x0u32;
                    {
                        let _ = m.call(
                            0x2f7920,
                            &[
                                rt::sx(__t102),
                                __t103 as u64,
                                __t104 as u64,
                                __t105 as u64,
                                __t107 as u64,
                                rt::sx(__t108),
                            ],
                            &[__t106],
                        );
                    }
                };
            }
            if (({
                let __a = pBgm.wrapping_add(4 /* SCENE_BGM::mNo1 */);
                m.r_i16(__a)
            } as i32)
                >= 0i32)
            {
                {
                    let __a = 0x55267au32;
                    let __v = {
                        let __a = pBgm.wrapping_add(4 /* SCENE_BGM::mNo1 */);
                        m.r_i16(__a)
                    };
                    m.w_i16(__a, __v);
                }
                {
                    let __a = 0x552682u32;
                    let __v = {
                        let __a = pBgm.wrapping_add(6 /* SCENE_BGM::mVol1 */);
                        m.r_u16(__a)
                    };
                    m.w_u16(__a, __v);
                }
                {
                    let __t109: u32 = 0x555680u32;
                    let __t110: u8 = 1u8;
                    let __t111: u8 = 8u8;
                    let __t112: u16 = ({
                        let __a = pBgm.wrapping_add(4 /* SCENE_BGM::mNo1 */);
                        m.r_i16(__a)
                    } as u16);
                    let __t113: Ps2F32 = Ps2F32::from_bits(0x00000000) /* 0.0 */;
                    let __t114: u16 = {
                        let __a = pBgm.wrapping_add(6 /* SCENE_BGM::mVol1 */);
                        m.r_u16(__a)
                    };
                    let __t115: u32 = 0x0u32;
                    {
                        let _ = m.call(
                            0x2f7920,
                            &[
                                rt::sx(__t109),
                                __t110 as u64,
                                __t111 as u64,
                                __t112 as u64,
                                __t114 as u64,
                                rt::sx(__t115),
                            ],
                            &[__t113],
                        );
                    }
                };
            }
        }
    }
    {
        let __t116: u32 = 0x558540u32;
        {
            let _ = m.call(0x32fdc0, &[rt::sx(__t116)], &[]);
        }
    };
    {
        let __t117: u32 = 0x4e7ce0u32;
        {
            let _ = m.call(0x1d6e30, &[rt::sx(__t117)], &[]);
        }
    };
    m.w_u32(0x4f57e4u32, 0u32);
    m.w_u32(0x4f57e0u32, 0u32);
    {
        let __t118: u32 = 0x55f8e0u32;
        let __t119: u8 = 0u8;
        {
            let _ = m.call(0x37de20, &[rt::sx(__t118), __t119 as u64], &[]);
        }
    };
    {
        let __t120: u32 = 0x5558d0u32;
        {
            let _ = m.call(0x308920, &[rt::sx(__t120)], &[]);
        }
    };
    {
        let __t121: u32 = 0x4bf9c0u32;
        {
            let _ = m.call(0x13ac40, &[rt::sx(__t121)], &[]);
        }
    };
    {
        let __t122: u32 = 0x4ea0d0u32;
        {
            let _ = m.call(0x1e7250, &[rt::sx(__t122)], &[]);
        }
    };
    {
        let __t123: u32 = 0x4c8b40u32;
        {
            let _ = m.call(0x147590, &[rt::sx(__t123)], &[]);
        }
    };
    {
        let __t124: u32 = 0x523230u32;
        let __t125: u32 = 0x4c8b40u32;
        {
            let _ = m.call(0x26b0e0, &[rt::sx(__t124), rt::sx(__t125)], &[]);
        }
    };
    {
        let _ = m.call(0x1447e0, &[], &[]);
    };
    {
        let __t126: u32 = 0x4ff610u32;
        {
            let _ = m.call(0x20db90, &[rt::sx(__t126)], &[]);
        }
    };
    {
        let __t127: u32 = 0x4bd8c0u32;
        let __t128: u32 = 0x4c8a60u32;
        let __t129: u32 = 0x0u32;
        {
            let _ = m.call(
                0x154f90,
                &[rt::sx(__t127), rt::sx(__t128), rt::sx(__t129)],
                &[],
            );
        }
    };
    {
        let __t130: u32 = 0x4c8a60u32;
        let __t131: i32 = 0i32;
        {
            let _ = m.call(0x145f10, &[rt::sx(__t130), __t131 as i64 as u64], &[]);
        }
    };
    {
        let __t132: u32 = 0x4c8ad0u32;
        let __t133: i32 = 0i32;
        {
            let _ = m.call(0x145f10, &[rt::sx(__t132), __t133 as i64 as u64], &[]);
        }
    };
    m.w_f32(0x4e4818u32, Ps2F32::from_bits(0x3f800000) /* 1.0 */);
    m.w_u32(0x4e4810u32, 0xffffffu32);
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < (m.r_u8(this.wrapping_add(9 /* classGAME_TASK::m9 */)) as i32)) {
            break;
        }
        {
            let __t134: u32 = (this.wrapping_add(0x10 /* classGAME_TASK::mScene */)).wrapping_add((i as u32).wrapping_mul(0x2220)) /* __anon_rec1::mScr */;
            {
                let _ = m.call(0x223a60, &[rt::sx(__t134)], &[]);
            }
        };
        i = i.wrapping_add(1i32);
    }
    m.w_u8(this.wrapping_add(1 /* classGAME_TASK::m1 */), 1u8);
    m.w_u8(this.wrapping_add(3 /* classGAME_TASK::m3 */), 0u8);
    m.w_u8(this.wrapping_add(2 /* classGAME_TASK::m2 */), 0u8);
    m.w_u8(0x4be307u32, 0u8);
    if ((m.r_u32(0x4ea16cu32) & 0x40000000u32) == 0u32) {
        let _ = {
            let __t135: u32 = 0x503b40u32;
            let __t136: u16 = 30u16;
            let __t137: u32 = 0u32;
            let __t138: u32 = 0u32;
            let __t139: u8 = 255u8;
            let __t140: u32 = 0xfffffdu32;
            (m.call(
                0x21e680,
                &[
                    rt::sx(__t135),
                    __t136 as u64,
                    rt::sx(__t137),
                    rt::sx(__t138),
                    __t139 as u64,
                    rt::sx(__t140),
                ],
                &[],
            )
            .0 as i32)
        };
    }
    {
        let __a = 0x4ecd48u32;
        let __v = m.r_u32(0x4ecd44u32);
        m.w_u32(__a, __v);
    }
}

pub(super) fn run_142750(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_move_init_142750_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classGAME_TASK::task_init` at `0x143dd0` (888 bytes), from `c_game_task/143dd0_task_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_init_143dd0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_init_143dd0_body(&mut m, this)
}

fn task_init_143dd0_body(m: &mut Mem<'_>, this: u32) {
    let mut scene_no: i16 = 0i16;
    let mut i: i32 = 0i32;
    m.w_u8(
        this.wrapping_add(off!(classGAME_TASK, mResource_set_flag)),
        0u8,
    );
    if ((((m.r_u16(0x4be200u32.wrapping_add(0xee /* classGLOBAL::mee */)) as i32).wrapping_shr(4u32)
        as u8) as i32)
        != (((m.r_u16(0x4be200u32.wrapping_add(0xe8 /* classGLOBAL::me8 */)) as i32)
            .wrapping_shr(4u32) as u8) as i32))
    {
        m.w_u8(
            this.wrapping_add(off!(classGAME_TASK, mWorld_init_flag)),
            1u8,
        );
    }
    m.w_u8(0x4ea140u32.wrapping_add(off!(classSYSTEM, mBg_type)), 0u8);
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 5i32) {
            break;
        }
        m.w_u32(
            (0x4ea140u32.wrapping_add(off!(classSYSTEM, mStop_set)))
                .wrapping_add((i as u32).wrapping_mul(4)),
            0u32,
        );
        m.w_u32(
            (0x4ea140u32.wrapping_add(off!(classSYSTEM, mStop_flg)))
                .wrapping_add((i as u32).wrapping_mul(4)),
            0u32,
        );
        i = i.wrapping_add(1i32);
    }
    {
        let __t1 = 0x4ea140u32.wrapping_add(off!(classSYSTEM, mSystem_flg));
        {
            let __a = __t1;
            let __v = (m.r_u32(__t1) & 0xfbffffffu32);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t2 = 0x4ea140u32.wrapping_add(off!(classSYSTEM, mSystem_flg));
        {
            let __a = __t2;
            let __v = (m.r_u32(__t2) & 0xfffff7ffu32);
            m.w_u32(__a, __v);
        }
    }
    {
        let __t3 = 0x4ea140u32.wrapping_add(off!(classSYSTEM, mSystem_flg));
        {
            let __a = __t3;
            let __v = (m.r_u32(__t3) & 0xfffffbffu32);
            m.w_u32(__a, __v);
        }
    }
    m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno0)), 1u8);
    m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno1)), 0u8);
    m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno2)), 0u8);
    m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno3)), 0u8);
    m.w_u8(this.wrapping_add(off!(classGAME_TASK, mExit_flag)), 0u8);
    {
        let __t4: u32 = 0x4bf9c0u32;
        let __t5: u8 = 1u8;
        {
            let _ = m.call(0x13c830, &[rt::sx(__t4), __t5 as u64], &[]);
        }
    };
    m.w_u32(
        0x4ea140u32.wrapping_add(off!(classSYSTEM, mStatus_flg)),
        0u32,
    );
    m.w_u32(0x4ecd44u32, 0xf85000u32);
    {
        let __t6: u32 = 0x4bd6c0u32;
        let __t7: u32 = 0x1c12000u32;
        let __t8: u32 = 0x3c9800u32;
        {
            let _ = m.call(0x12c7d0, &[rt::sx(__t6), rt::sx(__t7), rt::sx(__t8)], &[]);
        }
    };
    {
        let __t9: u32 = 0x4e69e0u32;
        {
            let _ = m.call(0x16f670, &[rt::sx(__t9)], &[]);
        }
    };
    {
        let __t10: u32 = 0x4e69e0u32;
        {
            let _ = m.call(0x16f5a0, &[rt::sx(__t10)], &[]);
        }
    };
    {
        let __t11: u32 = 0x504cc0u32;
        let __t12: u32 = 2u32;
        {
            let _ = m.call(0x22cf90, &[rt::sx(__t11), rt::sx(__t12)], &[]);
        }
    };
    {
        let __t13: u32 = 0x504cc0u32;
        let __t14: u32 = 4u32;
        {
            let _ = m.call(0x22cf90, &[rt::sx(__t13), rt::sx(__t14)], &[]);
        }
    };
    m.w_u8(0x4be200u32.wrapping_add(0xfd /* classGLOBAL::mfd */), 0u8);
    {
        let __t15: u32 =
            (this.wrapping_add(off!(classGAME_TASK, mSw))).wrapping_add(off!(classSCR, mScr_ot));
        let __t16: u32 = 0x101u32;
        {
            let _ = m.call(0x1e8120, &[rt::sx(__t15), rt::sx(__t16)], &[]);
        }
    };
    {
        let __t17: u32 = ((this.wrapping_add(off!(classGAME_TASK, mSw)))
            .wrapping_add(off!(classSCR, mScr_ot)))
        .wrapping_add(0x1010);
        let __t18: u32 = 0x101u32;
        {
            let _ = m.call(0x1e8120, &[rt::sx(__t17), rt::sx(__t18)], &[]);
        }
    };
    {
        let __t19: u32 = ((this.wrapping_add(off!(classGAME_TASK, mSw))).wrapping_add(0x2220))
            .wrapping_add(off!(classSCR, mScr_ot));
        let __t20: u32 = 0x101u32;
        {
            let _ = m.call(0x1e8120, &[rt::sx(__t19), rt::sx(__t20)], &[]);
        }
    };
    {
        let __t21: u32 = (((this.wrapping_add(off!(classGAME_TASK, mSw))).wrapping_add(0x2220))
            .wrapping_add(off!(classSCR, mScr_ot)))
        .wrapping_add(0x1010);
        let __t22: u32 = 0x101u32;
        {
            let _ = m.call(0x1e8120, &[rt::sx(__t21), rt::sx(__t22)], &[]);
        }
    };
    let _ = {
        let __t23: u32 = 0x551c00u32.wrapping_add(0x948 /* classSAVEDATA::m948 */);
        let __t24: i32 = 0i32;
        let __t25: u32 = 8u32;
        (m.call(
            0x125d58,
            &[rt::sx(__t23), __t24 as i64 as u64, rt::sx(__t25)],
            &[],
        )
        .0 as u32)
    };
    let _ = {
        let __t26: u32 = 0x551c00u32.wrapping_add(0x908 /* classSAVEDATA::m908 */);
        let __t27: i32 = 0i32;
        let __t28: u32 = 32u32;
        (m.call(
            0x125d58,
            &[rt::sx(__t26), __t27 as i64 as u64, rt::sx(__t28)],
            &[],
        )
        .0 as u32)
    };
    let _ = {
        let __t29: u32 = 0x551c00u32.wrapping_add(0x928 /* classSAVEDATA::m928 */);
        let __t30: i32 = 0i32;
        let __t31: u32 = 32u32;
        (m.call(
            0x125d58,
            &[rt::sx(__t29), __t30 as i64 as u64, rt::sx(__t31)],
            &[],
        )
        .0 as u32)
    };
    {
        let __a = 0x551c00u32.wrapping_add(0xa6c /* classSAVEDATA::ma6c */);
        let __v = m.r_u16(0x4be200u32.wrapping_add(0xe8 /* classGLOBAL::me8 */));
        m.w_u16(__a, __v);
    }
    {
        let __a = 0x551c00u32.wrapping_add(0xa6e /* classSAVEDATA::ma6e */);
        let __v = (m.r_u8(0x4be200u32.wrapping_add(0xf4 /* classGLOBAL::mf4 */)) as u16);
        m.w_u16(__a, __v);
    }
    {
        let __t32: u32 = 0x551c00u32;
        {
            let _ = m.call(0x2f17f0, &[rt::sx(__t32)], &[]);
        }
    };
    scene_no = {
        let __t35: i16 = ({
            let __t33: u32 = 0x551c00u32;
            let __t34: u16 = m.r_u16(0x4be200u32.wrapping_add(0xe8 /* classGLOBAL::me8 */));
            (m.call(0x2f2490, &[rt::sx(__t33), __t34 as u64], &[]).0 as u16)
        } as i16);
        task_init_143dd0__scene_skip(m, __t35)
    };
    m.w_i16(
        0x4be200u32.wrapping_add(0xe0 /* classGLOBAL::me0 */),
        scene_no,
    );
    {
        let __t36: u32 = 0x551c00u32;
        let __t37: u16 = m.r_u16(0x4be200u32.wrapping_add(0xe8 /* classGLOBAL::me8 */));
        let __t38: u16 = (scene_no as u16);
        {
            let _ = m.call(0x2f24d0, &[rt::sx(__t36), __t37 as u64, __t38 as u64], &[]);
        }
    };
    m.w_i16(
        0x4be200u32.wrapping_add(0xe4 /* classGLOBAL::me4 */),
        (-1i16),
    );
    m.w_i16(
        0x4be200u32.wrapping_add(0xe2 /* classGLOBAL::me2 */),
        (-1i16),
    );
    let _ = {
        let __t39: u32 = 0x4f0830u32;
        let __t40: u8 = 1u8;
        let __t41: u32 = 3u32;
        (m.call(0x219580, &[rt::sx(__t39), __t40 as u64, rt::sx(__t41)], &[])
            .0 as i32)
    };
    {
        let __t42: u32 = 0x551110u32;
        {
            let _ = m.call(0x2ef6f0, &[rt::sx(__t42)], &[]);
        }
    };
    {
        let __t43: u32 = 0x568f50u32;
        {
            let _ = m.call(0x3f7410, &[rt::sx(__t43)], &[]);
        }
    };
    let _ = {
        let __t44: u32 = 0x4f57d0u32;
        (m.call(0x308ad0, &[rt::sx(__t44)], &[]).0 as i32)
    };
    {
        let __t45: u32 = 0x550140u32;
        {
            let _ = m.call(0x2ee650, &[rt::sx(__t45)], &[]);
        }
    };
    {
        let __t46: u32 = 0x55f7d0u32;
        {
            let _ = m.call(0x362110, &[rt::sx(__t46)], &[]);
        }
    };
    {
        let __t47: u32 = 0x503b80u32;
        {
            let _ = m.call(0x226ad0, &[rt::sx(__t47)], &[]);
        }
    };
    {
        let __t48: u32 = 0x547280u32;
        {
            let _ = m.call(0x2e6390, &[rt::sx(__t48)], &[]);
        }
    };
    {
        let __t49: u32 = 0x568960u32;
        {
            let _ = m.call(0x3f3a90, &[rt::sx(__t49)], &[]);
        }
    };
    {
        let __t50: u32 = 0x564980u32;
        {
            let _ = m.call(0x3c1ba0, &[rt::sx(__t50)], &[]);
        }
    };
    {
        let __t51: u32 = 0x568840u32;
        {
            let _ = m.call(0x3e55a0, &[rt::sx(__t51)], &[]);
        }
    };
}

fn task_init_143dd0__scene_skip(m: &mut Mem<'_>, mut no: i16) -> i16 {
    let mut pTbl: u32 = 0u32;
    let mut lim: u16 = 0u16;
    let mut area: i16 = 0i16;
    let mut scene_no: i16 = 0i16;
    lim = m.r_u16(0x551c00u32.wrapping_add(0xf30 /* classSAVEDATA::mf30 */));
    area = (m.r_u16(0x4be200u32.wrapping_add(0xe8 /* classGLOBAL::me8 */)) as i16);
    scene_no = no;
    if ((scene_no as i32) >= 0i32) {
        pTbl = {
            let __t1: i16 = area;
            let __t2: i16 = scene_no;
            (m.call(0x1e6320, &[__t1 as i64 as u64, __t2 as i64 as u64], &[])
                .0 as u32)
        };
        'l0: while ((pTbl as u32) != 0u32) {
            m.step();
            if (((m.r_i16(pTbl.wrapping_add(6 /* EVENT_SCRIPT_TBL::m6 */)) as i32) < 0i32)
                || (((lim as i16) as i32)
                    < (m.r_i16(pTbl.wrapping_add(6 /* EVENT_SCRIPT_TBL::m6 */)) as i32)))
            {
                break 'l0;
            }
            scene_no = ((scene_no as i32).wrapping_add(1i32) as i16);
            pTbl = {
                let __t3: i16 = area;
                let __t4: i16 = scene_no;
                (m.call(0x1e6320, &[__t3 as i64 as u64, __t4 as i64 as u64], &[])
                    .0 as u32)
            };
        }
    }
    return scene_no;
}

pub(super) fn run_143dd0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_init_143dd0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classGAME_TASK, mExit_flag) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classGAME_TASK, mResource_set_flag) == 0x4498);
    assert!(core::mem::offset_of!(sor_types::classGAME_TASK, mSw) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classGAME_TASK, mWorld_init_flag) == 0x4499);
    assert!(core::mem::offset_of!(sor_types::classSCR, mScr_ot) == 0x1f0);
    assert!(core::mem::offset_of!(sor_types::classSYSTEM, mBg_type) == 0xb);
    assert!(core::mem::offset_of!(sor_types::classSYSTEM, mStatus_flg) == 0x2c);
    assert!(core::mem::offset_of!(sor_types::classSYSTEM, mStop_flg) == 0x30);
    assert!(core::mem::offset_of!(sor_types::classSYSTEM, mStop_set) == 0x44);
    assert!(core::mem::offset_of!(sor_types::classSYSTEM, mSystem_flg) == 0x28);
    assert!(core::mem::offset_of!(sor_types::classTASK_MODULE, mRno0) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classTASK_MODULE, mRno1) == 0x1);
    assert!(core::mem::offset_of!(sor_types::classTASK_MODULE, mRno2) == 0x2);
    assert!(core::mem::offset_of!(sor_types::classTASK_MODULE, mRno3) == 0x3);
};

/// `Game_main` at `0x144150` (296 bytes), from `c_game_task/144150_Game_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn game_main_144150(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    game_main_144150_body(&mut m)
}

fn game_main_144150_body(m: &mut Mem<'_>) {
    m.w_u8(0x4c45b0u32 /* classRESULT_TASK::mRno0 */, 0u8);
    m.w_u8(
        0x4c45b0u32.wrapping_add(1 /* classRESULT_TASK::mRno1 */),
        0u8,
    );
    m.w_u8(
        0x4c45b0u32.wrapping_add(2 /* classRESULT_TASK::mRno2 */),
        0u8,
    );
    m.w_u8(
        0x4c45b0u32.wrapping_add(3 /* classRESULT_TASK::mRno3 */),
        0u8,
    );
    'l0: loop {
        m.step();
        's1: {
            match (m.r_u8(0x4c45b0u32 /* classRESULT_TASK::mRno0 */) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x4c45b0u32;
                        {
                            let _ = m.call(0x143dd0, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    's2: {
                        match (m.r_u8(0x4c45b0u32.wrapping_add(1 /* classRESULT_TASK::mRno1 */))
                            as i32)
                        {
                            0i32 => {
                                {
                                    let __t2: u32 = 0x4c45b0u32;
                                    {
                                        let _ = m.call(0x142750, &[rt::sx(__t2)], &[]);
                                    }
                                };
                            }
                            1i32 => {
                                {
                                    let __t3: u32 = 0x4c45b0u32;
                                    {
                                        let _ = m.call(0x142180, &[rt::sx(__t3)], &[]);
                                    }
                                };
                            }
                            2i32 => {
                                {
                                    let __t4: u32 = 0x4c45b0u32;
                                    {
                                        let _ = m.call(0x141730, &[rt::sx(__t4)], &[]);
                                    }
                                };
                            }
                            3i32 => {
                                {
                                    let __t5: u32 = 0x4c45b0u32;
                                    {
                                        let _ = m.call(0x141520, &[rt::sx(__t5)], &[]);
                                    }
                                };
                            }
                            _ => {}
                        }
                    }
                }
                _ => {
                    {
                        let __t6: u32 = 0x4c45b0u32;
                        {
                            let _ = m.call(0x143020, &[rt::sx(__t6)], &[]);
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

pub(super) fn run_144150(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        game_main_144150_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `game_main_144150_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_144150_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_144150_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_144150_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
's1: {
            match (m.r_u8(0x4c45b0u32 /* classRESULT_TASK::mRno0 */) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x4c45b0u32;
                        {
                            let _ = m.call(0x143dd0, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    's2: {
                        match (m.r_u8(0x4c45b0u32.wrapping_add(1 /* classRESULT_TASK::mRno1 */))
                            as i32)
                        {
                            0i32 => {
                                {
                                    let __t2: u32 = 0x4c45b0u32;
                                    {
                                        let _ = m.call(0x142750, &[rt::sx(__t2)], &[]);
                                    }
                                };
                            }
                            1i32 => {
                                {
                                    let __t3: u32 = 0x4c45b0u32;
                                    {
                                        let _ = m.call(0x142180, &[rt::sx(__t3)], &[]);
                                    }
                                };
                            }
                            2i32 => {
                                {
                                    let __t4: u32 = 0x4c45b0u32;
                                    {
                                        let _ = m.call(0x141730, &[rt::sx(__t4)], &[]);
                                    }
                                };
                            }
                            3i32 => {
                                {
                                    let __t5: u32 = 0x4c45b0u32;
                                    {
                                        let _ = m.call(0x141520, &[rt::sx(__t5)], &[]);
                                    }
                                };
                            }
                            _ => {}
                        }
                    }
                }
                _ => {
                    {
                        let __t6: u32 = 0x4c45b0u32;
                        {
                            let _ = m.call(0x143020, &[rt::sx(__t6)], &[]);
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
