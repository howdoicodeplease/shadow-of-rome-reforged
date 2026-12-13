//! A tiny R5900 assembler: just the instructions the probe program needs,
//! with forward labels for branches. Every branch is emitted with an
//! explicit `nop` in its delay slot, so there are no delay-slot surprises.

/// General-purpose register numbers used by the probe.
pub mod r {
    pub const ZERO: u32 = 0;
    pub const AT: u32 = 1;
    pub const V0: u32 = 2;
    pub const A0: u32 = 4;
    pub const T0: u32 = 8;
    pub const T1: u32 = 9;
    pub const T2: u32 = 10;
    pub const T3: u32 = 11;
    pub const T4: u32 = 12;
    pub const T5: u32 = 13;
    pub const T6: u32 = 14;
    pub const T7: u32 = 15;
    pub const S0: u32 = 16;
    pub const S1: u32 = 17;
    pub const S2: u32 = 18;
    pub const S3: u32 = 19;
    pub const S4: u32 = 20;
    pub const S5: u32 = 21;
    pub const T9: u32 = 25;
    pub const RA: u32 = 31;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Label(usize);

#[derive(Default)]
pub struct Asm {
    pub words: Vec<u32>,
    labels: Vec<Option<usize>>,
    fixups: Vec<(usize, Label)>,
    jumps: Vec<(usize, Label)>,
    /// Load address of the first word (needed for `jal`).
    pub origin: u32,
}

const COP1_S: u32 = (0x11 << 26) | (0x10 << 21);
const COP2_CO: u32 = (0x12 << 26) | (1 << 25);

/// VU field index (x = 0 ... w = 3) as used by VDIV/VSQRT/VRSQRT.
pub type Field = u32;

impl Asm {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn at(origin: u32) -> Self {
        Asm {
            origin,
            ..Self::default()
        }
    }

    /// Current position in instructions.
    pub fn pos(&self) -> usize {
        self.words.len()
    }

    pub fn label(&mut self) -> Label {
        self.labels.push(None);
        Label(self.labels.len() - 1)
    }

    pub fn bind(&mut self, l: Label) {
        assert!(self.labels[l.0].is_none(), "label bound twice");
        self.labels[l.0] = Some(self.words.len());
    }

    pub fn emit(&mut self, w: u32) {
        self.words.push(w);
    }

    /// Resolve branch offsets. Panics on an unbound label.
    pub fn finish(mut self) -> Vec<u32> {
        for &(at, l) in &self.fixups {
            let target = self.labels[l.0].expect("unbound label") as i64;
            let off = target - (at as i64 + 1);
            assert!((-32768..=32767).contains(&off), "branch out of range");
            self.words[at] |= off as u16 as u32;
        }
        self.fixups.clear();
        for &(at, l) in &self.jumps {
            let target = self.origin + 4 * self.labels[l.0].expect("unbound label") as u32;
            assert_eq!(target >> 28, self.origin >> 28, "jal out of range");
            self.words[at] |= (target >> 2) & 0x03FF_FFFF;
        }
        self.words
    }

    fn i_type(&mut self, op: u32, rs: u32, rt: u32, imm: u16) {
        self.emit((op << 26) | (rs << 21) | (rt << 16) | imm as u32);
    }

    fn r_type(&mut self, rs: u32, rt: u32, rd: u32, sa: u32, funct: u32) {
        self.emit((rs << 21) | (rt << 16) | (rd << 11) | (sa << 6) | funct);
    }

    // ---- integer ----
    pub fn nop(&mut self) {
        self.emit(0);
    }
    pub fn lui(&mut self, rt: u32, imm: u16) {
        self.i_type(0x0f, 0, rt, imm);
    }
    pub fn ori(&mut self, rt: u32, rs: u32, imm: u16) {
        self.i_type(0x0d, rs, rt, imm);
    }
    pub fn andi(&mut self, rt: u32, rs: u32, imm: u16) {
        self.i_type(0x0c, rs, rt, imm);
    }
    pub fn addiu(&mut self, rt: u32, rs: u32, imm: i16) {
        self.i_type(0x09, rs, rt, imm as u16);
    }
    pub fn sltiu(&mut self, rt: u32, rs: u32, imm: i16) {
        self.i_type(0x0b, rs, rt, imm as u16);
    }
    /// Load a 32-bit constant (always two instructions).
    pub fn li(&mut self, rt: u32, v: u32) {
        self.lui(rt, (v >> 16) as u16);
        self.ori(rt, rt, v as u16);
    }
    pub fn lw(&mut self, rt: u32, off: i16, base: u32) {
        self.i_type(0x23, base, rt, off as u16);
    }
    pub fn lbu(&mut self, rt: u32, off: i16, base: u32) {
        self.i_type(0x24, base, rt, off as u16);
    }
    pub fn sw(&mut self, rt: u32, off: i16, base: u32) {
        self.i_type(0x2b, base, rt, off as u16);
    }
    pub fn sb(&mut self, rt: u32, off: i16, base: u32) {
        self.i_type(0x28, base, rt, off as u16);
    }
    pub fn addu(&mut self, rd: u32, rs: u32, rt: u32) {
        self.r_type(rs, rt, rd, 0, 0x21);
    }
    pub fn or(&mut self, rd: u32, rs: u32, rt: u32) {
        self.r_type(rs, rt, rd, 0, 0x25);
    }
    pub fn xor(&mut self, rd: u32, rs: u32, rt: u32) {
        self.r_type(rs, rt, rd, 0, 0x26);
    }
    pub fn sll(&mut self, rd: u32, rt: u32, sa: u32) {
        self.r_type(0, rt, rd, sa, 0x00);
    }
    pub fn srl(&mut self, rd: u32, rt: u32, sa: u32) {
        self.r_type(0, rt, rd, sa, 0x02);
    }
    pub fn sync(&mut self) {
        self.emit(0x0000_000f);
    }
    /// `beq rs, rt, l` followed by a `nop` delay slot.
    pub fn beq(&mut self, rs: u32, rt: u32, l: Label) {
        self.fixups.push((self.pos(), l));
        self.i_type(0x04, rs, rt, 0);
        self.nop();
    }
    /// `bne rs, rt, l` followed by a `nop` delay slot.
    pub fn bne(&mut self, rs: u32, rt: u32, l: Label) {
        self.fixups.push((self.pos(), l));
        self.i_type(0x05, rs, rt, 0);
        self.nop();
    }
    /// `jal l` followed by a `nop` delay slot.
    pub fn jal(&mut self, l: Label) {
        self.jumps.push((self.pos(), l));
        self.emit(0x03 << 26);
        self.nop();
    }
    /// `jr rs` followed by a `nop` delay slot.
    pub fn jr(&mut self, rs: u32) {
        self.r_type(rs, 0, 0, 0, 0x08);
        self.nop();
    }
    /// Unconditional branch (`beq $0, $0`).
    pub fn b(&mut self, l: Label) {
        self.beq(r::ZERO, r::ZERO, l);
    }

    // ---- COP1 (FPU) ----
    pub fn lwc1(&mut self, ft: u32, off: i16, base: u32) {
        self.i_type(0x31, base, ft, off as u16);
    }
    pub fn swc1(&mut self, ft: u32, off: i16, base: u32) {
        self.i_type(0x39, base, ft, off as u16);
    }
    /// Generic `op.s fd, fs, ft`.
    pub fn fpu(&mut self, funct: u32, fd: u32, fs: u32, ft: u32) {
        self.emit(COP1_S | (ft << 16) | (fs << 11) | (fd << 6) | funct);
    }
    /// `cvt.s.w fd, fs` (fmt W).
    pub fn cvt_s_w(&mut self, fd: u32, fs: u32) {
        self.emit((0x11 << 26) | (0x14 << 21) | (fs << 11) | (fd << 6) | 0x20);
    }

    // ---- COP2 (VU0 macro mode) ----
    pub fn lqc2(&mut self, vt: u32, off: i16, base: u32) {
        self.i_type(0x36, base, vt, off as u16);
    }
    pub fn sqc2(&mut self, vt: u32, off: i16, base: u32) {
        self.i_type(0x3e, base, vt, off as u16);
    }
    /// `cfc2 rt, vi[rd]` (no interlock).
    pub fn cfc2(&mut self, rt: u32, rd: u32) {
        self.emit((0x12 << 26) | (0x02 << 21) | (rt << 16) | (rd << 11));
    }
    /// Upper-table vector op: `funct` < 0x3c, writes fd.
    pub fn vu(&mut self, funct: u32, dest: u32, fd: u32, fs: u32, ft: u32) {
        assert!(funct < 0x3c);
        self.emit(COP2_CO | (dest << 21) | (ft << 16) | (fs << 11) | (fd << 6) | funct);
    }
    /// Special2-table vector op (`op2` = the 7-bit extended opcode).
    pub fn vu2(&mut self, op2: u32, dest: u32, fs: u32, ft: u32) {
        self.emit(
            COP2_CO | (dest << 21) | (ft << 16) | (fs << 11) | ((op2 >> 2) << 6) | 0x3c | (op2 & 3),
        );
    }
    /// `VDIV Q, fs.fsf, ft.ftf` (op2 0x38), `VSQRT Q, ft.ftf` (0x39),
    /// `VRSQRT Q, fs.fsf, ft.ftf` (0x3a).
    pub fn vu_q(&mut self, op2: u32, fs: u32, fsf: Field, ft: u32, ftf: Field) {
        self.vu2(op2, (ftf << 2) | fsf, fs, ft);
    }
    pub fn vwaitq(&mut self) {
        self.vu2(0x3b, 0, 0, 0);
    }
}

/// FPU `funct` codes (fmt S).
pub mod fpu {
    pub const ADD: u32 = 0x00;
    pub const SUB: u32 = 0x01;
    pub const MUL: u32 = 0x02;
    pub const DIV: u32 = 0x03;
    pub const SQRT: u32 = 0x04;
    pub const RSQRT: u32 = 0x16;
    pub const ADDA: u32 = 0x18;
    pub const SUBA: u32 = 0x19;
    pub const MULA: u32 = 0x1a;
    pub const MADD: u32 = 0x1c;
    pub const MSUB: u32 = 0x1d;
    pub const MADDA: u32 = 0x1e;
    pub const MSUBA: u32 = 0x1f;
    pub const CVT_W: u32 = 0x24;
    pub const MAX: u32 = 0x28;
    pub const MIN: u32 = 0x29;
}

/// VU0 macro opcodes.
pub mod vu {
    // Upper table (writes fd).
    pub const ADD: u32 = 0x28;
    pub const MADD: u32 = 0x29;
    pub const MUL: u32 = 0x2a;
    pub const MAX: u32 = 0x2b;
    pub const SUB: u32 = 0x2c;
    pub const MSUB: u32 = 0x2d;
    pub const OPMSUB: u32 = 0x2e;
    pub const MINI: u32 = 0x2f;
    // Special2 table (op2).
    pub const ITOF0: u32 = 0x10;
    pub const FTOI0: u32 = 0x14;
    pub const ADDA: u32 = 0x28;
    pub const MADDA: u32 = 0x29;
    pub const MULA: u32 = 0x2a;
    pub const SUBA: u32 = 0x2c;
    pub const MSUBA: u32 = 0x2d;
    pub const OPMULA: u32 = 0x2e;
    pub const DIV: u32 = 0x38;
    pub const SQRT: u32 = 0x39;
    pub const RSQRT: u32 = 0x3a;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_encodings() {
        let mut a = Asm::new();
        a.fpu(fpu::ADD, 4, 1, 2); // add.s $f4, $f1, $f2
        a.fpu(fpu::MADD, 4, 1, 2); // madd.s $f4, $f1, $f2
        a.vu(vu::ADD, 0xf, 4, 1, 2); // vadd.xyzw vf4, vf1, vf2
        a.vu2(vu::ADDA, 0xf, 1, 2); // vadda.xyzw ACC, vf1, vf2
        a.vu2(vu::OPMULA, 0xe, 1, 2); // vopmula.xyz ACC, vf1, vf2
        a.vwaitq();
        a.vu_q(vu::DIV, 1, 0, 2, 3); // vdiv Q, vf1x, vf2w
        a.lqc2(1, 16, r::S0);
        a.cfc2(r::T0, 22);
        let w = a.finish();
        assert_eq!(w[0], 0x4602_0900);
        assert_eq!(w[1], 0x4602_091c);
        assert_eq!(w[2], 0x4be2_0928);
        assert_eq!(w[3], 0x4be2_0abc);
        assert_eq!(w[4], 0x4bc2_0afe);
        assert_eq!(w[5], 0x4a00_03bf);
        assert_eq!(w[6], 0x4b82_0bbc);
        assert_eq!(w[7], 0xda01_0010);
        assert_eq!(w[8], 0x4848_b000);
    }

    #[test]
    fn branch_fixups() {
        let mut a = Asm::new();
        let top = a.label();
        a.bind(top);
        a.nop();
        a.b(top);
        let w = a.finish();
        // beq $0,$0,-2 (target = pc+4 - 8 = top)
        assert_eq!(w[1], 0x1000_fffe);
    }
}
