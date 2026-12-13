//! Differential tests of the libgraph / libdma / libdev ports against the
//! original routines in the user's retail ELF, run on the `ee-oracle`
//! R5900 interpreter.
//!
//! `SOR_ELF=/path/to/SLES_529.50 cargo test -p sor-platform --test oracle_libgraph`
//! Without `SOR_ELF` every test prints a notice and passes vacuously.
//!
//! How the original is run. The oracle has no hardware: a load or store at
//! a register address faults. Here the two register windows are mapped as
//! plain memory and the interpreter is single-stepped:
//!
//! * before a load whose address is a hardware register, the window is
//!   filled with what the port's [`Hardware`] model answers for that read;
//! * after each step, every new store into a window is taken from the
//!   oracle's write log and applied to the model with [`Hardware::write`]
//!   (which runs a started DMA channel against the oracle's memory);
//! * a `syscall` is answered by the same [`GsSys`] / [`Kernel`] model the
//!   port calls.
//!
//! So the original and the port both drive an identical, separately cloned
//! model, and a case passes when all of these are equal: the return value
//! (where the routine has one), every RAM byte written outside the stack
//! (same set of addresses, same final values), the ordered log of hardware
//! register writes, the hardware model's final registers and captured DMA
//! packets, the ordered log of kernel calls, and the final kernel state.

use std::collections::BTreeMap;

use ee_oracle::{is_stack, Machine, Memory, Trap, RETURN_SENTINEL, SCRATCH_BASE, STACK_TOP};
use sor_platform::hw::{Channel, Hardware, CHCR, D_STAT, GS_CSR, I_STAT, MADR, QWC, TADR};
use sor_platform::kernel::Kernel;
use sor_platform::libdev::{self, sce_dev_vif0_reset};
use sor_platform::libdma::{
    self, sce_dma_put_env, sce_dma_reset, sce_dma_send_i, sce_dma_send_n, sce_dma_sync,
};
use sor_platform::libgraph::{
    self, sce_gs_exec_load_image, sce_gs_put_draw_env, sce_gs_reset_graph, sce_gs_reset_path,
    sce_gs_set_def_dbuff, sce_gs_set_def_dbuff_dc, sce_gs_sync_path, sce_gs_sync_v,
    sce_gs_sync_v_callback, GsSys, GS_STATE,
};
use sor_platform::GuestMem;

// Entry points in the retail ELF.
const RESET_GRAPH: u32 = 0x1003c8;
const RESET_PATH: u32 = 0x100568;
const PUT_DRAW_ENV: u32 = 0x100db0;
const SET_DEF_DBUFF: u32 = 0x100e98;
const SYNC_V: u32 = 0x101130;
const SYNC_PATH: u32 = 0x1011c8;
const EXEC_LOAD_IMAGE: u32 = 0x1016c8;
const SYNC_V_CALLBACK: u32 = 0x101848;
const SET_DEF_DBUFF_DC: u32 = 0x101ac8;
const DMA_RESET: u32 = 0x101f30;
const DMA_PUT_ENV: u32 = 0x102010;
const DMA_SEND_N: u32 = 0x1022a0;
const DMA_SEND_I: u32 = 0x102318;
const DMA_SYNC: u32 = 0x1024d8;
const VIF0_RESET: u32 = 0x103ce8;

// Routines the harness answers itself.
const PRINTF: u32 = 0x1119c8;
const SCE_OPEN: u32 = 0x114068;
const SCE_READ: u32 = 0x1146b0;
const SCE_CLOSE: u32 = 0x1142f8;
/// The two places the original waits for the VBlank interrupt.
const VBLANK_POLL: [u32; 2] = [0x10f1b0, 0x10f250];

const MAX_STEPS: u64 = 2_000_000;

fn elf_bytes() -> Option<Vec<u8>> {
    let Some(path) = std::env::var_os("SOR_ELF") else {
        eprintln!("SOR_ELF not set: skipping the oracle comparison");
        return None;
    };
    Some(std::fs::read(&path).expect("read SOR_ELF"))
}

/// The segment-insensitive key for a RAM address, as the oracle maps it.
fn norm(addr: u32) -> u32 {
    match addr >> 28 {
        0x0 | 0x2 | 0x3 | 0x8 | 0x9 | 0xa | 0xb => addr & 0x0fff_ffff,
        _ => addr,
    }
}

/// Deterministic xorshift.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        (self.next() >> 11) % n
    }
    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len() as u64) as usize]
    }
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next() as u8).collect()
    }
    /// A `short` argument as the caller's register might hold it: the low
    /// 16 bits are the value, the rest is noise.
    fn dirty(&mut self, v: i16) -> u64 {
        (self.next() << 16) | u64::from(v as u16)
    }
}

/// Everything outside guest RAM that a routine can change.
#[derive(Clone, Debug, PartialEq)]
struct Model {
    hw: Hardware,
    kernel: Kernel,
    sys: GsSys,
}

impl Model {
    fn new() -> Model {
        Model {
            hw: Hardware::new(),
            kernel: Kernel::new(0),
            sys: GsSys::new(),
        }
    }
}

/// The oracle's memory as the hardware model's DMA source.
struct OracleMem<'a>(&'a mut Memory);

impl GuestMem for OracleMem<'_> {
    fn read_u8(&mut self, addr: u32) -> u8 {
        self.0.read(addr, 1).map_or(0, |v| v as u8)
    }
    fn write_u8(&mut self, addr: u32, v: u8) {
        self.0
            .write(addr, 1, u128::from(v))
            .expect("model write to RAM");
    }
}

/// The port's memory: the pristine ELF image, the case's setup on top, and
/// the port's own writes on top of that.
struct Overlay<'a> {
    base: &'a Memory,
    setup: BTreeMap<u32, u8>,
    written: BTreeMap<u32, u8>,
}

impl GuestMem for Overlay<'_> {
    fn read_u8(&mut self, addr: u32) -> u8 {
        let k = norm(addr);
        if let Some(&b) = self.written.get(&k).or_else(|| self.setup.get(&k)) {
            return b;
        }
        self.base.read(addr, 1).map_or(0, |v| v as u8)
    }
    fn write_u8(&mut self, addr: u32, v: u8) {
        assert!(
            !Hardware::claims(addr),
            "the port wrote a hardware register through GuestMem: {addr:#x}"
        );
        self.written.insert(norm(addr), v);
    }
}

type Setup = Vec<(u32, Vec<u8>)>;

/// What one run of the original produced.
struct Original {
    v0: u64,
    /// RAM bytes stored outside the stack, final values.
    ram: BTreeMap<u32, u8>,
}

struct Rig {
    m: Machine,
    pristine: Memory,
}

impl Rig {
    fn new(elf: &[u8]) -> Rig {
        let mut m = Machine::from_elf_bytes(elf).expect("load ELF");
        m.mem.map_extra(0x1000_0000, 0x1_0000);
        m.mem.map_extra(0x1200_0000, 0x2000);
        let pristine = m.mem.clone();
        Rig { m, pristine }
    }

    /// Overwrites code words in both images (used only to shorten the
    /// original's 2^24-iteration timeouts; each use says so).
    fn patch(&mut self, addr: u32, word: u32) {
        self.m.mem.load_bytes(addr, &word.to_le_bytes()).unwrap();
        self.pristine.load_bytes(addr, &word.to_le_bytes()).unwrap();
    }

    fn word(&self, addr: u32) -> u32 {
        self.pristine.read_u32(addr).unwrap()
    }

    fn overlay(&self, setup: &Setup) -> Overlay<'_> {
        let mut layer = BTreeMap::new();
        for (addr, bytes) in setup {
            for (i, &b) in bytes.iter().enumerate() {
                layer.insert(norm(addr + i as u32), b);
            }
        }
        Overlay {
            base: &self.pristine,
            setup: layer,
            written: BTreeMap::new(),
        }
    }

    fn restore(&mut self, addr: u32, len: u32) {
        let bytes = self.pristine.read_bytes(addr, len).unwrap();
        self.m.mem.load_bytes(addr, &bytes).unwrap();
    }

    /// Runs the original routine at `entry` against `model`.
    fn run(&mut self, model: &mut Model, setup: &Setup, entry: u32, args: &[u64]) -> Original {
        for (addr, bytes) in setup {
            self.m.mem.load_bytes(*addr, bytes).unwrap();
        }
        let m = &mut self.m;
        m.cpu = Default::default();
        for (i, &v) in args.iter().enumerate() {
            m.cpu.set(4 + i, v);
        }
        m.cpu.set(28, m.gp as i32 as i64 as u64);
        m.cpu.set(29, u64::from(STACK_TOP));
        m.cpu.set(31, RETURN_SENTINEL as i32 as i64 as u64);
        m.cpu.jump_to(entry);
        m.cpu.steps = 0;
        m.mem.log = Some(Vec::new());

        let mut seen = 0usize;
        let mut rom_pos = 0usize;
        let mut vsync_flag: Option<(u32, u32)> = None;
        let mut vblank_done = false;
        loop {
            let pc = m.cpu.pc;
            if pc == RETURN_SENTINEL {
                break;
            }
            assert!(
                m.cpu.steps < MAX_STEPS,
                "step limit in {entry:#x} at {pc:#x}"
            );
            let regs: [u32; 4] = std::array::from_fn(|i| m.cpu.r32(4 + i));
            let a = |i: usize| regs[i];
            // Routines outside the port's scope.
            let stub = match pc {
                PRINTF => Some(0i64),
                SCE_OPEN => {
                    rom_pos = 0;
                    Some(if model.sys.romver.is_some() { 3 } else { -1 })
                }
                SCE_READ => {
                    let rom = model.sys.romver.as_deref().unwrap_or(&[]);
                    let (buf, want) = (a(1), a(2) as usize);
                    let n = want.min(rom.len() - rom_pos);
                    let chunk = rom[rom_pos..rom_pos + n].to_vec();
                    m.mem.load_bytes(buf, &chunk).unwrap();
                    rom_pos += n;
                    Some(n as i64)
                }
                SCE_CLOSE => Some(0),
                _ => None,
            };
            if let Some(v) = stub {
                m.cpu.set(2, v as u64);
                let ra = m.cpu.r32(31);
                m.cpu.jump_to(ra);
                m.cpu.steps += 1;
                continue;
            }
            // The original starts polling for the VBlank interrupt: let
            // the VBlank happen. The thread "waited" for it, the hardware
            // flips the field, the kernel's handler sets the library's
            // flag and latches CSR when SetVSyncFlag asked for that.
            if VBLANK_POLL.contains(&pc) && !vblank_done {
                vblank_done = true;
                model.sys.wait_vblank(&mut model.kernel);
                model.hw.vblank();
                model.kernel.vblank();
                let pending = model.hw.reg(I_STAT) | 4;
                model.hw.regs.insert(I_STAT, pending);
                if let Some((flag, csr)) = vsync_flag {
                    let v = model.hw.read(GS_CSR);
                    m.mem.load_bytes(flag, &1u32.to_le_bytes()).unwrap();
                    m.mem.load_bytes(csr, &v.to_le_bytes()).unwrap();
                }
            }
            // A load from a hardware register reads the model.
            let w = m.mem.read_u32(pc).expect("code");
            if matches!(w >> 26, 30 | 32..=39 | 55) {
                let ea = m
                    .cpu
                    .r32(((w >> 21) & 31) as usize)
                    .wrapping_add(w as u16 as i16 as u32);
                if Hardware::claims(ea) {
                    let v = model.hw.read(ea & !7);
                    m.mem.load_bytes(ea & !7, &v.to_le_bytes()).unwrap();
                }
            }
            // The interpreter has no unaligned doubleword loads / stores
            // (ldl, ldr, sdl, sdr: sceDmaPutEnv copies its struct with
            // them), so the harness executes those four itself.
            if matches!(w >> 26, 26 | 27 | 44 | 45) {
                let ea = m
                    .cpu
                    .r32(((w >> 21) & 31) as usize)
                    .wrapping_add(w as u16 as i16 as u32);
                let rt = ((w >> 16) & 31) as usize;
                let sh = (ea & 7) * 8;
                let old = m.mem.read(ea & !7, 8).expect("unaligned access in RAM") as u64;
                let reg = m.cpu.r(rt);
                match w >> 26 {
                    26 => m
                        .cpu
                        .set(rt, (old << (56 - sh)) | (reg & !(u64::MAX << (56 - sh)))),
                    27 => m.cpu.set(rt, (old >> sh) | (reg & !(u64::MAX >> sh))),
                    44 => {
                        let v = (reg >> (56 - sh)) | (old & !(u64::MAX >> (56 - sh)));
                        m.mem.write(ea & !7, 8, u128::from(v)).unwrap();
                    }
                    _ => {
                        let v = (reg << sh) | (old & !(u64::MAX << sh));
                        m.mem.write(ea & !7, 8, u128::from(v)).unwrap();
                    }
                }
                m.cpu.jump_to(pc.wrapping_add(4));
                m.cpu.steps += 1;
                continue;
            }
            match m.cpu.step(&mut m.mem) {
                Ok(()) => {}
                Err(Trap::Syscall { pc: at, number }) => {
                    let (a0, a1, a2) = (a(0), a(1), a(2));
                    let v0: i64 = match number {
                        2 => {
                            model.sys.set_gs_crt(a0, a1, a2);
                            0
                        }
                        16 => i64::from(model.sys.add_intc_handler(a0, a1, a2 as i32)),
                        17 => i64::from(model.sys.remove_intc_handler(a0, a1 as i32)),
                        20 => i64::from(model.sys.enable_intc(&mut model.kernel, a0)),
                        21 => i64::from(model.sys.disable_intc(&mut model.kernel, a0)),
                        113 => model.sys.gs_put_imr(m.cpu.r(4)) as i64,
                        115 => {
                            vsync_flag = Some((a0, a1));
                            0
                        }
                        128 => {
                            let off = model.sys.gs_dxdy_offset(a0 as i32);
                            for (i, v) in off.into_iter().enumerate() {
                                let p = m.cpu.r32(5 + i);
                                m.mem.write_u32(p, v as u32).unwrap();
                            }
                            0
                        }
                        n => panic!("unexpected syscall {n} at {at:#x} in {entry:#x}"),
                    };
                    m.cpu.set(2, v0 as u64);
                    m.cpu.jump_to(at.wrapping_add(4));
                    m.cpu.steps += 1;
                }
                Err(t) => panic!("trap in {entry:#x}: {t:x?}"),
            }
            // Stores to hardware registers go to the model.
            let log = m.mem.log.as_ref().expect("log on");
            let new: Vec<_> = log[seen..].to_vec();
            seen = log.len();
            for wr in new {
                if !Hardware::claims(wr.addr) {
                    continue;
                }
                let mut mem = OracleMem(&mut m.mem);
                match wr.size {
                    16 => {
                        model.hw.write(&mut mem, wr.addr, wr.value as u64);
                        model
                            .hw
                            .write(&mut mem, wr.addr + 8, (wr.value >> 64) as u64);
                    }
                    8 => model.hw.write(&mut mem, wr.addr, wr.value as u64),
                    4 => model
                        .hw
                        .write(&mut mem, wr.addr, u64::from(wr.value as u32)),
                    n => panic!("{n}-byte store to register {:#x}", wr.addr),
                }
            }
        }

        let log = m.mem.log.take().unwrap_or_default();
        let v0 = m.cpu.r(2);
        let mut ram = BTreeMap::new();
        for wr in &log {
            if is_stack(wr.addr) || Hardware::claims(wr.addr) {
                continue;
            }
            for i in 0..u32::from(wr.size) {
                let b = m.mem.read(wr.addr + i, 1).unwrap() as u8;
                ram.insert(norm(wr.addr + i), b);
            }
        }
        // Put the image back for the next case (stack included: one
        // routine reads stack bytes it never wrote).
        for wr in &log {
            if !Hardware::claims(wr.addr) {
                self.restore(wr.addr, u32::from(wr.size));
            }
        }
        for (addr, bytes) in setup {
            self.restore(*addr, bytes.len() as u32);
        }
        self.restore(STACK_TOP - 0x1000, 0x1000);
        Original { v0, ram }
    }

    /// Runs the original and the port from the same start and compares
    /// everything. `port` returns the routine's result, `None` for `void`.
    fn compare(
        &mut self,
        what: &str,
        start: &Model,
        setup: &Setup,
        entry: u32,
        args: &[u64],
        port: impl FnOnce(&mut Overlay<'_>, &mut Model) -> Option<u32>,
    ) {
        let mut orig_model = start.clone();
        let orig = self.run(&mut orig_model, setup, entry, args);
        let mut port_model = start.clone();
        let mut mem = self.overlay(setup);
        let ret = port(&mut mem, &mut port_model);
        if entry == SYNC_V {
            // The port returned at the point where the thread blocks; the
            // VBlank it waits for happens now. The original acknowledged
            // the interrupt once more after waking, which the port drops.
            port_model.hw.vblank();
            port_model.kernel.vblank();
            assert_eq!(orig_model.hw.log.pop(), Some((I_STAT, 4)), "{what}");
        }
        if let Some(r) = ret {
            assert_eq!(orig.v0 as u32, r, "{what}: return value");
        }
        if orig.ram != mem.written {
            let diff: Vec<String> = orig
                .ram
                .keys()
                .chain(mem.written.keys())
                .filter(|k| orig.ram.get(k) != mem.written.get(k))
                .take(24)
                .map(|k| format!("{k:#x}: {:x?} / {:x?}", orig.ram.get(k), mem.written.get(k)))
                .collect();
            panic!(
                "{what}: RAM differs (original / port):\n{}",
                diff.join("\n")
            );
        }
        assert_eq!(
            orig_model.hw.log, port_model.hw.log,
            "{what}: hardware writes"
        );
        assert_eq!(
            orig_model.sys.log, port_model.sys.log,
            "{what}: kernel calls"
        );
        assert_eq!(orig_model, port_model, "{what}: final model state");
    }
}

fn state_setup(
    inter: i16,
    omode: i16,
    ff: i16,
    version: u16,
    callback: u32,
    id: u32,
) -> (u32, Vec<u8>) {
    let mut b = Vec::new();
    b.extend_from_slice(&inter.to_le_bytes());
    b.extend_from_slice(&omode.to_le_bytes());
    b.extend_from_slice(&ff.to_le_bytes());
    b.extend_from_slice(&version.to_le_bytes());
    b.extend_from_slice(&callback.to_le_bytes());
    b.extend_from_slice(&id.to_le_bytes());
    (GS_STATE, b)
}

const ROMS: [Option<&[u8]>; 7] = [
    Some(libgraph::DEFAULT_ROMVER),
    Some(b"0100JC20000117\n"),
    Some(b"0120EC20010608\n"),
    Some(b"0120EC20010609\n"),
    Some(b"0220HD20060905"),
    Some(b"0110AC 0010301\n"),
    None,
];

fn random_state(rng: &mut Rng) -> (u32, Vec<u8>) {
    let inter = rng.pick(&[0i16, 1, 1, 1, 2, -1, 0x101]);
    let omode = rng.pick(&[2i16, 2, 3, 3, 3, 0x50, 0, 1, 0x1a, 0x51, -1, 0x102]);
    let ff = rng.pick(&[0i16, 1, 1, 2, -1, 0x100]);
    state_setup(
        inter,
        omode,
        ff,
        rng.next() as u16,
        rng.next() as u32,
        rng.next() as u32,
    )
}

fn random_sys(rng: &mut Rng) -> GsSys {
    let mut sys = GsSys::new();
    sys.romver = rng.pick(&ROMS).map(<[u8]>::to_vec);
    if rng.below(2) == 0 {
        sys.dxdy = [
            rng.below(64) as i32 - 32,
            rng.below(64) as i32 - 32,
            rng.next() as i32,
            rng.next() as i32,
        ];
    }
    sys
}

/// `sceGsSetDefDBuff` / `sceGsSetDefDBuffDc` arguments: mostly plausible
/// sizes, some arbitrary shorts. `w == 0` is left out: the original
/// executes a `break` (divide check) for it in the TV modes.
fn dbuff_args(rng: &mut Rng) -> [i16; 6] {
    let mut w = match rng.below(8) {
        0 => rng.next() as i16,
        1 => rng.below(64) as i16 + 1,
        _ => rng.pick(&[256i16, 320, 384, 512, 640, 704, 720, 1024, 1280, 1920]),
    };
    if w == 0 {
        w = 1;
    }
    let h = match rng.below(8) {
        0 => rng.next() as i16,
        1 => rng.below(64) as i16,
        _ => rng.pick(&[224i16, 240, 256, 448, 480, 512, 576, 720, 1080]),
    };
    let psm = match rng.below(4) {
        0 => rng.next() as i16,
        _ => rng.pick(&[0i16, 1, 2, 10, 0x13, 0x30, 0x31, 0x32, 0x3a]),
    };
    let ztest = match rng.below(4) {
        0 => rng.next() as i16,
        _ => rng.below(4) as i16,
    };
    let zpsm = match rng.below(4) {
        0 => rng.next() as i16,
        _ => rng.pick(&[0i16, 0x30, 0x31, 0x32, 0x3a, 49]),
    };
    let clear = rng.pick(&[0i16, 1, 1, 2, -1, 0x100]);
    [psm, w, h, ztest, zpsm, clear]
}

fn dbuff_cases(dc: bool) {
    let Some(elf) = elf_bytes() else { return };
    let mut rig = Rig::new(&elf);
    let mut rng = Rng(if dc {
        0x9e37_79b9_7f4a_7c15
    } else {
        0x2545_f491_4f6c_dd1d
    });
    let entry = if dc { SET_DEF_DBUFF_DC } else { SET_DEF_DBUFF };
    let size = if dc { 0x330 } else { 0x210 };
    let mut n = 0;
    let mut one = |rig: &mut Rig,
                   rng: &mut Rng,
                   state: Option<(u32, Vec<u8>)>,
                   sys: GsSys,
                   a: [i16; 6],
                   db: u32| {
        // The buffer starts as noise: the builders OR into some fields.
        let mut setup: Setup = vec![(db, rng.bytes(size + 32))];
        setup.extend(state);
        let mut start = Model::new();
        start.sys = sys;
        let args: Vec<u64> = std::iter::once(u64::from(db))
            .chain(a.iter().map(|&v| rng.dirty(v)))
            .collect();
        let what = format!("{entry:#x}(db={db:#x}, {a:?}) setup {:x?}", &setup[1..]);
        rig.compare(&what, &start, &setup, entry, &args, |mem, md| {
            let Model { hw, sys, .. } = md;
            let [psm, w, h, ztest, zpsm, clear] = a;
            if dc {
                sce_gs_set_def_dbuff_dc(mem, hw, sys, db, psm, w, h, ztest, zpsm, clear);
            } else {
                sce_gs_set_def_dbuff(mem, hw, sys, db, psm, w, h, ztest, zpsm, clear);
            }
            None
        });
        n += 1;
    };
    // The game's call (c_vram init), on the ELF's own initial state block
    // and on every mode the game can have set with sceGsResetGraph.
    let game = [0i16, 512, 224, 2, 49, 1];
    one(&mut rig, &mut rng, None, GsSys::new(), game, SCRATCH_BASE);
    for inter in [0i16, 1] {
        for omode in [2i16, 3, 0x50] {
            for ff in [0i16, 1] {
                for rom in ROMS {
                    let mut sys = GsSys::new();
                    sys.romver = rom.map(<[u8]>::to_vec);
                    sys.dxdy = [5, -7, 1, 2];
                    let st = state_setup(inter, omode, ff, 0x1b, 0, 0);
                    one(&mut rig, &mut rng, Some(st), sys, game, SCRATCH_BASE);
                }
            }
        }
    }
    for _ in 0..3000 {
        let st = random_state(&mut rng);
        let sys = random_sys(&mut rng);
        let a = dbuff_args(&mut rng);
        let db = SCRATCH_BASE + (rng.below(0x1000) as u32) * 8;
        one(&mut rig, &mut rng, Some(st), sys, a, db);
    }
    eprintln!("{entry:#x}: {n} cases identical");
}

#[test]
fn set_def_dbuff_matches_original() {
    dbuff_cases(false);
}

#[test]
fn set_def_dbuff_dc_matches_original() {
    dbuff_cases(true);
}

fn random_hw(rng: &mut Rng) -> Hardware {
    let mut hw = Hardware::new();
    hw.regs.insert(GS_CSR, rng.next() & 0xffff_ffff);
    hw.regs.insert(libdma::D_CTRL, rng.next() & 0xffff_ffff);
    hw.regs.insert(D_STAT, rng.next() & 0xffff_ffff);
    hw.regs
        .insert(libdma::D_ENABLER, rng.pick(&[0x1201u64, 0x1_1201]));
    for ch in Channel::ALL {
        for off in [CHCR, MADR, QWC, TADR] {
            if rng.below(2) == 0 {
                // Never chain mode with STR: a start is always the
                // routine's own.
                hw.regs.insert(ch.base() + off, rng.next() & 0xffff_fef3);
            }
        }
    }
    hw
}

#[test]
fn reset_graph_matches_original() {
    let Some(elf) = elf_bytes() else { return };
    let mut rig = Rig::new(&elf);
    let mut rng = Rng(0x1234_5678_9abc_def1);
    let mut n = 0;
    let mut cases: Vec<[i16; 4]> = vec![[0, 1, 3, 1], [0, 1, 2, 1]];
    for mode in [0i16, 1, 5, 2, 3, 4, 6, -1] {
        for inter in [0i16, 1, 3] {
            for ff in [0i16, 1, 2] {
                cases.push([mode, inter, rng.pick(&[2i16, 3, 0x50, 0x1a2]), ff]);
            }
        }
    }
    for _ in 0..600 {
        cases.push([
            rng.pick(&[0i16, 0, 1, 5, 5, 7]),
            rng.next() as i16,
            rng.next() as i16,
            rng.next() as i16,
        ]);
    }
    for a in cases {
        for with_callback in [false, true] {
            let mut start = Model::new();
            start.hw = random_hw(&mut rng);
            start.sys.gs_put_imr(rng.next());
            start.kernel.enable_intc(2);
            let mut setup: Setup = Vec::new();
            match rng.below(3) {
                // The ELF's own initial state block.
                0 if !with_callback => {}
                _ => {
                    let (cb, id) = if with_callback {
                        let f = 0x1e_8f50;
                        start.sys.add_intc_handler(2, 0x10_0000, -1);
                        let id = start.sys.add_intc_handler(2, f, -1);
                        // Sometimes the block names a handler that is gone.
                        (f, if rng.below(4) == 0 { 77 } else { id as u32 })
                    } else {
                        (0, rng.next() as u32)
                    };
                    let mut st = random_state(&mut rng);
                    st.1[8..12].copy_from_slice(&cb.to_le_bytes());
                    st.1[12..16].copy_from_slice(&id.to_le_bytes());
                    setup.push(st);
                }
            }
            start.sys.take_log();
            let args: Vec<u64> = a.iter().map(|&v| rng.dirty(v)).collect();
            let what = format!("sceGsResetGraph{a:?} setup {setup:x?}");
            rig.compare(&what, &start, &setup, RESET_GRAPH, &args, |mem, md| {
                let Model { hw, kernel, sys } = md;
                sce_gs_reset_graph(mem, hw, kernel, sys, a[0], a[1], a[2], a[3]);
                None
            });
            n += 1;
        }
    }
    eprintln!("sceGsResetGraph: {n} cases identical");
}

#[test]
fn reset_path_and_vif0_reset_match_original() {
    let Some(elf) = elf_bytes() else { return };
    let mut rig = Rig::new(&elf);
    let mut rng = Rng(77);
    for i in 0..20 {
        let mut start = Model::new();
        if i > 0 {
            start.hw = random_hw(&mut rng);
        }
        rig.compare(
            "sceGsResetPath",
            &start,
            &Vec::new(),
            RESET_PATH,
            &[],
            |mem, md| {
                sce_gs_reset_path(mem, &mut md.hw);
                None
            },
        );
        rig.compare(
            "libdev VIF0 reset",
            &start,
            &Vec::new(),
            VIF0_RESET,
            &[],
            |mem, md| {
                sce_dev_vif0_reset(mem, &mut md.hw);
                None
            },
        );
    }
    // The packets really are the ELF's data.
    let mut m = Model::new();
    let mut mem = rig.overlay(&Vec::new());
    sce_gs_reset_path(&mut mem, &mut m.hw);
    let fifo: Vec<u64> =
        m.hw.log
            .iter()
            .filter(|w| w.0 & !8 == libgraph::VIF1_FIFO)
            .map(|w| w.1)
            .collect();
    let want: Vec<u64> = (0..4)
        .map(|i| {
            u64::from(rig.word(libgraph::VIF1_INIT + i * 8))
                | (u64::from(rig.word(libgraph::VIF1_INIT + i * 8 + 4)) << 32)
        })
        .collect();
    assert_eq!(fifo, want);
    assert_eq!(rig.word(libdev::VIF0_INIT), 0x0100_0404);
    eprintln!("sceGsResetPath, VIF0 reset: 20 cases each identical");
}

/// Pointers a transfer can be given: main RAM, its uncached mirror, kernel
/// segment, scratchpad.
fn random_ptr(rng: &mut Rng) -> u32 {
    let off = (rng.below(0x800) as u32) * 16;
    match rng.below(6) {
        0 => 0x2000_0000 | (SCRATCH_BASE + off),
        1 => 0x8000_0000 | (SCRATCH_BASE + off),
        2 => 0x7000_0000 + (off & 0x1ff0),
        3 => 0x3000_0000 | (SCRATCH_BASE + off),
        _ => SCRATCH_BASE + off,
    }
}

#[test]
fn gif_transfers_match_original() {
    let Some(elf) = elf_bytes() else { return };
    let mut rig = Rig::new(&elf);
    let mut rng = Rng(0xfeed_beef_cafe_f00d);
    // sceGsPutDrawEnv: the game sends the two tags sceGsSetDefDBuff built.
    let mut n = 0;
    for i in 0..600 {
        let tag = random_ptr(&mut rng);
        let nloop: u64 = match i {
            0 => 14,
            1 => 0x7fff,
            _ => rng.below(40),
        };
        let mut bytes = rng.bytes(16 * (nloop as usize + 1).min(64));
        let lo = (rng.next() & !0x7fff) | nloop;
        bytes[..8].copy_from_slice(&lo.to_le_bytes());
        let setup: Setup = vec![(tag, bytes)];
        let mut start = Model::new();
        start.hw = random_hw(&mut rng);
        rig.compare(
            &format!("sceGsPutDrawEnv({tag:#x}) nloop {nloop}"),
            &start,
            &setup,
            PUT_DRAW_ENV,
            &[u64::from(tag)],
            |mem, md| Some(sce_gs_put_draw_env(mem, &mut md.hw, tag) as u32),
        );
        n += 1;
    }
    eprintln!("sceGsPutDrawEnv: {n} cases identical");
    // sceGsExecLoadImage: the game passes its sceGsLoadImage at 0x4be200
    // (c_vram) or 0x5688d0 (c_eff_anim) and a texture pointer.
    let mut n = 0;
    for i in 0..600 {
        let lp = match i % 4 {
            0 => 0x004b_e200,
            1 => 0x0056_88d0,
            _ => random_ptr(&mut rng),
        };
        let src = random_ptr(&mut rng);
        let nloop = if i == 5 { 0x7fff } else { rng.below(48) };
        let mut head = rng.bytes(96);
        let lo = (rng.next() & !0x7fff) | nloop;
        head[80..88].copy_from_slice(&lo.to_le_bytes());
        let mut setup: Setup = vec![(src, rng.bytes(16 * (nloop as usize).min(64)))];
        setup.push((lp, head));
        let mut start = Model::new();
        start.hw = random_hw(&mut rng);
        rig.compare(
            &format!("sceGsExecLoadImage({lp:#x}, {src:#x}) nloop {nloop}"),
            &start,
            &setup,
            EXEC_LOAD_IMAGE,
            &[u64::from(lp), u64::from(src)],
            |mem, md| Some(sce_gs_exec_load_image(mem, &mut md.hw, lp, src) as u32),
        );
        n += 1;
    }
    eprintln!("sceGsExecLoadImage: {n} cases identical");
}

#[test]
fn sync_path_matches_original() {
    let Some(elf) = elf_bytes() else { return };
    let mut rig = Rig::new(&elf);
    let mut rng = Rng(0x0bad_cafe_1234_4321);
    let mut n = 0;
    for i in 0..600 {
        let mut start = Model::new();
        start.hw = random_hw(&mut rng);
        // Mode 0 (wait) only with idle status here; busy status with the
        // shortened timeout below.
        let mode = if i % 2 == 0 {
            0
        } else {
            rng.pick(&[1i32, 2, -1, 0x100])
        };
        let (vif, gif) = if mode == 0 {
            (rng.next() as u32 & !0x1f00_0003, rng.next() as u32 & !0xc00)
        } else {
            (
                rng.next() as u32 & rng.pick(&[!0u32, !0x1f00_0003]),
                rng.next() as u32 & rng.pick(&[!0u32, !0xc00]),
            )
        };
        start.hw.regs.insert(libgraph::VIF1_STAT, u64::from(vif));
        start.hw.regs.insert(libgraph::GIF_STAT, u64::from(gif));
        let timeout = rng.next() as u16;
        rig.compare(
            &format!("sceGsSyncPath({mode}, {timeout}) vif {vif:#x} gif {gif:#x}"),
            &start,
            &Vec::new(),
            SYNC_PATH,
            &[mode as u32 as u64, u64::from(timeout)],
            |mem, md| Some(sce_gs_sync_path(mem, &mut md.hw, mode, timeout) as u32),
        );
        n += 1;
    }
    // The timeout result. The original counts to 2^24 before giving up;
    // the limits (`lui rX,0x100` at these addresses) are patched to 0 so
    // it gives up after one more look, then runs its own failure path.
    for at in [0x1011f0u32, 0x101234, 0x101280, 0x1012b8, 0x1012f4] {
        let w = rig.word(at);
        assert_eq!(w & 0xffe0_ffff, 0x3c00_0100, "lui rX,0x100 at {at:#x}");
        rig.patch(at, w & 0xffff_0000);
    }
    for _ in 0..200 {
        let mut start = Model::new();
        start.hw = random_hw(&mut rng);
        let vif = rng.next() as u32 & rng.pick(&[!0u32, !0x1f00_0003]);
        let gif = rng.next() as u32 & rng.pick(&[!0u32, !0xc00]);
        start.hw.regs.insert(libgraph::VIF1_STAT, u64::from(vif));
        start.hw.regs.insert(libgraph::GIF_STAT, u64::from(gif));
        rig.compare(
            &format!("sceGsSyncPath(0, 0) vif {vif:#x} gif {gif:#x} (short timeout)"),
            &start,
            &Vec::new(),
            SYNC_PATH,
            &[0, 0],
            |mem, md| Some(sce_gs_sync_path(mem, &mut md.hw, 0, 0) as u32),
        );
        n += 1;
    }
    eprintln!("sceGsSyncPath: {n} cases identical");
}

#[test]
fn sync_v_matches_original() {
    let Some(elf) = elf_bytes() else { return };
    let mut rig = Rig::new(&elf);
    let mut rng = Rng(0x5eed_5eed_5eed_5eed);
    let mut n = 0;
    for i in 0..400 {
        let mut start = Model::new();
        start.hw = random_hw(&mut rng);
        let mut setup: Setup = Vec::new();
        if i >= 4 {
            let mut st = random_state(&mut rng);
            let cb: u32 = if rng.below(2) == 0 { 0 } else { 0x1e_8f50 };
            st.1[8..12].copy_from_slice(&cb.to_le_bytes());
            setup.push(st);
        }
        let mode = if i < 8 { 0 } else { rng.next() as i32 };
        rig.compare(
            &format!(
                "sceGsSyncV({mode}) setup {setup:x?} csr {:#x}",
                start.hw.reg(GS_CSR)
            ),
            &start,
            &setup,
            SYNC_V,
            &[mode as u32 as u64],
            |mem, md| {
                let Model { hw, kernel, sys } = md;
                Some(sce_gs_sync_v(mem, hw, kernel, sys, mode) as u32)
            },
        );
        n += 1;
    }
    eprintln!("sceGsSyncV: {n} cases identical");
}

#[test]
fn sync_v_callback_matches_original() {
    let Some(elf) = elf_bytes() else { return };
    let mut rig = Rig::new(&elf);
    let mut rng = Rng(0x0123_4567_89ab_cdef);
    let mut n = 0;
    for i in 0..600 {
        let mut start = Model::new();
        let mut setup: Setup = Vec::new();
        let func: u32 = match i % 4 {
            0 => 0,
            1 => 0x1e_8f50, // the game's vsync_callback
            _ => rng.next() as u32,
        };
        if i >= 4 {
            let mut st = random_state(&mut rng);
            let (cb, id) = match rng.below(3) {
                0 => (0, rng.next() as u32),
                1 => {
                    start.sys.add_intc_handler(2, 0x20_0000, -1);
                    let id = start.sys.add_intc_handler(2, 0x1e_8f50, -1);
                    start.kernel.enable_intc(2);
                    (0x1e_8f50u32, id as u32)
                }
                _ => (rng.next() as u32 | 1, rng.next() as u32),
            };
            st.1[8..12].copy_from_slice(&cb.to_le_bytes());
            st.1[12..16].copy_from_slice(&id.to_le_bytes());
            setup.push(st);
        }
        start.sys.take_log();
        rig.compare(
            &format!("sceGsSyncVCallback({func:#x}) setup {setup:x?}"),
            &start,
            &setup,
            SYNC_V_CALLBACK,
            &[u64::from(func)],
            |mem, md| {
                let Model { hw, kernel, sys } = md;
                Some(sce_gs_sync_v_callback(mem, hw, kernel, sys, func))
            },
        );
        n += 1;
    }
    eprintln!("sceGsSyncVCallback: {n} cases identical");
}

#[test]
fn dma_reset_and_put_env_match_original() {
    let Some(elf) = elf_bytes() else { return };
    let mut rig = Rig::new(&elf);
    let mut rng = Rng(0xdead_beef_0bad_f00d);
    let mut n = 0;
    for i in 0..400 {
        let mut start = Model::new();
        if i > 0 {
            start.hw = random_hw(&mut rng);
        }
        // The game calls sceDmaReset(1).
        let mode = if i < 100 {
            1
        } else {
            rng.pick(&[0i32, 1, 2, -1, 0x101])
        };
        rig.compare(
            &format!("sceDmaReset({mode})"),
            &start,
            &Vec::new(),
            DMA_RESET,
            &[mode as u32 as u64],
            |mem, md| Some(sce_dma_reset(mem, &mut md.hw, mode) as u32),
        );
        n += 1;
    }
    eprintln!("sceDmaReset: {n} cases identical");
    let mut n = 0;
    for _ in 0..1500 {
        let mut start = Model::new();
        start.hw = random_hw(&mut rng);
        let mut env = rng.bytes(libdma::ENV_SIZE);
        for (i, limit) in [10u64, 10, 10, 7].into_iter().enumerate() {
            // Mostly in range, sometimes just out, sometimes anything.
            env[i] = match rng.below(12) {
                0 => limit as u8,
                1 => rng.next() as u8,
                _ => rng.below(limit) as u8,
            };
        }
        let at = SCRATCH_BASE + rng.below(64) as u32 * 4;
        rig.compare(
            &format!("sceDmaPutEnv {env:x?}"),
            &start,
            &vec![(at, env)],
            DMA_PUT_ENV,
            &[u64::from(at)],
            |mem, md| Some(sce_dma_put_env(mem, &mut md.hw, at) as u32),
        );
        n += 1;
    }
    eprintln!("sceDmaPutEnv: {n} cases identical");
}

#[test]
fn dma_send_and_sync_match_original() {
    let Some(elf) = elf_bytes() else { return };
    let mut rig = Rig::new(&elf);
    let mut rng = Rng(0x1357_9bdf_0246_8ace);
    let fake = SCRATCH_BASE + 0x10_0000;
    let mut counts = [0usize; 3];
    let round = |rig: &mut Rig, rng: &mut Rng, busy_fake: bool, counts: &mut [usize; 3]| {
        let mut start = Model::new();
        start.hw = random_hw(rng);
        // A sceDmaChan is a register block; also try one that is RAM.
        let in_ram = busy_fake || rng.below(5) == 0;
        let d = if in_ram {
            fake
        } else {
            rng.pick(&Channel::ALL).base()
        };
        let mut setup: Setup = Vec::new();
        if in_ram {
            let mut regs = rng.bytes(0x90);
            let chcr = (rng.next() as u32 & !0x100) | if busy_fake { 0x100 } else { 0 };
            regs[..4].copy_from_slice(&chcr.to_le_bytes());
            if rng.below(4) == 0 {
                regs[0x10..0x14].copy_from_slice(&u32::MAX.to_le_bytes());
            }
            setup.push((fake, regs));
        } else if rng.below(6) == 0 {
            start.hw.regs.insert(d + MADR, 0xffff_ffff);
        }
        let addr = random_ptr(rng);
        let qwc = rng.below(24) as i32;
        setup.push((addr, rng.bytes(16 * qwc as usize)));
        for (k, entry) in [DMA_SEND_N, DMA_SEND_I].into_iter().enumerate() {
            rig.compare(
                &format!("sceDmaSend{}({d:#x}, {addr:#x}, {qwc})", ["N", "I"][k]),
                &start,
                &setup,
                entry,
                &[u64::from(d), u64::from(addr), qwc as u64],
                |mem, md| {
                    if k == 0 {
                        sce_dma_send_n(mem, &mut md.hw, d, addr, qwc);
                    } else {
                        sce_dma_send_i(mem, &mut md.hw, d, addr, qwc);
                    }
                    None
                },
            );
            counts[k] += 1;
        }
        let mode = rng.pick(&[0i32, 1, 1, 2, -1]);
        let timeout = rng.next() as i32;
        rig.compare(
            &format!("sceDmaSync({d:#x}, {mode}, {timeout})"),
            &start,
            &setup,
            DMA_SYNC,
            &[u64::from(d), mode as u32 as u64, timeout as u32 as u64],
            |mem, md| Some(sce_dma_sync(mem, &mut md.hw, d, mode, timeout) as u32),
        );
        counts[2] += 1;
    };
    for _ in 0..800 {
        round(&mut rig, &mut rng, false, &mut counts);
    }
    // A channel that stays busy (only possible for a RAM-backed block):
    // the original spins 2^24 times, prints and force-stops it. The count
    // (`lui s1,0x100` at 0x101dbc) is patched to 0 to get there at once.
    let w = rig.word(0x101dbc);
    assert_eq!(w, 0x3c11_0100, "lui s1,0x100");
    rig.patch(0x101dbc, w & 0xffff_0000);
    for _ in 0..200 {
        round(&mut rig, &mut rng, true, &mut counts);
    }
    eprintln!(
        "sceDmaSendN: {} cases, sceDmaSendI: {} cases, sceDmaSync: {} cases identical",
        counts[0], counts[1], counts[2]
    );
}
