//! Generates the probe program: straight-line code that runs every case and
//! stores the results in RAM, then a print loop that sends the results as
//! hex text through the EE SIO TX register (0x1000F180). PCSX2 shows that
//! text in its EE console log.
//!
//! Output format (one line each, `\n` terminated):
//!
//! ```text
//! SORFP-BEGIN 1 <set> <table hash, 16 hex> <result words, 8 hex> <lines, 8 hex>
//! SORFP <line, 8 hex> <8 words, 8 hex each> <check, 8 hex>
//! SORFP-END
//! ```
//!
//! `check` starts at the line number and folds in each word with
//! `check = rotl(check, 5) ^ word`, so a dropped or garbled line is caught.

use crate::asm::{fpu, r, vu, Asm};
use crate::cases::{self, Case, Op, Set, Unit};

pub const LOAD_ADDR: u32 = 0x0010_0000;
pub const FORMAT_VERSION: u32 = 1;
pub const WORDS_PER_LINE: usize = 8;
const SIO_BASE: u32 = 0x1000_F000;

/// FP registers used by the generated code.
const F_A: u32 = 1;
const F_B: u32 = 2;
const F_C: u32 = 3;
const F_D: u32 = 4;
const F_ACC_BEFORE: u32 = 5;
const F_ACC_AFTER: u32 = 6;
const F_NEG_ZERO: u32 = 30;
const F_POS_ZERO: u32 = 31;
// VU registers use the same numbers (vf1..vf6, vf30, vf31).

pub struct Program {
    pub set: Set,
    pub cases: Vec<Case>,
    pub hash: u64,
    /// Result words (before padding to whole lines).
    pub result_words: usize,
    pub lines: usize,
    pub elf: Vec<u8>,
}

pub fn header_line(set: Set, hash: u64, words: usize, lines: usize) -> String {
    format!(
        "SORFP-BEGIN {FORMAT_VERSION} {} {hash:016x} {words:08x} {lines:08x}",
        set.name()
    )
}

fn align(v: u32, a: u32) -> u32 {
    v.div_ceil(a) * a
}

/// Emit the code for one case. `s0` points at its inputs, `s1` at its
/// result slot; both advance afterwards.
fn emit_case(a: &mut Asm, case: &Case) {
    match case.op.unit() {
        Unit::Fpu => emit_fpu(a, case.op),
        Unit::Vu0 => emit_vu(a, case.op),
    }
}

fn emit_fpu(a: &mut Asm, op: Op) {
    a.lwc1(F_A, 0, r::S0);
    a.lwc1(F_B, 4, r::S0);
    a.lwc1(F_C, 8, r::S0);
    a.lwc1(F_D, 12, r::S0);
    // ACC = c + (-0), exact for every c; read it back as ACC + (-0 * +0).
    a.fpu(fpu::ADDA, 0, F_C, F_NEG_ZERO);
    a.fpu(fpu::MADD, F_ACC_BEFORE, F_NEG_ZERO, F_POS_ZERO);
    match op {
        Op::Add => a.fpu(fpu::ADD, F_D, F_A, F_B),
        Op::Sub => a.fpu(fpu::SUB, F_D, F_A, F_B),
        Op::Mul => a.fpu(fpu::MUL, F_D, F_A, F_B),
        Op::Div => a.fpu(fpu::DIV, F_D, F_A, F_B),
        Op::Sqrt => a.fpu(fpu::SQRT, F_D, 0, F_A),
        Op::Rsqrt => a.fpu(fpu::RSQRT, F_D, F_A, F_B),
        Op::Adda => a.fpu(fpu::ADDA, 0, F_A, F_B),
        Op::Suba => a.fpu(fpu::SUBA, 0, F_A, F_B),
        Op::Mula => a.fpu(fpu::MULA, 0, F_A, F_B),
        Op::Madd => a.fpu(fpu::MADD, F_D, F_A, F_B),
        Op::Msub => a.fpu(fpu::MSUB, F_D, F_A, F_B),
        Op::Madda => a.fpu(fpu::MADDA, 0, F_A, F_B),
        Op::Msuba => a.fpu(fpu::MSUBA, 0, F_A, F_B),
        Op::Max => a.fpu(fpu::MAX, F_D, F_A, F_B),
        Op::Min => a.fpu(fpu::MIN, F_D, F_A, F_B),
        Op::CvtWS => a.fpu(fpu::CVT_W, F_D, F_A, 0),
        Op::CvtSW => a.cvt_s_w(F_D, F_A),
        _ => unreachable!("not an FPU op"),
    }
    a.fpu(fpu::MADD, F_ACC_AFTER, F_NEG_ZERO, F_POS_ZERO);
    a.swc1(F_D, 0, r::S1);
    a.swc1(F_ACC_AFTER, 4, r::S1);
    a.swc1(F_ACC_BEFORE, 8, r::S1);
    a.addiu(r::S0, r::S0, 16);
    a.addiu(r::S1, r::S1, 16);
}

fn emit_vu(a: &mut Asm, op: Op) {
    const XYZW: u32 = 0xf;
    a.lqc2(F_A, 0, r::S0);
    a.lqc2(F_B, 16, r::S0);
    a.lqc2(F_C, 32, r::S0);
    a.lqc2(F_D, 48, r::S0);
    a.vu2(vu::ADDA, XYZW, F_C, F_NEG_ZERO);
    a.vu(vu::MADD, XYZW, F_ACC_BEFORE, F_NEG_ZERO, F_POS_ZERO);
    let mut q_op = None;
    match op {
        Op::VAdd => a.vu(vu::ADD, XYZW, F_D, F_A, F_B),
        Op::VSub => a.vu(vu::SUB, XYZW, F_D, F_A, F_B),
        Op::VMul => a.vu(vu::MUL, XYZW, F_D, F_A, F_B),
        Op::VMadd => a.vu(vu::MADD, XYZW, F_D, F_A, F_B),
        Op::VMsub => a.vu(vu::MSUB, XYZW, F_D, F_A, F_B),
        Op::VMax => a.vu(vu::MAX, XYZW, F_D, F_A, F_B),
        Op::VMini => a.vu(vu::MINI, XYZW, F_D, F_A, F_B),
        Op::VAdda => a.vu2(vu::ADDA, XYZW, F_A, F_B),
        Op::VSuba => a.vu2(vu::SUBA, XYZW, F_A, F_B),
        Op::VMula => a.vu2(vu::MULA, XYZW, F_A, F_B),
        Op::VMadda => a.vu2(vu::MADDA, XYZW, F_A, F_B),
        Op::VMsuba => a.vu2(vu::MSUBA, XYZW, F_A, F_B),
        // The hardware pair only defines xyz; w keeps its old value.
        Op::VOpmula => a.vu2(vu::OPMULA, 0xe, F_A, F_B),
        Op::VOpmsub => a.vu(vu::OPMSUB, 0xe, F_D, F_A, F_B),
        Op::VFtoi0 | Op::VFtoi4 | Op::VFtoi12 | Op::VFtoi15 => {
            let k = [Op::VFtoi0, Op::VFtoi4, Op::VFtoi12, Op::VFtoi15]
                .iter()
                .position(|&o| o == op)
                .unwrap() as u32;
            a.vu2(vu::FTOI0 + k, XYZW, F_A, F_D);
        }
        Op::VItof0 | Op::VItof4 | Op::VItof12 | Op::VItof15 => {
            let k = [Op::VItof0, Op::VItof4, Op::VItof12, Op::VItof15]
                .iter()
                .position(|&o| o == op)
                .unwrap() as u32;
            a.vu2(vu::ITOF0 + k, XYZW, F_A, F_D);
        }
        Op::VDiv => q_op = Some(vu::DIV),
        Op::VSqrt => q_op = Some(vu::SQRT),
        Op::VRsqrt => q_op = Some(vu::RSQRT),
        _ => unreachable!("not a VU0 op"),
    }
    a.vu(vu::MADD, XYZW, F_ACC_AFTER, F_NEG_ZERO, F_POS_ZERO);
    a.sqc2(F_D, 0, r::S1);
    a.sqc2(F_ACC_AFTER, 16, r::S1);
    a.sqc2(F_ACC_BEFORE, 32, r::S1);
    if let Some(q) = q_op {
        for lane in 0..4u32 {
            if q == vu::SQRT {
                // VSQRT has no fs operand; keep the field zero.
                a.vu_q(q, 0, 0, F_B, lane);
            } else {
                a.vu_q(q, F_A, lane, F_B, lane);
            }
            a.vwaitq();
            a.cfc2(r::T0, 22);
            a.sw(r::T0, (lane * 4) as i16, r::S1);
        }
    }
    a.addiu(r::S0, r::S0, 64);
    a.addiu(r::S1, r::S1, 48);
}

/// Send the byte in `reg` to the SIO TX FIFO (`t9` = SIO base). Waits while
/// the FIFO is busy, as ps2sdk's `sio_putc` does. Clobbers t5.
fn emit_putc(a: &mut Asm, reg: u32) {
    let wait = a.label();
    a.bind(wait);
    a.lw(r::T5, 0x130, r::T9);
    a.andi(r::T5, r::T5, 0xF000);
    a.bne(r::T5, r::ZERO, wait);
    a.sb(reg, 0x180, r::T9);
}

fn emit_putc_const(a: &mut Asm, c: u8) {
    a.addiu(r::T3, r::ZERO, c as i16);
    emit_putc(a, r::T3);
}

pub fn build(set: Set) -> Program {
    let cases = cases::generate(set);
    let hash = cases::table_hash(&cases);
    let result_words: usize = cases.iter().map(Case::slot_words).sum();
    let lines = result_words.div_ceil(WORDS_PER_LINE);
    let header = format!("{}\n", header_line(set, hash, result_words, lines));
    let footer = "SORFP-END\n";

    // Inputs are laid out first so code size is known on the second pass.
    let mut inputs: Vec<u32> = Vec::new();
    for c in &cases {
        inputs.extend_from_slice(&c.input);
    }

    // Two passes: the first sizes the code, the second uses real addresses.
    let mut code_len = 0u32;
    for _pass in 0..2 {
        let code_end = LOAD_ADDR + code_len * 4;
        let consts = align(code_end, 64);
        let header_at = consts + 32;
        let footer_at = header_at + header.len() as u32 + 1;
        let inputs_at = align(footer_at + footer.len() as u32 + 1, 64);
        let outputs_at = align(inputs_at + 4 * inputs.len() as u32, 64);
        let outputs_end = outputs_at + 4 * (lines * WORDS_PER_LINE) as u32;

        let mut a = Asm::at(LOAD_ADDR);
        let putstr = a.label();
        let puthex = a.label();
        let start = a.label();
        a.b(start);

        // putstr: print the NUL-terminated string at a0.
        a.bind(putstr);
        {
            let lp = a.label();
            let done = a.label();
            a.bind(lp);
            a.lbu(r::T3, 0, r::A0);
            a.beq(r::T3, r::ZERO, done);
            emit_putc(&mut a, r::T3);
            a.addiu(r::A0, r::A0, 1);
            a.b(lp);
            a.bind(done);
            a.jr(r::RA);
        }

        // puthex: print a0 (low 32 bits) as 8 lowercase hex digits.
        a.bind(puthex);
        {
            let lp = a.label();
            let digit = a.label();
            a.addiu(r::T1, r::ZERO, 8);
            a.bind(lp);
            a.srl(r::T2, r::A0, 28);
            a.sll(r::A0, r::A0, 4);
            a.addiu(r::T3, r::T2, 0x30);
            a.sltiu(r::T4, r::T2, 10);
            a.bne(r::T4, r::ZERO, digit);
            a.addiu(r::T3, r::T2, 0x57);
            a.bind(digit);
            emit_putc(&mut a, r::T3);
            a.addiu(r::T1, r::T1, -1);
            a.bne(r::T1, r::ZERO, lp);
            a.jr(r::RA);
        }

        a.bind(start);
        a.li(r::S2, consts);
        a.lwc1(F_NEG_ZERO, 0, r::S2);
        a.lwc1(F_POS_ZERO, 16, r::S2);
        a.lqc2(F_NEG_ZERO, 0, r::S2);
        a.lqc2(F_POS_ZERO, 16, r::S2);
        a.li(r::S0, inputs_at);
        a.li(r::S1, outputs_at);
        for c in &cases {
            emit_case(&mut a, c);
        }
        a.sync();

        // Print phase.
        a.li(r::T9, SIO_BASE);
        a.li(r::A0, header_at);
        a.jal(putstr);
        a.li(r::S3, outputs_at);
        a.li(r::S4, outputs_end);
        a.addiu(r::S5, r::ZERO, 0);
        let line = a.label();
        a.bind(line);
        {
            for &ch in b"SORFP " {
                emit_putc_const(&mut a, ch);
            }
            a.or(r::S2, r::S5, r::ZERO);
            a.or(r::A0, r::S5, r::ZERO);
            a.jal(puthex);
            for k in 0..WORDS_PER_LINE {
                emit_putc_const(&mut a, b' ');
                a.lw(r::A0, (4 * k) as i16, r::S3);
                // check = rotl(check, 5) ^ word
                a.sll(r::T0, r::S2, 5);
                a.srl(r::T1, r::S2, 27);
                a.or(r::S2, r::T0, r::T1);
                a.xor(r::S2, r::S2, r::A0);
                a.jal(puthex);
            }
            emit_putc_const(&mut a, b' ');
            a.or(r::A0, r::S2, r::ZERO);
            a.jal(puthex);
            emit_putc_const(&mut a, b'\n');
            a.addiu(r::S3, r::S3, (4 * WORDS_PER_LINE) as i16);
            a.addiu(r::S5, r::S5, 1);
            a.bne(r::S3, r::S4, line);
        }
        a.li(r::A0, footer_at);
        a.jal(putstr);
        let halt = a.label();
        a.bind(halt);
        a.b(halt);

        let words = a.finish();
        if words.len() as u32 == code_len {
            // Layout is stable: assemble the image.
            let mut img: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
            img.resize((consts - LOAD_ADDR) as usize, 0);
            for w in [0x8000_0000u32; 4].iter().chain([0u32; 4].iter()) {
                img.extend_from_slice(&w.to_le_bytes());
            }
            img.extend_from_slice(header.as_bytes());
            img.push(0);
            img.extend_from_slice(footer.as_bytes());
            img.push(0);
            img.resize((inputs_at - LOAD_ADDR) as usize, 0);
            for w in &inputs {
                img.extend_from_slice(&w.to_le_bytes());
            }
            let mem_size = outputs_end - LOAD_ADDR;
            let elf = crate::elf::write(LOAD_ADDR, LOAD_ADDR, &img, mem_size);
            return Program {
                set,
                cases,
                hash,
                result_words,
                lines,
                elf,
            };
        }
        code_len = words.len() as u32;
    }
    unreachable!("code size did not settle")
}
