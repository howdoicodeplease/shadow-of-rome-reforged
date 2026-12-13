//! Running a port against the original, case by case.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::panic::AssertUnwindSafe;

use ee_oracle::{is_stack, Args, CallOutcome, CallRecord, Machine, Memory, Trap};
use sor_ps2::Ps2F32;

use crate::guest::{canonical, Dispatch, PortCall, PortFault, PortGuest, Stop};
use crate::hw::{HwTrace, OracleHw};
use crate::inputs::{generate, Case};
use crate::respond::{call_args, stack_slot, CallArgs, Responder, ARG_REGS, STACK_MARK, STOP_PC};
use crate::sig::{Ret, Signature};
use crate::{Port, Source};

/// Failures kept per port for the report.
pub const KEEP_FAILURES: usize = 3;
/// Consecutive trapped cases, from the first, after which a port is left
/// inconclusive without running the rest.
pub const GIVE_UP_AFTER: u64 = 32;
/// Bytes below the stack top that hold stack arguments (8 per slot).
const STACK_ARG_SPAN: u32 = 0x400;
/// Traps kept per port when [`Checker::keep_traps`] is set.
const MAX_KEPT_TRAPS: usize = 256;
/// A port whose cases start from the base RAM image (`state{ram}`) is
/// verified only when at least this many of its passing cases had
/// distinct inputs: the image is the same in every case, so the inputs
/// that vary are the arguments and declared fields alone.
pub const MIN_DISTINCT_BASE_PASSES: u64 = 32;
/// Differing memory words shown per failure.
const MAX_WORD_LINES: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    /// Every case that ran matched, and at least half the cases ran.
    Verified,
    /// At least one case differs.
    Mismatch,
    /// The original trapped on most cases (hardware access, a bad pointer
    /// in random data, an unstubbed boundary): declare argument types or
    /// isolate more.
    Inconclusive,
    /// No declared signature and none in `signatures.tsv`.
    NoSignature,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Verified => "verified",
            Status::Mismatch => "MISMATCH",
            Status::Inconclusive => "inconclusive",
            Status::NoSignature => "no signature",
        }
    }
}

/// One failing case, ready to print.
#[derive(Debug, Clone)]
pub struct CaseFailure {
    pub index: u64,
    /// The inputs, one line each.
    pub inputs: Vec<String>,
    /// What differs, one line each.
    pub diffs: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct PortResult {
    pub addr: u32,
    pub name: String,
    pub source: Source,
    /// True when the signature came from the registry, false when from
    /// `signatures.tsv`.
    pub declared_sig: bool,
    /// Its inputs follow `tools/vcall` hints.
    pub hinted: bool,
    pub isolated: usize,
    pub cases: u64,
    pub passed: u64,
    pub failed: u64,
    /// Cases where the original trapped, so nothing could be compared.
    pub trapped: u64,
    pub first_trap: Option<String>,
    /// The original's traps by case number, when [`Checker::keep_traps`]
    /// is set (for signature inference).
    pub traps: Vec<(u64, Trap)>,
    pub failures: Vec<CaseFailure>,
    pub status: Status,
    /// Verified only because real captured inputs passed (see
    /// [`crate::captured::merge`]): the distinct captured cases that did.
    pub by_captures: Option<u64>,
    /// Why a pass needs a human look before it is trusted, e.g. inputs
    /// built from zero-filled objects, which reach fewer paths.
    pub review: Option<&'static str>,
    /// The vcall hints were dropped for this port: with them its original
    /// trapped too often to decide, without them it did not.
    pub hints_dropped: bool,
}

impl PortResult {
    /// The status as reports show it: a port verified only on captured
    /// inputs says so.
    pub fn status_text(&self) -> String {
        match (self.status, self.by_captures, self.review) {
            (Status::Verified, Some(n), _) => {
                format!("verified (captured only, {n} distinct cases)")
            }
            (Status::Verified, None, Some(why)) => format!("verified (review: {why})"),
            _ => self.status.label().to_string(),
        }
    }

    /// Verified on generated inputs alone, with nothing flagged for review.
    pub fn verified_outright(&self) -> bool {
        self.status == Status::Verified && self.by_captures.is_none() && self.review.is_none()
    }
}

/// The result of one case. `Fail` holds the diffs, as the report shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Fail(Vec<String>),
    /// The original trapped: nothing to compare.
    Trap(String),
}

enum Outcome {
    Pass,
    Fail(CaseFailure),
    Trap(String, Option<Trap>),
}

impl Outcome {
    fn verdict(self) -> Verdict {
        match self {
            Outcome::Pass => Verdict::Pass,
            Outcome::Fail(f) => Verdict::Fail(f.diffs),
            Outcome::Trap(t, _) => Verdict::Trap(t),
        }
    }
}

/// Runs ports against the original.
pub struct Checker {
    pub machine: Machine,
    pristine: Memory,
    pub sigs: BTreeMap<u32, Signature>,
    /// Static callees (`jal` and tail-`j` targets) of each game function.
    pub callees: BTreeMap<u32, BTreeSet<u32>>,
    /// Entry points isolated for every port besides its static callees:
    /// all game functions in the map, so a jump-table `jr` into another
    /// function is answered (and compared) like a call.
    pub entries: BTreeSet<u32>,
    dispatch: Dispatch,
    pub seed: u64,
    pub max_steps: u64,
    /// `tools/vcall` hints by function: objects the original calls through
    /// (see [`crate::hints`]).
    pub hints: BTreeMap<u32, Vec<crate::hints::Hint>>,
    /// Keep the original's traps in [`PortResult::traps`].
    pub keep_traps: bool,
    /// Memory that ports declared `state{ram}` start from (see
    /// [`crate::base`]). `None`: such ports cannot run and stay
    /// inconclusive.
    pub base_ram: Option<std::sync::Arc<crate::base::BaseRam>>,
    /// Bytes each callee loads through each integer argument (see
    /// [`Checker::learn_reads`]); empty: a fixed window.
    pub reads: std::sync::Arc<BTreeMap<(u32, usize), crate::reads::Extent>>,
}

impl Checker {
    /// `ports` are the ports a non-isolated call may dispatch to.
    pub fn new(
        machine: Machine,
        sigs: BTreeMap<u32, Signature>,
        callees: BTreeMap<u32, BTreeSet<u32>>,
        ports: &[Port],
    ) -> Checker {
        let mut sigs = sigs;
        for &(addr, text) in crate::ports::CALLEE_SIGNATURES {
            let (s, _) = crate::sig::parse_decl(text)
                .unwrap_or_else(|e| panic!("CALLEE_SIGNATURES {addr:#08x} {text:?}: {e}"));
            sigs.insert(addr, s);
        }
        Checker {
            pristine: machine.mem.clone(),
            machine,
            sigs,
            callees,
            entries: BTreeSet::new(),
            // Calls a port makes to a C library routine run its library
            // port (`sor_sim::sdk`, checked by tools/sdk-check), as the
            // original runs the routine itself.
            dispatch: sor_sim::sdk::LIBRARY
                .iter()
                .map(|p| (p.addr, p.run))
                .chain(ports.iter().map(|p| (p.addr, p.run)))
                .collect(),
            seed: 0x5EED_F00D_2005_0001,
            max_steps: 200_000,
            hints: BTreeMap::new(),
            keep_traps: false,
            base_ram: None,
            reads: Default::default(),
        }
    }

    /// For a `state{ram}` signature, load the base RAM image as both the
    /// memory and the copy cases are restored from. Returns what to put
    /// back with [`Checker::leave_base`]; `Err` when there is no image.
    fn enter_base(&mut self, sig: &Signature) -> Result<Option<(Memory, Memory)>, ()> {
        if !sig.base_state {
            return Ok(None);
        }
        let base = self.base_ram.clone().ok_or(())?;
        let mut m = self.machine.mem.clone();
        m.load_bytes(0, &base.ram).expect("32 MB of RAM");
        if let Some(spr) = &base.spr {
            m.load_bytes(ee_oracle::mem::SPR_BASE, spr)
                .expect("16 KB of scratchpad");
        }
        let mem = std::mem::replace(&mut self.machine.mem, m.clone());
        let pristine = std::mem::replace(&mut self.pristine, m);
        Ok(Some((mem, pristine)))
    }

    fn leave_base(&mut self, saved: Option<(Memory, Memory)>) {
        if let Some((mem, pristine)) = saved {
            self.machine.mem = mem;
            self.pristine = pristine;
        }
    }

    /// The seed a port's cases are generated from.
    pub fn port_seed(&self, addr: u32) -> u64 {
        self.seed ^ u64::from(addr).wrapping_mul(0x9E37_79B9_7F4A_7C15)
    }

    /// The callee responder a port is checked with.
    pub fn responder(&self, port: &Port) -> Responder {
        if port.run_callees {
            return Responder::default();
        }
        let mut callees = self.callees.get(&port.addr).cloned().unwrap_or_default();
        callees.extend(self.entries.iter().copied());
        let stops = port
            .sig
            .as_ref()
            .or_else(|| self.sigs.get(&port.addr))
            .map(|s| s.stop_at.clone())
            .unwrap_or_default();
        let r = Responder::new(
            callees
                .into_iter()
                .filter(|&c| c != port.addr)
                .map(|c| (c, self.sigs.get(&c).cloned()))
                .collect(),
        );
        r.with_stops(&stops).with_reads(self.reads.clone())
    }

    /// Work out, from their code, the bytes each function loads through
    /// its pointer arguments (see [`crate::reads`]).
    pub fn learn_reads(&mut self, functions: &[ee_oracle::graph::Function]) {
        let sigs = &self.sigs;
        self.reads = std::sync::Arc::new(crate::reads::all_extents(
            &self.machine.mem,
            functions,
            &|t| sigs.get(&t).map(|s| s.int_count()),
        ));
    }

    /// Check one port over a range of case numbers.
    pub fn check(&mut self, port: &Port, cases: Range<u64>) -> PortResult {
        let r = self.check_once(port, cases.clone());
        if !(r.hinted && r.status == Status::Inconclusive) {
            return r;
        }
        // The hints build deeper objects; for a few ports the original then
        // traps on most cases. Its result without them stands if that one
        // decides (a mismatch there is still a mismatch).
        let Some(h) = self.hints.remove(&port.addr) else {
            return r;
        };
        let mut plain = self.check_once(port, cases);
        self.hints.insert(port.addr, h);
        if plain.status == Status::Inconclusive {
            return r;
        }
        plain.hints_dropped = true;
        plain
    }

    fn check_once(&mut self, port: &Port, cases: Range<u64>) -> PortResult {
        let declared = port.sig.is_some();
        let hints = self.hints.get(&port.addr);
        let sig = port
            .sig
            .clone()
            .or_else(|| self.sigs.get(&port.addr).cloned())
            .map(|s| match hints {
                Some(h) => crate::hints::apply(&s, h),
                None => s,
            });
        let responder = self.responder(port);
        let mut r = PortResult {
            addr: port.addr,
            name: port.name.to_string(),
            source: port.source,
            declared_sig: declared,
            hinted: hints.is_some(),
            isolated: self.callees.get(&port.addr).map_or(0, |c| c.len()),
            cases: 0,
            passed: 0,
            failed: 0,
            trapped: 0,
            first_trap: None,
            traps: Vec::new(),
            failures: Vec::new(),
            status: Status::NoSignature,
            by_captures: None,
            review: None,
            hints_dropped: false,
        };
        let Some(sig) = sig else {
            return r;
        };
        let Ok(saved) = self.enter_base(&sig) else {
            r.status = Status::Inconclusive;
            r.first_trap = Some("declares state{ram}, but no --base-ram image was given".into());
            return r;
        };
        self.machine.stubs.clear();
        // The function under test runs even when the boundary table guards
        // its entry (hand-written assembly listed there as `System`).
        let guard = self.machine.guarded.remove(&port.addr);
        for c in responder.callees() {
            self.machine.stub(c, responder.stub(c));
        }
        let seed = self.port_seed(port.addr);
        let mut distinct = BTreeSet::new();
        for index in cases {
            r.cases += 1;
            let case = generate(&sig, seed, index, port.allow_alias);
            let key = sig.base_state.then(|| {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                case.hash(&mut h);
                h.finish()
            });
            match self.run_case(port, &sig, &responder, &case, index, None) {
                Outcome::Pass => {
                    r.passed += 1;
                    distinct.extend(key);
                }
                Outcome::Fail(f) => {
                    r.failed += 1;
                    if r.failures.len() < KEEP_FAILURES {
                        r.failures.push(f);
                    }
                }
                Outcome::Trap(t, trap) => {
                    r.trapped += 1;
                    r.first_trap.get_or_insert(format!("case {index}: {t}"));
                    if let Some(trap) = trap {
                        if self.keep_traps && r.traps.len() < MAX_KEPT_TRAPS {
                            r.traps.push((index, trap));
                        }
                    }
                }
            }
            // An original that traps on every one of the first cases will
            // not become comparable: stop instead of running into the step
            // limit a thousand times.
            if r.trapped == r.cases && r.cases >= GIVE_UP_AFTER {
                break;
            }
        }
        self.machine.stubs.clear();
        if let Some(name) = guard {
            self.machine.guarded.insert(port.addr, name);
        }
        self.leave_base(saved);
        r.status = if r.failed > 0 {
            Status::Mismatch
        } else if r.passed == 0 || r.passed * 2 < r.cases {
            Status::Inconclusive
        } else if sig.base_state && (distinct.len() as u64) < MIN_DISTINCT_BASE_PASSES {
            r.first_trap.get_or_insert(format!(
                "only {} distinct passing inputs on the base RAM image (needs {MIN_DISTINCT_BASE_PASSES})",
                distinct.len()
            ));
            Status::Inconclusive
        } else {
            Status::Verified
        };
        r
    }

    /// The signature a port is checked with.
    pub fn signature(&self, port: &Port) -> Option<Signature> {
        port.sig
            .clone()
            .or_else(|| self.sigs.get(&port.addr).cloned())
            .map(|s| match self.hints.get(&port.addr) {
                Some(h) => crate::hints::apply(&s, h),
                None => s,
            })
    }

    /// Run one given case exactly as [`Checker::check`] would (same
    /// isolation, responder and comparison), optionally tracing both sides.
    /// `None` when the port has no signature. Used by `triage`.
    pub fn check_case(
        &mut self,
        port: &Port,
        case: &Case,
        trace: Option<&mut crate::triage::Trace>,
    ) -> Option<Verdict> {
        let sig = self.signature(port)?;
        let saved = self.enter_base(&sig).ok()?;
        let responder = self.responder(port);
        self.machine.stubs.clear();
        let guard = self.machine.guarded.remove(&port.addr);
        for c in responder.callees() {
            self.machine.stub(c, responder.stub(c));
        }
        let out = self.run_case(port, &sig, &responder, case, 0, trace);
        self.machine.stubs.clear();
        if let Some(name) = guard {
            self.machine.guarded.insert(port.addr, name);
        }
        self.leave_base(saved);
        Some(out.verdict())
    }

    fn run_case(
        &mut self,
        port: &Port,
        sig: &Signature,
        responder: &Responder,
        case: &Case,
        index: u64,
        mut trace: Option<&mut crate::triage::Trace>,
    ) -> Outcome {
        for region in &case.memory {
            self.machine
                .mem
                .load_bytes(region.addr, &region.bytes)
                .expect("arenas are in RAM");
        }

        // The port first, on an overlay of the same memory.
        let (port_ret, port_writes, port_calls, port_fault, port_stopped, port_hw) = {
            responder.start_run();
            let mut g = PortGuest::new(&self.machine.mem, responder, &self.dispatch);
            g.budget = self.max_steps;
            g.hw = Some(sor_platform::hw::Hardware::new());
            let ret = std::panic::catch_unwind(AssertUnwindSafe(|| match trace.as_deref_mut() {
                Some(t) => {
                    let mut tg = crate::triage::TracingGuest::new(&mut g, t);
                    (port.run)(&mut tg, &case.ints, &case.floats)
                }
                None => (port.run)(&mut g, &case.ints, &case.floats),
            }));
            let ret = match ret {
                Ok(r) => r,
                Err(payload) => {
                    if !payload.is::<Stop>() {
                        let msg = payload
                            .downcast_ref::<&str>()
                            .map(|s| s.to_string())
                            .or_else(|| payload.downcast_ref::<String>().cloned())
                            .unwrap_or_else(|| "non-string panic".into());
                        g.fault = Some(PortFault::Panic(msg));
                    }
                    (0, Ps2F32::ZERO)
                }
            };
            let hw = g.hw.as_mut().map(HwTrace::take).unwrap_or_default();
            (ret, g.writes, g.calls, g.fault, g.stopped, hw)
        };

        // Fresh registers every case: a function that reads a register it
        // was not given sees zero, the same every time.
        self.machine.cpu = Default::default();
        let args = Args {
            int: case.ints.clone(),
            float: case.floats.clone(),
        };
        responder.clear_log();
        let device = OracleHw::attach(&mut self.machine.mem);
        let hook = trace
            .as_deref_mut()
            .map(|t| t.original_hook(responder.callees().collect()));
        self.machine.step_hook = hook.as_ref().map(|h| h.hook());
        let run = self.machine.run(port.addr, &args, self.max_steps);
        self.machine.step_hook = None;
        if let (Some(t), Some(h)) = (trace, hook) {
            t.finish_original(h, &self.machine.cpu, &self.machine.mem, &run);
        }
        self.machine.mem.io = None;
        let orig_hw = HwTrace::take(&mut device.borrow_mut().hw);
        let stub_log = responder.take_log();
        // A run that reached a stop callee ended there on purpose: compare
        // what it did up to that call.
        let stopped_run = match &run {
            Err(f) if f.trap == (Trap::Break { pc: STOP_PC }) => Some(CallOutcome {
                v0: 0,
                f0: Ps2F32::ZERO,
                f0_bits: 0,
                steps: f.steps,
                writes: f.writes.clone(),
                calls: f.calls.clone(),
            }),
            _ => None,
        };
        let compared = match (&run, &stopped_run) {
            (_, Some(s)) => Ok(s),
            (Ok(o), None) => Ok(o),
            (Err(f), None) => Err(f),
        };
        let outcome = match compared {
            Err(f) => {
                let first = f.to_string();
                Outcome::Trap(
                    first.lines().next().unwrap_or("").to_string(),
                    Some(f.trap.clone()),
                )
            }
            Ok(out) => {
                let mut diffs = Vec::new();
                if let Some(fault) = &port_fault {
                    diffs.push(format!("port faulted: {}", fault_text(fault)));
                }
                let orig_stopped = stopped_run.is_some();
                if orig_stopped != port_stopped {
                    diffs.push(format!(
                        "the {} reached a stop callee, the {} returned",
                        if orig_stopped { "original" } else { "port" },
                        if orig_stopped { "port" } else { "original" },
                    ));
                } else if !orig_stopped {
                    diff_return(sig.ret, out, port_ret, &mut diffs);
                }
                diff_memory(out, &port_writes, &mut diffs);
                self.diff_calls(out, &port_calls, &stub_log, &mut diffs);
                diff_hw(&orig_hw, &port_hw, &mut diffs);
                if diffs.is_empty() {
                    Outcome::Pass
                } else {
                    Outcome::Fail(CaseFailure {
                        index,
                        inputs: describe_case(case),
                        diffs,
                    })
                }
            }
        };

        // Put back every byte the case and the original changed.
        let written: Vec<(u32, u32)> = match &run {
            Ok(o) => o.writes.iter().map(|w| (w.addr, w.size as u32)).collect(),
            Err(f) => f.writes.iter().map(|w| (w.addr, w.size as u32)).collect(),
        };
        let regions = case.memory.iter().map(|m| (m.addr, m.bytes.len() as u32));
        // Stack arguments past the eighth are stored before the oracle
        // starts logging; put their slots back too, or a later function's
        // uninitialised locals would read them.
        let arg_slots = (ee_oracle::STACK_TOP - STACK_ARG_SPAN, STACK_ARG_SPAN);
        for (addr, len) in written
            .into_iter()
            .chain(regions)
            .chain(std::iter::once(arg_slots))
        {
            if let Ok(bytes) = self.pristine.read_bytes(addr, len) {
                self.machine
                    .mem
                    .load_bytes(addr, &bytes)
                    .expect("same mapping");
            }
        }
        outcome
    }

    fn diff_calls(
        &self,
        out: &CallOutcome,
        port: &[PortCall],
        stub_log: &[(u32, CallArgs)],
        diffs: &mut Vec<String>,
    ) {
        let mut stub_log = stub_log.iter();
        let orig: Vec<&CallRecord> = out.calls.iter().filter(|c| c.depth == 1).collect();
        let port: Vec<&PortCall> = port.iter().filter(|c| c.depth == 1).collect();
        for i in 0..orig.len().max(port.len()) {
            let (o, p) = (orig.get(i), port.get(i));
            let line = match (o, p) {
                (Some(o), Some(p)) => {
                    if o.target != p.target {
                        Some(format!(
                            "call #{i}: original calls {:#08x}, port calls {:#08x}",
                            o.target, p.target
                        ))
                    } else {
                        let callee = self.sigs.get(&o.target);
                        let ni = callee.map(|s| s.int_count()).unwrap_or(p.ints.len());
                        let nf = callee.map(|s| s.float_count()).unwrap_or(p.floats.len());
                        let stack = |float: bool, j: usize| {
                            stack_slot(callee, float, j)
                                .and_then(|k| o.stack_args.get(k).copied())
                                .unwrap_or(0)
                        };
                        let oi: Vec<u64> = (0..ni)
                            .map(|j| match j < ARG_REGS {
                                true => o.int_args[j],
                                false => stack(false, j),
                            })
                            .collect();
                        let of: Vec<u32> = (0..nf)
                            .map(|j| match j < ARG_REGS {
                                true => o.float_args[j].to_bits(),
                                // swc1 into the slot: its low word.
                                false => stack(true, j) as u32,
                            })
                            .collect();
                        let pf: Vec<u32> = p.floats.iter().map(|f| f.to_bits()).collect();
                        let mut oa = call_args(callee, &oi, &of);
                        mark_raw(&mut oa, &oi);
                        let pa = match &p.isolated {
                            Some(args) => {
                                // The original's stub saw this call too.
                                let seen = stub_log.next().filter(|(t, _)| *t == o.target);
                                if let Some((_, seen)) = seen {
                                    oa.pointees = seen.pointees.clone();
                                    oa.truncate(oa.ints.len());
                                }
                                args.clone()
                            }
                            None => {
                                let mut pa = call_args(callee, &p.ints, &pf);
                                mark_raw(&mut pa, &p.ints);
                                pa
                            }
                        };
                        if oa.ints != pa.ints || oa.floats != pa.floats {
                            Some(format!(
                                "call #{i} to {:#08x}: original args {} floats {:08x?}, port args {} floats {:08x?}",
                                o.target,
                                show_ints(&oa.ints),
                                oa.floats,
                                show_ints(&pa.ints),
                                pa.floats
                            ))
                        } else if oa.pointees != pa.pointees {
                            let j = oa
                                .pointees
                                .iter()
                                .zip(&pa.pointees)
                                .find(|(a, b)| a != b)
                                .map_or(0, |(a, _)| a.0);
                            let get = |c: &CallArgs| {
                                c.pointees
                                    .iter()
                                    .find(|(k, _)| *k == j)
                                    .map(|(_, b)| b.clone())
                                    .unwrap_or_default()
                            };
                            Some(format!(
                                "call #{i} to {:#08x}: argument {j} points at a local holding {:02x?} in the original, {:02x?} in the port",
                                o.target,
                                get(&oa),
                                get(&pa)
                            ))
                        } else {
                            None
                        }
                    }
                }
                (Some(o), None) => Some(format!(
                    "call #{i}: original calls {:#08x}, port makes no more calls",
                    o.target
                )),
                (None, Some(p)) => Some(format!(
                    "call #{i}: port calls {:#08x}, original makes no more calls",
                    p.target
                )),
                (None, None) => None,
            };
            if let Some(l) = line {
                diffs.push(l);
                break;
            }
        }
    }
}

/// Hardware register writes in order, then the DMA transfers they started.
fn diff_hw(orig: &HwTrace, port: &HwTrace, diffs: &mut Vec<String>) {
    let (o, p) = (&orig.writes, &port.writes);
    if let Some(i) = (0..o.len().max(p.len())).find(|&i| o.get(i) != p.get(i)) {
        let show = |w: Option<&(u32, u64)>| match w {
            Some((a, v)) => format!("{v:#x} to {a:#010x}"),
            None => "nothing".to_string(),
        };
        diffs.push(format!(
            "hardware write #{i}: original writes {}, port writes {} ({} vs {} register writes)",
            show(o.get(i)),
            show(p.get(i)),
            o.len(),
            p.len()
        ));
        return;
    }
    let (o, p) = (&orig.packets, &port.packets);
    if let Some(i) = (0..o.len().max(p.len())).find(|&i| o.get(i) != p.get(i)) {
        let show = |k: Option<&sor_platform::hw::DmaPacket>| match k {
            Some(k) => format!("{:?} {} bytes ({:?})", k.channel, k.data.len(), k.end),
            None => "none".to_string(),
        };
        let first = o
            .get(i)
            .zip(p.get(i))
            .and_then(|(a, b)| a.data.iter().zip(&b.data).position(|(x, y)| x != y));
        diffs.push(format!(
            "DMA transfer #{i}: original {}, port {}{}",
            show(o.get(i)),
            show(p.get(i)),
            first.map_or(String::new(), |b| format!(", first differing byte {b}"))
        ));
    }
}

/// Stack-pointer arguments compare as [`STACK_MARK`].
fn mark_raw(args: &mut CallArgs, raw: &[u64]) {
    for (slot, &v) in args.ints.iter_mut().zip(raw) {
        if crate::respond::is_frame_ptr(v as u32) {
            *slot = STACK_MARK;
        }
    }
}

fn show_ints(v: &[u64]) -> String {
    let parts: Vec<String> = v
        .iter()
        .map(|&x| {
            if x == STACK_MARK {
                "&local".to_string()
            } else {
                format!("{x:#x}")
            }
        })
        .collect();
    format!("[{}]", parts.join(", "))
}

fn fault_text(f: &PortFault) -> String {
    match f {
        PortFault::Access { addr, size, write } => format!(
            "{} of {size} bytes at {addr:#010x} (unmapped or misaligned)",
            if *write { "store" } else { "load" }
        ),
        PortFault::Call { target } => {
            format!("call to {target:#08x}, which is neither isolated nor ported")
        }
        PortFault::TooDeep => "port-to-port calls nested too deep".into(),
        PortFault::OverBudget => {
            "more loads, stores and calls than the step limit (runaway loop?)".into()
        }
        PortFault::Panic(m) => format!("panicked: {m}"),
    }
}

fn float_note(bits: u32) -> String {
    let p = Ps2F32::from_bits(bits);
    format!("{bits:08x} ({:e})", p.to_f64())
}

fn diff_return(ret: Ret, out: &CallOutcome, port: (u64, Ps2F32), diffs: &mut Vec<String>) {
    match ret {
        Ret::Void => {}
        Ret::Float => {
            // Raw register bits. A denormal pattern that was only loaded
            // (lwc1, no arithmetic) stays in `$f0` on the EE; a port must
            // return it too (ADR 0003), so this is not flushed.
            let (o, p) = (out.f0_bits, port.1.to_bits());
            if o != p {
                diffs.push(format!(
                    "return $f0: original {}, port {}",
                    float_note(o),
                    float_note(p)
                ));
            }
        }
        Ret::Int { .. } | Ret::Ptr => {
            let bits = match ret {
                Ret::Int { bits } => bits,
                _ => 32,
            };
            let mask = if bits >= 64 {
                u64::MAX
            } else {
                (1u64 << bits) - 1
            };
            let (o, p) = (out.v0 as u64 & mask, port.0 & mask);
            if o != p {
                diffs.push(format!(
                    "return $v0 (low {bits} bits): original {o:#x}, port {p:#x}"
                ));
            }
        }
    }
}

/// Final value of every byte stored, by canonical address.
fn byte_image(writes: impl Iterator<Item = (u32, u32, u128)>) -> BTreeMap<u32, u8> {
    let mut m = BTreeMap::new();
    for (addr, size, value) in writes {
        let base = canonical(addr);
        for i in 0..size {
            m.insert(base + i, (value >> (8 * i)) as u8);
        }
    }
    m
}

fn word_text(img: &BTreeMap<u32, u8>, w: u32) -> (String, Option<u32>) {
    let bytes: Vec<Option<u8>> = (0..4).map(|i| img.get(&(w + i)).copied()).collect();
    let text: String = bytes
        .iter()
        .rev()
        .map(|b| b.map_or("..".to_string(), |b| format!("{b:02x}")))
        .collect();
    let full = bytes
        .iter()
        .try_fold(0u32, |acc, b| b.map(|b| acc >> 8 | u32::from(b) << 24));
    (text, full)
}

/// The longest run of bytes stored from `at` on, at most `max`.
fn stored_run(img: &BTreeMap<u32, u8>, at: u32, max: u32) -> Vec<u8> {
    (0..max)
        .map_while(|i| img.get(&at.wrapping_add(i)).copied())
        .collect()
}

/// Bytes of a local compared behind a stored stack address, at most.
const MAX_STORED_LOCAL: u32 = 0x400;

/// Where both sides store the address of a local into memory, the address
/// differs only because the frames are laid out differently. Make such a
/// word equal in `mine` when, word by word:
/// - both sides store a whole aligned word, and both values are stack
///   addresses;
/// - the pairing is one to one over the case (the same original local is
///   always the same port local, and two original locals are never one
///   port local);
/// - what each side stored at its local, from that address on, agrees: the
///   shorter run must equal the start of the longer, and neither may be
///   empty unless both are.
///
/// Returns the words made equal.
fn match_stack_addresses(
    orig: &BTreeMap<u32, u8>,
    mine: &mut BTreeMap<u32, u8>,
    orig_stack: &BTreeMap<u32, u8>,
    mine_stack: &BTreeMap<u32, u8>,
) -> usize {
    let word = |img: &BTreeMap<u32, u8>, w: u32| -> Option<u32> {
        (0..4).try_fold(0u32, |acc, i| {
            img.get(&(w + i)).map(|&b| acc | u32::from(b) << (8 * i))
        })
    };
    let words: BTreeSet<u32> = orig.keys().map(|a| a & !3).collect();
    let mut fwd: BTreeMap<u32, u32> = BTreeMap::new();
    let mut back: BTreeMap<u32, u32> = BTreeMap::new();
    let mut matched = 0;
    for w in words {
        let (Some(o), Some(p)) = (word(orig, w), word(mine, w)) else {
            continue;
        };
        if o == p || !is_stack(o) || !is_stack(p) {
            continue;
        }
        if fwd.get(&o).is_some_and(|&q| q != p) || back.get(&p).is_some_and(|&q| q != o) {
            continue;
        }
        let ro = stored_run(orig_stack, o, MAX_STORED_LOCAL);
        let rp = stored_run(mine_stack, p, MAX_STORED_LOCAL);
        let n = ro.len().min(rp.len());
        if ro.is_empty() != rp.is_empty() || ro[..n] != rp[..n] {
            continue;
        }
        fwd.insert(o, p);
        back.insert(p, o);
        for i in 0..4 {
            if let Some(&b) = orig.get(&(w + i)) {
                mine.insert(w + i, b);
            }
        }
        matched += 1;
    }
    matched
}

fn diff_memory(out: &CallOutcome, port: &[(u32, u32, u128)], diffs: &mut Vec<String>) {
    let orig = byte_image(
        out.writes
            .iter()
            .filter(|w| !is_stack(w.addr))
            .map(|w| (w.addr, u32::from(w.size), w.value)),
    );
    // The same stack filter for both sides: a wild store into the oracle's
    // stack region is frame-local noise in either.
    let mut mine = byte_image(port.iter().copied().filter(|w| !is_stack(w.0)));
    if orig != mine {
        let orig_stack = byte_image(
            out.writes
                .iter()
                .filter(|w| is_stack(w.addr))
                .map(|w| (w.addr, u32::from(w.size), w.value)),
        );
        let mine_stack = byte_image(port.iter().copied().filter(|w| is_stack(w.0)));
        match_stack_addresses(&orig, &mut mine, &orig_stack, &mine_stack);
    }
    if orig == mine {
        return;
    }
    let words: BTreeSet<u32> = orig
        .keys()
        .chain(mine.keys())
        .filter(|a| orig.get(a) != mine.get(a))
        .map(|a| a & !3)
        .collect();
    diffs.push(format!(
        "memory: {} word(s) differ (original stored {} bytes, port {}); `..` = byte not stored",
        words.len(),
        orig.len(),
        mine.len()
    ));
    for &w in words.iter().take(MAX_WORD_LINES) {
        let (ot, of) = word_text(&orig, w);
        let (pt, pf) = word_text(&mine, w);
        let note = match (of, pf) {
            (Some(o), Some(p)) if (o >> 23) & 0xFF != 0 || (p >> 23) & 0xFF != 0 => format!(
                "  as floats {:e} vs {:e}",
                Ps2F32::from_bits(o).to_f64(),
                Ps2F32::from_bits(p).to_f64()
            ),
            _ => String::new(),
        };
        diffs.push(format!("  {w:#010x}  original {ot}  port {pt}{note}"));
    }
    if words.len() > MAX_WORD_LINES {
        diffs.push(format!("  ... {} more", words.len() - MAX_WORD_LINES));
    }
}

/// The inputs of a case, one line each.
pub fn describe_case(case: &Case) -> Vec<String> {
    let mut v = vec![format!(
        "int args {:#x?}{}",
        case.ints,
        if case.aliased {
            "  (pointer arguments aliased)"
        } else {
            ""
        }
    )];
    if !case.floats.is_empty() {
        let f: Vec<String> = case
            .floats
            .iter()
            .map(|f| float_note(f.to_bits()))
            .collect();
        v.push(format!("float args [{}]", f.join(", ")));
    }
    for m in &case.memory {
        let words: Vec<String> = m
            .bytes
            .chunks(4)
            .take(16)
            .map(|c| {
                let mut b = [0u8; 4];
                b[..c.len()].copy_from_slice(c);
                format!("{:08x}", u32::from_le_bytes(b))
            })
            .collect();
        let more = if m.bytes.len() > 64 { " ..." } else { "" };
        v.push(format!(
            "memory {:#010x} ({} bytes): {}{more}",
            m.addr,
            m.bytes.len(),
            words.join(" ")
        ));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn img(words: &[(u32, u32)]) -> BTreeMap<u32, u8> {
        byte_image(words.iter().map(|&(a, v)| (a, 4, u128::from(v))))
    }

    const O: u32 = 0x01FE_FFC0;
    const P: u32 = 0x01FE_0000;

    #[test]
    fn stored_local_addresses_match_when_the_locals_agree() {
        let orig = img(&[(0x18, O), (0x1c, 7)]);
        let mut mine = img(&[(0x18, P), (0x1c, 7)]);
        // The original's frame has a saved register right after the table.
        let os = img(&[(O, 1), (O + 4, 2), (O + 8, 0xdead)]);
        let ps = img(&[(P, 1), (P + 4, 2)]);
        assert_eq!(match_stack_addresses(&orig, &mut mine, &os, &ps), 1);
        assert_eq!(orig, mine);
    }

    #[test]
    fn stored_local_addresses_still_differ_when_the_locals_do() {
        let orig = img(&[(0x18, O)]);
        let os = img(&[(O, 1), (O + 4, 2)]);
        // Different contents.
        let mut mine = img(&[(0x18, P)]);
        let ps = img(&[(P, 1), (P + 4, 3)]);
        assert_eq!(match_stack_addresses(&orig, &mut mine, &os, &ps), 0);
        assert_ne!(orig, mine);
        // Nothing stored at the port's local while the original filled its.
        let mut mine = img(&[(0x18, P)]);
        assert_eq!(
            match_stack_addresses(&orig, &mut mine, &os, &BTreeMap::new()),
            0
        );
        // A stack address against a non-stack value.
        let mut mine = img(&[(0x18, 0x0040_0000)]);
        assert_eq!(match_stack_addresses(&orig, &mut mine, &os, &os), 0);
    }

    #[test]
    fn stored_local_addresses_must_pair_one_to_one() {
        // Two original locals stored, the port stores the same local twice.
        let orig = img(&[(0x18, O), (0x1c, O + 0x10)]);
        let mut mine = img(&[(0x18, P), (0x1c, P)]);
        let os = img(&[(O, 1), (O + 0x10, 1)]);
        let ps = img(&[(P, 1)]);
        assert_eq!(match_stack_addresses(&orig, &mut mine, &os, &ps), 1);
        assert_ne!(orig, mine);
    }
}
