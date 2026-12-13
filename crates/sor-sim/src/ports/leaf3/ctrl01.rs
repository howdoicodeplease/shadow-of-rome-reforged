//! `ctrl01`: controller script 0x01 (routine-number state machine).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `ctrl01_move_die(classCTRL*)` at 0x29bef0. Does nothing.
pub fn ctrl01_move_die(_g: &mut dyn Guest, _ctrl: u32) {}

pub fn ctrl01_move_die_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl01_move_die(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `ctrl01_init(classCTRL*)` at 0x29f810.
///
/// Advances the controller to its move phase: routine numbers
/// (`mRno0..3` at +0x14..+0x17) become 1, 0, 0, 0.
pub fn ctrl01_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(0x14), 1);
    g.write_u8(ctrl.wrapping_add(0x15), 0);
    g.write_u8(ctrl.wrapping_add(0x16), 0);
    g.write_u8(ctrl.wrapping_add(0x17), 0);
}

pub fn ctrl01_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl01_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
