//! The VU0 macro-mode state and operations the hand-written functions use.
//!
//! Lanes are kept as raw bits, as the registers hold them: moves
//! (`vmove`, `vmr32`) and stores pass a pattern through unchanged, and only
//! arithmetic reads a lane as a [`Ps2F32`]. Each operation matches
//! `ee-oracle`'s `cop2_vector` for the same encoding. `vf0` is the constant
//! `(0, 0, 0, 1)`.
//!
//! The state lives only for one call: the compiled code around these
//! functions never reads a VU0 register it did not load itself.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// A VU0 vector register: x, y, z, w as raw bits.
pub type Vf = [u32; 4];

/// `vf0`.
pub const VF0: Vf = [0, 0, 0, 0x3F80_0000];

/// Lane `i` of `v` as an operand.
#[inline]
pub fn f(v: Vf, i: usize) -> Ps2F32 {
    Ps2F32::from_bits(v[i])
}

/// `lqc2`: the low four address bits are ignored.
#[inline]
pub fn lq(g: &mut dyn Guest, addr: u32) -> Vf {
    let v = g.read_u128(addr & !15);
    [0, 1, 2, 3].map(|i| (v >> (32 * i)) as u32)
}

/// `sqc2`: the low four address bits are ignored.
#[inline]
pub fn sq(g: &mut dyn Guest, addr: u32, v: Vf) {
    let q = v
        .iter()
        .enumerate()
        .fold(0u128, |q, (i, &x)| q | (u128::from(x) << (32 * i)));
    g.write_u128(addr & !15, q);
}

/// `vmr32.xyzw`: rotate one lane towards x.
#[inline]
pub fn mr32(v: Vf) -> Vf {
    [v[1], v[2], v[3], v[0]]
}

/// Lanewise arithmetic result as raw bits.
#[inline]
pub fn each(op: impl Fn(usize) -> Ps2F32) -> Vf {
    [0, 1, 2, 3].map(|i| op(i).to_bits())
}

/// The accumulator.
pub type Acc = [Ps2F32; 4];
