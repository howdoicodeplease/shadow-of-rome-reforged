//! `c_screen_effect`: screen-effect slot lookup.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classSCREFC::get_effect(SCREFC_ID, SCREFC_HDR*)` at 0x2e6320.
///
/// Searches the 16 effect slots (0x200 bytes each, id byte first) for effect
/// `id`, starting after slot `start` (or at slot 0 if `start` is null).
/// Returns the slot address, or 0.
pub fn screfc_get_effect(g: &mut dyn Guest, this: u32, id: i64, start: u32) -> u32 {
    let mut n: u32 = 0;
    if start != 0 {
        let d = start.wrapping_sub(this) as i32;
        n = (d / 512).wrapping_add(1) as u32;
    }
    let id = id as u8;
    while n < 16 {
        if g.read_u8(this.wrapping_add(n << 9)) == id {
            return this.wrapping_add(n << 9);
        }
        n += 1;
    }
    0
}

pub fn screfc_get_effect_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = screfc_get_effect(g, i[0] as u32, i[1] as i64, i[2] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}
