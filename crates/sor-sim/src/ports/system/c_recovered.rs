//! Draft translations of `c_recovered` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classTASK::kill` at `0x12e130` (72 bytes), from `c_recovered/12e130_kill.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn kill_12e130(g: &mut dyn Guest, this: u32, Level: u8) {
    let mut m = Mem::new(g);
    kill_12e130_body(&mut m, this, Level)
}

fn kill_12e130_body(m: &mut Mem<'_>, this: u32, mut Level: u8) {
    let mut slots: u32 = 0u32;
    let mut idx: u32 = 0u32;
    let mut entry: u32 = 0u32;
    let mut flag: u32 = 0u32;
    slots = this;
    idx = (Level as u32).wrapping_shl(6u32);
    entry = (idx.wrapping_add((this as u32)) as u32);
    flag = entry.wrapping_add(4 /* SLOT::flagbytes */);
    if ((m.r_u8(flag) as i32) != 0i32) {
        m.w_u8(flag, 0u8);
        let _ = {
            let __t1: i32 = (m.r_u32(entry /* SLOT::id */) as i32);
            (m.call(0x10eb30, &[__t1 as i64 as u64], &[]).0 as i32)
        };
        let _ = {
            let __t2: i32 = (m.r_u32(entry /* SLOT::id */) as i32);
            (m.call(0x10eaf0, &[__t2 as i64 as u64], &[]).0 as i32)
        };
    }
    return;
}

pub(super) fn run_12e130(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        kill_12e130_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u8,
        );
        (0, Ps2F32::ZERO)
    }
}
