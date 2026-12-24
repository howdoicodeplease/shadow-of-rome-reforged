//! Matrix times vector, the most used maths of the game step, four lanes
//! at a time where the CPU has AVX2.
//!
//! The results are those of [`Ps2F32`] lane by lane, bit for bit. The wide
//! code does the ordinary cases of `mul_flagged` and `add_impl` (integer
//! products, one guard bit, truncation) and leaves a row with a result out
//! of range to the plain code. The only host floats in it turn a whole
//! number below 2^53 into its leading-bit form, which is exact.

use crate::float::Ps2F32;

/// Four lanes, x first.
pub type V4 = [Ps2F32; 4];
/// Four quadwords, in memory order.
pub type M4 = [V4; 4];

/// `MULAx`, `MADDAy`, `MADDAz`, `MADDw` with the quadwords of `m` as `fs`
/// and the lanes of `v` broadcast, one lane after the other.
pub fn apply_plain(m: &M4, v: V4) -> V4 {
    let mut out = [Ps2F32::ZERO; 4];
    for i in 0..4 {
        let acc = m[0][i] * v[0];
        let acc = m[1][i].mul_add(v[1], acc);
        let acc = m[2][i].mul_add(v[2], acc);
        out[i] = m[3][i].mul_add(v[3], acc);
    }
    out
}

/// [`apply_plain`] for one vector.
#[inline]
pub fn apply(m: &M4, v: V4) -> V4 {
    let mut row = [v];
    apply_rows(m, &mut row);
    row[0]
}

/// [`apply_plain`] for each of `rows`, in place.
#[inline]
pub fn apply_rows(m: &M4, rows: &mut [V4]) {
    #[cfg(target_arch = "x86_64")]
    if let Some(simd) = pulp::x86::V3::try_new() {
        simd.vectorize(wide::Rows { simd, m, rows });
        return;
    }
    for r in rows {
        *r = apply_plain(m, *r);
    }
}

#[cfg(target_arch = "x86_64")]
mod wide {
    use super::{apply_plain, M4, V4};
    use crate::float::{booth_product, Ps2F32, KEEPS};
    use pulp::x86::V3;
    use std::arch::x86_64::__m256i;

    const SIGN: i64 = 0x8000_0000;
    const MAG: i64 = 0x7fff_ffff;
    const FRAC: i64 = 0x7f_ffff;
    const HIDDEN: i64 = 0x80_0000;

    pub struct Rows<'a> {
        pub simd: V3,
        pub m: &'a M4,
        pub rows: &'a mut [V4],
    }

    /// Factors taken apart, a lane per 64 bits.
    #[derive(Clone, Copy)]
    struct Factor {
        bits: __m256i,
        exp: __m256i,
        mant: __m256i,
        /// All ones where the factor is zero.
        zero: __m256i,
    }

    #[inline(always)]
    fn set(s: V3, v: i64) -> __m256i {
        s.avx._mm256_set1_epi64x(v)
    }

    #[inline(always)]
    fn load(v: V4) -> __m256i {
        let b = v.map(|l| u64::from(l.to_bits()));
        pulp::cast(b)
    }

    #[inline(always)]
    fn factor(s: V3, bits: __m256i) -> Factor {
        let i = s.avx2;
        let exp = i._mm256_and_si256(i._mm256_srli_epi64::<23>(bits), set(s, 0xff));
        Factor {
            bits,
            exp,
            mant: i._mm256_or_si256(i._mm256_and_si256(bits, set(s, FRAC)), set(s, HIDDEN)),
            zero: i._mm256_cmpeq_epi64(exp, s.avx._mm256_setzero_si256()),
        }
    }

    /// `mul_flagged`; `odd` collects the lanes whose exponent leaves the
    /// range (their result here means nothing).
    #[inline(always)]
    fn mul(s: V3, x: Factor, y: Factor, odd: &mut __m256i) -> __m256i {
        let i = s.avx2;
        let none = s.avx._mm256_setzero_si256();
        let zero = i._mm256_or_si256(x.zero, y.zero);
        let mut p = i._mm256_mul_epu32(x.mant, y.mant);
        // See `booth_product`: only with bits 15..22 clear, and a
        // multiplier whose low 16 bits are not, can the product come out low.
        let clear = i._mm256_cmpeq_epi64(i._mm256_and_si256(p, set(s, 0xff << 15)), none);
        let short = i._mm256_cmpeq_epi64(i._mm256_and_si256(y.bits, set(s, 0xffff)), none);
        let ask = i._mm256_andnot_si256(i._mm256_or_si256(zero, short), clear);
        if s.avx._mm256_testz_si256(ask, ask) == 0 {
            p = tree(s, x, y, p, ask);
        }
        let high = i._mm256_srli_epi64::<47>(p);
        let mant = i._mm256_srlv_epi64(i._mm256_srli_epi64::<23>(p), high);
        let exp = i._mm256_add_epi64(i._mm256_add_epi64(x.exp, y.exp), i._mm256_sub_epi64(high, set(s, 127)));
        *odd = i._mm256_or_si256(*odd, i._mm256_andnot_si256(zero, out_of_range(s, exp)));
        let sign = i._mm256_and_si256(i._mm256_xor_si256(x.bits, y.bits), set(s, SIGN));
        let bits = i._mm256_or_si256(i._mm256_slli_epi64::<23>(exp), i._mm256_and_si256(mant, set(s, FRAC)));
        i._mm256_or_si256(sign, i._mm256_andnot_si256(zero, bits))
    }

    /// The products `p` with the lanes in `ask` as the multiplier's tree
    /// makes them (see `booth_product`).
    #[inline(always)]
    fn tree(s: V3, x: Factor, y: Factor, p: __m256i, ask: __m256i) -> __m256i {
        let i = s.avx2;
        // Times a power of two: from the low 16 bits of `y` alone.
        let ones = i._mm256_and_si256(ask, i._mm256_cmpeq_epi64(x.mant, set(s, HIDDEN)));
        let place = i._mm256_and_si256(i._mm256_srli_epi64::<10>(y.mant), set(s, 63));
        let kept = i._mm256_srlv_epi64(set(s, KEEPS as i64), place);
        let even = i._mm256_cmpeq_epi64(i._mm256_and_si256(y.mant, set(s, 0x2aa)), s.avx._mm256_setzero_si256());
        let keeps = i._mm256_and_si256(i._mm256_and_si256(kept, even), set(s, 1));
        let low = i._mm256_slli_epi64::<15>(i._mm256_sub_epi64(set(s, 1), keeps));
        let p = i._mm256_sub_epi64(p, i._mm256_and_si256(low, ones));
        let ask = i._mm256_andnot_si256(ones, ask);
        if s.avx._mm256_testz_si256(ask, ask) != 0 {
            return p;
        }
        let (a, b): ([u64; 4], [u64; 4]) = (pulp::cast(x.mant), pulp::cast(y.mant));
        let (ask, mut q): ([u64; 4], [u64; 4]) = (pulp::cast(ask), pulp::cast(p));
        for l in 0..4 {
            if ask[l] != 0 {
                q[l] = booth_product(a[l] as u32, b[l] as u32);
            }
        }
        pulp::cast(q)
    }

    /// All ones where `exp` is not in 1..=255.
    #[inline(always)]
    fn out_of_range(s: V3, exp: __m256i) -> __m256i {
        let i = s.avx2;
        i._mm256_or_si256(i._mm256_cmpgt_epi64(set(s, 1), exp), i._mm256_cmpgt_epi64(exp, set(s, 255)))
    }

    /// `add_impl` of two results of [`mul`] or [`add`].
    #[inline(always)]
    fn add(s: V3, x: __m256i, y: __m256i, odd: &mut __m256i) -> __m256i {
        let i = s.avx2;
        let none = s.avx._mm256_setzero_si256();
        let mag = set(s, MAG);
        let swap = i._mm256_cmpgt_epi64(i._mm256_and_si256(y, mag), i._mm256_and_si256(x, mag));
        let big = i._mm256_blendv_epi8(x, y, swap);
        let small = i._mm256_blendv_epi8(y, x, swap);
        let (big_f, small_f) = (factor(s, big), factor(s, small));
        let big2 = i._mm256_slli_epi64::<1>(big_f.mant);
        let small2 = i._mm256_andnot_si256(small_f.zero, i._mm256_slli_epi64::<1>(small_f.mant));
        // A shift by 64 or more leaves nothing, as wanted.
        let small2 = i._mm256_srlv_epi64(small2, i._mm256_sub_epi64(big_f.exp, small_f.exp));
        let sign = set(s, SIGN);
        let differ = i._mm256_cmpeq_epi64(i._mm256_and_si256(i._mm256_xor_si256(x, y), sign), sign);
        let small2 = i._mm256_sub_epi64(i._mm256_xor_si256(small2, differ), differ);
        let sum = i._mm256_add_epi64(big2, small2);
        // `sum` (below 2^27) as a double: its exponent field is 1023 plus
        // the place of the leading bit, and the bits after that one follow.
        let two52 = 0x4330_0000_0000_0000;
        let d = s.avx._mm256_sub_pd(
            s.avx._mm256_castsi256_pd(i._mm256_or_si256(sum, set(s, two52))),
            s.avx._mm256_castsi256_pd(set(s, two52)),
        );
        // The result's exponent is that of `big`, plus the place, minus 24.
        let short = i._mm256_srli_epi64::<29>(s.avx._mm256_castpd_si256(d));
        let bits = i._mm256_add_epi64(
            i._mm256_sub_epi64(short, set(s, (1023 + 24) << 23)),
            i._mm256_slli_epi64::<23>(big_f.exp),
        );
        // Both zero: -0 only from two of them. A sum of nothing is +0.
        let empty = i._mm256_cmpeq_epi64(sum, none);
        // An exponent below 1 or above 255, as the bits have it.
        let exp_off = i._mm256_or_si256(
            i._mm256_cmpgt_epi64(set(s, 1 << 23), bits),
            i._mm256_cmpgt_epi64(bits, mag),
        );
        *odd = i._mm256_or_si256(*odd, i._mm256_andnot_si256(i._mm256_or_si256(empty, big_f.zero), exp_off));
        let r = i._mm256_andnot_si256(empty, i._mm256_or_si256(i._mm256_and_si256(big, sign), bits));
        i._mm256_blendv_epi8(r, i._mm256_and_si256(i._mm256_and_si256(x, y), sign), big_f.zero)
    }

    impl pulp::NullaryFnOnce for Rows<'_> {
        type Output = ();

        #[inline(always)]
        fn call(self) {
            let Rows { simd: s, m, rows } = self;
            let f = [0, 1, 2, 3].map(|k| factor(s, load(m[k])));
            for row in rows {
                let mut odd = s.avx._mm256_setzero_si256();
                let lane = |k: usize| factor(s, set(s, i64::from(row[k].to_bits())));
                let acc = mul(s, f[0], lane(0), &mut odd);
                let p = mul(s, f[1], lane(1), &mut odd);
                let acc = add(s, acc, p, &mut odd);
                let p = mul(s, f[2], lane(2), &mut odd);
                let acc = add(s, acc, p, &mut odd);
                let p = mul(s, f[3], lane(3), &mut odd);
                let acc = add(s, acc, p, &mut odd);
                *row = if s.avx._mm256_testz_si256(odd, odd) == 0 {
                    apply_plain(m, *row)
                } else {
                    let r: [u64; 4] = pulp::cast(acc);
                    r.map(|b| Ps2F32::from_bits(b as u32))
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn next(x: &mut u64) -> u64 {
        *x ^= *x << 13;
        *x ^= *x >> 7;
        *x ^= *x << 17;
        *x
    }

    /// Numbers as the game has them (ones, zeros, short and long ones of
    /// near sizes), and every so often any bits at all.
    fn number(x: &mut u64, wild: bool) -> Ps2F32 {
        let r = next(x);
        let sign = (r as u32) & 0x8000_0000;
        let bits = match (r >> 40) % if wild { 12 } else { 8 } {
            0 => 0,
            1 => 0x3f80_0000,
            2 => (0x3f00_0000 + (r as u32 & 0x07ff_0000)) & 0x7fff_ffff,
            3..=6 => 0x3a00_0000 + (r as u32 & 0x0bff_ffff),
            7 => 0x3f80_0000 + (r as u32 & 0xffff),
            8 => r as u32 & 0x007f_ffff,
            9 => 0x7f00_0000 | (r as u32 & 0x00ff_ffff),
            10 => 0x0080_0000 + (r as u32 & 0x00ff_ffff),
            _ => r as u32 & 0x7fff_ffff,
        };
        Ps2F32::from_bits(bits | sign)
    }

    #[test]
    fn the_wide_code_gives_the_plain_result() {
        let mut x = 0x1234_5678_9abc_def1;
        let rounds: u32 = std::env::var("SOR_MATRIX_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(200_000);
        for n in 0..rounds {
            let wild = n % 3 == 0;
            let mut four = || -> V4 { std::array::from_fn(|_| number(&mut x, wild)) };
            let m: M4 = std::array::from_fn(|_| four());
            let mut rows: M4 = std::array::from_fn(|_| four());
            // Sums that cancel, wholly or nearly.
            if n % 5 == 0 {
                rows[1] = [rows[0][0], -rows[0][0], rows[0][0], -rows[0][0]];
            }
            let want = rows.map(|r| apply_plain(&m, r));
            let before = rows;
            apply_rows(&m, &mut rows);
            assert_eq!(rows, want, "{m:x?} {before:x?}");
        }
    }
}
