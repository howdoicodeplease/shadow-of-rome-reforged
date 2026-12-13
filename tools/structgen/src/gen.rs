//! Per port: build a typed starting signature from DWARF, then refine it
//! from where the original traps, keeping each change only when the
//! original traps less.

use ee_oracle::Trap;
use port_check::check::{Checker, PortResult};
use port_check::infer;
use port_check::inputs::generate;
use port_check::sig::{decl_text, parse_decl, Arg, Signature};
use port_check::Port;

use crate::build::{arg_decl, Budget, Knowledge};
use crate::dwarf::Db;

/// How one try went: the original's traps, and the port's failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Score {
    pub cases: u64,
    pub trapped: u64,
    pub failed: u64,
    pub passed: u64,
}

impl Score {
    fn of(r: &PortResult) -> Score {
        Score {
            cases: r.cases,
            trapped: r.trapped,
            failed: r.failed,
            passed: r.passed,
        }
    }
}

pub fn run(c: &mut Checker, port: &Port, sig: &Signature, alias: bool, cases: u64) -> PortResult {
    let mut p = port.clone();
    p.sig = Some(sig.clone());
    p.allow_alias = alias;
    c.keep_traps = true;
    let r = c.check(&p, 0..cases);
    c.keep_traps = false;
    r
}

/// Kind of a trap, for the census.
pub fn trap_kind(sig: &Signature, seed: u64, alias: bool, index: u64, t: &Trap) -> &'static str {
    match t {
        Trap::Mem { fault, .. } if fault.misaligned => "misaligned access",
        Trap::Mem { .. } => {
            let case = generate(sig, seed, index, alias);
            if infer::guesses(sig, &case, t).is_empty() {
                "wild address (not from an input word)"
            } else {
                "wild address (an input word used as a pointer)"
            }
        }
        Trap::StepLimit { .. } => "step limit",
        Trap::Syscall { .. } => "unstubbed syscall",
        Trap::Boundary { .. } => "unstubbed system boundary",
        Trap::Undecodable { .. } => "undecodable",
        Trap::Unimplemented { .. } => "unimplemented instruction",
        Trap::Overflow { .. } => "integer overflow exception",
        Trap::Break { .. } => "break",
    }
}

/// The typed starting signature: each argument the decomp typed as `ptr`
/// (or a 32-bit integer) that DWARF says points to a struct gets the
/// struct's object graph; enum and bool arguments get their ranges.
/// `None` when DWARF has nothing to add.
pub fn typed(
    db: &Db,
    k: &Knowledge,
    addr: u32,
    base: &Signature,
    budget: Budget,
) -> Option<Signature> {
    let f = db.functions.get(&addr)?;
    if f.params.len() != base.args.len() {
        return None;
    }
    let mut args = Vec::new();
    let mut changed = false;
    for (p, a) in f.params.iter().zip(&base.args) {
        let text = match a {
            Arg::Float | Arg::FRange { .. } => None,
            Arg::Int { bits, .. } if *bits != 32 => None,
            Arg::Range { .. } => None,
            _ => arg_decl(db, k, &p.ty, budget),
        };
        match text {
            Some(t) => {
                let (s, _) = parse_decl(&format!("void({t})")).ok()?;
                args.push(s.args[0]);
                changed = true;
            }
            None => args.push(*a),
        }
    }
    if !changed {
        return None;
    }
    let mut s = base.clone();
    s.args = args;
    Some(s)
}

/// What [`refine`] found.
#[derive(Debug, Clone)]
pub struct Found {
    pub addr: u32,
    pub name: String,
    pub sig: Signature,
    pub alias: bool,
    pub before: Score,
    pub after: Score,
    pub steps: Vec<String>,
}

impl Found {
    pub fn improved(&self) -> bool {
        better(self.after, self.before)
    }

    pub fn line(&self) -> String {
        format!(
            "    // {}: structgen ({}); original traps {}/{} -> {}/{}.\n    ({:#x}, \"{}\"),",
            self.name,
            self.steps.join("; "),
            self.before.trapped,
            self.before.cases,
            self.after.trapped,
            self.after.cases,
            self.addr,
            decl_text(&self.sig, self.alias)
        )
    }
}

/// Better: fewer traps; on a tie, fewer failures don't count (a failure
/// is a finding), so only traps decide.
fn better(a: Score, b: Score) -> bool {
    // Rates, not counts: a try that traps on every one of its first
    // cases stops early.
    u128::from(a.trapped) * u128::from(b.cases.max(1))
        < u128::from(b.trapped) * u128::from(a.cases.max(1))
}

pub fn refine(
    c: &mut Checker,
    db: &Db,
    k: &Knowledge,
    port: &Port,
    cases: u64,
    rounds: usize,
    base: Option<&port_check::base::BaseRam>,
) -> Option<Found> {
    let try_base = base.is_some();
    // Start from the signature without the hints: the checker applies
    // them on top of whatever is declared.
    let plain = port
        .sig
        .clone()
        .or_else(|| c.sigs.get(&port.addr).cloned())?;
    let alias = port.allow_alias;
    let r0 = run(c, port, &plain, alias, cases);
    let before = Score::of(&r0);
    let mut best = (plain.clone(), before, Vec::<String>::new());
    if before.trapped == 0 {
        return None;
    }
    // Typed starts at a few depths and fills.
    for (label, budget) in [
        ("DWARF types, depth 3", Budget::default()),
        (
            "DWARF types, depth 1",
            Budget {
                depth: 1,
                ..Budget::default()
            },
        ),
        (
            "DWARF types, depth 4",
            Budget {
                depth: 4,
                arenas: 96,
                bytes: 0x10_0000,
                ..Budget::default()
            },
        ),
    ] {
        let Some(s) = typed(db, k, port.addr, &plain, budget) else {
            break;
        };
        let r = run(c, port, &s, alias, cases);
        let sc = Score::of(&r);
        if better(sc, best.1) {
            best = (s, sc, vec![label.to_string()]);
        }
        if sc.trapped == 0 {
            break;
        }
    }
    // Then the trap-driven guesses of `port-check --infer`, from there.
    if best.1.trapped > 0 && rounds > 0 {
        let mut p = port.clone();
        p.sig = Some(best.0.clone());
        p.allow_alias = alias;
        if let Some(inf) = infer::infer(c, &p, rounds, cases) {
            if inf.after.0 < best.1.trapped {
                let r = run(c, port, &strip_hints(&inf.sig, &best.0), alias, cases);
                let sc = Score::of(&r);
                if better(sc, best.1) {
                    best.2.extend(inf.steps.iter().cloned());
                    best = (strip_hints(&inf.sig, &best.0), sc, best.2);
                }
            }
        }
    }
    // Real globals: start from the save state's memory.
    if best.1.trapped > 0 && try_base {
        let mut b = best.0.clone();
        b.base_state = true;
        let r = run(c, port, &b, alias, cases);
        let sc = Score::of(&r);
        if better(sc, best.1) {
            best.2.push("globals from save-state RAM".into());
            best = (b, sc, best.2);
        }
    }
    // Methods of singletons: `this` (or another object argument) is the
    // live instance in the save state, found through the globals that hold
    // it or point to it.
    if best.1.trapped > 0 {
        if let (Some(ram), Some(f)) = (base, db.functions.get(&port.addr)) {
            if f.params.len() == best.0.args.len() {
                let mut s = best.0.clone();
                s.base_state = true;
                let mut used = Vec::new();
                let mut live = Vec::new();
                for (i, p) in f.params.iter().enumerate() {
                    let Some(rec) = pointee_record(&p.ty) else {
                        continue;
                    };
                    let Some(name) = db.record(rec).map(|r| r.name.clone()) else {
                        continue;
                    };
                    let Some((addr, global)) = instances(db, ram, &name).into_iter().next() else {
                        continue;
                    };
                    s.args[i] = Arg::Range {
                        lo: addr as i32,
                        hi: addr as i32,
                    };
                    used.push(format!(
                        "arg {i} = live {name} at {addr:#x} (global {global})"
                    ));
                    live.push((addr, rec));
                }
                if !used.is_empty() {
                    let r = run(c, port, &s, alias, cases);
                    let sc = Score::of(&r);
                    if better(sc, best.1) {
                        best.2
                            .push(format!("globals from save-state RAM, {}", used.join(", ")));
                        best = (s.clone(), sc, best.2);
                    }
                    // The image is the same in every case: vary the live
                    // objects' enum and flag members (values their types
                    // allow) so the cases differ, and keep that if the
                    // original still runs.
                    for small in [false, true] {
                        let mut v = s.clone();
                        for &(addr, rec) in &live {
                            v.globals.extend(scalar_fields(db, rec, addr, small));
                        }
                        v.globals.sort_by_key(|f| f.offset);
                        v.globals.dedup_by_key(|f| f.offset);
                        if v.globals.len() == s.globals.len() {
                            continue;
                        }
                        let r = run(c, port, &v, alias, cases);
                        let sc = Score::of(&r);
                        // Fixed inputs cannot verify (one distinct case), so
                        // a varied try is kept while at least half its cases
                        // still run, even if it traps more.
                        if !better(best.1, sc) || 2 * (sc.passed + sc.failed) >= sc.cases {
                            best.2.push(format!(
                                "live objects' {} varied",
                                if small {
                                    "enum, bool and byte members"
                                } else {
                                    "enum and bool members"
                                }
                            ));
                            best = (v, sc, best.2);
                        }
                    }
                }
            }
        }
    }
    // Zero-filled objects: flags clear, counts zero, links null.
    if best.1.trapped > 0 {
        let z = zero_fill(&best.0);
        if z != best.0 {
            let r = run(c, port, &z, alias, cases);
            let sc = Score::of(&r);
            if better(sc, best.1) {
                best.2.push("zero-filled objects".into());
                best = (z, sc, best.2);
            }
        }
    }
    Some(Found {
        addr: port.addr,
        name: port.name.to_string(),
        sig: best.0,
        alias,
        before,
        after: best.1,
        steps: best.2,
    })
}

/// `infer` returns the signature with the hints applied; the checker
/// applies them again on top of whatever is declared, which is harmless,
/// so the inferred one is kept as it is.
fn strip_hints(inferred: &Signature, _start: &Signature) -> Signature {
    inferred.clone()
}

/// Every mixed-data pointee zero-filled (declared fields still hold).
fn zero_fill(s: &Signature) -> Signature {
    let t = decl_text(s, true).replace("data[", "zero[");
    parse_decl(&t).map(|(s, _)| s).unwrap_or_else(|_| s.clone())
}

fn pointee_record(ty: &crate::dwarf::Ty) -> Option<u32> {
    match ty {
        crate::dwarf::Ty::Ptr(Some(t)) => match **t {
            crate::dwarf::Ty::Record(r) => Some(r),
            _ => None,
        },
        _ => None,
    }
}

/// Live objects of class `name` in a RAM image: globals of that type, and
/// what globals of type `name *` point to.
pub fn instances(db: &Db, ram: &port_check::base::BaseRam, name: &str) -> Vec<(u32, String)> {
    use crate::dwarf::Ty;
    let is = |t: &Ty| matches!(t, Ty::Record(r) if db.record(*r).is_some_and(|x| x.name == name));
    let mut out = Vec::new();
    for g in db.globals.values() {
        if g.addr >= 0x0200_0000 {
            continue;
        }
        if is(&g.ty) {
            out.push((g.addr, g.name.clone()));
        } else if let Ty::Ptr(Some(t)) = &g.ty {
            if is(t) {
                let a = g.addr as usize;
                if let Some(b) = ram.ram.get(a..a + 4) {
                    let v = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) & 0x1FFF_FFFF;
                    if (0x0010_0000..0x0200_0000).contains(&v) {
                        out.push((v, format!("*{}", g.name)));
                    }
                }
            }
        }
    }
    out.sort_unstable();
    out.dedup_by_key(|x| x.0);
    out
}

/// Fields (absolute addresses) for the scalar members of the object of
/// record `rec` at `addr` that can vary without breaking it: enums within
/// their values, bools, and with `small` also unsigned bytes 0..3.
fn scalar_fields(db: &Db, rec: u32, addr: u32, small: bool) -> Vec<port_check::sig::Field> {
    use crate::dwarf::{Prim, Ty};
    let mut text = Vec::new();
    fn walk(db: &Db, ty: &Ty, at: u32, small: bool, out: &mut Vec<String>, depth: u32) {
        if depth > 6 || out.len() > 64 || at >= 0x0100_0000 {
            return;
        }
        match ty {
            Ty::Record(r) => {
                let Some(rec) = db.record(*r) else { return };
                if rec.union {
                    return;
                }
                for m in rec.members.clone() {
                    if !m.bitfield {
                        walk(db, &m.ty, at + m.offset, small, out, depth + 1);
                    }
                }
            }
            Ty::Enum { size, values } => {
                let (Some(&lo), Some(&hi)) = (values.first(), values.last()) else {
                    return;
                };
                if lo < 0 || hi - lo > 0x40 || at % u32::from(*size) != 0 {
                    return;
                }
                out.push(format!("{at:#x}:u{}={lo}..{hi}", 8 * u32::from(*size)));
            }
            Ty::Prim(Prim::Bool) => out.push(format!("{at:#x}:u8=0..1")),
            Ty::Prim(Prim::Int {
                size: 1,
                signed: false,
            }) if small => out.push(format!("{at:#x}:u8=0..3")),
            _ => {}
        }
    }
    walk(db, &Ty::Record(rec), addr, small, &mut text, 0);
    if text.is_empty() {
        return Vec::new();
    }
    match parse_decl(&format!("void() global{{{}}}", text.join(", "))) {
        Ok((s, _)) => s.globals,
        Err(_) => Vec::new(),
    }
}
