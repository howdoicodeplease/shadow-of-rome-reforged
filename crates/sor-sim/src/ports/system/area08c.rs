//! Draft translations of `area08c` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `area08c_prog` at `0x3d0580` (216 bytes), from `area08c/3d0580_area08c_prog.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area08c_prog_3d0580(g: &mut dyn Guest, p: u32, a1: i32) {
    let mut m = Mem::new(g);
    area08c_prog_3d0580_body(&mut m, p, a1)
}

fn area08c_prog_3d0580_body(m: &mut Mem<'_>, mut p: u32, mut a1: i32) {
    if (a1 == 0i32) {
        {
            let __t1: u32 = p;
            {
                let _ = m.call(0x3d03d0, &[rt::sx(__t1)], &[]);
            }
        };
        return;
    }
    's0: {
        match (m.r_i16(0x4be2e0u32) as i32) {
            0i32 => {
                {
                    let __t2: u32 = 0x4fe920u32;
                    {
                        let _ = m.call(0x1fca30, &[rt::sx(__t2)], &[]);
                    }
                };
                if ({
                    let __t3: u32 = 0x4e7ce0u32;
                    let __t4: i32 = 1i32;
                    (m.call(0x1d3340, &[rt::sx(__t3), __t4 as i64 as u64], &[]).0 as i32)
                } != {
                    let __t5: u32 = 0x4e7ce0u32;
                    let __t6: i32 = 1i32;
                    (m.call(0x1d3490, &[rt::sx(__t5), __t6 as i64 as u64], &[]).0 as i32)
                }) {
                    break 's0;
                }
                if (({
                    let __a = ({
                        let __t7: u32 = 0x4e69e0u32;
                        let __t8: i32 = 0i32;
                        let __t9: u32 = 0x0u32;
                        (m.call(
                            0x16e300,
                            &[rt::sx(__t7), __t8 as i64 as u64, rt::sx(__t9)],
                            &[],
                        )
                        .0 as u32)
                    })
                    .wrapping_add(0x6c3);
                    m.r_u8(__a)
                } as i32)
                    == 0i32)
                {
                    {
                        let __t10: u32 = 0x551c00u32;
                        let __t11: i32 = 17i32;
                        let __t12: i32 = 1i32;
                        {
                            let _ = m.call(
                                0x2f1520,
                                &[rt::sx(__t10), __t11 as i64 as u64, __t12 as i64 as u64],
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
                    let __t13: u8 = 1u8;
                    {
                        let _ = m.call(0x229d50, &[__t13 as u64], &[]);
                    }
                };
            }
            _ => {}
        }
    }
}

pub(super) fn run_3d0580(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area08c_prog_3d0580_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}
