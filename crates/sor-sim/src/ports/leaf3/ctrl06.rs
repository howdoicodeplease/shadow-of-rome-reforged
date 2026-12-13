//! `ctrl06`: controller type 06.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Guest address of `ctrl06_tbl`, 0x30-byte entries indexed by the
/// controller's type byte (+0x18).
pub const CTRL06_TBL: u32 = 0x0046_9840;

/// `ctrl06_move_init(classCTRL*)` at 0x304550.
///
/// Enters the move routine: sets the halfword at +0x3b4 to 1, points
/// `mFree[0]` (+0x3b0) at entry `[+0x18]` of `ctrl06_tbl`, then
/// `mRno1..3` = 1, 0, 0.
pub fn ctrl06_move_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u16(ctrl.wrapping_add(948), 1);
    let idx = g.read_u8(ctrl.wrapping_add(24)) as u32;
    g.write_u32(ctrl.wrapping_add(944), CTRL06_TBL.wrapping_add(idx * 0x30));
    g.write_u8(ctrl.wrapping_add(21), 1);
    g.write_u8(ctrl.wrapping_add(22), 0);
    g.write_u8(ctrl.wrapping_add(23), 0);
}

pub fn ctrl06_move_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl06_move_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `ctrl06_init(classCTRL*)` at 0x3045b0.
///
/// Starts the controller: routine `mRno0..3` = 1, 0, 0, 0.
pub fn ctrl06_init(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(20), 1);
    g.write_u8(ctrl.wrapping_add(21), 0);
    g.write_u8(ctrl.wrapping_add(22), 0);
    g.write_u8(ctrl.wrapping_add(23), 0);
}

pub fn ctrl06_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl06_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
