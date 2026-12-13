//! `c_control`: generic `classCTRL` controller helpers.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classCTRL::ctrl_quit()` at 0x298ed0.
///
/// Ends the controller: writes 2 (quit) as a word over the routine bytes
/// `mRno0..mRno3` at +0x14, clearing the sub-steps at the same time.
pub fn ctrl_ctrl_quit(g: &mut dyn Guest, ctrl: u32) {
    g.write_u32(ctrl.wrapping_add(20), 2);
}

pub fn ctrl_ctrl_quit_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl_ctrl_quit(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `ctrl_dummy_quit(classCTRL*)` at 0x2991a0.
///
/// Quit handler of the dummy controller: clears `mFree[0]` (+0x3b0).
pub fn ctrl_dummy_quit(g: &mut dyn Guest, ctrl: u32) {
    g.write_u32(ctrl.wrapping_add(944), 0);
}

pub fn ctrl_dummy_quit_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl_dummy_quit(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `ctrl_dummy_move(classCTRL*)` at 0x2991b0.
///
/// Move handler of the dummy controller: does nothing.
pub fn ctrl_dummy_move(_g: &mut dyn Guest, _ctrl: u32) {}

pub fn ctrl_dummy_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl_dummy_move(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
