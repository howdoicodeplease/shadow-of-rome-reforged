//! newlib single-precision maths (`sf_*.c`, `kf_*.c`) as linked into the
//! retail executable, ported from the retail instructions.
//!
//! The EE FPU is not IEEE (ADR 0003): every float operation goes through
//! [`Ps2F32`] in the order and with the operand order the retail code uses
//! (`mul.s` is not commutative on the EE). `GET_FLOAT_WORD` and
//! `SET_FLOAT_WORD` are raw bit moves. The retail build has no infinity or
//! NaN checks (newlib's `_FLT_LARGEST_EXPONENT_IS_NORMAL` and
//! `_FLT_NO_DENORMALS` configuration), so neither has this port.
//!
//! The constant tables (`npio2_hw`, `two_over_pi`, `PIo2`, `init_jk`) are
//! read from guest memory at their retail addresses, as the original does.

use crate::guest::Guest;
use sor_ps2::Ps2F32;

const fn c(bits: u32) -> Ps2F32 {
    Ps2F32::from_bits(bits)
}

const ZERO: Ps2F32 = Ps2F32::ZERO;
const ONE: Ps2F32 = c(0x3f80_0000);
const HALF: Ps2F32 = c(0x3f00_0000);
const TWO8: Ps2F32 = c(0x4380_0000);
const TWON8: Ps2F32 = c(0x3b80_0000);
const HUGE: Ps2F32 = c(0x7149_f2c9);
const TINY: Ps2F32 = c(0x0da2_425f);

/// `npio2_hw[]` (indexed from 1 here: `NPIO2_HW + 4 * n` is entry n-1).
const NPIO2_HW_M4: u32 = 0x0049_7b5c;
/// `two_over_pi[]` as 8-bit chunks (`ipio2` of `__kernel_rem_pio2f`).
const TWO_OVER_PI: u32 = 0x0049_7848;
/// `init_jk[]` of `__kernel_rem_pio2f`.
const INIT_JK: u32 = 0x0049_7d50;
/// `PIo2[]` of `__kernel_rem_pio2f`.
const PIO2: u32 = 0x0049_7d60;

fn farg(f: &[Ps2F32], i: usize) -> Ps2F32 {
    f.get(i).copied().unwrap_or(ZERO)
}

fn ret(v: Ps2F32) -> (u64, Ps2F32) {
    (0, v)
}

// ---- bit-level helpers ---------------------------------------------------

/// `fabsf` at 0x11f4e8.
pub fn fabsf_v(x: Ps2F32) -> Ps2F32 {
    c(x.to_bits() & 0x7fff_ffff)
}

/// `copysignf` at 0x11f3d0.
pub fn copysignf_v(x: Ps2F32, y: Ps2F32) -> Ps2F32 {
    c((x.to_bits() & 0x7fff_ffff) | (y.to_bits() & 0x8000_0000))
}

/// `floorf` at 0x11f510.
pub fn floorf_v(x: Ps2F32) -> Ps2F32 {
    let mut i0 = x.to_bits() as i32;
    let ix = (i0 as u32) & 0x7fff_ffff;
    let j0 = (ix >> 23) as i32 - 0x7f;
    if j0 >= 23 {
        return x;
    }
    if j0 < 0 {
        if ZERO.ps2_lt(x + HUGE) {
            if i0 >= 0 {
                i0 = 0;
            } else if ix > 0x007f_ffff {
                i0 = 0xbf80_0000u32 as i32;
            }
        }
    } else {
        let i = 0x007f_ffffi32 >> j0;
        if i0 & i == 0 {
            return x;
        }
        if ZERO.ps2_lt(x + HUGE) {
            if i0 < 0 {
                i0 = i0.wrapping_add(0x0080_0000i32 >> j0);
            }
            i0 &= !i;
        }
    }
    c(i0 as u32)
}

/// `scalbnf` at 0x11f5e8.
pub fn scalbnf_v(x: Ps2F32, n: i32) -> Ps2F32 {
    let hx = x.to_bits();
    let ix = hx & 0x7fff_ffff;
    if ix <= 0x007f_ffff {
        return x;
    }
    let k = (ix >> 23) as i32 + n;
    let big = if k >= 0x100 {
        HUGE
    } else if k > 0 {
        return c((hx & 0x807f_ffff) | ((k as u32) << 23));
    } else if n > 50000 {
        HUGE
    } else {
        TINY
    };
    copysignf_v(big, x) * big
}

// ---- kernels ---------------------------------------------------------------

/// `__kernel_sinf(x, y, iy)` at 0x11e780.
fn kernel_sinf(x: Ps2F32, y: Ps2F32, iy: i32) -> Ps2F32 {
    let ix = x.to_bits() & 0x7fff_ffff;
    if ix < 0x3200_0000 && x.to_i32() == 0 {
        return x;
    }
    let z = x * x;
    let v = z * x;
    let mut r = z * c(0x2f2e_c9d2);
    r = r + c(0xb2d7_2f34);
    r = z * r;
    r = r + c(0x3638_ef1a);
    r = z * r;
    r = r + c(0xb950_0d01);
    r = z * r;
    let r = r + c(0x3c08_8889);
    if iy == 0 {
        let t = z * r;
        let t = t + c(0xbe2a_aaaa);
        let t = v * t;
        x + t
    } else {
        let vr = v * r;
        let hy = y * HALF;
        let vs = v * c(0xbe2a_aaaa);
        let t = hy - vr;
        let t = z * t;
        let t = t - y;
        let t = t - vs;
        x - t
    }
}

/// `__kernel_cosf(x, y)` at 0x11ddc8.
fn kernel_cosf(x: Ps2F32, y: Ps2F32) -> Ps2F32 {
    let ix = x.to_bits() & 0x7fff_ffff;
    if ix < 0x3200_0000 && x.to_i32() == 0 {
        return ONE;
    }
    let z = x * x;
    let mut p = z * c(0xad47_d74e);
    p = p + c(0x310f_74f5);
    p = z * p;
    p = p + c(0xb493_f27b);
    p = z * p;
    p = p + c(0x37d0_0d00);
    p = z * p;
    p = p + c(0xbab6_0b60);
    p = z * p;
    p = p + c(0x3d2a_aaaa);
    let r = z * p;
    if ix < 0x3e99_999a {
        let zr = z * r;
        let xy = x * y;
        let hz = z * HALF;
        let t = zr - xy;
        let t = hz - t;
        ONE - t
    } else {
        let qx = if ix > 0x3f48_0000 {
            c(0x3e90_0000)
        } else {
            c(ix.wrapping_sub(0x0100_0000))
        };
        let zr = z * r;
        let xy = x * y;
        let hz = z * HALF;
        let a = ONE - qx;
        let t = zr - xy;
        let hq = hz - qx;
        let t = hq - t;
        a - t
    }
}

/// `__kernel_rem_pio2f(x, y, e0, nx, prec = 2, two_over_pi)` at 0x11df18.
/// Returns `n & 7` and `y[0..2]`.
fn kernel_rem_pio2f(g: &mut dyn Guest, x: &[Ps2F32], e0: i32, nx: i32) -> (i32, [Ps2F32; 2]) {
    const PREC: u32 = 2;
    let ipio2 = |g: &mut dyn Guest, j: i32| -> Ps2F32 {
        Ps2F32::from_i32(g.read_u32(TWO_OVER_PI.wrapping_add((j as u32).wrapping_mul(4))) as i32)
    };
    let mut iq = [0i32; 20];
    let mut f = [ZERO; 20];
    let mut q = [ZERO; 20];
    let mut fq = [ZERO; 20];
    let u = |i: i32| i as usize;

    let jk = g.read_u32(INIT_JK + 4 * PREC) as i32;
    let jp = jk;
    let jx = nx - 1;
    let mut jv = e0 - 3;
    if jv < 0 {
        jv = e0 + 4;
    }
    jv >>= 3;
    if jv < 0 {
        jv = 0;
    }
    let mut q0 = e0 - 8 * jv - 8;

    let mut j = jv - jx;
    let m = jx + jk;
    for i in 0..=m {
        f[u(i)] = if j < 0 { ZERO } else { ipio2(g, j) };
        j += 1;
    }
    for i in 0..=jk {
        let mut fw = ZERO;
        for j in 0..=jx {
            fw = fw + x[u(j)] * f[u(jx + i - j)];
        }
        q[u(i)] = fw;
    }

    let mut jz = jk;
    let (mut z, n, ih);
    loop {
        // recompute:
        z = q[u(jz)];
        let mut i = 0;
        let mut j = jz;
        while j > 0 {
            let fw = Ps2F32::from_i32((z * TWON8).to_i32());
            iq[u(i)] = (z - fw * TWO8).to_i32();
            z = q[u(j - 1)] + fw;
            i += 1;
            j -= 1;
        }
        z = scalbnf_v(z, q0);
        let fl = floorf_v(z * c(0x3e00_0000));
        z = z - fl * c(0x4100_0000);
        let mut nn = z.to_i32();
        z = z - Ps2F32::from_i32(nn);
        let mut h = 0;
        if q0 > 0 {
            let k = u(jz - 1);
            let i = iq[k] >> (8 - q0);
            nn = nn.wrapping_add(i);
            iq[k] = iq[k].wrapping_sub(i << (8 - q0));
            h = iq[k] >> (7 - q0);
        } else if q0 == 0 {
            h = iq[u(jz - 1)] >> 8;
        } else if HALF.ps2_le(z) {
            h = 2;
        }
        if h > 0 {
            nn = nn.wrapping_add(1);
            let mut carry = 0;
            for i in 0..jz {
                let j = iq[u(i)];
                if carry == 0 {
                    if j != 0 {
                        carry = 1;
                        iq[u(i)] = 0x100 - j;
                    }
                } else {
                    iq[u(i)] = 0xff - j;
                }
            }
            if q0 == 1 {
                iq[u(jz - 1)] &= 0x7f;
            } else if q0 == 2 {
                iq[u(jz - 1)] &= 0x3f;
            }
            if h == 2 {
                z = ONE - z;
                if carry != 0 {
                    z = z - scalbnf_v(ONE, q0);
                }
            }
        }
        if z.ps2_eq(ZERO) {
            let mut j = 0;
            let mut i = jz - 1;
            while i >= jk {
                j |= iq[u(i)];
                i -= 1;
            }
            if j == 0 {
                let mut k = 1;
                while iq[u(jk - k)] == 0 {
                    k += 1;
                }
                for i in jz + 1..=jz + k {
                    f[u(jx + i)] = ipio2(g, jv + i);
                    let mut fw = ZERO;
                    for j in 0..=jx {
                        fw = fw + x[u(j)] * f[u(jx + i - j)];
                    }
                    q[u(i)] = fw;
                }
                jz += k;
                continue;
            }
        }
        n = nn;
        ih = h;
        break;
    }

    if z.ps2_eq(ZERO) {
        jz -= 1;
        q0 -= 8;
        while iq[u(jz)] == 0 {
            jz -= 1;
            q0 -= 8;
        }
    } else {
        z = scalbnf_v(z, q0.wrapping_neg());
        if TWO8.ps2_le(z) {
            let fw = Ps2F32::from_i32((z * TWON8).to_i32());
            iq[u(jz)] = (z - fw * TWO8).to_i32();
            jz += 1;
            q0 += 8;
            iq[u(jz)] = fw.to_i32();
        } else {
            iq[u(jz)] = z.to_i32();
        }
    }

    let mut fw = scalbnf_v(ONE, q0);
    let mut i = jz;
    while i >= 0 {
        q[u(i)] = fw * Ps2F32::from_i32(iq[u(i)]);
        fw = fw * TWON8;
        i -= 1;
    }

    let mut i = jz;
    while i >= 0 {
        let mut fw = ZERO;
        let mut k = 0;
        while k <= jp && k <= jz - i {
            let p = Ps2F32::from_bits(g.read_u32(PIO2 + 4 * k as u32));
            fw = fw + p * q[u(i + k)];
            k += 1;
        }
        fq[u(jz - i)] = fw;
        i -= 1;
    }

    // prec 2:
    let mut fw = ZERO;
    let mut i = jz;
    while i >= 0 {
        fw = fw + fq[u(i)];
        i -= 1;
    }
    let y0 = if ih == 0 { fw } else { -fw };
    let mut fw = fq[0] - fw;
    for i in 1..=jz {
        fw = fw + fq[u(i)];
    }
    let y1 = if ih == 0 { fw } else { -fw };
    (n & 7, [y0, y1])
}

/// `__ieee754_rem_pio2f(x, y)` at 0x11c8e8: returns n and `y[0..2]`.
fn rem_pio2f(g: &mut dyn Guest, x: Ps2F32) -> (i32, [Ps2F32; 2]) {
    let hx = x.to_bits() as i32;
    let ix = (hx as u32) & 0x7fff_ffff;
    let pio2_1 = c(0x3fc9_0f80);
    let pio2_1t = c(0x3735_4442);
    let pio2_2 = c(0x3735_43ff);
    let pio2_2t = c(0x2e85_a308);
    let pio2_3 = c(0x2e85_a300);
    let pio2_3t = c(0x248d_3131);
    if ix <= 0x3f49_0fd8 {
        return (0, [x, ZERO]);
    }
    if ix < 0x4016_cbe4 {
        let big = ix & 0xffff_fff0 == 0x3fc9_0fd0;
        if hx > 0 {
            let mut z = x - pio2_1;
            let t = if big {
                z = z - pio2_2;
                pio2_2t
            } else {
                pio2_1t
            };
            let y0 = z - t;
            let y1 = (z - y0) - t;
            return (1, [y0, y1]);
        } else {
            let mut z = x + pio2_1;
            let t = if big {
                z = z + pio2_2;
                pio2_2t
            } else {
                pio2_1t
            };
            let y0 = z + t;
            let y1 = (z - y0) + t;
            return (-1, [y0, y1]);
        }
    }
    if ix <= 0x4349_0f80 {
        let t = fabsf_v(x);
        let n = (t * c(0x3f22_f984) + HALF).to_i32();
        let fnn = Ps2F32::from_i32(n);
        let mut r = t - fnn * pio2_1;
        let mut w = fnn * pio2_1t;
        let mut y0 = r - w;
        let mismatch = n < 32
            && ix & 0xffff_ff00 != g.read_u32(NPIO2_HW_M4.wrapping_add((n as u32).wrapping_mul(4)));
        if !mismatch {
            let j = (ix >> 23) as i32;
            let e = |v: Ps2F32| ((v.to_bits() >> 23) & 0xff) as i32;
            if j - e(y0) > 8 {
                let t = r;
                w = fnn * pio2_2;
                let w2 = fnn * pio2_2t;
                r = t - w;
                w = w2 - ((t - r) - w);
                y0 = r - w;
                if j - e(y0) > 25 {
                    let t = r;
                    w = fnn * pio2_3;
                    let w2 = fnn * pio2_3t;
                    r = t - w;
                    w = w2 - ((t - r) - w);
                    y0 = r - w;
                }
            }
        }
        let y1 = (r - y0) - w;
        return if hx < 0 {
            (n.wrapping_neg(), [-y0, -y1])
        } else {
            (n, [y0, y1])
        };
    }
    // Large arguments.
    let e0 = (ix as i32 >> 23) - 134;
    let mut z = c(ix.wrapping_sub((e0 as u32) << 23));
    let mut tx = [ZERO; 3];
    for t in tx.iter_mut().take(2) {
        *t = Ps2F32::from_i32(z.to_i32());
        z = (z - *t) * TWO8;
    }
    tx[2] = z;
    let mut nx = 3;
    while tx[nx - 1].ps2_eq(ZERO) {
        nx -= 1;
    }
    let (n, y) = kernel_rem_pio2f(g, &tx, e0, nx as i32);
    if hx < 0 {
        (n.wrapping_neg(), [-y[0], -y[1]])
    } else {
        (n, y)
    }
}

// ---- public routines -------------------------------------------------------

/// `sinf(x)` at 0x11f6b0.
pub fn sinf_v(g: &mut dyn Guest, x: Ps2F32) -> Ps2F32 {
    let ix = x.to_bits() & 0x7fff_ffff;
    if ix <= 0x3f49_0fd8 {
        return kernel_sinf(x, ZERO, 0);
    }
    let (n, y) = rem_pio2f(g, x);
    match n & 3 {
        0 => kernel_sinf(y[0], y[1], 1),
        1 => kernel_cosf(y[0], y[1]),
        2 => -kernel_sinf(y[0], y[1], 1),
        _ => -kernel_cosf(y[0], y[1]),
    }
}

/// `cosf(x)` at 0x11f410.
pub fn cosf_v(g: &mut dyn Guest, x: Ps2F32) -> Ps2F32 {
    let ix = x.to_bits() & 0x7fff_ffff;
    if ix <= 0x3f49_0fd8 {
        return kernel_cosf(x, ZERO);
    }
    let (n, y) = rem_pio2f(g, x);
    match n & 3 {
        0 => kernel_cosf(y[0], y[1]),
        1 => -kernel_sinf(y[0], y[1], 1),
        2 => -kernel_cosf(y[0], y[1]),
        _ => kernel_sinf(y[0], y[1], 1),
    }
}

pub fn sinf(g: &mut dyn Guest, _i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    ret(sinf_v(g, farg(f, 0)))
}

pub fn cosf(g: &mut dyn Guest, _i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    ret(cosf_v(g, farg(f, 0)))
}

pub fn fabsf(_g: &mut dyn Guest, _i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    ret(fabsf_v(farg(f, 0)))
}

/// `atanhi[]`, `atanlo[]` and `aT[]` of `atanf`.
const ATANHI: u32 = 0x0049_7e28;
const ATANLO: u32 = 0x0049_7e38;
const AT: u32 = 0x0049_7e48;

fn rdf(g: &mut dyn Guest, a: u32) -> Ps2F32 {
    Ps2F32::from_bits(g.read_u32(a))
}

/// `atanf(x)` at 0x11f140.
pub fn atanf_v(g: &mut dyn Guest, x: Ps2F32) -> Ps2F32 {
    let hx = x.to_bits() as i32;
    let ix = (hx as u32) & 0x7fff_ffff;
    if ix >= 0x5080_0000 {
        let (hi, lo) = (rdf(g, ATANHI + 12), rdf(g, ATANLO + 12));
        return if hx > 0 { hi + lo } else { -hi - lo };
    }
    let (id, x) = if ix < 0x3ee0_0000 {
        if ix < 0x3100_0000 && ONE.ps2_lt(x + HUGE) {
            return x;
        }
        (-1, x)
    } else {
        let x = fabsf_v(x);
        if ix < 0x3f98_0000 {
            if ix < 0x3f30_0000 {
                let n = (x + x) - ONE;
                let d = x + c(0x4000_0000);
                (0, n / d)
            } else {
                let d = x + ONE;
                let n = x - ONE;
                (1, n / d)
            }
        } else if ix < 0x401c_0000 {
            let d = x * c(0x3fc0_0000);
            let n = x - c(0x3fc0_0000);
            let d = d + ONE;
            (2, n / d)
        } else {
            (3, c(0xbf80_0000) / x)
        }
    };
    let mut at = [ZERO; 11];
    for (i, a) in at.iter_mut().enumerate() {
        *a = rdf(g, AT + 4 * i as u32);
    }
    let z = x * x;
    let w = z * z;
    let mut p = at[8] + w * at[10];
    let mut q = at[7] + w * at[9];
    p = at[6] + w * p;
    q = at[5] + w * q;
    p = at[4] + w * p;
    q = at[3] + w * q;
    p = at[2] + w * p;
    q = at[1] + w * q;
    let s2 = w * q;
    p = at[0] + w * p;
    let s1 = z * p;
    if id < 0 {
        let t = x * (s1 + s2);
        return x - t;
    }
    let (lo, hi) = (rdf(g, ATANLO + 4 * id as u32), rdf(g, ATANHI + 4 * id as u32));
    let t = x * (s1 + s2);
    let t = (t - lo) - x;
    let z = hi - t;
    if hx < 0 {
        -z
    } else {
        z
    }
}

/// `atan2f(y, x)` at 0x11bcd0 (`__ieee754_atan2f`, reached through the
/// wrapper at 0x11f840).
pub fn atan2f_v(g: &mut dyn Guest, y: Ps2F32, x: Ps2F32) -> Ps2F32 {
    const PI: Ps2F32 = c(0x4049_0fda);
    const PI_O_2: Ps2F32 = c(0x3fc9_0fda);
    const PI_LO: Ps2F32 = c(0x3422_2168);
    let hx = x.to_bits() as i32;
    let ix = (hx as u32) & 0x7fff_ffff;
    let hy = y.to_bits() as i32;
    let iy = (hy as u32) & 0x7fff_ffff;
    if hx as u32 == 0x3f80_0000 {
        return atanf_v(g, y);
    }
    let m = ((hy as u32) >> 31) | (((hx >> 30) as u32) & 2);
    if iy <= 0x007f_ffff {
        return match m {
            0 | 1 => y,
            2 => PI,
            _ => c(0xc049_0fda),
        };
    }
    if ix <= 0x007f_ffff {
        return if hy < 0 { c(0xbfc9_0fda) } else { PI_O_2 };
    }
    let k = (iy.wrapping_sub(ix) as i32) >> 23;
    let z = if k > 60 {
        PI_O_2
    } else if hx < 0 && k < -60 {
        ZERO
    } else {
        atanf_v(g, fabsf_v(y / x))
    };
    match m {
        0 => z,
        1 => c(z.to_bits() ^ 0x8000_0000),
        2 => PI - (z - PI_LO),
        _ => (z - PI_LO) - PI,
    }
}

pub fn atanf(g: &mut dyn Guest, _i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    ret(atanf_v(g, farg(f, 0)))
}

pub fn atan2f(g: &mut dyn Guest, _i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    ret(atan2f_v(g, farg(f, 0), farg(f, 1)))
}

/// `__ieee754_sqrtf(x)` at 0x11cc98 (bit by bit, in integers).
pub fn sqrtf_v(x: Ps2F32) -> Ps2F32 {
    let mut ix = x.to_bits() as i32;
    let hx = (ix as u32) & 0x7fff_ffff;
    if hx <= 0x007f_ffff {
        return x;
    }
    if ix < 0 {
        let d = x - x;
        return d / d;
    }
    let mut m = (ix >> 23) - 127;
    ix = ((ix & 0x007f_ffff) | 0x0080_0000) << (m & 1);
    m >>= 1;
    ix <<= 1;
    let (mut q, mut s, mut r) = (0i32, 0i32, 0x0100_0000i32);
    while r != 0 {
        let t = s + r;
        if t <= ix {
            s = t + r;
            ix -= t;
            q += r;
        }
        ix <<= 1;
        r >>= 1;
    }
    // `one - tiny >= one` and `one + tiny > one` fold to true and false.
    if ix != 0 {
        q += q & 1;
    }
    c(((q >> 1) + 0x3f00_0000 + (m << 23)) as u32)
}

/// `__ieee754_sqrt(x)` at 0x11b588 (double, bit by bit), reached through
/// the wrapper `sqrt` at 0x11f810. Doubles are bit patterns.
pub fn sqrt_v(g: &mut dyn Guest, x: u64) -> u64 {
    use super::softdouble::{dpadd_v, dpdiv_v, dpmul_v, dpsub_v};
    const SIGN: u32 = 0x8000_0000;
    let mut ix0 = (x >> 32) as i32;
    let mut ix1 = x as u32;
    if ix0 as u32 & 0x7ff0_0000 == 0x7ff0_0000 {
        let xx = dpmul_v(g, x, x);
        return dpadd_v(g, xx, x);
    }
    if ix0 <= 0 {
        if (ix0 as u32 & 0x7fff_ffff) | ix1 == 0 {
            return x;
        }
        if ix0 < 0 {
            let d = dpsub_v(g, x, x);
            return dpdiv_v(g, d, d);
        }
    }
    let mut m = ix0 >> 20;
    if m == 0 {
        while ix0 == 0 {
            m -= 21;
            ix0 |= (ix1 >> 11) as i32;
            ix1 <<= 21;
        }
        let mut i = 0u32;
        while ix0 & 0x0010_0000 == 0 {
            ix0 <<= 1;
            i += 1;
        }
        m = m - i as i32 + 1;
        // `srlv` by (32 - i) & 31: for i == 0 this ors in all of ix1.
        ix0 |= (ix1 >> (32u32.wrapping_sub(i) & 31)) as i32;
        ix1 <<= i & 31;
    }
    m -= 1023;
    ix0 = (ix0 & 0x000f_ffff) | 0x0010_0000;
    let carry = |ix0: i32, ix1: u32| ix0.wrapping_add(ix0).wrapping_add((ix1 >> 31) as i32);
    if m & 1 != 0 {
        ix0 = carry(ix0, ix1);
        ix1 = ix1.wrapping_add(ix1);
    }
    m >>= 1;
    ix0 = carry(ix0, ix1);
    ix1 = ix1.wrapping_add(ix1);
    let (mut q, mut q1, mut s0, mut s1) = (0i32, 0u32, 0i32, 0u32);
    let mut r = 0x0020_0000i32;
    while r != 0 {
        let t = s0.wrapping_add(r);
        if t <= ix0 {
            s0 = t.wrapping_add(r);
            ix0 = ix0.wrapping_sub(t);
            q = q.wrapping_add(r);
        }
        ix0 = carry(ix0, ix1);
        ix1 = ix1.wrapping_add(ix1);
        r >>= 1;
    }
    let mut r = SIGN;
    while r != 0 {
        let t1 = s1.wrapping_add(r);
        let t = s0;
        if t < ix0 || (t == ix0 && t1 <= ix1) {
            s1 = t1.wrapping_add(r);
            if t1 & SIGN == SIGN && s1 & SIGN == 0 {
                s0 = s0.wrapping_add(1);
            }
            let borrow = (ix1 < t1) as i32;
            ix0 = ix0.wrapping_sub(t);
            ix1 = ix1.wrapping_sub(t1);
            q1 = q1.wrapping_add(r);
            ix0 = ix0.wrapping_sub(borrow);
        }
        ix0 = carry(ix0, ix1);
        ix1 = ix1.wrapping_add(ix1);
        r >>= 1;
    }
    // The retail code compares `one` with itself through `dpcmp` here
    // (`one - tiny` and `one + tiny` folded): `z >= one` holds and
    // `z > one` does not.
    if (ix0 as u32 | ix1) != 0 {
        if q1 == 0xffff_ffff {
            q1 = 0;
            q = q.wrapping_add(1);
        } else {
            q1 = q1.wrapping_add(q1 & 1);
        }
    }
    let mut hi = (q >> 1).wrapping_add(0x3fe0_0000);
    let mut lo = q1 >> 1;
    if q & 1 == 1 {
        lo |= SIGN;
    }
    hi = hi.wrapping_add(m << 20);
    (u64::from(hi as u32) << 32) | u64::from(lo)
}

/// `__ieee754_acosf(x)` at 0x11b8a8, reached through the wrapper `acosf`
/// at 0x11f828.
pub fn acosf_v(x: Ps2F32) -> Ps2F32 {
    const PIO2_HI: Ps2F32 = c(0x3fc9_0fda);
    const PIO2_LO: Ps2F32 = c(0x33a2_2168);
    const PS: [u32; 6] = [0x3e2a_aaaa, 0xbea6_b08f, 0x3e4e_0aa8, 0xbd24_1146, 0x3a4f_7f04, 0x3811_ef08];
    const QS: [u32; 5] = [0, 0xc019_d138, 0x4001_572c, 0xbf30_3360, 0x3d9d_c62d];
    let ps = |i: usize| c(PS[i]);
    let qs = |i: usize| c(QS[i]);
    // p = z*(pS0+z*(pS1+...)) and q = one+z*(qS1+...), in retail order.
    let pq = |z: Ps2F32| {
        let mut p = z * ps(5);
        let mut q = z * qs(4);
        p = p + ps(4);
        q = q + qs(3);
        p = z * p;
        q = z * q;
        p = p + ps(3);
        q = q + qs(2);
        p = z * p;
        q = z * q;
        p = p + ps(2);
        q = q + qs(1);
        p = z * p;
        q = z * q;
        p = p + ps(1);
        let q = q + ONE;
        p = z * p;
        p = p + ps(0);
        (z * p, q)
    };
    let hx = x.to_bits() as i32;
    let ix = (hx as u32) & 0x7fff_ffff;
    if ix == 0x3f80_0000 {
        return if hx > 0 { ZERO } else { c(0x4049_0fda) };
    }
    if ix > 0x3f80_0000 {
        let d = x - x;
        return d / d;
    }
    if ix < 0x3f00_0000 {
        if ix <= 0x2300_0000 {
            return PIO2_HI;
        }
        let z = x * x;
        let (p, q) = pq(z);
        let r = p / q;
        let t = PIO2_LO - x * r;
        return PIO2_HI - (x - t);
    }
    if hx < 0 {
        let z = (x + ONE) * HALF;
        let (p, q) = pq(z);
        let s = sqrtf_v(z);
        let r = p / q;
        let w = r * s - PIO2_LO;
        let t = s + w;
        return c(0x4049_0fda) - (t + t);
    }
    let z = (ONE - x) * HALF;
    let s = sqrtf_v(z);
    let df = c(s.to_bits() & 0xffff_f000);
    let n = z - df * df;
    let d = s + df;
    let cc = n / d;
    let (p, q) = pq(z);
    let r = p / q;
    let w = r * s + cc;
    let t = df + w;
    t + t
}

/// `ln2HI[]`, `ln2LO[]`, `halF[]` of `expf`, and its precomputed overflow
/// result.
const EXP_HALF: u32 = 0x0049_7780;
const EXP_LN2HI: u32 = 0x0049_7790;
const EXP_LN2LO: u32 = 0x0049_7798;
const EXP_OVERFLOW: u32 = 0x0049_77b8;

/// `__ieee754_expf(x)` at 0x11beb0, reached through the wrapper `expf` at
/// 0x11f858.
pub fn expf_v(g: &mut dyn Guest, x: Ps2F32) -> Ps2F32 {
    let sx = x.to_bits() as i32;
    let xsb = (sx as u32) >> 31;
    let hx = (sx as u32) & 0x7fff_ffff;
    if sx > 0x42b2_d4fc {
        return rdf(g, EXP_OVERFLOW);
    }
    if sx < 0 && hx > 0x42ae_ac50 {
        return ZERO;
    }
    let (k, x, hi, lo) = if hx > 0x3eb1_7218 {
        let (k, hi, lo) = if hx < 0x3f85_1592 {
            let hi = x - rdf(g, EXP_LN2HI + 4 * xsb);
            let lo = rdf(g, EXP_LN2LO + 4 * xsb);
            (1 - xsb as i32 - xsb as i32, hi, lo)
        } else {
            let half = rdf(g, EXP_HALF + 4 * xsb);
            let (lhi, llo) = (rdf(g, EXP_LN2HI), rdf(g, EXP_LN2LO));
            let k = (x * c(0x3fb8_aa3b) + half).to_i32();
            let t = Ps2F32::from_i32(k);
            let a = t * lhi;
            let lo = t * llo;
            (k, x - a, lo)
        };
        (k, hi - lo, hi, lo)
    } else {
        if hx < 0x3180_0000 && ONE.ps2_lt(x + HUGE) {
            return x + ONE;
        }
        (0, x, ZERO, ZERO)
    };
    let t = x * x;
    let mut p = t * c(0x3331_bb4b);
    p = p + c(0xb5dd_ea0e);
    p = t * p;
    p = p + c(0x388a_b354);
    p = t * p;
    p = p + c(0xbb36_0b60);
    p = t * p;
    p = p + c(0x3e2a_aaaa);
    p = t * p;
    let cc = x - p;
    let two = c(0x4000_0000);
    if k == 0 {
        let n = x * cc;
        let d = cc - two;
        return ONE - (n / d - x);
    }
    let n = x * cc;
    let d = two - cc;
    let y = ONE - ((lo - n / d) - hi);
    if k >= -125 {
        c(y.to_bits().wrapping_add((k << 23) as u32))
    } else {
        let y = c(y.to_bits().wrapping_add(((k + 100) << 23) as u32));
        y * c(0x0d7f_ffff)
    }
}

pub fn sqrt(g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    (sqrt_v(g, i.first().copied().unwrap_or(0)), ZERO)
}

pub fn acosf(_g: &mut dyn Guest, _i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    ret(acosf_v(farg(f, 0)))
}

pub fn expf(g: &mut dyn Guest, _i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    ret(expf_v(g, farg(f, 0)))
}

/// `T[]` of `__kernel_tanf`.
const TAN_T: u32 = 0x0049_7db0;

/// `__kernel_tanf(x, y, iy)` at 0x11e888.
fn kernel_tanf(g: &mut dyn Guest, mut x: Ps2F32, mut y: Ps2F32, iy: i32) -> Ps2F32 {
    let hx = x.to_bits() as i32;
    let ix = (hx as u32) & 0x7fff_ffff;
    if ix < 0x3180_0000 && x.to_i32() == 0 {
        if ix | (iy.wrapping_add(1) as u32) == 0 {
            return ONE / fabsf_v(x);
        }
        return if iy == 1 { x } else { c(0xbf80_0000) / x };
    }
    let big = ix >= 0x3f2c_a140;
    if big {
        if hx < 0 {
            x = -x;
            y = -y;
        }
        let z = c(0x3f49_0fda) - x;
        let w = c(0x3322_2167) - y;
        y = ZERO;
        x = z + w;
    }
    let t: [Ps2F32; 13] = core::array::from_fn(|i| rdf(g, TAN_T + 4 * i as u32));
    let z = x * x;
    let w = z * z;
    let s = z * x;
    let mut v = t[10] + w * t[12];
    let mut r = t[9] + w * t[11];
    let t0s = t[0] * s;
    v = t[8] + w * v;
    r = t[7] + w * r;
    v = t[6] + w * v;
    r = t[5] + w * r;
    v = t[4] + w * v;
    r = t[3] + w * r;
    v = t[2] + w * v;
    r = t[1] + w * r;
    let v = z * v;
    let mut r = y + z * (s * (r + v) + y);
    r = r + t0s;
    let w = x + r;
    if big {
        let v = Ps2F32::from_i32(iy);
        let sign = Ps2F32::from_i32(1 - ((hx >> 30) & 2));
        let q = (w * w) / (w + v);
        let e = x - (q - r);
        return sign * (v - (e + e));
    }
    if iy == 1 {
        return w;
    }
    let z = c(w.to_bits() & 0xffff_f000);
    let d = z - x;
    let a = c(0xbf80_0000) / w;
    let v = r - d;
    let t = c(a.to_bits() & 0xffff_f000);
    let tz = t * z;
    let tv = t * v;
    let s = tz + ONE;
    t + a * (s + tv)
}

/// `tanf(x)` at 0x11f798.
pub fn tanf_v(g: &mut dyn Guest, x: Ps2F32) -> Ps2F32 {
    let ix = x.to_bits() & 0x7fff_ffff;
    if ix <= 0x3f49_0fda {
        return kernel_tanf(g, x, ZERO, 1);
    }
    let (n, y) = rem_pio2f(g, x);
    kernel_tanf(g, y[0], y[1], 1 - ((n & 1) << 1))
}

pub fn tanf(g: &mut dyn Guest, _i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    ret(tanf_v(g, farg(f, 0)))
}

/// `bp[]`, `dp_h[]` and `dp_l[]` of `powf`, and its precomputed overflow
/// result.
const POW_BP: u32 = 0x0049_77c0;
const POW_DP_H: u32 = 0x0049_77c8;
const POW_DP_L: u32 = 0x0049_77d0;
const POW_OVERFLOW: u32 = 0x0049_7844;

fn hi20(v: Ps2F32) -> Ps2F32 {
    c(v.to_bits() & 0xffff_f000)
}

/// `__ieee754_powf(x, y)` at 0x11c108, reached through the wrapper `powf`
/// at 0x11f870.
pub fn powf_v(g: &mut dyn Guest, x: Ps2F32, y: Ps2F32) -> Ps2F32 {
    let hx = x.to_bits() as i32;
    let hy = y.to_bits() as i32;
    let ix = (hx as u32 & 0x7fff_ffff) as i32;
    let iy = (hy as u32 & 0x7fff_ffff) as i32;
    if iy <= 0x007f_ffff {
        return ONE;
    }
    let mut yisint = 0;
    if hx < 0 {
        if iy > 0x4b7f_ffff {
            yisint = 2;
        } else if iy > 0x3f7f_ffff {
            let sh = (0x96 - (iy >> 23)) as u32 & 31;
            let j = iy >> sh;
            if j << sh == iy {
                yisint = 2 - (j & 1);
            }
        }
    }
    if iy == 0x3f80_0000 {
        return if hy >= 0 { x } else { ONE / x };
    }
    if hy == 0x4000_0000 {
        return x * x;
    }
    if hy == 0x3f00_0000 && hx >= 0 {
        return sqrtf_v(x);
    }
    let ax = fabsf_v(x);
    if ix <= 0x007f_ffff || ix == 0x3f80_0000 {
        let mut z = ax;
        if hy < 0 {
            z = ONE / z;
        }
        if hx < 0 {
            if (ix - 0x3f80_0000) | yisint == 0 {
                let d = z - z;
                z = d / d;
            } else if yisint == 1 {
                z = -z;
            }
        }
        return z;
    }
    let sgn = ((hx as u32) >> 31) as i32;
    if (sgn - 1) | yisint == 0 {
        let d = x - x;
        return d / d;
    }
    let (t1, t2);
    if iy > 0x4d00_0000 {
        if ix < 0x3f7f_fff8 {
            return if hy < 0 { rdf(g, POW_OVERFLOW) } else { ZERO };
        }
        if ix > 0x3f80_0007 {
            return if hy > 0 { rdf(g, POW_OVERFLOW) } else { ZERO };
        }
        // The retail code takes `x - 1` here, not `ax - 1`.
        let t = x - ONE;
        let q = t * c(0x3e80_0000);
        let tt = t * t;
        let tl = t * c(0x36ec_a56f);
        let u = t * c(0x3fb8_aa00);
        let w = c(0x3eaa_aaaa) - q;
        let w = t * w;
        let w = HALF - w;
        let w = tt * w;
        let wl = w * c(0x3fb8_aa3a);
        let v = tl - wl;
        t1 = hi20(u + v);
        t2 = v - (t1 - u);
    } else {
        let j = ix & 0x007f_ffff;
        let mut n = (ix >> 23) - 0x7f;
        let mut ixn = j | 0x3f80_0000;
        let mut k = 0i32;
        if j > 0x001c_c471 {
            if j > 0x005d_b3d6 {
                n = (ix >> 23) - 0x7e;
                ixn = ixn.wrapping_add(0xff80_0000u32 as i32);
            } else {
                k = 1;
            }
        }
        let ax = c(ixn as u32);
        let bp = rdf(g, POW_BP + 4 * k as u32);
        let d = ax + bp;
        let u = ax - bp;
        let v = ONE / d;
        let s = u * v;
        let s_h = hi20(s);
        let t_h = c(((((ixn >> 1) as u32) | 0x2000_0000) + ((k as u32) << 21) + 0x0004_0000) as u32);
        let t_l = ax - (t_h - bp);
        let s2 = s * s;
        let sht = s_h * t_h;
        let shs = s_h + s;
        let mut r = s2 * c(0x3e53_f142);
        let shtl = s_h * t_l;
        let s_l0 = u - sht;
        let s4 = s2 * s2;
        r = r + c(0x3e6c_3254);
        let s_l0 = s_l0 - shtl;
        r = s2 * r;
        let s_l = v * s_l0;
        r = r + c(0x3e8b_a304);
        let sls = s_l * shs;
        r = s2 * r;
        r = r + c(0x3eaa_aaab);
        r = s2 * r;
        r = r + c(0x3edb_6db7);
        r = s2 * r;
        let s2h = s_h * s_h;
        r = r + c(0x3f19_9999);
        let three = c(0x4040_0000);
        let th0 = s2h + three;
        let r = s4 * r;
        let r = r + sls;
        let t_h = hi20(th0 + r);
        let t_l = r - ((t_h - three) - s2h);
        let slth = s_l * t_h;
        let u = s_h * t_h;
        let v = slth + t_l * s;
        let p_h = hi20(u + v);
        let p_l = v - (p_h - u);
        let dp_h = rdf(g, POW_DP_H + 4 * k as u32);
        let a = p_h * c(0x369d_c39f);
        let dp_l = rdf(g, POW_DP_L + 4 * k as u32);
        let z_h = p_h * c(0x3f76_3800);
        let tn = Ps2F32::from_i32(n);
        let b = p_l * c(0x3f76_384e);
        let z_l = (a + b) + dp_l;
        t1 = hi20(((z_h + z_l) + dp_h) + tn);
        t2 = z_l - (((t1 - tn) - dp_h) - z_h);
    }
    let sn = if (sgn - 1) | (yisint - 1) == 0 { c(0xbf80_0000) } else { ONE };
    let y1 = hi20(y);
    let a = y - y1;
    let b = y * t2;
    let a = a * t1;
    let mut p_h = y1 * t1;
    let p_l = a + b;
    let z = p_l + p_h;
    let j = z.to_bits() as i32;
    let i = j & 0x7fff_ffff;
    if j > 0 {
        if i > 0x4301_0000 || (i == 0x4301_0000 && (z - p_h).ps2_lt(p_l + c(0x3338_aa3b))) {
            return (sn * HUGE) * HUGE;
        }
    } else if i > 0x42fc_0000 || (i == 0x42fc_0000 && p_l.ps2_le(z - p_h)) {
        return (sn * TINY) * TINY;
    }
    let mut n = 0i32;
    let mut zb = j;
    if i > 0x3f00_0000 {
        let k = (i >> 23) - 0x7e;
        n = j.wrapping_add(0x0080_0000 >> (k as u32 & 31));
        let k = ((n as u32 >> 23) & 0xff) as i32 - 0x7f;
        let t = c((n & !(0x007f_ffff >> (k as u32 & 31))) as u32);
        n = ((n & 0x007f_ffff) | 0x0080_0000) >> ((23 - k) as u32 & 31);
        if j < 0 {
            n = n.wrapping_neg();
        }
        p_h = p_h - t;
        zb = (p_l + p_h).to_bits() as i32;
    }
    let t = c(zb as u32 & 0xffff_f000);
    let d = t - p_h;
    let u = t * c(0x3f31_7200);
    let tl = t * c(0x35bf_be8c);
    let d = p_l - d;
    let d = d * c(0x3f31_7217);
    let v = d + tl;
    let z = u + v;
    let tt = z * z;
    let e = z - u;
    let mut p = tt * c(0x3331_bb4b);
    let w = v - e;
    p = p + c(0xb5dd_ea0e);
    let zw = z * w;
    p = tt * p;
    let wz = w + zw;
    p = p + c(0x388a_b354);
    p = tt * p;
    p = p + c(0xbb36_0b60);
    p = tt * p;
    p = p + c(0x3e2a_aaaa);
    p = tt * p;
    let t1 = z - p;
    let num = z * t1;
    let den = t1 - c(0x4000_0000);
    let r = num / den - wz;
    let z = ONE - (r - z);
    let jj = (z.to_bits() as i32).wrapping_add(n << 23);
    let z = if (jj >> 23) > 0 { c(jj as u32) } else { scalbnf_v(z, n) };
    sn * z
}

pub fn powf(g: &mut dyn Guest, _i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    ret(powf_v(g, farg(f, 0), farg(f, 1)))
}

// ---- double cos (fdlibm s_cos.c and helpers) --------------------------------
//
// The double routines run on the soft-double library: every `+ - * <` of the
// C source is a call into fp-bit, ported in `softdouble`, made here in the
// order and with the operand order the retail code uses. Doubles are bit
// patterns; `hi`/`lo` are `GET_HIGH_WORD`/`GET_LOW_WORD`.

mod dbl {
    use super::super::softdouble::{
        dpadd_v as add, dpcmp_v as cmp, dpmul_v as mul, dpsub_v as sub, dptoli_v as toi,
        litodp_v as fromi,
    };
    use crate::guest::Guest;

    const D0: u64 = 0;
    const D_HALF: u64 = 0x3fe0_0000_0000_0000;
    const D_ONE: u64 = 0x3ff0_0000_0000_0000;
    const D_EIGHTH: u64 = 0x3fc0_0000_0000_0000;
    const D_EIGHT: u64 = 0x4020_0000_0000_0000;
    const TWO24: u64 = 0x4170_0000_0000_0000;
    const TWON24: u64 = 0x3e70_0000_0000_0000;
    const TWO54: u64 = 0x4350_0000_0000_0000;
    const TWOM54: u64 = 0x3c90_0000_0000_0000;

    /// `huge` of `s_floor.c`.
    const FLOOR_HUGE: u32 = 0x0049_7df0;
    /// `tiny` and `huge` of `s_scalbn.c`.
    const SCALBN_TINY: u32 = 0x0049_7e18;
    const SCALBN_HUGE: u32 = 0x0049_7e20;
    /// `C1`..`C6` of `k_cos.c`, stored C6 first as the code reads them.
    const KCOS_C: u32 = 0x0049_7c40;
    /// `S6`..`S2` then `S1` of `k_sin.c` (0x497d18..0x497d40, S1 at 0x497d48).
    const KSIN_S: u32 = 0x0049_7d18;
    const KSIN_S1: u32 = 0x0049_7d48;
    /// `pio2_1`.. tables of `e_rem_pio2.c`.
    const REM_TAB: u32 = 0x0049_7700;
    /// `npio2_hw[n-1]` lives at `NPIO2_HW_M4 + 4n`.
    const NPIO2_HW_M4: u32 = 0x0049_762c;
    const IPIO2: u32 = 0x0049_7528;
    /// `init_jk[]` and `PIo2[]` of `k_rem_pio2.c`.
    const INIT_JK: u32 = 0x0049_7c70;
    const PIO2: u32 = 0x0049_7c80;

    fn hi(x: u64) -> i32 {
        (x >> 32) as i32
    }

    fn rd(g: &mut dyn Guest, a: u32) -> u64 {
        g.read_u64(a)
    }

    fn join(h: u32, l: u32) -> u64 {
        (u64::from(h) << 32) | u64::from(l)
    }

    /// `fabs` at 0x11ec80.
    pub fn fabs(x: u64) -> u64 {
        x & 0x7fff_ffff_ffff_ffff
    }

    /// `copysign` at 0x11eb10.
    pub fn copysign(x: u64, y: u64) -> u64 {
        (x & 0x7fff_ffff_ffff_ffff) | (y & 0x8000_0000_0000_0000)
    }

    /// `floor` at 0x11ecb8.
    pub fn floor(g: &mut dyn Guest, x: u64) -> u64 {
        let mut i0 = hi(x);
        let mut i1 = x as u32;
        let j0 = ((i0 >> 20) & 0x7ff) - 0x3ff;
        if j0 < 20 {
            if j0 < 0 {
                let h = rd(g, FLOOR_HUGE);
                if cmp(add(g, h, x), D0) > 0 {
                    if i0 >= 0 {
                        i0 = 0;
                        i1 = 0;
                    } else if (i0 & 0x7fff_ffff) as u32 | i1 != 0 {
                        i0 = 0xbff0_0000u32 as i32;
                        i1 = 0;
                    }
                }
            } else {
                let i = 0x000f_ffff_i32 >> j0;
                if (i0 & i) as u32 | i1 == 0 {
                    return x;
                }
                let h = rd(g, FLOOR_HUGE);
                if cmp(add(g, h, x), D0) > 0 {
                    if i0 < 0 {
                        i0 = i0.wrapping_add(0x0010_0000 >> j0);
                    }
                    i0 &= !i;
                    i1 = 0;
                }
            }
        } else if j0 > 51 {
            if j0 == 0x400 {
                return add(g, x, x);
            }
            return x;
        } else {
            let i = u32::MAX >> (j0 - 20);
            if i1 & i == 0 {
                return x;
            }
            let h = rd(g, FLOOR_HUGE);
            if cmp(add(g, h, x), D0) > 0 {
                if i0 < 0 {
                    if j0 == 20 {
                        i0 = i0.wrapping_add(1);
                    } else {
                        let j = i1.wrapping_add(1u32 << (52 - j0));
                        if j < i1 {
                            i0 = i0.wrapping_add(1);
                        }
                        i1 = j;
                    }
                }
                i1 &= !i;
            }
        }
        join(i0 as u32, i1)
    }

    /// `scalbn` at 0x11ef58.
    pub fn scalbn(g: &mut dyn Guest, mut x: u64, n: i32) -> u64 {
        let mut hx = hi(x);
        let lx = x as u32;
        let mut k = (hx & 0x7ff0_0000) >> 20;
        if k == 0 {
            if (hx & 0x7fff_ffff) as u32 | lx == 0 {
                return x;
            }
            x = mul(g, x, TWO54);
            hx = hi(x);
            k = ((hx & 0x7ff0_0000) >> 20) - 54;
            if n < -50000 {
                let t = rd(g, SCALBN_TINY);
                return mul(g, x, t);
            }
        }
        if k == 0x7ff {
            return add(g, x, x);
        }
        k = k.wrapping_add(n);
        let set = |x: u64, k: i32| join((hx as u32 & 0x800f_ffff) | ((k as u32) << 20), x as u32);
        if k > 0x7fe {
            let h = rd(g, SCALBN_HUGE);
            let s = copysign(h, x);
            return mul(g, s, h);
        }
        if k > 0 {
            return set(x, k);
        }
        if k <= -54 {
            let c = if n > 50000 { rd(g, SCALBN_HUGE) } else { rd(g, SCALBN_TINY) };
            let s = copysign(c, x);
            return mul(g, s, c);
        }
        let x = set(x, k + 54);
        mul(g, x, TWOM54)
    }

    /// `__kernel_cos(x, y)` at 0x11cd68.
    fn kernel_cos(g: &mut dyn Guest, x: u64, y: u64) -> u64 {
        let ix = hi(x) & 0x7fff_ffff;
        if ix < 0x3e40_0000 && toi(x) == 0 {
            return D_ONE;
        }
        let z = mul(g, x, x);
        let c6 = rd(g, KCOS_C);
        let mut r = mul(g, z, c6);
        for k in 1..6 {
            let ck = rd(g, KCOS_C + 8 * k);
            r = add(g, r, ck);
            r = mul(g, z, r);
        }
        if ix < 0x3fd3_3333 {
            let a = mul(g, z, D_HALF);
            let b = mul(g, z, r);
            let c = mul(g, x, y);
            let d = sub(g, b, c);
            let e = sub(g, a, d);
            sub(g, D_ONE, e)
        } else {
            let qx = if ix > 0x3fe9_0000 {
                0x3fd2_0000_0000_0000
            } else {
                join((ix - 0x0020_0000) as u32, 0)
            };
            let h = mul(g, z, D_HALF);
            let hz = sub(g, h, qx);
            let a = sub(g, D_ONE, qx);
            let b = mul(g, z, r);
            let c = mul(g, x, y);
            let d = sub(g, b, c);
            let e = sub(g, hz, d);
            sub(g, a, e)
        }
    }

    /// `__kernel_sin(x, y, iy)` at 0x11db90.
    fn kernel_sin(g: &mut dyn Guest, x: u64, y: u64, iy: i32) -> u64 {
        let ix = hi(x) & 0x7fff_ffff;
        if ix < 0x3e40_0000 && toi(x) == 0 {
            return x;
        }
        let z = mul(g, x, x);
        let v = mul(g, z, x);
        let s6 = rd(g, KSIN_S);
        let mut r = mul(g, z, s6);
        for k in 1..5 {
            let sk = rd(g, KSIN_S + 8 * k);
            r = add(g, r, sk);
            if k < 4 {
                r = mul(g, z, r);
            }
        }
        let s1 = rd(g, KSIN_S1);
        if iy == 0 {
            let a = mul(g, z, r);
            let b = add(g, a, s1);
            let c = mul(g, v, b);
            add(g, x, c)
        } else {
            let a = mul(g, y, D_HALF);
            let b = mul(g, v, r);
            let c = sub(g, a, b);
            let d = mul(g, z, c);
            let e = sub(g, d, y);
            let f = mul(g, v, s1);
            let h = sub(g, e, f);
            sub(g, x, h)
        }
    }

    /// `__kernel_rem_pio2(x, y, e0, nx, prec = 2, ipio2)` at 0x11d040.
    fn kernel_rem_pio2(g: &mut dyn Guest, x: &[u64], e0: i32, nx: i32) -> (i32, [u64; 2]) {
        const PREC: u32 = 2;
        let jk = g.read_u32(INIT_JK + 4 * PREC) as i32;
        let jp = jk;
        let jx = nx - 1;
        let jv = ((e0 - 3) / 24).max(0);
        let mut q0 = e0 - 24 * (jv + 1);
        let ipio2 = |g: &mut dyn Guest, i: i32| g.read_u32(IPIO2.wrapping_add((4 * i) as u32)) as i32;

        let mut f = [0u64; 20];
        let mut q = [0u64; 20];
        let mut fq = [0u64; 20];
        let mut iq = [0i32; 20];

        let m = jx + jk;
        let mut j = jv - jx;
        for i in 0..=m {
            f[i as usize] = if j < 0 { 0 } else { fromi(ipio2(g, j)) };
            j += 1;
        }
        for i in 0..=jk {
            let mut fw = D0;
            for j in 0..=jx {
                let p = mul(g, x[j as usize], f[(jx + i - j) as usize]);
                fw = add(g, fw, p);
            }
            q[i as usize] = fw;
        }

        let mut jz = jk;
        let (mut z, mut n, ih);
        loop {
            // distill q[] into iq[] reversingly
            z = q[jz as usize];
            let mut i = 0usize;
            let mut j = jz;
            while j > 0 {
                let t = mul(g, z, TWON24);
                let fw = fromi(toi(t));
                let t = mul(g, fw, TWO24);
                iq[i] = toi(sub(g, z, t));
                z = add(g, q[(j - 1) as usize], fw);
                i += 1;
                j -= 1;
            }
            z = scalbn(g, z, q0);
            let t = mul(g, z, D_EIGHTH);
            let t = floor(g, t);
            let t = mul(g, t, D_EIGHT);
            z = sub(g, z, t);
            n = toi(z);
            let t = fromi(n);
            z = sub(g, z, t);
            let mut h = 0;
            let last = (jz - 1) as usize;
            if q0 > 0 {
                let i = iq[last] >> (24 - q0);
                n = n.wrapping_add(i);
                iq[last] = iq[last].wrapping_sub(i << (24 - q0));
                h = iq[last] >> (23 - q0);
            } else if q0 == 0 {
                h = iq[last] >> 23;
            } else if cmp(z, D_HALF) >= 0 {
                h = 2;
            }
            if h > 0 {
                n = n.wrapping_add(1);
                let mut carry = 0;
                for v in iq.iter_mut().take(jz as usize) {
                    let j = *v;
                    if carry == 0 {
                        if j != 0 {
                            carry = 1;
                            *v = 0x0100_0000 - j;
                        }
                    } else {
                        *v = 0x00ff_ffff - j;
                    }
                }
                if q0 == 1 {
                    iq[last] &= 0x007f_ffff;
                } else if q0 == 2 {
                    iq[last] &= 0x003f_ffff;
                }
                if h == 2 {
                    z = sub(g, D_ONE, z);
                    if carry != 0 {
                        let t = scalbn(g, D_ONE, q0);
                        z = sub(g, z, t);
                    }
                }
            }
            // check if recomputation is needed
            if cmp(z, D0) == 0 {
                let mut j = 0;
                let mut i = jz - 1;
                while i >= jk {
                    j |= iq[i as usize];
                    i -= 1;
                }
                if j == 0 {
                    let mut k = 1;
                    while iq[(jk - k) as usize] == 0 {
                        k += 1;
                    }
                    for i in jz + 1..=jz + k {
                        f[(jx + i) as usize] = fromi(ipio2(g, jv + i));
                        let mut fw = D0;
                        for j in 0..=jx {
                            let p = mul(g, x[j as usize], f[(jx + i - j) as usize]);
                            fw = add(g, fw, p);
                        }
                        q[i as usize] = fw;
                    }
                    jz += k;
                    continue;
                }
            }
            ih = h;
            break;
        }

        // chop off zero terms
        if cmp(z, D0) == 0 {
            jz -= 1;
            q0 -= 24;
            while iq[jz as usize] == 0 {
                jz -= 1;
                q0 -= 24;
            }
        } else {
            z = scalbn(g, z, -q0);
            if cmp(z, TWO24) >= 0 {
                q0 += 24;
                let t = mul(g, z, TWON24);
                let fw = fromi(toi(t));
                let t = mul(g, fw, TWO24);
                iq[jz as usize] = toi(sub(g, z, t));
                jz += 1;
                iq[jz as usize] = toi(fw);
            } else {
                iq[jz as usize] = toi(z);
            }
        }

        // convert integer "bit" chunk to floating-point value
        let mut fw = scalbn(g, D_ONE, q0);
        let mut i = jz;
        while i >= 0 {
            let t = fromi(iq[i as usize]);
            q[i as usize] = mul(g, fw, t);
            fw = mul(g, fw, TWON24);
            i -= 1;
        }

        // compute PIo2[0,...,jp]*q[jz,...,0]
        let mut i = jz;
        while i >= 0 {
            let mut fw = D0;
            let mut k = 0;
            while k <= jp && k <= jz - i {
                let p = rd(g, PIO2 + 8 * k as u32);
                let t = mul(g, p, q[(i + k) as usize]);
                fw = add(g, fw, t);
                k += 1;
            }
            fq[(jz - i) as usize] = fw;
            i -= 1;
        }

        // prec 2
        let mut fw = D0;
        let mut i = jz;
        while i >= 0 {
            fw = add(g, fw, fq[i as usize]);
            i -= 1;
        }
        let y0 = if ih == 0 { fw } else { sub(g, D0, fw) };
        let mut fw = sub(g, fq[0], fw);
        for i in 1..=jz {
            fw = add(g, fw, fq[i as usize]);
        }
        let y1 = if ih == 0 { fw } else { sub(g, D0, fw) };
        (n & 7, [y0, y1])
    }

    /// `__ieee754_rem_pio2(x, y)` at 0x11afd0.
    fn rem_pio2(g: &mut dyn Guest, x: u64) -> (i32, [u64; 2]) {
        let hx = hi(x);
        let ix = hx & 0x7fff_ffff;
        let t = |g: &mut dyn Guest, k: u32| rd(g, REM_TAB + 8 * k);
        if ix <= 0x3fe9_21fb {
            return (0, [x, D0]);
        }
        if ix < 0x4002_d97c {
            // |x| < 3pi/4
            let (op, base, n): (fn(&mut dyn Guest, u64, u64) -> u64, u32, i32) =
                if hx > 0 { (sub, 0, 1) } else { (add, 4, -1) };
            let p1 = t(g, base);
            let mut z = op(g, x, p1);
            let tail = if ix != 0x3ff9_21fb {
                t(g, base + 1)
            } else {
                let p2 = t(g, base + 2);
                z = op(g, z, p2);
                t(g, base + 3)
            };
            let y0 = op(g, z, tail);
            let d = sub(g, z, y0);
            let y1 = op(g, d, tail);
            return (n, [y0, y1]);
        }
        if ix <= 0x4139_21fb {
            // |x| ~<= 2^19*(pi/2), medium size
            let tt = fabs(x);
            let invpio2 = t(g, 8);
            let a = mul(g, tt, invpio2);
            let a = add(g, a, D_HALF);
            let n = toi(a);
            let fn_ = fromi(n);
            let pio2_1 = t(g, 9);
            let a = mul(g, fn_, pio2_1);
            let mut r = sub(g, tt, a);
            let pio2_1t = t(g, 10);
            let mut w = mul(g, fn_, pio2_1t);
            let y0;
            if n < 32 && ix != g.read_u32(NPIO2_HW_M4.wrapping_add((4 * n) as u32)) as i32 {
                y0 = sub(g, r, w);
            } else {
                let j = ix >> 20;
                let mut yy = sub(g, r, w);
                let ex = |v: u64| ((v >> 52) & 0x7ff) as i32;
                if j - ex(yy) > 16 {
                    for (pk, ptk, lim) in [(11u32, 12u32, 49), (13, 14, i32::MAX)] {
                        let tr = r;
                        let p = t(g, pk);
                        w = mul(g, fn_, p);
                        r = sub(g, tr, w);
                        let pt = t(g, ptk);
                        let a = mul(g, fn_, pt);
                        let b = sub(g, tr, r);
                        let b = sub(g, b, w);
                        w = sub(g, a, b);
                        yy = sub(g, r, w);
                        if j - ex(yy) <= lim {
                            break;
                        }
                    }
                }
                y0 = yy;
            }
            let d = sub(g, r, y0);
            let y1 = sub(g, d, w);
            if hx < 0 {
                let a = sub(g, D0, y0);
                let b = sub(g, D0, y1);
                return (n.wrapping_neg(), [a, b]);
            }
            return (n, [y0, y1]);
        }
        if ix >= 0x7ff0_0000 {
            let v = sub(g, x, x);
            return (0, [v, v]);
        }
        // all other (large) arguments
        let e0 = (ix >> 20) - 1046;
        let mut z = join((ix - (e0 << 20)) as u32, x as u32);
        let mut tx = [0u64; 3];
        for v in tx.iter_mut().take(2) {
            *v = fromi(toi(z));
            let d = sub(g, z, *v);
            z = mul(g, d, TWO24);
        }
        tx[2] = z;
        let mut nx = 3;
        while cmp(tx[nx - 1], D0) == 0 {
            nx -= 1;
        }
        let (n, y) = kernel_rem_pio2(g, &tx, e0, nx as i32);
        if hx < 0 {
            let a = sub(g, D0, y[0]);
            let b = sub(g, D0, y[1]);
            return (n.wrapping_neg(), [a, b]);
        }
        (n, y)
    }

    /// `cos(x)` at 0x11eb58.
    pub fn cos(g: &mut dyn Guest, x: u64) -> u64 {
        let ix = hi(x) & 0x7fff_ffff;
        if ix <= 0x3fe9_21fb {
            return kernel_cos(g, x, D0);
        }
        if ix >= 0x7ff0_0000 {
            return sub(g, x, x);
        }
        let (n, y) = rem_pio2(g, x);
        match n & 3 {
            0 => kernel_cos(g, y[0], y[1]),
            1 => {
                let s = kernel_sin(g, y[0], y[1], 1);
                sub(g, D0, s)
            }
            2 => {
                let c = kernel_cos(g, y[0], y[1]);
                sub(g, D0, c)
            }
            _ => kernel_sin(g, y[0], y[1], 1),
        }
    }
}

pub use dbl::{copysign as copysign_d, fabs as fabs_d, floor as floor_d, scalbn as scalbn_d};

/// `cos(x)` at 0x11eb58 (double, by bit pattern).
pub fn cos_v(g: &mut dyn Guest, x: u64) -> u64 {
    dbl::cos(g, x)
}

pub fn cos(g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    (cos_v(g, i.first().copied().unwrap_or(0)), ZERO)
}

pub fn floor(g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    (floor_d(g, i.first().copied().unwrap_or(0)), ZERO)
}

pub fn scalbn(g: &mut dyn Guest, i: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let n = i.get(1).copied().unwrap_or(0) as i32;
    (scalbn_d(g, i.first().copied().unwrap_or(0), n), ZERO)
}
