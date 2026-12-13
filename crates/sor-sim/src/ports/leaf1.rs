//! Leaf-function ports, batch 1 of 4: the first quarter (348) of the 1,392
//! leaf functions from `ee-oracle callgraph`, sorted by address
//! (0x12c530 to 0x208b80).
//!
//! One child module per decomp translation unit. Each port follows the
//! retail instruction sequence (load/store order, widths, wrap-around
//! arithmetic) and goes through [`Guest`](crate::guest::Guest) for every
//! memory access, so `tools/port-check` can compare it store by store.
//!
//! Gameplay-constant candidates and DualShock 2 assumptions found while
//! porting are listed in [`notes`].

use crate::gen::GenPort;
use crate::ports::{concat_ports, total_len};

mod abi;
pub mod adj_scr;
pub mod calc;
pub mod heap;
pub mod model;
pub mod notes;
pub mod pad;
pub mod print;
pub mod work_man;

const PARTS: &[&[GenPort]] = &[
    adj_scr::PORTS,
    calc::PORTS,
    heap::PORTS,
    model::PORTS,
    pad::PORTS,
    print::PORTS,
    work_man::PORTS,
];

const ALL: [GenPort; total_len(PARTS)] = concat_ports(PARTS);

/// This batch's verified ports.
pub const PORTS: &[GenPort] = &ALL;
