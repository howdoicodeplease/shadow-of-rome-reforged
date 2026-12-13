//! `ctrl03`: controller type 03.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `ctrl03_init(classCTRL*)` at 0x2efa80.
///
/// Starts the controller: routine `mRno0..3` = 1, 0, 0, 0.
pub fn ctrl03_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(20), 1);
    g.write_u8(ctrl.wrapping_add(21), 0);
    g.write_u8(ctrl.wrapping_add(22), 0);
    g.write_u8(ctrl.wrapping_add(23), 0);
}

pub fn ctrl03_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl03_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
