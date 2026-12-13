//! Value-level VU0 vector helpers shared by the group-D system ports.
//!
//! A vector is four [`Ps2F32`] lanes (x, y, z, w). Loads and stores ignore
//! the low four address bits, as `lqc2` / `sqc2` do, and go through
//! [`Mem`], so they also reach a port's private frame.

use crate::rt::Mem;
use sor_ps2::Ps2F32;

/// A VU0 vector: x, y, z, w.
pub type V4 = [Ps2F32; 4];

/// `lqc2`: the quadword at `addr & !15`.
pub fn lq(m: &mut Mem<'_>, addr: u32) -> V4 {
    let q = m.r_u128(addr);
    core::array::from_fn(|i| Ps2F32::from_bits((q >> (32 * i)) as u32))
}

/// `sqc2`: stores `v` at `addr & !15`.
pub fn sq(m: &mut Mem<'_>, addr: u32, v: V4) {
    let q = v
        .iter()
        .enumerate()
        .fold(0u128, |q, (i, x)| q | (u128::from(x.to_bits()) << (32 * i)));
    m.w_u128(addr, q);
}

/// `vadd.xyzw`: lanewise sum.
pub fn vadd(a: V4, b: V4) -> V4 {
    core::array::from_fn(|i| a[i] + b[i])
}

/// `sceVu0AddVector(dst, a, b)` as the game inlines it: `dst = a + b`.
pub fn add_vector(m: &mut Mem<'_>, dst: u32, a: u32, b: u32) {
    let (va, vb) = (lq(m, a), lq(m, b));
    sq(m, dst, vadd(va, vb));
}
