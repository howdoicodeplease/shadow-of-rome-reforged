//! Draft translations of `c_dvd` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `Dvd_CreateCmsThread` at `0x281e10` (28 bytes), from `c_dvd/Dvd_CreateCmsThread.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn dvd_createcmsthread_281e10(g: &mut dyn Guest, a: u32, b: u32) -> i32 {
    let mut m = Mem::new(g);
    dvd_createcmsthread_281e10_body(&mut m, a, b)
}

fn dvd_createcmsthread_281e10_body(m: &mut Mem<'_>, mut a: u32, mut b: u32) -> i32 {
    return {
        let __t1: u32 = 0x523f00u32;
        let __t2: u32 = 0x281e60u32;
        let __t3: u32 = a;
        let __t4: u32 = b;
        (m.call(
            0x27db20,
            &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3), rt::sx(__t4)],
            &[],
        )
        .0 as i32)
    };
}

pub(super) fn run_281e10(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(dvd_createcmsthread_281e10_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}
