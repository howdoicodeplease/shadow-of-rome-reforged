# structgen

Structure-aware inputs for `port-check`, for the ports it leaves
`inconclusive` because the original traps on generated data.

`port-check` fills an untyped `ptr` argument with 256 bytes of mixed words.
When the original follows a member of that object as a pointer, it reads
from a float or a small integer and faults (misaligned or unmapped). The
ELF's DWARF 1 section knows better: every function's parameters with
their C types, every global's address and type, and the layout of every
struct, class, union and enum. `structgen` uses it to build well-formed
object graphs and writes them as ordinary `port-check` declarations, so
only the inputs change: a port still has to match the original bit for bit.

## What it builds

For each port (the inconclusive rows of a `port-check --tsv`):

1. **Typed objects from DWARF.** A parameter of type `classPLAYER *`
   becomes `data[0x1020]*{...}`: the class's size, and for each member
   - a pointer to a struct, scalar or array: an arena of its own, built the
     same way, to a depth and byte budget; past it the pointer is null, so
     linked lists end;
   - an enum: a value between its smallest and largest enumerator;
   - a `bool`: 0 or 1;
   - a vtable word: the vtables the vcall hints saw for that class (learned
     by mapping each hint's path through the function's parameter types);
   - arrays of structs: their elements' members, up to 16 elements.
   It tries depths 3, 1 and 4 and keeps the one the original traps on
   least.
2. **Trap-guided refinement.** From there it runs `port-check --infer`'s
   loop (a fault just past an input word makes that word a pointer), and
   tries zero-filled objects (flags clear, counts zero, links null).
3. **Real globals** (`--base-ram`). Starts cases from a save state's RAM
   (`state{ram}`): singletons, managers and the heap behind them are real.
   For a method of a class that has a live global instance (a global of
   that class, or a global pointer to one), `this` is that instance; its
   enum, bool and byte members are then varied so cases differ. Such a
   port is verified only with at least 32 distinct passing inputs
   (`port-check` enforces this for every `state{ram}` signature).

Each step is kept only when the original traps less (by rate). The
result is confirmed at 1000 cases.

## Commands

```text
structgen show   <ELF> <addr>... [--hints vcall-hints.tsv]
structgen census <ELF> <retail-functions.json> --signatures <tsv> [--hints <tsv>] --from-tsv status.tsv
structgen gen    <ELF> <retail-functions.json> --signatures <tsv> [--hints <tsv>] --from-tsv status.tsv
                 [--base-ram captures/base-ram/<name>.ram] [--out structgen-sigs.rs]
                 [--cases 64] [--rounds 8] [--confirm 1000] [--jobs n] [--only addr]...
structgen ram    <state.p2s> <out.ram>
```

- `show` prints the DWARF parameters of functions and the declarations built
  for them.
- `census` says why each port's original traps (misaligned access, wild
  address from an input word or not, step limit, unstubbed system call...).
- `gen` writes `(addr, "decl"),` lines, each with a comment saying what was
  done and the trap counts before and after.
- `ram` turns a PCSX2 save state into the raw image `--base-ram` takes
  (32 MB RAM + 16 KB scratchpad). It is game memory: keep it under
  `captures/` (git-ignored), never commit it. `port-check` puts the game's
  code back from the ELF and zeroes the oracle's stack band when it loads
  one, so hooks or patches in the state do not matter.

Then check the result with `port-check` itself:

```sh
port-check run <ELF> <retail-functions.json> --hints vcall-hints.tsv \
    --declared docs/porting/structgen-sigs.rs --base-ram captures/base-ram/<name>.ram
```

The lines are suggestions, like `--infer`'s: review them before moving
any into `sor_sim::port_sigs::SIGNATURES`.

## Results (retail ELF, December 2026)

Starting from run 21 (4,512 verified, 805 inconclusive; that run did not
pass `--hints`):

| Step | Verified | Inconclusive | Mismatch |
| --- | ---: | ---: | ---: |
| Run 21 | 4,512 | 805 | 72 |
| + `--hints vcall-hints.tsv` | 5,090 | 215 | 84 |
| + structgen's 178 declarations, one save state (`--declared`, `--base-ram`) | 5,233 | 65 | 91 |

Of the 143 ports structgen turned verified, 134 needed only the typed and
refined arguments and 9 start from the save state's RAM.

Two ports verified in run 21 go inconclusive with the hints
(`Human_task`, `Human_move`: the hinted objects reach code that traps).
The new mismatches are deeper inputs reaching code the port gets wrong.
The 36 ports that hit the step limit (task loops) need a `stop{}` callee,
which this tool does not guess yet.

## Tests

```text
cargo test -p structgen                          # skips without the ELF
SOR_ELF=<SLES_529.50> cargo test -p structgen
```

`port-check`'s synthetic tests cover `state{ram}`: the image is used,
code comes back from the ELF, fixed inputs do not verify, and a port
without an image stays inconclusive.
