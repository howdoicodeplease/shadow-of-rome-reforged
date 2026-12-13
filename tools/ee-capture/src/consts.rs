//! Arguments that are constants at a call site.
//!
//! Many game methods are called on global singletons
//! (`lui a0, hi; addiu a0, a0, lo; jal ...`). For those, an ordinary save
//! state already holds a real input: the object lives at a fixed address,
//! so `ee-capture snapshot` can build cases from any state, with no hooks
//! and no emulator running. This module finds such call sites.

use std::collections::BTreeMap;

use ee_oracle::graph::Function;
use ee_oracle::Memory;

use crate::hook::{branch_target, is_control};

/// Instructions looked at before a call.
const WINDOW: u32 = 16;

/// Every `jal` site in the program, by target: (caller entry, site).
pub fn call_sites(mem: &Memory, functions: &[Function]) -> BTreeMap<u32, Vec<(u32, u32)>> {
    let mut out: BTreeMap<u32, Vec<(u32, u32)>> = BTreeMap::new();
    for f in functions {
        let mut pc = f.addr;
        while pc + 4 <= f.addr + f.size {
            if let Ok(w) = mem.read_u32(pc) {
                if w >> 26 == 0x03 {
                    let t = branch_target(pc, w).expect("jal has a target");
                    out.entry(t).or_default().push((f.addr, pc));
                }
            }
            pc += 4;
        }
    }
    out
}

/// Register an instruction writes, if any (conservative: anything that
/// might write a GPR names it).
fn dest(w: u32) -> Option<u32> {
    let op = w >> 26;
    let rt = (w >> 16) & 31;
    let rd = (w >> 11) & 31;
    match op {
        0x00 | 0x1C => Some(rd),
        0x08..=0x0F | 0x18 | 0x19 => Some(rt),
        0x1A | 0x1B | 0x1E | 0x20..=0x27 | 0x37 => Some(rt),
        0x10..=0x12 if (w >> 21) & 31 <= 2 => Some(rt), // mfc/cfc
        _ => None,
    }
}

/// a0-a3 at the call at `site` (inside `caller`), where each is a
/// constant built in the straight-line code just before the call or in
/// its delay slot.
pub fn const_args(mem: &Memory, caller: &Function, site: u32) -> [Option<u32>; 4] {
    let start = caller.addr;
    let end = caller.addr + caller.size;
    let rd = |a: u32| mem.read_u32(a).unwrap_or(0);
    // Straight-line run: after the last control instruction and the last
    // branch target before the site.
    let mut from = site.saturating_sub(4 * WINDOW).max(start);
    let mut pc = start;
    while pc < end {
        let w = rd(pc);
        if let Some(t) = branch_target(pc, w) {
            if t > from && t <= site && pc != site {
                from = t;
            }
        }
        pc += 4;
    }
    let mut a = from;
    while a < site {
        if is_control(rd(a)) {
            from = a + 8; // past its delay slot
        }
        a += 4;
    }
    let mut regs: [Option<u64>; 32] = [None; 32];
    regs[0] = Some(0);
    let mut step = |w: u32| {
        let op = w >> 26;
        let rs = ((w >> 21) & 31) as usize;
        let rt = ((w >> 16) & 31) as usize;
        let imm = w as u16;
        let simm = imm as i16 as i64 as u64;
        let val = match op {
            0x0F => Some((u64::from(imm) << 16) as u32 as i32 as i64 as u64),
            0x09 | 0x19 => regs[rs].map(|v| {
                let r = v.wrapping_add(simm);
                if op == 0x09 {
                    r as u32 as i32 as i64 as u64
                } else {
                    r
                }
            }),
            0x0D => regs[rs].map(|v| v | u64::from(imm)),
            0x00 if matches!(w & 0x3F, 0x21 | 0x25 | 0x2D) => {
                // addu / or / daddu with $zero: a move
                let rtv = regs[rt];
                match (regs[rs], rtv) {
                    (Some(x), Some(y)) if w & 0x3F == 0x25 => Some(x | y),
                    (Some(x), Some(y)) if w & 0x3F == 0x2D => Some(x.wrapping_add(y)),
                    (Some(x), Some(y)) => Some(x.wrapping_add(y) as u32 as i32 as i64 as u64),
                    _ => None,
                }
            }
            _ => None,
        };
        if let Some(d) = dest(w) {
            if d != 0 {
                regs[d as usize] = val;
            }
        }
    };
    let mut a = from;
    while a < site {
        step(rd(a));
        a += 4;
    }
    step(rd(site + 4)); // the delay slot runs before the callee
    [4, 5, 6, 7].map(|r| regs[r].map(|v| v as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{addiu, jal, lui, NOP};

    fn mem_with(code: &[u32]) -> Memory {
        let mut m = Memory::new();
        for (i, &w) in code.iter().enumerate() {
            m.write_u32(0x100000 + 4 * i as u32, w).unwrap();
        }
        m
    }

    #[test]
    fn finds_singleton_this_and_immediates() {
        // lui a0,0x4c ; addiu a1,zero,2 ; lui a2,1 ; jal f ; addiu a0,a0,-10464 (delay)
        let code = [
            lui(4, 0x4c),
            addiu(5, 0, 2),
            lui(6, 1),
            jal(0x200000),
            addiu(4, 4, -10464),
            NOP,
        ];
        let m = mem_with(&code);
        let f = Function {
            addr: 0x100000,
            size: 24,
            symbol: "f".into(),
        };
        let a = const_args(&m, &f, 0x10000c);
        assert_eq!(a, [Some(0x4bd720), Some(2), Some(0x10000), None]);
        let sites = call_sites(&m, &[f]);
        assert_eq!(sites[&0x200000], vec![(0x100000, 0x10000c)]);
    }

    #[test]
    fn a_load_or_branch_makes_it_unknown() {
        let lw = 0x8c84_0000; // lw a0, 0(a0)
        let beq = 0x1000_0001; // beq zero, zero, +1
        let code = [
            lui(4, 0x4c),
            lw,
            jal(0x200000),
            NOP,
            lui(5, 1),
            beq,
            NOP,
            jal(0x200000),
            NOP,
        ];
        let m = mem_with(&code);
        let f = Function {
            addr: 0x100000,
            size: 36,
            symbol: "f".into(),
        };
        assert_eq!(const_args(&m, &f, 0x100008)[0], None);
        // After the branch, nothing before it counts.
        assert_eq!(const_args(&m, &f, 0x10001c)[1], None);
    }
}
