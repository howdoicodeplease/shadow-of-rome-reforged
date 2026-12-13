//! `ee-oracle`: runs original Shadow of Rome functions from the user's own
//! retail ELF on an R5900 interpreter, so ported Rust functions can be
//! compared against the original machine code bit for bit.
//!
//! The ELF is never shipped or embedded. Tests that need it read the path
//! from the `SOR_ELF` environment variable and skip when it is unset.

#![forbid(unsafe_code)]

pub mod cpu;
pub mod decode;
pub mod elf;
pub mod mem;

use std::collections::BTreeMap;
use std::fmt;

use sor_ps2::Ps2F32;

pub mod boundary;
pub mod graph;
pub mod hle;

pub use cpu::{Cpu, Trap};
pub use decode::{decode, Op};
pub use elf::{Elf, ElfError};
pub use hle::{Site, Stub, StubCtx};
pub use mem::{Io, MemFault, Memory, Write};

/// `$ra` value for a top-level call. When the function returns here the
/// call ends. Nothing is mapped at this address.
pub const RETURN_SENTINEL: u32 = 0xFFFF_FFF0;
/// Stack pointer for calls: high in main RAM, below the 32 MB top.
pub const STACK_TOP: u32 = 0x01FF_0000;

/// Stack argument slots a [`CallRecord`] keeps: 16 covers the widest call
/// in the game (24 integer arguments, 8 in registers).
pub const STACK_ARG_SLOTS: usize = 16;
/// The region below [`STACK_TOP`] that calls use for frames. Stores here are
/// frame-local (saved registers, spills, locals) and are left out by
/// [`CallOutcome::visible_writes`].
pub const STACK_SIZE: u32 = 0x0010_0000;
/// Free RAM above the game's `.bss` for test data (16 MB in).
pub const SCRATCH_BASE: u32 = 0x0100_0000;

/// True for an address in the call stack region.
pub fn is_stack(addr: u32) -> bool {
    (STACK_TOP - STACK_SIZE..STACK_TOP).contains(&(addr & 0x0FFF_FFFF))
}

/// How a traced call was handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallKind {
    /// Original code ran.
    Executed,
    /// A stub at the entry address ran instead.
    Stubbed,
    /// A syscall stub ran; `target` holds the syscall number.
    Syscall,
}

/// Results at a traced call's return.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ret {
    pub v0: u128,
    pub f0: Ps2F32,
}

/// One call made during [`Machine::run`], in the order the calls started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallRecord {
    /// 1 for a call made by the function under test, 2 for its callees'
    /// calls, and so on.
    pub depth: u32,
    /// Address of the `jal`/`jalr`, or of the `syscall`. `None` when the
    /// entry was reached another way (a tail `j`, or the top-level call).
    pub site: Option<u32>,
    /// Entry address, or the syscall number for [`CallKind::Syscall`].
    pub target: u32,
    pub kind: CallKind,
    /// `$sp` at entry.
    pub sp: u32,
    /// a0-a3, t0-t3 at entry.
    pub int_args: [u64; 8],
    /// The stack argument slots (arguments 9-24) at entry: enough for the
    /// game's widest call, Spr_trans_sub's 24 arguments.
    pub stack_args: [u64; STACK_ARG_SLOTS],
    /// f12-f19 at entry.
    pub float_args: [Ps2F32; 8],
    /// `None` if the call had not returned when the run ended.
    pub ret: Option<Ret>,
}

impl CallRecord {
    /// Integer argument `i`: registers, then stack slots.
    pub fn arg(&self, i: usize) -> Option<u64> {
        if i < 8 {
            Some(self.int_args[i])
        } else {
            self.stack_args.get(i - 8).copied()
        }
    }
}

#[derive(Debug, Clone)]
pub struct CallOutcome {
    /// Integer result (`$v0`, full 128 bits).
    pub v0: u128,
    /// Float result (`$f0`) as a float.
    pub f0: Ps2F32,
    /// `$f0` as raw bits (differs from `f0` only for denormal patterns or
    /// non-float data).
    pub f0_bits: u32,
    pub steps: u64,
    /// Every store the call made, callees and stubs included, in order.
    pub writes: Vec<Write>,
    /// Every call made, when [`Machine::trace_calls`] is on.
    pub calls: Vec<CallRecord>,
}

impl CallOutcome {
    /// Stores outside the call stack: the effects a port must reproduce.
    pub fn visible_writes(&self) -> Vec<Write> {
        self.writes
            .iter()
            .copied()
            .filter(|w| !is_stack(w.addr))
            .collect()
    }

    /// Calls made directly by the function under test.
    pub fn direct_calls(&self) -> impl Iterator<Item = &CallRecord> {
        self.calls.iter().filter(|c| c.depth == 1)
    }
}

/// A run that stopped on a trap, with what had happened so far.
#[derive(Debug, Clone)]
pub struct Failure {
    pub trap: Trap,
    pub steps: u64,
    /// Open calls, innermost first: (entry, call site).
    pub backtrace: Vec<(u32, Option<u32>)>,
    pub calls: Vec<CallRecord>,
    pub writes: Vec<Write>,
}

fn entry_name(addr: u32) -> String {
    match boundary::by_addr(addr) {
        Some(e) => format!("{addr:#08x} {}", e.name),
        None => format!("{addr:#08x}"),
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "trap after {} steps: {:x?}", self.steps, self.trap)?;
        if self.backtrace.is_empty() {
            return Ok(());
        }
        writeln!(f, "open calls (innermost first):")?;
        for (entry, site) in &self.backtrace {
            match site {
                Some(s) => writeln!(f, "  {} called from {s:#08x}", entry_name(*entry))?,
                None => writeln!(f, "  {}", entry_name(*entry))?,
            }
        }
        Ok(())
    }
}

/// A loaded game image plus CPU state.
#[derive(Clone)]
pub struct Machine {
    pub cpu: Cpu,
    pub mem: Memory,
    pub gp: u32,
    /// Stubs by entry address.
    pub stubs: BTreeMap<u32, Stub>,
    /// Stubs by syscall number (`$v1`).
    pub syscalls: BTreeMap<i32, Stub>,
    /// Entry points that trap with [`Trap::Boundary`] when reached without a
    /// stub. Starts as every guarded entry of [`boundary::ENTRIES`].
    pub guarded: BTreeMap<u32, &'static str>,
    /// Record every call in [`CallOutcome::calls`]. On by default.
    pub trace_calls: bool,
    /// Called before each instruction the interpreter executes (stubs and
    /// syscall stubs are not instructions), with the call depth (1 = the
    /// function [`Machine::run`] was asked to run). For tracing tools such
    /// as `port-check triage`; `None` by default, and it changes nothing
    /// about the run.
    pub step_hook: Option<StepHook>,
}

/// See [`Machine::step_hook`].
pub type StepHook = std::sync::Arc<std::sync::Mutex<dyn FnMut(&Cpu, &Memory, u32) + Send>>;

/// Arguments for one call, following the EE's EABI: integers in a0-a3 then
/// t0-t3, then 8-byte stack slots from `$sp` upward; floats in f12-f19.
#[derive(Debug, Clone, Default)]
pub struct Args {
    pub int: Vec<u64>,
    pub float: Vec<Ps2F32>,
}

impl Args {
    pub fn ints(int: &[u64]) -> Args {
        Args {
            int: int.to_vec(),
            float: Vec::new(),
        }
    }
}

/// Open call on the shadow stack.
struct Frame {
    ret: u32,
    sp: u32,
    entry: u32,
    site: Option<u32>,
    record: Option<usize>,
}

impl Machine {
    pub fn from_elf_bytes(bytes: &[u8]) -> Result<Machine, ElfError> {
        let elf = Elf::parse(bytes)?;
        let mut mem = Memory::new();
        for seg in &elf.segments {
            let in_ram = seg
                .vaddr
                .checked_add(seg.mem_size)
                .is_some_and(|end| end <= mem::RAM_SIZE);
            if !in_ram {
                mem.map_extra(seg.vaddr, seg.mem_size);
            }
            mem.load_bytes(seg.vaddr, &seg.file_bytes)
                .map_err(|f| ElfError(format!("cannot load segment at {:#x}: {f:?}", f.addr)))?;
        }
        let gp = elf
            .gp
            .ok_or_else(|| ElfError("no .reginfo gp value".into()))?;
        let guarded = boundary::ENTRIES
            .iter()
            .filter(|e| e.kind.guarded())
            .map(|e| (e.addr, e.name))
            .collect();
        Ok(Machine {
            cpu: Cpu::default(),
            mem,
            gp,
            stubs: BTreeMap::new(),
            syscalls: BTreeMap::new(),
            guarded,
            trace_calls: true,
            step_hook: None,
        })
    }

    /// A machine over prepared memory, with no guards: for unit tests of the
    /// interpreter itself.
    pub fn with_memory(mem: Memory, gp: u32) -> Machine {
        Machine {
            cpu: Cpu::default(),
            mem,
            gp,
            stubs: BTreeMap::new(),
            syscalls: BTreeMap::new(),
            guarded: BTreeMap::new(),
            trace_calls: true,
            step_hook: None,
        }
    }

    /// Replace the routine at `addr`.
    pub fn stub(&mut self, addr: u32, stub: Stub) {
        self.stubs.insert(addr, stub);
    }

    /// Replace a boundary routine by its name in [`boundary::ENTRIES`].
    ///
    /// # Panics
    /// When no entry has that name.
    pub fn stub_named(&mut self, name: &str, stub: Stub) -> u32 {
        let e =
            boundary::by_name(name).unwrap_or_else(|| panic!("no boundary entry named {name:?}"));
        self.stub(e.addr, stub);
        e.addr
    }

    /// Replace one kernel call by number.
    pub fn stub_syscall(&mut self, number: i32, stub: Stub) {
        self.syscalls.insert(number, stub);
    }

    /// Call the function at `addr` and run until it returns.
    pub fn call(&mut self, addr: u32, args: &Args, max_steps: u64) -> Result<CallOutcome, Trap> {
        self.run(addr, args, max_steps).map_err(|f| f.trap)
    }

    fn record(&self, depth: u32, site: Option<u32>, target: u32, kind: CallKind) -> CallRecord {
        let cpu = &self.cpu;
        let sp = cpu.r32(29);
        let mut stack_args = [0u64; STACK_ARG_SLOTS];
        for (i, slot) in stack_args.iter_mut().enumerate() {
            let a = sp.wrapping_add(hle::STACK_SLOT * i as u32);
            *slot = self.mem.read(a, 8).map(|v| v as u64).unwrap_or(0);
        }
        CallRecord {
            depth,
            site,
            target,
            kind,
            sp,
            int_args: hle::INT_ARG_REGS.map(|r| cpu.r(r)),
            stack_args,
            float_args: std::array::from_fn(|i| cpu.fv(hle::FLOAT_ARG_BASE + i)),
            ret: None,
        }
    }

    fn ret_now(&self) -> Ret {
        Ret {
            v0: self.cpu.gpr[2],
            f0: self.cpu.fv(0),
        }
    }

    /// Call the function at `addr` and run until it returns, with stubs,
    /// guards and call tracing. On a trap, the [`Failure`] says where.
    pub fn run(&mut self, addr: u32, args: &Args, max_steps: u64) -> Result<CallOutcome, Failure> {
        assert!(
            args.float.len() <= 8,
            "more than 8 float arguments: the game never passes floats on the stack"
        );
        self.mem.log = None;
        let n_stack = args.int.len().saturating_sub(hle::INT_ARG_REGS.len()) as u32;
        let sp = STACK_TOP - (n_stack * hle::STACK_SLOT).next_multiple_of(16);
        for (i, &v) in args.int.iter().enumerate() {
            match hle::INT_ARG_REGS.get(i) {
                Some(&r) => self.cpu.set(r, v),
                None => {
                    let slot = sp + hle::STACK_SLOT * (i - hle::INT_ARG_REGS.len()) as u32;
                    self.mem.write(slot, 8, v as u128).expect("stack is in RAM");
                }
            }
        }
        for (i, &v) in args.float.iter().enumerate() {
            self.cpu.fset(hle::FLOAT_ARG_BASE + i, v);
        }
        self.cpu.set(28, self.gp as i32 as i64 as u64);
        self.cpu.set(29, sp as u64);
        self.cpu.set(31, RETURN_SENTINEL as i32 as i64 as u64);
        self.cpu.jump_to(addr);
        self.cpu.steps = 0;
        self.mem.log = Some(Vec::new());

        let mut calls: Vec<CallRecord> = Vec::new();
        let mut frames: Vec<Frame> = Vec::new();
        // Site of a jal/jalr whose delay slot is the next instruction.
        let mut delay_of_call: Option<u32> = None;
        // Site of the call whose target is the current pc.
        let mut arrived_from: Option<u32> = None;

        let result: Result<(), Trap> = loop {
            let pc = self.cpu.pc;
            while frames
                .last()
                .is_some_and(|f| f.ret == pc && f.sp == self.cpu.r32(29))
            {
                let f = frames.pop().expect("checked");
                if let Some(i) = f.record {
                    calls[i].ret = Some(self.ret_now());
                }
            }
            if pc == RETURN_SENTINEL {
                break Ok(());
            }
            if self.cpu.steps >= max_steps {
                break Err(Trap::StepLimit { pc });
            }
            let site = arrived_from.take();
            let depth = frames.len() as u32 + 1;

            if let Some(stub) = self.stubs.get(&pc).cloned() {
                let idx = self.trace_calls.then(|| {
                    calls.push(self.record(depth, site, pc, CallKind::Stubbed));
                    calls.len() - 1
                });
                let mut ctx = StubCtx {
                    cpu: &mut self.cpu,
                    mem: &mut self.mem,
                    site: Site::Entry(pc),
                };
                if let Err(t) = stub.run(&mut ctx) {
                    break Err(t);
                }
                if let Some(i) = idx {
                    calls[i].ret = Some(self.ret_now());
                }
                let ra = self.cpu.r32(31);
                self.cpu.jump_to(ra);
                self.cpu.steps += 1;
                continue;
            }
            if let Some(&name) = self.guarded.get(&pc) {
                break Err(Trap::Boundary {
                    entry: pc,
                    name,
                    ra: self.cpu.r32(31),
                });
            }
            if let Some(site) = site {
                let record = self.trace_calls.then(|| {
                    calls.push(self.record(depth, Some(site), pc, CallKind::Executed));
                    calls.len() - 1
                });
                frames.push(Frame {
                    ret: site.wrapping_add(8),
                    sp: self.cpu.r32(29),
                    entry: pc,
                    site: Some(site),
                    record,
                });
            }

            let is_call = matches!(
                self.mem.read_u32(pc).ok().and_then(decode),
                Some(Op::Jal | Op::Jalr)
            );
            let in_delay_of = delay_of_call.take();
            if let Some(hook) = &self.step_hook {
                let mut hook = hook.lock().unwrap_or_else(|e| e.into_inner());
                (*hook)(&self.cpu, &self.mem, depth);
            }
            match self.cpu.step(&mut self.mem) {
                Ok(()) => {}
                Err(Trap::Syscall { pc: at, number }) => {
                    let Some(stub) = self.syscalls.get(&number).cloned() else {
                        break Err(Trap::Syscall { pc: at, number });
                    };
                    let idx = self.trace_calls.then(|| {
                        calls.push(self.record(depth, Some(at), number as u32, CallKind::Syscall));
                        calls.len() - 1
                    });
                    let mut ctx = StubCtx {
                        cpu: &mut self.cpu,
                        mem: &mut self.mem,
                        site: Site::Syscall { pc: at, number },
                    };
                    if let Err(t) = stub.run(&mut ctx) {
                        break Err(t);
                    }
                    if let Some(i) = idx {
                        calls[i].ret = Some(self.ret_now());
                    }
                    self.cpu.jump_to(at.wrapping_add(4));
                    self.cpu.steps += 1;
                }
                Err(t) => break Err(t),
            }
            if is_call {
                delay_of_call = Some(pc);
            }
            if in_delay_of.is_some() {
                arrived_from = in_delay_of;
            }
        };

        let writes = self.mem.log.take().unwrap_or_default();
        match result {
            Ok(()) => Ok(CallOutcome {
                v0: self.cpu.gpr[2],
                f0: self.cpu.fv(0),
                f0_bits: self.cpu.fpr[0],
                steps: self.cpu.steps,
                writes,
                calls,
            }),
            Err(trap) => {
                let mut backtrace: Vec<(u32, Option<u32>)> =
                    frames.iter().rev().map(|f| (f.entry, f.site)).collect();
                backtrace.push((addr, None));
                Err(Failure {
                    trap,
                    steps: self.cpu.steps,
                    backtrace,
                    calls,
                    writes,
                })
            }
        }
    }
}

/// Static decode coverage of one function.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Coverage {
    pub words: u32,
    pub undecodable: u32,
    /// VU0 vector instructions the interpreter cannot execute.
    pub vector_ops: u32,
}

impl Coverage {
    /// True when every instruction decodes and executes.
    pub fn runnable(&self) -> bool {
        self.undecodable == 0 && self.vector_ops == 0
    }
}

pub fn coverage(mem: &Memory, addr: u32, size: u32) -> Result<Coverage, MemFault> {
    let mut c = Coverage::default();
    let mut probe = Cpu::default();
    for i in (0..size).step_by(4) {
        let w = mem.read_u32(addr + i)?;
        c.words += 1;
        match decode(w) {
            None => c.undecodable += 1,
            Some(Op::Cop2Vector) if !probe.cop2_vector(w) => c.vector_ops += 1,
            Some(_) => {}
        }
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine(words: &[(u32, u32)]) -> Machine {
        let mut mem = Memory::new();
        for &(a, w) in words {
            mem.write_u32(a, w).unwrap();
        }
        Machine::with_memory(mem, 0)
    }

    const NOP: u32 = 0;
    const JR_RA: u32 = 0x03E0_0008;

    /// 0x1000: calls 0x2000 (a0 set in the delay slot), then 0x3000 with
    /// the result, and returns what 0x3000 returned.
    fn caller() -> Vec<(u32, u32)> {
        vec![
            (0x1000, 0x27BD_FFF0), // addiu sp,sp,-16
            (0x1004, 0xFFBF_0000), // sd ra,0(sp)
            (0x1008, 0x0C00_0800), // jal 0x2000
            (0x100C, 0x2404_0005), //  addiu a0,zero,5
            (0x1010, 0x0C00_0C00), // jal 0x3000
            (0x1014, 0x0040_2025), //  or a0,v0,zero
            (0x1018, 0xDFBF_0000), // ld ra,0(sp)
            (0x101C, JR_RA),
            (0x1020, 0x27BD_0010), //  addiu sp,sp,16
            (0x2000, JR_RA),
            (0x2004, 0x2482_0001), //  addiu v0,a0,1
            (0x3000, 0x0000_000D), // break: must never run
        ]
    }

    #[test]
    fn stack_arguments_use_8_byte_slots_from_sp() {
        let mut m = machine(&[
            (0x1000, 0xDFA2_0000), // ld v0,0(sp)
            (0x1004, 0xDFA3_0008), // ld v1,8(sp)
            (0x1008, JR_RA),
            (0x100C, 0x0043_102D), //  daddu v0,v0,v1
        ]);
        let args = Args::ints(&[1, 2, 3, 4, 5, 6, 7, 8, 0x1_0000_0009, 0x40]);
        let out = m.call(0x1000, &args, 100).unwrap();
        assert_eq!(out.v0 as u64, 0x1_0000_0049);
        assert!(out.writes.is_empty(), "argument setup is not logged");
    }

    #[test]
    fn call_record_keeps_sixteen_stack_slots() {
        let mut m = machine(&[
            (0x1000, 0x27BD_FF70), // addiu sp,sp,-0x90
            (0x1004, 0xFFBF_0080), // sd ra,0x80(sp)
            (0x1008, 0x2402_0077), // addiu v0,zero,0x77
            (0x100C, 0xFFA2_0020), // sd v0,0x20(sp): slot 4
            (0x1010, 0xFFA2_0078), // sd v0,0x78(sp): slot 15
            (0x1014, 0x0C00_0800), // jal 0x2000
            (0x1018, 0x0000_0000), //  nop
            (0x101C, 0xDFBF_0080), // ld ra,0x80(sp)
            (0x1020, JR_RA),
            (0x1024, 0x27BD_0090), //  addiu sp,sp,0x90
            (0x2000, JR_RA),
            (0x2004, 0x0000_0000),
        ]);
        let out = m.call(0x1000, &Args::default(), 100).unwrap();
        let c = &out.calls[0];
        assert_eq!((c.stack_args[4], c.stack_args[15]), (0x77, 0x77));
        assert_eq!((c.arg(12), c.arg(23), c.arg(24)), (Some(0x77), Some(0x77), None));
    }

    #[test]
    fn trace_records_args_after_delay_slot_and_stub_replaces_callee() {
        let mut m = machine(&caller());
        m.stub(
            0x3000,
            Stub::func(|ctx| {
                let a = ctx.arg(0)? as i64;
                ctx.ret(a * 100);
                Ok(())
            }),
        );
        let out = m.call(0x1000, &Args::default(), 100).unwrap();
        assert_eq!(out.v0 as u64, 600);
        assert_eq!(out.calls.len(), 2);
        let (a, b) = (&out.calls[0], &out.calls[1]);
        assert_eq!(
            (a.depth, a.site, a.target, a.kind),
            (1, Some(0x1008), 0x2000, CallKind::Executed)
        );
        assert_eq!(a.int_args[0], 5);
        assert_eq!(a.ret.map(|r| r.v0 as u64), Some(6));
        assert_eq!(
            (b.depth, b.site, b.target, b.kind),
            (1, Some(0x1010), 0x3000, CallKind::Stubbed)
        );
        assert_eq!(b.int_args[0], 6);
        assert_eq!(b.ret.map(|r| r.v0 as u64), Some(600));
        assert_eq!(out.writes.len(), 1, "only the saved ra");
        assert!(out.visible_writes().is_empty());
    }

    #[test]
    fn guarded_entry_traps_with_backtrace() {
        let mut m = machine(&caller());
        m.guarded.insert(0x3000, "Hardware");
        let f = m.run(0x1000, &Args::default(), 100).unwrap_err();
        assert_eq!(
            f.trap,
            Trap::Boundary {
                entry: 0x3000,
                name: "Hardware",
                ra: 0x1018
            }
        );
        assert_eq!(f.backtrace, vec![(0x1000, None)]);
        assert_eq!(f.calls.len(), 1);
        assert!(f.to_string().contains("Hardware"));
    }

    #[test]
    fn nested_calls_get_depth_and_returns() {
        let mut w = caller();
        // Make 0x2000 call 0x2100 (returns 40) and add a0.
        w.retain(|&(a, _)| !(0x2000..=0x2004).contains(&a));
        w.extend([
            (0x2000, 0x27BD_FFF0), // addiu sp,sp,-16
            (0x2004, 0xFFBF_0000), // sd ra,0(sp)
            (0x2008, 0x0C00_0840), // jal 0x2100
            (0x200C, 0x0080_8025), //  or s0,a0,zero
            (0x2010, 0x0050_102D), // daddu v0,v0,s0
            (0x2014, 0xDFBF_0000), // ld ra,0(sp)
            (0x2018, JR_RA),
            (0x201C, 0x27BD_0010), //  addiu sp,sp,16
            (0x2100, JR_RA),
            (0x2104, 0x2402_0028), //  addiu v0,zero,40
        ]);
        let mut m = machine(&w);
        m.stub(0x3000, Stub::Return(-1));
        let out = m.call(0x1000, &Args::default(), 100).unwrap();
        let shape: Vec<_> = out
            .calls
            .iter()
            .map(|c| (c.depth, c.target, c.ret.map(|r| r.v0 as i64)))
            .collect();
        assert_eq!(
            shape,
            vec![
                (1, 0x2000, Some(45)),
                (2, 0x2100, Some(40)),
                (1, 0x3000, Some(-1))
            ]
        );
        assert_eq!(out.direct_calls().count(), 2);
        assert_eq!(out.v0 as i64, -1);
    }

    #[test]
    fn syscall_stub_by_number() {
        let words = [
            (0x4000, 0x2403_0042), // addiu v1,zero,0x42
            (0x4004, 0x0000_000C), // syscall
            (0x4008, JR_RA),
            (0x400C, NOP),
        ];
        let mut m = machine(&words);
        let e = m.call(0x4000, &Args::default(), 100).unwrap_err();
        assert_eq!(
            e,
            Trap::Syscall {
                pc: 0x4004,
                number: 0x42
            }
        );
        m.stub_syscall(0x42, Stub::Return(7));
        let out = m.call(0x4000, &Args::ints(&[3]), 100).unwrap();
        assert_eq!(out.v0, 7);
        assert_eq!(out.calls[0].kind, CallKind::Syscall);
        assert_eq!(out.calls[0].target, 0x42);
        assert_eq!(out.calls[0].int_args[0], 3);
    }

    #[test]
    fn stack_region_classification() {
        assert!(is_stack(STACK_TOP - 8));
        assert!(is_stack(0x2000_0000 | (STACK_TOP - 8)));
        assert!(!is_stack(STACK_TOP));
        assert!(!is_stack(SCRATCH_BASE));
    }
}
