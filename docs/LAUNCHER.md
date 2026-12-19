# Launcher and game data

`reforged.exe` ships with no game data. Started on its own (double-click), it
is the launcher:

1. If the `game` folder beside it holds installed data, it plays from that.
   (While the exe is in Cargo's `target\release`, "beside it" means the folder
   holding `target`, as for saves.)
2. Otherwise it asks for your disc image (or takes one dropped onto the exe),
   checks it, extracts it into `game`, offers to delete the image, and plays.

The check is proof of ownership and version: SYSTEM.CNF must boot
SLES_529.50, and the SHA-1 of the executable (checked before copying) and of
IMAGE0/1/2.IMG (checked while copying) must match the PAL retail disc
(SLES-52950). Any dump with those files works; the exact reference dump
(SHA-1 fd9e175b…, 4,693,753,856 bytes) is reported as such. Nothing is
written to `game` unless every check passes: the copy goes to `game.partial`
and is renamed at the end.

## Layout of `game`

| Path | Holds |
| --- | --- |
| `manifest.txt` | where each file sat on the disc (`file LSN BYTES PATH`, `sys LSN COUNT OFFSET`) and the image's SHA-1 |
| `IMAGE0/0000.bin` … `0621.bin` | the game's files: stages, characters, menus, text, sound banks (LINK packs) |
| `IMAGE1/0000.pss` … `0029.pss` | the movies (MPEG-2 program streams; VLC plays them) |
| `IMAGE2/0000.pss` … `0039.pss` | music and voice streams |
| `disc/` | SLES_529.50, SYSTEM.CNF, MODULES/*.IRX, DUMMY.BIN, and `system.bin` (volume descriptors and directories) |

Asset files use the same IDs and names as mods (`files/IMAGE0/0123.bin`).
`sor_install::ExtractedDisc` serves the game the disc's exact sectors from
these files, so nothing else in the engine changes; mods overlay it as they
did the ISO.

## Commands

- `reforged` / `reforged GAME.iso`: launcher.
- `reforged --install GAME.iso`: install only.
- `reforged --verify-data`: rebuild the whole disc from `game` and compare its
  SHA-1 with the image it came from (about 15 s on an SSD).
- `reforged --play GAME.iso|game`: play from an image or a data folder (used by
  `Play Shadow of Rome.bat`, which prefers `game` when it is installed).
- `reforged --timing-demo`: the old headless timing run (was the no-argument
  default).

## Optional: enhance (Enhance.bat)

`Enhance.bat` (or `reforged --enhance movies|textures|all [--fast]
[--only IMAGE1/0005]`) runs the optional AI upscaling on this PC's GPU
(Vulkan). The first run downloads Real-ESRGAN ncnn-vulkan v0.2.5.0 (checked
by SHA-256) and an FFmpeg build into `enhance-tools/`. Nothing is uploaded.
Both steps resume where they stopped.

- **Movies** (`sor_enhance::movies`): all 70 movies (IMAGE1 and IMAGE2) are
  512x320 MPEG-2, each picture two 512x160 fields stacked. Every field is
  upscaled 4x (realesrgan-x4plus, or realesr-animevideov3 with `--fast`),
  scaled to 1536x960 and encoded as MPEG-2 into
  `game/movies-hd/IMAGEn/NNNN.m2v`: one HD frame per field, frame =
  2 x picture + half (0 top, 1 bottom). `index.txt` lists each movie with
  its exact picture and frame counts. `sor_platform::hdmovie::HdPack` and
  `HdMovie` read the pack and decode ahead (one closed GOP per thread, 2-4
  threads). The game's movie is known by its first 4 KB of video
  (`sor_platform::mpeg::movie_ids`, from `game/IMAGEn/*.pss`); the native
  renderer (`sor-render/src/native_movie.rs`) draws the HD frame for the
  field the game shows (`2 x picture + half`) when `movies = hd` in
  display.ini / F1 Display > Movies (the default). `original` plays the
  game's own movies, `ps2` the PS2 way (IPU macroblocks through game
  memory and a GS upload). In `hd` and `original` the decoder's YCbCr
  planes go straight to the GPU and a shader converts them. Work in progress goes to
  `game/movies-hd/.work` in 600-field chunks.
- **Textures** (`sor_enhance::textures`): every PNG in the texture dump
  (`mods/_dump/textures`, made while playing with `dump_textures = true`)
  is upscaled 4x, then `sor_native::pbr::derive_maps` makes `_height`,
  `_normal`, `_roughness` and `_ao` maps. The result is the texture pack mod
  `mods/enhanced-textures`, which you can turn on or off in
  `mods/load-order.txt`. Textures under 8 px a side are skipped. Run it again
  after playing more with the dump on, and only the new textures are done.

## One exe: renderer, graphics API and debug tools

There is one game exe (`target\release\reforged.exe`) and one launcher,
`Play Shadow of Rome.bat`. What draws the game is a setting, read at start:

| Setting (F1 > Game Options > Renderer) | `display.ini` key | Command line | Environment (older) |
|---|---|---|---|
| Renderer: Native / PS2 path | `renderer = native\|ps2` | `--native`, `--ps2`, `--renderer X` | `SOR_NATIVE` |
| (native systems, ini only) | `native_systems = all\|LIST` | `--native-systems LIST` | `SOR_NATIVE=LIST` |
| Graphics API: Automatic / Vulkan / DirectX 12 | `graphics_api = auto\|vulkan\|dx12` | `--api X`, `--vulkan`, `--dx12` | `SOR_VK=1`, `SOR_DX12=1` |
| Debug tools | `debug_tools = on\|off` | `--debug`, `--no-debug` | `SOR_DEBUG=1` (also `debug.ini` `enabled`) |
| Renderer timing lines in the log | `render_stats = auto\|on\|off` | `--render-stats` | `SOR_RENDER_STATS` |

The command line wins over the environment, which wins over `display.ini`
(so scene-test and older scripts that set `SOR_*` keep working). The settled
choice is written back into the `SOR_*` variables at the top of `main`,
before any thread starts (`app/reforged/src/startup.rs`), and printed to the
log as `reforged: renderer ..., graphics api ..., debug tools ...`. The
renderer crates still read `SOR_*`; nothing in them changed. Changes in the
menu apply from the next start. `render_stats = auto` is on with the native
renderer. `native_systems = all` is every system the native renderer has
(`startup::NATIVE_ALL`).

The debug build, for crashes: `Play Shadow of Rome (debug build).bat` builds
`cargo build --profile debugging -p reforged` into
`target\debugging\reforged.exe` (release speed, full symbols, debug
assertions on, overflow checks off) and runs it with `--debug` and
`RUST_BACKTRACE=full`; log `play-debug-log.txt`. It sits in `target\<x>\`, so
it finds the same game folder, settings and saves.

The old launchers (debug, native renderer, native + Vulkan, native + DX12)
were replaced by these two; copies are in `_to_delete\old-launchers`.

Since Dec 13: `Build.bat` builds both and copies them into the project
folder as `Shadow of Rome.exe` and `Shadow of Rome (debug).exe`, launched
directly (the debug exe turns debug tools and full backtraces on by itself).
Both append crashes to `crash-log.txt`. See docs/BUILDING.md.

## The launcher window (Dec 13)

`Shadow of Rome.exe` with no arguments opens the launcher window
(`app/reforged/src/launcher_ui.rs`): the main `display.ini` settings (click
cycles, right-click goes back; written at once, other lines and comments
kept), install from disc image / check game files, the optional extras
(enhanced textures, upscale movies, 16:9 menu art, export) and Play. It is
drawn with the menus' software canvas through `softbuffer` (no GPU needed).
Each job runs as the same exe with its flag (`--install ISO`,
`--verify-data`, `--enhance textures|movies`, `--wide-art`, `--extract all`)
in its own console window that waits for a key at the end; Play starts
`--play game` as a new process and closes the launcher (winit allows one
event loop per process). `launcher.ini` `show = off` skips it when the game
is installed; `--launcher` shows it anyway. A disc image dropped onto the
exe still installs and plays straight away.

`--wide-art` exports the textures if needed, then runs
`tools\wide-art\generate.bat` (Python venv + PyTorch + SDXL inpainting in
`wide-art-tools\`) into `mods\widescreen-pictures\wide-art`.

## Not done yet

Textures and models stay inside the LINK packs in the game's own formats.
Textures can only be enhanced once the dump has seen them in play; no
offline extractor for the packs' texture data exists yet.
