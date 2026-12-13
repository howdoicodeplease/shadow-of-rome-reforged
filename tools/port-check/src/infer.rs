//! Sharper signatures for ports the original cannot run on generated
//! inputs: `port-check run --infer`.
//!
//! Most inconclusive ports trap the same way: the original loads a pointer
//! from a member of an argument's object (or takes an argument the decomp
//! typed as an integer), the generated input holds a random word there,
//! and the dereference faults. A faulting address that lies just past a
//! word of the case's input (or an integer argument) names that member: it
//! should point to an object of its own. [`infer`] counts such matches over
//! the trapped cases, gives the most-voted member an object, reruns, and
//! repeats while the original traps less. The result is a declaration for
//! `sor_sim::port_sigs`; it only changes the inputs, so a port still has to
//! match the original bit for bit to count.

use std::collections::{BTreeMap, BTreeSet};

use ee_oracle::{Trap, SCRATCH_BASE};

use crate::check::{Checker, PortResult, Status};
use crate::inputs::{generate, Case, GLOBAL_ROOT};
use crate::sig::{decl_text, Arg, Field, Fill, Pointee, Signature, MAX_POINTEE};
use crate::Port;

/// A fault this far past a word of the input counts as a dereference of it.
const REACH: u32 = 0x1000;
/// Objects given to a member that turns out to be a pointer are at least
/// this large.
const MIN_OBJECT: u32 = 0x100;

/// One guess at what the original needs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Guess {
    /// Argument `arg` (index in `Signature::args`), typed as an integer, is
    /// a pointer to an object of at least `size` bytes.
    ArgPointer { arg: usize, size: u32 },
    /// The member at `offset` of the object at `path` (as in
    /// `Region::path`) points to an object of at least `size` bytes.
    Member {
        path: Vec<u32>,
        offset: u32,
        size: u32,
    },
}

impl Guess {
    fn key(&self) -> (Vec<u32>, u32) {
        match self {
            Guess::ArgPointer { arg, .. } => (vec![*arg as u32], u32::MAX),
            Guess::Member { path, offset, .. } => (path.clone(), *offset),
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Guess::ArgPointer { arg, size } => {
                format!("argument {arg} is a pointer ({size:#x} bytes)")
            }
            Guess::Member { path, offset, size } => {
                let p: Vec<String> = path[1..].iter().map(|o| format!("->{o:#x}")).collect();
                format!(
                    "arg{}{} member {offset:#x} is a pointer ({size:#x} bytes)",
                    path[0],
                    p.concat()
                )
            }
        }
    }
}

fn object_size(disp: u32) -> u32 {
    (disp + 16).next_multiple_of(16).max(MIN_OBJECT)
}

/// Guesses from one trapped case, at most one per input word.
pub fn guesses(sig: &Signature, case: &Case, trap: &Trap) -> Vec<Guess> {
    let Trap::Mem { fault, .. } = trap else {
        return Vec::new();
    };
    let a = fault.addr;
    let mut out = Vec::new();
    let mut int_args = sig
        .args
        .iter()
        .enumerate()
        .filter(|(_, x)| !x.is_float())
        .map(|(i, x)| (i, *x));
    for &v in &case.ints {
        let Some((arg, kind)) = int_args.next() else {
            break;
        };
        let v = v as u32;
        if matches!(kind, Arg::Int { bits: 32, .. }) && v >= SCRATCH_BASE {
            let disp = a.wrapping_sub(v);
            if disp < REACH {
                out.push(Guess::ArgPointer {
                    arg,
                    size: object_size(disp + fault.size),
                });
            }
        }
    }
    for region in &case.memory {
        if region.path.first() == Some(&GLOBAL_ROOT) {
            continue;
        }
        for (i, w) in region.bytes.chunks_exact(4).enumerate() {
            let w = u32::from_le_bytes(w.try_into().expect("4 bytes"));
            let disp = a.wrapping_sub(w);
            // A word that is itself an arena address is already a pointer.
            if w >= 0x0200_0000 && disp < REACH {
                out.push(Guess::Member {
                    path: region.path.clone(),
                    offset: 4 * i as u32,
                    size: object_size(disp + fault.size),
                });
            }
        }
    }
    out
}

/// `p` with a pointer member at `offset` of the object at `rest`.
fn with_member(p: &Pointee, rest: &[u32], offset: u32, size: u32) -> Option<Pointee> {
    let mut fields = p.fields.to_vec();
    match rest.split_first() {
        None => {
            if offset % 4 != 0
                || offset + 4 > p.size
                || fields
                    .iter()
                    .any(|f| offset < f.offset + u32::from(f.size) && f.offset < offset + 4)
            {
                return None;
            }
            let target = Pointee {
                size: size.min(MAX_POINTEE),
                fill: Fill::Mixed,
                nullable: false,
                fields: &[],
            };
            fields.push(Field {
                offset,
                size: 4,
                lo: 0,
                hi: 0,
                target: Some(Box::leak(Box::new(target))),
                choices: &[],
            });
        }
        Some((first, more)) => {
            let i = fields.iter().position(|f| f.offset == *first)?;
            let inner = with_member(fields[i].target?, more, offset, size)?;
            fields[i].target = Some(Box::leak(Box::new(inner)));
        }
    }
    fields.sort_by_key(|f| f.offset);
    Some(Pointee {
        fields: Vec::leak(fields),
        ..*p
    })
}

/// `sig` with one guess applied, or `None` when it no longer fits.
pub fn apply(sig: &Signature, g: &Guess) -> Option<Signature> {
    let mut out = sig.clone();
    match g {
        Guess::ArgPointer { arg, size } => {
            out.args[*arg] = Arg::data(*size);
        }
        Guess::Member { path, offset, size } => {
            let arg = *path.first()? as usize;
            let Arg::Ptr(p) = *out.args.get(arg)? else {
                return None;
            };
            out.args[arg] = Arg::Ptr(with_member(&p, &path[1..], *offset, *size)?);
        }
    }
    Some(out)
}

/// What inference found for one port.
#[derive(Debug, Clone)]
pub struct Inference {
    pub addr: u32,
    pub name: String,
    pub sig: Signature,
    pub allow_alias: bool,
    /// The original's traps (and cases) before and after.
    pub before: (u64, u64),
    pub after: (u64, u64),
    pub status_before: Status,
    pub status: Status,
    pub steps: Vec<String>,
}

impl Inference {
    pub fn improved(&self) -> bool {
        self.after.0 < self.before.0
    }

    /// A line for `sor_sim::port_sigs::SIGNATURES`.
    pub fn line(&self) -> String {
        format!(
            "    // {}: inferred by port-check --infer ({}); original traps {}/{} -> {}/{}, now {}.\n    ({:#x}, \"{}\"),",
            self.name,
            self.steps.join("; "),
            self.before.0,
            self.before.1,
            self.after.0,
            self.after.1,
            self.status.label(),
            self.addr,
            decl_text(&self.sig, self.allow_alias)
        )
    }
}

fn run(c: &mut Checker, port: &Port, sig: &Signature, cases: u64) -> PortResult {
    let mut p = port.clone();
    p.sig = Some(sig.clone());
    c.keep_traps = true;
    let r = c.check(&p, 0..cases);
    c.keep_traps = false;
    r
}

/// Infer a sharper signature for `port`, trying at most `rounds` guesses
/// on `cases` cases each. `None` when the port has no signature at all.
pub fn infer(c: &mut Checker, port: &Port, rounds: usize, cases: u64) -> Option<Inference> {
    let base = port
        .sig
        .clone()
        .or_else(|| c.sigs.get(&port.addr).cloned())?;
    let base = match c.hints.get(&port.addr) {
        Some(h) => crate::hints::apply(&base, h),
        None => base,
    };
    let seed = c.port_seed(port.addr);
    let mut cur = base;
    let mut r = run(c, port, &cur, cases);
    let mut inf = Inference {
        addr: port.addr,
        name: port.name.to_string(),
        sig: cur.clone(),
        allow_alias: port.allow_alias,
        before: (r.trapped, r.cases),
        after: (r.trapped, r.cases),
        status_before: r.status,
        status: r.status,
        steps: Vec::new(),
    };
    let mut tried = BTreeSet::new();
    for _ in 0..rounds {
        if r.trapped == 0 {
            break;
        }
        // Votes per member, with the largest object any case needed.
        let mut votes: BTreeMap<(Vec<u32>, u32), (u32, Guess)> = BTreeMap::new();
        for (index, trap) in &r.traps {
            let case = generate(&cur, seed, *index, port.allow_alias);
            let mut seen = BTreeSet::new();
            for g in guesses(&cur, &case, trap) {
                let k = g.key();
                if tried.contains(&k) || !seen.insert(k.clone()) {
                    continue;
                }
                let e = votes.entry(k).or_insert((0, g.clone()));
                e.0 += 1;
                if g > e.1 {
                    e.1 = g;
                }
            }
        }
        let Some((key, (_, best))) = votes.into_iter().max_by_key(|(_, (n, _))| *n) else {
            break;
        };
        tried.insert(key);
        let Some(cand) = apply(&cur, &best) else {
            continue;
        };
        let rc = run(c, port, &cand, cases);
        if rc.trapped < r.trapped {
            inf.steps.push(best.describe());
            cur = cand;
            r = rc;
        }
    }
    inf.sig = cur;
    inf.after = (r.trapped, r.cases);
    inf.status = r.status;
    Some(inf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sig::{parse_decl, Ret};
    use ee_oracle::mem::{Access, MemFault};

    fn fault(addr: u32) -> Trap {
        Trap::Mem {
            pc: 0x1000,
            fault: MemFault {
                addr,
                size: 4,
                access: Access::Read,
                misaligned: false,
            },
        }
    }

    #[test]
    fn a_fault_past_an_input_word_names_that_member() {
        let (sig, _) = parse_decl("void(data[0x40]*{0x10:ptr=data[0x20]*})").unwrap();
        let mut case = generate(&sig, 3, 5, true);
        // Plant a wild pointer at +0x8 of the nested object.
        let inner = case
            .memory
            .iter_mut()
            .find(|m| m.path == [0, 0x10])
            .unwrap();
        inner.bytes[8..12].copy_from_slice(&0x3F80_0000u32.to_le_bytes());
        let g = guesses(&sig, &case, &fault(0x3F80_0024));
        assert!(g.contains(&Guess::Member {
            path: vec![0, 0x10],
            offset: 8,
            size: 0x100
        }));
        let s = apply(&sig, &g[0]).unwrap();
        assert_eq!(
            decl_text(&s, true),
            "void(data[0x40]*{0x10:ptr=data[0x20]*{0x8:ptr=ptr}})"
        );
    }

    #[test]
    fn an_integer_argument_used_as_a_pointer_becomes_one() {
        let sig = Signature::new(Ret::Void, vec![Arg::Float, Arg::INT]);
        let mut case = generate(&sig, 1, 2, true);
        case.ints[0] = 0x4000_0000;
        let g = guesses(&sig, &case, &fault(0x4000_0200));
        assert_eq!(
            g,
            [Guess::ArgPointer {
                arg: 1,
                size: 0x220
            }]
        );
        let s = apply(&sig, &g[0]).unwrap();
        assert_eq!(decl_text(&s, true), "void(float, data[0x220]*)");
    }
}
