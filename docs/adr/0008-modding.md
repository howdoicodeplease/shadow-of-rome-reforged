# ADR 0008: Modding API

Status: accepted, 2026-12-12.

## Context

The engineering plan's Modding section asks for modding to be designed in
from the start: asset and model replacement by stable asset ID through an
overlay, scripting hooks at named points that stay deterministic, a
gameplay-mod flag, and texture packs with PBR maps. With no mods the game must
be identical to the original.

## Decision

1. **One call seam.** `sor_machine::hooks`: a `Hooks` table on `Machine`
   (`None` = no hooks, one `Option` check per call). `Guest::call` tests a
   bitmap for the address; a hooked call runs each `CallHook`'s `before`
   (which may change arguments or answer the call), the call, then `after`
   (which may change the result). Hooks run in install order, on the guest
   thread, in the game's call order. Mods and engine features (the native
   renderer's item builders) share it.
2. **Asset IDs are the game's own file numbers.** All data is in
   `IMAGE0/1/2.IMG`, found through `CMS_FILE_ENTRY` tables in the executable
   (0x45b1a0, 0x45c510, 0x45c600; 622/30/40 entries, checked against the
   archive sizes at start). A replacement file is placed after the last
   sector of the disc (`OverlayDisc`) and its table entry is rewritten, so
   the game's own loader reads it. Sizes may change.
3. **Texture packs by content id.** `sor_gs::tex::TextureReplacer` looks up a
   decoded texture's content hash; the GS renderer draws the replacement
   through its upscaled-source path. The native renderer's texture cache
   uses the same trait, and `Replacement::maps` carries `_normal`,
   `_roughness`, `_metal`, `_ao`, `_height` maps for it. A texture dump
   writes the ids. The plan's per-level asset-ID texture layout comes with
   the asset extraction; packs keyed by content id stay valid alongside it.
4. **Scripts are WebAssembly in wasmi** (pure Rust, so ADR 0001 holds), fuel
   limited, with no clock, file or network imports, so they are
   deterministic. Memory access moves the machine into the script store for
   the call (`HookCx::with_machine`), so no `unsafe` is needed.
5. **Players control it with plain files**: `mods/load-order.txt` (later
   wins), `mods/mods.ini` (master switch, dump, per-mod settings),
   `mods/mods-log.txt` (report). Errors skip the mod, never the game.
6. **Gameplay flag**: a mod declares `gameplay = true`; any memory patch
   implies it. Active gameplay mods are listed in the log, for replays,
   snapshots and co-op to record.

## Consequences

* Oracle tests and port-check are unaffected: they never install hooks.
* Calls made from inside a hook run unhooked (the table is out while a hook
  runs).
* Scripts cannot call game functions yet (the machine is moved out of the
  guest thread while they run); engine Rust hooks can, through
  `HookCx::guest`.
* The tunables registry is still to come with the porting work.
