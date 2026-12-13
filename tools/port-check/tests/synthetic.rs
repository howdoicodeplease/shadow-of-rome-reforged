//! port-check on hand-assembled code: no ELF needed.

use std::collections::{BTreeMap, BTreeSet};

use ee_oracle::{Machine, Memory};
use port_check::{Arg, Checker, Port, Ret, Status};
use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

const JR_RA: u32 = 0x03E0_0008;

/// 0x1000: `v = *(u32*)a0; *(u32*)(a0+4) = v; return v + 1`.
/// 0x2000: calls 0x3000(a0 + 8, 7) and returns its result + a1.
fn machine() -> Machine {
    let mut mem = Memory::new();
    let code = [
        (0x1000, 0x8C82_0000), // lw v0,0(a0)
        (0x1004, 0xAC82_0004), // sw v0,4(a0)
        (0x1008, JR_RA),
        (0x100C, 0x2442_0001), //  addiu v0,v0,1
        (0x2000, 0x27BD_FFE0), // addiu sp,sp,-32
        (0x2004, 0xFFBF_0000), // sd ra,0(sp)
        (0x2008, 0xFFB0_0008), // sd s0,8(sp)
        (0x200C, 0x00A0_802D), // daddu s0,a1,zero
        (0x2010, 0x2405_0007), // addiu a1,zero,7
        (0x2014, 0x0C00_0C00), // jal 0x3000
        (0x2018, 0x2484_0008), //  addiu a0,a0,8
        (0x201C, 0x0050_1021), // addu v0,v0,s0
        (0x2020, 0xDFB0_0008), // ld s0,8(sp)
        (0x2024, 0xDFBF_0000), // ld ra,0(sp)
        (0x2028, JR_RA),
        (0x202C, 0x27BD_0020), //  addiu sp,sp,32
        (0x3000, 0x0000_000D), // break: isolated, never runs
        // 0x4000: int local = a1; return 0x3000(&local, 7).
        (0x4000, 0x27BD_FFE0), // addiu sp,sp,-32
        (0x4004, 0xFFBF_0000), // sd ra,0(sp)
        (0x4008, 0xAFA5_0010), // sw a1,16(sp)
        (0x400C, 0x2405_0007), // addiu a1,zero,7
        (0x4010, 0x0C00_0C00), // jal 0x3000
        (0x4014, 0x27A4_0010), //  addiu a0,sp,16
        (0x4018, 0xDFBF_0000), // ld ra,0(sp)
        (0x401C, JR_RA),
        (0x4020, 0x27BD_0020), //  addiu sp,sp,32
        // 0x5100: *(int*)0x3100() = a1. 0x3100 returns a pointer.
        (0x5100, 0x27BD_FFE0), // addiu sp,sp,-32
        (0x5104, 0xFFBF_0000), // sd ra,0(sp)
        (0x5108, 0xFFB0_0008), // sd s0,8(sp)
        (0x510C, 0x00A0_802D), // daddu s0,a1,zero
        (0x5110, 0x0C00_0C40), // jal 0x3100
        (0x5114, 0x0000_0000), //  nop
        (0x5118, 0xAC50_0000), // sw s0,0(v0)
        (0x511C, 0xDFB0_0008), // ld s0,8(sp)
        (0x5120, 0xDFBF_0000), // ld ra,0(sp)
        (0x5124, JR_RA),
        (0x5128, 0x27BD_0020), //  addiu sp,sp,32
        (0x3100, 0x0000_000D), // break: isolated
        // 0x5200: *a0 = a1; for (;;) 0x3200(a0);
        (0x5200, 0x27BD_FFE0), // addiu sp,sp,-32
        (0x5204, 0xAC85_0000), // sw a1,0(a0)
        (0x5208, 0x0C00_0C80), // jal 0x3200
        (0x520C, 0x0000_0000), //  nop
        (0x5210, 0x0800_1482), // j 0x5208
        (0x5214, 0x0000_0000), //  nop
        (0x3200, 0x0000_000D), // break: isolated
        // 0x5300: return *(int*)0x6000 + 1.
        (0x5300, 0x8C02_6000), // lw v0,0x6000(zero)
        (0x5304, JR_RA),
        (0x5308, 0x2442_0001), //  addiu v0,v0,1
        // 0x5400: *(u32*)0x10002010 = a1; return *(u32*)0x10002010.
        (0x5400, 0x3C08_1000), // lui t0,0x1000
        (0x5404, 0xAD05_2010), // sw a1,0x2010(t0)
        (0x5408, 0x8D02_2010), // lw v0,0x2010(t0)
        (0x540C, JR_RA),
        (0x5410, 0x0000_0000), //  nop
    ];
    for (a, w) in code {
        mem.write_u32(a, w).unwrap();
    }
    Machine::with_memory(mem, 0)
}

fn good_leaf(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let p = i[0] as u32;
    let v = g.read_u32(p);
    g.write_u32(p + 4, v);
    (
        u64::from(v.wrapping_add(1)) as u32 as i32 as u64,
        Ps2F32::ZERO,
    )
}

fn wrong_store(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let p = i[0] as u32;
    let v = g.read_u32(p);
    g.write_u32(p + 8, v);
    (u64::from(v.wrapping_add(1)), Ps2F32::ZERO)
}

fn wrong_return(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let p = i[0] as u32;
    let v = g.read_u32(p);
    g.write_u32(p + 4, v);
    (u64::from(v), Ps2F32::ZERO)
}

fn good_caller(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let (r, _) = g.call(0x3000, &[i[0].wrapping_add(8), 7], &[]);
    (r.wrapping_add(i[1]) as u32 as i32 as u64, Ps2F32::ZERO)
}

fn wrong_call_arg(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let (r, _) = g.call(0x3000, &[i[0].wrapping_add(8), 6], &[]);
    (r.wrapping_add(i[1]) as u32 as i32 as u64, Ps2F32::ZERO)
}

fn checker() -> Checker {
    let mut sigs = BTreeMap::new();
    sigs.insert(
        0x3000,
        port_check::Signature::new(Ret::INT, vec![Arg::PTR, Arg::INT]),
    );
    let mut callees = BTreeMap::new();
    callees.insert(0x2000, BTreeSet::from([0x3000]));
    callees.insert(0x4000, BTreeSet::from([0x3000]));
    callees.insert(0x5100, BTreeSet::from([0x3100]));
    callees.insert(0x5200, BTreeSet::from([0x3200]));
    sigs.insert(0x3100, port_check::Signature::new(Ret::Ptr, vec![]));
    sigs.insert(
        0x3200,
        port_check::Signature::new(Ret::Void, vec![Arg::PTR]),
    );
    Checker::new(machine(), sigs, callees, &[])
}

fn leaf(run: port_check::PortFn) -> Port {
    Port::new(0x1000, "leaf", run).sig(Ret::INT, &[Arg::data(16)])
}

#[test]
fn a_correct_leaf_port_verifies() {
    let r = checker().check(&leaf(good_leaf), 0..200);
    assert_eq!(r.status, Status::Verified, "{:#?}", r.failures);
    assert_eq!((r.passed, r.failed, r.trapped), (200, 0, 0));
}

#[test]
fn a_wrong_store_is_shown_as_a_memory_diff() {
    let r = checker().check(&leaf(wrong_store), 0..50);
    assert_eq!(r.status, Status::Mismatch);
    assert_eq!(r.failed, 50);
    let text = r.failures[0].diffs.join("\n");
    assert!(text.contains("memory: 2 word(s) differ"), "{text}");
    assert!(text.contains("0x01000004  original"), "{text}");
    assert!(text.contains("port ........"), "{text}");
}

#[test]
fn a_wrong_return_value_is_reported() {
    let r = checker().check(&leaf(wrong_return), 0..20);
    assert_eq!(r.status, Status::Mismatch);
    assert!(r.failures[0].diffs[0].starts_with("return $v0 (low 32 bits)"));
}

#[test]
fn isolated_callee_gets_the_same_answers_on_both_sides() {
    let p = Port::new(0x2000, "caller", good_caller).sig(Ret::INT, &[Arg::PTR, Arg::INT]);
    let mut c = checker();
    let r = c.check(&p, 0..200);
    assert_eq!(r.status, Status::Verified, "{:#?}", r.failures);
    assert_eq!(r.isolated, 1);
}

#[test]
fn a_wrong_call_argument_is_reported() {
    let p = Port::new(0x2000, "caller", wrong_call_arg).sig(Ret::INT, &[Arg::PTR, Arg::INT]);
    let r = checker().check(&p, 0..10);
    assert_eq!(r.status, Status::Mismatch);
    let text = r.failures[0].diffs.join("\n");
    assert!(text.contains("call #0 to 0x003000"), "{text}");
}

#[test]
fn memory_is_restored_between_cases() {
    let mut c = checker();
    let before = c.machine.mem.read_bytes(0x0100_0000, 64).unwrap();
    c.check(&leaf(good_leaf), 0..20);
    assert_eq!(c.machine.mem.read_bytes(0x0100_0000, 64).unwrap(), before);
}

#[test]
fn no_signature_is_its_own_status() {
    let p = Port::new(0x1000, "unknown", good_leaf);
    assert_eq!(checker().check(&p, 0..5).status, Status::NoSignature);
}

fn good_leaf_plus_stack_store(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    // A store into the oracle's stack region is frame-local on both sides.
    g.write_u32(0x01FE_03FC, 0xDEAD_BEEF);
    good_leaf(g, i, f)
}

#[test]
fn port_stores_into_the_stack_region_are_ignored_like_the_originals() {
    let r = checker().check(&leaf(good_leaf_plus_stack_store), 0..20);
    assert_eq!(r.status, Status::Verified, "{:#?}", r.failures);
}

fn spins_forever(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    loop {
        g.read_u32(i[0] as u32);
    }
}

fn panics(_: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let v: Vec<u64> = Vec::new();
    (v[i.len()], Ps2F32::ZERO)
}

#[test]
fn runaway_and_panicking_ports_fail_their_cases() {
    let mut c = checker();
    c.max_steps = 10_000;
    let r = c.check(&leaf(spins_forever), 0..3);
    assert_eq!(r.failed, 3);
    assert!(
        r.failures[0].diffs[0].contains("runaway"),
        "{:?}",
        r.failures[0].diffs
    );
    let r = c.check(&leaf(panics), 0..3);
    assert_eq!(r.failed, 3);
    assert!(
        r.failures[0].diffs[0].contains("panicked: index out of bounds"),
        "{:?}",
        r.failures[0].diffs
    );
}

/// The local lives somewhere else than in the original's frame.
fn local_out_param(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    g.write_u32(0x01FE_0100, i[1] as u32);
    g.call(0x3000, &[0x01FE_0100, 7], &[])
}

fn local_out_param_wrong(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    g.write_u32(0x01FE_0100, (i[1] as u32).wrapping_add(1));
    g.call(0x3000, &[0x01FE_0100, 7], &[])
}

#[test]
fn pointers_to_locals_compare_by_what_they_point_at() {
    let good = Port::new(0x4000, "local", local_out_param).sig(Ret::INT, &[Arg::PTR, Arg::INT]);
    let r = checker().check(&good, 0..100);
    assert_eq!(r.status, Status::Verified, "{:#?}", r.failures);
    let bad =
        Port::new(0x4000, "local", local_out_param_wrong).sig(Ret::INT, &[Arg::PTR, Arg::INT]);
    let r = checker().check(&bad, 0..10);
    assert_eq!(r.status, Status::Mismatch);
    let text = r.failures[0].diffs.join("\n");
    assert!(text.contains("argument 0 points at a local"), "{text}");
}

fn store_through_returned(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let (p, _) = g.call(0x3100, &[], &[]);
    g.write_u32(p as u32, i[1] as u32);
    (0, Ps2F32::ZERO)
}

#[test]
fn callees_returning_pointers_get_fresh_arenas() {
    let p =
        Port::new(0x5100, "alloc", store_through_returned).sig(Ret::Void, &[Arg::PTR, Arg::INT]);
    let r = checker().check(&p, 0..100);
    assert_eq!(r.status, Status::Verified, "{:#?}", r.failures);
    assert_eq!(r.trapped, 0);
}

fn task_loop(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    g.write_u32(i[0] as u32, i[1] as u32);
    loop {
        g.call(0x3200, &[i[0]], &[]);
    }
}

fn task_loop_wrong(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    g.write_u32(i[0] as u32, !(i[1] as u32));
    loop {
        g.call(0x3200, &[i[0]], &[]);
    }
}

#[test]
fn a_stop_callee_ends_a_task_loop_after_one_round() {
    let decl = |run| {
        let (sig, _) = port_check::parse_decl("void(data[16]*, int) stop{0x3200}").unwrap();
        let mut p = Port::new(0x5200, "task", run);
        p.sig = Some(sig);
        p
    };
    let r = checker().check(&decl(task_loop), 0..100);
    assert_eq!(r.status, Status::Verified, "{:#?}", r.failures);
    let r = checker().check(&decl(task_loop_wrong), 0..10);
    assert_eq!(r.status, Status::Mismatch);
}

fn read_global(g: &mut dyn Guest, _: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let v = g.read_u32(0x6000).wrapping_add(1);
    (v as i32 as u64, Ps2F32::ZERO)
}

#[test]
fn globals_are_seeded_on_both_sides() {
    let (sig, _) = port_check::parse_decl("int() global{0x6000:u32=5..9}").unwrap();
    let mut p = Port::new(0x5300, "global", read_global);
    p.sig = Some(sig);
    let mut c = checker();
    let r = c.check(&p, 0..100);
    assert_eq!(r.status, Status::Verified, "{:#?}", r.failures);
    assert_eq!(c.machine.mem.read_u32(0x6000).unwrap(), 0, "restored");
}

fn hw_register(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    g.write_u32(0x1000_2010, i[1] as u32);
    (g.read_u32(0x1000_2010) as i32 as u64, Ps2F32::ZERO)
}

fn hw_register_wrong(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    g.write_u32(0x1000_2010, i[1] as u32 ^ 1);
    g.write_u32(0x1000_2010, i[1] as u32);
    (g.read_u32(0x1000_2010) as i32 as u64, Ps2F32::ZERO)
}

#[test]
fn hardware_register_writes_are_compared_in_order() {
    let p = Port::new(0x5400, "hw", hw_register).sig(Ret::INT, &[Arg::PTR, Arg::INT]);
    let r = checker().check(&p, 0..50);
    assert_eq!(r.status, Status::Verified, "{:#?}", r.failures);
    let p = Port::new(0x5400, "hw", hw_register_wrong).sig(Ret::INT, &[Arg::PTR, Arg::INT]);
    let r = checker().check(&p, 0..10);
    assert_eq!(r.status, Status::Mismatch);
    let text = r.failures[0].diffs.join("\n");
    assert!(text.contains("hardware write #0"), "{text}");
}

#[test]
fn stack_argument_slots_are_restored() {
    let mut c = checker();
    let top = ee_oracle::STACK_TOP;
    let before = c.machine.mem.read_bytes(top - 0x100, 0x100).unwrap();
    let p = Port::new(0x5300, "many", read_global).sig(Ret::INT, &[Arg::INT; 12]);
    c.check(&p, 0..20);
    assert_eq!(
        c.machine.mem.read_bytes(top - 0x100, 0x100).unwrap(),
        before
    );
}

/// A base RAM image whose word at 0x6000 is `v` (and whose code is put
/// back from the machine's own image).
fn base_with_global(c: &Checker, v: u32) -> port_check::base::BaseRam {
    let image = c
        .machine
        .mem
        .read_bytes(0, ee_oracle::mem::RAM_SIZE)
        .unwrap();
    let mut ram = image.clone();
    ram[0x6000..0x6004].copy_from_slice(&v.to_le_bytes());
    // A capture hook over the function's first word must not survive.
    ram[0x5300..0x5304].copy_from_slice(&0x0800_0000u32.to_le_bytes());
    port_check::base::BaseRam::from_bytes(ram, &image, &[(0x5300, 12)]).unwrap()
}

#[test]
fn base_ram_ports_start_from_the_image() {
    let mut c = checker();
    c.base_ram = Some(std::sync::Arc::new(base_with_global(&c, 41)));
    // Varying arguments: distinct inputs, so it can verify.
    let (sig, _) = port_check::parse_decl("int(int) state{ram}").unwrap();
    let mut p = Port::new(0x5300, "global", read_global);
    p.sig = Some(sig);
    let r = c.check(&p, 0..100);
    assert_eq!(r.status, Status::Verified, "{:#?}", r.failures);
    // The image was really used: the original read 41 (a port returning
    // 1 regardless would now mismatch).
    let wrong = Port {
        run: |_: &mut dyn Guest, _: &[u64], _: &[Ps2F32]| (1, Ps2F32::ZERO),
        ..p.clone()
    };
    assert_eq!(c.check(&wrong, 0..5).status, Status::Mismatch);
    // And the ELF image is back afterwards.
    assert_eq!(c.machine.mem.read_u32(0x6000).unwrap(), 0);
}

#[test]
fn base_ram_with_fixed_inputs_does_not_verify() {
    let mut c = checker();
    c.base_ram = Some(std::sync::Arc::new(base_with_global(&c, 41)));
    let (sig, _) = port_check::parse_decl("int() state{ram}").unwrap();
    let mut p = Port::new(0x5300, "global", read_global);
    p.sig = Some(sig);
    let r = c.check(&p, 0..100);
    assert_eq!(r.passed, 100);
    assert_eq!(r.status, Status::Inconclusive, "one distinct input only");
    assert!(r.first_trap.unwrap().contains("distinct"));
}

#[test]
fn base_ram_ports_without_an_image_stay_inconclusive() {
    let (sig, _) = port_check::parse_decl("int(int) state{ram}").unwrap();
    let mut p = Port::new(0x5300, "global", read_global);
    p.sig = Some(sig);
    let r = checker().check(&p, 0..10);
    assert_eq!((r.status, r.cases), (Status::Inconclusive, 0));
}
