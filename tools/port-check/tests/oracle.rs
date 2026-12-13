//! port-check against the original code in the user's own ELF.
//!
//! `SOR_ELF=<SLES_529.50> SOR_FUNCTIONS=<retail-functions.json> cargo test -p port-check`
//! Without them these tests print a notice and pass vacuously.
//! `SOR_SIGNATURES` may point at the decomp's `signatures.tsv`; otherwise it
//! is looked for next to the function map.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ee_oracle::graph::{functions_from_manifest, Graph};
use ee_oracle::Machine;
use port_check::sig::parse_signatures;
use port_check::{ports, Checker, Port, Status};
use sor_ps2::Ps2F32;
use sor_sim::calc;
use sor_sim::guest::Guest;

fn checker() -> Option<Checker> {
    let elf = std::env::var_os("SOR_ELF")?;
    let manifest = std::env::var_os("SOR_FUNCTIONS")?;
    let m = Machine::from_elf_bytes(&std::fs::read(elf).expect("read SOR_ELF")).expect("ELF");
    let text = std::fs::read_to_string(&manifest).expect("read SOR_FUNCTIONS");
    let functions = functions_from_manifest(&text);
    let sig_path = std::env::var_os("SOR_SIGNATURES")
        .map(Into::into)
        .unwrap_or_else(|| {
            Path::new(&manifest)
                .parent()
                .unwrap()
                .join("../build/call-pipeline/signatures.tsv")
        });
    let sigs = std::fs::read_to_string(sig_path)
        .map(|t| parse_signatures(&t).0)
        .unwrap_or_default();
    let g = Graph::build(&m.mem, &functions);
    let callees: BTreeMap<u32, BTreeSet<u32>> = g
        .mapped
        .keys()
        .map(|a| (*a, g.bodies[a].calls.clone()))
        .collect();
    let mut c = Checker::new(m, sigs, callees, &ports::all());
    c.entries = g.mapped.keys().copied().collect();
    // Optional: tools/vcall hints (vcall-hints.tsv).
    if let Some(h) = std::env::var_os("SOR_VCALL_HINTS") {
        let text = std::fs::read_to_string(h).expect("read SOR_VCALL_HINTS");
        c.hints = port_check::hints::parse_hints(&text).0;
    }
    Some(c)
}

macro_rules! need_elf {
    () => {
        match checker() {
            Some(c) => c,
            None => {
                eprintln!("SOR_ELF / SOR_FUNCTIONS not set: skipping");
                return;
            }
        }
    };
}

#[test]
fn every_reviewed_port_is_verified() {
    let mut c = need_elf!();
    for p in ports::reviewed() {
        let r = c.check(&p, 0..1000);
        assert_eq!(
            r.status,
            Status::Verified,
            "{:#08x} {}: {:#?}",
            p.addr,
            p.name,
            r.failures
        );
    }
}

fn read3(g: &mut dyn Guest, a: u32) -> [Ps2F32; 3] {
    std::array::from_fn(|i| g.read_f32(a + 4 * i as u32))
}

/// FPU length computed in the VU0 summation order: the last bit differs.
fn length_in_vu0_order(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let v = read3(g, i[0] as u32);
    (0, calc::vu0_vector_length(v))
}

/// Normalize that stores the components one slot too far.
fn normalize_shifted(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let (n, len) = calc::fpu_normalize(read3(g, i[1] as u32));
    for (k, c) in n.iter().enumerate() {
        g.write_f32(i[0] as u32 + 4 + 4 * k as u32, *c);
    }
    (0, len)
}

/// Normalize that re-reads the input after each store: wrong only when
/// dst == src.
fn normalize_store_early(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let (dst, src) = (i[0] as u32, i[1] as u32);
    let mut len = Ps2F32::ZERO;
    for k in 0..3 {
        let v = read3(g, src);
        len = calc::fpu_vector_length(v);
        g.write_f32(dst + 4 * k, v[k as usize] / len);
    }
    (0, len)
}

#[test]
fn wrong_ports_are_caught() {
    let mut c = need_elf!();
    let vec3 = port_check::Arg::f32s(3);
    let order = Port::new(0x132b40, "Fpu_vector_length", length_in_vu0_order)
        .sig(port_check::Ret::Float, &[vec3]);
    let r = c.check(&order, 0..1000);
    assert_eq!(r.status, Status::Mismatch);
    assert!(r.failures[0].diffs[0].starts_with("return $f0"));
    eprintln!("summation order: {} of 1000 cases differ", r.failed);

    let shifted = Port::new(0x132b70, "Fpu_normalize", normalize_shifted)
        .sig(port_check::Ret::Float, &[vec3, vec3]);
    let r = c.check(&shifted, 0..50);
    assert_eq!(r.failed, 50 - u64::from(r.failures.is_empty()));
    assert!(r.failures[0].diffs.iter().any(|l| l.starts_with("memory:")));

    // Only aliased cases (dst == src) expose this one.
    let early = Port::new(0x132b70, "Fpu_normalize", normalize_store_early)
        .sig(port_check::Ret::Float, &[vec3, vec3]);
    let r = c.check(&early, 0..400);
    assert_eq!(r.status, Status::Mismatch);
    assert!(r.failures[0].inputs[0].contains("aliased"));
    let r = c.check(&early.clone().no_alias(), 0..400);
    assert_eq!(r.status, Status::Verified);
}

/// `hold_pos_move` (0x1b4460) tail-calls 0x1b4300 with the arguments
/// shifted by one slot and the object's +178 halfword inserted: a non-leaf
/// function tested with its callee isolated, signature from the decomp.
fn hold_pos_move(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let dir = g.read_i16(i[1] as u32 + 178) as i64 as u64;
    g.call(
        0x1b4300,
        &[i[0], i[1], i[2], dir, i[3], i[4], i[5], i[6]],
        &[],
    )
}

fn hold_pos_move_wrong(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let dir = u64::from(g.read_u16(i[1] as u32 + 178));
    g.call(
        0x1b4300,
        &[i[0], i[1], i[2], dir, i[3], i[4], i[5], i[6]],
        &[],
    )
}

#[test]
fn non_leaf_with_isolated_callee() {
    let mut c = need_elf!();
    if !c.sigs.contains_key(&0x1b4460) {
        eprintln!("signatures.tsv not found: skipping");
        return;
    }
    let r = c.check(&Port::new(0x1b4460, "hold_pos_move", hold_pos_move), 0..500);
    assert_eq!(r.status, Status::Verified, "{:#?}", r.failures);
    assert_eq!(r.isolated, 1);
    // Zero-extending the halfword instead of sign-extending it.
    let r = c.check(
        &Port::new(0x1b4460, "hold_pos_move", hold_pos_move_wrong),
        0..500,
    );
    assert_eq!(r.status, Status::Mismatch);
    let text = r.failures[0].diffs.join("\n");
    assert!(text.contains("call #0 to 0x1b4300"), "{text}");
    eprintln!("{text}");
}
