//! `ctrl08`: enemy controller type 0x08.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `ctrl08_move_die(classCTRL*)` at 0x323140.
///
/// Switches the controller to its "dead" routine: routine bytes
/// `+0x14..+0x17` become `2, 0, 0, 0`.
pub fn ctrl08_move_die(g: &mut dyn Guest, ctrl: u32) {
    g.write_u8(ctrl.wrapping_add(20), 2);
    g.write_u8(ctrl.wrapping_add(21), 0);
    g.write_u8(ctrl.wrapping_add(22), 0);
    g.write_u8(ctrl.wrapping_add(23), 0);
}

pub fn ctrl08_move_die_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl08_move_die(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
