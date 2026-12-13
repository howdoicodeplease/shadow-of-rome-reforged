//! Ports of the original's hand-written assembly: the functions the decomp
//! could not express as clean C (`shape_move_parts`,
//! `classWATER_SURFACE::move`). Each follows the retail instruction
//! sequence, VU0 macro instructions included, lane for lane: [`vu`] holds
//! the few VU0 operations they use, written the way `ee-oracle` executes
//! them.
//!
//! `water` also holds newlib `memcpy` (0x125ba0), which the water code calls
//! and which `port-check` runs as original code.
//!
//! The third function without clean C, `decompress__FP6DState` (bzip2,
//! 0x2a13c0), is not ported. Its only caller chain is
//! `classRESOURCE::resource_set` -> `CPK_read_partial_decode` for a `CPK1`
//! entry, and the retail disc (SLES_529.50) holds no `CPK1` entry and no
//! bzip2 stream: every compressed resource is `CPK0` (LZSS,
//! `_CPK_fast_decompress_data`, clean C). The bzip2 path is dead with the
//! retail data.

use crate::gen::GenPort;
use crate::ports::{concat_ports, total_len};

pub mod model_base;
mod vu;
pub mod water;

const PARTS: &[&[GenPort]] = &[model_base::PORTS, water::PORTS];

const ALL: [GenPort; total_len(PARTS)] = concat_ports(PARTS);

/// This batch's verified ports.
pub const PORTS: &[GenPort] = &ALL;
