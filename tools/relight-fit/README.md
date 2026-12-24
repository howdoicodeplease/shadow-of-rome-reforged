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
(`hidden` lines) are left out; `SOR_RT_LIGHTS=before` ignores both.
All of it brighter or darker: `BRIGHTNESS` in `rt/relight.rs`; one area: its
`gain` line.

`mirror` lines (`MIRROR` in `list.py`) name polished floors. The game has no
reflections: under such a floor it keeps an upside-down copy of the room and
draws the stone half see-through over it. With ray tracing on that stone is
solid, and lamps under it (they lit only the copy) are left out.
