//! `omff`: object-model program 0xff.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `Omff_prog(classOM*)` at 0x2affd0: an empty object program.
pub fn omff_prog(_g: &mut dyn Guest, _om: u32) {}

pub fn omff_prog_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    omff_prog(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
