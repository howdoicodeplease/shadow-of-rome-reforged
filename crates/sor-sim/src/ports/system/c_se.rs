//! Draft translations of `c_se` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `set_vch_keyoff` at `0x2297c0` (32 bytes), from `c_se/set_vch_keyoff.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn set_vch_keyoff_2297c0(g: &mut dyn Guest, unused: u32, a: u32, b: u32) -> i32 {
    let mut m = Mem::new(g);
    set_vch_keyoff_2297c0_body(&mut m, unused, a, b)
}

fn set_vch_keyoff_2297c0_body(m: &mut Mem<'_>, mut unused: u32, mut a: u32, mut b: u32) -> i32 {
    m.w_u32(0x4c8cccu32, b);
    m.w_u32(0x4c8cc8u32, a);
    return {
        let __t1: u32 = 0x320000u32;
        let __t2: u32 = 0x4c8cc0u32;
        let __t3: u32 = b;
        (m.call(0x148da0, &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3)], &[])
            .0 as i32)
    };
}

pub(super) fn run_2297c0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(set_vch_keyoff_2297c0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

/// `set_dsp_condition` at `0x2297e0` (32 bytes), from `c_se/set_dsp_condition.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn set_dsp_condition_2297e0(g: &mut dyn Guest, unused: u32, a: u32, b: u32) -> i32 {
    let mut m = Mem::new(g);
    set_dsp_condition_2297e0_body(&mut m, unused, a, b)
}

fn set_dsp_condition_2297e0_body(m: &mut Mem<'_>, mut unused: u32, mut a: u32, mut b: u32) -> i32 {
    m.w_u32(0x4c8cccu32, b);
    m.w_u32(0x4c8cc8u32, a);
    return {
        let __t1: u32 = 0x330000u32;
        let __t2: u32 = 0x4c8cc0u32;
        let __t3: u32 = b;
        (m.call(0x148da0, &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3)], &[])
            .0 as i32)
    };
}

pub(super) fn run_2297e0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(set_dsp_condition_2297e0_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

/// `set_sevoicech` at `0x229800` (32 bytes), from `c_se/set_sevoicech.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn set_sevoicech_229800(g: &mut dyn Guest, unused: u32, a: u32, b: u32) -> i32 {
    let mut m = Mem::new(g);
    set_sevoicech_229800_body(&mut m, unused, a, b)
}

fn set_sevoicech_229800_body(m: &mut Mem<'_>, mut unused: u32, mut a: u32, mut b: u32) -> i32 {
    m.w_u32(0x4c8cccu32, b);
    m.w_u32(0x4c8cc8u32, a);
    return {
        let __t1: u32 = 0x60000u32;
        let __t2: u32 = 0x4c8cc0u32;
        let __t3: u32 = b;
        (m.call(0x148830, &[rt::sx(__t1), rt::sx(__t2), rt::sx(__t3)], &[])
            .0 as i32)
    };
}

pub(super) fn run_229800(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(set_sevoicech_229800_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as u32,
            rt_arg(int, 2) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

/// `set_outputmode` at `0x229820` (104 bytes), from `c_se/set_outputmode.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn set_outputmode_229820(g: &mut dyn Guest, self_: u32, mode: i32) -> i32 {
    let mut m = Mem::new(g);
    set_outputmode_229820_body(&mut m, self_, mode)
}

fn set_outputmode_229820_body(m: &mut Mem<'_>, mut self_: u32, mut mode: i32) -> i32 {
    m.w_u8(self_.wrapping_add(0x3174), (mode as u8));
    's0: {
        match mode {
            0i32 => {
                m.w_u32(0x4c8cc8u32, 0u32);
            }
            1i32 => {
                m.w_u32(0x4c8cc8u32, 1u32);
            }
            2i32 => {
                m.w_u32(0x4c8cc8u32, 1u32);
            }
            _ => {}
        }
    }
    return {
        let __t1: u32 = 0x150000u32;
        let __t2: u32 = 0x4c8cc0u32;
        (m.call(0x148830, &[rt::sx(__t1), rt::sx(__t2)], &[]).0 as i32)
    };
}

pub(super) fn run_229820(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(set_outputmode_229820_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}

/// `set_bgm_volume` at `0x2f7460` (56 bytes), from `c_se/set_bgm_volume.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn set_bgm_volume_2f7460(g: &mut dyn Guest, unused: i32, volume: u32) -> i32 {
    let mut m = Mem::new(g);
    set_bgm_volume_2f7460_body(&mut m, unused, volume)
}

fn set_bgm_volume_2f7460_body(m: &mut Mem<'_>, mut unused: i32, mut volume: u32) -> i32 {
    let mut scaled: i32 = 0i32;
    scaled = ((volume & 255u32) as i32).wrapping_mul(0x7fffi32);
    return {
        let __t1: i32 = ((rt::div_s32(scaled, 100i32) as u16) as i32);
        (m.call(0x27da90, &[__t1 as i64 as u64], &[]).0 as i32)
    };
}

pub(super) fn run_2f7460(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(set_bgm_volume_2f7460_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as i32,
            rt_arg(int, 1) as u32,
        ) as u32),
        Ps2F32::ZERO,
    )
}
