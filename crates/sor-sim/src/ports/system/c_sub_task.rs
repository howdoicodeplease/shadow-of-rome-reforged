//! Draft translations of `c_sub_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classSUB_TASK::task_exit` at `0x2ed880` (952 bytes), from `c_sub_task/2ed880_task_exit.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_exit_2ed880(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_exit_2ed880_body(&mut m, this)
}

fn task_exit_2ed880_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        let __entry: usize = match (m.r_u8(this.wrapping_add(1 /* classSUB_TASK::m1 */)) as i32) {
            0i32 => 0,
            1i32 => 1,
            _ => 2,
        };
        if __entry <= 0 {
            {
                let __t1 = this.wrapping_add(1 /* classSUB_TASK::m1 */);
                {
                    let __a = __t1;
                    let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            's1: {
                match (m.r_u8(this.wrapping_add(0xfbc /* classSUB_TASK::mfbc */)) as i32) {
                    0i32 => {
                        {
                            let __t2: u32 = 0x555870u32;
                            {
                                let _ = m.call(0x2ff360, &[rt::sx(__t2)], &[]);
                            }
                        };
                    }
                    3i32 => {
                        {
                            let __t3: u32 = 0x6000400u32;
                            let __t4: u32 = (this as u32);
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
                        {
                            let __t9: u32 = 0x555810u32;
                            {
                                let _ = m.call(0x2fd500, &[rt::sx(__t9)], &[]);
                            }
                        };
                    }
                    2i32 => {
                        {
                            let __t10: u32 = 0x5557e0u32;
                            {
                                let _ = m.call(0x2fb3e0, &[rt::sx(__t10)], &[]);
                            }
                        };
                    }
                    4i32 => {
                        {
                            let __t11: u32 = 0x6000400u32;
                            let __t12: u32 = (this as u32);
                            let __t13: u32 = 0x0u32;
                            let __t14: u32 = 0u32;
                            let __t15: i8 = 0i8;
                            let __t16: u8 = 0u8;
                            {
                                let _ = m.call(
                                    0x22ba60,
                                    &[
                                        rt::sx(__t11),
                                        rt::sx(__t12),
                                        rt::sx(__t13),
                                        rt::sx(__t14),
                                        __t15 as i64 as u64,
                                        __t16 as u64,
                                    ],
                                    &[],
                                );
                            }
                        };
                        {
                            let __t17: u32 = 0x555920u32;
                            {
                                let _ = m.call(0x30af20, &[rt::sx(__t17)], &[]);
                            }
                        };
                    }
                    5i32 => {
                        {
                            let __t18: u32 = 0x4b1df8u32;
                            {
                                let _ = m.call(0x30ff40, &[rt::sx(__t18)], &[]);
                            }
                        };
                    }
                    6i32 => {
                        {
                            let __t19: u32 = 0x556a40u32;
                            {
                                let _ = m.call(0x318b50, &[rt::sx(__t19)], &[]);
                            }
                        };
                    }
                    7i32 | 11i32 => {
                        {
                            let __t20: u32 = 0x55e7e0u32;
                            {
                                let _ = m.call(0x349380, &[rt::sx(__t20)], &[]);
                            }
                        };
                    }
                    8i32 => {
                        {
                            let __t21: u32 = 0x55e800u32;
                            {
                                let _ = m.call(0x350b30, &[rt::sx(__t21)], &[]);
                            }
                        };
                    }
                    1i32 | 9i32 | 10i32 => {}
                    _ => {}
                }
            }
        }
        if __entry <= 1 {
            's1: {
                match (m.r_u8(this.wrapping_add(0xfbc /* classSUB_TASK::mfbc */)) as i32) {
                    0i32 | 1i32 | 10i32 => {
                        {
                            let __a = 0x4ea16cu32;
                            let __v = m.r_u32(this.wrapping_add(0xfc0 /* classSUB_TASK::mfc0 */));
                            m.w_u32(__a, __v);
                        }
                        if ({
                            let __t22: u32 = 0x4bd720u32;
                            let __t23: u32 = 1u32;
                            (m.call(0x12e0e0, &[rt::sx(__t22), rt::sx(__t23)], &[]).0 as i32)
                        } != 0)
                        {
                            {
                                let __t24: u32 = 0x4bd720u32;
                                let __t25: u32 = 1u32;
                                {
                                    let _ = m.call(0x12e0f0, &[rt::sx(__t24), rt::sx(__t25)], &[]);
                                }
                            };
                        }
                    }
                    2i32 => {
                        {
                            let __a = 0x4ea16cu32;
                            let __v = m.r_u32(this.wrapping_add(0xfc0 /* classSUB_TASK::mfc0 */));
                            m.w_u32(__a, __v);
                        }
                        if !(m.r_u8(this.wrapping_add(0xfbd /* classSUB_TASK::mfbd */)) != 0) {
                            {
                                let __t26: u32 = this;
                                let __t27: u8 = 0u8;
                                {
                                    let _ = m.call(0x2ee150, &[rt::sx(__t26), __t27 as u64], &[]);
                                }
                            };
                            return;
                        }
                        if ({
                            let __t28: u32 = 0x4bd720u32;
                            let __t29: u32 = 1u32;
                            (m.call(0x12e0e0, &[rt::sx(__t28), rt::sx(__t29)], &[]).0 as i32)
                        } != 0)
                        {
                            {
                                let __t30: u32 = 0x4bd720u32;
                                let __t31: u32 = 1u32;
                                {
                                    let _ = m.call(0x12e0f0, &[rt::sx(__t30), rt::sx(__t31)], &[]);
                                }
                            };
                        }
                    }
                    5i32 | 6i32 => {
                        if ({
                            let __t32: u32 = 0x4bd720u32;
                            let __t33: u32 = 1u32;
                            (m.call(0x12e0e0, &[rt::sx(__t32), rt::sx(__t33)], &[]).0 as i32)
                        } != 0)
                        {
                            {
                                let __t34: u32 = 0x4bd720u32;
                                let __t35: u32 = 1u32;
                                {
                                    let _ = m.call(0x12e0f0, &[rt::sx(__t34), rt::sx(__t35)], &[]);
                                }
                            };
                        }
                    }
                    4i32 | 7i32 => {
                        {
                            let __a = 0x4ea188u32;
                            let __v = m.r_u32(this.wrapping_add(0xfc4 /* classSUB_TASK::mfc4 */));
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x4ea184u32;
                            let __v = (((m.r_u32(0x4ea188u32) | m.r_u32(0x4ea18cu32))
                                | m.r_u32(0x4ea190u32))
                                | m.r_u32(0x4ea194u32));
                            m.w_u32(__a, __v);
                        }
                    }
                    11i32 => {
                        {
                            let __a = 0x4ea188u32;
                            let __v = m.r_u32(this.wrapping_add(0xfc4 /* classSUB_TASK::mfc4 */));
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x4ea184u32;
                            let __v = (((m.r_u32(0x4ea188u32) | m.r_u32(0x4ea18cu32))
                                | m.r_u32(0x4ea190u32))
                                | m.r_u32(0x4ea194u32));
                            m.w_u32(__a, __v);
                        }
                    }
                    8i32 => {
                        if !(m.r_u8(this.wrapping_add(0xfbd /* classSUB_TASK::mfbd */)) != 0) {
                            {
                                let __t36: u32 = this;
                                let __t37: u8 = 0u8;
                                {
                                    let _ = m.call(0x2ee150, &[rt::sx(__t36), __t37 as u64], &[]);
                                }
                            };
                            return;
                        }
                    }
                    3i32 | 9i32 => {}
                    _ => {}
                }
            }
            if ((m.r_u32(0x552234u32) & 32u32) != 0) {
                {
                    let __a = 0x552234u32;
                    let __v = (m.r_u32(0x552234u32) & 0xffffffdfu32);
                    m.w_u32(__a, __v);
                }
                {
                    let __a = 0x4ea16cu32;
                    let __v = (m.r_u32(0x4ea16cu32) | 0x100u32);
                    m.w_u32(__a, __v);
                }
            }
            {
                let __a = 0x4ea16cu32;
                let __v = (m.r_u32(0x4ea16cu32) & 0xf7ffffffu32);
                m.w_u32(__a, __v);
            }
            if ((m.r_u8(this.wrapping_add(0xfbc /* classSUB_TASK::mfbc */)) as i32) != 1i32) {
                {
                    let __a = 0x4ea168u32;
                    let __v = (m.r_u32(0x4ea168u32) & 0xfffeffffu32);
                    m.w_u32(__a, __v);
                }
                {
                    let __t38: u32 = 0x4ecd50u32;
                    let __t39: u8 = 8u8;
                    {
                        let _ = m.call(0x12feb0, &[rt::sx(__t38), __t39 as u64], &[]);
                    }
                };
                {
                    let __t40: u32 = 0x4ecd50u32;
                    let __t41: u8 = 8u8;
                    {
                        let _ = m.call(0x12ffa0, &[rt::sx(__t40), __t41 as u64], &[]);
                    }
                };
            }
            m.w_u8(this /* classSUB_TASK::m0 */, 0u8);
            m.w_u8(this.wrapping_add(1 /* classSUB_TASK::m1 */), 0u8);
            m.w_u8(this.wrapping_add(2 /* classSUB_TASK::m2 */), 0u8);
            m.w_u8(this.wrapping_add(3 /* classSUB_TASK::m3 */), 0u8);
            {
                let __t42: u32 = 0x4bd720u32;
                {
                    let _ = m.call(0x12e180, &[rt::sx(__t42)], &[]);
                }
            };
            break 's0;
        }
    }
}

pub(super) fn run_2ed880(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_exit_2ed880_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classSUB_TASK::task_move` at `0x2edc40` (520 bytes), from `c_sub_task/2edc40_task_move.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_move_2edc40(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_move_2edc40_body(&mut m, this)
}

fn task_move_2edc40_body(m: &mut Mem<'_>, this: u32) {
    's0: {
        match (m.r_u8(this.wrapping_add(0xfbc /* classSUB_TASK::mfbc */)) as i32) {
            0i32 => {
                if ({
                    let __t1: u32 = 0x555870u32;
                    (m.call(0x2ff530, &[rt::sx(__t1)], &[]).0 as i32)
                } != 0)
                {
                    m.w_u8(this /* classSUB_TASK::m0 */, 4u8);
                    m.w_u8(this.wrapping_add(1 /* classSUB_TASK::m1 */), 0u8);
                    m.w_u8(this.wrapping_add(2 /* classSUB_TASK::m2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classSUB_TASK::m3 */), 0u8);
                }
            }
            3i32 => {
                if ({
                    let __t2: u32 = 0x555810u32;
                    (m.call(0x2fd610, &[rt::sx(__t2)], &[]).0 as i32)
                } != 0)
                {
                    m.w_u8(this /* classSUB_TASK::m0 */, 4u8);
                    m.w_u8(this.wrapping_add(1 /* classSUB_TASK::m1 */), 0u8);
                    m.w_u8(this.wrapping_add(2 /* classSUB_TASK::m2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classSUB_TASK::m3 */), 0u8);
                }
            }
            1i32 => {
                if ({
                    let __t3: u32 = 0x558580u32;
                    let __t4: u8 = 0u8;
                    (m.call(0x342dd0, &[rt::sx(__t3), __t4 as u64], &[]).0 as i32)
                } != 0)
                {
                    m.w_u8(this /* classSUB_TASK::m0 */, 4u8);
                    m.w_u8(this.wrapping_add(1 /* classSUB_TASK::m1 */), 0u8);
                    m.w_u8(this.wrapping_add(2 /* classSUB_TASK::m2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classSUB_TASK::m3 */), 0u8);
                }
            }
            10i32 => {
                m.w_u8(this /* classSUB_TASK::m0 */, 4u8);
                m.w_u8(this.wrapping_add(1 /* classSUB_TASK::m1 */), 0u8);
                m.w_u8(this.wrapping_add(2 /* classSUB_TASK::m2 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classSUB_TASK::m3 */), 0u8);
            }
            2i32 => {
                if ({
                    let __t5: u32 = 0x5557e0u32;
                    (m.call(0x2fb440, &[rt::sx(__t5)], &[]).0 as i32)
                } != 0)
                {
                    m.w_u8(this /* classSUB_TASK::m0 */, 4u8);
                    m.w_u8(this.wrapping_add(1 /* classSUB_TASK::m1 */), 0u8);
                    m.w_u8(this.wrapping_add(2 /* classSUB_TASK::m2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classSUB_TASK::m3 */), 0u8);
                }
            }
            4i32 => {
                if ({
                    let __t6: u32 = 0x555920u32;
                    (m.call(0x30af90, &[rt::sx(__t6)], &[]).0 as i32)
                } != 0)
                {
                    m.w_u8(this /* classSUB_TASK::m0 */, 4u8);
                    m.w_u8(this.wrapping_add(1 /* classSUB_TASK::m1 */), 0u8);
                    m.w_u8(this.wrapping_add(2 /* classSUB_TASK::m2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classSUB_TASK::m3 */), 0u8);
                }
            }
            5i32 => {
                if ({
                    let __t7: u32 = 0x4b1df8u32;
                    (m.call(0x310050, &[rt::sx(__t7)], &[]).0 as i32)
                } != 0)
                {
                    m.w_u8(this /* classSUB_TASK::m0 */, 4u8);
                    m.w_u8(this.wrapping_add(1 /* classSUB_TASK::m1 */), 0u8);
                    m.w_u8(this.wrapping_add(2 /* classSUB_TASK::m2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classSUB_TASK::m3 */), 0u8);
                }
            }
            6i32 => {
                if ({
                    let __t8: u32 = 0x556a40u32;
                    (m.call(0x318b60, &[rt::sx(__t8)], &[]).0 as i32)
                } != 0)
                {
                    m.w_u8(this /* classSUB_TASK::m0 */, 4u8);
                    m.w_u8(this.wrapping_add(1 /* classSUB_TASK::m1 */), 0u8);
                    m.w_u8(this.wrapping_add(2 /* classSUB_TASK::m2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classSUB_TASK::m3 */), 0u8);
                }
            }
            7i32 => {
                if ({
                    let __t9: u32 = 0x55e7e0u32;
                    let __t10: i32 = 0i32;
                    (m.call(0x349390, &[rt::sx(__t9), __t10 as i64 as u64], &[])
                        .0 as i32)
                } != 0)
                {
                    m.w_u8(this /* classSUB_TASK::m0 */, 4u8);
                    m.w_u8(this.wrapping_add(1 /* classSUB_TASK::m1 */), 0u8);
                    m.w_u8(this.wrapping_add(2 /* classSUB_TASK::m2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classSUB_TASK::m3 */), 0u8);
                }
            }
            11i32 => {
                if ({
                    let __t11: u32 = 0x55e7e0u32;
                    let __t12: i32 = 1i32;
                    (m.call(0x349390, &[rt::sx(__t11), __t12 as i64 as u64], &[])
                        .0 as i32)
                } != 0)
                {
                    m.w_u8(this /* classSUB_TASK::m0 */, 4u8);
                    m.w_u8(this.wrapping_add(1 /* classSUB_TASK::m1 */), 0u8);
                    m.w_u8(this.wrapping_add(2 /* classSUB_TASK::m2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classSUB_TASK::m3 */), 0u8);
                }
            }
            8i32 => {
                if ({
                    let __t13: u32 = 0x55e800u32;
                    (m.call(0x350b40, &[rt::sx(__t13)], &[]).0 as i32)
                } != 0)
                {
                    m.w_u8(this /* classSUB_TASK::m0 */, 4u8);
                    m.w_u8(this.wrapping_add(1 /* classSUB_TASK::m1 */), 0u8);
                    m.w_u8(this.wrapping_add(2 /* classSUB_TASK::m2 */), 0u8);
                    m.w_u8(this.wrapping_add(3 /* classSUB_TASK::m3 */), 0u8);
                }
            }
            9i32 => {}
            _ => {}
        }
    }
}

pub(super) fn run_2edc40(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_move_2edc40_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classSUB_TASK::task_init` at `0x2ede50` (768 bytes), from `c_sub_task/2ede50_task_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_init_2ede50(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_init_2ede50_body(&mut m, this)
}

fn task_init_2ede50_body(m: &mut Mem<'_>, this: u32) {
    let mut pSubtask_tex_handle: u32 = 0u32;
    's0: {
        let __entry: usize = match (m.r_u8(this.wrapping_add(1 /* classSUB_TASK::m1 */)) as i32) {
            0i32 => 0,
            1i32 => 1,
            _ => 2,
        };
        if __entry <= 0 {
            {
                let __t1 = this.wrapping_add(1 /* classSUB_TASK::m1 */);
                {
                    let __a = __t1;
                    let __v = ((m.r_u8(__t1) as i32).wrapping_add(1i32) as u8);
                    m.w_u8(__a, __v);
                }
            }
            if ((m.r_u8(this.wrapping_add(0xfbc /* classSUB_TASK::mfbc */)) as i32) != 1i32) {
                {
                    let __a = 0x4ea168u32;
                    let __v = (m.r_u32(0x4ea168u32) & 0xfffeffffu32);
                    m.w_u32(__a, __v);
                }
                {
                    let __t2: u32 = 0x4ecd50u32;
                    let __t3: u8 = 8u8;
                    {
                        let _ = m.call(0x12feb0, &[rt::sx(__t2), __t3 as u64], &[]);
                    }
                };
                {
                    let __t4: u32 = 0x4ecd50u32;
                    let __t5: u8 = 8u8;
                    {
                        let _ = m.call(0x12ffa0, &[rt::sx(__t4), __t5 as u64], &[]);
                    }
                };
                {
                    let __t6: u32 = 0x4bf9c0u32;
                    let __t7: u32 = m.r_u32(0x5510f4u32);
                    let __t8: u8 = 2u8;
                    let __t9: u8 = 0u8;
                    {
                        let _ = m.call(
                            0x13ba00,
                            &[rt::sx(__t6), rt::sx(__t7), __t8 as u64, __t9 as u64],
                            &[],
                        );
                    }
                };
                pSubtask_tex_handle = {
                    let __t10: u32 = 0x4ecd50u32;
                    let __t11: u8 = 8u8;
                    let __t12: u32 = 0x223u32;
                    (m.call(0x12f0a0, &[rt::sx(__t10), __t11 as u64, rt::sx(__t12)], &[])
                        .0 as u32)
                };
                if (pSubtask_tex_handle != 0) {
                    {
                        let __t13: u32 = 0x550148u32;
                        let __t14: u32 = pSubtask_tex_handle;
                        {
                            let _ = m.call(0x335950, &[rt::sx(__t13), rt::sx(__t14)], &[]);
                        }
                    };
                }
            }
            's1: {
                match (m.r_u8(this.wrapping_add(0xfbc /* classSUB_TASK::mfbc */)) as i32) {
                    0i32 | 1i32 | 2i32 | 10i32 => {
                        {
                            let __a = this.wrapping_add(0xfc0 /* classSUB_TASK::mfc0 */);
                            let __v = m.r_u32(0x4ea16cu32);
                            m.w_u32(__a, __v);
                        }
                        if ({
                            let __t15: u32 = 0x4bd720u32;
                            let __t16: u32 = 1u32;
                            (m.call(0x12e0e0, &[rt::sx(__t15), rt::sx(__t16)], &[]).0 as i32)
                        } != 0)
                        {
                            {
                                let __t17: u32 = 0x4bd720u32;
                                let __t18: u32 = 1u32;
                                {
                                    let _ = m.call(0x12e110, &[rt::sx(__t17), rt::sx(__t18)], &[]);
                                }
                            };
                        }
                    }
                    5i32 | 6i32 => {
                        {
                            let __a = 0x4ea16cu32;
                            let __v = (m.r_u32(0x4ea16cu32) & 0xfffff7ffu32);
                            m.w_u32(__a, __v);
                        }
                        if ({
                            let __t19: u32 = 0x4bd720u32;
                            let __t20: u32 = 1u32;
                            (m.call(0x12e0e0, &[rt::sx(__t19), rt::sx(__t20)], &[]).0 as i32)
                        } != 0)
                        {
                            {
                                let __t21: u32 = 0x4bd720u32;
                                let __t22: u32 = 1u32;
                                {
                                    let _ = m.call(0x12e110, &[rt::sx(__t21), rt::sx(__t22)], &[]);
                                }
                            };
                        }
                    }
                    4i32 | 7i32 | 11i32 => {
                        {
                            let __a = this.wrapping_add(0xfc4 /* classSUB_TASK::mfc4 */);
                            let __v = m.r_u32(0x4ea188u32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x4ea188u32;
                            let __v = (m.r_u32(0x4ea188u32) | 0xffe98000u32);
                            m.w_u32(__a, __v);
                        }
                        {
                            let __a = 0x4ea184u32;
                            let __v = (m.r_u32(0x4ea184u32) | 0xffe98000u32);
                            m.w_u32(__a, __v);
                        }
                    }
                    8i32 => {
                        {
                            let __t23: u32 = 0x55e800u32;
                            {
                                let _ = m.call(0x350c00, &[rt::sx(__t23)], &[]);
                            }
                        };
                    }
                    3i32 | 9i32 => {}
                    _ => {}
                }
            }
        }
        if __entry <= 1 {
            m.w_u8(this /* classSUB_TASK::m0 */, 2u8);
            m.w_u8(this.wrapping_add(1 /* classSUB_TASK::m1 */), 0u8);
            's1: {
                match (m.r_u8(this.wrapping_add(0xfbc /* classSUB_TASK::mfbc */)) as i32) {
                    3i32 => {
                        {
                            let __t24: u32 = 0x555810u32;
                            let __t25: i32 = (-1i32);
                            {
                                let _ =
                                    m.call(0x2fda40, &[rt::sx(__t24), __t25 as i64 as u64], &[]);
                            }
                        };
                        {
                            let __t26: u32 = 0x555810u32;
                            {
                                let _ = m.call(0x2fd770, &[rt::sx(__t26)], &[]);
                            }
                        };
                    }
                    2i32 => {
                        {
                            let __t27: u32 = 0x5557e0u32;
                            {
                                let _ = m.call(0x2fc250, &[rt::sx(__t27)], &[]);
                            }
                        };
                    }
                    4i32 => {
                        {
                            let __t28: u32 = 0x555920u32;
                            let __t29: i32 = (-1i32);
                            {
                                let _ =
                                    m.call(0x30b860, &[rt::sx(__t28), __t29 as i64 as u64], &[]);
                            }
                        };
                        {
                            let __t30: u32 = 0x555920u32;
                            {
                                let _ = m.call(0x30b6b0, &[rt::sx(__t30)], &[]);
                            }
                        };
                    }
                    5i32 => {
                        {
                            let __t31: u32 = 0x4b1df8u32;
                            {
                                let _ = m.call(0x310440, &[rt::sx(__t31)], &[]);
                            }
                        };
                    }
                    6i32 => {
                        if !({
                            let __t32: u32 = 0x556a40u32;
                            (m.call(0x318b70, &[rt::sx(__t32)], &[]).0 as i32)
                        } != 0)
                        {
                            m.w_u8(this /* classSUB_TASK::m0 */, 4u8);
                            m.w_u8(this.wrapping_add(1 /* classSUB_TASK::m1 */), 0u8);
                            m.w_u8(this.wrapping_add(2 /* classSUB_TASK::m2 */), 0u8);
                            m.w_u8(this.wrapping_add(3 /* classSUB_TASK::m3 */), 0u8);
                        }
                    }
                    7i32 => {
                        {
                            let __t33: u32 = 0x55e7e0u32;
                            let __t34: i32 = (-1i32);
                            {
                                let _ =
                                    m.call(0x34aa50, &[rt::sx(__t33), __t34 as i64 as u64], &[]);
                            }
                        };
                        {
                            let __t35: u32 = 0x55e7e0u32;
                            let __t36: i32 = 0i32;
                            {
                                let _ =
                                    m.call(0x34a900, &[rt::sx(__t35), __t36 as i64 as u64], &[]);
                            }
                        };
                    }
                    11i32 => {
                        {
                            let __t37: u32 = 0x55e7e0u32;
                            let __t38: i32 = (-1i32);
                            {
                                let _ =
                                    m.call(0x34aa50, &[rt::sx(__t37), __t38 as i64 as u64], &[]);
                            }
                        };
                        {
                            let __t39: u32 = 0x55e7e0u32;
                            let __t40: i32 = 1i32;
                            {
                                let _ =
                                    m.call(0x34a900, &[rt::sx(__t39), __t40 as i64 as u64], &[]);
                            }
                        };
                    }
                    8i32 => {
                        {
                            let __t41: u32 = 0x55e800u32;
                            {
                                let _ = m.call(0x350d40, &[rt::sx(__t41)], &[]);
                            }
                        };
                    }
                    0i32 | 1i32 | 9i32 | 10i32 => {}
                    _ => {}
                }
            }
            break 's0;
        }
    }
}

pub(super) fn run_2ede50(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_init_2ede50_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classSUB_TASK::chain` at `0x2ee150` (336 bytes), from `c_sub_task/2ee150_chain.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn chain_2ee150(g: &mut dyn Guest, this: u32, type_: u8) -> i32 {
    let mut m = Mem::new(g);
    chain_2ee150_body(&mut m, this, type_)
}

fn chain_2ee150_body(m: &mut Mem<'_>, this: u32, mut type_: u8) -> i32 {
    let mut ret: i32 = 0i32;
    ret = 0i32;
    if !({
        let __t1: u32 = 0x4bd720u32;
        let __t2: u32 = 2u32;
        (m.call(0x12e0e0, &[rt::sx(__t1), rt::sx(__t2)], &[]).0 as u32)
    } != 0)
    {
        return 0i32;
    }
    if !(((((((((m.r_u8(this.wrapping_add(off!(classSUB_TASK, mType))) as i32) == 7i32)
        && ((type_ as i32) == 0i32))
        || (((m.r_u8(this.wrapping_add(off!(classSUB_TASK, mType))) as i32) == 0i32)
            && ((type_ as i32) == 2i32)))
        || (((m.r_u8(this.wrapping_add(off!(classSUB_TASK, mType))) as i32) == 0i32)
            && ((type_ as i32) == 8i32)))
        || (((m.r_u8(this.wrapping_add(off!(classSUB_TASK, mType))) as i32) == 8i32)
            && ((type_ as i32) == 0i32)))
        || (((m.r_u8(this.wrapping_add(off!(classSUB_TASK, mType))) as i32) == 7i32)
            && ((type_ as i32) == 3i32)))
        || (((m.r_u8(this.wrapping_add(off!(classSUB_TASK, mType))) as i32) == 3i32)
            && ((type_ as i32) == 7i32)))
        || (((m.r_u8(this.wrapping_add(off!(classSUB_TASK, mType))) as i32) == 2i32)
            && ((type_ as i32) == 0i32)))
    {
        return 0i32;
    }
    if !((m.r_u32(0x4ea170u32) & 0xffff8000u32) != 0) {
        {
            let __a = this.wrapping_add(off!(classSUB_TASK, mType_old));
            let __v = m.r_u8(this.wrapping_add(off!(classSUB_TASK, mType)));
            m.w_u8(__a, __v);
        }
        m.w_u8(this.wrapping_add(off!(classSUB_TASK, mType)), type_);
        ret = 1i32;
        m.w_u8(this.wrapping_add(off!(classSUB_TASK, mChain_flag)), 1u8);
        {
            let __t3: u32 = 0x4bd720u32;
            let __t4: u32 = 0x2ee6e0u32;
            {
                let _ = m.call(0x12e1d0, &[rt::sx(__t3), rt::sx(__t4)], &[]);
            }
        };
    }
    return ret;
}

pub(super) fn run_2ee150(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(chain_2ee150_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u8,
        ) as u32),
        Ps2F32::ZERO,
    )
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSUB_TASK, mChain_flag) == 0xfbe);
    assert!(core::mem::offset_of!(sor_types::classSUB_TASK, mType) == 0xfbc);
    assert!(core::mem::offset_of!(sor_types::classSUB_TASK, mType_old) == 0xfbd);
};

/// `Sub_task_main` at `0x2ee6e0` (224 bytes), from `c_sub_task/2ee6e0_Sub_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn sub_task_main_2ee6e0(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    sub_task_main_2ee6e0_body(&mut m)
}

fn sub_task_main_2ee6e0_body(m: &mut Mem<'_>) {
    m.w_u8(0x550140u32 /* classSUB_TASK::mRno0 */, 0u8);
    m.w_u8(0x550140u32.wrapping_add(1 /* classSUB_TASK::mRno1 */), 0u8);
    m.w_u8(0x550140u32.wrapping_add(2 /* classSUB_TASK::mRno2 */), 0u8);
    m.w_u8(0x550140u32.wrapping_add(3 /* classSUB_TASK::mRno3 */), 0u8);
    'l0: loop {
        m.step();
        if !((m.r_u32(0x4ea170u32) & 0x40000u32) != 0) {
            's1: {
                match (m.r_u8(0x550140u32 /* classSUB_TASK::mRno0 */) as i32) {
                    0i32 => {
                        {
                            let __t1: u32 = 0x550140u32;
                            {
                                let _ = m.call(0x2ede50, &[rt::sx(__t1)], &[]);
                            }
                        };
                    }
                    2i32 => {
                        {
                            let __t2: u32 = 0x550140u32;
                            {
                                let _ = m.call(0x2edc40, &[rt::sx(__t2)], &[]);
                            }
                        };
                    }
                    4i32 => {
                        {
                            let __t3: u32 = 0x550140u32;
                            {
                                let _ = m.call(0x2ed880, &[rt::sx(__t3)], &[]);
                            }
                        };
                    }
                    _ => {}
                }
            }
        }
        if !((m.r_u8(0x550140u32 /* classSUB_TASK::mRno0 */) as i32) > 2i32) {
            {
                let __t4: u32 = 0x550140u32;
                {
                    let _ = m.call(0x2ed790, &[rt::sx(__t4)], &[]);
                }
            };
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

pub(super) fn run_2ee6e0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        sub_task_main_2ee6e0_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `sub_task_main_2ee6e0_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_2ee6e0_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_2ee6e0_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_2ee6e0_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
if !((m.r_u32(0x4ea170u32) & 0x40000u32) != 0) {
            's1: {
                match (m.r_u8(0x550140u32 /* classSUB_TASK::mRno0 */) as i32) {
                    0i32 => {
                        {
                            let __t1: u32 = 0x550140u32;
                            {
                                let _ = m.call(0x2ede50, &[rt::sx(__t1)], &[]);
                            }
                        };
                    }
                    2i32 => {
                        {
                            let __t2: u32 = 0x550140u32;
                            {
                                let _ = m.call(0x2edc40, &[rt::sx(__t2)], &[]);
                            }
                        };
                    }
                    4i32 => {
                        {
                            let __t3: u32 = 0x550140u32;
                            {
                                let _ = m.call(0x2ed880, &[rt::sx(__t3)], &[]);
                            }
                        };
                    }
                    _ => {}
                }
            }
        }
if !((m.r_u8(0x550140u32 /* classSUB_TASK::mRno0 */) as i32) > 2i32) {
            {
                let __t4: u32 = 0x550140u32;
                {
                    let _ = m.call(0x2ed790, &[rt::sx(__t4)], &[]);
                }
            };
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
