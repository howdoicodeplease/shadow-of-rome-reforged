# ee-oracle

An R5900 (PS2 Emotion Engine) interpreter that runs original Shadow of Rome
functions from **your own** retail executable, for differential testing of
the Rust port. No game code is stored in this repository.

- 128-bit GPRs, HI/LO with pipeline-1 halves, branch delay slots (and the
  branch-likely forms library code uses).
- FPU (COP1) through `sor_ps2::Ps2F32`, including the accumulator ops.
  Registers hold raw bits; arithmetic reads them as floats (denormal
  patterns as zero), conversions and moves keep integer bits.
- The MMI and VU0 macro-mode instructions the game and the pure library
  routines use, including Q and the clip flags; `mfc0 Status` with EIE
  driven by `ei`/`di`.
- Memory: 32 MB RAM with its mirrors, 16 KB scratchpad. Any other access,
  such as hardware registers, traps with the address.
- Every store a call makes is logged, so tests compare memory effects as
  well as return values. `CallOutcome::visible_writes()` leaves out the
  call stack (saved registers, spills, locals).

Coverage on SLES_529.50: all 741,120 instructions in the 5,450 known
functions decode and execute.

## Non-leaf functions

- **Arguments:** integers in a0-a3, t0-t3, then 8-byte stack slots from
  `$sp` (checked against the game: callees read argument 9 at `frame+0`,
  10 at `frame+8`); floats in f12-f19. `Args::ints(&[...])` takes any
  number of integers.
- **Call tracing:** `CallOutcome::calls` lists every call in start order:
  depth (1 = made by the function under test), call site, target, how it
  was handled (executed, stubbed, syscall), a0-t3, the first four stack
  slots, f12-f19, and `$v0`/`$f0` at return. Tail jumps are not calls:
  the routine they reach shows up only if it is stubbed (with no site).
- **Stubs:** `m.stub(addr, Stub)`, `m.stub_named("WaitSema", Stub)` and
  `m.stub_syscall(number, Stub)` replace a routine or a kernel call with
  `Stub::Return(v)`, `Stub::ReturnF(f)` or `Stub::func(|ctx| ...)` (reads
  arguments, sets results, may write memory, which is logged). Stubbing a
  game callee isolates the function under test: compare what it passed in
  the trace instead of running the callee.
- **Guards:** `boundary::ENTRIES` lists the 196 routines outside the
  decomp's function map that game code calls (Sony SDK, runtime, a few
  hand-written assembly routines), with the decomp's names. 103 are pure
  and run as original code (sceVu0*, memcpy/memset/str*, sinf/atan2f/...,
  soft-float, packet building, Cms critical sections). 85 reach a syscall
  or hardware register and 8 contain instructions the interpreter does not
  run (mpeg, cache ops); a call into those stops with `Trap::Boundary`
  naming the routine, unless it is stubbed. `m.guarded.clear()` turns the
  guards off. `Machine::run` returns a `Failure` with the open calls when
  something traps.

The table is generated from the ELF and retail-functions.json, holds only
addresses, SDK names and the analysis result, and is checked by
`tests/boundary.rs`.

## Commands

```text
ee-oracle coverage   <ELF> <retail-functions.json>
ee-oracle boundaries <ELF> <retail-functions.json> [--write src/boundary/table.rs]
ee-oracle callgraph  <ELF> <retail-functions.json> [--tsv out.tsv]
ee-oracle call       <ELF> <addr> [--stub <addr|name>=<v>] [--syscall <n>=<v>]
                     [--unguard] [--steps <n>] [int args...]
```

`callgraph` classifies every game function by what a test needs: leaf
(1,392), direct calls only (2,381), indirect `jalr` calls somewhere in its
reach (1,358, the test must set up the objects), system (317, needs stubs)
and unsupported (2). The analysis is static: calls through `jalr` are not
followed, so a function can still reach a boundary at run time.

## Tests

```text
SOR_ELF=<SLES_529.50> SOR_FUNCTIONS=<retail-functions.json> cargo test -p ee-oracle
```

Without the variables the ELF tests print a notice and pass vacuously.

Limits: no MAC/status flags, no VU0 microprograms (`vcallms`), no timing,
no interrupts or threads. The float model is shared with the port, so float
numerics need separate validation (see the workspace README).
