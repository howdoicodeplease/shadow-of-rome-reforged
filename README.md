# Shadow of Rome: Reforged

A PC recompilation of *Shadow of Rome* (PS2, 2005), written in Rust. The
original game logic is ported function by function from the decompiled PAL
release (`SLES_529.50`) and checked against the original code. Around it sits
a new PC engine: renderer, input, audio, saves and settings.

**No game content is included.** You need your own disc image of the game.

> **Work in progress.** This README is a draft and will be finished once the
> game is in a releasable state. Screenshots are from development builds.

![The launcher](docs/images/launcher.png)

## Contents

- [Getting started](#getting-started)
- [What's new](#whats-new)
- [Before and after](#before-and-after)
- [Mods](#mods)
- [Modding API](#modding-api)
- [Building from source](#building-from-source)
- [Legal](#legal)

## Getting started

**You need:** Windows 10/11 64-bit, a
GPU with Vulkan 1.3 or DirectX 12, and a disc image (`.iso`) of the PAL
release **SLES-52950** made from your own disc. About 5 GB free.

1. Unzip the game folder anywhere and keep its files together.
2. Run **`Shadow of Rome.exe`**. The launcher opens.
3. Click **Install from disc image...** and pick your `.iso`. It is checked
   against the retail disc and copied into `game\`. After that the `.iso` is
   no longer needed.
4. Choose your settings and press **Play**.

Everything not in the launcher is in the game: press **F1**.

| Key | Does |
| --- | --- |
| F1 | Settings menu (every PC feature has an on/off switch here) |
| F5 / F6 | Save / load anywhere |
| F7 | Performance overlay |
| F9 | Widescreen on/off |
| F11 | Fullscreen / windowed |
| ` (backquote) | Save a bug report |

If the game crashes, `crash-log.txt` in the game folder says why.

## What's new

Every addition can be switched off in F1, so the game can still be played
exactly as the original.

**Graphics**
- Native PC renderer on Vulkan or DirectX 12, at any resolution.
- Widescreen and ultrawide (16:9 to 32:9) with HUD placement, FOV and 16:9
  title and menu screens.
- High frame rates (cap up to 1000 fps) with in-between frames; the game
  logic still runs at its original 60 Hz.
- Anti-aliasing and upscaling: TAA, NVIDIA DLSS, AMD
  FSR, Intel XeSS.
- Optional ray tracing and path tracing, PBR materials, reflections, ambient
  occlusion, dynamic fire and torch lights, tone mapping and HDR.
- Native shadows, water, blood, particles and every screen effect, each with
  its own switch.
- Extras: cloth physics, 3D crowd, footprints, dust, wet surfaces, parallax
  floors, draw-distance option, persistent bodies, crisp HD text.
- Optional AI-enhanced textures, HD movies and 16:9 menu art, generated on
  your own PC from your own copy.

**Gameplay and comfort**
- Save anywhere, save backups, PCSX2 save import.
- Difficulty levels (Story, Nightmare, Insane, Shadow of Rome, Custom).
- Optional parry, mini map with guard vision cones, travel map, skip
  Octavianus missions, co-op mode.
- Fast loading and fast transitions.

**Controls, audio, accessibility**
- Controller presets, dead zones, DualSense and Xbox haptics, gyro, pressure
  buttons, keyboard prompts.
- Audio device choice and volume mix, DualSense speaker crowd.
- Subtitle size and background, colour-blind filters.
- VR through OpenXR (experimental).

## Before and after

**Dynamic lights**: the camp fire lights the scene (off / on).

![Dynamic lights off and on](docs/images/lights-before-after.png)

**Crisp text**: menu text redrawn at full resolution instead of the PS2's
low-resolution picture (4K).

![Menu text before and after](docs/images/text-before-after.png)

**Sharper picture at 4K** (actual pixels, before / after).

![4K before and after](docs/images/4k-before-after.png)

**Ultrawide**: 21:9 gameplay with the HUD moved to the screen edges.

![21:9 gameplay](docs/images/ultrawide-21x9.png)

**Remade characters** (work in progress): Blender remakes of the original
models, used through the mods folder.

![Remade characters](docs/images/remade-characters.png)

## Mods

Mods live in the `mods\` folder next to the game, one folder per mod.

| File | What it is |
| --- | --- |
| `mods\<mod>\` | A mod. Drop the folder in. |
| `mods\load-order.txt` | One mod per line, loaded top to bottom; the lower one wins a conflict. Put `-` in front of a line to turn a mod off. |
| `mods\mods.ini` | All mods on/off, plus each mod's own settings. |
| `mods\mods-log.txt` | What loaded, what each mod replaces, conflicts and errors. |

Mods that change gameplay are marked `[changes gameplay]` in the log. A broken
mod is skipped and the game still starts. With mods turned off the game runs
exactly as without the mod system.

Mods that come with the project (made on your PC, never shipped with game
data): `enhanced-textures`, `remastered-textures`, `pbr-materials`,
`widescreen-pictures`, `hd-auto`, `blender-remakes`, and the sample
`gladiators-blessing`.

## Modding API

Full guide: [docs/MODDING.md](docs/MODDING.md). A mod is a folder with a
`mod.toml`, and can do any of these:

| Kind | How |
| --- | --- |
| Replace game files | Put the file at `files/IMAGE0/0123.bin`. Files are found by the game's own file number (asset ID): IMAGE0 = stages, characters, menus, text, sound; IMAGE1 = movies; IMAGE2 = music and voice. |
| Texture packs | PNG replacements matched by texture content, with optional `_normal`, `_roughness`, `_metal`, `_ao`, `_height` maps. |
| Model swaps | Edit an exported glTF in Blender and drop it in `models/`. |
| Scripts | WebAssembly hooks before or after any game function, by name or address. They can read and change arguments, results and game memory. Sandboxed: no file, network or clock access, and a per-call instruction budget. |
| Memory patches | Set a value at a game address once at boot or every tick, no script needed. |

```toml
[mod]
name = "My Mod"
version = "1.0.0"
gameplay = false

[script]
wasm = "my_mod.wasm"

[[hook]]
function = "classTASK::manager"   # runs once per game tick
after = "after_tick"
```

Tools for mod authors:
- **Export textures and models** (launcher extra): every texture as PNG and
  every model as glTF, into `extracted\`.
- **`sor-modtool`**: list and extract game files by asset ID, unpack and
  rebuild packs, find functions to hook, start a new mod.
- **`mods-sdk/`**: Rust bindings for scripts (`sor-mod-api`) and a sample
  mod. `Pack mod.bat` packs a mod for sharing.

## Building from source

Needs Rust (MSVC toolchain) and the Visual Studio C++ build tools. Run
**`Build.bat`**: it builds `Shadow of Rome.exe` and
`Shadow of Rome (debug).exe` (debug tools on F2, full backtraces). Details:
[docs/BUILDING.md](docs/BUILDING.md).

Contributors and AI agents: read [AGENTS.md](AGENTS.md) first (rules,
workspace map, how to test, how to prove the game logic is still bit-exact,
TODO list).

## Legal

Code: MIT or Apache-2.0, your choice ([LICENSE-MIT](LICENSE-MIT),
[LICENSE-APACHE](LICENSE-APACHE)). Third-party notices:
[docs/release/THIRD-PARTY-NOTICES.md](docs/release/THIRD-PARTY-NOTICES.md).

Shadow of Rome is © CAPCOM. This project is not affiliated with or endorsed by
Capcom or Sony, and contains no game data.
