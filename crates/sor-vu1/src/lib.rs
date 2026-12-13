//! Native VU1 stage.
//!
//! The game drives VU1 with VIF1 packets: it uploads a microprogram
//! (`MPG`), unpacks vertex batches into double-buffered VU data memory and
//! starts the program (`MSCAL`/`MSCNT`), which transforms the batch and
//! sends a GIF packet to the GS (`XGKICK`, PATH1). This crate does the same
//! work without running microcode:
//!
//! - [`Vif1`] models the VIF1 side (unpack formats, write cycles, masks,
//!   row/column registers, `BASE`/`OFFSET`/`TOPS`/`ITOP`, `DIRECT`).
//! - Each uploaded microprogram is recognised by a hash of its code
//!   ([`ProgramTable`]) and replaced by a Rust port of its maths
//!   ([`programs`]), written from `docs/vu1` and checked bit-exactly against
//!   the VU1 interpreter in `tools/vu1-dis`.
//!
//! Arithmetic uses [`sor_ps2::Ps2F32`] so the output matches the PS2's float
//! model, in the original operation order.

mod clip;
mod effects;
pub mod mem;
mod particles;
pub mod programs;
mod shadow;
mod spec_clip;
mod stage;
pub mod vif;
mod water;

pub use mem::VuMem;
pub use programs::{Kind, ProgramTable};
pub use vif::{squeeze_for, Output, Vif1};
