//! Replacements for the PS2 Sony libraries and hardware the game talks to.
//!
//! This is the high-level emulation (HLE) seam. Every call the game makes
//! into a Sony library routine, a kernel syscall or a hardware register is
//! answered here the way the game expects, and whatever the call *produced*
//! on the console (a GS packet, a sound command, a memory card write) is
//! turned into data for the engine instead.
//!
//! Rules (see `docs/adr/0006-platform-hle.md`):
//! * `sor-sim` never depends on this crate. Ported code reaches the
//!   platform only through `Guest::call(addr, ..)` and hardware loads and
//!   stores, which the runtime routes here ([`Platform::call`],
//!   [`Platform::hw_read`], [`Platform::hw_write`]).
//! * State the original libraries kept in guest RAM stays in guest RAM;
//!   state the kernel, IOP and hardware kept is held here and is fully
//!   [`Snapshot`]-able, so a save state is RAM + platform bytes + sim state.
//! * Deterministic: no host clock, no host threads. Time moves only at
//!   [`Platform::vblank`], once per sim tick.

#![forbid(unsafe_code)]

pub mod cdvd;
pub mod hw;
pub mod kernel;
pub mod libdev;
pub mod libdma;
pub mod libgraph;
pub mod mc;
pub mod hdmovie;
pub mod hle_stats;
pub mod mem;
pub mod mpeg;
pub mod pad;
pub mod platform;
pub mod printf;
pub mod sif;
pub mod snapshot;
pub mod vblank;

pub use mem::{GuestMem, PagedMem};
pub use platform::{is_entry, Platform};
pub use snapshot::{Reader, SnapError, Snapshot, Writer};
pub use vblank::VBlank;
