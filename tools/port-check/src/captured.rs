//! Captured cases: real inputs taken from the running game.
//!
//! Generated inputs cannot reach functions whose original crashes on
//! synthetic data (objects full of pointers, lists, live game state).
//! `tools/ee-capture` pauses the real game in PCSX2 at a function's entry,
//! saves a state, and turns that state into a [`CapturedCase`]: the
//! argument registers, plus every 4 KB page of RAM (and scratchpad) the
//! original read when it ran on that state under the same callee
//! isolation as `port-check run`. Pages equal to the ELF's own image are
//! left out.
//!
//! A captured case is checked exactly like a generated one
//! ([`Checker::check_case`]): the same responder, the same comparison of
//! return value, stores, calls and hardware traffic. Only the inputs
//! differ. Case files hold game memory: they live under `captures/`,
//! which is git-ignored, and are never committed.
//!
//! File format (`.sorcase`, little-endian):
//!
//! ```text
//! "SORCASE1"
//! u32 function address
//! u32 entry $sp (the real one, for reference), u32 entry $ra
//! u32 n_ints,   n_ints   x u64  (a0-a3, t0-t3, then stack slots)
//! u32 n_floats, n_floats x u32  (f12.. raw bits)
//! u32 n_source, n_source bytes  (UTF-8: where the case came from)
//! u32 n_regions, then per region: u32 addr, u32 len, len bytes
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ee_oracle::mem::{RAM_SIZE, SPR_BASE, SPR_SIZE};
use ee_oracle::{Args, Cpu, Memory};
use sor_ps2::Ps2F32;

use crate::check::{CaseFailure, Checker, PortResult, Status, Verdict, KEEP_FAILURES};
use crate::inputs::{Case, Region};
use crate::Port;

const MAGIC: &[u8; 8] = b"SORCASE1";
/// Granule in which memory is captured.
pub const PAGE: u32 = 0x1000;
/// Bytes captured behind each pointer-looking call argument (the
/// responder reads up to 256 bytes behind it).
const POINTEE_SPAN: u32 = 0x100;
/// Captured cases with distinct inputs a port needs, all passing, to count
/// as verified when its generated cases alone are inconclusive.
pub const DEFAULT_MIN_PASSES: u64 = 5;

/// One real input for one function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedCase {
    pub func: u32,
    /// `$sp` at the real entry (the case itself runs on the oracle's
    /// stack; this is kept to explain pointers into the caller's frame).
    pub entry_sp: u32,
    pub entry_ra: u32,
    pub ints: Vec<u64>,
    pub floats: Vec<u32>,
    /// Free text: save state, hit number, time.
    pub source: String,
    /// (address, bytes): main RAM by its kuseg address, scratchpad at
    /// `0x7000_0000`.
    pub regions: Vec<(u32, Vec<u8>)>,
}

impl CapturedCase {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut v =
            Vec::with_capacity(64 + self.regions.iter().map(|r| r.1.len() + 8).sum::<usize>());
        v.extend_from_slice(MAGIC);
        for x in [self.func, self.entry_sp, self.entry_ra] {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v.extend_from_slice(&(self.ints.len() as u32).to_le_bytes());
        for i in &self.ints {
            v.extend_from_slice(&i.to_le_bytes());
        }
        v.extend_from_slice(&(self.floats.len() as u32).to_le_bytes());
        for f in &self.floats {
            v.extend_from_slice(&f.to_le_bytes());
        }
        v.extend_from_slice(&(self.source.len() as u32).to_le_bytes());
        v.extend_from_slice(self.source.as_bytes());
        v.extend_from_slice(&(self.regions.len() as u32).to_le_bytes());
        for (a, b) in &self.regions {
            v.extend_from_slice(&a.to_le_bytes());
            v.extend_from_slice(&(b.len() as u32).to_le_bytes());
            v.extend_from_slice(b);
        }
        v
    }

    pub fn from_bytes(b: &[u8]) -> Result<CapturedCase, String> {
        let mut r = Reader { b, at: 0 };
        if r.take(8)? != MAGIC {
            return Err("not a .sorcase file (bad magic)".into());
        }
        let func = r.u32()?;
        let entry_sp = r.u32()?;
        let entry_ra = r.u32()?;
        let n = r.count(8)?;
        let ints = (0..n).map(|_| r.u64()).collect::<Result<_, _>>()?;
        let n = r.count(4)?;
        let floats = (0..n).map(|_| r.u32()).collect::<Result<_, _>>()?;
        let n = r.count(1)?;
        let source = String::from_utf8_lossy(r.take(n)?).into_owned();
        let n = r.count(8)?;
        let mut regions = Vec::with_capacity(n);
        for _ in 0..n {
            let addr = r.u32()?;
            let len = r.count(1)?;
            regions.push((addr, r.take(len)?.to_vec()));
        }
        if r.at != b.len() {
            return Err(format!("{} trailing bytes", b.len() - r.at));
        }
        Ok(CapturedCase {
            func,
            entry_sp,
            entry_ra,
            ints,
            floats,
            source,
            regions,
        })
    }

    /// The case as `port-check` runs it.
    pub fn to_case(&self) -> Case {
        Case {
            ints: self.ints.clone(),
            floats: self.floats.iter().map(|&b| Ps2F32::from_bits(b)).collect(),
            memory: self
                .regions
                .iter()
                .map(|(a, b)| Region {
                    addr: *a,
                    bytes: b.clone(),
                    path: Vec::new(),
                })
                .collect(),
            aliased: false,
        }
    }

    /// Bytes of captured memory.
    pub fn memory_bytes(&self) -> usize {
        self.regions.iter().map(|r| r.1.len()).sum()
    }
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).filter(|&e| e <= self.b.len());
        let end = end.ok_or_else(|| format!("truncated at byte {}", self.at))?;
        let s = &self.b[self.at..end];
        self.at = end;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().expect("4")))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().expect("8")))
    }
    /// A count whose items take at least `item` bytes each.
    fn count(&mut self, item: usize) -> Result<usize, String> {
        let n = self.u32()? as usize;
        if n.saturating_mul(item) > self.b.len() - self.at {
            return Err(format!("count {n} runs past the end"));
        }
        Ok(n)
    }
}

/// Every `.sorcase` under `dir`, by function. Files sit in
/// `<dir>/<addr>/` (any name ending in `.sorcase`) or directly in `dir`;
/// the function comes from the file itself.
pub fn load_dir(dir: &Path) -> Result<BTreeMap<u32, Vec<(PathBuf, CapturedCase)>>, String> {
    let mut files = Vec::new();
    collect(dir, 0, &mut files)?;
    files.sort();
    let mut out: BTreeMap<u32, Vec<(PathBuf, CapturedCase)>> = BTreeMap::new();
    for f in files {
        let bytes = std::fs::read(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        let c = CapturedCase::from_bytes(&bytes).map_err(|e| format!("{}: {e}", f.display()))?;
        out.entry(c.func).or_default().push((f, c));
    }
    Ok(out)
}

fn collect(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let rd = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for e in rd {
        let p = e.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        if p.is_dir() && depth < 2 {
            collect(&p, depth + 1, out)?;
        } else if p.extension().is_some_and(|x| x == "sorcase") {
            out.push(p);
        }
    }
    Ok(())
}

/// The machine state at a real function entry, as `ee-capture` read it
/// from a save state taken there.
pub struct Entry<'a> {
    /// All 32 MB of EE RAM, with the capture hooks already taken out.
    pub ram: &'a [u8],
    /// The 16 KB scratchpad (empty when the state had none).
    pub spr: &'a [u8],
    /// GPRs at entry (128-bit, as the EE holds them).
    pub gpr: [u128; 32],
    /// FPRs at entry, raw bits.
    pub fpr: [u32; 32],
    pub source: String,
}

/// What [`extract`] found.
pub struct Extracted {
    pub case: CapturedCase,
    /// The case run through [`Checker::check_case`] against the port.
    pub verdict: Option<Verdict>,
    /// Pages the original read.
    pub pages_read: usize,
}

/// Number of integer arguments in the port's signature (registers and
/// stack), at least the eight argument registers.
fn int_arg_count(checker: &Checker, port: &Port) -> usize {
    checker
        .signature(port)
        .map(|s| s.args.iter().filter(|a| !a.is_float()).count())
        .unwrap_or(0)
        .max(ee_oracle::hle::INT_ARG_REGS.len())
}

/// Page-aligned canonical address of a RAM or scratchpad byte, or `None`
/// for anything else (hardware, unmapped).
fn page_of(addr: u32) -> Option<u32> {
    if (SPR_BASE..SPR_BASE + SPR_SIZE).contains(&addr) {
        return Some(addr & !(PAGE - 1));
    }
    match addr >> 28 {
        0x0 | 0x2 | 0x3 | 0x8 | 0x9 | 0xA | 0xB if addr & 0x0FFF_FFFF < RAM_SIZE => {
            Some((addr & 0x0FFF_FFFF) & !(PAGE - 1))
        }
        _ => None,
    }
}

/// Load addresses (and sizes) an instruction reads, from its word and the
/// registers before it runs.
fn load_access(cpu: &Cpu, w: u32) -> Option<(u32, u32)> {
    let size = match w >> 26 {
        0x20 | 0x24 => 1,                      // lb lbu
        0x21 | 0x25 => 2,                      // lh lhu
        0x22 | 0x23 | 0x26 | 0x27 | 0x31 => 4, // lwl lw lwr lwu lwc1
        0x1A | 0x1B | 0x37 => 8,               // ldl ldr ld
        0x1E | 0x36 => 16,                     // lq lqc2
        _ => return None,
    };
    let base = cpu.r32(((w >> 21) & 31) as usize);
    let addr = base.wrapping_add(w as u16 as i16 as i32 as u32);
    Some((addr, size))
}

/// Turn a real entry into a captured case for `port`: run the original on
/// the whole snapshot under the port's callee isolation, note every page it
/// reads, and keep those that differ from the ELF image. The case is then
/// checked against the port once, from the trimmed memory.
pub fn extract(checker: &mut Checker, port: &Port, entry: &Entry<'_>) -> Result<Extracted, String> {
    if entry.ram.len() != RAM_SIZE as usize {
        return Err(format!("RAM image is {} bytes, not 32 MB", entry.ram.len()));
    }
    let n_int = int_arg_count(checker, port);
    let sp = entry.gpr[29] as u32;
    let mut snap = checker.machine.mem.clone();
    snap.load_bytes(0, entry.ram)
        .map_err(|f| format!("{f:?}"))?;
    if entry.spr.len() == SPR_SIZE as usize {
        snap.load_bytes(SPR_BASE, entry.spr)
            .map_err(|f| format!("{f:?}"))?;
    }
    let mut ints: Vec<u64> = ee_oracle::hle::INT_ARG_REGS
        .iter()
        .map(|&r| entry.gpr[r] as u64)
        .collect();
    let mut pages: BTreeSet<u32> = BTreeSet::new();
    for k in 0..n_int - ints.len() {
        let a = sp.wrapping_add(ee_oracle::hle::STACK_SLOT * k as u32);
        let v = snap
            .read(a, 8)
            .map_err(|f| format!("stack argument {k}: {f:?}"))?;
        ints.push(v as u64);
        pages.extend(page_of(a));
    }
    let floats: Vec<u32> = entry.fpr[12..20].to_vec();

    // Run the original on the snapshot, isolated as `check` isolates it.
    let responder = checker.responder(port);
    let pristine = std::mem::replace(&mut checker.machine.mem, snap);
    checker.machine.stubs.clear();
    let guard = checker.machine.guarded.remove(&port.addr);
    for c in responder.callees() {
        checker.machine.stub(c, responder.stub(c));
    }
    let seen: Arc<Mutex<BTreeSet<u32>>> = Arc::default();
    let seen2 = seen.clone();
    let hook: ee_oracle::StepHook =
        Arc::new(Mutex::new(move |cpu: &Cpu, mem: &Memory, _depth: u32| {
            let mut s = seen2.lock().expect("hook lock");
            s.extend(page_of(cpu.pc));
            if let Ok(w) = mem.read_u32(cpu.pc) {
                if let Some((a, n)) = load_access(cpu, w) {
                    s.extend(page_of(a));
                    s.extend(page_of(a.wrapping_add(n - 1)));
                }
            }
        }));
    checker.machine.step_hook = Some(hook);
    checker.machine.cpu = Default::default();
    responder.start_run();
    responder.clear_log();
    let device = crate::hw::OracleHw::attach(&mut checker.machine.mem);
    let args = Args {
        int: ints.clone(),
        float: floats.iter().map(|&b| Ps2F32::from_bits(b)).collect(),
    };
    let run = checker.machine.run(port.addr, &args, checker.max_steps);
    drop(device);
    checker.machine.mem.io = None;
    checker.machine.step_hook = None;
    let snap = std::mem::replace(&mut checker.machine.mem, pristine);
    checker.machine.stubs.clear();
    if let Some(name) = guard {
        checker.machine.guarded.insert(port.addr, name);
    }
    let _ = responder.take_log();

    // What the callees were handed: their pointees are read by the
    // responder, not by an instruction.
    let calls = match &run {
        Ok(o) => &o.calls,
        Err(f) => &f.calls,
    };
    for c in calls {
        for &v in c.int_args.iter().chain(c.stack_args.iter()) {
            let a = v as u32;
            if let (Some(p0), Some(p1)) = (page_of(a), page_of(a.wrapping_add(POINTEE_SPAN - 1))) {
                if a >= 0x0010_0000 || (SPR_BASE..SPR_BASE + SPR_SIZE).contains(&a) {
                    pages.insert(p0);
                    pages.insert(p1);
                }
            }
        }
    }
    let pages_read;
    {
        let s = seen.lock().expect("hook lock");
        pages_read = s.len();
        pages.extend(s.iter().copied());
    }
    // The stack band the case itself runs in is restored by `check` after
    // every case; a real page there is still kept (it is ordinary memory to
    // the case).
    let mut regions: Vec<(u32, Vec<u8>)> = Vec::new();
    for p in pages {
        let real = snap.read_bytes(p, PAGE).map_err(|f| format!("{f:?}"))?;
        let elf = checker
            .machine
            .mem
            .read_bytes(p, PAGE)
            .map_err(|f| format!("{f:?}"))?;
        if real == elf {
            continue;
        }
        match regions.last_mut() {
            Some((a, b)) if *a + b.len() as u32 == p => b.extend_from_slice(&real),
            _ => regions.push((p, real)),
        }
    }
    let case = CapturedCase {
        func: port.addr,
        entry_sp: sp,
        entry_ra: entry.gpr[31] as u32,
        ints,
        floats,
        source: match &run {
            Ok(_) => entry.source.clone(),
            Err(f) => format!(
                "{} (original trapped on the full state: {})",
                entry.source,
                f.to_string().lines().next().unwrap_or("")
            ),
        },
        regions,
    };
    let verdict = checker.check_case(port, &case.to_case(), None);
    Ok(Extracted {
        case,
        verdict,
        pages_read,
    })
}

/// Results of a port's captured cases.
#[derive(Debug, Clone, Default)]
pub struct CapturedResult {
    pub cases: u64,
    pub passed: u64,
    pub failed: u64,
    pub trapped: u64,
    /// Passing cases with distinct inputs (arguments and memory): the same
    /// call caught twice in one frame counts once.
    pub distinct_passed: u64,
    pub failures: Vec<CaseFailure>,
    pub first_trap: Option<String>,
}

/// Run every captured case of `port`.
pub fn check_captured(
    checker: &mut Checker,
    port: &Port,
    cases: &[(PathBuf, CapturedCase)],
) -> CapturedResult {
    let mut r = CapturedResult::default();
    let mut seen = BTreeSet::new();
    for (i, (path, c)) in cases.iter().enumerate() {
        r.cases += 1;
        let case = c.to_case();
        match checker.check_case(port, &case, None) {
            None => {
                r.cases -= 1;
                break;
            }
            Some(Verdict::Pass) => {
                r.passed += 1;
                if seen.insert(input_key(c)) {
                    r.distinct_passed += 1;
                }
            }
            Some(Verdict::Fail(diffs)) => {
                r.failed += 1;
                if r.failures.len() < KEEP_FAILURES {
                    let mut inputs = vec![format!("captured: {} ({})", path.display(), c.source)];
                    inputs.push(format!("int args {:#x?}", c.ints));
                    inputs.push(format!(
                        "{} bytes of real memory in {} regions",
                        c.memory_bytes(),
                        c.regions.len()
                    ));
                    r.failures.push(CaseFailure {
                        index: CAPTURED_INDEX_BASE + i as u64,
                        inputs,
                        diffs,
                    });
                }
            }
            Some(Verdict::Trap(t)) => {
                r.trapped += 1;
                r.first_trap
                    .get_or_insert_with(|| format!("{}: {t}", path.display()));
            }
        }
    }
    r
}

/// Identity of a case's inputs (FNV-1a over arguments and memory).
pub fn input_key(c: &CapturedCase) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: &[u8]| {
        for &x in b {
            h = (h ^ u64::from(x)).wrapping_mul(0x100_0000_01b3);
        }
    };
    for i in &c.ints {
        eat(&i.to_le_bytes());
    }
    for f in &c.floats {
        eat(&f.to_le_bytes());
    }
    for (a, b) in &c.regions {
        eat(&a.to_le_bytes());
        eat(b);
    }
    h
}

/// Case numbers of captured cases in reports start here.
pub const CAPTURED_INDEX_BASE: u64 = 1_000_000;

/// Fold captured results into a port's result. A mismatch on a real input
/// is a mismatch. A port whose generated cases were inconclusive becomes
/// verified when at least `min_passes` captured cases with distinct inputs
/// passed, and every captured case passed (none trapped); otherwise the
/// generated verdict stands (with the counts added).
pub fn merge(r: &mut PortResult, c: &CapturedResult, min_passes: u64) {
    if c.cases == 0 {
        return;
    }
    r.cases += c.cases;
    r.passed += c.passed;
    r.failed += c.failed;
    r.trapped += c.trapped;
    for f in &c.failures {
        if r.failures.len() < KEEP_FAILURES + 1 {
            r.failures.push(f.clone());
        }
    }
    if r.first_trap.is_none() {
        r.first_trap.clone_from(&c.first_trap);
    }
    r.status = if r.failed > 0 {
        Status::Mismatch
    } else if r.status == Status::Inconclusive
        && c.distinct_passed >= min_passes
        && c.passed == c.cases
    {
        r.by_captures = Some(c.distinct_passed);
        Status::Verified
    } else {
        r.status
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let c = CapturedCase {
            func: 0x1e9eb0,
            entry_sp: 0x01ff_1230,
            entry_ra: 0x0012_3456,
            ints: vec![1, u64::MAX, 0x4b_d720],
            floats: vec![0x3f80_0000; 8],
            source: "slot 77, hit 3".into(),
            regions: vec![
                (0x4b_d000, vec![7; 0x1000]),
                (0x7000_0000, vec![1, 2, 3, 4]),
            ],
        };
        let b = c.to_bytes();
        assert_eq!(CapturedCase::from_bytes(&b).unwrap(), c);
        assert!(CapturedCase::from_bytes(&b[..b.len() - 1]).is_err());
        assert!(CapturedCase::from_bytes(b"SORCASE0").is_err());
        let case = c.to_case();
        assert_eq!(case.ints, c.ints);
        assert_eq!(case.memory.len(), 2);
    }

    #[test]
    fn pages() {
        assert_eq!(page_of(0x8012_3456), Some(0x12_3000));
        assert_eq!(page_of(0x7000_0010), Some(0x7000_0000));
        assert_eq!(page_of(0x1000_3010), None);
        assert_eq!(page_of(0x0200_0000), None);
    }

    #[test]
    fn merge_rules() {
        let base = PortResult {
            addr: 1,
            name: "f".into(),
            source: crate::Source::Generated,
            declared_sig: false,
            hinted: false,
            isolated: 0,
            cases: 32,
            passed: 0,
            failed: 0,
            trapped: 32,
            first_trap: None,
            traps: Vec::new(),
            failures: Vec::new(),
            status: Status::Inconclusive,
            by_captures: None,
            review: None,
            hints_dropped: false,
        };
        let ok = CapturedResult {
            cases: 3,
            passed: 3,
            distinct_passed: 3,
            ..Default::default()
        };
        let mut r = base.clone();
        merge(&mut r, &ok, 3);
        assert_eq!(r.status, Status::Verified);
        assert_eq!(r.by_captures, Some(3));
        let mut r = base.clone();
        merge(
            &mut r,
            &CapturedResult {
                cases: 4,
                passed: 4,
                distinct_passed: 2,
                ..Default::default()
            },
            3,
        );
        assert_eq!(r.status, Status::Inconclusive);
        let mut r = base.clone();
        merge(
            &mut r,
            &CapturedResult {
                cases: 3,
                passed: 2,
                failed: 1,
                ..Default::default()
            },
            3,
        );
        assert_eq!(r.status, Status::Mismatch);
        let mut r = base;
        merge(
            &mut r,
            &CapturedResult {
                cases: 4,
                passed: 3,
                trapped: 1,
                ..Default::default()
            },
            3,
        );
        assert_eq!(r.status, Status::Inconclusive);
    }
}
