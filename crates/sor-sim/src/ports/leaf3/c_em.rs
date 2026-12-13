//! `c_em`: shared enemy dispatch helpers.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Table of em07 attack handlers (gp-30268).
const EM07_ATTACK_TABLE: u32 = 0x4b_1434;

/// `em07_attack_entrypoint(void*, int, int)` at 0x2e9630.
///
/// Tail-calls attack handler `index` of em07 with `(em, arg)`.
pub fn em07_attack_entrypoint(g: &mut dyn Guest, em: u32, arg: i32, index: i32) {
    let f = g.read_u32(EM07_ATTACK_TABLE.wrapping_add((index as u32) << 2));
    g.call(f, &[em as u64, arg as i64 as u64, index as i64 as u64], &[]);
}

pub fn em07_attack_entrypoint_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em07_attack_entrypoint(g, i[0] as u32, i[1] as i32, i[2] as i32);
    (0, Ps2F32::ZERO)
}
