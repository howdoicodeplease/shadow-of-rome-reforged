//! `om80`: object (OM) type 0x80 callbacks.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `om80_die(classOM*)` at 0x299c20.
///
/// Switches the object to its death routine: `mRno0..3` (+0x14..+0x17)
/// become 2, 0, 0, 0.
pub fn om80_die(g: &mut dyn Guest, om: u32) {
    g.write_u8(om.wrapping_add(0x14), 2);
    g.write_u8(om.wrapping_add(0x15), 0);
    g.write_u8(om.wrapping_add(0x16), 0);
    g.write_u8(om.wrapping_add(0x17), 0);
}

pub fn om80_die_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    om80_die(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
