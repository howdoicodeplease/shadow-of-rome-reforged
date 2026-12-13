# ps2-census: what still goes through the PS2 graphics path, and who sends it

Runs a scene from `tests/scenes/scenes.ini` (or any `.sorsnap`) headless, with no
window and no renderer, about 40 frames a second. It turns on the machine's writer
map (`sor-machine` `writers.rs`: every 16-byte line of guest memory remembers the
guest call path that last wrote it), feeds the front end DMA chunk by DMA chunk, and
puts everything the VU1/GS model does down to the game routine that wrote the data.

## Run

PC (headless, builds into `_to_delete\claude-target-census`):

    "Run PS2 census.bat" arena-fight
    "Run PS2 census.bat" cell --list 200 --blame 300,150,20,20

Cloud / any shell, from the source root:

    SOR_NATIVE_POST=all target/release/ps2-census tests/scenes/scenes.ini --scene arena-fight \
        --native all:native (--game game | --partial img.iso r.txt --elf elf) [--frames N] \
        [--list F,F..] [--blame X,Y,W,H] [--out DIR] [--top N]

`--native none` shows the pure PS2 path (every system), useful before porting a new
system. Set `SOR_NATIVE_POST` as for a game run (there is no renderer to pick the owned
effects). Frames 0-1 are not counted (native claims start a frame after a load).

## Output (`census-out/SCENE/`)

- `census.txt`: per frame, by writer routine:
  1. GS draws still made by the GS model (not under a native mark), with FRAME and TEX0;
  2. image transfers into GS local memory (texture/CLUT reloads, copies) and where to;
  3. local-memory read-backs;
  4. data owned by native items but still run through VU1/GS for state (skims): what
     "VU1/GS fully off" must remove.
- `census.tsv`: the same as rows; `frames.tsv`: totals per frame; `hashes.txt`: RAM hash
  per frame (`SOR_CENSUS_WRITERS=0` turns the map off; the hashes must match).
- `frame-NNNNN.txt` (`--list`): every GS event of the frame in order: DRAW (path, kind,
  vertices, target fbp/psm, texture, box, writer @ data address), UPLD, READ, MARK
  (native item, its system and hook), OWNED. `--blame X,Y,W,H` marks the draws whose
  box covers that rectangle (GS pixels), to name the draws behind a diff region.

## Reading writers

`a < b < c` = innermost function first. Data written before the census began (loaded
from disc, or built before the snapshot) shows the chain that reached it ("reached via
...") and, for static addresses, the translated functions that use addresses just
below it (`--src`, default `crates/sor-sim/src`). Example: the frame clear is data at
0x4ec860 reached via `classDISPLAY_LIST::entry`, used by `classSCREEN_EFFECT::before`.
