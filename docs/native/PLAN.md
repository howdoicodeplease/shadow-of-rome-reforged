# Native renderer plan

Status, 2026-12-12 evening: Phase 0 (seams) and Phase 1 (movies) done.
Phase 3 (Model) and Phase 4 (Stage) landed and pass the RAM-hash check;
see the progress tracker below. Every seam is a no-op unless `SOR_NATIVE`
turns a system on (`model:native,stage:native,movie:native` in the
"native renderer" launcher).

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

## Performance target

Set by the user: **240 fps at 4K without ray tracing**, so that with RT on
it still holds **at least 120 fps**, on their RTX 5080.

| Budget | Per rendered frame |
| --- | --- |
| No RT | 4.17 ms (GPU and render-thread CPU each) |
| RT on | 8.33 ms |

- **The sim stays 60 Hz and bit-exact.** It runs on its own thread and
  must finish a tick in under 16.7 ms; the target is 8 ms or less (the
  arena measures 8.7 to 11.2 ms today). Rendering never waits on it.
- **Frames between ticks are interpolated**, with alpha = time since the
  last tick / tick length:
  - camera from `Machine::camera_ticks()` (previous and latest pos,
    target, up, fov), plus the late mouse `LookDelta` from `game.rs`
    applied on top, so view turns respond at display rate;
  - Model and Stage items by `PartKey` history (`prev(&PartKey)`): lerp
    world matrices and joints, never a combined world-to-clip matrix;
    no lerp after a camera cut or when a key is new;
  - GS-path draws (anything not native yet) repeat the latest tick;
  - the HUD is drawn from the latest tick only.
- **GPU split without RT** (4K output, about 1440p internal with
  DLSS/FSR/XeSS Quality): scene 1.8 ms, post and upscaler 1.0 ms, UI
  0.2 ms, present 0.2 ms, headroom 1.0 ms. **RT adds** about 4 ms:
  shadows 1.0, AO 1.0, reflections 1.5, denoise 0.5.
- **Frame generation** (FSR 3 FG, DLSS MFG) is an optional multiplier on
  top, not counted toward the target.
- **The GS translation path cannot reach this.** It takes 14 to 30 ms of
  GPU time at 4K today, so 240 fps needs Model, Stage, Particles and HUD
  native first.
- **Render-thread CPU**: 2 ms per frame or less. Native systems do no
  per-frame VIF/GIF interpretation.

## Progress tracker

**Native share** = native primitives / (native + GS primitives) per
frame, averaged over the corpus recordings (room-walk, run, run2, boot).
The stats line will show it as `native N%`, using a counter of draws fed
with draws off against draws emitted. Until that counter lands, this
table is the measure.

| System | Phase | Status |
| --- | --- | --- |
| Movies | 1 | Done. Native, matches GS 26 of 26 frames. Movie fill crops the baked-in bars. |
| HUD, menus, text | 2 | Native (hud:native). Every classPRIM_OT list (HUD, menus, message/print text, fades, letterbox, 2D effects) is captured at classPRIM_OT::draw 0x137850 as the register stream draw_tag_make wrote and assembled in sor-render/src/native_ui.rs from the GS state at its mark, so widescreen anchoring, UI layer, crisp text and prompts see identical draws. Corridor 30/30 frames and scene-test 6/6 scenes pixel-identical, RAM hash identical. Drawing UI lists on the native backend comes with rhi-vk/dx12. UI layer split bugs still open. |
| Characters (Model) | 3 | Landed. Opaque vu 0/1/2/18 parts. RAM hash identical. 2 of 10 corridor frames differ by 0.8 to 2% texel-level. |
| Levels (Stage) | 4 | Landed. vu 0 to 3 parts. Passes 10 of 10 corridor frames. |
| Particles, effects, blood | 5 | Not started |
| Water | 6 | Not started |
| Shadows | 7 | Not started. Blob shadows are blocky on the GS path (renderer thread). |
| Post effects | 8 | Modern edge smoothing (FXAA), HDR bloom, the game's colour grade and film grain in sor-render/src/post.rs (WGSL via wgpu, runs on Vulkan and D3D12); afterimage, haze, light haze, SMAA/TAA next. |
| Translation layer removed | 9 | Not started |
| Native backends | - | rhi-vk (Vulkan 1.3, device shared with wgpu, SOR_VK=1) and rhi-dx12 (SOR_DX12=1). Under SOR_VK=1 the native scene items (models, levels, clipped/shiny parts, fx, planar shadows) and the whole GS draw path (HUD, menus, text, the game's own post passes; native_gs.rs flush_rhi -> sor_native_rhi::vk::VkNative::encode_gs) are recorded with rhi-vk inside wgpu's submission (crate sor-native-rhi). Scene suite 53/53 shots pixel-identical to wgpu, validation clean. SOR_NATIVE_RHI=0 / SOR_NATIVE_RHI_GS=0 turn it off. Next: the post chain and present pass on rhi-vk, DX12 GS path, then the upscalers and frame generation. |

Still on the GS path inside Model and Stage: clipped parts (vu 4/5),
semi-transparent parts, shadow and mirror passes.

## What exists now

| Path | What it is |
| --- | --- |
| `crates/sor-native/src/system.rs` | The nine systems, the per-system `Mode` (`Gs` / `Shadow` / `Native`), and parsing of `SOR_NATIVE=hud:native,model:shadow` |
| `crates/sor-native/src/hooks.rs` | Hook table: every retail function a system is caught at, by address and role |
| `crates/sor-native/src/items.rs` | Draw items: `ModelDraw` (VU1 model inputs plus a `PartKey` for history), `SpriteBatch` (with its `Layer`), `MovieFrame`, `PostDraw`, materials, target keys |
| `crates/sor-native/src/ownership.rs` | Write ranges, then tag address, then owner, with frame-stamped claims (packets built in one frame and sent in the next) |
| `crates/sor-native/src/frame.rs` | `NativeFrame`, `SORNAT1` recording, camera-cut flag |
| `crates/sor-native/src/reference.rs` | CPU spec of the model[0] family maths |
| `crates/sor-native/src/upscale.rs` | Upscaler and frame-gen options, what each needs (jitter, motion, depth, reactive, hudless), Halton jitter |
| `crates/sor-native/src/backend/` | wgpu backend (feature `gpu`): model and sprite pipelines, motion-vector output, jitter, per-part history |
| `crates/sor-native/tests/gpu.rs` | GPU vs CPU reference: placement, colour, reject, skinning, depth, blending, textures, motion vectors |
| `tools/native-diff/` | Image diff with heat maps and per-system limits |
| `crates/sor-platform` `hw.rs` | `Hardware::set_tracking`: `DmaPacket::chunks` (tag address of every chunk) and DMA-written ranges (scratchpad copies) |
| `crates/sor-machine` `native.rs` | Capture: wraps hooked calls, runs the system's builder, records writes, claims; `FrameOut::native` |
| `crates/sor-vu1` `vif.rs` | `Vif1::feed_at`: each output with the offset of the VIFcode that made it |
| `crates/sor-gs` | `Gs::draws_enabled` (feed with draws off), `Command::Native`, `Gs::mark_native` |
| `crates/sor-gfx` `native.rs` | Routing of owned data in `Frontend` and the threaded `Pipeline` (`Pipeline::claim`) |
| `crates/sor-render` | ignores `Command::Native` until the native host is attached |

## Backend choice: wgpu now, own RHI (Vulkan, then D3D12) for RT and SDKs

This reconciles this plan with the original engineering plan doc
(https://claude.ai/artifact/ArnUXBhtk4YHPTXeSyvNdJ, "Rendering approach"),
which recommends an own RHI with Vulkan (`ash`) first, D3D12 (`windows`)
second, and wgpu as an optional fallback. That recommendation stands. The
order of getting there is:

1. **Transition on wgpu.** `sor-render` (the GS path) is wgpu 31 and keeps
   running during the transition. A mixed frame (part native, part GS) needs
   one device and one set of targets, so the first native systems (movies,
   HUD, model[0], then PBR forward+ and POM, which need nothing wgpu lacks)
   draw through `sor_native::backend::Backend` on `sor-render`'s
   `wgpu::Device`, and prove image parity there.
2. **The item vocabulary is the abstraction.** `sor_native::items` is
   backend-neutral: materials, parts, layers, jitter and motion are data,
   not API calls. The RHI backends implement it; nothing above them changes.
3. **`rhi-vk` (ash) arrives before the RT and vendor SDK work**, then
   `rhi-d3d12` (`windows`). Hardware ray tracing pipelines, DLSS/FSR/XeSS,
   frame generation, Reflex and DirectStorage need raw handles; wgpu's ray
   queries are still experimental and `as_hal` is only a stopgap.
4. **`unsafe` stays confined** to `rhi-vk`, `rhi-d3d12` and `sor-upscale`
   (crate-level `allow`), as the README already allows for vendor SDK FFI.
   `unsafe_code = "forbid"` holds everywhere else, including `sor-native`.
5. Once every system is native and the RHI backends are at parity, the wgpu
   backend becomes the fallback (the doc's option D).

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

## Upscaling and frame generation (designed in from the start)

The industry-standard arrangement (DLSS Super Resolution and Frame
Generation, FSR 3/4, XeSS), with the HUD and menus kept out of both:

```
render resolution, jittered          output resolution
+-------------------------+          +-------------------------------------------+
| 3D scene: colour,       |  -->     | upscaler (DLSS / FSR / XeSS / built-in)    |
| depth, motion vectors,  |          |   -> game post effects (DoF, glow, ...)    |
| reactive mask           |          |   -> frame generation (scene only, no UI)  |
+-------------------------+          |   -> UI layer composited on every frame    |
                                     |      (real and generated) -> present       |
UI layer: HUD, menus, text, movies   +-------------------------------------------+
drawn at output resolution, never jittered, upscaled or interpolated
```

- **Two layers.** Every item has a `Layer`. Scene items go to the
  render-resolution targets. UI items (HUD, menus, text, movie frames) go
  to an output-resolution UI target with alpha, which is composited last.
  - The UI is drawn once per real frame and laid over generated frames
    unchanged. This is how DLSS-G ("hudless" input) and FSR 3 (UI
    composition) keep menus from smearing or being "DLSSed".
  - It also makes text sharp at any render resolution: crisp text stops
    depending on internal resolution.
- **Jitter.** A Halton(2,3) sub-pixel offset per frame, with
  `8 * (output/render)²` phases (`upscale::jitter`, `phase_count`). It is
  applied to scene draws only, after the 12.4 position maths, so motion
  vectors are unaffected. UI is never jittered.
- **Motion vectors.** Written by the scene pipelines into an `Rg16Float`
  target as previous minus current position, in render pixels.
  - The backend keeps each part's joints and Ws by `PartKey` for one
    frame. This is only possible natively: the GS path sees
    post-transform vertices with no identity.
  - Static level geometry gets camera motion from last frame's Ws.
  - Particles and effects write zero motion and go in the reactive mask.
- **Depth.** The GS keeps the larger Z, which is already "reversed-Z".
  Upscaler SDKs take it with their inverted-depth flag. Near and far come
  from Wc.
- **Camera cuts.** `NativeFrame::camera_cut` (set on area loads, cutscene
  cuts and the PC orbit-camera handover) resets history in the backend and
  in the upscaler or frame-gen SDK.
- **Frame pacing.** The sim stays at a fixed 60 Hz. The native renderer can
  already draw true in-between frames by interpolating transforms (ADR
  0002). Frame generation sits on top of that, so 120+ fps output never
  changes the simulation.

Options (`upscale::Upscaler`, `upscale::FrameGen`):

| option | needs | build |
| --- | --- | --- |
| Off | nothing | default |
| Spatial (edge-adaptive upscale + sharpen, WGSL) | nothing; works on the GS path today | default |
| Temporal (built-in TAA upscaler, WGSL) | jitter, motion, depth, reactive | default |
| DLSS SR / FSR 3.1-4 / XeSS | the same, via the SDK | Cargo features `dlss`, `fsr`, `xess` |
| DLSS FG / FSR 3 FG | motion, depth, hudless scene, UI layer | features `dlss`, `fsr` |

The vendor SDKs are closed or C++ libraries, so they are reached through FFI
in a crate of their own (`sor-upscale`), behind those features. That crate
allows `unsafe` (as do the RHI backend crates later), because `wgpu`'s `as_hal`
hands over the D3D12/Vulkan resources the SDKs need. This follows the
README's rule for vendor SDKs: no C is compiled.

What works before every system is native:

- **The spatial upscaler** works now on any frame.
- **Temporal upscaling and frame generation** need motion vectors for the
  whole scene. They become correct once Model and Stage are native
  (Phases 3-4).
- **Partial native frames.** GS-path draws in a native frame get camera-only
  motion if they are level geometry. Otherwise they are marked reactive.
- **The UI split.** This is the HUD phase, which is why it now comes right
  after movies. Before HUD is native, the GS-path HUD is drawn after the
  post chain into fb0. The display reads 0x38, a copy of fb0 made at the
  start of the next frame, so the split point is the first HUD item of the
  frame. Its GS draws go to the UI target instead of fb0. The post passes
  that read fb0 stay before the split, so they are unaffected. The motion
  blur feedback stops carrying the HUD, which also removes HUD ghosting.

## Phase 0: the seams

Status: steps 1-5 and 8 are written, built (whole workspace, including the
game), and tested. Step 6 (the native host in `sor-render`) and step 7 come
with Phase 1, when there is a first item to draw.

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

### Phase 2: HUD, menus, text, fades (`System::Hud`), and the UI layer

This phase also builds:

- the output-resolution UI target;
- the compositor that lays it over the scene after upscaling and frame
  generation;
- the scene/UI split for any HUD still on the GS path.

**Done (GS path):** `sor-render/src/ui_layer.rs` splits the HUD's draws
into a per-buffer layer (`SOR_UI_LAYER=1`; `SOR_UI_LAYER=scene` presents the
scene alone for checking). The layer holds every affine GS blend exactly
(`scene * k + c`), follows the game's whole-buffer copy of the displayed
frame, and folds into the scene for the rare draw it cannot hold. Replay of
`room-walk` frames 2200, 3400 and 4400: the composite matches the old
output (at most 0.06% of pixels differ, PSNR above 53 dB; the difference
is the PS2 motion blur no longer smearing the previous frame's HUD), and
the scene-only picture has no HUD or dialogue box.

After it, the spatial upscaler can ship with the HUD at full sharpness.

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

Characters are the first scene system with motion vectors and jitter
(already in the model pipeline). Once Stage (Phase 4) is native too, the
temporal upscaler and the DLSS/FSR/XeSS features can be switched on.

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

## Modern rendering foundations (RT, PBR, POM, materials)

The original engineering plan doc lists PBR, a material system designed
early, HDR, AO, volumetrics and ray tracing as part of the Remastered path.
None of them should be a retrofit, so native items carry their inputs from
the first system ported.

| Feature | How it is built | Carried by native items from day one |
|---|---|---|
| Material system | Data records: albedo, normal, roughness, metal, AO, height, emissive, plus flags (alpha test, PS2 blend mode, two-sided, POM). Original materials map 1:1 to GS blend/test state, so the Original preset stays exact. Packs override by name (`_normal`, `_roughness`, `_metal`, `_ao`, `_height`). One bindless table. | `MaterialId` per draw, from the texture's stable asset ID |
| PBR shading | Clustered forward+, not deferred: content is alpha-heavy and GS blend modes must stay exact. A thin prepass (depth, normal, roughness, motion) feeds AO, SSR, RT and denoisers. The game's three directional lights and ambient (`Lv`/`Lc`) become scene lights. | World-space normals and the light set |
| Tangents, normal maps | MikkTSpace tangents generated when a mesh enters the mesh cache (keyed by asset ID + VU1 program, static/dynamic split). | `PartKey` mesh identity |
| Parallax occlusion mapping | Tangent-space ray march over `_height`, 8-32 steps by angle and distance, optional self-shadowing, pixel depth offset. Floors and walls first; skinned characters use normal maps first. Mip bias follows the upscale ratio. | Tangent frame, material flags |
| Ray tracing | BLAS per static stage mesh at load; characters skinned in compute, BLAS refit per frame; TLAS rebuilt per frame. Order: RT sun shadows, RT AO, reflections (water, polished floors), then probe GI as an option. Own SVGF-style denoiser, or DLSS Ray Reconstruction with DLSS. Runs on wgpu now: wgpu 31 exposes BLAS/TLAS and inline ray queries (`EXPERIMENTAL_RAY_QUERY`, Vulkan and DX12), feature `rt` in `sor-native` (see `docs/native/RT_PBR.md`). RT passes read the thin prepass and write into the scene before the upscaler, one trace per `RenderView`. `rhi-vk` is needed only for the vendor SDKs (Streamline/DLSS, FSR SDK, XeSS). Fallbacks: cascaded shadows, GTAO, SSR, baked probes. | Skinned vertex streams, instance transforms |
| HDR output | Linear RGBA16F scene, tonemap after the upscaler; HUD composited in output space at paper white; HDR10/scRGB swapchains. | `Layer` split |
| Other | GTAO, volumetric fog (game fog range drives a froxel volume), PBR bloom replacing the glow chain on the Remastered path, contact shadows. The Original preset keeps the PS2 post passes (Phase 8). | Depth, fog parameters |

Code still to add to `sor-native` for this (Phase 3, with model[0]):
`MaterialId` and a `Material` record in `items.rs`, tangents in the mesh
cache, and a `Lights` item from the VU1 light block. RT and the RHI crates
follow the order in "Backend choice".

## VR (OpenXR), designed in from the start

The engineering plan doc has the full design ("VR (OpenXR)" under First-person
mode). What it needs from this renderer, and where it stands:

| Need | Status |
|---|---|
| World-space items with per-part transforms (stereo needs geometry, not GS pixels) | Native Model/Stage items (Phases 3-4); anything left on the GS path shows as a flat quad |
| The camera as a list of views | `NativeFrame::views` / `RenderView` (eye offset, optional per-eye projection, per-view jitter); empty = one flat view |
| Both eyes in one pass | Multiview (`VK_KHR_multiview`, D3D12 view instancing) in `rhi-vk`/`rhi-d3d12`; the wgpu path stays one view |
| HUD, menus and subtitles as a separate layer | Done: the UI layer (`sor-render/src/ui_layer.rs`) becomes an OpenXR quad layer |
| Depth and motion vectors for the runtime's reprojection (ASW / space warp) | Native draws already write both; frame generation is off in VR |
| Rendering decoupled from the 30 Hz tick | The frame loop renders interpolated ticks |
| OpenXR runtime glue | A `sor-xr` crate behind a feature, `unsafe` confined there, Vulkan first |

Order: theatre mode (the flat picture on a virtual screen, works on today's
GS path) once `rhi-vk` exists; full stereo after Phases 3-4. Post effects
that are screen-space PS2 tricks (motion blur, DoF) are off in VR, and
scripted cameras play in theatre mode.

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
