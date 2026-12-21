//! `triage` on hand-assembled code: no ELF needed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ee_oracle::{Machine, Memory};
use port_check::triage::{self, DecompSources, LineTable, Sources};
use port_check::{Arg, Checker, Port, Ret};
use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

const JR_RA: u32 = 0x03E0_0008;

/// 0x1000: `v = *(u32*)a0; *(u32*)(a0+4) = v; return v + 1`.
fn machine() -> Machine {
    let mut mem = Memory::new();
    for (a, w) in [
        (0x1000, 0x8C82_0000), // lw v0,0(a0)
        (0x1004, 0xAC82_0004), // sw v0,4(a0)
        (0x1008, JR_RA),
        (0x100C, 0x2442_0001), //  addiu v0,v0,1
    ] {
        mem.write_u32(a, w).unwrap();
    }
    Machine::with_memory(mem, 0)
}

/// Stores at +8 instead of +4.
fn wrong_store(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let p = i[0] as u32;
    let v = g.read_u32(p);
    g.write_u32(p + 8, v);
    (u64::from(v.wrapping_add(1)), Ps2F32::ZERO)
}

/// Returns v instead of v + 1.
fn wrong_return(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let p = i[0] as u32;
    let v = g.read_u32(p);
    g.write_u32(p + 4, v);
    (u64::from(v), Ps2F32::ZERO)
}

fn sources() -> Sources {
    Sources {
        lines: LineTable::default(),
        decomp: DecompSources::default(),
        workspace: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
    }
}

fn run(f: port_check::PortFn) -> triage::Report {
    let port = Port::new(0x1000, "leaf", f).sig(Ret::INT, &[Arg::data(0x10)]);
    let mut c = Checker::new(machine(), BTreeMap::new(), BTreeMap::new(), &[]);
    c.entries = BTreeSet::new();
    let r = c.check(&port, 0..64);
    let first = r.failures.first().expect("the port is wrong").index;
    triage::triage(&mut c, &port, first, &sources(), 500).expect("a failing case")
}

#[test]
fn wrong_store_points_at_both_stores() {
    let r = run(wrong_store);
    // The original's store, with its pc and instruction.
    assert!(
        r.text.contains("pc 0x001004: `sw $v0, 0x4($a0)`"),
        "{}",
        r.text
    );
    // The port's store, with this file's line.
    assert!(r.port_place.replace('\\', "/").contains("tests/triage.rs"), "{}", r.port_place);
    assert!(r.headline.contains("offset off by +0x4"), "{}", r.headline);
    // Case 0 (all zeros) already fails, so nothing is left to shrink.
    assert!(r.text.contains("-> 0/16"), "{}", r.text);
}

#[test]
fn wrong_return_shows_where_the_original_sets_v0() {
    let r = run(wrong_return);
    assert_eq!(r.category, "return value only");
    assert!(r.text.contains("addiu $v0, $v0, 1"), "{}", r.text);
}
