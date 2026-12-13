//! `c_pos_info_man`: the position-info manager (a linked list of
//! kind/type/number tagged position records).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classPOS_INFO_MAN::manager_adr_get(int kind, int type, int no)` at
/// 0x2a75a0.
///
/// Walks the record list from its head (+0x0) along `mpNext` (+0x4) and
/// returns the first record whose signed bytes kind/type/no (+0/+1/+2)
/// match, or 0.
pub fn pos_info_man_manager_adr_get(
    g: &mut dyn Guest,
    this: u32,
    kind: i64,
    kind_type: i64,
    no: i64,
) -> u32 {
    let mut p = g.read_u32(this);
    while p != 0 {
        if i64::from(g.read_i8(p)) == kind
            && i64::from(g.read_i8(p.wrapping_add(1))) == kind_type
            && i64::from(g.read_i8(p.wrapping_add(2))) == no
        {
            return p;
        }
        p = g.read_u32(p.wrapping_add(4));
    }
    0
}

pub fn pos_info_man_manager_adr_get_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    let r = pos_info_man_manager_adr_get(g, i[0] as u32, i[1] as i64, i[2] as i64, i[3] as i64);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `classPOS_INFO_MAN::init()` at 0x2a7770: empties the list (head and tail
/// pointers at +0x0 and +0x4).
pub fn pos_info_man_init(g: &mut dyn Guest, this: u32) {
    g.write_u32(this, 0);
    g.write_u32(this.wrapping_add(4), 0);
}

pub fn pos_info_man_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    pos_info_man_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
