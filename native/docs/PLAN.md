# Native renderer plan

Status: groundwork, 2026-12-12. Nothing here is built by the main workspace
or changes the game yet.

## Goal

Today every pixel reaches the screen as PS2 packets. The game's draw code
builds VIF/GIF data. `sor-vu1` runs the VU1 programs' maths in Rust,
`sor-gs` assembles GS primitives, and `sor-render` draws them with wgpu.

The goal is to take that translation layer out one system at a time. Each
of the game's rendering systems (characters, levels, particles and effects,
water, shadows, post effects, HUD and text, movies) should hand its draws to
a native backend directly, in its own terms: meshes, joint matrices, lights,
sprites and effect parameters. The GS path stays as the reference that each
system is checked against, and as the fallback for anything not yet moved.

End state:

- No VIF/GIF packets are interpreted for drawing.
- Textures and meshes come from the game's loaded files, not from GS memory.
- Render targets are native.
- `sor-gs`/`sor-vu1` survive as a debug reference only.

## What exists now (this folder)

`native/` is a Cargo workspace of its own, so the live build never compiles
it. Build it with `cargo test --manifest-path native/Cargo.toml`. It needs any
Vulkan or D3D12 adapter. A software Vulkan driver (lavapipe) is enough, and
the GPU tests skip themselves if there is no adapter.

| Path | What it is |
| --- | --- |
| `sor-native/src/system.rs` | The nine systems, the per-system `Mode` (`Gs` / `Shadow` / `Native`), and `SOR_NATIVE=hud:native,model:shadow` parsing |
| `sor-native/src/hooks.rs` | The hook table: every retail function a system is caught at, by address and role (item, packet, state, frame) |
| `sor-native/src/items.rs` | The draw-item vocabulary: `ModelDraw` (VU1 model inputs: vertices, joints, Wc/Ws, lights, part alpha), `SpriteBatch`, `MovieFrame`, `PostDraw`, materials and target keys matching `sor-render` |
| `sor-native/src/ownership.rs` | Finds an item's packets in the DMA stream (write ranges, then tag address, then owner) and splits packets into kept and owned pieces, so an item takes its packets' place in draw order |
| `sor-native/src/frame.rs` | `NativeFrame` (items in hook order, `Anchor` = index), and the `SORNAT1` recording format, in step with `SORGFX1` |
| `sor-native/src/reference.rs` | CPU specification of the model[0] family maths (skinning with 5-bit weights, lights, 12.4 positions, Z truncation, strip rules, guard-band reject) |
| `sor-native/src/backend/` | wgpu backend: model pipeline (vertex pulling, skinning, lighting, reject and GS texture functions in WGSL), sprite pipeline (HUD, text, fades, movie frames), GS blend and depth-test subset, texture cache with a `TextureSource` hook for GS-memory textures |
| `sor-native/tests/gpu.rs` | Draws items on the GPU and checks pixels against the CPU reference: placement, colour, reject, skinning, depth, blending, texture modulate |
| `native-diff/` | Image diff for verification: PNG files or folders, heat maps, `report.md`, per-system thresholds, ignore rectangles, exit code for scripts |

All 29 tests pass, and clippy is clean.

## Backend choice: stay on wgpu

**Recommendation: wgpu, used directly. No ash or windows-rs backends.**

- **It already is native Vulkan and D3D12.** wgpu 31 drives D3D12 and
  Vulkan itself. The layer this plan removes is the GS emulation, not wgpu.
- **It fits the workspace rules.** `unsafe_code = "forbid"` holds across
  the workspace. ash and windows-rs need `unsafe` on nearly every call,
  plus hand-written synchronisation and memory management, written twice
  (once per API).
- **It shares one device.** A mixed frame (part native, part GS) needs one
  device and one set of render targets. The native backend takes
  `sor-render`'s `wgpu::Device` and target views, so there is no interop.
- **There is an escape hatch.** If a feature ever needs raw API access
  (vendor upscalers, for example), `wgpu::Device::as_hal` gives it. Keep that
  in its own crate, behind a Cargo feature, with `unsafe` allowed only
  there. That is the same pattern the README sets for DLSS/FSR/XeSS FFI.

The backend is a struct, `sor_native::backend::Backend`, not a trait over
several APIs. If a second backend is ever needed, the item vocabulary is the
abstraction it would implement.

## Architecture

```
game code (sor-sim, by retail address through sor-machine's call router)
  |  hooked call (system not on Gs): read inputs -> Item; original still runs;
  |  RAM written during the call -> owned ranges
  v
DMA (sor-platform hw::run_chain)  -- each chunk now carries its tag address
  v
sor-gfx front end: ownership::split per packet
  |  kept pieces  -> VU1 stage / GS model as today
  |  owned pieces -> VU1 stage / GS model with output off (state kept),
  |                  and Command::Native(anchor) at the item's first piece
  v
sor-render execute(): on Command::Native, flush the pending GS batch,
  look up the target views for the item's TargetKey, and call
  sor_native::Backend::encode(views, [item])
```

Why the original packet code still runs: the simulation must see exactly
the same memory and return values as today (the README's one-way rule).
Skipping a packet builder could change heap pointers or flags that game logic
reads. Rendering never writes into the sim. Hooks only read.

Why ownership goes by tag address: a model's vertex data is mostly `ref`
DMA tags that point into model files loaded long before. The hooked call
writes the tags, not the data, so a chunk belongs to an item when the tag
that delivered it was written during the item's call.

Why owned pieces are still fed with output off: VU1 memory (headers,
double-buffer TOPS) and GS registers set inside an owned packet are still
needed by the packets that follow it.

Modes per system (`SOR_NATIVE`, later the settings menu):

- **Gs**: today. Hooks off, zero cost.
- **Shadow**: hooks build items and the frame is drawn twice. Picture A is
  everything through the GS (what you see). Picture B has the system's owned
  pieces replaced by its native items. `native-diff` compares A and B. Items
  are also recorded (`SOR_NATIVE_RECORD`) next to `SOR_GFX_RECORD`.
- **Native**: picture B is what you see.

## Phase 0: the seams (about 1-2 sessions)

These are small, additive changes in live crates. Each one is a no-op while
every system is on `Gs`. Coordinate with the renderer threads before
touching `sor-render`/`sor-gs`.

1. **`sor-platform::hw`**: `DmaPacket` gains `chunks: Vec<Chunk>`
   (`tag_addr`, byte range), filled in `run_chain` where `tadr` is known.
   Normal-mode transfers get one chunk with `tag_addr = MADR`.
2. **`sor-machine`**: a hook check in `call_inner` before the registry
   lookup, behind `Switches::any()`. For a hooked address:
   - call the system's item builder (reads guest memory through
     `sor-types` layouts);
   - start a `WriteRanges` on the `Ctx` (the `write_*` methods record when
     one is active);
   - run the original;
   - hand `(Anchor, ranges)` to the frame's `Owners`.
   `Boot::frame`/`FrameOut` also returns the `NativeFrame`.
3. **`sor-vu1`**: `Vif1::set_output(bool)`. When off, `XGKICK`/`DIRECT`
   output is dropped but VU memory and VIF registers update.
4. **`sor-gs`**: `Gs::set_output(bool)`, the same for primitives. Also add
   `Command::Native { anchor: u32 }`, which `Renderer::execute` ignores by
   default (the renderer thread has agreed to this).
5. **`sor-gfx`**: `Frontend::submit` runs `ownership::split` when owners
   exist, feeds pieces with output on or off, and emits `Command::Native`.
   `pipeline.rs` carries the `NativeFrame` alongside `Frame::commands`.
6. **`sor-render`**: a `NativeHost` field holding a `sor_native::Backend`
   on the renderer's own device. On `Command::Native`, flush the batch,
   build `TargetViews` from `targets`/`depths` for the item's `TargetKey`
   (creating them as a GS draw would), then call `encode`. `TextureSource`
   is implemented over `LocalMemory` with `sor_gs::tex` (decode as the GS
   path does).
7. **Shadow pictures**: in Shadow mode the frontend runs twice per frame
   (once with all pieces on and no Native commands, once as above). This is
   simplest offline: `gfx-replay` replays the same `SORGFX1` + `SORNAT1`
   pair twice and writes A and B PNG folders for `native-diff`. Live shadow
   mode can come later.
8. **Move the crates**: `native/sor-native` goes to `crates/sor-native` and
   `native/native-diff` to `tools/native-diff`, and both are added to the
   workspace members.

Done when: with `SOR_NATIVE` unset, `gfx-replay` output is byte-identical to
before. With `SOR_NATIVE=all:shadow` and no item builders written yet, the
pictures are still identical (nothing is owned).

## System map and phases

Addresses are in `sor-native/src/hooks.rs`. Every phase starts the same
way:

1. Run a call trace (`boot/sor-machine-call-recorder.patch`) over the corpus
   scenes and confirm the hook functions are hit. A hook that is never hit
   means the item is built elsewhere.
2. Write the item builder.
3. Run Shadow mode and diff.
4. Fix until the system's limits pass.
5. Flip the system's default to Native.

Order: cheapest and most isolated first, so the seams are proven on easy
systems, and unstable post effects last (the renderer thread reports that
DoF, glow and motion blur still have open bugs).

### Phase 1: movies (`System::Movie`)

- **Functions**: `Cms_MovieSetImage` 0x30ec50 (IPU output → GS image
  transfer). Decode is in `sor-platform::mpeg`.
- **GS usage**: a host→local image transfer, then sprites.
- **Native**: `MovieFrame`, which is the decoded RGBA uploaded as a texture
  and drawn as one sprite (done in the backend). This is the first test of
  the whole seam chain. Scaling now runs at output resolution, with linear
  filtering.
- **Limits**: threshold 8, 1% (filtering differs at edges).

### Phase 2: HUD, menus, text, fades (`System::Hud`)

- **Functions**:
  - `PRIM_OT::draw` 0x137850 and `draw_tag_make` 0x133960 (the 16 KB
    generic 2D packet builder);
  - `PRINT::trans_main`/`trans_mm`/`trans_ss`;
  - `MESSAGE::disp` 0x215880;
  - `ANM_SPR::spr_gp_disp` 0x334c00 and `Spr_trans_sub`;
  - `STATUS::trans` 0x2fdf00 (in-game status/HUD);
  - `CINESCO::trans` (letterbox);
  - `FADE_TASK::fade_trans*`;
  - `CreatPacketGt4St`/`Gt3St`/`LineF5`.
  Menus (`PAUSE_MENU`, `CONFIG`, `SAVELOAD::disp*`, `MAP::trans`,
  `SHOP::trans`) go through the same builders.
- **Data**: `PRIM_OT` entries (sprite rects, UVs, RGBA, TEX0).
- **GS usage**: PATH3 sprites, PSMT4/T8 font sheets with CLUTs, alpha
  blend.
- **Native**: `SpriteBatch` (done in the backend).
  - Crisp text moves here from `sor-render/font.rs`: the native path
    samples a high-resolution glyph atlas by character instead of
    recognising the font sheet in GS memory.
  - Widescreen HUD placement can then use real anchors rather than
    squeezing.
- **Limits**: threshold 8, 0.5%. Compare with crisp text off.

### Phase 3: characters and objects (`System::Model`), the largest win

- **Functions**:
  - `MODEL::draw_entry` 0x1526f0 (item);
  - `draw_entry_main`, `tag_make`, `parts_tag_link` (chooses `vu_type`
    per part);
  - `get_env_work` (part alpha/ID and GS env);
  - `MODEL_BASE::update_matrix` (joints);
  - `LIGHT::get_obj_light`;
  - the `make_*_parts_trans` effect passes;
  - stencil before/after;
  - the per-frame VU1 header at 0x14d750 (Wc, Ws, lights).
- **Data**: VU1 model batches (`docs/vu1/model-base.md` §2.3): float3
  position + matrix address A, float3 normal + address B, u16 UV/4096,
  flags h. Joints are 4 qwords from VU address 0. The `ModelVertex` and
  `ModelDraw` items already have this shape.
- **VU1**: model[0], 1, 2, 3/4/13 (clipped), 5/6 (rigid), 17, 18. Effects
  are model[7], 9-12, 14-16, 20.
- **Native**:
  - **Base program**: done in WGSL (skinning, three lights + ambient,
    reject).
  - **Still to add**: the model[2] back-face rule. The clipped programs
    become Base without the reject, because the GPU clips.
  - **Effect passes, each a second draw**: specular/light-map (11/12),
    refraction (10, samples the frame), semi screen-space UV (15), mask
    planes (14), toon ramp (9), shadow-map caster (16, Phase 7).
  - **Mesh cache**: keyed by guest address and an area-load generation.
- **Alpha**: part alpha is the object ID that DoF and glow read, so it
  must match exactly. Compare with `--alpha` on raw targets.
- **Limits**: threshold 8, 0.5%, PSNR 35 at 1x. Then a visual pass at 4x,
  where native should be sharper, not different.

### Phase 4: level geometry (`System::Stage`)

- **Functions**:
  - `SCR::entry` 0x223e30 (vu 0-7, 21) and 0x223ac0 (mirror, vu 11/12);
  - `MODEL_SCR::tag_make`, `get_env_work`, `set_local_matrix`;
  - `SCR::box_check`/`clipping` (chooses the clipping programs);
  - scene fog (`set_scene_fog_wb/c`);
  - `LIGHT::get_scr_light` (four point lights).
- **VU1**: stage[0]-[7], 11, 12, 21 (`docs/vu1/stage.md`). Prelit vertex
  colour, fog, back-face, up to four point lights with falloff
  `max(0, 1 - d²k²)`.
- **Native**: a `StageDraw` item (prelit mesh, local matrix, fog, lights)
  and one shader with variants.
  - Clipped stage triangles are unfogged on the PS2 (`clipping.md`
    §7.1). Keep that, behind a "fix" option that stays off by default.
- **Limits**: as models.

### Phase 5: particles, effects, blood (`System::Particles`, `System::Effects`)

- **Particles**: `PARTICLE::draw` 0x3ba060 and `tag_make`. VU1 0x40c500,
  modes 0-3 (sprite, sprite + depth offset, rotated quad ± depth offset), at
  most 32 per batch. Becomes a `ParticleDraw` item with GPU expansion.
- **Effects**:
  - `EFC_SYS_COMMON::move` and `EFC_PCKT_SYS::move_*`;
  - `EFFECT::entry00`-`entry17` (polygons, polylines, spline trails, rings,
    hemisphere, movie polygon);
  - the `c_efcXX` classes;
  - `SCR_BLOOD::draw` with VU1 0x40c4e0/0x40c4f0.
  These are mostly PATH3 primitives built on the EE, so they become a
  general `PrimBatch` (vertices + GS state). The effect classes stay as
  they are.
- **Limits**: threshold 12, 1%. Additive blending accumulates rounding
  differences.

### Phase 6: water (`System::Water`)

- **Functions**:
  - `WATER::draw` 0x307b30 and `WATER_SURFACE::draw` 0x304740;
  - `make_draw_tag` 0x306ae0;
  - the stencil tags (`scr0_stencil_tag`, `frame_to_stencil_tag`);
  - `WATER_CTRL::update_mesh`.
- **VU1**: 0x40c4d0 (7 types, float height grid).
- **Native**: a grid mesh plus a per-type shader. The frame-to-stencil
  steps become a native copy of the colour target.

### Phase 7: shadows (`System::Shadows`)

- **Functions**:
  - `SHADOW::draw` 0x3c1a80 and `shadowmap_draw` 0x3c1be0 (hand-ported);
  - `shadowplanner_draw`, `shadowreflect_draw`;
  - `packet_obj_draw`/`packet_scr_draw`/`packet_set_light`;
  - `make_light_view_mat`, `Make_Clrstencil_Tag`;
  - `SHADOW_CTRL::move_*`.
- **VU1**: model[16] (caster), model[20], stage[22] (receiver, full
  clipper).
- **Native**: a real depth or ID shadow map at a chosen resolution (a PC
  option). Planar and reflect shadows re-use the model pipeline with a
  flattening matrix. This is where native looks clearly better than the GS.
  Keep a "PS2 look" path for the diff.

### Phase 8: post effects (`System::Post`), last

- **Functions**: `SCREFC::begin_effect`/`call_module`/`end_module`/
  `end_packet`/`end_effect`, plus one function per effect:
  - DoF: `screfc_depth_of_field`, `depth_of_field_blur`, `screfc_focus`,
    `zbuffer24_to_cache`, `zbuffer24_to_stencil`, `make_clut`/`trans_clut`;
  - bloom and glare: `screfc_bloom_glow`, `bloom_glare`, `star_glare`,
    `light_glare`, `directional_glow`, `reduction`;
  - others: colour correction, gradation fog, light scattering, heat haze,
    water, lens flare, cross fade, `direct_copy`;
  - `SCREEN_EFFECT::before` (quake).
- **GS usage**: the renderer thread's pass order, per frame:
  1. copy fb0 to 0x38 (displayed, previous frame);
  2. clear;
  3. shadow map;
  4. main scene into fb0 with Z at 0xb0;
  5. particles;
  6. motion blur (FIX=0x32 blend of fb0 with 0x78);
  7. DoF: Z read as Z16 into 0x78 CT16, then a T8H CLUT mask into alpha,
     then a half-pixel bilinear copy, then a blend by source alpha;
  8. glow: downsample to 256x112, a 16-bit swizzle to 0x88, a T8H
     bright-pass, reductions to 128x56 and 64x28, then an additive
     upscale;
  9. HUD.
  All of these are full-screen sprites drawn in 16 strips by scissor. The
  depth→CLUT→alpha tricks are where most GS-reinterpretation code lives.
- **Native**: one compute or fragment pass per effect, reading the native
  colour and depth targets.
  - **DoF**: real depth in, a blur radius from the game's focus and range
    parameters (read at `call_module`), and the same object-ID mask.
  - **Glow**: a proper downsample chain.
  - Parameters come from the `classSCREFC` work struct, not from CLUT
    contents.
- **Reference frames**: these effects still have open bugs on the GS path
  (blue/green wedges, doubling in the colosseum waiting room, DoF tick
  marks). Regenerate reference frames after those fixes. Where the GS
  reference is itself wrong, check against PCSX2 GS dumps (`gs-replay`)
  instead.
- **Limits**: threshold 16, 2%, PSNR 30. Blur kernels will not match
  bit-for-bit.

### Phase 9: drop the translation layer

With every system native:

- Textures move from `TexRef::Gs` to `TexRef::Native`, loaded from the
  game's files by hooks at `VRAM::get_tex_handle`, `MD_SYS::tex_trans_entry`,
  `Injection_clut`, `TEX_ANM::move`, `clut_changer` and `tex_mover`.
- Render targets become native: fb0, Z and the post scratch targets.
- `sor-gfx` stops feeding the GS model in normal play. `sor-gs`/`sor-vu1`
  stay for Shadow mode and debugging.
- Internal resolution, widescreen and frame interpolation become properties
  of the native camera instead of renderer patches.

## Verification

Four levels. Each one runs without a person watching.

1. **Maths vs VU1 port (CPU, no GPU).** Each native vertex stage has a CPU
   spec in `reference.rs`. Phase 3 adds a test that takes recorded VIF1
   batches (from `SORGFX1`), runs the matching `sor-vu1` port (bit-exact
   `Ps2F32`) and the native reference on the same inputs, and compares:
   - positions within 1/16 pixel;
   - colours within 1;
   - Z within 1 LSB;
   - the same set of rejected triangles.
   This catches formula errors before any pixels.
2. **GPU vs CPU reference.** As in `tests/gpu.rs`: the GPU draws items and
   the pixels must match `reference.rs`. Software Vulkan is enough.
3. **Image diff in Shadow mode.** The same recording is replayed into two
   picture folders, all-GS (A) and system native (B), and then
   `native-diff A B --out diff-<system>` writes `report.md` and heat maps.
   - Compare at 1x for the gates, and look at 4x by eye.
   - Leave out the FPS overlay with `--ignore`.
   - Use `--alpha` on raw targets (`Renderer::read_targets`) when checking
     the object-ID alpha.
4. **Corpus.** A fixed set of recordings that cover every system:
   - The one that exists now is `/mnt/project-files/renderer/room-walk.sorgfx.zst`:
     boot, cell dialogue (frames 1750-3100), cell walk (3100-3650) and the
     corridor (3700-5200).
   - Still to add: FMV and arena intro, a colosseum fight with blood and
     particles, a water area, a scene with shadow maps, the pause menu,
     save/load, and the world map.
   - Record them with the existing presses scripts (`boot/headless/`) and
     `SOR_GFX_RECORD` + `SOR_NATIVE_RECORD`.
   - Regenerate the references whenever the GS path changes.

Default limits (`native-diff` flags), tightened per system in the phases
above:

| system | threshold | max differing % | min PSNR dB |
| --- | ---: | ---: | ---: |
| movie | 8 | 1.0 | 35 |
| hud | 8 | 0.5 | 35 |
| model, stage | 8 | 0.5 | 35 |
| particles, effects | 12 | 1.0 | 32 |
| water, shadows | 12 | 1.5 | 32 |
| post | 16 | 2.0 | 30 |

A system flips to Native when all corpus frames pass and the heat maps
show no structured differences (edges, missing parts, offsets). Some
differences will be scattered noise from float rounding; those are
accepted.

## Risks and open questions

- **Hook coverage.** Some draw paths may bypass the listed functions
  (data-driven `vu_type`, debug paths). The phase-start call trace and the
  `Stats::skipped` counters show gaps. In Shadow mode a gap is visible in
  the diff, never on screen.
- **Write tracking cost.** Recording writes during hooked calls is cheap,
  but it touches the hot `write_*` path. Keep it behind a flag that is only
  checked when a hook is active.
- **Float model.** The GPU is not bit-exact with the VU (denormals,
  rounding, ACC order). Positions differ by up to about 1/16 pixel, which is
  within the limits. Level 1 keeps the formulas themselves exact.
- **Packets built once and replayed.** If a system builds a packet in one
  frame and kicks it again in later frames without calling the hook,
  ownership will not see the reuse. Fix it by keeping owners across frames
  for packet buffers that stay alive (to be found per system).
- **Coordination.** The renderer thread is still fixing post-effect bugs,
  and the 4K thread may change target sizing. Phase 0 steps 4 and 6 touch
  their crates, so do them together with those threads.
