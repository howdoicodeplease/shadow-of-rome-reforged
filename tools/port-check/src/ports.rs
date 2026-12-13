//! The port registry.
//!
//! Adding a hand-written port is one line in [`hand`]: address, name, and
//! an adapter that unpacks the arguments and calls the `sor-sim` function.
//! Declaring the signature is optional but gives sharper inputs (the decomp
//! only knows `ptr`; here it can be "pointer to 3 floats").
//!
//! Generated ports need nothing here: every entry of
//! `sor_sim::gen::REGISTRY` is tested automatically. To sharpen a generated
//! port's inputs without touching generated code, add its address to
//! [`overrides`].

use sor_ps2::Ps2F32;
use sor_sim::calc;
use sor_sim::guest::Guest;

use crate::sig::{parse_decl, Arg, Ret, Signature};
use crate::{Port, Source};

/// Read `N` consecutive floats (`lwc1` each).
pub fn read_f32s<const N: usize>(g: &mut dyn Guest, addr: u32) -> [Ps2F32; N] {
    std::array::from_fn(|i| g.read_f32(addr + 4 * i as u32))
}

/// Integer argument `i` as a 32-bit guest pointer.
fn ptr(ints: &[u64], i: usize) -> u32 {
    ints[i] as u32
}

// ---- calc.cpp -----------------------------------------------------------

fn fpu_vector_length(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let v = read_f32s::<3>(g, ptr(i, 0));
    (0, calc::fpu_vector_length(v))
}

fn fpu_distance(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let a = read_f32s::<3>(g, ptr(i, 0));
    let b = read_f32s::<3>(g, ptr(i, 1));
    (0, calc::fpu_distance(a, b))
}

fn fpu_normalize(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let (dst, src) = (ptr(i, 0), ptr(i, 1));
    let (n, len) = calc::fpu_normalize(read_f32s::<3>(g, src));
    for (k, c) in n.iter().enumerate() {
        g.write_f32(dst + 4 * k as u32, *c);
    }
    (0, len)
}

fn vu0_vector_length(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    // The original loads a whole quadword (`lqc2`); only x, y, z matter.
    let q = read_f32s::<4>(g, ptr(i, 0));
    (0, calc::vu0_vector_length([q[0], q[1], q[2]]))
}

fn vu0_distance(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let a = read_f32s::<4>(g, ptr(i, 0));
    let b = read_f32s::<4>(g, ptr(i, 1));
    (
        0,
        calc::vu0_distance([a[0], a[1], a[2]], [b[0], b[1], b[2]]),
    )
}

/// Corrections to the decomp's `signatures.tsv`, applied over it for every
/// function: as a callee (what its responder answers) and as a port.
/// Only for rows that are wrong or missing there; a port's sharper inputs
/// belong in `sor_sim::port_sigs`.
pub const CALLEE_SIGNATURES: &[(u32, &str)] = &[
    // operator new(unsigned int): no row in signatures.tsv.
    (0x226b20, "ptr(uint)"),
    // classSYSTEM::packet_malloc(unsigned int): returns the packet, listed as void.
    (0x1e8f00, "ptr(ptr, uint)"),
    // classHEAP::malloc(unsigned int, int): returns void*, listed as uint.
    (0x12c6c0, "ptr(ptr, uint, int)"),
    // __ptmf_scall (library helper; no row): `this` only. Its real input is
    // the table entry in `$t9`, which ports pass as a third argument for
    // the runtime; the original has junk in `$a2` there. Every call site in
    // the game calls a member function with no arguments, so `$a1` is junk
    // too (often a stack address left from copying the table).
    (0x100390, "void(ptr)"),
    // Get_sndatr_id(u8 (*attr)[4], float *pos, float range): the attribute
    // is 4 bytes, so a caller's `&attr` local compares on those 4, not on
    // the neighbouring locals (the callee passes it on, so its loads cannot
    // be followed).
    (0x3ac2d0, "int{-1..3}(bytes[4]*, f32[4]*, float)"),
    // sceVu0ViewScreenMatrix(m, scrz, ax, ay, cx, cy, zmin, zmax, nearz,
    // farz): library code, no row. Nine floats: `farz` goes on the stack.
    (
        0x103810,
        "void(f32[16]*, float, float, float, float, float, float, float, float, float)",
    ),
];

/// Callees that return a new object on every call, however alike the
/// calls: their responder never answers the same pointer twice.
pub const ALLOCATORS: &[u32] = &[0x226b20, 0x1e8f00, 0x12c6c0];

/// Hand-written ports.
pub fn hand() -> Vec<Port> {
    let vec3 = Arg::f32s(3);
    let quad = Arg::f32s(4);
    vec![
        Port::new(0x132b00, "Fpu_distance", fpu_distance).sig(Ret::Float, &[vec3, vec3]),
        Port::new(0x132b40, "Fpu_vector_length", fpu_vector_length).sig(Ret::Float, &[vec3]),
        Port::new(0x132b70, "Fpu_normalize", fpu_normalize).sig(Ret::Float, &[vec3, vec3]),
        Port::new(0x132bb0, "Vu0_distance", vu0_distance).sig(Ret::Float, &[quad, quad]),
        Port::new(0x132c10, "Vu0_vector_length", vu0_vector_length).sig(Ret::Float, &[quad]),
    ]
}

/// Declared signatures for generated ports, by address. Porters normally
/// declare them in `sor_sim::port_sigs::SIGNATURES` instead (text, see
/// [`crate::sig::parse_decl`]); an entry here wins.
pub fn overrides() -> Vec<(u32, Signature)> {
    Vec::new()
}

/// The declared signature for a generated port: [`overrides`], then
/// `sor_sim::port_sigs::SIGNATURES`.
///
/// # Panics
/// On a declaration that does not parse (the registry test catches it).
fn declared(addr: u32, over: &[(u32, Signature)]) -> (Option<Signature>, bool) {
    if let Some((_, s)) = over.iter().find(|(a, _)| *a == addr) {
        return (Some(s.clone()), true);
    }
    match sor_sim::port_sigs::SIGNATURES
        .iter()
        .find(|(a, _)| *a == addr)
    {
        Some((_, text)) => {
            let (sig, alias) = parse_decl(text).unwrap_or_else(|e| {
                panic!("sor_sim::port_sigs::SIGNATURES {addr:#08x} {text:?}: {e}")
            });
            (Some(sig), alias)
        }
        None => (None, true),
    }
}

/// Ports checked together with their callees instead of isolated: the
/// callees fill in out-parameters (packet pointers) that the function then
/// writes through, which no isolating responder can supply. Every callee
/// in the tree is itself a verified port.
pub const RUN_CALLEES: &[u32] = &[
    0x1508c0, // classMODEL::tag_make -> set_first_trans (0x150fe0)
    0x222dd0, // classMODEL_SCR::tag_make -> set_first_trans (0x2233e0) -> set_group_env_def (0x223280)
    0x1ed2e0, // classEFC_PCKT_SYS::move -> the packet callback and close (0x1ec540)
    0x2cef40, // classSCREFC::screfc_water -> its library vector/matrix calls fill locals the packet build reads
    0x18a080, // classEFC_SET_PARTICLE::efc_set_particle_move -> sceVu0ScaleVector fills its local `add`; isolated, the captured stack's stale bytes stand in for it
    0x22dfd0, // classEM_CTRLCODE::reg_value_size_test -> read_reg (0x22e710) fills the locals it passes to value_size_test
    0x1ec6c0, // classEFC_PCKT_SYS::move_line8_alpha -> close (0x1ec540), which relinks the lists
    0x1ec8c0, // classEFC_PCKT_SYS::move_line8 -> close (0x1ec540), which relinks the lists
    0x1eca00, // classEFC_PCKT_SYS::move_line4_alpha -> close (0x1ec540), which relinks the lists
    0x1ecbf0, // classEFC_PCKT_SYS::move_line4 -> close (0x1ec540), which relinks the lists
    0x1ecd20, // classEFC_PCKT_SYS::move_line2_alpha -> close (0x1ec540), which relinks the lists
    0x1ecf00, // classEFC_PCKT_SYS::move_line2 -> close (0x1ec540), which relinks the lists
    0x1ed020, // classEFC_PCKT_SYS::move_particle_alpha -> close (0x1ec540), which relinks the lists
    0x1ed1e0, // classEFC_PCKT_SYS::move_particle -> close (0x1ec540), which relinks the lists
];

/// Every registered port, in address order. A hand-written port wins over a
/// generated one at the same address.
pub fn all() -> Vec<Port> {
    let mut out = hand();
    let over = overrides();
    for g in sor_sim::gen::REGISTRY {
        if out.iter().any(|p| p.addr == g.addr) {
            continue;
        }
        let mut p = Port::from(g);
        (p.sig, p.allow_alias) = declared(g.addr, &over);
        p.run_callees = RUN_CALLEES.contains(&g.addr);
        if sor_sim::ports::REGISTRY.iter().any(|r| r.addr == g.addr) {
            p.source = Source::Reviewed;
        }
        out.push(p);
    }
    out.sort_by_key(|p| p.addr);
    out
}

/// The ports a person wrote or reviewed: [`hand`] plus
/// `sor_sim::ports::REGISTRY`. These must all verify; the decomp2rs drafts
/// need not.
pub fn reviewed() -> Vec<Port> {
    all()
        .into_iter()
        .filter(|p| p.source != Source::Generated)
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn callee_signatures_parse() {
        let mut seen = std::collections::BTreeSet::new();
        for &(addr, text) in super::CALLEE_SIGNATURES {
            crate::sig::parse_decl(text).unwrap_or_else(|e| panic!("{addr:#x}: {e}"));
            assert!(seen.insert(addr), "{addr:#x} corrected twice");
        }
    }

    #[test]
    fn registry_has_no_duplicates() {
        let all = super::all();
        let mut addrs: Vec<u32> = all.iter().map(|p| p.addr).collect();
        addrs.dedup();
        assert_eq!(addrs.len(), all.len());
        assert!(all.len() >= 5);
    }
}
