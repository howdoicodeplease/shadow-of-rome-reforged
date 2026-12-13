//! `c_rigidbody`: rigid-body physics (`classRIGIDBODY`) and its small
//! linear-algebra helpers.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `RIGIDBODY_box_init(classRIGIDBODY*, float, float, float, float)` at 0x32e900.
///
/// Sets up a solid box of half-extents `x`, `y`, `z` and density `sg`:
/// mass (+0x0) = 8xyz·sg, and the diagonal inertia (+0x10..+0x18) =
/// mass·4/12 times (y²+z², z²+x², x²+y²); +0x1c = 0.
pub fn rigidbody_box_init(g: &mut dyn Guest, rb: u32, sg: Ps2F32, x: Ps2F32, y: Ps2F32, z: Ps2F32) {
    let eight = Ps2F32::from_bits(0x4100_0000);
    let four = Ps2F32::from_bits(0x4080_0000);
    let twelve = Ps2F32::from_bits(0x4140_0000);
    let mass = eight * (sg * (z * (x * y)));
    let yy = y * y;
    let k = (four * mass) / twelve;
    let zz = z * z;
    g.write_f32(rb, mass);
    let xx = x * x;
    g.write_f32(rb.wrapping_add(16), k * (yy + zz));
    g.write_f32(rb.wrapping_add(20), k * (zz + xx));
    g.write_f32(rb.wrapping_add(24), k * (xx + yy));
    g.write_u32(rb.wrapping_add(28), 0);
}

pub fn rigidbody_box_init_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    rigidbody_box_init(g, i[0] as u32, f[0], f[1], f[2], f[3]);
    (0, Ps2F32::ZERO)
}

/// `calc_mass_matrix(float (*)[4], float, float*, float*)` at 0x32ddb0.
///
/// Builds the 4x4 effective-mass matrix `1/m·I3 - [r]x · I⁻¹ · [r]x` for a
/// contact at offset `r` on a body of mass `mass` and diagonal inertia
/// `inertia` (fourth row and column zero). Inputs are re-read from memory
/// as the original does; symmetric entries are copied from `out`.
pub fn rigidbody_calc_mass_matrix(g: &mut dyn Guest, out: u32, mass: Ps2F32, inertia: u32, r: u32) {
    let one = Ps2F32::from_bits(0x3f80_0000);
    let i1 = g.read_f32(inertia.wrapping_add(4));
    let i2 = g.read_f32(inertia.wrapping_add(8));
    let i0 = g.read_f32(inertia);
    let inv_m = one / mass;
    let inv2 = one / i2;
    let inv1 = one / i1;
    let rz = g.read_f32(r.wrapping_add(8));
    let inv0 = one / i0;
    let t = inv1 * rz;
    let acc = rz * t;
    let ry = g.read_f32(r.wrapping_add(4));
    let neg_inv2 = -inv2;
    let neg_inv0 = -inv0;
    let t = inv2 * ry;
    let v = inv_m + ry.mul_add(t, acc);
    g.write_f32(out, v);
    let rx = g.read_f32(r);
    let ry = g.read_f32(r.wrapping_add(4));
    let neg_inv1 = -inv1;
    g.write_f32(out.wrapping_add(4), ry * (neg_inv2 * rx));
    let rx = g.read_f32(r);
    let rz = g.read_f32(r.wrapping_add(8));
    g.write_f32(out.wrapping_add(8), rz * (neg_inv1 * rx));
    g.write_u32(out.wrapping_add(12), 0);
    let v = g.read_u32(out.wrapping_add(4)); // lwc1/swc1 copy: bits unchanged
    g.write_u32(out.wrapping_add(16), v);
    let rx = g.read_f32(r);
    let rz = g.read_f32(r.wrapping_add(8));
    let t1 = inv2 * rx;
    let t2 = inv0 * rz;
    let acc = rx * t1;
    let v = inv_m + rz.mul_add(t2, acc);
    g.write_f32(out.wrapping_add(20), v);
    let ry = g.read_f32(r.wrapping_add(4));
    let rz = g.read_f32(r.wrapping_add(8));
    g.write_f32(out.wrapping_add(24), rz * (neg_inv0 * ry));
    g.write_u32(out.wrapping_add(28), 0);
    let v = g.read_u32(out.wrapping_add(8)); // lwc1/swc1 copy: bits unchanged
    g.write_u32(out.wrapping_add(32), v);
    let v = g.read_u32(out.wrapping_add(24)); // lwc1/swc1 copy: bits unchanged
    g.write_u32(out.wrapping_add(36), v);
    let ry = g.read_f32(r.wrapping_add(4));
    let rx = g.read_f32(r);
    let t1 = inv0 * ry;
    let t2 = inv1 * rx;
    let acc = ry * t1;
    let v = inv_m + rx.mul_add(t2, acc);
    g.write_f32(out.wrapping_add(40), v);
    for off in [44u32, 48, 52, 56, 60] {
        g.write_u32(out.wrapping_add(off), 0);
    }
}

pub fn rigidbody_calc_mass_matrix_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    rigidbody_calc_mass_matrix(g, i[0] as u32, f[0], i[1] as u32, i[2] as u32);
    (0, Ps2F32::ZERO)
}

/// `sq` of a quadword; the EE ignores the low 4 address bits.
fn sq(g: &mut dyn Guest, addr: u32, v: u128) {
    g.write_u128(addr & !15, v);
}

/// `lq`: quadword load; the EE ignores the low 4 address bits.
fn lq(g: &mut dyn Guest, addr: u32) -> u128 {
    g.read_u128(addr & !15)
}

/// `classRIGIDBODY::set_posture(float*, float (*)[4])` at 0x32e740.
///
/// Places the body: position (+0x20) and rotation matrix (+0x30) from the
/// arguments, clears the velocity/force vectors (+0x70, +0x90, +0xa0,
/// +0xb0, +0x80), copies the rotation to the previous-rotation matrix
/// (+0xc0) and sets the previous position (+0xf0) to (pos, 1) followed by
/// two zero floats.
pub fn rigidbody_set_posture(g: &mut dyn Guest, rb: u32, pos: u32, rot: u32) {
    let at = |o: u32| rb.wrapping_add(o);
    let v = lq(g, pos);
    sq(g, at(32), v);
    for k in 0..4u32 {
        let v = lq(g, rot.wrapping_add(k * 16));
        sq(g, at(48).wrapping_add(k * 16), v);
    }
    for o in [112u32, 144, 160, 176, 128] {
        sq(g, at(o), 0);
    }
    for k in 0..4u32 {
        let v = lq(g, at(48).wrapping_add(k * 16));
        sq(g, at(192).wrapping_add(k * 16), v);
    }
    // lwc1/swc1 pairs: the bits move unchanged.
    for (src, dst) in [(32u32, 240u32), (36, 244), (40, 248)] {
        let v = g.read_u32(at(src));
        g.write_u32(at(dst), v);
    }
    g.write_u32(at(252), 0x3f80_0000);
    g.write_u32(at(256), 0);
    g.write_u32(at(260), 0);
}

pub fn rigidbody_set_posture_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    rigidbody_set_posture(g, i[0] as u32, i[1] as u32, i[2] as u32);
    (0, Ps2F32::ZERO)
}

/// Address of element `[row][col]` of a `float[][3]` matrix.
fn m3(a: u32, row: i32, col: i32) -> u32 {
    a.wrapping_add((row as u32).wrapping_mul(12))
        .wrapping_add((col as u32).wrapping_mul(4))
}

/// Address of element `i` of a 4-byte array.
fn at4(p: u32, i: i32) -> u32 {
    p.wrapping_add((i as u32).wrapping_mul(4))
}

/// `solve(float (*)[3], float*, int*, float*)` at 0x32d970.
///
/// Solves the 3x3 system `a·x = b` using the LU factors and row
/// permutation `ip` produced by [`rigidbody_lu`]: forward substitution
/// into `x`, then back substitution dividing by the pivots.
pub fn rigidbody_solve(g: &mut dyn Guest, a: u32, b: u32, ip: u32, x: u32) {
    for i in 0..3 {
        let ii = g.read_i32(at4(ip, i));
        // Kept as raw bits: with no subtraction (i == 0) the loaded word is
        // stored back unchanged, denormal patterns included.
        let mut t = g.read_u32(at4(b, ii));
        for j in 0..i {
            let xj = g.read_f32(at4(x, j));
            let aij = g.read_f32(m3(a, ii, j));
            t = (Ps2F32::from_bits(t) - xj * aij).to_bits();
        }
        g.write_u32(at4(x, i), t);
    }
    for i in (0..3).rev() {
        let mut t = g.read_f32(at4(x, i));
        let ii = g.read_i32(at4(ip, i));
        for j in i + 1..3 {
            let xj = g.read_f32(at4(x, j));
            let aij = g.read_f32(m3(a, ii, j));
            t = t - xj * aij;
        }
        let pivot = g.read_f32(m3(a, ii, i));
        g.write_f32(at4(x, i), t / pivot);
    }
}

pub fn rigidbody_solve_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    rigidbody_solve(g, i[0] as u32, i[1] as u32, i[2] as u32, i[3] as u32);
    (0, Ps2F32::ZERO)
}

/// `lu(float (*)[3], int*)` at 0x32db70.
///
/// In-place LU decomposition of a 3x3 matrix with scaled partial pivoting
/// (Crout style, as in "C Algorithms" by Okumura): `ip` receives the row
/// permutation. Returns the determinant, or 0 as soon as a row is all zero
/// or a pivot is 0 (then the partial product).
///
/// The row scale factors live in a 3-entry stack array that the original
/// indexes by the `ip` entries; those are always 0..2 unless `ip` overlaps
/// `a`, in which case the original reads its own stack and the port reads
/// a scale of 0.
pub fn rigidbody_lu(g: &mut dyn Guest, a: u32, ip: u32) -> Ps2F32 {
    let zero = Ps2F32::ZERO;
    let one = Ps2F32::from_bits(0x3f80_0000);
    let mut weight = [zero; 3];
    for i in 0..3 {
        g.write_u32(at4(ip, i), i as u32);
        let mut big = zero;
        for j in 0..3 {
            let mut v = g.read_f32(m3(a, i, j));
            if v.ps2_lt(zero) {
                v = -v;
            }
            if v.ps2_le(big) {
                v = big;
            }
            big = v;
        }
        if zero.ps2_eq(big) {
            return zero;
        }
        weight[i as usize] = one / big;
    }
    let mut det = one;
    for k in 0..3 {
        let mut max = Ps2F32::from_bits(0xbf80_0000); // -1.0
        let mut p = 0;
        for j in k..3 {
            let ii = g.read_i32(at4(ip, j));
            let mut v = g.read_f32(m3(a, ii, k));
            if v.ps2_lt(zero) {
                v = -v;
            }
            let w = usize::try_from(ii)
                .ok()
                .and_then(|n| weight.get(n).copied())
                .unwrap_or(zero);
            let s = w * v;
            if !s.ps2_le(max) {
                max = s;
                p = j;
            }
        }
        let ik = g.read_i32(at4(ip, p));
        if p != k {
            let t = g.read_u32(at4(ip, k));
            det = -det;
            g.write_u32(at4(ip, p), t);
            g.write_u32(at4(ip, k), ik as u32);
        }
        let pivot = g.read_f32(m3(a, ik, k));
        det = det * pivot;
        if zero.ps2_eq(pivot) {
            return det;
        }
        for i in k + 1..3 {
            let ii = g.read_i32(at4(ip, i));
            let q = g.read_f32(m3(a, ii, k)) / pivot;
            g.write_f32(m3(a, ii, k), q);
            for j in k + 1..3 {
                let pj = g.read_f32(m3(a, ik, j));
                let v = g.read_f32(m3(a, ii, j));
                g.write_f32(m3(a, ii, j), v - q * pj);
            }
        }
    }
    det
}

pub fn rigidbody_lu_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = rigidbody_lu(g, i[0] as u32, i[1] as u32);
    (0, r)
}
