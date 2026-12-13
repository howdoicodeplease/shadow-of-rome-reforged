//! `om85`: object 0x85.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `om85_die(classOM*)` at 0x313b60: switches to the death routine, step 1
/// (`mRno0 = 2`, `mRno1 = 1`, the others 0).
pub fn om85_die(g: &mut dyn Guest, om: u32) {
    g.write_u8(om.wrapping_add(20), 2);
    g.write_u8(om.wrapping_add(21), 1);
    g.write_u8(om.wrapping_add(22), 0);
    g.write_u8(om.wrapping_add(23), 0);
}

pub fn om85_die_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    om85_die(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
