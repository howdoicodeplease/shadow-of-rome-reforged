# VU1 "full clipping" programs

Scope: the eight big programs that clip triangles against the six planes of clip space on VU1 and re-emit the pieces as triangle fans.

| family member | non-clipping sibling | sibling documented in |
|---|---|---|
| 0x40c2b0 (model[3]) | 0x40c280 (model[0]) | `model-base.md` |
| 0x40c2c0 (model[4]) | 0x40c2a0 (model[2]) | `model-base.md` |
| 0x40c350 (model[13]) | 0x40c340 (model[12]) | `model-effects.md` |
| 0x40c400 (stage[4]) | 0x40c3d0 (stage[0]) | `stage.md` |
| 0x40c410 (stage[5]) | 0x40c3e0 (stage[1]) | `stage.md` |
| 0x40c450 (stage[6]) | 0x40c420 (stage[2]) | `stage.md` |
| 0x40c460 (stage[7]) | 0x40c430 (stage[3]) | `stage.md` |
| 0x40c4f0 (blood, crossing) | 0x40c4e0 (blood) | `stage.md` |

Conventions:
- "slot" = instruction index in `/home/user/scratch/vu1/<tag>.txt`. `0x40c2b0 @0341-0389` means slots 341 to 389 of that listing.
- Notation follows `model-base.md` §3.1. Matrices are their four VU qwords (columns) `M[0..3]`. `M·(x,y,z,w)` means `ACC = M[0]*x; ACC += M[1]*y; ACC += M[2]*z; r = ACC + M[3]*w`, in that order unless stated.
- `Wc` = VU 0x3f0..0x3f3 (world→clip), `Ws` = 0x3f4..0x3f7 (world→screen), `V` = 0x102..0x105 (clip→screen, see §2).
- `H` = ITOP = 0x3ee. **[inferred]** Same argument as `model-base.md` §2.1 and `stage.md` §2.1. Also, the stage clipper emits reload VF17, VF26..29 and VF01..04 from *absolute* 0x3ef..0x3f7 (0x40c400 @0453-0462), which are the registers that init loaded from H+1..H+9.
- Every claim is tagged **[read]** (instructions, decomp C++, or ELF bytes) or **[inferred]**.

---

## 1. Program table

| tag | data (qwc) | instr | selected by | condition |
|---|---|---|---|---|
| 0x40c2b0 | 0x40d1e0 (0x119) | 557 | model[3] (table 0x429040) | `classMODEL::parts_tag_link` 0x14ec60 (`c_model/14ec60_parts_tag_link.cpp`). The part is not attr 0x400/0x200/0x100/0x20000/0x80, attr 0x40 is set, `Vu0ViewClipFlagNeg(DAT_004d3ab0, sphere) & 0xf0` is non-zero, attr 0x4 is clear, and attr 0x4000 is clear (0x4000 overrides to slot 18). Applies to both the attr 0x1 (semi) branch and the default branch. **[read]** |
| 0x40c2c0 | 0x40e370 (0x129) | 589 | model[4] | same, with attr 0x4 set. `mAttribute & 0x200000` and `& 0x80` force attr 0x4 on. **[read]** |
| 0x40c350 | 0x411f50 (0x169) | 717 | model[13] | attr 0x20000 (specular3 path), attr 0x40 set, and the same Neg test non-zero. Otherwise model[12]. **[read]** |
| 0x40c400 | 0x415b90 (0x114) | 547 | stage[4] (table 0x455090) | `classSCR::entry` 0x223e30 (`c_scr/223e30_entry.cpp`): part attr 0x40 still set after the Neg test, attr 0x4 clear, `light_hit` = 0. **[read]** |
| 0x40c410 | 0x416cd0 (0x11f) | 569 | stage[5] | as stage[4] with attr 0x4 set **[read]** |
| 0x40c450 | 0x418840 (0x121) | 573 | stage[6] | as stage[4] with `light_hit` = 2 (a point light touches the sphere) **[read]** |
| 0x40c460 | 0x419a50 (0x129) | 590 | stage[7] | as stage[5] with `light_hit` = 2 **[read]** |
| 0x40c4f0 | 0x41d700 (0x110) | 540 | `classSCR_BLOOD::draw` 0x384880 | the smear sphere is not fully outside (`Vu0ViewClipFlag & 0xf0` = 0) and `Vu0ViewClipFlagNeg & 0xf0` ≠ 0 (`c_scrblood/384880_draw.cpp`) **[read]** |

### 1.1 The EE-side sphere tests

Both tests use the 4×4 matrix `P = DAT_004d3ab0` and a sphere (centre c, radius r) (`include/vu0.h`). For each column i = 0..3, `d_i = P[0][i]*c.x + P[1][i]*c.y + P[2][i]*c.z + P[3][i]`.

- `Vu0ViewClipFlag`: sign flag i is set when `r − d_i < 0`, i.e. `d_i > r`. Any set flag means the sphere is entirely beyond plane i, so the part, smear or model is culled. **[read]**
- `Vu0ViewClipFlagNeg`: sign flag i is set when `−r − d_i < 0`, i.e. `d_i > −r`. Any set flag means the sphere is not entirely on the inner side of plane i, so it may cross it and needs a clipping program. **[read]**
- Only sign flags are tested (`& 0xf0`), so `d_i = ±r` exactly counts as "inside". **[read]**
- **[inferred]** The four columns are four plane equations, positive outside. There are four of them, so one of the six clip-space planes, probably far, is not tested. Which four they are, and whether they are the guard-band planes of Wc or the viewport planes, cannot be decided from the decomp. The camera code that fills `DAT_004d3ab0` is not decompiled; it is only read (14 sites, e.g. 0x14f07c, 0x1d4798, 0x3f2d5c). *Update: it is decompiled. `classCAMERA::make_view_mat` (`c_camera/146aa0_make_view_mat.cpp`) builds it as `wclip`, four viewport planes (left, right, top, bottom; no near or far). See verification.md §5* **[read]**.

Where the sphere comes from:
- Model parts: `get_culling_shpere` (`c_model_base/221730_get_culling_shpere.cpp`) computes `centre = Wnmat[mMat_no] · (sphere.xyz, 1)`, with the radius unscaled. It is called only when attr & 0x40. **[read]**
- Stage parts: `pParts->mpSphere` (0x223e30). Stage attr 0x40 comes from parts-table `mAttr & 0x100`, or from the 0x40000000 system mode for semi parts. It is then cleared again when the Neg test is 0 (fully inside). **[read]**
- `c_scr/224d40_clipping.cpp` and `c_scr/224bb0_box_check.cpp` are **not** part of this mechanism. They are whole-part drop tests: a distance test against the camera, and 16 trigger boxes against the player position (`DAT_004e6e60->mPos`). They only set attr 0x8000000 (skip). **[read]**

---

## 2. VU1 data memory used by the family

| VU addr | contents | written by |
|---|---|---|
| 0x000 … | model joint matrices, 4 qw each, addressed directly by per-vertex VI11/VI12 (models only) | `set_first_trans`, see `model-base.md` **[read]** |
| 0x0ea/0x0eb … 0x0ff | register save stack of the clipper (§4.6): 0xee..0xff = VF30..VF13, 0xed = VI02..05, 0xec = VI06..09, 0xeb = VI10..13, and stage/blood only 0xea = VI14, VI15 | the program **[read]** |
| 0x100 | GIFtag `NLOOP=0, EOP=1, NREG=3, REGS=0x412`. This is a null transfer that is XGKICKed twice (§4.5). For model[12/13] it is the same qword. | `make_scis_parts_trans` "Gs" (`c_model_base/2207f0_make_scis_parts_trans.cpp`, UNPACK `0x6c020100`). Blood: `classSCR_BLOOD::init` (`c_scrblood/384c20_init.cpp`). model[13]: `make_specular_parts_trans3` (UNPACK `0x6c070100`). **[read]** |
| 0x101 | **Prim0**: GIFtag `EOP=1, PRE=1, PRIM = mc0 & 0x7ff, NREG=3, REGS=0x412`. The front-ends of all members except model[13] use it as the high part of the batch output tag. model[13] gets `EOP=1, PRE=0` here instead. | same **[read]** |
| 0x102 … 0x105 | **V** = `DAT_004d38f0`, the matrix that maps clipper output (clip space) to screen | "Scis" ref, UNPACK `0x6c040102` (model, stage); blood init; specular3 (`pRpt+192`) **[read]** |
| 0x106 | **Prim1**: GIFtag `EOP=1, PRE=1, PRIM = (mc0 & 0x7df) \| 1, NREG=3, REGS=0x412`, the tag of a clipped polygon. model[13] gets `PRE=0, EOP=0` here. | "Gs2" ref, UNPACK `0x6c010106` **[read]** |
| 0x107 … ≤0x14c | GIF packet of one clipped polygon (built by the emit, §4.5) | program **[read]** |
| 0x153 … 0x17a | polygon buffer A, 40 qw | program **[read]** |
| 0x17b … 0x1a2 | polygon buffer B, 40 qw | program **[read]** |
| 0x1aa … 0x1ad | Lc' = Lc × (0x3ef.xyz, 128) (models) or Lc × 0x3ef (stage) spilled to memory, because VF05..VF11 are needed for clip history (model[13], stage[6], stage[7]) | init (0x40c350 @0023-0026, 0x40c450 @0020-0023, 0x40c460 @0017-0020) **[read]** |
| 0x1ae … 0x1bb | model[12/13] only: two 7-qword A+D blocks (env-plus). Qword +6 of each block is the PRIM register write. | `tag_make` UNPACK `0x6c0e01ae`; layout from `c_model/150e70_set_group_env_plus_def.cpp` and `c_model_base/21eff0_make_specular_parts_trans3.cpp` **[read]** |
| 0x1bf … 0x1c5 and 0x2d3 … 0x2d9 | 7 qw immediately before each batch buffer: input copies of the previous batch's last two vertices (§3.3) | program **[read]** (BASE/OFFSET values from `model-base.md`/`stage.md`) |
| 0x1c6 … / 0x2da … | batch double buffers (BASE 0x1c6, OFFSET 0x114) | frame packet, see `stage.md` §2.1 |
| 0x3e7 … 0x3ec | model[13] only: 0x3e7 = second-pass RGBA (V4-8 USN); 0x3e8..0x3ea = `DAT_004d39b0` rows 0..2; 0x3eb = half vector H; 0x3ec.w = rate | `make_specular_parts_trans3` UNPACK `0x6e0143e7` and `0x6c0503e8` **[read]** |
| 0x3ee | .z = vertex alpha (part ID or fog-derived byte, \| 0x80). .w = fog scale (stage). | see `model-base.md` / `stage.md` |
| 0x3ef | (128.0, 128.0, 128.0, int 0xff0) | per part |
| 0x3f0 … 0x3f3 | Wc | frame packet / `classSCR::entry` / blood (`DAT_004d3610[wb]`, UNPACK `0x6c0803f0`) |
| 0x3f4 … 0x3f7 | Ws | same |
| 0x3f8 … 0x3fb | Lc | first trans |
| 0x3fc … 0x3ff | Lv (models: directional; stage[6/7]: point-light x, y, z rows and falloff row) | first trans |

PRIM values **[read]**:
- `mc0` is `MD_PARTS_WORK+0xc0`, the data word of the PRIM A+D in the part env block. For models it is `penv.zbuf.data = 0x3c` (the decomp field names are shifted; `c_model/151130_get_env_work.cpp`). That is TRISTRIP, IIP, TME, FGE.
- So Prim0 = 0x3c, and **Prim1 = 0x1d = TRIFAN, IIP, TME, FGE cleared**. ABE, AA1, FST, CTXT and FIX are kept.
- Blood: PRIM data = 124 = 0x7c, so Prim1 = 0x5d (fan, ABE kept, FGE cleared) (`c_scrblood/384c20_init.cpp`).
- **[inferred]** Stage parts carry PRIM 0x3c as well (`stage.md` §2.3), so the same Prim1 = 0x1d applies. The SCR `MD_PARTS_WORK` layout at +0xc0 was not checked independently.
- model[13] does not use Prim0/Prim1. Its emit takes the PRIM from the A+D blocks and adds 1 (strip→fan); FGE is not touched (§6.3).

Input vertex formats (4 qw per vertex at `TOP+1+4k`):
- Models: q0 = pos.xyz + w = VU address of matrix A; q1 = normal.xyz + w = address of matrix B; q2 = u, v (u16); q3 = h-word V4-5 expansion: x = weight A, y = weight B, z = flags (0x10 no-kick, 0x08 winding parity). See `model-base.md` §2.3.
- Stage and blood: q0 = pos; q1 = normal (unused); q2 = u, v (u16); q3 = r, g, b, f. f bit 1 = no-kick, f bit 0 = parity (stage[5]/[7]). See `stage.md` §2.4.
- Blood also outputs q3.w as the vertex alpha (§7.5).

---

## 3. Common front-end structure (all eight)

### 3.1 Clip-space history and the per-triangle test

Every member keeps the clip-space positions of the last three vertices in a shift register **[read]**:
- `VF05 ← VF06; VF06 ← VF07; VF07 = Wc·(pw.xyz, 1)`. For example 0x40c2b0 @0074-0078 (MOVEs in the lower slot, `MADDw VF07` in the upper).
- pw is the world position (models: after the matrix blend) or the input position (stage, blood).

It then runs three clip tests per vertex: `CLIPw.xyz VF05, VF05w`, `CLIPw.xyz VF06, VF06w`, `CLIPw.xyz VF07, VF07w` (0x40c2b0 @0084-0086).

- The non-clipping siblings do one CLIP per vertex and let the flag register accumulate.
- **[inferred]** The clipper's own CLIPs (§4.3) clobber the flag register. Re-clipping all three vertices every time makes the last 18 flag bits (newest = bits 0-5 = VF07) always belong to the current triangle (n−2, n−1, n).

The decision is identical in structure everywhere **[read]**:

```
outside = FCAND(0x03ffff)             // any of the 18 bits: some vertex of the triangle is outside some plane
VI05    = (flags & NOKICK) + outside  // NOKICK = 0x10 (model) / 0x2 (stage, blood)
VI05   |= backface ? 0x20 : 0         // model[4], stage[5], stage[7] only (§5)
if VI05 == 0:                keep the vertex as is (triangle drawn by the strip)
elif (VI05 & MASK) == 1:     go to the clip dispatcher   // MASK = 0x11 (model) / 0x3 (stage, blood)
else:                        set ADC on the vertex (XYZF2.w = VI04 | 0x8000)
```

| member | decision slots | dispatcher | ADC store ("L_adc") |
|---|---|---|---|
| 0x40c2b0 | @0090-0098 | @0153-0178 | @0100 |
| 0x40c2c0 | @0085-0106 | @0161-0189 | @0108 |
| 0x40c350 | @0136-0146 | @0251-0277 | @0148-0149 (both passes) |
| 0x40c400 | @0045-0056 | @0111-0137 | @0057 |
| 0x40c410 | @0047-0065 | @0120-0147 | @0066 |
| 0x40c450 | @0076-0089 | @0149-0176 | @0090 |
| 0x40c460 | @0071-0087 | @0147-0175 | @0088 |
| 0x40c4f0 | @0045-0054 | @0109-0135 | @0055 |

Consequences:
- A no-kick vertex is never clipped.
- A back-facing triangle that is fully inside is culled with ADC.
- A back-facing triangle that is partly outside **is still sent to the clipper**: (0x20 | 1) & MASK = 1. The clipper's emit repeats the facing test on the clipped polygon (§5). **[read]**

### 3.2 The dispatcher

The dispatcher is the same sequence in all members, apart from branch offsets and a few register resets **[read]**.

Trivial reject. Six `FCOR`s, each followed by `IBNE VI01 → L_adc`. `FCOR` gives 1 when every bit outside the mask is set:

| order | mask | bits required (vertex n, n−1, n−2) | meaning |
|---|---|---|---|
| 1 | 0xff7df7 | 3, 9, 15 | all three below −y |
| 2 | 0xffbefb | 2, 8, 14 | all three above +y |
| 3 | 0xffdf7d | 1, 7, 13 | all three beyond −x |
| 4 | 0xffefbe | 0, 6, 12 | all three beyond +x |
| 5 | 0xfdf7df | 5, 11, 17 | all three beyond −z |
| 6 | 0xfefbef | 4, 10, 16 | all three beyond +z |

A trivially rejected triangle only gets ADC.

Otherwise:
- `VI14 = 0x100`.
- `BAL VI01, save`.
- Some members set extra inputs here (model[4], stage[5], stage[7]: `VI13 = parity`).
- `BAL VI15, clipper`.
- `BAL VI01, restore`.
- Register re-inits: model[4] `VI13 = 0x10`; stage[6]/[7] `VI14 = 0x7fff`. These are needed because those registers serve as constants and the save/restore stores the stack pointer value of VI14.
- `B L_adc`.

**So the strip vertex always gets ADC.** The strip itself skips triangle (n−2, n−1, n), but the vertex still enters the GS vertex queue, so later strip triangles are unaffected. The visible part of the triangle comes only from the clipper's own packet.

**[read]** The clipped polygon is XGKICKed immediately (mid-batch), and the batch's strip packet is kicked only after the loop. **[inferred]** So clipped pieces reach the GS *before* the unclipped triangles of the same batch, which matters for blending order.

In 0x40c2b0 the `B L0100` at @0178 has slot @0179 (the first clipper instruction `IADDIU VI09, VI00, 0x153`) as its delay slot. This is harmless: VI09 is reloaded before use. **[read]**

### 3.3 Batch continuation (two-vertex overlap)

All members support strips that continue across batches **[read]**.

The first batch after init runs a "first batch" path, for example 0x40c2b0 @0024-0035:
- VF18 = [0x101].
- Output tag at `VI02 = TOP+1+4N` = Prim0 with its x word replaced by the input tag's x (NLOOP | EOP<<15, `ISW.x`).

After the batch's `XGKICK; [E]`, every following MSCNT enters the continuation path (0x40c2b0 @0104-0152, 0x40c400 @0061-0110, and similar):
1. Before the kick, the last two vertices' **input** qwords (8 qw) are kept in registers. After the next XTOP they are stored at `TOP−7 … TOP`. TOP's own x word has already been read.
2. Output tag: Prim0 with x = input x + 2.
3. The previous batch's last two **output** vertices (6 qw at old VI08−6 … −1) are copied to `VI02+1 …`. The output cursor starts after them.
4. Matrix registers clobbered by the continuation path are reloaded, and the loop is entered without a prologue. The clip history VF05..VF07 (and VF09..11, VF15/16, VF22/23 or VF27/28 where present) survive across `[E]`.

Why: the clipper reads the colours of vertices n−1 and n−2 from the output area and their ST from the input area (§4.2), so both must still exist for the first two vertices of a new batch. **[inferred]**

- **[inferred]** Size check: with 24 vertices (model) the buffer holds 1 + 96 + 1 + 6 + 72 = 176 qw < OFFSET 0x114.
- **[inferred]** The 7 qw written before TOP fall in 0x1bf..0x1c5, which is free between 0x1bb and 0x1c6 (even with model[13]'s 0x1ae..0x1bb), and in 0x2d3..0x2d9, the unused tail of buffer A.
- The non-clipping siblings 0x40c280, 0x40c2a0, 0x40c3d0, 0x40c3e0, 0x40c420, 0x40c430 and 0x40c4e0 have no continuation path. 0x40c340 has the output copy but no input copy.

---

## 4. The shared clipper

### 4.1 Layout and identity across programs

Slot ranges (inclusive) **[read]**:

| tag | front-end | dispatcher | clipper driver | copy-record sub | edge sub | intersect sub | emit sub | save sub | restore sub |
|---|---|---|---|---|---|---|---|---|---|
| 0x40c2b0 | 0000-0152 | 0153-0178 | 0179-0331 | 0332-0340 | 0341-0389 | 0390-0432 | 0433-0484 | 0485-0520 | 0521-0556 |
| 0x40c2c0 | 0000-0160 | 0161-0189 | 0190-0342 | 0343-0351 | 0352-0400 | 0401-0443 | 0444-0516 | 0517-0552 | 0553-0588 |
| 0x40c350 | 0000-0250 | 0251-0277 | 0278-0440 | 0441-0450 | 0451-0503 | 0504-0547 | 0548-0644 | 0645-0680 | 0681-0716 |
| 0x40c400 | 0000-0110 | 0111-0137 | 0138-0290 | 0291-0299 | 0300-0348 | 0349-0391 | 0392-0465 | 0466-0504 | 0505-0546 |
| 0x40c410 | 0000-0119 | 0120-0147 | 0148-0300 | 0301-0309 | 0310-0358 | 0359-0401 | 0402-0490 | 0491-0529 | 0530-0568 |
| 0x40c450 | 0000-0148 | 0149-0176 | 0177-0329 | 0330-0338 | 0339-0387 | 0388-0430 | 0431-0491 | 0492-0530 | 0531-0572 |
| 0x40c460 | 0000-0146 | 0147-0175 | 0176-0328 | 0329-0337 | 0338-0386 | 0387-0429 | 0430-0508 | 0509-0547 | 0548-0589 |
| 0x40c4f0 | 0000-0108 | 0109-0135 | 0136-0288 | 0289-0297 | 0298-0346 | 0347-0389 | 0390-0458 | 0459-0497 | 0498-0539 |

Byte comparison of the 64-bit instruction words, taken from the ELF via the MPG chunk addresses **[read]**:
- **copy + edge + intersect** (101 instructions, e.g. 0x40c2b0 @0332-0432) are **byte-identical in all seven 3-qword-record programs**: 2b0, 2c0, 400, 410, 450, 460, 4f0. model[13] has its own 4-qword-record version (0x40c350 @0441-0547, 107 instructions).
- **driver**: bytes are identical in 400 = 410 = 4f0, and in 450 = 460. 2b0, 2c0 and 350 each differ. The six clipping passes are the same text in all eight. Only the record-building prologue (§4.2) differs (register names, where colours come from) and, in model[13], the 4th record qword.
- **save**: identical within {2b0, 2c0, 350} and within {400, 410, 450, 460, 4f0}. The stage/blood version also saves VI14 and VI15.
- **restore**: {2b0, 2c0, 350} identical; {400, 450, 460, 4f0} identical; 410 = the same minus three NOPs (scheduling only).
- **emit**: different in every program (§4.5, §6, §7).
- Normalised-text diff confirms the same groupings. Command: `python3 seg.py <listing> a b` (strips slot numbers, rebases labels), then `diff`.

### 4.2 Driver part 1: building the input polygon

0x40c2b0 @0179-0204; the others are equivalent **[read]**.

The triangle (n−2, n−1, n) becomes a closed list of four records (vertex 0 repeated), written at buffer A = 0x153. A record is 3 qw (4 in model[13]):

| record qword | contents | source |
|---|---|---|
| +0 | clip-space position (x, y, z, w), float | VF05 / VF06 / VF07 |
| +1 | colour (r, g, b, a) as float | models and stage[6/7]: `ITOF0` of the **output** RGBAQ qword (−5, −2, +1 relative to VI08, the current output vertex), so already clamped and truncated colour, a = alpha int. Stage[4/5] and blood: `ITOF0` of the **input** q3 (−9, −5, −1 relative to VI03 = current input + 4), so a = flag byte (stage) or alpha/flag byte (blood). |
| +2 | (s, t, z, w) = `ITOF12.xyzw` of input q2 (−10, −6, −2 relative to VI03) | all |
| +3 | model[13] only: unprojected env UV `(0.5 + e.x, 0.5 + e.y, 1, 0)` | VF09 / VF10 / VF11 (§6.3) |

Polygon order is v(n−2), v(n−1), v(n), v(n−2). That is the strip triangle's own vertex order, independent of strip parity.

### 4.3 Driver part 2: six Sutherland–Hodgman passes

**[read]** 0x40c2b0 @0198-0329. Per pass the driver sets:
- VI05 = flag bit of the plane for the *first* edge vertex (bit 6+k).
- VI06 = flag bit for the *second* edge vertex (bit k).
- VI07 = component index.
- VF30.x = s, the plane sign: `SUBw.x VF30, VF00, VF00w` = −1 or `ADDw.x` = +1.
- VI08 = source buffer, VI09 = destination buffer.
- VI10 = vertex count, VI11 = 0.

| pass | slots (2b0) | VI05 / VI06 | plane | component (VI07) | s | src → dst |
|---|---|---|---|---|---|---|
| 1 | @0198-0218 | 0x800 / 0x20 | −z: z < −\|w\| | 2 | −1 | A → B (count 3) |
| 2 | @0219-0239 | 0x400 / 0x10 | +z | 2 | +1 | B → A |
| 3 | @0240-0260 | 0x080 / 0x02 | −x | 0 | −1 | A → B |
| 4 | @0261-0281 | 0x040 / 0x01 | +x | 0 | +1 | B → A |
| 5 | @0282-0302 | 0x200 / 0x08 | −y | 1 | −1 | A → B |
| 6 | @0303-0323 | 0x100 / 0x04 | +y | 1 | +1 | B → A |

**Plane order: −z, +z, −x, +x, −y, +y.** This differs from the trivial-reject order −y, +y, −x, +x, −z, +z.

Each pass does the following **[read]**:
1. Preload record 0 into VF21..23 (VF21..24 in model[13]).
2. Call the edge sub VI10 times.
3. Call the copy sub, which appends a copy of the first output record to close the list.
4. If VI11 (the output count) is 0, return at once (`JR VI15`, @0330). Nothing is drawn and the emit's sync kicks do not happen.
5. The new count is VI11.
6. After pass 6, the final polygon is in buffer A (0x153) and the driver calls the emit with VI08 = 0x153, VI10 = count (@0324-0329).

Edge sub, 0x40c2b0 @0341-0389 **[read]**:
- P = current record. It is copied with `ADDx.xyzw VF17..19, VF21..23, VF00x`, i.e. `+0.0`.
- Q = next record, loaded into VF21..23 by LQI.
- `CLIPw.xyz P.pos, P.pos.w; CLIPw.xyz Q.pos, Q.pos.w; FCGET` gives P flags in bits 6-11 and Q flags in bits 0-5.

```
if P outside (bit VI05):
    if Q inside:  I = intersect(P,Q); emit I              ; count += 1
    else:         emit nothing
else:
    if Q outside: I = intersect(P,Q); emit P, then I      ; count += 2
    else:         emit P                                  ; count += 1
```

Inside/outside comes from the hardware CLIP, i.e. against **±|w|** of each vertex's own w.

Intersect sub, 0x40c2b0 @0390-0432, in instruction order **[read]**:

```
dPv = P.pos - (s*P.w)       // MULx.w VF25.w = P.w*s ; SUBw.xyzw VF25 = P.pos - VF25.w  (all lanes)
dQv = Q.pos - (s*Q.w)       // same for Q
rotate dPv, dQv left VI07 times with MR32 so component c lands in x
dP = dPv.x ; dQ = dQv.x
q  = dP / (dQ - dP)         // SUB.xyz VF27 = dQv - dPv ; DIV Q, VF25x, VF27x
t  = |q|                    // ADDq.x VF29.x = 0 + Q ; ABS.x
I.pos = (Q.pos - P.pos) * t + P.pos      // SUB, MULx, ADD - three separately rounded ops, xyzw
I.col = (Q.col - P.col) * t + P.col      // same, xyzw
I.st  = (Q.st  - P.st ) * t + P.st       // same, xyzw
I.env = (Q.env - P.env) * t + P.env      // model[13] only (0x40c350 @0535-0545)
```

So the plane is `pos[c] = s·w`, and t is the parameter measured from P, the first vertex of the directed edge. Since dP and dQ have opposite signs, |dP/(dQ−dP)| = dP/(dP−dQ) ∈ [0, 1].

Further notes:
- All attributes are interpolated **linearly in homogeneous clip space**, before any division. That is perspective-correct with respect to the original triangle. **[inferred]**
- The colour includes w, the alpha or flag byte, which only blood uses (§7.5). ST includes the unused z and w lanes.
- **[inferred]** For w > 0 the CLIP test (±|w|) and the plane `s·w` agree. For a vertex with w < 0 they disagree: e.g. for +x, CLIP tests x > −w while the plane is x = w. The −z pass runs first, presumably so that points behind the eye are removed by the near plane before x and y are clipped. Whether Wc guarantees that every w < 0 point is flagged −z depends on the Wc z mapping, which is unknown (§10).
- Maximum polygon size: 3 + 6 = 9 vertices + 1 closing copy = 10 records = 30 qw (40 qw for model[13]). That fits the 40-qw buffers exactly in the model[13] case. **[inferred]**
- The DIV latency (7) is padded with NOPs (@0409 → @0416). **[read]**

### 4.4 Copy-record sub

0x40c2b0 @0332-0340 **[read]**: copies record [VI08] (3 or 4 qw) to [VI09++]. It is used to close each pass's output list.

### 4.5 Emit (common skeleton; per-program differences in §5-§7)

0x40c2b0 @0433-0483 **[read]**:

1. `XGKICK 0x100`, two NOPs, `XGKICK 0x100` again: two kicks of the null GIFtag at 0x100.
   - **[inferred]** This is a synchronisation idiom. XGKICK stalls while a previous transfer is in progress, so after the second kick every earlier transfer is finished: the batch packet of the other buffer, and the previous clipped polygon at 0x106/0x107. Only then is 0x107.. overwritten.
2. `[0x106].x = count | 0x8000` (`ISW.x`: NLOOP + EOP; the rest of the tag stays Prim1, PRE=1).
3. VF01..04 = V (0x102..0x105). Output cursor = 0x107.
4. Per record (3 qw in, 3 qw out):

```
p  = record.pos (xyzw)
cl = record.col.xyz                           // LQ.xyz, VF30.w keeps alpha from MFIR (model) – see per program
st = (record.st.x, record.st.y, 1, 0)         // LQ.xy then MR32.zw VF21, VF00
s  = V·p   (ACC = V[0]*p.x; += V[1]*p.y; += V[2]*p.z; s = ACC + V[3]*p.w)   // uses the real w
Q  = 1 / s.w
XYZ  = ftoi4(s.xyz * Q)                       // MULq.xyz then FTOI4
STQ  = (st.x*Q, st.y*Q, Q, 0)                 // MULq.xyz (w stays 0)
RGBA = (ftoi0(cl.r), ftoi0(cl.g), ftoi0(cl.b), alpha)
store STQ, RGBA, XYZF2 (w = per program)
```

5. `XGKICK 0x106`, then return.

The output is **one GIF packet per clipped triangle**: PRE=1 with Prim1 (TRIFAN), NLOOP = vertex count, then ST/RGBAQ/XYZF2 per vertex, in polygon order. The fan's first vertex is the first record of the final buffer. **[read]**

Screen positions of clipped vertices are `V·(Wc·pw)`, not `Ws·pw` as for unclipped vertices. **[inferred]** V is meant to equal Ws·Wc⁻¹; the two paths can differ by float rounding.

### 4.6 Save / restore

**[read]** 0x40c2b0 @0485-0556; 0x40c400 @0466-0546.
- `SQD` stores VF13..VF30 at 0xff, 0xfe, … 0xee.
- `ISWR` stores VI02..05 at 0xed, VI06..09 at 0xec, VI10..13 at 0xeb.
- Stage and blood also store VI14 and VI15 at 0xea.
- Restore is the mirror. In stage/blood it first reloads VI14 from (VI14). That value is the stack pointer itself, so the load order does not matter.

What is **not** preserved:
- VF01..VF12 and VF31. Clipper and emit write only VF01..04 (emit) and VF13..VF30.
- ACC, Q, I, and the clip/MAC/status flags.

Every member was checked to:
- reload VF01..04 when its front-end keeps something there. Models reload Ws/Lv per vertex anyway; stage[4]/[5]/blood reload them at the end of the emit (0x40c400 @0453-0462). stage[6]/[7] use VF26..29 for V in the emit instead.
- finish every ACC chain before the dispatcher.
- issue the next `DIV` after the return. **[read]**

---

## 5. Back-face variants (model[4], stage[5], stage[7])

Front-end test: the same as the sibling's (cross product of screen-space float positions after `MULq`, before FTOI4) **[read]**:

```
a = v[n-1] - v[n];  b = v[n-2] - v[n]
z = (a × b).z                               // OPMULA.xyz ACC, a, b ; OPMSUB.xyz VF00, b, a
neg = MAC sign flag of z (FMAND 0x20)
cull = parity ? neg : !neg                  // parity = flags & 0x08 (model) / & 0x01 (stage)
```

- Slots: 0x40c2c0 @0087-0099 (a = VF18, b = VF20); 0x40c410 @0045-0057; 0x40c460 @0063-0075.
- `cull` contributes 0x20 to VI05 (§3.1).
- **[inferred]** For triangles with a vertex at w ≤ 0 these screen positions are meaningless. That is why outside-and-back-facing triangles are deferred to the clipper rather than culled.

Emit test **[read]**: 0x40c2c0 @0464-0516, 0x40c410 @0424-0490, 0x40c460 @0430-0508.
- VI11 counts the emitted vertices from 3.
- At the third vertex, the same cross product is taken on the fan's first triangle (v0, v1, v2) of the clipped polygon (screen floats before FTOI4), with VI13 = the parity flag of strip vertex n (set by the dispatcher).
- If the triangle is back-facing, the emit **returns without kicking**: the whole polygon is dropped. The stage variants still reload VF01..04 etc.
- Otherwise it continues and kicks.
- History registers: model[4] VF22/VF23 ← VF24 (pre-FTOI4 screen); stage VF16/VF15 ← VF25 (pre-FTOI4 screen, after `MINIz.w`).

**[inferred]** A clipped polygon keeps the source triangle's winding, so the fan's first triangle has the same orientation sense as the strip triangle. A degenerate first fan triangle (zero area) is classified only by the sign flag of 0.

Extra quirk in model[4] **[read]**: the emit uses `FTOI4.xyzw VF25, VF24` (@0487). VF24.w holds the raw integer 0xff0 from `LQ.w VF24, 1007`. As a float that is a denormal, so **[inferred]** VU flushes it to 0 and FTOI4 gives 0. The XYZF2 w word of clipped model[4] vertices is then 0 (F = 0, ADC = 0), whereas model[3] writes 0xff0. With FGE cleared by Prim1 this has no visible effect.

---

## 6. Model front-ends as diffs

### 6.1 model[3] 0x40c2b0 vs model[0] 0x40c280

**[read]**:

| aspect | 0x40c280 | 0x40c2b0 |
|---|---|---|
| init | @0000-0030. VF01..04 = Ws, VF05..08 = Lv and VF26..29 = Wc are kept in registers. Alpha from `1006(VI00)`. | @0000-0023. Only VF26..29 = Wc (from H+2) and VF09..12 = Lc' are kept. Alpha from `ILW.z 0(XITOP)` = 0x3ee.z. VF24 = 0x3ef (w = 0xff0). VI13 = 0x10. VI04 = 0x3ef.w \| 0x8000. |
| batch tag | input GIFtag copied as is (@0033-0040) | Prim0 [0x101] with x = input x (@0024-0035) |
| Ws, Lv | registers | reloaded per vertex from 0x3f4..0x3f7 / 0x3fc..0x3ff into VF01..04 (@0062-0069), because VF05..07 are now clip history |
| clip test | one `CLIPw VF30` per vertex (@0106) | history + 3 CLIPs (@0074-0075, @0084-0086) |
| reject | any vertex outside → ADC | → dispatcher (§3) |
| continuation | none | @0104-0152 |

Per-vertex maths: identical formulas and operation order for the blend, normal, position, light terms (`MAX` 0), colour (ambient term first, `MINI` 255), Ws, Q, ST and XYZ. Mapping (2b0 slots):
- blend @0047-0058 (wx, wy via `ITOF0.xy` + `MULw.xy`: only x and y are converted, 280 does xyz; no effect)
- normal @0063-0065
- position @0059-0062
- Ws @0066-0069
- Lv @0070-0073 then `MAX` @0077
- colour @0079-0083 (`MADDz.xyz`) then `MINI.xyz` @0087 and `FTOI0.xyz` @0091
- Q @0073
- XYZ @0080/@0089
- ST @0046/@0070/@0088

The colour lands in VF30, whose w holds the alpha integer from init (`MFIR.w`, @0018); 280 uses VF22→VF23.

**[inferred]** For vertices that are not clipped, the RGBAQ/ST/XYZF2 words are bit-identical to 0x40c280's.

Emit specifics (@0440-0444):
- alpha = `ILW.z 1006` → `MFIR.w VF30` (same 0x3ee.z alpha as the strip).
- XYZF2.w = `LQ.w VF24, 1007` = 0xff0.
- The clipper colour input is the truncated output colour (ITOF0(FTOI0(min(c, 255)))).

### 6.2 model[4] 0x40c2c0 vs model[2] 0x40c2a0

As §6.1, plus:
- The back-face computation is the same as 0x40c2a0 @0111-0123, here at 0x40c2c0 @0087-0099. It uses VF22/VF23 history and parity VI09 = flags & 8 (@0072). It is OR-ed into VI05 *before* the `& 0x11` test (@0100), so back-facing outside triangles reach the clipper (§3.1, §5).
- Dispatcher extras: `VI13 = VI09` before `BAL VI15` (@0182); `VI13 = 0x10` restored after (@0187).
- VI14 is used both as compare constant 1 (@0092) and as the stack pointer; it is reset to 8 in the loop branch's delay slot (@0111).
- Driver prologue: the same as 2b0 but with ST in VF21..23 instead of VF22..24 (byte-different, same values).
- Emit: §5, including the FTOI4.xyzw quirk.

### 6.3 model[13] 0x40c350 vs model[12] 0x40c340

0x40c340 is a two-pass program: a base pass plus an environment/reflection pass with generated UVs, in one XGKICK (`model-effects.md`). **[read]** differences:

- **Init** (@0000-0028): Lc' = Lc × (0x3ef.xyz, 128) is computed into VF01..04 and **stored to 0x1aa..0x1ad** (@0019-0026), instead of being kept in VF09..12. Ws and Lv are not kept in registers.
- **Per vertex:**
  - Lv is reloaded into VF01..04 (@0099-0102), then Ws (@0103-0106), then Lc' from 0x1aa (@0111-0114). The ACC order of the light terms and the colour is unchanged (`Lc'[3]*d.w` first).
  - The R rows (0x3e8..0x3ea) and H (0x3eb) are reloaded into VF13..16 every vertex (@0107-0110), as in 340.
- **Env UV:** computed exactly as in 340:
  - `e = (R·n' + (0,0,0,1)) × H`
  - `uv = 0.5 + e.xy * rate`, where rate = 0x3ec.w → VF31.z
  - `ADDAi.xy` with I = 0.5, then `MADDz.xy` (@0113-0128).
  - The result is kept unprojected in a history VF09 ← VF10 ← VF11 = (u, v, 1, 0) (@0118-0119, @0127-0128). The pass-2 ST is `VF22 = VF11 * Q` (@0135).
- **Clip:** history VF05..07 and 3 CLIPs (@0120-0132). Dispatcher @0251-0277.
- **Continuation** (@0153-0249): adds the 8-qword input copy (@0153-0160, @0168-0175) to 340's existing two-pass output copy.
- **Clipper:** 4-qword records (§4.2). Record +3 = VF09/VF10/VF11.
  - copy sub +1 LQ/SQ (@0441-0450)
  - edge sub copies VF24 → VF20 and stores it (@0451-0503)
  - intersect interpolates the 4th qword (@0535-0545)
- **Emit** (@0548-0644) builds a two-pass fan packet at 0x107:
  1. 7 qw copied from 0x1ae..0x1b4, with qword +6 (the PRIM A+D data) incremented by 1 (`ILW.x VI06, 6(VI05)`; +1; `MFIR.x VF19`). Then the pass-1 tag = [0x106] with x = count (`MFIR.x`: NLOOP = count, **EOP = 0**). Then 3 qw per vertex:
     - STQ = (s, t, 1)·Q
     - RGBA = ftoi0(col.rgb), alpha = 0x3ee.z
     - XYZF2 = ftoi4(V·p / w'), w word = 0x3ef.w
  2. 7 qw from 0x1b5..0x1bb, again with PRIM+1. Then the pass-2 tag = [0x101] with x = count | 0x8000. Then 3 qw per vertex:
     - STQ = (u, v, 1)·Q
     - RGBA = raw [0x3e7]
     - XYZF2 = the same as pass 1
  3. One `XGKICK 0x107` (@0640).
- **[read]** PRIM+1 turns the strip PRIM (0x3c, and 0x7c for the ABE pass-2 block) into a fan (0x3d / 0x7d). **FGE is kept** in this program, unlike the Prim1 path. Since the model XYZF2 w word is 0xff0 (F = 255), fog has no effect either way. **[inferred]**
- Size: 0x107 + 8 + 27 + 8 + 27 = 0x14d < 0x153. **[read]/[inferred]**

---

## 7. Stage and blood front-ends as diffs

Common to all five:
- The init reads H..H+9 as the sibling does: VF31 = H with VF31.z overwritten by 255; VF17 = H+1; VF26..29 = Wc; VF01..04 = Ws.
- `VI15 = 0x7fff` (stage[4]/[5]/blood) or `VI14 = 0x7fff` (stage[6]/[7]) is a constant.
- VI13 = 2 (no-kick mask), VI12 = 1 (parity / compare constant), VI11 = 0x8000 (ADC).
- Fog, `F = min(fs * s.z / s.w, 255)` via `MULz.w` and `MINIz.w`, then `FTOI4.xyzw`, is the same as in the siblings; so are the ST and colour. **[read]**

### 7.1 stage[4] 0x40c400 vs stage[0] 0x40c3d0

**[read]**:
- Init @0000-0017: the same loads. Alpha via `ILWR.z (XITOP)` instead of `ILW.z 1006`.
- First batch @0018-0035: tag = Prim0 with input x.
- Loop @0036-0060: maths and order are as 3d0 @0039-0058:
  - `Ws·p` with `MULAw Ws[3]` first
  - Wc·p
  - `VF20.w = fs*s.z`
  - `MULq.xyzw`, `MINIz.w`, `FTOI4.xyzw`
  - ST `ITOF12.xy` × Q
  - colour = input q3.xyz with w = alpha
  - ADC word = `MTIR(XYZF2.w) | 0x8000`
- The single `CLIPw VF21` is replaced by the history and 3 CLIPs (@0036-0037, @0041-0043).
- Continuation @0061-0110. Dispatcher @0111-0137.
- Clipper colour comes from **input** q3 (no lighting).
- Emit @0392-0465:
  - The same skeleton, with per-vertex fog recomputed from V·p (`VF25.w = fs*s.z` after the DIV, `MULq.xyzw`, `MINIz.w`, `FTOI4.xyzw`).
  - alpha = 0x3ee.z.
  - Then VF17, VF26..29 and VF01..04 are reloaded from 0x3ef..0x3f7.
- **Prim1 clears FGE**, so the fog that this emit computes is ignored by the GS. **[read]**, EE side `make_scis_parts_trans`. **[inferred]** Visible effect: clipped stage triangles are drawn unfogged. That is noticeable in fogged scenes for large polygons crossing the side planes, and negligible at the near plane.

### 7.2 stage[5] 0x40c410 vs stage[1] 0x40c3e0

As §7.1, plus the back-face test of 3e0 (@0055-0067 there; here @0045-0057). Parity VI09 = f & 1 (@0040). Dispatcher passes VI13 = VI09 (@0141). Emit facing test (§5).

### 7.3 stage[6] 0x40c450 vs stage[2] 0x40c420 (point light)

**[read]**:
- In 420, Lv lives in VF05..08 and Lc×0x3ef in VF09..12.
- In 450, Lc×0x3ef is stored at 0x1aa..0x1ad (@0016-0023), and VF09..12 alternate per vertex between Lv (0x3fc..0x3ff, @0037-0040, @0066-0069) and Lc×0x3ef (0x1aa.., @0062-0065).
- The arithmetic is unchanged:
  - `dl = Lv[0..2] − p.{x,y,z}` (SUBx/y/z)
  - `d² = dl.x² + dl.y² + dl.z²` (MULA, MADDA, MADD)
  - `a = max((1,1,1,1) − d² * Lv[3], 0)` (`ADDAw`+`MULAw.w` build ACC = 1, then `MSUB`, `MAX`)
  - `c = 1*q3.rgb + Lc'[0]*a.x + Lc'[1]*a.y + Lc'[2]*a.z + Lc'[3]*a.w` (`MULAw` of the prelit colour first)
  - `c = min(max(c, 0), 255)`, `FTOI0`
  - See `stage.md` for the meaning.
- Clipper colour = the **output** colour (lit, truncated).
- Emit @0431-0491: V is in VF26..29 (no VF01..04 reload needed); fog is as in §7.1.
- `VI14 = 0x7fff` is restored after the call (@0174).

### 7.4 stage[7] 0x40c460 vs stage[3] 0x40c430

Point light as §7.3 (VF13..15 = Lv − p, Lc' at 0x1aa..). Back-face test as 430: VF27/VF28 history, flag result in **VI15**, parity VI09 = f & 1 (@0046).

VI15 is also the `BAL` link register of the clipper call. It is recomputed per vertex and saved/restored, so this is harmless. **[read]/[inferred]**

The dispatcher passes VI13 = VI09 (@0168) and restores VI14 (@0173). Emit facing test (§5).

### 7.5 blood 0x40c4f0 vs 0x40c4e0

0x40c4f0 is **0x40c400 with per-vertex alpha** **[read]** (normalised diff of the front-ends):
- `LQ.xyzw VF13, 3(VI03)` instead of `.xyz`, so RGBA = input q3 including **w = the flag byte f, used as alpha** (as in 4e0).
- The alpha load from 0x3ee.z is dropped (init and emit).
- Emit: `LQ.xyzw` colour and `FTOI0.xyzw`, so the clipped vertex alpha = trunc of the clip-space interpolation of the f bytes.
- Driver bytes are identical to 400/410.

**[inferred]** f carries the no-kick flag in bit 1, so the alpha of no-kick vertices has bit 1 set as well. That alpha does enter the strip's Gouraud interpolation (an ADC vertex still sets the vertex colour), and the interpolation in the clipper.

---

## 8. Survey claims checked

- "No program reads indexed per-vertex matrices / no matrix-palette skinning": **wrong** for this family. All three model members read two per-vertex matrix addresses (q0.w, q1.w) and blend them with weights (ITOF0 × 1/248), the same as 0x40c280: 0x40c2b0 @0036-0058, 0x40c2c0 @0036-0058, 0x40c350 @0073-0095. The stage and blood members have no blending. **[read]**
- "model[3] ... 4 kicks": there are 4 XGKICK sites (batch, 2 sync kicks of 0x100, clipped polygon). model[13] also has 4. **[read]**
- "CLIP×5, FCOR×6 and BAL/JR = full polygon clipping": correct. It is 3 CLIPs in the front-end + 2 in the edge sub, and 6 FCORs for trivial reject. "(scissor)" in the survey refers to the EE function name `make_scis_parts_trans`; the clipping is geometric, in clip space, not GS scissoring. **[read]**
- "stage[6]/[7] full clipping plus point light", "model[4] clipping plus back-face": correct. **[read]**

## 9. Shader notes

- **Which triangles survive:**
  - Non-clipping siblings drop every triangle with any vertex outside Wc's ±w box.
  - The clipping members draw the visible part of every non-no-kick triangle: they clip at all six planes of `|x|, |y|, |z| ≤ w` of Wc space.
  - On a GPU, a clipping member is reproduced by an ordinary draw whose clip volume equals Wc's box. This includes the **z planes**: map Wc z ∈ [−w, w] to the GPU depth clip range rather than relying on depth clamping. Triangles trivially outside one plane produce nothing either way.
  - If Wc is a guard-band volume (likely, see §10), the x/y clipping is invisible on screen anyway (outside the viewport). Only the z clipping and the fan rebuild matter visually.
- **Attributes of clip-generated vertices** are computed by linear interpolation in clip space, i.e. perspective-correct:
  - ST and Q are then perspective-divided exactly like ordinary vertices.
  - Colour is truncated to integer (`FTOI0`) after interpolation, and the GS then shades it Gouraud (affine in screen space) across the fan.
  - GPU hardware clipping of a `noperspective` colour varying would compute the boundary colour screen-linearly instead. The difference is small; to be exact, clip in a compute/geometry stage with `P + (Q−P)·t`, t = dP/(dP−dQ), dP = P[c] − s·P.w, and P the first vertex of the directed edge in −z, +z, −x, +x, −y, +y order.
- **Colour inputs:** the clipper uses already-truncated per-vertex colours (models, stage[6/7]) or the raw prelit bytes (stage[4/5], blood).
- **Alpha:**
  - The constant 0x3ee.z (model[3/4/13], stage) is not interpolated.
  - Blood interpolates the vertex f byte.
  - model[13] pass 2 uses the constant RGBA at 0x3e7.
- **Fog:** clipped triangles of model[3]/[4], stage[4..7] and blood are drawn with **FGE = 0** (Prim1). Stage geometry therefore loses fog on clipped triangles. model[13] keeps FGE, but F = 255 for models anyway.
- **Primitive:** clipped pieces are TRIFAN packets (Prim1 = 0x1d / 0x5d, or PRIM+1 for model[13]). They are drawn before the rest of their batch (§3.2), which matters for blending/z-equal cases.
- **Back-face (model[4], stage[5], stage[7]):** cull by the sign of the screen-space cross product with the strip parity flag. For clipped polygons, test the first fan triangle and drop the whole polygon.
- Clipped vertices use `V·(Wc·p)` for screen position. Expect sub-1/16-pixel differences from `Ws·p` along shared edges; with FTOI4 truncation that can open 1-unit cracks. **[inferred]**

## 10. Open questions

1. *(Answered in verification.md §5: Wc = `prj`, a ±1600 × ±933 guard band with real near/far; V = `vs2`; `DAT_004d3ab0` = `wclip`, the viewport planes.)* **What Wc's unit box is.** It is probably a guard-band volume (which makes the siblings' "drop if any vertex outside" acceptable). What do the four planes of `DAT_004d3ab0` correspond to? Does `V = DAT_004d38f0` equal Ws·Wc⁻¹ exactly? The camera setup that writes 0x4d38b0 / 0x4d38f0 / 0x4d3ab0 is not in the decomp; a runtime dump would settle it.
2. **Behaviour for w ≤ 0.** CLIP tests against |w| while the intersection uses s·w. Is every vertex behind the eye guaranteed to be flagged −z by Wc, so that pass 1 removes it before the x/y passes? This needs the Wc z row.
3. Do model or stage strips actually continue across batches without no-kick flags on the first two vertices of a batch? The continuation path draws the junction triangles; the non-clipping siblings 0x40c280/0x40c3d0 cannot. Check the exporter data.
4. The model[4] `FTOI4.xyzw` of a raw-integer w (0xff0) assumes the VU flushes denormal inputs to zero. Its F/ADC result is believed to be 0 but not verified on hardware or PCSX2.
5. The stage `mc0` (PRIM in the SCR part env at `MD_PARTS_WORK+0xc0`) is assumed to be 0x3c like the models'. The SCR part layout was not verified.
6. Is the loss of fog on clipped stage triangles (Prim1 clears FGE) what the original looks like? It follows from the EE code, but a capture would confirm it.
7. Decoder: no word in these eight listings looked mis-decoded. The I-register timing (LOI effective from the next slot) is required for sensible constants here too (0x40c2b0 @0001-0005, 0x40c350 @0002-0005 and @0026-0028, where `LOI` sits on the `[E]` slot and the `MULi.w` in the delay slot uses it).
