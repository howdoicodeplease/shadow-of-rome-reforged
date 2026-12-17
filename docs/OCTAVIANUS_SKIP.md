# Skipping Octavianus's missions

F1 > General:

| Row | `display.ini` | Values | What it does |
|---|---|---|---|
| Octavianus missions | `octavianus_missions` | `play` (default) / `skip` | Play: the original game (the hook is installed but does nothing, bit for bit as before). Skip: no sneaking. |
| Skipped: cutscenes | `octavianus_cutscenes` | `off` (default) / `on` | On: the mission's opening, middle and closing cutscenes still play. Off: straight to the end. |
| Skipped: recap card | `octavianus_recap` | `on` (default) / `off` | A 16:9 card of what Octavianus saw and learned after each skipped mission. |
| Skipped: Fortune Coins | `octavianus_coins` | `on` (default) / `off` | The coins the mission holds are added to Octavianus's purse. |

The three "Skipped" rows are greyed while missions are played. An old
`octavianus_missions = cutscenes` reads as `skip` with cutscenes on.

`SOR_OCTAVIAN=play|skip|cutscenes` overrides the mode (tests). Headless:
`sor-boot ... --octavian skip|cutscenes` prints `[octavian]` notes and
`OCTAVIAN RECAP id`; `SOR_OCT_RECAP=0` / `SOR_OCT_COINS=0` turn those off.

Code: `crates/sor-machine/src/octavian.rs` (hook + mission table + recap
texts + coins), `app/reforged/src/octavian_recap.rs` (card),
`app/reforged/src/game.rs` (install, pause while the card is up),
`app/reforged/src/display.rs` (`octavian_mode`, `apply_octavian`).

## How it works

Nothing is faked. Each mission starts with an event that switches the
player to Octavianus (`ev_player_change` with id 0x10..0x1f) and ends with
an event that plays the closing cutscene, switches back to Agrippa and makes
the checkpoint save (`ev_cpsave_jmp`) or jumps on. Skipping sends the game
straight to that closing event, so the game's own script sets the player,
the scenario counter, the save and the next area exactly as when the
mission is played.

* **Skip**: at `classGAME_TASK::task_init` for the mission's first area,
  `Area_no`/`Door`/`Scene_no` are replaced by the closing event's place.
  The opening and closing events run with the game's own cutscene skip
  (event flag 0x800, what Start does).
* **Keep cutscenes**: the first area loads and its opening cutscene plays.
  Once Octavianus has control for 20 frames, the hook raises the same door
  jump an event would (`Area` flag 0x1000000, `Next_area`/`Next_door`) to the
  next "stop" (a mid-mission cutscene event, then the closing one).
* Before each redirect the scenario counter (`classSAVEDATA` +0xf30) is
  raised to the target event's number, capped below its `scenario_next`
  (else `task_init`'s scene skip passes over the event as seen). The counter
  also picks the area's scene data.
* A stop event reached without its mission's areas can call a sub-script
  (`ev_script_call`) that only those areas load (Senate Meeting Hall
  0e5/1, Temple 091/2): the call is passed over instead of jumping to 0.
* Missions started by an arena fight's result (`STAGE_TBL` return flag 2,
  `classRESULT_TASK::task_exit` -> player 0x10) and loaded saves are caught by
  where play begins (`entry`), read from the area's saved scene progress.

## The missions

Octavianus is only ever chosen by those events, by area 0x70's code on the
way to 0x20/2, by `STAGE_TBL` rows 3, 6, 9, 13, 15, 21, 24, 28 and by the
disguise items (same player group). All twelve missions:

| # | Card title | Start | Stops (last = closing) | Save chapter after |
|---|---|---|---|---|
| 1 | Caesar's Funeral | 050/6 | 0e8/1 | (none, prologue) |
| 2 | The Senate Meeting | 056/4 | 0e5/1 | 2 Senate Meeting Hall |
| 3 | Syracuse Prison | 040/0 | 043/3 | (none) |
| 4 | Following Cicero | 020/2 | 0ef/2 | 8 Follow Cicero |
| 5 | The Tavern | 023/1 | 024/3, 024/4 | 12 The Tavern |
| 6 | Tailing Maecenas | 064/2 | 0b5/1 | 21 Antonius' Estate 1F |
| 7 | Inside Antonius' Estate | 0b5/3 (entry 0b5/2) | 0b5/11 | 24 Follow Maecenas |
| 8 | Into the Senate House | 065/2 | 0e2/1 | 28 Senate Offices |
| 9 | Cicero's Last Words | arena result (entry 0e7/0) | 0e7/1, 0e7/2 | 32 Senate Offices 2 |
| 10 | The Temple | 090/0 | 091/0, 091/2, 091/3 | 36 Temple Square |
| 11 | Decius' Whereabouts | 020/9 | 0b7/5 | 38 Decius' Whereabouts |
| 12 | Marcus' Last Moments | arena result (entry 093/1) | 093/2, 093/4, 094/2, 094/3 | 43 Marcus' Last Moments |

Places are `area/scene` (hex area). Each was run headless from its start in
both modes (24 runs): the closing event runs, the player is Agrippa again
and `Save_name_id` is the chapter above. Recap texts come from the game's
own dialogue and story texts for those areas (message list 4, dumped with
`SOR_MSG_DUMP=FRAME sor-boot ...`).

What is lost when skipping: mid-mission in-engine conversations (the
recap covers them) and items other than coins.

## Fortune Coins

Octavianus's purse is `classSCENARIO::mGold[1]` (0x551c04), counted in
silver: `classSCENARIO::item_add` item 3 adds 1, item 4 (gold) adds 16,
capped at 99999. Group 1 is what pick-ups and `classSHOP::goods_get` use
while the player is Octavianus. The coins come from:

* silver coins on the ground: object 0x3f with `mItem_no` 3, count 1
  (`classOM` +0x696/+0x697), placed by the area's object set for the
  current scenario section (`scene_info_tbl`);
* one gold coin per area from searching a guard
  (`after_search_get_item` 0x201a00, item 4, `mUsed_flag` bit 176+k for
  the 13 areas at 0x441120: 0e9 0e5 040 0ee 0e3 023 025 0ba 0b2 0b5 0e7
  0bd 0b4).

Census: every section of every area in stages 02/04/05/06/09/0b/0e was
loaded headless with Octavianus (`SOR_WORK_DUMP=FRAMES sor-boot
--debug-start AREA:0:SCENE:10`, walks `classWORK_MAN`'s 16 lists) and the
coin objects counted. Areas were matched to missions by the scenario
window each mission runs in (start event's scenario to the closing
event's) and its stage:

| Mission | Silver on the ground | Gold (searched guards) | Total (silver) |
|---|---|---|---|
| Caesar's Funeral | none in 05x / 0e8 | - | 0 |
| The Senate Meeting | 0e2 3, 0e3 1, 0e5 4 | 0e5, 0e3 | 40 |
| Syracuse Prison | 041 3, 042 2, 043 3 | 040 | 24 |
| Following Cicero | 021 2 | 0ee | 18 |
| The Tavern | 023 2 | 023, 025 | 34 |
| Tailing Maecenas | none in 06x | - | 0 |
| Inside Antonius' Estate | 0b0 5, 0b1 5, 0b2 6, 0b3 3 | 0b2, 0b4, 0b5 | 67 |
| Into the Senate House | 0e2 3, 0e9 2 | 0e9 | 21 |
| Cicero's Last Words | 0e7 3 | 0e7 | 19 |
| The Temple | 090 3, 092 3 | - | 6 |
| Decius' Whereabouts | 0b8 2, 0b9 4, 0ba 2 | 0ba, 0bd | 40 |
| Marcus' Last Moments | none in 093/094 | - | 0 |

Not counted (the section would not load when warped into: the scene
needs earlier story state): 0ee 230-389 and 0ef 230+ (Following Cicero),
the later sections of 0e0, 0e1, 0e3, 0e4 and 0e5 (Into the Senate House). Those missions may
hold a few more silver coins than added. Coins are added when the
closing event starts, before its checkpoint save, so the save keeps them.

## Test recipe (cloud)

```
P=$(python3 presses.py 2000)                       # boot-to-cell presses
X=...; # Up then Cross every 60 frames after 2150 (answers "save?" with No)
SOR_STORY_TRACE=1 sor-boot --iso img.iso --elf elf --debug-start 056:0:4 \
    --octavian skip --frames 6000 $P $X
# --debug-start AREA:DOOR:SCENE:PLAYER (player hex, e.g. 10 = Octavianus)
```

Bit-exact check: `--hash-log` with no `--octavian` vs `--octavian play`
(4,000 frames from 0b5/3): identical.
