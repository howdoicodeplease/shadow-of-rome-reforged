# ADR 0007: The renderer draws GS command lists with wgpu

Status: proposed, 2026-12-11

## Context

The game draws everything through the GS. Packets reach it three ways:
PATH3 (GIF DMA straight from EE memory), PATH2 (VIF1 `DIRECT`) and PATH1
(VU1 `XGKICK`, after the microprograms in `docs/vu1` have transformed the
vertices). `sor-platform` already captures GIF and VIF1 DMA transfers as
`hw::DmaPacket`s. The port cannot boot the game yet, so the renderer is
built and checked first against PCSX2 GS dumps recorded from the user's own
disc, which hold exactly what the GS received.

## Decision

1. **Two crates, one direction.**
   - `crates/sor-gs` has no GPU code. It reads GIF tags (PACKED,
     REGLIST, IMAGE), keeps the GS register state and the 4 MB local memory
     with the real swizzled layouts, assembles primitives, applies
     host→local and local→local transfers, keeps the CLUT buffer as the
     hardware does (CLD modes, CSM1/CSM2, CSA), and decodes the texture
     a draw uses at the moment it is drawn. It emits ordered
     `Command`s: batched `Draw`s carrying every piece of state they
     depend on, `MemWrite`s, `MemRead`s and `VSync`s. It also reads PCSX2
     GS dumps (`dump.rs`, xz and zstd through pure-Rust decoders) and
     walks VIF1 packets (`vif.rs`).
   - `crates/sor-render` turns those commands into GPU work with `wgpu`
     (D3D12 / Vulkan / Metal, pure Rust; no C is compiled).
   - Neither crate depends on `sor-sim`, and `sor-sim` depends on neither.
     The runtime will pass `DmaPacket`s from the platform to `sor-gs`.
2. **Render targets are GPU textures keyed by `FRAME.FBP`**, `Rgba16Float`,
   at `scale` × the GS size. Colour is stored as rgb/255 and alpha as
   alpha/128, so the GS's "0x80 = 1.0" alpha is exact in blend factors and
   tests. A new target is seeded from local memory; memory writes into a
   target are drawn into it. Depth is `Depth32Float` keyed by `ZBUF.ZBP`.
3. **Blending.** `((A - B) * C >> 7) + D` is split: when C is As or FIX the
   shader premultiplies the source side and fixed-function factors handle
   the destination; when C is Ad both sides use fixed-function `DstAlpha`
   factors. Subtractive forms use `Subtract`/`ReverseSubtract`. Only the
   `1 + C` forms are approximated.
4. **Tests** in the shader: alpha test with all eight comparisons, and
   `AFAIL` FB_ONLY/ZB_ONLY/RGB_ONLY as a second pass with the inverted test
   and reduced write masks; depth NEVER/ALWAYS/GEQUAL/GREATER; FBMSK per
   channel; FBA; fog; all four `TFX` modes with `TCC`; the four wrap modes
   including region clamp/repeat; nearest or bilinear (`MMAG`) filtering
   done by hand on the texel grid so the wrap modes stay exact.
5. **Render-to-texture.** A texture whose `TBP0` is a render target's base
   is sampled from a GPU copy of that target, so post effects and shadow
   maps work at any internal resolution.
6. **Presenting** reads `PMODE`, `DISPFB1/2` and `DISPLAY1/2` (with
   `MAGH`/`MAGV` and field mode) and composes the two circuits.
7. **PC options live here, never in the sim.** Internal resolution is
   `Settings::scale` today. Widescreen will widen the projection in the
   native VU1 stage (and the 2D layer's sprites) without touching game
   logic; frame interpolation, higher texture filtering and post effects
   are renderer settings.

## First result (2026-12-11)

A PCSX2 dump of the corridor scene (save state "resume", 4 frames, about
2,180 draws and 23,000 triangles a frame) replays through `gs-replay`
and matches PCSX2's own screenshot closely at 1x and 3x: geometry,
textures (PSMT4/T8 with CT32 CLUTs), fog, the HUD and the game's
depth-of-field post pass, which samples the frame buffer's alpha as a
PSMT8H index and the Z buffer as Z16. Remaining visible differences: small
light flares show through walls, and a faint vertical seam in the blur
pass. Both are most likely the destination alpha test (`DATE`), which the
post pass uses and the renderer does not implement yet.

Capture is hands-free: `tools/capture-gs/capture-gs.ps1` starts PCSX2 at a
save state, triggers its single-frame GS dump hotkey and files the dump in
`captures/gs/` (git-ignored).

## Not done yet

- The VU1 stage: native implementations of the 38 microprograms
  (`docs/vu1`) that turn VIF1 unpacks plus `MSCAL` into GIF packets.
  Until then, PATH1 data is available only from dumps.
- `DATE` (destination alpha test), `PABE`, dithering, `COLCLAMP = 0`
  wrapping, 16-bit frame-buffer quantisation, mipmapping (`MXL > 0`),
  `MemRead` write-back of GPU targets, and reinterpreting a target in
  another format (for example sampling a 32-bit target as PSMT8).
- A window: the `gs-replay` tool renders headless to PNG.

## Consequences

Captured frames from the real game can be replayed and compared with
PCSX2's own screenshots before any game code runs. Tests in
`crates/sor-render/tests` build GS packets by hand, so they need no game
data, and run on any adapter (including software Vulkan).

## Update: depth reinterpretation and smooth textures

- The depth-of-field / glow pass copies the Z24 depth buffer into a
  PSMCT16 buffer through a Z16 view, then reads that buffer back as
  PSMT8H to index a palette. The renderer now follows the bits through the
  GS swizzles on the GPU: a Z16 view of a 32-bit depth buffer (mode 9) and a
  32-bit view of a buffer drawn as PSMCT16 (modes 11-15). Draws into
  PSMCT16 buffers without blending are quantised to 5:5:5:1 so the stored
  bits match. This removed the vertical line on the left wall.
- `Settings::smooth_textures` (PC option, on by default; `gs-replay
  --native-textures` turns it off): textures of perspective (STQ) draws
  with REPEAT or CLAMP wrapping get a CPU-built mip chain and are sampled
  with trilinear, 16x anisotropic filtering. The game requests mipmapped
  filtering but sets MXL=0, so on the PS2 these textures alias. Sprites, HUD
  art and region-clamped textures keep exact GS sampling. Rendering only,
  no effect on gameplay.
