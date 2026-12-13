//! Which bytes a callee reads through a pointer argument.
//!
//! When a port passes a pointer to a local, the checker compares the bytes
//! behind it on both sides. A fixed window (16 bytes) also takes in
//! neighbouring locals, whose layout differs between the PS2 frame and the
//! port's, and so reports false mismatches for a callee that reads only a
//! `short`.
//!
//! [`read_extent`] works out, from the callee's machine code, the bytes it
//! loads through an integer argument register: a forward data-flow over its
//! instructions that follows the register and its plain copies. It answers
//! only when the pointer is used for nothing but loads and stores at
//! constant offsets. If the pointer escapes (stored as a value, offset by
//! arithmetic, passed on to a call, moved to another register file, or the
//! code jumps through a table) the answer is `None`, and the checker keeps
//! its fixed window. Bytes the callee never loads cannot change what it
//! does, so leaving them out cannot hide a mismatch.

use std::collections::BTreeMap;

use ee_oracle::decode::{decode, Fields, Op};
use ee_oracle::Memory;

/// a0-a3, t0-t3: integer argument registers under the EE's EABI.
const ARG_REGS: [usize; 8] = [4, 5, 6, 7, 8, 9, 10, 11];
/// Registers a call may change: at, v0-v1, a0-a3, t0-t9, ra.
const CALLER_SAVED: [usize; 19] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 24, 25, 31, 0,
];
/// Instructions examined per function at most.
const MAX_INSNS: u32 = 0x4000;

/// Bytes loaded through a pointer, relative to it: `lo..hi`. Empty when
/// nothing is loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extent {
    pub lo: i32,
    pub hi: i32,
}

impl Extent {
    pub fn len(&self) -> u32 {
        (self.hi - self.lo).max(0) as u32
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Tracked registers as a bit set (bit n = register n).
type Regs = u32;

/// Arguments read, and calls with the argument registers untouched there.
type Flow = (Regs, Vec<(Option<u32>, Regs)>);

fn bit(r: usize) -> Regs {
    if r == 0 {
        0
    } else {
        1 << r
    }
}

fn load_width(op: Op) -> Option<i32> {
    Some(match op {
        Op::Lb | Op::Lbu => 1,
        Op::Lh | Op::Lhu => 2,
        Op::Lw | Op::Lwu | Op::Lwc1 => 4,
        Op::Ld => 8,
        _ => return None,
    })
}

fn is_store(op: Op) -> bool {
    matches!(op, Op::Sb | Op::Sh | Op::Sw | Op::Sd | Op::Swc1)
}

fn is_branch(op: Op) -> bool {
    matches!(
        op,
        Op::Beq
            | Op::Bne
            | Op::Blez
            | Op::Bgtz
            | Op::Bltz
            | Op::Bgez
            | Op::Beql
            | Op::Bnel
            | Op::Blezl
            | Op::Bgtzl
            | Op::Bltzl
            | Op::Bgezl
            | Op::Bc1f
            | Op::Bc1t
            | Op::Bc1fl
            | Op::Bc1tl
    )
}

/// The general register an instruction writes, if any.
fn gpr_def(op: Op, f: Fields) -> Option<usize> {
    use Op::*;
    let r = match op {
        Sll | Srl | Sra | Sllv | Srlv | Srav | Movz | Movn | Mfhi | Mflo | Dsllv | Dsrlv
        | Dsrav | Mult | Multu | Add | Addu | Sub | Subu | And | Or | Xor | Nor | Slt | Sltu
        | Daddu | Dsubu | Dsll | Dsrl | Dsra | Dsll32 | Dsrl32 | Dsra32 | Mflo1 | Mfhi1 | Mult1
        | Multu1 | Psubw | Psubb | Pextlw | Pextuw | Pand | Pxor | Por | Pnor | Pcpyld | Pcpyud
        | Pcpyh | Prot3w | Jalr => f.rd(),
        Addi | Addiu | Slti | Sltiu | Andi | Ori | Xori | Lui | Daddiu | Lq | Lb | Lh | Lw
        | Lbu | Lhu | Lwu | Ld | Mfc0 | Mfc1 | Cfc1 | Qmfc2 | Cfc2 => f.rt(),
        _ => return None,
    };
    (r != 0).then_some(r)
}

/// The general registers an instruction reads (a superset is fine: it
/// only makes [`args_read`] count more arguments).
fn gpr_uses(op: Op, f: Fields, w: u32) -> Regs {
    use Op::*;
    let (rs, rt) = (bit(f.rs()), bit(f.rt()));
    match op {
        Lui | J | Jal | Syscall | Break | Sync | Ei | Di | Cop2Vector | Bc1f | Bc1t | Bc1fl
        | Bc1tl | AddS | SubS | MulS | DivS | SqrtS | AbsS | MovS | NegS | RsqrtS | AddaS
        | SubaS | MulaS | MaddS | MsubS | MaddaS | MsubaS | CvtWS | MaxS | MinS | CF | CEq
        | CLt | CLe | CvtSW | Mfc1 | Cfc1 | Mfc0 | Qmfc2 | Cfc2 | Mfhi | Mflo | Mfhi1 | Mflo1 => 0,
        Mtc1 | Ctc1 | Qmtc2 | Ctc2 => rt,
        Jr | Jalr => rs,
        _ if is_store(op) || matches!(op, Sq | Sqc2) => rs | rt,
        _ if load_width(op).is_some() || matches!(op, Lq | Lqc2) => rs,
        _ => {
            let i_type = (w >> 26) != 0 && !matches!(w >> 26, 0x10..=0x12 | 0x1c);
            if i_type && !is_branch(op) {
                rs
            } else {
                rs | rt
            }
        }
    }
}

/// Argument registers the function at `addr` reads before writing them,
/// and, for each call it makes, the callee (`None`: through a register or
/// a syscall) and the argument registers still untouched there. `None`
/// when its code cannot be followed.
fn arg_flow(mem: &Memory, addr: u32, size: u32) -> Option<Flow> {
    let end = addr.checked_add(size)?;
    if size == 0 || size / 4 > MAX_INSNS {
        return None;
    }
    let all_args: Regs = ARG_REGS.iter().map(|&r| bit(r)).sum();
    // Per pc: argument registers not yet written on some path here.
    let mut state: BTreeMap<u32, Regs> = BTreeMap::new();
    let mut work = vec![(addr, all_args)];
    let mut used: Regs = 0;
    let mut calls: Vec<(Option<u32>, Regs)> = Vec::new();
    let mut delay_of: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut pc = addr;
    while pc < end {
        let w = mem.read_u32(pc).ok()?;
        let f = Fields(w);
        let op = decode(w)?;
        if is_branch(op) {
            let t = (pc + 4).wrapping_add((f.simm() << 2) as u32);
            if !(addr..end).contains(&t) {
                return None;
            }
            delay_of.insert(pc + 4, vec![t, pc + 8]);
        } else {
            match op {
                Op::J => {
                    let t = ((pc + 4) & 0xF000_0000) | (f.target() << 2);
                    // A tail call passes every register on: count them all.
                    let s = if (addr..end).contains(&t) {
                        vec![t]
                    } else {
                        Vec::new()
                    };
                    delay_of.insert(pc + 4, s);
                }
                Op::Jr => {
                    delay_of.insert(pc + 4, Vec::new());
                }
                _ => {}
            }
        }
        pc += 4;
    }
    while let Some((pc, live)) = work.pop() {
        if !(addr..end).contains(&pc) {
            continue;
        }
        let seen = state.entry(pc).or_insert(0);
        if *seen & live == live && *seen != 0 {
            continue;
        }
        *seen |= live;
        let live = *seen;
        let w = mem.read_u32(pc).ok()?;
        let f = Fields(w);
        let op = decode(w)?;
        used |= gpr_uses(op, f, w) & live;
        let mut out = live;
        if let Some(d) = gpr_def(op, f) {
            if !matches!(op, Op::Movz | Op::Movn) {
                out &= !bit(d);
            }
        }
        // A call or tail jump may hand the untouched registers on (the
        // delay slot runs first, but it seldom sets an argument register:
        // counting it as untouched only counts more).
        match op {
            Op::Jal => calls.push((Some(((pc + 4) & 0xF000_0000) | (f.target() << 2)), out)),
            Op::Jalr | Op::Syscall => calls.push((None, out)),
            Op::J => {
                let t = ((pc + 4) & 0xF000_0000) | (f.target() << 2);
                if !(addr..end).contains(&t) {
                    calls.push((Some(t), out));
                }
            }
            _ => {}
        }
        if op == Op::Jr && f.rs() != 31 {
            return None;
        }
        if out == 0 {
            continue;
        }
        match delay_of.get(&pc) {
            Some(s) => work.extend(s.iter().map(|&t| (t, out))),
            None => work.push((pc + 4, out)),
        }
    }
    Some((used, calls))
}

fn first_args(n: usize) -> Regs {
    ARG_REGS.iter().take(n).map(|&r| bit(r)).sum()
}

fn count(used: Regs) -> usize {
    ARG_REGS
        .iter()
        .rposition(|&r| used & bit(r) != 0)
        .map_or(0, |i| i + 1)
}

/// The extent of a function outside the map (library code), from its
/// entry: up to a `jr $ra` that no branch jumps past.
pub fn unmapped_size(mem: &Memory, entry: u32) -> Option<u32> {
    let mut end = entry;
    let mut pc = entry;
    while pc - entry < 4 * MAX_INSNS {
        let w = mem.read_u32(pc).ok()?;
        let f = Fields(w);
        let op = decode(w)?;
        if is_branch(op) {
            let t = (pc + 4).wrapping_add((f.simm() << 2) as u32);
            if t < entry {
                return None;
            }
            end = end.max(t + 4);
        }
        if op == Op::Jr && f.rs() == 31 && pc + 8 >= end {
            return Some(pc + 8 - entry);
        }
        pc += 4;
        end = end.max(pc);
    }
    None
}

/// How many integer arguments each function may read, from its code: the
/// argument registers it reads before writing them, itself or through the
/// functions it calls with them untouched. A function whose code cannot be
/// followed counts as taking all eight.
pub fn arg_counts(mem: &Memory, functions: &[ee_oracle::graph::Function]) -> BTreeMap<u32, usize> {
    let mut flows: BTreeMap<u32, Option<Flow>> = functions
        .iter()
        .map(|f| (f.addr, arg_flow(mem, f.addr, f.size)))
        .collect();
    // Library code the map does not cover, reached by direct calls.
    let mut todo: Vec<u32> = flows
        .values()
        .flatten()
        .flat_map(|(_, calls)| calls.iter().filter_map(|c| c.0))
        .collect();
    while let Some(t) = todo.pop() {
        if flows.contains_key(&t) {
            continue;
        }
        let flow = unmapped_size(mem, t).and_then(|size| arg_flow(mem, t, size));
        if let Some((_, calls)) = &flow {
            todo.extend(calls.iter().filter_map(|c| c.0));
        }
        flows.insert(t, flow);
    }
    let mut counts: BTreeMap<u32, usize> = flows
        .iter()
        .map(|(&a, fl)| (a, fl.as_ref().map_or(ARG_REGS.len(), |(u, _)| count(*u))))
        .collect();
    loop {
        let mut changed = false;
        for (&a, fl) in &flows {
            let Some((used, calls)) = fl else { continue };
            let mut u = *used;
            for (t, untouched) in calls {
                let n = t.map_or(ARG_REGS.len(), |t| {
                    counts.get(&t).copied().unwrap_or(ARG_REGS.len())
                });
                u |= untouched & first_args(n);
            }
            let n = count(u);
            if n > counts[&a] {
                counts.insert(a, n);
                changed = true;
            }
        }
        if !changed {
            return counts;
        }
    }
}

/// What one instruction does to the tracked set. `Err(())`: the pointer
/// escapes.
fn step(op: Op, f: Fields, w: u32, regs: Regs, ext: &mut Option<Extent>) -> Result<Regs, ()> {
    use Op::*;
    let t = |r: usize| regs & bit(r) != 0;
    let (rs, rt) = (f.rs(), f.rt());
    if let Some(width) = load_width(op) {
        if t(rs) {
            let lo = f.simm() as i32;
            let e = ext.get_or_insert(Extent { lo, hi: lo });
            e.lo = e.lo.min(lo);
            e.hi = e.hi.max(lo + width);
        }
    } else if is_store(op) {
        // Writes through the pointer are fine; storing the pointer itself
        // is an escape.
        if op != Swc1 && t(rt) {
            return Err(());
        }
        return Ok(regs);
    } else if matches!(op, Lq | Sq | Lqc2 | Sqc2) {
        // Quadword accesses drop the address's low bits.
        if t(rs) || (op == Sq && t(rt)) {
            return Err(());
        }
    } else {
        let uses = match op {
            // Compares and branches only read the value.
            Slt | Sltu | Slti | Sltiu | Beq | Bne | Blez | Bgtz | Bltz | Bgez | Beql | Bnel
            | Blezl | Bgtzl | Bltzl | Bgezl => false,
            // Plain copies keep tracking.
            Addu | Daddu | Or if (t(rs) && rt == 0) || (t(rt) && rs == 0) => {
                return Ok(regs | bit(f.rd()));
            }
            Addiu | Daddiu if t(rs) && f.imm() == 0 => return Ok(regs | bit(rt)),
            Movz | Movn if t(rs) => return Ok(regs | bit(f.rd())),
            Movz | Movn => t(rt),
            Mtc1 | Ctc1 | Qmtc2 | Ctc2 => t(rt),
            Cop2Vector | Bc1f | Bc1t | Bc1fl | Bc1tl => false,
            // FPU arithmetic and moves from other register files: no
            // general register is read.
            AddS | SubS | MulS | DivS | SqrtS | AbsS | MovS | NegS | RsqrtS | AddaS | SubaS
            | MulaS | MaddS | MsubS | MaddaS | MsubaS | CvtWS | MaxS | MinS | CF | CEq | CLt
            | CLe | CvtSW | Mfc1 | Cfc1 | Mfc0 | Qmfc2 | Cfc2 | Mfhi | Mflo | Mfhi1 | Mflo1 => {
                false
            }
            J | Jal | Syscall | Break | Sync | Ei | Di => false,
            Jr | Jalr => t(rs),
            Lui => false,
            // Everything else reads rs and rt as R- or I-type fields.
            _ => {
                let i_type = (w >> 26) != 0 && !matches!(w >> 26, 0x10..=0x12 | 0x1c);
                t(rs) || (!i_type && t(rt))
            }
        };
        if uses {
            return Err(());
        }
    }
    let mut out = regs;
    if let Some(d) = gpr_def(op, f) {
        // Movz/Movn may leave the old value.
        if !matches!(op, Movz | Movn) {
            out &= !bit(d);
        }
    }
    Ok(out)
}

/// The bytes the function at `addr` (`size` bytes) loads through integer
/// argument `arg` (0 = a0), or `None` when that cannot be told.
///
/// `int_args(callee)`: how many integer arguments a directly called
/// function takes, when known; a pointer left in a higher argument
/// register is not passed on. Unknown (and `jalr`): every argument
/// register counts.
pub fn read_extent(
    mem: &Memory,
    addr: u32,
    size: u32,
    arg: usize,
    int_args: &dyn Fn(u32) -> Option<usize>,
) -> Option<Extent> {
    let &reg = ARG_REGS.get(arg)?;
    let end = addr.checked_add(size)?;
    if size == 0 || size / 4 > MAX_INSNS {
        return None;
    }
    let fetch = |pc: u32| mem.read_u32(pc).ok();
    // Where execution goes after the delay slot at a branch's pc + 4.
    let mut after_delay: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    // Delay slots that end in a call: the argument registers it is passed.
    let mut call_after: BTreeMap<u32, Regs> = BTreeMap::new();
    let all_args: Regs = ARG_REGS.iter().map(|&r| bit(r)).sum();
    let passed = |target: u32| match int_args(target) {
        Some(n) => ARG_REGS.iter().take(n).map(|&r| bit(r)).sum(),
        None => all_args,
    };
    let mut pc = addr;
    while pc < end {
        let w = fetch(pc)?;
        let f = Fields(w);
        let op = decode(w)?;
        let next = pc + 8;
        if is_branch(op) {
            let target = (pc + 4).wrapping_add((f.simm() << 2) as u32);
            if !(addr..end).contains(&target) {
                return None;
            }
            after_delay.insert(pc + 4, vec![target, next]);
        } else {
            match op {
                Op::J => {
                    let target = ((pc + 4) & 0xF000_0000) | (f.target() << 2);
                    if (addr..end).contains(&target) {
                        after_delay.insert(pc + 4, vec![target]);
                    } else {
                        // A tail call.
                        call_after.insert(pc + 4, passed(target));
                        after_delay.insert(pc + 4, Vec::new());
                    }
                }
                Op::Jal => {
                    let target = ((pc + 4) & 0xF000_0000) | (f.target() << 2);
                    call_after.insert(pc + 4, passed(target));
                    after_delay.insert(pc + 4, vec![next]);
                }
                Op::Jalr => {
                    call_after.insert(pc + 4, all_args);
                    after_delay.insert(pc + 4, vec![next]);
                }
                Op::Jr => {
                    if f.rs() != 31 {
                        // A jump table: successors unknown.
                        return None;
                    }
                    after_delay.insert(pc + 4, Vec::new());
                }
                _ => {}
            }
        }
        pc += 4;
    }

    let mut state: BTreeMap<u32, Regs> = BTreeMap::new();
    let mut work = vec![(addr, bit(reg))];
    let mut ext: Option<Extent> = None;
    while let Some((pc, regs)) = work.pop() {
        if !(addr..end).contains(&pc) {
            continue;
        }
        let seen = state.entry(pc).or_insert(0);
        if *seen & regs == regs && *seen != 0 {
            continue;
        }
        *seen |= regs;
        let regs = *seen;
        let w = fetch(pc)?;
        let f = Fields(w);
        let op = decode(w)?;
        let mut out = step(op, f, w, regs, &mut ext).ok()?;
        if op == Op::Syscall {
            if out & ARG_REGS.iter().map(|&r| bit(r)).sum::<Regs>() != 0 {
                return None;
            }
            out &= !CALLER_SAVED.iter().map(|&r| bit(r)).sum::<Regs>();
        }
        let succ = match after_delay.get(&pc) {
            Some(s) => {
                if let Some(&args) = call_after.get(&pc) {
                    // The callee sees the argument registers it takes.
                    if out & args != 0 {
                        return None;
                    }
                    out &= !CALLER_SAVED.iter().map(|&r| bit(r)).sum::<Regs>();
                }
                s.clone()
            }
            None => vec![pc + 4],
        };
        if out == 0 {
            continue;
        }
        for s in succ {
            work.push((s, out));
        }
    }
    Some(ext.unwrap_or(Extent { lo: 0, hi: 0 }))
}

/// [`read_extent`] for the integer arguments of every function in a map.
/// A callee's argument count is the larger of what its code reads
/// ([`arg_counts`]) and `declared` (from its signature), so neither a
/// short declaration nor a missed read can hide a pointer passed on.
pub fn all_extents(
    mem: &Memory,
    functions: &[ee_oracle::graph::Function],
    declared: &dyn Fn(u32) -> Option<usize>,
) -> BTreeMap<(u32, usize), Extent> {
    let counts = arg_counts(mem, functions);
    let int_args = |t: u32| {
        let code = counts.get(&t).copied()?;
        Some(code.max(declared(t).unwrap_or(0)))
    };
    let mut out = BTreeMap::new();
    for f in functions {
        for arg in 0..ARG_REGS.len() {
            if let Some(e) = read_extent(mem, f.addr, f.size, arg, &int_args) {
                out.insert((f.addr, arg), e);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LH_V0_0_A1: u32 = 0x84a2_0000; // lh v0, 0(a1)
    const LW_V0_8_A0: u32 = 0x8c82_0008; // lw v0, 8(a0)
    const JR_RA: u32 = 0x03e0_0008;
    const NOP: u32 = 0;
    const ADDIU_A0_A1_4: u32 = 0x24a4_0004; // addiu a0, a1, 4
    const JAL_0X2000: u32 = 0x0c00_0800; // jal 0x2000
    const MOVE_S0_A1: u32 = 0x00a0_8025; // or s0, a1, zero
    const LH_V0_2_S0: u32 = 0x8602_0002; // lh v0, 2(s0)
    const SW_A1_0_V0: u32 = 0xac45_0000; // sw a1, 0(v0)

    const NO_SIGS: &dyn Fn(u32) -> Option<usize> = &|_| None;

    fn func(words: &[u32]) -> (Memory, u32, u32) {
        let mut mem = Memory::new();
        for (i, w) in words.iter().enumerate() {
            mem.write_u32(0x1000 + 4 * i as u32, *w).unwrap();
        }
        (mem, 0x1000, 4 * words.len() as u32)
    }

    #[test]
    fn a_short_read_is_two_bytes() {
        let (m, a, s) = func(&[LH_V0_0_A1, JR_RA, NOP]);
        assert_eq!(
            read_extent(&m, a, s, 1, NO_SIGS),
            Some(Extent { lo: 0, hi: 2 })
        );
        // a0 is never loaded through.
        assert_eq!(
            read_extent(&m, a, s, 0, NO_SIGS),
            Some(Extent { lo: 0, hi: 0 })
        );
    }

    #[test]
    fn copies_are_followed_and_calls_clobber() {
        // move s0, a1 ; jal ; nop ; lh v0, 2(s0) ; jr ra ; nop
        let (m, a, s) = func(&[MOVE_S0_A1, JAL_0X2000, NOP, LH_V0_2_S0, JR_RA, NOP]);
        // a1 is still live at the call: it may be the callee's argument.
        assert_eq!(read_extent(&m, a, s, 1, NO_SIGS), None);
        let (m, a, s) = func(&[LW_V0_8_A0, JR_RA, NOP]);
        assert_eq!(
            read_extent(&m, a, s, 0, NO_SIGS),
            Some(Extent { lo: 8, hi: 12 })
        );
    }

    #[test]
    fn a_pointer_left_in_a_register_the_callee_does_not_take_is_kept() {
        // move s0, a1 ; jal 0x2000 ; nop ; lh v0, 2(s0) ; jr ra ; nop
        let words = [MOVE_S0_A1, JAL_0X2000, NOP, LH_V0_2_S0, JR_RA, NOP];
        let (m, a, s) = func(&words);
        // The callee takes one argument: a1 is not passed on.
        let one = |t: u32| (t == 0x2000).then_some(1);
        assert_eq!(
            read_extent(&m, a, s, 1, &one),
            Some(Extent { lo: 2, hi: 4 })
        );
        // It takes two: a1 is.
        let two = |t: u32| (t == 0x2000).then_some(2);
        assert_eq!(read_extent(&m, a, s, 1, &two), None);
    }

    #[test]
    fn argument_counts_follow_untouched_registers_into_callees() {
        use ee_oracle::graph::Function;
        let mut m = Memory::new();
        let put = |m: &mut Memory, at: u32, words: &[u32]| {
            for (i, w) in words.iter().enumerate() {
                m.write_u32(at + 4 * i as u32, *w).unwrap();
            }
        };
        // 0x1000: jal 0x2000 ; nop ; jr ra ; nop (passes everything on)
        put(&mut m, 0x1000, &[JAL_0X2000, NOP, JR_RA, NOP]);
        // 0x2000: lh v0, 0(a1) ; jr ra ; nop (reads a1)
        put(&mut m, 0x2000, &[LH_V0_0_A1, JR_RA, NOP]);
        // 0x3000: addiu a0, a1, 4 ; jr ra ; nop (writes a0, reads a1)
        put(&mut m, 0x3000, &[ADDIU_A0_A1_4, JR_RA, NOP]);
        let f = |addr, n: u32| Function {
            addr,
            size: 4 * n,
            symbol: String::new(),
        };
        let c = arg_counts(&m, &[f(0x1000, 4), f(0x2000, 3), f(0x3000, 3)]);
        assert_eq!(c[&0x2000], 2);
        assert_eq!(c[&0x3000], 2);
        // Through its callee, 0x1000 reads a1 too.
        assert_eq!(c[&0x1000], 2);
    }

    #[test]
    fn escapes_give_no_answer() {
        // Pointer arithmetic.
        let (m, a, s) = func(&[ADDIU_A0_A1_4, JR_RA, NOP]);
        assert_eq!(read_extent(&m, a, s, 1, NO_SIGS), None);
        // Storing the pointer.
        let (m, a, s) = func(&[SW_A1_0_V0, JR_RA, NOP]);
        assert_eq!(read_extent(&m, a, s, 1, NO_SIGS), None);
    }
}
