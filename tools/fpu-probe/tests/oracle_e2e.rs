//! End-to-end self-test without an emulator: run the generated probe ELF on
//! the `ee-oracle` R5900 interpreter, collect what it prints to the SIO port,
//! import that text, and compare with the model.
//!
//! The oracle computes with the same `sor-ps2` model, so every word must
//! match. A mismatch means the assembler, the program, the print routine or
//! the importer is wrong (or the oracle disagrees with the model).

use ee_oracle::{Cpu, Elf, Memory};
use fpu_probe::cases::Set;
use fpu_probe::{import_capture, program, vectors};

const SIO_TX: u32 = 0x1000_F180;

fn run_probe(set: Set) -> String {
    let p = program::build(set);
    let elf = Elf::parse(&p.elf).expect("probe ELF parses");
    let mut mem = Memory::new();
    for seg in &elf.segments {
        mem.load_bytes(seg.vaddr, &seg.file_bytes).unwrap();
    }
    // SIO registers: reads return 0 (TX FIFO never busy); writes are logged.
    mem.map_extra(0x1000_F000, 0x1000);
    mem.log = Some(Vec::new());
    let mut cpu = Cpu::default();
    cpu.jump_to(elf.entry);
    let mut text = Vec::new();
    for _ in 0..50_000_000u64 {
        if let Err(t) = cpu.step(&mut mem) {
            panic!("probe trapped: {t:?}");
        }
        let log = mem.log.as_mut().unwrap();
        for w in log.drain(..) {
            if w.addr == SIO_TX {
                assert_eq!(w.size, 1);
                text.push(w.value as u8);
            }
        }
        if text.ends_with(b"SORFP-END\n") {
            return String::from_utf8(text).unwrap();
        }
    }
    panic!("probe did not finish; printed {} bytes", text.len());
}

#[test]
fn probe_runs_on_oracle_and_round_trips() {
    let text = run_probe(Set::Oracle);
    // Dress it up like a PCSX2 emulog.txt: timestamps, CRLF, other output.
    let text: String = text
        .lines()
        .enumerate()
        .map(|(i, l)| format!("[{:>10.4}] {l}\r\n", i as f64 * 0.001))
        .collect::<String>()
        + "[   99.0000] (other emulator output)\r\n";
    let vf = import_capture(&text, "ee-oracle self-test").expect("capture imports");
    let (rep, bad) = vectors::report(&vf, 10);
    assert_eq!(bad, 0, "oracle run disagrees with the model:\n{rep}");
}
