# Task: remove wgpu (fully native Vulkan + DX12 renderer)

Read `AGENTS.md` first. Its rules win.

## Goal

No `wgpu` anywhere. Every frame is drawn, presented and timed through our own
backends: `crates/rhi-vk` (Vulkan) and `crates/rhi-dx12` (Direct3D 12), via
`crates/sor-native-rhi`. Keep the picture and the game RAM identical.

## Where wgpu is still used (Dec 2026)

| Use | Where | Replace with |
| --- | --- | --- |
| Window swap chain and present | `app/reforged/src/game.rs` (wgpu surface), `sor-render` present pass (`present.wgsl`) | `rhi-vk/src/swapchain.rs`, `rhi-dx12/src/swapchain.rs` (owned by the frame generation work, see below) |
| Shared device and hand-over passes | `rhi-vk` opens its device through wgpu (`shared::open_shared`); RHI results are copied into wgpu textures | `rhi-vk` creates its own instance/device (optional custom loader entry for Streamline's `sl.interposer.dll`); DX12 keeps device + direct queue in `rhi_dx12::Context` and exposes the factory |
| The rest of `sor-render` | GS-path draws, post effects, UI layer, TAA, replays, `native_*.rs` | Port each pass to the RHI; WGSL shaders already exist, compile them to SPIR-V/DXIL (naga in pure Rust, DXC for DX12 as now) |
| Ray tracing | `sor-native/src/rt/*` uses wgpu ray queries; `sor-rt-token` is the wgpu opt-in | Ray queries / acceleration structures in `rhi-vk` (VK_KHR_ray_query) and `rhi-dx12` (DXR 1.1). Then delete `sor-rt-token` |
| TAA/DLSS model path | With AA on, Models/Stage go through the wgpu backend because only it writes motion vectors | Motion vector attachment in the RHI pipelines |
| RHI fallbacks | Items where `supports()` is false fall back to wgpu | Implement each missing feature, then remove the fallback |
| Headless device | `scene-test`, `gfx-replay`, tests create a wgpu device | Headless `rhi` context (no surface) |

## Ownership with frame generation

The frame generation work owns `rhi-dx12/src/swapchain.rs` and
`rhi-vk/src/swapchain.rs` (no wgpu types: rhi Context + raw window handle;
`new / acquire / present / resize`), plus Streamline and Reflex inside them.
The wgpu-removal work owns everything that renders into the back buffer and
the `app/reforged` present path. The back buffer must be usable as an rhi
image (render target + copy destination).

## Milestones

1. Own device in `rhi-vk` and `rhi-dx12` (no `open_shared`). Tests:
   `cargo test -p sor-native-rhi` (match tests vs wgpu pictures, 0 px).
2. Swap chain + present through the RHI; `display.ini` vsync/fps cap still
   work (`app/reforged/src/pacer.rs`).
3. Port `sor-render` passes one at a time behind a switch, each checked with
   `"Run scene tests.bat"` (pictures within limits, RAM identical).
4. Motion vectors in the RHI; TAA and DLSS on the RHI path.
5. Ray tracing on the RHI; drop `sor-rt-token`.
6. Headless RHI device for tools; remove `wgpu` from every `Cargo.toml`
   (`cargo tree -i wgpu` must be empty).

## Pitfalls

- `unsafe` is only allowed in `rhi-vk`, `rhi-dx12`, `sor-native-rhi`,
  `sor-upscale` (and `sor-rt-token` until it is deleted). Every unsafe block
  says why it is sound.
- DX12 needs `SOR_DX12=1` and DXC from the Windows SDK (see project notes
  `rhi-dx12`); FXC has no ray queries.
- `execute()` is not idempotent (framebuffer copies, afterimage): in-between
  frames must restore state, not re-run blindly.
- Never open the game window on the owner's PC; test headless.
