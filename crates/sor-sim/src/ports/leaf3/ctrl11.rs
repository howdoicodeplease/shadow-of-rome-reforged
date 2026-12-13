//! `ctrl11`: controller script 0x11 (routine-number state machine).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `ctrl11_init(classCTRL*)` at 0x34f840.
///
/// Advances the controller to its move phase: `mRno0..3` (+0x14..+0x17)
/// become 1, 0, 0, 0.
pub fn ctrl11_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(0x14), 1);
    g.write_u8(ctrl.wrapping_add(0x15), 0);
    g.write_u8(ctrl.wrapping_add(0x16), 0);
    g.write_u8(ctrl.wrapping_add(0x17), 0);
}

pub fn ctrl11_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl11_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
