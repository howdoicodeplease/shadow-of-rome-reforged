//! `em36`: enemy 0x36, an invulnerable NPC (life 0xffff, `mMuteki_flag`
//! 0xff).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `em36_damage(classEMNPC_CORE*)` at 0x332f60: takes no damage.
pub fn em36_damage(_g: &mut dyn Guest, _em: u32) {}

pub fn em36_damage_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em36_damage(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `em36_damage_set(classEMNPC_CORE*, int)` at 0x332f70.
///
/// Damage kinds 5 and 15 set the byte at +0x71e to 3; every other kind
/// is ignored. Always returns 1.
pub fn em36_damage_set(g: &mut dyn Guest, em: u32, dmg_id: i32) -> i32 {
    if dmg_id == 5 || dmg_id == 15 {
        g.write_u8(em.wrapping_add(1822), 3);
    }
    1
}

pub fn em36_damage_set_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = em36_damage_set(g, i[0] as u32, i[1] as i32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `Em36_move(classEMNPC_CORE*)` at 0x333070: sets bit 36 of the 64-bit
/// `mCondition2` (+0x30).
pub fn em36_move(g: &mut dyn Guest, em: u32) {
    let c = g.read_u64(em.wrapping_add(48));
    g.write_u64(em.wrapping_add(48), c | (16u64 << 32));
}

pub fn em36_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em36_move(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `Em36_init(classEMNPC_CORE*)` at 0x333090.
///
/// Installs the move, damage and damage-set handlers, sets `mCtrl_attr`
/// bit 0, makes the NPC invulnerable with 0xffff life, clears its map
/// colour and enters move step 1.
pub fn em36_init(g: &mut dyn Guest, em: u32) {
    g.write_u32(em.wrapping_add(1688), 0x33_3070);
    g.write_u32(em.wrapping_add(1692), 0x33_2f60);
    g.write_u32(em.wrapping_add(1736), 0x33_2f70);
    let attr = g.read_u32(em.wrapping_add(1808));
    g.write_u32(em.wrapping_add(1808), attr | 1);
    g.write_u8(em.wrapping_add(1229), 0xff);
    g.write_u16(em.wrapping_add(896), 0xffff);
    g.write_u16(em.wrapping_add(898), 0xffff);
    g.write_u8(em.wrapping_add(1235), 0);
    g.write_u8(em.wrapping_add(21), 1);
    g.write_u8(em.wrapping_add(22), 0);
    g.write_u8(em.wrapping_add(23), 0);
}

pub fn em36_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em36_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
