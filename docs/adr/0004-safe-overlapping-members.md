# ADR 0004: Overlapping members as byte storage with safe accessors

Status: accepted, 2026-12-10

## Context

The game's C unions, and the anonymous unions that the DWARF 1 data flattens
into their enclosing structs, appear as members that share bytes. 86
top-level types in `sor-types` contain them (12 are unions as a whole, 191
overlap regions sit inside structs). `dwarf2rs` used to emit them as Rust
`union`s. Reading a Rust union field needs `unsafe`, and the workspace has
`unsafe_code = "forbid"` (ADR 0001), so sim code could not read those
members at all.

Options considered:

1. Keep Rust unions and allow `unsafe` in `sor-types` only. Rejected: it
   breaks the workspace rule, and every reader of a float alternative would
   still bypass `Ps2F32::from_bits`.
2. Pick one alternative per region as the typed field. Rejected: which view
   the game uses differs per function, and the other views would be lost.
3. Store the bytes and generate a getter and setter per alternative.
   Chosen.

## Decision

- Every overlap region is a `#[repr(C, align(A))]` struct holding
  `pub raw: [u8; N]`, where `A` is the alignment of the most aligned member
  and `N` the region size, so the enclosing layout is unchanged. Each
  alternative gets `name()` / `set_name(value)`. An alternative made of
  several consecutive members is a helper struct (`..._sK`), read and
  written as a whole. Getters return a copy.
- The bytes are kept in guest byte order (little-endian), so `raw` is
  exactly what the original memory holds, on any host.
- Every generated type implements `sor_types::GuestData` (`SIZE`,
  `read_from`, `write_to`, `zeroed`): the conversion between a value and its
  guest byte image, field by field. Accessors use it. It is also how sim
  state can be loaded from, or compared with, `ee-oracle` memory.
- `float` alternatives are read through `Ps2F32::from_bits`, which keeps
  the bits as a register load does (ADR 0003, updated 2026-12-11), so every
  byte, denormal patterns included, round-trips unchanged.
- Layout proof is kept: still 1,382 size and 10,856 offset assertions. An
  overlapping member's offset is asserted through its storage
  (`offset_of!(T, u_0x10) + offset_of!(T__u10, raw) == 16`), and 501 new
  assertions check that each alternative fits its storage.

## Consequences

- No `unsafe` anywhere; `unsafe_code = "forbid"` stays.
- Reading an overlapping member copies it. Changing one field of a
  multi-member alternative is get, change, set. That is a few bytes per
  access and only touches these 86 types.
- Since 2026-12-11 loads keep raw bits (ADR 0003), so a float the original
  only moves round-trips exactly whether it went through `lw`/`sw` or
  `lwc1`/`swc1`; arithmetic still reads denormal patterns as signed zero.
