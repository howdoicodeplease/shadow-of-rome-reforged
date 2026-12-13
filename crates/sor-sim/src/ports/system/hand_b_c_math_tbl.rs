//! Hand ports of `c_math_tbl` functions the translator could not draft.

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

/// `classTASK` base constructor (`__ct__9classTASKFv`-like init) called first.
const BASE_CT: u32 = 0x0012_6f60;
/// Its argument: the vtable/descriptor block at `0x4a0590`.
const BASE_ARG: u32 = 0x004a_0590;
/// `sinf`.
const SINF: u32 = 0x0011_f6b0;
/// The 4096-entry sine table.
const SIN_TBL: u32 = 0x0053_e840;
/// The 2048-entry table filled with `sqrt(2^-11)`.
const SQRT_TBL: u32 = 0x0054_2840;
/// `2 * pi` as the original loads it.
const TWO_PI: u32 = 0x40c9_0fdb;
/// `4096.0`.
const STEPS: u32 = 0x4580_0000;
/// `2^-11`.
const INV_2048: u32 = 0x3a00_0000;

/// `__ct__13classMATH_TBLFv` at `0x2affe0` (248 bytes), decomp `c_math_tbl/2affe0___ct.cpp`.
pub fn ct_2affe0(g: &mut dyn Guest, p0: u32) -> u32 {
    let r = run_2affe0(g, &[sx(p0)], &[]);
    r.0 as u32
}

pub(super) fn run_2affe0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let this = int.first().copied().unwrap_or(0);
    let m = &mut Mem::with_args(g, int, float);
    let last = math_tbl_ct(m);
    (this, last)
}

/// Fills the sine and square-root tables; returns the last value in `$f0`.
fn math_tbl_ct(m: &mut Mem<'_>) -> Ps2F32 {
    m.call(BASE_CT, &[sx(BASE_ARG)], &[]);
    for i in 0..0x1000u32 {
        // `i` is converted as unsigned; it never has its top bit set.
        let x = Ps2F32::from_bits(TWO_PI) * Ps2F32::from_i32(i as i32);
        let angle = x / Ps2F32::from_bits(STEPS);
        let (_, s) = m.call(SINF, &[], &[angle]);
        m.w_f32(SIN_TBL + 4 * i, s);
    }
    let r = Ps2F32::from_bits(INV_2048).sqrt();
    for i in 0..0x800u32 {
        m.w_u32(SQRT_TBL + 4 * i, r.to_bits());
    }
    r
}
