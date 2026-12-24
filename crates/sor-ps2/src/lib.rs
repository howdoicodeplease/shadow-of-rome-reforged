//! PS2 semantics for the Shadow of Rome port.
//!
//! The ported game logic (`sor-sim`) does all its maths through this crate,
//! never through host `f32`. That gives:
//!
//! * fidelity: results follow the EE FPU and VU0 rules, not IEEE 754;
//! * determinism: pure integer implementations are bit-identical on every
//!   PC, OS and compiler, which replay tests and future co-op depend on.
//!
//! Everything here is a model until it is checked by the `ee-oracle`
//! differential tests (Phase 0). See each module's STATUS note.

#![forbid(unsafe_code)]

pub mod float;
pub mod int;
pub mod matrix;
pub mod vu0;

pub use float::Ps2F32;
