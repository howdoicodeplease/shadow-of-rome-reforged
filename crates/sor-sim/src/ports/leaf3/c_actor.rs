//! `c_actor`: base actor class methods.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classACTOR::actor_nouse()` at 0x2acf10.
///
/// Placeholder "unused" actor handler: does nothing.
pub fn actor_actor_nouse(_g: &mut dyn Guest, _actor: u32) {}

pub fn actor_actor_nouse_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    actor_actor_nouse(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
