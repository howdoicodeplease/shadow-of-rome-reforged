//! Draft translations of `c_thunk` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `func_100218` at `0x100218` (8 bytes), from `c_thunk/100218.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn func_100218_100218(
    g: &mut dyn Guest,
    a0: i32,
    a1: i32,
    a2: i32,
    a3: i32,
    t0: i32,
    t1: i32,
    t2: i32,
    t3: i32,
) -> i32 {
    let mut m = Mem::new(g);
    func_100218_100218_body(&mut m, a0, a1, a2, a3, t0, t1, t2, t3)
}

fn func_100218_100218_body(
    m: &mut Mem<'_>,
    mut a0: i32,
    mut a1: i32,
    mut a2: i32,
    mut a3: i32,
    mut t0: i32,
    mut t1: i32,
    mut t2: i32,
    mut t3: i32,
) -> i32 {
    return {
        let __t1: i32 = a0;
        let __t2: i32 = a1;
        let __t3: i32 = a2;
        let __t4: i32 = a3;
        let __t5: i32 = t0;
        let __t6: i32 = t1;
        let __t7: i32 = t2;
        let __t8: i32 = t3;
        (m.call(
            0x119458,
            &[
                __t1 as i64 as u64,
                __t2 as i64 as u64,
                __t3 as i64 as u64,
                __t4 as i64 as u64,
                __t5 as i64 as u64,
                __t6 as i64 as u64,
                __t7 as i64 as u64,
                __t8 as i64 as u64,
            ],
            &[],
        )
        .0 as i32)
    };
}

pub(super) fn run_100218(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(func_100218_100218_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as i32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as i32,
            rt_arg(int, 3) as i32,
            rt_arg(int, 4) as i32,
            rt_arg(int, 5) as i32,
            rt_arg(int, 6) as i32,
            rt_arg(int, 7) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

/// `func_12e180` at `0x12e180` (8 bytes), from `c_thunk/12e180.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn func_12e180_12e180(
    g: &mut dyn Guest,
    a0: i32,
    a1: i32,
    a2: i32,
    a3: i32,
    t0: i32,
    t1: i32,
    t2: i32,
    t3: i32,
) -> i32 {
    let mut m = Mem::new(g);
    func_12e180_12e180_body(&mut m, a0, a1, a2, a3, t0, t1, t2, t3)
}

fn func_12e180_12e180_body(
    m: &mut Mem<'_>,
    mut a0: i32,
    mut a1: i32,
    mut a2: i32,
    mut a3: i32,
    mut t0: i32,
    mut t1: i32,
    mut t2: i32,
    mut t3: i32,
) -> i32 {
    return {
        let __t1: i32 = m.r_i32((a0 as u32).wrapping_add(0x19c));
        let __t2: i32 = a1;
        let __t3: i32 = a2;
        let __t4: i32 = a3;
        let __t5: i32 = t0;
        let __t6: i32 = t1;
        let __t7: i32 = t2;
        let __t8: i32 = t3;
        (m.call(
            0x10ed00,
            &[
                __t1 as i64 as u64,
                __t2 as i64 as u64,
                __t3 as i64 as u64,
                __t4 as i64 as u64,
                __t5 as i64 as u64,
                __t6 as i64 as u64,
                __t7 as i64 as u64,
                __t8 as i64 as u64,
            ],
            &[],
        )
        .0 as i32)
    };
}

pub(super) fn run_12e180(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(func_12e180_12e180_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as i32,
            rt_arg(int, 1) as i32,
            rt_arg(int, 2) as i32,
            rt_arg(int, 3) as i32,
            rt_arg(int, 4) as i32,
            rt_arg(int, 5) as i32,
            rt_arg(int, 6) as i32,
            rt_arg(int, 7) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}
