//! Hand ports of `c_physics` functions the translator could not draft.

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

/// `classPHYSICS` members: the model data (joint count u16 at +0x6a) and
/// the joint array (0xa0 bytes per joint).
const DATA: u32 = 0x0;
const DATA_JNT_NUM: u32 = 0x6a;
const JNT: u32 = 0xc;
const JNT_SIZE: u32 = 0xa0;

/// `classRANDOM` (Mersenne Twister): state table and index.
const RANDOM: u32 = 0x0054_4840;
const RANDOM_INDEX: u32 = 0x0054_5200;
const RANDOM_N: u32 = 0x270;
const NEXT_TABLE: u32 = 0x002b_00e0;
/// The random velocity handed to the vector form.
const JNT_VEL: u32 = 0x0055_8530;
const PRINT: u32 = 0x0012_6f60;
const JNT_ENABLE_MSG: u32 = 0x004a_11a0;
const PHYSICS_JNT_ENABLE_V: u32 = 0x0032_c640;

/// `physics_jnt_enable__12classPHYSICSFUiPff` at `0x32c340` (764 bytes), decomp `c_physics/32c340_physics_jnt_enable.cpp`.
pub fn physics_jnt_enable_32c340(g: &mut dyn Guest, p0: u32, p1: u32, p2: u32, p3: Ps2F32) {
    let r = run_32c340(g, &[sx(p0), sx(p1), sx(p2)], &[p3]);
    let _ = r;
}

pub(super) fn run_32c340(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let arg = |i: usize| int.get(i).copied().unwrap_or(0);
    let scale = float.first().copied().unwrap_or(Ps2F32::ZERO);
    let m = &mut Mem::with_args(g, int, float);
    jnt_enable_scalar(m, arg(0) as u32, arg(1), arg(2), scale);
    (0, Ps2F32::ZERO)
}

fn jnt_num(m: &mut Mem<'_>, this: u32) -> u64 {
    let data = m.r_u32(this.wrapping_add(DATA));
    u64::from(m.r_u16(data.wrapping_add(DATA_JNT_NUM)))
}

/// The next tempered Mersenne Twister output.
fn random(m: &mut Mem<'_>) -> u32 {
    if m.r_u32(RANDOM_INDEX) >= RANDOM_N {
        m.call(NEXT_TABLE, &[sx(RANDOM)], &[]);
    }
    let i = m.r_u32(RANDOM_INDEX);
    m.w_u32(RANDOM_INDEX, i.wrapping_add(1));
    let mut y = m.r_u32(RANDOM.wrapping_add(i << 2));
    y ^= y >> 11;
    y ^= (y << 7) & 0x9d2c_5680;
    y ^= (y << 15) & 0xefc6_0000;
    y ^ (y >> 18)
}

/// `scale * 0.00125 * ((r & 0x4000) - 8191)` for a fresh random `r`.
fn random_component(m: &mut Mem<'_>, scale: Ps2F32) -> Ps2F32 {
    let r = random(m) & 0x4000;
    let centred = Ps2F32::from_i32(r as i32) - Ps2F32::from_bits(0x45ff_6000);
    scale * (Ps2F32::from_bits(0x3aa3_d70a) * centred)
}

fn jnt_enable_scalar(m: &mut Mem<'_>, this: u32, jnt: u64, pos: u64, scale: Ps2F32) {
    if jnt >= jnt_num(m, this) {
        return;
    }
    for i in 0..3 {
        let v = random_component(m, scale);
        m.w_f32(JNT_VEL + 4 * i, v);
    }
    m.call(
        PHYSICS_JNT_ENABLE_V,
        &[sx(this), jnt, pos, sx(JNT_VEL)],
        &[],
    );
}

/// `physics_jnt_enable__12classPHYSICSFUiPfPf` at `0x32c640` (188 bytes), decomp `c_physics/32c640_physics_jnt_enable.cpp`.
pub fn physics_jnt_enable_32c640(g: &mut dyn Guest, p0: u32, p1: u32, p2: u32, p3: u32) {
    let r = run_32c640(g, &[sx(p0), sx(p1), sx(p2), sx(p3)], &[]);
    let _ = r;
}

pub(super) fn run_32c640(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let arg = |i: usize| int.get(i).copied().unwrap_or(0);
    let m = &mut Mem::with_args(g, int, float);
    jnt_enable_vector(m, arg(0) as u32, arg(1), arg(2) as u32, arg(3) as u32);
    (0, Ps2F32::ZERO)
}

fn jnt_enable_vector(m: &mut Mem<'_>, this: u32, jnt: u64, pos: u32, vel: u32) {
    if jnt >= jnt_num(m, this) {
        return;
    }
    m.call(PRINT, &[sx(JNT_ENABLE_MSG)], &[]);
    let arr = m.r_u32(this.wrapping_add(JNT));
    let j = arr.wrapping_add((jnt as u32).wrapping_mul(JNT_SIZE));
    m.w_u8(j, 1);
    m.w_u8(j.wrapping_add(3), 1);
    m.w_u8(j.wrapping_add(1), 0);
    m.w_u8(j.wrapping_add(2), 0);
    m.w_u32(j.wrapping_add(0x7c), 0);
    m.w_u16(j.wrapping_add(0x90), 0);
    m.w_u16(j.wrapping_add(0x92), 0);
    // Position and velocity as whole quadwords, w cleared to 0.0.
    let p = m.r_u128(pos);
    m.w_u128(j.wrapping_add(0x40), p);
    m.w_u32(j.wrapping_add(0x4c), 0);
    let v = m.r_u128(vel);
    m.w_u128(j.wrapping_add(0x50), v);
    m.w_u32(j.wrapping_add(0x5c), 0);
}
