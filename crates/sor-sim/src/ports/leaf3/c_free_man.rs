//! `c_free_man`: the free-memory manager. Up to 32 16-byte entries
//! (address +0x0, id +0x4, size +0x8, status s8 +0xc), count byte at +0x200.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

const COUNT: u32 = 0x200;

/// Index of the first entry whose id is `id`, if any.
fn find(g: &mut dyn Guest, this: u32, id: i64) -> Option<u32> {
    let count = u32::from(g.read_u8(this.wrapping_add(COUNT)));
    (0..count).find(|&n| i64::from(g.read_i32(this.wrapping_add(n * 16 + 4))) == id)
}

/// `classFREE_MAN::background_load()` at 0x2efdc0: clears the background
/// load word (u16 at +0x20c).
pub fn free_man_background_load(g: &mut dyn Guest, this: u32) {
    g.write_u16(this.wrapping_add(0x20c), 0);
}

pub fn free_man_background_load_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    free_man_background_load(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `classFREE_MAN::set_free_status(int id)` at 0x2f0730.
///
/// For the entry with `id`: if its status is 0, marks it 1 and returns 1;
/// otherwise returns the current status. -1 if no entry matches.
pub fn free_man_set_free_status(g: &mut dyn Guest, this: u32, id: i64) -> i32 {
    match find(g, this, id) {
        Some(n) => {
            let st = this.wrapping_add((n << 4) + 12);
            let v = g.read_i8(st);
            if v != 0 {
                return i32::from(v);
            }
            g.write_u8(st, 1);
            1
        }
        None => -1,
    }
}

pub fn free_man_set_free_status_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = free_man_set_free_status(g, i[0] as u32, i[1] as i64);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classFREE_MAN::get_free_status(int id)` at 0x2f0790: the status byte of
/// the entry with `id`, or -1.
pub fn free_man_get_free_status(g: &mut dyn Guest, this: u32, id: i64) -> i32 {
    match find(g, this, id) {
        Some(n) => i32::from(g.read_i8(this.wrapping_add((n << 4) + 12))),
        None => -1,
    }
}

pub fn free_man_get_free_status_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = free_man_get_free_status(g, i[0] as u32, i[1] as i64);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classFREE_MAN::get_free_size(int id)` at 0x2f07e0: the size of the entry
/// with `id`, or 0.
pub fn free_man_get_free_size(g: &mut dyn Guest, this: u32, id: i64) -> u32 {
    match find(g, this, id) {
        Some(n) => g.read_u32(this.wrapping_add((n << 4) + 8)),
        None => 0,
    }
}

pub fn free_man_get_free_size_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = free_man_get_free_size(g, i[0] as u32, i[1] as i64);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `classFREE_MAN::get_free_adrs(int id)` at 0x2f0830: the address of the
/// entry with `id`, or 0.
pub fn free_man_get_free_adrs(g: &mut dyn Guest, this: u32, id: i64) -> u32 {
    match find(g, this, id) {
        Some(n) => g.read_u32(this.wrapping_add(n << 4)),
        None => 0,
    }
}

pub fn free_man_get_free_adrs_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = free_man_get_free_adrs(g, i[0] as u32, i[1] as i64);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `classFREE_MAN::overwrite_check(unsigned char* ptr)` at 0x2f0880.
///
/// Drops entries from the top of the list while their address lies below
/// `ptr` (they would be overwritten). Returns 1 if nothing was dropped.
pub fn free_man_overwrite_check(g: &mut dyn Guest, this: u32, ptr: u32) -> i32 {
    let mut n = i32::from(g.read_u8(this.wrapping_add(COUNT))) - 1;
    let mut r = 1;
    while n >= 0 {
        let adrs = g.read_u32(this.wrapping_add((n as u32) << 4));
        if adrs >= ptr {
            break;
        }
        let c = g.read_u8(this.wrapping_add(COUNT));
        n -= 1;
        r = 0;
        g.write_u8(this.wrapping_add(COUNT), c.wrapping_sub(1));
    }
    r
}

pub fn free_man_overwrite_check_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = free_man_overwrite_check(g, i[0] as u32, i[1] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classFREE_MAN::free_man_init()` at 0x2f08d0: empties the list.
pub fn free_man_free_man_init(g: &mut dyn Guest, this: u32) {
    g.write_u8(this.wrapping_add(COUNT), 0);
}

pub fn free_man_free_man_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    free_man_free_man_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
