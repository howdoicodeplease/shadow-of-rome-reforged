# ADR 0006: `sor-platform` is the HLE layer behind the Sony entry points

Status: accepted, 2026-12-11 (approved by the project owner; save kinds added the same day)

## Context

`ee-oracle` guards 93 routines outside the game's function map: the Sony
libraries (kernel, libgraph, libdma, libcdvd, libmc, libpad, SIF, libmpeg),
newlib's `printf`/`sprintf`, and the game's own hand-written
`classWATER_SURFACE::move`. 317 game functions reach one of them. Ported
game code calls them like any other function, through
`Guest::call(addr, ..)`, and writes a few hardware registers directly
(`classSYSTEM::draw_to_disp` starts GIF DMA at `0x1000a000`).

## Decision

1. **One entry per retail address.** `sor_platform::platform::ENTRIES`
   lists all 92 Sony entries (the 93 guarded minus the game's own asm);
   `tests/boundary_coverage.rs` fails if the oracle guards a routine the
   platform does not answer. `Platform::call(mem, addr, args)` answers a
   call, `Platform::hw_read`/`hw_write` answer register accesses.
2. **Three ways to answer** (`platform::How`):
   - *Ported* — Sony EE code that only builds memory (libgraph environment
     builders, libdma channel setup, VIF0 reset) is ported from the retail
     instructions and verified on ee-oracle (`tests/oracle_libgraph.rs`:
     ~16,000 cases, return value, every RAM byte, ordered hardware writes,
     DMA packets and kernel calls). Waits on time are replaced (below).
   - *HLE* — services whose other half lived in the kernel, the IOP or the
     drive (threads, semaphores, alarms, SIF RPC/DMA, CD, cards, pads,
     `printf`) are Rust models that return what the game expects.
   - *Stub* — libmpeg (movies) answers "no picture" until a pure-Rust
     MPEG-2/IPU decoder exists.
3. **Output becomes data.** DMA transfers run to completion when started
   and are captured as `hw::DmaPacket`s (GIF/VIF1 → future draw intents);
   SIF RPC calls, SIF DMA and module loads become `sif::IopCommand`s
   (→ audio layer, which answers RPCs through `sif::IopServices`); pad
   actuator writes become rumble events; card writes mark the card dirty
   for the host to persist; `printf` goes to a log.
4. **State lives where the original kept it.** Library statics in guest
   RAM (libgraph's block at 0x41f590, SIF client structs) stay in guest
   RAM. Kernel, hardware-register, IOP, drive, card and pad state is in
   `Platform` and implements `snapshot::Snapshot`.
5. **Deterministic time.** No host clock or host threads. Time moves only
   at `Platform::vblank()`, once per sim tick: 263/262 HSync lines per
   field (NTSC), alarms in HSync units, VSync INTC handlers queued, VBlank
   waiters woken. Drive and card commands complete when issued.
6. **Guest threads.** The EE kernel model (`kernel.rs`) decides which
   guest thread runs (strict priority, FIFO within a priority, preemption
   deferred while in an interrupt handler); the runtime owns the execution
   contexts and switches when `Kernel::running()` changes, and makes the
   interrupt-context calls `Kernel::take_handler()` returns.

## Snapshot plan

A save state = guest RAM (32 MB + scratchpad) + `Platform::save_state` +
the sim's own state. Everything in `Platform` round-trips bit-exactly
(tests in every module). The open problem is guest *threads*: the game runs
its tasks (`classTASK`, 0x12e230) as EE threads whose bodies are infinite
loops that block in `classTASK::sleep` (SignalSema + SleepThread), the
sound and streaming threads block in `WaitSema`/`sceSifRpcLoop`, and a host
call stack cannot be serialised. Plan:

1. Snapshots are taken only between ticks, when every guest thread is
   blocked in the kernel (`Kernel::idle()`), never mid-tick.
2. For each thread entry the game creates, list every place it can block
   (call sites of `classTASK::sleep`, `SleepThread`, `WaitSema`,
   `sceGsSyncV`, `sceSifRpcLoop`, reachable from the entry) with the
   oracle's call graph. A block site in the thread's outermost loop, with
   no live locals across it, can be resumed by re-entering the loop: the
   runtime re-creates the thread's context at that point on load.
3. Block sites nested deeper (e.g. `classGAME_TASK::movie_play_wait`, the
   `while (bgm_fade_ck_all) sleep` loop in `task_exit`) are converted, in
   the port only, into explicit resumable state machines: the original's
   live locals become a small per-thread record saved with the platform.
   The oracle still checks every store and call of those functions.
4. Until step 2 is done, the runtime refuses to snapshot while any thread
   is blocked at an unlisted site, instead of saving something it cannot
   restore.

## Save kinds

The project owner asked for several kinds of save next to the game's own, as modern
games have. There are two separate mechanisms, and they never overwrite
each other:

1. **The game's own saves** (unchanged). The game saves to its memory card
   through libmc, which `sor-platform::mc` answers. Each card is kept as a
   file in the player's save folder and written when
   `MemoryCards::take_dirty` reports it changed. These saves behave
   exactly as on a console, with the same slots, the same checks and the
   same "do not remove the card" timing within one frame.
2. **Engine save states** (new). A save state is a snapshot as in the
   snapshot plan above. The engine offers these kinds:
   - *Quick save*: one slot per profile, on a hotkey.
   - *Manual saves*: named slots, from the PC pause menu.
   - *Auto-saves*: a rolling set (default 3, configurable). One is taken
     on a play-time timer (default every 10 minutes, configurable) and one
     at checkpoints read from sim state (a stage or area change, and just
     after the game's own card save finishes). Auto-saves never replace
     manual or quick saves.
   - *Suspend*: one is written on exit and offered as "continue" on the
     next start.

Rules for save states:

- Loading an engine save state never rolls back the memory cards.
  `Platform::load_state_keep_cards` restores everything except the cards'
  contents. A save state is only taken while `Platform::cards_idle()` is
  true: no card file is open and no card command waits for `sceMcSync`.
  The load refuses a state that was taken while a card was busy, and in
  that case the platform is left untouched. (Tested in `platform.rs`.)
  `Platform::load_state` (a full restore, cards included) remains for
  tests and debugging.
- A request (hotkey, menu, timer or checkpoint) is deferred to the next
  tick boundary where the kernel is idle and the cards are idle. Under the
  plan's step 4, it is also deferred while a thread is blocked at an
  unlisted site. A deferred auto-save is dropped after a few seconds and
  retried at the next trigger. A deferred manual save tells the player
  "saving..." until it is written.
- Each save state carries a header with the engine version, a hash of the
  player's executable, the kind, the time, the play time and a small
  thumbnail taken from the last presented frame. A state from a different
  engine version or a different disc is refused with a clear message, not
  loaded. Snapshots are not a stable format across engine versions.
- Save states and card files live only in the player's own save folder.
  They contain game RAM, which is game-derived data, so they are never
  committed or shipped (rule 6).
- Saving never feeds back into the sim. The runtime drives it from
  outside `sor-sim` (rule 5), and loading replaces the whole state between
  ticks, the same as a console reset would.

Open item: the checkpoint triggers need the sim globals that mark a stage
change and a finished card save. They will be picked from the ported code
when the runtime's save menu is built.

## No assembly

`sor-platform` is plain Rust under `unsafe_code = "forbid"`, which also
rules out `asm!` and `global_asm!`. The crate has no build script and no
`.s` files. The game's hand-written assembly routines are ported as Rust
(`ports/system/hand_b_*`, and the hand-assembly thread's `handasm`), and
are checked against the original instruction sequence by port-check.

## Consequences

- `sor-sim` still depends only on `sor-ps2` and `sor-types`; the runtime
  glues `Guest` to `GuestMem` and routes platform addresses.
- Fidelity limits, stated plainly: CD reads and card commands finish
  earlier than on hardware (at most one frame); the IOP sound driver's RPC
  replies are not modelled yet (`NoIop` leaves receive buffers as they
  were); movies do not play; the memory card date is fixed; thread ids and
  semaphore ids follow the kernel's allocation order but were not checked
  against hardware.
- `sprintf` is checked against the original on ee-oracle (532 cases,
  `tests/oracle_printf.rs`), including a newlib quirk in `%.0f`.
