//! VU0 macro-mode vector operations (COP2), as used through `lqc2`/`sqc2`
//! and the `vu0.h` helpers in the decomp.
//!
//! Every VU instruction takes a destination mask (`.xyzw`). Lanes outside the
//! mask keep their old value.
//!
//! STATUS: lane arithmetic reuses the EE FPU model from [`crate::float`],
//! which matches real-PS2 FPU results. The VU float units are separate
//! hardware and may differ (multiply rounding, guard bits, the accumulator
//! path for `MADD`/`OPMSUB`); no VU0 hardware data exists yet, so this is
//! unverified. `tools/fpu-probe` can capture it on a real PS2. MAC/status
//! flags are not modelled yet.

use crate::float::Ps2F32;

/// Destination field mask: bit 3 = x, 2 = y, 1 = z, 0 = w (VU encoding order).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Dest(pub u8);

impl Dest {
    pub const X: Dest = Dest(0b1000);
    pub const Y: Dest = Dest(0b0100);
    pub const Z: Dest = Dest(0b0010);
    pub const W: Dest = Dest(0b0001);
    pub const XYZ: Dest = Dest(0b1110);
    pub const XYZW: Dest = Dest(0b1111);

    #[inline]
    fn has(self, lane: usize) -> bool {
        self.0 & (0b1000 >> lane) != 0
    }
}

/// A 128-bit VU register as four PS2 floats in x, y, z, w order.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Vf(pub [Ps2F32; 4]);

impl Vf {
    /// `vf00` is hard-wired to (0, 0, 0, 1).
    pub const VF00: Vf = Vf([Ps2F32::ZERO, Ps2F32::ZERO, Ps2F32::ZERO, Ps2F32::ONE]);

    pub fn from_bits(bits: [u32; 4]) -> Self {
        Vf(bits.map(Ps2F32::from_bits))
    }

    pub fn to_bits(self) -> [u32; 4] {
        self.0.map(Ps2F32::to_bits)
    }

    #[inline]
    fn lanewise(self, old: Vf, dest: Dest, op: impl Fn(usize) -> Ps2F32) -> Vf {
        let mut out = old;
        for i in 0..4 {
            if dest.has(i) {
                out.0[i] = op(i);
            }
        }
        let _ = self;
        out
    }

    /// `VADD.dest fd, fs, ft`; `self` is fs, `old` is fd's previous value.
    pub fn add(self, ft: Vf, old: Vf, dest: Dest) -> Vf {
        self.lanewise(old, dest, |i| self.0[i] + ft.0[i])
    }

    /// `VSUB.dest`.
    pub fn sub(self, ft: Vf, old: Vf, dest: Dest) -> Vf {
        self.lanewise(old, dest, |i| self.0[i] - ft.0[i])
    }

    /// `VMUL.dest`.
    pub fn mul(self, ft: Vf, old: Vf, dest: Dest) -> Vf {
        self.lanewise(old, dest, |i| self.0[i] * ft.0[i])
    }

    /// `VMULbc` broadcast form: every lane times one lane of ft.
    pub fn mul_bc(self, ft: Vf, bc: usize, old: Vf, dest: Dest) -> Vf {
        self.lanewise(old, dest, |i| self.0[i] * ft.0[bc])
    }

    /// `VMADD.dest`: acc + fs * ft.
    pub fn madd(self, ft: Vf, acc: Vf, old: Vf, dest: Dest) -> Vf {
        self.lanewise(old, dest, |i| self.0[i].mul_add(ft.0[i], acc.0[i]))
    }

    /// `VOPMULA.xyz` followed by `VOPMSUB.xyz`: the cross product fs x ft.
    /// w is left unchanged, as the hardware pair only writes xyz.
    pub fn cross(self, ft: Vf, old: Vf) -> Vf {
        let [ax, ay, az, _] = self.0;
        let [bx, by, bz, _] = ft.0;
        // `VOPMULA.xyz ACC, fs, ft` then `VOPMSUB.xyz fd, ft, fs`:
        // ACC = (ay*bz, az*bx, ax*by), fd = ACC - (by*az, bz*ax, bx*ay).
        // Operand order is kept as the hardware sees it (fs first), since the
        // multiplier is not commutative. OPMSUB saturates like MSUB when a
        // product overflows (VU behaviour assumed equal to the FPU's;
        // unverified).
        let acc = [ay * bz, az * bx, ax * by];
        let sub = [(by, az), (bz, ax), (bx, ay)];
        let mut out = old;
        for i in 0..3 {
            out.0[i] = sub[i].0.mul_sub(sub[i].1, acc[i]);
        }
        out
    }
}

/// 4x4 matrix as four column registers, as the decomp's VU0 matrix helpers
/// keep them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Mat4(pub [Vf; 4]);

impl Mat4 {
    /// `m * v` the way VU0 code does it: `MULAx`, `MADDAy`, `MADDAz`, `MADDw`,
    /// accumulating column by column. The order of operations matters for
    /// truncation and is kept explicit.
    pub fn mul_vec(&self, v: Vf) -> Vf {
        let [c0, c1, c2, c3] = self.0;
        let mut out = Vf::default();
        for i in 0..4 {
            let mut acc = c0.0[i] * v.0[0];
            acc = c1.0[i].mul_add(v.0[1], acc);
            acc = c2.0[i].mul_add(v.0[2], acc);
            acc = c3.0[i].mul_add(v.0[3], acc);
            out.0[i] = acc;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f32, y: f32, z: f32, w: f32) -> Vf {
        Vf([x, y, z, w].map(Ps2F32::from_f32_bits))
    }

    #[test]
    fn dest_mask_preserves_lanes() {
        let a = v(1.0, 2.0, 3.0, 4.0);
        let b = v(10.0, 20.0, 30.0, 40.0);
        let old = v(-1.0, -1.0, -1.0, -1.0);
        let r = a.add(b, old, Dest::XYZ);
        assert_eq!(r, v(11.0, 22.0, 33.0, -1.0));
        let r = a.add(b, old, Dest::W);
        assert_eq!(r, v(-1.0, -1.0, -1.0, 44.0));
    }

    #[test]
    fn cross_product() {
        let x = v(1.0, 0.0, 0.0, 9.0);
        let y = v(0.0, 1.0, 0.0, 9.0);
        let r = x.cross(y, v(0.0, 0.0, 0.0, 7.0));
        assert_eq!(r, v(0.0, 0.0, 1.0, 7.0));
    }

    #[test]
    fn identity_matrix() {
        let id = Mat4([
            v(1.0, 0.0, 0.0, 0.0),
            v(0.0, 1.0, 0.0, 0.0),
            v(0.0, 0.0, 1.0, 0.0),
            v(0.0, 0.0, 0.0, 1.0),
        ]);
        let p = v(3.0, -4.5, 8.25, 1.0);
        assert_eq!(id.mul_vec(p), p);
    }
}
