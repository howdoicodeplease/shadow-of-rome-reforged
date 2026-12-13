//! Draft translations of `c_init_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classINIT_TASK::task_init` at `0x298660` (340 bytes), from `c_init_task/298660_task_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_init_298660(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_init_298660_body(&mut m, this)
}

fn task_init_298660_body(m: &mut Mem<'_>, this: u32) {
    {
        let __a = 0x4ea168u32;
        let __v = (m.r_u32(0x4ea168u32) | 0x8000000u32);
        m.w_u32(__a, __v);
    }
    m.w_u8(this /* classINIT_TASK::mRno0 */, 1u8);
    {
        let __t1: u32 = 0x4ecd50u32;
        let __t2: u8 = 0u8;
        {
            let _ = m.call(0x12feb0, &[rt::sx(__t1), __t2 as u64], &[]);
        }
    };
    {
        let __t3: u32 = 0x4ecd50u32;
        let __t4: u8 = 0u8;
        {
            let _ = m.call(0x12ffa0, &[rt::sx(__t3), __t4 as u64], &[]);
        }
    };
    {
        let __t5: u32 = 0x4ecd50u32;
        let __t6: u8 = 1u8;
        {
            let _ = m.call(0x12feb0, &[rt::sx(__t5), __t6 as u64], &[]);
        }
    };
    {
        let __t7: u32 = 0x4ecd50u32;
        let __t8: u8 = 1u8;
        {
            let _ = m.call(0x12ffa0, &[rt::sx(__t7), __t8 as u64], &[]);
        }
    };
    {
        let __t9: u32 = 0x4ecd50u32;
        let __t10: u8 = 3u8;
        {
            let _ = m.call(0x12feb0, &[rt::sx(__t9), __t10 as u64], &[]);
        }
    };
    {
        let __t11: u32 = 0x4ecd50u32;
        let __t12: u8 = 3u8;
        {
            let _ = m.call(0x12ffa0, &[rt::sx(__t11), __t12 as u64], &[]);
        }
    };
    {
        let __t13: u32 = 0x4bd6c0u32;
        let __t14: u32 = 0x1c12000u32;
        let __t15: u32 = 0x3c9800u32;
        {
            let _ = m.call(
                0x12c7d0,
                &[rt::sx(__t13), rt::sx(__t14), rt::sx(__t15)],
                &[],
            );
        }
    };
    {
        let __t16: u32 = 0x4bf9c0u32;
        let __t17: u8 = 0u8;
        {
            let _ = m.call(0x13c830, &[rt::sx(__t16), __t17 as u64], &[]);
        }
    };
    {
        let __t18: u32 = 0x4f0830u32;
        let __t19: u8 = 0u8;
        let __t20: u32 = 3u32;
        {
            let _ = m.call(0x219580, &[rt::sx(__t18), __t19 as u64, rt::sx(__t20)], &[]);
        }
    };
    {
        let __t21: u32 = 0x4e7490u32;
        {
            let _ = m.call(0x18fdc0, &[rt::sx(__t21)], &[]);
        }
    };
    {
        let __t22: u32 = 0x551140u32;
        {
            let _ = m.call(0x2f08d0, &[rt::sx(__t22)], &[]);
        }
    };
    {
        let __t23: u32 = 0x4bf9c0u32;
        {
            let _ = m.call(0x13c640, &[rt::sx(__t23)], &[]);
        }
    };
    {
        let __t24: u32 = 0x4bf9c0u32;
        let __t25: i32 = 1i32;
        {
            let _ = m.call(0x13c5c0, &[rt::sx(__t24), __t25 as i64 as u64], &[]);
        }
    };
    {
        let __t26: u32 = 0x4e6980u32;
        {
            let _ = m.call(0x158f70, &[rt::sx(__t26)], &[]);
        }
    };
    {
        let __t27: u32 = 0x523bd0u32;
        {
            let _ = m.call(0x26b490, &[rt::sx(__t27)], &[]);
        }
    };
    {
        let __a = 0x4ea168u32;
        let __v = (m.r_u32(0x4ea168u32) & 0xf7ffffffu32);
        m.w_u32(__a, __v);
    }
    {
        let __a = 0x4ea168u32;
        let __v = (m.r_u32(0x4ea168u32) & 0xffffefffu32);
        m.w_u32(__a, __v);
    }
}

pub(super) fn run_298660(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_init_298660_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `Init_task_main` at `0x2987c0` (312 bytes), from `c_init_task/2987c0_Init_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn init_task_main_2987c0(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    init_task_main_2987c0_body(&mut m)
}

fn init_task_main_2987c0_body(m: &mut Mem<'_>) {
    m.w_u8(0x53cf60u32 /* classINIT_TASK::mRno0 */, 0u8);
    m.w_u8(0x53cf60u32.wrapping_add(1 /* classINIT_TASK::mRno1 */), 0u8);
    m.w_u8(0x53cf60u32.wrapping_add(2 /* classINIT_TASK::mRno2 */), 0u8);
    m.w_u8(0x53cf60u32.wrapping_add(3 /* classINIT_TASK::mRno3 */), 0u8);
    'l0: loop {
        m.step();
        's1: {
            match (m.r_u8(0x53cf60u32 /* classINIT_TASK::mRno0 */) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x53cf60u32;
                        {
                            let _ = m.call(0x298660, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    m.w_u8(0x53cf60u32 /* classINIT_TASK::mRno0 */, 2u8);
                }
                _ => {
                    {
                        let __t2: u32 = 0x53cf60u32;
                        init_task_main_2987c0__init_task_task_exit(m, __t2)
                    };
                }
            }
        }
        {
            let __t3: u32 = 0x4bd720u32;
            let __t4: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t3), __t4 as u64], &[]);
            }
        };
    }
}

fn init_task_main_2987c0__init_task_task_exit(m: &mut Mem<'_>, this: u32) {
    let mut i: i32 = 0i32;
    m.w_u8(this /* classINIT_TASK::mRno0 */, 0u8);
    m.w_u8(this.wrapping_add(1 /* classINIT_TASK::mRno1 */), 0u8);
    m.w_u8(this.wrapping_add(2 /* classINIT_TASK::mRno2 */), 0u8);
    m.w_u8(this.wrapping_add(3 /* classINIT_TASK::mRno3 */), 0u8);
    i = 0i32;
    'l0: loop {
        m.step();
        if !(i < 5i32) {
            break;
        }
        m.w_i32(0x4ea184u32.wrapping_add((i as u32).wrapping_mul(4)), 0i32);
        m.w_i32(0x4ea170u32.wrapping_add((i as u32).wrapping_mul(4)), 0i32);
        i = i.wrapping_add(1i32);
    }
    m.w_u8(0x4c4590u32, 0u8);
    {
        let __a = 0x4ea168u32;
        let __v = (m.r_u32(0x4ea168u32) & 0xf7ffffffu32);
        m.w_u32(__a, __v);
    }
    {
        let __t1: u32 = 0x4bd720u32;
        let __t2: u32 = 0x1405c0u32;
        {
            let _ = m.call(0x12e1d0, &[rt::sx(__t1), rt::sx(__t2)], &[]);
        }
    };
}

pub(super) fn run_2987c0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        init_task_main_2987c0_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `init_task_main_2987c0_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_2987c0_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_2987c0_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_2987c0_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
's1: {
            match (m.r_u8(0x53cf60u32 /* classINIT_TASK::mRno0 */) as i32) {
                0i32 => {
                    {
                        let __t1: u32 = 0x53cf60u32;
                        {
                            let _ = m.call(0x298660, &[rt::sx(__t1)], &[]);
                        }
                    };
                }
                1i32 => {
                    m.w_u8(0x53cf60u32 /* classINIT_TASK::mRno0 */, 2u8);
                }
                _ => {
                    {
                        let __t2: u32 = 0x53cf60u32;
                        init_task_main_2987c0__init_task_task_exit(m, __t2)
                    };
                }
            }
        }
{
            let __t3: u32 = 0x4bd720u32;
            let __t4: u8 = 1u8;
            {
                let _ = m.call(0x12e190, &[rt::sx(__t3), __t4 as u64], &[]);
            }
        };
}
}
}
// ---- end of resume variants ----
