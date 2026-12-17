//! A model of the PS2 Graphics Synthesizer (GS) for the PC renderer.
//!
//! The game builds GIF packets (directly on PATH3, through VIF1 `DIRECT`
//! on PATH2, or from VU1 `XGKICK` on PATH1). This crate reads those
//! packets the way the GS does and turns them into data a GPU backend can
//! draw:
//!
//! * [`regs`] decodes the GS register formats.
//! * [`mem`] is the 4 MB GS local memory with the hardware's swizzled
//!   layouts (PSMCT32/24/16/16S, PSMT8/4/8H/4HL/4HH and the Z formats), and
//!   host↔local / local↔local transfers.
//! * [`gif`] walks GIF tags (PACKED, REGLIST, IMAGE).
//! * [`gs`] holds the drawing environment, assembles vertices into
//!   primitives and emits [`draw::Command`]s (batched draws, memory
//!   writes) with every piece of state a draw depends on.
//! * [`tex`] decodes a texture (with its CLUT) to RGBA8.
//! * [`store`] keeps the game's texture uploads as PC-side copies, which
//!   textures and palettes are read from instead of local memory.
//! * [`vif`] extracts PATH2 GIF data from VIF1 packets.
//! * [`dump`] reads PCSX2 GS dumps, so real captured frames can be
//!   replayed before the port boots.
//!
//! Nothing here depends on `sor-sim`, and `sor-sim` never depends on this
//! crate: data only flows from the game to the renderer.

#![forbid(unsafe_code)]

pub mod draw;
#[cfg(feature = "pcsx2-dump")]
pub mod dump;
pub mod gif;
pub mod gs;
pub mod mem;
pub mod record;
pub mod regs;
mod snap;
pub mod store;
pub mod tex;
pub mod vif;

pub use draw::{Command, Draw, DrawState, Vertex};
pub use gs::Gs;

pub use mem::LocalMemory;
pub use regs::PrivRegs;
