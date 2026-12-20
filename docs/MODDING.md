# Modding Shadow of Rome: Reforged

Mods live in the `mods` folder next to the game (it is made on first run).
Each mod is one folder with a `mod.toml` inside. Nothing from the game is
bundled with a mod or with the engine: mods replace things by ID, and anything
taken from the game is extracted from your own disc on your own PC.

With no mods, or `enabled = false` in `mods/mods.ini`, the game runs exactly
as it does without the mod system: the disc, the game's file tables and the
call path are untouched.

## For players

| File | What it is |
| --- | --- |
| `mods/<mod>/` | A mod. Drop the folder in. |
| `mods/load-order.txt` | One mod per line, loaded top to bottom. When two mods change the same thing, the one lower down wins. Put `-` in front of a line to turn a mod off. New mods are added at the end on the next start. |
| `mods/mods.ini` | `enabled` (all mods on/off), `dump_textures`, `trace_hooks`, and each mod's own settings under `[mod-id]`. A mod's settings appear here with their defaults the first time it loads. |
| `mods/mods-log.txt` | Written at each start: what loaded, what each mod replaces, conflicts, errors. |

Mods that change gameplay (anything beyond looks and sound) are marked
`[changes gameplay]` in the log, as the engineering plan's gameplay-mod flag
asks. A broken mod is skipped with an error in the log; the game still starts.

## What a mod can do

### 1. Replace game files (models, stages, textures, text, sound, music, movies)

All of the game's data is in three archives on the disc, and the game finds
each file by its number in a table in the executable. That number is the
file's **asset ID**:

| Archive | Files | Holds |
| --- | --- | --- |
| `IMAGE0` | 622 | stages, characters, weapons, menus, text, sound banks (mostly `LINK` packs) |
| `IMAGE1` | 30 | movies (MPEG-2 `.pss`) |
| `IMAGE2` | 40 | music and voice streams |

Put a replacement at `mods/<mod>/files/IMAGE0/0123.bin` (anything after the
number is ignored, so `0123_title_menu.bin` works). It may be larger or
smaller than the original. The engine places it past the end of the disc and
points the game's table entry at it, so the game loads it exactly as it loads
the original. `mods-log.txt` and the game log say when the game loads it.

`sor-modtool` gets the originals out of your disc and works with the `LINK`
packs most `IMAGE0` files are:

```text
sor-modtool list    GAME.iso                  every file: asset ID, sectors, kind
sor-modtool extract GAME.iso OUT [ID ...]     files as OUT/IMAGE0/0123.bin (all if no IDs)
sor-modtool unlink  FILE.bin OUTDIR           split a LINK pack into its parts + link.txt
sor-modtool link    DIR FILE.bin              rebuild a LINK pack from that folder
sor-modtool find    TEXT                      game functions to hook (e.g. classTASK::manager)
sor-modtool new     MOD-ID [DIR]              start a mod folder
```

Build it with `cargo build --release -p sor-modtool`. `unlink` then `link`
gives back a byte-identical pack. Parts marked `CPK0` are compressed with the
game's own compressor; a part you replace can be stored uncompressed (the
loader checks for the `CPK0` mark), but that path is not yet tested in game.

### 2. Texture packs

Get the textures first, either way:

* **Export them (no playing needed):** Options (F1) > Game > Modding >
  Export textures and models, or `"Shadow of Rome.exe" --extract`. Every
  texture of the game is read straight from the game files into
  `extracted/textures/`, sorted into `ui/`, `levels/stageNN/areaNNN/`
  (`objects/` = that area's props, `_shared` = used by several areas),
  `enemies-and-npcs/`, `weapons-and-armour/` and `player/`, each named
  `<id>.png`. `index.csv` lists every use of every id (IMAGE0 file, original
  path such as `\Area\stage01\area016.ldt`, picture and palette);
  `fullscreen.csv` lists the full-screen pictures. Takes about a minute.
  Every model comes out too, as glTF 2.0 in `extracted/models/` (skinned
  characters in their bind pose, levels with their vertex lighting as
  `COLOR_0`), with the same id-named PNGs beside them; see "Model swaps"
  below. (`crates/sor-extract`; the ids were checked against the running
  game.)
* **Dump while playing:** set `dump_textures = true` in `mods/mods.ini` and
  play: every texture the game draws is written once to
  `mods/_dump/textures/<id>.png`. This also catches the few textures no
  file holds (the dialogue text the game draws into a texture).

The id is a hash of the texture as drawn (palette applied), so each palette
of a texture is its own file. Edit or upscale the ones you want and put them in
`mods/<mod>/textures/` (any sub-folders), keeping the id at the start of the
name: `1a2b3c4d5e6f7a8b.png` or `1a2b3c4d5e6f7a8b_gate.png`.

* Any size works: 2x or 4x the original adds detail.
* Alpha: the PS2 uses 0-128; PNGs use the usual 0-255. Both ways are converted.
* Material maps for the coming native renderer (PBR, parallax) go beside the
  colour file: `<name>_normal.png`, `_roughness`, `_metal`, `_ao`, `_height`.
  They are loaded now and handed to the renderer; the current (GS) renderer
  draws colour only.

Turn the dump off to play; writing PNGs costs time while it runs.

`Enhance.bat` (`--enhance textures`) upscales the dump if there is one, else
the exported textures (exporting them first when needed).

#### Texture ids are frozen

Every texture pack, model swap and look mod is named by texture id, so the
ids are a fixed contract: scheme **1** (`sor_gs::tex::content_hash`, a hash
of the texture's size and RGBA8 texels as drawn, palette applied). Game
updates keep it, and the test `texture_ids_are_frozen` fails if anyone
changes it. Should a new scheme ever be needed, it gets a new number
(`sor_gs::tex::TEXTURE_ID_VERSION`), and a mod says which one its names use
with `texture_ids = N` under `[mod]` in `mod.toml` (missing means 1). A mod
made for another scheme is skipped with a message in `mods-log.txt` instead
of silently showing nothing.

### 2b. Model swaps

Edit an exported model (`extracted/models/...`, see above) in Blender and
export it as glTF 2.0 (`.glb` or `.gltf`) into `mods/<mod>/models/` under the
folder and name the export gave it:
`mods/my-mod/models/enemies-and-npcs/ch05/ch05.glb` (just `ch05.glb` works
when that name is unique). At start the mod loader builds the game's own
file for it (`crates/sor-extract/src/import.rs` + `swap.rs`), puts it in
every `IMAGE0` file that holds that model and replaces those files like
`files/` does. Built files are cached in `mods/_cache/models/` (rebuilt when
a glTF, a file beside it or a replaced file changes). `mods-log.txt` lists
what was swapped, part by part, or why not.

* Same skeleton: keep the bones (`joint00`...) and their rest positions; the
  game's animations drive them. Weights are free; the game blends the two
  strongest joints per vertex (in 1/31 steps).
* Parts: objects/meshes `part00`, `part01`... map to the model's parts. A
  part missing from the file stays as it was; to hide one, scale it to
  nothing.
* Materials: each must use one of the model's own textures (material or
  image named by the texture id, as exported). New pictures: repaint an
  existing texture with a texture pack (any size).
* Free: vertices, triangles, UVs (repeats are fine), normals, more detail.
  Face shapes (morphs) are kept: each new vertex follows the nearest
  original one. Level geometry (`*_level`) keeps its baked light from
  `COLOR_0`.
* The new model reuses the old one's space in the file, so a model about
  the size of the original costs no extra memory; much bigger models take
  more of the area's memory.

Checked headless: a boot to the cell with the player model swapped for its
own unchanged export, and with an edited one.

### 2c. Import any character model (Agrippa, Octavianus, enemies, NPCs)

Any rigged human model (`.glb`, `.gltf` or `.vrm`: VRoid/VRM, Mixamo,
Unreal/Rigify/MakeHuman rigs, most Sketchfab characters) can be drawn as
Agrippa or Octavianus in every outfit, or as any humanoid enemy or NPC
(named by its folder in `extracted/models/enemies-and-npcs`, e.g. `ch05`).
In the game: F1 > Game > **Modding**, set **Import as** (Agrippa,
Octavianus or an enemy/NPC; the list comes from the game files), then
**Import character model** and pick the file (the picker starts in the
`import` folder beside the game; on Linux/Steam Deck, with no picker, the
newest model in that folder is used). The import runs in the background
(progress in the help line), is saved as a new mod folder
`mods\<file>-<character>` and is shown at once, no restart. Switch back or
between imports in F1 > Display > **Agrippa** / **Octavianus** /
**Character ch05** (one row per enemy or NPC that has an imported model);
Original stays the default. **Mod to pack** + **Pack a mod** zip any mod
folder (with INSTALL.txt) into `packed-mods\` beside the game to share it.

For developers the same import is `sor-extract --character game MODEL
agrippa|octavianus|ch05 mods/<id> [--name N] [--atlas 2048]` (or drag onto
Import character.bat), and `sor-extract --targets game` lists the enemies
and NPCs a model can replace.

* Bones are matched to the game's joints by the VRM bone list, else by name
  (hips, spine, chest, neck, head, shoulder, upper/lower arm, hand,
  thigh/calf/foot, left/right in any spelling), else by the skeleton's
  shape. Twist and other helper bones follow the limb they lie along;
  fingers, toes and hair follow their parent.
* The model is turned into the game's T-pose, scaled to the character's
  height and given the game's joints as weights (two per vertex), so the
  game's own animations drive it. Hits, reach and collisions come from the
  game's skeleton, so gameplay is exactly the same (tested: game memory
  identical with and without the model).
* Its textures are packed into one atlas (2048 by default), drawn only on
  the imported model's own meshes while it is picked (`[look] character =
  ...` in its `mod.toml`): another character that shares the original
  texture keeps its own look. Untextured attachments (pl04/pl05) stay as
  they are; an enemy's extra pieces (helmets, armour) are hidden.
* The new body goes into a torso part of the game model (always drawn); the
  model's other parts draw nothing. Enemies whose skeleton is not humanoid
  (animals, chariots) are refused.
* Renderer only (native renderer, Vulkan or D3D12): the game files are not
  changed. The model's own animations are not used.
* Respect the model's licence before sharing the mod folder.

### 3. Scripts: hooks on any game function

A script is a WebAssembly module (`.wasm`). It runs before and/or after any
game function you name, by its retail address or name, and can read and
change the function's arguments, its result and game memory. It can also
answer a call itself so the original does not run.

Scripts run in [wasmi](https://github.com/wasmi-labs/wasmi), a pure-Rust
interpreter, inside the game's own call order, with an instruction budget per
call (a stuck script is stopped, the game goes on). They have no file,
network or clock access, so a script cannot make the game non-deterministic:
the same input gives the same game, as replays and snapshots need.

```toml
[script]
wasm = "my_mod.wasm"

[[hook]]
function = "classTASK::manager"   # once per game tick; or addr = 0x12e230
after = "after_tick"              # exported functions; before = "..." too
```

Write scripts in Rust with the bindings in `mods-sdk/sor-mod-api` (see
`mods-sdk/README.md` and the sample mod), or in any language that builds
WebAssembly. The full import list is in `crates/sor-mod/src/script.rs`.

### 4. Memory patches (no script)

```toml
[[patch]]
addr = 0x123456     # a game address (see sor-modtool find, the decomp)
u8 = 1              # or u16 / u32 / i32 / f32 / bytes = "00 01 ff"
when = "boot"       # "boot" (once) or "tick" (before every game tick)
```

A mod with patches always counts as a gameplay mod.

## mod.toml reference

```toml
[mod]
id = "my-mod"            # defaults to the folder name
name = "My Mod"
version = "1.0.0"
author = "me"
description = "..."
gameplay = false          # true if it changes gameplay
api = 1                   # mod API version it needs
texture_ids = 1           # texture id scheme the file names use (default 1)

[script]                  # optional
wasm = "my_mod.wasm"
fuel = 50000000           # optional instruction budget per call

[[hook]]                  # any number
function = "Class::method"   # or the mangled name, or addr = 0x...
before = "export_name"
after = "export_name"

[[patch]]                 # any number
addr = 0x123456
u32 = 0

[files]                   # optional, besides files/IMAGE0/0123.bin
"IMAGE0/123" = "data/thing.bin"

[config]                  # settings players change in mods.ini
some_setting = true
```

Unknown keys are errors (so a typo does not silently do nothing).

## Difficulty levels

The PC difficulty levels (Story, Nightmare, Insane, Shadow of Rome, Custom; see
`crates/sor-machine/src/difficulty.rs`) are built from the same call hooks
a mod uses, installed before any mod, so a mod hooking the same functions
runs after them and has the last word. The game's own byte at `0x4be304`
always holds one of its four levels (0 Normal, 1 Hard, 2 Extreme, 3 Easy).
A PC level is a 32-byte block at `0x552b10` (the end of
`classSAVEDATA::reserve`, saved with the game):

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 4 | `PCDF` |
| 4 | 1 | version (1) |
| 5 | 1 | level: 1 Story, 2 Easy, 3 Normal, 4 Hard, 5 Extreme, 6 Nightmare, 7 Insane, 8 Custom, 9 Shadow of Rome |
| 6 | 1 | base (the game's level id) |
| 7 | 1 | level the enemy AI scripts see |
| 8 | 2 x 6 | percentages: damage taken, damage dealt, enemy health, crowd gain, weapon durability, food healing |
| 20 | 2 | enemy numbers, percent (100..400; 0 in older saves = 100) |

No block (or a base that no longer matches `0x4be304`) means an original
level. A script can read the block to scale its own effects, or write it
(keeping the base equal to the game's byte) to change the tuning.

## More enemies

`crates/sor-machine/src/enemies.rs` adds copies of the enemies the game
places (start-of-room sets and reinforcements; bosses and story
characters are never copied). The difficulty levels drive it from the
block's enemy numbers. Other modes (co-op and the like) install it with
their own `ScaleSource`, or set the `Override` handle
(`difficulty::Shared::enemy_override` when the difficulty hooks are in)
to force a `Scale` while they run. Headless: `sor-boot --enemies 200
--enemy-log 150`, or `--difficulty-hooks --set-level "Shadow of Rome"`.

## For engine code

Rust code in the engine uses the same seam as scripts:
`sor_machine::hooks` (`Hooks`, `CallHook`, `Call`, `HookCx`), installed on
`Machine::hooks`. The native renderer's item builders are meant to move onto
it. Texture packs reach any renderer through `sor_gs::tex::TextureReplacer`.
See `docs/adr/0008-modding.md`.

## Not done yet

* Converting WAV or PNG straight into the game's own sound and texture file
  formats (today: replace whole files in the game's format, or use texture
  packs).
* The plan's gameplay tunables registry (named values that ported functions
  read instead of constants): it grows as functions are ported. Scripts and
  patches cover the same ground meanwhile.
* glTF model import, which needs the native renderer's mesh path.
* Calling game functions from scripts (Rust hooks in the engine can).
