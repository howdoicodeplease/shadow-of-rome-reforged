//! `c_om_color`: per-object colour animation banks.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classOM_COLOR::init()` at 0x2ef6f0.
///
/// Clears all eight banks: data pointer (+0x8 + 4*n) and set number (+n).
pub fn om_color_init(g: &mut dyn Guest, this: u32) {
    for n in 0..8 {
        g.write_u32(this.wrapping_add(8 + 4 * n), 0);
        g.write_u8(this.wrapping_add(n), 0);
    }
}

pub fn om_color_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    om_color_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
