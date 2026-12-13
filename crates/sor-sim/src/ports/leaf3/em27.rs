//! `em27`: enemy type 27.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `em27_move(classEMNPC_EX*)` at 0x34f880: does nothing.
pub fn em27_move(_g: &mut dyn Guest, _em: u32) {}

pub fn em27_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em27_move(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
