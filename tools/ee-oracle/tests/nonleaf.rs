//! Oracle features for non-leaf functions, exercised on original code from
//! the user's own ELF: stack-passed arguments, call tracing through library
//! routines, guards at system boundaries, and stubs.
//!
//! `SOR_ELF=/path/to/SLES_529.50 cargo test -p ee-oracle --test nonleaf`
//! Without `SOR_ELF` these tests print a notice and pass vacuously.
//!
//! The reference functions below are test models written from the
//! decomp's recovered source, not ports: they only show that the oracle
//! feeds and observes the original code correctly.

use std::cell::RefCell;
use std::rc::Rc;

use ee_oracle::{boundary, Args, CallKind, Machine, Stub, Trap, SCRATCH_BASE};

/// classPAD::input_data(int now, uint up, uint down, int max, int min,
/// int add, uchar flag, uint pad_id): nine arguments with `this`, so
/// `pad_id` is the first stack argument.
const PAD_INPUT_DATA: u32 = 0x12c830;
/// Cms_SetStrVolume(CMS_BGM_STREAM*, ushort): queues a command inside
/// Cms_Enter/LeaveCriticalSection (library code using mfc0/di/ei).
const CMS_SET_STR_VOLUME: u32 = 0x27d8b0;
/// set_bgm_volume(int, uint): tail-jumps to 0x27da90, which waits on a
/// semaphore (a kernel call).
const SET_BGM_VOLUME: u32 = 0x2f7460;
const SET_BGM_VOLUME_TARGET: u32 = 0x27da90;

fn machine() -> Option<Machine> {
    let path = std::env::var_os("SOR_ELF")?;
    let bytes = std::fs::read(&path).expect("read SOR_ELF");
    Some(Machine::from_elf_bytes(&bytes).expect("load ELF"))
}

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
}

/// Offsets in classPAD: 16 VIRTUAL_PAD_WORK of 60 bytes from +0xeec.
const VPAD: u32 = 0xeec;
const VPAD_SIZE: u32 = 60;

#[allow(clippy::too_many_arguments)]
fn input_data_model(
    keys: &[[u32; 6]; 16],
    now: i32,
    up: u32,
    down: u32,
    max: i32,
    min: i32,
    add: i32,
    flag: u8,
    pad: usize,
) -> i32 {
    // keys[pad] = Data.On, Data.Trg, Data.Rep, Custom.On, Custom.Trg, Custom.Rep
    let k = keys[pad];
    let sel = match flag & 0xc {
        8 => 0,
        4 => 1,
        _ => 2,
    };
    let key = if flag & 1 != 0 { k[sel] } else { k[3 + sel] };
    let mut n = now;
    if key & up != 0 {
        n = n.wrapping_add(add);
    }
    if key & down != 0 {
        n = n.wrapping_sub(add);
    }
    if n < min {
        if flag & 2 != 0 {
            min
        } else if flag & 0x10 != 0 {
            max.wrapping_add(n.wrapping_sub(min))
        } else {
            max
        }
    } else if max < n {
        if flag & 2 != 0 {
            max
        } else if flag & 0x10 != 0 {
            min.wrapping_add(n.wrapping_sub(max).wrapping_sub(1))
        } else {
            min
        }
    } else {
        n
    }
}

#[test]
fn stack_argument_reaches_original_code() {
    let Some(mut m) = machine() else {
        eprintln!("SOR_ELF not set: skipping");
        return;
    };
    let this = SCRATCH_BASE;
    let mut rng = Rng(0x2545_F491);
    let mut keys = [[0u32; 6]; 16];
    for (pad, k) in keys.iter_mut().enumerate() {
        for v in k.iter_mut() {
            *v = rng.next();
        }
        let base = this + VPAD + VPAD_SIZE * pad as u32;
        for (off, v) in [0x00, 0x08, 0x10, 0x24, 0x2c, 0x30].iter().zip(k.iter()) {
            m.mem.write_u32(base + off, *v).unwrap();
        }
    }
    for case in 0..20_000 {
        let pad = (rng.next() % 16) as usize;
        // flag & 0xc == 0xc leaves the key uninitialised in the original.
        let flag = (rng.next() as u8 & 0x13) | [0, 4, 8][(rng.next() % 3) as usize];
        let (up, down) = (1 << (rng.next() % 32), 1 << (rng.next() % 32));
        let min = (rng.next() % 50) as i32 - 25;
        let max = min + (rng.next() % 50) as i32;
        let now = min - 5 + (rng.next() % 60) as i32;
        let add = (rng.next() % 4) as i32 + 1;
        let int = vec![
            this as u64,
            now as i64 as u64,
            up as u64,
            down as u64,
            max as i64 as u64,
            min as i64 as u64,
            add as i64 as u64,
            flag as u64,
            pad as u64,
        ];
        let out = m
            .run(PAD_INPUT_DATA, &Args::ints(&int), 10_000)
            .unwrap_or_else(|f| panic!("case {case}: {f}"));
        let want = input_data_model(&keys, now, up, down, max, min, add, flag, pad);
        assert_eq!(out.v0 as i32, want, "case {case}: args {int:x?}");
        assert!(out.visible_writes().is_empty(), "input_data must not store");
        assert!(out.calls.is_empty());
    }
}

#[test]
fn library_critical_section_runs_and_is_traced() {
    let Some(mut m) = machine() else {
        eprintln!("SOR_ELF not set: skipping");
        return;
    };
    let enter = boundary::by_name("Cms_EnterCriticalSection").unwrap().addr;
    let leave = boundary::by_name("Cms_LeaveCriticalSection").unwrap().addr;
    let h = SCRATCH_BASE + 0x1000;
    let mut rng = Rng(7);
    for case in 0..2_000 {
        let wr = (rng.next() % 16) as u8;
        let count = (rng.next() % 20) as u8;
        let vol = rng.next() as u16;
        m.mem.load_bytes(h, &[0u8; 0xa0]).unwrap();
        m.mem.write(h + 0x99, 1, wr as u128).unwrap();
        m.mem.write(h + 0x9a, 1, count as u128).unwrap();

        let out = m
            .run(
                CMS_SET_STR_VOLUME,
                &Args::ints(&[h as u64, vol as u64]),
                10_000,
            )
            .unwrap_or_else(|f| panic!("case {case}: {f}"));

        // Model: volume stored, then one command queued if there is room.
        let mut want = [0u8; 0xa0];
        want[0x9e..0xa0].copy_from_slice(&vol.to_le_bytes());
        want[0x99] = wr;
        want[0x9a] = count;
        if count < 16 {
            want[0x9a] = count + 1;
            want[0x88 + wr as usize] = 5;
            want[0x99] = if wr + 1 >= 16 { 0 } else { wr + 1 };
        }
        assert_eq!(m.mem.read_bytes(h, 0xa0).unwrap(), want, "case {case}");

        let calls: Vec<_> = out
            .calls
            .iter()
            .map(|c| (c.depth, c.target, c.kind, c.ret.is_some()))
            .collect();
        assert_eq!(
            calls,
            vec![
                (1, enter, CallKind::Executed, true),
                (1, leave, CallKind::Executed, true),
            ]
        );
        // Enter reports that interrupts were enabled; Leave re-enables them.
        assert_eq!(out.calls[0].ret.unwrap().v0 as u64, 1);
        assert_ne!(m.cpu.cop0_status & ee_oracle::cpu::STATUS_EIE, 0);
    }
}

#[test]
fn system_boundary_is_guarded_and_tail_call_can_be_stubbed() {
    let Some(mut m) = machine() else {
        eprintln!("SOR_ELF not set: skipping");
        return;
    };
    // Unstubbed, the run stops at the kernel wrapper, by name.
    let f = m
        .run(SET_BGM_VOLUME, &Args::ints(&[0, 50]), 10_000)
        .unwrap_err();
    match f.trap {
        Trap::Boundary { name, .. } => assert_eq!(name, "WaitSema"),
        other => panic!("expected a boundary trap, got {other:?}"),
    }

    // Stub the game callee itself and record what it receives.
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&seen);
    m.stub(
        SET_BGM_VOLUME_TARGET,
        Stub::func(move |ctx| {
            log.borrow_mut().push(ctx.arg32(0)?);
            ctx.ret(0);
            Ok(())
        }),
    );
    for vol in 0u32..=300 {
        let out = m
            .run(SET_BGM_VOLUME, &Args::ints(&[0, vol as u64]), 10_000)
            .unwrap_or_else(|f| panic!("vol {vol}: {f}"));
        let want = (((vol & 0xff) as i32 * 32767) / 100) as u16 as u32;
        assert_eq!(seen.borrow().last().copied(), Some(want), "vol {vol}");
        assert_eq!(out.calls.len(), 1);
        let c = &out.calls[0];
        assert_eq!(c.kind, CallKind::Stubbed);
        assert_eq!(c.target, SET_BGM_VOLUME_TARGET);
        assert_eq!(c.site, None, "reached by a tail jump, not a jal");
    }
}
