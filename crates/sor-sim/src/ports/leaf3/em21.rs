//! `em21`: enemy type 21.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `em21_emc_preset_func(classEM_CTRLCODE*, int, int, int, int, int)` at 0x3334b0.
///
/// Controller-code preset hook; this enemy has none, so it returns 0.
pub fn em21_emc_preset_func(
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

pub fn em21_emc_preset_func_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = em21_emc_preset_func(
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
