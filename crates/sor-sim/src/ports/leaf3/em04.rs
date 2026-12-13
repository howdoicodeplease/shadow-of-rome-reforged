//! `em04`: enemy type 04.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `Em04_pushed_check(classEMNPC_EX*)` at 0x2f31d0.
///
/// Returns 1 when the enemy is being pushed (pusher flag at +0x298, or any
/// of the low three bits of the halves at +0x294/+0x296) and bit 0 of the
/// 64-bit condition word at +0x28 is set; otherwise 0.
pub fn em04_pushed_check(g: &mut dyn Guest, em: u32) -> i32 {
    let pushed = g.read_i8(em.wrapping_add(0x298)) != 0
        || (g.read_u16(em.wrapping_add(0x294)) | g.read_u16(em.wrapping_add(0x296))) & 7 != 0;
    if pushed && g.read_u64(em.wrapping_add(0x28)) & 1 != 0 {
        1
    } else {
        0
    }
}

pub fn em04_pushed_check_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = em04_pushed_check(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}
