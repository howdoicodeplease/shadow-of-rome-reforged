//! Draft translations of `c_dvd_task` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `Dvd_part_load_sub` at `0x281c30` (472 bytes), from `c_dvd_task/281c30_Dvd_part_load_sub.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn dvd_part_load_sub_281c30(
    g: &mut dyn Guest,
    file_id: i32,
    load_adr: u32,
    load_idx: u32,
    load_size: u32,
    pFn: u32,
    wait: u8,
) {
    let mut m = Mem::new(g);
    dvd_part_load_sub_281c30_body(&mut m, file_id, load_adr, load_idx, load_size, pFn, wait)
}

fn dvd_part_load_sub_281c30_body(
    m: &mut Mem<'_>,
    mut file_id: i32,
    mut load_adr: u32,
    mut load_idx: u32,
    mut load_size: u32,
    mut pFn: u32,
    mut wait: u8,
) {
    {
        let __a = 0x4b1d08u32;
        let __v = m.r_u32(0x4be2d0u32);
        m.w_u32(__a, __v);
    }
    if ((m.r_u8(0x524660u32) as i32) == 3i32) {
        if (file_id >= 0i32) {
            let _ = {
                let __t1: u32 = 0x526a10u32;
                let __t2: u32 = 0x4a02d0u32;
                (m.call(0x127870, &[rt::sx(__t1), rt::sx(__t2)], &[]).0 as u32)
            };
            let _ = {
                let __t3: u32 = 0x526a10u32;
                let __t4: u32 = {
                    let __a = (m.r_u32(0x524140u32)).wrapping_add((file_id as u32).wrapping_mul(4));
                    m.r_u32(__a)
                };
                (m.call(0x127468, &[rt::sx(__t3), rt::sx(__t4)], &[]).0 as u32)
            };
        } else {
            let _ = {
                let __t5: u32 = 0x526a10u32;
                let __t6: u32 = pFn;
                (m.call(0x127870, &[rt::sx(__t5), rt::sx(__t6)], &[]).0 as u32)
            };
        }
        'l0: while ({
            let __a = (m.r_u32(0x4b1d08u32)).wrapping_add(0xa /* __anon_rec1::busy */);
            m.r_u8(__a)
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
        if ({
            let __t9: i32 = 3i32;
            let __t10: u32 = m.r_u32(0x4b1d08u32);
            let __t11: i32 = (-1i32);
            let __t12: u32 = 0x526a10u32;
            let __t13: i32 = 0i32;
            (m.call(
                0x2812e0,
                &[
                    __t9 as i64 as u64,
                    rt::sx(__t10),
                    __t11 as i64 as u64,
                    rt::sx(__t12),
                    __t13 as i64 as u64,
                ],
                &[],
            )
            .0 as u32)
        } != 0)
        {
            let _ = {
                let __t14: u32 = m.r_u32(0x4b1d08u32);
                let __t15: u32 = load_adr;
                let __t16: u32 = load_idx;
                let __t17: u32 = load_size;
                (m.call(
                    0x27e230,
                    &[rt::sx(__t14), rt::sx(__t15), rt::sx(__t16), rt::sx(__t17)],
                    &[],
                )
                .0 as i32)
            };
        }
    } else {
        if ({
            let __t18: i32 = 3i32;
            let __t19: u32 = m.r_u32(0x4b1d08u32);
            let __t20: i32 = file_id;
            let __t21: u32 = 0x0u32;
            let __t22: i32 = 0i32;
            (m.call(
                0x2812e0,
                &[
                    __t18 as i64 as u64,
                    rt::sx(__t19),
                    __t20 as i64 as u64,
                    rt::sx(__t21),
                    __t22 as i64 as u64,
                ],
                &[],
            )
            .0 as u32)
        } != 0)
        {
            let _ = {
                let __t23: u32 = m.r_u32(0x4b1d08u32);
                let __t24: u32 = load_adr;
                let __t25: u32 = load_idx;
                let __t26: u32 = load_size;
                (m.call(
                    0x27e230,
                    &[rt::sx(__t23), rt::sx(__t24), rt::sx(__t25), rt::sx(__t26)],
                    &[],
                )
                .0 as i32)
            };
        }
    }
    if (wait != 0) {
        'l0: while !({
            let __t27: u32 = m.r_u32(0x4b1d08u32);
            dvd_part_load_sub_281c30__dvd_load_sub_end_check(m, __t27)
        } != 0)
        {
            m.step();
            let _ = {
                let __t28: i32 = m.r_i32(0x524658u32);
                (m.call(0x10ed20, &[__t28 as i64 as u64], &[]).0 as i32)
            };
            {
                let _ = m.call(0x27fd80, &[], &[]);
            };
            let _ = {
                let __t29: i32 = m.r_i32(0x524658u32);
                (m.call(0x10ed00, &[__t29 as i64 as u64], &[]).0 as i32)
            };
        }
    }
}

fn dvd_part_load_sub_281c30__dvd_load_sub_end_check(m: &mut Mem<'_>, mut p: u32) -> i32 {
    let mut v: i32 = 0i32;
    let mut ret: i32 = 0i32;
    let mut c: i8 = 0i8;
    ret = 0i32;
    if ((m.r_u32(p.wrapping_add(4 /* CMS_BGM_STREAM::handle */)) as u32) == 0u32) {
        v = 1i32;
    } else {
        c = {
            let __a = (m.r_u32(p.wrapping_add(4 /* CMS_BGM_STREAM::handle */)))
                .wrapping_add(2 /* CMS_HANDLE::state */);
            m.r_i8(__a)
        };
        if ((c as i32) < 0i32) {
            v = (-1i32);
        } else {
            v = ((((c as i32) ^ 3i32) != 0i32) as i32);
        }
    }
    if (v == 0i32) {
        m.w_i16(p.wrapping_add(0xa /* __anon_rec1::ma */), 0i16);
        let _ = {
            let __t1: u32 = p;
            (m.call(0x281290, &[rt::sx(__t1)], &[]).0 as i32)
        };
        ret = 1i32;
    }
    return ret;
}

pub(super) fn run_281c30(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        dvd_part_load_sub_281c30_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as i32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
            rt_arg(int, 3) as u32,
            rt_arg(int, 4) as u32,
            rt_arg(int, 5) as u8,
        );
        (0, Ps2F32::ZERO)
    }
}

/// `Dvd_iWakeupCmsThread` at `0x281e30` (44 bytes), from `c_dvd_task/281e30_Dvd_iWakeupCmsThread.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn dvd_iwakeupcmsthread_281e30(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    dvd_iwakeupcmsthread_281e30_body(&mut m)
}

fn dvd_iwakeupcmsthread_281e30_body(m: &mut Mem<'_>) {
    let mut value: i32 = 0i32;
    value = m.r_i32(0x524650u32);
    if (value != 0i32) {
        let _ = {
            let __t1: i32 = value;
            (m.call(0x10fba8, &[__t1 as i64 as u64], &[]).0 as i32)
        };
    }
    return;
}

pub(super) fn run_281e30(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        dvd_iwakeupcmsthread_281e30_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

/// `Dvd_task_main` at `0x281e60` (88 bytes), from `c_dvd_task/281e60_Dvd_task_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn dvd_task_main_281e60(g: &mut dyn Guest) {
    let mut m = Mem::new(g);
    dvd_task_main_281e60_body(&mut m)
}

fn dvd_task_main_281e60_body(m: &mut Mem<'_>) {
    'l0: while true {
        m.step();
        if (m.r_i32(0x524658u32) >= 0i32) {
            {
                let _ = m.call(0x281000, &[], &[]);
            };
            if ({
                let __t1: i32 = m.r_i32(0x524658u32);
                (m.call(0x10ed30, &[__t1 as i64 as u64], &[]).0 as i32)
            } >= 0i32)
            {
                {
                    let _ = m.call(0x27fd80, &[], &[]);
                };
                {
                    let __t2: i32 = m.r_i32(0x524658u32);
                    {
                        let _ = m.call(0x10ed00, &[__t2 as i64 as u64], &[]);
                    }
                };
            }
        }
        {
            let _ = m.call(0x10ec00, &[], &[]);
        };
    }
}

pub(super) fn run_281e60(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        dvd_task_main_281e60_body(&mut Mem::with_args(g, int, float));
        (0, Ps2F32::ZERO)
    }
}

// ---- resume variants: generated by tools/resumegen, do not edit ----

/// Resume variant of `dvd_task_main_281e60_body`: the parked call to 0x10ec00 returns, then the
/// rest runs as in the original (see `tools/resumegen`).
pub(super) fn resume_281e60_10ec00(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {

resume_281e60_10ec00_body(&mut Mem::with_args(g, int, float));
(0, Ps2F32::ZERO)
}

#[allow(unreachable_code, unused_labels, unused_variables, unused_mut, unused_assignments, non_snake_case, clippy::all)]
fn resume_281e60_10ec00_body(m: &mut Mem<'_>) {
let mut __resumed = true;
'l0: loop {
if __resumed {
__resumed = false;
let _ = m.resume_call();

} else {
m.step();
if (m.r_i32(0x524658u32) >= 0i32) {
            {
                let _ = m.call(0x281000, &[], &[]);
            };
            if ({
                let __t1: i32 = m.r_i32(0x524658u32);
                (m.call(0x10ed30, &[__t1 as i64 as u64], &[]).0 as i32)
            } >= 0i32)
            {
                {
                    let _ = m.call(0x27fd80, &[], &[]);
                };
                {
                    let __t2: i32 = m.r_i32(0x524658u32);
                    {
                        let _ = m.call(0x10ed00, &[__t2 as i64 as u64], &[]);
                    }
                };
            }
        }
{
            let _ = m.call(0x10ec00, &[], &[]);
        };
}
}
}
// ---- end of resume variants ----
