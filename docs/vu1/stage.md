# VU1 stage (SCR) programs and the simple blood decal

Scope: the simple (non-clipping) programs in the stage table `0x455090`, plus the simple blood decal program.
Covered tags: 0x40c3d0, 0x40c3e0, 0x40c3f0, 0x40c420, 0x40c430, 0x40c440, 0x40c490, 0x40c4a0, 0x40c4e0.
Also covered: the stub tags 0x40c470 and 0x40c480, and the MSCAL-only tag 0x40c4b0.
The clipping programs (stage[4..7], stage[22], 0x40c4f0) belong to another family and are mentioned only where selection is concerned.

Conventions:
- "slot" = instruction index in `/home/user/scratch/vu1/<tag>.txt`. A citation like `0x40c3d0 @0039-0058` means slots 39 to 58 of that listing.
- `p` = vertex position (object coordinates as uploaded), `Ws` = world-to-screen matrix, `Wc` = world-to-clip matrix.
- Matrices are held column-wise in VF registers: `Ws.c0..c3` = VF01..VF04, `Wc.c0..c3` = VF26..VF29.
- `k` = index of the vertex inside the current batch. N = NLOOP of the batch.
- Every claim is tagged **[read]** (from instructions, decomp source or ELF bytes) or **[inferred]**.

---

## 1. Program table

| tag | data (qwc) | instr | selected by | condition (C++ file) |
|---|---|---|---|---|
| 0x40c3d0 | 0x415260 (0x21) | 64 | stage[0] | `classSCR::entry` 0x223e30: part not "scissor" (attr 0x40 clear), attr 0x4 clear, no point light touches the part sphere (`c_scr/223e30_entry.cpp`). Also the initial micro tag set by `tag_make` when part flag 0x4 is clear (`c_scr/222dd0_tag_make.cpp`, `mpTrans_tbl->mpData[0]`). **[read]** |
| 0x40c3e0 | 0x415470 (0x39) | 112 | stage[1] | as stage[0] but attr 0x4 set (initial tag: `mpData[1]`). **[read]** |
| 0x40c420 | 0x417ec0 (0x2b) | 84 | stage[2] | as stage[0] + `light_hit()` returned 2 **[read]** |
| 0x40c430 | 0x418170 (0x2d) | 88 | stage[3] | as stage[1] + `light_hit()` returned 2 **[read]** |
| 0x40c3f0 | 0x415800 (0x39) | 112 | stage[11], [12], [15], [16] | `classSCR::entry(QWORD*)` 0x223ac0: `vu_type = 11 + (attr&4 ? 1 : 0)` (`c_scr/223ac0_entry.cpp`). This entry is called only from `classWATER_SURFACE::scr0_stencil_tag` (jal at 0x30609c), which renders the scene mirrored (`mirror_mat[1][1] = -1`, `c_water/305940_scr0_stencil_tag.cpp`). **[read]** |
| 0x40c440 | 0x418440 (0x40) | 126 | stage[13], [14], [17..20] | 0x223ac0 would select 13/14 when `light_hit` returns 2. However, 0x223ac0 stores `mLight_num = 0` at its start (`sw $zero,0x2210($a0)` at 0x223b08) and nothing in the loop writes it, so the light test never runs. **[read]** Consequence: 13/14 are never selected, and 15..20 are above the reachable maximum of 14. No known selector reaches this program. **[inferred]** |
| 0x40c490 | 0x41ad00 (0x21) | 64 | stage[21] | 0x223e30: the model's `mAttribute & 0x80000000` (whole model, every part) **[read]** |
| 0x40c4a0 | 0x41af10 (0x28) | 74 | stage[10] | no selector found. Neither entry function can produce 10, and no other `set_parts_vu_type` call exists: there are only 3 `jal 0x221830` in the ELF, all inside 0x223ac0/0x223e30. **[read]** |
| 0x40c4e0 | 0x41d510 (0x1f) | 60 | blood decal | `classSCR_BLOOD::make_parts_tag` 0x384310 (default). `classSCR_BLOOD::draw` 0x384880 picks it when the smear sphere is inside the view volume and does not cross it. 0x40c4f0 is used when the sphere crosses, and the micro tag is replaced by the "next" tag when the sphere is fully outside (`c_scrblood/384880_draw.cpp`). **[read]** |
| 0x40c470 | 0x41ace0 (1) | 0 | stage[8] | unreachable, see §7 **[read]/[inferred]** |
| 0x40c480 | 0x41acf0 (1) | 0 | stage[9] | unreachable, see §7 |
| 0x40c4b0 | 0x41f530 (1) | 0 | stage[23], model[20] | stage[23]: no selector found. model[20]: `classSHADOW` passes vu 20 for every part after the first (`c_shadow/3c1be0_shadowmap_draw.cpp` MODEL_DRAW, `3bf470_shadowreflect_draw.cpp`, `3bfd60_shadowplanner_draw.cpp`). **[read]** |

### 1.1 vu_type computation

`classSCR::entry(unsigned no)` 0x223e30 does the following for each visible part **[read]** (`c_scr/223e30_entry.cpp`):

```
if (model.mAttribute & 0x80000000)  vu_type = 21
else {
  base    = (part.Attribute & 0x40) ? ((part.Attribute & 4) ? 5 : 4)    // "scissor" part, straddles view volume
                                    : ((part.Attribute & 4) ? 1 : 0)
  vu_type = base + (mLight_num ? light_hit(part) : 0)                   // light_hit returns 0 or 2
}
```

How attr 0x40 gets set **[read]**:
- It is forced when the parts-table attr has bit 0x100.
- It is forced in the 0x40000000 system mode for semi parts.
- It is then cleared again unless `Vu0ViewClipFlagNeg(DAT_004d3ab0, sphere) & 0xf0`, that is, unless the sphere actually crosses a view plane.

So +4 means "straddles", and selects the clipping programs (another family).

`light_hit` **[read]** (0x223e30 inline; retail code at 0x223b98 is the same in 0x223ac0):

```
for i in 0..mLight_num-1:
   d = Lv[0..2][i] - sphere.xyz            // Lv is stored transposed: row r = coordinate r of lights 0..3
   if |d|^2 < (sphere.r + Lc[i][3])^2: return 2
return 0
```

- `mLight_num` = return value of `classLIGHT::apply(&DAT_00503b80, model)` (0x225f10) **[read]**.
- Reachable stage slots from known code: 0..7, 11, 12, 21, plus 22 (shadow-map pass, `classSHADOW::packet_scr_draw` with vu 22) **[read]**.
- Never selected: 8, 9, 10, 13..20, 23 **[inferred from the full caller set above]**.

---

## 2. DMA / VIF structure and VU1 data memory

### 2.1 Per-frame global packet (classMD_SYS at 0x4d3610, built at 0x14d750)

**[read]**, from retail disassembly 0x14d7dc-0x14d8a0. The function is called with `this = 0x4d3610` from 0x1e9d24. One 0x150-byte packet is built per write buffer:

- `cnt qwc=19`.
- `BASE 0x1c6`, `OFFSET 0x114`, `ITOP 0x3ee`.
- `UNPACK V4-32 16 qw -> 0x3f0..0x3ff`.
- `UNPACK V4-32 1 qw -> 0x3ee` with data `(0, 0, 0, w)`. The initial w is 1.0f.
- Per frame, the function ending at 0x14d734 copies the float at 0x4e4818 into that w (`lwc1 0x1208; swc1 0x13c`). 0x4e4818 is set to 1.0 at 0x142f5c and loaded from scene data (+0x28) at ≈0x2e26a0. **[read]**

Consequences **[inferred]**:
- Double buffers for batch data are at 0x1c6 and 0x2da, 276 qw each.
- ITOP = 0x3ee for all SCR programs. Every program reads its "header" from ITOP. Some also use the absolute addresses 1006/1007/1008.../1020..., which agree only because ITOP = 0x3ee.

### 2.2 Header block (ITOP = 0x3ee)

| VU addr | written by | contents | used as |
|---|---|---|---|
| 0x3ee.x,y | MD_SYS packet | 0 | unused |
| 0x3ee.z | per-part VIF in `mTrans` (`get_env_work` 0x2234d0: `STMASK 0xffffffcf; UNPACK S-32 (masked) -> 0x3ee`, only .z unmasked) **[read]** | 8-bit tag. Per group, `(mCtx + 0xf7) \| 0x80` when the group has a ctx byte; otherwise `(hash(pWork) % 59 + 1) \| 0x80` = 0x81..0xBB **[read]** | output **alpha** (RGBAQ.A) of stage[0..3], 0x40c3f0 and 0x40c440 |
| 0x3ee.w | MD_SYS packet (0x4e4818, default 1.0) | fog scale `fs` | fog multiplier (§3.6) |
| 0x3ef | per-part VIF in `mTrans` (`UNPACK V4-32 -> 0x3ef`) **[read]** | (128.0f, 128.0f, 128.0f, int 0xff0) | light-colour scale (lit programs); raw RGBA in stage[21] |
| 0x3f0..0x3f3 | MD_SYS packet (global), or per-part `MD_MOVE_SCR_PARTS_TRANS` for moving parts (0x223e30, `UNPACK 8 qw -> 0x3f0`, order mWc then mWs) **[read]** | Wc (world->clip, guard-band clip matrix) | VF26..VF29 or reloaded |
| 0x3f4..0x3f7 | same | Ws (world->screen incl. GS offset) | VF01..VF04 |
| 0x3f8..0x3fb | SCR first trans (`set_first_trans` 0x2233e0 / 0x223ac0: `STCYCL 4,4; UNPACK V4-32 8 qw -> 0x3f8`) **[read]** | Lc: row j = (light j colour rgb, light j radius) | point-light colours |
| 0x3fc..0x3ff | same | Lv: rows 0..2 = x, y, z of lights 0..3 (transposed); row 3 = per-light falloff factor | point-light positions and falloff |

How `classLIGHT::apply` 0x225f10 fills Lc and Lv **[read]**, for each light j (struct at $s3):
- `Lc[j].rgb = byte_rgb(+8) * (+0xc * (1/255))` (the 1/255 constant is 0x3b808081; the call to 0x103268 is **[inferred]** to be `sceVu0ScaleVector`).
- `Lc[j].w = +0x18`.
- `Lv[0..2][j] = +0x20, +0x24, +0x28`.
- `Lv[3][j] = (+0x10)^2`.

For j >= count (count < 4), only `Lc[j].xyz` is zeroed (0x2261f8 loop). **The Lv columns of unused lights are not cleared** (stack data) **[read]**.

### 2.3 Per-part DMA chain (normal path, 0x223e30)

**[read]** `tag_make` / `get_env_work`:

1. `ref mTrans (7 qw)`, VIF `FLUSHE`, `DIRECT 4`.
   - The 4 GIF qwords are A+D: TEST_1 = 0x5020b (ATE, ATST=GEQUAL, AREF=0x20, ZTE, ZTST=GEQUAL), ALPHA_1 = 0x44, PRIM = 0x3c (tri-strip, IIP, TME, **FGE**, no ABE).
   - The remaining 3 qw are VIF codes. They write 0x3ee.z and 0x3ef (table above).
2. Micro tag = `*stage_table[vu_type]`: ref to `NOP; MPG 0,n; code; MSCAL 0; NOP` (0x40c4a0 additionally does `STCYCL; UNPACK 1 qw -> 0x3ed` first).
3. `call` to the group list. Per group: `ref group env (4 qw)`, `FLUSHE`, `DIRECT 4` (TEX0 with TCC cleared, TEX1, MIPTBP1; `set_group_env_def` 0x223280). Then per batch of at most 20 vertices, an 8-qword micro packet:
   - `STMASK 0; STCYCL 4,4; UNPACK V4-32 1 qw, FLG -> TOPS+0`: GIFtag `NLOOP=min(20,rest), EOP=1, PRE=0, FLG=PACKED, NREG=3, REGS = ST, RGBAQ, XYZF2`.
   - `STCYCL cl=4 wl=1; UNPACK V4-8 USN FLG 20 -> TOPS+4`: RGBF bytes.
   - `UNPACK V3-32 FLG 20 -> TOPS+1`: position.
   - `UNPACK V2-16 USN FLG 20 -> TOPS+3`: UV.
   - `UNPACK V3-32 FLG 20 -> TOPS+2`: normal.
   - `next` with `MSCNT; STCYCL 4,4`.
4. Final `FLUSH`, `ret`.

In the mirror path (0x223ac0), the parts tag is `ref Parts_env qwc 4` with `FLUSHE; DIRECT 4` only. **The 3 VIF qwords are not sent, so 0x3ee.z and 0x3ef keep their previous contents** **[read]**.

In both paths, the first-trans block sends `FOGCOL` (default 0x404040; `set_scene_fog_c/_wb` overwrite it with `gFogColor[0]`) and `CLAMP_1 = 0` via DIRECT, plus Lc/Lv to 0x3f8 **[read]**.

### 2.4 Batch layout (TOPS from XTOP)

**[read]**, from the UNPACK addresses above. Input is 1 + 4N qw:

| offset | contents |
|---|---|
| TOPS+0 | GIFtag (only `.x` low 15 bits = NLOOP are read by the program; the whole qword is copied to the output) |
| TOPS+1+4k | position: x, y, z float; w = whatever V3-32 leaves (never read) |
| TOPS+2+4k | normal (never read by any program of this family; 0x40c440 loads it into VF18 and never uses it) |
| TOPS+3+4k | UV: x, y = u16 zero-extended (USN) integers; z, w undefined |
| TOPS+4+4k | RGBF: x, y, z = r, g, b (0..255 ints); w = f (flag byte, 0..255 int) |

Output starts at `VI02 = TOPS + 1 + 4N` (directly after the input). It is 1 + 3N qw:
- `[VI02]` = copied GIFtag.
- Per vertex 3 qw, in this order:
  - `+0` ST: `(s·Q, t·Q, Q, 0)`, where the third word becomes GS Q in packed ST.
  - `+1` RGBAQ: ints `(R, G, B, A)`.
  - `+2` XYZF2: `FTOI4(x, y, z, fog)` with bit 15 of w = ADC.
- `XGKICK VI02` sends 1 + 3N qw. **[read]**

Meaning of the flag byte f **[read]** from usage:
- bit 1 = force ADC (vertex does not close a triangle: strip restart).
- bit 0 = winding parity for the back-face programs.

In blood, f is also the alpha (see §5.9).

The GS vertex queue is not reset between batches: PRE = 0 and PRIM is only written per part. A triangle strip therefore continues across the 20-vertex batch boundaries and across groups. The clip-flag history and the back-face position history in VU registers likewise carry over from the previous batch. The design depends on this. **[inferred]**

---

## 3. Reference program: 0x40c3d0 (stage[0], prelit, no culling)

### 3.1 Init (runs at MSCAL; `@0000-0017`)

**[read]**
- `@0000` `VI03 = mem[0x3ee].z` (16-bit).
- `@0001-0002` `VF13.w = 0x80`. This is dead: overwritten at `@0015`.
- `@0003-0014` `VI06 = XITOP`. Load 10 qw from ITOP: `VF31 = [ITOP+0]` (0x3ee), `VF17 = [ITOP+1]` (0x3ef, overwritten in the loop, unused), `VF26..VF29 = Wc`, `VF01..VF04 = Ws`.
- `@0015` `VF13.w = VI03`. MFIR sign-extends the 16-bit value. The GS uses the low 8 bits, so **A = 0x3ee.z & 0xff**.
- `@0016` [E]. The program ends after `@0017`. The next MSCNT starts at `@0018`.

The per-batch path is `@0018..0061`. The final MSCNT continues at `@0062`, which is `B L0018`.

### 3.2 Batch prologue (`@0018-0038`, vertex 0)

**[read]**
- `VI03 = XTOP`, `VI10 = mem[TOPS].x & 0x7fff` (NLOOP), `VF30 = GIFtag`, `VI03 = TOPS+1`.
- `VI02 = VI03 + 4N`, and the GIFtag is stored at `[VI02]` (`@0030`). `VI08 = VI02+1`.
- Load p0, uv0, rgb0 (into VF13.xyz), and f0 (into VI07).
- Ws chain for vertex 0 (`@0024-0027`), Wc chain (`@0028-0031`), and `DIV Q = 1/VF20.w` (`@0031`).
- `VF25.xy = ITOF12(uv0)`. `MR32.zw VF25, VF00` sets `VF25.z = 1.0, VF25.w = 0` (`@0034`); this is done once per batch and never overwritten.
- `VF31.z = 255.0` (`@0033-0034`, via LOI + ADDi).
- `VI13 = 2`, `VI05 = f0 & 2`.
- `@0038` `VF24 = VF20 * Q`.

### 3.3 Loop (`L0039 @0039-0058`, 20 slots incl. delay; one iteration per vertex k = 0..N-1)

Exact per-vertex maths, in the original operation order. Each formula is written for the vertex it belongs to; the loop is software-pipelined by one vertex. **[read]**

```
// screen transform (Ws), ACC chain in this order:
ACC  = Ws.c3 * 1.0            // MULAw  ACC, VF04, VF00w
ACC += Ws.c0 * p.x            // MADDAx ACC, VF01, VF17x
ACC += Ws.c1 * p.y            // MADDAy ACC, VF02, VF17y
S    = ACC + Ws.c2 * p.z      // MADDz  VF20, VF03, VF17z            (@0024-27 / @0041-45)

// clip transform (Wc), different order:
ACC  = Wc.c0 * p.x            // MULAx
ACC += Wc.c1 * p.y            // MADDAy
ACC += Wc.c2 * p.z            // MADDAz
C    = ACC + Wc.c3 * 1.0      // MADDw  VF21                          (@0028-31 / @0047-51)

Q    = 1.0 / S.w              // DIV Q, VF00w, VF20w                  (@0031 / @0049)
S.w  = fs * S.z               // MULz.w VF20, VF31, VF20z (fs = 0x3ee.w); issued after DIV read S.w
V    = S * Q                  // MULq VF24: (S.x/S.w, S.y/S.w, S.z/S.w, fs*S.z/S.w)   (@0038 / @0058)
V.w  = min(V.w, 255.0)        // MINIz.w VF24, VF24, VF31z            (@0042)   -- no lower clamp
XYZF = FTOI4(V)               // @0046 (truncation toward zero, *16)

uv   = ITOF12(u16 uv)         // = uv/4096                             (@0032 / @0052)
STQ  = (uv.x*Q, uv.y*Q, 1.0*Q, 0*Q)                                     // MULq VF23, VF25, Q (@0039)

RGBA = (r, g, b, 0x3ee.z)     // raw integers from the V4-8 unpack, no conversion, no clamp

CLIP C.xyz against C.w        // CLIPw.xyz VF21, VF21w (@0040)
reject = FCAND(clipflags, 0x3ffff)      // any of the last 3 vertices outside any of ±x ±y ±z (@0046)
if ((f & 2) + reject) != 0:  XYZF.w = (XYZF.w & 0xffff) | 0x8000       // ADC (@0047, @0053-0056)
```

Stores per vertex (`VI08` = output vertex k):
- `@0041`: `[VI08+1] = RGBA` (VF13).
- `@0045`: `[VI08+0] = STQ` (VF23).
- `@0050`: `[VI08+2] = XYZF` (VF24).
- `@0056`: the ADC rewrite of `.w` via ISW. ISW writes the low 16 bits, which are all the GS uses: F is bits 4..11 and ADC is bit 15.

Then `@0059 XGKICK VI02`, `@0060 [E]`.

Pipeline and timing notes **[inferred from slot distances, assuming no stalls; the authors evidently scheduled for these latencies]**:
- Q is consumed 7 or more slots after each DIV (`@0031` -> `@0038`, `@0049` -> `@0058`/next `@0039`). So the MULq for vertex k always sees `1/w_k`.
- The CLIP at `@0040` (vertex k) is 6 slots before the FCAND at `@0046`. The FCAND therefore tests the clip flags of vertices k, k-1, k-2.
- At k = 0 and k = 1, the older flags come from the previous batch (or an earlier part). For a strip that continues across batches this is correct. At part or strip starts, the data's own f bit 1 makes it irrelevant.

### 3.4 Clipping and culling

**[read]** for the mechanism; **[inferred]** for its meaning.
- The CLIP uses `C = Wc·p` with planes `|C.x|, |C.y|, |C.z| <= C.w`.
- A triangle is dropped (ADC set on its last vertex) if **any** of its three vertices is outside **any** plane.
- Wc is presumably scaled so that this volume is the GS guard band rather than the view frustum. Parts that cross the view volume go to the clipping programs (stage[4..7]). This program is the trivial-reject path for parts entirely inside.
- No back-face test.

### 3.5 Colour

**[read]**
- RGB are the raw prelit bytes. They are passed through unscaled, so 128 = 1.0 under GS MODULATE and 255 is roughly 2x.
- Alpha is the per-part/group tag from 0x3ee.z.
- TEX0.TCC is cleared in `set_group_env_def`, so the fragment alpha is the vertex alpha. Frame alpha therefore receives the tag, 0x81..0xFF. **[inferred]** It is used as an object-ID / mask by later full-screen passes.
- ABE is off in PRIM 0x3c, so there is no blending.

### 3.6 Fog

**[read]**
- `F = trunc(min(fs * S.z / S.w, 255))` written into XYZF2.F.
- PRIM.FGE = 1. GS blending: `C = (F*C + (255-F)*FOGCOL) >> 8`.
- `S.z/S.w` is exactly the value written as Z (Z = bits 4..27 of FTOI4). So **F = min(fs * Zbuf, 255)**. With ZTST = GEQUAL (larger Z is nearer), near geometry gets F = 255 (no fog) and fog increases as Z decreases.
- There is no `MAX 0`. A negative `fs*z/w` gives a negative FTOI4 value whose bits 4..11 are used as F (for example -0.5 gives F = 0xFF). **[read]/[inferred]**

### 3.7 Vertex blending check

**[read]** There is no indexed/blended matrix in this family. VI11/VI12 are constants or flag bits (`VI12 = f&1`, `VI11 = 1`), never addresses. Positions are V3-32 with one matrix pair.

---

## 4. Shared constants

| value | where | meaning |
|---|---|---|
| 255.0 (`LOI 0x437f0000`) | VF31.z and the I register | fog clamp; colour clamp in the lit programs **[read]** |
| 0x7fff / 0x8000 | VI14, VI14+1 | NLOOP mask / ADC bit **[read]** |
| 128.0 x3 (0x3ef) | multiplied into Lc in the lit programs | light-colour scale **[read]** |
| 1e-5 (`LOI 0x3727c5ac`) | 0x40c440 `@0048`, `@0092` | dead: I is reloaded with 255 at `@0100` before its only use (MINIi `@0103`) **[read]** |

---

## 5. The other programs as diffs against 0x40c3d0

### 5.1 0x40c3e0 (stage[1]): back-face culling

Differences **[read]**:
- Init `@0000-0022`: same header loads (VI15 = ITOP). It also performs dead loads, all overwritten before use: `VF24 = [0x3ef]`, `VI04 = [0x3ef].w | 0x8000`. It sets `VF25.zw = (1, 0)` once per MSCAL, and `VI12 = 1`.
- Prologue `@0023-0054` handles vertex 0. The loop `L0055 @0055-0085` handles k = 0..N-2. The epilogue `@0086-0106` handles the last vertex. N = 1 branches straight to the epilogue (`@0053`).
- The ACC chain order is identical to stage[0] (Ws: w,x,y,z; Wc: x,y,z,w).
- Colour for vertex k+1 is stored one iteration early (`@0073`, `SQ VF13, 4(VI08)`). Vertex 0's colour is stored at `@0045`.

Back-face test for vertex k (`@0055-0068`, epilogue `@0086-0099`). V_k = (S·Q) with clamped .w, before FTOI4; VF15 and VF16 hold V_{k-1} and V_{k-2}:

```
a = V_{k-1} - V_k        // SUB.xyz VF14, VF15, VF24
b = V_{k-2} - V_k        // SUB.xyz VF21, VF16, VF24
cz = a.x*b.y - b.x*a.y   // OPMULA.xyz ACC, VF14, VF21 ; OPMSUB.xyz VF00, VF21, VF14 (only the MAC flags are kept)
neg = (MAC & 0x20) != 0  // FMAND VI06, 0x20 = sign flag of z  (@0065, 4 slots after OPMSUB)
if (f_k & 1) cull = neg            // IBNE VI09 taken: VI06 used as is
else         cull = !neg           // @0066-0067: VI06 = (VI06 + 0x20) & 0x20
ADC if (f_k & 2) || cull || FCAND(0x3ffff)
```

- The window shift is `VF16 = VF15; VF15 = V_k` (`@0060-0061`).
- VF15 and VF16 are never initialised; they carry over from the previous batch or program. Only the first two vertices of a strip see stale values, and those cannot close a triangle unless the strip continues from the previous batch, in which case the carried values are the correct ones. **[inferred]**
- f bit 0 encodes the strip-parity / expected winding per vertex **[inferred]**.
- cz is computed in float screen space before FTOI4, with the y axis as produced by Ws.

### 5.2 0x40c3f0 (stage[11], [12], [15], [16]): mirror-pass back-face

Identical to 0x40c3e0 except `@0064` and `@0095`: `IBEQ VI09` replaces `IBNE VI09` **[read]**.
- Cull condition: `f&1 ? !neg : neg`. This is the opposite winding, consistent with the y-mirrored matrices used by 0x223ac0 **[inferred]**.
- Note that in the mirror pass even attr-0x4-clear parts are culled, because vu_type 11 also maps here **[read]**.

### 5.3 0x40c420 (stage[2]): prelit + up to 4 point lights

Init `@0000-0023` **[read]**:
- Header from ITOP: 18 qw. VF31, VF17 = 0x3ef, Wc = VF26..29, Ws = VF01..04, Lc = VF09..12, Lv = VF05..08.
- `VF09..VF12 *= VF17` componentwise: Lc rows times (128, 128, 128, w). The w product is never used.
- `VF31.z = 255`, `VI14 = 0x7fff`, `VI13 = 2`, and `VF22.w = 0x3ee.z` (A tag, `@0023`).

Per vertex (prologue `@0024-0043`, loop `L0044 @0044-0078`) **[read]**:

```
c   = ITOF0(rgb)                                   // VF18, 0..255 floats
dx  = Lv.row0 - p.x ; dy = Lv.row1 - p.y ; dz = Lv.row2 - p.z     // SUBx/SUBy/SUBz.xyzw: 4 lights in x,y,z,w lanes
ACC = dx*dx ; ACC += dy*dy ; d2 = ACC + dz*dz      // MULA, MADDA, MADD -> VF25
ACC = (1,1,1,1)                                    // ADDAw.xyzw ACC,VF00,VF00w then MULAw.w ACC,VF00,VF00w
t   = ACC - d2 * Lv.row3                           // MSUB VF25 = 1 - d2*k^2
a   = max(t, 0)                                    // MAXx.xyzw VF30, VF25, VF00x
ACC = c * 1.0                                      // MULAw ACC, VF18, VF00w
ACC += Lc0' * a.x ; ACC += Lc1' * a.y ; ACC += Lc2' * a.z
col.xyz = ACC + Lc3' * a.w                         // MADDw.xyz VF22  (Lci' = Lc row i * 128)
col = max(col, 0) ; col = min(col, 255.0)          // MAXx.xyz (@0062), MINIi.xyz with I=255 (@0066)
RGBA = (FTOI0(col.xyz), 0x3ee.z)                   // FTOI0.xyz (@0070); w untouched
```

- The attenuation is **quadratic falloff with no division and no N·L**: `a_j = max(0, 1 - |L_j - p|^2 * k_j^2)`, with k_j = light field +0x10 (probably 1/range) **[read]**/**[inferred]**.
- Light colours are `Lc_j.rgb * 128` with `Lc_j.rgb = rgb_byte * intensity / 255` (§2.2).
- The `MINIi` is the upper colour clamp at 255; `MAX 0` is the lower clamp.
- All 4 lanes are always evaluated, whatever the light count. Unused lights have zero colour but **uninitialised Lv**. On the VU this is harmless (VU floats have no NaN/Inf, and 0 times anything is 0) **[inferred]**.
- p is the raw uploaded position, while Lv is world-space (`classLIGHT::apply`). For moving parts (attr 0x8000, per-part Ws/Wc) the lights are not transformed into the part's frame **[read]**, so lighting is evaluated at the untransformed position **[inferred: correct only for static stage geometry]**.
- Position, fog, clip, ADC and STQ maths are as in stage[0], with the same Ws (w,x,y,z) and Wc (x,y,z,w) ACC orders.
- Timing: CLIP `@0061` to FCAND `@0065` is exactly 4 slots. The FCAND is assumed to include vertex k's own flags **[inferred: standard 4-cycle flag latency]**.
- DIV `@0071` -> MULq `@0044` of the next iteration. `MR32.zw VF19, VF00` (`@0045`) sets the UV z,w to (1, 0) per vertex.

### 5.4 0x40c430 (stage[3]): stage[2] + back-face

This is stage[2]'s lighting plus stage[1]'s cull with the same sense (`IBNE VI12` at `@0063`; VI11 = 1; `VI12 = f&1`). **[read]**
- For register pressure, Wc is not kept resident. The init skips it (`IADDIU VI01, VI01, 4` at `@0004`). Per vertex, Wc is reloaded into VF05..08 from absolute 1008..1011 (`@0043-0046`), then Lv is reloaded from 1020..1023 (`@0047-0050`). Each load is 4 slots before its use.
- VF26..VF29 are reused for the back-face terms (`a = VF26 = V_{k-1} - V_k`, `b = VF29 = V_{k-2} - V_k`). The history is in VF27 and VF28.
- cz formula and flag use as §5.1 (OPMULA `@0059`, OPMSUB `@0060`, FMAND `@0064`).
- Wc chain order x,y,z,w; Ws chain w,x,y,z.

### 5.5 0x40c440 (stage[13], [14], [17..20]): lit, mirror-sense back-face, rescheduled

Same maths as 0x40c430 with the cull sense of 0x40c3f0 (`IBEQ VI12` at `@0081`). Rescheduled **[read]**:
- **The Ws chain order differs**: `ACC = Ws.c0*x; += Ws.c1*y; += Ws.c2*z; S = ACC + Ws.c3*1` (`@0049-0052`, `@0093-0096`). This can give different rounding from the other programs.
- Colour comes from VF13 (ITOF0) instead of VF18. The normal is loaded into VF18 (`@0043`, `@0087`) and never used.
- Wc is reloaded from `ITOP+2..+5` and Lv from `ITOP+0xe..0x11` (relative instead of absolute).
- `FCAND @0098` is dead: it is 1 slot after the CLIP at `@0097` and is overwritten by `FCAND @0103`, which is used at `@0104`.
- Dead init: `VF22.w = 0x80` (replaced at `@0023`), `VF24 = [0x3ef]`, `VI04 = [0x3ef].w|0x8000`, `VF25.zw`, and `LOI 1e-5`.
- Per §1, this program is not reachable from known code.

### 5.6 0x40c490 (stage[21]): constant colour

Diff from 0x40c3d0 **[read]**:
- `@0011`: header[1] (0x3ef) is loaded into **VF14** instead of VF17.
- The rgb loads (`LQ.xyz VF13` at `@0024`, `@0043`) become NOP.
- The colour store `@0041` stores **VF14**. So `RGBAQ = raw words of 0x3ef` and the per-vertex RGB is ignored.
- With the 0x3ef contents written by `get_env_work` (128.0f = 0x43000000 for R, G, B; 0xff0 for A), the packed RGBAQ low bytes give **R = G = B = 0, A = 0xF0** **[inferred: assuming nothing else rewrites 0x3ef for these models]**.
- The 0x3ee.z alpha tag code is still present but dead.

### 5.7 0x40c4a0 (stage[10]): vertex budget, fog scale forced to 1

Packet **[read]**: `STCYCL 4,4; UNPACK V4-32 1 -> 0x3ed = (0,0,0,0)`, then MPG and MSCAL.

Diff from 0x40c3d0 **[read]**:
- The dead `VF13.w = 0x80` is removed.
- After `[E] @0014`, slots `@0016-0018` run once, at the first MSCNT after each MSCAL (later MSCNTs resume at `@0072 B L0019`): `VI15 = mem[0x3ed].x`, then **`VF31.w = 1.0`**. This overrides the fog scale, so `F = min(Z, 255)`.
- Per-vertex tail `@0058-0065`:
  - if `VI15 > 0`: `VI15--` (counted vertex, drawn normally).
  - else: `VI15` is unchanged (`-1` then `+1`), and `ISW.w 0xffff` (`@0060-0061`) overwrites XYZF.w. That sets **ADC = 1 and F = 0xFF**, so the vertex is killed.
  - In short, only the first `0x3ed.x` vertices of the part (counted across batches) can be drawn.
- `@0065 IBEQ VI15, VI00, L0066` and `@0068 IBNE VI15, VI00, L0069` both have **offset 0**: the target is the delay slot itself. Raw words at 0x41af38+8n are 0x500f0000 and 0x520f0000 **[read]**.
  - When taken, `@0065` puts the loop branch `@0066` in a taken branch's delay slot. That behaviour is ill-defined.
  - `@0068` taken (VI15 != 0 after the loop) executes `XGKICK @0069` twice, so the batch is sent to the GS twice **[inferred from standard delay-slot semantics]**.
- With the packet's own 0x3ed = 0 and nothing in the SCR chain writing 0x3ed before the first MSCNT, VI15 = 0 and **every vertex is killed** **[inferred]**. (The only other writer of 0x3ed found is the shadow-map path's `UNPACK 2 -> 0x3ec`, which uses stage[22].)
- Stage[10] has no selector (§1).

### 5.8 0x40c4b0 (stage[23], model[20]): MSCAL only

The packet is `MSCAL 0; NOP; NOP; NOP` (1 qw) **[read]**.
- It restarts the resident program at slot 0, which re-runs its init: header reload from ITOP, alpha tag from 0x3ee.z, and so on. It does not re-upload code or the program's own packet constants. Those persist in VU memory unless overwritten **[inferred]**.
- The shadow code uses model[20] after the first part has uploaded the real program (vu 0 or 16) **[read]**.
- Stage[23] has no selector. If it were selected after any stage program, it would behave like that program **[inferred]**.

### 5.9 0x40c4e0 (blood decal, simple)

Diff from 0x40c3d0 (all slots shift by -4) **[read]**:
- No `ILW.z 0x3ee` / MFIR alpha init.
- The colour load is `LQ.xyzw VF13` (`@0020`, `@0039`), so **alpha = the vertex's 4th byte**. The same byte supplies the ADC bit (`VI07 & 2`).

Everything else is identical: Ws/Wc, Q, ST, fog, CLIP/FCAND trivial reject, and the 3-qw output.

EE side **[read]**:
- `set_entry_data` builds each smear as a 4-vertex strip from `rgba & 0xfcffffff`. The first two corners get `| 0x02000000` (alpha bit 1 means ADC, i.e. a strip restart), so their alpha is 2 higher.
- The chunk GIFtag NLOOP is `((num*4-4) % 20) + 4` for the last chunk (`384a90_ready.cpp`).
- Wc/Ws come from the global `DAT_004d3610[wb]` (`ref 8 qw -> 0x3f0`).
- GS state (`384c20_init.cpp`): PRIM 0x7c (tri-strip, IIP, TME, FGE, **ABE**); ALPHA 0x44; TEST 0x5320b (alpha GEQUAL 0x20, AFAIL = RGB_ONLY, Z GEQUAL); ZBUF with ZMSK = 1; FOGCOL 0x404040.
- The blood data has no normal stream (STCYCL 4/1 with UNPACKs at +1, +3, +4).

---

## 6. Survey claims checked (`vu1_timing.md`)

- "0/1: prelit, `MINIbc` colour clamp". **Wrong.** Stage[0]/[1] apply no colour clamp; the `MINIz.w` is the fog clamp (≤ 255). Prelit: correct.
- "2/3: as 0/1 plus one point light (`MAXbc`, `MINIi`)". **Wrong count.** Four point lights are evaluated in parallel lanes, with quadratic falloff `max(0, 1 - d²k²)`, added to the prelit colour, then clamped to [0, 255]. No N·L and no normals.
- "No program reads indexed per-vertex matrices". True for this family.
- "11–20: unlit or lit, each with back-face test". 11/12 are correct, with the culling sense reversed for the mirror pass. 13..20 are unreachable (light test dead in 0x223ac0; max value 14).
- "8/9: `MPG num=0` stubs". The NUM field 0 means **256** instructions to the VIF, but the packet is 1 qw (see §7).
- "10: 0 plus a constant at 0x3ed". It also has the vertex budget, the fog scale forced to 1.0, and zero-offset branches. With 0x3ed = 0 it draws nothing.
- "21: variant of 0 for attr 0x80000000". Selector correct. It emits the constant RGBA from 0x3ef.
- Model 2-matrix blending (lead's suspicion about 0x40c280): not applicable here; none of these programs blend.

---

## 7. Stub tags 0x40c470 / 0x40c480 (stage[8], stage[9])

**[read]** Each DMA ref is qwc 1, pointing at 0x41ace0 / 0x41acf0. The qword is VIF `NOP`, `MPG addr=0 NUM=0`, `0x14000000` (an MSCAL 0 word), `0x00000000`.
- NUM = 0 means 256 instructions (2048 bytes). The packet supplies only the next 8 bytes, which become instruction 0 (lower 0x14000000, upper 0).
- **[inferred]** If selected, VIF1 would stay in MPG mode and swallow the next 2040 bytes of the DMA stream as microcode: the part's `Call` chain (group env DIRECT, UNPACK codes, vertex data). The MSCAL word is consumed as code, so no program is started. After 2048 bytes, VIF decoding resumes in the middle of unrelated data, which desynchronises the chain (garbage VIF codes, likely a hang or corrupted VU1 memory).
- The packet layout matches an assembler's output for an *empty* program, i.e. a placeholder.
- **Reachability**: 0x223e30 produces {0..7, 21}, 0x223ac0 produces {11, 12}, and the shadow path produces 22. No path produces 8 or 9 (§1.1). They are never selected **[inferred from the complete caller set; read for each caller]**.

---

## 8. Shader notes (native reimplementation)

- **Vertex stage**, common to all:
  - `clip = Wc·p`. Drop a triangle if any vertex fails `|clip.xyz| <= clip.w`. This is a guard-band reject; partial-visibility parts use the clipping family.
  - `scr = Ws·p`, `q = 1/scr.w`, `XY = trunc(scr.xy*q*16)/16`, `Z = trunc(scr.z*q)`.
  - `uv = u16/4096`, perspective-correct (`ST = uv*q`, `Q = q`).
  - Fog `F = trunc(min(fs*scr.z*q, 255))` (fs = 1 in stage[10]). Fragment: `mix(FOGCOL, C, F/255)` with the GS `>> 8` rounding.
- Triangle strips continue across batches. Honour per-vertex f bit 1 (restart / no-draw), the clip reject over the last 3 vertices, and, in the cull variants, the f-bit-0 parity rule with screen-space `cz` sign (inverted in the mirror programs).
- **Colour**:
  - stage[0]/[1]/blood: raw vertex bytes, 128 = 1.0 under MODULATE, no clamp.
  - Lit (stage[2]/[3]): `clamp(rgb + Σ_j 128·Lc_j·max(0, 1 - |L_j - p|²·k_j²), 0, 255)`, truncated. Guard unused lights: zero colour but garbage positions, so NaN×0 on a GPU must be avoided.
  - Stage[21]: constant (0, 0, 0, 0xF0).
  - Alpha: the 0x3ee.z per-group tag (opaque; it ends up in frame alpha); per-vertex alpha in blood.
- For bit-exactness, keep the ACC accumulation orders listed (Ws: c3, c0, c1, c2, except 0x40c440: c0, c1, c2, c3; Wc: c0, c1, c2, c3) and VU float semantics (no denormals/NaN, VU rounding). FTOI0/FTOI4 truncate.

---

## 9. Open questions

1. The exact meaning of light field +0x10: is it 1/range, so that k² = 1/r²? And how it relates to the +0x18 radius used by `light_hit`.
2. Is the 0x3ee.z alpha tag consumed later (frame-alpha ID mask)? Who reads it?
3. Stage[21]: does anything rewrite 0x3ef for attr-0x80000000 models? If not, they render black with A = 0xF0. Is that intended (silhouette / shadow models)?
4. Stage[10]: no selector was found. Was a 0x3ed writer intended (vertex-budget "grow-in" effect)? What do the zero-offset branches actually do on hardware?
5. In the mirror pass (0x223ac0), 0x3ee.z and 0x3ef are stale; the alpha tag is the last part's. Is this harmless?
6. Clip-flag and MAC-flag read latency: the analysis assumes 4 cycles (stage[2] `@0061` -> `@0065`; all OPMSUB -> FMAND pairs are 4 slots apart). The lead should confirm against the VU1 pipeline model.
7. The V3-32 unpack w lane and the V2-16 z/w lanes are undefined, but this family never reads them (it uses VF00w and MR32). No decoder doubts were found: branch targets and zero-offset branches were checked against the raw words for 0x40c4a0 (`@0052-0073`).
