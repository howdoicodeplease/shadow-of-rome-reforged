//! `c_effect` functions on the boot path (draft from `tools/decomp2rs`, verified by port-check).

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classEFC_SYS::init` at `0x18fdc0` (556 bytes), from `c_effect/18fdc0_init.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn init_18fdc0(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    init_18fdc0_body(&mut m, this)
}

fn init_18fdc0_body(m: &mut Mem<'_>, this: u32) {
    {
        let __t1: u32 = this;
        {
        let _ = m.call(0x1ec440, &[rt::sx(__t1)], &[]);
    }
    };
    m.w_u32(0x4fe700u32, 0x190850u32);
    m.w_u32(0x4fe700u32.wrapping_add(4), 0x1908b0u32);
    m.w_u32(0x4fe700u32.wrapping_add(8), 0x191220u32);
    m.w_u32(0x4fe700u32.wrapping_add(0xc), 0x179df0u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x14), 0x198400u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x18), 0x21bfa0u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x1c), 0x1a8c90u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x20), 0x1a74f0u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x24), 0x1cfa50u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x30), 0x1cfce0u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x34), 0x1d04a0u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x38), 0x1d1120u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x3c), 0x1d1700u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x40), 0x2773c0u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x44), 0x27bde0u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x48), 0x298d90u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x4c), 0x2a7550u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x50), 0x2b2030u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x54), 0x2e6f60u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x58), 0x2e7f40u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x5c), 0x2f0e90u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x60), 0x2f5e80u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x64), 0x30c490u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x68), 0x31afc0u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x6c), 0x31f9b0u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x70), 0x330d10u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x74), 0x331b20u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x78), 0x352e40u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x7c), 0x353ee0u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x80), 0x38d5b0u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x84), 0x38d5f0u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x88), 0x3e9cb0u32);
    m.w_u32(0x4fe700u32.wrapping_add(0x8c), 0x3f0450u32);
}

pub(super) fn run_18fdc0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        init_18fdc0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

