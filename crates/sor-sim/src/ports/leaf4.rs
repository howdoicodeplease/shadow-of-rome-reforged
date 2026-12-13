//! Leaf functions, batch 4 of 4: the last quarter (by address) of the
//! functions `ee-oracle callgraph` classes as leaf, 0x353d00..=0x40c020.
//!
//! Every function here is ported from the retail instruction sequence of
//! SLES_529.50 (the decomp C++ is only a reading aid) and is registered in
//! [`PORTS`], which `tools/port-check` tests bit for bit against the
//! original on `ee-oracle`. Children are grouped by decomp source unit.
//!
//! Conventions:
//! * Guest pointers are `u32`; address arithmetic wraps like `addu`.
//! * Integer returns are given at their C width; [`ret`] sign-extends them
//!   to the 64-bit `$v0` the way the EE leaves it.
//! * `this` is the first argument of member functions.

use sor_ps2::Ps2F32;

use crate::gen::GenPort;

pub mod colosseum;
pub mod dispatch;
pub mod notes;
pub mod part0;
pub mod part1;
pub mod part2;
pub mod part3;
pub mod part4;
pub mod part5;

/// `$v0` for an integer result (32-bit values sign-extended to 64 bits).
#[inline]
pub(crate) fn ret(v: i32) -> (u64, Ps2F32) {
    (v as i64 as u64, Ps2F32::ZERO)
}

/// `$v0` for a pointer or unsigned 32-bit result.
#[inline]
pub(crate) fn ret_u(v: u32) -> (u64, Ps2F32) {
    ret(v as i32)
}

/// No result (`void`).
pub(crate) const VOID: (u64, Ps2F32) = (0, Ps2F32::ZERO);

/// `$f0` for a float result.
#[allow(dead_code)] // no float-returning leaf in this batch yet
#[inline]
pub(crate) fn ret_f(v: Ps2F32) -> (u64, Ps2F32) {
    (0, v)
}

/// Integer argument `i` as a 32-bit value (guest pointer or `int`).
#[inline]
pub(crate) fn a32(i: &[u64], n: usize) -> u32 {
    i[n] as u32
}

/// This batch's ports, tested by `tools/port-check`.
pub const PORTS: &[GenPort] = &ALL;

const ALL: [GenPort; total(PARTS)] = concat(PARTS);

const fn total(parts: &[&[GenPort]]) -> usize {
    let (mut n, mut i) = (0, 0);
    while i < parts.len() {
        n += parts[i].len();
        i += 1;
    }
    n
}

fn placeholder(_: &mut dyn crate::guest::Guest, _: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    unreachable!("placeholder entry of leaf4::concat")
}

/// Concatenates this batch's child lists at compile time.
const fn concat<const N: usize>(parts: &[&[GenPort]]) -> [GenPort; N] {
    let mut out = [const {
        GenPort {
            addr: 0,
            name: "",
            run: placeholder,
        }
    }; N];
    let (mut k, mut i) = (0, 0);
    while i < parts.len() {
        let mut j = 0;
        while j < parts[i].len() {
            let p = &parts[i][j];
            out[k] = GenPort {
                addr: p.addr,
                name: p.name,
                run: p.run,
            };
            k += 1;
            j += 1;
        }
        i += 1;
    }
    assert!(k == N);
    out
}

const PARTS: &[&[GenPort]] = &[
    colosseum::PORTS,
    dispatch::PORTS,
    part0::PORTS,
    part1::PORTS,
    part2::PORTS,
    part3::PORTS,
    part4::PORTS,
    part5::PORTS,
];

// Batch report (11 Dec 2026). 348 leaf functions in range; 301 verified and
// registered. Not registered (`PENDING` in each child):
// * 39 jump-table dispatchers in `dispatch`: an out-of-range state byte from
//   random test data sends the original into the middle of another function
//   (or a vtable call follows a random pointer); in-range cases all match.
// * 0x36c730, 0x36e290, 0x37da60, 0x384310, 0x39f250, 0x3bedd0, 0x3befa0:
//   inconclusive (the original traps on random pointer chains; zero
//   mismatches in compared cases); they need sized-pointer signatures in
//   `crate::port_sigs`.
// * 0x36f960 reads `$a2`, which the original never sets for type >= 3 (an
//   original bug: the result depends on the caller's leftover register).
//   0x364230 has the same pattern but verifies under the tester.
