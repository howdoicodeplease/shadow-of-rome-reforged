//! `c_wp_change`: the weapon/armour change task.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Global byte cleared when the weapon-change task exits (0x4ea14b).
const WP_CHANGE_ACTIVE: u32 = 0x004e_a14b;

/// `classWP_CHANGE::exit()` at 0x318b50.
///
/// Clears the global "weapon change active" byte and reports -1 (finished).
pub fn wp_change_exit(g: &mut dyn Guest, _this: u32) -> i32 {
    g.write_u8(WP_CHANGE_ACTIVE, 0);
    -1
}

pub fn wp_change_exit_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = wp_change_exit(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classWP_CHANGE::main()` at 0x318b60. Always returns 1 (keep running).
pub fn wp_change_main(_g: &mut dyn Guest, _this: u32) -> i32 {
    1
}

pub fn wp_change_main_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = wp_change_main(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// Equipment flags word (0x55223c): 0x10000 = gladiator ex armour 2,
/// 0x4000 = ex armour 1.
const EQUIP_FLAGS: u32 = 0x0055_223c;
/// Non-zero while the ex armour must not be applied (0x5528c1).
const EQUIP_LOCK: u32 = 0x0055_28c1;

/// `classWP_CHANGE::equip_ex_armor()` at 0x318a20.
///
/// Picks the unlocked extra armour (2 if flag 0x10000, else 1 if flag
/// 0x4000, else 0) and, unless locked, writes that armour's part/model ids
/// into the player's equipment table at 0x4be3xx (copying the model numbers
/// from the armour tables at 0x4531xx/0x4532xx). Returns the armour number.
pub fn wp_change_equip_ex_armor(g: &mut dyn Guest, _this: u32) -> u32 {
    let flags = g.read_u32(EQUIP_FLAGS);
    let armor: u32 = if flags & 0x1_0000 != 0 {
        2
    } else if flags & 0x4000 != 0 {
        1
    } else {
        0
    };
    if g.read_u8(EQUIP_LOCK) != 0 {
        return armor;
    }
    if armor == 1 {
        g.write_u16(0x004b_e3a6, 0);
        g.write_u16(0x004b_e338, 4);
        g.write_u16(0x004b_e3a4, 0x74);
        g.write_u16(0x004b_e384, 0x70);
        g.write_u16(0x004b_e386, 0);
        let a = g.read_u16(0x0045_31e0);
        let b = g.read_u16(0x0045_3140);
        g.write_u16(0x004b_e3aa, a);
        g.write_u16(0x004b_e38a, b);
    } else if armor == 2 {
        g.write_u16(0x004b_e3a6, 0);
        g.write_u16(0x004b_e338, 5);
        g.write_u16(0x004b_e3a4, 0x75);
        g.write_u16(0x004b_e384, 0x71);
        g.write_u16(0x004b_e38c, 0x72);
        g.write_u16(0x004b_e386, 0);
        g.write_u16(0x004b_e38e, 0);
        let a = g.read_u16(0x0045_3208);
        let b = g.read_u16(0x0045_3168);
        let c = g.read_u16(0x0045_3190);
        g.write_u16(0x004b_e3aa, a);
        g.write_u16(0x004b_e38a, b);
        g.write_u16(0x004b_e392, c);
    }
    armor
}

pub fn wp_change_equip_ex_armor_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = wp_change_equip_ex_armor(g, i[0] as u32);
    (u64::from(r), Ps2F32::ZERO)
}
