# Test-running the VU1 programs

This page records what the VU1 interpreter in `tools/vu1-dis` (`src/sim.rs`, `src/scene.rs`) established about the 38 programs. Claims are tagged:

- **[run]**: observed by executing the original instructions from your ELF in the interpreter.
- **[read]**: taken from code or the decomp.
- **[inferred]**: interpretation.

How to reproduce:

```
SOR_ELF="<path>\SLES_529.50" cargo test -p vu1-dis        # reference comparisons
cargo run -p vu1-dis -- hazards "<path>\SLES_529.50"      # latency report
```

Both read the programs from your ELF at run time, and the inputs are generated from fixed seeds, so no game data is stored. Without `SOR_ELF`, the ELF-backed tests return immediately and count as passed.

## 1. What the interpreter models

- **Arithmetic.** Every VU float operation goes through `sor_ps2::Ps2F32`: no denormals, NaN or Inf; saturation; truncation.
  - This is the EE FPU model. Since its update to a hardware-exact multiplier (Booth, non-commutative, sometimes 1 ulp low, so `1.0*x` is not always `x`), the interpreter passes the FMAC's `fs` lane as the left operand and the `ft`/broadcast/Q/I lane as the right one.
  - Whether the VU FMACs share the EE FPU's multiplier, and which operand the VU multiplier treats as which, is **not verified**.
  - So the interpreter proves the formulas and their operation order. It does not prove the float model.
- **Execution.**
  - Instructions issue one pair per cycle.
  - Branches and the E bit have one delay slot.
  - `LOI` is seen from the next slot onwards.
  - When upper and lower write the same register, the upper write wins.
- **XGKICK.** The GIF packet is captured by following its tags (PACKED, REGLIST and IMAGE) until EOP.
- **Timing.** These latencies come from the VU user's manual. They are parameters, not facts:
  - VF writes are usable 4 cycles later, with interlock (stall).
  - MAC and clip flags become visible 4 cycles after the producer, with no interlock.
  - DIV/SQRT write Q 7 cycles later and RSQRT 13 cycles later, with no interlock. WAITQ, or a second DIV, stalls.
  - VI results are usable by the next pair.

## 2. Reference comparisons (bit-exact) [run]

Independent Rust implementations of the formulas, written from the docs in their stated ACC order, were compared with the interpreter. The comparison covers every kicked GIF qword (ST, RGBAQ, XYZF2, including ADC and fog).

| program | doc | inputs | result |
|---|---|---|---|
| 0x40c280 model[0] | model-base.md §3.4 | 20 seeds × 3 batches × 24 vertices, with 2-matrix blending, rigid vertices, no-kick flags and clip rejects | **identical** |
| 0x40c3d0 stage[0] | stage.md §3.3 | 20 seeds × 3 batches × 20 vertices | **identical** |
| 0x40c420 stage[2] | stage.md §5.3 (4 point lights) | 20 seeds × 3 batches × 20 vertices | **identical** |

The first model[0] run did differ, but the error was in the test's own reference code: it tested h bit 14 instead of bit 11 for no-kick. The doc was right.

After the float model became hardware-exact, model[0] differed again by 1 ulp in ST. The program builds the weight scale as `MULi.w VF31, VF00, I`, i.e. 1.0 × 0x3b842108, which the new multiplier rounds to 0x3b842107. The reference had used the raw constant. With the reference doing the same 1.0 multiply, all three comparisons are identical again, and the latency report (§4) is unchanged line for line. [run]

What this confirms, under the model:

- The two-matrix blend (`M = Ma·wx + Mb·wy` with `wx = itof(field<<3)·(1/248)`, and `Ma` unweighted when idxB = 0).
- The light, colour, screen and clip ACC orders.
- The Q/ST maths.
- The CLIP + `FCAND 0x3ffff` reject over the last three vertices, including the carry across batches.
- The four-lane point-light falloff and the fog value, as documented.

## 3. Every program runs [run]

All programs with code were driven with synthetic scenes in their documented input layouts, 12 seeds × 3 batches each:

- the model layout for the model table;
- the stage layout for the stage table and blood;
- the grid layout for water, cycling through types 1–7;
- the sprite layout for particles, cycling through modes 0–3.

Only 0x40c380 (unreferenced) was not driven. No instruction was unimplemented. Coverage was 100 % of slots except in these programs:

| program | slots never executed | why |
|---|---|---|
| 0x40c4c0 stage[22] | @0028–0085 | Matches special.md: dead block. |
| 0x40c3c0 model[19] | @0078–0080, @0140–0142 | The "(3, 3, 128)" debug colour branch. It is unreachable while 0x3ee.x = 0 (model-base.md §4.8). |
| 0x40c330 model[11] | @0035 | |
| 0x40c4a0 stage[10] | @0065 | The zero-offset branch noted in stage.md §5.7. |

## 4. Latency dependence: the timing question [run]

### 4.1 Method

Each program was run with the default latencies. It was then run again with each latency moved by one cycle (flag ±1, DIV ±1, FMAC ±1), and every kicked qword was compared.

**Result: almost every program is scheduled exactly at the documented latencies.** Every Q read and every flag read sits at zero slack.

| sensitivity | programs |
|---|---|
| Output changes if **DIV latency is 8** (Q read exactly 7 cycles after DIV) | 290, 2b0, 2c0, 2d0, 2e0, 350, 3a0, 3b0, 3d0, 3e0, 3f0, 400, 410, 420, 430, 440, 450, 460, 490, 4a0, 4c0, 4d0, 4e0, 4f0, 500 |
| Output changes if **flag latency is 5** (FCAND/FMAND exactly 4 cycles after CLIP or MAC producer) | 280, 2a0, 2b0, 2c0, 2d0, 2f0, 300, 310, 330, 350, 360, 390, 3a0, 3b0, 3e0, 3f0, 400, 410, 420, 430, 440, 450, 460, 4c0, 4d0, 4f0, 500 |
| Output changes if **flag latency is 3** | 2a0 (@0121), 360 (@0096), 3e0 and 3f0 (@0065), 430 (@0064) |
| Output changes if **FMAC latency is 5** | 430 only. A stall moves its FMAND window. |
| No dependence at ±1 | 320, 340, 370, 3c0 |

### 4.2 What this settles

**The MAC flag latency must be exactly 4 cycles** **[run]/[inferred]**:

- In the back-face programs, `FMAND` reads the MAC flag exactly 4 cycles after `OPMSUB`, and the next FMAC op issues 1 cycle after the OPMSUB. Example: 0x40c2a0, OPMSUB @0117, MULAx @0118, FMAND @0121.
- With 3 cycles, FMAND would see the MULAx flags. With 5, it would see older flags. Either way the back-face test would be garbage.
- Since back-face culling evidently works on hardware, 4 is the only consistent value.
- The clip flag is read at exactly 4 everywhere, so it is ≤ 4. It is consistent with the same 4.

**DIV latency ≤ 7**, and 7 is consistent:

- Every Q consumer sits exactly 7 cycles after its DIV.
- With 8, every vertex would use the previous vertex's 1/w.
- No program bounds it from below (no read has a newer DIV landing 1 cycle later). The value 7 itself rests on the manual.

**Remaining assumption: branches.** Every clipper does `FCOR VI01, …` and then `IBNE VI01, …` in the very next slot, six times (e.g. 0x40c2b0 @0153–0169). The interpreter lets a branch see a VI written by the previous pair.

- If hardware made the branch see the old value, the trivial-reject tests in the clippers would lag by one plane.
- **[inferred]** This is a standard idiom in shipped microcode, which suggests the forwarding exists. It is still worth one PCSX2 or hardware check.

### 4.3 Implication for a native renderer

The game depends on exact VU timing in only one place: these flag and Q reads land exactly on time, so they behave like ordinary dependencies. A shader port can therefore treat flags as "this vertex's own CLIP/MAC result" and Q as "this vertex's 1/w", which is what the docs already do. Bit-exact emulation of VU1 itself would need the same 4/7 values.

## 5. Guard band: what Wc is [read]

The clip matrix at VU 0x3f0 is the camera's `prj` matrix, which is a guard band in x/y with real near and far planes. The chain is:

1. `classSCENE` lives at 0x4d3610. `gm_update` (`c_scene/14d590_gm_update.cpp`) copies `this+0x2a0` into the per-frame packet that `init` (`c_scene/14d750_init.cpp`) sets up as `UNPACK V4-32 16 qw → 0x3f0`.
2. So VU 0x3f0–0x3f3 = 0x4d38b0 and 0x3f4–0x3f7 = 0x4d3930 (`this+0x320`).
3. 0x4d38b0 is `GLOBAL_MATRIX` (`c_camera/146aa0_make_view_mat.cpp`):
   - +0x000 `prj` → VU **Wc**.
   - +0x040 `vs2` → VU 0x102 in the clippers (`DAT_004d38f0`).
   - +0x080 `ws` → VU **Ws**.
   - +0x200 `wclip` → `DAT_004d3ab0`, the sphere test.
4. `make_view_mat` builds them:
   - `prj = make_prj(nearz, farz, gsx, gsy)·wv` with `gsx = gsy = nearz·2000/scrz`. So the clip test `|x'| ≤ w'` means `|x/z| ≤ 2000/scrz` and `|y/z| ≤ 2000/scrz` in view space. In z it is the ordinary `nearz ≤ z ≤ farz` (`make_prj` is a GL-style projection with w = z).
   - `ws = vs·wv`, with `vs = sceVu0ViewScreenMatrix(scrz, 0.8, 0.46666667, 2048, 2048, 1, 16770000, nearz, farz)`. So screen `x = 2048 + 0.8·scrz·x/z` and `y = 2048 + 0.4667·scrz·y/z`.
   - Therefore the Wc box maps to screen **x ∈ 2048 ± 1600, y ∈ 2048 ± 933.3**, inside the GS's 0–4095 coordinate range.
   - `vs2` is exactly the map from `prj` clip space to that screen box: m00 = 1600, m11 = 933.3, and the offset is 2048.
   - `wclip` is four planes through the eye, with normals `normalize(±scrz, 0, −320)` and `normalize(0, ±scrz, −240)`. They map to screen x = 2048 ± 256 and y = 2048 ± 112. **[inferred]** This is the visible viewport (512 × 224 per field). It has no near or far plane, which matches clipping.md §2's "four planes".

What this means **[inferred]**:

- **The trivial-reject programs drop a whole triangle only when a vertex leaves the guard band** (about 6× the viewport width and 8× its height) **or crosses the near or far plane.** Triangles that cross the screen edges are drawn and scissored by the GS.
- **The clipping programs are chosen when a part's bounding sphere crosses the viewport edges** (`wclip`). They then clip against the guard band and near/far in `prj` space, and map the result to the screen with `vs2`.
  - In practice, only the near/far planes (and the rare guard-band crossing) change what appears on screen.
- **For a native renderer:** use standard frustum clipping, and reproduce the near/far behaviour exactly.
  - Near/far crossings are clipped only in the clipping programs.
  - In the trivial-reject programs they drop the triangle.
  - Guard-band rejection is visible only for huge triangles close to the camera.
- **Remaining unknowns:** `scrz`, `nearz` (`DAT_004e4820`) and `farz` (`DAT_004e4824`) are runtime values, and the scene sets near = 2.0 and far = 655350 at init.

## 6. What is still not proven

- **The VU float model.** The same caveat applies as for the EE model: hardware or PCSX2 reference values are needed, for add/sub alignment in particular, and for whether the VU multiplier rounds like the EE's Booth multiplier and with which operand order. A native shader should keep the program's `1.0 × I` for the weight scale (0x3b842107 under the EE model) until this is known.
- **The VI forwarding into branches** (§4.2).
- **Input layouts as the EE really builds them.** The scenes are built from the docs' layout tables, not by running the EE packet builders. A future step could feed real VIF packets from `ee-oracle` runs of `tag_make`.
- **References for the remaining programs.** Only model[0], stage[0] and stage[2] have a bit-exact reference. The others ran, with full coverage, but their formulas are checked only by reading.

## Native ports in `crates/sor-vu1` (2026-12-11) [run]

33 of the 38 programs now have Rust ports that the renderer runs instead of
the microcode. Each is compared with the interpreter running the original
instructions from your ELF, over every kicked qword (GIF tags included),
with random scenes in the game's input layouts:

```
SOR_ELF="<path>\SLES_529.50" cargo test -p sor-vu1 --test native
```

| family | programs | test |
|---|---|---|
| model base | 280, 290, 2a0, 2d0, 2e0, 300, 3a0, 3b0, 3c0 | `model_family_matches_interpreter`, `native_matches_interpreter` |
| model clipping | 2b0, 2c0 (incl. batch continuation and the clipped fans) | `model_clip_matches_interpreter` |
| model effects | 320, 330, 340, 360, 370, 390 | `model_effects_match_interpreter` |
| stage and blood | 3d0, 3e0, 3f0, 420, 430, 490, 4e0 | `stage_family_matches_interpreter` |
| stage clipping | 400, 410, 450, 460, 4f0 | `stage_family_matches_interpreter` |
| particles | 500, modes 0-3 | `particles_match_interpreter` |
| water | 4d0, types 1-7 | `water_matches_interpreter` |
| shadow-map receiver | 4c0 (stage[22], with its own clipper and the light-depth pass) | `shadow_receiver_matches_interpreter` |
| specular with clipping | 350 (model[13], 4-qword clipper records) | `model13_matches_interpreter` |

All match bit for bit. Quirks the ports reproduce: the stage clippers leave
Wc[2].w in the unused w word of clipped ST qwords (prelit and blood
versions); model[12]'s later-chunk pass-2 tag is sign-extended through
MTIR/MFIR; particle qwords the microcode never writes keep the buffer's
old contents; water types 2 and 6 build alpha from VF00.w, so it starts
at 1.0; water type 7 kicks the length its Q[973] tag gives (2 qwords per
vertex in the game); stage[22]'s light pass carries the w of the light
record that the last −y step left in VF11; model[13]'s second fan tag
gets NLOOP|EOP sign-extended through MFIR (0xffff8000 | count).

Every program with a known selector is now native. Not ported: the five
with none (2f0, 310, 380, 440, 4a0).

The VIF1 side also had to change: programs longer than 256 instructions
arrive in several `MPG`s, so micro memory is now assembled first and the
program is recognised when it starts.
