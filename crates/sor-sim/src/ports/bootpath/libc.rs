//! Compiler runtime routines linked into the game that the boot path
//! reaches, written by hand at the value level. (`rand` is in `sdk::libc`.)

use crate::guest::Guest;
use sor_ps2::Ps2F32;

/// `__muldi3` at `0x129ae0`: the low 64 bits of a 64-bit product.
pub fn muldi3_129ae0(a: u64, b: u64) -> u64 {
    a.wrapping_mul(b)
}

pub(super) fn run_129ae0(_g: &mut dyn Guest, int: &[u64], _float: &[Ps2F32]) -> (u64, Ps2F32) {
    (muldi3_129ae0(int[0], int[1]), Ps2F32::ZERO)
}


/// `__divdi3` at `0x129b58`: signed 64-bit division, truncating toward
/// zero; `i64::MIN / -1` wraps to `i64::MIN` as libgcc's unsigned core
/// computes it.
///
/// # Panics
///
/// On a zero divisor, where the original executes `break 7`.
pub fn divdi3_129b58(a: i64, b: i64) -> i64 {
    assert!(b != 0, "__divdi3: division by zero (break 7)");
    a.wrapping_div(b)
}

pub(super) fn run_129b58(_g: &mut dyn Guest, int: &[u64], _float: &[Ps2F32]) -> (u64, Ps2F32) {
    (divdi3_129b58(int[0] as i64, int[1] as i64) as u64, Ps2F32::ZERO)
}
