//! `ctrl0f`: enemy controller type 0x0f.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `ctrl0f_move_die(classCTRL*)` at 0x333250: does nothing.
pub fn ctrl0f_move_die(_g: &mut dyn Guest, _ctrl: u32) {}

pub fn ctrl0f_move_die_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl0f_move_die(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `ctrl0f_init(classCTRL*)` at 0x333470.
///
/// Moves the controller to its main routine: routine bytes `+0x14..+0x17`
/// become `1, 0, 0, 0`.
pub fn ctrl0f_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(20), 1);
    g.write_u8(ctrl.wrapping_add(21), 0);
    g.write_u8(ctrl.wrapping_add(22), 0);
    g.write_u8(ctrl.wrapping_add(23), 0);
}

pub fn ctrl0f_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl0f_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
