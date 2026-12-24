//! Mismatch triage: for a failing port, shrink the failing input to a
//! minimal case, trace both sides on it, and report the first place where
//! they part.
//!
//! The pass/fail decision is always [`Checker::check_case`], the same code
//! path as a normal run, so triage never disagrees with the report about
//! whether a case fails. Tracing only adds observation:
//!
//! - **Original:** `ee-oracle`'s step hook sees every instruction. Each
//!   load, store and call made by the function under test (depth 1) is
//!   logged with its pc, and every instruction keeps the registers it
//!   changed.
//! - **Port:** a [`TracingGuest`] wraps the port's guest and logs every
//!   load, store and call with the Rust source line that made it (from a
//!   backtrace, resolved only for the events the report shows).
//!
//! Stack accesses are left out on both sides (the port keeps its locals in
//! its own frame), as in the normal comparison. The streams are then
//! matched event for event: an event matches an equal one on the other side
//! (same kind, address, width and value), in order. What is left unmatched
//! is what one side did and the other did not; the first such store or call
//! is the first divergent effect, and the first unmatched load before it is
//! usually the cause.

use std::backtrace::Backtrace;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ee_oracle::cpu::Cpu;
use ee_oracle::decode::Fields;
use ee_oracle::{decode, is_stack, CallOutcome, CallRecord, Failure, Memory, Op, StepHook};
use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

use crate::check::{describe_case, Checker, Verdict};
use crate::guest::{canonical, PortGuest};
use crate::inputs::{generate, Case};
use crate::sig::{Arg, Signature};
use crate::Port;

/// Port events whose backtrace is captured (capture is cheap, resolution is
/// not; only shown events are resolved).
const MAX_BACKTRACES: usize = 50_000;
/// Original instructions kept for the report.
const MAX_STEPS: usize = 2_000_000;
/// Instructions shown before a divergent original event.
const WINDOW: usize = 8;

// ---------------------------------------------------------------- events

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Load,
    Store,
    Call,
}

impl Kind {
    fn verb(self) -> &'static str {
        match self {
            Kind::Load => "load",
            Kind::Store => "store",
            Kind::Call => "call",
        }
    }
}

/// A load, store or call the port made.
#[derive(Debug)]
pub struct PortEvent {
    pub kind: Kind,
    /// Canonical address, or the call target.
    pub addr: u32,
    pub size: u32,
    pub value: u128,
    pub ints: Vec<u64>,
    pub floats: Vec<u32>,
    bt: Option<Backtrace>,
}

/// A load, store or call made by the original function under test.
#[derive(Debug, Clone)]
pub struct OrigEvent {
    pub kind: Kind,
    pub addr: u32,
    pub size: u32,
    pub value: u128,
    /// Index into [`Trace::steps`] of the instruction that made it.
    pub step: usize,
}

/// One executed original instruction.
#[derive(Debug, Clone)]
pub struct OrigStep {
    pub pc: u32,
    pub word: u32,
    pub depth: u32,
    /// Source operand values before it ran: (register name, value).
    pub operands: Vec<(String, u128)>,
    /// Registers it changed: (name, old, new).
    pub changed: Vec<(String, u128, u128)>,
}

#[derive(Clone)]
struct Snapshot {
    gpr: [u128; 32],
    fpr: [u32; 32],
    hi: u64,
    lo: u64,
}

impl Snapshot {
    fn of(cpu: &Cpu) -> Snapshot {
        Snapshot {
            gpr: cpu.gpr,
            fpr: cpu.fpr,
            hi: cpu.hi[0],
            lo: cpu.lo[0],
        }
    }
    fn changes(&self, cpu: &Cpu) -> Vec<(String, u128, u128)> {
        let mut v = Vec::new();
        for (i, name) in GPR.iter().enumerate().skip(1) {
            if self.gpr[i] != cpu.gpr[i] {
                v.push((format!("${name}"), self.gpr[i], cpu.gpr[i]));
            }
        }
        for i in 0..32 {
            if self.fpr[i] != cpu.fpr[i] {
                v.push((format!("$f{i}"), self.fpr[i].into(), cpu.fpr[i].into()));
            }
        }
        if self.hi != cpu.hi[0] {
            v.push(("hi".into(), self.hi.into(), cpu.hi[0].into()));
        }
        if self.lo != cpu.lo[0] {
            v.push(("lo".into(), self.lo.into(), cpu.lo[0].into()));
        }
        v
    }
}

#[derive(Default)]
struct HookState {
    steps: Vec<OrigStep>,
    events: Vec<OrigEvent>,
    prev: Option<(usize, Snapshot)>,
    pending_store: Option<(usize, u32, u32)>,
    pending_call: Option<(u32, usize)>,
    callees: BTreeSet<u32>,
}

impl HookState {
    fn settle(&mut self, cpu: &Cpu, mem: &Memory) {
        if let Some((i, snap)) = self.prev.take() {
            self.steps[i].changed = snap.changes(cpu);
        }
        if let Some((e, addr, size)) = self.pending_store.take() {
            self.events[e].value = mem.read(addr, size).unwrap_or(0);
        }
    }

    fn on_step(&mut self, cpu: &Cpu, mem: &Memory, depth: u32) {
        self.settle(cpu, mem);
        let call_due = self.pending_call.take();
        if self.steps.len() >= MAX_STEPS {
            return;
        }
        let pc = cpu.pc;
        let word = mem.read_u32(pc).unwrap_or(0);
        let op = decode(word);
        let f = Fields(word);
        let idx = self.steps.len();
        self.steps.push(OrigStep {
            pc,
            word,
            depth,
            operands: op.map(|op| operands(op, f, cpu)).unwrap_or_default(),
            changed: Vec::new(),
        });
        self.prev = Some((idx, Snapshot::of(cpu)));
        if depth == 1 {
            if let Some(op) = op {
                if let Some((store, size)) = mem_op(op) {
                    let mut ea = (cpu.r(f.rs()) as u32).wrapping_add(f.simm() as u32);
                    if size == 16 {
                        ea &= !15;
                    }
                    if !is_stack(ea) {
                        let e = self.events.len();
                        let value = if store {
                            self.pending_store = Some((e, ea, size));
                            0
                        } else {
                            mem.read(ea, size).unwrap_or(0)
                        };
                        self.events.push(OrigEvent {
                            kind: if store { Kind::Store } else { Kind::Load },
                            addr: canonical(ea),
                            size,
                            value,
                            step: idx,
                        });
                    }
                }
                let target = match op {
                    Op::Jal => Some(jump_target(pc, word)),
                    Op::Jalr => Some(cpu.r32(f.rs())),
                    Op::J => Some(jump_target(pc, word)).filter(|t| self.callees.contains(t)),
                    Op::Jr => Some(cpu.r32(f.rs())).filter(|t| self.callees.contains(t)),
                    _ => None,
                };
                if let Some(t) = target {
                    self.pending_call = Some((t, idx));
                }
            }
        }
        // The call happens after its delay slot.
        if let Some((target, step)) = call_due {
            self.events.push(OrigEvent {
                kind: Kind::Call,
                addr: target,
                size: 0,
                value: 0,
                step,
            });
        }
    }
}

/// Collects the original's side while [`ee_oracle::Machine::run`] runs.
pub struct OriginalHook(Arc<Mutex<HookState>>);

impl OriginalHook {
    pub fn hook(&self) -> StepHook {
        let s = Arc::clone(&self.0);
        Arc::new(Mutex::new(move |cpu: &Cpu, mem: &Memory, depth: u32| {
            s.lock()
                .unwrap_or_else(|e| e.into_inner())
                .on_step(cpu, mem, depth);
        }))
    }
}

/// Both sides of one traced case.
#[derive(Default)]
pub struct Trace {
    pub port: Vec<PortEvent>,
    pub orig: Vec<OrigEvent>,
    pub steps: Vec<OrigStep>,
    /// The original's depth-1 calls, with their arguments.
    pub orig_calls: Vec<CallRecord>,
    pub orig_trap: Option<String>,
    /// Last port panic location and message (from the panic hook).
    pub port_panic: Option<String>,
}

impl Trace {
    pub fn original_hook(&mut self, callees: BTreeSet<u32>) -> OriginalHook {
        OriginalHook(Arc::new(Mutex::new(HookState {
            callees,
            ..HookState::default()
        })))
    }

    pub fn finish_original(
        &mut self,
        hook: OriginalHook,
        cpu: &Cpu,
        mem: &Memory,
        run: &Result<CallOutcome, Failure>,
    ) {
        let mut s = hook.0.lock().unwrap_or_else(|e| e.into_inner());
        s.settle(cpu, mem);
        if let Some((target, step)) = s.pending_call.take() {
            s.events.push(OrigEvent {
                kind: Kind::Call,
                addr: target,
                size: 0,
                value: 0,
                step,
            });
        }
        self.steps = std::mem::take(&mut s.steps);
        self.orig = std::mem::take(&mut s.events);
        let calls = match run {
            Ok(o) => &o.calls,
            Err(f) => {
                self.orig_trap = Some(f.to_string().lines().next().unwrap_or("").to_string());
                &f.calls
            }
        };
        self.orig_calls = calls.iter().filter(|c| c.depth == 1).cloned().collect();
    }

    fn port_event(&mut self, kind: Kind, addr: u32, size: u32, value: u128) -> usize {
        let bt = (self.port.len() < MAX_BACKTRACES).then(Backtrace::force_capture);
        self.port.push(PortEvent {
            kind,
            addr,
            size,
            value,
            ints: Vec::new(),
            floats: Vec::new(),
            bt,
        });
        self.port.len() - 1
    }
}

/// The port's guest, logging every load, store and call with where in the
/// Rust source it was made.
pub struct TracingGuest<'a, 'b> {
    inner: &'a mut PortGuest<'b>,
    t: &'a mut Trace,
}

impl<'a, 'b> TracingGuest<'a, 'b> {
    pub fn new(inner: &'a mut PortGuest<'b>, t: &'a mut Trace) -> Self {
        TracingGuest { inner, t }
    }

    fn load(&mut self, addr: u32, size: u32, f: impl FnOnce(&mut PortGuest<'b>) -> u128) -> u128 {
        let e = (!is_stack(addr)).then(|| self.t.port_event(Kind::Load, canonical(addr), size, 0));
        let v = f(self.inner);
        if let Some(e) = e {
            self.t.port[e].value = v;
        }
        v
    }

    fn store(&mut self, addr: u32, size: u32, v: u128) {
        if !is_stack(addr) {
            self.t.port_event(Kind::Store, canonical(addr), size, v);
        }
    }
}

impl Guest for TracingGuest<'_, '_> {
    fn read_u8(&mut self, addr: u32) -> u8 {
        self.load(addr, 1, |g| g.read_u8(addr).into()) as u8
    }
    fn read_u16(&mut self, addr: u32) -> u16 {
        self.load(addr, 2, |g| g.read_u16(addr).into()) as u16
    }
    fn read_u32(&mut self, addr: u32) -> u32 {
        self.load(addr, 4, |g| g.read_u32(addr).into()) as u32
    }
    fn read_u64(&mut self, addr: u32) -> u64 {
        self.load(addr, 8, |g| g.read_u64(addr).into()) as u64
    }
    fn read_u128(&mut self, addr: u32) -> u128 {
        self.load(addr, 16, |g| g.read_u128(addr))
    }
    fn write_u8(&mut self, addr: u32, v: u8) {
        self.store(addr, 1, v.into());
        self.inner.write_u8(addr, v);
    }
    fn write_u16(&mut self, addr: u32, v: u16) {
        self.store(addr, 2, v.into());
        self.inner.write_u16(addr, v);
    }
    fn write_u32(&mut self, addr: u32, v: u32) {
        self.store(addr, 4, v.into());
        self.inner.write_u32(addr, v);
    }
    fn write_u64(&mut self, addr: u32, v: u64) {
        self.store(addr, 8, v.into());
        self.inner.write_u64(addr, v);
    }
    fn write_u128(&mut self, addr: u32, v: u128) {
        self.store(addr, 16, v);
        self.inner.write_u128(addr, v);
    }
    fn call(&mut self, addr: u32, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
        let e = self.t.port_event(Kind::Call, addr, 0, 0);
        self.t.port[e].ints = int.to_vec();
        self.t.port[e].floats = float.iter().map(|f| f.to_bits()).collect();
        self.inner.call(addr, int, float)
    }
}

// ---------------------------------------------------------- disassembly

const GPR: [&str; 32] = [
    "zero", "at", "v0", "v1", "a0", "a1", "a2", "a3", "t0", "t1", "t2", "t3", "t4", "t5", "t6",
    "t7", "s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "t8", "t9", "k0", "k1", "gp", "sp", "fp",
    "ra",
];

fn jump_target(pc: u32, word: u32) -> u32 {
    (pc.wrapping_add(4) & 0xF000_0000) | ((word & 0x03FF_FFFF) << 2)
}

/// (is store, size) for a load or store.
fn mem_op(op: Op) -> Option<(bool, u32)> {
    use Op::*;
    Some(match op {
        Lb | Lbu => (false, 1),
        Lh | Lhu => (false, 2),
        Lw | Lwu | Lwc1 => (false, 4),
        Ld => (false, 8),
        Lq | Lqc2 => (false, 16),
        Sb => (true, 1),
        Sh => (true, 2),
        Sw | Swc1 => (true, 4),
        Sd => (true, 8),
        Sq | Sqc2 => (true, 16),
        _ => return None,
    })
}

fn is_cop1_arith(op: Op) -> bool {
    use Op::*;
    matches!(
        op,
        AddS | SubS
            | MulS
            | DivS
            | SqrtS
            | AbsS
            | MovS
            | NegS
            | RsqrtS
            | AddaS
            | SubaS
            | MulaS
            | MaddS
            | MsubS
            | MaddaS
            | MsubaS
            | CvtWS
            | MaxS
            | MinS
            | CF
            | CEq
            | CLt
            | CLe
            | CvtSW
    )
}

fn operands(op: Op, f: Fields, cpu: &Cpu) -> Vec<(String, u128)> {
    use Op::*;
    let g = |i: usize| {
        // 128-bit only where the instruction uses all of it.
        let v = if matches!(
            op,
            Sq | Pand | Por | Pxor | Pnor | Pcpyld | Pcpyud | Pextlw | Pextuw | Qmtc2
        ) {
            cpu.gpr[i]
        } else {
            u128::from(cpu.r(i))
        };
        (format!("${}", GPR[i]), v)
    };
    let fr = |i: usize| (format!("$f{i}"), u128::from(cpu.fpr[i]));
    match op {
        Swc1 => vec![g(f.rs()), fr(f.rt())],
        Lwc1 | Lqc2 | Sqc2 => vec![g(f.rs())],
        _ if mem_op(op).is_some_and(|(s, _)| !s) => vec![g(f.rs())],
        _ if mem_op(op).is_some() => vec![g(f.rs()), g(f.rt())],
        _ if is_cop1_arith(op) => vec![fr(f.fs()), fr(f.ft())],
        Mtc1 => vec![g(f.rt())],
        Mfc1 => vec![fr(f.fs())],
        Lui | J | Jal => vec![],
        Jr | Jalr => vec![g(f.rs())],
        Sll | Srl | Sra | Dsll | Dsrl | Dsra | Dsll32 | Dsrl32 | Dsra32 => vec![g(f.rt())],
        Addi | Addiu | Slti | Sltiu | Andi | Ori | Xori | Daddiu | Bltz | Bgez | Bltzl | Bgezl
        | Blez | Bgtz | Blezl | Bgtzl => vec![g(f.rs())],
        _ => vec![g(f.rs()), g(f.rt())],
    }
}

/// One instruction as text, close to the usual MIPS syntax.
pub fn disasm(pc: u32, word: u32) -> String {
    use Op::*;
    let Some(op) = decode(word) else {
        return format!(".word {word:#010x}");
    };
    let f = Fields(word);
    let name = mnemonic(op);
    let (rs, rt, rd) = (GPR[f.rs()], GPR[f.rt()], GPR[f.rd()]);
    let off = f.simm();
    let branch = pc.wrapping_add(4).wrapping_add((off << 2) as u32);
    match op {
        Lwc1 | Swc1 => format!("{name} $f{}, {off:#x}(${rs})", f.rt()),
        Lqc2 | Sqc2 => format!("{name} $vf{}, {off:#x}(${rs})", f.rt()),
        _ if mem_op(op).is_some() => format!("{name} ${rt}, {off:#x}(${rs})"),
        Sll | Srl | Sra | Dsll | Dsrl | Dsra | Dsll32 | Dsrl32 | Dsra32 => {
            if word == 0 {
                "nop".into()
            } else {
                format!("{name} ${rd}, ${rt}, {}", f.sa())
            }
        }
        Sllv | Srlv | Srav | Dsllv | Dsrlv | Dsrav => format!("{name} ${rd}, ${rt}, ${rs}"),
        Addi | Addiu | Slti | Sltiu | Daddiu => format!("{name} ${rt}, ${rs}, {off}"),
        Andi | Ori | Xori => format!("{name} ${rt}, ${rs}, {:#x}", f.imm()),
        Lui => format!("{name} ${rt}, {:#x}", f.imm()),
        Beq | Bne | Beql | Bnel => format!("{name} ${rs}, ${rt}, {branch:#x}"),
        Bltz | Bgez | Bltzl | Bgezl | Blez | Bgtz | Blezl | Bgtzl => {
            format!("{name} ${rs}, {branch:#x}")
        }
        Bc1f | Bc1t | Bc1fl | Bc1tl => format!("{name} {branch:#x}"),
        J | Jal => format!("{name} {:#x}", jump_target(pc, word)),
        Jr => format!("{name} ${rs}"),
        Jalr => format!("{name} ${rd}, ${rs}"),
        Mult | Multu | Mult1 | Multu1 | Div | Divu | Div1 | Divu1 => {
            format!("{name} ${rd}, ${rs}, ${rt}")
        }
        Mfhi | Mflo | Mfhi1 | Mflo1 => format!("{name} ${rd}"),
        Mthi | Mtlo => format!("{name} ${rs}"),
        Mfc1 | Mtc1 | Cfc1 | Ctc1 => format!("{name} ${rt}, $f{}", f.fs()),
        Qmfc2 | Qmtc2 | Cfc2 | Ctc2 => format!("{name} ${rt}, $vf{}", f.rd()),
        MovS | AbsS | NegS | SqrtS | CvtWS | CvtSW => {
            format!(
                "{name} $f{}, $f{}",
                f.fd(),
                if op == SqrtS { f.ft() } else { f.fs() }
            )
        }
        CF | CEq | CLt | CLe | AddaS | SubaS | MulaS | MaddaS | MsubaS => {
            format!("{name} $f{}, $f{}", f.fs(), f.ft())
        }
        _ if is_cop1_arith(op) => format!("{name} $f{}, $f{}, $f{}", f.fd(), f.fs(), f.ft()),
        Syscall | Break | Sync | Ei | Di | Cop2Vector => name,
        _ => format!("{name} ${rd}, ${rs}, ${rt}"),
    }
}

fn mnemonic(op: Op) -> String {
    let s = format!("{op:?}");
    // AddS -> add.s, CEq -> c.eq.s, CvtWS -> cvt.w.s
    let special = match s.as_str() {
        "CF" => Some("c.f.s"),
        "CEq" => Some("c.eq.s"),
        "CLt" => Some("c.lt.s"),
        "CLe" => Some("c.le.s"),
        "CvtWS" => Some("cvt.w.s"),
        "CvtSW" => Some("cvt.s.w"),
        "Cop2Vector" => Some("(vu0 vector op)"),
        _ => None,
    };
    if let Some(x) = special {
        return x.into();
    }
    if let Some(base) = s.strip_suffix('S').filter(|b| b.len() > 1) {
        return format!("{}.s", base.to_lowercase());
    }
    s.to_lowercase()
}

// ------------------------------------------------------- source mapping

/// The ELF's DWARF 1 `.line` table: original source line by pc.
#[derive(Default)]
pub struct LineTable {
    /// Per compilation unit: (lowest pc, entries sorted by pc).
    units: Vec<(u32, Vec<(u32, u32)>)>,
}

impl LineTable {
    /// Reads `.line` from an ELF32 little-endian image. Empty when absent.
    pub fn from_elf(bytes: &[u8]) -> LineTable {
        Self::parse(bytes).unwrap_or_default()
    }

    fn parse(b: &[u8]) -> Option<LineTable> {
        let u16_at = |o: usize| Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?));
        let u32_at = |o: usize| Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?));
        let shoff = u32_at(0x20)? as usize;
        let shentsize = u16_at(0x2E)? as usize;
        let shnum = u16_at(0x30)? as usize;
        let shstrndx = u16_at(0x32)? as usize;
        let sh = |i: usize| shoff + i * shentsize;
        let stroff = u32_at(sh(shstrndx) + 0x10)? as usize;
        let mut line = None;
        for i in 0..shnum {
            let name = u32_at(sh(i))? as usize + stroff;
            let end = b[name..].iter().position(|&c| c == 0)? + name;
            if &b[name..end] == b".line" {
                line = Some((
                    u32_at(sh(i) + 0x10)? as usize,
                    u32_at(sh(i) + 0x14)? as usize,
                ));
            }
        }
        let (off, size) = line?;
        let sec = b.get(off..off + size)?;
        let mut units = Vec::new();
        let mut p = 0usize;
        while p + 8 <= sec.len() {
            let len = u32::from_le_bytes(sec[p..p + 4].try_into().ok()?) as usize;
            let base = u32::from_le_bytes(sec[p + 4..p + 8].try_into().ok()?);
            if len < 8 || p + len > sec.len() {
                break;
            }
            let mut e: Vec<(u32, u32)> = sec[p + 8..p + len]
                .chunks_exact(10)
                .map(|c| {
                    let l = u32::from_le_bytes(c[0..4].try_into().unwrap());
                    let d = u32::from_le_bytes(c[6..10].try_into().unwrap());
                    (base.wrapping_add(d), l)
                })
                .collect();
            e.sort_by_key(|x| x.0);
            if let Some(&(lo, _)) = e.first() {
                units.push((lo, e));
            }
            p += len;
        }
        units.sort_by_key(|u| u.0);
        Some(LineTable { units })
    }

    /// (line of pc, first line of the unit holding it).
    pub fn line(&self, pc: u32) -> Option<(u32, u32)> {
        let i = self.units.partition_point(|u| u.0 <= pc).checked_sub(1)?;
        let (_, e) = &self.units[i];
        let last = e.last()?.0;
        if pc > last.wrapping_add(0x400) {
            return None;
        }
        let j = e.partition_point(|x| x.0 <= pc).checked_sub(1)?;
        let first = e.iter().map(|x| x.1).filter(|&l| l != 0).min().unwrap_or(0);
        Some((e[j].1, first))
    }
}

/// Where each function's decomp source is.
#[derive(Default)]
pub struct DecompSources {
    by_addr: BTreeMap<u32, (PathBuf, String)>,
}

impl DecompSources {
    /// From `retail-functions.json`: `functions[].variants[0].source`,
    /// relative to the manifest's folder.
    pub fn from_manifest(path: &Path, text: &str) -> DecompSources {
        let dir = path.parent().unwrap_or(Path::new("."));
        let mut by_addr = BTreeMap::new();
        // A light scan instead of a JSON parser: the manifest repeats
        // `"address": "0x..."`, `"symbol": "..."`, `"source": "..."` per
        // function, in that order.
        let mut addr = None;
        let mut symbol = String::new();
        for part in text.split('"').collect::<Vec<_>>().windows(4) {
            match part[0] {
                "address" => {
                    addr = u32::from_str_radix(part[2].trim_start_matches("0x"), 16).ok();
                }
                "symbol" => symbol = part[2].to_string(),
                "source" => {
                    if let Some(a) = addr.take() {
                        by_addr.insert(a, (dir.join(part[2]), symbol.clone()));
                    }
                }
                _ => {}
            }
        }
        DecompSources { by_addr }
    }

    pub fn get(&self, addr: u32) -> Option<&(PathBuf, String)> {
        self.by_addr.get(&addr)
    }
}

/// A decomp path from `src/` on.
fn short_decomp(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    match s.rfind("/src/") {
        Some(i) => format!("decomp{}", &s[i..]),
        None => s,
    }
}

/// The definition line of `symbol`'s function in a decomp file, and the
/// line of its closing brace (both 1-based).
fn find_definition(text: &str, symbol: &str) -> Option<(usize, usize)> {
    let name = symbol.split("__").next().filter(|n| !n.is_empty())?;
    let lines: Vec<&str> = text.lines().collect();
    let mut best = None;
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim_start();
        if t.starts_with("//") || t.starts_with('*') || t.starts_with('#') {
            continue;
        }
        let Some(pos) = l.find(&format!("{name}(")) else {
            continue;
        };
        let before = l[..pos].chars().last();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        // A definition: the next `{` comes before the next `;`.
        let rest: String = lines[i..lines.len().min(i + 6)].join("\n");
        let (b, s) = (rest.find('{'), rest.find(';'));
        if b.is_some() && (s.is_none() || b < s) {
            best = Some(i);
        }
    }
    let start = best?;
    let mut depth = 0i32;
    let mut opened = false;
    for (i, l) in lines.iter().enumerate().skip(start) {
        for c in l.chars() {
            match c {
                '{' => {
                    depth += 1;
                    opened = true;
                }
                '}' => depth -= 1,
                _ => {}
            }
        }
        if opened && depth <= 0 {
            return Some((start + 1, i + 1));
        }
    }
    Some((start + 1, lines.len()))
}

/// Context for reading source lines.
pub struct Sources {
    pub lines: LineTable,
    pub decomp: DecompSources,
    /// Workspace root, to read the port's Rust files.
    pub workspace: PathBuf,
}

impl Sources {
    /// The original source line of a pc, and the decomp line it most
    /// likely is (same offset from the function's first line), with text.
    fn original_place(&self, func: u32, pc: u32) -> String {
        let mut s = String::new();
        let Some((line, first)) = self.lines.line(pc) else {
            return "no line info".into();
        };
        let _ = write!(
            s,
            "original source line {line} (function starts at line {first}, +{})",
            line - first.min(line)
        );
        if let Some((path, symbol)) = self.decomp.get(func) {
            if let Ok(text) = std::fs::read_to_string(path) {
                if let Some((def, end)) = find_definition(&text, symbol) {
                    let guess = (def + (line - first.min(line)) as usize).min(end);
                    let all: Vec<&str> = text.lines().collect();
                    let lo = guess.saturating_sub(2).max(def);
                    let hi = (guess + 2).min(end);
                    let _ = write!(
                        s,
                        "\n    decomp ≈ {}:{guess} (same offset from `{}` at line {def}; the decomp is not line-matched, so read around it)",
                        short_decomp(path),
                        symbol.split("__").next().unwrap_or(symbol)
                    );
                    for n in lo..=hi {
                        if let Some(t) = all.get(n - 1) {
                            let mark = if n == guess { ">" } else { " " };
                            let _ = write!(s, "\n    {mark}{n:>5} | {t}");
                        }
                    }
                }
            } else {
                let _ = write!(
                    s,
                    "\n    decomp: {} (not readable here)",
                    short_decomp(path)
                );
            }
        }
        s
    }

    /// The Rust line a port event was made from, with its text.
    fn port_place(&self, e: &PortEvent) -> (String, Option<String>) {
        let Some(bt) = &e.bt else {
            return ("(no backtrace: too many events)".into(), None);
        };
        let text = bt.to_string();
        let frames = parse_backtrace(&text);
        // The first frame that is ported code: not the tester, the guest
        // seam, the runtime's load/store helpers or the standard library.
        let hit = frames.iter().find(|(func, file, _)| {
            let skip_fn = [
                "port_check::",
                "sor_sim::rt::",
                "sor_sim::guest::",
                "std::",
                "core::",
                "alloc::",
                "__rustc",
            ];
            !file.contains("/rustc/")
                && !file.contains(".cargo/registry")
                && !skip_fn
                    .iter()
                    .any(|p| func.starts_with(p) || func.starts_with(&format!("<{p}")))
                && !(func.contains(" as sor_sim::guest::Guest>"))
        });
        let Some((func, file, line)) = hit else {
            return ("(not in sor-sim: see the backtrace)".into(), None);
        };
        let short = file
            .find("crates/")
            .or_else(|| file.find("tools/"))
            .map_or(file.as_str(), |i| &file[i..]);
        let func = func.rsplit("::").next().unwrap_or(func);
        let place = format!("{short}:{line} in `{func}`");
        let snippet = [self.workspace.join(short), PathBuf::from(file)]
            .iter()
            .find_map(|p| std::fs::read_to_string(p).ok())
            .map(|t| {
                let n = *line as usize;
                let all: Vec<&str> = t.lines().collect();
                let lo = n.saturating_sub(2).max(1);
                let hi = (n + 1).min(all.len());
                let mut s = String::new();
                for k in lo..=hi {
                    let mark = if k == n { ">" } else { " " };
                    let _ = write!(s, "\n    {mark}{k:>5} | {}", all[k - 1]);
                }
                s
            });
        (place, snippet)
    }
}

/// The file (with `/` between folders) and line of a frame's place:
/// `file:line:column`, or `file:line` on Windows, which knows no columns.
fn file_line(place: &str) -> Option<(String, u32)> {
    let (rest, last) = place.rsplit_once(':')?;
    let last: u32 = last.parse().ok()?;
    let (file, line) = match rest.rsplit_once(':').map(|(f, l)| (f, l.parse())) {
        Some((f, Ok(line))) => (f, line),
        _ => (rest, last),
    };
    Some((file.replace('\\', "/"), line))
}

/// (function, file, line) frames from a std backtrace's text.
fn parse_backtrace(text: &str) -> Vec<(String, String, u32)> {
    let mut out = Vec::new();
    let mut func: Option<String> = None;
    for l in text.lines() {
        let t = l.trim();
        if let Some(rest) = t.strip_prefix("at ") {
            if let Some(f) = func.take() {
                if let Some((file, line)) = file_line(rest) {
                    out.push((f, file, line));
                }
            }
        } else if let Some((_, f)) = t.split_once(": ") {
            func = Some(f.to_string());
        }
    }
    out
}

// --------------------------------------------------------------- shrink

/// What kind of failure a case shows: a shrunk case must keep it.
fn class(diffs: &[String]) -> String {
    let d = diffs.first().map(String::as_str).unwrap_or("");
    if let Some(r) = d.strip_prefix("port faulted: ") {
        return format!("fault:{}", r.split_whitespace().next().unwrap_or(""));
    }
    if d.starts_with("call #") {
        return "call".into();
    }
    d.split(':').next().unwrap_or(d).to_string()
}

struct Shrinker<'a> {
    checker: &'a mut Checker,
    port: &'a Port,
    want: String,
    runs: usize,
    budget: usize,
    log: Vec<String>,
}

impl Shrinker<'_> {
    fn fails(&mut self, c: &Case) -> Option<Vec<String>> {
        if self.runs >= self.budget {
            return None;
        }
        self.runs += 1;
        match self.checker.check_case(self.port, c, None)? {
            Verdict::Fail(d) if class(&d) == self.want => Some(d),
            _ => None,
        }
    }

    /// Try `cand`; keep it when it still fails the same way.
    fn attempt(&mut self, best: &mut Case, cand: Case, what: impl FnOnce() -> String) -> bool {
        if cand == *best {
            return false;
        }
        if self.fails(&cand).is_some() {
            *best = cand;
            self.log.push(what());
            true
        } else {
            false
        }
    }

    fn shrink(&mut self, case: &Case, sig: &Signature) -> Case {
        let mut best = case.clone();
        let ptr_slots: BTreeSet<usize> = int_slots(sig)
            .into_iter()
            .filter_map(|(i, a)| matches!(a, Arg::Ptr(_)).then_some(i))
            .collect();
        loop {
            let before = best.clone();
            // Integer arguments toward zero.
            for i in 0..best.ints.len() {
                if ptr_slots.contains(&i) {
                    continue;
                }
                let v = best.ints[i];
                for cand in int_candidates(v) {
                    let mut c = best.clone();
                    c.ints[i] = cand;
                    if self.attempt(&mut best, c, || format!("int arg {i}: {v:#x} -> {cand:#x}")) {
                        break;
                    }
                }
            }
            // Float arguments toward 0, 1 and short mantissas.
            for i in 0..best.floats.len() {
                let v = best.floats[i].to_bits();
                for cand in float_candidates(v) {
                    let mut c = best.clone();
                    c.floats[i] = Ps2F32::from_bits(cand);
                    if self.attempt(&mut best, c, || {
                        format!("float arg {i}: {v:08x} -> {cand:08x}")
                    }) {
                        break;
                    }
                }
            }
            // Memory: zero chunks, halving the chunk size (ddmin-style).
            for r in 0..best.memory.len() {
                let len = best.memory[r].bytes.len();
                let mut chunk = len.next_power_of_two().max(4);
                while chunk >= 4 {
                    let mut at = 0;
                    while at < len {
                        let end = (at + chunk).min(len);
                        if best.memory[r].bytes[at..end].iter().any(|&b| b != 0) {
                            let mut c = best.clone();
                            c.memory[r].bytes[at..end].fill(0);
                            let base = best.memory[r].addr;
                            self.attempt(&mut best, c, || {
                                format!(
                                    "zeroed {:#010x}..{:#010x}",
                                    base + at as u32,
                                    base + end as u32
                                )
                            });
                        }
                        at += chunk;
                    }
                    chunk /= 2;
                }
                // Simpler values for the words that must stay non-zero.
                for w in (0..len / 4 * 4).step_by(4) {
                    let v = u32::from_le_bytes(best.memory[r].bytes[w..w + 4].try_into().unwrap());
                    if v == 0 {
                        continue;
                    }
                    let cands = if (v >> 23) & 0xFF != 0 && v > 0x0100_0000 && !is_arena(v) {
                        float_candidates(v)
                    } else {
                        int_candidates(v as u64)
                            .into_iter()
                            .map(|x| x as u32)
                            .collect()
                    };
                    for cand in cands {
                        let mut c = best.clone();
                        c.memory[r].bytes[w..w + 4].copy_from_slice(&cand.to_le_bytes());
                        let at = best.memory[r].addr + w as u32;
                        if self.attempt(&mut best, c, || {
                            format!("word {at:#010x}: {v:#x} -> {cand:#x}")
                        }) {
                            break;
                        }
                    }
                }
            }
            if best == before || self.runs >= self.budget {
                break;
            }
        }
        best
    }
}

fn is_arena(v: u32) -> bool {
    (0x0100_0000..0x0200_0000).contains(&(v & 0x0FFF_FFFF))
}

/// How complex an integer looks: smaller magnitude is simpler, and a
/// negative value is a little more complex than its magnitude.
fn int_cost(v: u64) -> u128 {
    let s = v as i64;
    u128::from(s.unsigned_abs()) * 2 + u128::from(s < 0)
}

/// Strictly simpler integers to try, simplest first.
fn int_candidates(v: u64) -> Vec<u64> {
    let mut c = vec![0, 1];
    let s = v as i64;
    let mut x = s / 2;
    while x != 0 && c.len() < 40 {
        c.push(x as u64);
        x /= 2;
    }
    c.push(u64::MAX); // -1
    c.retain(|&x| int_cost(x) < int_cost(v));
    c.dedup();
    c
}

/// How complex a float pattern looks: 0, then 1.0, then -1.0, then by the
/// number of mantissa bits set.
fn float_cost(v: u32) -> u32 {
    match v {
        0 => 0,
        0x3F80_0000 => 1,
        0xBF80_0000 => 2,
        _ => 3 + (v & 0x007F_FFFF).count_ones(),
    }
}

/// Strictly simpler float patterns to try, simplest first.
fn float_candidates(v: u32) -> Vec<u32> {
    let mut c = vec![0, 0x3F80_0000, 0xBF80_0000];
    // Fewer mantissa bits, same magnitude.
    for keep in [0u32, 4, 8, 12] {
        c.push(v & !((1 << (23 - keep)) - 1));
    }
    c.retain(|&x| float_cost(x) < float_cost(v));
    c.dedup();
    c
}

/// (index into `Case::ints`, argument) for every non-float argument.
fn int_slots(sig: &Signature) -> Vec<(usize, Arg)> {
    sig.args
        .iter()
        .filter(|a| !a.is_float())
        .copied()
        .enumerate()
        .collect()
}

fn nonzero_bytes(c: &Case) -> (usize, usize) {
    let n = c.memory.iter().map(|m| m.bytes.len()).sum();
    let nz = c
        .memory
        .iter()
        .map(|m| m.bytes.iter().filter(|&&b| b != 0).count())
        .sum();
    (nz, n)
}

// ------------------------------------------------------------- matching

type Key = (Kind, u32, u32, u128);

/// Pairs equal events in order; returns, for each port event, the original
/// event it matched (if any), and which original events were matched.
fn match_events(orig: &[OrigEvent], port: &[PortEvent]) -> (Vec<Option<usize>>, Vec<bool>) {
    let key_o = |e: &OrigEvent| -> Key {
        match e.kind {
            Kind::Call => (Kind::Call, e.addr, 0, 0),
            k => (k, e.addr, e.size, e.value),
        }
    };
    let key_p = |e: &PortEvent| -> Key {
        match e.kind {
            Kind::Call => (Kind::Call, e.addr, 0, 0),
            k => (k, e.addr, e.size, e.value),
        }
    };
    let mut queues: HashMap<Key, VecDeque<usize>> = HashMap::new();
    for (i, e) in orig.iter().enumerate() {
        queues.entry(key_o(e)).or_default().push_back(i);
    }
    let mut used = vec![false; orig.len()];
    let pm = port
        .iter()
        .map(|e| {
            let i = queues.get_mut(&key_p(e))?.pop_front()?;
            used[i] = true;
            Some(i)
        })
        .collect();
    (pm, used)
}

/// `(argument, first differing byte)` from a "points at a local" diff.
fn local_diff(d: &str) -> Option<(usize, u32)> {
    let rest = d.split("argument ").nth(1)?;
    let j: usize = rest.split_whitespace().next()?.parse().ok()?;
    let bytes = |part: &str| -> Vec<String> {
        part.split('[')
            .nth(1)
            .and_then(|x| x.split(']').next())
            .map(|x| x.split(", ").map(str::to_string).collect())
            .unwrap_or_default()
    };
    let (o, p) = rest.split_once(" in the original, ")?;
    let (a, b) = (bytes(o), bytes(p));
    let off = a.iter().zip(&b).position(|(x, y)| x != y)? as u32;
    Some((j, off))
}

/// The last depth-1 store at or before `step` that covers `addr`.
fn last_store_to(t: &Trace, step: usize, addr: u32) -> Option<usize> {
    (0..=step.min(t.steps.len().checked_sub(1)?))
        .rev()
        .find(|&i| {
            let st = &t.steps[i];
            if st.depth != 1 {
                return false;
            }
            let Some(op) = decode(st.word) else {
                return false;
            };
            let Some((true, size)) = mem_op(op) else {
                return false;
            };
            let base = st.operands.first().map_or(0, |o| o.1 as u32);
            let mut ea = base.wrapping_add(Fields(st.word).simm() as u32);
            if size == 16 {
                ea &= !15;
            }
            (ea..ea.wrapping_add(size)).contains(&addr)
        })
}

/// For each event: a load that reads back what a matched store of the same
/// side left there.
fn reread(events: impl Iterator<Item = Key>, matched: impl Fn(usize) -> bool) -> Vec<bool> {
    let mut last: HashMap<(u32, u32), (u128, bool)> = HashMap::new();
    events
        .enumerate()
        .map(|(i, (k, a, sz, v))| match k {
            Kind::Store => {
                last.insert((a, sz), (v, matched(i)));
                false
            }
            Kind::Load => last.get(&(a, sz)).is_some_and(|&(sv, m)| m && sv == v),
            Kind::Call => {
                last.clear();
                false
            }
        })
        .collect()
}

// --------------------------------------------------------------- report

/// The triage of one port.
pub struct Report {
    pub addr: u32,
    pub name: String,
    /// Kind of failure, for grouping the summary.
    pub category: &'static str,
    /// One line for the summary table.
    pub headline: String,
    /// The original's source line at the divergence, if known.
    pub orig_place: String,
    /// The port's Rust line at the divergence, if known.
    pub port_place: String,
    /// The whole report, Markdown.
    pub text: String,
}

fn val(size: u32, v: u128) -> String {
    let w = (size as usize * 2).max(2);
    let s = format!("{v:0w$x}");
    if size == 4 && (v >> 23) as u32 & 0xFF != 0 {
        format!("{s} ({:e})", Ps2F32::from_bits(v as u32).to_f64())
    } else {
        s
    }
}

fn describe_orig(t: &Trace, e: &OrigEvent) -> String {
    let st = &t.steps[e.step];
    match e.kind {
        Kind::Call => format!("call {:#08x} from pc {:#08x}", e.addr, st.pc),
        k => format!(
            "{} {} byte(s) at {:#010x} = {}  [pc {:#08x}: `{}`]",
            k.verb(),
            e.size,
            e.addr,
            val(e.size, e.value),
            st.pc,
            disasm(st.pc, st.word)
        ),
    }
}

fn describe_port(e: &PortEvent) -> String {
    match e.kind {
        Kind::Call => format!(
            "call {:#08x} args [{}]{}",
            e.addr,
            e.ints
                .iter()
                .map(|v| format!("{v:#x}"))
                .collect::<Vec<_>>()
                .join(", "),
            if e.floats.is_empty() {
                String::new()
            } else {
                format!(" floats {:08x?}", e.floats)
            }
        ),
        k => format!(
            "{} {} byte(s) at {:#010x} = {}",
            k.verb(),
            e.size,
            e.addr,
            val(e.size, e.value)
        ),
    }
}

/// The last original instructions up to and including step `at`, at depth 1.
fn window(t: &Trace, at: usize) -> String {
    let mut idx: Vec<usize> = (0..=at.min(t.steps.len().saturating_sub(1)))
        .rev()
        .filter(|&i| t.steps[i].depth == 1)
        .take(WINDOW)
        .collect();
    idx.reverse();
    let mut s = String::new();
    for i in idx {
        let st = &t.steps[i];
        let ops: Vec<String> = st
            .operands
            .iter()
            .map(|(r, v)| format!("{r}={v:#x}"))
            .collect();
        let ch: Vec<String> = st
            .changed
            .iter()
            .map(|(r, _, n)| format!("{r}<-{:#x}", n))
            .collect();
        let mark = if i == at { ">" } else { " " };
        let _ = writeln!(
            s,
            "    {mark} {:#08x}  {:<28} {:<34} {}",
            st.pc,
            disasm(st.pc, st.word),
            ops.join(" "),
            ch.join(" ")
        );
    }
    s
}

fn hint(o: Option<&OrigEvent>, p: Option<&PortEvent>) -> Option<String> {
    let (o, p) = (o?, p?);
    if o.kind != p.kind {
        return None;
    }
    Some(match o.kind {
        Kind::Call => format!(
            "different call target: original {:#08x}, port {:#08x}",
            o.addr, p.addr
        ),
        _ if o.addr == p.addr && o.size == p.size => {
            "same address and width, different value: a wrong computation or a wrong input read earlier"
                .into()
        }
        _ if o.addr == p.addr => format!(
            "same address, different width ({} vs {} bytes): wrong field type",
            o.size, p.size
        ),
        _ if o.value == p.value => format!(
            "same value at a different address: offset off by {:+#x} (port minus original)",
            p.addr.wrapping_sub(o.addr) as i32
        ),
        _ if o.addr.abs_diff(p.addr) < 0x100 => format!(
            "nearby address ({:+#x}, port minus original) and a different value: wrong field",
            p.addr.wrapping_sub(o.addr) as i32
        ),
        _ => "different address and value: a different object or path".into(),
    })
}

/// Shrink, trace and explain one failing port. `None` when no case fails.
pub fn triage(
    checker: &mut Checker,
    port: &Port,
    first_failing: u64,
    sources: &Sources,
    shrink_budget: usize,
) -> Option<Report> {
    let sig = checker.signature(port)?;
    let seed = checker.port_seed(port.addr);
    let case = generate(&sig, seed, first_failing, port.allow_alias);
    let Some(Verdict::Fail(first_diffs)) = checker.check_case(port, &case, None) else {
        return None;
    };
    let want = class(&first_diffs);
    let mut sh = Shrinker {
        checker,
        port,
        want: want.clone(),
        runs: 0,
        budget: shrink_budget,
        log: Vec::new(),
    };
    let min = sh.shrink(&case, &sig);
    let (runs, log) = (sh.runs, std::mem::take(&mut sh.log));
    let checker = sh.checker;

    let mut t = Trace::default();
    PANIC.with(|p| p.borrow_mut().take());
    let verdict = checker.check_case(port, &min, Some(&mut t));
    t.port_panic = PANIC.with(|p| p.borrow_mut().take());
    let diffs = match verdict {
        Some(Verdict::Fail(d)) => d,
        _ => first_diffs.clone(),
    };

    let (pm, used) = match_events(&t.orig, &t.port);
    let effect = |k: Kind| k != Kind::Load;
    let first_port_effect = (0..t.port.len()).find(|&j| pm[j].is_none() && effect(t.port[j].kind));
    let first_orig_effect = (0..t.orig.len()).find(|&i| !used[i] && effect(t.orig[i].kind));
    let port_limit = first_port_effect.unwrap_or(t.port.len());
    let orig_limit = first_orig_effect.unwrap_or(t.orig.len());
    // A load of a value the same side stored itself (and that store
    // matched) is register allocation, not a difference.
    let reread_p = reread(
        t.port.iter().map(|e| (e.kind, e.addr, e.size, e.value)),
        |j| pm[j].is_some(),
    );
    let reread_o = reread(
        t.orig.iter().map(|e| (e.kind, e.addr, e.size, e.value)),
        |i| used[i],
    );
    let first_port_load = (0..port_limit).find(|&j| pm[j].is_none() && !reread_p[j]);
    let first_orig_load = (0..orig_limit).find(|&i| !used[i] && !reread_o[i]);
    let matched = pm.iter().filter(|m| m.is_some()).count();

    let mut s = String::new();
    let _ = writeln!(s, "# {:#08x} `{}`\n", port.addr, port.name);
    let _ = writeln!(
        s,
        "Reproduce: `port-check run <ELF> <functions.json> --only {:#x} --case {first_failing}` (unshrunk).\n",
        port.addr
    );
    let _ = writeln!(s, "## What fails\n\n```text");
    for d in &diffs {
        let _ = writeln!(s, "{d}");
    }
    let _ = writeln!(s, "```\n");
    let (nz0, n0) = nonzero_bytes(&case);
    let (nz, n) = nonzero_bytes(&min);
    let _ = writeln!(
        s,
        "## Minimal input\n\nShrunk from case {first_failing} in {runs} runs ({} simplifications); non-zero input bytes {nz0}/{n0} -> {nz}/{n}. It still fails the same way (`{want}`).\n\n```text",
        log.len()
    );
    for l in describe_case(&min) {
        let _ = writeln!(s, "{l}");
    }
    for m in &min.memory {
        let words: Vec<String> = m
            .bytes
            .chunks(4)
            .enumerate()
            .filter(|(_, c)| c.iter().any(|&b| b != 0))
            .map(|(i, c)| {
                let mut b = [0u8; 4];
                b[..c.len()].copy_from_slice(c);
                format!("+{:#x}={:08x}", i * 4, u32::from_le_bytes(b))
            })
            .collect();
        if !words.is_empty() {
            let _ = writeln!(s, "non-zero words of {:#010x}: {}", m.addr, words.join(" "));
        }
    }
    let _ = writeln!(s, "```\n");

    let _ = writeln!(
        s,
        "## Trace\n\nOriginal: {} instructions, {} loads/stores/calls outside the stack{}. Port: {} loads/stores/calls. {} matched one for one.\n",
        t.steps.len(),
        t.orig.len(),
        t.orig_trap
            .as_deref()
            .map(|x| format!(" (stopped: {x})"))
            .unwrap_or_default(),
        t.port.len(),
        matched
    );

    let func = port.addr;
    let mut headline = String::new();
    let mut orig_place = String::new();
    let mut port_place = String::new();

    let show_orig = |s: &mut String, title: &str, i: usize| {
        let e = &t.orig[i];
        let st = &t.steps[e.step];
        let place = sources.original_place(func, st.pc);
        let _ = writeln!(s, "**{title}:** {}\n", describe_orig(&t, e));
        let _ = writeln!(
            s,
            "```text\n{place}\n\nlast instructions (operands before, registers after):"
        );
        let _ = write!(s, "{}", window(&t, e.step));
        let _ = writeln!(s, "```\n");
        place.lines().next().unwrap_or("").to_string()
    };
    let show_port = |s: &mut String, title: &str, j: usize| {
        let e = &t.port[j];
        let (place, snip) = sources.port_place(e);
        let _ = writeln!(s, "**{title}:** {} at {place}\n", describe_port(e));
        if let Some(sn) = snip {
            let _ = writeln!(s, "```text{sn}\n```\n");
        }
        // What the port did just before, for orientation.
        let lo = j.saturating_sub(3);
        if lo < j {
            let _ = writeln!(s, "Port events just before:\n\n```text");
            for k in lo..j {
                let (pl, _) = sources.port_place(&t.port[k]);
                let _ = writeln!(s, "{}  ({pl})", describe_port(&t.port[k]));
            }
            let _ = writeln!(s, "```\n");
        }
        place
    };

    let _ = writeln!(s, "## First divergence\n");
    let d0 = diffs.first().cloned().unwrap_or_default();
    let mut cause = String::new();

    // A. The first store or call one side made and the other did not.
    if first_orig_effect.is_some() || first_port_effect.is_some() {
        let o = first_orig_effect.map(|i| &t.orig[i]);
        let p = first_port_effect.map(|j| &t.port[j]);
        let _ = writeln!(
            s,
            "The first store or call that has no equal on the other side:\n"
        );
        if let Some(h) = hint(o, p) {
            let _ = writeln!(s, "> {h}\n");
            headline = h;
        }
        match first_orig_effect {
            Some(i) => orig_place = show_orig(&mut s, "Original did, port did not", i),
            None => {
                let _ = writeln!(s, "The original made no store or call the port did not.\n");
            }
        }
        match first_port_effect {
            Some(j) => port_place = show_port(&mut s, "Port did, original did not", j),
            None => {
                let _ = writeln!(s, "The port made no store or call the original did not.\n");
            }
        }
        if headline.is_empty() {
            headline = match (o, p) {
                (Some(o), None) => format!("port misses the original's {}", describe_orig(&t, o)),
                (None, Some(p)) => format!("port makes an extra {}", describe_port(p)),
                (Some(o), Some(p)) => format!(
                    "original {}; port {}",
                    describe_orig(&t, o),
                    describe_port(p)
                ),
                _ => String::new(),
            };
        }
    } else if d0.starts_with("call #") {
        // B. Same calls, different arguments.
        let n: usize = d0
            .strip_prefix("call #")
            .unwrap_or("")
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .and_then(|x| x.parse().ok())
            .unwrap_or(0);
        let oi = (0..t.orig.len())
            .filter(|&i| t.orig[i].kind == Kind::Call)
            .nth(n);
        let pj = (0..t.port.len())
            .filter(|&j| t.port[j].kind == Kind::Call)
            .nth(n);
        let _ = writeln!(s, "Same calls, but call #{n} gets different arguments.\n");
        if let Some(rec) = t.orig_calls.get(n) {
            let ints: Vec<String> = rec.int_args.iter().map(|v| format!("{v:#x}")).collect();
            let fl: Vec<String> = rec
                .float_args
                .iter()
                .map(|f| format!("{:08x}", f.to_bits()))
                .collect();
            let _ = writeln!(
                s,
                "Original registers at the call: a0-t3 [{}], f12-f19 [{}]\n",
                ints.join(", "),
                fl.join(", ")
            );
            // A local passed by pointer: find the store that wrote the
            // first differing byte.
            if let Some((j, off)) = local_diff(&d0) {
                if let (Some(ptr), Some(i)) = (rec.int_args.get(j), oi) {
                    let target = (*ptr as u32).wrapping_add(off);
                    let step = t.orig[i].step;
                    if let Some(w) = last_store_to(&t, step, target) {
                        let st = &t.steps[w];
                        let place = sources.original_place(func, st.pc);
                        let _ = writeln!(
                            s,
                            "The original wrote byte {off} of that local (at {target:#x}) last at pc {:#08x} `{}`. The port keeps locals in its own frame, so check the matching assignment in the port:\n\n```text\n{place}\n\n{}```\n",
                            st.pc,
                            disasm(st.pc, st.word),
                            window(&t, w)
                        );
                        orig_place = place.lines().next().unwrap_or("").to_string();
                        cause = format!(
                            "argument {j} is a local whose byte {off} the original sets at pc {:#08x}",
                            st.pc
                        );
                    }
                }
            }
        }
        if let Some(i) = oi {
            let pl = show_orig(&mut s, "Original call", i);
            if orig_place.is_empty() {
                orig_place = pl;
            }
        }
        if let Some(j) = pj {
            port_place = show_port(&mut s, "Port call", j);
        }
        headline = format!("call #{n} arguments differ");
    } else if d0.starts_with("return") {
        // C. Only the return value.
        let reg = if d0.starts_with("return $f0") {
            "$f0"
        } else {
            "$v0"
        };
        let last_v0 = (0..t.steps.len()).rev().find(|&i| {
            t.steps[i].depth == 1 && t.steps[i].changed.iter().any(|(r, _, _)| r == reg)
        });
        let _ = writeln!(
            s,
            "Every store and call matched; the return value differs.\n"
        );
        if let Some(i) = last_v0 {
            let st = &t.steps[i];
            let place = sources.original_place(func, st.pc);
            let _ = writeln!(
                s,
                "The original last set {reg} at pc {:#08x} `{}` (a change right after a `jal` is the callee's answer arriving):\n\n```text\n{place}\n\n{}```\n",
                st.pc,
                disasm(st.pc, st.word),
                window(&t, i)
            );
            orig_place = place.lines().next().unwrap_or("").to_string();
        }
        headline = format!(
            "return value differs ({})",
            d0.trim_start_matches("return ")
        );
    }

    // D. The first read that differs before the divergence: often the cause.
    if first_orig_load.is_some() || first_port_load.is_some() {
        let _ = writeln!(
            s,
            "### First read that differs\n\nOften the cause: a wrong offset, width or sign, a constant or initializer the port does not load, or a field read the original does not make.\n"
        );
        let (ol, pl) = (
            first_orig_load.map(|i| &t.orig[i]),
            first_port_load.map(|j| &t.port[j]),
        );
        if let Some(h) = hint(ol, pl) {
            let _ = writeln!(s, "> {h}\n");
        }
        if let Some(i) = first_orig_load {
            let p = show_orig(&mut s, "Original read, port did not", i);
            if orig_place.is_empty() {
                orig_place = p;
            }
            if cause.is_empty() {
                cause = format!(
                    "first unmatched read: original {}",
                    describe_orig(&t, &t.orig[i])
                );
            }
        }
        if let Some(j) = first_port_load {
            let p = show_port(&mut s, "Port read, original did not", j);
            if port_place.is_empty() {
                port_place = p;
            }
            if cause.is_empty() {
                cause = format!("first unmatched read: port {}", describe_port(&t.port[j]));
            }
        }
    }

    // E. Faults and panics.
    if let Some(p) = &t.port_panic {
        let _ = writeln!(s, "### Port panic\n\n{p}\n");
        if port_place.is_empty() {
            port_place = p.clone();
        }
    }
    if d0.starts_with("port faulted") {
        let _ = writeln!(s, "### Port fault\n\n{d0}\n");
        if let Some(j) = t.port.len().checked_sub(1) {
            let p = show_port(&mut s, "Last port access (the faulting one)", j);
            if port_place.is_empty() {
                port_place = p;
            }
        }
    }
    if headline.is_empty() {
        headline = d0.clone();
    }
    // A local the port passed whose bytes the callee sees as all zero:
    // rt::Mem keeps locals in its own frame, which nothing behind the
    // Guest can read. Not a translation bug.
    let frame_hidden = local_diff(&d0).is_some()
        && d0.contains("in the port")
        && d0.rsplit("in the original, ").next().is_some_and(|p| {
            p.split(']')
                .next()
                .unwrap_or("")
                .split(", ")
                .all(|b| b.trim_start_matches('[') == "00")
        });
    let effect_kind = first_orig_effect
        .map(|i| t.orig[i].kind)
        .or(first_port_effect.map(|j| t.port[j].kind));
    let category = if frame_hidden {
        cause.clear();
        headline = format!("{headline}; the port's local is all zeros where the original's is not");
        let _ = writeln!(
            s,
            "### Check the runtime first\n\nThe port passes a pointer into its `rt::Mem` frame and the callee sees only zeros there. Before the translator's frame fix (flush and reload around calls) this happened for every local; with the fix in, it means the port never writes that local.\n"
        );
        "local passed to a callee is all zeros in the port"
    } else if d0.starts_with("port faulted") {
        "port faults or panics"
    } else if effect_kind == Some(Kind::Call) {
        "missing, extra or different call"
    } else if effect_kind.is_some() {
        "store differs (value, address or width)"
    } else if d0.starts_with("call #") {
        "call arguments differ"
    } else if d0.starts_with("return") {
        "return value only"
    } else if t.port_panic.is_some() {
        "port faults or panics"
    } else {
        "other"
    };
    if !cause.is_empty() {
        headline = format!("{headline}; {cause}");
    }
    if !log.is_empty() {
        let _ = writeln!(s, "<details><summary>Shrink steps</summary>\n\n```text");
        for l in log.iter().take(60) {
            let _ = writeln!(s, "{l}");
        }
        let _ = writeln!(s, "```\n</details>");
    }
    Some(Report {
        addr: port.addr,
        name: port.name.to_string(),
        category,
        headline,
        orig_place,
        port_place,
        text: s,
    })
}

thread_local! {
    static PANIC: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Record port panics (location and message) for the report. Call once.
pub fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if info.payload().is::<crate::guest::Stop>() {
            return;
        }
        let msg = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let at = info
            .location()
            .map(|l| {
                let f = l.file();
                let f = f.find("crates/").map_or(f, |i| &f[i..]);
                format!("{f}:{}", l.line())
            })
            .unwrap_or_default();
        PANIC.with(|p| *p.borrow_mut() = Some(format!("{msg} at {at}")));
        if std::thread::current().name() == Some("main")
            && std::env::var_os("TRIAGE_VERBOSE").is_some()
        {
            prev(info);
        }
    }));
}

#[cfg(test)]
mod place_tests {
    use super::file_line;

    #[test]
    fn places_with_and_without_a_column() {
        let at = |s| file_line(s);
        assert_eq!(at("/w/tests/triage.rs:32:5"), Some(("/w/tests/triage.rs".into(), 32)));
        assert_eq!(at(r"D:\w\tests\triage.rs:32"), Some(("D:/w/tests/triage.rs".into(), 32)));
        assert_eq!(at(r".\tests\triage.rs:32"), Some(("./tests/triage.rs".into(), 32)));
        assert_eq!(at("no line"), None);
    }
}
