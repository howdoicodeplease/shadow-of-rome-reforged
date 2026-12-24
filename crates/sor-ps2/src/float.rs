//! Emotion Engine FPU (COP1) single-precision float model.
//!
//! The EE FPU is **not** IEEE 754. The differences the sim must reproduce:
//!
//! * Denormals do not exist. Denormal inputs read as signed zero and results
//!   that would be denormal flush to signed zero. A register still holds a
//!   denormal *pattern* unchanged until an operation reads it (`lwc1`,
//!   `swc1`, `mov.s`, `mfc1` and `mtc1` move bits), so a [`Ps2F32`] keeps
//!   the raw bits it was built from and every operation treats an
//!   exponent-0 pattern as signed zero.
//! * There is no infinity or NaN. Exponent 255 is an ordinary exponent, so the
//!   largest magnitude is `0x7FFF_FFFF` (about 6.8e38, above `f32::MAX`).
//! * Overflow saturates to `±0x7FFF_FFFF` instead of producing infinity.
//! * Results are not rounded to nearest: add, sub and mul truncate (rounded
//!   toward zero), with the hardware quirks listed below.
//!
//! Every operation here is pure integer arithmetic on the bit pattern, with no
//! host float involved, so results are bit-identical on every CPU and OS.
//!
//! STATUS: checked against 684 results recorded on a real PS2 (the
//! ps2autotests project, see `tools/fpu-probe`); every result matches.
//! Hardware details reproduced here:
//!
//! * `add`/`sub` keep one guard bit: the smaller operand loses its low
//!   `gap - 1` mantissa bits before alignment, and is dropped when the exponent
//!   gap is 25 or more. The result is then truncated.
//! * `mul` uses the EE's radix-4 Booth multiplier, whose reduction tree drops
//!   some low carries. The result can be one ulp below the truncated exact
//!   product, and the operation is not commutative.
//! * `div` and `sqrt` use radix-2 SRT iterations (25 quotient digits). The
//!   result is the truncated quotient or one ulp above it.
//! * `madd`/`msub` saturate when the product overflows.
//! * `min`/`max` order -0 below +0 (comparisons treat them as equal).
//!
//! The add/sub guard-bit rule follows PCSX2's recompiler and is consistent
//! with every hardware result available, but the hardware set has few cases
//! that exercise it. The bit-level descriptions of the multiplier and SRT
//! divider come from reverse-engineering work published by PCSX2
//! contributors (PCSX2 pull request 12001); this is an independent Rust
//! implementation of that hardware behaviour. Status flags (O/U/D/I) and
//! the sticky ACC overflow state are not modelled.

use core::cmp::Ordering;
use core::fmt;

const SIGN: u32 = 0x8000_0000;
const MAG_MAX: u32 = 0x7FFF_FFFF;
const HIDDEN: u32 = 1 << 23;
const FRAC_MASK: u32 = HIDDEN - 1;

/// A PS2 EE single-precision value, stored as its raw bit pattern.
///
/// Like an FPU register, it keeps whatever bits it was loaded with, denormal
/// patterns included; every operation reads such a pattern as signed zero
/// and every result is canonical. Equality (`==`) compares bits, so
/// `+0 != -0` and a denormal pattern is not `==` zero. Use
/// [`Ps2F32::ps2_eq`] for the FPU's `c.eq.s` semantics.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct Ps2F32(u32);

#[derive(Clone, Copy)]
enum Decoded {
    Zero { neg: bool },
    Num { neg: bool, exp: i32, mant: u32 },
}

#[inline]
fn decode(bits: u32) -> Decoded {
    let neg = bits & SIGN != 0;
    let exp = ((bits >> 23) & 0xFF) as i32;
    if exp == 0 {
        Decoded::Zero { neg }
    } else {
        Decoded::Num {
            neg,
            exp,
            mant: (bits & FRAC_MASK) | HIDDEN,
        }
    }
}

/// Encode a normalised mantissa (`HIDDEN <= mant < 2 * HIDDEN`).
#[inline]
fn encode(neg: bool, exp: i32, mant: u32) -> Ps2F32 {
    debug_assert!((HIDDEN..HIDDEN << 1).contains(&mant));
    let sign = if neg { SIGN } else { 0 };
    if exp > 255 {
        Ps2F32(sign | MAG_MAX)
    } else if exp < 1 {
        Ps2F32(sign)
    } else {
        Ps2F32(sign | ((exp as u32) << 23) | (mant & FRAC_MASK))
    }
}

/// A product with a power of two stays exact where the bit at bits 10..15
/// of the multiplier is set (and bits 1, 3, 5, 7 and 9 are clear).
pub(crate) const KEEPS: u64 = 0x33cc_cccc_3333_3333;

/// 24 x 24-bit mantissa product as the EE's multiplier forms it.
///
/// The multiplier recodes `b` into radix-4 Booth digits and sums the partial
/// products in a carry-save tree. In the low 16 columns that tree drops a few
/// terms (and the final carries below bit 15), so bit 15 of the product can
/// come out wrong. When it does, the hardware result is the exact product
/// minus 2^15, which after truncation is sometimes one ulp low. Only the low
/// eight Booth digits reach those columns, so only they are formed here.
#[inline]
pub(crate) fn booth_product(a: u32, b: u32) -> u64 {
    let exact = a as u64 * b as u64;
    // The tree's result is `exact` or `exact - 2^15`. Callers keep bits 23
    // and up (24 and up for a product of 2^47 or more), and the comparison
    // with 2^47. Taking 2^15 off changes none of those unless bits 15..22
    // are all zero: with bit 15 set there is no borrow, and otherwise the
    // borrow stops at the lowest set bit among 16..22. So the tree only
    // needs forming in that 1-in-256 case; the result is identical.
    if (exact >> 15) & 0xff != 0 {
        return exact;
    }
    // A multiplier with its low 16 bits clear (1.0, 0.5, small integers,
    // anything short) makes all eight low Booth digits zero: the tree adds
    // nothing in those columns and the result is exact. Such operands are
    // common in the game's VU1 data, and they are what lands here most.
    if b & 0xffff == 0 {
        return exact;
    }
    // 1.0 (or any power of two) as the multiplicand: what the tree makes of
    // `b` then depends on its low 16 bits alone (checked against the tree
    // for every `b` in the tests). The game's matrices are full of ones.
    if a == HIDDEN {
        let keeps = b & 0x2aa == 0 && (KEEPS >> ((b >> 10) & 63)) & 1 != 0;
        return if keeps { exact } else { exact - 0x8000 };
    }
    booth_tree(a, b, exact)
}

/// The carry-save tree itself (see [`booth_product`]).
#[cold]
#[inline(never)]
fn booth_tree(a: u32, b: u32, exact: u64) -> u64 {

    // Booth digit i looks at multiplier bits 2i+1, 2i, 2i-1. Returns the
    // partial product (one's complement when negative, so the +1 is
    // separate) and that +1 at bit 2i.
    let digit = |i: u32| -> (u32, u32) {
        let window = if i == 0 { b << 1 } else { b >> (2 * i - 1) } & 7;
        let mut pp = a << (2 * i);
        if window == 3 || window == 4 {
            pp <<= 1; // +-2a
        }
        let negative = (4..=6).contains(&window);
        let low = 1u32 << (2 * i);
        if negative {
            pp ^= !(low - 1); // invert bits 2i and up
        }
        if window == 0 || window == 7 {
            pp = 0;
        }
        (pp, if negative { low } else { 0 })
    };
    // 3:2 carry-save adder.
    let csa = |x: u32, y: u32, z: u32| -> (u32, u32) {
        let s = x ^ y ^ z;
        let c = ((x & y) | (z & (x ^ y))) << 1;
        (s, c)
    };

    let pp: [(u32, u32); 8] = core::array::from_fn(|i| digit(i as u32));
    let (p0, p1, p2, p3, p4, p5, p6) = (
        pp[0].0, pp[1].0, pp[2].0, pp[3].0, pp[4].0, pp[5].0, pp[6].0,
    );
    let (mut p7, n5, n6, n7) = (pp[7].0, pp[5].1, pp[6].1, pp[7].1);

    // Level 1. Digits 4 and 5 lose their lowest bits; two of the dropped
    // terms re-enter through spare adder inputs.
    let (s0, c0) = csa(p1, p2, p3);
    let (s1, mut c1) = csa(p4 & !0x7ff, p5 & !0xfff, p6);
    c1 |= n6 | (p5 & 0x800);
    p7 |= (p5 & 0x400) + n5;
    // Levels 2 to 4.
    let (s2, c2) = csa(p0, s0, c0);
    let (s3, c3) = csa(p7, s1, c1);
    let (s4, c4) = csa(c2, s3, c3);
    let (s5, c5) = csa(s2, s4, c4);
    // Final adder: columns below 15 are not summed.
    let low = (s5 & !0x7fff).wrapping_add(c5.wrapping_add(n7) & !0x7fff);

    exact - ((low as u64 ^ exact) & 0x8000)
}

/// Radix-2 SRT digit recurrence shared by `div` and `sqrt`: 25 signed
/// quotient digits from {-1, 0, 1}, remainder kept in carry-save form, digit
/// chosen from a short estimate of the remainder.
///
/// `start` is the initial remainder. With `Some(divisor)` it divides; with
/// `None` it takes the square root of `start`. Returns the quotient: 25 bits
/// for division, 27 bits (two extra low bits) for square root.
fn srt(start: u32, divisor: Option<u32>) -> u32 {
    // Written without branches on the digit: the digits are close to random,
    // so a branch on them mispredicts about once per digit (25 a division).
    // `pos`/`neg` are all ones for digit 1 / -1.
    const LOW: u32 = (1 << 24) - 1;
    // Digit selection from the top bits of sum + carry.
    let select = |s: u32, c: u32| -> (u32, u32) {
        let est = ((s & !LOW).wrapping_add(c) | (s & LOW)) as i32;
        (((est >= 1 << 23) as u32).wrapping_neg(), ((est < -(1 << 24)) as u32).wrapping_neg())
    };
    let (mut sum, mut carry) = (start, 0u32);
    let mut q: u32 = 0;
    let (mut pos, mut neg) = (u32::MAX, 0u32);
    for i in 0..25u32 {
        // Digit d times `w`.
        let times = |w: u32| (w & pos).wrapping_sub(w & neg);
        let sub = match divisor {
            Some(b) => {
                q = (q << 1).wrapping_add(times(1));
                b
            }
            None => {
                // Appending digit d at weight 2^(25-i) adds d*(2q + d*2^(25-i))
                // to q^2 (in remainder units), which is what gets subtracted.
                let t = q.wrapping_add(times(1 << (24 - i)));
                q = q.wrapping_add(times(1 << (25 - i)));
                t
            }
        };
        let add = (!sub & pos) | (sub & neg);
        carry = carry.wrapping_add(pos & 1);
        // 3:2 carry-save adder.
        let ns = sum ^ carry ^ add;
        let nc = ((sum & carry) | (add & (sum ^ carry))) << 1;
        // After a digit 0 the estimate is taken before the adder.
        let nz = pos | neg;
        let next = select((ns & nz) | (sum & !nz), (nc & nz) | (carry & !nz));
        (pos, neg) = next;
        sum = ns << 1;
        carry = nc << 1;
    }
    q
}

/// The mantissa of `srt(radicand, None)`: its top 24 bits.
///
/// The recurrence ends within one step (2 in these units) of the exact
/// root: at the largest even number not above it, or at the next one. When
/// both have the same top 24 bits the host's root gives them; the digits
/// are only worked out for the other half of the inputs.
fn root(radicand: u32) -> u32 {
    let n = (radicand as u64) << 26; // below 2^52: exact as f64
    let r = (n as f64).sqrt() as u64;
    // `r` could only be off by one, upwards; that matters where it is the
    // lowest number of its group of four.
    if r & 2 == 0 && r * r <= n {
        return (r >> 2) as u32;
    }
    srt(radicand, None) >> 2
}

/// `srt(ma << 2, Some(mb << 2))`, with the last quotients kept: the game
/// divides by the same numbers over and over (40 to 90% are found here),
/// and the recurrence takes about 100 ns.
fn quotient(ma: u32, mb: u32) -> u32 {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    const QUOT: u64 = (1 << 25) - 1;
    /// One word each, so threads can share it: 33 bits that say which
    /// operands, 25 bits of quotient (never 0, so 0 is an empty place).
    static KEPT: [AtomicU64; 1 << 13] = [const { AtomicU64::new(0) }; 1 << 13];
    let key = ((ma & FRAC_MASK) as u64) << 23 | (mb & FRAC_MASK) as u64;
    // Times an odd number, modulo 2^46: a different result for every key.
    // Its top 13 bits are the place, and the rest the tag.
    let key = key.wrapping_mul(0x2545_F491_4F6D_D1DD) & ((1 << 46) - 1);
    let place = &KEPT[(key >> 33) as usize];
    let tag = (key & ((1 << 33) - 1)) << 25;
    let kept = place.load(Relaxed);
    if kept & !QUOT == tag && kept & QUOT != 0 {
        return (kept & QUOT) as u32;
    }
    let q = srt(ma << 2, Some(mb << 2));
    place.store(tag | q as u64, Relaxed);
    q
}

impl Ps2F32 {
    pub const ZERO: Self = Self(0);
    pub const NEG_ZERO: Self = Self(SIGN);
    pub const ONE: Self = Self(0x3F80_0000);
    /// Largest positive magnitude (`0x7FFF_FFFF`).
    pub const MAX: Self = Self(MAG_MAX);
    /// Most negative value (`0xFFFF_FFFF`).
    pub const MIN: Self = Self(SIGN | MAG_MAX);

    /// Build from raw bits as the EE loads them into a register: the bits
    /// are kept as they are, so storing the value back writes the same
    /// pattern. Operations read a denormal pattern as signed zero;
    /// exponent-255 patterns are ordinary large numbers.
    #[inline]
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// The value as an operation sees it: a denormal pattern becomes signed
    /// zero, anything else is unchanged.
    #[inline]
    pub const fn canonical(self) -> Self {
        Self(self.val())
    }

    #[inline]
    pub const fn to_bits(self) -> u32 {
        self.0
    }

    /// Reinterpret a host `f32`'s bits. Host infinity and NaN patterns become
    /// the large finite PS2 numbers that share their bits, as on hardware.
    #[inline]
    pub fn from_f32_bits(x: f32) -> Self {
        Self::from_bits(x.to_bits())
    }

    /// Exact value as `f64`, for debugging and tests only. Never use host
    /// floats in sim code.
    pub fn to_f64(self) -> f64 {
        match decode(self.0) {
            Decoded::Zero { neg } => {
                if neg {
                    -0.0
                } else {
                    0.0
                }
            }
            Decoded::Num { neg, exp, mant } => {
                let v = mant as f64 * 2f64.powi(exp - 127 - 23);
                if neg {
                    -v
                } else {
                    v
                }
            }
        }
    }

    #[inline]
    pub fn is_zero(self) -> bool {
        self.0 & 0x7F80_0000 == 0
    }

    /// The value an operation reads: a denormal pattern becomes signed zero.
    #[inline]
    const fn val(self) -> u32 {
        if self.0 & 0x7F80_0000 == 0 {
            self.0 & SIGN
        } else {
            self.0
        }
    }

    #[inline]
    pub fn is_sign_negative(self) -> bool {
        self.0 & SIGN != 0
    }

    /// `neg.s`: flips the sign bit of the raw pattern only, as the hardware
    /// does (a denormal stays a denormal with the other sign).
    #[inline]
    fn neg_impl(self) -> Self {
        Self(self.0 ^ SIGN)
    }

    /// `abs.s`: clears the sign bit of the raw pattern only.
    #[inline]
    pub fn abs(self) -> Self {
        Self(self.0 & MAG_MAX)
    }

    /// `add.s`: one guard bit, then truncation (see the module notes).
    #[inline]
    fn add_impl(self, rhs: Self) -> Self {
        // Signs and sizes of the game's operands are close to random, so
        // nothing here branches on them: only on results that are zero or
        // out of range.
        let (x, y) = (self.0, rhs.0);
        let (big, small) = if x & MAG_MAX >= y & MAG_MAX { (x, y) } else { (y, x) };
        let eb = (big >> 23) & 0xff;
        let es = (small >> 23) & 0xff;
        if eb == 0 {
            // Both zero: -0 only from two of them.
            return Self(x & y & SIGN);
        }
        // Work in half-ulp units of `big`. The smaller operand keeps only
        // the bits that survive alignment plus one guard bit, which is
        // exactly what the shift leaves; from a gap of 25 on nothing is
        // left of it. A zero adds nothing.
        let big2 = ((big & FRAC_MASK) | HIDDEN) << 1;
        let small2 = if es == 0 { 0 } else { ((small & FRAC_MASK) | HIDDEN) << 1 };
        let small2 = small2 >> (eb - es).min(31);
        let minus = (((x ^ y) as i32) >> 31) as u32;
        let sum = big2.wrapping_add((small2 ^ minus).wrapping_sub(minus));
        if sum == 0 {
            return Self::ZERO;
        }
        // Leading bit position p: value = sum * 2^(eb - 151), so the result
        // exponent is eb + p - 24 and the mantissa is truncated to 24 bits.
        let lz = sum.leading_zeros();
        let mant = (sum << lz) >> 8;
        let exp = (eb + 7).wrapping_sub(lz);
        if exp.wrapping_sub(1) >= 255 {
            return encode(big & SIGN != 0, exp as i32, mant);
        }
        Self((big & SIGN) | exp << 23 | (mant & FRAC_MASK))
    }

    /// `sub.s`: `self + (-rhs)`.
    #[inline]
    fn sub_impl(self, rhs: Self) -> Self {
        self.add_impl(rhs.neg_impl())
    }

    /// `mul.s`. Returns the result and whether the exponent overflowed.
    #[inline(always)]
    fn mul_flagged(self, rhs: Self) -> (Self, bool) {
        // About half of the game's products have a zero in them (matrices),
        // so that is not a branch: the product is formed and masked away.
        let (x, y) = (self.0, rhs.0);
        let sign = (x ^ y) & SIGN;
        let ea = (x >> 23) & 0xff;
        let eb = (y >> 23) & 0xff;
        let zero = ((ea == 0) | (eb == 0)) as u32;
        let (ma, mb) = ((x & FRAC_MASK) | HIDDEN, (y & FRAC_MASK) | HIDDEN);
        let mut p = ma as u64 * mb as u64; // in [2^46, 2^48)
        if (p >> 15) as u32 & 0xff | zero == 0 {
            p = booth_product(ma, mb);
        }
        let high = (p >> 47) as u32;
        let mant = ((p >> 23) as u32) >> high;
        let exp = (ea + eb + high).wrapping_sub(127);
        if (exp.wrapping_sub(1) >= 255) & (zero == 0) {
            return (encode(sign != 0, exp as i32, mant), exp as i32 > 255);
        }
        let bits = exp << 23 | (mant & FRAC_MASK);
        (Self(sign | bits & zero.wrapping_sub(1)), false)
    }

    #[inline]
    fn mul_impl(self, rhs: Self) -> Self {
        self.mul_flagged(rhs).0
    }

    /// `div.s`: radix-2 SRT division. Division by zero saturates to `±MAX`
    /// (the hardware also raises D or I, not modelled).
    fn div_impl(self, rhs: Self) -> Self {
        let neg = (self.0 ^ rhs.0) & SIGN != 0;
        let sign = if neg { SIGN } else { 0 };
        match (decode(self.0), decode(rhs.0)) {
            (_, Decoded::Zero { .. }) => Self(sign | MAG_MAX),
            (Decoded::Zero { .. }, _) => Self(sign),
            (
                Decoded::Num {
                    exp: ea, mant: ma, ..
                },
                Decoded::Num {
                    exp: eb, mant: mb, ..
                },
            ) => {
                let mut q = quotient(ma, mb);
                let mut e = ea - eb + 126;
                if q >= 1 << 24 {
                    e += 1;
                    q >>= 1;
                }
                encode(neg, e, (q & FRAC_MASK) | HIDDEN)
            }
        }
    }

    /// `sqrt.s`: radix-2 SRT square root of the magnitude. The hardware takes
    /// the absolute value of a negative input (and raises I, not modelled).
    pub fn sqrt(self) -> Self {
        match decode(self.0) {
            Decoded::Zero { .. } => Self::ZERO,
            Decoded::Num { exp, mant, .. } => {
                // Even unbiased exponent (odd biased) keeps the radicand in
                // [1, 2); otherwise it is doubled into [2, 4).
                let radicand = if exp & 1 == 0 { mant << 2 } else { mant << 1 };
                encode(false, (exp + 127) >> 1, root(radicand))
            }
        }
    }

    /// `rsqrt.s`: `self / sqrt(|rhs|)` with both steps as the hardware does
    /// them.
    pub fn rsqrt(self, rhs: Self) -> Self {
        self.div_impl(rhs.sqrt())
    }

    /// `madd.s`: `acc + self * rhs`. A product that overflows saturates the
    /// result with the product's sign, whatever `acc` is.
    #[inline]
    pub fn mul_add(self, rhs: Self, acc: Self) -> Self {
        let (p, overflow) = self.mul_flagged(rhs);
        if overflow {
            return if p.is_sign_negative() {
                Self::MIN
            } else {
                Self::MAX
            };
        }
        acc.add_impl(p)
    }

    /// `msub.s`: `acc - self * rhs`. A product that overflows saturates the
    /// result with the opposite of the product's sign.
    pub fn mul_sub(self, rhs: Self, acc: Self) -> Self {
        let (p, overflow) = self.mul_flagged(rhs);
        if overflow {
            return if p.is_sign_negative() {
                Self::MAX
            } else {
                Self::MIN
            };
        }
        acc.sub_impl(p)
    }

    /// Ordering used by `min.s`/`max.s`: like the comparisons, except that
    /// -0 is below +0.
    #[inline]
    fn minmax_key(self) -> i64 {
        let bits = self.0;
        let mag = (bits & MAG_MAX) as i64;
        if bits & SIGN != 0 {
            -mag - 1
        } else {
            mag
        }
    }

    /// `min.s`.
    #[inline]
    pub fn min(self, rhs: Self) -> Self {
        if self.minmax_key() < rhs.minmax_key() {
            self
        } else {
            rhs
        }
    }

    /// `max.s`.
    #[inline]
    pub fn max(self, rhs: Self) -> Self {
        if rhs.minmax_key() < self.minmax_key() {
            self
        } else {
            rhs
        }
    }

    /// Sign-magnitude ordering key; `+0` and `-0` compare equal.
    #[inline]
    fn order_key(self) -> i64 {
        let bits = self.val();
        let mag = (bits & MAG_MAX) as i64;
        if bits & SIGN != 0 {
            -mag
        } else {
            mag
        }
    }

    /// `c.eq.s`.
    #[inline]
    pub fn ps2_eq(self, rhs: Self) -> bool {
        self.order_key() == rhs.order_key()
    }

    /// `c.lt.s`.
    #[inline]
    pub fn ps2_lt(self, rhs: Self) -> bool {
        self.order_key() < rhs.order_key()
    }

    /// `c.le.s`.
    #[inline]
    pub fn ps2_le(self, rhs: Self) -> bool {
        self.order_key() <= rhs.order_key()
    }

    /// Total order matching the FPU comparisons.
    #[inline]
    pub fn ps2_cmp(self, rhs: Self) -> Ordering {
        self.order_key().cmp(&rhs.order_key())
    }

    /// `cvt.w.s`: truncate to `i32`, saturating on overflow.
    pub fn to_i32(self) -> i32 {
        match decode(self.0) {
            Decoded::Zero { .. } => 0,
            Decoded::Num { neg, exp, mant } => {
                let shift = exp - 150; // value = mant * 2^shift
                let mag: u64 = if shift >= 8 {
                    u64::MAX // >= 2^31, saturate
                } else if shift >= 0 {
                    (mant as u64) << shift
                } else if shift > -32 {
                    (mant >> (-shift) as u32) as u64
                } else {
                    0
                };
                if neg {
                    if mag >= 1 << 31 {
                        i32::MIN
                    } else {
                        -(mag as i64) as i32
                    }
                } else if mag > i32::MAX as u64 {
                    i32::MAX
                } else {
                    mag as i32
                }
            }
        }
    }

    /// `cvt.s.w`: convert from `i32`, truncating to 24 significant bits.
    pub fn from_i32(v: i32) -> Self {
        if v == 0 {
            return Self::ZERO;
        }
        let neg = v < 0;
        let mag = v.unsigned_abs();
        let bits = 32 - mag.leading_zeros() as i32; // 1..=32
        let m = if bits > 24 {
            mag >> (bits - 24)
        } else {
            mag << (24 - bits)
        };
        encode(neg, 127 + bits - 1, m)
    }
}

impl fmt::Debug for Ps2F32 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Ps2F32({:#010x} ~ {:e})", self.0, self.to_f64())
    }
}

impl core::ops::Add for Ps2F32 {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        self.add_impl(rhs)
    }
}
impl core::ops::Sub for Ps2F32 {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        self.sub_impl(rhs)
    }
}
impl core::ops::Mul for Ps2F32 {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: Self) -> Self {
        self.mul_impl(rhs)
    }
}
impl core::ops::Div for Ps2F32 {
    type Output = Self;
    fn div(self, rhs: Self) -> Self {
        self.div_impl(rhs)
    }
}
impl core::ops::Neg for Ps2F32 {
    type Output = Self;
    fn neg(self) -> Self {
        self.neg_impl()
    }
}

#[cfg(test)]
mod tests {
    /// The shortcut in `booth_product` gives the same truncated product as
    /// always forming the tree.
    #[test]
    fn booth_shortcut_matches_tree() {
        let norm = |p: u64| if p >= 1 << 47 { (1u32, (p >> 24) as u32) } else { (0, (p >> 23) as u32) };
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        for i in 0..20_000_000u32 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let a = (x as u32 & 0x7f_ffff) | 0x80_0000;
            // Every few cases, a multiplier that makes bits 15..22 zero.
            let b = match i % 4 {
                0 => ((x >> 32) as u32 & 0x7f_ffff) | 0x80_0000,
                // Short multipliers (low 16 bits clear).
                1 => ((x >> 40) as u32 & 0x7f_0000) | 0x80_0000,
                _ => ((x >> 40) as u32 & 0x7f_ff00) | 0x80_0000,
            };
            let exact = a as u64 * b as u64;
            assert_eq!(norm(booth_product(a, b)), norm(booth_tree(a, b, exact)), "{a:#x} * {b:#x}");
        }
    }

    use super::*;

    /// Addition and multiplication as first written, one case at a time.
    impl Ps2F32 {
    fn add_reference(self, rhs: Self) -> Self {
        let (a, b) = match (decode(self.0), decode(rhs.0)) {
            (Decoded::Zero { neg: na }, Decoded::Zero { neg: nb }) => {
                return if na && nb { Self::NEG_ZERO } else { Self::ZERO };
            }
            (Decoded::Zero { .. }, _) => return rhs,
            (_, Decoded::Zero { .. }) => return self,
            (
                Decoded::Num {
                    neg: na,
                    exp: ea,
                    mant: ma,
                },
                Decoded::Num {
                    neg: nb,
                    exp: eb,
                    mant: mb,
                },
            ) => ((na, ea, ma), (nb, eb, mb)),
        };
        // Order by magnitude so `big` has the larger (exp, mant).
        let (big, small) = if (a.1, a.2) >= (b.1, b.2) {
            (a, b)
        } else {
            (b, a)
        };
        let (neg, exp, mb) = big;
        let gap = (exp - small.1) as u32;
        if gap >= 25 {
            return Self(if neg { SIGN } else { 0 } | (exp as u32) << 23 | (mb & FRAC_MASK));
        }
        // The smaller operand keeps only the bits that survive alignment plus
        // one guard bit. Work in half-ulp units of `big` so that guard bit is
        // exact.
        let ms = if gap == 0 {
            small.2
        } else {
            small.2 & !((1u32 << (gap - 1)) - 1)
        };
        let big2 = (mb as u64) << 1;
        let small2 = ((ms as u64) << 1) >> gap;
        let sum = if big.0 == small.0 {
            big2 + small2
        } else {
            big2 - small2
        };
        if sum == 0 {
            return Self::ZERO;
        }
        // Leading bit position p: value = sum * 2^(exp - 151), so the result
        // exponent is exp + p - 24 and the mantissa is truncated to 24 bits.
        let p = 63 - sum.leading_zeros() as i32;
        let mant = if p >= 23 {
            (sum >> (p - 23)) as u32
        } else {
            (sum << (23 - p)) as u32
        };
        encode(neg, exp + p - 24, mant)
    }
    fn mul_reference(self, rhs: Self) -> (Self, bool) {
        match (decode(self.0), decode(rhs.0)) {
            (
                Decoded::Num {
                    neg: na,
                    exp: ea,
                    mant: ma,
                },
                Decoded::Num {
                    neg: nb,
                    exp: eb,
                    mant: mb,
                },
            ) => {
                let p = booth_product(ma, mb); // in [2^46, 2^48)
                let mut e = ea + eb - 127;
                let m = if p >= 1 << 47 {
                    e += 1;
                    (p >> 24) as u32
                } else {
                    (p >> 23) as u32
                };
                (encode(na ^ nb, e, m), e > 255)
            }
            _ => (Self((self.0 ^ rhs.0) & SIGN), false),
        }
    }    }

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        /// Numbers of every kind: special ones, short ones, close
        /// exponents, any bits.
        fn float(&mut self) -> u32 {
            const SPECIAL: [u32; 16] = [
                0, SIGN, 0x3f80_0000, 0xbf80_0000, MAG_MAX, u32::MAX, 1, 0x807f_ffff, 0x0080_0000, 0x7f80_0000,
                0x3f00_0000, 0x4000_0000, 0x3f80_0001, 0x3f7f_ffff, 0x00ff_ffff, 0x4b80_0000,
            ];
            let x = self.next();
            let bits = (x >> 8) as u32;
            match x >> 60 {
                0 => SPECIAL[(x & 15) as usize],
                1..=9 => (bits & 0x807f_ffff) | (110 + (x & 31) as u32) << 23,
                10 => (bits & 0x807f_0000) | (120 + (x & 15) as u32) << 23,
                11 => (bits & 0x8000_00ff) | (120 + (x & 15) as u32) << 23,
                _ => bits,
            }
        }
    }

    #[test]
    fn sums_and_products_match_the_reference() {
        let mut r = Rng(0x9e37_79b9_7f4a_7c15);
        for i in 0..6_000_000u32 {
            let a = r.float();
            // Now and then nearly the same number, for sums that cancel.
            let b = if i % 13 == 0 { a ^ (r.next() as u32 & 0x8000_0007) } else { r.float() };
            let (a, b) = (Ps2F32(a), Ps2F32(b));
            assert_eq!(a.add_impl(b).0, a.add_reference(b).0, "{a:?} + {b:?}");
            let (p, q) = (a.mul_flagged(b), a.mul_reference(b));
            assert_eq!((p.0 .0, p.1), (q.0 .0, q.1), "{a:?} * {b:?}");
        }
    }

    /// Every multiplier with 1.0 as the multiplicand.
    #[test]
    fn times_one_matches_the_tree() {
        for b in HIDDEN..HIDDEN << 1 {
            let exact = HIDDEN as u64 * b as u64;
            if b & 0xffff != 0 {
                assert_eq!(booth_product(HIDDEN, b), booth_tree(HIDDEN, b, exact), "{b:#x}");
            }
        }
    }

    /// Every square root there is (both exponent parities).
    #[test]
    fn roots_match_the_recurrence() {
        // One in 5 in a debug build, which is slow.
        for m in (HIDDEN..HIDDEN << 1).step_by(if cfg!(debug_assertions) { 5 } else { 1 }) {
            for radicand in [m << 1, m << 2] {
                assert_eq!(root(radicand), srt(radicand, None) >> 2, "{radicand:#x}");
            }
        }
    }

    #[test]
    fn kept_quotients_match_the_recurrence() {
        let mut r = Rng(0x1234_5678_9abc_def1);
        // Few enough different operands that many are found again.
        let some: Vec<u32> = (0..300).map(|_| r.next() as u32 & FRAC_MASK | HIDDEN).collect();
        for i in 0..1_000_000u32 {
            let (a, b) = if i % 2 == 0 {
                (some[r.next() as usize % 300], some[r.next() as usize % 20])
            } else {
                (r.next() as u32 & FRAC_MASK | HIDDEN, r.next() as u32 & FRAC_MASK | HIDDEN)
            };
            assert_eq!(quotient(a, b), srt(a << 2, Some(b << 2)), "{a:#x} / {b:#x}");
        }
    }

    fn f(x: f32) -> Ps2F32 {
        Ps2F32::from_f32_bits(x)
    }

    #[test]
    fn exact_cases_match_ieee() {
        // When the exact result is representable, PS2 and IEEE agree.
        let cases = [
            (1.5f32, 2.25f32),
            (3.0, -0.5),
            (-7.25, 1024.0),
            (0.375, 0.125),
        ];
        for (a, b) in cases {
            assert_eq!((f(a) + f(b)).to_f64(), (a + b) as f64, "{a}+{b}");
            assert_eq!((f(a) - f(b)).to_f64(), (a - b) as f64, "{a}-{b}");
            assert_eq!((f(a) * f(b)).to_f64(), (a * b) as f64, "{a}*{b}");
        }
        assert_eq!((f(1.0) / f(4.0)).to_f64(), 0.25);
        assert_eq!(f(4.0).sqrt().to_f64(), 2.0);
        assert_eq!(f(0.25).sqrt().to_f64(), 0.5);
    }

    #[test]
    fn hardware_rounding_cases() {
        // Results recorded on a real PS2 (ps2autotests).
        let b = Ps2F32::from_bits;
        let max_mant = b(0x3FFF_FFFF);
        // mul is not commutative and can be 1 ulp below truncation.
        assert_eq!((f(1.0) * max_mant).to_bits(), 0x3FFF_FFFE);
        assert_eq!((max_mant * f(1.0)).to_bits(), 0x3FFF_FFFF);
        assert_eq!((max_mant * max_mant).to_bits(), 0x407F_FFFE);
        // div and sqrt are not plain truncation.
        assert_eq!((f(1.0) / max_mant).to_bits(), 0x3F00_0001);
        assert_eq!((f(1.0) / f(3.0)).to_bits(), 0x3EAA_AAAB);
        assert_eq!(max_mant.sqrt().to_bits(), 0x3FB5_04F3);
        assert_eq!(Ps2F32::MAX.sqrt().to_bits(), 0x5FB5_04F3);
        assert_eq!(b(0x7F80_0000).sqrt().to_bits(), 0x5F80_0000);
        // rsqrt(1, 25) and rsqrt(MAX, MAX).
        assert_eq!(f(1.0).rsqrt(f(25.0)).to_bits(), 0x3E4C_CCCD);
        assert_eq!(Ps2F32::MAX.rsqrt(Ps2F32::MAX).to_bits(), 0x5FB5_04F2);
        // add truncates: 1 + (2 - ulp) = 0x403FFFFF.
        assert_eq!((f(1.0) + max_mant).to_bits(), 0x403F_FFFF);
    }

    #[test]
    fn madd_msub_saturate_on_product_overflow() {
        let m = Ps2F32::MAX;
        // acc = MIN cannot cancel an overflowed product.
        assert_eq!(m.mul_add(m, Ps2F32::MIN), Ps2F32::MAX);
        assert_eq!(Ps2F32::MIN.mul_add(Ps2F32::MIN, Ps2F32::MIN), Ps2F32::MAX);
        assert_eq!(m.mul_sub(m, m), Ps2F32::MIN);
        // Without overflow they are acc +- product.
        assert_eq!(f(2.0).mul_add(f(3.0), f(1.0)), f(7.0));
        assert_eq!(f(2.0).mul_sub(f(3.0), f(1.0)), f(-5.0));
    }

    #[test]
    fn mul_is_truncation_or_one_ulp_below() {
        let mut s: u32 = 0x1234_5678;
        let mut low = 0;
        for _ in 0..50_000 {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            let a = Ps2F32::from_bits((s & 0x807F_FFFF) | 0x3F00_0000);
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            let b = Ps2F32::from_bits((s & 0x807F_FFFF) | 0x4000_0000);
            let exact = a.to_f64() * b.to_f64();
            let got = a * b;
            let up = Ps2F32::from_bits(got.to_bits() + 1).to_f64();
            let up2 = Ps2F32::from_bits(got.to_bits() + 2).to_f64();
            assert!(got.to_f64().abs() <= exact.abs(), "{a:?}*{b:?}");
            assert!(up2.abs() > exact.abs(), "{a:?}*{b:?}");
            if up.abs() <= exact.abs() {
                low += 1;
            }
        }
        // The low-carry loss shows up, but rarely.
        assert!(low > 0 && low < 50_000 / 4, "{low}");
    }

    #[test]
    fn div_and_sqrt_are_truncation_or_one_ulp_above() {
        let mut s: u32 = 0xDEAD_BEEF;
        for _ in 0..50_000 {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            let a = Ps2F32::from_bits((s & 0x007F_FFFF) | 0x3F80_0000);
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            let b = Ps2F32::from_bits((s & 0x007F_FFFF) | 0x4000_0000);
            let q = a / b;
            let below = Ps2F32::from_bits(q.to_bits() - 1);
            let above = Ps2F32::from_bits(q.to_bits() + 1);
            assert!(below.to_f64() * b.to_f64() <= a.to_f64(), "{a:?}/{b:?}");
            assert!(above.to_f64() * b.to_f64() > a.to_f64(), "{a:?}/{b:?}");
            let r = a.sqrt();
            let rb = Ps2F32::from_bits(r.to_bits() - 1);
            let ra = Ps2F32::from_bits(r.to_bits() + 1);
            assert!(rb.to_f64() * rb.to_f64() <= a.to_f64(), "sqrt {a:?}");
            assert!(ra.to_f64() * ra.to_f64() > a.to_f64(), "sqrt {a:?}");
        }
    }

    #[test]
    fn add_keeps_one_guard_bit() {
        // 1 - 2^-24: the guard bit borrows, giving the value just below 1
        // (dropping the operand entirely would give 1.0).
        let eps = Ps2F32::from_bits(0x3380_0000);
        assert_eq!((f(1.0) - eps).to_bits(), 0x3F7F_FFFF);
        // Gap of 25 or more: the smaller operand is dropped.
        let tiny = Ps2F32::from_bits(0x3300_0000); // 2^-25
        assert_eq!(f(1.0) - tiny, f(1.0));
    }

    #[test]
    fn denormals_flush_to_signed_zero() {
        // A load keeps the pattern (a store writes it back unchanged)...
        let d = Ps2F32::from_bits(0x0000_0001);
        assert_eq!(d.to_bits(), 0x0000_0001);
        // ...and every operation reads it as signed zero.
        assert_eq!(d.canonical(), Ps2F32::ZERO);
        assert_eq!(Ps2F32::from_bits(0x8000_0001).canonical(), Ps2F32::NEG_ZERO);
        assert!(d.is_zero());
        assert!(d.ps2_eq(Ps2F32::ZERO));
        assert!(!Ps2F32::ZERO.ps2_lt(d));
        assert_eq!(d + Ps2F32::ZERO, Ps2F32::ZERO);
        assert_eq!(d * f(2.0), Ps2F32::ZERO);
        // abs.s, neg.s, min.s and max.s only move raw bits (ee-oracle
        // matches the hardware here), so the pattern survives them.
        assert_eq!(d.abs().to_bits(), 0x0000_0001);
        assert_eq!((-Ps2F32::from_bits(0x8000_0001)).to_bits(), 0x0000_0001);
        assert_eq!(d.max(Ps2F32::ZERO).to_bits(), 0x0000_0001);
        assert_eq!(d.to_i32(), 0);
        let tiny = Ps2F32::from_bits(0x0080_0000); // smallest normal
        assert_eq!(tiny * f(0.5), Ps2F32::ZERO);
        assert_eq!((-tiny) * f(0.5), Ps2F32::NEG_ZERO);
    }

    #[test]
    fn overflow_saturates_no_infinity() {
        let big = Ps2F32::MAX;
        assert_eq!(big * f(2.0), Ps2F32::MAX);
        assert_eq!((-big) * f(2.0), Ps2F32::MIN);
        assert_eq!(big + big, Ps2F32::MAX);
        // Host infinity bits are an ordinary large number on the EE.
        let inf_bits = Ps2F32::from_f32_bits(f32::INFINITY);
        assert_eq!(inf_bits.to_bits(), 0x7F80_0000);
        assert!(inf_bits.to_f64().is_finite());
        assert!(inf_bits.ps2_lt(Ps2F32::MAX));
    }

    #[test]
    fn divide_by_zero_saturates() {
        assert_eq!(f(1.0) / Ps2F32::ZERO, Ps2F32::MAX);
        assert_eq!(f(-1.0) / Ps2F32::ZERO, Ps2F32::MIN);
        assert_eq!(f(1.0) / Ps2F32::NEG_ZERO, Ps2F32::MIN);
    }

    #[test]
    fn sqrt_uses_magnitude() {
        assert_eq!(f(-9.0).sqrt().to_f64(), 3.0);
    }

    #[test]
    fn subtraction_drops_far_operands() {
        let eps = Ps2F32::from_bits(0x3080_0000); // 2^-30, gap 30
        assert_eq!(f(1.0) - eps, f(1.0));
        assert_eq!(f(1.0) - f(1.0), Ps2F32::ZERO);
    }

    #[test]
    fn signed_zero_rules() {
        assert_eq!(Ps2F32::NEG_ZERO + Ps2F32::NEG_ZERO, Ps2F32::NEG_ZERO);
        assert_eq!(Ps2F32::NEG_ZERO + Ps2F32::ZERO, Ps2F32::ZERO);
        assert!(Ps2F32::ZERO.ps2_eq(Ps2F32::NEG_ZERO));
    }

    #[test]
    fn int_conversions() {
        assert_eq!(f(3.99).to_i32(), 3);
        assert_eq!(f(-3.99).to_i32(), -3);
        assert_eq!(f(3.0e9).to_i32(), i32::MAX);
        assert_eq!(f(-3.0e9).to_i32(), i32::MIN);
        assert_eq!(Ps2F32::MAX.to_i32(), i32::MAX);
        assert_eq!(Ps2F32::from_i32(0), Ps2F32::ZERO);
        assert_eq!(Ps2F32::from_i32(-5).to_f64(), -5.0);
        assert_eq!(Ps2F32::from_i32(i32::MIN).to_f64(), -2147483648.0);
        // 2^24 + 1 is not representable: truncates to 2^24.
        assert_eq!(Ps2F32::from_i32(16_777_217).to_f64(), 16_777_216.0);
    }

    #[test]
    fn ordering_and_minmax() {
        let vals = [f(-2.0), f(-0.5), Ps2F32::ZERO, f(0.5), f(3.0), Ps2F32::MAX];
        for w in vals.windows(2) {
            assert!(w[0].ps2_lt(w[1]));
        }
        assert_eq!(f(1.0).min(f(2.0)), f(1.0));
        assert_eq!(f(1.0).max(f(2.0)), f(2.0));
        // min/max order -0 below +0 (hardware); comparisons do not.
        assert_eq!(Ps2F32::ZERO.max(Ps2F32::NEG_ZERO), Ps2F32::ZERO);
        assert_eq!(Ps2F32::NEG_ZERO.max(Ps2F32::ZERO), Ps2F32::ZERO);
        assert_eq!(Ps2F32::ZERO.min(Ps2F32::NEG_ZERO), Ps2F32::NEG_ZERO);
    }
}
