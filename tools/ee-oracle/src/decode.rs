//! R5900 instruction decoder.
//!
//! Covers every encoding that occurs inside the game's 5,450 known function
//! ranges (117 distinct encodings), plus what the pure library routines the
//! game calls need (branch-likely, a few more MMI ops, `mfc0 Status`). VU0
//! macro-mode vector ops decode to [`Op::Cop2Vector`]; see
//! `Cpu::cop2_vector` for which of those execute.

/// Decoded operation. Register fields are taken from the raw word by the
/// executor (see [`Fields`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Op {
    // SPECIAL
    Sll,
    Srl,
    Sra,
    Sllv,
    Srlv,
    Srav,
    Jr,
    Jalr,
    Movz,
    Movn,
    Syscall,
    Break,
    Sync,
    Mfhi,
    Mthi,
    Mflo,
    Mtlo,
    Dsllv,
    Dsrlv,
    Dsrav,
    Mult,
    Multu,
    Div,
    Divu,
    Add,
    Addu,
    Sub,
    Subu,
    And,
    Or,
    Xor,
    Nor,
    Slt,
    Sltu,
    Daddu,
    Dsubu,
    Dsll,
    Dsrl,
    Dsra,
    Dsll32,
    Dsrl32,
    Dsra32,
    // REGIMM
    Bltz,
    Bgez,
    Bltzl,
    Bgezl,
    // Main opcodes
    J,
    Jal,
    Beq,
    Bne,
    Blez,
    Bgtz,
    // Branch-likely forms (library code only; MWCC never emits them)
    Beql,
    Bnel,
    Blezl,
    Bgtzl,
    Addi,
    Addiu,
    Slti,
    Sltiu,
    Andi,
    Ori,
    Xori,
    Lui,
    Daddiu,
    Lq,
    Sq,
    Lb,
    Lh,
    Lw,
    Lbu,
    Lhu,
    Lwu,
    Ld,
    Sb,
    Sh,
    Sw,
    Sd,
    Lwc1,
    Swc1,
    Lqc2,
    Sqc2,
    // MMI
    Mflo1,
    Mfhi1,
    Mult1,
    Multu1,
    Div1,
    Divu1,
    Psubw,
    Psubb,
    Pextlw,
    Pextuw,
    Pand,
    Pxor,
    Por,
    Pnor,
    Pcpyld,
    Pcpyud,
    Pcpyh,
    Prot3w,
    // COP0
    Mfc0,
    Ei,
    Di,
    // COP1
    Mfc1,
    Mtc1,
    Cfc1,
    Ctc1,
    Bc1f,
    Bc1t,
    Bc1fl,
    Bc1tl,
    AddS,
    SubS,
    MulS,
    DivS,
    SqrtS,
    AbsS,
    MovS,
    NegS,
    RsqrtS,
    AddaS,
    SubaS,
    MulaS,
    MaddS,
    MsubS,
    MaddaS,
    MsubaS,
    CvtWS,
    MaxS,
    MinS,
    CF,
    CEq,
    CLt,
    CLe,
    CvtSW,
    // COP2 macro mode transfers
    Qmfc2,
    Qmtc2,
    Cfc2,
    Ctc2,
    /// A VU0 vector instruction (COP2 with the CO bit set): not executed yet.
    Cop2Vector,
}

/// Raw field extraction.
#[derive(Debug, Clone, Copy)]
pub struct Fields(pub u32);

impl Fields {
    #[inline]
    pub fn rs(self) -> usize {
        ((self.0 >> 21) & 31) as usize
    }
    #[inline]
    pub fn rt(self) -> usize {
        ((self.0 >> 16) & 31) as usize
    }
    #[inline]
    pub fn rd(self) -> usize {
        ((self.0 >> 11) & 31) as usize
    }
    #[inline]
    pub fn sa(self) -> u32 {
        (self.0 >> 6) & 31
    }
    /// FPU fs / ft / fd.
    #[inline]
    pub fn fs(self) -> usize {
        self.rd()
    }
    #[inline]
    pub fn ft(self) -> usize {
        self.rt()
    }
    #[inline]
    pub fn fd(self) -> usize {
        self.sa() as usize
    }
    #[inline]
    pub fn imm(self) -> u16 {
        self.0 as u16
    }
    #[inline]
    pub fn simm(self) -> i64 {
        self.0 as u16 as i16 as i64
    }
    #[inline]
    pub fn target(self) -> u32 {
        self.0 & 0x03FF_FFFF
    }
}

pub fn decode(w: u32) -> Option<Op> {
    use Op::*;
    let f = Fields(w);
    let funct = w & 63;
    Some(match w >> 26 {
        0x00 => match funct {
            0x00 => Sll,
            0x02 => Srl,
            0x03 => Sra,
            0x04 => Sllv,
            0x06 => Srlv,
            0x07 => Srav,
            0x08 => Jr,
            0x09 => Jalr,
            0x0a => Movz,
            0x0b => Movn,
            0x0c => Syscall,
            0x0d => Break,
            0x0f => Sync,
            0x10 => Mfhi,
            0x11 => Mthi,
            0x12 => Mflo,
            0x13 => Mtlo,
            0x14 => Dsllv,
            0x16 => Dsrlv,
            0x17 => Dsrav,
            0x18 => Mult,
            0x19 => Multu,
            0x1a => Div,
            0x1b => Divu,
            0x20 => Add,
            0x21 => Addu,
            0x22 => Sub,
            0x23 => Subu,
            0x24 => And,
            0x25 => Or,
            0x26 => Xor,
            0x27 => Nor,
            0x2a => Slt,
            0x2b => Sltu,
            0x2d => Daddu,
            0x2f => Dsubu,
            0x38 => Dsll,
            0x3a => Dsrl,
            0x3b => Dsra,
            0x3c => Dsll32,
            0x3e => Dsrl32,
            0x3f => Dsra32,
            _ => return None,
        },
        0x01 => match f.rt() {
            0x00 => Bltz,
            0x01 => Bgez,
            0x02 => Bltzl,
            0x03 => Bgezl,
            _ => return None,
        },
        0x02 => J,
        0x03 => Jal,
        0x04 => Beq,
        0x05 => Bne,
        0x06 => Blez,
        0x07 => Bgtz,
        0x14 => Beql,
        0x15 => Bnel,
        0x16 => Blezl,
        0x17 => Bgtzl,
        0x08 => Addi,
        0x09 => Addiu,
        0x0a => Slti,
        0x0b => Sltiu,
        0x0c => Andi,
        0x0d => Ori,
        0x0e => Xori,
        0x0f => Lui,
        0x19 => Daddiu,
        0x1c => match funct {
            0x08 if f.sa() == 0x01 => Psubw,
            0x08 if f.sa() == 0x09 => Psubb,
            0x08 if f.sa() == 0x12 => Pextlw,
            0x28 if f.sa() == 0x12 => Pextuw,
            0x09 if f.sa() == 0x0e => Pcpyld,
            0x09 if f.sa() == 0x12 => Pand,
            0x09 if f.sa() == 0x13 => Pxor,
            0x09 if f.sa() == 0x1f => Prot3w,
            0x29 if f.sa() == 0x0e => Pcpyud,
            0x29 if f.sa() == 0x12 => Por,
            0x29 if f.sa() == 0x13 => Pnor,
            0x29 if f.sa() == 0x1b => Pcpyh,
            0x10 => Mfhi1,
            0x12 => Mflo1,
            0x18 => Mult1,
            0x19 => Multu1,
            0x1a => Div1,
            0x1b => Divu1,
            _ => return None,
        },
        0x1e => Lq,
        0x1f => Sq,
        0x20 => Lb,
        0x21 => Lh,
        0x23 => Lw,
        0x24 => Lbu,
        0x25 => Lhu,
        0x27 => Lwu,
        0x28 => Sb,
        0x29 => Sh,
        0x2b => Sw,
        0x31 => Lwc1,
        0x36 => Lqc2,
        0x37 => Ld,
        0x39 => Swc1,
        0x3e => Sqc2,
        0x3f => Sd,
        0x10 => match (f.rs(), funct) {
            (0x00, 0x00) if w & 0x7FF == 0 => Mfc0,
            (0x10, 0x38) => Ei,
            (0x10, 0x39) => Di,
            _ => return None,
        },
        0x11 => match f.rs() {
            0x00 => Mfc1,
            0x02 => Cfc1,
            0x04 => Mtc1,
            0x06 => Ctc1,
            0x08 => match f.rt() & 3 {
                0 => Bc1f,
                1 => Bc1t,
                2 => Bc1fl,
                _ => Bc1tl,
            },
            0x10 => match funct {
                0x00 => AddS,
                0x01 => SubS,
                0x02 => MulS,
                0x03 => DivS,
                0x04 => SqrtS,
                0x05 => AbsS,
                0x06 => MovS,
                0x07 => NegS,
                0x16 => RsqrtS,
                0x18 => AddaS,
                0x19 => SubaS,
                0x1a => MulaS,
                0x1c => MaddS,
                0x1d => MsubS,
                0x1e => MaddaS,
                0x1f => MsubaS,
                0x24 => CvtWS,
                0x28 => MaxS,
                0x29 => MinS,
                0x30 => CF,
                0x32 => CEq,
                0x34 => CLt,
                0x36 => CLe,
                _ => return None,
            },
            0x14 if funct == 0x20 => CvtSW,
            _ => return None,
        },
        0x12 => {
            if (w >> 25) & 1 == 1 {
                Cop2Vector
            } else {
                match f.rs() {
                    0x01 => Qmfc2,
                    0x02 => Cfc2,
                    0x05 => Qmtc2,
                    0x06 => Ctc2,
                    _ => return None,
                }
            }
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_words() {
        assert_eq!(decode(0x0000_0000), Some(Op::Sll)); // nop
        assert_eq!(decode(0x03E0_0008), Some(Op::Jr)); // jr ra
        assert_eq!(decode(0x27BD_FFF0), Some(Op::Addiu)); // addiu sp,sp,-16
        assert_eq!(decode(0x4600_0846 | (1 << 11)), Some(Op::MovS));
        assert_eq!(decode(0x4A00_0028 | (1 << 25)), Some(Op::Cop2Vector));
        assert_eq!(decode(0x4bca_51ff), Some(Op::Cop2Vector)); // from ScissorTriangle
        assert_eq!(decode(0xFC00_0000), Some(Op::Sd));
        assert_eq!(decode(0x5040_0004), Some(Op::Beql)); // library code only
        assert_eq!(decode(0x0462_0006), Some(Op::Bltzl));
        assert_eq!(decode(0x4002_6000), Some(Op::Mfc0)); // mfc0 v0, Status
        assert_eq!(decode(0x7062_1C89), Some(Op::Pand));
        assert_eq!(decode(0xBCD0_0000), None); // cache: not executed
    }
}
