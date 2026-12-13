//! `c_pause_menu`: the in-game pause menu task.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classPAUSE_MENU::exit()` at 0x349380. Does nothing.
pub fn pause_menu_exit(_g: &mut dyn Guest, _this: u32) {}

pub fn pause_menu_exit_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    pause_menu_exit(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `classPAUSE_MENU::data_init()` at 0x34ab10. Does nothing.
pub fn pause_menu_data_init(_g: &mut dyn Guest, _this: u32) {}

pub fn pause_menu_data_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    pause_menu_data_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// Restart-area table: `{s16 area, s8 cursor, s8 level}` records ending
/// with a negative area (0x46faa0).
const RESTART_AREA_TBL: u32 = 0x0046_faa0;
/// Default pause menu item table (0x46fbb0).
const MENU_TBL: u32 = 0x0046_fbb0;
/// Menu table with a "restart" entry, used in restart areas (0x46fbd0).
const MENU_TBL_RESTART: u32 = 0x0046_fbd0;
/// Variants of the two tables used while flag 0x4be318 is set.
const MENU_TBL_ALT: u32 = 0x0046_fc00;
const MENU_TBL_RESTART_ALT: u32 = 0x0046_fc20;
/// Current area number (u16).
const CURRENT_AREA: u32 = 0x004b_e2e8;
/// Player's equipped armour id (u16); bits 4..7 give its kind.
const PLAYER_ARMOR: u32 = 0x004b_e338;
/// Selects the alternate menu tables when non-zero.
const MENU_ALT_FLAG: u32 = 0x004b_e318;

/// `classPAUSE_MENU::init(int mode)` at 0x34a900.
///
/// Resets the menu state, then picks its item table: the restart-capable
/// table (and its preset cursor) when the current area and the player's
/// armour level (kind 0/3 = 0, 1 = 1, else 2) match a restart-area entry,
/// the alternate tables while flag 0x4be318 is set. Counts the table's
/// items (ids >= 0, 4-byte records) into `mNum` (+0x6).
pub fn pause_menu_init(g: &mut dyn Guest, this: u32, _mode: i32) {
    g.write_u8(this, 0);
    g.write_u8(this.wrapping_add(1), 0);
    g.write_u8(this.wrapping_add(2), 0);
    g.write_u8(this.wrapping_add(3), 0);
    g.write_u8(this.wrapping_add(4), 0);
    g.write_u8(this.wrapping_add(5), 0);
    g.write_u16(this.wrapping_add(0xa), 0);
    g.write_u8(this.wrapping_add(6), 0);
    g.write_u8(this.wrapping_add(7), 4);
    g.write_u32(this.wrapping_add(0x10), MENU_TBL);
    let mut rat = RESTART_AREA_TBL;
    let mut area = g.read_i16(rat);
    if area >= 0 {
        let cur = i32::from(g.read_u16(CURRENT_AREA));
        let kind = (i32::from(g.read_u16(PLAYER_ARMOR)) >> 4) & 0xf;
        let lv: i8 = match kind {
            0 | 3 => 0,
            1 => 1,
            _ => 2,
        };
        loop {
            if i32::from(area) == cur && g.read_i8(rat.wrapping_add(3)) == lv {
                g.write_u32(this.wrapping_add(0x10), MENU_TBL_RESTART);
                let cursor = g.read_u8(rat.wrapping_add(2));
                g.write_u8(this.wrapping_add(3), cursor);
                break;
            }
            rat = rat.wrapping_add(4);
            area = g.read_i16(rat);
            if area < 0 {
                break;
            }
        }
    }
    if g.read_u8(MENU_ALT_FLAG) != 0 {
        let tbl = if g.read_u32(this.wrapping_add(0x10)) == MENU_TBL {
            MENU_TBL_ALT
        } else {
            MENU_TBL_RESTART_ALT
        };
        g.write_u32(this.wrapping_add(0x10), tbl);
    }
    let mut p = g.read_u32(this.wrapping_add(0x10));
    while g.read_i8(p) >= 0 {
        let n = g.read_u8(this.wrapping_add(6));
        p = p.wrapping_add(4);
        g.write_u8(this.wrapping_add(6), n.wrapping_add(1));
    }
}

pub fn pause_menu_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    pause_menu_init(g, i[0] as u32, i[1] as i32);
    (0, Ps2F32::ZERO)
}
