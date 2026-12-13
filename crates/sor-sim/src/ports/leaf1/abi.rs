//! Small helpers shared by this batch's adapters: unpacking EE argument
//! registers and packing `$v0` / `$f0` the way the EE leaves them.

use sor_ps2::Ps2F32;

/// What a port returns to the tester: `$v0` and `$f0`.
pub type Ret = (u64, Ps2F32);

/// `void` return.
pub const fn void() -> Ret {
    (0, Ps2F32::ZERO)
}

/// A 32-bit result in `$v0`, sign-extended to 64 bits like every EE
/// 32-bit ALU result.
pub const fn r32(v: u32) -> Ret {
    (v as i32 as i64 as u64, Ps2F32::ZERO)
}

/// A 64-bit result in `$v0`.
#[allow(dead_code)]
pub const fn r64(v: u64) -> Ret {
    (v, Ps2F32::ZERO)
}

/// A float result in `$f0`.
#[allow(dead_code)]
pub const fn rf(v: Ps2F32) -> Ret {
    (0, v)
}

/// Integer argument `n` as a 32-bit register value (pointer, int, uint).
pub fn a(i: &[u64], n: usize) -> u32 {
    i[n] as u32
}
