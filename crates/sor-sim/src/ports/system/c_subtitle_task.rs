//! Draft translations of `c_subtitle_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classSUBTITLE_TASK::main_loop` at `0x363fc0` (536 bytes), from `c_subtitle_task/363fc0_main_loop.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn main_loop_363fc0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    main_loop_363fc0_body(&mut m, this)
}

fn main_loop_363fc0_body(m: &mut Mem<'_>, this: u32) {
    let mut pPckt: u32 = 0u32;
    's0: {
        match (m.r_u8(this /* classSUBTITLE_TASK::mMode */) as i32) {
            0i32 => {
                m.w_u8(this /* classSUBTITLE_TASK::mMode */, 1u8);
                m.w_u8(this.wrapping_add(9 /* classSUBTITLE_TASK::m9 */), 0u8);
                if ((m.r_u8(0x4be2d9u32) as i32) > 0i32) {
                    {
                        let __a = this.wrapping_add(8 /* classSUBTITLE_TASK::m8 */);
                        let __v = ((m.r_u8(0x4be2d9u32) as i32).wrapping_sub(1i32) as u8);
                        m.w_u8(__a, __v);
                    }
                } else {
                    m.w_u8(this.wrapping_add(8 /* classSUBTITLE_TASK::m8 */), 0u8);
                }
                let _ = {
                    let __t1: u32 = 0x4f0830u32;
                    let __t2: u8 = 1u8;
                    let __t3: u32 = 3u32;
                    (m.call(0x219580, &[rt::sx(__t1), __t2 as u64, rt::sx(__t3)], &[])
                        .0 as i32)
                };
                m.w_i16(this.wrapping_add(0xa /* classSUBTITLE_TASK::ma */), 0i16);
                {
                    let __t4: u32 = 0x4bf9c0u32;
                    let __t5: u8 = 1u8;
                    {
                        let _ = m.call(0x13c830, &[rt::sx(__t4), __t5 as u64], &[]);
                    }
                };
                {
                    let __t6: u32 = 0x4ecd50u32;
                    let __t7: u8 = 3u8;
                    {
                        let _ = m.call(0x12feb0, &[rt::sx(__t6), __t7 as u64], &[]);
                    }
                };
                {
                    let __t8: u32 = 0x4ecd50u32;
                    let __t9: u8 = 3u8;
                    {
                        let _ = m.call(0x12ffa0, &[rt::sx(__t8), __t9 as u64], &[]);
                    }
                };
                let _ = {
                    let __t10: u32 = 0x503b40u32;
                    let __t11: u16 = 1u16;
                    let __t12: u32 = 0u32;
                    let __t13: u32 = 0u32;
                    let __t14: u8 = 255u8;
                    let __t15: u32 = 0xfffffdu32;
                    (m.call(
                        0x21e780,
                        &[
                            rt::sx(__t10),
                            __t11 as u64,
                            rt::sx(__t12),
                            rt::sx(__t13),
                            __t14 as u64,
                            rt::sx(__t15),
                        ],
                        &[],
                    )
                    .0 as i32)
                };
                {
                    let __t16: u32 = 0x4bf9c0u32;
                    let __t17: u8 = 5u8;
                    let __t18: u8 = 0u8;
                    {
                        let _ = m.call(0x13c030, &[rt::sx(__t16), __t17 as u64, __t18 as u64], &[]);
                    }
                };
            }
            1i32 => {
                's1: {
                    match (m.r_u8(this.wrapping_add(1 /* classSUBTITLE_TASK::mStep */)) as i32) {
                        0i32 => {
                            m.w_u8(this.wrapping_add(1 /* classSUBTITLE_TASK::mStep */), 1u8);
                            m.w_i16(this.wrapping_add(0xa /* classSUBTITLE_TASK::ma */), 0i16);
                        }
                        1i32 => {
                            {
                                let __t19: u32 = this;
                                {
                                    let _ = m.call(0x363e80, &[rt::sx(__t19)], &[]);
                                }
                            };
                        }
                        2i32 => {
                            m.w_u8(this /* classSUBTITLE_TASK::mMode */, 0u8);
                            m.w_u8(this.wrapping_add(1 /* classSUBTITLE_TASK::mStep */), 0u8);
                            m.w_u8(this.wrapping_add(2 /* classSUBTITLE_TASK::mRno2 */), 0u8);
                            m.w_u8(this.wrapping_add(3 /* classSUBTITLE_TASK::mRno3 */), 0u8);
                            m.w_i16(this.wrapping_add(0xa /* classSUBTITLE_TASK::ma */), 0i16);
                            m.w_u8(0x4be2f5u32, 0u8);
                            {
                                let __t20: u32 = 0x4bd720u32;
                                let __t21: u32 = 0x144150u32;
                                {
                                    let _ = m.call(0x12e1d0, &[rt::sx(__t20), rt::sx(__t21)], &[]);
                                }
                            };
                        }
                        _ => {}
                    }
                }
                if (({
                    pPckt = {
                        let __t22: u32 = 0x4ea140u32;
                        let __t23: u32 = 32u32;
                        (m.call(0x1e8f00, &[rt::sx(__t22), rt::sx(__t23)], &[]).0 as u32)
                    };
                    let __t24: u32 = pPckt;
                    __t24
                } as u32)
                    != 0u32)
                {
                    m.w_u32(pPckt, 0x80000000u32);
                    m.w_u32(pPckt.wrapping_add(4), 0x18180246u32);
                    {
                        let __a = pPckt.wrapping_add(4);
                        let __v = (m.r_u32(pPckt.wrapping_add(4)) | 0x32000u32);
                        m.w_u32(__a, __v);
                    }
                    m.w_u8(pPckt.wrapping_add(0xf), 128u8);
                    m.w_u32(pPckt.wrapping_add(8), 0x80000000u32);
                    m.w_u32(pPckt.wrapping_add(0x10), 0x79007000u32);
                    m.w_u32(pPckt.wrapping_add(0x14), 0u32);
                    m.w_u32(pPckt.wrapping_add(0x18), 0x1c002000u32);
                    {
                        let __t25: u32 = 0x4f0800u32;
                        let __t26: u32 = pPckt;
                        let __t27: u32 = 0u32;
                        {
                            let _ = m.call(
                                0x1378e0,
                                &[rt::sx(__t25), rt::sx(__t26), rt::sx(__t27)],
                                &[],
                            );
                        }
                    };
                }
            }
            _ => {
                m.w_u8(this /* classSUBTITLE_TASK::mMode */, 0u8);
                m.w_u8(this.wrapping_add(1 /* classSUBTITLE_TASK::mStep */), 0u8);
                m.w_u8(this.wrapping_add(2 /* classSUBTITLE_TASK::mRno2 */), 0u8);
                m.w_u8(this.wrapping_add(3 /* classSUBTITLE_TASK::mRno3 */), 0u8);
                {
                    let __t28: u32 = 0x4bd720u32;
                    let __t29: u32 = 0x144150u32;
                    {
                        let _ = m.call(0x12e1d0, &[rt::sx(__t28), rt::sx(__t29)], &[]);
                    }
                };
            }
        }
    }
}

pub(super) fn run_363fc0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        main_loop_363fc0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `Subtitle_task_main` at `0x3641e0` (76 bytes), from `c_subtitle_task/3641e0_Subtitle_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn subtitle_task_main_3641e0(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    subtitle_task_main_3641e0_body(&mut m)
}

fn subtitle_task_main_3641e0_body(m: &mut Mem<'_>) {
    m.w_u8(0x55f810u32, 0u8);
    m.w_u8(0x55f810u32.wrapping_add(1), 0u8);
    m.w_u8(0x55f810u32.wrapping_add(2), 0u8);
    m.w_u8(0x55f810u32.wrapping_add(3), 0u8);
    'l0: while true {
        m.step();
        {
            let __t1: u32 = 0x55f810u32;
            {
                let _ = m.call(0x363fc0, &[rt::sx(__t1)], &[]);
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

pub(super) fn run_3641e0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        subtitle_task_main_3641e0_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `subtitle_task_main_3641e0_body`: the parked call to 0x12e190 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_3641e0_12e190(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_3641e0_12e190_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_3641e0_12e190_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
{
            let __t1: u32 = 0x55f810u32;
            {
                let _ = m.call(0x363fc0, &[rt::sx(__t1)], &[]);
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
