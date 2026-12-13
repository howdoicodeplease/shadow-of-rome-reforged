//! `c_map`: map-screen helpers.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `pl_control(classPLAYER*)` at 0x2fc370.
///
/// Merges the previous frame's condition flags into the current ones:
/// `mCondition |= mCondition_old` (+0x20 |= +0x28) and
/// `mCondition2 |= mCondition2_old` (+0x30 |= +0x38), all 64-bit.
pub fn pl_control(g: &mut dyn Guest, pl: u32) {
    let a = g.read_u64(pl.wrapping_add(0x20));
    let b = g.read_u64(pl.wrapping_add(0x28));
    g.write_u64(pl.wrapping_add(0x20), a | b);
    let a = g.read_u64(pl.wrapping_add(0x30));
    let b = g.read_u64(pl.wrapping_add(0x38));
    g.write_u64(pl.wrapping_add(0x30), a | b);
}

pub fn pl_control_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    pl_control(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
