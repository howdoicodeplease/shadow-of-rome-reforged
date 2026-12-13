# VU1 "model base" programs (character/object table 0x429040)

This file covers the non-clipping, single-pass programs that `classMODEL` uses for skinned or rigid parts:

- Model table slots 0, 1, 2, 5, 6, 8, 17, 18 and 19.
- Program 0x40c280 (slot 0) is the **reference program**. It is described in full below.
- Every other program is described as a diff against it.

Each claim carries a tag:

- **[read]** means it was taken directly from the instructions (cited as `tag @slot`), the decomp C++ (cited by file name) or ELF bytes.
- **[inferred]** means it is an interpretation.

Listings: `/home/user/scratch/vu1/<tag>.txt` (generated with `tools/vu1-dis`).

---

## 1. Programs, and what selects each one

Selection happens in `classMODEL::parts_tag_link` (`c_model/14ec60_parts_tag_link.cpp`) through `mppMicro` (= `mVu_code_tbl`). `classMODEL::v_work_malloc` (`c_model/151580_v_work_malloc.cpp`) sets `mVu_code_tbl` to the table at 0x429040.

The table entries were checked in the ELF: 0x429040 + 4·slot points to the tags listed below **[read]**.

| slot | tag | data (qwc) | instr | who selects it |
|---|---|---|---|---|
| 0 | 0x40c280 | 0x40c510 (0x44) | 133 | **[read]** `parts_tag_link`, for a part without attr 0x400, 0x200, 0x100, 0x20000 or 0x80: `Vu_type = clip ? 0 : 1`, and `clip` is the constant `true`. Overridden by attr 0x4 (→2), attr 0x40 with the sphere crossing the view volume (→3/4), and attr 0x4000 (→18). Also selected by `classSHADOW::packet_obj_draw(..., vu_type=0, fix_alpha=0)` from `shadowplanner_draw` and `shadowreflect_draw` (`c_shadow/3bfd60_*.cpp`, `3bf470_*.cpp`); those callers then use slot 20 (`MSCAL 0` only) for the following parts. |
| 1 | 0x40c290 | 0x40c950 (0x41) | 127 | **[read]** Same expression `clip ? 0 : 1` in `parts_tag_link`, but `clip` is always true there, so this slot is never chosen by that function. No other selector was found **[read: scan, see §6]**. |
| 2 | 0x40c2a0 | 0x40cd60 (0x48) | 141 | **[read]** `parts_tag_link`, when attr & 0x4. Attr 0x4 is forced on all parts when the model has `mAttribute & 0x200000`. In `get_env_work`, the part-table attr bit 0x4 sets `mFlag` bit 0x8, and attr bit 0x8 sets `mFlag` bit 0x4. So the runtime bit 0x4 comes from table attr 0x8 or from the model flag. |
| 5 | 0x40c2d0 | 0x40f600 (0x35) | 104 | No selector found **[read: scan]**. |
| 6 | 0x40c2e0 | 0x40f950 (0x31) | 95 | No selector found **[read: scan]**. |
| 8 | 0x40c300 | 0x410350 (0x44) | 133 | No selector found **[read: scan]**. |
| 17 | 0x40c3a0 | 0x414680 (0x39) | 111 | No selector found **[read: scan]**. |
| 18 | 0x40c3b0 | 0x414a10 (0x2d) | 88 | **[read]** `parts_tag_link`, when the runtime attr has 0x4000. `get_env_work` sets that bit from part-table attr 0x2000, and it clears the low 24 flag bits at the same time. |
| 19 | 0x40c3c0 | 0x414ce0 (0x58) | 170 | No selector found **[read: scan]**. |

Packet framing:

- **[read]** Every microcode packet in this family is `NOP; MPG addr 0; MSCAL 0`.
- **[read]** The only exception is 0x40c3c0, which first does `STCYCL 4/4` and an `UNPACK V4-32` of one qword of zeros to VU 0x3ee, and only then `MPG`/`MSCAL` (listing header).

Control flow, the same for all nine programs:

- **[read]** `MSCAL 0` runs an *init* block that ends on `[E]`.
- **[read]** Each batch then sends `MSCNT` (VIF code 0x17000000 in `tag_make`'s chunk end tag `m[8]`), which resumes at the batch entry.
- **[read]** The batch ends on `[E]` after `XGKICK`.
- **[read]** The next `MSCNT` resumes at a `B <batch entry>` slot.

---

## 2. VU1 data memory map

### 2.1 Global layout

**[read]** In the ELF, function 0x14d750 builds a per-frame VIF packet: a `cnt` tag with qwc 0x13, stored twice with a stride of 0x150 (0x14d7e4–0x14d8a4). The packet contains:

- `BASE 0x1c6` (0x030001c6)
- `OFFSET 0x114` (0x02000114)
- `ITOP 0x3ee` (0x040003ee)
- `UNPACK V4-32` of 16 qwords to 0x3f0 (0x6c1003f0)
- `UNPACK V4-32` of 1 qword to 0x3ee (0x6c0103ee) with data (0, 0, 0, 1.0f)

So:

| VU addr | contents | source |
|---|---|---|
| 0x000 … 4·Jnt−1 | One 4-qword matrix per joint: `Wnmat[j] = Wmat[j] · ofs[j]` (joint world matrix times the joint offset). They are sent as V4-32 UNPACK to address 0. | **[read]** `set_first_trans` (`c_model/150fe0_set_first_trans.cpp`, UNPACK `(Jnt_num<<18) \| 0x6c000000` to address 0, data at `pFt+0xb0` = `mpWnmat_wb`) and `update_matrix` (`c_model_base/2223a0_update_matrix.cpp`). The offsets of `classMODEL_BASE` (`mpLc_wb` 0x188, `mpLv_wb` 0x190, `mpWnmat_wb` 0x198) come from `include/recovered_types.h`. |
| 0x1ae … 0x1bb | env-plus (14 qwords, only for parts with flag 0x20000; used by slots 12/13, not by this family) | **[read]** `tag_make`, `0x6c0e01ae` |
| 0x1c6 … 0x2d9 | batch buffer A (TOPS = BASE) | **[read]** ELF 0x14d7e4 |
| 0x2da … 0x3ed | batch buffer B (TOPS = BASE + OFFSET) | **[read]** ELF 0x14d7f4 |
| 0x3ee | x: debug joint selector for slot 19 only (§4.8). z: **alpha** for the vertex RGBAQ. w: 1.0 from the frame packet, unused here. | **[read]** frame packet (0x14d884); per-part UNPACK S-32 with mask 0xffffffcf (only z is written) `0x700103ee`, data `me0` (`get_env_work`) |
| 0x3ef | xyz: per-part **base colour** (float, default 128.0, 128.0, 128.0). w: raw integer 0x00000ff0, the XYZF2 w-word template, F = 0xff. | **[read]** `get_env_work` (`mf0..mfc`, UNPACK V4-32 `0x6c0103ef`). The base colour is changed by `set_base_color` and `set_parts_base_color` (`c_model_base/221630_*`, `2216c0_*`), which use `Vu0IntToFloat(r,g,b)`. |
| 0x3f0 … 0x3f3 | **Wc**, world→clip (the clip-test matrix) | **[read]** written by the frame packet. Overwritten with `wc` by the shadow passes (`0x6c0403f0` from `DAT_004d3610[].m1`) and by `classSCR::entry`, where `mWc` is followed by `mWs` with `0x6c0803f0`. **[inferred]** It is the same matrix as `DAT_004d38b0`, which is passed to `Vu0_rot_trans_pers_NClip_Zofs`. |
| 0x3f4 … 0x3f7 | **Ws**, world→screen (output position matrix) | as above, `0x6c0403f4`; **[inferred]** = `DAT_004d3930` |
| 0x3f8 … 0x3fb | **Lc**, light colour matrix, per model | **[read]** `set_first_trans` UNPACK `0x6c0803f8` (8 qwords), data `pFt+0x20` = `mpLc_wb`. Filled by `light_init` (`c_model_base/2220c0_light_init.cpp`) from `DAT_004d39f0`, and by `update_lc`. If `mAttribute & 4`, it is instead Lc[0..2] = 0 and Lc[3] = (1, 1, 1, 0). |
| 0x3fc … 0x3ff | **Lv**, light vector matrix, per model | **[read]** same UNPACK, data `pFt+0x60` = `mpLv_wb`. Filled by `light_init` from `DAT_004d3a30` and by `update_lv`. |

Joint indices and matrix addresses:

- **[read]** The per-vertex matrix index (§2.3) is used directly as a VU *qword address* (`LQ VF13, 0(VI11)`, 0x40c280 @0042-0045).
- **[inferred]** So the model data stores 4·joint, and a u8 index can only reach joints 0–63.

How VI06 is set:

- **[read]** All nine programs read `XITOP` into the header pointer (0x40c280 @0004: VI06; 0x40c2a0: VI15).
- **[inferred]** That pointer is 0x3ee (ITOP above). This is consistent with three things:
  - The programs read the header at ITOP+1 … ITOP+17 = 0x3ef … 0x3ff.
  - 0x40c280 @0007 separately reads `1006(VI00)` = 0x3ee.z.
  - The shadow and SCR code writes Wc and Ws at exactly 0x3f0 and 0x3f4.

Below, `H = ITOP = 0x3ee`.

### 2.2 Per-part packet order

**[read]** `tag_make` (`c_model/1508c0_tag_make.cpp`) and `parts_tag_link` build the per-part chain in this order:

1. **Part env** (`ref`, qwc 7 at `MD_PARTS_WORK+0x90`):
   - `FLUSHE`, then `DIRECT 4` with these GS registers through A+D: TEST_1 = 0x5020a (addr 0x47), ALPHA_1 = 0x44 (addr 0x42), and PRIM = 0x3c (addr 0x00).
   - **[read]** PRIM 0x3c means TRISTRIP, IIP=1, TME=1, FGE=1, ABE=0.
   - The decomp names these fields alpha/test/zbuf; those names do not match the GS register addresses.
   - Then the masked UNPACK of 0x3ee.z and the UNPACK of 0x3ef.
2. **Micro tag** (the table entry, `MPG` + `MSCAL 0`). This runs the init block.
3. Per group: `DIRECT 3` with TEX0_1 and TEX1_1 = 0xc800000360.
   - **[read]** `get_env_work` clears TEX0.TCC (bit 34) unless part attr & 0x4003. When TCC is 0, the fragment alpha comes from the vertex alpha.
4. Per 24-vertex chunk: the batch below, ending with `MSCNT`.

### 2.3 Batch layout (relative to TOP = `XTOP`)

**[read]** `tag_make`, chunk `m[0..8]`:

- `STMASK 0xc0c0c0c0`: for every row, x, y and z are written and w is protected.
- `STCYCL 4/4`.
- Then UNPACKs with the FLG bit set, so addresses are relative to TOPS.

| qword | contents | UNPACK |
|---|---|---|
| TOP+0 | GIFtag. NLOOP = min(entries, 24), EOP=1, PRE=0, FLG=PACKED, NREG=3, REGS = {ST(2), RGBAQ(1), XYZF2(4)}. | V4-32, 1 qword (`0x6c018000`) |
| B+0 (B = TOP+1+4k) | xyz = position (float). **w = matrix index A** (u8, zero-extended). | First S-8 unsigned, num 48, STCYCL CL=4 WL=2, addr 1 (`0x6230c001`). This replicates byte 0 into all four fields of B+0 and byte 1 into all four fields of B+1. Then V3-32 **masked** (`0x78188001`, CL=4 WL=1), which overwrites xyz only. |
| B+1 | xyz = normal (float). **w = matrix index B** (u8). | S-8 as above, then V3-32 masked (`0x78188002`) |
| B+2 | x, y = texture u, v as **unsigned** 16-bit (usn bit set in `0x6518c003`). z, w are undefined and unused. | V2-16 unsigned, addr 3 |
| B+3 | V4-5 expansion of a 16-bit word h: x = (h & 31)<<3, y = ((h>>5) & 31)<<3, z = ((h>>10) & 31)<<3, w = (h>>15)<<7 | V4-5, addr 4 (`0x6f188004`) |

How the programs use the h word **[read from the programs]**:

- **Blend weight A** = x.
- **Blend weight B** = y.
- **z & 0x10** (= h bit 11) is the **"no-kick" flag**: it sets the ADC bit.
- **z & 0x08** (= h bit 10) is the **winding parity** used by slot 2.
- h bits 12–15 are not used by this family.

Input and output sizes:

- **[read]** With 24 vertices the input occupies TOP+0 … TOP+96.
- **[read]** The output GIF packet is written at `VI02 = TOP + 1 + 4N`: the copied GIFtag, then 3 qwords (ST, RGBAQ, XYZF2) per vertex. That is 1 + 3N qwords, at most TOP+169, which is less than OFFSET 0x114 (0x40c280 @0035-0041, @0117-0119).
- **[read]** The ref tags always transfer data for 24 entries (fixed qwc and UNPACK num), even for the last, shorter chunk. NLOOP limits how many are processed.

---

## 3. Reference program 0x40c280 (model[0]): two-matrix skinned, lit, guard-band triangle reject

### 3.1 Conventions

The I register:

- **[read]** An `LOI` shown on slot N takes effect from slot N+1. The upper instruction of slot N still sees the old I.
- **[inferred]** This is the only reading that gives sensible constants: @0000-0004 would otherwise load 255 into VF25.w and 1/248 into VF25.xyz. It matches PCSX2's interpreter order, where the upper op runs before I is loaded.

Notation:

- Matrices are written as their four VU qwords (columns) `M[0..3]`. `M·(x,y,z,w)` means `M[0]*x + M[1]*y + M[2]*z + M[3]*w`, in the stated ACC order.
- All VF values are VU floats: no denormals, NaN or Inf, and truncating rounding.

Latency assumptions **[inferred]**:

- FMAC results, MOVE/MR32, and the clip and MAC flags become visible 4 instructions later.
- DIV writes Q 7 instructions later. Q reads do not interlock.
- Every consumer in this family sits at or after those distances (e.g. CLIP @0106 → FCAND @0110; DIV @0085 → MULq @0105).

### 3.2 Init (MSCAL 0, @0000-0030) **[read]**

Constants:

- VF17.w = 128.0 (@0001)
- VF25 = (255, 255, 255, 128) (@0002-0003)
- VF31.w = 1.0 × f32(0x3b842108) ≈ 1/248 (@0004, `MULi.w VF31, VF00, I`). Under the EE float model the product is 0x3b842107, 1 ulp below the constant; see verification.md §2 [run].

Header and matrix loads:

- VI06 = ITOP (@0004).
- VI04 = low 16 bits of 0x3ef.w (@0006). Then VI04 |= 0x8000 (@0028-0030), giving 0x8ff0 with the default data. This is the ADC version of the XYZF2 w word.
- VI03 = 0x3ee.z (@0007). Then VF23.w = sign-extended VI03 (`MFIR`, @0026). **This is the vertex alpha.**
- VF17.xyz = 0x3ef.xyz, the base colour (@0008).
- VF24 = 0x3ef (@0009). Only VF24.w (raw 0xff0) survives into the output, as the XYZF2 w word: F = 0xff, ADC = 0.
- VF26..29 = Wc (0x3f0-0x3f3) (@0010-0013).
- VF01..04 = Ws (0x3f4-0x3f7) (@0014-0017).
- VF09..12 = Lc (@0018-0021). Each is then multiplied component-wise by (base.r, base.g, base.b, 128.0) (@0022-0025). Call the result `Lc'`.
- VF05..08 = Lv (@0022-0025).
- VI13 = 0x10 (@0027).

### 3.3 Batch setup (@0031-0041) **[read]**

- `VI03 = TOP`.
- `N = GIFtag.x & 0x7fff` (NLOOP).
- `VI02 = TOP + 1 + 4N`.
- The GIFtag qword is copied unchanged to `VI02`.
- `VI08 = VI02 + 1` is the output cursor.
- The first vertex is at `TOP+1`.

### 3.4 Per-vertex maths

The loop is software-pipelined. Vertex 0 runs through the prologue (@0042-0082), and the loop body (@0083-0127) finishes vertex i while it computes the world-space data of vertex i+1. In order of dependence, for each vertex **[read]**:

1. **Matrix fetch and two-matrix blend.** Prologue @0042-0065, loop @0083-0104 and @0113-0116.
   - `Ma = VU[idxA .. idxA+3]`, where idxA = B+0.w.
   - `idxB = B+1.w`.
   - `wx = f32(int(B+3.x)) * f32(0x3b842108)` and `wy = f32(int(B+3.y)) * f32(0x3b842108)` (`ITOF0`, then `MULw` by VF31.w).
   - If `idxB == 0`: `M = Ma` as loaded. **No weighting at all**, even if wx ≠ 1.
   - Else, with `Mb = VU[idxB .. idxB+3]` (temporarily held in VF26..29), for c = 0..3: `ACC = Ma[c]*wx; M[c] = ACC + Mb[c]*wy` (`MULAx` then `MADDy`, @0058-0065 and @0097-0104).
   - After blending, VF26..29 are reloaded with Wc from H+2 (@0061-0065 and @0100-0104).
   - All four components of every column are blended, including the translation column and the w row.
2. **Normal to world** (@0066-0068 and @0109-0112):
   - `ACC = M[0]*n.x; ACC += M[1]*n.y; nw = ACC + M[2]*n.z` (xyzw).
   - There is no translation and no normalisation.
3. **Position to world** (@0069-0072 and @0113-0116):
   - `ACC = M[0]*p.x; ACC += M[1]*p.y; ACC += M[2]*p.z; pw = ACC + M[3]*1.0`.
   - p.w (the index byte) is not used.
4. **Light terms** (@0073-0076 and @0080; loop @0117-0120 and @0125):
   - `ACC = Lv[0]*nw.x; ACC += Lv[1]*nw.y; ACC += Lv[2]*nw.z; d = ACC + Lv[3]*1.0`.
   - Then `d = max(d, 0.0)` on all of xyzw (`MAXx` with VF00.x).
   - **[inferred]** d.x, d.y and d.z are N·L for three directional lights. d.w is the ambient weight (it is 1 when Lv[0..2].w = 0 and Lv[3].w = 1).
5. **Screen position** (@0077-0081 and @0121-0126): `ACC = Ws[0]*pw.x; ACC += Ws[1]*pw.y; ACC += Ws[2]*pw.z; s = ACC + Ws[3]*1.0`.
6. **Texture coordinates** (@0076/@0120 and @0082/@0127):
   - `VF21 = (f32(u)/4096, f32(v)/4096, 1.0, 0.0)`, using `ITOF12.xy` on the unsigned u16 values plus `MR32.zw` with VF00.
7. **Colour** (@0083-0086 and @0092):
   - `ACC = Lc'[3]*d.w; ACC += Lc'[0]*d.x; ACC += Lc'[1]*d.y; c = ACC + Lc'[2]*d.z`.
   - Then `c = min(c, (255, 255, 255, 128))`.
   - **The ambient term comes first.** There is no lower clamp.
8. **Clip coordinates** (@0088-0091): `ACC = Wc[0]*pw.x; ACC += Wc[1]*pw.y; ACC += Wc[2]*pw.z; k = ACC + Wc[3]*1.0`.
9. **Perspective divide** (@0085 and @0105, @0107):
   - `Q = 1.0 / s.w` (`DIV Q, VF00w, VF20w`).
   - `sx, sy, sz = s.xyz * Q`.
   - `ST = (u*Q, v*Q, Q, 0)` (`MULq.xyzw` on VF21).
10. **Fixed point** (@0108 and @0110):
    - `RGBAQ = (ftoi0(c.r), ftoi0(c.g), ftoi0(c.b), alpha)`, where alpha = 0x3ee.z from init.
    - `XYZF2.xyz = ftoi4(sx, sy, sz)`, which is trunc(·×16). XYZF2.w = 0x0ff0.
    - **[inferred]** The GS reads X and Y as 12.4 fixed point, so Ws must already include the GS XY offset. Z is read from bits 4..27, so effectively Z = trunc(sz·16) >> 4.
11. **Triangle reject and ADC** (@0106, @0110-0111, @0121-0124, @0082/@0127):
    - `CLIPw.xyz k, k.w` sets six flags for vertex i (+x, −x, +y, −y, +z, −z against ±|k.w|).
    - `FCAND VI01, 0x3ffff` gives VI01 = 1 if *any* of the last three vertices (i−2, i−1, i) had any clip flag set.
    - `VI05 = (h.z & 0x10) + VI01`. If it is non-zero, `ISW.w` overwrites the XYZF2 w word with `VI04` = 0x8ff0 (ADC=1, F unchanged).
    - So the triangle that vertex i would complete is **not drawn** if any of its three vertices is outside the Wc volume, or if vertex i carries the no-kick flag (h bit 11).
    - **[inferred]** The no-kick flag is how the mesh data splits strips. Wc is probably a guard-band volume, and parts that cross the view volume are sent to the clipping programs (slots 3/4) instead.
12. **Output** (@0117-0119): three qwords per vertex at VI08: ST, RGBAQ, XYZF2. VI08 advances by 3 (@0125).

After the loop: `XGKICK VI02` (@0128), then `[E]` (@0129).

Notes on the reject (11):

- **[read]** The clip flag register persists across batches and parts.
- **[inferred]** So the FCAND for vertices 0 and 1 of a batch also sees flags of earlier vertices. This does not matter, because on a fresh GIF packet those vertices cannot complete a triangle.

### 3.5 GIF output

**[read]** The GIF packet is:

- The input GIFtag: PACKED, NREG 3, ST/RGBAQ/XYZF2, EOP=1, PRE=0.
- Then N × {ST (S·Q, T·Q, Q), RGBAQ (R, G, B, A ints; Q comes from the preceding ST), XYZF2 (X, Y in 12.4, Z, F=0xff, ADC)}.

The primitive comes from the PRIM register written by the part env: a textured, Gouraud-shaded triangle strip with fog enabled. **[inferred]** Because F = 0xff, fog has no visible effect.

### 3.6 Correction to the survey

The survey says "No program reads indexed per-vertex matrices / no matrix-palette skinning". **This is wrong.** 0x40c280 reads two per-vertex matrix addresses from the vertex data (VI11 = B+0.w, VI12 = B+1.w) and blends the two matrices with 5-bit weights **[read]** @0034, @0049, @0058-0065.

The same applies to 0x40c290, 0x40c2a0, 0x40c300, 0x40c3a0 and 0x40c3c0. Slots 5 and 6 read one per-vertex matrix index (rigid per vertex).

---

## 4. The other members, as diffs against 0x40c280

The input layout is identical for all of them, because `tag_make` builds it without regard to the program **[read]**. Only the use of the fields differs.

### 4.1 0x40c290 (model[1]): no clip test

- **[read]** @0010: `IADDIU VI01, VI01, 4` skips Wc. VF26..29 are never loaded from the header.
- **[read]** There is no `CLIP`, `FCAND` or Wc transform. The loop is @0080-0121 and the kick is @0122.
- **[read]** `VI05 = h.z & 0x10` only. ADC is set **only by the no-kick flag**.
- **[read]** Blend @0052-0062 and @0089-0099 holds Mb in VF26 and VF27 only: VF26/VF27 are reloaded with Mb[2]/Mb[3] by the LQ in the same slot as the MADDy that consumes Mb[0]/Mb[1]. The arithmetic is identical (`ACC = Ma[c]*wx; M[c] = ACC + Mb[c]*wy`).
- **[read]** Everything else matches (§3.4 items 1–7, 9, 10 and 12). Note that slots 0080-0083 compute colour in the same order.

### 4.2 0x40c2a0 (model[2]): adds a screen-space back-face test

Register changes:

- **[read]** The header pointer is VI15 (@0004). VI06 becomes a temporary. VI14 = 8 (@0027). VI09 = 0x80 (@0001) is never used.
- **[read]** Register roles change: RGBAQ is built in VF30 (alpha via `MFIR.w VF30`, @0026). VF18 holds, in turn, the normal, the light terms, and then the clip coordinates. The colour uses `MADDz.xyz` / `MINI.xyz` / `FTOI0.xyz` on VF30 (@0084-0087, @0093, @0109). The maths is otherwise identical to §3.4.
- **[read]** Ma for vertex i+1 is re-fetched inside the loop (@0085, @0089-0092) instead of being prefetched two vertices ahead. Wc is reloaded into VF26..29 unconditionally (@0114-0118). The results are the same.

Back-face test (@0111-0124) **[read]**:

- VF22, VF23 and VF24 hold the float screen positions (after the multiply by Q, before FTOI4) of vertices i−2, i−1 and i. They are rotated with `MOVE` @0111-0112.
- `a = P(i−1) − P(i)` (VF28) and `b = P(i−2) − P(i)` (VF29).
- `OPMULA ACC, a, b; OPMSUB VF00, b, a` computes `a × b`. Only the flags are kept. The relevant component is `cz = a.x*b.y − b.x*a.y` (rounded as ACC = a.x·b.y, then minus b.x·a.y).
- `FMAND VI06, 0x20` reads the sign flag of the z component.
- If h bit 10 (z & 0x08, computed @0088) is **set**: cull when `cz < 0` (branch @0120 taken; the delay slot @0121 sets VI06 to the sign bit).
- If h bit 10 is **clear**: cull when `cz ≥ 0` (@0121-0123 compute `VI06 = 0x20 & (0x20 + sign)`).
- `VI05 |= VI06` (@0124), together with the reject from §3.4 item 11. A culled triangle gets ADC on vertex i.

**[inferred]** Bit 10 carries the alternating strip winding parity.

### 4.3 0x40c300 (model[8]): constant RGB, lighting goes to alpha

**[read]** The only differences from 0x40c280 are slots 0000, 0002, 0088, 0108 and 0120:

- @0000: `LOI 255.0`, so VF17.w = 255 and `Lc'[i].w = Lc[i].w * 255`.
- @0002: `LOI 128.0`, so VF25 = (128, 128, 128, 255).
- @0088 (lower): `MOVE.xyz VF22, VF25` overwrites the lit RGB with (128, 128, 128). **[inferred]** This assumes MOVE retires after the MADDz @0086, under the 4-cycle latency rule.
- @0108: `FTOI0.xyzw`. The **alpha is now `ftoi0(min(c.w, 255))`**, where `c.w = Lc'[3].w*d.w + Lc'[0].w*d.x + Lc'[1].w*d.y + Lc'[2].w*d.z` in that ACC order. It replaces the 0x3ee.z alpha.
- @0120 (loop only): `MADDw VF30, VF00, VF00w`. For vertices 1..N−1 of each batch, `d = max(0, Lv[0]*n.x + Lv[1]*n.y + Lv[2]*n.z + (0,0,0,1))`. The prologue (@0076) still adds `Lv[3]`, so **vertex 0 of every 24-vertex batch uses a different light term**.
  - **[read]** The raw word was checked: fs = VF00 @0120 versus VF08 @0076. This is not a decoder error.
- Survey correction: this is not "a 255.0 colour scale". The RGB output is constant 128, and alpha is lighting-driven.

### 4.4 0x40c2d0 (model[5]): rigid per-vertex matrix, with clip test

- **[read]** Init is identical (@0000-0030). VF31.w is still set but never used.
- **[read]** There is no `ITOF0`/weights and no idxB read. The matrix is `M = VU[idxA..]` (@0042-0045, @0084-0087, with idxA of i+1 prefetched @0049 and @0075).
- **[read]** The loop is @0067-0098 and the kick @0099. CLIP is @0078 and FCAND @0082.
- **[inferred]** Its output equals 0x40c280's for data with idxB = 0 everywhere.
- Survey correction: the vertex format is not "simpler". It is the same format with fields ignored.

### 4.5 0x40c2e0 (model[6]): rigid per-vertex matrix, no clip test

- **[read]** Same as 0x40c2d0, without Wc, CLIP or FCAND (@0010 skips Wc).
- **[read]** The loop is @0063-0089 and the kick @0090. ADC is set only by the no-kick flag.
- **[read]** The instruction order differs (e.g. @0071-0078 interleave MULq/FTOI with the position ACC chain), but each ACC chain is unchanged.

### 4.6 0x40c3b0 (model[18]): no joint matrices (vertices taken as world space)

- **[read]** Init is identical.
- **[read]** The batch code never reads idxA, idxB or the weights (@0034 is a NOP). The position and normal from the batch are used directly: `pw = p` with w taken as 1 through `Ws[3]*1.0`, and `nw = n`.
- **[read]** Light terms (@0046-0049 and @0072-0075), screen (@0050-0054 and @0076-0081), colour (@0056-0059 and @0064), clip (@0060-0063 and @0066) and FCAND (@0070) are as in §3.4. The kick is @0083.
- **[inferred]** Part-table attr 0x2000 marks geometry that is already in world space (or a static object with an identity model transform).
- Survey correction: this is not just "a short lit variant". It is lit, without skinning.

### 4.7 0x40c3a0 (model[17]): skinned, unlit constant colour

- **[read]** Init loads only VF12 = Lc[3] (`LQ VF12, 12(VI01)` = 0x3fb, @0009), Wc and Ws. Then `VF23.xyz = ftoi0(Lc[3].xyz * base.rgb)` (@0013 and @0017) and VF23.w = alpha (@0018).
- **[read]** That colour has **no clamp** (no MINI) and is the same for every vertex.
- **[read]** Lv and the normals are unused.
- **[read]** VF25 = (128, 128, 128, 128), because there is no `LOI 255` at @0002, but VF25 is unused.
- **[read]** Skinning, Wc clip, divide, ST and ADC are as in 0x40c280: blend @0044-0056 and @0074-0086, position @0057-0060 and @0087-0093, CLIP @0088, FCAND @0092. The loop is @0069-0105 and the kick @0106.

### 4.8 0x40c3c0 (model[19]): debug joint-influence colouring

- **[read]** The packet zeroes 0x3ee before `MSCAL` (§1).
- **[read]** VI09 = 0x3ee.x = 0 (@0006).
- **[read]** VF23.w = ftoi0(VF25.w) = **128** (@0008). The part alpha in 0x3ee.z is wiped.
- **[read]** Skinning, Ws, Wc, clip and ADC are as in 0x40c280.
- **[read]** The lit colour is computed into VF00 and discarded (@0101-0104, @0111).

Vertex colour selection (prologue @0066-0081, loop @0128-0143) **[read]**:

- VI14 = idxA and VI15 = idxB (if blended). Note that in the loop VI15 = idxA when the vertex is not blended (@0110).
- If `idxA == VI09`, the colour is (128, 3, 3).
- Else, if `VI15 == 0`, it is (3, 3, 3).
- Else, if `VI15 == VI09`, it is (3, 3, 128).
- Else, it is (3, 3, 3).

**[read]** With VI09 = 0, the result is red for vertices whose primary matrix is at VU 0 (joint 0) and dark grey otherwise.

**[read]** No EE code references the packet data (0x414cec-0x414cf0); a search for the addresses found nothing. **[inferred]** The selector was meant to be patched by a debug tool.

### 4.9 Summary table

| tag | skin | lighting / colour | Wc reject | back-face | alpha |
|---|---|---|---|---|---|
| 280 | 2-matrix | Lv/Lc, clamp 255 | yes | no | 0x3ee.z |
| 290 | 2-matrix | same | no | no | 0x3ee.z |
| 2a0 | 2-matrix | same | yes | yes (bit 10 parity) | 0x3ee.z |
| 300 | 2-matrix | RGB=128, light→A (×255) | yes | no | lit |
| 2d0 | 1 matrix (idxA) | Lv/Lc | yes | no | 0x3ee.z |
| 2e0 | 1 matrix | Lv/Lc | no | no | 0x3ee.z |
| 3b0 | none | Lv/Lc | yes | no | 0x3ee.z |
| 3a0 | 2-matrix | const Lc[3]·base, no clamp | yes | no | 0x3ee.z |
| 3c0 | 2-matrix | debug joint colours | yes | no | 128 |

---

## 5. Shader notes

To reproduce these programs, a native vertex stage needs the following **[inferred from §3–4]**:

**Inputs**
- Per vertex: float3 position, u8 idxA, float3 normal, u8 idxB, u16×2 uv, and u16 h.
- Joint matrices are indexed by idxA/4 and idxB/4.

**Skinning**
- If `idxB != 0`: `M = wa*Ma + wb*Mb` over all 16 entries, with `wa = float((h & 31) << 3) * as_float(0x3b842108)` and wb computed the same way from bits 5–9.
- Otherwise `M = Ma`, with no weighting.
- Use the same M for position (with w = 1) and for the normal (3×3, not normalised).

**Lighting**
- `d = max(Lv·(nw,1), 0)`.
- `rgb = min(Lc'[3]*d.w + Lc'[0]*d.x + Lc'[1]*d.y + Lc'[2]*d.z, 255)`, with `Lc'[i].rgb = Lc[i].rgb * base.rgb`, where base defaults to 128.
- Truncate to an integer. The GS treats 128 as 1.0 when texture modulates.
- Alpha is a per-part constant (an object ID or fog byte from `get_env_work`), and TCC=0 makes it the fragment alpha.

**Position**
- `clip = Ws·pw`, `Q = 1/clip.w`, `xy = clip.xy*Q` in GS pixel units with the offset included, `z = clip.z*Q`.
- Native code should convert Ws to NDC (subtract the GS offset, then scale) and keep z truncation in mind: Z = trunc(z·16)>>4.
- The ST/Q path is ordinary perspective-correct uv interpolation with uv = u16/4096.

**Primitive assembly** (must be emulated; a plain strip draw is wrong)
- Expand each 24-vertex batch into a strip. Do not draw the triangle ending at vertex i if any of these holds:
  - h bit 11 of vertex i is set.
  - Any of vertices i−2..i lies outside `|x|,|y|,|z| ≤ |w|` of `Wc·pw` (the programs with the reject).
  - For model[2]: `(bit10 ? cz < 0 : cz ≥ 0)`, with cz computed on the divided screen xy.
- Strips restart at every batch (each XGKICK packet).
- This fits a compute or geometry pre-pass that turns strips into lists.

**Fog**
- F = 0xff is constant, so fog has no effect for this family.

**Bit-exactness**
- VU arithmetic truncates and flushes denormals, and the ACC order above matters.
- Model[8] needs the vertex-0 quirk (§4.3) if batch boundaries are kept.

---

## 6. Open questions

1. **ITOP 0x3ee** comes from the frame packet built at ELF 0x14d750. Its caller and class are unknown, and so is whether it is sent before every model draw in all modes. Nothing else in the decomp issues `ITOP` **[read: grep and ELF scan for `ori …, 0x3ee`]**.
2. **Matrix index encoding.** Is the u8 really 4·joint in the model files? Is joint 0 ever needed as a *secondary* matrix? Index 0 means "rigid", so it cannot be.
3. *(Answered in verification.md §4: in the interpreter every one of these reads sits at exactly 4 cycles, and 0x40c2a0's back-face test only works with a MAC latency of exactly 4.)* **Latency assumptions.** The flag latency for CLIP→FCAND and OPMSUB→FMAND is assumed to be 4 (both are scheduled at exactly 4 here), and so is the MOVE vs. MADDz write order in model[8] @0086/@0088. Please confirm against PCSX2 or real hardware.
4. **Selectors** for slots 1, 5, 6, 8, 17 and 19 were not found. The scan covered:
   - every `lw x, 0x1a0(y)` followed by a load at a constant offset (it found only offset 0x38 = slot 14 at 0x14eec4, and offset 4 at 0x222f4c, which uses a `Vu_type = attr&4 ? 1 : 0` pattern and is probably classMODEL_SCR's table, not 0x429040);
   - calls to `set_parts_vu_type` / `set_parts_all_vu_type` (only constants 0 and 0x15 appear).

   Computed indices through other paths, for example motion or debug code, cannot be ruled out.
5. *(Answered in verification.md §5: Wc = `GLOBAL_MATRIX.prj` at 0x4d38b0, a ±1600 × ±933 GS-unit guard band with real near and far planes.)* **Wc contents.** Wc (0x3f0) is assumed to be the guard-band clip matrix `DAT_004d38b0`. It needs checking whether it is scaled beyond the screen, which decides how often whole triangles vanish.
6. **Model[8] vertex-0 term.** The vertex-0 light term (Lv[3] vs (0,0,0,1)) is probably an authoring bug. It should be verified visually that the game shows it.
7. **Data words.** The meaning of h bits 12–15 and of 0x3ee.w/x is unknown, except for slot 19.

**Decoder.** No decoding errors were found. These words were checked by hand:

- 0x40c300 @0120 and @0076: MADDw fs field.
- 0x40c300 @0088: lower `MOVE.xyz VF22, VF25`.

A suggestion: annotate that an `LOI` takes effect from the next slot.
