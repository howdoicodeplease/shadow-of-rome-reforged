//! `c_recovered`: functions recovered without a clear home unit.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Number of entries in the world-route area table (int at 0x526f20).
const AREA_COUNT: u32 = 0x0052_6f20;
/// Pointer to the world-route area pointer table (at 0x526f24).
const AREA_TABLE: u32 = 0x0052_6f24;

/// `classWORLD_ROUTE::all_area_resume()` at 0x297b40.
///
/// Clears the pause byte (+0x6) of every area in the global area table.
pub fn world_route_all_area_resume(g: &mut dyn Guest, _this: u32) {
    let mut p = g.read_u32(AREA_TABLE);
    if p == 0 || g.read_i32(AREA_COUNT) <= 0 {
        return;
    }
    let mut n = 0i32;
    loop {
        let area = g.read_u32(p);
        n = n.wrapping_add(1);
        g.write_u8(area.wrapping_add(6), 0);
        let count = g.read_i32(AREA_COUNT);
        p = p.wrapping_add(4);
        if n >= count {
            break;
        }
    }
}

pub fn world_route_all_area_resume_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    world_route_all_area_resume(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `classOM_COLOR::data_set(unsigned char*, unsigned int, unsigned char)` at
/// 0x2ef6c0.
///
/// Stores the colour data pointer for `bank` (+0x8 + 4*bank); if it is
/// non-null also records `set_no` in the bank's set byte (+bank) and returns
/// 1, else returns 0.
pub fn om_color_data_set(g: &mut dyn Guest, this: u32, buf: u32, bank: u32, set_no: u8) -> i32 {
    g.write_u32((bank << 2).wrapping_add(this).wrapping_add(8), buf);
    if buf == 0 {
        return 0;
    }
    g.write_u8(this.wrapping_add(bank), set_no);
    1
}

pub fn om_color_data_set_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = om_color_data_set(g, i[0] as u32, i[1] as u32, i[2] as u32, i[3] as u8);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classEM_SHARING::sight_search_check_num_get()` at 0x32f0a0.
///
/// Counts the set bits of the sight-search check mask (signed byte at
/// +0x72). With bit 7 set the original shifts arithmetically forever and
/// never returns; this port stops once only sign bits remain.
pub fn em_sharing_sight_search_check_num_get(g: &mut dyn Guest, this: u32) -> i32 {
    let mut v = i32::from(g.read_i8(this.wrapping_add(0x72)));
    let mut count = 0i32;
    while v != 0 && v != -1 {
        count += v & 1;
        v >>= 1;
    }
    if v == -1 {
        // Unreachable in practice: the original hangs here.
        count += 1;
    }
    count
}

pub fn em_sharing_sight_search_check_num_get_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    let r = em_sharing_sight_search_check_num_get(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}
