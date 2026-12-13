//! What `sor-ps2` (and therefore `ee-oracle`) currently predicts for each
//! probe case. This mirrors the probe program instruction by instruction,
//! including the ACC set-up and read-back steps.
//!
//! Ops that `sor-ps2` has no direct function for are composed the same way
//! `ee-oracle` composes them. Registers hold raw bits, so `min`/`max` and
//! the conversions work on raw patterns as the hardware does.

use crate::cases::{Case, Op, Unit};
use sor_ps2::Ps2F32;

fn f(bits: u32) -> Ps2F32 {
    Ps2F32::from_bits(bits)
}

const NZ: Ps2F32 = Ps2F32::NEG_ZERO;
const PZ: Ps2F32 = Ps2F32::ZERO;

/// ACC read-back used by the probe: `madd fd, -0, +0` = ACC + (-0 * +0).
fn readback(acc: Ps2F32) -> u32 {
    NZ.mul_add(PZ, acc).to_bits()
}

/// min/max order on raw register bits: sign-magnitude, -0 below +0.
fn minmax_key(bits: u32) -> i64 {
    let mag = (bits & 0x7FFF_FFFF) as i64;
    if bits & 0x8000_0000 != 0 {
        -mag - 1
    } else {
        mag
    }
}

fn pick_max(a: u32, b: u32) -> u32 {
    if minmax_key(b) < minmax_key(a) {
        a
    } else {
        b
    }
}

fn pick_min(a: u32, b: u32) -> u32 {
    if minmax_key(a) < minmax_key(b) {
        a
    } else {
        b
    }
}

fn ftoi(x: Ps2F32, frac_bits: u32) -> u32 {
    let k = Ps2F32::from_bits((127 + frac_bits) << 23);
    (x * k).to_i32() as u32
}

fn itof(x: u32, frac_bits: u32) -> u32 {
    let k = Ps2F32::from_bits((127 - frac_bits) << 23);
    (Ps2F32::from_i32(x as i32) * k).to_bits()
}

/// Scalar FPU semantics. Returns `(fd, acc)` after the op.
fn fpu_step(op: Op, a: u32, b: u32, acc: Ps2F32, d: u32) -> (u32, Ps2F32) {
    let (x, y) = (f(a), f(b));
    match op {
        Op::Add => ((x + y).to_bits(), acc),
        Op::Sub => ((x - y).to_bits(), acc),
        Op::Mul => ((x * y).to_bits(), acc),
        Op::Div => ((x / y).to_bits(), acc),
        Op::Sqrt => (x.sqrt().to_bits(), acc),
        Op::Rsqrt => (x.rsqrt(y).to_bits(), acc),
        Op::Adda => (d, x + y),
        Op::Suba => (d, x - y),
        Op::Mula => (d, x * y),
        Op::Madd => (x.mul_add(y, acc).to_bits(), acc),
        Op::Msub => (x.mul_sub(y, acc).to_bits(), acc),
        Op::Madda => (d, x.mul_add(y, acc)),
        Op::Msuba => (d, x.mul_sub(y, acc)),
        // Registers hold raw bits; min/max pick an operand and copy its bits.
        Op::Max => (pick_max(a, b), acc),
        Op::Min => (pick_min(a, b), acc),
        Op::CvtWS => (x.to_i32() as u32, acc),
        Op::CvtSW => (Ps2F32::from_i32(a as i32).to_bits(), acc),
        _ => unreachable!(),
    }
}

/// Predicted outputs for a case, in the probe's output order.
pub fn predict(case: &Case) -> Vec<u32> {
    let i = &case.input;
    match case.op.unit() {
        Unit::Fpu => {
            let acc0 = f(i[2]) + NZ;
            let before = readback(acc0);
            let (fd, acc1) = fpu_step(case.op, i[0], i[1], acc0, i[3]);
            vec![fd, readback(acc1), before]
        }
        Unit::Vu0 => {
            let lane = |v: usize, l: usize| i[4 * v + l];
            let acc0: [Ps2F32; 4] = core::array::from_fn(|l| f(lane(2, l)) + NZ);
            let mut fd: [u32; 4] = core::array::from_fn(|l| lane(3, l));
            let mut acc = acc0;
            let a: [Ps2F32; 4] = core::array::from_fn(|l| f(lane(0, l)));
            let b: [Ps2F32; 4] = core::array::from_fn(|l| f(lane(1, l)));
            // OPMULA/OPMSUB lane products: (fs.y*ft.z, fs.z*ft.x, fs.x*ft.y).
            let cross_terms = [(a[1], b[2]), (a[2], b[0]), (a[0], b[1])];
            let cross = cross_terms.map(|(p, q)| p * q);
            for l in 0..4 {
                let (x, y) = (a[l], b[l]);
                match case.op {
                    Op::VAdd => fd[l] = (x + y).to_bits(),
                    Op::VSub => fd[l] = (x - y).to_bits(),
                    Op::VMul => fd[l] = (x * y).to_bits(),
                    Op::VMadd => fd[l] = x.mul_add(y, acc0[l]).to_bits(),
                    Op::VMsub => fd[l] = x.mul_sub(y, acc0[l]).to_bits(),
                    Op::VMax => fd[l] = pick_max(lane(0, l), lane(1, l)),
                    Op::VMini => fd[l] = pick_min(lane(0, l), lane(1, l)),
                    Op::VAdda => acc[l] = x + y,
                    Op::VSuba => acc[l] = x - y,
                    Op::VMula => acc[l] = x * y,
                    Op::VMadda => acc[l] = x.mul_add(y, acc0[l]),
                    Op::VMsuba => acc[l] = x.mul_sub(y, acc0[l]),
                    Op::VOpmula if l < 3 => acc[l] = cross[l],
                    Op::VOpmsub if l < 3 => {
                        fd[l] = cross_terms[l]
                            .0
                            .mul_sub(cross_terms[l].1, acc0[l])
                            .to_bits()
                    }
                    Op::VOpmula | Op::VOpmsub => {}
                    Op::VFtoi0 => fd[l] = ftoi(x, 0),
                    Op::VFtoi4 => fd[l] = ftoi(x, 4),
                    Op::VFtoi12 => fd[l] = ftoi(x, 12),
                    Op::VFtoi15 => fd[l] = ftoi(x, 15),
                    Op::VItof0 => fd[l] = itof(lane(0, l), 0),
                    Op::VItof4 => fd[l] = itof(lane(0, l), 4),
                    Op::VItof12 => fd[l] = itof(lane(0, l), 12),
                    Op::VItof15 => fd[l] = itof(lane(0, l), 15),
                    Op::VDiv => fd[l] = (x / y).to_bits(),
                    Op::VSqrt => fd[l] = y.sqrt().to_bits(),
                    Op::VRsqrt => fd[l] = x.rsqrt(y).to_bits(),
                    _ => unreachable!(),
                }
            }
            let mut out = fd.to_vec();
            out.extend(acc.map(readback));
            out.extend(acc0.map(readback));
            out
        }
    }
}
