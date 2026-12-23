# Playing on a Steam Deck (and Linux through Proton)

The Windows build runs through Proton. It draws with Vulkan, needs no NVIDIA
file, and works with the controller alone.

## Setting it up

1. Copy the game's folder to the Deck (Desktop Mode, a card or the network).
2. Put your own disc image (PAL, SLES-52950, `.iso`) in the same folder or in
   Downloads.
3. In Steam: Add a Non-Steam Game, pick `Shadow of Rome.exe`, then in its
   Properties > Compatibility choose the newest Proton.
4. Start it. In the launcher press A on *Install from disc image*: it finds
   the image by itself. When it is done, press the Menu button to play.

If the image is somewhere else, tap *Install* on the touch screen and pick it.

## What is different there

- Controllers are read through XInput (`app/reforged/src/pad/xinput.rs`), so
  they work with Steam Input on or off. `SOR_XINPUT=0` goes back to the way
  Windows uses.
- VSync starts on (a new `display.ini` only). Everything else starts as on a
  PC: ray tracing is off.
- *Fullscreen* is borderless; SteamOS owns the screen.
- The launcher's upscalers and 16:9 menu art need Windows. Make them on a PC
  and copy its `mods` folder (HD movies: `game\movies-hd`).
- Text boxes (online, search) need Steam's keyboard: Steam + X.
