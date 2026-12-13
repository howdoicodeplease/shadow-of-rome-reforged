# ee-capture

Real inputs for `port-check`, taken from the game itself.

`port-check` generates inputs from signatures. That cannot reach functions
whose original crashes on made-up data: objects full of pointers, linked
lists, live game state. These stay `inconclusive`. `ee-capture` gives them
real inputs instead, three ways:

| Mode | Needs | What it does |
| --- | --- | --- |
| `play` | you, playing | Double-click `record-while-playing.cmd`, play as usual, close PCSX2 when done. Records in the background with at most one short pause every few seconds, and stops hooking each function once it has 5 distinct cases. |
| `snapshot` | your existing PCSX2 save states | For every call site whose arguments are constants (methods on global singletons, flags), runs the function on the RAM of each state. No emulator, no hooks. |
| `capture` | PCSX2 running the game, PINE | Hooks the target functions in the running game, pauses it at each hit, saves a state there, and turns it into a case. Works for any function the scene reaches. |
| `frames` | PCSX2 running the game, PINE | Saves N consecutive frame snapshots at the top of `main_loop`, the groundwork for whole-frame replay comparison. |

Every case is a `.sorcase` file under `captures/inputs/<addr>/` (git-ignored:
it is game memory; never commit it). `port-check run --captures captures/inputs`
runs them next to the generated cases, through exactly the same comparison
(`Checker::check_case`). A port that is inconclusive on generated inputs is
verified when at least 5 captured cases with distinct inputs pass
(`--captured-min`; the same call caught twice counts once), none trap and
none differ; any differing captured case is a mismatch.

## What a case holds

The argument registers (a0-a3, t0-t3, stack slots, f12-f19) at the real
entry, plus every 4 KB page of RAM or scratchpad the original read when it
ran on the whole state, under the same callee isolation `port-check` uses
(and the pages behind pointer arguments of its calls, which the responder
reads). Pages equal to the ELF's own image are left out, so a case is
usually tens to hundreds of KB. See `port_check::captured`.

The case runs on the oracle's stack, not the real one; pointers into the
caller's real frame still work because that memory is in the case. The
responder's arenas for callees returning pointers sit at `0x1800000+`,
which is live heap in a real state: both sides see the same arena, so
cases stay comparable, but such a function's later reads there see the
arena, not the real heap.

## How the live capture works

`capture` writes a little machine code into the running game over PINE
(see `src/hook.rs`; generated as instruction words, test tooling only):

- A *cave*: `classSYSTEM::init` (2,680 bytes), which the game runs once at
  boot. It holds a mailbox, a shared save routine and one 7-word trampoline
  per hooked function: 53 hooks at a time. A save state from your PC
  confirmed the cave is untouched code while the game runs.
- Each target's first two instructions become `j trampoline; nop`. The
  trampoline calls the save routine and then runs the two original
  instructions and jumps back. Sites whose first instructions are branches,
  or whose second instruction is a branch target, are skipped (`plan` lists
  them).
- The save routine stores every GPR and FPR in the mailbox and spins, for
  about a second of game time at most: with nobody answering (the tool
  closed, or a save state with hooks in it loaded later) it gives up,
  disables every hook and lets the game go on. The tool answers a hit by
  giving the spin a long count while it saves. The
  tool sees the hit, asks PCSX2 for a save state (slot 77) while the game
  is paused at the entry, reads RAM from it, releases the game, then takes
  the hooks back out of that RAM image before using it. A second thread
  hitting a hook while one is paused passes straight through.
- Targets go in batches of 53; each batch starts by reloading the start
  state (`--reload`), so all batches see the same scene. Functions the scene
  never reaches are listed at the end: try another save state.

The hook code is tested on `ee-oracle` against the real ELF
(`tests/oracle_hook.rs`): passing through when disabled with every register
and the result unchanged, saving the exact entry registers when enabled,
spinning, and resuming with the same result once released; plus a whole
session against a fake PCSX2 that writes cases and verifies them.

The EE recompiler caches translated code, so `capture` and `frames` run on
the EE interpreter by default (`-Recompiler` keeps the recompiler). `play`
keeps the recompiler (full speed): a 150-second test from a save state on
the PC (11 Dec) wrote 20 cases for 9 functions with the recompiler on and
PCSX2 ran normally throughout, so PCSX2 does pick up the code written over
PINE. `-Interpreter` is there if that ever turns out not to hold.

## Record while you play

`record-while-playing.cmd` (double-click it; it runs
`capture-inputs.ps1 -Mode play`) opens PCSX2 with the game and records in
its console window while you play. What it does:

- Hooks 53 of the wanted functions at a time (default list:
  `captures\targets.txt`). Between captures the mailbox is *disabled*, so a
  hooked function costs a few instructions per call and the game runs at
  normal speed. At most one capture every 4 s (`-GapSeconds`), and a
  function at most every 10 s, so cases come from different moments.
- Each capture pauses the game while PCSX2 writes a save state to slot 77
  (under a second), then the tool cuts the case out of it after the game
  has gone on. Repeats of inputs already kept are thrown away; a function
  is unhooked for good once it has 5 distinct cases (`-PerFunction`),
  counting cases from earlier sessions, and its slot goes to the next one.
  A function nothing has called for 3 minutes makes way for one waiting.
- Loading a state, resetting, or going back to the game list is fine: every
  2 s it checks its code is still in RAM and puts it back if not, taking
  stale hooks out first. Your own save states made while recording may
  contain hooks; loading one later without the tool costs one short pause
  at most, then the hooks switch themselves off.
- Close PCSX2 when done (not the console window). PINE is switched back
  off and the CPU setting put back; any other setting you change while
  playing is kept. If the console window is closed first, the next run
  puts `PCSX2.ini` back before starting.
- A line per session goes to `captures\play-sessions.log`.

PCSX2's own input recording (Tools > Input Recording) can run at the same
time if you want a `.p2m2` of the session, but the capture pauses change
timing, so a replay of it will not follow the same path exactly.

## Running it (Windows)

The PC has no Rust toolchain, so `ee-capture.exe` is built elsewhere and
copied to `target\ee-capture\` (git-ignored). `capture-inputs.ps1` does
the rest. It sends no keys and never touches the mouse or other windows;
for live modes it turns on PINE and the EE interpreter in `PCSX2.ini` for
the run only and restores the file byte-for-byte afterwards.

```powershell
cd "E:\shadow of rome recomp\tools\ee-capture"
.\capture-inputs.ps1 -Mode snapshot -FromTsv status.tsv          # no emulator
.\capture-inputs.ps1 -Mode capture -State 2 -FromTsv status.tsv  # live
.\capture-inputs.ps1 -Mode frames -State 2 -Count 30
```

Then, wherever port-check runs:

```sh
cargo run --release -p port-check -- run <ELF> <retail-functions.json> --captures captures/inputs --tsv status.tsv
```

## Commands

```text
ee-capture plan     <ELF> <functions.json> <targets> [--cave addr:size]...
ee-capture snapshot <ELF> <functions.json> <targets>|--all-ports --state <p2s>... [--out dir] [--per-function n]
ee-capture capture  <ELF> <functions.json> <targets> --sstates <dir> [--reload slot] [--per-function 8]
                    [--batch-seconds 60] [--gap-ms 250] [--slot 77] [--port 28011] [--keep-states dir]
ee-capture play     <ELF> <functions.json> <targets> --sstates <dir> [--out dir] [--per-function 5]
                    [--gap-seconds 4] [--rotate-seconds 180] [--seconds n]
ee-capture frames   <ELF> <functions.json> --sstates <dir> --count n [--out dir]
ee-capture extract  <ELF> <functions.json> <kept-states-dir>     re-make cases after signatures change
ee-capture frame-diff <ELF> <a.p2s> <b.p2s>                       what one frame changes
ee-capture state    <file.p2s>...                                 list a save state's entries
ee-capture show     <case.sorcase>...
<targets>: --only addr, --targets file, --from-tsv <port-check --tsv> (its inconclusive rows)
```

## Whole-frame replay (groundwork)

`frames` pauses the main thread at the same point of `main_loop` each frame,
so frame k+1 is exactly one loop iteration after frame k for the game
logic. Interrupt handlers, task threads, the IOP and DMA also ran in
between: those are the outside inputs a replay must supply or mask. Once
the frame path is ported, replay comparison is: load frame k into the sim,
run one tick, compare with frame k+1 (`frames::diff`); `frame-diff` shows
today what one real frame changes.
