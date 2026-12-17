# Skipping Octavianus's missions

F1 > General > **Octavianus missions** (`display.ini`: `octavianus_missions`):

| Value | What happens |
|---|---|
| `play` (default) | The original game. The hook is installed but does nothing, so the game runs bit for bit as before. |
| `skip` | No sneaking and no cutscenes. When the mission ends, a 16:9 recap card says what Octavianus saw and learned. |
| `cutscenes` | No sneaking, but the mission's opening, middle and closing cutscenes still play, then the recap card. |

`SOR_OCTAVIAN=play|skip|cutscenes` overrides the ini (tests). Headless:
`sor-boot ... --octavian skip|cutscenes` prints `[octavian]` notes and
`OCTAVIAN RECAP id`.

Code: `crates/sor-machine/src/octavian.rs` (hook + mission table + recap
texts), `app/reforged/src/octavian_recap.rs` (card),
`app/reforged/src/game.rs` (install, pause while the card is up).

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

What is lost when skipping: Fortune Coins and anything else collected
during the mission; mid-mission in-engine conversations (the recap covers
them).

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
