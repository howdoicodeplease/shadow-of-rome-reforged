//! `c_motion_spline` functions on the boot path (drafts from `tools/decomp2rs`, verified by port-check).

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}


/// `ik_world_calc__18classMOTION_SPLINEFv` at `0x23fb80` (340 bytes), from `c_motion_spline/23fb80_ik_world_calc.c`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn ik_world_calc__18classmotion_splinefv_23fb80(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    ik_world_calc__18classmotion_splinefv_23fb80_body(&mut m, this)
}

fn ik_world_calc__18classmotion_splinefv_23fb80_body(m: &mut Mem<'_>, mut this: u32) {
    let mut new_var: u32 = 0u32;
    let mut pSmw: u32 = 0u32;
    let mut new_var2: u32 = 0u32;
    let mut i: u32 = 0u32;
    let mut dst: u32 = 0u32;
    let mut src: u32 = 0u32;
    let mut j: u32 = 0u32;
    let mut pWork: u32 = 0u32;
    i = 0u32;
    'l0: loop {
        m.step();
        if !((i < (m.r_u8(this.wrapping_add(0x1f4 /* classMOTION_SPLINE::m1f4 */)) as u32))) {
            break;
        }
        'c0: {
            pSmw = (m.r_u32(this.wrapping_add(0x1d0 /* classMOTION_SPLINE::m1d0 */))).wrapping_add(i.wrapping_mul(0x330));
            if !((m.r_u32(pSmw.wrapping_add(0x2dc /* SPLINE_MOTION_WORK::m2dc */)) & 8u32) != 0) {
                break 'c0;
            }
            new_var = this.wrapping_add((m.r_u32(pSmw.wrapping_add(0x2dc /* SPLINE_MOTION_WORK::m2dc */)) & 1u32).wrapping_shl(6u32));
            {
                dst = ({ let __a = 0x4b0d70u32.wrapping_add(((m.r_u32(pSmw.wrapping_add(0x2dc /* SPLINE_MOTION_WORK::m2dc */)) & 2u32).wrapping_shr(1u32)).wrapping_mul(4)); m.r_u32(__a) } as u32).wrapping_add((m.r_u8(this.wrapping_add(0x1f6 /* classMOTION_SPLINE::m1f6 */)) as u32).wrapping_shl(6u32));
                src = new_var.wrapping_add(0xc0);
                {
                    let __t1: u32 = dst;
                    let __t2: u32 = src;
                    ik_world_calc__18classmotion_splinefv_23fb80__scevu0copymatrix(m, __t1, __t2)
                };
            }
            {
                j = 0u32;
                'l1: loop {
                    m.step();
                    if !((j < (m.r_u8(this.wrapping_add(0x1f5 /* classMOTION_SPLINE::m1f5 */)) as u32))) {
                        break;
                    }
                    'c1: {
                        if !(({ let __a = ((m.r_u32(pSmw.wrapping_add(0x2c0 /* SPLINE_MOTION_WORK::m2c0 */))).wrapping_add(j.wrapping_mul(0x100))).wrapping_add(0xe0 /* IK_WORK::mE0 */); m.r_u32(__a) } & 1u32) != 0) {
                            break 'c1;
                        }
                        new_var2 = this;
                        {
                            let __t3: u32 = this;
                            let __t4: u32 = (m.r_u32(new_var2.wrapping_add(0x1d4 /* classMOTION_SPLINE::m1d4 */))).wrapping_add(j.wrapping_mul(0x70));
                            let __t5: u32 = (m.r_u32(pSmw.wrapping_add(0x2c0 /* SPLINE_MOTION_WORK::m2c0 */))).wrapping_add(j.wrapping_mul(0x100));
                            let __t6: u32 = ({ let __a = 0x4b0d70u32.wrapping_add(((m.r_u32(pSmw.wrapping_add(0x2dc /* SPLINE_MOTION_WORK::m2dc */)) & 2u32).wrapping_shr(1u32)).wrapping_mul(4)); m.r_u32(__a) } as u32);
                            {
                            let _ = m.call(0x23fce0, &[rt::sx(__t3), rt::sx(__t4), rt::sx(__t5), rt::sx(__t6)], &[]);
                        }
                        };
                    }
                    j = j.wrapping_add(1u32);
                }
            }
        }
        i = i.wrapping_add(1u32);
    }
}

/// `sceVu0CopyMatrix`: retail inline assembly, ported in `vu0lib`.
fn ik_world_calc__18classmotion_splinefv_23fb80__scevu0copymatrix(m: &mut Mem<'_>, p0: u32, p1: u32) {
    crate::vu0lib::vu0_copy_matrix(m, p0, p1)
}

pub(super) fn run_23fb80(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        ik_world_calc__18classmotion_splinefv_23fb80_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

