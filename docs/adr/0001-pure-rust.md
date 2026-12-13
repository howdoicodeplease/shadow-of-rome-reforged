# ADR 0001: Pure Rust, no hybrid C++

Status: accepted, 2026-12-10

## Decision

All project code, both game logic and engine, is Rust. The recovered C++
from the decomp is the specification and is never compiled into the product.

## Consequences

- All ~5,450 recovered functions are ported to Rust. Each port is accepted
  only when it matches the original machine code under the `ee-oracle`
  differential tests.
- The original's bzip2 decompressor is replaced by the `bzip2` crate (pure
  Rust since 0.6), not ported.
- Closed vendor SDKs that exist only as binaries (DLSS, FSR, XeSS, Steam
  Audio, DirectStorage) may be called through FFI. Each sits behind a Cargo
  feature, and the default build has none of them. OS graphics APIs (D3D12,
  the Vulkan loader) are C ABIs and are called the same way.
- Libraries that would need a C/C++ toolchain at build time (SDL3, Tracy) are
  excluded. Pure-Rust equivalents or in-house code are used instead.

## No assembly (added 2026-12-11)

The project owner: "The final rust recomp should have no assembly." The shipped crates
(`sor-*`, `app/*`) therefore contain:

- no `asm!` or `global_asm!` (already ruled out by `unsafe_code = "forbid"`);
- no interpreter, JIT or replay of MIPS, EE, VU0 or VU1 instructions, and no
  embedded machine code or VU microcode;
- no register-by-register transliteration of the original's inline assembly.
  Where the original used inline assembly, the port expresses the same maths
  as Rust operations on values (`Ps2F32`, `sor_ps2::vu0`), in the retail
  operation order so results stay bit-exact.

Running original code is the job of the test tools only (`ee-oracle`,
`port-check`, `fpu-probe`, `vu1-dis`). No shipped crate depends on them.
