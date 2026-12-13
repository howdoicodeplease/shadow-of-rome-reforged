//! Draft translations of `c_map` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classMAP::data_load` at `0x2fda40` (208 bytes), from `c_map/2fda40_data_load.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn data_load_2fda40(g: &mut dyn Guest, this: u32, data_id: i32) -> i32 {
    let mut m = Mem::new(g);
    data_load_2fda40_body(&mut m, this, data_id)
}

fn data_load_2fda40_body(m: &mut Mem<'_>, this: u32, mut data_id: i32) -> i32 {
    let mut ret: i32 = 0i32;
    let mut pMap_tex_handle: u32 = 0u32;
    if (data_id < 0i32) {
        {
            let __a = 0x4ea168u32;
            let __v = (m.r_u32(0x4ea168u32) & 0xfffeffffu32);
            m.w_u32(__a, __v);
        }
        {
            let __t1: u32 = 0x4ecd50u32;
            let __t2: u8 = 8u8;
            {
                let _ = m.call(0x12feb0, &[rt::sx(__t1), __t2 as u64], &[]);
            }
        };
        {
            let __t3: u32 = 0x4ecd50u32;
            let __t4: u8 = 8u8;
            {
                let _ = m.call(0x12ffa0, &[rt::sx(__t3), __t4 as u64], &[]);
            }
        };
        m.w_u8(this.wrapping_add(0xc /* classMAP::mc */), 0u8);
        ret = {
            let __t5: u32 = 0x4bf9c0u32;
            let __t6: i32 = m.r_i32(this.wrapping_add(0x2c /* classMAP::m2c */));
            let __t7: i32 = 0i32;
            let __t8: i32 = 0i32;
            (m.call(
                0x13ba00,
                &[
                    rt::sx(__t5),
                    __t6 as i64 as u64,
                    __t7 as i64 as u64,
                    __t8 as i64 as u64,
                ],
                &[],
            )
            .0 as i32)
        };
        if (ret == 1i32) {
            pMap_tex_handle = {
                let __t9: u32 = 0x4ecd50u32;
                let __t10: u8 = 8u8;
                let __t11: u32 = 35u32;
                (m.call(0x12f0a0, &[rt::sx(__t9), __t10 as u64, rt::sx(__t11)], &[])
                    .0 as u32)
            };
            if (pMap_tex_handle != 0) {
                let _ = {
                    let __t12: u32 = m.r_u32(this /* classMAP::mpSpr */);
                    let __t13: u32 = pMap_tex_handle;
                    (m.call(0x335950, &[rt::sx(__t12), rt::sx(__t13)], &[]).0 as i32)
                };
            } else {
                ret = 0i32;
            }
        }
    }
    return ret;
}

pub(super) fn run_2fda40(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(data_load_2fda40_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        ) as u32),
        Ps2F32::ZERO,
    )
}
