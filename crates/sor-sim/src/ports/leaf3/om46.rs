//! `om46`: object 0x46.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Sets `mBe_flag` bit 4 (+0x00) and enters the death routine, step 1.
fn om46_kill(g: &mut dyn Guest, om: u32) {
    let flag = g.read_u8(om);
    g.write_u8(om, flag | 0x10);
    g.write_u8(om.wrapping_add(20), 2);
    g.write_u8(om.wrapping_add(21), 1);
    g.write_u8(om.wrapping_add(22), 0);
    g.write_u8(om.wrapping_add(23), 0);
}

/// `Om46_quit_prog(classOM*)` at 0x3134a0: marks the object for removal
/// and enters the death routine.
pub fn om46_quit_prog(g: &mut dyn Guest, om: u32) {
    om46_kill(g, om);
}

pub fn om46_quit_prog_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    om46_quit_prog(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `om46_die(classOM*)` at 0x3134d0: same as `Om46_quit_prog`.
pub fn om46_die(g: &mut dyn Guest, om: u32) {
    om46_kill(g, om);
}

pub fn om46_die_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    om46_die(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `om46_init(classOM*)` at 0x313a40: enters move step 1, clears
/// `mTimer0` (+0x270) and `mWeight` (+0x304), sets `mFree3` (+0x1b).
pub fn om46_init(g: &mut dyn Guest, om: u32) {
    g.write_u8(om.wrapping_add(20), 1);
    g.write_u8(om.wrapping_add(21), 1);
    g.write_u8(om.wrapping_add(22), 0);
    g.write_u8(om.wrapping_add(23), 0);
    g.write_u16(om.wrapping_add(624), 0);
    g.write_u16(om.wrapping_add(772), 0);
    g.write_u8(om.wrapping_add(27), 1);
}

pub fn om46_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    om46_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
