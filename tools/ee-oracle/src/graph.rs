//! Static call-graph analysis of the retail executable.
//!
//! Two jobs:
//! - Find the code outside the decomp's function map that game functions
//!   call (the Sony SDK and runtime libraries, plus a few hand-written
//!   assembly routines), and classify each entry point: does it reach a
//!   `syscall` or a hardware register, and does every instruction it can
//!   reach execute on this interpreter?
//! - Classify each game function by what a differential test needs: a leaf,
//!   direct calls only, indirect (`jalr`) calls, or a path to a system
//!   boundary that a stub has to stand in for.
//!
//! The analysis is static and conservative in one direction only: a
//! `syscall` or hardware access reachable through `jalr` or a computed jump
//! is not seen. The interpreter still traps on those at run time.

use std::collections::{BTreeMap, BTreeSet};

use crate::cpu::Cpu;
use crate::decode::{decode, Op};
use crate::mem::Memory;

/// A function from the decomp's map: address, size in bytes, symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    pub addr: u32,
    pub size: u32,
    pub symbol: String,
}

/// What one body of code does directly (not through its callees).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Body {
    /// `jal` targets and tail-`j` targets outside the body.
    pub calls: BTreeSet<u32>,
    /// Number of `jalr` instructions (virtual or function-pointer calls).
    pub jalr: u32,
    /// A `jr` through a register other than `$ra` that could not be followed
    /// (only counted for code outside the function map, whose extent is
    /// unknown; inside a mapped function it is a switch table).
    pub computed_jumps: u32,
    /// Executes a `syscall`.
    pub syscall: bool,
    /// Loads or stores through a hardware-register address built with `lui`
    /// (EE registers at 0x1000_0000, VU memory at 0x1100_0000, GS
    /// privileged registers at 0x1200_0000, and their 0xB... uncached
    /// aliases). The same upper halves used as plain constants (flag masks,
    /// GIF tags) do not count.
    pub hardware: bool,
    /// Words that do not decode or that the interpreter cannot execute.
    pub unsupported: u32,
    pub words: u32,
}

/// Upper halves that address hardware registers.
fn is_hardware_upper(imm: u16) -> bool {
    matches!(
        imm,
        0x1000
            | 0x1001
            | 0x1100
            | 0x1101
            | 0x1200
            | 0x1201
            | 0xB000
            | 0xB001
            | 0xB100
            | 0xB101
            | 0xB200
            | 0xB201
    )
}

/// After `lui rt, <hardware upper>` at `pc`: is `rt` (or a register derived
/// from it by `ori`/`addiu`/`daddiu`/`addu`/`daddu`) used as the base of a
/// load or store in the next few instructions?
fn lui_used_as_base(mem: &Memory, pc: u32, w: u32) -> bool {
    const WINDOW: u32 = 12;
    let mut regs: u32 = 1 << ((w >> 16) & 31);
    for k in 1..=WINDOW {
        let Ok(x) = mem.read_u32(pc + 4 * k) else {
            return false;
        };
        let op = x >> 26;
        let rs = (x >> 21) & 31;
        let rt = (x >> 16) & 31;
        let rd = (x >> 11) & 31;
        let is_mem = matches!(op, 0x1a..=0x1f | 0x20..=0x27 | 0x28..=0x2f | 0x31 | 0x36 | 0x37 | 0x39 | 0x3e | 0x3f);
        if is_mem && regs & (1 << rs) != 0 {
            return true;
        }
        let derived = match op {
            0x09 | 0x0d | 0x19 => (regs & (1 << rs) != 0).then_some(rt),
            0x00 if matches!(x & 0x3F, 0x21 | 0x2d | 0x25) => {
                (regs & ((1 << rs) | (1 << rt)) != 0).then_some(rd)
            }
            _ => None,
        };
        match derived {
            Some(r) if r != 0 => regs |= 1 << r,
            _ => {
                // Any other write to a tracked register ends its tracking.
                let written = match op {
                    0x00 => Some(rd),
                    0x01..=0x07 | 0x28..=0x2f | 0x39 | 0x3e | 0x3f => None,
                    0x10..=0x12 => None,
                    _ => Some(rt),
                };
                if let Some(r) = written {
                    regs &= !(1 << r);
                }
            }
        }
        if regs == 0 {
            return false;
        }
    }
    false
}

fn jump_target(pc: u32, w: u32) -> u32 {
    (pc.wrapping_add(4) & 0xF000_0000) | ((w & 0x03FF_FFFF) << 2)
}

fn branch_target(pc: u32, w: u32) -> u32 {
    let off = (w as u16 as i16 as i32) << 2;
    pc.wrapping_add(4).wrapping_add(off as u32)
}

/// Conditional branch encodings, including the "likely" forms that library
/// code uses: (is a branch, is an unconditional `b`).
fn branch_kind(w: u32) -> (bool, bool) {
    let op = w >> 26;
    let rs = (w >> 21) & 31;
    let rt = (w >> 16) & 31;
    match op {
        0x04 => (true, rs == 0 && rt == 0), // beq (b when both are $zero)
        0x05..=0x07 | 0x14..=0x17 => (true, false),
        0x01 => (
            matches!(rt, 0x00..=0x03 | 0x10..=0x13),
            rs == 0 && rt == 0x01,
        ),
        0x11 | 0x12 => (rs == 8, false), // bc1*/bc2*
        _ => (false, false),
    }
}

fn note_word(b: &mut Body, mem: &Memory, pc: u32, w: u32, probe: &mut Cpu) {
    b.words += 1;
    let op = w >> 26;
    if op == 0 && w & 0x3F == 0x0C {
        b.syscall = true;
    }
    if op == 0x0F && is_hardware_upper(w as u16) && lui_used_as_base(mem, pc, w) {
        b.hardware = true;
    }
    if op == 0 && w & 0x3F == 0x09 {
        b.jalr += 1;
    }
    match decode(w) {
        None => b.unsupported += 1,
        Some(Op::Cop2Vector) if !probe.cop2_vector(w) => b.unsupported += 1,
        Some(_) => {}
    }
}

/// A mapped function: every word in its range is code, so scan linearly.
/// A `j` that leaves the range is a tail call.
pub fn scan_mapped(mem: &Memory, f: &Function) -> Body {
    let mut b = Body::default();
    let mut probe = Cpu::default();
    let end = f.addr + f.size;
    for pc in (f.addr..end).step_by(4) {
        let Ok(w) = mem.read_u32(pc) else {
            b.unsupported += 1;
            continue;
        };
        note_word(&mut b, mem, pc, w, &mut probe);
        match w >> 26 {
            0x03 => {
                b.calls.insert(jump_target(pc, w));
            }
            0x02 => {
                let t = jump_target(pc, w);
                if !(f.addr..end).contains(&t) {
                    b.calls.insert(t);
                }
            }
            _ => {}
        }
    }
    b
}

/// Code outside the map has no known extent: follow control flow from the
/// entry until every path returns. `j` is followed as part of the same body
/// (library code tail-jumps between its own routines).
pub fn scan_unmapped(mem: &Memory, entry: u32) -> Body {
    const LIMIT: usize = 50_000;
    let mut b = Body::default();
    let mut probe = Cpu::default();
    let mut seen = BTreeSet::new();
    let mut work = vec![entry];
    while let Some(start) = work.pop() {
        let mut pc = start;
        // Ends a path after the delay slot of a jump that does not fall
        // through.
        let mut stop_after_delay = false;
        loop {
            if !seen.insert(pc) || seen.len() > LIMIT {
                break;
            }
            let Ok(w) = mem.read_u32(pc) else {
                b.unsupported += 1;
                break;
            };
            note_word(&mut b, mem, pc, w, &mut probe);
            if stop_after_delay {
                break;
            }
            let op = w >> 26;
            let funct = w & 0x3F;
            if op == 0 && funct == 0x08 {
                // jr
                if (w >> 21) & 31 != 31 {
                    b.computed_jumps += 1;
                }
                stop_after_delay = true;
            } else if op == 0x03 {
                b.calls.insert(jump_target(pc, w));
            } else if op == 0x02 {
                work.push(jump_target(pc, w));
                stop_after_delay = true;
            } else {
                let (is_branch, always) = branch_kind(w);
                if is_branch {
                    work.push(branch_target(pc, w));
                    if always {
                        stop_after_delay = true;
                    }
                }
            }
            pc = pc.wrapping_add(4);
        }
    }
    b
}

/// What a differential test of an entry point or function needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Class {
    /// Makes no calls.
    Leaf,
    /// Calls only code that runs on the interpreter, all through `jal`.
    Direct,
    /// Has `jalr` somewhere in its static closure: the test must set up the
    /// objects or function pointers it calls through.
    Indirect,
    /// Reaches an instruction the interpreter cannot execute.
    Unsupported,
    /// Reaches a `syscall` or a hardware register: needs a stub.
    System,
}

impl Class {
    pub fn label(self) -> &'static str {
        match self {
            Class::Leaf => "leaf",
            Class::Direct => "direct",
            Class::Indirect => "indirect",
            Class::Unsupported => "unsupported",
            Class::System => "system",
        }
    }
}

/// Facts about one body after following its callees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reach {
    pub class: Class,
    /// The external entry points (outside the map) this body calls directly.
    pub external_calls: BTreeSet<u32>,
    /// One system entry point on a path from here, for reports.
    pub via: Option<u32>,
}

/// Whole-program view: every mapped function plus every external entry
/// point that mapped code (or other external code) calls.
pub struct Graph {
    pub mapped: BTreeMap<u32, Function>,
    pub bodies: BTreeMap<u32, Body>,
    pub reach: BTreeMap<u32, Reach>,
}

impl Graph {
    pub fn build(mem: &Memory, functions: &[Function]) -> Graph {
        let mapped: BTreeMap<u32, Function> =
            functions.iter().map(|f| (f.addr, f.clone())).collect();
        let mut bodies = BTreeMap::new();
        let mut todo: Vec<u32> = mapped.keys().copied().collect();
        while let Some(a) = todo.pop() {
            if bodies.contains_key(&a) {
                continue;
            }
            let body = match mapped.get(&a) {
                Some(f) => scan_mapped(mem, f),
                None => scan_unmapped(mem, a),
            };
            todo.extend(body.calls.iter().filter(|c| !bodies.contains_key(*c)));
            bodies.insert(a, body);
        }

        // Fixed point over the call graph: system > unsupported > indirect.
        let mut sys: BTreeMap<u32, Option<u32>> = BTreeMap::new();
        let mut unsup: BTreeMap<u32, bool> = BTreeMap::new();
        let mut ind: BTreeMap<u32, bool> = BTreeMap::new();
        for (&a, b) in &bodies {
            let external = !mapped.contains_key(&a);
            sys.insert(a, (b.syscall || b.hardware).then_some(a));
            unsup.insert(a, b.unsupported > 0);
            ind.insert(a, b.jalr > 0 || (external && b.computed_jumps > 0));
        }
        loop {
            let mut changed = false;
            for (&a, b) in &bodies {
                for c in &b.calls {
                    if !bodies.contains_key(c) {
                        continue;
                    }
                    if sys[&a].is_none() {
                        if let Some(v) = sys[c] {
                            // Name the outermost external entry when the
                            // callee is one.
                            let via = if mapped.contains_key(c) { v } else { *c };
                            sys.insert(a, Some(via));
                            changed = true;
                        }
                    }
                    if !unsup[&a] && unsup[c] {
                        unsup.insert(a, true);
                        changed = true;
                    }
                    if !ind[&a] && ind[c] {
                        ind.insert(a, true);
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }

        let reach = bodies
            .iter()
            .map(|(&a, b)| {
                let class = if sys[&a].is_some() {
                    Class::System
                } else if unsup[&a] {
                    Class::Unsupported
                } else if ind[&a] {
                    Class::Indirect
                } else if b.calls.is_empty() {
                    Class::Leaf
                } else {
                    Class::Direct
                };
                let external_calls = b
                    .calls
                    .iter()
                    .copied()
                    .filter(|c| !mapped.contains_key(c))
                    .collect();
                (
                    a,
                    Reach {
                        class,
                        external_calls,
                        via: sys[&a],
                    },
                )
            })
            .collect();
        Graph {
            mapped,
            bodies,
            reach,
        }
    }

    /// External entry points called from mapped code, in address order.
    pub fn external_entries(&self) -> Vec<u32> {
        let mut out = BTreeSet::new();
        for a in self.mapped.keys() {
            out.extend(self.reach[a].external_calls.iter().copied());
        }
        out.into_iter().collect()
    }
}

/// Pull (address, size, symbol) out of the decomp's retail-functions.json
/// without a JSON library: the file lists them in that order for every
/// function.
pub fn functions_from_manifest(text: &str) -> Vec<Function> {
    let mut out = Vec::new();
    let mut rest = text;
    const KEY: &str = "\"address\": \"0x";
    while let Some(i) = rest.find(KEY) {
        rest = &rest[i + KEY.len()..];
        let end = rest.find('"').unwrap_or(0);
        let addr = u32::from_str_radix(&rest[..end], 16).ok();
        let size = rest.find("\"size\": ").and_then(|j| {
            let s = &rest[j + "\"size\": ".len()..];
            s[..s.find(|c: char| !c.is_ascii_digit()).unwrap_or(0)]
                .parse::<u32>()
                .ok()
        });
        let sym = rest.find("\"symbol\": \"").map(|j| {
            let s = &rest[j + "\"symbol\": \"".len()..];
            s[..s.find('"').unwrap_or(0)].to_string()
        });
        if let (Some(addr), Some(size), Some(symbol)) = (addr, size, sym) {
            out.push(Function { addr, size, symbol });
        }
    }
    out
}

/// Names the decomp gave external routines, from the `--defsym NAME=0xADDR`
/// link flags in retail-functions.json. Placeholder names (`FUN_`, `ext_`,
/// `func_`, ...) are dropped; the most common remaining name wins.
pub fn names_from_manifest(text: &str) -> BTreeMap<u32, String> {
    let mut counts: BTreeMap<u32, BTreeMap<String, u32>> = BTreeMap::new();
    let mut rest = text;
    const KEY: &str = "\"--defsym\"";
    while let Some(i) = rest.find(KEY) {
        rest = &rest[i + KEY.len()..];
        let Some(q) = rest.find('"') else { break };
        let s = &rest[q + 1..];
        let Some(e) = s.find('"') else { break };
        let def = &s[..e];
        if let Some((name, addr)) = def.split_once('=') {
            let addr = addr
                .strip_prefix("0x")
                .and_then(|h| u32::from_str_radix(h, 16).ok());
            let placeholder = ["FUN_", "ext_", "func_", "retail_", "g_", "f_"]
                .iter()
                .any(|p| name.starts_with(p));
            if let (Some(a), false) = (addr, placeholder) {
                *counts
                    .entry(a)
                    .or_default()
                    .entry(name.to_string())
                    .or_default() += 1;
            }
        }
    }
    counts
        .into_iter()
        .filter_map(|(a, names)| {
            // Highest count, then shortest (unmangled), then alphabetical.
            names
                .into_iter()
                .max_by(|x, y| {
                    x.1.cmp(&y.1)
                        .then(y.0.len().cmp(&x.0.len()))
                        .then(y.0.cmp(&x.0))
                })
                .map(|(n, _)| (a, n))
        })
        .collect()
}

/// For a `li v1, N; syscall` wrapper, the syscall number.
pub fn syscall_wrapper_number(mem: &Memory, entry: u32) -> Option<i16> {
    let w0 = mem.read_u32(entry).ok()?;
    let w1 = mem.read_u32(entry + 4).ok()?;
    (w0 >> 16 == 0x2403 && w1 == 0x0000_000C).then_some(w0 as u16 as i16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_scan() {
        let t = r#"{"functions": [{"address": "0x132b40", "size": 48, "symbol": "Fpu_vector_length__FPf"},
            {"address": "0x100218", "size": 8, "symbol": "func_100218"}]}"#;
        let f = functions_from_manifest(t);
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].addr, 0x132b40);
        assert_eq!(f[0].size, 48);
        assert_eq!(f[1].symbol, "func_100218");
    }

    #[test]
    fn defsym_names_prefer_real_majority() {
        let t = r#"["--defsym", "FUN_0010ed20=0x10ed20"], ["--defsym", "WaitSema=0x10ed20"],
            ["--defsym", "WaitSema=0x10ed20"], ["--defsym", "SignalSema=0x10ed20"],
            ["--defsym", "ext_00125ba0=0x125ba0"]"#;
        let n = names_from_manifest(t);
        assert_eq!(n.get(&0x10ed20).map(String::as_str), Some("WaitSema"));
        assert_eq!(n.get(&0x125ba0), None);
    }

    fn mem_with(words: &[(u32, u32)]) -> Memory {
        let mut m = Memory::new();
        for &(a, w) in words {
            m.write_u32(a, w).unwrap();
        }
        m
    }

    #[test]
    fn unmapped_walk_follows_branches_and_stops_at_jr() {
        // 0x1000: beq a0,zero,+2 ; nop ; jr ra ; nop ; (target) li v1,0x3c ; syscall ; jr ra ; nop
        let m = mem_with(&[
            (0x1000, 0x1080_0003),
            (0x1004, 0),
            (0x1008, 0x03E0_0008),
            (0x100C, 0),
            (0x1010, 0x2403_003C),
            (0x1014, 0x0000_000C),
            (0x1018, 0x03E0_0008),
            (0x101C, 0),
            // Never reached: hardware access after the return.
            (0x1020, 0x3C02_1000),
        ]);
        let b = scan_unmapped(&m, 0x1000);
        assert!(b.syscall);
        assert!(!b.hardware);
        assert_eq!(b.words, 8);
        assert_eq!(syscall_wrapper_number(&m, 0x1010), Some(0x3C));
    }

    #[test]
    fn graph_classifies_through_calls() {
        // f1 calls f2 (leaf); f3 calls external 0x2000, which touches GS
        // registers; f4 has a jalr.
        let m = mem_with(&[
            (0x1000, 0x0C00_0408), // jal 0x1020
            (0x1004, 0),
            (0x1008, 0x03E0_0008),
            (0x100C, 0),
            (0x1020, 0x03E0_0008),
            (0x1024, 0),
            (0x1040, 0x0C00_0800), // jal 0x2000
            (0x1044, 0),
            (0x1048, 0x03E0_0008),
            (0x104C, 0),
            (0x1060, 0x0040_F809), // jalr v0
            (0x1064, 0),
            (0x1068, 0x03E0_0008),
            (0x106C, 0),
            (0x2000, 0x3C02_1200), // lui v0,0x1200
            (0x2004, 0x3442_1000), // ori v0,v0,0x1000
            (0x2008, 0xAC40_0000), // sw zero,0(v0): GS CSR
            (0x200C, 0x03E0_0008),
            (0x2010, 0),
        ]);
        let f = |addr, size| Function {
            addr,
            size,
            symbol: String::new(),
        };
        let g = Graph::build(
            &m,
            &[f(0x1000, 16), f(0x1020, 8), f(0x1040, 16), f(0x1060, 16)],
        );
        assert_eq!(g.reach[&0x1000].class, Class::Direct);
        assert_eq!(g.reach[&0x1020].class, Class::Leaf);
        assert_eq!(g.reach[&0x1040].class, Class::System);
        assert_eq!(g.reach[&0x1040].via, Some(0x2000));
        assert_eq!(g.reach[&0x1060].class, Class::Indirect);
        assert_eq!(g.external_entries(), vec![0x2000]);
    }

    #[test]
    fn hardware_upper_as_constant_is_not_hardware() {
        // lui v1,0x1000 ; and v0,v1,v0 (a flag mask) ; jr ra ; nop
        let m = mem_with(&[
            (0x1000, 0x3C03_1000),
            (0x1004, 0x0062_1024),
            (0x1008, 0x03E0_0008),
            (0x100C, 0),
        ]);
        assert!(!scan_unmapped(&m, 0x1000).hardware);
        // lui at,0x1000 ; lw v0,0(at): timer 0 count
        let m = mem_with(&[
            (0x1000, 0x3C01_1000),
            (0x1004, 0x8C22_0000),
            (0x1008, 0x03E0_0008),
            (0x100C, 0),
        ]);
        assert!(scan_unmapped(&m, 0x1000).hardware);
    }
}
