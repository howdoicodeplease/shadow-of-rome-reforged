//! Draft translations of `area08b` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `area08b_main` at `0x40b9e0` (360 bytes), from `area08b/40b9e0_area08b_main.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area08b_main_40b9e0(g: &mut dyn Guest, _arg0: u32) {
    let mut m = Mem::new(g);
    area08b_main_40b9e0_body(&mut m, _arg0)
}

fn area08b_main_40b9e0_body(m: &mut Mem<'_>, mut _arg0: u32) {
    's0: {
        match (m.r_i16(0x4be2e0u32) as i32) {
            1i32 => {
                area08b_main_40b9e0__area08b_clear_check(m);
            }
            3i32 => {
                area08b_main_40b9e0__area08b_clear_check(m);
            }
            _ => {}
        }
    }
}

fn area08b_main_40b9e0__area08b_clear_check(m: &mut Mem<'_>) {
    if ({
        let __t1: u32 = 0x4e7ce0u32;
        let __t2: i32 = 1i32;
        (m.call(0x1d3340, &[rt::sx(__t1), __t2 as i64 as u64], &[]).0 as i32)
    } == {
        let __t3: u32 = 0x4e7ce0u32;
        let __t4: i32 = 1i32;
        (m.call(0x1d3490, &[rt::sx(__t3), __t4 as i64 as u64], &[]).0 as i32)
    }) {
        if (({
            let __a = ({
                let __t5: u32 = 0x4e69e0u32;
                let __t6: i32 = 0i32;
                let __t7: u32 = 0x0u32;
                (m.call(
                    0x16e300,
                    &[rt::sx(__t5), __t6 as i64 as u64, rt::sx(__t7)],
                    &[],
                )
                .0 as u32)
            })
            .wrapping_add(0x6c3 /* classPL_WORK::m6c3 */);
            m.r_u8(__a)
        } as i32)
            == 0i32)
        {
            {
                let __t8: u32 = 0x551c00u32;
                let __t9: i32 = 17i32;
                let __t10: i32 = 1i32;
                {
                    let _ = m.call(
                        0x2f1520,
                        &[rt::sx(__t8), __t9 as i64 as u64, __t10 as i64 as u64],
                        &[],
                    );
                }
            };
        }
        m.w_u8(0x4c8a58u32, 0u8);
        {
            let __a = 0x4ea16cu32;
            let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
            m.w_u32(__a, __v);
        }
        {
            let _ = m.call(0x201460, &[], &[]);
        };
        {
            let __t11: u8 = 1u8;
            {
                let _ = m.call(0x229d50, &[__t11 as u64], &[]);
            }
        };
    }
    {
        let __t12: u32 = 0x55f830u32;
        let __t13: i32 = 0i32;
        {
            let _ = m.call(0x36e540, &[rt::sx(__t12), __t13 as i64 as u64], &[]);
        }
    };
}

pub(super) fn run_40b9e0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area08b_main_40b9e0_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

/// `area08b_prog` at `0x40bd50` (52 bytes), from `area08b/40bd50_area08b_prog.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area08b_prog_40bd50(g: &mut dyn Guest, pArea: u32, rno: i32) {
    let mut m = Mem::new(g);
    area08b_prog_40bd50_body(&mut m, pArea, rno)
}

fn area08b_prog_40bd50_body(m: &mut Mem<'_>, mut pArea: u32, mut rno: i32) {
    if (rno == 0i32) {
        {
            let __t1: u32 = pArea;
            {
                let _ = m.call(0x40bb50, &[rt::sx(__t1)], &[]);
            }
        };
    } else {
        let _ = {
            let __t2: i32 = (pArea as i32);
            (m.call(0x40b9e0, &[__t2 as i64 as u64], &[]).0 as i32)
        };
    }
    return;
}

pub(super) fn run_40bd50(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area08b_prog_40bd50_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}
