//! `em07`: enemy type 07.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `em07_emc_preset_func(classEM_CTRLCODE*, int, int, int, int, int)` at
/// 0x2e9470: no presets for this enemy; returns 0.
pub fn em07_emc_preset_func(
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

pub fn em07_emc_preset_func_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = em07_emc_preset_func(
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

/// `em07_move(classEMNPC_EX*)` at 0x2e9750: does nothing.
pub fn em07_move(_g: &mut dyn Guest, _em: u32) {}

pub fn em07_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em07_move(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
