//! R5900 interpreter core.
//!
//! GPRs are 128 bits. Ordinary instructions read and write the low 64 bits
//! and leave the high 64 untouched; `lq`/`sq` and MMI use all 128. HI/LO also
//! have upper halves (HI1/LO1), used by the `*1` pipeline-1 instructions.
//!
//! FPU arithmetic uses `sor_ps2::Ps2F32`, the same software float model the
//! port uses. The oracle therefore checks the port's *logic* against the
//! original machine code (control flow, operation order, loads and stores,
//! integer behaviour). It cannot validate the float model itself: that needs
//! reference values from real hardware or PCSX2.

use sor_ps2::Ps2F32;

use crate::decode::{decode, Fields, Op};
use crate::mem::{MemFault, Memory};

/// Why execution stopped abnormally.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trap {
    /// Word does not decode to any instruction the game uses.
    Undecodable {
        pc: u32,
        word: u32,
    },
    /// Decodes, but the interpreter does not execute it yet.
    Unimplemented {
        pc: u32,
        word: u32,
        op: Op,
    },
    Mem {
        pc: u32,
        fault: MemFault,
    },
    /// A `syscall` with no stub for its number (`$v1`).
    Syscall {
        pc: u32,
        number: i32,
    },
    /// Execution reached a guarded system entry point (see
    /// `Machine::guarded`) that has no stub. `ra` is the return address,
    /// which points just past the call site.
    Boundary {
        entry: u32,
        name: &'static str,
        ra: u32,
    },
    Break {
        pc: u32,
    },
    /// `add`/`addi`/`sub` overflow exception.
    Overflow {
        pc: u32,
    },
    StepLimit {
        pc: u32,
    },
}

#[derive(Clone)]
pub struct Cpu {
    pub gpr: [u128; 32],
    pub hi: [u64; 2],
    pub lo: [u64; 2],
    /// FPU registers as raw bits. Registers hold whatever was moved or
    /// loaded into them (integers from `cvt.w.s`, `mtc1`, `lwc1` of non-float
    /// data, denormal patterns); arithmetic reads them through
    /// `Ps2F32::from_bits`, which treats denormals as zero like the FPU.
    pub fpr: [u32; 32],
    pub acc: Ps2F32,
    /// FPU condition bit (FCR31 bit 23).
    pub fpu_c: bool,
    pub vf: [u128; 32],
    pub vi: [u32; 32],
    /// VU0 ACC register (x, y, z, w).
    pub vacc: [Ps2F32; 4],
    /// COP0 Status. Only EIE (bit 16) changes, through `ei`/`di`.
    pub cop0_status: u32,
    pub pc: u32,
    pub npc: u32,
    pub steps: u64,
}

/// COP0 Status bits the interpreter models: EIE and IE. A game thread runs
/// with interrupts enabled.
pub const STATUS_EIE: u32 = 1 << 16;
pub const STATUS_RESET: u32 = STATUS_EIE | 1;

impl Default for Cpu {
    fn default() -> Self {
        Cpu {
            gpr: [0; 32],
            hi: [0; 2],
            lo: [0; 2],
            fpr: [0; 32],
            acc: Ps2F32::ZERO,
            fpu_c: false,
            vf: {
                let mut vf = [0u128; 32];
                vf[0] = VF00;
                vf
            },
            vi: [0; 32],
            vacc: [Ps2F32::ZERO; 4],
            cop0_status: STATUS_RESET,
            pc: 0,
            npc: 4,
            steps: 0,
        }
    }
}

#[inline]
fn sx32(v: u32) -> u64 {
    v as i32 as i64 as u64
}

const LOW64: u128 = u64::MAX as u128;

/// `vf00` is hard-wired to (0, 0, 0, 1.0).
pub const VF00: u128 = 0x3F80_0000u128 << 96;

impl Cpu {
    /// FPU register `i` as a float operand (denormal patterns read as zero).
    #[inline]
    pub fn fv(&self, i: usize) -> Ps2F32 {
        Ps2F32::from_bits(self.fpr[i])
    }

    #[inline]
    pub fn fset(&mut self, i: usize, v: Ps2F32) {
        self.fpr[i] = v.to_bits();
    }

    #[inline]
    pub fn r(&self, i: usize) -> u64 {
        self.gpr[i] as u64
    }

    #[inline]
    pub fn r32(&self, i: usize) -> u32 {
        self.gpr[i] as u32
    }

    /// Write the low 64 bits, preserving the high 64.
    #[inline]
    pub fn set(&mut self, i: usize, v: u64) {
        if i != 0 {
            self.gpr[i] = (self.gpr[i] & !LOW64) | v as u128;
        }
    }

    #[inline]
    pub fn set128(&mut self, i: usize, v: u128) {
        if i != 0 {
            self.gpr[i] = v;
        }
    }

    pub fn jump_to(&mut self, pc: u32) {
        self.pc = pc;
        self.npc = pc.wrapping_add(4);
    }

    /// Execute one instruction.
    pub fn step(&mut self, mem: &mut Memory) -> Result<(), Trap> {
        let pc = self.pc;
        let word = mem.read_u32(pc).map_err(|fault| Trap::Mem { pc, fault })?;
        let op = decode(word).ok_or(Trap::Undecodable { pc, word })?;
        let f = Fields(word);
        let (rs, rt, rd) = (f.rs(), f.rt(), f.rd());
        let mem_err = |fault| Trap::Mem { pc, fault };
        let ea = |cpu: &Cpu| (cpu.r(rs) as u32).wrapping_add(f.simm() as u32);

        // Default sequential flow; branches override `next`.
        let mut next = self.npc.wrapping_add(4);
        let mut nullify_delay = false;
        let branch_target = pc.wrapping_add(4).wrapping_add((f.simm() << 2) as u32);

        use Op::*;
        match op {
            Sll => self.set(rd, sx32(self.r32(rt) << f.sa())),
            Srl => self.set(rd, sx32(self.r32(rt) >> f.sa())),
            Sra => self.set(rd, sx32(((self.r32(rt) as i32) >> f.sa()) as u32)),
            Sllv => self.set(rd, sx32(self.r32(rt) << (self.r32(rs) & 31))),
            Srlv => self.set(rd, sx32(self.r32(rt) >> (self.r32(rs) & 31))),
            Srav => self.set(
                rd,
                sx32(((self.r32(rt) as i32) >> (self.r32(rs) & 31)) as u32),
            ),
            Jr => next = self.r32(rs),
            Jalr => {
                let t = self.r32(rs);
                self.set(rd, sx32(pc.wrapping_add(8)));
                next = t;
            }
            Movz => {
                if self.r(rt) == 0 {
                    self.set(rd, self.r(rs))
                }
            }
            Movn => {
                if self.r(rt) != 0 {
                    self.set(rd, self.r(rs))
                }
            }
            Syscall => {
                return Err(Trap::Syscall {
                    pc,
                    number: self.r32(3) as i32,
                })
            }
            Break => return Err(Trap::Break { pc }),
            Sync => {}
            // Only the interrupt-enable bit is modelled: library critical
            // sections read it back with `mfc0 Status`.
            Ei => self.cop0_status |= STATUS_EIE,
            Di => self.cop0_status &= !STATUS_EIE,
            Mfc0 => {
                if rd != 12 {
                    return Err(Trap::Unimplemented { pc, word, op });
                }
                self.set(rt, sx32(self.cop0_status));
            }
            Mfhi => self.set(rd, self.hi[0]),
            Mthi => self.hi[0] = self.r(rs),
            Mflo => self.set(rd, self.lo[0]),
            Mtlo => self.lo[0] = self.r(rs),
            Mfhi1 => self.set(rd, self.hi[1]),
            Mflo1 => self.set(rd, self.lo[1]),
            Dsllv => self.set(rd, self.r(rt) << (self.r(rs) & 63)),
            Dsrlv => self.set(rd, self.r(rt) >> (self.r(rs) & 63)),
            Dsrav => self.set(rd, ((self.r(rt) as i64) >> (self.r(rs) & 63)) as u64),
            Mult | Mult1 | Multu | Multu1 => {
                let p: u64 = if matches!(op, Mult | Mult1) {
                    ((self.r32(rs) as i32 as i64) * (self.r32(rt) as i32 as i64)) as u64
                } else {
                    (self.r32(rs) as u64) * (self.r32(rt) as u64)
                };
                let pipe = matches!(op, Mult1 | Multu1) as usize;
                self.lo[pipe] = sx32(p as u32);
                self.hi[pipe] = sx32((p >> 32) as u32);
                // The R5900 three-operand form also writes LO to rd.
                self.set(rd, self.lo[pipe]);
            }
            Div | Div1 => {
                let pipe = (op == Div1) as usize;
                let (a, b) = (self.r32(rs) as i32, self.r32(rt) as i32);
                let (q, r) = if b == 0 {
                    (if a >= 0 { -1 } else { 1 }, a)
                } else if a == i32::MIN && b == -1 {
                    (i32::MIN, 0)
                } else {
                    (a / b, a % b)
                };
                self.lo[pipe] = sx32(q as u32);
                self.hi[pipe] = sx32(r as u32);
            }
            Divu | Divu1 => {
                let pipe = (op == Divu1) as usize;
                let (a, b) = (self.r32(rs), self.r32(rt));
                // Divide by zero: LO = all ones, HI = dividend.
                let (q, r) = match (a.checked_div(b), a.checked_rem(b)) {
                    (Some(q), Some(r)) => (q, r),
                    _ => (u32::MAX, a),
                };
                self.lo[pipe] = sx32(q);
                self.hi[pipe] = sx32(r);
            }
            Add => {
                let v = (self.r32(rs) as i32)
                    .checked_add(self.r32(rt) as i32)
                    .ok_or(Trap::Overflow { pc })?;
                self.set(rd, sx32(v as u32));
            }
            Addu => self.set(rd, sx32(self.r32(rs).wrapping_add(self.r32(rt)))),
            Sub => {
                let v = (self.r32(rs) as i32)
                    .checked_sub(self.r32(rt) as i32)
                    .ok_or(Trap::Overflow { pc })?;
                self.set(rd, sx32(v as u32));
            }
            Subu => self.set(rd, sx32(self.r32(rs).wrapping_sub(self.r32(rt)))),
            And => self.set(rd, self.r(rs) & self.r(rt)),
            Or => self.set(rd, self.r(rs) | self.r(rt)),
            Xor => self.set(rd, self.r(rs) ^ self.r(rt)),
            Nor => self.set(rd, !(self.r(rs) | self.r(rt))),
            Slt => self.set(rd, ((self.r(rs) as i64) < (self.r(rt) as i64)) as u64),
            Sltu => self.set(rd, (self.r(rs) < self.r(rt)) as u64),
            Daddu => self.set(rd, self.r(rs).wrapping_add(self.r(rt))),
            Dsubu => self.set(rd, self.r(rs).wrapping_sub(self.r(rt))),
            Dsll => self.set(rd, self.r(rt) << f.sa()),
            Dsrl => self.set(rd, self.r(rt) >> f.sa()),
            Dsra => self.set(rd, ((self.r(rt) as i64) >> f.sa()) as u64),
            Dsll32 => self.set(rd, self.r(rt) << (f.sa() + 32)),
            Dsrl32 => self.set(rd, self.r(rt) >> (f.sa() + 32)),
            Dsra32 => self.set(rd, ((self.r(rt) as i64) >> (f.sa() + 32)) as u64),

            Bltz => {
                if (self.r(rs) as i64) < 0 {
                    next = branch_target
                }
            }
            Bgez => {
                if (self.r(rs) as i64) >= 0 {
                    next = branch_target
                }
            }
            J | Jal => {
                if op == Jal {
                    self.set(31, sx32(pc.wrapping_add(8)));
                }
                next = (pc.wrapping_add(4) & 0xF000_0000) | (f.target() << 2);
            }
            Bltzl | Bgezl | Beql | Bnel | Blezl | Bgtzl => {
                let (a, b) = (self.r(rs) as i64, self.r(rt) as i64);
                let taken = match op {
                    Bltzl => a < 0,
                    Bgezl => a >= 0,
                    Beql => a == b,
                    Bnel => a != b,
                    Blezl => a <= 0,
                    _ => a > 0,
                };
                if taken {
                    next = branch_target;
                } else {
                    nullify_delay = true;
                }
            }
            Beq => {
                if self.r(rs) == self.r(rt) {
                    next = branch_target
                }
            }
            Bne => {
                if self.r(rs) != self.r(rt) {
                    next = branch_target
                }
            }
            Blez => {
                if (self.r(rs) as i64) <= 0 {
                    next = branch_target
                }
            }
            Bgtz => {
                if (self.r(rs) as i64) > 0 {
                    next = branch_target
                }
            }
            Addi => {
                let v = (self.r32(rs) as i32)
                    .checked_add(f.simm() as i32)
                    .ok_or(Trap::Overflow { pc })?;
                self.set(rt, sx32(v as u32));
            }
            Addiu => self.set(rt, sx32(self.r32(rs).wrapping_add(f.simm() as u32))),
            Slti => self.set(rt, ((self.r(rs) as i64) < f.simm()) as u64),
            Sltiu => self.set(rt, (self.r(rs) < f.simm() as u64) as u64),
            Andi => self.set(rt, self.r(rs) & f.imm() as u64),
            Ori => self.set(rt, self.r(rs) | f.imm() as u64),
            Xori => self.set(rt, self.r(rs) ^ f.imm() as u64),
            Lui => self.set(rt, sx32((f.imm() as u32) << 16)),
            Daddiu => self.set(rt, self.r(rs).wrapping_add(f.simm() as u64)),

            Lb => self.set(
                rt,
                mem.read(ea(self), 1).map_err(mem_err)? as u8 as i8 as i64 as u64,
            ),
            Lh => self.set(
                rt,
                mem.read(ea(self), 2).map_err(mem_err)? as u16 as i16 as i64 as u64,
            ),
            Lw => self.set(rt, sx32(mem.read(ea(self), 4).map_err(mem_err)? as u32)),
            Lbu => self.set(rt, mem.read(ea(self), 1).map_err(mem_err)? as u64),
            Lhu => self.set(rt, mem.read(ea(self), 2).map_err(mem_err)? as u64),
            Lwu => self.set(rt, mem.read(ea(self), 4).map_err(mem_err)? as u64),
            Ld => self.set(rt, mem.read(ea(self), 8).map_err(mem_err)? as u64),
            Lq => {
                let v = mem.read(ea(self) & !15, 16).map_err(mem_err)?;
                self.set128(rt, v);
            }
            Sb => mem.write(ea(self), 1, self.gpr[rt]).map_err(mem_err)?,
            Sh => mem.write(ea(self), 2, self.gpr[rt]).map_err(mem_err)?,
            Sw => mem.write(ea(self), 4, self.gpr[rt]).map_err(mem_err)?,
            Sd => mem.write(ea(self), 8, self.gpr[rt]).map_err(mem_err)?,
            Sq => mem
                .write(ea(self) & !15, 16, self.gpr[rt])
                .map_err(mem_err)?,
            Lwc1 => self.fpr[f.ft()] = mem.read(ea(self), 4).map_err(mem_err)? as u32,
            Swc1 => mem
                .write(ea(self), 4, self.fpr[f.ft()] as u128)
                .map_err(mem_err)?,
            Lqc2 => {
                let v = mem.read(ea(self) & !15, 16).map_err(mem_err)?;
                if rt != 0 {
                    self.vf[rt] = v;
                }
            }
            Sqc2 => mem
                .write(ea(self) & !15, 16, self.vf[rt])
                .map_err(mem_err)?,

            Psubw | Psubb | Pextlw | Pextuw | Pand | Pxor | Por | Pnor | Pcpyld | Pcpyud
            | Pcpyh | Prot3w => {
                let (a, b) = (self.gpr[rs], self.gpr[rt]);
                let w = |v: u128, i: u32| (v >> (32 * i)) as u32;
                let pack = |ws: [u32; 4]| {
                    ws.iter()
                        .enumerate()
                        .fold(0u128, |acc, (i, &x)| acc | (x as u128) << (32 * i))
                };
                let v = match op {
                    Psubw => pack([0, 1, 2, 3].map(|i| w(a, i).wrapping_sub(w(b, i)))),
                    Psubb => u128::from_le_bytes(std::array::from_fn(|i| {
                        { (a >> (8 * i)) as u8 }.wrapping_sub((b >> (8 * i)) as u8)
                    })),
                    Pextlw => pack([w(b, 0), w(a, 0), w(b, 1), w(a, 1)]),
                    Pextuw => pack([w(b, 2), w(a, 2), w(b, 3), w(a, 3)]),
                    Pand => a & b,
                    Pxor => a ^ b,
                    Por => a | b,
                    Pnor => !(a | b),
                    Pcpyld => ((a as u64 as u128) << 64) | (b as u64 as u128),
                    Pcpyud => (b >> 64 << 64) | (a >> 64),
                    Pcpyh => {
                        let h0 = (b as u16) as u128;
                        let h4 = ((b >> 64) as u16) as u128;
                        (h0 * 0x0001_0001_0001_0001) | ((h4 * 0x0001_0001_0001_0001) << 64)
                    }
                    _ => pack([w(b, 1), w(b, 2), w(b, 0), w(b, 3)]),
                };
                self.set128(rd, v);
            }

            Mfc1 => self.set(rt, sx32(self.fpr[f.fs()])),
            Mtc1 => self.fpr[f.fs()] = self.r32(rt),
            Cfc1 => {
                let v = if f.fs() == 31 {
                    (self.fpu_c as u32) << 23
                } else {
                    0x2E30
                };
                self.set(rt, sx32(v));
            }
            Ctc1 => {
                if f.fs() == 31 {
                    self.fpu_c = self.r32(rt) & (1 << 23) != 0;
                }
            }
            Bc1f | Bc1t | Bc1fl | Bc1tl => {
                let want = matches!(op, Bc1t | Bc1tl);
                if self.fpu_c == want {
                    next = branch_target;
                } else if matches!(op, Bc1fl | Bc1tl) {
                    nullify_delay = true;
                }
            }
            AddS => self.fset(f.fd(), self.fv(f.fs()) + self.fv(f.ft())),
            SubS => self.fset(f.fd(), self.fv(f.fs()) - self.fv(f.ft())),
            MulS => self.fset(f.fd(), self.fv(f.fs()) * self.fv(f.ft())),
            DivS => self.fset(f.fd(), self.fv(f.fs()) / self.fv(f.ft())),
            // sqrt.s fd, ft: the EE takes the operand from the ft field.
            SqrtS => self.fset(f.fd(), self.fv(f.ft()).sqrt()),
            RsqrtS => self.fset(f.fd(), self.fv(f.fs()).rsqrt(self.fv(f.ft()))),
            // abs/neg/mov only touch the bits, like the hardware moves.
            AbsS => self.fpr[f.fd()] = self.fpr[f.fs()] & 0x7FFF_FFFF,
            MovS => self.fpr[f.fd()] = self.fpr[f.fs()],
            NegS => self.fpr[f.fd()] = self.fpr[f.fs()] ^ 0x8000_0000,
            AddaS => self.acc = self.fv(f.fs()) + self.fv(f.ft()),
            SubaS => self.acc = self.fv(f.fs()) - self.fv(f.ft()),
            MulaS => self.acc = self.fv(f.fs()) * self.fv(f.ft()),
            MaddS => self.fset(f.fd(), self.fv(f.fs()).mul_add(self.fv(f.ft()), self.acc)),
            MsubS => self.fset(f.fd(), self.fv(f.fs()).mul_sub(self.fv(f.ft()), self.acc)),
            MaddaS => self.acc = self.fv(f.fs()).mul_add(self.fv(f.ft()), self.acc),
            MsubaS => self.acc = self.fv(f.fs()).mul_sub(self.fv(f.ft()), self.acc),
            // The integer side of a conversion is raw bits.
            CvtWS => self.fpr[f.fd()] = self.fv(f.fs()).to_i32() as u32,
            CvtSW => self.fset(f.fd(), Ps2F32::from_i32(self.fpr[f.fs()] as i32)),
            // min.s/max.s compare raw bits in sign-magnitude order, with -0
            // below +0 (ps2autotests: max(+0,-0) = +0, min(-0,+0) = -0), and
            // copy the chosen operand's raw bits.
            MaxS => {
                let (a, b) = (self.fpr[f.fs()], self.fpr[f.ft()]);
                self.fpr[f.fd()] = if minmax_key(a) >= minmax_key(b) { a } else { b };
            }
            MinS => {
                let (a, b) = (self.fpr[f.fs()], self.fpr[f.ft()]);
                self.fpr[f.fd()] = if minmax_key(a) <= minmax_key(b) { a } else { b };
            }
            CF => self.fpu_c = false,
            CEq => self.fpu_c = self.fv(f.fs()).ps2_eq(self.fv(f.ft())),
            CLt => self.fpu_c = self.fv(f.fs()).ps2_lt(self.fv(f.ft())),
            CLe => self.fpu_c = self.fv(f.fs()).ps2_le(self.fv(f.ft())),

            Qmfc2 => self.set128(rt, self.vf[rd]),
            Qmtc2 => {
                if rd != 0 {
                    self.vf[rd] = self.gpr[rt]
                }
            }
            Cfc2 => self.set(rt, sx32(self.vi[rd])),
            Ctc2 => {
                if rd != 0 {
                    // vi16-31 are special: vi22 is Q, vi18 the clip flags.
                    self.vi[rd] = self.r32(rt)
                }
            }
            Cop2Vector => {
                if !self.cop2_vector(word) {
                    return Err(Trap::Unimplemented { pc, word, op });
                }
            }
        }

        self.steps += 1;
        if nullify_delay {
            self.pc = self.npc.wrapping_add(4);
            self.npc = self.pc.wrapping_add(4);
        } else {
            self.pc = self.npc;
            self.npc = next;
        }
        Ok(())
    }
}

/// Total order of raw FPU bits for min.s/max.s: sign-magnitude, -0 < +0.
#[inline]
fn minmax_key(bits: u32) -> i64 {
    let mag = (bits & 0x7FFF_FFFF) as i64;
    if bits & 0x8000_0000 != 0 {
        -mag - 1
    } else {
        mag
    }
}

/// VU0 lane access for arithmetic: x is the lowest 32 bits of the register.
#[inline]
fn lanes(v: u128) -> [Ps2F32; 4] {
    raw_lanes(v).map(Ps2F32::from_bits)
}

/// VU0 lanes as raw bits, for moves and integer conversions.
#[inline]
fn raw_lanes(v: u128) -> [u32; 4] {
    [0, 1, 2, 3].map(|i| (v >> (32 * i)) as u32)
}

/// VU integer-register numbers of the special control registers.
pub const VI_MAC: usize = 17;
pub const VI_CLIP: usize = 18;
pub const VI_Q: usize = 22;

impl Cpu {
    #[inline]
    fn vlanes(&self, r: usize) -> [Ps2F32; 4] {
        lanes(self.vf[r])
    }

    /// Write `vals` into `vf[r]` for the lanes selected by `dest`
    /// (bit 3 = x ... bit 0 = w). vf0 is read-only.
    fn vwrite(&mut self, r: usize, dest: u32, vals: [Ps2F32; 4]) {
        self.vwrite_raw(r, dest, vals.map(Ps2F32::to_bits));
    }

    /// Like `vwrite`, with raw lane bits (integers, moves).
    fn vwrite_raw(&mut self, r: usize, dest: u32, vals: [u32; 4]) {
        if r == 0 {
            return;
        }
        let mut v = self.vf[r];
        for (i, val) in vals.iter().enumerate() {
            if dest & (8 >> i) != 0 {
                let sh = 32 * i;
                v = (v & !(0xFFFF_FFFFu128 << sh)) | ((*val as u128) << sh);
            }
        }
        self.vf[r] = v;
    }

    fn acc_write(&mut self, dest: u32, vals: [Ps2F32; 4]) {
        for (i, val) in vals.iter().enumerate() {
            if dest & (8 >> i) != 0 {
                self.vacc[i] = *val;
            }
        }
    }

    /// Set the MAC flags (vi17) from an FMAC result, as the upper pipe
    /// does: for each lane written (x is bit 3 of `dest`), sign at bit 7-i
    /// and zero at bit 3-i, where i is 0 for x; a lane not written has its
    /// flags cleared. Zero means a zero exponent (zero, or a denormal the
    /// FMAC flushes). Underflow (bits 11-8) and overflow (15-12) are not
    /// modelled and read as 0.
    fn set_mac(&mut self, dest: u32, vals: [Ps2F32; 4]) {
        let mut mac = 0;
        for (i, v) in vals.iter().enumerate() {
            if dest & (8 >> i) == 0 {
                continue;
            }
            let bits = v.to_bits();
            if bits & 0x8000_0000 != 0 {
                mac |= 0x10 << (3 - i);
            }
            if bits & 0x7F80_0000 == 0 {
                mac |= 1 << (3 - i);
            }
        }
        self.vi[VI_MAC] = mac;
    }

    /// An FMAC result into ACC: write it and set the MAC flags.
    fn fmac_acc(&mut self, dest: u32, vals: [Ps2F32; 4]) {
        self.acc_write(dest, vals);
        self.set_mac(dest, vals);
    }

    fn q(&self) -> Ps2F32 {
        Ps2F32::from_bits(self.vi[VI_Q])
    }

    /// Execute a VU0 macro-mode vector instruction. Returns false when the
    /// encoding is not one the game uses.
    ///
    /// STATUS: lane arithmetic uses the EE FPU model from `sor-ps2`. The VU
    /// float units differ in some rounding details, which still have to be
    /// validated against reference values from hardware or PCSX2. The MAC
    /// flags' sign and zero bits are set (see `set_mac`); underflow,
    /// overflow and the status flags are not modelled. Q is available
    /// immediately.
    pub(crate) fn cop2_vector(&mut self, w: u32) -> bool {
        let dest = (w >> 21) & 15;
        let ft = ((w >> 16) & 31) as usize;
        let fs = ((w >> 11) & 31) as usize;
        let fd = ((w >> 6) & 31) as usize;
        let bc = (w & 3) as usize;
        let a = self.vlanes(fs);
        let b = self.vlanes(ft);
        let acc = self.vacc;
        let each = |f: &dyn Fn(usize) -> Ps2F32| [0, 1, 2, 3].map(f);
        let funct = w & 63;

        if funct < 0x3c {
            let r = match funct {
                0x00..=0x03 => each(&|i| a[i] + b[bc]),
                0x04..=0x07 => each(&|i| a[i] - b[bc]),
                0x08..=0x0b => each(&|i| a[i].mul_add(b[bc], acc[i])),
                0x0c..=0x0f => each(&|i| a[i].mul_sub(b[bc], acc[i])),
                0x10..=0x13 => each(&|i| a[i].max(b[bc])),
                0x14..=0x17 => each(&|i| a[i].min(b[bc])),
                0x18..=0x1b => each(&|i| a[i] * b[bc]),
                0x1c => {
                    let q = self.q();
                    each(&|i| a[i] * q)
                }
                0x20 => {
                    let q = self.q();
                    each(&|i| a[i] + q)
                }
                0x21 => {
                    let q = self.q();
                    each(&|i| a[i].mul_add(q, acc[i]))
                }
                0x28 => each(&|i| a[i] + b[i]),
                0x29 => each(&|i| a[i].mul_add(b[i], acc[i])),
                0x2a => each(&|i| a[i] * b[i]),
                0x2c => each(&|i| a[i] - b[i]),
                0x2d => each(&|i| a[i].mul_sub(b[i], acc[i])),
                0x2e => {
                    // VOPMSUB: xyz only, w untouched.
                    // Same msub path as VMSUB: saturates on an overflowing
                    // product.
                    let r = [
                        a[1].mul_sub(b[2], acc[0]),
                        a[2].mul_sub(b[0], acc[1]),
                        a[0].mul_sub(b[1], acc[2]),
                        Ps2F32::ZERO,
                    ];
                    self.vwrite(fd, dest & 0b1110, r);
                    self.set_mac(dest & 0b1110, r);
                    return true;
                }
                _ => return false,
            };
            self.vwrite(fd, dest, r);
            // VMAX/VMINI do not touch the flags.
            if !matches!(funct, 0x10..=0x17) {
                self.set_mac(dest, r);
            }
            return true;
        }

        let op2 = (funct & 3) | (((w >> 6) & 31) << 2);
        match op2 {
            0x00..=0x03 => self.fmac_acc(dest, each(&|i| a[i] + b[bc])),
            0x04..=0x07 => self.fmac_acc(dest, each(&|i| a[i] - b[bc])),
            0x08..=0x0b => self.fmac_acc(dest, each(&|i| a[i].mul_add(b[bc], acc[i]))),
            0x0c..=0x0f => self.fmac_acc(dest, each(&|i| a[i].mul_sub(b[bc], acc[i]))),
            0x18..=0x1b => self.fmac_acc(dest, each(&|i| a[i] * b[bc])),
            0x28 => self.fmac_acc(dest, each(&|i| a[i] + b[i])),
            0x29 => self.fmac_acc(dest, each(&|i| a[i].mul_add(b[i], acc[i]))),
            0x2a => self.fmac_acc(dest, each(&|i| a[i] * b[i])),
            0x2e => {
                // VOPMULA: ACC.xyz = (fs.y*ft.z, fs.z*ft.x, fs.x*ft.y).
                let p = [a[1] * b[2], a[2] * b[0], a[0] * b[1], Ps2F32::ZERO];
                self.fmac_acc(dest & 0b1110, p);
            }
            // Lower-pipe forms below write `ft` (the field at bits 16-20).
            0x10..=0x13 => {
                let scale = [1.0f32, 1.0 / 16.0, 1.0 / 4096.0, 1.0 / 32768.0][op2 as usize - 0x10];
                let k = Ps2F32::from_f32_bits(scale);
                let raw = raw_lanes(self.vf[fs]);
                let r = each(&|i| Ps2F32::from_i32(raw[i] as i32) * k);
                self.vwrite(ft, dest, r);
            }
            0x14..=0x17 => {
                let scale = [1.0f32, 16.0, 4096.0, 32768.0][op2 as usize - 0x14];
                let k = Ps2F32::from_f32_bits(scale);
                let r = [0, 1, 2, 3].map(|i| (a[i] * k).to_i32() as u32);
                self.vwrite_raw(ft, dest, r);
            }
            0x1d => self.vwrite_raw(ft, dest, raw_lanes(self.vf[fs]).map(|x| x & 0x7FFF_FFFF)),
            0x1f => {
                // VCLIPw.xyz fs, ft: judge fs.xyz against +-|ft.w|.
                let lim = b[3].abs();
                let mut flags = 0u32;
                for (i, &x) in a.iter().take(3).enumerate() {
                    if lim.ps2_lt(x) {
                        flags |= 1 << (2 * i);
                    }
                    if x.ps2_lt(-lim) {
                        flags |= 2 << (2 * i);
                    }
                }
                self.vi[VI_CLIP] = ((self.vi[VI_CLIP] << 6) | flags) & 0x00FF_FFFF;
            }
            0x2f | 0x3b => {} // VNOP, VWAITQ
            0x30 => self.vwrite_raw(ft, dest, raw_lanes(self.vf[fs])),
            0x31 => {
                let r = raw_lanes(self.vf[fs]);
                self.vwrite_raw(ft, dest, [r[1], r[2], r[3], r[0]]);
            }
            0x38..=0x3a => {
                // VDIV / VSQRT / VRSQRT: Q from single lanes.
                let fsf = ((w >> 21) & 3) as usize;
                let ftf = ((w >> 23) & 3) as usize;
                let q = match op2 {
                    0x38 => a[fsf] / b[ftf],
                    0x39 => b[ftf].sqrt(),
                    _ => a[fsf].rsqrt(b[ftf]),
                };
                self.vi[VI_Q] = q.to_bits();
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEST_XYZ: u32 = 0b1110;
    const DEST_XYZW: u32 = 0b1111;

    fn vec_op2(op2: u32, dest: u32, ft: u32, fs: u32) -> u32 {
        (0x12 << 26)
            | (1 << 25)
            | (dest << 21)
            | (ft << 16)
            | (fs << 11)
            | ((op2 >> 2) << 6)
            | 0x3c
            | (op2 & 3)
    }

    fn quad(v: [f32; 4]) -> u128 {
        v.iter()
            .enumerate()
            .fold(0, |acc, (i, x)| acc | (x.to_bits() as u128) << (32 * i))
    }

    fn run(words: &[u32], cpu: &mut Cpu) {
        let mut mem = Memory::new();
        for (i, w) in words.iter().enumerate() {
            mem.write_u32(0x1000 + 4 * i as u32, *w).unwrap();
        }
        cpu.jump_to(0x1000);
        for _ in words {
            cpu.step(&mut mem).unwrap();
        }
    }

    #[test]
    fn fmac_ops_set_mac_sign_and_zero_flags() {
        let op = |dest: u32, ft: u32, fs: u32, fd: u32, funct: u32| {
            (0x12 << 26) | (1 << 25) | (dest << 21) | (ft << 16) | (fs << 11) | (fd << 6) | funct
        };
        // cfc2 t1, vi17
        let cfc2 = (0x12 << 26) | (0x02 << 21) | (9 << 16) | (17 << 11);
        let mut cpu = Cpu::default();
        cpu.vf[3] = quad([1.0, 1.0, 3.0, 0.0]);
        cpu.vf[4] = quad([1.0, 2.0, 1.0, 0.0]);
        // VSUB.xyzw vf5, vf3, vf4: (0, -1, 2, 0).
        run(&[op(DEST_XYZW, 4, 3, 5, 0x2c), cfc2], &mut cpu);
        // Sign: y (bit 6). Zero: x (bit 3) and w (bit 0).
        assert_eq!(cpu.r(9), 0b0100_1001);
        // VMAXx leaves them; VSUB.xy clears z and w.
        run(&[op(DEST_XYZW, 4, 3, 6, 0x10), cfc2], &mut cpu);
        assert_eq!(cpu.r(9), 0b0100_1001);
        run(&[op(0b1100, 4, 3, 5, 0x2c), cfc2], &mut cpu);
        assert_eq!(cpu.r(9), 0b0100_1000);
        // VMSUBw.xyzw vf5, vf3, vf4w (ACC - vf3 * vf4.w) with ACC = 0 and
        // vf4.w = -1: (1, 1, 3, 0), all signs clear, w zero.
        cpu.vf[4] = quad([1.0, 2.0, 1.0, -1.0]);
        run(&[op(DEST_XYZW, 4, 3, 5, 0x0f), cfc2], &mut cpu);
        assert_eq!(cpu.r(9), 0b0000_0001);
    }

    #[test]
    fn vdiv_sets_q() {
        // VDIV Q, vf1x, vf2y: fsf = x (0), ftf = y (1).
        let w = vec_op2(0x38, 0, 2, 1) | (1 << 23);
        let mut cpu = Cpu::default();
        cpu.vf[1] = quad([6.0, 0.0, 0.0, 0.0]);
        cpu.vf[2] = quad([0.0, 4.0, 0.0, 0.0]);
        run(&[w], &mut cpu);
        assert_eq!(f32::from_bits(cpu.vi[VI_Q]), 1.5);
    }

    #[test]
    fn vclipw_flags_shift_in() {
        let w = vec_op2(0x1f, DEST_XYZ, 2, 1);
        let mut cpu = Cpu::default();
        cpu.vf[1] = quad([2.0, -3.0, 0.5, 0.0]);
        cpu.vf[2] = quad([0.0, 0.0, 0.0, -1.0]); // |w| = 1
        run(&[w, w], &mut cpu);
        // +x (bit 0) and -y (bit 3) each time; the first judgement shifted up 6.
        assert_eq!(cpu.vi[VI_CLIP], (0b1001 << 6) | 0b1001);
    }

    #[test]
    fn vmr32_rotates_and_respects_dest() {
        let w = vec_op2(0x31, DEST_XYZ, 4, 3); // VMR32.xyz vf4, vf3
        let mut cpu = Cpu::default();
        cpu.vf[3] = quad([1.0, 2.0, 3.0, 4.0]);
        cpu.vf[4] = quad([9.0, 9.0, 9.0, 9.0]);
        run(&[w], &mut cpu);
        assert_eq!(cpu.vf[4], quad([2.0, 3.0, 4.0, 9.0]));
        let w = vec_op2(0x31, DEST_XYZW, 0, 3); // writes to vf0 are ignored
        run(&[w], &mut cpu);
        assert_eq!(cpu.vf[0], VF00);
    }

    #[test]
    fn ctc2_q_feeds_vmulq() {
        // ctc2 t0, vi22 ; VMULq.xyzw vf5, vf3, Q
        let ctc2 = (0x12 << 26) | (0x06 << 21) | (8 << 16) | (22 << 11);
        let vmulq = (0x12 << 26) | (1 << 25) | (DEST_XYZW << 21) | (3 << 11) | (5 << 6) | 0x1c;
        let mut cpu = Cpu::default();
        cpu.set(8, 0.5f32.to_bits() as u64);
        cpu.vf[3] = quad([2.0, 4.0, -8.0, 16.0]);
        run(&[ctc2, vmulq], &mut cpu);
        assert_eq!(cpu.vf[5], quad([1.0, 2.0, -4.0, 8.0]));
    }

    #[test]
    fn mult_writes_rd_and_lo() {
        // mult v0, a0, a1 (R5900 three-operand form)
        let w = (4 << 21) | (5 << 16) | (2 << 11) | 0x18;
        let mut cpu = Cpu::default();
        cpu.set(4, (-3i64) as u64);
        cpu.set(5, 7);
        run(&[w], &mut cpu);
        assert_eq!(cpu.r(2) as i64, -21);
        assert_eq!(cpu.lo[0] as i64, -21);
        assert_eq!(cpu.hi[0] as i64, -1);
    }

    #[test]
    fn branch_delay_slot_executes() {
        // beq zero, zero, +2 ; addiu v0, zero, 1 (delay slot) ; addiu v0, zero, 2 (skipped) ; addiu v1, zero, 3
        let words = [0x1000_0002, 0x2402_0001, 0x2402_0002, 0x2403_0003];
        let mut cpu = Cpu::default();
        let mut mem = Memory::new();
        for (i, w) in words.iter().enumerate() {
            mem.write_u32(0x1000 + 4 * i as u32, *w).unwrap();
        }
        cpu.jump_to(0x1000);
        for _ in 0..3 {
            cpu.step(&mut mem).unwrap();
        }
        assert_eq!(cpu.r(2), 1);
        assert_eq!(cpu.r(3), 3);
    }

    #[test]
    fn fpu_registers_keep_integer_bits() {
        let mut cpu = Cpu::default();
        // cvt.w.s f1,f2 with f2 = 3.99: f1 holds the integer 3.
        cpu.fset(2, Ps2F32::from_f32_bits(3.99));
        run(&[0x4600_1064], &mut cpu);
        assert_eq!(cpu.fpr[1], 3);
        // cvt.s.w f1,f2 with f2 = integer 5: f1 = 5.0.
        cpu.fpr[2] = 5;
        run(&[0x4680_1060], &mut cpu);
        assert_eq!(cpu.fpr[1], 5.0f32.to_bits());
        // min.s f1,f2,f3 copies the chosen operand's raw bits.
        cpu.fpr[2] = 0x0000_0001;
        cpu.fpr[3] = 1.0f32.to_bits();
        run(&[0x4603_1069], &mut cpu);
        assert_eq!(cpu.fpr[1], 0x0000_0001);
        // Signed zeros: max(+0,-0) = +0, min(-0,+0) = -0.
        cpu.fpr[2] = 0;
        cpu.fpr[3] = 0x8000_0000;
        run(&[0x4603_1068], &mut cpu); // max.s f1,f2,f3
        assert_eq!(cpu.fpr[1], 0);
        cpu.fpr[2] = 0x8000_0000;
        cpu.fpr[3] = 0;
        run(&[0x4603_1069], &mut cpu); // min.s f1,f2,f3
        assert_eq!(cpu.fpr[1], 0x8000_0000);
    }

    #[test]
    fn vu_integer_conversions_keep_small_ints() {
        let mut cpu = Cpu::default();
        cpu.vf[1] = quad([3.99, -2.5, 0.0, 100.0]);
        run(&[vec_op2(0x14, DEST_XYZW, 2, 1)], &mut cpu); // vftoi0 vf2,vf1
        assert_eq!(raw_lanes(cpu.vf[2]), [3, (-2i32) as u32, 0, 100]);
        run(&[vec_op2(0x10, DEST_XYZW, 3, 2)], &mut cpu); // vitof0 vf3,vf2
        assert_eq!(cpu.vf[3], quad([3.0, -2.0, 0.0, 100.0]));
        cpu.vf[4] = 0x0000_0001;
        run(&[vec_op2(0x30, DEST_XYZW, 5, 4)], &mut cpu); // vmove vf5,vf4
        assert_eq!(cpu.vf[5], 1);
    }
}
