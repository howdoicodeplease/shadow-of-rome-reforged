//! `ee-capture`: real inputs for `port-check`, taken from the game running
//! in PCSX2.
//!
//! - [`hook`]: entry hooks that pause the game at a function and save its
//!   registers in a mailbox in RAM.
//! - [`pine`]: PCSX2's PINE interface (memory reads/writes, save states).
//! - [`p2s`]: reading EE RAM out of a save state.
//! - [`session`]: the capture loop.
//! - [`play`]: the same, beside a player, for as long as they play.
//! - [`frames`]: frame snapshots for whole-frame replay comparison.
//!
//! The cases themselves (format, extraction, checking) are in
//! `port_check::captured`. Nothing here is part of the shipped engine, and
//! everything it writes (states, cases, frames) is game data that stays
//! under the git-ignored `captures/` folder.

#![forbid(unsafe_code)]

pub mod consts;
pub mod frames;
pub mod hook;
pub mod p2s;
pub mod pine;
pub mod play;
pub mod session;
