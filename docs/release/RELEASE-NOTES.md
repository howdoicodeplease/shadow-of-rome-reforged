# Shadow of Rome: Reforged v0.1.1 (first-save fix)

**Fixed since v0.1.0:** a new player with no saves got stuck at the game's
first save. Answering "No" to "Create a save file?" asked the same question
again forever, and answering "Yes" saved but never left the save screen. The
game now makes the save file by itself and carries on. This is the only change
since v0.1.0.

**Updating:** copy the files from this zip over your v0.1.0 folder. Your
installed game, settings and saves there are kept.

**Stuck in v0.1.0 right now?** Answer "Yes", wait a few seconds and close the
game: the save was written. Then update and load it. If you already had saves,
you were not affected.

**Early pre-release: it plays, but expect bugs.** A native PC port of
*Shadow of Rome* (PS2, 2005, PAL SLES-52950), rebuilt in Rust from a
decompilation, with a new PC engine around the game's own logic. **No game content is included:** you install the
game from your own disc image.

## Getting started

1. Download the `ShadowOfRome-Reforged-v0.1.1-windows-x64...zip` below and unzip it
   into its own folder.
2. Run `Shadow of Rome.exe`, click **Install from disc image** and pick
   your `.iso` (PAL, SLES-52950).
3. Choose your settings and press **Play**.

Full instructions: `README.txt` in the zip.

## Highlights

- **Launcher** with the main settings, first-time install from your disc
  (checked against the retail disc), and optional extras that run on your PC:
  - Generate enhanced textures (Real-ESRGAN 4x + PBR maps)
  - Upscale movies (Real-ESRGAN to HD)
  - Generate 16:9 menu art (AI outpainting of the 4:3 menu pictures)
  - Export textures (PNG) and models (glTF) for modding
- **Native PC renderer** (Vulkan or DirectX 12): any resolution, widescreen
  and ultrawide (16:9 to 32:9) with HUD placement and FOV options, high
  frame rates with in-between frames (cap up to 1000 fps), TAA, FSR and
  NVIDIA DLSS (RTX GPUs, Vulkan),
  optional ray tracing and PBR, parallax surfaces, native shadows, water
  and screen effects with on/off switches per effect.
- **PC features**: save anywhere (F5/F6), save backups and PCSX2 save
  import, difficulty levels (Story to Insane, plus Custom), persistent
  bodies, controller support with presets, DualSense/Xbox haptics, gyro and
  pressure buttons, performance overlay (F7), one-key bug reports (`).
- **Mods**: a mods folder with load order, texture packs, model swaps
  (edited glTF), WebAssembly script hooks and memory patches
  (docs/MODDING.md).

## Known issues

- DLSS works with the Vulkan API only; with DirectX 12 it falls back to TAA.
- The 16:9 menu art generator needs an NVIDIA GPU and Python; without it,
  menus fill the screen sides with a soft edge blend.

## Checksums

`ShadowOfRome-Reforged-v0.1.1-windows-x64.zip.sha256` (written by the
release script).
