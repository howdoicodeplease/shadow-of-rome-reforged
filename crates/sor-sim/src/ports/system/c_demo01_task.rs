//! Draft translations of `c_demo01_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classDEMO01_TASK::task_init` at `0x21a440` (348 bytes), from `c_demo01_task/21a440_task_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn task_init_21a440(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    task_init_21a440_body(&mut m, this)
}

fn task_init_21a440_body(m: &mut Mem<'_>, this: u32) {
    m.w_u8(this.wrapping_add(off!(classTASK_MODULE, mRno0)), 1u8);
    m.w_u8(this.wrapping_add(off!(classDEMO01_TASK, mCnt8)), 0u8);
    m.w_u8(this.wrapping_add(off!(classDEMO01_TASK, mCnt82)), 0u8);
    m.w_i8(this.wrapping_add(off!(classDEMO01_TASK, mTimer8)), 0i8);
    m.w_i16(this.wrapping_add(off!(classDEMO01_TASK, mTimer16)), 0i16);
    {
        let __t1: u32 = 0x4bf9c0u32;
        let __t2: u8 = 1u8;
        {
            let _ = m.call(0x13c830, &[rt::sx(__t1), __t2 as u64], &[]);
        }
    };
    {
        let __t3: u32 = 0x4ecd50u32;
        let __t4: u8 = 3u8;
        {
            let _ = m.call(0x12feb0, &[rt::sx(__t3), __t4 as u64], &[]);
        }
    };
    {
        let __t5: u32 = 0x4ecd50u32;
        let __t6: u8 = 3u8;
        {
            let _ = m.call(0x12ffa0, &[rt::sx(__t5), __t6 as u64], &[]);
        }
    };
    {
        let __t7: u32 = 0x568840u32;
        {
            let _ = m.call(0x3e55a0, &[rt::sx(__t7)], &[]);
        }
    };
    if ((m.r_u8(0x551401u32) as i32) == 1i32) {
        {
            let __t8: u32 = 0x4bf9c0u32;
            let __t9: u8 = 0u8;
            let __t10: u8 = 4u8;
            {
                let _ = m.call(0x13c030, &[rt::sx(__t8), __t9 as u64, __t10 as u64], &[]);
            }
        };
    } else {
        {
            let __t11: u32 = 0x4bf9c0u32;
            let __t12: u8 = 0u8;
            let __t13: u8 = 1u8;
            {
                let _ = m.call(0x13c030, &[rt::sx(__t11), __t12 as u64, __t13 as u64], &[]);
            }
        };
    }
    {
        let __a = this.wrapping_add(off!(classDEMO01_TASK, pmhDemo_tex));
        let __v = {
            let __t14: u32 = 0x4ecd50u32;
            let __t15: u8 = 3u8;
            let __t16: u32 = 0x1410u32;
            (m.call(0x12f0a0, &[rt::sx(__t14), __t15 as u64, rt::sx(__t16)], &[])
                .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    's0: {
        match (m.r_u8(0x4be2f9u32) as i32) {
            0i32 => {
                m.w_u8(this.wrapping_add(off!(classDEMO01_TASK, mPix_id)), 2u8);
            }
            2i32 => {
                m.w_u8(this.wrapping_add(off!(classDEMO01_TASK, mPix_id)), 1u8);
            }
            1i32 | 9i32 => {
                m.w_u8(this.wrapping_add(off!(classDEMO01_TASK, mPix_id)), 0u8);
            }
            10i32 => {
                m.w_u8(this.wrapping_add(off!(classDEMO01_TASK, mPix_id)), 3u8);
            }
            _ => {
                m.w_u8(this.wrapping_add(off!(classDEMO01_TASK, mPix_id)), 2u8);
            }
        }
    }
    {
        let __t17: u32 = 0x503b40u32;
        let __t18: u16 = 90u16;
        let __t19: u32 = 0u32;
        let __t20: u32 = 0u32;
        let __t21: u8 = 255u8;
        let __t22: u32 = 0xfffffdu32;
        {
            let _ = m.call(
                0x21e680,
                &[
                    rt::sx(__t17),
                    __t18 as u64,
                    rt::sx(__t19),
                    rt::sx(__t20),
                    __t21 as u64,
                    rt::sx(__t22),
                ],
                &[],
            );
        }
    };
}

pub(super) fn run_21a440(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        task_init_21a440_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classDEMO01_TASK, mCnt8) == 0x9);
    assert!(core::mem::offset_of!(sor_types::classDEMO01_TASK, mCnt82) == 0xa);
    assert!(core::mem::offset_of!(sor_types::classDEMO01_TASK, mPix_id) == 0x8);
    assert!(core::mem::offset_of!(sor_types::classDEMO01_TASK, mTimer16) == 0xc);
    assert!(core::mem::offset_of!(sor_types::classDEMO01_TASK, mTimer8) == 0xb);
    assert!(core::mem::offset_of!(sor_types::classDEMO01_TASK, pmhDemo_tex) == 0x10);
    assert!(core::mem::offset_of!(sor_types::classTASK_MODULE, mRno0) == 0x0);
};

/// `classDEMO01_TASK::main_loop` at `0x21a5a0` (520 bytes), from `c_demo01_task/21a5a0_main_loop.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn main_loop_21a5a0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    main_loop_21a5a0_body(&mut m, this)
}

fn main_loop_21a5a0_body(m: &mut Mem<'_>, this: u32) {
    let mut i: i32 = 0i32;
    's0: {
        match (m.r_u8(this /* classDEMO01_TASK::mMode */) as i32) {
            0i32 => {
                {
                    let __t1: u32 = this;
                    {
                        let _ = m.call(0x21a440, &[rt::sx(__t1)], &[]);
                    }
                };
            }
            1i32 => {
                's1: {
                    match (m.r_u8(this.wrapping_add(1 /* classDEMO01_TASK::mStep */)) as i32) {
                        0i32 => {
                            m.w_u8(0x4ea14bu32, 0u8);
                            m.w_u8(this.wrapping_add(1 /* classDEMO01_TASK::mStep */), 1u8);
                            m.w_u8(this.wrapping_add(0xb /* classDEMO01_TASK::mb */), 0u8);
                            m.w_i16(this.wrapping_add(0xc /* classDEMO01_TASK::mc */), 0i16);
                        }
                        1i32 => {
                            {
                                let __t2: u32 = this;
                                {
                                    let _ = m.call(0x21a010, &[rt::sx(__t2)], &[]);
                                }
                            };
                        }
                        2i32 => {
                            's2: {
                                let __entry: usize = match (m
                                    .r_u8(this.wrapping_add(2 /* classDEMO01_TASK::mRno2 */))
                                    as i32)
                                {
                                    0i32 => 0,
                                    1i32 => 1,
                                    _ => 2,
                                };
                                if __entry <= 0 {
                                    m.w_u8(this.wrapping_add(2 /* classDEMO01_TASK::mRno2 */), 1u8);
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
                                }
                                if __entry <= 1 {
                                    if !({
                                        let __t9: u32 = 0x503b40u32;
                                        (m.call(0x21e8e0, &[rt::sx(__t9)], &[]).0 as u32)
                                    } != 0)
                                    {
                                        m.w_u8(this /* classDEMO01_TASK::mMode */, 0u8);
                                        m.w_u8(
                                            this.wrapping_add(1 /* classDEMO01_TASK::mStep */),
                                            0u8,
                                        );
                                        m.w_u8(
                                            this.wrapping_add(2 /* classDEMO01_TASK::mRno2 */),
                                            0u8,
                                        );
                                        m.w_u8(
                                            this.wrapping_add(3 /* classDEMO01_TASK::mRno3 */),
                                            0u8,
                                        );
                                        m.w_u8(
                                            this.wrapping_add(0xb /* classDEMO01_TASK::mb */),
                                            0u8,
                                        );
                                        m.w_i16(
                                            this.wrapping_add(0xc /* classDEMO01_TASK::mc */),
                                            0i16,
                                        );
                                        i = 0i32;
                                        'l3: loop {
                                            m.step();
                                            if !(i < 5i32) {
                                                break;
                                            }
                                            m.w_u32(
                                                0x4ea184u32
                                                    .wrapping_add((i as u32).wrapping_mul(4)),
                                                0u32,
                                            );
                                            m.w_u32(
                                                0x4ea170u32
                                                    .wrapping_add((i as u32).wrapping_mul(4)),
                                                0u32,
                                            );
                                            i = i.wrapping_add(1i32);
                                        }
                                        {
                                            let __t10: u32 = 0x4bd720u32;
                                            let __t11: u32 = 0x1405c0u32;
                                            {
                                                let _ = m.call(
                                                    0x12e1d0,
                                                    &[rt::sx(__t10), rt::sx(__t11)],
                                                    &[],
                                                );
                                            }
                                        };
                                    } else {
                                        {
                                            let __t12: u32 = this;
                                            {
                                                let _ = m.call(0x219f60, &[rt::sx(__t12)], &[]);
                                            }
                                        };
                                    }
                                    break 's2;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {
                m.w_u8(this /* classDEMO01_TASK::mMode */, 0u8);
                m.w_u8(this.wrapping_add(1 /* classDEMO01_TASK::mStep */), 0u8);
                m.w_u8(this.wrapping_add(2 /* classDEMO01_TASK::mRno2 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classDEMO01_TASK::mRno3 */), 0u8);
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
                    let __t13: u32 = 0x4bd720u32;
                    let __t14: u32 = 0x1405c0u32;
                    {
                        let _ = m.call(0x12e1d0, &[rt::sx(__t13), rt::sx(__t14)], &[]);
                    }
                };
            }
        }
    }
}

pub(super) fn run_21a5a0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        main_loop_21a5a0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `Demo01_task_main` at `0x21a7b0` (76 bytes), from `c_demo01_task/21a7b0_Demo01_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn demo01_task_main_21a7b0(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    demo01_task_main_21a7b0_body(&mut m)
}

fn demo01_task_main_21a7b0_body(m: &mut Mem<'_>) {
    m.w_u8(0x503b10u32, 0u8);
    m.w_u8(0x503b10u32.wrapping_add(1), 0u8);
    m.w_u8(0x503b10u32.wrapping_add(2), 0u8);
    m.w_u8(0x503b10u32.wrapping_add(3), 0u8);
    'l0: while true {
        m.step();
        {
            let __t1: u32 = 0x503b10u32;
            {
                let _ = m.call(0x21a5a0, &[rt::sx(__t1)], &[]);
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

pub(super) fn run_21a7b0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        demo01_task_main_21a7b0_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `demo01_task_main_21a7b0_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_21a7b0_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_21a7b0_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_21a7b0_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
{
            let __t1: u32 = 0x503b10u32;
            {
                let _ = m.call(0x21a5a0, &[rt::sx(__t1)], &[]);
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
