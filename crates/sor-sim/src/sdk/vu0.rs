//! libvu0 matrix and vector helpers (VU0 macro mode in the original).
//!
//! Each routine is plain Rust on lane values, written from the retail
//! instructions at the address noted. The order of every multiply and add
//! is the order the VU0 sequence uses (`MULAx`, `MADDAy`, `MADDAz`,
//! `MADDw` and so on), because it decides the PS2 truncation. Quadword
//! loads and stores ignore the low four address bits, as `lq`/`lqc2` do.
//! Lanes that only move are kept as raw bits; arithmetic goes through
//! [`Ps2F32`] (ADR 0003).

use crate::guest::Guest;
use sor_ps2::Ps2F32;

fn a(int: &[u64], i: usize) -> u32 {
    int.get(i).copied().unwrap_or(0) as u32
}

fn fa(f: &[Ps2F32], i: usize) -> Ps2F32 {
    f.get(i).copied().unwrap_or(Ps2F32::ZERO)
}

const VOID: (u64, Ps2F32) = (0, Ps2F32::ZERO);
const ONE: u32 = 0x3f80_0000;
const Z: Ps2F32 = Ps2F32::ZERO;
const I: Ps2F32 = Ps2F32::ONE;

/// A quadword as four raw lanes, x first.
type Raw = [u32; 4];
/// Four lanes as PS2 floats, x first.
type V4 = [Ps2F32; 4];
/// Four quadwords of a matrix, in memory order.
type M4 = [V4; 4];

fn ld(g: &mut dyn Guest, at: u32) -> Raw {
    let v = g.read_u128(at & !15);
    [v as u32, (v >> 32) as u32, (v >> 64) as u32, (v >> 96) as u32]
}

fn st(g: &mut dyn Guest, at: u32, q: Raw) {
    let [x, y, z, w] = q.map(u128::from);
    let v = x | y << 32 | z << 64 | w << 96;
    g.write_u128(at & !15, v);
}

fn f(q: Raw) -> V4 {
    q.map(Ps2F32::from_bits)
}

fn b(v: V4) -> Raw {
    v.map(Ps2F32::to_bits)
}

fn ldf(g: &mut dyn Guest, at: u32) -> V4 {
    f(ld(g, at))
}

fn stf(g: &mut dyn Guest, at: u32, v: V4) {
    st(g, at, b(v));
}

fn ld_raw4(g: &mut dyn Guest, at: u32) -> [Raw; 4] {
    [0u32, 16, 32, 48].map(|o| ld(g, at.wrapping_add(o)))
}

fn st_raw4(g: &mut dyn Guest, at: u32, m: [Raw; 4]) {
    for (j, q) in m.into_iter().enumerate() {
        st(g, at.wrapping_add(16 * j as u32), q);
    }
}

/// `MULAx`, `MADDAy`, `MADDAz`, `MADDw` with the quadwords of `m` as `fs`
/// and the lanes of `v` broadcast: the core of every apply.
fn apply(m: &M4, v: V4) -> V4 {
    // A plain loop: `map` left a call per lane here, in the most used
    // number maths of the game.
    let mut out = [Z; 4];
    for i in 0..4 {
        let acc = m[0][i] * v[0];
        let acc = m[1][i].mul_add(v[1], acc);
        let acc = m[2][i].mul_add(v[2], acc);
        out[i] = m[3][i].mul_add(v[3], acc);
    }
    out
}

/// Each quadword of `src` times `m`, stored in turn to `dst`. A result is
/// written before the next source quadword is read, as in the original
/// loop, so `dst == src` behaves the same.
fn apply_each(g: &mut dyn Guest, m: &M4, dst: u32, src: u32) {
    for j in 0..4u32 {
        let v = ldf(g, src.wrapping_add(16 * j));
        stf(g, dst.wrapping_add(16 * j), apply(m, v));
    }
}

/// `(p.x + p.y) + p.z`, as `VADDy.x` then `VADDz.x`.
fn sum3(p: V4) -> Ps2F32 {
    (p[0] + p[1]) + p[2]
}

/// `sceVu0ApplyMatrix(v0, m, v1)` at 0x103000: v0 = m * v1.
pub fn apply_matrix(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let (v0, m, v1) = (a(int, 0), a(int, 1), a(int, 2));
    let mm = ld_raw4(g, m).map(f);
    let v = ldf(g, v1);
    stf(g, v0, apply(&mm, v));
    VOID
}

/// `sceVu0MulMatrix(m0, m1, m2)` at 0x103030: m0 = m1 * m2, column by
/// column.
pub fn mul_matrix(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let (m0, m1, m2) = (a(int, 0), a(int, 1), a(int, 2));
    let mm = ld_raw4(g, m1).map(f);
    apply_each(g, &mm, m0, m2);
    VOID
}

/// `VOPMULA.xyz ACC, x, y` then `VOPMSUB.xyz fd, y, x`: x cross y. The w
/// lane is `fd.w - fd.w`, which is +0 whatever `fd` held.
fn outer(x: V4, y: V4) -> V4 {
    let acc = [x[1] * y[2], x[2] * y[0], x[0] * y[1]];
    [
        y[1].mul_sub(x[2], acc[0]),
        y[2].mul_sub(x[0], acc[1]),
        y[0].mul_sub(x[1], acc[2]),
        Z,
    ]
}

/// `sceVu0OuterProduct(v0, v1, v2)` at 0x103078: v0 = v1 x v2, w = 0.
pub fn outer_product(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let (x, y) = (ldf(g, a(int, 1)), ldf(g, a(int, 2)));
    stf(g, a(int, 0), outer(x, y));
    VOID
}

/// `sceVu0InnerProduct(v0, v1)` at 0x103098: the xyz dot product in `$f0`.
/// `$v0` keeps the low 64 bits of the VU register the sum was built in.
pub fn inner_product(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let (x, y) = (ldf(g, a(int, 0)), ldf(g, a(int, 1)));
    let p = [x[0] * y[0], x[1] * y[1], x[2] * y[2], Z];
    let d = sum3(p);
    let v0 = u64::from(d.to_bits()) | (u64::from(p[1].to_bits()) << 32);
    (v0, d)
}

/// v.xyz times `1 / (0 + sqrt(x² + y² + z²))`, w = 0.
fn normalize_v(x: V4) -> V4 {
    let len = sum3([x[0] * x[0], x[1] * x[1], x[2] * x[2], Z]).sqrt();
    let q = I / (Z + len);
    [x[0] * q, x[1] * q, x[2] * q, Z]
}

/// `sceVu0Normalize(v0, v1)` at 0x1030c0.
pub fn normalize(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let x = ldf(g, a(int, 1));
    stf(g, a(int, 0), normalize_v(x));
    VOID
}

fn transpose(r: [Raw; 4]) -> [Raw; 4] {
    [0, 1, 2, 3].map(|j| [r[0][j], r[1][j], r[2][j], r[3][j]])
}

/// `sceVu0TransposeMatrix(m0, m1)` at 0x103100.
pub fn transpose_matrix(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = ld_raw4(g, a(int, 1));
    st_raw4(g, a(int, 0), transpose(r));
    VOID
}

/// The inverse of a rotation-plus-translation matrix, as
/// `sceVu0InversMatrix` builds it: the 3x3 part transposed (w lanes
/// cleared), and row 3 = (0 - (Rᵀ t).xyz, t.w).
fn invers(r: [Raw; 4]) -> [Raw; 4] {
    let t = f(r[3]);
    let cleared = [t[0] - t[0], t[1] - t[1], t[2] - t[2]];
    let mut r3 = r[3];
    for i in 0..3 {
        r3[i] = cleared[i].to_bits();
    }
    let tr = transpose([r[0], r[1], r[2], r3]);
    let c = [f(tr[0]), f(tr[1]), f(tr[2])];
    let mut out = r[3];
    for i in 0..3 {
        let acc = c[0][i] * t[0];
        let acc = c[1][i].mul_add(t[1], acc);
        let v = c[2][i].mul_add(t[2], acc);
        out[i] = (cleared[i] - v).to_bits();
    }
    [tr[0], tr[1], tr[2], out]
}

/// `sceVu0InversMatrix(m0, m1)` at 0x103148.
pub fn invers_matrix(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = ld_raw4(g, a(int, 1));
    st_raw4(g, a(int, 0), invers(r));
    VOID
}

/// `sceVu0DivVector(v0, v1, q)` at 0x1031b8: every lane times `1 / q`.
pub fn div_vector(g: &mut dyn Guest, int: &[u64], fl: &[Ps2F32]) -> (u64, Ps2F32) {
    let x = ldf(g, a(int, 1));
    let q = I / fa(fl, 0);
    stf(g, a(int, 0), x.map(|l| l * q));
    VOID
}

/// `v1 * t + v2 * (1 - t)` for one lane, the `VMULAx` / `VMADDx` pair.
fn lerp(x: Ps2F32, y: Ps2F32, t: Ps2F32) -> Ps2F32 {
    let u = (Z + I) - t;
    y.mul_add(u, x * t)
}

/// `sceVu0InterVector(v0, v1, v2, t)` at 0x1031f8: v1 * t + v2 * (1 - t),
/// all four lanes.
pub fn inter_vector(g: &mut dyn Guest, int: &[u64], fl: &[Ps2F32]) -> (u64, Ps2F32) {
    let (x, y) = (ldf(g, a(int, 1)), ldf(g, a(int, 2)));
    let t = fa(fl, 0);
    stf(g, a(int, 0), [0, 1, 2, 3].map(|i| lerp(x[i], y[i], t)));
    VOID
}

fn lanes2(g: &mut dyn Guest, int: &[u64], op: fn(Ps2F32, Ps2F32) -> Ps2F32) -> (u64, Ps2F32) {
    let (x, y) = (ldf(g, a(int, 1)), ldf(g, a(int, 2)));
    stf(g, a(int, 0), [0, 1, 2, 3].map(|i| op(x[i], y[i])));
    VOID
}

/// `sceVu0AddVector(v0, v1, v2)` at 0x103220.
pub fn add_vector(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    lanes2(g, int, |x, y| x + y)
}

/// `sceVu0SubVector(v0, v1, v2)` at 0x103238.
pub fn sub_vector(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    lanes2(g, int, |x, y| x - y)
}

/// `sceVu0MulVector(v0, v1, v2)` at 0x103250.
pub fn mul_vector(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    lanes2(g, int, |x, y| x * y)
}

/// `sceVu0ScaleVector(v0, v1, s)` at 0x103268: all four lanes times `s`.
pub fn scale_vector(g: &mut dyn Guest, int: &[u64], fl: &[Ps2F32]) -> (u64, Ps2F32) {
    let x = ldf(g, a(int, 1));
    let s = fa(fl, 0);
    stf(g, a(int, 0), x.map(|l| l * s));
    VOID
}

/// `sceVu0TransMatrix(m0, m1, tv)` at 0x103280: m1 with tv.xyz added to
/// row 3.
pub fn trans_matrix(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let tv = ldf(g, a(int, 2));
    let mut r = ld_raw4(g, a(int, 1));
    let t = f(r[3]);
    for i in 0..3 {
        r[3][i] = (t[i] + tv[i]).to_bits();
    }
    st_raw4(g, a(int, 0), r);
    VOID
}

/// `VFTOIn`: lane times 2^n (`scale`), then truncated to an integer.
fn ftoi(x: Ps2F32, scale: u32) -> u32 {
    (x * Ps2F32::from_bits(scale)).to_i32() as u32
}
const FTOI0: u32 = ONE; // 1.0
const FTOI4: u32 = 0x4180_0000; // 16.0

/// `sceVu0FTOI0Vector(v0, v1)` at 0x1032f8.
pub fn ftoi0_vector(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let x = ldf(g, a(int, 1));
    st(g, a(int, 0), x.map(|l| ftoi(l, FTOI0)));
    VOID
}

/// Coefficients of the libvu0 sine series at 0x41f610 (x⁹, x⁷, x⁵, x³).
const SIN_COEF: Raw = [0x362e_9c14, 0xb94f_b21f, 0x3c08_873e, 0xbe2a_aaa4];
/// π/2.
const HALF_PI: u32 = 0x3fc9_0fdb;

/// `(sin a, cos a)` as the rotation routines get them from the series at
/// 0x103350: cos is the series sine of `π/2 ∓ a`, summed from the x term
/// up; sin is `±sqrt(1 - cos²)` with the sign of `a`.
fn sin_cos(angle: Ps2F32) -> (Ps2F32, Ps2F32) {
    let half_pi = Ps2F32::from_bits(HALF_PI);
    let neg = angle.ps2_lt(Z);
    let x = if neg { half_pi + angle } else { half_pi - angle };
    let x2 = x * x;
    let k = f(SIN_COEF);
    let t3 = [(k[0] * x) * x2, (k[1] * x) * x2, (k[2] * x) * x2, (k[3] * x) * x2];
    let t5 = [t3[0] * x2, t3[1] * x2, t3[2] * x2];
    let t7 = [t5[0] * x2, t5[1] * x2];
    let t9 = t7[0] * x2;
    let s = (Z + x) + t3[3];
    let s = s + t5[2];
    let s = s + t7[1];
    let s = s + t9;
    let cos = Z + s;
    let q = (I - cos * cos).sqrt();
    let sin = if neg { Z - q } else { Z + q };
    (sin, cos)
}

/// The rotation routines: each quadword of `m1` times the rotation with
/// columns `cols`.
fn rotate(g: &mut dyn Guest, int: &[u64], cols: M4) -> (u64, Ps2F32) {
    apply_each(g, &cols, a(int, 0), a(int, 1));
    VOID
}

/// `sceVu0RotMatrixZ(m0, m1, rz)` at 0x1033c8.
pub fn rot_matrix_z(g: &mut dyn Guest, int: &[u64], fl: &[Ps2F32]) -> (u64, Ps2F32) {
    let (s, c) = sin_cos(fa(fl, 0));
    rotate(g, int, [[Z + c, Z + s, Z, Z], [Z - s, Z + c, Z, Z], [Z, Z, I, Z], [Z, Z, Z, I]])
}

/// `sceVu0RotMatrixX(m0, m1, rx)` at 0x103470.
pub fn rot_matrix_x(g: &mut dyn Guest, int: &[u64], fl: &[Ps2F32]) -> (u64, Ps2F32) {
    let (s, c) = sin_cos(fa(fl, 0));
    let one = Z + I;
    rotate(g, int, [[one, Z, Z, Z], [Z, Z + c, Z + s, Z], [Z, Z - s, Z + c, Z], [Z, Z, Z, one]])
}

/// `sceVu0RotMatrixY(m0, m1, ry)` at 0x103518.
pub fn rot_matrix_y(g: &mut dyn Guest, int: &[u64], fl: &[Ps2F32]) -> (u64, Ps2F32) {
    let (s, c) = sin_cos(fa(fl, 0));
    let one = Z + I;
    rotate(g, int, [[Z + c, Z, Z - s, Z], [Z, one, Z, Z], [Z + s, Z, Z + c, Z], [Z, Z, Z, one]])
}

/// `sceVu0ClampVector(v0, v1, min, max)` at 0x103610.
pub fn clamp_vector(g: &mut dyn Guest, int: &[u64], fl: &[Ps2F32]) -> (u64, Ps2F32) {
    let x = ldf(g, a(int, 1));
    let (lo, hi) = (fa(fl, 0), fa(fl, 1));
    stf(g, a(int, 0), x.map(|l| l.max(lo).min(hi)));
    VOID
}

/// `sceVu0CameraMatrix(m, p, zd, yd)` at 0x103638: the world-to-camera
/// matrix for a camera at `p` looking along `zd` with up `yd`.
pub fn camera_matrix(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let (pv, zv, yv) = (ldf(g, a(int, 1)), ldf(g, a(int, 2)), ldf(g, a(int, 3)));
    let r0 = normalize_v(outer(yv, zv));
    let r2 = normalize_v(zv);
    let r1 = outer(r2, r0);
    let r3 = [Z + pv[0], Z + pv[1], Z + pv[2], I];
    st_raw4(g, a(int, 0), invers([b(r0), b(r1), b(r2), b(r3)]));
    VOID
}

/// `sceVu0ViewScreenMatrix(m, scrz, ax, ay, cx, cy, zmin, zmax, nearz,
/// farz)` at 0x103810. On the EE `farz` comes in the first stack slot
/// (`int[8]`); the translated callers pass it as the ninth float, so that is
/// read first. (Reading only `int[8]` made farz 0, which collapsed every
/// screen-space Z to `zmax` and broke depth testing in the 3D scenes.)
pub fn view_screen_matrix(g: &mut dyn Guest, int: &[u64], fl: &[Ps2F32]) -> (u64, Ps2F32) {
    let [scrz, ax, ay, cx, cy, zmin, zmax, nearz] = [0, 1, 2, 3, 4, 5, 6, 7].map(|i| fa(fl, i));
    let farz = fl
        .get(8)
        .copied()
        .unwrap_or_else(|| Ps2F32::from_bits(a(int, 8)));
    let dz = -zmin + zmax;
    let span = -nearz + farz;
    let zz = ((farz * nearz) * dz) / span;
    let zw = ((-zmax * nearz) + zmin * farz) / span;
    let screen: M4 = [[ax, Z, Z, Z], [Z, ay, Z, Z], [Z, Z, zz, Z], [cx, cy, zw, I]];
    // The unit matrix with the six words the original stores into it
    // (through the exact address, so an unaligned `m` lands as it did),
    // then m = screen * m.
    let m = a(int, 0);
    unit_matrix(g, &[u64::from(m)], &[]);
    for (o, v) in [(0x14, scrz), (0x00, scrz), (0x28, Z), (0x3c, Z), (0x2c, I), (0x38, I)] {
        g.write_f32(m.wrapping_add(o), v);
    }
    apply_each(g, &screen, m, m);
    VOID
}

/// `sceVu0RotTransPers(v0, m, v1, mode)` at 0x103b00: m * v1, divided by
/// w, in 12.4 fixed point; with `mode` non-zero, z and w as plain
/// integers.
pub fn rot_trans_pers(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let mm = ld_raw4(g, a(int, 1)).map(f);
    let r = apply(&mm, ldf(g, a(int, 2)));
    let q = I / r[3];
    let p = [r[0] * q, r[1] * q, r[2] * q, r[3]];
    let mut o = p.map(|l| ftoi(l, FTOI4));
    // `beqz $a3` tests the whole register.
    if int.get(3).copied().unwrap_or(0) != 0 {
        o[2] = ftoi(p[2], FTOI0);
        o[3] = ftoi(p[3], FTOI0);
    }
    st(g, a(int, 0), o);
    VOID
}

/// `sceVu0CopyVectorXYZ(v0, v1)` at 0x103b48: three words through the FPU.
pub fn copy_vector_xyz(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let (v0, v1) = (a(int, 0), a(int, 1));
    for o in [0u32, 4, 8] {
        let w = g.read_u32(v1.wrapping_add(o));
        g.write_u32(v0.wrapping_add(o), w);
    }
    VOID
}

/// `sceVu0InterVectorXYZ(v0, v1, v2, t)` at 0x103b68: xyz as
/// [`inter_vector`], w copied from v1.
pub fn inter_vector_xyz(g: &mut dyn Guest, int: &[u64], fl: &[Ps2F32]) -> (u64, Ps2F32) {
    let mut r = ld(g, a(int, 1));
    let (x, y) = (f(r), ldf(g, a(int, 2)));
    let t = fa(fl, 0);
    for i in 0..3 {
        r[i] = lerp(x[i], y[i], t).to_bits();
    }
    st(g, a(int, 0), r);
    VOID
}

/// `sceVu0ScaleVectorXYZ(v0, v1, s)` at 0x103b98: xyz times `s`, w kept.
pub fn scale_vector_xyz(g: &mut dyn Guest, int: &[u64], fl: &[Ps2F32]) -> (u64, Ps2F32) {
    let mut r = ld(g, a(int, 1));
    let s = fa(fl, 0);
    for l in r.iter_mut().take(3) {
        *l = (Ps2F32::from_bits(*l) * s).to_bits();
    }
    st(g, a(int, 0), r);
    VOID
}

/// `sceVu0UnitMatrix(m)` at 0x103328: rows (1,0,0,0) .. (0,0,0,1).
pub fn unit_matrix(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = a(int, 0) & !15;
    for row in 0..4u32 {
        g.write_u128(m + 16 * row, u128::from(ONE) << (32 * row));
    }
    VOID
}
