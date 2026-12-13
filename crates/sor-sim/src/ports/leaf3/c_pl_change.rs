//! `c_pl_change`: `classPL_CHANGE`, the player-character swap sequence.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Global byte set when the swap sequence initialises.
const PL_CHANGE_FLAG: u32 = 0x4ea14b;

/// `classPL_CHANGE::init()` at 0x310440.
///
/// Sets the global flag at 0x4ea14b to 1 and resets the four sub-routine
/// bytes.
pub fn pl_change_init(g: &mut dyn Guest, pc: u32) {
    g.write_u8(PL_CHANGE_FLAG, 1);
    g.write_u8(pc, 0);
    g.write_u8(pc.wrapping_add(1), 0);
    g.write_u8(pc.wrapping_add(2), 0);
    g.write_u8(pc.wrapping_add(3), 0);
}

pub fn pl_change_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    pl_change_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
