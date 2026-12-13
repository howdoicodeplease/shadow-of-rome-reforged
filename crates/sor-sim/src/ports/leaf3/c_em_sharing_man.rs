//! `c_em_sharing_man`: `classEM_SHARING_MAN`, state shared between enemies.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classEM_SHARING_MAN::scene_init()` at 0x32fdc0.
///
/// Clears the manager's four leading words at a scene change.
pub fn em_sharing_man_scene_init(g: &mut dyn Guest, man: u32) {
    g.write_u32(man, 0);
    g.write_u32(man.wrapping_add(4), 0);
    g.write_u32(man.wrapping_add(8), 0);
    g.write_u32(man.wrapping_add(12), 0);
}

pub fn em_sharing_man_scene_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em_sharing_man_scene_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `classEM_SHARING_MAN::init()` at 0x32fde0: does nothing.
pub fn em_sharing_man_init(_g: &mut dyn Guest, _man: u32) {}

pub fn em_sharing_man_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em_sharing_man_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
