# ADR 0003: Software EE float model for all sim maths

Status: accepted, 2026-12-10

## Context

The EE FPU is not IEEE 754. It has no denormals, infinity or NaN, it
saturates on overflow, and it truncates instead of rounding to nearest. Host
`f32` maths drifts from the original, and over thousands of frames that drift
changes combat outcomes.

## Decision

All arithmetic in `sor-sim` uses `sor_ps2::Ps2F32`. That type is implemented
with integer operations on the bit pattern only, so it is bit-identical on
every CPU, OS and compiler. Host floats are allowed only in render, audio and
UI code.

## Status of the model

Updated 2026-12-10: the FPU model now reproduces the EE hardware: one guard
bit in `add`/`sub`, the Booth multiplier's dropped low carries in `mul`,
radix-2 SRT `div`/`sqrt`/`rsqrt`, saturation of `madd`/`msub` when the
product overflows, and -0 below +0 in `min`/`max`. It matches all 684
real-PS2 results available (ps2autotests, imported by `tools/fpu-probe`).
VU0 lanes reuse these FPU rules; no hardware data exists for VU0 yet, so
VU0 maths is still **unverified**. Status flags (O/U/D/I, the VU MAC flags)
and the FPU's sticky ACC overflow state are not modelled.

The `ee-oracle` interpreter executes original code with this same model, so
oracle tests verify the port's logic, not the model; the model is checked
separately by `tools/fpu-probe` against reference vectors.

## Reference data (added 2026-12-10)

`tools/fpu-probe` now builds a PS2 test program, imports captured results
and checks the model against them. The first real-hardware data
(684 FPU results from the ps2autotests project) already shows that the model
is wrong in places: `mul` is not plain truncation on hardware (it can be
1 ulp lower and is not commutative), `div`/`sqrt`/`rsqrt` are not
floor-exact, products that overflow inside `madd`/`msub` saturate before the
add, and `min`/`max` order -0 below +0. `add`/`sub` and the conversions match
on the cases available. See `tools/fpu-probe/README.md` for the details and
for how far PCSX2 captures can be trusted (add/sub yes, multiply/divide/VU0
no). The model was then corrected to match them (see above).

## Loads keep raw bits (added 2026-12-11)

Decision by the project owner, 2026-12-11. A float register holds whatever bits were
loaded into it: `lwc1`, `swc1`, `mov.s`, `mtc1` and `mfc1` move bits, and
only an operation that reads the register treats a denormal pattern as
signed zero. `ee-oracle` showed this directly: a function that copies a
float with `lwc1`/`swc1` stores `0x00000001` unchanged, where the old model
(which flushed in `Ps2F32::from_bits`) stored 0. That broke a few hundred
plain getters and struct copies in `port-check`.

- `Ps2F32::from_bits` now keeps the bits. `to_bits` returns them.
- Every arithmetic operation (add, sub, mul, div, sqrt, rsqrt, madd/msub,
  conversions, comparisons, `is_zero`) reads an exponent-0 pattern as signed
  zero. Their results are always canonical.
- `abs`, `neg`, `min` and `max` move raw bits, like `mov.s` (updated
  2026-12-11): `abs.s`/`neg.s` touch only the sign bit, and `min.s`/`max.s`
  pick an operand by the sign-magnitude order of its raw pattern (-0 below
  +0) and copy it unchanged. This is what `ee-oracle` models; `port-check`
  found the difference in `make_view_matF` (0x1465b0), where `-prj` of a
  denormal stores `0x80000008` in the original.
- `Ps2F32::canonical()` gives the value as an operation sees it.
- `==` still compares bits, so a denormal pattern is not `==` zero; sim code
  compares with `ps2_eq`.
- Not yet checked on real hardware: the raw-bit behaviour of `abs.s`,
  `neg.s`, `min.s` and `max.s` comes from `ee-oracle` (min/max from
  ps2autotests); `tools/fpu-probe` can confirm it on a PS2.
- Effect measured with `port-check` on the 1,382 leaf drafts at 1,000 cases:
  no function regressed; the whole workspace test suite still passes,
  including the 684 hardware vectors in `tools/fpu-probe`.
