# relight-fit

Works out the lights in `crates/sor-native/src/rt/relight_areas.txt`: with ray
tracing on, a listed level is lit by these instead of the light the game
stores in it.

1. Dump a level from a run that shows it: `SOR_RT=shadows SOR_RT_DUMP=dumps/0e9`
   (`rt/level_dump.rs`), one folder per area number.
2. `python3 fit.py --dumps dumps --out fits 0e9 ...` (numpy, scipy, embreex).
3. `python3 list.py fits ../../crates/sor-native/src/rt/relight_areas.txt`.

Try a list without building: `SOR_RT_RELIGHT_FILE=list.txt`. `fire` lines are
flames from the game's own light list. `lamp` lines are placed by the solver
where the stored light needs a source, or by hand (`MORE` in `list.py`).
At night outdoors `MOON` in `list.py` replaces the solver's sky and sun with a
moon (`moon` line: as `sun`, with softer shadows) and a bluish sky. `NIGHT`
(`dim` line) says how much of them is kept, `HIDDEN` where the solver's lamps
(`old` lines) are left out; `SOR_RT_LIGHTS=before` ignores both.

`seen.py` lights a room from what one can see there: flames, candles, windows,
the sky, the sun and the lamps in the game's own light list (`new` lines, the
solver's lamps become `old`). Where that leaves a place under 70% of the light
stored in it, a few of the solver's lamps stay, soft (radius 60).
`xargs python3 seen.py --dumps dumps --fits fits --out fits` with
`sed 's/ /=/' sources.txt` (areas with nothing special need no line there);
`by_eye.json` goes beside the fits: how much stronger or weaker each area's new
lights are than worked out, so that its picture comes near the original's.
Take it from several views of a room together (the start turned three ways and
the cutscene cameras), never from one: a room fits its original better in some
places than in others, and one view's fault then spoils all the rest. Copy the
other areas' fits beside the new ones before `list.py`, or their entries go
missing (118 `area` lines).
`thin.py` then leaves out lights the others can stand in for, joins neighbours
and shortens reaches (`python3 thin.py --dumps dumps --fits fits --out thin
AREA ...`): about half as many lights to weigh per pixel, the level's light
within about 2%. Not run on 0e9 (looked at by the project owner), 020, 021, 042 (hardly any gain) and the
places in `KEEP`.
Copy `by_eye.json` and the other fits into its folder before `list.py`.
`TWEAK` in `list.py` changes one light by hand.
0b5's candle flames were placed by the cutscenes package's `hold.py`.
All of it brighter or darker: `BRIGHTNESS` in `rt/relight.rs`; one area: its
`gain` line.

`mirror` lines (`MIRROR` in `list.py`) name polished floors. The game has no
reflections: under such a floor it keeps an upside-down copy of the room and
draws the stone half see-through over it. With ray tracing on that stone is
solid, and lamps under it (they lit only the copy) are left out.
