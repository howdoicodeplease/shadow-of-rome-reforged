//! `ctrl10`: controller 0x10.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `ctrl10_init(classCTRL*)` at 0x3349f0: clears `mFree[0..3]` (+0x3b0)
/// and switches to the move routine.
pub fn ctrl10_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u32(ctrl.wrapping_add(944), 0);
    g.write_u32(ctrl.wrapping_add(948), 0);
    g.write_u32(ctrl.wrapping_add(952), 0);
    g.write_u8(ctrl.wrapping_add(20), 1);
    g.write_u8(ctrl.wrapping_add(21), 0);
    g.write_u8(ctrl.wrapping_add(22), 0);
    g.write_u8(ctrl.wrapping_add(23), 0);
}

pub fn ctrl10_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl10_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
