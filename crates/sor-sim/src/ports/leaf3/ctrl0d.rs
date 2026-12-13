//! `ctrl0d`: controller 0x0d. Its routine numbers `mRno0..3` live at
//! +0x14..+0x17 of `classCTRL`.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `ctrl0d_move_die(classCTRL*)` at 0x329160: nothing to do on death.
pub fn ctrl0d_move_die(_g: &mut dyn Guest, _ctrl: u32) {}

pub fn ctrl0d_move_die_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl0d_move_die(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `ctrl0d_move_init(classCTRL*)` at 0x329b10: clears `mFree0` (+0x18)
/// and enters move step 1.
pub fn ctrl0d_move_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(24), 0);
    g.write_u8(ctrl.wrapping_add(21), 1);
    g.write_u8(ctrl.wrapping_add(22), 0);
    g.write_u8(ctrl.wrapping_add(23), 0);
}

pub fn ctrl0d_move_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl0d_move_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `ctrl0d_init(classCTRL*)` at 0x329b50: switches to the move routine
/// and clears `mFree[0]` (+0x3b0).
pub fn ctrl0d_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(20), 1);
    g.write_u8(ctrl.wrapping_add(21), 0);
    g.write_u8(ctrl.wrapping_add(22), 0);
    g.write_u8(ctrl.wrapping_add(23), 0);
    g.write_u32(ctrl.wrapping_add(944), 0);
}

pub fn ctrl0d_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl0d_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
