//! The IOP side of the game's sound: its modules (the Capcom sound driver
//! and the CMS stream player) are reimplemented on the host in `sor-audio`;
//! this re-exports them under the old path.

pub use sor_audio::{SoundIop, SND_SERVERS};
