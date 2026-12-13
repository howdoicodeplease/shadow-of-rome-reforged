//! `ctrl0a`: controller script 0x0a (routine-number state machine).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `ctrl0a_move_die(classCTRL*)` at 0x3282f0. Does nothing.
pub fn ctrl0a_move_die(_g: &mut dyn Guest, _ctrl: u32) {}

pub fn ctrl0a_move_die_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl0a_move_die(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `ctrl0a_move_init(classCTRL*)` at 0x328420.
///
/// Sets the sub-routine numbers `mRno1..3` (+0x15..+0x17) to 1, 0, 0.
pub fn ctrl0a_move_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(0x15), 1);
    g.write_u8(ctrl.wrapping_add(0x16), 0);
    g.write_u8(ctrl.wrapping_add(0x17), 0);
}

pub fn ctrl0a_move_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl0a_move_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `ctrl0a_init(classCTRL*)` at 0x328460.
///
/// Advances the controller to its move phase: `mRno0..3` become 1, 0, 0, 0.
pub fn ctrl0a_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(0x14), 1);
    g.write_u8(ctrl.wrapping_add(0x15), 0);
    g.write_u8(ctrl.wrapping_add(0x16), 0);
    g.write_u8(ctrl.wrapping_add(0x17), 0);
}

pub fn ctrl0a_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl0a_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
