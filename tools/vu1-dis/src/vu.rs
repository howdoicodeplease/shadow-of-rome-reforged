//! VU (vector unit) micro-instruction decoder.
//!
//! One micro-instruction is 64 bits: the lower-unit word at the lower address
//! and the upper-unit word after it. The five top bits of the upper word are
//! the I, E, M, D and T flags; when I is set the lower word is a 32-bit float
//! that is loaded into the I register instead of an instruction.

/// Destination mask as text (`xyzw` subset).
pub fn dest(mask: u32) -> String {
    let mut s = String::new();
    for (bit, c) in [(8, 'x'), (4, 'y'), (2, 'z'), (1, 'w')] {
        if mask & bit != 0 {
            s.push(c);
        }
    }
    s
}

const BC: [char; 4] = ['x', 'y', 'z', 'w'];

fn sext(v: u32, bits: u32) -> i32 {
    let shift = 32 - bits;
    ((v << shift) as i32) >> shift
}

/// Decoded fields shared by both units.
#[derive(Clone, Copy)]
struct F(u32);

impl F {
    fn dest(self) -> u32 {
        (self.0 >> 21) & 0xf
    }
    fn ft(self) -> u32 {
        (self.0 >> 16) & 0x1f
    }
    fn fs(self) -> u32 {
        (self.0 >> 11) & 0x1f
    }
    fn fd(self) -> u32 {
        (self.0 >> 6) & 0x1f
    }
    fn bc(self) -> char {
        BC[(self.0 & 3) as usize]
    }
    fn fsf(self) -> char {
        BC[((self.0 >> 21) & 3) as usize]
    }
    fn ftf(self) -> char {
        BC[((self.0 >> 23) & 3) as usize]
    }
    fn imm11(self) -> i32 {
        sext(self.0 & 0x7ff, 11)
    }
}

/// Flags carried in the upper word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Flags {
    pub i: bool,
    pub e: bool,
    pub m: bool,
    pub d: bool,
    pub t: bool,
}

impl Flags {
    pub fn from_upper(u: u32) -> Flags {
        Flags {
            i: u & (1 << 31) != 0,
            e: u & (1 << 30) != 0,
            m: u & (1 << 29) != 0,
            d: u & (1 << 28) != 0,
            t: u & (1 << 27) != 0,
        }
    }
}

/// One decoded upper-unit instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Op {
    /// Mnemonic without the dest suffix, e.g. `MADDAbc` is reported as `MADDAx`.
    pub mnemonic: String,
    /// Full text, e.g. `MULx.xyzw VF01, VF02, VF03x`.
    pub text: String,
}

fn op(mnemonic: impl Into<String>, text: String) -> Op {
    Op {
        mnemonic: mnemonic.into(),
        text,
    }
}

fn vf(n: u32) -> String {
    format!("VF{n:02}")
}

fn vi(n: u32) -> String {
    format!("VI{:02}", n & 0xf)
}

/// Decodes an upper-unit word (flag bits are ignored here).
pub fn decode_upper(u: u32) -> Op {
    let f = F(u);
    let d = dest(f.dest());
    let (fd, fs, ft) = (vf(f.fd()), vf(f.fs()), vf(f.ft()));
    let bc = f.bc();
    let three = |name: &str| op(name, format!("{name}.{d} {fd}, {fs}, {ft}"));
    let three_bc = |name: &str| {
        let m = format!("{name}{bc}");
        op(m.clone(), format!("{m}.{d} {fd}, {fs}, {ft}{bc}"))
    };
    let with = |name: &str, r: &str| op(name, format!("{name}.{d} {fd}, {fs}, {r}"));
    match u & 0x3f {
        0x00..=0x03 => three_bc("ADD"),
        0x04..=0x07 => three_bc("SUB"),
        0x08..=0x0b => three_bc("MADD"),
        0x0c..=0x0f => three_bc("MSUB"),
        0x10..=0x13 => three_bc("MAX"),
        0x14..=0x17 => three_bc("MINI"),
        0x18..=0x1b => three_bc("MUL"),
        0x1c => with("MULq", "Q"),
        0x1d => with("MAXi", "I"),
        0x1e => with("MULi", "I"),
        0x1f => with("MINIi", "I"),
        0x20 => with("ADDq", "Q"),
        0x21 => with("MADDq", "Q"),
        0x22 => with("ADDi", "I"),
        0x23 => with("MADDi", "I"),
        0x24 => with("SUBq", "Q"),
        0x25 => with("MSUBq", "Q"),
        0x26 => with("SUBi", "I"),
        0x27 => with("MSUBi", "I"),
        0x28 => three("ADD"),
        0x29 => three("MADD"),
        0x2a => three("MUL"),
        0x2b => three("MAX"),
        0x2c => three("SUB"),
        0x2d => three("MSUB"),
        0x2e => three("OPMSUB"),
        0x2f => three("MINI"),
        0x3c..=0x3f => decode_upper_special(u),
        _ => op("?upper", format!("?upper {u:#010x}")),
    }
}

fn decode_upper_special(u: u32) -> Op {
    let f = F(u);
    let d = dest(f.dest());
    let (fs, ft) = (vf(f.fs()), vf(f.ft()));
    let bc = f.bc();
    let idx = (f.fd() << 2) | (u & 3);
    let acc_bc = |name: &str| {
        let m = format!("{name}{bc}");
        op(m.clone(), format!("{m}.{d} ACC, {fs}, {ft}{bc}"))
    };
    let acc = |name: &str| op(name, format!("{name}.{d} ACC, {fs}, {ft}"));
    let acc_r = |name: &str, r: &str| op(name, format!("{name}.{d} ACC, {fs}, {r}"));
    let conv = |name: &str| op(name, format!("{name}.{d} {ft}, {fs}"));
    match idx {
        0x00..=0x03 => acc_bc("ADDA"),
        0x04..=0x07 => acc_bc("SUBA"),
        0x08..=0x0b => acc_bc("MADDA"),
        0x0c..=0x0f => acc_bc("MSUBA"),
        0x10 => conv("ITOF0"),
        0x11 => conv("ITOF4"),
        0x12 => conv("ITOF12"),
        0x13 => conv("ITOF15"),
        0x14 => conv("FTOI0"),
        0x15 => conv("FTOI4"),
        0x16 => conv("FTOI12"),
        0x17 => conv("FTOI15"),
        0x18..=0x1b => acc_bc("MULA"),
        0x1c => acc_r("MULAq", "Q"),
        0x1d => conv("ABS"),
        0x1e => acc_r("MULAi", "I"),
        0x1f => op("CLIP", format!("CLIPw.xyz {fs}, {ft}w")),
        0x20 => acc_r("ADDAq", "Q"),
        0x21 => acc_r("MADDAq", "Q"),
        0x22 => acc_r("ADDAi", "I"),
        0x23 => acc_r("MADDAi", "I"),
        0x24 => acc_r("SUBAq", "Q"),
        0x25 => acc_r("MSUBAq", "Q"),
        0x26 => acc_r("SUBAi", "I"),
        0x27 => acc_r("MSUBAi", "I"),
        0x28 => acc("ADDA"),
        0x29 => acc("MADDA"),
        0x2a => acc("MULA"),
        0x2c => acc("SUBA"),
        0x2d => acc("MSUBA"),
        0x2e => acc("OPMULA"),
        0x2f => op("NOP", "NOP".into()),
        _ => op("?upper", format!("?upper {u:#010x}")),
    }
}

/// Decodes a lower-unit word. `index` is the instruction's slot number in
/// micro memory (byte address / 8); branch targets are printed as slots.
pub fn decode_lower(u: u32, index: u32) -> Op {
    let f = F(u);
    let d = dest(f.dest());
    let (it, is) = (vi(f.ft()), vi(f.fs()));
    let target = || (index as i32 + 1 + f.imm11()) as u32;
    let fs_imm = || (u & 0x7ff) | (((u >> 21) & 1) << 11);
    match u >> 25 {
        0x00 => op("LQ", format!("LQ.{d} {}, {}({is})", vf(f.ft()), f.imm11())),
        0x01 => op("SQ", format!("SQ.{d} {}, {}({it})", vf(f.fs()), f.imm11())),
        0x04 => op("ILW", format!("ILW.{d} {it}, {}({is})", f.imm11())),
        0x05 => op("ISW", format!("ISW.{d} {it}, {}({is})", f.imm11())),
        0x08 | 0x09 => {
            let imm15 = (u & 0x7ff) | (((u >> 21) & 0xf) << 11);
            let name = if u >> 25 == 0x08 { "IADDIU" } else { "ISUBIU" };
            op(name, format!("{name} {it}, {is}, {imm15:#x}"))
        }
        0x10 => op("FCEQ", format!("FCEQ VI01, {:#08x}", u & 0xff_ffff)),
        0x11 => op("FCSET", format!("FCSET {:#08x}", u & 0xff_ffff)),
        0x12 => op("FCAND", format!("FCAND VI01, {:#08x}", u & 0xff_ffff)),
        0x13 => op("FCOR", format!("FCOR VI01, {:#08x}", u & 0xff_ffff)),
        0x14 => op("FSEQ", format!("FSEQ {it}, {:#05x}", fs_imm())),
        0x15 => op("FSSET", format!("FSSET {:#05x}", fs_imm())),
        0x16 => op("FSAND", format!("FSAND {it}, {:#05x}", fs_imm())),
        0x17 => op("FSOR", format!("FSOR {it}, {:#05x}", fs_imm())),
        0x18 => op("FMEQ", format!("FMEQ {it}, {is}")),
        0x1a => op("FMAND", format!("FMAND {it}, {is}")),
        0x1b => op("FMOR", format!("FMOR {it}, {is}")),
        0x1c => op("FCGET", format!("FCGET {it}")),
        0x20 => op("B", format!("B L{:04}", target())),
        0x21 => op("BAL", format!("BAL {it}, L{:04}", target())),
        0x24 => op("JR", format!("JR {is}")),
        0x25 => op("JALR", format!("JALR {it}, {is}")),
        0x28 => op("IBEQ", format!("IBEQ {it}, {is}, L{:04}", target())),
        0x29 => op("IBNE", format!("IBNE {it}, {is}, L{:04}", target())),
        0x2c => op("IBLTZ", format!("IBLTZ {is}, L{:04}", target())),
        0x2d => op("IBGTZ", format!("IBGTZ {is}, L{:04}", target())),
        0x2e => op("IBLEZ", format!("IBLEZ {is}, L{:04}", target())),
        0x2f => op("IBGEZ", format!("IBGEZ {is}, L{:04}", target())),
        0x40 => decode_lower_op(u),
        _ => op("?lower", format!("?lower {u:#010x}")),
    }
}

fn decode_lower_op(u: u32) -> Op {
    let f = F(u);
    let (it, is, id) = (vi(f.ft()), vi(f.fs()), vi(f.fd()));
    match u & 0x3f {
        0x30 => op("IADD", format!("IADD {id}, {is}, {it}")),
        0x31 => op("ISUB", format!("ISUB {id}, {is}, {it}")),
        0x32 => op(
            "IADDI",
            format!("IADDI {it}, {is}, {}", sext((u >> 6) & 0x1f, 5)),
        ),
        0x34 => op("IAND", format!("IAND {id}, {is}, {it}")),
        0x35 => op("IOR", format!("IOR {id}, {is}, {it}")),
        0x3c..=0x3f => decode_lower_special(u),
        _ => op("?lower", format!("?lower {u:#010x}")),
    }
}

fn decode_lower_special(u: u32) -> Op {
    let f = F(u);
    let d = dest(f.dest());
    let (ft, fs) = (vf(f.ft()), vf(f.fs()));
    let (it, is) = (vi(f.ft()), vi(f.fs()));
    let (fsf, ftf) = (f.fsf(), f.ftf());
    let idx = (f.fd() << 2) | (u & 3);
    match idx {
        0x30 => {
            if u == 0x8000_033c {
                op("NOP", "NOP".into())
            } else {
                op("MOVE", format!("MOVE.{d} {ft}, {fs}"))
            }
        }
        0x31 => op("MR32", format!("MR32.{d} {ft}, {fs}")),
        0x34 => op("LQI", format!("LQI.{d} {ft}, ({is}++)")),
        0x35 => op("SQI", format!("SQI.{d} {fs}, ({it}++)")),
        0x36 => op("LQD", format!("LQD.{d} {ft}, (--{is})")),
        0x37 => op("SQD", format!("SQD.{d} {fs}, (--{it})")),
        0x38 => op("DIV", format!("DIV Q, {fs}{fsf}, {ft}{ftf}")),
        0x39 => op("SQRT", format!("SQRT Q, {ft}{ftf}")),
        0x3a => op("RSQRT", format!("RSQRT Q, {fs}{fsf}, {ft}{ftf}")),
        0x3b => op("WAITQ", "WAITQ".into()),
        0x3c => op("MTIR", format!("MTIR {it}, {fs}{fsf}")),
        0x3d => op("MFIR", format!("MFIR.{d} {ft}, {is}")),
        0x3e => op("ILWR", format!("ILWR.{d} {it}, ({is})")),
        0x3f => op("ISWR", format!("ISWR.{d} {it}, ({is})")),
        0x40 => op("RNEXT", format!("RNEXT.{d} {ft}, R")),
        0x41 => op("RGET", format!("RGET.{d} {ft}, R")),
        0x42 => op("RINIT", format!("RINIT R, {fs}{fsf}")),
        0x43 => op("RXOR", format!("RXOR R, {fs}{fsf}")),
        0x64 => op("MFP", format!("MFP.{d} {ft}, P")),
        0x68 => op("XTOP", format!("XTOP {it}")),
        0x69 => op("XITOP", format!("XITOP {it}")),
        0x6c => op("XGKICK", format!("XGKICK {is}")),
        0x70 => op("ESADD", format!("ESADD P, {fs}")),
        0x71 => op("ERSADD", format!("ERSADD P, {fs}")),
        0x72 => op("ELENG", format!("ELENG P, {fs}")),
        0x73 => op("ERLENG", format!("ERLENG P, {fs}")),
        0x74 => op("EATANxy", format!("EATANxy P, {fs}")),
        0x75 => op("EATANxz", format!("EATANxz P, {fs}")),
        0x76 => op("ESUM", format!("ESUM P, {fs}")),
        0x78 => op("ESQRT", format!("ESQRT P, {fs}{fsf}")),
        0x79 => op("ERSQRT", format!("ERSQRT P, {fs}{fsf}")),
        0x7a => op("ERCPR", format!("ERCPR P, {fs}{fsf}")),
        0x7b => op("WAITP", "WAITP".into()),
        0x7c => op("ESIN", format!("ESIN P, {fs}{fsf}")),
        0x7d => op("EATAN", format!("EATAN P, {fs}{fsf}")),
        0x7e => op("EEXP", format!("EEXP P, {fs}{fsf}")),
        _ => op("?lower", format!("?lower {u:#010x}")),
    }
}

/// One full micro-instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Insn {
    pub flags: Flags,
    pub upper: Op,
    /// `None` when the I flag makes the lower word an immediate.
    pub lower: Option<Op>,
    pub lower_raw: u32,
}

impl Insn {
    pub fn decode(lower: u32, upper: u32, index: u32) -> Insn {
        let flags = Flags::from_upper(upper);
        Insn {
            flags,
            upper: decode_upper(upper),
            lower: if flags.i {
                None
            } else {
                Some(decode_lower(lower, index))
            },
            lower_raw: lower,
        }
    }

    /// Text of the lower half (`LOI <float>` when the I flag is set).
    pub fn lower_text(&self) -> String {
        match &self.lower {
            Some(op) => op.text.clone(),
            None => {
                let v = f32::from_bits(self.lower_raw);
                format!("LOI {v:?} ({:#010x})", self.lower_raw)
            }
        }
    }

    pub fn flag_text(&self) -> String {
        let f = self.flags;
        let mut s = String::new();
        for (on, c) in [(f.e, "[E]"), (f.m, "[M]"), (f.d, "[D]"), (f.t, "[T]")] {
            if on {
                s.push_str(c);
            }
        }
        s
    }

    /// Branch target slot of the lower instruction, if it is a branch.
    pub fn branch_target(&self, index: u32) -> Option<u32> {
        let op = self.lower.as_ref()?;
        match op.mnemonic.as_str() {
            "B" | "BAL" | "IBEQ" | "IBNE" | "IBLTZ" | "IBGTZ" | "IBLEZ" | "IBGEZ" => {
                Some((index as i32 + 1 + F(self.lower_raw).imm11()) as u32)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nops() {
        assert_eq!(decode_upper(0x0000_02ff).text, "NOP");
        assert_eq!(decode_lower(0x8000_033c, 0).text, "NOP");
    }

    #[test]
    fn upper_forms() {
        // MULx.xyzw VF01, VF02, VF03x : dest=0xf ft=3 fs=2 fd=1 op=0x18
        let w = (0xf << 21) | (3 << 16) | (2 << 11) | (1 << 6) | 0x18;
        assert_eq!(decode_upper(w).text, "MULx.xyzw VF01, VF02, VF03x");
        // MADDAw.xyz ACC, VF04, VF05w : special idx 0x0b -> fd=2, low bits 3
        let w = (0xe << 21) | (5 << 16) | (4 << 11) | (2 << 6) | 0x3f;
        assert_eq!(decode_upper(w).text, "MADDAw.xyz ACC, VF04, VF05w");
        // CLIPw.xyz VF06, VF07w : idx 0x1f -> fd=7, low bits 3
        let w = (0xe << 21) | (7 << 16) | (6 << 11) | (7 << 6) | 0x3f;
        assert_eq!(decode_upper(w).text, "CLIPw.xyz VF06, VF07w");
        // FTOI4.xyzw VF08, VF09 : idx 0x15 -> fd=5, low bits 1
        let w = (0xf << 21) | (8 << 16) | (9 << 11) | (5 << 6) | 0x3d;
        assert_eq!(decode_upper(w).text, "FTOI4.xyzw VF08, VF09");
        // OPMULA.xyz ACC, VF01, VF02 : idx 0x2e -> fd=11, low bits 2
        let w = (0xe << 21) | (2 << 16) | (1 << 11) | (11 << 6) | 0x3e;
        assert_eq!(decode_upper(w).text, "OPMULA.xyz ACC, VF01, VF02");
        assert_eq!(decode_upper(0x3b).mnemonic, "?upper");
    }

    #[test]
    fn lower_forms() {
        // LQ.xyzw VF01, 3(VI02)
        let w = (0xf << 21) | (1 << 16) | (2 << 11) | 3;
        assert_eq!(decode_lower(w, 0).text, "LQ.xyzw VF01, 3(VI02)");
        // IADDIU VI03, VI00, 0x3ff
        let w = (0x08 << 25) | (3 << 16) | 0x3ff;
        assert_eq!(decode_lower(w, 0).text, "IADDIU VI03, VI00, 0x3ff");
        // IADDIU with high immediate bits in the dest field
        let w = (0x08 << 25) | (1 << 21) | (3 << 16) | 1;
        assert_eq!(decode_lower(w, 0).text, "IADDIU VI03, VI00, 0x801");
        // IBNE VI01, VI02, back by 3 from slot 10 -> slot 8
        let w = (0x29 << 25) | (1 << 16) | (2 << 11) | (0x7ff & (-3i32 as u32));
        assert_eq!(decode_lower(w, 10).text, "IBNE VI01, VI02, L0008");
        // DIV Q, VF01w, VF02x : fsf=3 ftf=0, idx 0x38 -> fd=14, low 0
        let w = (1 << 31) | (3 << 21) | (2 << 16) | (1 << 11) | (14 << 6) | 0x3c;
        assert_eq!(decode_lower(w, 0).text, "DIV Q, VF01w, VF02x");
        // XGKICK VI05 : idx 0x6c -> fd=27, low 0
        let w = (1 << 31) | (5 << 11) | (27 << 6) | 0x3c;
        assert_eq!(decode_lower(w, 0).text, "XGKICK VI05");
        // SQI.xyzw VF03, (VI04++) : idx 0x35 -> fd=13, low 1
        let w = (1 << 31) | (0xf << 21) | (4 << 16) | (3 << 11) | (13 << 6) | 0x3d;
        assert_eq!(decode_lower(w, 0).text, "SQI.xyzw VF03, (VI04++)");
        // IADDI VI01, VI01, -1
        let w = (1 << 31) | (1 << 16) | (1 << 11) | (0x1f << 6) | 0x32;
        assert_eq!(decode_lower(w, 0).text, "IADDI VI01, VI01, -1");
    }

    #[test]
    fn loi() {
        let i = Insn::decode(0x4300_0000, 0x8000_02ff, 0);
        assert!(i.flags.i);
        assert_eq!(i.lower_text(), "LOI 128.0 (0x43000000)");
    }
}
