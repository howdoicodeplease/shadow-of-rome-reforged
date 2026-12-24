//! Online co-op: rollback netcode over the fast rewind.
//!
//! Every peer runs the whole game. Each frame a peer sends its own
//! player's input ([`NetInput`]) and goes on with a guess for the others'
//! (their last input). When a real input arrives that differs from the
//! guess, the game is put back to that frame ([`sor_machine::rewind`]) and
//! the frames since are played again with the real inputs. GGRS does the
//! bookkeeping (input exchange, guessing, time sync, desync checks); this
//! crate answers its requests with the rewind ring and the machine.
//!
//! Frames where no rewind point can be taken (a guest thread parked where
//! it cannot be rebuilt, e.g. during some loads) are played only once all
//! inputs for them are in (lockstep), so nothing ever needs to go back to
//! them.

pub mod delta;
pub mod input;
pub mod live;
pub mod lobby;
pub mod lossy;
pub mod relay;
pub mod selfcheck;
pub mod session;
pub mod upnp;

pub use input::NetInput;
pub use session::{BeforeFrame, NetGame, NetStats, Step};
