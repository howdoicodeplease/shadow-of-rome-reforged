# VU1 special programs: water (0x40c4d0), particles (0x40c500), stage[22] shadow receiver (0x40c4c0)

Conventions used in this file:

- `Q[a]` is the VU1 data quadword at address `a`. `Q[a].x` is its x word.
- A matrix "at `a`" is four quadwords `M0..M3 = Q[a..a+3]`, which are the C rows `m[0..3]` of an
  `sceVu0FMATRIX`. A VU transform written `M·v` means `M0*x + M1*y + M2*z + M3*w`. The order of
  the ACC chain is given each time, because it differs between programs.
- `Ws` is the world-to-screen matrix at 0x3f4. `Wc` is the world-to-clip matrix at 0x3f0. The
  stage/scene code leaves both resident (see section 2).
- Slot numbers come from the listings in `/home/user/scratch/vu1/<tag>.txt`. `@0087-0113` means
  slots 87 to 113.
- Timing: these programs rely on VU1 latencies in places: Q is read some cycles after DIV, the
  clip flags 4 cycles after CLIP, and MAC flags 4 cycles after an FMAC op. Where a formula
  depends on such a latency, it is marked **[inferred]**. Everything else follows from
  register dataflow.

---

## 1. Program table

| tag | data (MPG source) | instr | who selects it | condition |
|---|---|---|---|---|
| 0x40c4d0 | 0x41c3d0 (qwc 0x114) | 548 | `classWATER_SURFACE::draw` 0x304740 (`c_water/304740_draw.cpp`) **[read]** | Runs once for each water path with `param[path].type != 0`. The packet references the program, then calls the per-path mesh chain built by `make_draw_tag` 0x306ae0 (`c_water/306ae0_make_draw_tag.cpp`). The VU code branches internally on `type` 1..7 **[read]**. |
| 0x40c500 | 0x41e800 (qwc 0xd3) | 418 | `classPARTICLE::tag_make` 0x3ba1b0 (`c_particle/3ba1b0_tag_make.cpp`) **[read]** | `flag != 0`: the packet uploads `mpMat` and REFs the program (MPG + MSCAL). `flag == 0`: it only issues `MSCAL 0` (0x14000000) and re-runs the resident program. `prim_entry` 0x3b9e50 always passes flag 1 **[read]**. The VU code branches on `PARTICLE_HEADER.mFlag` 0..3 **[read]**. |
| 0x40c4c0 | 0x41b190 (qwc 0x124) | 574 | SCR table 0x455090 slot 22. Selected by `classSHADOW::shadowmap_draw` 0x3c1be0 (`c_shadow/3c1be0_shadowmap_draw.cpp`: `vu = 22; ... packet_scr_draw(DAT_00564980, p, pScr, k, vu)`) **[read]** | For every stage part with `tbl[k].attr & 0x800` whose sphere passes `Vu0ViewClipFlag5(pMat->m[6], sphere) & 0xf0 == 0` (inside the light frustum). `packet_scr_draw` 0x3bedd0 emits `*ppVu[vu_type]`, which is the program tag **[read]**. ELF check: `addiu $21,$zero,0x16` at 0x3c2768, then `jal 0x3bedd0` at 0x3c2848 with `$8=$21` in the delay slot **[read]**. Reachability: `classSHADOW::draw` 0x3c1a80 calls `shadowmap_draw` when `mMap_flag` is set and a work entry has `mType` 3 or 4 **[read]**. Whether any shipped content sets that is not checked. |

**The survey was wrong about stage[22] [read].** It said no selector exists, but the selector is
the shadow-map pass above. A scan of every `set_parts_vu_type` / `set_parts_all_vu_type` call
site in the ELF (0x223c18, 0x224534, 0x224560, 0x151fe4) shows that the normal SCR path only
produces vu_type 0-7, 11-14 and 21. Value 22 comes only from the shadow code, which indexes the
table directly. No `sb` of the value 0x16 to `Vu_type` was found **[read]**.

---

## 2. Water: 0x40c4d0

### 2.1 VU1 memory map

| addr | content | source |
|---|---|---|
| 0x3c4-0x3c7 (964-967) | `vertex_mat`, the grid-to-world matrix. Rows: `(cell_x,0,0,0)`, `(0,1,0,0)`, `(0,0,cell_z,0)`, `(min_pos_x, height, min_pos_z, 1)` | `draw`: UNPACK V4-32 at 964 **[read]** |
| 0x3c8 (968) `VF30` | `tex_scale = (1/512, 1/512, min_height, distortion*ds)` | **[read]** |
| 0x3c9 (969) `VF31` | `tex_offset = (-1791.5/512, -1935.5/512, max_height, light_power*ls)` | **[read]** |
| 0x3ca-0x3d1 (970-977) | `WATER_PARAM[path]`, 8 qwords, REF with UNPACK `0x6c0883ca` | **[read]** |
| 970 (`Q[0x3ca]`) | .x low 16 bits = `type` (read by `ILWR.x` @0017). .y = distortion, .z = light_power. .w = the float at param+0x0c (`mScale_z` in `param_set_default`), which is the alpha slope for types 2, 4 and 6 | **[read]** |
| 973 (`Q[0x3cd]`) | param+0x30 `gif_tag`. Used only by type 7 (yzw copied into the batch tag) | **[read]** |
| 974-977 (`Q[0x3ce..0x3d1]`) | param+0x40 `mMatrix`, the texture matrix `T`. Default rows `(1,0,0,0)`, `(0,0,0,0)`, `(0,1,0,0)`, `(0,0,1,0)` (`param_set_default`). Used by types 5 and 6 | **[read]** |
| 0x3f0-0x3f3 (1008-1011) | `Wc`. Resident: it is not uploaded by the water packets | **[read]**. Origin: SCR/scene setup. `scr0_stencil_tag` restores `DAT_004d3610[wb].wc` here **[read]** |
| 0x3f4-0x3f7 (1012-1015) | `Ws`. Resident, as above | **[read]** |

`ds` and `ls` (the distortion and light_power scaling) per type, from `draw` **[read]**:

| type | ds | ls |
|---|---|---|
| 1 | 1024 | 4 |
| 2 | 1024 | 4 |
| 3 | 0.02 | 1 |
| 4 | 1024 | 0.01 |
| 5 | 0.02 | 1 |
| 6 | 0.02 | 1 |
| 7 | not set (stale locals) | not set |

The setup packet sets BASE 0 and OFFSET 0x1e2, so the double buffers are at TOPS 0 and 482
**[read]**. The mesh chain ends with FLUSHA and restores the SCR BASE/OFFSET
(`DAT_004d3610[wb].m10/.m14`) and STCYCL 4,4 **[read]**.

### 2.2 Batch input: built by `make_draw_tag` and read by the VU

There is one batch for each grid row pair `(y, y+1)` and each chunk of `n = min(20, width-x)`
columns. `n` is a multiple of 4 because `param_update` masks `div_x` with 0x7fc **[read]**.
STCYCL is CL=6, WL=1 (0x01000106), so the 2n vertices are interleaved with 3 qwords each
**[read]**.

| addr | content |
|---|---|
| TOP+0 | GIF tag: NLOOP=2n, EOP=1, PRE=0, FLG=packed, NREG=3, REGS=ST(2), RGBAQ(1), XYZF2(4). Unpacked V4-32 at 0xc000 (FLG\|USN, addr 0) **[read]** |
| TOP+1+3i, i=0..2n-1 | Vertex `i`. Even `i` is row y, odd `i` is row y+1, both at column `x+i/2`. The order is triangle-strip order **[read]** |
| q0 | `mpVertex` via V4-16 unsigned (0x6d, USN): `x` = grid column index (int), `z` = grid row index (int), `w` = `edge` (int). Then `.y` is overwritten by the height: a float from `mpHeight_buf[wb]`, S-32 with STMASK 0xf3f3f3f3, so only y is written **[read]** |
| q1 | `mpColor[path]` via V4-8 unsigned (0x6e): (r,g,b,a) as integers 0..255 **[read]** |
| q2 | `.x` = `mpDiff_x_buf` float (STMASK 0xfcfcfcfc), `.y` = `mpDiff_z_buf` float (STMASK 0xf3f3f3f3). `.z`/`.w` are never written by VIF and hold stale VU memory **[read]** |

- `edge` is 1 for column 0 and 0 for every other column (`array_resize`) **[read]**.
- Each batch ends with MSCNT (0x17) **[read]**.

**Output [read]:**

- The tag is copied to `TOP+241` (`0xf1`).
- Each vertex `i` writes 3 qwords at `TOP+242+3i`: ST, RGBAQ, XYZF2. The XYZF2 w word is
  written separately with ISW.w.
- `XGKICK TOP+241`.

### 2.3 Program structure

- **Init (@0000-0048), runs once per MSCAL [read]:**
  - Two composite matrices are built:
    - `C = Ws∘vertex_mat`: `C_k = Ws0*Mv[k].x + Ws1*Mv[k].y + Ws2*Mv[k].z + Ws3*Mv[k].w` with
      ACC order x, y, z, w, for k=0..3, giving `VF01..VF04`.
    - `D = Wc∘vertex_mat` the same way, giving `VF26..VF29`.
  - `VF30 = Q[968]`, `VF31 = Q[969]`, `VI14 = 0x7fff`, `VI13 = 0x8000` (unused).
  - `type = ILWR.x Q[0x3ca]` selects the branch. The jump chain is @0035-0047: each IBEQ is
    followed by an IADDIU in its delay slot.

  | type | entry | kick slot |
  |---|---|---|
  | 1 | L0049 | @0114 |
  | 2 | L0118 | @0189 |
  | 3 | L0193 | @0245 |
  | 4 | L0249 | @0322 |
  | 5 | L0326 | @0399 |
  | 6 | L0403 | @0482 |
  | 7 | L0486 | @0544 |

  Any other value falls through to L0049, the type 1 code. Each entry slot carries [E], so the
  first MSCAL only initialises. Every later MSCNT resumes at entry+2, processes one batch and
  branches back to the [E] slot. The "7 kicks" are one XGKICK per type branch, not 7 passes
  **[read]**.
- **Every branch is software-pipelined.** One iteration loads vertex k+1 and finishes vertex k.
  The loop runs NLOOP = 2n times and also loads one quadword triple past the end, which is
  harmless **[read]**.

### 2.4 Common per-vertex maths (all types)

Let `g = (gx, h, gz)` with `gx = ITOF0(q0.x)` and `gz = ITOF0(q0.z)`.

- **Height clamp [read]:** `h = MINI(MAX(q0.y, min_height), max_height)`. This is `MAXz.y` with
  VF30z, then `MINIz.y` with VF31z, for example type 1 @0096/@0100.
- **Screen transform [read]:**
  - `S = C3*1 + C0*gx + C1*h + C2*gz`. The ACC order is w first: `MULAw VF04`, `MADDAx VF01`,
    `MADDAy VF02`, `MADDz VF03` (@0104-0108).
  - The world position is therefore `(min_x + gx*cell_x, height + h, min_z + gz*cell_z)`
    **[inferred]**.
- **Clip transform [read]:** `K = D3*1 + D0*gx + D1*h + D2*gz`, also w first (@0110-0112, then
  @0087).
- **Divide [read]:** `Q = 1/S.w` (`DIV Q, VF00w, VF20w`). `XYZ = FTOI4(S.xyz * Q)`.
- **Culling [read]:**
  - `CLIPw.xyz K, K.w`, then `FCAND VI01, 0x03ffff`, which tests all 6 planes of the current
    vertex and the two before it.
  - `adc = (any ? 0xffff : 0) - edge`, as a 16-bit value. It is written with ISW.w into the
    XYZF2 w word.
  - With edge 0 this gives 0 (draw) or 0xffff (ADC set).
  - With edge 1 it gives 0xffff or 0xfffe, so ADC is always set.
  - Effect: a strip triangle is dropped if any of its 3 vertices is outside the clip volume.
    Both vertices of grid column 0 never close a triangle, which stops the row-to-row wrap
    triangles **[inferred]**.
  - Bits 4-11 of the w word become the XYZF2 fog byte (0 or 0xff). FGE is off in the PRIM
    register (`prim_type|8|tme<<4|0x40`), so fog is ignored **[read]**.
- **Strip continuity across batches [inferred]:**
  - The batch tags have PRE=0, so the GS vertex queue (as far as I know, reset only by a PRIM
    write) continues across XGKICKs.
  - Column chunk x=20 therefore joins chunk x=0..19 without overlap.
  - The VU clip-flag history also carries across batches, which matches this.

### 2.5 Per-type differences

`d = (q2.x, q2.y)` are the slopes (diff_x, diff_z). `c = ITOF0(q1)` is the colour.

| type | colour (RGBA written) | ST/STQ | slots |
|---|---|---|---|
| 1 | `rgb = (c.rgb + Ls*d.x) + Ls*d.y`, `a = c.a`. All four components clamped to `[0,128]` (MAXz with VF00z, then MINIi with I=128.0 set by `LOI` @0050), then FTOI0 | `P = S.xy + Ds*d` (homogeneous, before the divide). `ST = (P*Q)*tex_scale.xy + tex_offset.xy` (MULA + MADDw), Q-field = 1.0 | @0049-0117 |
| 2 | `rgb = (c.rgb + Ls*d.x) + Ls*d.y`. `a = (0 - Kz*d.x) + Kz*d.y`, so vertex alpha is replaced. `Kz = Q[970].w` (raw, unscaled). Clamp `[0,255]` | same as type 1 | @0118-0192 |
| 3 | raw `q1` integers, no conversion | `STQ = (d.x*Ds + 0.5, d.y*Ds + 0.5, 0*q2.z + 1.0)` (`MULA.xyz` with `(Ds,Ds,0)`, `MADDw` with `(0.5,0.5,1.0)`, @0204-0207 and @0227-0228) | @0193-0248 |
| 4 | `rgb = (c.rgb + Ls*d.x) + Ls*d.y`. `a = (c.a + Kz*d.x) + Kz*d.y`, so the slope is added. Clamp `[0,255]` | same as type 1 | @0249-0325 |
| 5 | `rgb = (c.rgb + Ls*d.x) + Ls*d.y`, `a = c.a`. Clamp `[1.0, 255]`: `MAXw` with VF00w = 1.0, a lower bound of 1, not 0 | `U.xy = T3 + T0*gx + T1*h + T2*gz` (w first, h clamped). `U.z = 1`. `U.xy += Ds*d`. `STQ = U.xyz * Q`: perspective-correct | @0326-0402 |
| 6 | as type 2: `rgb = c + Ls*d.x + Ls*d.y`, `a = (0 - Kz*d.x) + Kz*d.y`, clamp `[0,255]` | `U = T·(gx, h_raw, gz, 1)`, w first. **h_raw is unclamped**: `MADDAy` @0468 reads VF17.y before `MAXz.y` @0469 and `MINIz.y` @0473. `STQ = (U.xy + Ds*d, 1) * Q` | @0403-0485 |
| 7 | raw `q1` integers. No ST, no texture | The output tag takes yzw from `Q[973]`, so NREG=2 and REGS=RGBAQ, XYZF2. 2 qwords per vertex. Culling uses `FCAND 0x000fff` (2 vertices, a line) | @0486-0547 |

- `Ds = Q[968].w` (distortion*ds) and `Ls = Q[969].w` (light_power*ls) **[read]**.
- Types 1, 2 and 4 sample a copy of the framebuffer by screen position, which gives refraction
  **[read]** for the code and **[inferred]** for the purpose:
  - Types 1 and 2: `frame_to_stencil_tag` copies the frame to FBP 0x78 (TBP 0xf00). TEX0 =
    0xf00, 512x512, PSMCT24. TFX is MODULATE (type 1) or HIGHLIGHT2 (type 2). CLAMP is
    REGION_CLAMP to u 0..511, v 0..223.
  - Type 4: `scr0_stencil_tag` renders a mirrored stage with `pMirror_Wc/Ws` into a 256x112
    target (TEX0 256x256, CLAMP u 0..255, v 0..111), then restores 0x3f0/0x3f4. This is a planar
    reflection.
  - In all three, `S = (X_screen - 1791.5)/512` and `T = (Y_screen - 1935.5)/512`. The GS screen
    window is 1792..2304 x 1936..2160, half-texel adjusted **[inferred]**.
- Type 3 is an external texture with CLAMP_1=5 (CLAMP) and TEXA 127. Its UVs are centred
  (0.5, 0.5) and offset by the slope **[read]**.
- Types 5 and 6 are external tiled textures **[read]**:
  - With the default `T`, S = grid column and T = grid row.
  - Type 6 forces TFX=HIGHLIGHT2 (`|= 24<<32`) and CLAMP_1=0.
  - Type 5 falls back to an untextured PRIM if the texture handle is missing.
- Type 7 is a wireframe line strip (PRIM 2|8|0x40). Because the vertices are in strip order, it
  draws the vertical and diagonal edges of the grid **[inferred]**. Debug view.

Type 7 pipelining detail [read]:

- The edge is delayed through `VI09 -> VI06` (@0507/@0522/@0537) to pair with the vertex being
  stored.
- `adc = -(FCAND 0xfff) - edge`.
- Colour is a raw `MOVE VF10, VF23` (@0525/@0534). XYZ is `FTOI4(S*Q)`.

### 2.6 Survey claims checked (water)

- The survey said "25 ITOF0 ... integer height". **This is partly wrong [read].** The height
  arrives as a float (S-32 masked into .y). ITOF0 converts only:
  - the integer grid indices (`ITOF0.xz`),
  - the u8 colours (`ITOF0.xyzw VF23`).

  The MAX/MINI ops clamp the height into [min_height, max_height] and the colours into
  [0,128], [0,255] or [1,255].
- The water VU code does no matrix blending and reads no per-vertex matrix indices **[read]**.

### 2.7 Decoder note

0x40c4d0 @0489 shows `[D]`. The raw upper word in the ELF is 0x100002ff: a NOP with bit 28 (D)
set. File offset 0x31d42c, VA 0x41d32c **[read]**. So the decoder is right and the retail
microcode really carries a debug-break bit. It only halts when VU1 D-bit break is enabled
(FBRST/VPU_STAT), which retail does not do **[inferred]**. An HLE implementation can ignore it.

---

## 3. Particles: 0x40c500

### 3.1 Packet and VU1 memory map (`tag_make`)

**Head packet (`pTag_begin`) [read]:**

- `BASE 0x24` and `OFFSET 0x1e2`, so the batch buffers are at TOPS 36 and 518. 518+482 = 1000,
  which is exactly where `mpMat` starts.
- DIRECT A+D:
  - `TEST_1 = 0x51001`: ATE=1, ATST=NEVER, AFAIL=FB_ONLY, ZTE=1, ZTST=GEQUAL. Z is tested but
  never written.
  - `TEX0_1` from the header texture.
  - `ALPHA_1 = (mAlpha & 0xff) | (mAlpha>>8)<<32` (FIX).

VU1 data **[read]**:

| addr | content |
|---|---|
| 0x00 .. mTop-1 | UV rectangle table. REF `mAddr`, UNPACK V4-16 signed (`0x6d`, not USN), num = `mTop`. Each entry is `(u0, v0, u1, v1)` in GS UV units (FST). Lives below BASE, so at most 35 entries |
| 0x23 (35) | `(mFlag, mParam, F0, F1)`, V4-32. `mFlag` is the mode (`ILW.x` @0013). `mParam` is an integer depth offset (modes 1 and 3). `F0, F1` = `DAT_004d3a98/9c` = GLOBAL_MATRIX+0x1e8/+0x1ec. In the recovered `GLOBAL_MATRIX` layout (`c_water/305940_scr0_stencil_tag.cpp`) that is `vs.m[2][2]`, `vs.m[2][3]` **[inferred]** |
| 0x3e8-0x3eb (1000-1003) | `mpMat`, the billboard matrix. `draw` 0x3ba060 sets it to the transpose of the 3x3 of `DAT_004d39b0` = GLOBAL_MATRIX+0x100 = `wv` (world-to-view), with w = 0 and row 3 = (0,0,0,1). Row 0 = the view X axis in world space (R), row 1 = the view Y axis (U), row 2 = view Z **[read]** for the code, **[inferred]** for the naming. Only rows 0-2 are read |
| 0x3f0-0x3f3 | `Wc` (resident) |
| 0x3f4-0x3f7 | `Ws` (resident) |

### 3.2 Batch input (≤32 particles per batch) [read]

STCYCL CL=3, WL=1 gives 3 qwords per particle at `TOP+1+3i`.

| qword | content |
|---|---|
| TOP+0 | GIF tag, UNPACK V4-32 at 0x8000. Mode 0/1: `NLOOP=n, EOP=1, NREG=5, REGS=RGBAQ,UV,XYZF2,UV,XYZF2`. Mode 2/3: `NREG=9, REGS=RGBAQ,(UV,XYZF2)x4` |
| P0 = TOP+1+3i | `pVertex`, V4-32: `(x, y, z, size)` floats, world space |
| P1 = TOP+2+3i | `.w` = `pColor` byte via S-8 signed with STMASK 0x3f3f3f3f, so only w is written. **Despite the decomp name this is the index into the UV table**, used as an address by `ILW.w VI15` then `LQ 0(VI15)` (@0047/@0052-0054). Modes 2/3 also get `.xy` = `pRot` via V2-16 signed with STMASK 0xf0f0f0f0: the per-particle `(cos, sin)` int16 pair from table `DAT_00560980` |
| P2 = TOP+3+3i | `pSize`, V4-8 signed: **this is the RGBA colour**, stored unchanged into RGBAQ (`SQ VF23`). The decomp name `pSize` is misleading |

- The sin/cos table (`classPARTICLE::init` 0x3bae00) is `entry[r] = (u16)(32767*cos(r-512)) | (u16)(32767*sin(r-512))<<16`, with a 4096-step circle, so 512 = 45° **[read]**. The particle stores `angle & 0xfff`.
- The GS PRIM is written once by the draw-head A+D **[read]**:
  - Mode 0/1: `PRIM = 342` (0x156): SPRITE, TME, ABE, FST.
  - Mode 2/3: `PRIM = 340` (0x154): TRISTRIP, TME, ABE, FST. Flat shading.
- Each batch ends with MSCNT **[read]**.

**Output [read]:**

- The tag is copied to `TOP+121`. Particles start at `TOP+122`, using 5 qwords each (mode 0/1)
  or 9 qwords each (mode 2/3).
- `XGKICK TOP+121`.
- 4 kick slots in total, one per mode: @0085, @0155, @0281, @0414.

### 3.3 Init (@0000-0021) [read]

- `VF10 = (-1,-1,0,1)` and `VF11 = (1,1,0,1)`. Then `VF10 = B0*(-1) + B1*(-1) + B2*0 = -(R+U)`
  and `VF11 = R+U`, where `B0..B2 = Q[1000..1002]` and the ACC order is x, y, z.
- `VF02..05 = Ws`, `VF06..09 = Wc`. `VF06..08` are reloaded after their use as B rows.
- Mode from `Q[35].x`:

  | mFlag | entry |
  |---|---|
  | 2 | L0159 |
  | 3 | L0285 |
  | 1 | L0089 |
  | other (0) | L0022 |

### 3.4 Mode 0, sprite (L0022, pipelined) [read]

For each particle with `P = P0.xyz` and `s = P0.w`:

- Corners:
  - `A = s*(-(R+U)) + P` via `MULAw.xyz ACC, VF10, s`, then `MADDw.xyz` with `P*1`.
  - `B = s*(R+U) + P`.
- Screen transform, w first, for both corners: `SA = Ws3 + Ws0*A.x + Ws1*A.y + Ws2*A.z`, and
  `SB` the same way.
- Clip transform, x first: `KA = Wc0*A.x + Wc1*A.y + Wc2*A.z + Wc3`, and `KB` the same way.
- Divide: `Q = 1/SA.w` only. Both corners use it: `XYZ_A = FTOI4(SA.xyz*Q)` and
  `XYZ_B = FTOI4(SB.xyz*Q)`. This is exact for billboards because `R` and `U` are
  perpendicular to the view direction **[inferred]**.
- Cull: `CLIP KA`, `CLIP KB`, then `FCAND 0x000fff`. If either corner is outside any plane, the
  ADC bit is set (`w = 0xffff`) on corner B only, and the whole sprite is dropped.
  - Corner A's w word is never written in this mode, so it holds stale buffer data. This is
    harmless for SPRITE because the first vertex never kicks **[inferred]**.
- Output: `RGBAQ = P2`, `UV = (t.x, t.y)`, `XYZF2 = A`, `UV = (t.z, t.w)`, `XYZF2 = B`, where
  `t = Q[P1.w]`. The UV zw words and A's w word are stale, which the GS ignores.

### 3.5 Mode 1, sprite with depth offset (L0089, not pipelined) [read]

The same as mode 0, with these differences:

- `SA` is computed x first: `MULAx VF02`, `MADDAy`, `MADDAz`, `MADDw VF05` (@0110-0113).
  `SB` stays w first (@0116-0119).
- Depth offset:
  - `p = ITOF0(mParam)`. Then `Z' = ACC.zw + p*(F0, F1)`, where ACC is still `Ws0*x+Ws1*y+Ws2*z`
    of corner A (`MADDAy.zw ACC, VF15, VF15y`, @0114). Then `Z'.zw += Ws3.zw` (@0115).
  - `Q2 = 1/Z'.w`, and **both** corners take `z = Z'.z * Q2` (@0136-0137).
  - x and y still use `Q = 1/SA.w`.
- If `F0, F1` are the third row of the view-to-screen matrix, this equals moving the point by
  `p` along the view z axis for the depth value only. The particle is pulled forward or back in
  Z without moving on screen **[inferred]**.
- Cull: CLIP both corners, then `FCAND 0xfff`. The ADC word is written on **both** XYZF2.

### 3.6 Mode 2, rotated quad (L0159) and mode 3, rotated quad with depth offset (L0285) [read]

Rotation (ITOF15 use):

- `(c, s) = ITOF15(P1.xy)` = `(32767/32768)*(cos(θ-45°), sin(θ-45°))`.
- Corner directions:
  - `d0 = (s, -c, 0)`
  - `d1 = (c, s, 0)`
  - `d2 = -d1`, via `MULx` with `VF01.x = -1`
  - `d3 = -d0`
- Each direction goes to world space as `B0*dx + B1*dy + B2*dz`, ACC order x, y, z
  (@0198-0209).
- Then `Ck = dk_world*(s_p*√2) + P`, where `s_p = P0.w` and `VF21.w *= I` with
  I = 1.4142135 (@0182-0183, @0210-0217).
- At θ=0 the corners are `C0 = P + s_p(R-U)`, `C1 = P + s_p(R+U)`, `C2 = P - s_p(R+U)`,
  `C3 = P + s_p(U-R)`. This is an axis-aligned square with half-side `s_p`, and the table's -45°
  offset cancels the diamond **[inferred]**.

Transforms:

- Screen: `S_k = Ws·C_k` with ACC order w first, for k=0..3. Mode 3 computes `S_0` x first
  (@0345-0348).
- Clip: `K_k = Wc·C_k`, w first. **The ACC order differs from mode 0**, which uses x first for
  Wc.
- `Q = 1/S_0.w`, and all four corners use it (`MULq.xyzw`).
- Mode 3 only: `Z' = ACC(S_0 without w) + p*(F0,F1) + Ws3.zw`, `Q2 = 1/Z'.w`, and **all four
  corners get z = Z'.z*Q2**, so the quad has flat depth (@0349-0350, @0366, @0394-0397).

Cull and output:

- `CLIP K0..K3`, then `FCAND 0xffffff`, then `VI14 = -VI01`.
- ADC words: `C0.w = C1.w = 0x8000` (always no-kick, so the strip does not join the previous
  particle). `C2.w = C3.w = VI14`, either 0 or 0xffff (@0271-0274).
- Output (9 qwords): `RGBAQ = P2`, then `UV(t.x, t.y)`, `XYZF2 C0`, `UV(t.z, t.y)`, `XYZF2 C1`,
  `UV(t.x, t.w)`, `XYZF2 C2`, `UV(t.z, t.w)`, `XYZF2 C3` (@0253-0260).
- Texture orientation relative to mode 0 **[inferred]**: in mode 0, u grows along +R and v along
  +U. In modes 2/3 at θ=0, u grows along +U and v along -R. The texture is therefore turned 90°.

### 3.7 Survey claims checked (particles)

- "ITOF15 ... corners per particle" is **inexact [read]**. ITOF15 only converts the int16 sin/cos
  pair in modes 2/3. Corners are made from the billboard matrix rows and the float size.
- The "12 CLIPs" count is right: 2+2+4+4. The FTOI4 ops are the 2 or 4 corner conversions per
  mode.
- The program reads no per-vertex matrices, so there is no blending. The per-particle index
  `P1.w` selects a **UV rectangle**, not a matrix **[read]**.

---

## 4. Stage[22]: 0x40c4c0, shadow-map receiver pass with a full clipper

### 4.1 Memory map

| addr | content |
|---|---|
| 0x000 | Constant from the program packet (`STCYCL 4,4; UNPACK V4-32 num=2 -> 0`): GIF tag `NLOOP=0, EOP=1, PRE=1, PRIM=0x3d` (TRIFAN\|IIP\|TME\|FGE), `NREG=3, REGS=ST,RGBAQ,XYZF2` **[read]** |
| 0x001 | Same, with `PRIM=0x3c` (TRISTRIP\|IIP\|TME\|FGE) **[read]** |
| 0x013-0x01f | Clipper save area: VF08-11, VF17-19, VF29-31 and VI01-13 **[read]** |
| 0x021.. and 0x04e.. | Clipper ping-pong polygon buffers. 3 qwords per vertex: clip, screen (homogeneous), light. Up to 15 vertices each **[read]** for the addresses, **[inferred]** for the capacity |
| 0x07d.. | Output for clipped fans: GIF tag plus 3 qwords per vertex **[read]** |
| 0x3ec-0x3ed | DIRECT-style A+D packet uploaded by `shadowmap_draw` (`0x6c0203ec`): a GIF tag (A+D, NLOOP=1) and `TEX0_2` = the shadow texture. The VU kicks it before every strip batch and every fan **[read]** |
| 0x3ef | Loaded into VF17 at init and then overwritten: dead **[read]** |
| 0x3f0-0x3f3 | `Wc` = `DAT_004d3610[wb].m1` **[read]** |
| 0x3f4-0x3f7 | `Ws` = `DAT_004d3610[wb].m2` **[read]** |
| 0x3fc-0x3ff | `L` = `pMat->m[5]`, uploaded just before the stage loop. It overwrites `m[4]`, which was uploaded earlier **[read]** |

`m[5]` is `tex_coord_mat ∘ m[1]` with `m[1]` = light view-screen matrix ∘ light camera
(`c_shadow/3c6af0_make_light_view_mat.cpp`). That makes
`L·v = (ts*X + tt*W, ts*Y + tt*W, W, 0)`, where:

- `(X, Y, W)` are the light-screen homogeneous coordinates,
- `ts = 0.999/size`,
- `tt = -0.999*(2048/size - 0.5)`.

So `S/Q = 0.999*((X/W - 2048)/size + 0.5)`, and `Lz = W` is the depth along the light
**[inferred]** from the decomp. The VU only sees the matrix.

GS state during this pass **[read]** for what is set, **[inferred]** for its effect:

- PRMODE = 536 (IIP\|TME\|CTXT=1). TEST_2 = 0x51001 (ZTST GEQUAL, no Z write). TEX0_2 = shadow
  map, MODULATE.
- PRMODECONT is not set inside `shadowmap_draw` before the stage loop. It is set to 1 only later
  in the function. `shadowmap_init` sets it to 0 in several places. If AC=0 at this point,
  PRMODE replaces the PRIM attribute bits, so FGE in the constant tags has no effect and drawing
  goes to context 2. This needs a runtime check.

### 4.2 Input batch (stage vertex format as far as this program reads it) [read]

- `TOP+0` is the GIF tag. `NLOOP & 0x7fff` = N vertices.
- Then 4 qwords per vertex at `TOP+1+4i`. The program reads only:
  - `q0.xyz`: position (q0.w is ignored; VF00w is used instead),
  - `q3.w` bit 1 (`IAND VI05, VI13=2, VI07`): a "no-kick / strip restart" flag.
- `q1`, `q2` and the rest of `q3` are ignored. The other stage programs use them; see their
  docs.
- Output is at `TOP+1+4N`:
  - The tag gets `.x` = the input tag's x word (NLOOP\|EOP). Continuation batches add 2.
  - `.yzw` = `Q[1]`.
  - Then 3 qwords per vertex.

### 4.3 Control flow [read]

- **Init (@0000-0028):**
  - Loads Wc into VF26-29, Ws into VF01-04 and L into VF05-08.
  - Builds the constant colour `VF23 = FTOI0(128, 255, 128, 128)`. That is R=128, G=255, B=128,
    A=128, written as RGBAQ for every vertex. `I=128` sets x/z, `MULi.w` sets w, `I=255` sets y.
  - Sets `VI13 = 2`, `VI15 = 0x80` (unused), `VI01 = 0x8000`, then branches to L0086 ([E]).
  - Slot 0028 (`IADD VI11, VI00, VI00`, which would clear the history register) sits after the
    B delay slot and is **unreachable**. VI11 is therefore never cleared, and the
    `IADD VI11, VI11, VI00` at @0042/@0101 does nothing. A garbage start value in VI11 can
    affect the first ~8 vertices after the program loads **[inferred]**.
- **First batch after MSCAL:** resumes at @0088 and runs loop L0102 (@0102-0137). It kicks
  0x3ec, then the strip buffer, then ends at @0138 [E].
- **Later batches:** resume at @0140. They copy the **last two output vertices of the previous
  buffer** (6 qwords from `VI06-6`) to the start of the new output, set NLOOP+2, then branch to
  L0102. This keeps a strip continuous across batches.
- **@0029-0085 (L0029) is a pipelined strip-only variant with no clipper.** Nothing branches to
  it except its own `B L0029` @0084, and the only MSCAL is to 0. It is unreachable unless some
  stage data packet issues `MSCAL 29`, which I could not check because that data is on disc
  **[inferred]**. Its kicks (@0081/0082) and its single CLIP are included in the survey's
  "7 kicks, 16 CLIPs".

### 4.4 Per-vertex maths in L0102 [read]

- `S = Ws3 + Ws0*x + Ws1*y + Ws2*z`, w first (@0105-0108).
- `K = Wc0*x + Wc1*y + Wc2*z + Wc3`, x first (@0109-0112).
- `Lv = L0*x + L1*y + L2*z + L3`, x first (@0113-0116).
- History shifts are done with lower-pipe MOVEs, which read the values before this vertex
  overwrites them:
  - screen: `VF22 <- VF21 <- VF20`
  - clip: `VF11 <- VF10 <- VF09`
  - light: `VF16 <- VF15 <- VF25`
- `CLIPw.xyz` is applied to all three history vertices every iteration: `K_k`, `K_{k-1}`,
  `K_{k-2}` (@0117-0119). The 18-bit flag window is therefore exactly the current triangle,
  even after the clipper has used the flag register.
- `light_behind = (MAC & 0x20)`, the sign of `Lv.z`, read by `FMAND` @0120. That is 4 cycles
  after `MADDw VF25` @0116 **[inferred]** (MAC-flag latency).
- `VI11 = (VI11<<1) | light_behind`. `VI03 = VI11 & 0xe0`, which holds the flags of the last 3
  vertices.
- `Q = 1/S.w`.
- `XYZ = FTOI4(S.xyz*Q)`.
- `STQ = Lv*Q`, i.e. `(Lx/Sw, Ly/Sw, Lz/Sw)`. This is projective texturing: the GS divides by
  Lz, and the 1/Sw factor makes the interpolation perspective-correct.
- `VI06 = VI03 + FCAND(0x03ffff)`. `adc = -( (q3.w & 2) + VI06 )`, written to the XYZF2 w word.
  The vertex is drawn only when all terms are zero.
- If `VI06 != 0`, the code goes to the clip path L0165. The strip triangle is not drawn there
  because its ADC is set.

### 4.5 Clipper (L0165-L0548) [read]

1. **Reject checks.** The triangle is dropped if any of these holds:
   - `q3.w & 2` is set (not a real triangle),
   - all three light-z values are negative (`VI03 == 0xe0`),
   - all three vertices are outside the same plane. `FCOR` with
     0xfdf7df / 0xffefbe / 0xffdf7d / 0xffbefb / 0xff7df7 tests -z, +x, -x, +y and -y. +z is
     never tested.
2. **Save registers** to 0x13-0x1f.
3. **Build the polygon** `[v_k, v_{k-1}, v_{k-2}, v_k]` (clip, screen, light) at 0x21.
4. **Sutherland-Hodgman, 6 passes** (@0227, @0277, @0327, @0377, @0427, @0477). Each pass walks
   the edges A→B:
   - Emit A if inside.
   - If the inside state of A differs from B, compute `t = -dA/(dB-dA)` with
     `DIV Q, (-dA).c, (dB-dA).c`.
   - Emit `A + (B-A)*t` for all three attributes, as `MULAq` then `MADDw ... VF00w`, i.e.
     `ACC = (B-A)*t; out = ACC + A`.

   | pass | plane | d | component | flag tested |
   |---|---|---|---|---|
   | 1 | -z | `K + K.w` | .z | 0x20 |
   | 2 | +x | `K - K.w` | .x | 0x01 |
   | 3 | -x | `K + K.w` | .x | 0x02 |
   | 4 | +y | `K - K.w` | .y | 0x04 |
   | 5 | -y | `K + K.w` | .y | 0x08 |
   | 6 | light near | `Lv - 1` (`CLIPw.xyz` of `Lv` against w=1, test 0x10) | .z | 0x10 |

   - Pass 6 **keeps the side where it emits flagged vertices**: `IBEQ VI01,VI00` skips the
     emit, so it keeps `Lv.z > 1`. In other words it keeps receiver geometry at light depth > 1.
   - The clip-space far plane (+z) is never clipped.
   - In passes 1-5, the first FCAND sees A's flags (4 cycles after `CLIP A`) and the second sees
     B's **[inferred]** (CLIP flag latency).
   - After each pass the polygon is closed by copying its first vertex to the end, and the
     buffers are swapped. If the polygon comes out empty, the triangle is skipped.
5. **Emit a fan** (@0520-0547):
   - `XGKICK 0` sends tag[0], which writes PRIM=TRIFAN via PRE and resets the vertex queue.
   - Tag at 0x7d: `NLOOP = count`, EOP set, yzw from Q[0].
   - Each vertex: `STQ = light*Q`, `RGBAQ = VF23`, and `XYZF2 = FTOI4((screen.xyz with z + 160000.0, screen.w) * Q)`
     with `Q = 1/screen.w`.
   - **The clipped vertices get a depth bias: `z = (Zh + 160000)/W`** (`ADDi.z` with
     `LOI 160000.0` @0528/@0540). Unclipped strip vertices get none.
   - The w word is `FTOI4(W*Q) ≈ 16`, so ADC=0 and fog=1.
   - Kicks 0x3ec, then the fan.
6. **Restore registers** and continue the strip loop at L0133.

Fans are kicked during the loop, so on the GS they arrive **before** the strip batch they came
from. That batch's tag then re-sets PRIM to TRISTRIP with PRE=1 **[read]**.

Why the bias exists is not known. It may match the bias of the base-pass clipper so that the
GEQUAL test against the base-pass depth passes **[inferred]**. The lead should check whether the
normal stage clipping programs add the same 160000.

### 4.6 What it does

It re-draws stage geometry that receives a shadow:

- position and depth are the same as the base pass,
- the colour is constant (128, 255, 128, 128),
- the texture is the shadow map, projected through the light's texture matrix `L`.

Triangles behind the light are culled. Triangles that cross the view frustum or the light near
plane are clipped. This is a projected-shadow-texture pass **[inferred]** from the code plus
`shadowmap_draw`.

---

## 5. Differences inside the family (diff summary)

- **0x40c4d0**: the 7 type branches share the position, clip and ADC code. They differ only in
  colour and ST (see the table in 2.5) **[read]**. Notable details:
  - type 1 clamps to 128 and does not touch alpha,
  - types 2 and 6 replace alpha with a slope term; type 4 adds the slope to alpha,
  - type 5 has a lower clamp of 1.0,
  - type 6 uses the unclamped height for the texture,
  - type 3 passes the colour through raw,
  - type 7 is a line strip with 2 registers per vertex.
- **0x40c500**:
  - modes 0 and 1 are 2-corner sprites; modes 2 and 3 are 4-corner rotated strips,
  - modes 1 and 3 add the `mParam` depth offset and use one depth value for the whole
    primitive,
  - the ACC order of the Ws and Wc chains differs per mode (listed in 3.4-3.6) **[read]**.
- **0x40c4c0**: the live path is L0086/L0102 plus the clipper. L0029 is a dead strip-only
  version **[read]** for the code, **[inferred]** for "dead".

## 6. Shader notes

- **Water:**
  - One vertex shader with a `type` uniform.
  - Inputs per vertex:
    - grid `(gx, gz)` as integers,
    - height `h` (float, clamp to `[min_height, max_height]` before transforming; type 6's
      texture uses the unclamped value),
    - slopes `(dx, dz)`,
    - colour u8x4,
    - `edge`.
  - Position: `Ws·Mv·(gx, h, gz, 1)`.
  - Cull a triangle if any of its 3 vertices fails `|K.xyz| <= K.w` with `K = Wc·Mv·v`. In
    practice this is a guard band, so ordinary GPU clipping plus discarding triangles that touch
    column 0 reproduces it.
  - Types 1/2/4: `ST = ((S.xy + Ds*d)/S.w - (1791.5, 1935.5))/512` into a screen-copy texture
    (or the reflection target for type 4), with region clamp.
  - Colour per the table in 2.5, with the exact clamps, then RGBA/128 modulate in the fragment
    stage (GS MODULATE).
  - Type 3: constant-Q UV. Types 5/6: perspective-correct `T·g` plus offset.
- **Particles:** expand on the CPU or in a geometry/vertex-pull shader.
  - Mode 0/1: a screen-axis-aligned rectangle between the projected corners `P ± s(R+U)`, using
    the same 1/w for both corners.
  - Mode 2/3: a 4-vertex strip with corners `P + s√2·rot(θ-45°)` in the R/U plane, UVs as in
    3.6.
  - UVs are integer texel units (FST) from a per-header table.
  - Depth offset: z only, from `mParam*(F0,F1)`.
  - Cull the whole particle if any corner is outside `Wc`.
  - Z-test GEQUAL with no Z write; alpha per `mAlpha`.
- **Stage[22]:**
  - Vertex: `S = Ws·p` and `STQ = L·p`. The fragment samples the shadow map at
    `(Lx/Lz, Ly/Lz)`, modulated by (128,255,128,128)/128.
  - Discard where `Lz < 0` for all vertices. Clip at `Lz = 1`; a fragment-side test
    `Lz >= 1` is a close approximation.
  - Z-test GEQUAL against the base-pass depth, no Z write.
  - To be bit-exact the depth must equal the base pass's depth. Clipped polygons carry
    `+160000/W` in z.

## 7. Open questions

1. Stage[22]: what is PRMODECONT when the pass runs? That decides whether context 2 and PRMODE
   apply, and whether the constant tags' FGE bit matters.
2. Stage[22]: does any disc stage data use `MSCAL 29`, which would make L0029 reachable? Do the
   normal stage clippers also add `+160000` to z for clipped fans?
3. Stage[22]: VI11 is never cleared (@0028 is unreachable). What value does it hold from the
   previously resident program? It only affects the first few triangles.
4. Particles: confirm that `DAT_004d3a98/9c` are `vs.m[2][2]`, `vs.m[2][3]`. The
   `GLOBAL_MATRIX` layout in `305940_scr0_stencil_tag.cpp` is recovered and unverified.
5. Particles: the `pSize`/`pColor` naming in `PARTICLE_HEADER` is swapped relative to how the VU
   uses them (colour vs UV index). Decomp names should be fixed.
6. Water: types 1/2 keep the input vertex alpha (type 1) or replace it (type 2). Check whether
   `mpColor` alpha is ever changed at runtime; it is 0x80 at init.
7. Water and particle software pipelines: the exact Q and flag timing assumed above (DIV result
   read 7+ cycles later, CLIP/MAC flags read 4 cycles later) should be confirmed against an
   interpreter run. Water type 7 reads Q exactly 7 cycles after DIV (@0517→@0524 and
   @0532→@0539). Particle mode 1 does the same (@0117→@0124).
