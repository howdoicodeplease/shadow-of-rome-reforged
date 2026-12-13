//! Draft translations of `c_thread` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `chain` at `0x12e1d0` (28 bytes), from `c_thread/chain.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn chain_12e1d0(g: &mut dyn Guest, self_: u32, value: i32) {
    let mut m = Mem::new(g);
    chain_12e1d0_body(&mut m, self_, value)
}

fn chain_12e1d0_body(m: &mut Mem<'_>, mut self_: u32, mut value: i32) {
    {
        let __a = ((m.r_u32(self_.wrapping_add(0x180))).wrapping_add(4u32) as u32);
        let __v = 2u8;
        m.w_u8(__a, __v);
    }
    {
        let __a = ((m.r_u32(self_.wrapping_add(0x180))).wrapping_add(20u32) as u32);
        let __v = value;
        m.w_i32(__a, __v);
    }
    let _ = {
        let __t1: i32 = m.r_i32(self_.wrapping_add(0x19c));
        (m.call(0x10ed00, &[__t1 as i64 as u64], &[]).0 as i32)
    };
}

pub(super) fn run_12e1d0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        chain_12e1d0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}
