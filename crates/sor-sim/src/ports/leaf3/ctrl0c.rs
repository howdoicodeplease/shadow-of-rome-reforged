//! `ctrl0c`: controller 0x0c. Its routine numbers `mRno0..3` live at
//! +0x14..+0x17 of `classCTRL`.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `ctrl0c_move_die(classCTRL*)` at 0x328c10: nothing to do on death.
pub fn ctrl0c_move_die(_g: &mut dyn Guest, _ctrl: u32) {}

pub fn ctrl0c_move_die_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl0c_move_die(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `ctrl0c_move_init(classCTRL*)` at 0x328e20: enters move step 1
/// (`mRno1 = 1`, `mRno2 = mRno3 = 0`).
pub fn ctrl0c_move_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(21), 1);
    g.write_u8(ctrl.wrapping_add(22), 0);
    g.write_u8(ctrl.wrapping_add(23), 0);
}

pub fn ctrl0c_move_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl0c_move_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `ctrl0c_init(classCTRL*)` at 0x328e60: switches to the move routine
/// (`mRno0 = 1`, the others 0).
pub fn ctrl0c_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(20), 1);
    g.write_u8(ctrl.wrapping_add(21), 0);
    g.write_u8(ctrl.wrapping_add(22), 0);
    g.write_u8(ctrl.wrapping_add(23), 0);
}

pub fn ctrl0c_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl0c_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
