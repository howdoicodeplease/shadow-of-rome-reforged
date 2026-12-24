Shadow of Rome: Reforged
========================

A native PC port of Shadow of Rome (PS2, 2005), rebuilt in Rust from a
decompilation: the original game logic with a new PC renderer, widescreen,
high frame rates, controller support, more modes, co-op, mods and more.

NO GAME CONTENT IS INCLUDED. You need your own copy of the game: a disc
image (.iso) of the PAL release, SLES-52950. Reforged checks it and copies
what it needs from it; nothing from the game is ever downloaded.


What you need
-------------
- Windows 10 or 11, 64-bit.
- A GPU with Vulkan 1.3 or DirectX 12.
- Your own disc image of Shadow of Rome (PAL, SLES-52950), made from your
  own disc. About 5 GB of free space for the install, more for the extras.


Install
-------
1. Unzip this folder anywhere you like, e.g. C:\Games\Shadow of Rome Reforged.
   Keep the files together: the game keeps its settings, saves and data in
   this folder.
2. Double-click "Shadow of Rome.exe". The launcher opens.
3. Click "Install from disc image..." and choose your .iso. Reforged checks
   that it is the supported disc and copies the game into the game\ folder
   (a minute or two). After that the .iso is no longer needed; it offers to
   delete it, or you can keep it.
4. Pick your settings and click PLAY.

Windows SmartScreen may warn about an unknown publisher the first time:
click "More info", then "Run anyway".

If Windows says VCRUNTIME140.dll or MSVCP140.dll is missing, install
Microsoft's Visual C++ Redistributable (x64) and start the game again:
https://aka.ms/vs/17/release/vc_redist.x64.exe

Updating from an older version: copy the new files over the old folder. Your
installed game, settings and saves stay where they are.


The launcher
------------
Settings: display mode, picture shape (16:9, 21:9, 32:9...), graphics API
(Vulkan or DirectX 12), renderer, anti-aliasing, upscaling, ray tracing,
frame rate cap, VSync, movies, menu pictures and language. They are saved
in display.ini. Everything else (HUD, effects, controls, difficulty, mods,
saves) is in the game: press F1.

Optional extras. Each runs on your own PC from your own copy of the game,
in its own window; close that window to stop it, run it again to carry on.
- Generate enhanced textures: AI-upscales every texture 4x and makes PBR
  material maps (Real-ESRGAN, downloaded on first use, about 45 MB). The
  result is the mod mods\enhanced-textures.
- Upscale movies: AI-upscales the 70 movies to HD (Real-ESRGAN and FFmpeg,
  downloaded on first use, about 250 MB). Hours on a fast GPU, about 5 GB.
- Generate 16:9 menu art: widens the game's 4:3 full-screen pictures (title,
  menus, briefings, chapter cards) to 16:9 with AI outpainting. The middle
  stays the original picture; only the sides are new. Needs an NVIDIA GPU
  with about 10 GB of video memory and Python 3.10-3.12 from python.org; the
  first run downloads PyTorch and the SDXL inpainting model (about 10 GB)
  into wide-art-tools\. Without it, menus fill the sides of the screen with
  a soft blend of the picture's edges.
- Export textures and models: every texture as PNG and every model as glTF
  into extracted\, for making mods (see extracted\README.txt).

To skip the launcher, untick "Show this launcher at start". Start the exe
with --launcher (e.g. from a shortcut) to see it again.


More modes
----------
Title menu > More Modes: Endless Arena, Gladiator's Trial, Boss Rush, Weekly
Challenge, Arena Maker, Team Fights, Survive Together, versus and Chapter
Select. Several can be played with friends on one PC or online. Online, every
PC needs the same version of Reforged; the host's router must let port 7777
(TCP and UDP) in, which the game asks it to do by itself.

Arenas you make are files in arenas\. To play one from a friend, put the file
there.


Keys
----
F1 settings menu, F5/F6 save/load anywhere, F7 performance overlay,
F9 widescreen on/off, F11 fullscreen/windowed, ` (backquote) bug report.


Files in this folder
--------------------
Shadow of Rome.exe   the game and launcher
nvngx_dlss*.dll      NVIDIA DLSS and Ray Reconstruction (RTX GPUs)
amd_fidelityfx_*.dll AMD FSR 4 / 3.1
libxess.dll          Intel XeSS
dxcompiler.dll, dxil.dll
                     Microsoft's shader compiler (ray tracing on DirectX 12)
openxr_loader.dll    VR (OpenXR)
game\                the game data, copied from your disc (never share it)
saves\, *.ini        your saves and settings
mods\                mods; mods\load-order.txt switches them on and off
tools\wide-art\      the 16:9 menu art generator (scripts only)
licenses\            licences of Reforged and everything it uses

If the game crashes, crash-log.txt says what happened. Please attach it
(and a bug report from the ` key, if you made one) when reporting a problem.


Legal
-----
Reforged is free software under the MIT or Apache-2.0 licence (your choice),
see licenses\. It contains no game data. It uses NVIDIA DLSS
technology (nvngx_dlss.dll, under NVIDIA's own licence in licenses\). Shadow of Rome is (c) CAPCOM; this
project is not affiliated with or endorsed by Capcom or Sony. Third-party
software and licences: licenses\THIRD-PARTY-NOTICES.md.
