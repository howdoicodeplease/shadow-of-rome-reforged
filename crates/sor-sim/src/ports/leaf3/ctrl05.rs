//! `ctrl05`: controller type 05.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `ctrl05_move_die(classCTRL*)` at 0x2f3840.
///
/// "Die" step of the controller: does nothing.
pub fn ctrl05_move_die(_g: &mut dyn Guest, _ctrl: u32) {}

pub fn ctrl05_move_die_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl05_move_die(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `ctrl05_move_init(classCTRL*)` at 0x2f3ac0.
///
/// Enters the move routine: `mRno1..3` = 1, 0, 0.
pub fn ctrl05_move_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(21), 1);
    g.write_u8(ctrl.wrapping_add(22), 0);
    g.write_u8(ctrl.wrapping_add(23), 0);
}

pub fn ctrl05_move_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl05_move_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `ctrl05_init(classCTRL*)` at 0x2f3b00.
///
/// Starts the controller: routine `mRno0..3` = 1, 0, 0, 0.
pub fn ctrl05_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(20), 1);
    g.write_u8(ctrl.wrapping_add(21), 0);
    g.write_u8(ctrl.wrapping_add(22), 0);
    g.write_u8(ctrl.wrapping_add(23), 0);
}

pub fn ctrl05_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl05_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
