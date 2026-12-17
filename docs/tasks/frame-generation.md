# Task: DLSS 4.5 frame generation (and Reflex) through Streamline

Read `AGENTS.md` first. Its rules win.

## Goal

Opt-in F1 > Display toggle (default off) for DLSS multi frame generation via
NVIDIA Streamline 2.14.16, plus Reflex low latency. With it off, our own
in-between frames (`sor-render/src/replay.rs`, `app/reforged/src/inbetween.rs`)
must keep working unchanged.

## Facts (from Streamline's `ProgrammingGuideDLSS_G.md`)

- **DX12:** dynamic MFG (`DLSSGMode::eDynamic`, up to 6x) needs driver
  >= 595.41. VSync with frame gen is DX12 only. This is the main path.
- **Vulkan:** fixed 2x to 4x only, by loading Vulkan through
  `sl.interposer.dll`.
- Required tags each frame: depth, motion vectors, hudless colour, UI colour +
  alpha. `slSetConstants` once per frame. Reflex/PCL markers
  (simulation, render submit, present). Null tags in menus, movies and loading
  screens. Turn frame gen off before a resize.

## What the owner must do

Download the Streamline SDK 2.14.16 release zip from NVIDIA's GitHub
(NVIDIA-RTX/streamline, Releases; the DLLs are not in git) and unpack it into
`streamline-sdk\` in the project folder (git-ignored, like `dlss-sdk\`).

## Plan

1. New crate (e.g. `crates/sor-streamline`) with hand-written FFI for the
   `sl*` calls (no bindgen, no C build). It contains `unsafe`, so add it to the
   allowed list in `AGENTS.md`. Cargo feature `framegen`, off by default;
   `Build.bat` turns it on when `streamline-sdk\` exists (copy how `dlss` is
   done).
2. Swap chain: own swap chain in `rhi-dx12/src/swapchain.rs` (and
   `rhi-vk/src/swapchain.rs`) created from the Streamline-upgraded DXGI
   factory. This is shared with the wgpu-removal work (see
   `docs/tasks/remove-wgpu.md`, "Ownership").
3. Tags: depth and motion vectors exist only with AA on (`taa_motion`); make
   them always available when frame gen is on. Hudless colour = scene before
   the UI layer (`sor-render/src/ui_layer.rs`); UI = the UI layer with alpha.
4. Reflex markers around the sim tick, render submit and present; Reflex
   setting `off | on | boost` in F1 and `display.ini`.
5. Settings: `display.ini` `frame_generation = off|2x|3x|4x|dynamic`, F1 row.
   In-between frames are turned off while frame gen is on.

## Tests

- Off: scene suite pictures and RAM identical to before.
- On: RAM identical (frame gen is render-only). The owner tests in game; never
  open the game window yourself.
- Check the overlay FPS counts generated frames separately.

Notes from earlier work are in the project memory file `framegen.md`.
