//! Differential tests: ported `sor_sim::calc` functions against the
//! original machine code in the user's own ELF.
//!
//! Run with the retail executable's path in `SOR_ELF`:
//! `SOR_ELF=/path/to/SLES_529.50 cargo test -p ee-oracle --test calc`
//! Without it these tests print a notice and pass vacuously.

use ee_oracle::{Args, Machine, SCRATCH_BASE};
use sor_ps2::Ps2F32;
use sor_sim::calc;

const FPU_DISTANCE: u32 = 0x132b00;
const FPU_VECTOR_LENGTH: u32 = 0x132b40;
const FPU_NORMALIZE: u32 = 0x132b70;
const VU0_DISTANCE: u32 = 0x132bb0;
const VU0_VECTOR_LENGTH: u32 = 0x132c10;
const MAX_STEPS: u64 = 10_000;

fn machine() -> Option<Machine> {
    let path = std::env::var_os("SOR_ELF")?;
    let bytes = std::fs::read(&path).expect("read SOR_ELF");
    Some(Machine::from_elf_bytes(&bytes).expect("load ELF"))
}

/// Deterministic xorshift test vectors, plus the edge cases that matter for
/// PS2 floats: zeros of both signs, denormal patterns, exponent-255 values,
/// tiny and huge magnitudes.
fn vectors(n: usize) -> Vec<[u32; 3]> {
    let specials = [
        0x0000_0000,
        0x8000_0000,
        0x0000_0001,
        0x807F_FFFF,
        0x0080_0000,
        0x3F80_0000,
        0xBF80_0000,
        0x7F7F_FFFF,
        0x7F80_0000,
        0x7FFF_FFFF,
        0xFFFF_FFFF,
        0x2000_0000,
        0x5F00_0000,
        0x4040_0000,
    ];
    let mut out = Vec::new();
    for &a in &specials {
        for &b in &specials {
            out.push([a, b, specials[(a ^ b) as usize % specials.len()]]);
        }
    }
    let mut s: u32 = 0x9E37_79B9;
    let mut next = || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        s
    };
    while out.len() < n {
        // Mostly game-scale values (exponents near 127), some anything.
        let mut w = || {
            let r = next();
            if r & 7 == 0 {
                next()
            } else {
                (r & 0x807F_FFFF) | ((120 + (next() % 16)) << 23)
            }
        };
        out.push([w(), w(), w()]);
    }
    out
}

fn store_vec(m: &mut Machine, addr: u32, v: [u32; 3]) {
    for (i, w) in v.iter().enumerate() {
        m.mem.write_u32(addr + 4 * i as u32, *w).unwrap();
    }
}

fn ps2(v: [u32; 3]) -> [Ps2F32; 3] {
    v.map(Ps2F32::from_bits)
}

#[test]
fn fpu_vector_length_matches_original() {
    let Some(mut m) = machine() else {
        eprintln!("SOR_ELF not set: skipping");
        return;
    };
    for v in vectors(5000) {
        store_vec(&mut m, SCRATCH_BASE, v);
        let out = m
            .call(
                FPU_VECTOR_LENGTH,
                &Args {
                    int: vec![SCRATCH_BASE as u64],
                    float: vec![],
                },
                MAX_STEPS,
            )
            .unwrap();
        let want = calc::fpu_vector_length(ps2(v));
        assert_eq!(out.f0.to_bits(), want.to_bits(), "input {v:08x?}");
        assert!(out.writes.is_empty(), "length must not store");
    }
}

#[test]
fn fpu_distance_matches_original() {
    let Some(mut m) = machine() else {
        eprintln!("SOR_ELF not set: skipping");
        return;
    };
    let vs = vectors(5000);
    for (i, a) in vs.iter().enumerate() {
        let b = vs[(i * 7 + 3) % vs.len()];
        store_vec(&mut m, SCRATCH_BASE, *a);
        store_vec(&mut m, SCRATCH_BASE + 16, b);
        let args = Args {
            int: vec![SCRATCH_BASE as u64, SCRATCH_BASE as u64 + 16],
            float: vec![],
        };
        let out = m.call(FPU_DISTANCE, &args, MAX_STEPS).unwrap();
        let want = calc::fpu_distance(ps2(*a), ps2(b));
        assert_eq!(out.f0.to_bits(), want.to_bits(), "a {a:08x?} b {b:08x?}");
    }
}

#[test]
fn fpu_normalize_matches_original() {
    let Some(mut m) = machine() else {
        eprintln!("SOR_ELF not set: skipping");
        return;
    };
    let (src, dst) = (SCRATCH_BASE, SCRATCH_BASE + 32);
    for v in vectors(5000) {
        store_vec(&mut m, src, v);
        let out = m
            .call(
                FPU_NORMALIZE,
                &Args {
                    int: vec![dst as u64, src as u64],
                    float: vec![],
                },
                MAX_STEPS,
            )
            .unwrap();
        let (want_v, want_len) = calc::fpu_normalize(ps2(v));
        assert_eq!(out.f0.to_bits(), want_len.to_bits(), "len, input {v:08x?}");
        let stores: Vec<(u32, u32)> = out
            .writes
            .iter()
            .map(|w| (w.addr, w.value as u32))
            .collect();
        let expect: Vec<(u32, u32)> = (0..3)
            .map(|i| (dst + 4 * i as u32, want_v[i].to_bits()))
            .collect();
        assert_eq!(stores, expect, "stores, input {v:08x?}");
    }
}

/// Store a vector as a full quadword with an arbitrary w lane, which the
/// VU0 code loads but must not depend on.
fn store_quad(m: &mut Machine, addr: u32, v: [u32; 3], w: u32) {
    store_vec(m, addr, v);
    m.mem.write_u32(addr + 12, w).unwrap();
}

#[test]
fn vu0_vector_length_matches_original() {
    let Some(mut m) = machine() else {
        eprintln!("SOR_ELF not set: skipping");
        return;
    };
    for (i, v) in vectors(5000).into_iter().enumerate() {
        store_quad(
            &mut m,
            SCRATCH_BASE,
            v,
            (i as u32).wrapping_mul(0x9E37_79B9),
        );
        let out = m
            .call(
                VU0_VECTOR_LENGTH,
                &Args {
                    int: vec![SCRATCH_BASE as u64],
                    float: vec![],
                },
                MAX_STEPS,
            )
            .unwrap();
        let want = calc::vu0_vector_length(ps2(v));
        assert_eq!(out.f0.to_bits(), want.to_bits(), "input {v:08x?}");
    }
}

#[test]
fn vu0_distance_matches_original() {
    let Some(mut m) = machine() else {
        eprintln!("SOR_ELF not set: skipping");
        return;
    };
    let vs = vectors(5000);
    for (i, a) in vs.iter().enumerate() {
        let b = vs[(i * 13 + 5) % vs.len()];
        store_quad(&mut m, SCRATCH_BASE, *a, 0x3F80_0000);
        store_quad(&mut m, SCRATCH_BASE + 16, b, i as u32);
        let args = Args {
            int: vec![SCRATCH_BASE as u64, SCRATCH_BASE as u64 + 16],
            float: vec![],
        };
        let out = m.call(VU0_DISTANCE, &args, MAX_STEPS).unwrap();
        let want = calc::vu0_distance(ps2(*a), ps2(b));
        assert_eq!(out.f0.to_bits(), want.to_bits(), "a {a:08x?} b {b:08x?}");
    }
}

#[test]
fn fpu_and_vu0_orders_differ() {
    // Not an oracle test: shows why the two helpers are ported separately.
    let mut differ = 0;
    for v in vectors(5000) {
        let v = ps2(v);
        if calc::fpu_vector_length(v) != calc::vu0_vector_length(v) {
            differ += 1;
        }
    }
    assert!(
        differ > 0,
        "expected some inputs where the summation order matters"
    );
    eprintln!("FPU vs VU0 length differ on {differ} of 5000 inputs");
}
