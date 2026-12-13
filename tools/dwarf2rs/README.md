# dwarf2rs

Generates `crates/sor-types` from the DWARF 1 type information of the
original game ELF (`SLES_529.50`). Pure Rust, `std` only.

## Usage

```sh
cargo run --release -p dwarf2rs -- <dwarf_dump.json> <out_dir> [<elf>]
cargo run --release -p dwarf2rs -- --check <dwarf_dump.json> <out_dir> [<elf>]
```

- `<dwarf_dump.json>`: the dump made by the decomp tooling.
- `<out_dir>`: the crate to write into, normally `crates/sor-types`.
- `<elf>`: the original ELF. Defaults to `SLES_529.50` next to the JSON.
- `--check`: writes nothing and fails if the files on disk differ from what
  would be generated.

The tool writes `src/lib.rs`, `src/guest.rs`, `src/types_*.rs` and `GENERATION_REPORT.md`
under `<out_dir>`, and removes `src/types_*.rs` files from an earlier run
that are no longer produced. It does not touch `Cargo.toml` or `tests/`.
Output is deterministic: the same inputs give byte-identical files.

## Why it needs the ELF

`dwarf_dump.json` lists functions and counts of debug entries per tag, but
it has no struct, member or enum data. The layouts are therefore read from
the ELF's `.debug` section. The JSON is still required and is used as a
check: the ELF's SHA-256 and the number of entries per tag must match it,
otherwise the tool stops.

## What it emits

- One `#[repr(C)]` type per struct/class, with members at their original
  offsets and an explicit `_padN: [u8; K]` field for every gap and for tail
  padding.
- Pointers and references as `u32` guest addresses, `float` as
  `sor_ps2::Ps2F32`, arrays as `[T; N]`.
- One unsigned integer field per bitfield storage unit (`bits_0x<offset>`)
  with a getter and setter per bitfield.
- No Rust `union`s. Members that overlap share one byte-storage struct
  (`pub raw: [u8; N]`, `#[repr(C, align(A))]` with the alignment of the
  most aligned member), with a safe getter and setter per alternative. An
  alternative of several consecutive members is a helper struct
  (`..._sK`). The debug data has no union entries and flattens anonymous
  unions into the enclosing struct, so overlap is detected from the
  offsets (see `src/layout.rs`). See `docs/adr/0004-safe-overlapping-members.md`.
- A `GuestData` impl for every type (`src/guest.rs` holds the trait): it
  reads and writes the little-endian guest byte image, field by field.
- Enums as newtypes over their storage integer with associated constants.
- A `const` block per type asserting its size and the offset of every
  member. A member that overlaps others is asserted through its storage
  (`offset_of!(T, u_0x10) + offset_of!(T__u10, raw) == 16`), plus an
  assertion that it fits inside that storage.

Identical definitions from different compilation units are merged. A name
with several different layouts gets one type per layout, suffixed `__v1`,
`__v2`, ... A type that cannot be reproduced exactly is skipped and listed
with the reason in `GENERATION_REPORT.md`.

## Source layout

| File | Purpose |
| --- | --- |
| `src/json.rs` | JSON parser |
| `src/sha256.rs` | SHA-256 for the ELF check and layout fingerprints |
| `src/elf.rs` | Finds the `.debug` section |
| `src/dwarf1.rs` | DWARF 1 entry and attribute reader |
| `src/model.rs` | Type definitions, merging of identical definitions |
| `src/names.rs` | Name sanitizing and uniqueness |
| `src/layout.rs` | Padding and overlap planning |
| `src/gen.rs` | Rust source and report output |
