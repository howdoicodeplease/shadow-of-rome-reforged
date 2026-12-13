//! `em03`: enemy type 03.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `em03_emc_preset_func(classEM_CTRLCODE*, int, int, int, int, int)` at
/// 0x34d060: no presets for this enemy; returns 0.
pub fn em03_emc_preset_func(
    _g: &mut dyn Guest,
    _code: u32,
    _a: i32,
    _b: i32,
    _c: i32,
    _d: i32,
    _e: i32,
) -> i32 {
    0
}

pub fn em03_emc_preset_func_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = em03_emc_preset_func(
        g,
        i[0] as u32,
        i[1] as i32,
        i[2] as i32,
        i[3] as i32,
        i[4] as i32,
        i[5] as i32,
    );
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `em03_play_mot(classEMNPC_EX*, int)` at 0x34ef10.
///
/// When motion 222 starts on an enemy of kind 53 (byte +2), sets byte
/// +0x4c9 to 49. Motion 167 and every other motion change nothing.
pub fn em03_play_mot(g: &mut dyn Guest, em: u32, mot: i32) {
    if mot == 222 && g.read_u8(em.wrapping_add(2)) == 53 {
        g.write_u8(em.wrapping_add(0x4c9), 49);
    }
}

pub fn em03_play_mot_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em03_play_mot(g, i[0] as u32, i[1] as i32);
    (0, Ps2F32::ZERO)
}
