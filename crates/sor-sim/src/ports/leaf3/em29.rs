//! `em29`: enemy type 0x29 callbacks (stubs in retail).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `em29_emc_preset_func(classEM_CTRLCODE*, int, int, int, int, int)` at
/// 0x314d10. No presets for this enemy: returns 0.
pub fn em29_emc_preset_func(_g: &mut dyn Guest, _code: u32, _args: [i32; 5]) -> i32 {
    0
}

pub fn em29_emc_preset_func_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let args = [
        i[1] as i32,
        i[2] as i32,
        i[3] as i32,
        i[4] as i32,
        i[5] as i32,
    ];
    let r = em29_emc_preset_func(g, i[0] as u32, args);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `em29_move(classEMNPC_EX*)` at 0x314d60. Does nothing.
pub fn em29_move(_g: &mut dyn Guest, _em: u32) {}

pub fn em29_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    em29_move(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
