//! newlib string and memory routines (EE-optimised in the retail build:
//! the quadword paths store the same bytes as the byte loops here).

use crate::guest::Guest;
use crate::rt::sx;
use sor_ps2::Ps2F32;

fn a(int: &[u64], i: usize) -> u32 {
    int.get(i).copied().unwrap_or(0) as u32
}

/// `memset(dst, c, n)` at 0x125d58: returns `dst`.
pub fn memset(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let (dst, c, n) = (a(int, 0), a(int, 1) as u8, a(int, 2));
    for i in 0..n {
        g.write_u8(dst.wrapping_add(i), c);
    }
    (int.first().copied().unwrap_or(0), Ps2F32::ZERO)
}

fn copy_str(g: &mut dyn Guest, mut dst: u32, mut src: u32) {
    loop {
        let b = g.read_u8(src);
        g.write_u8(dst, b);
        if b == 0 {
            break;
        }
        src = src.wrapping_add(1);
        dst = dst.wrapping_add(1);
    }
}

/// `strcpy(dst, src)` at 0x127870: returns `dst`.
pub fn strcpy(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    copy_str(g, a(int, 0), a(int, 1));
    (int.first().copied().unwrap_or(0), Ps2F32::ZERO)
}

/// `strcat(dst, src)` at 0x127468 (finds the end, then calls `strcpy`):
/// returns `dst`.
pub fn strcat(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let dst = a(int, 0);
    let mut end = dst;
    while g.read_u8(end) != 0 {
        end = end.wrapping_add(1);
    }
    copy_str(g, end, a(int, 1));
    (sx(dst), Ps2F32::ZERO)
}

/// `strchr(s, c)` at 0x127598: the first `c` (the terminator counts when
/// `c` is 0), or 0.
pub fn strchr(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let (mut s, c) = (a(int, 0), a(int, 1) as u8);
    loop {
        let b = g.read_u8(s);
        if b == c {
            return (sx(s), Ps2F32::ZERO);
        }
        if b == 0 {
            return (0, Ps2F32::ZERO);
        }
        s = s.wrapping_add(1);
    }
}

// ---- added by the C library / maths thread --------------------------------

/// newlib's `_impure_ptr` (the global `struct _reent *`).
const IMPURE_PTR: u32 = 0x0042_2e48;
/// `_ctype_ + 1`, newlib's character class table (`_U` = 1).
const CTYPE_1: u32 = 0x0049_81b1;

/// `rand()` at 0x126fe8: the 64-bit LCG in `_impure_ptr->_new._reent._rand_next`.
pub fn rand(g: &mut dyn Guest, _int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let reent = g.read_u32(IMPURE_PTR);
    let at = reent.wrapping_add(0xa8);
    let next = g
        .read_u64(at)
        .wrapping_mul(0x5851_f42d_4c95_7f2d)
        .wrapping_add(1);
    g.write_u64(at, next);
    (sx(((next >> 32) as u32) & 0x7fff_ffff), Ps2F32::ZERO)
}

/// `tolower` as the retail `strcasecmp` inlines it: the table is indexed by
/// the character as loaded (`lb` in the loop, `lbu` for the result).
fn lower(g: &mut dyn Guest, c: i32) -> i32 {
    if g.read_u8(CTYPE_1.wrapping_add(c as u32)) & 1 != 0 {
        c + 0x20
    } else {
        c
    }
}

/// `strcasecmp(s1, s2)` at 0x127390.
pub fn strcasecmp(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let (mut s1, mut s2) = (a(int, 0), a(int, 1));
    loop {
        let c1 = g.read_u8(s1) as i8 as i32;
        if c1 == 0 {
            break;
        }
        let c2 = g.read_u8(s2) as i8 as i32;
        if lower(g, c1) != lower(g, c2) {
            break;
        }
        s1 = s1.wrapping_add(1);
        s2 = s2.wrapping_add(1);
    }
    let u1 = i32::from(g.read_u8(s1));
    let u2 = i32::from(g.read_u8(s2));
    let r = lower(g, u1).wrapping_sub(lower(g, u2));
    (sx(r as u32), Ps2F32::ZERO)
}
