//! `om40`: object 0x40, a breakable item whose broken state is remembered
//! in the global object-flag bitmap.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `DAT_005524c4`: bitmap of objects already destroyed, indexed by an
/// object's `mFree0` id (+0x18).
const OBJ_DONE_BITS: u32 = 0x55_24c4;

/// `Om40_quit_prog(classOM*)` at 0x30e530: nothing to do.
pub fn om40_quit_prog(_g: &mut dyn Guest, _om: u32) {}

pub fn om40_quit_prog_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    om40_quit_prog(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `om40_die(classOM*)` at 0x30e540: enters the death routine, step 1.
pub fn om40_die(g: &mut dyn Guest, om: u32) {
    g.write_u8(om.wrapping_add(20), 2);
    g.write_u8(om.wrapping_add(21), 1);
    g.write_u8(om.wrapping_add(22), 0);
    g.write_u8(om.wrapping_add(23), 0);
}

pub fn om40_die_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    om40_die(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `om40_move(classOM*)` at 0x30e560.
///
/// In step 0, once the object was hit (`mCheck_kind_no` bit 0 at +0x5a1
/// and `mCheck_model_no` bits 0-1 at +0x5a0), records its id in the
/// destroyed bitmap (id 0 is never recorded) and switches to the death
/// routine. Always advances `mTimer0` (+0x270).
pub fn om40_move(g: &mut dyn Guest, om: u32) {
    if g.read_u8(om.wrapping_add(22)) == 0
        && g.read_u8(om.wrapping_add(1441)) & 1 != 0
        && g.read_u8(om.wrapping_add(1440)) & 3 != 0
    {
        let id = g.read_u8(om.wrapping_add(24)) as u32;
        if id != 0 {
            let word = OBJ_DONE_BITS.wrapping_add((id >> 5) << 2);
            let v = g.read_u32(word);
            g.write_u32(word, v | (1 << (id & 0x1f)));
        }
        g.write_u8(om.wrapping_add(20), 2);
        g.write_u8(om.wrapping_add(21), 0);
        g.write_u8(om.wrapping_add(22), 0);
        g.write_u8(om.wrapping_add(23), 0);
    }
    let t = g.read_i16(om.wrapping_add(624));
    g.write_u16(om.wrapping_add(624), t.wrapping_add(1) as u16);
}

pub fn om40_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    om40_move(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `om40_init(classOM*)` at 0x30e600.
///
/// Enters move step 1, unless the object's id is already in the destroyed
/// bitmap, in which case it goes straight to the death routine. Clears
/// `mTimer0` (+0x270) and `mWeight` (+0x304).
pub fn om40_init(g: &mut dyn Guest, om: u32) {
    g.write_u8(om.wrapping_add(20), 1);
    g.write_u8(om.wrapping_add(21), 1);
    g.write_u8(om.wrapping_add(22), 0);
    g.write_u8(om.wrapping_add(23), 0);
    let id = g.read_u8(om.wrapping_add(24)) as u32;
    let word = g.read_u32(OBJ_DONE_BITS.wrapping_add((id >> 5) << 2));
    if word & (1 << (id & 0x1f)) != 0 {
        g.write_u8(om.wrapping_add(20), 2);
        g.write_u8(om.wrapping_add(21), 0);
        g.write_u8(om.wrapping_add(22), 0);
        g.write_u8(om.wrapping_add(23), 0);
    }
    g.write_u16(om.wrapping_add(624), 0);
    g.write_u16(om.wrapping_add(772), 0);
}

pub fn om40_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    om40_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
