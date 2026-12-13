//! `classWATER_SURFACE::move` (0x305530): hand-written assembly that steps
//! the water-surface height field one frame.
//!
//! The surface keeps two copies (selected by the byte at 0x4ea14a) of four
//! float grids, `W` floats per row (`this+0x23c`) and `H` rows
//! (`this+0x238`) plus a border:
//!
//! ```text
//! this+0x244/0x248  A[2]  previous heights   this+0x24c/0x250  B[2]  heights
//! this+0x254/0x258  C[2]  x slopes           this+0x25c/0x260  D[2]  y slopes
//! ```
//!
//! When the surface is frozen (flag bit 28 of the word at 0x4ea170, or
//! `this+0x278` non-zero) the other copy of each grid is copied into the
//! current one with `memcpy`. Otherwise one wave step runs on VU0 for rows
//! 1..=H, four floats at a time, with `k = (this+0x24, 0.25 * this+0x18,
//! -this+0x18)`:
//!
//! ```text
//! ACC  = k.x * A'[p] + k.z * B'[p]
//!      + k.y * (up + down + right + left)        (neighbours in B')
//! A[p] = ACC            B[p] = B'[p] + ACC        (' = other copy)
//! ```
//!
//! and then the slopes: `C[p] = left - right`, `D[p] = up - down` in the new
//! `B`. Rows hold `this+0x234 / 4` quadwords; a count of zero runs the
//! loops 2^32 times, as the original does.

use sor_ps2::Ps2F32;

use super::vu::{each, f, lq, mr32, sq, Acc, Vf, VF0};
use crate::gen::GenPort;
use crate::guest::Guest;

/// Byte selecting the current copy of the grids.
const BUFFER_SELECT: u32 = 0x004e_a14a;
/// Global flags word; bit 28 freezes every water surface.
const FLAGS: u32 = 0x004e_a170;
/// `classWATER_SURFACE` member called first (0x306570).
const PRE_MOVE: u32 = 0x0030_6570;
/// newlib `memcpy`.
pub const MEMCPY: u32 = 0x0012_5ba0;

/// A 32-bit value as the EE holds it in a register.
fn sx(v: u32) -> u64 {
    v as i32 as i64 as u64
}

/// `move__18classWATER_SURFACEFv` (0x305530).
pub fn r#move(g: &mut dyn Guest, this: u32) {
    let sel = u32::from(g.read_u8(BUFFER_SELECT)); // s1
    g.call(PRE_MOVE, &[sx(this)], &[]);
    if g.read_u8(this.wrapping_add(2)) == 0 {
        return;
    }
    if g.read_u32(this.wrapping_add(0x24c)) == 0 {
        return;
    }
    let cur = this.wrapping_add(sel << 2);
    let other = this.wrapping_add((sel ^ 1) << 2);
    let frozen = g.read_u32(FLAGS) & 0x1000_0000 != 0;
    if frozen || g.read_u32(this.wrapping_add(0x278)) != 0 {
        for grid in [0x24cu32, 0x244, 0x254, 0x25c] {
            let dst = g.read_u32(cur.wrapping_add(grid));
            let src = g.read_u32(other.wrapping_add(grid));
            let w = g.read_u32(this.wrapping_add(0x23c));
            let h = g.read_u32(this.wrapping_add(0x240));
            // mult (low 32 bits, sign-extended), then sll by 2.
            let n = h.wrapping_mul(w) << 2;
            let n = n as i32 as i64 as u64;
            g.call(MEMCPY, &[sx(dst), sx(src), n], &[]);
        }
        return;
    }

    let counter = g.read_u32(this.wrapping_add(0x280));
    g.write_u32(this.wrapping_add(0x280), counter.wrapping_add(1));
    let s = g.read_f32(this.wrapping_add(0x18));
    let x = g.read_f32(this.wrapping_add(0x24));
    let quarter = Ps2F32::from_bits(0x3E80_0000);
    let minus_one = Ps2F32::from_bits(0xBF80_0000);
    let k: Vf = [
        x.to_bits(),
        (quarter * s).to_bits(),
        (minus_one * s).to_bits(),
        0,
    ];

    // Wave step.
    let mut row = 1u32; // a3
    while row < g.read_u32(this.wrapping_add(0x238)).wrapping_add(1) {
        let count = g.read_u32(this.wrapping_add(0x234)) >> 2;
        let w = g.read_u32(this.wrapping_add(0x23c));
        let a_cur = g.read_u32(cur.wrapping_add(0x244));
        let b_cur = g.read_u32(cur.wrapping_add(0x24c));
        let a_old = g.read_u32(other.wrapping_add(0x244));
        let b_old = g.read_u32(other.wrapping_add(0x24c));
        let off = row.wrapping_mul(w).wrapping_add(4) << 2;
        let stride = w << 2;
        let mut out_a = a_cur.wrapping_add(off); // t7
        let mut out_b = b_cur.wrapping_add(off); // t2
        let mut mid = b_old.wrapping_add(off); // t3
        let mut prev = a_old.wrapping_add(off); // t5
        let mut up = mid.wrapping_sub(stride); // t1
        let mut down = mid.wrapping_add(stride); // t0
        let mut n = count;
        loop {
            let v1 = lq(g, mid.wrapping_sub(16));
            let v2 = lq(g, mid);
            let v3 = lq(g, mid.wrapping_add(16));
            let v4 = lq(g, up);
            let v5 = lq(g, down);
            let v11 = lq(g, prev);
            let (left, right) = neighbours(v1, v2, v3);
            prev = prev.wrapping_add(16);
            mid = mid.wrapping_add(16);
            up = up.wrapping_add(16);
            down = down.wrapping_add(16);
            n = n.wrapping_sub(1);
            let mut acc: Acc = [0, 1, 2, 3].map(|l| f(v11, l) * f(k, 0)); // vmulax
            acc = [0, 1, 2, 3].map(|l| f(v2, l).mul_add(f(k, 2), acc[l])); // vmaddaz
            for v in [v4, v5, right, left] {
                acc = [0, 1, 2, 3].map(|l| f(v, l).mul_add(f(k, 1), acc[l])); // vmadday
            }
            let v6 = each(|l| f(VF0, l).mul_add(f(VF0, 0), acc[l])); // vmaddx
            let v2n = each(|l| f(v2, l).mul_add(f(VF0, 3), acc[l])); // vmaddw
            sq(g, out_a, v6);
            sq(g, out_b, v2n);
            out_a = out_a.wrapping_add(16);
            out_b = out_b.wrapping_add(16);
            if n == 0 {
                break;
            }
        }
        row = row.wrapping_add(1);
    }

    // Slopes.
    let mut row = 1u32;
    while row < g.read_u32(this.wrapping_add(0x238)).wrapping_add(1) {
        let count = g.read_u32(this.wrapping_add(0x234)) >> 2;
        let w = g.read_u32(this.wrapping_add(0x23c));
        let b = g.read_u32(cur.wrapping_add(0x24c));
        let c = g.read_u32(cur.wrapping_add(0x254));
        let d = g.read_u32(cur.wrapping_add(0x25c));
        let off = row.wrapping_mul(w).wrapping_add(4) << 2;
        let stride = w << 2;
        let mut mid = b.wrapping_add(off); // t4
        let mut up = mid.wrapping_sub(stride); // t3
        let mut down = mid.wrapping_add(stride); // t1
        let mut out_c = c.wrapping_add(off); // t0
        let mut out_d = d.wrapping_add(off); // a2
        let mut n = count;
        loop {
            let v1 = lq(g, mid.wrapping_sub(16));
            let v2 = lq(g, mid);
            let v3 = lq(g, mid.wrapping_add(16));
            let v4 = lq(g, up);
            let v5 = lq(g, down);
            let (left, right) = neighbours(v1, v2, v3);
            mid = mid.wrapping_add(16);
            up = up.wrapping_add(16);
            down = down.wrapping_add(16);
            let dy = each(|l| f(v4, l) - f(v5, l));
            n = n.wrapping_sub(1);
            let dx = each(|l| f(left, l) - f(right, l));
            sq(g, out_c, dx);
            sq(g, out_d, dy);
            out_c = out_c.wrapping_add(16);
            out_d = out_d.wrapping_add(16);
            if n == 0 {
                break;
            }
        }
        row = row.wrapping_add(1);
    }
}

/// The `vmr32` / `vmove` shuffle: for the quadword `mid` between `before`
/// and `after`, each lane's left and right neighbour in the row.
fn neighbours(before: Vf, mid: Vf, after: Vf) -> (Vf, Vf) {
    let mut v6 = mr32(mid); // y2 z2 w2 x2
    let mut v3 = mr32(after); // y3 z3 w3 x3
    let mut v1 = mr32(before);
    v3 = [v6[0], v6[1], v6[2], v3[3]]; // vmove.xyz: y2 z2 w2 x3
    v6 = mr32(v6);
    v1 = mr32(v1);
    v6 = mr32(v6); // w2 x2 y2 z2
    v1 = mr32(v1); // w1 x1 y1 z1
    v1 = [v1[0], v6[1], v6[2], v6[3]]; // vmove.yzw: w1 x2 y2 z2
    (v1, v3)
}

/// `memcpy` (newlib, 0x125ba0; runtime library code, not game code) as the
/// original runs it: 32-byte blocks of
/// two quadwords when both pointers are 16-byte aligned, then doublewords,
/// then bytes. `n` is the 64-bit register value.
pub fn memcpy(g: &mut dyn Guest, dst: u32, src: u32, n: u64) {
    let (mut d, mut s, mut n) = (dst, src, n);
    if n >= 32 && (s | d) & 0xf == 0 {
        loop {
            let v = g.read_u128(s);
            n = n.wrapping_sub(32);
            s = s.wrapping_add(16);
            g.write_u128(d, v);
            d = d.wrapping_add(16);
            let v = g.read_u128(s);
            s = s.wrapping_add(16);
            g.write_u128(d, v);
            d = d.wrapping_add(16);
            if n < 32 {
                break;
            }
        }
        while n >= 8 {
            let v = g.read_u64(s);
            n = n.wrapping_sub(8);
            s = s.wrapping_add(8);
            g.write_u64(d, v);
            d = d.wrapping_add(8);
        }
    }
    while n != 0 {
        let b = g.read_u8(s);
        n = n.wrapping_sub(1);
        s = s.wrapping_add(1);
        g.write_u8(d, b);
        d = d.wrapping_add(1);
    }
}

fn run_memcpy(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    memcpy(g, i[0] as u32, i[1] as u32, i[2]);
    (i[0], Ps2F32::ZERO)
}

fn run_move(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    r#move(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// This module's verified ports.
pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: MEMCPY,
        name: "memcpy",
        run: run_memcpy,
    },
    GenPort {
        addr: 0x305530,
        name: "move__18classWATER_SURFACEFv",
        run: run_move,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_shift_the_row_by_one_float() {
        let (left, right) = neighbours([1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11, 12]);
        assert_eq!(left, [4, 5, 6, 7]);
        assert_eq!(right, [6, 7, 8, 9]);
    }
}
