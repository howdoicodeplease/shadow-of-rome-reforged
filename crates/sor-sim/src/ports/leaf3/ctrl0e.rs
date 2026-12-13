//! `ctrl0e`: controller 0x0e. Its routine numbers `mRno0..3` live at
//! +0x14..+0x17 of `classCTRL`.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `ctrl0e_move_die(classCTRL*)` at 0x3330f0: nothing to do on death.
pub fn ctrl0e_move_die(_g: &mut dyn Guest, _ctrl: u32) {}

pub fn ctrl0e_move_die_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl0e_move_die(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `ctrl0e_move_init(classCTRL*)` at 0x3331d0: enters move step 1
/// (`mRno1 = 1`, `mRno2 = mRno3 = 0`).
pub fn ctrl0e_move_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(21), 1);
    g.write_u8(ctrl.wrapping_add(22), 0);
    g.write_u8(ctrl.wrapping_add(23), 0);
}

pub fn ctrl0e_move_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl0e_move_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `ctrl0e_init(classCTRL*)` at 0x333210: switches to the move routine
/// (`mRno0 = 1`, the others 0).
pub fn ctrl0e_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(20), 1);
    g.write_u8(ctrl.wrapping_add(21), 0);
    g.write_u8(ctrl.wrapping_add(22), 0);
    g.write_u8(ctrl.wrapping_add(23), 0);
}

pub fn ctrl0e_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl0e_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
