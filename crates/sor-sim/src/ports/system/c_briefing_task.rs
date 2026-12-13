//! Draft translations of `c_briefing_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classBRIEFING_TASK::task_init` at `0x3366f0` (368 bytes), from `c_briefing_task/3366f0_task_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_init_3366f0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_init_3366f0_body(&mut m, this)
}

fn task_init_3366f0_body(m: &mut Mem<'_>, this: u32) {
    {
        let __t1: u32 = this;
        let __t2: u32 = this.wrapping_add(0x30);
        {
            let _ = m.call(0x1d72c0, &[rt::sx(__t1), rt::sx(__t2)], &[]);
        }
    };
    m.w_u8(this /* classBRIEFING_TASK::mStep */, 1u8);
    {
        let __a = this.wrapping_add(0x2c /* classBRIEFING_TASK::mStage */);
        let __v = m.r_u8(0x4be2feu32);
        m.w_u8(__a, __v);
    }
    {
        let __a = this.wrapping_add(0x10 /* classBRIEFING_TASK::pAnm */);
        let __v = ({
            let __t3: u32 = 0x4bd6c0u32;
            let __t4: u32 = 0xfacu32;
            let __t5: i32 = 16i32;
            (m.call(
                0x12c6c0,
                &[rt::sx(__t3), rt::sx(__t4), __t5 as i64 as u64],
                &[],
            )
            .0 as u32)
        } as u32);
        m.w_u32(__a, __v);
    }
    if ((m.r_u32(this.wrapping_add(0x10 /* classBRIEFING_TASK::pAnm */)) as u32) == 0u32) {
        m.w_u8(this /* classBRIEFING_TASK::mStep */, 2u8);
        return;
    }
    {
        let __t6: u32 = m.r_u32(this.wrapping_add(0x10 /* classBRIEFING_TASK::pAnm */));
        {
            let _ = m.call(0x335ac0, &[rt::sx(__t6)], &[]);
        }
    };
    m.w_u8(0x4ea14bu32, 0u8);
    {
        let __t7: u32 = 0x4f0830u32;
        let __t8: u8 = 1u8;
        let __t9: u32 = 3u32;
        {
            let _ = m.call(0x219580, &[rt::sx(__t7), __t8 as u64, rt::sx(__t9)], &[]);
        }
    };
    {
        let __t10: u32 = 0x4bf9c0u32;
        let __t11: u8 = 1u8;
        {
            let _ = m.call(0x13c830, &[rt::sx(__t10), __t11 as u64], &[]);
        }
    };
    {
        let __t12: u32 = 0x4ecd50u32;
        let __t13: u8 = 3u8;
        {
            let _ = m.call(0x12feb0, &[rt::sx(__t12), __t13 as u64], &[]);
        }
    };
    {
        let __t14: u32 = 0x4ecd50u32;
        let __t15: u8 = 3u8;
        {
            let _ = m.call(0x12ffa0, &[rt::sx(__t14), __t15 as u64], &[]);
        }
    };
    {
        let __t16: u32 = 0x4bf9c0u32;
        let __t17: u8 = 3u8;
        let __t18: u8 = m.r_u8(this.wrapping_add(0x2c /* classBRIEFING_TASK::mStage */));
        {
            let _ = m.call(0x13c030, &[rt::sx(__t16), __t17 as u64, __t18 as u64], &[]);
        }
    };
    {
        let __a = this.wrapping_add(8 /* classBRIEFING_TASK::pTex0 */);
        let __v = {
            let __t19: u32 = 0x4ecd50u32;
            let __t20: u8 = 3u8;
            let __t21: u32 = 0x6010u32;
            (m.call(0x12f0a0, &[rt::sx(__t19), __t20 as u64, rt::sx(__t21)], &[])
                .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    {
        let __a = this.wrapping_add(0xc /* classBRIEFING_TASK::pTex1 */);
        let __v = {
            let __t22: u32 = 0x4ecd50u32;
            let __t23: u8 = 3u8;
            let __t24: u32 = 0x6110u32;
            (m.call(0x12f0a0, &[rt::sx(__t22), __t23 as u64, rt::sx(__t24)], &[])
                .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    m.w_i32(this.wrapping_add(0x18 /* classBRIEFING_TASK::m18 */), 0i32);
    {
        let __t25: u32 = 0x503b40u32;
        let __t26: u16 = 60u16;
        let __t27: u32 = 0u32;
        let __t28: u32 = 0u32;
        let __t29: u8 = 255u8;
        let __t30: u32 = 0xfffffdu32;
        {
            let _ = m.call(
                0x21e680,
                &[
                    rt::sx(__t25),
                    __t26 as u64,
                    rt::sx(__t27),
                    rt::sx(__t28),
                    __t29 as u64,
                    rt::sx(__t30),
                ],
                &[],
            );
        }
    };
    {
        let __t31: u32 = 0x7000400u32;
        let __t32: u32 = (this as u32);
        let __t33: u32 = 0x0u32;
        let __t34: u32 = 0u32;
        let __t35: i8 = 0i8;
        let __t36: u8 = 0u8;
        {
            let _ = m.call(
                0x22ba60,
                &[
                    rt::sx(__t31),
                    rt::sx(__t32),
                    rt::sx(__t33),
                    rt::sx(__t34),
                    __t35 as i64 as u64,
                    __t36 as u64,
                ],
                &[],
            );
        }
    };
    m.w_u8(0x507ec8u32, 1u8);
    {
        let __a = this.wrapping_add(0x14 /* classBRIEFING_TASK::pData */);
        let __v = 0x46efe0u32.wrapping_add(
            (m.r_u8(this.wrapping_add(0x2c /* classBRIEFING_TASK::mStage */)) as u32)
                .wrapping_mul(8),
        );
        m.w_u32(__a, __v);
    }
}

pub(super) fn run_3366f0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_init_3366f0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classBRIEFING_TASK::main_loop` at `0x336860` (560 bytes), from `c_briefing_task/336860_main_loop.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn main_loop_336860(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    main_loop_336860_body(&mut m, this)
}

fn main_loop_336860_body(m: &mut Mem<'_>, this: u32) {
    let mut i: i32 = 0i32;
    's0: {
        match (m.r_u8(this /* classBRIEFING_TASK::mMode */) as i32) {
            0i32 => {
                {
                    let __t1: u32 = this;
                    {
                        let _ = m.call(0x3366f0, &[rt::sx(__t1)], &[]);
                    }
                };
            }
            1i32 => {
                's1: {
                    let __entry: usize =
                        match (m.r_u8(this.wrapping_add(1 /* classBRIEFING_TASK::mStep */)) as i32)
                        {
                            0i32 => 0,
                            1i32 => 1,
                            2i32 => 2,
                            _ => 3,
                        };
                    if __entry <= 0 {
                        m.w_u8(this.wrapping_add(1 /* classBRIEFING_TASK::mStep */), 1u8);
                        m.w_u8(this.wrapping_add(2 /* classBRIEFING_TASK::mRno2 */), 0u8);
                        m.w_i32(this.wrapping_add(0x18 /* classBRIEFING_TASK::m18 */), 0i32);
                    }
                    if __entry <= 1 {
                        {
                            let __t2: u32 = this;
                            {
                                let _ = m.call(0x336590, &[rt::sx(__t2)], &[]);
                            }
                        };
                        break 's1;
                    }
                    if __entry <= 2 {
                        's2: {
                            let __entry: usize = match (m
                                .r_u8(this.wrapping_add(2 /* classBRIEFING_TASK::mRno2 */))
                                as i32)
                            {
                                0i32 => 0,
                                1i32 => 1,
                                _ => 2,
                            };
                            if __entry <= 0 {
                                m.w_u8(this.wrapping_add(2 /* classBRIEFING_TASK::mRno2 */), 1u8);
                                let _ = {
                                    let __t3: u32 = 0x503b40u32;
                                    let __t4: u16 = 30u16;
                                    let __t5: u32 = 0u32;
                                    let __t6: u32 = 0u32;
                                    let __t7: u8 = 255u8;
                                    let __t8: u32 = 0xfffffdu32;
                                    (m.call(
                                        0x21e780,
                                        &[
                                            rt::sx(__t3),
                                            __t4 as u64,
                                            rt::sx(__t5),
                                            rt::sx(__t6),
                                            __t7 as u64,
                                            rt::sx(__t8),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                                {
                                    let __t9: u32 = 0x8000400u32;
                                    let __t10: u32 = (this as u32);
                                    let __t11: u32 = 0x0u32;
                                    let __t12: u32 = 0u32;
                                    let __t13: i8 = 0i8;
                                    let __t14: u8 = 0u8;
                                    {
                                        let _ = m.call(
                                            0x22ba60,
                                            &[
                                                rt::sx(__t9),
                                                rt::sx(__t10),
                                                rt::sx(__t11),
                                                rt::sx(__t12),
                                                __t13 as i64 as u64,
                                                __t14 as u64,
                                            ],
                                            &[],
                                        );
                                    }
                                };
                            }
                            if __entry <= 1 {
                                if !({
                                    let __t15: u32 = 0x503b40u32;
                                    (m.call(0x21e8e0, &[rt::sx(__t15)], &[]).0 as u32)
                                } != 0)
                                {
                                    if (m.r_u32(
                                        this.wrapping_add(0x10 /* classBRIEFING_TASK::m10 */),
                                    ) != 0)
                                    {
                                        {
                                            let __t16: u32 = 0x4bd6c0u32;
                                            let __t17: u32 = m.r_u32(this.wrapping_add(
                                                0x10, /* classBRIEFING_TASK::m10 */
                                            ));
                                            {
                                                let _ = m.call(
                                                    0x12c5c0,
                                                    &[rt::sx(__t16), rt::sx(__t17)],
                                                    &[],
                                                );
                                            }
                                        };
                                    }
                                    m.w_u8(this /* classBRIEFING_TASK::mMode */, 0u8);
                                    m.w_u8(
                                        this.wrapping_add(1 /* classBRIEFING_TASK::mStep */),
                                        0u8,
                                    );
                                    m.w_u8(
                                        this.wrapping_add(2 /* classBRIEFING_TASK::mRno2 */),
                                        0u8,
                                    );
                                    m.w_u8(
                                        this.wrapping_add(3 /* classBRIEFING_TASK::mRno3 */),
                                        0u8,
                                    );
                                    i = 0i32;
                                    'l3: loop {
                                        m.step();
                                        if !(i < 5i32) {
                                            break;
                                        }
                                        m.w_u32(
                                            0x4ea184u32.wrapping_add((i as u32).wrapping_mul(4)),
                                            0u32,
                                        );
                                        m.w_u32(
                                            0x4ea170u32.wrapping_add((i as u32).wrapping_mul(4)),
                                            0u32,
                                        );
                                        i = i.wrapping_add(1i32);
                                    }
                                    {
                                        let __t18: u32 = 0x4bd720u32;
                                        let __t19: u32 = 0x144150u32;
                                        {
                                            let _ = m.call(
                                                0x12e1d0,
                                                &[rt::sx(__t18), rt::sx(__t19)],
                                                &[],
                                            );
                                        }
                                    };
                                } else {
                                    {
                                        let __t20: u32 = this;
                                        {
                                            let _ = m.call(0x336040, &[rt::sx(__t20)], &[]);
                                        }
                                    };
                                }
                                break 's2;
                            }
                        }
                        break 's1;
                    }
                }
            }
            _ => {
                m.w_u8(this /* classBRIEFING_TASK::mMode */, 0u8);
                m.w_u8(this.wrapping_add(1 /* classBRIEFING_TASK::mStep */), 0u8);
                m.w_u8(this.wrapping_add(2 /* classBRIEFING_TASK::mRno2 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classBRIEFING_TASK::mRno3 */), 0u8);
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
                    let __t21: u32 = 0x4bd720u32;
                    let __t22: u32 = 0x144150u32;
                    {
                        let _ = m.call(0x12e1d0, &[rt::sx(__t21), rt::sx(__t22)], &[]);
                    }
                };
            }
        }
    }
}

pub(super) fn run_336860(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        main_loop_336860_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `Briefing_task_main` at `0x336a90` (76 bytes), from `c_briefing_task/336a90_Briefing_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn briefing_task_main_336a90(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    briefing_task_main_336a90_body(&mut m)
}

fn briefing_task_main_336a90_body(m: &mut Mem<'_>) {
    m.w_u8(0x558550u32, 0u8);
    m.w_u8(0x558550u32.wrapping_add(1), 0u8);
    m.w_u8(0x558550u32.wrapping_add(2), 0u8);
    m.w_u8(0x558550u32.wrapping_add(3), 0u8);
    'l0: while true {
        m.step();
        {
            let __t1: u32 = 0x558550u32;
            {
                let _ = m.call(0x336860, &[rt::sx(__t1)], &[]);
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

pub(super) fn run_336a90(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        briefing_task_main_336a90_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `briefing_task_main_336a90_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_336a90_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_336a90_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_336a90_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
{
            let __t1: u32 = 0x558550u32;
            {
                let _ = m.call(0x336860, &[rt::sx(__t1)], &[]);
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
