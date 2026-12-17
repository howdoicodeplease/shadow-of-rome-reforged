//! Reviewed ports of original functions, one module per porting batch.
//!
//! Each `leafN` module owns its functions and exposes them as
//! `pub const PORTS: &[GenPort]`. [`REGISTRY`] concatenates them at compile
//! time; `gen::REGISTRY` lists these entries before the translator's drafts,
//! and `tools/port-check` keeps the first entry per address, so a reviewed
//! port here overrides a `decomp2rs` draft at the same address.
//!
//! Shared lines: adding a batch is one `pub mod` and one entry in [`PARTS`].

use crate::gen::GenPort;

pub mod areafix;
pub mod draw_distance;
pub mod enemyfix;
pub mod bootpath;
pub mod drawfix;
pub mod finish;
pub mod handasm;
pub mod leaf1;
pub mod leaf2;
pub mod leaf3;
pub mod leaf4;
pub mod system;

const PARTS: &[&[GenPort]] = &[
    draw_distance::PORTS,
    leaf1::PORTS,
    leaf2::PORTS,
    leaf3::PORTS,
    leaf4::PORTS,
    handasm::PORTS,
    system::PORTS,
    bootpath::PORTS,
    drawfix::PORTS,
    finish::PORTS,
    areafix::PORTS,
    enemyfix::PORTS,
];

/// Total number of entries in `parts`.
pub const fn total_len(parts: &[&[GenPort]]) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < parts.len() {
        n += parts[i].len();
        i += 1;
    }
    n
}

fn unreachable_port(
    _: &mut dyn crate::guest::Guest,
    _: &[u64],
    _: &[sor_ps2::Ps2F32],
) -> (u64, sor_ps2::Ps2F32) {
    unreachable!("placeholder entry of concat_ports")
}

const PLACEHOLDER: GenPort = GenPort {
    addr: 0,
    name: "",
    run: unreachable_port,
};

/// Concatenates registries at compile time. `N` must be `total_len(parts)`.
pub const fn concat_ports<const N: usize>(parts: &[&[GenPort]]) -> [GenPort; N] {
    assert!(N == total_len(parts));
    let mut out = [PLACEHOLDER; N];
    let mut k = 0;
    let mut i = 0;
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
    out
}

// A const, not a static: `gen::REGISTRY` concatenates it at compile time.
#[allow(clippy::large_const_arrays)]
const ALL: [GenPort; total_len(PARTS)] = concat_ports(PARTS);

/// Every reviewed port, batch by batch.
pub const REGISTRY: &[GenPort] = &ALL;
