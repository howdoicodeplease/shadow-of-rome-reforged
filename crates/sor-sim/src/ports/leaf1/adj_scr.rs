//! `c_adj_scr.cpp`: `classADJ_SCR_CYLINDER` and friends (collision volumes).

use sor_ps2::Ps2F32;

use super::abi::{a, void};
use crate::gen::GenPort;
use crate::guest::Guest;

/// `classADJ_SCR_CYLINDER::vertical_size_get` (0x1578c0): copies entry
/// `no`'s upper and lower extents (+0x14, +0x18 of an 80-byte entry) out.
///
/// The original moves the floats with `lwc1`/`swc1` only, which keeps every
/// bit pattern, so they are copied as words.
pub fn vertical_size_get(g: &mut dyn Guest, this: u32, upper: u32, lower: u32, no: u32) {
    let tbl = g.read_u32(this.wrapping_add(0x1c));
    let e = tbl.wrapping_add(no.wrapping_mul(80));
    if tbl == 0 {
        return;
    }
    let u = g.read_u32(e.wrapping_add(0x14));
    g.write_u32(upper, u);
    let l = g.read_u32(e.wrapping_add(0x18));
    g.write_u32(lower, l);
}

pub const PORTS: &[GenPort] = &[GenPort {
    addr: 0x1578c0,
    name: "vertical_size_get__21classADJ_SCR_CYLINDERFPfPfi",
    run: |g, i, _: &[Ps2F32]| {
        vertical_size_get(g, a(i, 0), a(i, 1), a(i, 2), a(i, 3));
        void()
    },
}];
