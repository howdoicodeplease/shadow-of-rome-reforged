//! Draft translations of `area0c9` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `area0c9_prog` at `0x3de650` (192 bytes), from `area0c9/3de650_area0c9_prog.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn area0c9_prog_3de650(g: &mut dyn Guest, p: u32, a1: i32) {
    let mut m = Mem::new(g);
    area0c9_prog_3de650_body(&mut m, p, a1)
}

fn area0c9_prog_3de650_body(m: &mut Mem<'_>, mut p: u32, mut a1: i32) {
    if (a1 == 0i32) {
        {
            let __t1: u32 = p;
            let __t2: i32 = a1;
            {
                let _ = m.call(0x3de450, &[rt::sx(__t1), __t2 as i64 as u64], &[]);
            }
        };
        return;
    }
    's0: {
        match (m.r_i16(0x4be2e0u32) as i32) {
            1i32 => {
                if ({
                    let __t3: u32 = 0x4e7ce0u32;
                    let __t4: i32 = 1i32;
                    (m.call(0x1d3340, &[rt::sx(__t3), __t4 as i64 as u64], &[]).0 as i32)
                } == {
                    let __t5: u32 = 0x4e7ce0u32;
                    let __t6: i32 = 1i32;
                    (m.call(0x1d3490, &[rt::sx(__t5), __t6 as i64 as u64], &[]).0 as i32)
                }) {
                    {
                        let __t7: u8 = 1u8;
                        {
                            let _ = m.call(0x229d50, &[__t7 as u64], &[]);
                        }
                    };
                    {
                        let __a = 0x4ea16cu32;
                        let __v = (m.r_u32(0x4ea16cu32) | 0x8000u32);
                        m.w_u32(__a, __v);
                    }
                } else {
                    {
                        let __t8: i32 = a1;
                        {
                            let _ = m.call(0x3ddbf0, &[__t8 as i64 as u64], &[]);
                        }
                    };
                }
                {
                    let __t9: u32 = p;
                    {
                        let _ = m.call(0x3ddfa0, &[rt::sx(__t9)], &[]);
                    }
                };
            }
            _ => {}
        }
    }
}

pub(super) fn run_3de650(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        area0c9_prog_3de650_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}
