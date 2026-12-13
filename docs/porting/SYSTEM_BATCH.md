# System batch: status

The 317 game functions that `ee-oracle callgraph` classes as `system` are ported
in `crates/sor-sim/src/ports/system/`. 316 verify and are in `system::PORTS`.
1 is in `system::PENDING`: it does not fail a comparison, but `port-check`
cannot yet run enough cases of the original. (Status as of 2026-12-11.)

## Pending (1)

| Address | Function | Why it cannot be compared yet |
| --- | --- | --- |
| `0x1e9eb0` | classSYSTEM::main_loop | waits with `while (counter == 0) {}` and no call inside: only the VSync interrupt ends it |

Four more used to be pending here (0x14d2a0 classPLAYER::player_init, 0x2ac740
classACTOR::actor_init, 0x2f5f30 classGAMEOVER_TASK::move_direct, 0x307300
classWATER_SURFACE::array_resize) because `__nw`, `packet_malloc` and
`classHEAP::malloc` had no pointer return in `signatures.tsv`. port-check's
`CALLEE_SIGNATURES` table now overrides those three rows, and the four verify
(1000/1000, 999/1000 with 1 trap, 1000/1000, 1000/1000).

Six functions that touch hardware registers used to be pending too (0x1e79d0
classSYSTEM::draw_to_disp, 0x1e8c20 init_gs_reg, 0x1e92d0 wbuf_swap, 0x21eb10
classDISPLAY_LIST::trans, 0x30f5d0 Cms_MovieDMA4Req, 0x3c5dd0
classSHADOW::shadowpanel_draw). port-check now attaches a fresh
`sor_platform::hw::Hardware` to each side per case and compares the ordered
register writes and the DMA packets; all six verify at 1000/1000.

## Verified, but only part of the function is compared

The stubbed callees answer from their arguments only, so a poll with constant
arguments never changes its answer and the run stops at a `stop{}` callee:

- `0x1e9430` classSYSTEM::init: compared up to the first IOP-sync poll
  (0x1183c0), about 40% of the function.
- `0x1478b0` _CpEEComPublishThread: the empty-ring path and one delay round; the
  command switch is not reached.
- `0x141f10` classGAME_TASK::movie_play_wait: stops at the first sleep.
- `0x143020` classGAME_TASK::task_exit: modes that wait for the BGM fade stop at
  the sleep; the other modes run in full.

## Wait loops and task mains

Task mains (`*_task_main`) and thread loops are tested one iteration at a time:
their signatures in `port_sigs.rs` end the run at the blocking call
(`stop{0x12e190}`, `classTASK::sleep`, and similar), after that call's arguments
are compared.

## Hand ports: value-level Rust (no assembly)

The 32 functions the translator could not draft were first transcribed
register by register (a `match pc` over basic blocks, EE registers as
locals). The project owner's rule is that the recomp has no assembly in any form, so all
32 were rewritten as ordinary Rust on values: typed parameters and locals,
`if`/`while`/`match`, named constants, `Ps2F32` for every float, and small
value-level VU0 helpers (`vl_d.rs`, and a file-local vector type in
`hand_b_c_shadow.rs`) in the style of `ports/handasm/vu.rs`. `hand_b_ee.rs`
(the register conventions) is deleted. Every function still verifies at
1000 cases with the same passed and trapped counts as before. The files
went from about 22,600 lines to about 7,100.

Things found during the rewrite:

- **Shallow coverage in the `Cms_*` stream functions and
  `resource_set_core`.** Bugs planted in deep branches of five of them
  still verified, so port-check's default inputs don't reach those paths.
  The old and new ports were also compared against each other on 1.19 M
  structured random cases (every store, call and return). They agreed
  everywhere, and that harness did catch all five planted bugs. Richer
  `port_sigs` inputs for these functions are still worth adding.
- **`classSAVELOAD` pointer-to-member calls.** These go through
  `__ptmf_scall` (0x100390), which takes the table entry in `$t9`.
  `Guest::call` cannot carry `$t9`, so the runtime's implementation of
  0x100390 cannot tell which table entry is meant. This must be solved
  before the save/load menus run. The likely fix is to resolve the entry
  in the port and call the target directly, and port-check then needs to
  accept that callee.
- **`screfc_after_image` (0x2d8b40).** The default signature leaves the
  packet state at zero, so `pkt_mark`, the close path of `pkt_open` and the
  final strip loop are never reached. A richer signature was used to check
  both the old and new ports (1000/1000 each), but it is not registered yet.
- The original's quirks are kept, with comments. For example, some reads go
  through address 0 for unlisted stage kinds, `break` fires on an empty
  send-data stack, and `int` results are tested on the full 64-bit register.
