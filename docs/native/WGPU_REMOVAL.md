# Removing wgpu: native Vulkan and D3D12

Status, 2026-12-13. This is the work plan for the end state in
`docs/native/PLAN.md`: `sor-render` and `app/reforged` talk to `rhi-vk`
(ash Vulkan) and `rhi-dx12` (`windows` D3D12) directly, and **wgpu is not
linked at all**. The item vocabulary (`sor_native::items`) and the
`sor-native-rhi` recorders are already backend-neutral; they must not
change.

## What already runs on the own RHI

- GS command lists: `sor-native-rhi/src/vk/gs.rs`, `dx12/gs.rs`
  (`SOR_VK=1`, `SOR_DX12=1`).
- Native models, levels, fx, planar shadows: `vk.rs:encode`,
  `dx12.rs:encode`.
- The modern post chain's fullscreen passes and the present pass have
  rhi hand-over points (`sor-render/src/post.rs`, `lib.rs::present_inner`),
  and `sor-native-rhi` has `FsPass`.
- WGSL is consumed by both backends: naga -> SPIR-V on Vulkan, naga ->
  HLSL -> DXC/FXC on DX12 (`rhi-vk/src/shader.rs`,
  `rhi-dx12/src/shader.rs`).
- CPU mip chains and the shared-device plumbing (`shared.rs` in both).

Parity tests: `crates/sor-native-rhi/tests/match_wgpu.rs`.

## Headless native-Vulkan picture work (2026-12-13)

`tools/native-vk-scene` loads a scene snapshot, runs the game headless and
draws the whole GS stream with `sor_render::native_vk::NativeRenderer`
(no wgpu, no window), writing the displayed target to PNG. This is the
parity loop for the GS path while the app still renders with wgpu.

The cell scene now comes through that path with its geometry, HUD and
palettes. Fixes that made it work (all in `sor_render/src/native_vk.rs`):

- Passes only merge while consecutive, so clears/copies keep GS order.
- FBMSK masks channels (alpha-only masks and single R/G/B writes).
- Frame-buffer sources keep TEX0's window for wrapping; palettized reads
  (T8H/T4HL/T4HH) bind the CLUT; Z buffers are copied in for modes 6-9.
- Fresh colour/depth targets clear on first use; sampled targets copy
  before the pass that reads them (feedback allowed).

Remaining: the scene's light-map composition still shows vertical
darkening bands (the game's per-64px lighting blocks). The display
buffer `0x80038` gets its alpha (the light index) from eight 64px-wide
alpha-only fills; the final palette pass reads it back as an index
(`mode 3`). Dropping the draws that read `0x80038` removes the bands and
leaves a clean picture, so the next step is to compare those eight alpha
fills and the palette with the wgpu GS run. The glow/blur chains also
needed `u.opt[3]` (box-filtered shrink), which is now set like wgpu.

## What is still wgpu

| Area | Files | Why it blocks removal |
| --- | --- | --- |
| Device + swapchain + present | `app/reforged/src/game.rs`, `sor_render::Blit` | No surface/swapchain in either RHI; app creates wgpu instance/device/surface and `queue.present` |
| Render-target bookkeeping | `sor-render/src/lib.rs` (~2.5k lines), `target_as_texture`, `ensure_target`, `ensure_depth`, copies, uploads | wgpu creates/copies/uploads textures and tracks layouts; the RHI has no image->image copy, staging upload or automatic state tracking |
| Game post effects | `native_post.rs`, `post_color.rs`, `post_edge.rs`, `post_glow.rs`, `post_glare.rs`, `post_scatter.rs` | wgpu passes + scratch textures + depth sampling; needs `encode_fs`-style rhi passes |
| UI layer | `ui_layer.rs`, `app/reforged/src/ui.rs` | texture create/clear/copy + sampled quads; four app UI passes |
| Upscaler / TAA | `upscale.rs`, `taa.rs` | FSR EASU and bicubic passes, motion attachment, history; DLSS reads wgpu Vulkan handles |
| Replay / in-between | `replay.rs` | target/depth copies and re-execution |
| Water | `native_water.rs` | samples the frame's own targets; needs target views in rhi |
| Frame clear/copy | `native_frame.rs` | depth-writing clear and sampled copy |
| Ray tracing / PBR | `sor-native/src/rt/*`, `native_rt.rs` | wgpu BLAS/TLAS, compute dispatch, storage textures, texture arrays; DXR on DX12 |
| Overlays | `app/reforged/src/perf_overlay.rs`, `debug.rs`, `gpu_timer.rs`, `viewer.rs` | wgpu pipelines, timestamp queries |
| Tools/tests | `scene-test`, `gs-replay`, `boot-shot`, `gfx-replay`, `match_wgpu.rs` | `present()->wgpu::Texture`, `read_rgba`, `device.poll` |

`wgpu` appears in the manifests of: `sor-render`, `sor-native`,
`sor-native-rhi`, `rhi-vk` (feature `wgpu`), `rhi-dx12` (feature `wgpu`),
`sor-upscale`, `sor-rt-token`, `app/reforged`, `tools/scene-test`,
`tools/gs-replay`.

## Order of work

Each milestone keeps the game runnable; wgpu stays until the last step.

### A. Own presentation (unblocks the app)

1. `rhi-vk`: surface + swapchain module (`VK_KHR_surface`,
   `VK_KHR_win32_surface`, `VK_KHR_swapchain`), `raw-window-handle` input,
   acquire/present through the existing timeline `Frames`, resize, FIFO /
   Mailbox / Immediate.
2. `rhi-dx12`: keep `IDXGIFactory6` in `Context`, `CreateSwapChainForHwnd`
   flip model, present/resize, frame-latency flag.
3. `app/reforged`: a `Gpu` backend enum that owns either wgpu today or the
   RHI swapchain behind `SOR_RHI_PRESENT=1`; `Blit`, `UiPass` x4,
   `PerfOverlay`, `GraphPass`, `Debug`, `GpuTimer`, `viewer` ported to
   `rhi-*` primitives.
4. `sor_render::present` returns a backend-neutral picture handle
   (rhi image or wgpu texture) so tools and the app share one path.

### B. Resource layer the passes need

5. Both RHIs: image->image copy, buffer<->buffer copy, `write_texture` /
   `write_buffer` staging helpers, clear-only pass, mip upload.
6. Layout/state tracking across a frame (Vulkan `Use`, DX12 barriers), or
   a small tracker shared by the callers.
7. Full sampler descriptors (min/max LOD, mip mode, per-axis address).
8. Compute dispatch + timestamp queries (perf overlay, later RT).

### C. Port the wgpu-only systems (cheapest first)

9. `native_frame.rs` (clear/copy).
10. `native_post.rs` + the six `post_*` modules (fullscreen passes,
    depth sampling, constant blend, scratch images).
11. `ui_layer.rs` and the app's UI passes.
12. `upscale.rs` (FSR EASU, bicubic), then `taa.rs` (needs motion vectors
    from the rhi model/stage recorders).
13. `replay.rs`, `native_water.rs`.
14. Delete `sor-native/src/backend` (wgpu) once `sor-native-rhi` covers
    every item kind; add water/post/frame/movie recorders.

### D. Tools and tests

15. Replace `read_rgba` / `present()->wgpu::Texture` / `device.poll` in
    `scene-test`, `gs-replay`, `boot-shot`, `gfx-replay` with rhi readback
    (`copy_image_to_buffer` + `Buffer::read`, DX12 `unpad`).
16. `match_wgpu.rs` becomes a historical parity test and is replaced by
    rhi-only picture tests once wgpu is gone.

### E. Feature-gated last

17. DLSS on `rhi_vk::Context` + rhi images (feature `dlss`).
18. Ray tracing: `VK_KHR_acceleration_structure` + ray query on Vulkan,
    DXR on DX12 (SM6.5), compute + storage textures + texture arrays.
19. Drop `sor-rt-token`; remove wgpu from every manifest and lockfile.

## Rules that apply to every milestone

- The fence between the two APIs is the queue: `sor-native-rhi` must submit
  native work in the same frame order as the wgpu commands it replaces.
  `full_barrier` at hand-over is the current pattern.
- Picture parity is proven with `native-diff` / the scene suite before a
  switch is flipped; the RAM hash must stay identical.
- Keep a switch for each moved system (as `SOR_NATIVE_RHI` does) until the
  scene suite is clean on both Vulkan and D3D12.
- No new `unsafe` crate: everything stays in `rhi-vk`, `rhi-dx12`,
  `sor-native-rhi`, `sor-rt-token` and `sor-upscale`.

## First concrete step

Start with A1/A2 (swapchain + present) because every other milestone
depends on the app owning the device, then B5/B6 (copies and layout
tracking) because every pass needs them. Do not delete wgpu types from
`sor-native-rhi` before E19: they are the hand-over currency today.

## Current work (committed in `main`)

- `ae0fb56`: both swapchains (`rhi_vk::swapchain`, `rhi_dx12::swapchain`).
- `2f57eed` + `caf0c01`: `sor_native_rhi::vk::VkNative::new_native` — the
  native renderer builds on a `rhi-vk` context the app owns, with no wgpu
  device. `sor-native-rhi` checks clean.
- Copy helpers exist in both backends (`rhi_vk::cmd::copy_image` /
  `copy_buffer`, `rhi_dx12::cmd::copy_image` / `copy_buffer`); nothing is
  wired to them yet.
- Next: native target/texture types in `sor-render` (colour targets, depth,
  decoded GS textures) and the first native present pass.

The branch `rhi-native` (created in a temporary worktree) was merged into
`main` and the worktree was removed; `main` at `E:\shadow of rome recomp`
is the single working path.

