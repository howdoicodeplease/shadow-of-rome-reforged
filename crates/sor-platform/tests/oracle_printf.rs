//! `sprintf` against the original newlib routine in the retail ELF.
//!
//! `SOR_ELF=/path/to/SLES_529.50 cargo test -p sor-platform --test oracle_printf`
//! Without `SOR_ELF` the test prints a note and passes.

use ee_oracle::{Args, Machine, Stub};
use sor_platform::mem::{read_cstr, write_cstr, GuestMem, PagedMem};
use sor_platform::printf;

const SPRINTF: u32 = 0x127190;
const BUF: u32 = 0x0100_0000;
const FMT: u32 = 0x0100_1000;
const STR: u32 = 0x0100_2000;

fn machine() -> Option<Machine> {
    let Some(elf) = std::env::var_os("SOR_ELF") else {
        eprintln!("SOR_ELF not set: skipping");
        return None;
    };
    let mut m = Machine::from_elf_bytes(&std::fs::read(elf).unwrap()).unwrap();
    // sprintf is guarded only because newlib's allocator can reach a
    // syscall; the formatting paths tested here never do.
    m.guarded.clear();
    // dtoa allocates through newlib's malloc, whose lock asks the kernel
    // for the thread id (syscall 47, GetThreadId): answer as the main
    // thread does.
    m.stub_syscall(47, Stub::Return(1));
    // ...and takes and releases its semaphore (WaitSema 68, SignalSema 66).
    m.stub_syscall(68, Stub::Return(0));
    m.stub_syscall(66, Stub::Return(0));
    // The first allocation asks where the heap ends (EndOfHeap, 62).
    m.stub_syscall(62, Stub::Return(0x01e0_0000));
    Some(m)
}

/// Runs both and compares the result string, its terminator and `$v0`.
fn check(m: &mut Machine, fmt: &str, args: &[u64], strings: &[&str]) {
    // Original.
    m.mem.load_bytes(BUF, &[0xcc; 512]).unwrap();
    let mut f = fmt.as_bytes().to_vec();
    f.push(0);
    m.mem.load_bytes(FMT, &f).unwrap();
    let mut port_mem = PagedMem::new();
    for b in 0..512u32 {
        port_mem.write_u8(BUF + b, 0xcc);
    }
    write_cstr(&mut port_mem, FMT, fmt.as_bytes());
    for (k, s) in strings.iter().enumerate() {
        let at = STR + k as u32 * 0x100;
        let mut b = s.as_bytes().to_vec();
        b.push(0);
        m.mem.load_bytes(at, &b).unwrap();
        write_cstr(&mut port_mem, at, s.as_bytes());
    }
    let mut int = vec![u64::from(BUF), u64::from(FMT)];
    int.extend_from_slice(args);
    let out = m
        .call(SPRINTF, &Args::ints(&int), 1_000_000)
        .unwrap_or_else(|t| panic!("{fmt:?}: original trapped: {t:?}"));
    let orig = m.mem.read_bytes(BUF, 512).unwrap();
    let orig_len = orig.iter().position(|&b| b == 0).unwrap();
    let v0 = out.v0 as i32;

    let n = printf::sprintf(&mut port_mem, BUF, FMT, args);
    let port = read_cstr(&mut port_mem, BUF);
    assert_eq!(
        String::from_utf8_lossy(&port),
        String::from_utf8_lossy(&orig[..orig_len]),
        "format {fmt:?} args {args:x?}"
    );
    assert_eq!(n, v0, "return value for {fmt:?} {args:x?}");
    assert_eq!(port_mem.read_u8(BUF + orig_len as u32), 0);
    // Nothing past the terminator is touched by either.
    assert_eq!(
        orig[orig_len + 1],
        0xcc,
        "original wrote past NUL for {fmt:?}"
    );
}

#[test]
fn sprintf_matches_original() {
    let Some(mut m) = machine() else {
        return;
    };
    let ints: [i64; 12] = [
        0,
        1,
        -1,
        7,
        42,
        -42,
        255,
        1000,
        52950,
        i32::MAX as i64,
        i32::MIN as i64,
        0x7fff,
    ];
    let int_formats = [
        "%d", "%i", "%u", "%x", "%X", "%o", "%5d", "%-5d|", "%05d", "%+d", "% d", "%.3d", "%8.3d",
        "%#x", "%#o", "%03d", "%02x", "%08X", "%hd", "%hhd", "%hu", "%hhx", "%c", "%-3c|", "%ld",
        "%lu",
    ];
    let mut cases = 0;
    for f in int_formats {
        for &v in &ints {
            let a = if f.contains('c') {
                (v & 0x7f).max(0x20)
            } else {
                v
            };
            check(&mut m, &format!("<{f}>"), &[a as u64], &[]);
            cases += 1;
        }
    }
    // The game's own shapes: file, area and card names.
    let shaped = [
        ("cdrom0:\\DATA\\AREA%03X.BIN;1", vec![0x22u64]),
        ("BESLES-52950%s", vec![u64::from(STR)]),
        ("%s/%s", vec![u64::from(STR), u64::from(STR + 0x100)]),
        (
            "%-8s|%8s|%.2s|",
            vec![u64::from(STR), u64::from(STR), u64::from(STR)],
        ),
        ("%d%%", vec![50]),
        ("%*d|%-*d|", vec![6, 12, 6, 12]),
        ("%.*s|", vec![3, u64::from(STR)]),
        ("%p", vec![0x4c_9230]),
        ("no conversions", vec![]),
        ("%s", vec![0]),
    ];
    for (f, a) in &shaped {
        check(&mut m, f, a, &["SAVEDATA", "icon.sys"]);
        cases += 1;
    }
    eprintln!("sprintf: {cases} cases matched the original");
}

#[test]
fn sprintf_doubles_match_original() {
    let Some(mut m) = machine() else {
        return;
    };
    let values = [
        0.0, -0.0, 1.0, 1.5, -2.25, 0.1, 1.23456789, 100000.0, 1e6, 1e-5, 123456.789, 0.5, 2.5,
    ];
    let formats = [
        "%f", "%.0f", "%.1f", "%.2f", "%8.3f", "%-10.4f|", "%e", "%.3e", "%g", "%.3g", "%E", "%G",
    ];
    let mut cases = 0;
    for f in formats {
        for &v in &values {
            check(&mut m, f, &[f64::to_bits(v)], &[]);
            cases += 1;
        }
    }
    for f in ["%.0f", "%4.0f", "%-4.0f|", "%+.0f", "x%.0fy", "%.0f%d"] {
        for v in [0.7f64, -0.3, 0.999, 0.4, -0.6, 1.4, 1e-300, 0.0, -0.0] {
            check(&mut m, f, &[f64::to_bits(v), 5], &[]);
            cases += 1;
        }
    }
    eprintln!("sprintf doubles: {cases} cases matched the original");
}
