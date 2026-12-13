//! The hook code, run on `ee-oracle` against the real ELF, and a whole
//! capture session against a fake PCSX2. Needs `SOR_ELF` (and
//! `SOR_FUNCTIONS` for the session); skips without them.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use ee_capture::hook::{self, Hit, Hook, Plan};
use ee_capture::pine::{fake, Pine};
use ee_capture::session::{self, Options, States, Target};
use ee_oracle::{Args, Machine, Memory, Trap, RETURN_SENTINEL, SCRATCH_BASE, STACK_TOP};
use sor_ps2::Ps2F32;

const FPU_VECTOR_LENGTH: u32 = 0x132b40;

fn elf() -> Option<Vec<u8>> {
    let p = std::env::var("SOR_ELF").ok()?;
    Some(std::fs::read(p).expect("SOR_ELF readable"))
}

/// Write the plan's code and one hook into a memory image, as `install`
/// does over PINE.
fn install(mem: &mut Memory, plan: &Plan, h: &Hook, state: u32) {
    for i in (0..hook::MB_SIZE).step_by(4) {
        mem.write_u32(plan.mailbox + i, 0).unwrap();
    }
    mem.write_u32(plan.mailbox + hook::MB_STATE, state).unwrap();
    for (i, &w) in plan.s_code.iter().enumerate() {
        mem.write_u32(plan.s_addr + 4 * i as u32, w).unwrap();
    }
    for (i, &w) in h.tramp_code(plan.s_addr).iter().enumerate() {
        mem.write_u32(h.tramp + 4 * i as u32, w).unwrap();
    }
    let p = h.patch();
    mem.write_u32(h.site, p[0]).unwrap();
    mem.write_u32(h.site + 4, p[1]).unwrap();
}

fn setup() -> Option<(Machine, Plan, Hook, Args)> {
    let bytes = elf()?;
    let mut m = Machine::from_elf_bytes(&bytes).unwrap();
    m.guarded.clear();
    let plan = Plan::new(&[hook::DEFAULT_CAVE]).unwrap();
    let orig = hook::check_site(&m.mem, FPU_VECTOR_LENGTH, 0x40, FPU_VECTOR_LENGTH).unwrap();
    let h = Hook {
        func: FPU_VECTOR_LENGTH,
        site: FPU_VECTOR_LENGTH,
        orig,
        tramp: plan.slots[5],
    };
    for (i, v) in [3.0f32, 4.0, 12.0].iter().enumerate() {
        m.mem
            .write_u32(SCRATCH_BASE + 4 * i as u32, v.to_bits())
            .unwrap();
    }
    let args = Args {
        int: vec![u64::from(SCRATCH_BASE), 0x1234_5678_9abc_def0, 7, u64::MAX],
        float: vec![Ps2F32::from_bits(0x3fc0_0000); 8],
    };
    Some((m, plan, h, args))
}

#[test]
fn disabled_hook_passes_through() {
    let Some((mut m, plan, h, args)) = setup() else {
        eprintln!("SOR_ELF not set; skipping");
        return;
    };
    let base = m.run(FPU_VECTOR_LENGTH, &args, 10_000).unwrap();
    for state in [hook::STATE_DISABLED, hook::STATE_SAVING, hook::STATE_HIT] {
        let mut hm = m.clone();
        install(&mut hm.mem, &plan, &h, state);
        let out = hm.run(FPU_VECTOR_LENGTH, &args, 10_000).unwrap();
        assert_eq!(out.f0_bits, base.f0_bits);
        assert_eq!(out.f0.to_bits(), 13.0f32.to_bits());
        assert_eq!(out.visible_writes(), base.visible_writes());
        for r in (1..32).filter(|&r| r != 2 && r != 29 && r != 31) {
            assert_eq!(hm.cpu.gpr[r], m.cpu.gpr[r], "register {r} changed");
        }
        assert_eq!(hm.cpu.r32(29), STACK_TOP, "sp restored");
        assert_eq!(hm.mem.read_u32(plan.mailbox + hook::MB_SEQ).unwrap(), 0);
    }
}

#[test]
fn hit_saves_registers_spins_and_resumes() {
    let Some((mut m, plan, h, args)) = setup() else {
        eprintln!("SOR_ELF not set; skipping");
        return;
    };
    let base = m.run(FPU_VECTOR_LENGTH, &args, 10_000).unwrap();
    let base_cpu = m.cpu.clone();
    install(&mut m.mem, &plan, &h, hook::STATE_IDLE);
    // The game spins in the hook until released.
    let err = m.run(FPU_VECTOR_LENGTH, &args, 5_000).unwrap_err();
    assert!(matches!(err.trap, Trap::StepLimit { .. }), "{err}");
    let spin_pc = m.cpu.pc;
    assert!(spin_pc >= plan.s_addr && spin_pc < plan.s_addr + 4 * plan.s_code.len() as u32);
    let mb = m.mem.read_bytes(plan.mailbox, hook::MB_SIZE).unwrap();
    let hit = Hit::from_mailbox(&mb);
    assert_eq!(
        m.mem.read_u32(plan.mailbox + hook::MB_STATE).unwrap(),
        hook::STATE_HIT
    );
    assert_eq!(hit.seq, 1);
    assert_eq!(plan.slot_of(hit.hook_ra), Some(5));
    assert_eq!(hit.gpr[4] as u64, u64::from(SCRATCH_BASE));
    assert_eq!(hit.gpr[5] as u64, 0x1234_5678_9abc_def0);
    assert_eq!(hit.gpr[6] as u64, 7);
    assert_eq!(hit.gpr[7] as u64, u64::MAX);
    assert_eq!(hit.gpr[29] as u32, STACK_TOP, "entry sp");
    assert_eq!(hit.gpr[31] as u32, RETURN_SENTINEL, "entry ra");
    assert_eq!(hit.gpr[28] as u32, m.gp, "gp");
    assert_eq!(hit.fpr[12], 0x3fc0_0000);
    // Release: the host writes STATE = 0. Step on to the return.
    m.mem.write_u32(plan.mailbox + hook::MB_STATE, 0).unwrap();
    let mut n = 0;
    while m.cpu.pc != RETURN_SENTINEL {
        m.cpu.step(&mut m.mem).unwrap();
        n += 1;
        assert!(n < 10_000, "did not return");
    }
    assert_eq!(m.cpu.fpr[0], base.f0_bits);
    for r in (1..32).filter(|&r| r != 2 && r != 29 && r != 31) {
        assert_eq!(
            m.cpu.gpr[r], base_cpu.gpr[r],
            "register {r} differs after the hook"
        );
    }
    assert_eq!(m.cpu.r32(29), base_cpu.r32(29));
    assert_eq!(m.mem.read_u32(plan.mailbox + hook::MB_STATE).unwrap(), 0);
    // A second hit captures again.
    let err = m.run(FPU_VECTOR_LENGTH, &args, 5_000).unwrap_err();
    assert!(matches!(err.trap, Trap::StepLimit { .. }));
    assert_eq!(m.mem.read_u32(plan.mailbox + hook::MB_SEQ).unwrap(), 2);
}

#[test]
fn hit_with_nobody_listening_gives_up_and_disables_hooks() {
    let Some((mut m, _, h, args)) = setup() else {
        eprintln!("SOR_ELF not set; skipping");
        return;
    };
    let base = m.run(FPU_VECTOR_LENGTH, &args, 10_000).unwrap();
    let plan = Plan::with_spin_limit(&[hook::DEFAULT_CAVE], 200).unwrap();
    install(&mut m.mem, &plan, &h, hook::STATE_IDLE);
    // Returns on its own, with the right result, after the spin runs out.
    let out = m.run(FPU_VECTOR_LENGTH, &args, 20_000).unwrap();
    assert_eq!(out.f0_bits, base.f0_bits);
    assert_eq!(
        m.mem.read_u32(plan.mailbox + hook::MB_STATE).unwrap(),
        hook::STATE_DISABLED
    );
    assert_eq!(m.mem.read_u32(plan.mailbox + hook::MB_SEQ).unwrap(), 1);
    // Later hits pass straight through.
    let out = m.run(FPU_VECTOR_LENGTH, &args, 20_000).unwrap();
    assert_eq!(out.f0_bits, base.f0_bits);
    assert_eq!(m.mem.read_u32(plan.mailbox + hook::MB_SEQ).unwrap(), 1);
}

#[test]
fn host_hold_keeps_the_game_paused_past_the_spin_limit() {
    let Some((mut m, _, h, args)) = setup() else {
        eprintln!("SOR_ELF not set; skipping");
        return;
    };
    let plan = Plan::with_spin_limit(&[hook::DEFAULT_CAVE], 200).unwrap();
    install(&mut m.mem, &plan, &h, hook::STATE_IDLE);
    let err = m.run(FPU_VECTOR_LENGTH, &args, 500).unwrap_err();
    assert!(matches!(err.trap, Trap::StepLimit { .. }), "{err}");
    assert_eq!(
        m.mem.read_u32(plan.mailbox + hook::MB_STATE).unwrap(),
        hook::STATE_HIT
    );
    // The host holds it as `session::hold` does: write a long count, look
    // again a moment later, and write again if the game's own count-down
    // store landed over it. Try it at every point of the spin loop.
    for phase in 0..9 {
        let mut held = false;
        for _ in 0..4 {
            m.mem
                .write_u32(plan.mailbox + hook::MB_COUNT, hook::HOLD_COUNT)
                .unwrap();
            for _ in 0..12 {
                m.cpu.step(&mut m.mem).unwrap();
            }
            if m.mem.read_u32(plan.mailbox + hook::MB_COUNT).unwrap() > hook::HOLD_COUNT / 2 {
                held = true;
                break;
            }
        }
        assert!(held, "phase {phase}");
        for _ in 0..5_000 {
            m.cpu.step(&mut m.mem).unwrap();
        }
        // Thousands of steps later it is still paused; shift the phase.
        m.cpu.step(&mut m.mem).unwrap();
    }
    assert!(m.cpu.pc >= plan.s_addr && m.cpu.pc < plan.s_addr + 4 * plan.s_code.len() as u32);
    assert_eq!(
        m.mem.read_u32(plan.mailbox + hook::MB_STATE).unwrap(),
        hook::STATE_HIT
    );
    // Released, it finishes.
    m.mem.write_u32(plan.mailbox + hook::MB_STATE, 0).unwrap();
    let mut n = 0;
    while m.cpu.pc != RETURN_SENTINEL {
        m.cpu.step(&mut m.mem).unwrap();
        n += 1;
        assert!(n < 10_000, "did not return");
    }
}

/// Save states from a fixed RAM image.
struct FixedStates(Vec<u8>);

impl States for FixedStates {
    fn wait(
        &mut self,
        _: u8,
        _: SystemTime,
        _: Duration,
    ) -> Result<(PathBuf, Vec<u8>, Vec<u8>), String> {
        Ok((PathBuf::from("fake.p2s"), self.0.clone(), vec![0; 16 << 10]))
    }
}

#[test]
fn session_against_fake_pcsx2_writes_checked_cases() {
    let (Some(bytes), Ok(manifest)) = (elf(), std::env::var("SOR_FUNCTIONS")) else {
        eprintln!("SOR_ELF / SOR_FUNCTIONS not set; skipping");
        return;
    };
    let m = Machine::from_elf_bytes(&bytes).unwrap();
    let plan = Plan::new(&[hook::DEFAULT_CAVE]).unwrap();
    let orig = hook::check_site(&m.mem, FPU_VECTOR_LENGTH, 0x40, FPU_VECTOR_LENGTH).unwrap();
    let target = Target {
        func: FPU_VECTOR_LENGTH,
        name: "Fpu_vector_length".into(),
        site: FPU_VECTOR_LENGTH,
        orig,
    };
    // "Game" RAM: the ELF image with a vector on the heap, as if live.
    let mut ram = m.mem.read_bytes(0, 32 << 20).unwrap();
    let vec_at = 0x0080_0010usize;
    for (i, v) in [1.0f32, 2.0, 2.0].iter().enumerate() {
        ram[vec_at + 4 * i..vec_at + 4 * i + 4].copy_from_slice(&v.to_bits().to_le_bytes());
    }
    // ...as the hook would leave it: patched (the session unpatches).
    ram[FPU_VECTOR_LENGTH as usize..FPU_VECTOR_LENGTH as usize + 4]
        .copy_from_slice(&hook::j(plan.slots[0]).to_le_bytes());
    // Two hits of slot 0 with a0 = the vector.
    let mut img = vec![0u8; hook::MB_SIZE as usize];
    img[0..4].copy_from_slice(&1u32.to_le_bytes());
    img[8..12].copy_from_slice(&(plan.slots[0] + hook::TRAMP_RET).to_le_bytes());
    let g = |r: u32| (hook::MB_GPR + 16 * r) as usize;
    img[g(4)..g(4) + 4].copy_from_slice(&(vec_at as u32).to_le_bytes());
    img[g(29)..g(29) + 4].copy_from_slice(&(0x01f0_0000u32 - hook::FRAME).to_le_bytes());
    let mut server = fake::Server::new(ram.clone());
    server.mailbox = plan.mailbox;
    server.hits = vec![img.clone(), img];
    let mut pine = Pine::new(server);

    let elf_path = std::env::var("SOR_ELF").unwrap();
    let w_checker = {
        let functions =
            ee_oracle::graph::functions_from_manifest(&std::fs::read_to_string(&manifest).unwrap());
        let graph = ee_oracle::graph::Graph::build(&m.mem, &functions);
        let callees = graph
            .mapped
            .keys()
            .map(|a| (*a, graph.bodies[a].calls.clone()))
            .collect();
        let all = port_check::ports::all();
        let mut c = port_check::Checker::new(
            Machine::from_elf_bytes(&std::fs::read(&elf_path).unwrap()).unwrap(),
            Default::default(),
            callees,
            &all,
        );
        c.entries = graph.mapped.keys().copied().collect();
        (c, all)
    };
    let (mut checker, all) = w_checker;
    let port = all
        .iter()
        .find(|p| p.addr == FPU_VECTOR_LENGTH)
        .unwrap()
        .clone();
    let out = std::env::temp_dir().join(format!("ee-capture-test-{}", std::process::id()));
    let mut lines = Vec::new();
    let mut sink = |c: session::Captured<'_>| -> Result<String, String> {
        assert_eq!(
            &c.ram[FPU_VECTOR_LENGTH as usize..FPU_VECTOR_LENGTH as usize + 8],
            &m.mem.read_bytes(FPU_VECTOR_LENGTH, 8).unwrap()[..],
            "unpatched"
        );
        let entry = port_check::captured::Entry {
            ram: &c.ram,
            spr: &c.spr,
            gpr: c.hit.gpr,
            fpr: c.hit.fpr,
            source: "fake".into(),
        };
        let x = port_check::captured::extract(&mut checker, &port, &entry)?;
        assert_eq!(x.verdict, Some(port_check::Verdict::Pass));
        let dir = session::case_dir(&out, FPU_VECTOR_LENGTH);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{}.sorcase", c.n)), x.case.to_bytes()).unwrap();
        Ok(format!("case {}: {} regions", c.n, x.case.regions.len()))
    };
    let opts = Options {
        per_target: 2,
        batch_time: Duration::from_secs(5),
        min_gap: Duration::ZERO,
        ..Options::default()
    };
    let tally = session::run(
        &mut pine,
        &mut FixedStates(ram),
        &m.mem,
        &plan,
        &[target],
        &opts,
        &mut sink,
        &mut |l| lines.push(l.to_string()),
    )
    .unwrap();
    assert_eq!(
        tally.captured.get(&FPU_VECTOR_LENGTH),
        Some(&2),
        "{lines:?}"
    );
    // The site is restored in the game afterwards.
    let site = pine.read_bytes(FPU_VECTOR_LENGTH, 8).unwrap();
    assert_eq!(site, m.mem.read_bytes(FPU_VECTOR_LENGTH, 8).unwrap());
    // The cases load and keep the heap page with the vector.
    let cases = port_check::captured::load_dir(&out).unwrap();
    let c = &cases[&FPU_VECTOR_LENGTH];
    assert_eq!(c.len(), 2);
    assert_eq!(c[0].1.ints[0], 0x0080_0010);
    assert!(c[0]
        .1
        .regions
        .iter()
        .any(|(a, b)| *a == 0x80_0000 && b.len() == 0x1000));
    let r = port_check::captured::check_captured(&mut checker, &port, c);
    assert_eq!((r.passed, r.failed, r.trapped), (2, 0, 0));
    std::fs::remove_dir_all(&out).ok();
}
