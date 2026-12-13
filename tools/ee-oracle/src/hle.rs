//! Stubs: Rust code that stands in for an original routine or a syscall.
//!
//! A stub replaces a whole routine at its entry address: when execution
//! arrives there (by `jal`, `jalr` or a tail `j`), the stub runs instead and
//! control returns to `$ra`. A syscall stub replaces one kernel call by its
//! number (`$v1`) and returns to the instruction after the `syscall`.
//!
//! Stubs exist for the boundaries the interpreter cannot cross: the kernel,
//! DMA, the GS, the IOP (SIF, CD, memory card, sound). They are also how a
//! test isolates a non-leaf function from a callee: stub the callee with the
//! port's version or with a recorder, and compare what the function passed
//! to it in the call trace.
//!
//! Stores a stub makes through [`StubCtx::mem`] are logged like any other
//! store.

use std::fmt;
use std::rc::Rc;

use sor_ps2::Ps2F32;

use crate::cpu::{Cpu, Trap};
use crate::mem::Memory;

/// Integer argument registers in EABI order: a0-a3, then t0-t3.
pub const INT_ARG_REGS: [usize; 8] = [4, 5, 6, 7, 8, 9, 10, 11];
/// Float arguments are in f12-f19.
pub const FLOAT_ARG_BASE: usize = 12;
/// Integer arguments past the eighth are passed on the stack in 8-byte
/// slots starting at `$sp` (no home area for register arguments). Verified
/// on SLES_529.50: callees read the ninth argument at `frame + 0` and the
/// tenth at `frame + 8` with `ld`/`lw`/`lhu`/`lbu` (e.g. Spr_trans_sub
/// 0x335b90 reads slots 0..=15).
pub const STACK_SLOT: u32 = 8;

/// Integer argument `i` (0-based) of a call that has just arrived at its
/// entry: registers for the first eight, the caller's stack slots after.
pub fn int_arg(cpu: &Cpu, mem: &Memory, i: usize) -> Result<u64, Trap> {
    if i < INT_ARG_REGS.len() {
        return Ok(cpu.r(INT_ARG_REGS[i]));
    }
    let addr = cpu
        .r32(29)
        .wrapping_add(STACK_SLOT * (i - INT_ARG_REGS.len()) as u32);
    mem.read(addr, 8)
        .map(|v| v as u64)
        .map_err(|fault| Trap::Mem { pc: cpu.pc, fault })
}

/// Where a stub was entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    /// A routine's entry address.
    Entry(u32),
    /// A `syscall` instruction at `pc` with this number.
    Syscall { pc: u32, number: i32 },
}

/// What a stub can see and change.
pub struct StubCtx<'a> {
    pub cpu: &'a mut Cpu,
    pub mem: &'a mut Memory,
    pub site: Site,
}

impl StubCtx<'_> {
    /// Integer argument `i`, from registers or the stack.
    pub fn arg(&self, i: usize) -> Result<u64, Trap> {
        int_arg(self.cpu, self.mem, i)
    }

    /// Integer argument `i` as a 32-bit guest pointer or `int`.
    pub fn arg32(&self, i: usize) -> Result<u32, Trap> {
        self.arg(i).map(|v| v as u32)
    }

    /// Float argument `i` (f12 + i).
    pub fn farg(&self, i: usize) -> Ps2F32 {
        self.cpu.fv(FLOAT_ARG_BASE + i)
    }

    /// Set the integer result (`$v0`), sign-extending a 32-bit value the way
    /// the EE does.
    pub fn ret(&mut self, v: i64) {
        self.cpu.set(2, v as u64);
    }

    /// Set the float result (`$f0`).
    pub fn ret_f(&mut self, v: Ps2F32) {
        self.cpu.fset(0, v);
    }
}

type StubFn = dyn Fn(&mut StubCtx<'_>) -> Result<(), Trap>;

/// Replacement behaviour for a routine or syscall.
#[derive(Clone)]
pub enum Stub {
    /// Return at once with `$v0` set (sign-extended).
    Return(i64),
    /// Return at once with `$f0` set.
    ReturnF(Ps2F32),
    /// Arbitrary Rust. Use `Cell`/`RefCell` captures to record or count.
    Fn(Rc<StubFn>),
}

impl Stub {
    pub fn func(f: impl Fn(&mut StubCtx<'_>) -> Result<(), Trap> + 'static) -> Stub {
        Stub::Fn(Rc::new(f))
    }

    pub(crate) fn run(&self, ctx: &mut StubCtx<'_>) -> Result<(), Trap> {
        match self {
            Stub::Return(v) => {
                ctx.ret(*v);
                Ok(())
            }
            Stub::ReturnF(v) => {
                ctx.ret_f(*v);
                Ok(())
            }
            Stub::Fn(f) => f(ctx),
        }
    }
}

impl fmt::Debug for Stub {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Stub::Return(v) => write!(f, "Return({v:#x})"),
            Stub::ReturnF(v) => write!(f, "ReturnF({v:?})"),
            Stub::Fn(_) => write!(f, "Fn(..)"),
        }
    }
}
