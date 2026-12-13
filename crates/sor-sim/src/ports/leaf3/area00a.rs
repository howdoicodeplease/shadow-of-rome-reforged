//! `area00a`: per-frame program of area 0x0a.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `area00a_prog(classAREA*, int)` at 0x2a3d20.
///
/// Area 0x0a has no per-frame logic: the original returns at once.
pub fn area00a_prog(_g: &mut dyn Guest, _area: u32, _arg: i32) {}

pub fn area00a_prog_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    area00a_prog(g, i[0] as u32, i[1] as i32);
    (0, Ps2F32::ZERO)
}
