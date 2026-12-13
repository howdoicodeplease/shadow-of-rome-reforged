//! Isolation: callees of the function under test are replaced, on both
//! sides, by the same deterministic responder.
//!
//! The oracle runs the original with each isolated callee stubbed; the port
//! reaches the same responder through [`Guest::call`](sor_sim::guest::Guest).
//! Both get the same return values for the same arguments, so the caller is
//! tested on its own, and the calls it makes are compared from the trace
//! (target and arguments, in order). A responder writes no memory.
//!
//! An argument that points into the stack band is a pointer to one of the
//! caller's locals. Where a local lives is frame layout, which a port does
//! not reproduce, so such an argument compares as [`STACK_MARK`] on both
//! sides, and the bytes it points to are compared instead.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use ee_oracle::{is_stack, Stub, StubCtx, Trap};
use sor_ps2::Ps2F32;

use crate::inputs::extend;
use crate::reads::Extent;
use crate::sig::{Arg, Ret, Signature};
use std::sync::Arc;

/// The isolated callees, with their signatures when known.
#[derive(Debug, Clone, Default)]
pub struct Responder {
    callees: Rc<BTreeMap<u32, Option<Signature>>>,
    /// The original's isolated calls in this case, in order, as its stubs
    /// saw them (with the bytes behind stack pointers).
    log: Rc<RefCell<Vec<(u32, CallArgs)>>>,
    /// Callees at which a run ends.
    stops: Rc<BTreeSet<u32>>,
    /// Pointer answers handed out so far in this run.
    handed: Rc<Cell<u32>>,
    /// Pointer answers by call, so that the same call answers the same
    /// pointer however often it is made (a getter).
    memo: Rc<RefCell<BTreeMap<(u32, CallArgs), u32>>>,
    /// Bytes each callee loads through each integer argument, where its
    /// code says (see [`crate::reads`]): only those are compared behind a
    /// stack pointer.
    reads: Arc<BTreeMap<(u32, usize), Extent>>,
}

/// Arenas for callees that return a pointer (`__nw`, `malloc`, getters).
/// The first call with given arguments in a run gets the next arena,
/// `RESPONSE_BASE + n * RESPONSE_SPAN`; the same call again gets the same
/// arena (a getter returns the same object, and C leaves the order of two
/// calls in one expression to the compiler). An allocator in
/// [`crate::ports::ALLOCATORS`] gets a new arena every call. Arenas hold
/// whatever the image holds there (zeros).
pub const RESPONSE_BASE: u32 = 0x0180_0000;
pub const RESPONSE_SPAN: u32 = 0x1_0000;
const RESPONSE_ARENAS: u32 = 0x60;

/// The `break` pc an oracle stub reports when a run reaches a stop callee.
pub const STOP_PC: u32 = 0xFFFF_FFF0;
/// What a stack-pointer argument compares as.
pub const STACK_MARK: u64 = 0x5354_4143_4B00_0000;

/// Bytes compared behind a stack-pointer argument whose pointee size is
/// not declared.
pub const STACK_POINTEE: u32 = 16;

/// The most bytes compared behind one stack-pointer argument.
const MAX_STACK_POINTEE: u32 = 0x100;

/// Arguments an unknown callee might take, in registers.
const UNKNOWN_ARGS: usize = 8;

/// One call's arguments as both sides compare them: the callee's declared
/// integer arguments truncated and extended by type, and its float
/// arguments as bits. Without a signature: whatever the port passed, low 32
/// bits.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CallArgs {
    pub ints: Vec<u64>,
    pub floats: Vec<u32>,
    /// For each integer argument that pointed into the stack band: its
    /// index and the bytes there at the call.
    pub pointees: Vec<(usize, Vec<u8>)>,
}

impl CallArgs {
    /// Keep the first `n` integer arguments.
    pub fn truncate(&mut self, n: usize) {
        self.ints.truncate(n);
        self.pointees.retain(|(j, _)| *j < n);
    }
}

/// Bytes to compare behind integer argument `j` of a call to a callee with
/// signature `sig`.
fn pointee_len(sig: Option<&Signature>, j: usize) -> u32 {
    let declared = sig.and_then(|s| s.args.iter().filter(|a| !a.is_float()).nth(j));
    match declared {
        // An untyped `ptr` says nothing about the size.
        Some(a @ Arg::Ptr(p)) if *a != Arg::PTR => p.size.min(MAX_STACK_POINTEE),
        _ => STACK_POINTEE,
    }
}

/// An argument that points into the call stack: a local's address, or
/// `STACK_TOP` itself, one past the top frame's last local
/// (`Clear_mem(fv, fv + 4)` with `fv` at the top of the frame), which is an
/// end pointer into the frame, not a heap address.
pub fn is_frame_ptr(v: u32) -> bool {
    is_stack(v) || v & 0x0FFF_FFFF == ee_oracle::STACK_TOP
}

/// Replace stack-pointer arguments (judged on the raw values `raw`) by
/// [`STACK_MARK`] and read what they point to.
///
/// `extent(j)`: the bytes the callee loads through argument `j`, when its
/// code says; only those are read. Otherwise a fixed window (the declared
/// pointee size, or [`STACK_POINTEE`] bytes).
pub fn mark_stack(
    args: &mut CallArgs,
    sig: Option<&Signature>,
    raw: &[u64],
    extent: &dyn Fn(usize) -> Option<Extent>,
    peek: &mut dyn FnMut(u32, u32) -> Vec<u8>,
) {
    for (j, &v) in raw.iter().enumerate() {
        if is_frame_ptr(v as u32) {
            if let Some(slot) = args.ints.get_mut(j) {
                *slot = STACK_MARK;
            }
            let bytes = match extent(j) {
                Some(e) if e.is_empty() => Vec::new(),
                Some(e) => peek((v as u32).wrapping_add(e.lo as u32), e.len()),
                None => peek(v as u32, pointee_len(sig, j)),
            };
            args.pointees.push((j, bytes));
        }
    }
}

fn mix(mut h: u64, v: u64) -> u64 {
    h ^= v.wrapping_add(0x9E37_79B9_7F4A_7C15);
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^ (h >> 31)
}

/// Normalise one integer argument by its declared kind.
pub fn norm_int(arg: Option<Arg>, v: u64) -> u64 {
    match arg {
        Some(Arg::Int { bits, signed }) => extend(v, bits, signed),
        Some(Arg::Ptr(_)) | Some(Arg::Range { .. }) | Some(Arg::Float) | Some(Arg::FRange { .. }) | None => {
            extend(v, 32, true)
        }
    }
}

/// Registers per argument class under the EE's EABI: a0-a3/t0-t3 for
/// integers, f12-f19 for floats.
pub const ARG_REGS: usize = 8;

/// Where the arguments that do not fit in registers go: the outgoing
/// stack slots (8 bytes each from `$sp` at entry), in declaration order,
/// integers and floats sharing them. Each entry is (is_float, index within
/// its class) for slot 0, 1, ...
pub fn stack_slots(sig: &Signature) -> Vec<(bool, usize)> {
    let (mut ni, mut nf) = (0, 0);
    let mut out = Vec::new();
    for a in &sig.args {
        let (n, f) = if a.is_float() {
            (&mut nf, true)
        } else {
            (&mut ni, false)
        };
        if *n >= ARG_REGS {
            out.push((f, *n));
        }
        *n += 1;
    }
    out
}

/// The stack slot of integer (`float` false) or float argument `i`, when
/// it is passed on the stack.
pub fn stack_slot(sig: Option<&Signature>, float: bool, i: usize) -> Option<usize> {
    if i < ARG_REGS {
        return None;
    }
    match sig {
        Some(s) => stack_slots(s).iter().position(|&k| k == (float, i)),
        // Undeclared: integers only.
        None => (!float).then_some(i - ARG_REGS),
    }
}

/// The integer and float arguments a call is compared on.
pub fn call_args(sig: Option<&Signature>, ints: &[u64], floats: &[u32]) -> CallArgs {
    match sig {
        Some(s) => {
            let kinds: Vec<Arg> = s.args.iter().copied().filter(|a| !a.is_float()).collect();
            CallArgs {
                ints: kinds
                    .iter()
                    .zip(ints)
                    .map(|(k, &v)| norm_int(Some(*k), v))
                    .collect(),
                floats: floats.iter().take(s.float_count()).copied().collect(),
                pointees: Vec::new(),
            }
        }
        None => CallArgs {
            ints: ints.iter().map(|&v| norm_int(None, v)).collect(),
            floats: floats.to_vec(),
            pointees: Vec::new(),
        },
    }
}

impl Responder {
    pub fn new(callees: BTreeMap<u32, Option<Signature>>) -> Responder {
        Responder {
            callees: Rc::new(callees),
            log: Rc::default(),
            stops: Rc::default(),
            handed: Rc::default(),
            memo: Rc::default(),
            reads: Arc::default(),
        }
    }

    /// Compare only the bytes callees load behind stack pointers (see
    /// [`crate::reads`]).
    pub fn with_reads(mut self, reads: Arc<BTreeMap<(u32, usize), Extent>>) -> Responder {
        self.reads = reads;
        self
    }

    /// End runs at calls to these callees (isolated too).
    pub fn with_stops(mut self, stops: &[u32]) -> Responder {
        let mut callees = (*self.callees).clone();
        for &s in stops {
            callees.entry(s).or_insert(None);
        }
        self.callees = Rc::new(callees);
        self.stops = Rc::new(stops.iter().copied().collect());
        self
    }

    pub fn stops_at(&self, addr: u32) -> bool {
        self.stops.contains(&addr)
    }

    /// Start one side of a case: pointer answers count from the first
    /// arena again.
    pub fn start_run(&self) {
        self.handed.set(0);
        self.memo.borrow_mut().clear();
    }

    pub fn isolates(&self, addr: u32) -> bool {
        self.callees.contains_key(&addr)
    }

    pub fn callees(&self) -> impl Iterator<Item = u32> + '_ {
        self.callees.keys().copied()
    }

    pub fn signature(&self, addr: u32) -> Option<&Signature> {
        self.callees.get(&addr).and_then(|s| s.as_ref())
    }

    /// Start a case: forget the original's calls.
    pub fn clear_log(&self) {
        self.log.borrow_mut().clear();
        self.start_run();
    }

    /// The original's isolated calls in this case.
    pub fn take_log(&self) -> Vec<(u32, CallArgs)> {
        std::mem::take(&mut self.log.borrow_mut())
    }

    /// Return values for a call, from the target and the normalised
    /// arguments only (with the bytes behind stack pointers). A callee
    /// without a signature answers from its target alone: the original's
    /// stub cannot know how many arguments it takes.
    fn answer(&self, target: u32, args: &CallArgs) -> (u64, Ps2F32) {
        let mut h = mix(0, u64::from(target));
        if self.signature(target).is_some() {
            for &v in &args.ints {
                h = mix(h, v);
            }
            for &f in &args.floats {
                h = mix(h, u64::from(f) | 1 << 40);
            }
            for (j, bytes) in &args.pointees {
                h = mix(h, *j as u64 | 2 << 40);
                for &b in bytes {
                    h = mix(h, u64::from(b));
                }
            }
        }
        // Small values most of the time: flags, counts, indices.
        let raw = if h & 3 != 0 { (h >> 8) & 3 } else { h >> 16 };
        let sig = self.signature(target);
        let v0 = match sig.map(|s| (s.ret, s.ret_range)) {
            Some((_, Some((lo, hi)))) => {
                let span = (i64::from(hi) - i64::from(lo) + 1) as u64;
                extend((i64::from(lo) + (raw % span) as i64) as u64, 32, true)
            }
            Some((Ret::Int { bits }, None)) => extend(raw, bits, true),
            Some((Ret::Ptr, None)) => match self.pointer_answer(target, args) {
                Some(p) => extend(u64::from(p), 32, true),
                None => extend(raw, 32, true),
            },
            _ => extend(raw, 32, true),
        };
        let fbits = ((h >> 20) as u32 & 0x807F_FFFF) | ((120 + (h >> 56) as u32 % 16) << 23);
        (v0, Ps2F32::from_bits(fbits))
    }

    fn pointer_answer(&self, target: u32, args: &CallArgs) -> Option<u32> {
        let key = (target, args.clone());
        let fresh = crate::ports::ALLOCATORS.contains(&target);
        if !fresh {
            if let Some(&p) = self.memo.borrow().get(&key) {
                return Some(p);
            }
        }
        let n = self.handed.get();
        if n >= RESPONSE_ARENAS {
            return None;
        }
        self.handed.set(n + 1);
        let p = RESPONSE_BASE + n * RESPONSE_SPAN;
        if !fresh {
            self.memo.borrow_mut().insert(key, p);
        }
        Some(p)
    }

    /// The port's side of an isolated call: the arguments as compared, and
    /// the answer.
    pub fn respond(
        &self,
        target: u32,
        ints: &[u64],
        floats: &[Ps2F32],
        peek: &mut dyn FnMut(u32, u32) -> Vec<u8>,
    ) -> (CallArgs, (u64, Ps2F32)) {
        let sig = self.signature(target);
        let fb: Vec<u32> = floats.iter().map(|f| f.to_bits()).collect();
        let mut args = call_args(sig, ints, &fb);
        let n = sig.map_or(ints.len().min(UNKNOWN_ARGS), |s| s.int_count());
        mark_stack(
            &mut args,
            sig,
            &ints[..n.min(ints.len())],
            &|j| self.reads.get(&(target, j)).copied(),
            peek,
        );
        let answer = self.answer(target, &args);
        (args, answer)
    }

    /// The oracle's side: a stub for `target` that gives the same answers.
    pub fn stub(&self, target: u32) -> Stub {
        let me = self.clone();
        Stub::func(move |ctx: &mut StubCtx<'_>| -> Result<(), Trap> {
            let sig = me.signature(target);
            let (ni, nf) = match sig {
                Some(s) => (s.int_count(), s.float_count()),
                None => (UNKNOWN_ARGS, 0),
            };
            let slot = |i: usize, float: bool| -> Result<u64, Trap> {
                match stack_slot(sig, float, i) {
                    Some(k) => {
                        let a = ctx.cpu.r32(29).wrapping_add(8 * k as u32);
                        ctx.mem
                            .read(a, 8)
                            .map(|v| v as u64)
                            .map_err(|fault| Trap::Mem {
                                pc: ctx.cpu.pc,
                                fault,
                            })
                    }
                    None => ctx.arg(i),
                }
            };
            let ints = (0..ni)
                .map(|i| slot(i, false))
                .collect::<Result<Vec<_>, _>>()?;
            let floats = (0..nf)
                .map(|i| match i < ARG_REGS {
                    true => Ok(ctx.farg(i).to_bits()),
                    // swc1 into the slot: its low word.
                    false => slot(i, true).map(|v| v as u32),
                })
                .collect::<Result<Vec<u32>, _>>()?;
            let mut args = call_args(sig, &ints, &floats);
            let mem = &*ctx.mem;
            mark_stack(
                &mut args,
                sig,
                &ints,
                &|j| me.reads.get(&(target, j)).copied(),
                &mut |a, n| mem.read_bytes(a, n).unwrap_or_default(),
            );
            if me.stops_at(target) {
                me.log.borrow_mut().push((target, args));
                return Err(Trap::Break { pc: STOP_PC });
            }
            let (v0, f0) = me.answer(target, &args);
            me.log.borrow_mut().push((target, args));
            ctx.ret(v0 as i64);
            ctx.ret_f(f0);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn responder() -> Responder {
        let mut m = BTreeMap::new();
        m.insert(0x3000, Some(Signature::new(Ret::Ptr, vec![Arg::INT])));
        m.insert(0x226b20, Some(Signature::new(Ret::Ptr, vec![Arg::UINT])));
        Responder::new(m)
    }

    fn call(r: &Responder, t: u32, a: u64) -> u32 {
        r.respond(t, &[a], &[], &mut |_, _| Vec::new()).1 .0 as u32
    }

    #[test]
    fn stack_pointees_cover_only_the_bytes_the_callee_loads() {
        let sp = 0x01FE_FF00u32;
        let peek = |a: u32, n: u32| (0..n).map(|i| (a + i) as u8).collect::<Vec<u8>>();
        let mut args = call_args(None, &[u64::from(sp)], &[]);
        let e = Extent { lo: 2, hi: 4 };
        mark_stack(
            &mut args,
            None,
            &[u64::from(sp)],
            &|_| Some(e),
            &mut |a, n| peek(a, n),
        );
        assert_eq!(args.ints, vec![STACK_MARK]);
        assert_eq!(args.pointees, vec![(0, vec![0x02, 0x03])]);
        // Unknown: the fixed window.
        let mut args = call_args(None, &[u64::from(sp)], &[]);
        mark_stack(&mut args, None, &[u64::from(sp)], &|_| None, &mut |a, n| {
            peek(a, n)
        });
        assert_eq!(args.pointees[0].1.len(), STACK_POINTEE as usize);
        // Never loaded: nothing compared, but still a stack pointer.
        let mut args = call_args(None, &[u64::from(sp)], &[]);
        let none = Extent { lo: 0, hi: 0 };
        mark_stack(
            &mut args,
            None,
            &[u64::from(sp)],
            &|_| Some(none),
            &mut |a, n| peek(a, n),
        );
        assert_eq!(args.pointees, vec![(0, Vec::new())]);
    }

    #[test]
    fn end_of_top_frame_is_a_stack_pointer() {
        let top = u64::from(ee_oracle::STACK_TOP);
        let mut args = call_args(None, &[top, 0x0100_0000], &[]);
        let none = Extent { lo: 0, hi: 0 };
        mark_stack(
            &mut args,
            None,
            &[top, 0x0100_0000],
            &|_| Some(none),
            &mut |_, _| Vec::new(),
        );
        assert_eq!(args.ints[0], STACK_MARK);
        assert_ne!(args.ints[1], STACK_MARK);
    }

    #[test]
    fn arguments_past_eight_per_class_go_to_stack_slots_in_order() {
        // sceVu0ViewScreenMatrix: a pointer and nine floats.
        let mut args = vec![Arg::INT];
        args.extend([Arg::Float; 9]);
        let s = Signature::new(Ret::Void, args);
        assert_eq!(stack_slots(&s), vec![(true, 8)]);
        assert_eq!(stack_slot(Some(&s), true, 8), Some(0));
        assert_eq!(stack_slot(Some(&s), true, 7), None);
        // Overflowing ints and floats share the slots in declaration order.
        let mut args = vec![Arg::INT; 9];
        args.extend([Arg::Float; 9]);
        args.push(Arg::INT);
        let s = Signature::new(Ret::Void, args);
        assert_eq!(stack_slots(&s), vec![(false, 8), (true, 8), (false, 9)]);
        assert_eq!(stack_slot(Some(&s), false, 9), Some(2));
        assert_eq!(stack_slot(None, false, 9), Some(1));
        assert_eq!(stack_slot(None, true, 9), None);
    }

    #[test]
    fn getters_answer_the_same_pointer_for_the_same_call() {
        let r = responder();
        r.start_run();
        let a = call(&r, 0x3000, 1);
        assert_eq!(a, RESPONSE_BASE);
        assert_eq!(call(&r, 0x3000, 2), RESPONSE_BASE + RESPONSE_SPAN);
        assert_eq!(call(&r, 0x3000, 1), a);
        r.start_run();
        assert_eq!(call(&r, 0x3000, 2), RESPONSE_BASE, "a new run starts over");
    }

    #[test]
    fn allocators_answer_a_new_pointer_every_call() {
        let r = responder();
        r.start_run();
        let a = call(&r, 0x226b20, 0x40);
        assert_ne!(call(&r, 0x226b20, 0x40), a);
    }

    #[test]
    fn a_return_range_bounds_every_answer() {
        let (sig, _) = crate::sig::parse_decl("int{-1..3}(int)").unwrap();
        let mut m = BTreeMap::new();
        m.insert(0x4000, Some(sig));
        let r = Responder::new(m);
        r.start_run();
        let got: Vec<i32> = (0..2000).map(|a| call(&r, 0x4000, a) as i32).collect();
        assert!(got.iter().all(|v| (-1..=3).contains(v)), "{got:?}");
        assert!(got.contains(&-1) && got.contains(&3));
    }
}
