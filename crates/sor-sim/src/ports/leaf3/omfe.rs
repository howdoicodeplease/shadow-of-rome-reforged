//! `omfe`: object model type "fe" (`classOM`), an inert object.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `omfe_free(classOM*)` at 0x334760.
///
/// Release hook: nothing to free.
pub fn omfe_free(_g: &mut dyn Guest, _om: u32) {}

pub fn omfe_free_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    omfe_free(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `omfe_move(classOM*)` at 0x334770.
///
/// Per-frame update: when the sub-routine `mRno1` is 2 it restarts as
/// routine 2,1,0,0; steps 0 and 1 do nothing.
pub fn omfe_move(g: &mut dyn Guest, om: u32) {
    if g.read_u8(om.wrapping_add(21)) == 2 {
        g.write_u8(om.wrapping_add(20), 2);
        g.write_u8(om.wrapping_add(21), 1);
        g.write_u8(om.wrapping_add(22), 0);
        g.write_u8(om.wrapping_add(23), 0);
    }
}

pub fn omfe_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    omfe_move(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `omfe_init(classOM*)` at 0x3347c0.
///
/// Starts the object: routine 1,0,0,0 and `mTimer0` (+0x270) = 0.
pub fn omfe_init(g: &mut dyn Guest, om: u32) {
    g.write_u8(om.wrapping_add(20), 1);
    g.write_u8(om.wrapping_add(21), 0);
    g.write_u8(om.wrapping_add(22), 0);
    g.write_u8(om.wrapping_add(23), 0);
    g.write_u16(om.wrapping_add(624), 0);
}

pub fn omfe_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    omfe_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
