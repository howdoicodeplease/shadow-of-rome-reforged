//! Draft translations of `c_shadow` functions.

use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

#[inline]
fn rt_arg(int: &[u64], i: usize) -> u64 {
    int.get(i).copied().unwrap_or(0)
}

/// `classSHADOW::draw` at `0x3c1a80` (256 bytes), from `c_shadow/3c1a80_draw.cpp`.
///
/// DRAFT translated by `tools/decomp2rs`. It counts as ported only once
/// `tools/port-check` has matched it against the original machine code.
pub fn draw_3c1a80(g: &mut dyn Guest, this: u32) {
    let mut m = Mem::new(g);
    draw_3c1a80_body(&mut m, this)
}

fn draw_3c1a80_body(m: &mut Mem<'_>, this: u32) {
    let mut model: u32 = 0u32;
    if ((m.r_u32(0x4ea1a4u32) & 0x8000u32) != 0) {
        return;
    }
    if (m.r_u8(this.wrapping_add(0x200c /* classSHADOW::mPanel_flag */)) != 0) {
        {
            let __t1: u32 = this;
            {
                let _ = m.call(0x3c5dd0, &[rt::sx(__t1)], &[]);
            }
        };
    }
    if (m.r_u8(this.wrapping_add(0x200d /* classSHADOW::mPlanner_flag */)) != 0) {
        {
            let __t2: u32 = this;
            {
                let _ = m.call(0x3bfd60, &[rt::sx(__t2)], &[]);
            }
        };
    }
    if (m.r_u8(this.wrapping_add(0x200f /* classSHADOW::mReflect_flag */)) != 0) {
        {
            let __t3: u32 = this;
            {
                let _ = m.call(0x3bf470, &[rt::sx(__t3)], &[]);
            }
        };
    }
    if (m.r_u8(this.wrapping_add(0x200e /* classSHADOW::mMap_flag */)) != 0) {
        model = 0u32;
        'l0: loop {
            m.step();
            if !(model < m.r_u32(this.wrapping_add(off!(classSHADOW, mModel_num)))) {
                break;
            }
            's1: {
                match m.r_u32((this /* classSHADOW::mWork */).wrapping_add(model.wrapping_mul(0x40)) /* SHADOW_MODEL_WORK::mType */) {
                    3u32 | 4u32 => {
                        {
                            let __t4: u32 = this;
                            let __t5: u32 = (this /* classSHADOW::mWork */).wrapping_add(model.wrapping_mul(0x40));
                            {
                            let _ = m.call(0x3c1be0, &[rt::sx(__t4), rt::sx(__t5)], &[]);
                        }
                        };
                    }
                    5u32 => {
                    }
                    _ => {}
                }
            }
            model = model.wrapping_add(1u32);
        }
    }
}

pub(super) fn run_3c1a80(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let _ = (&int, &float);
    {
        draw_3c1a80_body(&mut Mem::with_args(g, int, float), rt_arg(int, 0) as u32);
        (0, Ps2F32::ZERO)
    }
}

// The decomp's layout agrees with sor-types for every member used above.
const _: () = {
    assert!(core::mem::offset_of!(sor_types::classSHADOW, mModel_num) == 0x2000);
};
