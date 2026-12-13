//! Ported from the game's `calc.cpp` FPU helpers.
//!
//! These follow the retail instruction sequences in the decomp's `vu0.h`
//! (`FpuVectorLength`, `FpuDistance`, `FpuNormalize`), not its
//! `VU0_PORTABLE` fallbacks. The fallbacks use plain `x*x + y*y + z*z`, but
//! the game uses the FPU accumulator (`mula.s` / `madda.s` / `madd.s`), whose
//! truncation steps differ.
//!
//! Each function is checked against the original machine code by the
//! `ee-oracle` differential tests (`tools/ee-oracle/tests/calc.rs`).

use sor_ps2::Ps2F32;

/// Sum of squares the way the EE accumulator computes it:
/// `mula.s x,x` / `madda.s y,y` / `madd.s z,z`.
#[inline]
fn acc_sum_squares(x: Ps2F32, y: Ps2F32, z: Ps2F32) -> Ps2F32 {
    let acc = x * x;
    let acc = y.mul_add(y, acc);
    z.mul_add(z, acc)
}

/// `Fpu_vector_length` (0x132b40): length of a 3-vector.
pub fn fpu_vector_length(v: [Ps2F32; 3]) -> Ps2F32 {
    acc_sum_squares(v[0], v[1], v[2]).sqrt()
}

/// `Fpu_distance` (0x132b00): distance between two points.
pub fn fpu_distance(a: [Ps2F32; 3], b: [Ps2F32; 3]) -> Ps2F32 {
    let x = a[0] - b[0];
    let y = a[1] - b[1];
    let z = a[2] - b[2];
    acc_sum_squares(x, y, z).sqrt()
}

/// `Fpu_normalize` (0x132b70): returns `(v / |v|, |v|)`.
///
/// The original takes an output pointer that may alias the input. It loads
/// all three components before storing, so taking the input by value gives
/// the same result in both cases. A zero vector divides by zero, which the
/// EE saturates to `±MAX` (a zero component keeps the sign of the divisor).
pub fn fpu_normalize(v: [Ps2F32; 3]) -> ([Ps2F32; 3], Ps2F32) {
    let len = acc_sum_squares(v[0], v[1], v[2]).sqrt();
    ([v[0] / len, v[1] / len, v[2] / len], len)
}

/// Sum of squares as the game's VU0 sequence computes it in lane x:
/// `vmr32` rotates (x, y, z, w) to (y, z, w, x), then `vopmula` puts z*z
/// in ACC.x, `vmadda` adds y*y and `vmadd` adds x*x. The order is the
/// reverse of the FPU helpers, so results can differ in the last bit.
#[inline]
fn vu0_sum_squares(x: Ps2F32, y: Ps2F32, z: Ps2F32) -> Ps2F32 {
    let acc = z * z;
    let acc = y.mul_add(y, acc);
    x.mul_add(x, acc)
}

/// `Vu0_vector_length` (0x132c10): length of a 3-vector via VU0 (`vsqrt Q`).
/// The original loads a full quadword; w does not affect the result.
pub fn vu0_vector_length(v: [Ps2F32; 3]) -> Ps2F32 {
    vu0_sum_squares(v[0], v[1], v[2]).sqrt()
}

/// `Vu0_distance` (0x132bb0): distance between two points via VU0.
pub fn vu0_distance(a: [Ps2F32; 3], b: [Ps2F32; 3]) -> Ps2F32 {
    vu0_sum_squares(a[0] - b[0], a[1] - b[1], a[2] - b[2]).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v3(x: f32, y: f32, z: f32) -> [Ps2F32; 3] {
        [x, y, z].map(Ps2F32::from_f32_bits)
    }

    #[test]
    fn basics() {
        assert_eq!(fpu_vector_length(v3(3.0, 4.0, 12.0)).to_f64(), 13.0);
        assert_eq!(
            fpu_distance(v3(1.0, 1.0, 1.0), v3(4.0, 5.0, 1.0)).to_f64(),
            5.0
        );
        let (n, len) = fpu_normalize(v3(0.0, 0.0, -2.0));
        assert_eq!(len.to_f64(), 2.0);
        assert_eq!(n[2].to_f64(), -1.0);
    }
}
