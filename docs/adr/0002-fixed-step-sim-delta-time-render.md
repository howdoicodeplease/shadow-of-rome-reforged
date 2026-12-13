# ADR 0002: Fixed 60 Hz simulation, delta-time rendering

Status: accepted, 2026-12-10

## Context

The decomp shows the game updating once per field. `main_loop` (0x1e9eb0)
waits on the VSync counter bumped by `vsync_callback` (0x1e8f50), with no
delta time. Game logic assumes 60 updates a second. PAL 50 Hz mode
(`DAT_00551402` = 2) adds case-by-case timing patches. The movie/streaming
thread is woken on every VBlank.

The PC version must run far above 60 fps (240 Hz and beyond) without
changing attack timings.

## Decision

- Rendering runs on real delta time with no cap.
- The sim is advanced by an accumulator (`sor-runtime::FixedStep`) in
  whole original ticks at exactly 60 Hz. The renderer interpolates between
  the last two sim states using `alpha`.
- Delta time is never passed into game logic. Attack windows, hit-stun, jump
  arcs and AI timers stay counted in frames.
- The video-mode flag is fixed at 1 (60 Hz mode). The 50 Hz patches stay
  inactive.
- `sor-platform::VBlank` is signalled once per sim tick, so the movie thread
  keeps its original 60 Hz cadence.
- Catch-up after a hitch is capped at 4 ticks per frame, and dropped time is
  reported. The original slowed down instead of catching up, so the cap keeps
  behaviour close to that and avoids burst ticks.

## Rejected

A variable-delta-time sim: it would require rewriting frame-counted logic
across the codebase and would change results (rounding, collision
tunnelling, combo windows). That breaks the fidelity principle and the replay
tests.
