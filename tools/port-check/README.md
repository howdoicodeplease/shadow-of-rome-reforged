# port-check

Batch differential tester and port tracker. For every registered port it
generates inputs, runs the original function on `ee-oracle` and the Rust
port side by side on the same memory, compares the results bit for bit,
and writes `PORT_STATUS.md` with the port percentage.

A function counts as **ported** only when it is `verified`: every case that
ran matched and at least half the cases ran.

## What is compared

- **Return value:** the low bits of `$v0` for the declared width, or `$f0`
  as raw bits for a `float` result (a denormal pattern that was only
  loaded and returned must come back unchanged). Nothing for `void`.
- **Memory:** the final value of every byte the call stored outside its own
  stack frame (saved registers, spills and locals are left out). Kernel and
  uncached mirrors of RAM count as the same address. A byte stored by only
  one side is a difference.
- **Calls:** callees are isolated by default. Every static callee of the
  function (each `jal` and tail-`j` target) is replaced on both sides by
  the same deterministic responder, which answers from the target and the
  arguments only. The calls the function makes are compared in order:
  target, then each declared argument (truncated and extended by its type
  from `signatures.tsv`; float arguments as bits).
  Every other game function's entry is isolated too, so a jump-table
  `jr` into another function (as in the `c_dispatch` functions) is answered
  and compared like a call.
  An argument that points into the stack band is a pointer to one of the
  caller's locals, whose place in the frame a port cannot reproduce. It
  compares as `&local` on both sides, and the bytes it points to at the
  call are compared instead. Which bytes: the ones the callee loads
  through that argument, worked out from its machine code (`src/reads.rs`).
  A data-flow pass follows the argument register and its plain copies
  through the callee, and into the functions it calls with the register
  still holding the pointer (library code outside the map included). It
  answers only when the pointer is used for nothing but loads and stores
  at constant offsets. Otherwise (the pointer is stored, offset,
  passed through `jalr` or a jump table, or the code can't be followed)
  the old window is kept: the declared pointee size (at most 256), or 16
  bytes for an untyped `ptr`. So a callee that reads one `short` is
  compared on those 2 bytes, not on neighbouring locals whose layout
  differs between the PS2 frame and the port's. Bytes the callee never
  loads cannot change what it does. The responder's answer depends on
  those bytes, not on the address.
- **Addresses of locals stored to memory:** when both sides store a
  stack-band address into the same memory word, the stored values match
  if (a) the pairing of original and port locals is one to one over the
  case, and (b) what each side stored at its local, from that address on,
  agrees (the shorter run must equal the start of the longer, and both
  must be empty or both not). Anything else is still a difference.
- **Hardware registers:** loads and stores in `0x1000_0000..0x1000_ffff`
  and `0x1200_0000..0x1200_1fff` go to the platform's register and DMA
  model (`sor_platform::hw::Hardware`) instead of faulting: the original
  through `ee_oracle::Io` (attached only by port-check; off by default for
  everyone else), the port through its guest. Each side drives its own
  fresh model each case, and the ordered register writes and the DMA
  transfers they start are compared. A transfer costs the port no budget,
  and reads bytes in the stack band as zero on both sides (frame layout,
  like stack stores).
- **Calls through objects:** with `--hints vcall-hints.tsv` (from
  `tools/vcall`), a function's pointer arguments are built so that each
  `jalr` the original makes reaches real code: `a0+0x580 fnptr ...` puts
  one of the listed function pointers (or 0) at that member, and
  `*(a0+0x21c)+0x0 vptr ...` gives the member at +0x21c an object of its
  own whose vtable pointer is one of the listed vtables. The targets are
  game functions, which are isolated, so both sides get the same
  responder. Declared fields win over hints. The tests read the file from
  `SOR_VCALL_HINTS` when it is set. `--probe` runs just the originals of
  every function in the map on generated inputs and reports, per class,
  how many run to the end: on the retail ELF the hints raise the indirect
  class from 747 to 1,292 of 1,358.
- **Faults:** a port load or store that the original could not make
  (unmapped or misaligned), a call to something neither isolated nor
  ported, a panic, or more loads, stores and calls than the step limit
  (a runaway loop) fails the case. The port is stopped at its first fault.
  Ports run under `catch_unwind`, so one bad port cannot stop a run.
  Loops that touch no memory and make no calls are not bounded here;
  generated code bounds its own loops.

Cases where the original traps (hardware access, an unstubbed system
boundary, a wild pointer read out of random data) cannot be compared and are
counted as `trapped`. Too many of them make the result `inconclusive`:
declare sharper argument types.

## Inputs

Arguments are generated from the function's signature: the one declared in
the registry, otherwise the decomp's `signatures.tsv` (`ptr`, `int`,
`uint`, `char`, `uchar`, `short`, `ushort`, `long`, `ulong`, `float`).

- Integers: edge values (0, 1, -1, sign boundaries, type maxima), small
  values and random bits, held in the register as the EE holds them
  (32-bit values sign-extended).
- Floats: game-scale values, plus zeros of both signs, denormal patterns,
  exponent-255 patterns and the largest magnitudes.
- Pointers: each points at its own 4 KB arena in free RAM above the game's
  data (`0x0100_0000` up). An untyped `ptr` gets 256 bytes of mixed data
  (floats, small integers, zeros, random words); `Arg::f32s(n)`,
  `Arg::data(n)` and `Arg::bytes(n)` say exactly what is there.
  `.or_null()` passes null sometimes.
- Aliasing: in one case in eight, every pointer argument points at the same
  arena (unless the port says `.no_alias()`), because many game functions
  take an output pointer that may equal an input.
- Case 0 is all zeros. Every case comes from the seed and its number, so
  any failure is reproduced with `--only <addr> --case <n>`.

Memory is restored from a pristine copy after every case, and the CPU
starts every case with fresh registers (zero), so a function that reads a
register it was not given behaves the same every time.

## Registering a port

Hand-written ports go in `src/ports.rs`, one line each, with a small adapter
that unpacks the arguments and calls the `sor-sim` function through
`sor_sim::guest::Guest`:

```rust
fn fpu_vector_length(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    (0, calc::fpu_vector_length(read_f32s::<3>(g, i[0] as u32)))
}

Port::new(0x132b40, "Fpu_vector_length", fpu_vector_length).sig(Ret::Float, &[Arg::f32s(3)]),
```

Ports generated by `tools/decomp2rs` need no registration: every entry of
`sor_sim::gen::REGISTRY` (`GenPort { addr, name, run }`, the same function
shape) is tested automatically, with its signature from `signatures.tsv`.
To give one sharper inputs, declare it in `sor_sim::port_sigs::SIGNATURES`
(no need to touch port-check):

```rust
pub static SIGNATURES: &[(u32, &str)] = &[
    (0x132b70, "float(f32[3]*, f32[3]*)"),
    (0x12c530, "uint(zero[0x40]*)"),          // null links: lists end
    (0x3278a0, "void(ptr, bool)"),            // 0 or 1 only
    (0x1b7030, "noalias int(data[0x200]*, int{0..3})"),
    (0x1a91b0, "void(data[0x40]*{0x16:u16=0..11})"),  // jump-table index field
    (0x25b5e0, "void(ptr, ptr, int{0..4})"),          // 5-entry table
    (0x149680, "void(zero[0x10600]*)"),               // large object
    // nested objects: this->a->b, b sometimes null
    (0x1b4460, "void(data[0x80]*{0x10:ptr=data[0x60]*{0x8:ptr=zero[0x20]*?}})"),
];
```

Kinds: `void int uint char uchar short ushort long ulong float ptr bool`;
`int{lo..hi}` draws only from `lo..=hi` (both ends included); sized
pointers `f32[N]*` (N floats), `data[N]*`, `bytes[N]*`, `zero[N]*` (N
bytes, 1 to 0x40000); a sized pointer can hold integer fields to a range,
`data[0x40]*{0x16:u16=0..11, 0x20:i32=-1..1}` (`offset:type=lo..hi`, type
`u8 i8 u16 i16 u32 i32`, both ends included), words from a set,
`data[0x40]*{0x0:one=0x4b09f0|0x4b0950}` (vtables, function pointers; the
first in case 0), and nested pointers,
`data[0x80]*{0x10:ptr=data[0x60]*}` (`offset:ptr=<pointer>`, up to 4
levels): the field holds the address of a further arena of its own,
filled the same way (zeroed in case 0, but the link is still set); `?`
after a pointer makes it null sometimes; a
`noalias ` prefix stops pointer aliasing. After the arguments,
`global{0x4a1230:u32=0..3, 0x4a1234:ptr=data[0x40]*}` sets globals before
each case (same field syntax, absolute addresses below 0x1000000), and
`stop{0x12e190}` ends the run at a call to that callee once the call
itself is compared: one round of a task main that loops forever, or that
sleeps waiting on a global. A callee whose `signatures.tsv` return kind is
`ptr` answers with a fresh zeroed 64 KB arena (the n-th such call in a
case gets `0x1800000 + n * 0x10000`, on both sides), so a function can
store through what `__nw` or `malloc` returned. Entries are checked by
`cargo test -p port-check`. `ports::overrides()` takes a `Signature` value
and wins over the table. A hand-written port wins over a generated one at
the same address.

`.run_callees()` tests a function together with its callees instead: the
original runs its real callees, and the port's calls dispatch to their
registered ports.

## Commands

```text
port-check list
port-check run <ELF> <retail-functions.json> [--out PORT_STATUS.md] [--tsv status.tsv]
               [--cases 1000] [--seed n] [--only addr]... [--case n]
               [--signatures path/to/signatures.tsv] [--steps n] [--next 25] [--jobs n]
               [--hints vcall-hints.tsv] [--probe] [--infer] [--declared file]
               [--captures dir] [--base-ram file]
```

`--jobs` runs ports on that many threads (default: all cores). `--steps`
is the oracle's step limit per case and the port's load/store/call budget
(default 200,000). A port whose original traps on each of its first 32
cases is left `inconclusive` without running the rest. On 4 cores the 1,382
draft leaf ports from `decomp2rs` take about 2 minutes.

Without `--signatures` the decomp's file is looked for next to the function
map (`../build/call-pipeline/signatures.tsv`). The exit status is 1 when any
port mismatches.

The report has the headline percentage (functions and bytes), a breakdown by
test class from the oracle's call graph (leaf, direct, indirect, system,
unsupported), every registered port's result, each failure with its inputs
and diffs, and the smallest unported leaf functions as next candidates.

## The official run

`PORT_STATUS.md` comes from a plain `port-check run <ELF> <functions.json>
--out PORT_STATUS.md` at the workspace root. Unless `--no-defaults` is
given, a run picks up these inputs (paths under `--workspace`, default `.`)
when the option is not given and the file exists, and lists what it used
under "Inputs" in the report:

- `--hints docs/porting/vcall-hints.tsv`
- `--declared docs/porting/structgen-sigs.rs`
- `--base-ram captures/base-ram/14ec60_001.ram`. This is git-ignored: it
  comes from the player's own save state. Without it the run still
  completes, and ports declared `state{ram}` are left inconclusive with
  that reason.

Two rules keep the headline honest:

- **Hints that make a port undecidable are dropped for it.** If a port's
  original traps too often with the vcall hints (inconclusive), it is
  checked again without them, and that result stands when it decides
  either way. A mismatch there is still a mismatch. The Signature column
  says "vcall hints dropped". Human_task and Human_move are the two today.
- **Passes on zero-filled objects are flagged.** A port whose `--declared`
  signature builds any object from `zero[N]*` reaches fewer paths, so a
  pass shows as "verified (review: zero-filled objects)". So does a port
  verified only on captured inputs ("captured only"). The headline counts
  both and gives the figure without them.

## Inferring signatures

```text
port-check run <ELF> <retail-functions.json> --infer [--hints vcall-hints.tsv] [--out inferred.rs]
port-check run <ELF> <retail-functions.json> --declared inferred.rs [run options]
```

A port whose original traps on many cases cannot be verified, usually
because a `ptr` argument points at an object whose members are themselves
pointers. `--infer` reads where the original faults: an access within
0x1000 bytes past a generated input word (a pointer-sized value that is not
a valid address) or past an integer argument that holds a scratch address
says which argument member is a pointer, and how big the object behind it
must be. It tries each guess (voted over the trapping cases, up to 8 rounds,
64 cases a round), and keeps it only if the original then traps less. Only
inputs change: the port still has to match the original bit for bit.

The result is one `sor_sim::port_sigs::SIGNATURES` line per improved port,
with a comment saying what was inferred and the trap counts before and
after. They are suggestions: review each before moving it into `port_sigs`.
To check them at full strength first, pass the file back with
`--declared`, which replaces those ports' signatures for that run only.

On the current tree with the vcall hints, 409 of the 713 ports whose
original traps got a better signature (about a minute on 4 cores). At 1000
cases with `--declared`, against a 1000-case run with the same hints, 133
inconclusive ports verify and 12 (7 of them verified before) mismatch on
the deeper inputs.

## Starting from real game memory

```text
port-check run <ELF> <retail-functions.json> --declared structgen-sigs.rs --base-ram captures/base-ram/<name>.ram
```

A signature that ends in `state{ram}` starts every case from the base RAM
image instead of the ELF image: a save state's RAM and scratchpad (made by
`structgen ram <state.p2s>`), with the game's code put back from the ELF
and the oracle's stack band zeroed. Globals, singletons and the heap behind
them are then real. Arguments and `global{}` fields go on top as usual,
both sides see the same memory, and everything is compared as usual.

Because the image is the same in every case, such a port is verified only
when at least 32 of its passing cases had distinct inputs
(`check::MIN_DISTINCT_BASE_PASSES`); a function whose only input is the
image stays inconclusive however many cases pass. Without `--base-ram`
these ports are reported inconclusive. The image is game memory: keep it
under `captures/`, never commit it. `tools/structgen` writes such
signatures (see its README).

## Triage

```text
port-check triage <ELF> <retail-functions.json> [--from-tsv status.tsv | --only addr]...
                  [--out-dir triage/] [--shrink-runs 3000] [--workspace .] [run options]
```

For each mismatching port (`--from-tsv` takes the `MISMATCH` rows of an
earlier `--tsv`), triage takes the first failing case and:

1. **Shrinks it.** Integer arguments go toward 0, float arguments toward 0,
   1.0 and shorter mantissas, arena bytes are zeroed in halving chunks and
   the words that must stay non-zero get simpler values. A step is kept
   only if the case still fails the same way. Pass or fail is always
   `Checker::check_case`, the same code path as `run`.
2. **Traces both sides on the minimal case.** The original through
   `ee-oracle`'s step hook: every instruction with the registers it read and
   changed, and every load, store and call of the function under test. The
   port through a tracing guest: every load, store and call with the Rust
   line that made it. Stack accesses are left out on both sides, as in
   `run`.
3. **Finds the first divergence.** Events are matched one for one (kind,
   address, width, value). The first store or call left unmatched on either
   side is the first divergent effect; the first unmatched read before it
   is usually the cause. Reads of a value the same side stored itself are
   ignored (register allocation). For call-argument diffs through a local,
   it finds the original instruction that last wrote the differing byte.

Each port gets `<addr>.md`: what fails, the minimal input, the divergent
event on each side with the original's pc, disassembly, last instructions
(operands before, registers after), source line from the ELF's `.line`
table with the nearby decomp lines, and the port's Rust line with its
code. `TRIAGE.md` lists every port by kind of failure, with ports that need
work first. The 333 mismatches of the current tree take about 95 seconds on
4 cores.

The decomp is not line-matched with the original source, so the decomp
line is a guess by offset from the function's first line: read around it.

## Tests

```text
cargo test -p port-check
SOR_ELF=<SLES_529.50> SOR_FUNCTIONS=<retail-functions.json> cargo test -p port-check
```

The first runs without the ELF (synthetic code: a correct port verifies; a
wrong store, a wrong return value and a wrong call argument are each
caught). With the ELF, every registered port must verify, deliberately wrong
ports of the calc functions must be caught (summation order, store offset,
an aliasing bug only `dst == src` exposes), and the non-leaf `hold_pos_move`
is verified with its callee isolated.

The float model is shared with the oracle, so a pass proves the port's
logic, not the float model itself (see the workspace README).
