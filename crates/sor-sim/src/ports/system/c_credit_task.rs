//! Draft translations of `c_credit_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classCREDIT_TASK::task_init` at `0x3f84a0` (280 bytes), from `c_credit_task/3f84a0_task_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_init_3f84a0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_init_3f84a0_body(&mut m, this)
}

fn task_init_3f84a0_body(m: &mut Mem<'_>, this: u32) {
    let mut self_: u32 = 0u32;
    let mut uVar1: u32 = 0u32;
    let mut pvVar2: u32 = 0u32;
    self_ = this;
    m.w_u8(self_, 1u8);
    m.w_u8(self_.wrapping_add(1), 0u8);
    {
        let __t1: u32 = 0x4bf9c0u32;
        let __t2: i32 = 1i32;
        {
            let _ = m.call(0x13c830, &[rt::sx(__t1), __t2 as i64 as u64], &[]);
        }
    };
    {
        let __t3: u32 = 0x4bd6c0u32;
        let __t4: u32 = 0x1c12000u32;
        let __t5: i32 = 0x3c9800i32;
        {
            let _ = m.call(
                0x12c7d0,
                &[rt::sx(__t3), rt::sx(__t4), __t5 as i64 as u64],
                &[],
            );
        }
    };
    {
        let __t6: u32 = 0x4e69e0u32;
        {
            let _ = m.call(0x16f670, &[rt::sx(__t6)], &[]);
        }
    };
    m.w_u32(0x4ea16cu32, 0u32);
    uVar1 = ({
        let __t7: u32 = 0x4bd6c0u32;
        let __t8: i32 = 0xfaci32;
        let __t9: i32 = 16i32;
        (m.call(
            0x12c6c0,
            &[rt::sx(__t7), __t8 as i64 as u64, __t9 as i64 as u64],
            &[],
        )
        .0 as i32)
    } as u32);
    m.w_u32(self_.wrapping_add(0x28c), uVar1);
    if ((m.r_u32(self_.wrapping_add(0x28c)) as u32) == (0x0u32 as u32)) {
        m.w_u8(self_, 2u8);
    } else {
        let _ = {
            let __t10: u32 = m.r_u32(self_.wrapping_add(0x28c));
            (m.call(0x335ac0, &[rt::sx(__t10)], &[]).0 as i32)
        };
        {
            let __t11: u32 = 0x4ecd50u32;
            let __t12: i32 = 3i32;
            {
                let _ = m.call(0x12feb0, &[rt::sx(__t11), __t12 as i64 as u64], &[]);
            }
        };
        {
            let __t13: u32 = 0x4ecd50u32;
            let __t14: i32 = 3i32;
            {
                let _ = m.call(0x12ffa0, &[rt::sx(__t13), __t14 as i64 as u64], &[]);
            }
        };
        {
            let __t15: u32 = 0x547280u32;
            {
                let _ = m.call(0x2e6390, &[rt::sx(__t15)], &[]);
            }
        };
        {
            let __t16: u32 = 0x564980u32;
            {
                let _ = m.call(0x3c1ba0, &[rt::sx(__t16)], &[]);
            }
        };
        {
            let __t17: u32 = 0x568840u32;
            {
                let _ = m.call(0x3e55a0, &[rt::sx(__t17)], &[]);
            }
        };
        {
            let __t18: u32 = 0x4bf9c0u32;
            let __t19: i32 = 11i32;
            let __t20: i32 = 0i32;
            {
                let _ = m.call(
                    0x13c030,
                    &[rt::sx(__t18), __t19 as i64 as u64, __t20 as i64 as u64],
                    &[],
                );
            }
        };
        pvVar2 = {
            let __t21: u32 = 0x4ecd50u32;
            let __t22: i32 = 3i32;
            let __t23: i32 = 0xf23i32;
            (m.call(
                0x12f0a0,
                &[rt::sx(__t21), __t22 as i64 as u64, __t23 as i64 as u64],
                &[],
            )
            .0 as u32)
        };
        let _ = {
            let __t24: u32 = m.r_u32(self_.wrapping_add(0x28c));
            let __t25: u32 = pvVar2;
            (m.call(0x335950, &[rt::sx(__t24), rt::sx(__t25)], &[]).0 as i32)
        };
    }
    return;
}

pub(super) fn run_3f84a0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_init_3f84a0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `classCREDIT_TASK::main_loop` at `0x3f85c0` (512 bytes), from `c_credit_task/3f85c0_main_loop.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn main_loop_3f85c0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    main_loop_3f85c0_body(&mut m, this)
}

fn main_loop_3f85c0_body(m: &mut Mem<'_>, this: u32) {
    let mut i: i32 = 0i32;
    's0: {
        match (m.r_u8(this /* classCREDIT_TASK::mMode */) as i32) {
            0i32 => {
                {
                    let __t1: u32 = this;
                    {
                        let _ = m.call(0x3f84a0, &[rt::sx(__t1)], &[]);
                    }
                };
            }
            1i32 => {
                's1: {
                    match (m.r_u8(this.wrapping_add(1 /* classCREDIT_TASK::mStep */)) as i32) {
                        0i32 => {
                            if !({
                                let __t2: u32 = 0x503b40u32;
                                (m.call(0x21e8e0, &[rt::sx(__t2)], &[]).0 as u32)
                            } != 0)
                            {
                                m.w_u32(
                                    this.wrapping_add(0x288 /* classCREDIT_TASK::m288 */),
                                    0x4944f0u32,
                                );
                                m.w_i32(
                                    this.wrapping_add(0x290 /* classCREDIT_TASK::m290 */),
                                    0i32,
                                );
                                m.w_i32(
                                    this.wrapping_add(0x294 /* classCREDIT_TASK::m294 */),
                                    0i32,
                                );
                                let _ = {
                                    let __t3: u32 =
                                        this.wrapping_add(8 /* classCREDIT_TASK::m8 */);
                                    let __t4: i32 = 0i32;
                                    let __t5: u32 = 0x280u32;
                                    (m.call(
                                        0x125d58,
                                        &[rt::sx(__t3), __t4 as i64 as u64, rt::sx(__t5)],
                                        &[],
                                    )
                                    .0 as u32)
                                };
                                m.w_u8(0x4ea14bu32, 0u8);
                                let _ = {
                                    let __t6: u32 = 0x503b40u32;
                                    let __t7: u16 = 60u16;
                                    let __t8: u32 = 0u32;
                                    let __t9: u32 = 0u32;
                                    let __t10: u8 = 0u8;
                                    let __t11: u32 = 0xfffffdu32;
                                    (m.call(
                                        0x21e680,
                                        &[
                                            rt::sx(__t6),
                                            __t7 as u64,
                                            rt::sx(__t8),
                                            rt::sx(__t9),
                                            __t10 as u64,
                                            rt::sx(__t11),
                                        ],
                                        &[],
                                    )
                                    .0 as i32)
                                };
                                m.w_u8(this.wrapping_add(1 /* classCREDIT_TASK::mStep */), 1u8);
                            }
                        }
                        1i32 => {
                            {
                                let _ = m.call(0x3f7e70, &[rt::sx(this)], &[]);
                            };
                        }
                        2i32 => {
                            m.w_u8(this /* classCREDIT_TASK::mMode */, 2u8);
                            m.w_u8(this.wrapping_add(1 /* classCREDIT_TASK::mStep */), 0u8);
                            m.w_u8(this.wrapping_add(2 /* classCREDIT_TASK::mRno2 */), 0u8);
                            m.w_u8(this.wrapping_add(3 /* classCREDIT_TASK::mRno3 */), 0u8);
                        }
                        _ => {}
                    }
                }
                {
                    let __t12: u32 = this;
                    {
                        let _ = m.call(0x3f7850, &[rt::sx(__t12)], &[]);
                    }
                };
                if ((m.r_u8(this.wrapping_add(2 /* classCREDIT_TASK::mRno2 */)) as i32) < 3i32) {
                    let _ = {
                        let __t13: u32 =
                            m.r_u32(this.wrapping_add(0x28c /* classCREDIT_TASK::mpSpr */));
                        let __t14: u32 = 12u32;
                        let __t15: u32 = 0u32;
                        let __t16: i32 = 0i32;
                        let __t17: i32 = 0i32;
                        let __t18: i32 = 0xfffff9i32;
                        let __t19: i32 = 3i32;
                        let __t20: u32 = 0x80808080u32;
                        let __t21: i32 = 0x100i32;
                        let __t22: i32 = 0x100i32;
                        let __t23: u16 = 0u16;
                        (m.call(
                            0x334c00,
                            &[
                                rt::sx(__t13),
                                rt::sx(__t14),
                                rt::sx(__t15),
                                __t16 as i64 as u64,
                                __t17 as i64 as u64,
                                __t18 as i64 as u64,
                                __t19 as i64 as u64,
                                rt::sx(__t20),
                                __t21 as i64 as u64,
                                __t22 as i64 as u64,
                                __t23 as u64,
                            ],
                            &[],
                        )
                        .0 as i32)
                    };
                }
            }
            _ => {
                m.w_u8(this /* classCREDIT_TASK::mMode */, 0u8);
                m.w_u8(this.wrapping_add(1 /* classCREDIT_TASK::mStep */), 0u8);
                m.w_u8(this.wrapping_add(2 /* classCREDIT_TASK::mRno2 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classCREDIT_TASK::mRno3 */), 0u8);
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
                if (m.r_u32(this.wrapping_add(0x28c /* classCREDIT_TASK::mpSpr */)) != 0) {
                    {
                        let __t24: u32 = 0x4bd6c0u32;
                        let __t25: u32 =
                            m.r_u32(this.wrapping_add(0x28c /* classCREDIT_TASK::mpSpr */));
                        {
                            let _ = m.call(0x12c5c0, &[rt::sx(__t24), rt::sx(__t25)], &[]);
                        }
                    };
                }
                m.w_u8(0x4be2ffu32, 13u8);
                {
                    let __t26: u32 = 0x4bd720u32;
                    let __t27: u32 = 0x3118d0u32;
                    {
                        let _ = m.call(0x12e1d0, &[rt::sx(__t26), rt::sx(__t27)], &[]);
                    }
                };
            }
        }
    }
}

pub(super) fn run_3f85c0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        main_loop_3f85c0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `Credit_task_main` at `0x3f87c0` (76 bytes), from `c_credit_task/3f87c0_Credit_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn credit_task_main_3f87c0(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    credit_task_main_3f87c0_body(&mut m)
}

fn credit_task_main_3f87c0_body(m: &mut Mem<'_>) {
    m.w_u8(0x569090u32, 0u8);
    m.w_u8(0x569090u32.wrapping_add(1), 0u8);
    m.w_u8(0x569090u32.wrapping_add(2), 0u8);
    m.w_u8(0x569090u32.wrapping_add(3), 0u8);
    'l0: while true {
        m.step();
        {
            let __t1: u32 = 0x569090u32;
            {
                let _ = m.call(0x3f85c0, &[rt::sx(__t1)], &[]);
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

pub(super) fn run_3f87c0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        credit_task_main_3f87c0_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `credit_task_main_3f87c0_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_3f87c0_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_3f87c0_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_3f87c0_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
{
            let __t1: u32 = 0x569090u32;
            {
                let _ = m.call(0x3f85c0, &[rt::sx(__t1)], &[]);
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
