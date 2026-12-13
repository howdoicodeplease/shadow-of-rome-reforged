//! The decomp's `vu0.h` helpers that the retail game runs as inline
//! assembly, ported as plain Rust on values.
//!
//! The shipped recomp holds no assembly and replays no instructions (ADR
//! 0001, "No assembly"). Each helper here computes what the retail sequence
//! computes, in the same operation order, so results stay bit-exact: the
//! order of the VU0/FPU multiply-adds decides truncation, so it is kept
//! explicit. Quadword loads and stores ignore the low four address bits, as
//! `lqc2`/`sqc2` do.
//!
//! `tools/decomp2rs` calls these instead of translating the helpers' asm.

use crate::rt::Mem;
use sor_ps2::Ps2F32;

/// A quadword as four lanes (x, y, z, w), raw bits.
type Quad = [u32; 4];

fn load(m: &mut Mem<'_>, a: u32) -> Quad {
    let v = m.r_u128(a);
    [0, 1, 2, 3].map(|i| (v >> (32 * i)) as u32)
}

fn store(m: &mut Mem<'_>, a: u32, q: Quad) {
    let v = q
        .iter()
        .enumerate()
        .fold(0u128, |v, (i, &l)| v | ((l as u128) << (32 * i)));
    m.w_u128(a, v);
}

fn f(q: Quad) -> [Ps2F32; 4] {
    q.map(Ps2F32::from_bits)
}

fn bits(v: [Ps2F32; 4]) -> Quad {
    v.map(Ps2F32::to_bits)
}

/// (0, 0, 0, 1): what `vf0` holds.
const UNIT_W: Quad = [0, 0, 0, 0x3F80_0000];

/// `Vu0AddVector(v0, v1, v2)`: v0 = v1 + v2, all four lanes.
pub fn vu0_add_vector(m: &mut Mem<'_>, v0: u32, v1: u32, v2: u32) {
    let (a, b) = (f(load(m, v1)), f(load(m, v2)));
    store(m, v0, bits([0, 1, 2, 3].map(|i| a[i] + b[i])));
}

/// `Vu0SubVector(v0, v1, v2)`: v0 = v1 - v2, all four lanes.
pub fn vu0_sub_vector(m: &mut Mem<'_>, v0: u32, v1: u32, v2: u32) {
    let (a, b) = (f(load(m, v1)), f(load(m, v2)));
    store(m, v0, bits([0, 1, 2, 3].map(|i| a[i] - b[i])));
}

/// `Vu0SubIntVector(d, a, b)`: four 32-bit integer differences.
pub fn vu0_sub_int_vector(m: &mut Mem<'_>, d: u32, a: u32, b: u32) {
    let (x, y) = (load(m, a), load(m, b));
    store(m, d, [0, 1, 2, 3].map(|i| x[i].wrapping_sub(y[i])));
}

/// `Vu0SetUnitRow3(m)`: row 3 of a matrix becomes (0, 0, 0, 1).
pub fn vu0_set_unit_row3(m: &mut Mem<'_>, mat: u32) {
    store(m, mat.wrapping_add(48), UNIT_W);
}

/// `Vu0SetVectorXYZ1(v, x, y, z)`: (x, y, z, 1). The quadword store of
/// (0, 0, 0, 1) goes to the aligned address, the three words to `v` itself.
pub fn vu0_set_vector_xyz1(m: &mut Mem<'_>, v: u32, x: Ps2F32, y: Ps2F32, z: Ps2F32) {
    store(m, v, UNIT_W);
    m.w_u32(v, x.to_bits());
    m.w_u32(v.wrapping_add(4), y.to_bits());
    m.w_u32(v.wrapping_add(8), z.to_bits());
}

/// Sign and zero flags of four results, laid out like the VU0 MAC flag
/// register: sign of x in bit 7 down to w in bit 4, zero of x in bit 3 down
/// to w in bit 0. Overflow and underflow bits are not modelled.
fn sign_zero_flags(r: [Ps2F32; 4]) -> i32 {
    let mut flags = 0;
    for (i, v) in r.iter().enumerate() {
        if v.to_bits() & 0x8000_0000 != 0 {
            flags |= 0x80 >> i;
        }
        if v.is_zero() {
            flags |= 0x08 >> i;
        }
    }
    flags
}

/// The plane test both clip-flag helpers share: per lane,
/// `start - (m0*v.x + m1*v.y + m2*v.z + m3)`, accumulated as the retail
/// sequence does (`vmsuba` x, y, z, then `vmsub` with row 3 times 1).
fn plane_test(m: &mut Mem<'_>, mat: u32, v: u32, negate_w: bool) -> i32 {
    let p = f(load(m, v));
    let rows = [0, 16, 32, 48].map(|o| f(load(m, mat.wrapping_add(o))));
    let r = [0, 1, 2, 3].map(|i| {
        // vf8 = vf0 - vf0 is +0 in every lane; ACC = 0 + w or 0 - w.
        let acc = if negate_w {
            Ps2F32::ZERO - p[3]
        } else {
            Ps2F32::ZERO + p[3]
        };
        let acc = rows[0][i].mul_sub(p[0], acc);
        let acc = rows[1][i].mul_sub(p[1], acc);
        let acc = rows[2][i].mul_sub(p[2], acc);
        rows[3][i].mul_sub(Ps2F32::ONE, acc)
    });
    sign_zero_flags(r)
}

/// `Vu0ViewClipFlag(m, v)`: for each lane, sign and zero flags of
/// `v.w - (m * v)`.
pub fn vu0_view_clip_flag(m: &mut Mem<'_>, mat: u32, v: u32) -> i32 {
    plane_test(m, mat, v, false)
}

/// `Vu0ViewClipFlagNeg(m, v)`: as [`vu0_view_clip_flag`] with `-v.w`.
pub fn vu0_view_clip_flag_neg(m: &mut Mem<'_>, mat: u32, v: u32) -> i32 {
    plane_test(m, mat, v, true)
}

/// Clip judgement of one point: bit 0/1 for x above/below `|w|`, 2/3 for
/// y, 4/5 for z.
fn clip_w(p: [Ps2F32; 4]) -> i32 {
    let lim = p[3].abs();
    let mut flags = 0;
    for (i, &x) in p.iter().take(3).enumerate() {
        if lim.ps2_lt(x) {
            flags |= 1 << (2 * i);
        }
        if x.ps2_lt(-lim) {
            flags |= 2 << (2 * i);
        }
    }
    flags
}

/// `Vu0ClipW2At64(a, b)`: the clip judgements of the points 64 bytes into
/// `a` and `b`, a's in bits 6-11 and b's in bits 0-5.
///
/// The hardware shifts these into the clip flag register over older
/// judgements, so bits 12-23 of the retail result hold whatever earlier
/// clip tests left there. They are 0 here, as in a fresh `ee-oracle` case.
pub fn vu0_clip_w2_at64(m: &mut Mem<'_>, a: u32, b: u32) -> i32 {
    let pa = f(load(m, a.wrapping_add(64)));
    let pb = f(load(m, b.wrapping_add(64)));
    (clip_w(pa) << 6) | clip_w(pb)
}

/// `Vu0ApplyMatrixKeepW(v0, m, v1)`: xyz = m * v1 (with row 3 as the
/// translation), w = v1.w unchanged.
pub fn vu0_apply_matrix_keep_w(m: &mut Mem<'_>, v0: u32, mat: u32, v1: u32) {
    let raw = load(m, v1);
    let p = f(raw);
    let rows = [0, 16, 32, 48].map(|o| f(load(m, mat.wrapping_add(o))));
    let mut out = raw;
    for (i, o) in out.iter_mut().take(3).enumerate() {
        let acc = rows[0][i] * p[0];
        let acc = rows[1][i].mul_add(p[1], acc);
        let acc = rows[2][i].mul_add(p[2], acc);
        *o = rows[3][i].mul_add(Ps2F32::ONE, acc).to_bits();
    }
    store(m, v0, out);
}

fn xyz(m: &mut Mem<'_>, a: u32) -> [Ps2F32; 3] {
    let q = f(load(m, a));
    [q[0], q[1], q[2]]
}

fn xyz_words(m: &mut Mem<'_>, a: u32) -> [Ps2F32; 3] {
    [0, 4, 8].map(|o| m.r_f32(a.wrapping_add(o)))
}

/// `Vu0VectorLength(v)`.
pub fn vu0_vector_length(m: &mut Mem<'_>, v: u32) -> Ps2F32 {
    let p = xyz(m, v);
    crate::calc::vu0_vector_length(p)
}

/// `Vu0Distance(v0, v1)`.
pub fn vu0_distance(m: &mut Mem<'_>, v0: u32, v1: u32) -> Ps2F32 {
    let (a, b) = (xyz(m, v0), xyz(m, v1));
    crate::calc::vu0_distance(a, b)
}

/// `FpuVectorLength(v)`.
pub fn fpu_vector_length(m: &mut Mem<'_>, v: u32) -> Ps2F32 {
    let p = xyz_words(m, v);
    crate::calc::fpu_vector_length(p)
}

/// `FpuDistance(v0, v1)`.
pub fn fpu_distance(m: &mut Mem<'_>, v0: u32, v1: u32) -> Ps2F32 {
    let (a, b) = (xyz_words(m, v0), xyz_words(m, v1));
    crate::calc::fpu_distance(a, b)
}

/// `FpuNormalize(v0, v1)`: v0 = v1 / |v1|, returns |v1|.
pub fn fpu_normalize(m: &mut Mem<'_>, v0: u32, v1: u32) -> Ps2F32 {
    let p = xyz_words(m, v1);
    let (n, len) = crate::calc::fpu_normalize(p);
    for (o, x) in [0, 4, 8].into_iter().zip(n) {
        m.w_f32(v0.wrapping_add(o), x);
    }
    len
}

/// Copies `n` quadwords from `src` to `dst` (`lq`/`sq` pairs, aligned).
fn copy_quads(m: &mut Mem<'_>, dst: u32, src: u32, n: u32) {
    for i in 0..n {
        let v = m.r_u128(src.wrapping_add(16 * i));
        m.w_u128(dst.wrapping_add(16 * i), v);
    }
}

/// `sceVu0CopyVector(v0, v1)` and the `Vu0CopyVector*` variants: one
/// quadword from v1 to v0, bits unchanged.
pub fn vu0_copy_vector(m: &mut Mem<'_>, v0: u32, v1: u32) {
    copy_quads(m, v0, v1, 1);
}

/// `sceVu0CopyMatrix(m0, m1)` and the `Vu0CopyMatrix*` variants: four
/// quadwords from m1 to m0, bits unchanged.
pub fn vu0_copy_matrix(m: &mut Mem<'_>, m0: u32, m1: u32) {
    copy_quads(m, m0, m1, 4);
}

/// `Vu0IntToFloat(x)`: `cvt.s.w`.
pub fn vu0_int_to_float(_m: &mut Mem<'_>, x: i32) -> Ps2F32 {
    Ps2F32::from_i32(x)
}

/// `Vu0FloatToInt(f)`: `cvt.w.s`, truncating and saturating.
pub fn vu0_float_to_int(_m: &mut Mem<'_>, x: Ps2F32) -> i32 {
    x.to_i32()
}

/// `Vu0Min3(v0, v1, v2)`: the smallest of three floats, compared the way
/// `min.s` compares (sign-magnitude, raw bits kept).
pub fn vu0_min3(m: &mut Mem<'_>, v0: u32, v1: u32, v2: u32) -> Ps2F32 {
    let (a, b, c) = (m.r_u32(v0), m.r_u32(v1), m.r_u32(v2));
    Ps2F32::from_bits(crate::rt::fmin_bits(crate::rt::fmin_bits(a, b), c))
}

/// `Vu0Max3(v0, v1, v2)`: the largest of three floats, compared the way
/// `max.s` compares.
pub fn vu0_max3(m: &mut Mem<'_>, v0: u32, v1: u32, v2: u32) -> Ps2F32 {
    let (a, b, c) = (m.r_u32(v0), m.r_u32(v1), m.r_u32(v2));
    Ps2F32::from_bits(crate::rt::fmax_bits(crate::rt::fmax_bits(a, b), c))
}
