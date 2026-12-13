//! Integer helpers matching what MWCC-compiled R5900 code actually did.
//!
//! C++ signed overflow is undefined behaviour, but the shipped game ran on
//! hardware that wraps. Ported code uses these helpers, or the `wrapping_*`
//! methods directly, so Rust never panics in debug builds where the original
//! silently wrapped.

/// Sign-extend the low 8 bits (`lb`, `seb`).
#[inline]
pub const fn sext8(v: u32) -> i32 {
    v as u8 as i8 as i32
}

/// Sign-extend the low 16 bits (`lh`, `seh`).
#[inline]
pub const fn sext16(v: u32) -> i32 {
    v as u16 as i16 as i32
}

/// MIPS `div` quotient: truncating, with the hardware's results for the
/// cases C++ leaves undefined. Division by zero on the R5900 does not trap;
/// the original code read whatever LO held. Ported code must handle the
/// divisor-zero case explicitly wherever the oracle shows it occurs, so this
/// returns `None` instead of guessing.
#[inline]
pub const fn div_i32(a: i32, b: i32) -> Option<i32> {
    if b == 0 {
        None
    } else {
        Some(a.wrapping_div(b))
    }
}

/// MIPS `div` remainder (sign follows the dividend), `None` on zero divisor.
#[inline]
pub const fn rem_i32(a: i32, b: i32) -> Option<i32> {
    if b == 0 {
        None
    } else {
        Some(a.wrapping_rem(b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_extension() {
        assert_eq!(sext8(0xFF), -1);
        assert_eq!(sext8(0x7F), 127);
        assert_eq!(sext16(0x8000), -32768);
    }

    #[test]
    fn division_edge_cases() {
        assert_eq!(div_i32(i32::MIN, -1), Some(i32::MIN));
        assert_eq!(rem_i32(i32::MIN, -1), Some(0));
        assert_eq!(div_i32(-7, 2), Some(-3));
        assert_eq!(rem_i32(-7, 2), Some(-1));
        assert_eq!(div_i32(1, 0), None);
    }
}
