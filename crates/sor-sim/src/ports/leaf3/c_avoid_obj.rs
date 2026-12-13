//! `c_avoid_obj`: `classAVOID_OBJ`, an obstacle that characters steer around.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classAVOID_OBJ::form_set(int, float, float, float)` at 0x328bd0.
///
/// Sets the obstacle's shape kind (+5) and its three extents (+0x50..+0x58),
/// then enables it (+4 = 1).
pub fn avoid_obj_form_set(
    g: &mut dyn Guest,
    obj: u32,
    form: i32,
    sx: Ps2F32,
    sy: Ps2F32,
    sz: Ps2F32,
) {
    g.write_u8(obj.wrapping_add(5), form as u8);
    g.write_f32(obj.wrapping_add(80), sx);
    g.write_f32(obj.wrapping_add(84), sy);
    g.write_f32(obj.wrapping_add(88), sz);
    g.write_u8(obj.wrapping_add(4), 1);
}

pub fn avoid_obj_form_set_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    avoid_obj_form_set(g, i[0] as u32, i[1] as i32, f[0], f[1], f[2]);
    (0, Ps2F32::ZERO)
}

/// `classAVOID_OBJ::init(classOBJ_MODEL*)` at 0x328bf0.
///
/// Attaches the obstacle to `model` and clears its enable flag, shape kind
/// and the fields at +0x60 (word) and +0x64 (half).
pub fn avoid_obj_init(g: &mut dyn Guest, obj: u32, model: u32) {
    g.write_u32(obj, model);
    g.write_u8(obj.wrapping_add(4), 0);
    g.write_u8(obj.wrapping_add(5), 0);
    g.write_u32(obj.wrapping_add(96), 0);
    g.write_u16(obj.wrapping_add(100), 0);
}

pub fn avoid_obj_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    avoid_obj_init(g, i[0] as u32, i[1] as u32);
    (0, Ps2F32::ZERO)
}
