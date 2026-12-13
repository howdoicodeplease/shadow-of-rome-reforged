//! `c_weapon_man`: weapon manager (`classWEAPON_MAN`).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classWEAPON_MAN::area_init()` at 0x308920.
///
/// Clears the word at +0x0 (the weapon area count).
pub fn weapon_man_area_init(g: &mut dyn Guest, man: u32) {
    g.write_u32(man, 0);
}

pub fn weapon_man_area_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    weapon_man_area_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `classWEAPON_MAN::init()` at 0x308980.
///
/// Clears the weapon-break areas: count (+0x4) and array pointer (+0x8).
pub fn weapon_man_init(g: &mut dyn Guest, man: u32) {
    g.write_u32(man.wrapping_add(4), 0);
    g.write_u32(man.wrapping_add(8), 0);
}

pub fn weapon_man_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    weapon_man_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// Most distinct 8-byte list nodes EE main RAM (32 MB) can hold. A longer
/// walk is a cycle, which hangs the original; the port stops there.
const MAX_LIST_NODES: u32 = 0x0200_0000 / 8;

/// Guest address of the head of the dropped-weapon list.
pub const WEP_LIST_HEAD: u32 = 0x004e_69f0;

/// `classWEAPON_MAN::wait_wep_num_get()` at 0x3085a0.
///
/// Counts weapons lying in wait: walks the weapon list (next at +0x0,
/// weapon at +0x4) and counts the live ones (flag bit 3 clear) whose state
/// byte +0x397 is not 2, 8, 9, 11 or 13.
pub fn weapon_man_wait_wep_num_get(g: &mut dyn Guest, _man: u32) -> i32 {
    let mut num = 0i32;
    let mut node = g.read_u32(WEP_LIST_HEAD);
    let mut walked = 0;
    while node != 0 && walked < MAX_LIST_NODES {
        walked += 1;
        let w = g.read_u32(node.wrapping_add(4));
        if g.read_u8(w) & 8 == 0 && !matches!(g.read_i8(w.wrapping_add(919)), 2 | 8 | 9 | 11 | 13) {
            num += 1;
        }
        node = g.read_u32(node);
    }
    num
}

pub fn weapon_man_wait_wep_num_get_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    let r = weapon_man_wait_wep_num_get(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}
