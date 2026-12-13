# VU1 microprograms: exact maths

This folder documents the VU1 microcode in the retail ELF (SLES_529.50 v1.00). The aim is to write native shaders that match the originals.

Claims are tagged **[read]** (taken from the instructions or the decomp) or **[inferred]**. Slot numbers such as `0x40c280 @0083` are 64-bit instruction slots in micro memory.

Listings are produced locally from your own ELF and are never committed:

```
cargo run -p vu1-dis -- list   "<path>\SLES_529.50"
cargo run -p vu1-dis -- dis    "<path>\SLES_529.50" 0x40c280   # or: all
cargo run -p vu1-dis -- census "<path>\SLES_529.50"
```

## Inventory [read]

- 41 DMA `ref` tags sit at 0x40c280–0x40c500.
- They point to 38 distinct programs, 9,591 instructions in all.
- The other three tags are:
  - two broken stubs (0x40c470 and 0x40c480). Each declares `MPG num=256` but its DMA packet is only one quadword long.
  - one `MSCAL 0`-only tag (0x40c4b0), which re-runs the program already resident.

## Shapes and where they are documented

| shape | programs | doc |
|---|---|---|
| Lit model with a trivial-reject clip test and 2-matrix vertex blending | 0x40c280 (reference), 290, 2a0 (back-face), 300, 2d0/2e0 (single matrix), 3a0, 3b0, 3c0 (debug) | [model-base.md](model-base.md) |
| Model effect passes: two-pass/toon, refraction, specular/env, light-map, plane mask, semi, shadow-map caster | 0x40c2f0, 310, 320, 330, 340, 360, 370, 390, plus 380 (dead) | [model-effects.md](model-effects.md) |
| Full polygon clipping (shared 6-plane Sutherland–Hodgman clipper, output as triangle fans) | 0x40c2b0, 2c0, 350 (model); 400, 410, 450, 460 (stage); 4f0 (blood) | [clipping.md](clipping.md) |
| Prelit stage geometry, with fog, back-face test and up to 4 point lights | 0x40c3d0 (reference), 3e0, 3f0, 420, 430, 440, 490, 4a0, 4e0 (blood) | [stage.md](stage.md) |
| Water grid, particles/sprites, shadow-map receiver (stage[22]) | 0x40c4d0, 0x40c500, 0x40c4c0 | [special.md](special.md) |
| Test runs in the VU1 interpreter: bit-exact reference checks, latency dependence, guard band | all | [verification.md](verification.md) |

## Corrections to the earlier survey (`vu1_timing.md`)

- **The survey said there is no skinning. That is wrong.** Most model programs read two matrix addresses per vertex and blend the matrices column by column.
  - The blend is `M = Ma·wa + Mb·wb`.
  - The weights are 5-bit fields, scaled by `×1/248` after a `<<3`, so effectively `/31`.
  - When the second address is 0, the program uses Ma unweighted.
  - This is **[read]** at 0x40c280 @0050–0072.
- **Stage[22] (0x40c4c0) is reachable.** It is the shadow-map receiver pass. `classSHADOW::shadowmap_draw` sets `vu = 22` (ELF 0x3c2768 `addiu $s5, $zero, 0x16`). Model[16] is its caster counterpart (`vu = 16`, then 20).
- **Stage[2]/[3] evaluate four point lights, not one.** The lights run in parallel lanes. Falloff is `max(0, 1 − d²k²)`. No N·L is used.
- **Water height is a float.** `ITOF0` converts only the grid x/z and the colour bytes. The 7 kicks are one per water type.
- **Further corrections:** the model-effects, stage and special docs list more, for slots 8, 10, 11, 12, 14 and 16 and for stage[10].

## Shared VU1 memory map [read]

The per-frame packet is built by the EE code at 0x14d750 (ELF 0x14d7dc–0x14d810: `BASE 0x1c6`, `OFFSET 0x114`, `ITOP 0x3ee`, `UNPACK V4-32 → 0x3f0`). Each program reads its header through `XITOP`:

| VU1 address | contents |
|---|---|
| 0x3ee.z | per-part alpha / ID |
| 0x3ee.w | fog scale |
| 0x3ef | colour scale, and the XYZF2 fog word |
| 0x3f0 | clip matrix (Wc) |
| 0x3f4 | screen matrix (Ws) |
| 0x3f8 | light colours |
| 0x3fc | light directions or positions |

Joint matrices start at VU address 0, at 4 qwords each. Vertex batches are double-buffered through `XTOP`.

## What the lead checked independently

The five family docs were written by parallel helpers. These points were re-checked against the code:

- The ITOP/BASE/OFFSET packet at ELF 0x14d7dc–0x14d810 (raw EE words).
- The stage[22] selector at ELF 0x3c2768, and the vu 16/20/22 assignments in `c_shadow/3c1be0_shadowmap_draw.cpp`.
- The blending sequence at 0x40c280 @0050–0072.
- The shared clipper: the 101-slot block 0x40c2b0 @0332–0432 appears identically, labels included, in 2c0 @343, 400 @291, 410 @301, 450 @330, 460 @329 and 4f0 @289, and not in 350.
- The four-lane point-light maths at 0x40c420 @0037–0066.

Other claims are as the helpers wrote them and are marked accordingly.

The interpreter has since run every program. Three of them (model[0], stage[0] and stage[2]) were compared bit-exactly with independent implementations of the documented formulas. See [verification.md](verification.md).

## Open questions (all docs)

The interpreter run ([verification.md](verification.md)) settled three of the earlier questions:

- **Flag and Q latency.**
  - Every flag and Q read sits exactly at 4 and 7 cycles.
  - The back-face programs only work if the MAC flag latency is exactly 4.
- **The clip matrix.** Wc is the camera's `prj` matrix. It is a guard band of about ±1600 × ±933 GS units around 2048, with real near and far planes.
- **Formula check.** model[0], stage[0] and stage[2] match the docs bit-exactly on synthetic input.

Still open:

- **Branch forwarding.** The clippers branch on a VI written by the previous instruction. That forwarding is assumed and still needs one PCSX2 or hardware check.
- **Reachability.** No static selector was found for model slots 1, 5, 6, 7, 8, 9, 17 and 19, or for stage slots 10 and 13–20. 0x40c380 is dead.
- **Float model.** As with the EE float model, a bit-exact shader port needs the VU float model validated against hardware or PCSX2.
- **Unchecked programs.** The other 35 programs ran with full coverage, but no reference implementation checks their formulas yet.
