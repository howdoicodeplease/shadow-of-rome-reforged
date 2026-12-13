//! Draft translations of `c_shop` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classSHOP::data_load` at `0x30b860` (152 bytes), from `c_shop/30b860_data_load.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn data_load_30b860(g: &mut dyn Guest, this: u32, _arg0: i32) {
    let mut m = Mem::new(g);
    data_load_30b860_body(&mut m, this, _arg0)
}

fn data_load_30b860_body(m: &mut Mem<'_>, this: u32, mut _arg0: i32) {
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
    let _ = {
        let __t5: u32 = 0x4bf9c0u32;
        let __t6: u32 = m.r_u32(this.wrapping_add(off!(classSHOP, mpShop_data)));
        let __t7: u8 = 3u8;
        let __t8: u8 = 0u8;
        (m.call(
            0x13ba00,
            &[rt::sx(__t5), rt::sx(__t6), __t7 as u64, __t8 as u64],
            &[],
        )
        .0 as i32)
    };
    {
        let __a = this.wrapping_add(off!(classSHOP, mpShop_tex_handle));
        let __v = {
            let __t9: u32 = 0x4ecd50u32;
            let __t10: u8 = 8u8;
            let __t11: u32 = 0x323u32;
            (m.call(0x12f0a0, &[rt::sx(__t9), __t10 as u64, rt::sx(__t11)], &[])
                .0 as u32)
        };
        m.w_u32(__a, __v);
    }
    let _ = {
        let __t12: u32 = m.r_u32(this.wrapping_add(off!(classSHOP, mpAnm_spr)));
        let __t13: u32 = m.r_u32(this.wrapping_add(off!(classSHOP, mpShop_tex_handle)));
        (m.call(0x335950, &[rt::sx(__t12), rt::sx(__t13)], &[]).0 as i32)
    };
}

pub(super) fn run_30b860(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        data_load_30b860_body(
            &mut Mem::with_args(g, int, float),
            rt_arg(int, 0) as u32,
            rt_arg(int, 1) as i32,
        );
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSHOP, mpAnm_spr) == 0x0);
    assert!(core::mem::offset_of!(sor_types::classSHOP, mpShop_data) == 0x44);
    assert!(core::mem::offset_of!(sor_types::classSHOP, mpShop_tex_handle) == 0x48);
};
