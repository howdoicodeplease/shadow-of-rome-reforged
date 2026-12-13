//! The soft-double runtime the retail executable links (GCC's `fp-bit.c`
//! in the PS2 SDK's configuration), ported from the retail instructions.
//!
//! A `double` travels as its IEEE bit pattern in one 64-bit register. The
//! build does no rounding: `pack_d` drops the 8 guard bits, multiply drops
//! the low product word and divide drops the remainder, so results are
//! truncated, not rounded to nearest. There are no denormals (a zero
//! exponent unpacks as zero, and an underflow packs as zero). Infinities and
//! NaNs follow `fp-bit.c`'s classes. All of it is integer code, so this port
//! is plain integer Rust; no host float is involved.

use crate::guest::Guest;
use crate::rt::sx;
use sor_ps2::Ps2F32;

/// `fp_class_type`.
const SNAN: u32 = 0;
const QNAN: u32 = 1;
const ZERO: u32 = 2;
const NUMBER: u32 = 3;
const INFINITY: u32 = 4;

/// `__thenan_df`, the NaN that invalid operations return.
const THENAN_DF: u32 = 0x0049_8a98;

const IMPLICIT_1: u64 = 1 << 60;
const IMPLICIT_2: u64 = 1 << 61;
const QNAN_BIT: u64 = 1 << 51;
const FRAC_MASK: u64 = (1 << 52) - 1;

/// `fp_number_type`. Fields a class leaves unwritten in the original
/// (`normal_exp` and `fraction` of a zero) hold stack garbage there; nothing
/// reads them, so here they are 0.
#[derive(Clone, Copy, Debug)]
struct Fp {
    class: u32,
    sign: u32,
    exp: i32,
    frac: u64,
}

fn the_nan(g: &mut dyn Guest) -> Fp {
    Fp {
        class: g.read_u32(THENAN_DF),
        sign: g.read_u32(THENAN_DF + 4),
        exp: g.read_u32(THENAN_DF + 8) as i32,
        frac: g.read_u64(THENAN_DF + 0x10),
    }
}

/// `unpack_d` at 0x12b998.
fn unpack_d(bits: u64) -> Fp {
    let sign = (bits >> 63) as u32;
    let e = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & FRAC_MASK;
    if e == 0 {
        Fp { class: ZERO, sign, exp: 0, frac: 0 }
    } else if e == 0x7ff {
        if frac == 0 {
            Fp { class: INFINITY, sign, exp: 0x3ff, frac: IMPLICIT_1 }
        } else {
            let class = if frac & QNAN_BIT != 0 { QNAN } else { SNAN };
            Fp { class, sign, exp: 0x3ff, frac }
        }
    } else {
        Fp { class: NUMBER, sign, exp: e - 0x3ff, frac: (frac << 8) | IMPLICIT_1 }
    }
}

/// `pack_d` at 0x12b8c0.
fn pack_d(s: Fp) -> u64 {
    let (exp, frac): (u64, u64) = match s.class {
        SNAN | QNAN => (0x7ff, s.frac | QNAN_BIT),
        INFINITY => (0x7ff, 0),
        ZERO => (0, 0),
        _ if s.frac == 0 => (0, 0),
        _ if s.exp < -0x3fe => (0, 0),
        _ if s.exp >= 0x400 => (0x7ff, 0),
        _ => ((s.exp + 0x3ff) as u64, s.frac >> 8),
    };
    (u64::from(s.sign) << 63) | ((exp & 0x7ff) << 52) | (frac & FRAC_MASK)
}

/// `unpack_f` at 0x12b7f0, for `fptodp`. Returns the 32-bit fraction.
fn unpack_f(bits: u32) -> (u32, u32, i32, u32) {
    let sign = bits >> 31;
    let e = ((bits >> 23) & 0xff) as i32;
    let frac = (bits & 0x007f_ffff) << 7;
    if e == 0 {
        (ZERO, sign, 0, 0)
    } else {
        (NUMBER, sign, e - 0x7f, frac | 0x4000_0000)
    }
}

/// `pack_f` at 0x12b738 (the build's float pack: no infinity, no NaN).
fn pack_f(class: u32, sign: u32, exp: i32, frac: u32) -> u32 {
    let (e, f): (u32, u32) = if class == ZERO || frac == 0 || exp < -0x7e {
        (0, 0)
    } else if exp >= 0x81 {
        (0xff, 0)
    } else if exp == 0x80 {
        if (frac as i32) >= 0 {
            (0xff, frac >> 7)
        } else {
            (0xff, 0)
        }
    } else {
        ((exp + 0x7f) as u32, frac >> 7)
    };
    (sign << 31) | ((e & 0xff) << 23) | (f & 0x007f_ffff)
}

/// Shift right by one, keeping the lost bit as a sticky bit.
fn sticky_shr1(v: u64) -> u64 {
    (v >> 1) | (v & 1)
}

/// `_fpadd_parts` at 0x12ba58.
fn add_parts(g: &mut dyn Guest, a: Fp, b: Fp) -> Fp {
    if a.class < 2 {
        return a;
    }
    if b.class < 2 {
        return b;
    }
    if a.class == INFINITY {
        if b.class != INFINITY || a.sign == b.sign {
            return a;
        }
        return the_nan(g);
    }
    if b.class == INFINITY {
        return b;
    }
    if b.class == ZERO {
        if a.class != ZERO {
            return a;
        }
        return Fp { sign: a.sign & b.sign, ..a };
    }
    if a.class == ZERO {
        return b;
    }
    let (mut a_exp, b_exp) = (a.exp, b.exp);
    let (mut fa, mut fb) = (a.frac, b.frac);
    let diff = a_exp.wrapping_sub(b_exp);
    if diff.wrapping_abs() < 64 {
        if b_exp < a_exp {
            for _ in 0..a_exp - b_exp {
                fb = sticky_shr1(fb);
            }
        }
        while a_exp < b_exp {
            a_exp += 1;
            fa = sticky_shr1(fa);
        }
    } else if b_exp < a_exp {
        fb = 0;
    } else {
        a_exp = b_exp;
        fa = 0;
    }
    let mut t = if a.sign == b.sign {
        Fp { class: NUMBER, sign: a.sign, exp: a_exp, frac: fa.wrapping_add(fb) }
    } else {
        let d = if a.sign == 0 { fa.wrapping_sub(fb) } else { fb.wrapping_sub(fa) };
        let mut t = if (d as i64) < 0 {
            Fp { class: NUMBER, sign: 1, exp: a_exp, frac: d.wrapping_neg() }
        } else {
            Fp { class: NUMBER, sign: 0, exp: a_exp, frac: d }
        };
        while t.frac.wrapping_sub(1) < IMPLICIT_1 - 1 {
            t.frac <<= 1;
            t.exp -= 1;
        }
        t
    };
    if t.frac >= IMPLICIT_2 {
        t.frac = sticky_shr1(t.frac);
        t.exp += 1;
    }
    t
}

/// `dpadd(a, b)` at 0x12bcb8.
pub fn dpadd_v(g: &mut dyn Guest, a: u64, b: u64) -> u64 {
    pack_d(add_parts(g, unpack_d(a), unpack_d(b)))
}

/// `dpsub(a, b)` at 0x12bd10.
pub fn dpsub_v(g: &mut dyn Guest, a: u64, b: u64) -> u64 {
    let mut b = unpack_d(b);
    b.sign ^= 1;
    pack_d(add_parts(g, unpack_d(a), b))
}

/// `dpmul(a, b)` at 0x12bd78 (`_fpmul_parts` inlined).
pub fn dpmul_v(g: &mut dyn Guest, a: u64, b: u64) -> u64 {
    let (mut a, mut b) = (unpack_d(a), unpack_d(b));
    let xs = u32::from(a.sign != b.sign);
    let r = if a.class < 2 {
        a.sign = xs;
        a
    } else if b.class < 2 {
        b.sign = xs;
        b
    } else if a.class == INFINITY {
        if b.class == ZERO {
            the_nan(g)
        } else {
            a.sign = xs;
            a
        }
    } else if b.class == INFINITY {
        if a.class == ZERO {
            the_nan(g)
        } else {
            b.sign = xs;
            b
        }
    } else if a.class == ZERO {
        a.sign = xs;
        a
    } else if b.class == ZERO {
        b.sign = xs;
        b
    } else {
        let p = u128::from(a.frac) * u128::from(b.frac);
        let (mut high, mut low) = ((p >> 64) as u64, p as u64);
        let mut exp = a.exp.wrapping_add(b.exp).wrapping_add(4);
        while high >= IMPLICIT_2 {
            exp = exp.wrapping_add(1);
            if high & 1 != 0 {
                low = (low >> 1) | (1 << 63);
            }
            high >>= 1;
        }
        while high < IMPLICIT_1 {
            high <<= 1;
            if low & (1 << 63) != 0 {
                high |= 1;
            }
            low <<= 1;
            exp = exp.wrapping_sub(1);
        }
        Fp { class: NUMBER, sign: xs, exp, frac: high }
    };
    pack_d(r)
}

/// `dpdiv(a, b)` at 0x12c000 (`_fpdiv_parts` inlined).
pub fn dpdiv_v(g: &mut dyn Guest, a: u64, b: u64) -> u64 {
    let (mut a, b) = (unpack_d(a), unpack_d(b));
    if a.class < 2 {
        return pack_d(a);
    }
    if b.class < 2 {
        return pack_d(b);
    }
    a.sign ^= b.sign;
    if a.class == INFINITY || a.class == ZERO {
        if a.class != b.class {
            return pack_d(a);
        }
        return pack_d(the_nan(g));
    }
    if b.class == INFINITY {
        a.frac = 0;
        a.exp = 0;
        return pack_d(a);
    }
    if b.class == ZERO {
        a.class = INFINITY;
        return pack_d(a);
    }
    let (mut numer, denom) = (a.frac, b.frac);
    a.exp = a.exp.wrapping_sub(b.exp);
    if numer < denom {
        a.exp = a.exp.wrapping_sub(1);
        numer <<= 1;
    }
    let mut bit = IMPLICIT_1;
    let mut q = 0u64;
    while bit != 0 {
        if numer >= denom {
            numer = numer.wrapping_sub(denom);
            q |= bit;
        }
        numer <<= 1;
        bit >>= 1;
    }
    a.frac = q;
    pack_d(a)
}

/// `litodp(i)` at 0x12c2b0: `int` to `double`.
pub fn litodp_v(i: i32) -> u64 {
    if i == 0 {
        return pack_d(Fp { class: ZERO, sign: 0, exp: 0, frac: 0 });
    }
    if i == i32::MIN {
        return 0xc1e0_0000_0000_0000;
    }
    let mut s = Fp {
        class: NUMBER,
        sign: (i as u32) >> 31,
        exp: 60,
        frac: u64::from(i.unsigned_abs()),
    };
    while s.frac < IMPLICIT_1 {
        s.frac <<= 1;
        s.exp -= 1;
    }
    pack_d(s)
}

/// `dptoli(d)` at 0x12c368: `double` to `int`, truncating, saturating.
pub fn dptoli_v(d: u64) -> i32 {
    let s = unpack_d(d);
    match s.class {
        ZERO | SNAN | QNAN => 0,
        INFINITY => {
            if s.sign != 0 {
                i32::MIN
            } else {
                i32::MAX
            }
        }
        _ if s.exp < 0 => 0,
        _ if s.exp >= 31 => {
            if s.sign != 0 {
                i32::MIN
            } else {
                i32::MAX
            }
        }
        _ => {
            let v = (s.frac >> (60 - s.exp)) as i32;
            if s.sign != 0 {
                v.wrapping_neg()
            } else {
                v
            }
        }
    }
}

/// `fptodp(f)` at 0x12b880: `float` to `double`.
pub fn fptodp_v(f: Ps2F32) -> u64 {
    let (class, sign, exp, frac) = unpack_f(f.to_bits());
    pack_d(Fp { class, sign, exp, frac: u64::from(frac) << 30 })
}

/// `dptofp(d)` at 0x12c438: `double` to `float`, truncating.
pub fn dptofp_v(d: u64) -> Ps2F32 {
    let s = unpack_d(d);
    let hi = ((s.frac << 2) as i64 >> 32) as u32;
    let frac = if s.frac & 0x3fff_ffff != 0 { hi | 1 } else { hi };
    Ps2F32::from_bits(pack_f(s.class, s.sign, s.exp, frac))
}

/// `__floatdidf(x)` at 0x12b368: `long long` to `double`.
pub fn floatdidf_v(g: &mut dyn Guest, x: u64) -> u64 {
    const TWO16: u64 = 0x40f0_0000_0000_0000;
    const TWO32: u64 = 0x41f0_0000_0000_0000;
    let hi = litodp_v((x >> 32) as i32);
    let hi = dpmul_v(g, hi, TWO16);
    let hi = dpmul_v(g, hi, TWO16);
    let lo_i = x as u32 as i32;
    let mut lo = litodp_v(lo_i);
    if lo_i < 0 {
        lo = dpadd_v(g, lo, TWO32);
    }
    dpadd_v(g, hi, lo)
}

/// `_d_utod(u)` at 0x100230: `unsigned int` to `double`.
pub fn d_utod_v(g: &mut dyn Guest, u: u32) -> u64 {
    if u != 0 {
        floatdidf_v(g, u64::from(u))
    } else {
        let r = floatdidf_v(g, 0);
        dpadd_v(g, r, r)
    }
}

/// `fpcmp_parts` at 0x12c140, reached through `dpcmp(a, b)` at 0x12c260.
/// Returns -1, 0 or 1 by value; either operand NaN gives 1.
pub fn dpcmp_v(a: u64, b: u64) -> i32 {
    let a = unpack_d(a);
    let b = unpack_d(b);
    let sgn = |s: u32, neg: i32| if s != 0 { neg } else { -neg };
    if a.class < 2 || b.class < 2 {
        return 1;
    }
    if a.class == INFINITY && b.class == INFINITY {
        return b.sign as i32 - a.sign as i32;
    }
    if a.class == INFINITY {
        return sgn(a.sign, -1);
    }
    if b.class == INFINITY {
        return sgn(b.sign, 1);
    }
    if a.class == ZERO && b.class == ZERO {
        return 0;
    }
    if a.class == ZERO {
        return sgn(b.sign, 1);
    }
    if b.class == ZERO {
        return sgn(a.sign, -1);
    }
    if a.sign != b.sign {
        return sgn(a.sign, -1);
    }
    if a.exp > b.exp || (a.exp == b.exp && a.frac > b.frac) {
        return sgn(a.sign, -1);
    }
    if a.exp < b.exp || a.frac < b.frac {
        return sgn(a.sign, 1);
    }
    0
}

/// `__floatdisf(x)` at 0x12b410: `long long` to `float`, through double.
/// Magnitudes past 2^53 first fold their low 11 bits into a sticky bit.
pub fn floatdisf_v(g: &mut dyn Guest, x: u64) -> Ps2F32 {
    const TWO16: u64 = 0x40f0_0000_0000_0000;
    const TWO32: u64 = 0x41f0_0000_0000_0000;
    let mut u = x;
    if x.wrapping_add(u64::MAX >> 11) > (u64::MAX << 11) >> 10 && x & 0x7ff != 0 {
        u |= 0x800;
    }
    let hi = litodp_v((u >> 32) as i32);
    let hi = dpmul_v(g, hi, TWO16);
    let hi = dpmul_v(g, hi, TWO16);
    let lo_i = u as u32 as i32;
    let mut lo = litodp_v(lo_i);
    if lo_i < 0 {
        lo = dpadd_v(g, lo, TWO32);
    }
    let d = dpadd_v(g, hi, lo);
    dptofp_v(d)
}

// ---- libgcc 64-bit integer helpers ---------------------------------------------

/// `__muldi3(a, b)` at 0x129ae0: the low 64 bits of the product.
pub fn muldi3_v(a: u64, b: u64) -> u64 {
    a.wrapping_mul(b)
}

/// `__divdi3(a, b)` at 0x129b58: signed 64-bit division, truncating
/// (`__udivmoddi4` on magnitudes, then the sign). Exact for every b != 0,
/// and `i64::MIN / -1` wraps. For b == 0 the original executes
/// `break 7` (a trap the game never takes); this returns 0.
pub fn divdi3_v(a: u64, b: u64) -> u64 {
    let (a, b) = (a as i64, b as i64);
    if b == 0 {
        return 0;
    }
    a.wrapping_div(b) as u64
}

// ---- GenFn adapters ----------------------------------------------------------

fn arg(i: &[u64], k: usize) -> u64 {
    i.get(k).copied().unwrap_or(0)
}

pub fn dpadd(g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    (dpadd_v(g, arg(i, 0), arg(i, 1)), Ps2F32::ZERO)
}
pub fn dpsub(g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    (dpsub_v(g, arg(i, 0), arg(i, 1)), Ps2F32::ZERO)
}
pub fn dpmul(g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    (dpmul_v(g, arg(i, 0), arg(i, 1)), Ps2F32::ZERO)
}
pub fn dpdiv(g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    (dpdiv_v(g, arg(i, 0), arg(i, 1)), Ps2F32::ZERO)
}
pub fn litodp(_g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    (litodp_v(arg(i, 0) as i32), Ps2F32::ZERO)
}
pub fn dptoli(_g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    (sx(dptoli_v(arg(i, 0)) as u32), Ps2F32::ZERO)
}
pub fn fptodp(_g: &mut dyn Guest, _i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    (fptodp_v(f.first().copied().unwrap_or(Ps2F32::ZERO)), Ps2F32::ZERO)
}
pub fn dptofp(_g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    (0, dptofp_v(arg(i, 0)))
}
pub fn floatdidf(g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    (floatdidf_v(g, arg(i, 0)), Ps2F32::ZERO)
}
pub fn d_utod(g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    (d_utod_v(g, arg(i, 0) as u32), Ps2F32::ZERO)
}
pub fn dpcmp(_g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    (sx(dpcmp_v(arg(i, 0), arg(i, 1)) as u32), Ps2F32::ZERO)
}
pub fn floatdisf(g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    (0, floatdisf_v(g, arg(i, 0)))
}
pub fn muldi3(_g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    (muldi3_v(arg(i, 0), arg(i, 1)), Ps2F32::ZERO)
}
pub fn divdi3(_g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    (divdi3_v(arg(i, 0), arg(i, 1)), Ps2F32::ZERO)
}
