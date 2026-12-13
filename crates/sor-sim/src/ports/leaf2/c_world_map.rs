//! `c_world_map.cpp`: the world map (`classWORLD_MAP`).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Current world-map area id (`DAT_004be2e8`), used when `id == -1`.
const CURRENT_AREA: u32 = 0x004b_e2e8;

/// `classWORLD_MAP::appear_point_info_calc(int id, int type)` at 0x2896c0.
///
/// Finds the table entry (32 bytes each at `mC`, `m8` of them) whose id is
/// `id`, then the first 16-byte appear point of that entry's world record
/// whose type byte equals `type`. Returns its guest address, or 0. The
/// entry count is read once; the point count (`+0x44`) is re-read every
/// step, as in the original.
pub fn appear_point_info_calc(g: &mut dyn Guest, this: u32, id: i32, ty: i32) -> u32 {
    let id = if id == -1 {
        i32::from(g.read_u16(CURRENT_AREA))
    } else {
        id
    };
    let count = g.read_i32(this + 0x8);
    let mut entry = g.read_u32(this + 0xc);
    let mut found = 0;
    let mut i = 0;
    while i < count {
        if g.read_i32(entry) == id {
            found = g.read_u32(entry + 0x8);
            break;
        }
        i += 1;
        entry = entry.wrapping_add(0x20);
    }
    if found == 0 {
        return 0;
    }
    let n = g.read_i32(found + 0x44);
    if n == 0 {
        return 0;
    }
    let mut p = g.read_u32(found + 0x48);
    if p == 0 {
        return 0;
    }
    let mut i = 0;
    if 0 < n {
        loop {
            // `lbu` then a 64-bit `bne` against the sign-extended argument.
            if i32::from(g.read_u8(p)) == ty {
                return p;
            }
            i += 1;
            p = p.wrapping_add(0x10);
            if i >= g.read_i32(found + 0x44) {
                break;
            }
        }
    }
    0
}

pub(crate) fn appear_point_info_calc_gen(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    let r = appear_point_info_calc(g, i[0] as u32, i[1] as i32, i[2] as i32);
    (r as i32 as u64, Ps2F32::ZERO)
}
