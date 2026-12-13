# fpu-probe

Measures how the PS2's EE FPU (COP1) and VU0 macro unit (COP2) really
compute, so the `sor-ps2` float model can be checked against reference
values instead of assumptions. Pure Rust: the PS2 program is hand-assembled
by this tool; no C compiler or PS2 SDK is involved.

What it does:

1. `build` writes `fpu-probe.elf`, a standalone PS2 program. It runs 30,893
   cases (17 FPU ops, 25 VU0 ops; edge values, exponent-gap sweeps for the
   add/sub guard-bit question, both operand orders for multiplies, random
   values) and prints every result as checksummed hex lines through the EE
   SIO port (`0x1000F180`). PCSX2 shows that output in its EE console log.
2. `import` reads that log back, checks every line and the case-table
   hash, and writes a vector file.
3. `check` compares vector files with the current `sor-ps2` model, per op.
4. `import-autotests` converts the real-hardware results published by
   [ps2autotests](https://github.com/unknownbrackets/ps2autotests) (ISC
   licence). `vectors/ps2autotests-ee_fpu.txt` was made this way.

The probe contains no game data; neither do its outputs. Vector files are
safe to commit.

## Capturing with PCSX2 (about 10 minutes)

You need PCSX2 2.x with a BIOS set up (the same as for playing).

1. Build the probe (in this workspace):

   ```sh
   cargo run --release -p fpu-probe -- build -o captures/fpu-probe.elf
   ```

   The build is deterministic, so any machine produces the same file
   (table hash `41bd44f3f9895160`). Without a Rust toolchain, use a copy
   built elsewhere. `captures/` is git-ignored.

2. In PCSX2: **Tools → Show Advanced Settings** (tick it). A **Debug** menu
   appears. Tick **Debug → Enable EE Console Logging**. File logging is on
   by default (**Tools → Enable File Logging** should be ticked).
3. **System → Start File…** and pick `fpu-probe.elf`. The screen stays
   black. That is expected: the program has no graphics. Wait about
   10 seconds, then close the game (**System → Shut Down**).
4. Copy the log before starting anything else (the next start overwrites
   it): `Documents\PCSX2\logs\emulog.txt` (or the `logs` folder next to
   PCSX2 if you use the portable version). Rename it, e.g.
   `emulog-recompiler.txt`.
5. Import it, saying exactly how it was captured:

   ```sh
   cargo run --release -p fpu-probe -- import emulog-recompiler.txt \
       --source "PCSX2 2.4.0, EE recompiler, default settings" \
       -o tools/fpu-probe/vectors/pcsx2-recompiler.txt
   ```

   It stops with a clear message if a line is missing or garbled, or if the
   log came from a different probe build.

Optional second and third runs, which show how PCSX2's own modes differ:

* **Settings → Advanced → EmotionEngine → untick Enable Recompiler**
  (interpreter). Name the file `pcsx2-interpreter.txt`.
* Recompiler on, **EmotionEngine Clamping Mode → Full**. Name it
  `pcsx2-full-clamp.txt`.

Put the EE settings back to their defaults afterwards.

## How far a PCSX2 capture can be trusted

PCSX2 runs these ops on the PC's IEEE floats in round-toward-zero mode, with
fix-ups. It is not a bit-exact EE model. Read from PCSX2's source (master,
10 Dec 2026) and the hardware results in ps2autotests:

| Op | PCSX2 capture | Why |
| --- | --- | --- |
| FPU add, sub, adda, suba (normal-range values) | Good, recompiler only | The recompiler emulates the EE's single guard bit (`iFPU.cpp`, `FPU_CORRECT_ADD_SUB`). The interpreter does not. |
| FPU mul, mula, and the product inside madd/msub | Not trustworthy | Hardware is sometimes 1 ulp below truncation and is not commutative (1.0 × 0x3FFFFFFF = 0x3FFFFFFE). PCSX2 only patches one game's case. |
| FPU div, sqrt, rsqrt | Not trustworthy | Hardware is neither truncation nor round-to-nearest. The PCSX2 recompiler uses nearest for div/sqrt, the interpreter uses chop. |
| Exponent-255 values, overflow | Only with Full clamping | Normal clamping treats them as IEEE inf/NaN. |
| All VU0 ops | Not trustworthy | No guard-bit emulation on the VUs, plain SSE multiply. |
| min/max, conversions | Likely fine | Integer-like ops, but compare with hardware data. |

So a PCSX2 capture is useful for (a) testing this pipeline end to end and
(b) the add/sub guard-bit behaviour. For multiplies, divides, square roots
and anything VU0, the reference has to be a real PS2.

## Real hardware

The same `fpu-probe.elf` runs on a real PS2 (it loads at `0x00100000`
like any homebrew ELF, from uLaunchELF, OPL or ps2link). The problem is
reading the output: SIO is the PS2's internal debug serial port, which needs
a soldered serial adapter. A hardware-friendly output path (results written
to the memory card, or drawn on screen) is the next step for this tool if a
real PS2 is available.

## Reference data available now

`vectors/ps2autotests-ee_fpu.txt` holds 684 real-PS2 FPU results. The
`sor-ps2` model matches all of them (`model_matches_reference_vectors`
enforces it; `cargo run -p fpu-probe -- check tools/fpu-probe/vectors/*.txt`
prints the per-op report). Before the model was corrected on 10 Dec 2026,
54 of them differed: multiply (Booth carry loss, non-commutative), divide,
sqrt and rsqrt (SRT rounding), madd/msub with overflowing products, and the
-0/+0 order in min/max.

Still unverified: VU0 (no hardware data at all) and add/sub cases the
hardware set does not cover. A capture of `fpu-probe.elf` on a real PS2
would settle both.

## Self-test without an emulator

`tests/oracle_e2e.rs` runs the generated ELF on `ee-oracle`, collects what
it prints to the SIO port, imports it and compares with the model. The
oracle uses the same model, so every float op must match; that checks the
assembler, the program, the print loop and the importer together. The int/float conversions are included; only
min/max are left out of that test because `sor-ps2` and `ee-oracle`
order -0/+0 differently (the oracle follows hardware).

Instruction encodings were also cross-checked with GNU objdump
(`-m mips:5900`). It cannot decode `sqrt.s` with the operand in `ft` or
`vsqrt`, which follow the EE manual and PCSX2.
