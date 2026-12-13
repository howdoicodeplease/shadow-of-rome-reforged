//! `em44`: enemy type 44.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `em44_check_damage(classEMNPC_EX*)` at 0x29fb10: never reacts; returns 0.
pub fn em44_check_damage(_g: &mut dyn Guest, _em: u32) -> u32 {
    0
}

pub fn em44_check_damage_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = em44_check_damage(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `em44_check_normal(classEMNPC_EX*)` at 0x29fb20.
///
/// When the free flag (+0x19) is set, switches to routine `1, 0` (bytes
/// +0x16/+0x17) and returns 1; otherwise returns 0.
pub fn em44_check_normal(g: &mut dyn Guest, em: u32) -> u32 {
    if g.read_u8(em.wrapping_add(25)) != 0 {
        g.write_u8(em.wrapping_add(22), 1);
        g.write_u8(em.wrapping_add(23), 0);
        1
    } else {
        0
    }
}

pub fn em44_check_normal_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = em44_check_normal(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}
