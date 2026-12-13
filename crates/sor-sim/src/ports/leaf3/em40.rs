//! `em40`: enemy type 40.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `em40_emc_preset_func(classEM_CTRLCODE*, int, int, int, int, int)` at 0x337f50.
///
/// Controller-code preset hook; this enemy has none, so it returns 0.
pub fn em40_emc_preset_func(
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

pub fn em40_emc_preset_func_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = em40_emc_preset_func(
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

/// `em40_calc_trajectory(float*, float*, float*, int, float, float, float)` at 0x336b40.
///
/// Computes a lob from `from` to `to` over `frames` frames: the horizontal
/// distance is clamped to `[min_dist, max_dist]`, `out[2]` = distance per
/// frame, `out[0]` = 0, and `out[1]` = the initial vertical speed
/// `(from.y - to.y) / t + gravity * t / 2` with `t` = distance / speed
/// (or the per-frame distance itself when any of those is zero).
#[allow(clippy::too_many_arguments)] // matches the original signature
pub fn em40_calc_trajectory(
    g: &mut dyn Guest,
    out: u32,
    from: u32,
    to: u32,
    frames: i32,
    gravity: Ps2F32,
    min_dist: Ps2F32,
    max_dist: Ps2F32,
) {
    let tz = g.read_f32(to.wrapping_add(8));
    let fz = g.read_f32(from.wrapping_add(8));
    let tx = g.read_f32(to);
    let fx = g.read_f32(from);
    let dz = tz - fz;
    let dx = tx - fx;
    let acc = dz * dz;
    let mut dist = dx.mul_add(dx, acc).sqrt();
    if dist.ps2_lt(min_dist) {
        dist = min_dist;
    }
    if !dist.ps2_le(max_dist) {
        dist = max_dist;
    }
    g.write_u32(out, 0);
    let zero = Ps2F32::ZERO;
    let speed = dist / Ps2F32::from_i32(frames);
    g.write_f32(out.wrapping_add(8), speed);
    if zero.ps2_eq(speed) || zero.ps2_eq(dist) {
        g.write_f32(out.wrapping_add(4), speed);
        return;
    }
    let t = dist / speed;
    if zero.ps2_eq(t) {
        g.write_f32(out.wrapping_add(4), speed);
        return;
    }
    let fy = g.read_f32(from.wrapping_add(4));
    let ty = g.read_f32(to.wrapping_add(4));
    let gt = gravity * t;
    let dy = (fy - ty) / t;
    let half = gt / Ps2F32::from_bits(0x4000_0000);
    g.write_f32(out.wrapping_add(4), dy + half);
}

pub fn em40_calc_trajectory_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    em40_calc_trajectory(
        g,
        i[0] as u32,
        i[1] as u32,
        i[2] as u32,
        i[3] as i32,
        f[0],
        f[1],
        f[2],
    );
    (0, Ps2F32::ZERO)
}
