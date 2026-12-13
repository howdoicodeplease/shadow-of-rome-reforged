//! `emc_env_func`: environment accessors of `classEM_CONTROLLER`.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `Emc_env_life_max_set(classEM_CONTROLLER*, int)` at 0x293540.
///
/// Writes `life` to both halves of the max-life pair of whichever body the
/// controller drives (state byte 0x63c: 0 = NPC at +0x40, 1 = player at
/// +0x380). Returns 0.
pub fn emc_env_life_max_set(g: &mut dyn Guest, ctrl: u32, life: u32) -> i32 {
    let state = g.read_i8(ctrl + 0x63c);
    if state == 1 {
        let p = g.read_u32(ctrl + 0x640);
        g.write_u16(p.wrapping_add(0x382), life as u16);
        g.write_u16(p.wrapping_add(0x380), life as u16);
    } else if state == 0 {
        let q = g.read_u32(ctrl + 0x640);
        g.write_u16(q.wrapping_add(0x42), life as u16);
        g.write_u16(q.wrapping_add(0x40), life as u16);
    }
    0
}

pub fn emc_env_life_max_set_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = emc_env_life_max_set(g, i[0] as u32, i[1] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `Emc_env_life_max_get(classEM_CONTROLLER*)` at 0x293590.
///
/// Returns the max life of the driven body (NPC +0x40, player +0x380), or 0
/// when the controller drives neither.
pub fn emc_env_life_max_get(g: &mut dyn Guest, ctrl: u32) -> i32 {
    match g.read_i8(ctrl.wrapping_add(0x63c)) {
        0 => {
            let p = g.read_u32(ctrl.wrapping_add(0x640));
            g.read_i16(p.wrapping_add(0x40)) as i32
        }
        1 => {
            let p = g.read_u32(ctrl.wrapping_add(0x640));
            g.read_i16(p.wrapping_add(0x380)) as i32
        }
        _ => 0,
    }
}

pub fn emc_env_life_max_get_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = emc_env_life_max_get(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `Emc_env_life_set(classEM_CONTROLLER*, int)` at 0x2935e0.
///
/// Sets the current life of the driven body (NPC +0x42, player +0x382),
/// clamped to its max life. Returns 0.
pub fn emc_env_life_set(g: &mut dyn Guest, ctrl: u32, life: i32) -> i32 {
    let off = match g.read_i8(ctrl.wrapping_add(0x63c)) {
        0 => 0x40,
        1 => 0x380,
        _ => return 0,
    };
    let p = g.read_u32(ctrl.wrapping_add(0x640));
    let max = g.read_i16(p.wrapping_add(off)) as i32;
    let life = if max < life { max } else { life };
    g.write_u16(p.wrapping_add(off + 2), life as u16);
    0
}

pub fn emc_env_life_set_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = emc_env_life_set(g, i[0] as u32, i[1] as i32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `Emc_env_life_get(classEM_CONTROLLER*)` at 0x293650.
///
/// Returns the current life of the driven body (NPC +0x42, player +0x382),
/// or 0 when the controller drives neither.
pub fn emc_env_life_get(g: &mut dyn Guest, ctrl: u32) -> i32 {
    match g.read_i8(ctrl.wrapping_add(0x63c)) {
        0 => {
            let p = g.read_u32(ctrl.wrapping_add(0x640));
            g.read_i16(p.wrapping_add(0x42)) as i32
        }
        1 => {
            let p = g.read_u32(ctrl.wrapping_add(0x640));
            g.read_i16(p.wrapping_add(0x382)) as i32
        }
        _ => 0,
    }
}

pub fn emc_env_life_get_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = emc_env_life_get(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `Emc_env_dir_get(classEM_CONTROLLER*)` at 0x2936a0.
///
/// Returns the facing angle of the driven body (NPC +0x60, player +0xb2),
/// or 0 when the controller drives neither.
pub fn emc_env_dir_get(g: &mut dyn Guest, ctrl: u32) -> i32 {
    match g.read_i8(ctrl.wrapping_add(0x63c)) {
        0 => {
            let p = g.read_u32(ctrl.wrapping_add(0x640));
            g.read_i16(p.wrapping_add(0x60)) as i32
        }
        1 => {
            let p = g.read_u32(ctrl.wrapping_add(0x640));
            g.read_i16(p.wrapping_add(0xb2)) as i32
        }
        _ => 0,
    }
}

pub fn emc_env_dir_get_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = emc_env_dir_get(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `Emc_env_pos_get(classEM_CONTROLLER*, float*)` at 0x2936f0.
///
/// Copies the driven body's position vector (NPC +0x50, player +0x90) to
/// `pos` with one quadword load/store (`lq`/`sq` ignore the low 4 address
/// bits). Returns 0.
pub fn emc_env_pos_get(g: &mut dyn Guest, ctrl: u32, pos: u32) -> i32 {
    let off = match g.read_i8(ctrl.wrapping_add(0x63c)) {
        0 => 80,
        1 => 144,
        _ => return 0,
    };
    let p = g.read_u32(ctrl.wrapping_add(0x640));
    let v = g.read_u128(p.wrapping_add(off) & !15);
    g.write_u128(pos & !15, v);
    0
}

pub fn emc_env_pos_get_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = emc_env_pos_get(g, i[0] as u32, i[1] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}
