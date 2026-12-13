//! Draft translations of `c_biography` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classBIOGRAPHY::data_load` at `0x3e4440` (188 bytes), from `c_biography/3e4440_data_load.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn data_load_3e4440(g: &mut dyn Guest, this: u32) -> i32 {
    let mut m = Mem::new(g);
    data_load_3e4440_body(&mut m, this)
}

fn data_load_3e4440_body(m: &mut Mem<'_>, this: u32) -> i32 {
    let mut pTex_handle: u32 = 0u32;
    {
        let __a = 0x4ea168u32;
        let __v = (m.r_u32(0x4ea168u32) & 0xfffeffffu32);
        m.w_u32(__a, __v);
    }
    {
        let __a = 0x4ea168u32;
        let __v = (m.r_u32(0x4ea168u32) & 0xffff7fffu32);
        m.w_u32(__a, __v);
    }
    {
        let __t1: u32 = 0x4ecd50u32;
        let __t2: u8 = 9u8;
        {
            let _ = m.call(0x12feb0, &[rt::sx(__t1), __t2 as u64], &[]);
        }
    };
    {
        let __t3: u32 = 0x4ecd50u32;
        let __t4: u8 = 9u8;
        {
            let _ = m.call(0x12ffa0, &[rt::sx(__t3), __t4 as u64], &[]);
        }
    };
    m.w_u32(
        this.wrapping_add(0xfb4 /* classBIOGRAPHY::mfb4 */),
        0xb30000u32,
    );
    {
        let __t5: u32 = 0x4bf9c0u32;
        let __t6: u8 = 9u8;
        let __t7: u8 = 0u8;
        {
            let _ = m.call(0x13c030, &[rt::sx(__t5), __t6 as u64, __t7 as u64], &[]);
        }
    };
    pTex_handle = {
        let __t8: u32 = 0x4ecd50u32;
        let __t9: u8 = 9u8;
        let __t10: u32 = 0xd23u32;
        (m.call(0x12f0a0, &[rt::sx(__t8), __t9 as u64, rt::sx(__t10)], &[])
            .0 as u32)
    };
    if ((pTex_handle as u32) != 0u32) {
        {
            let __t11: u32 = this /* classBIOGRAPHY::mSpr */;
            let __t12: u32 = pTex_handle;
            {
                let _ = m.call(0x335950, &[rt::sx(__t11), rt::sx(__t12)], &[]);
            }
        };
    }
    return 1i32;
}

pub(super) fn run_3e4440(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    (
        rt::sx(
            data_load_3e4440_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32) as u32,
        ),
        Ps2F32::ZERO,
    )
}
