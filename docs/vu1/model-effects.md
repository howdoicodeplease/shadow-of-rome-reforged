# VU1 model effect / multi-pass programs (character/object table 0x429040)

Family: model-table slots 7, 9, 10, 11, 12, 14, 15 and 16, plus the unreferenced program at tag 0x40c380.
Reference program: 0x40c280 (model[0]), documented in `docs/vu1/model-base.md`. Where code is shared, this file
describes each program as a diff against 0x40c280. The extra maths is given in full.

Conventions
- Slot numbers are each program's own listing slots (`/home/user/scratch/vu1/<tag>.txt`). `P @a-b` means program P, slots a to b.
- A "matrix at address A" means four qwords c0..c3 at A..A+3. `M·v` is the MULA/MADDA chain
  `ACC = c0*v.x; ACC += c1*v.y; ACC += c2*v.z; R = ACC + c3*v.w`, in that order, unless a different order is stated.
  Several programs use a different order, and those are flagged.
- An LOI value set on slot N is first seen by slot N+1. The upper instruction on slot N still sees the old I. 0x40c280 @0000-0003 shows this: VF25 becomes (255,255,255,128).
- **[read]** marks a fact taken directly from the instructions, the C++ source or the ELF bytes. **[inferred]** marks an interpretation.

## 1. Programs

| tag | data | instr | table slot | selected by (C++ file) |
|---|---|---|---|---|
| 0x40c2f0 | 0x40fc60 | 216 | model[7] | **No static path found.** `parts_tag_link` only stores Vu_type 0-4, 10-15 and 18. No code loads `mppMicro[7]` or holds a pointer to the tag. [read: `c_model/14ec60_parts_tag_link.cpp`; ELF scan, see Open questions] |
| 0x40c310 | 0x410790 | 219 | model[9] | No static path found (same evidence as model[7]) |
| 0x40c320 | 0x410ea0 | 139 | model[10] | `parts_tag_link`: part attr 0x80, when none of 0x400, 0x200, 0x100 or 0x20000 is set. Packet from `make_refract_parts_trans` (`c_model_base/220440_...`). [read] |
| 0x40c330 | 0x411310 | 135 | model[11] | `parts_tag_link`: part attr 0x100, when neither 0x400 nor 0x200 is set. Model `mAttribute & 0x80` forces attr \|= 0x100 and clears 0x20000 and 0x2000. Packet from `make_specular_parts_trans2` (`21fac0_...`), drawn through `ot_semi_entry(...,3)`. [read] |
| 0x40c340 | 0x411760 | 251 | model[12] | `parts_tag_link`: part attr 0x20000. When attr 0x40 is set and the part's sphere straddles the view volume (`Vu0ViewClipFlagNeg & 0xf0`), model[13] (0x40c350) is used instead. Packet from `make_specular_parts_trans3` (`21eff0_...`). The per-group GS blocks come from `tag_make` (`c_model/1508c0_...`, env-plus UNPACK). [read] |
| 0x40c360 | 0x4135e0 | 142 | model[14] | `parts_tag_link`: part attr 0x200, when 0x400 is not set. It loads `*mppMicro[14]` directly (Vu_type is not written) and builds the packet with `make_mask_parts_trans` (`21edb0_...`). [read] |
| 0x40c370 | 0x413a60 | 142 | model[15] | `parts_tag_link`: part attr 0x400, the highest priority. Packet from `make_semi_parts_trans` (`220a00_...`). [read] |
| 0x40c390 | 0x4143d0 | 83 | model[16] | **Shadow-map pass.** `classSHADOW::shadowmap_draw` macro `MODEL_DRAW` calls `packet_obj_draw(..., vu=16, -1)` for the first drawn part. Later parts use vu=20 (0x40c4b0, `MSCAL 0` only, which re-runs the resident program). [read: `c_shadow/3c1be0_shadowmap_draw.cpp`, `c_shadow/3befa0_packet_obj_draw.cpp` (`ppVu[vu_type]`)] |
| 0x40c380 | 0x413ee0 | 156 | none | **Unreachable.** The only word equal to 0x40c380 is not in any table. The only reference to its data address is its own ref-tag word at 0x40c384. No `lui/addiu`, `ori` or data word yields 0x40c380 or 0x413ee0. [read: ELF scan]. Its input layout (7 qwords per vertex) matches no packet builder. [inferred] It is dead code. |

Branch precedence in `parts_tag_link` [read]: 0x400 (model[15]) > 0x200 (model[14]) > 0x100 (model[11]) > 0x20000 (model[12]/[13]) > 0x80 (model[10]) > the 0x1 / default branches (model[0], [2], [3], [4], [18]). Model `mAttribute & 0x200000` clears 0x20000 and 0x2000 and sets 0x4.

Survey corrections (vu1_timing.md):
- **Vertex blending exists.** Every program in this family except model[16] reads two per-vertex matrix addresses: VI11 from q0.w and VI12 from q1.w. When VI12 ≠ 0 it blends the two matrices with 5-bit weights. Model[16] reads one per-vertex matrix address (VI11) and does not blend. The survey's "no program reads indexed per-vertex matrices" is therefore wrong. [read]
- model[16] does have a selector: the shadow-map code, as listed above. [read]
- model[12]: the survey says reflection UVs are "written back through SQI". They are not. The SQI blocks copy two 7-qword GS A+D blocks from VU 0x1ae and replay the last 2 output vertices. Both passes go to the GS in **one** XGKICK. [read]
- model[11]: of its "2 kicks", one is a one-time kick of an A+D TEX0 packet held at VU 0x3ec. The geometry is drawn in one pass. [read]
- model[10]: the survey says "no lighting clamp". In fact the lighting is computed and clamped, then discarded; the vertex colour is constant. [read]
- model[14] is not a stencil pass. It is a per-vertex plane cull: a vertex is not kicked when the mask-space z is negative. [read]
- model[7]: the constant the microcode packet uploads to 0x3ea is never read by model[7]. Only model[9] reads 0x3ea/0x3eb. [read]

## 2. VU1 data memory map (family)

Global setup [read: ELF code at 0x14d7dc-0x14d820, inside the function that starts at 0x14d750]. The code builds the VIF words BASE 0x1c6, OFFSET 0x114, **ITOP 0x3ee**, UNPACK V4-32 16 qwords at 0x3f0, and UNPACK 1 qword at 0x3ee. So XITOP = 0x3ee, and every `n(VI06)` header read below is absolute address 0x3ee+n. Batch buffers sit at TOPS 0x1c6 and 0x2da, each 0x114 = 276 qwords. [inferred: the header layout below matches every EE upload.]

| VU addr | content | written by [read] | used by |
|---|---|---|---|
| 0x000.. | 4·J joint skinning matrices (world × offset, `update_matrix`). Joint j sits at 4j. The per-vertex q0.w/q1.w bytes are these VU addresses. | Ft tail: UNPACK `0x6c000000 \| J<<18` (`set_first_trans`) | all except 0x40c380, which uses the same scheme |
| 0x100-0x106 | Two GIF tags (regs ST, RGBAQ, XYZF2), the DAT_004d38f0 matrix, and a third tag | `make_specular_parts_trans3` (UNPACK `0x6c070100`) | model[13] only, not this family |
| 0x1ae-0x1b4 | GS block A: GIFtag (NLOOP 6, EOP 0, A+D), TEXA (TA1=0x80), CLAMP=0, TEX0=group texture, TEST=part TEST, ALPHA=part ALPHA, PRIM=part PRIM | `tag_make` env-plus ref (UNPACK `0x6c0e01ae`, 14 qwords, sent per group); contents from `set_group_env_plus_def` and `make_specular_parts_trans3` | model[12] |
| 0x1b5-0x1bb | GS block B: GIFtag (NLOOP 6, EOP 0), TEXA (0x80,0x80), CLAMP=5 (clamp/clamp), TEX0=light-map texture (TCC cleared), TEST=0x5020a, ALPHA=light-map Tag (0x68\|FIX<<32 additive, or 0x58), PRIM=part PRIM\|0x40 (ABE) | same | model[12] |
| 0x284-0x287 | Mask matrix `mModelMask`. After the part, the packet overwrites it with DAT_004d38b0 (the field is named `Unit`). | `make_mask_parts_trans` (UNPACK `0x6c040284`) | model[14] |
| 0x3e7 | Constant RGBA, V4-8 unsigned: (R,G,B) = light-map Col, A = part alpha | spec2/spec3 (UNPACK `0x6e0143e7`, data in the DMA tag) | model[11], [12] |
| 0x3e8-0x3ea | Columns 0-2 of DAT_004d39b0 ([inferred] the camera's view rotation) | spec2 (`0x6c0603e8`), spec3 (`0x6c0503e8`) | model[11], [12] |
| 0x3eb | H = normalize((0,0,-1) + R·normalize(L)), where R = DAT_004d39b0 and L = a light direction from the Ft light block. Spec3 reads offsets 0x60/0x70/0x80 = (0x3fc.x, 0x3fd.x, 0x3fe.x) = light 0. Spec2 reads 0x68/0x78/0x88 = the .z components = light 2. | spec2/spec3 | model[11], [12] |
| 0x3e8 | Refraction params (1792.0, 1936.0, rate, 0). Rate comes from the ex-work, default 0.01. | `make_refract_parts_trans` (UNPACK `0x6c0103e8`) | model[10] |
| 0x3ea, 0x3eb | (0,0,0,0) and integers (255,255,255,128) | the microcode packets of 0x40c2f0 (0x3ea only) and 0x40c310 (both) | model[9] |
| 0x3ec, 0x3ed | model[11]: 0x3ec = GIFtag (NLOOP 1, EOP, NREG 1, REGS=A+D) whose unused high REGS word (.w) holds the float `Rate`; 0x3ed = A+D TEX0_1 = light-map TEX0. model[12]: 0x3ec = (0,0,0,Rate). model[16]: 0x3ec/0x3ed = A+D TEX0_2 packet. | spec2 / spec3 / `shadowmap_draw` (`0x6c0203ec`) | model[11], [12], [16] |
| 0x3ed.w | Scale k | not written by any known builder | 0x40c380 |
| 0x3ee.z | "alpha" integer: `me0` = (fog+247)\|0x80 or the model ID \| 0x80. It goes to RGBAQ.A. | part trans `m90` (S-32 masked UNPACK `0x700103ee`) | all except [9] and [16] (which use constant A) |
| 0x3ef | (hr, hg, hb, 0xff0 as integer): base-colour scale (128.0 by default) and the XYZF2 w word (F=0xff) | part trans `m90` (`0x6c0103ef`) | all except [16] |
| 0x3f0-0x3f3 | Clip-test matrix ("Clip") | global upload / per-frame | all |
| 0x3f4-0x3f7 | World→screen matrix ("Screen") | same | all |
| 0x3f8-0x3fb | Lc: light-colour matrix. Column i = colour of light i; column 3 = ambient. | Ft body (`0x6c0803f8`), `mpLc` | [7], [9], [12], [14], [15], [10] (discarded) |
| 0x3fc-0x3ff | Lv: light-direction matrix. Light i = (c0[i], c1[i], c2[i]); c3 = bias. | Ft body, `mpLv` | same |
| 0x3f0-0x3ff in the shadow pass | `SHADOWMAP_VU_MATRIX` m[0..3]: m[0] light world→clip, m[1] light world→screen, m[2] colour matrix, m[3] texture matrix. Later re-uploads of m[4]/m[5] go to 0x3fc. | `shadowmap_draw` (`0x6c1003f0`, `0x6c0403fc`), `make_light_view_mat` | model[16] |

### Batch layout (all members) [read: `tag_make`]
A chunk holds at most 24 vertices. The VIF packet is: STMASK 0xc0c0c0c0, STCYCL 4/4, UNPACK V4-32 1 qword @TOPS+0 (FLG). That qword is the GIF tag: NLOOP=n, EOP=1, PRE=0, FLG=PACKED, NREG=3, REGS = ST(2), RGBAQ(1), XYZF2(4). After it come 4 qwords per vertex at TOPS+1+4i:

- q0 = (px, py, pz, a): V3-32 masked (keeps w). a = matrix-A address, from `MOD_MATRIX.v[0]` (S-8 unsigned, STCYCL 4/2).
- q1 = (nx, ny, nz, b): V3-32 masked. b = matrix-B address, from `MOD_MATRIX.v[1]`. b = 0 means no blend.
- q2 = (u, v, ?, ?): V2-16 unsigned (`0x6518c003`). These are 4.12 ST for ITOF12. model[7] pass 2 reads them as 1.15 (ITOF15).
- q3 = V4-5 (`0x6f188004`) of the 16-bit `MOD_MATRIX_W` h: (8·(h&31), 8·((h>>5)&31), 8·((h>>10)&31), 128·(h>>15)). Weight = field·8/248 = field/31.
  - VI07 = q3.z. Bit 0x10 (bit 11 of h) = "don't draw the triangle ending here" (strip start).
  - Bit 0x08 (bit 10 of h) = winding parity, used only by model[11].

Each chunk ends with MSCNT. Strips continue across chunks, because the chunks are plain 24-entry slices of the vertex arrays [read `tag_make`]. Programs whose kicks re-program the GS between chunks must therefore replay vertices; see model[7], [9] and [12].

## 3. Base recap (0x40c280), the shared core

This section only defines the symbols used below; `model-base.md` has the authoritative description.
- Weights [read 0x40c280 @0050,0054]: Wa = itof0(q3.x)·(1/248), Wb = itof0(q3.y)·(1/248).
- Matrix [read @0055-0065]: if b ≠ 0, for each column k, M.ck = A.ck·Wa (MULAx) + B.ck·Wb (MADDy); then VF26-29 are reloaded from 0x3f0. If b = 0, M = A with no weight applied.
- Normal and position [read @0066-0072]:
  - nW = M.c0·nx + M.c1·ny + M.c2·nz (MULAx, MADDAy, MADDz; the w lane is computed too).
  - pW = M·(px,py,pz,1).
- Light [read @0073-0080]: L = max(Lv.c0·nW.x + Lv.c1·nW.y + Lv.c2·nW.z + Lv.c3·1, 0), all 4 lanes.
- Colour [read @0022-0025, 0083-0086, 0092, 0108]:
  - Lc' = Lc with every column multiplied lane-wise by (hr,hg,hb,128) taken from 0x3ef.
  - C = min(Lc'.c3·L.w + Lc'.c0·L.x + Lc'.c1·L.y + Lc'.c2·L.z, (255,255,255,128)). The order is MULAw first.
  - RGBAQ = (ftoi0 C.x, ftoi0 C.y, ftoi0 C.z, alpha = 0x3ee.z).
- Screen [read @0077-0081, 0085, 0105, 0110]: S = Screen·pW; Q = 1/S.w (DIV); XYZ = ftoi4(S.xyz·Q); w word = 0x3ef.w.
- ST [read @0082, 0107]: ST = (itof12 u·Q, itof12 v·Q, Q, 0). MR32 sets z=1, w=0 before MULq.
- Clip [read @0088-0091, 0106, 0110, 0122-0124]: K = Clip·pW; CLIPw.xyz K. The w word becomes 0x3ef.w | 0x8000 (ADC) when `(VI07 & 0x10) + FCAND(0x3ffff)` ≠ 0, i.e. when the flag is set or any of this vertex and the two previous ones is outside the clip volume.
- Output: GIF tag (copied from TOPS+0), then 3 qwords per vertex (ST, RGBAQ, XYZF2) right after the input (VI02 = TOPS+1+4n). One XGKICK per chunk.

The loop is software-pipelined: colour, clip and store for vertex i overlap with the transform of vertex i+1 and the blend of vertex i+2's matrix [read @0083-0127]. Every member except 0x40c380 keeps this pipeline shape.

## 4. Per-program maths

### model[14] 0x40c360: mask (plane cull) [read unless noted]
Identical to 0x40c280 except for the following.
- Mask matrix Mk is held in VF26-29, loaded from 0x284-0x287 @0077-0080 and again @0110-0113 for each vertex. So the clip matrix is no longer resident.
- @0088-0092: ACC chain `Mk·pW` (MULAx VF26 … MADDw VF29·1 → VF30). In the same slots, LQI reloads VF26-29 from 0x3f0-0x3f3 (VI06+2). The upper instructions read the old register values, so this product uses Mk. Then @0093-0096 compute K = Clip·pW (base order).
- @0093: VI01 = 0x20. @0096: FMAND VI01, VI01 → VI01 = MAC & 0x20 = the sign flag of the z lane.
  - [inferred] This is the MAC flag of slot 0092 (Mk·pW): FMAND reads flags 4 cycles back, and nothing between 0092 and 0096 should stall. If a stall were added, it would read slot 0093's flags instead (ACC = Clip.c0·x).
- @0118: VI05 += VI01. @0120: VI05 += FCAND. So ADC is set when flag&0x10 is set, or when any of the 18 clip bits is set, or when **(Mk·pW).z < 0** for this vertex (−0.0 has its sign flag set, [inferred]).
- In the blend path, the reload of VF26-29 from 0x3f0 is dropped (@0103-0109 lower NOPs), because @0110-0113 reload the mask instead.
- Everything else (lighting, ST, colour, GIF output) is the same as 0x40c280. One kick per chunk.

### model[15] 0x40c370: semi (screen-space UV) [read]
Diff against 0x40c280:
- @0005: VF19 = [0x3ee] (only VF19.w survives, unused). @0047-0050 at each batch start:
  - VF19.x = 237.0, VF19.y = 127.0, VF19.z = VF00.z + VF00.w = 1.0.
  - The `LOI 0.5` on @0049 is dead: no instruction reads I before @0113 reloads it. I checked the raw word at @0050: upper 0x004004c3 = ADDw.z, so this is not a decoder error.
- The vertex q2 (input ST) is never loaded (@0056 NOP in place of the base's LQ VF19, 2(VI03)).
- ST source:
  - @0087/@0136: VF21.xy = nW.xy·VF19.z (MULz). VF21.zw = (1,0) via MR32 @0081/@0129.
  - @0113-0116: ACC = 0 (SUBA); ACC.xy = Sq.xy·(1/1024) (MULAi, I set by LOI @0113), where Sq = S.xyz·Q is the projected screen position before FTOI4; ACC.xy −= (237,127)·(1/1024) (MSUBAi); VF21.xyz = ACC + VF21·1.
  - @0121: VF21.xyz ·= Q.
  - Output ST = ((Sq.x/1024 − 237/1024 + nW.x)·Q, (Sq.y/1024 − 127/1024 + nW.y)·Q, Q, 0). The arithmetic order is (Sq·I − c·I) + n·1.
- Colour, lighting, clip, ADC and the output format are the same as 0x40c280. The texture is the part's own group TEX0, because the packet is the ordinary `make_semi_parts_trans` one [read]. [inferred] The 237/127 offsets have no obvious relation to the 1792/1936 viewport offsets that model[10] uses.

### model[10] 0x40c320: refraction [read]
The ST generation is the same code as model[15] (@0084/0133 MULz; @0110-0113; @0118 MULq), with these differences:
- VF19 = [0x3e8] = (1792, 1936, rate, 0), loaded @0005.
- ST = ((Sq.x·I − 1792·I) + rate·nW.x)·Q, ((Sq.y·I − 1936·I) + rate·nW.y)·Q, Q, 0), with I = 1/1024.
- Colour is constant: @0023 VF23 = ftoi0(VF17) = (int hr, int hg, int hb, 128). Then @0028 sets VF23.w = alpha (0x3ee.z). The base's per-vertex `FTOI0 VF23, VF22` is removed (@0109 NOP). The lighting chain @0085-0094 still runs and clamps, but its result is never stored.
- Input ST (q2) is not loaded.
- EE side (`make_refract_parts_trans`) [read]:
  - Before the draw it BITBLTs the 512×224 frame region at (0,0) of the frame-buffer TBP into TBP 0xf00, local→local (TRXREG 0x200×0xe0).
  - It sets TEXA (TA0=TA1=0x80) and CLAMP = 0x37c007fc00a (region clamp 0..0x1ff in u; [inferred] 0..0xdf in v).
  - Afterwards it restores TEXA=0x80<<32 and CLAMP=0.
  - [inferred] 1792 = 2048−256 and 1936 = 2048−112. So (Sq−offset)/1024 maps the 512×224 viewport to texel coordinates of a 1024-unit texture: refraction samples the copied frame, displaced by rate·nW.xy.

### model[11] 0x40c330: specular / light-map pass (spec2) [read]
This program is restructured. Only the blend/transform skeleton is shared with 0x40c280.
- Init (@0000-0028):
  - VF25 = (128,128,128,128). There is no 255 LOI: @0002-0003 use I=128.
  - Header load as in the base for VF17.xyz, VF24 (0x3ef), VF26-29 (Clip) and VF01-04 (Screen).
  - VF09-12 = 0x3e8-0x3eb, not scaled (R c0..c2 and H).
  - VF25.w = [0x3ec].w = Rate.
  - VF23 = [0x3e7] = the constant RGBA, for the whole program (@0008's FTOI0 is overwritten @0023).
  - VI14 = 8, VI13 = 0x10. Lc and Lv are not loaded; VF05-08 are reused as scratch.
- One-time kick (@0029-0035, the first MSCNT after MSCAL): if [0x3ec].z ≠ 0, XGKICK 0x3ec. That 2-qword A+D packet sets TEX0_1 to the light-map texture. Spec2 always writes z = 14, so it always kicks. Later MSCNTs resume at @0133 (B L0036) and do not kick again.
- Per vertex (prologue @0047-0082, loop @0083-0129). Blend as in the base, but VF26-29 are restored from absolute 1008-1011 (0x3f0).
  - pW = M·p (base order). nW as in the base.
  - **Screen, in a different order** (@0075-0078, 0121-0124): S = Screen.c3·1 (MULAw) + c0·x + c1·y + c2·z.
  - View normal (@0079-0082, 0126-0129): nV = R.c0·nW.x + R.c1·nW.y + R.c2·nW.z + VF00·1, so nV.w = 1.
  - @0083 Q = 1/S.w. @0083-0086: K = Clip·pW. @0090: CLIPw K.
  - @0087-0088 (OPMULA VF19,VF12; OPMSUB VF19,VF12,VF19): X = nV × H = (nV.y·H.z − H.y·nV.z, nV.z·H.x − H.z·nV.x, nV.x·H.y − H.x·nV.y).
  - @0091-0092: ST.xy = 0.5 + X.xy·Rate. ADDAi puts 0.5 in ACC (I from LOI @0090), then MADDw by VF25.w. ST.zw = (1,0).
  - @0107: ST ·= Q (xyzw).
  - @0093: Sq = S.xyz·Q. @0115: ftoi4.
  - RGBAQ = constant [0x3e7] (RGB = light-map colour, A = part FIX alpha or alpha).
- **Screen-space back-face cull** (@0106-0125):
  - VF05/VF06 hold the float Sq of the previous two vertices. They are shifted by MOVE @0108-0109, which reads old values in the same slots. a = Sq(i−2) − Sq(i), b = Sq(i−1) − Sq(i).
  - @0113-0114: OPMULA ACC,b,a; OPMSUB VF00,a,b. The result is discarded, but the flags give sign(d.z) with d.z = b.x·a.y − a.x·b.y.
  - @0118: FMAND VI06 = MAC & 0x20. It sits in the IBNE delay slot. [inferred] It reads the flags of @0114.
  - If the vertex flag bit 0x08 is set, the triangle is culled when d.z < 0. Otherwise (@0119-0120) the flag is inverted, so it is culled when d.z ≥ 0.
  - ADC = (flag&0x10) | FCAND | cull (@0106, 0110, 0121-0125).
  - At the start of an MSCAL, VF05/VF06 hold whatever the previous program left. [inferred] This is harmless, because strip starts carry the 0x10 flag. Across chunks they hold the true previous vertices.
- Output: same 3-qword format and kick per chunk as the base.
- EE side [read `make_specular_parts_trans2`, `parts_tag_link`]:
  - The part is drawn only once, in the semi OT, and not in the opaque chain.
  - Before the draw: TEXA (0x80,0x80) and CLAMP=5. Part env with ALPHA = Lmap Tag (0x68\|FIX<<32 gives Cs·FIX+Cd; 0x58 gives Cs·Ad+Cd) and PRIM with FGE cleared and ABE set.
  - After the draw: TEXA=0x80<<32 and CLAMP=0.

### model[12] 0x40c340: lit base + specular light-map, two passes in one kick (spec3) [read]
- Init (@0000-0031): as in the base (header, Lc scaled by 0x3ef, Lv), with these additions:
  - VF30.w = [0x3ec].w = Rate. @0005: MR32 moves it to VF31.z. VF31.w = 1/248 is set @0027, after the header loads.
- First chunk after MSCAL (@0032-0075):
  - VF21 = VF30 = the chunk GIF tag. VF30.x = n (MFIR @0041), so its EOP is cleared.
  - It copies 0x1ae-0x1b4 to out+0..6, VF30 to out+7, and sets VI08 = out+8 (pass-1 vertices).
  - It copies 0x1b5-0x1bb to VI09 = out+8+3n, then VF21 (the original tag, EOP set), and sets VI09 = out+16+3n (pass-2 vertices).
- Later chunks (@0172-0249, reached because the loop's [E] @0170 makes the next MSCNT resume at @0172):
  - Pass-1 tag NLOOP = n+2. Pass-2 tag NLOOP = original+2: MTIR/MFIR of the 16-bit word, which sign-extends into the unused bits 16-31.
  - Before the new vertices of each pass it **replays** the last 2 output vertices (6 qwords) of the previous chunk of the same pass (−6(VI08), −6(VI09)).
  - Kick image: [A+D block A][tag n+2][2 replayed + n vertices][A+D block B][tag n+2, EOP][2 replayed + n vertices].
  - [inferred] The replay is needed because the PRIM writes in each A+D block reset the GS vertex queue between passes.
  - Size check: 4n+1 + 16 + 6(n+2) = 269 qwords for n=24, which fits in the 276-qword buffer.
- Per vertex (prologue @0076-0113, loop @0114-0168):
  - Weights load only .xy (LQ.xy/ITOF0.xy/MULw.xy), which keeps VF31.z = Rate.
  - Blend as in the base; VF26-29 are restored from 0x3f0.
  - nW, pW, L, Screen and Clip use the base's order.
  - Pass-1 colour (@0118-0121, 0131, 0135): C.xyz = Lc'.c3·L.w + Lc'.c0·L.x + Lc'.c1·L.y + Lc'.c2·L.z; MINI.xyz with (255,255,255); ftoi0.xyz. A = 0x3ee.z.
  - nV (@0114-0117): R.c0·nW.x + R.c1·nW.y + R.c2·nW.z + VF00·1, with R = 0x3e8-0x3ea loaded into VF13-15 @0100-0102 / @0151-0153.
  - @0128-0129: X = nV × H (VF16 = H = 0x3eb).
  - @0130-0134: ST2.xy = 0.5 + X.xy·Rate. ST2.zw = (1,0).
  - Pass 1: ST1 = (itof12 u, itof12 v, 1, 0)·Q, RGBAQ = C.
  - Pass 2: ST2·Q, RGBAQ = [0x3e7] (constant).
  - Both passes store the same XYZF2 (@0155-0156) and get the same ADC (@0164-0165). ADC = (flag&0x10) + FCAND, as in the base. There is no back-face test.
- GS state [read `set_group_env_plus_def`, spec3]:
  - Pass 1 uses the group texture, the part's TEST/ALPHA/PRIM and REPEAT wrap.
  - Pass 2 uses the light-map texture (TCC=RGB), CLAMP, TEST 0x5020a (Z GEQUAL), the additive ALPHA from the Lmap Tag, and PRIM|ABE.

### model[7] 0x40c2f0: alternating lit pass / second-UV pass [read]
Chunks alternate. Odd chunks are geometry, processed with the base maths. Even chunks are UV-only data for a second pass over the previous odd chunk.
- Chunk 1 (@0031-0131): 0x40c280's code with no changes to the maths (diff = register bookkeeping only). @0043-0044 set VI15 = VI14 = out+1. The XGKICK @0131 carries [E].
- Even chunk (@0133-0182):
  - Replay: 6 qwords from VI14. On the first even chunk that is pass-1 v0/v1. [inferred] That is harmless, because strip starts carry ADC.
  - Then VI14 = VI08−6.
  - Tag copied with word.x = raw NLOOP word + 2 (ISW.x).
  - Per vertex: ST = (itof15(q2.u), itof15(q2.v), 1, 0) · Qprev, where Qprev = VF17.z of the pass-1 output ST qword at VI15 (`MULz.xyzw`). Note: the multiplier is Q itself, so ST = (u/32768·Q, v/32768·Q, Q, 0).
  - RGBAQ = integers (64,64,64,32) (@0159-0162).
  - XYZF2 = the pass-1 output XYZF2 qword copied verbatim, ADC included (VI15 advances by 3).
  - Only q2 of the even chunk's 4-qword vertices is read.
- Odd chunk ≥3 (@0184-0215, then B L0049):
  - Replay the last 2 vertices of the previous odd chunk (from VI14).
  - NLOOP+2. VI15 = the first new vertex. Then the normal lit loop.
- [inferred] The texture and blend change between passes would have to come from the EE stream (no A+D in the kicks). No builder for that stream is known (see section 1).

### model[9] 0x40c310: lit pass + 1-D toon/ramp pass [read]
Same chunk alternation as model[7]. Differences:
- @0000-0001: VF23 = integers (0x80,0x80,0x80,0x80). Lc is **not** scaled by 0x3ef (the MULs are removed), and the alpha MFIR is removed.
- Pass 1 (lit chunk):
  - @0096: MINIw.xyzw VF22, VF22, VF00w clamps C to ≤ 1.0 (all lanes).
  - FTOI0 is removed, so pass-1 RGBAQ is the constant 0x80 grey.
  - @0112: MR32.w VF21, VF22 → ST.w = C.x, the clamped intensity. This happens after `MULq.xyzw VF21` @0111. [inferred] The MR32 lands last, so ST qword = (u·Q, v·Q, Q, I) with I = min(Lc·L, 1).x. The GIF ignores ST word w.
- Pass 2 (@0165-0185):
  - VF20 = [0x3ea], VF18 = [0x3eb] = integers (255,255,255,128).
  - Per vertex: VF17 = pass-1 ST qword. ACC.x = VF00.x + VF17.w; ST.x = ACC.x + c.x·1, with c = 0x3ea = 0.0. ST.yzw = (0, 1, 0) (MR32.yzw of VF00). ST ·= VF17.z (Q).
  - Output = ((I + 0)·Q, 0, Q, 0), RGBAQ (255,255,255,128), XYZF2 copied from pass 1.
- **Register bug:** VI06 is XITOP, the header base. @0044 and @0213 overwrite VI06 with the output pointer, which is used as the pass-2 source. The blend paths @0065 and @0104 then reload VF26-29 ("restore Clip") from VI06+2, which is now inside the output buffer.
  - So after any blended vertex, the clip matrix is garbage and the ADC culling is wrong. Positions and colours are not affected.
  - @0032 loads VI15 = [0x3ea].x and never uses it.
  - [inferred] This was harmless in shipping only because model[9] is never selected.

### model[16] 0x40c390: shadow-map render [read]
A separate, compact pipeline. It shares only the conventions with 0x40c280.
- Init (@0000-0023):
  - VF26-29 = 0x3f0 (m[0], light clip). VF01-04 = 0x3f4 (m[1], light screen).
  - VF05-08 = 0x3f8 (m[2], colour matrix). VF09-12 = 0x3fc (m[3] texture matrix; later m[4]/m[5]).
  - No header colour, alpha or fog word is used.
- Per vertex: one matrix A = [VI11 = q0.w] (@0033-0036, 0058-0061). VI12 and the weights are loaded and converted but **never used**, so there is no blending. q1 (the normal) is not read.
  - pW = A·p (@0037-0040, 0062-0065), base order.
  - S = Screen·pW; Q = 1/S.w (DIV @0051/0076); XYZ = ftoi4(S.xyz·Q).
  - K = Clip·pW: chain @0077-0078 → @0054-0055 on a copy VF18 = pW (MOVE @0044/0069). CLIPw @0067.
  - **ST = Mtex·pW, unchanged** (@0056-0061, xyzw, no multiplication by Q). The GS divides by its own Q = Mtex row z (projective texturing).
  - RGBAQ = ftoi0(Mcol·pW) for all 4 lanes, with **no clamp** (@0048-0051, 0066).
  - XYZF2 w word: ISW stores −VI05 every time (@0073-0075), with VI05 = (flag&0x10) + FCAND. Drawn vertices get w = 0 (F = 0). Culled vertices get 0x10000−VI05, which has bit 15 set (ADC).
- Control: the [E] is at @0024, so each MSCNT resumes at @0026. The pipeline tail of the previous chunk (@0029-0036) runs at the start of the next chunk. On the first chunk it computes junk that is never stored. Each chunk ends with `XGKICK 0x3ec` (the TEX0_2 A+D packet) @0080, then `XGKICK VI02` (the geometry) in the branch delay slot @0082. That is two kicks per chunk, the A+D packet first.
- EE matrices [read `make_light_view_mat`, shadow types other than 3]:
  - Mcol gives RGBA = (128, 128 + (127.5/r)·zL, 128, 128).
  - Mtex gives ST = (0.5 + 0.5·zL/r, 0, 1).
  - zL = light-camera z, r = sphere radius. For type 3, Mcol = constant 128 and Mtex = (1,0,0) on the constant column.

### 0x40c380: tangent-space light vector (dead) [read]
- Init: as in the base, plus VF08.xyz = 4096 and VF08.w = [0x3ed].w (@0027-0029), and VF22.xyz = 0. Both are re-done per chunk @0035-0037.
- Vertex = 7 qwords: T0, T1, T2, then the base's q0-q3. VI02 = TOPS+1+7n. The loop is not pipelined (@0055-0148).
- Blend and pW as in the base (restores VF26-29 from VI06+2).
- @0082-0086 transpose the 3×3 of M in place, so VF13..15 = rows of M. MR32/ADDbc pairs read old values in the same slot. VF15.w = m2x is junk.
- lM = Mᵀ·(VF05.z, VF06.z, VF07.z) = Mᵀ·(light 2 direction) (@0089-0091). Then lT = T0·lM.x + T1·lM.y + T2·lM.z (@0095-0097).
- P = ERLENG(lT.xyz) = 1/|lT| (@0100). The scale k = VF08.w is applied before the clamp: lT.xyz ·= k (@0101), then lT = max(lT,0) (@0105). Then RGB = ftoi0(lT.xyz·P) (@0107-0111, 0130), with no 255 clamp. A = 0x3ee.z.
- S, Q, ST (itof12) and Clip/ADC are as in the base, but computed in sequence.
- Screen bounding box: VF08.xyz = min(VF08, Sq), VF22.xyz = max(VF22, Sq) (@0132-0133). After the chunk they are stored to 0x3eb and 0x3ec (@0149-0150).
- This is the only program in the whole set that uses an EFU instruction. I checked the raw word @0100: lower 0x81c0973f = ERLENG VF18. The decoder output is correct.

## 5. Differences at a glance (versus 0x40c280)

| prog | input ST | colour | extra cull | ST/UV | passes per chunk |
|---|---|---|---|---|---|
| [14] | yes | lit | (Mk·pW).z<0 | base | 1 |
| [15] | no | lit | — | (Sq−(237,127))/1024 + nW.xy, ×Q | 1 |
| [10] | no | constant 0x3ef/alpha | — | (Sq−(1792,1936))/1024 + rate·nW.xy, ×Q | 1 |
| [11] | no | constant 0x3e7 | screen back-face (parity bit 0x08) | 0.5 + Rate·(nV×H).xy, ×Q | 1 (+ one-time TEX0 kick) |
| [12] | yes | lit / constant 0x3e7 | — | base / 0.5 + Rate·(nV×H).xy | 2 in one kick |
| [7] | yes / UV2 | lit / (64,64,64,32) | — | base / itof15(UV2)·Q | alternating chunks |
| [9] | yes | 0x80 / (255,255,255,128) | — | base / (I·Q, 0, Q) | alternating chunks |
| [16] | no | Mcol·pW unclamped | — | Mtex·pW (projective) | 1 (+ TEX0_2 kick per chunk) |

## 6. Shader notes
- The common vertex stage is 2-matrix blending: M = A·Wa + B·Wb when b ≠ 0, else A unweighted. Weights are field/31 from the 5-bit fields, computed as `itof(8·f)·(1/248)`. Blend the matrices, not the transformed positions. Lighting uses nW without normalisation.
- Use the ADC flag as a triangle kill: triangle (i−2, i−1, i) of a strip is dropped when vertex i has ADC. ADC = flag bit 0x10, OR any of the 3 vertices outside the Clip-matrix volume, OR the program's extra test (mask plane, back-face). A clip-distance approach does not match this, because the PS2 drops the whole triangle, and only on the 3rd vertex's test.
- Strips continue across 24-vertex chunks. The replays in [7], [9] and [12] only reconstruct this. A native renderer should treat each part group as one strip stream.
- For the screen-space UVs of [10]/[15]: S = Sq·Q and Q = 1/w are interpolated linearly by the GS and then divided. That is an ordinary perspective-correct varying of (Sq/1024 − c + k·nW.xy), with Sq the projected GS coordinate including the 2048 offsets. [10] samples a 512×224 copy of the frame buffer, made before the part is drawn.
- [11]/[12] light map: uv = 0.5 + Rate·(nV × H).xy in view space, clamped addressing, additive blending (FIX or dest-alpha). [12] also draws the normal lit pass first, with identical positions (Z GEQUAL).
- [16]: projective texture coordinates (s,t,q) = Mtex·p; vertex colour Mcol·p, wrapped to 8 bits, no clamp; fog word 0.
- Float exactness: keep the MULA/MADDA orders given above. model[11]'s Screen product adds c3 first.

## 7. Open questions
1. ITOP = 0x3ee is set by the function at 0x14d750 [read: code bytes]. The function is not in the decomp set; confirm it runs before every model draw and is not changed by the shadow path. That path only re-issues BASE/OFFSET 0x288/0xb0 in `shadowmap_draw` [read].
2. model[7], [9] and 0x40c380 have no static selector. I scanned for `sb rX,2(rY)` with constants, `lw 0x1a0` followed by constant table offsets, `lui/addiu` and data words. Could a runtime path (data-driven Vu_type through other classes) still reach [7]/[9]? If one did, model[9]'s VI06 bug would be visible.
3. model[11] kicks the light-map TEX0 only once per MSCAL. A part with more than one group re-sends its group TEX0 through DIRECT before later chunks, so groups after the first would be drawn additively with their diffuse texture. Is that a latent bug, or are spec2 parts always single-group?
4. model[15]: what are the 237/127 offsets for, and was VF19.z meant to be 0.5 (the dead `LOI 0.5` @0049)? The behaviour is k = 1.0.
5. FMAND timing in [14] (@0096) and [11] (@0118) assumes the flags of exactly the slot 4 earlier and no stalls. An emulator check (PCSX2 flag instances) would confirm this.
6. The spec2 and spec3 EE structs place `Col` and `Lv` at different `mpFt` offsets, so spec2 builds H from light 2 and spec3 from light 0. Check that this is intended and not a decomp struct error. Both files claim byte-exact matching.
