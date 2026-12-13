//! `ctrl04`: controller type 04.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `ctrl04_move_die(classCTRL*)` at 0x2efac0.
///
/// "Die" step of the controller: does nothing.
pub fn ctrl04_move_die(_g: &mut dyn Guest, _ctrl: u32) {}

pub fn ctrl04_move_die_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl04_move_die(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `ctrl04_init(classCTRL*)` at 0x2efba0.
///
/// Starts the controller: routine `mRno0..3` = 1, 0, 0, 0.
pub fn ctrl04_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(20), 1);
    g.write_u8(ctrl.wrapping_add(21), 0);
    g.write_u8(ctrl.wrapping_add(22), 0);
    g.write_u8(ctrl.wrapping_add(23), 0);
}

pub fn ctrl04_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl04_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
